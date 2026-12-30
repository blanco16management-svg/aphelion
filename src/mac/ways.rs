//! Every profile's website data on the Mac, and the way it goes to the internet.
use super::{s, tor};
use crate::app;
use crate::lookup;
use crate::profile::{self, Profile, Route};
use crate::socks::Door;
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::NSObjectProtocol;
use objc2::{AllocAnyThread, MainThreadMarker, msg_send, sel};
use objc2_foundation::*;
use objc2_web_kit::*;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ptr::NonNull;
use std::rc::Rc;

struct Way { route: Route, door: Option<Door>, data: Option<Retained<WKWebsiteDataStore>> }
impl Way {
    fn new(route: Route, data: Option<Retained<WKWebsiteDataStore>>) -> Way {
        let w = Way { route, door: open(route), data };
        if let Some(d) = w.data.as_ref().filter(|_| route != Route::Normal) { w.lead(d) }
        w
    }
    /// Without a door nothing gets out at all; the network you are on is never used instead.
    fn lead(&self, data: &WKWebsiteDataStore) { if self.route == Route::Normal { tor::free(data) } else { tor::lead(data, self.door.as_ref()) } }
}
fn open(r: Route) -> Option<Door> { match r { Route::Normal => None, Route::Lookups => lookup::door(), Route::Tor => crate::tor::door() } }

/// Private windows go the way of Everyday, through a door of their own, unless they use Tor.
pub const PRIVATE: u32 = u32::MAX;
#[derive(Clone, Copy, PartialEq, Default)]
enum Step { #[default] Calm, Gathering, Restoring }
#[derive(Default)]
pub struct Ways {
    all: RefCell<HashMap<u32, Way>>,
    step: Cell<Step>,
    again: Cell<bool>,
    /// Pages that have to wait: through Tor or not, and what to do then.
    held: RefCell<Vec<(bool, Box<dyn FnOnce()>)>>,
    /// Downloads that go on by themselves once the connections are new.
    pause: RefCell<Vec<u32>>,
}
fn ways<T>(f: impl FnOnce(&Ways) -> T) -> T { app::with(|a| f(&a.plat.ways)) }
fn mtm() -> MainThreadMarker { MainThreadMarker::new().expect("main thread") }

fn id_of(p: &Profile) -> Option<Retained<NSUUID>> { NSUUID::initWithUUIDString(NSUUID::alloc(), &s(&p.uuid()?)) }
fn data_of(p: &Profile) -> Retained<WKWebsiteDataStore> {
    // SAFETY: plain WebKit calls on the main thread.
    unsafe { match id_of(p) { Some(id) => WKWebsiteDataStore::dataStoreForIdentifier(&id, mtm()), None => WKWebsiteDataStore::defaultDataStore(mtm()) } }
}

/// A profile's website data, already on its way. Nothing uses it before this ran.
pub fn data(id: u32) -> (Retained<WKWebsiteDataStore>, Route) {
    let p = profile::get(id);
    changed(p.id);
    ways(|w| {
        let mut all = w.all.borrow_mut();
        let y = all.entry(p.id).or_insert_with(|| Way::new(p.route, Some(data_of(&p))));
        (y.data.clone().expect("a profile has data"), y.route)
    })
}
/// The same for a private window that doesn't use Tor itself.
pub fn private_route() -> Route {
    let r = profile::get(0).route;
    changed(0);
    ways(|w| w.all.borrow_mut().entry(PRIVATE).or_insert_with(|| Way::new(r, None)).route)
}
pub fn fresh_private(mtm: MainThreadMarker) -> Retained<WKWebsiteDataStore> {
    let d = unsafe { WKWebsiteDataStore::nonPersistentDataStore(mtm) };
    private_route();
    ways(|w| if let Some(y) = w.all.borrow().get(&PRIVATE).filter(|y| y.route != Route::Normal) { y.lead(&d) });
    d
}
/// The name a profile has where it goes in. Another one every time its way changes.
pub fn who(id: u32) -> String { ways(|w| w.all.borrow().get(&id).and_then(|y| y.door.as_ref()).map(|d| d.name.clone())).unwrap_or_default() }
/// For Aphelion's own small downloads.
pub fn lead_session(id: u32, c: &NSURLSessionConfiguration) {
    data(id);
    ways(|w| if let Some(y) = w.all.borrow().get(&id).filter(|y| y.route != Route::Normal) { tor::lead(c, y.door.as_ref()) });
}

/// The way of Everyday, for a connection that isn't WebKit's.
pub fn road() -> crate::sync::wire::Road {
    use crate::sync::wire::Road;
    data(0);
    ways(|w| match w.all.borrow().get(&0) {
        Some(y) if y.route != Route::Normal => y.door.as_ref().map_or(Road::Shut, |d| Road::Door { port: d.port, who: Some((d.name.clone(), d.secret.clone())) }),
        _ => Road::Straight,
    })
}

/// The profile's route may be another one now. What was open the old way is cut, and nothing new starts there.
pub fn changed(id: u32) {
    let route = profile::get(id).route;
    let any = ways(|w| {
        let mut all = w.all.borrow_mut();
        let ids = if id == 0 { vec![0, PRIVATE] } else { vec![id] };
        let mut any = false;
        for i in ids {
            let Some(y) = all.get_mut(&i).filter(|y| y.route != route) else { continue };
            let data = y.data.take();
            // The old door closes here, and with it every connection through it.
            *y = Way { route, door: open(route), data };
            if let Some(d) = &y.data { y.lead(d) }
            if i == PRIVATE { for w in app::windows().iter().filter(|w| w.private && !w.tor.get()) { y.lead(&w.shell.data.borrow()) } }
            any = true;
        }
        any
    });
    // WebKit keeps using the connections it has open, and is slow to give up on the ones it was trying.
    if any { renew(id) }
}

/// Starts WebKit's network part over, so no connection from before is left. What only lived in its memory,
/// the logins of this session, is put back.
fn renew(id: u32) {
    match ways(|w| w.step.get()) { Step::Gathering => return, Step::Restoring => return ways(|w| w.again.set(true)), Step::Calm => {} }
    ways(|w| w.step.set(Step::Gathering));
    super::pause_downloads(id);
    let stores: Vec<_> = ways(|w| w.all.borrow().values().filter_map(|y| y.data.clone()).collect::<Vec<_>>()).into_iter().chain(app::windows().iter().filter(|w| w.private).map(|w| w.shell.data.borrow().clone())).collect();
    type Jar = (Retained<WKWebsiteDataStore>, Vec<Retained<NSHTTPCookie>>);
    let (jars, left): (Rc<RefCell<Vec<Jar>>>, _) = (Rc::default(), Rc::new(Cell::new(stores.len())));
    let go = { let jars = jars.clone(); Rc::new(Cell::new(Some(move || restart(jars.take())))) };
    for d in stores {
        let (jars, left, go, mine) = (jars.clone(), left.clone(), go.clone(), d.clone());
        let got = RcBlock::new(move |all: NonNull<NSArray<NSHTTPCookie>>| {
            jars.borrow_mut().push((mine.clone(), unsafe { all.as_ref() }.iter().collect()));
            left.set(left.get() - 1);
            if left.get() == 0 { if let Some(f) = go.take() { f() } }
        });
        unsafe { d.httpCookieStore().getAllCookies(&got) };
    }
    // A jar that never answers doesn't keep the old connections alive.
    super::later(2.0, move || if let Some(f) = go.take() { f() });
}
unsafe extern "C" { fn kill(pid: i32, signal: i32) -> i32; }
fn restart(jars: Vec<(Retained<WKWebsiteDataStore>, Vec<Retained<NSHTTPCookie>>)>) {
    ways(|w| w.step.set(Step::Restoring));
    let any = data_of(&Profile::everyday());
    // SAFETY: private WebKit calls, checked first. The process is WebKit's helper for this app only.
    unsafe {
        if !any.respondsToSelector(sel!(_terminateNetworkProcess)) || !any.respondsToSelector(sel!(_networkProcessIdentifier)) {
            // Pages stay on hold: better none than one that goes the old way.
            if let Some(w) = super::key_win() { w.shell.tell("Start Aphelion again", "The new connection is used once Aphelion has started again.") }
            return;
        }
        let pid: i32 = msg_send![&any, _networkProcessIdentifier];
        let _: () = msg_send![&any, _terminateNetworkProcess];
        // It would go on by itself for some seconds.
        if pid > 1 { kill(pid, 9); }
    }
    let normal = ways(|w| w.all.borrow().values().filter(|y| y.route == Route::Normal).filter_map(|y| y.data.clone()).collect::<Vec<_>>());
    let private = app::windows().into_iter().filter(|w| w.private && !w.tor.get() && ways(|x| x.all.borrow().get(&PRIVATE).is_some_and(|y| y.route == Route::Normal))).map(|w| w.shell.data.borrow().clone());
    for d in normal.into_iter().chain(private) { tor::clear(&d) }
    let left = Rc::new(Cell::new(1 + jars.iter().map(|j| j.1.len()).sum::<usize>()));
    let one = move || { left.set(left.get().saturating_sub(1)); if left.get() == 0 { calm() } };
    for (d, cookies) in jars {
        let jar = unsafe { d.httpCookieStore() };
        for c in cookies { let one = one.clone(); unsafe { jar.setCookie_completionHandler(&c, Some(&RcBlock::new(move || one()))) } }
    }
    one();
    super::later(3.0, || if ways(|w| w.step.get()) == Step::Restoring { calm() });
}
fn calm() {
    if ways(|w| w.step.get()) != Step::Restoring { return }
    ways(|w| w.step.set(Step::Calm));
    if ways(|w| w.again.take()) { return renew(PRIVATE) }
    release();
    for id in ways(|w| w.pause.take()) { super::go_on(id) }
}
pub fn go_on_later(id: u32) { ways(|w| w.pause.borrow_mut().push(id)) }

/// Runs `f` once nothing can go wrong: connections are the new ones, and a page through Tor has its extra rules.
pub fn when_calm(tor: bool, f: impl FnOnce() + 'static) {
    if ready(tor) { f() } else { ways(|w| w.held.borrow_mut().push((tor, Box::new(f)))) }
}
fn ready(tor: bool) -> bool { ways(|w| w.step.get()) == Step::Calm && (!tor || app::with(|a| a.plat.guard.borrow().is_some())) }
pub fn release() {
    let (go, wait): (Vec<_>, Vec<_>) = ways(|w| w.held.take()).into_iter().partition(|h| ready(h.0));
    ways(|w| w.held.borrow_mut().extend(wait));
    for (_, f) in go { f() }
}

// ── erasing ──

fn erase(d: &WKWebsiteDataStore) { unsafe { d.removeDataOfTypes_modifiedSince_completionHandler(&WKWebsiteDataStore::allWebsiteDataTypes(mtm()), &NSDate::distantPast(), &super::shell::nothing()) } }
pub fn wipe() { for p in profile::all() { erase(&data(p.id).0) } }

/// The profile is gone: so is everything websites kept in it. Written down first, so it also happens when Aphelion is
/// closed before it could.
pub fn drop_profile(p: &Profile) {
    if p.uuid().is_none() { return }
    if let Some(d) = ways(|w| w.all.borrow_mut().remove(&p.id)).and_then(|y| y.data) { erase(&d) }
    app::with(|a| a.store.borrow().drop_later(&p.key).ok());
    remove(p.clone(), 0);
}
/// WebKit refuses while anything still uses it.
fn remove(p: Profile, tries: u32) {
    let Some(id) = id_of(&p) else { return };
    let done = RcBlock::new(move |e: *mut NSError| {
        if e.is_null() { return app::with(|a| a.store.borrow().dropped(&p.key).ok()).unwrap_or(()) }
        let p = p.clone();
        if tries < 40 { super::later(0.25 + tries as f64 * 0.1, move || remove(p, tries + 1)) }
    });
    unsafe { WKWebsiteDataStore::removeDataStoreForIdentifier_completionHandler(&id, &done, mtm()) };
}
/// What was still in use when Aphelion closed.
pub fn finish_drops() {
    let (left, there) = (app::with(|a| a.store.borrow().to_drop()), profile::all());
    for key in left.into_iter().filter(|k| there.iter().all(|p| p.key != *k)) { remove(Profile { key, id: u32::MAX, ..Profile::everyday() }, 0) }
}
