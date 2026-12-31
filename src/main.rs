#![cfg_attr(windows, windows_subsystem = "windows")]
/// Test builds only: how long it takes from here to the end of the block, for `busy` in drive.rs.
macro_rules! took { ($n:literal) => { #[cfg(feature = "drive")] let _took = crate::drive::Took::new($n); } }
/// A test can leave out one thing at a time, to see what it costs. A finished Aphelion never does.
macro_rules! off { ($n:literal) => { { #[cfg(feature = "drive")] { crate::drive::off($n) } #[cfg(not(feature = "drive"))] { false } } } }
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
mod fall;
mod group;
mod groups;
mod hand;
mod heard;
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
mod marks;
#[cfg_attr(windows, allow(dead_code))]
mod net;
mod newyear;
mod pages;
mod profile;
mod socks;
mod seek;
mod sound;
mod files;
mod sync;
mod fresh;
mod first;
mod spaces;
mod store;
mod tor;
mod travel;
mod ui;
mod update;
mod vault;
mod weather;
#[cfg(any(target_os = "macos", target_os = "linux", test))]
mod webkit;
mod win;
mod wrapped;

#[cfg(target_os = "macos")]
#[path = "mac/mod.rs"]
mod plat;
#[cfg(windows)]
#[path = "pc/mod.rs"]
mod plat;
#[cfg(target_os = "linux")]
#[path = "linux/mod.rs"]
mod plat;

fn main() {
    plat::main();
}

/// Test builds make no noise, except where the sound itself is tried out.
pub fn silent() -> bool { cfg!(feature = "drive") && std::env::var_os("APHELION_SOUND").is_none() }
