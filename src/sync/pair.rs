//! Connecting a phone. This computer shows a code, the phone reads it, and both show the same six numbers. What is in the code never
//! touches the server, so it can't step in between.

use super::lock::{self, Code, Key, Ring, b64, un64};
use super::wire::{News, Wire};
use super::{Keys, admit, create, join, s, socket, words};
use crate::plat;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::rc::Rc;

/// A code is good for five minutes. A little before that there is a new one.
const FRESH: f64 = 285.0;

/// `quick`: how many codes in a row were over right after they came.
struct Pair { began: std::time::Instant, quick: u32, there: Rc<dyn Fn() -> bool>, turn: u32, code: Code, wire: Option<Wire>, key: Option<Key>, sent: u32, got: u32, keys: Keys, them: Value, more: u64, step: Step, tell: Rc<dyn Fn(Value)> }
#[derive(Clone, Copy, PartialEq)]
enum Step { Code, Number, Giving, Asking, Done }
thread_local! { static P: RefCell<Option<Pair>> = const { RefCell::new(None) }; static TURN: std::cell::Cell<u32> = const { std::cell::Cell::new(0) }; }

/// The code as a picture: one shape, that a page can put anywhere.
pub fn picture(text: &str) -> String {
    use qrcodegen::{QrCode, QrCodeEcc};
    let Ok(q) = QrCode::encode_text(text, QrCodeEcc::Medium) else { return String::new() };
    let n = q.size();
    let eye = |x: i32, y: i32| (x < 7 || x >= n - 7) && y < 7 || x < 7 && y >= n - 7;
    let mut d = String::new();
    // Runs of dots become one bar with round ends, which a camera reads as well as squares.
    for y in 0..n {
        let mut x = 0;
        while x < n {
            if !q.get_module(x, y) || eye(x, y) { x += 1; continue }
            let from = x;
            while x < n && q.get_module(x, y) && !eye(x, y) { x += 1 }
            d += &format!("M{} {}h{}", f64::from(from) + 0.5, f64::from(y) + 0.5, f64::from(x - from - 1) + 0.001);
        }
    }
    let eyes: String = [(0, 0), (n - 7, 0), (0, n - 7)].iter().map(|(x, y)| format!("<rect x=\"{}\" y=\"{}\" width=\"6\" height=\"6\" rx=\"1.9\" fill=\"none\" stroke=\"currentColor\"/><rect x=\"{}\" y=\"{}\" width=\"3\" height=\"3\" rx=\".9\" fill=\"currentColor\"/>", f64::from(*x) + 0.5, f64::from(*y) + 0.5, x + 2, y + 2)).collect();
    format!("<svg viewBox=\"0 0 {n} {n}\" role=\"img\" aria-label=\"QR code\"><path d=\"{d}\" fill=\"none\" stroke=\"currentColor\" stroke-width=\".94\" stroke-linecap=\"round\"/>{eyes}</svg>")
}

/// Shows a code, and goes on from there. `tell` hears everything the page has to show, and `there` says whether it is still open.
pub fn start(tell: Rc<dyn Fn(Value)>, there: Rc<dyn Fn() -> bool>) { start_in(tell, there, 0) }
fn start_in(tell: Rc<dyn Fn(Value)>, there: Rc<dyn Fn() -> bool>, quick: u32) {
    stop(false);
    // The page can go without a word: its tab was closed, or something else is in it by now.
    if !there() { return }
    let turn = TURN.with(|t| { t.set(t.get() + 1); t.get() });
    let code = Code::new();
    tell(json!({"qr": picture(&code.text())}));
    #[cfg(feature = "drive")]
    if std::env::var_os("APHELION_SYNC").is_some() { println!("code {}", code.text()) }
    let url = socket(&format!("1/pair/{}?side=computer", lock::hex(&code.pair)));
    let keys = s(|s| s.keys.clone()).unwrap_or_else(Keys::new);
    P.with(|p| *p.borrow_mut() = Some(Pair { began: std::time::Instant::now(), quick, there, turn, code, wire: None, key: None, sent: 0, got: 0, keys, them: Value::Null, more: 0, step: Step::Code, tell }));
    let w = Wire::open(url, None, plat::road(), move |n| if with(turn, |_| ()).is_some() { hear(turn, n) });
    with(turn, |p| p.wire = Some(w));
    plat::later(FRESH, move || if let Some((t, y)) = with(turn, |p| (p.step == Step::Code).then(|| (p.tell.clone(), p.there.clone()))).flatten() { start(t, y) });
    watch(turn);
}
/// Nobody sees the code any more: then it is over, and nobody can use it either.
fn watch(turn: u32) {
    plat::later(3.0, move || {
        let Some(there) = with(turn, |p| p.there.clone()) else { return };
        if there() { return watch(turn) }
        #[cfg(feature = "drive")]
        println!("nobody looks at the code");
        stop(true)
    });
}
/// You went away, or said no.
pub fn stop(no: bool) {
    let Some(mut p) = P.with(|p| p.borrow_mut().take()) else { return };
    #[cfg(feature = "drive")]
    println!("pairing is over");
    if no && p.key.is_some() && p.step != Step::Done { send(&mut p, &json!({"do": "no"})) }
}
fn with<R>(turn: u32, f: impl FnOnce(&mut Pair) -> R) -> Option<R> { P.with(|p| p.borrow_mut().as_mut().filter(|p| p.turn == turn).map(f)) }
fn send(p: &mut Pair, v: &Value) {
    let (Some(k), Some(w)) = (&p.key, &p.wire) else { return };
    w.send(json!({"box": b64(&lock::pair_box(k, "computer", p.sent, v))}).to_string());
    p.sent += 1;
}
fn fail(turn: u32, why: &str) {
    let Some(t) = with(turn, |p| p.tell.clone()) else { return };
    // The connection hears this itself, so it goes once that is over.
    plat::later(0.0, move || if with(turn, |_| ()).is_some() { stop(true) });
    t(json!({"error": why}));
}

fn hear(turn: u32, n: News) {
    match n {
        News::Open => {}
        News::Gone(why) => match with(turn, |p| p.step) {
            None | Some(Step::Done) => {}
            // Nobody answered, or the server said no. Below 1000 it is that answer, and not the end of a connection there was.
            Some(Step::Code) if why < 1000 => fail(turn, &words(why)),
            // Nobody came, or somebody left before saying who they are: the next code. If every one is over at once, something is wrong.
            Some(Step::Code) => {
                let Some((t, y, quick)) = with(turn, |p| (p.tell.clone(), p.there.clone(), if p.began.elapsed().as_secs() < 20 { p.quick + 1 } else { 0 })) else { return };
                if quick > 3 { return fail(turn, &words(500)) }
                plat::later(f64::from(1u32 << quick), move || if with(turn, |_| ()).is_some() { start_in(t, y, quick) })
            }
            Some(_) => fail(turn, "The connection to your phone was lost. Try again with a new code."),
        },
        News::Text(t) => {
            let v: Value = serde_json::from_str(&t).unwrap_or(Value::Null);
            let Some((key, got)) = with(turn, |p| { if p.key.is_none() { p.key = v["p"].as_str().and_then(un64).and_then(|k| p.code.key(&k)) } p.key.zip(Some(p.got)) }).flatten() else { return fail(turn, "That code was read by something Aphelion doesn’t know. Try again.") };
            // What doesn't open didn't come from who read the code.
            let Some(w) = v["box"].as_str().and_then(un64).and_then(|b| lock::pair_open(&key, "phone", got, &b)) else { return fail(turn, "Something got in between. Try again with a new code.") };
            with(turn, |p| p.got += 1);
            said(turn, &key, w)
        }
    }
}
fn said(turn: u32, key: &Key, w: Value) {
    let step = with(turn, |p| p.step);
    match (w["do"].as_str().unwrap_or(""), step) {
        ("no", _) => fail(turn, "Your phone said no."),
        ("hello", Some(Step::Code)) => {
            let d = &w["device"];
            let good = |k: &str, n: usize| d[k].as_str().is_some_and(|s| s.len() == n);
            if !good("id", 16) || !good("token", 64) || d["pub"].as_str().and_then(un64).is_none_or(|p| p.len() != 32) { return fail(turn, "Your phone has another version of Aphelion. Update both and try again.") }
            let n = s(|s| s.keys.as_ref().map_or(0, |_| s.devices.len().max(1)));
            let name: String = d["name"].as_str().unwrap_or("Your phone").chars().filter(|c| !c.is_control()).take(40).collect();
            let mut them = d.clone();
            them["name"] = json!(name);
            if them["kind"] != "computer" { them["kind"] = json!("phone") }
            let t = with(turn, |p| {
                (p.them, p.more, p.step) = (them, w["n"].as_u64().unwrap_or(0), Step::Number);
                let mut me = p.keys.card();
                me["token"] = json!(lock::token_hash(&p.keys.token));
                send(p, &json!({"do": "who", "n": n, "device": me}));
                p.tell.clone()
            });
            let d = lock::number(key);
            if let Some(t) = t { t(json!({"digits": format!("{} {}", &d[..3], &d[3..]), "name": name})) }
        }
        ("join", Some(Step::Asking)) => {
            let Some((ring, keys)) = Ring::from(&w["ring"]).zip(with(turn, |p| p.keys.clone())) else { return fail(turn, "Your phone has another version of Aphelion. Update both and try again.") };
            // A new device for a new space: the old one is known in the old one.
            if !join(keys, ring) { return fail(turn, "This computer’s vault for passwords didn’t take the key.") }
            with(turn, |p| send(p, &json!({"do": "done"})));
            finish(turn)
        }
        ("done", Some(Step::Giving)) => finish(turn),
        _ => fail(turn, "Something went wrong. Try again with a new code."),
    }
}
/// You pressed Connect: the numbers are the same.
pub fn yes() {
    let Some((turn, more, them, step)) = P.with(|p| p.borrow().as_ref().map(|p| (p.turn, p.more, p.them.clone(), p.step))) else { return };
    if step != Step::Number { return }
    let n = s(|s| s.keys.as_ref().map_or(0, |_| s.devices.len().max(1))) as u64;
    // Who has more devices gives its space to the other one.
    if more > n { with(turn, |p| { p.step = Step::Asking; send(p, &json!({"do": "give"})) }); return }
    with(turn, |p| p.step = Step::Giving);
    let give = move |r: Result<(), String>| {
        if let Err(e) = r { return fail(turn, &e) }
        let again = them.clone();
        admit(again, move |r| {
            if let Err(e) = r { return fail(turn, &e) }
            let Some(ring) = s(|s| s.keys.as_ref().map(|k| k.ring.clone())) else { return fail(turn, &words(500)) };
            with(turn, |p| send(p, &json!({"do": "join", "ring": ring.json(), "epoch": ring.epoch()})));
        })
    };
    if n == 0 { create(give) } else { give(Ok(())) }
}
fn finish(turn: u32) {
    let Some(t) = with(turn, |p| { p.step = Step::Done; p.tell.clone() }) else { return };
    t(json!({"done": true}));
    plat::later(1.0, move || if with(turn, |_| ()).is_some() { stop(false) });
    super::nudge();
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_code_is_a_picture() {
        let p = super::picture(&super::Code::new().text());
        assert!(p.starts_with("<svg viewBox=\"0 0 45 45\"") || p.starts_with("<svg viewBox=\"0 0 49 49\""), "{}", &p[..60]);
        assert!(!p.contains('\'') && p.len() < 30_000);
    }
}
