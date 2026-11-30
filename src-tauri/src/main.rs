// No console window in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod infrastructure;
mod interface;

fn main() {
    if let Err(error) = interface::run() {
        eprintln!("Zas could not start: {error}");
        std::process::exit(1);
    }
}
