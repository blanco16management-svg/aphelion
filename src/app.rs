//! App-wide state shared by both systems: storage, windows, session, commands, downloads, settings.
use crate::net::FIX_MAX;
use crate::plat::{self, View};
use crate::profile::{self, Profile, Route};
use crate::sound::{self, Sound};
use crate::store::{Store, data_dir, now};
use crate::ui::{self, Hit, State};
use crate::win::{HOME, JOURNEY, Shut, Tab, WELCOME, Win};
use crate::{block, ext, kit, pages, vault};
use serde_json::{Value, json};
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::Instant;

#[derive(Clone)]
pub struct Download {
    pub id: u32,
    pub path: String,
    pub url: String,
    pub private: bool,
    pub state: State,
    /// Bytes so far, and in all when the site says (0 until then).
    got: f64,
    all: f64,
    speed: f64,
    timed: (Instant, f64),
    why: String,
    seen: bool,
    /// Being erased: once it has stopped, nothing of it stays.
    erase: bool,
}

pub struct App {
    pub store: RefCell<Store>,
    pub wins: RefCell<Vec<Rc<Win>>>,
    pub plat: plat::State,
    pub downloads: RefCell<Vec<Download>>,
    /// Block lists are in place; until then web pages wait here.
    ready: Cell<bool>,
    waiting: RefCell<Vec<Box<dyn FnOnce()>>>,
    hosts: OnceCell<HashSet<String>>,
    /// The script with the small fixes for single sites.
    fixes: RefCell<String>,
    saving: Cell<bool>,
    /// Sites a private window let through (or not), which is forgotten with it.
    loose: RefCell<HashMap<String, bool>>,
    /// Sites without a secure connection that may open anyway until Aphelion closes. True: in private windows.
    /// Sites that may open without a secure connection: from a private window or not, through Tor or not, and which.
    plain: RefCell<HashSet<(bool, Option<String>, String)>>,
    /// Closed tabs and windows, for "Reopen Closed Tab". Only what was open in normal windows.
    pub shut: RefCell<Vec<Shut>>,
    /// The clipboard's number when you came to a private window, and the one it had after you copied something there.
    clip: Cell<(i64, Option<i64>)>,
    pub quitting: Cell<bool>,
}

thread_local!(static APP: OnceCell<App> = const { OnceCell::new() });

pub fn with<R>(f: impl FnOnce(&App) -> R) -> R {
    APP.with(|a| f(a.get().expect("app started")))
}
/// Tests of the pages have none.
pub fn there() -> bool { APP.with(|a| a.get().is_some()) }
pub fn next_id() -> u32 {
    static N: AtomicU32 = AtomicU32::new(1);
    N.fetch_add(1, Ordering::Relaxed)
}
pub fn tick() -> u64 {
    static N: AtomicU64 = AtomicU64::new(1);
    N.fetch_add(1, Ordering::Relaxed)
}
pub fn pref(k: &str) -> String { with(|a| a.store.borrow().pref(k)) }
pub fn pref_on(k: &str) -> bool { pref(k) == "1" }
pub fn accent() -> ui::Rgb { ui::accent(&pref("accent")) }
pub fn is_right(s: &Store) -> bool { s.pref("dock") == "right" }
pub fn windows() -> Vec<Rc<Win>> { with(|a| a.wins.borrow().clone()) }

/// Opens the database and gets everything ready to make windows.
pub fn begin() {
    let dir = data_dir();
    if let Err(e) = std::fs::create_dir_all(&dir) { eprintln!("aphelion: data folder: {e}") }
    let (store, found) = Store::start(&dir, crate::crash::begin(&dir));
    FOUND.set(found);
    ui::set_beside(store.pref("tabs_at") == "side");
    if store.on("quit_clear") { store.clear_history().ok(); }
    if let Some(d) = keeps(&store) { store.tidy(d).ok(); }
    store.year_begins();
    APP.with(|a| a.set(App { store: RefCell::new(store), wins: RefCell::default(), plat: plat::State::default(), downloads: RefCell::default(), ready: Cell::new(false), waiting: RefCell::default(), hosts: OnceCell::new(), fixes: RefCell::default(), saving: Cell::new(false), loose: RefCell::default(), plain: RefCell::default(), shut: RefCell::default(), clip: Cell::default(), quitting: Cell::new(false) }).ok());
}
thread_local!(static FOUND: Cell<crate::store::Found> = const { Cell::new(crate::store::Found::Well) });
/// What was wrong with the database is said once, in the corner of the first window.
fn say_found() {
    use crate::store::Found;
    let (title, sub) = match FOUND.replace(Found::Well) {
        Found::Well => return,
        Found::Repaired => ("Aphelion repaired its data", "The file with your history, bookmarks and settings was damaged. What could still be read is back, and some of it may be missing."),
        Found::Shut => ("Nothing can be saved right now", "Aphelion can’t use its data folder. Make sure the disk isn’t full, then open Aphelion again."),
    };
    if let Some(w) = windows().into_iter().find(|w| !w.private) { w.ask(crate::win::Ask { page: false, bar: None, title: title.into(), sub: sub.into(), acts: vec![("OK", Box::new(|_| {}))], tab: None, skip: None }) }
}
/// The first windows, and the timers that run as long as Aphelion does.
pub fn started() {
    // What words mean is read beside everything else, so the first tab doesn't wait for it.
    plat::beside(crate::sense::warm, |_| {});
    ext::start();
    crate::keys::start();
    if windows().is_empty() {
        // After an update the tabs come back, whatever the setting says. The same when Aphelion didn't get to end.
        let again = with(|a| { let s = a.store.borrow(); let y = s.get("resume").is_some_and(|r| r == "1"); if y { s.set("resume", "0").ok(); } y }) || crate::crash::bad();
        if new_here() { crate::update::news(); window(false).new_tab(WELCOME, true); } else {
            if !restore(again || pref("start") == "tabs") { fresh() }
            if let Some(p) = crate::update::news() && let Some(w) = windows().into_iter().find(|w| !w.private) { w.page(p) } else { crate::newyear::at_start() }
        }
    }
    crate::crash::started();
    plat::later(1.5, say_found);
    // The tabs from the last time come back in silence.
    plat::later(1.0, sound::wake);
    // Never leave someone staring at an empty page if a list can't be read.
    plat::later(10.0, ready);
    // What Settings shows about this computer is known before it opens.
    plat::later(1.5, || { crate::store::look_for_browsers(); plat::look_at_locks() });
    lists_turn(15.0);
    // Counting what was stopped needs a table of every ad company, which takes a moment to read.
    plat::later(0.8, || plat::beside(block::hosts, |h| with(|a| { a.hosts.set(h).ok(); })));
    crate::update::started();
    crate::chat::started();
    crate::sync::started();
    crate::me::started();
    minute();
    kit::wait();
    watch_idle();
    watch_music();
}
/// Nobody has used Aphelion on this computer before. True once.
fn new_here() -> bool {
    let new = with(|a| { let s = a.store.borrow(); let new = s.get("welcomed").is_none() && s.get("session").is_none(); s.set("welcomed", "1").ok(); new });
    // Test builds start empty every time.
    new && (!cfg!(feature = "drive") || std::env::var_os("APHELION_WELCOME").is_some())
}
/// How many days the history stays. None: until you delete it.
fn keeps(s: &Store) -> Option<i64> { s.pref("keep").parse().ok().filter(|d| *d > 0) }
/// Older history goes by itself, also while Aphelion stays open for days.
fn tidy() {
    thread_local!(static SHRUNK: Cell<i64> = const { Cell::new(0) });
    let some = with(|a| { let s = a.store.borrow(); keeps(&s).is_some_and(|d| s.tidy(d).unwrap_or(false)) });
    // The file gets smaller once a day at most, and only while nobody is doing anything: that writes all of it again.
    if some && (now() - SHRUNK.get()).abs() > 86400 { SHRUNK.set(now()); when_calm(|| with(|a| { a.store.borrow().shrink().ok(); })) }
}
fn minute() {
    plat::later(60.0, || {
        tidy();
        crate::sync::nudge();
        // Focus shows how much is left.
        if kit::left().is_some() { for w in windows() { if w.kit.get() { w.show(crate::win::Float::Kit) } } }
        let m = pref("sleep").parse().unwrap_or(10);
        // When the computer runs short of memory, tabs sleep sooner.
        let m = if m > 0 && plat::cramped() { m.min(2) } else { m };
        if m > 0 { for w in windows() { w.sleep_old(m) } }
        minute();
    });
}

/// Music plays and nobody has touched the computer for a while: the journey begins, if you chose that. Not over a video you are watching.
fn watch_music() {
    plat::later(10.0, || {
        watch_music();
        crate::wrapped::heard();
        let m: f64 = pref("journey").parse().unwrap_or(0.0);
        if m <= 0.0 || plat::idle() < m * 60.0 || plat::away() { return }
        let (Some(w), Some((_, t))) = (plat::front_win(), now_playing(false)) else { return };
        let watching = w.current().is_some_and(|c| c.id == t.id && c.video.get());
        if !w.private && !w.locked.get() && !w.on_journey() && !watching && !w.shell.bare() && t.loud() && !t.muted.get() { w.journey(true) }
    });
}

/// Nobody has touched the computer for a while: private windows lock, unless something is playing in one.
fn watch_idle() {
    plat::later(15.0, || {
        let m: f64 = pref("lock_idle").parse().unwrap_or(0.0);
        let open: Vec<Rc<Win>> = windows().into_iter().filter(|w| w.private && !w.locked.get()).collect();
        if m > 0.0 && !open.is_empty() && plat::idle() >= m * 60.0 {
            for w in open { if !w.tabs.borrow().iter().any(|t| t.loud()) { w.lock_now(); } }
        }
        watch_idle();
    });
}

/// The screen went dark, or someone locked the computer.
pub fn away() { plat::ext::locked(); if pref_on("lock") || pref("lock_idle") != "0" { for w in windows() { w.lock_now(); } } }

// ── blocking ──

/// Nobody would notice if Aphelion stood still for a blink: nobody is typing or scrolling, nothing plays, and no page of its own that moves is in front.
fn calm() -> bool {
    let still = |t: &crate::win::Tab| {
        let u = t.url.borrow();
        !(*u == WELCOME || u.starts_with(crate::update::PAGE) || ["handle", "speed", "journey", "try", "example", "newyear", "voidillion"].iter().any(|p| u.strip_prefix("aphelion://").is_some_and(|u| u.starts_with(p))) || t.loud())
    };
    // Tests don't wait for a pause in somebody else's typing.
    (cfg!(feature = "drive") || plat::idle() >= 4.0) && windows().iter().all(|w| w.current().is_none_or(|t| still(&t)))
}
/// For work that WebKit or Windows only does on the thread that also moves everything. After ten minutes without a pause it happens anyway.
pub fn when_calm(f: impl FnOnce() + 'static) { calm_or_later(60, f) }
fn calm_or_later(left: u32, f: impl FnOnce() + 'static) {
    if left == 0 || calm() { f() } else { plat::later(10.0, move || calm_or_later(left - 1, f)) }
}
pub fn count(failed: &str, tor: bool) {
    with(|a| {
        let hosts = a.hosts.get_or_init(block::hosts);
        let n = failed.split(' ').filter(|h| block::is_blocked(hosts, h)).count();
        if n > 0 { let s = a.store.borrow(); s.count_blocked(pages::today(), n as i64).ok(); if !tor { s.tally("blocked", "", n as i64) } }
    });
}
/// Web pages wait for the block lists, so nothing slips through in the first moment after launch.
pub fn when_ready(url: &str, f: impl FnOnce() + 'static) {
    if crate::ext::is_page(url) { return plat::ext::when_there(f) }
    if !url.starts_with("http") || with(|a| a.ready.get()) { return f() }
    with(|a| a.waiting.borrow_mut().push(Box::new(f)));
}
#[cfg(feature = "drive")]
pub fn is_ready() -> bool { with(|a| a.ready.get()) }
pub fn ready() {
    with(|a| a.ready.set(true));
    for f in with(|a| a.waiting.take()) { f() }
}
/// Hourly, a look at whether a day is over. Aphelion may stay open for weeks.
fn lists_turn(wait: f64) { plat::later(wait, || { when_calm(update_lists); lists_turn(3600.0) }) }
/// Each of them once a day, straight from its own site. One that didn't come is asked for again an hour later. The others used to speak for it,
/// and then YouTube's newest tricks were a day late, or never came at all.
pub fn update_lists() {
    let all: Vec<_> = block::sources().into_iter().filter(|l| block::due(l.0, now())).collect();
    let left = Rc::new(Cell::new((all.len(), false)));
    for (name, url) in all {
        let left = left.clone();
        plat::fetch(url, move |d| {
            plat::beside(move || d.is_some_and(|d| block::keep(name, &d)), move |kept| {
                if !kept || cfg!(feature = "drive") { eprintln!("aphelion: list {name} updated: {kept}") }
                let (n, any) = left.get();
                left.set((n - 1, any || kept));
                if n == 1 && (any || kept) { when_calm(plat::lists_changed) }
            });
        });
    }
}
/// The newest ones right now, because someone asked for them. True: they are in use.
pub fn renew_lists(done: impl FnOnce(bool) + 'static) {
    let all = block::sources();
    let (left, done) = (Rc::new(Cell::new((all.len(), 0))), Rc::new(Cell::new(Some(done))));
    for (name, url) in all {
        let (left, done) = (left.clone(), done.clone());
        plat::fetch(url, move |d| plat::beside(move || d.is_some_and(|d| block::keep(name, &d)), move |kept| {
            let (n, got) = left.get();
            left.set((n - 1, got + kept as usize));
            if n > 1 { return }
            let Some(done) = done.take() else { return };
            if got + kept as usize == 0 { return done(false) }
            plat::lists_changed();
            // The system needs a moment to read them.
            plat::later(if cfg!(feature = "drive") { 0.4 } else { 4.0 }, move || done(true));
        }));
    }
}
/// YouTube shows its wall for people who block ads, or an ad all the same, so the lists here may be older than its newest trick. Gets the newest ones and loads
/// the page again, once in three hours: when they don't help either, trying again and again wouldn't.
pub fn walled(v: &View) {
    let (t, last) = (now(), with(|a| a.store.borrow().get("lists_wall")).and_then(|t| t.parse::<i64>().ok()));
    if last.is_some_and(|o| (0..3 * 3600).contains(&(t - o))) { return }
    with(|a| a.store.borrow().set("lists_wall", &t.to_string()).ok());
    let (v, url) = (v.clone(), v.url());
    // Only if you are still there.
    renew_lists(move |ok| if ok && v.url() == url { v.reload() });
}
/// The lists are read: here are their small fixes for sites.
pub fn got_fixes(js: String) {
    let new = with(|a| a.fixes.replace(js.clone()) != js);
    if new { scripts_changed() }
}
/// The same, without the sites where blocking is off or "Fix this page" went far enough. What you chose in a private window only counts in those.
pub fn fixes_js(private: bool) -> String {
    with(|a| {
        let s = a.store.borrow();
        if !s.on("shield") { return String::new() }
        let mut not = block::bare(s.fixes().unwrap_or_default(), s.open_sites().unwrap_or_default());
        if private { for (h, open) in a.loose.borrow().iter() { if *open { not.push(h.clone()) } else { not.retain(|n| n != h) } } }
        a.fixes.borrow().replace("%NOT%", &pages::sites(&not))
    })
}
/// Ads and trackers get through on this site.
pub fn site_open(host: &str, private: bool) -> bool {
    let host = host.trim_start_matches("www.");
    crate::net::signs_in(host) || with(|a| { let s = a.store.borrow(); !s.on("shield") || a.loose.borrow().get(host).copied().filter(|_| private).unwrap_or_else(|| s.is_open(host) || s.fix(host) >= FIX_MAX) })
}
/// The site panel's switch.
pub fn toggle_shield(w: &Win) {
    let Some(t) = w.current().filter(|t| !t.host().is_empty()) else { return };
    let (host, open) = (t.host(), site_open(&t.host(), w.private));
    with(|a| {
        if w.private { a.loose.borrow_mut().insert(host, !open); return }
        let s = a.store.borrow();
        // "Fix this page" may be what let them in.
        if open && s.fix(&host) >= FIX_MAX { s.set_fix(&host, 0).ok(); }
        s.set_open(&host, !open).ok();
    });
    w.motion.pop(&crate::ui::Hit::Shield);
    sound::play(if open { Sound::Tick } else { Sound::Tock });
    scripts_changed();
    // The engine may say the new address before `load` is back, and then nobody may be reading the old one.
    let url = t.url.borrow().clone();
    if let Some(v) = w.web() { v.load(&url) }
    w.shell.redraw();
}
/// Aphelion leaves this site's pages exactly as they are: you asked for it, or it is where you sign in.
#[cfg(windows)]
pub fn hands_off(host: &str, private: bool) -> bool { crate::net::signs_in(host) || fix(host, private) > 0 }
/// What is left of ads isn't hidden there any more.
pub fn shows_ads(host: &str, private: bool) -> bool { crate::net::signs_in(host) || fix(host, private) >= block::until(host) }
/// Ads are stopped there: nobody turned that off, for the site or everywhere.
pub fn blocks(host: &str, private: bool) -> bool { with(|a| a.store.borrow().on("shield")) && !site_open(host, private) && !shows_ads(host, private) }
/// How far "Fix this page" went on a site.
pub fn fix(host: &str, private: bool) -> u8 { with(|a| if private && a.loose.borrow().get(host) == Some(&true) { FIX_MAX } else { a.store.borrow().fix(host) }) }
pub fn set_fix(private: bool, host: &str, level: u8) {
    with(|a| {
        if !private { a.store.borrow().set_fix(host, level).ok(); } else if level == 0 { a.loose.borrow_mut().remove(host); } else { a.loose.borrow_mut().insert(host.into(), true); }
    });
    scripts_changed();
}

// ── session ──

pub fn save_soon() {
    crate::sync::nudge();
    if with(|a| a.saving.replace(true)) { return }
    plat::later(1.0, || { with(|a| a.saving.set(false)); save() });
}
pub fn save() {
    took!("save");
    with(|a| {
        let wins: Vec<Value> = a.wins.borrow().iter().filter(|w| !w.private).map(|w| {
            let tabs: Vec<Value> = w.tabs.borrow().iter().filter(|t| *t.url.borrow() != JOURNEY).map(|t| json!({"u": *t.url.borrow(), "t": *t.title.borrow(), "g": *t.group.borrow(), "f": *t.fixed.borrow(), "p": t.pinned.get(), "o": t.profile.get(), "s": t.space.get(), "v": t.fav.get()})).collect();
            json!({"tabs": tabs, "space": w.space.get(), "folded": *w.folded.borrow(), "at": w.tabs.borrow().iter().position(|t| t.id == w.active.get())})
        }).collect();
        // Closing the last window keeps its tabs for next time.
        if wins.iter().any(|w| w["tabs"].as_array().is_some_and(|t| !t.is_empty())) {
            a.store.borrow().set("session", &Value::from(wins).to_string()).ok();
        }
    });
    let all: Vec<(Rc<Win>, Rc<Tab>)> = windows().into_iter().filter(|w| !w.private).flat_map(|w| { let t = w.tabs.borrow().clone(); t.into_iter().map(move |t| (w.clone(), t)) }).collect();
    crate::wrapped::tabs(&all.iter().map(|(w, t)| (&**w, &**t)).collect::<Vec<_>>());
}
/// Aphelion is about to end.
pub fn leaving() {
    crate::crash::ended();
    crate::sync::leaving();
    // Questions nobody answered are over now, while everything they need is still there.
    for w in windows() { w.drop_asks() }
    save();
    for w in windows() { left(&w) }
    if let Some(n) = with(|a| a.clip.get().1).filter(|_| pref_on("private_clip")) { if plat::clip() == n { plat::empty_clip() } }
}
/// Everything from last time, or only the pinned tabs and a new one beside them.
fn restore(all: bool) -> bool {
    let Some(v) = with(|a| a.store.borrow().get("session")).and_then(|s| serde_json::from_str::<Value>(&s).ok()) else { return false };
    let mut any = false;
    for w in v.as_array().into_iter().flatten() {
        let mut tabs = w["tabs"].as_array().cloned().unwrap_or_default();
        if !all { tabs.retain(|t| t["p"] == true) }
        if tabs.is_empty() { continue }
        let win = window(false);
        // A space that is gone: its tabs are in the first.
        let space = |v: &Value| v.as_u64().and_then(|s| crate::spaces::get(s as u32)).map_or_else(crate::spaces::first, |s| s.id);
        win.space.set(space(&w["space"]));
        *win.folded.borrow_mut() = serde_json::from_value(w["folded"].clone()).unwrap_or_default();
        let ids: Vec<u32> = tabs.iter().map(|t| { let new = win.restore(t["u"].as_str().unwrap_or(HOME), t["t"].as_str().unwrap_or(""), t["g"].as_str().map(String::from)); *new.fixed.borrow_mut() = t["f"].as_str().map(String::from); new.pinned.set(t["p"] == true); new.fav.set(t["v"] == true); new.space.set(space(&t["s"])); new.profile.set(profile::get(t["o"].as_u64().unwrap_or(0) as u32).id); new.id }).collect();
        win.regroup();
        any = true;
        if !all { win.new_tab(HOME, true); continue }
        // The page you were on may be what closed it, again and again. This time you decide.
        if crate::crash::careful() { win.new_tab(HOME, true); continue }
        win.select(ids[(w["at"].as_u64().unwrap_or(0) as usize).min(ids.len() - 1)]);
    }
    any
}

// ── windows ──

pub fn window(private: bool) -> Rc<Win> { window_at(private, |_| {}) }
/// As large as `from`, with its first tab under the mouse, which is at `at` in `from` and has the part `grab` of the tab before it.
pub fn window_like(from: &Win, at: (f64, f64), grab: (f64, f64)) -> Rc<Win> { window_at(false, |s| s.land_at(&from.shell, at, if ui::beside() { (8.0 + grab.0 * (s.wide() - 8.0), ui::FIRST) } else { (s.frame().0 + grab.0 * 200.0, 22.0) })) }
fn window_at(private: bool, place: impl FnOnce(&plat::Shell)) -> Rc<Win> {
    let w = Win::new(plat::Shell::new(private), private);
    place(&w.shell);
    w.shell.bind(&w);
    if private { w.shell.unseen(pref_on("private_hide")) }
    let first = windows().is_empty();
    with(|a| a.wins.borrow_mut().push(w.clone()));
    w.shell.show(first);
    sound::play(Sound::Open);
    if !private { plat::later(1.5, crate::update::say) }
    w
}
pub fn fresh() { window(false).new_tab(HOME, true); }
/// A new private window, through Tor when that is how they start.
pub fn private(url: &str) {
    let w = window(true);
    let tor = pref_on("private_tor") && profile::get(0).route != Route::Tor;
    let failed = tor && !w.begin_with_tor();
    w.new_tab(if failed { HOME } else { url }, true);
    // Never without it in silence.
    if failed { w.shell.tell("Tor isn’t ready yet", "This window doesn’t use Tor. Turn it on in the window in a few seconds.") }
}
/// One of Tor's own sites: in the window that uses Tor already, or in a new one. Never anywhere else.
pub fn with_tor(url: &str) {
    if let Some(w) = windows().into_iter().rev().find(|w| w.private && w.tor.get() && !w.locked.get()) { w.new_tab(url, true); return w.shell.front() }
    let w = window(true);
    let ok = w.begin_with_tor();
    w.new_tab(if ok { url } else { HOME }, true);
    if !ok { w.shell.tell("Tor isn’t ready yet", "Try again in a few seconds. Nothing was sent to the site.") }
}
/// In the private window that is open, or in a new one.
pub fn open_private(url: &str) {
    match windows().into_iter().rev().find(|w| w.private && !w.locked.get()) { Some(w) => { w.new_tab(url, true); w.shell.front() } None => private(url) }
}
/// Nothing that only counts in private windows outlives them. `w` is closing, or was emptied.
pub fn private_gone(w: &Win) {
    if windows().iter().any(|o| o.private && !std::ptr::eq(&**o, w)) { return }
    left(w);
    let old: Vec<u32> = with(|a| {
        a.loose.borrow_mut().clear();
        kit::private_gone();
        crate::groups::private_gone();
        a.plain.borrow_mut().retain(|p| { if let (true, Some(who)) = (p.0, &p.1) { crate::tor::plainly(who, &p.2, false) } !p.0 });
        crate::net::rules_changed(&a.store.borrow());
        a.store.borrow().forget_answers();
        a.downloads.borrow().iter().filter(|d| d.private && d.state != State::Running).map(|d| d.id).collect()
    });
    forget_downloads(&old);
    if let (_, Some(n)) = with(|a| a.clip.replace((0, None))) { if pref_on("private_clip") && plat::clip() == n { plat::empty_clip() } }
}
/// The secure address to try first, unless you turned that off or the site has none and may open anyway.
/// Through Tor nothing turns it off, because there somebody could wait for just that. `tor`: the name of the way in that this window or
/// profile has. What you allow there counts for that one only.
pub fn secure_first(url: &str, private: bool, tor: Option<&str>) -> Option<String> {
    let to = crate::net::secure(url).filter(|_| tor.is_some() || pref_on("https"))?;
    let host = crate::store::host_of(url);
    if tor.is_none() && fix(&host, private) > 0 || with(|a| a.plain.borrow().contains(&(private, tor.map(String::from), host))) { None } else { Some(to) }
}
/// An address without a secure connection that has no secure one to try first, because of its port or because it is only a number. Through
/// Tor that needs your word before anything is sent.
pub fn needs_word(url: &str, tor: Option<&str>) -> bool {
    let Some(u) = tor.and_then(|_| url::Url::parse(url).ok()).filter(|u| u.scheme() == "http" && crate::net::secure(url).is_none()) else { return false };
    u.host_str().is_some_and(|h| !crate::net::is_local(h) && !crate::tor::may(tor.unwrap_or(""), h))
}
thread_local!(static GUESS: RefCell<Option<String>> = const { RefCell::new(None) });
/// You typed an address without saying how. Aphelion tries the secure one, and this is the one it goes to when there is none.
pub fn guess(plain: Option<String>) { GUESS.with(|g| *g.borrow_mut() = plain) }
/// Whether this secure address was such a guess. Asked once, when the page starts to load.
pub fn guessed(url: &str) -> Option<String> {
    // The engine may write it another way: with a slash at the end, or a name in its long form.
    let same = |g: &String| url::Url::parse(&g.replacen("http:", "https:", 1)).is_ok_and(|g| url::Url::parse(url).is_ok_and(|u| g == u));
    GUESS.with(|g| { let mut g = g.borrow_mut(); if g.as_ref().is_some_and(same) { g.take() } else { None } })
}
/// A router or a server at home vouches for itself. You said that this one is yours, which counts until Aphelion closes.
pub fn trust(url: &str, private: bool) { with(|a| a.plain.borrow_mut().insert((private, None, door(url)))); }
pub fn trusted(url: &str, private: bool) -> bool { own_device(url) && with(|a| a.plain.borrow().contains(&(private, None, door(url)))) }
/// Only on your own network. Everywhere else a certificate nobody vouches for can mean that someone sits in between.
pub fn own_device(url: &str) -> bool { url.starts_with("https:") && url::Url::parse(url).is_ok_and(|u| u.host_str().is_some_and(crate::net::is_local)) }
/// The device and the port, because two servers on one device are two things.
fn door(url: &str) -> String { url::Url::parse(url).ok().map(|u| format!("https://{}:{}", u.host_str().unwrap_or_default(), u.port_or_known_default().unwrap_or(443))).unwrap_or_default() }
pub fn let_plain(url: &str, private: bool, tor: Option<&str>) {
    let host = crate::store::host_of(url);
    if let Some(who) = tor { crate::tor::plainly(who, &host, true) }
    with(|a| a.plain.borrow_mut().insert((private, tor.map(String::from), host)));
}
/// You came to a private window, or left it. What was copied in between came from there.
pub fn came(w: &Win) { crate::listen::look(); if w.private { with(|a| a.clip.set((plat::clip(), a.clip.get().1))) } }
pub fn left(w: &Win) {
    if !w.private { return }
    let n = plat::clip();
    // Until you come back, whatever is copied is from somewhere else.
    with(|a| { let (came, ours) = a.clip.get(); a.clip.set((0, if came != 0 && came != n { Some(n) } else { ours })) })
}
/// A normal window: outside links never open in a private one.
pub fn normal() -> Rc<Win> {
    plat::key_win().filter(|w| !w.private).or_else(|| windows().into_iter().find(|w| !w.private)).unwrap_or_else(|| window(false))
}
/// Called by the window once it is closing.
pub fn closed(w: &Rc<Win>) {
    if with(|a| a.quitting.get()) { return }
    if !w.private {
        // Pinned tabs move on to a window that stays open.
        if let Some(o) = windows().into_iter().find(|o| !o.private && !Rc::ptr_eq(o, w)) {
            for t in w.tabs.borrow().iter().filter(|t| t.pinned.get() && !o.tabs.borrow().iter().any(|x| x.pinned.get() && x.host() == t.host())) {
                let new = o.restore(&t.url.borrow(), &t.title.borrow(), None);
                new.pinned.set(true);
                new.fav.set(t.fav.get());
                new.space.set(t.space.get());
                new.profile.set(t.profile.get());
            }
            o.regroup();
        }
        save();
        sound::play(Sound::Close);
        w.remember(w.tabs.borrow().iter().filter(|t| !t.pinned.get() || !windows().iter().any(|o| !o.private && !Rc::ptr_eq(o, w))).cloned().collect(), true);
    }
    w.close_all();
    let w = w.clone();
    // Freed after the system is done closing it. For a private window this also erases its data store.
    plat::later(0.0, move || {
        with(|a| a.wins.borrow_mut().retain(|x| !Rc::ptr_eq(x, &w)));
        if w.private { sound::play(Sound::Erase); private_gone(&w); crate::chat::private_gone(&w, crate::chat::way(&w)) }
        drop(w);
        for w in windows() { w.media_changed() }
        if windows().is_empty() { plat::no_windows() }
    });
}
/// Every private window closes at once. What they were still downloading stops, and the half of it that is there goes as well.
pub fn erase_private() {
    let busy: Vec<u32> = with(|a| a.downloads.borrow_mut().iter_mut().filter(|d| d.private && d.state == State::Running).map(|d| { d.erase = true; d.id }).collect());
    for id in busy { plat::stop_download(id) }
    for w in windows().into_iter().filter(|w| w.private) { w.shell.close() }
}

// ── music ──

/// The tab that started playing last.
pub fn now_playing(private: bool) -> Option<(Rc<Win>, Rc<Tab>)> {
    windows().into_iter().filter(|w| w.private == private).flat_map(|w| { let t = w.tabs.borrow().clone(); t.into_iter().map(move |t| (w.clone(), t)) })
        .filter(|(_, t)| t.media.borrow().is_some() || t.noise.get()).max_by_key(|(_, t)| (t.loud(), t.heard.get()))
}
pub fn playing_json(private: bool) -> Value {
    let Some((_, t)) = now_playing(private) else { return Value::Null };
    let m = t.media.borrow().clone().unwrap_or_default();
    let art = t.art.borrow().as_ref().map(|a| pages::data_url(&a.1));
    json!({"title": if m.title.is_empty() { t.name() } else { m.title }, "artist": if m.artist.is_empty() { t.host() } else { m.artist }, "art": art, "playing": t.loud(), "muted": t.muted.get(), "next": m.next, "prev": m.prev, "long": m.long, "at": m.at + if m.playing { m.when.map_or(0.0, |w| w.elapsed().as_secs_f64()) } else { 0.0 }})
}
pub fn media(private: bool, what: &str) {
    let Some((w, t)) = now_playing(private) else { return };
    match what {
        "mute" => w.mute(t.id),
        "show" => { w.show_player(false); w.select(t.id); w.shell.front() }
        "toggle" | "next" | "prev" => if let Some(v) = t.view.borrow().clone() { v.touch(&format!("globalThis.__aphelion?.media('{what}')"), |_| {}) },
        _ => {}
    }
}

// ── downloads ──

/// A name for a file that every system takes: nothing that means something in a path, not one of the names Windows keeps for
/// itself, and no longer than `room` bytes.
fn file_name(name: &str, room: usize) -> (String, String) {
    let bad = |c: char| c.is_control() || matches!(c, '/' | ':' | '\\') || (cfg!(windows) && matches!(c, '*' | '?' | '"' | '<' | '>' | '|'));
    // Signs that turn the writing around, so that "gpj.exe" reads as "exe.jpg", have no place in it.
    let turns = |c: &char| matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
    let clean: String = name.chars().filter(|c| !turns(c)).map(|c| if bad(c) { '_' } else { c }).collect();
    let clean = clean.trim_start_matches('.').trim().trim_end_matches(['.', ' ']);
    let name = if clean.is_empty() { "download" } else { clean };
    let (stem, ext) = name.rsplit_once('.').filter(|(s, e)| !s.is_empty() && e.len() <= 20).map_or((name, String::new()), |(s, e)| (s, format!(".{e}")));
    let first = stem.split('.').next().unwrap_or("").trim().to_ascii_uppercase();
    let kept = ["CON", "PRN", "AUX", "NUL"].contains(&&*first) || first.len() == 4 && ["COM", "LPT"].iter().any(|k| first.starts_with(k)) && first.ends_with(|c: char| c.is_ascii_digit() && c != '0');
    let mut stem = if kept { format!("_{stem}") } else { stem.to_string() };
    stem.truncate(stem.floor_char_boundary(room.saturating_sub(ext.len()).max(8)));
    (stem.trim_end().into(), ext)
}
/// Where a download goes: your folder, and never on top of another file, also not of one that is still on its way.
pub fn download_path(name: &str) -> String {
    let own = std::path::PathBuf::from(pref("folder"));
    let dir = if own.is_dir() { own } else { plat::downloads_dir() };
    let _ = std::fs::create_dir_all(&dir);
    // Windows counts the whole way to a file, others only its name. The engine adds an ending of its own until it is there.
    let room = if cfg!(windows) { 235_usize.saturating_sub(dir.as_os_str().len()) } else { 230 };
    let (stem, ext) = file_name(name, room);
    let coming: Vec<String> = with(|a| a.downloads.borrow().iter().filter(|d| d.state == State::Running).map(|d| d.path.clone()).collect());
    let taken = |p: &std::path::PathBuf| p.exists() || coming.iter().any(|c| std::path::Path::new(c) == p);
    (1..).map(|i| dir.join(if i == 1 { format!("{stem}{ext}") } else { format!("{stem} {i}{ext}") })).find(|p| !taken(p)).unwrap().display().to_string()
}
impl Download {
    fn name(&self) -> &str { self.path.rsplit(['/', '\\']).next().unwrap_or("") }
    /// How it looks in the panel.
    pub fn look(&self) -> ui::File {
        let gone = self.state == State::Done && !std::path::Path::new(&self.path).exists();
        let line = match self.state {
            State::Running if self.got <= 0.0 => "Starting".into(),
            State::Running => {
                let mut s = if self.all > 0.0 { format!("{} of {}", ui::bytes(self.got), ui::bytes(self.all)) } else { ui::bytes(self.got) };
                if self.speed > 0.0 {
                    s += &format!(", {}/s", ui::bytes(self.speed));
                    if self.all > self.got { s += &format!(", {}", ui::left((self.all - self.got) / self.speed)) }
                }
                s
            }
            _ if gone => "Moved or deleted".into(),
            State::Done => { let size = std::fs::metadata(&self.path).map_or(self.got, |m| m.len() as f64); format!("{}, {}", ui::file_kind(self.name()), ui::bytes(size)) }
            State::Stopped => "Stopped".into(),
            _ => self.why.clone(),
        };
        let small = if self.state == State::Done && !gone { crate::files::small(&self.path) } else { None };
        ui::File { id: self.id, small, name: self.name().into(), line, part: if self.all > 0.0 { self.got / self.all } else { 0.0 }, state: if gone { State::Gone } else { self.state } }
    }
}
pub fn download_started(private: bool, path: &str, url: &str) -> u32 {
    let id = next_id();
    with(|a| {
        if !private { a.store.borrow().add_download(path, url).ok(); }
        let mut all = a.downloads.borrow_mut();
        // Trying again takes the old one's place.
        all.retain(|d| d.path != path);
        all.push(Download { id, path: path.into(), url: url.into(), private, state: State::Running, got: 0.0, all: 0.0, speed: 0.0, timed: (Instant::now(), 0.0), why: String::new(), seen: false, erase: false });
    });
    downloads_changed(private);
    if let Some(w) = plat::key_win().filter(|w| w.private == private) { w.peek_shelf() }
    id
}
pub fn download_moved(id: u32, got: f64, all: f64) {
    let private = with(|a| {
        let mut l = a.downloads.borrow_mut();
        let d = l.iter_mut().find(|d| d.id == id && d.state == State::Running)?;
        let secs = d.timed.0.elapsed().as_secs_f64();
        if secs > 0.5 {
            let now = (got - d.timed.1).max(0.0) / secs;
            d.speed = if d.speed > 0.0 { d.speed * 0.7 + now * 0.3 } else { now };
            d.timed = (Instant::now(), got);
        }
        (d.got, d.all) = (got, all.max(0.0));
        Some(d.private)
    });
    if let Some(p) = private { downloads_changed(p) }
}
pub enum End { Done, Stopped, Failed(String) }
pub fn download_ended(w: Option<Rc<Win>>, id: u32, end: End) {
    let done = matches!(end, End::Done);
    let private = with(|a| {
        let mut l = a.downloads.borrow_mut();
        let d = l.iter_mut().find(|d| d.id == id)?;
        (d.state, d.why) = match end { End::Done => (State::Done, String::new()), End::Stopped => (State::Stopped, String::new()), End::Failed(why) => (State::Failed, why) };
        d.speed = 0.0;
        Some((d.private, d.state != State::Stopped, d.erase.then(|| d.path.clone())))
    });
    let Some((private, tell, erase)) = private else { return };
    if let Some(p) = &erase { std::fs::remove_file(p).ok(); }
    // The private window it came from is gone, and so is its list.
    if erase.is_some() || private && !windows().iter().any(|w| w.private) { return forget_downloads(&[id]) }
    downloads_changed(private);
    files_changed();
    // Where it was started, if that window is still there.
    if done { sound::done(Sound::Done) }
    let w = w.filter(|w| !w.tabs.borrow().is_empty()).or_else(plat::key_win).filter(|w| w.private == private && !w.locked.get());
    if let Some(w) = w.filter(|_| tell) { w.peek_shelf() }
}
/// Takes them off the list. The files stay.
fn forget_downloads(ids: &[u32]) {
    with(|a| a.downloads.borrow_mut().retain(|d| !ids.contains(&d.id)));
    ids.iter().for_each(|i| plat::drop_download(*i));
    for p in [false, true] { downloads_changed(p) }
}
/// The Downloads page, wherever it is open.
fn files_changed() {
    for w in windows() { for t in w.tabs.borrow().iter().filter(|t| *t.url.borrow() == "aphelion://downloads") { if let Some(v) = t.view.borrow().clone() { v.reload() } } }
}
/// Whether a file is still on its way.
pub fn is_coming(path: &str) -> bool { there() && with(|a| a.downloads.borrow().iter().any(|d| d.state == State::Running && d.path == path)) }
/// What is on its way, for the Downloads page. Nothing of private windows.
pub fn live_downloads() -> Value {
    if !there() { return Value::Null }
    with(|a| a.downloads.borrow().iter().filter(|d| d.state == State::Running && !d.private).map(|d| { let f = d.look(); json!({"id": d.id, "name": f.name, "line": f.line, "part": f.part, "kind": ui::file_kind(&f.name)}) }).collect())
}
/// A small picture of a file is there now.
pub fn shelves_changed() { for w in windows() { if w.shelf.get() { w.show(crate::win::Float::Shelf) } } }
fn downloads_changed(private: bool) {
    for w in windows().into_iter().filter(|w| w.private == private) {
        w.shell.redraw();
        if w.shelf.get() { w.show(crate::win::Float::Shelf) }
        if !private { for t in w.tabs.borrow().iter().filter(|t| *t.url.borrow() == "aphelion://downloads") { if let Some(v) = t.view.borrow().clone() { v.run(&format!("globalThis.live?.({})", live_downloads()), false) } } }
    }
}
/// What the panel lists: the newest few, and only this kind of window's own.
pub fn shelf(private: bool) -> Vec<Download> { with(|a| a.downloads.borrow().iter().rev().filter(|d| d.private == private).take(5).cloned().collect()) }
/// For the button in the bar: how far along it is, 2 when something finished, 3 once you have seen that.
pub fn download_look(private: bool) -> Option<f64> {
    with(|a| {
        let d = a.downloads.borrow();
        let mine: Vec<&Download> = d.iter().filter(|d| d.private == private).collect();
        let busy: Vec<&&Download> = mine.iter().filter(|d| d.state == State::Running).collect();
        if mine.is_empty() { return None }
        if busy.is_empty() { return Some(if mine.iter().all(|d| d.seen) { 3.0 } else { 2.0 }) }
        let all: f64 = busy.iter().map(|d| d.all).sum();
        Some(if all > 0.0 { (busy.iter().filter(|d| d.all > 0.0).map(|d| d.got).sum::<f64>() / all).min(1.0) } else { 0.0 })
    })
}
pub fn downloads_seen(private: bool) {
    with(|a| for d in a.downloads.borrow_mut().iter_mut().filter(|d| d.private == private && d.state != State::Running) { d.seen = true });
}
/// A button in the panel: which line, and what to do.
pub fn shelf_press(w: &Rc<Win>, i: usize, what: &str) {
    if what == "all" { w.show_shelf(false); return w.page("downloads") }
    if what == "clear" {
        let gone: Vec<u32> = shelf(w.private).iter().filter(|d| d.state != State::Running).map(|d| d.id).collect();
        with(|a| a.downloads.borrow_mut().retain(|d| !gone.contains(&d.id)));
        gone.into_iter().for_each(plat::drop_download);
        if shelf(w.private).is_empty() { w.show_shelf(false) }
        return downloads_changed(w.private);
    }
    let Some(d) = shelf(w.private).into_iter().nth(i) else { return };
    match what {
        "open" if std::path::Path::new(&d.path).exists() => { w.show_shelf(false); plat::open_file(&d.path) }
        "show" => plat::reveal(&d.path),
        "stop" => plat::stop_download(d.id),
        "drop" => { with(|a| a.downloads.borrow_mut().retain(|x| x.id != d.id)); plat::drop_download(d.id); downloads_changed(w.private) }
        "retry" => {
            // Goes on from where it stopped when the site allows it, or starts over.
            let on = plat::resume_download(w, d.id);
            with(|a| {
                let mut l = a.downloads.borrow_mut();
                if !on { l.retain(|x| x.id != d.id) } else if let Some(x) = l.iter_mut().find(|x| x.id == d.id) { (x.state, x.seen, x.timed) = (State::Running, false, (Instant::now(), x.got)) }
            });
            downloads_changed(w.private);
            if !on { plat::download(w, &d.url) }
        }
        _ => {}
    }
}
/// The tab was only ever a download: nothing to look at, so it goes away.
pub fn only_download(w: &Rc<Win>, v: &View) {
    if let Some(t) = w.tab_of(v).filter(|t| t.empty.get() && w.tabs.borrow().len() > 1) {
        let (w, id) = (Rc::downgrade(w), t.id);
        plat::later(0.0, move || if let Some(w) = w.upgrade() { w.close_tab(id) });
    }
}

// ── settings and Aphelion's own pages ──

/// Text size and look from the reader itself; the next article opens the same way.
pub fn reader_look(json: &str) {
    if json.len() < 200 && serde_json::from_str::<Value>(json).is_ok_and(|v| v.is_object()) { with(|a| a.store.borrow().set("reader", json).ok()); }
}
/// Page scripts carry some settings with them; hand every tab the new ones.
pub fn scripts_changed() {
    #[cfg(windows)]
    if let Some(v) = plat::web::spare() { v.scripts() }
    for w in windows() {
        for t in w.tabs.borrow().iter() { if let Some(v) = &*t.view.borrow() { v.scripts() } }
    }
}

pub fn bookmark(w: &Win) {
    if let Some(t) = w.current().filter(|t| t.web() && !w.private) {
        let (u, n) = (t.url.borrow().clone(), t.name());
        with(|a| a.store.borrow().toggle_bookmark(&u, &n).ok());
        if with(|a| a.store.borrow().is_bookmarked(&u)) { w.motion.starred(); sound::done(Sound::Star) } else { w.motion.pop(&crate::ui::Hit::Star); sound::play(Sound::Tock) }
        bookmarks_changed();
    }
}

pub fn set_pref(k: &str, v: &str) {
    if k == "blocking" { with(|a| a.store.borrow().set("blocking_hand", v).ok()); }
    set_pref_quietly(k, v);
    crate::sync::setting(k);
}
/// The same when it comes from another device: that isn't you changing it here.
pub fn set_pref_quietly(k: &str, v: &str) {
    if !crate::store::PREFS.iter().any(|p| p.0 == k) || v.len() > 1000 { return }
    // Which setting, and never what it is set to.
    static WORDS: std::sync::LazyLock<Vec<(&str, &str)>> = std::sync::LazyLock::new(|| crate::store::PREFS.iter().map(|p| (p.0, &*Box::leak(format!("setting {}", p.0).into_boxed_str()))).collect());
    if let Some(w) = WORDS.iter().find(|w| w.0 == k) { crate::crash::step(&w.1) }
    with(|a| a.store.borrow().set(k, v).ok());
    match k {
        "groups" => for w in windows() { w.regroup() },
        "marks" => marks_changed(),
        "notify" | "shield" => scripts_changed(),
        "blocking" => plat::blocking_changed(),
        "keep" => tidy(),
        "wrapped" => with(|a| drop(a.store.borrow().year_gone())),
        "dock" => for w in windows() { w.place() },
        "tabs_at" => { ui::set_beside(v == "side"); plat::keys_changed(); for w in windows() { w.regroup(); w.place() } }
        "update" => crate::update::started(),
        "channel" => crate::update::channel_changed(),
        "home_beat" => if v == "1" { crate::listen::again() },
        #[cfg(target_os = "macos")]
        "clock" | "accent" | "home_dates" | "weather_place" | "weather_unit" => plat::widgets::tell(),
        "private_hide" => for w in windows().iter().filter(|w| w.private) { w.shell.unseen(v == "1"); w.frames(|f| f.unseen(v == "1"), None) },
        k if k.starts_with("x_") => kit::changed(k),
        _ => {}
    }
    // What you can also change in the bar itself, while the settings are open.
    if matches!(k, "marks" | "buttons") { for w in windows() { for t in w.tabs.borrow().iter().filter(|t| t.url.borrow().starts_with("aphelion://settings")) { if let Some(e) = t.view.borrow().clone() { e.run(&format!("globalThis.changed?.({},{})", json!(k), json!(v)), false) } } } }
    for w in windows() { w.shell.restyle(); w.shell.redraw() }
}

/// Google said no to a sign-in. Kept on this computer: when, the number of the reason and in what kind of profile. Not who, and not the address.
pub fn sign_in_refused(reason: &str, profile: u32) {
    let v = json!({"at": crate::store::now(), "reason": reason, "everyday": profile == 0, "engine": plat::engine_version()});
    with(|a| a.store.borrow().set("signin_refused", &v.to_string()).ok());
}
/// The same in words, for what you can send along in the chat. Only for a week.
pub fn last_refused() -> Option<String> {
    let v: Value = with(|a| a.store.borrow().get("signin_refused")).and_then(|t| serde_json::from_str(&t).ok())?;
    refused_words(&v, crate::store::now())
}
fn refused_words(v: &Value, now: i64) -> Option<String> {
    let at = v["at"].as_i64().filter(|at| (0..7 * 86400).contains(&(now - at)))?;
    let (reason, days) = (v["reason"].as_str().filter(|r| !r.is_empty()).map(|r| format!("reason {r}, ")).unwrap_or_default(), (now - at) / 86400);
    Some(format!("Google refused a sign-in ({reason}{}, {})", if v["everyday"] == true { "Everyday" } else { "another profile" }, match days { 0 => "today".into(), 1 => "yesterday".into(), d => format!("{d} days ago") }))
}

/// The way Everyday goes from now on.
pub fn everyday_goes(route: Route) { let p = profile::get(0); change_profile(0, &p.name, &p.color, route) }
fn change_profile(id: u32, name: &str, color: &str, route: Route) {
    let Some(old) = profile::all().into_iter().find(|p| p.id == id) else { return };
    let name: String = name.trim().chars().take(24).collect();
    let new = Profile {
        // Everyday keeps its name, and no profile goes without one.
        name: if id == 0 || name.is_empty() { old.name.clone() } else { name },
        color: if ui::ACCENTS.iter().any(|a| a.0 == color) { color.into() } else { old.color.clone() }, route, ..old.clone()
    };
    if new == old { return }
    profile::save(&new);
    #[cfg(target_os = "macos")]
    plat::widgets::tell();
    for w in windows() {
        // Private windows take the same way as Everyday, unless they have Tor for themselves.
        if new.route != old.route && (!w.private || id == 0 && !w.tor.get()) { w.profile_changed(id) }
        w.shell.redraw()
    }
}
/// Its tabs close, its sites open anywhere again, and its logins and other website data are erased.
fn drop_profile(id: u32) {
    let Some(p) = profile::all().into_iter().find(|p| p.id == id && id != 0) else { return };
    for w in windows().into_iter().filter(|w| !w.private) { w.profile_gone(id) }
    with(|a| { a.store.borrow().drop_profile(id).ok(); a.shut.borrow_mut().iter_mut().for_each(|s| s.tabs.retain(|t| t.profile != id)); a.shut.borrow_mut().retain(|s| !s.tabs.is_empty()) });
    plat::drop_profile(&p);
    save_soon();
}

/// Pages were erased from your history. Private windows never show any of it.
fn history_gone() { for w in windows().into_iter().filter(|w| !w.private) { w.history_gone() } }

#[cfg(feature = "drive")]
fn said_before() -> Option<String> { crate::drive::CHOSEN.take() }
#[cfg(not(feature = "drive"))]
fn said_before() -> Option<String> { None }
/// A file you choose. Nobody can click in the system's own window for a test, so there it is said before which one it will be.
fn chosen(w: &Win, kinds: &[&str]) -> Option<String> {
    if cfg!(feature = "drive") { return said_before() }
    w.shell.pick_file(kinds)
}

/// Where the mobile app is.
pub const GET_APP: &str = "https://apps.apple.com/app/id6850816559";
/// What the introduction shows of the phone. `ready`: phones can connect by now. Before that it only shows where the app is.
pub fn phone_json() -> Value { if there() && !crate::sync::on() { json!({"app": crate::sync::pair::picture(GET_APP), "ready": crate::sync::open()}) } else { Value::Null } }
/// Other favorites came from another device.
pub fn favorites_changed() {
    for w in windows() { for t in w.tabs.borrow().iter().filter(|t| *t.url.borrow() == HOME) { if let Some(v) = t.view.borrow().clone() { v.run(&format!("globalThis.favored?.({})", with(|a| json!(a.store.borrow().favorites()))), false) } } }
}
/// Bookmarks came or went on another device.
pub fn bookmarks_changed() {
    marks_changed();
    let mut say = None;
    // The page with all of them stays where it is scrolled to: it only gets the new list.
    for w in windows() { for t in w.tabs.borrow().iter().filter(|t| *t.url.borrow() == "aphelion://bookmarks") { if let Some(v) = t.view.borrow().clone() {
        v.run(say.get_or_insert_with(|| with(|a| { let s = a.store.borrow(); format!("globalThis.shelved?.({},{})", json!(s.bookmarks().unwrap_or_default()), crate::marks::for_page(&s.shelf())) })), false)
    } } }
}
/// The same without the page with all of them, which knows already.
pub fn marks_changed() { for w in windows() { w.marks_changed() } }
/// What is open on another device is something else now.
pub fn far_changed() { reload_list("aphelion://devices") }
/// Not while somebody looks at it: it would jump under the mouse.
fn reload_list(url: &str) {
    for w in windows() { for t in w.tabs.borrow().iter().filter(|t| *t.url.borrow() == url && t.id != w.active.get()) { if let Some(v) = t.view.borrow().clone() { v.reload() } } }
}

/// Buttons on Aphelion's own pages.
pub fn page_action(w: &Rc<Win>, view: &View, a: &str, v: &str) {
    let st = |f: &dyn Fn(&Store)| with(|a| f(&a.store.borrow()));
    match a {
        "go" => { w.forget_past(1); w.go_typed(v) }
        #[cfg(feature = "drive")]
        "oops" => println!("js error by itself: {v} | {}", view.url()),
        // While someone types on the home screen, and what they then choose.
        "guess" | "complete" => w.page_guesses(view, v, a == "complete"),
        "do" => if let Some(n) = v.parse().ok().filter(|n| crate::does::known(*n)) { let w = w.clone(); plat::later(0.0, move || command(n, Some(w))) },
        "totab" => if let Some(t) = v.parse().ok().and_then(|id| w.tab(id)) { w.select(t.id) },
        "nums" => view.run(&format!("nums({})", with(|a| pages::nums(&a.store.borrow()))), false),
        "open" if matches!(v, "settings" | "history" | "bookmarks" | "downloads" | "devices" | "welcome" | "speed" | "new" | "tour" | "profile" | "handle" | "wrapped" | "cards") => w.page(v),
        // The wheels of your @handle, each of which clicks into place.
        "click" => sound::hit(v.parse().unwrap_or(1.0)),
        "soon" => sound::soon(),
        // The film at the start, where the page itself may not play its sound.
        "film" => sound::film(v == "1"),
        // Another one of several is chosen: nothing to hear, but on a Mac's trackpad you feel it.
        "feel" => plat::tap(),
        // The end of the introduction.
        "chime" => sound::done(Sound::Ready),
        "policy" => drop(w.new_tab("https://aphelionbrowser.com/privacy", true)),
        "media" => media(w.private, v),
        // A private window changes nothing outside itself.
        "tor" => {
            let (w, on) = (w.clone(), v == "on");
            // After this message is handled: switching closes the page that sent it.
            plat::later(0.0, move || w.set_tor(on));
        }
        "toragain" => crate::tor::again(),
        "bare" => w.set_bare(v == "on"),
        "startover" => { let w = w.clone(); plat::later(0.0, move || w.start_over()) }
        "groups" => w.groups_act(v),
        "chat" => crate::chat::act(w, v),
        "voidillion" => crate::fall::opened(view, v, w.private),
        "torstate" => view.run(&format!("tor({})", crate::tor::state()), false),
        _ if w.private => {}
        "favs" => if serde_json::from_str::<Vec<(String, String)>>(v).is_ok_and(|f| f.len() <= 12 && f.iter().all(|f| f.0.starts_with("http"))) {
            st(&|s| drop(s.set("favs", v)));
            crate::sync::nudge();
            favorite_icons(w, view);
        },
        "journey" => match v { "open" => w.journey(false), "ready" => w.fill_screen(true), "leave" => { let w = w.clone(); plat::later(0.0, move || w.end_journey()) } "awake" | "rest" => plat::awake(v == "awake"), _ => {} },
        "picture" => {
            let kept = pages::keep_picture(v);
            if let Some(p) = &kept { set_pref("home_picture", &p.to_string()) }
            view.run(&format!("pictured({})", kept.unwrap_or(Value::Null)), false);
        }
        "me" => crate::me::act(v),
        "sync" => crate::sync::act(v),
        "pair" => {
            let (view, v) = (view.clone(), view.clone());
            let there = move || windows().iter().filter(|w| !w.private).any(|w| w.tab_of(&v).is_some_and(|t| { let u = t.url.borrow(); u.starts_with("aphelion://settings") || *u == WELCOME }));
            crate::sync::pair::start(Rc::new(move |m| view.run(&format!("globalThis.paired?.({m})"), false)), Rc::new(there))
        }
        "pairyes" => crate::sync::pair::yes(),
        "unpair" => crate::sync::pair::stop(true),
        "getapp" => drop(w.new_tab(GET_APP, true)),
        "phone" => { let view = view.clone(); crate::sync::ask_open(true, move |_| view.run(&format!("globalThis.phoneopen?.({})", phone_json()), false)) }
        "wrapped" => crate::wrapped::act(w, view, v),
        "newyear" => crate::newyear::act(w, view, v),
        "weather" => crate::weather::look(),
        "cities" => view.run(&format!("cities({},{})", Value::from(v), Value::from(crate::weather::cities(v))), false),
        "hearing" => { plat::hear::allow(); crate::listen::again() }
        "faviconless" => favorite_icons(w, view),
        // From one list to the next, in the same tab.
        "list" if matches!(v, "history" | "bookmarks" | "downloads" | "devices") => w.go(&format!("aphelion://{v}")),
        "find" => if let Some((rows, icons)) = with(|a| pages::found(&a.store.borrow(), v)) { view.run(&format!("found({},{rows},{icons})", Value::from(v)), false) },
        "putback" => if let Ok([kind, url, name, last]) = serde_json::from_str::<[String; 4]>(v) { st(&|s| drop(s.put_back(&kind, &url, &name, last.parse().unwrap_or_else(|_| now())))); marks_changed() },
        "forget" => { st(&|s| drop(s.forget(v))); with(|a| { let mut l = a.shut.borrow_mut(); l.iter_mut().for_each(|s| s.tabs.retain(|t| t.url != v)); l.retain(|s| !s.tabs.is_empty()) }); history_gone() }
        // The menu of one of them, or of a folder: the same one as on the bar.
        "markmenu" => if let Some(m) = crate::marks::Which::reads(v) { let w = w.clone(); plat::later(0.0, move || w.mark_menu(&m)) },
        "folder+" => { let w = w.clone(); plat::later(0.0, move || w.mark_chose("marknew", 0, "")) }
        "unbookmark" => { st(&|s| if s.is_bookmarked(v) { s.toggle_bookmark(v, "").ok(); }); history_gone(); marks_changed() }
        "clear" => { st(&|s| drop(match v.parse() { Ok(secs) if secs > 0 => s.clear_since(secs), _ => s.clear_history() })); with(|a| a.shut.borrow_mut().clear()); history_gone() }
        "set" => if let Ok([k, v]) = serde_json::from_str::<[String; 2]>(v) {
            set_pref(&k, &v);
            // A new sound is there to hear: down, and up again.
            if k.starts_with("sound") { sound::play(Sound::Down); plat::later(0.16, || sound::play(Sound::Up)) } else if v == "1" || v == "0" { sound::flip(v == "1") }
        },
        "allow" => if let Ok((h, k, y)) = serde_json::from_str::<(String, String, Option<bool>)>(v) {
            st(&|s| drop(s.allow(&h, &k, y)));
            scripts_changed();
        },
        "reblock" => { st(&|s| drop(s.set_open(v, false))); scripts_changed() }
        "ext" => if let Ok([what, id]) = serde_json::from_str::<[String; 2]>(v) { match &*what {
            "on" => ext::turn(&id, true), "off" => ext::turn(&id, false), "private" => ext::let_private(&id, true), "notprivate" => ext::let_private(&id, false),
            "options" => ext::options(w, &id), "remove" => ext::remove(&id), "store" => drop(w.new_tab(ext::STORE, true)), "look" => ext::look(),
            "add" => match ext::id_in(&id) { Some(i) => ext::add(w, &i), None => view.run("exts(null,1)", false) },
            "folder" => if let Some(p) = w.shell.pick_folder() { ext::add_folder(w, &p) },
            _ => {}
        } },
        "speed" => crate::meter::asked(v),
        "unflip" => if let Ok([k, h]) = serde_json::from_str::<[String; 2]>(v) { kit::unflip(&k, &h) },
        "unfix" => st(&|s| drop(s.set_fix(v, 0))),
        "profile" => if let Ok((id, name, color, route)) = serde_json::from_str::<(u32, String, String, String)>(v) { change_profile(id, &name, &color, Route::from_key(&route)) },
        "newprofile" => {
            let all = profile::all();
            let name = (1..).map(|i| if i == 1 { "New profile".into() } else { format!("New profile {i}") }).find(|n: &String| all.iter().all(|p| p.name != *n)).unwrap();
            // The first color no other profile has.
            let color = ui::ACCENTS.iter().map(|a| a.0).find(|c| all.iter().all(|p| p.color != *c)).unwrap_or("Blue");
            let p = profile::add(&name, color, Route::Normal);
            view.run(&format!("made({})", with(|a| pages::profile_json(&a.store.borrow(), &p))), false);
        }
        "dropprofile" => if let Ok(id) = v.parse() { drop_profile(id) },
        "putsite" => if let Ok((h, id)) = serde_json::from_str::<(String, Option<u32>)>(v) { if h.contains('.') && h.len() < 254 { profile::put(&h, id) } },
        "unlearn" => { st(&|s| drop(s.unlearn())); for w in windows() { for t in w.tabs.borrow().iter() { t.fixed.take(); t.rests.take(); } w.regroup() } }
        // Only files Aphelion downloaded.
        "stopload" => if let Ok(id) = v.parse() { plat::stop_download(id) },
        // The Downloads page shows this file now, and asks for its picture. Only for what is on the list.
        "thumb" => if with(|a| a.store.borrow().downloads()).unwrap_or_default().into_iter().any(|d| d.title == v) {
            let (view, path) = (view.clone(), v.to_string());
            crate::files::points(v, move |p| { use base64::Engine as _; view.run(&format!("thumb({},{},'{}')", json!(path), crate::files::SIDE, base64::prelude::BASE64_STANDARD.encode(p)), false) });
        },
        "reveal" | "openfile" | "undownload" | "redownload" => if let Some(d) = with(|a| a.store.borrow().downloads()).unwrap_or_default().into_iter().find(|d| d.title == v) {
            match a {
                "reveal" => plat::reveal(v),
                "openfile" => plat::open_file(v),
                "redownload" => { plat::download(w, &d.url); st(&|s| drop(s.forget_download(v))) }
                _ => st(&|s| drop(s.forget_download(v))),
            }
        },
        "undownloads" => st(&|s| drop(s.forget_downloads())),
        "update" => crate::update::asked(v),
        "folder" => if let Some(p) = w.shell.pick_folder() { set_pref("folder", &p); view.run(&format!("folder({})", Value::from(p)), false) },
        "unlogin" => if let Ok([o, u]) = serde_json::from_str::<[String; 2]>(v) { vault::remove(&o, &u) },
        "wipe" => plat::wipe(w),
        "default" => plat::make_default(),
        #[cfg(target_os = "macos")]
        "passkeys" => { let v = view.clone(); plat::passkeys::ask(move || v.reload()) }
        "import" => {
            // One that was removed in the meantime gets an answer too: the page waits for it.
            let done = match crate::store::others().into_iter().find(|o| o.key == v) { Some(o) => with(|a| a.store.borrow_mut().import(&o.dir)), None => Err("Aphelion can’t find that browser any more.".into()) };
            let (say, marks, visits) = match done { Ok((b, h)) => (format!("{b} bookmarks, {h} pages"), b, h), Err(e) => (e, 0, 0) };
            view.run(&format!("imported(...{})", json!([say, v, marks, visits, with(|a| a.store.borrow().amounts())])), false);
            marks_changed();
        }
        "importfile" => {
            let (say, marks) = match chosen(w, &["html", "htm", "zip"]) {
                None => (String::new(), 0),
                Some(p) => match with(|a| a.store.borrow_mut().import_file(std::path::Path::new(&p))) { Ok(n) => (format!("{n} bookmark{}", if n == 1 { "" } else { "s" }), n), Err(e) => (e, 0) },
            };
            view.run(&format!("imported(...{})", json!([say, "file", marks, 0, with(|a| a.store.borrow().amounts())])), false);
            marks_changed();
        }
        // Passwords from another browser, out of the file it saved.
        "bring" => {
            let Some(p) = chosen(w, &["csv", "zip"]).map(std::path::PathBuf::from) else { return view.run("brought(null)", false) };
            let (name, to) = (p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(), view.clone());
            // Only numbers, and only while Aphelion's own page is still there: this can take a few seconds.
            let say = move |d: crate::bring::Done| if to.url().starts_with("aphelion://") { to.run(&format!("brought({})", json!({"added": d.added.len(), "had": d.had, "left": d.left, "wrong": d.wrong, "file": name})), false) };
            match crate::bring::read(&p) { Ok((all, left)) => crate::bring::keep(all, left, p, say), Err(e) => say(crate::bring::Done { wrong: Some(e), ..Default::default() }) }
        }
        // New keys for a command: Settings waits for them, and then says which.
        "keying" => if let Some(t) = w.tab_of(view) { crate::keys::listen(t.id, v == "1") },
        "key" => {
            crate::keys::set(v);
            // Settings can be open more than once.
            let js = format!("window.keysnow?.({})", crate::keys::json());
            for w in windows() { for t in w.tabs.borrow().iter().filter(|t| t.url.borrow().starts_with("aphelion://settings")) { if let Some(v) = t.view.borrow().clone() { v.run(&js, false) } } }
        }
        "erase" => view.run(&format!("erased({})", crate::bring::erase()), false),
        "logins" => view.run(&format!("logins({})", json!(with(|a| a.store.borrow().all_accounts()).unwrap_or_default())), false),
        // The introduction for new people.
        "bank" => if !profile::all().iter().any(|p| p.name == "Bank") {
            let p = profile::add("Bank", "Green", Route::Normal);
            if v.contains('.') && v.len() < 254 { profile::put(v, Some(p.id)) }
        },
        "heard" => crate::heard::answer(v),
        "isdefault" => view.run(&format!("isdefault({})", plat::is_default()), false),
        "start" => crate::first::start(w, v),
        "try" => crate::first::act(w, v),
        // The note about the new version has been read, or sent away.
        "noted" => with(|a| drop(a.store.borrow().set("note", ""))),
        _ => {}
    }
}

/// Icons for favorites Aphelion has never visited come straight from the site itself, but never past Tor.
fn favorite_icons(w: &Win, view: &View) {
    let tor = w.tab_of(view).is_some_and(|t| w.via_tor(&t));
    for (url, _) in with(|a| a.store.borrow().favorites()) {
        let host = crate::store::host_of(&url);
        let tor = tor || profile::get(profile::of(&host).unwrap_or(0)).route == Route::Tor;
        let v = view.clone();
        let give = move |url: &str, d: &[u8]| v.run(&format!("icon({},{})", Value::from(url), Value::from(pages::data_url(d))), false);
        if let Some(d) = with(|a| a.store.borrow().icon(&host)) { give(&url, &d); continue }
        if tor { continue }
        let Ok(base) = url::Url::parse(&url) else { continue };
        let root = base.origin().ascii_serialization();
        let give = Rc::new(give);
        fn attempt(mut left: Vec<String>, url: String, host: String, give: Rc<dyn Fn(&str, &[u8])>) {
            let Some(next) = left.pop() else { return };
            plat::fetch(&next, move |d| match d.filter(|d| d.len() < 150_000 && plat::Icon::new(d).is_some()) {
                Some(d) => { with(|a| a.store.borrow().set_icon(&host, &d).ok()); give(&url, &d) }
                None => attempt(left, url, host, give),
            });
        }
        // The page itself knows its sharpest icon; the old fixed address is often tiny.
        plat::fetch(&root.clone(), move |d| {
            let mut all = vec![format!("{root}/favicon.ico")];
            all.extend(d.map(|d| pages::icon_links(&String::from_utf8_lossy(&d), &base)).unwrap_or_default().into_iter().take(3).rev());
            attempt(all, url, host, give);
        });
    }
}

// ── commands ──

pub enum Item { Act { title: String, cmd: String, on: bool, check: bool }, Sub(String, Vec<Item>), Line }
impl Item {
    pub fn act(title: &str, cmd: &str) -> Item { Item::pick(title, cmd, false) }
    /// One of several, with a check mark on the one it is now.
    pub fn pick(title: &str, cmd: &str, check: bool) -> Item { Item::Act { title: title.into(), cmd: cmd.into(), on: true, check } }
}

#[rustfmt::skip]
pub const MENUS: &[(&str, &[(&str, &str, u8, i32)])] = &[
    // modifiers: 0 = Cmd (Ctrl on Windows), 1 = +Shift, 2 = +Option (+Shift on Windows)
    ("File", &[("New Tab", "t", 0, 1), ("New Window", "n", 0, 2), ("New Private Window", "n", 1, 3), ("Open Location", "l", 0, 4), ("Close Tab", "w", 0, 5), ("Close Window", "w", 1, 6), ("Lock Private Windows", "x", 1, 81), ("Reopen Closed Tab", "t", 1, 7), ("Print", "p", 0, 8)]),
    ("View", &[("Hide or Show Sidebar", "s", 0, 45), ("Reload", "r", 0, 10), #[cfg(target_os = "macos")] ("About This Site", "i", 0, 27), ("Find on Page", "f", 0, 11), ("Find Next", "g", 0, 12), ("Find Previous", "g", 1, 13), ("Zoom In", "+", 0, 14), ("Zoom Out", "-", 0, 15), ("Actual Size", "0", 0, 16), ("Split View", "s", 1, 17), ("Fill Saved Password", "l", 1, 18), ("Reader", "r", 1, 24), ("Pop Out Video", "p", 2, 25), ("Speed Test", "", 0, 29)]),
    ("History", &[("Back", "[", 0, 20), ("Forward", "]", 0, 21), ("Show History", "y", 0, 22), ("Downloads", "j", 0, 23), ("Delete Data", "\u{8}", 1, 80)]),
    ("Bookmarks", &[("Bookmark This Page", "d", 0, 30), ("Show Bookmarks", "b", 1, 31), ("Hide or Show Bookmarks Bar", "", 0, 32)]),
    ("Tabs", &[("Search Tabs", "a", 1, 42), ("All Groups", "", 0, 44), ("Pin Tab", "", 0, 43), ("Add to Favorites", "", 0, 50), ("Clear Tabs", "", 0, 49), ("Mute Tab", "m", 1, 19), ("Next Tab", "]", 1, 40), ("Previous Tab", "[", 1, 41), ("Tab 1", "1", 0, 51), ("Tab 2", "2", 0, 52), ("Tab 3", "3", 0, 53), ("Tab 4", "4", 0, 54), ("Tab 5", "5", 0, 55), ("Tab 6", "6", 0, 56), ("Tab 7", "7", 0, 57), ("Tab 8", "8", 0, 58), ("Last Tab", "9", 0, 59)]),
    ("Spaces", &[("Next Space", "\u{f703}", 2, 46), ("Previous Space", "\u{f702}", 2, 47), ("New Space", "", 0, 48)]),
    ("Extensions", &[("Show Extensions", "e", 1, 28), ("Dark", "d", 1, 90), ("Faster Video", ".", 1, 91), ("Slower Video", ",", 1, 92), ("Normal Video Speed", "", 0, 93), ("Read Aloud", "u", 1, 94), ("Write Like a Human", "", 0, 95), ("Get Extensions…", "", 0, 96)]),
    ("Developer", &[("Developer Tools", "i", 2, 70), ("Console", "j", 2, 71), ("Pick an Element", "c", 2, 72), ("Network", "k", 2, 73)]),
];

/// There is nothing for these to do while your tabs are in a row at the top, so they aren't in any menu then and their keys go to the page.
pub fn offers(tag: i32) -> bool { ui::beside() || !(45..=50).contains(&tag) }
/// All of them, also from a normal window.
fn lock_private() {
    let all: Vec<Rc<Win>> = windows().into_iter().filter(|w| w.private).collect();
    let locked = all.iter().filter(|w| w.lock_now()).count();
    if locked < all.len() { all[0].shell.tell("Can’t lock this window", plat::NO_LOCK) }
}
pub fn command(tag: i32, w: Option<Rc<Win>>) {
    if !offers(tag) { return }
    if let Some(i) = MENUS.iter().flat_map(|m| m.1).find(|i| i.3 == tag) { crate::crash::step(&i.0) } else if tag == 60 { crate::crash::step(&"Settings") }
    match tag {
        2 => return fresh(),
        3 => return private(HOME),
        81 => return lock_private(),
        7 if windows().is_empty() => { fresh(); if let Some(w) = windows().pop() { w.reopen_closed(None) } return }
        _ => {}
    }
    let Some(w) = w.or_else(plat::key_win) else {
        if matches!(tag, 1 | 4) { fresh() } else if tag == 60 { window(false).new_tab("aphelion://settings", true); }
        return;
    };
    // A locked private window accepts nothing but closing.
    if w.locked.get() && tag != 6 { return }
    // In a small window the keys are about the page in it. What only a whole window can do happens in the one behind it.
    let small = w.small_front();
    if let Some(t) = &small { match tag { 5 | 6 => { w.shut_small(t.id); return } 8 | 10 | 14..=16 | 18 | 20 | 21 => {} _ => w.shell.front() } }
    let cur = small.or_else(|| w.current());
    let v = cur.as_ref().and_then(|t| t.view.borrow().clone());
    // Still the same press.
    if tag == 10 && w.reload_again() { return }
    let zoom = |f: &dyn Fn(f64) -> f64| if let (Some(v), Some(t)) = (v.clone(), cur.clone()) {
        let z = f(v.zoom()).clamp(0.4, 4.0);
        v.set_zoom(z);
        w.keep_zoom(&t, z);
    };
    if let Some(h) = match tag { 1 => Some(Hit::New), 10 => Some(Hit::Reload), 17 => Some(Hit::Split), 20 => Some(Hit::Back), 21 => Some(Hit::Forward), 30 => Some(Hit::Star), _ => None } { w.tapped(h) }
    match tag {
        1 => drop(w.new_tab(HOME, true)),
        4 => w.focus_address(),
        5 => w.close_current(),
        6 => w.shell.close(),
        7 => w.reopen_closed(None),
        8 => if let Some(v) = v { v.print(&w.shell) },
        10 => if let Some(v) = v { w.reload_pressed(&v) },
        11 => w.find_bar(true),
        12 | 13 => w.find(tag == 13),
        14 => zoom(&|z| z * 1.1),
        15 => zoom(&|z| z / 1.1),
        16 => zoom(&|_| 1.0),
        17 => w.toggle_split(),
        18 => w.logins(),
        19 => w.mute(w.active.get()),
        20 => w.travel(true),
        21 => w.travel(false),
        22 => w.page("history"),
        23 => w.page("downloads"),
        24 => w.read(),
        25 => w.pop_video(w.active.get()),
        26 => w.show_vpn(true),
        27 => w.show_site(!w.site.get()),
        28 => w.show_kit(!w.kit.get()),
        29 => w.page("speed"),
        30 => bookmark(&w),
        31 => w.page("bookmarks"),
        32 => set_pref("marks", if pref_on("marks") { "0" } else { "1" }),
        40 => w.step(1),
        41 => w.step(-1),
        42 => w.list_tabs(""),
        44 => w.page("groups"),
        45 => w.toggle_side(),
        46 | 47 => w.step_space(if tag == 46 { 1 } else { -1 }),
        48 => w.new_space(),
        49 => w.clear(),
        50 => if let Some(t) = w.current() { w.favor(t.id, !t.fav.get()) },
        43 => if let Some(t) = w.current() { w.pin(t.id, !t.pinned.get()) },
        51..=59 => {
            let o = w.here();
            if let Some(t) = if tag == 59 { o.last() } else { o.get(tag as usize - 51) } { w.select(t.id) }
        }
        // Everything from a private window, or the place to choose what from the normal ones.
        80 => if w.private { w.start_over() } else { w.page("settings#delete") },
        60 => w.page("settings"),
        62 => w.page("settings#profiles"),
        63 => w.page("settings#about"),
        66 => w.page("settings#updates"),
        68 => w.page("settings#you"),
        69 => w.page("cards"),
        64 => w.page("settings#keys"),
        65 => w.show_chat(true, ""),
        67 => drop(normal().new_tab("https://aphelionbrowser.com/support", true)),
        61 => crate::update::restart(),
        70 => w.dev(""),
        71 => w.dev("console"),
        72 => w.dev("pick"),
        73 => w.dev("network"),
        90 => w.switch(0),
        91 | 92 => w.speed(Some(tag == 91), true),
        93 => w.speed(None, true),
        94 => w.read_aloud(),
        95 => w.write(),
        96 => { w.new_tab(ext::STORE, true); }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::{file_name, refused_words};
    use serde_json::{Value, json};
    #[test]
    fn a_refused_sign_in_in_words() {
        let day = 86400;
        let v = |at: i64, reason: &str, everyday: bool| json!({"at": at, "reason": reason, "everyday": everyday});
        assert_eq!(refused_words(&v(100 * day, "46", false), 100 * day + 5).as_deref(), Some("Google refused a sign-in (reason 46, another profile, today)"));
        assert_eq!(refused_words(&v(98 * day, "", true), 100 * day).as_deref(), Some("Google refused a sign-in (Everyday, 2 days ago)"));
        // Older than a week, from the future, or broken: nothing.
        for v in [v(93 * day, "46", true), v(101 * day, "46", true), json!({"at": "x"}), Value::Null] { assert_eq!(refused_words(&v, 100 * day), None, "{v}") }
    }
    #[test]
    fn names_every_system_takes() {
        let whole = |n: &str, room| { let (s, e) = file_name(n, room); s + &e };
        for (n, to) in [("a.pdf", "a.pdf"), ("a/b:c\\d.txt", "a_b_c_d.txt"), ("..hidden", "hidden"), ("", "download"), ("...", "download"), ("CON", "_CON"), ("nul.txt", "_nul.txt"), ("com1.tar.gz", "_com1.tar.gz"), ("com10.txt", "com10.txt"), ("console.log", "console.log"), ("name. . ", "name"), ("a\u{202e}gpj.exe", "agpj.exe"), (" räksmörgås.zip ", "räksmörgås.zip")] { assert_eq!(whole(n, 200), to, "{n}") }
        // Cut in the middle, never in the middle of a letter, and what kind of file it is stays.
        let long = whole(&format!("{}.jpeg", "å".repeat(300)), 101);
        assert!(long.len() <= 101 && long.ends_with("å.jpeg"), "{long}");
        assert!(whole(&"x".repeat(500), 100).len() == 100 && whole(&format!("a.{}", "b".repeat(300)), 100).len() == 100);
    }
}
