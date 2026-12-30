//! New versions on Linux. Programs from a .deb file belong to the system, and only the system may replace them. So Aphelion says that
//! there is a new one, and you install it the way you did the first time.
use std::path::{Path, PathBuf};

pub const FILE: &str = if cfg!(target_arch = "aarch64") { "Aphelion-Linux-arm64.deb" } else { "Aphelion-Linux-x64.deb" };

pub fn elsewhere() -> bool { false }
pub fn open_elsewhere() {}
pub fn able() -> Result<(), String> { Err("On Linux you install new versions yourself: download the .deb file and open it.".into()) }
pub fn stage(_: Vec<u8>, _: &str) -> Result<PathBuf, String> { able().map(|()| PathBuf::new()) }
pub fn put_in(_: &Path, _: bool) {}
#[cfg(feature = "drive")]
pub fn tidy() {}
