use crate::admin::handler::{
    ConfigNoteEntry, ConfigNotesResponse, ConfigOpReq, ConfigRawResponse, ConfigSaveResponse,
    ConfigTestResponse, UpdateConfigRawReq, UpdateConfigReq,
};
use crate::config_runtime_checks::{DbCheckRequest, KvCheckRequest};
use utoipa::OpenApi;
#[derive(OpenApi)]
#[openapi(
    paths(
        crate::capabilities::get_capabilities,
        crate::admin::handler::get_all_configs,
        crate::admin::handler::update_config,
        crate::admin::handler::get_config_raw,
        crate::admin::handler::update_config_raw,
        crate::admin::handler::get_config_notes,
        crate::admin::handler::config_test,
        crate::admin::handler::config_save,
        crate::admin::handler::check_db_connection_handler,
        crate::admin::handler::check_kv_connection_handler,
        crate::admin::handler::diagnose_external_tools_handler,
        crate::admin::handler::probe_external_tool_handler,
        crate::admin::handler::probe_media_backend_handler,
    ),
    components(
        schemas(
            UpdateConfigReq,
            UpdateConfigRawReq,
            ConfigRawResponse,
            ConfigNoteEntry,
            ConfigNotesResponse,
            ConfigOpReq,
            ConfigTestResponse,
            ConfigSaveResponse,
            crate::capabilities::SystemCapabilities,
            DbCheckRequest,
            KvCheckRequest,
            crate::external_tools::ExternalToolDiagnoseReq,
            crate::external_tools::ExternalToolDiagnoseResponse,
            crate::external_tools::ExternalToolDiagnosticItem,
            crate::external_tools::ExternalToolProbeReq,
            crate::external_tools::ExternalToolProbeResponse,
            crate::external_tools::MediaBackendProbeReq,
            crate::external_tools::MediaBackendProbeResponse,
        )
    ),
    tags(
        (name = "system-config", description = "System configuration management endpoints")
    )
)]
pub struct ConfigApiDoc;
impl ConfigApiDoc {
    pub fn openapi() -> utoipa::openapi::OpenApi {
        <Self as utoipa::OpenApi>::openapi()
    }
}
