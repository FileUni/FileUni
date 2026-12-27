#[allow(unused_imports)]
use crate::admin::handler::{
    __path_disconnect_handler, __path_generate_keypair_handler, __path_get_plan_preview_handler,
    __path_get_status_handler, __path_get_support_matrix_handler, __path_join_handler,
    __path_reconnect_handler,
};
use crate::state::{
    ZeroTierExposurePlanItem, ZeroTierGenerateKeypairResponse, ZeroTierRuntimeSnapshot,
    ZeroTierSupportMatrixItem,
};
use utoipa::OpenApi;

#[derive(OpenApi)]
#[openapi(
    paths(
        crate::admin::handler::get_status_handler,
        crate::admin::handler::join_handler,
        crate::admin::handler::disconnect_handler,
        crate::admin::handler::reconnect_handler,
        crate::admin::handler::generate_keypair_handler,
        crate::admin::handler::get_support_matrix_handler,
        crate::admin::handler::get_plan_preview_handler,
    ),
    components(
        schemas(
            ZeroTierRuntimeSnapshot,
            ZeroTierGenerateKeypairResponse,
            ZeroTierSupportMatrixItem,
            ZeroTierExposurePlanItem,
        )
    ),
    tags(
        (name = "zerotier-embedded", description = "Embedded ZeroTier admin endpoints")
    )
)]
pub struct ZeroTierEmbeddedApiDoc;

impl ZeroTierEmbeddedApiDoc {
    pub fn openapi() -> utoipa::openapi::OpenApi {
        <Self as utoipa::OpenApi>::openapi()
    }
}
