//! Your username. There is no email and no password: a secret key in the system's own vault shows that the name is yours, and a
//! recovery code brings it to another computer. The server only gets hashes to keep, see `server/schema.sql`.
use crate::store::{Store, now};
use crate::{app, plat};
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};

/// Where the key and the code lie in the vault.
const PLACE: (&str, &str) = ("aphelion", "username");
/// Without I, L, O and U, which look like something else.
const LETTERS: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
/// How often the home screen asks whether a friend has come.
const DAY: i64 = 24 * 3600;

/// What the pages show: the name with its number, and who the link that opened Aphelion was from.
pub fn look(s: &Store) -> Value {
    let me = s.get("me").and_then(|m| serde_json::from_str(&m).ok()).unwrap_or(Value::Null);
    json!({"me": me, "by": s.get("me_by").unwrap_or_default()})
}
/// The same rule as on the server.
pub fn good(name: &str) -> bool {
    let b = name.as_bytes();
    (1..=20).contains(&b.len()) && b.iter().all(|c| matches!(c, b'a'..=b'z' | b'0'..=b'9' | b'_')) && b[0] != b'_' && b[b.len() - 1] != b'_' && !name.contains("__")
}
fn tidy(name: &str) -> String { name.trim().trim_start_matches('@').to_lowercase() }

fn hex(b: &[u8]) -> String { b.iter().map(|b| format!("{b:02x}")).collect() }
fn random<const N: usize>() -> [u8; N] { let mut b = [0; N]; getrandom::fill(&mut b).expect("random numbers"); b }
/// A rare code, like the server makes them.
fn rare_word() -> String { let c: Vec<char> = random::<16>().iter().map(|b| LETTERS[*b as usize & 31] as char).collect(); c.chunks(4).map(|c| c.iter().collect::<String>()).collect::<Vec<_>>().join("-") }
fn new_code() -> String { random::<20>().iter().map(|b| LETTERS[*b as usize & 31] as char).collect() }
/// Test computers share one vault.
fn place() -> String {
    #[cfg(feature = "drive")]
    if let Ok(c) = std::env::var("APHELION_COMPUTER") { return format!("{} {c}", PLACE.1) }
    PLACE.1.into()
}
/// A test can have a file instead of the vault, so that it leaves nothing in the real one.
#[cfg(feature = "drive")]
fn pretend() -> Option<std::path::PathBuf> { std::env::var_os("APHELION_VAULT").map(Into::into) }
fn secret() -> Option<String> {
    #[cfg(feature = "drive")]
    if let Some(p) = pretend() { return std::fs::read_to_string(p).ok() }
    plat::secret(PLACE.0, &place())
}
/// The key and the code, if this computer has them.
fn kept() -> Option<(String, String)> { secret()?.split_once(' ').map(|(k, c)| (k.into(), c.into())) }
/// The same, without a word from the system. A test only looks into the real vault when it is about just that, and that one never runs on somebody's own computer.
fn kept_quietly() -> Option<(String, String)> {
    #[cfg(feature = "drive")]
    if pretend().is_some() { return kept() } else if std::env::var_os("APHELION_FIND").is_none() { return None }
    plat::secret_quietly(PLACE.0, &place())?.split_once(' ').map(|(k, c)| (k.into(), c.into()))
}
/// The same, or what is wrong with it.
fn key() -> Result<String, &'static str> { kept().map(|k| k.0).ok_or_else(|| if plat::refused(PLACE.0, &place()) { "refused" } else { "lost" }) }
fn keep(key: &str, code: &str) -> bool {
    #[cfg(feature = "drive")]
    if let Some(p) = pretend() { return std::fs::write(p, format!("{key} {code}")).is_ok() }
    plat::set_secret(PLACE.0, &place(), &format!("{key} {code}")).is_ok()
}
/// A name you are getting back: the code you typed, the key that is to open it, and the code from then on.
type Typed = (String, String, String);
/// These lie beside the key you have until the server has said yes. So neither can get lost, not the old one and not the new one, also when
/// the answer doesn't come and Aphelion ends before you try again.
fn next_place() -> String { format!("{} next", place()) }
#[cfg(feature = "drive")]
fn pretend_next() -> Option<std::path::PathBuf> { pretend().map(|p| { let mut p = p.into_os_string(); p.push(".next"); p.into() }) }
fn keep_next(t: &Typed) -> bool {
    app::with(|a| a.store.borrow().set("me_next", "1").ok());
    let v = json!(t).to_string();
    #[cfg(feature = "drive")]
    if let Some(p) = pretend_next() { return std::fs::write(p, v).is_ok() }
    plat::set_secret(PLACE.0, &next_place(), &v).is_ok()
}
fn kept_next(quietly: bool) -> Option<Typed> {
    #[cfg(feature = "drive")]
    if let Some(p) = pretend_next() { return serde_json::from_str(&std::fs::read_to_string(p).ok()?).ok() } else if quietly && std::env::var_os("APHELION_FIND").is_none() { return None }
    serde_json::from_str(&if quietly { plat::secret_quietly(PLACE.0, &next_place()) } else { plat::secret(PLACE.0, &next_place()) }?).ok()
}
fn drop_next() {
    app::with(|a| a.store.borrow().set("me_next", "").ok());
    #[cfg(feature = "drive")]
    if let Some(p) = pretend_next() { std::fs::remove_file(p).ok(); return }
    plat::drop_secret(PLACE.0, &next_place());
}
/// Whether there is something. Asking the vault can bring up a question of the system, so that only happens then.
fn has_next() -> bool { app::with(|a| a.store.borrow().get("me_next")).is_some_and(|n| n == "1") }
/// One computer counts as one friend. The server gets this hash, and keeps another one made from it.
fn computer() -> String {
    #[cfg(feature = "drive")]
    if let Ok(c) = std::env::var("APHELION_COMPUTER") { return hex(ring::digest::digest(&ring::digest::SHA256, c.as_bytes()).as_ref()) }
    let id = plat::computer().unwrap_or_else(|| app::with(|a| {
        let s = a.store.borrow();
        s.get("computer").unwrap_or_else(|| { let c = hex(&random::<16>()); s.set("computer", &c).ok(); c })
    }));
    hex(ring::digest::digest(&ring::digest::SHA256, format!("aphelion computer {id}").as_bytes()).as_ref())
}

/// The answer, or why not: one of the server's words, or "away" when it didn't answer.
type Said = Result<Value, String>;
fn ask(method: &'static str, path: &str, key: Option<&str>, body: Option<Value>, done: impl FnOnce(Said) + 'static) {
    asking(method, crate::cloud::at(path), key.map(String::from), body.map(|b| b.to_string()), true, Box::new(done));
}
/// A connection breaks now and then, mostly for a moment. So everything is asked a second time before anyone hears about it. The
/// server gives the same answer to the same question twice, also when it had done it already and only the answer got lost.
/// When it took long until nothing came, once is enough.
fn asking(method: &'static str, url: String, key: Option<String>, body: Option<String>, again: bool, done: Box<dyn FnOnce(Said)>) {
    let began = std::time::Instant::now();
    let (u, k, b) = (url.clone(), key.clone(), body.clone());
    plat::ask(method, &u, k.as_deref(), b, move |r| {
        let said = match r {
            None => Err("away".to_string()),
            Some((status, data)) => {
                let v = serde_json::from_slice::<Value>(&data).unwrap_or(Value::Null);
                if status == 200 && v.is_object() { Ok(v) } else { Err(v["error"].as_str().unwrap_or("away").into()) }
            }
        };
        if again && said.as_ref().is_err_and(|e| unheard(e)) && began.elapsed().as_secs() < 8 {
            return plat::later(0.9, move || asking(method, url, key, body, false, done));
        }
        done(said)
    });
}
/// Aphelion's own pages that are open. Checked again inside the page, which may be another one by now.
fn tell(js: &str) {
    let js = format!("if(location.protocol==='aphelion:'&&window.me){{{}}}", js.replace('<', "\\u003c"));
    for w in app::windows().iter().filter(|w| !w.private) {
        for t in w.tabs.borrow().iter().filter(|t| t.url.borrow().starts_with("aphelion://")) { if let Some(v) = &*t.view.borrow() { v.run(&js, false) } }
    }
}
/// What every page shows from now on, and what just happened.
fn now_is(what: &str, more: Value) {
    let d = app::with(|a| look(&a.store.borrow()));
    tell(&format!("me({d},{},{more})", Value::from(what)));
}
/// Whether a name is known here.
fn has() -> bool { app::with(|a| look(&a.store.borrow())["me"].is_object()) }

/// What you choose for your page. One request at a time, and then only the newest of what came in meanwhile. Two at once could
/// arrive the other way around, and the server would keep the older one.
#[derive(Default)]
struct Wear { busy: bool, next: Option<Value>, turns: Vec<String> }
thread_local! {
    static WEAR: RefCell<Wear> = RefCell::default();
    /// Goes up with every change. An answer to something asked before that is old news.
    static CHANGES: Cell<u32> = const { Cell::new(0) };
    /// A random rare code that was sent, and no answer came. The next try sends the same one, so none is lost.
    static UNHEARD: RefCell<Option<String>> = const { RefCell::new(None) };
    /// The same for a recovery code.
    static TYPED: RefCell<Option<Typed>> = const { RefCell::new(None) };
}
fn changed() { CHANGES.set(CHANGES.get().wrapping_add(1)) }
/// `turn` is the page's own mark for this choice. The answer names all it stands for, so a page can tell its own from an older one.
fn wear(body: Value, turn: String) {
    changed();
    let first = WEAR.with_borrow_mut(|w| { w.turns.push(turn); if w.busy { w.next = Some(body); None } else { w.busy = true; Some(body) } });
    if let Some(body) = first { send_wear(body) }
}
fn send_wear(body: Value) {
    let key = match key() { Ok(k) => k, Err(e) => return worn(Err(e.into())) };
    ask("POST", "me/look", Some(&key), Some(body), |r| {
        // The name can be deleted while this was on its way, or be another one by now.
        if let Ok(v) = &r && has() { take(v, &["face", "badges", "type"]) }
        match WEAR.with_borrow_mut(|w| w.next.take()) { Some(next) => send_wear(next), None => worn(r) }
    });
}
fn worn(r: Said) {
    let turns = WEAR.with_borrow_mut(|w| std::mem::take(w)).turns;
    now_is("wear", match r { Ok(_) => json!({"turns": turns}), Err(e) => json!({"error": e, "turns": turns}) });
}
/// Whether the server may have done it although no answer says so.
fn unheard(e: &str) -> bool { matches!(e, "away" | "server") }
/// Makes a rare code. Asking twice for the same one makes one, so a lost answer is simply asked for again.
fn rare_code(key: String, body: Value, again: bool) {
    let sent = body.clone();
    // Only here it matters whether it was asked before, so this counts for itself.
    asking("POST", crate::cloud::at("me/codes"), Some(key.clone()), Some(body.to_string()), false, Box::new(move |r| match r {
        // Whoever asks twice here is Aphelion, so the page doesn't say that you made it before.
        Ok(mut v) => { if !again || sent["random"] == true { v["again"] = false.into() } now_is("newcode", v) }
        Err(e) if again && unheard(&e) => plat::later(0.9, move || rare_code(key, sent, false)),
        Err(e) => {
            if unheard(&e) && sent["random"] == true { UNHEARD.set(sent["code"].as_str().map(String::from)) }
            failed("newcode", &e);
        }
    }));
}
fn failed(what: &str, why: &str) { now_is(what, json!({"error": why})) }
/// Only this much of an answer. What else it says was asked for before something else changed, and may be old.
fn take(v: &Value, what: &[&str]) {
    let mut me = app::with(|a| look(&a.store.borrow())["me"].take());
    if !me.is_object() { return }
    for k in what { me[*k] = v[*k].clone() }
    let at = app::with(|a| a.store.borrow().get("me_at").unwrap_or_default());
    set(&me);
    app::with(|a| { a.store.borrow().set("me_at", &at).ok(); });
}
fn set(v: &Value) {
    changed();
    let me = json!({"no": v["no"], "name": v["name"], "invited": v["invited"], "joined": v["joined"], "rare": v["rare"] == true, "boss": v["boss"] == true,
        "face": v["face"].as_str().unwrap_or(""), "badges": v["badges"].as_array().cloned().unwrap_or_default(), "type": v["type"].as_str().unwrap_or(""), "years": v["years"].as_array().cloned().unwrap_or_default()});
    app::with(|a| { let s = a.store.borrow(); s.set("me", &me.to_string()).ok(); s.set("me_at", &now().to_string()).ok(); s.set("me_by", "").ok(); });
}
fn forget() {
    changed();
    app::with(|a| { let s = a.store.borrow(); s.set("me", "").ok(); s.set("me_by", "").ok(); crate::fall::forget(&s); });
    drop_key();
}
fn drop_key() {
    #[cfg(feature = "drive")]
    if let Some(p) = pretend() { std::fs::remove_file(p).ok(); return }
    plat::drop_secret(PLACE.0, &place());
}

/// A page wants something: what, and with which words.
pub fn act(v: &str) {
    let Ok(v) = serde_json::from_str::<Vec<String>>(v) else { return };
    let word = |i: usize| v.get(i).map(|s| s.chars().take(80).collect::<String>()).unwrap_or_default();
    match &*word(0) {
        "check" => {
            let name = tidy(&word(1));
            if !good(&name) { return tell(&format!("named({},{{error:'name'}})", Value::from(name))) }
            ask("GET", &format!("name/{name}"), None, None, move |r| tell(&format!("named({},{})", Value::from(name), r.unwrap_or_else(|e| json!({"error": e})))));
        }
        // One field for a friend's name and for a rare code. The server says which it is.
        "enter" => ask("POST", "enter", None, Some(json!({"word": word(1)})), |r| match r { Ok(v) => now_is("enter", v), Err(e) => failed("enter", &e) }),
        "make" => make(tidy(&word(1)), tidy(&word(2)), word(3)),
        "rare" => {
            let key = match key() { Ok(k) => k, Err(e) => return failed("rare", e) };
            ask("POST", "me/rare", Some(&key), Some(json!({"rare": word(1)})), |r| match r { Ok(v) => { take(&v, &["rare"]); now_is("rare", json!({})) } Err(e) => failed("rare", &e) });
        }
        // Only the owner gets an answer to these three.
        "codes" => {
            let key = match key() { Ok(k) => k, Err(e) => return failed("codes", e) };
            ask("GET", "me/codes", Some(&key), None, |r| match r { Ok(v) => now_is("codes", v), Err(e) => failed("codes", &e) });
        }
        "newcode" => {
            let key = match key() { Ok(k) => k, Err(e) => return failed("newcode", e) };
            let own = word(1).trim().to_string();
            // Without a word it is one that nobody can guess.
            let body = if own.is_empty() { json!({"code": UNHEARD.take().unwrap_or_else(rare_word), "random": true}) } else { json!({"code": own}) };
            rare_code(key, body, true);
        }
        "dropcode" => {
            let (key, id) = (match key() { Ok(k) => k, Err(e) => return failed("dropcode", e) }, word(1));
            ask("POST", "me/codes", Some(&key), Some(json!({"gone": id})), move |r| match r { Ok(_) => now_is("dropcode", json!({"gone": id})), Err(e) => failed("dropcode", &e) });
        }
        "name" => {
            let key = match key() { Ok(k) => k, Err(e) => return failed("name", e) };
            let name = tidy(&word(1));
            ask("POST", "me/name", Some(&key.clone()), Some(json!({"name": name})), move |r| match r {
                Ok(v) => { take(&v, &["name"]); now_is("name", json!({})) }
                // The server may have done it. Without this, your own new name would be taken, by you.
                Err(e) if unheard(&e) => ask("GET", "me", Some(&key), None, move |r| match r {
                    Ok(v) if v["name"] == name.as_str() => { set(&v); now_is("name", json!({})) }
                    _ => failed("name", &e),
                }),
                Err(e) => failed("name", &e),
            });
        }
        // The picture, and which badges are on your page. What Aphelion Wrapped says only goes along when you show it.
        "wear" => {
            let badges: Vec<String> = word(2).split(',').filter(|b| !b.is_empty()).map(String::from).collect();
            let kind = badges.iter().any(|b| b == "wrapped").then(|| word(3)).unwrap_or_default();
            wear(json!({"face": word(1), "badges": badges, "type": kind, "years": true}), word(4));
        }
        "recover" => {
            // A code from Aphelion's owner works once, so nothing may get lost on the way: the key is kept before the server hears of it, and typing the
            // same code again sends the same key. That code went through a mail or a chat. `next` is the recovery code from then on, which nobody else saw.
            let code = word(1);
            let t = TYPED.take().or_else(|| if has_next() { kept_next(false) } else { None }).filter(|t| t.0 == code).unwrap_or_else(|| (code, hex(&random::<32>()), new_code()));
            if !keep_next(&t) { drop_next(); return failed("recover", "vault") }
            recover(t, true);
        }
        // This Aphelion knows no name, but the vault may still have the key to one: it was deleted and downloaded again, or its folder is gone.
        "find" => find(),
        "code" => now_is("code", json!({"code": kept().map(|k| spaced(&k.1))})),
        "delete" => {
            let Some((key, _)) = kept() else { forget(); return now_is("delete", json!({})) };
            ask("DELETE", "me", Some(&key), None, |r| match r { Ok(_) => { forget(); now_is("delete", json!({})) } Err(e) if e == "key" => { forget(); now_is("delete", json!({})) } Err(e) => failed("delete", &e) });
        }
        // The page with your name is open, so its numbers should be right. What is known goes there at once: something may have
        // changed between making the page and showing it.
        "look" => {
            match key() { Err(e) if has() => failed("look", e), _ => { now_is("look", json!({})); refresh(20); crate::fall::send(true) } }
        }
        // On the game's leaderboard, or off it.
        "fall" => { crate::fall::join(word(1) == "1"); fell(); crate::fall::send(false) }
        "home" => { refresh(DAY); crate::fall::send(false) }
        _ => {}
    }
}
/// `loud`: you are waiting for it.
fn recover(t: Typed, loud: bool) {
    ask("POST", "me/recover", None, Some(json!({"code": t.0, "key": t.1, "next": t.2})), move |r| match r {
        // Your own recovery code stays what it is. Only now the key that was here before makes room.
        Ok(v) => if keep(&t.1, if v["given"] == true { &t.2 } else { &t.0 }) { drop_next(); set(&v); now_is("recover", json!({})) } else if loud { failed("recover", "vault") },
        Err(e) => {
            if unheard(&e) { TYPED.set(Some(t)) } else { drop_next() }
            if loud { failed("recover", &e) }
        }
    });
}
/// You were getting a name back when the answer got lost and Aphelion ended. If the server did it, the name is yours, and this finishes it.
pub fn started() {
    // Points from when there was no connection.
    plat::later(6.0, || crate::fall::send(false));
    if has_next() { plat::later(3.0, || if let Some(t) = kept_next(false) { finish(t) } else { drop_next() }) }
}
fn finish(t: Typed) {
    let then = CHANGES.get();
    ask("GET", "me", Some(&t.1.clone()), None, move |r| match r {
        // You chose a name or typed a code in the meantime.
        _ if CHANGES.get() != then => {}
        // The same question once more only says which code is yours from now on.
        Ok(_) => recover(t, false),
        // It never heard of it, so the code still works, and the name you have stays.
        Err(e) if e == "key" => drop_next(),
        Err(_) => TYPED.set(Some(t)),
    });
}
/// Five letters at a time, however it was typed.
fn spaced(code: &str) -> String {
    let c: Vec<char> = code.chars().filter(char::is_ascii_alphanumeric).map(|c| c.to_ascii_uppercase()).collect();
    c.chunks(5).map(|c| c.iter().collect::<String>()).collect::<Vec<_>>().join("-")
}

fn make(name: String, by: String, rare: String) {
    // The key is kept before anyone else hears of it. If the answer gets lost on the way, the same key asks again.
    let (key, code) = kept().unwrap_or_else(|| (hex(&random::<32>()), new_code()));
    if !keep(&key, &code) { return failed("make", "vault") }
    let body = json!({"name": name, "key": key, "code": code, "computer": computer(), "by": by, "rare": rare});
    let asked = !by.is_empty();
    ask("POST", "me", None, Some(body), move |r| match r {
        Ok(v) => { set(&v); now_is("make", json!({"code": spaced(&code), "uncounted": asked && v["counted"] == false})) }
        Err(e) if e == "have" => ask("GET", "me", Some(&key), None, move |r| match r { Ok(v) => { set(&v); now_is("make", json!({"code": spaced(&code), "had": v["name"] != name.as_str()})) } Err(e) => failed("make", &e) }),
        Err(e) => failed("make", &e),
    });
}

/// Your name comes back by itself. Looked for once after every start, and again only when the server didn't answer.
fn find() {
    thread_local!(static LOOKED: Cell<bool> = const { Cell::new(false) });
    // Another page asked first, and the answer came before this one could hear it.
    if has() { return now_is("look", json!({"found": true})) }
    if LOOKED.replace(true) { return }
    let Some((key, _)) = kept_quietly() else { if !has_next() && let Some(t) = kept_next(true) { finish(t) } return };
    let then = CHANGES.get();
    ask("GET", "me", Some(&key.clone()), None, move |r| match r {
        // You chose a name or typed a code in the meantime.
        _ if CHANGES.get() != then || has() => {}
        Ok(v) => { set(&v); now_is("look", json!({"found": true})) }
        // The name was deleted on another computer, so this key opens nothing any more.
        Err(e) if e == "key" => if kept().is_some_and(|k| k.0 == key) { drop_key() },
        Err(_) => LOOKED.set(false),
    });
}

/// Asks how many friends have come, if the last answer is older than this.
fn refresh(after: i64) {
    thread_local!(static ASKED: Cell<i64> = const { Cell::new(0) });
    let at = app::with(|a| { let s = a.store.borrow(); look(&s)["me"].is_object().then(|| s.get("me_at").and_then(|t| t.parse().ok()).unwrap_or(0)) });
    let Some(at) = at else { return };
    // What you just chose is on its way. Its own answer says how it is.
    if now() - at < after || now() - ASKED.get() < 20 || WEAR.with_borrow(|w| w.busy) { return }
    let Some((key, _)) = kept() else { return };
    ASKED.set(now());
    let then = CHANGES.get();
    ask("GET", "me", Some(&key), None, move |r| match r {
        // You changed something in the meantime, and this doesn't know about it yet.
        _ if CHANGES.get() != then => {}
        Ok(v) => { set(&v); now_is("look", json!({})) }
        // The name was deleted on another computer.
        Err(e) if e == "key" => { forget(); now_is("look", json!({})) }
        Err(_) => {}
    });
}

/// You are here in the first days of `year`, so your name gets its badge. The server looks at its own clock. As long as it doesn't know this badge, nothing happens and nothing is shown.
pub fn new_year(year: i64) {
    thread_local!(static ASKED: Cell<i64> = const { Cell::new(0) });
    let needs = app::with(|a| { let me = look(&a.store.borrow())["me"].take(); me.is_object() && !me["years"].as_array().is_some_and(|l| l.iter().any(|y| y.as_i64() == Some(year))) });
    if !needs || now() - ASKED.get() < 600 { return }
    let Some((key, _)) = kept() else { return };
    ASKED.set(now());
    ask("POST", "me/year", Some(&key), Some(json!({})), |r| if let Ok(v) = r && has() { take(&v, &["years"]); now_is("look", json!({})) });
}

/// The game's leaderboard: what you have, or nothing to be taken off it. It is asked by itself, so the system isn't asked for the key when it would say a word about it.
pub fn board(mine: Option<Value>, done: impl FnOnce(Said) + 'static) {
    let Some((key, _)) = kept_quietly() else { return done(Err("vault".into())) };
    match mine { Some(m) => ask("POST", "me/fall", Some(&key), Some(m), done), None => ask("DELETE", "me/fall", Some(&key), None, done) }
}
/// Something about the leaderboard is new. The profile page shows it.
pub fn fell() { tell(&format!("window.fell?.({})", crate::fall::seen(false))) }

/// The start of an invite link, which the button on someone's page opens.
pub const LINK: &str = "aphelion-invite:";
/// Who the link is from. Anyone can make a link, so only a name comes through.
pub fn from_link(u: &str) -> Option<String> {
    let name = tidy(u.get(..LINK.len()).filter(|s| s.eq_ignore_ascii_case(LINK)).and(u.get(LINK.len()..))?.trim_matches('/'));
    good(&name).then_some(name)
}
/// Someone's invite was opened. The setup takes the name if it is on screen. Otherwise choosing an @handle opens, with the friend filled in.
pub fn invited(by: &str) {
    let has = app::with(|a| { let s = a.store.borrow(); let has = look(&s)["me"].is_object(); if !has { s.set("me_by", by).ok(); } has });
    now_is("by", json!({}));
    let w = app::normal();
    let setting_up = !has && w.tabs.borrow().iter().any(|t| *t.url.borrow() == "aphelion://welcome");
    if !setting_up { w.page(if has { "profile" } else { "handle" }) }
    w.shell.front();
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_follow_the_servers_rule() {
        for n in ["lowe", "a_b", "x1", "42", "x", "7", "aaaaaaaaaaaaaaaaaaaa"] { assert!(good(n), "{n}") }
        for n in ["", "_", "_ab", "ab_", "a__b", "Lowe", "å12", "a b", "a-b", "aaaaaaaaaaaaaaaaaaaaa", "../x"] { assert!(!good(n), "{n}") }
        assert_eq!(tidy(" @Lowe "), "lowe");
    }
    #[test]
    fn a_link_brings_a_name_and_nothing_else() {
        assert_eq!(from_link("aphelion-invite:lowe").as_deref(), Some("lowe"));
        assert_eq!(from_link("APHELION-INVITE://Lowe/").as_deref(), Some("lowe"));
        for u in ["aphelion-invite:", "aphelion-invite:a b", "aphelion-invite:');alert(1)", "aphelion-invite:lowe/x", "https://lowe", "aphelion-inviteå"] { assert_eq!(from_link(u), None, "{u}") }
    }
    #[test]
    fn codes_are_easy_to_type() {
        let c = new_code();
        assert_eq!(c.len(), 20);
        assert!(c.bytes().all(|b| LETTERS.contains(&b)));
        assert_ne!(c, new_code());
        let r = rare_word();
        assert!(r.len() == 19 && r.split('-').all(|p| p.len() == 4 && p.bytes().all(|b| LETTERS.contains(&b))), "{r}");
        assert_eq!(spaced("abcde fghjk-mnpqr01234"), "ABCDE-FGHJK-MNPQR-01234");
    }
}
