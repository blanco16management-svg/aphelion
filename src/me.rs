//! Your username. There is no email and no password: a secret key in the system's own vault shows that the name is yours, and a
//! recovery code brings it to another computer. The server only gets hashes to keep, see `server/schema.sql`.
use crate::store::{Store, now};
use crate::{app, plat};
use serde_json::{Value, json};
use std::cell::Cell;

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
fn new_code() -> String { random::<20>().iter().map(|b| LETTERS[*b as usize & 31] as char).collect() }
/// Test computers share one vault.
fn place() -> String {
    #[cfg(feature = "drive")]
    if let Ok(c) = std::env::var("APHELION_COMPUTER") { return format!("{} {c}", PLACE.1) }
    PLACE.1.into()
}
/// The key and the code, if this computer has them.
fn kept() -> Option<(String, String)> { plat::secret(PLACE.0, &place())?.split_once(' ').map(|(k, c)| (k.into(), c.into())) }
/// The same, or what is wrong with it.
fn key() -> Result<String, &'static str> { kept().map(|k| k.0).ok_or_else(|| if plat::refused(PLACE.0, &place()) { "refused" } else { "lost" }) }
fn keep(key: &str, code: &str) -> bool { plat::set_secret(PLACE.0, &place(), &format!("{key} {code}")).is_ok() }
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
    plat::ask(method, &crate::cloud::at(path), key, body.map(|b| b.to_string()), move |r| {
        let Some((status, data)) = r else { return done(Err("away".into())) };
        let v = serde_json::from_slice::<Value>(&data).unwrap_or(Value::Null);
        done(if status == 200 && v.is_object() { Ok(v) } else { Err(v["error"].as_str().unwrap_or("away").into()) })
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
fn failed(what: &str, why: &str) { now_is(what, json!({"error": why})) }
fn set(v: &Value) {
    let me = json!({"no": v["no"], "name": v["name"], "invited": v["invited"], "joined": v["joined"], "rare": v["rare"] == true, "boss": v["boss"] == true,
        "face": v["face"].as_str().unwrap_or(""), "badges": v["badges"].as_array().cloned().unwrap_or_default(), "type": v["type"].as_str().unwrap_or("")});
    app::with(|a| { let s = a.store.borrow(); s.set("me", &me.to_string()).ok(); s.set("me_at", &now().to_string()).ok(); s.set("me_by", "").ok(); });
}
fn forget() {
    app::with(|a| { let s = a.store.borrow(); s.set("me", "").ok(); s.set("me_by", "").ok(); });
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
            ask("POST", "me/rare", Some(&key), Some(json!({"rare": word(1)})), |r| match r { Ok(v) => { set(&v); now_is("rare", json!({})) } Err(e) => failed("rare", &e) });
        }
        // Only the owner gets an answer to these three.
        what @ ("codes" | "newcode" | "dropcode") => {
            let key = match key() { Ok(k) => k, Err(e) => return failed(what, e) };
            // Without a word the server makes one that nobody can guess.
            let (what, body) = match what { "codes" => ("codes", None), "newcode" => ("newcode", Some(json!({"code": word(1)}))), _ => ("dropcode", Some(json!({"gone": word(1)}))) };
            ask(if body.is_some() { "POST" } else { "GET" }, "me/codes", Some(&key), body, move |r| match r { Ok(v) => now_is(what, v), Err(e) => failed(what, &e) });
        }
        "name" => {
            let key = match key() { Ok(k) => k, Err(e) => return failed("name", e) };
            ask("POST", "me/name", Some(&key), Some(json!({"name": tidy(&word(1))})), |r| match r { Ok(v) => { set(&v); now_is("name", json!({})) } Err(e) => failed("name", &e) });
        }
        // The picture, and which badges are on your page. What Aphelion Wrapped says only goes along when you show it.
        "wear" => {
            let key = match key() { Ok(k) => k, Err(e) => return failed("wear", e) };
            let badges: Vec<String> = word(2).split(',').filter(|b| !b.is_empty()).map(String::from).collect();
            let kind = badges.iter().any(|b| b == "wrapped").then(|| word(3)).unwrap_or_default();
            ask("POST", "me/look", Some(&key), Some(json!({"face": word(1), "badges": badges, "type": kind})), |r| match r { Ok(v) => { set(&v); now_is("wear", json!({})) } Err(e) => failed("wear", &e) });
        }
        "recover" => {
            let (code, key) = (word(1), hex(&random::<32>()));
            ask("POST", "me/recover", None, Some(json!({"code": code, "key": key})), move |r| match r {
                Ok(_) if !keep(&key, &code) => failed("recover", "vault"),
                Ok(v) => { set(&v); now_is("recover", json!({})) }
                Err(e) => failed("recover", &e),
            });
        }
        "code" => now_is("code", json!({"code": kept().map(|k| spaced(&k.1))})),
        "delete" => {
            let Some((key, _)) = kept() else { forget(); return now_is("delete", json!({})) };
            ask("DELETE", "me", Some(&key), None, |r| match r { Ok(_) => { forget(); now_is("delete", json!({})) } Err(e) if e == "key" => { forget(); now_is("delete", json!({})) } Err(e) => failed("delete", &e) });
        }
        // The page with your name is open, so its numbers should be right.
        "look" => {
            let has = app::with(|a| look(&a.store.borrow())["me"].is_object());
            match key() { Err(e) if has => failed("look", e), _ => refresh(20) }
        }
        "home" => refresh(DAY),
        _ => {}
    }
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

/// Asks how many friends have come, if the last answer is older than this.
fn refresh(after: i64) {
    thread_local!(static ASKED: Cell<i64> = const { Cell::new(0) });
    let at = app::with(|a| { let s = a.store.borrow(); look(&s)["me"].is_object().then(|| s.get("me_at").and_then(|t| t.parse().ok()).unwrap_or(0)) });
    let Some(at) = at else { return };
    if now() - at < after || now() - ASKED.get() < 20 { return }
    let Some((key, _)) = kept() else { return };
    ASKED.set(now());
    ask("GET", "me", Some(&key), None, |r| match r {
        Ok(v) => { set(&v); now_is("look", json!({})) }
        // The name was deleted on another computer.
        Err(e) if e == "key" => { forget(); now_is("look", json!({})) }
        Err(_) => {}
    });
}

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
        assert_eq!(spaced("abcde fghjk-mnpqr01234"), "ABCDE-FGHJK-MNPQR-01234");
    }
}
