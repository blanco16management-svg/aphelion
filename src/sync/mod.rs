//! The same favorites, bookmarks, tabs, groups, profiles and look on every device you connect. The server only passes locked boxes on.
//! See sync/PROTOCOL.md beside the server.
//!
//! `nudge` says that something may be different. Then what is there is compared with the book, what changed goes out, and what others
//! changed comes in. Nothing of private windows is ever looked at. Of profiles that use Tor neither they themselves, nor their tabs, nor the
//! groups that only have such tabs. Favorites and bookmarks belong to no profile, so one you add there goes along like any other.

pub mod book;
pub mod lock;
pub mod pair;
pub mod wire;

use crate::win::{Ask, Win};
use crate::{app, plat, profile, ui};
use book::{Book, Entry, FAVORITES, places, web};
use lock::{Key, Ring, b64, hex, random, un64};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;
use wire::{News, Wire};

/// Which settings go along. Nothing that deletes something, that locks, or that belongs to one computer.
const SETTINGS: &[&str] = &[
    "engine", "accent", "tint", "light", "gold", "clock", "scene", "home_galaxy", "home_favs", "home_music", "home_count", "home_me", "home_motion", "home_nums", "home_day", "home_weather",
    "home_clock", "home_place", "home_say", "home_words", "home_sizes", "home_dates", "weather_place", "weather_unit", "shield", "blocking", "groups", "clean", "signal", "https",
    "sounds", "sound_style", "sound_volume", "x_dark", "x_copy", "x_calm", "x_calm_shorts", "x_calm_next", "x_calm_talk", "tabs_at",
];
/// What protects you. Another device can turn these on here, and never off. Turned off, that stays on the device where you did it.
const PROTECTS: [&str; 4] = ["shield", "https", "clean", "signal"];
const GROUP_COLORS: [&str; 8] = ["Pink", "Blue", "Green", "Orange", "Violet", "Teal", "Yellow", "Coral"];
const PLACE: (&str, &str) = ("aphelion", "sync");

/// The secret of this device. It lies in the system's own vault, never in the database.
#[derive(Clone)]
struct Keys { device: String, token: String, mine: Key, name: String, ring: Ring }
impl Keys {
    fn new() -> Keys { Keys { device: hex(&random::<8>()), token: hex(&random::<32>()), mine: random(), name: computer_name(), ring: Ring::new() } }
    fn json(&self) -> Value { json!({"device": self.device, "token": self.token, "key": b64(&self.mine), "name": self.name, "ring": self.ring.json()}) }
    fn from(v: &Value) -> Option<Keys> { let s = |k: &str| v[k].as_str().map(String::from); Some(Keys { device: s("device")?, token: s("token")?, mine: un64(v["key"].as_str()?)?.try_into().ok()?, name: s("name")?, ring: Ring::from(&v["ring"])? }) }
    fn card(&self) -> Value { json!({"id": self.device, "name": self.name, "kind": "computer", "pub": b64(&lock::public(&self.mine))}) }
    /// How another device gets in: what the server has to know, and what goes with it.
    fn entry(&self) -> Value { json!({"id": self.device, "token": lock::token_hash(&self.token), "kind": "computer"}) }
    fn save(&self) -> bool { keep(Some(&self.json().to_string())) }
}
/// A test has a file instead of the vault. Without one it keeps nothing.
#[cfg(feature = "drive")]
fn pretend() -> Option<std::path::PathBuf> { Some(std::env::var_os("APHELION_VAULT").map_or_else(|| crate::store::data_dir().join("sync.test"), |v| { let mut v = v; v.push(".sync"); v.into() })) }
#[cfg(not(feature = "drive"))]
fn pretend() -> Option<std::path::PathBuf> { None }
fn keep(v: Option<&str>) -> bool {
    match (pretend(), v) {
        (Some(p), Some(v)) => std::fs::write(p, v).is_ok(),
        (Some(p), None) => std::fs::remove_file(p).is_ok(),
        (None, Some(v)) => plat::set_secret(PLACE.0, PLACE.1, v).is_ok(),
        (None, None) => { plat::drop_secret(PLACE.0, PLACE.1); true }
    }
}
fn kept() -> Option<Keys> {
    let s = match pretend() { Some(p) => std::fs::read_to_string(p).ok(), None => plat::secret(PLACE.0, PLACE.1) }?;
    Keys::from(&serde_json::from_str(&s).ok()?)
}
/// What this computer is called, without what only networks need.
fn computer_name() -> String {
    let n = plat::called();
    // Windows makes up a name when you don't choose one, and nobody knows a computer by that.
    if n.starts_with("DESKTOP-") { return "Windows PC".into() }
    if n.starts_with("LAPTOP-") { return "Windows laptop".into() }
    let n: String = n.replace(".local", "").replace(['-', '_'], " ").chars().filter(|c| !c.is_control()).take(40).collect();
    if n.trim().is_empty() { "Computer".into() } else { n.trim().into() }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
enum How { #[default] Fine, Busy, Away, Full, /// Its key doesn't fit any more: it has to be connected again.
    Lost }
#[derive(Default)]
struct State {
    keys: Option<Keys>,
    book: Book,
    how: How,
    busy: bool,
    /// Something happened while it was busy: whether there is news on the server as well.
    again: Option<bool>,
    /// The first time together: nothing here counts as deleted, and what was there first wins.
    joining: bool,
    /// Which settings you changed since the last look.
    touched: HashSet<String>,
    live: Option<Wire>,
    tries: u32,
    turn: u32,
    waiting: bool,
    /// Something went wrong, and there is one look later on. Until then nothing that changes here asks the server. `slow`: it said so itself.
    resting: bool,
    slow: bool,
    /// Goes up with every such look, so only the last one counts.
    retry: u32,
    devices: Vec<Value>,
    support: String,
    removed: bool,
}
thread_local!(static S: RefCell<State> = RefCell::default());
fn s<R>(f: impl FnOnce(&mut State) -> R) -> R { S.with(|s| f(&mut s.borrow_mut())) }
fn get(k: &str) -> Option<String> { app::with(|a| a.store.borrow().get(k)) }
fn set(k: &str, v: &str) { app::with(|a| a.store.borrow().set(k, v).ok()); }
fn millis() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64) }

fn host() -> String {
    #[cfg(feature = "drive")]
    if let Ok(h) = std::env::var("APHELION_SYNC") { return h }
    "https://sync.aphelionbrowser.com".into()
}
fn socket(path: &str) -> String { format!("{}/{path}", host().replacen("http", "ws", 1)) }

type Said = Result<Value, (u16, String)>;
/// Asks the server. What went wrong: the status and its one word, or 0 when nobody answered.
fn ask(method: &'static str, path: &str, token: Option<&str>, body: Option<Value>, done: impl FnOnce(Said) + 'static) {
    plat::send(method, &format!("{}/{path}", host()), token, "application/json", body.map(|b| b.to_string().into_bytes()), 4_000_000, move |r| done(match r {
        None => Err((0, "away".into())),
        Some((status, b)) => {
            let v: Value = serde_json::from_slice(&b).unwrap_or(Value::Null);
            if (200..300).contains(&status) && v.is_object() { Ok(v) } else { Err((status, v["error"].as_str().unwrap_or("").into())) }
        }
    }));
}
/// The same for something in our own space.
fn mine(method: &'static str, path: &str, body: Option<Value>, done: impl FnOnce(Said) + 'static) {
    let Some((space, token)) = s(|s| s.keys.as_ref().map(|k| (k.ring.space.clone(), k.token.clone()))) else { return };
    ask(method, &format!("1/space/{space}{path}"), Some(&token), body, move |r| {
        // Another space since then: this answer isn't for us.
        if s(|s| s.keys.as_ref().is_none_or(|k| k.ring.space != space)) { return }
        done(r)
    });
}

// ── whether phones can connect yet ──

/// The server says so. Until then Aphelion doesn't mention any of this.
pub fn open() -> bool { get("sync_open").is_some_and(|o| o == "1") }
pub fn on() -> bool { s(|s| s.keys.is_some()) }
pub fn ask_open(always: bool, then: impl FnOnce(bool) + 'static) {
    let last = get("sync_open_at").and_then(|t| t.parse().ok()).unwrap_or(0);
    if !always && (crate::store::now() - last).abs() < 6 * 3600 { return then(open()) }
    ask("GET", "1/open", None, None, move |r| {
        if let Ok(v) = &r { set("sync_open", if v["phone"] == true { "1" } else { "0" }); set("sync_open_at", &crate::store::now().to_string()) }
        then(open())
    });
}

// ── the beginning and the end ──

pub fn started() {
    // The vault can take a moment, and nothing waits for this.
    plat::later(3.0, || {
        // Without sync nothing is asked here. Settings and the introduction ask when they are opened.
        if get("sync_on").is_none_or(|o| o != "1") { return }
        let Some(k) = kept() else { return s(|s| s.how = How::Lost) };
        begin(k, false);
    });
}
fn begin(k: Keys, joining: bool) {
    let rows = app::with(|a| a.store.borrow().sync_rows());
    let n = |k: &str| get(k).and_then(|v| v.parse().ok()).unwrap_or(0);
    let (rev, newest, support) = (n("sync_rev"), n("sync_newest"), get("sync_support").unwrap_or_default());
    s(|s| {
        s.book = Book { items: rows.iter().filter_map(|(id, v)| Some((id.clone(), Entry::from(&serde_json::from_str(v).ok()?)?))).collect(), rev, newest, me: k.device.clone(), changed: HashSet::new() };
        (s.keys, s.how, s.joining, s.support, s.removed) = (Some(k), How::Fine, joining || rev == 0, support, false);
        (s.resting, s.slow, s.retry) = (false, false, s.retry + 1);
    });
    set("sync_on", "1");
    ring_then(|| { read_devices(); kick(true) });
    listen();
}
fn write_down() {
    let (rows, rev, newest) = s(|s| { let b = &mut s.book; (b.changed.drain().filter_map(|id| b.items.get(&id).map(|e| (id.clone(), e.json().to_string()))).collect::<Vec<_>>(), b.rev, b.newest) });
    app::with(|a| { let t = a.store.borrow(); t.sync_put(&rows).ok(); t.set("sync_rev", &rev.to_string()).ok(); t.set("sync_newest", &newest.to_string()).ok(); });
}
/// This computer goes on alone. Everything that is here stays here.
fn forget(removed: bool) {
    s(|s| { let (turn, retry) = (s.turn + 1, s.retry + 1); *s = State { removed, turn, retry, ..Default::default() } });
    keep(None);
    app::with(|a| { let t = a.store.borrow(); t.sync_forget().ok(); for k in ["sync_on", "sync_rev", "sync_newest", "sync_support"] { t.set(k, "").ok(); } });
    if removed { tell("Sync is off", "This computer was removed on another device, or everything was deleted there. What you have here stays.") }
    show();
}
fn tell(title: &str, sub: &str) {
    let w = plat::key_win().filter(|w| !w.private).or_else(|| app::windows().into_iter().find(|w| !w.private));
    if let Some(w) = w { w.ask(Ask { page: false, bar: None, title: title.into(), sub: sub.into(), acts: vec![("OK", Box::new(|_| {}))], tab: None, skip: None }) }
}

/// Aphelion is about to end. What wasn't sent yet is in the book, and goes the next time.
pub fn leaving() { if on() { look_over(); write_down() } let live = s(|s| { s.turn += 1; s.live.take() }); drop(live); pair::stop(true) }

// ── the round ──

/// Something may have changed here.
pub fn nudge() {
    if !on() || s(|s| std::mem::replace(&mut s.waiting, true)) { return }
    // While it rests, the look that comes then takes this along.
    plat::later(2.0, || if !s(|s| { s.waiting = false; s.resting }) { kick(false) });
}
/// You changed a setting yourself.
pub fn setting(k: &str) { if SETTINGS.contains(&k) && on() { s(|s| s.touched.insert(k.into())); nudge() } }

/// One round: get the news if there is any, look at what changed here, and send that.
fn kick(pull: bool) {
    let go = s(|s| {
        if s.keys.is_none() || s.how == How::Lost { return false }
        if s.busy { s.again = Some(pull || s.again == Some(true)); return false }
        s.busy = true;
        if pull { s.how = How::Busy }
        true
    });
    if !go { return }
    if pull { return fetch(false) }
    // The first time together isn't over before everything is here.
    if s(|s| s.joining) { return fetch(false) }
    look_over();
    send(0)
}
fn done(how: How) {
    write_down();
    let again = s(|s| { s.busy = false; s.how = how; s.again.take() });
    show();
    if matches!(how, How::Away | How::Full) { return rest() }
    s(|s| (s.tries, s.resting, s.slow, s.retry) = (0, false, false, s.retry + 1));
    if let (How::Fine | How::Busy, Some(p)) = (how, again) { kick(p) }
}
/// One look later on, however many things went wrong. Every time in a row it takes longer.
fn rest() {
    let (wait, mine) = s(|s| { s.tries = (s.tries + 1).min(7); s.retry += 1; s.resting = true; (5.0 * f64::from(1u32 << s.tries.min(6)), s.retry) });
    #[cfg(feature = "drive")]
    println!("sync rests {wait}");
    plat::later(wait, move || if s(|s| s.resting && s.retry == mine) { kick(true) });
}
/// What to do when the server says no.
fn no(e: (u16, String), then: impl FnOnce() + 'static) {
    match (e.0, e.1.as_str()) {
        (401, _) => forget(true),
        (409, "epoch") => ring_then(then),
        (429, _) => { s(|s| (s.tries, s.slow) = (s.tries.max(4), true)); done(How::Away) }
        (507, _) => { s(|s| s.slow = true); done(How::Full) }
        _ => { s(|s| s.slow = false); done(How::Away) }
    }
}
/// `all`: everything from the beginning, after a very long time away.
fn fetch(all: bool) {
    let after = s(|s| s.book.rev);
    mine("GET", &format!("/items?after={after}"), None, move |r| match r {
        Ok(v) => {
            bring(&v);
            if v["more"] == true { return fetch(all) }
            let mut kinds: Vec<String> = vec![];
            if all { s(|s| { let rev = s.book.rev; let b = &mut s.book; let old: Vec<String> = b.items.iter().filter(|e| e.1.rev < 0).map(|e| e.0.clone()).collect(); for id in old { let e = b.items.get_mut(&id).unwrap(); if e.fresh { e.rev = 0 } else { (e.rev, e.gone, e.v) = (rev, true, Value::Null); kinds.push(e.kind.clone()) } b.changed.insert(id); } }) }
            let newer = v["epoch"].as_u64().unwrap_or(0) as u32 > s(|s| s.keys.as_ref().map_or(0, |k| k.ring.epoch()));
            let first = s(|s| std::mem::take(&mut s.joining));
            if first { add_mine(); kinds = ["favorite", "bookmark", "group", "profile", "setting"].map(String::from).to_vec() }
            put_in(&kinds);
            if newer { ring_then(|| { s(|s| s.book.rev = 0); fetch(false) }) } else { send(0) }
        }
        Err((410, _)) if !all => { s(|s| { s.book.rev = 0; for e in s.book.items.values_mut() { e.rev = -1 } }); fetch(true) }
        Err(e) => no(e, || fetch(false)),
    });
}
/// News, all the way. What changed here goes into the book first: after this it would look as if it hadn't.
fn bring(v: &Value) {
    if s(|s| s.joining) { take(v); return }
    look_over();
    put_in(&take(v));
}
/// News from the server goes into the book. Which kinds are different now.
fn take(v: &Value) -> Vec<String> {
    s(|s| {
        let Some(ring) = s.keys.as_ref().map(|k| k.ring.clone()) else { return vec![] };
        let now = millis();
        let kinds = v["items"].as_array().into_iter().flatten().filter_map(|i| s.book.take(&ring, i, now)).collect();
        if let Some(r) = v["rev"].as_i64() { s.book.rev = s.book.rev.max(r) }
        kinds
    })
}
fn send(round: u32) {
    let (parcel, epoch) = s(|s| s.keys.as_ref().map_or((vec![], 0), |k| (s.book.parcel(&k.ring), k.ring.epoch())));
    if parcel.is_empty() { return done(How::Fine) }
    // Something is always newer on the other side. It can wait for the next time.
    if round > 60 { return done(How::Away) }
    let items: Vec<Value> = parcel.iter().map(|p| p.2.clone()).collect();
    mine("POST", "/items", Some(json!({"epoch": epoch, "items": items})), move |r| match r {
        Ok(v) => {
            s(|s| for (id, t, _) in &parcel { if let Some(r) = v["saved"][id].as_i64() { s.book.sent(id, *t, r) } });
            bring(&json!({"items": v["other"]}));
            // Everything up to here is known, unless someone else was in between: then the live connection says so, or the next look does.
            send(round + 1)
        }
        Err(e) => no(e, move || send(round + 1)),
    });
}

// ── what is here ──

fn look_over() {
    let now = millis();
    let Some(ring) = s(|s| s.keys.as_ref().map(|k| k.ring.clone())) else { return };
    let (favs, marks, profiles) = app::with(|a| { let t = a.store.borrow(); (t.get("favs").and_then(|f| serde_json::from_str::<Vec<(String, String)>>(&f).ok()), t.bookmarks().ok(), t.profiles()) });
    let (card, tabs, groups) = (s(|s| s.keys.as_ref().unwrap().card()), open_tabs(), crate::groups::named());
    let touched: Vec<(String, String)> = s(|s| s.touched.drain().collect::<Vec<_>>()).into_iter().map(|k| { let v = app::pref(&k); (k, v) }).collect();
    s(|s| {
        let b = &mut s.book;
        // Favorites nobody chose are only a guess of this computer.
        if let Some(f) = favs {
            let f: Vec<_> = f.into_iter().filter(|f| web(&f.0)).collect();
            let had: Vec<Option<String>> = f.iter().map(|f| b.find(&ring, "favorite", &f.0).map(|e| e.text("order").to_string())).collect();
            let last = b.favorites().last().map(|e| e.1.text("order").to_string());
            let mut at = places(&had);
            // New ones come after all others, also after those there is no room for here.
            if let (Some(i), Some(last)) = (had.iter().rposition(Option::is_some), last) && i + 1 < at.len() { let mut o = last.max(at[i].clone()); for x in &mut at[i + 1..] { o = book::between(&o, ""); *x = o.clone() } }
            let ids: HashSet<String> = f.iter().map(|f| ring.item("favorite", &f.0)).collect();
            for ((url, title), order) in f.iter().zip(at) { b.put(&ring, "favorite", url, json!({"url": url, "title": title, "order": order}), now) }
            for id in b.missing("favorite", &ids) { b.delete(&id, now) }
        }
        if let Some(m) = marks {
            let m: Vec<_> = m.into_iter().filter(|m| web(&m.url)).collect();
            let ids: HashSet<String> = m.iter().map(|m| ring.item("bookmark", &m.url)).collect();
            for m in &m { b.put(&ring, "bookmark", &m.url, json!({"url": m.url, "title": m.title, "added": m.last}), now) }
            for id in b.missing("bookmark", &ids) { b.delete(&id, now) }
        }
        // Everyday is always there, so without it the list couldn't be read, and nothing was deleted.
        if profiles.iter().any(|p| p.id == 0) {
            let l: Vec<(String, &profile::Profile)> = profiles.iter().filter(|p| p.id != 0 && !p.key.is_empty() && p.route != profile::Route::Tor).map(|p| (ring.item("profile", &p.key), p)).collect();
            // One that was deleted on another device stays here, with its logins, but goes nowhere from here. If it was this one that took it away, by Tor, it is back.
            for (id, p) in &l { if b.items.get(id).is_none_or(|e| !e.gone || e.d == b.me) { b.put(&ring, "profile", &p.key, json!({"id": p.key, "name": p.name, "color": p.color}), now) } }
            let ids: HashSet<String> = l.into_iter().map(|p| p.0).collect();
            for id in b.missing("profile", &ids) { b.delete(&id, now) }
        }
        for g in groups {
            if !b.items.get(&ring.item("group", &g.0)).is_some_and(|e| e.gone) { 
                // The phone gives them no color, and it isn't for us to send one back.
                let mut v = json!({"id": g.0, "name": g.1});
                if b.find(&ring, "group", &g.0).is_none_or(|e| !e.v["color"].is_null()) { v["color"] = json!(GROUP_COLORS[g.2 % 8]) }
                b.put(&ring, "group", &g.0, v, now)
            }
        }
        // What says "on" goes when you turn a protection off here. Otherwise the next news would turn it on again.
        for (k, v) in touched { if PROTECTS.contains(&&*k) && v != "1" { b.delete(&ring.item("setting", &k), now) } else { b.put(&ring, "setting", &k, json!({"key": k, "value": v}), now) } }
        let me = b.me.clone();
        b.put(&ring, "card", &me, card, now);
        // Only having looked at another one isn't news.
        let plain = |v: &Value| v["tabs"].as_array().into_iter().flatten().map(|t| json!([t["url"], t["title"], t["group"], t["pinned"]])).collect::<HashSet<_>>();
        if b.find(&ring, "tabs", &me).is_none_or(|e| plain(&e.v) != plain(&tabs) || e.v["name"] != tabs["name"]) { b.put(&ring, "tabs", &me, tabs, now) }
    });
}
/// Your open pages, the ones you used last first.
fn open_tabs() -> Value {
    let tor: HashSet<u32> = profile::all().into_iter().filter(|p| p.route == profile::Route::Tor).map(|p| p.id).collect();
    let mut all: Vec<(i64, Value)> = vec![];
    for w in app::windows().iter().filter(|w| !w.private) {
        for t in w.tabs.borrow().iter() {
            let url = t.url.borrow().clone();
            if !web(&url) || tor.contains(&t.profile.get()) || crate::net::is_local(&crate::store::host_of(&url)) { continue }
            let title: String = t.name().chars().take(200).collect();
            let mut v = json!({"url": url, "title": title, "pinned": t.pinned.get(), "last": t.used.get()});
            if let Some(g) = t.group.borrow().as_ref().and_then(|g| crate::groups::far(g)) { v["group"] = json!(g) }
            all.push((t.used.get(), v));
        }
    }
    all.sort_by_key(|t| std::cmp::Reverse(t.0));
    let mut size = 0;
    let tabs: Vec<Value> = all.into_iter().take(500).map(|t| t.1).take_while(|t| { size += t.to_string().len(); size < 180_000 }).collect();
    json!({"name": s(|s| s.keys.as_ref().map(|k| k.name.clone())), "kind": "computer", "at": crate::store::now(), "tabs": tabs})
}
/// The first time together: only what the others don't have is added.
fn add_mine() {
    let Some(ring) = s(|s| s.keys.as_ref().map(|k| k.ring.clone())) else { return };
    // Groups with the same name become one.
    let known: Vec<(String, String)> = s(|s| s.book.of("group").map(|e| (e.1.text("name").to_string(), e.1.name.clone())).collect());
    crate::groups::meet(&known);
    let own: Vec<String> = SETTINGS.iter().filter(|k| get(k).is_some_and(|v| v != default(k))).filter(|k| s(|s| s.book.find(&ring, "setting", k).is_none())).map(|k| k.to_string()).collect();
    s(|s| {
        s.touched = own.into_iter().collect();
        // What is there already is here as well now, with the words it has there.
        for k in ["favorite", "bookmark"] { let ids: Vec<String> = s.book.of(k).map(|e| e.0.clone()).collect(); for id in ids { s.book.is_here(&id, false) } }
    });
    let there: HashSet<String> = s(|s| ["favorite", "bookmark", "group", "profile"].iter().flat_map(|k| s.book.of(k).map(|e| e.0.clone()).collect::<Vec<_>>()).collect());
    let before: Vec<(String, Entry)> = s(|s| there.iter().map(|id| (id.clone(), s.book.items[id].clone())).collect());
    look_over();
    s(|s| for (id, e) in before { s.book.items.insert(id.clone(), e); s.book.changed.insert(id); });
}
fn default(k: &str) -> &'static str { crate::store::PREFS.iter().find(|p| p.0 == k).map_or("", |p| p.1) }

// ── what others changed ──

/// Puts what is in the book where it belongs.
fn put_in(kinds: &[String]) {
    let is = |k: &str| kinds.iter().any(|x| x == k);
    if kinds.is_empty() { return }
    if is("favorite") {
        let (new, ids): (Vec<(String, String)>, Vec<(String, bool)>) = s(|s| { let f = s.book.favorites(); (f.iter().take(FAVORITES).map(|e| (e.1.name.clone(), e.1.text("title").to_string())).collect(), f.iter().enumerate().map(|(i, e)| (e.0.clone(), i < FAVORITES)).collect()) });
        let any = s(|s| s.book.items.values().any(|e| e.kind == "favorite"));
        if any && !(new.is_empty() && get("favs").is_none()) {
            let v = json!(new).to_string();
            if get("favs").as_deref() != Some(&v) { set("favs", &v); app::favorites_changed() }
            s(|s| for (id, h) in ids { s.book.is_here(&id, h) });
        }
    }
    if is("bookmark") {
        let all: Vec<(String, Entry)> = s(|s| s.book.items.iter().filter(|e| e.1.kind == "bookmark").map(|e| (e.0.clone(), e.1.clone())).collect());
        let mut any = false;
        app::with(|a| {
            let t = a.store.borrow();
            let there: std::collections::HashMap<String, (String, i64)> = t.bookmarks().unwrap_or_default().into_iter().map(|p| (p.url, (p.title, p.last))).collect();
            for (_, e) in &all {
                let now = there.get(&e.name);
                // One that is only in the book as deleted, and was here until now.
                if e.gone { if e.here && now.is_some() { t.set_bookmark(&e.name, None).ok(); any = true } continue }
                let want = (e.text("title").to_string(), e.v["added"].as_i64().unwrap_or(0));
                if web(&e.name) && now != Some(&want) { t.set_bookmark(&e.name, Some((&want.0, want.1))).ok(); any = true }
            }
        });
        s(|s| for (id, e) in all { s.book.is_here(&id, !e.gone && web(&e.name)) });
        if any { app::bookmarks_changed() }
    }
    if is("group") { let l: Vec<(String, String, Option<usize>)> = s(|s| s.book.of("group").filter(|e| !e.1.name.is_empty() && !e.1.text("name").is_empty()).map(|e| (e.1.name.clone(), e.1.text("name").chars().take(40).collect(), GROUP_COLORS.iter().position(|c| *c == e.1.text("color")))).collect());
        let left = crate::groups::from_far(&l);
        // Two devices made the same group at the same time. The number that isn't used any more goes, if it came from here.
        s(|s| { let Some(ring) = s.keys.as_ref().map(|k| k.ring.clone()) else { return }; for id in left { let id = ring.item("group", &id); if s.book.items.get(&id).is_some_and(|e| e.d == s.book.me) { s.book.delete(&id, millis()) } } });
    }
    if is("profile") {
        let l: Vec<(String, String, String)> = s(|s| s.book.of("profile").map(|e| (e.1.name.clone(), e.1.text("name").chars().take(24).collect(), e.1.text("color").to_string())).collect());
        let mut all = profile::all();
        for (key, name, color) in l {
            if key.len() != 32 || !key.bytes().all(|b| b.is_ascii_hexdigit()) || name.trim().is_empty() || !plat::PROFILES { continue }
            let color = if ui::ACCENTS.iter().any(|a| a.0 == color) { color } else { "Silver".into() };
            match all.iter().find(|p| p.key == key) {
                // One that goes through Tor here is none of the others' business, and theirs none of its.
                Some(p) if p.route == profile::Route::Tor || p.name == name && p.color == color => {}
                Some(p) => profile::save(&profile::Profile { name, color, ..p.clone() }),
                // Its own empty place here. How it connects is never passed on.
                None => { let p = profile::Profile { id: all.iter().map(|p| p.id).max().unwrap_or(0) + 1, name, color, route: Default::default(), key }; profile::save(&p); all.push(p) }
            }
        }
        // They are here now, so when one is missing later, you deleted it.
        s(|s| { let Some(ring) = s.keys.as_ref().map(|k| k.ring.clone()) else { return }; for p in all.iter().filter(|p| p.id != 0 && p.route != profile::Route::Tor) { s.book.is_here(&ring.item("profile", &p.key), true) } });
        for w in app::windows() { w.shell.redraw() }
    }
    if is("setting") {
        let l: Vec<(String, String)> = s(|s| s.book.of("setting").map(|e| (e.1.text("key").to_string(), e.1.text("value").to_string())).collect());
        for (k, v) in l {
            if !SETTINGS.contains(&&*k) || v.len() > 1000 || app::pref(&k) == v || !fits(&k, &v) { continue }
            app::set_pref_quietly(&k, &v);
        }
    }
    if is("page") { arrived() }
    if is("tabs") || is("card") { app::far_changed() }
    show();
}
/// Whether a value from elsewhere is one this version knows, and one that doesn't take protection away.
fn fits(k: &str, v: &str) -> bool {
    let of = |l: &[&str]| l.contains(&v);
    match k {
        k if PROTECTS.contains(&k) => v == "1",
        "blocking" => v == "strict" || v == "standard" && get("blocking_hand").is_none_or(|h| h != "strict"),
        "engine" => crate::store::ENGINES.iter().any(|e| e.0 == v),
        "accent" => ui::ACCENTS.iter().any(|a| a.0 == v),
        "clock" => of(&["24", "12"]),
        "tabs_at" => of(&["top", "side"]),
        "home_clock" => of(&["normal", "off", "small", "large"]),
        "home_place" => of(&["", "high", "middle", "low"]),
        "sound_style" => of(&["Deep", "Soft", "Crisp"]),
        "home_galaxy" | "home_words" | "home_say" | "weather_place" | "weather_unit" | "scene" | "sound_volume" => true,
        "home_sizes" => serde_json::from_str::<Value>(v).is_ok_and(|v| v.is_object()),
        "home_dates" => serde_json::from_str::<Value>(v).is_ok_and(|v| v.is_array()),
        _ => of(&["1", "0"]),
    }
}

// ── pages from one device to another ──

/// The devices you can send a page to: id and name.
pub fn others() -> Vec<(String, String)> { s(|s| { let me = s.keys.as_ref().map(|k| k.device.clone()).unwrap_or_default(); s.devices.iter().filter(|d| d["id"] != json!(me)).map(|d| (d["id"].as_str().unwrap_or("").into(), d["name"].as_str().unwrap_or("Device").into())).collect() }) }
pub fn send_page(w: &Rc<Win>, to: &str, url: &str, title: &str) {
    let Some((ring, name)) = s(|s| s.keys.as_ref().map(|k| (k.ring.clone(), k.name.clone()))).filter(|_| web(url)) else { return };
    let title: String = title.chars().take(200).collect();
    s(|s| s.book.put(&ring, "page", &hex(&random::<16>()), json!({"url": url, "title": title, "from": name, "to": to, "at": crate::store::now()}), millis()));
    kick(false);
    let to = others().into_iter().find(|d| d.0 == to).map_or("your devices".into(), |d| d.1);
    w.ask(Ask { page: false, bar: None, title: format!("Sent to {to}"), sub: title, acts: vec![("OK", Box::new(|_| {}))], tab: None, skip: None });
}
/// Pages that others sent here. Each is offered once, and goes when you answer.
fn arrived() {
    let now = crate::store::now();
    let (new, old): (Vec<(String, Entry)>, Vec<String>) = s(|s| {
        let me = s.keys.as_ref().map(|k| (k.device.clone(), k.name.clone())).unwrap_or_default();
        let all: Vec<(String, Entry)> = s.book.of("page").map(|e| (e.0.clone(), e.1.clone())).collect();
        let old = all.iter().filter(|e| now - e.1.v["at"].as_i64().unwrap_or(0) > 14 * 86400).map(|e| e.0.clone()).collect();
        (all.into_iter().filter(|e| !e.1.here && e.1.d != me.0 && (e.1.text("to") == me.0 || e.1.text("to") == "*") && web(e.1.text("url")) && now - e.1.v["at"].as_i64().unwrap_or(0) <= 14 * 86400).collect(), old)
    });
    for id in old { s(|s| s.book.delete(&id, millis())) }
    let Some(w) = plat::key_win().filter(|w| !w.private).or_else(|| app::windows().into_iter().find(|w| !w.private)) else { return };
    for (id, e) in new {
        s(|s| s.book.is_here(&id, true));
        let (url, gone) = (e.text("url").to_string(), id.clone());
        let read = move |id: &str| { s(|s| s.book.delete(id, millis())); nudge() };
        w.ask(Ask { page: false, bar: None, title: format!("A page from {}", if e.text("from").is_empty() { "another device" } else { e.text("from") }), sub: if e.text("title").is_empty() { url.clone() } else { e.text("title").into() },
            acts: vec![("Open", Box::new(move |w| { w.new_tab(&url, true); read(&gone) })), ("Not now", Box::new(move |_| read(&id)))], tab: None, skip: None });
    }
}
/// The tabs of your other devices, for their page.
pub fn far_tabs() -> Value {
    s(|s| {
        let Some(k) = &s.keys else { return json!([]) };
        let groups: std::collections::HashMap<&str, &str> = s.book.of("group").map(|e| (e.1.name.as_str(), e.1.text("name"))).collect();
        let mut l: Vec<Value> = s.book.of("tabs").filter(|e| e.1.d != k.device).map(|(_, e)| json!({"id": e.d, "name": e.v["name"], "kind": e.v["kind"], "at": e.v["at"], "tabs": e.v["tabs"].as_array().into_iter().flatten().filter(|t| web(t["url"].as_str().unwrap_or(""))).map(|t| json!({"url": t["url"], "title": t["title"], "last": t["last"], "group": t["group"].as_str().and_then(|g| groups.get(g))})).collect::<Vec<_>>()})).collect();
        l.sort_by_key(|d| std::cmp::Reverse(d["at"].as_i64()));
        Value::from(l)
    })
}

// ── news at once ──

fn listen() {
    let Some((space, token, rev, turn)) = s(|s| { s.turn += 1; s.live = None; s.keys.as_ref().map(|k| (k.ring.space.clone(), k.token.clone(), s.book.rev, s.turn)) }) else { return };
    let w = Wire::open(socket(&format!("1/space/{space}/live?after={rev}")), Some(token), plat::road(), move |n| {
        if s(|s| s.turn != turn) { return }
        match n {
            // The internet is back. That says nothing about a server that wanted to be left alone.
            News::Open => if !s(|s| s.slow) { s(|s| s.tries = 0); if s(|s| s.how == How::Away) { kick(true) } },
            News::Text(t) => {
                let v: Value = serde_json::from_str(&t).unwrap_or(Value::Null);
                if v["removed"] == true { return plat::later(0.0, || forget(true)) }
                // In the middle of a round, or with a key we don't have yet: the next round gets it.
                if v["items"].is_array() && !s(|s| s.busy || s.joining || v["epoch"].as_u64().unwrap_or(0) as u32 > s.keys.as_ref().map_or(0, |k| k.ring.epoch())) { bring(&v); write_down(); if s(|s| s.book.items.values().any(|e| e.fresh)) { nudge() } } else if !s(|s| s.slow) { kick(true) }
            }
            News::Gone(4401 | 401) => plat::later(0.0, || forget(true)),
            News::Gone(why) => {
                // 1000: the server knows a newer connection of this device. This one is the newest here, so somebody else has the same key, like a copy
                // of this computer. Without news it would stay behind for good, and too soon the two would throw each other out all the time.
                let wait = if why == 1000 { 60.0 } else { s(|s| { s.tries = (s.tries + 1).min(7); f64::from(1u32 << (s.tries - 1)).min(60.0) }) } + f64::from(random::<1>()[0]) / 64.0;
                plat::later(wait, move || if s(|s| s.turn == turn) { listen(); if !s(|s| s.resting) { kick(true) } });
            }
        }
    });
    s(|s| s.live = Some(w));
}

// ── the key, and the devices that have it ──

/// Gets the keys that were made since, one after the other. Then `then`.
fn ring_then(then: impl FnOnce() + 'static) { ring_then_in(Box::new(then)) }
fn ring_then_in(then: Box<dyn FnOnce()>) {
    mine("GET", "/ring", None, move |r| {
        let v = match r { Ok(v) => v, Err((401, _)) => return forget(true), Err(e) => { s(|s| { s.busy = false; if e.0 == 429 { (s.tries, s.slow) = (s.tries.max(4), true) } }); return done(How::Away) } };
        let epoch = v["epoch"].as_u64().unwrap_or(0) as u32;
        let good = s(|s| {
            let Some(k) = &mut s.keys else { return false };
            let mut l: Vec<(u32, Vec<u8>)> = v["locks"].as_array().into_iter().flatten().filter_map(|l| Some((l["epoch"].as_u64()? as u32, un64(l["lock"].as_str()?)?))).collect();
            l.sort();
            for (e, b) in l {
                if k.ring.keys.contains_key(&e) { continue }
                let Some(new) = k.ring.keys.get(&(e.wrapping_sub(1))).and_then(|old| lock::unlock_ring(&k.mine, old, &k.ring.space, &k.device, e, &b)) else { return false };
                // The space and how things are called never change.
                if new.id != k.ring.id || !k.ring.keys.iter().all(|(e, x)| new.keys.get(e) == Some(x)) { return false }
                k.ring = new;
            }
            k.ring.epoch() >= epoch && k.save()
        });
        if !good { s(|s| { s.busy = false; s.how = How::Lost; s.live = None; s.turn += 1 }); return show() }
        if v["stale"] == true { return new_key(None, 0, move |_| then()) }
        then()
    });
}
fn read_devices() {
    mine("GET", "/devices", None, |r| {
        let Ok(v) = r else { return };
        if let Some(n) = v["support"].as_str() { set("sync_support", n); s(|s| s.support = n.into()) }
        name_devices(&v);
        show()
    });
}
fn name_devices(v: &Value) {
    let left: Vec<String> = s(|s| {
        let Some(ring) = s.keys.as_ref().map(|k| k.ring.clone()) else { return vec![] };
        s.devices = v["devices"].as_array().into_iter().flatten().map(|d| { let e = s.book.find(&ring, "card", d["id"].as_str().unwrap_or("")); json!({"id": d["id"], "kind": d["kind"], "seen": d["seen"], "name": e.map_or(if d["kind"] == "phone" { "Phone" } else { "Computer" }, |e| e.text("name"))}) }).collect();
        let there: HashSet<String> = s.devices.iter().filter_map(|d| d["id"].as_str()).flat_map(|d| [ring.item("card", d), ring.item("tabs", d)]).collect();
        // Who isn't there any more leaves nothing behind.
        if s.devices.is_empty() || s.book.rev == 0 { return vec![] }
        s.book.items.iter().filter(|e| !e.1.gone && matches!(&*e.1.kind, "card" | "tabs") && !there.contains(e.0)).map(|e| e.0.clone()).collect()
    });
    if !left.is_empty() { s(|s| for id in left { s.book.delete(&id, millis()) }); nudge() }
}
/// A new key for everyone who stays. `gone`: who doesn't.
fn new_key(gone: Option<String>, tries: u32, then: impl FnOnce(bool) + 'static) { new_key_in(gone, tries, Box::new(then)) }
fn new_key_in(gone: Option<String>, tries: u32, then: Box<dyn FnOnce(bool)>) {
    if tries > 3 { return then(false) }
    mine("GET", "/devices", None, move |r| {
        let Ok(v) = r else { return then(false) };
        name_devices(&v);
        let made = s(|s| {
            let k = s.keys.as_ref()?;
            let (e, mut ring) = (k.ring.epoch() + 1, k.ring.clone());
            let old = ring.keys[&(e - 1)];
            ring.keys.insert(e, random());
            let mut locks = serde_json::Map::new();
            for d in v["devices"].as_array()?.iter().filter_map(|d| d["id"].as_str()).filter(|d| Some(*d) != gone.as_deref()) {
                // Its own card says which key it has. The server could name another one.
                let theirs: Key = if d == k.device { lock::public(&k.mine) } else { un64(s.book.find(&ring, "card", d)?.text("pub"))?.try_into().ok()? };
                locks.insert(d.into(), json!(b64(&lock::lock_ring(&theirs, &old, d, &ring)?)));
            }
            let recover = s.book.find(&ring, "recover", "recover").and_then(|e| Some(b64(&lock::lock_ring(&un64(e.text("pub"))?.try_into().ok()?, &un64(e.text("auth"))?.try_into().ok()?, "recover", &ring)?)));
            Some((ring, json!({"device": gone, "epoch": e, "locks": locks, "recover": recover})))
        });
        // The card of somebody new isn't here yet.
        let Some((ring, body)) = made else { return refresh(move || new_key(gone, tries + 1, then)) };
        mine("POST", "/devices/remove", Some(body), move |r| match r {
            Ok(_) => {
                s(|s| { if let Some(k) = &mut s.keys { k.ring = ring; k.save(); } });
                then(true)
            }
            Err((409, w)) if w == "epoch" => ring_then(move || new_key(gone, tries + 1, then)),
            Err((409, _)) => refresh(move || new_key(gone, tries + 1, then)),
            Err(_) => then(false),
        });
    });
}
/// Only the news, for when something can't wait for the next round.
fn refresh(then: impl FnOnce() + 'static) { refresh_in(Box::new(then)) }
fn refresh_in(then: Box<dyn FnOnce()>) {
    let after = s(|s| s.book.rev);
    mine("GET", &format!("/items?after={after}"), None, move |r| { if let Ok(v) = r { bring(&v); if v["more"] == true { return refresh(then) } } plat::later(0.4, then) });
}
fn remove(id: String) {
    new_key(Some(id.clone()), 0, move |ok| {
        if ok {
            let Some(ring) = s(|s| s.keys.as_ref().map(|k| k.ring.clone())) else { return };
            s(|s| { for k in ["card", "tabs"] { s.book.delete(&ring.item(k, &id), millis()) } s.devices.retain(|d| d["id"] != json!(id)) });
            kick(true);
        }
        say(json!({"removed": ok}));
        read_devices()
    });
}
/// The first device: a new space with only this computer in it.
fn create(then: impl FnOnce(Result<(), String>) + 'static) {
    let k = Keys::new();
    let (space, card) = (k.ring.space.clone(), card_item(&k.ring, &k.card(), &k.device));
    ask("PUT", &format!("1/space/{space}"), None, Some(json!({"device": k.entry(), "items": [card]})), move |r| match r {
        Ok(v) => {
            if !k.save() { return then(Err("This computer’s vault for passwords didn’t take the key.".into())) }
            fresh_book();
            if let Some(n) = v["support"].as_str() { set("sync_support", n) }
            begin(k, true);
            then(Ok(()))
        }
        Err(e) => then(Err(words(e.0))),
    });
}
fn fresh_book() { app::with(|a| { let t = a.store.borrow(); t.sync_forget().ok(); t.set("sync_rev", "0").ok(); t.set("sync_newest", "0").ok(); }) }
fn words(status: u16) -> String { match status { 0 => "Aphelion can’t reach its server. Check your internet and try again.", 429 => "That was a lot of tries. Wait a minute and try again.", _ => "The server had a problem. Try again in a while." }.into() }
fn card_item(ring: &Ring, card: &Value, id: &str) -> Value {
    let i = ring.item("card", id);
    json!({"id": i, "base": 0, "box": b64(&ring.lock(&i, &json!({"k": "card", "t": millis(), "d": id, "v": {"id": id, "name": card["name"], "kind": card["kind"], "pub": card["pub"]}})))})
}
/// Lets another device in, before it gets the key.
fn admit(d: Value, then: impl FnOnce(Result<(), String>) + 'static) { admit_in(d, Box::new(then)) }
fn admit_in(d: Value, then: Box<dyn FnOnce(Result<(), String>)>) {
    let Some((ring, id)) = s(|s| s.keys.as_ref().map(|k| k.ring.clone())).zip(d["id"].as_str().map(String::from)) else { return then(Err(words(500))) };
    if s(|s| s.devices.iter().any(|x| x["id"] == json!(id))) { return then(Ok(())) }
    let body = json!({"epoch": ring.epoch(), "device": {"id": id, "token": d["token"], "kind": d["kind"]}, "items": [card_item(&ring, &d, &id)]});
    mine("POST", "/devices", Some(body), move |r| match r {
        Ok(_) => { read_devices(); then(Ok(())) }
        Err((409, w)) if w == "full" => then(Err("You have 12 devices already. Remove one first.".into())),
        Err((409, w)) if w == "epoch" => ring_then(move || admit(d, then)),
        Err(e) => then(Err(words(e.0))),
    });
}
/// This computer gets into the space of another device.
fn join(mut k: Keys, ring: Ring) -> bool {
    let old = s(|s| s.keys.clone());
    if old.as_ref().is_some_and(|o| o.ring.space == ring.space) { return true }
    k.ring = ring;
    if !k.save() { return false }
    if let Some(o) = old { ask("POST", &format!("1/space/{}/leave", o.ring.space), Some(&o.token), Some(json!({})), |_| {}) }
    s(|s| { s.live = None; s.busy = false; s.again = None });
    fresh_book();
    begin(k, true);
    true
}

// ── the recovery code ──

fn make_code() {
    let code = lock::new_code();
    let r = lock::from_code(&code);
    let public = lock::public(&r.key);
    let Some((ring, lock)) = s(|s| s.keys.as_ref().and_then(|k| Some((k.ring.clone(), lock::lock_ring(&public, &r.auth, "recover", &k.ring)?)))) else { return };
    mine("POST", "/recover", Some(json!({"id": r.id, "token": lock::token_hash(&r.token), "lock": b64(&lock)})), move |a| {
        if a.is_err() { return say(json!({"code": null})) }
        s(|s| s.book.put(&ring, "recover", "recover", json!({"pub": b64(&public), "auth": b64(&r.auth), "id": r.id}), millis()));
        kick(false);
        say(json!({"code": lock::spaced(&code)}));
    });
}
fn use_code(typed: &str) {
    let wrong = || say(json!({"recovered": false, "why": "That isn’t a recovery code. It has 25 letters and numbers."}));
    let Some(code) = lock::typed(typed) else { return wrong() };
    let r = lock::from_code(&code);
    let path = format!("1/recover/{}", r.id);
    let token = r.token.clone();
    ask("GET", &path.clone(), Some(&token), None, move |a| {
        let v = match a { Ok(v) => v, Err((0, _)) => return say(json!({"recovered": false, "why": words(0)})), Err(_) => return say(json!({"recovered": false, "why": "No devices belong to this code. A newer code may have taken its place."})) };
        let ring = v["space"].as_str().zip(v["lock"].as_str().and_then(un64)).and_then(|(sp, l)| lock::unlock_ring(&r.key, &r.auth, sp, "recover", v["epoch"].as_u64()? as u32, &l));
        let Some(ring) = ring else { return say(json!({"recovered": false, "why": "This code didn’t open anything. Connect with another device instead."})) };
        let k = Keys::new();
        let card = card_item(&ring, &k.card(), &k.device);
        ask("POST", &path, Some(&r.token), Some(json!({"epoch": ring.epoch(), "device": k.entry(), "items": [card]})), move |a| match a {
            Ok(_) => { let ok = join(k, ring); say(json!({"recovered": ok, "why": if ok { "" } else { "This computer’s vault for passwords didn’t take the key." }})) }
            Err((409, w)) if w == "full" => say(json!({"recovered": false, "why": "You have 12 devices already. Remove one on another device first."})),
            Err(e) => say(json!({"recovered": false, "why": words(e.0)})),
        });
    });
}

// ── what the pages show ──

pub fn look() -> Value {
    let open = open();
    s(|s| {
        let me = s.keys.as_ref().map(|k| k.device.clone()).unwrap_or_default();
        json!({"open": open || s.keys.is_some() || s.how == How::Lost, "on": s.keys.is_some(), "state": match s.how { How::Fine => "fine", How::Busy => "busy", How::Away => "away", How::Full => "full", How::Lost => "lost" }, "name": s.keys.as_ref().map(|k| k.name.clone()), "support": s.support,
            "devices": s.devices.iter().map(|d| json!({"id": d["id"], "name": d["name"], "kind": d["kind"], "seen": d["seen"], "me": d["id"] == json!(me)})).collect::<Vec<_>>(), "code": s.keys.as_ref().is_some_and(|k| s.book.find(&k.ring, "recover", "recover").is_some()), "removed": s.removed})
    })
}
/// Every page that shows something of this.
fn say(v: Value) {
    for w in app::windows().iter().filter(|w| !w.private) {
        for t in w.tabs.borrow().iter().filter(|t| { let u = t.url.borrow(); u.starts_with("aphelion://settings") || *u == "aphelion://welcome" }) { if let Some(v2) = t.view.borrow().clone() { v2.run(&format!("globalThis.synced?.({v})"), false) } }
    }
}
fn show() { say(look()) }
/// What a page asks for.
pub fn act(v: &str) {
    let v: Value = serde_json::from_str(v).unwrap_or_else(|_| json!([v]));
    let (what, more) = (v[0].as_str().unwrap_or(""), v[1].as_str().unwrap_or("").to_string());
    match what {
        "look" => { ask_open(on(), |_| show()); if on() { read_devices(); kick(true) } show() }
        "remove" => remove(more),
        "name" => {
            let n: String = more.chars().filter(|c| !c.is_control()).take(40).collect();
            if n.trim().is_empty() { return }
            s(|s| if let Some(k) = &mut s.keys { k.name = n.trim().into(); k.save(); let me = k.device.clone(); for d in &mut s.devices { if d["id"] == json!(me) { d["name"] = json!(k.name) } } });
            kick(false); show()
        }
        "code" => make_code(),
        "use" => use_code(&more),
        "leave" => { mine("POST", "/leave", Some(json!({})), |_| {}); forget(false) }
        "delete" => mine("DELETE", "", None, |r| match r { Ok(_) | Err((401, _)) => forget(false), Err(e) => say(json!({"trouble": words(e.0)})) }),
        _ => {}
    }
}
/// For tests that look from outside.
#[cfg(feature = "drive")]
pub fn drive(what: &str) {
    match what { "state" => println!("sync {}", look()), "book" => s(|s| { let mut l: Vec<String> = s.book.items.values().filter(|e| !e.gone).map(|e| format!("{} {}{}", e.kind, e.name, if e.fresh { " fresh" } else { "" })).collect(); l.sort(); println!("book {l:?}") }), "now" => kick(true), "tabs" => println!("far {}", far_tabs()), w => act(w) }
}
