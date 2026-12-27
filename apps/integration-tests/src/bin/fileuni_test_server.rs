use std::sync::Arc;

use fileuni_lib::{ServerCore, prepare_runtime_paths};

#[tokio::main(flavor = "multi_thread")]
async fn main() {
    if let Err(error) = run().await {
        eprintln!("fileuni_test_server failed: {error}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), String> {
    let runtime_dir = parse_runtime_dir()?;
    let paths = prepare_runtime_paths(Some(&runtime_dir), true).await?;
    let server = Arc::new(ServerCore::new(&paths.config_path));
    server.start().await
}

fn parse_runtime_dir() -> Result<String, String> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "-R" || arg == "--runtime-dir" {
            let value = args
                .next()
                .ok_or_else(|| "missing value for runtime directory argument".to_string())?;
            if value.trim().is_empty() {
                return Err("runtime directory path cannot be empty".to_string());
            }
            return Ok(value);
        }
    }

    Err("fileuni_test_server requires -R/--runtime-dir <DIR>".to_string())
}
