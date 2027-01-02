//! The Windows version: the app itself, its shortcuts, blocker, notifications, saved logins and small helpers.
pub mod agents;
pub mod draw;
pub mod ext;
#[cfg(feature = "drive")]
pub mod hands;
pub mod hear;
mod menu;
mod shell;
pub mod shop;
pub mod update;
mod ways;
pub mod voice;
pub mod web;

pub use draw::{Icon, small_picture};
pub use shell::{Shell, Small};
pub use ways::{changed as route_changed, drop_profile, wipe};
pub use web::{Saved, View};

/// Whether this system has profiles, other connections, clean links, the signal, the guard for your own network,
/// the site report and "Fix this page".
pub const PROFILES: bool = true;

use crate::app::{self, MENUS, with};
use crate::keys::{self, Keys};
use crate::win::{Key, Win};
use crate::{block, pages};
use adblock::Engine;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::time::{Duration, Instant};
use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2DownloadOperation;
use windows::Data::Xml::Dom::XmlDocument;
use windows::Foundation::TypedEventHandler;
use windows::Security::Credentials::UI::{UserConsentVerificationResult, UserConsentVerifier, UserConsentVerifierAvailability};
use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};
use windows::Win32::Foundation::*;
use windows::Win32::Security::Credentials::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Ole::*;
use windows::Win32::System::Power::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::RemoteDesktop::*;
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::System::Threading::*;
use windows::Win32::System::WinRT::IUserConsentVerifierInterop;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCSTR, PWSTR, w};

/// How a page script reaches Aphelion: channel, action, value.
pub const POST_JS: &str = "((c,a,v)=>window.chrome?.webview?.postMessage({c,a,v:String(v)}))";
/// Websites' notifications go through Aphelion, so they look and behave the same as on the Mac.
pub const NOTIFY_SHIM: bool = true;
pub const VAULT: &str = "Windows' Credential Manager";
/// What an AI agent has to start, with `--mcp`. Inside a package that is only possible by the short name Windows gave it.
pub fn agents() -> Option<String> { (if shop::here() { shop::door() } else { std::env::current_exe().ok() }).map(|p| p.display().to_string()) }
pub const SHOW_FILE: &str = "Show in folder";
const APP_ID: &str = if cfg!(feature = "drive") { "Aphelion.Test" } else { "Aphelion.Browser" };

#[derive(Default)]
pub struct State {
    engine: RefCell<Option<Engine>>,
    /// Blocked since the counter was last saved.
    blocked: Cell<i64>,
    /// The part of them that didn't come from a page that goes through Tor.
    open: Cell<i64>,
    /// Running ones and ones that can go on. Each keeps its page, because the engine may stop with it.
    downloads: RefCell<HashMap<u32, (ICoreWebView2DownloadOperation, View)>>,
    /// Recent notifications. Clicking one only works while it is kept.
    toasts: RefCell<Vec<ToastNotification>>,
    /// The profile each download came through, and whether that was Tor.
    came: RefCell<HashMap<u32, (u32, bool)>>,
    /// The newest download of an address in a private window. Nothing of those is written down.
    last: RefCell<HashMap<String, u32>>,
}

fn hstr(s: &str) -> HSTRING { HSTRING::from(s) }

// ── doing things later ──

const DO: u32 = WM_APP + 1;
const DO_FROM_THREAD: u32 = WM_APP + 2;
static HUB: AtomicIsize = AtomicIsize::new(0);
static FROM_THREADS: Mutex<Vec<Box<dyn FnOnce() + Send>>> = Mutex::new(vec![]);
type Job = Box<dyn FnOnce()>;
thread_local!(static JOBS: RefCell<HashMap<usize, Job>> = RefCell::default());
fn hub() -> HWND { HWND(HUB.load(Ordering::Relaxed) as _) }

/// The day a week begins with on this computer. 0 is Sunday.
/// How far this computer's clock is from the one in Greenwich: +01:00.
pub fn zone() -> String {
    use windows::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};
    let mut z = TIME_ZONE_INFORMATION::default();
    // 2: it is summer time.
    let summer = unsafe { GetTimeZoneInformation(&mut z) } == 2;
    let n = -(z.Bias + if summer { z.DaylightBias } else { z.StandardBias });
    format!("{}{:02}:{:02}", if n < 0 { '-' } else { '+' }, n.abs() / 60, n.abs() % 60)
}
/// Libraries come from Windows itself and from nowhere else. Aphelion is often started right from the downloads, and whatever a site
/// managed to put beside it there would otherwise be let in under the name of a part of Windows. The ones named in the program
/// itself are looked for the same way: build.rs says so.
fn own_libraries_only() {
    use windows::Win32::System::LibraryLoader::{LOAD_LIBRARY_SEARCH_SYSTEM32, LOAD_LIBRARY_SEARCH_USER_DIRS, SetDefaultDllDirectories};
    use windows::Win32::System::SystemServices::PROCESS_MITIGATION_IMAGE_LOAD_POLICY;
    use windows::Win32::System::Threading::{ProcessImageLoadPolicy, SetProcessMitigationPolicy};
    let mut p = PROCESS_MITIGATION_IMAGE_LOAD_POLICY::default();
    // None from another computer, none that a sandboxed program wrote, and the ones of Windows first.
    p.Anonymous.Flags = 1 | 2 | 4;
    // SAFETY: both only make this process stricter, and get what they ask for.
    unsafe {
        let _ = SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32 | LOAD_LIBRARY_SEARCH_USER_DIRS);
        let _ = SetProcessMitigationPolicy(ProcessImageLoadPolicy, (&raw const p).cast(), size_of_val(&p));
    }
}
pub fn week_starts() -> u32 {
    use windows::Win32::Globalization::{GetLocaleInfoEx, LOCALE_IFIRSTDAYOFWEEK};
    let mut b = [0u16; 4];
    // Windows counts from Monday.
    if unsafe { GetLocaleInfoEx(windows::core::PCWSTR::null(), LOCALE_IFIRSTDAYOFWEEK, Some(&mut b)) } == 0 { return 1 }
    char::from_u32(b[0] as u32).and_then(|c| c.to_digit(10)).map_or(1, |d| (d + 1) % 7)
}
/// Also runs while a menu is open or the window is being moved.
/// Whether this computer has a touchpad that tells Windows about every finger. Test builds always have one.
pub fn touchpad() -> bool {
    use windows::Win32::UI::Input::*;
    static HAS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *HAS.get_or_init(|| cfg!(feature = "drive") || unsafe {
        let (mut n, one) = (0, size_of::<RAWINPUTDEVICELIST>() as u32);
        GetRawInputDeviceList(None, &mut n, one);
        let mut all = vec![RAWINPUTDEVICELIST::default(); n as usize];
        let got = GetRawInputDeviceList(Some(all.as_mut_ptr()), &mut n, one);
        all.truncate(if got == u32::MAX { 0 } else { got as usize });
        all.iter().any(|d| {
            let mut i = RID_DEVICE_INFO { cbSize: size_of::<RID_DEVICE_INFO>() as u32, ..Default::default() };
            let mut len = i.cbSize;
            let ok = GetRawInputDeviceInfoW(Some(d.hDevice), RIDI_DEVICEINFO, Some((&mut i as *mut RID_DEVICE_INFO).cast()), &mut len);
            // Digitizer, touchpad.
            ok != u32::MAX && i.dwType == RIM_TYPEHID && (i.Anonymous.hid.usUsagePage, i.Anonymous.hid.usUsage) == (0x0d, 0x05)
        })
    })
}
pub fn later(secs: f64, f: impl FnOnce() + 'static) {
    let id = app::next_id() as usize;
    JOBS.with(|j| j.borrow_mut().insert(id, Box::new(f)));
    unsafe { if secs <= 0.0 { let _ = PostMessageW(Some(hub()), DO, WPARAM(id), LPARAM(0)); } else { SetTimer(Some(hub()), id, (secs * 1000.0) as u32, None); } }
}
// The next picture of the screen. A timer runs beside it, and then some pictures show twice and others never.
const FRAME: u32 = WM_APP + 3;
thread_local! {
    static NEXT: RefCell<Vec<Job>> = RefCell::default();
    static ASKED: Cell<bool> = const { Cell::new(false) };
}
/// How long one picture takes to make, in millionths of a second.
static WORK: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(3000);
/// Runs in time with the screen: up to 165 times a second where the screen is that fast and this computer draws fast enough for it.
/// Otherwise about 60 times. While nobody asks, nothing runs.
pub fn frame(_secs: f64, f: impl FnOnce() + 'static) {
    NEXT.with(|n| n.borrow_mut().push(Box::new(f)));
    if !ASKED.replace(true) { clock().send(()).ok(); }
}
fn clock() -> &'static std::sync::mpsc::Sender<()> {
    static C: std::sync::OnceLock<std::sync::mpsc::Sender<()>> = std::sync::OnceLock::new();
    C.get_or_init(|| {
        let (to, from) = std::sync::mpsc::channel::<()>();
        std::thread::spawn(move || {
            let mut last = std::time::Instant::now();
            for _ in from {
                loop {
                    let at = std::time::Instant::now();
                    // Waits until the screen has shown the last picture. Without a screen, as over remote desktop, it returns at once.
                    let waited = unsafe { windows::Win32::Graphics::Dwm::DwmFlush() }.is_ok() && at.elapsed().as_micros() > 900;
                    if last.elapsed().as_micros() >= if WORK.load(Ordering::Relaxed) < 2600 { 5500 } else { 12_000 } { break }
                    if !waited { std::thread::sleep(std::time::Duration::from_millis(16).saturating_sub(last.elapsed())); break }
                }
                last = std::time::Instant::now();
                unsafe { let _ = PostMessageW(Some(hub()), FRAME, WPARAM(0), LPARAM(0)); }
            }
        });
        to
    })
}
/// The computer has little memory left.
pub fn cramped() -> bool {
    let mut m = windows::Win32::System::SystemInformation::MEMORYSTATUSEX { dwLength: size_of::<windows::Win32::System::SystemInformation::MEMORYSTATUSEX>() as u32, ..Default::default() };
    unsafe { windows::Win32::System::SystemInformation::GlobalMemoryStatusEx(&mut m) }.is_ok() && (m.dwMemoryLoad >= 88 || m.ullAvailPhys < 700 << 20)
}
pub fn on_main(f: impl FnOnce() + Send + 'static) {
    FROM_THREADS.lock().unwrap().push(Box::new(f));
    unsafe { let _ = PostMessageW(Some(hub()), DO_FROM_THREAD, WPARAM(0), LPARAM(0)); }
}
const SCREEN: windows::core::GUID = windows::Win32::System::SystemServices::GUID_CONSOLE_DISPLAY_STATE;
unsafe extern "system" fn hub_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let run = |id: usize| if let Some(f) = JOBS.with(|j| j.borrow_mut().remove(&id)) { f() };
    match m {
        DO => run(wp.0),
        FRAME => {
            ASKED.set(false);
            let at = std::time::Instant::now();
            for f in NEXT.with(|n| n.take()) { f() }
            // One slow picture says nothing, and a few in a row do.
            let (was, took) = (WORK.load(Ordering::Relaxed), at.elapsed().as_micros().min(50_000) as u32);
            WORK.store((was * 7 + took) / 8, Ordering::Relaxed);
        }
        WM_TIMER => { unsafe { let _ = KillTimer(Some(h), wp.0); } run(wp.0) }
        DO_FROM_THREAD => { let all = std::mem::take(&mut *FROM_THREADS.lock().unwrap()); for f in all { f() } }
        // Someone locked the computer.
        WM_WTSSESSION_CHANGE if wp.0 as u32 == WTS_SESSION_LOCK => app::away(),
        // The screen went dark. Windows also tells the state it is in when you start listening.
        WM_POWERBROADCAST if wp.0 as u32 == PBT_POWERSETTINGCHANGE && lp.0 != 0 => {
            let s = unsafe { &*(lp.0 as *const windows::Win32::System::Power::POWERBROADCAST_SETTING) };
            if s.PowerSetting == SCREEN && s.DataLength >= 1 && s.Data[0] == 0 { later(0.0, app::away) }
            return LRESULT(1);
        }
        // Aphelion was started again while it runs, perhaps by a link in another program.
        WM_COPYDATA => {
            let d = unsafe { &*(lp.0 as *const COPYDATASTRUCT) };
            let url = if d.cbData == 0 || d.cbData > 60_000 || d.lpData.is_null() { String::new() } else { String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(d.lpData as *const u8, d.cbData as usize) }).into_owned() };
            later(0.0, move || open(Some(url).filter(|u| outside(u) || u == PRIVATE || crate::me::from_link(u).is_some())));
            return LRESULT(1);
        }
        _ => return unsafe { DefWindowProcW(h, m, wp, lp) },
    }
    LRESULT(0)
}
fn outside(u: &str) -> bool { ["http://", "https://", "file:"].iter().any(|p| u.get(..p.len()).is_some_and(|s| s.eq_ignore_ascii_case(p))) }
/// What Aphelion was started with: an address, or a page that lies on this computer.
fn given(a: String) -> Option<String> {
    if outside(&a) || a == PRIVATE || crate::me::from_link(&a).is_some() { return Some(a) }
    let p = std::fs::canonicalize(&a).ok().filter(|p| p.is_file() && p.extension().is_some_and(|e| PAGES.iter().any(|x| e.eq_ignore_ascii_case(x))))?;
    // Without the \\?\ that Windows puts in front of a whole path.
    let p = p.to_string_lossy().trim_start_matches(r"\\?\").to_string();
    url::Url::from_file_path(p).ok().map(String::from)
}
/// Also in microsoft-store/package/AppxManifest.xml, where Windows learns which files Aphelion opens.
const PAGES: [&str; 5] = ["htm", "html", "xhtml", "svg", "pdf"];
/// From the menu of Aphelion's button in the taskbar.
const PRIVATE: &str = "--private-window";
fn open(url: Option<String>) {
    match url { Some(u) if u == PRIVATE => app::private(crate::win::HOME), Some(u) if crate::me::from_link(&u).is_some() => crate::me::invited(&crate::me::from_link(&u).unwrap_or_default()), Some(u) => { let w = app::normal(); w.new_tab(&u, true); w.shell.front() } None => app::fresh() }
}

/// What a right click on Aphelion in the taskbar offers.
fn taskbar_menu() -> windows::core::Result<()> {
    use windows::Win32::Storage::EnhancedStorage::PKEY_Title;
    use windows::Win32::UI::Shell::Common::{IObjectArray, IObjectCollection};
    use windows::core::Interface;
    unsafe {
        let list: ICustomDestinationList = CoCreateInstance(&DestinationList, None, CLSCTX_INPROC_SERVER)?;
        if !shop::here() { list.SetAppID(&hstr(APP_ID))?; }
        let _: IObjectArray = list.BeginList(&mut 0)?;
        let all: IObjectCollection = CoCreateInstance(&EnumerableObjectCollection, None, CLSCTX_INPROC_SERVER)?;
        let me = std::env::current_exe().map(|e| hstr(&e.display().to_string())).unwrap_or_default();
        // The program inside a package can't be started by its own path, only by the short name Windows gave it.
        let start = if shop::here() { shop::door().map(|p| hstr(&p.display().to_string())).unwrap_or(me.clone()) } else { me.clone() };
        for (name, with) in [("New window", "--new-window"), ("New private window", PRIVATE)] {
            let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            l.SetPath(&start)?;
            l.SetArguments(&hstr(with))?;
            l.SetIconLocation(&me, 0)?;
            let title: PropertiesSystem::IPropertyStore = l.cast()?;
            title.SetValue(&PKEY_Title, &StructuredStorage::PROPVARIANT::from(name))?;
            title.Commit()?;
            all.AddObject(&l)?;
        }
        list.AddUserTasks(&all.cast::<IObjectArray>()?)?;
        list.CommitList()
    }
}

// ── small helpers ──

type Fetched = Box<dyn FnOnce(Option<Vec<u8>>)>;
thread_local!(static FETCHES: RefCell<HashMap<u32, Fetched>> = RefCell::default());
/// Downloads a small file without cookies, the way Everyday goes. None unless it worked.
pub fn fetch(url: &str, done: impl FnOnce(Option<Vec<u8>>) + 'static) { fetch_in(0, url, done) }
/// The way that profile goes.
pub fn fetch_in(profile: u32, url: &str, done: impl FnOnce(Option<Vec<u8>>) + 'static) { fetch_how(profile, url, None, done) }
/// Tells how much is here, 0 to 1, while it comes in.
pub fn fetch_seen(url: &str, seen: impl Fn(f64) + 'static, done: impl FnOnce(Option<Vec<u8>>) + 'static) { fetch_how(0, url, Some(Box::new(seen)), done) }
fn fetch_how(profile: u32, url: &str, seen: Option<Box<dyn Fn(f64)>>, done: impl FnOnce(Option<Vec<u8>>) + 'static) {
    // The name goes through the door as well, so nobody else is asked for it.
    let way = match ways::env(profile).port() { None => None, Some(p) => match ureq::Proxy::new(&format!("socks5h://127.0.0.1:{p}")) { Ok(p) => Some(p), Err(_) => return done(None) } };
    let (id, url) = (app::next_id(), url.to_string());
    FETCHES.with(|f| f.borrow_mut().insert(id, Box::new(done)));
    let part = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
    if let Some(f) = seen { watch(id, part.clone(), f) }
    fn watch(id: u32, part: std::sync::Arc<std::sync::atomic::AtomicU32>, f: Box<dyn Fn(f64)>) {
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
    let way = match ways::env(0).port() { None => None, Some(p) => match ureq::Proxy::new(&format!("socks5h://127.0.0.1:{p}")) { Ok(p) => Some(p), Err(_) => return done(None) } };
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
/// What this computer is called.
pub fn called() -> String { std::env::var("COMPUTERNAME").unwrap_or_default() }
/// How Everyday reaches the internet, for a connection of Aphelion's own.
pub fn road() -> crate::sync::wire::Road { ways::env(0).port().map_or(crate::sync::wire::Road::Straight, |port| crate::sync::wire::Road::Door { port, who: None }) }
/// Windows 11, as everyone with it has.
pub fn system() -> String {
    let (mut b, mut n) = ([0u16; 32], 64);
    let read = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, w!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion"), w!("CurrentBuildNumber"), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr().cast()), Some(&mut n)) }.ok();
    let build = read.ok().and_then(|()| String::from_utf16_lossy(&b[..(n as usize / 2).min(32)]).trim_end_matches('\0').parse::<u32>().ok());
    match build { Some(b) if b >= 22000 => "Windows 11", Some(_) => "Windows 10", None => "Windows" }.into()
}
thread_local! { static ENGINE_VERSION: RefCell<String> = RefCell::default(); }
/// The engine that runs now. A newer one that Windows has put in already only counts after a restart.
pub fn engine_version() -> String { ENGINE_VERSION.with_borrow(|v| if v.is_empty() { String::new() } else { format!("WebView2 {v}") }) }
pub fn engine_is(v: String) { ENGINE_VERSION.set(v) }
/// The number Windows gave this computer when it was installed.
pub fn computer() -> Option<String> {
    let (mut b, mut n) = ([0u16; 64], 128);
    unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, w!(r"SOFTWARE\Microsoft\Cryptography"), w!("MachineGuid"), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr().cast()), Some(&mut n)) }.ok().ok()?;
    Some(String::from_utf16_lossy(&b[..(n as usize / 2).min(64)]).trim_end_matches('\0').to_string()).filter(|s| !s.is_empty())
}
/// How strong the Wi-Fi is, 0 to 1. The network's name isn't asked for. None on a cable.
pub fn wifi() -> Option<(f64, Option<u8>)> {
    let p = windows::Networking::Connectivity::NetworkInformation::GetInternetConnectionProfile().ok()?;
    if !p.IsWlanConnectionProfile().ok()? { return None }
    Some((p.GetSignalBars().ok()?.Value().ok()? as f64 / 5.0, None))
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
pub fn quit() {
    app::leaving();
    with(|a| a.quitting.set(true));
    no_windows();
}
/// The key for "in a new tab" is down, for a click or for a line of a menu.
pub fn with_command() -> bool { unsafe { GetKeyState(VK_CONTROL.0 as i32) < 0 } }
pub fn copy(t: &str) {
    let t: Vec<u16> = t.encode_utf16().chain([0]).collect();
    unsafe {
        if OpenClipboard(Some(hub())).is_err() { return }
        let _ = EmptyClipboard();
        if let Ok(m) = GlobalAlloc(GMEM_MOVEABLE, t.len() * 2) {
            let p = GlobalLock(m) as *mut u16;
            if !p.is_null() {
                std::ptr::copy_nonoverlapping(t.as_ptr(), p, t.len());
                let _ = GlobalUnlock(m);
                // The clipboard owns the text from here.
                let _ = SetClipboardData(CF_UNICODETEXT.0 as u32, Some(HANDLE(m.0)));
            }
        }
        let _ = CloseClipboard();
    }
}
pub fn reveal(path: &str) {
    unsafe {
        let p = ILCreateFromPathW(&hstr(path));
        if !p.is_null() { let _ = SHOpenFolderAndSelectItems(p, None, 0); ILFree(Some(p)) }
    }
}
/// Files from the web carry Windows' own mark, so it still warns about programs.
pub fn open_file(path: &str) { open_outside(path) }
fn open_outside(url: &str) { unsafe { ShellExecuteW(None, w!("open"), &hstr(url), None, None, SW_SHOWNORMAL); } }

/// The app that opens this kind of link, as Windows calls it. None when no app does, or only Aphelion itself.
pub fn opener(url: &str) -> Option<String> {
    let kind = hstr(url.split_once(':')?.0);
    let ask = |what: ASSOCSTR| { let (mut b, mut n) = ([0u16; 520], 520); unsafe { AssocQueryStringW(ASSOCF_IS_PROTOCOL, what, &kind, None, Some(PWSTR(b.as_mut_ptr())), &mut n) }.is_ok().then(|| String::from_utf16_lossy(&b[..(n as usize).clamp(1, 520) - 1])).filter(|s| !s.is_empty()) };
    let path = ask(ASSOCSTR_EXECUTABLE);
    if let (Some(p), Ok(me)) = (&path, std::env::current_exe()) { if me.to_string_lossy().eq_ignore_ascii_case(p) { return None } }
    let name = ask(ASSOCSTR_FRIENDLYAPPNAME).or_else(|| Path::new(path.as_ref()?).file_stem().map(|n| n.to_string_lossy().into_owned()))?;
    Some(name.strip_suffix(".exe").map_or(name.clone(), String::from))
}
pub fn open_app(url: &str) -> bool { unsafe { ShellExecuteW(None, w!("open"), &hstr(&crate::net::for_command(url)), None, None, SW_SHOWNORMAL).0 as isize > 32 } }

thread_local!(static LAST: Cell<isize> = const { Cell::new(0) });
/// Remembers the window you used last.
fn touched(h: HWND) { LAST.with(|l| l.set(h.0 as isize)) }
pub fn key_win() -> Option<Rc<Win>> {
    shell::win_of(shell::root(unsafe { GetForegroundWindow() })).or_else(|| shell::win_of(HWND(LAST.with(|l| l.get()) as _))).or_else(|| app::windows().last().cloned())
}
/// On Windows, a browser without windows is closed.
pub fn no_windows() { unsafe { PostQuitMessage(0) } }

/// A private window's folder, once its engine has let go of it.
fn erase_later(dir: PathBuf) { std::thread::spawn(move || erase(&dir, 40)); }
fn erase(dir: &Path, tries: u32) {
    for _ in 0..tries {
        if !dir.exists() || std::fs::remove_dir_all(dir).is_ok() { return }
        std::thread::sleep(Duration::from_millis(250));
    }
}

// ── default browser ──

fn reg(path: &str, name: &str, value: &str) {
    let v: Vec<u16> = value.encode_utf16().chain([0]).collect();
    unsafe { let _ = RegSetKeyValueW(HKEY_CURRENT_USER, &hstr(path), &hstr(name), REG_SZ.0, Some(v.as_ptr().cast()), (v.len() * 2) as u32); }
}
fn has(path: &str, name: &str) -> bool { unsafe { RegGetValueW(HKEY_CURRENT_USER, &hstr(path), &hstr(name), RRF_RT_REG_SZ, None, None, None) }.is_ok() }
fn exe() -> String { std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default() }
pub fn is_default() -> bool {
    if shop::here() { return shop::is_default() }
    unsafe {
        let Ok(r) = CoCreateInstance::<_, IApplicationAssociationRegistration>(&ApplicationAssociationRegistration, None, CLSCTX_INPROC_SERVER) else { return false };
        let Ok(p) = r.QueryCurrentDefault(w!("https"), AT_URLPROTOCOL, AL_EFFECTIVE) else { return false };
        let is = p.to_string().is_ok_and(|p| p == LINKS);
        CoTaskMemFree(Some(p.0.cast()));
        is
    }
}
/// The name behind Windows' default-browser choice. Still Hush's: with another one, everyone who chose it would have to choose again.
const LINKS: &str = "HushURL";
/// Tells Windows that Aphelion is a browser and opens the page where you choose it.
pub fn make_default() {
    if shop::here() { return open_outside(&shop::choose_default()) }
    register();
    open_outside("ms-settings:defaultapps?registeredAppUser=Aphelion");
}
fn register() {
    let (exe, me, links) = (exe(), r"Software\Clients\StartMenuInternet\Aphelion", format!(r"Software\Classes\{LINKS}"));
    let (icon, run) = (format!("{exe},0"), format!("\"{exe}\" \"%1\""));
    for (p, n, v) in [
        (&links as &str, "", "Aphelion"), (&links, "URL Protocol", ""), (&format!(r"{links}\DefaultIcon"), "", &icon), (&format!(r"{links}\shell\open\command"), "", &run),
        (me, "", "Aphelion"), (&format!(r"{me}\DefaultIcon"), "", &icon), (&format!(r"{me}\shell\open\command"), "", &format!("\"{exe}\"")),
        (&format!(r"{me}\Capabilities"), "ApplicationName", "Aphelion"), (&format!(r"{me}\Capabilities"), "ApplicationDescription", "A fast, quiet browser."), (&format!(r"{me}\Capabilities"), "ApplicationIcon", &icon),
        (&format!(r"{me}\Capabilities\StartMenu"), "StartMenuInternet", "Aphelion"),
        (&format!(r"{me}\Capabilities\URLAssociations"), "http", LINKS), (&format!(r"{me}\Capabilities\URLAssociations"), "https", LINKS),
        (r"Software\RegisteredApplications", "Aphelion", &format!(r"{me}\Capabilities")),
    ] { reg(p, n, v) }
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) }
}
/// Whoever registered Hush as a browser has Aphelion registered instead. Once: afterwards the new name is there.
fn take_over() {
    if !has(&format!(r"Software\Classes\{LINKS}\shell\open\command"), "") || has(r"Software\RegisteredApplications", "Aphelion") { return }
    register();
    unsafe {
        let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, w!(r"Software\RegisteredApplications"), w!("Hush"));
        for k in [w!(r"Software\Clients\StartMenuInternet\Hush"), w!(r"Software\Classes\AppUserModelId\Hush.Browser")] { let _ = RegDeleteTreeW(HKEY_CURRENT_USER, k); }
    }
}

// ── passwords ──

/// What logins were filed under while this was Hush. They are still read there, and move when they are saved again.
const OLD_ID: &str = if cfg!(feature = "drive") { "Hush.Test" } else { "Hush.Browser" };
fn target(id: &str, origin: &str, user: &str) -> HSTRING { hstr(&format!("{id} {origin} {user}")) }
pub fn secret(origin: &str, user: &str) -> Option<String> {
    let read = |id: &str| unsafe {
        let mut c = std::ptr::null_mut();
        CredReadW(&target(id, origin, user), CRED_TYPE_GENERIC, None, &mut c).ok()?;
        let b = std::slice::from_raw_parts((*c).CredentialBlob, (*c).CredentialBlobSize as usize).to_vec();
        CredFree(c.cast());
        String::from_utf8(b).ok()
    };
    read(APP_ID).or_else(|| read(OLD_ID))
}
/// Windows never asks, so what isn't found is gone.
/// Windows never asks anything for these.
pub fn secret_quietly(origin: &str, user: &str) -> Option<String> { secret(origin, user) }
pub fn refused(_origin: &str, _user: &str) -> bool { false }
pub fn set_secret(origin: &str, user: &str, pass: &str) -> Result<(), String> {
    let (t, u, mut p) = (target(APP_ID, origin, user), hstr(user), pass.as_bytes().to_vec());
    let c = CREDENTIALW { Type: CRED_TYPE_GENERIC, TargetName: PWSTR(t.as_ptr() as _), UserName: PWSTR(u.as_ptr() as _), CredentialBlobSize: p.len() as u32, CredentialBlob: p.as_mut_ptr(), Persist: CRED_PERSIST_LOCAL_MACHINE, ..Default::default() };
    unsafe { CredWriteW(&c, 0) }.map_err(|e| e.message())?;
    forget_secret(OLD_ID, origin, user);
    Ok(())
}
fn forget_secret(id: &str, origin: &str, user: &str) { unsafe { let _ = CredDeleteW(&target(id, origin, user), CRED_TYPE_GENERIC, None); } }
pub fn drop_secret(origin: &str, user: &str) { for id in [APP_ID, OLD_ID] { forget_secret(id, origin, user) } }

/// Whether Windows Hello (face, finger or PIN) is set up. Without it, locking would lock you out.
static HELLO: AtomicBool = AtomicBool::new(false);
pub const NO_VOICE: &str = "You can add one in Windows Settings, under Time & language and then Speech.";
pub const NO_LOCK: &str = "Set up Windows Hello in Windows Settings first. It unlocks the window again.";
/// The window you see in front, while Aphelion is the app in use.
pub fn front_win() -> Option<Rc<Win>> { shell::win_of(shell::root(unsafe { GetForegroundWindow() })) }
/// Windows shows its lock screen: then no window is in front.
pub fn away() -> bool { unsafe { GetForegroundWindow() }.is_invalid() }
/// Keeps the screen on, for the journey.
pub fn awake(on: bool) { unsafe { SetThreadExecutionState(if on { ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS }); } }
/// Seconds since anyone last touched the keyboard or mouse.
pub fn idle() -> f64 {
    let mut i = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    unsafe { if GetLastInputInfo(&mut i).as_bool() { GetTickCount().wrapping_sub(i.dwTime) as f64 / 1000.0 } else { 0.0 } }
}
#[cfg(feature = "drive")]
pub fn clip_full() -> bool { unsafe { CountClipboardFormats() > 0 } }
/// Counts up whenever anyone copies something.
/// Where downloads go when you haven't chosen a folder. Windows lets you move it, to another drive for example.
pub fn downloads_dir() -> std::path::PathBuf {
    // SAFETY: the text belongs to us once the call worked, and is given back.
    let own = unsafe { SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None).ok().and_then(|p| { let s = p.to_string().ok(); CoTaskMemFree(Some(p.0.cast())); s }) };
    own.filter(|p| !p.is_empty()).map_or_else(|| std::path::PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default()).join("Downloads"), std::path::PathBuf::from)
}
pub fn clip() -> i64 { unsafe { GetClipboardSequenceNumber() as i64 } }
pub fn empty_clip() { unsafe { if OpenClipboard(Some(hub())).is_ok() { let _ = EmptyClipboard(); let _ = CloseClipboard(); } } }
pub fn can_unlock() -> bool { HELLO.load(Ordering::Relaxed) }
/// Windows answered this on the side already.
pub fn locks() -> bool { can_unlock() }
pub fn look_at_locks() {}
fn look_for_hello() {
    HELLO.store(UserConsentVerifier::CheckAvailabilityAsync().and_then(|op| op.join()) == Ok(UserConsentVerifierAvailability::Available), Ordering::Relaxed);
}
fn ask_unlock(w: &Rc<Win>) {
    let h = w.shell.hwnd.0 as isize;
    let ask = || -> windows::core::Result<()> {
        let i = windows::core::factory::<UserConsentVerifier, IUserConsentVerifierInterop>()?;
        let op: windows_future::IAsyncOperation<UserConsentVerificationResult> = unsafe { i.RequestVerificationForWindowAsync(HWND(h as _), &hstr("Unlock your private window"))? };
        op.when(move |r| if r == Ok(UserConsentVerificationResult::Verified) { on_main(move || if let Some(w) = shell::win_of(HWND(h as _)) { w.unlock() }) })
    };
    if let Err(e) = ask() { eprintln!("aphelion: Windows Hello: {e}") }
}

// ── downloads ──

fn keep_download(id: u32, op: ICoreWebView2DownloadOperation, v: View) { with(|a| a.plat.downloads.borrow_mut().insert(id, (op, v))); }
fn forget_download(id: u32) {
    let old = with(|a| a.plat.downloads.borrow_mut().remove(&id));
    if let Some((_, v)) = old { if !loads(&v) { v.let_go() } }
}
/// A page that was closed stays until what it was downloading is done.
fn loads(v: &View) -> bool { with(|a| a.plat.downloads.borrow().values().any(|d| d.1.same(v))) }
fn operation(id: u32) -> Option<ICoreWebView2DownloadOperation> { with(|a| a.plat.downloads.borrow().get(&id).map(|d| d.0.clone())) }
fn downloading() -> bool { with(|a| a.downloads.borrow().iter().any(|d| d.state == crate::ui::State::Running)) }
/// Pausing keeps what is already here, so it can go on later.
pub fn stop_download(id: u32) {
    match operation(id) {
        Some(o) => unsafe { if o.Pause().is_err() { let _ = o.Cancel(); } },
        None => app::download_ended(None, id, app::End::Stopped),
    }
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
pub fn resume_download(w: &Rc<Win>, id: u32) -> bool {
    // Said once, by `download`.
    if w.private && !w.tor.get() && with(|a| a.plat.came.borrow().get(&id).is_some_and(|c| c.1)) { return false }
    let Some(o) = operation(id) else { return false };
    let mut can = windows::core::BOOL(0);
    if unsafe { o.CanResume(&mut can).is_ok() && can.as_bool() && o.Resume().is_ok() } { return true }
    cancel_download(id);
    false
}
/// The half file goes as well.
fn cancel_download(id: u32) {
    if let Some(o) = operation(id) { unsafe { let _ = o.Cancel(); } }
    forget_download(id);
}
/// Taken off the list, so it can't go on any more.
pub fn drop_download(id: u32) {
    cancel_download(id);
    with(|a| { a.plat.came.borrow_mut().remove(&id); a.plat.last.borrow_mut().retain(|_, i| *i != id); });
}
fn stop_downloads(of: impl Fn(&View) -> bool) {
    let mine: Vec<u32> = with(|a| a.plat.downloads.borrow().iter().filter(|d| of(&d.1.1)).map(|d| *d.0).collect());
    for id in mine { cancel_download(id); app::download_ended(None, id, app::End::Stopped) }
}
fn stop_downloads_of(h: HWND) { stop_downloads(|v| v.belongs(h)) }
fn drop_all_downloads() { let all: Vec<u32> = with(|a| a.plat.downloads.borrow().keys().copied().collect()); for id in all { drop_download(id) } }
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
    let esc = |s: &str| s.chars().filter(|c| !c.is_control() || *c == '\n').collect::<String>().replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let xml = format!("<toast><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text><text placement=\"attribution\">{}</text></binding></visual>{}</toast>", esc(title), esc(body), esc(site), if cfg!(feature = "drive") { "<audio silent=\"true\"/>" } else { "" });
    let name = format!("{tab}:{id}");
    let show = || -> windows::core::Result<()> {
        let x = XmlDocument::new()?;
        x.LoadXml(&hstr(&xml))?;
        let t = ToastNotification::CreateToastNotification(&x)?;
        t.Activated(&TypedEventHandler::new(move |_, _| { let name = name.clone(); on_main(move || clicked(&name)); Ok(()) }))?;
        #[cfg(feature = "drive")]
        t.Failed(&TypedEventHandler::new(|_, e: windows::core::Ref<windows::UI::Notifications::ToastFailedEventArgs>| { println!("notification failed: {:?}", e.as_ref().and_then(|e| e.ErrorCode().ok())); Ok(()) }))?;
        let to = if shop::here() { ToastNotificationManager::CreateToastNotifier()? } else { ToastNotificationManager::CreateToastNotifierWithId(&hstr(APP_ID))? };
        to.Show(&t)?;
        with(|a| { let mut l = a.plat.toasts.borrow_mut(); l.push(t); if l.len() > 40 { l.remove(0); } });
        Ok(())
    };
    let shown = show();
    if cfg!(feature = "drive") || shown.is_err() { println!("notification: {shown:?}") }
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

// ── blocking ──

fn engine<T>(f: impl FnOnce(&Engine) -> T) -> Option<T> { with(|a| a.plat.engine.borrow().as_ref().map(f)) }
fn blocked(url: &str, page: &str, kind: &str, private: bool, tor: bool) -> block::Does {
    let does = engine(|e| block::check(e, url, page, kind, block::strict())).unwrap_or(block::Does::Load);
    if does != block::Does::Load && !private {
        let n = with(|a| a.plat.blocked.replace(a.plat.blocked.get() + 1));
        if !tor { with(|a| a.plat.open.set(a.plat.open.get() + 1)) }
        if n == 0 { later(1.5, save_count) }
    }
    does
}
fn save_count() { with(|a| { let n = a.plat.blocked.take(); if n > 0 { let s = a.store.borrow(); s.count_blocked(pages::today(), n).ok(); s.tally("blocked", "", a.plat.open.take()) } }) }
/// The small fixes for sites take a tenth of the time. They go first, so that no page opens without them however slow this computer is.
fn early(texts: &[String]) { let js = block::fixes_js(texts); on_main(move || app::got_fixes(js)) }
/// Reading the lists takes a second, so the finished result is kept until they change.
fn load_rules() {
    std::thread::spawn(|| {
        let texts = block::texts();
        early(&texts);
        let e = block::load(&texts, true);
        on_main(move || { with(|a| *a.plat.engine.borrow_mut() = Some(e)); app::ready(); mark("blocker") });
    });
}
/// New ones have come. They count at once, and what took the longest is ready when Aphelion starts the next time.
/// Nobody waits for it, so it takes turns with the pages instead of going before them, like the rest of Aphelion does. Never less than
/// that: with the lowest turn of all it stood still halfway, holding what the window needed as well.
pub fn lists_changed() {
    std::thread::spawn(|| {
        unsafe { let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_LOWEST); }
        let texts = block::texts();
        early(&texts);
        let e = block::load(&texts, true);
        on_main(move || { with(|a| *a.plat.engine.borrow_mut() = Some(e)); mark("new lists") });
    });
}
/// The languages this computer is set to, with the country: "sv-SE". Where you are has a setting of its own.
pub fn tongues() -> Vec<String> {
    use windows::Win32::Globalization::{GetUserDefaultLocaleName, GetUserPreferredUILanguages, MUI_LANGUAGE_NAME};
    let (mut n, mut size, mut place) = (0, 0, [0u16; 85]);
    unsafe {
        let _ = GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut n, None, &mut size);
        let mut all = vec![0u16; size as usize];
        let _ = GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut n, Some(windows::core::PWSTR(all.as_mut_ptr())), &mut size);
        let long = GetUserDefaultLocaleName(&mut place).max(1) as usize - 1;
        String::from_utf16_lossy(&all).split('\0').filter(|l| !l.is_empty()).map(String::from).chain([String::from_utf16_lossy(&place[..long])]).collect()
    }
}
/// Standard or Strict: asked for every request, so there is nothing to load again.
pub fn blocking_changed() {}

// ── shortcuts ──

/// Nothing here has to know: keys are looked up when they are pressed, and menus are made anew every time.
pub fn keys_changed() {}
/// Here a shortcut belongs to a key, not to a sign.
pub fn signs_here() -> std::collections::HashMap<String, String> { Default::default() }
fn shortcut_text(tag: i32) -> String { crate::does::keys(tag) }
/// The keys that are down, for keys.rs.
fn typed(k: VIRTUAL_KEY, ctrl: bool, shift: bool, alt: bool) -> Option<Keys> {
    let how = [(ctrl, keys::MAIN), (shift, keys::SHIFT), (alt, keys::ALT)].iter().filter(|m| m.0).fold(0, |a, m| a | m.1);
    Some(Keys::new(how, match k {
        VK_TAB => "tab", VK_BACK => "back", VK_DELETE => "del", VK_LEFT => "left", VK_RIGHT => "right", VK_UP => "up", VK_DOWN => "down", VK_HOME => "home", VK_END => "end", VK_PRIOR => "pageup", VK_NEXT => "pagedown", VK_SPACE => "space", VK_RETURN => "enter",
        VK_ESCAPE | VK_SHIFT | VK_CONTROL | VK_MENU => return None,
        // This key is + on every keyboard, with Shift on some.
        VK_OEM_PLUS => "+",
        k if (VK_F1.0..=VK_F12.0).contains(&k.0) => return Some(Keys::new(how, &format!("f{}", k.0 - VK_F1.0 + 1))),
        // What it writes without Shift. The highest bit: it waits for the next letter, like ´.
        k => { let c = unsafe { MapVirtualKeyW(k.0 as u32, MAPVK_VK_TO_CHAR) }; return char::from_u32(c).filter(|c| !c.is_control()).map(|c| Keys::new(how, &c.to_lowercase().to_string())) }
    }))
}
fn command_for(w: Option<&Rc<Win>>, k: VIRTUAL_KEY, ctrl: bool, shift: bool, alt: bool) -> Option<i32> {
    let is = typed(k, ctrl, shift, alt);
    // The ones you chose go first. A command with other keys doesn't answer to its usual ones any more.
    if let Some(tag) = is.as_ref().and_then(keys::yours) { return Some(tag) }
    first_for(w, k, ctrl, shift, alt).filter(|t| app::offers(*t) && !(keys::changed(*t) && is == keys::usual(*t)))
}
/// What a key does as long as nobody changed anything. Several have a second one, like F5.
fn first_for(w: Option<&Rc<Win>>, k: VIRTUAL_KEY, ctrl: bool, shift: bool, alt: bool) -> Option<i32> {
    Some(match k {
        VK_F12 => 70,
        VK_F5 | VK_BROWSER_REFRESH => 10,
        VK_F6 => 4,
        VK_F9 => 24,
        VK_F3 => if w.is_none_or(|w| w.shell.finding().is_empty()) { 11 } else if shift { 13 } else { 12 },
        VK_BROWSER_BACK => 20,
        VK_BROWSER_FORWARD => 21,
        VK_LEFT if alt && !ctrl => 20,
        VK_RIGHT if alt && !ctrl => 21,
        VK_D if alt && !ctrl => 4,
        VK_F4 if alt => 6,
        // With Alt it is AltGr, which types characters.
        _ if !ctrl || alt => return None,
        VK_F4 => 5,
        VK_TAB => if shift { 41 } else { 40 },
        VK_NEXT => 40,
        VK_PRIOR => 41,
        VK_DELETE if shift => 80,
        VK_H if !shift => 22,
        // Loads the page again everywhere else on Windows. Reader has F9.
        VK_R if shift => 10,
        VK_OEM_PERIOD if shift => 91,
        VK_OEM_COMMA => if shift { 92 } else { 60 },
        VK_OEM_PLUS | VK_ADD => 14,
        VK_OEM_MINUS | VK_SUBTRACT => 15,
        VK_NUMPAD0 => 16,
        _ => MENUS.iter().flat_map(|m| m.1).find(|i| i.1.len() == 1 && i.1 != "y" && i.1.as_bytes()[0].is_ascii_alphanumeric() && i.1.as_bytes()[0].to_ascii_uppercase() as u16 == k.0 && (i.2 > 0) == shift)?.3,
    })
}
thread_local!(static KEY: Cell<Option<(VIRTUAL_KEY, bool)>> = const { Cell::new(None) });
/// The key that was pressed last is still down, together with Ctrl if that was.
pub fn key_held() -> bool {
    let down = |k: VIRTUAL_KEY| unsafe { GetAsyncKeyState(k.0 as i32) } < 0;
    KEY.get().is_some_and(|(k, ctrl)| down(k) && (!ctrl || down(VK_CONTROL)))
}
/// A key was pressed in a window or in a page. True when it was Aphelion's.
fn pressed(w: Option<Rc<Win>>, key: u32, again: bool) -> bool {
    let down = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) } < 0;
    let k = VIRTUAL_KEY(key as u16);
    if !again { KEY.set(Some((k, down(VK_CONTROL)))) }
    // Settings waits for new keys. Esc is for the page: you would rather not.
    if keys::listening() && let Some(w) = &w && k != VK_ESCAPE && let Some(is) = typed(k, down(VK_CONTROL), down(VK_SHIFT), down(VK_MENU)) && keys::hear(w, Some(is), again) { return true }
    if menu::is_open() && menu::key(k) { return true }
    // Esc three times within a second, in a private window only.
    if let Some(w) = w.as_ref().filter(|w| w.private) {
        if k == VK_ESCAPE {
            if again { return false }
            let (n, t) = w.shell.escapes.get();
            let n = if t.is_some_and(|t| t.elapsed().as_millis() < 600) { n + 1 } else { 1 };
            w.shell.escapes.set((n, Some(Instant::now())));
            if n >= 3 { later(0.0, app::erase_private); return true }
        } else { w.shell.escapes.set((0, None)) }
    }
    // A page you only look at.
    if let Some(w) = w.clone().filter(|w| w.peeks()) {
        if k == VK_ESCAPE { later(0.0, move || w.end_peek()); return true }
        if k == VK_O && down(VK_CONTROL) && !down(VK_MENU) && !down(VK_SHIFT) { later(0.0, move || w.keep_peek()); return true }
    }
    // Tab, the arrows, Return, Space, Esc and F6 work in an open panel, unless you are typing in the bar.
    let key = match k { VK_TAB => Some(if down(VK_SHIFT) { Key::Back } else { Key::Next }), VK_DOWN => Some(Key::Down), VK_UP => Some(Key::Up), VK_RETURN | VK_SPACE => Some(Key::Go), VK_ESCAPE => Some(Key::Leave), VK_F6 => Some(Key::Into), _ => None };
    if let (Some(key), false) = (key, down(VK_CONTROL) || down(VK_MENU)) { if w.as_ref().is_some_and(|w| !w.locked.get() && !w.shell.writing() && w.key(key)) { return true } }
    if k == VK_F11 {
        if !again { later(0.0, move || if let Some(w) = w.filter(|w| !w.locked.get()) { w.shell.fullscreen(!w.shell.is_full()) }) }
        return true;
    }
    let Some(tag) = command_for(w.as_ref(), k, down(VK_CONTROL), down(VK_SHIFT), down(VK_MENU)) else { return false };
    // Holding a key repeats zooming and stepping, never closing or opening.
    if !again || matches!(tag, 12..=15 | 40 | 41) { later(0.0, move || app::command(tag, w)) }
    true
}

// ── start and end ──

/// Aphelion itself goes before the pages in it. Otherwise one page that keeps every processor busy makes everything stand still: tabs, panels, typing.
/// The whole program, as Windows draws the bar with threads of its own that the window waits for, and another one keeps the pace.
/// What happens here is short, so no page gets to wait for it. The pages are programs of their own, and stay what they were.
pub fn first(on: bool) {
    unsafe {
        let _ = SetPriorityClass(GetCurrentProcess(), if on { ABOVE_NORMAL_PRIORITY_CLASS } else { NORMAL_PRIORITY_CLASS });
        let _ = SetThreadPriority(GetCurrentThread(), if on { THREAD_PRIORITY_ABOVE_NORMAL } else { THREAD_PRIORITY_NORMAL });
    }
}
/// Only a Mac's trackpad can do that.
pub fn tap() {}
/// Menus follow Windows' light theme unless the program asks for dark ones. There is no official way yet.
fn dark_menus() {
    unsafe {
        let Ok(m) = LoadLibraryExW(w!("uxtheme.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) else { return };
        if let Some(f) = GetProcAddress(m, PCSTR(135 as _)) { std::mem::transmute::<unsafe extern "system" fn() -> isize, unsafe extern "system" fn(i32) -> i32>(f)(2); }
        if let Some(f) = GetProcAddress(m, PCSTR(136 as _)) { f(); }
    }
}
/// Gives the link to the Aphelion that is already running.
fn hand_over(url: &str) -> bool {
    for _ in 0..30 {
        unsafe {
            if let Ok(h) = FindWindowExW(Some(HWND_MESSAGE), None, w!("AphelionHub"), None) {
                let mut p = 0;
                GetWindowThreadProcessId(h, Some(&mut p));
                let _ = AllowSetForegroundWindow(p);
                let d = COPYDATASTRUCT { dwData: 1, cbData: url.len() as u32, lpData: url.as_ptr() as _ };
                return SendMessageW(h, WM_COPYDATA, None, Some(LPARAM(&d as *const _ as isize))).0 == 1;
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    false
}

/// A Hush that still runs would go on writing in the folder that moves, so it has to close first. The one who uses it does
/// that: closing its windows from here could lose tabs. False when they would rather not.
fn hush_closed() -> bool {
    while crate::store::moving() && unsafe { FindWindowExW(Some(HWND_MESSAGE), None, w!("HushHub"), None) }.is_ok() {
        let again = unsafe { MessageBoxW(None, w!("Aphelion is the new name of Hush. It takes over your tabs, bookmarks and settings.\n\nClose all Hush windows, then choose Retry."), w!("Close Hush first"), MB_RETRYCANCEL | MB_ICONINFORMATION | MB_SETFOREGROUND) };
        if again != IDRETRY { return false }
    }
    true
}

/// Test builds print how long starting takes.
#[cfg(feature = "drive")]
static BEGAN: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
/// Something no window waits for, and in a test how long that would have been.
fn aside(_what: &str, f: impl FnOnce()) {
    #[cfg(feature = "drive")]
    let at = Instant::now();
    f();
    #[cfg(feature = "drive")]
    println!("aside: {_what} took {} ms", at.elapsed().as_millis());
}
fn mark(_what: &str) {
    #[cfg(feature = "drive")]
    if let Some(t) = BEGAN.get() { println!("{_what} after {} ms", t.elapsed().as_millis()) }
}

pub fn main() {
    own_libraries_only();
    // An AI agent started it, and talks through a pipe instead of a window.
    if std::env::args().nth(1).as_deref() == Some("--mcp") { return agents::main() }
    #[cfg(feature = "drive")]
    let _ = BEGAN.set(Instant::now());
    let url = std::env::args().nth(1).and_then(given);
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        // In a package Windows gives the name.
        if !shop::here() { let _ = SetCurrentProcessExplicitAppUserModelID(&hstr(APP_ID)); }
        // Tests bring their own data folder and run beside the real one.
        if std::env::var_os("APHELION_DATA").is_none() {
            let one = CreateMutexW(None, false, w!("AphelionBrowserRuns"));
            if GetLastError() == ERROR_ALREADY_EXISTS && hand_over(url.as_deref().unwrap_or("")) { return }
            std::mem::forget(one);
            if !hush_closed() { return }
        }
        first(true);
        let _ = OleInitialize(None);
        dark_menus();
        let me: HINSTANCE = GetModuleHandleW(None).unwrap().into();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(hub_proc), hInstance: me, lpszClassName: w!("AphelionHub"), ..Default::default() });
        let h = CreateWindowExW(WINDOW_EX_STYLE(0), w!("AphelionHub"), None, WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(me), None).expect("message window");
        HUB.store(h.0 as isize, Ordering::Relaxed);
        let _ = WTSRegisterSessionNotification(h, NOTIFY_FOR_THIS_SESSION);
        // For as long as Aphelion runs.
        let _ = windows::Win32::System::Power::RegisterPowerSettingNotification(HANDLE(h.0), &SCREEN, DEVICE_NOTIFY_WINDOW_HANDLE);
    }
    shell::classes();
    // The engine takes the longest to start, so it goes first.
    let _ = std::fs::create_dir_all(crate::store::data_dir());
    app::begin();
    ways::env(0);
    load_rules();
    let private = crate::store::data_dir().join("private");
    if private.exists() { erase_later(private.clone()) }
    app::started();
    ways::finish_drops();
    mark("window");
    if let Some(u) = url { open(Some(u)) }
    // Windows takes its time for these, up to a second on a computer that just started. No window waits for that.
    later(1.0, || drop((std::thread::spawn(|| aside("Windows Hello", look_for_hello)), std::thread::spawn(|| {
        unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
        // In a test build it has a name of its own.
        aside("taskbar menu", || if let Err(e) = taskbar_menu() { eprintln!("aphelion: taskbar menu: {e}") });
        if shop::here() { return }
        update::tidy();
        // Tests leave the real registration alone.
        if std::env::var_os("APHELION_DATA").is_none() {
            take_over();
            // The button on someone's page opens Aphelion.
            let (link, exe) = (r"Software\Classes\aphelion-invite", exe());
            for (p, n, v) in [(link, "", "Aphelion invite"), (link, "URL Protocol", ""), (&format!(r"{link}\shell\open\command") as &str, "", &*format!("\"{exe}\" \"%1\""))] { reg(p, n, v) }
        }
        let me = format!(r"Software\Classes\AppUserModelId\{APP_ID}");
        reg(&me, "DisplayName", if cfg!(feature = "drive") { "Aphelion Test" } else { "Aphelion" });
        if let Some(i) = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join("aphelion.png"))).filter(|i| i.exists()) { reg(&me, "IconUri", &i.display().to_string()) }
    }))));
    #[cfg(feature = "drive")]
    crate::drive::start();
    let mut m = MSG::default();
    unsafe {
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            if matches!(m.message, WM_KEYDOWN | WM_SYSKEYDOWN) && let Some(w) = shell::win_of(shell::root(m.hwnd)) && pressed(Some(w), m.wParam.0 as u32, m.lParam.0 >> 30 & 1 == 1) { continue }
            #[cfg(feature = "drive")]
            let _slow = crate::drive::Slow::new(m.message);
            took!("message");
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
    crate::crash::ended();
    save_count();
    drop_all_downloads();
    // Pages first, so the engine writes down its cookies and lets go of the private folders.
    for w in app::windows() { w.close_all() }
    web::no_spare(None);
    web::leave(None);
    unsafe { while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); } }
    ways::close();
    erase(&private, 12);
    crate::update::leaving();
    // Everything is saved. Unloading piece by piece would run the engine's code after it is gone.
    unsafe { let _ = TerminateProcess(GetCurrentProcess(), 0); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn logins_saved_by_hush_still_work() {
        let (site, who) = ("https://old.test", "anna");
        let save = |id: &str, pass: &str| {
            let (t, mut p) = (target(id, site, who), pass.as_bytes().to_vec());
            let c = CREDENTIALW { Type: CRED_TYPE_GENERIC, TargetName: PWSTR(t.as_ptr() as _), CredentialBlobSize: p.len() as u32, CredentialBlob: p.as_mut_ptr(), Persist: CRED_PERSIST_SESSION, ..Default::default() };
            unsafe { CredWriteW(&c, 0) }.unwrap();
        };
        drop_secret(site, who);
        assert_eq!(secret(site, who), None);
        save(OLD_ID, "one");
        assert_eq!(secret(site, who).as_deref(), Some("one"));
        // Saved again: only the new name is left, and deleting takes both.
        set_secret(site, who, "two").unwrap();
        assert_eq!(secret(site, who).as_deref(), Some("two"));
        forget_secret(APP_ID, site, who);
        assert_eq!(secret(site, who), None);
        save(OLD_ID, "three");
        drop_secret(site, who);
        assert_eq!(secret(site, who), None);
    }
}
