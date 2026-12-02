fn main() {
    // iOS builds the launcher without Tauri, into the game's app (src/ios.rs)
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("ios") {
        return;
    }
    tauri_build::build()
}
