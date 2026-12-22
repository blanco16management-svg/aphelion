//! The Mac version: the app itself, its menus, block rules, notifications, keychain and small helpers.
mod draw;
#[cfg(feature = "drive")]
pub mod hands;
mod shell;
mod tor;
mod web;

pub use draw::Icon;
pub use shell::Shell;
pub use web::{Saved, View};

use crate::app::{self, MENUS, with};
use crate::win::Win;
use crate::{block, tor as net};
use block2::{DynBlock, RcBlock};
use dispatch2::DispatchQueue;
use objc2::rc::Retained;
use objc2::runtime::{Bool, ProtocolObject};
use objc2::{MainThreadMarker, MainThreadOnly, Message, define_class, msg_send, sel};
use objc2_app_kit::*;
use objc2_foundation::*;
use objc2_local_authentication::{LAContext, LAPolicy};
use objc2_user_notifications::*;
use objc2_web_kit::*;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ptr::NonNull;
use std::rc::Rc;

/// How a page script reaches Hush: channel, action, value.
pub const POST_JS: &str = "((c,a,v)=>webkit.messageHandlers[c].postMessage({a,v}))";
/// WebKit views have no notifications of their own.
pub const NOTIFY_SHIM: bool = true;
pub const VAULT: &str = "your Mac's keychain";
pub const SHOW_FILE: &str = "Show in Finder";
/// Room between a page and its developer tools; here the divider lies on top instead.
pub const SEAM: f64 = 0.0;

#[derive(Default)]
pub struct State {
    pub rules: RefCell<Vec<Retained<WKContentRuleList>>>,
    /// Extra rules for Tor windows.
    pub guard: RefCell<Option<Retained<WKContentRuleList>>>,
    left: Cell<usize>,
    downloads: RefCell<Vec<(Retained<WKDownload>, u32)>>,
}

fn s(v: &str) -> Retained<NSString> { NSString::from_str(v) }
fn mtm() -> MainThreadMarker { MainThreadMarker::new().expect("main thread") }

pub fn later(secs: f64, f: impl FnOnce() + 'static) {
    let f = Cell::new(Some(f));
    let b = RcBlock::new(move |_: NonNull<NSTimer>| if let Some(f) = f.take() { f() });
    let t = unsafe { NSTimer::timerWithTimeInterval_repeats_block(secs, false, &b) };
    // Also while a menu is open or the window is being resized.
    unsafe { NSRunLoop::mainRunLoop().addTimer_forMode(&t, NSRunLoopCommonModes) };
}

type Fetched = Box<dyn FnOnce(Option<Vec<u8>>)>;
thread_local!(static FETCHES: RefCell<HashMap<u32, Fetched>> = RefCell::default());
/// Downloads a small file without cookies. None unless it worked.
pub fn fetch(url: &str, done: impl FnOnce(Option<Vec<u8>>) + 'static) {
    let Some(u) = NSURL::URLWithString(&s(url)) else { return done(None) };
    let id = app::next_id();
    FETCHES.with(|f| f.borrow_mut().insert(id, Box::new(done)));
    let got = RcBlock::new(move |d: *mut NSData, r: *mut NSURLResponse, _: *mut NSError| {
        let ok = unsafe { r.as_ref() }.and_then(|r| r.downcast_ref::<NSHTTPURLResponse>()).is_some_and(|r| r.statusCode() == 200);
        let data = unsafe { d.as_ref() }.filter(|_| ok).map(|d| d.to_vec());
        DispatchQueue::main().exec_async(move || if let Some(f) = FETCHES.with(|f| f.borrow_mut().remove(&id)) { f(data) });
    });
    let c = NSURLSession::sessionWithConfiguration(&NSURLSessionConfiguration::ephemeralSessionConfiguration());
    unsafe { c.dataTaskWithURL_completionHandler(&u, &got) }.resume();
    c.finishTasksAndInvalidate();
}

pub fn copy(t: &str) {
    let p = NSPasteboard::generalPasteboard();
    p.clearContents();
    p.setString_forType(&s(t), unsafe { NSPasteboardTypeString });
}
pub fn reveal(path: &str) { NSWorkspace::sharedWorkspace().selectFile_inFileViewerRootedAtPath(Some(&s(path)), ns_string!("")); }
/// Macs keep running without windows.
pub fn no_windows() {}
pub fn key_win() -> Option<Rc<Win>> {
    let wins = app::windows();
    wins.iter().find(|w| w.shell.window.isKeyWindow()).or(wins.iter().find(|w| w.shell.window.isMainWindow())).or(wins.last()).cloned()
}
pub fn is_default() -> bool {
    let Some(u) = NSURL::URLWithString(ns_string!("https://example.com")) else { return false };
    let me = NSBundle::mainBundle().bundleURL().path();
    me.is_some() && NSWorkspace::sharedWorkspace().URLForApplicationToOpenURL(&u).and_then(|a| a.path()) == me
}
/// macOS asks you to confirm.
pub fn make_default() {
    let app = NSBundle::mainBundle().bundleURL();
    for k in ["http", "https"] { NSWorkspace::sharedWorkspace().setDefaultApplicationAtURL_toOpenURLsWithScheme_completionHandler(&app, &s(k), None) }
}
pub fn wipe(_w: &Rc<Win>) {
    let m = mtm();
    unsafe { WKWebsiteDataStore::defaultDataStore(m).removeDataOfTypes_modifiedSince_completionHandler(&WKWebsiteDataStore::allWebsiteDataTypes(m), &NSDate::distantPast(), &shell::nothing()) };
}

// ── passwords ──

fn service(origin: &str) -> String { format!("{} {origin}", NSBundle::mainBundle().bundleIdentifier().unwrap_or_else(|| s("se.hush.browser"))) }
pub fn secret(origin: &str, user: &str) -> Option<String> {
    security_framework::passwords::get_generic_password(&service(origin), user).ok().and_then(|b| String::from_utf8(b).ok())
}
pub fn set_secret(origin: &str, user: &str, pass: &str) -> Result<(), String> {
    security_framework::passwords::set_generic_password(&service(origin), user, pass.as_bytes()).map_err(|e| e.to_string())
}
pub fn drop_secret(origin: &str, user: &str) { let _ = security_framework::passwords::delete_generic_password(&service(origin), user); }

pub fn ask_unlock(w: &Rc<Win>) {
    let number = w.shell.window.windowNumber();
    let done = RcBlock::new(move |ok: Bool, _: *mut NSError| if ok.as_bool() {
        DispatchQueue::main().exec_async(move || if let Some(w) = app::windows().iter().find(|w| w.shell.window.windowNumber() == number) { w.unlock() });
    });
    unsafe { LAContext::new().evaluatePolicy_localizedReason_reply(LAPolicy::DeviceOwnerAuthentication, ns_string!("unlock your private window"), &done) };
}

// ── downloads ──

fn keep_download(d: &WKDownload) { with(|a| a.plat.downloads.borrow_mut().push((d.retain(), 0))) }
fn watch_download(id: u32, d: &WKDownload) {
    with(|a| if let Some(x) = a.plat.downloads.borrow_mut().iter_mut().find(|x| std::ptr::eq(&*x.0, d)) { x.1 = id });
    follow(id);
}
fn follow(id: u32) {
    later(0.3, move || {
        let part = with(|a| a.plat.downloads.borrow().iter().find(|d| d.1 == id).map(|d| d.0.progress().fractionCompleted()));
        if let Some(p) = part { app::download_part(id, p.clamp(0.0, 1.0)); follow(id) }
    });
}
fn forget_download(d: &WKDownload) -> Option<u32> {
    with(|a| {
        let mut l = a.plat.downloads.borrow_mut();
        let i = l.iter().position(|x| std::ptr::eq(&*x.0, d))?;
        Some(l.remove(i).1)
    })
}

// ── notifications ──

/// UserNotifications only works inside an app bundle.
fn bell() -> Option<Retained<UNUserNotificationCenter>> { NSBundle::mainBundle().bundleIdentifier().map(|_| UNUserNotificationCenter::currentNotificationCenter()) }
/// Shows a website's notification. macOS asks for its own permission the first time.
pub fn notify(title: &str, body: &str, site: &str, tab: u32, id: &str) {
    let Some(b) = bell() else { return };
    let c = UNMutableNotificationContent::new();
    c.setTitle(&s(title));
    c.setSubtitle(&s(site));
    c.setBody(&s(body));
    if !cfg!(feature = "drive") { c.setSound(Some(&UNNotificationSound::defaultSound())) }
    let name = format!("{tab}:{id}");
    let ask = RcBlock::new(move |ok: Bool, _: *mut NSError| if cfg!(feature = "drive") { println!("notifications allowed by macOS: {}", ok.as_bool()) });
    b.requestAuthorizationWithOptions_completionHandler(UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound, &ask);
    b.addNotificationRequest_withCompletionHandler(&UNNotificationRequest::requestWithIdentifier_content_trigger(&s(&name), &c, None), None);
}

// ── blocking ──

const GUARD: &str = "guard";
fn load_rules() {
    let Some(store) = (unsafe { WKContentRuleListStore::defaultStore(mtm()) }) else { return app::ready() };
    with(|a| a.plat.left.set(block::LISTS.len()));
    let lists = block::LISTS.iter().map(|l| (l.0, block::text(l.0))).chain([(GUARD, net::GUARD_RULES.into())]);
    let mut current = vec![];
    for (name, text) in lists {
        let id = format!("{name}-{}", block::version(&text));
        current.push(id.clone());
        let (key, text) = (id.clone(), Cell::new(Some(text)));
        let found = RcBlock::new(move |r: *mut WKContentRuleList, _: *mut NSError| {
            if let Some(r) = unsafe { Retained::retain(r) } { return use_rules(name, Some(r)) }
            let id = key.clone();
            let Some(text) = text.take() else { return };
            std::thread::spawn(move || {
                let json = if name == GUARD { text.into_owned() } else { block::convert(&text).unwrap_or_default() };
                DispatchQueue::main().exec_async(move || {
                    let Some(store) = (unsafe { WKContentRuleListStore::defaultStore(mtm()) }) else { return };
                    let made = RcBlock::new(move |r: *mut WKContentRuleList, e: *mut NSError| {
                        let r = unsafe { Retained::retain(r) };
                        if r.is_none() { eprintln!("hush: list {name} failed: {:?}", unsafe { e.as_ref() }) }
                        use_rules(name, r);
                    });
                    unsafe { store.compileContentRuleListForIdentifier_encodedContentRuleList_completionHandler(Some(&s(&id)), Some(&s(&json)), Some(&made)) };
                });
            });
        });
        unsafe { store.lookUpContentRuleListForIdentifier_completionHandler(Some(&s(&id)), Some(&found)) };
    }
    // Compiled copies of older lists.
    let old = RcBlock::new(move |ids: *mut NSArray<NSString>| {
        let Some(store) = MainThreadMarker::new().and_then(|m| unsafe { WKContentRuleListStore::defaultStore(m) }) else { return };
        for id in unsafe { ids.as_ref() }.into_iter().flat_map(|a| a.iter()).filter(|i| !current.contains(&i.to_string())) {
            let none = RcBlock::new(|_: *mut NSError| {});
            unsafe { store.removeContentRuleListForIdentifier_completionHandler(Some(&id), Some(&none)) };
        }
    });
    unsafe { store.getAvailableContentRuleListIdentifiers(Some(&old)) };
}
fn use_rules(name: &str, r: Option<Retained<WKContentRuleList>>) {
    if name == GUARD { return with(|a| *a.plat.guard.borrow_mut() = r) }
    if let Some(r) = r {
        for w in app::windows() {
            for t in w.tabs.borrow().iter() { if let Some(v) = &*t.view.borrow() { unsafe { v.web.configuration().userContentController().addContentRuleList(&r) } } }
        }
        with(|a| a.plat.rules.borrow_mut().push(r));
    }
    if with(|a| { a.plat.left.set(a.plat.left.get().saturating_sub(1)); a.plat.left.get() }) == 0 { app::ready() }
}

// ── app and menus ──

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HushApp"]
    pub struct AppDelegate;

    unsafe impl NSObjectProtocol for AppDelegate {}
    unsafe impl NSApplicationDelegate for AppDelegate {
        #[unsafe(method(applicationWillFinishLaunching:))]
        fn will(&self, _n: &NSNotification) {
            menus(self);
            if let Some(b) = bell() { b.setDelegate(Some(ProtocolObject::from_ref(self))) }
        }
        #[unsafe(method(applicationDidFinishLaunching:))]
        fn did(&self, _n: &NSNotification) { start(); }
        #[unsafe(method(applicationShouldHandleReopen:hasVisibleWindows:))]
        fn reopen(&self, _a: &NSApplication, seen: bool) -> bool {
            if !seen { app::fresh(); }
            true
        }
        #[unsafe(method(application:openURLs:))]
        fn open(&self, _a: &NSApplication, urls: &NSArray<NSURL>) {
            let list: Vec<String> = urls.iter().filter_map(|u| u.absoluteString()).map(|u| u.to_string()).filter(|u| u.starts_with("http") || u.starts_with("file:")).collect();
            later(0.0, move || for u in list { app::normal().new_tab(&u, true); });
        }
        #[unsafe(method(applicationDidResignActive:))]
        fn away(&self, _n: &NSNotification) { for w in app::windows() { w.lock(); } }
        #[unsafe(method(applicationWillTerminate:))]
        fn quit(&self, _n: &NSNotification) {
            app::save();
            with(|a| a.quitting.set(true));
        }
        #[unsafe(method(applicationSupportsSecureRestorableState:))]
        fn secure(&self, _a: &NSApplication) -> bool { true }
    }
    unsafe impl UNUserNotificationCenterDelegate for AppDelegate {
        #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
        fn present(&self, _c: &UNUserNotificationCenter, _n: &UNNotification, done: &DynBlock<dyn Fn(UNNotificationPresentationOptions)>) {
            done.call((UNNotificationPresentationOptions::Banner | UNNotificationPresentationOptions::Sound,));
        }
        #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
        fn answered(&self, _c: &UNUserNotificationCenter, r: &UNNotificationResponse, done: &DynBlock<dyn Fn()>) {
            let name = r.notification().request().identifier().to_string();
            done.call(());
            DispatchQueue::main().exec_async(move || clicked(&name));
        }
    }
    impl AppDelegate {
        #[unsafe(method(run:))]
        fn run(&self, item: &NSMenuItem) { app::command(item.tag() as i32, None); }
    }
);

/// A notification was clicked: go to the tab it came from and tell the page.
fn clicked(name: &str) {
    let Some((tab, id)) = name.split_once(':').and_then(|(t, i)| Some((t.parse::<u32>().ok()?, i))) else { return };
    for w in app::windows() {
        if let Some(t) = w.tab(tab) {
            w.select(tab);
            w.shell.front();
            NSApplication::sharedApplication(mtm()).activate();
            if let Some(v) = t.view.borrow().clone() { v.run(&format!("__hush.click({})", serde_json::Value::from(id)), true) }
            return;
        }
    }
}

fn start() {
    load_rules();
    app::started();
    NSApplication::sharedApplication(mtm()).activate();
    let find = |ev: &NSEvent| app::windows().into_iter().find(|w| w.shell.window.windowNumber() == ev.windowNumber());
    let keys = RcBlock::new(move |e: NonNull<NSEvent>| -> *mut NSEvent {
        let ev = unsafe { e.as_ref() };
        let flags = ev.modifierFlags();
        if ev.keyCode() == 48 && flags.contains(NSEventModifierFlags::Control) {
            app::command(if flags.contains(NSEventModifierFlags::Shift) { 41 } else { 40 }, find(ev));
            return std::ptr::null_mut();
        }
        // F12 opens the tools, as in other browsers.
        if ev.keyCode() == 111 { app::command(70, find(ev)); return std::ptr::null_mut() }
        // Esc three times within a second, in a private window only.
        if let Some(w) = find(ev).filter(|w| w.private) {
            let (n, t) = w.shell.escapes.get();
            if ev.keyCode() == 53 && !ev.isARepeat() {
                let n = if ev.timestamp() - t < 0.6 { n + 1 } else { 1 };
                w.shell.escapes.set((n, ev.timestamp()));
                if n >= 3 { later(0.0, app::erase_private); return std::ptr::null_mut() }
            } else {
                w.shell.escapes.set((0, 0.0));
            }
        }
        e.as_ptr()
    });
    let clicks = RcBlock::new(move |e: NonNull<NSEvent>| -> *mut NSEvent {
        let ev = unsafe { e.as_ref() };
        if let Some(w) = find(ev).filter(|w| !w.locked.get() && !w.shell.covered(ev.locationInWindow())) {
            let p = w.shell.stage.convertPoint_fromView(ev.locationInWindow(), None);
            let hit = w.tabs.borrow().iter().filter_map(|t| t.view.borrow().clone()).find(|v| unsafe { v.web.superview() }.is_some() && shell::inside(v.web.frame(), p));
            if let Some(v) = hit.filter(|_| shell::inside(w.shell.stage.bounds(), p)) { w.page_clicked(&v) }
        }
        e.as_ptr()
    });
    for (mask, b) in [(NSEventMask::KeyDown, &keys), (NSEventMask::LeftMouseDown, &clicks)] {
        if let Some(m) = unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(mask, b) } { std::mem::forget(m) }
    }
    #[cfg(feature = "drive")]
    crate::drive::start();
}

fn mods(m: u8) -> NSEventModifierFlags {
    NSEventModifierFlags::Command | match m { 1 => NSEventModifierFlags::Shift, 2 => NSEventModifierFlags::Option, _ => NSEventModifierFlags::empty() }
}
fn menus(target: &AppDelegate) {
    let mtm = target.mtm();
    let app = NSApplication::sharedApplication(mtm);
    let bar = NSMenu::new(mtm);
    let item = |t: &str, a, k: &str| unsafe { NSMenuItem::initWithTitle_action_keyEquivalent(NSMenuItem::alloc(mtm), &s(t), a, &s(k)) };
    let add = |title: &str| {
        let (m, i) = (NSMenu::initWithTitle(NSMenu::alloc(mtm), &s(title)), NSMenuItem::new(mtm));
        i.setSubmenu(Some(&m));
        bar.addItem(&i);
        m
    };
    let own = |t: &str, k: &str, tag: i32| {
        let i = item(t, Some(sel!(run:)), k);
        unsafe { i.setTarget(Some(target)) };
        i.setTag(tag as isize);
        i
    };
    let m = add("Hush");
    m.addItem(&item("About Hush", Some(sel!(orderFrontStandardAboutPanel:)), ""));
    m.addItem(&own("Settings", ",", 60));
    m.addItem(&NSMenuItem::separatorItem(mtm));
    m.addItem(&item("Hide Hush", Some(sel!(hide:)), "h"));
    m.addItem(&item("Quit Hush", Some(sel!(terminate:)), "q"));
    for (name, items) in MENUS {
        let m = add(name);
        for (t, k, md, tag) in *items {
            let i = own(t, k, *tag);
            i.setKeyEquivalentModifierMask(mods(*md));
            m.addItem(&i);
        }
        if *name == "File" {
            let m = add("Edit");
            for (t, a, k) in [("Undo", sel!(undo:), "z"), ("Redo", sel!(redo:), "Z"), ("Cut", sel!(cut:), "x"), ("Copy", sel!(copy:), "c"), ("Paste", sel!(paste:), "v"), ("Select All", sel!(selectAll:), "a")] { m.addItem(&item(t, Some(a), k)) }
        }
    }
    let m = add("Window");
    m.addItem(&item("Minimize", Some(sel!(performMiniaturize:)), "m"));
    m.addItem(&item("Enter Full Screen", Some(sel!(toggleFullScreen:)), ""));
    app.setWindowsMenu(Some(&m));
    app.setMainMenu(Some(&bar));
}

pub fn main() {
    app::begin();
    let mtm = mtm();
    let a = NSApplication::sharedApplication(mtm);
    a.setActivationPolicy(NSApplicationActivationPolicy::Regular);
    let d: Retained<AppDelegate> = unsafe { msg_send![AppDelegate::alloc(mtm), init] };
    a.setDelegate(Some(ProtocolObject::from_ref(&*d)));
    let _hold = d.retain();
    a.run();
}
