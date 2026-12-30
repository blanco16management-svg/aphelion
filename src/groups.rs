//! What you decide about groups of tabs yourself: their names and colors, what is in them and where they are. The panel under a
//! group's name and the page with all groups work on this. Which tabs belong together by themselves is in `group.rs`.
use crate::app;
use crate::plat;
use crate::ui::{self, GroupLook, R, Slot, r};
use crate::win::{Float, Tab, Win};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

/// Its name, when it has another one than Aphelion gave it, and which of the colors.
type Looks = BTreeMap<String, (Option<String>, Option<usize>)>;
thread_local! {
    static LOOKS: RefCell<Option<Looks>> = const { RefCell::new(None) };
    /// What you call them in private windows. Gone with the last of those.
    static LOOSE: RefCell<Looks> = const { RefCell::new(BTreeMap::new()) };
}
pub fn private_gone() { LOOSE.with(|l| l.borrow_mut().clear()) }
fn looks<R>(f: impl FnOnce(&mut Looks) -> R) -> R {
    LOOKS.with(|l| f(l.borrow_mut().get_or_insert_with(|| app::with(|a| a.store.borrow().get("group_looks")).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default())))
}
thread_local!(static AUTO: RefCell<HashMap<String, ui::Rgb>> = RefCell::default());
/// The color a group gets by itself: its own, or if a group next to it has that already, the free one that looks least like the others.
fn free(own: ui::Rgb, taken: &[ui::Rgb]) -> ui::Rgb {
    if !taken.contains(&own) { return own }
    let near = |c: &ui::Rgb| taken.iter().map(|t| (c.0 - t.0).powi(2) + (c.1 - t.1).powi(2) + (c.2 - t.2).powi(2)).fold(f64::MAX, f64::min);
    ui::COLORS.into_iter().filter(|c| !taken.contains(c)).max_by(|a, b| near(a).total_cmp(&near(b))).unwrap_or(own)
}
/// Two groups in one window don't look the same. Who was there first keeps its color. Nothing of this is written down.
pub fn colors(keys: &[String], private: bool) {
    for (i, k) in keys.iter().enumerate() {
        if keys[..i].contains(k) || AUTO.with(|a| a.borrow().contains_key(k)) { continue }
        let taken: Vec<ui::Rgb> = keys.iter().filter(|o| *o != k && AUTO.with(|a| a.borrow().contains_key(*o))).map(|o| look(o, private).color).collect();
        AUTO.with(|a| a.borrow_mut().insert(k.clone(), free(ui::group_color(k), &taken)));
    }
}
pub fn look(key: &str, private: bool) -> GroupLook {
    let mine = if private { LOOSE.with(|l| l.borrow().get(key).cloned()) } else { None }.or_else(|| looks(|l| l.get(key).cloned())).unwrap_or_default();
    GroupLook { name: mine.0.unwrap_or_else(|| if key == "Watch" { "Videos" } else { key }.into()), color: mine.1.and_then(|i| ui::COLORS.get(i).copied()).or_else(|| AUTO.with(|a| a.borrow().get(key).copied())).unwrap_or_else(|| ui::group_color(key)), key: key.into(), open: false }
}
// ── the same groups on your other devices ──

/// Which one is which there. Here a group goes by its name, there by a number.
fn known() -> BTreeMap<String, String> { app::with(|a| a.store.borrow().get("sync_groups")).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default() }
fn know(all: &BTreeMap<String, String>) { app::with(|a| a.store.borrow().set("sync_groups", &serde_json::to_string(all).unwrap_or_default()).ok()); }
pub fn far(key: &str) -> Option<String> { known().get(key).cloned() }
/// Groups that only have tabs of profiles that go through Tor. What they are called stays on this computer, also when those tabs are closed.
fn hushed() -> std::collections::BTreeSet<String> {
    let before: std::collections::BTreeSet<String> = app::with(|a| a.store.borrow().get("tor_groups")).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    let mut open = std::collections::BTreeMap::new();
    for w in app::windows().iter().filter(|w| !w.private) {
        for t in w.tabs.borrow().iter() {
            let tor = w.via_tor(t);
            for g in [t.group.borrow().clone(), t.fixed.borrow().clone()].into_iter().flatten().filter(|g| !g.is_empty()) { *open.entry(g).or_insert(true) &= tor }
        }
    }
    let now = quiet(before.clone(), &open);
    if now != before { app::with(|a| a.store.borrow().set("tor_groups", &serde_json::to_string(&now).unwrap_or_default()).ok()); }
    now
}
/// `open`: the groups there are, and whether all their tabs go through Tor.
fn quiet(mut before: std::collections::BTreeSet<String>, open: &BTreeMap<String, bool>) -> std::collections::BTreeSet<String> {
    for (g, tor) in open { if *tor { before.insert(g.clone()); } else { before.remove(g); } }
    before
}
/// Groups you made or gave a name: their number, name and color. The ones Aphelion makes by itself it also makes there.
pub fn named() -> Vec<(String, String, usize)> {
    let mut keys: std::collections::BTreeSet<String> = looks(|l| l.iter().filter(|e| e.1.0.is_some()).map(|e| e.0.clone()).collect());
    for w in app::windows().iter().filter(|w| !w.private) { keys.extend(w.tabs.borrow().iter().filter_map(|t| t.fixed.borrow().clone()).filter(|f| !f.is_empty())) }
    let not = hushed();
    keys.retain(|k| !not.contains(k));
    let (mut all, before) = (known(), known().len());
    let out = keys.into_iter().map(|k| { let l = look(&k, false); let id = all.entry(k).or_insert_with(|| crate::sync::lock::hex(&crate::sync::lock::random::<8>())).clone(); (id, l.name, ui::COLORS.iter().position(|c| *c == l.color).unwrap_or(0)) }).collect();
    if all.len() != before { know(&all) }
    out
}
/// The first time together: a group that is called the same is the same. Name and number of each.
pub fn meet(there: &[(String, String)]) {
    named();
    let mut all = known();
    for (k, id) in &mut all { let n = look(k, false).name; if let Some(t) = there.iter().find(|t| t.0 == n) { *id = t.1.clone() } }
    know(&all);
}
/// Which group here is the one from elsewhere with this number and name. `own`: the number that isn't needed any more. Nothing: another one with this name is already there.
fn place(all: &mut BTreeMap<String, String>, id: &str, name: &str, shown: impl Fn(&str) -> String, used: impl Fn(&str) -> bool) -> Option<(String, Option<String>)> {
    if let Some(e) = all.iter().find(|e| e.1 == id) { return Some((e.0.clone(), None)) }
    // Called the same here and there: one group. Both sides keep the smaller number, so they agree, whoever heard of it first.
    let same = all.keys().find(|k| shown(k) == name).cloned().or_else(|| (shown(name) == name).then(|| name.to_string()));
    if let Some(key) = same {
        if all.get(&key).is_some_and(|own| own.as_str() < id) { return None }
        let own = all.insert(key.clone(), id.into());
        return Some((key, own))
    }
    // That is only what another one here was called at first, before you gave it a name. The two have nothing to do with each other.
    let key = (2..).map(|n| format!("{name} {n}")).find(|k| !all.contains_key(k) && !used(k))?;
    all.insert(key.clone(), id.into());
    Some((key, None))
}
/// Number, name and color of the groups there are now. Gives back the numbers from here that nobody needs any more.
pub fn from_far(l: &[(String, String, Option<usize>)]) -> Vec<String> {
    let mut all = known();
    let before = all.clone();
    let open: std::collections::HashSet<String> = app::windows().iter().filter(|w| !w.private).flat_map(|w| w.tabs.borrow().iter().filter_map(|t| t.group.borrow().clone()).collect::<Vec<_>>()).collect();
    let mut left = vec![];
    for (id, name, color) in l {
        let Some((key, own)) = place(&mut all, id, name, |k| look(k, false).name, |k| open.contains(k) || look(k, false).name != k) else { continue };
        left.extend(own);
        let is = look(&key, false);
        let new = (is.name != *name, color.and_then(|c| ui::COLORS.get(c)).is_some_and(|c| *c != is.color));
        if new.0 || new.1 { change(&key, false, |m| { if new.0 { m.0 = Some(name.clone()) } if new.1 { m.1 = *color } }) }
    }
    if all != before { know(&all) }
    left
}
/// The names of groups that are on another device as well, to put a tab in.
pub fn others() -> Vec<String> { if crate::sync::on() { known().into_keys().collect() } else { vec![] } }

fn change(key: &str, private: bool, f: impl FnOnce(&mut (Option<String>, Option<usize>))) {
    if private {
        let was = looks(|l| l.get(key).cloned()).unwrap_or_default();
        return LOOSE.with(|l| f(l.borrow_mut().entry(key.into()).or_insert(was)));
    }
    let all = looks(|l| {
        f(l.entry(key.into()).or_default());
        l.retain(|_, v| *v != (None, None));
        serde_json::to_string(l).unwrap_or_default()
    });
    app::with(|a| a.store.borrow().set("group_looks", &all).ok());
    // Before its tabs can be closed.
    hushed();
    for w in app::windows() { w.shell.redraw(); w.tell_groups() }
}

/// The panel under the name of a group.
#[derive(Default)]
pub struct Fold {
    pub key: String,
    /// How far its list is scrolled, in rows.
    first: f64,
    /// The row in your hand: which tab, where you hold it, where the mouse is, and whether it went anywhere yet.
    hand: Option<(u32, f64, (f64, f64), bool)>,
    /// Where each row is drawn right now.
    at: HashMap<u32, f64>,
    moving: bool,
}

/// One thing in the row of tabs, as far as moving another past it is concerned.
struct Thing { id: Option<u32>, group: Option<String>, name: bool, at: R }
/// In the sidebar everything here goes along the list: `x` is how far down, `w` how high.
/// Where something lands that is `w` wide and whose left edge is at `x`: before which of the things, and in what group.
/// `me`: where it is among them now, `mine`: its group. Without `joins` it only goes between groups.
fn landing(rest: &[Thing], me: usize, x: f64, w: f64, mine: Option<&str>, joins: bool) -> (usize, Option<String>) {
    let mid = |i: usize, t: &Thing| {
        let m = t.at.x + t.at.w / 2.0;
        // The name of a group is small. In or out takes a clear movement all the same.
        let far = if t.name && joins { (w * 0.35).min(40.0) } else { 0.0 };
        if i < me { m - if t.group.as_deref() == mine { far } else { 0.0 } } else { m + far }
    };
    let k = rest.iter().enumerate().filter(|(i, t)| if *i < me { x >= mid(*i, t) } else { x + w > mid(*i, t) }).count();
    if !joins { return (k, None) }
    let Some((prev, g)) = k.checked_sub(1).and_then(|i| rest.get(i)).and_then(|t| Some((t, t.group.clone()?))) else { return (k, None) };
    let inside = rest.get(k).is_some_and(|t| !t.name && t.group.as_ref() == Some(&g));
    // At the end of a group it is a question of how far you pull it away, or push it in.
    let end = prev.at.x + prev.at.w;
    let near = if mine == Some(&*g) { x < end + w * 0.5 } else { x < end - prev.at.w.min(w) * 0.2 };
    (k, (inside || near).then_some(g))
}

impl Win {
    // ── in the bar ──

    /// The tab you hold is at `x` now. Whatever it passed makes room.
    fn carry_along(&self, id: u32, x: f64) {
        let Some(t) = self.tab(id) else { return };
        let mine = t.group.borrow().clone();
        let (pinned, joins) = (t.pinned.get(), t.web() && !t.pinned.get());
        let mut all = self.things(pinned, !joins && !pinned);
        let Some(me) = all.iter().position(|q| q.id == Some(id) && !q.name && (q.group.is_none() || joins)) else { return };
        let w = all.remove(me).at.w;
        let (k, to) = landing(&all, me, x, w, mine.as_deref(), joins);
        if k == me && to == mine { return }
        let before = all[k..].iter().find_map(|q| q.id);
        // First to its place. A group is where the first of its tabs is, so the other way around it would come over here.
        self.move_tab(id, before.filter(|b| *b != id));
        if to != mine { self.keep_others(id); *t.fixed.borrow_mut() = Some(to.clone().unwrap_or_default()); *t.group.borrow_mut() = to; }
        self.regroup();
        self.lay();
        self.shell.draw_now();
        crate::sound::snap();
    }
    /// The mouse is at `at` with this tab, and `grab` of its width and height is before it. Whatever it passed makes room. At the top it becomes a favorite,
    /// between those and the air under the pinned ones it is pinned, and further down it is one of today's.
    pub fn carry_tab(&self, id: u32, at: (f64, f64), grab: (f64, f64)) {
        if !self.beside() { let wide = self.motion.places.borrow().iter().find(|q| q.0 == Slot::Tab(id)).map_or(0.0, |q| q.1.w); return self.carry_along(id, at.0 - grab.0 * wide) }
        let Some(t) = self.tab(id) else { return };
        let d = self.side_lay();
        let here = self.space.get();
        let edge = d.leaves.iter().find(|l| l.space == here).filter(|l| l.pause.1 > 0.0).map_or(d.list.y, |l| d.list.y - self.motion.rolled(here) + (l.pause.0 + l.pause.1) / 2.0);
        let was = (t.fav.get(), t.pinned.get());
        let fav = t.web() && !self.private && at.1 < d.zone.y + d.zone.h && (d.hint.is_some() || !d.favs.is_empty());
        let now = if fav { (true, true) } else { (false, at.1 < edge && (t.web() || was.1)) };
        let moved = now != was;
        if moved {
            t.fav.set(now.0);
            t.pinned.set(now.1);
            if !now.0 { t.space.set(here) }
            self.lay();
        }
        let done = || { self.regroup(); self.lay(); self.shell.draw_now(); crate::sound::snap() };
        if fav {
            let d = self.side_lay();
            let far = |a: &R| (a.x + a.w / 2.0 - at.0).hypot(a.y + a.h / 2.0 - at.1);
            let Some(k) = (0..d.favs.len()).min_by(|a, b| far(&d.favs[*a].1).total_cmp(&far(&d.favs[*b].1))) else { return };
            let ids: Vec<u32> = d.favs.iter().filter_map(|q| if let Slot::Tab(i) = q.0 { Some(i) } else { None }).collect();
            if ids.get(k) == Some(&id) { if moved { done() } return }
            let rest: Vec<u32> = ids.into_iter().filter(|i| *i != id).collect();
            self.move_tab(id, rest.get(k).copied());
            return done();
        }
        let mine = t.group.borrow().clone().filter(|_| !now.1);
        let (pinned, joins) = (now.1, t.web() && !now.1);
        let mut all = self.things(pinned, !joins && !pinned);
        let Some(me) = all.iter().position(|q| q.id == Some(id) && !q.name && (q.group.is_none() || joins || pinned)) else { return };
        let w = all.remove(me).at.w;
        let (k, to) = landing(&all, me, at.1 - grab.1 * ui::ROW, w, mine.as_deref(), joins);
        if k == me && to == mine { if moved { done() } return }
        let before = all[k..].iter().find_map(|q| q.id);
        // First to its place. A group is where the first of its tabs is, so the other way around it would come over here.
        self.move_tab(id, before.filter(|b| *b != id));
        if to != mine && !pinned { self.keep_others(id); *t.fixed.borrow_mut() = Some(to.clone().unwrap_or_default()); *t.group.borrow_mut() = to; }
        done();
    }
    /// The same for a whole group, held by its name.
    pub fn carry_group(&self, key: &str, x: f64) {
        let mut all = self.things(false, true);
        let Some(me) = all.iter().position(|q| q.group.as_deref() == Some(key)) else { return };
        let w = all.remove(me).at.w;
        let (k, _) = landing(&all, me, x, w, None, false);
        if k == me { return }
        self.move_group(key, all[k..].iter().find_map(|q| q.id));
        self.lay();
        self.shell.draw_now();
        crate::sound::snap();
    }
    /// Where everything will be the next time the bar is drawn. The mouse may be further by then, and counts from there.
    fn lay(&self) {
        if self.beside() {
        let all = ui::places(&self.look(), self.shell.wide(), self.shell.whole().1, self.motion.rolled(self.space.get()));
        *self.motion.places.borrow_mut() = all;
        return
        }
        let mut places = self.motion.places.borrow_mut();
        let gap = self.motion.top.width.get().2;
        for pinned in [true, false] {
            let old: Vec<(Slot, R)> = places.iter().filter(|q| match &q.0 { Slot::Tab(id) => self.tab(*id).is_some_and(|t| t.pinned.get() == pinned), _ => !pinned }).cloned().collect();
            let Some(mut x) = old.iter().map(|q| q.1.x).reduce(f64::min) else { continue };
            let mut put = |s: Slot, more: f64| if let Some(q) = places.iter_mut().find(|q| q.0 == s) { x += more; q.1.x = x; x += q.1.w + if pinned { 4.0 } else { gap } };
            let mut was: Option<Option<String>> = None;
            for t in self.order().iter().filter(|t| t.pinned.get() == pinned) {
                let g = t.group.borrow().clone();
                let new = was.as_ref() != Some(&g);
                // A little more room around a group than in it.
                let more = if new && was.is_some() { gap } else { 0.0 };
                if let Some(g) = g.clone().filter(|_| new) { put(Slot::Group(0, g), more); put(Slot::Tab(t.id), 0.0) } else { put(Slot::Tab(t.id), more) }
                was = Some(g);
            }
        }
        let gone: Vec<Slot> = places.iter().filter(|q| matches!(&q.0, Slot::Group(_, g) if !self.tabs.borrow().iter().any(|t| t.group.borrow().as_ref() == Some(g)))).map(|q| q.0.clone()).collect();
        places.retain(|q| !gone.contains(&q.0));
    }
    /// What is in the list, from top to bottom. `whole`: a group is one thing, with the first of its tabs as its number.
    fn things(&self, pinned: bool, whole: bool) -> Vec<Thing> {
        let mut all: Vec<Thing> = vec![];
        let mut places: Vec<(Slot, R)> = self.motion.places.borrow().iter().map(|(s, a)| (s.clone(), if self.beside() { r(a.y, 0.0, a.h, 1.0) } else { *a })).collect();
        places.sort_by(|a, b| a.1.x.total_cmp(&b.1.x));
        let firsts: Vec<(Option<String>, u32)> = self.here().iter().map(|t| (t.group.borrow().clone(), t.id)).collect();
        let first = |g: &str| firsts.iter().find(|f| f.0.as_deref() == Some(g)).map(|f| f.1);
        for (s, at) in places {
            match s {
                Slot::Group(_, g) => if !pinned { all.push(Thing { id: first(&g), group: Some(g), name: true, at }) },
                Slot::Tab(id) => {
                    let Some(t) = self.tab(id).filter(|t| t.pinned.get() == pinned && (!t.fav.get() || !self.beside())) else { continue };
                    let group = t.group.borrow().clone().filter(|_| !pinned);
                    match all.iter_mut().find(|q| whole && q.name && q.group == group) {
                        Some(q) => q.at.w = at.x + at.w - q.at.x,
                        None => all.push(Thing { id: Some(id), group, name: false, at }),
                    }
                }
                Slot::New(_) => {}
            }
        }
        all
    }
    fn move_group(&self, key: &str, before: Option<u32>) {
        let (mine, mut rest): (Vec<Rc<Tab>>, Vec<Rc<Tab>>) = self.order().into_iter().partition(|t| !t.pinned.get() && (!ui::beside() || t.space.get() == self.space.get()) && t.group.borrow().as_deref() == Some(key));
        let at = before.and_then(|b| rest.iter().position(|t| t.id == b)).unwrap_or(rest.len());
        rest.splice(at..at, mine);
        *self.tabs.borrow_mut() = rest;
        self.shell.redraw();
        self.tell_groups();
        app::save_soon();
    }

    // ── what you can do with one ──

    fn members(&self, key: &str) -> Vec<Rc<Tab>> { self.here().into_iter().filter(|t| !t.pinned.get() && t.group.borrow().as_deref() == Some(key)).collect() }
    /// A group nobody had before, with this tab in it. Its name is yours to choose.
    pub fn new_group(&self, id: u32) -> Option<String> {
        let t = self.tab(id).filter(|t| t.web() && !t.pinned.get())?;
        let taught: Vec<String> = app::with(|a| a.store.borrow().taught()).unwrap_or_default().into_iter().map(|t| t.name).collect();
        let used = |n: &String| taught.contains(n) || looks(|l| l.contains_key(n)) || LOOSE.with(|l| l.borrow().contains_key(n)) || app::windows().iter().any(|w| w.tabs.borrow().iter().any(|t| t.group.borrow().as_ref() == Some(n)));
        let key = (1..).map(|i| if i == 1 { "New group".into() } else { format!("New group {i}") }).find(|n| !used(n))?;
        self.teach(t.id, &key);
        // A color no other group here has.
        let taken: Vec<ui::Rgb> = self.order().iter().filter_map(|t| t.group.borrow().clone()).filter(|g| *g != key).map(|g| look(&g, self.private).color).collect();
        let own = ui::COLORS.into_iter().find(|c| !taken.contains(c));
        if let Some(i) = own.and_then(|_| { let c = free(taken.first().copied().unwrap_or(ui::COLORS[0]), &taken); ui::COLORS.iter().position(|x| *x == c) }) { change(&key, self.private, |l| l.1 = Some(i)) }
        Some(key)
    }
    pub fn name_group(&self, key: &str, name: &str) {
        let name: String = name.trim().chars().take(40).collect();
        change(key, self.private, |l| l.0 = Some(name).filter(|n| !n.is_empty() && n != key));
        self.shell.redraw();
        self.tell_groups();
    }
    pub fn color_group(&self, key: &str, i: usize) {
        if i < ui::COLORS.len() { change(key, self.private, |l| l.1 = Some(i)) }
        self.shell.redraw();
        self.tell_groups();
    }
    /// Its tabs stay open, each on its own.
    pub fn ungroup(&self, key: &str) {
        self.keep_others(0);
        for t in self.members(key) { *t.fixed.borrow_mut() = Some(String::new()); }
        self.regroup();
    }
    pub fn close_group(&self, key: &str) { for t in self.members(key) { self.leave_tab(t.id) } }
    /// Puts a tab in a group, or in none, before another one.
    fn put(&self, id: u32, to: &str, before: Option<u32>) {
        let Some(t) = self.tab(id).filter(|t| t.web() && !t.pinned.get()) else { return };
        let group = Some(to.to_string()).filter(|g| !g.is_empty());
        // Behind the last one of the group, wherever that is.
        let next = before.or_else(|| { let all = self.order(); let i = all.iter().rposition(|x| x.id != id && group.is_some() && *x.group.borrow() == group)?; all[i + 1..].iter().find(|x| x.id != id).map(|x| x.id) });
        let new = *t.group.borrow() != group;
        self.move_tab(id, next);
        *t.group.borrow_mut() = group;
        if new { self.teach(id, to) } else { self.tell_groups(); app::save_soon() }
    }

    // ── the panel ──

    /// Opens under the name of a group, or closes. `name`: you want to give it a name right away.
    pub fn show_group(&self, key: Option<&str>, name: bool) {
        if self.naming.get().is_some() { self.name_folder(None) }
        let was = self.fold.borrow().as_ref().map(|f| f.key.clone());
        if was.as_deref() == key { return }
        if key.is_some() { self.find_bar(false); self.close_panels(Some(Float::Group)); }
        *self.fold.borrow_mut() = key.map(|k| Fold { key: k.into(), ..Fold::default() });
        if let Some(k) = key { self.shell.write_name(&look(k, self.private).name) }
        self.show(Float::Group);
        if key.is_some() { if name { self.shell.focus_find() } else { self.shell.take_keys() } } else { self.shell.stop_naming() }
        self.shell.redraw();
    }
    pub fn group_open(&self) -> Option<String> { self.fold.borrow().as_ref().map(|f| f.key.clone()) }
    /// You typed in its name.
    pub fn named(&self) { if let Some(k) = self.group_open() { self.name_group(&k, &self.shell.finding()) } }
    /// Whatever happened to its tabs, the panel shows it. It closes with the last of them.
    pub fn group_changed(&self) {
        let Some(k) = self.group_open() else { return };
        if self.members(&k).is_empty() { self.show_group(None, false) } else { self.show(Float::Group) }
    }
    fn rows_fit(&self, n: usize) -> usize { (((self.shell.whole().1 - ui::GROUP_TOP - ui::GROUP_END - 24.0) / ui::GROUP_ROW) as usize).clamp(2, 12).min(n) }
    pub fn group_at(&self) -> R {
        if let Some(id) = self.naming.get() { return self.naming_at(id) }
        let Some(k) = self.group_open() else { return r(0.0, 0.0, 1.0, 1.0) };
        let n = self.members(&k).len();
        if !self.beside() {
            let x = self.motion.places.borrow().iter().find(|q| q.0 == Slot::Group(0, k.clone())).map_or(8.0, |q| q.1.x);
            return r(x.min(self.shell.whole().0 - ui::GROUP - 8.0).max(8.0), ui::ROW1 + 4.0, ui::GROUP, ui::GROUP_TOP + self.rows_fit(n) as f64 * ui::GROUP_ROW + ui::GROUP_END)
        }
        // Beside its name, so the tabs under that stay in sight.
        let y = self.motion.places.borrow().iter().find(|q| q.0 == Slot::Group(self.space.get(), k.clone())).map_or(ui::UNDER, |q| q.1.y);
        let high = ui::GROUP_TOP + self.rows_fit(n) as f64 * ui::GROUP_ROW + ui::GROUP_END;
        r((self.shell.wide() + 6.0).min(self.shell.whole().0 - ui::GROUP - 8.0).max(8.0), y.min(self.shell.whole().1 - high - 12.0).max(8.0).round(), ui::GROUP, high)
    }
    pub fn group_draw(&self, p: &dyn ui::Paint, over: ui::At) -> Vec<ui::Spot> {
        if self.naming.get().is_some() { ui::naming(p); return vec![] }
        let mut open = self.fold.borrow_mut();
        let Some(f) = open.as_mut() else { return vec![] };
        let all = self.members(&f.key);
        let fits = self.rows_fit(all.len());
        f.first = f.first.clamp(0.0, (all.len() - fits) as f64);
        f.moving = false;
        f.at.retain(|id, _| all.iter().any(|t| t.id == *id));
        let still = self.shell.calm();
        let rows: Vec<ui::GroupRow> = all.iter().enumerate().map(|(i, t)| {
            let to = (i as f64 - f.first) * ui::GROUP_ROW;
            let y = f.at.entry(t.id).or_insert(to);
            let held = f.hand.filter(|h| h.0 == t.id && h.3);
            if let Some(h) = held { *y = h.2.1 - h.1 - ui::GROUP_TOP } else if still || (*y - to).abs() < 0.4 { *y = to } else { *y += (to - *y) * 0.28; f.moving = true }
            ui::GroupRow { title: t.name(), icon: t.icon.borrow().clone(), y: *y, held: held.is_some(), away: held.is_some_and(|h| h.2.0 < -20.0 || h.2.0 > ui::GROUP + 20.0), here: t.id == self.active.get() }
        }).collect();
        if f.moving { let me = self.me.clone(); plat::frame(0.008, move || if let Some(w) = me.upgrade() { if w.group_open().is_some() { w.show(Float::Group) } }) }
        let look = look(&f.key, self.private);
        ui::group(p, &look, &rows, fits, (f.first > 0.0, f.first < (all.len() - fits) as f64), over)
    }
    pub fn group_press(&self, i: usize, what: &str) {
        let Some(k) = self.group_open() else { return };
        let tab = self.members(&k).get(i).map(|t| t.id);
        match (what, tab) {
            ("color", _) => { self.color_group(&k, i); self.show(Float::Group) }
            ("tab", Some(id)) => { self.select(id); self.group_changed() }
            ("close", Some(id)) => self.leave_tab(id),
            ("out", Some(id)) => self.teach(id, ""),
            ("groups", _) => { self.show_group(None, false); self.page("groups") }
            ("ungroup", _) => { self.show_group(None, false); self.ungroup(&k) }
            ("shut", _) => { self.show_group(None, false); self.close_group(&k) }
            _ => {}
        }
    }
    pub fn group_wheel(&self, by: f64) { if let Some(f) = self.fold.borrow_mut().as_mut() { f.first += by / ui::GROUP_ROW; f.at.clear() } self.show(Float::Group) }
    /// The mouse was pressed on a row, moves with it, or lets go of it. True: it took something along, so this is no click.
    pub fn group_hold(&self, x: f64, y: f64) {
        let Some(k) = self.group_open().filter(|_| y >= ui::GROUP_TOP && x < ui::GROUP - 74.0) else { return };
        let all = self.members(&k);
        if let Some(f) = self.fold.borrow_mut().as_mut() {
            let i = ((y - ui::GROUP_TOP) / ui::GROUP_ROW + f.first).floor();
            f.hand = all.get(i as usize).filter(|_| i < f.first + self.rows_fit(all.len()) as f64).map(|t| (t.id, y - ui::GROUP_TOP - (i - f.first) * ui::GROUP_ROW, (x, y), false));
        }
    }
    pub fn group_pull(&self, x: f64, y: f64) -> bool {
        let Some(k) = self.group_open() else { return false };
        let (id, first, y0) = {
            let mut open = self.fold.borrow_mut();
            let Some(f) = open.as_mut() else { return false };
            let Some(h) = f.hand.as_mut() else { return false };
            if !h.3 && (h.2.0 - x).abs().max((h.2.1 - y).abs()) < 5.0 { return false }
            (h.2, h.3) = ((x, y), true);
            (h.0, f.first, h.1)
        };
        let all = self.members(&k);
        if let Some(i) = all.iter().position(|t| t.id == id) {
            // Its middle decides, against the middle of the ones beside it.
            let at = (((y - y0 - ui::GROUP_TOP) / ui::GROUP_ROW + first).round().max(0.0) as usize).min(all.len() - 1);
            if at != i { let next = if at > i { all.get(at + 1).map(|t| t.id).or_else(|| self.after(all[at].id)) } else { Some(all[at].id) }; self.move_tab(id, next); self.tell_groups(); app::save_soon() }
        }
        self.show(Float::Group);
        true
    }
    pub fn group_drop(&self, x: f64) -> bool {
        let Some(h) = self.fold.borrow_mut().as_mut().and_then(|f| f.hand.take()).filter(|h| h.3) else { return false };
        if x < -20.0 || x > ui::GROUP + 20.0 { self.teach(h.0, "") } else { self.show(Float::Group) }
        true
    }
    fn after(&self, id: u32) -> Option<u32> { let all = self.order(); let i = all.iter().position(|t| t.id == id)?; all.get(i + 1).map(|t| t.id) }

    // ── the page ──

    /// The page with all groups shows them as they are now, wherever it is open in this window.
    pub fn tell_groups(&self) {
        let open: Vec<_> = self.tabs.borrow().iter().filter(|t| *t.url.borrow() == PAGE).filter_map(|t| t.view.borrow().clone()).collect();
        if open.is_empty() || self.telling.replace(true) { return }
        let me = self.me.clone();
        plat::later(0.03, move || if let Some(w) = me.upgrade() {
            w.telling.set(false);
            let js = format!("groups({})", w.groups_json().to_string().replace('<', "\\u003c"));
            for v in open { v.run(&js, false) }
        });
    }
    fn groups_json(&self) -> Value {
        let icon = |h: &str| app::with(|a| a.store.borrow().icon(h)).map(|d| crate::pages::data_url(&d));
        let mut all: Vec<(Option<String>, Vec<Value>)> = vec![];
        for t in self.order().iter().filter(|t| t.web() && !t.pinned.get()) {
            let g = t.group.borrow().clone();
            let row = json!({"id": t.id, "title": t.name(), "host": t.host(), "icon": icon(&t.host()), "here": t.id == self.active.get()});
            match all.iter_mut().find(|q| q.0 == g) { Some(q) => q.1.push(row), None => all.push((g, vec![row])) }
        }
        // Tabs without a group stand last, in one place.
        all.sort_by_key(|q| q.0.is_none());
        json!({"colors": ui::COLORS.iter().map(|c| crate::pages::hex(*c)).collect::<Vec<_>>(), "groups": all.into_iter().map(|(g, tabs)| {
            let l = look(g.as_deref().unwrap_or(""), self.private);
            json!({"key": g, "name": if g.is_some() { &*l.name } else { "" }, "color": ui::COLORS.iter().position(|c| *c == l.color), "tabs": tabs})
        }).collect::<Vec<_>>()})
    }
    /// A button on that page.
    pub fn groups_act(&self, v: &str) {
        let Ok(v) = serde_json::from_str::<Value>(v) else { return };
        let (key, id) = (v["key"].as_str().unwrap_or(""), v["id"].as_u64().map(|i| i as u32));
        match (v["do"].as_str().unwrap_or(""), id) {
            ("look", _) => {}
            ("move", Some(id)) => self.put(id, key, v["before"].as_u64().map(|b| b as u32)),
            ("new", Some(id)) => drop(self.new_group(id)),
            ("go", Some(id)) => self.select(id),
            ("close", Some(id)) => self.leave_tab(id),
            ("name", _) if !key.is_empty() => self.name_group(key, v["name"].as_str().unwrap_or("")),
            ("color", _) if !key.is_empty() => self.color_group(key, v["color"].as_u64().unwrap_or(99) as usize),
            ("ungroup", _) if !key.is_empty() => self.ungroup(key),
            ("shut", _) if !key.is_empty() => self.close_group(key),
            ("order", _) if !key.is_empty() => { let next = v["before"].as_str().and_then(|b| self.members(b).first().map(|t| t.id)); self.move_group(key, next) }
            _ => {}
        }
        self.tell_groups();
    }
}
pub const PAGE: &str = "aphelion://groups";

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn neighbors_differ() {
        let c = ui::COLORS;
        assert_eq!(free(c[3], &[]), c[3]);
        assert_eq!(free(c[3], &[c[1]]), c[3]);
        // Red and pink look alike, so next to red it becomes something else.
        let new = free(c[7], &[c[7]]);
        assert!(new != c[7] && new != c[0] && new != c[3]);
        assert!(![c[3], c[0]].contains(&free(c[3], &[c[3], c[0]])));
        // More groups than colors: then two of them have to share.
        assert_eq!(free(c[3], &c), c[3]);
    }
    #[test]
    fn groups_of_other_devices_find_their_place() {
        let all = |l: &[(&str, &str)]| l.iter().map(|(k, i)| (k.to_string(), i.to_string())).collect::<BTreeMap<String, String>>();
        let same = |k: &str| k.to_string();
        // Known by its number, whatever it is called now.
        let mut a = all(&[("Work", "5")]);
        assert_eq!(place(&mut a, "5", "Office", same, |_| false), Some(("Work".into(), None)));
        // A new one.
        assert_eq!(place(&mut a, "7", "Trip", same, |_| false), Some(("Trip".into(), None)));
        // Both made one with this name: the smaller number stays, on either side.
        assert_eq!(place(&mut a, "3", "Work", same, |_| false), Some(("Work".into(), Some("5".into()))));
        assert_eq!(a["Work"], "3");
        assert_eq!(place(&mut a, "5", "Work", same, |_| false), None);
        assert_eq!(a["Work"], "3");
        // "Watch" is called "Videos" here. A group that is really called "Watch" is another one, and so is the next.
        let shown = |k: &str| if k == "Watch" { "Videos".to_string() } else { k.to_string() };
        let mut a = all(&[("Watch", "5")]);
        assert_eq!(place(&mut a, "1", "Watch", shown, |k| k == "Watch 2"), Some(("Watch 3".into(), None)));
        assert_eq!(a, all(&[("Watch", "5"), ("Watch 3", "1")]));
        // And one with the name that this one shows is the same.
        assert_eq!(place(&mut a, "2", "Videos", shown, |_| false), Some(("Watch".into(), Some("5".into()))));
    }
    #[test]
    fn names_of_groups_in_tor_stay_here() {
        let open = |l: &[(&str, bool)]| l.iter().map(|(k, t)| (k.to_string(), *t)).collect::<BTreeMap<String, bool>>();
        let a = quiet(Default::default(), &open(&[("Secret", true), ("Work", false)]));
        assert_eq!(a.iter().collect::<Vec<_>>(), ["Secret"]);
        // Its tabs are closed, and it is still nobody's business.
        let a = quiet(a, &open(&[("Work", true)]));
        assert_eq!(a.iter().collect::<Vec<_>>(), ["Secret", "Work"]);
        // A tab from somewhere else is in it now.
        assert_eq!(quiet(a, &open(&[("Secret", false)])).iter().collect::<Vec<_>>(), ["Work"]);
    }
    /// "a", "[Code]" for the name of a group, "b*Code" for a tab in it. Names are 40 wide, tabs 100, and 4 lie between.
    fn row(s: &str) -> Vec<Thing> {
        let mut x = 0.0;
        s.split(' ').enumerate().map(|(i, t)| {
            let name = t.starts_with('[');
            let group = if name { Some(t.trim_matches(['[', ']']).to_string()) } else { t.split_once('*').map(|q| q.1.into()) };
            let w = if name { 40.0 } else { 100.0 };
            let at = r(x, 0.0, w, 28.0);
            x += w + 4.0;
            Thing { id: Some(i as u32), group, name, at }
        }).collect()
    }
    /// Moves the tab at `me` by `by` points: its new place, and its group there.
    fn pull(s: &str, me: usize, by: f64) -> (usize, Option<String>) {
        let mut all = row(s);
        let t = all.remove(me);
        landing(&all, me, t.at.x + by, t.at.w, t.group.as_deref(), true)
    }
    #[test]
    fn a_tab_changes_place_when_it_is_halfway_over_the_next() {
        assert_eq!(pull("a b c", 0, 40.0), (0, None));
        assert_eq!(pull("a b c", 0, 60.0), (1, None));
        assert_eq!(pull("a b c", 0, 900.0), (2, None));
        assert_eq!(pull("a b c", 2, -60.0), (1, None));
        assert_eq!(pull("a b c", 2, -900.0), (0, None));
    }
    #[test]
    fn a_tab_goes_into_a_group_and_out_of_it() {
        let code = || Some("Code".to_string());
        // In from the left, past the name, and in from the right.
        assert_eq!(pull("a [Code] b*Code c*Code d", 0, 20.0), (0, None));
        assert_eq!(pull("a [Code] b*Code c*Code d", 0, 70.0), (1, code()));
        assert_eq!(pull("a [Code] b*Code c*Code d", 4, -10.0), (4, None));
        assert_eq!(pull("a [Code] b*Code c*Code d", 4, -40.0), (4, code()));
        assert_eq!(pull("a [Code] b*Code c*Code d", 4, -70.0), (3, code()));
        // Within it, and out at either end.
        assert_eq!(pull("a [Code] b*Code c*Code d", 2, 60.0), (3, code()));
        assert_eq!(pull("a [Code] b*Code c*Code d", 3, 30.0), (3, code()));
        assert_eq!(pull("a [Code] b*Code c*Code d", 3, 53.0), (3, None));
        assert_eq!(pull("a [Code] b*Code c*Code d", 2, -20.0), (2, code()));
        assert_eq!(pull("a [Code] b*Code c*Code d", 2, -64.0), (1, None));
        // The only one of its group can leave, too.
        assert_eq!(pull("[Code] b*Code c", 1, 20.0), (1, code()));
        assert_eq!(pull("[Code] b*Code c", 1, 53.0), (1, None));
    }
    #[test]
    fn what_has_no_group_goes_around_them() {
        let mut all = row("a [Code] b*Code d");
        // As one thing, like for a new tab or another group.
        all[1].at.w = 144.0;
        all.remove(2);
        let t = all.remove(0);
        assert_eq!(landing(&all, 0, t.at.x + 70.0, 100.0, None, false), (0, None));
        assert_eq!(landing(&all, 0, t.at.x + 80.0, 100.0, None, false), (1, None));
    }
}
