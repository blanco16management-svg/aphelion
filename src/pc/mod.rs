//! The Windows version: the app itself, its shortcuts, blocker, notifications, saved logins and small helpers.
mod draw;
#[cfg(feature = "drive")]
pub mod hands;
mod shell;
pub mod update;
mod web;

pub use draw::Icon;
pub use shell::Shell;
pub use web::{Saved, View};

/// Whether this system has profiles, other connections, clean links, the signal, the guard for your own network,
/// the site report and "Fix this page".
#[allow(dead_code)]
pub const PROFILES: bool = false;

use crate::app::{self, MENUS, with};
use crate::win::{Key, Win};
use crate::{block, pages};
use adblock::Engine;
use adblock::lists::{FilterSet, ParseOptions};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::time::{Duration, Instant};
use web::Env;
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
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::WinRT::IUserConsentVerifierInterop;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCSTR, PWSTR, w};

/// How a page script reaches Hush: channel, action, value.
pub const POST_JS: &str = "((c,a,v)=>window.chrome?.webview?.postMessage({c,a,v:String(v)}))";
/// Websites' notifications go through Hush, so they look and behave the same as on the Mac.
pub const NOTIFY_SHIM: bool = true;
pub const VAULT: &str = "Windows' Credential Manager";
pub const SHOW_FILE: &str = "Show in folder";
const APP_ID: &str = if cfg!(feature = "drive") { "Hush.Test" } else { "Hush.Browser" };

#[derive(Default)]
pub struct State {
    engine: RefCell<Option<Engine>>,
    /// Blocked since the counter was last saved.
    blocked: Cell<i64>,
    /// Running ones and ones that can go on. Each keeps its page, because the engine may stop with it.
    downloads: RefCell<HashMap<u32, (ICoreWebView2DownloadOperation, View)>>,
    /// Recent notifications. Clicking one only works while it is kept.
    toasts: RefCell<Vec<ToastNotification>>,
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

/// Also runs while a menu is open or the window is being moved.
pub fn later(secs: f64, f: impl FnOnce() + 'static) {
    let id = app::next_id() as usize;
    JOBS.with(|j| j.borrow_mut().insert(id, Box::new(f)));
    unsafe { if secs <= 0.0 { let _ = PostMessageW(Some(hub()), DO, WPARAM(id), LPARAM(0)); } else { SetTimer(Some(hub()), id, (secs * 1000.0) as u32, None); } }
}
fn on_main(f: impl FnOnce() + Send + 'static) {
    FROM_THREADS.lock().unwrap().push(Box::new(f));
    unsafe { let _ = PostMessageW(Some(hub()), DO_FROM_THREAD, WPARAM(0), LPARAM(0)); }
}
unsafe extern "system" fn hub_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let run = |id: usize| if let Some(f) = JOBS.with(|j| j.borrow_mut().remove(&id)) { f() };
    match m {
        DO => run(wp.0),
        WM_TIMER => { unsafe { let _ = KillTimer(Some(h), wp.0); } run(wp.0) }
        DO_FROM_THREAD => { let all = std::mem::take(&mut *FROM_THREADS.lock().unwrap()); for f in all { f() } }
        // Hush was started again while it runs, perhaps by a link in another program.
        WM_COPYDATA => {
            let d = unsafe { &*(lp.0 as *const COPYDATASTRUCT) };
            let url = if d.cbData == 0 || d.cbData > 60_000 || d.lpData.is_null() { String::new() } else { String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(d.lpData as *const u8, d.cbData as usize) }).into_owned() };
            later(0.0, move || open(Some(url).filter(|u| outside(u))));
            return LRESULT(1);
        }
        _ => return unsafe { DefWindowProcW(h, m, wp, lp) },
    }
    LRESULT(0)
}
fn outside(u: &str) -> bool { ["http://", "https://", "file:"].iter().any(|p| u.get(..p.len()).is_some_and(|s| s.eq_ignore_ascii_case(p))) }
fn open(url: Option<String>) {
    match url { Some(u) => { let w = app::normal(); w.new_tab(&u, true); w.shell.front() } None => app::fresh() }
}

// ── small helpers ──

type Fetched = Box<dyn FnOnce(Option<Vec<u8>>)>;
thread_local!(static FETCHES: RefCell<HashMap<u32, Fetched>> = RefCell::default());
/// Downloads a small file without cookies. None unless it worked.
pub fn fetch(url: &str, done: impl FnOnce(Option<Vec<u8>>) + 'static) { fetch_in(0, url, done) }
pub fn fetch_in(profile: u32, url: &str, done: impl FnOnce(Option<Vec<u8>>) + 'static) {
    if shut(profile).is_some() { return done(None) }
    let (id, url) = (app::next_id(), url.to_string());
    FETCHES.with(|f| f.borrow_mut().insert(id, Box::new(done)));
    std::thread::spawn(move || {
        let a: ureq::Agent = ureq::Agent::config_builder().timeout_connect(Some(Duration::from_secs(20))).timeout_recv_response(Some(Duration::from_secs(40))).timeout_recv_body(Some(Duration::from_secs(900))).user_agent("Mozilla/5.0").build().into();
        let data = a.get(&url).call().ok().filter(|r| r.status() == 200).and_then(|mut r| r.body_mut().with_config().limit(80_000_000).read_to_vec().ok());
        on_main(move || if let Some(f) = FETCHES.with(|f| f.borrow_mut().remove(&id)) { f(data) });
    });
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
    app::save();
    with(|a| a.quitting.set(true));
    no_windows();
}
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

thread_local!(static LAST: Cell<isize> = const { Cell::new(0) });
/// Remembers the window you used last.
fn touched(h: HWND) { LAST.with(|l| l.set(h.0 as isize)) }
pub fn key_win() -> Option<Rc<Win>> {
    shell::win_of(shell::root(unsafe { GetForegroundWindow() })).or_else(|| shell::win_of(HWND(LAST.with(|l| l.get()) as _))).or_else(|| app::windows().last().cloned())
}
/// On Windows, a browser without windows is closed.
pub fn no_windows() { unsafe { PostQuitMessage(0) } }

thread_local!(static SHARED: RefCell<Option<Rc<Env>>> = RefCell::default());
fn shared_env() -> Rc<Env> { SHARED.with(|s| s.borrow_mut().get_or_insert_with(|| Env::new(false, None)).clone()) }
/// The engine itself stopped. Starts a new one and loads the open pages again.
fn revive(w: &Rc<Win>, v: &View) {
    if !v.runs_in(&w.shell.env.borrow()) { return }
    if w.private {
        if w.shell.fresh_data(w.tor.get()).is_ok() { w.reopen() }
        return;
    }
    SHARED.with(|s| s.take());
    for w in app::windows().into_iter().filter(|w| !w.private) { *w.shell.env.borrow_mut() = shared_env(); w.reopen() }
}
/// Profiles and other connections don't work on Windows yet, so websites don't open there.
fn shut(profile: u32) -> Option<&'static str> {
    let p = crate::profile::get(profile);
    if p.id != 0 { return Some("Profiles don’t work on Windows yet. Open this page in Everyday.") }
    (p.route != crate::profile::Route::Normal).then_some("This connection doesn’t work on Windows yet, so Hush didn’t open the page.")
}
pub fn route_changed(_id: u32) {}
/// Websites never opened in it, so it left nothing behind.
#[allow(dead_code)]
pub fn drop_profile(_p: &crate::profile::Profile) {}
/// Cookies and everything else websites kept.
pub fn wipe(w: &Rc<Win>) { if let Some(v) = w.web() { v.wipe() } }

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
fn exe() -> String { std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default() }
pub fn is_default() -> bool {
    unsafe {
        let Ok(r) = CoCreateInstance::<_, IApplicationAssociationRegistration>(&ApplicationAssociationRegistration, None, CLSCTX_INPROC_SERVER) else { return false };
        let Ok(p) = r.QueryCurrentDefault(w!("https"), AT_URLPROTOCOL, AL_EFFECTIVE) else { return false };
        let is = p.to_string().is_ok_and(|p| p == "HushURL");
        CoTaskMemFree(Some(p.0.cast()));
        is
    }
}
/// Tells Windows that Hush is a browser and opens the page where you choose it.
pub fn make_default() {
    let (exe, me) = (exe(), r"Software\Clients\StartMenuInternet\Hush");
    let (icon, run) = (format!("{exe},0"), format!("\"{exe}\" \"%1\""));
    for (p, n, v) in [
        (r"Software\Classes\HushURL", "", "Hush"), (r"Software\Classes\HushURL", "URL Protocol", ""), (r"Software\Classes\HushURL\DefaultIcon", "", &icon), (r"Software\Classes\HushURL\shell\open\command", "", &run),
        (me, "", "Hush"), (&format!(r"{me}\DefaultIcon"), "", &icon), (&format!(r"{me}\shell\open\command"), "", &format!("\"{exe}\"")),
        (&format!(r"{me}\Capabilities"), "ApplicationName", "Hush"), (&format!(r"{me}\Capabilities"), "ApplicationDescription", "A fast, quiet browser."), (&format!(r"{me}\Capabilities"), "ApplicationIcon", &icon),
        (&format!(r"{me}\Capabilities\StartMenu"), "StartMenuInternet", "Hush"),
        (&format!(r"{me}\Capabilities\URLAssociations"), "http", "HushURL"), (&format!(r"{me}\Capabilities\URLAssociations"), "https", "HushURL"),
        (r"Software\RegisteredApplications", "Hush", &format!(r"{me}\Capabilities")),
    ] { reg(p, n, v) }
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) }
    open_outside("ms-settings:defaultapps?registeredAppUser=Hush");
}

// ── passwords ──

fn target(origin: &str, user: &str) -> HSTRING { hstr(&format!("{APP_ID} {origin} {user}")) }
pub fn secret(origin: &str, user: &str) -> Option<String> {
    unsafe {
        let mut c = std::ptr::null_mut();
        CredReadW(&target(origin, user), CRED_TYPE_GENERIC, None, &mut c).ok()?;
        let b = std::slice::from_raw_parts((*c).CredentialBlob, (*c).CredentialBlobSize as usize).to_vec();
        CredFree(c.cast());
        String::from_utf8(b).ok()
    }
}
pub fn set_secret(origin: &str, user: &str, pass: &str) -> Result<(), String> {
    let (t, u, mut p) = (target(origin, user), hstr(user), pass.as_bytes().to_vec());
    let c = CREDENTIALW { Type: CRED_TYPE_GENERIC, TargetName: PWSTR(t.as_ptr() as _), UserName: PWSTR(u.as_ptr() as _), CredentialBlobSize: p.len() as u32, CredentialBlob: p.as_mut_ptr(), Persist: CRED_PERSIST_LOCAL_MACHINE, ..Default::default() };
    unsafe { CredWriteW(&c, 0) }.map_err(|e| e.message())
}
pub fn drop_secret(origin: &str, user: &str) { unsafe { let _ = CredDeleteW(&target(origin, user), CRED_TYPE_GENERIC, None); } }

/// Whether Windows Hello (face, finger or PIN) is set up. Without it, locking would lock you out.
static HELLO: AtomicBool = AtomicBool::new(false);
fn can_unlock() -> bool { HELLO.load(Ordering::Relaxed) }
fn look_for_hello() {
    if let Ok(op) = UserConsentVerifier::CheckAvailabilityAsync() { let _ = op.when(|r| HELLO.store(r == Ok(UserConsentVerifierAvailability::Available), Ordering::Relaxed)); }
}
fn ask_unlock(w: &Rc<Win>) {
    let h = w.shell.hwnd.0 as isize;
    let ask = || -> windows::core::Result<()> {
        let i = windows::core::factory::<UserConsentVerifier, IUserConsentVerifierInterop>()?;
        let op: windows_future::IAsyncOperation<UserConsentVerificationResult> = unsafe { i.RequestVerificationForWindowAsync(HWND(h as _), &hstr("Unlock your private window"))? };
        op.when(move |r| if r == Ok(UserConsentVerificationResult::Verified) { on_main(move || if let Some(w) = shell::win_of(HWND(h as _)) { w.unlock() }) })
    };
    if let Err(e) = ask() { eprintln!("hush: Windows Hello: {e}") }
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
pub fn resume_download(_w: &Rc<Win>, id: u32) -> bool {
    let Some(o) = operation(id) else { return false };
    let mut can = windows::core::BOOL(0);
    if unsafe { o.CanResume(&mut can).is_ok() && can.as_bool() && o.Resume().is_ok() } { return true }
    drop_download(id);
    false
}
/// Taken off the list: the half file goes as well.
pub fn drop_download(id: u32) {
    if let Some(o) = operation(id) { unsafe { let _ = o.Cancel(); } }
    forget_download(id);
}
fn stop_downloads_of(h: HWND) {
    let mine: Vec<u32> = with(|a| a.plat.downloads.borrow().iter().filter(|d| d.1.1.belongs(h)).map(|d| *d.0).collect());
    for id in mine { drop_download(id); app::download_ended(None, id, app::End::Stopped) }
}
fn drop_all_downloads() { let all: Vec<u32> = with(|a| a.plat.downloads.borrow().keys().copied().collect()); for id in all { drop_download(id) } }
/// A tab of its own, which closes again as soon as the download begins.
pub fn download(w: &Rc<Win>, url: &str) { w.new_tab(url, false); }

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
        ToastNotificationManager::CreateToastNotifierWithId(&hstr(APP_ID))?.Show(&t)?;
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
            if let Some(v) = t.view.borrow().clone() { v.run(&format!("__hush.click({})", serde_json::Value::from(id)), true) }
            return;
        }
    }
}

// ── blocking ──

fn engine<T>(f: impl FnOnce(&Engine) -> T) -> Option<T> { with(|a| a.plat.engine.borrow().as_ref().map(f)) }
fn blocked(url: &str, page: &str, kind: &str, private: bool) -> bool {
    let yes = engine(|e| web::check(e, url, page, kind)).unwrap_or(false);
    if yes && !private {
        let n = with(|a| a.plat.blocked.replace(a.plat.blocked.get() + 1));
        if n == 0 { later(1.5, save_count) }
    }
    yes
}
fn save_count() { with(|a| { let n = a.plat.blocked.take(); if n > 0 { a.store.borrow().count_blocked(pages::today(), n).ok(); } }) }
/// Reading the lists takes a second, so the finished result is kept until they change.
fn load_rules() {
    std::thread::spawn(|| {
        let texts: Vec<_> = block::LISTS.iter().map(|l| block::text(l.0)).collect();
        let dir = crate::store::data_dir().join("lists");
        let name = format!("ready-{}-{}.bin", block::version(&texts.concat()), pages::VERSION);
        let mut e = Engine::default();
        if !std::fs::read(dir.join(&name)).is_ok_and(|d| e.deserialize(&d).is_ok()) {
            let mut set = FilterSet::new(false);
            for t in &texts { set.add_filter_list(t.to_string(), ParseOptions::default()); }
            e = Engine::new_with_filter_set(set);
            let _ = std::fs::create_dir_all(&dir);
            for old in std::fs::read_dir(&dir).into_iter().flatten().flatten().filter(|f| f.file_name().to_string_lossy().starts_with("ready-")) { let _ = std::fs::remove_file(old.path()); }
            let tmp = dir.join("ready.new");
            if std::fs::write(&tmp, e.serialize()).is_ok() { let _ = std::fs::rename(tmp, dir.join(name)); }
        }
        on_main(move || { with(|a| *a.plat.engine.borrow_mut() = Some(e)); app::ready(); mark("blocker") });
    });
}

// ── shortcuts ──

/// Ones that Windows people expect in another place than on a Mac.
const OWN_KEYS: &[(i32, &str)] = &[(20, "Alt+Left"), (21, "Alt+Right"), (22, "Ctrl+H"), (24, "F9"), (40, "Ctrl+Tab"), (41, "Ctrl+Shift+Tab"), (60, "Ctrl+,")];
fn shortcut_text(tag: i32) -> String {
    if let Some(k) = OWN_KEYS.iter().find(|k| k.0 == tag) { return k.1.into() }
    MENUS.iter().flat_map(|m| m.1).find(|i| i.3 == tag && !i.1.is_empty()).map(|i| format!("Ctrl+{}{}", if i.2 > 0 { "Shift+" } else { "" }, i.1.to_uppercase())).unwrap_or_default()
}
fn command_for(w: Option<&Rc<Win>>, k: VIRTUAL_KEY, ctrl: bool, shift: bool, alt: bool) -> Option<i32> {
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
        VK_H if !shift => 22,
        // Loads the page again everywhere else on Windows. Reader has F9.
        VK_R if shift => 10,
        VK_OEM_COMMA => 60,
        VK_OEM_PLUS | VK_ADD => 14,
        VK_OEM_MINUS | VK_SUBTRACT => 15,
        VK_NUMPAD0 => 16,
        _ => MENUS.iter().flat_map(|m| m.1).find(|i| i.1.len() == 1 && i.1 != "y" && i.1.as_bytes()[0].is_ascii_alphanumeric() && i.1.as_bytes()[0].to_ascii_uppercase() as u16 == k.0 && (i.2 > 0) == shift)?.3,
    })
}
/// A key was pressed in a window or in a page. True when it was Hush's.
fn pressed(w: Option<Rc<Win>>, key: u32, again: bool) -> bool {
    let down = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) } < 0;
    let k = VIRTUAL_KEY(key as u16);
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

/// Menus follow Windows' light theme unless the program asks for dark ones. There is no official way yet.
fn dark_menus() {
    unsafe {
        let Ok(m) = LoadLibraryExW(w!("uxtheme.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) else { return };
        if let Some(f) = GetProcAddress(m, PCSTR(135 as _)) { std::mem::transmute::<unsafe extern "system" fn() -> isize, unsafe extern "system" fn(i32) -> i32>(f)(2); }
        if let Some(f) = GetProcAddress(m, PCSTR(136 as _)) { f(); }
    }
}
/// Gives the link to the Hush that is already running.
fn hand_over(url: &str) -> bool {
    for _ in 0..30 {
        unsafe {
            if let Ok(h) = FindWindowExW(Some(HWND_MESSAGE), None, w!("HushHub"), None) {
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

/// Test builds print how long starting takes.
#[cfg(feature = "drive")]
static BEGAN: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
fn mark(_what: &str) {
    #[cfg(feature = "drive")]
    if let Some(t) = BEGAN.get() { println!("{_what} after {} ms", t.elapsed().as_millis()) }
}

pub fn main() {
    #[cfg(feature = "drive")]
    let _ = BEGAN.set(Instant::now());
    let url = std::env::args().nth(1).filter(|a| outside(a));
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = SetCurrentProcessExplicitAppUserModelID(&hstr(APP_ID));
        // Tests bring their own data folder and run beside the real one.
        if std::env::var_os("HUSH_DATA").is_none() {
            let one = CreateMutexW(None, false, w!("HushBrowserRuns"));
            if GetLastError() == ERROR_ALREADY_EXISTS && hand_over(url.as_deref().unwrap_or("")) { return }
            std::mem::forget(one);
        }
        let _ = OleInitialize(None);
        dark_menus();
        let me: HINSTANCE = GetModuleHandleW(None).unwrap().into();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(hub_proc), hInstance: me, lpszClassName: w!("HushHub"), ..Default::default() });
        let h = CreateWindowExW(WINDOW_EX_STYLE(0), w!("HushHub"), None, WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(me), None).expect("message window");
        HUB.store(h.0 as isize, Ordering::Relaxed);
    }
    shell::classes();
    // The engine takes the longest to start, so it goes first.
    let _ = std::fs::create_dir_all(crate::store::data_dir());
    shared_env();
    load_rules();
    app::begin();
    let private = crate::store::data_dir().join("private");
    if private.exists() { erase_later(private.clone()) }
    app::started();
    mark("window");
    if let Some(u) = url { open(Some(u)) }
    later(1.0, || {
        look_for_hello();
        std::thread::spawn(update::tidy);
        let me = format!(r"Software\Classes\AppUserModelId\{APP_ID}");
        reg(&me, "DisplayName", if cfg!(feature = "drive") { "Hush Test" } else { "Hush" });
        if let Some(i) = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join("hush.png"))).filter(|i| i.exists()) { reg(&me, "IconUri", &i.display().to_string()) }
    });
    #[cfg(feature = "drive")]
    crate::drive::start();
    let mut m = MSG::default();
    unsafe {
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            if matches!(m.message, WM_KEYDOWN | WM_SYSKEYDOWN) && let Some(w) = shell::win_of(shell::root(m.hwnd)) && pressed(Some(w), m.wParam.0 as u32, m.lParam.0 >> 30 & 1 == 1) { continue }
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
    save_count();
    drop_all_downloads();
    // Pages first, so the engine writes down its cookies and lets go of the private folders.
    for w in app::windows() { w.close_all() }
    unsafe { while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); } }
    SHARED.with(|s| s.take());
    erase(&private, 12);
    crate::update::leaving();
    // Everything is saved. Unloading piece by piece would run the engine's code after it is gone.
    unsafe { let _ = TerminateProcess(GetCurrentProcess(), 0); }
}
