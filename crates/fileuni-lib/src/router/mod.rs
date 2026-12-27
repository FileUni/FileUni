pub mod handlers;
pub mod list;
pub mod matrix;
pub mod nextcloud;
pub mod openapi;
pub use list::{RouterComponents, create_router};
#[cfg(debug_assertions)]
pub use openapi::get_all_api_docs;
