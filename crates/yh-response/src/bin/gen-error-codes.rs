#![cfg_attr(feature = "ts-export", allow(unused_imports))]

fn main() {
    let output_dir = std::env::args()
        .nth(1)
        .unwrap_or_else(|| {
            let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));

            let mut dir = manifest_dir.to_path_buf();
            dir.pop();
            dir.pop();
            dir.join("frontends/src/generated")
                .to_string_lossy()
                .to_string()
        });

    let content = yh_response::error::generate_error_codes_ts();

    let out_path = std::path::Path::new(&output_dir).join("error-codes.ts");
    std::fs::write(&out_path, &content).expect("Failed to write error-codes.ts");

    eprintln!("Generated: {}", out_path.display());
}
