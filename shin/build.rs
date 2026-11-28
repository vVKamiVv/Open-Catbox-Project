fn main() {
    // Windows gives the main thread 1 MB of stack, and building the app's first scene already comes close to that;
    // 8 MB, as Linux and macOS give
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins=/STACK:8388608");
    }
}
