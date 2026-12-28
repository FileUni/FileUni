use super::common::UserApi;
use crate::models::{
    ClientPasswordCreatedResponse, ClientPasswordItem, ClientPasswordListResponse,
    CreateClientPasswordRequest,
};
use crate::services::client_password::{ClientPasswordError, ClientPasswordService};
use axum::{
    Extension,
    extract::{Json as AxumJson, Path, State},
    http::{HeaderMap, HeaderValue, header},
    response::{IntoResponse, Json},
};
use std::sync::Arc;
use yh_api_middlewares::RequestContext;
use yh_response::{AppError, Resp, error::ErrorCode};

fn current_user_id(state: &UserApi, ctx: &RequestContext) -> Result<i64, AppError> {
    let user_info = ctx.user_info.as_ref().ok_or_else(|| {
        state.error(
            ctx,
            ErrorCode::UserContextMissing,
            "User information missing",
        )
    })?;
    crate::utils::parse_user_id(&user_info.user_id)
        .map_err(|error| state.error(ctx, ErrorCode::InvalidUserId, error))
}

fn map_client_password_error(
    state: &UserApi,
    ctx: &RequestContext,
    error: ClientPasswordError,
) -> AppError {
    let code = match error {
        ClientPasswordError::InvalidName => ErrorCode::InvalidClientPasswordName,
        ClientPasswordError::NotFound => ErrorCode::ClientPasswordNotFound,
        ClientPasswordError::LimitReached => ErrorCode::ClientPasswordLimitReached,
        ClientPasswordError::InvalidPassword => ErrorCode::InvalidPassword,
        ClientPasswordError::Internal(_) => ErrorCode::InternalError,
    };
    state.error(ctx, code, error.to_string())
}

fn no_store(json: Json<Resp>) -> impl IntoResponse {
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    (headers, json)
}

#[utoipa::path(
    get,
    path = "/api/v1/users/me/client-passwords",
    responses(
        (status = 200, description = "Client passwords", body = ClientPasswordListResponse),
        (status = 401, description = "Unauthorized", body = Resp)
    ),
    security(("jwt" = []))
)]
pub async fn list_client_passwords(
    State(state): State<Arc<UserApi>>,
    Extension(ctx): Extension<RequestContext>,
) -> Result<Json<Resp>, AppError> {
    let user_id = current_user_id(&state, &ctx)?;
    let items = ClientPasswordService::list(state.db.as_ref(), user_id)
        .await
        .map_err(|error| map_client_password_error(&state, &ctx, error))?;
    Ok(state.create_success_response_ctx(
        &ctx,
        ClientPasswordListResponse {
            items: items.into_iter().map(ClientPasswordItem::from).collect(),
        },
    ))
}

#[utoipa::path(
    post,
    path = "/api/v1/users/me/client-passwords",
    request_body = CreateClientPasswordRequest,
    responses(
        (status = 200, description = "Client password created", body = ClientPasswordCreatedResponse),
        (status = 400, description = "Invalid name, invalid password, or limit reached", body = Resp),
        (status = 401, description = "Unauthorized", body = Resp)
    ),
    security(("jwt" = []))
)]
pub async fn create_client_password(
    State(state): State<Arc<UserApi>>,
    Extension(ctx): Extension<RequestContext>,
    AxumJson(request): AxumJson<CreateClientPasswordRequest>,
) -> Result<impl IntoResponse, AppError> {
    let user_id = current_user_id(&state, &ctx)?;
    let user = crate::services::UserService::get_user_by_id(state.db.as_ref(), user_id)
        .await
        .map_err(|error| state.error(&ctx, ErrorCode::UserDataAccessFailed, error.to_string()))?
        .ok_or_else(|| state.error(&ctx, ErrorCode::UserNotFound, "User does not exist"))?;
    let created =
        ClientPasswordService::create(state.db.as_ref(), &user, &request.name, &request.password)
            .await
            .map_err(|error| map_client_password_error(&state, &ctx, error))?;
    Ok(no_store(state.create_success_response_ctx(
        &ctx,
        ClientPasswordCreatedResponse {
            id: created.id,
            name: created.name,
            password: created.password,
            created_at: created.created_at.to_rfc3339(),
            last_used_at: None,
        },
    )))
}

#[utoipa::path(
    delete,
    path = "/api/v1/users/me/client-passwords/{id}",
    params(("id" = String, Path, description = "Client password ID")),
    responses(
        (status = 200, description = "Client password revoked", body = Resp),
        (status = 401, description = "Unauthorized", body = Resp),
        (status = 404, description = "Client password not found", body = Resp)
    ),
    security(("jwt" = []))
)]
pub async fn revoke_client_password(
    State(state): State<Arc<UserApi>>,
    Extension(ctx): Extension<RequestContext>,
    Path(id): Path<String>,
) -> Result<Json<Resp>, AppError> {
    let user_id = current_user_id(&state, &ctx)?;
    ClientPasswordService::revoke(state.db.as_ref(), user_id, &id)
        .await
        .map_err(|error| map_client_password_error(&state, &ctx, error))?;
    Ok(state.create_success_response_ctx(&ctx, serde_json::json!({})))
}
