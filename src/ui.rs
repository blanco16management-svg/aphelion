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
    /// Whether it lays the line of light over the finished bar by itself. Then nobody has to draw it here.
    fn lays(&self, _: &Light) -> bool { false }
    /// Light around a point, brightest in the middle.
    fn glow(&self, x: f64, y: f64, size: f64, c: C) { for k in [1.0, 0.8, 0.62, 0.46, 0.32, 0.2] { self.fill(r(x - size * k, y - size * k, size * k * 2.0, size * k * 2.0), size * k, (c.0, c.1, c.2, c.3 * 0.2)) } }

    /// One of Aphelion's own icons, `size` points wide.
    fn sign(&self, name: &str, at: R, size: f64, c: C) { self.pose(name, at, size, c, Pose::REST) }
    /// The same while it moves.
    fn pose(&self, name: &str, at: R, size: f64, c: C, q: Pose) {
        let k = size / 20.0 * q.grow.max(0.0);
        let (x, y) = (at.x + at.w / 2.0 + q.dx, at.y + at.h / 2.0 + q.dy);
        // It turns around the middle of the grid, or around a part of the icon.
        let ((sin, cos), (mx, my)) = (q.turn.to_radians().sin_cos(), q.around);
        for (filled, ops) in crate::icons::get(name) {
            let ops: Vec<Op> = ops.into_iter().map(|o| o.map(|a, b| { let (a, b) = (a - mx, b - my); let (a, b) = (a * cos - b * sin + mx - 10.0, a * sin + b * cos + my - 10.0); (x + a * k, y + b * k) })).collect();
            self.shape(&ops, if filled { None } else { Some(if matches!(name, "minimize" | "maximize" | "restore") { 1.0 } else { crate::icons::LINE * k.max(0.72) }) }, c);
        }
    }
    fn letter(&self, name: &str, at: R) {
        self.fill(at, 4.0, white(0.12));
        let l: String = name.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().collect()).unwrap_or_default();
        self.text(&l, at, at.h * 0.62, Medium, SOFT, Center);
    }
}

/// How an icon stands while it moves: turned by so many degrees, so much bigger, and so many points away.
#[derive(Clone, Copy)]
pub struct Pose { pub turn: f64, pub grow: f64, pub dx: f64, pub dy: f64, pub around: (f64, f64) }
impl Pose { pub const REST: Pose = Pose { turn: 0.0, grow: 1.0, dx: 0.0, dy: 0.0, around: (10.0, 10.0) }; }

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
    Back, Forward, Reload, Star, Split, Shield, Login, Reader, Pop, Address, Music, Downloads, Vpn, Kit, Talk, Menu,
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

/// What a group is called and its color. `key`: what Aphelion knows it by, also when you call it something else.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct GroupLook { pub key: String, pub name: String, pub color: Rgb, pub open: bool }

#[derive(Default)]
pub struct BarLook {
    /// Nothing but the window's own buttons: the page takes the whole window.
    pub alone: bool,
    pub tabs: Vec<TabLook>,
    pub active: u32,
    /// The groups you gave a name or a color, and the one whose panel is open.
    pub groups: Vec<GroupLook>,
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
    /// That line is gold.
    pub gold: bool,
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
    /// The chat with whoever makes Aphelion: whether there is an answer you haven't read. None: there is no chat.
    pub talk: Option<bool>,
    /// A new version waits for a restart.
    pub update: bool,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Slot { Tab(u32), Group(String), New }
/// How the tabs are moving right now. The bar is drawn from scratch every time; this is what it remembers.
#[derive(Default)]
pub struct Motion {
    /// Since when an answer waits in the chat.
    pub news: Cell<Option<std::time::Instant>>,
    /// Tabs keep this width while the mouse is still up there closing them.
    pub hold: Cell<Option<Width>>,
    pub width: Cell<Width>,
    /// Where everything in the row of tabs is, or is going.
    pub places: RefCell<Vec<(Slot, R)>>,
    /// A group being dragged by its name, and where that is.
    pub group: RefCell<Option<(String, f64)>>,
    /// A tab being dragged, and where its left edge is.
    pub drag: Cell<Option<(u32, f64)>>,
    /// Just let go of. It stays on top until it lies in its place.
    pub landing: Cell<Option<u32>>,
    /// Jump instead of glide.
    pub still: Cell<bool>,
    seen: RefCell<HashMap<Slot, Card>>,
    /// What was in the row the last time, in order. Whatever left since then folds up in its old place.
    order: RefCell<Vec<(Slot, Option<TabLook>)>>,
    /// How far each tab is on its way to being the active one, .
    front: RefCell<HashMap<Slot, f64>>,
    /// How far each has come up into the bar. A closed one sinks out of it.
    risen: RefCell<HashMap<Slot, f64>>,
    /// How far each tab has been picked up, from 0 to 1.
    lift: RefCell<HashMap<Slot, f64>>,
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
    /// That light, and what decides how far it goes on: the tab, whether it loads, how far it is, and whether it is a page of our own.
    /// Nothing moves but the island and what is in it, and that stays in here.
    pub isle: Cell<Option<R>>,
    fed: Cell<Option<(Light, u32, bool, f64, bool)>>,
    /// The button that is held down, and one whose keyboard shortcut was just used.
    pub down: RefCell<Option<Hit>>,
    pub tapped: RefCell<Option<Hit>>,
    /// How lit each button is right now.
    lit: RefCell<HashMap<Hit, f64>>,
    acts: RefCell<HashMap<Hit, Act>>,
    pill: Cell<Option<Pill>>,
    /// How long ago you gave a page its star.
    burst: Cell<Option<f64>>,
    /// The line of light around the address just closed.
    pub met: Cell<bool>,
    /// Whether the tab in front was loading, and how far the download was.
    was: Cell<(u32, bool, f64)>,
    dt: Cell<f64>,
}
/// A line of light that runs around the address while a page loads. It closes when the page is there, flashes and goes out.
#[derive(Clone, Copy, Default)]
struct Run { tab: u32, /// How far it has come, 0 to 1. 0: there is none.
    part: f64, /// Since the page began, and since the line closed.
    since: f64, over: Option<f64>, flash: f64 }
impl Run { /// A spark that runs after the head of the line, again and again.
    fn spark(&self) -> f64 { (self.since * 0.6).fract() * self.part } }
/// The line of light the way it looks right now.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Light { /// The island it runs around.
    pub body: R, /// How far it has come, how bright it is, how much of its flash is left, and where its spark is.
    pub part: f64, pub lit: f64, pub flash: f64, pub spark: f64, pub gold: bool, /// How bright the edge of the island is without it.
    pub edge: f64 }
/// Where a tab is in the row, how wide, how fast both change, and how much of its name is there: all of it or nothing, once it rests.
#[derive(Clone, Copy, Default)]
struct Card { x: f64, w: f64, vx: f64, vw: f64, name: f64 }
/// A spring that goes a little past its goal, like the island on an iPhone.
fn bounce(x: &mut f64, v: &mut f64, to: f64, dt: f64) { swing(x, v, to, (420.0, 0.756), dt) }
/// How hard a spring pulls, and how much of its swing is held back: 1 never goes past its goal, 0 never stops.
pub type Spring = (f64, f64);
// These come from Material 3 Expressive, what Android moves with: https://m3.material.io/styles/motion/overview
/// A panel that opens. It starts this much smaller, and this many points nearer to its button.
pub const UNFOLD: (Spring, f64, f64) = ((460.0, 0.78), 0.84, 8.0);
/// How far it goes back towards its button while it closes, and how many seconds until nothing of it is left.
pub const FOLD: (f64, f64) = (0.6, 0.13);
/// Where it is on that way, from 0 to 1. It leaves slowly and gets faster.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn folded(k: f64) -> f64 { let k = k.clamp(0.0, 1.0); FOLD.0 * k * k }
/// How fast a hand moves what it holds, in points a second. What you let go of goes on that fast, and lands from there.
fn thrown(was: Option<&Card>, x: f64, dt: f64) -> f64 {
    let Some(c) = was else { return 0.0 };
    // The bar is also drawn between two pictures of the screen, and then hardly any time has passed.
    let now = (x - c.x) / dt.max(0.004);
    (c.vx + (now - c.vx) * (1.0 - (-dt * 45.0).exp())).clamp(-1400.0, 1400.0)
}
pub fn swing(x: &mut f64, v: &mut f64, to: f64, (pull, held): Spring, dt: f64) {
    let (mut left, brake) = (dt, 2.0 * held * pull.sqrt());
    while left > 0.0 { let h = left.min(0.004); *v += ((to - *x) * pull - *v * brake) * h; *x += *v * h; left -= h }
}
/// What a button is doing: how near the mouse is, how far it is pushed in, a nudge it got, and how much is missing of a new icon that pops up.
/// Every one of them with how fast it changes.
#[derive(Clone, Copy, Default)]
struct Act { hover: (f64, f64), press: (f64, f64), nudge: (f64, f64), pop: (f64, f64) }
impl Act {
    fn at_rest(&self) -> bool { [self.hover, self.press, self.nudge, self.pop].iter().all(|q| *q == (0.0, 0.0)) }
    /// Every icon has a way of its own to move.
    fn pose(&self, h: &Hit) -> Pose {
        let (hover, nudge, pop) = (self.hover.0, self.nudge.0, self.pop.0);
        let mut q = Pose { grow: 1.0 - 0.16 * self.press.0 - 0.55 * pop, ..Pose::REST };
        match h {
            Hit::Back => q.dx = -1.4 * hover - 3.5 * nudge,
            Hit::Forward => q.dx = 1.4 * hover + 3.5 * nudge,
            Hit::Tabs => q.dy = 1.4 * hover + 2.5 * nudge,
            Hit::Reload => q.turn = 40.0 * hover - 220.0 * pop,
            // These look the same again after a quarter of a turn, and the star after a fifth.
            Hit::New => q.turn = 90.0 * hover + 60.0 * nudge,
            Hit::Close(_) => q.turn = 90.0 * hover,
            Hit::Star => { q.turn = 72.0 * hover - 50.0 * pop; q.grow += 0.08 * hover - 0.35 * pop }
            Hit::Music => q.turn = -11.0 * hover - 16.0 * nudge,
            Hit::Login => q.turn = -16.0 * hover - 20.0 * nudge,
            Hit::Pop => { q.dx = 0.9 * hover; q.dy = -0.9 * hover }
            _ => q.grow += 0.09 * hover + 0.12 * nudge,
        }
        q
    }
}
/// The light behind the active tab. When you go to another one it runs there, the front end ahead of the back end, so it stretches on the way.
/// `a` and `b`: how far its left and right end still are from that tab's, and how fast that changes. So on a tab that moves it lies perfectly still.
#[derive(Clone, Copy)]
struct Pill { on: u32, a: (f64, f64), b: (f64, f64), at: R }
/// Leaves softly and lands softly, from 0 to 1.
fn soft(k: f64) -> f64 { let k = k.clamp(0.0, 1.0); k * k * (3.0 - 2.0 * k) }
impl Motion {
    /// What `BarLook` needs to know about the island before it is drawn.
    pub fn island(&self) -> (f64, f64) { (self.wide.get().0, self.near.get()) }
    fn begin(&self) {
        let now = Instant::now();
        let dt = self.last.replace(Some(now)).map_or(1.0, |t| (now - t).as_secs_f64());
        let was = self.moving.replace(false);
        self.dt.set((if was { dt } else { 1.0 / 60.0 }).min(0.05));
    }
    /// The next picture of the light, when it is all that moves. None: there is none any more, and the bar has to be drawn again.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn shine(&self) -> Option<Light> {
        let (l, tab, on, to, slow) = self.fed.get()?;
        self.begin();
        let (part, lit, flash) = self.loading(tab, on, to, slow);
        (part > 0.0).then(|| Light { part, lit, flash, spark: self.run.get().spark(), ..l })
    }
    /// How lit a button is: up to 1 under the mouse, brighter while it is pressed. It lights up fast and goes out a little slower.
    fn lit(&self, h: &Hit, over: Option<&Hit>) -> f64 {
        let held = self.down.borrow().is_some();
        let to = if self.tapped.borrow().as_ref() == Some(h) || self.down.borrow().as_ref() == Some(h) && over == Some(h) { PRESSED } else if over == Some(h) && (!held || self.drag.get().is_some()) { 1.0 } else { 0.0 };
        let up = to > self.lit.borrow().get(h).copied().unwrap_or(0.0);
        self.ease(&self.lit, h, to, 0.0, if up { 45.0 } else { 18.0 })
    }
    /// You used this button: its icon moves along.
    pub fn nudge(&self, h: &Hit) { if !self.still.get() { self.acts.borrow_mut().entry(h.clone()).or_default().nudge.1 = 34.0 } }
    /// It shows something new now, which pops up.
    pub fn pop(&self, h: &Hit) { if !self.still.get() { self.acts.borrow_mut().entry(h.clone()).or_default().pop = (1.0, 0.0) } }
    pub fn starred(&self) { if !self.still.get() { self.pop(&Hit::Star); self.burst.set(Some(0.0)) } }
    fn act(&self, h: &Hit, over: Option<&Hit>) -> Act {
        if self.still.get() { return Act::default() }
        let held = self.down.borrow().clone();
        let tapped = self.tapped.borrow().as_ref() == Some(h);
        let (hover, press) = ((over == Some(h) && held.as_ref().is_none_or(|d| d == h)) as u8 as f64, (tapped || held.as_ref() == Some(h) && over == Some(h)) as u8 as f64);
        let mut all = self.acts.borrow_mut();
        let Some(mut a) = all.get(h).copied().or_else(|| (hover + press > 0.0).then(Act::default)) else { return Act::default() };
        let dt = self.dt.get();
        for (q, to, s) in [(&mut a.hover, hover, (420.0, 0.55)), (&mut a.press, press, if press > 0.0 { (1600.0, 1.0) } else { (700.0, 0.42) }), (&mut a.nudge, 0.0, (520.0, 0.45)), (&mut a.pop, 0.0, (420.0, 0.45))] {
            swing(&mut q.0, &mut q.1, to, s, dt);
            if (q.0 - to).abs() < 0.004 && q.1.abs() < 0.08 { *q = (to, 0.0) } else { self.moving.set(true) }
        }
        if a.at_rest() { all.remove(h); } else { all.insert(h.clone(), a); }
        a
    }
    /// Where the light behind the active tab is. `at`: that tab. `loose`: it may run there, and doesn't lie in your hand.
    fn pill(&self, on: u32, at: R, loose: bool) -> R {
        let dt = self.dt.get();
        let mut q = self.pill.get().unwrap_or(Pill { on, a: (0.0, 0.0), b: (0.0, 0.0), at });
        if self.still.get() || !loose { q = Pill { on, a: (0.0, 0.0), b: (0.0, 0.0), at } }
        else if q.on != on { q = Pill { on, a: (q.at.x - at.x, q.a.1), b: (q.at.x + q.at.w - at.x - at.w, q.b.1), at } }
        // The end that goes first is the one on the side it goes to.
        let right = q.a.0 + q.b.0 < 0.0;
        let (first, second) = ((760.0, 0.82), (400.0, 0.86));
        for (q, s) in [(&mut q.a, if right { second } else { first }), (&mut q.b, if right { first } else { second })] {
            swing(&mut q.0, &mut q.1, 0.0, s, dt);
            if q.0.abs() < 0.3 && q.1.abs() < 6.0 { *q = (0.0, 0.0) } else { self.moving.set(true) }
        }
        let x = at.x + q.a.0;
        q.at = r(x, at.y, (at.x + at.w + q.b.0 - x).max(at.w.min(12.0)), at.h);
        self.pill.set(Some(q));
        q.at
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
            // Our own pages are there at once. A new tab shouldn't flash for that.
            if !slow || s.since > 0.6 { s.part += (to.max(0.06) - s.part).max(0.0) * (1.0 - (-dt * 5.0).exp()) + dt * 0.012 * (1.0 - s.part) }
            // A page that never ends has a line that stands still. Nothing has to be drawn for that.
            if s.since < 20.0 { self.moving.set(true) }
        } else if s.part > 0.0 {
            match s.over {
                None => {
                    s.part += (1.0 - s.part) * (1.0 - (-dt * 16.0).exp()) + dt * 0.4;
                    if s.part >= 0.997 { (s.part, s.over, s.flash) = (1.0, Some(0.0), 1.0); self.met.set(true) }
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
/// The colors a group can have.
pub const COLORS: [Rgb; 8] = [(1.0, 0.35, 0.52), (0.35, 0.68, 1.0), (0.45, 0.83, 0.5), (1.0, 0.67, 0.27), (0.7, 0.53, 1.0), (0.27, 0.82, 0.83), (1.0, 0.86, 0.36), (1.0, 0.48, 0.35)];
pub fn group_color(name: &str) -> Rgb {
    let known = ["Music", "Code", "School", "Shopping", "AI", "Social", "Money", "Watch"];
    COLORS[known.iter().position(|k| *k == name).unwrap_or_else(|| name.bytes().map(usize::from).sum::<usize>() % COLORS.len())]
}

const TOOL: f64 = 32.0;
/// The one color for "somebody is there", and how long an answer keeps asking for your eyes, in seconds.
const EMERALD: Rgb = (0.23, 0.82, 0.53);
pub const NEWS: f64 = 30.0;
const ROW2: f64 = ROW1 + 1.0;
/// Where the address is right now. Matches `bar`.
pub fn address_box(l: &BarLook, full: f64) -> R { let m = address_most(l, full); if l.isle > 0.0 { m.mid(l.isle.min(m.w), m.h) } else { m } }
/// All the room it can take, in the middle of the window when there is enough for that.
pub fn address_most(l: &BarLook, full: f64) -> R {
    let tools = 3.0 + [l.music.is_some(), l.download.is_some(), l.vpn.is_some(), l.talk.is_some()].iter().filter(|b| **b).count() as f64;
    let (left, right) = (10.0 + TOOL * 3.0 + 8.0, full - 10.0 - TOOL * tools - 8.0);
    let half = (full / 2.0 - left).min(right - full / 2.0).min(330.0);
    if half < 210.0 { r(left, ROW2, right - left, 32.0) } else { r(full / 2.0 - half, ROW2, half * 2.0, 32.0) }
}
/// How many buttons the address has at its right end. The star of an island comes out when you are near.
fn keys(l: &BarLook, near: f64) -> f64 { if l.web { star(l, near) + [l.reader.is_some(), l.video, l.login].iter().filter(|b| **b).count() as f64 } else { 0.0 } }
fn star(l: &BarLook, near: f64) -> f64 { if l.private { 0.0 } else if !l.starred { near } else { 1.0 } }
/// Room for what it says about Tor, and the words, unless they would leave nothing for the address.
const TOR: f64 = 146.0;
fn on_tor(l: &BarLook, full: f64) -> Option<&'static str> { l.tor.filter(|_| address_most(l, full).w - 50.0 - 29.0 * keys(l, 1.0) - TOR > 90.0) }
/// What there is beside its words, left and right: as much air to the shield as to the star.
fn sides(l: &BarLook, full: f64, near: f64) -> (f64, f64) { (if l.insecure { 120.0 } else if l.web { 42.0 } else { 38.0 }, (if l.web { 14.0 } else { 12.0 }) + 29.0 * keys(l, near) + if on_tor(l, full).is_some() { TOR } else { 0.0 }) }
pub const INVITE: &str = "Search or type a site";
/// How wide the island wants to be.
fn isle(p: &dyn Paint, l: &BarLook, full: f64, near: bool) -> f64 {
    let most = address_most(l, full).w;
    if l.typing { return most }
    let (a, b) = sides(l, full, near as u8 as f64);
    let words = p.width(if l.words.is_empty() { INVITE } else { &l.words }, 13.0, Regular) + 2.0;
    (a + words + b + if near { 16.0 } else { 0.0 } + if l.loading { 8.0 } else { 0.0 }).clamp((if l.empty { 264.0_f64 } else { 184.0 } + if near { 20.0 } else { 0.0 }).min(most), most)
}
/// The words of an island, in its middle. They keep their size while it moves, and only show as far as it goes.
pub fn address_words(p: &dyn Paint, l: &BarLook, full: f64) {
    let (a, at) = (address_box(l, full), address_text(l, full));
    let (words, c) = if l.words.is_empty() { (INVITE, GREY) } else { (&*l.words, INK) };
    let need = p.width(words, 13.0, Regular) + 2.0;
    let (left, right) = sides(l, full, l.near);
    let wide = if need + left + right <= address_most(l, full).w { need } else { at.w };
    // In the middle of the island, as long as that leaves some air on both sides. Next to a long row of buttons it would stick to them.
    let free = at.w - wide;
    let x = if free > 0.0 { (a.x + (a.w - wide) / 2.0).clamp(at.x + free * 0.25, at.x + free * 0.75) } else { at.x };
    p.clip(r(at.x, a.y, at.w.max(0.0), a.h));
    p.text(words, r(x, a.y, wide, a.h), 13.0, Regular, c, Left);
    p.unclip();
}
/// Where its text goes, clear of the buttons on both sides. When you type it begins where the names in the list below do.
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
/// The line of light: thin, brighter towards its head, which shines. When it closes, all of it flashes once. `gold`: for people on the Thanks page who like it.
pub fn light(p: &dyn Paint, l: &Light) {
    let Light { part, lit, flash, .. } = *l;
    if part <= 0.0 || lit <= 0.0 { return }
    let edge = l.body.inset(0.8);
    let tone = |a: f64| l.tone(a);
    let whole = |w: f64, a: f64| p.shape(&rim(&edge, 0.0, part), Some(w), tone(a * lit));
    if flash > 0.02 { for w in [9.0, 6.0, 3.8] { whole(w, 0.13 * flash) } }
    if part >= 1.0 { return whole(1.6 + 0.8 * flash, 1.0) }
    for (i, a) in steps().into_iter().enumerate() { p.shape(&rim(&edge, part * i as f64 / STEPS as f64, part), Some(1.6), tone(a * lit)) }
    let shine = |t: f64, size: f64, a: f64| { let (x, y) = rim_at(&edge, t); p.glow(x, y, size, tone(a * lit)) };
    shine(part, SHINE, 0.85);
    shine(l.spark, 6.0, 0.55);
}
// Each of these begins further on and lies over the ones before, so there is no seam to see.
const STEPS: usize = 18;
fn steps() -> [f64; STEPS] {
    let want = |i: usize| 0.25 + 0.75 * (i as f64 / (STEPS - 1) as f64).powf(1.5);
    std::array::from_fn(|i| if i == 0 { want(0) } else { (1.0 - (1.0 - want(i)) / (1.0 - want(i - 1))).clamp(0.0, 1.0) })
}
/// How much of the edge of the island stays while the line of light is as bright as it gets.
const DIMMED: f64 = 0.4;
impl Light {
    fn tone(&self, a: f64) -> C { if self.gold { (0.965, 0.816, 0.518, a) } else { white(a) } }
    /// The same light, laid over the finished bar by hand. Drawn like everything else it cost Windows more than all the rest of the bar,
    /// up to 165 times a second. `bits`: the picture, `wide` pixels wide and without see-through parts. `k`: pixels in a point.
    /// `on`: only from there to there, in pixels.
    #[cfg_attr(not(any(windows, test)), allow(dead_code))]
    pub fn over(&self, bits: &mut [u32], wide: usize, k: f64, on: [usize; 4]) {
        let (b, px) = (self.body.inset(0.8), 1.0 / k);
        let (q, s, cx, cy) = (b.h / 2.0, (b.w - b.h).max(0.0), b.x + b.w / 2.0, b.y + b.h / 2.0);
        let (turn, all) = (std::f64::consts::PI * q, 2.0 * (s + std::f64::consts::PI * q));
        if all <= 0.0 || self.part <= 0.0 { return }
        let c = self.tone(1.0);
        let ink = [c.2 * 255.0, c.1 * 255.0, c.0 * 255.0];
        // How much of a pixel lies on a line this wide, when the middle of the line is `d` away.
        let on_line = |d: f64, w: f64| ((w / 2.0 - d.abs()) * k + 0.5).clamp(0.0, 1.0);
        let glow = |x: f64, y: f64, at: (f64, f64), size: f64| {
            let d = ((x - at.0).powi(2) + (y - at.1).powi(2)).sqrt() / size;
            let of = |a: (f64, f64), b: (f64, f64)| a.1 + (b.1 - a.1) * (d - a.0) / (b.0 - a.0);
            if d >= 1.0 { 0.0 } else if d >= 0.6 { of((0.6, 0.13), (1.0, 0.0)) } else if d >= 0.25 { of((0.25, 0.55), (0.6, 0.13)) } else { of((0.0, 1.0), (0.25, 0.55)) }
        };
        let whole = self.part >= 1.0;
        let (start, head, spark) = (rim_at(&b, 0.0), rim_at(&b, self.part), rim_at(&b, self.spark));
        // The edge itself lies a little further out, and comes back as the light goes.
        let edge = { let (was, now) = (self.edge * DIMMED, self.edge * (1.0 - (1.0 - DIMMED) * self.lit)); 1.0 - (1.0 - now) / (1.0 - was) };
        // What the first few of the steps leave of what lies below, where only this much of a pixel is on the line.
        let steps = steps();
        let after = |n: usize, on: f64| if on <= 0.0 { 1.0 } else { steps[..n].iter().map(|a| 1.0 - a * self.lit * on).product::<f64>() };
        let full: [f64; STEPS] = std::array::from_fn(|i| after(i + 1, 1.0));
        let reach = if self.flash > 0.02 { 4.5 } else { 1.7 } + px;
        // Nothing of it is further away than this.
        let far = self.body.inset(-SHINE - 1.0);
        let [x0, y0, x1, y1] = [far.x, far.y, far.x + far.w, far.y + far.h].map(|v| (v * k).max(0.0) as usize);
        let on = [on[0].max(x0), on[1].max(y0), on[2].min(x1 + 1), on[3].min(y1 + 1)];
        for iy in on[1]..on[3].min(bits.len() / wide.max(1)) {
            let y = (iy as f64 + 0.5) * px;
            let dy = y - cy;
            for ix in on[0]..on[2].min(wide) {
                let x = (ix as f64 + 0.5) * px;
                let dx = (x - cx).abs() - s / 2.0;
                let d = if dx <= 0.0 { dy.abs() } else { (dx * dx + dy * dy).sqrt() } - q;
                let near = |p: (f64, f64), r: f64| (x - p.0).abs() < r && (y - p.1).abs() < r;
                let (by_head, by_spark) = (!whole && near(head, SHINE), !whole && near(spark, 6.0));
                if d.abs() > reach && !by_head && !by_spark { continue }
                // What is left of what lies below. All of it has one color, so the order doesn't matter.
                let mut left = 1.0;
                if d.abs() <= reach {
                    left *= 1.0 - edge * on_line(d - 0.3, 1.0);
                    if self.flash > 0.02 { for w in [9.0, 6.0, 3.8] { left *= 1.0 - 0.13 * self.flash * self.lit * on_line(d, w) } }
                    if whole { left *= 1.0 - self.lit * on_line(d, 1.6 + 0.8 * self.flash) } else {
                        let gone = match (dx <= 0.0, dy < 0.0, x >= cx) {
                            (true, true, _) => (x - cx).rem_euclid(all),
                            (true, false, _) => s / 2.0 + turn + cx + s / 2.0 - x,
                            (_, _, true) => s / 2.0 + q * dx.atan2(-dy),
                            _ => s / 2.0 + turn + s + q * dx.atan2(dy),
                        } / all;
                        left *= if gone <= self.part {
                            let (n, on) = (((gone / self.part * STEPS as f64) as usize).min(STEPS - 1), on_line(d, 1.6));
                            if on >= 1.0 { full[n] } else { after(n + 1, on) }
                        } else {
                            // Both of its ends are round.
                            let end = |p: (f64, f64)| on_line(((x - p.0).powi(2) + (y - p.1).powi(2)).sqrt(), 1.6);
                            after(STEPS, end(head)).min(after(1, end(start)))
                        };
                    }
                }
                if by_head { left *= 1.0 - 0.85 * self.lit * glow(x, y, head, SHINE) }
                if by_spark { left *= 1.0 - 0.55 * self.lit * glow(x, y, spark, 6.0) }
                if left >= 1.0 { continue }
                let p = &mut bits[iy * wide + ix];
                let mix = |i: usize| ((*p >> (8 * i) & 0xff) as f64 * left + ink[i] * (1.0 - left) + 0.5) as u32;
                *p = 0xff00_0000 | mix(2) << 16 | mix(1) << 8 | mix(0);
            }
        }
    }
}

impl BarLook {
    fn group(&self, key: &str) -> GroupLook { self.groups.iter().find(|g| g.key == key).cloned().unwrap_or_else(|| GroupLook { key: key.into(), name: key.into(), color: group_color(key), open: false }) }
}
/// From this width on a tab shows its name, and from this one on how to close it too.
const NAMED: f64 = 54.0;
const CLOSED: f64 = 80.0;
/// A title without the name of its site at the end, for when there is no room for both. The picture says that already.
fn brief(name: &str) -> Option<&str> {
    let at = [" | ", " - ", " – ", " — ", " · ", " • "].iter().filter_map(|s| name.rfind(s)).max()?;
    Some(name[..at].trim_end()).filter(|s| s.chars().count() > 2)
}
/// How wide everything in the row of tabs is. Everything always fits: tabs get narrower the more there are, the names of
/// groups give way down to their dots first, and the active tab stays wide enough to read and close.
/// Most tabs, the active one, and what lies between them.
type Width = (f64, f64, f64);
struct Fit { tab: f64, active: f64, gap: f64, dot: f64, /// No name of a group is wider than this.
    names: f64 }
impl Fit {
    const WIDEST: f64 = 212.0;
    /// `n`: how many tabs, `any`: the active one is among them. `names`: how wide the names of the groups would like to be.
    /// `hold`: no wider than this.
    fn new(room: f64, n: usize, any: bool, names: &[f64], hold: Option<Width>) -> Fit {
        let (count, g) = (n.max(1) as f64, names.len() as f64);
        let dot = 20.0_f64.min(room * 0.3 / g.max(1.0));
        let free = |gap: f64| room - gap * (count + g * 3.0);
        // Every name in full, or else the long ones give way until all of them fit. When that would leave only pieces of them,
        // there are just the dots, and more room for the tabs.
        let given = free(4.0) - count * 28.0;
        let mut long = names.to_vec();
        long.sort_by(f64::total_cmp);
        let (mut names, mut left, mut more) = (f64::MAX, given, g);
        for w in &long { if *w * more > left { names = left / more; break } left -= w; more -= 1.0 }
        if names < 72.0 { names = 0.0 }
        let taken: f64 = long.iter().map(|w| w.min(names).max(dot)).sum();
        // With many tabs there is less room between them, too.
        let gap = hold.map_or(4.0, |h| h.2).min(1.0 + ((free(4.0) - taken) / count - 12.0).max(0.0) / 10.0).min(room * 0.2 / (count + g * 3.0));
        let left = (free(gap) - taken).max(1.0);
        let each = (left / count).min(Self::WIDEST);
        let (mut tab, mut active) = (each, each);
        if any && n > 1 && each < 176.0 {
            // Room to read its name, as long as the others can still show their picture. With very many it only stays wide enough to close.
            let least = (left - (count - 1.0) * 14.0).clamp(92.0_f64.min(room * 0.35), 132.0);
            active = (left - (count - 1.0) * 34.0).min(176.0).max(least).max(each);
            tab = (left - active) / (count - 1.0);
        }
        if let Some(h) = hold { (tab, active) = (tab.min(h.0), active.min(h.1)) }
        Fit { tab, active, gap, dot, names }
    }
    fn name(&self, wide: f64) -> f64 { wide.min(self.names).max(self.dot) }
}

/// Another page comes in from this far, and this quickly. It never goes past its place: its edge would show.
pub const ASIDE: f64 = 24.0;
pub const GLIDE: Spring = (560.0, 1.0);

/// Draws the bar and returns what can be clicked. Later entries lie on top.
pub fn bar(p: &dyn Paint, l: &BarLook, full: f64, over: Option<&Hit>, m: &Motion) -> Vec<(R, Hit)> {
    let lit = |h: &Hit| m.lit(h, over);
    let mut hits = vec![];
    backdrop(p, full, BAR, 0.0, &l.back_drop);
    if l.alone { return if l.caption { caption(p, full, l.zoomed, over, m.down.borrow().as_ref()) } else { hits } }
    let blue = tone(l.accent, 1.0);
    m.begin();
    if l.talk != Some(true) { m.news.set(None) }

    // Row 1: pinned tabs, then groups and tabs. Every one of them is always there.
    const Y: f64 = 8.0;
    const H: f64 = 28.0;
    const PILL: f64 = H / 2.0;
    const PIN: f64 = 38.0;
    let mut names: Vec<&str> = vec![];
    let mut row: Vec<(Option<usize>, Option<&TabLook>)> = vec![];
    for t in l.tabs.iter().filter(|t| !t.pinned) {
        if let Some(g) = &t.group && !names.contains(&&**g) { names.push(g); row.push((Some(names.len() - 1), None)) }
        row.push((None, Some(t)));
    }
    let looks: Vec<GroupLook> = names.iter().map(|g| l.group(g)).collect();
    let pins: Vec<&TabLook> = l.tabs.iter().filter(|t| t.pinned).collect();
    let pinned = if pins.is_empty() { 0.0 } else { pins.len() as f64 * (PIN + 4.0) + 6.0 };
    let end = if l.caption { 138.0 + 10.0 } else { 10.0 };
    // Private windows say so, before anything else.
    let word = if l.private { p.width("Private", 12.5, Medium) + 18.0 } else { 0.0 };
    if l.private { p.text("Private", r(l.start + 4.0, Y, word, H), 12.5, Medium, SOFT, Left) }
    let start = l.start + word;
    let left = start + pinned;
    let room = (full - left - end - TOOL * 2.0 - 4.0).max(60.0);
    let wide: Vec<f64> = looks.iter().map(|g| (p.width(&g.name, 12.5, Medium) + 37.0).min(170.0)).collect();
    let fit = Fit::new(room, l.tabs.len() - pins.len(), row.iter().any(|q| q.1.is_some_and(|t| t.id == l.active)), &wide, m.hold.get());
    m.width.set((fit.tab, fit.active, fit.gap));
    // Where everything belongs, counted from the first tab.
    let mut x = 0.0;
    let mut spots: Vec<(f64, f64)> = Vec::with_capacity(row.len());
    for (i, (name, t)) in row.iter().enumerate() {
        let w = match (name, t) { (Some(g), _) => fit.name(wide[*g]), (_, Some(t)) if t.id == l.active => fit.active, _ => fit.tab };
        // A little more room around a group than in it.
        let of = |i: usize| row[i].1.and_then(|t| t.group.as_deref()).or(row[i].0.map(|g| names[g]));
        if i > 0 && of(i) != of(i - 1) { x += fit.gap }
        spots.push((x, w));
        x += w + fit.gap;
    }
    let from = left;
    // Each one glides from where it was last drawn. Hits are where it is going.
    let first = m.seen.borrow().is_empty();
    let seen: RefCell<HashMap<Slot, Card>> = RefCell::default();
    let was = m.seen.borrow().clone();
    let still = m.still.get();
    // `new`: where one starts that wasn't there before.
    // A name comes and goes in its own time, however slowly the tab gets wider.
    let called = |s: &Slot, w: f64| {
        let to = if w >= NAMED { 1.0 } else { 0.0 };
        if still || first { return to }
        let (now, step) = (was.get(s).map_or(0.0, |c| c.name), m.dt.get() / 0.18);
        if now != to { m.moving.set(true) }
        if to > now { (now + step).min(to) } else { (now - step).max(to) }
    };
    let glide = |s: Slot, to: (f64, f64), new: Option<(f64, f64)>| {
        let mut c = was.get(&s).copied().unwrap_or_else(|| { let (x, w) = if first { to } else { new.unwrap_or((to.0, 0.0)) }; Card { x, w, ..Card::default() } });
        let name = called(&s, to.1);
        if still { c = Card { x: to.0, w: to.1, ..Card::default() } } else {
            const LIVELY: Spring = (620.0, 0.8);
            swing(&mut c.x, &mut c.vx, to.0, LIVELY, m.dt.get());
            // One that folds up may not swing: it would be there again.
            swing(&mut c.w, &mut c.vw, to.1, if to.1 > 0.0 { LIVELY } else { (620.0, 1.0) }, m.dt.get());
            c.w = c.w.max(0.0);
            if (c.x - to.0).abs() < 0.3 && (c.w - to.1).abs() < 0.3 && c.vx.abs() < 6.0 && c.vw.abs() < 6.0 { c = Card { x: to.0, w: to.1, ..Card::default() } } else { m.moving.set(true) }
        }
        c.name = name;
        seen.borrow_mut().insert(s, c);
        (c.x, c.w)
    };
    let strip = r(left - 3.0, 0.0, room + 8.0, ROW1);
    // Springs go a little past their goal. At the end of the row there is no room for that: what comes there gets
    // softly narrower, so its end stays round instead of being cut off.
    let whole = |at: R| {
        let (stop, soft) = (left + room, 2.0);
        let past = at.x + at.w - stop;
        if past <= 0.0 { return at }
        let end = stop + soft * (1.0 - (-past / soft).exp());
        let x = at.x.min(end);
        r(x, at.y, end - x, at.h)
    };
    let slots: Vec<Slot> = row.iter().map(|(name, tab)| match (name, tab) { (Some(i), _) => Slot::Group(names[*i].into()), (_, Some(t)) => Slot::Tab(t.id), _ => Slot::New }).collect();
    // What is in your hand is where your hand is, and lands from there. A group brings its tabs.
    let carried = m.group.borrow().clone();
    let hand = |i: usize| -> Option<f64> {
        let inside = |x: f64, w: f64| x.clamp(left, (left + room - w).max(left));
        if let (Slot::Tab(id), Some((held, x))) = (&slots[i], m.drag.get()) && *id == held { return Some(inside(x, spots[i].1)) }
        let (g, x) = carried.as_ref()?;
        let head = slots.iter().position(|s| matches!(s, Slot::Group(n) if n == g))?;
        let mine = i == head || row[i].1.is_some_and(|t| t.group.as_ref() == Some(g));
        let last = (0..row.len()).rfind(|j| row[*j].1.is_some_and(|t| t.group.as_ref() == Some(g))).unwrap_or(head);
        mine.then(|| inside(*x, spots[last].0 + spots[last].1 - spots[head].0) + spots[i].0 - spots[head].0)
    };
    let shown: Vec<R> = slots.iter().zip(&spots).enumerate().map(|(i, (s, to))| {
        if let Some(x) = hand(i) {
            let vx = if still { 0.0 } else { thrown(was.get(s), x - from, m.dt.get()) };
            // Drawn on until the hand really rests, or a tab you hold still for a while would fly off.
            if vx.abs() > 12.0 { m.moving.set(true) }
            let name = called(s, to.1);
            seen.borrow_mut().insert(s.clone(), Card { x: x - from, w: to.1, vx, vw: 0.0, name });
            return r(x, Y, to.1, H)
        }
        // A group grows out of its first tab.
        let new = row[i].0.and_then(|g| l.tabs.iter().find(|t| t.group.as_deref() == Some(names[g]) && was.contains_key(&Slot::Tab(t.id)))).map(|t| (was[&Slot::Tab(t.id)].x, 0.0));
        let (x, w) = glide(s.clone(), *to, new);
        whole(r(from + x, Y, w, H))
    }).collect();
    *m.places.borrow_mut() = slots.iter().cloned().zip(spots.iter().map(|s| r(left + s.0, Y, s.1, H))).collect();
    // Tabs that were closed fold up between their neighbors.
    let mut order: Vec<(Slot, Option<TabLook>)> = slots.iter().cloned().zip(row.iter().map(|q| q.1.cloned())).collect();
    let mut gone: Vec<(TabLook, R)> = vec![];
    let (mut next, mut after) = (0.0, 0);
    for (s, t) in m.order.take() {
        if let Some(i) = slots.iter().position(|q| *q == s) {
            next = spots[i].0 + spots[i].1 + fit.gap;
            after = order.iter().position(|q| q.0 == s).map_or(0, |i| i + 1);
        } else if let Some(t) = t.filter(|t| !pins.iter().any(|p| p.id == t.id)) {
            let (x, w) = glide(s.clone(), (next, 0.0), None);
            let at = whole(r(from + x, Y, w, H));
            // The last one has nobody behind it who takes its place, so it is gone as soon as there is no room for its picture.
            if w < 1.0 || at.w < 1.0 { continue }
            gone.push((t.clone(), at));
            order.insert(after, (s, Some(t)));
            after += 1;
        }
    }
    *m.order.borrow_mut() = order;
    let plus = glide(Slot::New, (x.min(room + fit.gap), 30.0), None).0;
    // Pressing between two tabs is pressing one of them. Only what is really empty moves the window.
    // With the whole screen to itself the mouse stops at its edge, so the tabs reach up to there, and the first one into the corner.
    // Otherwise the last bit is for making the window larger.
    let above = if l.zoomed { 0.0 } else { 3.0 };
    let tall = |x: f64, w: f64| r(x, above, w, ROW1 - above);
    let corner = |at: R, first: bool| if first && l.zoomed && start < 40.0 { r(0.0, at.y, at.x + at.w, at.h) } else { at };
    let reach = |i: usize| {
        let a = if i > 0 { (spots[i - 1].0 + spots[i - 1].1 + spots[i].0) / 2.0 } else { spots[i].0 - 3.0 };
        let b = spots.get(i + 1).map_or(spots[i].0 + spots[i].1 + fit.gap, |n| (spots[i].0 + spots[i].1 + n.0) / 2.0);
        corner(tall(left + a, b - a).cut(&strip), i == 0 && pins.is_empty())
    };

    // The group in your hand covers what is under it, so there the active tab has its own light.
    let tray_held = Cell::new(false);
    // `whole`: where a press belongs to it.
    let tab = |t: &TabLook, at: R, lifted: f64, hits: &mut Vec<(R, Hit)>, to: R, whole: R| {
        let front = m.ease(&m.front, &Slot::Tab(t.id), (t.id == l.active) as u8 as f64, if first { 1.0 } else { 0.0 }, 28.0);
        let here = l.tabs.iter().any(|q| q.id == t.id);
        let risen = m.ease(&m.risen, &Slot::Tab(t.id), here as u8 as f64, if first || !here { 1.0 } else { 0.0 }, if here { 13.0 } else { 20.0 });
        let at = R { y: at.y + 11.0 * (1.0 - risen).powi(2), ..at };
        let half = Some(t.id) == l.half;
        let (own, closing, sound) = (lit(&Hit::Tab(t.id)), lit(&Hit::Close(t.id)), lit(&Hit::Sound(t.id)));
        let hover = own.max(closing).max(sound).min(1.0);
        // In your hand, or passing over others: solid, so nothing shines through.
        if lifted > 0.0 {
            // It comes off the bar a little, so it throws a shadow.
            for d in [3.0, 2.0, 1.0] { p.fill(r(at.x - d, at.y + 1.0 - d * 0.5, at.w + 2.0 * d, at.h + d * 1.5), PILL + d, (0.0, 0.0, 0.0, 0.11 * lifted.min(1.0))) }
            p.fill(at.inset(-0.8 * lifted), PILL + 0.8, (0.1 + 0.03 * lifted, 0.102 + 0.031 * lifted, 0.108 + 0.032 * lifted, lifted.min(1.0)))
        }
        let rest = (if half { 0.08_f64 } else { 0.0 }).max(0.055 * hover);
        // It comes and goes softly. Only getting narrower changes nothing about that.
        let life = (at.w / to.w.min(fit.tab).clamp(1.0, 60.0)).clamp(0.0, 1.0);
        let round = PILL.min(at.w / 2.0);
        p.dim(life);
        // One you hold gives a little.
        let held = m.act(&Hit::Tab(t.id), over).press.0;
        let body = at.inset(0.9 * held.clamp(-1.0, 1.0) * (1.0 - lifted));
        // In your hand it carries its own light. Otherwise that runs from tab to tab, and is under all of them already.
        let own = if tray_held.get() { front } else { front * lifted };
        let under = rest * (1.0 - front);
        if under + own > 0.0 { p.fill(body, round, white(under + (0.14 - under) * own)) }
        hits.push((whole, Hit::Tab(t.id)));
        // The picture stays as long as there is any room, and gets smaller at the very end.
        let size = (at.w - 4.0).clamp(4.0, 16.0);
        // Without room for its name the picture stands in the middle, so all of them are equally far apart.
        let mid = (at.w - size) / 2.0;
        let said = seen.borrow().get(&Slot::Tab(t.id)).map_or(1.0, |c| c.name);
        // A narrow one keeps less air at its sides, so more of its name can be read.
        let edge = |w: f64| 8.0 + 4.0 * ((w - NAMED) / 34.0).clamp(0.0, 1.0);
        let pad = mid + (edge(at.w).min(mid) - mid) * soft(said * 1.4);
        let pic = if t.pinned { at.mid(17.0, 17.0) } else { r(at.x + pad, at.y + (H - size) / 2.0, size, size) };
        let tight = at.w < 34.0;
        if tight { p.clip(at) }
        // One that sleeps has a dim picture, until you come near.
        if t.asleep { p.dim(life * (0.45 + 0.55 * hover.max(front))) }
        if t.home {
            p.sign("aphelion", pic, size.min(14.5), blend(GREY, INK, front));
        } else if let Some(i) = &t.icon {
            site_icon(p, i, pic);
        } else {
            p.letter(&t.name, pic);
        }
        p.dim(life);
        if let Some(c) = t.profile && size > 12.0 { mark(p, pic, c) }
        if tight { p.unclip() }
        let loud = t.loud || t.muted;
        // Room for buttons and words: none in a narrow tab, which has its sound on its picture instead.
        let broad = !t.pinned && at.w >= 92.0;
        if loud && !broad && at.w > 18.0 {
            let dot = if t.pinned { r(at.x + at.w - 16.0, at.y + 1.0, 15.0, 15.0) } else { r(pic.x + size - 7.0, at.y + 1.0, 14.0, 14.0) };
            p.fill(dot, dot.w / 2.0, NIGHT);
            p.sign(if t.muted { "mute" } else { "sound" }, dot, 10.5, if t.muted { RED } else { INK });
        }
        if !t.pinned {
            // Buttons in a tab: as high as the tab for the mouse, a smaller circle for the eye.
            let place = |n: f64| r(at.x + at.w - 2.0 - 28.0 * n, at.y, 28.0, H);
            let there = |n: f64| r(to.x + to.w - 2.0 - 28.0 * n, Y, 28.0, H).cut(&strip);
            if loud && broad {
                let s = place(2.0);
                if sound > 0.0 { p.fill(s.mid(20.0, 20.0), 10.0, white(0.1 * sound)) }
                p.sign(if t.muted { "mute" } else { "sound" }, s, 14.0, if t.muted { RED } else { blend(GREY, INK, sound.max(front * 0.6)) });
                hits.push((there(2.0), Hit::Sound(t.id)));
            }
            // Too narrow for a button of its own: closing it takes a click in the middle, or being the active one.
            let close = if to.w >= CLOSED { front.max(hover) } else { 0.0 };
            // In a wide tab the title keeps clear of the buttons all the time, so nothing in it moves when they show.
            let clear = close.max(((at.w - 92.0) / 40.0).clamp(0.0, 1.0));
            let quiet = if t.asleep { tone((GREY.0, GREY.1, GREY.2), 0.7) } else { GREY };
            // While it moves, the words keep their length and only show as far as there is room.
            let words = |w: f64| w - edge(w) - 23.0 - (edge(w) * 1.75 - 12.0) - 21.0 * clear - if loud && w >= 92.0 { 26.0 } else { 0.0 };
            let (now, most) = (words(at.w), words(at.w.max(to.w)));
            // A title of two letters says nothing.
            if said > 0.0 && now > 4.0 {
                p.dim(life * (said * 1.6 - 0.6).clamp(0.0, 1.0));
                let x = at.x + edge(at.w) + 23.0;
                let cut = most - now > 0.5;
                if cut { p.clip(r(x, at.y, now, H)) }
                let name = brief(&t.name).filter(|_| p.width(&t.name, 12.5, Medium) > most).unwrap_or(&t.name);
                let c = blend(blend(quiet, SOFT, hover), INK, front);
                let full = p.width(name, 12.5, Medium);
                if full <= most || most > 64.0 { p.text(name, r(x, at.y, most, H), 12.5, Medium, c, Left) } else {
                    // Three dots would take the place of two letters here, so the name fades out instead.
                    let ends = [0.0, most - 12.0, most - 8.0, most - 4.0, most].map(|k: f64| ((x + k.max(0.0)) * 2.0).round() / 2.0);
                    for (i, k) in [1.0, 0.72, 0.44, 0.18].iter().enumerate() {
                        if ends[i + 1] <= ends[i] { continue }
                        p.clip(r(ends[i], at.y, ends[i + 1] - ends[i], H));
                        p.text(name, r(x, at.y, full + 2.0, H), 12.5, Medium, (c.0, c.1, c.2, c.3 * k), Left);
                        p.unclip();
                    }
                }
                if cut { p.unclip() }
                p.dim(life);
            }
            if close > 0.0 {
                let c = place(1.0);
                let a = m.act(&Hit::Close(t.id), over);
                if closing > 0.0 { let d = 20.0 * (0.7 + 0.3 * a.hover.0); p.fill(c.mid(d, d), d / 2.0, white(0.1 * closing)) }
                let ink = blend(GREY, INK, closing);
                p.pose("x", c, 12.5, (ink.0, ink.1, ink.2, ink.3 * close), a.pose(&Hit::Close(t.id)));
                hits.push((there(1.0), Hit::Close(t.id)));
            }
        }
        p.dim(1.0);
    };

    // The light behind the active one: under every tab, over the trays.
    let ahead = row.iter().position(|q| q.1.is_some_and(|t| t.id == l.active)).map(|i| {
        let away = (shown[i].x - left - spots[i].0).abs() > 0.5;
        whole(m.pill(l.active, shown[i], m.drag.get().is_none_or(|d| d.0 != l.active) && !(m.landing.get() == Some(l.active) && away) && carried.is_none()))
    });
    let light_up = |at: R| p.fill(at, PILL.min(at.w / 2.0), white(0.14));
    let (mut seen_pin, mut held_pin): (Option<(&TabLook, R)>, Option<(u32, f64)>) = (None, None);
    let pin_at: Vec<R> = pins.iter().enumerate().map(|(i, t)| match m.drag.get().filter(|d| d.0 == t.id) {
        Some((_, x)) => r(x, Y, PIN, H),
        None => { let (x, w) = glide(Slot::Tab(t.id), (i as f64 * (PIN + 4.0), PIN), None); r(start + x, Y, w, H) }
    }).collect();
    let pin = pins.iter().position(|t| t.id == l.active).map(|i| m.pill(l.active, pin_at[i], m.drag.get().is_none_or(|d| d.0 != l.active)));
    // What is of it between the pinned ones, which lie outside the row.
    if let Some(at) = ahead.or(pin).filter(|a| a.x < strip.x) { p.clip(r(0.0, 0.0, strip.x, ROW1)); light_up(at); p.unclip() }
    for (i, t) in pins.iter().enumerate() {
        let to = (i as f64 * (PIN + 4.0), PIN);
        m.places.borrow_mut().push((Slot::Tab(t.id), r(start + to.0, Y, PIN, H)));
        // The last one reaches as far as the others begin.
        let (from, till) = (start + to.0 - 2.0, start + to.0 + PIN + 2.0);
        let there = corner(tall(from, if i + 1 == pins.len() { till.max(strip.x) } else { till } - from), i == 0);
        if let Some((_, x)) = m.drag.get().filter(|d| d.0 == t.id) { seen_pin = Some((*t, r(x, Y, PIN, H))); held_pin = Some((t.id, x - start)); hits.push((there, Hit::Tab(t.id))); continue }
        let at = pin_at[i];
        tab(t, at, 0.0, &mut vec![], at, at);
        hits.push((there, Hit::Tab(t.id)));
    }
    if let Some((t, at)) = seen_pin { tab(t, at, 1.0, &mut vec![], at, at) }
    p.clip(strip);
    // Every group lies in a tray of its color, from its name to its last tab.
    let tray = |g: usize, solid: bool| {
        let mine = (0..row.len()).filter(|i| row[*i].0 == Some(g) || row[*i].1.is_some_and(|t| t.group.as_deref() == Some(names[g]) && m.drag.get().is_none_or(|d| d.0 != t.id))).map(|i| shown[i]);
        let mine = mine.chain(gone.iter().filter(|q| q.0.group.as_deref() == Some(names[g])).map(|q| q.1));
        let (a, b) = mine.fold((f64::MAX, f64::MIN), |(a, b), r| (a.min(r.x), b.max(r.x + r.w)));
        let d = (fit.gap / 2.0).min(2.0);
        let at = r(a - d, Y - 2.0, b - a + 2.0 * d, H + 4.0);
        let round = (PILL + 2.0).min(at.w / 2.0);
        if solid { p.fill(at, round, (0.085, 0.087, 0.093, 1.0)) }
        p.fill(at, round, tone(looks[g].color, 0.13));
    };
    let last_group = carried.as_ref().and_then(|c| names.iter().position(|n| *n == c.0));
    for g in (0..names.len()).filter(|g| Some(*g) != last_group) { tray(g, false) }
    if let Some(at) = ahead.or(pin).filter(|a| a.x + a.w > strip.x) { light_up(at) }
    for (t, at) in gone.iter().rev() { tab(t, *at, 0.0, &mut vec![], r(at.x, at.y, fit.tab, at.h), *at) }
    let name = |g: usize, i: usize, hits: &mut Vec<(R, Hit)>| {
        let (at, q) = (shown[i], &looks[g]);
        let h = Hit::Group(q.key.clone());
        let glow = lit(&h).max(q.open as u8 as f64);
        if glow > 0.0 { p.fill(at, PILL.min(at.w / 2.0), tone(q.color, 0.16 * glow)) }
        // Its dot opens up to an arrow when you are near: there is more under it.
        let dot = r(at.x + (at.w / 2.0 - 3.5).min(11.0), Y + 10.5, 7.0, 7.0);
        if glow < 1.0 { p.fill(dot.inset(glow * 2.0), 3.5, tone(q.color, 1.0 - glow.min(1.0))) }
        let open = m.ease(&m.front, &Slot::Group(q.key.clone()), q.open as u8 as f64, 0.0, 16.0);
        if glow > 0.0 { p.pose("down", dot.mid(20.0, 20.0), 11.0, tone(q.color, glow.min(1.0)), Pose { turn: -180.0 * open, dy: 1.2 * m.act(&h, over).hover.0 * (1.0 - open), ..Pose::REST }) }
        let words = at.w - 24.0 - 8.0;
        if words > 5.0 {
            p.dim(((words - 5.0) / 14.0).min(1.0));
            let ink = |v: f64| 0.45 + 0.55 * v;
            p.text(&q.name, r(at.x + 24.0, Y, words, H), 12.5, Medium, tone((ink(q.color.0), ink(q.color.1), ink(q.color.2)), 1.0), Left);
            p.dim(1.0);
        }
        hits.push((reach(i), h));
    };
    let mut last = None;
    let lift = |id: u32, up: bool| m.ease(&m.lift, &Slot::Tab(id), up as u8 as f64, 0.0, if up { 40.0 } else { 16.0 });
    for (i, (g, t)) in row.iter().enumerate() {
        // The group in your hand comes last, on top of the others.
        if last_group.is_some_and(|c| *g == Some(c) || t.is_some_and(|t| t.group.as_deref() == Some(names[c]))) { continue }
        if let Some(g) = g { name(*g, i, &mut hits) }
        let Some(t) = t else { continue };
        let (at, to) = (shown[i], r(left + spots[i].0, Y, spots[i].1, H));
        if m.drag.get().is_some_and(|d| d.0 == t.id) { last = Some((*t, at, to, i)); continue }
        let away = (at.x - to.x).abs();
        if m.landing.get() == Some(t.id) { if away > 0.5 { last = Some((*t, at, to, i)); continue } m.landing.set(None) }
        // One that goes a long way passes over the others instead of through them. One you set down sinks back into the bar.
        tab(t, at, (away / (fit.active * 0.6) - 0.6).clamp(0.0, 1.0).max(lift(t.id, false)), &mut hits, to, reach(i));
    }
    if let Some(c) = last_group {
        tray(c, true);
        tray_held.set(true);
        for (i, (g, t)) in row.iter().enumerate() {
            if *g == Some(c) { name(c, i, &mut hits) }
            if let Some(t) = t.filter(|t| t.group.as_deref() == Some(names[c])) { tab(t, shown[i], 0.0, &mut hits, r(left + spots[i].0, Y, spots[i].1, H), reach(i)) }
        }
    }
    if let Some((t, at, to, i)) = last { tab(t, at, lift(t.id, true), &mut hits, to, reach(i)) }
    p.unclip();
    if let Some((id, x)) = held_pin { seen.borrow_mut().insert(Slot::Tab(id), Card { x, w: PIN, ..Card::default() }); }
    *m.seen.borrow_mut() = seen.into_inner();

    let mut button = |name: &str, at: R, h: Hit, size: f64, c: C| {
        let off = c == FAINT;
        let (glow, a) = if off { m.acts.borrow_mut().remove(&h); (0.0, Act::default()) } else { (lit(&h), m.act(&h, over)) };
        halo(p, at, 28.0, glow, &a);
        let ink = if c == GREY { blend(c, INK, glow) } else { c };
        // A cross that stood askew would be a plus.
        let q = if name == "x" { Pose { turn: 90.0 * a.hover.0 - 90.0 * a.pop.0, ..a.pose(&h) } } else { a.pose(&h) };
        // Only the part that does something moves: the arrow of the download, and the plus of the extensions.
        let (still, quick, around) = match name { "download" => ("download-tray", "download-arrow", (10.0, 10.0)), "kit" => ("kit-boxes", "kit-plus", (14.0, 14.0)), _ => ("", name, (10.0, 10.0)) };
        if !still.is_empty() {
            let (hover, nudge) = (a.hover.0, a.nudge.0);
            p.pose(still, at, size, ink, Pose { grow: 1.0 - 0.16 * a.press.0, ..Pose::REST });
            p.pose(quick, at, size, ink, if name == "kit" { Pose { turn: 90.0 * hover + 60.0 * nudge, grow: 1.0 - 0.16 * a.press.0, around, ..Pose::REST } } else { Pose { dy: 1.2 * hover + 2.4 * nudge - 7.0 * a.pop.0, grow: 1.0 - 0.16 * a.press.0, ..Pose::REST } });
        } else { p.pose(quick, at, size, ink, q) }
        hits.push((at, h));
    };
    // Right behind the last tab, also while that one still grows or folds up.
    let last = shown.iter().chain(gone.iter().map(|g| &g.1)).map(|r| r.x + r.w + fit.gap - left).fold(0.0, f64::max);
    let plus = plus.max(last.min(room + fit.gap));
    button("plus", r(left + plus, Y, 30.0, H), Hit::New, 16.0, GREY);
    button("down", r(full - end - 30.0, Y, 30.0, H), Hit::Tabs, 15.0, if l.listing { INK } else { GREY });

    // Row 2: buttons and address, each on an island of its own.
    let tools = 3.0 + [l.music.is_some(), l.download.is_some(), l.vpn.is_some(), l.talk.is_some()].iter().filter(|b| **b).count() as f64;
    for b in [r(8.0, ROW2, TOOL * 3.0 + 4.0, 32.0), r(full - 12.0 - TOOL * tools, ROW2, TOOL * tools + 4.0, 32.0)] { p.fill(b, 16.0, white(0.045)) }
    let dim = |on: bool| if on { GREY } else { FAINT };
    let spot = |i: f64| r(10.0 + TOOL * i, ROW2, TOOL, 32.0);
    button("back", spot(0.0), Hit::Back, 18.0, dim(l.back));
    button("forward", spot(1.0), Hit::Forward, 18.0, dim(l.forward));
    // The page is there, or on its way: the other icon turns in. A download that starts drops in as well.
    let (tab_was, loading_was, down_was) = m.was.replace((l.active, l.loading, l.download.unwrap_or(-1.0)));
    if tab_was == l.active && loading_was != l.loading && !first { m.pop(&Hit::Reload) }
    if let Some(d) = l.download && !first && (down_was < 0.0 || d == 2.0 && down_was < 2.0) { m.pop(&Hit::Downloads) }
    button(if l.loading { "x" } else { "reload" }, spot(2.0), Hit::Reload, 17.0, dim(true));
    let mut x = full - 10.0 - TOOL;
    button("menu", r(x, ROW2, TOOL, 32.0), Hit::Menu, 18.0, dim(true));
    if l.update { p.fill(r(x + 21.0, ROW2 + 5.0, 7.0, 7.0), 3.5, blue) }
    x -= TOOL;
    button("split", r(x, ROW2, TOOL, 32.0), Hit::Split, 18.0, if l.half.is_some() { INK } else { GREY });
    x -= TOOL;
    button("kit", r(x, ROW2, TOOL, 32.0), Hit::Kit, 17.0, if l.kit { INK } else { GREY });
    if let Some(news) = l.talk {
        x -= TOOL;
        button("talk", r(x, ROW2, TOOL, 32.0), Hit::Talk, 17.0, if news { INK } else { GREY });
        // It breathes for half a minute, and then it simply stays.
        if news {
            let t = m.news.get().unwrap_or_else(|| { let t = std::time::Instant::now(); m.news.set(Some(t)); t }).elapsed().as_secs_f64();
            let breath = if t < NEWS && !m.still.get() { (0.5 - 0.5 * (t * std::f64::consts::TAU / 2.4).cos()) * ((NEWS - t) / 2.0).min(1.0) } else { 0.0 };
            let (cx, cy, halo) = (x + 24.5, ROW2 + 8.5, 3.5 + 4.5 * breath);
            p.fill(r(cx - halo, cy - halo, 2.0 * halo, 2.0 * halo), halo, tone(EMERALD, 0.26 * breath));
            p.fill(r(cx - 3.5, cy - 3.5, 7.0, 7.0), 3.5, tone(EMERALD, 1.0));
        }
    }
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
    // It also opens to show a star you gave with the keyboard.
    // What moves in the rest of the bar, in the island, and the light: each of them is asked for alone.
    let rest = m.moving.replace(false);
    if !l.web || l.typing { m.burst.set(None) }
    let near = l.held || m.burst.get().is_some() || matches!(over, Some(Hit::Address | Hit::Shield | Hit::Star | Hit::Reader | Hit::Pop | Hit::Login));
    let rise = m.ease(&m.lit, &Hit::Address, (near || l.typing || l.loading) as u8 as f64, 0.0, 20.0);
    let (small, large) = (isle(p, l, full, false), isle(p, l, full, true));
    let (wide, near) = m.morph(if near { large } else { small }, near && !l.typing, |x| if large - small < 1.0 { 1.0 } else { ((x - small) / (large - small)).clamp(0.0, 1.0) });
    let most = address_most(l, full);
    let a = most.mid(wide.min(most.w), most.h);
    let body = r(a.x, a.y + 1.0 - rise, a.w, a.h - 2.0 + 2.0 * rise);
    let inside = m.moving.replace(false);
    let runs = l.loading && l.light && !off!("light");
    let (part, bright, flash) = m.loading(l.active, runs, l.progress.clamp(0.0, 1.0), !l.web);
    let shines = m.moving.replace(false);
    let lamp = Light { body, part, lit: bright, flash, spark: m.run.get().spark(), gold: l.gold, edge: if l.typing { 0.26 } else { 0.115 + 0.075 * rise } };
    m.fed.set(Some((lamp, l.active, runs, l.progress.clamp(0.0, 1.0), !l.web)));
    let laid = part > 0.0 && p.lays(&lamp);
    let bow = body.h / 2.0;
    p.fill(body, bow, (0.0, 0.0, 0.0, 1.0));
    p.line(body.inset(0.5), bow - 0.5, 1.0, white(lamp.edge * if laid { DIMMED } else { 1.0 - (1.0 - DIMMED) * bright * (part > 0.0) as u8 as f64 }));
    if !laid { light(p, &lamp) }
    hits.push((a, Hit::Address));
    if l.typing {
        p.sign(if l.listing { "tabs" } else { "search" }, r(a.x + 9.0, a.y, 24.0, 32.0), 15.0, GREY);
    } else if !l.web {
        p.sign(if l.empty { "search" } else { "aphelion" }, r(a.x + 9.0, a.y, 24.0, 32.0), 15.0, GREY);
    } else {
        let mut small = |name: &str, x: f64, h: Hit, c: C| {
            let at = r(x, a.y, 29.0, 32.0);
            let (glow, a) = (lit(&h), m.act(&h, over));
            halo(p, at, 24.0, glow, &a);
            if h == Hit::Star { burst(p, at, m, l.accent) }
            p.pose(name, at, 15.5, if c == GREY { blend(c, INK, glow) } else { c }, a.pose(&h));
            hits.push((at, h));
        };
        small(if l.open_shield { "shield-off" } else { "shield" }, a.x + 5.0, Hit::Shield, if l.open_shield { AMBER } else { GREY });
        // The star of an island comes out from its end when you are near, and the others make room.
        let out = star(l, near);
        if out > 0.4 { p.dim((out - 0.4) / 0.6); small(if l.starred { "starred" } else { "star" }, a.x + a.w - 36.0, Hit::Star, if l.starred { INK } else { GREY }); p.dim(1.0) } else { m.acts.borrow_mut().remove(&Hit::Star); m.lit.borrow_mut().remove(&Hit::Star); }
        let mut x = a.x + a.w - 36.0 - 29.0 * out;
        let mut next = |on: bool, name: &str, h: Hit, c: C| if on { small(name, x, h, c); x -= 29.0 };
        next(l.reader.is_some(), "reader", Hit::Reader, if l.reader == Some(true) { INK } else { GREY });
        next(l.video, "pop", Hit::Pop, GREY);
        next(l.login, "key", Hit::Login, INK);
        if l.insecure { p.text("Not secure", r(a.x + 42.0, a.y, 90.0, 32.0), 13.0, Regular, AMBER, Left) }
    }
    if let Some(says) = on_tor(l, full).filter(|_| !l.typing) { p.text(says, r(a.x + a.w - 14.0 - 29.0 * keys(l, near) - TOR + 8.0, a.y, TOR - 8.0, 32.0), 13.0, Regular, GREY, Right) }
    let inside = inside || m.moving.get();
    m.lamp.set((!rest && !inside).then(|| body.inset(-SHINE - 1.0)));
    m.isle.set((!rest).then(|| most.inset(-SHINE - 2.0)));
    m.moving.set(rest || inside || shines);
    // These two reach up to the edge as well. They come after the buttons themselves, so who looks for a button finds that.
    for (x, h) in [(left + plus, Hit::New), (full - end - 30.0, Hit::Tabs)] { hits.push((tall(x, 30.0), h)) }
    if l.caption { hits.extend(caption(p, full, l.zoomed, over, m.down.borrow().as_ref())) }
    hits
}
/// The picture of a site. A black mark without a background of its own would vanish on the dark bar: it lies on a white tile, as large as
/// any other picture.
fn site_icon(p: &dyn Paint, i: &crate::plat::Icon, at: R) {
    if !i.dark() { return p.picture(i, at, at.w / 4.0) }
    p.fill(at, at.w * 0.27, white(0.93));
    p.picture(i, at.inset(at.w * 0.12), 0.0);
}
/// The round light behind a button. It opens up from the middle.
fn halo(p: &dyn Paint, at: R, size: f64, glow: f64, a: &Act) {
    if glow <= 0.0 { return }
    let d = size * (0.72 + 0.28 * a.hover.0.max(a.press.0) - 0.06 * a.press.0).clamp(0.0, 1.15);
    p.fill(at.mid(d, d), d / 2.0, white(0.08 * glow));
}
/// A page got its star: a ring opens around it and small sparks fly off.
fn burst(p: &dyn Paint, at: R, m: &Motion, accent: Rgb) {
    let Some(t) = m.burst.get() else { return };
    const TAKES: f64 = 0.55;
    if t >= TAKES || m.still.get() { return m.burst.set(None) }
    m.burst.set(Some(t + m.dt.get()));
    m.moving.set(true);
    let (k, x, y) = (t / TAKES, at.x + at.w / 2.0, at.y + at.h / 2.0);
    // Fast at first and then slower and slower.
    let out = 1.0 - (1.0 - k).powi(3);
    let ring = 3.0 + 8.5 * out;
    let w = 1.8 * (1.0 - k).powi(2);
    if w > 0.1 { p.line(r(x - ring, y - ring, 2.0 * ring, 2.0 * ring), ring, w, tone(accent, 0.8 * (1.0 - k))) }
    for i in 0..7 {
        let a = i as f64 / 7.0 * std::f64::consts::TAU - 1.3;
        let (far, size) = (5.0 + 8.0 * out, 1.5 * (1.0 - k * k));
        if size > 0.1 { p.fill(r(x + a.cos() * far - size, y + a.sin() * far - size, 2.0 * size, 2.0 * size), size, if i % 2 == 0 { tone(accent, 1.0 - k) } else { white(0.9 * (1.0 - k)) }) }
    }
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

// ── how a panel answers the mouse ──

/// One button or row: how lit it is, how far it gives way under a press and how fast that changes, and whether it was in this picture.
#[derive(Clone, Copy, Default)]
struct Felt { lit: f64, press: (f64, f64), seen: bool }
/// A light that runs from row to row. `a` and `b`: how far its upper and its lower end still are from that row, and how fast that changes. `k`: how bright it is.
#[derive(Clone, Copy)]
struct Runner { at: R, to: R, a: (f64, f64), b: (f64, f64), k: f64 }
/// Everything that moves on one panel. What stands somewhere is known by its place.
#[derive(Default)]
pub struct Touch { felt: HashMap<(i32, i32), Felt>, run: [Option<Runner>; 2], last: Option<Instant>, dt: f64, moving: bool, /// How high the panel is right now, when that isn't what it is going to be.
    pub tall: Option<f64> }
// The one of the panel that is being drawn right now. Without one everything changes at once.
thread_local! { static TOUCH: RefCell<Option<Touch>> = const { RefCell::new(None) }; }
/// Draws a panel that moves with `mine`, and says whether it has to be drawn again soon.
pub fn touching<T>(mine: &RefCell<Touch>, calm: bool, draw: impl FnOnce() -> T) -> (T, bool) {
    let mut t = mine.take();
    if calm { return (draw(), false) }
    let was = t.last.replace(Instant::now()).filter(|_| t.moving);
    t.dt = was.map_or(1.0 / 60.0, |l| l.elapsed().as_secs_f64().min(0.05));
    t.moving = false;
    for q in t.felt.values_mut() { q.seen = false }
    TOUCH.set(Some(t));
    let out = draw();
    let mut t = TOUCH.take().unwrap_or_default();
    t.felt.retain(|_, q| q.seen && (q.lit, q.press) != (0.0, (0.0, 0.0)));
    let again = t.moving;
    mine.replace(t);
    (out, again)
}
/// How lit a place is, as `Motion::lit`, and how far it gives way under a press.
fn felt(over: At, at: &R) -> (f64, f64) {
    let to = match over { Some((x, y, held)) if at.has(x, y) => if held { PRESSED } else { 1.0 }, _ => 0.0 };
    let down = (to > 1.0) as u8 as f64;
    TOUCH.with_borrow_mut(|t| {
        let Some(t) = t else { return (to, down) };
        let q = t.felt.entry((at.x.round() as i32, at.y.round() as i32)).or_default();
        if !q.seen {
            q.seen = true;
            q.lit += (to - q.lit) * (1.0 - (-t.dt * if to > q.lit { 45.0 } else { 18.0 }).exp());
            if (q.lit - to).abs() < 0.02 { q.lit = to } else { t.moving = true }
            swing(&mut q.press.0, &mut q.press.1, down, if down > 0.0 { (1600.0, 1.0) } else { (700.0, 0.42) }, t.dt);
            if (q.press.0 - down).abs() < 0.004 && q.press.1.abs() < 0.08 { q.press = (down, 0.0) } else { t.moving = true }
        }
        (q.lit, q.press.0)
    })
}
fn glow(over: At, at: &R) -> f64 { felt(over, at).0 }
/// A panel that gets higher or lower: how high it is, how fast that changes, and when that was.
#[derive(Clone, Copy)]
pub struct Tall { pub h: f64, v: f64, last: Instant }
impl Tall {
    pub fn new(h: f64) -> Tall { Tall { h, v: 0.0, last: Instant::now() } }
    /// One step further towards `to`.
    pub fn towards(self, to: f64) -> Tall {
        let (now, mut q) = (Instant::now(), self);
        // After a rest the first step is one picture long.
        let dt = if (q.h, q.v) == (to, 0.0) { 0.0 } else { (now - q.last).as_secs_f64() };
        swing(&mut q.h, &mut q.v, to, (540.0, 0.86), if dt > 0.1 { 1.0 / 60.0 } else { dt.min(0.05) });
        if (q.h - to).abs() < 0.3 && q.v.abs() < 8.0 { (q.h, q.v) = (to, 0.0) }
        q.last = now;
        q
    }
}
/// The light behind one row of many. To another row it runs, and the end that goes first is the one on the side it goes to.
/// `who`: 0 for the row under the mouse, 1 for the one that is picked.
fn run(p: &dyn Paint, who: usize, to: Option<R>, round: f64, bright: f64) {
    let q = TOUCH.with_borrow_mut(|t| {
        let Some(t) = t else { return to.map(|at| (at, 1.0)) };
        let mut q = match (t.run[who], to) {
            (None, None) => return None,
            // Nearly out: it comes up where it is needed now.
            (q, Some(at)) if q.is_none_or(|q| q.k < 0.1) => Runner { at, to: at, a: (0.0, 0.0), b: (0.0, 0.0), k: q.map_or(0.0, |q| q.k) },
            (Some(q), Some(at)) if q.to != at => Runner { to: at, a: (q.at.y - at.y, q.a.1), b: (q.at.y + q.at.h - at.y - at.h, q.b.1), ..q },
            (Some(q), _) => q,
            (None, Some(_)) => unreachable!(),
        };
        let down = q.a.0 + q.b.0 < 0.0;
        let (first, second) = ((900.0, 0.86), (480.0, 0.84));
        for (e, s) in [(&mut q.a, if down { second } else { first }), (&mut q.b, if down { first } else { second })] {
            swing(&mut e.0, &mut e.1, 0.0, s, t.dt);
            if e.0.abs() < 0.25 && e.1.abs() < 6.0 { *e = (0.0, 0.0) } else { t.moving = true }
        }
        let want = to.is_some() as u8 as f64;
        q.k += (want - q.k) * (1.0 - (-t.dt * if want > q.k { 40.0 } else { 16.0 }).exp());
        if (q.k - want).abs() < 0.02 { q.k = want } else { t.moving = true }
        let y = q.to.y + q.a.0;
        q.at = r(q.to.x, y, q.to.w, (q.to.y + q.to.h + q.b.0 - y).max(q.to.h * 0.6));
        t.run[who] = Some(q).filter(|q| q.k > 0.0);
        Some((q.at, q.k))
    });
    if let Some((at, k)) = q.filter(|q| q.1 > 0.0) { p.fill(at, round, white(bright * k)) }
}

/// The keyboard is here.
pub fn focus(p: &dyn Paint, s: &Spot, accent: Rgb) {
    let (at, name) = (s.0, s.2);
    let (at, round) = match name {
        "all" | "open" | "place" | "shield" | "dark" | "copy" | "calm" | "tab" => (at, 6.0),
        "settings" if at.w > 200.0 => (at, 6.0),
        "show" if at.w > 100.0 => (at.inset(6.0), 6.0),
        "clear" => (at.mid(at.w + 8.0, 26.0), 6.0),
        _ if at.w == at.h && at.w < 40.0 => (at.mid(28.0, 28.0), 14.0),
        _ => (at, at.w.min(at.h) / 2.0),
    };
    p.line(at, round, 2.0, tone(accent, 1.0));
}

pub const SHEET: f64 = 10.0;
/// While the panel grows or shrinks it is as high as it is right now, and what is on it is already all there.
fn sheet(p: &dyn Paint, b: R) {
    let h = TOUCH.with_borrow(|t| t.as_ref().and_then(|t| t.tall)).unwrap_or(b.h);
    p.fill(R { h, ..b }, SHEET, PANEL);
}
fn small_button(p: &dyn Paint, name: &str, at: R, over: At, c: C) {
    let (k, press) = felt(over, &at);
    let d = 28.0 - 2.0 * press;
    if k > 0.0 { p.fill(at.mid(d, d), d / 2.0, white(0.07 * k)) }
    p.pose(name, at, 16.0, blend(c, INK, k), Pose { grow: 1.0 - 0.16 * press, ..Pose::REST });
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
    let row = |i: usize| r(6.0, y + i as f64 * PICK, w - 12.0, PICK);
    run(p, 0, (0..rows.len()).find(|i| picked != Some(*i) && on(over, &row(*i))).map(row), 6.0, 0.045);
    run(p, 1, picked.filter(|i| *i < rows.len()).map(row), 6.0, 0.12);
    for (i, q) in rows.iter().enumerate() {
        let at = row(i);
        let sel = picked == Some(i);
        let pic = r(13.0, at.y + (PICK - 16.0) / 2.0, 16.0, 16.0);
        if let Some(ic) = &q.icon {
            site_icon(p, ic, pic);
        } else if q.letter { p.letter(&q.title, pic) } else { p.sign(q.sign, r(11.0, at.y, 20.0, PICK), 15.0, if sel { INK } else { GREY }) }
        if let Some(c) = q.mark { mark(p, pic, c) }
        let mut right = w - 18.0;
        // Under the mouse, a tab shows how to close it instead of where it is.
        let closing = q.close && on(over, &at);
        if q.close {
            let x = r(w - 38.0, at.y + 5.0, 24.0, 24.0);
            if closing {
                let k = glow(over, &x);
                if k > 0.0 { p.fill(x, 12.0, white(0.08 * k)) }
                p.sign("x", x, 13.0, blend(GREY, INK, k));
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

#[cfg(any(windows, test))]
mod menu;
#[cfg(any(windows, test))]
#[cfg_attr(not(windows), allow(unused_imports))]
pub use menu::*;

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
        let (k, press) = felt(over, &b);
        if i == 0 && bar.is_none() { p.fill(b.inset(1.4 * press), 14.0 - 1.4 * press, white(0.89 + 0.11 * k.min(1.0) - 0.32 * (k - 1.0).max(0.0))); p.text(n, b, 13.0, Medium, NIGHT, Center) } else { pill(p, n, b, over) }
        (b, i, "")
    }).collect()
}

/// The card under a tab.
pub const CARD: f64 = 280.0;
pub fn card_height(lines: usize, uses: bool) -> f64 { 13.0 + 19.0 * lines as f64 + 20.0 + if uses { 20.0 } else { 0.0 } + 11.0 }
pub fn card(p: &dyn Paint, title: &[String], site: &str, uses: Option<&str>) {
    sheet(p, r(0.0, 0.0, CARD, card_height(title.len(), uses.is_some())));
    let line = |i: f64, y: f64| r(16.0, 13.0 + 19.0 * title.len() as f64 + y + 20.0 * i, CARD - 32.0, 20.0);
    for (i, t) in title.iter().enumerate() { p.text(t, r(16.0, 13.0 + 19.0 * i as f64, CARD - 32.0, 19.0), 13.5, Medium, INK, Left) }
    p.text(site, line(0.0, 0.0), 13.0, Regular, GREY, Left);
    if let Some(u) = uses { p.text(u, line(1.0, 0.0), 13.0, Regular, GREY, Left) }
}
/// The tab in your hand, and what happens when you let go.
pub const HELD: (f64, f64) = (228.0, 62.0);
pub fn held(p: &dyn Paint, name: &str, icon: Option<&crate::plat::Icon>, says: &str) {
    sheet(p, r(0.0, 0.0, HELD.0, HELD.1));
    let pic = r(16.0, 14.0, 16.0, 16.0);
    match icon { Some(i) => site_icon(p, i, pic), None => p.letter(name, pic) }
    p.text(name, r(42.0, 12.0, HELD.0 - 58.0, 20.0), 13.5, Medium, INK, Left);
    p.text(says, r(42.0, 32.0, HELD.0 - 58.0, 20.0), 13.0, Regular, GREY, Left);
}
/// Cut between words into two lines at most. What doesn't fit in the second one stays there, for the drawing to cut.
pub fn two_lines(s: &str, room: f64, wide: impl Fn(&str) -> f64) -> Vec<String> {
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if wide(&s) <= room { return vec![s] }
    let cut = s.match_indices(' ').map(|q| q.0).take_while(|i| wide(&s[..*i]) <= room).last();
    let cut = cut.unwrap_or_else(|| s.char_indices().map(|q| q.0).skip(1).take_while(|i| wide(&s[..*i]) <= room).last().unwrap_or(s.len()));
    let (a, b) = s.split_at(cut);
    [a, b.trim_start()].into_iter().filter(|l| !l.is_empty()).map(String::from).collect()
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

/// The panel under the name of a group. Its name is a text field that lies on top, at `GROUP_TEXT`.
pub const GROUP: f64 = 304.0;
pub const GROUP_TEXT: R = R { x: 38.0, y: 14.0, w: 248.0, h: 20.0 };
pub const GROUP_TOP: f64 = 92.0;
pub const GROUP_ROW: f64 = 34.0;
pub const GROUP_END: f64 = 50.0;
/// One tab in it. `y`: where it is in the list right now. `held`: it is in your hand, `away`: far enough out to leave the group.
pub struct GroupRow { pub title: String, pub icon: Option<crate::plat::Icon>, pub y: f64, pub held: bool, pub away: bool, pub here: bool }
pub fn group(p: &dyn Paint, g: &GroupLook, rows: &[GroupRow], fits: usize, more: (bool, bool), over: At) -> Vec<Spot> {
    let w = GROUP;
    let list = r(0.0, GROUP_TOP, w, fits as f64 * GROUP_ROW);
    let mut hits: Vec<Spot> = vec![];
    sheet(p, r(0.0, 0.0, w, list.y + list.h + GROUP_END));
    p.fill(r(18.0, 19.0, 10.0, 10.0), 5.0, tone(g.color, 1.0));
    let step = (w - 36.0 - 22.0) / (COLORS.len() - 1) as f64;
    for (i, c) in COLORS.iter().enumerate() {
        let at = r(18.0 + step * i as f64 - 4.0, 48.0, 30.0, 34.0);
        let dot = at.mid(18.0, 18.0);
        let (k, press) = felt(over, &at);
        if *c == g.color { p.line(dot.inset(-3.5), 12.5, 1.6, tone(*c, 1.0)) } else if k > 0.0 { p.fill(dot.inset(-3.0 * k.min(1.0)), 9.0 + 3.0 * k.min(1.0), tone(*c, 0.25 * k)) }
        p.fill(dot.inset(2.2 * press), 9.0 - 2.2 * press, tone(*c, 1.0));
        hits.push((at, i, "color"));
    }
    p.clip(list);
    let free = !rows.iter().any(|t| t.held) && over.is_some_and(|o| list.has(o.0, o.1));
    let place = |t: &GroupRow| r(8.0, list.y + t.y + 1.0, w - 16.0, GROUP_ROW - 2.0);
    run(p, 0, rows.iter().filter(|t| free && !t.here).map(place).find(|at| on(over, at)), 8.0, 0.05);
    let one = |i: usize, t: &GroupRow, hits: &mut Vec<Spot>| {
        let at = place(t);
        if at.y + at.h <= list.y || at.y >= list.y + list.h { return }
        let hover = free && on(over, &at);
        if t.held { p.fill(at, 8.0, (0.15, 0.153, 0.162, 1.0)) } else if t.here { p.fill(at, 8.0, white(0.09)) }
        if t.away { p.dim(0.45) }
        let icon = r(at.x + 10.0, at.y + (at.h - 16.0) / 2.0, 16.0, 16.0);
        match &t.icon { Some(i) => site_icon(p, i, icon), None => p.letter(&t.title, icon) }
        let end = if hover { 68.0 } else { 12.0 };
        p.text(&t.title, r(at.x + 36.0, at.y, at.w - 36.0 - end, at.h), 13.0, Regular, if t.here || hover || t.held { INK } else { SOFT }, Left);
        if t.away { p.dim(1.0) }
        hits.push((at, i, "tab"));
        if hover {
            for (n, sign, what) in [(2.0, "out", "out"), (1.0, "x", "close")] {
                let b = r(at.x + at.w - 4.0 - 30.0 * n, at.y + 1.0, 30.0, 30.0);
                small_button(p, sign, b, over, GREY);
                hits.push((b, i, what));
            }
        }
    };
    for (i, t) in rows.iter().enumerate().filter(|t| !t.1.held) { one(i, t, &mut hits) }
    for (i, t) in rows.iter().enumerate().filter(|t| t.1.held) { one(i, t, &mut hits) }
    // More of them that way.
    let edge = |a: f64| (PANEL.0, PANEL.1, PANEL.2, a);
    if more.0 { p.fade(r(0.0, list.y, w, 18.0), edge(PANEL.3), edge(0.0), false) }
    if more.1 { p.fade(r(0.0, list.y + list.h - 18.0, w, 18.0), edge(0.0), edge(PANEL.3), false) }
    p.unclip();
    let mut say = |s: &str, x: f64, right: bool, what: &'static str| {
        let sw = p.width(s, 13.0, Regular);
        let at = r(if right { x - sw - 20.0 } else { x }, list.y + list.h + 9.0, sw + 20.0, 32.0);
        let k = glow(over, &at);
        if k > 0.0 { p.fill(at, 16.0, white(0.06 * k)) }
        p.text(s, r(at.x + 10.0, at.y, sw + 2.0, at.h), 13.0, Regular, blend(GREY, INK, k), Left);
        hits.push((at, 0, what));
        at.x
    };
    say("All groups", 8.0, false, "groups");
    let x = say("Close all", w - 8.0, true, "shut");
    say("Ungroup", x - 2.0, true, "ungroup");
    hits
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
    let (k, press) = felt(over, &main);
    p.fill(main.inset(1.8 * press), 21.0 - 1.8 * press, white(0.08 * k));
    p.pose(if s.playing { "pause" } else { "play" }, main, 24.0, INK, Pose { grow: 1.0 - 0.16 * press, ..Pose::REST });
    hits.push((main, 0, "toggle"));
    for (live, show, name, sign, x) in [(s.prev, true, "prev", "previous", w / 2.0 - 71.0), (s.next, true, "next", "next", w / 2.0 + 35.0), (true, true, "mute", if s.muted { "mute" } else { "sound" }, w - 43.0), (true, s.journey, "journey", "journey", 7.0), (true, s.video, "pop", "pop", 45.0)] {
        if !show { continue }
        let at = r(x, y + 3.0, 36.0, 36.0);
        let (k, press) = if live { felt(over, &at) } else { (0.0, 0.0) };
        p.fill(at.mid(32.0 - 2.0 * press, 32.0 - 2.0 * press), 16.0 - press, white(0.07 * k));
        p.pose(sign, at, 18.0, if name == "mute" && s.muted { RED } else if !live { FAINT } else { blend(GREY, INK, k) }, Pose { grow: 1.0 - 0.16 * press, ..Pose::REST });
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
    let (k, press) = felt(over, &b);
    p.fill(b.inset(1.4 * press), 14.0 - 1.4 * press, white(0.08 + 0.05 * k));
    p.text(name, b, 13.0, Medium, INK, Center);
}
/// The same switch as in Settings. `at` is its row; it sits at the right end, 10 points in. `is`: 0 off, 1 on, and in between while it slides.
fn switch(p: &dyn Paint, at: R, is: f64, accent: Rgb, over: At) {
    let s = r(at.x + at.w - 40.0, at.y + (at.h - 18.0) / 2.0, 30.0, 18.0);
    let (k, press) = felt(over, &at);
    let off = blend((0.212, 0.22, 0.239, 1.0), (0.263, 0.271, 0.294, 1.0), k);
    p.fill(s, 9.0, blend(off, tone(accent, 1.0 - 0.1 * k.min(1.0)), is));
    // The knob gets a little wider while you hold it.
    let wide = 14.0 + 3.0 * press;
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
    p.text(&match s.stopped { 0 => "No ads or trackers stopped".into(), 1 => "1 request stopped".into(), n => format!("{n} requests stopped") }, r(X, 70.0, wide, 22.0), 13.0, Medium, INK, Left);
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
        p.text(&if s.open { "Show fewer".into() } else { format!("Show all {}", s.all) }, r(X, y, wide, PARTY), 13.0, Regular, blend(GREY, INK, glow(over, &at)), Left);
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
    run(p, 0, k.yours.iter().enumerate().filter(|e| e.1.opens).map(|e| r(8.0, y + e.0 as f64 * LINE, w - 16.0, LINE)).find(|at| on(over, at)), 8.0, 0.05);
    for (i, e) in k.yours.iter().enumerate() {
        let row = r(8.0, y, w - 16.0, LINE);
        let more = r(right - 22.0, y + 5.0, 28.0, 28.0);
        let icon = r(X, y + (LINE - 18.0) / 2.0, 18.0, 18.0);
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
    let lead = |hits: &mut Vec<Spot>, s: &str, y: f64, what: &'static str| { let row = r(8.0, y, w - 16.0, LINE); name(s, y, blend(GREY, INK, glow(over, &row))); hits.push((row, 0, what)) };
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
    name("Volume", y, if k.deaf { GREY } else { ink });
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
    let row = |i: usize| r(6.0, 282.0 + i as f64 * PLACE, VPN - 12.0, PLACE);
    run(p, 0, (0..places.len()).find(|i| *i != picked && on(over, &row(*i))).map(row), 6.0, 0.045);
    run(p, 1, (picked < places.len()).then(|| row(picked)), 6.0, 0.09);
    for (i, (_, name)) in places.iter().enumerate() {
        let at = row(i);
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
pub fn shelf_height(n: usize) -> f64 { if n == 0 { 74.0 } else { 50.0 + n as f64 * FILE + 46.0 } }
/// A long file name is cut in the middle: its end says what it is, and which of several.
pub fn middle(s: &str, room: f64, wide: impl Fn(&str) -> f64) -> String {
    let all: Vec<char> = s.chars().collect();
    // From right to left the two halves would change places.
    if all.len() < 24 || wide(s) <= room || all.iter().any(|c| ('\u{590}'..='\u{8ff}').contains(c)) { return s.into() }
    let end: String = all[all.len() - 12..].iter().collect();
    let cut = |n: usize| format!("{}…{}", all[..n].iter().collect::<String>().trim_end(), end.trim_start());
    let (mut fits, mut not) = (0, all.len() - 12);
    while not - fits > 1 { let n = (fits + not) / 2; if wide(&cut(n)) <= room { fits = n } else { not = n } }
    cut(fits)
}
pub fn shelf(p: &dyn Paint, files: &[File], accent: Rgb, over: At) -> Vec<Spot> {
    let (w, h) = (SHELF, shelf_height(files.len()));
    sheet(p, r(0.0, 0.0, w, h));
    let mut hits = vec![];
    p.text("Downloads", r(18.0, 8.0, 200.0, 38.0), 13.5, Medium, INK, Left);
    if files.iter().any(|f| f.state != State::Running) {
        let at = r(w - 70.0, 13.0, 56.0, 28.0);
        p.text("Clear", r(at.x, at.y, at.w - 4.0, at.h), 13.0, Regular, blend(GREY, INK, glow(over, &at)), Right);
        hits.push((at, 0, "clear"));
    }
    if files.is_empty() { p.text("No downloads yet", r(18.0, 38.0, w - 36.0, 22.0), 13.0, Regular, GREY, Left) }
    let row = |i: usize| r(8.0, 50.0 + i as f64 * FILE, w - 16.0, FILE);
    run(p, 0, files.iter().enumerate().filter(|f| f.1.state == State::Done).map(|f| row(f.0)).find(|at| on(over, at)), 6.0, 0.045);
    for (i, f) in files.iter().enumerate() {
        let at = row(i);
        let done = f.state == State::Done;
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
        p.text(&middle(&f.name, tw, |s| p.width(s, 13.0, Medium)), r(62.0, at.y + if run { 4.0 } else { 7.0 }, tw, 20.0), 13.0, Medium, if f.state == State::Gone { GREY } else { INK }, Left);
        p.text(&f.line, r(62.0, at.y + if run { 22.0 } else { 26.0 }, tw, 18.0), 12.0, Regular, if f.state == State::Failed { AMBER } else { GREY }, Left);
        if run {
            let b = r(62.0, at.y + 44.0, tw, 2.0);
            p.fill(b, 1.0, white(0.1));
            p.fill(r(b.x, b.y, (b.w * f.part.clamp(0.0, 1.0)).max(2.0), b.h), 1.0, tone(accent, 1.0));
        }
    }
    if files.is_empty() { return hits }
    let all = r(8.0, h - 42.0, w - 16.0, 34.0);
    p.text("Show all downloads", r(18.0, all.y, all.w, all.h), 13.0, Regular, blend(GREY, INK, glow(over, &all)), Left);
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
    fn every_tab_is_always_in_the_bar() {
        for full in [600.0, 900.0, 1320.0, 2560.0] {
            for n in [1, 2, 5, 12, 30, 60, 100, 200] {
                let m = Motion::default();
                m.still.set(true);
                let mut l = look(n, 0, n / 2 + 1);
                // Every third tab stands alone, the others are in groups of up to eight.
                for (i, t) in l.tabs.iter_mut().enumerate() { if i % 9 != 0 { t.group = Some(format!("Group {}", i / 9)) } }
                let hits = bar(&Blank, &l, full, None, &m);
                let new = spot(&hits, Hit::New);
                let places = m.places.borrow().clone();
                assert_eq!(places.iter().filter(|q| matches!(q.0, Slot::Tab(_))).count(), n as usize);
                for w in places.windows(2) { assert!(w[0].1.x + w[0].1.w < w[1].1.x, "{full} {n}: {:?} {:?}", w[0], w[1]) }
                let last = places.last().unwrap().1;
                assert!(last.x + last.w <= new.x + 0.01 && places[0].1.x >= 88.0, "{full} {n}: {last:?} {new:?}");
                // The active one can be read and closed, the others can at least be clicked.
                let a = places.iter().find(|q| q.0 == Slot::Tab(l.active)).unwrap().1;
                assert!(a.w >= 92.0 && hits.iter().any(|h| h.1 == Hit::Close(l.active)), "{full} {n}: {a:?}");
                assert!(places.iter().all(|q| q.1.w > 0.5), "{full} {n}");
                assert!(places.iter().all(|q| q.1.w <= Fit::WIDEST));
            }
        }
    }
    #[test]
    fn the_window_only_moves_where_the_bar_is_empty() {
        let m = Motion::default();
        m.still.set(true);
        let mut l = look(9, 0, 2);
        for t in l.tabs.iter_mut().skip(4) { t.group = Some("Code".into()) }
        let hits = bar(&Blank, &l, 1200.0, None, &m);
        let (a, b) = (spot(&hits, Hit::Tab(1)), spot(&hits, Hit::New));
        let mut x = a.x;
        while x < b.x { assert!(hits.iter().any(|h| h.0.has(x, 20.0)), "nothing at {x}"); x += 0.5 }
    }
    /// The mouse thrown against the top of the screen lands on a tab there, as in every browser.
    #[test]
    fn tabs_reach_the_edge_of_the_screen() {
        let m = Motion::default();
        m.still.set(true);
        for pins in [0, 1, 3] {
            let mut l = BarLook { start: 12.0, caption: true, zoomed: true, ..look(9, pins, 5) };
            for t in l.tabs.iter_mut().skip(6) { t.group = Some("Code".into()) }
            let hits = bar(&Blank, &l, 1200.0, None, &m);
            let on = |x: f64, y: f64| hits.iter().rev().find(|h| h.0.has(x, y)).map(|h| h.1.clone());
            for (_, h) in hits.iter().filter(|h| matches!(h.1, Hit::Tab(_) | Hit::Group(_) | Hit::New | Hit::Tabs)) {
                let at = spot(&hits, h.clone());
                assert_eq!(on(at.x + at.w / 2.0, 0.0).as_ref(), Some(h), "{pins} pinned");
                assert_eq!(on(at.x + at.w / 2.0, 20.0).as_ref(), Some(h), "{pins} pinned");
            }
            // The corner too, and nothing between two of them.
            assert_eq!(on(0.0, 0.0), Some(Hit::Tab(1)));
            let end = spot(&hits, Hit::New).x;
            let mut x = 0.0;
            while x < end { assert!(on(x, 0.0).is_some(), "nothing at {x}"); x += 0.5 }
            // A window that can still grow keeps its edge for that.
            l.zoomed = false;
            let hits = bar(&Blank, &l, 1200.0, None, &m);
            assert!(!hits.iter().any(|h| h.0.has(300.0, 1.0)));
        }
    }
    /// As if so many seconds went by, 120 pictures a second.
    fn pass(l: &BarLook, over: Option<&Hit>, m: &Motion, secs: f64) { for _ in 0..(secs * 120.0) as u32 { m.last.set(Some(Instant::now() - std::time::Duration::from_micros(8333))); m.moving.set(true); bar(&Blank, l, 1200.0, over, m); } }
    #[test]
    fn the_light_runs_to_the_tab_you_go_to_and_stops_right_on_it() {
        let (m, mut l) = (Motion::default(), look(6, 1, 2));
        pass(&l, None, &m, 1.0);
        let place = |m: &Motion, id| m.places.borrow().iter().find(|q| q.0 == Slot::Tab(id)).unwrap().1;
        for to in [6, 1, 4, 2] {
            let from = m.pill.get().unwrap().at;
            l.active = to;
            pass(&l, None, &m, 0.05);
            let way = m.pill.get().unwrap().at;
            let there = place(&m, to);
            // On its way, and longer than a tab because the front end is ahead.
            assert!(way.x > from.x.min(there.x) - 1.0 && way.x + way.w < (from.x + from.w).max(there.x + there.w) + 1.0 && way.w > there.w.min(from.w) + 8.0, "{to}: {from:?} {way:?} {there:?}");
            pass(&l, None, &m, 1.2);
            let at = m.pill.get().unwrap().at;
            assert!((at.x - there.x).abs() < 0.01 && (at.w - there.w).abs() < 0.01 && !m.moving.get(), "{to}: {at:?} {there:?}");
        }
        // Another tab closes: the light stays on its own, wherever that goes.
        l.tabs.remove(3);
        for _ in 0..40 {
            pass(&l, None, &m, 0.01);
            let (a, b) = (m.pill.get().unwrap().at, m.seen.borrow()[&Slot::Tab(2)]);
            assert!((a.x + a.w / 2.0 - (place(&m, 2).x + place(&m, 2).w / 2.0)).abs() < 40.0 && (a.w - b.w).abs() < 0.01, "{a:?}");
        }
        // In your hand it is where your hand is.
        m.drag.set(Some((2, 500.0)));
        pass(&l, None, &m, 0.01);
        assert_eq!(m.pill.get().unwrap().at.x, 500.0);
    }
    /// Remembers what was cut off at the right end of the row of tabs, and by how much.
    #[derive(Default)]
    struct Edge { clips: RefCell<Vec<R>>, cut: Cell<f64> }
    impl Paint for Edge {
        fn fill(&self, at: R, _: f64, _: C) {
            let Some(c) = self.clips.borrow().first().copied().filter(|c| c.x > 0.0 && c.h == ROW1) else { return };
            if at.h > 20.0 { self.cut.set(self.cut.get().max(at.x + at.w - c.x - c.w)) }
        }
        fn line(&self, _: R, _: f64, _: f64, _: C) {}
        fn fade(&self, _: R, _: C, _: C, _: bool) {}
        fn clip(&self, at: R) { self.clips.borrow_mut().push(at) }
        fn unclip(&self) { self.clips.borrow_mut().pop(); }
        fn dim(&self, _a: f64) {}
        fn text(&self, _: &str, _: R, _: f64, _: Weight, _: C, _: Align) {}
        fn width(&self, s: &str, size: f64, w: Weight) -> f64 { Blank.width(s, size, w) }
        fn shape(&self, _: &[Op], _: Option<f64>, _: C) {}
        fn picture(&self, _: &crate::plat::Icon, _: R, _: f64) {}
    }
    #[test]
    fn nothing_is_cut_off_at_the_end_of_the_row() {
        let mut worst = vec![];
        for (n, grouped) in [(3, false), (8, false), (28, false), (28, true), (80, false)] {
            let (m, mut l) = (Motion::default(), look(n, 0, 2));
            if grouped { for t in l.tabs.iter_mut().skip(n as usize - 6) { t.group = Some("Code".into()) } }
            pass(&l, None, &m, 1.0);
            let mut see = |what: &str, l: &BarLook, full: f64| {
                let p = Edge::default();
                for _ in 0..120 { m.last.set(Some(Instant::now() - std::time::Duration::from_micros(8333))); m.moving.set(true); bar(&p, l, full, None, &m); }
                if p.cut.get() > 0.0 { worst.push(format!("{n}{} {what} {:.1}", if grouped { " grouped" } else { "" }, p.cut.get())) }
            };
            l.active = n; see("far", &l, 1200.0);
            l.active = n - 1; see("near", &l, 1200.0);
            let mut t = l.tabs[0].clone(); (t.id, t.group) = (n + 1, None);
            l.tabs.push(t); l.active = n + 1; see("new", &l, 1200.0);
            l.tabs.pop(); l.active = n; see("closed", &l, 1200.0);
            see("narrower", &l, 1000.0);
            l.tabs.remove(0); see("first closed", &l, 1000.0);
        }
        assert!(worst.is_empty(), "{worst:?}");
    }
    #[test]
    fn everything_that_moves_comes_to_rest() {
        let (m, mut l) = (Motion::default(), look(5, 0, 2));
        (l.loading, l.light, l.download) = (true, true, Some(0.4));
        let all = [Hit::New, Hit::Reload, Hit::Star, Hit::Kit, Hit::Downloads, Hit::Close(2), Hit::Back, Hit::Tabs, Hit::Menu];
        for h in &all { *m.down.borrow_mut() = Some(h.clone()); pass(&l, Some(h), &m, 0.05); m.down.take(); m.nudge(h); m.pop(h); m.starred(); pass(&l, Some(h), &m, 0.02) }
        assert!(m.moving.get());
        l.loading = false;
        pass(&l, None, &m, 3.0);
        assert!(!m.moving.get() && m.acts.borrow().is_empty() && m.lit.borrow().is_empty() && m.burst.get().is_none());
        // With less motion nothing ever begins.
        // One you give with the keyboard shows itself, and goes away again.
        m.starred();
        pass(&l, None, &m, 0.2);
        assert!(m.burst.get().is_some_and(|t| t > 0.0) && m.island().1 > 0.4);
        pass(&l, None, &m, 2.0);
        assert!(!m.moving.get() && m.burst.get().is_none() && m.island().1 < 0.01);
        m.still.set(true);
        for h in &all { m.nudge(h); m.pop(h); m.starred() }
        bar(&Blank, &l, 1200.0, None, &m);
        assert!(!m.moving.get() && m.acts.borrow().is_empty() && m.burst.get().is_none());
    }
    #[test]
    fn a_cross_never_stands_like_a_plus() {
        for on in [false, true] {
            let (m, mut l) = (Motion::default(), look(3, 0, 2));
            (l.loading, l.light) = (on, false);
            for h in [Hit::Reload, Hit::Close(2)] {
                pass(&l, Some(&h), &m, 2.0);
                let turn = if on && h == Hit::Reload { 90.0 * m.acts.borrow()[&h].hover.0 } else { m.acts.borrow()[&h].pose(&h).turn };
                assert!(!(on || h != Hit::Reload) || (turn % 90.0).abs() < 1.0, "{h:?} {turn}");
            }
        }
    }
    #[test]
    fn closing_tabs_keeps_the_next_close_button_under_the_mouse() {
        let m = Motion::default();
        m.still.set(true);
        let hits = bar(&Blank, &look(30, 0, 5), 1200.0, None, &m);
        let (w, x) = (m.width.get(), spot(&hits, Hit::Close(5)).x);
        m.hold.set(Some(w));
        let mut l = look(30, 0, 6);
        l.tabs.remove(4);
        assert_eq!(spot(&bar(&Blank, &l, 1200.0, None, &m), Hit::Close(6)).x, x);
        assert_eq!(m.width.get(), w);
        m.hold.set(None);
        bar(&Blank, &l, 1200.0, None, &m);
        assert!(m.width.get().0 > w.0);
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
        let mut l = BarLook { words: "example.com".into(), web: true, ..look(3, 0, 1) };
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
                let mut l = BarLook { words: "a-very-long-name-of-a-site-that-goes-on-and-on.example.com".into(), web: true, music: Some(true), download: Some(0.5), vpn: Some(true), tor: Some("Connecting to Tor"), login: true, reader: Some(false), video: true, insecure: true, loading: true, start: 12.0, caption: true, ..look(12, 1, 3) };
                let hits = bar(&Blank, &l, full, over.as_ref(), &m);
                (l.isle, l.near) = m.island();
                let (a, most, t) = (address_box(&l, full), address_most(&l, full), address_text(&l, full));
                assert!(a.x >= most.x - 0.01 && a.x + a.w <= most.x + most.w + 0.01 && t.x > a.x && t.x + t.w < a.x + a.w, "{full} {a:?} {t:?}");
                for (r, h) in &hits { assert!(r.x >= 0.0 && r.x + r.w <= full + 0.01, "{full} {h:?} {r:?}") }
            }
        }
    }
    #[test]
    fn a_narrow_tab_leaves_out_the_name_of_the_site() {
        assert_eq!(["The quiet room | Demo Times", "a/b: Fast things - Pull 12 · GitHub", "News — Home", "Just a title", "Hi - There", "- x"].map(brief), [Some("The quiet room"), Some("a/b: Fast things - Pull 12"), Some("News"), None, None, None]);
    }
    #[test]
    fn names_of_groups_are_there_or_not_but_never_in_pieces() {
        let of = |n: usize, room: f64| { let f = Fit::new(room, n, true, &[64.0, 72.0, 150.0], None); [64.0, 72.0, 150.0].map(|w| f.name(w)) };
        assert_eq!(of(6, 1000.0), [64.0, 72.0, 150.0]);
        // The long one gives way first.
        let q = of(22, 1000.0);
        assert!(q[0] == 64.0 && q[1] == 72.0 && q[2] < 150.0 && q[2] >= 72.0, "{q:?}");
        assert_eq!(of(30, 1000.0), [20.0; 3]);
        for n in 1..60 { for room in [300.0, 700.0, 1100.0, 2400.0] {
            let f = Fit::new(room, n, true, &[64.0, 72.0, 150.0], None);
            let all = f.active + f.tab * (n - 1) as f64 + f.gap * (n as f64 + 9.0) + [64.0, 72.0, 150.0].iter().map(|w| f.name(*w)).sum::<f64>();
            assert!(all <= room + 0.5, "{n} {room} {all}");
        } }
    }
    #[test]
    fn many_tabs_get_narrower_without_a_jump() {
        // The active one keeps room for its name, and the others for their picture as long as possible.
        let of = |n: usize, room: f64| { let f = Fit::new(room, n, true, &[], None); (f.tab, f.active) };
        assert_eq!(of(14, 1000.0).1, 176.0);
        assert!(of(14, 1000.0).0 > 50.0 && of(30, 1000.0).1 >= 92.0);
        for n in [2, 5, 14, 30] {
            let mut last = of(n, 300.0);
            for i in 1..2400 {
                let now = of(n, 300.0 + i as f64);
                assert!((now.0 - last.0).abs() < 1.6 && (now.1 - last.1).abs() < 1.6 && now.1 >= now.0 - 1e-9, "{n} {i} {last:?} {now:?}");
                last = now;
            }
        }
    }
    #[test]
    fn the_light_laid_over_the_bar_by_hand() {
        let (wide, high, k) = (600, 160, 2.0);
        let body = r(50.0, 24.0, 200.0, 32.0);
        let at = |l: &Light, x: f64, y: f64| {
            let mut p = vec![0xff00_0000u32; wide * high];
            l.over(&mut p, wide, k, [0, 0, wide, high]);
            assert!(p.iter().all(|p| p >> 24 == 255));
            (p[(y * k) as usize * wide + (x * k) as usize] & 255) as f64 / 255.0
        };
        // Half way around: it goes from the middle of the top over the right end to the middle of the bottom.
        let half = Light { body, part: 0.5, lit: 1.0, flash: 0.0, spark: 0.1, gold: false, edge: 0.19 };
        let (top, bottom, mid) = (24.8, 55.0, 150.0);
        let (early, late) = (at(&half, mid + 12.0, top), at(&half, mid + 12.0, bottom));
        assert!((0.2..0.5).contains(&early) && late > 0.85, "{early} {late}");
        assert!(at(&half, 249.0, 40.0) > early, "around the right end");
        assert!(at(&half, mid - 40.0, top) == 0.0 && at(&half, 51.0, 40.0) == 0.0 && at(&half, mid, 40.0) == 0.0);
        // It shines around its head, also outside of the line.
        assert!(at(&half, mid, 59.0) > 0.1 && at(&half, mid - 30.0, 59.0) == 0.0);
        // Closed: all of it as bright, and the flash makes it wider.
        let shut = Light { part: 1.0, ..half };
        for (x, y) in [(mid, top), (mid - 60.0, top), (mid, bottom), (249.0, 40.0), (51.0, 40.0)] { assert!(at(&shut, x, y) > 0.9, "{x} {y}") }
        assert!(at(&shut, mid, 21.8) == 0.0 && at(&Light { flash: 1.0, ..shut }, mid, 21.8) > 0.1);
        // Out: only the edge of the island is back, as bright as without a light.
        let out = at(&Light { lit: 0.0, ..shut }, mid, 24.4);
        assert!((out - (1.0 - (1.0 - 0.19) / (1.0 - 0.19 * DIMMED))).abs() < 0.02, "{out}");
        // Only where it was asked for, and nothing without a light.
        let mut p = vec![0xff00_0000u32; wide * high];
        shut.over(&mut p, wide, k, [0, 0, 300, high]);
        assert!(p.iter().enumerate().all(|(i, p)| i % wide < 300 || *p == 0xff00_0000) && p.iter().any(|p| *p != 0xff00_0000));
        Light { part: 0.0, ..half }.over(&mut vec![], wide, k, [0, 0, wide, high]);
    }
    #[test]
    fn the_light_goes_all_the_way_around_once() {
        let b = r(100.0, 50.0, 200.0, 32.0);
        // Clockwise from the middle of the top, and back there.
        for (t, x, y) in [(0.0, 200.0, 50.0), (0.25, 300.0, 66.0), (0.5, 200.0, 82.0), (0.75, 100.0, 66.0), (1.0, 200.0, 50.0)] { let p = rim_at(&b, t); assert!((p.0 - x).abs() < 0.01 && (p.1 - y).abs() < 0.01, "{t} {p:?}") }
        let m = Motion::default();
        m.dt.set(1.0 / 60.0);
        let (mut last, mut seen, mut met) = (0.0, 0.0f64, 0);
        for i in 0..240 {
            let (part, lit, flash) = m.loading(1, i < 60, if i < 30 { 0.2 } else { 0.8 }, false);
            if i < 60 { assert!(part >= last && part < 1.0 && lit == 1.0 && flash == 0.0); last = part }
            seen = seen.max(flash);
            // You hear it once, when it closes.
            met += m.met.take() as u8;
            assert!((met == 0) == (seen == 0.0));
        }
        assert!(last > 0.5 && seen > 0.9 && met == 1);
        // Then it is gone, and nothing keeps drawing.
        m.moving.set(false);
        assert_eq!((m.loading(1, false, 1.0, false).0, m.moving.get()), (0.0, false));
        // A page of Aphelion's own is there before anyone would see a line.
        for _ in 0..6 { assert_eq!(m.loading(1, true, 0.5, true).0, 0.0) }
        for _ in 0..60 { m.loading(1, false, 1.0, true); }
        assert!(!m.met.get());
        // A page that never ends has a line that stands still, and nothing keeps drawing.
        for _ in 0..1300 { m.loading(1, true, 0.5, false); }
        m.moving.set(false);
        assert!(m.loading(1, true, 0.5, false).0 < 1.0 && !m.moving.get());
        // Without motion it only shows how far it is.
        m.still.set(true);
        assert_eq!((m.loading(1, true, 0.4, false), m.loading(1, false, 1.0, false)), ((0.4, 1.0, 0.0), (0.0, 0.0, 0.0)));
    }
    /// Remembers what was filled, to see where a light is.
    #[derive(Default)]
    struct Fills(RefCell<Vec<(R, C)>>);
    impl Paint for Fills {
        fn fill(&self, at: R, _: f64, c: C) { self.0.borrow_mut().push((at, c)) }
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
    #[test]
    fn the_light_on_a_panel_runs_to_the_next_row_and_then_rests() {
        let rows: Vec<Row> = (0..6).map(|i| Row { title: format!("Row {i}"), sign: "search", ..Default::default() }).collect();
        let mine = RefCell::new(Touch::default());
        // The sheet is the first thing on it, and the light the second.
        let look = |picked: Option<usize>, over: At, calm: bool| {
            let p = Fills::default();
            let again = touching(&mine, calm, || drop(&p, &rows, picked, 400.0, over, None, (false, false))).1;
            (p.0.borrow().get(1).copied(), again)
        };
        let rest = |picked: Option<usize>, over: At| {
            for _ in 0..200 { std::thread::sleep(std::time::Duration::from_millis(4)); let (light, again) = look(picked, over, false); if !again { return light } }
            panic!("it never comes to rest")
        };
        let row = |i: usize| r(6.0, 6.0 + i as f64 * PICK, 388.0, PICK);
        assert_eq!(rest(Some(0), None).unwrap().0, row(0));
        // On its way down it is longer than a row, and doesn't leave the rows it runs over.
        look(Some(4), None, false);
        std::thread::sleep(std::time::Duration::from_millis(24));
        let (light, again) = look(Some(4), None, false);
        let at = light.unwrap().0;
        assert!(again && at.y > row(0).y && at.y < row(4).y && at.h > PICK, "{at:?}");
        assert_eq!(rest(Some(4), None).unwrap(), (row(4), white(0.12)));
        // Nothing under the mouse and nothing picked: it goes out where it is.
        assert_eq!(rest(None, None), None);
        assert_eq!(rest(None, Some((50.0, row(2).y + 5.0, false))).unwrap().0, row(2));
        // For less movement it is there at once.
        assert_eq!(look(Some(5), None, true), (Some((row(5), white(0.12))), false));
    }
    #[test]
    fn a_panel_grows_to_its_new_height_and_then_rests() {
        let (mut q, mut most) = (Tall::new(100.0), 0.0_f64);
        assert_eq!(q.towards(100.0).h, 100.0);
        // Open for a while before anything changed: it doesn't jump.
        std::thread::sleep(std::time::Duration::from_millis(130));
        q = q.towards(300.0);
        assert!(q.h > 100.0 && q.h < 140.0, "{}", q.h);
        for _ in 0..300 { std::thread::sleep(std::time::Duration::from_millis(4)); q = q.towards(300.0); most = most.max(q.h); if q.h == 300.0 { break } }
        assert!(q.h == 300.0 && most < 306.0, "{} {most}", q.h);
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
