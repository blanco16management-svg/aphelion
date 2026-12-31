//! The sidebar, from top to bottom: window buttons, address, favorites, and the tabs of the space you are in. `lay` says where everything
//! belongs, and `bar` draws it on its way there.
use super::{Align::*, Weight::*, *};

/// Never narrower than the first, as wide as the second until you drag its edge, never wider than the last.
pub const WIDE: (f64, f64, f64) = (224.0, 264.0, 420.0);
/// Air at the left edge. On the right the frame around the page has as much of it.
const IN: f64 = 8.0;
/// The address, and where what hangs from it begins.
const FIELD: (f64, f64) = (46.0, 36.0);
pub const UNDER: f64 = FIELD.0 + FIELD.1 + 6.0;
/// A row and the air to the next one, the name of a group, and the name of a space.
pub const ROW: f64 = 36.0;
const GAP: f64 = 2.0;
const HEAD: f64 = 30.0;
/// How far tabs stand in under the name of their group.
const DEEP: f64 = 12.0;
/// And how far from the line around it.
const EDGED: f64 = 3.0;
/// A favorite, and the air between two of them.
const TILE: f64 = 46.0;
const AIR: f64 = 6.0;
/// Between the pinned tabs and today's. No line, only room.
const PAUSE: f64 = 28.0;
const CORNER: f64 = 10.0;
const TOOL: f64 = 32.0;

/// A space as the sidebar shows it. `mark`: the color of the profile its new tabs open in.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct SpaceLook { pub id: u32, pub name: String, pub icon: String, pub mark: Option<Rgb> }

/// The tabs of one space. Counted from the top of its list, however far that is scrolled.
#[derive(Clone, Debug)]
pub struct Leaf { pub space: u32, pub items: Vec<(Slot, R)>, pub high: f64, /// Where the pinned tabs end and today's begin.
    pub pause: (f64, f64), clear: Option<R> }
/// Where everything belongs.
#[derive(Clone, Debug)]
pub struct Lay { pub favs: Vec<(Slot, R)>, /// Letting go of a tab in here makes it a favorite.
    pub zone: R, /// What a new favorite would take, while there is none yet and a tab is in your hand.
    pub hint: Option<R>, /// Your bookmarks: all of their part, how many of them can be seen, and whether there are more.
    pub marks: R, shelf: (usize, bool), head: R, /// The part of the lists that can be seen.
    pub list: R, pub leaves: Vec<Leaf>, tools: f64, dots: f64 }

pub fn lay(l: &BarLook, w: f64, h: f64) -> Lay {
    let inner = w - IN;
    let favs: Vec<&TabLook> = l.tabs.iter().filter(|t| t.fav).collect();
    let n = if favs.is_empty() { l.grabbing as usize } else { favs.len() };
    // They fill the row, and there are never so many in it that they get narrow.
    let most = (((inner + AIR) / (54.0 + AIR)) as usize).max(3);
    let cols = n.clamp(1, most.min(5));
    let tile = (inner - AIR * (cols - 1) as f64) / cols as f64;
    let top = FIELD.0 + FIELD.1 + 10.0;
    let at = |i: usize| r(IN + (i % cols) as f64 * (tile + AIR), top + (i / cols) as f64 * (TILE + AIR), tile, TILE);
    let rows = n.div_ceil(cols) as f64;
    let below = if n == 0 { top - 2.0 } else { top + rows * (TILE + AIR) + 4.0 };
    let (high, seen, more) = marks::part(l, below, h);
    let shelf = r(IN, below, inner, high);
    let head = r(IN, below + high, inner, HEAD);
    let dots = h - 8.0 - TOOL;
    let tools = if one_row(l, w) { dots } else { dots - TOOL - 2.0 };
    let y = head.y + head.h + 2.0;
    let list = r(0.0, y, w, tools - 4.0 - y);
    let ids: Vec<u32> = if l.spaces.is_empty() { vec![l.space] } else { l.spaces.iter().map(|s| s.id).collect() };
    let leaves = ids.into_iter().map(|space| {
        let mine: Vec<&TabLook> = l.tabs.iter().filter(|t| !t.fav && t.space == space).collect();
        let (mut items, mut y) = (vec![], 0.0);
        let mut put = |s: Slot, deep: f64, high: f64, y: &mut f64| { items.push((s, r(IN + deep, *y, inner - deep - if deep > 0.0 { EDGED } else { 0.0 }, high))); *y += high + GAP };
        for t in mine.iter().filter(|t| t.pinned) { put(Slot::Tab(t.id), 0.0, ROW, &mut y) }
        let from = y;
        let (pins, loose) = (y > 0.0, mine.iter().filter(|t| !t.pinned).count());
        if pins { y += PAUSE - GAP }
        let side = |y: f64| r(w - 58.0, y, 58.0, 24.0);
        // Without pinned tabs it stands beside the name of the space.
        let clear = (loose > 1).then(|| if pins { side(from + (PAUSE - GAP - 24.0) / 2.0) } else { side(head.y - list.y + 3.0) });
        let pause = (from, y);
        put(Slot::New(space), 0.0, ROW, &mut y);
        let mut was: Option<&str> = None;
        for t in mine.iter().filter(|t| !t.pinned) {
            let g = t.group.as_deref();
            // A little air around a group and its line.
            if g != was && (g.is_some() || was.is_some()) { y += 7.0 }
            if let Some(g) = g && was != Some(g) { put(Slot::Group(space, g.into()), 0.0, HEAD, &mut y) }
            was = g;
            // In a closed group only the one you are on can be seen.
            let shut = g.is_some_and(|g| l.folded.iter().any(|f| f.0 == space && f.1 == g));
            if !shut || t.id == l.active || Some(t.id) == l.half { put(Slot::Tab(t.id), if g.is_some() { DEEP } else { 0.0 }, ROW, &mut y) }
        }
        Leaf { space, items, high: y + 6.0, pause, clear }
    }).collect();
    Lay { favs: favs.iter().enumerate().map(|(i, t)| (Slot::Tab(t.id), at(i))).collect(), marks: shelf, shelf: (seen, more), zone: r(0.0, FIELD.0 + FIELD.1, w, below - FIELD.0 - FIELD.1), hint: (favs.is_empty() && n > 0).then(|| at(0)), head, list, leaves, tools, dots }
}

/// With one space there is nothing to switch to: then all buttons at the bottom share one row, if they fit.
fn one_row(l: &BarLook, w: f64) -> bool {
    l.spaces.is_empty() || l.spaces.len() == 1 && IN - 2.0 + TOOL * (2 + mine(l, w).len() + tools::sometimes(l)) as f64 <= w
}
/// The buttons you chose, as far as there is room beside what is only sometimes there.
fn mine(l: &BarLook, w: f64) -> Vec<&'static tools::Extra> { tools::fitting(l, ((w - IN + 2.0) / TOOL - 2.0 - tools::sometimes(l) as f64).max(0.0) as usize) }

/// The favorites and the tabs of this space, where they are in the sidebar when its list is scrolled this far.
pub fn places(l: &BarLook, w: f64, h: f64, roll: f64) -> Vec<(Slot, R)> {
    let d = lay(l, w, h);
    let mine = d.leaves.iter().find(|q| q.space == l.space);
    d.favs.iter().cloned().chain(mine.into_iter().flat_map(|q| &q.items).map(|(s, a)| (s.clone(), R { y: a.y + d.list.y - roll, ..*a }))).collect()
}
/// The middle of the first of today's tabs in a new window.
pub const FIRST: f64 = 180.0;

// ── how it moves ──

/// Where something is, how large, and how fast all of that changes.
#[derive(Clone, Copy, Default, Debug)]
struct Card { at: [f64; 4], v: [f64; 4] }
impl Card {
    fn new(a: R) -> Card { Card { at: [a.x, a.y, a.w, a.h], v: [0.0; 4] } }
    fn r(&self) -> R { r(self.at[0], self.at[1], self.at[2], self.at[3]) }
}
/// Which space is in sight, as a number between them, how fast that changes, and whether two fingers hold it.
#[derive(Clone, Copy, Default)]
struct Turn { at: f64, v: f64, held: bool }
/// How far a list is scrolled, and how far it is going to be.
#[derive(Clone, Copy, Default)]
struct Roll { at: f64, to: f64 }
/// The light behind the active tab: how far its four sides still are from that tab's, so on a tab that moves it lies perfectly still.
#[derive(Clone, Copy)]
struct Pill { on: u32, off: Card, at: R }
/// A tab in your hand: which one, where the mouse is, and what part of its width and height is before the mouse.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Hand { pub id: u32, pub x: f64, pub y: f64, pub fx: f64, pub fy: f64 }

/// What only the sidebar remembers.
#[derive(Default)]
pub struct Moves {
    seen: RefCell<HashMap<Slot, Card>>,
    /// What was there the last time, and what has left since then and fades: how much of it is still there.
    order: RefCell<Vec<(Slot, TabLook, R)>>,
    gone: RefCell<Vec<(TabLook, R, f64)>>,
    /// The spaces that could be seen the last time.
    leaves: RefCell<Vec<u32>>,
    turn: Cell<Turn>,
    rolls: RefCell<HashMap<u32, Roll>>,
    /// The tab that was brought into sight last.
    sight: Cell<u32>,
    pill: Cell<Option<Pill>>,
}
impl Moves { pub fn forget(&self) { self.seen.take(); self.order.take(); self.gone.take(); self.leaves.take(); self.turn.take(); self.sight.take(); self.pill.take(); } }

impl Motion {
    /// Where the light behind the active tab is. When you go to another one it runs there, the front end ahead of the back end, so it stretches
    /// on the way. `loose`: it may run, and doesn't lie in your hand.
    fn slab(&self, on: u32, at: R, loose: bool) -> R {
        let now = [at.x, at.y, at.w, at.h];
        let mut q = self.side.pill.get().unwrap_or(Pill { on, off: Card::default(), at });
        if self.still.get() || !loose { q = Pill { on, off: Card::default(), at } }
        else if q.on != on {
            let was = [q.at.x, q.at.y, q.at.x + q.at.w, q.at.y + q.at.h];
            let to = [at.x, at.y, at.x + at.w, at.y + at.h];
            q = Pill { on, off: Card { at: std::array::from_fn(|i| was[i] - to[i]), v: q.off.v }, at };
        }
        // left, top, right, bottom. The end that goes first is the one on the side it goes to.
        let down = q.off.at[1] + q.off.at[3] < 0.0;
        for i in 0..4 {
            let ahead = match i { 1 => !down, 3 => down, _ => true };
            swing(&mut q.off.at[i], &mut q.off.v[i], 0.0, if ahead { (760.0, 0.82) } else { (400.0, 0.86) }, self.dt.get());
            if q.off.at[i].abs() < 0.3 && q.off.v[i].abs() < 6.0 { (q.off.at[i], q.off.v[i]) = (0.0, 0.0) } else { self.moving.set(true) }
        }
        let o = q.off.at;
        q.at = r(now[0] + o[0], now[1] + o[1], (now[2] + o[2] - o[0]).max(20.0), (now[3] + o[3] - o[1]).max(20.0));
        self.side.pill.set(Some(q));
        q.at
    }
    // ── fingers ──

    /// Two fingers move the list of this space up or down.
    pub fn roll(&self, space: u32, by: f64) { let mut all = self.side.rolls.borrow_mut(); let q = all.entry(space).or_default(); q.to = (q.to + by).max(0.0); q.at = q.to }
    pub fn rolled(&self, space: u32) -> f64 { self.side.rolls.borrow().get(&space).map_or(0.0, |q| q.at) }
    /// Two fingers go sideways: the spaces follow them. `by`: in widths of the sidebar. Past the first and the last it gets harder.
    pub fn swipe(&self, by: f64, all: usize) {
        let mut t = self.side.turn.get();
        let end = (all.max(1) - 1) as f64;
        let hard = if t.at < 0.0 && by < 0.0 || t.at > end && by > 0.0 { 0.25 } else { 1.0 };
        (t.at, t.held) = ((t.at + by * hard).clamp(-0.3, end + 0.3), true);
        t.v += (by / 0.016 - t.v) * 0.4;
        self.side.turn.set(t);
    }
    /// They were lifted: the space it comes to rest on.
    pub fn settle(&self, all: usize) -> usize {
        let mut t = self.side.turn.get();
        t.held = false;
        t.v = t.v.clamp(-6.0, 6.0);
        self.side.turn.set(t);
        (t.at + t.v * 0.12).round().clamp(0.0, (all.max(1) - 1) as f64) as usize
    }
    pub fn swiping(&self) -> bool { self.side.turn.get().held }
    fn turned(&self, to: f64, first: bool) -> f64 {
        let mut t = self.side.turn.get();
        if first || self.still.get() && !t.held { t = Turn { at: to, ..Default::default() } } else if !t.held {
            swing(&mut t.at, &mut t.v, to, (360.0, 0.92), self.dt.get());
            if (t.at - to).abs() < 0.002 && t.v.abs() < 0.03 { t = Turn { at: to, ..Default::default() } } else { self.moving.set(true) }
        }
        self.side.turn.set(t);
        t.at
    }
}
// ── the address ──

pub fn address_box(w: f64) -> R { r(IN, FIELD.0, w - IN, FIELD.1) }
/// The buttons at its right end after the star, and whether it says "Not secure" in words. A narrow sidebar has no room for all of that beside
/// the name of the site, so the words go first, then the video and then the reader. All of them are in the menu as well.
fn keys(l: &BarLook, w: f64) -> ([bool; 3], bool) {
    let free = w - IN - 38.0 - 10.0 - 28.0 * !l.private as u8 as f64 - 72.0;
    let mut on = [l.login, l.reader.is_some(), l.video];
    let n = |on: &[bool; 3]| on.iter().filter(|b| **b).count() as f64 * 28.0;
    let says = l.insecure && n(&on) + 76.0 <= free;
    for i in [2, 1] { if n(&on) > free { on[i] = false } }
    (on, says)
}
/// What there is beside its words, left and right.
fn sides(l: &BarLook, near: f64, w: f64) -> (f64, f64) {
    let (on, says) = keys(l, w);
    let n = if l.web { star(l, near) + on.iter().filter(|b| **b).count() as f64 } else { 0.0 };
    (if says { 114.0 } else { 38.0 }, 10.0 + 28.0 * n)
}
fn star(l: &BarLook, near: f64) -> f64 { if l.private { 0.0 } else if !l.starred { near } else { 1.0 } }
/// Where its text goes, clear of the buttons on both sides.
pub fn address_text(l: &BarLook, w: f64) -> R {
    let a = address_box(w);
    let (left, right) = if l.typing { (36.0, 12.0) } else { sides(l, 0.0, w) };
    r(a.x + left, a.y, a.w - left - right, a.h)
}

// ── drawing ──

/// One row, one tile or one name that is about to be drawn. `to`: where it belongs, `clip`: the list it is in, `live`: it can be clicked.
struct Shown<'a> { slot: Slot, to: R, at: R, tab: Option<&'a TabLook>, live: bool, list: bool }

fn whole(a: R, c: &R) -> R { let (x, y, x2, y2) = (a.x.max(c.x), a.y.max(c.y), (a.x + a.w).min(c.x + c.w), (a.y + a.h).min(c.y + c.h)); r(x, y, x2 - x, y2 - y) }

/// Draws the sidebar and returns what can be clicked. Later entries lie on top.
pub fn bar(p: &dyn Paint, l: &BarLook, w: f64, h: f64, over: Option<&Hit>, m: &Motion) -> Vec<(R, Hit)> {
    let mut hits: Vec<(R, Hit)> = vec![];
    backdrop(p, w, h, 0.0, &l.back_drop);
    if l.alone { return hits }
    m.begin();
    if l.talk != Some(true) { m.news.set(None) }
    let d = lay(l, w, h);
    let lit = |h: &Hit| m.lit(h, over);
    let (still, dt) = (m.still.get(), m.dt.get());
    let was = m.side.seen.borrow().clone();
    let first = was.is_empty();
    let seen: RefCell<HashMap<Slot, Card>> = RefCell::default();
    let glide = |s: &Slot, to: R, new: Option<R>, jump: bool| -> R {
        let mut c = was.get(s).copied().unwrap_or_else(|| Card::new(new.unwrap_or(to)));
        let goal = [to.x, to.y, to.w, to.h];
        if still || jump { c = Card::new(to) } else {
            for i in 0..4 { swing(&mut c.at[i], &mut c.v[i], goal[i], if i < 2 { (620.0, 0.8) } else { (620.0, 1.0) }, dt) }
            if (0..4).all(|i| (c.at[i] - goal[i]).abs() < 0.3 && c.v[i].abs() < 6.0) { c = Card::new(to) } else { m.moving.set(true) }
        }
        seen.borrow_mut().insert(s.clone(), c);
        c.r()
    };
    // What is in your hand is where your hand is. `base`: how far what is drawn lies from where it counts from.
    let in_hand = |s: &Slot, to: R, base: (f64, f64)| -> Option<R> {
        let q = m.drag.get().filter(|q| *s == Slot::Tab(q.id))?;
        let mut c = was.get(s).copied().unwrap_or_else(|| Card::new(to));
        for (i, goal) in [(2, to.w), (3, to.h)] { if still { c.at[i] = goal } else { swing(&mut c.at[i], &mut c.v[i], goal, (620.0, 1.0), dt); if (c.at[i] - goal).abs() > 0.3 { m.moving.set(true) } } }
        let now = [q.x - q.fx * c.at[2] - base.0, q.y - q.fy * c.at[3] - base.1];
        for i in 0..2 { c.v[i] = if still { 0.0 } else { thrown(c.at[i], c.v[i], now[i], dt) }; if c.v[i].abs() > 12.0 { m.moving.set(true) } c.at[i] = now[i] }
        seen.borrow_mut().insert(s.clone(), c);
        Some(R { x: c.at[0] + base.0, y: c.at[1] + base.1, ..c.r() })
    };

    // ── where everything is right now ──
    let here = d.leaves.iter().position(|q| q.space == l.space).unwrap_or(0);
    let turn = m.turned(here as f64, first);
    let mut shown: Vec<Shown> = vec![];
    let look = |id: u32| l.tabs.iter().find(|t| t.id == id);
    for (s, to) in &d.favs {
        let at = in_hand(s, *to, (0.0, 0.0)).unwrap_or_else(|| glide(s, *to, None, first));
        let Slot::Tab(id) = s else { continue };
        shown.push(Shown { slot: s.clone(), to: *to, at, tab: look(*id), live: true, list: false });
    }
    let (before, mut now) = (m.side.leaves.borrow().clone(), vec![]);
    let carried = m.group.borrow().clone();
    // The name of each space, and what stands beside its list without being in it.
    let mut heads: Vec<(usize, f64, f64)> = vec![];
    for (i, leaf) in d.leaves.iter().enumerate() {
        let off = ((i as f64 - turn) * w).round();
        if off.abs() >= w { continue }
        now.push(leaf.space);
        let fresh = first || !before.contains(&leaf.space);
        let most = (leaf.high - d.list.h).max(0.0);
        let roll = {
            let mut all = m.side.rolls.borrow_mut();
            let q = all.entry(leaf.space).or_default();
            // Another tab: it has to be in sight.
            if i == here && m.side.sight.get() != l.active && let Some((_, a)) = leaf.items.iter().find(|q| q.0 == Slot::Tab(l.active)) {
                if a.y < q.to + 4.0 { q.to = a.y - 8.0 } else if a.y + a.h > q.to + d.list.h { q.to = a.y + a.h - d.list.h + 8.0 }
            }
            q.to = q.to.clamp(0.0, most);
            if still || fresh || (q.at - q.to).abs() < 0.3 { q.at = q.to } else { q.at += (q.to - q.at) * (1.0 - (-dt * 20.0).exp()); m.moving.set(true) }
            q.at
        };
        heads.push((i, off, roll));
        let live = i == here && off.abs() < 1.0;
        let base = (off, -roll);
        // A group in your hand brings its tabs.
        let lift = carried.as_ref().filter(|_| i == here).and_then(|c| leaf.items.iter().find(|q| q.0 == Slot::Group(leaf.space, c.0.clone())).map(|q| c.1 - (d.list.y + q.1.y - roll)));
        for (s, a) in &leaf.items {
            let to = r(a.x, d.list.y + a.y, a.w, a.h);
            let tab = if let Slot::Tab(id) = s { look(*id) } else { None };
            let mine = carried.as_ref().is_some_and(|c| match s { Slot::Group(_, g) => *g == c.0, Slot::Tab(_) => tab.is_some_and(|t| t.group.as_ref() == Some(&c.0)), _ => false });
            let at = if let Some(at) = in_hand(s, to, base) { at } else if let Some(y) = lift.filter(|_| mine) {
                seen.borrow_mut().insert(s.clone(), Card::new(R { y: to.y + y, ..to }));
                R { x: to.x + off, y: to.y + y - roll, ..to }
            } else {
                // What comes out of a group comes out from under its name.
                let new = tab.and_then(|t| t.group.as_ref()).and_then(|g| was.get(&Slot::Group(leaf.space, g.clone()))).map(|c| R { y: c.at[1] + 6.0, ..to }).unwrap_or(R { y: to.y - 10.0, ..to });
                let a = glide(s, to, Some(new), fresh);
                R { x: a.x + off, y: a.y - roll, ..a }
            };
            shown.push(Shown { slot: s.clone(), to: R { x: to.x + off, y: to.y - roll, ..to }, at, tab, live, list: true });
        }
    }
    m.side.sight.set(l.active);
    *m.places.borrow_mut() = shown.iter().filter(|q| q.live).map(|q| (q.slot.clone(), q.to)).collect();
    // What was closed fades where it was.
    let calm_leaves = now.iter().all(|s| before.contains(s)) && before.len() == now.len();
    let mut gone = m.side.gone.take();
    if !still && !first && calm_leaves {
        for (s, t, at) in m.side.order.take() { if !shown.iter().any(|q| q.slot == s) { gone.push((t, at, 1.0)) } }
    }
    gone.retain_mut(|g| { g.2 -= dt / 0.13; g.2 > 0.0 && !still });
    if !gone.is_empty() { m.moving.set(true) }
    *m.side.order.borrow_mut() = shown.iter().filter_map(|q| Some((q.slot.clone(), q.tab?.clone(), q.at))).collect();
    *m.side.leaves.borrow_mut() = now;

    marks::section(p, l, d.marks, d.shelf, over, m, &mut hits);

    // ── the light behind the active tab, under everything ──
    let zone = r(0.0, d.zone.y, w, d.list.y + d.list.h - d.zone.y);
    let held = m.drag.get().map(|q| q.id);
    if let Some(q) = shown.iter().find(|q| q.slot == Slot::Tab(l.active)) {
        let away = (q.at.y - q.to.y).abs() + (q.at.x - q.to.x).abs() > 1.0;
        let loose = held != Some(l.active) && !(m.landing.get() == Some(l.active) && away) && carried.is_none() && (turn - here as f64).abs() < 0.002 && !first;
        let at = m.slab(l.active, q.at, loose);
        // On its way it may pass the name of the space. At rest it stays in its list like its tab.
        let runs = (at.y - q.at.y).abs() + (at.h - q.at.h).abs() > 1.0;
        if held != Some(l.active) {
            p.clip(if q.list && !runs { d.list } else { zone });
            p.fill(at, CORNER + 2.0 * !q.list as u8 as f64, white(0.14));
            p.unclip();
        }
    } else { m.side.pill.set(None) }

    // ── tabs ──
    let part = |at: &R| if at.y < d.list.y { ((at.y + at.h - d.list.y) / at.h).clamp(0.0, 1.0) } else { ((d.list.y + d.list.h - at.y) / at.h).clamp(0.0, 1.0) };
    let tab = |t: &TabLook, at: R, life: f64, lifted: f64, reach: Option<R>, hits: &mut Vec<(R, Hit)>| {
        let s = Slot::Tab(t.id);
        let front = m.ease(&m.front, &s, (t.id == l.active) as u8 as f64, if first { 1.0 } else { 0.0 }, 28.0);
        let risen = if life < 1.0 { 1.0 } else { m.ease(&m.risen, &s, 1.0, if first || was.contains_key(&s) { 1.0 } else { 0.0 }, 16.0) };
        let (own, closing, sound) = (lit(&Hit::Tab(t.id)), lit(&Hit::Close(t.id)), lit(&Hit::Sound(t.id)));
        let hover = own.max(closing).max(sound).min(1.0);
        let round = if t.fav { CORNER + 2.0 } else { CORNER };
        if lifted > 0.0 {
            // It comes off the list a little, so it throws a shadow.
            for d in [4.0, 3.0, 2.0, 1.0] { p.fill(r(at.x - d, at.y + 2.0 - d * 0.5, at.w + 2.0 * d, at.h + d * 1.5), round + d, (0.0, 0.0, 0.0, 0.1 * lifted)) }
            p.fill(at.inset(-0.8 * lifted), round, (0.15, 0.153, 0.162, lifted));
        }
        let life = life * risen;
        let press = m.act(&Hit::Tab(t.id), over).press.0.clamp(-1.0, 1.0) * (1.0 - lifted);
        let body = at.inset(0.9 * press);
        let rest = (if t.fav { 0.06_f64 } else if Some(t.id) == l.half { 0.08 } else { 0.0 }).max((if t.fav { 0.1 } else { 0.055 }) * hover) * (1.0 - front) * (1.0 - lifted);
        p.dim(life);
        if rest > 0.0 { p.fill(body, round, white(rest)) }
        if let Some(a) = reach { hits.push((a, Hit::Tab(t.id))) }
        let size = if t.fav { 20.0 } else { 16.0 };
        let pic = if t.fav { at.mid(size, size) } else { r(at.x + 11.0, at.y + (at.h - size) / 2.0, size, size) };
        // One that sleeps has a dim picture, until you come near.
        if t.asleep { p.dim(life * (0.5 + 0.5 * hover.max(front))) }
        if t.home { p.sign(t.sign, pic, size - 1.0, blend(GREY, INK, front)) } else if let Some(i) = &t.icon { site_icon(p, i, pic) } else { p.letter(&t.name, pic) }
        p.dim(life);
        if let Some(c) = t.profile { mark(p, pic, c) }
        let loud = t.loud || t.muted;
        if t.fav {
            if loud { let dot = r(at.x + at.w / 2.0 + 5.0, at.y + 6.0, 15.0, 15.0); p.fill(dot, 7.5, (0.1, 0.103, 0.11, 1.0)); p.sign(if t.muted { "mute" } else { "sound" }, dot, 10.5, if t.muted { RED } else { INK }) }
            return p.dim(1.0);
        }
        let place = |n: f64| r(at.x + at.w - 3.0 - 28.0 * n, at.y + (at.h - 28.0) / 2.0, 28.0, 28.0);
        // A pinned one is never closed by accident.
        let shuts = !t.pinned;
        let mut room = at.w - 38.0 - 10.0;
        if loud {
            let b = place(if shuts { 2.0 } else { 1.0 });
            if sound > 0.0 { p.fill(b.mid(24.0, 24.0), 7.0, white(0.09 * sound)) }
            p.sign(if t.muted { "mute" } else { "sound" }, b, 14.5, if t.muted { RED } else { blend(GREY, INK, sound.max(front * 0.6)) });
            if let Some(a) = reach { hits.push((whole(b, &a), Hit::Sound(t.id))) }
            room = b.x - at.x - 38.0 - 4.0;
        } else if shuts && hover > 0.0 { room = at.w - 38.0 - 3.0 - 28.0 - 4.0 }
        let quiet = if t.asleep { tone((GREY.0, GREY.1, GREY.2), 0.75) } else { GREY };
        // An open page to start from has another name than the button for a new one, right above it.
        let name = if t.home && t.name == "New tab" { "Home" } else { brief(&t.name).filter(|_| p.width(&t.name, 13.0, Medium) > room).unwrap_or(&t.name) };
        p.text(name, r(at.x + 38.0, at.y, room, at.h), 13.0, Medium, blend(blend(quiet, SOFT, 0.45 + 0.55 * hover), INK, front.max(lifted)), Left);
        if shuts && hover > 0.0 {
            let (b, a) = (place(1.0), m.act(&Hit::Close(t.id), over));
            if closing > 0.0 { let d = 24.0 * (0.75 + 0.25 * a.hover.0); p.fill(b.mid(d, d), 7.0, white(0.1 * closing)) }
            let ink = blend(GREY, INK, closing);
            p.pose("x", b, 13.0, (ink.0, ink.1, ink.2, ink.3 * hover), a.pose(&Hit::Close(t.id)));
        }
        if shuts && let Some(a) = reach { hits.push((whole(place(1.0), &a), Hit::Close(t.id))) }
        p.dim(1.0);
    };
    let name = |g: &str, space: u32, at: R, reach: Option<R>, hits: &mut Vec<(R, Hit)>, solid: bool| {
        let q = l.group(g);
        let h = Hit::Group(g.into());
        let shut = l.folded.iter().any(|f| f.0 == space && f.1 == g);
        let glow = if reach.is_some() { lit(&h).max(q.open as u8 as f64) } else { 0.0 };
        let bed = R { x: at.x + EDGED, w: at.w - 2.0 * EDGED, ..at };
        if solid { p.fill(bed, CORNER, (0.15, 0.153, 0.162, 1.0)) } else if glow > 0.0 { p.fill(bed, CORNER, white(0.055 * glow)) }
        let v = part(&at);
        p.dim(if solid { 1.0 } else { v });
        let ink = |v: f64| 0.5 + 0.5 * v;
        p.sign("folder", r(at.x + 11.0, at.y, 16.0, at.h), 14.5, tone(q.color, 0.95));
        // An arrow comes when you are near, and stays on a closed one, with how many tabs are in it.
        let turn = m.ease(&m.front, &Slot::Group(space, g.into()), shut as u8 as f64, if first { 1.0 } else { 0.0 }, 18.0);
        let arrow = r(at.x + at.w - 31.0, at.y, 28.0, at.h);
        let there = glow.min(1.0).max(turn);
        if there > 0.0 { p.pose("down", arrow, 11.0, tone((GREY.0, GREY.1, GREY.2), there), Pose { turn: -90.0 * turn, ..Pose::REST }) }
        let n = l.tabs.iter().filter(|t| t.space == space && !t.pinned && t.group.as_deref() == Some(g)).count().to_string();
        if turn > 0.0 { p.text(&n, r(at.x + at.w - 62.0, at.y, 30.0, at.h), 12.0, Regular, (GREY.0, GREY.1, GREY.2, turn), Right) }
        p.text(&q.name, r(at.x + 38.0, at.y, at.w - 38.0 - 66.0, at.h), 12.5, Medium, tone((ink(q.color.0), ink(q.color.1), ink(q.color.2)), 1.0), Left);
        p.dim(1.0);
        if let Some(a) = reach { hits.push((a, h)) }
    };
    // Pressing between two rows is pressing one of them. Only what is really empty moves the window.
    let reach = |q: &Shown| q.live.then(|| if q.list { whole(r(0.0, q.at.y - 1.0, w, q.at.h + 2.0), &d.list) } else { q.at.inset(-AIR / 2.0) }).filter(|a| a.h > 0.0);
    if let Some(a) = d.hint { p.fill(a, CORNER + 2.0, white(0.045)); p.text("Drop here for Favorites", a, 12.5, Medium, GREY, Center) }
    let mut top: Option<(usize, f64)> = None;
    let on_top = |i: usize, q: &Shown| -> Option<f64> {
        let Slot::Tab(id) = q.slot else { return None };
        if held == Some(id) { return Some(m.ease(&m.lift, &q.slot, 1.0, 0.0, 40.0)) }
        if m.landing.get() != Some(id) { return None }
        let _ = i;
        let up = m.ease(&m.lift, &q.slot, 0.0, 1.0, 14.0);
        if up == 0.0 && (q.at.y - q.to.y).abs() + (q.at.x - q.to.x).abs() < 0.5 { m.landing.set(None); return None }
        Some(up)
    };
    for (i, q) in shown.iter().enumerate().filter(|q| !q.1.list) {
        if let Some(up) = on_top(i, q) { top = Some((i, up)); continue }
        if let Some(t) = q.tab { tab(t, q.at, 1.0, 0.0, reach(q), &mut hits) }
    }
    // A fine line in its color around every group, from its name to its last tab. When tabs come and go, it grows and shrinks with them.
    let frame = |space: u32, g: &str| {
        if l.unlined { return }
        let key = Slot::Group(space, g.into());
        let Some(head) = shown.iter().find(|q| q.list && q.slot == key) else { return };
        let end = shown.iter().filter(|q| q.list && q.tab.is_some_and(|t| t.space == space && !t.pinned && t.group.as_deref() == Some(g))).map(|q| q.to.y + q.to.h).fold(head.to.y + head.to.h, f64::max);
        let high = m.ease(&m.frames, &key, end - head.to.y, end - head.to.y, 20.0);
        p.line(r(head.at.x + 0.5, head.at.y - 1.5, head.at.w - 1.0, high + 3.0), CORNER + 1.5, 1.0, tone(l.group(g).color, EDGE));
    };
    p.clip(d.list);
    let loose = |q: &&Shown| carried.as_ref().is_none_or(|c| !q.live || !matches!(&q.slot, Slot::Group(_, g) if *g == c.0));
    for q in shown.iter().filter(|q| q.list).filter(loose) { if let Slot::Group(s, g) = &q.slot { frame(*s, g) } }
    p.unclip();
    p.clip(d.list);
    for (t, at, k) in gone.iter().filter(|g| !g.0.fav) { tab(t, *at, *k * part(at), 0.0, None, &mut vec![]) }
    let group_held = |q: &Shown| carried.as_ref().is_some_and(|c| q.live && match &q.slot { Slot::Group(_, g) => *g == c.0, _ => q.tab.is_some_and(|t| t.group.as_ref() == Some(&c.0)) });
    for (i, q) in shown.iter().enumerate().filter(|q| q.1.list && !group_held(q.1)) {
        if q.at.y + q.at.h <= d.list.y || q.at.y >= d.list.y + d.list.h { if held.is_none() || q.slot != Slot::Tab(held.unwrap_or(0)) { continue } }
        if let Some(up) = on_top(i, q) { top = Some((i, up)); continue }
        match (&q.slot, q.tab) {
            (Slot::Tab(_), Some(t)) => tab(t, q.at, part(&q.at), 0.0, reach(q), &mut hits),
            (Slot::Group(s, g), _) => name(g, *s, q.at, reach(q), &mut hits, false),
            (Slot::New(_), _) => {
                let (glow, a) = if q.live { (lit(&Hit::New), m.act(&Hit::New, over)) } else { (0.0, Act::default()) };
                p.dim(part(&q.at));
                if glow > 0.0 { p.fill(q.at.inset(0.9 * a.press.0.clamp(-1.0, 1.0)), CORNER, white(0.055 * glow)) }
                let c = blend(GREY, INK, glow);
                p.pose("plus", r(q.at.x + 11.0, q.at.y, 16.0, q.at.h), 16.0, c, a.pose(&Hit::New));
                p.text("New Tab", r(q.at.x + 38.0, q.at.y, q.at.w - 48.0, q.at.h), 13.0, Medium, c, Left);
                p.dim(1.0);
                if let Some(a) = reach(q) { hits.push((a, Hit::New)) }
            }
            _ => {}
        }
    }
    for q in shown.iter().filter(|q| group_held(q)) {
        match (&q.slot, q.tab) { (Slot::Group(s, g), _) => name(g, *s, q.at, reach(q), &mut hits, true), (_, Some(t)) => tab(t, q.at, 1.0, if t.id == l.active { 0.6 } else { 0.0 }, reach(q), &mut hits), _ => {} }
    }
    for q in shown.iter().filter(|q| q.list && group_held(q)) { if let Slot::Group(s, g) = &q.slot { frame(*s, g) } }
    p.unclip();
    for (t, at, k) in gone.iter().filter(|g| g.0.fav) { tab(t, *at, *k, 0.0, None, &mut vec![]) }
    *m.side.gone.borrow_mut() = gone;

    // ── the names of the spaces, and Clear ──
    let clear = |at: R, live: bool, hits: &mut Vec<(R, Hit)>, v: f64| {
        let glow = if live { lit(&Hit::Clear) } else { 0.0 };
        p.dim(v);
        p.text("Clear", r(at.x, at.y, at.w - 11.0, at.h), 12.0, Medium, blend(tone((GREY.0, GREY.1, GREY.2), 0.75), INK, glow), Right);
        p.dim(1.0);
        if live { hits.push((at, Hit::Clear)) }
    };
    for (i, off, roll) in heads {
        let (leaf, at) = (&d.leaves[i], R { x: d.head.x + off, ..d.head });
        let live = i == here && off.abs() < 1.0;
        let (icon, words) = l.spaces.get(i).map_or(("lock", "Private"), |s| (&*s.icon, &*s.name));
        let glow = if live && !l.private { lit(&Hit::Title).max(l.titled as u8 as f64) } else { 0.0 };
        if glow > 0.0 { p.fill(at, CORNER, white(0.055 * glow)) }
        p.sign(icon, r(at.x + 11.0, at.y, 16.0, at.h), 15.0, blend(GREY, INK, glow));
        // While Tor or its way there has something to say, that stands here.
        let (says, beside) = (l.tor.filter(|_| live), leaf.clear.filter(|c| c.y < 0.0));
        let room = at.w - 38.0 - if says.is_some() { 128.0 } else if beside.is_some() { 58.0 } else { 10.0 };
        p.text(words, r(at.x + 38.0, at.y, room, at.h), 12.5, Semibold, blend(GREY, INK, 0.35 + 0.65 * glow), Left);
        if live && !l.private { hits.push((at, Hit::Title)) }
        if let Some(s) = says { p.text(s, r(at.x + at.w - 136.0, at.y, 126.0, at.h), 12.0, Regular, GREY, Right) } else if let Some(c) = beside { clear(R { x: c.x + off, y: d.list.y + c.y, ..c }, live, &mut hits, 1.0) }
        if let Some(c) = leaf.clear.filter(|c| c.y >= 0.0) {
            let at = R { x: c.x + off, y: d.list.y + c.y - roll, ..c };
            if at.y > d.list.y - 4.0 && at.y + at.h < d.list.y + d.list.h { clear(at, live, &mut hits, 1.0) }
        }
    }

    // ── buttons ──
    let mut button = |name: &str, at: R, h: Hit, size: f64, c: C| {
        let off = c == FAINT;
        let (glow, a) = if off { m.acts.borrow_mut().remove(&h); (0.0, Act::default()) } else { (lit(&h), m.act(&h, over)) };
        halo(p, at, 28.0, glow, &a);
        let ink = if c == GREY { blend(c, INK, glow) } else { c };
        // A cross that stood askew would be a plus.
        let q = if name == "x" { Pose { turn: 90.0 * a.hover.0 - 90.0 * a.pop.0, ..a.pose(&h) } } else { a.pose(&h) };
        // Only the part that does something moves: the arrow of the download, and the plus of the extensions.
        let (rests, quick, around) = match name { "download" => ("download-tray", "download-arrow", (10.0, 10.0)), "kit" => ("kit-boxes", "kit-plus", (14.0, 14.0)), _ => ("", name, (10.0, 10.0)) };
        if !rests.is_empty() {
            let (hover, nudge) = (a.hover.0, a.nudge.0);
            p.pose(rests, at, size, ink, Pose { grow: 1.0 - 0.16 * a.press.0, ..Pose::REST });
            p.pose(quick, at, size, ink, if name == "kit" { Pose { turn: 90.0 * hover + 60.0 * nudge, grow: 1.0 - 0.16 * a.press.0, around, ..Pose::REST } } else { Pose { dy: 1.2 * hover + 2.4 * nudge - 7.0 * a.pop.0, grow: 1.0 - 0.16 * a.press.0, ..Pose::REST } });
        } else { p.pose(quick, at, size, ink, q) }
        hits.push((at, h));
    };
    let dim = |on: bool| if on { GREY } else { FAINT };
    let up = |x: f64| r(x, 6.0, TOOL, TOOL);
    button("side", up(l.start), Hit::Side, 17.5, GREY);
    button("back", up(w - 3.0 * TOOL), Hit::Back, 18.0, dim(l.back));
    button("forward", up(w - 2.0 * TOOL), Hit::Forward, 18.0, dim(l.forward));
    // The page is there, or on its way: the other icon turns in. A download that starts drops in as well.
    let (tab_was, loading_was, down_was) = m.was.replace((l.active, l.loading, l.download.unwrap_or(-1.0)));
    if tab_was == l.active && loading_was != l.loading && !first { m.pop(&Hit::Reload) }
    if let Some(d) = l.download && !first && (down_was < 0.0 || d == 2.0 && down_was < 2.0) { m.pop(&Hit::Downloads) }
    button(if l.loading { "x" } else { "reload" }, up(w - TOOL), Hit::Reload, 17.0, GREY);

    let tool = |i: f64| r(IN - 2.0 + TOOL * i, d.tools, TOOL, TOOL);
    button("menu", tool(0.0), Hit::Menu, 18.0, GREY);
    if l.update { p.fill(r(tool(0.0).x + 21.0, d.tools + 5.0, 7.0, 7.0), 3.5, tone(l.accent, 1.0)) }
    let mine = mine(l, w);
    for (i, e) in mine.iter().enumerate() { button(e.icon, tool(1.0 + i as f64), e.hit(), e.size, if e.lit(l) { INK } else { GREY }) }
    let alone = l.spaces.len() == 1 && one_row(l, w);
    // What is only sometimes there comes from the right, a little closer together when all of it is there at once.
    let (end, some) = (w - if alone { TOOL } else { 0.0 }, tools::sometimes(l));
    let step = ((end - tool(1.0 + mine.len() as f64).x) / some.max(1) as f64).min(TOOL);
    let mut x = end - step;
    if let Some(done) = l.download {
        let at = r(x, d.tools, step, TOOL);
        button("download", at, Hit::Downloads, 16.5, if done == 2.0 { INK } else { GREY });
        if done <= 1.0 { p.shape(&crate::icons::arc(x + step / 2.0, d.tools + 16.0, 13.5, -90.0, -90.0 + 360.0 * done.clamp(0.03, 1.0)), Some(1.5), tone(l.accent, 1.0)) }
        x -= step;
    }
    if let Some(on) = l.music { button("note", r(x, d.tools, step, TOOL), Hit::Music, 17.0, if on { INK } else { GREY }); x -= step }
    if let Some(news) = l.talk {
        let at = r(x, d.tools, step, TOOL);
        button("talk", at, Hit::Talk, 17.0, if news { INK } else { GREY });
        if news { answered(p, at, m) }
        x -= step;
    }
    if let Some(on) = l.vpn {
        // The spiral itself, too small for anything but a glance.
        button("", r(x, d.tools, step, TOOL), Hit::Vpn, 0.0, GREY);
        Swirl::new(6.5, 1.0).paint(p, x + step / 2.0, d.tools + 16.0, 6.5, if on { Gather::Whole } else { Gather::Coming }, true);
    }
    // The spaces, in the middle. The nearer one is, the brighter it stands there, also while your fingers are still on their way.
    let mut dots = vec![];
    if !l.spaces.is_empty() {
        let n = l.spaces.len() as f64;
        let step = ((w - IN - 2.0 * TOOL - 8.0) / n).min(TOOL);
        let from = IN + (w - IN - step * n) / 2.0;
        for (i, s) in l.spaces.iter().enumerate().filter(|_| !alone) {
            let near = (1.0 - (turn - i as f64).abs()).clamp(0.0, 1.0);
            let (at, h) = (r(from + step * i as f64, d.dots, step, TOOL), Hit::Space(s.id));
            let (glow, a) = (lit(&h), m.act(&h, over));
            halo(p, at, step.min(28.0), glow, &a);
            p.pose(&s.icon, at, (step * 0.52).min(16.0), blend(tone((GREY.0, GREY.1, GREY.2), 0.55 + 0.3 * glow), INK, near), a.pose(&h));
            if let Some(c) = s.mark { p.fill(r(at.x + at.w / 2.0 + 6.0, at.y + 21.0, 5.0, 5.0), 2.5, tone(c, 0.5 + 0.5 * near)) }
            dots.push((at, h));
        }
        button("plus", r(w - TOOL, d.dots, TOOL, TOOL), Hit::AddSpace, 15.5, GREY);
    }
    hits.append(&mut dots);

    // ── the address ──
    // It also opens to show a star you gave with the keyboard.
    if !l.web || l.typing { m.burst.set(None) }
    let near = l.held || m.burst.get().is_some() || matches!(over, Some(Hit::Address | Hit::Shield | Hit::Star | Hit::Reader | Hit::Pop | Hit::Login));
    let rise = m.ease(&m.lit, &Hit::Address, (near || l.typing || l.loading) as u8 as f64, 0.0, 20.0);
    let a = address_box(w);
    let filled = m.poured();
    // What moves in the rest of the sidebar, and the light: each of them is asked for alone.
    let rest = m.moving.replace(false);
    let runs = l.loading && l.light && !off!("light");
    let (part, bright, flash) = m.loading(l.active, runs, l.progress.clamp(0.0, 1.0), !l.web);
    let shines = m.moving.replace(rest);
    let lamp = Light { body: a, round: CORNER, part, lit: bright, flash, spark: m.run.get().spark(), gold: l.gold, edge: if l.typing { 0.26 } else { 0.1 + 0.08 * rise } };
    m.fed.set(Some((lamp, l.active, runs, l.progress.clamp(0.0, 1.0), !l.web)));
    let laid = part > 0.0 && p.lays(&lamp);
    p.fill(a, CORNER, (0.0, 0.0, 0.0, 1.0));
    pour(p, a, CORNER, filled, l.accent);
    p.line(a.inset(0.5), CORNER - 0.5, 1.0, white(lamp.edge * if laid { DIMMED } else { 1.0 - (1.0 - DIMMED) * bright * (part > 0.0) as u8 as f64 }));
    if !laid { light(p, &lamp) }
    m.isle.set(None);
    hits.push((a, Hit::Address));
    let sign = r(a.x + 8.0, a.y, 24.0, a.h);
    if l.typing { p.sign(if l.listing { "tabs" } else { "search" }, sign, 15.0, GREY) } else {
        let out = star(l, rise);
        if l.web {
            let mut small = |name: &str, x: f64, h: Hit, c: C| {
                let at = r(x, a.y, 28.0, a.h);
                let (glow, q) = (lit(&h), m.act(&h, over));
                halo(p, at, 25.0, glow, &q);
                if h == Hit::Star { burst(p, at, m, l.accent) }
                p.pose(name, at, 15.5, if c == GREY { blend(c, INK, glow) } else { c }, q.pose(&h));
                hits.push((at, h));
            };
            small(if l.open_shield { "shield-off" } else { "shield" }, a.x + 6.0, Hit::Shield, if l.open_shield { AMBER } else { GREY });
            // The star comes out when you are near, and the others make room.
            if out > 0.4 { p.dim((out - 0.4) / 0.6); small(if l.starred { "starred" } else { "star" }, a.x + a.w - 32.0, Hit::Star, if l.starred { INK } else { GREY }); p.dim(1.0) } else { m.acts.borrow_mut().remove(&Hit::Star); m.lit.borrow_mut().remove(&Hit::Star); }
            let mut x = a.x + a.w - 32.0 - 28.0 * out;
            let (on, says) = keys(l, w);
            let mut next = |on: bool, name: &str, h: Hit, c: C| if on { small(name, x, h, c); x -= 28.0 };
            next(on[1], "reader", Hit::Reader, if l.reader == Some(true) { INK } else { GREY });
            next(on[2], "pop", Hit::Pop, GREY);
            next(on[0], "key", Hit::Login, INK);
            if says { p.text("Not secure", r(a.x + 37.0, a.y, 76.0, a.h), 13.0, Regular, AMBER, Left) }
        } else { p.sign(if l.empty { "search" } else { "aphelion" }, sign, 15.0, GREY) }
        let (left, right) = sides(l, out, w);
        let (words, c) = if l.words.is_empty() { (INVITE, GREY) } else { (&*l.words, INK) };
        p.text(words, r(a.x + left, a.y, a.w - left - right, a.h), 13.0, Regular, c, Left);
    }

    // The star and the shield move in the address as well.
    m.lamp.set((!m.moving.get()).then(|| a.inset(-SHINE - 1.0)));
    if shines { m.moving.set(true) }

    // What is in your hand lies over all of it.
    if let Some((i, up)) = top { let q = &shown[i]; if let Some(t) = q.tab { let mut own = vec![]; tab(t, q.at, 1.0, up, reach(q), &mut own); if held.is_none() { hits.append(&mut own) } } }
    *m.side.seen.borrow_mut() = seen.into_inner();
    hits
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tests::Blank;

    fn look(n: u32, favs: u32, pins: u32, active: u32) -> BarLook {
        let tabs = (1..=n).map(|id| TabLook { id, name: format!("Tab {id}"), group: None, icon: None, home: false, sign: "", asleep: false, loud: false, muted: false, pinned: id <= pins, fav: id <= favs, space: 1, profile: None }).collect();
        let space = |id: u32| SpaceLook { id, name: format!("Space {id}"), icon: "home".into(), mark: None };
        BarLook { beside: true, tabs, active, start: 84.0, web: true, space: 1, spaces: vec![space(1), space(2)], ..Default::default() }
    }
    fn still() -> Motion { let m = Motion::default(); m.still.set(true); m }
    fn draw(l: &BarLook, w: f64, h: f64, over: Option<&Hit>, m: &Motion) -> Vec<(R, Hit)> { crate::ui::bar(&Blank, l, w, h, over, m) }
    fn spot(hits: &[(R, Hit)], h: Hit) -> R { hits.iter().find(|x| x.1 == h).unwrap_or_else(|| panic!("{h:?}")).0 }
    /// As if so many seconds went by, 120 pictures a second.
    fn pass(l: &BarLook, over: Option<&Hit>, m: &Motion, secs: f64) { for _ in 0..(secs * 120.0) as u32 { m.last.set(Some(Instant::now() - std::time::Duration::from_micros(8333))); m.moving.set(true); draw(l, 264.0, 800.0, over, m); } }

    #[test]
    fn nothing_lies_on_top_of_anything_else() {
        for w in [WIDE.0, WIDE.1, WIDE.2] {
            for (n, favs, pins) in [(1, 0, 0), (6, 1, 3), (12, 4, 7), (60, 9, 12)] {
                let mut l = look(n, favs, pins, n);
                for t in l.tabs.iter_mut().filter(|t| t.id > pins && t.id % 7 != 0) { t.group = Some(format!("Group {}", t.id / 7)) }
                let d = lay(&l, w, 800.0);
                let mut all: Vec<R> = d.favs.iter().map(|q| q.1).chain([d.head]).collect();
                all.extend(d.leaves[0].items.iter().map(|q| R { y: q.1.y + d.list.y, ..q.1 }));
                for (i, a) in all.iter().enumerate() {
                    assert!(a.x >= IN - 0.01 && a.x + a.w <= w + 0.01 && a.w > 40.0, "{w} {n} {a:?}");
                    for b in &all[i + 1..] { let o = whole(*a, b); assert!(o.w <= 0.01 || o.h <= 0.01, "{w} {n}: {a:?} {b:?}") }
                }
                let ids = d.favs.iter().chain(&d.leaves[0].items).filter(|q| matches!(q.0, Slot::Tab(_))).count();
                assert_eq!(ids, n as usize);
                assert!(d.leaves[1].items.len() == 1);
            }
        }
    }
    #[test]
    fn everything_can_be_reached_at_every_width() {
        for w in [WIDE.0, 300.0, WIDE.2] {
            for private in [false, true] {
                let mut l = BarLook { music: Some(true), download: Some(0.5), vpn: Some(true), tor: Some("Connecting to Tor"), login: true, reader: Some(false), video: true, insecure: true, ..look(9, 2, 4, 6) };
                if private { (l.private, l.space, l.spaces) = (true, 0, vec![]); for t in &mut l.tabs { (t.space, t.fav, t.pinned) = (0, false, false) } }
                let hits = draw(&l, w, 700.0, Some(&Hit::Address), &still());
                for (a, h) in &hits { assert!(a.x >= -3.1 && a.x + a.w <= w + 3.1 && a.y >= 0.0 && a.y + a.h <= 700.0, "{w} {h:?} {a:?}") }
                for h in [Hit::Side, Hit::Back, Hit::Reload, Hit::Address, Hit::Shield, Hit::Login, Hit::Menu, Hit::Kit, Hit::Split, Hit::Downloads, Hit::Music, Hit::Vpn, Hit::New] {
                    let a = spot(&hits, h.clone());
                    // The address lies under its own buttons, and its words are what you press.
                    let a = if h == Hit::Address { address_text(&l, w) } else { a };
                    assert!(a.w > 27.0, "{w} {h:?}");
                    assert_eq!(hits.iter().rev().find(|q| q.0.has(a.x + a.w / 2.0, a.y + a.h / 2.0)).map(|q| &q.1), Some(&h), "{w}");
                }
                assert_eq!(hits.iter().any(|h| matches!(h.1, Hit::Space(_) | Hit::AddSpace | Hit::Title)), !private);
                assert!(l.start + TOOL <= spot(&hits, Hit::Back).x + 0.01, "{w}");
                // Also with every button there is, none lies on another.
                let l = BarLook { buttons: crate::ui::tools::Buttons::read("kit,split,home,bookmarks,history,downloads,find,private,settings"), ..l };
                let row: Vec<R> = draw(&l, w, 700.0, None, &still()).iter().filter(|h| matches!(h.1, Hit::Menu | Hit::Kit | Hit::Split | Hit::Extra(_) | Hit::Downloads | Hit::Music | Hit::Vpn)).map(|h| h.0).collect();
                assert!(row.len() >= 6 && row.iter().enumerate().all(|(i, a)| a.x + a.w <= w + 0.01 && row[i + 1..].iter().all(|b| a.x + a.w <= b.x + 0.01 || b.x + b.w <= a.x + 0.01)), "{w} {row:?}");
            }
        }
    }
    #[test]
    fn many_spaces_still_fit() {
        // A single one has nothing to switch to: no sign for it, and one row of buttons, unless they don't fit in one.
        let mut l = look(3, 0, 0, 1);
        l.spaces = vec![SpaceLook { id: 1, icon: "home".into(), ..Default::default() }];
        let hits = draw(&l, WIDE.0, 600.0, None, &still());
        assert!(!hits.iter().any(|h| matches!(h.1, Hit::Space(_))) && spot(&hits, Hit::AddSpace).y == spot(&hits, Hit::Menu).y);
        (l.download, l.music, l.talk, l.vpn) = (Some(0.5), Some(true), Some(true), Some(true));
        let hits = draw(&l, WIDE.0, 600.0, None, &still());
        assert!(spot(&hits, Hit::AddSpace).y > spot(&hits, Hit::Menu).y && spot(&hits, Hit::Vpn).x >= spot(&hits, Hit::Split).x + TOOL);
        for n in [2, 5, 12] {
            let mut l = look(3, 0, 0, 1);
            l.spaces = (1..=n).map(|id| SpaceLook { id, icon: "home".into(), ..Default::default() }).collect();
            let hits = draw(&l, WIDE.0, 600.0, None, &still());
            let all: Vec<R> = hits.iter().filter(|h| matches!(h.1, Hit::Space(_))).map(|h| h.0).collect();
            assert!(all.len() == n as usize && all[0].x >= 0.0 && all.last().unwrap().x + all.last().unwrap().w <= spot(&hits, Hit::AddSpace).x + 0.01, "{n} {all:?}");
        }
    }
    #[test]
    fn a_closed_group_only_shows_the_tab_you_are_on() {
        let mut l = look(6, 0, 0, 4);
        for t in &mut l.tabs[1..5] { t.group = Some("Code".into()) }
        let there = |l: &BarLook| lay(l, 264.0, 800.0).leaves[0].items.iter().filter_map(|q| if let Slot::Tab(i) = q.0 { Some(i) } else { None }).collect::<Vec<_>>();
        assert_eq!(there(&l), [1, 2, 3, 4, 5, 6]);
        l.folded = vec![(1, "Code".into())];
        assert_eq!(there(&l), [1, 4, 6]);
        // The same name in another space is another group.
        l.folded = vec![(2, "Code".into())];
        assert_eq!(there(&l), [1, 2, 3, 4, 5, 6]);
    }
    #[test]
    fn a_long_list_scrolls_to_the_tab_you_go_to_and_never_too_far() {
        let (m, mut l) = (still(), look(60, 0, 3, 60));
        let hits = draw(&l, 264.0, 700.0, None, &m);
        let d = lay(&l, 264.0, 700.0);
        assert!(whole(spot(&hits, Hit::Tab(60)), &d.list).h > 30.0);
        assert!(hits.iter().all(|h| h.1 != Hit::Tab(1)));
        l.active = 1;
        assert!(draw(&l, 264.0, 700.0, None, &m).iter().any(|h| h.1 == Hit::Tab(1)));
        m.roll(1, 99999.0);
        draw(&l, 264.0, 700.0, None, &m);
        assert_eq!(m.rolled(1), d.leaves[0].high - d.list.h);
    }
    #[test]
    fn fingers_turn_to_the_next_space_or_back() {
        let (m, l) = (Motion::default(), look(4, 0, 0, 1));
        pass(&l, None, &m, 0.2);
        // A small push that stops goes back.
        for _ in 0..10 { m.swipe(0.02, 2) }
        for _ in 0..12 { m.swipe(0.0, 2) }
        assert_eq!(m.settle(2), 0);
        pass(&l, None, &m, 1.0);
        assert!(m.side.turn.get().at == 0.0 && !m.moving.get());
        // A quick one goes on by itself, and nothing is behind the last.
        for _ in 0..6 { m.swipe(0.05, 2) }
        assert_eq!(m.settle(2), 1);
        for _ in 0..60 { m.swipe(0.2, 2) }
        assert_eq!(m.settle(2), 1);
    }
    #[test]
    fn the_light_runs_to_the_tab_you_go_to_and_stops_right_on_it() {
        let (m, mut l) = (Motion::default(), look(9, 2, 4, 5));
        pass(&l, None, &m, 1.0);
        for to in [9, 1, 7, 3] {
            l.active = to;
            pass(&l, None, &m, 0.05);
            assert!(m.moving.get());
            pass(&l, None, &m, 1.4);
            let (at, there) = (m.side.pill.get().unwrap().at, m.places.borrow().iter().find(|q| q.0 == Slot::Tab(to)).unwrap().1);
            assert!((at.x - there.x).abs() < 0.01 && (at.y - there.y).abs() < 0.01 && (at.h - there.h).abs() < 0.01 && !m.moving.get(), "{to}: {at:?} {there:?}");
        }
    }
    #[test]
    fn a_tab_in_your_hand_is_where_your_hand_is_and_lands_in_its_place() {
        let (m, l) = (Motion::default(), look(6, 0, 0, 3));
        pass(&l, None, &m, 0.5);
        m.drag.set(Some(Hand { id: 3, x: 150.0, y: 500.0, fx: 0.5, fy: 0.5 }));
        pass(&l, None, &m, 0.2);
        let c = m.side.seen.borrow()[&Slot::Tab(3)];
        assert!((c.at[1] + c.at[3] / 2.0 - 500.0).abs() < 0.01 && (c.at[0] + c.at[2] / 2.0 - 150.0).abs() < 0.01);
        m.drag.set(None);
        m.landing.set(Some(3));
        pass(&l, None, &m, 2.0);
        assert!(m.landing.get().is_none() && !m.moving.get());
    }
    #[test]
    fn everything_that_moves_comes_to_rest() {
        let (m, mut l) = (Motion::default(), look(7, 1, 2, 4));
        l.tabs[5].group = Some("Code".into());
        (l.loading, l.light, l.download) = (true, true, Some(0.4));
        for h in [Hit::New, Hit::Reload, Hit::Star, Hit::Kit, Hit::Downloads, Hit::Close(4), Hit::Back, Hit::Menu, Hit::Side, Hit::Space(2), Hit::Group("Code".into()), Hit::Clear] { *m.down.borrow_mut() = Some(h.clone()); pass(&l, Some(&h), &m, 0.05); m.down.take(); m.nudge(&h); m.pop(&h); m.starred(); pass(&l, Some(&h), &m, 0.02) }
        assert!(m.moving.get());
        l.loading = false;
        // Two of them close, a group closes, and you go to the other space.
        l.tabs.remove(6);
        l.folded = vec![(1, "Code".into())];
        pass(&l, None, &m, 0.03);
        l.space = 2;
        pass(&l, None, &m, 3.0);
        assert!(!m.moving.get() && m.acts.borrow().is_empty() && m.lit.borrow().is_empty() && m.burst.get().is_none() && m.side.gone.borrow().is_empty());
    }
    #[test]
    fn with_less_movement_nothing_ever_begins() {
        let (m, l) = (still(), look(5, 1, 2, 4));
        for h in [Hit::New, Hit::Star, Hit::Reload] { m.nudge(&h); m.pop(&h); m.starred() }
        draw(&l, 264.0, 800.0, None, &m);
        assert!(!m.moving.get() && m.acts.borrow().is_empty() && m.burst.get().is_none());
    }
    #[test]
    fn a_cross_never_stands_like_a_plus() {
        for on in [false, true] {
            let (m, mut l) = (Motion::default(), look(3, 0, 0, 2));
            (l.loading, l.light) = (on, false);
            for h in [Hit::Reload, Hit::Close(2)] {
                pass(&l, Some(&h), &m, 2.0);
                let turn = if on && h == Hit::Reload { 90.0 * m.acts.borrow()[&h].hover.0 } else { m.acts.borrow()[&h].pose(&h).turn };
                assert!(!(on || h != Hit::Reload) || (turn % 90.0).abs() < 1.0, "{h:?} {turn}");
            }
        }
    }
}
