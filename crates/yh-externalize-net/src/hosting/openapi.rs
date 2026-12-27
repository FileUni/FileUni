use crate::hosting::handlers;
use utoipa::OpenApi;
#[derive(OpenApi)]
#[openapi(
    paths(
        handlers::list_sites,
        handlers::create_site,
        handlers::update_site,
        handlers::delete_site,
        handlers::test_upstream,
        handlers::reload_runtime,
    ),
    components(
        schemas(
            handlers::SitePayload,
            handlers::SiteView,
            handlers::TestUpstreamPayload,
            handlers::TestUpstreamResult,
            handlers::ReloadResult,
        )
    ),
    tags(
        (name = "ExternalizeNetHosting", description = "External network hosting management")
    )
)]
pub struct ExternalizeNetHostingApiDoc;
