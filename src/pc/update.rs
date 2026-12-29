//! Putting a new version in on Windows: Aphelion's own installer does it, silently, once Aphelion has closed.
//! The installer has no signature of its own, so what is checked is that it is exactly the file aphelionbrowser.com lists.
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use windows::Win32::UI::WindowsAndMessaging::FindWindowW;
use windows::core::w;

pub const FILE: &str = "Aphelion-Setup.exe";

/// The Store updates its own edition.
pub fn elsewhere() -> bool { super::shop::here() }
pub fn open_elsewhere() { super::open_outside(super::shop::UPDATES) }

/// Only a copy the installer put there can be replaced by it.
pub fn able() -> Result<(), String> {
    let installed = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join("unins000.exe").exists())).unwrap_or(false);
    if installed || cfg!(feature = "drive") { Ok(()) } else { Err("This copy of Aphelion wasn’t installed with the installer. Install the update by hand.".into()) }
}

/// In the name of every folder made since Aphelion opened. Cleaning up can come late, and then the new version already waits there.
static RUN: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| crate::tor::token()[..12].into());

/// Runs beside the main thread. The checksum was compared just before; it is written down for one more look at the end.
pub fn stage(setup: Vec<u8>, version: &str) -> Result<PathBuf, String> {
    // A new folder with a name nobody could have prepared.
    let dir = std::env::temp_dir().join(format!("aphelion-{version}-{}", *RUN));
    let at = dir.join(FILE);
    let ok = setup.starts_with(b"MZ") && std::fs::create_dir(&dir).is_ok() && std::fs::write(&at, &setup).is_ok() && std::fs::write(dir.join("sum"), sum(&setup)).is_ok();
    if ok { Ok(at) } else { let _ = std::fs::remove_dir_all(&dir); Err("There was no room for the new version.".into()) }
}
/// Installers that did their work. Only folders this file made: they hold a "sum". And programs an agent has finished with.
pub fn tidy() {
    if let Some(dir) = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.to_path_buf())) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() { let n = e.file_name(); let n = n.to_string_lossy(); if n.starts_with("Aphelion-") && n.ends_with(OLD) { let _ = std::fs::remove_file(e.path()); } }
    }
    for e in std::fs::read_dir(std::env::temp_dir()).into_iter().flatten().flatten() {
        let n = e.file_name();
        let n = n.to_string_lossy();
        if n.starts_with("aphelion-") && !n.ends_with(&**RUN) && e.path().join("sum").is_file() && e.path().join(FILE).is_file() { let _ = std::fs::remove_dir_all(e.path()); }
    }
}
/// While an AI agent uses Aphelion, Windows won't let anyone replace the program. It does let you rename it, so the agent keeps
/// the old one, and a copy lies in its place that the installer can write over.
fn step_aside() {
    let Ok(exe) = std::env::current_exe() else { return };
    if unsafe { FindWindowW(w!("AphelionAgents"), None) }.is_err() { return }
    let old = exe.with_file_name(format!("Aphelion-{}{OLD}", crate::tor::token().get(..8).unwrap_or("0")));
    if std::fs::rename(&exe, &old).is_ok() && std::fs::copy(&old, &exe).is_err() { let _ = std::fs::rename(&old, &exe); }
}
const OLD: &str = ".old.exe";
fn sum(d: &[u8]) -> Vec<u8> { ring::digest::digest(&ring::digest::SHA256, d).as_ref().to_vec() }

pub fn put_in(setup: &Path, open: bool) {
    const NO_WINDOW: u32 = 0x0800_0000;
    let Some(dir) = setup.parent() else { return };
    let whole = std::fs::read(setup).is_ok_and(|d| std::fs::read(dir.join("sum")).is_ok_and(|s| s == sum(&d)));
    if !whole { let _ = std::fs::remove_dir_all(dir); return }
    step_aside();
    let _ = Command::new(setup).args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/UPDATE=1", if open { "/RELAUNCH=1" } else { "/RELAUNCH=0" }]).current_dir(std::env::temp_dir()).creation_flags(NO_WINDOW).spawn();
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cleaning_up_leaves_the_version_that_waits() {
        let old = std::env::temp_dir().join("aphelion-0.0.1-old");
        std::fs::create_dir_all(&old).unwrap();
        for f in [FILE, "sum"] { std::fs::write(old.join(f), "MZ").unwrap() }
        let new = stage(b"MZ new".to_vec(), "0.0.2").unwrap();
        tidy();
        assert!(!old.exists());
        assert!(new.is_file() && new.with_file_name("sum").is_file());
        std::fs::remove_dir_all(new.parent().unwrap()).unwrap();
    }
}
