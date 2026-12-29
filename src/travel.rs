//! Back and forward with the buttons and the keys. The page you leave stays on as a picture and slides away like a sheet of paper,
//! and the page you go to lies under it, a bit darker. Forward it is the other way around: the new page slides in over the old one.
//! With two fingers on a Mac, WebKit does the same by itself. On Windows the page tells how far your fingers are (pages/drag.js), and it
//! happens here.
use crate::plat;
use crate::ui;
use crate::win::Win;
use std::cell::{Cell, RefCell};
use std::time::Instant;

/// Quick, and soft at the end. It hardly goes past its goal: a page that swung would show its edge.
const SLIDE: ui::Spring = (230.0, 0.92);
/// Until the other page is there the sheet already gives a little, so the button answers at once.
const GIVE: (f64, ui::Spring) = (0.03, (320.0, 1.0));
/// A page that takes longer than this comes in while it still loads.
const PATIENCE: f64 = 0.35;

/// Under your fingers. Stiff enough to stay with them, and it takes the steps out of a coarse touchpad.
#[cfg(windows)]
const HAND: ui::Spring = (2600.0, 1.0);
/// How long the picture of the page you went to stands in for the page itself, once the sheet is gone.
#[cfg(windows)]
const STANDS: f64 = 1.5;
/// So many pages are remembered as they looked when you left them, for the next time you pull one back in.
#[cfg(windows)]
const PAGES: usize = 3;

#[derive(Clone, Copy, PartialEq)]
enum Way { /// A button or a key: it leaves as soon as the other page is there.
    Press, /// Your fingers have it, and are this far.
    #[cfg(windows)]
    Hand(f64), /// Let go, and it leaves.
    #[cfg(windows)]
    Out, /// Let go, and it comes back.
    #[cfg(windows)]
    Home, /// It has left, and only the picture below is still there.
    #[cfg(windows)]
    Gone }
pub struct Trip { back: bool, way: Way, x: f64, v: f64, ready: bool, began: Instant, last: Instant }
#[derive(Default)]
pub struct Travel { trip: RefCell<Option<Trip>>, /// The picture is being taken.
    asked: Cell<bool>, /// Whoever comes back late from an older trip has nothing to say in this one.
    n: Cell<u32>, /// Your fingers want to go back, or forward, where nothing can slide along with them.
    #[cfg(windows)]
    held: Cell<Option<bool>>, /// The last pages you left: tab, address, picture.
    #[cfg(windows)]
    left: RefCell<std::collections::VecDeque<(u32, String, std::rc::Rc<plat::draw::Canvas>)>> }

impl Win {
    pub fn travel(&self, back: bool) {
        let (Some(t), Some(v)) = (self.current(), self.web()) else { return };
        if !(if back { v.can_back() } else { v.can_forward() }) { return }
        let go = move |v: &plat::View| if back { v.back() } else { v.forward() };
        let q = &self.travel;
        // Pressed again before it began: as many pages further.
        if self.shell.calm() || self.split.get().is_some() || t.at.get().w <= 0.0 || t.bare.get() || q.asked.get() { return go(&v) }
        self.end_trip();
        q.asked.set(true);
        let (me, id, at, page) = (self.me.clone(), t.id, t.at.get(), v.clone());
        v.picture(move |seen| {
            let Some(w) = me.upgrade() else { return };
            w.travel.asked.set(false);
            if let Some(p) = seen.filter(|_| w.active.get() == id) {
                #[cfg(windows)]
                w.looked(id, page.url(), p.clone());
                w.shell.sheet(p, at, &page, back);
                let now = Instant::now();
                w.travel.trip.replace(Some(Trip { back, way: Way::Press, x: 0.0, v: 0.0, ready: false, began: now, last: now }));
                w.roll();
            }
            go(&page);
        });
    }
    /// The page in front is another one now. As soon as it has been drawn, the sheet goes.
    pub fn landed(&self) {
        if self.travel.trip.borrow().is_none() { return }
        let (Some(v), me, n) = (self.web(), self.me.clone(), self.travel.n.get()) else { return };
        v.drawn(move || if let Some(w) = me.upgrade().filter(|w| w.travel.n.get() == n) { if let Some(t) = &mut *w.travel.trip.borrow_mut() { t.ready = true } });
    }
    pub fn end_trip(&self) {
        self.travel.n.set(self.travel.n.get() + 1);
        if self.travel.trip.take().is_some() { self.shell.no_sheet() }
    }
    fn roll(&self) {
        let (x, back, over) = {
            let mut q = self.travel.trip.borrow_mut();
            let Some(t) = &mut *q else { return };
            let dt = t.last.elapsed().as_secs_f64().min(0.05);
            t.last = Instant::now();
            let over = match t.way {
                Way::Press => {
                    t.ready |= t.began.elapsed().as_secs_f64() > PATIENCE;
                    let (to, s) = if t.ready { (1.0, SLIDE) } else { GIVE };
                    ui::swing(&mut t.x, &mut t.v, to, s, dt);
                    t.ready && t.x > 0.998
                }
                #[cfg(windows)]
                Way::Hand(to) => { ui::swing(&mut t.x, &mut t.v, to, HAND, dt); false }
                #[cfg(windows)]
                Way::Home => { ui::swing(&mut t.x, &mut t.v, 0.0, SLIDE, dt); t.x < 0.002 }
                #[cfg(windows)]
                Way::Out => {
                    ui::swing(&mut t.x, &mut t.v, 1.0, SLIDE, dt);
                    if t.x > 0.998 { t.way = Way::Gone; self.shell.no_top() }
                    t.way == Way::Gone && t.ready
                }
                #[cfg(windows)]
                Way::Gone => t.ready || t.began.elapsed().as_secs_f64() > STANDS,
            };
            (t.x.clamp(0.0, 1.0), t.back, over)
        };
        if over { return self.end_trip() }
        self.shell.slide_sheet(x, back);
        let (me, n) = (self.me.clone(), self.travel.n.get());
        plat::frame(1.0 / 60.0, move || if let Some(w) = me.upgrade().filter(|w| w.travel.n.get() == n) { w.roll() });
    }
}

#[cfg(windows)]
impl Win {
    /// What the page says about your fingers. It is a website that says it, so all it can do is what its own history can do anyway.
    pub fn drag(&self, v: &plat::View, say: &str) {
        let Some(t) = self.current().filter(|t| self.tab_of(v).is_some_and(|x| x.id == t.id)) else { return };
        let Some((what, n)) = say.split_at_checked(1).and_then(|(w, n)| Some((w, n.parse::<f64>().ok().filter(|n| n.is_finite())?))) else { return };
        #[cfg(feature = "drive")]
        if what != "m" { println!("fingers {} calm {} trip {}", &say[..1], self.shell.calm(), self.travel.trip.borrow().is_some()) }
        if what == "b" { return self.grab(&t, v, n > 0.0) }
        // With less movement, or two pages side by side, the page just changes once you let go.
        if what != "m" && let Some(back) = self.travel.held.take() { return if what == "g" { if back { v.back() } else { v.forward() } } }
        let back = {
            let mut q = self.travel.trip.borrow_mut();
            let Some(q) = q.as_mut().filter(|q| matches!(q.way, Way::Hand(_))) else { return };
            q.way = match what { "m" => Way::Hand(n.clamp(0.0, 1.0)), "g" => Way::Out, _ => Way::Home };
            if q.way != Way::Out { return }
            // A flick keeps its speed.
            (q.v, q.began, q.ready) = (q.v.max(n.clamp(0.0, 6.0)), Instant::now(), false);
            q.back
        };
        if let Some(p) = self.shell.top() { self.looked(t.id, v.url(), p) }
        if back { v.back() } else { v.forward() }
    }
    fn grab(&self, t: &crate::win::Tab, v: &plat::View, back: bool) {
        self.travel.held.set(None);
        if !(if back { v.can_back() } else { v.can_forward() }) || self.travel.asked.get() { return }
        if self.shell.calm() || self.split.get().is_some() || t.at.get().w <= 0.0 || t.bare.get() { return self.travel.held.set(Some(back)) }
        self.end_trip();
        let (me, id, at, page) = (self.me.clone(), t.id, t.at.get(), v.clone());
        v.picture(move |seen| {
            let Some(w) = me.upgrade() else { return };
            let Some(p) = seen.filter(|_| w.active.get() == id) else { return };
            w.shell.sheet(p, at, &page, back);
            w.shell.under(None);
            let now = Instant::now();
            w.travel.trip.replace(Some(Trip { back, way: Way::Hand(0.0), x: 0.0, v: 0.0, ready: false, began: now, last: now }));
            w.roll();
            let n = w.travel.n.get();
            page.beyond(back, move |url| {
                let Some(w) = me.upgrade().filter(|w| w.travel.n.get() == n) else { return };
                let seen = w.travel.left.borrow().iter().rev().find(|p| p.0 == id && p.1 == url).map(|p| p.2.clone());
                if seen.is_some() { w.shell.under(seen) }
            });
        });
    }
    /// You are about to leave this page. It is remembered the way it looks now.
    pub fn leaving(&self, v: &plat::View) {
        let Some(id) = self.tab_of(v).map(|t| t.id).filter(|id| *id == self.active.get()) else { return };
        if self.shell.calm() || self.travel.trip.borrow().is_some() || off!("photo") { return }
        let (me, url, page, from) = (self.me.clone(), v.url(), v.clone(), Instant::now());
        v.picture_beside(move |p| {
            // Nothing holds the next page up for it. When this took long, the next one may be the one in the picture.
            if page.url() != url && from.elapsed().as_secs_f64() > 0.15 { return }
            if let (Some(w), Some(p)) = (me.upgrade(), p) { w.looked(id, url, p) }
        });
    }
    fn looked(&self, id: u32, url: String, p: std::rc::Rc<plat::draw::Canvas>) {
        let mut q = self.travel.left.borrow_mut();
        q.retain(|q| q.0 != id || q.1 != url);
        // Large pictures cost a lot of memory: of those only one.
        let most = if p.w as i64 * p.h as i64 > 4_000_000 { 1 } else { PAGES };
        q.push_back((id, url, p));
        while q.len() > most { q.pop_front(); }
    }
}
