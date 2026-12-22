#![cfg_attr(all(windows, not(feature = "drive")), windows_subsystem = "windows")]
mod app;
mod block;
#[cfg(feature = "drive")]
mod drive;
mod group;
mod pages;
mod store;
mod tor;
mod ui;
mod vault;
mod win;

#[cfg(target_os = "macos")]
#[path = "mac/mod.rs"]
mod plat;
#[cfg(windows)]
#[path = "pc/mod.rs"]
mod plat;

fn main() {
    plat::main();
}
