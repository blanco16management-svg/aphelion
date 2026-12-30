//! The Mac window around the pages: its bar, floating panels, menus and dialogs.
use super::draw::{Brush, attrs, color, ns, rect};
use super::web::{Delegate, View, store_for};
use crate::app::{self, Item};
use crate::ui::{self, R, Spot, r};
use crate::win::{FLOATS, Float, Grip, Win, field_in};
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{AllocAnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send, sel};
use objc2_app_kit::*;
use objc2_foundation::*;
use objc2_quartz_core::*;
use objc2_web_kit::*;
use std::cell::{Cell, OnceCell, RefCell};
use std::rc::{Rc, Weak};

fn s(v: &str) -> Retained<NSString> { NSString::from_str(v) }
type Link = OnceCell<Weak<Win>>;

/// The picture of a page that slides away, the shadow over the one below, and the page itself. `wide`: how far there is to go.
struct Sheet { sheet: Retained<CALayer>, dark: Retained<CALayer>, page: Retained<CALayer>, wide: f64 }

pub struct Shell {
    trip: RefCell<Option<Sheet>>,
    pub window: Retained<NSWindow>,
    pub bar: Retained<Bar>,
    pub stage: Retained<Panel>,
    pub address: Retained<NSTextField>,
    /// The text field for panels. `kept`: what you looked for on a page, while the name of a group is in it.
    pub find: Retained<NSTextField>,
    kept: RefCell<Option<String>>,
    pub delegate: Retained<Delegate>,
    pub data: RefCell<Retained<WKWebsiteDataStore>>,
    /// The name this window has in Tor, when it uses that.
    pub way: RefCell<String>,
    pub private: bool,
    floats: [Floating; FLOATS.len()],
    cover: Retained<Panel>,
    /// Darkens the page while you look at another one over it.
    shade: OnceCell<Retained<CALayer>>,
    grips: [Retained<GripView>; 4],
    /// How wide the sidebar is, its shadow while it lies over the page, and the edge the mouse goes to when it is hidden.
    wide: Cell<f64>,
    lee: Retained<Base>,
    edge: Retained<Edge>,
    pub escapes: Cell<(u8, f64)>,
}

impl Shell {
    pub fn new(private: bool) -> Shell {
        let mtm = MainThreadMarker::new().expect("main thread");
        let style = NSWindowStyleMask::Titled | NSWindowStyleMask::Closable | NSWindowStyleMask::Miniaturizable | NSWindowStyleMask::Resizable | NSWindowStyleMask::FullSizeContentView;
        let window = unsafe { NSWindow::initWithContentRect_styleMask_backing_defer(NSWindow::alloc(mtm), rect(0.0, 0.0, 1320.0, 860.0), style, NSBackingStoreType::Buffered, false) };
        unsafe { window.setReleasedWhenClosed(false) };
        window.setTitlebarAppearsTransparent(true);
        window.setTitleVisibility(NSWindowTitleVisibility::Hidden);
        window.setMinSize(NSSize::new(600.0, 400.0));
        window.setAppearance(NSAppearance::appearanceNamed(unsafe { NSAppearanceNameDarkAqua }).as_deref());
        window.setBackgroundColor(Some(&color((0.035, 0.04, 0.052, 1.0))));
        window.setTabbingMode(NSWindowTabbingMode::Disallowed);
        window.setTitle(&s(if private { "Aphelion Private" } else { "Aphelion" }));
        window.center();
        if !private { window.setFrameAutosaveName(&s("main")); }
        // macOS keeps a picture of a window it may have to bring back, and that would be on the disk.
        window.setRestorable(false);
        let root = window.contentView().unwrap();
        root.setWantsLayer(true);
        let size = root.bounds().size;
        let wide = NSAutoresizingMaskOptions::ViewWidthSizable;
        let bar = Bar::new(mtm);
        let tall = NSAutoresizingMaskOptions::ViewHeightSizable;
        bar.setFrame(rect(0.0, 0.0, ui::WIDE.1, size.height));
        bar.setAutoresizingMask(tall);
        let panel = |k: Kind| Panel::new(mtm, k);
        let stage = panel(Kind::Stage);
        stage.setFrame(rect(ui::WIDE.1, 0.0, size.width - ui::WIDE.1, size.height));
        stage.setAutoresizingMask(wide | NSAutoresizingMaskOptions::ViewHeightSizable);
        let address = field(mtm, "");
        bar.addSubview(&address);
        let cover = panel(Kind::Cover);
        let floats = FLOATS.map(|f| Floating::new(mtm, f));
        let find = field(mtm, "Find on this page");
        let lee = Base::new(mtm, true);
        lee.setHidden(true);
        lee.setWantsLayer(true);
        if let Some(l) = lee.layer() { l.setShadowOpacity(0.55); l.setShadowRadius(26.0); l.setShadowOffset(NSSize::new(4.0, 0.0)); }
        let edge = Edge::new(mtm);
        edge.setFrame(rect(0.0, 0.0, ui::FRAME, size.height));
        edge.setAutoresizingMask(tall);
        root.addSubview(&stage);
        root.addSubview(&edge);
        root.addSubview(&lee);
        root.addSubview(&bar);
        for f in &floats { root.addSubview(&f.base) }
        let full = |v: &Panel| {
            v.setFrame(root.bounds());
            v.setAutoresizingMask(wide | NSAutoresizingMaskOptions::ViewHeightSizable);
        };
        full(&cover);
        let delegate = Delegate::new(mtm);
        unsafe {
            address.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
            find.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        }
        window.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        let grips = [GripView::new(mtm, Grip::Split), GripView::new(mtm, Grip::Dev), GripView::new(mtm, Grip::Chat), GripView::new(mtm, Grip::Side)];
        Shell { trip: RefCell::default(), window, bar, stage, address, find, kept: RefCell::default(), delegate, data: RefCell::new(store_for(private, mtm)), way: RefCell::default(), private, floats, cover, shade: OnceCell::new(), grips, wide: Cell::new(app::pref("side_width").parse().unwrap_or(ui::WIDE.1)), lee, edge, escapes: Cell::new((0, 0.0)) }
    }
    pub fn bind(&self, w: &Rc<Win>) {
        let me = || Rc::downgrade(w);
        let _ = self.bar.ivars().win.set(me());
        let _ = self.edge.ivars().set(me());
        for p in [&self.stage, &self.cover].into_iter().chain(self.floats.iter().map(|f| &f.panel)) { let _ = p.ivars().win.set(me()); }
        for g in &self.grips { let _ = g.ivars().1.set(me()); }
        self.delegate.bind(me());
        self.layout();
    }
    fn mtm(&self) -> MainThreadMarker { self.window.mtm() }

    // ── window ──

    /// It rises into its place, unless it is the first one: that one shouldn't keep you waiting. Its size stays the same, so nothing in it has work to do.
    pub fn show(&self, first: bool) {
        #[cfg(feature = "drive")]
        if super::unseen() { return self.behind() }
        if first || self.calm() { return self.window.makeKeyAndOrderFront(None) }
        let to = self.window.frame();
        self.window.setAlphaValue(0.0);
        self.window.setFrameOrigin(NSPoint::new(to.origin.x, to.origin.y - 18.0));
        self.window.makeKeyAndOrderFront(None);
        glide(&self.window, 0.3, (0.2, 1.15, 0.35, 1.0), to, 1.0, || {});
    }
    /// Leaves the window out of screenshots and shared screens.
    pub fn unseen(&self, on: bool) { self.window.setSharingType(if on { NSWindowSharingType::None } else { NSWindowSharingType::ReadOnly }) }
    pub fn front(&self) {
        #[cfg(feature = "drive")]
        if super::unseen() { return self.behind() }
        self.window.makeKeyAndOrderFront(None);
    }
    /// Test builds, for measuring on a Mac that somebody works on: the window is there and draws, but nobody sees it and no click lands in it.
    #[cfg(feature = "drive")]
    fn behind(&self) {
        // "far": beside every screen instead of see-through, for pictures of what would be seen.
        let far = std::env::var("APHELION_UNSEEN").is_ok_and(|v| v == "far");
        self.window.setAlphaValue(if far { 1.0 } else { 0.0 });
        self.window.setIgnoresMouseEvents(true);
        if far { self.window.setFrameOrigin(NSPoint::new(-9000.0, -9000.0)) }
        self.window.orderBack(None);
        if far { self.window.setFrameOrigin(NSPoint::new(-9000.0, -9000.0)) }
    }
    /// Where a point of this window is on the screen, both from the top left of the window.
    fn on_screen(&self, x: f64, y: f64) -> NSPoint { let f = self.window.frame(); NSPoint::new(f.origin.x + x, f.origin.y + f.size.height - y) }
    /// The same point, from the top left of another window.
    pub fn point_in(&self, other: &Shell, x: f64, y: f64) -> (f64, f64) { let (p, o) = (self.on_screen(x, y), other.on_screen(0.0, 0.0)); (p.x - o.x, o.y - p.y) }
    /// As large as `from`, with its own point `to` where `at` is in that window. All of it stays on the screen.
    pub fn land_at(&self, from: &Shell, at: (f64, f64), to: (f64, f64)) {
        let p = from.on_screen(at.0, at.1);
        let screen = NSScreen::screens(self.mtm()).into_iter().find(|s| inside(s.frame(), p)).or_else(|| from.window.screen());
        let room = screen.map_or(from.window.frame(), |s| s.visibleFrame());
        let size = if from.frame().2 || from.window.isZoomed() { NSSize::new(1320.0, 860.0) } else { from.window.frame().size };
        let (w, h) = (size.width.min(room.size.width), size.height.min(room.size.height));
        let x = (p.x - to.0).min(room.origin.x + room.size.width - w).max(room.origin.x);
        let y = (p.y + to.1 - h).min(room.origin.y + room.size.height - h).max(room.origin.y);
        self.window.setFrame_display(rect(x, y, w, h), false);
    }
    pub fn close(&self) { self.window.close(); }
    pub fn minimize(&self) { self.window.performMiniaturize(None); }
    pub fn zoom(&self) { self.window.performZoom(None); }
    pub fn redraw(&self) { self.bar.setNeedsDisplay(true); }
    /// Only this part of the bar has changed.
    pub fn redraw_in(&self, at: R) { self.bar.setNeedsDisplayInRect(ns(at)); }
    pub fn redraw_stage(&self) { self.stage.setNeedsDisplay(true); }
    pub fn redraw_stage_in(&self, at: R) { self.stage.setNeedsDisplayInRect(ns(at)); }
    /// You asked the system for less movement.
    pub fn calm(&self) -> bool { calm() }
    /// Only the page is on screen, nothing around it. WebKit has a window of its own for that.
    pub fn bare(&self) -> bool { false }
    pub fn draw_now(&self) { self.bar.displayIfNeeded(); }
    pub fn restyle(&self) {
        for p in self.floats.iter().map(|f| &f.panel).chain([&self.stage]) { p.setNeedsDisplay(true); }
    }
    /// Where tabs start, whether Aphelion draws the window buttons, whether it is maximized.
    pub fn frame(&self) -> (f64, bool, bool) {
        // Pictures for the Microsoft Store show the window as it is on Windows.
        #[cfg(feature = "drive")]
        if std::env::var_os("APHELION_FRAME").is_some() { return (8.0, true, false) }
        let whole = self.window.styleMask().contains(NSWindowStyleMask::FullScreen);
        (if whole { 8.0 } else { 84.0 } + if ui::beside() { 0.0 } else { 4.0 }, false, whole)
    }
    /// The window, sidebar and all.
    pub fn whole(&self) -> (f64, f64) { let b = self.window.contentView().map_or(NSSize::new(0.0, 0.0), |v| v.bounds().size); (b.width, b.height) }
    /// How wide the sidebar is when it is there. A page always has room beside it.
    pub fn wide(&self) -> f64 { self.wide.get().min(self.whole().0 - 300.0).clamp(ui::WIDE.0, ui::WIDE.2).round() }
    pub fn set_wide(&self, w: f64) { self.wide.set(w) }
    /// Where the page area begins, and how far from the left edge there is sidebar, beside the page or over it.
    pub fn side(&self) -> f64 { self.stage.frame().origin.x }
    /// How far down the page area begins: under the row of tabs, when that is where they are.
    pub fn high(&self) -> f64 { let f = self.stage.frame(); (self.whole().1 - f.origin.y - f.size.height).max(0.0) }
    pub fn reach(&self) -> f64 { let f = self.bar.frame(); if self.bar.isHidden() { 0.0 } else { (f.origin.x + f.size.width).max(0.0) } }
    pub fn mouse_in_side(&self) -> bool {
        let p = self.window.mouseLocationOutsideOfEventStream();
        // A little beside it still counts, also past the edge of the screen's side.
        p.x > -60.0 && p.x < self.wide() + 16.0 && p.y > -10.0 && p.y < self.whole().1 + 10.0
    }
    /// Puts the bar and the page area where they belong right now. The sidebar comes in from the left, and the row of tabs from above.
    pub fn stand(&self) {
        let Some(w) = self.bar.win() else { return };
        let ((full, tall), wide, (part, slid, down)) = (self.whole(), self.wide(), w.side_now());
        let (beside, out) = (w.beside(), part.max(slid));
        let x = ((out - 1.0) * wide).round();
        let set = |v: &NSView, to: NSRect| if v.frame() != to { v.setFrame(to) };
        let grows = if beside { NSAutoresizingMaskOptions::ViewHeightSizable } else { NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewMinYMargin };
        if self.bar.autoresizingMask() != grows { self.bar.setAutoresizingMask(grows) }
        // The introduction reaches up to the edge. Over it lies a strip you can't see, to move the window by.
        let (solo, bar) = (w.look_alone(), w.high());
        let (from, high) = ((part * wide).round().max(0.0), if solo { 0.0 } else { (down * bar).round().max(0.0) });
        set(&self.bar, if solo { rect(0.0, tall - 36.0, full, 36.0) } else if beside { rect(x, 0.0, wide, tall) } else { rect(0.0, tall - high, full, bar) });
        set(&self.stage, rect(from, 0.0, full - from, tall - high));
        let gone = if beside { out < 0.004 } else { down < 0.004 };
        if self.bar.isHidden() != gone { self.bar.setHidden(gone) }
        // Over the page it has a shadow and round corners.
        let over = beside && slid > 0.004 && part < 0.5;
        if self.lee.isHidden() == over { self.lee.setHidden(!over) }
        if over {
            set(&self.lee, rect(x, 0.0, wide, tall));
            if let Some(l) = self.lee.layer() { l.setShadowPath(Some(&*unsafe { objc2_core_graphics::CGPath::with_rounded_rect(self.lee.bounds(), 12.0, 12.0, std::ptr::null()) })) }
        }
        if let Some(l) = self.bar.layer() {
            l.setMaskedCorners(CACornerMask::LayerMaxXMinYCorner | CACornerMask::LayerMaxXMaxYCorner);
            l.setCornerRadius(if over { 12.0 } else { 0.0 });
            l.setMasksToBounds(over);
        }
        self.lights(if beside { x } else { 0.0 }, beside && gone);
    }
    /// The three buttons of the window go along with the sidebar.
    fn lights(&self, x: f64, gone: bool) {
        let whole = self.frame().2;
        for (i, b) in [NSWindowButton::CloseButton, NSWindowButton::MiniaturizeButton, NSWindowButton::ZoomButton].into_iter().enumerate() {
            if let Some(b) = self.window.standardWindowButton(b) {
                let h = unsafe { b.superview() }.map_or(28.0, |v| v.bounds().size.height);
                let to = NSPoint::new(16.0 + 20.0 * i as f64 + if whole { 0.0 } else { x }, h - 22.0 - b.frame().size.height / 2.0);
                if b.frame().origin != to { b.setFrameOrigin(to) }
                let gone = gone && !whole;
                if b.isHidden() != gone { b.setHidden(gone) }
            }
        }
    }
    pub fn stage(&self) -> (f64, f64) { let b = self.stage.bounds().size; (b.width, b.height) }

    pub fn layout(&self) {
        self.stand();
        self.place_address();
        if let Some(w) = self.bar.win() { for f in FLOATS { if self.at(f).on() { w.show(f) } } }
        self.redraw();
    }
    fn place_address(&self) {
        let Some(w) = self.bar.win() else { return };
        let look = w.look();
        self.address.setHidden(look.alone);
        // Until you type, Aphelion writes the words itself, beside the shield. The field stays, for VoiceOver.
        self.address.setAlphaValue(if self.typing() { 1.0 } else { 0.0 });
        let a = ui::address_text(&look, self.bar.bounds().size.width);
        let f = rect(a.x, a.y + (a.h - 18.0) / 2.0, a.w, 18.0);
        if self.address.frame() != f { self.address.setFrame(f) }
    }

    // ── address and find ──

    /// In the address or in the find field.
    pub fn writing(&self) -> bool { self.typing() || self.find.currentEditor().is_some() }
    /// Only Windows needs this: here every key passes Aphelion first.
    pub fn hold_return(&self, _on: bool) {}
    pub fn typing(&self) -> bool { self.address.currentEditor().is_some() }
    pub fn address(&self) -> String { self.address.stringValue().to_string() }
    pub fn set_address(&self, t: &str) {
        self.address.setStringValue(&s(t));
        invite(&self.address, "Search or type a site");
        self.place_address();
    }
    pub fn focus_address(&self, t: &str, hint: &str) {
        if let Some(w) = self.bar.win() { w.side_over(true) }
        invite(&self.address, hint);
        self.address.setHidden(false);
        self.address.setStringValue(&s(t));
        self.window.makeFirstResponder(Some(&self.address));
        unsafe { self.address.selectText(None) };
        self.place_address();
        self.redraw();
    }
    fn editor(&self) -> Option<Retained<NSTextView>> { self.address.currentEditor()?.downcast::<NSTextView>().ok() }
    /// The cursor stands behind the last letter, and nothing is being put together, as in Japanese or for an accent.
    pub fn at_end(&self) -> bool {
        self.editor().is_some_and(|e| { let at = NSText::selectedRange(&e); !NSTextInputClient::hasMarkedText(&*e) && at.length == 0 && at.location == e.string().length() })
    }
    /// Adds this behind what you typed, selected. It can be undone like anything else.
    pub fn add(&self, rest: &str) {
        let (Some(e), rest) = (self.editor(), s(rest)) else { return };
        let at = NSRange::new(e.string().length(), 0);
        if !e.shouldChangeTextInRange_replacementString(at, Some(&rest)) { return }
        e.replaceCharactersInRange_withString(at, &rest);
        e.didChangeText();
        e.setSelectedRange(NSRange::new(at.location, rest.length()));
    }
    pub fn stop_typing(&self) { if self.typing() { self.window.makeFirstResponder(None); } }
    pub fn focus_find(&self) { self.window.makeFirstResponder(Some(&self.find)); }
    pub fn finding(&self) -> String { self.find.stringValue().to_string() }
    /// The name of a group goes in the field, and what was there comes back when you are done.
    pub fn write_name(&self, t: &str) {
        self.kept.borrow_mut().get_or_insert(self.finding());
        self.find.setStringValue(&s(t));
    }
    pub fn stop_naming(&self) {
        if self.find.currentEditor().is_some() { self.window.makeFirstResponder(None); }
        if let Some(t) = self.kept.take() { self.find.setStringValue(&s(&t)) }
    }

    // ── panels ──

    fn at(&self, f: Float) -> &Floating { &self.floats[f as usize] }
    pub fn float(&self, f: Float, on: bool) {
        let v = self.at(f);
        let Some(w) = self.bar.win().filter(|_| on) else { return v.show(false) };
        let a = w.float_now(f);
        let h = self.whole().1;
        v.place(rect(a.x, h - a.y - a.h, a.w, a.h));
        if !v.on() {
            v.panel.ivars().over.set(None);
            v.panel.ivars().held.set(None);
            if let Some(at) = field_in(f) {
                self.find.setFrame(ns(R { y: at.y + 2.0, ..at }));
                invite(&self.find, if f != Float::Find { "Name" } else { "Find on this page" });
                v.panel.addSubview(&self.find);
            }
        }
        v.show(true);
        v.panel.setNeedsDisplay(true);
    }
    /// Draws a panel again where it is.
    pub fn refresh(&self, f: Float) { let v = self.at(f); if v.on() { v.panel.setNeedsDisplay(true) } }
    /// Any part of the window can be seen.
    pub fn seen(&self) -> bool { self.window.occlusionState().contains(NSWindowOcclusionState::Visible) }
    /// What can be used on a panel right now.
    pub fn spots(&self, f: Float) -> Vec<Spot> { self.at(f).panel.ivars().hits.borrow().clone() }
    /// Keys go to Aphelion first anyway.
    pub fn take_keys(&self) {}
    pub fn has_keys(&self) -> bool { false }
    /// The mouse is on it.
    pub fn over(&self, f: Float) -> bool { self.at(f).on() && self.at(f).panel.ivars().over.get().is_some() }
    pub fn tip(&self, t: Option<String>) { self.bar.setToolTip(t.map(|t| s(&t)).as_deref()); }
    pub fn carrying(&self, on: bool) { if on { NSCursor::closedHandCursor().set() } else { NSCursor::arrowCursor().set() } }
    pub fn grip(&self, g: Grip, at: Option<R>) {
        let v = &self.grips[g as usize];
        match at {
            Some(at) => {
                v.setFrame(ns(at));
                self.stage.addSubview(v);
                self.window.invalidateCursorRectsForView(v);
            }
            None => v.removeFromSuperview(),
        }
    }
    pub fn dim(&self, on: bool) {
        self.stage.setWantsLayer(true);
        let Some(under) = self.stage.layer() else { return };
        // A layer and no view, so the mouse goes right through it. It lies over the pages, whichever comes later.
        let l = self.shade.get_or_init(|| {
            let l = CALayer::new();
            l.setBackgroundColor(Some(&color((0.0, 0.0, 0.0, 1.0)).CGColor()));
            l.setOpacity(0.0);
            l.setZPosition(1000.0);
            l.setAutoresizingMask(CAAutoresizingMask::LayerWidthSizable | CAAutoresizingMask::LayerHeightSizable);
            under.addSublayer(&l);
            l
        });
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        l.setFrame(under.bounds());
        CATransaction::commit();
        CATransaction::begin();
        CATransaction::setAnimationDuration(if self.calm() { 0.0 } else if on { 0.24 } else { 0.16 });
        l.setOpacity(if on { 0.45 } else { 0.0 });
        CATransaction::commit();
    }
    /// A page is about to leave: its picture `p` lies where it is, over the page or, on the way forward, under it.
    pub fn sheet(&self, p: Retained<NSImage>, at: R, v: &View, back: bool) {
        self.stage.setWantsLayer(true);
        let (Some(under), Some(page)) = (self.stage.layer(), v.web.layer()) else { return };
        let (sheet, dark) = (CALayer::new(), CALayer::new());
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        for l in [&sheet, &dark] { l.setFrame(page.frame()); l.setCornerRadius(ui::ROUND); l.setMasksToBounds(true); under.addSublayer(l) }
        unsafe { sheet.setContents(Some(&p)) };
        dark.setBackgroundColor(Some(&color((0.0, 0.0, 0.0, 1.0)).CGColor()));
        dark.setOpacity(0.0);
        // The pages themselves are at 0. Below that is what the stage draws, so on the way forward the page goes up instead.
        (if back { [(&dark, 900.0), (&sheet, 901.0)] } else { [(&sheet, 898.0), (&dark, 899.0)] }).into_iter().for_each(|(l, z)| l.setZPosition(z));
        if !back { page.setZPosition(900.0) }
        *self.trip.borrow_mut() = Some(Sheet { sheet, dark, page, wide: at.x * 2.0 + at.w });
        self.slide_sheet(0.0, back);
        CATransaction::commit();
    }
    /// `x`: how far it is, from 0 to 1.
    pub fn slide_sheet(&self, x: f64, back: bool) {
        let q = self.trip.borrow();
        let Some(q) = &*q else { return };
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        let to = |x: f64| CATransform3D::new_translation((x * q.wide).round(), 0.0, 0.0);
        if back { q.sheet.setTransform(to(x)); q.dark.setOpacity(0.32 * (1.0 - x) as f32) } else { q.page.setTransform(to(1.0 - x)); q.dark.setOpacity(0.32 * x as f32) }
        CATransaction::commit();
    }
    pub fn no_sheet(&self) {
        let Some(q) = self.trip.take() else { return };
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        q.page.setTransform(CATransform3D::new_scale(1.0, 1.0, 1.0));
        q.page.setZPosition(0.0);
        q.sheet.removeFromSuperlayer();
        q.dark.removeFromSuperlayer();
        CATransaction::commit();
    }
    pub fn cover(&self, on: bool) {
        if on {
            let root = self.window.contentView().unwrap();
            self.cover.setFrame(root.bounds());
            root.addSubview(&self.cover);
            self.window.makeFirstResponder(Some(&self.cover));
        } else {
            self.cover.removeFromSuperview();
        }
    }
    /// A panel covers this point (from the window's bottom left).
    pub fn covered(&self, p: NSPoint) -> bool {
        self.floats.iter().any(|v| v.on() && inside(v.base.frame(), p))
    }
    /// Which panels can be seen, and how clearly at this moment.
    #[cfg(feature = "drive")]
    pub fn seen_for_test(&self) -> Vec<(Float, f32)> {
        FLOATS.into_iter().filter(|f| !self.at(*f).base.isHidden()).map(|f| (f, self.at(f).base.layer().and_then(|l| unsafe { l.presentationLayer() }).map_or(-1.0, |l| l.opacity()))).collect()
    }
    /// The mouse on a button of a panel, or with `held` pressing it.
    #[cfg(feature = "drive")]
    pub fn point_for_test(&self, f: Float, what: &str, held: bool) {
        let Some((r, ..)) = self.spots(f).into_iter().find(|h| h.2 == what || h.1.to_string() == what) else { return };
        let (Some(w), p, at) = (self.bar.win(), self.at(f).panel.ivars(), (r.x + r.w / 2.0, r.y + r.h / 2.0)) else { return };
        p.over.set(Some(at));
        p.held.set(held.then(|| w.float_under(f, &p.hits.borrow(), at.0, at.1)));
        self.at(f).panel.setNeedsDisplay(true);
    }
    #[cfg(feature = "drive")]
    pub fn press_for_test(&self, f: Float, what: &str) {
        let hits = self.spots(f);
        let Some((r, ..)) = hits.iter().find(|h| h.2 == what || h.1.to_string() == what) else { return println!("no {what} in {f:?}: {:?}", hits.iter().map(|h| h.2).collect::<Vec<_>>()) };
        if let Some(w) = self.bar.win() { w.float_press(f, &hits, r.x + r.w / 2.0, r.y + r.h / 2.0) }
    }
    #[cfg(feature = "drive")]
    pub fn panels(&self) -> Vec<Retained<NSView>> {
        self.floats.iter().filter(|f| f.on()).map(|f| &f.panel).chain([&self.cover]).map(|p| p.clone().into_super()).chain(self.grips.iter().map(|g| g.clone().into_super())).collect()
    }

    // ── menus and dialogs ──

    /// Opens at a point in the bar, or at the mouse.
    pub fn menu(&self, items: &[Item], at: Option<(f64, f64)>) {
        let m = build(items, &self.bar);
        let p = at.map_or_else(|| self.bar.convertPoint_fromView(self.window.mouseLocationOutsideOfEventStream(), None), |(x, y)| NSPoint::new(x - m.size().width, y));
        self.pop(&m, p);
    }
    /// Opens upwards from this point: a button at the foot of the sidebar.
    pub fn menu_up(&self, items: &[Item], at: Option<(f64, f64)>) {
        let Some((x, y)) = at else { return self.menu(items, None) };
        let m = build(items, &self.bar);
        self.pop(&m, NSPoint::new(x, y - m.size().height));
    }
    /// Hangs from this point with its left corner: from a folder on the bar.
    pub fn menu_from(&self, items: &[Item], at: (f64, f64)) { self.pop(&build(items, &self.bar), NSPoint::new(at.0, at.1)) }
    /// Until it closes, the menu goes round in a loop of its own in here, and everything else of Aphelion goes on: the bar is drawn, pages
    /// open tabs. So whoever calls this must not have anything borrowed.
    fn pop(&self, m: &NSMenu, p: NSPoint) {
        crate::crash::step(&"a menu opens");
        // Nobody could close a real one in a test. This goes round in the same way for a moment.
        #[cfg(feature = "drive")]
        {
            println!("opened {:?}", m.itemArray().iter().map(|i| i.title().to_string()).filter(|t| !t.is_empty()).collect::<Vec<_>>());
            self.redraw();
            let _ = p;
            let from = std::time::Instant::now();
            while from.elapsed().as_secs_f64() < 0.5 {
                NSRunLoop::currentRunLoop().runMode_beforeDate(unsafe { NSEventTrackingRunLoopMode }, &NSDate::dateWithTimeIntervalSinceNow(0.05));
            }
            println!("closed");
            crate::crash::step(&"the menu closes");
        }
        #[cfg(not(feature = "drive"))]
        m.popUpMenuPositioningItem_atLocation_inView(None, p, Some(&self.bar));
        crate::crash::step(&"the menu closes");
    }
    pub fn ask(&self, title: &str, text: &str, yes: &str) -> bool {
        let p = alert(self.mtm(), title, text);
        p.addButtonWithTitle(&s(yes));
        p.addButtonWithTitle(ns_string!("Cancel"));
        p.runModal() == NSAlertFirstButtonReturn
    }
    pub fn tell(&self, title: &str, text: &str) { alert(self.mtm(), title, text).runModal(); }
    /// A file that ends in `kind`. None when nothing was chosen.
    pub fn pick_file(&self, kinds: &[&str]) -> Option<String> {
        let p = NSOpenPanel::openPanel(self.mtm());
        p.setCanChooseFiles(true);
        p.setCanChooseDirectories(false);
        #[allow(deprecated)]
        p.setAllowedFileTypes(Some(&objc2_foundation::NSArray::from_retained_slice(&kinds.iter().map(|k| s(k)).collect::<Vec<_>>())));
        (p.runModal() == NSModalResponseOK).then(|| p.URLs().firstObject().and_then(|u| u.path()).map(|p| p.to_string())).flatten()
    }
    pub fn pick_folder(&self) -> Option<String> {
        let p = NSOpenPanel::openPanel(self.mtm());
        p.setCanChooseDirectories(true);
        p.setCanChooseFiles(false);
        p.setCanCreateDirectories(true);
        (p.runModal() == NSModalResponseOK).then(|| p.URLs().firstObject().and_then(|u| u.path()).map(|p| p.to_string())).flatten()
    }

    // ── pages ──

    pub fn view(&self, tor: bool, profile: &crate::profile::Profile) -> View { View::make(self, tor, profile, None, false) }
    /// The same for a tab that goes to `url`, which may be a page of an extension.
    pub fn view_for(&self, url: &str, tor: bool, profile: &crate::profile::Profile) -> View { match super::ext::setting(url).filter(|_| !tor && profile.route != crate::profile::Route::Tor) { Some(c) => View::make(self, tor, profile, Some(&c), true), None => self.view(tor, profile) } }
    /// Starts over with an empty private data store, through Tor or not.
    pub fn fresh_data(&self, tor: bool) -> Result<(), String> {
        if tor && app::with(|a| a.plat.guard.borrow().is_none()) { return Err("Aphelion is still starting. Try again in a few seconds.".into()) }
        let data = store_for(true, self.mtm());
        let way = if tor { super::tor::route(&data).ok_or("Tor couldn’t start.")? } else { String::new() };
        *self.way.borrow_mut() = way;
        *self.data.borrow_mut() = data;
        Ok(())
    }
}

/// A small window over the main one, with one page in it and the name of its site above that. It moves along with the main one.
#[derive(Clone)]
pub struct Small { window: Retained<NSWindow>, main: Retained<NSWindow> }
impl Small {
    pub fn new(shell: &Shell, v: &View, size: (f64, f64)) -> Small {
        let (mtm, main) = (shell.mtm(), shell.window.clone());
        let over = main.frame();
        let room = main.screen().map_or(over, |s| s.visibleFrame());
        let peek = shell.bar.win().and_then(|w| w.tab_of(v)).is_some_and(|t| t.peek.get());
        let (wide, high) = if peek { (1500.0, 1400.0) } else { (900.0, 900.0) };
        // A page may ask for anything. Smaller than this nobody can sign in, and larger it would pass for a whole window.
        let (w, h) = (size.0.clamp(400.0, wide).min(room.size.width - 40.0), size.1.clamp(480.0, high).min(room.size.height - 60.0));
        let style = NSWindowStyleMask::Titled | NSWindowStyleMask::Closable | NSWindowStyleMask::Resizable;
        let window = unsafe { NSWindow::initWithContentRect_styleMask_backing_defer(NSWindow::alloc(mtm), rect(0.0, 0.0, w, h), style, NSBackingStoreType::Buffered, false) };
        unsafe { window.setReleasedWhenClosed(false) };
        window.setAppearance(NSAppearance::appearanceNamed(unsafe { NSAppearanceNameDarkAqua }).as_deref());
        window.setTabbingMode(NSWindowTabbingMode::Disallowed);
        window.setMinSize(NSSize::new(360.0, 400.0));
        window.setRestorable(false);
        let all = window.frame().size;
        let mid = |from: f64, long: f64, own: f64, low: f64, most: f64| (from + (long - own) / 2.0).min(low + most - own).max(low);
        window.setFrameOrigin(NSPoint::new(mid(over.origin.x, over.size.width, all.width, room.origin.x, room.size.width), mid(over.origin.y, over.size.height, all.height, room.origin.y, room.size.height)));
        let root = window.contentView().unwrap();
        // As a tab it had round corners.
        if let Some(l) = v.web.layer() { l.setCornerRadius(0.0); l.setMasksToBounds(false) }
        v.web.setFrame(root.bounds());
        v.web.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable);
        root.addSubview(&v.web);
        window.setInitialFirstResponder(Some(&v.web));
        window.setDelegate(Some(ProtocolObject::from_ref(&*shell.delegate)));
        let me = Small { window, main };
        if !shell.calm() {
            // It rises from just below, a little too far, and settles. Its size stays the same, so the page has nothing to do for it.
            let to = me.window.frame();
            me.window.setAlphaValue(0.0);
            me.window.setFrameOrigin(NSPoint::new(to.origin.x, to.origin.y - 34.0));
            me.hide(false);
            glide(&me.window, 0.36, (0.2, 1.25, 0.35, 1.0), to, 1.0, || {});
        } else { me.hide(false) }
        me
    }
    /// It drops out of sight, and only then `done` closes it.
    pub fn fall(&self, calm: bool, done: impl FnOnce() + 'static) {
        if calm { return done() }
        let mut to = self.window.frame();
        to.origin.y -= 22.0;
        // Nothing in it can be pressed any more.
        self.window.setIgnoresMouseEvents(true);
        let done = Cell::new(Some(done));
        glide(&self.window, 0.17, (0.4, 0.0, 1.0, 1.0), to, 0.0, move || if let Some(f) = done.take() { f() });
    }
    pub fn name(&self, name: &str) { self.window.setTitle(&s(name)); }
    pub fn window(&self) -> &NSWindow { &self.window }
    #[cfg(feature = "drive")]
    pub fn called(&self) -> String { self.window.title().to_string() }
    #[cfg(feature = "drive")]
    pub fn press_close(&self) { self.window.performClose(None) }
    pub fn is_front(&self) -> bool { self.window.isKeyWindow() }
    pub fn front(&self) { self.window.makeKeyAndOrderFront(None); }
    pub fn unseen(&self, on: bool) { self.window.setSharingType(if on { NSWindowSharingType::None } else { NSWindowSharingType::ReadOnly }) }
    pub fn hide(&self, on: bool) {
        if on { self.main.removeChildWindow(&self.window); self.window.orderOut(None) } else { unsafe { self.main.addChildWindow_ordered(&self.window, NSWindowOrderingMode::Above) } }
    }
    pub fn close(&self) {
        self.main.removeChildWindow(&self.window);
        self.window.close();
        self.window.setDelegate(None);
    }
}

pub fn inside(r: NSRect, p: NSPoint) -> bool { p.x >= r.origin.x && p.x < r.origin.x + r.size.width && p.y >= r.origin.y && p.y < r.origin.y + r.size.height }
pub fn alert(mtm: MainThreadMarker, title: &str, text: &str) -> Retained<NSAlert> {
    let p = NSAlert::new(mtm);
    p.setMessageText(&s(title));
    p.setInformativeText(&s(text));
    p
}
pub(super) fn build(items: &[Item], target: &Bar) -> Retained<NSMenu> {
    let mtm = target.mtm();
    let m = NSMenu::new(mtm);
    m.setAutoenablesItems(false);
    for i in items {
        let made = match i {
            Item::Line => NSMenuItem::separatorItem(mtm),
            Item::Sub(t, sub) => {
                let i = NSMenuItem::new(mtm);
                i.setTitle(&s(t));
                i.setSubmenu(Some(&build(sub, target)));
                i
            }
            Item::Act { title, cmd, on, check } => {
                // The same shortcut the menu bar shows.
                let key = cmd.strip_prefix("run:").and_then(|t| t.parse::<i32>().ok()).and_then(crate::keys::in_menu);
                let i = unsafe { NSMenuItem::initWithTitle_action_keyEquivalent(NSMenuItem::alloc(mtm), &s(title), Some(sel!(pick:)), ns_string!("")) };
                super::put_keys(&i, key);
                unsafe {
                    i.setTarget(Some(target));
                    i.setRepresentedObject(Some(&s(cmd)));
                }
                i.setEnabled(*on);
                i.setState(if *check { NSControlStateValueOn } else { NSControlStateValueOff });
                i
            }
        };
        m.addItem(&made);
    }
    m
}

/// The Macs that GitHub lends out have movement turned off, so a test can ask for it all the same.
fn calm() -> bool { !(cfg!(feature = "drive") && std::env::var_os("APHELION_MOVES").is_some()) && NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion() }
fn glide(w: &Retained<NSWindow>, secs: f64, (a, b, c, d): (f32, f32, f32, f32), to: NSRect, alpha: f64, done: impl Fn() + 'static) {
    let w = w.clone();
    let go = RcBlock::new(move |x: std::ptr::NonNull<NSAnimationContext>| {
        let x = unsafe { x.as_ref() };
        x.setDuration(secs);
        x.setTimingFunction(Some(&CAMediaTimingFunction::functionWithControlPoints(a, b, c, d)));
        let w = w.animator();
        w.setFrame_display(to, true);
        w.setAlphaValue(alpha);
    });
    NSAnimationContext::runAnimationGroup_completionHandler(&go, Some(&RcBlock::new(done)));
}
/// Panels open out of their button and spring into place, and are gone in a blink. One that turns around halfway goes on from there.
/// Where you press is where it ends up, so nothing has to be waited for. `side`: from its left end, 0, to its right end, 1. `up`: it stands on its button.
fn slide(v: &NSView, on: bool, side: f64, up: bool) -> f64 {
    let Some(l) = v.layer() else { return 0.0 };
    let to = on as u8 as f64;
    let from = unsafe { l.animationForKey(&s("opacity")).and_then(|_| l.presentationLayer()) }.map_or(1.0 - to, |p| p.opacity() as f64);
    v.setAlphaValue(to);
    if calm() { l.removeAllAnimations(); return 0.0 }
    let ((pull, held), small, near) = ui::UNFOLD;
    let takes = if on { 0.08 } else { ui::FOLD.1 };
    let (size, down) = (v.bounds().size, unsafe { v.superview() }.is_some_and(|s| s.isFlipped()));
    // Smaller around the point its button is at, wherever the layer itself is held.
    let away = |k: f64| {
        let (at, less) = (l.anchorPoint(), (1.0 - small) * k);
        let lift = near * k;
        let mut m = CATransform3D::new_scale(1.0 - less, 1.0 - less, 1.0);
        (m.m41, m.m42) = ((side - at.x) * size.width * less, (if down != up { 0.0 } else { 1.0 } - at.y) * size.height * less + if down != up { -lift } else { lift });
        m
    };
    let now = unsafe { l.animationForKey(&s("unfold")).and_then(|_| l.presentationLayer()) }.map(|p| p.transform());
    let start = now.unwrap_or(if on { away(1.0) } else { CATransform3D::new_scale(1.0, 1.0, 1.0) });
    let value = |t: CATransform3D| unsafe { NSValue::valueWithCATransform3D(t) };
    l.removeAnimationForKey(&s("unfold"));
    if on {
        let a = CASpringAnimation::animationWithKeyPath(Some(&s("transform")));
        a.setStiffness(pull);
        a.setDamping(2.0 * held * pull.sqrt());
        a.setDuration(a.settlingDuration());
        unsafe { a.setFromValue(Some(&value(start))) };
        l.addAnimation_forKey(&a, Some(&s("unfold")));
    } else {
        let a = CABasicAnimation::animationWithKeyPath(Some(&s("transform")));
        unsafe { a.setFromValue(Some(&value(start))); a.setToValue(Some(&value(away(ui::FOLD.0)))) };
        a.setTimingFunction(Some(&CAMediaTimingFunction::functionWithControlPoints(0.5, 0.0, 0.9, 0.6)));
        a.setDuration(takes);
        l.addAnimation_forKey(&a, Some(&s("unfold")));
    }
    let a = CABasicAnimation::animationWithKeyPath(Some(&s("opacity")));
    unsafe {
        a.setFromValue(Some(&NSNumber::new_f64(from)));
        a.setToValue(Some(&NSNumber::new_f64(to)));
    }
    a.setDuration(takes);
    l.addAnimation_forKey(&a, Some(&s("opacity")));
    takes
}

/// What an empty field says, in Aphelion's own grey.
fn invite(f: &NSTextField, hint: &str) {
    let look = attrs(13.0, ui::Weight::Regular, ui::GREY, ui::Align::Left).1;
    let text = unsafe { NSAttributedString::new_with_attributes(&s(hint), &look) };
    f.setPlaceholderAttributedString(Some(&text));
}
fn field(mtm: MainThreadMarker, hint: &str) -> Retained<NSTextField> {
    let f = NSTextField::new(mtm);
    f.setBezeled(false);
    f.setBordered(false);
    f.setDrawsBackground(false);
    f.setFocusRingType(NSFocusRingType::None);
    f.setFont(Some(&super::draw::font(13.0, ui::Weight::Regular)));
    f.setTextColor(Some(&color((1.0, 1.0, 1.0, 0.94))));
    invite(&f, hint);
    f.setAlignment(NSTextAlignment::Left);
    if let Some(c) = f.cell() {
        c.setUsesSingleLineMode(true);
        c.setScrollable(true);
        let _: () = unsafe { msg_send![&c, setLineBreakMode: NSLineBreakMode::ByTruncatingTail] };
    }
    f
}

// ── the views ──

#[derive(Default)]
pub struct BarState { pub win: Link }

define_class!(
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "AphelionBar"]
    #[ivars = BarState]
    pub struct Bar;

    impl Bar {
        #[unsafe(method(isFlipped))]
        fn flipped(&self) -> bool { true }
        #[unsafe(method(mouseDownCanMoveWindow))]
        fn moves(&self) -> bool { false }
        /// The tabs lie where the title of a window would be. There macOS moves the window by itself, before Aphelion hears about
        /// the mouse, unless a view says that this part is its own. `press` moves the window where the bar is empty.
        #[unsafe(method(_opaqueRectForWindowMoveWhenInTitlebar))]
        fn own(&self) -> NSRect { self.bounds() }
        /// Until you are typing, a click on the address goes to the bar, which shows the full address.
        #[unsafe(method_id(hitTest:))]
        fn under(&self, p: NSPoint) -> Option<Retained<NSView>> {
            let v: Option<Retained<NSView>> = unsafe { msg_send![super(self), hitTest: p] };
            let typing = self.win().is_some_and(|w| w.shell.typing());
            v.map(|v| if typing { v } else { self.retain().into_super() })
        }
        #[unsafe(method(acceptsFirstMouse:))]
        fn first(&self, _e: Option<&NSEvent>) -> bool { true }
        #[unsafe(method(drawRect:))]
        fn draw(&self, _r: NSRect) {
            if let Some(w) = self.win() {
                w.shell.place_address();
                let b = self.bounds().size;
                if w.look_alone() { return }
                let look = w.paint(&Brush, b.width, b.height);
                if !look.beside && !look.alone && !w.shell.typing() { ui::top::address_words(&Brush, &look, b.width) }
            }
        }
        #[unsafe(method(updateTrackingAreas))]
        fn track(&self) {
            unsafe { let _: () = msg_send![super(self), updateTrackingAreas]; }
            for a in self.trackingAreas().iter() { self.removeTrackingArea(&a); }
            let o = NSTrackingAreaOptions::MouseMoved | NSTrackingAreaOptions::MouseEnteredAndExited | NSTrackingAreaOptions::ActiveInKeyWindow | NSTrackingAreaOptions::InVisibleRect;
            let a = unsafe { NSTrackingArea::initWithRect_options_owner_userInfo(NSTrackingArea::alloc(), NSRect::ZERO, o, Some(self), None) };
            self.addTrackingArea(&a);
        }
        #[unsafe(method(scrollWheel:))]
        fn wheel(&self, e: &NSEvent) {
            let (fine, phase) = (e.hasPreciseScrollingDeltas(), e.phase());
            let by = if fine { 1.0 } else { 24.0 };
            // A wheel has no beginning and no end: every turn is one of its own.
            let (began, ended) = (!fine || phase.contains(NSEventPhase::Began), phase.intersects(NSEventPhase::Ended | NSEventPhase::Cancelled));
            if let Some(w) = self.win() { w.side_wheel(e.scrollingDeltaX() * by, e.scrollingDeltaY() * by, began, ended, !e.momentumPhase().is_empty()) }
        }
        #[unsafe(method(mouseMoved:))]
        fn moved(&self, e: &NSEvent) { self.each(e, |w, x, y| w.hover(Some((x, y)))); }
        #[unsafe(method(mouseExited:))]
        fn left(&self, _e: &NSEvent) { if let Some(w) = self.win() { w.hover(None) } }
        #[unsafe(method(mouseDown:))]
        fn down(&self, e: &NSEvent) {
            self.each(e, |w, x, y| if w.press(x, y) {
                if e.clickCount() == 2 { w.shell.window.performZoom(None) } else { w.shell.window.performWindowDragWithEvent(e) }
            });
        }
        #[unsafe(method(mouseDragged:))]
        fn dragged(&self, e: &NSEvent) { self.each(e, |w, x, y| w.pull(x, y)); }
        #[unsafe(method(mouseUp:))]
        fn up(&self, e: &NSEvent) { self.each(e, |w, x, y| w.release(x, y)); }
        #[unsafe(method(otherMouseUp:))]
        fn middle(&self, e: &NSEvent) { self.each(e, |w, x, y| w.middle(x, y)); }
        #[unsafe(method(rightMouseDown:))]
        fn right(&self, e: &NSEvent) { self.each(e, |w, x, y| w.context(x, y)); }
        #[unsafe(method(pick:))]
        fn pick(&self, item: &NSMenuItem) {
            if let (Some(w), Some(o)) = (self.win(), item.representedObject()) {
                if let Some(c) = o.downcast_ref::<NSString>() { w.chose(&c.to_string()) }
            }
        }
    }
);
impl Bar {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(BarState::default());
        unsafe { msg_send![super(this), init] }
    }
    pub fn win(&self) -> Option<Rc<Win>> { self.ivars().win.get()?.upgrade() }
    fn each(&self, e: &NSEvent, f: impl FnOnce(&Rc<Win>, f64, f64)) {
        let p = self.convertPoint_fromView(e.locationInWindow(), None);
        if let Some(w) = self.win() { f(&w, p.x, p.y) }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind { Stage, Float(Float), Cover }
pub struct PanelState { kind: Kind, win: Link, hits: RefCell<Vec<Spot>>, over: Cell<Option<(f64, f64)>>, held: Cell<Option<(usize, usize)>> }

/// How far to go for one turn of the wheel or one move on the trackpad.
fn scrolled(e: &NSEvent) -> f64 {
    -e.scrollingDeltaY() * if e.hasPreciseScrollingDeltas() { 1.0 } else { 24.0 }
}

define_class!(
    /// What a panel lies in, whether it is open, and whether clicks always go through it. They do for any once it is on its way out.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "AphelionBase"]
    #[ivars = (Cell<bool>, bool)]
    struct Base;

    impl Base {
        #[unsafe(method_id(hitTest:))]
        fn under(&self, p: NSPoint) -> Option<Retained<NSView>> { if self.ivars().0.get() && !self.ivars().1 { unsafe { msg_send![super(self), hitTest: p] } } else { None } }
    }
);
impl Base {
    fn new(mtm: MainThreadMarker, through: bool) -> Retained<Self> { unsafe { msg_send![super(Self::alloc(mtm).set_ivars((Cell::new(false), through))), init] } }
}
/// A panel over the page: a shadow, and what Aphelion draws on it.
struct Floating { base: Retained<Base>, panel: Retained<Panel> }
impl Floating {
    fn new(mtm: MainThreadMarker, f: Float) -> Floating {
        let (base, panel) = (Base::new(mtm, matches!(f, Float::Card | Float::Held)), Panel::new(mtm, Kind::Float(f)));
        base.setHidden(true);
        base.setWantsLayer(true);
        if let Some(l) = base.layer() {
            l.setShadowOpacity(0.5);
            l.setShadowRadius(24.0);
            l.setShadowOffset(NSSize::new(0.0, -12.0));
        }
        let fill = NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable;
        panel.setAutoresizingMask(fill);
        base.addSubview(&panel);
        Floating { base, panel }
    }
    fn on(&self) -> bool { self.base.ivars().0.get() }
    fn show(&self, on: bool) {
        if self.base.ivars().0.replace(on) == on { return }
        if on { self.base.setHidden(false) }
        // On its way out it stays as it was drawn last, whatever happens to what it was about.
        self.panel.setLayerContentsRedrawPolicy(if on { NSViewLayerContentsRedrawPolicy::DuringViewResize } else { NSViewLayerContentsRedrawPolicy::Never });
        // The questions and what is under a field hang in the middle, the others come out of the sidebar.
        let f = if let Kind::Float(f) = self.panel.ivars().kind { f } else { Float::Note };
        let side = match f { Float::Find => 0.9, Float::Note | Float::Fill | Float::Held => 0.5, Float::Group | Float::Card => 0.0, _ => 0.12 };
        let (side, up) = if ui::beside() { (side, f.at_foot()) } else { (match f { Float::Shelf | Float::Player | Float::Vpn | Float::Kit => 0.92, _ => 0.5 }, false) };
        let takes = slide(&self.base, on, side, up);
        if on { return }
        let base = self.base.clone();
        super::later(takes, move || if !base.ivars().0.get() { base.setHidden(true) });
    }
    fn place(&self, at: NSRect) {
        if self.base.frame() == at { return }
        self.base.setFrame(at);
        if let Some(l) = self.base.layer() {
            let edge = unsafe { objc2_core_graphics::CGPath::with_rounded_rect(self.base.bounds(), ui::SHEET, ui::SHEET, std::ptr::null()) };
            l.setShadowPath(Some(&edge));
        }
    }
}

define_class!(
    /// Everything Aphelion draws over the page: suggestions, questions, the player, the lock.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "AphelionPanel"]
    #[ivars = PanelState]
    pub struct Panel;

    impl Panel {
        #[unsafe(method(isFlipped))]
        fn flipped(&self) -> bool { true }
        #[unsafe(method(acceptsFirstMouse:))]
        fn first(&self, _e: Option<&NSEvent>) -> bool { true }
        /// At the top of the window macOS would take the mouse for itself, to move the window.
        #[unsafe(method(_opaqueRectForWindowMoveWhenInTitlebar))]
        fn own(&self) -> NSRect { if self.ivars().kind == Kind::Stage { NSRect::ZERO } else { self.bounds() } }
        #[unsafe(method(acceptsFirstResponder))]
        fn responds(&self) -> bool { self.ivars().kind == Kind::Cover }
        #[unsafe(method(keyDown:))]
        fn key(&self, _e: &NSEvent) {}
        #[unsafe(method(drawRect:))]
        fn draw(&self, _r: NSRect) { self.paint(); }
        #[unsafe(method(mouseDown:))]
        fn down(&self, e: &NSEvent) {
            let p = self.convertPoint_fromView(e.locationInWindow(), None);
            // The list under the address goes away as soon as the address loses the keyboard, so it can't wait.
            if let (Kind::Float(f), Some(w)) = (self.ivars().kind, self.win()) { if f != Float::Drop {
                self.ivars().over.set(Some((p.x, p.y)));
                self.ivars().held.set(Some(w.float_under(f, &self.ivars().hits.borrow(), p.x, p.y)));
                if f == Float::Group { w.group_hold(p.x, p.y) }
                return self.setNeedsDisplay(true);
            } }
            self.press(p);
        }
        #[unsafe(method(mouseDragged:))]
        fn dragged(&self, e: &NSEvent) {
            let p = self.convertPoint_fromView(e.locationInWindow(), None);
            if let (Kind::Float(Float::Group), Some(w)) = (self.ivars().kind, self.win()) { if w.group_pull(p.x, p.y) { return } }
            self.hover(Some((p.x, p.y)));
        }
        #[unsafe(method(mouseUp:))]
        fn up(&self, e: &NSEvent) {
            let (Kind::Float(f), Some(w), Some(held)) = (self.ivars().kind, self.win(), self.ivars().held.take()) else { return };
            let p = self.convertPoint_fromView(e.locationInWindow(), None);
            if f == Float::Group && w.group_drop(p.x) { return self.hover(Some((p.x, p.y))) }
            let same = w.float_under(f, &self.ivars().hits.borrow(), p.x, p.y) == held;
            self.setNeedsDisplay(true);
            if same { self.press(p) }
        }
        #[unsafe(method(scrollWheel:))]
        fn wheel(&self, e: &NSEvent) { if let (Kind::Float(f), Some(w)) = (self.ivars().kind, self.win()) { w.float_wheel(f, scrolled(e)) } }
        #[unsafe(method(updateTrackingAreas))]
        fn track(&self) {
            unsafe { let _: () = msg_send![super(self), updateTrackingAreas]; }
            for a in self.trackingAreas().iter() { self.removeTrackingArea(&a); }
            if !matches!(self.ivars().kind, Kind::Float(_)) { return }
            let o = NSTrackingAreaOptions::MouseMoved | NSTrackingAreaOptions::MouseEnteredAndExited | NSTrackingAreaOptions::ActiveInActiveApp | NSTrackingAreaOptions::InVisibleRect;
            let a = unsafe { NSTrackingArea::initWithRect_options_owner_userInfo(NSTrackingArea::alloc(), NSRect::ZERO, o, Some(self), None) };
            self.addTrackingArea(&a);
        }
        #[unsafe(method(mouseMoved:))]
        fn moved(&self, e: &NSEvent) { let p = self.convertPoint_fromView(e.locationInWindow(), None); self.hover(Some((p.x, p.y))); }
        #[unsafe(method(mouseExited:))]
        fn left(&self, _e: &NSEvent) { self.hover(None); }
    }
);
impl Panel {
    fn new(mtm: MainThreadMarker, kind: Kind) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(PanelState { kind, win: OnceCell::new(), hits: RefCell::default(), over: Cell::new(None), held: Cell::new(None) });
        unsafe { msg_send![super(this), init] }
    }
    fn win(&self) -> Option<Rc<Win>> { self.ivars().win.get()?.upgrade() }
    fn hover(&self, at: Option<(f64, f64)>) {
        let (Kind::Float(f), Some(w)) = (self.ivars().kind, self.win()) else { return };
        let on = |p: Option<(f64, f64)>| p.map(|(x, y)| w.float_under(f, &self.ivars().hits.borrow(), x, y));
        let was = on(self.ivars().over.replace(at));
        if was != on(at) { self.setNeedsDisplay(true) }
    }
    fn paint(&self) {
        let Some(w) = self.win() else { return };
        let b = self.bounds().size;
        let p = &Brush as &dyn ui::Paint;
        match self.ivars().kind {
            Kind::Stage => w.paint_stage(p, b.width, b.height),
            Kind::Float(f) => { let over = w.float_over(f, &self.ivars().hits.borrow(), self.ivars().over.get(), self.ivars().held.get()); let hits = w.float_paint(f, p, b.width, over); *self.ivars().hits.borrow_mut() = hits; }
            Kind::Cover => ui::locked(p, b.width, b.height, "Click to unlock with Touch ID or your password."),
        }
    }
    fn press(&self, p: NSPoint) {
        let Some(w) = self.win() else { return };
        match self.ivars().kind {
            Kind::Float(f) => { let hits = self.ivars().hits.borrow().clone(); w.float_press(f, &hits, p.x, p.y) }
            Kind::Cover => super::ask_unlock(&w),
            _ => {}
        }
    }
}

define_class!(
    /// The divider between two halves of a split, or between the page and the developer tools.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "AphelionGrip"]
    #[ivars = (Grip, Link, Cell<bool>)]
    pub struct GripView;

    impl GripView {
        #[unsafe(method(acceptsFirstMouse:))]
        fn first(&self, _e: Option<&NSEvent>) -> bool { true }
        #[unsafe(method(_opaqueRectForWindowMoveWhenInTitlebar))]
        fn own(&self) -> NSRect { self.bounds() }
        #[unsafe(method(resetCursorRects))]
        fn cursor(&self) {
            let tall = self.bounds().size.height > self.bounds().size.width;
            #[allow(deprecated)]
            self.addCursorRect_cursor(self.bounds(), &*if tall { NSCursor::resizeLeftRightCursor() } else { NSCursor::resizeUpDownCursor() });
        }
        #[unsafe(method(mouseDown:))]
        fn down(&self, _e: &NSEvent) {}
        #[unsafe(method(mouseDragged:))]
        fn dragged(&self, e: &NSEvent) {
            if let Some(w) = self.ivars().1.get().and_then(|w| w.upgrade()) {
                let p = w.shell.stage.convertPoint_fromView(e.locationInWindow(), None);
                w.dragged_grip(self.ivars().0, p.x, p.y);
            }
        }
        #[unsafe(method(drawRect:))]
        fn draw(&self, _r: NSRect) { let b = self.bounds().size; ui::grip(&Brush, r(0.0, 0.0, b.width, b.height), self.ivars().2.get(), matches!(self.ivars().0, Grip::Side)) }
        #[unsafe(method(updateTrackingAreas))]
        fn track(&self) {
            unsafe { let _: () = msg_send![super(self), updateTrackingAreas]; }
            for a in self.trackingAreas().iter() { self.removeTrackingArea(&a); }
            let o = NSTrackingAreaOptions::MouseEnteredAndExited | NSTrackingAreaOptions::ActiveInActiveApp | NSTrackingAreaOptions::InVisibleRect;
            let a = unsafe { NSTrackingArea::initWithRect_options_owner_userInfo(NSTrackingArea::alloc(), NSRect::ZERO, o, Some(self), None) };
            self.addTrackingArea(&a);
        }
        #[unsafe(method(mouseEntered:))]
        fn entered(&self, _e: &NSEvent) { self.ivars().2.set(true); self.setNeedsDisplay(true); }
        #[unsafe(method(mouseExited:))]
        fn left(&self, _e: &NSEvent) { self.ivars().2.set(false); self.setNeedsDisplay(true); }
    }
);
impl GripView {
    fn new(mtm: MainThreadMarker, g: Grip) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars((g, OnceCell::new(), Cell::new(false)));
        unsafe { msg_send![super(this), init] }
    }
}

define_class!(
    /// The left edge of the window while the sidebar is hidden. The mouse goes right through it, and it says when it came.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "AphelionEdge"]
    #[ivars = Link]
    struct Edge;

    impl Edge {
        #[unsafe(method_id(hitTest:))]
        fn under(&self, _p: NSPoint) -> Option<Retained<NSView>> { None }
        #[unsafe(method(updateTrackingAreas))]
        fn track(&self) {
            unsafe { let _: () = msg_send![super(self), updateTrackingAreas]; }
            for a in self.trackingAreas().iter() { self.removeTrackingArea(&a); }
            let o = NSTrackingAreaOptions::MouseEnteredAndExited | NSTrackingAreaOptions::ActiveInActiveApp | NSTrackingAreaOptions::InVisibleRect;
            let a = unsafe { NSTrackingArea::initWithRect_options_owner_userInfo(NSTrackingArea::alloc(), NSRect::ZERO, o, Some(self), None) };
            self.addTrackingArea(&a);
        }
        #[unsafe(method(mouseEntered:))]
        fn entered(&self, _e: &NSEvent) { if let Some(w) = self.ivars().get().and_then(|w| w.upgrade()) { if !w.locked.get() { w.side_over(true) } } }
    }
);
impl Edge {
    fn new(mtm: MainThreadMarker) -> Retained<Self> { unsafe { msg_send![super(Self::alloc(mtm).set_ivars(OnceCell::new())), init] } }
}

/// Runs a block for a completion handler Aphelion doesn't need.
pub fn nothing() -> RcBlock<dyn Fn()> { RcBlock::new(|| {}) }

#[cfg(test)]
mod classes {
    /// In a test, a class says when the system doesn't know one of the methods it claims to stand in for.
    #[test]
    fn the_system_knows_every_method() { <super::Bar as objc2::ClassType>::class(); <super::Base as objc2::ClassType>::class(); <super::Panel as objc2::ClassType>::class(); <super::GripView as objc2::ClassType>::class(); }
}
