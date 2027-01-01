//! The Mac version: the app itself, its menus, block rules, notifications, keychain and small helpers.
pub mod agents;
pub mod draw;
pub mod ext;
pub mod fit;
#[cfg(feature = "drive")]
pub mod hands;
pub mod hear;
pub mod passkeys;
mod shell;
mod tor;
pub mod update;
mod ways;
pub mod voice;
mod web;
pub mod widgets;

pub use agents::on_main;
pub use draw::{Icon, small_picture};
pub use shell::{Shell, Small};
pub use ways::{changed as route_changed, drop_profile};
pub use web::{Saved, View};

use crate::app::{self, MENUS, with};
use crate::keys::{self, Keys};
use crate::win::{Key, Win};
use crate::{block, net, tor as onion, webkit};
use block2::{DynBlock, RcBlock};
use dispatch2::DispatchQueue;
use objc2::rc::Retained;
use objc2::runtime::{Bool, ProtocolObject};
use objc2::{MainThreadMarker, MainThreadOnly, Message, define_class, msg_send, sel};
use objc2_app_kit::*;
use objc2_foundation::*;
use objc2_quartz_core::CADisplayLink;
use objc2_local_authentication::{LAContext, LAPolicy};
use objc2_user_notifications::*;
use objc2_web_kit::*;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ptr::NonNull;
use std::rc::Rc;
use std::sync::{Arc, OnceLock};

/// How a page script reaches Aphelion: channel, action, value.
pub const POST_JS: &str = "((c,a,v)=>webkit.messageHandlers[c].postMessage({a,v}))";
/// WebKit views have no notifications of their own.
pub const NOTIFY_SHIM: bool = true;
pub const VAULT: &str = "your Mac’s keychain";
/// What an AI agent has to start, with `--mcp`.
pub fn agents() -> Option<String> { std::env::current_exe().ok().map(|p| p.display().to_string()) }
/// New lists count right away. Compiling them happens beside everything else.
pub fn lists_changed() { load_blocker(vec![]) }
/// The languages this Mac is set to, with the country: "sv-SE".
pub fn tongues() -> Vec<String> { objc2_foundation::NSLocale::preferredLanguages().iter().map(|l| l.to_string()).collect() }
pub const SHOW_FILE: &str = "Show in Finder";
/// Windows doesn't have profiles and what belongs to them yet, so nothing about them shows there.
#[allow(dead_code)]
pub const PROFILES: bool = true;

#[derive(Default)]
pub struct State {
    /// By name, so a site can go without some of them.
    pub rules: RefCell<Vec<(&'static str, Retained<WKContentRuleList>)>>,
    /// Extra rules for pages that go through Tor.
    pub guard: RefCell<Option<Retained<WKContentRuleList>>>,
    /// What pages still wait for after launch, by name: newer lists that come meanwhile don't count for the ones that aren't there yet.
    left: RefCell<Vec<&'static str>>,
    /// How often the big ones were asked for, and of which time each one in use is. An older one that takes longer never replaces a newer one.
    turn: Cell<u32>,
    came_of: RefCell<HashMap<&'static str, u32>>,
    /// Knows what to hide on a page.
    engine: RefCell<Option<adblock::Engine>>,
    ways: ways::Ways,
    seen: RefCell<Vec<(usize, String)>>,
    downloads: RefCell<Vec<(Retained<WKDownload>, u32)>>,
    /// The profile each download came through, or that it was Tor in a private window.
    came: RefCell<HashMap<u32, (u32, bool)>>,
    /// The newest download of an address in a private window.
    last: RefCell<HashMap<String, u32>>,
    /// What WebKit needs to go on with a stopped download.
    rests: RefCell<HashMap<u32, Retained<NSData>>>,
    /// The small window of an extension that was opened last.
    popup: RefCell<Option<Retained<NSPopover>>>,
}

fn s(v: &str) -> Retained<NSString> { NSString::from_str(v) }
fn mtm() -> MainThreadMarker { MainThreadMarker::new().expect("main thread") }

// The next picture of the screen, on whichever the window in front is: 60 a second, or 120 where the screen can.
define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "AphelionBeat"]
    struct Beat;
    impl Beat {
        #[unsafe(method(beat:))]
        fn beat(&self, link: &CADisplayLink) {
            step();
            // While nobody asks, nothing runs.
            if NEXT.with_borrow(|n| n.is_empty()) { link.setPaused(true) }
        }
    }
);
type Step = Box<dyn FnOnce()>;
thread_local! {
    static NEXT: RefCell<Vec<Step>> = RefCell::default();
    static LINK: RefCell<Option<(Retained<NSScreen>, Retained<CADisplayLink>)>> = const { RefCell::new(None) };
    static STEPS: Cell<u32> = const { Cell::new(0) };
    static WATCHED: Cell<bool> = const { Cell::new(false) };
}
fn step() { STEPS.set(STEPS.get().wrapping_add(1)); for f in NEXT.take() { f() } }
/// The next step of something that moves, in time with the screen. A timer runs beside it, and then some pictures show twice and others never.
pub fn frame(secs: f64, f: impl FnOnce() + 'static) {
    let first = NEXT.with_borrow_mut(|n| { n.push(Box::new(f)); n.len() == 1 });
    if !first { return }
    let Some(screen) = NSScreen::mainScreen(mtm()) else { return later(secs, step) };
    LINK.with_borrow_mut(|l| {
        if l.as_ref().is_some_and(|l| l.0 != screen) { if let Some((_, old)) = l.take() { old.invalidate() } }
        let (_, link) = l.get_or_insert_with(|| {
            let beat: Retained<Beat> = unsafe { msg_send![Beat::alloc(mtm()), init] };
            // It holds on to `beat` until it is invalidated.
            let link = unsafe { screen.displayLinkWithTarget_selector(&beat, sel!(beat:)) };
            unsafe { link.addToRunLoop_forMode(&NSRunLoop::mainRunLoop(), NSRunLoopCommonModes) };
            (screen.clone(), link)
        });
        link.setPaused(false);
    });
    // A screen that sleeps shows no pictures, and nothing may wait for one forever.
    if WATCHED.replace(true) { return }
    let was = STEPS.get();
    later(0.25, move || { WATCHED.set(false); if STEPS.get() == was { step() } });
}
pub fn cramped() -> bool {
    unsafe extern "C" { fn sysctlbyname(name: *const std::ffi::c_char, old: *mut std::ffi::c_void, len: *mut usize, new: *mut std::ffi::c_void, more: usize) -> i32; }
    let (mut level, mut len) = (0i32, size_of::<i32>());
    // 1: there is enough. 2 and 4: macOS asks everyone to use less, and begins to write memory to the disk.
    let r = unsafe { sysctlbyname(c"kern.memorystatus_vm_pressure_level".as_ptr(), (&mut level as *mut i32).cast(), &mut len, std::ptr::null_mut(), 0) };
    r == 0 && level > 1
}

/// The day a week begins with on this computer. 0 is Sunday.
/// Where this Mac is, as the time zones are called.
pub fn zone() -> String { objc2_foundation::NSTimeZone::localTimeZone().name().to_string() }
pub fn week_starts() -> u32 { objc2_foundation::NSCalendar::currentCalendar().firstWeekday() as u32 - 1 }
pub fn later(secs: f64, f: impl FnOnce() + 'static) {
    let f = Cell::new(Some(f));
    let b = RcBlock::new(move |_: NonNull<NSTimer>| if let Some(f) = f.take() { f() });
    let t = unsafe { NSTimer::timerWithTimeInterval_repeats_block(secs, false, &b) };
    // Also while a menu is open or the window is being resized.
    unsafe { NSRunLoop::mainRunLoop().addTimer_forMode(&t, NSRunLoopCommonModes) };
}

type Fetched = Box<dyn FnOnce(Option<Vec<u8>>)>;
thread_local!(static FETCHES: RefCell<HashMap<u32, Fetched>> = RefCell::default());
/// Downloads a small file without cookies, the way Everyday goes. None unless it worked.
pub fn fetch(url: &str, done: impl FnOnce(Option<Vec<u8>>) + 'static) { fetch_in(0, url, done) }
/// The way that profile goes.
pub fn fetch_in(profile: u32, url: &str, done: impl FnOnce(Option<Vec<u8>>) + 'static) { fetch_how(profile, url, None, done) }
/// Tells how much is here, 0 to 1, while it comes in.
pub fn fetch_seen(url: &str, seen: impl Fn(f64) + 'static, done: impl FnOnce(Option<Vec<u8>>) + 'static) { fetch_how(0, url, Some(Box::new(seen)), done) }
fn fetch_how(profile: u32, url: &str, seen: Option<Box<dyn Fn(f64)>>, done: impl FnOnce(Option<Vec<u8>>) + 'static) {
    let Some(u) = NSURL::URLWithString(&s(url)) else { return done(None) };
    let id = app::next_id();
    FETCHES.with(|f| f.borrow_mut().insert(id, Box::new(done)));
    let got = RcBlock::new(move |d: *mut NSData, r: *mut NSURLResponse, _: *mut NSError| {
        let ok = unsafe { r.as_ref() }.and_then(|r| r.downcast_ref::<NSHTTPURLResponse>()).is_some_and(|r| r.statusCode() == 200);
        let data = unsafe { d.as_ref() }.filter(|_| ok).map(|d| d.to_vec());
        DispatchQueue::main().exec_async(move || if let Some(f) = FETCHES.with(|f| f.borrow_mut().remove(&id)) { f(data) });
    });
    let how = NSURLSessionConfiguration::ephemeralSessionConfiguration();
    ways::lead_session(profile, &how);
    let c = NSURLSession::sessionWithConfiguration(&how);
    let t = unsafe { c.dataTaskWithURL_completionHandler(&u, &got) };
    t.resume();
    c.finishTasksAndInvalidate();
    if let Some(f) = seen { watch(id, t, f) }
    fn watch(id: u32, t: Retained<objc2_foundation::NSURLSessionDataTask>, f: Box<dyn Fn(f64)>) {
        later(0.1, move || {
            if !FETCHES.with(|w| w.borrow().contains_key(&id)) { return }
            let (n, all) = (t.countOfBytesReceived(), t.countOfBytesExpectedToReceive());
            if all > 0 { f(n as f64 / all as f64) }
            watch(id, t, f);
        });
    }
}

/// Asks Aphelion's own server, the way Everyday goes. The status and what it said, or None when nobody answered.
pub fn ask(method: &'static str, url: &str, key: Option<&str>, body: Option<String>, done: impl FnOnce(Option<(u16, Vec<u8>)>) + 'static) { send(method, url, key, "application/json", body.map(String::into_bytes), 100_000, done) }
/// The same with anything in it. `most`: a longer answer than that is no answer.
pub fn send(method: &'static str, url: &str, key: Option<&str>, kind: &str, body: Option<Vec<u8>>, most: u64, done: impl FnOnce(Option<(u16, Vec<u8>)>) + 'static) {
    type Asked = Box<dyn FnOnce(Option<(u16, Vec<u8>)>)>;
    thread_local!(static ASKED: RefCell<HashMap<u32, Asked>> = RefCell::default());
    let Some(u) = NSURL::URLWithString(&s(url)) else { return done(None) };
    let r = objc2_foundation::NSMutableURLRequest::requestWithURL(&u);
    r.setHTTPMethod(&s(method));
    r.setTimeoutInterval(if body.as_ref().is_some_and(|b| b.len() > 100_000) { 60.0 } else { 25.0 });
    // Left to itself, macOS would also say which version it is and which languages you read.
    r.setValue_forHTTPHeaderField(Some(ns_string!("Aphelion")), ns_string!("User-Agent"));
    r.setValue_forHTTPHeaderField(Some(ns_string!("en")), ns_string!("Accept-Language"));
    if let Some(k) = key { r.setValue_forHTTPHeaderField(Some(&s(&format!("Bearer {k}"))), ns_string!("Authorization")) }
    if let Some(b) = body {
        r.setValue_forHTTPHeaderField(Some(&s(kind)), ns_string!("Content-Type"));
        r.setHTTPBody(Some(&NSData::with_bytes(&b)));
    }
    let id = app::next_id();
    ASKED.with(|a| a.borrow_mut().insert(id, Box::new(done)));
    let got = RcBlock::new(move |d: *mut NSData, r: *mut NSURLResponse, _: *mut NSError| {
        let status = unsafe { r.as_ref() }.and_then(|r| r.downcast_ref::<NSHTTPURLResponse>()).map(|r| r.statusCode() as u16);
        let said = status.zip(unsafe { d.as_ref() }.filter(|d| d.len() as u64 <= most).map(|d| d.to_vec()));
        DispatchQueue::main().exec_async(move || if let Some(f) = ASKED.with(|a| a.borrow_mut().remove(&id)) { f(said) });
    });
    let how = NSURLSessionConfiguration::ephemeralSessionConfiguration();
    ways::lead_session(0, &how);
    let c = NSURLSession::sessionWithConfiguration(&how);
    unsafe { c.dataTaskWithRequest_completionHandler(&r, &got) }.resume();
    c.finishTasksAndInvalidate();
}
/// macOS 27.2: the version, as everyone with it has.
pub fn system() -> String { let v = objc2_foundation::NSProcessInfo::processInfo().operatingSystemVersion(); format!("macOS {}.{}", v.majorVersion, v.minorVersion) }
/// Comes with macOS, so its version says it all.
pub fn engine_version() -> String { String::new() }
/// The number this Mac has.
pub fn computer() -> Option<String> {
    unsafe extern "C" { fn gethostuuid(id: *mut u8, wait: *const [i64; 2]) -> i32; }
    let mut id = [0u8; 16];
    (unsafe { gethostuuid(id.as_mut_ptr(), &[2, 0]) } == 0).then(|| id.iter().map(|b| format!("{b:02x}")).collect())
}

#[link(name = "CoreWLAN", kind = "framework")]
unsafe extern "C" {}
/// How strong the Wi-Fi is, 0 to 1, and its band in GHz. The network's name isn't asked for. None on a cable.
pub fn wifi() -> Option<(f64, Option<u8>)> {
    objc2::rc::autoreleasepool(|_| unsafe {
        let c: Option<Retained<objc2::runtime::AnyObject>> = objc2::msg_send![objc2::runtime::AnyClass::get(c"CWWiFiClient")?, sharedWiFiClient];
        let i: Option<Retained<objc2::runtime::AnyObject>> = objc2::msg_send![&*c?, interface];
        let i = i?;
        let on: isize = objc2::msg_send![&*i, rssiValue];
        if on == 0 { return None }
        let ch: Option<Retained<objc2::runtime::AnyObject>> = objc2::msg_send![&*i, wlanChannel];
        let band: Option<isize> = ch.map(|c| objc2::msg_send![&*c, channelBand]);
        Some((((on as f64 + 85.0) / 30.0).clamp(0.0, 1.0), band.and_then(|b| match b { 1 => Some(2), 2 => Some(5), 3 => Some(6), _ => None })))
    })
}

/// Slow work beside the main thread, and its answer back on it.
pub fn beside<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static, done: impl FnOnce(T) + 'static) {
    thread_local!(static WAITING: RefCell<HashMap<u32, Box<dyn std::any::Any>>> = RefCell::default());
    type Done<T> = Box<dyn FnOnce(T)>;
    let id = app::next_id();
    WAITING.with(|w| w.borrow_mut().insert(id, Box::new(Box::new(done) as Done<T>)));
    std::thread::spawn(move || {
        let got = work();
        DispatchQueue::main().exec_async(move || if let Some(f) = WAITING.with(|w| w.borrow_mut().remove(&id)).and_then(|f| f.downcast::<Done<T>>().ok()) { f(got) });
    });
}
pub fn quit() { NSApplication::sharedApplication(mtm()).terminate(None) }

/// The key for "in a new tab" is down, for a click or for a line of a menu.
pub fn with_command() -> bool { NSEvent::modifierFlags_class().contains(NSEventModifierFlags::Command) }
pub fn copy(t: &str) {
    let p = board();
    p.clearContents();
    p.setString_forType(&s(t), unsafe { NSPasteboardTypeString });
}
pub fn open_file(path: &str) { NSWorkspace::sharedWorkspace().openURL(&NSURL::fileURLWithPath(&s(path))); }
pub fn reveal(path: &str) { NSWorkspace::sharedWorkspace().selectFile_inFileViewerRootedAtPath(Some(&s(path)), ns_string!("")); }
/// The app that opens this kind of link, as Finder calls it. None when no app does, or only Aphelion itself.
pub fn opener(url: &str) -> Option<String> {
    let app = NSWorkspace::sharedWorkspace().URLForApplicationToOpenURL(&*NSURL::URLWithString(&s(url))?)?.path()?;
    if NSBundle::mainBundle().bundleURL().path().is_some_and(|me| me == app) { return None }
    let name = NSFileManager::defaultManager().displayNameAtPath(&app).to_string();
    Some(name.strip_suffix(".app").map_or(name.clone(), String::from))
}
pub fn open_app(url: &str) -> bool { NSURL::URLWithString(&s(url)).is_some_and(|u| NSWorkspace::sharedWorkspace().openURL(&u)) }
/// Macs keep running without windows.
pub fn no_windows() {}
pub fn key_win() -> Option<Rc<Win>> {
    let wins = app::windows();
    wins.iter().find(|w| w.shell.window.isKeyWindow() || w.small_front().is_some()).or(wins.iter().find(|w| w.shell.window.isMainWindow())).or(wins.last()).cloned()
}
pub fn is_default() -> bool {
    let Some(u) = NSURL::URLWithString(ns_string!("https://example.com")) else { return false };
    let me = NSBundle::mainBundle().bundleURL().path();
    me.is_some() && NSWorkspace::sharedWorkspace().URLForApplicationToOpenURL(&u).and_then(|a| a.path()) == me
}
/// macOS asks you to confirm.
pub fn make_default() {
    let app = NSBundle::mainBundle().bundleURL();
    for k in ["http", "https"] { NSWorkspace::sharedWorkspace().setDefaultApplicationAtURL_toOpenURLsWithScheme_completionHandler(&app, &s(k), None) }
}
/// Cookies and everything else websites kept, in every profile.
pub fn wipe(_w: &Rc<Win>) { for w in app::windows() { w.forget_kept(None) } ways::wipe() }

// ── passwords ──

/// The bundle id stays what it was when this was Hush. Website data, saved logins and the default-browser choice hang on it.
fn service(origin: &str) -> String { format!("{} {origin}", NSBundle::mainBundle().bundleIdentifier().unwrap_or_else(|| s("se.hush.browser"))) }
pub fn secret(origin: &str, user: &str) -> Option<String> {
    security_framework::passwords::get_generic_password(&service(origin), user).ok().and_then(|b| String::from_utf8(b).ok())
}
/// The same for something nobody asked for. When macOS would first have to ask you something, because the keychain is locked, there is no answer and no question.
pub fn secret_quietly(origin: &str, user: &str) -> Option<String> {
    let _quiet = security_framework::os::macos::keychain::SecKeychain::disable_user_interaction().ok()?;
    secret(origin, user)
}
/// It is there, but macOS didn't hand it out. Otherwise it is gone.
pub fn refused(origin: &str, user: &str) -> bool { security_framework::passwords::get_generic_password(&service(origin), user).is_err_and(|e| e.code() != -25300) }
pub fn set_secret(origin: &str, user: &str, pass: &str) -> Result<(), String> {
    security_framework::passwords::set_generic_password(&service(origin), user, pass.as_bytes()).map_err(|e| e.to_string())
}
pub fn drop_secret(origin: &str, user: &str) { let _ = security_framework::passwords::delete_generic_password(&service(origin), user); }

/// The same answer for a page that only shows it: macOS takes its time the first time it is asked, so that happens on the side.
/// What locks a window asks `can_unlock` itself.
pub fn locks() -> bool { LOCKS.load(std::sync::atomic::Ordering::Relaxed) }
static LOCKS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
pub fn look_at_locks() { std::thread::spawn(|| LOCKS.store(can_unlock(), std::sync::atomic::Ordering::Relaxed)); }
/// Someone without a password on this Mac couldn't open a locked window again.
pub fn can_unlock() -> bool { cfg!(feature = "drive") || unsafe { LAContext::new().canEvaluatePolicy_error(LAPolicy::DeviceOwnerAuthentication) }.is_ok() }
pub const NO_VOICE: &str = "You can add one in System Settings, under Accessibility.";
pub const NO_LOCK: &str = "This Mac account has no password, so nothing could unlock it again.";
/// The window you see in front, while Aphelion is the app in use.
pub fn front_win() -> Option<Rc<Win>> { app::windows().into_iter().find(|w| w.shell.window.isKeyWindow()) }
/// The Mac shows its lock screen, or another account is in use.
pub fn away() -> bool {
    let Some(d) = objc2_core_graphics::CGSessionCopyCurrentDictionary() else { return true };
    let d: &NSDictionary<NSString, objc2::runtime::AnyObject> = unsafe { &*(&*d as *const _ as *const _) };
    d.objectForKey(ns_string!("CGSSessionScreenIsLocked")).and_then(|v| v.downcast_ref::<NSNumber>().map(|n| n.boolValue())).unwrap_or(false)
}
/// Keeps the screen on, for the journey.
pub fn awake(on: bool) {
    thread_local!(static HELD: RefCell<Option<Retained<ProtocolObject<dyn NSObjectProtocol>>>> = const { RefCell::new(None) });
    let info = NSProcessInfo::processInfo();
    HELD.with_borrow_mut(|h| if on != h.is_some() { match h.take() {
        Some(a) => unsafe { info.endActivity(&a) },
        None => *h = Some(info.beginActivityWithOptions_reason(NSActivityOptions::IdleDisplaySleepDisabled, ns_string!("Music journey"))),
    } })
}
/// Seconds since anyone last touched the keyboard, mouse or trackpad.
pub fn idle() -> f64 { objc2_core_graphics::CGEventSource::seconds_since_last_event_type(objc2_core_graphics::CGEventSourceStateID::CombinedSessionState, objc2_core_graphics::CGEventType(u32::MAX)) }
/// The clipboard. Test builds have one of their own, so yours stays as it is.
fn board() -> Retained<NSPasteboard> { if cfg!(feature = "drive") { NSPasteboard::pasteboardWithName(ns_string!("se.aphelion.test.clip")) } else { NSPasteboard::generalPasteboard() } }
#[cfg(feature = "drive")]
pub fn clip_full() -> bool { board().types().is_some_and(|t| t.count() > 0) }
/// Counts up whenever anyone copies something.
/// Where downloads go when you haven't chosen a folder.
pub fn downloads_dir() -> std::path::PathBuf { std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join("Downloads") }
pub fn clip() -> i64 { board().changeCount() as i64 }
pub fn empty_clip() { board().clearContents(); }

pub fn ask_unlock(w: &Rc<Win>) {
    let number = w.shell.window.windowNumber();
    let done = RcBlock::new(move |ok: Bool, _: *mut NSError| if ok.as_bool() {
        DispatchQueue::main().exec_async(move || if let Some(w) = app::windows().iter().find(|w| w.shell.window.windowNumber() == number) { w.unlock() });
    });
    unsafe { LAContext::new().evaluatePolicy_localizedReason_reply(LAPolicy::DeviceOwnerAuthentication, ns_string!("unlock your private window"), &done) };
}

// ── what pages ask for ──

/// Stopped requests, by the address of the page's view. Handed over together, so a busy page costs next to nothing.
fn saw(v: &WKWebView, url: String) {
    let first = with(|a| { let mut l = a.plat.seen.borrow_mut(); if l.len() < 2000 { l.push((v as *const _ as usize, url)) } l.len() == 1 });
    if first { later(0.3, || for (at, url) in with(|a| a.plat.seen.take()) {
        let hit = app::windows().into_iter().find_map(|w| { let v = w.views().into_iter().find(|v| Retained::as_ptr(&v.web) as usize == at); v.map(|v| (w, v)) });
        if let Some((w, v)) = hit { w.seen(&v, &url, true) }
    }) }
}
fn forget_seen(v: &WKWebView) { with(|a| a.plat.seen.borrow_mut().iter_mut().filter(|x| x.0 == v as *const _ as usize).for_each(|x| x.0 = 0)) }

// ── downloads ──

fn keep_download(d: &WKDownload) { with(|a| a.plat.downloads.borrow_mut().push((d.retain(), 0))) }
/// Remembers the way a new download goes.
fn came_by(id: u32, path: &str, url: &str, private: bool, way: (u32, bool)) {
    with(|a| {
        a.plat.came.borrow_mut().insert(id, way);
        if private { a.plat.last.borrow_mut().insert(url.into(), id); } else { let s = a.store.borrow(); s.download_came_by(path, way.0).ok(); if !way.1 { s.tally("file", "", 1) } }
    });
}
fn watch_download(id: u32, d: &WKDownload) {
    with(|a| if let Some(x) = a.plat.downloads.borrow_mut().iter_mut().find(|x| std::ptr::eq(&*x.0, d)) { x.1 = id });
    follow(id);
}
fn follow(id: u32) {
    later(0.3, move || {
        let far = with(|a| a.plat.downloads.borrow().iter().find(|d| d.1 == id).map(|d| { let p = d.0.progress(); (p.completedUnitCount(), p.totalUnitCount()) }));
        if let Some((got, all)) = far { app::download_moved(id, got as f64, all as f64); follow(id) }
    });
}
fn forget_download(d: &WKDownload) -> Option<u32> {
    with(|a| {
        let mut l = a.plat.downloads.borrow_mut();
        let i = l.iter().position(|x| std::ptr::eq(&*x.0, d))?;
        Some(l.remove(i).1)
    })
}

pub fn stop_download(id: u32) {
    let Some(d) = with(|a| a.plat.downloads.borrow().iter().find(|d| d.1 == id).map(|d| d.0.clone())) else { return };
    let done = RcBlock::new(move |rest: *mut NSData| {
        if let Some(r) = unsafe { rest.as_ref() } { can_resume(id, r) }
        with(|a| a.plat.downloads.borrow_mut().retain(|d| d.1 != id));
        app::download_ended(None, id, app::End::Stopped);
    });
    unsafe { d.cancel(Some(&done)) };
}
/// Taken off the list, so it can't go on any more.
pub fn drop_download(id: u32) { with(|a| { a.plat.rests.borrow_mut().remove(&id); a.plat.came.borrow_mut().remove(&id); a.plat.last.borrow_mut().retain(|_, i| *i != id); }) }
fn can_resume(id: u32, rest: &NSData) { with(|a| a.plat.rests.borrow_mut().insert(id, rest.retain())); }
/// A download that goes on keeps its number, and with that its file.
fn resumed(d: &WKDownload) -> Option<String> {
    with(|a| {
        let id = a.plat.downloads.borrow().iter().find(|x| std::ptr::eq(&*x.0, d))?.1;
        a.downloads.borrow().iter().find(|x| x.id == id).map(|x| x.path.clone())
    })
}
/// A page to download from in that profile: one that is open, or one nobody sees. `true`: close it afterwards.
fn view_in(w: &Rc<Win>, profile: u32) -> (View, bool) {
    let open = w.tabs.borrow().iter().filter(|t| t.profile.get() == profile || w.private).find_map(|t| t.view.borrow().clone());
    open.map_or_else(|| (w.shell.view(w.tor.get(), &crate::profile::get(profile)), true), |v| (v, false))
}
/// What came through Tor in a private window never goes on without it.
fn needs_tor(w: &Rc<Win>, id: Option<u32>) -> bool {
    let bad = w.private && !w.tor.get() && id.and_then(|i| with(|a| a.plat.came.borrow().get(&i).copied())).is_some_and(|c| c.1);
    if bad { w.shell.tell("This file came through Tor", "Turn on Tor in this window to download it again.") }
    bad
}
pub fn resume_download(w: &Rc<Win>, id: u32) -> bool {
    if needs_tor(w, Some(id)) { return false }
    let Some(rest) = with(|a| a.plat.rests.borrow_mut().remove(&id)) else { return false };
    let (v, extra) = view_in(w, with(|a| a.plat.came.borrow().get(&id).map_or(0, |c| c.0)));
    let (win, view) = (w.clone(), v.clone());
    ways::when_calm(v.tor(), move || {
        let me = win.shell.delegate.clone();
        let go = RcBlock::new(move |d: NonNull<WKDownload>| {
            let d = unsafe { d.as_ref() };
            me.keep(d);
            watch_download(id, d);
            if extra { let (w, v) = (win.clone(), v.clone()); later(0.0, move || v.close(&w.shell)) }
        });
        unsafe { view.web.resumeDownloadFromResumeData_completionHandler(&rest, &go) };
    });
    true
}
pub fn download(w: &Rc<Win>, url: &str) {
    let Some(u) = NSURL::URLWithString(&s(url)) else { return };
    let last = with(|a| a.plat.last.borrow().get(url).copied());
    if needs_tor(w, last) { return }
    let profile = with(|a| a.store.borrow().download_way(url)).or_else(|| w.current().map(|t| t.profile.get())).unwrap_or(0);
    let (v, extra) = view_in(w, profile);
    let (win, view) = (w.clone(), v.clone());
    ways::when_calm(v.tor(), move || {
        let me = win.shell.delegate.clone();
        let go = RcBlock::new(move |d: NonNull<WKDownload>| {
            me.keep(unsafe { d.as_ref() });
            if extra { let (w, v) = (win.clone(), v.clone()); later(0.0, move || v.close(&w.shell)) }
        });
        unsafe { view.web.startDownloadUsingRequest_completionHandler(&NSURLRequest::requestWithURL(&u), &go) };
    });
}
/// WebKit's connections start over because `profile` goes another way now. Its own downloads stop, the rest go on by
/// themselves in a moment.
fn pause_downloads(profile: u32) {
    let all: Vec<_> = with(|a| a.plat.downloads.borrow().iter().filter(|d| d.1 > 0).cloned().collect());
    for (d, id) in all {
        let own = with(|a| a.plat.came.borrow().get(&id).is_none_or(|c| c.0 == profile));
        let done = RcBlock::new(move |rest: *mut NSData| {
            with(|a| a.plat.downloads.borrow_mut().retain(|d| d.1 != id));
            let rest = unsafe { rest.as_ref() };
            if let Some(r) = rest { can_resume(id, r) }
            if own || rest.is_none() { app::download_ended(None, id, app::End::Stopped) } else { ways::go_on_later(id) }
        });
        unsafe { d.cancel(Some(&done)) };
    }
}
fn go_on(id: u32) {
    let private = with(|a| a.downloads.borrow().iter().find(|d| d.id == id).map(|d| d.private));
    let w = private.and_then(|p| app::windows().into_iter().find(|w| w.private == p));
    if !w.is_some_and(|w| resume_download(&w, id)) { app::download_ended(None, id, app::End::Stopped) }
}

// ── notifications ──

/// UserNotifications only works inside an app bundle.
fn bell() -> Option<Retained<UNUserNotificationCenter>> { NSBundle::mainBundle().bundleIdentifier().map(|_| UNUserNotificationCenter::currentNotificationCenter()) }
/// Shows a website's notification. macOS asks for its own permission the first time.
pub fn notify(title: &str, body: &str, site: &str, tab: u32, id: &str) {
    let Some(b) = bell() else { return };
    let c = UNMutableNotificationContent::new();
    c.setTitle(&s(title));
    c.setSubtitle(&s(site));
    c.setBody(&s(body));
    if !cfg!(feature = "drive") { c.setSound(Some(&UNNotificationSound::defaultSound())) }
    let name = format!("{tab}:{id}");
    let ask = RcBlock::new(move |ok: Bool, _: *mut NSError| if cfg!(feature = "drive") { println!("notifications allowed by macOS: {}", ok.as_bool()) });
    b.requestAuthorizationWithOptions_completionHandler(UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound, &ask);
    b.addNotificationRequest_withCompletionHandler(&UNNotificationRequest::requestWithIdentifier_content_trigger(&s(&name), &c, None), None);
}

// ── blocking ──

pub const GUARD: &str = "guard";
pub const CLEAN: &str = "clean";
pub const SIGNAL: &str = "signal";
pub const LOCAL: &str = "local";
/// What knows about single addresses, beside WebKit's own lists.
const ENGINE: &str = "engine";
/// What stops ads and trackers, in the parts WebKit prepares side by side.
pub const BLOCK: [&str; webkit::PARTS] = ["block-0", "block-1"];
fn local_rules() -> String { serde_json::Value::from(net::local_filters().into_iter().map(|f| serde_json::json!({"trigger": {"url-filter": f}, "action": {"type": "block"}})).collect::<Vec<_>>()).to_string() }
/// Only used where WebKit can't send the signal by itself.
const SIGNAL_RULES: &str = r#"[{"trigger":{"url-filter":"^https?://"},"action":{"type":"modify-headers","priority":1,"modify-headers":{"request-headers":[{"header":"Sec-GPC","operation":"set","value":"1"}]}}}]"#;
fn load_rules() {
    let small: [(&'static str, String); 4] = [(GUARD, onion::GUARD_RULES.into()), (LOCAL, local_rules()), (CLEAN, net::clean_rules()), (SIGNAL, SIGNAL_RULES.into())];
    // And one for what a page is told to hide.
    with(|a| a.plat.left.replace(small.iter().map(|x| x.0).chain(BLOCK).chain([ENGINE]).collect()));
    let mut current = vec![];
    for (name, text) in small {
        let id = format!("{name}-{}", block::version(&text));
        current.push(id.clone());
        find_rules(name, 0, id, move || text);
    }
    load_blocker(current);
}
/// The big ones, in the way that is chosen in Settings. Also when that changes: pages keep the old ones until the new ones are there.
fn load_blocker(mut current: Vec<String>) {
    let strict = block::strict();
    let turn = with(|a| { a.plat.turn.set(a.plat.turn.get() + 1); a.plat.turn.get() });
    std::thread::spawn(move || {
        let texts = Arc::new(block::texts());
        let mark = format!("{}-{}-{}", block::version(&texts.concat()), webkit::VERSION, if strict { "strict" } else { "standard" });
        let all = texts.clone();
        DispatchQueue::main().exec_async(move || {
            // The parts come out of the lists together.
            let made: Arc<OnceLock<[String; webkit::PARTS]>> = Default::default();
            for (i, name) in BLOCK.into_iter().enumerate() {
                let (id, made, texts) = (format!("{name}-{mark}"), made.clone(), all.clone());
                current.push(id.clone());
                find_rules(name, turn, id, move || made.get_or_init(|| webkit::lists(&texts, strict, block::stand_in))[i].clone());
            }
            if current.len() > BLOCK.len() { drop_rules(current) }
        });
        // The small fixes for sites take a tenth of the time. They go first, so that no page opens without them however slow this Mac is.
        let js = block::fixes_js(&texts);
        DispatchQueue::main().exec_async(move || if newest(ENGINE, turn) { app::got_fixes(js) });
        let e = block::load(&texts, false);
        DispatchQueue::main().exec_async(move || {
            if newest(ENGINE, turn) { with(|a| *a.plat.engine.borrow_mut() = Some(e)) }
            loaded(ENGINE);
        });
    });
}
pub fn blocking_changed() { load_blocker(vec![]) }
/// A finished text on its way to the main thread.
struct Text(Retained<NSString>);
// SAFETY: nobody changes it any more, and whoever made it has let go of it.
unsafe impl Send for Text {}
/// The compiled copy WebKit has kept, or a new one from what `text` gives.
fn find_rules(name: &'static str, turn: u32, id: String, text: impl FnOnce() -> String + Send + 'static) { compiled(id, text, move |r| use_rules(name, r.filter(|_| newest(name, turn)))) }
fn newest(name: &'static str, turn: u32) -> bool { with(|a| { let mut l = a.plat.came_of.borrow_mut(); let at = l.entry(name).or_default(); let new = turn >= *at; if new { *at = turn } new }) }
type Rules = Option<Retained<WKContentRuleList>>;
fn compiled(id: String, text: impl FnOnce() -> String + Send + 'static, then: impl FnOnce(Rules) + 'static) {
    look_up(&id.clone(), move |r| {
        if r.is_some() { return then(r) }
        let own = id.clone();
        beside(move || { let t = text(); (t.len() > 200_000 && compiled_beside(&own, &t), Text(s(&t))) }, move |(there, Text(json))| {
            if !there { return compile(&id, &json, then) }
            look_up(&id.clone(), move |r| if r.is_some() { then(r) } else { compile(&id, &json, then) });
        });
    });
}
fn look_up(id: &str, then: impl FnOnce(Rules) + 'static) {
    let Some(store) = (unsafe { WKContentRuleListStore::defaultStore(mtm()) }) else { return then(None) };
    let then = Cell::new(Some(then));
    let found = RcBlock::new(move |r: *mut WKContentRuleList, _: *mut NSError| if let Some(f) = then.take() { f(unsafe { Retained::retain(r) }) });
    unsafe { store.lookUpContentRuleListForIdentifier_completionHandler(Some(&s(id)), Some(&found)) };
}
fn compile(id: &str, json: &NSString, then: impl FnOnce(Rules) + 'static) {
    let Some(store) = (unsafe { WKContentRuleListStore::defaultStore(mtm()) }) else { return then(None) };
    let (name, then) = (id.to_string(), Cell::new(Some(then)));
    let made = RcBlock::new(move |r: *mut WKContentRuleList, e: *mut NSError| {
        let r = unsafe { Retained::retain(r) };
        if r.is_none() { eprintln!("aphelion: list {name} failed: {:?}", unsafe { e.as_ref() }) }
        if let Some(f) = then.take() { f(r) }
    });
    unsafe { store.compileContentRuleListForIdentifier_encodedContentRuleList_completionHandler(Some(&s(id)), Some(json), Some(&made)) };
}
/// WebKit reads a list on the main thread, and with a large one everything stands still meanwhile. So another Aphelion that nobody
/// sees does it, and leaves the result where this one finds it. False when that didn't work: then it happens here after all.
fn compiled_beside(id: &str, json: &str) -> bool {
    use std::io::Write;
    let Ok(me) = std::env::current_exe() else { return false };
    let Ok(mut c) = std::process::Command::new(me).args(["--rules", id]).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn() else { return false };
    let given = c.stdin.take().is_some_and(|mut i| i.write_all(json.as_bytes()).is_ok());
    if !given { c.kill().ok(); }
    c.wait().is_ok_and(|e| given && e.success())
}
/// The other Aphelion: `--rules` and the name, and the list comes in where typed text would.
fn rules_only(id: &str) {
    use std::io::Read;
    let mut json = String::new();
    if id.is_empty() || std::io::stdin().read_to_string(&mut json).is_err() { std::process::exit(2) }
    compile(id, &s(&json), |r| std::process::exit(if r.is_some() { 0 } else { 1 }));
    // It never outlives its use.
    std::thread::spawn(|| { std::thread::sleep(std::time::Duration::from_secs(60)); std::process::exit(3) });
    objc2_foundation::NSRunLoop::mainRunLoop().run();
}
/// Compiled copies of older lists.
fn drop_rules(current: Vec<String>) {
    let Some(store) = (unsafe { WKContentRuleListStore::defaultStore(mtm()) }) else { return };
    let old = RcBlock::new(move |ids: *mut NSArray<NSString>| {
        let Some(store) = MainThreadMarker::new().and_then(|m| unsafe { WKContentRuleListStore::defaultStore(m) }) else { return };
        for id in unsafe { ids.as_ref() }.into_iter().flat_map(|a| a.iter()).filter(|i| !current.contains(&i.to_string())) {
            let none = RcBlock::new(|_: *mut NSError| {});
            unsafe { store.removeContentRuleListForIdentifier_completionHandler(Some(&id), Some(&none)) };
        }
    });
    unsafe { store.getAvailableContentRuleListIdentifiers(Some(&old)) };
    std::thread::spawn(sweep_rules);
}
/// When Aphelion quits while WebKit is writing a list, the half of it stays behind, and nobody else ever takes it away.
/// They are called ContentRuleList and six letters. A finished one has a dash there.
fn sweep_rules() {
    let (Some(home), Some(id)) = (std::env::var_os("HOME"), NSBundle::mainBundle().bundleIdentifier()) else { return };
    let Ok(all) = std::fs::read_dir(std::path::Path::new(&home).join("Library/WebKit").join(id.to_string()).join("ContentRuleLists")) else { return };
    for f in all.flatten() {
        let old = f.metadata().is_ok_and(|m| m.is_file() && m.modified().ok().and_then(|t| t.elapsed().ok()).is_some_and(|t| t.as_secs() > 86400));
        if old && half_a_list(&f.file_name().to_string_lossy()) { let _ = std::fs::remove_file(f.path()); }
    }
}
fn half_a_list(name: &str) -> bool { name.strip_prefix("ContentRuleList").is_some_and(|r| r.len() == 6 && r.bytes().all(|b| b.is_ascii_alphanumeric())) }
#[cfg(test)]
#[test]
fn only_halves_are_swept() {
    for n in ["ContentRuleList1By5wd", "ContentRuleListjqvq3J"] { assert!(half_a_list(n), "{n}") }
    for n in ["ContentRuleList-guard-a2a5e9c430c7c21f", "ContentRuleList-clean", "ContentRuleList", "ContentRuleList-abcde", "Other1By5wd"] { assert!(!half_a_list(n), "{n}") }
}
fn use_rules(name: &'static str, r: Option<Retained<WKContentRuleList>>) {
    if let Some(r) = r {
        let before = with(|a| { let mut l = a.plat.rules.borrow_mut(); l.iter().position(|x| x.0 == name).map(|i| l.remove(i).1) });
        for w in app::windows() {
            for v in w.tabs.borrow().iter().filter_map(|t| t.view.borrow().clone()).filter(|v| v.wants(name)) {
                v.swap_rules(name, before.as_ref(), &r);
            }
        }
        with(|a| if name == GUARD { *a.plat.guard.borrow_mut() = Some(r) } else { a.plat.rules.borrow_mut().push((name, r)) });
        if name == GUARD { ways::release() }
    }
    loaded(name)
}
/// Pages may open once the last one is in.
fn loaded(name: &str) {
    let last = with(|a| { let mut l = a.plat.left.borrow_mut(); let some = !l.is_empty(); l.retain(|n| *n != name); some && l.is_empty() });
    if last { app::ready() }
}
pub fn engine<T>(f: impl FnOnce(&adblock::Engine) -> T) -> Option<T> { with(|a| a.plat.engine.borrow().as_ref().map(f)) }

// ── app and menus ──

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "AphelionApp"]
    pub struct AppDelegate;

    unsafe impl NSObjectProtocol for AppDelegate {}
    unsafe impl NSApplicationDelegate for AppDelegate {
        #[unsafe(method(applicationWillFinishLaunching:))]
        fn will(&self, _n: &NSNotification) {
            menus(self);
            if let Some(b) = bell() { b.setDelegate(Some(ProtocolObject::from_ref(self))) }
        }
        #[unsafe(method(applicationDidFinishLaunching:))]
        fn did(&self, _n: &NSNotification) {
            load_rules();
            agents::serve();
            if !HIDDEN.get() { start() }
            // Not in the way of the first window.
            later(3.0, widgets::tell);
        }
        #[unsafe(method(applicationShouldHandleReopen:hasVisibleWindows:))]
        fn reopen(&self, _a: &NSApplication, seen: bool) -> bool {
            if HIDDEN.get() { wake() } else if !seen { app::fresh(); }
            true
        }
        #[unsafe(method(application:openURLs:))]
        fn open(&self, _a: &NSApplication, urls: &NSArray<NSURL>) {
            let list: Vec<String> = urls.iter().filter_map(|u| u.absoluteString()).map(|u| u.to_string()).collect();
            later(0.0, move || { wake(); for u in list { if let Some(by) = crate::me::from_link(&u) { crate::me::invited(&by) } else if u.starts_with("http") || u.starts_with("file:") { app::normal().new_tab(&u, true); } } });
        }
        #[unsafe(method(applicationDidResignActive:))]
        fn away(&self, _n: &NSNotification) { for w in app::windows() { w.lock(); } }
        #[unsafe(method(applicationWillTerminate:))]
        fn quit(&self, _n: &NSNotification) {
            app::leaving();
            with(|a| a.quitting.set(true));
            crate::update::leaving();
        }
        /// Right click on Aphelion in the Dock.
        #[unsafe(method_id(applicationDockMenu:))]
        fn dock(&self, _a: &NSApplication) -> Option<Retained<NSMenu>> {
            let m = NSMenu::new(self.mtm());
            for (t, tag) in [("New Window", 2), ("New Private Window", 3)] {
                let i = unsafe { NSMenuItem::initWithTitle_action_keyEquivalent(NSMenuItem::alloc(self.mtm()), &s(t), Some(sel!(run:)), ns_string!("")) };
                unsafe { i.setTarget(Some(self)) };
                i.setTag(tag);
                m.addItem(&i);
            }
            Some(m)
        }
        #[unsafe(method(applicationSupportsSecureRestorableState:))]
        fn secure(&self, _a: &NSApplication) -> bool { true }
    }
    unsafe impl UNUserNotificationCenterDelegate for AppDelegate {
        #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
        fn present(&self, _c: &UNUserNotificationCenter, _n: &UNNotification, done: &DynBlock<dyn Fn(UNNotificationPresentationOptions)>) {
            done.call((UNNotificationPresentationOptions::Banner | UNNotificationPresentationOptions::Sound,));
        }
        #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
        fn answered(&self, _c: &UNUserNotificationCenter, r: &UNNotificationResponse, done: &DynBlock<dyn Fn()>) {
            let name = r.notification().request().identifier().to_string();
            done.call(());
            DispatchQueue::main().exec_async(move || clicked(&name));
        }
    }
    impl AppDelegate {
        #[unsafe(method(run:))]
        fn run(&self, item: &NSMenuItem) {
            app::command(item.tag() as i32, None);
            // From the Dock, Aphelion may still be behind other apps.
            if matches!(item.tag(), 2 | 3) { NSApplication::sharedApplication(self.mtm()).activate() }
        }
    }
);

/// A notification was clicked: go to the tab it came from and tell the page.
fn clicked(name: &str) {
    let Some((tab, id)) = name.split_once(':').and_then(|(t, i)| Some((t.parse::<u32>().ok()?, i))) else { return };
    for w in app::windows() {
        if let Some(t) = w.tab(tab) {
            w.select(tab);
            w.shell.front();
            NSApplication::sharedApplication(mtm()).activate();
            if let Some(v) = t.view.borrow().clone() { v.touch(&format!("__aphelion.click({})", serde_json::Value::from(id)), |_| {}) }
            return;
        }
    }
}

thread_local!(static KEY: Cell<Option<(u16, bool)>> = const { Cell::new(None) });
/// The key that was pressed last is still down, together with the Command key if that was.
pub fn key_held() -> bool {
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" { fn CGEventSourceKeyState(source: i32, key: u16) -> bool; }
    // SAFETY: it only looks a key up. 0 is what everything plugged in and this session say together.
    KEY.get().is_some_and(|(key, command)| unsafe { CGEventSourceKeyState(0, key) } && (!command || NSEvent::modifierFlags_class().contains(NSEventModifierFlags::Command)))
}
/// APHELION_UNSEEN: a test that shows no window and takes no keys from whoever is using this Mac.
#[cfg(feature = "drive")]
pub fn unseen() -> bool { std::env::var_os("APHELION_UNSEEN").is_some() }
thread_local!(static HIDDEN: Cell<bool> = const { Cell::new(false) });
#[cfg(feature = "drive")]
thread_local!(pub static TAPS: Cell<u32> = const { Cell::new(0) });
/// A tap in the trackpad. The system only gives it while a finger is on there, and not at all when you turned it off.
pub fn tap() {
    #[cfg(feature = "drive")]
    TAPS.set(TAPS.get() + 1);
    NSHapticFeedbackManager::defaultPerformer().performFeedbackPattern_performanceTime(NSHapticFeedbackPattern::Alignment, NSHapticFeedbackPerformanceTime::Now)
}
/// It was started for an AI agent, without a window. Now you want to use it yourself.
fn wake() {
    if !HIDDEN.replace(false) { return }
    NSApplication::sharedApplication(mtm()).setActivationPolicy(NSApplicationActivationPolicy::Regular);
    start()
}
fn start() {
    app::started();
    ways::finish_drops();
    #[cfg(feature = "drive")]
    let quiet = unseen();
    #[cfg(not(feature = "drive"))]
    let quiet = false;
    if !quiet { NSApplication::sharedApplication(mtm()).activate() }
    // The screen sleeps, someone else signs in, or this Mac gets locked.
    let gone = RcBlock::new(|_: NonNull<NSNotification>| app::away());
    let (own, all) = (NSWorkspace::sharedWorkspace().notificationCenter(), NSDistributedNotificationCenter::defaultCenter());
    for (at, name) in [(&*own, unsafe { NSWorkspaceScreensDidSleepNotification }), (&own, unsafe { NSWorkspaceSessionDidResignActiveNotification }), (&all, ns_string!("com.apple.screenIsLocked"))] {
        std::mem::forget(unsafe { at.addObserverForName_object_queue_usingBlock(Some(name), None, Some(&NSOperationQueue::mainQueue()), &gone) });
    }
    let find = |ev: &NSEvent| app::windows().into_iter().find(|w| w.shell.window.windowNumber() == ev.windowNumber());
    let keys = RcBlock::new(move |e: NonNull<NSEvent>| -> *mut NSEvent {
        let ev = unsafe { e.as_ref() };
        let flags = ev.modifierFlags();
        if !ev.isARepeat() { KEY.set(Some((ev.keyCode(), flags.contains(NSEventModifierFlags::Command)))) }
        // Settings waits for new keys. Esc is for the page: you would rather not.
        if crate::keys::listening() && let Some(w) = find(ev) && ev.keyCode() != 53 && crate::keys::hear(&w, typed(ev), ev.isARepeat()) { return std::ptr::null_mut() }
        if ev.keyCode() == 48 && flags.contains(NSEventModifierFlags::Control) {
            app::command(if flags.contains(NSEventModifierFlags::Shift) { 41 } else { 40 }, find(ev));
            return std::ptr::null_mut();
        }
        // A page you only look at.
        if let Some(w) = app::windows().into_iter().find(|w| w.peeks()) {
            let bare = !flags.intersects(NSEventModifierFlags::Command | NSEventModifierFlags::Option | NSEventModifierFlags::Control | NSEventModifierFlags::Shift);
            let only = flags.contains(NSEventModifierFlags::Command) && !flags.intersects(NSEventModifierFlags::Option | NSEventModifierFlags::Control | NSEventModifierFlags::Shift);
            if ev.keyCode() == 53 && bare { later(0.0, move || w.end_peek()); return std::ptr::null_mut() }
            if only && ev.charactersIgnoringModifiers().is_some_and(|c| c.to_string() == "o") { later(0.0, move || w.keep_peek()); return std::ptr::null_mut() }
        }
        // The ones you chose go before everything else, also before the page. Holding them repeats zooming and stepping, never closing or opening.
        if let Some(w) = find(ev) && let Some(tag) = typed(ev).and_then(|k| crate::keys::yours(&k)) {
            if !ev.isARepeat() || matches!(tag, 12..=15 | 40 | 41) { later(0.0, move || app::command(tag, Some(w))) }
            return std::ptr::null_mut();
        }
        if ext::key(ev) { return std::ptr::null_mut() }
        // F12 opens the tools, as in other browsers.
        if ev.keyCode() == 111 { app::command(70, find(ev)); return std::ptr::null_mut() }
        // Esc three times within a second, in a private window only.
        if let Some(w) = find(ev).filter(|w| w.private) {
            let (n, t) = w.shell.escapes.get();
            if ev.keyCode() == 53 && !ev.isARepeat() {
                let n = if ev.timestamp() - t < 0.6 { n + 1 } else { 1 };
                w.shell.escapes.set((n, ev.timestamp()));
                if n >= 3 { later(0.0, app::erase_private); return std::ptr::null_mut() }
            } else {
                w.shell.escapes.set((0, 0.0));
            }
        }
        // Tab, the arrows, Return, Space, Esc and F6 work in an open panel, unless you are typing in the bar.
        let key = match ev.keyCode() { 48 => if flags.contains(NSEventModifierFlags::Shift) { Key::Back } else { Key::Next }, 125 => Key::Down, 126 => Key::Up, 36 | 76 | 49 => Key::Go, 53 => Key::Leave, 97 => Key::Into, _ => return e.as_ptr() };
        if flags.intersects(NSEventModifierFlags::Command | NSEventModifierFlags::Option | NSEventModifierFlags::Control) { return e.as_ptr() }
        if find(ev).is_some_and(|w| !w.locked.get() && !w.shell.writing() && w.key(key)) { return std::ptr::null_mut() }
        e.as_ptr()
    });
    let clicks = RcBlock::new(move |e: NonNull<NSEvent>| -> *mut NSEvent {
        let ev = unsafe { e.as_ref() };
        if let Some(w) = find(ev).filter(|w| !w.locked.get() && !w.shell.covered(ev.locationInWindow()) && !shell::inside(w.shell.bar.frame(), ev.locationInWindow())) {
            let p = w.shell.stage.convertPoint_fromView(ev.locationInWindow(), None);
            let hit = w.tabs.borrow().iter().filter_map(|t| t.view.borrow().clone()).find(|v| unsafe { v.web.superview() }.is_some() && shell::inside(v.web.frame(), p));
            if let Some(v) = hit.filter(|_| shell::inside(w.shell.stage.bounds(), p)) { w.page_clicked(&v); w.beside_peek(Some(&v)) }
        }
        e.as_ptr()
    });
    for (mask, b) in [(NSEventMask::KeyDown, &keys), (NSEventMask::LeftMouseDown, &clicks)] {
        if let Some(m) = unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(mask, b) } { std::mem::forget(m) }
    }
    // Started by a script it isn't the front app, and then gets no keys and no first click.
    #[cfg(feature = "drive")]
    #[allow(deprecated)]
    { if !quiet { NSApplication::sharedApplication(mtm()).activateIgnoringOtherApps(true) } crate::drive::start() }
}

/// The keys of an event, for keys.rs.
fn typed(ev: &NSEvent) -> Option<Keys> {
    let f = ev.modifierFlags();
    let how = [(NSEventModifierFlags::Command, keys::MAIN), (NSEventModifierFlags::Shift, keys::SHIFT), (NSEventModifierFlags::Option, keys::ALT), (NSEventModifierFlags::Control, keys::CTRL)].iter().filter(|m| f.contains(m.0)).fold(0, |a, m| a | m.1);
    Some(Keys::new(how, match ev.keyCode() {
        48 => "tab", 51 => "back", 117 => "del", 123 => "left", 124 => "right", 125 => "down", 126 => "up", 115 => "home", 119 => "end", 116 => "pageup", 121 => "pagedown", 49 => "space", 36 | 76 => "enter", 53 => return None,
        122 => "f1", 120 => "f2", 99 => "f3", 118 => "f4", 96 => "f5", 97 => "f6", 98 => "f7", 100 => "f8", 101 => "f9", 109 => "f10", 103 => "f11", 111 => "f12",
        // Without Shift, so it is the same key on every keyboard. One that waits for the next letter, like ´, has none.
        _ => return ev.charactersByApplyingModifiers(NSEventModifierFlags::empty()).map(|c| c.to_string().to_lowercase()).filter(|c| c.chars().count() == 1 && !c.chars().any(char::is_control)).map(|c| Keys::new(how, &c)),
    }))
}
/// Shows a command's keys in a menu, and lets the menu listen for them.
fn put_keys(i: &NSMenuItem, k: Option<Keys>) {
    let Some(k) = k else { return i.setKeyEquivalent(ns_string!("")) };
    let key: String = match k.key() {
        "tab" => "\t".into(), "back" => "\u{8}".into(), "del" => "\u{f728}".into(), "space" => " ".into(), "enter" => "\r".into(), "up" => "\u{f700}".into(), "down" => "\u{f701}".into(), "left" => "\u{f702}".into(), "right" => "\u{f703}".into(),
        "home" => "\u{f729}".into(), "end" => "\u{f72b}".into(), "pageup" => "\u{f72c}".into(), "pagedown" => "\u{f72d}".into(),
        f if f.len() > 1 && f.starts_with('f') => char::from_u32(0xf703 + f[1..].parse::<u32>().unwrap_or(1)).unwrap_or(' ').to_string(),
        c => c.into(),
    };
    i.setKeyEquivalent(&s(&key));
    i.setKeyEquivalentModifierMask([(NSEventModifierFlags::Command, keys::MAIN), (NSEventModifierFlags::Shift, keys::SHIFT), (NSEventModifierFlags::Option, keys::ALT), (NSEventModifierFlags::Control, keys::CTRL)].iter().filter(|m| k.how() & m.1 != 0).fold(NSEventModifierFlags::empty(), |a, m| a | m.0));
}
/// Other keys were chosen: the menu bar shows them from now on. Menus in a window are made anew every time.
pub fn keys_changed() {
    let Some(bar) = NSApplication::sharedApplication(mtm()).mainMenu() else { return };
    for m in bar.itemArray().iter().filter_map(|i| i.submenu()) {
        for i in m.itemArray().iter().filter(|i| i.action() == Some(sel!(run:))) {
            let on = app::offers(i.tag() as i32);
            i.setHidden(!on);
            put_keys(&i, keys::in_menu(i.tag() as i32).filter(|_| on));
        }
        // A menu with nothing in it isn't there either.
        if let Some(top) = unsafe { m.supermenu() }.and_then(|b| b.itemArray().iter().find(|i| i.submenu().is_some_and(|s| s == m))) { top.setHidden(m.itemArray().iter().all(|i| i.isHidden())) }
    }
}
/// Which keys this Mac uses here for the signs in shortcuts that would take three on some keyboards. Only the lines in the menu bar know: Back and
/// Forward have those two, as long as you didn't give them others.
pub fn signs_here() -> std::collections::HashMap<String, String> {
    let Some(bar) = MainThreadMarker::new().and_then(|m| NSApplication::sharedApplication(m).mainMenu()) else { return Default::default() };
    let line = |tag: isize| bar.itemArray().iter().filter_map(|i| i.submenu()).find_map(|m| m.itemArray().iter().find(|i| i.tag() == tag));
    let got = |tag: isize| line(tag).filter(|_| !keys::changed(tag as i32)).map(|i| i.keyEquivalent().to_string().to_lowercase()).filter(|k| k.chars().count() == 1);
    [("[", 20), ("]", 21)].into_iter().filter_map(|(sign, tag)| Some((sign.to_string(), got(tag)?))).collect()
}
fn mods(m: u8) -> NSEventModifierFlags {
    NSEventModifierFlags::Command | match m { 1 => NSEventModifierFlags::Shift, 2 => NSEventModifierFlags::Option, _ => NSEventModifierFlags::empty() }
}
fn menus(target: &AppDelegate) {
    let mtm = target.mtm();
    let app = NSApplication::sharedApplication(mtm);
    let bar = NSMenu::new(mtm);
    let item = |t: &str, a, k: &str| unsafe { NSMenuItem::initWithTitle_action_keyEquivalent(NSMenuItem::alloc(mtm), &s(t), a, &s(k)) };
    let add = |title: &str| {
        let (m, i) = (NSMenu::initWithTitle(NSMenu::alloc(mtm), &s(title)), NSMenuItem::new(mtm));
        i.setSubmenu(Some(&m));
        bar.addItem(&i);
        m
    };
    let own = |t: &str, k: &str, tag: i32| {
        let i = item(t, Some(sel!(run:)), k);
        unsafe { i.setTarget(Some(target)) };
        i.setTag(tag as isize);
        i
    };
    let m = add("Aphelion");
    m.addItem(&own("About Aphelion", "", 63));
    m.addItem(&own("Settings", ",", 60));
    m.addItem(&NSMenuItem::separatorItem(mtm));
    let services = NSMenu::initWithTitle(NSMenu::alloc(mtm), ns_string!("Services"));
    let i = item("Services", None, "");
    i.setSubmenu(Some(&services));
    m.addItem(&i);
    app.setServicesMenu(Some(&services));
    m.addItem(&NSMenuItem::separatorItem(mtm));
    m.addItem(&item("Hide Aphelion", Some(sel!(hide:)), "h"));
    let others = item("Hide Others", Some(sel!(hideOtherApplications:)), "h");
    others.setKeyEquivalentModifierMask(mods(2));
    m.addItem(&others);
    m.addItem(&item("Show All", Some(sel!(unhideAllApplications:)), ""));
    m.addItem(&NSMenuItem::separatorItem(mtm));
    m.addItem(&item("Quit Aphelion", Some(sel!(terminate:)), "q"));
    for (name, items) in MENUS {
        let m = add(name);
        for (t, k, md, tag) in *items {
            let i = own(t, k, *tag);
            i.setKeyEquivalentModifierMask(mods(*md));
            m.addItem(&i);
        }
        if *name == "File" {
            let m = add("Edit");
            for (t, a, k) in [("Undo", sel!(undo:), "z"), ("Redo", sel!(redo:), "Z"), ("Cut", sel!(cut:), "x"), ("Copy", sel!(copy:), "c"), ("Paste", sel!(paste:), "v"), ("Select All", sel!(selectAll:), "a")] { m.addItem(&item(t, Some(a), k)) }
            let plain = item("Paste and Match Style", Some(sel!(pasteAsPlainText:)), "v");
            plain.setKeyEquivalentModifierMask(mods(2) | NSEventModifierFlags::Shift);
            m.insertItem_atIndex(&plain, 5);
        }
    }
    let m = add("Window");
    m.addItem(&item("Minimize", Some(sel!(performMiniaturize:)), "m"));
    m.addItem(&item("Zoom", Some(sel!(performZoom:)), ""));
    let full = item("Enter Full Screen", Some(sel!(toggleFullScreen:)), "f");
    full.setKeyEquivalentModifierMask(NSEventModifierFlags::Command | NSEventModifierFlags::Control);
    m.addItem(&full);
    m.addItem(&NSMenuItem::separatorItem(mtm));
    m.addItem(&item("Bring All to Front", Some(sel!(arrangeInFront:)), ""));
    app.setWindowsMenu(Some(&m));
    let m = add("Help");
    m.addItem(&own("Aphelion Help", "", 67));
    m.addItem(&own("Keyboard Shortcuts", "", 64));
    m.addItem(&NSMenuItem::separatorItem(mtm));
    m.addItem(&own("Send Feedback…", "", 65));
    app.setHelpMenu(Some(&m));
    app.setMainMenu(Some(&bar));
}

/// A Hush that still runs would go on writing in the folder that moves, so it has to quit first. False when you would rather not.
/// The system shows the question: this early, one of our own couldn't be used with VoiceOver.
fn hush_quit() -> bool {
    use objc2_core_foundation::{CFString, CFURL, CFUserNotification, kCFUserNotificationPlainAlertLevel};
    let me = NSRunningApplication::currentApplication();
    let Some(id) = me.bundleIdentifier().filter(|_| crate::store::moving()) else { return true };
    let old = || NSRunningApplication::runningApplicationsWithBundleIdentifier(&id).iter().filter(|r| r.processIdentifier() != me.processIdentifier()).collect::<Vec<_>>();
    let icon = NSBundle::mainBundle().resourcePath().and_then(|p| CFURL::from_file_path(format!("{p}/Aphelion.icns")));
    let t = CFString::from_static_str;
    while !old().is_empty() {
        let mut answer = 0;
        let failed = unsafe { CFUserNotification::display_alert(0.0, kCFUserNotificationPlainAlertLevel, icon.as_deref(), None, None, Some(&t("Quit Hush first")), Some(&t("Aphelion is the new name of Hush. It takes over your tabs, bookmarks and settings.")), Some(&t("Quit Hush")), Some(&t("Cancel")), None, &mut answer) };
        // The two lowest bits say which button. The first one is 0.
        if failed != 0 || answer & 3 != 0 { return false }
        // The usual way, so it saves its tabs.
        for r in old() { r.terminate(); }
        for _ in 0..80 { if old().is_empty() { break } NSRunLoop::mainRunLoop().runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(0.1)); }
    }
    true
}

pub fn main() {
    let how = std::env::args().nth(1).unwrap_or_default();
    if how == "--mcp" { return agents::between() }
    if how == "--rules" { return rules_only(&std::env::args().nth(2).unwrap_or_default()) }
    HIDDEN.set(how == "--agents");
    let mtm = mtm();
    let a = NSApplication::sharedApplication(mtm);
    #[cfg(feature = "drive")]
    let quiet = HIDDEN.get() || unseen();
    #[cfg(not(feature = "drive"))]
    let quiet = HIDDEN.get();
    a.setActivationPolicy(if quiet { NSApplicationActivationPolicy::Accessory } else { NSApplicationActivationPolicy::Regular });
    if !hush_quit() { return }
    app::begin();
    let d: Retained<AppDelegate> = unsafe { msg_send![AppDelegate::alloc(mtm), init] };
    a.setDelegate(Some(ProtocolObject::from_ref(&*d)));
    let _hold = d.retain();
    a.run();
}

#[cfg(test)]
mod classes {
    /// In a test, a class says when the system doesn't know one of the methods it claims to stand in for.
    #[test]
    fn the_system_knows_every_method() { <super::Beat as objc2::ClassType>::class(); <super::AppDelegate as objc2::ClassType>::class(); }
}

/// What you called this computer.
#[allow(deprecated)]
pub fn called() -> String { objc2_foundation::NSHost::currentHost().localizedName().map_or(String::new(), |n| n.to_string()) }
/// How Everyday reaches the internet, for a connection of Aphelion's own.
pub fn road() -> crate::sync::wire::Road { ways::road() }
