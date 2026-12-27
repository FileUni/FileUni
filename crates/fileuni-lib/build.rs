use std::{fs, path::Path};

fn emit_rerun_if_changed(path: &Path) -> std::io::Result<()> {
    println!("cargo:rerun-if-changed={}", path.display());

    if path.is_dir() {
        for entry in fs::read_dir(path)? {
            emit_rerun_if_changed(&entry?.path())?;
        }
    }

    Ok(())
}

fn main() {
    let frontend_root = Path::new("../../frontends");
    let frontend_dist = Path::new("../../frontends/dist");


    println!("cargo:rerun-if-changed={}", frontend_root.display());

    if !frontend_dist.exists() {
        println!(
            "cargo:warning=frontend dist directory '{}' was not found during build",
            frontend_dist.display()
        );
        return;
    }

    emit_rerun_if_changed(frontend_dist)
        .expect("failed to watch frontend dist files for rust-embed rebuilds");
}
