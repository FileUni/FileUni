use crate::handlers::common::app_error_from_file_operation;
use crate::services::FileManagerService;
use crate::services::mounts::{
    AdminRemoteMountListResult, MountListResult, PrivateRemoteMountInput, RemoteMountPolicySnapshot,
};
use axum::{
    Extension,
    extract::{Json, Path},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use utoipa::ToSchema;
use yh_api_middlewares::request_context::RequestContext;
use yh_response::{AppError, Resp};

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RemoteMountDto {
    pub id: String,
    pub name: String,
    pub driver: String,
    pub root: String,
    pub mount_dir: String,
    pub sync_peer_dir: Option<String>,
    pub sync_mode: i16,
    pub sync_interval_minutes: i64,
    pub sync_timeout_secs: i64,
    pub enable: bool,
    pub options: HashMap<String, String>,
    pub last_sync_at: Option<String>,
    pub next_sync_at: Option<String>,
    pub last_sync_status: Option<String>,
    pub last_error: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RemoteMountPolicyDto {
    pub max_private_mounts: usize,
    pub min_sync_interval_minutes: u64,
    pub max_sync_timeout_secs: u64,
    pub current_mounts: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RemoteMountListDto {
    pub mounts: Vec<RemoteMountDto>,
    pub policy: RemoteMountPolicyDto,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AdminRemoteMountUserDto {
    pub user_id: String,
    pub username: String,
    pub role_id: i16,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AdminRemoteMountRecordDto {
    pub user: AdminRemoteMountUserDto,
    pub mount: RemoteMountDto,
    pub policy: RemoteMountPolicyDto,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AdminRemoteMountListDto {
    pub items: Vec<AdminRemoteMountRecordDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RemoteMountUpsertRequest {
    pub name: String,
    pub driver: String,
    pub root: String,
    pub mount_dir: String,
    pub sync_peer_dir: Option<String>,
    pub sync_mode: i16,
    pub sync_interval_minutes: i64,
    pub sync_timeout_secs: i64,
    pub enable: bool,
    pub options: HashMap<String, String>,
}

fn to_mount_input(req: RemoteMountUpsertRequest) -> PrivateRemoteMountInput {
    PrivateRemoteMountInput {
        name: req.name,
        driver: req.driver,
        root: req.root,
        mount_dir: req.mount_dir,
        sync_peer_dir: req.sync_peer_dir,
        sync_mode: req.sync_mode,
        sync_interval_minutes: req.sync_interval_minutes,
        sync_timeout_secs: req.sync_timeout_secs,
        enable: req.enable,
        options: req.options,
    }
}

fn to_mount_dto(
    snapshot: yh_filemanager_vfs_storage_hub::business::RemoteMountSnapshot,
) -> RemoteMountDto {
    RemoteMountDto {
        id: snapshot.model.id,
        name: snapshot.model.name,
        driver: snapshot.model.driver,
        root: snapshot.model.root,
        mount_dir: snapshot.model.mount_dir,
        sync_peer_dir: snapshot.model.sync_peer_dir,
        sync_mode: snapshot.model.sync_mode,
        sync_interval_minutes: snapshot.model.sync_interval_minutes,
        sync_timeout_secs: snapshot.model.sync_timeout_secs,
        enable: snapshot.model.enable,
        options: snapshot.options,
        last_sync_at: snapshot.model.last_sync_at.map(|value| value.to_rfc3339()),
        next_sync_at: snapshot.model.next_sync_at.map(|value| value.to_rfc3339()),
        last_sync_status: snapshot.model.last_sync_status,
        last_error: snapshot.model.last_error,
        created_at: snapshot.model.created_at.to_rfc3339(),
        updated_at: snapshot.model.updated_at.to_rfc3339(),
    }
}

fn to_policy_dto(policy: RemoteMountPolicySnapshot) -> RemoteMountPolicyDto {
    RemoteMountPolicyDto {
        max_private_mounts: policy.max_private_mounts,
        min_sync_interval_minutes: policy.min_sync_interval_minutes,
        max_sync_timeout_secs: policy.max_sync_timeout_secs,
        current_mounts: policy.current_mounts,
    }
}

fn to_list_dto(result: MountListResult) -> RemoteMountListDto {
    RemoteMountListDto {
        mounts: result.mounts.into_iter().map(to_mount_dto).collect(),
        policy: to_policy_dto(result.policy),
    }
}

fn to_admin_list_dto(result: AdminRemoteMountListResult) -> AdminRemoteMountListDto {
    AdminRemoteMountListDto {
        items: result
            .items
            .into_iter()
            .map(|record| AdminRemoteMountRecordDto {
                user: AdminRemoteMountUserDto {
                    user_id: record.user.user_id,
                    username: record.user.username,
                    role_id: record.user.role_id,
                },
                mount: to_mount_dto(record.mount),
                policy: to_policy_dto(record.policy),
            })
            .collect(),
    }
}

#[utoipa::path(
    get,
    path = "/api/v1/file/mounts",
    operation_id = "list_private_remote_mounts",
    responses((status = 200, description = "Private remote mounts", body = Resp)),
    security(("jwt" = []))
)]
pub async fn list_mounts(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
) -> Result<Response, AppError> {
    match service.list_private_remote_mounts(&context).await {
        Ok(result) => Ok((Resp::ok_with_data(
            context.request_id.to_owned(),
            context.client_ip.to_owned(),
            to_list_dto(result),
        ))
        .into_response()),
        Err(error) => Err(app_error_from_file_operation(
            error.to_string(),
            context.request_id.to_owned(),
            context.client_ip.to_owned(),
        )),
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/file/mounts",
    request_body = RemoteMountUpsertRequest,
    responses((status = 200, description = "Mount created", body = Resp)),
    security(("jwt" = []))
)]
pub async fn create_mount(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    Json(req): Json<RemoteMountUpsertRequest>,
) -> Result<Response, AppError> {
    match service
        .create_private_remote_mount(&context, to_mount_input(req))
        .await
    {
        Ok(result) => Ok((Resp::ok_with_data(
            context.request_id.to_owned(),
            context.client_ip.to_owned(),
            to_mount_dto(result),
        ))
        .into_response()),
        Err(error) => Err(app_error_from_file_operation(
            error.to_string(),
            context.request_id.to_owned(),
            context.client_ip.to_owned(),
        )),
    }
}

#[utoipa::path(
    put,
    path = "/api/v1/file/mounts/{mount_id}",
    request_body = RemoteMountUpsertRequest,
    responses((status = 200, description = "Mount updated", body = Resp)),
    security(("jwt" = []))
)]
pub async fn update_mount(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    Path(mount_id): Path<String>,
    Json(req): Json<RemoteMountUpsertRequest>,
) -> Result<Response, AppError> {
    match service
        .update_private_remote_mount(&context, &mount_id, to_mount_input(req))
        .await
    {
        Ok(result) => Ok((Resp::ok_with_data(
            context.request_id.to_owned(),
            context.client_ip.to_owned(),
            to_mount_dto(result),
        ))
        .into_response()),
        Err(error) => Err(app_error_from_file_operation(
            error.to_string(),
            context.request_id.to_owned(),
            context.client_ip.to_owned(),
        )),
    }
}

#[utoipa::path(
    delete,
    path = "/api/v1/file/mounts/{mount_id}",
    responses((status = 200, description = "Mount deleted", body = Resp)),
    security(("jwt" = []))
)]
pub async fn delete_mount(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    Path(mount_id): Path<String>,
) -> Result<Response, AppError> {
    match service
        .delete_private_remote_mount(&context, &mount_id)
        .await
    {
        Ok(()) => Ok((Resp::ok_default()).into_response()),
        Err(error) => Err(app_error_from_file_operation(
            error.to_string(),
            context.request_id.to_owned(),
            context.client_ip.to_owned(),
        )),
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/file/mounts/{mount_id}/sync",
    responses((status = 200, description = "Mount sync started", body = Resp)),
    security(("jwt" = []))
)]
pub async fn sync_mount(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    Path(mount_id): Path<String>,
) -> Result<Response, AppError> {
    match service.sync_private_remote_mount(&context, &mount_id).await {
        Ok(result) => Ok((Resp::ok_with_data(
            context.request_id.to_owned(),
            context.client_ip.to_owned(),
            to_mount_dto(result),
        ))
        .into_response()),
        Err(error) => Err(app_error_from_file_operation(
            error.to_string(),
            context.request_id.to_owned(),
            context.client_ip.to_owned(),
        )),
    }
}

#[utoipa::path(
    get,
    path = "/api/v1/file/admin/mounts",
    operation_id = "admin_list_remote_mounts",
    responses((status = 200, description = "All user remote mounts", body = Resp)),
    security(("jwt" = []))
)]
pub async fn admin_list_mounts(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
) -> Result<Response, AppError> {
    match service.list_all_private_remote_mounts(&context).await {
        Ok(result) => Ok((Resp::ok_with_data(
            context.request_id.to_owned(),
            context.client_ip.to_owned(),
            to_admin_list_dto(result),
        ))
        .into_response()),
        Err(error) => Err(app_error_from_file_operation(
            error.to_string(),
            context.request_id.to_owned(),
            context.client_ip.to_owned(),
        )),
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/file/admin/mounts/{user_id}",
    request_body = RemoteMountUpsertRequest,
    responses((status = 200, description = "Mount created for user", body = Resp)),
    security(("jwt" = []))
)]
pub async fn admin_create_mount(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    Path(user_id): Path<String>,
    Json(req): Json<RemoteMountUpsertRequest>,
) -> Result<Response, AppError> {
    match service
        .create_private_remote_mount_for_user(&context, &user_id, to_mount_input(req))
        .await
    {
        Ok(result) => Ok((Resp::ok_with_data(
            context.request_id.to_owned(),
            context.client_ip.to_owned(),
            to_mount_dto(result),
        ))
        .into_response()),
        Err(error) => Err(app_error_from_file_operation(
            error.to_string(),
            context.request_id.to_owned(),
            context.client_ip.to_owned(),
        )),
    }
}

#[utoipa::path(
    put,
    path = "/api/v1/file/admin/mounts/{user_id}/{mount_id}",
    request_body = RemoteMountUpsertRequest,
    responses((status = 200, description = "Mount updated for user", body = Resp)),
    security(("jwt" = []))
)]
pub async fn admin_update_mount(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    Path((user_id, mount_id)): Path<(String, String)>,
    Json(req): Json<RemoteMountUpsertRequest>,
) -> Result<Response, AppError> {
    match service
        .update_private_remote_mount_for_user(&context, &user_id, &mount_id, to_mount_input(req))
        .await
    {
        Ok(result) => Ok((Resp::ok_with_data(
            context.request_id.to_owned(),
            context.client_ip.to_owned(),
            to_mount_dto(result),
        ))
        .into_response()),
        Err(error) => Err(app_error_from_file_operation(
            error.to_string(),
            context.request_id.to_owned(),
            context.client_ip.to_owned(),
        )),
    }
}

#[utoipa::path(
    delete,
    path = "/api/v1/file/admin/mounts/{user_id}/{mount_id}",
    responses((status = 200, description = "Mount deleted for user", body = Resp)),
    security(("jwt" = []))
)]
pub async fn admin_delete_mount(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    Path((user_id, mount_id)): Path<(String, String)>,
) -> Result<Response, AppError> {
    match service
        .delete_private_remote_mount_for_user(&context, &user_id, &mount_id)
        .await
    {
        Ok(()) => Ok((Resp::ok_default()).into_response()),
        Err(error) => Err(app_error_from_file_operation(
            error.to_string(),
            context.request_id.to_owned(),
            context.client_ip.to_owned(),
        )),
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/file/admin/mounts/{user_id}/{mount_id}/sync",
    responses((status = 200, description = "Mount sync started for user", body = Resp)),
    security(("jwt" = []))
)]
pub async fn admin_sync_mount(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    Path((user_id, mount_id)): Path<(String, String)>,
) -> Result<Response, AppError> {
    match service
        .sync_private_remote_mount_for_user(&context, &user_id, &mount_id)
        .await
    {
        Ok(result) => Ok((Resp::ok_with_data(
            context.request_id.to_owned(),
            context.client_ip.to_owned(),
            to_mount_dto(result),
        ))
        .into_response()),
        Err(error) => Err(app_error_from_file_operation(
            error.to_string(),
            context.request_id.to_owned(),
            context.client_ip.to_owned(),
        )),
    }
}
