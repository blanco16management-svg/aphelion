//! The Mac engine for `crate::agents`: WebKit pages that nobody sees, and the way an agent reaches them.
//! `aphelion --mcp` is only a go-between, because macOS knows one Aphelion: with a second one running out of sight, a click in
//! the Dock would go to that. So it passes on every line to the Aphelion that is open, or starts one without a window.
use super::web::{user_agent, value};
use super::{later, s};
use crate::agents::{self, Tab};
use crate::app;
use block2::{DynBlock, RcBlock};
use dispatch2::DispatchQueue;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{DefinedClass, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::*;
use objc2_foundation::*;
use objc2_web_kit::*;
use serde_json::{Value, json};
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::rc::{Rc, Weak};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;

pub fn on_main(f: impl FnOnce() + Send + 'static) { DispatchQueue::main().exec_async(f) }
fn door() -> PathBuf { crate::store::data_dir().join("agents.sock") }

// ── the go-between ──

/// The way to Aphelion, and what it hasn't answered yet: its id, and the line itself.
#[derive(Default)]
struct Link { to: Option<UnixStream>, open: Vec<(Value, String)> }

pub fn between() {
    if crate::store::moving() { return eprintln!("Open Aphelion once first.") }
    let link = Arc::new(Mutex::new(Link::default()));
    for line in std::io::stdin().lock().split(b'\n').map_while(Result::ok) {
        let line = String::from_utf8_lossy(&line).trim().to_string();
        if line.is_empty() { continue }
        let v: Value = serde_json::from_str(&line).unwrap_or(Value::Null);
        let mut l = link.lock().unwrap();
        if v["method"] == "notifications/cancelled" { let id = &v["params"]["requestId"]; l.open.retain(|o| o.0 != *id) }
        if !v["id"].is_null() && v["method"].is_string() { l.open.push((v["id"].clone(), line.clone())) }
        if l.to.as_mut().is_none_or(|t| writeln!(t, "{line}").is_err()) { reach(&link, &mut l) }
    }
    // The agent has left.
}
/// Finds Aphelion or starts it, and asks again whatever is still open.
fn reach(link: &Arc<Mutex<Link>>, l: &mut Link) {
    l.to = None;
    let Some(mut to) = call() else {
        for (id, _) in l.open.drain(..) { println!("{}", json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": "Aphelion didn't start."}})) }
        return;
    };
    for (_, line) in &l.open { let _ = writeln!(to, "{line}"); }
    let Ok(from) = to.try_clone() else { return };
    l.to = Some(to);
    let link = link.clone();
    std::thread::spawn(move || {
        for line in BufReader::new(from).lines().map_while(Result::ok) {
            let id = serde_json::from_str::<Value>(&line).map_or(Value::Null, |v| v["id"].clone());
            link.lock().unwrap().open.retain(|o| o.0 != id);
            let mut out = std::io::stdout().lock();
            if writeln!(out, "{line}").and_then(|_| out.flush()).is_err() { std::process::exit(0) }
        }
        // Aphelion was closed, perhaps in the middle of something.
        let mut l = link.lock().unwrap();
        l.to = None;
        if !l.open.is_empty() { reach(&link, &mut l) }
    });
}
fn call() -> Option<UnixStream> {
    let at = door();
    if let Ok(s) = UnixStream::connect(&at) { return Some(s) }
    let me = std::env::current_exe().ok()?;
    let quiet = |c: &mut Command| c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).process_group(0).spawn().ok();
    // Through macOS, so that it is Aphelion that asks for things like the camera later on, and not the agent's program.
    match me.ancestors().find(|p| p.extension().is_some_and(|e| e == "app")).filter(|_| std::env::var_os("APHELION_DATA").is_none()) {
        Some(app) => quiet(Command::new("/usr/bin/open").args(["-g", "-j", "-a"]).arg(app).args(["--args", "--agents"]))?,
        None => quiet(Command::new(&me).arg("--agents"))?,
    };
    (0..150).find_map(|_| { std::thread::sleep(Duration::from_millis(100)); UnixStream::connect(&at).ok() })
}

// ── in Aphelion ──

/// The agents that are connected.
static TALKS: LazyLock<Mutex<HashMap<u32, UnixStream>>> = LazyLock::new(Default::default);

/// Waits for agents. Only programs of the same user can get in.
pub fn serve() {
    let at = door();
    let _ = std::fs::remove_file(&at);
    let Ok(l) = UnixListener::bind(&at) else { return };
    let _ = std::fs::set_permissions(&at, std::fs::Permissions::from_mode(0o600));
    std::thread::spawn(move || for (n, s) in l.incoming().map_while(Result::ok).enumerate() {
        let id = n as u32 + 1;
        let Ok(to) = s.try_clone() else { continue };
        TALKS.lock().unwrap().insert(id, to);
        std::thread::spawn(move || {
            for line in BufReader::new(s).lines().map_while(Result::ok) { on_main(move || agents::hear(id, &line)) }
            TALKS.lock().unwrap().remove(&id);
            on_main(move || { agents::left(id); alone() });
        });
    });
    alone();
}
/// Started for an agent, and none is there any more: nobody would know that it still runs.
fn alone() { later(3.0, || if super::HIDDEN.get() && TALKS.lock().unwrap().is_empty() { super::quit() }) }
pub fn say(to: u32, v: &Value) {
    let t = TALKS.lock().unwrap().get(&to).and_then(|t| t.try_clone().ok());
    // Not from here: an agent that doesn't read would keep all of Aphelion waiting.
    if let Some(mut t) = t { let line = format!("{v}\n"); std::thread::spawn(move || { let _ = t.write_all(line.as_bytes()); }); }
}

// ── the engine ──

#[derive(Default)]
struct Engine {
    data: RefCell<Option<Retained<WKWebsiteDataStore>>>,
    /// No pictures, no sound, no letters and no frames: nobody looks.
    plain: RefCell<Option<Retained<WKContentRuleList>>>,
}
thread_local!(static ENGINE: Engine = Engine::default());
const PLAIN: &str = r#"[{"trigger":{"url-filter":".*","resource-type":["image","media","font","ping","popup"]},"action":{"type":"block"}},{"trigger":{"url-filter":".*","resource-type":["document"],"load-context":["child-frame"]},"action":{"type":"block"}}]"#;

pub fn begin() {
    // The lists of ads and trackers are the ones the browser uses.
    app::when_ready("http", || super::compiled(format!("plain-{}", crate::block::version(PLAIN)), || PLAIN.into(), |r| {
        if !agents::wanted() { return }
        if r.is_none() { return agents::fail("its rules are missing.") }
        ENGINE.with(|e| {
            *e.plain.borrow_mut() = r;
            // Kept in memory only, and apart from everything you do.
            *e.data.borrow_mut() = Some(unsafe { WKWebsiteDataStore::nonPersistentDataStore(super::mtm()) });
        });
        agents::ready()
    }));
}
pub fn put_away() { ENGINE.with(|e| { e.data.take(); e.plain.take(); }) }

/// Makes one more page. `agents::made` gets it.
pub fn make() -> Result<(), String> {
    let mtm = super::mtm();
    let (Some(data), Some(plain)) = ENGINE.with(|e| (e.data.borrow().clone(), e.plain.borrow().clone())) else { return Err("it is gone.".into()) };
    let me: Retained<Reader> = unsafe { msg_send![super(Reader::alloc(mtm).set_ivars(OnceCell::new())), init] };
    let (web, window) = unsafe {
        let c = WKWebViewConfiguration::new(mtm);
        c.setWebsiteDataStore(&data);
        let control = WKUserContentController::new(mtm);
        control.addContentRuleList(&plain);
        app::with(|a| for (_, r) in a.plat.rules.borrow().iter() { control.addContentRuleList(r) });
        c.setUserContentController(&control);
        c.setMediaTypesRequiringUserActionForPlayback(WKAudiovisualMediaTypes::All);
        let p = c.preferences();
        p.setJavaScriptCanOpenWindowsAutomatically(false);
        // It would tell Apple about these pages, as in a window with Tor.
        p.setFraudulentWebsiteWarningEnabled(false);
        // High, so that what only loads when you scroll to it loads as well.
        let size = super::draw::rect(-20000.0, -20000.0, 1280.0, 3000.0);
        let web = WKWebView::initWithFrame_configuration(WKWebView::alloc(mtm), super::draw::rect(0.0, 0.0, 1280.0, 3000.0), &c);
        web.setNavigationDelegate(Some(ProtocolObject::from_ref(&*me)));
        web.setUIDelegate(Some(ProtocolObject::from_ref(&*me)));
        web.setCustomUserAgent(Some(&s(&user_agent(false))));
        if web.respondsToSelector(sel!(_setResourceLoadDelegate:)) { let _: () = msg_send![&web, _setResourceLoadDelegate: &*me]; }
        // WebKit rests in pages that can't be seen. This one lies far outside of every screen, and is told not to mind.
        if web.respondsToSelector(sel!(_setWindowOcclusionDetectionEnabled:)) { let _: () = msg_send![&web, _setWindowOcclusionDetectionEnabled: false]; }
        let window = NSWindow::initWithContentRect_styleMask_backing_defer(NSWindow::alloc(mtm), size, NSWindowStyleMask::Borderless, NSBackingStoreType::Buffered, false);
        window.setReleasedWhenClosed(false);
        window.setAlphaValue(0.0);
        window.setIgnoresMouseEvents(true);
        window.setExcludedFromWindowsMenu(true);
        window.setCollectionBehavior(NSWindowCollectionBehavior::Stationary | NSWindowCollectionBehavior::IgnoresCycle | NSWindowCollectionBehavior::CanJoinAllSpaces);
        if let Some(v) = window.contentView() { v.addSubview(&web) }
        window.orderBack(None);
        (web, window)
    };
    let t = Tab::new(Page { web, window, me: me.clone(), there: Cell::new(false) });
    let _ = me.ivars().set(Rc::downgrade(&t));
    later(0.0, move || agents::made(Ok(t)));
    Ok(())
}

pub struct Page { web: Retained<WKWebView>, window: Retained<NSWindow>, /// WebKit only holds it weakly.
    me: Retained<Reader>, /// What it goes to has begun to arrive.
    there: Cell<bool> }
impl Page {
    pub fn go(&self, url: &str) -> Result<(), String> {
        let u = NSURL::URLWithString(&s(url)).ok_or("that isn't an address.")?;
        unsafe { self.web.loadRequest(&NSURLRequest::requestWithURL(&u)) };
        Ok(())
    }
    pub fn stop(&self) { let _ = self.go("about:blank"); }
    pub fn close(&self) {
        unsafe { self.web.stopLoading(); self.web.setNavigationDelegate(None); self.web.setUIDelegate(None) };
        self.web.removeFromSuperview();
        self.window.close();
        let _ = &self.me;
    }
    /// Runs a script in the page, apart from the page's own. False: it didn't even begin.
    pub fn run(&self, js: &str, then: Box<dyn FnOnce(Value)>) -> bool {
        let then = Cell::new(Some(then));
        let done = RcBlock::new(move |r: *mut AnyObject, _: *mut NSError| if let Some(f) = then.take() { f(value(unsafe { r.as_ref() })) });
        unsafe { self.web.evaluateJavaScript_inFrame_inContentWorld_completionHandler(&s(js), None, &WKContentWorld::worldWithName(&s("aphelion"), self.web.mtm()), Some(&done)) };
        true
    }
}

define_class!(
    /// What WebKit tells about a page for an agent.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "AphelionReader"]
    #[ivars = OnceCell<Weak<Tab>>]
    pub struct Reader;

    unsafe impl NSObjectProtocol for Reader {}
    unsafe impl WKUIDelegate for Reader {
        #[unsafe(method(webView:requestMediaCapturePermissionForOrigin:initiatedByFrame:type:decisionHandler:))]
        unsafe fn capture(&self, _v: &WKWebView, _o: &WKSecurityOrigin, _f: &WKFrameInfo, _k: WKMediaCaptureType, done: &DynBlock<dyn Fn(WKPermissionDecision)>) { done.call((WKPermissionDecision::Deny,)) }
    }
    unsafe impl WKNavigationDelegate for Reader {
        #[unsafe(method(webView:decidePolicyForNavigationAction:decisionHandler:))]
        unsafe fn action(&self, _v: &WKWebView, a: &WKNavigationAction, done: &DynBlock<dyn Fn(WKNavigationActionPolicy)>) {
            let may = self.tab().is_some_and(|t| unsafe {
                // Frames hold ads, videos and buttons of other sites, and nothing that is read here. New windows have no use either.
                if !a.targetFrame().is_some_and(|f| f.isMainFrame()) || a.shouldPerformDownload() { return false }
                let url = a.request().URL().and_then(|u| u.absoluteString()).map(|u| u.to_string()).unwrap_or_default();
                // To another place on the same page.
                let bare = |u: &str| u.split('#').next().unwrap_or("").to_string();
                if url.contains('#') && t.page.there.get() && a.navigationType() != WKNavigationType::Reload && bare(&url) == bare(&t.url.borrow()) { return true }
                t.page.there.set(false);
                t.starting(url, t.nav.get() + 1)
            });
            done.call((if may { WKNavigationActionPolicy::Allow } else { WKNavigationActionPolicy::Cancel },));
        }
        #[unsafe(method(webView:decidePolicyForNavigationResponse:decisionHandler:))]
        unsafe fn response(&self, _v: &WKWebView, r: &WKNavigationResponse, done: &DynBlock<dyn Fn(WKNavigationResponsePolicy)>) {
            let (r, main, shows) = unsafe { (r.response(), r.isForMainFrame(), r.canShowMIMEType()) };
            let web = r.downcast_ref::<NSHTTPURLResponse>();
            let attached = web.and_then(|h| h.valueForHTTPHeaderField(ns_string!("Content-Disposition"))).is_some_and(|d| d.to_string().trim_start().to_lowercase().starts_with("attachment"));
            let what = r.MIMEType().map(|m| m.to_string()).unwrap_or_default();
            let mut may = true;
            if let Some(t) = self.tab().filter(|t| main && t.busy()) {
                t.code.set(web.map_or(0, |h| h.statusCode() as i32));
                let why = if what == "application/pdf" { Some("it is a PDF. Aphelion only reads web pages for agents.".into()) }
                    else if ["image/", "video/", "audio/"].iter().any(|k| what.starts_with(k)) { Some(format!("it is a file ({what}), not a page.")) }
                    else if attached || !shows { Some("it is a file, not a page.".into()) } else { None };
                if let Some(why) = why { may = false; t.end(Err(why)) }
            }
            done.call((if may { WKNavigationResponsePolicy::Allow } else { WKNavigationResponsePolicy::Cancel },));
        }
        #[unsafe(method(webView:didCommitNavigation:))]
        unsafe fn commit(&self, _v: &WKWebView, _n: Option<&WKNavigation>) { if let Some(t) = self.tab() { t.page.there.set(true); t.calls.take(); } }
        #[unsafe(method(webView:didFinishNavigation:))]
        unsafe fn finish(&self, _v: &WKWebView, _n: Option<&WKNavigation>) { if let Some(t) = self.tab().filter(|t| t.page.there.get()) { t.loaded() } }
        #[unsafe(method(webView:didFailProvisionalNavigation:withError:))]
        unsafe fn failed(&self, _v: &WKWebView, _n: Option<&WKNavigation>, e: &NSError) {
            // -999: it goes on to another page. 102: Aphelion itself stopped it.
            if matches!(e.code(), -999 | 102 | 204) { return }
            if let Some(t) = self.tab() { t.failed(match e.code() {
                -1003 | -1006 => "there is no site with that name.",
                -1001 => "the site didn't answer.",
                -1206..=-1200 => "its connection isn't safe: something is wrong with its certificate.",
                _ => "there is no connection to it.",
            }) }
        }
        /// It broke off in the middle. What came is still worth a look.
        #[unsafe(method(webView:didFailNavigation:withError:))]
        unsafe fn broke(&self, _v: &WKWebView, _n: Option<&WKNavigation>, e: &NSError) { if e.code() != -999 { if let Some(t) = self.tab() { t.loaded() } } }
        #[unsafe(method(webViewWebContentProcessDidTerminate:))]
        unsafe fn crashed(&self, _v: &WKWebView) { if let Some(t) = self.tab() { t.end(Err("the page crashed.".into())) } }
    }
    impl Reader {
        #[unsafe(method(_webView:navigationDidFinishDocumentLoad:))]
        fn built(&self, _v: &WKWebView, _n: Option<&WKNavigation>) { if let Some(t) = self.tab().filter(|t| t.busy() && t.page.there.get()) { t.look(true) } }
        #[unsafe(method(_webView:requestGeolocationPermissionForOrigin:initiatedByFrame:decisionHandler:))]
        unsafe fn place(&self, _v: &WKWebView, _o: &WKSecurityOrigin, _f: &WKFrameInfo, done: &DynBlock<dyn Fn(WKPermissionDecision)>) { done.call((WKPermissionDecision::Deny,)) }
        // Data the page asks for, so a page that is still filling up is known.
        #[unsafe(method(webView:resourceLoad:didSendRequest:))]
        fn asks(&self, _v: &WKWebView, load: &AnyObject, _r: &NSURLRequest) {
            let kind: isize = unsafe { msg_send![load, resourceType] };
            // Fetch and XMLHttpRequest, as WebKit numbers them.
            if let Some(t) = self.tab().filter(|t| matches!(kind, 4 | 13) && t.busy()) { t.calls.borrow_mut().insert(number(load)); }
        }
        #[unsafe(method(webView:resourceLoad:didCompleteWithError:response:))]
        fn answered(&self, _v: &WKWebView, load: &AnyObject, _e: Option<&NSError>, _r: Option<&NSURLResponse>) { if let Some(t) = self.tab() { t.calls.borrow_mut().remove(&number(load)); } }
    }
);
fn number(load: &AnyObject) -> String { let n: u64 = unsafe { msg_send![load, resourceLoadID] }; n.to_string() }
impl Reader {
    fn tab(&self) -> Option<Rc<Tab>> { self.ivars().get()?.upgrade() }
}

#[cfg(test)]
mod classes {
    /// In a test, a class says when the system doesn't know one of the methods it claims to stand in for.
    #[test]
    fn the_system_knows_every_method() { <super::Reader as objc2::ClassType>::class(); }
}
