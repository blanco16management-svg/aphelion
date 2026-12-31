//! Extensions on the Mac. WebKit runs them, from macOS 15.4 on; here it learns which windows and tabs there are, and what an
//! extension may do with them. Tabs that go through Tor are never among them.
use super::draw::ns;
use super::shell::nothing;
use super::fit::{self, How};
use super::{mtm, s};
use crate::app::{self, with};
use crate::ext::{self, Ext, What};
use crate::ui::{Hit, r};
use crate::win::{Ask, HOME, Tab, Win};
use block2::{DynBlock, RcBlock};
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{AllocAnyThread, DefinedClass, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::*;
use objc2_core_foundation::{CGRect, CGSize};
use objc2_foundation::*;
use objc2_web_kit::*;
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::ptr::{NonNull, null_mut};
use std::rc::{Rc, Weak};
use std::time::Instant;

pub const SCHEME: &str = "chrome-extension";
/// What it was called until 2.7.2. Those that were there already keep it, or they wouldn't find what they saved.
pub const OLD: &str = "webkit-extension";
pub const SCHEMES: &[&str] = &[SCHEME, OLD];
pub const NEEDS: &str = "Extensions from the Chrome Web Store need macOS 15.4 or newer.";
pub const PRIVATE: bool = true;
/// Every button can be pressed here, with or without a window of its own.
pub fn opens(_: &Ext) -> bool { true }
/// WebKit only has them since macOS 15.4.
pub fn works() -> bool { thread_local!(static Y: bool = AnyClass::get(c"WKWebExtensionController").is_some_and(|c| c.instance_method(sel!(loadExtensionContext:error:)).is_some())); Y.with(|y| *y) }

type Tabs = ProtocolObject<dyn WKWebExtensionTab>;
type Wins = ProtocolObject<dyn WKWebExtensionWindow>;
type Ctx = WKWebExtensionContext;
type Said<'a> = &'a DynBlock<dyn Fn(*mut NSError)>;
// What is in the small window that is open.
thread_local!(static POPUP: RefCell<Option<Retained<WKWebView>>> = RefCell::default());

/// A window as the extensions were last told about it.
#[derive(Clone, PartialEq)]
struct Known { key: usize, tabs: Vec<u32>, active: u32 }
struct Engine {
    all: Retained<WKWebExtensionController>,
    _agent: Retained<Agent>,
    live: RefCell<HashMap<String, Retained<Ctx>>>,
    tabs: RefCell<HashMap<u32, Retained<TabFace>>>,
    wins: RefCell<HashMap<usize, Retained<WinFace>>>,
    known: RefCell<Vec<Known>>,
    front: Cell<usize>,
    /// Still being read. Their own pages wait for that.
    coming: Cell<usize>,
    waiting: RefCell<Vec<Box<dyn FnOnce()>>>,
    /// Pages they keep out of sight.
    hidden: RefCell<HashMap<String, Retained<WKWebView>>>,
    /// How each one's background part is doing.
    pulse: RefCell<HashMap<String, Pulse>>,
    /// Those that want to know when nobody is there, and whether the Mac was locked since they last asked.
    idle: RefCell<HashMap<String, (f64, bool)>>,
    auth: RefCell<Vec<Auth>>,
}
#[derive(Clone, Copy, Default)]
struct Pulse { began: bool, alive: bool, since: Option<Instant> }
/// Someone signs in for an extension, in a tab of their own.
struct Auth { id: String, tab: u32, done: Box<dyn FnOnce(Value)> }
thread_local!(static ENGINE: RefCell<Option<Rc<Engine>>> = RefCell::default());
fn engine() -> Option<Rc<Engine>> {
    if !works() { return None }
    if let Some(e) = ENGINE.with(|e| e.borrow().clone()) { return Some(e) }
    // Their own pages go the way of Everyday, and that has to be set before anything runs.
    super::ways::data(0);
    let e = unsafe {
        WKWebExtensionMatchPattern::registerCustomURLScheme(&s(SCHEME), mtm());
        let how = WKWebExtensionControllerConfiguration::defaultConfiguration(mtm());
        let all = WKWebExtensionController::initWithConfiguration(WKWebExtensionController::alloc(mtm()), &how);
        let agent: Retained<Agent> = msg_send![Agent::alloc(mtm()), init];
        all.setDelegate(Some(ProtocolObject::from_ref(&*agent)));
        Rc::new(Engine { all, _agent: agent, live: RefCell::default(), tabs: RefCell::default(), wins: RefCell::default(), known: RefCell::default(), front: Cell::new(0), coming: Cell::new(0), waiting: RefCell::default(), hidden: RefCell::default(), pulse: RefCell::default(), idle: RefCell::default(), auth: RefCell::default() })
    };
    ENGINE.with(|x| *x.borrow_mut() = Some(e.clone()));
    Some(e)
}
/// Every page needs to know it from the start, also when you have no extension yet.
pub fn join(c: &WKWebViewConfiguration) { if let Some(e) = engine() { unsafe { c.setWebExtensionController(Some(&e.all)) } } }
/// What a tab needs to show an extension's own page.
pub fn setting(url: &str) -> Option<Retained<WKWebViewConfiguration>> { let id = ext::owner(url)?.id; let c = engine()?.live.borrow().get(&id)?.clone(); unsafe { c.webViewConfiguration() } }
/// Runs `f` once the extensions of last time are there.
pub fn when_there(f: impl FnOnce() + 'static) { match engine() { Some(e) if e.coming.get() > 0 => e.waiting.borrow_mut().push(Box::new(f)), _ => f() } }

// ── loading ──

pub fn scheme(dir: &Path) -> &'static str { if How::read(dir).is_none_or(|h| h.chrome) { SCHEME } else { OLD } }
/// One that was there before there was a note about it.
pub fn from_before(dir: &Path) { if dir.is_dir() && How::read(dir).is_none() { How::new(dir, false).save(dir) } }
/// A new one, or a new version: what didn't work before may work now.
pub fn afresh(dir: &Path, new: bool) { How::read(dir).filter(|_| !new).map_or(How::new(dir, true), |h| h.again()).save(dir) }

pub fn load(e: &Ext, done: impl FnOnce(Result<(), String>) + 'static) {
    let Some(en) = engine() else { return done(Err(NEEDS.into())) };
    let (e, done) = (e.clone(), Cell::new(Some(done)));
    en.coming.set(en.coming.get() + 1);
    let (dir, how) = (e.dir.clone(), How::read(&e.dir).unwrap_or(How::new(&e.dir, true)));
    // Some have thousands of files, so that is not for the thread that draws.
    super::beside(move || fit::ready(&dir, &how).is_some(), move |ready| {
        if !ready { eprintln!("aphelion: extension: couldn’t prepare {}", e.id) }
        let url = NSURL::fileURLWithPath_isDirectory(&s(&e.dir.display().to_string()), true);
        let got = RcBlock::new(move |x: *mut WKWebExtension, err: *mut NSError| {
            let Some(done) = done.take() else { return };
            // Turned off or removed while it was being read.
            let gone = ext::get(&e.id).is_some_and(|n| !n.on);
            let r = match unsafe { x.as_ref() } { _ if gone => Ok(()), Some(x) => start(&en, &e, x), None => Err(why(unsafe { err.as_ref() })) };
            en.coming.set(en.coming.get() - 1);
            if cfg!(feature = "drive") { println!("extension {} {:?}", e.name, r) }
            done(r);
            if en.coming.get() == 0 { for f in en.waiting.take() { f() } }
        });
        unsafe { WKWebExtension::extensionWithResourceBaseURL_completionHandler(&url, &got, mtm()) };
    });
}
/// An error that WebKit made itself only passes on what it is asked, so asking whether it knows the question says no. This asks anyway.
fn told(e: &NSError, what: objc2::runtime::Sel) -> *mut objc2::runtime::AnyObject { unsafe { msg_send![e, performSelector: what] } }
fn text_of(e: &NSError, what: objc2::runtime::Sel) -> String { unsafe { told(e, what).as_ref() }.and_then(|o| o.downcast_ref::<NSString>()).map(|s| s.to_string()).unwrap_or_default() }
fn words(e: &NSError) -> String { text_of(e, sel!(localizedDescription)) }
/// Whose number it is. What is wrong in a manifest has the same ones.
fn kind(e: &NSError) -> String { text_of(e, sel!(domain)) }
/// The number comes back where an object would.
fn number(e: &NSError) -> isize { told(e, sel!(code)) as isize }
fn why(e: Option<&NSError>) -> String {
    if let Some(e) = e { eprintln!("aphelion: extension: {}", words(e)) }
    "WebKit, which shows the pages on a Mac, can’t run it.".into()
}
fn start(en: &Rc<Engine>, e: &Ext, x: &WKWebExtension) -> Result<(), String> {
    unload(&e.id);
    unsafe {
        let c = Ctx::contextForExtension(x);
        // The same name every time, or it wouldn't find what it saved.
        c.setUniqueIdentifier(&s(&e.id));
        if let Some(u) = NSURL::URLWithString(&s(&format!("{}://{}/", e.scheme, e.id))) { c.setBaseURL(&u) }
        c.setInspectable(true);
        c.setHasAccessToPrivateData(e.private);
        // You said yes to these when you added it. Anything beyond them asks.
        let yes = WKWebExtensionContextPermissionStatus::GrantedExplicitly;
        for p in x.requestedPermissions().iter() { c.setPermissionStatus_forPermission(yes, &p) }
        for p in x.allRequestedMatchPatterns().iter() { c.setPermissionStatus_forMatchPattern(yes, &p) }
        // The way `chrome.js` reaches Aphelion. It hides it from those that didn't ask for it, and leads to no other app.
        if let Some(p) = WKWebExtensionPermissionNativeMessaging { c.setPermissionStatus_forPermission(yes, p) }
        en.live.borrow_mut().insert(e.id.clone(), c.clone());
        // It asks for the windows and tabs by itself now, and hears of changes from then on.
        *en.known.borrow_mut() = look();
        if let Err(err) = en.all.loadExtensionContext_error(&c) { en.live.borrow_mut().remove(&e.id); return Err(why(Some(&err))) }
        #[cfg(feature = "drive")]
        for err in c.errors().iter() { println!("extension {} says {}", e.name, words(&err)) }
    }
    sync();
    watch(en, &e.id);
    Ok(())
}
pub fn unload(id: &str) {
    let Some(en) = engine() else { return };
    let c = en.live.borrow_mut().remove(id);
    en.hidden.borrow_mut().remove(id);
    en.pulse.borrow_mut().remove(id);
    en.idle.borrow_mut().remove(id);
    if let Some(c) = c { if let Err(e) = unsafe { en.all.unloadExtensionContext_error(&c) } { why(Some(&e)); } }
}
pub fn privately(e: &Ext) { if let Some(c) = context(&e.id) { unsafe { c.setHasAccessToPrivateData(e.private) } } }
/// What it saved goes too, also when it was turned off.
pub fn erase(e: &Ext) {
    unload(&e.id);
    let (Some(en), id) = (engine(), e.id.clone()) else { return };
    unsafe {
        let kinds = WKWebExtensionController::allExtensionDataTypes(mtm());
        let (all, k) = (en.all.clone(), kinds.clone());
        en.all.fetchDataRecordsOfTypes_completionHandler(&kinds, &RcBlock::new(move |l: NonNull<NSArray<WKWebExtensionDataRecord>>| {
            let its: Vec<_> = l.as_ref().iter().filter(|r| r.uniqueIdentifier().to_string() == id).collect();
            if cfg!(feature = "drive") { println!("extension data erased: {}", its.len()) }
            all.removeDataOfTypes_fromDataRecords_completionHandler(&k, &NSArray::from_retained_slice(&its), &nothing());
        }));
    }
}

// ── whether it works ──

/// So many seconds a big one may take on a slow Mac before it counts as standing still.
const PATIENCE: f64 = 30.0;
/// Its background part has begun and isn't through yet, and it isn't time to give up on it.
fn starting(id: &str) -> bool { engine().is_some_and(|en| en.pulse.borrow().get(id).is_some_and(|p| p.began && !p.alive && p.since.is_some_and(|s| s.elapsed().as_secs_f64() < PATIENCE))) }
/// A background part that can't start, or stands still right after, gets started the other way. Nobody has to press anything for it.
fn watch(en: &Rc<Engine>, id: &str) {
    let Some(c) = en.live.borrow().get(id).cloned() else { return };
    unsafe { c.loadBackgroundContentWithCompletionHandler(&RcBlock::new(|_: *mut NSError| {})) };
    let id = id.to_string();
    for at in [3.0, 14.0, PATIENCE] {
        let (id, c) = (id.clone(), c.clone());
        super::later(at, move || {
            if !context(&id).is_some_and(|n| std::ptr::eq(&*n, &*c)) { return }
            let p = engine().and_then(|en| en.pulse.borrow().get(&id).copied()).unwrap_or_default();
            let fell = unsafe { c.errors() }.iter().any(|e| kind(&e) == "WKWebExtensionContextErrorDomain" && number(&e) == WKWebExtensionContextError::BackgroundContentFailedToLoad.0);
            if cfg!(feature = "drive") { println!("pulse {id} began {} alive {} fell {fell}", p.began, p.alive) }
            if fell && !p.alive || at >= PATIENCE && p.began && !p.alive { another(&id, false, || {}); }
            // One without a button has nothing to show for itself. Some with one only say later what is in its window.
            else if at >= PATIENCE && ext::get(&id).is_some_and(|e| e.popup.is_none() && !fit::has_button(&e.dir)) { works_well(&id) }
        });
    }
}
fn works_well(id: &str) { if let Some(e) = ext::get(id) && let Some(h) = How::read(&e.dir).filter(|h| !h.fine) { How { fine: true, ..h }.save(&e.dir) } }
/// Starts it the next way, if there is one. `ask`: you want it to be tried from the beginning.
fn another(id: &str, ask: bool, done: impl FnOnce() + 'static) -> bool {
    let Some(e) = ext::get(id) else { return false };
    let how = How::read(&e.dir).unwrap_or(How::new(&e.dir, true));
    // One that has worked is only slow today.
    if how.fine && !ask { return false }
    let next = if !ask { how.other() } else if how.fine { Some(how.clone()) } else { Some(how.again().other().unwrap_or(how.again())) };
    let more = next.is_some();
    let next = next.unwrap_or(how.first());
    if !more && next == how { return false }
    if cfg!(feature = "drive") { println!("another way for {}: {next:?}", e.name) }
    next.save(&e.dir);
    unload(id);
    let own = id.to_string();
    if let Some(e) = ext::reread(id).filter(|e| e.on) { load(&e, move |_| { for w in app::windows() { w.renew(&own) } if more { done() } }) }
    more
}
pub fn retry(id: &str, done: impl FnOnce() + 'static) { another(id, true, move || super::later(1.5, done)); }
/// Looks into its window for a few seconds. When nothing comes, it is closed, and either tried another way or said.
fn peer(w: Weak<Win>, id: String, v: Retained<WKWebView>, n: u32) {
    super::later(if n < 4 { 0.5 } else { 1.0 }, move || {
        if !with(|a| a.plat.popup.borrow().as_ref().is_some_and(|p| p.isShown())) { return }
        let got = RcBlock::new({ let v = v.clone(); move |r: *mut objc2::runtime::AnyObject, _: *mut NSError| {
            let got = super::web::value(unsafe { r.as_ref() }).as_f64();
            if got == Some(2.0) { return works_well(&id) }
            if got.is_none() { return }
            if n < 9 || starting(&id) { return peer(w.clone(), id.clone(), v.clone(), n + 1) }
            // Only a picture, whichever way it is started: then that is what it is.
            if got == Some(1.0) && !ext::get(&id).and_then(|e| How::read(&e.dir)).is_some_and(|h| !h.fine && h.other().is_some()) { return works_well(&id) }
            with(|a| if let Some(p) = a.plat.popup.borrow().as_ref() { p.close() });
            let (w, id) = (w.clone(), id.clone());
            ext::elsewhere(&id.clone(), move |works| if works { works_well(&id) } else { nothing_there(w, &id, "empty window") });
        } });
        unsafe { v.evaluateJavaScript_completionHandler(&s(ext::EMPTY_JS), Some(&got)) };
    });
}
fn nothing_there(w: Weak<Win>, id: &str, why: &'static str) {
    let again = { let (w, id) = (w.clone(), id.to_string()); move || super::later(1.0, move || if let Some(w) = w.upgrade() { w.use_ext(&id) }) };
    if !another(id, false, again) && let (Some(w), Some(e)) = (w.upgrade(), ext::get(id)) { ext::stuck(&w, &e, why) }
}

// ── what `chrome.js` asks for ──

fn answer(c: &Ctx, m: &Value, done: Box<dyn FnOnce(Value)>) {
    let (Some(en), Some(e)) = (engine(), which(c)) else { return done(json!({"wrong": "Not available."})) };
    let (id, url) = (e.id.clone(), m["url"].as_str().unwrap_or_default().to_string());
    let its = |u: &str| ext::owner(u).is_some_and(|o| o.id == e.id);
    let after = m["after"].as_f64().unwrap_or(60.0).max(15.0);
    let now = |after: f64| if super::away() { "locked" } else if super::idle() >= after { "idle" } else { "active" };
    let is: Value = match m["what"].as_str().unwrap_or_default() {
        "began" => { let mut p = en.pulse.borrow_mut(); let p = p.entry(id).or_default(); p.began = true; p.since.get_or_insert_with(Instant::now); true.into() }
        "alive" => { let mut p = en.pulse.borrow_mut(); let p = p.entry(id).or_default(); (p.began, p.alive) = (true, true); true.into() }
        "contexts" => {
            let at = |v: &WKWebView| unsafe { v.URL() }.and_then(|u| u.absoluteString()).map(|u| u.to_string()).unwrap_or_default();
            let mut all = vec![];
            if let Some(v) = en.hidden.borrow().get(&id) { all.push(json!({"contextType": "OFFSCREEN_DOCUMENT", "documentUrl": at(v)})) }
            if let Some(v) = POPUP.with(|p| p.borrow().clone()).filter(|_| with(|a| a.plat.popup.borrow().as_ref().is_some_and(|p| p.isShown()))).filter(|v| its(&at(v))) { all.push(json!({"contextType": "POPUP", "documentUrl": at(&v)})) }
            all.into()
        }
        "offscreen" => {
            if en.hidden.borrow().contains_key(&id) { return done(json!({"wrong": "Only a single offscreen document may be created."})) }
            let (Some(how), Some(u), true) = (unsafe { c.webViewConfiguration() }, NSURL::URLWithString(&s(&url)), its(&url)) else { return done(json!({"wrong": "Page failed to load."})) };
            let v = unsafe {
                // It works while nobody sees it, which is all it is for.
                how.preferences().setInactiveSchedulingPolicy(WKInactiveSchedulingPolicy::None);
                let v = WKWebView::initWithFrame_configuration(WKWebView::alloc(mtm()), CGRect::new(Default::default(), CGSize::new(800.0, 600.0)), &how);
                v.setInspectable(true);
                v.loadRequest(&NSURLRequest::requestWithURL(&u));
                v
            };
            en.hidden.borrow_mut().insert(id, v.clone());
            return there(v, done, 0);
        }
        "offscreen-close" => { if en.hidden.borrow_mut().remove(&id).is_none() { return done(json!({"wrong": "No current offscreen document."})) } true.into() }
        "auth" => {
            if !url.starts_with("https://") && !url.starts_with("http://") { return done(json!({"wrong": "Authorization page could not be loaded."})) }
            let w = super::key_win().filter(|w| !w.private).unwrap_or_else(app::normal);
            let t = w.new_tab(&url, true);
            en.auth.borrow_mut().push(Auth { id, tab: t.id, done });
            return;
        }
        "idle" => now(after).into(),
        "idle-after" => { en.idle.borrow_mut().entry(id).or_insert((60.0, false)).0 = after; true.into() }
        "idle-turn" => { let (after, locked) = { let mut i = en.idle.borrow_mut(); let x = i.entry(id).or_insert((60.0, false)); (x.0, std::mem::take(&mut x.1)) }; json!({"now": now(after), "locked": locked}) }
        "notify" => { super::notify(m["title"].as_str().unwrap_or_default(), m["text"].as_str().unwrap_or_default(), &e.name, 0, &format!("ext {}", app::next_id())); true.into() }
        #[cfg(feature = "drive")]
        "log" => { println!("{} says {url}", e.name); true.into() }
        _ => return done(json!({"wrong": "Not available."})),
    };
    done(json!({"is": is}))
}
/// Answers once the page out of sight has loaded.
fn there(v: Retained<WKWebView>, done: Box<dyn FnOnce(Value)>, n: u32) { super::later(0.05, move || if n < 200 && unsafe { v.isLoading() } { there(v, done, n + 1) } else { done(json!({"is": true})) }) }
/// A page wants to go where signing in ends. Only the extension that is waiting for it hears of it, and the tab closes.
pub fn caught(url: &str) -> bool {
    let Some(en) = ENGINE.with(|e| e.borrow().clone()) else { return false };
    let Some(id) = url.split_once("://").and_then(|u| u.1.split(['/', '?', '#']).next()).and_then(|h| h.strip_suffix(".chromiumapp.org")) else { return false };
    let Some(i) = en.auth.borrow().iter().position(|a| a.id == id) else { return false };
    let a = en.auth.borrow_mut().remove(i);
    let url = url.to_string();
    super::later(0.0, move || { shut(a.tab); (a.done)(json!({"is": url})) });
    true
}
fn shut(tab: u32) { for w in app::windows() { if w.tab(tab).is_some() { w.close_tab(tab) } } }
/// You closed the tab instead of signing in.
fn given_up(en: &Engine) {
    if en.auth.borrow().is_empty() { return }
    let open: HashSet<u32> = app::windows().iter().flat_map(|w| w.tabs.borrow().iter().map(|t| t.id).collect::<Vec<_>>()).collect();
    let (stay, gone): (Vec<Auth>, Vec<Auth>) = en.auth.take().into_iter().partition(|a| open.contains(&a.tab));
    en.auth.borrow_mut().extend(stay);
    for a in gone { (a.done)(json!({"wrong": "The user did not approve access."})) }
}
/// This Mac gets locked. A password manager that sleeps has to wake up for that, or it would still be open afterwards.
pub fn locked() {
    let Some(en) = ENGINE.with(|e| e.borrow().clone()) else { return };
    let all: Vec<String> = en.idle.borrow_mut().iter_mut().map(|(id, x)| { x.1 = true; id.clone() }).collect();
    for id in all { if let Some(c) = context(&id) { unsafe { c.loadBackgroundContentWithCompletionHandler(&RcBlock::new(|_: *mut NSError| {})) } } }
}

fn context(id: &str) -> Option<Retained<Ctx>> { engine()?.live.borrow().get(id).cloned() }
/// Whose context this is.
fn which(c: &Ctx) -> Option<Ext> { ext::get(&unsafe { c.uniqueIdentifier() }.to_string()) }

// ── its button ──

fn face_of(w: &Win) -> Option<Retained<TabFace>> { let t = w.current().filter(|t| !w.via_tor(t))?; let en = engine()?; Some(tab_face(&en, w, t.id)) }
pub fn press(w: &Rc<Win>, e: &Ext) { if !PRESSED.with(|p| p.borrow().contains(&e.id)) { press_when(w, e, 0) } }
// Pressed, and waiting for the extension to be ready. Pressing again changes nothing.
thread_local!(static PRESSED: RefCell<HashSet<String>> = RefCell::default());
fn press_when(w: &Rc<Win>, e: &Ext, n: u32) {
    PRESSED.with(|p| p.borrow_mut().remove(&e.id));
    let Some(c) = context(&e.id) else { return };
    let f = face_of(w);
    let f = f.as_deref().map(ProtocolObject::from_ref);
    // Right after Aphelion starts, some haven't said yet what their button does. Then it is pressed as soon as they have.
    let ready = || engine().is_some_and(|en| en.pulse.borrow().get(&e.id).is_some_and(|p| p.alive));
    if n < 120 && !unsafe { c.actionForTab(f) }.is_some_and(|a| unsafe { a.presentsPopup() }) && unsafe { c.webExtension().hasBackgroundContent() } && !ready() {
        let (w, e) = (Rc::downgrade(w), e.clone());
        PRESSED.with(|p| p.borrow_mut().insert(e.id.clone()));
        return super::later(0.25, move || match w.upgrade() { Some(w) => press_when(&w, &e, n + 1), None => PRESSED.with(|p| { p.borrow_mut().remove(&e.id); }) });
    }
    SHOWN.set(false);
    // Some only know which tab you are in from hearing that you went there, and may have slept through it. In Chrome they hear it again
    // now, because their window takes the keyboard.
    if let Some(f) = f { unsafe { c.didActivateTab_previousActiveTab(f, None) } }
    unsafe { c.performActionForTab(f) }
    // A window that is on its way for so long isn't coming.
    if !unsafe { c.actionForTab(f) }.is_some_and(|a| unsafe { a.presentsPopup() }) { return }
    let (w, id) = (Rc::downgrade(w), e.id.clone());
    super::later(if starting(&e.id) { PATIENCE } else { 9.0 }, move || if !SHOWN.get() && context(&id).is_some_and(|n| std::ptr::eq(&*n, &*c)) { nothing_there(w, &id, "no window") });
}
// Whether the small window that was asked for came, or a tab in its place.
thread_local!(static SHOWN: Cell<bool> = const { Cell::new(true) });
/// The few letters it wants to show, such as how many it stopped.
pub fn badge(w: &Win, id: &str) -> String {
    let Some(c) = context(id) else { return String::new() };
    let f = face_of(w);
    unsafe { c.actionForTab(f.as_deref().map(ProtocolObject::from_ref)) }.map(|a| unsafe { a.badgeText() }.to_string()).unwrap_or_default()
}
/// Looks into its small window, for the tests.
#[cfg(feature = "drive")]
pub fn inside(js: &str, done: impl FnOnce(Option<Value>) + 'static) {
    let Some(v) = POPUP.with(|p| p.borrow().clone()) else { return done(None) };
    let done = Cell::new(Some(done));
    unsafe { v.evaluateJavaScript_completionHandler(&s(js), Some(&RcBlock::new(move |r: *mut objc2::runtime::AnyObject, _: *mut NSError| if let Some(f) = done.take() { f(Some(super::web::value(r.as_ref()))) }))) };
}
/// A picture of its small window, for the tests.
#[cfg(feature = "drive")]
pub fn photo(to: &str) {
    // The bubble is a window of its own, so only the whole screen shows what a person would see. That is only ever done on GitHub's computers,
    // which nobody sits at: the word has to be exactly GitHub's own, so it can't happen on someone's Mac because a variable is there but empty.
    if std::env::var("GITHUB_ACTIONS").is_ok_and(|v| v == "true") && std::env::var("RUNNER_ENVIRONMENT").is_ok_and(|v| v == "github-hosted") { let ok = std::process::Command::new("screencapture").args(["-x", to]).status().is_ok_and(|s| s.success()); return println!("photo {to} {ok}") }
    let (Some(v), to) = (POPUP.with(|p| p.borrow().clone()), to.to_string()) else { return println!("photo nothing") };
    unsafe { v.takeSnapshotWithConfiguration_completionHandler(None, &RcBlock::new(move |i: *mut NSImage, _: *mut NSError| {
        let png = i.as_ref().and_then(|i| i.TIFFRepresentation()).and_then(|t| NSBitmapImageRep::imageRepWithData(&t)).and_then(|r| r.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new()));
        if let Some(b) = png { std::fs::write(&to, b.to_vec()).ok(); println!("photo {to}") } else { println!("photo nothing") }
    })) };
}
/// What its small window says, for the tests.
#[cfg(feature = "drive")]
pub fn shown() -> Option<(bool, f64, f64)> { with(|a| a.plat.popup.borrow().as_ref().map(|p| (p.isShown(), p.contentSize().width, p.contentSize().height))) }
/// A shortcut of an extension. Aphelion's own always come first.
pub fn key(ev: &NSEvent) -> bool {
    let Some(en) = ENGINE.with(|e| e.borrow().clone()).filter(|e| !e.live.borrow().is_empty()) else { return false };
    let f = ev.modifierFlags();
    if !f.intersects(NSEventModifierFlags::Command | NSEventModifierFlags::Option | NSEventModifierFlags::Control) { return false }
    let typed = ev.charactersIgnoringModifiers().map(|c| c.to_string().to_lowercase()).unwrap_or_default();
    let more = f.intersects(NSEventModifierFlags::Option | NSEventModifierFlags::Shift);
    if f.contains(NSEventModifierFlags::Command) && !more && ["q", "h", "m", "z", "x", "c", "v", "a"].contains(&&*typed) || super::typed(ev).is_some_and(|k| crate::keys::holder(&k).is_some()) { return false }
    let all: Vec<_> = en.live.borrow().values().cloned().collect();
    all.iter().any(|c| unsafe { c.performCommandForEvent(ev) })
}

// ── windows and tabs ──

fn key_of(w: &Win) -> usize { w as *const Win as usize }
fn tab_face(en: &Engine, w: &Win, id: u32) -> Retained<TabFace> {
    en.tabs.borrow_mut().entry(id).or_insert_with(|| { let o = TabFace::alloc(mtm()).set_ivars((w.me.clone(), id)); unsafe { msg_send![super(o), init] } }).clone()
}
fn win_face(en: &Engine, w: &Win) -> Retained<WinFace> {
    en.wins.borrow_mut().entry(key_of(w)).or_insert_with(|| { let o = WinFace::alloc(mtm()).set_ivars(w.me.clone()); unsafe { msg_send![super(o), init] } }).clone()
}
fn seen(w: &Win) -> Vec<u32> { w.order().iter().filter(|t| !w.via_tor(t)).map(|t| t.id).collect() }
fn look() -> Vec<Known> { app::windows().iter().filter(|w| !w.tabs.borrow().is_empty()).map(|w| Known { key: key_of(w), tabs: seen(w), active: w.active.get() }).collect() }
/// Tells the extensions what changed since the last time. Cheap when nothing did.
pub fn sync() {
    let Some(en) = ENGINE.with(|e| e.borrow().clone()) else { return };
    let (now, was) = (look(), en.known.borrow().clone());
    let front = super::key_win().map_or(0, |w| key_of(&w));
    if now == was && front == en.front.get() { return }
    given_up(&en);
    *en.known.borrow_mut() = now.clone();
    let wins = app::windows();
    let win = |k: usize| wins.iter().find(|w| key_of(w) == k);
    let tab = |id: u32| en.tabs.borrow().get(&id).cloned();
    unsafe {
        for k in &was {
            let n = now.iter().find(|n| n.key == k.key);
            for id in k.tabs.iter().filter(|t| n.is_none_or(|n| !n.tabs.contains(t))) {
                if let Some(f) = tab(*id) { en.all.didCloseTab_windowIsClosing(ProtocolObject::from_ref(&*f), n.is_none()) }
                en.tabs.borrow_mut().remove(id);
            }
            if n.is_none() { let f = en.wins.borrow_mut().remove(&k.key); if let Some(f) = f { en.all.didCloseWindow(ProtocolObject::from_ref(&*f)) } }
        }
        for n in &now {
            let Some(w) = win(n.key) else { continue };
            let k = was.iter().find(|k| k.key == n.key);
            let f = win_face(&en, w);
            if k.is_none() { en.all.didOpenWindow(ProtocolObject::from_ref(&*f)) }
            for id in n.tabs.iter().filter(|t| k.is_none_or(|k| !k.tabs.contains(t))) { let f = tab_face(&en, w, *id); en.all.didOpenTab(ProtocolObject::from_ref(&*f)) }
            let before = k.map(|k| k.active);
            if before != Some(n.active) && n.tabs.contains(&n.active) {
                let old = before.filter(|b| n.tabs.contains(b)).and_then(tab);
                en.all.didActivateTab_previousActiveTab(ProtocolObject::from_ref(&*tab_face(&en, w, n.active)), old.as_deref().map(ProtocolObject::from_ref));
            }
        }
        if en.front.replace(front) != front { let f = win(front).map(|w| win_face(&en, w)); en.all.didFocusWindow(f.as_deref().map(ProtocolObject::from_ref)) }
    }
}
/// Something about one tab is different.
pub fn changed(t: &Tab, what: What) {
    let Some(en) = ENGINE.with(|e| e.borrow().clone()).filter(|e| !e.live.borrow().is_empty()) else { return };
    use WKWebExtensionTabChangedProperties as P;
    let p = match what { What::Title => P::Title, What::Url => P::URL, What::Loading => P::Loading, What::Sound => P::PlayingAudio, What::Muted => P::Muted, What::Pinned => P::Pinned };
    let f = en.tabs.borrow().get(&t.id).cloned();
    if let Some(f) = f { unsafe { en.all.didChangeTabProperties_forTab(p, ProtocolObject::from_ref(&*f)) } }
}

fn ok(done: Said) { done.call((null_mut(),)) }
/// Not something Aphelion lets an extension do.
fn no(done: Said) { let e = refused(); done.call((Retained::as_ptr(&e).cast_mut(),)) }
fn refused() -> Retained<NSError> { let e = NSError::alloc(); unsafe { NSError::initWithDomain_code_userInfo(e, &s("Aphelion"), 1, None) } }

define_class!(
    /// A tab, as extensions see it.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "AphelionTabFace"]
    #[ivars = (Weak<Win>, u32)]
    struct TabFace;
    unsafe impl NSObjectProtocol for TabFace {}
    unsafe impl WKWebExtensionTab for TabFace {
        #[unsafe(method_id(windowForWebExtensionContext:))]
        unsafe fn window(&self, _c: &Ctx) -> Option<Retained<Wins>> { self.it().zip(engine()).map(|((w, _), en)| ProtocolObject::from_retained(win_face(&en, &w))) }
        #[unsafe(method(indexInWindowForWebExtensionContext:))]
        unsafe fn index(&self, _c: &Ctx) -> usize { self.it().and_then(|(w, t)| seen(&w).iter().position(|i| *i == t.id)).unwrap_or(NSNotFound as usize) }
        #[unsafe(method_id(webViewForWebExtensionContext:))]
        unsafe fn view(&self, _c: &Ctx) -> Option<Retained<WKWebView>> { self.it().and_then(|(w, t)| t.view.borrow().clone().filter(|_| !w.via_tor(&t))).map(|v| v.web.clone()) }
        #[unsafe(method_id(titleForWebExtensionContext:))]
        unsafe fn title(&self, _c: &Ctx) -> Option<Retained<NSString>> { self.it().map(|(_, t)| s(&t.name())) }
        #[unsafe(method_id(urlForWebExtensionContext:))]
        unsafe fn url(&self, _c: &Ctx) -> Option<Retained<NSURL>> { self.it().and_then(|(_, t)| NSURL::URLWithString(&s(&t.url.borrow()))) }
        #[unsafe(method(isLoadingCompleteForWebExtensionContext:))]
        unsafe fn loaded(&self, _c: &Ctx) -> bool { self.it().is_none_or(|(_, t)| !t.loading.get()) }
        #[unsafe(method(isPinnedForWebExtensionContext:))]
        unsafe fn pinned(&self, _c: &Ctx) -> bool { self.it().is_some_and(|(_, t)| t.pinned.get()) }
        #[unsafe(method(setPinned:forWebExtensionContext:completionHandler:))]
        unsafe fn set_pinned(&self, on: bool, _c: &Ctx, done: Said) { if let Some((w, t)) = self.it() { w.pin(t.id, on) } ok(done) }
        #[unsafe(method(isPlayingAudioForWebExtensionContext:))]
        unsafe fn plays(&self, _c: &Ctx) -> bool { self.it().is_some_and(|(_, t)| t.noise.get()) }
        #[unsafe(method(isMutedForWebExtensionContext:))]
        unsafe fn muted(&self, _c: &Ctx) -> bool { self.it().is_some_and(|(_, t)| t.muted.get()) }
        #[unsafe(method(setMuted:forWebExtensionContext:completionHandler:))]
        unsafe fn set_muted(&self, on: bool, _c: &Ctx, done: Said) { if let Some((w, t)) = self.it().filter(|(_, t)| t.muted.get() != on) { w.mute(t.id) } ok(done) }
        #[unsafe(method(sizeForWebExtensionContext:))]
        unsafe fn size(&self, _c: &Ctx) -> CGSize { let at = self.it().map(|(_, t)| t.at.get()).unwrap_or_default(); CGSize { width: at.w, height: at.h } }
        #[unsafe(method(zoomFactorForWebExtensionContext:))]
        unsafe fn zoom(&self, _c: &Ctx) -> f64 { self.it().and_then(|(_, t)| t.view.borrow().as_ref().map(|v| v.zoom())).unwrap_or(1.0) }
        #[unsafe(method(setZoomFactor:forWebExtensionContext:completionHandler:))]
        unsafe fn set_zoom(&self, z: f64, _c: &Ctx, done: Said) { if let Some(v) = self.it().and_then(|(_, t)| t.view.borrow().clone()) { v.set_zoom(z.clamp(0.4, 4.0)) } ok(done) }
        #[unsafe(method(loadURL:forWebExtensionContext:completionHandler:))]
        unsafe fn load(&self, u: &NSURL, _c: &Ctx, done: Said) {
            let u = u.absoluteString().map(|u| u.to_string()).unwrap_or_default();
            let Some((w, t)) = self.it().filter(|_| fine(&u)) else { return no(done) };
            // The page that asks may be the one that goes away.
            super::later(0.0, move || w.load_in(&t, &u));
            ok(done)
        }
        #[unsafe(method(reloadFromOrigin:forWebExtensionContext:completionHandler:))]
        unsafe fn reload(&self, _o: bool, _c: &Ctx, done: Said) { if let Some(v) = self.it().and_then(|(_, t)| t.view.borrow().clone()) { v.reload() } ok(done) }
        #[unsafe(method(goBackForWebExtensionContext:completionHandler:))]
        unsafe fn back(&self, _c: &Ctx, done: Said) { if let Some(v) = self.it().and_then(|(_, t)| t.view.borrow().clone()) { v.back() } ok(done) }
        #[unsafe(method(goForwardForWebExtensionContext:completionHandler:))]
        unsafe fn forward(&self, _c: &Ctx, done: Said) { if let Some(v) = self.it().and_then(|(_, t)| t.view.borrow().clone()) { v.forward() } ok(done) }
        #[unsafe(method(activateForWebExtensionContext:completionHandler:))]
        unsafe fn activate(&self, _c: &Ctx, done: Said) { if let Some((w, t)) = self.it() { super::later(0.0, move || w.select(t.id)) } ok(done) }
        #[unsafe(method(isSelectedForWebExtensionContext:))]
        unsafe fn selected(&self, _c: &Ctx) -> bool { self.it().is_some_and(|(w, t)| w.active.get() == t.id) }
        #[unsafe(method(duplicateUsingConfiguration:forWebExtensionContext:completionHandler:))]
        unsafe fn copy(&self, how: &WKWebExtensionTabConfiguration, _c: &Ctx, done: &DynBlock<dyn Fn(*mut Tabs, *mut NSError)>) {
            let Some((w, t)) = self.it() else { return done.call((null_mut(), null_mut())) };
            let u = t.url.borrow().clone();
            give(&w.new_tab_in(&u, unsafe { how.shouldBeActive() }, Some(t.profile.get())), &w, done)
        }
        #[unsafe(method(closeForWebExtensionContext:completionHandler:))]
        unsafe fn close(&self, _c: &Ctx, done: Said) { if let Some((w, t)) = self.it() { super::later(0.0, move || w.close_tab(t.id)) } ok(done) }
        /// A click on its button is all it needs to look at the page you are on, if it asked for that.
        #[unsafe(method(shouldGrantPermissionsOnUserGestureForWebExtensionContext:))]
        unsafe fn on_click(&self, _c: &Ctx) -> bool { true }
    }
);
impl TabFace { fn it(&self) -> Option<(Rc<Win>, Rc<Tab>)> { let w = self.ivars().0.upgrade()?; let t = w.tab(self.ivars().1)?; Some((w, t)) } }
fn give(t: &Rc<Tab>, w: &Win, done: &DynBlock<dyn Fn(*mut Tabs, *mut NSError)>) {
    let Some(en) = engine().filter(|_| !w.via_tor(t)) else { return done.call((null_mut(), null_mut())) };
    sync();
    let f: Retained<Tabs> = ProtocolObject::from_retained(tab_face(&en, w, t.id));
    done.call((Retained::as_ptr(&f).cast_mut(), null_mut()))
}
/// Where an extension may send a tab. Aphelion's own pages and files on this computer are not among it.
fn fine(u: &str) -> bool { u.starts_with("http://") || u.starts_with("https://") || u == "about:blank" || ext::is_page(u) }

define_class!(
    /// A window, as extensions see it.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "AphelionWindowFace"]
    #[ivars = Weak<Win>]
    struct WinFace;
    unsafe impl NSObjectProtocol for WinFace {}
    unsafe impl WKWebExtensionWindow for WinFace {
        #[unsafe(method_id(tabsForWebExtensionContext:))]
        unsafe fn tabs(&self, _c: &Ctx) -> Retained<NSArray<Tabs>> {
            let all: Vec<Retained<Tabs>> = self.ivars().upgrade().zip(engine()).map(|(w, en)| seen(&w).into_iter().map(|t| ProtocolObject::from_retained(tab_face(&en, &w, t))).collect()).unwrap_or_default();
            NSArray::from_retained_slice(&all)
        }
        #[unsafe(method_id(activeTabForWebExtensionContext:))]
        unsafe fn active(&self, _c: &Ctx) -> Option<Retained<Tabs>> { self.ivars().upgrade().and_then(|w| face_of(&w)).map(ProtocolObject::from_retained) }
        #[unsafe(method(windowTypeForWebExtensionContext:))]
        unsafe fn kind(&self, _c: &Ctx) -> WKWebExtensionWindowType { WKWebExtensionWindowType::Normal }
        #[unsafe(method(windowStateForWebExtensionContext:))]
        unsafe fn state(&self, _c: &Ctx) -> WKWebExtensionWindowState {
            use WKWebExtensionWindowState as S;
            self.ivars().upgrade().map_or(S::Normal, |w| { let w = &w.shell.window; if w.isMiniaturized() { S::Minimized } else if w.styleMask().contains(NSWindowStyleMask::FullScreen) { S::Fullscreen } else if w.isZoomed() { S::Maximized } else { S::Normal } })
        }
        #[unsafe(method(isPrivateForWebExtensionContext:))]
        unsafe fn private(&self, _c: &Ctx) -> bool { self.ivars().upgrade().is_none_or(|w| w.private) }
        #[unsafe(method(frameForWebExtensionContext:))]
        unsafe fn frame(&self, _c: &Ctx) -> CGRect { self.ivars().upgrade().map(|w| w.shell.window.frame()).unwrap_or(CGRect::ZERO) }
        #[unsafe(method(screenFrameForWebExtensionContext:))]
        unsafe fn screen(&self, _c: &Ctx) -> CGRect { self.ivars().upgrade().and_then(|w| w.shell.window.screen()).map(|s| s.frame()).unwrap_or(CGRect::ZERO) }
        #[unsafe(method(setFrame:forWebExtensionContext:completionHandler:))]
        unsafe fn set_frame(&self, at: CGRect, _c: &Ctx, done: Said) { if let Some(w) = self.ivars().upgrade() { put(&w, at) } ok(done) }
        #[unsafe(method(focusForWebExtensionContext:completionHandler:))]
        unsafe fn focus(&self, _c: &Ctx, done: Said) { if let Some(w) = self.ivars().upgrade() { w.shell.front() } ok(done) }
        #[unsafe(method(closeForWebExtensionContext:completionHandler:))]
        unsafe fn close(&self, _c: &Ctx, done: Said) { if let Some(w) = self.ivars().upgrade() { super::later(0.0, move || w.shell.close()) } ok(done) }
    }
);
/// Only what was said counts, and the window never gets smaller than it can be.
fn put(w: &Win, at: CGRect) {
    let mut f = w.shell.window.frame();
    for (to, v) in [(&mut f.origin.x, at.origin.x), (&mut f.origin.y, at.origin.y)] { if v.is_finite() { *to = v } }
    for (to, v, least) in [(&mut f.size.width, at.size.width, 600.0), (&mut f.size.height, at.size.height, 400.0)] { if v.is_finite() && v > 0.0 { *to = v.max(least) } }
    w.shell.window.setFrame_display(f, true);
}

/// Asks you, with the extension's name. `done` is always called.
fn question(c: &Ctx, list: Vec<String>, done: impl FnOnce(bool) + 'static) {
    let w = super::key_win().or_else(|| app::windows().pop());
    let (Some(w), Some(e)) = (w, which(c)) else { return done(false) };
    let done = Rc::new(Cell::new(Some(done)));
    let say = |yes: bool| { let d = done.clone(); move || if let Some(f) = d.take() { f(yes) } };
    let (yes, no, skip) = (say(true), say(false), say(false));
    w.ask(Ask { page: false, bar: None, title: format!("{} wants more", e.name), sub: if list.is_empty() { "It asks for something it didn’t need before.".into() } else { format!("It asks to:\n{}", list.join("\n")) }, tab: None, skip: Some(Box::new(skip)), acts: vec![("Allow", Box::new(move |_| yes())), ("Don’t allow", Box::new(move |_| no()))] });
}

define_class!(
    /// Speaks for Aphelion when an extension wants something from the browser.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "AphelionExtensions"]
    struct Agent;
    unsafe impl NSObjectProtocol for Agent {}
    unsafe impl WKWebExtensionControllerDelegate for Agent {
        #[unsafe(method_id(webExtensionController:openWindowsForExtensionContext:))]
        unsafe fn windows(&self, _a: &WKWebExtensionController, _c: &Ctx) -> Retained<NSArray<Wins>> {
            let (mut all, front) = (app::windows(), super::key_win());
            all.sort_by_key(|w| front.as_ref().is_none_or(|f| !Rc::ptr_eq(f, w)));
            let all: Vec<Retained<Wins>> = engine().map(|en| all.iter().filter(|w| !w.tabs.borrow().is_empty()).map(|w| ProtocolObject::from_retained(win_face(&en, w))).collect()).unwrap_or_default();
            NSArray::from_retained_slice(&all)
        }
        #[unsafe(method_id(webExtensionController:focusedWindowForExtensionContext:))]
        unsafe fn focused(&self, _a: &WKWebExtensionController, _c: &Ctx) -> Option<Retained<Wins>> { super::key_win().zip(engine()).map(|(w, en)| ProtocolObject::from_retained(win_face(&en, &w))) }
        #[unsafe(method(webExtensionController:openNewTabUsingConfiguration:forExtensionContext:completionHandler:))]
        unsafe fn new_tab(&self, _a: &WKWebExtensionController, how: &WKWebExtensionTabConfiguration, _c: &Ctx, done: &DynBlock<dyn Fn(*mut Tabs, *mut NSError)>) {
            let (url, front, pin, mute) = unsafe { (how.url(), how.shouldBeActive(), how.shouldBePinned(), how.shouldBeMuted()) };
            let url = url.and_then(|u| u.absoluteString()).map_or(HOME.to_string(), |u| u.to_string());
            SHOWN.set(true);
            if url != HOME && !fine(&url) { let e = refused(); return done.call((null_mut(), Retained::as_ptr(&e).cast_mut())) }
            let asked = unsafe { how.window() }.and_then(|x| engine()?.wins.borrow().iter().find(|f| std::ptr::eq(Retained::as_ptr(f.1).cast::<u8>(), Retained::as_ptr(&x).cast())).and_then(|f| f.1.ivars().upgrade()));
            let w = asked.unwrap_or_else(app::normal);
            let t = w.new_tab(&url, front);
            if pin { w.pin(t.id, true) }
            if mute { w.mute(t.id) }
            give(&t, &w, done)
        }
        #[unsafe(method(webExtensionController:openNewWindowUsingConfiguration:forExtensionContext:completionHandler:))]
        unsafe fn new_window(&self, _a: &WKWebExtensionController, how: &WKWebExtensionWindowConfiguration, c: &Ctx, done: &DynBlock<dyn Fn(*mut Wins, *mut NSError)>) {
            let private = unsafe { how.shouldBePrivate() };
            let urls: Vec<String> = unsafe { how.tabURLs() }.iter().filter_map(|u| u.absoluteString()).map(|u| u.to_string()).filter(|u| fine(u)).collect();
            let Some(en) = engine().filter(|_| !private || unsafe { c.hasAccessToPrivateData() }) else { let e = refused(); return done.call((null_mut(), Retained::as_ptr(&e).cast_mut())) };
            let w = app::window(private);
            for u in &urls { w.new_tab(u, true); }
            if urls.is_empty() { w.new_tab(HOME, true); }
            put(&w, unsafe { how.frame() });
            sync();
            let f: Retained<Wins> = ProtocolObject::from_retained(win_face(&en, &w));
            done.call((Retained::as_ptr(&f).cast_mut(), null_mut()))
        }
        #[unsafe(method(webExtensionController:openOptionsPageForExtensionContext:completionHandler:))]
        unsafe fn options(&self, _a: &WKWebExtensionController, c: &Ctx, done: Said) { if let (Some(e), Some(w)) = (which(c), super::key_win()) { ext::options(&w, &e.id) } ok(done) }
        #[unsafe(method(webExtensionController:promptForPermissions:inTab:forExtensionContext:completionHandler:))]
        unsafe fn wants(&self, _a: &WKWebExtensionController, p: &NSSet<WKWebExtensionPermission>, _t: Option<&Tabs>, c: &Ctx, done: &DynBlock<dyn Fn(NonNull<NSSet<WKWebExtensionPermission>>, *mut NSDate)>) {
            let (all, done) = (p.copy(), done.copy());
            question(c, ext::rights(&json!({"permissions": p.iter().map(|p| p.to_string()).collect::<Vec<_>>()})), move |yes| { let l = if yes { all } else { NSSet::new() }; done.call((NonNull::from(&*l), null_mut())) });
        }
        #[unsafe(method(webExtensionController:promptForPermissionMatchPatterns:inTab:forExtensionContext:completionHandler:))]
        unsafe fn wants_sites(&self, _a: &WKWebExtensionController, p: &NSSet<WKWebExtensionMatchPattern>, _t: Option<&Tabs>, c: &Ctx, done: &DynBlock<dyn Fn(NonNull<NSSet<WKWebExtensionMatchPattern>>, *mut NSDate)>) {
            let (all, done) = (p.copy(), done.copy());
            question(c, ext::rights(&json!({"permissions": p.iter().map(|p| unsafe { p.string() }.to_string()).collect::<Vec<_>>()})), move |yes| { let l = if yes { all } else { NSSet::new() }; done.call((NonNull::from(&*l), null_mut())) });
        }
        /// It tries to reach a site it never asked for. Everything it did ask for you allowed when you added it.
        #[unsafe(method(webExtensionController:promptForPermissionToAccessURLs:inTab:forExtensionContext:completionHandler:))]
        unsafe fn wants_urls(&self, _a: &WKWebExtensionController, _u: &NSSet<NSURL>, _t: Option<&Tabs>, _c: &Ctx, done: &DynBlock<dyn Fn(NonNull<NSSet<NSURL>>, *mut NSDate)>) { let l = NSSet::new(); done.call((NonNull::from(&*l), null_mut())) }
        #[unsafe(method(webExtensionController:didUpdateAction:forExtensionContext:))]
        unsafe fn updated(&self, _a: &WKWebExtensionController, _x: &WKWebExtensionAction, _c: &Ctx) {
            // Some count while a page loads, so the panel follows a few times a second at most.
            thread_local!(static SOON: Cell<bool> = const { Cell::new(false) });
            if SOON.with(|s| s.replace(true)) { return }
            super::later(0.3, || { SOON.with(|s| s.set(false)); for w in app::windows() { if w.kit.get() { w.show(crate::win::Float::Kit) } } });
        }
        /// To Aphelion, or to an app on this Mac that the extension would like to talk to. There is no way to those.
        #[unsafe(method(webExtensionController:sendMessage:toApplicationWithIdentifier:forExtensionContext:replyHandler:))]
        unsafe fn said(&self, _a: &WKWebExtensionController, m: &objc2::runtime::AnyObject, to: Option<&NSString>, c: &Ctx, done: &DynBlock<dyn Fn(*mut objc2::runtime::AnyObject, *mut NSError)>) {
            if !to.is_some_and(|t| t.to_string() == "aphelion") { let e = refused(); return done.call((null_mut(), Retained::as_ptr(&e).cast_mut())) }
            let done = done.copy();
            answer(c, &super::web::value(Some(m)), Box::new(move |v| {
                let d = NSData::with_bytes(v.to_string().as_bytes());
                match NSJSONSerialization::JSONObjectWithData_options_error(&d, NSJSONReadingOptions::empty()) { Ok(o) => done.call((Retained::as_ptr(&o).cast_mut(), null_mut())), Err(e) => done.call((null_mut(), Retained::as_ptr(&e).cast_mut())) }
            }));
        }
        #[unsafe(method(webExtensionController:connectUsingMessagePort:forExtensionContext:completionHandler:))]
        unsafe fn line(&self, _a: &WKWebExtensionController, _p: &WKWebExtensionMessagePort, _c: &Ctx, done: Said) { no(done) }
        /// Its small window hangs from the extensions button.
        #[unsafe(method(webExtensionController:presentPopupForAction:forExtensionContext:completionHandler:))]
        unsafe fn popup(&self, _a: &WKWebExtensionController, x: &WKWebExtensionAction, c: &Ctx, done: Said) {
            let (Some(w), Some(p)) = (super::key_win(), unsafe { x.popupPopover() }) else { return no(done) };
            let at = w.hits.borrow().iter().find(|h| h.1 == Hit::Kit).map_or(r(40.0, w.shell.whole().1 - 80.0, 30.0, 30.0), |h| h.0);
            p.setAppearance(NSAppearance::appearanceNamed(unsafe { NSAppearanceNameDarkAqua }).as_deref());
            p.showRelativeToRect_ofView_preferredEdge(ns(at), &w.shell.bar, NSRectEdge::MinY);
            with(|a| *a.plat.popup.borrow_mut() = Some(p));
            SHOWN.set(true);
            let v = unsafe { x.popupWebView() };
            POPUP.with(|p| *p.borrow_mut() = v.clone());
            if let (Some(v), Some(e)) = (v, which(c)) { peer(Rc::downgrade(&w), e.id, v, 0) }
            ok(done)
        }
    }
);

#[cfg(test)]
mod classes {
    /// In a test, a class says when the system doesn't know one of the methods it claims to stand in for.
    #[test]
    fn the_system_knows_every_method() { <super::TabFace as objc2::ClassType>::class(); <super::WinFace as objc2::ClassType>::class(); <super::Agent as objc2::ClassType>::class(); }
}
