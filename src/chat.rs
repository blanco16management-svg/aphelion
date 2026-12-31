//! The chat with whoever makes Aphelion. No name, no mail address and no account: a key made up on this computer opens it, and everything is
//! locked here, before it leaves (lock.rs). The page beside your tabs (pages/chat.html) only shows it and says what you pressed; it has no way
//! out to the internet, and never sees the key unless you ask for it.
//!
//! A normal window has one chat, whose key lies in the system's own vault. A private window has one of its own that is only ever in memory, and
//! one that uses Tor sends it through Tor. Nothing is asked while there is no chat and its page is shut.
use crate::lock::{Chat, Owner, random};
use crate::sound::{self, Sound};
use crate::store::now;
use crate::win::{Ask, Win};
use crate::{app, pages, plat, update};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::OnceLock;

/// The owner's open key. The other half was made on their iPhone and has never been anywhere else.
const OWNER: &str = include_str!("owner.key");
fn owner() -> Option<&'static Owner> {
    static O: OnceLock<Option<Owner>> = OnceLock::new();
    O.get_or_init(|| {
        #[cfg(feature = "drive")]
        if let Ok(k) = std::env::var("APHELION_OWNER") { return Owner::new(&k) }
        Owner::new(OWNER)
    }).as_ref()
}
/// Without that key nothing could be locked, so then there is no chat.
pub fn offered() -> bool { owner().is_some() }
fn at(what: &str) -> String {
    #[cfg(feature = "drive")]
    return format!("{}/chat/{what}", std::env::var("APHELION_CHAT").unwrap_or("http://127.0.0.1:8931".into()));
    #[cfg(not(feature = "drive"))]
    format!("https://aphelionbrowser.com/chat/{what}")
}

/// Which chat a window has.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Way { Mine, Private, Tor }
pub fn way(w: &Win) -> Way { if !w.private { Way::Mine } else if w.tor.get() { Way::Tor } else { Way::Private } }

#[derive(Clone, Copy, PartialEq, Debug)]
enum State { Going, There, Stuck }
struct Note {
    mid: String,
    /// From the owner.
    theirs: bool,
    /// Its number on the server. 0: not there yet.
    n: i64,
    at: i64,
    words: Value,
    /// A picture belongs to it.
    pic: bool,
    /// The picture is on the server.
    sent: bool,
    picture: Option<Rc<Vec<u8>>>,
    state: State,
    why: &'static str,
}
struct Talk {
    chat: Chat,
    list: Vec<Note>,
    rev: i64,
    /// Up to which of your messages the owner has read.
    seen: i64,
    room: i64,
    typing: bool,
    /// The server knows it.
    made: bool,
    /// Something is on its way, or being asked for.
    flying: bool,
    asking: bool,
    /// How often in a row there was no internet for what you wrote, and that it tries again by itself in a moment.
    misses: usize,
    again: bool,
    /// It has been read once, so what comes from here on is new.
    known: bool,
    /// Up to which of the owner's messages you have read.
    looked: i64,
    moved: i64,
    /// Closed, and by whom.
    over: Option<&'static str>,
}
impl Talk {
    fn new(chat: Chat, made: bool) -> Talk { Talk { chat, list: vec![], rev: 0, seen: 0, room: 2, typing: false, made, flying: false, asking: false, misses: 0, again: false, known: !made, looked: 0, moved: now(), over: None } }
    fn last(&self) -> i64 { self.list.iter().map(|n| n.n).max().unwrap_or(0) }
    fn unread(&self) -> usize { if self.over.is_some() { 0 } else { self.list.iter().filter(|n| n.theirs && n.n > self.looked).count() } }
    fn note(&mut self, mid: &str) -> Option<&mut Note> { self.list.iter_mut().find(|n| n.mid == mid) }
}
#[derive(Default)]
struct Desk {
    /// How the owner is doing, what is known already, and when that was asked.
    status: String,
    issues: Value,
    old: bool,
    heard: i64,
    /// The last question got no answer.
    away: bool,
    talks: HashMap<Way, Talk>,
    /// What you had begun to write when you closed the panel. Until Aphelion closes.
    drafts: HashMap<Way, String>,
    /// The vault was asked for the chat of the last time.
    opened: bool,
    /// The way through Tor. Its own, so it can't be told that it belongs to the pages of that window.
    door: Option<crate::socks::Door>,
    turn: u32,
    /// Whether your nickname is on the Thanks page: waiting, shown or gone.
    thanks: Value,
}
thread_local!(static DESK: RefCell<Desk> = RefCell::default());
fn desk<T>(f: impl FnOnce(&mut Desk) -> T) -> T { DESK.with_borrow_mut(f) }
fn talk<T>(way: Way, f: impl FnOnce(&mut Talk) -> T) -> Option<T> { desk(|d| d.talks.get_mut(&way).map(f)) }
/// Only while it is still the same chat: the answer to a question may come after you closed it.
fn same<T>(way: Way, id: &str, f: impl FnOnce(&mut Talk) -> T) -> Option<T> { talk(way, |t| (t.chat.id == id).then(|| f(t))).flatten() }

// ── the vault ──

/// The key of your chat, and the one that takes your name off the Thanks page again.
#[cfg(not(feature = "drive"))]
mod vault {
    use crate::plat;
    pub fn get(what: &str) -> Option<String> { plat::secret("aphelion", what) }
    pub fn set(what: &str, v: &str) -> bool { plat::set_secret("aphelion", what, v).is_ok() }
    pub fn drop(what: &str) { plat::drop_secret("aphelion", what) }
}
/// Tests never touch the vault of the computer they run on.
#[cfg(feature = "drive")]
mod vault {
    fn at(what: &str) -> std::path::PathBuf { crate::store::data_dir().join(format!("vault-{what}")) }
    pub fn get(what: &str) -> Option<String> { std::fs::read_to_string(at(what)).ok() }
    pub fn set(what: &str, v: &str) -> bool { std::fs::write(at(what), v).is_ok() }
    pub fn drop(what: &str) { std::fs::remove_file(at(what)).ok(); }
}
fn pref(k: &str) -> String { app::with(|a| a.store.borrow().get(k)).unwrap_or_default() }
fn put(k: &str, v: &str) { app::with(|a| drop(a.store.borrow().set(k, v))) }
/// The chat of the last time. The vault is only asked when there is one.
fn open_mine() {
    if desk(|d| std::mem::replace(&mut d.opened, true)) || pref("chat") != "1" { return }
    match vault::get("chat").and_then(|k| Chat::from_words(&k)) {
        Some(c) => { let mut t = Talk::new(c, true); t.looked = pref("chat_seen").parse().unwrap_or(0); desk(|d| d.talks.insert(Way::Mine, t)); }
        // The system didn't hand it out, for example because you said no. The next time it is asked again.
        None => desk(|d| d.opened = false),
    }
}
fn keep(way: Way, key: Option<&Chat>) {
    if way != Way::Mine { return }
    match key { Some(c) => { vault::set("chat", &c.words()); put("chat", "1"); put("chat_seen", "0") } None => { if pref("chat") == "1" { vault::drop("chat") } put("chat", ""); put("chat_seen", "") } }
    desk(|d| d.opened = true);
}

// ── the server ──

type Bytes = Option<(u16, Vec<u8>)>;
fn post(way: Way, what: &str, kind: &'static str, body: Vec<u8>, done: impl FnOnce(Bytes) + 'static) {
    const MOST: u64 = 9_000_000;
    if way != Way::Tor { return plat::send("POST", &at(what), None, kind, Some(body), MOST, done) }
    let door = desk(|d| { if d.door.is_none() { d.door = crate::tor::door() } d.door.as_ref().map(|d| if cfg!(windows) { format!("socks5h://127.0.0.1:{}", d.port) } else { format!("socks5h://{}:{}@127.0.0.1:{}", d.name, d.secret, d.port) }) });
    // Without Tor nothing leaves. Your own connection is never used instead.
    let Some(proxy) = door.and_then(|d| ureq::Proxy::new(&d).ok()) else { return done(None) };
    let url = at(what);
    plat::beside(move || {
        let a: ureq::Agent = ureq::Agent::config_builder().http_status_as_error(false).proxy(Some(proxy)).timeout_global(Some(std::time::Duration::from_secs(60))).user_agent("Aphelion").build().into();
        let r = a.post(&url).header("content-type", kind).send(&body[..]).ok()?;
        Some((r.status().as_u16(), r.into_body().with_config().limit(MOST).read_to_vec().ok()?))
    }, done)
}
/// Asks something. The answer always says what it is; nothing at all is "away".
fn ask(way: Way, what: &str, v: Value, done: impl FnOnce(&str, Value) + 'static) {
    post(way, what, "application/json", v.to_string().into_bytes(), move |r| {
        let v = r.and_then(|r| serde_json::from_slice::<Value>(&r.1).ok()).unwrap_or(Value::Null);
        let is = v["is"].as_str().unwrap_or("away").to_string();
        desk(|d| d.away = is == "away");
        done(&is, v)
    })
}

// ── what the owner says ──

/// Cards with a button for yes and one for no (DEALT in pages/chat.js). They come as a message with the card's name beside it, so one that isn't known here is still a message.
const DECK: [&str; 9] = ["works", "restart", "where", "machine", "invite", "beta", "blocker", "close", "ask"];
/// What you can answer a message with in one press.
const FACES: [&str; 6] = ["❤️", "👍", "😂", "😮", "😢", "🎉"];
fn is_mid(m: &str) -> bool { m.len() == 16 && m.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) }
/// A face on a message. It travels as a message of its own, and the page puts it where it belongs.
fn is_face(v: &Value) -> bool { v["as"] == "react" }
/// Only what this Aphelion knows gets in: words, and its cards. Everything in them is a word, a number or a name, and none of it is ever an address.
fn tidy(v: &Value) -> Value {
    let cut = |s: &Value, n: usize| s.as_str().unwrap_or("").chars().filter(|c| !c.is_control() || *c == '\n').take(n).collect::<String>();
    match (v["k"].as_str(), v["card"].as_str()) {
        (Some("text"), _) => {
            let mut w = json!({"k": "text", "text": cut(&v["text"], 4096)});
            let mid = |k: &str| v[k].as_str().filter(|m| is_mid(m));
            if let Some(d) = v["deck"].as_str().filter(|d| DECK.contains(d)) { w["deck"] = d.into() }
            if let Some(m) = mid("re") { w["re"] = m.into() }
            if is_face(v) && FACES.contains(&w["text"].as_str().unwrap_or("")) && let Some(m) = mid("to") { w["as"] = "react".into(); w["to"] = m.into() }
            w
        }
        (Some("card"), Some("fixed")) => {
            let n = cut(&v["version"], 24);
            if update::is_version(&n) { json!({"k": "card", "card": "fixed", "version": n, "have": !update::newer(&n, pages::VERSION)}) } else { json!({"k": "card", "card": "status"}) }
        }
        (Some("card"), Some("thanks")) => json!({"k": "card", "card": "thanks", "name": cut(&v["name"], 32)}),
        (Some("card"), Some(c @ ("refresh_lists" | "screenshot" | "status"))) => json!({"k": "card", "card": c}),
        _ => json!({"k": "text", "text": "This message needs a newer Aphelion."}),
    }
}
/// Something came: what is in it, without anything around it. For the note in the corner.
fn line(v: &Value) -> String {
    match v["card"].as_str() {
        Some("fixed") => format!("Fixed in {}", update::words(v["version"].as_str().unwrap_or(""))),
        Some("thanks") => "Thank you!".into(), Some("refresh_lists") => "Newer lists may solve it".into(), Some("screenshot") => "Can you show me?".into(), Some(_) => "Working on it".into(),
        None if is_face(v) => format!("{} on what you wrote", v["text"].as_str().unwrap_or("")),
        None => { let t = v["text"].as_str().unwrap_or("").replace('\n', " "); if t.chars().count() > 90 { format!("{}…", t.chars().take(88).collect::<String>().trim_end()) } else { t } }
    }
}

// ── asking again ──

/// How long until the next question. Quick while you look at it and something happens, slow when nothing does.
fn pace() -> Option<f64> {
    let quiet = desk(|d| d.talks.values().filter(|t| t.made && t.over.is_none()).map(|t| if t.typing { 0 } else { now() - t.moved }).min())?;
    let (open, idle) = (app::windows().iter().any(|w| w.chat.borrow().is_some()), plat::idle());
    let front = open && plat::front_win().is_some_and(|w| w.chat.borrow().is_some());
    let secs = if idle > 600.0 { 300.0 } else if front && idle < 120.0 { (quiet as f64 / 20.0).clamp(1.5, if desk(|d| d.status == "on") { 6.0 } else { 20.0 }) } else if open { 20.0 } else if quiet < 3600 { 45.0 } else { 240.0 };
    Some(if cfg!(feature = "drive") { 0.6 } else { secs })
}
/// From here on in that rhythm, beginning now or in a moment.
fn turn(wait: Option<f64>) {
    let n = desk(|d| { d.turn += 1; d.turn });
    let Some(secs) = wait.or_else(pace) else { return };
    plat::later(secs, move || if desk(|d| d.turn == n) {
        let all: Vec<Way> = desk(|d| d.talks.iter().filter(|(_, t)| t.made && t.over.is_none()).map(|(w, _)| *w).collect());
        for way in all { read(way) }
        turn(None);
    });
}
fn read(way: Way) {
    let Some((id, q)) = talk(way, |t| {
        if t.asking || !t.made || t.over.is_some() { return None }
        t.asking = true;
        Some((t.chat.id.clone(), json!({"id": t.chat.id, "token": t.chat.token, "rev": if t.known { t.rev } else { -1 }, "after": t.last()})))
    }).flatten() else { return };
    ask(way, "read", q, move |is, v| {
        let changed = same(way, &id, |t| { t.asking = false; match is { "ok" | "same" => took(t, &v), "closed" => { let was = t.over.replace("them"); was.is_none() } _ => false } });
        let Some(changed) = changed else { return };
        if let Some(s) = v["status"].as_str() { if desk(|d| std::mem::replace(&mut d.status, s.into()) != s) { tell(way) } }
        if is == "closed" {
            keep_over(way);
            if !watched(way) && let Some(w) = app::windows().into_iter().find(|w| self::way(w) == way && !w.locked.get()) {
                w.ask(Ask { page: false, bar: None, title: "Your chat with Aphelion is closed".into(), sub: "Everything in it is deleted, on both sides.".into(), acts: vec![("Good", Box::new(move |_| forget(way)))], tab: None, skip: None });
            }
            tell(way);
            return bars();
        }
        if changed { arrived(way); tell(way) }
    });
}
/// Puts what the server said where it belongs. True: something is different now.
fn took(t: &mut Talk, v: &Value) -> bool {
    let num = |k: &str| v[k].as_i64().unwrap_or(0);
    let was = (t.typing, t.seen, t.room, t.list.len(), t.last(), t.list.iter().filter(|n| n.sent).count());
    (t.typing, t.seen, t.room) = (v["typing"] == true, num("seen"), num("room"));
    let first = !t.known;
    if let Some(ids) = v["ids"].as_array() {
        t.rev = num("rev");
        for m in v["list"].as_array().into_iter().flatten() {
            let (Some(mid), Some(n), Some(body)) = (m["mid"].as_str(), m["n"].as_i64(), m["body"].as_str()) else { continue };
            if t.list.iter().any(|x| x.mid == mid && x.n > 0) { continue }
            let theirs = m["mine"].as_i64() == Some(1);
            if let Some(x) = t.note(mid).filter(|x| x.theirs == theirs) { (x.n, x.at) = (n, m["at"].as_i64().unwrap_or(x.at)); continue }
            let words = match t.chat.read(mid, theirs, body) { Some(w) => if theirs { tidy(&w) } else { w }, None => json!({"k": "broken"}) };
            let pic = m["pic"].as_i64().unwrap_or(0) != 0;
            t.list.push(Note { mid: mid.into(), theirs, n, at: m["at"].as_i64().unwrap_or(0), words, pic, sent: false, picture: None, state: State::There, why: "" });
        }
        // What is gone there is gone here, except what hasn't arrived yet.
        let there: HashMap<&str, i64> = ids.iter().filter_map(|i| Some((i[0].as_str()?, i[1].as_i64()?))).collect();
        t.list.retain(|n| n.n == 0 || there.contains_key(&*n.mid));
        for n in &mut t.list { if let Some(p) = there.get(&*n.mid) { n.sent = *p > 0 } }
        t.list.sort_by_key(|n| if n.n > 0 { n.n } else { i64::MAX });
        t.known = true;
    }
    let is = (t.typing, t.seen, t.room, t.list.len(), t.last(), t.list.iter().filter(|n| n.sent).count());
    if is != was { t.moved = now() }
    is != was || first
}
/// Someone looks at this chat right now.
fn watched(way: Way) -> bool { app::windows().iter().any(|w| w.chat.borrow().is_some() && self::way(w) == way && !w.locked.get()) && plat::front_win().is_some_and(|w| w.chat.borrow().is_some() && self::way(&w) == way) || cfg!(feature = "drive") && app::windows().iter().any(|w| w.chat.borrow().is_some() && self::way(w) == way) }
/// Something may be new: you hear it, and see it in the bar or on the page.
fn arrived(way: Way) {
    let Some((fresh, last, text, first)) = talk(way, |t| {
        let fresh = t.unread();
        (fresh, t.last(), t.list.iter().rfind(|n| n.theirs).map(|n| line(&n.words)).unwrap_or_default(), t.list.iter().filter(|n| n.theirs).map(|n| n.n).max().unwrap_or(0))
    }) else { return };
    if fresh == 0 { return bars() }
    if watched(way) { looked(way, last); sound::play(Sound::Got); return bars() }
    // Once for each answer. While you are away it waits in the bar without a sound.
    let key = if way == Way::Mine { pref("chat_told").parse().unwrap_or(0) } else { 0 };
    if first > key {
        if way == Way::Mine { put("chat_told", &first.to_string()) }
        if plat::idle() < 45.0 { sound::play(Sound::Got) }
        if let Some(w) = app::windows().into_iter().filter(|w| self::way(w) == way && !w.locked.get()).max_by_key(|w| plat::front_win().is_some_and(|f| Rc::ptr_eq(&f, w))) {
            w.unask(|a| a.title == ANSWERED);
            w.ask(Ask { page: false, bar: None, title: ANSWERED.into(), sub: text, acts: vec![("Open", Box::new(|w| w.show_chat(true, ""))), ("Later", Box::new(|_| {}))], tab: None, skip: None });
        }
    }
    bars();
}
const ANSWERED: &str = "Aphelion answered you";
fn looked(way: Way, n: i64) {
    talk(way, |t| t.looked = t.looked.max(n));
    if way == Way::Mine { put("chat_seen", &n.to_string()) }
}
fn bars() { for w in app::windows() { w.shell.redraw() } }
/// For the button in the bar: whether there is something you haven't read. None: there is no chat, so there is no button.
pub fn mark(w: &Win) -> Option<bool> { talk(way(w), |t| t.over.is_none().then(|| t.unread() > 0)).flatten().or_else(|| w.chat.borrow().is_some().then_some(false)) }

// ── what you say ──

fn mid() -> String { crate::lock::hex(&random::<8>()) }
fn say(way: Way, mid: String, words: Value, picture: Option<Vec<u8>>) {
    if desk(|d| d.talks.get(&way).is_some_and(|t| t.over.is_some())) { return }
    if desk(|d| !d.talks.contains_key(&way)) {
        let c = Chat::new(random());
        // The key is kept before anything is locked with it.
        keep(way, Some(&c));
        desk(|d| d.talks.insert(way, Talk::new(c, false)));
    }
    let quiet = is_face(&words);
    talk(way, |t| {
        t.moved = now();
        if t.list.iter().any(|n| n.mid == mid) { return }
        // What waits for the internet goes first.
        for n in &mut t.list { if n.why == NET { (n.state, n.why) = (State::Going, "") } }
        t.list.push(Note { mid, theirs: false, n: 0, at: now(), words, pic: picture.is_some(), sent: false, picture: picture.map(Rc::new), state: State::Going, why: "" });
    });
    sound::play(if quiet { Sound::Tick } else { Sound::Sent });
    tell(way);
    pump(way);
    bars();
}
const NET: &str = "Waiting for internet. Press to try now.";
/// Nobody answered. It tries again by itself, less and less often.
fn soon(way: Way, id: String) {
    let Some(Some(n)) = same(way, &id, |t| (!std::mem::replace(&mut t.again, true)).then(|| { t.misses += 1; t.misses })) else { return };
    plat::later([4.0, 6.0, 12.0, 25.0, 60.0][n.min(5) - 1], move || {
        let go = same(way, &id, |t| {
            t.again = false;
            let mut any = false;
            if !t.flying && t.over.is_none() { for n in &mut t.list { if n.why == NET { (n.state, n.why, any) = (State::Going, "", true) } } }
            any
        });
        if go == Some(true) { pump(way) }
    });
}
/// One after the other, so everything arrives in the order you wrote it.
fn pump(way: Way) {
    let Some(owner) = owner() else { return };
    let Some((id, first, m, q)) = talk(way, |t| {
        if t.flying || t.over.is_some() { return None }
        let n = t.list.iter().find(|n| n.state == State::Going)?;
        let mut q = json!({"id": t.chat.id, "token": t.chat.token, "mid": n.mid, "body": t.chat.write(&n.mid, &n.words.to_string()), "pic": n.pic});
        if !t.made { q["name"] = owner.name().into(); q["lock"] = t.chat.lock(owner).into() }
        let out = (t.chat.id.clone(), !t.made, n.mid.clone(), q);
        t.flying = true;
        Some(out)
    }).flatten() else { return };
    ask(way, if first { "start" } else { "send" }, q, move |is, _| {
        let why = match is {
            "ok" => "",
            "closed" => { same(way, &id, |t| { t.flying = false; t.over = Some("them") }); keep_over(way); return tell(way) }
            "many" => "You wrote a lot in a short time. Try again in an hour.",
            "full" => "No room for more pictures in this chat.",
            "old" => { desk(|d| d.old = true); "This Aphelion is too old for the chat. Update it first." }
            "no" | "later" => "That didn’t work. Press to try again.",
            _ => NET,
        };
        let picture = same(way, &id, |t| {
            if why.is_empty() { (t.made, t.misses) = (true, 0) }
            let n = t.list.iter_mut().find(|n| n.mid == m);
            let Some(n) = n else { t.flying = false; return None };
            if !why.is_empty() { (n.state, n.why) = (State::Stuck, why); t.flying = false; return None }
            if !n.pic || n.sent { n.state = State::There; t.flying = false; return None }
            let b = n.picture.clone()?;
            let mut all = [t.chat.id.as_bytes(), t.chat.token.as_bytes(), m.as_bytes()].concat();
            all.extend(t.chat.write_picture(&m, &b));
            Some(all)
        });
        if why == NET { soon(way, id.clone()) }
        match picture { Some(Some(b)) => upload(way, id, m, b), Some(None) => { read(way); tell(way); pump(way); turn(None) } None => {} }
    });
}
fn upload(way: Way, id: String, m: String, b: Vec<u8>) {
    post(way, "picture", "application/octet-stream", b, move |r| {
        let is = r.and_then(|r| serde_json::from_slice::<Value>(&r.1).ok()).and_then(|v| v["is"].as_str().map(String::from)).unwrap_or_default();
        same(way, &id, |t| {
            t.flying = false;
            if let Some(n) = t.note(&m) { if is == "ok" { (n.state, n.sent) = (State::There, true) } else { (n.state, n.why) = (State::Stuck, if is.is_empty() { NET } else { "The picture didn’t get through. Press to try again." }) } }
        });
        if is.is_empty() { soon(way, id) }
        read(way); tell(way); pump(way); turn(None);
    });
}
/// The owner closed it: everything is deleted there, so its key opens nothing any more. The page says so when you look.
fn keep_over(way: Way) { talk(way, |t| t.typing = false); if way == Way::Mine { vault::drop("chat"); put("chat", "") } }
fn forget(way: Way) {
    desk(|d| { d.talks.remove(&way); if way == Way::Tor { d.door = None } });
    keep(way, None);
    if way == Way::Mine { put("chat_told", "") }
    bars();
}
/// Closes it on both sides. `fixed`: "yes", "no" or nothing. `nick`: to stand on the Thanks page by.
fn close(way: Way, fixed: String, nick: Option<String>) {
    let Some((id, token, made)) = talk(way, |t| (t.chat.id.clone(), t.chat.token.clone(), t.made)) else { return };
    if !made { forget(way); return run(way, "finished('ok')") }
    let end = { let (id, token) = (id.clone(), token.clone()); move || ask(way, "close", json!({"id": id, "token": token, "fixed": fixed}), move |is, _| {
        if is != "closed" { return run(way, "finished('away')") }
        forget(way);
        run(way, "finished('ok')");
        tell(way);
    }) };
    let Some(nick) = nick else { return end() };
    thank(way, id, token, nick, move |is| match is { "ok" | "closed" => end(), "name" => run(way, "finished('name')"), _ => run(way, "finished('away')") });
}
/// Asks for a place on the Thanks page, under this nickname.
fn thank(way: Way, id: String, token: String, nick: String, then: impl FnOnce(&str) + 'static) {
    // Made up now, and kept: it is the only thing that can take the name off again.
    let key = crate::lock::hex(&random::<32>());
    ask(way, "thank", json!({"id": id, "token": token, "key": key, "nick": nick, "version": pages::VERSION, "old": true}), move |is, _| {
        if is == "ok" {
            if way == Way::Mine { vault::set("thanks", &key); put("thanks", "1") }
            desk(|d| d.thanks = json!({"is": "waiting", "nick": nick}));
        }
        then(is)
    });
}

// ── the page ──

/// Every page that shows this chat.
fn run(way: Way, js: &str) { for w in app::windows() { if self::way(&w) == way { if let Some(v) = &*w.chat.borrow() { v.run(js, false) } } } }
fn tell(way: Way) { for w in app::windows() { if self::way(&w) == way { show(&w) } } }
fn show(w: &Win) { let v = w.chat.borrow().clone(); if let Some(v) = v { v.run(&format!("globalThis.state?.({})", look(w)), false) } }
/// You are on another page now, or an update is on its way.
pub fn moved(w: &Win) { let v = w.chat.borrow().clone(); if let Some(v) = v { v.run(&format!("globalThis.here?.({},{})", Value::from(site(w)), bare(w)), false) } }
pub fn updated() { for w in app::windows() { let v = w.chat.borrow().clone(); if let Some(v) = v { v.run(&format!("globalThis.updating?.({})", update::look()), false) } } }

/// What would go along if you say so, and only then. The name of the site, never the address; about this computer nothing that others don't have too.
fn site(w: &Win) -> String { w.current().filter(|t| t.web()).map(|t| t.host()).unwrap_or_default() }
/// The ad blocker is off on the site beside the chat.
fn bare(w: &Win) -> bool { let s = site(w); !s.is_empty() && app::site_open(&s, w.private) }
/// Tabs of private windows are only counted in private windows.
fn machine(w: &Win) -> Value {
    let (mut open, mut asleep) = (0, 0);
    for w in app::windows().iter().filter(|x| x.private == w.private) { for t in w.tabs.borrow().iter() { open += 1; if t.asleep.get() { asleep += 1 } } }
    json!({"system": plat::system(), "arch": if cfg!(target_arch = "aarch64") { "arm64" } else { "x64" }, "version": pages::VERSION, "engine": plat::engine_version(), "signin": app::last_refused(), "open": open, "asleep": asleep})
}
pub fn look(w: &Win) -> Value {
    let way = way(w);
    if way == Way::Mine { open_mine() }
    let follows = follows();
    desk(|d| {
        let mut out = json!({"way": match way { Way::Mine => "mine", Way::Private => "private", Way::Tor => "tor" }, "status": d.status, "old": d.old, "away": d.away, "thanks": d.thanks, "key": owner().map(Owner::name),
            "issues": d.issues.as_array().into_iter().flatten().map(|i| json!({"id": i["id"], "title": i["title"].as_str().unwrap_or("").chars().take(90).collect::<String>(), "on": i["id"].as_i64().is_some_and(|i| follows.contains(&i))})).collect::<Vec<_>>(),
            "site": site(w), "bare": bare(w), "info": machine(w), "update": update::look(), "version": pages::VERSION, "talk": null, "draft": d.drafts.get(&way)});
        if let Some(t) = d.talks.get(&way) {
            let seen = t.list.iter().rfind(|n| !n.theirs && !is_face(&n.words) && n.n > 0 && n.n <= t.seen).map(|n| n.mid.clone());
            out["talk"] = json!({"known": t.known, "typing": t.typing, "room": t.room, "seen": seen, "over": t.over, "made": t.made, "list": t.list.iter().map(|n| json!({
                "mid": n.mid, "mine": !n.theirs, "at": n.at, "w": n.words, "pic": n.pic, "here": n.picture.is_some(), "state": match n.state { State::Going => "going", State::There => "there", State::Stuck => "stuck" }, "why": n.why})).collect::<Vec<_>>()});
        }
        out
    })
}
/// The page opened: how the owner is doing, and what is new.
pub fn opened(w: &Win) {
    let way = way(w);
    if way == Way::Mine { open_mine(); w.unask(|a| a.title == ANSWERED) }
    if desk(|d| d.heard < now() - 30) {
        let Some(owner) = owner() else { return };
        ask(way, "hello", json!({"name": owner.name()}), move |is, v| {
            if is == "ok" { desk(|d| { d.heard = now(); d.status = v["status"].as_str().unwrap_or("away").into(); d.issues = v["issues"].clone(); d.old = v["fits"] != true }) }
            tell(way)
        });
    }
    if way == Way::Mine && !pref("thanks").is_empty() && let Some(key) = vault::get("thanks") {
        ask(way, "thanked", json!({"key": key}), move |is, v| {
            if is == "gone" { vault::drop("thanks"); put("thanks", "") } else if is == "shown" { put("thanks", "2") }
            if ["waiting", "shown", "gone"].contains(&is) { desk(|d| d.thanks = json!({"is": is, "nick": v["nick"]})); tell(way) }
        });
    }
    if let Some(n) = talk(way, |t| t.last()) { looked(way, n) }
    bars();
    turn(Some(0.0));
}

/// The page wants something. What, and with which words.
pub fn act(w: &Rc<Win>, v: &str) {
    let Ok(v) = serde_json::from_str::<Value>(v) else { return };
    let way = way(w);
    let word = |k: &str, n: usize| v[k].as_str().unwrap_or("").chars().take(n).collect::<String>();
    // The page has shown it already, under this name.
    let named = || Some(word("mid", 16)).filter(|m| is_mid(m)).unwrap_or_else(mid);
    match v["do"].as_str().unwrap_or("") {
        "open" => { show(w); opened(w) }
        // From Settings.
        "beside" => w.show_chat(true, ""),
        "say" => {
            let mut words = json!({"k": "text", "text": word("text", 4096)});
            if let a @ ("bug" | "site" | "idea") = &*word("about", 8) { words["about"] = a.into() }
            if is_mid(&word("re", 16)) { words["re"] = word("re", 16).into() }
            // The page only says that you ticked it. What goes along is what is known here.
            if v["site"] == true { let s = site(w); if !s.is_empty() { words["site"] = s.into() } }
            if v["info"] == true { words["info"] = machine(w) }
            let pic = v["pic"].as_str().and_then(|p| B64.decode(p.strip_prefix("data:image/jpeg;base64,")?).ok()).filter(|p| p.starts_with(&[0xff, 0xd8]) && p.len() <= 2 * 1024 * 1024);
            if pic.is_some() { words["pic"] = json!({"w": v["w"].as_u64().unwrap_or(0).min(4000), "h": v["h"].as_u64().unwrap_or(0).min(4000)}) }
            if pic.is_some() || !words["text"].as_str().unwrap_or("").trim().is_empty() { desk(|d| d.drafts.remove(&way)); say(way, named(), words, pic) }
        }
        "again" => { talk(way, |t| for n in &mut t.list { if n.state == State::Stuck { (n.state, n.why) = (State::Going, "") } }); tell(way); pump(way) }
        // A face on a message, one from each side. Nothing: it goes away again.
        "react" => {
            let (to, face) = (word("to", 16), word("face", 8));
            if !is_mid(&to) || !face.is_empty() && !FACES.contains(&&*face) { return }
            let Some((id, token, old)) = talk(way, |t| {
                let mine = |n: &Note| !n.theirs && is_face(&n.words) && n.words["to"] == *to;
                let old: Vec<String> = t.list.iter().filter(|n| mine(n) && n.state == State::There).map(|n| n.mid.clone()).collect();
                t.list.retain(|n| !mine(n));
                (t.chat.id.clone(), t.chat.token.clone(), old)
            }) else { return };
            for m in old { ask(way, "unsay", json!({"id": id, "token": token, "mid": m}), |_, _| {}) }
            if face.is_empty() { sound::play(Sound::Tock); tell(way) } else { say(way, named(), json!({"k": "text", "text": face, "as": "react", "to": to}), None) }
        }
        "unsay" => {
            let m = word("mid", 16);
            let Some((id, token, there, left)) = talk(way, |t| { let there = t.list.iter().any(|n| n.mid == m && n.n > 0 || n.mid == m && n.state == State::There); t.list.retain(|n| n.mid != m || n.theirs); (t.chat.id.clone(), t.chat.token.clone(), there, t.list.iter().filter(|n| !is_face(&n.words)).count()) }) else { return };
            // With the last message the chat closes, also when a face is still left of one that is gone.
            if there && left == 0 { ask(way, "close", json!({"id": id, "token": token, "fixed": ""}), move |is, _| { if is == "closed" { forget(way) } else { read(way) } tell(way) }) } else if there { ask(way, "unsay", json!({"id": id, "token": token, "mid": m}), move |is, _| { if is == "closed" { forget(way) } else { read(way) } tell(way) }) } else if left == 0 { forget(way) }
            tell(way);
        }
        "did" => if let d @ ("fixed" | "still" | "updated" | "refreshed" | "yes" | "no") = &*word("did", 12) { say(way, named(), json!({"k": "did", "did": d, "to": word("to", 16)}), None) },
        "draft" => { let t = word("text", 4096); desk(|d| if t.trim().is_empty() { d.drafts.remove(&way); } else { d.drafts.insert(way, t); }) }
        "close" => { let nick = word("nick", 40); close(way, word("fixed", 3), Some(nick).filter(|n| !n.trim().is_empty() && v["old"] == true)) }
        "new" => { forget(way); tell(way) }
        "too" => if let Some(i) = v["issue"].as_i64() {
            ask(way, "too", json!({"issue": i}), |_, _| {});
            // So it can tell you when it is fixed. A private window keeps nothing.
            if way == Way::Mine { let mut f = follows(); if !f.contains(&i) { f.push(i); put("chat_follow", &json!(f).to_string()) } }
            sound::flip(true);
            tell(way);
        },
        "picture" => {
            let m = word("mid", 16);
            let Some((id, token, here)) = talk(way, |t| (t.chat.id.clone(), t.chat.token.clone(), t.note(&m).and_then(|n| n.picture.clone()))) else { return };
            let give = move |m: &str, b: &[u8]| run(way, &format!("pictured({},{})", Value::from(m), Value::from(B64.encode(b))));
            if let Some(b) = here { return give(&m, &b) }
            post(way, "look", "application/json", json!({"id": id, "token": token, "mid": m}).to_string().into_bytes(), move |r| {
                let b = r.filter(|r| r.0 == 200).and_then(|r| same(way, &id, |t| t.chat.read_picture(&m, &r.1)).flatten());
                if let Some(b) = b { give(&m, &b); same(way, &id, |t| if let Some(n) = t.note(&m) { n.picture = Some(Rc::new(b)) }); }
            });
        }
        // The page you are on, as you see it. It goes nowhere until you have looked at it and pressed Send.
        "snap" => {
            let (me, page) = (w.me.clone(), w.current().filter(|t| t.web()).and_then(|t| t.view.borrow().clone()));
            let give = move |b: Option<Vec<u8>>| if let Some(v) = me.upgrade().and_then(|w| w.chat.borrow().clone()) { v.run(&format!("snapped({})", b.map_or(Value::Null, |b| B64.encode(b).into())), false) };
            match page { Some(p) => p.snap(give), None => give(None) }
        }
        "copykey" => if let Some(k) = talk(way, |t| t.chat.words()) { plat::copy(&k) },
        "copy" => plat::copy(&word("text", 4096)),
        // A chat from another computer, or from before.
        "resume" => {
            let Some(c) = Chat::from_words(&word("words", 200)) else { return run(way, "resumed('bad')") };
            let id = c.id.clone();
            ask(way, "read", json!({"id": c.id, "token": c.token, "rev": -1, "after": 0}), move |is, v| {
                if is != "ok" { return run(way, if is == "closed" { "resumed('closed')" } else { "resumed('away')" }) }
                keep(way, Some(&c));
                let mut t = Talk::new(c, true);
                took(&mut t, &v);
                t.looked = t.last();
                desk(|d| d.talks.insert(way, t));
                if let Some(n) = same(way, &id, |t| t.last()) { looked(way, n) }
                run(way, "resumed('ok')"); tell(way); bars(); turn(None);
            });
        }
        // Only ever what Aphelion's own updater finds. The card itself has no address in it.
        "update" => update::asked(if update::ready().is_some() { "restart" } else { "check" }),
        "lists" => {
            let (me, to, m) = (w.me.clone(), word("to", 16), named());
            app::renew_lists(move |ok| {
                run(way, &format!("listed({ok})"));
                if !ok { return }
                if let Some(v) = me.upgrade().and_then(|w| w.web()) { v.reload() }
                say(way, m, json!({"k": "did", "did": "refreshed", "to": to}), None)
            });
        }
        // Yes to one of the owner's cards. Only what the card says happens, and only because you pressed it.
        "thank" => {
            let (nick, to, m) = (word("nick", 40), word("to", 16), named());
            if way != Way::Mine || v["old"] != true || nick.trim().is_empty() { return }
            let Some((id, token)) = talk(way, |t| (t.chat.id.clone(), t.chat.token.clone())) else { return };
            thank(way, id, token, nick, move |is| {
                run(way, match is { "ok" => "thanked('ok')", "name" => "thanked('name')", _ => "thanked('away')" });
                if is == "ok" { say(way, m, json!({"k": "did", "did": "yes", "to": to}), None) }
            });
        }
        // The owner hears yes only when it is really switched. Whoever is in Beta already keeps what is on its way.
        "beta" => {
            let ok = !plat::update::elsewhere() && { if !update::beta() { app::set_pref("channel", "beta") } update::beta() };
            run(way, &format!("switched({ok})"));
            if ok { say(way, named(), json!({"k": "did", "did": "yes", "to": word("to", 16)}), None) }
        }
        "shield" => {
            let on = v["on"] == true;
            if site(w).is_empty() || bare(w) != on { return }
            app::toggle_shield(w);
            if on { tell(way) } else { say(way, named(), json!({"k": "did", "did": "yes", "to": word("to", 16)}), None) }
        }
        "source" => drop(w.new_tab(pages::SOURCE, true)),
        "thankspage" => thanks_page(&w),
        "policy" => drop(w.new_tab("https://aphelionbrowser.com/privacy#chat", true)),
        "unthank" => if let Some(key) = vault::get("thanks").filter(|_| way == Way::Mine) {
            ask(way, "unthank", json!({"key": key}), move |is, _| { if is == "gone" { vault::drop("thanks"); put("thanks", ""); desk(|d| d.thanks = Value::Null) } tell(way) });
        },
        "shut" => { let w = w.clone(); plat::later(0.0, move || w.show_chat(false, "")) }
        "tock" => sound::play(Sound::Tock), "tick" => sound::play(Sound::Tick), "flip" => sound::flip(v["on"] == true), "dust" => sound::play(Sound::Erase),
        // Where Aphelion can't put a new version in by itself. Always a page of its own website.
        "download" => if let Some(u) = update::look()["from"].as_str() { w.new_tab(u, true); }
        _ => {}
    }
}

// ── on its own ──

/// The known problems you pressed "Me too" on.
/// They are on the Thanks page, as far as this Aphelion has heard.
pub fn thanked() -> bool { pref("thanks") == "2" }
fn follows() -> Vec<i64> { serde_json::from_str(&pref("chat_follow")).unwrap_or_default() }
/// Aphelion started. Only someone with a chat, or who waits for something to be fixed, makes it ask anything at all.
pub fn started() {
    if !offered() { return }
    plat::later(if cfg!(feature = "drive") { 0.3 } else { 12.0 }, || { open_mine(); bars(); turn(Some(0.0)) });
    fn daily(wait: f64) { plat::later(wait, || { follow(); daily(24.0 * 3600.0) }) }
    daily(if cfg!(feature = "drive") { 1.0 } else { 90.0 });
}
fn follow() {
    // They asked to be on the Thanks page. Once they are, Aphelion says so, and asks no more.
    if pref("thanks") == "1" && let Some(key) = vault::get("thanks") {
        ask(Way::Mine, "thanked", json!({"key": key}), |is, v| {
            if is == "gone" { vault::drop("thanks"); return put("thanks", "") }
            let Some(w) = app::windows().into_iter().find(|w| is == "shown" && !w.private && !w.locked.get()) else { return };
            put("thanks", "2");
            desk(|d| d.thanks = json!({"is": is, "nick": v["nick"]}));
            w.ask(Ask { page: false, bar: None, title: "You’re on the Thanks page".into(), sub: "Your loading light can be gold now, in Settings.".into(), acts: vec![("See it", Box::new(|w| thanks_page(w))), ("Good", Box::new(|_| {}))], tab: None, skip: None });
        });
    }
    let all = follows();
    if all.is_empty() { return }
    ask(Way::Mine, "fixed", json!({"issues": all}), move |is, v| {
        if is != "ok" { return }
        let still: Vec<i64> = v["open"].as_array().into_iter().flatten().filter_map(Value::as_i64).filter(|i| all.contains(i)).collect();
        put("chat_follow", &json!(still).to_string());
        let Some(f) = v["fixed"].as_array().and_then(|f| f.first()) else { return };
        let (title, version) = (f["title"].as_str().unwrap_or("").chars().take(90).collect::<String>(), f["version"].as_str().unwrap_or("").to_string());
        let new = update::newer(&version, pages::VERSION);
        let Some(w) = app::windows().into_iter().find(|w| !w.private) else { return };
        let mut acts: Vec<(&'static str, crate::win::Act)> = vec![];
        if new { acts.push(("Update now", Box::new(|_| update::asked("check")))) }
        acts.push((if new { "Later" } else { "Good" }, Box::new(|_| {})));
        w.ask(Ask { page: false, bar: None, title: "Something you reported is fixed".into(), sub: if new { format!("{title}\nIt is in Aphelion {}.", update::words(&version)) } else { title }, acts, tab: None, skip: None });
    });
}
/// Your nickname stands after the #, which stays in the browser: the page brings you to it.
fn thanks_page(w: &Win) {
    let nick: String = desk(|d| d.thanks["nick"].as_str().map(|n| url::form_urlencoded::byte_serialize(n.as_bytes()).collect::<String>().replace('+', "%20"))).unwrap_or_default();
    w.new_tab(&format!("https://aphelionbrowser.com/thanks{}{nick}", if nick.is_empty() { "" } else { "#" }), true);
}
/// A private window starts over, or the last one closed: its chat goes with it. What you wrote stays with the owner, who sees that nobody can read an answer any more.
pub fn private_gone(w: &Win, way: Way) {
    if way == Way::Mine || app::windows().iter().any(|o| o.private && !std::ptr::eq(&**o, w) && self::way(o) == way) { return }
    let Some(t) = desk(|d| d.talks.remove(&way)) else { return };
    if t.made && t.over.is_none() {
        let m = mid();
        ask(way, "send", json!({"id": t.chat.id, "token": t.chat.token, "mid": m, "body": t.chat.write(&m, "{\"k\":\"did\",\"did\":\"left\"}"), "pic": false}), |_, _| {});
    }
    // The way through Tor stays open for as long as that takes.
    if way == Way::Tor { let door = desk(|d| d.door.take()); plat::later(20.0, move || drop(door)) }
    bars();
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_known_cards_get_in() {
        assert_eq!(tidy(&json!({"k": "text", "text": "Hej\u{0} <b>du</b>\n!", "url": "javascript:1"})), json!({"k": "text", "text": "Hej <b>du</b>\n!"}));
        assert_eq!(tidy(&json!({"k": "card", "card": "fixed", "version": "99.0.1", "url": "https://bad.com"})), json!({"k": "card", "card": "fixed", "version": "99.0.1", "have": false}));
        assert_eq!(tidy(&json!({"k": "card", "card": "fixed", "version": "1.0.0"}))["have"], true);
        for bad in ["", "2.3", "2.3.3/../x", "https://a.com", "2.3.3-beta.1.exe"] { assert_eq!(tidy(&json!({"k": "card", "card": "fixed", "version": bad}))["card"], "status", "{bad}") }
        for c in ["refresh_lists", "screenshot", "status"] { assert_eq!(tidy(&json!({"k": "card", "card": c, "x": 1})), json!({"k": "card", "card": c})) }
        // The other cards are messages with a name beside them. The page and this list have to know the same ones.
        let page = include_str!("pages/chat.js");
        for d in DECK { assert!(page.contains(&format!("\n  {d}: (m, is) => ")), "{d}"); assert_eq!(tidy(&json!({"k": "text", "text": "Hi", "deck": d, "url": "x"})), json!({"k": "text", "text": "Hi", "deck": d})) }
        assert_eq!(page.matches(": (m, is) => ").count(), DECK.len());
        for f in FACES { assert!(include_str!("pages/bubbles.js").contains(f), "{f}") }
        for odd in [json!("run"), json!(5), json!(null)] { assert_eq!(tidy(&json!({"k": "text", "text": "Hi", "deck": odd})), json!({"k": "text", "text": "Hi"})) }
        let m = "00000000000000aa";
        assert_eq!(tidy(&json!({"k": "text", "text": "Yes", "re": m})), json!({"k": "text", "text": "Yes", "re": m}));
        assert_eq!(tidy(&json!({"k": "text", "text": "❤️", "as": "react", "to": m})), json!({"k": "text", "text": "❤️", "as": "react", "to": m}));
        for (text, to) in [("<b>", m), ("❤️", "x"), ("❤️", "")] { assert!(!is_face(&tidy(&json!({"k": "text", "text": text, "as": "react", "to": to, "re": "../.."})))) }
        for odd in [json!({"k": "card", "card": "run"}), json!({"k": "html"}), json!(null), json!([1])] { assert_eq!(tidy(&odd)["k"], "text") }
        assert_eq!(tidy(&json!({"k": "text", "text": "x".repeat(9000)}))["text"].as_str().unwrap().len(), 4096);
    }
    /// Without the owner's key nobody can write, so no version with the chat in it goes out without one.
    #[test]
    fn a_release_has_the_owners_key() {
        let key = include_str!("owner.key").trim();
        if key.is_empty() { assert_eq!(pages::VERSION, "2.3.1", "src/owner.key is empty: put the public key from Aphelion HQ in it"); return }
        assert!(Owner::new(key).is_some(), "src/owner.key is not a key");
    }
    /// What the server says goes in once, stays in order, and leaves again when it was deleted.
    #[test]
    fn a_list_comes_together() {
        let c = Chat::new([7; 32]);
        let mut t = Talk::new(c.clone(), true);
        let say = |mid: &str, n: i64| json!({"n": n, "mid": mid, "mine": 0, "body": c.write(mid, "{\"k\":\"text\",\"text\":\"a\"}"), "at": 100 + n, "pic": 0});
        let (a, b) = ("00000000000000aa", "00000000000000bb");
        assert!(took(&mut t, &json!({"is": "ok", "rev": 3, "typing": false, "seen": 1, "room": 2, "list": [say(b, 2), say(a, 1)], "ids": [[a, 0], [b, 0]]})));
        assert_eq!(t.list.iter().map(|n| (&*n.mid, n.n)).collect::<Vec<_>>(), [(a, 1), (b, 2)]);
        assert!(!took(&mut t, &json!({"is": "same", "rev": 3, "typing": false, "seen": 1, "room": 2})));
        assert!(took(&mut t, &json!({"is": "same", "rev": 3, "typing": true, "seen": 1, "room": 2})) && t.typing);
        // One you just wrote is not lost while the server doesn't know it, and becomes the same one afterwards.
        t.list.push(Note { mid: "00000000000000cc".into(), theirs: false, n: 0, at: 0, words: json!({}), pic: false, sent: false, picture: None, state: State::There, why: "" });
        assert!(took(&mut t, &json!({"is": "ok", "rev": 4, "typing": false, "seen": 1, "room": 2, "list": [say("00000000000000cc", 3)], "ids": [[b, 0], ["00000000000000cc", 0]]})));
        assert_eq!(t.list.iter().map(|n| (&*n.mid, n.n)).collect::<Vec<_>>(), [(b, 2), ("00000000000000cc", 3)]);
        // Somebody who isn't the owner can't put words in the owner's mouth.
        assert!(took(&mut t, &json!({"is": "ok", "rev": 5, "typing": false, "seen": 1, "room": 2, "list": [{"n": 4, "mid": a, "mine": 1, "body": c.write(a, "{\"k\":\"text\",\"text\":\"x\"}"), "at": 1, "pic": 0}], "ids": [[b, 0], ["00000000000000cc", 0], [a, 0]]})));
        assert_eq!(t.list.last().unwrap().words, json!({"k": "broken"}));
    }
}
