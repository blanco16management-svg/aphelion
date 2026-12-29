#![cfg_attr(windows, windows_subsystem = "windows")]
/// Test builds only: how long it takes from here to the end of the block, for `busy` in drive.rs.
macro_rules! took { ($n:literal) => { #[cfg(feature = "drive")] let _took = crate::drive::Took::new($n); } }
/// How long ago that was, as one of them.
#[cfg(windows)]
macro_rules! since { ($n:literal, $t:expr) => { #[cfg(all(feature = "drive", windows))] { crate::drive::since($n, $t) } } }
mod agents;
mod app;
mod beat;
mod block;
mod bring;
mod card;
mod chat;
mod cloud;
mod crash;
mod does;
#[cfg(feature = "drive")]
mod drive;
mod ext;
mod group;
mod groups;
mod hand;
mod icons;
mod keys;
mod kit;
mod faster;
mod meter;
mod mcp;
mod me;
// Windows has no profiles yet, so most of these two waits there.
#[cfg_attr(windows, allow(dead_code))]
mod listen;
mod lock;
mod lookup;
#[cfg_attr(windows, allow(dead_code))]
mod net;
mod pages;
mod profile;
mod socks;
mod seek;
mod sound;
mod store;
mod tor;
mod travel;
mod ui;
mod update;
mod vault;
mod weather;
#[cfg(any(target_os = "macos", test))]
mod webkit;
mod win;
mod wrapped;

#[cfg(target_os = "macos")]
#[path = "mac/mod.rs"]
mod plat;
#[cfg(windows)]
#[path = "pc/mod.rs"]
mod plat;

fn main() {
    plat::main();
}

/// Test builds make no noise, except where the sound itself is tried out.
pub fn silent() -> bool { cfg!(feature = "drive") && std::env::var_os("APHELION_SOUND").is_none() }
