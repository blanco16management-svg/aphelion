//! One web page on Windows (WebView2), and what the engine reports back.
//! Pages start in the background, so everything asked of one before it exists waits in a queue.
use super::menu::{self, Line, Place, What};
use super::shell::{Shell, win_of, window};
use super::{hstr, later, ways};
use crate::app;
use crate::block;
use crate::lookup;
use crate::net;
use crate::pages;
use crate::profile::{Profile, Route};
use crate::socks::Door;
use crate::ui::{self, R};
use crate::win::Win;
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, Interface, PCWSTR, PWSTR, Result, w};

const EXTRA_JS: &str = include_str!("../pages/extra.js");
const DRAG_JS: &str = include_str!("../pages/drag.js");
const PHONE: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_7 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/27.2 Mobile/15E148 Safari/604.1";

fn text(f: impl FnOnce(*mut PWSTR) -> Result<()>) -> String { let mut p = PWSTR::null(); if f(&mut p).is_ok() { take_pwstr(p) } else { String::new() } }
fn flag(f: impl FnOnce(*mut BOOL) -> Result<()>) -> bool { let mut b = BOOL(0); f(&mut b).is_ok() && b.as_bool() }
fn num<T: Default>(f: impl FnOnce(*mut T) -> Result<()>) -> T { let mut n = T::default(); let _ = f(&mut n); n }
/// The answer to a request that is stopped. `fetch` without cors can't see that it says 403, and takes the ad for loaded: sent on to where
/// no request may go, it fails as it does in every other browser. Everything else fails at a 403 already.
pub(crate) fn refusal(env: &ICoreWebView2Environment, a: &ICoreWebView2WebResourceRequestedEventArgs) -> Result<ICoreWebView2WebResourceResponse> {
    let what = num(|p| unsafe { a.ResourceContext(p) });
    let (code, head) = if what == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH || what == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST { (307, w!("Location: data:,")) } else { (403, w!("")) };
    unsafe { env.CreateWebResourceResponse(None, code, w!("Blocked by Aphelion"), head) }
}
/// Through Tor every computer is in Greenwich and likes its pages light. The engine has a switch for the time and doesn't listen to it, and it
/// says what Windows says about dark. So both are said to the page itself, and to everything it opens that runs in a process of its own: that
/// waits until it has heard it.
unsafe fn alike(web: &ICoreWebView2) -> Result<()> {
    unsafe fn tell(web: &ICoreWebView2, to: &windows::core::HSTRING) {
        let Ok(w) = web.cast::<ICoreWebView2_11>() else { return };
        for (what, how) in [
            (w!("Emulation.setTimezoneOverride"), w!(r#"{"timezoneId":"UTC"}"#)),
            (w!("Emulation.setEmulatedMedia"), w!(r#"{"features":[{"name":"prefers-color-scheme","value":"light"}]}"#)),
            (w!("Emulation.setHardwareConcurrencyOverride"), w!(r#"{"hardwareConcurrency":8}"#)),
            (w!("Target.setAutoAttach"), w!(r#"{"autoAttach":true,"waitForDebuggerOnStart":true,"flatten":true}"#)),
            (w!("Runtime.runIfWaitingForDebugger"), w!("{}")),
        ] { let _ = unsafe { w.CallDevToolsProtocolMethodForSession(to, what, how, &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_, _| Ok(())))) }; }
    }
    unsafe {
        web.GetDevToolsProtocolEventReceiver(w!("Target.attachedToTarget"))?.add_DevToolsProtocolEventReceived(&DevToolsProtocolEventReceivedEventHandler::create(Box::new(|me, a| {
            let (Some(me), Some(a)) = (me, a) else { return Ok(()) };
            let said: Value = serde_json::from_str(&text(|p| a.ParameterObjectAsJson(p))).unwrap_or_default();
            if let Some(id) = said["sessionId"].as_str() { tell(&me, &hstr(id)) }
            Ok(())
        })), &mut 0)?;
        tell(web, &hstr(""));
    }
    Ok(())
}
/// The engine writes aphelion://newtab as aphelion://newtab/.
fn tidy(u: String) -> String { if u.starts_with("aphelion://") { u.replacen("/#", "#", 1).trim_end_matches('/').to_string() } else { u } }
/// Which process shows the page with this number.
unsafe fn engine_of(all: &ICoreWebView2ProcessExtendedInfoCollection, page: u32) -> Option<u32> {
    unsafe {
        for i in 0..num(|p| all.Count(p)) {
            let Ok(one) = all.GetValueAtIndex(i) else { continue };
            // Only these show pages.
            if !one.ProcessInfo().is_ok_and(|q| num::<COREWEBVIEW2_PROCESS_KIND>(|p| q.Kind(p)) == COREWEBVIEW2_PROCESS_KIND_RENDERER) { continue }
            // The engine walks through the list without holding on to it. Let go of too early, and the next step stops the whole app.
            let Ok(list) = one.AssociatedFrameInfos() else { continue };
            let Ok(frames) = list.GetIterator() else { continue };
            while flag(|p| frames.HasCurrent(p)) {
                if frames.GetCurrent().and_then(|f| f.cast::<ICoreWebView2FrameInfo2>()).is_ok_and(|f| num::<u32>(|p| f.FrameId(p)) == page) { return one.ProcessInfo().ok().map(|i| num::<i32>(|p| i.ProcessId(p)) as u32) }
                if !flag(|p| frames.MoveNext(p)) { break }
            }
        }
        None
    }
}
/// What the process has for itself. Older versions of Windows 10 don't know that number, and give how much it asked for.
fn weight(process: u32) -> Option<u64> {
    use windows::Win32::System::{ProcessStatus::*, Threading::*};
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process).ok()?;
        let mut m = PROCESS_MEMORY_COUNTERS_EX2::default();
        let mut ask = |size: usize| K32GetProcessMemoryInfo(p, (&raw mut m).cast(), size as u32).as_bool();
        let ok = ask(size_of::<PROCESS_MEMORY_COUNTERS_EX2>()) || ask(size_of::<PROCESS_MEMORY_COUNTERS_EX>());
        let _ = CloseHandle(p);
        ok.then_some(if m.PrivateWorkingSetSize > 0 { m.PrivateWorkingSetSize } else { m.PrivateUsage } as u64)
    }
}
fn host(u: &str) -> String { url::Url::parse(u).ok().and_then(|u| u.host_str().map(|h| h.trim_start_matches("www.").to_string())).unwrap_or_default() }

// ── the engine's own process and data folder ──

type Made = Box<dyn FnOnce(&ICoreWebView2Environment)>;
/// One data folder with its own engine process: one for each profile, and one for every private window, kept in memory and
/// in a folder that goes away with it.
pub struct Env { made: RefCell<Option<ICoreWebView2Environment>>, wait: RefCell<Vec<Made>>, dir: PathBuf, private: bool, pub route: Route, door: RefCell<Option<Door>>, port: u16,
    /// Whether its extensions are in: 0 not yet, 1 on their way, 2 done. Until then its pages wait.
    pub fitted: Cell<u8>, pub behind: RefCell<Vec<Box<dyn FnOnce()>>> }
/// The same folder is still in use by the engine that went another way. It lets go in a moment.
fn busy(e: &windows::core::Error) -> bool { e.code() == ERROR_INVALID_STATE.to_hresult() }
const TRIES: u32 = 60;
impl Env {
    pub fn new(dir: PathBuf, private: bool, route: Route, door: Option<Door>) -> Rc<Env> {
        // Without a door nothing gets out at all; the network you are on is never used instead. Nobody listens at 1.
        let port = door.as_ref().map_or(1, |d| d.port);
        let e = Rc::new(Env { made: RefCell::default(), wait: RefCell::default(), dir, private, route, door: RefCell::new(door), port, fitted: Cell::new(0), behind: RefCell::default() });
        let mut args = String::new();
        if route != Route::Normal {
            // Everything goes through the door, names included. Nothing may connect or look up a name by itself.
            args = format!("--proxy-server=socks5://127.0.0.1:{port} --proxy-bypass-list=<-loopback> --host-resolver-rules=\"MAP * ~NOTFOUND , EXCLUDE 127.0.0.1\" --disable-quic --disable-background-networking --disable-component-update --dns-prefetch-disable");
        }
        // Two fingers to the side move the page itself (pages/drag.js). The engine would draw an arrow for the same thing.
        // Only the last list of these counts, so there is one. The headers that describe this computer stay out of Tor.
        args += " --disable-features=TouchpadOverscrollHistoryNavigation";
        if route == Route::Tor { args += ",UserAgentClientHint,WebGPUService" }
        // A test can try out more of these.
        if cfg!(feature = "drive") && let Ok(a) = std::env::var("APHELION_ARGS") { args += &a }
        if route == Route::Tor { args += " --force-webrtc-ip-handling-policy=disable_non_proxied_udp --webrtc-ip-handling-policy=disable_non_proxied_udp";
            // Every computer draws without its own graphics chip, also in scripts that run in the background where
            // cloak.js doesn't come: no 3D for the page alone isn't enough, a drawing nobody sees still gets it from the chip. And scripts aren't turned into programs of their own, which is where most break-ins begin.
            args += " --disable-3d-apis --disable-gpu --disable-software-rasterizer --js-flags=--disable-optimizing-compilers --disable-speech-api --disable-speech-synthesis-api --no-pings --disable-domain-reliability";
        }
        if cfg!(feature = "drive") { args += " --autoplay-policy=no-user-gesture-required --mute-audio" }
        e.start(args, 0);
        e
    }
    /// Where Aphelion's own small downloads go through. None: straight out.
    pub fn port(&self) -> Option<u16> { (self.route != Route::Normal).then_some(self.port) }
    /// Extensions stay out of private windows and of everything that goes through Tor.
    pub fn takes_exts(&self) -> bool { !self.private && self.route != Route::Tor }
    /// The name it has where it goes in.
    pub fn who(&self) -> String { self.door.borrow().as_ref().map(|d| d.name.clone()).unwrap_or_default() }
    /// Closes the way out, also for pages that still run.
    pub fn cut(&self) { self.door.take(); }
    fn start(self: &Rc<Self>, args: String, tries: u32) {
        let me = Rc::downgrade(self);
        let again = { let args = args.clone(); move |e: windows::core::Error| {
            if !busy(&e) || tries >= TRIES { return missing(&e) }
            later(0.25, move || if let Some(me) = me.upgrade() { me.start(args, tries + 1) });
        } };
        let (again, other) = { let f = Rc::new(Cell::new(Some(again))); (f.clone(), f) };
        if let Err(e) = self.ask(&args, move |e| if let Some(f) = again.take() { f(e) }) { if let Some(f) = other.take() { f(e) } }
    }
    fn ask(self: &Rc<Self>, args: &str, failed: impl FnOnce(windows::core::Error) + 'static) -> Result<()> {
        unsafe {
            let o = CoreWebView2EnvironmentOptions::default();
            o.set_additional_browser_arguments(args.to_string());
            o.set_are_browser_extensions_enabled(self.takes_exts());
            if self.route == Route::Tor { o.set_language("en-US".into()) }
            let own = CoreWebView2CustomSchemeRegistration::new("aphelion".into());
            own.set_treat_as_secure(true);
            own.set_has_authority_component(true);
            o.set_scheme_registrations(vec![Some(own.into())]);
            let o: ICoreWebView2EnvironmentOptions = o.into();
            let me = Rc::downgrade(self);
            CreateCoreWebView2EnvironmentWithOptions(PCWSTR::null(), &hstr(&self.dir.display().to_string()), &o, &CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |r, env| {
                if let Err(e) = r { failed(e); return Ok(()) }
                if let (Some(me), Some(env)) = (me.upgrade(), env) {
                    *me.made.borrow_mut() = Some(env.clone());
                    super::engine_is(text(|p| env.BrowserVersionString(p)));
                    super::mark("engine");
                    for f in me.wait.take() { f(&env) }
                }
                Ok(())
            })))
        }
    }
    fn with(&self, f: impl FnOnce(&ICoreWebView2Environment) + 'static) {
        let e = self.made.borrow().clone();
        match e { Some(e) => f(&e), None => self.wait.borrow_mut().push(Box::new(f)) }
    }
}
impl Drop for Env {
    fn drop(&mut self) {
        self.made.take();
        if self.private { super::erase_later(self.dir.clone()) }
    }
}
fn missing(e: &windows::core::Error) {
    thread_local!(static SAID: Cell<bool> = const { Cell::new(false) });
    eprintln!("aphelion: web engine: {e}");
    if SAID.with(|s| s.replace(true)) { return }
    later(0.2, || if let Some(w) = super::key_win() {
        if w.shell.ask("Aphelion needs Microsoft Edge WebView2", "It shows the web pages, and it is part of Windows 11. On this computer it’s missing or too old. It is free, from Microsoft.", "Get it") { super::open_outside("https://go.microsoft.com/fwlink/p/?LinkId=2124703") }
    });
}

// ── a page ──

/// WebView2 keeps a sleeping page itself, so there is never anything to hand over.
pub struct Saved;
#[derive(Clone)]
struct Live { ctl: ICoreWebView2Controller, web: ICoreWebView2, env: ICoreWebView2Environment }
type Todo = Box<dyn FnOnce(&Live)>;
type Spot = (R, f64);
// Closed pages that still have their engine.
thread_local!(static LEAVING: RefCell<Vec<(Live, View)>> = RefCell::default());
/// Ends this one now, or all of them.
pub fn leave(v: Option<&View>) {
    while let Some((l, v)) = LEAVING.with_borrow_mut(|a| a.iter().position(|x| v.is_none_or(|v| x.1.same(v))).map(|i| a.remove(i))) {
        took!("engine closed");
        unsafe { let _ = l.ctl.Close(); }
        drop(v);
    }
}
// An empty page, for your next new tab. An engine needs a moment to start, and this way that moment is over before you ask.
thread_local! {
    static SPARE: RefCell<Option<View>> = RefCell::default();
    static ASKED: Cell<u32> = const { Cell::new(0) };
    /// Off only in a test, to see what it is worth.
    pub static KEEPS: Cell<bool> = const { Cell::new(true) };
    /// On only in a test: the old way, also while you type.
    pub static HASTY: Cell<bool> = const { Cell::new(false) };
}
/// Nothing is kept ready any more, in this window or in any: it closes, or its engine has to go.
pub fn no_spare(main: Option<HWND>) {
    let Some(v) = SPARE.with_borrow_mut(|s| s.take_if(|v| main.is_none_or(|m| v.belongs(m)))) else { return };
    v.end();
    leave(Some(&v));
}
/// The one kept ready, for what every page has to hear.
pub fn spare() -> Option<View> { SPARE.with_borrow(Clone::clone) }
/// Once it is quiet again. Only in Everyday, where new tabs start, and only beside a page that has this engine running anyway.
fn soon(main: HWND) {
    let n = ASKED.get() + 1;
    ASKED.set(n);
    later(1.2, move || {
        if ASKED.get() != n || !KEEPS.get() || super::cramped() { return }
        let Some(w) = win_of(main).filter(|w| !w.private) else { return };
        if spare().is_some_and(|v| v.belongs(main)) { return }
        let views: Vec<View> = w.tabs.borrow().iter().filter_map(|t| t.view.borrow().clone()).filter(|v| v.0.profile == 0).collect();
        if views.is_empty() { return }
        // What you are waiting for comes first.
        if views.iter().any(|v| v.0.born.get().is_some()) { return soon(main) }
        // The engine holds this window up for a moment when it makes one, and in the middle of a word you would feel that.
        if super::idle() < 0.7 && !HASTY.get() { return soon(main) }
        no_spare(None);
        let v = View::build(&w.shell, false, 0, ways::env(0), None);
        SPARE.set(Some(v));
    });
}
/// Where a page is in its window, in pixels.
#[derive(Clone, Copy, PartialEq)]
struct Put { x: i32, y: i32, w: i32, h: i32, round: i32 }
pub struct Inner {
    slot: HWND,
    /// What the engine heard last about that. `Some(None)`: out of sight.
    told: Cell<Option<Option<Put>>>,
    /// The outline and the size it has, also while it is out of sight, and whether the window went somewhere else since.
    outline: Cell<Option<(i32, i32, i32)>>,
    bounds: Cell<Option<(i32, i32)>>,
    stale: Cell<bool>,
    /// Another page just came to lie on top of it.
    under: Cell<bool>,
    /// Where it comes from, when it is about to glide in: left, -1, or right, 1. And which glide this is.
    aside: Cell<f64>,
    glide: Cell<u32>,
    /// When somebody asked for it, until something of the page is there.
    born: Cell<Option<std::time::Instant>>,
    /// The window it is in. A tab can be moved to another one.
    main: Cell<HWND>,
    private: bool,
    /// A website opened it, and can go on sending it places.
    by_page: bool,
    live: RefCell<Option<Live>>,
    queue: RefCell<Vec<Todo>>,
    closed: Cell<bool>,
    url: RefCell<String>,
    /// Where the page is heading, and an address Aphelion itself asked for.
    heading: RefCell<String>,
    asked: RefCell<String>,
    can: Cell<(bool, bool)>,
    zoom: Cell<f64>,
    agent: Cell<bool>,
    phone: Cell<bool>,
    recording: Cell<bool>,
    /// Blocking is off for this site.
    open: Cell<bool>,
    /// What a page asks for goes past the blocker. See `look_at`.
    looks: Cell<bool>,
    /// The page just became a download, so its failed navigation isn't an error.
    download: Cell<bool>,
    /// The names that stay on screen, for each page and frame that asked what to hide.
    spared: RefCell<std::collections::HashMap<String, HashSet<String>>>,
    scripts: RefCell<Vec<String>>,
    round: Cell<u32>,
    /// The newest page load the engine started.
    nav: Cell<u64>,
    at: Cell<Option<Spot>>,
    profile: u32,
    /// Asked for your own network since the page was opened.
    wants_home: Cell<bool>,
    /// The privacy signal as the page scripts have it now.
    signal: RefCell<String>,
    /// Whether requests of this page carry it.
    send: Cell<bool>,
    /// How often Aphelion itself gave this page the keys and the engine hasn't said so yet, and when it last did.
    led: Cell<Option<(u32, std::time::Instant)>>,
    /// The last address without its tracking codes. A site that puts them back is left alone.
    cleaned: RefCell<String>,
    /// The address without a secure connection that was opened with one instead, and when.
    plain: RefCell<Option<(String, std::time::Instant)>>,
    /// The address whose page only says that it has no secure connection. Nothing is sent there.
    warn: RefCell<String>,
    /// The device on your own network that the page here asks about.
    own: RefCell<Option<String>>,
    /// The site that Focus keeps closed, while its page says so.
    shut: RefCell<String>,
    /// Stopped requests that weren't handed over yet, and every address where something was.
    stops: RefCell<Vec<String>>,
    stopped: RefCell<HashSet<String>>,
    /// The last link that was for another app. The engine says about each of those that it failed.
    away: Cell<u64>,
    /// The last failed page that has its words from Aphelion.
    answered: Cell<u64>,
    /// The game for when there is no internet stands here, and: the next reload is one that Aphelion asked for.
    game: Cell<bool>, again: Cell<bool>,
    env: Rc<Env>,
}
impl Drop for Inner { fn drop(&mut self) { unsafe { let _ = DestroyWindow(self.slot); } } }
#[derive(Clone)]
pub struct View(Rc<Inner>);
/// A page asked for a new window and waits for it.
pub struct Popup { args: ICoreWebView2NewWindowRequestedEventArgs, wait: ICoreWebView2Deferral, env: Rc<Env> }

/// Listens to one engine event. The page is only held weakly, so closed ones go away.
macro_rules! on {
    ($me:expr, $from:expr, $add:ident, $handler:ident, |$v:ident, $a:ident| $do:block) => {{
        let me = Rc::downgrade(&$me.0);
        let mut token = 0;
        $from.$add(&$handler::create(Box::new(move |_, args| { if let (Some($v), Some($a)) = (me.upgrade().map(View), args) { $do } Ok(()) })), &mut token)?;
    }};
    ($me:expr, $from:expr, $add:ident, $handler:ident, |$v:ident| $do:block) => {{
        let me = Rc::downgrade(&$me.0);
        let mut token = 0;
        $from.$add(&$handler::create(Box::new(move |_, _| { if let Some($v) = me.upgrade().map(View) { $do } Ok(()) })), &mut token)?;
    }};
}

impl View {
    /// A new window belongs to the page that opened it, so it runs in the same engine.
    pub fn make(shell: &Shell, _tor: bool, profile: &Profile, popup: Option<Popup>) -> View {
        let env = popup.as_ref().map(|p| p.env.clone()).or_else(|| shell.env.borrow().clone()).unwrap_or_else(|| ways::env(profile.id));
        if !shell.private { soon(shell.hwnd) }
        if popup.is_none() && !shell.private && let Some(v) = SPARE.with_borrow_mut(|s| s.take_if(|v| v.belongs(shell.hwnd) && v.0.profile == profile.id && v.runs_in(&env))) {
            v.0.born.set(Some(std::time::Instant::now()));
            if v.0.live.borrow().is_some() { since!("engine ready", v.0.born.get().unwrap()); }
            return v;
        }
        View::build(shell, shell.private, profile.id, env, popup)
    }
    /// One nobody sees, for work in a profile without an open page.
    pub fn unseen(shell: &Shell, profile: u32) -> View { View::build(shell, false, profile, ways::env(profile), None) }
    fn build(shell: &Shell, private: bool, profile: u32, env: Rc<Env>, popup: Option<Popup>) -> View {
        took!("page made");
        let slot = window(w!("AphelionSlot"), "", WS_CHILD | WS_CLIPCHILDREN | WS_CLIPSIBLINGS, WINDOW_EX_STYLE(0), Some(shell.stage));
        let v = View(Rc::new(Inner {
            slot, told: Cell::new(None), outline: Cell::new(None), bounds: Cell::new(None), stale: Cell::new(false), under: Cell::new(false), aside: Cell::new(0.0), glide: Cell::new(0), born: Cell::new(Some(std::time::Instant::now())), main: Cell::new(shell.hwnd), private, by_page: popup.is_some(), live: RefCell::default(), queue: RefCell::default(), closed: Cell::new(false), url: RefCell::default(), heading: RefCell::default(), asked: RefCell::default(), can: Cell::default(), zoom: Cell::new(1.0),
            agent: Cell::new(false), phone: Cell::new(false), recording: Cell::new(false), open: Cell::new(false), looks: Cell::new(false), download: Cell::new(false), spared: RefCell::default(), scripts: RefCell::default(), round: Cell::new(0), nav: Cell::new(0), at: Cell::new(None),
            profile, wants_home: Cell::new(false), signal: RefCell::default(), send: Cell::new(false), led: Cell::new(None), cleaned: RefCell::default(), plain: RefCell::default(), warn: RefCell::default(), own: RefCell::default(), shut: RefCell::default(), stops: RefCell::default(), stopped: RefCell::default(), away: Cell::new(0), answered: Cell::new(u64::MAX), game: Cell::new(false), again: Cell::new(false), env: env.clone(),
        }));
        let me = Rc::downgrade(&v.0);
        env.with(move |env| if let Some(v) = me.upgrade().map(View) { if let Err(e) = v.create(env, popup, 0) { missing(&e) } });
        v
    }
    fn create(&self, env: &ICoreWebView2Environment, popup: Option<Popup>, tries: u32) -> Result<()> {
        unsafe {
            let e10: ICoreWebView2Environment10 = env.cast()?;
            let o = e10.CreateCoreWebView2ControllerOptions()?;
            o.SetIsInPrivateModeEnabled(self.0.private)?;
            let (me, env) = (Rc::downgrade(&self.0), env.clone());
            e10.CreateCoreWebView2ControllerWithOptions(self.0.slot, &o, &CreateCoreWebView2ControllerCompletedHandler::create(Box::new(move |r, ctl| {
                let (v, ctl) = match (r, me.upgrade().map(View), ctl) {
                    (Err(_), Some(v), _) if v.0.closed.get() => return Ok(()),
                    // The engine of the old way is still leaving. It never lends its own connections: other settings are refused.
                    (Err(e), Some(_), _) if busy(&e) && popup.is_none() && tries < TRIES => {
                        later(0.25, move || if let Some(v) = me.upgrade().map(View).filter(|v| !v.0.closed.get()) { if let Err(e) = v.create(&env, None, tries + 1) { missing(&e) } });
                        return Ok(());
                    }
                    (Err(e), Some(v), _) => {
                        eprintln!("aphelion: page: {e}");
                        if busy(&e) && let Some(w) = v.win() { w.shell.tell("Start Aphelion again", "The new connection is used once Aphelion has started again.") }
                        return Ok(());
                    }
                    (_, Some(v), Some(c)) if !v.0.closed.get() => (v, c),
                    (_, _, c) => { if let Some(c) = c { let _ = c.Close(); } return Ok(()) }
                };
                took!("page set up");
                let web = ctl.CoreWebView2()?;
                let live = Live { web: web.clone(), ctl, env };
                if let Err(e) = v.wire(&live) { eprintln!("aphelion: page setup: {e}") }
                // Scripts first: nothing may load without them.
                let me = Rc::downgrade(&v.0);
                let start = move || {
                    let Some(v) = me.upgrade().map(View).filter(|v| !v.0.closed.get()) else { return };
                    if let Some(p) = popup { let _ = p.args.SetNewWindow(&live.web); let _ = p.wait.Complete(); }
                    *v.0.live.borrow_mut() = Some(live.clone());
                    v.0.told.set(None);
                    v.0.bounds.set(None);
                    v.settle();
                    if let Some(_t) = v.0.born.get() { since!("engine ready", _t); }
                    for f in v.0.queue.take() { f(&live) }
                };
                let (own, web, id) = (v.0.env.clone(), web.clone(), v.0.profile);
                v.add_scripts(&web.clone(), move || super::ext::before(&own, &web, id, start));
                Ok(())
            })))
        }
    }
    pub fn win(&self) -> Option<Rc<Win>> { win_of(self.0.main.get()) }
    pub fn engine(&self) -> &Rc<Env> { &self.0.env }
    pub fn profile(&self) -> u32 { self.0.profile }
    pub fn with_web(&self, f: impl FnOnce(&ICoreWebView2) + 'static) { self.when(move |l| f(&l.web)) }
    pub fn spot(&self) -> Option<R> { self.0.at.get().map(|a| a.0) }
    /// In front of the pages.
    pub fn rise(&self) { unsafe { let _ = SetWindowPos(self.0.slot, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); } }
    /// Runs in every page it shows, before anything of the page itself. Load the first one in `then`: a page that starts before the engine
    /// has answered doesn't get it.
    pub fn first(&self, js: &str, then: impl FnOnce() + 'static) {
        let (js, then) = (hstr(js), Rc::new(Cell::new(Some(then))));
        self.when(move |l| unsafe {
            let after = then.clone();
            let sent = l.web.AddScriptToExecuteOnDocumentCreated(&js, &AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(move |_, _| { if let Some(f) = then.take() { f() } Ok(()) })));
            if sent.is_err() && let Some(f) = after.take() { f() }
        })
    }
    /// You clicked somewhere else.
    pub fn on_leave(&self, f: impl Fn() + 'static) { self.when(move |l| unsafe { let _ = l.ctl.add_LostFocus(&FocusChangedEventHandler::create(Box::new(move |_, _| { f(); Ok(()) })), &mut 0); }) }
    pub fn tor(&self) -> bool { self.0.env.route == Route::Tor }
    /// The name this page's window or profile has in Tor. Nothing: it doesn't go there.
    pub fn who(&self) -> Option<String> { self.tor().then(|| self.0.env.who()) }
    pub fn runs_in(&self, e: &Rc<Env>) -> bool { Rc::ptr_eq(&self.0.env, e) }
    fn when(&self, f: impl FnOnce(&Live) + 'static) {
        let l = self.0.live.borrow().clone();
        match l { Some(l) => f(&l), None => if !self.0.closed.get() { self.0.queue.borrow_mut().push(Box::new(f)) } }
    }

    fn wire(&self, l: &Live) -> Result<()> {
        unsafe {
            let web = &l.web;
            let s = web.Settings()?;
            s.SetAreHostObjectsAllowed(false)?;
            s.SetIsBuiltInErrorPageEnabled(false)?;
            if let Ok(s) = s.cast::<ICoreWebView2Settings3>() { s.SetAreBrowserAcceleratorKeysEnabled(false)? }
            if let Ok(s) = s.cast::<ICoreWebView2Settings4>() { s.SetIsPasswordAutosaveEnabled(false)?; s.SetIsGeneralAutofillEnabled(false)? }
            // Microsoft's warning for dangerous sites sends addresses to Microsoft. Never from a private window or through Tor.
            if let Ok(s) = s.cast::<ICoreWebView2Settings8>() { s.SetIsReputationCheckingRequired(!self.0.private && !self.tor())? }
            if self.tor() { alike(web)? }
            if let Ok(p) = web.cast::<ICoreWebView2_13>().and_then(|w| w.Profile()) { p.SetPreferredColorScheme(if self.tor() { COREWEBVIEW2_PREFERRED_COLOR_SCHEME_LIGHT } else { COREWEBVIEW2_PREFERRED_COLOR_SCHEME_DARK })? }
            if self.0.private { if let Ok(p) = web.cast::<ICoreWebView2_13>().and_then(|w| w.Profile()).and_then(|p| p.cast::<ICoreWebView2Profile3>()) { let _ = p.SetPreferredTrackingPreventionLevel(COREWEBVIEW2_TRACKING_PREVENTION_LEVEL_STRICT); } }
            if crate::silent() { web.cast::<ICoreWebView2_8>()?.SetIsMuted(true)? }

            on!(self, web, add_NavigationStarting, NavigationStartingEventHandler, |v, a| { v.starting(&a) });
            if let Ok(w) = web.cast::<ICoreWebView2_18>() { on!(self, w, add_LaunchingExternalUriScheme, LaunchingExternalUriSchemeEventHandler, |v, a| { a.SetCancel(true)?; v.leaving(&a) }); }
            on!(self, web, add_FrameNavigationStarting, NavigationStartingEventHandler, |_v, a| { let u = text(|p| a.Uri(p)); if u.starts_with("aphelion:") || u.starts_with("file:") { a.SetCancel(true)? } });
            on!(self, web, add_SourceChanged, SourceChangedEventHandler, |v| { v.moved_to() });
            on!(self, web, add_HistoryChanged, HistoryChangedEventHandler, |v| { v.moved_to() });
            on!(self, web, add_ContentLoading, ContentLoadingEventHandler, |v| {
                v.0.recording.set(false);
                if let Some(_t) = v.0.born.take() { since!("page there", _t); }
                if let Some(w) = v.win() { w.on_commit(&v); w.on_loading(&v, true, 0.55) }
            });
            on!(self, web.cast::<ICoreWebView2_2>()?, add_DOMContentLoaded, DOMContentLoadedEventHandler, |v| { if let Some(w) = v.win() { w.on_loading(&v, true, 0.8) } });
            on!(self, web, add_NavigationCompleted, NavigationCompletedEventHandler, |v, a| { v.completed(&a) });
            on!(self, web, add_DocumentTitleChanged, DocumentTitleChangedEventHandler, |v| {
                let t = v.0.live.borrow().as_ref().map(|l| text(|p| l.web.DocumentTitle(p))).unwrap_or_default();
                // Until a page has a title the engine offers its address.
                let u = v.0.url.borrow().clone();
                let t = if !t.is_empty() && u.contains(t.trim_end_matches('/')) && !t.contains(' ') { String::new() } else { t };
                if let Some(w) = v.win() { w.on_title(&v, t) }
            });
            on!(self, web.cast::<ICoreWebView2_8>()?, add_IsDocumentPlayingAudioChanged, IsDocumentPlayingAudioChangedEventHandler, |v| {
                let on = v.0.live.borrow().as_ref().and_then(|l| l.web.cast::<ICoreWebView2_8>().ok()).is_some_and(|w| flag(|p| w.IsDocumentPlayingAudio(p)));
                if let Some(w) = v.win() { w.on_noise(&v, on) }
            });
            on!(self, web, add_WebMessageReceived, WebMessageReceivedEventHandler, |v, a| { v.received(&a, None) });
            on!(self, web.cast::<ICoreWebView2_4>()?, add_FrameCreated, FrameCreatedEventHandler, |v, a| {
                if let Ok(f) = a.Frame().and_then(|f| f.cast::<ICoreWebView2Frame2>()) {
                    let me = Rc::downgrade(&v.0);
                    f.add_WebMessageReceived(&FrameWebMessageReceivedEventHandler::create(Box::new(move |f, a| { if let (Some(v), Some(a)) = (me.upgrade().map(View), a) { v.received(&a, f.and_then(|f| f.cast().ok())) } Ok(()) })), &mut 0)?;
                }
            });
            on!(self, web, add_NewWindowRequested, NewWindowRequestedEventHandler, |v, a| { v.opened(a)? });
            #[cfg(feature = "drive")]
            {
                let me = Rc::downgrade(&self.0);
                let mut token = 0;
                web.add_NewWindowRequested(&NewWindowRequestedEventHandler::create(Box::new(move |_, a| { if me.upgrade().is_none() { println!("asks for a window, but nobody is there: {}", a.map(|a| text(|p| a.Uri(p))).unwrap_or_default()) } Ok(()) })), &mut token)?;
            }
            on!(self, web, add_WindowCloseRequested, WindowCloseRequestedEventHandler, |v| {
                later(0.0, move || if !super::ext::closes_itself(&v) && let Some(w) = v.win() { if let Some(t) = w.tab_of(&v) { w.closes_itself(t.id) } });
            });
            on!(self, web, add_PermissionRequested, PermissionRequestedEventHandler, |v, a| { v.permission(a)? });
            if let Ok(web) = web.cast::<ICoreWebView2_11>() { on!(self, web, add_ContextMenuRequested, ContextMenuRequestedEventHandler, |v, a| { v.menu(&a)? }); }
            on!(self, web, add_ContainsFullScreenElementChanged, ContainsFullScreenElementChangedEventHandler, |v| {
                let on = v.0.live.borrow().as_ref().is_some_and(|l| flag(|p| l.web.ContainsFullScreenElement(p)));
                later(0.0, move || if let Some(w) = v.win() { w.shell.fullscreen(on) });
            });
            on!(self, web.cast::<ICoreWebView2_4>()?, add_DownloadStarting, DownloadStartingEventHandler, |v, a| { v.downloads(a)? });
            on!(self, web, add_ProcessFailed, ProcessFailedEventHandler, |v, a| {
                let kind = num(|p| a.ProcessFailedKind(p));
                // Not from inside this call: the page may go away with it.
                let me = v.clone();
                if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED { later(0.0, move || if let Some(w) = me.win().filter(|_| !me.0.closed.get()) { w.on_died(&me) }) }
                else if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE { later(0.0, move || if let Some(w) = me.win().filter(|_| !me.0.closed.get()) { w.on_stuck(&me) }) }
                if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED && !v.0.closed.get() { later(0.1, move || if let Some(w) = v.win() { ways::revive(&w, &v) }) }
            });
            // A page of Aphelion's own says it, and only about your own devices is there a way on.
            if let Ok(web) = web.cast::<ICoreWebView2_14>() {
                on!(self, web, add_ServerCertificateErrorDetected, ServerCertificateErrorDetectedEventHandler, |v, a| {
                    let ok = app::trusted(&text(|p| a.RequestUri(p)), v.0.private);
                    a.SetAction(if ok { COREWEBVIEW2_SERVER_CERTIFICATE_ERROR_ACTION_ALWAYS_ALLOW } else { COREWEBVIEW2_SERVER_CERTIFICATE_ERROR_ACTION_DEFAULT })?
                });
            }
            on!(self, web, add_WebResourceRequested, WebResourceRequestedEventHandler, |v, a| { v.requested(&a)? });
            let w22: ICoreWebView2_22 = web.cast()?;
            w22.AddWebResourceRequestedFilterWithRequestSourceKinds(w!("aphelion://*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL, COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL)?;
            // The kinds ads and trackers come as. Everything else skips the check and loads at full speed.
            if !off!("asks") { self.0.looks.set(false); self.look_at(&w22, true); w22.AddWebResourceRequestedFilterWithRequestSourceKinds(w!("http*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT, COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL)?; }
            // And every kind of request to your own network. These are only looked at; `requested` decides.
            for p in ["localhost", "*.localhost", "*.local", "*.lan", "*.home", "*.internal", "*.home.arpa", "0.*", "10.*", "127.*", "169.254.*", "172.*", "192.168.*", "100.*", "[*"] {
                w22.AddWebResourceRequestedFilterWithRequestSourceKinds(&hstr(&format!("http*://{p}{}", if p.ends_with('*') { "" } else { "*" })), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL, COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL)?;
            }
            if let Ok(f) = web.cast::<ICoreWebView2_28>().and_then(|w| w.Find()) {
                on!(self, f, add_MatchCountChanged, FindMatchCountChangedEventHandler, |v| { v.counted() });
                on!(self, f, add_ActiveMatchIndexChanged, FindActiveMatchIndexChangedEventHandler, |v| { v.counted() });
            }
            // The engine says it a moment later, also when it was Aphelion that did it. That is no click: with two pages side by side each
            // of them would call the other one back, without end.
            on!(self, l.ctl, add_GotFocus, FocusChangedEventHandler, |v| { let own = v.was_led(); later(0.0, move || if let Some(w) = v.win() { if own { w.page_has_keys() } else { w.page_clicked(&v) } }) });
            // With Ctrl and the wheel the engine zooms by itself, and forgets it with the next page. So it is told once more, as if by a key.
            on!(self, l.ctl, add_ZoomFactorChanged, ZoomFactorChangedEventHandler, |v| {
                let z: f64 = v.0.live.borrow().as_ref().map_or(0.0, |l| num(|p| l.ctl.ZoomFactor(p)));
                if z > 0.0 && (z - v.0.zoom.get()).abs() > 0.005 { later(0.0, move || if let Some(w) = v.win().filter(|_| !v.0.closed.get()) { v.set_zoom(z); if let Some(t) = w.tab_of(&v) { w.keep_zoom(&t, z) } }) }
            });
            on!(self, l.ctl, add_AcceleratorKeyPressed, AcceleratorKeyPressedEventHandler, |v, a| {
                let kind = num(|p| a.KeyEventKind(p));
                if kind == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN || kind == COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN {
                    let again = num(|p| a.KeyEventLParam(p)) >> 30 & 1 == 1;
                    if super::pressed(v.win(), num(|p| a.VirtualKey(p)), again) { a.SetHandled(true)? }
                }
            });
            Ok(())
        }
    }

    // ── scripts ──

    fn add_scripts(&self, web: &ICoreWebView2, done: impl FnOnce() + 'static) {
        took!("scripts");
        let n = self.0.round.get() + 1;
        self.0.round.set(n);
        let signal = signal_js();
        // Another one for every private window. Its engine leaves with it, so the number does too.
        let mut prints = if self.tor() || self.0.private && app::pref_on("private_prints") { pages::prints_js(&format!("{}{:p}", crate::tor::token(), Rc::as_ptr(&self.0.env)), self.tor()) } else { String::new() };
        // Through Tor that goes for the pages where you sign in as well.
        let always = if self.tor() { std::mem::take(&mut prints) } else { String::new() };
        // Where you sign in nothing is added but the offer to save the password.
        let mut js = format!("{always}\n;if({door}){{{}\n}}else{{{}\n}}\n;{}\n;{}\n;if(!{door}){{{}\n;{signal}\n;{prints}\n}}", pages::login_js(self.0.private), pages::own_js(self.0.private), pages::page_js(self.tor(), self.0.private), if self.0.env.route == Route::Lookups { lookup::GUARD_JS } else { "" }, EXTRA_JS.replace("%POST%", super::POST_JS) + ";" + &DRAG_JS.replace("%POST%", super::POST_JS), door = net::door_js());
        took!("scripts sent");
        *self.0.signal.borrow_mut() = signal;
        if self.0.agent.get() { js += &format!("\n;if(top===window){{{}}}", pages::agent_js()) }
        // An extension's own pages are left as they are.
        let js = format!("if(location.protocol!=='chrome-extension:'){{{js}\n}}");
        unsafe {
            for id in self.0.scripts.take() { let _ = web.RemoveScriptToExecuteOnDocumentCreated(&hstr(&id)); }
            let (me, w2, done) = (Rc::downgrade(&self.0), web.clone(), Rc::new(Cell::new(Some(done))));
            let after = done.clone();
            let sent = web.AddScriptToExecuteOnDocumentCreated(&hstr(&js), &AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(move |_, id| {
                if let Some(v) = me.upgrade() { if v.round.get() == n { v.scripts.borrow_mut().push(id) } else { let _ = w2.RemoveScriptToExecuteOnDocumentCreated(&hstr(&id)); } }
                if let Some(f) = done.take() { f() }
                Ok(())
            })));
            if sent.is_err() { if let Some(f) = after.take() { f() } }
        }
    }
    pub fn scripts(&self) { let v = self.clone(); self.when(move |l| v.add_scripts(&l.web, || {})) }
    /// The developer tools' helper. Only in pages being inspected.
    pub fn agent(&self, on: bool) {
        if self.0.agent.replace(on) == on { return }
        self.scripts();
        if on { self.run(&pages::agent_js(), false) } else { self.run("window.__apheliondev&&__apheliondev({c:'off'})", false) }
    }
    /// Everything `site` and what belongs to it saved with this profile.
    pub fn forget_site(&self, site: &str, done: impl FnOnce() + 'static) {
        let (site, url) = (site.to_string(), self.url());
        let origin = url::Url::parse(&url).map(|u| u.origin().ascii_serialization()).unwrap_or_default();
        self.when(move |l| unsafe {
            let Ok(m) = l.web.cast::<ICoreWebView2_2>().and_then(|w| w.CookieManager()) else { return };
            let (m2, web) = (m.clone(), l.web.clone());
            // Without an address it lists all of them, so the ones of other names under this site are there too.
            let _ = m.GetCookies(w!(""), &GetCookiesCompletedHandler::create(Box::new(move |_, list| {
                if let Some(list) = list {
                    for c in (0..num(|p| list.Count(p))).filter_map(|i| list.GetValueAtIndex(i).ok()) { if crate::net::site(text(|p| c.Domain(p)).trim_start_matches('.')) == site { let _ = m2.DeleteCookie(&c); } }
                }
                let ask = |o: &str| hstr(&json!({"origin": o, "storageTypes": "all"}).to_string());
                let more = format!("https://{site}");
                if more != origin { let _ = web.CallDevToolsProtocolMethod(w!("Storage.clearDataForOrigin"), &ask(&more), &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_, _| Ok(())))); }
                let _ = web.CallDevToolsProtocolMethod(w!("Storage.clearDataForOrigin"), &ask(&origin), &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |_, _| { later(0.0, done); Ok(()) })));
                Ok(())
            })));
        })
    }
    /// Windows takes everything that belongs to Aphelion.
    pub fn sound_from(&self) -> i32 { 0 }
    pub fn run(&self, js: &str, own: bool) { self.js(js, own, |_| {}) }
    /// A real key press in the page: one letter, a new line, or one step back.
    pub fn type_in(&self, c: &str) {
        let one = c.encode_utf16().count() == 1;
        let (key, text, code) = match c { "\n" | "\u{b}" => ("Enter", "\r", 13), "\u{8}" => ("Backspace", "", 8), _ => (c, c, c.chars().next().filter(char::is_ascii_alphanumeric).map_or(0, |c| c.to_ascii_uppercase() as u32)) };
        let shift = if c == "\u{b}" || c.chars().all(char::is_uppercase) { 8 } else { 0 };
        let steps = if one { vec![("Input.dispatchKeyEvent", json!({"type": if text.is_empty() { "rawKeyDown" } else { "keyDown" }, "key": key, "text": text, "windowsVirtualKeyCode": code, "modifiers": shift})), ("Input.dispatchKeyEvent", json!({"type": "keyUp", "key": key, "windowsVirtualKeyCode": code, "modifiers": shift}))] }
            else { vec![("Input.insertText", json!({"text": c}))] };
        self.when(move |l| for (what, with) in &steps { unsafe { let _ = l.web.CallDevToolsProtocolMethod(&hstr(what), &hstr(&with.to_string()), &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_, _| Ok(())))); } });
    }
    /// As if you had clicked in the page, which sound and voices wait for.
    pub fn touch(&self, js: &str, done: impl FnOnce(Value) + 'static) {
        let ask = hstr(&json!({"expression": js, "userGesture": true, "awaitPromise": true, "returnByValue": true}).to_string());
        self.when(move |l| unsafe {
            let _ = l.web.CallDevToolsProtocolMethod(w!("Runtime.evaluate"), &ask, &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |_, r| {
                done(serde_json::from_str::<Value>(&r).map(|r| r["result"]["value"].clone()).unwrap_or(Value::Null));
                Ok(())
            })));
        })
    }
    /// Runs a script and gives its value, or what went wrong.
    /// `own`: something Aphelion does by itself. The engine takes every script it is given for a click of yours, and for five seconds
    /// after one a page may open windows and apps. So those go another way, that says nobody clicked. After a real press: `touch`.
    pub fn js(&self, js: &str, own: bool, done: impl FnOnce(std::result::Result<Value, String>) + 'static) {
        if own {
            let ask = hstr(&json!({"expression": js, "userGesture": false, "returnByValue": true}).to_string());
            return self.when(move |l| unsafe {
                let _ = l.web.CallDevToolsProtocolMethod(w!("Runtime.evaluate"), &ask, &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |_, r| {
                    let r = serde_json::from_str::<Value>(&r).unwrap_or(Value::Null);
                    let wrong = &r["exceptionDetails"];
                    done(if wrong.is_null() { Ok(r["result"]["value"].clone()) } else { Err(wrong["exception"]["description"].as_str().or(wrong["text"].as_str()).unwrap_or_default().lines().next().unwrap_or_default().into()) });
                    Ok(())
                })));
            });
        }
        let js = hstr(js);
        self.when(move |l| unsafe {
            let Ok(web) = l.web.cast::<ICoreWebView2_21>() else { return };
            let _ = web.ExecuteScriptWithResult(&js, &ExecuteScriptWithResultCompletedHandler::create(Box::new(move |_, r| {
                let Some(r) = r else { return Ok(()) };
                done(if flag(|p| r.Succeeded(p)) { Ok(serde_json::from_str(&text(|p| r.ResultAsJson(p))).unwrap_or(Value::Null)) } else {
                    Err(r.Exception().map(|e| { let (n, m) = (text(|p| e.Name(p)), text(|p| e.Message(p))); if n.is_empty() { m } else { format!("{n}: {m}") } }).unwrap_or_default())
                });
                Ok(())
            })));
        })
    }

    // ── controls ──

    /// How much memory the page's own engine uses, in bytes, as the Task Manager counts it. None: this version of WebView2 doesn't say.
    pub fn memory(&self, done: impl FnOnce(Option<u64>) + 'static) {
        self.when(|l| unsafe {
            let (Ok(env), Ok(web)) = (l.env.cast::<ICoreWebView2Environment13>(), l.web.cast::<ICoreWebView2_20>()) else { return done(None) };
            let mine: u32 = num(|p| web.FrameId(p));
            #[cfg(feature = "drive")]
            println!("memory of page {mine}");
            let _ = env.GetProcessExtendedInfos(&GetProcessExtendedInfosCompletedHandler::create(Box::new(move |r, all| {
                let process = r.ok().and(all).and_then(|all| engine_of(&all, mine));
                #[cfg(feature = "drive")]
                println!("is process {}", process.is_some());
                done(process.and_then(weight));
                Ok(())
            })));
        })
    }
    pub fn same(&self, o: &View) -> bool { Rc::ptr_eq(&self.0, &o.0) }
    /// Aphelion's own pages are dark here from their first moment. See where a page begins.
    pub fn dark(&self) {}
    pub fn load(&self, url: &str) {
        let (v, url) = (self.clone(), url.to_string());
        *self.0.asked.borrow_mut() = url.clone();
        self.when(move |l| unsafe {
            // Asked for something else before the engine was up.
            if *v.0.asked.borrow() != url { return }
            let go = { let (v, web) = (v.clone(), l.web.clone()); move || {
                took!("sent there");
                let before = v.0.nav.get();
                if v.tor() { crate::tor::soon(&url); v.runs_scripts(&url); }
                if web.Navigate(&hstr(&url)).is_err() { return v.failed(&url, "Aphelion can’t open this address.", false) }
                // The page asks whether to leave, or you chose to stay. The address field shows where you are until it really goes.
                later(1.5, move || if v.0.nav.get() == before && !v.0.closed.get() && *v.0.asked.borrow() == url { if let Some(w) = v.win() { w.on_url(&v, v.url()) } });
            } };
            // Where the signal isn't sent has changed, and scripts have to be there before the page.
            if *v.0.signal.borrow() != signal_js() { v.add_scripts(&l.web, go) } else { go() }
        })
    }
    /// Says whether scripts run on this page, in a Tor window that can do without them.
    fn runs_scripts(&self, url: &str) {
        let (Some(w), Some(s)) = (self.win(), self.0.live.borrow().as_ref().and_then(|l| unsafe { l.web.Settings().ok() })) else { return };
        let (runs, did) = (!(url.starts_with("http") && w.tor.get() && w.bare_pages.get()), flag(|p| unsafe { s.IsScriptEnabled(p) }));
        #[cfg(feature = "drive")]
        if did != runs { println!("scripts {did} to {runs} for {url}") }
        if did != runs { let _ = unsafe { s.SetIsScriptEnabled(runs) }; }
    }
    pub fn restore(&self, _saved: Saved, url: &str) { self.load(url) }
    /// Only matters where a page is loaded again after sleeping. Here it rests in place.
    pub fn sent(&self) -> bool { false }
    /// The engine puts the hidden page to sleep in place. It wakes by itself when shown.
    pub fn rest(&self) -> Option<Saved> {
        self.when(|l| unsafe {
            if let Ok(w) = l.web.cast::<ICoreWebView2_19>() { let _ = w.SetMemoryUsageTargetLevel(COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW); }
            if let Ok(w) = l.web.cast::<ICoreWebView2_3>() { let _ = w.TrySuspend(&TrySuspendCompletedHandler::create(Box::new(|_, _| Ok(())))); }
        });
        None
    }
    /// The engine can't hand over a page's history, so a tab that comes back starts at its last address.
    pub fn keep(&self) -> Option<Saved> { None }
    pub fn reload(&self) {
        // The page that says a site is closed for now isn't the site.
        let shut = self.0.shut.borrow().clone();
        if !shut.is_empty() { return self.load(&shut) }
        // Nothing has arrived yet. To the engine, refreshing that means the empty page it starts with, and what is on its way is cut off.
        let asked = self.0.asked.borrow().clone();
        if matches!(&*self.url(), "" | "about:blank") && !asked.is_empty() { return self.load(&asked) }
        self.0.again.set(true);
        self.when(|l| unsafe { let _ = l.web.Reload(); })
    }
    /// All of the site comes from the site again. What was kept to load it faster goes, but not that you are signed in.
    pub fn start_over(&self, _site: &str) {
        let shut = self.0.shut.borrow().clone();
        if !shut.is_empty() { return self.load(&shut) }
        let origin = url::Url::parse(&self.url()).map(|u| u.origin().ascii_serialization()).unwrap_or_default();
        self.0.again.set(true);
        self.when(move |l| unsafe {
            let web = l.web.clone();
            let ask = hstr(&json!({"origin": origin, "storageTypes": "cache_storage,service_workers"}).to_string());
            let _ = l.web.CallDevToolsProtocolMethod(w!("Storage.clearDataForOrigin"), &ask, &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |_, _| {
                let plain = web.clone();
                let done = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |r, _| { if r.is_err() { let _ = plain.Reload(); } Ok(()) }));
                if web.CallDevToolsProtocolMethod(w!("Page.reload"), w!("{\"ignoreCache\":true}"), &done).is_err() { let _ = web.Reload(); }
                Ok(())
            })));
        });
    }
    pub fn stop(&self) { self.when(|l| unsafe { let _ = l.web.Stop(); }) }
    pub fn back(&self) { self.when(|l| unsafe { let _ = l.web.GoBack(); }) }
    pub fn forward(&self) { self.when(|l| unsafe { let _ = l.web.GoForward(); }) }
    /// What the page looks like right now, for the moment it slides away.
    pub fn picture(&self, f: impl FnOnce(Option<Rc<super::draw::Canvas>>) + 'static) { took!("picture"); f(super::draw::Canvas::of(self.0.slot, crate::ui::ROUND * dpi(self.0.slot)).map(Rc::new)) }
    /// The same, for later. Nothing waits for it, so it may take its time.
    pub fn picture_beside(&self, f: impl FnOnce(Option<Rc<super::draw::Canvas>>) + 'static) { super::draw::Canvas::of_beside(self.0.slot, crate::ui::ROUND * dpi(self.0.slot), move |c| f(c.map(Rc::new))) }
    /// The same as a file, for you to look at and send.
    pub fn snap(&self, f: impl FnOnce(Option<Vec<u8>>) + 'static) {
        self.when(move |l| unsafe {
            let Some(s) = SHCreateMemStream(None) else { return f(None) };
            let (from, f) = (s.clone(), Rc::new(Cell::new(Some(f))));
            let done = f.clone();
            let asked = l.web.CapturePreview(COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG, &s, &CapturePreviewCompletedHandler::create(Box::new(move |r| {
                let Some(f) = done.take() else { return Ok(()) };
                f(r.ok().and_then(|()| read_all(&from)));
                Ok(())
            })));
            if asked.is_err() && let Some(f) = f.take() { f(None) }
        })
    }
    /// The address of the page before this one, or after it.
    pub fn beyond(&self, back: bool, f: impl FnOnce(String) + 'static) {
        self.when(move |l| unsafe {
            let _ = l.web.CallDevToolsProtocolMethod(w!("Page.getNavigationHistory"), w!("{}"), &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |_, r| {
                let r = serde_json::from_str::<Value>(&r).unwrap_or(Value::Null);
                let i = r["currentIndex"].as_u64().unwrap_or(0) as usize;
                if let Some(u) = (if back { i.checked_sub(1) } else { Some(i + 1) }).and_then(|i| r["entries"][i]["url"].as_str()) { f(tidy(u.into())) }
                Ok(())
            })));
        })
    }
    /// `f` runs when what the page is now has been drawn. The engine doesn't say so, but answers a script only once it is that far.
    pub fn drawn(&self, f: impl FnOnce() + 'static) { self.js("1", true, move |_| later(0.04, f)) }
    pub fn can_back(&self) -> bool { self.0.can.get().0 }
    pub fn can_forward(&self) -> bool { self.0.can.get().1 }
    pub fn url(&self) -> String { self.0.url.borrow().clone() }
    pub fn zoom(&self) -> f64 { self.0.zoom.get() }
    pub fn set_zoom(&self, z: f64) { self.0.zoom.set(z); self.when(move |l| unsafe { let _ = l.ctl.SetZoomFactor(z); }) }
    pub fn focus(&self) {
        let me = Rc::downgrade(&self.0);
        self.when(move |l| unsafe {
            took!("page focused");
            if let Some(v) = me.upgrade() { v.led.set(Some((v.led.get().filter(|n| n.1.elapsed().as_secs() < 1).map_or(1, |n| n.0 + 1), std::time::Instant::now()))) }
            let _ = l.ctl.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
        })
    }
    /// Whether it has the keys because of `focus`. A page that had them already says nothing, so after a second nothing is owed.
    fn was_led(&self) -> bool {
        let Some((n, at)) = self.0.led.take().filter(|n| n.1.elapsed().as_secs() < 1) else { return false };
        if n > 1 { self.0.led.set(Some((n - 1, at))) }
        true
    }
    pub fn recording(&self) -> bool { self.0.recording.get() }
    pub fn set_muted(&self, on: bool) { self.when(move |l| unsafe { if let Ok(w) = l.web.cast::<ICoreWebView2_8>() { let _ = w.SetIsMuted(on || crate::silent()); } }) }
    pub fn phone(&self, on: bool) {
        if self.0.phone.replace(on) == on { return }
        self.0.again.set(true);
        self.when(move |l| unsafe {
            thread_local!(static NORMAL: RefCell<String> = RefCell::default());
            let Ok(s) = l.web.Settings().and_then(|s| s.cast::<ICoreWebView2Settings2>()) else { return };
            if on { NORMAL.with(|n| *n.borrow_mut() = text(|p| s.UserAgent(p))) }
            let _ = s.SetUserAgent(&hstr(&if on { PHONE.into() } else { NORMAL.with(|n| n.borrow().clone()) }));
            let _ = l.web.Reload();
        })
    }
    /// The engine's own developer tools, for breakpoints and everything else Aphelion's tools don't do.
    pub fn engine_tools(&self) { self.when(|l| unsafe { let _ = l.web.OpenDevToolsWindow(); }) }
    pub fn print(&self, _shell: &Shell) { self.when(|l| unsafe { if let Ok(w) = l.web.cast::<ICoreWebView2_16>() { let _ = w.ShowPrintUI(COREWEBVIEW2_PRINT_DIALOG_KIND_BROWSER); } }) }

    pub fn find(&self, what: &str, back: bool, new: bool) {
        let (what, me) = (hstr(what), Rc::downgrade(&self.0));
        self.when(move |l| unsafe {
            let Ok(f) = l.web.cast::<ICoreWebView2_28>().and_then(|w| w.Find()) else { return };
            if !new { let _ = if back { f.FindPrevious() } else { f.FindNext() }; return }
            let Ok(o) = l.env.cast::<ICoreWebView2Environment15>().and_then(|e| e.CreateFindOptions()) else { return };
            let _ = o.SetFindTerm(&what);
            let _ = o.SetSuppressDefaultFindDialog(true);
            let _ = o.SetShouldHighlightAllMatches(true);
            let _ = f.Start(&o, &FindStartCompletedHandler::create(Box::new(move |_| { if let Some(v) = me.upgrade().map(View) { v.counted() } Ok(()) })));
        })
    }
    /// How many there are and which one this is. The engine counts from one, and says -1 for none.
    fn counted(&self) {
        let Some(f) = self.0.live.borrow().as_ref().and_then(|l| l.web.cast::<ICoreWebView2_28>().ok()).and_then(|w| unsafe { w.Find() }.ok()) else { return };
        let (at, all) = unsafe { (num::<i32>(|p| f.ActiveMatchIndex(p)).max(0) as usize, num::<i32>(|p| f.MatchCount(p)).max(0) as usize) };
        let v = self.clone();
        later(0.0, move || if let Some(w) = v.win() { w.on_found(&v, Some(at), all) });
    }
    /// The page's own video, in the system's small window. Browsers only allow that after a click, and
    /// this goes in as one, because it was: on Aphelion's own button.
    pub fn pop_out(&self, want: Option<bool>) {
        let ask = hstr(&json!({"expression": pages::pop_js(want), "userGesture": true}).to_string());
        self.when(move |l| unsafe { let _ = l.web.CallDevToolsProtocolMethod(w!("Runtime.evaluate"), &ask, &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_, _| Ok(())))); })
    }
    pub fn end_find(&self) { self.when(|l| unsafe { if let Ok(f) = l.web.cast::<ICoreWebView2_28>().and_then(|w| w.Find()) { let _ = f.Stop(); } }) }

    /// Where the page goes under the bar, and how round its corners are.
    pub fn place(&self, _shell: &Shell, at: Option<Spot>) {
        self.0.at.set(at);
        self.settle();
    }
    /// Out of sight, because another page lies on top of all of it. The engine hears it a moment later: it holds the window up for that,
    /// and the page you go to comes first.
    pub fn covered(&self) {
        self.0.at.set(None);
        self.0.told.set(None);
        self.0.under.set(true);
        let me = Rc::downgrade(&self.0);
        later(0.3, move || if let Some(v) = me.upgrade().map(View).filter(|v| v.0.under.take() && !v.0.closed.get()) { v.settle() });
    }
    /// The next time it is placed it comes from there. The page you leave lies under it until it has arrived.
    pub fn aside(&self, side: f64) { self.0.aside.set(side) }
    /// One step of that. Only its window moves: the page itself hears nothing of it. And Windows leaves alone what lies in that window:
    /// the page is drawn apart from it, and copying it along made the whole window wait for the graphics chip.
    fn slip(&self, p: Put, mut x: f64, mut v: f64, last: std::time::Instant) {
        let (me, n) = (Rc::downgrade(&self.0), self.0.glide.get());
        super::frame(0.0, move || {
            let Some(w) = me.upgrade().map(View).filter(|w| w.0.glide.get() == n && !w.0.closed.get() && w.0.told.get() == Some(Some(p))) else { return };
            took!("slipped");
            let now = std::time::Instant::now();
            ui::swing(&mut x, &mut v, 0.0, ui::GLIDE, (now - last).as_secs_f64().min(0.05));
            if x.abs() < 0.5 { x = 0.0 }
            unsafe { let _ = SetWindowPos(w.0.slot, None, p.x + x.round() as i32, p.y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOCOPYBITS | SWP_NOREDRAW); }
            if x != 0.0 { w.slip(p, x, v, now) }
        });
    }
    /// Tells the engine only what is new. With many tabs open most of them stay as they are, and each word to the engine holds the window up.
    fn settle(&self) {
        let slot = self.0.slot;
        let k = dpi(slot);
        let px = |v: f64| (v * k).round() as i32;
        let now = self.0.at.get().map(|(r, round)| { let (x, y) = (px(r.x), px(r.y)); Put { x, y, w: px(r.x + r.w) - x, h: px(r.y + r.h) - y, round: if round > 0.0 { px(round * 2.0) } else { 0 } } });
        if now.is_none() && self.0.under.get() { return }
        self.0.under.set(false);
        let was = self.0.told.replace(Some(now));
        if was == Some(now) { return }
        took!("page placed");
        let (was, l) = (was.flatten(), self.0.live.borrow().clone());
        unsafe {
            let Some(p) = now else {
                took!("  hidden");
                let _ = ShowWindow(slot, SW_HIDE);
                // The engine takes a while to hear that, and the page that takes its place comes first.
                let me = Rc::downgrade(&self.0);
                later(0.15, move || if let Some(v) = me.upgrade().filter(|v| v.at.get().is_none() && !v.closed.get()) { if let Some(l) = &*v.live.borrow() { let _ = l.ctl.SetIsVisible(false); } });
                // Out of sight for a while: it gives back the memory it can do without.
                let me = Rc::downgrade(&self.0);
                later(20.0, move || if let Some(v) = me.upgrade().filter(|v| v.at.get().is_none() && !v.closed.get()) { if let Some(l) = &*v.live.borrow() { if let Ok(w) = l.web.cast::<ICoreWebView2_19>() { let _ = w.SetMemoryUsageTargetLevel(COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW); } } });
                return;
            };
            let from = self.0.aside.take() * ui::ASIDE * k;
            self.0.glide.set(self.0.glide.get() + 1);
            { took!("  put there"); let _ = SetWindowPos(slot, Some(HWND_TOP), p.x + from.round() as i32, p.y, p.w, p.h, SWP_NOACTIVATE | SWP_SHOWWINDOW); }
            if from != 0.0 { self.slip(p, from, 0.0, std::time::Instant::now()) }
            // A new outline draws the whole page again.
            if self.0.outline.replace(Some((p.w, p.h, p.round))) != Some((p.w, p.h, p.round)) { took!("  outline"); SetWindowRgn(slot, if p.round > 0 { Some(CreateRoundRectRgn(0, 0, p.w + 1, p.h + 1, p.round, p.round)) } else { None }, true); }
            if let Some(l) = &l {
                if self.0.bounds.replace(Some((p.w, p.h))) != Some((p.w, p.h)) { took!("  size"); let _ = l.ctl.SetBounds(RECT { left: 0, top: 0, right: p.w, bottom: p.h }); }
                if was.is_none() {
                    took!("  shown");
                    let _ = l.ctl.SetIsVisible(true);
                    if let Ok(w) = l.web.cast::<ICoreWebView2_19>() { let _ = w.SetMemoryUsageTargetLevel(COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL); }
                }
                if self.0.stale.take() { took!("  moved"); let _ = l.ctl.NotifyParentWindowPositionChanged(); }
            }
        }
    }
    /// The window was minimized; `place` shows pages again.
    pub fn unseen_now(&self) { if self.0.at.get().is_none() { return } self.0.told.set(None); if let Some(l) = &*self.0.live.borrow() { unsafe { let _ = l.ctl.SetIsVisible(false); } } }
    /// The window went somewhere else. Pages out of sight hear it when they come back.
    pub fn moved(&self) { if self.0.at.get().is_none() { return self.0.stale.set(true) } if let Some(l) = &*self.0.live.borrow() { unsafe { let _ = l.ctl.NotifyParentWindowPositionChanged(); } } }
    pub fn close(&self, _shell: &Shell) { self.end() }
    fn end(&self) {
        took!("page closed");
        self.0.closed.set(true);
        self.0.queue.take();
        unsafe {
            let _ = ShowWindow(self.0.slot, SW_HIDE);
            if !super::loads(self) { return self.let_go() }
            // Silent and empty, but the engine goes on with what it is downloading.
            if let Some(l) = &*self.0.live.borrow() {
                let _ = l.ctl.SetIsVisible(false);
                if let Ok(w) = l.web.cast::<ICoreWebView2_8>() { let _ = w.SetIsMuted(true); }
                let _ = l.web.Navigate(w!("about:blank"));
            }
        }
    }
    /// Into another window, a small one or back.
    pub fn move_to(&self, to: HWND) {
        let slot = self.0.slot;
        self.0.told.set(None);
        unsafe { let _ = SetParent(slot, Some(to)); }
        // The engine looks up which window it is in only when it is told to.
        self.when(move |l| unsafe { let _ = l.ctl.SetParentWindow(slot); let _ = l.ctl.NotifyParentWindowPositionChanged(); });
    }
    /// From one window to another, while it goes on with whatever it does.
    pub fn adopt(&self, _from: &Shell, to: &Shell) {
        self.0.main.set(to.hwnd);
        self.0.at.set(None);
        self.0.outline.set(None);
        self.0.bounds.set(None);
        unsafe { let _ = ShowWindow(self.0.slot, SW_HIDE); }
        self.move_to(to.stage);
    }
    pub fn belongs(&self, main: HWND) -> bool { self.0.main.get() == main }
    /// Ends a closed page for good. Never from inside one of its own events.
    pub fn let_go(&self) {
        if !self.0.closed.get() { return }
        let Some(l) = self.0.live.take() else { return };
        // The engine takes a moment for that, and the window waits for it. While other pages keep this engine anyway,
        // it happens once the bar has closed the gap, so the tabs don't stutter on their way.
        let easy = !self.0.private && self.win().is_some_and(|w| w.tabs.borrow().iter().any(|t| t.view.borrow().as_ref().is_some_and(|v| !v.0.closed.get() && v.runs_in(&self.0.env))));
        unsafe {
            let _ = l.ctl.SetIsVisible(false);
            if easy && let Ok(w) = l.web.cast::<ICoreWebView2_8>() { let _ = w.SetIsMuted(true); }
        }
        LEAVING.with_borrow_mut(|a| a.push((l, self.clone())));
        let v = self.clone();
        later(if easy { 0.4 } else { 0.0 }, move || leave(Some(&v)));
    }

    /// Cookies this page would send, including ones its scripts can't see.
    pub fn cookies(&self, done: impl FnOnce(Value) + 'static) {
        let url = hstr(&self.url());
        self.when(move |l| unsafe {
            let Ok(m) = l.web.cast::<ICoreWebView2_2>().and_then(|w| w.CookieManager()) else { return };
            let _ = m.GetCookies(&url, &GetCookiesCompletedHandler::create(Box::new(move |_, list| {
                let Some(list) = list else { return Ok(()) };
                done((0..num(|p| list.Count(p))).filter_map(|i| list.GetValueAtIndex(i).ok()).map(|c| json!({
                    "n": text(|p| c.Name(p)), "v": text(|p| c.Value(p)), "d": text(|p| c.Domain(p)), "p": text(|p| c.Path(p)), "s": flag(|p| c.IsSecure(p)), "h": flag(|p| c.IsHttpOnly(p)),
                    "e": if flag(|p| c.IsSession(p)) { None } else { Some(num::<f64>(|p| c.Expires(p))) },
                })).collect());
                Ok(())
            })));
        })
    }
    pub fn drop_cookie(&self, name: &str, domain: &str, path: &str) {
        let (n, d, p) = (hstr(name), hstr(domain), hstr(path));
        self.when(move |l| unsafe { if let Ok(m) = l.web.cast::<ICoreWebView2_2>().and_then(|w| w.CookieManager()) { let _ = m.DeleteCookiesWithDomainAndPath(&n, &d, &p); } })
    }
    pub fn wipe(&self, done: impl FnOnce() + 'static) {
        self.when(|l| unsafe { if let Ok(p) = l.web.cast::<ICoreWebView2_13>().and_then(|w| w.Profile()).and_then(|p| p.cast::<ICoreWebView2Profile2>()) { let _ = p.ClearBrowsingDataAll(&ClearBrowsingDataCompletedHandler::create(Box::new(|_| { done(); Ok(()) }))); } })
    }

    // ── what the engine reports ──

    /// The menu of a page. The engine's own items stay, except what only makes sense in Edge.
    fn menu(&self, a: &ICoreWebView2ContextMenuRequestedEventArgs) -> Result<()> {
        unsafe {
            let (Some(w), Some(l)) = (self.win(), self.0.live.borrow().clone()) else { return Ok(()) };
            let (t, all) = (a.ContextMenuTarget()?, a.MenuItems()?);
            let link = if flag(|p| t.HasLinkUri(p)) { text(|p| t.LinkUri(p)) } else { String::new() };
            let selected = if flag(|p| t.HasSelection(p)) { text(|p| t.SelectionText(p)) } else { String::new() };
            let own = self.url().starts_with("aphelion:");
            for i in (0..num::<u32>(|p| all.Count(p))).rev() {
                let name = text(|p| all.GetValueAtIndex(i)?.Name(p));
                if matches!(name.as_str(), "openLinkInNewWindow" | "webSearch" | "share" | "webCapture" | "createQrCode" | "copyLinkToHighlight" | "inspectElement") || own && matches!(name.as_str(), "reload" | "saveAs" | "print" | "back" | "forward") { all.RemoveValueAtIndex(i)?; }
            }
            let ours = w.page_menu(&link, &selected.chars().take(400).collect::<String>());
            if !super::shell::read_aloud() {
                let mut lines = Line::all(&ours);
                lines.push(Line::gap());
                lines.extend(engine_lines(&all)?);
                #[cfg(feature = "drive")]
                println!("menu {:?}", lines.iter().map(|l| l.look.title.as_str()).collect::<Vec<_>>());
                // The engine waits with its own part until it hears what you chose.
                let (a, wait, mut p, mut on, mut h) = (a.clone(), a.GetDeferral()?, POINT::default(), RECT::default(), HWND::default());
                a.SetHandled(true)?;
                a.Location(&mut p)?;
                l.ctl.Bounds(&mut on)?;
                l.ctl.ParentWindow(&mut h)?;
                p = POINT { x: p.x + on.left, y: p.y + on.top };
                let _ = ClientToScreen(h, &mut p);
                let me = Rc::downgrade(&w);
                later(0.0, move || {
                    let Some(w) = me.upgrade() else { let _ = wait.Complete(); return };
                    menu::open(&w, lines, Place::At(p), move |what| {
                        if let Some(What::Engine(id)) = what { let _ = a.SetSelectedCommandId(id); }
                        let _ = wait.Complete();
                        if let (Some(What::Act(cmd)), Some(w)) = (what, me.upgrade()) { later(0.0, move || w.chose(&cmd)) }
                    });
                });
                return Ok(());
            }
            let env = l.env.cast::<ICoreWebView2Environment9>()?;
            if !ours.is_empty() && num::<u32>(|p| all.Count(p)) > 0 { all.InsertValueAtIndex(0, &env.CreateContextMenuItem(w!(""), None, COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_SEPARATOR)?)? }
            self.put(&env, &all, &ours)
        }
    }
    fn put(&self, env: &ICoreWebView2Environment9, into: &ICoreWebView2ContextMenuItemCollection, items: &[app::Item]) -> Result<()> {
        unsafe {
            for (i, item) in items.iter().enumerate() {
                let made = match item {
                    app::Item::Line => env.CreateContextMenuItem(w!(""), None, COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_SEPARATOR)?,
                    app::Item::Sub(title, sub) => { let m = env.CreateContextMenuItem(&hstr(title), None, COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_SUBMENU)?; self.put(env, &m.Children()?, sub)?; m }
                    app::Item::Act { title, cmd, .. } => {
                        // In a Windows menu, one of these signs only underlines the letter after it.
                        let m = env.CreateContextMenuItem(&hstr(&title.replace('&', "&&")), None, COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_COMMAND)?;
                        let (me, cmd, mut token) = (Rc::downgrade(&self.0), cmd.clone(), 0);
                        m.add_CustomItemSelected(&CustomItemSelectedEventHandler::create(Box::new(move |_, _| {
                            let (me, cmd) = (me.clone(), cmd.clone());
                            later(0.0, move || if let Some(w) = me.upgrade().and_then(|v| View(v).win()) { w.chose(&cmd) });
                            Ok(())
                        })), &mut token)?;
                        m
                    }
                };
                into.InsertValueAtIndex(i as u32, &made)?;
            }
            Ok(())
        }
    }

    fn starting(&self, a: &ICoreWebView2NavigationStartingEventArgs) {
        unsafe {
            let raw = text(|p| a.Uri(p));
            let url = tidy(raw.clone());
            let Some(w) = self.win() else { return };
            let now = self.url();
            let kind = a.cast::<ICoreWebView2NavigationStartingEventArgs3>().map(|a| num(|p| a.NavigationKind(p))).unwrap_or_default();
            // The chat is one page and never becomes another.
            // An address that failed is opened again and again by the engine itself. That is welcome, but not in the middle of the game: there Aphelion looks whether the internet is back, and says so (meter::wait).
            let again = self.0.again.take();
            if self.0.game.get() && kind == COREWEBVIEW2_NAVIGATION_KIND_RELOAD && !again && !flag(|p| a.IsUserInitiated(p)) && *self.0.asked.borrow() != url {
                #[cfg(feature = "drive")]
                println!("the engine's own try, while the game is on");
                let _ = a.SetCancel(true);
                return;
            }
            if !url.starts_with("aphelion:") && !url.starts_with("about:") && w.is_chat(self) { let _ = a.SetCancel(true); return }
            // The button of a page that says why a site didn't open. Only there, and only a click counts.
            if url.split(':').next() == Some(pages::SUPPORT) {
                let _ = a.SetCancel(true);
                if flag(|p| a.IsUserInitiated(p)) && w.tab_of(self).is_some_and(|t| t.broken.get()) { later(0.0, move || w.show_chat(true, "site")) }
                return;
            }
            // Someone's page, open right here. Only a click counts.
            if let Some(by) = crate::me::from_link(&url) {
                let _ = a.SetCancel(true);
                if flag(|p| a.IsUserInitiated(p)) { later(0.0, move || crate::me::invited(&by)) }
                return;
            }
            // Meant for another app, which `leaving` hears about next. The page stays what it is, so nothing here may change.
            if net::for_app(&url).is_some() {
                self.0.away.set(num(|p| a.NavigationId(p)));
                // The engine only passes on links that some app opens. You clicked, so you hear about the others too.
                if flag(|p| a.IsUserInitiated(p)) && super::opener(&url).is_none() { let v = self.clone(); later(0.0, move || if !v.0.closed.get() { w.open_app(&v, &host(&now), &url, true) }) }
                return;
            }
            if url.starts_with("aphelion:") || url.starts_with("file:") {
                // Only Aphelion itself (the address bar and its own pages) may open aphelion:// or local files.
                let mine = (now.is_empty() || now == "about:blank") && !self.0.by_page || now.starts_with("aphelion:") || *self.0.asked.borrow() == url || kind != COREWEBVIEW2_NAVIGATION_KIND_NEW_DOCUMENT;
                if !mine { let _ = a.SetCancel(true); return }
            } else if w.dev_of(self).is_some() {
                // The tools' own pane never turns into a website.
                let _ = a.SetCancel(true);
                later(0.0, move || drop(w.new_tab(&url, true)));
                return;
            } else if url.starts_with("http") && kind == COREWEBVIEW2_NAVIGATION_KIND_NEW_DOCUMENT && !sends(a) {
                // A click on a link to a site that has a profile of its own. Redirects and what a page does by itself stay in this one.
                let clicked = flag(|p| a.IsUserInitiated(p)) && !flag(|p| a.IsRedirected(p)) && *self.0.asked.borrow() != url && now.starts_with("http");
                if clicked && !w.private && crate::profile::of(&host(&url)).is_some_and(|p| p != self.0.profile) {
                    let _ = a.SetCancel(true);
                    let v = self.clone();
                    later(0.0, move || if let Some(t) = w.tab_of(&v) { w.reroute(&t, &url); });
                    return;
                }
                // Codes that only follow you around are taken out before anything is sent.
                if app::pref_on("clean") && !app::hands_off(&host(&url), self.0.private) && let Some(plain) = net::clean(&url) && *self.0.cleaned.borrow() != plain {
                    *self.0.cleaned.borrow_mut() = plain.clone();
                    let _ = a.SetCancel(true);
                    let v = self.clone();
                    later(0.0, move || if !v.0.closed.get() { v.load(&plain) });
                    return;
                }
            }
            // Focus keeps this site closed. Nothing is sent to it, and the address stays, so you see what was closed.
            if let Some(left) = crate::kit::shut(&host(&url)).filter(|_| url.starts_with("http")) {
                let _ = a.SetCancel(true);
                let v = self.clone();
                later(0.0, move || {
                    let Some(w) = v.win().filter(|_| !v.0.closed.get()) else { return };
                    if let Some(t) = w.tab_of(&v) { t.failed.set(true) }
                    *v.0.shut.borrow_mut() = url.clone();
                    w.on_url(&v, url.clone());
                    v.when(move |l| { let _ = l.web.NavigateToString(&hstr(&pages::shut(&url, left))); });
                });
                return;
            }
            // Only Tor finds this one. A click on the button of the page that says so goes there, and only to the address on that page:
            // the engine sometimes also takes an address you type for a click.
            if !self.tor() && net::to_onion(&url) {
                let _ = a.SetCancel(true);
                let asked = flag(|p| a.IsUserInitiated(p)) && *self.0.shut.borrow() == url;
                let v = self.clone();
                later(0.0, move || {
                    if asked { return app::with_tor(&url) }
                    let Some(w) = v.win().filter(|_| !v.0.closed.get()) else { return };
                    if let Some(t) = w.tab_of(&v) { t.failed.set(true) }
                    *v.0.shut.borrow_mut() = url.clone();
                    w.on_url(&v, url.clone());
                    v.when(move |l| { let _ = l.web.NavigateToString(&hstr(&pages::onion(&url))); });
                });
                return;
            }
            if url.starts_with("http") { self.0.shut.borrow_mut().clear() }
            // A Tor window without scripts. What is set here already counts for the page that is about to come.
            if self.tor() { self.runs_scripts(&url); }
            if url.starts_with("http:") && kind == COREWEBVIEW2_NAVIGATION_KIND_NEW_DOCUMENT && !sends(a) && *self.0.warn.borrow() != url {
                // "Open anyway" on the page that says there is no secure connection.
                let here = host(&url);
                let again = flag(|p| a.IsUserInitiated(p)) && host(&now) == here && w.tab_of(self).is_some_and(|t| *t.plain.borrow() == here);
                let who = self.who();
                if again { app::let_plain(&url, w.private, who.as_deref()) }
                // Nothing secure to try first, so through Tor you decide before anything is sent.
                if app::needs_word(&url, who.as_deref()) {
                    let _ = a.SetCancel(true);
                    let v = self.clone();
                    later(0.0, move || v.no_secure(url));
                    return;
                }
                if let Some(to) = app::secure_first(&url, w.private, who.as_deref()) {
                    let _ = a.SetCancel(true);
                    // The secure address sent it straight back here, so there is no page behind it.
                    let back = self.0.plain.borrow().as_ref().is_some_and(|p| host(&p.0) == here && (flag(|p| a.IsRedirected(p)) || p.0 == url && p.1.elapsed().as_secs() < 4));
                    let v = self.clone();
                    if back { later(0.0, move || v.no_secure(url)); return }
                    self.may_go_back(url);
                    later(0.0, move || if !v.0.closed.get() { v.load(&to) });
                    return;
                }
            }
            // "Open anyway" on the page about a device that vouches for itself.
            if self.0.own.take().is_some_and(|o| o == url) && now == url && flag(|p| a.IsUserInitiated(p)) { app::trust(&url, w.private) }
            // Through Tor nobody goes on without a secure connection, unless they asked for it.
            if let Some(plain) = app::guessed(&url).filter(|_| !self.tor()) { self.may_go_back(plain) }
            if url.starts_with("http") { w.heads(self, &url) }
            if *self.0.warn.borrow() != url { self.0.warn.borrow_mut().clear() }
            if url.starts_with("http") {
                let host = url::Url::parse(&url).ok().and_then(|u| u.host_str().map(String::from)).unwrap_or_default();
                net::opened(&host);
                if self.tor() { crate::tor::opens(&host) }
            }
            if self.tor() { let (w, v, web) = (w.clone(), self.clone(), url.starts_with("http")); later(0.0, move || if !v.0.closed.get() { w.boxes(&v, web) }) }
            self.0.wants_home.set(false);
            self.0.send.set(app::pref_on("signal") && !app::hands_off(&host(&url), self.0.private));
            self.0.stopped.borrow_mut().clear();
            self.0.game.set(false);
            self.0.nav.set(num(|p| a.NavigationId(p)));
            self.0.asked.borrow_mut().clear();
            self.0.download.set(false);
            self.0.open.set(app::site_open(&host(&url), self.0.private));
            // Off for a site means off: what that asks for doesn't even pass by here.
            let web = self.0.live.borrow().as_ref().and_then(|l| l.web.cast::<ICoreWebView2_22>().ok());
            if let Some(w) = web && !off!("asks") { self.look_at(&w, !self.0.open.get()) }
            // Dark behind Aphelion's own pages so nothing flashes; white is what websites expect.
            if let Some(c) = self.0.live.borrow().as_ref().and_then(|l| l.ctl.cast::<ICoreWebView2Controller2>().ok()) {
                let _ = c.SetDefaultBackgroundColor(if url.starts_with("aphelion:") { COREWEBVIEW2_COLOR { A: 255, R: 9, G: 10, B: 13 } } else { COREWEBVIEW2_COLOR { A: 255, R: 255, G: 255, B: 255 } });
            }
            *self.0.heading.borrow_mut() = raw.split('#').next().unwrap_or("").into();
            // How it looks now, for whoever pulls it back in with two fingers. The new page doesn't wait for that.
            if super::touchpad() && !flag(|p| a.IsRedirected(p)) && !now.is_empty() {
                let (v, w) = (self.clone(), w.clone());
                later(0.0, move || if !v.0.closed.get() && v.url() == now { w.leaving(&v) });
            }
            w.on_loading(self, true, 0.15);
        }
    }
    /// The page wants to open another app. The engine already stopped frames from somewhere else that you didn't click in.
    fn leaving(&self, a: &ICoreWebView2LaunchingExternalUriSchemeEventArgs) {
        let (url, from, clicked) = unsafe { (text(|p| a.Uri(p)), text(|p| a.InitiatingOrigin(p)), flag(|p| a.IsUserInitiated(p))) };
        // Empty when you typed the address yourself.
        let who = if from.starts_with("http") { host(&from) } else { host(&self.url()) };
        let v = self.clone();
        later(0.0, move || if let Some(w) = v.win().filter(|_| !v.0.closed.get()) { w.open_app(&v, &who, &url, clicked) });
    }
    fn moved_to(&self) {
        let Some(l) = self.0.live.borrow().clone() else { return };
        let (url, can) = unsafe { (tidy(text(|p| l.web.Source(p))), (flag(|p| l.web.CanGoBack(p)), flag(|p| l.web.CanGoForward(p)))) };
        self.0.can.set(can);
        // It answered, so nothing has to go back any more.
        if url.starts_with("https:") { if let Some(p) = &mut *self.0.plain.borrow_mut() { p.1 = std::time::Instant::now() } }
        let new = *self.0.url.borrow() != url;
        *self.0.url.borrow_mut() = url.clone();
        if let Some(w) = self.win() { if new { w.on_url(self, url) } else { w.shell.redraw() } }
    }
    fn completed(&self, a: &ICoreWebView2NavigationCompletedEventArgs) {
        let (ok, why, code) = unsafe { (flag(|p| a.IsSuccess(p)), num(|p| a.WebErrorStatus(p)), a.cast::<ICoreWebView2NavigationCompletedEventArgs2>().map(|a| num(|p| a.HttpStatusCode(p))).unwrap_or(0)) };
        let Some(w) = self.win() else { return };
        w.on_loading(self, false, 1.0);
        // A site's own "not found" page counts as an answer.
        if ok || code != 0 {
            thread_local!(static FIRST: Cell<bool> = const { Cell::new(true) });
            if FIRST.with(|f| f.replace(false)) { super::mark("first page") }
            // Kept for the way back to an address with codes: only a site that puts them back at once is left alone.
            self.0.cleaned.borrow_mut().clear();
            return w.on_finish(self);
        }
        #[cfg(feature = "drive")]
        println!("failed: visit {}, reason {}", num::<u64>(|p| unsafe { a.NavigationId(p) }), why.0);
        if num::<u64>(|p| unsafe { a.NavigationId(p) }) == self.0.away.get() { return }
        if self.0.download.get() || why == COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED { return }
        let ends = matches!(why, COREWEBVIEW2_WEB_ERROR_STATUS_HOST_NAME_NOT_RESOLVED | COREWEBVIEW2_WEB_ERROR_STATUS_DISCONNECTED);
        let lost = why == COREWEBVIEW2_WEB_ERROR_STATUS_HOST_NAME_NOT_RESOLVED;
        let look = lost || matches!(why, COREWEBVIEW2_WEB_ERROR_STATUS_DISCONNECTED | COREWEBVIEW2_WEB_ERROR_STATUS_TIMEOUT | COREWEBVIEW2_WEB_ERROR_STATUS_CANNOT_CONNECT | COREWEBVIEW2_WEB_ERROR_STATUS_SERVER_UNREACHABLE | COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_ABORTED | COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_RESET);
        let plain = self.0.plain.borrow_mut().take().map(|p| p.0).filter(|p| !ends && host(p) == host(&self.0.heading.borrow()));
        if let Some(url) = plain { return self.no_secure(url) }
        let bad = matches!(why, COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_COMMON_NAME_IS_INCORRECT | COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_EXPIRED | COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_IS_INVALID);
        let why = match why {
            COREWEBVIEW2_WEB_ERROR_STATUS_HOST_NAME_NOT_RESOLVED => "There is no site at this address.",
            COREWEBVIEW2_WEB_ERROR_STATUS_DISCONNECTED => "You are offline.",
            COREWEBVIEW2_WEB_ERROR_STATUS_TIMEOUT => "The site took too long to answer.",
            COREWEBVIEW2_WEB_ERROR_STATUS_CANNOT_CONNECT | COREWEBVIEW2_WEB_ERROR_STATUS_SERVER_UNREACHABLE => "The site isn’t answering.",
            COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_ABORTED | COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_RESET => "The connection was cut.",
            COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_COMMON_NAME_IS_INCORRECT | COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_EXPIRED | COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_REVOKED | COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_IS_INVALID => "The connection to this site isn’t secure, so Aphelion didn’t open it.",
            _ => "The page couldn’t be loaded.",
        };
        let to = self.0.heading.borrow().clone();
        if bad && app::own_device(&to) && !self.tor() {
            let (id, v) = (unsafe { num::<u64>(|p| a.NavigationId(p)) }, self.clone());
            return later(0.12, move || if v.0.nav.get() == id && !v.0.closed.get() { *v.0.own.borrow_mut() = Some(v.url()); v.write(&pages::own_device(&v.url())) });
        }
        let real = url::Url::parse(&to).ok().and_then(|u| u.host_str().map(String::from)).unwrap_or_default();
        let known = if self.0.env.route == Route::Lookups { lookup::why(&real) } else { None };
        if known == Some(lookup::Why::Local) { self.ask_local() }
        let look = look && self.0.env.route == Route::Normal && crate::meter::helps(&to);
        let why = match self.0.env.route { Route::Normal => None, Route::Lookups => known.map(|k| k.text()), Route::Tor => crate::tor::why().or_else(|| net::is_onion(&real).then_some(crate::tor::NO_ONION)).map(String::from) }.unwrap_or_else(|| why.into());
        // Going somewhere else cuts off the page before it. That isn't an error, and its message would land on the new page.
        // The engine can say about our own words as well that the page failed.
        let (id, to, v) = (unsafe { num::<u64>(|p| a.NavigationId(p)) }, to, self.clone());
        later(0.12, move || if v.0.nav.get() == id && !v.0.closed.get() && v.0.answered.replace(id) != id { if crate::meter::cut_off(&v, &to, v.0.private, v.0.env.route == Route::Normal) { return } v.failed(&to, &why, look); if look { crate::meter::explain(&v, &to, lost, v.0.private) } });
    }
    /// The secure address is on its way. When there is nothing behind it, the page opens at this one.
    fn may_go_back(&self, plain: String) {
        let began = std::time::Instant::now();
        *self.0.plain.borrow_mut() = Some((plain.clone(), began));
        // Some sites never answer at all on the secure address.
        let v = self.clone();
        later(7.0, move || if !v.0.closed.get() && v.0.plain.borrow().as_ref().is_some_and(|p| p.1 == began) && !v.0.private { v.no_secure(plain) });
    }
    /// A site without a secure connection: opened after all in a normal window. A private one says so and leaves it to you.
    fn no_secure(&self, url: String) {
        self.0.plain.borrow_mut().take();
        if self.0.closed.get() { return }
        // Through Tor the last computer on the way could make the secure address fail just for this, so there you decide.
        if !self.0.private && !self.tor() { app::let_plain(&url, false, None); return self.load(&url) }
        if let Some(t) = self.win().and_then(|w| w.tab_of(self)) { *t.plain.borrow_mut() = host(&url) }
        *self.0.warn.borrow_mut() = url.clone();
        self.load(&url);
    }
    /// Words of Aphelion in the place of the page at this address, whose engine is gone. "Try again" is a link to the same address.
    pub fn instead(&self, url: &str, html: &str) {
        *self.0.shut.borrow_mut() = url.into();
        if let Some(w) = self.win() { w.on_url(self, url.into()) }
        let html = hstr(html);
        self.when(move |l| unsafe { let _ = l.web.NavigateToString(&html); });
    }
    /// Ends the engine under a page that doesn't answer. `on_died` hears about it, and the page loads again.
    pub fn cut_short(&self) { self.when(|l| unsafe { let _ = l.web.CallDevToolsProtocolMethod(w!("Page.crash"), w!("{}"), &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_, _| Ok(())))); }) }
    /// A page of Aphelion in the place of the one at this address, which couldn't be opened.
    pub fn stand_in(&self, _url: &str, html: &str) { self.0.game.set(true); self.write(html) }
    /// The window stays the same one. So the rules of the page before still count, and the scripts take over its mark (pages::error), or none of them would run.
    /// What its scripts gave a name stays as well, and a second game couldn't start in there. So a game that is on is never written over: it also lasts when the address fails once more.
    fn write(&self, html: &str) {
        self.run(&format!("(h=>{{if(document.documentElement?.dataset.game)return;const mark=t=>t?.match(/'nonce-([^']+)'/)?.[1],was=mark(document.querySelector('meta[http-equiv=Content-Security-Policy]')?.content),is=mark(h);if(was&&is)h=h.split(is).join(was);document.open();document.write(h);document.close()}})({})", Value::from(html)), false)
    }
    fn failed(&self, url: &str, why: &str, look: bool) {
        if let Some(t) = self.win().and_then(|w| w.tab_of(self)) { t.broken.set(true) }
        self.write(&pages::error(url, why, look));
    }

    fn received(&self, a: &ICoreWebView2WebMessageReceivedEventArgs, frame: Option<ICoreWebView2Frame2>) {
        let main = frame.is_none();
        #[derive(serde::Deserialize)]
        struct Msg { c: String, a: String, #[serde(default)] v: String }
        let (from, body) = unsafe { (text(|p| a.Source(p)), text(|p| a.WebMessageAsJson(p))) };
        let Ok(m) = serde_json::from_str::<Msg>(&body) else { return };
        let v = self.clone();
        // After the engine is done with this event, because some answers close the page that asked.
        later(0.0, move || {
            let Some(w) = v.win().filter(|_| !v.0.closed.get()) else { return };
            match (m.c.as_str(), m.a.as_str()) {
                ("pc", "down") => {
                    if m.v == "1" { w.shell.middle.set(Some(std::time::Instant::now())) }
                    w.page_clicked(&v);
                    w.beside_peek(Some(&v));
                }
                ("pc", "tint") if main => w.on_tint(&v, hex(&m.v)),
                ("aphelionwatch", what @ ("look" | "names")) => v.hide(frame, what, &m.v),
                // Counted where they are blocked, which is exact.
                ("aphelionwatch", "failed") => {}
                // What was stopped got an answer from Aphelion itself, so the page saw that as well.
                ("aphelionwatch", "seen") => m.v.split(' ').take(200).filter(|u| !v.0.stopped.borrow().contains(&host(u))).for_each(|u| w.seen(&v, u, false)),
                (c, act) => w.on_message(&v, from.starts_with("aphelion://"), main, &host(&from), c, act, &m.v),
            }
        });
    }

    fn opened(&self, a: ICoreWebView2NewWindowRequestedEventArgs) -> Result<()> {
        unsafe {
            let url = text(|p| a.Uri(p));
            a.SetHandled(true)?;
            #[cfg(feature = "drive")]
            println!("asks for a window: {} | at {} | clicked {} | frame {:?} | spare {} | closed {}", url.chars().take(90).collect::<String>(), self.url().chars().take(90).collect::<String>(), flag(|p| a.IsUserInitiated(p)), a.cast::<ICoreWebView2NewWindowRequestedEventArgs3>().and_then(|a| a.OriginalSourceFrameInfo()).map(|f| text(|p| f.Source(p))).map_err(|e| e.code()), spare().is_some_and(|v| v.same(self)), self.0.closed.get());
            // Windows nobody clicked for stay closed.
            if !flag(|p| a.IsUserInitiated(p)) && !crate::ext::is_page(&self.url()) || url.starts_with("aphelion:") || url.starts_with("file:") { return Ok(()) }
            let Some(w) = self.win() else { return Ok(()) };
            // A link for another app needs no tab. A frame asks in its own name.
            if net::for_app(&url).is_some() {
                let from = a.cast::<ICoreWebView2NewWindowRequestedEventArgs3>().and_then(|a| a.OriginalSourceFrameInfo()).map(|f| text(|p| f.Source(p))).unwrap_or_default();
                let (v, who) = (self.clone(), if from.starts_with("http") { host(&from) } else { host(&self.url()) });
                later(0.0, move || if !v.0.closed.get() { w.open_app(&v, &who, &url, true) });
                return Ok(());
            }
            let (ctrl, shift) = (GetKeyState(VK_CONTROL.0 as i32) < 0, GetKeyState(VK_SHIFT.0 as i32) < 0);
            let behind = ctrl || w.shell.middle.take().is_some_and(|t| t.elapsed().as_millis() < 1500);
            // Shift and a click: only a look.
            let sized = a.WindowFeatures().is_ok_and(|f| flag(|p| f.HasSize(p)));
            if shift && !behind && !sized && url.starts_with("http") && !net::signs_in(&host(&url)) {
                let me = self.clone();
                // From a website the engine goes on with its own request, with what a form sent in it.
                let made = if self.url().starts_with("http") { Some((Popup { wait: a.GetDeferral()?, args: a, env: self.0.env.clone() }, crate::profile::get(self.0.profile))) } else { None };
                later(0.0, move || {
                    let tor = w.tor.get();
                    w.peek(&url, &me, made.map(|(p, from)| (from.id, Box::new(move |shell: &Shell| View::make(shell, tor, &from, Some(p))) as Box<dyn FnOnce(&Shell) -> View>)));
                });
                return Ok(());
            }
            if behind || self.url().starts_with("aphelion:") || crate::ext::is_page(&self.url()) {
                later(0.0, move || drop(w.new_tab(&url, !behind || shift)));
                return Ok(());
            }
            if self.tor() { crate::tor::soon(&url) }
            // One that comes with a size isn't meant to be a tab.
            let size = a.WindowFeatures().ok().filter(|f| flag(|p| f.HasSize(p))).map(|f| (num::<u32>(|p| f.Width(p)) as f64, num::<u32>(|p| f.Height(p)) as f64));
            let me = self.clone();
            let (p, from) = (Popup { wait: a.GetDeferral()?, args: a, env: self.0.env.clone() }, crate::profile::get(self.0.profile));
            later(0.0, move || {
                w.popup(&url, &me, size, from.id, |shell| View::make(shell, w.tor.get(), &from, Some(p)));
            });
            Ok(())
        }
    }

    /// Camera and microphone: Aphelion asks once per site and remembers.
    fn permission(&self, a: ICoreWebView2PermissionRequestedEventArgs) -> Result<()> {
        unsafe {
            // Through Tor a site gets nothing that this computer would have to be asked for.
            if self.tor() { return a.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY) }
            let kind = match num(|p| a.PermissionKind(p)) {
                COREWEBVIEW2_PERMISSION_KIND_CAMERA => "camera",
                COREWEBVIEW2_PERMISSION_KIND_MICROPHONE => "microphone",
                // Aphelion has its own notifications, and a hidden location stays hidden.
                COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS => return a.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY),
                COREWEBVIEW2_PERMISSION_KIND_GEOLOCATION if self.0.private => return a.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY),
                COREWEBVIEW2_PERMISSION_KIND_GEOLOCATION => "location",
                _ => return Ok(()),
            };
            if let Ok(a) = a.cast::<ICoreWebView2PermissionRequestedEventArgs3>() { a.SetSavesInProfile(false)? }
            let (site, wait, v) = (host(&text(|p| a.Uri(p))), a.GetDeferral()?, self.clone());
            later(0.0, move || {
                let answer = { let v = v.clone(); move |yes: bool| {
                    if yes && kind != "location" { v.0.recording.set(true) }
                    let _ = a.SetState(if yes { COREWEBVIEW2_PERMISSION_STATE_ALLOW } else { COREWEBVIEW2_PERMISSION_STATE_DENY });
                    let _ = wait.Complete();
                } };
                match v.win() { Some(w) => w.permission(w.tab_of(&v).map(|t| t.id), &site, kind, Box::new(answer)), None => answer(false) }
            });
            Ok(())
        }
    }

    fn downloads(&self, a: ICoreWebView2DownloadStartingEventArgs) -> Result<()> {
        unsafe {
            a.SetHandled(true)?;
            self.0.download.set(true);
            let op = a.DownloadOperation()?;
            let given = text(|p| a.ResultFilePath(p));
            let path = app::download_path(given.rsplit(['\\', '/']).next().unwrap_or(""));
            if !app::pref_on("ask_save") {
                let done = self.download_to(&a, op, &path);
                if let Some(w) = self.win() { app::only_download(&w, self) }
                return done;
            }
            let (v, wait) = (self.clone(), a.GetDeferral()?);
            later(0.0, move || {
                match v.win().and_then(|w| w.shell.pick_save(&path)) { Some(p) => { let _ = v.download_to(&a, op, &p); } None => { let _ = a.SetCancel(true); } }
                let _ = wait.Complete();
                if let Some(w) = v.win() { app::only_download(&w, &v) }
            });
            Ok(())
        }
    }
    fn download_to(&self, a: &ICoreWebView2DownloadStartingEventArgs, op: ICoreWebView2DownloadOperation, path: &str) -> Result<()> {
        unsafe {
            a.SetResultFilePath(&hstr(path))?;
            let from = text(|p| op.Uri(p));
            let id = app::download_started(self.0.private, path, &from);
            super::came_by(id, path, &from, self.0.private, (self.0.profile, self.tor()));
            let o = op.clone();
            let mut last = std::time::Instant::now();
            op.add_BytesReceivedChanged(&BytesReceivedChangedEventHandler::create(Box::new(move |_, _| {
                let (got, all) = (num::<i64>(|p| o.BytesReceived(p)) as f64, num::<i64>(|p| o.TotalBytesToReceive(p)) as f64);
                if last.elapsed().as_millis() > 90 || got == all { last = std::time::Instant::now(); app::download_moved(id, got, all) }
                Ok(())
            })), &mut 0)?;
            let (o, me) = (op.clone(), Rc::downgrade(&self.0));
            op.add_StateChanged(&StateChangedEventHandler::create(Box::new(move |_, _| {
                let state = num(|p| o.State(p));
                if state == COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS { return Ok(()) }
                let (done, why, again) = (state == COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED, num(|p| o.InterruptReason(p)), flag(|p| o.CanResume(p)));
                let me = me.clone();
                later(0.0, move || {
                    let w = me.upgrade().map(View).and_then(|v| v.win());
                    let end = if done { app::End::Done } else if matches!(why, COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_CANCELED | COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_PAUSED | COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_SHUTDOWN) { app::End::Stopped } else { app::End::Failed(broke(why).into()) };
                    app::download_ended(w, id, end);
                    if done || !again { super::forget_download(id) }
                });
                Ok(())
            })), &mut 0)?;
            super::keep_download(id, op, self.clone());
            Ok(())
        }
    }

    // ── blocking and Aphelion's own pages ──

    /// Whether scripts, pictures and all else a page gets go past the blocker on their way. The pages themselves always do.
    fn look_at(&self, web: &ICoreWebView2_22, on: bool) {
        if self.0.looks.replace(on) == on { return }
        for k in [COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_PING] {
            // SAFETY: a view of this thread, that is still there.
            unsafe { let _ = if on { web.AddWebResourceRequestedFilterWithRequestSourceKinds(w!("http*"), k, COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL) } else { web.RemoveWebResourceRequestedFilterWithRequestSourceKinds(w!("http*"), k, COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL) }; }
        }
    }
    fn requested(&self, a: &ICoreWebView2WebResourceRequestedEventArgs) -> Result<()> {
        unsafe {
            let url = text(|p| a.Request().and_then(|r| r.Uri(p)));
            if let Some(name) = url.strip_prefix("aphelion://") {
                // Only when Aphelion itself is on screen, never inside a website.
                if !self.0.heading.borrow().starts_with("aphelion:") { return Ok(()) }
                let name = name.split(['?', '#']).next().unwrap_or("").trim_end_matches('/').to_string();
                let Some(w) = self.win() else { return Ok(()) };
                let private = w.private && name != "dev";
                let playing = if matches!(&*name, "newtab" | "journey") { app::playing_json(private) } else { Value::Null };
                if !private && let Some(data) = pages::portrait(&name) {
                    let Some(l) = self.env() else { return Ok(()) };
                    let r = l.CreateWebResourceResponse(SHCreateMemStream(Some(data)).as_ref(), 200, w!("OK"), w!("Content-Type: image/webp\r\nCache-Control: max-age=86400"))?;
                    return a.SetResponse(&r);
                }
                if name == "font" {
                    let Some(l) = self.env() else { return Ok(()) };
                    let r = l.CreateWebResourceResponse(SHCreateMemStream(Some(crate::ui::FONT)).as_ref(), 200, w!("OK"), w!("Content-Type: font/ttf\r\nAccess-Control-Allow-Origin: *\r\nCache-Control: max-age=86400"))?;
                    return a.SetResponse(&r);
                }
                if name == "opening" {
                    let Some(l) = self.env() else { return Ok(()) };
                    let r = l.CreateWebResourceResponse(SHCreateMemStream(Some(pages::OPENING)).as_ref(), 200, w!("OK"), w!("Content-Type: video/mp4\r\nAccess-Control-Allow-Origin: *\r\nCache-Control: no-store"))?;
                    return a.SetResponse(&r);
                }
                if name == "picture" && !private && let Ok(d) = std::fs::read(pages::picture_at()) {
                    let Some(l) = self.env() else { return Ok(()) };
                    let r = l.CreateWebResourceResponse(SHCreateMemStream(Some(&d)).as_ref(), 200, w!("OK"), w!("Content-Type: image/jpeg\r\nCache-Control: max-age=86400"))?;
                    return a.SetResponse(&r);
                }
                let html = app::with(|x| pages::render(&name, &x.store.borrow(), private, w.tor.get(), w.bare_pages.get(), w.stopped.get(), playing));
                let (code, body) = html.map_or_else(|| (404, pages::nowhere(&name).unwrap_or_default()), |h| (200, h));
                let Some(l) = self.env() else { return Ok(()) };
                let r = l.CreateWebResourceResponse(SHCreateMemStream(Some(body.as_bytes())).as_ref(), code, if code == 200 { w!("OK") } else { w!("Not Found") }, w!("Content-Type: text/html; charset=utf-8\r\nCache-Control: no-store"))?;
                return a.SetResponse(&r);
            }
            let page = self.0.heading.borrow().clone();
            let (own, there) = (host(&page), host(&url));
            let what = num(|p| a.ResourceContext(p));
            let main = what == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT && url.split('#').next() == Some(&*page);
            // Sites have to ask before they reach your router, your printer or this computer.
            if !main && page.starts_with("http") && net::is_local(&there) && !net::is_local(&own) && app::pref_on("local") && self.win().and_then(|w| w.may(&own, net::LOCAL)) != Some(true) {
                self.block(a, &url)?;
                let v = self.clone();
                later(0.0, move || v.ask_local());
                return Ok(());
            }
            if main && *self.0.warn.borrow() == url {
                let Some(l) = self.env() else { return Ok(()) };
                return a.SetResponse(&l.CreateWebResourceResponse(SHCreateMemStream(Some(pages::plain(&url).as_bytes())).as_ref(), 200, w!("OK"), w!("Content-Type: text/html; charset=utf-8\r\nCache-Control: no-store"))?);
            }
            if self.0.send.get() { if let Ok(h) = a.Request().and_then(|r| r.Headers()) { let _ = h.SetHeader(w!("Sec-GPC"), w!("1")); } }
            if self.0.open.get() || main { return Ok(()) }
            let kind = match what {
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT => "script",
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE => "image",
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST | COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH => "xmlhttprequest",
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_PING => "ping",
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT => "subdocument",
                _ => "other",
            };
            match super::blocked(&url, &page, kind, self.0.private, self.tor()) {
                block::Does::Load => {}
                block::Does::Stop => self.block(a, &url)?,
                // Something harmless instead, for sites that stand still without it.
                block::Does::Swap(kind, body) => {
                    self.block(a, &url)?;
                    let Some(l) = self.env() else { return Ok(()) };
                    a.SetResponse(&l.CreateWebResourceResponse(SHCreateMemStream(Some(body)).as_ref(), 200, w!("OK"), &hstr(&format!("Content-Type: {kind}\r\nAccess-Control-Allow-Origin: *\r\nCache-Control: no-store")))?)?;
                }
            }
            Ok(())
        }
    }
    /// Answers in place of the site, and writes it down for the report. Handed over together, so a busy page costs next to nothing.
    fn block(&self, a: &ICoreWebView2WebResourceRequestedEventArgs, url: &str) -> Result<()> {
        self.0.stopped.borrow_mut().insert(host(url));
        let first = { let mut l = self.0.stops.borrow_mut(); if l.len() < 2000 { l.push(url.into()) } l.len() == 1 };
        if first { let v = self.clone(); later(0.3, move || { let all = v.0.stops.take(); if let Some(w) = v.win() { for u in all { w.seen(&v, &u, true) } } }) }
        let Some(l) = self.env() else { return Ok(()) };
        unsafe { a.SetResponse(&refusal(&l, a)?) }
    }
    /// The page wants something on your own network. Asks once, and opens the page again when it may.
    fn ask_local(&self) {
        let Some(w) = self.win() else { return };
        if self.0.wants_home.replace(true) { return }
        let Some(t) = w.tab_of(self) else { return };
        let site = host(&self.0.heading.borrow());
        let (win, id, home) = (Rc::downgrade(&w), t.id, site.clone());
        w.permission(Some(id), &site, net::LOCAL, Box::new(move |yes| if let Some(t) = win.upgrade().filter(|_| yes).and_then(|w| w.tab(id)) {
            net::let_home(&home);
            // Only when you are still there.
            let url = t.url.borrow().clone();
            if crate::store::host_of(&url) == home { if let Some(v) = t.view.borrow().clone() { v.load(&url) } }
        }));
    }
    fn env(&self) -> Option<ICoreWebView2Environment> { self.0.env.made.borrow().clone() }

    /// A page, or a frame in it, asks what is left of ads there.
    fn hide(&self, frame: Option<ICoreWebView2Frame2>, what: &str, v: &str) {
        if self.0.open.get() || app::shows_ads(&host(&self.0.heading.borrow()), self.0.private) { return }
        let Some((url, names)) = (if what == "look" { serde_json::from_str::<String>(v).ok().map(|u| (u, String::new())) } else { serde_json::from_str::<(String, Value)>(v).ok().map(|(u, n)| (u, n.to_string())) }) else { return };
        if what == "look" && frame.is_none() { self.0.spared.borrow_mut().clear() }
        let answer = super::engine(|e| {
            let mut spared = self.0.spared.borrow_mut();
            if names.is_empty() || !spared.contains_key(&url) {
                let (l, not) = block::look(e, &url, block::strict());
                if spared.len() > 200 { spared.clear() }
                spared.insert(url.clone(), not);
                if names.is_empty() { return Some(l) }
            }
            block::more(e, &names, &spared[&url])
        }).flatten();
        let Some(a) = answer else { return };
        // A message, because the engine takes a script for a click of yours, and then every ad could open windows.
        let (say, l) = (hstr(&format!("{{\"__aphelionlook\":{a}}}")), self.0.live.borrow().clone());
        unsafe { let _ = match (frame, l) { (Some(f), _) => f.PostWebMessageAsJson(&say), (None, Some(l)) => l.web.PostWebMessageAsJson(&say), _ => Ok(()) }; }
    }
}
/// The page is sent something, like a form, so opening it again would lose that.
fn sends(a: &ICoreWebView2NavigationStartingEventArgs) -> bool { unsafe { a.RequestHeaders() }.is_ok_and(|h| flag(|p| unsafe { h.Contains(w!("Content-Type"), p) })) }
/// The Global Privacy Control signal for scripts. Requests carry it as well. Not on sites where "Fix this page" was used.
fn signal_js() -> String {
    if !app::pref_on("signal") { return String::new() }
    let not: Vec<String> = app::with(|a| a.store.borrow().fixes()).unwrap_or_default().into_iter().filter(|f| f.1 > 0).map(|f| f.0).collect();
    format!("(()=>{{'use strict';if(!{}[location.hostname.replace(/^www\\./,'')])try{{Object.defineProperty(Navigator.prototype,'globalPrivacyControl',{{get:()=>true,enumerable:true,configurable:true}})}}catch{{}}}})()", pages::sites(&not))
}
fn hex(c: &str) -> Option<crate::ui::Rgb> {
    let h = c.strip_prefix('#').filter(|h| h.len() == 6 && *h != "010203")?;
    let b = |i: usize| u8::from_str_radix(h.get(i..i + 2)?, 16).ok().map(|v| v as f64 / 255.0);
    Some((b(0)?, b(2)?, b(4)?))
}
fn broke(why: COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON) -> &'static str {
    match why {
        COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_FILE_NO_SPACE => "The disk is full",
        COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_FILE_ACCESS_DENIED => "Aphelion can’t write in this folder",
        COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_FILE_MALICIOUS | COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_FILE_BLOCKED_BY_POLICY | COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_FILE_SECURITY_CHECK_FAILED => "Windows says it is unsafe",
        COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_SERVER_FORBIDDEN | COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_SERVER_UNAUTHORIZED => "The site doesn’t allow it",
        COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_SERVER_NO_RANGE | COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_SERVER_BAD_CONTENT | COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_SERVER_UNEXPECTED_RESPONSE => "The site stopped the download",
        _ => "The connection was cut",
    }
}
fn dpi(h: HWND) -> f64 { unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(h) as f64 / 96.0 } }

/// What the engine offers for this place, in Aphelion's words where it has some. The rest keeps the name the engine gave it.
fn engine_lines(all: &ICoreWebView2ContextMenuItemCollection) -> Result<Vec<Line>> {
    let mut out = vec![];
    unsafe {
        for i in 0..num::<u32>(|p| all.Count(p)) {
            let m = all.GetValueAtIndex(i)?;
            let kind = num(|p| m.Kind(p));
            if kind == COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_SEPARATOR { out.push(Line::gap()); continue }
            let name = text(|p| m.Name(p));
            let own = ENGINE.iter().find(|e| e.0 == name).map(|e| e.1.to_string());
            let title = own.unwrap_or_else(|| menu::plain(&text(|p| m.Label(p))));
            if title.is_empty() { continue }
            let what = if kind == COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_SUBMENU { What::Sub(engine_lines(&m.Children()?)?) } else { What::Engine(num(|p| m.CommandId(p))) };
            let mut l = Line::new(&title, &text(|p| m.ShortcutKeyDescription(p)), flag(|p| m.IsEnabled(p)), what);
            l.look.check = flag(|p| m.IsChecked(p));
            out.push(l);
        }
    }
    Ok(out)
}
const ENGINE: &[(&str, &str)] = &[
    ("back", "Back"), ("forward", "Forward"), ("reload", "Reload"), ("saveAs", "Save Page As…"), ("print", "Print…"), ("undo", "Undo"), ("redo", "Redo"), ("cut", "Cut"), ("copy", "Copy"), ("paste", "Paste"),
    ("pasteAndMatchStyle", "Paste as Plain Text"), ("selectAll", "Select All"), ("emoji", "Emoji"), ("copyLinkLocation", "Copy Link"), ("saveLinkAs", "Save Link As…"), ("copyImage", "Copy Image"), ("copyImageLocation", "Copy Image Address"),
    ("saveImageAs", "Save Image As…"), ("copyVideoFrame", "Copy Video Frame"), ("saveMediaAs", "Save As…"), ("loop", "Loop"), ("showAllControls", "Show Controls"), ("addToDictionary", "Add to Dictionary"),
];
/// Everything that was written to a stream in memory.
fn read_all(s: &windows::Win32::System::Com::IStream) -> Option<Vec<u8>> {
    use windows::Win32::System::Com::{STATFLAG_NONAME, STATSTG, STREAM_SEEK_SET};
    unsafe {
        let mut is = STATSTG::default();
        s.Stat(&mut is, STATFLAG_NONAME).ok()?;
        let mut out = vec![0u8; usize::try_from(is.cbSize).ok().filter(|n| *n < 80_000_000)?];
        s.Seek(0, STREAM_SEEK_SET, None).ok()?;
        let mut at = 0;
        while at < out.len() {
            let mut n = 0;
            s.Read(out[at..].as_mut_ptr().cast(), (out.len() - at) as u32, Some(&mut n)).ok().ok()?;
            if n == 0 { return None }
            at += n as usize;
        }
        Some(out)
    }
}
