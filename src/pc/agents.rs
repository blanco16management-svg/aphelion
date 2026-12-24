//! Pages for AI agents. `Aphelion.exe --mcp` has no window: it reads from one pipe what an agent wants, opens the pages out
//! of sight and answers in the other. It shares nothing with the browser you use: no logins, no cookies, no tabs. Only the
//! lists of ads and trackers are the same.
use super::{hstr, later, on_main};
use crate::mcp::{self, Ask, Call, Found, Page};
use crate::{block, net};
use serde_json::Value;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet, VecDeque};
use std::io::{BufRead, Write};
use std::rc::{Rc, Weak};
use std::time::Instant;
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Ole::OleInitialize;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, Interface, PCWSTR, PWSTR, Result, w};

/// How many pages load at the same time, and how many stay ready for the next ones.
const AT_ONCE: usize = 6;
const READY: usize = 4;
/// Seconds: for one page, for one that a search opens by itself, and until everything is put away when nobody asks.
const LONG: f64 = 15.0;
const SHORT: f64 = 9.0;
const REST: f64 = 300.0;
const MOVES_JS: &str = "((d,b)=>[d.readyState,b?b.getElementsByTagName('*').length:0,b?b.textContent.length:0])(document,document.body)";
const NOT_PUBLIC: &str = "it is on this computer or its own network. Agents only get public websites.";
const WALL: &str = "the site wants to check that a person is there. Aphelion doesn't get around that; another page may have the same.";

type Heard<T> = Box<dyn FnOnce(std::result::Result<T, String>)>;
#[derive(Clone, Copy, PartialEq)]
enum Kind { Search, Read { links: bool } }
struct Job { url: String, kind: Kind, limit: f64, then: Heard<Value> }

/// The engine, its pages and what waits for them.
#[derive(Default)]
struct Crew {
    env: RefCell<Option<ICoreWebView2Environment>>,
    begun: Cell<bool>,
    lists: RefCell<Option<adblock::Engine>>,
    queue: RefCell<VecDeque<Job>>,
    all: RefCell<HashMap<u32, Rc<Tab>>>,
    free: RefCell<Vec<Rc<Tab>>>,
    /// Pages on their way, and pages at work.
    coming: Cell<usize>,
    out: Cell<usize>,
    /// Read a moment ago. Agents often come back for the rest.
    kept: RefCell<HashMap<(String, bool), (Instant, Page)>>,
    /// Requests an answer is still wanted for.
    asked: RefCell<HashSet<String>>,
    last: Cell<Option<Instant>>,
}
thread_local!(static CREW: Crew = Crew::default());

fn text(f: impl FnOnce(*mut PWSTR) -> Result<()>) -> String { let mut p = PWSTR::null(); if f(&mut p).is_ok() { take_pwstr(p) } else { String::new() } }
fn num<T: Default>(f: impl FnOnce(*mut T) -> Result<()>) -> T { let mut n = T::default(); let _ = f(&mut n); n }
fn host(u: &str) -> String { url::Url::parse(u).ok().and_then(|u| u.host_str().map(String::from)).unwrap_or_default() }

// ── the two pipes ──

pub fn main() {
    // Hush's folder still has to move, and only the browser itself does that.
    if crate::store::moving() { return eprintln!("Open Aphelion once first.") }
    unsafe {
        let _ = OleInitialize(None);
        let me: HINSTANCE = GetModuleHandleW(None).unwrap().into();
        // Another name than the browser's, so a link that is opened never ends up here. Nobody sees it, but an installer that
        // needs the program closed finds it.
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(asked), hInstance: me, lpszClassName: w!("AphelionAgents"), ..Default::default() });
        let h = CreateWindowExW(WS_EX_TOOLWINDOW, w!("AphelionAgents"), w!("Aphelion for AI agents"), WS_POPUP, 0, 0, 0, 0, None, None, Some(me), None).expect("message window");
        super::HUB.store(h.0 as isize, std::sync::atomic::Ordering::Relaxed);
    }
    std::thread::spawn(|| {
        let (mut from, mut line) = (std::io::stdin().lock(), vec![]);
        while from.read_until(b'\n', &mut line).is_ok_and(|n| n > 0) {
            let l = String::from_utf8_lossy(&std::mem::take(&mut line)).into_owned();
            on_main(move || hear(&l));
        }
        // The agent has left.
        on_main(leave);
    });
    let mut m = MSG::default();
    unsafe { while GetMessageW(&mut m, None, 0, 0).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); } }
}
unsafe extern "system" fn asked(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_QUERYENDSESSION => LRESULT(1),
        WM_CLOSE => { leave(); LRESULT(0) }
        WM_ENDSESSION => { if wp.0 != 0 { leave() } LRESULT(0) }
        _ => unsafe { super::hub_proc(h, m, wp, lp) },
    }
}
fn leave() {
    close();
    unsafe { let _ = TerminateProcess(GetCurrentProcess(), 0); }
}
fn say(v: &Value) {
    let mut to = std::io::stdout().lock();
    if writeln!(to, "{v}").and_then(|_| to.flush()).is_err() { drop(to); leave() }
}
fn hear(line: &str) {
    match mcp::hear(line) {
        Ask::Nothing => {}
        Ask::Say(v) => say(&v),
        Ask::Drop(id) => CREW.with(|c| { c.asked.borrow_mut().remove(&id.to_string()); }),
        Ask::Work { id, new, call } => {
            let key = id.to_string();
            CREW.with(|c| { c.asked.borrow_mut().insert(key.clone()); c.last.set(Some(Instant::now())) });
            work(call, move |r| {
                if CREW.with(|c| c.asked.borrow_mut().remove(&key)) { say(&mcp::done(&id, new, r)) }
                CREW.with(|c| c.last.set(Some(Instant::now())));
                later(REST + 1.0, rest);
            });
        }
    }
}
/// Nobody asked for a while, so the engine goes and its memory with it. The next question starts it again.
fn rest() { if CREW.with(|c| c.asked.borrow().is_empty() && c.last.get().is_some_and(|t| t.elapsed().as_secs_f64() >= REST)) { close() } }
fn close() {
    CREW.with(|c| {
        for t in c.all.take().into_values() { let _ = unsafe { t.ctl.Close() }; }
        c.free.take(); c.env.take(); c.lists.take(); c.kept.take();
        c.begun.set(false); c.out.set(0); c.coming.set(0);
    })
}

// ── searching and reading ──

fn work(call: Call, done: impl FnOnce(std::result::Result<String, String>) + 'static) {
    match call {
        Call::Read { urls, find, from, max, links } => read_all(urls, links, LONG, move |all| done(mcp::pages(&all, &find, from, max))),
        Call::Search { words, count, read, since, max } => search(words.clone(), since, false, Box::new(move |r| match r {
            Err(e) => done(Err(e)),
            Ok((by, mut found)) => {
                found.truncate(count);
                let first = found.iter().take(read).map(|f| f.url.clone()).collect();
                read_all(first, false, SHORT, move |all| done(Ok(mcp::results(&words, by, &found, &all.into_iter().map(|p| p.1).enumerate().collect::<Vec<_>>(), max))));
            }
        })),
    }
}
/// Asks DuckDuckGo, and Bing when that doesn't work. Neither learns who you are.
fn search(words: String, since: Option<char>, again: bool, then: Heard<(&'static str, Vec<Found>)>) {
    let q: String = url::form_urlencoded::byte_serialize(words.as_bytes()).collect();
    let (by, url) = if again {
        ("Bing", format!("https://www.bing.com/search?q={q}{}", match since { Some('d') => "&filters=ex1%3a%22ez1%22", Some('w') => "&filters=ex1%3a%22ez2%22", Some('m') => "&filters=ex1%3a%22ez3%22", _ => "" }))
    } else { ("DuckDuckGo", format!("https://html.duckduckgo.com/html/?q={q}{}", since.map(|c| format!("&df={c}")).unwrap_or_default())) };
    open(Job { url, kind: Kind::Search, limit: SHORT, then: Box::new(move |r| {
        let list = |v: &Value| v["r"].as_array().map(|l| l.iter().map(|r| {
            let s = |i: usize| r[i].as_str().unwrap_or("").to_string();
            Found { title: s(0), url: net::clean(&s(1)).unwrap_or(s(1)), about: s(2) }
        }).collect::<Vec<_>>()).unwrap_or_default();
        match r {
            Ok(v) if !list(&v).is_empty() || v["none"] == true => then(Ok((by, list(&v)))),
            _ if !again => search(words, since, true, then),
            Ok(_) => then(Err("The search engines didn't answer with results. Try again in a moment, or `read` an address you know.".into())),
            Err(e) => then(Err(format!("Couldn't search: {e}"))),
        }
    }) });
}
type Answers = Vec<(String, std::result::Result<Page, String>)>;
/// All at the same time. The answers are in the order that was asked.
fn read_all(urls: Vec<String>, links: bool, limit: f64, then: impl FnOnce(Answers) + 'static) {
    if urls.is_empty() { return then(vec![]) }
    let all = Rc::new(RefCell::new(urls.iter().map(|u| (u.clone(), None)).collect::<Vec<_>>()));
    let then = Rc::new(Cell::new(Some(then)));
    for (i, u) in urls.into_iter().enumerate() {
        let (all, then) = (all.clone(), then.clone());
        read(u, links, limit, Box::new(move |r| {
            all.borrow_mut()[i].1 = Some(r);
            let whole = all.borrow().iter().all(|p| p.1.is_some());
            if whole && let Some(f) = then.take() { f(all.take().into_iter().filter_map(|(u, r)| Some((u, r?))).collect()) }
        }));
    }
}
fn read(url: String, links: bool, limit: f64, then: Heard<Page>) {
    let Ok(mut u) = url::Url::parse(&url) else { return then(Err("that isn't an address.".into())) };
    if !matches!(u.scheme(), "http" | "https") || !u.username().is_empty() || u.password().is_some() { return then(Err("only addresses that begin with https:// or http:// work.".into())) }
    if net::is_local(u.host_str().unwrap_or("")) { return then(Err(NOT_PUBLIC.into())) }
    // Some sites keep a whole address behind the #.
    if !u.fragment().is_some_and(|f| f.starts_with('/') || f.starts_with('!')) { u.set_fragment(None) }
    let url = net::clean(u.as_str()).unwrap_or(u.into());
    let key = (url.clone(), links);
    if let Some(p) = CREW.with(|c| c.kept.borrow().get(&key).filter(|k| k.0.elapsed().as_secs_f64() < REST).map(|k| k.1.clone())) { return later(0.0, move || then(Ok(p))) }
    open(Job { url, kind: Kind::Read { links }, limit, then: Box::new(move |r| {
        let v = match r { Ok(v) => v, Err(e) => return then(Err(e)) };
        let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
        let (what, text) = (s("k"), s("x"));
        if what == "application/pdf" { return then(Err("it is a PDF. Aphelion only reads web pages for agents.".into())) }
        if ["image/", "video/", "audio/"].iter().any(|k| what.starts_with(k)) { return then(Err(format!("it is a file ({what}), not a page."))) }
        if v["w"] == true { return then(Err(WALL.into())) }
        // The engine's own page, because the server sent none.
        if s("u").starts_with("chrome-error:") { return then(Err(format!("the server answered with error {}.", v["code"]))) }
        let mut note = vec![];
        if let Some(n) = v["code"].as_i64().filter(|n| *n >= 400) { note.push(format!("The server answered with error {n}.")) }
        if v["late"] == true { note.push("It hadn't finished loading, so something may be missing.".into()) }
        let p = Page { url: s("u"), title: s("t"), date: s("d"), text, note: note.join(" ") };
        if note.is_empty() {
            CREW.with(|c| {
                let mut k = c.kept.borrow_mut();
                k.retain(|_, p| p.0.elapsed().as_secs_f64() < REST);
                if k.len() < 60 { k.insert(key, (Instant::now(), p.clone())); }
            })
        }
        then(Ok(p))
    }) });
}

// ── the engine ──

fn open(job: Job) { CREW.with(|c| c.queue.borrow_mut().push_back(job)); pump() }
/// Gives waiting work to free pages, and makes more of them while there is too much of it.
fn pump() {
    CREW.with(|c| {
        if c.queue.borrow().is_empty() { return }
        let Some(env) = c.env.borrow().clone() else { return begin() };
        while c.out.get() < AT_ONCE && !c.queue.borrow().is_empty() {
            let Some(t) = c.free.borrow_mut().pop() else { break };
            let job = c.queue.borrow_mut().pop_front();
            c.out.set(c.out.get() + 1);
            if let Some(j) = job { t.go(j) }
        }
        while c.coming.get() < c.queue.borrow().len() && c.coming.get() + c.out.get() < AT_ONCE {
            c.coming.set(c.coming.get() + 1);
            if let Err(e) = Tab::make(&env) { c.coming.set(c.coming.get() - 1); return fail(&e) }
        }
    })
}
/// Without an engine nothing can be answered.
fn fail(e: &windows::core::Error) {
    let all = CREW.with(|c| { c.begun.set(c.env.borrow().is_some()); c.queue.take() });
    for j in all { (j.then)(Err(format!("Aphelion's web engine didn't start: {e}"))) }
}
fn begin() {
    if CREW.with(|c| c.begun.replace(true)) { return }
    std::thread::spawn(|| { let e = block::load(&block::texts(), true); on_main(move || CREW.with(|c| if c.begun.get() { *c.lists.borrow_mut() = Some(e) })) });
    let asked = unsafe {
        let o = CoreWebView2EnvironmentOptions::default();
        // Nobody looks, so there are no pictures, and pages out of sight work as fast as any other.
        o.set_additional_browser_arguments("--blink-settings=imagesEnabled=false --mute-audio --disable-background-timer-throttling --disable-renderer-backgrounding --disable-backgrounding-occluded-windows".into());
        let o: ICoreWebView2EnvironmentOptions = o.into();
        // An older Aphelion may still work for another agent, and one folder can't have two kinds of engine.
        let dir = crate::store::data_dir().join("agents").join(crate::pages::VERSION);
        let _ = std::fs::create_dir_all(&dir);
        CreateCoreWebView2EnvironmentWithOptions(PCWSTR::null(), &hstr(&dir.display().to_string()), &o, &CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(|r, env| {
            if let Err(e) = r { fail(&e); return Ok(()) }
            CREW.with(|c| *c.env.borrow_mut() = env);
            pump();
            Ok(())
        })))
    };
    if let Err(e) = asked { fail(&e) }
}

// ── a page ──

struct Tab {
    id: u32,
    ctl: ICoreWebView2Controller,
    web: ICoreWebView2,
    job: RefCell<Option<Job>>,
    /// Counts the jobs, so whatever still comes for an old one is known.
    run: Cell<u32>,
    nav: Cell<u64>,
    url: RefCell<String>,
    began: Cell<Instant>,
    loaded: Cell<Option<Instant>>,
    code: Cell<i32>,
    /// What it looked like last time, and how often it was the same.
    was: RefCell<(Value, u32)>,
    asking: Cell<bool>,
    /// The best answer so far, and one that only waits for `checks`.
    best: RefCell<Option<Value>>,
    held: RefCell<Option<Value>>,
    /// The sites it went through, and how many of those are still being looked up.
    hosts: RefCell<HashSet<String>>,
    checks: Cell<u32>,
    /// The address without a secure connection, when the secure one is tried first.
    plain: RefCell<Option<String>>,
    /// Data the page has asked for and doesn't have yet.
    calls: RefCell<HashSet<String>>,
}

/// Listens to one engine event. The page is only held weakly, so closed ones go away.
macro_rules! on {
    ($me:expr, $from:expr, $add:ident, $handler:ident, |$v:ident, $a:ident| $do:block) => {{
        let me = Rc::downgrade($me);
        $from.$add(&$handler::create(Box::new(move |_, args| { if let (Some($v), Some($a)) = (me.upgrade(), args) { $do } Ok(()) })), &mut 0)?;
    }};
}
impl Tab {
    fn make(env: &ICoreWebView2Environment) -> Result<()> {
        unsafe {
            let e10: ICoreWebView2Environment10 = env.cast()?;
            let o = e10.CreateCoreWebView2ControllerOptions()?;
            // Kept in memory only, and apart from everything you do.
            o.SetIsInPrivateModeEnabled(true)?;
            e10.CreateCoreWebView2ControllerWithOptions(HWND_MESSAGE, &o, &CreateCoreWebView2ControllerCompletedHandler::create(Box::new(|r, ctl| {
                CREW.with(|c| c.coming.set(c.coming.get().saturating_sub(1)));
                match r.and_then(|_| ctl.ok_or_else(|| E_FAIL.into())).and_then(Tab::wire) {
                    Ok(t) => { CREW.with(|c| { c.all.borrow_mut().insert(t.id, t.clone()); c.free.borrow_mut().push(t) }); pump() }
                    Err(e) => fail(&e),
                }
                Ok(())
            })))
        }
    }
    fn wire(ctl: ICoreWebView2Controller) -> Result<Rc<Tab>> {
        unsafe {
            let web = ctl.CoreWebView2()?;
            // High, so that what only loads when you scroll to it loads as well.
            ctl.SetBounds(RECT { left: 0, top: 0, right: 1280, bottom: 3000 })?;
            ctl.SetIsVisible(true)?;
            let s = web.Settings()?;
            s.SetAreHostObjectsAllowed(false)?;
            s.SetIsWebMessageEnabled(false)?;
            s.SetAreDefaultScriptDialogsEnabled(false)?;
            s.SetIsBuiltInErrorPageEnabled(false)?;
            s.SetAreDevToolsEnabled(false)?;
            if let Ok(s) = s.cast::<ICoreWebView2Settings4>() { s.SetIsPasswordAutosaveEnabled(false)?; s.SetIsGeneralAutofillEnabled(false)? }
            // It would tell Microsoft which pages these are, as in a private window.
            if let Ok(s) = s.cast::<ICoreWebView2Settings8>() { s.SetIsReputationCheckingRequired(false)? }
            let t = Rc::new(Tab {
                id: crate::app::next_id(), ctl, web: web.clone(), job: RefCell::default(), run: Cell::new(0), nav: Cell::new(0), url: RefCell::default(), began: Cell::new(Instant::now()), loaded: Cell::new(None), code: Cell::new(0),
                was: RefCell::default(), asking: Cell::new(false), best: RefCell::default(), held: RefCell::default(), hosts: RefCell::default(), checks: Cell::new(0), plain: RefCell::default(), calls: RefCell::default(),
            });
            on!(&t, web, add_NavigationStarting, NavigationStartingEventHandler, |t, a| { t.starting(&a) });
            // Frames hold ads, videos and buttons of other sites, and nothing that is read here.
            on!(&t, web, add_FrameNavigationStarting, NavigationStartingEventHandler, |_t, a| { a.SetCancel(true)? });
            // What was asked for until now belonged to the page before.
            on!(&t, web, add_ContentLoading, ContentLoadingEventHandler, |t, a| { if num(|p| a.NavigationId(p)) == t.nav.get() { t.calls.take(); } });
            on!(&t, web.cast::<ICoreWebView2_2>()?, add_DOMContentLoaded, DOMContentLoadedEventHandler, |t, a| { if num(|p| a.NavigationId(p)) == t.nav.get() { t.look(true) } });
            on!(&t, web, add_NavigationCompleted, NavigationCompletedEventHandler, |t, a| { t.completed(&a) });
            on!(&t, web, add_NewWindowRequested, NewWindowRequestedEventHandler, |_t, a| { a.SetHandled(true)? });
            on!(&t, web, add_PermissionRequested, PermissionRequestedEventHandler, |_t, a| { a.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)? });
            on!(&t, web.cast::<ICoreWebView2_4>()?, add_DownloadStarting, DownloadStartingEventHandler, |t, a| { a.SetCancel(true)?; a.SetHandled(true)?; t.end(Err("it is a file, not a page.".into())) });
            if let Ok(web) = web.cast::<ICoreWebView2_10>() { on!(&t, web, add_BasicAuthenticationRequested, BasicAuthenticationRequestedEventHandler, |_t, a| { a.SetCancel(true)? }); }
            on!(&t, web, add_ProcessFailed, ProcessFailedEventHandler, |t, a| {
                let kind = num(|p| a.ProcessFailedKind(p));
                if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED { gone() } else if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED { t.end(Err("the page crashed.".into())) }
            });
            on!(&t, web, add_WebResourceRequested, WebResourceRequestedEventHandler, |t, a| { t.requested(&a)? });
            on!(&t, web.cast::<ICoreWebView2_2>()?, add_WebResourceResponseReceived, WebResourceResponseReceivedEventHandler, |t, a| {
                if !t.calls.borrow().is_empty() { let u = text(|p| a.Request().and_then(|r| r.Uri(p))); t.calls.borrow_mut().remove(&u); }
            });
            let w22: ICoreWebView2_22 = web.cast()?;
            for k in [COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_PING] {
                w22.AddWebResourceRequestedFilterWithRequestSourceKinds(w!("*"), k, COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL)?;
            }
            Ok(t)
        }
    }

    fn go(self: &Rc<Self>, job: Job) {
        self.run.set(self.run.get() + 1);
        self.best.take(); self.held.take(); self.was.take(); self.hosts.take(); self.calls.take();
        self.began.set(Instant::now()); self.loaded.set(None); self.code.set(0); self.checks.set(0); self.asking.set(false);
        let safe = net::secure(&job.url);
        let url = safe.clone().unwrap_or_else(|| job.url.clone());
        *self.plain.borrow_mut() = safe.map(|_| job.url.clone());
        let limit = job.limit;
        *self.job.borrow_mut() = Some(job);
        self.after(limit, |t| {
            // Whatever is there by now is better than nothing. A page that is stuck doesn't answer that either.
            if t.best.borrow().is_some() { return t.late() }
            t.asking.set(false);
            t.look(true);
            t.after(1.2, |t| t.late());
        });
        if let Err(e) = unsafe { self.web.Navigate(&hstr(&url)) } { self.end(Err(format!("it didn't open: {e}"))) }
    }
    fn late(self: &Rc<Self>) {
        // Its name may still be being looked up. Without that nothing is handed over.
        if self.checks.get() > 0 { self.checks.set(0); return self.end(Err("it took too long.".into())) }
        let best = self.best.take();
        self.end(match best { Some(mut v) => { v["late"] = true.into(); Ok(v) } None => Err("it took too long.".into()) })
    }
    /// Only when it still works on the same thing.
    fn after(self: &Rc<Self>, secs: f64, f: impl FnOnce(&Rc<Tab>) + 'static) {
        let (me, run): (Weak<Tab>, u32) = (Rc::downgrade(self), self.run.get());
        later(secs, move || if let Some(t) = me.upgrade().filter(|t| t.run.get() == run && t.job.borrow().is_some()) { f(&t) });
    }

    fn starting(self: &Rc<Self>, a: &ICoreWebView2NavigationStartingEventArgs) {
        if self.job.borrow().is_none() { return }
        let url = unsafe { text(|p| a.Uri(p)) };
        // Pages that want to open another program stay where they are.
        if !url.starts_with("https://") && !url.starts_with("http://") { let _ = unsafe { a.SetCancel(true) }; return }
        let host = host(&url);
        if net::is_local(&host) { let _ = unsafe { a.SetCancel(true) }; return self.end(Err(NOT_PUBLIC.into())) }
        self.nav.set(unsafe { num(|p| a.NavigationId(p)) });
        *self.url.borrow_mut() = url;
        self.loaded.set(None); self.was.take(); self.calls.take(); self.best.take(); self.held.take(); self.asking.set(false);
        if !self.hosts.borrow_mut().insert(host.clone()) { return }
        // A public name can lead to your own network. Nothing is handed over before that is known.
        self.checks.set(self.checks.get() + 1);
        let (id, run) = (self.id, self.run.get());
        std::thread::spawn(move || {
            let own = std::net::ToSocketAddrs::to_socket_addrs(&(host.trim_matches(['[', ']']), 443)).is_ok_and(|mut l| l.any(|a| net::is_private(a.ip())));
            on_main(move || {
                let Some(t) = CREW.with(|c| c.all.borrow().get(&id).cloned()).filter(|t| t.run.get() == run) else { return };
                t.checks.set(t.checks.get().saturating_sub(1));
                if own { return t.end(Err(NOT_PUBLIC.into())) }
                if t.checks.get() == 0 { let v = t.held.take(); if let Some(v) = v { t.end(Ok(v)) } }
            });
        });
    }
    fn completed(self: &Rc<Self>, a: &ICoreWebView2NavigationCompletedEventArgs) {
        unsafe {
            if self.job.borrow().is_none() || num(|p| a.NavigationId(p)) != self.nav.get() { return }
            let code: i32 = a.cast::<ICoreWebView2NavigationCompletedEventArgs2>().map(|a| num(|p| a.HttpStatusCode(p))).unwrap_or(0);
            self.code.set(code);
            if code == 0 && !num::<BOOL>(|p| a.IsSuccess(p)).as_bool() {
                let why = num(|p| a.WebErrorStatus(p));
                if cfg!(feature = "drive") { eprintln!("no answer from {}: {why:?}", self.url.borrow()) }
                // It goes on to another page.
                if why == COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED { return }
                let plain = self.plain.take();
                if let Some(p) = plain { let _ = self.web.Navigate(&hstr(&p)); return }
                return self.end(Err(match why {
                    COREWEBVIEW2_WEB_ERROR_STATUS_HOST_NAME_NOT_RESOLVED => "there is no site with that name.",
                    COREWEBVIEW2_WEB_ERROR_STATUS_TIMEOUT => "the site didn't answer.",
                    COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_COMMON_NAME_IS_INCORRECT | COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_EXPIRED | COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_REVOKED | COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_IS_INVALID => "its connection isn't safe: something is wrong with its certificate.",
                    _ => "there is no connection to it.",
                }.into()));
            }
        }
        self.loaded.set(Some(Instant::now()));
        self.look(false)
    }
    fn requested(&self, a: &ICoreWebView2WebResourceRequestedEventArgs) -> Result<()> {
        unsafe {
            let what = num(|p| a.ResourceContext(p));
            let url = text(|p| a.Request().and_then(|r| r.Uri(p)));
            if !url.starts_with("http") { return Ok(()) }
            let kind = match what {
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT => "script",
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST | COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH => "xmlhttprequest",
                _ => "",
            };
            let does = if kind.is_empty() || net::is_local(&host(&url)) { block::Does::Stop } else { CREW.with(|c| c.lists.borrow().as_ref().map_or(block::Does::Load, |e| block::check(e, &url, &self.url.borrow(), kind, false))) };
            let Some(env) = CREW.with(|c| c.env.borrow().clone()) else { return Ok(()) };
            match does {
                block::Does::Load => { if kind != "script" && self.job.borrow().is_some() { self.calls.borrow_mut().insert(url); } Ok(()) }
                block::Does::Stop => a.SetResponse(&env.CreateWebResourceResponse(None, 403, w!("Blocked by Aphelion"), w!(""))?),
                block::Does::Swap(kind, body) => a.SetResponse(&env.CreateWebResourceResponse(SHCreateMemStream(Some(body)).as_ref(), 200, w!("OK"), &hstr(&format!("Content-Type: {kind}\r\nAccess-Control-Allow-Origin: *")))?),
            }
        }
    }

    /// `whole`: reads the page. Otherwise it only looks whether anything still changes, which costs nothing.
    fn look(self: &Rc<Self>, whole: bool) {
        let Some(kind) = self.job.borrow().as_ref().map(|j| j.kind) else { return };
        if self.held.borrow().is_some() || self.asking.replace(true) { return }
        let js = match kind { Kind::Search => crate::pages::FOUND_JS.into(), Kind::Read { links } if whole => crate::pages::markdown_js(links), _ => MOVES_JS.into() };
        let (me, run, nav) = (Rc::downgrade(self), self.run.get(), self.nav.get());
        let sent = unsafe { self.web.ExecuteScript(&hstr(&js), &ExecuteScriptCompletedHandler::create(Box::new(move |_, v| {
            if let Some(t) = me.upgrade().filter(|t| t.run.get() == run && t.nav.get() == nav && t.job.borrow().is_some()) { t.asking.set(false); t.saw(kind, whole, serde_json::from_str(&v).unwrap_or(Value::Null)) }
            Ok(())
        }))) };
        if sent.is_err() { self.asking.set(false) }
    }
    fn saw(self: &Rc<Self>, kind: Kind, whole: bool, v: Value) {
        // Seconds since everything had come, and since it was asked for.
        let (done, all) = (self.loaded.get().map_or(-1.0, |t| t.elapsed().as_secs_f64()), self.began.get().elapsed().as_secs_f64());
        let again = || self.after(0.1, |t| t.look(false));
        if kind == Kind::Search {
            let found = v["r"].as_array().is_some_and(|l| !l.is_empty());
            return if v["none"] == true || v["w"] == true || found && v["s"] != "loading" || done > 1.5 { self.end(Ok(v)) } else { again() };
        }
        if whole {
            let (n, wall) = (v["x"].as_str().map_or(0, str::len), v["w"] == true);
            // The check for robots is for agents too, so there is no point in waiting for it.
            if wall { return self.end(Ok(v)) }
            // An article is whole as soon as it is there. Short pages often still fill up.
            let settled = !self.was.borrow().0.is_null();
            if cfg!(feature = "drive") { eprintln!("{all:.2} s, loaded {done:.2}: {n} letters, article {}, wall {wall}, waits for {}", v["a"], self.calls.borrow().len()) }
            let error = self.code.get() >= 400 && done >= 0.0 || v["u"].as_str().is_some_and(|u| u.starts_with("chrome-error:"));
            if v["a"] == true || settled && (n >= 400 || error) || done > 2.5 { return self.end(Ok(v)) }
            if n > 0 { *self.best.borrow_mut() = Some(v) }
            self.was.borrow_mut().1 = 0;
            return again();
        }
        // A clock or a counter that runs is not a page that still grows.
        let near = |a: &Value, b: &Value| { let (a, b) = (a.as_f64().unwrap_or(-9e9), b.as_f64().unwrap_or(0.0)); (a - b).abs() <= b * 0.01 };
        let same = { let mut w = self.was.borrow_mut(); if w.0[0] == v[0] && near(&w.0[1], &v[1]) && near(&w.0[2], &v[2]) { w.1 += 1 } else { *w = (v, 0) } w.1 };
        // Nothing moves any more: everything has come, or it takes suspiciously long.
        if same >= 2 && done >= 0.0 && (self.calls.borrow().is_empty() || done > 1.5) || same >= 6 && all > 3.0 || done > 3.0 { self.look(true) } else { again() }
    }
    fn end(self: &Rc<Self>, r: std::result::Result<Value, String>) {
        if self.job.borrow().is_none() { return }
        let r = r.map(|mut v| { if v.is_object() { v["code"] = self.code.get().into() } v });
        if let (Ok(v), true) = (&r, self.checks.get() > 0) { *self.held.borrow_mut() = Some(v.clone()); return }
        let Some(job) = self.job.take() else { return };
        self.run.set(self.run.get() + 1);
        CREW.with(|c| {
            c.out.set(c.out.get().saturating_sub(1));
            if c.free.borrow().len() < READY || !c.queue.borrow().is_empty() {
                // So it stops working.
                let _ = unsafe { self.web.Navigate(w!("about:blank")) };
                c.free.borrow_mut().push(self.clone());
            } else {
                c.all.borrow_mut().remove(&self.id);
                // Not from inside one of its own events.
                let ctl = self.ctl.clone();
                later(0.0, move || { let _ = unsafe { ctl.Close() }; });
            }
        });
        (job.then)(r);
        pump()
    }
}
/// The whole engine crashed. What was asked is answered, and the next question starts a new one.
fn gone() {
    let at_work: Vec<Job> = CREW.with(|c| {
        let all = c.all.take();
        c.free.take(); c.env.take();
        c.begun.set(false); c.out.set(0); c.coming.set(0);
        all.into_values().filter_map(|t| t.job.take()).collect()
    });
    for j in at_work { (j.then)(Err("the web engine stopped. Try again.".into())) }
    later(0.3, pump);
}
