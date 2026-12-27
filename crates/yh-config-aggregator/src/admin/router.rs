use crate::admin::handler::{
    check_db_connection_handler, check_kv_connection_handler, config_save, config_test,
    diagnose_external_tools_handler, get_all_configs, get_config_notes, get_config_raw,
    probe_external_tool_handler, probe_media_backend_handler, update_config, update_config_raw,
};
use axum::{
    Router,
    routing::{get, post},
};
pub fn create_router() -> Router {
    Router::new()
        .route("/config", get(get_all_configs).put(update_config))
        .route("/config/raw", get(get_config_raw).put(update_config_raw))
        .route("/config/notes", get(get_config_notes))
        .route("/config/test", post(config_test))
        .route("/config/save", post(config_save))
        .route("/config/check-db", post(check_db_connection_handler))
        .route("/config/check-kv", post(check_kv_connection_handler))
        .route(
            "/config/external-tools/diagnose",
            post(diagnose_external_tools_handler),
        )
        .route(
            "/config/external-tools/probe",
            post(probe_external_tool_handler),
        )
        .route(
            "/config/media-backend/probe",
            post(probe_media_backend_handler),
        )
}
