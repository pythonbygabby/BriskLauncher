//! Thin binary entry point. All app wiring lives in the library crate so the
//! core modules can be unit-tested with `cargo test` without a window.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    brisk_launcher_lib::run()
}
