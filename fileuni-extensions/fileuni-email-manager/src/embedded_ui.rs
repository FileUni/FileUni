use axum::response::Html;

pub const INDEX_HTML: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/embedded-ui/index.html"
));

pub fn embedded_ui_manifest() -> serde_json::Value {
    serde_json::json!({
        "embedded": true,
        "entry": "embedded-ui/index.html",
        "bytes": INDEX_HTML.len(),
        "generator": "inline-html",
    })
}

pub async fn serve_embedded_ui() -> Html<&'static str> {
    Html(INDEX_HTML)
}
