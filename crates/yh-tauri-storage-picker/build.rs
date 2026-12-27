const COMMANDS: &[&str] = &[

    "pick_directory",
];

fn main() {
    let result = tauri_plugin::Builder::new(COMMANDS)
        .android_path("android")
        .ios_path("ios")
        .try_build();


    let is_docsrs_android = cfg!(docsrs)
        && std::env::var("TARGET")
            .map(|v| v.contains("android"))
            .unwrap_or(false);

    if !is_docsrs_android && let Err(err) = result {
        eprintln!("error: tauri plugin build failed: {err}");
        std::process::exit(1);
    }
}
