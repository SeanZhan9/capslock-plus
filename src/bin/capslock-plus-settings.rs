#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(any(windows, test))]
#[path = "settings/capture.rs"]
mod capture;

#[cfg(any(windows, test))]
#[path = "settings/editor.rs"]
mod editor;

#[cfg(windows)]
#[path = "settings/window.rs"]
mod window;

#[cfg(windows)]
fn main() -> eframe::Result {
    window::run()
}

#[cfg(not(windows))]
fn main() {
    eprintln!("CapsLock Plus 设置仅支持 Windows。");
}
