//! What a file looks like in the lists of downloads: a small picture of what is in it, or a sheet in the color of its kind that fills up
//! while the file arrives.

use crate::plat::{self, Icon};
use crate::ui::{Op, Paint, R, Rgb, State, Weight, r, white};
use std::cell::RefCell;
use std::collections::HashMap;
use std::time::SystemTime;

/// How large the small pictures are made, for every screen.
pub const SIDE: u32 = 96;
/// Larger files are left alone: making them small would take too long.
const MOST: u64 = 60_000_000;

/// The color of its kind. The same ones as in list.html.
pub fn hue(name: &str) -> Rgb {
    match crate::ui::file_kind(name) {
        "Archive" => (0.95, 0.70, 0.33),
        "App" => (0.55, 0.60, 1.00),
        "Picture" => (0.36, 0.80, 0.66),
        "Video" => (0.93, 0.45, 0.62),
        "Sound" => (0.78, 0.55, 0.98),
        "PDF" => (0.96, 0.43, 0.40),
        "Document" => (0.38, 0.67, 1.00),
        _ => (0.60, 0.63, 0.69),
    }
}
fn is_picture(name: &str) -> bool { crate::ui::file_kind(name) == "Picture" && !name.to_lowercase().ends_with(".svg") }

type Key = (String, Option<SystemTime>);
/// The picture of a file: on its way, not possible, or there.
enum Made { Coming, Never, There(Icon, Vec<u8>) }
thread_local! {
    static MADE: RefCell<HashMap<Key, Made>> = RefCell::default();
    static ASKED: RefCell<Vec<(Key, Box<dyn FnOnce(&[u8])>)>> = RefCell::default();
}
fn key(path: &str) -> Option<Key> {
    let m = std::fs::metadata(path).ok().filter(|m| m.is_file() && m.len() <= MOST && m.len() > 0)?;
    is_picture(path).then(|| (path.to_string(), m.modified().ok()))
}
/// A small square picture of a file, as soon as there is one. It is made on the side, and the lists are drawn again when it is there.
pub fn small(path: &str) -> Option<Icon> {
    let k = key(path)?;
    if let Some(is) = MADE.with(|m| m.borrow().get(&k).map(|i| if let Made::There(i, _) = i { Some(i.clone()) } else { None })) { return is }
    make(k);
    None
}
/// The same for a page: its points, red, green, blue and how solid, row by row.
pub fn points(path: &str, then: impl FnOnce(&[u8]) + 'static) {
    let Some(k) = key(path) else { return };
    let there = MADE.with(|m| m.borrow().get(&k).map(|i| match i { Made::There(_, p) => Ok(p.clone()), Made::Coming => Err(true), Made::Never => Err(false) }));
    match there {
        Some(Ok(p)) => then(&p),
        Some(Err(true)) => ASKED.with(|a| a.borrow_mut().push((k, Box::new(then)))),
        // Nobody waits for one that can't be made.
        Some(Err(false)) => {}
        None => { ASKED.with(|a| a.borrow_mut().push((k.clone(), Box::new(then)))); make(k) }
    }
}
fn make(k: Key) {
    MADE.with(|m| { let mut m = m.borrow_mut(); if m.len() > 300 { m.clear() } m.insert(k.clone(), Made::Coming); });
    std::thread::spawn(move || {
        let made = plat::small_picture(&k.0, SIDE);
        plat::on_main(move || {
            let ask: Vec<(Key, Box<dyn FnOnce(&[u8])>)> = ASKED.with(|a| { let mut a = a.borrow_mut(); let (mine, rest) = a.drain(..).partition(|x| x.0 == k); *a = rest; mine });
            let Some(p) = made.filter(|p| p.len() == (SIDE * SIDE * 4) as usize) else { MADE.with(|m| m.borrow_mut().insert(k, Made::Never)); return };
            for (_, f) in ask { f(&p) }
            let is = Icon::points(&p, SIDE).map_or(Made::Never, |i| Made::There(i, p));
            MADE.with(|m| m.borrow_mut().insert(k, is));
            crate::app::shelves_changed();
        });
    });
}

/// A sheet with one corner folded, `k` times its size around its middle.
fn sheet(at: R, k: f64) -> [Vec<Op>; 2] {
    let at = at.mid(at.w * k, at.h * k);
    let (q, f) = (at.w * 0.14, at.w * 0.34);
    let (x, y, e, b) = (at.x, at.y, at.x + at.w, at.y + at.h);
    // How far the handles of a quarter circle stand out.
    let c = q * 0.45;
    let mut out = vec![Op::Move(x + q, y), Op::Line(e - f, y), Op::Line(e, y + f), Op::Line(e, b - q), Op::Curve([e, b - c, e - c, b, e - q, b]), Op::Line(x + q, b), Op::Curve([x + c, b, x, b - c, x, b - q]), Op::Line(x, y + q), Op::Curve([x, y + c, x + c, y, x + q, y]), Op::Close];
    let fold = vec![Op::Move(e - f, y), Op::Line(e - f, y + f - q * 0.7), Op::Curve([e - f, y + f - q * 0.3, e - f + q * 0.3, y + f, e - f + q * 0.7, y + f]), Op::Line(e, y + f), Op::Close];
    out.shrink_to_fit();
    [out, fold]
}
/// One file. `full`: how much of it is there, `pop`: 1 at the moment it is complete, and then on its way to 0.
pub fn draw(p: &dyn Paint, at: R, name: &str, state: State, full: f64, pop: f64, small: Option<&Icon>) {
    let grow = 1.0 + 0.16 * (pop * std::f64::consts::PI).sin().max(0.0) * pop;
    if let Some(i) = small.filter(|_| state == State::Done) {
        let q = at.mid(at.h * grow, at.h * grow);
        p.picture(i, q, 7.0);
        p.line(q.inset(0.5), 6.5, 1.0, white(0.1));
        if pop > 0.0 { p.fill(q, 7.0, white(0.55 * pop)) }
        return;
    }
    let h = hue(name);
    let c = |a: f64| (h.0, h.1, h.2, a);
    let at = at.mid(at.h * 0.8, at.h);
    let [body, fold] = sheet(at, grow);
    let live = !matches!(state, State::Gone | State::Stopped | State::Failed);
    let ext: String = name.rsplit_once('.').map(|e| e.1.to_uppercase()).filter(|e| !e.is_empty() && e.len() < 5 && e.is_ascii()).unwrap_or_default();
    if state == State::Running {
        p.shape(&body, None, white(0.09));
        // It fills up from below.
        let edge = at.y + at.h * (1.0 - full.clamp(0.0, 1.0));
        p.clip(r(at.x - 4.0, edge, at.w + 8.0, at.y + at.h - edge + 4.0));
        p.shape(&body, None, c(0.92));
        p.unclip();
        p.shape(&fold, None, white(0.22));
        return;
    }
    p.shape(&body, None, if live { c(0.92) } else { white(0.09) });
    p.shape(&fold, None, if live { white(0.42) } else { white(0.12) });
    if !ext.is_empty() {
        let size = if ext.len() > 3 { 8.0 } else { 9.5 };
        p.text(&ext, r(at.x - 4.0, at.y + at.h * 0.46, at.w + 8.0, at.h * 0.5), size, Weight::Semibold, if live { (0.03, 0.035, 0.04, 0.82) } else { white(0.4) }, crate::ui::Align::Center);
    }
    if pop > 0.0 { p.shape(&body, None, white(0.6 * pop)) }
}
