use super::common::UserApi;
use crate::models::{
    AddBlacklistRequest, AdminCreateUserRequest, AdminResetPasswordRequest, AdminUpdateUserRequest,
    AdminUserListQuery, CreateUserRequest, PermissionCatalogItem, RemoveBlacklistRequest,
    RolePermissionView, UpdateRolePermissionsRequest,
    UpdateUserPermissionsRequest, UserPermissionOverrideItem, UserResponse,
};
use crate::services::UserService;
use axum::{
    extract::{Json as AxumJson, Path, Query, State},
    response::Json,
};
use serde::Deserialize;
use std::sync::Arc;
use yh_response::{AppError, Resp, error::ErrorCode};


#[derive(Debug, Deserialize, utoipa::ToSchema, utoipa::IntoParams)]
pub struct AdminUpdateRoleQuery {

    pub role_id: i16,
}
#[derive(Debug, Deserialize, utoipa::ToSchema, utoipa::IntoParams)]
pub struct RolePathParam {
    pub role_id: i16,
}
#[derive(Debug, Deserialize, utoipa::ToSchema, utoipa::IntoParams)]
pub struct UserPathParam {
    pub user_id: String,
}
use axum::Extension;
use yh_api_middlewares::RequestContext;

#[utoipa::path(
    get,
    path = "/api/v1/users/admin/users/{user_id}",
    params(
        ("user_id" = String, Path, description = "User ID")
    ),
    responses(
        (status = 200, description = "User details retrieved successfully", body = Resp),
        (status = 401, description = "Unauthorized", body = Resp),
        (status = 403, description = "Forbidden", body = Resp),
        (status = 404, description = "User not found", body = Resp)
    ),
    security(
        ("jwt" = [])
    )
)]
pub async fn admin_get_user(
    State(state): State<Arc<UserApi>>,
    Extension(ctx): Extension<RequestContext>,
    Path(user_id): Path<String>,
) -> Result<Json<Resp>, AppError> {
    yh_console_log::yhlog("info", &format!("Admin get user detail: {}", user_id));
    let parsed_user_id = crate::utils::parse_user_id(&user_id)
        .map_err(|e| state.error(&ctx, ErrorCode::InvalidUserId, e))?;
    match UserService::get_user_by_id(state.db.as_ref(), parsed_user_id).await {
        Ok(Some(user)) => {
            let user_response = UserResponse::from(user);
            Ok(state.create_success_response_ctx(&ctx, user_response))
        }
        Ok(None) => Err(state.error(&ctx, ErrorCode::UserNotFound, "User not found")),
        Err(e) => {
            yh_console_log::yhlog("error", &format!("Admin get user failed: {}", e));
            Err(state.error(
                &ctx,
                ErrorCode::UserDataAccessFailed,
                "Failed to retrieve user information",
            ))
        }
    }
}

#[utoipa::path(
    get,
    path = "/api/v1/users/admin/users",
    params(AdminUserListQuery),
    responses(
        (status = 200, description = "User list retrieved successfully", body = Resp),
        (status = 401, description = "Unauthorized", body = Resp),
        (status = 403, description = "Forbidden - Admin access required", body = Resp)
    ),
    security(
        ("jwt" = [])
    )
)]
pub async fn admin_list_users(
    State(state): State<Arc<UserApi>>,
    Extension(ctx): Extension<RequestContext>,
    Query(query): Query<AdminUserListQuery>,
) -> Result<Json<Resp>, AppError> {
    yh_console_log::yhlog("info", "Process admin list users request");
    let page = query.page.unwrap_or(1);
    let page_size = query.page_size.unwrap_or(20);
    let include_deleted = query.include_deleted.unwrap_or(false);
    if page == 0 {
        return Err(state.error(
            &ctx,
            ErrorCode::InvalidParameter,
            "Page number must be greater than 0",
        ));
    }
    if page_size == 0 || page_size > 100 {
        return Err(state.error(
            &ctx,
            ErrorCode::InvalidParameter,
            "Page size must be between 1 and 100",
        ));
    }
    match UserService::admin_get_users_list(
        state.db.as_ref(),
        page,
        page_size,
        include_deleted,
        query.keyword.as_deref(),
        query.status.as_deref(),
        query.role_id,
    )
    .await
    {
        Ok((users, total)) => {
            let user_responses: Vec<UserResponse> =
                users.into_iter().map(UserResponse::from).collect();
            let response_data = serde_json::json!({
                "users": user_responses,
                "page": page,
                "page_size": page_size,
                "total": total,
                "has_more": (page * page_size) < total
            });
            Ok(state.create_success_response_ctx(&ctx, response_data))
        }
        Err(e) => {
            yh_console_log::yhlog("error", &format!("Admin list users failed: {}", e));
            Err(state.error(
                &ctx,
                ErrorCode::UserDataAccessFailed,
                "Failed to retrieve user list",
            ))
        }
    }
}

#[utoipa::path(
    delete,
    path = "/api/v1/users/admin/users/{user_id}",
    params(
        ("user_id" = String, Path, description = "User ID to delete")
    ),
    responses(
        (status = 200, description = "User deleted successfully", body = Resp),
        (status = 401, description = "Unauthorized", body = Resp),
        (status = 403, description = "Forbidden - Admin access required", body = Resp),
        (status = 404, description = "User not found", body = Resp)
    ),
    security(
        ("jwt" = [])
    )
)]
pub async fn admin_delete_user(
    State(state): State<Arc<UserApi>>,
    Extension(ctx): Extension<RequestContext>,
    Path(user_id): Path<String>,
) -> Result<Json<Resp>, AppError> {
    let admin_user_info = ctx.user_info.as_ref().ok_or_else(|| {
        state.error(
            &ctx,
            ErrorCode::UserContextMissing,
            "Admin user information missing",
        )
    })?;
    let parsed_user_id = crate::utils::parse_user_id(&user_id)
        .map_err(|e| state.error(&ctx, ErrorCode::InvalidUserId, e))?;
    if admin_user_info.user_id.as_ref() == user_id {
        return Err(state.error(
            &ctx,
            ErrorCode::InvalidParameter,
            "Cannot delete your own account",
        ));
    }
    match UserService::soft_delete_user(
        state.db.as_ref(),
        parsed_user_id,
        admin_user_info.username.as_deref(),
    )
    .await
    {
        Ok(true) => {
            let response_data = serde_json::json!({
                "user_id": user_id,
                "deleted": true,
                "message": "User deleted successfully"
            });
            Ok(state.create_success_response_ctx(&ctx, response_data))
        }
        Ok(false) => Err(state.error(
            &ctx,
            ErrorCode::UserNotFound,
            "User not found or already deleted",
        )),
        Err(e) => {
            yh_console_log::yhlog("error", &format!("Admin delete user failed: {}", e));
            Err(state.error(
                &ctx,
                ErrorCode::UserOperationFailed,
                "Failed to delete user",
            ))
        }
    }
}

#[utoipa::path(
    put,
    path = "/api/v1/users/admin/users/{user_id}/role",
    params(
        ("user_id" = String, Path, description = "User ID to update"),
        AdminUpdateRoleQuery
    ),
    responses(
        (status = 200, description = "User role updated successfully", body = Resp),
        (status = 401, description = "Unauthorized", body = Resp),
        (status = 403, description = "Forbidden - Admin access required", body = Resp),
        (status = 404, description = "User not found", body = Resp)
    ),
    security(
        ("jwt" = [])
    )
)]
pub async fn admin_update_user_role(
    State(state): State<Arc<UserApi>>,
    Extension(ctx): Extension<RequestContext>,
    Path(user_id): Path<String>,
    Query(role_query): Query<AdminUpdateRoleQuery>,
) -> Result<Json<Resp>, AppError> {
    let admin_user_info = ctx.user_info.as_ref().ok_or_else(|| {
        state.error(
            &ctx,
            ErrorCode::UserContextMissing,
            "Admin user information missing",
        )
    })?;
    let parsed_user_id = crate::utils::parse_user_id(&user_id)
        .map_err(|e| state.error(&ctx, ErrorCode::InvalidUserId, e))?;
    if let Err(e) =
        UserService::ensure_role_exists_for_user(state.db.as_ref(), role_query.role_id).await
    {
        return Err(state.error(&ctx, ErrorCode::InvalidParameter, e.to_string()));
    }
    if admin_user_info.user_id.as_ref() == user_id {
        return Err(state.error(
            &ctx,
            ErrorCode::InvalidParameter,
            "Cannot modify your own role",
        ));
    }
    match UserService::admin_update_user_role(
        state.db.as_ref(),
        parsed_user_id,
        role_query.role_id,
        admin_user_info.username.as_deref(),
    )
    .await
    {
        Ok(true) => {
            let roles = UserService::list_roles_with_permissions(state.db.as_ref())
                .await
                .map_err(|e| {
                    state.error(
                        &ctx,
                        ErrorCode::UserDataAccessFailed,
                        format!("Failed to load roles: {}", e),
                    )
                })?;
            let role_name = match roles
                .into_iter()
                .find(|item| item.role_id == role_query.role_id)
                .map(|item| item.name)
            {
                Some(name) => name,
                None => {
                    return Err(state.error(
                        &ctx,
                        ErrorCode::InvalidParameter,
                        "Role not found for role_id",
                    ));
                }
            };
            let response_data = serde_json::json!({
                "user_id": user_id,
                "role_id": role_query.role_id,
                "role_name": role_name,
                "updated": true,
                "message": "User role updated successfully"
            });
            Ok(state.create_success_response_ctx(&ctx, response_data))
        }
        Ok(false) => Err(state.error(
            &ctx,
            ErrorCode::UserNotFound,
            "User not found or already deleted",
        )),
        Err(e) => {
            yh_console_log::yhlog("error", &format!("Admin update user role failed: {}", e));
            Err(state.error(
                &ctx,
                ErrorCode::UserOperationFailed,
                "Failed to update user role",
            ))
        }
    }
}
#[utoipa::path(
    get,
    path = "/api/v1/users/admin/roles",
    responses(
        (status = 200, description = "Role and permission list retrieved successfully", body = Resp),
        (status = 401, description = "Unauthorized", body = Resp),
        (status = 403, description = "Forbidden", body = Resp)
    ),
    security(
        ("jwt" = [])
    )
)]
pub async fn admin_list_roles(
    State(state): State<Arc<UserApi>>,
    Extension(ctx): Extension<RequestContext>,
) -> Result<Json<Resp>, AppError> {
    let roles = UserService::list_roles_with_permissions(state.db.as_ref())
        .await
        .map_err(|e| state.error(&ctx, ErrorCode::UserDataAccessFailed, e.to_string()))?;
    let permissions = UserService::list_permissions(state.db.as_ref())
        .await
        .map_err(|e| state.error(&ctx, ErrorCode::UserDataAccessFailed, e.to_string()))?;
    let role_views = roles
        .into_iter()
        .map(|item| RolePermissionView {
            role_id: item.role_id,
            role_key: item.role_key,
            name: item.name,
            description: item.description,
            is_system: item.is_system,
            default_storage_quota: item.default_storage_quota,
            permission_keys: item.permission_keys,
        })
        .collect::<Vec<_>>();
    let permission_views = permissions
        .into_iter()
        .map(|item| PermissionCatalogItem {
            perm_key: item.perm_key,
            module_key: item.module_key,
            desc_zh: item.desc_zh,
            desc_en: item.desc_en,
        })
        .collect::<Vec<_>>();
    let response_data = serde_json::json!({
        "roles": role_views,
        "permissions": permission_views
    });
    Ok(state.create_success_response_ctx(&ctx, response_data))
}
#[utoipa::path(
    put,
    path = "/api/v1/users/admin/roles/{role_id}/permissions",
    params(
        ("role_id" = i16, Path, description = "Role ID")
    ),
    request_body = UpdateRolePermissionsRequest,
    responses(
        (status = 200, description = "Role permissions updated successfully", body = Resp),
        (status = 400, description = "Bad Request", body = Resp),
        (status = 401, description = "Unauthorized", body = Resp),
        (status = 403, description = "Forbidden", body = Resp)
    ),
    security(
        ("jwt" = [])
    )
)]
pub async fn admin_update_role_permissions(
    State(state): State<Arc<UserApi>>,
    Extension(ctx): Extension<RequestContext>,
    Path(path): Path<RolePathParam>,
    AxumJson(request): AxumJson<UpdateRolePermissionsRequest>,
) -> Result<Json<Resp>, AppError> {
    UserService::update_role_permissions(state.db.as_ref(), path.role_id, &request)
        .await
        .map_err(|e| state.error(&ctx, ErrorCode::InvalidParameter, e.to_string()))?;
    let response_data = serde_json::json!({
        "role_id": path.role_id,
        "updated": true
    });
    Ok(state.create_success_response_ctx(&ctx, response_data))
}
#[utoipa::path(
    get,
    path = "/api/v1/users/admin/users/{user_id}/permissions",
    params(
        ("user_id" = String, Path, description = "User ID")
    ),
    responses(
        (status = 200, description = "User permission overrides retrieved successfully", body = Resp)
    ),
    security(
        ("jwt" = [])
    )
)]
pub async fn admin_get_user_permissions(
    State(state): State<Arc<UserApi>>,
    Extension(ctx): Extension<RequestContext>,
    Path(path): Path<UserPathParam>,
) -> Result<Json<Resp>, AppError> {
    let parsed_user_id = crate::utils::parse_user_id(&path.user_id)
        .map_err(|e| state.error(&ctx, ErrorCode::InvalidUserId, e))?;
    let user = UserService::get_user_by_id(state.db.as_ref(), parsed_user_id)
        .await
        .map_err(|e| state.error(&ctx, ErrorCode::UserDataAccessFailed, e.to_string()))?;
    let user = user.ok_or_else(|| state.error(&ctx, ErrorCode::UserNotFound, "User not found"))?;
    let permissions = UserService::list_permissions(state.db.as_ref())
        .await
        .map_err(|e| state.error(&ctx, ErrorCode::UserDataAccessFailed, e.to_string()))?;
    let overrides = UserService::list_user_permission_overrides(state.db.as_ref(), &path.user_id)
        .await
        .map_err(|e| state.error(&ctx, ErrorCode::UserDataAccessFailed, e.to_string()))?;
    let entitlements =
        UserService::resolve_entitlements(state.db.as_ref(), &path.user_id, user.role_id)
            .await
            .map_err(|e| state.error(&ctx, ErrorCode::UserDataAccessFailed, e.to_string()))?;
    let response_data = serde_json::json!({
        "catalog": permissions.into_iter().map(|item| PermissionCatalogItem {
            perm_key: item.perm_key,
            module_key: item.module_key,
            desc_zh: item.desc_zh,
            desc_en: item.desc_en,
        }).collect::<Vec<_>>(),
        "overrides": overrides.into_iter().map(|item| UserPermissionOverrideItem {
            perm_key: item.perm_key,
            effect: item.effect,
        }).collect::<Vec<_>>(),
        "effective_permissions": entitlements.permissions,
    });
    Ok(state.create_success_response_ctx(&ctx, response_data))
}
#[utoipa::path(
    put,
    path = "/api/v1/users/admin/users/{user_id}/permissions",
    params(
        ("user_id" = String, Path, description = "User ID")
    ),
    request_body = UpdateUserPermissionsRequest,
    responses(
        (status = 200, description = "User permission overrides updated successfully", body = Resp)
    ),
    security(
        ("jwt" = [])
    )
)]
pub async fn admin_update_user_permissions(
    State(state): State<Arc<UserApi>>,
    Extension(ctx): Extension<RequestContext>,
    Path(path): Path<UserPathParam>,
    AxumJson(request): AxumJson<UpdateUserPermissionsRequest>,
) -> Result<Json<Resp>, AppError> {
    let admin_user_info = ctx.user_info.as_ref().ok_or_else(|| {
        state.error(
            &ctx,
            ErrorCode::UserContextMissing,
            "Admin user information missing",
        )
    })?;
    let parsed_user_id = crate::utils::parse_user_id(&path.user_id)
        .map_err(|e| state.error(&ctx, ErrorCode::InvalidUserId, e))?;
    let _user = UserService::get_user_by_id(state.db.as_ref(), parsed_user_id)
        .await
        .map_err(|e| state.error(&ctx, ErrorCode::UserDataAccessFailed, e.to_string()))?;
    if _user.is_none() {
        return Err(state.error(&ctx, ErrorCode::UserNotFound, "User not found"));
    }
    let overrides = request
        .overrides
        .into_iter()
        .map(|item| (item.perm_key, item.effect))
        .collect::<Vec<_>>();
    UserService::replace_user_permission_overrides(
        state.db.as_ref(),
        &path.user_id,
        &overrides,
        admin_user_info.username.as_deref(),
    )
    .await
    .map_err(|e| state.error(&ctx, ErrorCode::UserOperationFailed, e.to_string()))?;
    let response_data = serde_json::json!({
        "user_id": path.user_id,
        "updated": true
    });
    Ok(state.create_success_response_ctx(&ctx, response_data))
}

#[utoipa::path(
    post,
    path = "/api/v1/users/admin/users",
    request_body = AdminCreateUserRequest,
    responses(
        (status = 200, description = "User created successfully", body = Resp),
        (status = 400, description = "Bad Request", body = Resp),
        (status = 401, description = "Unauthorized", body = Resp),
        (status = 403, description = "Forbidden", body = Resp)
    ),
    security(
        ("jwt" = [])
    )
)]
pub async fn admin_create_user(
    State(state): State<Arc<UserApi>>,
    Extension(ctx): Extension<RequestContext>,
    AxumJson(request): AxumJson<AdminCreateUserRequest>,
) -> Result<Json<Resp>, AppError> {
    let admin_user_info = ctx.user_info.as_ref().ok_or_else(|| {
        state.error(
            &ctx,
            ErrorCode::UserContextMissing,
            "Admin user information missing",
        )
    })?;
    let role_id = request.role_id;
    let create_request = CreateUserRequest {
        username: request.username,
        email: request.email,
        password: request.password,
        full_name: request.full_name,
        nickname: request.nickname,
        bio: request.bio,
        phone: request.phone,
        other_phones: request.other_phones,
        security_question: request.security_question,
        security_answer: request.security_answer,
    };
    match UserService::admin_create_user(
        state.db.as_ref(),
        create_request,
        role_id,
        admin_user_info.username.as_deref(),
    )
    .await
    {
        Ok(user) => {
            let user_response = UserResponse::from(user);
            Ok(state.create_success_response_ctx(&ctx, user_response))
        }
        Err(e) => {
            yh_console_log::yhlog("error", &format!("Admin create user failed: {}", e));
            let err_msg = e.to_string();
            let code = if err_msg.contains("Duplicate key") || err_msg.contains("already exists") {
                ErrorCode::UserAlreadyExists
            } else {
                ErrorCode::InternalError
            };
            Err(state.error(&ctx, code, err_msg))
        }
    }
}

#[utoipa::path(
    put,
    path = "/api/v1/users/admin/users/{user_id}",
    params(
        ("user_id" = String, Path, description = "User ID to update")
    ),
    request_body = AdminUpdateUserRequest,
    responses(
        (status = 200, description = "User updated successfully", body = Resp),
        (status = 400, description = "Bad Request", body = Resp),
        (status = 401, description = "Unauthorized", body = Resp),
        (status = 403, description = "Forbidden", body = Resp),
        (status = 404, description = "User not found", body = Resp)
    ),
    security(
        ("jwt" = [])
    )
)]
pub async fn admin_update_user(
    State(state): State<Arc<UserApi>>,
    Extension(ctx): Extension<RequestContext>,
    Path(user_id): Path<String>,
    AxumJson(update_request): AxumJson<crate::models::AdminUpdateUserRequest>,
) -> Result<Json<Resp>, AppError> {
    let admin_user_info = ctx.user_info.as_ref().ok_or_else(|| {
        state.error(
            &ctx,
            ErrorCode::UserContextMissing,
            "Admin user information missing",
        )
    })?;
    let parsed_user_id = crate::utils::parse_user_id(&user_id)
        .map_err(|e| state.error(&ctx, ErrorCode::InvalidUserId, e))?;
    let service_request = crate::models::UpdateUserRequest {
        full_name: update_request.full_name,
        nickname: update_request.nickname,
        bio: update_request.bio,
        phone: update_request.phone,
        other_phones: update_request.other_phones,
        email: update_request.email,
        status: update_request.status,
        role_id: update_request.role_id,
    };
    match crate::services::UserAdminService::admin_update_user(
        state.db.as_ref(),
        parsed_user_id,
        service_request,
        admin_user_info.username.as_deref(),
    )
    .await
    {
        Ok(Some(user)) => {
            let user_response = UserResponse::from(user);
            Ok(state.create_success_response_ctx(&ctx, user_response))
        }
        Ok(None) => Err(state.error(&ctx, ErrorCode::UserNotFound, "User not found")),
        Err(e) => {
            yh_console_log::yhlog("error", &format!("Admin update user failed: {}", e));
            let err_msg = e.to_string();
            let code = if err_msg.contains("already used") {
                ErrorCode::UsernameAlreadyInUse
            } else {
                ErrorCode::InternalError
            };
            Err(state.error(&ctx, code, err_msg))
        }
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/users/admin/users/{user_id}/restore",
    params(
        ("user_id" = String, Path, description = "User ID to restore")
    ),
    responses(
        (status = 200, description = "User restored successfully", body = Resp),
        (status = 400, description = "Bad Request", body = Resp),
        (status = 401, description = "Unauthorized", body = Resp),
        (status = 403, description = "Forbidden", body = Resp),
        (status = 404, description = "User not found", body = Resp)
    ),
    security(
        ("jwt" = [])
    )
)]
pub async fn admin_restore_user(
    State(state): State<Arc<UserApi>>,
    Extension(ctx): Extension<RequestContext>,
    Path(user_id): Path<String>,
) -> Result<Json<Resp>, AppError> {
    let admin_user_info = ctx.user_info.as_ref().ok_or_else(|| {
        state.error(
            &ctx,
            ErrorCode::UserContextMissing,
            "Admin user information missing",
        )
    })?;
    let parsed_user_id = crate::utils::parse_user_id(&user_id)
        .map_err(|e| state.error(&ctx, ErrorCode::InvalidUserId, e))?;
    match crate::services::UserAdminService::admin_restore_user(
        state.db.as_ref(),
        parsed_user_id,
        admin_user_info.username.as_deref(),
    )
    .await
    {
        Ok(true) => {
            let response_data = serde_json::json!({
                "user_id": user_id,
                "restored": true,
                "message": "User restored successfully"
            });
            Ok(state.create_success_response_ctx(&ctx, response_data))
        }
        Ok(false) => Err(state.error(
            &ctx,
            ErrorCode::UserNotFound,
            "User not found or not deleted",
        )),
        Err(e) => {
            yh_console_log::yhlog("error", &format!("Admin restore user failed: {}", e));
            Err(state.error(
                &ctx,
                ErrorCode::UserOperationFailed,
                "Failed to restore user",
            ))
        }
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/users/admin/blacklist",
    request_body = AddBlacklistRequest,
    responses(
        (status = 200, description = "Blacklist item added successfully", body = Resp),
        (status = 400, description = "Bad Request", body = Resp),
        (status = 500, description = "Internal server error", body = Resp)
    ),
    security(
        ("jwt" = [])
    )
)]
pub async fn admin_add_blacklist(
    State(state): State<Arc<UserApi>>,
    Extension(ctx): Extension<RequestContext>,
    AxumJson(request): AxumJson<crate::models::AddBlacklistRequest>,
) -> Result<Json<Resp>, AppError> {
    let admin_user_info = ctx.user_info.as_ref().ok_or_else(|| {
        state.error(
            &ctx,
            ErrorCode::UserContextMissing,
            "Admin user information missing",
        )
    })?;
    let admin_user_id = crate::utils::parse_user_id(&admin_user_info.user_id)
        .map_err(|e| state.error(&ctx, ErrorCode::InvalidUserId, e))?;
    let guard_type = match request.guard_type.as_deref() {
        Some("blacklist") => "blacklist",
        Some("high_risk") => "high_risk",
        Some(_) => {
            return Err(state.error(
                &ctx,
                ErrorCode::InvalidParameter,
                "guard_type must be blacklist or high_risk",
            ));
        }
        None => {
            return Err(state.error(&ctx, ErrorCode::InvalidParameter, "guard_type is required"));
        }
    };
    let expires_at = match request.expires_at.as_ref() {
        Some(dt_str) => match chrono::DateTime::parse_from_rfc3339(dt_str) {
            Ok(dt) => Some(dt),
            Err(_) => match chrono::NaiveDateTime::parse_from_str(dt_str, "%Y-%m-%dT%H:%M:%S") {
                Ok(ndt) => chrono::FixedOffset::east_opt(0)
                    .map(|offset| chrono::DateTime::from_naive_utc_and_offset(ndt, offset)),
                Err(_) => None,
            },
        },
        None => None,
    };

    let _ = crate::services::BlacklistService::add_to_blacklist(
        state.db.as_ref(),
        guard_type,
        &request.blacklist_type,
        &request.value,
        admin_user_id,
        request.reason.as_deref(),
        expires_at,
    )
    .await
    .map_err(|e| {
        yh_console_log::yhlog("error", &format!("DB add blacklist failed: {}", e));
        state.error(
            &ctx,
            ErrorCode::UserOperationFailed,
            "Failed to persist blacklist item",
        )
    })?;

    if let Some(guard) = yh_safeaccess_guard::get_global_service() {
        let s_type = match request.blacklist_type.as_str() {
            "ip" => yh_safeaccess_guard::SubjectType::Ip,
            "user_id" => yh_safeaccess_guard::SubjectType::Uid,
            "client_id" => yh_safeaccess_guard::SubjectType::Cid,
            _ => {
                return Err(state.error(
                    &ctx,
                    ErrorCode::InvalidParameter,
                    "blacklist_type must be ip, user_id or client_id",
                ));
            }
        };
        let g_list_type = match guard_type {
            "high_risk" => yh_safeaccess_guard::GuardListType::HighRisk,
            "blacklist" => yh_safeaccess_guard::GuardListType::Blacklist,
            _ => {
                return Err(state.error(
                    &ctx,
                    ErrorCode::InvalidParameter,
                    "guard_type must be blacklist or high_risk",
                ));
            }
        };
        let ttl = match expires_at {
            Some(dt) => {
                let now = chrono::Utc::now();
                dt.timestamp().saturating_sub(now.timestamp()).max(0) as u64
            }
            None => 86400 * 365 * 10,
        };
        guard
            .add_to_list(
                g_list_type,
                s_type,
                &request.value,
                ttl,
                request.reason.as_deref(),
            )
            .await;
    }
    Ok(state.create_success_response_ctx(
        &ctx,
        serde_json::json!({"message": "Added to blacklist successfully"}),
    ))
}

#[utoipa::path(
    delete,
    path = "/api/v1/users/admin/blacklist",
    request_body = RemoveBlacklistRequest,
    responses(
        (status = 200, description = "Blacklist item removed successfully", body = Resp),
        (status = 400, description = "Bad Request", body = Resp),
        (status = 500, description = "Internal server error", body = Resp)
    ),
    security(
        ("jwt" = [])
    )
)]
pub async fn admin_remove_blacklist(
    State(state): State<Arc<UserApi>>,
    Extension(ctx): Extension<RequestContext>,
    AxumJson(request): AxumJson<crate::models::RemoveBlacklistRequest>,
) -> Result<Json<Resp>, AppError> {
    let guard_type = match request.guard_type.as_deref() {
        Some("blacklist") => "blacklist",
        Some("high_risk") => "high_risk",
        Some(_) => {
            return Err(state.error(
                &ctx,
                ErrorCode::InvalidParameter,
                "guard_type must be blacklist or high_risk",
            ));
        }
        None => {
            return Err(state.error(&ctx, ErrorCode::InvalidParameter, "guard_type is required"));
        }
    };

    let _ = crate::services::BlacklistService::remove_from_blacklist(
        state.db.as_ref(),
        guard_type,
        &request.blacklist_type,
        &request.value,
    )
    .await
    .map_err(|e| {
        yh_console_log::yhlog("error", &format!("DB remove blacklist failed: {}", e));
        state.error(
            &ctx,
            ErrorCode::UserOperationFailed,
            "Failed to remove blacklist item",
        )
    })?;

    if let Some(guard) = yh_safeaccess_guard::get_global_service() {
        let s_type = match request.blacklist_type.as_str() {
            "ip" => yh_safeaccess_guard::SubjectType::Ip,
            "user_id" => yh_safeaccess_guard::SubjectType::Uid,
            "client_id" => yh_safeaccess_guard::SubjectType::Cid,
            _ => {
                return Err(state.error(
                    &ctx,
                    ErrorCode::InvalidParameter,
                    "blacklist_type must be ip, user_id or client_id",
                ));
            }
        };
        let g_list_type = match guard_type {
            "high_risk" => yh_safeaccess_guard::GuardListType::HighRisk,
            "blacklist" => yh_safeaccess_guard::GuardListType::Blacklist,
            _ => {
                return Err(state.error(
                    &ctx,
                    ErrorCode::InvalidParameter,
                    "guard_type must be blacklist or high_risk",
                ));
            }
        };
        guard
            .remove_from_list(g_list_type, s_type, &request.value)
            .await;
    }
    Ok(state.create_success_response_ctx(
        &ctx,
        serde_json::json!({"message": "Removed from blacklist successfully"}),
    ))
}

#[utoipa::path(
    get,
    path = "/api/v1/users/admin/blacklist",
    params(crate::models::BlacklistQuery),
    responses(
        (status = 200, description = "Blacklist retrieved successfully", body = Resp),
        (status = 400, description = "Bad Request", body = Resp),
        (status = 500, description = "Internal server error", body = Resp)
    ),
    security(
        ("jwt" = [])
    )
)]
pub async fn admin_list_blacklist(
    State(state): State<Arc<UserApi>>,
    Extension(ctx): Extension<RequestContext>,
    Query(query): Query<crate::models::BlacklistQuery>,
) -> Result<Json<Resp>, AppError> {
    let page = query.page.unwrap_or(1);
    let page_size = query.page_size.unwrap_or(20);
    let guard_type = query.guard_type.as_deref();
    let blacklist_type = query.blacklist_type.as_deref();
    match crate::services::BlacklistService::get_blacklist(
        state.db.as_ref(),
        guard_type,
        blacklist_type,
        page,
        page_size,
    )
    .await
    {
        Ok((items, total)) => {
            let response_items: Vec<crate::models::BlacklistItemResponse> = items
                .into_iter()
                .map(|item| crate::models::BlacklistItemResponse {
                    id: item.id,
                    guard_type: item.guard_type,
                    blacklist_type: item.blacklist_type,
                    value: item.value,
                    created_by: item.created_by.to_string(),
                    created_at: item.created_at.to_string(),
                    reason: item.reason,
                    expires_at: item.expires_at.map(|dt| dt.to_rfc3339()),
                })
                .collect();
            let response_data = crate::models::BlacklistResponse {
                items: response_items,
                total,
                page,
                page_size,
            };
            Ok(state.create_success_response_ctx(&ctx, response_data))
        }
        Err(e) => {
            yh_console_log::yhlog("error", &format!("List blacklist failed: {}", e));
            Err(state.error(
                &ctx,
                ErrorCode::UserDataAccessFailed,
                "Failed to retrieve blacklist",
            ))
        }
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/users/admin/users/{user_id}/reset-password",
    params(
        ("user_id" = String, Path, description = "User ID to reset password for")
    ),
    request_body = AdminResetPasswordRequest,
    responses(
        (status = 200, description = "Password reset successfully", body = Resp),
        (status = 400, description = "Bad Request", body = Resp),
        (status = 401, description = "Unauthorized", body = Resp),
        (status = 403, description = "Forbidden", body = Resp),
        (status = 404, description = "User not found", body = Resp)
    ),
    security(
        ("jwt" = [])
    )
)]
pub async fn admin_reset_password(
    State(state): State<Arc<UserApi>>,
    Extension(ctx): Extension<RequestContext>,
    Path(user_id): Path<String>,
    AxumJson(request): AxumJson<AdminResetPasswordRequest>,
) -> Result<Json<Resp>, AppError> {
    let parsed_user_id = crate::utils::parse_user_id(&user_id)
        .map_err(|e| state.error(&ctx, ErrorCode::InvalidUserId, e))?;
    let operator_id = ctx
        .user_info
        .as_ref()
        .and_then(|u| crate::utils::parse_user_id(&u.user_id).ok());
    let operator_username = ctx.user_info.as_ref().and_then(|u| u.username.as_deref());
    match crate::services::UserAdminService::admin_reset_password(
        state.db.as_ref(),
        parsed_user_id,
        &request.new_password,
        operator_id,
        operator_username,
    )
    .await
    {
        Ok(true) => Ok(state.create_success_response_ctx(
            &ctx,
            serde_json::json!({"message": "Password reset successfully"}),
        )),
        Ok(false) => Err(state.error(&ctx, ErrorCode::UserNotFound, "User not found")),
        Err(e) => {
            yh_console_log::yhlog("error", &format!("Admin reset password failed: {}", e));
            Err(state.error(
                &ctx,
                ErrorCode::UserOperationFailed,
                format!("Failed to reset password: {}", e),
            ))
        }
    }
}
