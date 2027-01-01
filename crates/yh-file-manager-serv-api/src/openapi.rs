use crate::admin_handlers::{IndexRebuildRequest, RecalibrateQuotaRequest, UserFileSettings};
use crate::handlers::common::{
    ArchiveExtractQuery, ArchiveListQuery, BatchCompressRequest, BatchCopyRequest,
    BatchDecompressRequest, BatchDeleteRequest, BatchMoveRequest, CompressRequest, CopyFileQuery,
    CreateFileQuery, DecompressRequest, FavoriteActionRequest, FilePathQuery, FileQuery,
    FileSearchQuery, PaginatedResponse, PaginationInfo, PublicShareInfo, PublicShareWriteQuery,
    RecycleBinQuery, RenameFileQuery, SetSshKeyRequest, ShareRequest, ShareVerifyQuery,
    StreamFileQuery, UpdateShareRequest, UploadFileRequest, VideoCompressRequest,
};
use crate::handlers::file::{ProtectedStorageEnableRequest, ProtectedStorageStatusResponse};
use crate::handlers::integration::apps::{AppInfo, AppType, AppsQuery};
use crate::handlers::integration::wopi::{WopiHostResponse, WopiOpenQuery, WopiQueryParams};
use crate::handlers::media_playback::{
    WebVideoHlsAssetPath, WebVideoPlaybackQuery, WebVideoPlaybackResponse,
};
use crate::handlers::mounts::{
    AdminRemoteMountListDto, AdminRemoteMountRecordDto, AdminRemoteMountUserDto, RemoteMountDto,
    MountSyncRequest, RemoteMountListDto, RemoteMountPolicyDto, RemoteMountUpsertRequest,
    StorageBackendDto,
};
use crate::handlers::preview::{LatexRenderRequest, LatexRenderResponse};
use crate::handlers::system::{
    VfsPerformanceSnapshotResponse, WalIssueActionResponse, WalIssueBatchActionItemResponse,
    WalIssueBatchActionResponse, WalIssueBatchMarkHandledRequest, WalIssueBatchReplayRequest,
    WalIssueDiagnosticsResponse, WalIssueEntryResponse, WalIssueExportResponse, WalIssueListQuery,
    WalIssueListResponse, WalIssueMarkHandledRequest, WalPathDiagnosticResponse,
    WalPathIndexStateResponse, WalPathPhysicalStateResponse,
};
use crate::handlers::thumbnail::{
    ThumbnailClearRequest, ThumbnailStatusQuery, ThumbnailStatusResponse, ThumbnailToggleRequest,
    ThumbnailTokenQuery,
};
use crate::services::share::ShareListItem;
use crate::services::{FileInfo, RespStorageStats, StorageStatsResponse};
use utoipa::OpenApi;
use yh_response::Resp;
use yh_task_registry::{BatchFailedItem, BatchOperationStatistics, entity::Model as TaskModel};
#[derive(OpenApi)]
#[openapi(
    paths(

        crate::admin_handlers::get_storage_stats,
        crate::admin_handlers::get_user_file_settings,
        crate::admin_handlers::get_all_user_dirs,
        crate::admin_handlers::full_index_recalibration,
        crate::admin_handlers::admin_sync_index_for_user,
        crate::admin_handlers::admin_rebuild_index_for_user,
        crate::admin_handlers::recalibrate_all_quotas,
        crate::admin_handlers::update_user_file_settings,
        crate::admin_handlers::recalibrate_storage_usage,
        crate::admin_handlers::get_maintenance_status,
        crate::admin_handlers::get_locked_users,
        crate::handlers::mounts::admin_list_mounts,
        crate::handlers::mounts::admin_create_mount,
        crate::handlers::mounts::admin_update_mount,
        crate::handlers::mounts::admin_delete_mount,
        crate::handlers::mounts::admin_sync_mounts,

        crate::handlers::file::get_my_storage_stats,
        crate::handlers::mounts::list_mounts,
        crate::handlers::mounts::create_mount,
        crate::handlers::mounts::update_mount,
        crate::handlers::mounts::delete_mount,
        crate::handlers::mounts::sync_mounts,
        crate::handlers::file::list_files,
        crate::handlers::file::get_file_stat,
        crate::handlers::file::manual_sync_index,
        crate::handlers::file::create_file,
        crate::handlers::file::delete_file,
        crate::handlers::file::delete_file_permanent_direct,
        crate::handlers::file::rename_file,
        crate::handlers::file::copy_file,
        crate::handlers::file::move_file,
        crate::handlers::file::create_directory,
        crate::handlers::file::update_file_content,

        crate::handlers::file::get_user_file_settings,
        crate::handlers::file::update_user_file_settings,
        crate::handlers::file::get_user_protected_storage_status,
        crate::handlers::file::enable_user_protected_storage,

        crate::handlers::file::list_recycle_bin,
        crate::handlers::file::clear_recycle_bin,
        crate::handlers::file::restore_recycle_item,
        crate::handlers::file::delete_recycle_items_permanent,
        crate::handlers::file::delete_files_permanent_direct,

        crate::handlers::favorite::list_favorites,
        crate::handlers::favorite::set_favorite_color,
        crate::handlers::file::clear_favorites,
        crate::handlers::file::clear_invalid_favorites,
        crate::handlers::upload::upload_raw_stream,
        crate::handlers::download::get_content,
        crate::handlers::download::get_file_download_token,
        crate::handlers::download::compress_download,
        crate::handlers::media_playback::get_web_video_playback_entry,
        crate::handlers::media_playback::get_web_video_hls_asset,
        crate::handlers::batch::batch_delete,
        crate::handlers::batch::batch_move,
        crate::handlers::batch::batch_copy,
        crate::handlers::batch::batch_compress,
        crate::handlers::batch::batch_compress_all,
        crate::handlers::batch::batch_decompress,
        crate::handlers::batch::video_compress,
        crate::handlers::compress::compress_file,
        crate::handlers::compress::decompress_file,
        crate::handlers::archive::list_archive,
        crate::handlers::archive::download_archive_item,
        crate::handlers::preview::preview_latex,
        crate::handlers::thumbnail::get_thumbnail,
        crate::handlers::thumbnail::get_thumbnail_status,
        crate::handlers::thumbnail::set_thumbnail_disabled,
        crate::handlers::thumbnail::clear_thumbnail_cache,
        crate::handlers::thumbnail::clear_thumbnail_cache_all_users,
        crate::handlers::search::search_files,
        crate::handlers::integration::apps::get_available_apps,
        crate::handlers::integration::wopi::get_wopi_host,
        crate::handlers::integration::wopi::wopi_open,

        crate::handlers::ssh_keys::get_ssh_key,
        crate::handlers::ssh_keys::set_ssh_key,
        crate::handlers::ssh_keys::delete_ssh_key,

        crate::handlers::s3_auth::get_s3_keys,
        crate::handlers::s3_auth::regenerate_s3_keys,

        crate::handlers::share::create_share,
        crate::handlers::share::update_share,
        crate::handlers::share::list_my_shares,
        crate::handlers::share::delete_share,
        crate::handlers::share::clear_all_shares,
        crate::handlers::share::get_public_share,
        crate::handlers::share::get_share_content,
        crate::handlers::share::list_share_contents,
        crate::handlers::share::upload_share_raw_stream,
        crate::handlers::share::update_share_raw_stream,
        crate::handlers::share::delete_share_entry,
        crate::handlers::share::get_share_direct_root,
        crate::handlers::share::get_share_direct,

        crate::handlers::system::terminate_wal,
        crate::handlers::system::list_wal_issues,
        crate::handlers::system::export_wal_records,
        crate::handlers::system::diagnose_wal_issue,
        crate::handlers::system::replay_wal_issue,
        crate::handlers::system::mark_wal_issue_handled,
        crate::handlers::system::replay_wal_issue_batch,
        crate::handlers::system::mark_wal_issue_handled_batch,
        crate::handlers::system::get_vfs_performance_snapshot,
        crate::handlers::system::get_task_status,
        crate::handlers::system::watch_task_events,
        crate::handlers::system::get_batch_statistics,
        crate::handlers::system::export_batch_report,
        crate::handlers::system::continue_batch_operation,
    ),
    components(
        schemas(
            FileInfo,
            TaskModel,
            BatchOperationStatistics,
            BatchFailedItem,
            FileQuery,
            FilePathQuery,
            FileSearchQuery,
            CreateFileQuery,
            RenameFileQuery,
            CopyFileQuery,
            UploadFileRequest,
            LatexRenderRequest,
            LatexRenderResponse,
            ThumbnailTokenQuery,
            ThumbnailStatusQuery,
            ThumbnailToggleRequest,
            ThumbnailClearRequest,
            ThumbnailStatusResponse,
            ProtectedStorageEnableRequest,
            ProtectedStorageStatusResponse,
            StreamFileQuery,
            WebVideoPlaybackQuery,
            WebVideoPlaybackResponse,
            WebVideoHlsAssetPath,
            PaginationInfo,
            PaginatedResponse<FileInfo>,
            BatchDeleteRequest,
            BatchMoveRequest,
            BatchCopyRequest,
            BatchCompressRequest,
            BatchDecompressRequest,
            VideoCompressRequest,
            DecompressRequest,
            RecycleBinQuery,
            SetSshKeyRequest,
            RecalibrateQuotaRequest,
            IndexRebuildRequest,
            UserFileSettings,
            ShareRequest,
            UpdateShareRequest,
            ShareVerifyQuery,
            PublicShareWriteQuery,
            CompressRequest,
            PublicShareInfo,
            ShareListItem,
            FavoriteActionRequest,
            ArchiveListQuery,
            ArchiveExtractQuery,
            StorageStatsResponse,
            RemoteMountDto,
            RemoteMountPolicyDto,
            RemoteMountListDto,
            AdminRemoteMountUserDto,
            AdminRemoteMountRecordDto,
            AdminRemoteMountListDto,
            RemoteMountUpsertRequest,
            StorageBackendDto,
            MountSyncRequest,
            RespStorageStats,
            PaginatedResponse<ShareListItem>,
            AppsQuery,
            AppInfo,
            AppType,
            WopiQueryParams,
            WopiOpenQuery,
            WopiHostResponse,
            WalIssueEntryResponse,
            WalIssueListQuery,
            WalIssueListResponse,
            WalIssueExportResponse,
            WalIssueActionResponse,
            WalIssueBatchActionItemResponse,
            WalIssueBatchActionResponse,
            WalIssueBatchReplayRequest,
            WalIssueMarkHandledRequest,
            WalIssueBatchMarkHandledRequest,
            WalPathPhysicalStateResponse,
            WalPathIndexStateResponse,
            WalPathDiagnosticResponse,
            WalIssueDiagnosticsResponse,
            VfsPerformanceSnapshotResponse,
            Resp,
        )
    ),
    tags(
        (name = "file", description = "File management endpoints"),
        (name = "SSH Key Management", description = "SSH key management endpoints"),
        (name = "Admin: FileManager", description = "File manager administrative and maintenance endpoints"),
    ),
    modifiers(&SecurityAddon)
)]
pub struct FileApiDoc;
impl FileApiDoc {
    pub fn openapi() -> utoipa::openapi::OpenApi {
        <Self as utoipa::OpenApi>::openapi()
    }
}
struct SecurityAddon;
impl utoipa::Modify for SecurityAddon {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        if let Some(components) = openapi.components.as_mut() {
            components.add_security_scheme(
                "jwt",
                utoipa::openapi::security::SecurityScheme::Http(
                    utoipa::openapi::security::HttpBuilder::new()
                        .scheme(utoipa::openapi::security::HttpAuthScheme::Bearer)
                        .bearer_format("JWT")
                        .build(),
                ),
            );
        }
    }
}
