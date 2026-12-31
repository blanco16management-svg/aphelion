//! The row of tabs at the top with the address under it.
use super::{Align::*, Weight::*, *};

pub const ROW1: f64 = 40.0;
pub const BAR: f64 = 78.0;
const TOOL: f64 = 32.0;
const ROW2: f64 = ROW1 + 1.0;
/// Where the address is right now. Matches `bar`.
pub fn address_box(l: &BarLook, full: f64) -> R { let m = address_most(l, full); if l.isle > 0.0 { m.mid(l.isle.min(m.w), m.h) } else { m } }
/// All the room it can take, in the middle of the window when there is enough for that.
pub fn address_most(l: &BarLook, full: f64) -> R {
    let tools = (1 + tools::sometimes(l) + mine(l, full).len()) as f64;
    let (left, right) = (10.0 + TOOL * 3.0 + 8.0, full - 10.0 - TOOL * tools - 8.0);
    let half = (full / 2.0 - left).min(right - full / 2.0).min(330.0);
    if half < 210.0 { r(left, ROW2, right - left, 32.0) } else { r(full / 2.0 - half, ROW2, half * 2.0, 32.0) }
}
/// The buttons you chose, as far as they leave enough of the address.
fn mine(l: &BarLook, full: f64) -> Vec<&'static tools::Extra> { tools::fitting(l, ((full - 28.0 - 244.0) / TOOL - 4.0 - tools::sometimes(l) as f64).max(0.0) as usize) }
/// How many buttons the address has at its right end. The star of an island comes out when you are near.
fn keys(l: &BarLook, near: f64) -> f64 { if l.web { star(l, near) + [l.reader.is_some(), l.video, l.login].iter().filter(|b| **b).count() as f64 } else { 0.0 } }
fn star(l: &BarLook, near: f64) -> f64 { if l.private { 0.0 } else if !l.starred { near } else { 1.0 } }
/// Room for what it says about Tor, and the words, unless they would leave nothing for the address.
const TOR: f64 = 146.0;
fn on_tor(l: &BarLook, full: f64) -> Option<&'static str> { l.tor.filter(|_| address_most(l, full).w - 50.0 - 29.0 * keys(l, 1.0) - TOR > 90.0) }
/// What there is beside its words, left and right: as much air to the shield as to the star.
fn sides(l: &BarLook, full: f64, near: f64) -> (f64, f64) { (if l.insecure { 120.0 } else if l.web { 42.0 } else { 38.0 }, (if l.web { 14.0 } else { 12.0 }) + 29.0 * keys(l, near) + if on_tor(l, full).is_some() { TOR } else { 0.0 }) }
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

/// From this width on a tab shows its name, and from this one on how to close it too.
const NAMED: f64 = 54.0;
const CLOSED: f64 = 80.0;
/// How wide everything in the row of tabs is. Everything always fits: tabs get narrower the more there are, the names of
/// groups give way down to their dots first, and the active tab stays wide enough to read and close.
/// Most tabs, the active one, and what lies between them.
pub type Width = (f64, f64, f64);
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


// ── how it moves ──

/// Where a tab is in the row, how wide, how fast both change, and how much of its name is there: all of it or nothing, once it rests.
#[derive(Clone, Copy, Default)]
struct Card { x: f64, w: f64, vx: f64, vw: f64, name: f64 }
/// A spring that goes a little past its goal, like the island on an iPhone.
fn bounce(x: &mut f64, v: &mut f64, to: f64, dt: f64) { swing(x, v, to, (420.0, 0.756), dt) }
/// The light behind the active tab. When you go to another one it runs there, the front end ahead of the back end, so it stretches on the way.
/// `a` and `b`: how far its left and right end still are from that tab's, and how fast that changes. So on a tab that moves it lies perfectly still.
#[derive(Clone, Copy)]
struct Pill { on: u32, a: (f64, f64), b: (f64, f64), at: R }
/// What only this look remembers.
#[derive(Default)]
pub struct Moves {
    /// Tabs keep this width while the mouse is still up there closing them.
    pub hold: Cell<Option<Width>>,
    pub width: Cell<Width>,
    seen: RefCell<HashMap<Slot, Card>>,
    /// What was in the row the last time, in order. Whatever left since then folds up in its old place.
    order: RefCell<Vec<(Slot, Option<TabLook>)>>,
    /// The island: how wide it is and how fast that changes, and how near the mouse is.
    wide: Cell<(f64, f64)>,
    near: Cell<f64>,
    pill: Cell<Option<Pill>>,
}
impl Moves { pub fn forget(&self) { self.hold.take(); self.seen.take(); self.order.take(); self.wide.take(); self.near.take(); self.pill.take(); } }
impl Motion {
    /// What `BarLook` needs to know about the island before it is drawn.
    pub fn island(&self) -> (f64, f64) { (self.top.wide.get().0, self.top.near.get()) }
    /// Where the light behind the active tab is. `at`: that tab. `loose`: it may run there, and doesn't lie in your hand.
    fn capsule(&self, on: u32, at: R, loose: bool) -> R {
        let dt = self.dt.get();
        let mut q = self.top.pill.get().unwrap_or(Pill { on, a: (0.0, 0.0), b: (0.0, 0.0), at });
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
        self.top.pill.set(Some(q));
        q.at
    }
    /// The island on its way to `to` points wide, and its buttons coming out when you are near. `room`: how much of the room
    /// for those there is at some width, 0 to 1. They never come sooner than that, so nothing covers the words.
    fn morph(&self, to: f64, near: bool, room: impl Fn(f64) -> f64) -> (f64, f64) {
        let (mut x, mut v) = self.top.wide.get();
        if x <= 0.0 || self.still.get() { (x, v) = (to, 0.0) } else { bounce(&mut x, &mut v, to, self.dt.get()) }
        if (x - to).abs() < 0.3 && v.abs() < 6.0 { (x, v) = (to, 0.0) } else { self.moving.set(true) }
        self.top.wide.set((x, v));
        let (n, to) = (self.top.near.get(), near as u8 as f64);
        let mut n = if self.still.get() { to } else { n + (to - n) * (1.0 - (-self.dt.get() * 20.0).exp()) };
        n = n.min(room(x));
        if (n - to).abs() < 0.02 { n = to } else { self.moving.set(true) }
        self.top.near.set(n);
        (x, n)
    }
}

/// Draws the bar and returns what can be clicked. Later entries lie on top.
pub fn bar(p: &dyn Paint, l: &BarLook, full: f64, over: Option<&Hit>, m: &Motion) -> Vec<(R, Hit)> {
    let lit = |h: &Hit| m.lit(h, over);
    let mut hits = vec![];
    backdrop(p, full, tall(l), 0.0, &l.back_drop);
    if l.alone { return if l.caption { caption(p, full, 36.0, l.zoomed, over, m.down.borrow().as_ref()) } else { hits } }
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
    let fit = Fit::new(room, l.tabs.len() - pins.len(), row.iter().any(|q| q.1.is_some_and(|t| t.id == l.active)), &wide, m.top.hold.get());
    m.top.width.set((fit.tab, fit.active, fit.gap));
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
    let first = m.top.seen.borrow().is_empty();
    let seen: RefCell<HashMap<Slot, Card>> = RefCell::default();
    let was = m.top.seen.borrow().clone();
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
    let slots: Vec<Slot> = row.iter().map(|(name, tab)| match (name, tab) { (Some(i), _) => Slot::Group(0, names[*i].into()), (_, Some(t)) => Slot::Tab(t.id), _ => Slot::New(0) }).collect();
    // What is in your hand is where your hand is, and lands from there. A group brings its tabs.
    let carried = m.group.borrow().clone();
    let hand = |i: usize| -> Option<f64> {
        let inside = |x: f64, w: f64| x.clamp(left, (left + room - w).max(left));
        if let (Slot::Tab(id), Some(q)) = (&slots[i], m.drag.get()) && *id == q.id { return Some(inside(q.x - q.fx * spots[i].1, spots[i].1)) }
        let (g, x) = carried.as_ref()?;
        let head = slots.iter().position(|s| matches!(s, Slot::Group(_, n) if n == g))?;
        let mine = i == head || row[i].1.is_some_and(|t| t.group.as_ref() == Some(g));
        let last = (0..row.len()).rfind(|j| row[*j].1.is_some_and(|t| t.group.as_ref() == Some(g))).unwrap_or(head);
        mine.then(|| inside(*x, spots[last].0 + spots[last].1 - spots[head].0) + spots[i].0 - spots[head].0)
    };
    let shown: Vec<R> = slots.iter().zip(&spots).enumerate().map(|(i, (s, to))| {
        if let Some(x) = hand(i) {
            let vx = if still { 0.0 } else { was.get(s).map_or(0.0, |c| thrown(c.x, c.vx, x - from, m.dt.get())) };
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
    for (s, t) in m.top.order.take() {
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
    *m.top.order.borrow_mut() = order;
    let plus = glide(Slot::New(0), (x.min(room + fit.gap), 30.0), None).0;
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
            p.sign(t.sign, pic, size.min(14.5), blend(GREY, INK, front));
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
        whole(m.capsule(l.active, shown[i], m.drag.get().is_none_or(|d| d.id != l.active) && !(m.landing.get() == Some(l.active) && away) && carried.is_none()))
    });
    let light_up = |at: R| p.fill(at, PILL.min(at.w / 2.0), white(0.14));
    let (mut seen_pin, mut held_pin): (Option<(&TabLook, R)>, Option<(u32, f64)>) = (None, None);
    let pin_at: Vec<R> = pins.iter().enumerate().map(|(i, t)| match m.drag.get().filter(|d| d.id == t.id) {
        Some(q) => r(q.x - q.fx * PIN, Y, PIN, H),
        None => { let (x, w) = glide(Slot::Tab(t.id), (i as f64 * (PIN + 4.0), PIN), None); r(start + x, Y, w, H) }
    }).collect();
    let pin = pins.iter().position(|t| t.id == l.active).map(|i| m.capsule(l.active, pin_at[i], m.drag.get().is_none_or(|d| d.id != l.active)));
    // What is of it between the pinned ones, which lie outside the row.
    if let Some(at) = ahead.or(pin).filter(|a| a.x < strip.x) { p.clip(r(0.0, 0.0, strip.x, ROW1)); light_up(at); p.unclip() }
    for (i, t) in pins.iter().enumerate() {
        let to = (i as f64 * (PIN + 4.0), PIN);
        m.places.borrow_mut().push((Slot::Tab(t.id), r(start + to.0, Y, PIN, H)));
        // The last one reaches as far as the others begin.
        let (from, till) = (start + to.0 - 2.0, start + to.0 + PIN + 2.0);
        let there = corner(tall(from, if i + 1 == pins.len() { till.max(strip.x) } else { till } - from), i == 0);
        if let Some(x) = m.drag.get().filter(|d| d.id == t.id).map(|q| q.x - q.fx * PIN) { seen_pin = Some((*t, r(x, Y, PIN, H))); held_pin = Some((t.id, x - start)); hits.push((there, Hit::Tab(t.id))); continue }
        let at = pin_at[i];
        tab(t, at, 0.0, &mut vec![], at, at);
        hits.push((there, Hit::Tab(t.id)));
    }
    if let Some((t, at)) = seen_pin { tab(t, at, 1.0, &mut vec![], at, at) }
    p.clip(strip);
    // Every group lies in a tray of its color, from its name to its last tab, with a fine line around it unless you turned that off.
    let tray = |g: usize, solid: bool| {
        let mine = (0..row.len()).filter(|i| row[*i].0 == Some(g) || row[*i].1.is_some_and(|t| t.group.as_deref() == Some(names[g]) && m.drag.get().is_none_or(|d| d.id != t.id))).map(|i| shown[i]);
        let mine = mine.chain(gone.iter().filter(|q| q.0.group.as_deref() == Some(names[g])).map(|q| q.1));
        let (a, b) = mine.fold((f64::MAX, f64::MIN), |(a, b), r| (a.min(r.x), b.max(r.x + r.w)));
        let d = (fit.gap / 2.0).min(2.0);
        let at = r(a - d, Y - 2.0, b - a + 2.0 * d, H + 4.0);
        let round = (PILL + 2.0).min(at.w / 2.0);
        if solid { p.fill(at, round, (0.085, 0.087, 0.093, 1.0)) }
        p.fill(at, round, tone(looks[g].color, 0.13));
        if !l.unlined { p.line(at.inset(0.5), round - 0.5, 1.0, tone(looks[g].color, EDGE)) }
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
        let open = m.ease(&m.front, &Slot::Group(0, q.key.clone()), q.open as u8 as f64, 0.0, 16.0);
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
        if m.drag.get().is_some_and(|d| d.id == t.id) { last = Some((*t, at, to, i)); continue }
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
    *m.top.seen.borrow_mut() = seen.into_inner();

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
    let mine = mine(l, full);
    let tools = (1 + tools::sometimes(l) + mine.len()) as f64;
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
    for e in mine.iter().rev() {
        x -= TOOL;
        button(e.icon, r(x, ROW2, TOOL, 32.0), e.hit(), e.size, if e.lit(l) { INK } else { GREY });
    }
    if let Some(news) = l.talk {
        x -= TOOL;
        button("talk", r(x, ROW2, TOOL, 32.0), Hit::Talk, 17.0, if news { INK } else { GREY });
        if news { answered(p, r(x, ROW2, TOOL, 32.0), m) }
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
    marks::row(p, l, full, over, m, &mut hits);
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
    let filled = m.poured();
    let inside = m.moving.replace(false);
    let runs = l.loading && l.light && !off!("light");
    let (part, bright, flash) = m.loading(l.active, runs, l.progress.clamp(0.0, 1.0), !l.web);
    let shines = m.moving.replace(false);
    let lamp = Light { body, round: body.h / 2.0, part, lit: bright, flash, spark: m.run.get().spark(), gold: l.gold, edge: if l.typing { 0.26 } else { 0.115 + 0.075 * rise } };
    m.fed.set(Some((lamp, l.active, runs, l.progress.clamp(0.0, 1.0), !l.web)));
    let laid = part > 0.0 && p.lays(&lamp);
    let bow = body.h / 2.0;
    p.fill(body, bow, (0.0, 0.0, 0.0, 1.0));
    pour(p, body, bow, filled, l.accent);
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
    if l.caption { hits.extend(caption(p, full, 36.0, l.zoomed, over, m.down.borrow().as_ref())) }
    hits
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tests::Blank;

    fn look(n: u32, pins: u32, active: u32) -> BarLook {
        let tabs = (1..=n).map(|id| TabLook { id, name: format!("Tab {id}"), group: None, icon: None, home: false, sign: "", asleep: false, loud: false, muted: false, pinned: id <= pins, fav: false, space: 1, profile: None }).collect();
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
                let hits = crate::ui::bar(&Blank, &l, full, 0.0, None, &m);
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
        let hits = crate::ui::bar(&Blank, &l, 1200.0, 0.0, None, &m);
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
            let hits = crate::ui::bar(&Blank, &l, 1200.0, 0.0, None, &m);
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
            let hits = crate::ui::bar(&Blank, &l, 1200.0, 0.0, None, &m);
            assert!(!hits.iter().any(|h| h.0.has(300.0, 1.0)));
        }
    }
    /// As if so many seconds went by, 120 pictures a second.
    fn pass(l: &BarLook, over: Option<&Hit>, m: &Motion, secs: f64) { for _ in 0..(secs * 120.0) as u32 { m.last.set(Some(Instant::now() - std::time::Duration::from_micros(8333))); m.moving.set(true); crate::ui::bar(&Blank, l, 1200.0, 0.0, over, m); } }
    #[test]
    fn the_light_runs_to_the_tab_you_go_to_and_stops_right_on_it() {
        let (m, mut l) = (Motion::default(), look(6, 1, 2));
        pass(&l, None, &m, 1.0);
        let place = |m: &Motion, id| m.places.borrow().iter().find(|q| q.0 == Slot::Tab(id)).unwrap().1;
        for to in [6, 1, 4, 2] {
            let from = m.top.pill.get().unwrap().at;
            l.active = to;
            pass(&l, None, &m, 0.05);
            let way = m.top.pill.get().unwrap().at;
            let there = place(&m, to);
            // On its way, and longer than a tab because the front end is ahead.
            assert!(way.x > from.x.min(there.x) - 1.0 && way.x + way.w < (from.x + from.w).max(there.x + there.w) + 1.0 && way.w > there.w.min(from.w) + 8.0, "{to}: {from:?} {way:?} {there:?}");
            pass(&l, None, &m, 1.2);
            let at = m.top.pill.get().unwrap().at;
            assert!((at.x - there.x).abs() < 0.01 && (at.w - there.w).abs() < 0.01 && !m.moving.get(), "{to}: {at:?} {there:?}");
        }
        // Another tab closes: the light stays on its own, wherever that goes.
        l.tabs.remove(3);
        for _ in 0..40 {
            pass(&l, None, &m, 0.01);
            let (a, b) = (m.top.pill.get().unwrap().at, m.top.seen.borrow()[&Slot::Tab(2)]);
            assert!((a.x + a.w / 2.0 - (place(&m, 2).x + place(&m, 2).w / 2.0)).abs() < 40.0 && (a.w - b.w).abs() < 0.01, "{a:?}");
        }
        // In your hand it is where your hand is.
        m.drag.set(Some(Hand { id: 2, x: 500.0, y: 20.0, fx: 0.0, fy: 0.5 }));
        pass(&l, None, &m, 0.01);
        assert_eq!(m.top.pill.get().unwrap().at.x, 500.0);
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
                for _ in 0..120 { m.last.set(Some(Instant::now() - std::time::Duration::from_micros(8333))); m.moving.set(true); crate::ui::bar(&p, l, full, 0.0, None, &m); }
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
        crate::ui::bar(&Blank, &l, 1200.0, 0.0, None, &m);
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
        let hits = crate::ui::bar(&Blank, &look(30, 0, 5), 1200.0, 0.0, None, &m);
        let (w, x) = (m.top.width.get(), spot(&hits, Hit::Close(5)).x);
        m.top.hold.set(Some(w));
        let mut l = look(30, 0, 6);
        l.tabs.remove(4);
        assert_eq!(spot(&crate::ui::bar(&Blank, &l, 1200.0, 0.0, None, &m), Hit::Close(6)).x, x);
        assert_eq!(m.top.width.get(), w);
        m.top.hold.set(None);
        crate::ui::bar(&Blank, &l, 1200.0, 0.0, None, &m);
        assert!(m.top.width.get().0 > w.0);
    }
    #[test]
    fn the_bar_fits_every_window_width() {
        for full in [600.0, 760.0, 900.0, 1280.0, 2560.0] {
            for caption in [false, true] {
                let m = Motion::default();
                m.still.set(true);
                let l = BarLook { music: Some(true), download: Some(0.5), vpn: Some(true), tor: Some("Connecting to Tor"), login: true, reader: Some(false), video: true, caption, start: if caption { 12.0 } else { 88.0 }, ..look(12, 1, 3) };
                let hits = crate::ui::bar(&Blank, &l, full, 0.0, None, &m);
                let (a, t) = (address_box(&l, full), address_text(&l, full));
                assert!(a.x >= spot(&hits, Hit::Reload).x + 32.0 && a.x + a.w <= spot(&hits, Hit::Vpn).x, "{full}");
                assert!(t.w > 60.0 && t.x > a.x && t.x + t.w < a.x + a.w, "{full} {t:?}");
                assert!(spot(&hits, Hit::New).x + 30.0 <= spot(&hits, Hit::Tabs).x + 0.01, "{full}");
                for (r, h) in &hits { assert!(r.x >= 0.0 && r.x + r.w <= full + 0.01, "{full} {h:?} {r:?}") }
                // Also with every button there is: the address keeps its room, and those that don't fit wait in the menu.
                let l = BarLook { buttons: crate::ui::tools::Buttons::read("kit,split,home,bookmarks,history,downloads,find,private,settings"), ..l };
                let hits = crate::ui::bar(&Blank, &l, full, 0.0, None, &m);
                let (a, t) = (address_most(&l, full), address_text(&l, full));
                let first = hits.iter().filter(|h| matches!(h.1, Hit::Vpn | Hit::Kit | Hit::Extra(_))).map(|h| h.0.x).fold(full, f64::min);
                assert!(a.w >= 240.0 && t.w > 60.0 && a.x + a.w <= first && spot(&hits, Hit::Reload).x + 32.0 <= a.x, "{full} {a:?} {t:?}");
                if full > 1200.0 { assert_eq!(hits.iter().filter(|h| matches!(h.1, Hit::Extra(_))).count(), 6) }
            }
        }
    }
    #[test]
    fn the_island_is_only_as_wide_as_it_has_to_be() {
        let m = Motion::default();
        m.still.set(true);
        let mut l = BarLook { words: "example.com".into(), web: true, ..look(3, 0, 1) };
        // Drawn once, and then asked where it is, like the window does.
        let at = |l: &mut BarLook, over: Option<Hit>| { let hits = crate::ui::bar(&Blank, l, 1280.0, 0.0, over.as_ref(), &m); (l.isle, l.near) = m.island(); (address_box(l, 1280.0), hits) };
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
                let hits = crate::ui::bar(&Blank, &l, full, 0.0, over.as_ref(), &m);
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
        let half = Light { body, round: 16.0, part: 0.5, lit: 1.0, flash: 0.0, spark: 0.1, gold: false, edge: 0.19 };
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
    /// The address of the sidebar has small round corners and sides that go straight up. The light has to lie on its edge everywhere.
    #[test]
    fn the_light_laid_by_hand_follows_every_corner() {
        let (wide, high, k) = (640, 180, 2.0);
        for (body, round) in [(r(20.0, 20.0, 240.0, 36.0), 10.0), (r(20.0, 20.0, 200.0, 32.0), 16.0), (r(20.0, 20.0, 60.0, 50.0), 4.0)] {
            for part in [0.3, 0.62, 0.9] {
                let l = Light { body, round, part, lit: 1.0, flash: 0.0, spark: 0.02, gold: false, edge: 0.0 };
                let mut p = vec![0xff00_0000u32; wide * high];
                l.over(&mut p, wide, k, [0, 0, wide, high]);
                let b = body.inset(0.8);
                for i in 0..200 {
                    let t = i as f64 / 200.0;
                    // The spark and the head shine a little past where the line is.
                    if (t - part).abs() < 0.06 || !(0.06..0.97).contains(&t) { continue }
                    let (x, y) = rim_at(&b, round - 0.8, t);
                    let on = (p[(y * k) as usize * wide + (x * k) as usize] & 255) as f64 / 255.0;
                    assert!(if t < part { on > 0.2 } else { on < 0.02 }, "round {round} part {part}: {on} at {t}");
                }
            }
        }
    }
    #[test]
    fn the_light_goes_all_the_way_around_once() {
        let b = r(100.0, 50.0, 200.0, 32.0);
        // Clockwise from the middle of the top, and back there.
        for (t, x, y) in [(0.0, 200.0, 50.0), (0.25, 300.0, 66.0), (0.5, 200.0, 82.0), (0.75, 100.0, 66.0), (1.0, 200.0, 50.0)] { let p = rim_at(&b, 16.0, t); assert!((p.0 - x).abs() < 0.01 && (p.1 - y).abs() < 0.01, "{t} {p:?}") }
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
}
