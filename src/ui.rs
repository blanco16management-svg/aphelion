//! How Aphelion looks: the bar, suggestions, corner notes and the little player. Both the Mac and the
//! Windows version draw exactly this; each only supplies the brush.
use crate::net::Party;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::time::Instant;

pub mod marks;
pub mod side;
pub mod tools;
pub mod top;
pub use marks::{Aim, Lifted, MARKS, MarkLook, tall};
pub use top::{BAR, ROW1, address_most};

pub const PICK: f64 = 34.0;
/// Pages lie inside the window: this much of it shows around them, and corners this round.
pub const FRAME: f64 = 8.0;
pub const ROUND: f64 = 10.0;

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
    pub fn mid(&self, w: f64, h: f64) -> R { r(self.x + (self.w - w) / 2.0, self.y + (self.h - h) / 2.0, w, h) }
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
    backdrop(p, w, h, 0.0, look);
    for (c, _) in cards.iter().filter(|c| c.1) { p.line(c.inset(-1.5), ROUND + 1.5, 1.5, tone(look.accent, 1.0)) }
}

// ── the bar ──

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Hit {
    Tab(u32), Close(u32), Sound(u32), Group(String), New, Clear, Tabs,
    /// The name of the space you are in, one of the spaces, and the way to a new one.
    Title, Space(u32), AddSpace,
    Side, Back, Forward, Reload, Star, Split, Shield, Login, Reader, Pop, Address, Music, Downloads, Vpn, Kit, Talk, Menu, /// One of the others you can have there.
    Extra(&'static str),
    /// A bookmark or a folder of them, the rest of them, and the line with their name in the sidebar.
    Mark(crate::marks::Which), Marks, Shelf,
    Minimize, Maximize, Exit,
}
impl Hit {
    /// What it is called in a report. Never which one: not the name of a group, and not which tab.
    pub fn word(&self) -> &'static &'static str {
        match self {
            Hit::Tab(_) => &"a tab", Hit::Close(_) => &"close a tab", Hit::Sound(_) => &"sound of a tab", Hit::Group(_) => &"a group", Hit::New => &"new tab", Hit::Clear => &"clear", Hit::Tabs => &"search tabs",
            Hit::Title => &"name of the space", Hit::Space(_) => &"a space", Hit::AddSpace => &"new space", Hit::Side => &"hide or show the sidebar", Hit::Back => &"back", Hit::Forward => &"forward", Hit::Reload => &"reload",
            Hit::Star => &"star", Hit::Split => &"split view", Hit::Shield => &"shield", Hit::Login => &"saved logins", Hit::Reader => &"reader", Hit::Pop => &"pop out video", Hit::Address => &"address field", Hit::Music => &"music",
            Hit::Downloads => &"downloads", Hit::Vpn => &"vpn", Hit::Kit => &"extensions", Hit::Talk => &"chat", Hit::Menu => &"three dots", Hit::Extra(_) => &"a button you chose", Hit::Mark(crate::marks::Which::Page(_)) => &"a bookmark", Hit::Mark(_) => &"a folder of bookmarks", Hit::Marks => &"more bookmarks", Hit::Shelf => &"the bookmarks in the sidebar", Hit::Minimize => &"minimize", Hit::Maximize => &"maximize", Hit::Exit => &"close the window",
        }
    }
}

/// The icon a tab has while it shows one of Aphelion's own pages.
pub fn own_sign(url: &str) -> &'static str {
    match url.strip_prefix("aphelion://").unwrap_or("").split(['/', '?', '#']).next().unwrap_or("") {
        "settings" => "gear", "history" => "clock", "downloads" => "download", "bookmarks" => "starred", "devices" => "phone",
        "profile" | "handle" => "person", "cards" => "picture", "speed" => "speed", "dev" => "code", _ => "aphelion",
    }
}

#[derive(Clone)]
pub struct TabLook {
    pub id: u32,
    pub name: String,
    pub group: Option<String>,
    pub icon: Option<crate::plat::Icon>,
    pub home: bool,
    /// The icon of one of Aphelion's own pages.
    pub sign: &'static str,
    pub asleep: bool,
    pub loud: bool,
    pub muted: bool,
    pub pinned: bool,
    /// A tile at the top, in every space. The others belong to one.
    pub fav: bool,
    pub space: u32,
    /// The color of its profile. None in Everyday.
    pub profile: Option<Rgb>,
}

/// How strong the line around a group is, in its color.
const EDGE: f64 = 0.42;
/// What a group is called and its color. `key`: what Aphelion knows it by, also when you call it something else.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct GroupLook { pub key: String, pub name: String, pub color: Rgb, pub open: bool }

#[derive(Default)]
pub struct BarLook {
    /// Your tabs stand in a sidebar instead of in a row at the top.
    pub beside: bool,
    /// Nothing but the window's own buttons: the page takes the whole window.
    pub alone: bool,
    pub tabs: Vec<TabLook>,
    pub active: u32,
    /// The groups you gave a name or a color, and the one whose panel is open.
    pub groups: Vec<GroupLook>,
    /// Without the fine line around them. You may turn it off.
    pub unlined: bool,
    pub half: Option<u32>,
    /// The spaces from left to right, the one you are in, and the groups you closed. A private window has none.
    pub spaces: Vec<SpaceLook>,
    pub space: u32,
    pub folded: Vec<(u32, String)>,
    /// The panel of the space is open.
    pub titled: bool,
    /// A tab that could become a favorite is in your hand.
    pub grabbing: bool,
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
    /// How wide the island is at this moment, and how near you are, 0 to 1. Both come from `Motion`, and only the row at the top has one.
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
    /// Your bookmarks, when they are shown. In the sidebar they can be folded up.
    pub marks: Option<std::rc::Rc<[MarkLook]>>,
    pub marks_open: bool,
    /// The buttons you chose, from left to right.
    pub buttons: tools::Buttons,
}


// ── how it moves ──

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Slot { Tab(u32), /// A group in a space. The row at the top knows no spaces, so there that is 0.
    Group(u32, String), New(u32) }
/// How everything is moving right now. The bar is drawn from scratch every time; this is what it remembers. What only one of the two looks
/// needs is in `top` and `side`.
#[derive(Default)]
pub struct Motion {
    pub top: top::Moves,
    pub side: side::Moves,
    pub marks: marks::Moves,
    /// Since when an answer waits in the chat.
    pub news: Cell<Option<Instant>>,
    /// Where everything among the tabs is, or is going.
    pub places: RefCell<Vec<(Slot, R)>>,
    /// A group being dragged by its name, and where its left edge is, or its top in the sidebar.
    pub group: RefCell<Option<(String, f64)>>,
    pub drag: Cell<Option<Hand>>,
    /// Just let go of. It stays on top until it lies in its place.
    pub landing: Cell<Option<u32>>,
    /// Jump instead of glide.
    pub still: Cell<bool>,
    /// How far each tab is on its way to being the active one, how far it has come into the bar, and how far it has been picked up.
    front: RefCell<HashMap<Slot, f64>>,
    risen: RefCell<HashMap<Slot, f64>>,
    lift: RefCell<HashMap<Slot, f64>>,
    /// How high the line around a group in the sidebar is.
    frames: RefCell<HashMap<Slot, f64>>,
    /// The line of light around the address while a page loads.
    run: Cell<Run>,
    last: Cell<Option<Instant>>,
    /// Something hasn't arrived yet: draw again soon.
    pub moving: Cell<bool>,
    /// Nothing moves but the light, and it stays in here. The rest of the bar needn't be drawn again.
    pub lamp: Cell<Option<R>>,
    /// Nothing moves but the address and what is in it, and that stays in here.
    pub isle: Cell<Option<R>>,
    /// That light, and what decides how far it goes on: the tab, whether it loads, how far it is, and whether it is a page of our own.
    fed: Cell<Option<(Light, u32, bool, f64, bool)>>,
    /// The button that is held down, and one whose keyboard shortcut was just used.
    pub down: RefCell<Option<Hit>>,
    pub tapped: RefCell<Option<Hit>>,
    /// How lit each button is right now.
    lit: RefCell<HashMap<Hit, f64>>,
    /// Since when the keys for reload are held, how full the address is by now, and when it was full and the site started over.
    pub pressed: Cell<Option<Instant>>,
    pour: Cell<f64>,
    pub fresh: Cell<Option<Instant>>,
    acts: RefCell<HashMap<Hit, Act>>,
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
impl Motion {
    /// The tabs go from the top to the side, or back. Nothing glides over from there: everything begins where it belongs.
    pub fn moved_house(&self) { self.top.forget(); self.side.forget(); self.marks.forget(); self.places.take(); self.drag.set(None); self.group.take(); self.landing.set(None); self.front.take(); self.risen.take(); self.lift.take(); self.fed.set(None); self.lamp.set(None); self.isle.set(None) }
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
    /// How full the address is while you hold the keys for reload, and how clearly that shows.
    fn poured(&self) -> (f64, f64) {
        if let Some(t) = self.pressed.get() {
            let x = ((t.elapsed().as_secs_f64() - GRACE) / (FULL - GRACE)).clamp(0.0, 1.0);
            // It gathers itself first, and then goes on evenly.
            self.pour.set(0.7 * x + 0.3 * x * x * (3.0 - 2.0 * x));
            self.moving.set(true);
            return (self.pour.get(), (x * 12.0).min(1.0));
        }
        if let Some(t) = self.fresh.get() {
            let k = t.elapsed().as_secs_f64() / FRESH;
            self.moving.set(true);
            if k < 1.0 { self.pour.set(0.0); return (1.0, (1.0 - k).powi(3) * 1.6) }
            self.fresh.set(None);
        }
        // Let go too early, it runs back out.
        let x = self.pour.get() * (-self.dt.get() * 11.0).exp();
        self.pour.set(if x < 0.004 { 0.0 } else { self.moving.set(true); x });
        (self.pour.get(), 1.0)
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
}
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
            Hit::Side => q.dx = -1.2 * hover - 2.5 * nudge,
            Hit::Tabs => q.dy = 1.4 * hover + 2.5 * nudge,
            Hit::Reload => q.turn = 40.0 * hover - 220.0 * pop,
            // These look the same again after a quarter of a turn, and the star after a fifth.
            Hit::New | Hit::AddSpace => q.turn = 90.0 * hover + 60.0 * nudge,
            Hit::Close(_) => q.turn = 90.0 * hover,
            Hit::Star => { q.turn = 72.0 * hover - 50.0 * pop; q.grow += 0.08 * hover - 0.35 * pop }
            Hit::Music => q.turn = -11.0 * hover - 16.0 * nudge,
            Hit::Login => q.turn = -16.0 * hover - 20.0 * nudge,
            Hit::Talk => q.turn = -11.0 * hover - 16.0 * nudge,
            // The three dots stand up, and a gear goes on by one of its eight teeth.
            Hit::Menu => q.turn = 90.0 * hover,
            Hit::Extra("settings") => q.turn = 45.0 * hover + 45.0 * nudge,
            Hit::Pop => { q.dx = 0.9 * hover; q.dy = -0.9 * hover }
            _ => q.grow += 0.09 * hover + 0.12 * nudge,
        }
        q
    }
}
/// How fast a hand moves what it holds, in points a second. What you let go of goes on that fast, and lands from there.
fn thrown(was: f64, v: f64, now: f64, dt: f64) -> f64 {
    // The bar is also drawn between two pictures of the screen, and then hardly any time has passed.
    let pace = (now - was) / dt.max(0.004);
    (v + (pace - v) * (1.0 - (-dt * 45.0).exp())).clamp(-1400.0, 1400.0)
}
/// Leaves softly and lands softly, from 0 to 1.
fn soft(k: f64) -> f64 { let k = k.clamp(0.0, 1.0); k * k * (3.0 - 2.0 * k) }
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

// The edge of a round box, clockwise from the middle of its top. 0 is where it begins, 1 where it is back. `q`: how round.
fn rim_parts(b: &R, q: f64) -> [f64; 9] { let (s, u, t) = (b.w - 2.0 * q, b.h - 2.0 * q, std::f64::consts::FRAC_PI_2 * q); [s / 2.0, t, u, t, s, t, u, t, s / 2.0] }
/// The middle of the corner that part of the edge goes around, and from which angle.
fn corner(b: &R, q: f64, i: usize) -> (f64, f64, f64) { let (l, t, r, d) = (b.x + q, b.y + q, b.x + b.w - q, b.y + b.h - q); match i { 1 => (r, t, -90.0), 3 => (r, d, 0.0), 5 => (l, d, 90.0), _ => (l, t, 180.0) } }
fn rim_at(b: &R, q: f64, t: f64) -> (f64, f64) {
    let parts = rim_parts(b, q);
    let mut d = t.clamp(0.0, 1.0) * parts.iter().sum::<f64>();
    for (i, len) in parts.iter().enumerate() {
        if d > *len && i < 8 { d -= len; continue }
        return match i {
            0 => (b.x + b.w / 2.0 + d, b.y), 2 => (b.x + b.w, b.y + q + d), 4 => (b.x + b.w - q - d, b.y + b.h), 6 => (b.x, b.y + b.h - q - d), 8 => (b.x + q + d, b.y),
            _ => { let (x, y, from) = corner(b, q, i); let k = from.to_radians() + d / q; (x + q * k.cos(), y + q * k.sin()) }
        };
    }
    (b.x + b.w / 2.0, b.y)
}
fn rim(b: &R, q: f64, from: f64, to: f64) -> Vec<Op> {
    let parts = rim_parts(b, q);
    let all = parts.iter().sum::<f64>();
    let (from, to) = (from * all, to * all);
    let p = rim_at(b, q, from / all);
    let (mut ops, mut at) = (vec![Op::Move(p.0, p.1)], 0.0);
    for (i, len) in parts.iter().enumerate() {
        let (a, z) = ((from - at).max(0.0), (to - at).min(*len));
        if z > a {
            if i % 2 == 1 {
                let (x, y, up) = corner(b, q, i);
                ops.extend(crate::icons::arc(x, y, q, up + a / len * 90.0, up + z / len * 90.0).into_iter().filter(|o| !matches!(o, Op::Move(..))));
            } else { let p = rim_at(b, q, (at + z) / all); ops.push(Op::Line(p.0, p.1)) }
        }
        at += len;
    }
    ops
}
/// The line of light the way it looks right now.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Light { /// What it runs around, and how round the corners of that are.
    pub body: R, pub round: f64, /// How far it has come, how bright it is, how much of its flash is left, and where its spark is.
    pub part: f64, pub lit: f64, pub flash: f64, pub spark: f64, pub gold: bool, /// How bright the edge under it is without it.
    pub edge: f64 }
/// How far the light shines around the head of the line.
const SHINE: f64 = 9.0;
/// The line of light: thin, brighter towards its head, which shines. When it closes, all of it flashes once. `gold`: for people on the Thanks page who like it.
pub fn light(p: &dyn Paint, l: &Light) {
    let Light { part, lit, flash, .. } = *l;
    if part <= 0.0 || lit <= 0.0 { return }
    let (edge, q) = (l.body.inset(0.8), l.round - 0.8);
    let tone = |a: f64| l.tone(a);
    let whole = |w: f64, a: f64| p.shape(&rim(&edge, q, 0.0, part), Some(w), tone(a * lit));
    if flash > 0.02 { for w in [9.0, 6.0, 3.8] { whole(w, 0.13 * flash) } }
    if part >= 1.0 { return whole(1.6 + 0.8 * flash, 1.0) }
    for (i, a) in steps().into_iter().enumerate() { p.shape(&rim(&edge, q, part * i as f64 / STEPS as f64, part), Some(1.6), tone(a * lit)) }
    let shine = |t: f64, size: f64, a: f64| { let (x, y) = rim_at(&edge, q, t); p.glow(x, y, size, tone(a * lit)) };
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
        // `q`: how round its corners are, `s` and `u`: how much of its sides is straight, across and down.
        let q = (self.round - 0.8).min(b.h / 2.0).max(1.0);
        let (s, u, cx, cy) = ((b.w - 2.0 * q).max(0.0), (b.h - 2.0 * q).max(0.0), b.x + b.w / 2.0, b.y + b.h / 2.0);
        let (turn, all) = (std::f64::consts::FRAC_PI_2 * q, 2.0 * (s + u) + std::f64::consts::TAU * q);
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
        let (start, head, spark) = (rim_at(&b, q, 0.0), rim_at(&b, q, self.part), rim_at(&b, q, self.spark));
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
                let (dx, up) = ((x - cx).abs() - s / 2.0, dy.abs() - u / 2.0);
                let d = if dx <= 0.0 { up } else if up <= 0.0 { dx } else { (dx * dx + up * up).sqrt() } - q;
                let near = |p: (f64, f64), r: f64| (x - p.0).abs() < r && (y - p.1).abs() < r;
                let (by_head, by_spark) = (!whole && near(head, SHINE), !whole && near(spark, 6.0));
                if d.abs() > reach && !by_head && !by_spark { continue }
                // What is left of what lies below. All of it has one color, so the order doesn't matter.
                let mut left = 1.0;
                if d.abs() <= reach {
                    left *= 1.0 - edge * on_line(d - 0.3, 1.0);
                    if self.flash > 0.02 { for w in [9.0, 6.0, 3.8] { left *= 1.0 - 0.13 * self.flash * self.lit * on_line(d, w) } }
                    if whole { left *= 1.0 - self.lit * on_line(d, 1.6 + 0.8 * self.flash) } else {
                        // Clockwise from the middle of the top. Far inside it doesn't matter, because nothing is drawn there.
                        let (right, above) = (x >= cx, dy < 0.0);
                        let round = |a: f64, b: f64| q * a.max(0.0).atan2(b.max(0.0));
                        let gone = match (dx <= 0.0, up <= 0.0) {
                            (true, _) if above => (x - cx).rem_euclid(all),
                            (true, _) => s / 2.0 + turn + u + turn + cx + s / 2.0 - x,
                            (_, true) if right => s / 2.0 + turn + u / 2.0 + dy,
                            (_, true) => s / 2.0 + turn + u + turn + s + turn + u / 2.0 - dy,
                            _ if right && above => s / 2.0 + round(dx, up),
                            _ if right => s / 2.0 + turn + u + round(up, dx),
                            _ if !above => s / 2.0 + turn + u + turn + s + round(dx, up),
                            _ => all - s / 2.0 - turn + round(up, dx),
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
/// A title without the name of its site at the end, for when there is no room for both. The picture says that already.
fn brief(name: &str) -> Option<&str> {
    let at = [" | ", " - ", " – ", " — ", " · ", " • "].iter().filter_map(|s| name.rfind(s)).max()?;
    Some(name[..at].trim_end()).filter(|s| s.chars().count() > 2)
}
/// Another page comes in from this far, and this quickly. It never goes past its place: its edge would show.
pub const ASIDE: f64 = 24.0;
pub const GLIDE: Spring = (560.0, 1.0);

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
/// Draws the bar, wherever that is, and returns what can be clicked. Later entries lie on top. `w` and `h`: how large it is.
pub fn bar(p: &dyn Paint, l: &BarLook, w: f64, h: f64, over: Option<&Hit>, m: &Motion) -> Vec<(R, Hit)> {
    let hits = if l.beside { side::bar(p, l, w, h, over, m) } else { top::bar(p, l, w, over, m) };
    // What is gone, like the cross of a tab that closed, takes its light and its movement with it.
    if !m.moving.get() {
        let here = |h: &Hit| hits.iter().any(|q| q.1 == *h);
        m.acts.borrow_mut().retain(|h, _| here(h));
        m.lit.borrow_mut().retain(|h, _| here(h));
    }
    hits
}
/// Where the words of the address go while you type.
pub fn address_text(l: &BarLook, w: f64) -> R { if l.beside { side::address_text(l, w) } else { top::address_text(l, w) } }
/// How long the keys for reload are held until a site starts over, how long nothing shows before that begins, and how long you see that it did.
pub const FULL: f64 = 3.0;
const GRACE: f64 = 0.28;
pub const FRESH: f64 = 0.9;
/// The light that fills the address from the left. Its front has no edge: it gets brighter towards it and then runs out.
fn pour(p: &dyn Paint, body: R, round: f64, (full, clear): (f64, f64), tint: Rgb) {
    if full <= 0.0 || clear <= 0.0 { return }
    let deep = tone(tint, 0.2 * clear);
    let whole = |to: f64| {
        p.clip(r(body.x, body.y, to, body.h));
        p.fill(body, round, deep);
        p.unclip();
    };
    if full >= 1.0 { return whole(body.w) }
    // The front starts before the left end and arrives past the right one, so it comes in and leaves softly.
    const SOFT: f64 = 44.0;
    let end = -SOFT * 0.5 + (body.w + SOFT) * full;
    // On whole points of the screen, or the seams between them show.
    let from = ((body.x + end - SOFT * 0.5).max(body.x).ceil() - body.x).clamp(0.0, body.w);
    whole(from);
    // Thin slices, each round like the address itself: a gradient alone would stick out of its corners.
    const STEP: f64 = 2.0;
    let mut x = from;
    while x < (end + SOFT * 0.5).min(body.w) {
        let k = ((end + SOFT * 0.5 - x) / SOFT).clamp(0.0, 1.0);
        let (crest, rest) = ((4.0 * k * (1.0 - k)).powi(2), k * k * (3.0 - 2.0 * k));
        p.clip(r(body.x + x, body.y, STEP.min(body.w - x), body.h));
        p.fill(body, round, blend(tone(tint, 0.2 * clear * rest + 0.13 * clear * crest), white(0.5 * clear), 0.12 * crest));
        p.unclip();
        x += STEP;
    }
}
pub const INVITE: &str = "Search or type a site";
/// The one color for "somebody is there", and how long an answer keeps asking for your eyes, in seconds.
const EMERALD: Rgb = (0.23, 0.82, 0.53);
pub const NEWS: f64 = 30.0;
/// The dot of an answer in the chat. It breathes for half a minute, and then it simply stays. `at`: the button.
fn answered(p: &dyn Paint, at: R, m: &Motion) {
    let t = m.news.get().unwrap_or_else(|| { let t = Instant::now(); m.news.set(Some(t)); t }).elapsed().as_secs_f64();
    let breath = if t < NEWS && !m.still.get() { (0.5 - 0.5 * (t * std::f64::consts::TAU / 2.4).cos()) * ((NEWS - t) / 2.0).min(1.0) } else { 0.0 };
    let (cx, cy, halo) = (at.x + 24.5, at.y + 8.5, 3.5 + 4.5 * breath);
    p.fill(r(cx - halo, cy - halo, 2.0 * halo, 2.0 * halo), halo, tone(EMERALD, 0.26 * breath));
    p.fill(r(cx - 3.5, cy - 3.5, 7.0, 7.0), 3.5, tone(EMERALD, 1.0));
}
/// Windows' own buttons, which Aphelion draws itself there.
pub fn caption(p: &dyn Paint, full: f64, high: f64, zoomed: bool, over: Option<&Hit>, down: Option<&Hit>) -> Vec<(R, Hit)> {
    [("minimize", Hit::Minimize), (if zoomed { "restore" } else { "maximize" }, Hit::Maximize), ("x", Hit::Exit)].into_iter().enumerate().map(|(i, (name, h))| {
        let at = r(full - 138.0 + 46.0 * i as f64, 0.0, 46.0, high);
        let held = down == Some(&h);
        if over == Some(&h) { p.fill(at, 0.0, if h == Hit::Exit { (0.77, 0.17, 0.11, if held { 0.8 } else { 1.0 }) } else { white(if held { 0.06 } else { 0.1 }) }); }
        p.sign(name, at, 15.0, SOFT);
        (at, h)
    }).collect()
}

/// Whether your tabs stand in a sidebar instead of in a row at the top. You choose that in the introduction or in the settings.
static BESIDE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn beside() -> bool { BESIDE.load(std::sync::atomic::Ordering::Relaxed) }
pub fn set_beside(on: bool) { BESIDE.store(on, std::sync::atomic::Ordering::Relaxed) }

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
pub struct Touch { felt: HashMap<(i32, i32), Felt>, run: [Option<Runner>; 2], /// By download: how full its sheet is, and how much is left of its big moment.
    fills: HashMap<u32, (f64, f64)>, last: Option<Instant>, dt: f64, moving: bool, /// How high the panel is right now, when that isn't what it is going to be.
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
pub use side::*;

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

/// The panel where a folder of bookmarks gets its name: a text field that lies on top, at `GROUP_TEXT`.
pub const NAMING: (f64, f64) = (GROUP, 48.0);
pub fn naming(p: &dyn Paint) {
    sheet(p, r(0.0, 0.0, NAMING.0, NAMING.1));
    p.sign("folder", r(14.0, 14.0, 18.0, 20.0), 15.0, INK);
}
/// The panel of a space. Its name is a text field that lies on top, at `GROUP_TEXT`. `into`: the profiles, and which one its new tabs open in.
pub const SPACE: f64 = GROUP;
pub fn space_height(profiles: usize, can_go: bool) -> f64 { 128.0 + if profiles > 1 { 30.0 + 34.0 * profiles as f64 } else { 0.0 } + if can_go { 42.0 } else { 0.0 } }
pub fn space(p: &dyn Paint, icon: &str, icons: &[&str], into: &[(String, Rgb, bool)], can_go: bool, over: At) -> Vec<Spot> {
    let w = SPACE;
    let mut hits: Vec<Spot> = vec![];
    sheet(p, r(0.0, 0.0, w, space_height(into.len(), can_go)));
    p.sign(icon, r(14.0, 14.0, 18.0, 20.0), 15.0, INK);
    let step = (w - 24.0) / 7.0;
    for (i, name) in icons.iter().enumerate() {
        let at = r(12.0 + step * (i % 7) as f64, 44.0 + 37.0 * (i / 7) as f64, step, 37.0);
        let ((k, press), here) = (felt(over, &at), *name == icon);
        let tile = at.mid(33.0, 33.0).inset(1.5 * press);
        if here { p.fill(tile, 9.0, white(0.12)) } else if k > 0.0 { p.fill(tile, 9.0, white(0.06 * k)) }
        p.sign(name, at, 17.0, if here { INK } else { blend(GREY, INK, k) });
        hits.push((at, i, "icon"));
    }
    let mut y = 124.0;
    if into.len() > 1 {
        p.text("New tabs open in", r(18.0, y + 2.0, w - 36.0, 24.0), 12.0, Medium, GREY, Left);
        y += 28.0;
        for (i, (name, color, here)) in into.iter().enumerate() {
            let at = r(8.0, y + 1.0, w - 16.0, 32.0);
            let k = glow(over, &at);
            if k > 0.0 { p.fill(at, 8.0, white(0.06 * k)) }
            p.fill(r(at.x + 13.0, at.y + 12.0, 8.0, 8.0), 4.0, if i == 0 { tone((GREY.0, GREY.1, GREY.2), 0.6) } else { tone(*color, 1.0) });
            p.text(name, r(at.x + 32.0, at.y, at.w - 70.0, at.h), 13.0, Regular, if *here { INK } else { blend(SOFT, INK, k) }, Left);
            if *here { p.sign("check", r(at.x + at.w - 32.0, at.y, 24.0, at.h), 14.0, INK) }
            hits.push((at, i, "profile"));
            y += 34.0;
        }
        y += 2.0;
    }
    if can_go {
        let at = r(8.0, y + 2.0, p.width("Delete Space", 13.0, Regular) + 20.0, 32.0);
        let k = glow(over, &at);
        if k > 0.0 { p.fill(at, 16.0, white(0.06 * k)) }
        p.text("Delete Space", r(at.x + 10.0, at.y, at.w, at.h), 13.0, Regular, blend(GREY, INK, k), Left);
        hits.push((at, 0, "delete"));
    }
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
    p.text(match s.fix { 0 => "Page not working?", _ if s.further => "Still not working?", _ => "The blocker is off here" }, r(X, y, wide, 38.0), 13.0, Regular, INK, Left);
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
/// `id`: which download it is, so that what moves on its row goes along when the rows change places.
pub struct File { pub id: u32, pub name: String, pub line: String, pub part: f64, pub state: State, pub small: Option<crate::plat::Icon> }
pub const SHELF: f64 = 384.0;
const FILE: f64 = 60.0;
pub fn shelf_height(n: usize) -> f64 { if n == 0 { 168.0 } else { 50.0 + n as f64 * FILE + 48.0 } }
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
/// How full the sheet of a file is on its way to `to`, and how much is left of the moment it was complete.
fn filling(id: u32, to: f64, done: bool) -> (f64, f64) {
    TOUCH.with_borrow_mut(|t| {
        let Some(t) = t else { return (to, 0.0) };
        let q = t.fills.entry(id).or_insert((to, if done { 0.0 } else { -1.0 }));
        q.0 += (to - q.0) * (1.0 - (-t.dt * 7.0).exp());
        if (q.0 - to).abs() < 0.002 { q.0 = to } else { t.moving = true }
        // Below zero: it isn't complete yet.
        if !done { q.1 = -1.0 } else if q.1 < 0.0 { q.1 = 1.0; t.moving = true } else if q.1 > 0.0 { q.1 = (q.1 - t.dt / 0.55).max(0.0); t.moving = true }
        (q.0, q.1.max(0.0))
    })
}
pub fn shelf(p: &dyn Paint, files: &[File], over: At) -> Vec<Spot> {
    let (w, h) = (SHELF, shelf_height(files.len()));
    sheet(p, r(0.0, 0.0, w, h));
    let mut hits = vec![];
    p.text("Downloads", r(18.0, 8.0, 200.0, 38.0), 13.5, Medium, INK, Left);
    if files.iter().any(|f| f.state != State::Running) {
        let at = r(w - 70.0, 13.0, 56.0, 28.0);
        p.text("Clear", r(at.x, at.y, at.w - 4.0, at.h), 13.0, Regular, blend(GREY, INK, glow(over, &at)), Right);
        hits.push((at, 0, "clear"));
    }
    if files.is_empty() {
        p.sign("download", r(0.0, 58.0, w, 30.0), 24.0, white(0.3));
        p.text("Nothing here yet", r(0.0, 94.0, w, 20.0), 13.0, Medium, INK, Center);
        p.text("Files you download show up here.", r(0.0, 114.0, w, 20.0), 13.0, Regular, GREY, Center);
    }
    let row = |i: usize| r(8.0, 48.0 + i as f64 * FILE, w - 16.0, FILE);
    run(p, 0, files.iter().enumerate().filter(|f| f.1.state == State::Done).map(|f| row(f.0)).find(|at| on(over, at)), 10.0, 0.05);
    for (i, f) in files.iter().enumerate() {
        let at = row(i);
        let done = f.state == State::Done;
        if done { hits.push((at, i, "open")) }
        let (full, pop) = filling(f.id, if done { 1.0 } else { f.part.clamp(0.0, 1.0) }, done);
        let k = if done { felt(over, &at) } else { (0.0, 0.0) };
        // It comes a little towards you under the mouse, and gives way under a press.
        let size = 42.0 + 2.0 * k.0.min(1.0) - 3.0 * k.1;
        crate::files::draw(p, r(16.0, at.y, 44.0, FILE).mid(size, size), &f.name, if f.state == State::Done && full < 0.995 { State::Running } else { f.state }, full, pop, f.small.as_ref());
        // What you can do with it comes with the mouse. What needs you is always there.
        let near = on(over, &at);
        let keys: &[(&str, &'static str)] = match f.state { State::Running => &[("x", "stop")], State::Done if near => &[("folder", "show")], State::Done => &[], State::Stopped | State::Failed => &[("x", "drop"), ("reload", "retry")], State::Gone => &[("x", "drop")] };
        let mut right = w - 12.0;
        for (sign, what) in keys {
            let b = r(right - 32.0, at.y + (FILE - 32.0) / 2.0, 32.0, 32.0);
            small_button(p, sign, b, over, GREY);
            hits.push((b, i, what));
            right -= 34.0;
        }
        let (x, tw) = (72.0, right - 72.0 - 6.0);
        let run = f.state == State::Running;
        // How far it is, large enough to see from the corner of your eye.
        let mut nw = tw;
        if run && f.part > 0.0 {
            let n = format!("{}%", (f.part * 100.0).min(99.0).floor());
            nw -= 42.0;
            p.text(&n, r(x + tw - 40.0, at.y + 11.0, 40.0, 20.0), 13.0, Medium, SOFT, Right);
        }
        p.text(&middle(&f.name, nw, |s| p.width(s, 13.0, Medium)), r(x, at.y + 11.0, nw, 20.0), 13.0, Medium, if f.state == State::Gone { GREY } else { INK }, Left);
        p.text(&f.line, r(x, at.y + 30.0, tw, 18.0), 12.0, Regular, if f.state == State::Failed { AMBER } else { GREY }, Left);
    }
    if files.is_empty() { return hits }
    let all = r(8.0, h - 44.0, w - 16.0, 36.0);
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

/// The line between two pages, or between a page and its tools. `calm`: only there under the mouse, as at the edge of the sidebar.
pub fn grip(p: &dyn Paint, at: R, hot: bool, calm: bool) {
    if calm && !hot { return }
    let c = white(if hot { 0.5 } else { 0.2 });
    if at.w > at.h { p.fill(at.mid(32.0, 2.0), 1.0, c) } else { p.fill(at.mid(2.0, 32.0), 1.0, c) }
}

/// Laid out like the page a private window opens with.
pub fn locked(p: &dyn Paint, w: f64, h: f64, how: &str) {
    p.fill(r(0.0, 0.0, w, h), 0.0, NIGHT);
    let size = (w * 0.034).clamp(28.0, 40.0);
    let y = 78.0 + (h - 78.0) * 0.45 - size;
    p.text("Locked", r(24.0, y, w - 48.0, size * 1.3), size, Semibold, INK, Center);
    p.text(how, r(24.0, y + size * 1.3 + 8.0, w - 48.0, 24.0), 15.0, Regular, GREY, Center);
    p.text("Press Esc three times to delete everything and close.", r(24.0, y + size * 1.3 + 48.0, w - 48.0, 20.0), 13.0, Regular, GREY, Center);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Draws nothing, but measures text like a real brush would.
    pub(super) struct Blank;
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
    /// Remembers the color of every line.
    #[derive(Default)]
    struct Lines(RefCell<Vec<C>>);
    impl Paint for Lines {
        fn fill(&self, _: R, _: f64, _: C) {}
        fn line(&self, _: R, _: f64, _: f64, c: C) { self.0.borrow_mut().push(c) }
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
    fn the_line_around_groups_is_there_until_you_turn_it_off() {
        let color = COLORS[3];
        for beside in [false, true] {
            let tabs = (1..=4).map(|id| TabLook { id, name: format!("Tab {id}"), group: (id > 2).then(|| "Code".into()), icon: None, home: false, sign: "", asleep: false, loud: false, muted: false, pinned: false, fav: false, space: 1, profile: None }).collect();
            let mut l = BarLook { beside, tabs, active: 1, start: 88.0, web: true, space: 1, spaces: vec![SpaceLook { id: 1, icon: "home".into(), ..Default::default() }], groups: vec![GroupLook { key: "Code".into(), name: "Code".into(), color, open: false }], ..Default::default() };
            let around = |l: &BarLook| { let p = Lines::default(); bar(&p, l, if beside { 264.0 } else { 1200.0 }, 800.0, None, &Motion::default()); p.0.into_inner().into_iter().filter(|c| *c == tone(color, EDGE)).count() };
            assert_eq!(around(&l), 1, "beside {beside}");
            l.unlined = true;
            assert_eq!(around(&l), 0, "beside {beside}");
        }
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

    #[test]
    fn own_pages_have_their_icon() {
        for (u, s) in [("aphelion://settings", "gear"), ("aphelion://settings?privacy", "gear"), ("aphelion://history", "clock"), ("aphelion://newtab", "aphelion"), ("https://settings/", "aphelion")] { assert_eq!(super::own_sign(u), s, "{u}") }
        for u in ["settings", "history", "downloads", "bookmarks", "devices", "profile", "handle", "cards", "speed", "dev", "newtab"] { assert!(crate::icons::has(super::own_sign(&format!("aphelion://{u}"))), "{u}") }
    }
}
