//! The game on PC (`shin.exe`, which the launcher starts); the game itself is the `shin` library. On Android the
//! `shin-android` library starts it instead.

fn main() {
    #[cfg(target_os = "ios")]
    shin::ios::main();
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        shin_window::init_tracing();
        shin::run(clap::Parser::parse());
    }
}
