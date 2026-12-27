use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|value| value.parent())
        .ok_or("Failed to resolve workspace root")?
        .to_path_buf();
    let frontends_dir = root.join("frontends");

    let openapi = fileuni_lib::router::get_all_api_docs();
    std::fs::write(
        frontends_dir.join("openapi.json"),
        serde_json::to_string_pretty(&openapi)?,
    )?;

    Ok(())
}
