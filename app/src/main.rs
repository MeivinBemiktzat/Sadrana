#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(windows)]
mod win;

#[cfg(windows)]
fn main() {
    win::main();
}

#[cfg(not(windows))]
fn main() {
    eprintln!("סדרנא מיועדת ל-Windows. לפיתוח בסביבה אחרת השתמשו ב-sadrana-devserver");
}
