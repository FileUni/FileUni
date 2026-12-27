pub const INDEX_HTML: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/ui/index.html"));

pub fn embedded_ui_manifest() -> serde_json::Value {
    serde_json::json!({
        "embedded": true,
        "entry": "index.html",
        "bytes": INDEX_HTML.len(),
        "generator": "astro",
    })
}
