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
use std::sync::Arc;
use utoipa::ToSchema;
use yh_api_middlewares::request_context::RequestContext;
use yh_response::{AppError, Resp};

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RemoteMountDto {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub backend_name: Option<String>,
    pub local_path: Option<String>,
    pub mount_dir: String,
    pub quota_bytes: i64,
    pub storage_used: i64,
    pub enable: bool,
    pub last_sync_at: Option<String>,
    pub last_sync_status: Option<String>,
    pub last_error: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct StorageBackendDto {
    pub name: String,
    pub driver: String,
    pub enable_recycle_bin: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RemoteMountPolicyDto {
    pub max_mounts: usize,
    pub current_mounts: usize,
    pub default_quota_bytes: i64,
    pub available_backends: Vec<StorageBackendDto>,
    pub user_local_mount_bases: Vec<String>,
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
pub struct AdminRemoteMountUserRecordDto {
    pub user: AdminRemoteMountUserDto,
    pub policy: RemoteMountPolicyDto,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AdminRemoteMountListDto {
    pub items: Vec<AdminRemoteMountRecordDto>,
    pub users: Vec<AdminRemoteMountUserRecordDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RemoteMountUpsertRequest {
    pub name: String,
    pub kind: String,
    pub backend_name: Option<String>,
    pub local_path: Option<String>,
    pub mount_dir: String,
    pub quota_bytes: i64,
    pub enable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct MountSyncRequest {
    pub source_mount_id: String,
    pub target_mount_id: String,
    pub mode: String,
}

fn to_mount_input(req: RemoteMountUpsertRequest) -> PrivateRemoteMountInput {
    PrivateRemoteMountInput {
        name: req.name,
        kind: req.kind,
        backend_name: req.backend_name,
        local_path: req.local_path,
        mount_dir: req.mount_dir,
        quota_bytes: req.quota_bytes,
        enable: req.enable,
    }
}

fn to_mount_dto(
    snapshot: yh_filemanager_vfs_storage_hub::business::RemoteMountSnapshot,
) -> RemoteMountDto {
    RemoteMountDto {
        id: snapshot.model.id,
        name: snapshot.model.name,
        kind: snapshot.model.kind,
        backend_name: snapshot.model.backend_name,
        local_path: snapshot.model.local_path,
        mount_dir: snapshot.model.mount_dir,
        quota_bytes: snapshot.model.quota_bytes,
        storage_used: snapshot.model.storage_used,
        enable: snapshot.model.enable,
        last_sync_at: snapshot.model.last_sync_at.map(|value| value.to_rfc3339()),
        last_sync_status: snapshot.model.last_sync_status,
        last_error: snapshot.model.last_error,
        created_at: snapshot.model.created_at.to_rfc3339(),
        updated_at: snapshot.model.updated_at.to_rfc3339(),
    }
}

fn to_policy_dto(policy: RemoteMountPolicySnapshot) -> RemoteMountPolicyDto {
    RemoteMountPolicyDto {
        max_mounts: policy.max_mounts,
        current_mounts: policy.current_mounts,
        default_quota_bytes: policy.default_quota_bytes,
        available_backends: policy
            .available_backends
            .into_iter()
            .map(|backend| StorageBackendDto {
                name: backend.name,
                driver: backend.driver,
                enable_recycle_bin: backend.enable_recycle_bin,
            })
            .collect(),
        user_local_mount_bases: policy.user_local_mount_bases,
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
        users: result
            .users
            .into_iter()
            .map(|record| AdminRemoteMountUserRecordDto {
                user: AdminRemoteMountUserDto {
                    user_id: record.user.user_id,
                    username: record.user.username,
                    role_id: record.user.role_id,
                },
                policy: to_policy_dto(record.policy),
            })
            .collect(),
    }
}

fn ok_data<T: Serialize>(context: &RequestContext, data: T) -> Response {
    Resp::ok_with_data(
        context.request_id.to_owned(),
        context.client_ip.to_owned(),
        data,
    )
    .into_response()
}

fn err_response(context: &RequestContext, error: anyhow::Error) -> AppError {
    app_error_from_file_operation(
        error.to_string(),
        context.request_id.to_owned(),
        context.client_ip.to_owned(),
    )
}

#[utoipa::path(get, path = "/api/v1/file/mounts", operation_id = "list_mounts", responses((status = 200, description = "Mounts", body = Resp)), security(("jwt" = [])))]
pub async fn list_mounts(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
) -> Result<Response, AppError> {
    match service.list_private_remote_mounts(&context).await {
        Ok(result) => Ok(ok_data(&context, to_list_dto(result))),
        Err(error) => Err(err_response(&context, error)),
    }
}

#[utoipa::path(post, path = "/api/v1/file/mounts", request_body = RemoteMountUpsertRequest, responses((status = 200, description = "Mount created", body = Resp)), security(("jwt" = [])))]
pub async fn create_mount(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    Json(req): Json<RemoteMountUpsertRequest>,
) -> Result<Response, AppError> {
    match service.create_private_remote_mount(&context, to_mount_input(req)).await {
        Ok(result) => Ok(ok_data(&context, to_mount_dto(result))),
        Err(error) => Err(err_response(&context, error)),
    }
}

#[utoipa::path(put, path = "/api/v1/file/mounts/{mount_id}", request_body = RemoteMountUpsertRequest, responses((status = 200, description = "Mount updated", body = Resp)), security(("jwt" = [])))]
pub async fn update_mount(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    Path(mount_id): Path<String>,
    Json(req): Json<RemoteMountUpsertRequest>,
) -> Result<Response, AppError> {
    match service.update_private_remote_mount(&context, &mount_id, to_mount_input(req)).await {
        Ok(result) => Ok(ok_data(&context, to_mount_dto(result))),
        Err(error) => Err(err_response(&context, error)),
    }
}

#[utoipa::path(delete, path = "/api/v1/file/mounts/{mount_id}", responses((status = 200, description = "Mount deleted", body = Resp)), security(("jwt" = [])))]
pub async fn delete_mount(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    Path(mount_id): Path<String>,
) -> Result<Response, AppError> {
    match service.delete_private_remote_mount(&context, &mount_id).await {
        Ok(()) => Ok(Resp::ok_default().into_response()),
        Err(error) => Err(err_response(&context, error)),
    }
}

#[utoipa::path(post, path = "/api/v1/file/mounts/sync", request_body = MountSyncRequest, responses((status = 200, description = "Manual sync between two mounts finished", body = Resp)), security(("jwt" = [])))]
pub async fn sync_mounts(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    Json(req): Json<MountSyncRequest>,
) -> Result<Response, AppError> {
    match service
        .sync_between_mounts(&context, &req.source_mount_id, &req.target_mount_id, &req.mode)
        .await
    {
        Ok(()) => Ok(Resp::ok_default().into_response()),
        Err(error) => Err(err_response(&context, error)),
    }
}

#[utoipa::path(get, path = "/api/v1/file/admin/mounts", operation_id = "admin_list_mounts", responses((status = 200, description = "All user mounts", body = Resp)), security(("jwt" = [])))]
pub async fn admin_list_mounts(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
) -> Result<Response, AppError> {
    match service.list_all_private_remote_mounts(&context).await {
        Ok(result) => Ok(ok_data(&context, to_admin_list_dto(result))),
        Err(error) => Err(err_response(&context, error)),
    }
}

#[utoipa::path(post, path = "/api/v1/file/admin/mounts/{user_id}", request_body = RemoteMountUpsertRequest, responses((status = 200, description = "Mount created for user", body = Resp)), security(("jwt" = [])))]
pub async fn admin_create_mount(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    Path(user_id): Path<String>,
    Json(req): Json<RemoteMountUpsertRequest>,
) -> Result<Response, AppError> {
    match service.create_private_remote_mount_for_user(&context, &user_id, to_mount_input(req)).await {
        Ok(result) => Ok(ok_data(&context, to_mount_dto(result))),
        Err(error) => Err(err_response(&context, error)),
    }
}

#[utoipa::path(put, path = "/api/v1/file/admin/mounts/{user_id}/{mount_id}", request_body = RemoteMountUpsertRequest, responses((status = 200, description = "Mount updated for user", body = Resp)), security(("jwt" = [])))]
pub async fn admin_update_mount(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    Path((user_id, mount_id)): Path<(String, String)>,
    Json(req): Json<RemoteMountUpsertRequest>,
) -> Result<Response, AppError> {
    match service.update_private_remote_mount_for_user(&context, &user_id, &mount_id, to_mount_input(req)).await {
        Ok(result) => Ok(ok_data(&context, to_mount_dto(result))),
        Err(error) => Err(err_response(&context, error)),
    }
}

#[utoipa::path(delete, path = "/api/v1/file/admin/mounts/{user_id}/{mount_id}", responses((status = 200, description = "Mount deleted for user", body = Resp)), security(("jwt" = [])))]
pub async fn admin_delete_mount(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    Path((user_id, mount_id)): Path<(String, String)>,
) -> Result<Response, AppError> {
    match service.delete_private_remote_mount_for_user(&context, &user_id, &mount_id).await {
        Ok(()) => Ok(Resp::ok_default().into_response()),
        Err(error) => Err(err_response(&context, error)),
    }
}

#[utoipa::path(post, path = "/api/v1/file/admin/mounts/{user_id}/sync", request_body = MountSyncRequest, responses((status = 200, description = "Manual sync finished for user", body = Resp)), security(("jwt" = [])))]
pub async fn admin_sync_mounts(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    Path(user_id): Path<String>,
    Json(req): Json<MountSyncRequest>,
) -> Result<Response, AppError> {
    match service
        .sync_between_mounts_for_user(&context, &user_id, &req.source_mount_id, &req.target_mount_id, &req.mode)
        .await
    {
        Ok(()) => Ok(Resp::ok_default().into_response()),
        Err(error) => Err(err_response(&context, error)),
    }
}
