//! One web page on the Mac (WebKit), and what WebKit reports back.
use super::draw::ns;
use super::shell::{Shell, alert, nothing};
use super::{BLOCK, CLEAN, LOCAL, SIGNAL, ways};
use crate::app::{self, End};
use crate::{block, lookup, net, pages};
use crate::profile::{Profile, Route};
use crate::ui::{self, R};
use crate::win::Win;
use block2::{DynBlock, RcBlock};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool, ProtocolObject, Sel};
use objc2::{AllocAnyThread, DefinedClass, class, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send, sel};
use objc2_app_kit::*;
use objc2_foundation::*;
use objc2_quartz_core::{CABasicAnimation, CAMediaTiming, CASpringAnimation, CATransaction};
use objc2_web_kit::*;
use serde_json::{Value, json};
use std::cell::{Cell, OnceCell};
use std::ffi::c_void;
use std::ptr::NonNull;
use std::rc::{Rc, Weak};
use std::sync::OnceLock;

fn s(v: &str) -> Retained<NSString> { NSString::from_str(v) }
const KEYS: [&str; 7] = ["title", "URL", "loading", "estimatedProgress", "themeColor", "_isPlayingAudio", "fullscreenState"];

/// The same user agent as the Safari on this Mac. It is the same engine, and it blends in.
pub(super) fn user_agent(phone: bool) -> String {
    static V: OnceLock<String> = OnceLock::new();
    let v = V.get_or_init(|| NSBundle::bundleWithPath(ns_string!("/Applications/Safari.app")).and_then(|b| b.objectForInfoDictionaryKey(ns_string!("CFBundleShortVersionString"))).and_then(|o| o.downcast::<NSString>().ok()).map_or("27.2".into(), |s| s.to_string()));
    if phone { format!("Mozilla/5.0 (iPhone; CPU iPhone OS 18_7 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/{v} Mobile/15E148 Safari/604.1") }
    else { format!("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/{v} Safari/605.1.15") }
}
pub fn store_for(private: bool, mtm: MainThreadMarker) -> Retained<WKWebsiteDataStore> {
    if private { ways::fresh_private(mtm) } else { unsafe { WKWebsiteDataStore::defaultDataStore(mtm) } }
}

const AGAIN: &str = "Send the form again?";
/// A sleeping page: its history and scroll position, and whether it was the answer to a form.
pub struct Saved(Retained<AnyObject>, bool);
#[derive(Default)]
struct Info {
    private: bool,
    route: Route,
    profile: u32,
    agent: Cell<bool>,
    /// Asked for your own network since the page was opened.
    asked: Cell<bool>,
    /// The block lists don't count for the page that is open. When newer ones come, it keeps the ones it knows, which are in here, until it goes
    /// somewhere else: a page leaves a list alone by its name, and the new ones have other names.
    pub off: Cell<bool>,
    kept: std::cell::RefCell<Vec<objc2::rc::Retained<WKContentRuleList>>>,
    /// Newer lists came while it was open, and it doesn't have them.
    old: Cell<bool>,
    /// How often each list has stopped an address on this page. Two lists often know the same one, and that is still one request.
    told: std::cell::RefCell<std::collections::HashMap<u64, Vec<(String, u32)>>>,
    /// The website it was last on its way to, also when that one only sends it on.
    heading: std::cell::RefCell<String>,
    /// The page that says Focus keeps this site closed is on its way.
    shut: Cell<bool>,
    /// The page on its way, and the one that is open, is the answer to a form. Loading it again would send that again: an order would be placed twice.
    sending: Cell<bool>,
    sent: Cell<bool>,
    /// You said that it may be sent again.
    again: Cell<bool>,
    /// The next page would be that answer once more, in a tab that wakes up or whose engine stopped. On macOS 15 WebKit asks for it like
    /// for any other page then, and sends the form again.
    woken: Cell<bool>,
    /// There is a page. Not in a tab that wakes up, nor when the engine under it has stopped.
    there: Cell<bool>,
    /// How many alerts this page has put up, and whether you had enough of them.
    says: Cell<(u32, bool)>,
    /// On its way to full screen, and full screen that broke off on the way.
    filling: Cell<bool>,
    /// Another page lies on top of it, and it goes in a moment.
    under: Cell<bool>,
    /// Where it belongs in the window, and how round its corners are.
    spot: Cell<Option<(R, f64)>>,
    broken: Cell<bool>,
    /// It shows an extension's own pages, and nothing else.
    ext: bool,
    /// A website opened it, and can go on sending it places.
    by_page: bool,
    /// The scripts Aphelion put in, so the ones of extensions stay when they are renewed.
    mine: std::cell::RefCell<Vec<Retained<WKUserScript>>>,
    /// The address without a secure connection that WebKit tries to open with one.
    plain: std::cell::RefCell<Option<String>>,
    /// The device on your own network that the page here asks about.
    own: std::cell::RefCell<Option<String>>,
    /// The names that stay on screen, for each page and frame that asked what to hide.
    spared: std::cell::RefCell<std::collections::HashMap<String, std::collections::HashSet<String>>>,
}
/// WebKit's own protection against being recognized. Its source tells what the numbers do, whatever they are called there:
/// 64 blurs drawings, sound and screen sizes, 256 takes tracking codes out of links.
const PRINTS: usize = 64 | 256;
impl Info {
    /// WebKit may ask a second time, for the secure address it made itself.
    fn asked_same(&self, url: &str) -> bool { self.plain.borrow().as_deref().and_then(net::secure).is_some_and(|s| s == url) }
}
/// What a website brought along to prove who it is. Named the way the system names it: a test build compares the two and stops at any other name.
#[repr(C)]
struct Trust { _own: [u8; 0] }
// SAFETY: only ever behind a pointer that comes from the system and goes back to it.
unsafe impl objc2::encode::RefEncode for Trust { const ENCODING_REF: objc2::encode::Encoding = objc2::encode::Encoding::Pointer(&objc2::encode::Encoding::Struct("__SecTrust", &[])); }
#[cfg(test)]
mod trust {
    use objc2::encode::RefEncode;
    use objc2::{class, sel};
    /// Both calls that carry it, compared with what this very system says about them.
    #[test]
    fn is_named_the_way_the_system_does() {
        let ours = super::Trust::ENCODING_REF.to_string();
        let gives = class!(NSURLProtectionSpace).instance_method(sel!(serverTrust)).unwrap().return_type().to_string_lossy().into_owned();
        let takes = class!(NSURLCredential).class_method(sel!(credentialForTrust:)).unwrap().argument_type(2).unwrap().to_string_lossy().into_owned();
        assert_eq!((ours.as_str(), ours.as_str()), (gives.as_str(), takes.as_str()));
    }
}
/// Who asks for a login, and how often that went wrong. WebKit gives us a stand-in that only passes calls on to the real thing.
/// objc2 looks for the method first in a test build, doesn't find it on a stand-in, and stops. So these two are called without looking.
fn asked(c: &NSURLAuthenticationChallenge) -> Option<(Retained<NSURLProtectionSpace>, isize)> {
    // SAFETY: both are documented methods without arguments. One gives an object, the other a number, and each is called as just that.
    unsafe {
        let send = objc2::ffi::objc_msgSend as unsafe extern "C-unwind" fn();
        let space: unsafe extern "C-unwind" fn(*const NSURLAuthenticationChallenge, objc2::runtime::Sel) -> *mut NSURLProtectionSpace = std::mem::transmute(send);
        let count: unsafe extern "C-unwind" fn(*const NSURLAuthenticationChallenge, objc2::runtime::Sel) -> isize = std::mem::transmute(send);
        Some((Retained::retain(space(c, sel!(protectionSpace)))?, count(c, sel!(previousFailureCount))))
    }
}
/// Asks for the name and password of a site that won't show anything without. In a tab you aren't looking at it waits until you are.
fn sign_in(at: Option<Weak<Win>>, v: View, site: String, secure: bool, again: bool, done: Box<dyn FnOnce(Option<Retained<NSURLCredential>>)>) {
    let Some(w) = at.as_ref().and_then(Weak::upgrade).filter(|w| w.tab_of(&v).is_some()) else { return done(None) };
    let seen = w.tab_of(&v).is_some_and(|t| t.id == w.active.get() || w.any_tab(t.id).is_some() && w.tab(t.id).is_none()) && !w.locked.get() && w.shell.window.attachedSheet().is_none();
    if !seen { return super::later(0.4, move || sign_in(at, v, site, secure, again, done)) }
    super::later(0.0, move || {
        let mtm = MainThreadMarker::new().unwrap();
        let say = match (again, secure) {
            (true, true) => "That name or password wasn’t right.",
            (true, false) => "That name or password wasn’t right. This connection isn’t encrypted, so others on the network could read them.",
            (false, true) => "The site asks for them before it shows this page.",
            (false, false) => "This connection isn’t encrypted, so others on the network could read them.",
        };
        #[cfg(feature = "drive")]
        {
            // Nobody is there to type, so a test says beforehand what it would be.
            println!("sign in {site:?} {say}");
            let _ = mtm;
            let who = std::env::var("APHELION_SIGN").ok().filter(|_| !again).and_then(|s| s.split_once(' ').map(|(a, b)| (a.to_string(), b.to_string())));
            return done(who.map(|(n, p)| NSURLCredential::credentialWithUser_password_persistence(&s(&n), &s(&p), NSURLCredentialPersistence::ForSession)));
        }
        #[cfg(not(feature = "drive"))]
        {
            let p = alert(mtm, &format!("Sign in to {site}"), say);
            p.addButtonWithTitle(ns_string!("Sign In"));
            p.addButtonWithTitle(ns_string!("Cancel"));
            let (name, word, both) = (NSTextField::new(mtm), NSSecureTextField::new(mtm), NSView::new(mtm));
            both.setFrame(super::draw::rect(0.0, 0.0, 260.0, 58.0));
            for (f, y, hint) in [(&*name, 34.0, "Name"), (&**word, 0.0, "Password")] { f.setFrame(super::draw::rect(0.0, y, 260.0, 24.0)); f.setPlaceholderString(Some(&s(hint))); both.addSubview(f) }
            unsafe { name.setNextKeyView(Some(&word)); word.setNextKeyView(Some(&name)); }
            p.setAccessoryView(Some(&both));
            p.window().setInitialFirstResponder(Some(&name));
            let yes = p.runModal() == NSAlertFirstButtonReturn;
            done(yes.then(|| NSURLCredential::credentialWithUser_password_persistence(&name.stringValue(), &word.stringValue(), NSURLCredentialPersistence::ForSession)));
        }
    });
}
#[derive(Clone)]
pub struct View { pub web: Retained<WKWebView>, info: Rc<Info> }

/// Lets go of a page. One that still goes into or out of full screen has to finish that first: WebKit stops the whole app otherwise.
/// Full screen that broke off halfway, behind the lock screen for example, never finishes. Such a page is emptied and kept until you quit.
fn part(v: View, asked: bool) {
    if unsafe { v.web.fullscreenState() } == WKFullscreenState::NotInFullscreen && !v.info.filling.get() {
        v.web.removeFromSuperview();
        if v.info.broken.get() {
            unsafe { v.web.loadHTMLString_baseURL(&s(""), None) };
            std::mem::forget(v.web.clone());
        }
        return;
    }
    if !asked { unsafe { v.web.evaluateJavaScript_completionHandler(&s("document.exitFullscreen?.().catch(()=>{})"), None) } }
    super::later(0.3, move || part(v, true));
}
/// Looks whether the page got to full screen, for five seconds.
fn fills(v: View, left: u32) {
    let there = unsafe { v.web.fullscreenState() } == WKFullscreenState::InFullscreen;
    if !there && left > 0 { return super::later(0.2, move || fills(v, left - 1)) }
    v.info.broken.set(!there);
    v.info.filling.set(false);
}
/// Runs a script of Aphelion's own, apart from the page's. WebKit takes every script an app sends for a click of yours,
/// and for a few seconds after that a page may open windows and other apps. Its own way to leave the click out is asked for first.
pub fn quietly(web: &WKWebView, js: &str, frame: Option<&WKFrameInfo>, done: Option<&DynBlock<dyn Fn(*mut AnyObject, *mut NSError)>>) {
    let (js, world) = (s(js), unsafe { WKContentWorld::worldWithName(&s("aphelion"), web.mtm()) });
    unsafe {
        if web.respondsToSelector(sel!(_evaluateJavaScript:asAsyncFunction:withSourceURL:withArguments:forceUserGesture:inFrame:inWorld:completionHandler:)) {
            msg_send![web, _evaluateJavaScript: &*js, asAsyncFunction: false, withSourceURL: None::<&NSURL>, withArguments: None::<&NSDictionary>, forceUserGesture: false, inFrame: frame, inWorld: &*world, completionHandler: done]
        } else if web.respondsToSelector(sel!(_evaluateJavaScript:withSourceURL:inFrame:inContentWorld:withUserGesture:completionHandler:)) {
            msg_send![web, _evaluateJavaScript: &*js, withSourceURL: None::<&NSURL>, inFrame: frame, inContentWorld: &*world, withUserGesture: false, completionHandler: done]
        } else { web.evaluateJavaScript_inFrame_inContentWorld_completionHandler(&js, frame, &world, done) }
    }
}
/// Everything the page and its engine tell the window goes to this one from now on.
/// SAFETY for these three: the window outlives the page, or unties it first.
unsafe fn tie(web: &WKWebView, d: &Delegate) {
    unsafe {
        web.setNavigationDelegate(Some(ProtocolObject::from_ref(d)));
        web.setUIDelegate(Some(ProtocolObject::from_ref(d)));
        if web.respondsToSelector(sel!(_setFindDelegate:)) { let _: () = msg_send![web, _setFindDelegate: d]; }
        for k in KEYS { web.addObserver_forKeyPath_options_context(d, &s(k), NSKeyValueObservingOptions::New, std::ptr::null_mut()) }
    }
}
unsafe fn untie(web: &WKWebView, d: &Delegate) {
    unsafe {
        for k in KEYS { web.removeObserver_forKeyPath(d, &s(k)) }
        web.setNavigationDelegate(None);
        web.setUIDelegate(None);
        if web.respondsToSelector(sel!(_setFindDelegate:)) { let _: () = msg_send![web, _setFindDelegate: std::ptr::null::<AnyObject>()]; }
    }
}
unsafe fn hear(c: &WKUserContentController, d: &Delegate) {
    unsafe {
        c.addScriptMessageHandler_name(ProtocolObject::from_ref(d), &s("aphelion"));
        c.addScriptMessageHandler_contentWorld_name(ProtocolObject::from_ref(d), &WKContentWorld::worldWithName(&s("aphelion"), c.mtm()), &s("aphelionwatch"));
    }
}
/// Only for measuring: APHELION_WITHOUT=scripts,lists,ext leaves those out, to see what each of them costs. nowait and pool: the old way.
fn without(what: &str) -> bool { cfg!(feature = "drive") && std::env::var("APHELION_WITHOUT").is_ok_and(|v| v.split(',').any(|w| w == what)) }
/// What all pages share. Apple says this has no effect any more, but every pool finds out for itself which fonts there are, and
/// that takes a while in which nothing else happens. With one of its own that was so for every new tab. Tor keeps to itself.
#[allow(deprecated)]
fn pool(tor: bool, mtm: MainThreadMarker) -> Retained<WKProcessPool> {
    thread_local!(static POOLS: [std::cell::OnceCell<Retained<WKProcessPool>>; 2] = const { [const { std::cell::OnceCell::new() }; 2] });
    POOLS.with(|p| p[tor as usize].get_or_init(|| tor.then(|| super::tor::pool(mtm)).flatten().unwrap_or_else(|| unsafe { WKProcessPool::new(mtm) })).clone())
}
impl Info {
    /// False when another list has said the same about this request already.
    fn first_to_tell(&self, list: &str, url: &str) -> bool {
        use std::hash::{BuildHasher, Hasher};
        let mut told = self.told.borrow_mut();
        // A page that asks for something new all day long.
        if told.len() > 20_000 { told.clear() }
        let key = { let mut h = std::hash::BuildHasherDefault::<std::hash::DefaultHasher>::default().build_hasher(); h.write(url.as_bytes()); h.finish() };
        let l = told.entry(key).or_default();
        let most = l.iter().map(|x| x.1).max().unwrap_or(0);
        let n = match l.iter_mut().find(|x| x.0 == list) { Some(x) => { x.1 += 1; x.1 } None => { l.push((list.into(), 1)); 1 } };
        n > most
    }
}
#[test]
fn one_request_counts_once() {
    let i = Info::default();
    let l: Vec<bool> = [("a", "x"), ("b", "x"), ("a", "x"), ("b", "x"), ("b", "y"), ("b", "y"), ("a", "y")].iter().map(|(l, u)| i.first_to_tell(l, u)).collect();
    assert_eq!(l, [true, false, true, false, true, true, false]);
}

impl View {
    /// There is no secure connection, so without one after all. Only in normal windows: private ones ask first.
    fn go_plain(&self) { if let Some(url) = self.info.plain.take() { app::let_plain(&url, false, None); self.load(&url) } }
    /// `popup`: the settings WebKit hands over when a page opens a window; they keep the two connected. `ext`: they are for the
    /// pages of an extension, where Aphelion's own scripts and block lists have no business.
    pub fn make(shell: &Shell, tor: bool, profile: &Profile, popup: Option<&WKWebViewConfiguration>, ext: bool) -> View {
        let mtm = shell.window.mtm();
        let d = &shell.delegate;
        let (data, route) = if !shell.private { ways::data(profile.id) } else { (shell.data.borrow().clone(), if tor { Route::Tor } else { ways::private_route() }) };
        let tor = route == Route::Tor;
        let info = Rc::new(Info { private: shell.private, route, profile: profile.id, ext, by_page: popup.is_some(), ..Default::default() });
        unsafe {
            let own = WKWebViewConfiguration::new(mtm);
            let c = popup.unwrap_or(&own);
            let control = WKUserContentController::new(mtm);
            hear(&control, d);
            app::with(|a| {
                if !without("lists") { for (_, r) in a.plat.rules.borrow().iter() { control.addContentRuleList(r) } }
                if let Some(g) = a.plat.guard.borrow().as_ref().filter(|_| tor) { control.addContentRuleList(g) }
            });
            if !ext { c.setUserContentController(&control) }
            // When a page comes back to the window, WebKit lets the whole app wait until that page has painted itself, up to a quarter
            // of a second. A busy site would hold up everything that way. What it looked like last is there at once anyway.
            if !without("nowait") && c.respondsToSelector(sel!(_setWaitsForPaintAfterViewDidMoveToWindow:)) { let _: () = msg_send![c, _setWaitsForPaintAfterViewDidMoveToWindow: false]; }
            #[allow(deprecated)]
            if popup.is_none() {
                if !without("pool") { c.setProcessPool(&pool(tor, mtm)) }
                // Extensions stay out of everything that goes through Tor.
                if !tor && !without("ext") { super::ext::join(c) }
                c.setWebsiteDataStore(&data);
                c.setURLSchemeHandler_forURLScheme(Some(ProtocolObject::from_ref(&**d)), &s("aphelion"));
                let p = c.preferences();
                // WebKit's pretend camera, so tests never touch the real one.
                #[cfg(feature = "drive")]
                let _: () = msg_send![&p, _setMockCaptureDevicesEnabled: true];
                p.setElementFullscreenEnabled(true);
                p.setJavaScriptCanOpenWindowsAutomatically(false);
                p.setTabFocusesLinks(true);
                p.setInactiveSchedulingPolicy(WKInactiveSchedulingPolicy::Throttle);
                if p.respondsToSelector(sel!(_setAllowsPictureInPictureMediaPlayback:)) {
                    let _: () = msg_send![&p, _setAllowsPictureInPictureMediaPlayback: true];
                }
                if tor || shell.private { super::tor::plain_fonts(&p) }
                match route { Route::Tor => super::tor::harden(&p), Route::Lookups => super::tor::no_lookups(&p), Route::Normal => 0 };
            }
            let web = WKWebView::initWithFrame_configuration(WKWebView::alloc(mtm), shell.stage.bounds(), c);
            web.setCustomUserAgent(Some(&s(&user_agent(false))));
            // In full screen WebKit measures how much of a page lies under the title bar, while that window still slides in. Now and then it came
            // to all of it: the page was nothing high, and the screen stayed white. Here no page ever lies under one.
            if web.respondsToSelector(sel!(_setAutomaticallyAdjustsContentInsets:)) { let _: () = msg_send![&web, _setAutomaticallyAdjustsContentInsets: false]; }
            web.setAllowsBackForwardNavigationGestures(true);
            web.setAllowsMagnification(true);
            web.setInspectable(true);
            web.setUnderPageBackgroundColor(Some(&super::draw::color((0.035, 0.04, 0.052, 1.0))));
            // Whether this Mac is dark is one more thing to know you by.
            if tor { web.setAppearance(NSAppearance::appearanceNamed(NSAppearanceNameAqua).as_deref()) }
            tie(&web, d);
            let v = View { web, info };
            v.scripts();
            // Tests stay silent, and also run behind a locked screen where pages would act as if hidden.
            #[cfg(feature = "drive")]
            {
                v.set_muted(true);
                // bench/ wants the app as people have it, and there pages rest while nobody sees them. WITHOUT=hiding: also behind a locked screen.
                if (std::env::var_os("APHELION_LIVE").is_none() || without("hiding")) && v.web.respondsToSelector(sel!(_setWindowOcclusionDetectionEnabled:)) { let _: () = msg_send![&v.web, _setWindowOcclusionDetectionEnabled: false]; }
            }
            v
        }
    }
    fn control(&self) -> Retained<WKUserContentController> { unsafe { self.web.configuration().userContentController() } }

    pub fn scripts(&self) {
        if self.info.ext || without("scripts") { return }
        let mtm = self.web.mtm();
        let start = WKUserScriptInjectionTime::AtDocumentStart;
        unsafe {
            let c = self.control();
            let old = self.info.mine.take();
            if c.respondsToSelector(sel!(_removeUserScript:)) { for o in &old { let _: () = msg_send![&c, _removeUserScript: &**o]; } } else { c.removeAllUserScripts() }
            let world = WKContentWorld::worldWithName(&s("aphelion"), mtm);
            let add = |u: Retained<WKUserScript>| { c.addUserScript(&u); self.info.mine.borrow_mut().push(u) };
            let page = |js: &str| add(WKUserScript::initWithSource_injectionTime_forMainFrameOnly(WKUserScript::alloc(mtm), &s(js), start, false));
            add(WKUserScript::initWithSource_injectionTime_forMainFrameOnly_inContentWorld(WKUserScript::alloc(mtm), &s(&pages::own_js(self.info.private)), start, false, &world));
            page(&pages::page_js(self.tor(), self.info.private));
            if self.info.route == Route::Lookups { page(lookup::GUARD_JS) }
            if self.info.agent.get() { add(WKUserScript::initWithSource_injectionTime_forMainFrameOnly(WKUserScript::alloc(mtm), &s(&pages::agent_js()), start, true)) }
        }
    }
    /// The developer tools' helper. Only in pages being inspected.
    pub fn agent(&self, on: bool) {
        let Some(d) = (unsafe { self.web.navigationDelegate() }) else { return };
        if self.info.ext || self.info.agent.replace(on) == on { return }
        unsafe {
            if on { let _: () = msg_send![&self.control(), addScriptMessageHandler: &*d, name: ns_string!("apheliondev")]; } else { self.control().removeScriptMessageHandlerForName(ns_string!("apheliondev")) }
        }
        self.scripts();
        if on { self.run(&pages::agent_js(), false) } else { self.run("window.__apheliondev&&__apheliondev({c:'off'})", false) }
    }

    pub fn tor(&self) -> bool { self.info.route == Route::Tor }
    /// The name this page's window or profile has in Tor. Nothing: it doesn't go there.
    pub fn who(&self, w: Option<&Win>) -> Option<String> {
        self.tor().then(|| if !self.info.private { ways::who(self.info.profile) } else { w.map_or_else(String::new, |w| if w.tor.get() { w.shell.way.borrow().clone() } else { ways::who(ways::PRIVATE) }) })
    }
    /// Whether a block list that is only ready now belongs in this page.
    pub fn wants(&self, list: &str) -> bool { list != super::GUARD || self.tor() }
    /// A newer list in the place of `before`. Not while the page that is open has blocking turned off.
    pub fn swap_rules(&self, name: &str, before: Option<&objc2::rc::Retained<WKContentRuleList>>, new: &WKContentRuleList) {
        if self.info.off.get() && super::BLOCK.contains(&name) {
            // Without one before it, right after launch, this page has none, and it stays like that too.
            self.info.old.set(true);
            return self.info.kept.borrow_mut().extend(before.cloned());
        }
        let c = unsafe { self.web.configuration().userContentController() };
        unsafe { if let Some(b) = before { c.removeContentRuleList(b) } c.addContentRuleList(new) }
    }
    /// It goes somewhere else, so now it gets the ones of today.
    fn todays_rules(&self) {
        self.info.kept.take();
        if !self.info.old.take() { return }
        let c = unsafe { self.web.configuration().userContentController() };
        unsafe { c.removeAllContentRuleLists() }
        app::with(|a| {
            for (_, r) in a.plat.rules.borrow().iter() { unsafe { c.addContentRuleList(r) } }
            if let Some(g) = a.plat.guard.borrow().as_ref().filter(|_| self.tor()) { unsafe { c.addContentRuleList(g) } }
        });
    }
    pub fn same(&self, o: &View) -> bool { std::ptr::eq(&*self.web, &*o.web) }
    pub fn load(&self, url: &str) {
        let (web, Some(u)) = (self.web.clone(), NSURL::URLWithString(&s(url))) else { return };
        // Also when the shield or "Fix this page" asks for it again: right after launch the block lists may not be there yet.
        let (me, tor, to) = (self.clone(), self.tor(), url.to_string());
        app::when_ready(url, move || { me.calm(&u.absoluteString().map(|t| t.to_string()).unwrap_or_default(), move || { if tor { crate::tor::soon(&to) } unsafe { web.loadRequest(&NSURLRequest::requestWithURL(&u)); } }) });
    }
    /// Until the page has painted itself, the window's own dark shows and not WebKit's white. Only for a page that has a color of its own.
    pub fn dark(&self) { if self.web.respondsToSelector(sel!(_setDrawsBackground:)) { let _: () = unsafe { msg_send![&self.web, _setDrawsBackground: false] }; } }
    /// The page fills the screen, the way a video does. Only while someone can see it.
    pub fn fill(&self) {
        let seen = self.web.window().is_some_and(|w| w.isVisible() && w.occlusionState().contains(NSWindowOcclusionState::Visible));
        if !seen && !(cfg!(feature = "drive") && std::env::var("APHELION_FILL").is_ok_and(|v| v == "locked")) { return }
        self.info.filling.set(true);
        self.run("document.documentElement.requestFullscreen?.().catch(()=>{})", false);
        fills(self.clone(), 25);
    }
    /// A page of Aphelion in the place of the one at this address, which couldn't be opened.
    pub fn stand_in(&self, url: &str, html: &str) {
        if let Some(t) = app::windows().into_iter().find_map(|w| w.tab_of(self)) { t.failed.set(true) }
        self.info.woken.set(false);
        unsafe { self.web.loadHTMLString_baseURL(&s(html), NSURL::URLWithString(&s(url)).as_deref()); }
    }
    /// Dark behind Aphelion's own pages, so nothing flashes before they have drawn. White is what websites expect.
    pub fn behind(&self, url: &str) { if self.web.respondsToSelector(sel!(_setDrawsBackground:)) { let _: () = unsafe { msg_send![&self.web, _setDrawsBackground: !url.starts_with("aphelion:")] }; } }
    /// Aphelion's own pages never wait.
    fn calm(&self, url: &str, f: impl FnOnce() + 'static) { if url.starts_with("aphelion:") { f() } else { ways::when_calm(self.tor(), f) } }
    pub fn restore(&self, saved: Saved, url: &str) { let web = self.web.clone(); self.info.woken.set(saved.1); self.calm(url, move || unsafe { web.setInteractionState(Some(&saved.0)) }) }
    /// Words of Aphelion in the place of the page at this address, whose engine is gone.
    pub fn instead(&self, url: &str, html: &str) { self.stand_in(url, html) }
    /// How much memory the page's own engine uses, in bytes. None: this WebKit doesn't say which one that is.
    pub fn memory(&self, done: impl FnOnce(Option<u64>) + 'static) {
        // What the system counts for a process. Only the number that is asked for has a name here.
        #[repr(C)]
        struct Counts { before: [u64; 9], footprint: u64, after: [u64; 27] }
        const _: () = assert!(size_of::<Counts>() == 296 && std::mem::offset_of!(Counts, footprint) == 72);
        unsafe extern "C" { fn proc_pid_rusage(pid: i32, flavor: i32, into: *mut Counts) -> i32; }
        if !self.web.respondsToSelector(sel!(_webProcessIdentifier)) { return done(None) }
        // SAFETY: a private WebKit call, checked first. `Counts` has the size and the places of rusage_info_v4, which flavor 4 fills.
        done(unsafe {
            let pid: i32 = msg_send![&*self.web, _webProcessIdentifier];
            let mut c = Counts { before: [0; 9], footprint: 0, after: [0; 27] };
            (pid > 1 && proc_pid_rusage(pid, 4, &mut c) == 0).then_some(c.footprint)
        })
    }
    /// Ends the engine under a page that doesn't answer. `on_died` hears about it, and the page loads again.
    pub fn cut_short(&self) {
        unsafe extern "C" { fn kill(pid: i32, signal: i32) -> i32; }
        if !self.web.respondsToSelector(sel!(_webProcessIdentifier)) { return self.reload() }
        // SAFETY: a private WebKit call, checked first. The process is WebKit's helper for this page only.
        unsafe { let pid: i32 = msg_send![&*self.web, _webProcessIdentifier]; if pid > 1 { kill(pid, 9); } else { self.reload() } }
    }
    /// Runs once, before anything of the next page does. It goes with the next `scripts`.
    pub fn first(&self, js: &str) {
        let mtm = self.web.mtm();
        unsafe {
            let u = WKUserScript::initWithSource_injectionTime_forMainFrameOnly_inContentWorld(WKUserScript::alloc(mtm), &s(js), WKUserScriptInjectionTime::AtDocumentStart, true, &WKContentWorld::worldWithName(&s("aphelion"), mtm));
            self.control().addUserScript(&u);
            self.info.mine.borrow_mut().push(u);
        }
    }
    /// The page is the answer to a form you sent, and can't be had again without sending that again.
    pub fn sent(&self) -> bool { self.info.sent.get() }
    fn ask_again(&self, url: &str) {
        let Some((w, tab)) = app::windows().into_iter().find_map(|w| w.tab_of(self).map(|t| (w, t.id))) else { return };
        let (v, url) = (self.clone(), url.to_string());
        w.unask(|a| a.tab == Some(tab) && a.title == AGAIN);
        w.ask(crate::win::Ask { page: false, bar: None, title: AGAIN.into(), sub: "You could order something twice.".into(), tab: Some(tab), skip: None, acts: vec![
            ("Don’t send", Box::new(|_| ())),
            ("Send again", Box::new(move |_| unsafe {
                v.info.again.set(true);
                // You were on your way back to it, or it is the page you see.
                let l = v.web.backForwardList();
                let near = if v.url() == url { None } else { [l.backItem(), l.forwardItem()].into_iter().flatten().find(|i| i.URL().absoluteString().is_some_and(|u| u.to_string() == url)) };
                match near { Some(i) => { v.web.goToBackForwardListItem(&i); } None => v.reload() }
            })),
        ] });
    }
    pub fn rest(&self) -> Option<Saved> { unsafe { self.web.interactionState() }.map(|s| Saved(s, self.sent())) }
    /// The same, for a page that goes on until it is closed.
    pub fn keep(&self) -> Option<Saved> { self.rest() }
    pub fn reload(&self) { unsafe { self.web.reload() }; }
    /// All of the site comes from the site again. What was kept to load it faster goes, but not that you are signed in.
    pub fn start_over(&self, site: &str) {
        let (web, site) = (self.web.clone(), site.to_string());
        unsafe {
            let data = self.web.configuration().websiteDataStore();
            let kinds = NSSet::from_slice(&[WKWebsiteDataTypeDiskCache, WKWebsiteDataTypeMemoryCache, WKWebsiteDataTypeFetchCache, WKWebsiteDataTypeServiceWorkerRegistrations]);
            let (d, k) = (data.clone(), kinds.clone());
            let found = RcBlock::new(move |all: NonNull<NSArray<WKWebsiteDataRecord>>| {
                let its: Vec<_> = all.as_ref().iter().filter(|r| crate::net::site(&r.displayName().to_string()) == site).collect();
                #[cfg(feature = "drive")]
                println!("fresh {:?}", its.iter().map(|r| r.displayName().to_string()).collect::<Vec<_>>());
                let web = web.clone();
                d.removeDataOfTypes_forDataRecords_completionHandler(&k, &NSArray::from_retained_slice(&its), &RcBlock::new(move || { web.reloadFromOrigin(); }));
            });
            data.fetchDataRecordsOfTypes_completionHandler(&kinds, &found);
        }
    }
    pub fn stop(&self) { unsafe { self.web.stopLoading() } }
    pub fn back(&self) { unsafe { self.web.goBack() }; }
    pub fn forward(&self) { unsafe { self.web.goForward() }; }
    /// What the page looks like right now, for the moment it slides away.
    pub fn picture(&self, f: impl FnOnce(Option<Retained<NSImage>>) + 'static) {
        let f = Cell::new(Some(f));
        let done = RcBlock::new(move |i: *mut NSImage, _: *mut NSError| if let Some(f) = f.take() { f(unsafe { Retained::retain(i) }) });
        unsafe {
            let c = WKSnapshotConfiguration::new(self.web.mtm());
            // As it is. Waiting for the next picture of the page would take a moment that you'd feel.
            c.setAfterScreenUpdates(false);
            self.web.takeSnapshotWithConfiguration_completionHandler(Some(&c), &done);
        }
    }
    /// The same as a file, for you to look at and send.
    pub fn snap(&self, f: impl FnOnce(Option<Vec<u8>>) + 'static) {
        self.picture(move |i| f(i.and_then(|i| NSBitmapImageRep::imageRepWithData(&*i.TIFFRepresentation()?)).and_then(|r| unsafe { r.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new()) }).map(|d| d.to_vec())))
    }
    /// `f` runs when what the page is now has been drawn.
    pub fn drawn(&self, f: impl FnOnce() + 'static) {
        if !self.web.respondsToSelector(sel!(_doAfterNextPresentationUpdate:)) { return super::later(0.05, f) }
        let f = Cell::new(Some(f));
        let done = RcBlock::new(move || if let Some(f) = f.take() { f() });
        let _: () = unsafe { msg_send![&self.web, _doAfterNextPresentationUpdate: &*done] };
    }
    pub fn can_back(&self) -> bool { unsafe { self.web.canGoBack() } }
    pub fn can_forward(&self) -> bool { unsafe { self.web.canGoForward() } }
    pub fn url(&self) -> String { unsafe { self.web.URL() }.and_then(|u| u.absoluteString()).map(|u| u.to_string()).unwrap_or_default() }
    pub fn zoom(&self) -> f64 { unsafe { self.web.pageZoom() } }
    pub fn set_zoom(&self, z: f64) { unsafe { self.web.setPageZoom(z) } }
    pub fn focus(&self) { if let Some(w) = self.web.window() { w.makeFirstResponder(Some(&self.web)); } }
    /// The process that plays what is heard from here.
    pub fn sound_from(&self) -> i32 { if self.web.respondsToSelector(sel!(_gpuProcessIdentifier)) { unsafe { msg_send![&self.web, _gpuProcessIdentifier] } } else { 0 } }
    pub fn recording(&self) -> bool { unsafe { self.web.cameraCaptureState() != WKMediaCaptureState::None || self.web.microphoneCaptureState() != WKMediaCaptureState::None } }
    pub fn set_muted(&self, on: bool) {
        let on = on || crate::silent();
        if self.web.respondsToSelector(sel!(_setPageMuted:)) { let _: () = unsafe { msg_send![&self.web, _setPageMuted: on as usize] }; }
    }
    pub fn phone(&self, on: bool) {
        let ua = user_agent(on);
        if unsafe { self.web.customUserAgent() }.is_none_or(|u| u.to_string() != ua) {
            unsafe { self.web.setCustomUserAgent(Some(&s(&ua))) };
            self.reload();
        }
    }
    /// Safari's own inspector, for breakpoints and everything else Aphelion's tools don't do.
    pub fn engine_tools(&self) {
        if self.web.respondsToSelector(sel!(_inspector)) {
            let i: Option<Retained<AnyObject>> = unsafe { msg_send![&self.web, _inspector] };
            if let Some(i) = i { let _: () = unsafe { msg_send![&i, show] }; }
        }
    }

    /// Everything `site` and what belongs to it saved with this profile.
    pub fn forget_site(&self, site: &str, done: impl FnOnce() + 'static) {
        let (mtm, site, done) = (self.web.mtm(), site.to_string(), Cell::new(Some(done)));
        unsafe {
            let (data, kinds) = (self.web.configuration().websiteDataStore(), WKWebsiteDataStore::allWebsiteDataTypes(mtm));
            let (d, k) = (data.clone(), kinds.clone());
            let found = RcBlock::new(move |all: NonNull<NSArray<WKWebsiteDataRecord>>| {
                let its: Vec<_> = all.as_ref().iter().filter(|r| crate::net::site(&r.displayName().to_string()) == site).collect();
                #[cfg(feature = "drive")]
                println!("erased {:?} of {}", its.iter().map(|r| r.displayName().to_string()).collect::<Vec<_>>(), all.as_ref().count());
                let f = Cell::new(done.take());
                d.removeDataOfTypes_forDataRecords_completionHandler(&k, &NSArray::from_retained_slice(&its), &RcBlock::new(move || if let Some(f) = f.take() { f() }));
            });
            data.fetchDataRecordsOfTypes_completionHandler(&kinds, &found);
        }
    }
    /// A page, or a frame in it, asks what is left of ads there.
    fn hide(&self, f: &WKFrameInfo, what: &str, v: &str) {
        let host = crate::store::host_of(&self.url());
        if app::site_open(&host, self.info.private) || app::shows_ads(host.trim_start_matches("www."), self.info.private) { return }
        let Some((url, names)) = (if what == "look" { serde_json::from_str::<String>(v).ok().map(|u| (u, String::new())) } else { serde_json::from_str::<(String, Value)>(v).ok().map(|(u, n)| (u, n.to_string())) }) else { return };
        if what == "look" && unsafe { f.isMainFrame() } { self.info.spared.borrow_mut().clear() }
        let answer = super::engine(|e| {
            let mut spared = self.info.spared.borrow_mut();
            if names.is_empty() || !spared.contains_key(&url) {
                let (l, not) = block::look(e, &url, block::strict());
                if spared.len() > 200 { spared.clear() }
                spared.insert(url.clone(), not);
                if names.is_empty() { return Some(l) }
            }
            block::more(e, &names, &spared[&url])
        }).flatten();
        let Some(a) = answer else { return };
        quietly(&self.web, &format!("__aphelionlook({a})"), Some(f), None)
    }
    pub fn run(&self, js: &str, own: bool) { self.js(js, own, |_| {}) }
    /// A real key press in the page: one letter, a new line, or one step back.
    pub fn type_in(&self, c: &str) {
        // The letters of a keyboard, by the number of their key.
        const KEYS: &str = "asdfhgzxcv\0bqweryt123465=97-80]ou[ip\0lj'k;\\,/nm.\0 ";
        let one = c.encode_utf16().count() == 1;
        if !one { unsafe { let _: () = msg_send![&self.web, insertText: &*s(c), replacementRange: NSRange::new(NSNotFound as usize, 0)]; } return }
        let (code, text) = match c { "\n" | "\u{b}" => (36, "\r".to_string()), "\u{8}" => (51, "\u{7f}".into()), _ => (KEYS.chars().position(|k| k != '\0' && c.to_lowercase().starts_with(k)).unwrap_or(0) as u16, c.to_string()) };
        let flags = if c == "\u{b}" || c.chars().all(char::is_uppercase) { NSEventModifierFlags::Shift } else { NSEventModifierFlags::empty() };
        let (n, t) = (self.web.window().map_or(0, |w| w.windowNumber()), NSProcessInfo::processInfo().systemUptime());
        for kind in [NSEventType::KeyDown, NSEventType::KeyUp] {
            let e = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(kind, NSPoint::new(0.0, 0.0), flags, t, n, None, &s(&text), &s(&text.to_lowercase()), false, code);
            if let Some(e) = e { if kind == NSEventType::KeyDown { self.web.keyDown(&e) } else { self.web.keyUp(&e) } }
        }
    }
    /// As if you had clicked in the page, which sound and voices wait for.
    pub fn touch(&self, js: &str, done: impl FnOnce(Value) + 'static) { self.say(js, true, true, |r| done(r.unwrap_or(Value::Null))) }
    /// Runs a script and gives its value, or what went wrong. `own`: apart from the page's own scripts, and the page doesn't get a click from it.
    pub fn js(&self, js: &str, own: bool, done: impl FnOnce(Result<Value, String>) + 'static) { self.say(js, own, !own, done) }
    fn say(&self, js: &str, own: bool, click: bool, done: impl FnOnce(Result<Value, String>) + 'static) {
        let mtm = self.web.mtm();
        let done = Cell::new(Some(done));
        let b = RcBlock::new(move |r: *mut AnyObject, e: *mut NSError| if let Some(f) = done.take() {
            f(match unsafe { e.as_ref() } {
                // 5: ran fine, but the result is something like a function that can't be handed over.
                Some(e) if e.code() == 5 => Ok(Value::Null),
                Some(e) => Err(e.userInfo().objectForKey(ns_string!("WKJavaScriptExceptionMessage")).and_then(|m| m.downcast::<NSString>().ok()).unwrap_or_else(|| e.localizedDescription()).to_string()),
                None => Ok(value(unsafe { r.as_ref() })),
            })
        });
        if own && !click { return quietly(&self.web, js, None, Some(&b)) }
        unsafe {
            let world = if own { WKContentWorld::worldWithName(&s("aphelion"), mtm) } else { WKContentWorld::pageWorld(mtm) };
            self.web.evaluateJavaScript_inFrame_inContentWorld_completionHandler(&s(js), None, &world, Some(&b));
        }
    }

    /// WebKit counts matches only for its own apps, so that is asked for first. Without it finding still works.
    /// `new`: other words than before, which start at the top of the page.
    pub fn find(&self, text: &str, back: bool, new: bool) {
        if new { self.run("getSelection().removeAllRanges()", true) }
        if self.web.respondsToSelector(sel!(_findString:options:maxCount:)) {
            // Any case, around the end, with every match marked and the current one numbered.
            let how: usize = 1 | 1 << 4 | 1 << 6 | 1 << 7 | 1 << 8 | if back { 1 << 3 } else { 0 };
            return unsafe { msg_send![&self.web, _findString: &*s(text), options: how, maxCount: 1000usize] };
        }
        unsafe {
            let c = WKFindConfiguration::new(self.web.mtm());
            c.setBackwards(back);
            let done = RcBlock::new(|_: NonNull<WKFindResult>| {});
            self.web.findString_withConfiguration_completionHandler(&s(text), Some(&c), &done);
        }
    }
    pub fn end_find(&self) { self.run(&pages::now_js(false), true); if self.web.respondsToSelector(sel!(_hideFindUI)) { let _: () = unsafe { msg_send![&self.web, _hideFindUI] }; } }
    /// The page's own video, in the system's small window.
    pub fn pop_out(&self, want: Option<bool>) { self.run(&pages::pop_js(want), false) }
    pub fn print(&self, shell: &Shell) {
        unsafe {
            let op = self.web.printOperationWithPrintInfo(&NSPrintInfo::sharedPrintInfo());
            self.print_as(shell, &op);
        }
    }
    fn print_as(&self, shell: &Shell, op: &NSPrintOperation) {
        #[cfg(feature = "drive")]
        return println!("prints {:?}", (op.view().is_some(), shell.window.isVisible()));
        #[cfg(not(feature = "drive"))]
        unsafe {
            if let Some(p) = op.view() { p.setFrame(self.web.bounds()) }
            op.runOperationModalForWindow_delegate_didRunSelector_contextInfo(&shell.window, None, None, std::ptr::null_mut());
        }
    }

    /// Where the page goes under the bar, and how round its corners are.
    pub fn place(&self, shell: &Shell, at: Option<(R, f64)>) {
        let v = &self.web;
        self.info.spot.set(at);
        let Some((at, round)) = at else { if !self.info.under.get() { v.removeFromSuperview() } return };
        // In full screen WebKit has it in a window of its own, as large as the screen. Given its size in this one, a film was small and too
        // low there, or gone altogether. It gets its place when it comes back.
        if self.whole() { return }
        let under = self.info.under.replace(false);
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        v.setFrame(ns(at));
        v.setWantsLayer(true);
        if let Some(l) = v.layer() {
            l.setCornerRadius(round);
            l.setMasksToBounds(round > 0.0);
        }
        if unsafe { v.superview() }.is_none() {
            // In a small window it grew along with that one.
            v.setAutoresizingMask(NSAutoresizingMaskOptions::empty());
            shell.stage.addSubview(v)
        } else if under {
            // You came back before it had left: in front again.
            shell.stage.addSubview(v)
        }
        CATransaction::commit();
    }
    /// It fills the screen, or is on its way there or back.
    fn whole(&self) -> bool { unsafe { self.web.superview().is_some() && self.web.fullscreenState() != WKFullscreenState::NotInFullscreen } }
    /// It went to full screen, where nothing is round, or came back from there.
    fn turned(&self, shell: &Shell) {
        if self.whole() { if let Some(l) = self.web.layer() { l.setCornerRadius(0.0); l.setMasksToBounds(false) } }
        else if unsafe { self.web.superview() }.is_some() && let Some(at) = self.info.spot.get() { self.place(shell, Some(at)) }
    }
    /// Where it is, unless it is on its way out.
    pub fn spot(&self) -> Option<R> { (unsafe { self.web.superview() }.is_some() && !self.info.under.get()).then(|| { let f = self.web.frame(); R { x: f.origin.x, y: f.origin.y, w: f.size.width, h: f.size.height } }) }
    /// Another page is on top of all of it now. It stays until that one has arrived.
    pub fn covered(&self) {
        self.info.under.set(true);
        let me = self.clone();
        super::later(0.3, move || if me.info.under.replace(false) { me.web.removeFromSuperview() });
    }
    /// Comes in from the left, -1, or the right, 1, over the page you leave.
    pub fn aside(&self, side: f64) {
        self.web.setWantsLayer(true);
        let Some(l) = self.web.layer() else { return };
        let number = |n: f64| NSNumber::new_f64(n);
        let a = CASpringAnimation::animationWithKeyPath(Some(&s("transform.translation.x")));
        let (pull, held) = ui::GLIDE;
        a.setStiffness(pull);
        a.setDamping(2.0 * held * pull.sqrt());
        a.setDuration(a.settlingDuration());
        unsafe { a.setFromValue(Some(&number(side * ui::ASIDE))); a.setToValue(Some(&number(0.0))) };
        l.addAnimation_forKey(&a, Some(&s("aside")));
        let a = CABasicAnimation::animationWithKeyPath(Some(&s("opacity")));
        unsafe { a.setFromValue(Some(&number(0.0))); a.setToValue(Some(&number(1.0))) };
        a.setDuration(0.12);
        l.addAnimation_forKey(&a, Some(&s("comes")));
    }
    /// From one window to another, while it goes on with whatever it does.
    pub fn adopt(&self, from: &Shell, to: &Shell) {
        unsafe {
            untie(&self.web, &from.delegate);
            self.web.removeFromSuperview();
            if !self.info.ext { let c = self.control(); c.removeAllScriptMessageHandlers(); hear(&c, &to.delegate); }
            tie(&self.web, &to.delegate);
        }
    }
    pub fn close(&self, shell: &Shell) {
        let v = &self.web;
        unsafe {
            untie(v, &shell.delegate);
            v.stopLoading();
            v.pauseAllMediaPlaybackWithCompletionHandler(None);
            self.control().removeAllScriptMessageHandlers();
        }
        part(self.clone(), false);
    }

    fn cookie_store(&self) -> Retained<WKHTTPCookieStore> { unsafe { self.web.configuration().websiteDataStore().httpCookieStore() } }
    /// Cookies this page would send, including ones its scripts can't see.
    pub fn cookies(&self, done: impl FnOnce(Value) + 'static) {
        let host = url::Url::parse(&self.url()).ok().and_then(|u| u.host_str().map(String::from)).unwrap_or_default();
        let done = Cell::new(Some(done));
        let b = RcBlock::new(move |all: NonNull<NSArray<NSHTTPCookie>>| {
            let list = unsafe { all.as_ref() }.iter().filter(|c| belongs(&host, &c.domain().to_string()))
                .map(|c| json!({"n": c.name().to_string(), "v": c.value().to_string(), "d": c.domain().to_string(), "p": c.path().to_string(), "s": c.isSecure(), "h": c.isHTTPOnly(), "e": c.expiresDate().map(|d| d.timeIntervalSince1970())})).collect();
            if let Some(f) = done.take() { f(list) }
        });
        unsafe { self.cookie_store().getAllCookies(&b) };
    }
    pub fn drop_cookie(&self, name: &str, domain: &str, path: &str) {
        let (jar, me) = (self.cookie_store(), (name.to_string(), domain.to_string(), path.to_string()));
        let store = jar.clone();
        let b = RcBlock::new(move |all: NonNull<NSArray<NSHTTPCookie>>| for c in unsafe { all.as_ref() }.iter() {
            if (c.name().to_string(), c.domain().to_string(), c.path().to_string()) == me { unsafe { store.deleteCookie_completionHandler(&c, Some(&nothing())) } }
        });
        unsafe { jar.getAllCookies(&b) };
    }
}
pub fn belongs(host: &str, domain: &str) -> bool {
    let d = domain.trim_start_matches('.');
    host == d || (domain.starts_with('.') && host.strip_suffix(d).is_some_and(|h| h.ends_with('.')))
}

pub(super) fn value(o: Option<&AnyObject>) -> Value {
    let Some(o) = o else { return Value::Null };
    if let Some(s) = o.downcast_ref::<NSString>() { return s.to_string().into() }
    if let Some(n) = o.downcast_ref::<NSNumber>() {
        // Booleans arrive as a special kind of number.
        let yes: bool = unsafe { msg_send![n, isKindOfClass: NSNumber::new_bool(true).class()] };
        return if yes { n.boolValue().into() } else { json!(n.doubleValue()) };
    }
    if unsafe { NSJSONSerialization::isValidJSONObject(o) } {
        return unsafe { NSJSONSerialization::dataWithJSONObject_options_error(o, NSJSONWritingOptions::empty()) }.ok().and_then(|d| serde_json::from_slice(&d.to_vec()).ok()).unwrap_or(Value::Null);
    }
    Value::Null
}

// Two fingers have hold of a page, on their way back or forward.
thread_local!(static SWIPED: Cell<bool> = const { Cell::new(false) });
/// So far a page has to be pulled to go when you let go of it: a quarter of its width. The Mac decides that, for every app.
const GOES: f64 = 0.25;
/// Where that is you feel in the trackpad. `far`: it was past it the last time.
fn swipe(v: Retained<WKWebView>, far: bool) {
    if !SWIPED.get() { return }
    // The page itself slides away, or a picture of the next one slides in over it, and then has that much less to go.
    fn pulled(l: &objc2_quartz_core::CALayer, wide: f64, deep: u32) -> f64 {
        let x = l.transform().m41.abs() / wide;
        let name = l.name().map(|n| n.to_string()).unwrap_or_default();
        if x > 0.0 && x <= 1.0 { if name == "Gesture Swipe Root Layer" { return 1.0 - x } else if !name.starts_with("Gesture") { return x } }
        unsafe { l.sublayers() }.filter(|_| deep < 3).map_or(0.0, |s| s.iter().map(|q| pulled(&q, wide, deep + 1)).fold(0.0, f64::max))
    }
    let part = v.layer().map_or(0.0, |l| pulled(&l, v.bounds().size.width.max(1.0), 0));

    let now = part >= if far { GOES - 0.03 } else { GOES };
    if now && !far { super::tap() }
    super::frame(1.0 / 60.0, move || swipe(v, now));
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "AphelionDelegate"]
    #[ivars = OnceCell<Weak<Win>>]
    pub struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    impl Delegate {
        #[unsafe(method(observeValueForKeyPath:ofObject:change:context:))]
        fn observe(&self, key: Option<&NSString>, obj: Option<&AnyObject>, _c: Option<&NSDictionary>, _x: *mut c_void) {
            if let (Some(k), Some(v)) = (key, obj.and_then(|o| o.downcast_ref::<WKWebView>())) { self.changed(&k.to_string(), v); }
        }
        #[unsafe(method(_webView:didFindMatches:forString:withMatchIndex:))]
        fn found(&self, v: &WKWebView, n: usize, _t: &NSString, _i: isize) { self.view(v).run(&pages::now_js(true), true); if let Some(w) = self.win() { w.on_found(&self.view(v), None, n) } }
        #[unsafe(method(_webView:didFailToFindString:))]
        fn found_none(&self, v: &WKWebView, _t: &NSString) { self.view(v).run(&pages::now_js(false), true); if let Some(w) = self.win() { w.on_found(&self.view(v), Some(0), 0) } }
        #[unsafe(method(_webView:contentRuleListWithIdentifier:performedAction:forURL:))]
        fn acted_(&self, v: &WKWebView, list: &NSString, a: &AnyObject, url: &NSURL) { self.acted(v, &list.to_string(), a, url) }
        /// The page has been busy with itself for so long that it doesn't hear the mouse any more.
        #[unsafe(method(_webViewWebProcessDidBecomeUnresponsive:))]
        unsafe fn stuck(&self, v: &WKWebView) { let (v, w) = (self.view(v), self.win()); super::later(0.0, move || if let Some(w) = w { w.on_stuck(&v) }) }
        #[unsafe(method(_webViewDidBeginNavigationGesture:))]
        fn swipes(&self, v: &WKWebView) { SWIPED.set(true); swipe(v.retain(), false) }
        #[unsafe(method(_webViewWillEndNavigationGesture:withNavigationToBackForwardListItem:))]
        fn swiped(&self, _v: &WKWebView, _to: *mut AnyObject) { SWIPED.set(false) }
        /// The same for where you are. A private window doesn't give that away, and doesn't bother you with it.
        #[unsafe(method(_webView:requestGeolocationPermissionForOrigin:initiatedByFrame:decisionHandler:))]
        unsafe fn place_(&self, v: &WKWebView, o: &WKSecurityOrigin, _f: &WKFrameInfo, done: &DynBlock<dyn Fn(WKPermissionDecision)>) {
            let done = done.copy();
            let Some(w) = self.win().filter(|w| !w.private && !self.view(v).tor()) else { return done.call((WKPermissionDecision::Deny,)) };
            let tab = w.tab_of(&self.view(v)).map(|t| t.id);
            w.permission(tab, unsafe { o.host() }.to_string().trim_start_matches("www."), "location", Box::new(move |yes| done.call((if yes { WKPermissionDecision::Grant } else { WKPermissionDecision::Deny },))));
        }
        /// The menu of a page. WebKit's own search would open in the default browser, also from a private window.
        #[unsafe(method(_webView:getContextMenuFromProposedMenu:forElement:userInfo:completionHandler:))]
        unsafe fn menu_(&self, v: &WKWebView, menu: &NSMenu, at: &AnyObject, _i: Option<&AnyObject>, done: &DynBlock<dyn Fn(*mut NSMenu)>) {
            let (me, menu, done) = (self.view(v), menu.retain(), done.copy());
            let Some(w) = self.win() else { return done.call((std::ptr::null_mut(),)) };
            let hit: Option<Retained<AnyObject>> = unsafe { msg_send![at, hitTestResult] };
            let link: Option<Retained<NSURL>> = hit.and_then(|h| unsafe { msg_send![&h, absoluteLinkURL] });
            let link = link.and_then(|u| u.absoluteString()).map(|u| u.to_string()).unwrap_or_default();
            // What is typed into a password field stays out of it.
            let js = "(()=>{const a=document.activeElement;let s=String(getSelection());if(!s&&a&&a.type!=='password'&&a.selectionStart!=null)s=a.value.slice(a.selectionStart,a.selectionEnd);return s.slice(0,400)})()";
            me.js(js, true, move |r| {
                let text = r.ok().and_then(|r| r.as_str().map(String::from)).unwrap_or_default();
                let own = w.web().is_some_and(|v| v.url().starts_with("aphelion:"));
                for i in menu.itemArray().iter() {
                    let id = i.identifier().map(|i| i.to_string()).unwrap_or_default();
                    match id.strip_prefix("WKMenuItemIdentifier").unwrap_or(&id) {
                        "SearchWeb" | "OpenLinkInNewWindow" | "OpenFrameInNewWindow" => menu.removeItem(&i),
                        "OpenImageInNewWindow" => i.setTitle(ns_string!("Open Image in New Tab")),
                        "OpenMediaInNewWindow" => i.setTitle(ns_string!("Open Video in New Tab")),
                        "DownloadImage" => i.setTitle(ns_string!("Save Image to Downloads")),
                        "Reload" if own => menu.removeItem(&i),
                        _ => {}
                    }
                }
                let ours = super::shell::build(&w.page_menu(&link, &text), &w.shell.bar);
                let all = ours.itemArray();
                if all.count() > 0 && menu.numberOfItems() > 0 { menu.insertItem_atIndex(&NSMenuItem::separatorItem(menu.mtm()), 0) }
                for i in all.to_vec().into_iter().rev() { ours.removeItem(&i); menu.insertItem_atIndex(&i, 0) }
                // No two lines in a row where something was taken out, and none at the ends.
                let mut line = true;
                for i in menu.itemArray().iter() { if i.isSeparatorItem() && line { menu.removeItem(&i) } else { line = i.isSeparatorItem() } }
                if let Some(i) = menu.itemArray().iter().last().filter(|i| i.isSeparatorItem()) { menu.removeItem(&i) }
                #[cfg(feature = "drive")]
                {
                    println!("menu {:?}", menu.itemArray().iter().map(|i| if i.isSeparatorItem() { "-".into() } else { i.title().to_string() }).collect::<Vec<_>>());
                    return done.call((std::ptr::null_mut(),));
                }
                #[cfg(not(feature = "drive"))]
                done.call((Retained::as_ptr(&menu).cast_mut(),));
            });
        }
        /// Leaving a page where you typed something.
        #[unsafe(method(_webView:runBeforeUnloadConfirmPanelWithMessage:initiatedByFrame:completionHandler:))]
        unsafe fn leaving(&self, v: &WKWebView, _m: &NSString, _f: &WKFrameInfo, done: &DynBlock<dyn Fn(Bool)>) {
            if self.view(v).info.says.get().1 { return done.call((Bool::YES,)) }
            let p = alert(self.mtm(), "Leave this page?", "What you typed here may not be saved.");
            p.addButtonWithTitle(ns_string!("Leave"));
            p.addButtonWithTitle(ns_string!("Stay"));
            let leave = p.runModal() == NSAlertFirstButtonReturn;
            done.call((Bool::new(leave),));
            if leave { return }
            // You stay, so the address field shows where you are, not where you were going.
            let (me, w) = (self.view(v), self.win());
            super::later(0.1, move || if let Some(w) = w {
                me.stop();
                w.on_loading(&me, false, 1.0);
                let at: Option<Retained<NSURL>> = if me.web.respondsToSelector(sel!(_committedURL)) { unsafe { msg_send![&me.web, _committedURL] } } else { unsafe { me.web.URL() } };
                if let Some(u) = at.and_then(|u| u.absoluteString()) { w.on_url(&me, u.to_string()) }
            });
        }
        /// The page has a button of its own for printing.
        #[unsafe(method(_webView:printFrame:pdfFirstPageSize:completionHandler:))]
        unsafe fn prints(&self, v: &WKWebView, frame: &AnyObject, _size: NSSize, done: &DynBlock<dyn Fn()>) {
            let me = self.view(v);
            if let Some(w) = self.win().filter(|w| w.web().is_some_and(|x| x.same(&me)) && w.shell.window.attachedSheet().is_none() && !w.locked.get()) {
                let info = NSPrintInfo::sharedPrintInfo();
                // SAFETY: a private WebKit call, checked first. Without it the whole page is printed.
                let op: Option<Retained<NSPrintOperation>> = if v.respondsToSelector(sel!(_printOperationWithPrintInfo:forFrame:)) { unsafe { msg_send![v, _printOperationWithPrintInfo: &*info, forFrame: frame] } } else { None };
                match op { Some(op) => me.print_as(&w.shell, &op), None => me.print(&w.shell) }
            }
            done.call(());
        }
        /// Camera and microphone: Aphelion asks once per site and remembers.
        #[unsafe(method(webView:requestMediaCapturePermissionForOrigin:initiatedByFrame:type:decisionHandler:))]
        unsafe fn capture(&self, v: &WKWebView, o: &WKSecurityOrigin, _f: &WKFrameInfo, kind: WKMediaCaptureType, done: &DynBlock<dyn Fn(WKPermissionDecision)>) {
            let done = done.copy();
            let Some(w) = self.win() else { return done.call((WKPermissionDecision::Deny,)) };
            let host = unsafe { o.host() }.to_string();
            let kind = match kind { WKMediaCaptureType::Camera => "camera", WKMediaCaptureType::Microphone => "microphone", _ => "camera and microphone" };
            let tab = w.tab_of(&self.view(v)).map(|t| t.id);
            w.permission(tab, host.trim_start_matches("www."), kind, Box::new(move |yes| done.call((if yes { WKPermissionDecision::Grant } else { WKPermissionDecision::Deny },))));
        }
    }

    unsafe impl WKNavigationDelegate for Delegate {
        #[unsafe(method(webView:decidePolicyForNavigationAction:preferences:decisionHandler:))]
        unsafe fn action(&self, v: &WKWebView, a: &WKNavigationAction, p: &WKWebpagePreferences, done: &DynBlock<dyn Fn(WKNavigationActionPolicy, NonNull<WKWebpagePreferences>)>) {
            self.pick_rules(v, a, p);
            done.call((self.policy(v, a), NonNull::from(p)));
        }
        #[unsafe(method(webView:decidePolicyForNavigationResponse:decisionHandler:))]
        unsafe fn response(&self, _v: &WKWebView, r: &WKNavigationResponse, done: &DynBlock<dyn Fn(WKNavigationResponsePolicy)>) {
            let attached = unsafe { r.response() }.downcast_ref::<NSHTTPURLResponse>().and_then(|h| h.valueForHTTPHeaderField(ns_string!("Content-Disposition"))).is_some_and(|d| d.to_string().trim_start().to_lowercase().starts_with("attachment"));
            done.call((if unsafe { r.canShowMIMEType() } && !attached { WKNavigationResponsePolicy::Allow } else { WKNavigationResponsePolicy::Download },));
        }
        #[unsafe(method(webView:navigationAction:didBecomeDownload:))]
        unsafe fn action_download(&self, v: &WKWebView, _a: &WKNavigationAction, d: &WKDownload) { self.keep(d); self.only_download(v) }
        #[unsafe(method(webView:navigationResponse:didBecomeDownload:))]
        unsafe fn response_download(&self, v: &WKWebView, _r: &WKNavigationResponse, d: &WKDownload) { self.keep(d); self.only_download(v) }
        #[unsafe(method(webView:didCommitNavigation:))]
        unsafe fn commit(&self, v: &WKWebView, _n: Option<&WKNavigation>) {
            let me = self.view(v);
            super::passkeys::at(&me.url());
            me.info.asked.set(false);
            me.info.shut.set(false);
            me.info.sent.set(me.info.sending.get());
            me.info.there.set(true);
            me.info.says.set((0, false));
            me.info.plain.take();
            // What the page before asked for doesn't belong to this one.
            super::forget_seen(v);
            me.behind(&me.url());
            if let Some(w) = self.win() { w.on_commit(&me) }
        }
        #[unsafe(method(webView:didFinishNavigation:))]
        unsafe fn finish(&self, v: &WKWebView, _n: Option<&WKNavigation>) { if let Some(w) = self.win() { w.on_finish(&self.view(v)) } }
        #[unsafe(method(webView:didFailProvisionalNavigation:withError:))]
        unsafe fn failed(&self, v: &WKWebView, _n: Option<&WKNavigation>, e: &NSError) {
            // -999: cancelled. 102 and 204: became a download or a media plug-in took over.
            if matches!(e.code(), -999 | 102 | 204) { return; }
            #[cfg(feature = "drive")]
            println!("failed {} {}", e.code(), e.domain());
            let bad = e.userInfo().objectForKey(ns_string!("NSErrorFailingURLKey")).and_then(|o| o.downcast::<NSURL>().ok()).and_then(|u| u.absoluteString()).map(|s| s.to_string());
            let Some(url) = bad.or_else(|| self.win().and_then(|w| w.tab_of(&self.view(v))).map(|t| t.url.borrow().clone())) else { return };
            let why = match e.code() {
                -1009 => "You are offline.",
                -1003 | -1006 => "There is no site at this address.",
                -1001 => "The site took too long to answer.",
                -1004 => "The site isn’t answering.",
                -1005 => "The connection was cut.",
                -1206..=-1200 | -1022 => "The connection to this site isn’t secure, so Aphelion didn’t open it.",
                _ => "The page couldn’t be loaded.",
            };
            let me = self.view(v);
            let host = crate::store::host_of(&url);
            let ends = matches!(e.code(), -1009 | -1003 | -1006 | 104);
            // Through Tor the last computer on the way could make the secure address fail just for this, so there you decide.
            if !ends && !me.info.private && !me.tor() && me.info.plain.borrow().is_some() { return me.go_plain() }
            if let Some(url) = me.info.plain.take().filter(|_| !ends) {
                if let Some(t) = self.win().and_then(|w| w.tab_of(&me)) { t.failed.set(true); *t.plain.borrow_mut() = host }
                unsafe { v.loadHTMLString_baseURL(&s(&pages::plain(&url)), NSURL::URLWithString(&s(&url)).as_deref()); }
                return;
            }
            if matches!(e.code(), -1204..=-1201) && app::own_device(&url) && !me.tor() {
                if let Some(t) = self.win().and_then(|w| w.tab_of(&me)) { t.failed.set(true) }
                *me.info.own.borrow_mut() = Some(url.clone());
                unsafe { v.loadHTMLString_baseURL(&s(&pages::own_device(&url)), NSURL::URLWithString(&s(&url)).as_deref()); }
                return;
            }
            let real = url::Url::parse(&url).ok().and_then(|u| u.host_str().map(String::from)).unwrap_or_default();
            let known = match me.info.route { Route::Lookups => lookup::why(&real), _ => None };
            if known == Some(lookup::Why::Local) { self.ask_local(v, &host) }
            let why = match me.info.route { Route::Normal => None, Route::Lookups => known.map(|k| k.text()), Route::Tor if crate::net::is_local(&real) => Some("Tor doesn’t reach your own network. Open it in a normal window instead.".into()), Route::Tor => crate::tor::why().or_else(|| net::is_onion(&real).then_some(crate::tor::NO_ONION)).map(String::from) }.unwrap_or_else(|| why.into());
            if let Some(t) = self.win().and_then(|w| w.tab_of(&me)) { t.failed.set(true) }
            if crate::meter::cut_off(&me, &url, me.info.private, me.info.route == Route::Normal) { return }
            let look = me.info.route == Route::Normal && matches!(e.code(), -1009 | -1006..=-1003 | -1001 | -1200) && crate::meter::helps(&url);
            let html = pages::error(&url, &why, look);
            unsafe { v.loadHTMLString_baseURL(&s(&html), NSURL::URLWithString(&s(&url)).as_deref()); }
            if look { crate::meter::explain(&me, &url, matches!(e.code(), -1003 | -1006), me.info.private) }
        }
        /// A site wants a name and a password before it shows anything, as routers and company pages do. Or its certificate is looked at.
        #[unsafe(method(webView:didReceiveAuthenticationChallenge:completionHandler:))]
        unsafe fn challenge(&self, v: &WKWebView, c: &NSURLAuthenticationChallenge, done: &DynBlock<dyn Fn(NSURLSessionAuthChallengeDisposition, *mut NSURLCredential)>) {
            use NSURLSessionAuthChallengeDisposition as D;
            let (Some((at, failures)), me) = (asked(c), self.view(v)) else { return done.call((D::PerformDefaultHandling, std::ptr::null_mut())) };
            let how = at.authenticationMethod().to_string();
            let usual = || done.call((D::PerformDefaultHandling, std::ptr::null_mut()));
            let secure = at.receivesCredentialSecurely();
            let url = format!("https://{}:{}/", if at.host().to_string().contains(':') { format!("[{}]", at.host()) } else { at.host().to_string() }, at.port());
            if how == "NSURLAuthenticationMethodServerTrust" {
                if !app::trusted(&url, me.info.private) { return usual() }
                // SAFETY: both are plain Foundation calls. The trust is the one this very challenge brought along.
                let own: Option<Retained<NSURLCredential>> = unsafe { let t: *const Trust = msg_send![&at, serverTrust]; if t.is_null() { None } else { msg_send![class!(NSURLCredential), credentialForTrust: t] } };
                return match own { Some(o) => done.call((D::UseCredential, Retained::as_ptr(&o).cast_mut())), None => usual() };
            }
            let asks = ["HTTPBasic", "HTTPDigest", "NTLM"].iter().any(|m| how == format!("NSURLAuthenticationMethod{m}"));
            if !asks || at.isProxy() { return usual() }
            // Only the site you are on may ask. A picture from somewhere else could pretend to be it.
            let host = at.host().to_string();
            let here = unsafe { v.URL() }.and_then(|u| u.host()).map(|h| h.to_string()).unwrap_or_default();
            if !host.eq_ignore_ascii_case(&here) || failures > 4 { return done.call((D::RejectProtectionSpace, std::ptr::null_mut())) }
            let (done, again, port) = (done.copy(), failures > 0, at.port());
            let name = if matches!(port, 80 | 443) { host } else { format!("{host}:{port}") };
            sign_in(self.win().map(|w| Rc::downgrade(&w)), me, name, secure, again, Box::new(move |who| match who {
                Some(who) => done.call((D::UseCredential, Retained::as_ptr(&who).cast_mut())),
                None => done.call((D::CancelAuthenticationChallenge, std::ptr::null_mut())),
            }));
        }
        #[unsafe(method(webViewWebContentProcessDidTerminate:))]
        unsafe fn died(&self, v: &WKWebView) {
            let (v, w) = (self.view(v), self.win());
            v.info.there.set(false);
            v.info.woken.set(v.sent());
            // Not from inside this call: the page may go away with it.
            super::later(0.0, move || if let Some(w) = w { w.on_died(&v) });
        }
    }

    unsafe impl WKUIDelegate for Delegate {
        #[unsafe(method_id(webView:createWebViewWithConfiguration:forNavigationAction:windowFeatures:))]
        unsafe fn create(&self, v: &WKWebView, c: &WKWebViewConfiguration, a: &WKNavigationAction, f: &WKWindowFeatures) -> Option<Retained<WKWebView>> { self.opened(v, c, a, f) }
        #[unsafe(method(webViewDidClose:))]
        unsafe fn closed(&self, v: &WKWebView) {
            if let Some(w) = self.win() { if let Some(t) = w.tab_of(&self.view(v)) { w.closes_itself(t.id); } }
        }
        #[unsafe(method(webView:runJavaScriptAlertPanelWithMessage:initiatedByFrame:completionHandler:))]
        unsafe fn alert(&self, v: &WKWebView, m: &NSString, f: &WKFrameInfo, done: &DynBlock<dyn Fn()>) {
            if let Some(p) = self.panel(v, f, m, false) { self.put(v, &p); }
            done.call(());
        }
        #[unsafe(method(webView:runJavaScriptConfirmPanelWithMessage:initiatedByFrame:completionHandler:))]
        unsafe fn confirm(&self, v: &WKWebView, m: &NSString, f: &WKFrameInfo, done: &DynBlock<dyn Fn(Bool)>) {
            done.call((Bool::new(self.panel(v, f, m, true).is_some_and(|p| self.put(v, &p))),));
        }
        #[unsafe(method(webView:runJavaScriptTextInputPanelWithPrompt:defaultText:initiatedByFrame:completionHandler:))]
        unsafe fn prompt(&self, v: &WKWebView, m: &NSString, d: Option<&NSString>, f: &WKFrameInfo, done: &DynBlock<dyn Fn(*mut NSString)>) {
            let Some(p) = self.panel(v, f, m, true) else { return done.call((std::ptr::null_mut(),)) };
            let t = NSTextField::new(self.mtm());
            t.setFrame(super::draw::rect(0.0, 0.0, 260.0, 24.0));
            t.setStringValue(d.unwrap_or(ns_string!("")));
            p.setAccessoryView(Some(&t));
            p.window().setInitialFirstResponder(Some(&t));
            if self.put(v, &p) {
                let v = t.stringValue();
                done.call((Retained::as_ptr(&v).cast_mut(),));
            } else {
                done.call((std::ptr::null_mut(),));
            }
        }
        #[unsafe(method(webView:runOpenPanelWithParameters:initiatedByFrame:completionHandler:))]
        unsafe fn choose(&self, _v: &WKWebView, o: &WKOpenPanelParameters, _f: &WKFrameInfo, done: &DynBlock<dyn Fn(*mut NSArray<NSURL>)>) {
            // A test has chosen already. It takes a while over it, as anyone does.
            #[cfg(feature = "drive")]
            if let Some(f) = crate::drive::CHOSEN.take() {
                std::thread::sleep(std::time::Duration::from_secs(3));
                let u = NSArray::from_retained_slice(&[NSURL::fileURLWithPath(&NSString::from_str(&f))]);
                return done.call((Retained::as_ptr(&u).cast_mut(),));
            }
            let p = NSOpenPanel::openPanel(self.mtm());
            p.setAllowsMultipleSelection(unsafe { o.allowsMultipleSelection() });
            p.setCanChooseDirectories(unsafe { o.allowsDirectories() });
            if p.runModal() == NSModalResponseOK {
                let u = p.URLs();
                done.call((Retained::as_ptr(&u).cast_mut(),));
            } else {
                done.call((std::ptr::null_mut(),));
            }
        }
    }

    unsafe impl WKScriptMessageHandler for Delegate {
        #[unsafe(method(userContentController:didReceiveScriptMessage:))]
        unsafe fn message(&self, _c: &WKUserContentController, m: &WKScriptMessage) { self.received(m); }
    }

    unsafe impl WKURLSchemeHandler for Delegate {
        #[unsafe(method(webView:startURLSchemeTask:))]
        unsafe fn start(&self, v: &WKWebView, t: &ProtocolObject<dyn WKURLSchemeTask>) { self.serve(v, t); }
        #[unsafe(method(webView:stopURLSchemeTask:))]
        unsafe fn stop(&self, _v: &WKWebView, _t: &ProtocolObject<dyn WKURLSchemeTask>) {}
    }

    unsafe impl WKDownloadDelegate for Delegate {
        #[unsafe(method(download:decideDestinationUsingResponse:suggestedFilename:completionHandler:))]
        unsafe fn place(&self, d: &WKDownload, _r: &NSURLResponse, name: &NSString, done: &DynBlock<dyn Fn(*mut NSURL)>) {
            // One that goes on where it stopped already has its place.
            if let Some(p) = super::resumed(d) { let u = NSURL::fileURLWithPath(&s(&p)); return done.call((Retained::as_ptr(&u).cast_mut(),)) }
            let mut path = app::download_path(&name.to_string());
            if app::pref_on("ask_save") {
                let p = NSSavePanel::savePanel(self.mtm());
                p.setNameFieldStringValue(name);
                if p.runModal() != NSModalResponseOK { return done.call((std::ptr::null_mut(),)) }
                if let Some(u) = p.URL().and_then(|u| u.path()) {
                    path = u.to_string();
                    // The panel already asked about replacing; WebKit refuses to write over a file.
                    NSFileManager::defaultManager().trashItemAtURL_resultingItemURL_error(&NSURL::fileURLWithPath(&u), None).ok();
                }
            }
            let url = unsafe { d.originalRequest() }.and_then(|r| r.URL()).and_then(|u| u.absoluteString()).map(|u| u.to_string()).unwrap_or_default();
            let private = self.win().is_none_or(|w| w.private);
            let id = app::download_started(private, &path, &url);
            // A page that is only a file has no view any more, so the data store says which profile it was.
            let way = unsafe { d.webView() }.map_or((0, true), |v| { let v = self.view(&v); (v.info.profile, v.tor()) });
            super::came_by(id, &path, &url, private, way);
            super::watch_download(id, d);
            let u = NSURL::fileURLWithPath(&s(&path));
            done.call((Retained::as_ptr(&u).cast_mut(),));
        }
        #[unsafe(method(downloadDidFinish:))]
        unsafe fn finished_download(&self, d: &WKDownload) {
            if let Some(id) = super::forget_download(d) { app::download_ended(self.win(), id, End::Done) }
        }
        #[unsafe(method(download:didFailWithError:resumeData:))]
        unsafe fn failed_download(&self, d: &WKDownload, e: &NSError, r: Option<&NSData>) {
            let Some(id) = super::forget_download(d).filter(|i| *i > 0) else { return };
            if let Some(r) = r { super::can_resume(id, r) }
            app::download_ended(self.win(), id, if e.code() == -999 { End::Stopped } else { End::Failed(e.localizedDescription().to_string().trim_end_matches('.').into()) })
        }
    }

    unsafe impl NSWindowDelegate for Delegate {
        #[unsafe(method(windowDidResize:))]
        fn resized(&self, n: &NSNotification) { if let Some(w) = self.win().filter(|w| self.is(n, &w.shell.window)) { w.shell.layout(); w.place(); } }
        /// As large as it gets, a page you only look at is a tab.
        #[unsafe(method(windowShouldZoom:toFrame:))]
        fn grows(&self, n: &NSWindow, _to: NSRect) -> bool {
            let look = self.win().filter(|w| w.small.borrow().iter().any(|s| s.tab.peek.get() && s.frame.as_ref().is_some_and(|f| std::ptr::eq(f.window(), n))));
            let more = look.is_none();
            if let Some(w) = look { super::later(0.0, move || w.keep_peek()) }
            more
        }
        /// A small one goes the same way with its button as with a key.
        #[unsafe(method(windowShouldClose:))]
        fn may_close(&self, n: &NSWindow) -> bool {
            let small = self.win().and_then(|w| { let id = w.small.borrow().iter().find(|s| s.frame.as_ref().is_some_and(|f| std::ptr::eq(f.window(), n))).map(|s| s.tab.id); id.map(|i| (w, i)) });
            let whole = small.is_none();
            if let Some((w, id)) = small { super::later(0.0, move || w.shut_small(id)) }
            whole
        }
        #[unsafe(method(windowDidExitFullScreen:))]
        fn small(&self, _n: &NSNotification) { if let Some(w) = self.win() { w.shell.layout(); } }
        #[unsafe(method(windowDidBecomeKey:))]
        fn came(&self, _n: &NSNotification) { if let Some(w) = self.win() { app::came(&w); } }
        #[unsafe(method(windowDidResignKey:))]
        fn away(&self, _n: &NSNotification) { if let Some(w) = self.win() { app::left(&w); w.end_picks(); w.close_panels(None); } }
        #[unsafe(method(windowWillClose:))]
        fn closing(&self, n: &NSNotification) {
            let Some(w) = self.win() else { return };
            if self.is(n, &w.shell.window) { return app::closed(&w) }
            // You closed a small one. When Aphelion did, it is no longer in there.
            let id = w.small.borrow().iter().find(|s| s.frame.as_ref().is_some_and(|f| self.is(n, f.window()))).map(|s| s.tab.id);
            if let Some(id) = id { super::later(0.0, move || { w.close_small(id, false); }) }
        }
    }

    unsafe impl NSControlTextEditingDelegate for Delegate {
        #[unsafe(method(controlTextDidChange:))]
        fn typing(&self, n: &NSNotification) {
            let Some(w) = self.win() else { return };
            if self.is(n, &w.shell.find) { w.wrote() } else { w.typed() }
        }
        #[unsafe(method(controlTextDidBeginEditing:))]
        fn began(&self, _n: &NSNotification) { if let Some(w) = self.win() { w.shell.redraw(); } }
        #[unsafe(method(controlTextDidEndEditing:))]
        fn ended(&self, n: &NSNotification) {
            let Some(w) = self.win() else { return };
            if self.is(n, &w.shell.address) {
                w.end_picks();
                let me = Rc::downgrade(&w);
                super::later(0.0, move || if let Some(w) = me.upgrade() { w.show_address() });
            }
        }
        #[unsafe(method(control:textView:doCommandBySelector:))]
        unsafe fn key(&self, c: &NSControl, _t: &NSTextView, k: Sel) -> bool { self.pressed(c, k) }
    }
    unsafe impl NSTextFieldDelegate for Delegate {}
);

impl Delegate {
    pub fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(OnceCell::new());
        unsafe { msg_send![super(this), init] }
    }
    pub fn bind(&self, w: Weak<Win>) { let _ = self.ivars().set(w); }
    fn win(&self) -> Option<Rc<Win>> { self.ivars().get()?.upgrade() }
    /// The thing itself, never the pointer to it that Aphelion holds: with that one nothing is ever the same.
    fn is(&self, n: &NSNotification, f: &AnyObject) -> bool {
        n.object().is_some_and(|o| std::ptr::eq(Retained::as_ptr(&o), f))
    }
    /// Aphelion's own handle for a WebKit view.
    fn view(&self, v: &WKWebView) -> View {
        let known = self.win().and_then(|w| w.views().into_iter().chain(w.tabs.borrow().iter().filter_map(|t| t.dev.borrow().clone())).chain(w.chat.borrow().clone()).find(|x| std::ptr::eq(&*x.web, v)));
        known.unwrap_or_else(|| View { web: unsafe { Retained::retain(v as *const _ as *mut WKWebView) }.unwrap(), info: Rc::default() })
    }

    fn opened(&self, v: &WKWebView, c: &WKWebViewConfiguration, a: &WKNavigationAction, f: &WKWindowFeatures) -> Option<Retained<WKWebView>> {
        let url = unsafe { a.request() }.URL().and_then(|u| u.absoluteString()).map(|u| u.to_string()).unwrap_or_default();
        let w = self.win().filter(|_| !url.starts_with("aphelion:") && !url.starts_with("file:"))?;
        let old = self.view(v);
        // A link for another app needs no tab.
        if net::for_app(&url).is_some() { self.to_app(&w, v, a, url, true); return None }
        // Links in Aphelion's own pages and tools open as normal tabs.
        if old.url().starts_with("aphelion:") || old.info.ext { w.new_tab(&url, true); return None }
        if old.tor() { crate::tor::soon(&url) }
        let from = crate::profile::get(old.info.profile);
        // One that comes with a size isn't meant to be a tab.
        let size = match unsafe { (f.width(), f.height()) } { (None, None) => None, (w, h) => Some((w.map_or(500.0, |n| n.as_f64()), h.map_or(650.0, |n| n.as_f64()))) };
        let v = w.popup(&url, &old, size, from.id, |shell| View::make(shell, w.tor.get(), &from, Some(c), false));
        Some(v.web)
    }

    fn pressed(&self, c: &NSControl, k: Sel) -> bool {
        let Some(w) = self.win() else { return false };
        let finding = std::ptr::eq(c as *const _ as *const u8, &*w.shell.find as *const _ as *const u8);
        if k == sel!(cancelOperation:) {
            if finding { w.leave_field() } else { w.end_typing() }
        } else if k == sel!(insertNewline:) {
            if finding { w.entered(NSEvent::modifierFlags_class().contains(NSEventModifierFlags::Shift)) } else { w.submit() }
        } else if k == sel!(moveDown:) && !finding { w.pick_step(1) }
        else if k == sel!(moveUp:) && !finding { w.pick_step(-1) }
        else if k == sel!(moveDown:) && w.group_open().is_none() { w.find(false) } else if k == sel!(moveUp:) && w.group_open().is_none() { w.find(true) }
        else { return false }
        true
    }

    fn changed(&self, key: &str, web: &WKWebView) {
        let Some(w) = self.win() else { return };
        let v = self.view(web);
        unsafe {
            match key {
                "title" => w.on_title(&v, web.title().map(|s| s.to_string()).unwrap_or_default()),
                "URL" => w.on_url(&v, v.url()),
                "loading" | "estimatedProgress" => w.on_loading(&v, web.isLoading(), web.estimatedProgress()),
                "themeColor" => w.on_tint(&v, web.themeColor().and_then(|c| c.colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())).map(|c| (c.redComponent(), c.greenComponent(), c.blueComponent()))),
                "fullscreenState" => super::later(0.0, move || v.turned(&w.shell)),
                "_isPlayingAudio" => { let on: bool = msg_send![web, _isPlayingAudio]; w.on_noise(&v, on) }
                _ => {}
            }
        }
    }

    /// Which lists count for this page. That follows the site in the address bar, also for frames inside it.
    fn pick_rules(&self, v: &WKWebView, a: &WKNavigationAction, p: &WKWebpagePreferences) {
        let main = unsafe { a.targetFrame() }.is_none_or(|f| unsafe { f.isMainFrame() });
        let url = if main { unsafe { a.request() }.URL() } else { unsafe { v.URL() } };
        let text = url.as_ref().and_then(|u| u.absoluteString()).map(|u| u.to_string()).unwrap_or_default();
        let host = url.and_then(|u| u.host()).map(|h| h.to_string().to_lowercase()).unwrap_or_default();
        let short = host.trim_start_matches("www.");
        let me = self.view(v);
        let web = text.starts_with("http");
        if main && web { net::opened(&host); if me.tor() { crate::tor::opens(&host) } }
        let tab = self.win().and_then(|w| w.tab_of(&me));
        if main {
            // "Open anyway" on the page that says there is no secure connection.
            let again = unsafe { a.navigationType() } == WKNavigationType::LinkActivated && tab.is_some_and(|t| !text.starts_with("https") && *t.plain.borrow() == short && unsafe { v.URL() }.and_then(|u| u.host()).is_some_and(|h| h.to_string().trim_start_matches("www.") == short));
            let who = me.who(self.win().as_deref());
            if again { app::let_plain(&text, me.info.private, who.as_deref()) }
            // The same on the page about a device that vouches for itself.
            if unsafe { a.navigationType() } == WKNavigationType::LinkActivated && me.info.own.take().is_some_and(|o| o == text) && unsafe { v.URL() }.and_then(|u| u.absoluteString()).is_some_and(|u| u.to_string() == text) { app::trust(&text, me.info.private) }
            let plain = app::secure_first(&text, me.info.private, who.as_deref()).filter(|_| p.respondsToSelector(sel!(setPreferredHTTPSNavigationPolicy:)));
            // 3: an error when there is no secure connection. WebKit's own way back (1) hangs on sites that send you back themselves.
            let how = if plain.is_none() { 0 } else { 3isize };
            if p.respondsToSelector(sel!(setPreferredHTTPSNavigationPolicy:)) { let _: () = unsafe { msg_send![p, setPreferredHTTPSNavigationPolicy: how] }; }
            // Through Tor nobody goes on without a secure connection, unless they asked for it.
            let back = plain.map(|_| text.clone()).or_else(|| app::guessed(&text).filter(|_| !me.tor()));
            if !me.info.asked_same(&text) || back.is_some() {
                *me.info.plain.borrow_mut() = back.clone();
                // Some sites never answer at all on the secure address.
                if let Some(to) = back.filter(|_| !me.info.private && !me.tor()) { let v = me.clone(); super::later(7.0, move || if v.info.plain.borrow().as_deref() == Some(&to) { v.go_plain() }) }
            }
        }
        let (open, fix) = (app::site_open(&host, me.info.private), if net::signs_in(short) { net::FIX_MAX } else { app::with(|a| a.store.borrow().fix(short)) });
        // Drawings, sound and what this Mac looks like come out a little different on every site, as in Safari's private windows.
        // Through Tor always, whatever else is off for this site.
        if (me.tor() || me.info.private && fix == 0 && app::pref_on("private_prints")) && p.respondsToSelector(sel!(_setNetworkConnectionIntegrityPolicy:)) { let _: () = unsafe { msg_send![p, _setNetworkConnectionIntegrityPolicy: PRINTS] }; }
        if me.tor() && main {
            if let Some(w) = self.win() { w.boxes(&me, web) }
            super::tor::graphics(&*unsafe { v.configuration().preferences() }, !web);
            let bare = web && self.win().is_some_and(|w| w.tor.get() && w.bare_pages.get());
            // The part that turns scripts into programs is where most break-ins begin, and Tor is slow enough for nobody to miss it.
            if p.respondsToSelector(sel!(setSecurityRestrictionMode:)) { let _: () = unsafe { msg_send![p, setSecurityRestrictionMode: if !web { 0isize } else if bare { 2 } else { 1 }] }; }
            else if p.respondsToSelector(sel!(setLockdownModeEnabled:)) && bare { let _: () = unsafe { msg_send![p, setLockdownModeEnabled: true] }; }
            unsafe { p.setAllowsContentJavaScript(!bare) };
        }
        let clean = app::pref_on("clean") && fix == 0;
        let signal = app::pref_on("signal") && fix == 0;
        let home = net::is_local(&host) || text.starts_with("file:") || text.starts_with("aphelion:");
        // Nothing on your own network goes through Tor, so there it stays closed, whoever asks.
        let local = me.tor() && text.starts_with("http") || app::pref_on("local") && !home && self.win().and_then(|w| w.may(short, net::LOCAL)) != Some(true);
        let own_signal = p.respondsToSelector(sel!(setGlobalPrivacyControlEnabled:));
        if own_signal { let _: () = unsafe { msg_send![p, setGlobalPrivacyControlEnabled: signal] }; }
        let off = |name: &str| match name {
            CLEAN => !clean,
            SIGNAL => !signal || own_signal,
            LOCAL => !local,
            _ => open || fix > 1,
        };
        if main { me.info.told.borrow_mut().clear(); me.todays_rules(); me.info.off.set(open || fix > 1) }
        let mut rules: Vec<_> = app::with(|a| a.plat.rules.borrow().iter().map(|(n, r)| (*n, unsafe { r.identifier() })).collect());
        // A frame in a page that still has older ones.
        rules.extend(me.info.kept.borrow().iter().map(|r| (BLOCK[0], unsafe { r.identifier() })));
        unsafe {
            if p.respondsToSelector(sel!(_setContentRuleListsEnabled:exceptions:)) {
                let none = NSSet::from_retained_slice(&rules.iter().filter(|r| off(r.0)).map(|r| r.1.clone()).collect::<Vec<_>>());
                let _: () = msg_send![p, _setContentRuleListsEnabled: true, exceptions: &*none];
            } else if p.respondsToSelector(sel!(_setContentBlockersEnabled:)) {
                let _: () = msg_send![p, _setContentBlockersEnabled: !(open || fix > 1) || me.tor()];
            }
            // Lists that change a request instead of stopping it only work where they are asked to.
            if p.respondsToSelector(sel!(_setActiveContentRuleListActionPatterns:)) {
                let mut on: Vec<_> = rules.iter().filter(|r| ([CLEAN, SIGNAL].contains(&r.0) || BLOCK.contains(&r.0)) && !off(r.0)).map(|r| r.1.clone()).collect();
                if me.tor() { on.extend(app::with(|a| a.plat.guard.borrow().as_ref().map(|g| g.identifier()))) }
                let all = NSSet::from_retained_slice(&[s("*://*/*")]);
                let keys: Vec<&NSString> = on.iter().map(|k| &**k).collect();
                let map = NSDictionary::from_retained_objects(&keys, &vec![all; keys.len()]);
                let _: () = msg_send![p, _setActiveContentRuleListActionPatterns: &*map];
            }
        }
    }
    /// The page wants something on your own network. Asks once, and opens the page again when it may.
    fn ask_local(&self, v: &WKWebView, host: &str) {
        let (Some(w), me) = (self.win(), self.view(v)) else { return };
        if me.tor() || me.info.asked.replace(true) { return }
        let Some(t) = w.tab_of(&me) else { return };
        let (win, id, host) = (Rc::downgrade(&w), t.id, host.to_string());
        let site = host.clone();
        w.permission(Some(id), &host, net::LOCAL, Box::new(move |yes| if let Some(t) = win.upgrade().filter(|_| yes).and_then(|w| w.any_tab(id)) {
            net::let_home(&site);
            // Only when you are still there.
            let url = t.url.borrow().clone();
            if crate::store::host_of(&url) == site { if let Some(v) = t.view.borrow().clone() { v.load(&url) } }
        }));
    }
    /// A list did something. Written down, and handed over a few times a second.
    fn acted(&self, v: &WKWebView, list: &str, a: &AnyObject, url: &NSURL) {
        // Something harmless loaded instead counts as well.
        let stopped: bool = unsafe { msg_send![a, blockedLoad] };
        let swapped: bool = BLOCK.iter().any(|b| list.starts_with(b)) && unsafe { msg_send![a, redirected] };
        if !stopped && !swapped { return }
        let text = url.absoluteString().map(|u| u.to_string()).unwrap_or_default();
        if self.view(v).info.first_to_tell(list, &text) { super::saw(v, text) }
        if list.starts_with(LOCAL) { let host = unsafe { v.URL() }.and_then(|u| u.host()).map(|h| h.to_string()).unwrap_or_default(); self.ask_local(v, host.trim_start_matches("www.")) }
    }

    fn policy(&self, v: &WKWebView, a: &WKNavigationAction) -> WKNavigationActionPolicy {
        use WKNavigationActionPolicy as P;
        let Some(url) = unsafe { a.request() }.URL() else { return P::Cancel };
        let scheme = url.scheme().map(|s| s.to_string().to_lowercase()).unwrap_or_default();
        let text = url.absoluteString().map(|s| s.to_string()).unwrap_or_default();
        let main = unsafe { a.targetFrame() }.is_none_or(|f| unsafe { f.isMainFrame() });
        let kind = unsafe { a.navigationType() };
        let Some(w) = self.win() else { return P::Cancel };
        // The chat is one page and never becomes another.
        if scheme != "aphelion" && w.is_chat(&self.view(v)) { return P::Cancel }
        match scheme.as_str() {
            // Only Aphelion itself (the address bar and its own pages) may open aphelion:// or local files.
            "aphelion" | "file" => {
                let me = self.view(v);
                let from = unsafe { v.URL() }.and_then(|u| u.scheme()).map(|s| s.to_string());
                let typed = kind == WKNavigationType::Other && w.tab_of(&me).is_some_and(|t| *t.url.borrow() == text);
                let history = matches!(kind, WKNavigationType::BackForward | WKNavigationType::Reload);
                if main && (from.as_deref() == Some("aphelion") || from.is_none() && !me.info.by_page || typed || history) { P::Allow } else { P::Cancel }
            }
            // An extension's page only opens in a tab that was made for it, and that tab shows nothing else.
            super::ext::SCHEME | super::ext::OLD if !main => P::Allow,
            // The end of signing in for an extension. Nothing is at that address: it only carries the answer.
            "http" | "https" if main && super::ext::caught(&text) => P::Cancel,
            super::ext::SCHEME | super::ext::OLD | "http" | "https" if main && w.dev_of(&self.view(v)).is_none() && self.view(v).info.ext != crate::ext::is_page(&text) => {
                // Over Tor there are none, and one that is turned off has no pages.
                let its = crate::ext::is_page(&text);
                let can = !its || super::ext::setting(&text).is_some();
                if let Some(t) = w.tab_of(&self.view(v)).filter(|t| can && !(its && w.via_tor(t))) { super::later(0.0, move || w.trade(&t, &text)) }
                P::Cancel
            }
            super::ext::SCHEME | super::ext::OLD => P::Allow,
            "http" | "https" => {
                if unsafe { a.shouldPerformDownload() } { return P::Download }
                if main {
                    let me = self.view(v);
                    me.info.sending.set(unsafe { a.request() }.HTTPMethod().is_some_and(|m| m.to_string() != "GET"));
                    // Before macOS 15.2 WebKit doesn't look for the secure address itself, and through Tor nothing goes without.
                    if me.tor() && scheme == "http" && !class!(WKWebpagePreferences).instance_method(sel!(setPreferredHTTPSNavigationPolicy:)).is_some() && let Some(to) = app::secure_first(&text, me.info.private, me.who(Some(&w)).as_deref()) {
                        *me.info.plain.borrow_mut() = Some(text.clone());
                        super::later(0.0, move || me.load(&to));
                        return P::Cancel;
                    }
                    // Reload, or a page in a tab that wakes up, that you closed, or whose engine stopped.
                    let woken = me.info.woken.take();
                    if (woken || kind == WKNavigationType::FormResubmitted) && !me.info.again.take() {
                        super::later(0.0, move || if me.info.there.get() { me.ask_again(&text) } else { me.stand_in(&text, &pages::sent(&text)) });
                        return P::Cancel;
                    }
                }
                let flags = unsafe { a.modifierFlags() };
                let middle = unsafe { a.buttonNumber() } == 2 || flags.contains(NSEventModifierFlags::Command);
                // The tools' own pane never turns into a website.
                let tools = main && w.dev_of(&self.view(v)).is_some();
                if tools || (middle && kind == WKNavigationType::LinkActivated) {
                    w.new_tab(&text, tools || flags.contains(NSEventModifierFlags::Shift));
                    return P::Cancel;
                }
                // Shift and a click: only a look.
                if kind == WKNavigationType::LinkActivated && flags.contains(NSEventModifierFlags::Shift) && !flags.intersects(NSEventModifierFlags::Option | NSEventModifierFlags::Control) && !net::signs_in(&crate::store::host_of(&text)) {
                    let me = self.view(v);
                    super::later(0.0, move || w.peek(&text, &me, None));
                    return P::Cancel;
                }
                // A click on a link. Forms, redirects and everything a page does by itself stay in this profile.
                let clicked = kind == WKNavigationType::LinkActivated && unsafe { a.targetFrame() }.is_some_and(|f| unsafe { f.isMainFrame() });
                let plain = unsafe { a.request() }.HTTPMethod().is_none_or(|m| m.to_string() == "GET") && !(a.respondsToSelector(sel!(_isRedirect)) && unsafe { msg_send![a, _isRedirect] });
                if clicked && plain && w.tab_of(&self.view(v)).is_some_and(|t| w.reroute(&t, &text)) { return P::Cancel }
                // Sent on to your own network by a site. Asked for again, the rule against that stops it.
                if a.respondsToSelector(sel!(_isRedirect)) && unsafe { msg_send![a, _isRedirect] } && self.view(v).tor() && net::is_local(&url::Url::parse(&text).ok().and_then(|u| u.host_str().map(String::from)).unwrap_or_default()) {
                    let me = self.view(v);
                    if main { super::later(0.0, move || me.load(&text)) }
                    return P::Cancel;
                }
                // An address no browser opens. Older WebKit shows only white then and doesn’t report anything, so Aphelion says it. The page stands at the address without the port, which is an open one.
                if let Some(at) = net::shut_port(&text).filter(|_| main) {
                    let me = self.view(v);
                    super::later(0.0, move || me.stand_in(&at, &pages::error(&text, "Browsers keep addresses like this one closed, to protect you.", false)));
                    return P::Cancel;
                }
                // Nothing secure to try first, so through Tor you decide before anything is sent. The question has the same address, so that one may
                // pass, once. A click on its button was already seen in pick_rules.
                if main && app::needs_word(&text, self.view(v).who(Some(&w)).as_deref()) {
                    let me = self.view(v);
                    if me.info.shut.take() { return P::Allow }
                    me.info.shut.set(true);
                    if let Some(t) = w.tab_of(&me) { t.failed.set(true); *t.plain.borrow_mut() = crate::store::host_of(&text) }
                    super::later(0.0, move || unsafe { me.web.loadHTMLString_baseURL(&s(&pages::plain(&text)), NSURL::URLWithString(&s(&text)).as_deref()); });
                    return P::Cancel;
                }
                // Focus keeps this site closed. Its own page has the same address, so that one may pass, once.
                if let Some(left) = crate::kit::shut(&crate::store::host_of(&text)).filter(|_| main) {
                    let me = self.view(v);
                    if me.info.shut.take() { return P::Allow }
                    me.info.shut.set(true);
                    if let Some(t) = w.tab_of(&me) { t.failed.set(true) }
                    super::later(0.0, move || unsafe { me.web.loadHTMLString_baseURL(&s(&pages::shut(&text, left)), NSURL::URLWithString(&s(&text)).as_deref()); });
                    return P::Cancel;
                }
                // Only Tor finds this one. Its own page has the same address, so that one may pass, once, and a click on its button goes to Tor.
                if main && !self.view(v).tor() && net::to_onion(&text) {
                    let me = self.view(v);
                    if me.info.shut.take() { return P::Allow }
                    if kind == WKNavigationType::LinkActivated && net::to_onion(&me.url()) { super::later(0.0, move || app::with_tor(&text)); return P::Cancel }
                    me.info.shut.set(true);
                    if let Some(t) = w.tab_of(&me) { t.failed.set(true) }
                    super::later(0.0, move || { unsafe { me.web.loadHTMLString_baseURL(&s(&pages::onion(&text)), NSURL::URLWithString(&s(&text)).as_deref()); } });
                    return P::Cancel;
                }
                if main {
                    let me = self.view(v);
                    *me.info.heading.borrow_mut() = crate::store::host_of(&text);
                    w.heads(&me, &text)
                }
                P::Allow
            }
            // Someone's page, open right here. Only a click counts.
            "aphelion-invite" => {
                if let Some(by) = crate::me::from_link(&text).filter(|_| main && kind == WKNavigationType::LinkActivated) { super::later(0.0, move || crate::me::invited(&by)) }
                P::Cancel
            }
            // The button of a page that says why a site didn't open. Only there, and only a click counts.
            pages::SUPPORT => {
                let me = self.view(v);
                if main && kind == WKNavigationType::LinkActivated && w.tab_of(&me).is_some_and(|t| t.broken.get()) { super::later(0.0, move || w.show_chat(true, "site")) }
                P::Cancel
            }
            "about" | "blob" | "data" | "javascript" => if unsafe { a.shouldPerformDownload() } { P::Download } else { P::Allow },
            // A link for another app. Pages where you sign in for an app send you on by themselves, so that counts as much as a click.
            _ => {
                self.to_app(&w, v, a, text, main);
                P::Cancel
            }
        }
    }
    /// The page wants to open another app. A frame from somewhere else may only ask when you clicked in it.
    fn to_app(&self, w: &Rc<Win>, v: &WKWebView, a: &WKNavigationAction, url: String, main: bool) {
        // WebKit knows about more than clicks on links: a button that sends the page somewhere counts too.
        let clicked = unsafe { a.navigationType() } == WKNavigationType::LinkActivated || a.respondsToSelector(sel!(_isUserInitiated)) && unsafe { msg_send![a, _isUserInitiated] };
        // The page that asks, not the one on its way in: otherwise a page could borrow the name of another. There is none when you typed the address.
        let from: Option<Retained<WKFrameInfo>> = unsafe { msg_send![a, sourceFrame] };
        // A site that sends you straight on to the app: then the address is the app's already, and what looks like a site in it is not one.
        let web = |u: &Retained<NSURL>| u.scheme().is_some_and(|s| s.to_string().to_lowercase().starts_with("http"));
        let sent_on = a.respondsToSelector(sel!(_isRedirect)) && unsafe { msg_send![a, _isRedirect] };
        let here = unsafe { v.URL() }.filter(web).and_then(|u| u.host()).map(|h| h.to_string().to_lowercase()).unwrap_or_else(|| if sent_on { self.view(v).info.heading.borrow().clone() } else { String::new() });
        let who = from.map(|f| unsafe { f.securityOrigin().host() }.to_string().to_lowercase()).filter(|h| !h.is_empty()).unwrap_or_else(|| here.clone());
        if !main && !clicked && net::site(&who) != net::site(&here) { return }
        let (me, win) = (self.view(v), Rc::downgrade(w));
        super::later(0.0, move || if let Some(w) = win.upgrade() { w.open_app(&me, &who, &url, clicked) });
    }

    fn received(&self, m: &WKScriptMessage) {
        let (Some(w), Some(web)) = (self.win(), unsafe { m.webView() }) else { return };
        let body = unsafe { m.body() };
        let Some(d) = body.downcast_ref::<NSDictionary>() else { return };
        let get = |k: &str| d.objectForKey(&*s(k)).and_then(|o| o.downcast::<NSString>().ok()).map(|s| s.to_string()).unwrap_or_default();
        let f = unsafe { m.frameInfo() };
        let o = unsafe { f.securityOrigin() };
        // The page channel exists on every site, so only Aphelion's own pages count as `own`.
        let (own, host) = unsafe { (o.protocol().to_string() == "aphelion", o.host().to_string()) };
        if get("a") == "seen" && unsafe { m.name() }.to_string() == "aphelionwatch" { let me = self.view(&web); return get("v").split(' ').take(200).for_each(|u| w.seen(&me, u, false)) }
        if ["look", "names"].contains(&&*get("a")) && unsafe { m.name() }.to_string() == "aphelionwatch" { return self.view(&web).hide(&f, &get("a"), &get("v")) }
        w.on_message(&self.view(&web), own, unsafe { f.isMainFrame() }, host.trim_start_matches("www."), &unsafe { m.name() }.to_string(), &get("a"), &get("v"));
    }

    /// The engine keeps asking the window a page was made in, also when the page is in another one by now.
    fn serve(&self, v: &WKWebView, t: &ProtocolObject<dyn WKURLSchemeTask>) {
        let win = app::windows().into_iter().find(|w| w.views().iter().any(|x| std::ptr::eq(&*x.web, v))).or_else(|| self.win());
        let req = unsafe { t.request() };
        let Some(url) = req.URL() else { return };
        let doc = req.mainDocumentURL().and_then(|u| u.scheme()).is_none_or(|s| s.to_string() == "aphelion");
        let name = url.host().map(|h| h.to_string()).unwrap_or_default();
        let (private, tor, bare, stopped) = win.map_or((true, false, false, 0), |w| (w.private && name != "dev", w.tor.get(), w.bare_pages.get(), w.stopped.get()));
        if doc && !private && let Some(data) = pages::portrait(&name) { return Self::answer(t, &url, "image/webp", data) }
        if doc && name == "font" { return Self::answer(t, &url, "font/ttf", crate::ui::FONT) }
        if doc && name == "opening" { return Self::answer(t, &url, "video/mp4", pages::OPENING) }
        if doc && name == "picture" && !private && let Ok(d) = std::fs::read(pages::picture_at()) { return Self::answer(t, &url, "image/jpeg", &d) }
        let playing = if matches!(&*name, "newtab" | "journey") { app::playing_json(private) } else { Value::Null };
        let html = if doc { app::with(|a| pages::render(&name, &a.store.borrow(), private, tor, bare, stopped, playing)).or_else(|| pages::nowhere(&name)) } else { None };
        unsafe {
            let Some(html) = html else {
                let e = NSError::errorWithDomain_code_userInfo(NSURLErrorDomain, -1100, None);
                return t.didFailWithError(&e);
            };
            Self::answer(t, &url, "text/html; charset=utf-8", html.as_bytes());
        }
    }
    fn answer(t: &ProtocolObject<dyn WKURLSchemeTask>, url: &NSURL, kind: &str, body: &[u8]) {
        // Fonts are only used when the answer says who may.
        let head = NSDictionary::from_slices(&[ns_string!("Content-Type"), ns_string!("Access-Control-Allow-Origin")], &[&*s(kind), ns_string!("*")]);
        let r = NSHTTPURLResponse::initWithURL_statusCode_HTTPVersion_headerFields(NSHTTPURLResponse::alloc(), url, 200, None, Some(&head));
        let Some(r) = r else { return };
        unsafe {
            t.didReceiveResponse(&r);
            t.didReceiveData(&NSData::with_bytes(body));
            t.didFinish();
        }
    }

    fn only_download(&self, v: &WKWebView) { if let Some(w) = self.win() { app::only_download(&w, &self.view(v)) } }
    pub fn keep(&self, d: &WKDownload) { unsafe { d.setDelegate(Some(ProtocolObject::from_ref(self))) } super::keep_download(d) }

    /// None: you told this page to stop asking.
    fn panel(&self, v: &WKWebView, f: &WKFrameInfo, m: &NSString, cancel: bool) -> Option<Retained<NSAlert>> {
        let me = self.view(v);
        let (n, enough) = me.info.says.get();
        if enough { return None }
        me.info.says.set((n + 1, false));
        let host = unsafe { f.securityOrigin().host() }.to_string();
        let p = alert(self.mtm(), &format!("{} says", if host.is_empty() { "This page" } else { &host }), &m.to_string().chars().take(2000).collect::<String>());
        p.addButtonWithTitle(ns_string!("OK"));
        if cancel { p.addButtonWithTitle(ns_string!("Cancel")); }
        // From the third one on it could be a page that won't let you go.
        if n >= 2 { p.setShowsSuppressionButton(true); if let Some(b) = p.suppressionButton() { b.setTitle(ns_string!("Don’t let this page ask again")) } }
        Some(p)
    }
    /// Whether the first button was pressed.
    fn put(&self, v: &WKWebView, p: &NSAlert) -> bool {
        let yes = p.runModal() == NSAlertFirstButtonReturn;
        if p.suppressionButton().is_some_and(|b| b.state() == NSControlStateValueOn) { let me = self.view(v); me.info.says.set((me.info.says.get().0, true)) }
        yes
    }
}

#[cfg(test)]
mod classes {
    /// In a test, a class says when the system doesn't know one of the methods it claims to stand in for.
    #[test]
    fn the_system_knows_every_method() { <super::Delegate as objc2::ClassType>::class(); }
}
