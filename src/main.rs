#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod gui;

slint::include_modules!();

fn main() -> anyhow::Result<()> {
    gui::run()
}
