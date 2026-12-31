//! The Linux window around the pages: its bar, floating panels and small windows. GTK gives the window and moves it; what is in it
//! Aphelion draws itself.
use super::draw::{Brush, Canvas, Sheet};
use super::web::View;
use super::{later, menu};
use crate::app::{self, Item};
use crate::ui::{self, R, Spot, r};
use crate::win::{FLOATS, Float, Grip, Win, field_in};
use gtk4::prelude::*;
use gtk4::subclass::prelude::*;
use gtk4::{gdk, glib, graphene, gsk};
use std::cell::{Cell, OnceCell, RefCell};
use std::rc::{Rc, Weak};
use std::time::Instant;
use webkit6::NetworkSession;

pub type Link = Rc<OnceCell<Weak<Win>>>;
fn of(l: &Link) -> Option<Rc<Win>> { l.get()?.upgrade() }
fn rect(x: f64, y: f64, w: f64, h: f64) -> graphene::Rect { graphene::Rect::new(x as f32, y as f32, w as f32, h as f32) }
fn round(at: R, by: f64) -> gsk::RoundedRect { gsk::RoundedRect::from_rect(rect(at.x, at.y, at.w, at.h), by as f32) }
fn black(a: f64) -> gdk::RGBA { gdk::RGBA::new(0.0, 0.0, 0.0, a as f32) }

// ── a place for things ──

/// Something in a board, and where it lies.
struct Kid { what: gtk4::Widget, at: R }
type Looks = Rc<dyn Fn(&Board, &gtk4::Snapshot)>;
mod imp {
    use super::*;
    #[derive(Default)]
    pub struct Board { pub(super) kids: RefCell<Vec<Kid>>, pub(super) look: RefCell<Option<Looks>>, pub(super) sized: RefCell<Option<Rc<dyn Fn(f64, f64)>>>, pub(super) size: Cell<(i32, i32)> }
    #[glib::object_subclass]
    impl ObjectSubclass for Board {
        const NAME: &'static str = "AphelionBoard";
        type Type = super::Board;
        type ParentType = gtk4::Widget;
    }
    impl ObjectImpl for Board {
        fn dispose(&self) { for k in self.kids.take() { k.what.unparent() } }
    }
    impl WidgetImpl for Board {
        // Whoever puts it somewhere says how large it is.
        fn measure(&self, _: gtk4::Orientation, _: i32) -> (i32, i32, i32, i32) { (0, 0, -1, -1) }
        fn size_allocate(&self, w: i32, h: i32, _: i32) {
            if self.size.replace((w, h)) != (w, h) { let f = self.sized.borrow().clone(); if let Some(f) = f { f(w as f64, h as f64) } }
            // A copy: one of them may want to move another.
            let all: Vec<(gtk4::Widget, R)> = self.kids.borrow().iter().map(|k| (k.what.clone(), k.at)).collect();
            for (k, at) in all.iter().filter(|k| k.0.should_layout()) {
                k.measure(gtk4::Orientation::Horizontal, -1);
                k.allocate(at.w.round() as i32, at.h.round() as i32, -1, Some(gsk::Transform::new().translate(&graphene::Point::new(at.x as f32, at.y as f32))));
            }
        }
        fn snapshot(&self, s: &gtk4::Snapshot) { let f = self.look.borrow().clone(); if let Some(f) = f { f(&self.obj(), s) } }
    }
}
glib::wrapper! {
    /// It lays its things where it is told, and draws what it is told.
    pub struct Board(ObjectSubclass<imp::Board>) @extends gtk4::Widget, @implements gtk4::Accessible, gtk4::Buildable, gtk4::ConstraintTarget;
}
impl Board {
    fn new() -> Board { glib::Object::new() }
    fn look(&self, f: impl Fn(&Board, &gtk4::Snapshot) + 'static) { *self.imp().look.borrow_mut() = Some(Rc::new(f)) }
    fn size(&self) -> (f64, f64) { let s = self.imp().size.get(); (s.0 as f64, s.1 as f64) }
    /// Puts it there, on top of what is there already.
    fn put(&self, what: &impl IsA<gtk4::Widget>, at: R) {
        let what = what.upcast_ref::<gtk4::Widget>();
        let mut l = self.imp().kids.borrow_mut();
        match l.iter_mut().find(|k| k.what == *what) {
            Some(k) if k.at == at => return,
            Some(k) => k.at = at,
            None => { l.push(Kid { what: what.clone(), at }); drop(l); what.set_parent(self) }
        }
        self.queue_allocate();
    }
    fn drop(&self, what: &impl IsA<gtk4::Widget>) {
        let what = what.upcast_ref::<gtk4::Widget>();
        let had = { let mut l = self.imp().kids.borrow_mut(); let n = l.len(); l.retain(|k| k.what != *what); l.len() != n };
        if had { what.unparent(); self.queue_draw() }
    }
    fn at(&self, what: &impl IsA<gtk4::Widget>) -> R { let what = what.upcast_ref::<gtk4::Widget>(); self.imp().kids.borrow().iter().find(|k| k.what == *what).map_or(R::default(), |k| k.at) }
    fn scale(&self) -> f64 { self.native().and_then(|n| n.surface()).map_or(1.0, |s| s.scale()) }
    /// Where the mouse is on it, whichever part of the window heard about it.
    fn spot(&self, e: &gdk::Event) -> Option<(f64, f64)> {
        let ((x, y), n) = (e.position()?, self.native()?);
        let (dx, dy) = n.surface_transform();
        let p = n.compute_point(self, &graphene::Point::new((x - dx) as f32, (y - dy) as f32))?;
        Some((p.x() as f64, p.y() as f64))
    }
}

/// A board that Aphelion draws on. What was drawn is kept, so only what changed is drawn again.
struct Pad { board: Board, sheet: Rc<Sheet>, busy: Rc<Cell<bool>> }
impl Pad {
    fn new(paint: impl Fn(&Brush, f64, f64) + 'static) -> Pad {
        let (board, sheet, busy) = (Board::new(), Rc::new(Sheet::default()), Rc::new(Cell::new(false)));
        let (kept, b) = (sheet.clone(), busy.clone());
        board.look(move |me, s| {
            let (w, h) = me.size();
            if w < 1.0 || h < 1.0 { return }
            b.set(true);
            let got = kept.look((w, h), me.scale(), |p| paint(p, w, h));
            b.set(false);
            if let Some(t) = got { s.append_texture(&t, &rect(0.0, 0.0, w, h)) }
            for k in me.imp().kids.borrow().iter() { me.snapshot_child(&k.what, s) }
        });
        Pad { board, sheet, busy }
    }
    fn again(&self) { self.sheet.again(); self.soon() }
    fn again_in(&self, at: R) { self.sheet.again_in(at); self.soon() }
    fn soon(&self) {
        // Asked for while it is being drawn it would be forgotten.
        if self.busy.get() { let b = self.board.clone(); later(0.0, move || b.queue_draw()) } else { self.board.queue_draw() }
    }
}

/// What the mouse does on a board.
enum Mouse { Down(u32, bool), Moved(bool), Up(u32), Wheel { dx: f64, dy: f64, fine: bool, ended: bool } }
/// Listens to everything the mouse does there. True: nobody else gets it.
fn hear(b: &Board, f: impl Fn(Mouse, f64, f64, &gdk::Event) -> bool + 'static) {
    let c = gtk4::EventControllerLegacy::new();
    let (board, held, last) = (b.downgrade(), Cell::new(0u32), Cell::new((0u32, 0.0, 0.0, 0u32)));
    c.connect_event(move |_, e| {
        let Some(b) = board.upgrade() else { return glib::Propagation::Proceed };
        let what = match e.event_type() {
            gdk::EventType::ButtonPress | gdk::EventType::ButtonRelease => {
                let Some(n) = e.downcast_ref::<gdk::ButtonEvent>().map(|e| e.button()) else { return glib::Propagation::Proceed };
                if e.event_type() == gdk::EventType::ButtonRelease { if held.get() == n { held.set(0) } Mouse::Up(n) } else {
                    held.set(n);
                    let Some((x, y)) = b.spot(e) else { return glib::Propagation::Proceed };
                    let (was, wx, wy, button) = last.get();
                    let long = gtk4::Settings::default().map_or(400, |s| s.gtk_double_click_time()) as u32;
                    let twice = button == n && e.time().wrapping_sub(was) < long && (x - wx).abs() < 5.0 && (y - wy).abs() < 5.0;
                    // A third one begins anew.
                    last.set(if twice { (0, 0.0, 0.0, 0) } else { (e.time(), x, y, n) });
                    Mouse::Down(n, twice)
                }
            }
            gdk::EventType::MotionNotify => Mouse::Moved(held.get() == 1),
            gdk::EventType::Scroll => {
                let Some(s) = e.downcast_ref::<gdk::ScrollEvent>() else { return glib::Propagation::Proceed };
                let (dx, dy) = match s.direction() { gdk::ScrollDirection::Up => (0.0, -1.0), gdk::ScrollDirection::Down => (0.0, 1.0), gdk::ScrollDirection::Left => (-1.0, 0.0), gdk::ScrollDirection::Right => (1.0, 0.0), _ => s.deltas() };
                Mouse::Wheel { dx, dy, fine: s.direction() == gdk::ScrollDirection::Smooth && s.unit() == gdk::ScrollUnit::Surface, ended: s.is_stop() }
            }
            _ => return glib::Propagation::Proceed,
        };
        let Some((x, y)) = b.spot(e) else { return glib::Propagation::Proceed };
        if f(what, x, y, e) { glib::Propagation::Stop } else { glib::Propagation::Proceed }
    });
    b.add_controller(c);
}
fn leaves(b: &Board, f: impl Fn() + 'static) {
    let c = gtk4::EventControllerMotion::new();
    c.connect_leave(move |_| f());
    b.add_controller(c);
}

// ── panels ──

/// How far one step of a mouse wheel goes.
const STEP: f64 = 40.0;
/// A panel over the page. `away`: how far it still is from its place, 1 to 0, and how fast that changes. `clear`: how much of it shows.
struct Floating { what: Float, pad: Pad, on: Cell<bool>, away: Cell<(f64, f64)>, clear: Cell<f64>, folds: Cell<f64>, hits: RefCell<Vec<Spot>>, over: Cell<Option<(f64, f64)>>, held: Cell<Option<(usize, usize)>> }
impl Floating {
    fn new(what: Float, link: &Link) -> Rc<Floating> {
        let l = link.clone();
        let pad = Pad::new(move |p, w, _| if let Some(win) = of(&l) {
            let me = win.shell.at(what).clone();
            let over = win.float_over(what, &me.hits.borrow(), me.over.get(), me.held.get());
            let hits = win.float_paint(what, p, w, over);
            *me.hits.borrow_mut() = hits;
        });
        let l = link.clone();
        hear(&pad.board, move |m, x, y, _| {
            let Some(w) = of(&l) else { return false };
            let me = w.shell.at(what).clone();
            super::used();
            match m {
                Mouse::Down(1, _) => {
                    // The list under the address goes away as soon as the address loses the keyboard, so it can't wait.
                    if what == Float::Drop { me.press(&w, x, y); return true }
                    me.over.set(Some((x, y)));
                    let under = w.float_under(what, &me.hits.borrow(), x, y);
                    me.held.set(Some(under));
                    if what == Float::Group { w.group_hold(x, y) }
                    me.pad.again();
                }
                Mouse::Moved(held) => { if !(held && what == Float::Group && w.group_pull(x, y)) { me.hover(&w, Some((x, y))) } }
                Mouse::Up(1) => if let Some(held) = me.held.take() {
                    if what == Float::Group && w.group_drop(x) { me.hover(&w, Some((x, y))); return true }
                    let same = w.float_under(what, &me.hits.borrow(), x, y) == held;
                    me.pad.again();
                    if same { me.press(&w, x, y) }
                },
                Mouse::Wheel { dy, fine, ended: false, .. } => w.float_wheel(what, dy * if fine { 1.0 } else { STEP }),
                _ => {}
            }
            true
        });
        let l = link.clone();
        leaves(&pad.board, move || if let Some(w) = of(&l) { w.shell.at(what).clone().hover(&w, None) });
        pad.board.set_overflow(gtk4::Overflow::Hidden);
        pad.board.set_can_target(false);
        pad.board.set_child_visible(false);
        Rc::new(Floating { what, pad, on: Cell::new(false), away: Cell::new((1.0, 0.0)), clear: Cell::new(0.0), folds: Cell::new(0.0), hits: RefCell::default(), over: Cell::new(None), held: Cell::new(None) })
    }
    fn press(&self, w: &Rc<Win>, x: f64, y: f64) { let hits = self.hits.borrow().clone(); w.float_press(self.what, &hits, x, y) }
    fn hover(&self, w: &Rc<Win>, at: Option<(f64, f64)>) {
        let on = |p: Option<(f64, f64)>| p.map(|(x, y)| w.float_under(self.what, &self.hits.borrow(), x, y));
        let was = on(self.over.replace(at));
        if was != on(at) { self.pad.again() }
    }
    /// Clicks always go through these.
    fn through(&self) -> bool { matches!(self.what, Float::Card | Float::Held) }
    fn show(&self, on: bool, calm: bool) {
        if self.on.replace(on) == on { return }
        self.pad.board.set_can_target(on && !self.through());
        if on {
            self.pad.board.set_child_visible(true);
            if self.clear.get() <= 0.0 { self.away.set((1.0, 0.0)) }
        }
        self.folds.set(0.0);
        if calm { self.away.set((if on { 0.0 } else { 1.0 }, 0.0)); self.clear.set(on as u8 as f64); if !on { self.pad.board.set_child_visible(false) } }
    }
    /// One picture further. True: there is more to come.
    fn step(&self, dt: f64) -> bool {
        let (mut a, mut v) = self.away.get();
        if self.on.get() {
            if self.clear.get() >= 1.0 && a == 0.0 { return false }
            ui::swing(&mut a, &mut v, 0.0, ui::UNFOLD.0, dt);
            if a.abs() < 0.002 && v.abs() < 0.02 { (a, v) = (0.0, 0.0) }
            self.away.set((a, v));
            self.clear.set((self.clear.get() + dt / 0.08).min(1.0));
            return a != 0.0 || self.clear.get() < 1.0;
        }
        if self.clear.get() <= 0.0 { return false }
        self.folds.set(self.folds.get() + dt / ui::FOLD.1);
        self.away.set((a.max(ui::folded(self.folds.get())), 0.0));
        self.clear.set((self.clear.get() - dt / ui::FOLD.1).max(0.0));
        if self.clear.get() <= 0.0 { self.pad.board.set_child_visible(false); return false }
        true
    }
    /// The questions and what is under a field hang in the middle, the others come out of the sidebar. The second: it stands on its button.
    fn from(&self) -> (f64, bool) {
        let f = self.what;
        let side = match f { Float::Find => 0.9, Float::Note | Float::Fill | Float::Held => 0.5, Float::Group | Float::Card => 0.0, _ => 0.12 };
        if ui::beside() { (side, f.at_foot()) } else { (match f { Float::Shelf | Float::Player | Float::Vpn | Float::Kit => 0.92, _ => 0.5 }, false) }
    }
    fn draw(&self, root: &Board, s: &gtk4::Snapshot, light: bool) {
        if self.clear.get() <= 0.0 { return }
        let (at, (side, up)) = (root.at(&self.pad.board), self.from());
        let (_, small, near) = ui::UNFOLD;
        let (a, less) = (self.away.get().0, (1.0 - small) * self.away.get().0);
        s.save();
        if self.clear.get() < 1.0 { s.push_opacity(self.clear.get()) }
        if a != 0.0 {
            let (px, py) = ((at.x + side * at.w) as f32, (if up { at.y + at.h } else { at.y }) as f32);
            s.translate(&graphene::Point::new(px, py + (if up { near } else { -near } * a) as f32));
            s.scale(1.0 - less as f32, 1.0 - less as f32);
            s.translate(&graphene::Point::new(-px, -py));
        }
        // A wide shadow is the most expensive thing here where no graphics card helps.
        if light { s.append_outset_shadow(&round(at, ui::SHEET), &black(0.45), 0.0, 5.0, 0.0, 14.0) } else { s.append_outset_shadow(&round(at, ui::SHEET), &black(0.5), 0.0, 12.0, 0.0, 44.0) }
        root.snapshot_child(&self.pad.board, s);
        if self.clear.get() < 1.0 { s.pop() }
        s.restore();
    }
}

// ── the window ──

/// A page on the stage. `aside`: how far beside its place it still is, and how fast that changes. `on`: it can be seen.
struct Page { what: gtk4::Widget, at: R, round: f64, aside: (f64, f64), on: bool }
/// The picture of a page that slides away, and the page itself. `x`: how far that is, from 0 to 1.
struct Trip { sheet: gdk::Texture, at: R, page: gtk4::Widget, wide: f64, back: bool, x: f64 }
/// The dark over a page: how dark it is, and how dark it gets.
type Dim = (f64, f64);

pub struct Shell {
    pub id: u32,
    pub window: gtk4::Window,
    root: Board,
    stage: Pad,
    bar: Pad,
    address: gtk4::Text,
    /// The text field for panels. `kept`: what you looked for on a page, while the name of a group is in it.
    find: gtk4::Text,
    kept: RefCell<Option<String>>,
    pages: RefCell<Vec<Page>>,
    trip: RefCell<Option<Trip>>,
    dark: Cell<Dim>,
    /// What a private window keeps, in memory only.
    pub data: RefCell<Option<NetworkSession>>,
    /// The name this window has in Tor, when it uses that.
    pub way: RefCell<String>,
    pub private: bool,
    floats: Vec<Rc<Floating>>,
    cover: Pad,
    covers: Cell<bool>,
    grips: Vec<Pad>,
    lit: Rc<[Cell<bool>; 4]>,
    /// How wide the sidebar is, and whether it lies over the page right now.
    wide: Cell<f64>,
    lies_over: Cell<bool>,
    size: Cell<(f64, f64)>,
    full: Cell<bool>,
    mouse: Cell<Option<(f64, f64, Option<Instant>)>>,
    pub escapes: Cell<(u8, Option<Instant>)>,
    link: Link,
    moves: Cell<bool>,
    /// The field changed because Aphelion wrote in it.
    quiet: Cell<bool>,
    writes: Cell<bool>,
    seeks: Cell<bool>,
    /// You said that it may close, although something is still coming in.
    sure: Cell<bool>,
    menu: RefCell<Option<gtk4::PopoverMenu>>,
}

/// The look of what GTK draws in here: the text in the fields, menus, questions.
pub fn looks() {
    let Some(d) = gdk::Display::default() else { return };
    let css = gtk4::CssProvider::new();
    css.load_from_string(&format!("
window.aphelion {{ background: #090a0d; }}
window.aphelion.csd {{ border-radius: 12px; }}
window.aphelion.csd.maximized, window.aphelion.csd.fullscreen, window.aphelion.csd.tiled {{ border-radius: 0; }}
.aphelion-root {{ border-radius: 12px; }}
.aphelion-root.flat {{ border-radius: 0; }}
.aphelion text {{ background: none; color: rgba(255,255,255,.94); caret-color: #fff; font-family: '{f}'; font-size: 13px; padding: 0; min-height: 0; }}
.aphelion text > placeholder {{ color: rgba(255,255,255,.42); }}
.aphelion text selection {{ background: rgba(120,150,255,.38); color: #fff; }}
popover.aphelion-menu > contents, window.aphelion-ask {{ background: #15161a; color: #e9eaee; font-family: '{f}'; font-size: 13px; }}
popover.aphelion-menu > contents {{ border-radius: 10px; border: 1px solid rgba(255,255,255,.09); padding: 5px; }}
popover.aphelion-menu modelbutton {{ border-radius: 6px; min-height: 26px; padding: 0 10px; }}
popover.aphelion-menu modelbutton:hover, popover.aphelion-menu modelbutton:selected {{ background: rgba(255,255,255,.09); }}
popover.aphelion-menu separator {{ background: rgba(255,255,255,.08); margin: 4px 8px; }}
window.aphelion-ask .title {{ font-size: 15px; font-weight: 600; }}
window.aphelion-ask .text {{ color: rgba(233,234,238,.66); }}
window.aphelion-ask button {{ border-radius: 7px; background: rgba(255,255,255,.08); border: none; box-shadow: none; padding: 5px 14px; color: #e9eaee; }}
window.aphelion-ask button:hover {{ background: rgba(255,255,255,.14); }}
window.aphelion-ask button.first {{ background: #e9eaee; color: #101114; }}
window.aphelion-ask entry {{ border-radius: 7px; background: rgba(255,255,255,.06); border: 1px solid rgba(255,255,255,.1); box-shadow: none; }}
", f = super::draw::FAMILY));
    gtk4::style_context_add_provider_for_display(&d, &css, gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION);
    // Pages ask the system for the same: with this off they hold still as well.
    if super::weak() && let Some(s) = gtk4::Settings::default() { s.set_gtk_enable_animations(false) }
}
fn calm() -> bool { gtk4::Settings::default().is_some_and(|s| !s.is_gtk_enable_animations()) }

fn field(hint: &str) -> gtk4::Text {
    let t = gtk4::Text::new();
    t.set_placeholder_text(Some(hint));
    t.set_propagate_text_width(false);
    t.set_input_hints(gtk4::InputHints::NO_SPELLCHECK | gtk4::InputHints::NO_EMOJI);
    t
}

impl Shell {
    /// What its pages keep to find their window.
    pub fn link(&self) -> Link { self.link.clone() }
    pub fn new(private: bool) -> Shell {
        let link: Link = Rc::default();
        let window = gtk4::Window::builder().title(if private { "Aphelion Private" } else { "Aphelion" }).default_width(1320).default_height(860).icon_name("com.aphelionbrowser.Aphelion").build();
        if let Some(a) = super::gtk_app() { window.set_application(Some(&a)) }
        window.add_css_class("aphelion");
        // A title bar that isn't shown: GTK then leaves the frame to Aphelion, and still gives the window its shadow and edges to pull at.
        let none = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        none.set_visible(false);
        window.set_titlebar(Some(&none));
        if !private { if let Some((w, h, large)) = last_size() { window.set_default_size(w, h); if large { window.maximize() } } }
        let root = Board::new();
        root.set_overflow(gtk4::Overflow::Hidden);
        root.add_css_class("aphelion-root");
        window.set_child(Some(&root));

        let l = link.clone();
        let stage = Pad::new(move |p, w, h| if let Some(win) = of(&l) { win.paint_stage(p, w, h) });
        let l = link.clone();
        let (sheet, busy) = (stage.sheet.clone(), stage.busy.clone());
        stage.board.look(move |me, s| if let Some(w) = of(&l) { w.shell.draw_stage(me, s, &sheet, &busy) });
        let l = link.clone();
        let bar = Pad::new(move |p, w, h| if let Some(win) = of(&l) {
            if win.look_alone() { return }
            let look = win.paint(p, w, h);
            if !look.beside && !look.alone && !win.shell.typing() { ui::top::address_words(p, &look, w) }
        });
        bar.board.set_overflow(gtk4::Overflow::Hidden);
        let address = field("Search or type a site");
        // Until you are typing, a click on the address goes to the bar, which shows the full address.
        address.set_can_target(false);
        address.set_opacity(0.0);
        bar.board.put(&address, R::default());
        let find = field("Find on this page");
        let l = link.clone();
        let cover = Pad::new(move |p, w, h| if of(&l).is_some() { ui::locked(p, w, h, "Click to unlock with your password.") });
        cover.board.set_focusable(true);
        let lit: Rc<[Cell<bool>; 4]> = Rc::default();
        let grips = [Grip::Split, Grip::Dev, Grip::Chat, Grip::Side].map(|g| {
            let on = lit.clone();
            let pad = Pad::new(move |p, w, h| ui::grip(p, r(0.0, 0.0, w, h), on[g as usize].get(), matches!(g, Grip::Side)));
            let l = link.clone();
            hear(&pad.board, move |m, x, y, _| {
                let Some(w) = of(&l) else { return false };
                super::used();
                if let Mouse::Moved(true) = m { let at = w.shell.stage.board.at(&w.shell.grips[g as usize].board); w.dragged_grip(g, at.x + x, at.y + y) }
                !matches!(m, Mouse::Wheel { .. })
            });
            let c = gtk4::EventControllerMotion::new();
            let light = |on: bool| { let l = link.clone(); move || if let Some(w) = of(&l) { w.shell.lit[g as usize].set(on); w.shell.grips[g as usize].again() } };
            let (a, b) = (light(true), light(false));
            c.connect_enter(move |_, _, _| a());
            c.connect_leave(move |_| b());
            pad.board.add_controller(c);
            pad
        }).into_iter().collect();
        let floats: Vec<_> = FLOATS.iter().map(|f| Floating::new(*f, &link)).collect();
        root.put(&stage.board, R::default());
        root.put(&bar.board, R::default());
        for f in &floats { root.put(&f.pad.board, R::default()) }
        root.put(&cover.board, R::default());
        cover.board.set_child_visible(false);
        let s = Shell {
            id: app::next_id(), window, root, stage, bar, address, find, kept: RefCell::default(), pages: RefCell::default(), trip: RefCell::default(), dark: Cell::default(), data: RefCell::new(if private { super::ways::private(false).map(|d| d.0) } else { None }), way: RefCell::default(), private,
            floats, cover, covers: Cell::new(false), grips, lit, wide: Cell::new(app::pref("side_width").parse().unwrap_or(ui::WIDE.1)), lies_over: Cell::new(false), size: Cell::new((1320.0, 860.0)), full: Cell::new(false), mouse: Cell::new(None),
            escapes: Cell::default(), link, moves: Cell::new(false), quiet: Cell::new(false), writes: Cell::new(false), seeks: Cell::new(false), sure: Cell::new(false), menu: RefCell::default(),
        };
        s.size.set((s.window.default_width().max(600) as f64, s.window.default_height().max(400) as f64));
        s
    }

    pub fn bind(&self, w: &Rc<Win>) {
        let _ = self.link.set(Rc::downgrade(w));
        let l = || self.link.clone();
        let win = l();
        self.root.look(move |me, s| if let Some(w) = of(&win) { w.shell.draw_root(me, s) });
        let win = l();
        *self.root.imp().sized.borrow_mut() = Some(Rc::new(move |a, b| if let Some(w) = of(&win) { w.shell.size.set((a, b)); w.shell.layout(); w.place(); }));
        self.hear_bar();
        self.hear_fields();
        self.hear_window();
        let win = l();
        hear(&self.cover.board, move |m, _, _, _| { if let (Mouse::Down(1, _), Some(w)) = (m, of(&win)) { super::ask_unlock(&w) } true });
        self.layout();
    }
    fn win(&self) -> Option<Rc<Win>> { of(&self.link) }

    fn hear_bar(&self) {
        let (l, began) = (self.link.clone(), Cell::new(false));
        hear(&self.bar.board, move |m, x, y, e| {
            let Some(w) = of(&l) else { return false };
            super::used();
            match m {
                Mouse::Down(1, twice) => if w.press(x, y) {
                    if twice { w.shell.zoom() } else if let (Some(t), Some(d), Some((ex, ey))) = (w.shell.top(), e.device(), e.position()) {
                        // Not before it is really pulled, or a second click would never come.
                        t.begin_move(&d, 1, ex, ey, e.time());
                    }
                },
                Mouse::Down(3, _) => w.context(x, y),
                Mouse::Moved(true) => w.pull(x, y),
                Mouse::Moved(false) => w.hover(Some((x, y))),
                Mouse::Up(1) => w.release(x, y),
                Mouse::Up(2) => w.middle(x, y),
                Mouse::Wheel { dx, dy, fine, ended } => {
                    // A wheel has no beginning and no end: every turn is one of its own.
                    let by = if fine { -1.0 } else { -STEP };
                    let first = !fine || !began.replace(!ended);
                    if ended { began.set(false) }
                    w.side_wheel(dx * by, dy * by, first && !ended, ended, false);
                }
                _ => {}
            }
            true
        });
        let l = self.link.clone();
        leaves(&self.bar.board, move || if let Some(w) = of(&l) { w.hover(None) });
    }
    fn hear_fields(&self) {
        let l = self.link.clone();
        self.address.connect_changed(move |_| if let Some(w) = of(&l).filter(|w| !w.shell.quiet.get()) { w.typed() });
        let l = self.link.clone();
        self.find.connect_changed(move |_| if let Some(w) = of(&l).filter(|w| !w.shell.quiet.get()) { w.wrote() });
        for (t, finding) in [(&self.address, false), (&self.find, true)] {
            let (c, l) = (gtk4::EventControllerKey::new(), self.link.clone());
            c.set_propagation_phase(gtk4::PropagationPhase::Capture);
            c.connect_key_pressed(move |_, k, _, m| {
                let Some(w) = of(&l) else { return glib::Propagation::Proceed };
                if m.intersects(gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::ALT_MASK) { return glib::Propagation::Proceed }
                match k {
                    gdk::Key::Escape => if finding { w.leave_field() } else { w.end_typing() },
                    gdk::Key::Return | gdk::Key::KP_Enter => if finding { w.entered(m.contains(gdk::ModifierType::SHIFT_MASK)) } else { w.submit() },
                    gdk::Key::Down | gdk::Key::KP_Down if !finding => w.pick_step(1),
                    gdk::Key::Up | gdk::Key::KP_Up if !finding => w.pick_step(-1),
                    gdk::Key::Down | gdk::Key::KP_Down if w.group_open().is_none() => w.find(false),
                    gdk::Key::Up | gdk::Key::KP_Up if w.group_open().is_none() => w.find(true),
                    // It stays in the field, instead of going to the next thing in the window.
                    gdk::Key::Tab | gdk::Key::ISO_Left_Tab => {}
                    _ => return glib::Propagation::Proceed,
                }
                glib::Propagation::Stop
            });
            t.add_controller(c);
            let c = gtk4::EventControllerFocus::new();
            let l = self.link.clone();
            c.connect_enter(move |_| if let Some(w) = of(&l) { if finding { w.shell.seeks.set(true) } else { w.shell.began() } });
            let l = self.link.clone();
            c.connect_leave(move |_| {
                let Some(w) = of(&l) else { return };
                // Another window came in front. The field is still the one that gets the keys here.
                if !w.shell.window.is_active() && GtkWindowExt::focus(&w.shell.window).is_some_and(|f| f == *(if finding { &w.shell.find } else { &w.shell.address }).upcast_ref::<gtk4::Widget>()) { return }
                if finding { w.shell.seeks.set(false) } else { w.shell.ended(&w) }
            });
            t.add_controller(c);
        }
    }
    fn began(&self) { self.writes.set(true); self.address.set_can_target(true); self.address.set_opacity(1.0); self.redraw() }
    fn ended(&self, w: &Rc<Win>) {
        if !self.writes.replace(false) { return }
        self.address.set_can_target(false);
        self.address.set_opacity(0.0);
        w.end_picks();
        let me = Rc::downgrade(w);
        later(0.0, move || if let Some(w) = me.upgrade().filter(|w| !w.shell.typing()) { w.show_address(); w.shell.redraw() });
    }
    fn hear_window(&self) {
        // Every key comes by here before the page or a field gets it.
        let (c, l) = (gtk4::EventControllerKey::new(), self.link.clone());
        c.set_propagation_phase(gtk4::PropagationPhase::Capture);
        c.connect_key_pressed(move |_, k, code, m| if of(&l).is_some_and(|w| super::pressed(&w, k, code, m)) { glib::Propagation::Stop } else { glib::Propagation::Proceed });
        c.connect_key_released(|_, _, code, _| super::let_go(Some(code)));
        self.window.add_controller(c);
        // Where the mouse is, for the sidebar that comes when it goes to the edge.
        let (c, l) = (gtk4::EventControllerMotion::new(), self.link.clone());
        c.set_propagation_phase(gtk4::PropagationPhase::Capture);
        c.connect_motion(move |_, x, y| if let Some(w) = of(&l) {
            super::used();
            w.shell.mouse.set(Some((x, y, None)));
            if x < ui::FRAME && !w.locked.get() && w.beside() { w.side_over(true) }
        });
        let l = self.link.clone();
        c.connect_leave(move |_| if let Some(w) = of(&l) { if let Some((x, y, _)) = w.shell.mouse.get() { w.shell.mouse.set(Some((x, y, Some(Instant::now())))) } });
        self.root.add_controller(c);
        // The two buttons on the side of a mouse.
        let (c, l) = (gtk4::EventControllerLegacy::new(), self.link.clone());
        c.set_propagation_phase(gtk4::PropagationPhase::Capture);
        c.connect_event(move |_, e| {
            let Some(b) = e.downcast_ref::<gdk::ButtonEvent>().map(|b| b.button()).filter(|b| matches!(b, 8 | 9)) else { return glib::Propagation::Proceed };
            if e.event_type() == gdk::EventType::ButtonPress { let w = of(&l); later(0.0, move || app::command(if b == 8 { 20 } else { 21 }, w)) }
            glib::Propagation::Stop
        });
        self.root.add_controller(c);
        let l = self.link.clone();
        self.window.connect_is_active_notify(move |s| if let Some(w) = of(&l) {
            if s.is_active() { super::touched(w.shell.id); super::used(); app::came(&w) } else {
                super::let_go(None);
                // Another window of Aphelion takes a moment to say that it is the one now.
                later(0.3, super::maybe_left);
                // A menu of its own, or one of its questions, isn't somewhere else.
                if w.shell.menu.borrow().as_ref().is_some_and(|m| m.is_visible()) || menu::asks() { return }
                app::left(&w);
                w.end_picks();
                w.close_panels(None);
            }
        });
        let l = self.link.clone();
        self.window.connect_fullscreened_notify(move |s| if let Some(w) = of(&l) { let on = s.is_fullscreen(); if w.shell.full.replace(on) != on { w.shell.layout(); w.place() } w.shell.corners() });
        let l = self.link.clone();
        self.window.connect_maximized_notify(move |_| if let Some(w) = of(&l) { w.shell.corners(); w.shell.layout() });
        let l = self.link.clone();
        self.window.connect_close_request(move |s| {
            let Some(w) = of(&l) else { return glib::Propagation::Proceed };
            if app::windows().len() == 1 && super::downloading() && !w.shell.sure.get() {
                let (s, w) = (s.clone(), Rc::downgrade(&w));
                later(0.0, move || if let Some(w) = w.upgrade().filter(|w| w.shell.ask("Stop the download?", "A download is still running. It stops if you close Aphelion.", "Close anyway")) { w.shell.sure.set(true); s.close() });
                return glib::Propagation::Stop;
            }
            w.shell.keep_size();
            // What a private window was still getting goes with it.
            if w.private { let own = w.shell.data.borrow().clone(); super::stop_downloads(|v| v.data() == own) }
            app::closed(&w);
            glib::Propagation::Proceed
        });
        let l = self.link.clone();
        // Somebody pushed it to the edge of the screen: then its corners aren't round.
        self.window.connect_realize(move |s| if let Some(t) = s.surface().and_downcast::<gdk::Toplevel>() { let l = l.clone(); t.connect_state_notify(move |_| if let Some(w) = of(&l) { w.shell.corners() }); });
    }
    fn corners(&self) {
        let flat = self.window.is_maximized() || self.window.is_fullscreen() || self.state().intersects(gdk::ToplevelState::TILED | gdk::ToplevelState::LEFT_TILED | gdk::ToplevelState::RIGHT_TILED);
        if flat { self.root.add_css_class("flat") } else { self.root.remove_css_class("flat") }
    }
    fn top(&self) -> Option<gdk::Toplevel> { self.window.surface().and_downcast::<gdk::Toplevel>() }
    fn state(&self) -> gdk::ToplevelState { self.top().map_or(gdk::ToplevelState::empty(), |t| t.state()) }
    pub fn minimized(&self) -> bool { self.state().contains(gdk::ToplevelState::MINIMIZED) }
    pub fn active(&self) -> bool { self.window.is_active() }

    // ── drawing ──

    fn draw_root(&self, me: &Board, s: &gtk4::Snapshot) {
        let light = super::weak();
        me.snapshot_child(&self.stage.board, s);
        if self.bar.board.is_child_visible() {
            if self.lies_over.get() {
                // Over the page it has a shadow and round corners.
                let at = me.at(&self.bar.board);
                let c = graphene::Size::new(12.0, 12.0);
                let (sharp, edge) = (graphene::Size::zero(), rect(at.x, at.y, at.w, at.h));
                let shape = gsk::RoundedRect::new(edge, sharp, c, c, sharp);
                s.append_outset_shadow(&shape, &black(0.55), 4.0, 0.0, 0.0, if light { 14.0 } else { 46.0 });
                s.push_rounded_clip(&shape);
                me.snapshot_child(&self.bar.board, s);
                s.pop();
            } else { me.snapshot_child(&self.bar.board, s) }
        }
        for f in &self.floats { f.draw(me, s, light) }
        if self.covers.get() { me.snapshot_child(&self.cover.board, s) }
    }
    fn draw_stage(&self, me: &Board, s: &gtk4::Snapshot, sheet: &Sheet, busy: &Cell<bool>) {
        let (w, h) = me.size();
        if w < 1.0 || h < 1.0 { return }
        let Some(win) = self.win() else { return };
        busy.set(true);
        let got = sheet.look((w, h), me.scale(), |p| win.paint_stage(p, w, h));
        busy.set(false);
        if let Some(t) = got { s.append_texture(&t, &rect(0.0, 0.0, w, h)) }
        let trip = self.trip.borrow();
        let forth = trip.as_ref().filter(|t| !t.back);
        let picture = |t: &Trip, x: f64| { let at = R { x: t.at.x + x, ..t.at }; s.push_rounded_clip(&round(at, ui::ROUND)); s.append_texture(&t.sheet, &rect(at.x, at.y, at.w, at.h)); s.pop() };
        let shade = |at: R, a: f64, by: f64| if a > 0.0 { s.push_rounded_clip(&round(at, by)); s.append_color(&black(a), &rect(at.x, at.y, at.w, at.h)); s.pop() };
        // On the way forward the page comes over the picture of the last one, on the way back that picture goes away over the page.
        if let Some(t) = forth { picture(t, 0.0); shade(t.at, 0.32 * t.x, ui::ROUND) }
        for p in self.pages.borrow().iter().filter(|p| p.on) {
            let x = p.aside.0 * ui::ASIDE + forth.filter(|t| t.page == p.what).map_or(0.0, |t| ((1.0 - t.x) * t.wide).round());
            s.save();
            if x != 0.0 { s.translate(&graphene::Point::new(x as f32, 0.0)) }
            if p.aside.0 != 0.0 { s.push_opacity((1.0 - p.aside.0.abs()).clamp(0.0, 1.0)) }
            if p.round > 0.0 { s.push_rounded_clip(&round(p.at, p.round)) }
            me.snapshot_child(&p.what, s);
            if p.round > 0.0 { s.pop() }
            if p.aside.0 != 0.0 { s.pop() }
            s.restore();
        }
        if let Some(t) = trip.as_ref().filter(|t| t.back) { shade(t.at, 0.32 * (1.0 - t.x), ui::ROUND); picture(t, (t.x * t.wide).round()) }
        shade(r(0.0, 0.0, w, h), self.dark.get().0, 0.0);
        for g in self.grips.iter().filter(|g| g.board.parent().is_some()) { me.snapshot_child(&g.board, s) }
    }
    /// Runs in time with the screen for as long as something moves.
    fn go(&self) {
        if self.calm() || !self.window.is_mapped() { return self.stop_moving() }
        if self.moves.replace(true) { return }
        let (l, last) = (self.link.clone(), Cell::new(0i64));
        self.root.add_tick_callback(move |_, clock| {
            let Some(w) = of(&l) else { return glib::ControlFlow::Break };
            let now = clock.frame_time();
            let dt = if last.get() == 0 { 1.0 / 60.0 } else { ((now - last.get()) as f64 / 1e6).clamp(0.001, 0.05) };
            last.set(now);
            if w.shell.step(dt) { return glib::ControlFlow::Continue }
            w.shell.moves.set(false);
            glib::ControlFlow::Break
        });
    }
    fn step(&self, dt: f64) -> bool {
        // All of them, not only the first that still moves.
        let mut more = false;
        for f in &self.floats { let was = f.clear.get(); more |= f.step(dt); if was != f.clear.get() || f.away.get().0 != 0.0 { self.root.queue_draw() } }
        let mut slides = false;
        for p in self.pages.borrow_mut().iter_mut().filter(|p| p.aside != (0.0, 0.0)) {
            let (mut x, mut v) = p.aside;
            ui::swing(&mut x, &mut v, 0.0, ui::GLIDE, dt);
            p.aside = if x.abs() < 0.004 && v.abs() < 0.05 { (0.0, 0.0) } else { (x, v) };
            slides = true;
        }
        let (now, to) = self.dark.get();
        if now != to { let by = dt * 0.45 / if to > now { 0.24 } else { 0.16 }; self.dark.set((if to > now { (now + by).min(to) } else { (now - by).max(to) }, to)); slides = true }
        if slides { self.stage.board.queue_draw() }
        more || slides
    }
    /// Everything is where it belongs, at once.
    fn stop_moving(&self) {
        for f in &self.floats { let on = f.on.get(); f.away.set((if on { 0.0 } else { 1.0 }, 0.0)); f.clear.set(on as u8 as f64); f.pad.board.set_child_visible(on) }
        for p in self.pages.borrow_mut().iter_mut() { p.aside = (0.0, 0.0) }
        self.dark.set((self.dark.get().1, self.dark.get().1));
        self.root.queue_draw();
        self.stage.board.queue_draw();
    }

    // ── window ──

    pub fn show(&self, _first: bool) { self.window.present() }
    /// Linux has no way to leave a window out of pictures of the screen.
    pub fn unseen(&self, _on: bool) {}
    pub fn front(&self) { self.window.present() }
    /// Where a point of this window is in another one. A program isn't told where its windows are, so only within the same one.
    pub fn point_in(&self, other: &Shell, x: f64, y: f64) -> (f64, f64) { if self.id == other.id { (x, y) } else { (-1e6, -1e6) } }
    /// As large as `from`. The system decides where it goes.
    pub fn land_at(&self, from: &Shell, _at: (f64, f64), _to: (f64, f64)) {
        if from.window.is_maximized() || from.is_full() { return self.window.set_default_size(1320, 860) }
        let (w, h) = from.whole();
        self.window.set_default_size(w as i32, h as i32);
        self.size.set((w, h));
    }
    pub fn close(&self) { self.window.close() }
    pub fn minimize(&self) { self.window.minimize() }
    pub fn zoom(&self) { if self.window.is_maximized() { self.window.unmaximize() } else { self.window.maximize() } }
    /// As it is now, for the next time.
    fn keep_size(&self) {
        if self.private || self.is_full() { return }
        let (w, h) = (self.window.default_width(), self.window.default_height());
        app::with(|a| a.store.borrow().set("window_size", &format!("{w} {h} {}", self.window.is_maximized() as u8)).ok());
    }
    pub fn redraw(&self) { if self.typing() { self.place_address() } self.bar.again() }
    /// Only this part of the bar has changed.
    pub fn redraw_in(&self, at: R) { self.bar.again_in(at) }
    pub fn redraw_stage(&self) { self.stage.again() }
    pub fn redraw_stage_in(&self, at: R) { self.stage.again_in(at) }
    /// You asked the system for less movement, or this computer can't draw much at once.
    pub fn calm(&self) -> bool { calm() }
    /// Only the page is on screen, nothing around it.
    pub fn bare(&self) -> bool { self.is_full() }
    /// GTK draws when the screen is ready for it.
    pub fn draw_now(&self) {}
    pub fn restyle(&self) { for f in &self.floats { f.pad.again() } self.stage.again() }
    /// Where tabs start, whether Aphelion draws the window buttons, whether it is maximized.
    pub fn frame(&self) -> (f64, bool, bool) { (if ui::beside() { 8.0 } else { 12.0 }, true, self.window.is_maximized()) }
    /// The window, sidebar and all.
    pub fn whole(&self) -> (f64, f64) { self.size.get() }
    /// How wide the sidebar is when it is there. A page always has room beside it.
    pub fn wide(&self) -> f64 { self.wide.get().min(self.whole().0 - 300.0).clamp(ui::WIDE.0, ui::WIDE.2).round() }
    pub fn set_wide(&self, w: f64) { self.wide.set(w) }
    /// Where the page area begins, and how far from the left edge there is sidebar, beside the page or over it.
    pub fn side(&self) -> f64 { self.root.at(&self.stage.board).x }
    /// How far down the page area begins: under the row of tabs, when that is where they are.
    pub fn high(&self) -> f64 { self.root.at(&self.stage.board).y }
    pub fn reach(&self) -> f64 { if self.bar.board.is_child_visible() { let f = self.root.at(&self.bar.board); (f.x + f.w).max(0.0) } else { 0.0 } }
    pub fn mouse_in_side(&self) -> bool {
        // A little beside it still counts. Outside of the window nobody says where the mouse is, so for a moment it counts as well.
        self.mouse.get().is_some_and(|(x, y, left)| x < self.wide() + 16.0 && y > -10.0 && y < self.whole().1 + 10.0 && left.is_none_or(|t| x < 24.0 && t.elapsed().as_millis() < 900))
    }
    /// Puts the bar and the page area where they belong right now. The sidebar comes in from the left, and the row of tabs from above.
    pub fn stand(&self) {
        let Some(w) = self.win() else { return };
        let ((full, tall), wide, (part, slid, down)) = (self.whole(), self.wide(), w.side_now());
        let (beside, out, only, bar) = (w.beside(), part.max(slid), self.is_full(), w.high());
        let x = ((out - 1.0) * wide).round();
        // The introduction reaches up to the edge. Over it lies a strip you can't see, to move the window by.
        let solo = w.look_alone();
        let (from, high) = (if only || !beside { 0.0 } else { (part * wide).round().max(0.0) }, if solo || only || beside { 0.0 } else { (down * bar).round().max(0.0) });
        self.root.put(&self.bar.board, if solo { r(0.0, 0.0, full, 36.0) } else if beside { r(x, 0.0, wide, tall) } else { r(0.0, high - bar, full, bar) });
        self.root.put(&self.stage.board, r(from, high, full - from, tall - high));
        self.root.put(&self.cover.board, r(0.0, 0.0, full, tall));
        let gone = only || if beside && !solo { out < 0.004 } else { !solo && down < 0.004 };
        if self.bar.board.is_child_visible() == gone { self.bar.board.set_child_visible(!gone); self.root.queue_draw() }
        self.lies_over.set(beside && slid > 0.004 && part < 0.5);
    }
    pub fn stage(&self) -> (f64, f64) { let a = self.root.at(&self.stage.board); (a.w, a.h) }

    pub fn layout(&self) {
        self.stand();
        self.place_address();
        if let Some(w) = self.win() { for f in FLOATS { if self.at(f).on.get() { w.show(f) } } }
        self.redraw();
    }
    fn place_address(&self) {
        let Some(w) = self.win() else { return };
        let look = w.look();
        let a = ui::address_text(&look, self.root.at(&self.bar.board).w);
        self.bar.board.put(&self.address, r(a.x.round(), (a.y + (a.h - 18.0) / 2.0).round(), a.w, 18.0));
    }
    pub fn fullscreen(&self, on: bool) {
        if self.full.replace(on) == on { return }
        if on { self.window.fullscreen() } else { self.window.unfullscreen() }
        self.layout();
        if let Some(w) = self.win() { w.place() }
    }
    pub fn is_full(&self) -> bool { self.full.get() }

    // ── address and find ──

    /// In the address or in the find field.
    pub fn writing(&self) -> bool { self.typing() || self.seeks.get() }
    /// Every key passes Aphelion first.
    pub fn hold_return(&self, _on: bool) {}
    pub fn typing(&self) -> bool { self.writes.get() }
    pub fn address(&self) -> String { self.address.text().to_string() }
    fn write(&self, f: &gtk4::Text, t: &str) { if f.text() != t { let was = self.quiet.replace(true); f.set_text(t); self.quiet.set(was) } }
    pub fn set_address(&self, t: &str) {
        self.write(&self.address, t);
        self.address.set_placeholder_text(Some("Search or type a site"));
        self.place_address();
    }
    pub fn focus_address(&self, t: &str, hint: &str) {
        if let Some(w) = self.win() { w.side_over(true) }
        self.address.set_placeholder_text(Some(hint));
        self.write(&self.address, t);
        self.began();
        self.address.grab_focus();
        self.address.select_region(0, -1);
        self.place_address();
        self.redraw();
    }
    /// The cursor stands behind the last letter, and nothing is selected.
    pub fn at_end(&self) -> bool { self.typing() && self.address.selection_bounds().is_none() && self.address.position() == self.address.text_length() as i32 }
    /// Adds this behind what you typed, selected, so that the next letter takes its place.
    pub fn add(&self, rest: &str) {
        let mut at = self.address.text_length() as i32;
        let from = at;
        let was = self.quiet.replace(true);
        self.address.insert_text(rest, &mut at);
        // From its end to its beginning, so the field doesn't scroll away from what you typed.
        self.address.select_region(-1, from);
        self.quiet.set(was);
    }
    pub fn stop_typing(&self) { if self.typing() { GtkWindowExt::set_focus(&self.window, None::<&gtk4::Widget>); if let Some(w) = self.win() { self.ended(&w) } } }
    pub fn focus_find(&self) { self.find.grab_focus(); self.find.select_region(0, -1); self.seeks.set(true) }
    pub fn finding(&self) -> String { self.find.text().to_string() }
    /// The name of a group goes in the field, and what was there comes back when you are done.
    pub fn write_name(&self, t: &str) {
        self.kept.borrow_mut().get_or_insert(self.finding());
        self.write(&self.find, t);
    }
    pub fn stop_naming(&self) {
        if self.seeks.replace(false) { GtkWindowExt::set_focus(&self.window, None::<&gtk4::Widget>) }
        if let Some(t) = self.kept.take() { self.write(&self.find, &t) }
    }
    #[cfg(feature = "drive")]
    /// Its first letter is where the field begins, and not scrolled out of it.
    pub fn begins(&self) -> bool { self.address.compute_cursor_extents(0).0.x() > -1.0 }
    #[cfg(feature = "drive")]
    pub fn write_for_test(&self, t: &str, find: bool) { self.write(if find { &self.find } else { &self.address }, t) }
    #[cfg(feature = "drive")]
    pub fn field_for_test(&self) -> &gtk4::Text { &self.address }

    // ── panels ──

    fn at(&self, f: Float) -> &Rc<Floating> { &self.floats[f as usize] }
    pub fn float(&self, f: Float, on: bool) {
        let v = self.at(f).clone();
        let Some(w) = self.win().filter(|_| on) else {
            if v.on.get() { if self.find.parent().is_some_and(|p| p == *v.pad.board.upcast_ref::<gtk4::Widget>()) && self.seeks.replace(false) { GtkWindowExt::set_focus(&self.window, None::<&gtk4::Widget>) } v.show(false, self.calm()); self.root.queue_draw(); self.go() }
            return;
        };
        let a = w.float_now(f);
        self.root.put(&v.pad.board, a);
        if !v.on.get() {
            v.over.set(None);
            v.held.set(None);
            if let Some(at) = field_in(f) {
                self.find.set_placeholder_text(Some(if f != Float::Find { "Name" } else { "Find on this page" }));
                if let Some(old) = self.find.parent().and_downcast::<Board>().filter(|o| *o != v.pad.board) { old.drop(&self.find) }
                v.pad.board.put(&self.find, R { y: at.y + 2.0, ..at });
            }
            v.show(true, self.calm());
            self.root.queue_draw();
            self.go();
        }
        v.pad.again();
    }
    /// Draws a panel again where it is.
    pub fn refresh(&self, f: Float) { let v = self.at(f); if v.on.get() { v.pad.again() } }
    /// Any part of the window can be seen.
    pub fn seen(&self) -> bool { self.window.is_mapped() && !self.minimized() && !self.window.is_suspended() }
    /// What can be used on a panel right now.
    pub fn spots(&self, f: Float) -> Vec<Spot> { self.at(f).hits.borrow().clone() }
    /// Keys go to Aphelion first anyway.
    pub fn take_keys(&self) {}
    pub fn has_keys(&self) -> bool { false }
    /// The mouse is on it.
    pub fn over(&self, f: Float) -> bool { self.at(f).on.get() && self.at(f).over.get().is_some() }
    pub fn tip(&self, t: Option<String>) { self.bar.board.set_tooltip_text(t.as_deref()) }
    pub fn carrying(&self, on: bool) { self.root.set_cursor_from_name(on.then_some("grabbing")) }
    pub fn grip(&self, g: Grip, at: Option<R>) {
        let v = &self.grips[g as usize].board;
        match at {
            Some(at) => { v.set_cursor_from_name(Some(if at.h > at.w { "col-resize" } else { "row-resize" })); self.stage.board.put(v, at) }
            None => self.stage.board.drop(v),
        }
    }
    pub fn dim(&self, on: bool) { self.dark.set((self.dark.get().0, if on { 0.45 } else { 0.0 })); self.stage.board.queue_draw(); self.go() }
    /// A page is about to leave: its picture `p` lies where it is, over the page or, on the way forward, under it.
    pub fn sheet(&self, p: Canvas, at: R, v: &View, back: bool) { *self.trip.borrow_mut() = Some(Trip { sheet: p.0, at, page: v.widget(), wide: at.x * 2.0 + at.w, back, x: 0.0 }); self.stage.board.queue_draw() }
    /// `x`: how far it is, from 0 to 1.
    pub fn slide_sheet(&self, x: f64, _back: bool) { if let Some(t) = &mut *self.trip.borrow_mut() { t.x = x } self.stage.board.queue_draw() }
    pub fn no_sheet(&self) { if self.trip.take().is_some() { self.stage.board.queue_draw() } }
    pub fn cover(&self, on: bool) {
        self.covers.set(on);
        self.cover.board.set_child_visible(on);
        if on { self.cover.again(); self.cover.board.grab_focus(); }
        // Under it nothing of the pages is there any more, also not for a moment.
        self.stage.board.set_child_visible(!on);
        self.root.queue_draw();
    }
    #[cfg(feature = "drive")]
    pub fn seen_for_test(&self) -> Vec<(Float, f32)> { FLOATS.into_iter().filter(|f| self.at(*f).clear.get() > 0.0).map(|f| (f, self.at(f).clear.get() as f32)).collect() }
    /// The mouse on a button of a panel, or with `held` pressing it.
    #[cfg(feature = "drive")]
    pub fn point_for_test(&self, f: Float, what: &str, held: bool) {
        let Some((r, ..)) = self.spots(f).into_iter().find(|h| h.2 == what || h.1.to_string() == what) else { return };
        let (Some(w), p, at) = (self.win(), self.at(f), (r.x + r.w / 2.0, r.y + r.h / 2.0)) else { return };
        p.over.set(Some(at));
        p.held.set(held.then(|| w.float_under(f, &p.hits.borrow(), at.0, at.1)));
        p.pad.again();
    }
    #[cfg(feature = "drive")]
    pub fn press_for_test(&self, f: Float, what: &str) {
        let hits = self.spots(f);
        let Some((r, ..)) = hits.iter().find(|h| h.2 == what || h.1.to_string() == what) else { return println!("no {what} in {f:?}: {:?}", hits.iter().map(|h| h.2).collect::<Vec<_>>()) };
        if let Some(w) = self.win() { w.float_press(f, &hits, r.x + r.w / 2.0, r.y + r.h / 2.0) }
    }
    #[cfg(feature = "drive")]
    pub fn root_for_test(&self) -> &Board { &self.root }

    // ── menus and dialogs ──

    /// Opens at a point in the bar, or at the mouse.
    pub fn menu(&self, items: &[Item], at: Option<(f64, f64)>) {
        let from = self.root.at(&self.bar.board);
        let (at, right) = match at { Some((x, y)) => ((from.x + x, from.y + y), true), None => (self.mouse.get().map_or((from.x + 20.0, from.y + 20.0), |m| (m.0, m.1)), false) };
        self.open(items, at, right, false);
    }
    /// Opens upwards from this point: a button at the foot of the sidebar.
    pub fn menu_up(&self, items: &[Item], at: Option<(f64, f64)>) {
        let Some((x, y)) = at else { return self.menu(items, None) };
        let from = self.root.at(&self.bar.board);
        self.open(items, (from.x + x, from.y + y), false, true);
    }
    /// Hangs from this point with its left corner: from a folder on the bar.
    pub fn menu_from(&self, items: &[Item], at: (f64, f64)) {
        let from = self.root.at(&self.bar.board);
        self.open(items, (from.x + at.0, from.y + at.1), false, false);
    }
    fn open(&self, items: &[Item], at: (f64, f64), right: bool, up: bool) {
        crate::crash::step(&"a menu opens");
        if let Some(old) = self.menu.take() { old.popdown() }
        let l = self.link.clone();
        *self.menu.borrow_mut() = Some(menu::open(&self.root, items, at, right, up, move |cmd| if let Some(w) = of(&l) { w.chose(cmd) }));
    }
    pub fn ask(&self, title: &str, text: &str, yes: &str) -> bool { menu::ask(Some(&self.window), title, text, yes) }
    pub fn tell(&self, title: &str, text: &str) { menu::tell(Some(&self.window), title, text) }
    /// A file that ends in `kind`. None when nothing was chosen.
    pub fn pick_file(&self, kinds: &[&str]) -> Option<String> { menu::pick_file(&self.window, kinds) }
    pub fn pick_folder(&self) -> Option<String> { menu::pick_folder(&self.window) }

    // ── pages ──

    pub fn view(&self, tor: bool, profile: &crate::profile::Profile) -> View { View::make(self, tor, profile, None) }
    pub fn view_for(&self, _url: &str, tor: bool, profile: &crate::profile::Profile) -> View { self.view(tor, profile) }
    /// Starts over with nothing kept, through Tor or not.
    pub fn fresh_data(&self, tor: bool) -> Result<(), String> {
        if tor && !super::rules::guarded() { return Err("Aphelion is still starting. Try again in a few seconds.".into()) }
        let (data, way) = super::ways::private(tor).ok_or("Tor couldn’t start.")?;
        *self.data.borrow_mut() = Some(data);
        *self.way.borrow_mut() = way;
        Ok(())
    }
    /// Puts a page on the stage. None: it is still there, and nobody sees it.
    pub fn put_page(&self, what: &gtk4::Widget, at: Option<(R, f64)>) {
        let there = what.parent().is_some_and(|p| p == *self.stage.board.upcast_ref::<gtk4::Widget>());
        let Some((at, by)) = at else {
            if there { what.set_child_visible(false); for p in self.pages.borrow_mut().iter_mut().filter(|p| p.what == *what) { p.on = false; p.aside = (0.0, 0.0) } self.stage.board.queue_draw() }
            return;
        };
        if !there {
            // From another window, or from a small one of its own.
            leave_parent(what);
            self.pages.borrow_mut().retain(|p| p.what != *what);
        }
        self.stage.board.put(what, at);
        what.set_child_visible(true);
        let mut l = self.pages.borrow_mut();
        // The one that was placed last lies on top.
        let old = l.iter().position(|p| p.what == *what).map(|i| l.remove(i));
        let aside = old.map_or((0.0, 0.0), |p| p.aside);
        l.push(Page { what: what.clone(), at, round: by, aside, on: true });
        drop(l);
        self.stage.board.queue_draw();
    }
    pub fn drop_page(&self, what: &gtk4::Widget) { self.pages.borrow_mut().retain(|p| p.what != *what); self.stage.board.drop(what) }
    pub fn page_at(&self, what: &gtk4::Widget) -> Option<R> { self.pages.borrow().iter().find(|p| p.what == *what && p.on).map(|p| p.at) }
    /// It glides in from beside its place: 1 from the right, -1 from the left.
    pub fn page_aside(&self, what: &gtk4::Widget, by: f64) {
        if self.calm() { return }
        let mut l = self.pages.borrow_mut();
        match l.iter_mut().find(|p| p.what == *what) { Some(p) => p.aside = (by, 0.0), None => l.push(Page { what: what.clone(), at: R::default(), round: 0.0, aside: (by, 0.0), on: false }) }
        drop(l);
        self.go();
    }
}
/// A page can only be in one place.
pub fn leave_parent(what: &gtk4::Widget) {
    let Some(p) = what.parent() else { return };
    if let Some(b) = p.downcast_ref::<Board>() {
        b.drop(what);
        for w in app::windows() { w.shell.pages.borrow_mut().retain(|p| p.what != *what) }
    } else if let Some(w) = p.downcast_ref::<gtk4::Window>() { w.set_child(None::<&gtk4::Widget>) } else { what.unparent() }
}
fn last_size() -> Option<(i32, i32, bool)> {
    let s = app::with(|a| a.store.borrow().get("window_size"))?;
    let mut n = s.split(' ').filter_map(|n| n.parse::<i32>().ok());
    Some((n.next()?.clamp(600, 7680), n.next()?.clamp(400, 4320), n.next()? == 1))
}

// ── small windows ──

/// A small window over the main one, with one page in it and the name of its site above that.
#[derive(Clone)]
pub struct Small { window: gtk4::Window }
impl Small {
    pub fn new(shell: &Shell, v: &View, size: (f64, f64)) -> Small {
        let Some(win) = shell.win() else { return Small { window: gtk4::Window::new() } };
        let tab = win.tab_of(v);
        let peek = tab.as_ref().is_some_and(|t| t.peek.get());
        let (wide, high) = if peek { (1500.0, 1400.0) } else { (900.0, 900.0) };
        // A page may ask for anything. Smaller than this nobody can sign in, and larger it would pass for a whole window.
        let (w, h) = (size.0.clamp(400.0, wide), size.1.clamp(480.0, high));
        let window = gtk4::Window::builder().default_width(w as i32).default_height(h as i32).transient_for(&shell.window).destroy_with_parent(true).build();
        window.set_size_request(360, 400);
        let what = v.widget();
        shell.drop_page(&what);
        leave_parent(&what);
        what.set_child_visible(true);
        window.set_child(Some(&what));
        let (l, id) = (shell.link.clone(), tab.map_or(0, |t| t.id));
        let c = gtk4::EventControllerKey::new();
        c.set_propagation_phase(gtk4::PropagationPhase::Capture);
        c.connect_key_pressed({ let l = l.clone(); move |_, k, code, m| if of(&l).is_some_and(|w| super::pressed(&w, k, code, m)) { glib::Propagation::Stop } else { glib::Propagation::Proceed } });
        c.connect_key_released(|_, _, code, _| super::let_go(Some(code)));
        window.add_controller(c);
        // It goes the same way with its button as with a key.
        window.connect_close_request({ let l = l.clone(); move |_| match of(&l) { Some(w) if w.small.borrow().iter().any(|s| s.tab.id == id) => { later(0.0, move || w.shut_small(id)); glib::Propagation::Stop } _ => glib::Propagation::Proceed } });
        // As large as it gets, a page you only look at is a tab.
        window.connect_maximized_notify(move |s| if s.is_maximized() && let Some(w) = of(&l).filter(|w| w.small.borrow().iter().any(|s| s.tab.id == id && s.tab.peek.get())) { later(0.0, move || w.keep_peek()) });
        window.present();
        what.grab_focus();
        Small { window }
    }
    /// The system decides how a window leaves.
    pub fn fall(&self, _calm: bool, done: impl FnOnce() + 'static) { done() }
    pub fn name(&self, name: &str) { self.window.set_title(Some(name)) }
    #[cfg(feature = "drive")]
    pub fn called(&self) -> String { self.window.title().map(|t| t.to_string()).unwrap_or_default() }
    #[cfg(feature = "drive")]
    pub fn press_close(&self) { self.window.close() }
    pub fn is_front(&self) -> bool { self.window.is_active() }
    pub fn front(&self) { self.window.present() }
    pub fn unseen(&self, _on: bool) {}
    pub fn hide(&self, on: bool) { self.window.set_visible(!on) }
    pub fn close(&self) {
        // Its page may live on as a tab.
        self.window.set_child(None::<&gtk4::Widget>);
        self.window.destroy();
    }
}

