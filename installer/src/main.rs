#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod game;
mod pack;
mod patcher;
mod ui;

fn main() {
    ui::run();
}
