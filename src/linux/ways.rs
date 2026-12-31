//! Every profile's website data on Linux, and the way it goes to the internet. WebKitGTK can be led another way while it runs, and
//! gives up what it had open.
use super::{later, on_main};
use crate::app;
use crate::lookup;
use crate::profile::{self, Profile, Route};
use crate::socks::Door;
use crate::sync::wire::Road;
use crate::win::Win;
use gtk4::{gio, glib};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use webkit6::{NetworkProxyMode, NetworkProxySettings, NetworkSession, WebsiteDataTypes};

struct Way { route: Route, door: Option<Door>, data: Option<NetworkSession> }
impl Way {
    fn new(route: Route, data: Option<NetworkSession>) -> Way {
        let w = Way { route, door: open(route), data };
        if let Some(d) = &w.data { w.lead(d) }
        w
    }
    /// Without a door nothing gets out at all; the network you are on is never used instead.
    fn lead(&self, data: &NetworkSession) { if self.route == Route::Normal { free(data) } else { lead(data, self.door.as_ref().map(|d| (d.port, &*d.name, &*d.secret))) } }
}
fn open(r: Route) -> Option<Door> { match r { Route::Normal => None, Route::Lookups => lookup::door(), Route::Tor => crate::tor::door() } }

/// Private windows go the way of Everyday, through a door of their own, unless they use Tor.
pub const PRIVATE: u32 = u32::MAX;
#[derive(Default)]
pub struct Ways {
    all: RefCell<HashMap<u32, Way>>,
    /// Pages through Tor that wait until its guard is in.
    held: RefCell<Vec<Box<dyn FnOnce()>>>,
}
fn ways<T>(f: impl FnOnce(&Ways) -> T) -> T { app::with(|a| f(&a.plat.ways)) }

fn free(data: &NetworkSession) { data.set_proxy_settings(NetworkProxyMode::Default, None) }
/// Everything goes to that door, names as well. None: to a place where nobody answers.
fn lead(data: &NetworkSession, to: Option<(u16, &str, &str)>) {
    let at = to.map_or("socks5://127.0.0.1:9".into(), |(port, name, secret)| address("socks5", port, name, secret));
    // Without exceptions. Even what lies on this computer goes there, and is turned away.
    data.set_proxy_settings(NetworkProxyMode::Custom, Some(&NetworkProxySettings::new(Some(&at), &[])));
}
fn address(kind: &str, port: u16, name: &str, secret: &str) -> String { if name.is_empty() { format!("{kind}://127.0.0.1:{port}") } else { format!("{kind}://{name}:{secret}@127.0.0.1:{port}") } }

fn folder(p: &Profile) -> PathBuf { let base = crate::store::data_dir(); if p.uuid().is_some() { base.join("profiles").join(&p.key) } else { base.join("web") } }
fn text(p: PathBuf) -> String { p.to_string_lossy().into_owned() }
fn data_of(p: &Profile) -> NetworkSession {
    let dir = folder(p);
    let s = NetworkSession::new(Some(&text(dir.join("data"))), Some(&text(dir.join("cache"))));
    if let Some(c) = s.cookie_manager() { c.set_persistent_storage(&text(dir.join("cookies.db")), webkit6::CookiePersistentStorage::Sqlite) }
    settled(s)
}
/// The same for all of them.
fn settled(s: NetworkSession) -> NetworkSession {
    s.set_itp_enabled(true);
    // Aphelion asks before it keeps a password.
    s.set_persistent_credential_storage_enabled(false);
    s.set_tls_errors_policy(webkit6::TLSErrorsPolicy::Fail);
    super::web::hear_downloads(&s);
    s
}

/// A profile's website data, already on its way. Nothing uses it before this ran.
pub fn data(id: u32) -> (NetworkSession, Route) {
    let p = profile::get(id);
    changed(p.id);
    if let Some(got) = ways(|w| w.all.borrow().get(&p.id).and_then(|y| Some((y.data.clone()?, y.route)))) { return got }
    // Made outside of the list: it listens for downloads, and that looks in there.
    let y = Way::new(p.route, Some(data_of(&p)));
    let got = (y.data.clone().expect("a profile has data"), y.route);
    ways(|w| w.all.borrow_mut().insert(p.id, y));
    got
}
/// The name a profile has where it goes in. Another one every time its way changes.
pub fn who(id: u32) -> String { ways(|w| w.all.borrow().get(&id).and_then(|y| y.door.as_ref()).map(|d| d.name.clone())).unwrap_or_default() }
/// The way of a private window that doesn't use Tor itself.
pub fn private_route() -> Route {
    let r = profile::get(0).route;
    changed(0);
    ways(|w| w.all.borrow_mut().entry(PRIVATE).or_insert_with(|| Way::new(r, None)).route)
}
/// An empty one for a private window, and the name it has in Tor when it uses that. It is kept in memory only. None: Tor didn't start.
pub fn private(tor: bool) -> Option<(NetworkSession, String)> {
    let (s, mut name) = (settled(NetworkSession::new_ephemeral()), String::new());
    if tor {
        let to = crate::tor::proxy()?;
        // Each of these gets ways through Tor of its own.
        name = crate::tor::token();
        lead(&s, Some((to.port, &name, &to.secret)));
    } else {
        private_route();
        ways(|w| if let Some(y) = w.all.borrow().get(&PRIVATE) { y.lead(&s) });
    }
    Some((s, name))
}
/// Where nobody answers: Tor didn't start, and no other way is taken instead.
pub fn nowhere() -> NetworkSession { let s = settled(NetworkSession::new_ephemeral()); lead(&s, None); s }
/// For Aphelion's own small downloads. An error: that way is shut, and no other is taken.
pub fn proxy(id: u32) -> Result<Option<ureq::Proxy>, ()> {
    match road_of(id) {
        Road::Straight => Ok(None),
        Road::Shut => Err(()),
        // The name goes through the door as well, so nobody else is asked for it.
        Road::Door { port, who } => { let (n, s) = who.unwrap_or_default(); ureq::Proxy::new(&address("socks5h", port, &n, &s)).map(Some).map_err(|_| ()) }
    }
}
/// The way of Everyday, for a connection that isn't WebKit's.
pub fn road() -> Road { road_of(0) }
fn road_of(id: u32) -> Road {
    let id = profile::get(id).id;
    data(id);
    ways(|w| match w.all.borrow().get(&id) {
        Some(y) if y.route != Route::Normal => y.door.as_ref().map_or(Road::Shut, |d| Road::Door { port: d.port, who: Some((d.name.clone(), d.secret.clone())) }),
        _ => Road::Straight,
    })
}

/// The profile's route may be another one now. What was open the old way is cut, and nothing new starts there.
pub fn changed(id: u32) {
    let route = profile::get(id).route;
    let old: Vec<u32> = ways(|w| { let all = w.all.borrow(); if id == 0 { vec![0, PRIVATE] } else { vec![id] }.into_iter().filter(|i| all.get(i).is_some_and(|y| y.route != route)).collect() });
    if old.is_empty() { return }
    super::stop_downloads_of(id);
    for i in old {
        let data = ways(|w| w.all.borrow_mut().get_mut(&i).and_then(|y| y.data.take()));
        // The old door closes here, and with it every connection through it.
        let new = Way::new(route, data);
        if i == PRIVATE { for w in app::windows().iter().filter(|w| w.private && !w.tor.get()) { if let Some(d) = w.shell.data.borrow().as_ref() { new.lead(d) } } }
        ways(|w| w.all.borrow_mut().insert(i, new));
    }
}

/// A page through Tor waits until its guard is in. Everything else goes right away.
pub fn when_calm(tor: bool, f: impl FnOnce() + 'static) {
    if !tor || super::rules::guarded() { return f() }
    ways(|w| w.held.borrow_mut().push(Box::new(f)))
}
/// The guard is in.
pub fn release() { for f in ways(|w| w.held.take()) { f() } }

/// Cookies and everything else websites kept, in every profile.
pub fn wipe(w: &Rc<Win>) {
    if let Some(d) = w.shell.data.borrow().as_ref() { empty(d) }
    for p in profile::all() { empty(&data(p.id).0) }
}
fn empty(d: &NetworkSession) { if let Some(m) = d.website_data_manager() { m.clear(WebsiteDataTypes::all(), glib::TimeSpan(0), gio::Cancellable::NONE, |_| {}) } }

/// The profile is gone: so is everything websites kept in it. Written down first, so it also happens when Aphelion is
/// closed before it could.
pub fn drop_profile(p: &Profile) {
    if p.uuid().is_none() { return }
    super::stop_downloads_of(p.id);
    if let Some(d) = ways(|w| w.all.borrow_mut().remove(&p.id)).and_then(|y| y.data) { empty(&d) }
    app::with(|a| a.store.borrow().drop_later(&p.key).ok());
    let p = p.clone();
    // The engine writes for a moment after its last page.
    later(3.0, move || remove(p));
}
fn remove(p: Profile) {
    if p.uuid().is_none() { return }
    let dir = folder(&p);
    std::thread::spawn(move || {
        super::erase(&dir, 40);
        if !dir.exists() { on_main(move || { app::with(|a| a.store.borrow().dropped(&p.key).ok()); }) }
    });
}
/// What was still in use when Aphelion closed.
pub fn finish_drops() {
    let (left, there) = (app::with(|a| a.store.borrow().to_drop()), profile::all());
    for key in left.into_iter().filter(|k| there.iter().all(|p| p.key != *k)) { remove(Profile { key, id: u32::MAX, ..Profile::everyday() }) }
}
/// Aphelion closes.
pub fn close() { ways(|w| w.all.take()); }
