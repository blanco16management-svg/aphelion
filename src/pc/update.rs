//! Putting a new version in on Windows: Aphelion's own installer does it, silently, once Aphelion has closed.
//! The installer has no signature of its own, so what is checked is that it is exactly the file GitHub lists.
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const FILE: &str = "Aphelion-Setup.exe";

/// The Store updates its own edition.
pub fn elsewhere() -> bool { super::shop::here() }
pub fn open_elsewhere() { super::open_outside(super::shop::UPDATES) }

/// Only a copy the installer put there can be replaced by it.
pub fn able() -> Result<(), String> {
    let installed = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join("unins000.exe").exists())).unwrap_or(false);
    if installed || cfg!(feature = "drive") { Ok(()) } else { Err("This copy of Aphelion wasn’t installed with the installer. Install the update by hand.".into()) }
}

/// Runs beside the main thread. The checksum was compared just before; it is written down for one more look at the end.
pub fn stage(setup: Vec<u8>, version: &str) -> Result<PathBuf, String> {
    // A new folder with a name nobody could have prepared.
    let dir = std::env::temp_dir().join(format!("aphelion-{version}-{}", &crate::tor::token()[..12]));
    let at = dir.join(FILE);
    let ok = setup.starts_with(b"MZ") && std::fs::create_dir(&dir).is_ok() && std::fs::write(&at, &setup).is_ok() && std::fs::write(dir.join("sum"), sum(&setup)).is_ok();
    if ok { Ok(at) } else { let _ = std::fs::remove_dir_all(&dir); Err("There was no room for the new version.".into()) }
}
/// Installers that did their work. Only folders this file made: they hold a "sum".
pub fn tidy() {
    for e in std::fs::read_dir(std::env::temp_dir()).into_iter().flatten().flatten() {
        if e.file_name().to_string_lossy().starts_with("aphelion-") && e.path().join("sum").is_file() && e.path().join(FILE).is_file() { let _ = std::fs::remove_dir_all(e.path()); }
    }
}
fn sum(d: &[u8]) -> Vec<u8> { ring::digest::digest(&ring::digest::SHA256, d).as_ref().to_vec() }

pub fn put_in(setup: &Path, open: bool) {
    const NO_WINDOW: u32 = 0x0800_0000;
    let Some(dir) = setup.parent() else { return };
    let whole = std::fs::read(setup).is_ok_and(|d| std::fs::read(dir.join("sum")).is_ok_and(|s| s == sum(&d)));
    if !whole { let _ = std::fs::remove_dir_all(dir); return }
    let _ = Command::new(setup).args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/UPDATE=1", if open { "/RELAUNCH=1" } else { "/RELAUNCH=0" }]).current_dir(std::env::temp_dir()).creation_flags(NO_WINDOW).spawn();
}
