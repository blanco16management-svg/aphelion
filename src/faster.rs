//! "Optimize" on the speed test: looks at what slows a connection down on this computer, repairs what Aphelion can
//! repair by itself, says what only you can do, and then measures again. What it changed can be undone.
use crate::app::{self, with};
use crate::plat::{self, beside, later};
use crate::{lookup, meter};
use crate::profile::{self, Route};
use serde_json::{Value, json};
use std::cell::RefCell;

/// `is`: busy, good (nothing to do), done (changed just now), note (only you can do it) or offer (you choose).
#[derive(Clone)]
struct Line { key: &'static str, is: &'static str, text: String, back: String }
#[derive(Default)]
struct Tune { round: u32, lines: Vec<Line>, before: Option<[f64; 3]> }
thread_local!(static TUNE: RefCell<Tune> = RefCell::default());
fn change<T>(f: impl FnOnce(&mut Tune) -> T) -> T { TUNE.with(|t| f(&mut t.borrow_mut())) }

pub fn look() -> Value {
    change(|t| json!({"before": t.before, "lines": t.lines.iter().map(|l| json!([l.key, l.is, l.text, match l.is { "done" if !l.back.is_empty() => "Undo", "offer" => "Use it", _ => "" }])).collect::<Vec<_>>()}))
}
pub fn clear() { change(|t| { t.round += 1; t.lines.clear(); t.before = None }) }
fn put(round: u32, key: &'static str, is: &'static str, text: impl Into<String>, back: &str) {
    change(|t| if t.round == round {
        let l = Line { key, is, text: text.into(), back: back.into() };
        match t.lines.iter_mut().find(|o| o.key == key) { Some(o) => *o = l, None => t.lines.push(l) }
    });
    meter::tell();
}

type Step = fn(u32, Box<dyn FnOnce()>);
const STEPS: [Step; 4] = [tabs, blocking, lookups, air];
/// `before`: down, up and delay as they were just measured.
pub fn start(before: [f64; 3], done: impl FnOnce(bool) + 'static) {
    clear();
    let round = change(|t| { t.before = Some(before); t.round });
    step(round, 0, Box::new(done));
}
fn step(round: u32, n: usize, done: Box<dyn FnOnce(bool)>) {
    if change(|t| t.round) != round { return done(false) }
    let Some(s) = STEPS.get(n) else { return later(0.5, move || done(change(|t| t.round) == round)) };
    // Long enough to read what it is doing.
    s(round, Box::new(move || later(0.35, move || step(round, n + 1, done))));
}

/// Pages you haven't looked at for a while still fetch things. The ones that play or hold something you wrote stay.
fn tabs(round: u32, next: Box<dyn FnOnce()>) {
    put(round, "tabs", "busy", "Looking at your other tabs", "");
    let asleep = || app::windows().iter().map(|w| w.tabs.borrow().iter().filter(|t| t.asleep.get()).count()).sum::<usize>();
    let was = asleep();
    for w in app::windows() { w.sleep_old(5) }
    later(0.8, move || {
        let (n, busy) = (asleep().saturating_sub(was), with(|a| a.downloads.borrow().iter().filter(|d| d.state == crate::ui::State::Running).count()));
        match (busy, n) {
            (1, _) => put(round, "tabs", "note", "A download is running and shares your connection", ""),
            (2.., _) => put(round, "tabs", "note", format!("{busy} downloads are running and share your connection"), ""),
            (_, 0) => put(round, "tabs", "good", "No other tabs use your connection", ""),
            (_, 1) => put(round, "tabs", "done", "Put 1 unused tab to sleep", ""),
            _ => put(round, "tabs", "done", format!("Put {n} unused tabs to sleep"), ""),
        }
        next();
    });
}
fn blocking(round: u32, next: Box<dyn FnOnce()>) {
    if app::pref_on("shield") { put(round, "shield", "good", "Ads and trackers are blocked", "") } else {
        app::set_pref("shield", "1");
        put(round, "shield", "done", "Turned on blocking of ads and trackers", "0");
    }
    next();
}
/// Before a page can load, its address has to be found. Some networks are slow at that.
fn lookups(round: u32, next: Box<dyn FnOnce()>) {
    let route = profile::get(0).route;
    if route == Route::Tor { return next() }
    put(round, "lookups", "busy", "Timing how fast addresses are found", "");
    beside(lookup::compare, move |(own, all)| {
        let best = all.iter().min_by(|a, b| a.1.total_cmp(&b.1)).copied();
        let now = app::pref("resolver");
        let (is, text, back) = judge(route, own, &all, best, &now);
        if is == "done" { app::set_pref("resolver", best.map_or("Quad9", |b| b.0)) }
        put(round, "lookups", is, text, &back);
        next();
    });
}
fn judge(route: Route, own: Option<f64>, all: &[(&'static str, f64)], best: Option<(&'static str, f64)>, now: &str) -> (&'static str, String, String) {
    let ms = |v: f64| format!("{} ms", v.round().max(1.0));
    let Some((name, fast)) = best else { return ("good", own.map_or("Couldn’t time the lookups".into(), |o| format!("Addresses are found in {}", ms(o))), String::new()) };
    if route == Route::Lookups {
        let mine = all.iter().find(|a| a.0 == now).map(|a| a.1);
        // Who sees your lookups is your choice, so a few milliseconds are no reason to change it.
        if name != now && mine.is_none_or(|m| m - fast >= 25.0) { return ("done", format!("Switched the lookup service to {name}, {}", mine.map_or("because the old one didn’t answer".into(), |m| format!("{} instead of {}", ms(fast), ms(m)))), now.into()) }
        return ("good", format!("Addresses are found in {}", ms(mine.unwrap_or(fast))), String::new());
    }
    match own {
        Some(o) if o - fast < 30.0 || fast > o * 0.5 => ("good", format!("Addresses are found in {}", ms(o)), String::new()),
        Some(o) => ("offer", format!("Your network finds addresses in {}. {name} needs {}", ms(o), ms(fast)), name.into()),
        None => ("offer", format!("Your network is slow to find addresses. {name} needs {}", ms(fast)), name.into()),
    }
}
/// What only you can change.
fn air(round: u32, next: Box<dyn FnOnce()>) {
    beside(plat::wifi, move |w| {
        if let Some((strong, band)) = w { let (is, text) = advice(strong, band); put(round, "wifi", is, text, ""); }
        next();
    });
}
fn advice(strong: f64, band: Option<u8>) -> (&'static str, &'static str) {
    if strong < 0.4 { return ("note", "Your Wi-Fi signal is weak. Move closer to the router, or use a cable") }
    if band == Some(2) { return ("note", "You are on 2.4 GHz Wi-Fi. If your router also has 5 GHz, that one is faster") }
    if strong < 0.65 { return ("good", "Your Wi-Fi signal is fine. Closer to the router may be faster") }
    ("good", "Your Wi-Fi signal is strong")
}

/// Undo, or the offer that was taken.
pub fn pressed(key: &str) {
    let Some(l) = change(|t| t.lines.iter().find(|l| l.key == key).cloned()) else { return };
    let round = change(|t| t.round);
    match (l.key, l.is) {
        ("shield", "done") => { app::set_pref("shield", &l.back); put(round, "shield", "note", "Blocking is off again", "") }
        ("lookups", "done") if l.back.starts_with(':') => { app::everyday_goes(Route::Normal); put(round, "lookups", "good", "Your network finds addresses again", "") }
        ("lookups", "done") => { app::set_pref("resolver", &l.back); put(round, "lookups", "good", format!("{} finds addresses again", l.back), "") }
        ("lookups", "offer") => { app::set_pref("resolver", &l.back); app::everyday_goes(Route::Lookups); put(round, "lookups", "done", format!("{} finds addresses now, encrypted", l.back), ":") }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn it_only_changes_what_is_worth_it() {
        let all = [("Quad9", 40.0), ("Mullvad", 60.0), ("Cloudflare", 12.0)];
        let j = |r, own, now: &str| judge(r, own, &all, Some(("Cloudflare", 12.0)), now);
        assert_eq!(j(Route::Normal, Some(20.0), "Quad9").0, "good");
        assert_eq!(j(Route::Normal, Some(90.0), "Quad9").0, "offer");
        assert_eq!(j(Route::Normal, None, "Quad9").0, "offer");
        assert_eq!((j(Route::Lookups, None, "Quad9").0, j(Route::Lookups, None, "Quad9").2), ("done", "Quad9".into()));
        assert_eq!(j(Route::Lookups, None, "Cloudflare").0, "good");
        assert_eq!(judge(Route::Normal, None, &[], None, "Quad9").0, "good");
    }
    #[test]
    fn it_tells_you_about_your_wifi() {
        assert_eq!([advice(0.2, Some(5)).0, advice(0.9, Some(2)).0, advice(0.9, Some(5)).0, advice(0.5, None).0], ["note", "note", "good", "good"]);
    }
}
