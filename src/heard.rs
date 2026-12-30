//! "Where did you hear about Aphelion?" on the home screen, some time after the setup. The one thing Aphelion ever asks about you: it is
//! asked once, you can send it away, and only the place you chose is sent. Not when, from where, or by whom, and nothing that would tell two answers from the same computer apart.
use crate::{app, plat};
use serde_json::json;
use std::cell::RefCell;

/// The same names as on the server (admin/src/heard.js) and on the home screen (home.html).
const PLACES: &[&str] = &["X", "Google", "Reddit", "YouTube", "TikTok", "Instagram", "GitHub", "Hacker News", "App Store", "Microsoft Store", "An AI", "A friend", "Elsewhere"];
/// Long enough to think of a better answer in another tab.
const WAIT: f64 = if cfg!(feature = "drive") { 1.0 } else { 20.0 };

#[derive(PartialEq)]
enum Now { Quiet, Waits(String), Sent }
thread_local! { static NOW: RefCell<Now> = const { RefCell::new(Now::Quiet) } }

/// How long after the setup it comes, and how long somebody counts as new. In seconds.
const LATER: i64 = if cfg!(feature = "drive") { 0 } else { 600 };
const NEW: i64 = 14 * 86400;
/// Only somebody who is new here, not right away, and only until there is an answer.
pub fn asks(store: &crate::store::Store) -> bool { store.get("heard").is_none() && due(crate::store::now(), store.get("began").and_then(|b| b.parse().ok())) }
fn due(now: i64, began: Option<i64>) -> bool { began.is_some_and(|b| (LATER..NEW).contains(&(now - b))) }

/// What you chose, or nothing when you skipped it.
pub fn answer(place: &str) {
    app::with(|a| a.store.borrow().set("heard", "1").ok());
    let place = PLACES.iter().find(|p| **p == place).copied().unwrap_or_default();
    let first = NOW.with_borrow_mut(|n| match n {
        Now::Sent => false,
        Now::Waits(p) => { *p = place.into(); false }
        Now::Quiet => { *n = Now::Waits(place.into()); true }
    });
    if first { plat::later(WAIT, send) }
}
fn send() {
    let Now::Waits(place) = NOW.with_borrow_mut(|n| std::mem::replace(n, Now::Sent)) else { return };
    // Skipped: nobody hears anything, not even that.
    if place.is_empty() { NOW.set(Now::Quiet); return }
    plat::ask("POST", &crate::net::ours("heard"), None, Some(json!({ "from": place }).to_string()), |got| if cfg!(feature = "drive") { println!("heard {:?}", got.map(|g| (g.0, String::from_utf8_lossy(&g.1).to_string()))) });
}

#[cfg(test)]
mod tests {
    /// The home screen offers what can be sent, and nothing else.
    #[test]
    fn the_page_knows_the_same_places() {
        let page = include_str!("pages/home.html");
        let l = page.split_once("PLACES=[").and_then(|x| x.1.split_once(']')).unwrap().0;
        let mut there: Vec<&str> = l.split('\'').skip(1).step_by(2).collect();
        there.sort();
        let mut all = super::PLACES.to_vec();
        all.sort();
        assert_eq!(there, all);
    }
    /// Not in the setup, not right after it, and never somebody who has been here for long.
    #[test]
    fn it_waits_and_then_gives_up() {
        use super::{LATER, NEW, due};
        assert!(!include_str!("pages/welcome.html").contains("hear about"));
        assert!(!due(5000, None) && due(5000 + LATER, Some(5000)) && due(5000 + NEW - 1, Some(5000)) && !due(5000 + NEW, Some(5000)) && !due(4000, Some(5000)));
    }
}
