use axum::{Json, http::StatusCode, response::IntoResponse};
use yh_response::Resp;

#[utoipa::path(
    get,
    path = "/api/v1/admin/zerotier-embedded/status",
    tag = "zerotier-embedded",
    responses((status = 200, description = "Get ZeroTier runtime status", body = crate::state::ZeroTierRuntimeSnapshot))
)]
pub async fn get_status_handler() -> impl IntoResponse {
    Resp::ok_with_data("", "", crate::runtime::get_runtime_snapshot())
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/zerotier-embedded/join",
    tag = "zerotier-embedded",
    responses(
        (status = 200, description = "Trigger a manual ZeroTier join attempt", body = crate::state::ZeroTierRuntimeSnapshot),
        (status = 400, description = "Join request failed", body = yh_response::Resp)
    )
)]
pub async fn join_handler() -> impl IntoResponse {
    trigger_connect_handler().await
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/zerotier-embedded/reconnect",
    tag = "zerotier-embedded",
    responses(
        (status = 200, description = "Trigger a ZeroTier reconnect attempt", body = crate::state::ZeroTierRuntimeSnapshot),
        (status = 400, description = "Reconnect request failed", body = yh_response::Resp)
    )
)]
pub async fn reconnect_handler() -> impl IntoResponse {
    trigger_connect_handler().await
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/zerotier-embedded/disconnect",
    tag = "zerotier-embedded",
    responses(
        (status = 200, description = "Disconnect current ZeroTier runtime", body = crate::state::ZeroTierRuntimeSnapshot),
        (status = 400, description = "Disconnect request failed", body = yh_response::Resp)
    )
)]
pub async fn disconnect_handler() -> impl IntoResponse {
    let Some(runtime) = crate::runtime::get_zerotier_runtime() else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(Resp::err(
                503,
                "",
                "",
                "ZeroTier runtime is not initialized",
            )),
        )
            .into_response();
    };

    match runtime.trigger_manual_disconnect().await {
        Ok(snapshot) => Resp::ok_with_data("", "", snapshot).into_response(),
        Err(error) => (
            StatusCode::BAD_REQUEST,
            Json(Resp::err_with_data(
                "",
                "",
                "ZEROTIER_DISCONNECT_FAILED",
                error,
                runtime.snapshot(),
            )),
        )
            .into_response(),
    }
}

async fn trigger_connect_handler() -> impl IntoResponse {
    let Some(runtime) = crate::runtime::get_zerotier_runtime() else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(Resp::err(
                503,
                "",
                "",
                "ZeroTier runtime is not initialized",
            )),
        )
            .into_response();
    };

    match runtime.trigger_manual_connect().await {
        Ok(snapshot) => Resp::ok_with_data("", "", snapshot).into_response(),
        Err(error) => (
            StatusCode::BAD_REQUEST,
            Json(Resp::err_with_data(
                "",
                "",
                "ZEROTIER_CONNECT_FAILED",
                error,
                runtime.snapshot(),
            )),
        )
            .into_response(),
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/zerotier-embedded/keypair/generate",
    tag = "zerotier-embedded",
    responses((status = 200, description = "Generate ZeroTier keypair", body = crate::state::ZeroTierGenerateKeypairResponse))
)]
pub async fn generate_keypair_handler() -> impl IntoResponse {
    match crate::identity::generate_keypair() {
        Ok(data) => Resp::ok_with_data("", "", data).into_response(),
        Err(error) => Resp::err(500, "", "", error).into_response(),
    }
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/zerotier-embedded/support-matrix",
    tag = "zerotier-embedded",
    responses((status = 200, description = "Get supported protocol matrix", body = [crate::state::ZeroTierSupportMatrixItem]))
)]
pub async fn get_support_matrix_handler() -> impl IntoResponse {
    Resp::ok_with_data("", "", crate::runtime::get_support_matrix())
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/zerotier-embedded/plan-preview",
    tag = "zerotier-embedded",
    responses((status = 200, description = "Get ZeroTier exposure plan preview", body = [crate::state::ZeroTierExposurePlanItem]))
)]
pub async fn get_plan_preview_handler() -> impl IntoResponse {
    Resp::ok_with_data("", "", crate::runtime::get_runtime_snapshot().plan)
}
