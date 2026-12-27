use std::path::PathBuf;

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let mut args = std::env::args().skip(1);
    let output = match args.next() {
        Some(path) => PathBuf::from(path),
        None => {
            eprintln!("usage: fileuni_tauri_runtime_fixture <runtime-dir>");
            std::process::exit(64);
        }
    };

    if let Err(error) =
        fileuni_integration_tests::tauri_test_support::create_tauri_runtime_fixture_at(&output)
            .await
    {
        eprintln!("failed to prepare tauri runtime fixture: {error}");
        std::process::exit(1);
    }
}
