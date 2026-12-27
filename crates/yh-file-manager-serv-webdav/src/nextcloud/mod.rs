pub mod alias;
pub mod dav_search;
pub mod public_dav;
pub mod uploads;

pub fn create_nextcloud_router() -> axum::Router {
    dav_search::create_router().merge(uploads::create_router())
}

use dav_server::fs::{DavProp, FsError};
use sea_orm::DatabaseConnection;
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::sync::Arc;
use yh_filemanager_vfs_storage_hub::business::entities::file_index;
use yh_filemanager_vfs_storage_hub::business::services::nextcloud::{
    derive_nextcloud_file_numeric_id, derive_nextcloud_remote_id, nextcloud_guess_content_type,
    nextcloud_supports_preview,
};
use yh_filemanager_vfs_storage_hub::vfs::{VfsFileInfo, VfsStorage};

pub const NS_OC: &str = "http://owncloud.org/ns";
pub const NS_NC: &str = "http://nextcloud.org/ns";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DavPropfindMode {
    AllProp,
    Named,
    PropName,
    Unknown,
}

#[derive(Debug, Clone, Default)]
pub struct ShareDavMetadata {
    pub share_types: Vec<i32>,
    pub attributes: Option<String>,
    pub note: Option<String>,
    pub hide_download: bool,
}

pub(crate) struct CommonDavPropsContext<'a> {
    pub user_id: &'a str,
    pub path: &'a str,
    pub favorite: bool,
    pub permissions: String,
    pub size: u64,
    pub owner_id: &'a str,
    pub owner_display_name: &'a str,
    pub comments_href: String,
    pub has_preview: bool,
    pub share_types_xml: String,
    pub share_attributes_xml: String,
    pub note: &'a str,
    pub hide_download: bool,
    pub mount_type: &'a str,
    pub is_mount_root: bool,
}

#[derive(Clone)]
pub struct VfsDavPropsProvider {
    pub storage: Arc<dyn VfsStorage>,
    pub db: Arc<DatabaseConnection>,
    pub user_id: Arc<str>,
    pub owner_id: Arc<str>,
    pub owner_display_name: Arc<str>,
    pub mount_dirs: Arc<HashSet<String>>,
    pub shared_meta_by_path: Arc<HashMap<String, ShareDavMetadata>>,
    pub include_allprop_custom_props: bool,
}

pub struct VfsDavPropsProviderInit {
    pub storage: Arc<dyn VfsStorage>,
    pub db: Arc<DatabaseConnection>,
    pub user_id: Arc<str>,
    pub owner_id: Arc<str>,
    pub owner_display_name: Arc<str>,
    pub mount_dirs: HashSet<String>,
    pub shared_meta_by_path: HashMap<String, ShareDavMetadata>,
    pub include_allprop_custom_props: bool,
}

impl VfsDavPropsProvider {
    pub fn new(init: VfsDavPropsProviderInit) -> Self {
        Self {
            storage: init.storage,
            db: init.db,
            user_id: init.user_id,
            owner_id: init.owner_id,
            owner_display_name: init.owner_display_name,
            mount_dirs: Arc::new(init.mount_dirs),
            shared_meta_by_path: Arc::new(init.shared_meta_by_path),
            include_allprop_custom_props: init.include_allprop_custom_props,
        }
    }

    pub async fn get_props_for_path(&self, path: &str) -> Result<Vec<DavProp>, FsError> {
        let info = self
            .storage
            .stat(path)
            .await
            .map_err(map_vfs_error_to_fs_error)?;
        let size = self.size_for(path, &info).await;
        let file_id = derive_nextcloud_file_numeric_id(self.user_id.as_ref(), path);
        let mounted = self.is_mounted_path(path);
        let mount_root = self.mount_dirs.contains(path);
        let (contained_folders, contained_files) = self.contained_counts(path, &info).await;
        let share_meta = self
            .shared_meta_by_path
            .get(path)
            .cloned()
            .unwrap_or_default();
        let share_types_xml = share_types_xml(&share_meta.share_types);
        let checksums_xml = self.checksums_xml(path).await;
        let created_timestamp = info
            .modified
            .map(|value| value.timestamp())
            .unwrap_or_default();
        let share_attributes_xml =
            share_attributes_xml(share_meta.attributes.as_deref(), share_meta.hide_download);
        let mut props = common_dav_props(CommonDavPropsContext {
            user_id: self.user_id.as_ref(),
            path,
            favorite: info.favorite_color > 0,
            permissions: permissions_for(path, &info, mounted).to_string(),
            size,
            owner_id: self.owner_id.as_ref(),
            owner_display_name: self.owner_display_name.as_ref(),
            comments_href: format!("/remote.php/dav/comments/files/{}", file_id),
            has_preview: has_preview(path, &info),
            share_types_xml,
            share_attributes_xml,
            note: share_meta.note.as_deref().unwrap_or_default(),
            hide_download: share_meta.hide_download,
            mount_type: if mounted { "external" } else { "" },
            is_mount_root: mount_root,
        });
        props.extend([
            raw_prop("checksums", "oc", NS_OC, checksums_xml),
            DavProp::new(
                "contained-folder-count".to_string(),
                "nc".to_string(),
                NS_NC.to_string(),
                contained_folders.to_string(),
            ),
            DavProp::new(
                "contained-file-count".to_string(),
                "nc".to_string(),
                NS_NC.to_string(),
                contained_files.to_string(),
            ),
            DavProp::new(
                "creation_time".to_string(),
                "nc".to_string(),
                NS_NC.to_string(),
                created_timestamp.to_string(),
            ),
            DavProp::new(
                "upload_time".to_string(),
                "nc".to_string(),
                NS_NC.to_string(),
                created_timestamp.to_string(),
            ),
            DavProp::new(
                "is-encrypted".to_string(),
                "nc".to_string(),
                NS_NC.to_string(),
                "0".to_string(),
            ),
        ]);
        Ok(props)
    }

    pub async fn get_props_for_propfind(
        &self,
        path: &str,
        do_content: bool,
    ) -> Result<Vec<DavProp>, FsError> {
        get_props_for_propfind_with(
            path,
            do_content,
            self.include_allprop_custom_props,
            |path| {
                let path = path.to_string();
                async move { self.get_props_for_path(path.as_str()).await }
            },
        )
        .await
    }

    pub async fn get_named_prop(&self, path: &str, prop: DavProp) -> Result<Vec<u8>, FsError> {
        get_named_prop_xml_with(path, prop, |path| {
            let path = path.to_string();
            async move { self.get_props_for_path(path.as_str()).await }
        })
        .await
    }

    pub async fn patch_props(
        &self,
        path: &str,
        patch: Vec<(bool, DavProp)>,
    ) -> Result<Vec<(axum::http::StatusCode, DavProp)>, FsError> {
        let mut out = Vec::with_capacity(patch.len());
        for (set, prop) in patch {
            let status = if prop.namespace.as_deref() == Some(NS_OC) && prop.name == "favorite" {
                let color = if set {
                    let desired = parse_favorite_prop(&prop).unwrap_or(true);
                    if desired {
                        let current = self
                            .storage
                            .stat(path)
                            .await
                            .map_err(map_vfs_error_to_fs_error)?
                            .favorite_color;
                        if current > 0 { current } else { 1 }
                    } else {
                        0
                    }
                } else {
                    0
                };
                self.storage
                    .set_favorite(path, color)
                    .await
                    .map_err(map_vfs_error_to_fs_error)?;
                axum::http::StatusCode::OK
            } else {
                axum::http::StatusCode::FORBIDDEN
            };
            out.push((
                status,
                DavProp {
                    name: prop.name,
                    prefix: prop.prefix,
                    namespace: prop.namespace,
                    xml: None,
                },
            ));
        }
        Ok(out)
    }

    async fn size_for(&self, path: &str, info: &VfsFileInfo) -> u64 {
        if info.is_dir {
            match self.storage.get_recursive_size(path).await {
                Ok(size) if size > 0 => size as u64,
                _ => 0,
            }
        } else {
            info.size
        }
    }

    fn is_mounted_path(&self, path: &str) -> bool {
        self.mount_dirs.iter().any(|mount_dir| {
            path == mount_dir
                || path
                    .strip_prefix(mount_dir)
                    .is_some_and(|rest| rest.starts_with('/'))
        })
    }

    async fn contained_counts(&self, path: &str, info: &VfsFileInfo) -> (usize, usize) {
        if !info.is_dir {
            return (0, 0);
        }
        match self.storage.list(path).await {
            Ok(entries) => {
                let folders = entries.iter().filter(|entry| entry.is_dir).count();
                let files = entries.iter().filter(|entry| !entry.is_dir).count();
                (folders, files)
            }
            Err(_) => (0, 0),
        }
    }

    async fn checksums_xml(&self, path: &str) -> String {
        let Ok(index_entry) =
            yh_filemanager_vfs_storage_hub::business::services::FileIndexService::new(Arc::clone(
                &self.db,
            ))
            .get_file_metadata(self.user_id.as_ref(), path)
            .await
        else {
            return String::new();
        };
        let Some(index_entry) = index_entry else {
            return String::new();
        };
        if let Some(etag) = index_entry.etag.as_deref()
            && (etag.starts_with("md5:")
                || etag.starts_with("sha1:")
                || etag.starts_with("sha256:"))
        {
            format!("<oc:checksum>{}</oc:checksum>", xml_escape(etag))
        } else {
            String::new()
        }
    }
}

pub fn path_within_scope(candidate: &str, scope: &str) -> bool {
    let scope = if scope.is_empty() { "/" } else { scope };
    if scope == "/" {
        return true;
    }
    let prefix = format!("{}/", scope.trim_end_matches('/'));
    candidate == scope || candidate.starts_with(&prefix)
}

pub fn render_favorite_multistatus(
    alias_prefix: &str,
    items: &[file_index::Model],
    requested_props: Option<&HashSet<String>>,
) -> String {
    let responses = items
        .iter()
        .map(|item| {
            let mut props = String::new();
            push_prop(
                &mut props,
                requested_props,
                "displayname",
                format!("<d:displayname>{}</d:displayname>", xml_escape(&item.name)),
            );
            push_prop(
                &mut props,
                requested_props,
                "getcontenttype",
                format!(
                    "<d:getcontenttype>{}</d:getcontenttype>",
                    xml_escape(if item.is_dir {
                        "httpd/unix-directory"
                    } else {
                        guess_content_type(item.path.as_str())
                    })
                ),
            );
            push_prop(
                &mut props,
                requested_props,
                "resourcetype",
                format!(
                    "<d:resourcetype>{}</d:resourcetype>",
                    if item.is_dir { "<d:collection/>" } else { "" }
                ),
            );
            push_prop(
                &mut props,
                requested_props,
                "getcontentlength",
                format!(
                    "<d:getcontentlength>{}</d:getcontentlength>",
                    if item.is_dir { 0 } else { item.size.max(0) }
                ),
            );
            push_prop(
                &mut props,
                requested_props,
                "getlastmodified",
                format!(
                    "<d:getlastmodified>{}</d:getlastmodified>",
                    xml_escape(&item.row_updated_at.format("%a, %d %b %Y %H:%M:%S GMT").to_string())
                ),
            );
            push_prop(
                &mut props,
                requested_props,
                "getetag",
                format!(
                    "<d:getetag>{}</d:getetag>",
                    xml_escape(
                        &item
                            .etag
                            .clone()
                            .unwrap_or_else(|| format!("{}-{}", item.row_updated_at.timestamp(), item.size.max(0)))
                    )
                ),
            );
            push_prop(
                &mut props,
                requested_props,
                "fileid",
                format!(
                    "<oc:fileid>{}</oc:fileid>",
                    derive_nextcloud_file_numeric_id(&item.user_id, &item.path)
                ),
            );
            push_prop(
                &mut props,
                requested_props,
                "id",
                format!(
                    "<oc:id>{}</oc:id>",
                    xml_escape(&derive_nextcloud_remote_id(&item.user_id, &item.path))
                ),
            );
            push_prop(
                &mut props,
                requested_props,
                "favorite",
                "<oc:favorite>1</oc:favorite>".to_string(),
            );
            push_prop(
                &mut props,
                requested_props,
                "permissions",
                format!(
                    "<oc:permissions>{}</oc:permissions>",
                    permissions_for_item(item)
                ),
            );
            push_prop(
                &mut props,
                requested_props,
                "size",
                format!("<oc:size>{}</oc:size>", item.size.max(0)),
            );
            format!(
                "<d:response><d:href>{}</d:href><d:propstat><d:prop>{}</d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>",
                xml_escape(&alias_href(alias_prefix, item.path.as_str())),
                props,
            )
        })
        .collect::<String>();
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\" ?><d:multistatus xmlns:d=\"DAV:\" xmlns:oc=\"http://owncloud.org/ns\">{}</d:multistatus>",
        responses,
    )
}

pub fn detect_propfind_mode(xml: &str) -> DavPropfindMode {
    let lower = xml.to_ascii_lowercase();
    if lower.contains("<d:allprop") || lower.contains("<allprop") {
        DavPropfindMode::AllProp
    } else if lower.contains("<d:propname") || lower.contains("<propname") {
        DavPropfindMode::PropName
    } else if lower.contains("<d:prop>") || lower.contains("<prop>") {
        DavPropfindMode::Named
    } else {
        DavPropfindMode::Unknown
    }
}

pub fn extract_requested_prop_names(xml: &str) -> HashSet<String> {
    let Some(start) = xml
        .find("<d:prop>")
        .or_else(|| xml.find("<D:prop>"))
        .or_else(|| xml.find("<prop>"))
    else {
        return HashSet::new();
    };
    let after_start = &xml[start..];
    let Some(content_start) = after_start.find('>') else {
        return HashSet::new();
    };
    let content = &after_start[content_start + 1..];
    let Some(end) = content
        .find("</d:prop>")
        .or_else(|| content.find("</D:prop>"))
        .or_else(|| content.find("</prop>"))
    else {
        return HashSet::new();
    };
    let content = &content[..end];
    let mut out = HashSet::new();
    let mut rest = content;
    while let Some(tag_start) = rest.find('<') {
        rest = &rest[tag_start + 1..];
        if rest.starts_with('/') {
            continue;
        }
        let tag_end = rest.find(['>', ' ', '/']).unwrap_or(rest.len());
        let tag = &rest[..tag_end];
        if !tag.is_empty() {
            let local = tag
                .split(':')
                .next_back()
                .unwrap_or(tag)
                .to_ascii_lowercase();
            out.insert(local);
        }
        rest = &rest[tag_end..];
    }
    out
}

pub fn rewrite_alias_destination_header(
    req: &mut axum::http::Request<axum::body::Body>,
    configured_prefix: &str,
    strip_prefix: &str,
) {
    if strip_prefix != "/" {
        return;
    }

    let Some(destination) = req.headers().get("Destination") else {
        return;
    };
    let Ok(destination_str) = destination.to_str() else {
        return;
    };

    let destination_path =
        if destination_str.starts_with("http://") || destination_str.starts_with("https://") {
            let path_start = destination_str.find("://").and_then(|scheme_end| {
                destination_str[scheme_end + 3..]
                    .find('/')
                    .map(|idx| idx + scheme_end + 3)
            });
            match path_start {
                Some(idx) => destination_str[idx..].to_string(),
                None => "/".to_string(),
            }
        } else {
            destination_str.to_string()
        };

    let alias_prefix = req
        .headers()
        .get("x-fileuni-webdav-alias-prefix")
        .and_then(|value| value.to_str().ok())
        .map(str::to_string);

    let effective_prefix = alias_prefix.as_deref().unwrap_or(configured_prefix);
    if !destination_path.starts_with(effective_prefix) {
        return;
    }

    let rewritten = match destination_path.strip_prefix(effective_prefix) {
        Some("") => "/".to_string(),
        Some(path) if path.starts_with('/') => path.to_string(),
        Some(path) => format!("/{}", path),
        None => return,
    };

    if let Ok(value) = axum::http::HeaderValue::from_str(&rewritten) {
        req.headers_mut().insert("Destination", value);
    }
}

fn alias_href(alias_prefix: &str, path: &str) -> String {
    let prefix = alias_prefix.trim_end_matches('/');
    if path == "/" {
        format!("{}/", prefix)
    } else {
        format!("{}{}", prefix, path)
    }
}

fn permissions_for(path: &str, info: &VfsFileInfo, mounted: bool) -> &'static str {
    if info.is_dir || path == "/" {
        if mounted { "RGDNVCKM" } else { "RGDNVCK" }
    } else {
        if mounted { "RGDNVWM" } else { "RGDNVW" }
    }
}

fn permissions_for_item(item: &file_index::Model) -> &'static str {
    if item.is_dir { "RGDNVCK" } else { "RGDNVW" }
}

pub(crate) fn has_preview(path: &str, info: &VfsFileInfo) -> bool {
    !info.is_dir && nextcloud_supports_preview(path)
}

fn parse_favorite_prop(prop: &DavProp) -> Option<bool> {
    let xml = prop.xml.as_ref()?;
    let xml = String::from_utf8_lossy(xml);
    let trimmed = extract_inner_text(&xml).trim().to_ascii_lowercase();
    match trimmed.as_str() {
        "1" | "true" | "yes" => Some(true),
        "0" | "false" | "no" => Some(false),
        _ => None,
    }
}

fn extract_inner_text(xml: &str) -> Cow<'_, str> {
    let Some(start) = xml.find('>') else {
        return Cow::Borrowed(xml);
    };
    let Some(end) = xml.rfind('<') else {
        return Cow::Borrowed(xml);
    };
    if end <= start {
        return Cow::Borrowed(xml);
    }
    Cow::Owned(xml[start + 1..end].to_string())
}

fn guess_content_type(path: &str) -> &str {
    nextcloud_guess_content_type(path)
}

pub(crate) fn xml_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn push_prop(
    target: &mut String,
    requested_props: Option<&HashSet<String>>,
    key: &str,
    xml: String,
) {
    if requested_props.is_none_or(|props| props.contains(key)) {
        target.push_str(&xml);
    }
}

pub(crate) fn raw_prop(name: &str, prefix: &str, namespace: &str, inner_xml: String) -> DavProp {
    DavProp {
        name: name.to_string(),
        prefix: Some(prefix.to_string()),
        namespace: Some(namespace.to_string()),
        xml: Some(
            format!(
                "<{prefix}:{name} xmlns:{prefix}=\"{namespace}\">{inner_xml}</{prefix}:{name}>"
            )
            .into_bytes(),
        ),
    }
}

pub(crate) fn share_types_xml(share_types: &[i32]) -> String {
    share_types
        .iter()
        .map(|share_type| format!("<oc:share-type>{}</oc:share-type>", share_type))
        .collect()
}

pub(crate) fn share_attributes_xml(attributes: Option<&str>, hide_download: bool) -> String {
    if let Some(attributes) = attributes {
        return xml_escape(attributes);
    }
    if hide_download {
        return xml_escape(r#"[{"scope":"permissions","key":"download","value":false}]"#);
    }
    "[]".to_string()
}

pub(crate) fn common_dav_props(ctx: CommonDavPropsContext<'_>) -> Vec<DavProp> {
    let file_id = derive_nextcloud_file_numeric_id(ctx.user_id, ctx.path);
    let favorite = if ctx.favorite { "1" } else { "0" };
    let has_preview = if ctx.has_preview { "true" } else { "false" };
    let hide_download = if ctx.hide_download { "true" } else { "false" };
    let is_mount_root = if ctx.is_mount_root { "true" } else { "false" };

    vec![
        DavProp::new(
            "fileid".to_string(),
            "oc".to_string(),
            NS_OC.to_string(),
            file_id.to_string(),
        ),
        DavProp::new(
            "id".to_string(),
            "oc".to_string(),
            NS_OC.to_string(),
            derive_nextcloud_remote_id(ctx.user_id, ctx.path),
        ),
        DavProp::new(
            "favorite".to_string(),
            "oc".to_string(),
            NS_OC.to_string(),
            favorite.to_string(),
        ),
        DavProp::new(
            "permissions".to_string(),
            "oc".to_string(),
            NS_OC.to_string(),
            ctx.permissions,
        ),
        DavProp::new(
            "size".to_string(),
            "oc".to_string(),
            NS_OC.to_string(),
            ctx.size.to_string(),
        ),
        DavProp::new(
            "owner-id".to_string(),
            "oc".to_string(),
            NS_OC.to_string(),
            ctx.owner_id.to_string(),
        ),
        DavProp::new(
            "owner-display-name".to_string(),
            "oc".to_string(),
            NS_OC.to_string(),
            xml_escape(ctx.owner_display_name),
        ),
        DavProp::new(
            "has-preview".to_string(),
            "nc".to_string(),
            NS_NC.to_string(),
            has_preview.to_string(),
        ),
        DavProp::new(
            "comments-unread".to_string(),
            "oc".to_string(),
            NS_OC.to_string(),
            "0".to_string(),
        ),
        DavProp::new(
            "comments-count".to_string(),
            "oc".to_string(),
            NS_OC.to_string(),
            "0".to_string(),
        ),
        DavProp::new(
            "comments-href".to_string(),
            "oc".to_string(),
            NS_OC.to_string(),
            ctx.comments_href,
        ),
        raw_prop("share-types", "oc", NS_OC, ctx.share_types_xml),
        raw_prop("share-attributes", "nc", NS_NC, ctx.share_attributes_xml),
        DavProp::new(
            "note".to_string(),
            "nc".to_string(),
            NS_NC.to_string(),
            xml_escape(ctx.note),
        ),
        DavProp::new(
            "hide-download".to_string(),
            "nc".to_string(),
            NS_NC.to_string(),
            hide_download.to_string(),
        ),
        DavProp::new(
            "mount-type".to_string(),
            "nc".to_string(),
            NS_NC.to_string(),
            ctx.mount_type.to_string(),
        ),
        DavProp::new(
            "is-mount-root".to_string(),
            "nc".to_string(),
            NS_NC.to_string(),
            is_mount_root.to_string(),
        ),
    ]
}

pub(crate) async fn get_props_for_propfind_with<F, Fut>(
    path: &str,
    do_content: bool,
    include_allprop_custom_props: bool,
    load_props: F,
) -> Result<Vec<DavProp>, FsError>
where
    F: FnOnce(&str) -> Fut,
    Fut: Future<Output = Result<Vec<DavProp>, FsError>>,
{
    if !do_content || !include_allprop_custom_props {
        return Ok(Vec::new());
    }
    load_props(path).await
}

pub(crate) async fn get_named_prop_xml_with<F, Fut>(
    path: &str,
    prop: DavProp,
    load_props: F,
) -> Result<Vec<u8>, FsError>
where
    F: FnOnce(&str) -> Fut,
    Fut: Future<Output = Result<Vec<DavProp>, FsError>>,
{
    load_props(path)
        .await?
        .into_iter()
        .find(|entry| entry.name == prop.name && entry.namespace == prop.namespace)
        .and_then(|entry| entry.xml)
        .ok_or(FsError::NotFound)
}

fn map_vfs_error_to_fs_error(err: yh_filemanager_vfs_storage_hub::VfsError) -> FsError {
    match err {
        yh_filemanager_vfs_storage_hub::VfsError::NotFound(_) => FsError::NotFound,
        yh_filemanager_vfs_storage_hub::VfsError::PermissionDenied(_) => FsError::Forbidden,
        yh_filemanager_vfs_storage_hub::VfsError::QuotaExceeded => FsError::InsufficientStorage,
        yh_filemanager_vfs_storage_hub::VfsError::MaintenanceMode => FsError::GeneralFailure,
        yh_filemanager_vfs_storage_hub::VfsError::Io(io) => (&io).into(),
        _ => FsError::GeneralFailure,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn share_attributes_xml_uses_hide_download_fallback() {
        let xml = share_attributes_xml(None, true);
        assert!(xml.contains("download"));
        assert!(xml.contains("false"));
    }

    #[test]
    fn common_dav_props_include_core_identifiers() {
        let props = common_dav_props(CommonDavPropsContext {
            user_id: "user-1",
            path: "/Docs/demo.txt",
            favorite: true,
            permissions: "RGDNVW".to_string(),
            size: 42,
            owner_id: "owner-1",
            owner_display_name: "Owner",
            comments_href: "/remote.php/dav/comments/files/1".to_string(),
            has_preview: false,
            share_types_xml: "<oc:share-type>3</oc:share-type>".to_string(),
            share_attributes_xml: "[]".to_string(),
            note: "",
            hide_download: false,
            mount_type: "external",
            is_mount_root: false,
        });

        assert!(props.iter().any(|prop| prop.name == "fileid"));
        assert!(props.iter().any(|prop| prop.name == "id"));
        assert!(props.iter().any(|prop| prop.name == "share-types"));
        assert!(props.iter().any(|prop| prop.name == "share-attributes"));
    }
}
