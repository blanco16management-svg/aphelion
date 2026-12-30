//! "Where did you hear about us?" in the setup. The one thing Aphelion ever asks about you: it is asked once, you can skip it, and only
//! the place you chose is sent. Not when, from where, or by whom, and nothing that would tell two answers from the same computer apart.
use crate::{app, plat};
use serde_json::json;
use std::cell::RefCell;

/// The same names as on the server (admin/src/heard.js) and in the setup (welcome.html).
const PLACES: &[&str] = &["X", "Google", "Reddit", "YouTube", "TikTok", "Instagram", "GitHub", "Hacker News", "App Store", "Microsoft Store", "An AI", "A friend", "Elsewhere"];
/// Long enough to go back a step and choose something else.
const WAIT: f64 = if cfg!(feature = "drive") { 1.0 } else { 20.0 };

#[derive(PartialEq)]
enum Now { Quiet, Waits(String), Sent }
thread_local! { static NOW: RefCell<Now> = const { RefCell::new(Now::Quiet) } }

/// Only somebody who is new here, and only until there is an answer.
pub fn asks(store: &crate::store::Store) -> bool { store.get("heard").is_none() }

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
    /// The setup offers what can be sent, and nothing else.
    #[test]
    fn the_setup_knows_the_same_places() {
        let page = include_str!("pages/welcome.html");
        let l = page.split_once("PLACES=[").and_then(|x| x.1.split_once(']')).unwrap().0;
        let mut there: Vec<&str> = l.split('\'').skip(1).step_by(2).collect();
        there.sort();
        let mut all = super::PLACES.to_vec();
        all.sort();
        assert_eq!(there, all);
        let marks = include_str!("pages/brands.js");
        for p in all { assert!(marks.contains(&format!("'{p}':[")) || marks.contains(&format!("\n{p}:[")), "{p} has no mark") }
    }
}
