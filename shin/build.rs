fn main() {
    // Windows gives the main thread 1 MB of stack, and building the app's first scene already comes close to that;
    // 8 MB, as Linux and macOS give
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins=/STACK:8388608");
    }

    // the release version is the launcher's; the game tells it to RecompLauncher (`achievements.rs`)
    let launcher = "../launcher/Cargo.toml";
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={launcher}");
    let toml = std::fs::read_to_string(launcher).unwrap_or_default();
    // the package's version is the first
    let version = toml
        .lines()
        .find_map(|l| l.strip_prefix("version = "))
        .unwrap_or_default()
        .trim_matches('"');
    println!("cargo:rustc-env=OPEN_CATBOX_VERSION={version}");
}
