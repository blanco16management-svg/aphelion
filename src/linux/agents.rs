//! The Linux engine for `crate::agents`: pages in WebKitGTK that nobody sees.
use super::{later, rules};
use crate::agents::{self, Tab};
use crate::profile::Route;
use gtk4::prelude::*;
use gtk4::{gio, glib};
use serde_json::Value;
use std::cell::{Cell, RefCell};
use std::io::{BufRead, Write};
use std::rc::Rc;
use webkit6::prelude::*;
use webkit6::*;

pub use super::on_main;

/// What reads a page runs apart from the page's own scripts.
const WORLD: &str = "aphelion";
/// Pages out of sight work as fast as any other.
const SLOW: &[&str] = &["HiddenPageDOMTimerThrottlingEnabled", "HiddenPageDOMTimerThrottlingAutoIncreases", "HiddenPageCSSAnimationSuspensionEnabled"];
struct Engine { lists: Vec<UserContentFilter>, data: NetworkSession, web: WebContext }
thread_local! {
    static ENGINE: RefCell<Option<Engine>> = const { RefCell::new(None) };
    static NAV: Cell<u64> = const { Cell::new(0) };
}

pub fn main() {
    if gtk4::init().is_err() { return eprintln!("Aphelion for AI agents needs a desktop: there is no screen here.") }
    std::thread::spawn(|| {
        let (mut from, mut line) = (std::io::stdin().lock(), vec![]);
        while from.read_until(b'\n', &mut line).is_ok_and(|n| n > 0) {
            let l = String::from_utf8_lossy(&std::mem::take(&mut line)).into_owned();
            on_main(move || agents::hear(0, &l));
        }
        // The agent has left.
        on_main(leave);
    });
    glib::MainLoop::new(None, false).run();
}
fn leave() { agents::close(); std::process::exit(0) }
pub fn say(_to: u32, v: &Value) {
    let mut to = std::io::stdout().lock();
    if writeln!(to, "{v}").and_then(|_| to.flush()).is_err() { drop(to); leave() }
}
pub fn put_away() { ENGINE.take(); }

pub fn begin() {
    rules::for_agents(|lists| {
        if !agents::wanted() { return }
        // Kept in memory only, and apart from everything you do.
        ENGINE.set(Some(Engine { lists, data: NetworkSession::new_ephemeral(), web: WebContext::new() }));
        agents::ready();
    });
}
/// Asks for one more page. `agents::made` gets it.
pub fn make() -> Result<(), String> {
    if ENGINE.with_borrow(Option::is_none) { return Err("it is gone.".into()) }
    later(0.0, || agents::made(ENGINE.with_borrow(|e| e.as_ref().map(wire)).ok_or_else(|| "it is gone.".into())));
    Ok(())
}
fn wire(e: &Engine) -> Rc<Tab> {
    let own = UserContentManager::new();
    for f in &e.lists { own.add_filter(f) }
    own.register_script_message_handler("aphelionagent", Some(WORLD));
    own.add_script(&UserScript::for_world("window.webkit.messageHandlers.aphelionagent.postMessage('')", UserContentInjectedFrames::TopFrame, UserScriptInjectionTime::End, WORLD, &[], &[]));
    let set = super::web::settings(Route::Normal);
    super::web::off(&set, SLOW);
    set.set_auto_load_images(false);
    set.set_enable_media(false);
    set.set_enable_media_stream(false);
    set.set_enable_webrtc(false);
    set.set_enable_webgl(false);
    let web = WebView::builder().user_content_manager(&own).settings(&set).network_session(&e.data).web_context(&e.web).is_muted(true).build();
    // High, so that what only loads when you scroll to it loads as well.
    web.measure(gtk4::Orientation::Horizontal, -1);
    web.allocate(1280, 3000, -1, None);
    let t = Tab::new(Page { web: web.clone() });
    macro_rules! on { ($call:ident, |$t:ident $(, $a:pat_param)*| $do:expr, $or:expr) => {{ let me = Rc::downgrade(&t); web.$call(move |_ $(, $a)*| { let Some($t) = me.upgrade() else { return $or }; $do }); }} }
    on!(connect_load_changed, |t, e| {
        let url = t.page.web.uri().map(String::from).unwrap_or_default();
        match e {
            LoadEvent::Started | LoadEvent::Redirected => {
                if e == LoadEvent::Started { NAV.set(NAV.get() + 1) }
                if !t.starting(url, NAV.get()) { let t = t.clone(); later(0.0, move || t.page.web.stop_loading()) }
            }
            LoadEvent::Committed => {
                // What was asked for until now belonged to the page before.
                t.calls.take();
                t.code.set(t.page.web.main_resource().and_then(|r| r.response()).map_or(0, |r| r.status_code() as i32));
            }
            LoadEvent::Finished => if t.busy() && t.page.web.uri().is_some_and(|u| u != "about:blank") { t.loaded() },
            _ => {}
        }
    }, ());
    on!(connect_resource_load_started, |t, r, _| {
        let url = r.uri().map(String::from).unwrap_or_default();
        if !t.busy() || !url.starts_with("http") || *t.url.borrow() == url { return }
        t.calls.borrow_mut().insert(url.clone());
        let gone = { let t = Rc::downgrade(&t); move || if let Some(t) = t.upgrade() { t.calls.borrow_mut().remove(&url); } };
        let also = gone.clone();
        r.connect_finished(move |_| gone());
        r.connect_failed(move |_, _| also());
    }, ());
    on!(connect_load_failed, |t, _, _, e| { failed(&t, e); true }, true);
    on!(connect_load_failed_with_tls_errors, |t, _, _, _| { if t.busy() { t.failed("its certificate isn't valid, so the connection wouldn't be safe.") } true }, true);
    on!(connect_decide_policy, |t, d, _| {
        let Some(r) = d.downcast_ref::<ResponsePolicyDecision>() else { return false };
        if r.is_mime_type_supported() { return false }
        d.ignore();
        if r.is_main_frame_main_resource() { let t = t.clone(); later(0.0, move || t.end(Err("it is a file, not a page.".into()))) }
        true
    }, false);
    web.connect_create(|_, _| None);
    web.connect_permission_request(|_, r| { r.deny(); true });
    web.connect_authenticate(|_, r| { r.authenticate(None); true });
    web.connect_script_dialog(|_, _| true);
    web.connect_print(|_, _| true);
    web.connect_show_notification(|_, _| true);
    on!(connect_web_process_terminated, |t, _| t.end(Err("the page crashed.".into())), ());
    let me = Rc::downgrade(&t);
    own.connect_script_message_received(Some("aphelionagent"), move |_, _| if let Some(t) = me.upgrade().filter(|t| t.busy()) { t.look(true) });
    t
}
fn failed(t: &Rc<Tab>, e: &glib::Error) {
    if !t.busy() { return }
    if cfg!(feature = "drive") { eprintln!("no answer from {}: {}", t.url.borrow(), e.message()) }
    // It goes on to another page.
    if e.matches(NetworkError::Cancelled) || e.matches(gio::IOErrorEnum::Cancelled) || e.matches(PolicyError::FrameLoadInterruptedByPolicyChange) { return }
    t.failed(if e.is::<gio::ResolverError>() { "there is no site with that name." } else if e.matches(gio::IOErrorEnum::TimedOut) { "the site didn't answer." } else if e.is::<gio::TlsError>() { "its certificate isn't valid, so the connection wouldn't be safe." } else { "there is no connection to it." })
}

pub struct Page { web: WebView }
impl Page {
    pub fn go(&self, url: &str) -> Result<(), String> { self.web.load_uri(url); Ok(()) }
    pub fn stop(&self) { self.web.load_uri("about:blank") }
    pub fn close(&self) { self.web.stop_loading(); self.web.terminate_web_process() }
    /// Runs a script in the page. False: it didn't even begin.
    pub fn run(&self, js: &str, then: Box<dyn FnOnce(Value)>) -> bool {
        self.web.evaluate_javascript(js, Some(WORLD), None, gio::Cancellable::NONE, move |r| then(r.ok().and_then(|v| v.to_json(0)).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null)));
        true
    }
}
