//! Extensions on the Mac. WebKit runs them, from macOS 15.4 on; here it learns which windows and tabs there are, and what an
//! extension may do with them. Tabs that go through Tor are never among them.
use super::draw::ns;
use super::shell::nothing;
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
use serde_json::json;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ptr::{NonNull, null_mut};
use std::rc::{Rc, Weak};

pub const SCHEME: &str = "webkit-extension";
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
}
thread_local!(static ENGINE: RefCell<Option<Rc<Engine>>> = RefCell::default());
fn engine() -> Option<Rc<Engine>> {
    if !works() { return None }
    if let Some(e) = ENGINE.with(|e| e.borrow().clone()) { return Some(e) }
    // Their own pages go the way of Everyday, and that has to be set before anything runs.
    super::ways::data(0);
    let e = unsafe {
        let how = WKWebExtensionControllerConfiguration::defaultConfiguration(mtm());
        let all = WKWebExtensionController::initWithConfiguration(WKWebExtensionController::alloc(mtm()), &how);
        let agent: Retained<Agent> = msg_send![Agent::alloc(mtm()), init];
        all.setDelegate(Some(ProtocolObject::from_ref(&*agent)));
        Rc::new(Engine { all, _agent: agent, live: RefCell::default(), tabs: RefCell::default(), wins: RefCell::default(), known: RefCell::default(), front: Cell::new(0), coming: Cell::new(0), waiting: RefCell::default() })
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

pub fn load(e: &Ext, done: impl FnOnce(Result<(), String>) + 'static) {
    let Some(en) = engine() else { return done(Err(NEEDS.into())) };
    let (e, done) = (e.clone(), Cell::new(Some(done)));
    en.coming.set(en.coming.get() + 1);
    let url = NSURL::fileURLWithPath_isDirectory(&s(&e.dir.display().to_string()), true);
    let got = RcBlock::new(move |x: *mut WKWebExtension, err: *mut NSError| {
        let Some(done) = done.take() else { return };
        let r = match unsafe { x.as_ref() } { Some(x) => start(&en, &e, x), None => Err(why(unsafe { err.as_ref() })) };
        en.coming.set(en.coming.get() - 1);
        if cfg!(feature = "drive") { println!("extension {} {:?}", e.name, r) }
        done(r);
        if en.coming.get() == 0 { for f in en.waiting.take() { f() } }
    });
    unsafe { WKWebExtension::extensionWithResourceBaseURL_completionHandler(&url, &got, mtm()) };
}
fn why(e: Option<&NSError>) -> String {
    if let Some(e) = e { eprintln!("aphelion: extension: {}", e.localizedDescription()) }
    "WebKit, which shows the pages on a Mac, can’t run it.".into()
}
fn start(en: &Rc<Engine>, e: &Ext, x: &WKWebExtension) -> Result<(), String> {
    unload(&e.id);
    unsafe {
        let c = Ctx::contextForExtension(x);
        // The same name every time, or it wouldn't find what it saved.
        c.setUniqueIdentifier(&s(&e.id));
        if let Some(u) = NSURL::URLWithString(&s(&format!("{SCHEME}://{}/", e.id))) { c.setBaseURL(&u) }
        c.setInspectable(true);
        c.setHasAccessToPrivateData(e.private);
        // You said yes to these when you added it. Anything beyond them asks.
        let yes = WKWebExtensionContextPermissionStatus::GrantedExplicitly;
        for p in x.requestedPermissions().iter() { c.setPermissionStatus_forPermission(yes, &p) }
        for p in x.allRequestedMatchPatterns().iter() { c.setPermissionStatus_forMatchPattern(yes, &p) }
        en.live.borrow_mut().insert(e.id.clone(), c.clone());
        // It asks for the windows and tabs by itself now, and hears of changes from then on.
        *en.known.borrow_mut() = look();
        if let Err(err) = en.all.loadExtensionContext_error(&c) { en.live.borrow_mut().remove(&e.id); return Err(why(Some(&err))) }
        #[cfg(feature = "drive")]
        for err in c.errors().iter() { println!("extension {} says {}", e.name, err.localizedDescription()) }
    }
    sync();
    Ok(())
}
pub fn unload(id: &str) {
    let Some(en) = engine() else { return };
    let c = en.live.borrow_mut().remove(id);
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
fn context(id: &str) -> Option<Retained<Ctx>> { engine()?.live.borrow().get(id).cloned() }
/// Whose context this is.
fn which(c: &Ctx) -> Option<Ext> { ext::get(&unsafe { c.uniqueIdentifier() }.to_string()) }

// ── its button ──

fn face_of(w: &Win) -> Option<Retained<TabFace>> { let t = w.current().filter(|t| !w.via_tor(t))?; let en = engine()?; Some(tab_face(&en, w, t.id)) }
pub fn press(w: &Rc<Win>, e: &Ext) {
    let Some(c) = context(&e.id) else { return };
    let f = face_of(w);
    unsafe { c.performActionForTab(f.as_deref().map(ProtocolObject::from_ref)) }
}
/// The few letters it wants to show, such as how many it stopped.
pub fn badge(w: &Win, id: &str) -> String {
    let Some(c) = context(id) else { return String::new() };
    let f = face_of(w);
    unsafe { c.actionForTab(f.as_deref().map(ProtocolObject::from_ref)) }.map(|a| unsafe { a.badgeText() }.to_string()).unwrap_or_default()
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
    let how = if f.contains(NSEventModifierFlags::Option) { 2 } else { f.contains(NSEventModifierFlags::Shift) as u8 };
    if f.contains(NSEventModifierFlags::Command) && (["q", "h", ",", "m", "z", "x", "c", "v", "a"].contains(&&*typed) && how == 0 || app::MENUS.iter().flat_map(|m| m.1).any(|i| i.1 == typed && i.2 == how)) { return false }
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
    w.ask(Ask { bar: None, title: format!("{} wants more", e.name), sub: if list.is_empty() { "It asks for something it didn’t need before.".into() } else { format!("It asks to:\n{}", list.join("\n")) }, tab: None, skip: Some(Box::new(skip)), acts: vec![("Allow", Box::new(move |_| yes())), ("Don’t allow", Box::new(move |_| no()))] });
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
        /// Its small window hangs from the extensions button.
        #[unsafe(method(webExtensionController:presentPopupForAction:forExtensionContext:completionHandler:))]
        unsafe fn popup(&self, _a: &WKWebExtensionController, x: &WKWebExtensionAction, _c: &Ctx, done: Said) {
            let (Some(w), Some(p)) = (super::key_win(), unsafe { x.popupPopover() }) else { return no(done) };
            let at = w.hits.borrow().iter().find(|h| h.1 == Hit::Kit).map_or(r(w.shell.stage().0 - 60.0, 0.0, 30.0, 30.0), |h| h.0);
            p.setAppearance(NSAppearance::appearanceNamed(unsafe { NSAppearanceNameDarkAqua }).as_deref());
            p.showRelativeToRect_ofView_preferredEdge(ns(at), &w.shell.bar, NSRectEdge::MaxY);
            with(|a| *a.plat.popup.borrow_mut() = Some(p));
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
