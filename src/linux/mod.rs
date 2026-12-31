//! The Linux version: the app itself, its shortcuts, notifications, saved logins and small helpers. GTK shows the windows and
//! WebKitGTK the pages.
pub mod agents;
pub mod draw;
pub mod ext;
#[cfg(feature = "drive")]
pub mod hands;
pub mod hear;
mod menu;
mod rules;
mod shell;
pub mod update;
pub mod voice;
mod ways;
pub mod web;

pub use draw::{Icon, small_picture};
pub use rules::{blocking_changed, lists_changed};
pub use shell::{Shell, Small};
pub use ways::{changed as route_changed, drop_profile, road, wipe};
pub use web::{Saved, View};

/// Whether this system has profiles, other connections, clean links, the signal, the guard for your own network,
/// the site report and "Fix this page".
pub const PROFILES: bool = true;

use crate::app::{self, MENUS, with};
use crate::keys::{self, Keys};
use crate::win::{Key, Win};
use gtk4::prelude::*;
use gtk4::{gdk, gio, glib};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

/// How a page script reaches Aphelion: channel, action, value. WebKitGTK doesn't say which page a message is from, so the message does:
/// Aphelion's own pages know a word that no website gets to see. What comes back is what the page has to hide.
pub const POST_JS: &str = "((c,a,v)=>window.webkit?.messageHandlers?.[c]?.postMessage(JSON.stringify({a,v:String(v),k:'%KEY%',h:location.hostname,m:self===top}))?.then?.(r=>{if(r)globalThis.__aphelionlook?.(JSON.parse(r))}))";
/// Websites' notifications go through Aphelion, so they look and behave the same as on the Mac.
pub const NOTIFY_SHIM: bool = true;
pub const VAULT: &str = "your system’s keyring";
/// What an AI agent has to start, with `--mcp`.
pub fn agents() -> Option<String> { std::env::current_exe().ok().map(|p| p.display().to_string()) }
pub const SHOW_FILE: &str = "Show in folder";
/// Also the name of the .desktop file, which is how the system knows whose window this is.
const APP_ID: &str = if cfg!(feature = "drive") { "com.aphelionbrowser.Test" } else { "com.aphelionbrowser.Aphelion" };

#[derive(Default)]
pub struct State {
    pub ways: ways::Ways,
    rules: rules::Rules,
    /// Running ones, and the page each came from.
    downloads: RefCell<HashMap<u32, (webkit6::Download, Option<View>)>>,
    /// The profile each download came through, and whether that was Tor.
    came: RefCell<HashMap<u32, (u32, bool)>>,
    /// The newest download of an address in a private window. Nothing of those is written down.
    last: RefCell<HashMap<String, u32>>,
}

thread_local!(static GTK: RefCell<Option<gtk4::Application>> = const { RefCell::new(None) });
fn gtk_app() -> Option<gtk4::Application> { GTK.with_borrow(Clone::clone) }

// ── doing things later ──

type Job = Box<dyn FnOnce()>;
pub fn later(secs: f64, f: impl FnOnce() + 'static) {
    let f = Cell::new(Some(f));
    let run = move || if let Some(f) = f.take() { f() };
    // Pages and the picture go on in between, so neither waits for a row of these.
    if secs <= 0.0 { glib::idle_add_local_full(glib::Priority::DEFAULT, move || { run(); glib::ControlFlow::Break }); } else { glib::timeout_add_local_once(Duration::from_secs_f64(secs), run); }
}
pub fn on_main(f: impl FnOnce() + Send + 'static) { glib::MainContext::default().invoke_with_priority(glib::Priority::DEFAULT, f) }
thread_local! {
    static NEXT: RefCell<Vec<Job>> = RefCell::default();
    static ASKED: Cell<u32> = const { Cell::new(0) };
}
/// Runs in time with the screen. While nobody asks, nothing runs. A window that nobody sees gets no pictures, so a timer runs beside it.
pub fn frame(_secs: f64, f: impl FnOnce() + 'static) {
    NEXT.with(|n| n.borrow_mut().push(Box::new(f)));
    if ASKED.get() != 0 { return }
    let turn = app::next_id();
    ASKED.set(turn);
    let run = move || if ASKED.get() == turn { ASKED.set(0); for f in NEXT.with(|n| n.take()) { f() } };
    let seen = app::windows().into_iter().find(|w| w.shell.window.is_mapped() && !w.shell.minimized());
    if let Some(w) = &seen { w.shell.window.add_tick_callback(move |_, _| { run(); glib::ControlFlow::Break }); }
    glib::timeout_add_local_once(Duration::from_millis(if seen.is_some() { 60 } else { 16 }), run);
}
/// Slow work beside the main thread, and its answer back on it.
pub fn beside<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static, done: impl FnOnce(T) + 'static) {
    thread_local!(static WAITING: RefCell<HashMap<u32, Box<dyn std::any::Any>>> = RefCell::default());
    type Done<T> = Box<dyn FnOnce(T)>;
    let id = app::next_id();
    WAITING.with(|w| w.borrow_mut().insert(id, Box::new(Box::new(done) as Done<T>)));
    std::thread::spawn(move || {
        let got = work();
        on_main(move || if let Some(f) = WAITING.with(|w| w.borrow_mut().remove(&id)).and_then(|f| f.downcast::<Done<T>>().ok()) { f(got) });
    });
}

// ── this computer ──

/// How far this computer's clock is from the one in Greenwich: +01:00.
pub fn zone() -> String {
    let n = glib::DateTime::now_local().map_or(0, |t| t.utc_offset().as_minutes());
    format!("{}{:02}:{:02}", if n < 0 { '-' } else { '+' }, n.abs() / 60, n.abs() % 60)
}
/// The day a week begins with on this computer. 0 is Sunday.
pub fn week_starts() -> u32 {
    // Glibc has these numbers, and Rust's list of them doesn't.
    const FIRST_DAY_OF_WEEK_ONE: libc::nl_item = 0x20066;
    const FIRST_WEEKDAY: libc::nl_item = 0x20068;
    // SAFETY: the first is a number in the place of an address, the second an address of one byte. Both are asked for as glibc describes.
    unsafe {
        let base = match libc::nl_langinfo(FIRST_DAY_OF_WEEK_ONE) as usize as u32 { 19_971_130 => 0, 19_971_201 => 1, _ => return 1 };
        let first = libc::nl_langinfo(FIRST_WEEKDAY);
        if first.is_null() { return 1 }
        (base + (*first as u32).max(1) - 1) % 7
    }
}
/// Little memory left, or a computer that has to draw everything without a graphics card: then everything stays small and calm.
pub fn cramped() -> bool {
    let text = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let of = |name: &str| text.lines().find_map(|l| l.strip_prefix(name)?.trim_start_matches(':').trim().split(' ').next()?.parse::<u64>().ok());
    match (of("MemTotal"), of("MemAvailable")) { (Some(all), Some(left)) => left < 700 << 10 || left * 100 < all * 12, _ => false }
}
/// A computer that can't draw much at once: a virtual one, or one with two processors.
pub fn weak() -> bool {
    static IS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *IS.get_or_init(|| std::env::var_os("APHELION_WEAK").map_or_else(|| std::thread::available_parallelism().is_ok_and(|n| n.get() <= 2) || no_graphics_card(), |v| v != "0"))
}
/// Without a driver for a graphics card there is no such file. A virtual computer often has one that only shows pictures.
fn no_graphics_card() -> bool {
    let cards: Vec<String> = std::fs::read_dir("/sys/class/drm").into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("renderD")).filter_map(|e| std::fs::read_link(e.path().join("device/driver")).ok()?.file_name().map(|n| n.to_string_lossy().into_owned())).collect();
    cards.iter().all(|c| matches!(&**c, "vkms" | "vgem" | "simple-framebuffer"))
}
/// What this computer is called.
pub fn called() -> String {
    let own = std::fs::read_to_string("/etc/machine-info").ok().and_then(|t| t.lines().find_map(|l| l.strip_prefix("PRETTY_HOSTNAME=").map(|n| n.trim_matches('"').to_string())));
    own.filter(|n| !n.is_empty()).unwrap_or_else(|| glib::host_name().to_string())
}
/// Ubuntu 24.04, as everyone with it has.
pub fn system() -> String {
    let of = |k: &str| glib::os_info(k).map(|v| v.to_string()).unwrap_or_default();
    let name = format!("{} {}", of("NAME"), of("VERSION_ID"));
    if name.trim().is_empty() { "Linux".into() } else { name.trim().into() }
}
pub fn engine_version() -> String { format!("WebKitGTK {}.{}.{}", webkit6::functions::major_version(), webkit6::functions::minor_version(), webkit6::functions::micro_version()) }
/// The number the system gave this computer when it was installed. It isn't meant to leave it, so what comes out here is only made from it.
pub fn computer() -> Option<String> {
    let id = std::fs::read_to_string("/etc/machine-id").ok().filter(|i| i.trim().len() == 32)?;
    let d = ring::digest::digest(&ring::digest::SHA256, format!("aphelion {}", id.trim()).as_bytes());
    Some(d.as_ref()[..16].iter().map(|b| format!("{b:02x}")).collect())
}
/// How strong the Wi-Fi is, 0 to 1. The network's name isn't asked for. None on a cable.
pub fn wifi() -> Option<(f64, Option<u8>)> {
    let routes = std::fs::read_to_string("/proc/net/route").ok()?;
    let used = routes.lines().skip(1).map(|l| l.split_whitespace().collect::<Vec<_>>()).filter(|l| l.get(1) == Some(&"00000000")).min_by_key(|l| l.get(6).and_then(|m| m.parse::<u32>().ok()).unwrap_or(u32::MAX))?.first()?.to_string();
    let air = std::fs::read_to_string("/proc/net/wireless").ok()?;
    let line = air.lines().find_map(|l| l.trim().strip_prefix(&used)?.strip_prefix(':').map(str::to_string))?;
    let good: f64 = line.split_whitespace().nth(1)?.trim_end_matches('.').parse().ok()?;
    Some(((good / 70.0).clamp(0.0, 1.0), None))
}
/// The languages this computer is set to, with the country: "sv-SE".
pub fn tongues() -> Vec<String> {
    let mut all: Vec<String> = vec![];
    for l in glib::language_names() {
        let l = l.split(['.', '@']).next().unwrap_or("").replace('_', "-");
        if !matches!(&*l, "" | "C" | "POSIX") && !all.contains(&l) { all.push(l) }
    }
    all
}

// ── small helpers ──

/// The key for "in a new tab" is down, for a click or for a line of a menu.
pub fn with_command() -> bool {
    let keys = gdk::Display::default().and_then(|d| d.default_seat()).and_then(|s| s.keyboard());
    keys.is_some_and(|k| k.modifier_state().contains(gdk::ModifierType::CONTROL_MASK))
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
    let Ok(way) = ways::proxy(profile) else { return done(None) };
    let (id, url) = (app::next_id(), url.to_string());
    FETCHES.with(|f| f.borrow_mut().insert(id, Box::new(done)));
    let part = std::sync::Arc::new(AtomicU32::new(0));
    if let Some(f) = seen { watch(id, part.clone(), f) }
    fn watch(id: u32, part: std::sync::Arc<AtomicU32>, f: Box<dyn Fn(f64)>) {
        later(0.1, move || {
            if !FETCHES.with(|w| w.borrow().contains_key(&id)) { return }
            f(part.load(Ordering::Relaxed) as f64 / 10000.0);
            watch(id, part, f);
        });
    }
    std::thread::spawn(move || {
        let how = ureq::Agent::config_builder();
        let a: ureq::Agent = if way.is_some() { how.proxy(way) } else { how }.timeout_connect(Some(Duration::from_secs(20))).timeout_recv_response(Some(Duration::from_secs(40))).timeout_recv_body(Some(Duration::from_secs(900))).user_agent("Mozilla/5.0").build().into();
        let data = a.get(&url).call().ok().filter(|r| r.status() == 200).and_then(|r| {
            use std::io::Read;
            let all = r.headers().get("content-length").and_then(|n| n.to_str().ok()?.parse::<u64>().ok()).unwrap_or(0);
            let (mut body, mut got, mut room) = (r.into_body().into_reader(), vec![], vec![0; 1 << 16]);
            loop {
                match body.read(&mut room).ok()? { 0 => return Some(got), n => got.extend_from_slice(&room[..n]) }
                if got.len() > 80_000_000 { return None }
                if all > 0 { part.store((got.len() as u64 * 10000 / all) as u32, Ordering::Relaxed) }
            }
        });
        on_main(move || if let Some(f) = FETCHES.with(|f| f.borrow_mut().remove(&id)) { f(data) });
    });
}
/// Asks Aphelion's own server, the way Everyday goes. The status and what it said, or None when nobody answered.
pub fn ask(method: &'static str, url: &str, key: Option<&str>, body: Option<String>, done: impl FnOnce(Option<(u16, Vec<u8>)>) + 'static) { send(method, url, key, "application/json", body.map(String::into_bytes), 100_000, done) }
/// The same with anything in it. `most`: a longer answer than that is no answer.
pub fn send(method: &'static str, url: &str, key: Option<&str>, kind: &str, body: Option<Vec<u8>>, most: u64, done: impl FnOnce(Option<(u16, Vec<u8>)>) + 'static) {
    let Ok(way) = ways::proxy(0) else { return done(None) };
    let mut r = ureq::http::Request::builder().method(method).uri(url);
    if let Some(k) = key { r = r.header("authorization", format!("Bearer {k}")) }
    if body.is_some() { r = r.header("content-type", kind) }
    let wait = if body.as_ref().is_some_and(|b| b.len() > 100_000) { 60 } else { 25 };
    let Ok(r) = r.body(body.unwrap_or_default()) else { return done(None) };
    beside(move || {
        let how = ureq::Agent::config_builder().http_status_as_error(false);
        let a: ureq::Agent = if way.is_some() { how.proxy(way) } else { how }.timeout_global(Some(Duration::from_secs(wait))).user_agent("Aphelion").build().into();
        let r = a.run(r).ok()?;
        let status = r.status().as_u16();
        Some((status, r.into_body().with_config().limit(most).read_to_vec().ok()?))
    }, done)
}

fn clipboard() -> Option<gdk::Clipboard> { gdk::Display::default().map(|d| d.clipboard()) }
thread_local!(static COPIED: Cell<i64> = const { Cell::new(1) });
/// Counts up whenever anyone copies something.
pub fn clip() -> i64 { COPIED.get() }
pub fn copy(t: &str) { if let Some(c) = clipboard() { c.set_text(t) } }
pub fn empty_clip() { if let Some(c) = clipboard() { let _ = c.set_content(None::<&gdk::ContentProvider>); } }
#[cfg(feature = "drive")]
pub fn clip_full() -> bool { clipboard().is_some_and(|c| !c.formats().mime_types().is_empty() || !c.formats().types().is_empty()) }

fn front_window() -> Option<gtk4::Window> { key_win().map(|w| w.shell.window.clone().upcast()) }
pub fn reveal(path: &str) { gtk4::FileLauncher::new(Some(&gio::File::for_path(path))).open_containing_folder(front_window().as_ref(), gio::Cancellable::NONE, |_| {}) }
pub fn open_file(path: &str) { gtk4::FileLauncher::new(Some(&gio::File::for_path(path))).launch(front_window().as_ref(), gio::Cancellable::NONE, |_| {}) }
/// The app that opens this kind of link. None when no app does, or only Aphelion itself.
pub fn opener(url: &str) -> Option<String> {
    let app = gio::AppInfo::default_for_uri_scheme(url.split_once(':')?.0)?;
    if app.id().is_some_and(|i| i == DESKTOP) { return None }
    Some(app.name().to_string())
}
pub fn open_app(url: &str) -> bool { gio::AppInfo::launch_default_for_uri(url, None::<&gio::AppLaunchContext>).is_ok() }
/// Where downloads go when you haven't chosen a folder.
pub fn downloads_dir() -> PathBuf { glib::user_special_dir(glib::UserDirectory::Downloads).unwrap_or_else(|| glib::home_dir().join("Downloads")) }

/// The window you used last.
pub fn key_win() -> Option<Rc<Win>> { front_win().or_else(|| { let last = LAST.get(); app::windows().into_iter().find(|w| w.shell.id == last) }).or_else(|| app::windows().last().cloned()) }
thread_local!(static LAST: Cell<u32> = const { Cell::new(0) });
fn touched(id: u32) { LAST.set(id) }
/// The window you see in front, while Aphelion is the app in use.
pub fn front_win() -> Option<Rc<Win>> { app::windows().into_iter().find(|w| w.shell.active()) }
/// As on Windows, a browser without windows is closed.
pub fn no_windows() { if let Some(a) = gtk_app() { a.quit() } }
pub fn quit() {
    app::leaving();
    with(|a| a.quitting.set(true));
    no_windows();
}
/// Only a Mac's trackpad can do that.
pub fn tap() {}

/// A private window's folder, or a profile that is gone. The engine may still hold on to it for a moment.
fn erase(dir: &Path, tries: u32) {
    for _ in 0..tries {
        if !dir.exists() || std::fs::remove_dir_all(dir).is_ok() { return }
        std::thread::sleep(Duration::from_millis(250));
    }
}

thread_local!(static ASKS: Cell<bool> = const { Cell::new(false) });
/// You are in another app now: private windows lock. Not for a menu, a question or a window for choosing a file: those are Aphelion's own.
fn maybe_left() {
    let own = gtk4::Window::list_toplevels().iter().any(|w| w.downcast_ref::<gtk4::Window>().is_some_and(|w| w.is_active()));
    if !own && !menu::busy() && !ASKS.get() { for w in app::windows() { w.lock() } }
}

// ── whether you are there ──

thread_local! {
    static SCREEN_LOCKED: Cell<bool> = const { Cell::new(false) };
    static USED: Cell<Option<Instant>> = const { Cell::new(None) };
    static ASLEEP: Cell<Option<(Instant, f64)>> = const { Cell::new(None) };
    static KEEPS_ON: Cell<u32> = const { Cell::new(0) };
}
/// A key or the mouse, in one of Aphelion's windows.
fn used() { USED.set(Some(Instant::now())) }
/// The screen is locked: then no window is in front.
pub fn away() -> bool { SCREEN_LOCKED.get() }
/// Seconds since anyone last touched the keyboard or mouse. The desktop knows best; where it doesn't say, only Aphelion's windows count.
pub fn idle() -> f64 {
    let own = USED.get().map_or(0.0, |t| t.elapsed().as_secs_f64());
    // It isn't asked again for a moment, as many ask at once.
    if let Some((at, was)) = ASLEEP.get().filter(|a| a.0.elapsed().as_secs_f64() < 2.0) { return (was + at.elapsed().as_secs_f64()).min(own) }
    let Some(bus) = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).ok() else { return own };
    for (name, path, face) in [("org.gnome.Mutter.IdleMonitor", "/org/gnome/Mutter/IdleMonitor/Core", "org.gnome.Mutter.IdleMonitor"), ("org.cinnamon.Muffin.IdleMonitor", "/org/cinnamon/Muffin/IdleMonitor/Core", "org.cinnamon.Muffin.IdleMonitor")] {
        let Ok(v) = bus.call_sync(Some(name), path, face, "GetIdletime", None, None, gio::DBusCallFlags::NO_AUTO_START, 120, gio::Cancellable::NONE) else { continue };
        if let Some((ms,)) = v.get::<(u64,)>() { let s = ms as f64 / 1000.0; ASLEEP.set(Some((Instant::now(), s))); return s.min(own.max(s)) }
    }
    own
}
/// Keeps the screen on, for the journey.
pub fn awake(on: bool) {
    let Some(a) = gtk_app() else { return };
    let old = KEEPS_ON.replace(0);
    if old != 0 { a.uninhibit(old) }
    if on { KEEPS_ON.set(a.inhibit(front_window().as_ref(), gtk4::ApplicationInhibitFlags::IDLE, Some("The journey is playing"))) }
}
/// The desktop says when the screen gets locked, each with a name of its own.
fn watch_screen() {
    gio::bus_get(gio::BusType::Session, gio::Cancellable::NONE, |bus| {
        let Ok(bus) = bus else { return };
        for face in ["org.gnome.ScreenSaver", "org.cinnamon.ScreenSaver", "org.freedesktop.ScreenSaver", "org.mate.ScreenSaver", "org.xfce.ScreenSaver"] {
            std::mem::forget(bus.subscribe_to_signal(None, Some(face), Some("ActiveChanged"), None, None, gio::DBusSignalFlags::NONE, |s| {
                let on = s.parameters.child_value(0).get::<bool>().unwrap_or(false);
                if SCREEN_LOCKED.replace(on) != on && on { app::away() }
            }));
        }
        // It lives as long as Aphelion does.
        std::mem::forget(bus);
    });
}

// ── default browser ──

/// The file that tells the system about Aphelion.
const DESKTOP: &str = "com.aphelionbrowser.Aphelion.desktop";
pub fn is_default() -> bool { gio::AppInfo::default_for_uri_scheme("https").and_then(|a| a.id()).is_some_and(|i| i == DESKTOP) }
pub fn make_default() {
    let me = gio::AppInfo::all().into_iter().find(|a| a.id().is_some_and(|i| i == DESKTOP));
    let Some(me) = me else { return if let Some(w) = key_win() { w.shell.tell("Couldn’t make Aphelion your browser", "Install Aphelion with its .deb file first. Then the system knows it.") } };
    let mut wrong = None;
    for kind in ["x-scheme-handler/http", "x-scheme-handler/https", "text/html", "application/xhtml+xml"] { if let Err(e) = me.set_as_default_for_type(kind) { wrong = Some(e) } }
    if let (Some(e), Some(w)) = (wrong, key_win()) { w.shell.tell("Couldn’t make Aphelion your browser", e.message()) }
}

// ── passwords ──

fn schema() -> libsecret::Schema {
    use libsecret::SchemaAttributeType::String as Text;
    libsecret::Schema::new("com.aphelionbrowser.Login", libsecret::SchemaFlags::NONE, HashMap::from([("app", Text), ("origin", Text), ("user", Text)]))
}
fn of<'a>(origin: &'a str, user: &'a str) -> HashMap<&'a str, &'a str> { HashMap::from([("app", APP_ID), ("origin", origin), ("user", user)]) }
// Test computers have no keyring. There it is only remembered as long as Aphelion runs.
#[cfg(feature = "drive")]
thread_local!(static PRETEND: RefCell<Option<HashMap<(String, String), String>>> = RefCell::new(std::env::var_os("APHELION_NO_KEYRING").map(|_| HashMap::new())));
pub fn secret(origin: &str, user: &str) -> Option<String> {
    #[cfg(feature = "drive")]
    if let Some(got) = PRETEND.with_borrow(|p| p.as_ref().map(|p| p.get(&(origin.into(), user.into())).cloned())) { return got }
    libsecret::password_lookup_sync(Some(&schema()), of(origin, user), gio::Cancellable::NONE).ok()?.map(|s| s.to_string())
}
/// The same for something nobody asked for. A keyring that is locked stays that way: no answer, and no question.
pub fn secret_quietly(origin: &str, user: &str) -> Option<String> {
    #[cfg(feature = "drive")]
    if PRETEND.with_borrow(Option::is_some) { return secret(origin, user) }
    use libsecret::prelude::ItemExt;
    let found = libsecret::password_search_sync(Some(&schema()), of(origin, user), libsecret::SearchFlags::NONE, gio::Cancellable::NONE).ok()?;
    let locked = |r: &libsecret::Retrievable| r.downcast_ref::<libsecret::Item>().is_some_and(|i| i.is_locked());
    if found.is_empty() || found.iter().any(locked) { return None }
    secret(origin, user)
}
/// The keyring didn't open, which says nothing about what is in it.
pub fn refused(origin: &str, user: &str) -> bool {
    #[cfg(feature = "drive")]
    if PRETEND.with_borrow(Option::is_some) { return false }
    libsecret::password_lookup_sync(Some(&schema()), of(origin, user), gio::Cancellable::NONE).is_err()
}
pub fn set_secret(origin: &str, user: &str, pass: &str) -> Result<(), String> {
    #[cfg(feature = "drive")]
    if PRETEND.with_borrow_mut(|p| p.as_mut().map(|p| p.insert((origin.into(), user.into()), pass.into())).is_some()) { return Ok(()) }
    let name = if user.is_empty() { format!("Aphelion: {origin}") } else { format!("Aphelion: {user} on {origin}") };
    libsecret::password_store_sync(Some(&schema()), of(origin, user), Some(libsecret::COLLECTION_DEFAULT), &name, pass, gio::Cancellable::NONE)
        .map_err(|e| if e.matches(gio::DBusError::ServiceUnknown) { "This system has no keyring to keep passwords in. Install the package gnome-keyring, then sign in to your computer again.".into() } else { e.message().to_string() })
}
pub fn drop_secret(origin: &str, user: &str) {
    #[cfg(feature = "drive")]
    if PRETEND.with_borrow_mut(|p| p.as_mut().map(|p| p.remove(&(origin.into(), user.into()))).is_some()) { return }
    let _ = libsecret::password_clear_sync(Some(&schema()), of(origin, user), gio::Cancellable::NONE);
}

pub const NO_VOICE: &str = "Install the package speech-dispatcher, then open Aphelion again.";
pub const NO_LOCK: &str = "Install Aphelion with its .deb file first. Your own password then unlocks the window again.";
/// Asks for your own password. It comes with the .deb file, because only the system may put it there.
const UNLOCK: &str = "com.aphelionbrowser.unlock";
pub fn can_unlock() -> bool { Path::new("/usr/share/polkit-1/actions").join(format!("{UNLOCK}.policy")).exists() && Path::new("/usr/bin/pkcheck").exists() }
pub fn locks() -> bool { can_unlock() }
pub fn look_at_locks() {}
fn ask_unlock(w: &Rc<Win>) {
    if ASKS.replace(true) { return }
    let w = Rc::downgrade(w);
    beside(|| std::process::Command::new("/usr/bin/pkcheck").args(["--action-id", UNLOCK, "--process", &std::process::id().to_string(), "--allow-user-interaction"]).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().is_ok_and(|s| s.success()), move |yes| {
        ASKS.set(false);
        if let Some(w) = w.upgrade().filter(|_| yes) { w.unlock() }
    });
}

// ── downloads ──

fn downloading() -> bool { with(|a| a.downloads.borrow().iter().any(|d| d.state == crate::ui::State::Running)) }
/// WebKitGTK can't go on with one later, so this ends it. Trying again starts it from the beginning.
pub fn stop_download(id: u32) {
    match with(|a| a.plat.downloads.borrow().get(&id).map(|d| d.0.clone())) { Some(d) => d.cancel(), None => app::download_ended(None, id, app::End::Stopped) }
}
fn stop_downloads(of: impl Fn(&View) -> bool) {
    let mine: Vec<u32> = with(|a| a.plat.downloads.borrow().iter().filter(|d| d.1.1.as_ref().is_some_and(&of)).map(|d| *d.0).collect());
    for id in mine { stop_download(id) }
}
/// Everything that is still coming in for a profile whose way changed.
fn stop_downloads_of(profile: u32) {
    let mine: Vec<u32> = with(|a| { let came = a.plat.came.borrow(); a.plat.downloads.borrow().keys().filter(|i| came.get(i).is_some_and(|c| c.0 == profile)).copied().collect() });
    for id in mine { stop_download(id) }
}
/// Remembers the way a new download goes.
fn came_by(id: u32, path: &str, url: &str, private: bool, way: (u32, bool)) {
    with(|a| {
        a.plat.came.borrow_mut().insert(id, way);
        if private { a.plat.last.borrow_mut().insert(url.into(), id); } else { let s = a.store.borrow(); s.download_came_by(path, way.0).ok(); if !way.1 { s.tally("file", "", 1) } }
    });
}
/// What came through Tor in a private window never goes on without it.
fn needs_tor(w: &Rc<Win>, id: Option<u32>) -> bool {
    let bad = w.private && !w.tor.get() && id.and_then(|i| with(|a| a.plat.came.borrow().get(&i).copied())).is_some_and(|c| c.1);
    if bad { w.shell.tell("This file came through Tor", "Turn on Tor in this window to download it again.") }
    bad
}
pub fn resume_download(_w: &Rc<Win>, _id: u32) -> bool { false }
/// Taken off the list, so it can't go on any more.
pub fn drop_download(id: u32) {
    if let Some((d, _)) = with(|a| a.plat.downloads.borrow_mut().remove(&id)) { d.cancel() }
    with(|a| { a.plat.came.borrow_mut().remove(&id); a.plat.last.borrow_mut().retain(|_, i| *i != id); });
}
/// A tab of its own in the profile it came through, which closes again as soon as the download begins.
pub fn download(w: &Rc<Win>, url: &str) {
    let last = with(|a| a.plat.last.borrow().get(url).copied());
    if needs_tor(w, last) { return }
    let profile = with(|a| a.store.borrow().download_way(url)).or_else(|| w.current().map(|t| t.profile.get()));
    w.new_tab_in(url, false, profile);
}

// ── notifications ──

/// Shows a website's notification.
pub fn notify(title: &str, body: &str, site: &str, tab: u32, id: &str) {
    let name = format!("{tab}:{id}");
    if cfg!(feature = "drive") { println!("notification: Ok(())") }
    let Some(a) = gtk_app() else { return };
    let n = gio::Notification::new(title);
    n.set_body(Some(&if body.is_empty() { site.to_string() } else { format!("{body}\n{site}") }));
    n.set_default_action_and_target_value("app.clicked", Some(&name.to_variant()));
    a.send_notification(Some(&name), &n);
}
/// A notification was clicked: go to the tab it came from and tell the page.
fn clicked(name: &str) {
    let Some((tab, id)) = name.split_once(':').and_then(|(t, i)| Some((t.parse::<u32>().ok()?, i))) else { return };
    for w in app::windows() {
        if let Some(t) = w.tab(tab) {
            w.select(tab);
            w.shell.front();
            if let Some(v) = t.view.borrow().clone() { v.touch(&format!("__aphelion.click({})", serde_json::Value::from(id)), |_| {}) }
            return;
        }
    }
}

// ── shortcuts ──

/// Nothing here has to know: keys are looked up when they are pressed, and menus are made anew every time.
pub fn keys_changed() {}
/// Here a shortcut belongs to a key, not to a sign.
pub fn signs_here() -> HashMap<String, String> { Default::default() }

/// A key, and what is held with it.
#[derive(Clone, Copy, PartialEq)]
struct Pressed { key: gdk::Key, ctrl: bool, shift: bool, alt: bool }
impl Pressed {
    /// The key as it is without Shift, so it is the same one on every keyboard. A keyboard with other letters, like a Russian one, has the
    /// Latin ones as well when it can write both.
    fn new(key: gdk::Key, code: u32, m: gdk::ModifierType) -> Pressed {
        let (ctrl, shift, alt) = (m.contains(gdk::ModifierType::CONTROL_MASK), m.contains(gdk::ModifierType::SHIFT_MASK), m.contains(gdk::ModifierType::ALT_MASK));
        let bare = gdk::Display::default().and_then(|d| d.map_keycode(code)).unwrap_or_default();
        let plain = |k: &gdk::Key| k.to_unicode().is_some_and(|c| !c.is_control());
        let own = if plain(&key) { bare.iter().filter(|(k, _)| k.level() == 0).map(|x| x.1).find(|k| bare.iter().any(|(m, v)| *v == key && m.group() == bare.iter().find(|(m, x)| m.level() == 0 && x == k).map_or(0, |(m, _)| m.group()))) } else { None }.unwrap_or(key);
        let latin = |k: &gdk::Key| k.to_unicode().is_some_and(|c| c.is_ascii());
        let key = if ctrl && plain(&own) && !latin(&own) { bare.iter().filter(|(k, v)| k.level() == 0 && latin(v)).map(|x| x.1).next().unwrap_or(own) } else { own };
        Pressed { key: key.to_lower(), ctrl, shift: shift || key == gdk::Key::ISO_Left_Tab, alt }
    }
    fn plain(&self) -> bool { !self.ctrl && !self.shift && !self.alt }
}
/// The keys that are down, for keys.rs.
fn typed(p: &Pressed) -> Option<Keys> {
    use gdk::Key as K;
    let how = [(p.ctrl, keys::MAIN), (p.shift, keys::SHIFT), (p.alt, keys::ALT)].iter().filter(|m| m.0).fold(0, |a, m| a | m.1);
    Some(Keys::new(how, match p.key {
        K::Tab | K::ISO_Left_Tab | K::KP_Tab => "tab", K::BackSpace => "back", K::Delete | K::KP_Delete => "del", K::Left | K::KP_Left => "left", K::Right | K::KP_Right => "right", K::Up | K::KP_Up => "up", K::Down | K::KP_Down => "down",
        K::Home | K::KP_Home => "home", K::End | K::KP_End => "end", K::Page_Up | K::KP_Page_Up => "pageup", K::Page_Down | K::KP_Page_Down => "pagedown", K::space => "space", K::Return | K::KP_Enter => "enter",
        K::KP_Add => "+", K::KP_Subtract => "-",
        K::Escape => return None,
        k => {
            if let Some(n) = function(k) { return Some(Keys::new(how, &format!("f{n}"))) }
            return k.to_unicode().filter(|c| !c.is_control()).map(|c| Keys::new(how, &c.to_lowercase().to_string()));
        }
    }))
}
fn function(k: gdk::Key) -> Option<u32> { k.name().and_then(|n| n.strip_prefix('F').and_then(|n| n.parse::<u32>().ok())).filter(|n| (1..=12).contains(n)) }
fn command_for(w: &Rc<Win>, p: &Pressed) -> Option<i32> {
    let is = typed(p);
    // The ones you chose go first. A command with other keys doesn't answer to its usual ones any more.
    if let Some(tag) = is.as_ref().and_then(keys::yours) { return Some(tag) }
    first_for(w, p).filter(|t| app::offers(*t) && !(keys::changed(*t) && is == keys::usual(*t)))
}
/// What a key does as long as nobody changed anything. Several have a second one, like F5.
fn first_for(w: &Rc<Win>, p: &Pressed) -> Option<i32> {
    use gdk::Key as K;
    let (ctrl, shift, alt) = (p.ctrl, p.shift, p.alt);
    Some(match p.key {
        K::F12 => 70,
        K::F5 | K::Reload | K::Refresh => 10,
        K::F6 => 4,
        K::F9 => 24,
        K::F3 => if w.shell.finding().is_empty() { 11 } else if shift { 13 } else { 12 },
        K::Back => 20,
        K::Forward => 21,
        K::Left | K::KP_Left if alt && !ctrl => 20,
        K::Right | K::KP_Right if alt && !ctrl => 21,
        K::d if alt && !ctrl => 4,
        K::F4 if alt => 6,
        _ if !ctrl || alt => return None,
        K::F4 => 5,
        K::Tab | K::ISO_Left_Tab => if shift { 41 } else { 40 },
        K::Page_Down | K::KP_Page_Down => 40,
        K::Page_Up | K::KP_Page_Up => 41,
        K::Delete | K::KP_Delete if shift => 80,
        K::h if !shift => 22,
        // Loads the page again everywhere else. Reader has F9.
        K::r if shift => 10,
        K::period if shift => 91,
        K::comma => if shift { 92 } else { 60 },
        K::plus | K::equal | K::KP_Add => 14,
        K::minus | K::KP_Subtract => 15,
        K::KP_0 | K::KP_Insert => 16,
        k => { let c = k.to_unicode().filter(|c| c.is_ascii_alphanumeric())?.to_string(); MENUS.iter().flat_map(|m| m.1).find(|i| i.1 != "y" && i.1 == c && (i.2 > 0) == shift)?.3 }
    })
}
thread_local! {
    /// The key that is down, and whether Ctrl was as well.
    static KEY: Cell<Option<(u32, bool)>> = const { Cell::new(None) };
}
/// The key that was pressed last is still down.
pub fn key_held() -> bool { KEY.get().is_some() }
/// It was let go, or the window isn't in front any more and nobody would hear about it.
fn let_go(code: Option<u32>) { if code.is_none_or(|c| KEY.get().is_some_and(|k| k.0 == c)) { KEY.set(None) } }
/// A key was pressed in a window or in a page. True when it was Aphelion's.
fn pressed(w: &Rc<Win>, key: gdk::Key, code: u32, m: gdk::ModifierType) -> bool {
    use gdk::Key as K;
    used();
    let p = Pressed::new(key, code, m);
    let again = KEY.get().is_some_and(|k| k.0 == code);
    let only_held = matches!(key, K::Shift_L | K::Shift_R | K::Control_L | K::Control_R | K::Alt_L | K::Alt_R | K::Super_L | K::Super_R | K::ISO_Level3_Shift | K::Caps_Lock);
    if only_held { return false }
    KEY.set(Some((code, p.ctrl)));
    // Settings waits for new keys. Esc is for the page: you would rather not.
    if keys::listening() && p.key != K::Escape && let Some(is) = typed(&p) && keys::hear(w, Some(is), again) { return true }
    // Esc three times within a second, in a private window only.
    if w.private {
        if p.key == K::Escape {
            if again { return false }
            let (n, t) = w.shell.escapes.get();
            let n = if t.is_some_and(|t: Instant| t.elapsed().as_millis() < 600) { n + 1 } else { 1 };
            w.shell.escapes.set((n, Some(Instant::now())));
            if n >= 3 { later(0.0, app::erase_private); return true }
        } else { w.shell.escapes.set((0, None)) }
    }
    // A page you only look at.
    if w.peeks() {
        let w = w.clone();
        if p.key == K::Escape && p.plain() { later(0.0, move || w.end_peek()); return true }
        if p.key == K::o && p.ctrl && !p.alt && !p.shift { later(0.0, move || w.keep_peek()); return true }
    }
    // Tab, the arrows, Return, Space, Esc and F6 work in an open panel, unless you are typing in the bar.
    let to = match p.key {
        K::Tab | K::ISO_Left_Tab => Some(if p.shift { Key::Back } else { Key::Next }), K::Down | K::KP_Down => Some(Key::Down), K::Up | K::KP_Up => Some(Key::Up),
        K::Return | K::KP_Enter | K::space => Some(Key::Go), K::Escape => Some(Key::Leave), K::F6 => Some(Key::Into), _ => None,
    };
    if let (Some(to), false) = (to, p.ctrl || p.alt) { if !w.locked.get() && !w.shell.writing() && w.key(to) { return true } }
    if p.key == K::F11 {
        let w = w.clone();
        if !again { later(0.0, move || if !w.locked.get() { w.shell.fullscreen(!w.shell.is_full()) }) }
        return true;
    }
    let Some(tag) = command_for(w, &p) else { return false };
    let w = w.clone();
    // Holding a key repeats zooming and stepping, never closing or opening.
    if !again || matches!(tag, 12..=15 | 40 | 41) { later(0.0, move || app::command(tag, Some(w))) }
    true
}

// ── start and end ──

fn outside(u: &str) -> bool { ["http://", "https://", "file:"].iter().any(|p| u.get(..p.len()).is_some_and(|s| s.eq_ignore_ascii_case(p))) }
/// What Aphelion was started with: an address, or a page that lies on this computer. `at` is the folder it was started in.
fn given(a: &str, at: Option<&Path>) -> Option<String> {
    if outside(a) || a == PRIVATE || crate::me::from_link(a).is_some() { return Some(a.into()) }
    let p = at.map_or_else(|| PathBuf::from(a), |d| d.join(a));
    let p = std::fs::canonicalize(p).ok().filter(|p| p.is_file() && p.extension().is_some_and(|e| PAGES.iter().any(|x| e.eq_ignore_ascii_case(x))))?;
    url::Url::from_file_path(p).ok().map(String::from)
}
const PAGES: [&str; 5] = ["htm", "html", "xhtml", "svg", "pdf"];
/// From the menu of Aphelion's icon.
const PRIVATE: &str = "--private-window";
fn open(url: Option<String>) {
    match url {
        Some(u) if u == PRIVATE => app::private(crate::win::HOME),
        Some(u) if crate::me::from_link(&u).is_some() => crate::me::invited(&crate::me::from_link(&u).unwrap_or_default()),
        Some(u) => { let w = app::normal(); w.new_tab(&u, true); w.shell.front() }
        None => app::fresh(),
    }
}

/// Test builds print how long starting takes.
#[cfg(feature = "drive")]
static BEGAN: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
fn mark(_what: &str) {
    #[cfg(feature = "drive")]
    if let Some(t) = BEGAN.get() { println!("{_what} after {} ms", t.elapsed().as_millis()) }
}

fn start() {
    let _ = std::fs::create_dir_all(crate::store::data_dir());
    app::begin();
    rules::load_rules();
    let private = crate::store::data_dir().join("private");
    if private.exists() { std::thread::spawn(move || erase(&private, 40)); }
    if let Some(c) = clipboard() { c.connect_changed(|_| COPIED.set(COPIED.get() + 1)); }
    used();
    app::started();
    ways::finish_drops();
    mark("window");
    watch_screen();
    #[cfg(feature = "drive")]
    crate::drive::start();
}

pub fn main() {
    // An AI agent started it, and talks through a pipe instead of a window.
    if std::env::args().nth(1).as_deref() == Some("--mcp") { return agents::main() }
    #[cfg(feature = "drive")]
    let _ = BEGAN.set(Instant::now());
    draw::own_font();
    glib::set_prgname(Some(APP_ID));
    glib::set_application_name("Aphelion");
    // Tests bring their own data folder and run beside the real one.
    let alone = std::env::var_os("APHELION_DATA").is_some();
    let how = gio::ApplicationFlags::HANDLES_COMMAND_LINE | if alone { gio::ApplicationFlags::NON_UNIQUE } else { gio::ApplicationFlags::empty() };
    let a = gtk4::Application::new(Some(APP_ID), how);
    GTK.set(Some(a.clone()));
    let click = gio::ActionEntry::builder("clicked").parameter_type(Some(glib::VariantTy::STRING)).activate(|_: &gtk4::Application, _, v| if let Some(n) = v.and_then(|v| v.get::<String>()) { clicked(&n) }).build();
    a.add_action_entries([click]);
    a.connect_startup(|a| {
        // It ends when the last window has closed and everything is put away, not before.
        std::mem::forget(a.hold());
        if let Some(s) = gtk4::Settings::default() { s.set_gtk_application_prefer_dark_theme(true) }
        shell::looks();
    });
    // Also when Aphelion is started again while it runs, perhaps by a link in another program.
    let runs = Cell::new(false);
    a.connect_command_line(move |_, l| {
        let all: Vec<String> = l.arguments().iter().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
        let at = l.cwd();
        let urls: Vec<String> = all.iter().filter_map(|a| given(a, at.as_deref())).collect();
        let first = !runs.replace(true);
        if first { start() }
        if first && urls.is_empty() { return glib::ExitCode::SUCCESS }
        later(0.0, move || if urls.is_empty() { open(None) } else { for u in urls { open(Some(u)) } });
        glib::ExitCode::SUCCESS
    });
    a.run();
    // A second one only handed its link over.
    if !app::there() { return }
    end();
}
fn end() {
    crate::crash::ended();
    web::save_count();
    let all: Vec<u32> = with(|a| a.plat.downloads.borrow().keys().copied().collect());
    for id in all { drop_download(id) }
    // Pages first, so the engine writes down its cookies and lets go of the private folders.
    for w in app::windows() { w.close_all() }
    let c = glib::MainContext::default();
    let until = Instant::now() + Duration::from_millis(400);
    while Instant::now() < until { if !c.iteration(false) { std::thread::sleep(Duration::from_millis(5)) } }
    ways::close();
    erase(&crate::store::data_dir().join("private"), 4);
    crate::update::leaving();
    // Everything is saved. Taking it apart piece by piece would run the engine's code after it is gone.
    // SAFETY: nothing runs after this.
    unsafe { libc::_exit(0) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_pages_open_from_a_folder() {
        let d = std::env::temp_dir().join("aphelion-given");
        std::fs::create_dir_all(&d).unwrap();
        for f in ["a page.html", "a.txt"] { std::fs::write(d.join(f), "x").unwrap() }
        assert!(given("a page.html", Some(&d)).is_some_and(|u| u.starts_with("file:///") && u.ends_with("a%20page.html")));
        assert_eq!(given("a.txt", Some(&d)), None);
        assert_eq!(given("https://a.test/", None).as_deref(), Some("https://a.test/"));
        assert_eq!(given("javascript:alert(1)", None), None);
        std::fs::remove_dir_all(d).unwrap();
    }
}
