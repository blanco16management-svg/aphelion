//! How Aphelion looks: the bar, suggestions, corner notes and the little player. Both the Mac and the
//! Windows version draw exactly this; each only supplies the brush.
use crate::net::Party;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::time::Instant;

pub const ROW1: f64 = 40.0;
pub const BAR: f64 = 78.0;
pub const PICK: f64 = 34.0;
/// Pages lie inside the window: this much of it shows around them, and corners this round.
pub const FRAME: f64 = 8.0;
pub const ROUND: f64 = 8.0;

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct R { pub x: f64, pub y: f64, pub w: f64, pub h: f64 }
pub fn r(x: f64, y: f64, w: f64, h: f64) -> R {
    R { x, y, w: w.max(0.0), h: h.max(0.0) }
}
impl R {
    pub fn has(&self, x: f64, y: f64) -> bool { x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h }
    pub fn inset(&self, d: f64) -> R { r(self.x + d, self.y + d, self.w - 2.0 * d, self.h - 2.0 * d) }
    /// The part of it inside another.
    fn cut(&self, o: &R) -> R {
        let (a, b) = (self.x.max(o.x), (self.x + self.w).min(o.x + o.w));
        r(a.min(o.x + o.w), self.y, b - a, self.h)
    }
    fn mid(&self, w: f64, h: f64) -> R { r(self.x + (self.w - w) / 2.0, self.y + (self.h - h) / 2.0, w, h) }
}
pub type Rgb = (f64, f64, f64);
/// Red, green, blue, opacity.
pub type C = (f64, f64, f64, f64);
pub fn white(a: f64) -> C { (1.0, 1.0, 1.0, a) }
pub fn tone(c: Rgb, a: f64) -> C { (c.0, c.1, c.2, a) }
/// Near-black, and three strengths of text on it. Color is only for what has a state.
pub const NIGHT: C = (0.031, 0.035, 0.039, 1.0);
pub const PANEL: C = (0.09, 0.094, 0.102, 1.0);
pub const INK: C = (0.969, 0.973, 0.973, 1.0);
const SOFT: C = (0.816, 0.839, 0.878, 1.0);
pub const GREY: C = (0.541, 0.561, 0.596, 1.0);
const FAINT: C = (0.541, 0.561, 0.596, 0.38);

#[derive(Clone, Copy, PartialEq)]
pub enum Align { Left, Center, Right }
#[derive(Clone, Copy, PartialEq)]
pub enum Weight { Regular, Medium, Semibold }
use Align::*;
use Weight::*;

pub trait Paint {
    fn fill(&self, at: R, radius: f64, c: C);
    fn line(&self, at: R, radius: f64, width: f64, c: C);
    /// One line, cut with "…", centered in height.
    fn text(&self, s: &str, at: R, size: f64, w: Weight, c: C, a: Align);
    fn width(&self, s: &str, size: f64, w: Weight) -> f64;
    /// From one color to another, downwards or from left to right.
    fn fade(&self, at: R, from: C, to: C, across: bool);
    /// Only paints inside this until `unclip`.
    fn clip(&self, at: R);
    fn unclip(&self);
    /// How see-through all that follows is, until the next call.
    fn dim(&self, a: f64);
    fn shape(&self, ops: &[Op], stroke: Option<f64>, c: C);
    fn picture(&self, img: &crate::plat::Icon, at: R, radius: f64);

    /// Light around a point, brightest in the middle.
    fn glow(&self, x: f64, y: f64, size: f64, c: C) { for k in [1.0, 0.8, 0.62, 0.46, 0.32, 0.2] { self.fill(r(x - size * k, y - size * k, size * k * 2.0, size * k * 2.0), size * k, (c.0, c.1, c.2, c.3 * 0.2)) } }

    /// One of Aphelion's own icons, `size` points wide.
    fn sign(&self, name: &str, at: R, size: f64, c: C) {
        let k = size / 20.0;
        let (x, y) = (at.x + (at.w - size) / 2.0, at.y + (at.h - size) / 2.0);
        for (filled, ops) in crate::icons::get(name) {
            let ops: Vec<Op> = ops.into_iter().map(|o| o.map(|a, b| (x + a * k, y + b * k))).collect();
            self.shape(&ops, if filled { None } else { Some(if matches!(name, "minimize" | "maximize" | "restore") { 1.0 } else { crate::icons::LINE * k.max(0.72) }) }, c);
        }
    }
    fn letter(&self, name: &str, at: R) {
        self.fill(at, 4.0, white(0.12));
        let l: String = name.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().collect()).unwrap_or_default();
        self.text(&l, at, at.h * 0.62, Medium, SOFT, Center);
    }
}

// ── type ──

/// Inter: its text cut for small sizes, its display cut for headings, the same on every system.
pub const FONT: &[u8] = include_bytes!("../fonts/InterVariable.ttf");
/// Where the text cut ends and the display cut begins, in points.
pub fn optical(size: f64) -> f64 { size.clamp(14.0, 32.0) }
impl Weight {
    pub fn number(self) -> f64 { match self { Weight::Regular => 400.0, Weight::Medium => 510.0, Weight::Semibold => 590.0 } }
}

// ── icons ──

#[derive(Clone, Copy, Debug)]
pub enum Op { Move(f64, f64), Line(f64, f64), Curve([f64; 6]), Close }
impl Op {
    fn map(self, f: impl Fn(f64, f64) -> (f64, f64)) -> Op {
        match self {
            Op::Move(x, y) => { let p = f(x, y); Op::Move(p.0, p.1) }
            Op::Line(x, y) => { let p = f(x, y); Op::Line(p.0, p.1) }
            Op::Curve(c) => { let (a, b, d) = (f(c[0], c[1]), f(c[2], c[3]), f(c[4], c[5])); Op::Curve([a.0, a.1, b.0, b.1, d.0, d.1]) }
            Op::Close => Op::Close,
        }
    }
}

// ── the window ──

/// Behind everything: near-black, with a hint of the site's own color from the top. The bar and the
/// area under it are two views, so `top` says how far down the window this one begins.
pub fn backdrop(p: &dyn Paint, w: f64, h: f64, top: f64, look: &Backdrop) {
    const FAR: f64 = 260.0;
    p.fill(r(0.0, 0.0, w, h), 0.0, NIGHT);
    let Some(c) = look.tint.filter(|_| !look.private) else { return };
    // Bright colors are toned down, or a white site would wash out the tabs.
    let most = 0.2 - 0.13 * (0.3 * c.0 + 0.59 * c.1 + 0.11 * c.2);
    let end = (FAR - top).min(h);
    if end > 0.0 { p.fade(r(0.0, 0.0, w, end), tone(c, most * (1.0 - top / FAR)), tone(c, most * (1.0 - (top + end) / FAR)), false) }
}
#[derive(Clone, Copy, PartialEq, Default)]
pub struct Backdrop { pub private: bool, pub accent: Rgb, pub tint: Option<Rgb> }

/// The area pages lie in, with a ring around the active half of a split.
pub fn bed(p: &dyn Paint, w: f64, h: f64, look: &Backdrop, cards: &[(R, bool)]) {
    backdrop(p, w, h, BAR, look);
    for (c, _) in cards.iter().filter(|c| c.1) { p.line(c.inset(-1.5), ROUND + 1.5, 1.5, tone(look.accent, 1.0)) }
}

// ── the bar ──

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Hit {
    Tab(u32), Close(u32), Sound(u32), Group(String), New, Tabs,
    Back, Forward, Reload, Star, Split, Shield, Login, Reader, Pop, Address, Music, Downloads, Vpn, Kit, Menu,
    Minimize, Maximize, Exit,
}

#[derive(Clone)]
pub struct TabLook {
    pub id: u32,
    pub name: String,
    pub group: Option<String>,
    pub icon: Option<crate::plat::Icon>,
    pub home: bool,
    pub asleep: bool,
    pub loud: bool,
    pub muted: bool,
    pub pinned: bool,
    /// The color of its profile. None in Everyday.
    pub profile: Option<Rgb>,
}

#[derive(Default)]
pub struct BarLook {
    /// Nothing but the window's own buttons: the page takes the whole window.
    pub alone: bool,
    pub tabs: Vec<TabLook>,
    pub active: u32,
    /// The group that is open.
    pub open: Option<String>,
    pub half: Option<u32>,
    pub back_drop: Backdrop,
    pub private: bool,
    pub accent: Rgb,
    /// Room for the Mac's window buttons, or for Windows' own on the right.
    pub start: f64,
    pub caption: bool,
    pub zoomed: bool,
    pub back: bool,
    pub forward: bool,
    pub loading: bool,
    pub progress: f64,
    /// Whether a line of light shows that. You may turn it off.
    pub light: bool,
    pub web: bool,
    /// Nothing is open yet, so the field invites you to type.
    pub empty: bool,
    pub insecure: bool,
    pub starred: bool,
    pub open_shield: bool,
    pub login: bool,
    /// The page has an article to read; true while it is shown that way.
    pub reader: Option<bool>,
    /// The page has a video that can pop out.
    pub video: bool,
    pub typing: bool,
    /// The address field is searching open tabs.
    pub listing: bool,
    /// The address is an island: only as wide as what is in it, until you come near. Otherwise it always takes all its room.
    pub compact: bool,
    /// What it says while you don't type.
    pub words: String,
    /// What hangs from it is open, so it stays wide.
    pub held: bool,
    /// How wide it is at this moment, and how near you are, 0 to 1. Both come from `Motion`.
    pub isle: f64,
    pub near: f64,
    /// What the address field says about Tor, when it says anything.
    pub tor: Option<&'static str>,
    /// Whether the VPN is on, when there is one and it isn't off.
    pub vpn: Option<bool>,
    pub music: Option<bool>,
    /// Running downloads, 0 to 1; 2 when something finished, 3 once you have seen it.
    pub download: Option<f64>,
    /// One of the extensions is doing something in this tab.
    pub kit: bool,
    /// A new version waits for a restart.
    pub update: bool,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
enum Slot { Tab(u32), Group(String), New }
/// How the tabs are moving right now. The bar is drawn from scratch every time; this is what it remembers.
#[derive(Default)]
pub struct Motion {
    /// How far the tabs are scrolled, and how far they can be.
    pub scroll: Cell<f64>,
    pub most: Cell<f64>,
    /// Bring the active tab into view. Also when the window has another width than `full`.
    pub reveal: Cell<bool>,
    full: Cell<f64>,
    /// Tabs keep this width while the mouse is still up there closing them.
    pub hold: Cell<Option<f64>>,
    pub width: Cell<f64>,
    /// A tab being dragged, and where its left edge is.
    pub drag: Cell<Option<(u32, f64)>>,
    /// Just let go of. It stays on top until it lies in its place.
    pub landing: Cell<Option<u32>>,
    /// Jump instead of glide.
    pub still: Cell<bool>,
    at: Cell<f64>,
    seen: RefCell<HashMap<Slot, Card>>,
    /// How many tabs each group had, how many it has, and how far the number has turned.
    count: RefCell<HashMap<String, (usize, usize, f64)>>,
    /// What was in the row the last time, in order. Whatever left since then folds up in its old place.
    order: RefCell<Vec<(Slot, Option<TabLook>)>>,
    /// How far each tab is on its way to being the active one, and each group to being open.
    front: RefCell<HashMap<Slot, f64>>,
    /// The island: how wide it is and how fast that changes, and how near the mouse is.
    wide: Cell<(f64, f64)>,
    near: Cell<f64>,
    /// The line of light around it while a page loads.
    run: Cell<Run>,
    last: Cell<Option<Instant>>,
    /// Something hasn't arrived yet: draw again soon.
    pub moving: Cell<bool>,
    /// Nothing moves but the light, and it stays in here. The rest of the bar needn't be drawn again.
    pub lamp: Cell<Option<R>>,
    /// The button that is held down, and one whose keyboard shortcut was just used.
    pub down: RefCell<Option<Hit>>,
    pub tapped: RefCell<Option<Hit>>,
    /// How lit each button is right now.
    lit: RefCell<HashMap<Hit, f64>>,
    dt: Cell<f64>,
}
/// A line of light that runs around the address while a page loads. It closes when the page is there, flashes and goes out.
#[derive(Clone, Copy, Default)]
struct Run { tab: u32, /// How far it has come, 0 to 1. 0: there is none.
    part: f64, /// Since the page began, and since the line closed.
    since: f64, over: Option<f64>, flash: f64 }
/// Where a tab is in the row, how wide, how fast both change, and how long it still waits before it sets off.
#[derive(Clone, Copy, Default)]
struct Card { x: f64, w: f64, vx: f64, vw: f64, wait: f64, to: f64 }
/// A spring that never swings past its goal: it leaves softly and lands softly.
fn spring(x: &mut f64, v: &mut f64, to: f64, speed: f64, dt: f64) {
    let (d, e) = (*x - to, (-speed * dt).exp());
    let t = (*v + speed * d) * dt;
    *x = to + (d + t) * e;
    *v = (*v - speed * t) * e;
}
/// One that does, a little, like the island on an iPhone.
fn bounce(x: &mut f64, v: &mut f64, to: f64, dt: f64) {
    let mut left = dt;
    while left > 0.0 { let h = left.min(0.004); *v += ((to - *x) * 420.0 - *v * 31.0) * h; *x += *v * h; left -= h }
}
/// Leaves softly and lands softly, from 0 to 1.
fn soft(k: f64) -> f64 { let k = k.clamp(0.0, 1.0); k * k * (3.0 - 2.0 * k) }
impl Motion {
    /// What `BarLook` needs to know about the island before it is drawn.
    pub fn island(&self) -> (f64, f64) { (self.wide.get().0, self.near.get()) }
    pub fn slide(&self, by: f64) {
        let to = (self.scroll.get() + by).clamp(0.0, self.most.get());
        self.scroll.set(to);
        self.at.set(to);
    }
    fn begin(&self) -> f64 {
        let now = Instant::now();
        let dt = self.last.replace(Some(now)).map_or(1.0, |t| (now - t).as_secs_f64());
        let was = self.moving.replace(false);
        self.dt.set((if was { dt } else { 1.0 / 60.0 }).min(0.05));
        if self.still.get() { 1.0 } else { 1.0 - (-self.dt.get() * 24.0).exp() }
    }
    /// How lit a button is: up to 1 under the mouse, brighter while it is pressed. It lights up fast and goes out a little slower.
    fn lit(&self, h: &Hit, over: Option<&Hit>) -> f64 {
        let held = self.down.borrow().is_some();
        let to = if self.tapped.borrow().as_ref() == Some(h) || self.down.borrow().as_ref() == Some(h) && over == Some(h) { PRESSED } else if over == Some(h) && (!held || self.drag.get().is_some()) { 1.0 } else { 0.0 };
        let up = to > self.lit.borrow().get(h).copied().unwrap_or(0.0);
        self.ease(&self.lit, h, to, 0.0, if up { 45.0 } else { 18.0 })
    }
    /// Moves one of several values towards 0 or 1. `new`: where it starts when it wasn't there before.
    fn ease<K: Clone + Eq + std::hash::Hash>(&self, all: &RefCell<HashMap<K, f64>>, key: &K, to: f64, new: f64, speed: f64) -> f64 {
        let mut all = all.borrow_mut();
        let was = all.get(key).copied().unwrap_or(new);
        let mut v = if self.still.get() { to } else { was + (to - was) * (1.0 - (-self.dt.get() * speed).exp()) };
        if (v - to).abs() < 0.02 { v = to } else { self.moving.set(true) }
        if v == 0.0 { all.remove(key); } else { all.insert(key.clone(), v); }
        v
    }
    /// How far the line of light has come, how bright it is, and how much of its flash is left. It never runs backwards.
    /// `slow`: a page of Aphelion's own, which is there at once. Only one that takes its time gets a line.
    fn loading(&self, id: u32, on: bool, to: f64, slow: bool) -> (f64, f64, f64) {
        let mut s = self.run.get();
        let dt = self.dt.get();
        if self.still.get() {
            // No running about: just how far it is.
            self.run.set(Run { tab: id, ..Default::default() });
            return if on { (to.max(0.06), 1.0, 0.0) } else { (0.0, 0.0, 0.0) };
        }
        // Another tab: its line is where that page is.
        if s.tab != id { s = Run { tab: id, part: if on { to.max(0.06) } else { 0.0 }, since: 1.0, ..Default::default() } }
        if on {
            if s.over.is_some() || s.part == 0.0 && s.since >= 1.0 { s = Run { tab: id, ..Default::default() } }
            s.since += dt;
            if !slow || s.since > 0.16 { s.part += (to.max(0.06) - s.part).max(0.0) * (1.0 - (-dt * 5.0).exp()) + dt * 0.012 * (1.0 - s.part) }
            // A page that never ends has a line that stands still. Nothing has to be drawn for that.
            if s.since < 20.0 { self.moving.set(true) }
        } else if s.part > 0.0 {
            match s.over {
                None => {
                    s.part += (1.0 - s.part) * (1.0 - (-dt * 16.0).exp()) + dt * 0.4;
                    if s.part >= 0.997 { (s.part, s.over, s.flash) = (1.0, Some(0.0), 1.0) }
                }
                Some(t) => { s.over = Some(t + dt); s.flash *= (-dt * 6.0).exp(); if t > 0.5 { s = Run { tab: id, ..Default::default() } } }
            }
            self.moving.set(true);
        } else { s = Run { tab: id, since: 1.0, ..Default::default() } }
        self.run.set(s);
        (s.part, 1.0 - soft((s.over.unwrap_or(0.0) - 0.1) / 0.4), s.flash)
    }
    /// The island on its way to `to` points wide, and its buttons coming out when you are near. `room`: how much of the room
    /// for those there is at some width, 0 to 1. They never come sooner than that, so nothing covers the words.
    fn morph(&self, to: f64, near: bool, room: impl Fn(f64) -> f64) -> (f64, f64) {
        let (mut x, mut v) = self.wide.get();
        if x <= 0.0 || self.still.get() { (x, v) = (to, 0.0) } else { bounce(&mut x, &mut v, to, self.dt.get()) }
        if (x - to).abs() < 0.3 && v.abs() < 6.0 { (x, v) = (to, 0.0) } else { self.moving.set(true) }
        self.wide.set((x, v));
        let (n, to) = (self.near.get(), near as u8 as f64);
        let mut n = if self.still.get() { to } else { n + (to - n) * (1.0 - (-self.dt.get() * 20.0).exp()) };
        n = n.min(room(x));
        if (n - to).abs() < 0.02 { n = to } else { self.moving.set(true) }
        self.near.set(n);
        (x, n)
    }
    /// The number of a group turns over when it changes: what it was, and how far it has come.
    fn turned(&self, g: &str, n: usize, first: bool) -> (usize, f64) {
        let mut all = self.count.borrow_mut();
        let c = all.entry(g.into()).or_insert(if first || self.still.get() { (n, n, 1.0) } else { (0, n, 0.0) });
        if c.1 != n { *c = (c.1, n, 0.0) }
        if c.2 < 1.0 { c.2 = if self.still.get() { 1.0 } else { c.2 + (1.0 - c.2) * (1.0 - (-self.dt.get() * 11.0).exp()) }; if c.2 > 0.985 { c.2 = 1.0 } else { self.moving.set(true) } }
        (c.0, c.2)
    }
    fn go(&self, from: f64, to: f64, k: f64) -> f64 {
        let v = from + (to - from) * k;
        if (v - to).abs() < 0.4 { to } else { self.moving.set(true); v }
    }
}

/// How much brighter a pressed button is than one that is only pointed at.
const PRESSED: f64 = 1.7;
/// From one color to another.
fn blend(a: C, b: C, k: f64) -> C { let (k, q) = (k.clamp(0.0, 1.0), |a: f64, b: f64, k: f64| a + (b - a) * k); (q(a.0, b.0, k), q(a.1, b.1, k), q(a.2, b.2, k), q(a.3, b.3, k)) }

pub const BLUE: Rgb = (0.039, 0.518, 1.0);
pub const ACCENTS: [(&str, Rgb); 6] = [("Blue", BLUE), ("Violet", (0.545, 0.42, 1.0)), ("Pink", (1.0, 0.27, 0.52)), ("Orange", (1.0, 0.5, 0.13)), ("Green", (0.17, 0.76, 0.42)), ("Silver", (0.56, 0.6, 0.67))];
pub fn accent(name: &str) -> Rgb {
    ACCENTS.iter().find(|a| a.0 == name).map_or(BLUE, |a| a.1)
}
pub fn group_color(name: &str) -> Rgb {
    const C: [Rgb; 8] = [(1.0, 0.35, 0.52), (0.35, 0.68, 1.0), (0.45, 0.83, 0.5), (1.0, 0.67, 0.27), (0.7, 0.53, 1.0), (0.27, 0.82, 0.83), (1.0, 0.86, 0.36), (1.0, 0.48, 0.35)];
    let known = ["Music", "Code", "School", "Shopping", "AI", "Social", "Money", "Watch"];
    C[known.iter().position(|k| *k == name).unwrap_or_else(|| name.bytes().map(usize::from).sum::<usize>() % C.len())]
}

const TOOL: f64 = 32.0;
const ROW2: f64 = ROW1 + 1.0;
/// Where the address is right now. Matches `bar`.
pub fn address_box(l: &BarLook, full: f64) -> R { let m = address_most(l, full); if l.compact && l.isle > 0.0 { m.mid(l.isle.min(m.w), m.h) } else { m } }
/// All the room it can take, in the middle of the window when there is enough for that.
pub fn address_most(l: &BarLook, full: f64) -> R {
    let tools = 3.0 + [l.music.is_some(), l.download.is_some(), l.vpn.is_some()].iter().filter(|b| **b).count() as f64;
    let (left, right) = (10.0 + TOOL * 3.0 + 8.0, full - 10.0 - TOOL * tools - 8.0);
    let half = (full / 2.0 - left).min(right - full / 2.0).min(330.0);
    if half < 210.0 { r(left, ROW2, right - left, 32.0) } else { r(full / 2.0 - half, ROW2, half * 2.0, 32.0) }
}
/// How many buttons the address has at its right end. The star of an island comes out when you are near.
fn keys(l: &BarLook, near: f64) -> f64 { if l.web { star(l, near) + [l.reader.is_some(), l.video, l.login].iter().filter(|b| **b).count() as f64 } else { 0.0 } }
fn star(l: &BarLook, near: f64) -> f64 { if l.private { 0.0 } else if l.compact && !l.starred { near } else { 1.0 } }
/// Room for what it says about Tor, and the words, unless they would leave nothing for the address.
const TOR: f64 = 146.0;
fn on_tor(l: &BarLook, full: f64) -> Option<&'static str> { l.tor.filter(|_| address_most(l, full).w - 50.0 - 29.0 * keys(l, 1.0) - TOR > 90.0) }
/// What there is beside its words, left and right.
fn sides(l: &BarLook, full: f64, near: f64) -> (f64, f64) { (if l.insecure { 116.0 } else { 38.0 }, (if l.compact && l.web { 16.0 } else { 12.0 }) + 29.0 * keys(l, near) + if on_tor(l, full).is_some() { TOR } else { 0.0 }) }
pub const INVITE: &str = "Search or type a site";
/// How wide the island wants to be.
fn isle(p: &dyn Paint, l: &BarLook, full: f64, near: bool) -> f64 {
    let most = address_most(l, full).w;
    if l.typing || !l.compact { return most }
    let (a, b) = sides(l, full, near as u8 as f64);
    let words = p.width(if l.words.is_empty() { INVITE } else { &l.words }, 13.0, Regular) + 2.0;
    (a + words + b + if near { 16.0 } else { 0.0 } + if l.loading { 8.0 } else { 0.0 }).clamp((if l.empty { 264.0_f64 } else { 184.0 } + if near { 20.0 } else { 0.0 }).min(most), most)
}
/// The words of an island, in its middle. They keep their size while it moves, and only show as far as it goes.
#[cfg(windows)]
pub fn address_words(p: &dyn Paint, l: &BarLook, full: f64) {
    let (a, at) = (address_box(l, full), address_text(l, full));
    let (words, c) = if l.words.is_empty() { (INVITE, GREY) } else { (&*l.words, INK) };
    if !l.compact { return p.text(words, at, 13.0, Regular, c, Left) }
    let need = p.width(words, 13.0, Regular) + 2.0;
    let (left, right) = sides(l, full, l.near);
    let wide = if need + left + right <= address_most(l, full).w { need } else { at.w };
    let x = (a.x + (a.w - wide) / 2.0).min(at.x + at.w - wide).max(at.x);
    p.clip(r(at.x, a.y, at.w.max(0.0), a.h));
    p.text(words, r(x, a.y, wide, a.h), 13.0, Regular, c, Left);
    p.unclip();
}
/// Where its text goes, clear of the buttons on both sides. It starts in the same place when you type.
pub fn address_text(l: &BarLook, full: f64) -> R {
    let a = address_box(l, full);
    if l.typing { return r(a.x + 38.0, a.y, a.w - 54.0, a.h) }
    let (left, right) = sides(l, full, l.near);
    r(a.x + left, a.y, a.w - left - right, a.h)
}

// The edge of a capsule, clockwise from the middle of its top. 0 is where it begins, 1 where it is back.
fn rim_parts(b: &R) -> [f64; 5] { let (q, s) = (b.h / 2.0, b.w - b.h); [s / 2.0, std::f64::consts::PI * q, s, std::f64::consts::PI * q, s / 2.0] }
fn rim_at(b: &R, t: f64) -> (f64, f64) {
    let parts = rim_parts(b);
    let (q, mut d) = (b.h / 2.0, t.clamp(0.0, 1.0) * parts.iter().sum::<f64>());
    let mid = b.x + b.w / 2.0;
    let turn = |x: f64, from: f64, d: f64| { let k = from + d / q; (x + q * k.cos(), b.y + q + q * k.sin()) };
    let up = std::f64::consts::FRAC_PI_2;
    for (i, len) in parts.iter().enumerate() {
        if d > *len && i < 4 { d -= len; continue }
        return match i { 0 => (mid + d, b.y), 1 => turn(b.x + b.w - q, -up, d), 2 => (b.x + b.w - q - d, b.y + b.h), 3 => turn(b.x + q, up, d), _ => (b.x + q + d, b.y) };
    }
    (mid, b.y)
}
fn rim(b: &R, from: f64, to: f64) -> Vec<Op> {
    let parts = rim_parts(b);
    let (q, all) = (b.h / 2.0, parts.iter().sum::<f64>());
    let (from, to) = (from * all, to * all);
    let p = rim_at(b, from / all);
    let (mut ops, mut at) = (vec![Op::Move(p.0, p.1)], 0.0);
    for (i, len) in parts.iter().enumerate() {
        let (a, z) = ((from - at).max(0.0), (to - at).min(*len));
        if z > a {
            if i == 1 || i == 3 {
                let (x, up) = if i == 1 { (b.x + b.w - q, -90.0) } else { (b.x + q, 90.0) };
                ops.extend(crate::icons::arc(x, b.y + q, q, up + a / len * 180.0, up + z / len * 180.0).into_iter().filter(|o| !matches!(o, Op::Move(..))));
            } else { let p = rim_at(b, (at + z) / all); ops.push(Op::Line(p.0, p.1)) }
        }
        at += len;
    }
    ops
}
/// How far the light shines around the head of the line.
const SHINE: f64 = 9.0;
/// The line of light: thin, brighter towards its head, which shines. When it closes, all of it flashes once.
fn light(p: &dyn Paint, b: &R, part: f64, lit: f64, flash: f64, run: f64) {
    if part <= 0.0 || lit <= 0.0 { return }
    let edge = b.inset(0.8);
    let whole = |w: f64, a: f64| p.shape(&rim(&edge, 0.0, part), Some(w), white(a * lit));
    if flash > 0.02 { for w in [9.0, 6.0, 3.8] { whole(w, 0.13 * flash) } }
    if part >= 1.0 { return whole(1.6 + 0.8 * flash, 1.0) }
    // Each of these begins further on and lies over the ones before, so there is no seam to see.
    const STEPS: usize = 18;
    let want = |i: usize| 0.25 + 0.75 * (i as f64 / (STEPS - 1) as f64).powf(1.5);
    for i in 0..STEPS {
        let a = if i == 0 { want(0) } else { 1.0 - (1.0 - want(i)) / (1.0 - want(i - 1)) };
        p.shape(&rim(&edge, part * i as f64 / STEPS as f64, part), Some(1.6), white(a.clamp(0.0, 1.0) * lit));
    }
    let shine = |t: f64, size: f64, a: f64| { let (x, y) = rim_at(&edge, t); p.glow(x, y, size, white(a * lit)) };
    shine(part, SHINE, 0.85);
    // A spark that runs after it, again and again.
    shine((run * 0.6).fract() * part, 6.0, 0.55);
}

/// Draws the bar and returns what can be clicked. Later entries lie on top.
pub fn bar(p: &dyn Paint, l: &BarLook, full: f64, over: Option<&Hit>, m: &Motion) -> Vec<(R, Hit)> {
    let lit = |h: &Hit| m.lit(h, over);
    let mut hits = vec![];
    backdrop(p, full, BAR, 0.0, &l.back_drop);
    if l.alone { return if l.caption { caption(p, full, l.zoomed, over, m.down.borrow().as_ref()) } else { hits } }
    let blue = tone(l.accent, 1.0);
    let ease = m.begin();
    if m.full.replace(full) != full { m.reveal.set(true) }

    // Row 1: pinned tabs, then groups and tabs. Those scroll when they don't fit.
    const Y: f64 = 8.0;
    const H: f64 = 28.0;
    const PILL: f64 = H / 2.0;
    const GAP: f64 = 4.0;
    const PIN: f64 = 38.0;
    let open = l.open.clone();
    let mut pills: Vec<(&str, usize, bool)> = vec![];
    let mut row: Vec<(Option<usize>, Option<&TabLook>)> = vec![];
    for t in l.tabs.iter().filter(|t| !t.pinned) {
        if let Some(g) = &t.group {
            match pills.iter_mut().find(|p| p.0 == g) {
                Some(p) => { p.1 += 1; p.2 |= t.loud && !t.muted }
                None => {
                    pills.push((g, 1, t.loud && !t.muted));
                    row.push((Some(pills.len() - 1), None));
                }
            }
        }
        if t.group.is_none() || t.group == open { row.push((None, Some(t))) }
    }
    let pins: Vec<&TabLook> = l.tabs.iter().filter(|t| t.pinned).collect();
    let pinned = if pins.is_empty() { 0.0 } else { pins.len() as f64 * (PIN + GAP) + 6.0 };
    let pill_w = |q: &(&str, usize, bool)| (p.width(q.0, 12.5, Medium) + p.width(&q.1.to_string(), 12.5, Medium) + 44.0).min(170.0);
    let fixed: f64 = pills.iter().map(|q| pill_w(q) + GAP).sum();
    let n = row.iter().filter(|x| x.1.is_some()).count().max(1) as f64;
    let end = if l.caption { 138.0 + 10.0 } else { 10.0 };
    // Private windows say so, before anything else.
    let word = if l.private { p.width("Private", 12.5, Medium) + 18.0 } else { 0.0 };
    if l.private { p.text("Private", r(l.start + 4.0, Y, word, H), 12.5, Medium, SOFT, Left) }
    let start = l.start + word;
    let left = start + pinned;
    let room = (full - left - end - TOOL * 2.0 - 4.0).max(60.0);
    let natural = ((room - fixed) / n - GAP).clamp(124.0, 212.0);
    let tab_w = m.hold.get().map_or(natural, |h| natural.min(h));
    m.width.set(tab_w);
    // Where everything belongs, counted from the first tab.
    let mut x = 0.0;
    let mut spots: Vec<(f64, f64)> = Vec::with_capacity(row.len());
    for (pill, _) in &row {
        let w = pill.map_or(tab_w, |i| pill_w(&pills[i]));
        spots.push((x, w));
        x += w + GAP;
    }
    m.most.set((x - GAP - room).max(0.0));
    if m.reveal.take() {
        if let Some(i) = row.iter().position(|q| q.1.is_some_and(|t| t.id == l.active)) {
            let (a, w) = spots[i];
            let s = m.scroll.get();
            m.scroll.set(if a - 24.0 < s { a - 24.0 } else if a + w + 24.0 > s + room { a + w + 24.0 - room } else { s });
        }
    }
    m.scroll.set(m.scroll.get().clamp(0.0, m.most.get()));
    m.at.set(m.go(m.at.get(), m.scroll.get(), ease));
    let from = left - m.at.get();
    // Each one glides from where it was last drawn. Hits are where it is going.
    let first = m.seen.borrow().is_empty();
    let seen: RefCell<HashMap<Slot, Card>> = RefCell::default();
    let was = m.seen.borrow().clone();
    let still = m.still.get();
    // `new`: where one starts that wasn't there before. `slow`: on its way into a group or out of one, which may be watched.
    let glide = |s: Slot, to: (f64, f64), new: Option<(f64, f64)>, slow: Option<f64>| {
        let mut c = was.get(&s).copied().unwrap_or_else(|| { let (x, w) = if first { to } else { new.unwrap_or((to.0, 0.0)) }; Card { x, w, to: to.0, wait: slow.unwrap_or(0.0), ..Card::default() } });
        if (c.to - to.0).abs() > 0.5 { if let Some(d) = slow && c.wait <= 0.0 && c.vx.abs() < 1.0 { c.wait = d } c.to = to.0 }
        if still { c = Card { x: to.0, w: to.1, to: to.0, ..Card::default() } } else if c.wait > 0.0 { c.wait -= m.dt.get(); m.moving.set(true) } else {
            let speed = if slow.is_some() { 15.0 } else { 23.0 };
            spring(&mut c.x, &mut c.vx, to.0, speed, m.dt.get());
            spring(&mut c.w, &mut c.vw, to.1, speed, m.dt.get());
            if (c.x - to.0).abs() < 0.3 && (c.w - to.1).abs() < 0.3 && c.vx.abs() < 6.0 && c.vw.abs() < 6.0 { c = Card { x: to.0, w: to.1, to: to.0, ..Card::default() } } else { m.moving.set(true) }
        }
        seen.borrow_mut().insert(s, c);
        (c.x, c.w)
    };
    // Groups with a place in the row, to slide into and out of.
    let place = |g: &str| row.iter().position(|q| q.0.is_some_and(|i| pills[i].0 == g)).map(|i| spots[i]);
    let group_of = |id: u32| l.tabs.iter().find(|t| t.id == id).and_then(|t| t.group.as_deref());
    let strip = r(left - 3.0, 0.0, room + 6.0, ROW1);
    let slots: Vec<Slot> = row.iter().map(|(pill, tab)| match (pill, tab) { (Some(i), _) => Slot::Group(pills[*i].0.into()), (_, Some(t)) => Slot::Tab(t.id), _ => Slot::New }).collect();
    let mut nth: HashMap<&str, f64> = HashMap::new();
    let shown: Vec<R> = slots.iter().zip(&spots).enumerate().map(|(i, (s, to))| {
        let (new, slow) = match (&row[i].0, row[i].1) {
            // A group grows out of its first tab.
            (Some(g), _) => (l.tabs.iter().find(|t| t.group.as_deref() == Some(pills[*g].0) && was.contains_key(&Slot::Tab(t.id))).map(|t| { let c = was[&Slot::Tab(t.id)]; (c.x, c.w) }), Some(0.0)),
            // Its tabs come out from under it, one after the other.
            (_, Some(t)) => match t.group.as_deref() {
                Some(g) => { let k = nth.entry(g).or_default(); *k += 1.0; (was.get(&Slot::Group(g.into())).map(|c| (c.x, c.w)), Some((*k - 1.0) * 0.022)) }
                None => (None, None),
            },
            _ => (None, None),
        };
        // The one in your hand is where your hand is, and lands from there.
        if let (Slot::Tab(id), Some((held, x))) = (s, m.drag.get()) && *id == held { let c = Card { x: x - from, w: to.1, to: x - from, ..Card::default() }; seen.borrow_mut().insert(s.clone(), c); return r(x, Y, to.1, H) }
        let (x, w) = glide(s.clone(), *to, new, slow);
        r(from + x, Y, w, H)
    }).collect();
    // Tabs that were closed, or whose group was, fold up between their neighbors.
    let mut order: Vec<(Slot, Option<TabLook>)> = slots.iter().cloned().zip(row.iter().map(|q| q.1.cloned())).collect();
    // The last number is how far one still is from its group. 0: it was closed.
    let mut gone: Vec<(TabLook, R, f64)> = vec![];
    let (mut next, mut after) = (0.0, 0);
    for (s, t) in m.order.take() {
        if let Some(i) = slots.iter().position(|q| *q == s) {
            next = spots[i].0 + spots[i].1 + GAP;
            after = order.iter().position(|q| q.0 == s).map_or(0, |i| i + 1);
        } else if let Some(t) = t.filter(|t| !pins.iter().any(|p| p.id == t.id)) {
            // Into its group, like a card under the others. Closed ones just make room.
            if let Some((g, to)) = group_of(t.id).and_then(|g| place(g).map(|p| (g, p))) {
                let k = nth.entry(g).or_default();
                *k += 1.0;
                let (x, w) = glide(s.clone(), to, None, Some((*k - 1.0) * 0.03));
                if (x - to.0).abs() < 0.5 && (w - to.1).abs() < 0.5 { continue }
                gone.push((t.clone(), r(from + x, Y, w, H), ((x - to.0).abs() + (w - to.1).abs()).min(46.0) / 46.0));
            } else {
                let (x, w) = glide(s.clone(), (next, 0.0), None, None);
                if w < 1.0 { continue }
                gone.push((t.clone(), r(from + x, Y, w, H), 0.0));
            }
            order.insert(after, (s, Some(t)));
            after += 1;
        }
    }
    *m.order.borrow_mut() = order;
    let plus = glide(Slot::New, (x.min(room + GAP), 30.0), None, None).0;

    // How much of what is written on a tab shows. On its way under a name it goes first, so no two titles cross.
    let ink = Cell::new(1.0);
    let tab = |t: &TabLook, at: R, lifted: f64, hits: &mut Vec<(R, Hit)>, to: R| {
        let front = m.ease(&m.front, &Slot::Tab(t.id), (t.id == l.active) as u8 as f64, if first { 1.0 } else { 0.0 }, 28.0);
        let half = Some(t.id) == l.half;
        let (own, closing, sound) = (lit(&Hit::Tab(t.id)), lit(&Hit::Close(t.id)), lit(&Hit::Sound(t.id)));
        let hover = own.max(closing).max(sound).min(1.0);
        // In your hand, or passing over others: solid, so nothing shines through.
        if lifted > 0.0 { p.fill(at.inset(-0.5 * lifted), PILL + 0.5, (0.1 + 0.03 * lifted, 0.102 + 0.031 * lifted, 0.108 + 0.032 * lifted, lifted.min(1.0))) }
        let rest = (if half { 0.08_f64 } else { 0.0 }).max(0.055 * hover);
        // While it opens or closes, what is in it keeps its size and only shows as far as there is room.
        let (grows, wide) = ((at.w - to.w).abs() > 0.5, at.w.max(to.w));
        p.dim((at.w / 60.0).min(1.0));
        if rest + front > 0.0 { p.fill(at, PILL, white(rest + (0.14 - rest) * front)) }
        hits.push((to.cut(&strip), Hit::Tab(t.id)));
        if grows { p.dim(((at.w - 40.0) / (wide - 40.0)).clamp(0.0, 1.0) * ink.get()); p.clip(at) } else if ink.get() < 1.0 { p.dim(ink.get()) }
        let (edge, at) = (at.x + at.w, r(at.x, at.y, wide, at.h));
        let pic = if t.pinned { at.mid(17.0, 17.0) } else { r(at.x + 12.0, Y + 6.0, 16.0, 16.0) };
        if t.home {
            p.sign("aphelion", pic, 14.5, blend(GREY, INK, front));
        } else if let Some(i) = &t.icon {
            // Black marks without a background of their own would vanish on the dark bar.
            if i.dark() { p.fill(pic.inset(-1.5), 5.0, white(0.93)) }
            p.picture(i, pic, 4.0);
        } else {
            p.letter(&t.name, pic);
        }
        if let Some(c) = t.profile { mark(p, pic, c) }
        let loud = t.loud || t.muted;
        if t.pinned && loud {
            let dot = r(at.x + at.w - 16.0, Y + 1.0, 15.0, 15.0);
            p.fill(dot, 7.5, NIGHT);
            p.sign(if t.muted { "mute" } else { "sound" }, dot, 11.0, if t.muted { RED } else { INK });
        }
        if !t.pinned {
            // Buttons in a tab: as high as the tab for the mouse, a smaller circle for the eye. The title keeps clear of
            // them all the time, so nothing in it moves when they show.
            let place = |n: f64| r(edge - 2.0 - 28.0 * n, Y, 28.0, H);
            let there = |n: f64| r(to.x + to.w - 2.0 - 28.0 * n, Y, 28.0, H).cut(&strip);
            if loud {
                let s = place(2.0);
                if sound > 0.0 { p.fill(s.mid(20.0, 20.0), 10.0, white(0.1 * sound)) }
                p.sign(if t.muted { "mute" } else { "sound" }, s, 14.0, if t.muted { RED } else { blend(GREY, INK, sound.max(front * 0.6)) });
                hits.push((there(2.0), Hit::Sound(t.id)));
            }
            let quiet = if t.asleep { tone((GREY.0, GREY.1, GREY.2), 0.7) } else { GREY };
            p.text(&t.name, r(at.x + 35.0, Y, wide - 35.0 - 30.0 - if loud { 26.0 } else { 0.0 }, H), 12.5, Medium, blend(blend(quiet, SOFT, hover), INK, front), Left);
            let close = front.max(hover);
            if close > 0.0 {
                let c = place(1.0);
                if closing > 0.0 { p.fill(c.mid(20.0, 20.0), 10.0, white(0.1 * closing)) }
                let ink = blend(GREY, INK, closing);
                p.sign("x", c, 12.5, (ink.0, ink.1, ink.2, ink.3 * close));
                hits.push((there(1.0), Hit::Close(t.id)));
            }
        }
        if grows { p.unclip() }
        p.dim(1.0);
    };

    let (mut seen_pin, mut held_pin): (Option<(&TabLook, R, usize)>, Option<(u32, f64)>) = (None, None);
    for (i, t) in pins.iter().enumerate() {
        let to = (i as f64 * (PIN + GAP), PIN);
        if let Some((_, x)) = m.drag.get().filter(|d| d.0 == t.id) { seen_pin = Some((*t, r(x, Y, PIN, H), i)); held_pin = Some((t.id, x - start)); hits.push((r(start + to.0, Y, PIN, H), Hit::Tab(t.id))); continue }
        let (x, w) = glide(Slot::Tab(t.id), to, None, None);
        let at = r(start + x, Y, w, H);
        let mut own = vec![];
        tab(t, at, 0.0, &mut own, at);
        hits.push((r(start + to.0, Y, PIN, H), Hit::Tab(t.id)));
    }
    if let Some((t, at, _)) = seen_pin { tab(t, at, 1.0, &mut vec![], at) }
    p.clip(strip);
    // An open group lies in a tray, which comes and goes with it.
    let opened = |g: &str| m.ease(&m.front, &Slot::Group(g.into()), (open.as_deref() == Some(g)) as u8 as f64, if first { 1.0 } else { 0.0 }, 28.0);
    let trays: Vec<f64> = pills.iter().map(|q| opened(q.0)).collect();
    for (q, k) in pills.iter().zip(&trays).filter(|t| *t.1 > 0.0) {
        let mine = (0..row.len()).filter(|i| row[*i].0.is_some_and(|i| pills[i].0 == q.0) || row[*i].1.is_some_and(|t| t.group.as_deref() == Some(q.0))).map(|i| shown[i]);
        let mine: Vec<R> = mine.chain(gone.iter().filter(|g| g.0.group.as_deref() == Some(q.0)).map(|g| g.1)).collect();
        let (a, b) = mine.iter().fold((f64::MAX, f64::MIN), |(a, b), r| (a.min(r.x), b.max(r.x + r.w)));
        p.fill(r(a - 2.0, Y - 2.0, b - a + 4.0, H + 4.0), PILL + 2.0, white(0.05 * k));
    }
    // The last one lies lowest, so they slide in under each other.
    for (t, at, far) in gone.iter().rev() {
        let mut look = t.clone();
        // Under the name of its group there is no room for its own.
        if *far > 0.0 { look.loud = false; look.muted = false }
        let name = if *far > 0.0 { (0..row.len()).find(|i| row[*i].1.is_none() && row[*i].0.is_some_and(|i| look.group.as_deref() == Some(pills[i].0))).map(|i| shown[i]) } else { None };
        ink.set(name.map_or(1.0, |n| ((at.x - n.x - n.w) / (tab_w * 0.9) - 0.25).clamp(0.0, 1.0) * 0.8));
        tab(&look, *at, *far, &mut vec![], r(at.x, at.y, if *far > 0.0 { at.w } else { tab_w }, at.h));
    }
    ink.set(1.0);
    let folding = gone.iter().any(|g| g.2 > 0.0);
    let mut last = None;
    // The tabs first and then the names of the groups, so what goes in or comes out does so underneath.
    let turns = (0..row.len()).filter(|i| row[*i].1.is_some()).chain((0..row.len()).filter(|i| row[*i].1.is_none()));
    for i in turns {
        let (pill, t) = &row[i];
        let (at, to) = (shown[i], r(left - m.scroll.get() + spots[i].0, Y, spots[i].1, H));
        let away = (at.x - (from + spots[i].0)).abs();
        if let Some(q) = pill.map(|i| &pills[i]) {
            let h = Hit::Group(q.0.into());
            let (on, k) = (open.as_deref() == Some(q.0), pill.map_or(0.0, |i| trays[i]));
            let glow = lit(&h);
            // Solid while cards slide in under it, and a little brighter for each one that lands.
            let under = gone.iter().filter(|g| g.2 > 0.0 && g.0.id != 0 && group_of(g.0.id) == Some(q.0)).map(|g| g.2)
                .chain((0..row.len()).filter(|j| row[*j].1.is_some_and(|t| t.group.as_deref() == Some(q.0)) && m.drag.get().is_none_or(|d| Slot::Tab(d.0) != slots[*j]) && shown[*j].x < at.x + at.w + GAP - 1.0).map(|_| 1.0)).fold(0.0, f64::max);
            let (before, turn) = m.turned(q.0, q.1, first);
            if under > 0.0 { p.fill(at, PILL, (0.075, 0.077, 0.083, 1.0)) }
            p.fill(at, PILL, white(0.05 * (1.0 - k) + 0.04 * glow + 0.05 * (1.0 - turn)));
            let grows = (at.w - to.w).abs() > 0.5;
            if grows { p.clip(at) }
            p.fill(r(at.x + 12.0, Y + 10.5, 7.0, 7.0), 3.5, tone(group_color(q.0), 1.0));
            let nw = p.width(&q.1.to_string(), 12.5, Medium);
            p.text(q.0, r(at.x + 24.0, Y, at.w - nw - 41.0, H), 12.5, Medium, blend(SOFT, INK, glow.max(k)), Left);
            if q.2 && !on { p.sign("sound", r(at.x + at.w - 25.0, Y, 18.0, H), 13.0, SOFT) } else if turn < 1.0 {
                // The number rolls over to the next.
                let (box_, up) = (r(at.x + at.w - nw - 13.0, Y + 5.0, nw + 6.0, H - 10.0), if q.1 >= before { -1.0 } else { 1.0 });
                p.clip(box_);
                p.text(&before.to_string(), r(at.x + at.w - nw - 11.0, Y + up * 15.0 * turn, nw + 8.0, H), 12.5, Medium, (GREY.0, GREY.1, GREY.2, GREY.3 * (1.0 - turn)), Left);
                p.text(&q.1.to_string(), r(at.x + at.w - nw - 11.0, Y - up * 15.0 * (1.0 - turn), nw + 2.0, H), 12.5, Medium, blend(INK, GREY, turn), Left);
                p.unclip();
            } else { p.text(&q.1.to_string(), r(at.x + at.w - nw - 11.0, Y, nw + 2.0, H), 12.5, Medium, GREY, Left) }
            if grows { p.unclip() }
            hits.push((to.cut(&strip), h));
        }
        let Some(t) = t else { continue };
        if let Some((_, x)) = m.drag.get().filter(|d| d.0 == t.id) { last = Some((*t, r(x, Y, at.w, H), to)); continue }
        if m.landing.get() == Some(t.id) { if away > 0.5 { last = Some((*t, at, to)); continue } m.landing.set(None) }
        // One that goes a long way passes over the others instead of through them.
        tab(t, at, (if folding { away / 10.0 } else { away / (tab_w * 0.6) - 0.6 }).clamp(0.0, 1.0), &mut hits, to);
    }
    if let Some((t, at, to)) = last { tab(t, at, 1.0, &mut hits, to) }
    // More tabs this way.
    let dark = |a: f64| (NIGHT.0, NIGHT.1, NIGHT.2, a);
    if m.at.get() > 1.0 { p.fade(r(strip.x, 0.0, 22.0, ROW1), dark(0.95), dark(0.0), true) }
    if m.at.get() < m.most.get() - 1.0 { p.fade(r(strip.x + strip.w - 22.0, 0.0, 22.0, ROW1), dark(0.0), dark(0.95), true) }
    p.unclip();
    if let Some((id, x)) = held_pin { seen.borrow_mut().insert(Slot::Tab(id), Card { x, w: PIN, to: x, ..Card::default() }); }
    m.count.borrow_mut().retain(|g, _| pills.iter().any(|q| q.0 == g));
    *m.seen.borrow_mut() = seen.into_inner();

    let mut button = |name: &str, at: R, h: Hit, size: f64, c: C| {
        let glow = if c == FAINT { 0.0 } else { lit(&h) };
        if glow > 0.0 { p.fill(at.mid(28.0, 28.0), 14.0, white(0.08 * glow)) }
        p.sign(name, at, size, if c == GREY { blend(c, INK, glow) } else { c });
        hits.push((at, h));
    };
    // Right behind the last tab, also while that one still grows or folds up.
    let last = shown.iter().chain(gone.iter().map(|g| &g.1)).map(|r| r.x + r.w + GAP - left).fold(0.0, f64::max);
    let plus = plus.max(last.min(room + GAP));
    button("plus", r(left + plus, Y, 30.0, H), Hit::New, 16.0, GREY);
    button("down", r(full - end - 30.0, Y, 30.0, H), Hit::Tabs, 15.0, if l.listing { INK } else { GREY });

    // Row 2: buttons and address, each on an island of its own.
    if l.compact {
        let n = 3.0 + [l.music.is_some(), l.download.is_some(), l.vpn.is_some()].iter().filter(|b| **b).count() as f64;
        for b in [r(8.0, ROW2, TOOL * 3.0 + 4.0, 32.0), r(full - 12.0 - TOOL * n, ROW2, TOOL * n + 4.0, 32.0)] { p.fill(b, 16.0, white(0.045)) }
    }
    let dim = |on: bool| if on { GREY } else { FAINT };
    let spot = |i: f64| r(10.0 + TOOL * i, ROW2, TOOL, 32.0);
    button("back", spot(0.0), Hit::Back, 18.0, dim(l.back));
    button("forward", spot(1.0), Hit::Forward, 18.0, dim(l.forward));
    button(if l.loading { "x" } else { "reload" }, spot(2.0), Hit::Reload, 17.0, dim(true));
    let mut x = full - 10.0 - TOOL;
    button("menu", r(x, ROW2, TOOL, 32.0), Hit::Menu, 18.0, dim(true));
    if l.update { p.fill(r(x + 21.0, ROW2 + 5.0, 7.0, 7.0), 3.5, blue) }
    x -= TOOL;
    button("split", r(x, ROW2, TOOL, 32.0), Hit::Split, 18.0, if l.half.is_some() { INK } else { GREY });
    x -= TOOL;
    button("kit", r(x, ROW2, TOOL, 32.0), Hit::Kit, 17.0, if l.kit { INK } else { GREY });
    if let Some(d) = l.download {
        x -= TOOL;
        let at = r(x, ROW2, TOOL, 32.0);
        button("download", at, Hit::Downloads, 16.5, if d == 2.0 { INK } else { GREY });
        if d <= 1.0 {
            let mut ring = vec![];
            ring.extend(crate::icons::arc(x + 16.0, ROW2 + 16.0, 13.5, -90.0, -90.0 + 360.0 * d.clamp(0.03, 1.0)));
            p.shape(&ring, Some(1.5), blue);
        }
    }
    if let Some(on) = l.music {
        x -= TOOL;
        button("note", r(x, ROW2, TOOL, 32.0), Hit::Music, 17.0, if on { INK } else { GREY });
    }
    if let Some(on) = l.vpn {
        x -= TOOL;
        // The spiral itself, too small for anything but a glance.
        let at = r(x, ROW2, TOOL, 32.0);
        button("", at, Hit::Vpn, 0.0, GREY);
        Swirl::new(6.5, 1.0).paint(p, x + 16.0, ROW2 + 16.0, 6.5, if on { Gather::Whole } else { Gather::Coming }, true);
    }
    // The address: an island that is as black as the one on an iPhone, and as alive.
    let near = l.held || matches!(over, Some(Hit::Address | Hit::Shield | Hit::Star | Hit::Reader | Hit::Pop | Hit::Login));
    let rise = m.ease(&m.lit, &Hit::Address, (near || l.typing || l.loading) as u8 as f64, 0.0, 20.0);
    let (small, large) = (isle(p, l, full, false), isle(p, l, full, true));
    let (wide, near) = m.morph(if near { large } else { small }, near && !l.typing, |x| if large - small < 1.0 { 1.0 } else { ((x - small) / (large - small)).clamp(0.0, 1.0) });
    let most = address_most(l, full);
    let a = if l.compact { most.mid(wide.min(most.w), most.h) } else { most };
    let body = r(a.x, a.y + 1.0 - rise, a.w, a.h - 2.0 + 2.0 * rise);
    let calm = !m.moving.get();
    let (part, bright, flash) = m.loading(l.active, l.loading && l.light, l.progress.clamp(0.0, 1.0), !l.web);
    m.lamp.set(Some(body.inset(-SHINE - 1.0)).filter(|_| calm));
    let bow = body.h / 2.0;
    p.fill(body, bow, (0.0, 0.0, 0.0, 1.0));
    p.line(body.inset(0.5), bow - 0.5, 1.0, white((if l.typing { 0.26 } else { 0.115 + 0.075 * rise }) * (1.0 - 0.6 * bright * (part > 0.0) as u8 as f64)));
    light(p, &body, part, bright, flash, m.run.get().since);
    hits.push((a, Hit::Address));
    if l.typing {
        p.sign(if l.listing { "tabs" } else { "search" }, r(a.x + 9.0, a.y, 24.0, 32.0), 15.0, GREY);
    } else if !l.web {
        p.sign(if l.empty { "search" } else { "aphelion" }, r(a.x + 9.0, a.y, 24.0, 32.0), 15.0, GREY);
    } else {
        let mut small = |name: &str, x: f64, h: Hit, c: C| {
            let at = r(x, a.y, 29.0, 32.0);
            let glow = lit(&h);
            if glow > 0.0 { p.fill(at.mid(24.0, 24.0), 12.0, white(0.08 * glow)) }
            p.sign(name, at, 15.5, if c == GREY { blend(c, INK, glow) } else { c });
            hits.push((at, h));
        };
        small(if l.open_shield { "shield-off" } else { "shield" }, a.x + 5.0, Hit::Shield, if l.open_shield { AMBER } else { GREY });
        // The star of an island comes out from its end when you are near, and the others make room.
        let out = star(l, near);
        if out > 0.4 { p.dim((out - 0.4) / 0.6); small(if l.starred { "starred" } else { "star" }, a.x + a.w - 36.0, Hit::Star, if l.starred { INK } else { GREY }); p.dim(1.0) }
        let mut x = a.x + a.w - 36.0 - 29.0 * out;
        let mut next = |on: bool, name: &str, h: Hit, c: C| if on { small(name, x, h, c); x -= 29.0 };
        next(l.reader.is_some(), "reader", Hit::Reader, if l.reader == Some(true) { INK } else { GREY });
        next(l.video, "pop", Hit::Pop, GREY);
        next(l.login, "key", Hit::Login, INK);
        if l.insecure { p.text("Not secure", r(a.x + 38.0, a.y, 90.0, 32.0), 13.0, Regular, AMBER, Left) }
    }
    if let Some(says) = on_tor(l, full).filter(|_| !l.typing) { p.text(says, r(a.x + a.w - 16.0 - 29.0 * keys(l, near) - TOR + 8.0, a.y, TOR - 8.0, 32.0), 13.0, Regular, GREY, Right) }
    if l.caption { hits.extend(caption(p, full, l.zoomed, over, m.down.borrow().as_ref())) }
    hits
}
const AMBER: C = (0.91, 0.69, 0.29, 1.0);
const RED: C = (0.94, 0.44, 0.44, 1.0);
/// From spots spread over an icon (red, green, blue, opacity): a dark mark on a see-through background.
pub fn is_dark(spots: impl Iterator<Item = [f64; 4]>) -> bool {
    let (mut n, mut solid, mut light) = (0.0, 0.0, 0.0);
    for [r, g, b, a] in spots { n += 1.0; solid += a; light += a * (0.3 * r + 0.59 * g + 0.11 * b); }
    solid > 0.0 && solid < n * 0.9 && light / solid < 0.27
}
/// Windows' own buttons, which Aphelion draws itself there.
pub fn caption(p: &dyn Paint, full: f64, zoomed: bool, over: Option<&Hit>, down: Option<&Hit>) -> Vec<(R, Hit)> {
    [("minimize", Hit::Minimize), (if zoomed { "restore" } else { "maximize" }, Hit::Maximize), ("x", Hit::Exit)].into_iter().enumerate().map(|(i, (name, h))| {
        let at = r(full - 138.0 + 46.0 * i as f64, 0.0, 46.0, 36.0);
        let held = down == Some(&h);
        if over == Some(&h) { p.fill(at, 0.0, if h == Hit::Exit { (0.77, 0.17, 0.11, if held { 0.8 } else { 1.0 }) } else { white(if held { 0.06 } else { 0.1 }) }); }
        p.sign(name, at, 15.0, SOFT);
        (at, h)
    }).collect()
}

// ── what floats over the page ──

/// What a click on a panel means: which row, and what to do with it.
pub type Spot = (R, usize, &'static str);
/// Where the mouse is on a panel, and whether it holds down what is there.
pub type At = Option<(f64, f64, bool)>;
fn on(over: At, at: &R) -> bool { over.is_some_and(|(x, y, _)| at.has(x, y)) }
/// As `Motion::lit`, for panels, where it changes at once.
fn glow(over: At, at: &R) -> f64 { match over { Some((x, y, held)) if at.has(x, y) => if held { PRESSED } else { 1.0 }, _ => 0.0 } }

/// The keyboard is here.
pub fn focus(p: &dyn Paint, s: &Spot, accent: Rgb) {
    let (at, name) = (s.0, s.2);
    let (at, round) = match name {
        "all" | "open" | "place" | "shield" | "dark" | "copy" | "calm" => (at, 6.0),
        "settings" if at.w > 200.0 => (at, 6.0),
        "show" if at.w > 100.0 => (at.inset(6.0), 6.0),
        "clear" => (at.mid(at.w + 8.0, 26.0), 6.0),
        _ if at.w == at.h && at.w < 40.0 => (at.mid(28.0, 28.0), 14.0),
        _ => (at, at.w.min(at.h) / 2.0),
    };
    p.line(at, round, 2.0, tone(accent, 1.0));
}

pub const SHEET: f64 = 10.0;
fn sheet(p: &dyn Paint, b: R) {
    p.fill(b, SHEET, PANEL);
}
fn small_button(p: &dyn Paint, name: &str, at: R, over: At, c: C) {
    let k = glow(over, &at);
    if k > 0.0 { p.fill(at.mid(28.0, 28.0), 14.0, white(0.07 * k)) }
    p.sign(name, at, 16.0, if k > 0.0 { INK } else { c });
}

/// One line in the list under the address.
#[derive(Default, Clone)]
pub struct Row {
    pub title: String,
    pub side: String,
    pub sign: &'static str,
    pub icon: Option<crate::plat::Icon>,
    /// A letter instead of an icon.
    pub letter: bool,
    pub dot: Option<Rgb>,
    /// The color of its profile, as on the tab itself.
    pub mark: Option<Rgb>,
    pub loud: bool,
    /// The tab you are on.
    pub here: bool,
    pub close: bool,
}
const HEAD: f64 = 34.0;
pub fn drop_height(n: usize, head: bool) -> f64 { n.max(head as usize) as f64 * PICK + 12.0 + if head { HEAD } else { 0.0 } }
/// Which row a point is on.
pub fn drop_row(y: f64, n: usize, head: bool) -> Option<usize> {
    let y = y - 6.0 - if head { HEAD } else { 0.0 };
    (y >= 0.0).then_some((y / PICK) as usize).filter(|i| *i < n)
}
/// `head`: a line above the rows, for the list of open tabs. `more`: rows above and below what is shown.
pub fn drop(p: &dyn Paint, rows: &[Row], picked: Option<usize>, w: f64, over: At, head: Option<&str>, more: (bool, bool)) -> Vec<Spot> {
    let h = drop_height(rows.len(), head.is_some());
    sheet(p, r(0.0, 0.0, w, h));
    let mut hits = vec![];
    let mut y = 6.0;
    if let Some(t) = head {
        p.text(t, r(14.0, 6.0, w - 28.0, HEAD - 4.0), 12.0, Regular, GREY, Left);
        y += HEAD;
        if rows.is_empty() { p.text("No results", r(14.0, y, w - 28.0, PICK), 13.0, Regular, GREY, Left) }
    }
    // Group colors keep a column of their own at the edge.
    let dots = rows.iter().any(|q| q.dot.is_some());
    for (i, q) in rows.iter().enumerate() {
        let at = r(6.0, y + i as f64 * PICK, w - 12.0, PICK);
        let sel = picked == Some(i);
        if sel { p.fill(at, 6.0, white(0.12)) } else { p.fill(at, 6.0, white(0.045 * glow(over, &at))) }
        let pic = r(13.0, at.y + (PICK - 16.0) / 2.0, 16.0, 16.0);
        if let Some(ic) = &q.icon {
            if ic.dark() { p.fill(pic.inset(-1.5), 5.0, white(0.93)) }
            p.picture(ic, pic, 4.0);
        } else if q.letter { p.letter(&q.title, pic) } else { p.sign(q.sign, r(11.0, at.y, 20.0, PICK), 15.0, if sel { INK } else { GREY }) }
        if let Some(c) = q.mark { mark(p, pic, c) }
        let mut right = w - 18.0;
        // Under the mouse, a tab shows how to close it instead of where it is.
        let closing = q.close && on(over, &at);
        if q.close {
            let x = r(w - 38.0, at.y + 5.0, 24.0, 24.0);
            if closing {
                if on(over, &x) { p.fill(x, 12.0, white(0.08)) }
                p.sign("x", x, 13.0, if on(over, &x) { INK } else { GREY });
            }
            hits.push((x, i, "close"));
        }
        if closing { right = w - 46.0 } else {
            if let Some(c) = q.dot { p.fill(r(right - 7.0, at.y + PICK / 2.0 - 3.5, 7.0, 7.0), 3.5, tone(c, 1.0)) }
            if dots { right -= 18.0 }
            let sw = p.width(&q.side, 13.0, Regular).min(w * 0.36);
            p.text(&q.side, r(right - sw, at.y, sw + 2.0, PICK), 13.0, Regular, GREY, Left);
            right -= sw + 14.0;
        }
        if q.loud { p.sign("sound", r(right - 18.0, at.y, 18.0, PICK), 14.0, SOFT); right -= 26.0 }
        p.text(&q.title, r(39.5, at.y, right - 39.5, PICK), 13.0, if q.here { Medium } else { Regular }, if q.here || sel { INK } else { SOFT }, Left);
    }
    // A hint that the list goes on.
    for (show, y, sign) in [(more.0, 6.0 + if head.is_some() { HEAD } else { 0.0 } - 12.0, "up"), (more.1, h - 13.0, "down")] { if show { p.sign(sign, r(0.0, y, w, 12.0), 11.0, GREY) } }
    hits
}

pub const NOTE: f64 = 380.0;
pub fn note_height(sub: &str, bar: bool) -> f64 { 98.0 + 20.0 * sub.lines().count() as f64 + if bar { 18.0 } else { 0.0 } }
/// How far something is: a line of light that grows, with a star at its tip.
pub fn progress(p: &dyn Paint, at: R, v: f64) {
    let (y, w) = (at.y + at.h / 2.0, at.w * v.clamp(0.0, 1.0));
    p.fill(r(at.x, y - 1.0, at.w, 2.0), 1.0, white(0.09));
    if w < 1.0 { return }
    p.fade(r(at.x, y - 1.0, w, 2.0), white(0.16), white(0.92), true);
    let x = at.x + w;
    for (d, a) in [(13.0, 0.05), (9.0, 0.10)] { p.fill(r(x - d / 2.0, y - d / 2.0, d, d), d / 2.0, white(a)) }
    p.fill(r(x - 2.5, y - 2.5, 5.0, 5.0), 2.5, white(1.0));
}
fn note_buttons(p: &dyn Paint, names: &[&str], y: f64) -> Vec<R> {
    let mut x = 18.0;
    names.iter().map(|n| {
        let w = p.width(n, 13.0, Medium) + 28.0;
        x += w + 8.0;
        r(x - w - 8.0, y, w, 28.0)
    }).collect()
}
pub fn note(p: &dyn Paint, title: &str, sub: &str, bar: Option<f64>, names: &[&str], over: At) -> Vec<Spot> {
    let h = note_height(sub, bar.is_some());
    sheet(p, r(0.0, 0.0, NOTE, h));
    p.text(title, r(18.0, 14.0, NOTE - 36.0, 22.0), 13.5, Medium, INK, Left);
    for (i, l) in sub.lines().enumerate() { p.text(l, r(18.0, 36.0 + 20.0 * i as f64, NOTE - 36.0, 20.0), 13.0, Regular, GREY, Left) }
    if let Some(v) = bar { progress(p, r(18.0, h - 72.0, NOTE - 36.0, 14.0), v) }
    note_buttons(p, names, h - 44.0).into_iter().zip(names).enumerate().map(|(i, (b, n))| {
        let k = glow(over, &b);
        if i == 0 && bar.is_none() { p.fill(b, 14.0, white(if k > 1.0 { 0.78 } else { 0.89 + 0.11 * k })); p.text(n, b, 13.0, Medium, NIGHT, Center) } else { pill(p, n, b, over) }
        (b, i, "")
    }).collect()
}

/// The find field. The text box itself lies on top, from `FIND_TEXT`.
pub const FIND: (f64, f64) = (412.0, 46.0);
pub const FIND_TEXT: R = R { x: 42.0, y: 13.0, w: 190.0, h: 20.0 };
/// `count`: which match this is and how many there are. None while nothing is typed.
pub fn finder(p: &dyn Paint, count: Option<(usize, usize)>, over: At) -> Vec<Spot> {
    let (w, h) = FIND;
    sheet(p, r(0.0, 0.0, w, h));
    p.sign("search", r(14.0, 0.0, 20.0, h), 15.0, GREY);
    let any = count.is_some_and(|c| c.1 > 0);
    if let Some((i, n)) = count {
        let t = match n { 0 => "No results".into(), 1000.. => format!("{i} of 1000+"), _ => format!("{i} of {n}") };
        p.text(&t, r(w - 206.0, 0.0, 92.0, h), 13.0, Regular, if n == 0 { AMBER } else { GREY }, Right);
    }
    [("up", "back", 102.0, any), ("down", "next", 70.0, any), ("x", "close", 38.0, true)].into_iter().filter_map(|(sign, what, x, live)| {
        let at = r(w - x, 8.0, 30.0, 30.0);
        small_button(p, sign, at, over.filter(|_| live), if live { GREY } else { FAINT });
        live.then_some((at, 0, what))
    }).collect()
}

pub struct Song<'a> { pub title: &'a str, pub artist: &'a str, pub art: Option<&'a crate::plat::Icon>, pub playing: bool, pub muted: bool, pub next: bool, pub prev: bool, pub video: bool, pub journey: bool, pub bars: Option<[f32; 6]> }
pub const PLAYER: (f64, f64) = (328.0, 138.0);
/// Six bars that stand as high as the music is loud, from the lowest sounds to the highest.
fn wave(p: &dyn Paint, at: R, bars: &[f32; 6]) {
    let (wide, step) = (3.0, (at.w - 3.0) / 5.0);
    // The low ones in the middle, where a wave is highest.
    for (i, n) in [4, 2, 0, 1, 3, 5].into_iter().enumerate() {
        let h = (bars[n] as f64 * at.h).max(wide);
        p.fill(r(at.x + i as f64 * step, at.y + (at.h - h) / 2.0, wide, h), wide / 2.0, INK);
    }
}
/// The names match what the page script and the home screen use.
pub fn player(p: &dyn Paint, s: &Song, over: At) -> Vec<Spot> {
    let (w, h) = PLAYER;
    sheet(p, r(0.0, 0.0, w, h));
    let art = r(16.0, 16.0, 56.0, 56.0);
    match s.art {
        Some(i) => p.picture(i, art, 4.0),
        None => { p.fill(art, 4.0, white(0.06)); p.sign("note", art, 24.0, GREY) }
    }
    let room = w - 104.0 - if s.bars.is_some() { 44.0 } else { 0.0 };
    p.text(s.title, r(86.0, 20.0, room, 24.0), 13.5, Medium, INK, Left);
    p.text(s.artist, r(86.0, 43.0, room, 20.0), 13.0, Regular, GREY, Left);
    if let Some(b) = s.bars { wave(p, r(w - 46.0, 31.0, 28.0, 26.0), &b) }
    let mut hits = vec![(r(0.0, 0.0, w, 80.0), 0, "show")];
    let y = 84.0;
    let main = r(w / 2.0 - 21.0, y, 42.0, 42.0);
    p.fill(main, 21.0, white(0.08 * glow(over, &main)));
    p.sign(if s.playing { "pause" } else { "play" }, main, 24.0, INK);
    hits.push((main, 0, "toggle"));
    for (live, show, name, sign, x) in [(s.prev, true, "prev", "previous", w / 2.0 - 71.0), (s.next, true, "next", "next", w / 2.0 + 35.0), (true, true, "mute", if s.muted { "mute" } else { "sound" }, w - 43.0), (true, s.journey, "journey", "journey", 7.0), (true, s.video, "pop", "pop", 45.0)] {
        if !show { continue }
        let at = r(x, y + 3.0, 36.0, 36.0);
        let k = if live { glow(over, &at) } else { 0.0 };
        p.fill(at.mid(32.0, 32.0), 16.0, white(0.07 * k));
        p.sign(sign, at, 18.0, if name == "mute" && s.muted { RED } else if !live { FAINT } else { blend(GREY, INK, k) });
        if live { hits.push((at, 0, name)) }
    }
    hits
}

// ── the site panel ──

/// What a page is up to, and how much Aphelion holds back on it.
pub struct Site<'a> {
    pub host: &'a str,
    /// Which profile, and how it is connected.
    pub line: &'a str,
    pub stopped: u32,
    /// The companies on screen, how many there are in all, and whether all of them are asked for.
    pub parties: &'a [Party],
    pub all: usize,
    pub open: bool,
    /// Ads and trackers are blocked here, from 0 to 1 while the switch slides. None: they are allowed everywhere, in Settings.
    pub shield: Option<f64>,
    /// A page where you sign in. Aphelion never changes those, so there is nothing to switch.
    pub door: bool,
    /// How far "Fix this page" went, and whether it can go further.
    pub fix: u8,
    /// Deleting what the site saved: 0 not asked for, 1 asked whether you are sure, 2 done.
    pub erased: u8,
    pub further: bool,
}
pub const SITE: f64 = 344.0;
/// This many companies show before you ask for the rest.
pub const FEW: usize = 5;
pub const PARTY: f64 = 26.0;
pub fn site_height(s: &Site) -> f64 { 38.0 + 96.0 + s.parties.len().max(1) as f64 * PARTY + if s.all > FEW { PARTY } else { 0.0 } + 14.0 + if s.door { 52.0 } else { 76.0 } + 10.0 }
fn small_pill(p: &dyn Paint, name: &str, right: f64, y: f64, over: At) -> R {
    let w = p.width(name, 13.0, Medium) + 28.0;
    let b = r(right - w, y + 5.0, w, 28.0);
    pill(p, name, b, over);
    b
}
fn pill(p: &dyn Paint, name: &str, b: R, over: At) {
    p.fill(b, 14.0, white(0.08 + 0.05 * glow(over, &b)));
    p.text(name, b, 13.0, Medium, INK, Center);
}
/// The same switch as in Settings. `at` is its row; it sits at the right end, 10 points in. `is`: 0 off, 1 on, and in between while it slides.
fn switch(p: &dyn Paint, at: R, is: f64, accent: Rgb, over: At) {
    let s = r(at.x + at.w - 40.0, at.y + (at.h - 18.0) / 2.0, 30.0, 18.0);
    let k = glow(over, &at);
    let off = if k > 0.0 { (0.263, 0.271, 0.294, 1.0) } else { (0.212, 0.22, 0.239, 1.0) };
    p.fill(s, 9.0, blend(off, tone(accent, if k > 0.0 { 0.9 } else { 1.0 }), is));
    // The knob gets a little wider while you hold it.
    let wide = if k > 1.0 { 17.0 } else { 14.0 };
    p.fill(r(s.x + 2.0 + (26.0 - wide) * is, s.y + 2.0, wide, 14.0), 7.0, white(1.0));
}
pub fn site(p: &dyn Paint, s: &Site, accent: Rgb, over: At) -> Vec<Spot> {
    const X: f64 = 18.0;
    let (w, h) = (SITE, site_height(s));
    let wide = w - X * 2.0;
    sheet(p, r(0.0, 0.0, w, h));
    let mut hits = vec![];
    p.text(s.host, r(X, 14.0, wide, 22.0), 13.5, Medium, INK, Left);
    p.text(s.line, r(X, 36.0, wide, 20.0), 13.0, Regular, GREY, Left);
    p.text(&match s.stopped { 0 => "Nothing stopped".into(), 1 => "1 request stopped".into(), n => format!("{n} requests stopped") }, r(X, 70.0, wide, 22.0), 13.0, Medium, INK, Left);
    let mut y = 94.0;
    if s.parties.is_empty() { p.text("No other companies on this page", r(X, y, wide, PARTY), 13.0, Regular, GREY, Left); y += PARTY }
    for q in s.parties {
        let side = match (q.stopped, q.count) { (0, 1) => "1 request".into(), (0, n) => format!("{n} requests"), (a, b) if a == b => format!("{a} stopped"), (a, b) => format!("{a} of {b} stopped") };
        let sw = p.width(&side, 13.0, Regular);
        p.text(&q.name, r(X, y, wide - sw - 14.0, PARTY), 13.0, Regular, SOFT, Left);
        p.text(&side, r(w - X - sw, y, sw + 2.0, PARTY), 13.0, Regular, GREY, Left);
        y += PARTY;
    }
    if s.all > FEW {
        let at = r(8.0, y, w - 16.0, PARTY);
        p.text(&if s.open { "Show fewer".into() } else { format!("Show all {}", s.all) }, r(X, y, wide, PARTY), 13.0, Regular, if on(over, &at) { INK } else { GREY }, Left);
        hits.push((at, 0, "all"));
        y += PARTY;
    }
    y += 16.0;
    if s.door {
        p.text("Aphelion leaves sign-in pages alone,", r(X, y + 4.0, wide, 20.0), 13.0, Regular, INK, Left);
        p.text("so that signing in works.", r(X, y + 24.0, wide, 20.0), 13.0, Regular, GREY, Left);
        y += 52.0;
    } else {
        let row = r(8.0, y, w - 16.0, 38.0);
        p.text("Block ads and trackers", r(X, y, wide, 38.0), 13.0, Regular, INK, Left);
        match s.shield {
            Some(is) => { switch(p, row, is, accent, over); hits.push((row, 0, "shield")) }
            None => hits.push((small_pill(p, "Turned off in Settings", w - X, y, over), 0, "settings")),
        }
        y += 38.0;
        fix_row(p, s, y, over, &mut hits);
        y += 38.0;
    }
    p.text(if s.erased == 1 { "This signs you out here" } else { "Data saved by this site" }, r(X, y, wide, 38.0), 13.0, Regular, INK, Left);
    if s.erased < 2 { hits.push((small_pill(p, if s.erased == 1 { "Delete it" } else { "Delete" }, w - X, y, over), 0, "erase")) } else { let sw = p.width("Deleted", 13.0, Regular); p.text("Deleted", r(w - X - sw, y, sw + 2.0, 38.0), 13.0, Regular, GREY, Left) }
    hits
}
/// After a fix the same row says how things stand, and offers the way back.
fn fix_row(p: &dyn Paint, s: &Site, y: f64, over: At, hits: &mut Vec<Spot>) {
    const X: f64 = 18.0;
    let (w, wide) = (SITE, SITE - X * 2.0);
    p.text(match s.fix { 0 => "Page not working?", _ if s.further => "Still not working?", _ => "Protection is off here" }, r(X, y, wide, 38.0), 13.0, Regular, INK, Left);
    let mut right = w - X;
    if s.fix == 0 || s.further {
        let b = small_pill(p, if s.fix == 0 { "Fix this page" } else { "Try more" }, right, y, over);
        hits.push((b, 0, "fix"));
        right = b.x - 8.0;
    }
    if s.fix > 0 { hits.push((small_pill(p, "Undo", right, y, over), 0, "undo")) }
}

// ── the extensions ──

/// One from the Chrome Web Store, or someone's own.
pub struct Yours { pub icon: Option<crate::plat::Icon>, pub name: String, pub badge: String, /// There is something to open. The others work by themselves.
    pub opens: bool }
pub struct Kit<'a> {
    /// The ones that fit, and how many more there are.
    pub yours: &'a [Yours],
    pub rest: usize,
    /// Dark, Always allow copy and Calm YouTube: 0 off, 1 on, and in between while they slide.
    pub knobs: [f64; 3],
    /// The first two can be off for one site. None: there is no site, or it is off everywhere.
    pub here: [Option<bool>; 2],
    /// Why one of the three does nothing on this page, although it is on. Empty: it does.
    pub why: [&'a str; 3],
    /// A website is open, so the rest has something to work on.
    pub page: bool,
    pub speed: &'a str,
    pub loud: &'a str,
    /// This page can't be made louder.
    pub deaf: bool,
    pub reading: bool,
    /// Focus is on. `time` is how much is left of it, or how long it would be.
    pub focus: bool,
    pub time: &'a str,
}
pub const KIT: f64 = 344.0;
const LINE: f64 = 38.0;
/// Between the ones you added and Aphelion's own.
const APART: f64 = 10.0;
pub fn kit_height(yours: usize, rest: usize) -> f64 { 8.0 + (10 + yours + (rest > 0) as usize) as f64 * LINE + if yours > 0 { APART } else { 0.0 } + 8.0 }
/// How many of the ones you added fit in a window this high.
pub fn kit_fits(all: usize, high: f64) -> usize { let room = ((high - kit_height(1, 0) - 16.0) / LINE).floor().max(0.0) as usize + 1; if all <= room.min(8) { all } else { room.clamp(2, 8) - 1 } }
pub fn kit(p: &dyn Paint, k: &Kit, accent: Rgb, over: At) -> Vec<Spot> {
    const X: f64 = 18.0;
    let (w, right) = (KIT, KIT - X);
    sheet(p, r(0.0, 0.0, w, kit_height(k.yours.len(), k.rest)));
    let mut hits: Vec<Spot> = vec![];
    let name = |s: &str, y: f64, c: C| p.text(s, r(X, y, w - X * 2.0, LINE), 13.0, Regular, c, Left);
    let side = |s: &str, y: f64| { let sw = p.width(s, 13.0, Regular); p.text(s, r(right - sw, y, sw + 2.0, LINE), 13.0, Regular, GREY, Left) };
    // A minus, the value and a plus, ending at `right`.
    let stepper = |hits: &mut Vec<Spot>, value: &str, right: f64, y: f64, less: &'static str, more: &'static str| {
        let (b, v) = (r(right - 28.0, y + 5.0, 28.0, 28.0), r(right - 84.0, y, 56.0, LINE));
        let a = r(v.x - 28.0, y + 5.0, 28.0, 28.0);
        small_button(p, "minimize", a, over, GREY);
        p.text(value, v, 13.0, Regular, INK, Center);
        small_button(p, "plus", b, over, GREY);
        hits.extend([(a, 0, less), (b, 0, more)]);
    };
    let mut y = 8.0;
    for (i, e) in k.yours.iter().enumerate() {
        let row = r(8.0, y, w - 16.0, LINE);
        let more = r(right - 22.0, y + 5.0, 28.0, 28.0);
        let icon = r(X, y + (LINE - 18.0) / 2.0, 18.0, 18.0);
        if e.opens && glow(over, &row) > 0.0 { p.fill(row, 8.0, white(0.05)) }
        match &e.icon { Some(i) => p.picture(i, icon, 4.0), None => p.letter(&e.name, icon) }
        let side = if e.opens { &e.badge } else if e.badge.is_empty() { "Works by itself" } else { &e.badge };
        let sw = if side.is_empty() { 0.0 } else { p.width(side, 13.0, Regular) + 2.0 };
        p.text(side, r(more.x - 6.0 - sw, y, sw, LINE), 13.0, Regular, GREY, Left);
        p.text(&e.name, r(X + 28.0, y, more.x - 16.0 - sw - X - 28.0, LINE), 13.0, Regular, INK, Left);
        small_button(p, "menu", more, over, GREY);
        hits.extend([(row, i, "use"), (more, i, "yours")]);
        y += LINE;
    }
    // A plain row that leads somewhere else.
    let lead = |hits: &mut Vec<Spot>, s: &str, y: f64, what: &'static str| { let row = r(8.0, y, w - 16.0, LINE); name(s, y, if on(over, &row) { INK } else { GREY }); hits.push((row, 0, what)) };
    if k.rest > 0 { lead(&mut hits, &format!("{} more", k.rest), y, "all"); y += LINE }
    if !k.yours.is_empty() { y += APART }
    for (i, (title, what)) in [("Dark", "dark"), ("Always allow copy", "copy"), ("Calm YouTube", "calm")].into_iter().enumerate() {
        let row = r(8.0, y, w - 16.0, LINE);
        name(title, y, INK);
        switch(p, row, k.knobs[i], accent, over);
        hits.push((row, 0, what));
        if !k.why[i].is_empty() { let sw = p.width(k.why[i], 13.0, Regular); p.text(k.why[i], r(right - 46.0 - sw, y, sw + 2.0, LINE), 13.0, Regular, GREY, Left) }
        else if let Some(on) = k.here.get(i).copied().flatten() { hits.push((small_pill(p, if on { "Turn off here" } else { "Turn on here" }, right - 40.0, y, over), i, "here")) }
        y += LINE;
    }
    let ink = if k.page { INK } else { GREY };
    name("Video speed", y, ink);
    if k.page { stepper(&mut hits, k.speed, right + 6.0, y, "slower", "faster") }
    y += LINE;
    name("Louder", y, if k.deaf { GREY } else { ink });
    if k.page { if k.deaf { side("Not possible on this site", y) } else { stepper(&mut hits, k.loud, right + 6.0, y, "quieter", "louder") } }
    y += LINE;
    name("Read aloud", y, ink);
    if k.page { hits.push((small_pill(p, if k.reading { "Stop" } else { "Start" }, right, y, over), 0, "read")) }
    y += LINE;
    name("Write like a human", y, ink);
    if k.page { hits.push((small_pill(p, "Open", right, y, over), 0, "write")) }
    y += LINE;
    if k.focus { name(&format!("Focus, {} left", k.time), y, INK) } else { name("Focus", y, INK) }
    let b = small_pill(p, if k.focus { "End" } else { "Start" }, right, y, over);
    hits.push((b, 0, "focus"));
    if !k.focus { stepper(&mut hits, k.time, b.x - 6.0, y, "less", "more") }
    y += LINE;
    lead(&mut hits, "Get extensions", y, "get");
    lead(&mut hits, "Extension settings", y + LINE, "settings");
    hits
}

// ── the small spiral ──

/// How far the dots have come. It always follows something real: a connection, or a page on its way.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Gather { Apart, Coming, Whole }
struct Dot { x: f64, y: f64, z: f64, late: f64, own: f64, f: Cell<f64> }
/// A small spiral of dots, like the galaxy on the home screen. They drift apart, gather, and turn.
pub struct Swirl { dots: Vec<Dot>, turn: Cell<f64>, time: Cell<f64>, last: Cell<Option<Instant>>, since: Cell<Option<Instant>>, born: Instant }
/// Nearly whole: as far as they get until the connection really is up.
const HOLD: f64 = 0.74;
impl Swirl {
    /// Fewer dots for a smaller one. `f`: where they start, 0 apart and 1 together.
    pub fn new(radius: f64, f: f64) -> Swirl {
        let n = (460.0 * (radius / 104.0).powf(1.4)).clamp(36.0, 460.0).round();
        let mut seed = 7_u64;
        let mut rnd = || { seed = seed * 16807 % 2_147_483_647; seed as f64 / 2_147_483_647.0 };
        let dots = (0..n as usize).map(|i| {
            // Two arms, wound like the galaxy's on the home screen, and denser in the middle.
            let far = ((i as f64 + 0.5) / n).powf(1.25).max(0.02);
            let loose = (rnd() - 0.5) * (0.55 + 1.6 * (1.0 - far));
            let a = 1.7 * (far / 0.06).ln() + (i % 2) as f64 * std::f64::consts::PI + loose;
            Dot { x: far * a.cos(), y: (rnd() - 0.5) * 0.10, z: far * a.sin(), late: rnd(), own: rnd() * std::f64::consts::TAU, f: Cell::new(f) }
        }).collect();
        Swirl { dots, turn: Cell::new(0.0), time: Cell::new(0.0), last: Cell::new(None), since: Cell::new(None), born: Instant::now() }
    }
    /// Draws it around a point, moved on by the time since the last drawing. `calm`: no movement at all.
    pub fn paint(&self, p: &dyn Paint, x: f64, y: f64, radius: f64, how: Gather, calm: bool) {
        let now = Instant::now();
        let dt = self.last.replace(Some(now)).map_or(0.0, |l| (now - l).as_secs_f64().min(0.1));
        if how != Gather::Coming { self.since.set(None) } else if self.since.get().is_none() { self.since.set(Some(now)) }
        let gone = self.since.get().map_or(0.0, |s| (now - s).as_secs_f64());
        if !calm {
            self.time.set(self.time.get() + dt);
            self.turn.set(self.turn.get() + dt * if how == Gather::Coming { 0.62 } else { 0.12 });
        }
        let near = if calm { 1.0 } else { 1.0 - 0.92_f64.powf(dt * 60.0) };
        // Never there from one moment to the next.
        let shown = if calm { 1.0 } else { ((now - self.born).as_secs_f64() / 0.35).min(1.0) };
        let (sin, cos) = self.turn.get().sin_cos();
        let size = (radius / 104.0).sqrt().max(0.4);
        for d in &self.dots {
            let aim = match how { Gather::Apart => 0.0, Gather::Whole => 1.0, Gather::Coming if calm => HOLD, Gather::Coming => HOLD * ((gone / 2.9 - d.late * 0.45) / 0.55).clamp(0.0, 1.0) };
            let f = d.f.get() + (aim - d.f.get()) * near;
            d.f.set(f);
            let e = f * f * (3.0 - 2.0 * f);
            let m = 1.0 + (1.0 - e) * (0.12 + d.late * 0.62) + (1.0 - e) * 0.05 * (self.time.get() + d.own).sin();
            let (a, b) = (d.x * cos + d.z * sin, d.z * cos - d.x * sin);
            let (up, z) = (d.y * 0.77 - b * 0.64, d.y * 0.64 + b * 0.77);
            let depth = (z + 1.7) / 2.7;
            let dot = (1.0 + depth * 1.5) * size;
            p.fill(r(x + a * m * radius - dot, y + up * m * radius - dot, dot * 2.0, dot * 2.0), dot, white(((0.2 + e * 0.62) * (0.18 + depth * depth * 1.05)).min(1.0) * shown));
        }
    }
}

/// In the middle of a tab whose page takes long. `says`: what it is waiting for, when that isn't the site.
pub fn slow(p: &dyn Paint, ball: &Swirl, at: R, says: Option<&str>, calm: bool) {
    let b = slow_box(at);
    ball.paint(p, b.x + b.w / 2.0, b.y + 110.0, SLOW, Gather::Coming, calm);
    if let Some(s) = says { p.text(s, r(b.x, b.y + 214.0, b.w, 24.0), 13.0, Regular, GREY, Center) }
}
/// How large it is, and all it covers with the words under it.
pub const SLOW: f64 = 56.0;
pub fn slow_box(at: R) -> R { r(at.x + at.w / 2.0 - 120.0, at.y + at.h * 0.46 - 110.0, 240.0, 240.0) }

// ── the VPN panel ──

pub const VPN: f64 = 280.0;
const VPN_BALL: f64 = 62.0;
const PLACE: f64 = 32.0;
pub fn vpn_height(places: usize) -> f64 { 288.0 + places as f64 * PLACE + 10.0 }
pub fn vpn_ball() -> Swirl { Swirl::new(VPN_BALL, 0.0) }
/// `how`: how far the connection is. `says`: that in words.
pub fn vpn(p: &dyn Paint, ball: &Swirl, how: Gather, says: (&str, &str), places: &[(&str, &str)], picked: usize, over: At, calm: bool) -> Vec<Spot> {
    sheet(p, r(0.0, 0.0, VPN, vpn_height(places.len())));
    ball.paint(p, VPN / 2.0, 118.0, VPN_BALL, how, calm);
    p.text(says.0, r(18.0, 222.0, VPN - 36.0, 22.0), 13.5, Medium, INK, Center);
    p.text(says.1, r(18.0, 244.0, VPN - 36.0, 20.0), 13.0, Regular, GREY, Center);
    let mut hits = vec![(r(VPN / 2.0 - 90.0, 28.0, 180.0, 180.0), 0, "ball")];
    for (i, (_, name)) in places.iter().enumerate() {
        let at = r(6.0, 282.0 + i as f64 * PLACE, VPN - 12.0, PLACE);
        if i == picked { p.fill(at, 6.0, white(0.09)) } else { p.fill(at, 6.0, white(0.045 * glow(over, &at))) }
        p.text(name, at, 13.0, Regular, if i == picked { INK } else { SOFT }, Center);
        hits.push((at, i, "place"));
    }
    hits
}

// ── downloads ──

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State { Running, Done, Stopped, Failed, Gone }
pub struct File { pub name: String, pub line: String, pub part: f64, pub state: State }
pub const SHELF: f64 = 384.0;
const FILE: f64 = 52.0;
pub fn shelf_height(n: usize) -> f64 { if n == 0 { 112.0 } else { 50.0 + n as f64 * FILE + 46.0 } }
pub fn shelf(p: &dyn Paint, files: &[File], accent: Rgb, over: At) -> Vec<Spot> {
    let (w, h) = (SHELF, shelf_height(files.len()));
    sheet(p, r(0.0, 0.0, w, h));
    let mut hits = vec![];
    p.text("Downloads", r(18.0, 8.0, 200.0, 38.0), 13.5, Medium, INK, Left);
    if files.iter().any(|f| f.state != State::Running) {
        let at = r(w - 70.0, 13.0, 56.0, 28.0);
        p.text("Clear", r(at.x, at.y, at.w - 4.0, at.h), 13.0, Regular, if on(over, &at) { INK } else { GREY }, Right);
        hits.push((at, 0, "clear"));
    }
    if files.is_empty() { p.text("No downloads yet", r(18.0, 38.0, w - 36.0, 22.0), 13.0, Regular, GREY, Left) }
    for (i, f) in files.iter().enumerate() {
        let at = r(8.0, 50.0 + i as f64 * FILE, w - 16.0, FILE);
        let done = f.state == State::Done;
        if done { p.fill(at, 6.0, white(0.045 * glow(over, &at))) }
        if done { hits.push((at, i, "open")) }
        let ext = f.name.rsplit_once('.').map(|e| e.1.to_uppercase()).filter(|e| e.len() < 5);
        match ext { Some(e) => p.text(&e, r(18.0, at.y, 40.0, FILE), 12.0, Regular, GREY, Left), None => p.sign("file", r(16.0, at.y, 20.0, FILE), 17.0, GREY) }
        let keys: &[(&str, &'static str)] = match f.state { State::Running => &[("x", "stop")], State::Done => &[("folder", "show")], State::Stopped | State::Failed => &[("x", "drop"), ("reload", "retry")], State::Gone => &[("x", "drop")] };
        let mut right = w - 10.0;
        for (sign, what) in keys {
            let b = r(right - 32.0, at.y + 10.0, 32.0, 32.0);
            small_button(p, sign, b, over, GREY);
            hits.push((b, i, what));
            right -= 34.0;
        }
        let tw = right - 62.0 - 6.0;
        let run = f.state == State::Running;
        p.text(&f.name, r(62.0, at.y + if run { 4.0 } else { 7.0 }, tw, 20.0), 13.0, Medium, if f.state == State::Gone { GREY } else { INK }, Left);
        p.text(&f.line, r(62.0, at.y + if run { 22.0 } else { 26.0 }, tw, 18.0), 12.0, Regular, if f.state == State::Failed { AMBER } else { GREY }, Left);
        if run {
            let b = r(62.0, at.y + 44.0, tw, 2.0);
            p.fill(b, 1.0, white(0.1));
            p.fill(r(b.x, b.y, (b.w * f.part.clamp(0.0, 1.0)).max(2.0), b.h), 1.0, tone(accent, 1.0));
        }
    }
    let all = r(8.0, h - 42.0, w - 16.0, 34.0);
    p.text("Show all downloads", r(18.0, all.y, all.w, all.h), 13.0, Regular, if on(over, &all) { INK } else { GREY }, Left);
    hits.push((all, 0, "all"));
    hits
}
/// What kind of file it is, by its ending.
pub fn file_kind(name: &str) -> &'static str {
    let ext = name.rsplit_once('.').map_or(String::new(), |e| e.1.to_lowercase());
    match ext.as_str() {
        "zip" | "rar" | "7z" | "gz" | "tar" | "xz" | "bz2" => "Archive",
        "dmg" | "pkg" | "exe" | "msi" | "app" | "iso" | "deb" => "App",
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "heic" | "avif" | "tiff" => "Picture",
        "mp4" | "mov" | "mkv" | "webm" | "avi" | "m4v" => "Video",
        "mp3" | "wav" | "flac" | "aac" | "m4a" | "ogg" | "aiff" | "aif" | "mid" => "Sound",
        "pdf" => "PDF",
        "doc" | "docx" | "txt" | "md" | "rtf" | "pages" | "xls" | "xlsx" | "csv" | "numbers" | "ppt" | "pptx" | "key" => "Document",
        _ => "File",
    }
}
/// "12.4 MB"
pub fn bytes(n: f64) -> String {
    match n {
        n if n >= 1e9 => format!("{:.2} GB", n / 1e9),
        n if n >= 1e8 => format!("{:.0} MB", n / 1e6),
        n if n >= 1e6 => format!("{:.1} MB", n / 1e6),
        n if n >= 1e3 => format!("{:.0} KB", n / 1e3),
        n => format!("{n:.0} bytes"),
    }
}
/// "20 s left"
pub fn left(secs: f64) -> String {
    match secs {
        s if s < 60.0 => format!("{:.0} s left", s.max(1.0).ceil()),
        s if s < 3600.0 => format!("{:.0} min left", (s / 60.0).ceil()),
        s => format!("{:.0} h {:.0} min left", (s / 3600.0).floor(), (s % 3600.0 / 60.0).floor()),
    }
}

/// Which profile a tab is in: a short line under its icon. Groups have dots, so the two can't be mixed up.
fn mark(p: &dyn Paint, pic: R, c: Rgb) { p.fill(r(pic.x + pic.w / 2.0 - 5.0, pic.y + pic.h + 2.0, 10.0, 2.0), 1.0, tone(c, 1.0)) }

/// The line between two pages, or between a page and its tools.
pub fn grip(p: &dyn Paint, at: R, hot: bool) {
    let c = white(if hot { 0.5 } else { 0.2 });
    if at.w > at.h { p.fill(at.mid(32.0, 2.0), 1.0, c) } else { p.fill(at.mid(2.0, 32.0), 1.0, c) }
}

/// Laid out like the page a private window opens with.
pub fn locked(p: &dyn Paint, w: f64, h: f64, how: &str) {
    p.fill(r(0.0, 0.0, w, h), 0.0, NIGHT);
    let size = (w * 0.034).clamp(28.0, 40.0);
    let y = BAR + (h - BAR) * 0.45 - size;
    p.text("Locked", r(24.0, y, w - 48.0, size * 1.3), size, Semibold, INK, Center);
    p.text(how, r(24.0, y + size * 1.3 + 8.0, w - 48.0, 24.0), 15.0, Regular, GREY, Center);
    p.text("Press Esc three times to delete everything and close.", r(24.0, y + size * 1.3 + 48.0, w - 48.0, 20.0), 13.0, Regular, GREY, Center);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Draws nothing, but measures text like a real brush would.
    struct Blank;
    impl Paint for Blank {
        fn fill(&self, _: R, _: f64, _: C) {}
        fn line(&self, _: R, _: f64, _: f64, _: C) {}
        fn fade(&self, _: R, _: C, _: C, _: bool) {}
        fn clip(&self, _: R) {}
        fn unclip(&self) {}
        fn dim(&self, _a: f64) {}
        fn text(&self, _: &str, _: R, _: f64, _: Weight, _: C, _: Align) {}
        fn width(&self, s: &str, size: f64, _: Weight) -> f64 { s.chars().count() as f64 * size * 0.55 }
        fn shape(&self, _: &[Op], _: Option<f64>, _: C) {}
        fn picture(&self, _: &crate::plat::Icon, _: R, _: f64) {}
    }
    fn look(n: u32, pins: u32, active: u32) -> BarLook {
        let tabs = (1..=n).map(|id| TabLook { id, name: format!("Tab {id}"), group: None, icon: None, home: false, asleep: false, loud: false, muted: false, pinned: id <= pins, profile: None }).collect();
        BarLook { tabs, active, start: 88.0, web: true, ..Default::default() }
    }
    fn spot(hits: &[(R, Hit)], h: Hit) -> R { hits.iter().find(|x| x.1 == h).unwrap_or_else(|| panic!("{h:?}")).0 }
    #[test]
    fn tabs_scroll_instead_of_shrinking_away() {
        let m = Motion::default();
        m.still.set(true);
        let l = look(40, 2, 40);
        m.reveal.set(true);
        let hits = bar(&Blank, &l, 1200.0, None, &m);
        assert!(m.width.get() >= 112.0 && m.most.get() > 2000.0);
        // The active tab came into view, whole, and left of the plus button.
        let t = spot(&hits, Hit::Tab(40));
        assert!(t.w >= 112.0 && t.x + t.w <= spot(&hits, Hit::New).x, "{t:?}");
        // Pinned ones stay where they are and don't scroll.
        assert_eq!(spot(&hits, Hit::Tab(1)).x, 88.0);
        assert_eq!(spot(&hits, Hit::Tab(1)).w, 38.0);
        // What is scrolled out of sight can't be clicked.
        assert_eq!(spot(&hits, Hit::Tab(3)).w, 0.0);
        m.slide(-1e9);
        assert_eq!(m.scroll.get(), 0.0);
        let hits = bar(&Blank, &l, 1200.0, None, &m);
        assert!(spot(&hits, Hit::Tab(3)).w >= 112.0 && spot(&hits, Hit::Tab(40)).w == 0.0);
    }
    #[test]
    fn closing_tabs_keeps_the_next_close_button_under_the_mouse() {
        let m = Motion::default();
        m.still.set(true);
        bar(&Blank, &look(8, 0, 1), 1200.0, None, &m);
        let w = m.width.get();
        m.hold.set(Some(w));
        bar(&Blank, &look(5, 0, 1), 1200.0, None, &m);
        assert_eq!(m.width.get(), w);
        m.hold.set(None);
        bar(&Blank, &look(5, 0, 1), 1200.0, None, &m);
        assert!(m.width.get() > w);
    }
    #[test]
    fn the_bar_fits_every_window_width() {
        for full in [600.0, 760.0, 900.0, 1280.0, 2560.0] {
            for caption in [false, true] {
                let m = Motion::default();
                m.still.set(true);
                let l = BarLook { music: Some(true), download: Some(0.5), vpn: Some(true), tor: Some("Connecting to Tor"), login: true, reader: Some(false), video: true, caption, start: if caption { 12.0 } else { 88.0 }, ..look(12, 1, 3) };
                let hits = bar(&Blank, &l, full, None, &m);
                let (a, t) = (address_box(&l, full), address_text(&l, full));
                assert!(a.x >= spot(&hits, Hit::Reload).x + 32.0 && a.x + a.w <= spot(&hits, Hit::Vpn).x, "{full}");
                assert!(t.w > 60.0 && t.x > a.x && t.x + t.w < a.x + a.w, "{full} {t:?}");
                assert!(spot(&hits, Hit::New).x + 30.0 <= spot(&hits, Hit::Tabs).x + 0.01, "{full}");
                for (r, h) in &hits { assert!(r.x >= 0.0 && r.x + r.w <= full + 0.01, "{full} {h:?} {r:?}") }
            }
        }
    }
    #[test]
    fn the_island_is_only_as_wide_as_it_has_to_be() {
        let m = Motion::default();
        m.still.set(true);
        let mut l = BarLook { compact: true, words: "example.com".into(), web: true, ..look(3, 0, 1) };
        // Drawn once, and then asked where it is, like the window does.
        let at = |l: &mut BarLook, over: Option<Hit>| { let hits = bar(&Blank, l, 1280.0, over.as_ref(), &m); (l.isle, l.near) = m.island(); (address_box(l, 1280.0), hits) };
        let (rest, hits) = at(&mut l, None);
        assert!(rest.w < 300.0 && (rest.x + rest.w / 2.0 - 640.0).abs() < 0.6, "{rest:?}");
        assert!(!hits.iter().any(|h| h.1 == Hit::Star));
        // The star comes out when you are near, and everything else still fits.
        let (near, hits) = at(&mut l, Some(Hit::Address));
        assert!(near.w > rest.w && hits.iter().any(|h| h.1 == Hit::Star));
        for (r, h) in hits.iter().filter(|h| matches!(h.1, Hit::Star | Hit::Shield)) { assert!(r.x >= near.x && r.x + r.w <= near.x + near.w, "{h:?}") }
        // Typing takes all the room there is, like before it was an island.
        l.typing = true;
        assert_eq!(at(&mut l, None).0.w, address_most(&l, 1280.0).w);
        // And it never leaves its place, also in a small window with everything in it.
        for full in [600.0, 760.0, 900.0, 1280.0, 2560.0] {
            for over in [None, Some(Hit::Address)] {
                let mut l = BarLook { compact: true, words: "a-very-long-name-of-a-site-that-goes-on-and-on.example.com".into(), web: true, music: Some(true), download: Some(0.5), vpn: Some(true), tor: Some("Connecting to Tor"), login: true, reader: Some(false), video: true, insecure: true, loading: true, start: 12.0, caption: true, ..look(12, 1, 3) };
                let hits = bar(&Blank, &l, full, over.as_ref(), &m);
                (l.isle, l.near) = m.island();
                let (a, most, t) = (address_box(&l, full), address_most(&l, full), address_text(&l, full));
                assert!(a.x >= most.x - 0.01 && a.x + a.w <= most.x + most.w + 0.01 && t.x > a.x && t.x + t.w < a.x + a.w, "{full} {a:?} {t:?}");
                for (r, h) in &hits { assert!(r.x >= 0.0 && r.x + r.w <= full + 0.01, "{full} {h:?} {r:?}") }
            }
        }
    }
    #[test]
    fn the_light_goes_all_the_way_around_once() {
        let b = r(100.0, 50.0, 200.0, 32.0);
        // Clockwise from the middle of the top, and back there.
        for (t, x, y) in [(0.0, 200.0, 50.0), (0.25, 300.0, 66.0), (0.5, 200.0, 82.0), (0.75, 100.0, 66.0), (1.0, 200.0, 50.0)] { let p = rim_at(&b, t); assert!((p.0 - x).abs() < 0.01 && (p.1 - y).abs() < 0.01, "{t} {p:?}") }
        let m = Motion::default();
        m.dt.set(1.0 / 60.0);
        let (mut last, mut seen) = (0.0, 0.0f64);
        for i in 0..240 {
            let (part, lit, flash) = m.loading(1, i < 60, if i < 30 { 0.2 } else { 0.8 }, false);
            if i < 60 { assert!(part >= last && part < 1.0 && lit == 1.0 && flash == 0.0); last = part }
            seen = seen.max(flash);
        }
        assert!(last > 0.5 && seen > 0.9);
        // Then it is gone, and nothing keeps drawing.
        m.moving.set(false);
        assert_eq!((m.loading(1, false, 1.0, false).0, m.moving.get()), (0.0, false));
        // A page of Aphelion's own is there before anyone would see a line.
        for _ in 0..6 { assert_eq!(m.loading(1, true, 0.5, true).0, 0.0) }
        // Without motion it only shows how far it is.
        m.still.set(true);
        assert_eq!((m.loading(1, true, 0.4, false), m.loading(1, false, 1.0, false)), ((0.4, 1.0, 0.0), (0.0, 0.0, 0.0)));
    }
    #[test]
    fn everything_in_the_extensions_panel_can_be_pressed() {
        let yours: Vec<Yours> = ["Hello", "A name that is far too long for one line of the panel"].map(|n| Yours { icon: None, name: n.into(), badge: "12".into(), opens: true }).into();
        let k = |page: bool, focus: bool, deaf: bool| Kit { why: [if focus { "Already dark" } else { "" }, "", "Only on YouTube"], yours: if focus { &yours } else { &[] }, rest: focus as usize, knobs: [1.0, 0.0, 0.0], here: [page.then_some(true), None], page, speed: "1.25×", loud: "300%", deaf, reading: false, focus, time: "2 h 30 min" };
        // What is dark already has no button for turning Dark off here.
        for (page, focus, deaf, n) in [(false, false, false, 8), (true, false, false, 15), (true, true, false, 17), (true, false, true, 13)] {
            let hits = kit(&Blank, &k(page, focus, deaf), (0.0, 0.0, 1.0), None);
            assert_eq!(hits.len(), n, "{page} {focus} {deaf}");
            for (i, (at, _, what)) in hits.iter().enumerate() {
                assert!(at.x >= 8.0 && at.x + at.w <= KIT - 8.0 && at.y >= 0.0 && at.y + at.h <= kit_height(if focus { 2 } else { 0 }, focus as usize), "{what} {at:?}");
                // Nothing lies on top of it in the middle, except the small button for one site.
                let mid = (at.x + at.w / 2.0, at.y + at.h / 2.0);
                assert!(hits.iter().skip(i + 1).all(|h| h.2 == "here" || !h.0.has(mid.0, mid.1)), "{what} is covered");
            }
        }
    }
    #[test]
    fn the_extensions_panel_stays_in_the_window() {
        assert_eq!([kit_fits(0, 900.0), kit_fits(3, 900.0), kit_fits(8, 900.0), kit_fits(9, 900.0), kit_fits(40, 2000.0)], [0, 3, 8, 7, 7]);
        for high in [520.0, 600.0, 700.0, 900.0] { for all in 0..20 { let n = kit_fits(all, high); assert!(n == all || n >= 1 && kit_height(n, all - n) <= high.max(kit_height(1, 1)), "{all} {high} {n}") } }
    }
    #[test]
    fn sizes_and_times_read_well() {
        assert_eq!([512.0, 12_400.0, 12_400_000.0, 480_000_000.0, 2_100_000_000.0].map(bytes), ["512 bytes", "12 KB", "12.4 MB", "480 MB", "2.10 GB"]);
        assert_eq!([0.2, 20.0, 90.0, 4000.0].map(left), ["1 s left", "20 s left", "2 min left", "1 h 6 min left"]);
    }
}
