//! One browser window: its tabs, groups, split view, music and tools. No drawing and no web engine
//! here; those live in `plat`, once for the Mac and once for Windows.
use crate::app::{self, Item};
use crate::plat::{self, Shell, View};
use crate::store::{host_of, now, resolve, site_name};
use crate::ui::{self, BAR, Hit, R, r};
use crate::{group, pages, vault};
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};

pub const HOME: &str = "hush://newtab";

#[derive(Clone, Default, serde::Deserialize)]
#[serde(default)]
pub struct Media {
    pub playing: bool,
    pub title: String,
    pub artist: String,
    pub art: String,
    pub next: bool,
    pub prev: bool,
}

pub struct Tab {
    pub id: u32,
    pub view: RefCell<Option<View>>,
    pub url: RefCell<String>,
    pub title: RefCell<String>,
    /// What the grouping suggests, before the "needs two tabs" rule.
    pub guess: RefCell<Option<String>>,
    pub group: RefCell<Option<String>>,
    pub opener: Option<String>,
    pub used: Cell<i64>,
    pub saved: RefCell<Option<plat::Saved>>,
    pub asleep: Cell<bool>,
    pub tint: Cell<Option<ui::Rgb>>,
    pub icon: RefCell<Option<plat::Icon>>,
    pub loading: Cell<bool>,
    pub progress: Cell<f64>,
    /// A login that was just sent: site, name, password. Offered for saving once it seems to have worked.
    pub login: RefCell<Option<(String, String, String)>>,
    /// The engine says sound is coming out.
    pub noise: Cell<bool>,
    pub muted: Cell<bool>,
    pub media: RefCell<Option<Media>>,
    pub art: RefCell<Option<(String, Vec<u8>)>>,
    /// When it last started playing, to pick what "now playing" means.
    pub heard: Cell<u64>,
    pub dev: RefCell<Option<View>>,
    /// A pretend screen size, from the developer tools.
    pub device: Cell<Option<(f64, f64)>>,
}

impl Tab {
    pub fn name(&self) -> String {
        let t = self.title.borrow();
        if !t.is_empty() {
            return t.clone();
        }
        let u = self.url.borrow();
        if *u == HOME { "New tab".into() } else { site_name(&host_of(&u)) }
    }
    pub fn web(&self) -> bool { self.url.borrow().starts_with("http") }
    pub fn host(&self) -> String { host_of(&self.url.borrow()) }
    pub fn loud(&self) -> bool { self.noise.get() || self.media.borrow().as_ref().is_some_and(|m| m.playing) }
}

/// A question or message in the corner. `skip` runs if it goes away without an answer.
pub struct Ask {
    pub title: String,
    pub sub: String,
    pub acts: Vec<(&'static str, Act)>,
    pub tab: Option<u32>,
    pub skip: Option<Box<dyn FnOnce()>>,
}
pub type Act = Box<dyn FnOnce(&Rc<Win>)>;
impl Drop for Ask {
    fn drop(&mut self) {
        if let Some(s) = self.skip.take() { s() }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Grip { Split, Dev }

pub struct Win {
    pub me: Weak<Win>,
    pub shell: Shell,
    pub private: bool,
    pub tor: Cell<bool>,
    pub tabs: RefCell<Vec<Rc<Tab>>>,
    pub active: Cell<u32>,
    pub split: Cell<Option<u32>>,
    /// The active tab is the right half of the split.
    pub right: Cell<bool>,
    pub ratio: Cell<f64>,
    pub closed: RefCell<Vec<String>>,
    pub picks: RefCell<Vec<(String, String)>>,
    pub picked: Cell<Option<usize>>,
    pub locked: Cell<bool>,
    pub hits: RefCell<Vec<(R, Hit)>>,
    pub over: RefCell<Option<Hit>>,
    drag: Cell<Option<(u32, f64, bool)>>,
    asks: RefCell<Vec<Ask>>,
    /// The little player is open.
    pub player: Cell<bool>,
    /// Private windows forget permissions when they close.
    perms: RefCell<HashMap<(String, String), bool>>,
}

impl Win {
    pub fn new(shell: Shell, private: bool) -> Rc<Win> {
        Rc::new_cyclic(|me| Win {
            me: me.clone(), shell, private, tor: Cell::new(false), tabs: RefCell::default(), active: Cell::new(0), split: Cell::new(None), right: Cell::new(false), ratio: Cell::new(0.5),
            closed: RefCell::default(), picks: RefCell::default(), picked: Cell::new(None), locked: Cell::new(false), hits: RefCell::default(), over: RefCell::default(), drag: Cell::new(None),
            asks: RefCell::default(), player: Cell::new(false), perms: RefCell::default(),
        })
    }
    fn rc(&self) -> Rc<Win> { self.me.upgrade().expect("window alive") }

    // ── tabs ──

    pub fn tab(&self, id: u32) -> Option<Rc<Tab>> { self.tabs.borrow().iter().find(|t| t.id == id).cloned() }
    pub fn current(&self) -> Option<Rc<Tab>> { self.tab(self.active.get()) }
    pub fn tab_of(&self, v: &View) -> Option<Rc<Tab>> { self.tabs.borrow().iter().find(|t| t.view.borrow().as_ref().is_some_and(|x| x.same(v))).cloned() }
    pub fn dev_of(&self, v: &View) -> Option<Rc<Tab>> { self.tabs.borrow().iter().find(|t| t.dev.borrow().as_ref().is_some_and(|x| x.same(v))).cloned() }
    pub fn web(&self) -> Option<View> { self.current().and_then(|t| t.view.borrow().clone()) }

    fn insert(&self, url: &str, title: &str, near: bool) -> Rc<Tab> {
        let cur = self.current();
        let tab = Rc::new(Tab {
            id: app::next_id(), view: RefCell::default(), url: RefCell::new(url.into()), title: RefCell::new(title.into()),
            guess: RefCell::default(), group: RefCell::default(), opener: cur.as_ref().filter(|_| near).and_then(|t| t.group.borrow().clone()),
            used: Cell::new(now()), saved: RefCell::default(), asleep: Cell::new(false), tint: Cell::new(None), icon: RefCell::default(), loading: Cell::new(false), progress: Cell::new(0.0), login: RefCell::default(),
            noise: Cell::new(false), muted: Cell::new(false), media: RefCell::default(), art: RefCell::default(), heard: Cell::new(0), dev: RefCell::default(), device: Cell::new(None),
        });
        let mut tabs = self.tabs.borrow_mut();
        let at = cur.filter(|_| near).and_then(|c| tabs.iter().position(|t| t.id == c.id)).map_or(tabs.len(), |i| i + 1);
        tabs.insert(at, tab.clone());
        tab
    }

    pub fn new_tab(&self, url: &str, front: bool) -> Rc<Tab> {
        let tab = self.insert(url, "", url != HOME);
        self.wake(&tab);
        if front { self.select(tab.id) } else { self.regroup() }
        tab
    }

    /// A tab from last time. It loads only when clicked.
    pub fn restore(&self, url: &str, title: &str, group: Option<String>) -> Rc<Tab> {
        let tab = self.insert(url, title, false);
        tab.asleep.set(true);
        *tab.guess.borrow_mut() = group;
        self.known_icon(&tab);
        tab
    }

    /// A window a page opened. The page keeps its link to it, which sign-in pop-ups need.
    pub fn popup(&self, url: &str, make: impl FnOnce(&Shell) -> View) -> View {
        let t = self.insert(url, "", true);
        let v = make(&self.shell);
        *t.view.borrow_mut() = Some(v.clone());
        self.select(t.id);
        v
    }

    /// The icon saved from an earlier visit, so tabs don't flicker.
    pub fn known_icon(&self, tab: &Tab) {
        let host = tab.host();
        let data = if self.private { None } else { app::with(|a| a.store.borrow().icon(&host)) };
        *tab.icon.borrow_mut() = data.and_then(|d| plat::Icon::new(&d));
    }

    fn detach(&self, tab: &Tab) {
        let (view, dev) = (tab.view.take(), tab.dev.take());
        for v in [view, dev].into_iter().flatten() { v.close(&self.shell) }
        tab.noise.set(false);
        *tab.media.borrow_mut() = None;
    }

    fn wake(&self, tab: &Rc<Tab>) {
        tab.asleep.set(false);
        if tab.view.borrow().is_some() {
            return;
        }
        let v = self.shell.view(self.tor.get());
        *tab.view.borrow_mut() = Some(v.clone());
        if tab.muted.get() { v.set_muted(true) }
        // The engine reports the new address while these run, so nothing may stay borrowed.
        let (saved, url) = (tab.saved.take(), tab.url.borrow().clone());
        app::when_ready(&url.clone(), move || match saved {
            Some(s) => v.restore(s, &url),
            None => v.load(&url),
        });
    }

    /// The engine stopped under every page here. Open ones load again now, the rest when you go to them.
    #[cfg(windows)]
    pub fn reopen(&self) {
        for t in self.tabs.borrow().clone() { self.detach(&t); t.asleep.set(true) }
        if let Some(t) = self.split.get().and_then(|s| self.tab(s)) { self.wake(&t) }
        self.select(self.active.get());
    }

    /// Frees the page but remembers its history and scroll position.
    pub fn sleep_old(&self, minutes: i64) {
        let before = now() - minutes * 60;
        let all = self.tabs.borrow().clone();
        let rested = move |me: &Win, t: &Tab| t.id != me.active.get() && Some(t.id) != me.split.get() && t.used.get() <= before && !t.loading.get() && !t.loud() && t.dev.borrow().is_none();
        for tab in all {
            let Some(v) = tab.view.borrow().clone() else { continue };
            if tab.asleep.get() || !rested(self, &tab) || v.recording() { continue }
            let (me, id) = (self.me.clone(), tab.id);
            v.clone().js(pages::IDLE_JS, true, move |r| {
                let Some((me, tab)) = me.upgrade().and_then(|m| m.tab(id).map(|t| (m, t))) else { return };
                if r == Ok(Value::Bool(true)) && rested(&me, &tab) {
                    tab.asleep.set(true);
                    if let Some(s) = v.rest() {
                        *tab.saved.borrow_mut() = Some(s);
                        me.detach(&tab);
                    }
                    me.shell.redraw();
                }
            });
        }
    }

    pub fn select(&self, id: u32) {
        let Some(tab) = self.tab(id) else { return };
        if let Some(old) = self.current() { old.used.set(now()) }
        if self.split.get() == Some(id) {
            self.split.set(Some(self.active.get()).filter(|a| *a != id));
            self.right.set(!self.right.get());
        }
        tab.used.set(now());
        self.active.set(id);
        self.wake(&tab);
        self.regroup();
        self.place();
        self.shell.find_bar(false);
        self.end_picks();
        self.shell.stop_typing();
        self.show_address();
        self.show_ask();
        if *tab.url.borrow() == HOME { self.shell.focus_address("") } else if let Some(v) = self.web() { v.focus() }
    }

    pub fn close_tab(&self, id: u32) {
        let order = self.order();
        let Some(tab) = self.tab(id) else { return };
        if !self.private && tab.web() {
            self.closed.borrow_mut().push(tab.url.borrow().clone());
        }
        let was_split = self.split.get();
        if was_split == Some(id) { self.split.set(None) }
        self.detach(&tab);
        self.tabs.borrow_mut().retain(|t| t.id != id);
        let gone: Vec<Ask> = { let mut a = self.asks.borrow_mut(); let (g, k) = a.drain(..).partition(|x| x.tab == Some(id)); *a = k; g };
        drop(gone);
        self.media_changed();
        if self.tabs.borrow().is_empty() {
            return self.shell.close();
        }
        if self.active.get() == id {
            let i = order.iter().position(|t| t.id == id).unwrap_or(0);
            if let Some(n) = self.split.take().or_else(|| order.get(i + 1).or(i.checked_sub(1).and_then(|i| order.get(i))).map(|t| t.id)) {
                self.select(n);
            }
        } else {
            self.regroup();
            self.place();
        }
    }

    pub fn close_all(&self) {
        self.asks.take();
        for t in self.tabs.take() { self.detach(&t) }
    }

    /// Left-to-right order in the bar: each group sits together where its first tab is.
    pub fn order(&self) -> Vec<Rc<Tab>> {
        let tabs = self.tabs.borrow();
        let mut out: Vec<Rc<Tab>> = Vec::with_capacity(tabs.len());
        for t in tabs.iter() {
            if out.iter().any(|o| o.id == t.id) { continue }
            match &*t.group.borrow() {
                Some(g) => out.extend(tabs.iter().filter(|x| x.group.borrow().as_ref() == Some(g)).cloned()),
                None => out.push(t.clone()),
            }
        }
        out
    }

    pub fn step(&self, by: isize) {
        let o = self.order();
        if let Some(i) = o.iter().position(|t| t.id == self.active.get()) {
            self.select(o[(i as isize + by).rem_euclid(o.len() as isize) as usize].id);
        }
    }

    pub fn move_tab(&self, id: u32, before: Option<u32>) {
        let mut tabs = self.tabs.borrow_mut();
        let Some(i) = tabs.iter().position(|t| t.id == id) else { return };
        let t = tabs.remove(i);
        let at = before.and_then(|b| tabs.iter().position(|t| t.id == b)).unwrap_or(tabs.len());
        tabs.insert(at, t);
        drop(tabs);
        self.shell.redraw();
    }

    // ── groups ──

    pub fn guess(&self, tab: &Tab) {
        let (url, title) = (tab.url.borrow().clone(), tab.title.borrow().clone());
        if !url.starts_with("http") {
            *tab.guess.borrow_mut() = None;
            return;
        }
        let host = host_of(&url);
        let learned = if self.private { None } else { app::with(|a| a.store.borrow().learned(&host)) };
        *tab.guess.borrow_mut() = group::classify(&group::Hint { host: &host, title: &title, url: &url, opener: tab.opener.as_deref(), learned });
    }

    pub fn regroup(&self) {
        let tabs = self.tabs.borrow().clone();
        let on = app::pref_on("groups");
        let input: Vec<_> = tabs.iter().map(|t| (t.guess.borrow().clone().filter(|_| on), if t.web() { t.host() } else { String::new() })).collect();
        for (t, g) in tabs.iter().zip(group::arrange(&input)) {
            *t.group.borrow_mut() = g;
        }
        self.shell.redraw();
        app::save_soon();
    }

    /// Moving a tab by hand also teaches Hush where that site belongs.
    pub fn teach(&self, id: u32, name: &str) {
        let Some(tab) = self.tab(id) else { return };
        let host = tab.host();
        if !self.private && !host.is_empty() {
            app::with(|a| a.store.borrow().learn(&host, name).ok());
        }
        for t in self.tabs.borrow().iter().filter(|t| t.host() == host) {
            *t.guess.borrow_mut() = Some(name.into());
        }
        self.regroup();
    }

    // ── layout ──

    /// Puts every page where it belongs. Coordinates start at the top left, under the bar.
    pub fn place(&self) {
        const GAP: f64 = 6.0;
        let (w, full) = self.shell.stage();
        let active = self.current();
        let split = self.split.get().and_then(|id| self.tab(id));
        if let Some(t) = &split { self.wake(t) }
        let dev = active.as_ref().and_then(|t| t.dev.borrow().clone());
        let bottom = app::pref("dock") != "right";
        let mut area = r(0.0, 0.0, w, full);
        let mut tools = None;
        if dev.is_some() {
            let n = app::pref(if bottom { "dock_size" } else { "dock_width" }).parse::<f64>().unwrap_or(400.0);
            if bottom {
                let n = n.clamp(160.0, (full - 120.0).max(160.0));
                area.h = full - n - plat::SEAM;
                tools = Some(r(0.0, full - n, w, n));
            } else {
                let n = n.clamp(320.0, (w - 280.0).max(320.0));
                area.w = w - n - plat::SEAM;
                tools = Some(r(w - n, 0.0, n, full));
            }
        }
        let left = (area.w - GAP * 3.0) * self.ratio.get();
        let half = |right: bool| if right { r(GAP * 2.0 + left, GAP, area.w - GAP * 3.0 - left, area.h - GAP * 2.0) } else { r(GAP, GAP, left, area.h - GAP * 2.0) };
        let all = self.tabs.borrow().clone();
        for t in &all {
            let at = if t.id == self.active.get() { Some(if split.is_some() { (half(self.right.get()), true, true) } else { (area, false, false) }) }
                else if split.as_ref().is_some_and(|x| x.id == t.id) { Some((half(!self.right.get()), true, false)) }
                else { None };
            let at = at.map(|(a, round, on)| match t.device.get() {
                Some((dw, dh)) => { let (dw, dh) = (dw.min(a.w), dh.min(a.h)); (r(a.x + (a.w - dw) / 2.0, a.y + (a.h - dh) / 2.0, dw, dh), round, on) }
                None => (a, round, on),
            });
            if let Some(v) = t.view.borrow().clone() { v.place(&self.shell, at) }
            if let Some(d) = t.dev.borrow().clone() { d.place(&self.shell, tools.filter(|_| t.id == self.active.get()).map(|t| (t, false, false))) }
        }
        self.shell.grip(Grip::Split, split.is_some().then(|| r(GAP + left - 2.0, GAP, GAP + 4.0, area.h - GAP * 2.0)));
        self.shell.grip(Grip::Dev, tools.map(|t| if bottom { r(0.0, t.y - plat::SEAM.max(3.0), w, 7.0) } else { r(t.x - plat::SEAM.max(3.0), 0.0, 7.0, full) }));
        self.shell.redraw();
    }

    /// A divider was dragged to this point under the bar.
    pub fn dragged_grip(&self, g: Grip, x: f64, y: f64) {
        let (w, h) = self.shell.stage();
        match g {
            Grip::Split => self.ratio.set((x / w).clamp(0.2, 0.8)),
            Grip::Dev => {
                let (k, n) = if app::pref("dock") != "right" { ("dock_size", h - y) } else { ("dock_width", w - x) };
                app::with(|a| a.store.borrow().set(k, &format!("{:.0}", n.max(160.0))).ok());
            }
        }
        self.place();
    }

    pub fn toggle_split(&self) {
        if self.split.take().is_none() {
            let o = self.order();
            let i = o.iter().position(|t| t.id == self.active.get()).unwrap_or(0);
            let other = o.get(i + 1).or(i.checked_sub(1).and_then(|i| o.get(i))).map(|t| t.id);
            let other = other.unwrap_or_else(|| self.new_tab(HOME, false).id);
            self.split.set(Some(other));
            self.right.set(false);
            self.ratio.set(0.5);
        }
        self.place();
    }

    pub fn split_with(&self, id: u32, on_left: bool) {
        let cur = self.active.get();
        let other = if id == cur { self.order().into_iter().map(|t| t.id).find(|t| *t != id) } else { Some(cur) };
        let Some(other) = other else { return };
        let (a, b) = if on_left { (id, other) } else { (other, id) };
        self.split.set(None);
        self.ratio.set(0.5);
        self.select(a);
        self.split.set(Some(b));
        self.right.set(false);
        self.place();
    }

    /// Clicking the other half of a split makes it the active one.
    pub fn page_clicked(&self, v: &View) {
        if let Some(t) = self.tab_of(v).filter(|t| Some(t.id) == self.split.get()) { self.select(t.id) }
        self.close_player();
    }

    // ── the bar ──

    pub fn look(&self) -> ui::BarLook {
        let t = self.current();
        let url = t.as_ref().map(|t| t.url.borrow().clone()).unwrap_or_default();
        let web = url.starts_with("http");
        let v = self.web();
        let tabs = self.order().iter().map(|t| ui::TabLook {
            id: t.id, name: t.name(), group: t.group.borrow().clone(), icon: t.icon.borrow().clone(), color: t.tint.get().unwrap_or((0.24, 0.26, 0.30)),
            home: t.url.borrow().starts_with("hush:"), asleep: t.asleep.get(), loud: t.loud(), muted: t.muted.get(),
        }).collect();
        let host = host_of(&url);
        let (starred, open_shield, tint) = app::with(|a| { let s = a.store.borrow(); (!self.private && s.is_bookmarked(&url), s.is_open(&host) || !s.on("shield"), s.on("tint")) });
        let (start, caption, zoomed, glass) = self.shell.frame();
        ui::BarLook {
            tabs, active: self.active.get(), half: self.split.get(), private: self.private, accent: app::accent(), tint: t.as_ref().and_then(|t| t.tint.get()).filter(|_| tint), glass, start, caption, zoomed,
            back: v.as_ref().is_some_and(|v| v.can_back()), forward: v.as_ref().is_some_and(|v| v.can_forward()), loading: t.as_ref().is_some_and(|t| t.loading.get()), progress: t.as_ref().map_or(0.0, |t| t.progress.get()),
            web, insecure: url.starts_with("http:") && !matches!(host.as_str(), "localhost" | "127.0.0.1"), starred, open_shield,
            login: web && !self.private && vault::origin(&url).is_some_and(|o| !vault::accounts(&o).is_empty()),
            typing: self.shell.typing(), tor: self.tor.get().then(|| crate::tor::state() == crate::tor::ON),
            music: app::now_playing(self.private).map(|(_, t)| t.loud() && !t.muted.get()), download: app::download_look(),
        }
    }

    pub fn paint(&self, p: &dyn ui::Paint, width: f64) {
        let look = self.look();
        let hits = ui::bar(p, &look, width, self.over.borrow().as_ref());
        *self.hits.borrow_mut() = hits;
    }
    pub fn hit(&self, x: f64, y: f64) -> Option<Hit> {
        self.hits.borrow().iter().rev().find(|(r, _)| r.has(x, y)).map(|(_, h)| h.clone())
    }
    pub fn hover(&self, at: Option<(f64, f64)>) {
        let h = at.and_then(|(x, y)| self.hit(x, y));
        if *self.over.borrow() != h {
            self.shell.tip(h.as_ref().and_then(|h| self.tip(h)));
            *self.over.borrow_mut() = h;
            self.shell.redraw();
        }
    }
    fn tip(&self, h: &Hit) -> Option<String> {
        let t = self.current();
        Some(match h {
            Hit::Tab(id) => self.tab(*id)?.name(),
            Hit::Sound(id) => if self.tab(*id)?.muted.get() { "Unmute tab" } else { "Mute tab" }.into(),
            Hit::Close(_) => "Close tab".into(), Hit::New => "New tab".into(), Hit::Group(g) => g.clone(), Hit::Back => "Back".into(), Hit::Forward => "Forward".into(),
            Hit::Reload => if t?.loading.get() { "Stop" } else { "Reload" }.into(), Hit::Star => "Bookmark".into(), Hit::Split => "Split view".into(), Hit::Shield => "Blocking on this site".into(),
            Hit::Login => "Fill in saved login".into(), Hit::Music => "Now playing".into(), Hit::Downloads => "Downloads".into(), Hit::Menu => "Menu".into(),
            _ => return None,
        })
    }

    /// True when the press landed on empty bar, which moves the window.
    pub fn press(&self, x: f64, y: f64) -> bool {
        self.drag.set(None);
        let h = self.hit(x, y);
        if h != Some(Hit::Music) { self.close_player() }
        match h {
            Some(Hit::Tab(id)) => {
                self.drag.set(Some((id, x, false)));
                self.select(id);
            }
            Some(Hit::Address) => self.focus_address(),
            None => return true,
            _ => {}
        }
        false
    }

    pub fn pull(&self, x: f64, y: f64) {
        let Some((id, from, moved)) = self.drag.get() else { return };
        if !moved && (x - from).abs() < 6.0 && y < BAR { return }
        self.drag.set(Some((id, from, true)));
        let down = y > BAR + 20.0;
        self.shell.carrying(down);
        if down { return }
        let slots: Vec<(R, u32)> = self.hits.borrow().iter().filter_map(|(r, h)| if let Hit::Tab(t) = h { Some((*r, *t)) } else { None }).collect();
        let mid = |r: &R| r.x + r.w / 2.0;
        let (Some(i), Some(j)) = (slots.iter().position(|s| s.1 == id), slots.iter().position(|(r, _)| x >= r.x && x < r.x + r.w)) else { return };
        if (j > i && x > mid(&slots[j].0)) || (j < i && x < mid(&slots[j].0)) {
            self.move_tab(id, if j > i { slots.get(j + 1).map(|s| s.1) } else { Some(slots[j].1) });
            self.shell.draw_now();
        }
    }

    pub fn release(&self, x: f64, y: f64) {
        if let Some((id, _, true)) = self.drag.take() {
            self.shell.carrying(false);
            if y > BAR + 20.0 { self.split_with(id, x < self.shell.stage().0 / 2.0) }
            return app::save_soon();
        }
        let v = self.web();
        let Some(h) = self.hit(x, y) else { return };
        match h {
            Hit::Close(id) => self.close_tab(id),
            Hit::Sound(id) => self.mute(id),
            Hit::New => drop(self.new_tab(HOME, true)),
            Hit::Group(g) => {
                // The most recently used tab in the group.
                if let Some(t) = self.order().into_iter().filter(|t| t.group.borrow().as_ref() == Some(&g)).max_by_key(|t| t.used.get()) { self.select(t.id) }
            }
            Hit::Back => if let Some(v) = v { v.back() },
            Hit::Forward => if let Some(v) = v { v.forward() },
            Hit::Reload => if let Some(v) = v { if self.current().is_some_and(|t| t.loading.get()) { v.stop() } else { v.reload() } },
            Hit::Star => app::bookmark(self),
            Hit::Split => self.toggle_split(),
            Hit::Shield => self.shield_menu(),
            Hit::Login => self.logins(),
            Hit::Music => { self.player.set(!self.player.get()); self.shell.player(self.player.get()) }
            Hit::Downloads => { app::downloads_seen(); self.page("downloads") }
            Hit::Menu => self.shell.menu(&self.main_menu(), Some((self.shell.stage().0 - 12.0, BAR - 4.0))),
            Hit::Minimize => self.shell.minimize(),
            Hit::Maximize => self.shell.zoom(),
            Hit::Exit => self.shell.close(),
            _ => {}
        }
    }

    pub fn middle(&self, x: f64, y: f64) {
        if let Some(Hit::Tab(id) | Hit::Close(id) | Hit::Sound(id)) = self.hit(x, y) { self.close_tab(id) }
    }

    fn main_menu(&self) -> Vec<Item> {
        let c = |t: &str, tag: i32| Item::act(t, &format!("run:{tag}"));
        vec![c("New Tab", 1), c("New Window", 2), c("New Private Window", 3), Item::Line, c("History", 22), c("Bookmarks", 31), c("Downloads", 23), Item::Line,
            c("Find on Page", 11), c("Zoom In", 14), c("Zoom Out", 15), c("Print", 8), Item::Line, c("Developer Tools", 70), c("Settings", 60)]
    }

    fn shield_menu(&self) {
        let Some(host) = self.current().map(|t| t.host()) else { return };
        let (open, all) = app::with(|a| (a.store.borrow().is_open(&host), a.store.borrow().on("shield")));
        let head = |t: String| Item::Act { title: t, cmd: String::new(), on: false, check: false };
        self.shell.menu(&if !all { vec![head("Blocking is off everywhere".into()), Item::act("Open Settings", "run:60")] }
            else { vec![head(format!("Ads and trackers are {} on {host}", if open { "allowed" } else { "blocked" })), Item::act(if open { "Block Them Again" } else { "Site Looks Broken? Allow Here" }, "shield:0")] }, None);
    }

    /// One saved login fills straight away; several show a list.
    pub fn logins(&self) {
        let names = self.current().filter(|_| !self.private).and_then(|t| vault::origin(&t.url.borrow())).map(|o| vault::accounts(&o)).unwrap_or_default();
        match &names[..] {
            [] => {}
            [one] => self.fill(one),
            all => self.shell.menu(&all.iter().map(|n| Item::act(if n.is_empty() { "No username" } else { n }, &format!("fill:0:{n}"))).collect::<Vec<_>>(), Some((self.shell.stage().0 - 220.0, BAR - 4.0))),
        }
    }

    /// Only ever called by a click or a menu choice.
    fn fill(&self, user: &str) {
        let (Some(v), Some(t)) = (self.web(), self.current()) else { return };
        let Some(origin) = vault::origin(&t.url.borrow()) else { return };
        if let Some(pass) = plat::secret(&origin, user) {
            v.run(&vault::fill_js(&origin, user, &pass), true);
        }
    }

    pub fn context(&self, x: f64, y: f64) {
        let Some(Hit::Tab(id) | Hit::Close(id) | Hit::Sound(id)) = self.hit(x, y) else { return };
        let Some(t) = self.tab(id) else { return };
        let act = |t: &str, c: &str| Item::act(t, &format!("{c}:{id}"));
        let mut names: Vec<String> = self.order().iter().filter_map(|t| t.group.borrow().clone()).collect();
        names.extend(["Music", "Code", "School", "AI", "Social", "Watch", "Games", "Shopping", "Money"].map(String::from));
        let mut seen: Vec<String> = vec![];
        names.retain(|n| { let new = !seen.contains(n); seen.push(n.clone()); new });
        let sub = names.iter().map(|n| Item::act(n, &format!("group:{id}:{n}"))).collect();
        let mut items = vec![act(if t.muted.get() { "Unmute Tab" } else { "Mute Tab" }, "mute"), act("Mute All Other Tabs", "hushothers"), Item::Line, act("Open Side by Side", "split"), act("Duplicate", "copy")];
        if t.web() { items.push(Item::Sub("Move This Site to Group".into(), sub)) }
        items.extend([Item::Line, act("Close Tab", "close"), act("Close Other Tabs", "others")]);
        self.shell.menu(&items, None);
    }

    /// A menu choice: "what:tab:more".
    pub fn chose(&self, cmd: &str) {
        let mut p = cmd.splitn(3, ':');
        let (Some(what), Some(id)) = (p.next(), p.next().and_then(|i| i.parse::<u32>().ok())) else { return };
        let more = p.next().unwrap_or("");
        match what {
            "run" => app::command(id as i32, Some(self.rc())),
            "split" => self.split_with(id, false),
            "shield" => app::toggle_shield(self),
            "fill" => self.fill(more),
            "mute" => self.mute(id),
            "hushothers" => for t in self.order() { if t.id != id && !t.muted.get() { self.mute(t.id) } },
            "copy" => if let Some(t) = self.tab(id) { let u = t.url.borrow().clone(); self.new_tab(&u, true); },
            "group" => self.teach(id, more),
            "close" => self.close_tab(id),
            "others" => {
                self.select(id);
                for t in self.order().iter().filter(|t| t.id != id) { self.close_tab(t.id) }
            }
            _ => {}
        }
    }

    pub fn page(&self, name: &str) {
        // A private window has no settings or lists of its own.
        if self.private { let w = app::normal(); w.page(name); return w.shell.front() }
        let url = format!("hush://{name}");
        // Settings and lists open once; asking again goes to the open one, freshly loaded.
        let old = self.tabs.borrow().iter().find(|t| t.url.borrow().split('#').next() == Some(&*url)).cloned();
        match old {
            Some(t) => { self.select(t.id); if let Some(v) = t.view.borrow().clone() { v.reload() } }
            None if self.current().is_some_and(|t| *t.url.borrow() == HOME) => self.go(&url),
            None => drop(self.new_tab(&url, true)),
        }
    }

    // ── address bar ──

    pub fn show_address(&self) {
        if self.shell.typing() { return }
        let url = self.current().map(|t| t.url.borrow().clone()).unwrap_or_default();
        self.shell.set_address(&if url == HOME { String::new() } else if url.starts_with("http") { host_of(&url) } else { url.strip_prefix("hush://").map(|n| { let mut c = n.split(['#', '?']).next().unwrap_or("").chars(); c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect()) }).unwrap_or(url) });
        self.shell.redraw();
    }
    pub fn focus_address(&self) {
        let url = self.current().map(|t| t.url.borrow().clone()).unwrap_or_default();
        self.shell.focus_address(if url == HOME { "" } else { &url });
    }

    pub fn typed(&self) {
        let t = self.shell.address();
        self.picked.set(None);
        let mut picks = vec![];
        if t.trim().len() > 1 {
            // Open tabs first, so you jump back to one instead of opening it twice.
            let low = t.to_lowercase();
            picks.extend(self.tabs.borrow().iter().filter(|x| x.id != self.active.get() && x.web() && (x.name().to_lowercase().contains(&low) || x.host().starts_with(&low))).take(2).map(|x| (format!("tab:{}", x.id), x.name())));
            if !self.private {
                picks.extend(app::with(|a| a.store.borrow().suggest(t.trim(), 6)).unwrap_or_default().into_iter().map(|p| (p.url, p.title)));
            }
            // Anything that isn't an address becomes a search, whatever the engine.
            if resolve(&t, "Google") != resolve(&t, "Bing") {
                picks.push((resolve(&t, &self.engine()), format!("Search {} for “{}”", self.engine(), t.trim())));
            }
        }
        *self.picks.borrow_mut() = picks;
        self.shell.show_picks();
    }
    /// Google turns most Tor visitors away, so those windows search with DuckDuckGo.
    pub fn engine(&self) -> String {
        if self.tor.get() { "DuckDuckGo".into() } else { app::pref("engine") }
    }
    pub fn pick_rows(&self) -> Vec<(String, String, &'static str)> {
        self.picks.borrow().iter().map(|(u, t)| {
            if u.starts_with("tab:") { (t.clone(), "Open tab".into(), "go") } else if t.starts_with("Search ") && t.ends_with('”') { (t.clone(), String::new(), "search") }
            else { (if t.is_empty() { u.clone() } else { t.clone() }, host_of(u), "clock") }
        }).collect()
    }
    pub fn pick_step(&self, by: isize) {
        let n = self.picks.borrow().len() as isize;
        if n > 0 {
            let i = self.picked.get().map_or(if by > 0 { 0 } else { n - 1 }, |i| (i as isize + by).rem_euclid(n));
            self.picked.set(Some(i as usize));
            self.shell.show_picks();
        }
    }
    pub fn end_picks(&self) {
        self.picks.borrow_mut().clear();
        self.picked.set(None);
        self.shell.show_picks();
    }
    pub fn submit(&self) {
        let target = match self.picked.get().and_then(|i| self.picks.borrow().get(i).cloned()) {
            Some((u, _)) => u,
            None => {
                let t = self.shell.address();
                if t.trim().is_empty() { return }
                resolve(&t, &self.engine())
            }
        };
        self.end_typing();
        match target.strip_prefix("tab:").and_then(|i| i.parse().ok()) {
            Some(id) => self.select(id),
            None => self.go(&target),
        }
    }
    pub fn end_typing(&self) {
        self.end_picks();
        self.shell.stop_typing();
        if let Some(v) = self.web() { v.focus() }
        self.show_address();
    }

    pub fn go(&self, url: &str) {
        let Some(t) = self.current() else { return };
        self.wake(&t);
        *t.url.borrow_mut() = url.into();
        if let Some(v) = self.web() {
            let u = url.to_string();
            app::when_ready(url, move || v.load(&u));
        }
        self.show_address();
    }

    // ── what the engine reports ──

    pub fn on_title(&self, v: &View, title: String) {
        let Some(t) = self.tab_of(v) else { return };
        *t.title.borrow_mut() = title.clone();
        let u = t.url.borrow().clone();
        if !self.private && !title.is_empty() && u.starts_with("http") {
            app::with(|a| a.store.borrow().retitle(&u, &title).ok());
        }
        self.shell.redraw();
    }
    pub fn on_url(&self, v: &View, url: String) {
        let Some(t) = self.tab_of(v).filter(|_| url != "about:blank" && !url.is_empty()) else { return };
        let host = host_of(&url);
        if host != t.host() {
            let z = app::with(|a| a.store.borrow().get(&format!("zoom:{host}"))).and_then(|z| z.parse().ok()).unwrap_or(1.0);
            if (v.zoom() - z).abs() > 0.01 { v.set_zoom(z) }
        }
        *t.url.borrow_mut() = url;
        if t.id == self.active.get() { self.show_address() }
        self.shell.redraw();
    }
    pub fn on_loading(&self, v: &View, on: bool, progress: f64) {
        if let Some(t) = self.tab_of(v) {
            t.loading.set(on);
            t.progress.set(progress);
            self.shell.redraw();
        }
    }
    pub fn on_tint(&self, v: &View, c: Option<ui::Rgb>) {
        if let Some(t) = self.tab_of(v) { t.tint.set(c); self.shell.redraw() }
    }
    pub fn on_commit(&self, v: &View) {
        let Some(t) = self.tab_of(v) else { return };
        self.known_icon(&t);
        *t.media.borrow_mut() = None;
        if let Some(d) = t.dev.borrow().clone() { d.run("recv({k:'reset'})", false) }
        self.media_changed();
    }
    pub fn on_finish(&self, v: &View) {
        let Some(t) = self.tab_of(v) else { return };
        if t.web() && !self.private {
            let (url, title) = (t.url.borrow().clone(), t.name());
            app::with(|a| a.store.borrow().visit(&url, &title).ok());
            if t.icon.borrow().is_none() { self.fetch_icon(v, t.id) }
        }
        self.check_login(t.id);
        self.guess(&t);
        self.regroup();
        // Single-page sites set the title late; look once more.
        let (me, id) = (self.me.clone(), t.id);
        plat::later(2.0, move || if let Some((w, t)) = me.upgrade().and_then(|w| w.tab(id).map(|t| (w, t))) {
            w.guess(&t);
            w.regroup();
        });
    }
    pub fn on_noise(&self, v: &View, on: bool) {
        if let Some(t) = self.tab_of(v).filter(|t| t.noise.replace(on) != on) {
            if on { t.heard.set(app::tick()) }
            self.media_changed();
        }
    }

    /// Normal windows only: a private window makes no requests outside its own data store.
    fn fetch_icon(&self, v: &View, id: u32) {
        let me = self.me.clone();
        v.js(pages::ICON_JS, true, move |r| {
            let Some(u) = r.ok().and_then(|u| u.as_str().map(String::from)).filter(|u| u.starts_with("https:")) else { return };
            plat::fetch(&u, move |d| {
                let (Some((w, t)), Some(d)) = (me.upgrade().and_then(|w| w.tab(id).map(|t| (w, t))), d) else { return };
                let icon = plat::Icon::new(&d);
                if icon.is_some() && d.len() < 150_000 {
                    app::with(|a| a.store.borrow().set_icon(&t.host(), &d).ok());
                }
                *t.icon.borrow_mut() = icon;
                w.shell.redraw();
            });
        });
    }

    /// `own`: from Hush's own page. `host`: the site that sent it, for everything else.
    pub fn on_message(&self, v: &View, own: bool, main: bool, host: &str, channel: &str, a: &str, x: &str) {
        match channel {
            "hush" if own && main => match self.dev_of(v) {
                Some(t) => self.dev_message(&t, a, x),
                None => app::page_action(&self.rc(), v, a, x),
            },
            // Comes from the website, so it has to be plain data before it may enter the tools' own page.
            "hushdev" => if let (Some(d), Ok(j)) = (self.tab_of(v).and_then(|t| t.dev.borrow().clone()), serde_json::from_str::<Value>(x)) { d.run(&format!("recv({})", j.to_string().replace('<', "\\u003c")), false) },
            "hushwatch" => match a {
                "failed" if !self.private => app::count(x),
                "login" if main => self.login(v, x),
                "media" => self.media_message(v, x),
                "askperm" if main => {
                    let (me, v) = (self.me.clone(), v.clone());
                    self.permission(self.tab_of(&v).map(|t| t.id), host, "notifications", Box::new(move |yes| {
                        if me.upgrade().is_some() { v.run(&format!("__hush.perm({yes})"), true) }
                    }));
                }
                "notify" if main && self.may(host, "notifications") == Some(true) => {
                    let (Some(t), Ok(n)) = (self.tab_of(v), serde_json::from_str::<Value>(x)) else { return };
                    let g = |k: &str| n[k].as_str().unwrap_or("").chars().take(400).collect::<String>();
                    plat::notify(&g("title"), &g("body"), host, t.id, &g("id"));
                }
                _ => {}
            },
            _ => {}
        }
    }

    // ── questions in the corner ──

    pub fn ask(&self, a: Ask) {
        self.asks.borrow_mut().push(a);
        self.show_ask();
    }
    fn now_asking(&self) -> Option<usize> {
        self.asks.borrow().iter().position(|a| a.tab.is_none_or(|t| t == self.active.get()))
    }
    pub fn show_ask(&self) { self.shell.note(self.now_asking().is_some()) }
    pub fn asking<T>(&self, f: impl FnOnce(&Ask) -> T) -> Option<T> {
        let i = self.now_asking()?;
        self.asks.borrow().get(i).map(f)
    }
    pub fn answer(&self, button: usize) {
        let Some(i) = self.now_asking() else { return };
        let mut a = self.asks.borrow_mut().remove(i);
        let act = (button < a.acts.len()).then(|| a.acts.swap_remove(button).1);
        if act.is_some() { a.skip = None }
        // Dropping the rest also forgets a password that wasn't saved.
        drop(a);
        self.show_ask();
        if let Some(f) = act { f(&self.rc()) }
    }

    fn may(&self, host: &str, kind: &str) -> Option<bool> {
        if self.private { self.perms.borrow().get(&(host.into(), kind.into())).copied() } else { app::with(|a| a.store.borrow().allowed(host, kind)) }
    }
    /// Asks once per site; the answer is remembered. `done` is always called.
    pub fn permission(&self, tab: Option<u32>, host: &str, kind: &'static str, done: Box<dyn FnOnce(bool)>) {
        if host.is_empty() || (kind == "notifications" && !app::pref_on("notify")) { return done(false) }
        if let Some(y) = self.may(host, kind) { return done(y) }
        let done = Rc::new(Cell::new(Some(done)));
        let act = |yes: bool| -> Act {
            let (done, host) = (done.clone(), host.to_string());
            Box::new(move |w: &Rc<Win>| {
                if w.private { w.perms.borrow_mut().insert((host.clone(), kind.into()), yes); } else {
                    app::with(|a| a.store.borrow().allow(&host, kind, Some(yes)).ok());
                    if kind == "notifications" { app::scripts_changed() }
                }
                if let Some(d) = done.take() { d(yes) }
            })
        };
        let (allow, block, skip) = (act(true), act(false), done.clone());
        self.ask(Ask {
            title: match kind { "notifications" => format!("Let {host} send you notifications?"), _ => format!("Let {host} use your {kind}?") },
            sub: "You can change this in Settings.".into(), acts: vec![("Allow", allow), ("Don't allow", block)], tab, skip: Some(Box::new(move || if let Some(d) = skip.take() { d(false) })),
        });
    }

    /// A form with a password was sent. Asks to save it once the password box is gone.
    fn login(&self, v: &View, x: &str) {
        let (Some(t), Ok([user, pass])) = (self.tab_of(v), serde_json::from_str::<[String; 2]>(x)) else { return };
        let Some(origin) = vault::origin(&v.url()) else { return };
        if self.private || pass.is_empty() || app::with(|a| !a.store.borrow().on("save_logins") || a.store.borrow().is_never(&origin)) { return }
        *t.login.borrow_mut() = Some((origin, user, pass));
        let (me, id) = (self.me.clone(), t.id);
        plat::later(2.5, move || if let Some(w) = me.upgrade() { w.check_login(id) });
    }
    fn check_login(&self, id: u32) {
        let Some(t) = self.tab(id).filter(|t| t.login.borrow().is_some()) else { return };
        let Some(v) = t.view.borrow().clone() else { return };
        let me = self.me.clone();
        v.js(vault::STILL_JS, true, move |r| {
            let Some((w, t)) = me.upgrade().and_then(|w| w.tab(id).map(|t| (w, t))).filter(|_| r == Ok(Value::Bool(false))) else { return };
            let Some((origin, user, pass)) = t.login.take() else { return };
            let old = plat::secret(&origin, &user);
            if old.as_deref() == Some(&pass) { return }
            let o = origin.clone();
            w.ask(Ask {
                title: format!("{} for {}?", if old.is_some() { "Update the password" } else { "Save your login" }, host_of(&origin)),
                sub: if user.is_empty() { format!("Kept in {}", plat::VAULT) } else { user.clone() },
                acts: vec![("Save", Box::new(move |w| {
                    if let Err(e) = vault::save(&origin, &user, &pass) { w.shell.tell("The login wasn't saved", &e) }
                    w.shell.redraw();
                })), ("Not now", Box::new(|_| {})), ("Never here", Box::new(move |_| { app::with(|a| a.store.borrow().never_save(&o).ok()); }))],
                tab: None, skip: None,
            });
        });
    }

    // ── music ──

    pub fn mute(&self, id: u32) {
        let Some(t) = self.tab(id) else { return };
        t.muted.set(!t.muted.get());
        if let Some(v) = t.view.borrow().clone() { v.set_muted(t.muted.get()) }
        self.media_changed();
    }
    fn media_message(&self, v: &View, x: &str) {
        let Some(t) = self.tab_of(v) else { return };
        let mut new: Option<Media> = serde_json::from_str(x).ok();
        if let Some(m) = &mut new {
            for s in [&mut m.title, &mut m.artist] { *s = s.chars().take(140).collect() }
            if m.playing && !t.media.borrow().as_ref().is_some_and(|o| o.playing) { t.heard.set(app::tick()) }
            let same = t.art.borrow().as_ref().is_some_and(|a| a.0 == m.art);
            if !same {
                *t.art.borrow_mut() = None;
                if !self.private && m.art.starts_with("https:") {
                    let (me, id, url) = (self.me.clone(), t.id, m.art.clone());
                    plat::fetch(&m.art, move |d| if let (Some((w, t)), Some(d)) = (me.upgrade().and_then(|w| w.tab(id).map(|t| (w, t))), d.filter(|d| d.len() < 600_000)) {
                        *t.art.borrow_mut() = Some((url, d));
                        w.media_changed();
                    });
                }
            }
        }
        *t.media.borrow_mut() = new;
        self.media_changed();
    }
    /// Something started, stopped or was muted: redraw it everywhere it shows.
    pub fn media_changed(&self) {
        for w in app::windows() {
            w.shell.redraw();
            if w.player.get() {
                if app::now_playing(w.private).is_none() { w.close_player() } else { w.shell.player(true) }
            }
            let js = format!("playing({})", app::playing_json(w.private));
            let homes: Vec<View> = w.tabs.borrow().iter().filter(|t| *t.url.borrow() == HOME).filter_map(|t| t.view.borrow().clone()).collect();
            for v in homes { v.run(&js, false) }
        }
    }
    pub fn close_player(&self) {
        if self.player.replace(false) { self.shell.player(false) }
    }

    // ── private windows ──

    /// Turns Tor on or off for this private window. Both ways start over with an empty data store,
    /// so nothing connects what you did before with what you do after.
    pub fn set_tor(&self, on: bool) {
        if !self.private || self.tor.get() == on { return }
        if self.tabs.borrow().len() > 1 && !self.shell.ask(if on { "Hide your location?" } else { "Stop hiding your location?" }, "The other tabs in this window close, and it starts over empty.", "Continue") { return }
        if let Err(e) = self.shell.fresh_data(on) {
            return self.shell.tell("Your location is not hidden", &e);
        }
        let old: Vec<u32> = self.tabs.borrow().iter().map(|t| t.id).collect();
        self.tor.set(on);
        self.new_tab(HOME, true);
        for id in old { self.close_tab(id) }
    }
    pub fn lock(&self) {
        if self.private && app::pref_on("lock") && !self.locked.replace(true) { self.shell.cover(true) }
    }
    pub fn unlock(&self) {
        if self.locked.replace(false) { self.shell.cover(false) }
    }

    // ── developer tools ──

    pub fn dev(&self, panel: &str) {
        let Some(t) = self.current().filter(|t| !t.url.borrow().starts_with("hush:")) else { return self.shell.tell("Nothing to inspect here", "Open a website first, then open the developer tools.") };
        let open = t.dev.borrow().clone();
        match open {
            Some(d) if panel.is_empty() => {
                t.dev.take();
                d.close(&self.shell);
                if t.device.take().is_some() { if let Some(v) = t.view.borrow().clone() { v.phone(false) } }
                if let Some(v) = t.view.borrow().clone() { v.agent(false) }
            }
            Some(d) => d.run(&format!("show({})", Value::from(panel)), false),
            None => {
                let d = self.shell.view(false);
                *t.dev.borrow_mut() = Some(d.clone());
                d.load(&format!("hush://dev#{panel}"));
                if let Some(v) = t.view.borrow().clone() { v.agent(true) }
            }
        }
        self.place();
    }
    fn dev_message(&self, t: &Rc<Tab>, a: &str, x: &str) {
        let (Some(v), Some(d)) = (t.view.borrow().clone(), t.dev.borrow().clone()) else { return };
        match a {
            "agent" => v.run(&format!("window.__hushdev&&__hushdev({x})"), false),
            "eval" => {
                let Ok([id, code]) = serde_json::from_str::<[String; 2]>(x) else { return };
                let wrap = if code.contains("await") { format!("__hushdev.run({id},async($0,$,$$)=>(\n{code}\n));0") } else { format!("__hushdev.run({id},($0,$,$$)=>(\n{code}\n));0") };
                v.run("window.__hushdev&&__hushdev({c:'typed'})", false);
                let (v2, d) = (v.clone(), d.clone());
                v.js(&wrap, false, move |r| if r.is_err() {
                    // Not one expression: run it as statements, like typing it in a script.
                    v2.js(&code, false, move |r| d.run(&format!("recv({})", match r { Ok(v) => json!({"k": "raw", "id": id, "v": v}), Err(e) => json!({"k": "raw", "id": id, "e": e}) }), false));
                });
            }
            "close" => self.dev(""),
            "dock" => { app::with(|a| a.store.borrow().set("dock", if app::is_right(&a.store.borrow()) { "bottom" } else { "right" }).ok()); self.place() }
            "reload" => v.reload(),
            "engine" => v.engine_tools(),
            "device" => {
                let size = serde_json::from_str::<(f64, f64, bool)>(x).ok();
                let phone = size.is_some_and(|s| s.2);
                t.device.set(size.map(|s| (s.0, s.1)));
                v.phone(phone);
                self.place();
            }
            "cookies" => { let d = d.clone(); v.cookies(move |c| d.run(&format!("recv({})", json!({"k": "cookies", "v": c})), false)) }
            "uncookie" => if let Ok([n, dom, p]) = serde_json::from_str::<[String; 3]>(x) { v.drop_cookie(&n, &dom, &p) },
            "copy" => plat::copy(x),
            _ => {}
        }
    }
}
