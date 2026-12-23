//! Aphelion from the Microsoft Store. It is the same program, but in a package: Windows installs it, updates it and removes it.
//! So this edition never updates itself, writes nothing in the registry, and keeps its data in the package's own folder,
//! which Windows deletes together with it.
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use windows::Win32::Foundation::{ERROR_SUCCESS, WIN32_ERROR};
use windows::Win32::Storage::Packaging::Appx::{GetCurrentApplicationUserModelId, GetCurrentPackageFamilyName};
use windows::Win32::UI::Shell::{ASSOCF_IS_PROTOCOL, ASSOCSTR_APPID, AssocQueryStringW};
use windows::core::{PCWSTR, PWSTR, w};

fn name(ask: impl Fn(*mut u32, Option<PWSTR>) -> WIN32_ERROR) -> Option<String> {
    let mut text = [0u16; 256];
    let mut n = text.len() as u32;
    (ask(&mut n, Some(PWSTR(text.as_mut_ptr()))) == ERROR_SUCCESS).then(|| until_zero(&text))
}
fn until_zero(t: &[u16]) -> String { String::from_utf16_lossy(&t[..t.iter().position(|c| *c == 0).unwrap_or(t.len())]) }

/// The package's name with its publisher, as its folder is called. None in the version from GitHub.
fn family() -> Option<&'static str> {
    static IS: OnceLock<Option<String>> = OnceLock::new();
    IS.get_or_init(|| name(|n, t| unsafe { GetCurrentPackageFamilyName(n, t) })).as_deref()
}
/// What Windows calls Aphelion in its lists of programs.
fn id() -> Option<String> { name(|n, t| unsafe { GetCurrentApplicationUserModelId(n, t) }) }
pub fn here() -> bool { family().is_some() }

/// The package's own folder. Everywhere else in AppData, Windows would quietly give the package a private copy.
pub fn folder(local: &Path) -> Option<PathBuf> { family().map(|f| local.join("Packages").join(f).join("LocalState")) }

/// The short name that starts the package, as the manifest gives it.
pub fn door() -> Option<PathBuf> { std::env::var_os("LOCALAPPDATA").map(|l| Path::new(&l).join(r"Microsoft\WindowsApps\aphelion.exe")) }

pub fn is_default() -> bool {
    let mut text = [0u16; 256];
    let mut n = text.len() as u32;
    unsafe { AssocQueryStringW(ASSOCF_IS_PROTOCOL, ASSOCSTR_APPID, w!("https"), PCWSTR::null(), Some(PWSTR(text.as_mut_ptr())), &mut n) }.is_ok() && id().is_some_and(|i| i == until_zero(&text))
}
/// The page in Windows' settings where Aphelion can be chosen as the default browser.
pub fn choose_default() -> String { format!("ms-settings:defaultapps?registeredAUMID={}", id().unwrap_or_default()) }
pub const UPDATES: &str = "ms-windows-store://downloadsandupdates";
