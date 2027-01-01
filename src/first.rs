//! The first days: the three things you try yourself at the end of the introduction, and after that a small tip now and then.
use crate::app;
use crate::plat;
use crate::store::{Store, host_of};
use crate::win::{Ask, HOME, Tab, WELCOME, Win};
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// "Open a new tab", and what that tab shows: a page full of ads.
pub const TRY: &str = "aphelion://try";
pub const EXAMPLE: &str = "aphelion://example";
/// How long somebody is new, and how long it is quiet between two tips. In seconds.
const NEW: i64 = 14 * 86400;
const QUIET: i64 = 30 * 60;

#[derive(Clone, Copy, PartialEq)]
enum Step { None, Tab, Ads, Type }
#[derive(Default)]
struct Seen {
    /// The site of the tab you closed last, and when.
    closed: Option<(String, i64)>,
    /// The tabs you were on one after the other, and when.
    went: Vec<(u32, i64)>,
    /// The page you load again and again, and when.
    again: (String, Vec<i64>),
}
thread_local! {
    static STEP: Cell<Step> = const { Cell::new(Step::None) };
    static SEEN: RefCell<Seen> = RefCell::default();
}
fn set(k: &str, v: &str) { app::with(|a| drop(a.store.borrow().set(k, v))) }

// ── what you try yourself ──

/// The introduction is over. `try`: first you do three things yourself.
pub fn start(w: &Win, how: &str) {
    // The pages about a new version end the same way, but whoever sees those isn't new.
    let new = how == "try" || w.current().is_some_and(|t| *t.url.borrow() == WELCOME);
    if new && app::with(|a| a.store.borrow().get("began")).is_none() { set("began", &crate::store::now().to_string()) }
    STEP.set(if how == "try" { Step::Tab } else { Step::None });
    w.go(if how == "try" { TRY } else { HOME });
}
/// What a new tab opens with. The first one, while you are trying things, is the page with the ads.
pub fn opens<'a>(w: &Win, url: &'a str, front: bool) -> &'a str {
    if url != HOME || !front || w.private || STEP.get() != Step::Tab { return url }
    let Some(old) = w.current().filter(|t| *t.url.borrow() == TRY).map(|t| t.id) else { STEP.set(Step::None); return url };
    STEP.set(Step::Ads);
    // The tab you came from becomes an ordinary home screen behind it.
    let me = w.rc();
    plat::later(1.2, move || if let Some(t) = me.tab(old).filter(|t| *t.url.borrow() == TRY) {
        *t.url.borrow_mut() = HOME.into();
        let v = t.view.borrow().clone();
        if let Some(v) = v { v.load(HOME) }
        me.show_address();
    });
    EXAMPLE
}
/// What these two pages ask for.
pub fn act(w: &Rc<Win>, what: &str) {
    let w = w.clone();
    match what {
        "leave" => { STEP.set(Step::None); plat::later(0.0, move || w.go(HOME)) }
        // Your turn: the address waits for the letters.
        "type" => { STEP.set(Step::Type); plat::later(0.0, move || w.focus_address()) }
        _ => {}
    }
}
/// You type while the page with the two letters waits for them. It shows how far you are.
pub fn typed(w: &Win, text: &str, site: Option<&str>) {
    if STEP.get() != Step::Type || !on_example(w) { return }
    if let Some(v) = w.web() { v.run(&format!("globalThis.typed?.({},{})", Value::from(text), json!(site.map(host_of))), false) }
}
fn on_example(w: &Win) -> bool { w.current().is_some_and(|t| *t.url.borrow() == EXAMPLE) }
/// The first letters of a favorite that are enough to get there: two, or three when two mean another site. And that site.
pub fn letters(s: &Store) -> Option<(String, String)> {
    let all: Vec<String> = s.favorites().iter().map(|f| host_of(&f.0)).collect();
    [2, 3].into_iter().find_map(|n| all.iter().find_map(|h| {
        let t: String = h.chars().take(n).collect();
        (t.chars().all(|c| c.is_ascii_alphanumeric()) && s.completes(&t).is_some_and(|c| host_of(&c.1.url) == *h)).then(|| (t, h.clone()))
    }))
}
/// A tab goes to another address. From the page with the ads that is the end of it.
pub fn went(w: &Win, t: &Tab, url: &str) {
    if *t.url.borrow() == EXAMPLE && STEP.replace(Step::None) != Step::None && url.starts_with("http") {
        let me = w.rc();
        plat::later(2.5, move || if !me.locked.get() {
            me.ask(Ask { page: false, bar: None, tab: None, skip: None, title: "That’s all you need".into(), sub: "In the next days Aphelion shows you a small tip now and then, when it fits.".into(),
                acts: vec![("OK", Box::new(|_| {})), ("No tips", Box::new(|_| app::set_pref("tips", "0")))] });
        });
        return;
    }
    let same = SEEN.with_borrow_mut(|s| s.closed.take_if(|c| c.0 == host_of(url)).is_some_and(|c| crate::store::now() - c.1 < 60));
    if same { tip(w, "closed") }
}

// ── tips ──

/// What it says. Each of them comes once, at the moment you could use it.
fn words(id: &str) -> Option<(&'static str, String)> {
    let key = |tag: i32| crate::keys::now(tag).map(|k| k.text());
    Some(match id {
        "closed" => ("Closed a tab by mistake?", format!("{} brings it back.", key(7)?)),
        "tabs" => ("Looking for a tab?", format!("{} finds it by its name.", key(42)?)),
        "two" => ("See both at once", "Drag one of the tabs onto the left or right half of the page.".into()),
        "shield" => ("Does this page not work?", "Click the shield in the address and turn it off for this site.".into()),
        "music" => ("It keeps playing", format!("Click the note {} to pause or skip, from any tab.", if crate::ui::beside() { "in the sidebar" } else { "at the top" })),
        _ => return None,
    })
}
/// Whether one may come now. `began`: when the introduction was over. `last`: when the last tip came.
fn may(now: i64, began: Option<i64>, last: Option<i64>, seen: &str, id: &str) -> bool {
    began.is_some_and(|b| (0..NEW).contains(&(now - b))) && last.is_none_or(|l| now - l >= QUIET || l > now) && !seen.split(' ').any(|s| s == id)
}
fn tip(w: &Win, id: &'static str) {
    let ok = move |w: &Win| !w.private && !w.locked.get() && STEP.get() == Step::None && !w.shell.typing() && w.asking(|_| ()).is_none() && app::pref_on("tips") && app::with(|a| {
        let s = a.store.borrow();
        let n = |k: &str| s.get(k).and_then(|v| v.parse().ok());
        may(crate::store::now(), n("began"), n("tip_at"), &s.get("tips_seen").unwrap_or_default(), id)
    });
    if w.private || !app::with(|a| a.store.borrow().get("began").is_some()) { return }
    let me = w.rc();
    // What you just did gets to finish first.
    plat::later(1.4, move || {
        if !ok(&me) { return }
        let Some((title, sub)) = words(id) else { return };
        app::with(|a| { let s = a.store.borrow(); let seen = s.get("tips_seen").unwrap_or_default(); s.set("tips_seen", format!("{seen} {id}").trim()).ok(); s.set("tip_at", &crate::store::now().to_string()).ok(); });
        me.ask(Ask { page: false, bar: None, tab: None, skip: None, title: title.into(), sub, acts: vec![("Got it", Box::new(|_| {})), ("No more tips", Box::new(|_| app::set_pref("tips", "0")))] });
    });
}
/// A tab is closed. If its site is opened again right away, that was a mistake.
pub fn closed(w: &Win, t: &Tab) { if !w.private && t.web() { SEEN.with_borrow_mut(|s| s.closed = Some((t.host(), crate::store::now()))) } }
/// A new tab is there.
pub fn more(w: &Win) { if w.here().len() >= 12 { tip(w, "tabs") } }
/// You go from the tab `old` to another one.
pub fn moved(w: &Win, old: &Tab, to: &Tab) {
    if w.private || old.id == to.id { return }
    if old.loud() && old.media.borrow().is_some() && !old.video.get() { tip(w, "music") }
    if !old.web() || !to.web() { return }
    if SEEN.with_borrow_mut(|s| to_and_fro(&mut s.went, to.id, crate::store::now())) && w.split.get().is_none() { tip(w, "two") }
}
/// Whether you go back and forth between the same two tabs: six times within a minute.
fn to_and_fro(went: &mut Vec<(u32, i64)>, to: u32, now: i64) -> bool {
    went.retain(|w| now - w.1 < 60);
    went.push((to, now));
    let last: Vec<u32> = went.iter().rev().take(6).map(|w| w.0).collect();
    let there = last.len() == 6 && last[0] != last[1] && last.iter().enumerate().all(|(i, t)| *t == last[i % 2]);
    if there { went.clear() }
    there
}
/// You load this page again.
pub fn reloaded(w: &Win) {
    let Some(t) = w.current().filter(|t| t.web() && !w.private) else { return };
    let now = crate::store::now();
    let often = SEEN.with_borrow_mut(|s| {
        if s.again.0 != t.host() { s.again = (t.host(), vec![]) }
        s.again.1.retain(|a| now - a < 60);
        s.again.1.push(now);
        s.again.1.len() == 3
    });
    // Not on YouTube: there it would be a tip for getting ads.
    if often && app::pref_on("shield") && crate::block::until(&t.host()) == 1 { tip(w, "shield") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tip_comes_once_and_only_in_the_first_days() {
        let day = 86400;
        assert!(may(day, Some(0), None, "", "two"));
        // Somebody who had Aphelion before this never went through it.
        assert!(!may(day, None, None, "", "two"));
        assert!(!may(15 * day, Some(0), None, "", "two"));
        assert!(!may(day, Some(0), None, "closed two", "two"));
        assert!(may(day, Some(0), None, "closed twofold", "two"));
        assert!(!may(day, Some(0), Some(day - 60), "", "two"));
        assert!(may(day, Some(0), Some(day - QUIET), "", "two"));
        // A clock that was wrong and is right again.
        assert!(may(day, Some(0), Some(day * 9), "", "two"));
        assert!(!may(day, Some(day * 9), None, "", "two"));
    }

    #[test]
    fn going_to_and_fro() {
        let run = |l: &[(u32, i64)]| { let mut v = vec![]; l.iter().filter(|(t, n)| to_and_fro(&mut v, *t, *n)).count() };
        assert_eq!(run(&[(1, 0), (2, 5), (1, 10), (2, 15), (1, 20), (2, 25)]), 1);
        assert_eq!(run(&[(1, 0), (2, 5), (1, 10), (2, 15), (1, 20)]), 0);
        assert_eq!(run(&[(1, 0), (2, 5), (3, 10), (2, 15), (1, 20), (2, 25)]), 0);
        // Slowly is nothing special.
        assert_eq!(run(&[(1, 0), (2, 30), (1, 60), (2, 90), (1, 120), (2, 150)]), 0);
    }

    #[test]
    fn the_letters_lead_to_a_favorite() {
        let s = Store::open(std::path::Path::new(":memory:")).unwrap();
        let (t, h) = letters(&s).unwrap();
        assert!(h.starts_with(&t) && t.len() < 4, "{t} {h}");
        s.set("favs", r#"[["https://github.com/","GitHub"],["https://gitlab.com/","GitLab"]]"#).unwrap();
        let (t, h) = letters(&s).unwrap();
        assert_eq!(host_of(&s.completes(&t).unwrap().1.url), h);
        s.set("favs", "[]").unwrap();
        assert_eq!(letters(&s), None);
    }
}
