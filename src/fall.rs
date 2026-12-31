//! Voidillion, the game for when there is no internet (`pages/offline.html`). What came and how good you are stays on this computer. The leaderboard is
//! only for whoever wants to be on it, with their @handle: then the points go to the server the next time there is a connection.
use crate::plat::{View, later};
use crate::store::{Store, now};
use crate::{app, me};
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};

/// The game by itself, for whoever knows the code (store::resolve). Without a word about the internet, and it goes on when you are online.
pub const PAGE: &str = "aphelion://voidillion";
/// What an answer is worth, from the one everybody says to 1 in a Voidillion. The page has them too (TIERS in trivia/ask.js).
const WORTH: [i64; 6] = [10, 20, 40, 60, 85, 100];
/// A setting takes no more letters than this.
const MOST: usize = 1000;
/// The sending waits this long after it went wrong, and after the server said that it can't.
const SOON: i64 = 60;
const LATER: i64 = 3600;

thread_local! {
    /// What came in private windows. It doesn't come again either, but nothing of it is written down or counted.
    static QUIET: RefCell<String> = const { RefCell::new(String::new()) };
    static BUSY: Cell<bool> = const { Cell::new(false) };
    static REST: Cell<i64> = const { Cell::new(0) };
}

/// Two logs together. A log has one letter for each question, at the place of its number: `.` never had, `x` it came and you had no answer, 0 to 5 how
/// rare yours was. A question is an `x` as soon as it comes, so it never comes again. The page does the same (mix, in trivia/ask.js).
fn both(a: &str, b: &str) -> String {
    let fine = |s: &str| s.len() <= MOST && s.bytes().all(|c| matches!(c, b'.' | b'x' | b'0'..=b'5'));
    if !fine(b) { return if fine(a) { a.into() } else { String::new() } }
    let at = |s: &str, i: usize| s.as_bytes().get(i).copied().unwrap_or(b'.');
    let a = if fine(a) { a } else { "" };
    (0..a.len().max(b.len())).map(|i| { let (a, b) = (at(a, i), at(b, i)); (if a == b'.' || a == b'x' && b != b'.' { b } else { a }) as char }).collect()
}
/// How many points, with how many questions, and how many answers were 1 in a Voidillion.
fn sum(log: &str) -> (i64, i64, i64) {
    log.bytes().filter(|c| *c != b'.').fold((0, 0, 0), |(points, n, tops), c| match c { b'0'..=b'5' => (points + WORTH[(c - b'0') as usize], n + 1, tops + (c == b'5') as i64), _ => (points, n + 1, tops) })
}

/// What goes to the leaderboard: everything so far, so nothing counts twice when it is sent twice.
fn mine(s: &Store) -> Value {
    let (points, answers, tops) = sum(&s.pref("fall_log"));
    json!({"points": points, "answers": answers, "tops": tops, "best": s.pref("fall_best").parse::<i64>().unwrap_or(0).min(points)})
}
fn text(s: &Store, k: &str) -> String { s.get(k).unwrap_or_default() }
/// Your name and its number, if you have one.
fn name(s: &Store) -> Option<(String, String)> { let me = me::look(s)["me"].take(); Some((me["name"].as_str()?.into(), me["no"].as_i64()?.to_string())) }
/// Whether you want to be on the leaderboard. That was said for one name, so another one on this computer has to say it again.
fn on(s: &Store) -> bool { name(s).is_some_and(|n| text(s, "fall_on") == n.1) }

/// What the pages show. `quiet`: a private window, where there is no leaderboard.
pub fn look(s: &Store, quiet: bool) -> Value {
    let log = s.pref("fall_log");
    let (on, (points, answers, _)) = (!quiet && on(s), sum(&log));
    json!({"log": if quiet { QUIET.with_borrow(|q| both(&log, q)) } else { log }, "best": s.pref("fall_best").parse::<i64>().unwrap_or(0), "points": points, "answers": answers, "quiet": quiet,
        "name": if quiet { None } else { name(s).map(|n| n.0) }, "on": on, "sent": on && text(s, "fall_sent") == mine(s).to_string(),
        "board": if on { serde_json::from_str(&text(s, "fall_board")).unwrap_or(Value::Null) } else { Value::Null }})
}
pub fn seen(quiet: bool) -> Value { app::with(|a| look(&a.store.borrow(), quiet)) }

/// The page is there, or there again, and says what to call it by.
pub fn opened(v: &View, name: &str, private: bool) {
    if name.len() == 17 && name.bytes().all(|c| c.is_ascii_alphanumeric()) { follow(v.clone(), name.into(), private, 8) }
}
/// What Aphelion asks one page by. Another one every time, so no website can guess it.
pub fn call() -> String {
    let mut n = [0; 8];
    let _ = getrandom::fill(&mut n);
    format!("a{:016x}", u64::from_le_bytes(n))
}

/// Every second: what came in the game, and what did you do with it? The page hears what came in other tabs, so no question ever comes twice.
pub fn follow(v: View, name: String, private: bool, patience: u32) {
    later(1.0, move || {
        let me = v.clone();
        v.js(&format!("window['{name}']?window['{name}'](0,{}):''", seen(private)), false, move |r| {
            let said = r.ok().and_then(|r| r.as_str().map(String::from)).unwrap_or_default();
            let [best, log, wants, ready] = said.split(' ').collect::<Vec<_>>()[..] else {
                // It may still be on its way in.
                if patience > 0 { follow(me, name, private, patience - 1) }
                return;
            };
            if private { QUIET.with_borrow_mut(|q| *q = both(q, log)) } else {
                let (was, best) = (app::pref("fall_log"), best.parse::<i64>().unwrap_or(0).min(700));
                let now = both(&was, log);
                if now != was { app::set_pref("fall_log", &now) }
                if best > app::pref("fall_best").parse().unwrap_or(0) { app::set_pref("fall_best", &best.to_string()); app::with(|a| a.store.borrow().peak("fell", best)) }
                if wants != "-" { join(wants == "1") }
                // Between two rounds, and the internet is there again.
                if ready == "1" { send(false) }
            }
            follow(me, name, private, 0)
        });
    });
}

/// You want to be on the leaderboard, or not any more.
pub fn join(yes: bool) {
    app::with(|a| {
        let s = a.store.borrow();
        let no = name(&s).filter(|_| yes).map(|n| n.1).unwrap_or_default();
        if no != text(&s, "fall_on") { s.set("fall_on", &no).ok(); s.set("fall_board", "").ok(); }
    });
    // Whatever went wrong before, this is new.
    REST.set(0);
}
/// The name is gone from this computer, and the leaderboard with it.
pub fn forget(s: &Store) { for k in ["fall_on", "fall_sent", "fall_board"] { s.set(k, "").ok(); } }

/// Sends your points if you want that and there are new ones, or takes you off again. `again`: also when nothing is new, to see how the others are doing.
/// Without a connection nothing happens, and the next time is soon enough: when the game sees the internet, when Aphelion starts and with a new tab.
pub fn send(again: bool) {
    if BUSY.get() || now() < REST.get() { return }
    let Some(what) = app::with(|a| {
        let s = a.store.borrow();
        let (on, mine, sent) = (on(&s), mine(&s), text(&s, "fall_sent"));
        name(&s)?;
        if on && mine["answers"] != 0 && (again || sent != mine.to_string()) {
            // From here on the server may have something, also if its answer never comes. So leaving always asks it to forget.
            s.set("fall_sent", "?").ok();
            return Some(Some(mine));
        }
        (!on && !sent.is_empty()).then_some(None)
    }) else { return };
    BUSY.set(true);
    me::board(what.clone(), move |r| {
        BUSY.set(false);
        app::with(|a| {
            let s = a.store.borrow();
            match (r, what) {
                // You may have left while this was on its way. Then the next time takes it back.
                (Ok(v), Some(mine)) => { if on(&s) { s.set("fall_sent", &mine.to_string()).ok(); s.set("fall_board", &clean(&v).to_string()).ok(); } REST.set(now() + 5) }
                (Ok(_), None) => if !on(&s) { forget(&s) },
                (Err(e), _) => REST.set(now() + if matches!(&*e, "away" | "server" | "slow" | "vault") { SOON } else { LATER }),
            }
        });
        me::fell();
    });
}
/// Only what the pages need of the server's answer, and only what can be right.
fn clean(v: &Value) -> Value {
    let n = |v: &Value| v.as_i64().unwrap_or(0).max(0);
    let top: Vec<Value> = v["top"].as_array().into_iter().flatten().filter(|t| t["name"].as_str().is_some_and(me::good)).take(10)
        .map(|t| json!({"name": t["name"], "points": n(&t["points"]), "best": n(&t["best"]), "rare": t["rare"] == true})).collect();
    json!({"place": n(&v["place"]), "of": n(&v["of"]), "points": n(&v["points"]), "best": n(&v["best"]), "at": now(), "top": top})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_question_is_forgotten() {
        assert_eq!([both("..x", ".x"), both("", "x"), both("x", ""), both("..x", "..4"), both("..4", "..x"), both("..4", "..2")], [".xx", "x", "x", "..4", "..4", "..4"]);
        assert_eq!([both("..4", "</script>"), both("..4", &"x".repeat(1001)), both("so what", "..4"), both("so what", "nothing")], ["..4", "..4", "..4", ""]);
    }
    #[test]
    fn points_are_what_the_page_says() {
        assert_eq!(sum("x.0123.45"), (315, 7, 1));
        assert_eq!(sum(""), (0, 0, 0));
        // The same numbers as in the page.
        let tiers = include_str!("pages/trivia/ask.js").split_once("const TIERS=").unwrap().1;
        let at: Vec<usize> = WORTH.iter().map(|w| tiers.find(&format!("',{w},'")).unwrap_or_else(|| panic!("{w}"))).collect();
        assert!(at.is_sorted(), "{at:?}");
    }
    #[test]
    fn the_leaderboard_is_only_for_who_said_so() {
        let s = Store::open(std::path::Path::new(":memory:")).unwrap();
        s.set("fall_log", "5x4").ok(); s.set("fall_best", "185").ok(); s.set("fall_board", r#"{"place":1}"#).ok();
        assert!(look(&s, false)["name"].is_null() && look(&s, false)["on"] == false && look(&s, false)["board"].is_null());
        s.set("me", r#"{"no":12,"name":"nova"}"#).ok();
        assert!(look(&s, false)["name"] == "nova" && look(&s, false)["on"] == false);
        s.set("fall_on", "12").ok(); s.set("fall_sent", &mine(&s).to_string()).ok();
        let l = look(&s, false);
        assert!(l["on"] == true && l["sent"] == true && l["board"]["place"] == 1);
        assert_eq!(mine(&s), json!({"points": 185, "answers": 3, "tops": 1, "best": 185}));
        // One more answer, and it isn't sent any more.
        s.set("fall_log", "5x40").ok();
        assert!(look(&s, false)["sent"] == false);
        // A private window says nothing about you, and another name never said yes.
        let q = look(&s, true);
        assert!(q["name"].is_null() && q["on"] == false && q["board"].is_null() && q["log"] == "5x40");
        s.set("me", r#"{"no":13,"name":"maja"}"#).ok();
        assert!(look(&s, false)["on"] == false);
        s.set("fall_on", "13").ok(); forget(&s);
        assert!(look(&s, false)["on"] == false && look(&s, false)["log"] == "5x40");
    }
    #[test]
    fn only_names_and_numbers_come_from_the_server() {
        let v = clean(&json!({"place": 3, "of": "many", "points": -4, "best": 85, "more": "x", "top": [{"name": "nova", "points": 85, "best": 85, "rare": true}, {"name": "<b>", "points": 1}, {"points": 2}, 7]}));
        assert_eq!((v["place"].as_i64(), v["of"].as_i64(), v["points"].as_i64()), (Some(3), Some(0), Some(0)));
        assert!(v["more"].is_null() && v["top"] == json!([{"name": "nova", "points": 85, "best": 85, "rare": true}]));
    }
}
