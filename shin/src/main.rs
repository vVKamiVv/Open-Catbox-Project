//! The game on PC (`shin.exe`, which the launcher starts); the game itself is the `shin` library. On Android the
//! `shin-android` library starts it instead.

fn main() {
    #[cfg(not(target_os = "android"))]
    {
        shin_window::init_tracing();
        shin::run(clap::Parser::parse());
    }
}
