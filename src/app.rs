//! App-wide state shared by both systems: storage, windows, session, commands, downloads, settings.
use crate::plat::{self, View};
use crate::store::{Store, data_dir, now};
use crate::ui;
use crate::win::{HOME, Tab, Win};
use crate::{block, pages, vault};
use serde_json::{Value, json};
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

pub struct Download { pub id: u32, pub part: f64, pub done: bool }

pub struct App {
    pub store: RefCell<Store>,
    pub wins: RefCell<Vec<Rc<Win>>>,
    pub plat: plat::State,
    pub downloads: RefCell<Vec<Download>>,
    /// Block lists are in place; until then web pages wait here.
    ready: Cell<bool>,
    waiting: RefCell<Vec<Box<dyn FnOnce()>>>,
    hosts: OnceCell<HashSet<String>>,
    saving: Cell<bool>,
    pub quitting: Cell<bool>,
}

thread_local!(static APP: OnceCell<App> = const { OnceCell::new() });

pub fn with<R>(f: impl FnOnce(&App) -> R) -> R {
    APP.with(|a| f(a.get().expect("app started")))
}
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
    std::fs::create_dir_all(&dir).expect("data folder");
    let store = Store::open(&dir.join("hush.db")).expect("database");
    if store.on("quit_clear") { store.clear_history().ok(); }
    APP.with(|a| a.set(App { store: RefCell::new(store), wins: RefCell::default(), plat: plat::State::default(), downloads: RefCell::default(), ready: Cell::new(false), waiting: RefCell::default(), hosts: OnceCell::new(), saving: Cell::new(false), quitting: Cell::new(false) }).ok());
}
/// The first windows, and the timers that run as long as Hush does.
pub fn started() {
    if windows().is_empty() && !(pref("start") == "tabs" && restore()) { fresh() }
    // Never leave someone staring at an empty page if a list can't be read.
    plat::later(10.0, ready);
    plat::later(15.0, update_lists);
    minute();
}
fn minute() {
    plat::later(60.0, || {
        let m = pref("sleep").parse().unwrap_or(30);
        if m > 0 { for w in windows() { w.sleep_old(m) } }
        minute();
    });
}

// ── blocking ──

pub fn count(failed: &str) {
    with(|a| {
        let hosts = a.hosts.get_or_init(block::hosts);
        let n = failed.split(' ').filter(|h| block::is_blocked(hosts, h)).count();
        if n > 0 { a.store.borrow().count_blocked(pages::today(), n as i64).ok(); }
    });
}
/// Web pages wait for the block lists, so nothing slips through in the first moment after launch.
pub fn when_ready(url: &str, f: impl FnOnce() + 'static) {
    if !url.starts_with("http") || with(|a| a.ready.get()) { return f() }
    with(|a| a.waiting.borrow_mut().push(Box::new(f)));
}
pub fn ready() {
    with(|a| a.ready.set(true));
    for f in with(|a| a.waiting.take()) { f() }
}
/// Once a day, straight from the lists' own sites. New rules apply from the next launch.
pub fn update_lists() {
    let t = now();
    if with(|a| a.store.borrow().get("lists_at")).and_then(|t| t.parse::<i64>().ok()).is_some_and(|o| t - o < 86400) { return }
    with(|a| a.store.borrow().set("lists_at", &t.to_string()).ok());
    for (name, _, url) in block::LISTS {
        plat::fetch(url, move |d| {
            let kept = d.is_some_and(|d| block::keep(name, &d));
            if !kept || cfg!(feature = "drive") { eprintln!("hush: list {name} updated: {kept}") }
        });
    }
}
pub fn site_open(host: &str) -> bool {
    with(|a| { let s = a.store.borrow(); !s.on("shield") || s.is_open(host.trim_start_matches("www.")) })
}
pub fn toggle_shield(w: &Win) {
    let Some(t) = w.current().filter(|t| !t.host().is_empty()) else { return };
    with(|a| { let s = a.store.borrow(); s.set_open(&t.host(), !s.is_open(&t.host())).ok() });
    if let Some(v) = w.web() { v.load(&t.url.borrow().clone()) }
    w.shell.redraw();
}

// ── session ──

pub fn save_soon() {
    if with(|a| a.saving.replace(true)) { return }
    plat::later(1.0, || { with(|a| a.saving.set(false)); save() });
}
pub fn save() {
    with(|a| {
        let wins: Vec<Value> = a.wins.borrow().iter().filter(|w| !w.private).map(|w| {
            let tabs: Vec<Value> = w.tabs.borrow().iter().map(|t| json!({"u": *t.url.borrow(), "t": *t.title.borrow(), "g": *t.guess.borrow()})).collect();
            json!({"tabs": tabs, "at": w.tabs.borrow().iter().position(|t| t.id == w.active.get())})
        }).collect();
        // Closing the last window keeps its tabs for next time.
        if wins.iter().any(|w| w["tabs"].as_array().is_some_and(|t| !t.is_empty())) {
            a.store.borrow().set("session", &Value::from(wins).to_string()).ok();
        }
    });
}
fn restore() -> bool {
    let Some(v) = with(|a| a.store.borrow().get("session")).and_then(|s| serde_json::from_str::<Value>(&s).ok()) else { return false };
    let mut any = false;
    for w in v.as_array().into_iter().flatten() {
        let tabs = w["tabs"].as_array().cloned().unwrap_or_default();
        if tabs.is_empty() { continue }
        let win = window(false);
        let ids: Vec<u32> = tabs.iter().map(|t| win.restore(t["u"].as_str().unwrap_or(HOME), t["t"].as_str().unwrap_or(""), t["g"].as_str().map(String::from)).id).collect();
        win.regroup();
        win.select(ids[(w["at"].as_u64().unwrap_or(0) as usize).min(ids.len() - 1)]);
        any = true;
    }
    any
}

// ── windows ──

pub fn window(private: bool) -> Rc<Win> {
    let w = Win::new(plat::Shell::new(private), private);
    w.shell.bind(&w);
    with(|a| a.wins.borrow_mut().push(w.clone()));
    w.shell.show();
    w
}
pub fn fresh() { window(false).new_tab(HOME, true); }
/// A normal window: outside links never open in a private one.
pub fn normal() -> Rc<Win> {
    plat::key_win().filter(|w| !w.private).or_else(|| windows().into_iter().find(|w| !w.private)).unwrap_or_else(|| window(false))
}
/// Called by the window once it is closing.
pub fn closed(w: &Rc<Win>) {
    if with(|a| a.quitting.get()) { return }
    if !w.private { save() }
    w.close_all();
    let w = w.clone();
    // Freed after the system is done closing it. For a private window this also erases its data store.
    plat::later(0.0, move || {
        with(|a| a.wins.borrow_mut().retain(|x| !Rc::ptr_eq(x, &w)));
        drop(w);
        for w in windows() { w.media_changed() }
        if windows().is_empty() { plat::no_windows() }
    });
}
pub fn erase_private() {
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
    json!({"title": if m.title.is_empty() { t.name() } else { m.title }, "artist": if m.artist.is_empty() { t.host() } else { m.artist }, "art": art, "playing": t.loud(), "muted": t.muted.get(), "next": m.next, "prev": m.prev})
}
pub fn media(private: bool, what: &str) {
    let Some((w, t)) = now_playing(private) else { return };
    match what {
        "mute" => w.mute(t.id),
        "show" => { w.close_player(); w.select(t.id); w.shell.front() }
        "toggle" | "next" | "prev" => if let Some(v) = t.view.borrow().clone() { v.run(&format!("__hush.media('{what}')"), true) },
        _ => {}
    }
}

// ── downloads ──

/// Where a download goes: your folder, and never on top of another file.
pub fn download_path(name: &str) -> String {
    let bad = |c: char| c.is_control() || matches!(c, '/' | ':' | '\\') || (cfg!(windows) && matches!(c, '*' | '?' | '"' | '<' | '>' | '|'));
    let clean: String = name.chars().map(|c| if bad(c) { '_' } else { c }).collect();
    let clean = clean.trim_start_matches('.').trim().trim_end_matches('.');
    let name = if clean.is_empty() { "download" } else { clean };
    let own = std::path::PathBuf::from(pref("folder"));
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap_or_default();
    let dir = if own.is_dir() { own } else { std::path::PathBuf::from(home).join("Downloads") };
    let (stem, ext) = name.rsplit_once('.').filter(|(s, _)| !s.is_empty()).map_or((name, String::new()), |(s, e)| (s, format!(".{e}")));
    (1..).map(|i| dir.join(if i == 1 { name.to_string() } else { format!("{stem} {i}{ext}") })).find(|p| !p.exists()).unwrap().display().to_string()
}
pub fn download_started(private: bool, path: &str, url: &str) -> u32 {
    let id = next_id();
    with(|a| {
        if !private { a.store.borrow().add_download(path, url).ok(); }
        a.downloads.borrow_mut().push(Download { id, part: 0.0, done: false });
    });
    redraw_all();
    id
}
pub fn download_part(id: u32, part: f64) {
    with(|a| if let Some(d) = a.downloads.borrow_mut().iter_mut().find(|d| d.id == id) { d.part = part });
    redraw_all();
}
/// `path` is None when it failed or was stopped.
pub fn download_done(w: Option<Rc<Win>>, id: u32, path: Option<&str>) {
    with(|a| {
        let mut d = a.downloads.borrow_mut();
        if path.is_none() { d.retain(|d| d.id != id) } else if let Some(d) = d.iter_mut().find(|d| d.id == id) { d.done = true }
    });
    redraw_all();
    if let (Some(w), Some(p)) = (w.filter(|w| !w.tabs.borrow().is_empty()).or_else(plat::key_win), path) {
        let (path, name) = (p.to_string(), p.rsplit(['/', '\\']).next().unwrap_or("").to_string());
        w.ask(crate::win::Ask { title: "Download finished".into(), sub: name, acts: vec![(plat::SHOW_FILE, Box::new(move |_| plat::reveal(&path))), ("Done", Box::new(|_| {}))], tab: None, skip: None });
    }
}
pub fn download_look() -> Option<f64> {
    with(|a| {
        let d = a.downloads.borrow();
        let busy: Vec<f64> = d.iter().filter(|d| !d.done).map(|d| d.part).collect();
        if busy.is_empty() { (!d.is_empty()).then_some(2.0) } else { Some(busy.iter().sum::<f64>() / busy.len() as f64) }
    })
}
pub fn downloads_seen() {
    with(|a| a.downloads.borrow_mut().retain(|d| !d.done));
    redraw_all();
}

// ── settings and Hush's own pages ──

fn redraw_all() { for w in windows() { w.shell.redraw() } }
/// Page scripts carry some settings with them; hand every tab the new ones.
pub fn scripts_changed() {
    for w in windows() {
        for t in w.tabs.borrow().iter() { if let Some(v) = &*t.view.borrow() { v.scripts() } }
    }
}

pub fn bookmark(w: &Win) {
    if let Some(t) = w.current().filter(|t| t.web() && !w.private) {
        let (u, n) = (t.url.borrow().clone(), t.name());
        with(|a| a.store.borrow().toggle_bookmark(&u, &n).ok());
        w.shell.redraw();
    }
}

fn set_pref(k: &str, v: &str) {
    if !crate::store::PREFS.iter().any(|p| p.0 == k) || v.len() > 1000 { return }
    with(|a| a.store.borrow().set(k, v).ok());
    match k {
        "groups" => for w in windows() { for t in w.tabs.borrow().clone() { w.guess(&t) } w.regroup() },
        "notify" => scripts_changed(),
        "dock" => for w in windows() { w.place() },
        _ => {}
    }
    for w in windows() { w.shell.restyle(); w.shell.redraw() }
}

/// Buttons on Hush's own pages.
pub fn page_action(w: &Rc<Win>, view: &View, a: &str, v: &str) {
    let st = |f: &dyn Fn(&Store)| with(|a| f(&a.store.borrow()));
    match a {
        "go" => w.go(&crate::store::resolve(v, &w.engine())),
        "open" if matches!(v, "settings" | "history" | "bookmarks" | "downloads") => w.page(v),
        "media" => media(w.private, v),
        // A private window changes nothing outside itself.
        "tor" => {
            let (w, on) = (w.clone(), v == "on");
            // After this message is handled: switching closes the page that sent it.
            plat::later(0.0, move || w.set_tor(on));
        }
        "torstate" => view.run(&format!("tor({})", crate::tor::state()), false),
        _ if w.private => {}
        "favs" => if serde_json::from_str::<Vec<(String, String)>>(v).is_ok_and(|f| f.len() <= 12 && f.iter().all(|f| f.0.starts_with("http"))) {
            st(&|s| drop(s.set("favs", v)));
            favorite_icons(view);
        },
        "faviconless" => favorite_icons(view),
        "forget" => st(&|s| drop(s.forget(v))),
        "unbookmark" => st(&|s| if s.is_bookmarked(v) { s.toggle_bookmark(v, "").ok(); }),
        "clear" => st(&|s| drop(s.clear_history())),
        "set" => if let Ok([k, v]) = serde_json::from_str::<[String; 2]>(v) { set_pref(&k, &v) },
        "allow" => if let Ok((h, k, y)) = serde_json::from_str::<(String, String, Option<bool>)>(v) {
            st(&|s| drop(s.allow(&h, &k, y)));
            scripts_changed();
        },
        "reblock" => st(&|s| drop(s.set_open(v, false))),
        "unlearn" => { st(&|s| drop(s.unlearn())); for w in windows() { for t in w.tabs.borrow().clone() { w.guess(&t) } w.regroup() } }
        // Only files Hush downloaded, and only shown in their folder, never opened.
        "reveal" => if with(|a| a.store.borrow().downloads()).unwrap_or_default().iter().any(|d| d.title == v) { plat::reveal(v) },
        "folder" => if let Some(p) = w.shell.pick_folder() { set_pref("folder", &p); view.run(&format!("folder({})", Value::from(p)), false) },
        "unlogin" => if let Ok([o, u]) = serde_json::from_str::<[String; 2]>(v) { vault::remove(&o, &u) },
        "wipe" => plat::wipe(w),
        "default" => plat::make_default(),
        "import" => {
            let msg = match with(|a| a.store.borrow_mut().import_brave(&crate::store::brave_dir())) { Ok((b, h)) => format!("{b} bookmarks, {h} pages"), Err(e) => e };
            view.run(&format!("imported({})", Value::from(msg)), false);
        }
        _ => {}
    }
}

/// Icons for favorites Hush has never visited come straight from the site itself.
fn favorite_icons(view: &View) {
    for (url, _) in with(|a| a.store.borrow().favorites()) {
        let host = crate::store::host_of(&url);
        let v = view.clone();
        let give = move |url: &str, d: &[u8]| v.run(&format!("icon({},{})", Value::from(url), Value::from(pages::data_url(d))), false);
        if let Some(d) = with(|a| a.store.borrow().icon(&host)) { give(&url, &d); continue }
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
    pub fn act(title: &str, cmd: &str) -> Item { Item::Act { title: title.into(), cmd: cmd.into(), on: true, check: false } }
}

#[rustfmt::skip]
pub const MENUS: &[(&str, &[(&str, &str, u8, i32)])] = &[
    // modifiers: 0 = Cmd (Ctrl on Windows), 1 = +Shift, 2 = +Option (+Shift on Windows)
    ("File", &[("New Tab", "t", 0, 1), ("New Window", "n", 0, 2), ("New Private Window", "n", 1, 3), ("Open Location", "l", 0, 4), ("Close Tab", "w", 0, 5), ("Close Window", "w", 1, 6), ("Reopen Closed Tab", "t", 1, 7), ("Print", "p", 0, 8)]),
    ("View", &[("Reload", "r", 0, 10), ("Find on Page", "f", 0, 11), ("Find Next", "g", 0, 12), ("Find Previous", "g", 1, 13), ("Zoom In", "+", 0, 14), ("Zoom Out", "-", 0, 15), ("Actual Size", "0", 0, 16), ("Split View", "s", 1, 17), ("Fill Saved Login", "l", 1, 18)]),
    ("History", &[("Back", "[", 0, 20), ("Forward", "]", 0, 21), ("Show History", "y", 0, 22), ("Downloads", "j", 0, 23)]),
    ("Bookmarks", &[("Bookmark This Page", "d", 0, 30), ("Show Bookmarks", "b", 1, 31)]),
    ("Tabs", &[("Mute Tab", "m", 1, 19), ("Next Tab", "]", 1, 40), ("Previous Tab", "[", 1, 41), ("Tab 1", "1", 0, 51), ("Tab 2", "2", 0, 52), ("Tab 3", "3", 0, 53), ("Tab 4", "4", 0, 54), ("Tab 5", "5", 0, 55), ("Tab 6", "6", 0, 56), ("Tab 7", "7", 0, 57), ("Tab 8", "8", 0, 58), ("Last Tab", "9", 0, 59)]),
    ("Developer", &[("Developer Tools", "i", 2, 70), ("Console", "j", 2, 71), ("Pick an Element", "c", 2, 72), ("Network", "k", 2, 73)]),
];

pub fn command(tag: i32, w: Option<Rc<Win>>) {
    match tag {
        2 => return fresh(),
        3 => return drop(window(true).new_tab(HOME, true)),
        _ => {}
    }
    let Some(w) = w.or_else(plat::key_win) else {
        if matches!(tag, 1 | 4) { fresh() } else if tag == 60 { window(false).new_tab("hush://settings", true); }
        return;
    };
    // A locked private window accepts nothing but closing.
    if w.locked.get() && tag != 6 { return }
    let v = w.web();
    let zoom = |f: &dyn Fn(f64) -> f64| if let (Some(v), Some(t)) = (w.web(), w.current()) {
        let z = f(v.zoom()).clamp(0.4, 4.0);
        v.set_zoom(z);
        if t.web() && !w.private { with(|a| a.store.borrow().set(&format!("zoom:{}", t.host()), &format!("{z:.2}")).ok()); }
    };
    match tag {
        1 => drop(w.new_tab(HOME, true)),
        4 => w.focus_address(),
        5 => w.close_tab(w.active.get()),
        6 => w.shell.close(),
        7 => { let u = w.closed.borrow_mut().pop(); if let Some(u) = u { w.new_tab(&u, true); } }
        8 => if let Some(v) = v { v.print(&w.shell) },
        10 => if let Some(v) = v { v.reload() },
        11 => w.shell.find_bar(true),
        12 | 13 => if let Some(v) = v { v.find(&w.shell.finding(), tag == 13) },
        14 => zoom(&|z| z * 1.1),
        15 => zoom(&|z| z / 1.1),
        16 => zoom(&|_| 1.0),
        17 => w.toggle_split(),
        18 => w.logins(),
        19 => w.mute(w.active.get()),
        20 => if let Some(v) = v { v.back() },
        21 => if let Some(v) = v { v.forward() },
        22 => w.page("history"),
        23 => { downloads_seen(); w.page("downloads") }
        30 => bookmark(&w),
        31 => w.page("bookmarks"),
        40 => w.step(1),
        41 => w.step(-1),
        51..=59 => {
            let o = w.order();
            if let Some(t) = if tag == 59 { o.last() } else { o.get(tag as usize - 51) } { w.select(t.id) }
        }
        60 => w.page("settings"),
        70 => w.dev(""),
        71 => w.dev("console"),
        72 => w.dev("pick"),
        73 => w.dev("network"),
        _ => {}
    }
}
