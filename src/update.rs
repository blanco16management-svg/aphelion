//! New versions of Aphelion. Every six hours it asks aphelionbrowser.com for the newest one, downloads it, checks that it is genuine,
//! and puts it in place when Aphelion closes. Nothing about you is sent, and it can be turned off in Settings.
//! The edition from the Microsoft Store does none of this: there, the Store brings new versions.
use crate::{app, pages, plat};
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};

/// What is new, shown once after an update.
pub const PAGE: &str = "aphelion://new";
/// The version that page is about. Smaller ones that only repair something don't open it.
pub const NEWS: &str = "2.0.0";
/// Whether to show what is new: Aphelion was here before, and that was an older one.
pub fn news() -> bool {
    let was = app::with(|a| { let s = a.store.borrow(); let was = s.get("version"); s.set("version", pages::VERSION).ok(); was });
    // Versions before this one didn't write down which they are.
    let new = newer(NEWS, was.as_deref().unwrap_or("1.2.1")) && (!cfg!(feature = "drive") || std::env::var_os("APHELION_NEWS").is_some());
    // The home screen has a small note about it, until you have read it or sent it away.
    if new { app::with(|a| a.store.borrow().set("note", NEWS).ok()); }
    new
}
use std::path::PathBuf;

/// Written by publish.sh for every version: its number, its files and their checksums.
const NEWEST: &str = "https://aphelionbrowser.com/update/newest.json";
const FILES: &str = "https://aphelionbrowser.com/update/";

#[derive(Clone, Default, PartialEq, Debug)]
enum Now {
    #[default]
    Idle,
    Checking,
    /// How much of it is here, 0 to 1. At 1 it is being checked.
    Loading(String, f64),
    /// Checked and waiting for Aphelion to close.
    Ready(String),
    /// There is one, but Aphelion can't put it in by itself.
    Told(String, String),
    Failed(String),
    Fresh,
}
thread_local! {
    static NOW: RefCell<Now> = RefCell::default();
    static STAGED: RefCell<Option<PathBuf>> = RefCell::default();
    static AGAIN: Cell<bool> = const { Cell::new(false) };
    static TURN: Cell<u32> = const { Cell::new(0) };
    /// The note about it is in a window now.
    static SHOWN: Cell<bool> = const { Cell::new(false) };
}

/// The version that goes in at the next restart.
pub fn ready() -> Option<String> { NOW.with_borrow(|n| if let Now::Ready(v) = n { Some(v.clone()) } else { None }) }

const EVERY: i64 = 6 * 3600;
/// Hourly, a look at whether it is time to ask again.
pub fn started() {
    if plat::update::elsewhere() { return }
    let n = TURN.get() + 1;
    TURN.set(n);
    fn turn(n: u32, wait: f64) {
        plat::later(wait, move || {
            if TURN.get() != n || !app::pref_on("update") { return }
            let last = checked();
            let t = crate::store::now();
            if ready().is_none() && !(last..last + EVERY).contains(&t) { check(false) }
            turn(n, 3600.0);
        });
    }
    turn(n, if cfg!(feature = "drive") { 1.0 } else { 25.0 });
}
fn checked() -> i64 { app::with(|a| a.store.borrow().get("update_at")).and_then(|t| t.parse().ok()).unwrap_or(0) }

pub fn asked(what: &str) {
    if plat::update::elsewhere() { return plat::update::open_elsewhere() }
    match what {
        "check" if !NOW.with_borrow(|n| matches!(n, Now::Checking | Now::Loading(..) | Now::Ready(_))) => check(true),
        "restart" => restart(),
        _ => {}
    }
}
/// For the Settings page.
pub fn look() -> Value {
    if plat::update::elsewhere() { return json!({"is": "store"}) }
    let (is, version, why) = match NOW.with_borrow(Clone::clone) {
        Now::Idle => ("idle", String::new(), String::new()), Now::Checking => ("checking", String::new(), String::new()), Now::Fresh => ("fresh", String::new(), String::new()),
        Now::Loading(v, _) => ("loading", v, String::new()), Now::Ready(v) => ("ready", v, String::new()), Now::Told(v, w) => ("told", v, w), Now::Failed(w) => ("failed", String::new(), w),
    };
    let part = NOW.with_borrow(|n| if let Now::Loading(_, p) = n { *p } else { 0.0 });
    json!({"is": is, "version": version, "why": why, "at": checked(), "part": part})
}

fn set(n: Now) {
    #[cfg(feature = "drive")]
    println!("update {n:?}");
    NOW.set(n);
    let js = format!("update({})", look());
    for w in app::windows() {
        w.shell.redraw();
        w.unask(|a| a.bar.is_some());
        for t in w.tabs.borrow().iter().filter(|t| t.url.borrow().starts_with("aphelion://settings")) { if let Some(v) = t.view.borrow().clone() { v.run(&js, false) } }
    }
}

/// `by_hand`: someone pressed the button, so problems are said out loud on the Settings page.
fn check(by_hand: bool) {
    set(Now::Checking);
    let quiet = move |why: &str| set(if by_hand { Now::Failed(why.into()) } else { Now::Idle });
    plat::fetch(&newest_url(), move |d| {
        let Some(new) = d.and_then(|d| serde_json::from_slice::<Value>(&d).ok()).and_then(|v| newest(&v, plat::update::FILE)) else { return quiet("Couldn’t reach aphelionbrowser.com.") };
        app::with(|a| a.store.borrow().set("update_at", &crate::store::now().to_string()).ok());
        if !newer(&new.version, pages::VERSION) { return set(Now::Fresh) }
        if let Err(why) = able() { set(Now::Told(new.version, why)); return say() }
        let v = new.version.clone();
        set(Now::Loading(v.clone(), 0.0));
        show(&v);
        plat::fetch_seen(&new.url, move |p| NOW.with_borrow_mut(|n| if let Now::Loading(_, at) = n { *at = p }), move |d| {
            let Some(d) = d else { return quiet("The download stopped.") };
            if !is_same(&d, &new.sha) { return quiet("The download was damaged and has been deleted.") }
            // Unpacking and checking takes a few seconds, so it happens beside everything else.
            plat::beside(move || plat::update::stage(d, &v).map(|p| (p, v)), move |got| match got {
                Ok((path, v)) => { STAGED.set(Some(path)); set(Now::Ready(v)); say() }
                Err(why) => quiet(&why),
            });
        });
    });
}
/// Settings has a bar of its own.
fn settings(w: &crate::win::Win) -> bool { w.current().is_some_and(|t| t.url.borrow().starts_with("aphelion://settings")) }
/// The new version is coming in: a bar in the corner. Whoever looks at Settings sees it there instead.
fn show(v: &str) {
    let part = std::rc::Rc::new(Cell::new(0.0));
    if let Some(w) = plat::key_win().filter(|w| !w.private).or_else(|| app::windows().into_iter().find(|w| !w.private)).filter(|w| !settings(w)) {
        w.ask(crate::win::Ask { bar: Some(part.clone()), title: format!("Downloading Aphelion {v}"), sub: "You can go on browsing.".into(), acts: vec![("Hide", Box::new(|_| {}))], tab: None, skip: None });
    }
    follow(part, 0);
}
/// The bar glides to where the download is, however unevenly that comes in.
fn follow(part: std::rc::Rc<Cell<f64>>, n: u32) {
    let Some(to) = NOW.with_borrow(|n| if let Now::Loading(_, p) = n { Some(*p) } else { None }) else { return };
    let at = part.get();
    let next = if (to - at).abs() < 0.001 { to } else { at + (to - at) * 0.12 };
    part.set(next);
    if next != at { for w in app::windows() { if w.asking(|a| a.bar.is_some()) == Some(true) { if settings(&w) { w.unask(|a| a.bar.is_some()) } else { w.show_ask() } } } }
    if n % 6 == 0 { let js = format!("update({})", look()); for w in app::windows() { for t in w.tabs.borrow().iter().filter(|t| t.url.borrow().starts_with("aphelion://settings")) { if let Some(v) = t.view.borrow().clone() { v.run(&js, false) } } } }
    if next == at { plat::later(0.1, move || follow(part, n + 6 - n % 6)) } else { plat::frame(1.0 / 60.0, move || follow(part, n + 1)) }
}
/// A small note that a new version is there, once for each. If its window closes before anyone answers, the next one shows it.
pub fn say() {
    let (v, by_hand) = match NOW.with_borrow(Clone::clone) { Now::Ready(v) => (v, false), Now::Told(v, _) => (v, true), _ => return };
    if SHOWN.get() || app::with(|a| a.store.borrow().get("update_said")).as_deref() == Some(&*v) { return }
    let Some(w) = plat::key_win().filter(|w| !w.private).or_else(|| app::windows().into_iter().find(|w| !w.private)) else { return };
    SHOWN.set(true);
    let seen = |v: &str| { SHOWN.set(false); app::with(|a| a.store.borrow().set("update_said", v).ok()); };
    let (a, b) = (v.clone(), v.clone());
    let first: (&str, crate::win::Act) = if by_hand { ("Download", Box::new(move |w| { seen(&a); w.new_tab("https://aphelionbrowser.com/download", true); })) } else { ("Restart now", Box::new(|_| restart())) };
    w.ask(crate::win::Ask {
        bar: None, title: format!("Aphelion {v} is {}", if by_hand { "out" } else { "ready" }), sub: if by_hand { "This copy can’t update itself." } else { "It installs the next time you open Aphelion." }.into(),
        acts: vec![first, ("Later", Box::new(move |_| seen(&b)))], tab: None, skip: Some(Box::new(|| if SHOWN.try_with(|s| s.set(false)).is_ok() { plat::later(1.0, say) })),
    });
}
/// Can this copy put a new version in by itself? Test builds can say no.
fn able() -> Result<(), String> { if cfg!(feature = "drive") && std::env::var_os("APHELION_UNABLE").is_some() { Err("Install the update by hand.".into()) } else { plat::update::able() } }
/// Closes Aphelion, puts the new version in and opens it again with the same tabs.
pub fn restart() {
    if ready().is_none() { return }
    AGAIN.set(true);
    app::with(|a| a.store.borrow().set("resume", "1").ok());
    plat::quit();
}
/// Aphelion is closing: the last thing that happens.
pub fn leaving() {
    if let Some(p) = STAGED.take() { plat::update::put_in(&p, AGAIN.get()) }
}

struct New { version: String, url: String, sha: String }
fn newest(v: &Value, file: &str) -> Option<New> {
    let version = v["tag_name"].as_str()?.trim_start_matches('v').to_string();
    parts(&version)?;
    let a = v["assets"].as_array()?.iter().find(|a| a["name"] == file)?;
    let (url, sha) = (a["browser_download_url"].as_str()?, a["digest"].as_str()?.strip_prefix("sha256:")?);
    (sha.len() == 64 && sha.bytes().all(|b| b.is_ascii_hexdigit()) && from_us(url, &version, file)).then(|| New { version, url: url.into(), sha: sha.to_lowercase() })
}
fn parts(v: &str) -> Option<[u32; 3]> {
    let mut n = v.split('.').map(|p| p.parse::<u32>().ok());
    let all = [n.next()??, n.next()??, n.next()??];
    n.next().is_none().then_some(all)
}
pub fn newer(a: &str, b: &str) -> bool { matches!((parts(a), parts(b)), (Some(a), Some(b)) if a > b) }
pub fn is_same(d: &[u8], sha: &str) -> bool { ring::digest::digest(&ring::digest::SHA256, d).as_ref().iter().map(|b| format!("{b:02x}")).collect::<String>() == sha }

/// Test builds can look for updates on this computer instead.
#[cfg(feature = "drive")]
fn local() -> Option<String> { std::env::var("APHELION_UPDATE").ok().filter(|u| u.starts_with("http://127.0.0.1:")) }
#[cfg(not(feature = "drive"))]
fn local() -> Option<String> { None }
fn newest_url() -> String { local().unwrap_or(if cfg!(feature = "drive") { String::new() } else { NEWEST.into() }) }
/// Only this one address, letter for letter: our website, that version, this file. Nothing after it and no way around it.
fn from_us(url: &str, version: &str, file: &str) -> bool { url == format!("{FILES}v{version}/{file}") || local().is_some_and(|_| url.starts_with("http://127.0.0.1:")) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_goes_forward() {
        assert!(newer("0.3.0", "0.2.9") && newer("0.10.0", "0.9.9") && newer("1.0.0", "0.99.0"));
        assert!(!newer("0.3.0", "0.3.0") && !newer("0.2.9", "0.3.0") && !newer("0.4", "0.3.0") && !newer("0.4.0-beta", "0.3.0") && !newer("", "0.3.0"));
    }
    #[test]
    fn takes_only_our_own_files() {
        let sha = "a".repeat(64);
        let r = |url: &str, digest: &str| json!({"tag_name": "v0.4.0", "assets": [{"name": "Other.dmg", "browser_download_url": "x"}, {"name": "Aphelion.dmg", "browser_download_url": url, "digest": digest}]});
        let ok = format!("{FILES}v0.4.0/Aphelion.dmg");
        let n = newest(&r(&ok, &format!("sha256:{sha}")), "Aphelion.dmg").unwrap();
        assert_eq!((n.version.as_str(), n.url.as_str()), ("0.4.0", ok.as_str()));
        assert!(newest(&r("https://evil.example/Aphelion.dmg", &format!("sha256:{sha}")), "Aphelion.dmg").is_none());
        let no = |url: String| assert!(newest(&r(&url, &format!("sha256:{sha}")), "Aphelion.dmg").is_none(), "{url}");
        no(ok.replace("https:", "http:")); no(ok.replace("0.4.0", "0.3.0")); no(ok.replace("Aphelion.dmg", "Other.dmg")); no(format!("{ok}?x=1")); no(format!("{FILES}v0.4.0/../../get/Aphelion.dmg"));
        no(ok.replace("aphelionbrowser.com", "aphelionbrowser.com.evil.example")); no(ok.replace("https://", "https://aphelionbrowser.com@evil.example/")); no("https://github.com/aphelion/aphelion/releases/download/v0.4.0/Aphelion.dmg".into());
        assert!(newest(&r(&ok, &format!("sha256:{}", "z".repeat(64))), "Aphelion.dmg").is_none());
        assert!(newest(&r(&ok, ""), "Aphelion.dmg").is_none() && newest(&r(&ok, "md5:1"), "Aphelion.dmg").is_none() && newest(&json!({}), "Aphelion.dmg").is_none());
        assert!(newest(&r(&ok, &format!("sha256:{sha}")), "Aphelion-Setup.exe").is_none());
    }
    #[test]
    fn notices_a_damaged_download() {
        let sha = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";
        assert!(is_same(b"hello", sha) && !is_same(b"hellp", sha) && !is_same(b"", sha));
    }
}
