//! Every profile's website data on Windows, and the way it goes to the internet. Each one has a folder and an engine
//! process of its own, because WebView2 only learns its way out when it starts.
use super::web::{Env, View};
use super::{later, on_main};
use crate::app;
use crate::lookup;
use crate::profile::{self, Profile, Route};
use crate::socks::Door;
use crate::win::Win;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

thread_local!(static ALL: RefCell<HashMap<u32, Rc<Env>>> = RefCell::default());

fn folder(p: &Profile) -> PathBuf { let base = crate::store::data_dir(); if p.uuid().is_some() { base.join("profiles").join(&p.key) } else { base.join("web") } }
fn open(r: Route) -> Option<Door> { match r { Route::Normal => None, Route::Lookups => lookup::door(), Route::Tor => crate::tor::door() } }

/// A profile's engine, already on its way. Nothing uses it before this ran.
pub fn env(id: u32) -> Rc<Env> {
    let p = profile::get(id);
    changed(p.id);
    if let Some(e) = ALL.with(|a| a.borrow().get(&p.id).cloned()) { return e }
    let e = Env::new(folder(&p), false, p.route, open(p.route));
    ALL.with(|a| a.borrow_mut().insert(p.id, e.clone()));
    e
}
/// An empty one for a private window. It goes the way of Everyday, through a door of its own, unless it uses Tor.
pub fn private(tor: bool) -> Rc<Env> {
    let r = if tor { Route::Tor } else { profile::get(0).route };
    Env::new(crate::store::data_dir().join("private").join(crate::tor::token()), true, r, open(r))
}

/// The profile's route may be another one now. What was open the old way is cut, and nothing new starts there.
pub fn changed(id: u32) {
    let route = profile::get(id).route;
    let old = ALL.with(|a| { let mut a = a.borrow_mut(); if a.get(&id).is_some_and(|e| e.route != route) { a.remove(&id) } else { None } });
    if let Some(e) = old { super::web::no_spare(None); end(&e) }
    if id != 0 { return }
    // An engine can't change its way, so a private window starts over empty.
    for w in app::windows().into_iter().filter(|w| w.private && !w.tor.get()) {
        let old = w.shell.env.borrow().clone();
        if let Some(e) = old.filter(|e| e.route != route) { end(&e); *w.shell.env.borrow_mut() = Some(private(false)) }
    }
}
/// Its door closes, and with it every connection through it. What it was still downloading stops.
fn end(e: &Rc<Env>) { super::stop_downloads(|v| v.runs_in(e)); e.cut() }

/// The engine behind this page stopped by itself. A new one starts, and its pages load again.
pub fn revive(w: &Rc<Win>, v: &View) {
    if w.private {
        if w.shell.env.borrow().as_ref().is_some_and(|e| v.runs_in(e)) && w.shell.fresh_data(w.tor.get()).is_ok() { w.reopen() }
        return;
    }
    super::web::no_spare(None);
    // The other pages of the same engine say so as well. Only the first one counts.
    let Some(id) = ALL.with(|a| { let mut a = a.borrow_mut(); let id = a.iter().find(|x| v.runs_in(x.1)).map(|x| *x.0)?; a.remove(&id); Some(id) }) else { return };
    for w in app::windows().into_iter().filter(|w| !w.private) { w.profile_changed(id) }
}

/// Cookies and everything else websites kept, in every profile. The engine does it, so one starts where none runs.
pub fn wipe(w: &Rc<Win>) {
    if w.private { if let Some(v) = w.web() { v.wipe(|| {}) } }
    for p in profile::all() {
        let open = app::windows().into_iter().filter(|w| !w.private).find_map(|w| w.tabs.borrow().iter().filter(|t| t.profile.get() == p.id).find_map(|t| t.view.borrow().clone()));
        if let Some(v) = open { v.wipe(|| {}); continue }
        let v = View::unseen(&w.shell, p.id);
        let (w, me) = (w.clone(), v.clone());
        v.wipe(move || later(0.0, move || me.close(&w.shell)));
    }
}

/// The profile is gone: so is everything websites kept in it. Written down first, so it also happens when Aphelion is
/// closed before it could.
pub fn drop_profile(p: &Profile) {
    if p.uuid().is_none() { return }
    if let Some(e) = ALL.with(|a| a.borrow_mut().remove(&p.id)) { end(&e) }
    app::with(|a| a.store.borrow().drop_later(&p.key).ok());
    remove(p.clone());
}
/// Windows refuses while the engine still uses the folder.
fn remove(p: Profile) {
    if p.uuid().is_none() { return }
    let dir = folder(&p);
    std::thread::spawn(move || {
        super::erase(&dir, 80);
        if !dir.exists() { on_main(move || { app::with(|a| a.store.borrow().dropped(&p.key).ok()); }) }
    });
}
/// What was still in use when Aphelion closed.
pub fn finish_drops() {
    let (left, there) = (app::with(|a| a.store.borrow().to_drop()), profile::all());
    for key in left.into_iter().filter(|k| there.iter().all(|p| p.key != *k)) { remove(Profile { key, id: u32::MAX, ..Profile::everyday() }) }
}
/// Aphelion closes.
pub fn close() { ALL.with(|a| a.take()); }
