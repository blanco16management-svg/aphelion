//! Putting a new version in on a Mac: take the app out of the disk image, make sure it was signed by the same
//! developer as the one that is running, and swap the two when Aphelion closes.
use objc2::runtime::AnyObject;
use objc2_foundation::{NSBundle, NSDictionary, NSFileManager, NSSearchPathDirectory, NSSearchPathDomainMask, NSString, NSURL};
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub const FILE: &str = "Aphelion.dmg";

/// Nobody else updates the Mac version.
pub fn elsewhere() -> bool { false }
pub fn open_elsewhere() {}

fn me() -> Option<PathBuf> { NSBundle::mainBundle().bundleURL().path().map(|p| PathBuf::from(p.to_string())).filter(|p| p.extension().is_some_and(|e| e == "app")) }

/// Can this copy replace itself?
pub fn able() -> Result<(), String> {
    let app = me().ok_or("Get it from aphelionbrowser.com.")?;
    // macOS runs an app straight from Downloads out of a hidden, locked copy.
    let moved = app.components().any(|c| c.as_os_str() == "AppTranslocation") || app.starts_with("/Volumes");
    if moved { return Err("Move Aphelion to your Applications folder so it can update itself.".into()) }
    let m = NSFileManager::defaultManager();
    let can = |p: &Path| m.isWritableFileAtPath(&NSString::from_str(&p.display().to_string()));
    if can(&app) && app.parent().is_some_and(can) { Ok(()) } else { Err("Your account can’t change the Applications folder. Install the update by hand.".into()) }
}

fn run(cmd: &str, args: &[&std::ffi::OsStr]) -> Result<(), String> {
    let ok = Command::new(cmd).args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
    if ok { Ok(()) } else { Err("The update couldn’t be opened.".into()) }
}

/// Runs beside the main thread. Leaves a checked copy on the same disk as Aphelion, so the swap is a rename.
pub fn stage(dmg: Vec<u8>, version: &str) -> Result<PathBuf, String> {
    let app = me().ok_or("Couldn’t find the Aphelion app.")?;
    let m = NSFileManager::defaultManager();
    let at = m.URLForDirectory_inDomain_appropriateForURL_create_error(NSSearchPathDirectory::ItemReplacementDirectory, NSSearchPathDomainMask::UserDomainMask, Some(&NSURL::fileURLWithPath(&NSString::from_str(&app.display().to_string()))), true);
    let dir = at.ok().and_then(|u| u.path()).map(|p| PathBuf::from(p.to_string())).ok_or("Not enough space for the update.")?;
    let done = unpack(&dir, dmg, version);
    if done.is_err() { let _ = std::fs::remove_dir_all(&dir); }
    done
}
fn unpack(dir: &Path, dmg: Vec<u8>, version: &str) -> Result<PathBuf, String> {
    let (image, mount, new) = (dir.join("Aphelion.dmg"), dir.join("image"), dir.join("Aphelion.app"));
    std::fs::write(&image, dmg).and_then(|_| std::fs::create_dir(&mount)).map_err(|_| "Not enough space for the update.")?;
    run("/usr/bin/hdiutil", &["attach".as_ref(), "-nobrowse".as_ref(), "-readonly".as_ref(), "-noautoopen".as_ref(), "-mountpoint".as_ref(), mount.as_os_str(), image.as_os_str()])?;
    let copied = run("/usr/bin/ditto", &[mount.join("Aphelion.app").as_os_str(), new.as_os_str()]);
    let _ = run("/usr/bin/hdiutil", &["detach".as_ref(), "-force".as_ref(), mount.as_os_str()]);
    let _ = std::fs::remove_file(&image);
    copied?;
    genuine(&new, version)?;
    // Only now: it is the same developer's, so macOS has no reason to ask about it.
    let _ = run("/usr/bin/xattr", &["-dr".as_ref(), "com.apple.quarantine".as_ref(), new.as_os_str()]);
    Ok(new)
}

type Ref = *const c_void;
#[link(name = "Security", kind = "framework")]
unsafe extern "C" {
    fn SecCodeCopySelf(flags: u32, out: *mut Ref) -> i32;
    fn SecCodeCopyDesignatedRequirement(code: Ref, flags: u32, out: *mut Ref) -> i32;
    fn SecStaticCodeCreateWithPath(url: Ref, flags: u32, out: *mut Ref) -> i32;
    fn SecStaticCodeCheckValidity(code: Ref, flags: u32, requirement: Ref) -> i32;
}
#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" { fn CFRelease(r: Ref); }

/// Whole, signed by whoever signed the running Aphelion, the version it claims to be, and newer than this one.
fn genuine(app: &Path, version: &str) -> Result<(), String> {
    const EVERY_CHIP: u32 = 1;
    const INSIDE: u32 = 1 << 3;
    const STRICT: u32 = 1 << 4;
    const NO_LINKS_OUT: u32 = 1 << 7;
    let url = NSURL::fileURLWithPath(&NSString::from_str(&app.display().to_string()));
    let ok = unsafe {
        let (mut me, mut rule, mut new): (Ref, Ref, Ref) = (std::ptr::null(), std::ptr::null(), std::ptr::null());
        let ok = SecCodeCopySelf(0, &mut me) == 0 && SecCodeCopyDesignatedRequirement(me, 0, &mut rule) == 0 && !rule.is_null()
            && SecStaticCodeCreateWithPath((&*url as *const NSURL).cast(), 0, &mut new) == 0
            && SecStaticCodeCheckValidity(new, EVERY_CHIP | INSIDE | STRICT | NO_LINKS_OUT, rule) == 0;
        for r in [me, rule, new] { if !r.is_null() { CFRelease(r) } }
        ok
    };
    if !ok { return Err("The update isn’t signed by Aphelion’s developer and has been deleted.".into()) }
    let info = NSURL::fileURLWithPath(&NSString::from_str(&app.join("Contents/Info.plist").display().to_string()));
    let says = unsafe { NSDictionary::<NSString, AnyObject>::dictionaryWithContentsOfURL_error(&info) }.ok().and_then(|d| d.objectForKey(&NSString::from_str("CFBundleShortVersionString"))).and_then(|v| v.downcast::<NSString>().ok()).map(|v| v.to_string());
    if says.as_deref() == Some(version) && crate::update::newer(version, crate::pages::VERSION) { Ok(()) } else { Err("The update has the wrong version and has been deleted.".into()) }
}

/// Aphelion is closing. The old one steps aside, the new one takes its place, and a small helper cleans up once Aphelion is gone.
pub fn put_in(new: &Path, open: bool) {
    let (Some(app), Some(dir)) = (me(), new.parent()) else { return };
    // It may have been lying there for days.
    let version = crate::update::ready().unwrap_or_default();
    let old = dir.join("old.app");
    let done = genuine(new, &version).is_ok() && std::fs::rename(&app, &old).is_ok();
    if done && std::fs::rename(new, &app).is_err() { let _ = std::fs::rename(&old, &app); }
    let _ = Command::new("/bin/sh").args(["-c", "while kill -0 \"$1\" 2>/dev/null; do sleep 0.1; done; /bin/rm -rf \"$2\"; [ -z \"$3\" ] || /usr/bin/open \"$3\"", "aphelion"])
        .arg(std::process::id().to_string()).arg(dir).arg(if open { app.as_os_str() } else { "".as_ref() })
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}
