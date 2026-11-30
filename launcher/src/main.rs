// no console window in release builds
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    open_catbox_launcher_lib::run()
}
