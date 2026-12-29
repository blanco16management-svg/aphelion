//! Spaces: sets of tabs with a name and an icon, one beside the other. They share your logins, unless you give one a profile for its new tabs.
//! Favorites are in all of them. Also what the sidebar does as a whole: clearing today's tabs, and going out of the way.
use crate::app::{self, Item};
use crate::plat;
use crate::profile;
use crate::sound::{self, Sound};
use crate::store::now;
use crate::ui::{self, R, r};
use crate::win::{Ask, Float, HOME, Tab, Win};
use serde::{Deserialize, Serialize};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Space { pub id: u32, pub name: String, pub icon: String, #[serde(default)] pub profile: Option<u32> }
/// More than this nobody finds again.
pub const MOST: usize = 12;
/// What a space can have as its icon.
pub const ICONS: [&str; 14] = ["home", "bag", "people", "starred", "code", "reader", "note", "play", "picture", "globe", "sun", "moon", "smile", "aphelion"];

thread_local!(static ALL: RefCell<Option<Vec<Space>>> = const { RefCell::new(None) });
fn read(s: Option<String>) -> Vec<Space> {
    let mut l: Vec<Space> = s.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    let mut seen = vec![];
    l.retain(|s| s.id > 0 && !seen.contains(&s.id) && { seen.push(s.id); true });
    for s in &mut l { if !ICONS.contains(&&*s.icon) { s.icon = ICONS[0].into() } }
    if l.is_empty() { l.push(Space { id: 1, name: "Personal".into(), icon: "home".into(), profile: None }) }
    l
}
/// From left to right. There is always one.
pub fn all() -> Vec<Space> { ALL.with(|a| a.borrow_mut().get_or_insert_with(|| read(app::with(|a| a.store.borrow().get("spaces")))).clone()) }
pub fn get(id: u32) -> Option<Space> { all().into_iter().find(|s| s.id == id) }
pub fn first() -> u32 { all()[0].id }
fn keep(l: Vec<Space>) {
    app::with(|a| a.store.borrow().set("spaces", &serde_json::to_string(&l).unwrap_or_default()).ok());
    ALL.with(|a| *a.borrow_mut() = Some(l));
    for w in app::windows() { w.shell.redraw() }
}
fn change(id: u32, f: impl FnOnce(&mut Space)) { let mut l = all(); if let Some(s) = l.iter_mut().find(|s| s.id == id) { f(s) } keep(l) }
fn add() -> Option<Space> {
    let mut l = all();
    if l.len() >= MOST { return None }
    let icon = ICONS.iter().find(|i| !l.iter().any(|s| s.icon == **i)).unwrap_or(&ICONS[0]);
    let s = Space { id: l.iter().map(|s| s.id).max().unwrap_or(0) + 1, name: "New Space".into(), icon: (*icon).into(), profile: None };
    l.push(s.clone());
    keep(l);
    Some(s)
}

/// How the sidebar stands in this window.
#[derive(Default)]
pub struct Side {
    /// You hid it. It comes over the page while the mouse is at the edge: `over`.
    pub hidden: Cell<bool>,
    pub over: Cell<bool>,
    /// How much of its width shows, 0 to 1, and how fast that changes. First beside the page, then over it.
    pub part: Cell<(f64, f64)>,
    pub slid: Cell<(f64, f64)>,
    /// The same for the row at the top, when that is where your tabs are, and which of the two there was the last time.
    pub down: Cell<(f64, f64)>,
    was: Cell<Option<bool>>,
    ticking: Cell<bool>,
    watching: Cell<bool>,
    /// Which way two fingers go in it: not known yet, up and down, or sideways.
    way: Cell<Option<bool>>,
    far: Cell<(f64, f64)>,
}

impl Win {
    // ── which one ──

    /// What you can see in the sidebar: the favorites, and the tabs of this space. The row at the top shows all there are.
    pub fn here(&self) -> Vec<Rc<Tab>> { let s = self.space.get(); self.order().into_iter().filter(|t| !ui::beside() || t.fav.get() || t.space.get() == s).collect() }
    /// Goes to a space, and to the tab you were on there.
    pub fn go_space(&self, id: u32) {
        if self.private || id == self.space.get() || get(id).is_none() { return }
        self.card_away();
        self.close_panels(None);
        self.end_picks();
        self.split.set(None);
        self.space.set(id);
        sound::play(Sound::Tick);
        let was = self.lasts.borrow().get(&id).copied().filter(|t| self.tab(*t).is_some_and(|t| t.fav.get() || t.space.get() == id));
        match was.or_else(|| self.here().iter().filter(|t| !t.fav.get()).max_by_key(|t| t.used.get()).map(|t| t.id)) { Some(t) => self.select(t), None => drop(self.new_tab(HOME, true)) }
        app::save_soon();
    }
    pub fn step_space(&self, by: isize) {
        let l = all();
        if let Some(i) = l.iter().position(|s| s.id == self.space.get()) { let to = (i as isize + by).rem_euclid(l.len() as isize); self.go_space(l[to as usize].id) }
    }
    pub fn new_space(&self) {
        if self.private { return }
        let Some(s) = add() else { return self.shell.tell("There is no room for another space", &format!("You can have {MOST} of them. Delete one you don’t need any more.")) };
        self.go_space(s.id);
        self.show_space(true, true);
    }
    /// Its tabs go to the space before it, so nothing is lost.
    fn drop_space(&self, id: u32) {
        let mut l = all();
        let Some(i) = l.iter().position(|s| s.id == id).filter(|_| l.len() > 1) else { return };
        l.remove(i);
        let to = l[i.saturating_sub(1)].id;
        for w in app::windows().into_iter().filter(|w| !w.private) {
            for t in w.tabs.borrow().iter().filter(|t| t.space.get() == id) { t.space.set(to) }
            w.lasts.borrow_mut().remove(&id);
            if w.space.get() == id { w.space.set(to); w.lasts.borrow_mut().insert(to, w.active.get()); }
            w.regroup();
        }
        keep(l);
        sound::play(Sound::Up);
        app::save_soon();
    }
    pub fn to_space(&self, id: u32, to: u32) {
        let Some(t) = self.tab(id).filter(|t| !self.private && get(to).is_some() && (t.fav.get() || t.space.get() != to)) else { return };
        let from = self.space.get();
        if t.fav.replace(false) { t.pinned.set(false) }
        t.space.set(to);
        self.lasts.borrow_mut().insert(to, id);
        sound::play(Sound::Tick);
        // You stay where you are, on the tab next to it.
        if self.active.get() == id && to != from { self.lasts.borrow_mut().remove(&from); self.leave_for(from) }
        self.regroup();
        self.place();
    }
    /// The tab you were on isn't in this space any more.
    fn leave_for(&self, space: u32) {
        self.split.set(None);
        self.space.set(space);
        match self.here().iter().max_by_key(|t| t.used.get()).map(|t| t.id) { Some(t) => self.select(t), None => drop(self.new_tab(HOME, true)) }
    }
    /// A tile at the top, in every space, or one of the pinned tabs of this one.
    pub fn favor(&self, id: u32, on: bool) {
        let Some(t) = self.tab(id).filter(|t| !self.private && t.web() && t.fav.get() != on) else { return };
        t.fav.set(on);
        t.pinned.set(true);
        if !on { t.space.set(self.space.get()) }
        sound::play(if on { Sound::Tick } else { Sound::Tock });
        self.move_tab(id, None);
        self.regroup();
    }
    /// Closes a group so that only its name shows, or opens it.
    pub fn fold_group(&self, key: &str) {
        let k = (self.space.get(), key.to_string());
        let mut l = self.folded.borrow_mut();
        if let Some(i) = l.iter().position(|f| *f == k) { l.remove(i); } else { l.push(k) }
        sound::play(Sound::Tick);
        self.shell.redraw();
        app::save_soon();
    }

    // ── two fingers in the sidebar ──

    /// `began`: they were just put down, `ended`: lifted, `glides`: it only rolls on by itself.
    pub fn side_wheel(&self, dx: f64, dy: f64, began: bool, ended: bool, glides: bool) {
        let n = if self.private { 1 } else { all().len() };
        if began { self.side.way.set(None); self.side.far.set((0.0, 0.0)) }
        if self.side.way.get() == Some(true) {
            if ended { self.side.way.set(Some(true)); let to = self.motion.settle(n); if let Some(s) = all().get(to).filter(|_| !self.private) { self.go_space(s.id) } return self.shell.redraw() }
            // What rolls on after a swipe is nobody's.
            if glides { return }
            self.motion.swipe(-dx / self.shell.wide(), n);
            return self.shell.redraw();
        }
        let (x, y) = self.side.far.get();
        self.side.far.set((x + dx, y + dy));
        if self.side.way.get().is_none() && !glides {
            let (x, y) = self.side.far.get();
            if x.abs().max(y.abs()) < 4.0 && !ended { return }
            self.side.way.set(Some(n > 1 && x.abs() > y.abs() * 1.2));
            if self.side.way.get() == Some(true) { self.card_away(); return self.side_wheel(x, 0.0, false, ended, false) }
        }
        if dy != 0.0 { self.card_away(); self.motion.roll(self.space.get(), -dy); self.shell.redraw() }
    }

    // ── clear ──

    /// Closes today's tabs in this space. One in which you wrote something that isn't sent stays.
    pub fn clear(&self) {
        let ids: Vec<u32> = self.here().iter().filter(|t| !t.pinned.get()).map(|t| t.id).collect();
        let (left, stay, me) = (Rc::new(Cell::new(ids.len())), Rc::new(RefCell::new(vec![])), self.me.clone());
        let done = Rc::new(Cell::new(false));
        let finish = { let (stay, ids, done) = (stay.clone(), ids.clone(), done.clone()); Rc::new(move || if !done.replace(true) && let Some(w) = me.upgrade() { let l: Vec<u32> = ids.iter().copied().filter(|i| !stay.borrow().contains(i)).collect(); w.close_many(&l) }) };
        for id in &ids {
            let v = self.tab(*id).filter(|t| t.web() && !t.asleep.get()).and_then(|t| t.view.borrow().clone());
            let (left, stay, finish, id) = (left.clone(), stay.clone(), finish.clone(), *id);
            let said = move |typed: bool| { if typed { stay.borrow_mut().push(id) } left.set(left.get() - 1); if left.get() == 0 { finish() } };
            match v { Some(v) => v.js(crate::pages::LEAVE_JS, true, move |r| said(r == Ok(serde_json::Value::Bool(true)))), None => said(false) }
        }
        // A page that hangs doesn't answer, and closes all the same.
        plat::later(0.6, move || finish());
    }
    fn close_many(&self, ids: &[u32]) {
        let tabs: Vec<Rc<Tab>> = ids.iter().filter_map(|i| self.tab(*i)).collect();
        if tabs.is_empty() { return }
        let back = tabs.iter().filter(|t| t.web()).count();
        self.remember(tabs.clone(), false);
        self.split.set(self.split.get().filter(|s| !ids.contains(s)));
        let gone = ids.contains(&self.active.get());
        for t in &tabs { self.forget_page(t); self.detach(t) }
        self.tabs.borrow_mut().retain(|t| !ids.contains(&t.id));
        sound::play(Sound::Up);
        self.media_changed();
        if gone { self.new_tab(HOME, true); } else { self.regroup(); self.place() }
        if back == 0 { return }
        const CLOSED: &str = "Closed ";
        self.unask(|a| a.title.starts_with(CLOSED));
        let title = format!("{CLOSED}{back} tab{}", if back == 1 { "" } else { "s" });
        let (me, mine) = (self.me.clone(), title.clone());
        self.ask(Ask { page: false, bar: None, title, sub: format!("{} brings them back later too.", crate::does::keys(7)), tab: None, skip: None, acts: vec![("Undo", Box::new(|w| w.reopen_closed(None))), ("OK", Box::new(|_| {}))] });
        plat::later(8.0, move || if let Some(w) = me.upgrade() { w.unask(|a| a.title == mine) });
    }

    // ── out of the way ──

    /// Whether the sidebar should stand beside the page.
    fn stands_there(&self) -> bool { self.beside() && !self.side.hidden.get() }
    /// Your tabs moved from the top to the side or back, or the introduction made room for them: the page goes along, and what comes slides in.
    /// The first time everything is simply there.
    pub fn side_settle(&self) {
        let now = self.beside();
        let was = self.side.was.replace(Some(now));
        if was == Some(now) { return }
        if was.is_none() { self.side.hidden.set(app::pref_on("side_hidden")) }
        self.side.over.set(false);
        self.side.slid.set((0.0, 0.0));
        self.motion.moved_house();
        if was.is_none() || self.shell.calm() || !self.shell.seen() {
            self.side.part.set((self.stands_there() as u8 as f64, 0.0));
            self.side.down.set((!now as u8 as f64, 0.0));
        } else {
            self.close_panels(None);
            self.end_typing();
            let me = self.me.clone();
            plat::later(0.0, move || if let Some(w) = me.upgrade() { w.side_moves() });
        }
    }
    pub fn toggle_side(&self) {
        if !self.beside() { return }
        let hide = !self.side.hidden.get();
        self.side.hidden.set(hide);
        if hide && self.shell.typing() { self.end_typing() }
        self.close_panels(None);
        self.card_away();
        // It is over the page already: from there it moves in beside it.
        if self.side.over.replace(false) { self.side.slid.set((0.0, 0.0)); if !hide { self.side.part.set((1.0, 0.0)) } }
        app::with(|a| a.store.borrow().set("side_hidden", if hide { "1" } else { "0" }).ok());
        sound::play(if hide { Sound::Tock } else { Sound::Tick });
        self.side_moves();
    }
    /// The mouse came to the edge, or something in it is needed.
    pub fn side_over(&self, on: bool) {
        if !self.beside() || !self.side.hidden.get() || self.side.over.replace(on) == on { return }
        self.shell.redraw();
        self.side_moves();
        if on { self.side_watch() }
    }
    /// It leaves when the mouse has, unless you are in the middle of something in there.
    fn side_watch(&self) {
        if self.side.watching.replace(true) { return }
        let me = self.me.clone();
        plat::later(0.25, move || if let Some(w) = me.upgrade() {
            w.side.watching.set(false);
            if !w.side.over.get() { return }
            let busy = w.shell.typing() || w.dragging() || w.motion.down.borrow().is_some() || w.motion.swiping() || [Float::Drop, Float::Player, Float::Site, Float::Vpn, Float::Kit, Float::Group, Float::Space, Float::Card].into_iter().any(|f| w.is_on(f));
            if busy || w.shell.mouse_in_side() { w.side_watch() } else { w.side_over(false) }
        });
    }
    /// How much of its width it has beside the page right now, how far it has come over it, and how much of the row at the top is there.
    pub fn side_now(&self) -> (f64, f64, f64) { (self.side.part.get().0, self.side.slid.get().0, self.side.down.get().0) }
    fn side_moves(&self) {
        if self.side.ticking.get() { return }
        let mut rest = true;
        for (q, to, spring) in [(&self.side.part, self.stands_there(), (520.0, 1.0)), (&self.side.down, !self.beside(), (520.0, 1.0)), (&self.side.slid, self.side.over.get(), if self.side.over.get() { (620.0, 0.9) } else { (700.0, 1.0) })] {
            let (to, (mut x, mut v)) = (to as u8 as f64, q.get());
            if self.shell.calm() { (x, v) = (to, 0.0) } else { ui::swing(&mut x, &mut v, to, spring, 1.0 / 60.0) }
            if (x - to).abs() < 0.003 && v.abs() < 0.05 { (x, v) = (to, 0.0) } else { rest = false }
            q.set((x, v));
        }
        self.shell.stand();
        self.place();
        if rest { return }
        self.side.ticking.set(true);
        let me = self.me.clone();
        plat::frame(1.0 / 60.0, move || if let Some(w) = me.upgrade() { w.side.ticking.set(false); w.side_moves() });
    }

    // ── the panel of a space ──

    /// Under its name: what it is called, its icon, and the profile its new tabs open in. `name`: you want to give it a name right away.
    pub fn show_space(&self, on: bool, name: bool) {
        let on = on && !self.private;
        if self.titled.replace(on) == on { return }
        if on {
            self.find_bar(false);
            self.close_panels(Some(Float::Space));
            if let Some(s) = get(self.space.get()) { self.shell.write_name(&s.name) }
        }
        self.show(Float::Space);
        if on { if name { self.shell.focus_find() } else { self.shell.take_keys() } } else { self.shell.stop_naming() }
        self.shell.redraw();
    }
    /// You typed in its name.
    pub fn space_named(&self) {
        let name: String = self.shell.finding().trim().chars().take(40).collect();
        change(self.space.get(), |s| s.name = if name.is_empty() { "Space".into() } else { name });
    }
    pub fn space_at(&self) -> R { r(8.0, self.hits.borrow().iter().find(|q| q.1 == ui::Hit::Title).map_or(ui::UNDER, |q| q.0.y + q.0.h + 4.0), ui::SPACE, ui::space_height(profile::all().len(), all().len() > 1)) }
    pub fn space_draw(&self, p: &dyn ui::Paint, over: ui::At) -> Vec<ui::Spot> {
        let Some(s) = get(self.space.get()) else { return vec![] };
        let all_of: Vec<(String, ui::Rgb, bool)> = profile::all().iter().map(|q| (q.name.clone(), ui::accent(&q.color), q.id == s.profile.unwrap_or(0))).collect();
        ui::space(p, &s.icon, &ICONS, &all_of, all().len() > 1, over)
    }
    pub fn space_press(&self, i: usize, what: &str) {
        let id = self.space.get();
        match what {
            "icon" => { change(id, |s| s.icon = ICONS[i.min(ICONS.len() - 1)].into()); sound::play(Sound::Tick) }
            "profile" => if let Some(q) = profile::all().get(i) { let to = Some(q.id).filter(|p| *p != 0); change(id, |s| s.profile = to); sound::play(Sound::Tick) },
            "delete" => {
                self.show_space(false, false);
                let n = self.tabs.borrow().iter().filter(|t| t.space.get() == id && !t.fav.get()).count();
                let (name, to) = (get(id).map(|s| s.name).unwrap_or_default(), { let l = all(); let i = l.iter().position(|s| s.id == id).unwrap_or(0); l.get(if i == 0 { 1 } else { i - 1 }).map(|s| s.name.clone()).unwrap_or_default() });
                let sub = if n == 1 { format!("Its tab moves to {to}.") } else { format!("Its {n} tabs move to {to}.") };
                self.unask(|a| a.title.starts_with("Delete “"));
                return self.ask(Ask { page: false, bar: None, title: format!("Delete “{name}”?"), sub, tab: None, skip: None, acts: vec![("Delete", Box::new(move |w| w.drop_space(id))), ("Keep", Box::new(|_| {}))] });
            }
            _ => {}
        }
        self.show(Float::Space);
    }
    /// "Move to Space" in the menu of a tab.
    pub fn space_menu(&self, t: &Tab) -> Option<Item> {
        let l = all();
        (!self.private && l.len() > 1).then(|| Item::Sub("Move to Space".into(), l.iter().map(|s| Item::pick(&s.name, &format!("space:{}:{}", t.id, s.id), !t.fav.get() && t.space.get() == s.id)).collect()))
    }
    /// The profile a new tab in this space opens in.
    pub fn space_profile(&self) -> u32 { if self.private { 0 } else { get(self.space.get()).and_then(|s| s.profile).map_or(0, |p| profile::get(p).id) } }
    pub fn touch_space(&self, t: &Tab) { t.used.set(now()); if !self.private { self.lasts.borrow_mut().insert(self.space.get(), t.id); } }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn there_is_always_a_space_and_every_icon_exists() {
        assert_eq!(read(None).len(), 1);
        assert_eq!(read(Some("nonsense".into()))[0].id, 1);
        let l = read(Some(r#"[{"id":3,"name":"Work","icon":"bag","profile":2},{"id":3,"name":"Twice","icon":"bag"},{"id":5,"name":"Old","icon":"gone"}]"#.into()));
        assert_eq!(l.iter().map(|s| (s.id, &*s.icon, s.profile)).collect::<Vec<_>>(), [(3, "bag", Some(2)), (5, "home", None)]);
        for i in ICONS { assert!(!crate::icons::get(i).is_empty(), "{i}") }
    }
}
