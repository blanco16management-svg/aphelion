//! The first days of a new year: a short film the first time you open Aphelion in it, a card, and a color for the galaxy that you keep.
use crate::app::{self, with};
use crate::plat::{self, View};
use crate::store::Store;
use crate::win::{HOME, NEWYEAR, Win};
use crate::wrapped::{civil, clock};
use serde_json::{Value, json};
use std::rc::Rc;

/// So many days it is there, from January 1.
const DAYS: i64 = 7;
/// The year that began a few days ago. `hour`: of the clock on the wall.
fn season(hour: i64) -> Option<i64> { let (y, m, d) = civil(hour.div_euclid(24)); (m == 1 && d <= DAYS).then_some(y) }

impl Store {
    fn this_new_year(&self) -> Option<i64> { season(self.hour(clock())) }
    /// The same, and already in the last minute before it.
    fn coming(&self) -> Option<i64> { season(self.hour(clock() + 60)) }
    /// The new year you haven't seen yet. Somebody who has just been through the introduction sees it the next time.
    pub fn new_year(&self) -> Option<i64> {
        let busy = self.get("began").and_then(|b| b.parse::<i64>().ok()).is_some_and(|b| (0..3600).contains(&(clock() - b)));
        self.coming().filter(|y| !busy && !self.new_year_over(*y))
    }
    /// You saw it to the end, or it began twice and you closed it both times.
    fn new_year_over(&self, y: i64) -> bool { self.get("newyear_seen").is_some_and(|s| s == y.to_string()) || self.get("newyear_try").is_some_and(|s| s == format!("{y} 2")) }
    /// For the home screen: whether the film can still come, and whether its color is yours. `skew`: a test may live on another day.
    pub fn new_year_home(&self) -> Value { json!({"due": self.coming().is_none_or(|y| !self.new_year_over(y)), "own": self.get("newyears").is_some(), "skew": (clock() - crate::store::now()) * 1000}) }
    /// For the film. `eve`: it isn't midnight yet.
    pub fn new_year_page(&self) -> Value {
        let y = self.coming();
        json!({"year": y, "eve": y.is_some() && self.this_new_year().is_none(), "seen": y.is_some_and(|y| self.new_year_over(y)), "skew": (clock() - crate::store::now()) * 1000, "you": crate::me::look(self), "galaxy": self.pref("home_galaxy")})
    }
    /// It began, so its color is yours from now on.
    fn new_year_began(&self) {
        let Some(y) = self.this_new_year() else { return };
        let had = self.get("newyears").unwrap_or_default();
        if !had.split(' ').any(|h| h == y.to_string()) { self.set("newyears", format!("{had} {y}").trim()).ok(); }
        let again = self.get("newyear_try").is_some_and(|s| s.starts_with(&format!("{y} ")));
        self.set("newyear_try", &format!("{y} {}", 1 + u8::from(again))).ok();
    }
    fn new_year_seen(&self) { if let Some(y) = self.this_new_year() { self.set("newyear_seen", &y.to_string()).ok(); } }
    /// The card, one for each year. `at`: what the clock said when the film began.
    fn keep_new_year(&self, galaxy: &str, picture: &[u8], at: &str) -> Option<()> {
        let y = self.this_new_year()?;
        let galaxy = serde_json::from_str::<Value>(galaxy).ok().filter(|g| g.is_object() && g.to_string().len() < 200)?;
        if at.len() != 5 || !at.bytes().enumerate().all(|(i, b)| if i == 2 { b == b':' } else { b.is_ascii_digit() }) { return None }
        let day = self.hour(clock()).div_euclid(24);
        self.put_card(&format!("{y} NewYear"), 4, &json!({"kind": "newyear", "title": format!("New Year {y}"), "year": y, "from": day, "to": day, "clock": at, "tier": 4, "goals": [], "galaxy": galaxy, "me": self.card_me()}), picture)
    }
}

/// The home screen or the film says something.
pub fn act(w: &Rc<Win>, view: &View, v: &str) {
    let Ok(l) = serde_json::from_str::<Vec<String>>(v) else { return };
    match l.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        // A home screen is open and in sight, and nobody types: now is a good moment. In one window only.
        ["due"] => {
            // Whoever saw it and got a name after that has the badge as well.
            if let Some(y) = with(|a| { let s = a.store.borrow(); s.this_new_year().filter(|y| s.get("newyears").is_some_and(|h| h.split(' ').any(|h| h == y.to_string()))) }) { crate::me::new_year(y) }
            let typing = w.shell.typing() && !w.shell.address().trim().is_empty();
            let here = w.current().is_some_and(|t| *t.url.borrow() == HOME && t.view.borrow().as_ref().is_some_and(|v| v.same(view)));
            let plays = app::windows().iter().any(|w| w.current().is_some_and(|t| *t.url.borrow() == NEWYEAR));
            if here && !typing && !plays && !w.private && !w.locked.get() && with(|a| a.store.borrow().new_year().is_some()) { let w = w.clone(); plat::later(0.0, move || w.go(NEWYEAR)) }
        }
        ["began"] => { with(|a| a.store.borrow().new_year_began()); if let Some(y) = with(|a| a.store.borrow().this_new_year()) { crate::me::new_year(y) } }
        ["keep", galaxy, picture, at] => {
            use base64::Engine;
            let Some(p) = picture.strip_prefix("data:image/jpeg;base64,").and_then(|p| base64::engine::general_purpose::STANDARD.decode(p).ok()) else { return };
            with(|a| a.store.borrow().keep_new_year(galaxy, &p, at));
        }
        ["left"] => with(|a| a.store.borrow().new_year_seen()),
        _ => {}
    }
}
/// Aphelion starts. Whoever has their tabs back sees it in a tab of its own, unless a link opened it. A home screen asks for it by itself.
pub fn at_start() {
    let at = || app::windows().into_iter().find(|w| !w.private).and_then(|w| { let u = w.current()?.url.borrow().clone(); Some((w, u)) });
    let Some((_, was)) = at() else { return };
    plat::later(1.2, move || {
        let Some((w, now)) = at() else { return };
        if now == was && now != HOME && !w.locked.get() && !w.shell.typing() && with(|a| { let s = a.store.borrow(); s.new_year().is_some() && s.this_new_year().is_some() }) { w.page("newyear") }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wrapped::day_of;

    #[test]
    fn it_is_there_for_a_week() {
        let at = |y, m, d, h| day_of(y, m, d) * 24 + h;
        assert_eq!([at(2026, 12, 31, 23), at(2027, 1, 1, 0), at(2027, 1, 7, 23), at(2027, 1, 8, 0), at(2027, 2, 1, 5), at(2028, 1, 3, 5)].map(season), [None, Some(2027), Some(2027), None, None, Some(2028)]);
    }
    #[test]
    fn its_card_and_its_color_stay() {
        let s = Store::open(std::path::Path::new(":memory:")).unwrap();
        // Outside of the season there is nothing to see and nothing to keep.
        if s.this_new_year().is_none() { assert!(s.new_year_page()["eve"] == true || s.new_year().is_none()); s.new_year_began(); assert!(s.get("newyears").is_none()); assert!(s.keep_new_year("{}", &[0xff, 0xd8], "00:00").is_none()) }
        s.put_card("2027 NewYear", 4, &json!({"kind": "newyear", "year": 2027}), &[0xff, 0xd8]).unwrap();
        assert_eq!(s.cards().len(), 1);
        // It says nothing about what you are.
        assert_eq!(s.year_type(), Value::Null);
        assert!(s.put_card("2027 NewYear", 4, &json!({}), b"no picture").is_none());
    }
    #[test]
    fn closing_it_twice_is_enough() {
        let s = Store::open(std::path::Path::new(":memory:")).unwrap();
        assert!(!s.new_year_over(2027));
        s.set("newyear_try", "2027 1").unwrap(); assert!(!s.new_year_over(2027));
        s.set("newyear_try", "2027 2").unwrap(); assert!(s.new_year_over(2027) && !s.new_year_over(2028));
        s.set("newyear_seen", "2028").unwrap(); assert!(s.new_year_over(2028));
    }
}
