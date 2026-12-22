//! The Mac window around the pages: its bar, floating panels, menus and dialogs.
use super::draw::{Brush, color, ns, rect};
use super::web::{Delegate, View, store_for};
use crate::app::{self, Item};
use crate::ui::{self, BAR, R, r};
use crate::win::{Grip, Win};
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

pub struct Shell {
    pub window: Retained<NSWindow>,
    pub bar: Retained<Bar>,
    pub stage: Retained<Panel>,
    pub address: Retained<NSTextField>,
    pub find: Retained<NSTextField>,
    pub delegate: Retained<Delegate>,
    pub data: RefCell<Retained<WKWebsiteDataStore>>,
    pub private: bool,
    drop: Retained<Panel>,
    note: Retained<Panel>,
    player: Retained<Panel>,
    find_box: Retained<Panel>,
    outline: Option<Retained<Panel>>,
    cover: Retained<Panel>,
    grips: [Retained<GripView>; 2],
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
        window.setTitle(&s(if private { "Hush Private" } else { "Hush" }));
        window.center();
        if !private { window.setFrameAutosaveName(&s("main")); }
        let root = window.contentView().unwrap();
        root.setWantsLayer(true);
        let size = root.bounds().size;
        let wide = NSAutoresizingMaskOptions::ViewWidthSizable;
        let glass = NSVisualEffectView::new(mtm);
        glass.setMaterial(NSVisualEffectMaterial::HUDWindow);
        glass.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
        glass.setState(NSVisualEffectState::Active);
        glass.setFrame(rect(0.0, size.height - BAR, size.width, BAR));
        glass.setAutoresizingMask(wide | NSAutoresizingMaskOptions::ViewMinYMargin);
        let bar = Bar::new(mtm);
        bar.setFrame(glass.frame());
        bar.setAutoresizingMask(glass.autoresizingMask());
        let panel = |k: Kind| Panel::new(mtm, k);
        let stage = panel(Kind::Stage);
        stage.setFrame(rect(0.0, 0.0, size.width, size.height - BAR));
        stage.setAutoresizingMask(wide | NSAutoresizingMaskOptions::ViewHeightSizable);
        let address = field(mtm, "Search or type a site");
        bar.addSubview(&address);
        let (drop, note, player, find_box, cover) = (panel(Kind::Drop), panel(Kind::Note), panel(Kind::Player), panel(Kind::Find), panel(Kind::Cover));
        let find = field(mtm, "Find on this page");
        find.setFrame(rect(42.0, 13.0, 236.0, 18.0));
        find_box.addSubview(&find);
        let corner = NSAutoresizingMaskOptions::ViewMinXMargin | NSAutoresizingMaskOptions::ViewMinYMargin;
        for (v, w, h, gap) in [(&note, ui::NOTE.0, ui::NOTE.1, 14.0), (&player, ui::PLAYER.0, ui::PLAYER.1, 12.0), (&find_box, 294.0, 44.0, 14.0)] {
            v.setFrame(rect(size.width - w - gap, size.height - BAR - h - 10.0, w, h));
            v.setAutoresizingMask(corner);
        }
        root.addSubview(&stage);
        root.addSubview(&glass);
        root.addSubview(&bar);
        for v in [&drop, &find_box, &note, &player] {
            v.setHidden(true);
            v.setWantsLayer(true);
            let shade = NSShadow::new();
            shade.setShadowBlurRadius(30.0);
            shade.setShadowOffset(NSSize::new(0.0, -12.0));
            shade.setShadowColor(Some(&color((0.0, 0.0, 0.0, 0.55))));
            v.setShadow(Some(&shade));
            root.addSubview(v);
        }
        let full = |v: &Panel| {
            v.setFrame(root.bounds());
            v.setAutoresizingMask(wide | NSAutoresizingMaskOptions::ViewHeightSizable);
        };
        full(&cover);
        // The accent outline sits on top of everything and lets clicks through.
        let outline = private.then(|| { let v = panel(Kind::Outline); full(&v); root.addSubview(&v); v });
        let delegate = Delegate::new(mtm);
        unsafe {
            address.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
            find.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        }
        window.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        let grips = [GripView::new(mtm, Grip::Split), GripView::new(mtm, Grip::Dev)];
        Shell { window, bar, stage, address, find, delegate, data: RefCell::new(store_for(private, mtm)), private, drop, note, player, find_box, outline, cover, grips, escapes: Cell::new((0, 0.0)) }
    }
    pub fn bind(&self, w: &Rc<Win>) {
        let me = || Rc::downgrade(w);
        let _ = self.bar.ivars().win.set(me());
        for p in [&self.stage, &self.drop, &self.note, &self.player, &self.find_box, &self.cover].into_iter().chain(self.outline.as_ref()) { let _ = p.ivars().win.set(me()); }
        for g in &self.grips { let _ = g.ivars().1.set(me()); }
        self.delegate.bind(me());
        self.layout();
    }
    fn mtm(&self) -> MainThreadMarker { self.window.mtm() }

    // ── window ──

    pub fn show(&self) { self.window.makeKeyAndOrderFront(None); }
    pub fn front(&self) { self.window.makeKeyAndOrderFront(None); }
    pub fn close(&self) { self.window.close(); }
    pub fn minimize(&self) { self.window.performMiniaturize(None); }
    pub fn zoom(&self) { self.window.performZoom(None); }
    pub fn redraw(&self) { self.bar.setNeedsDisplay(true); }
    pub fn draw_now(&self) { self.bar.displayIfNeeded(); }
    pub fn restyle(&self) {
        for p in [&self.note, &self.player, &self.drop].into_iter().chain(self.outline.as_ref()) { p.setNeedsDisplay(true); }
    }
    /// Where tabs start, whether Hush draws the window buttons, whether it is maximized, see-through.
    pub fn frame(&self) -> (f64, bool, bool, bool) {
        (if self.window.styleMask().contains(NSWindowStyleMask::FullScreen) { 12.0 } else { 88.0 }, false, false, true)
    }
    pub fn stage(&self) -> (f64, f64) { let b = self.stage.bounds().size; (b.width, b.height) }

    pub fn layout(&self) {
        for (i, b) in [NSWindowButton::CloseButton, NSWindowButton::MiniaturizeButton, NSWindowButton::ZoomButton].into_iter().enumerate() {
            if let Some(b) = self.window.standardWindowButton(b) {
                let h = unsafe { b.superview() }.map_or(28.0, |v| v.bounds().size.height);
                b.setFrameOrigin(NSPoint::new(16.0 + 20.0 * i as f64, h - 22.0 - b.frame().size.height / 2.0));
            }
        }
        self.place_address();
        if !self.drop.isHidden() { self.show_picks() }
        self.redraw();
    }
    fn place_address(&self) {
        let Some(w) = self.bar.win() else { return };
        let a = ui::address_box(&w.look(), self.bar.bounds().size.width);
        let f = if self.typing() { rect(a.x + 34.0, a.y + 7.0, a.w - 46.0, 18.0) } else { rect(a.x + 66.0, a.y + 7.0, a.w - 132.0, 18.0) };
        if self.address.frame() != f { self.address.setFrame(f) }
    }

    // ── address and find ──

    pub fn typing(&self) -> bool { self.address.currentEditor().is_some() }
    pub fn address(&self) -> String { self.address.stringValue().to_string() }
    pub fn set_address(&self, t: &str) {
        self.address.setStringValue(&s(t));
        self.address.setAlignment(NSTextAlignment::Center);
        self.place_address();
    }
    pub fn focus_address(&self, t: &str) {
        self.address.setAlignment(NSTextAlignment::Left);
        self.address.setStringValue(&s(t));
        self.window.makeFirstResponder(Some(&self.address));
        unsafe { self.address.selectText(None) };
        self.place_address();
        self.redraw();
    }
    pub fn stop_typing(&self) { if self.typing() { self.window.makeFirstResponder(None); } }
    pub fn find_bar(&self, on: bool) {
        self.find_box.setHidden(!on);
        if on { pop(&self.find_box); self.window.makeFirstResponder(Some(&self.find)); }
    }
    pub fn finding(&self) -> String { self.find.stringValue().to_string() }
    pub fn show_picks(&self) {
        let Some(w) = self.bar.win() else { return };
        let n = w.picks.borrow().len();
        self.drop.setHidden(n == 0);
        if n == 0 { return }
        let a = ui::address_box(&w.look(), self.bar.bounds().size.width);
        let (h, wide) = (ui::drop_height(n), a.w.max(420.0));
        self.drop.setFrame(rect(a.x, self.stage.frame().size.height - h + 1.0, wide, h));
        self.drop.setNeedsDisplay(true);
    }

    // ── panels ──

    pub fn note(&self, on: bool) {
        let was = !self.note.isHidden();
        self.note.setHidden(!on);
        self.note.setNeedsDisplay(true);
        if on && !was { pop(&self.note) }
    }
    pub fn player(&self, on: bool) {
        let was = !self.player.isHidden();
        self.player.setHidden(!on);
        self.player.setNeedsDisplay(true);
        if on && !was { pop(&self.player) }
    }
    pub fn tip(&self, t: Option<String>) { self.bar.setToolTip(t.map(|t| s(&t)).as_deref()); }
    pub fn carrying(&self, on: bool) { if on { NSCursor::dragCopyCursor().set() } else { NSCursor::arrowCursor().set() } }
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
        [&self.note, &self.player, &self.find_box, &self.drop].iter().any(|v| !v.isHidden() && inside(v.frame(), p))
    }
    #[cfg(feature = "drive")]
    pub fn panels(&self) -> Vec<Retained<NSView>> {
        [&self.drop, &self.note, &self.player, &self.find_box, &self.cover].into_iter().chain(self.outline.as_ref()).map(|p| p.clone().into_super()).chain(self.grips.iter().map(|g| g.clone().into_super())).collect()
    }

    // ── menus and dialogs ──

    /// Opens at a point in the bar, or at the mouse.
    pub fn menu(&self, items: &[Item], at: Option<(f64, f64)>) {
        let m = build(items, &self.bar);
        let p = at.map_or_else(|| self.bar.convertPoint_fromView(self.window.mouseLocationOutsideOfEventStream(), None), |(x, y)| NSPoint::new(x - m.size().width, y));
        m.popUpMenuPositioningItem_atLocation_inView(None, p, Some(&self.bar));
    }
    pub fn ask(&self, title: &str, text: &str, yes: &str) -> bool {
        let p = alert(self.mtm(), title, text);
        p.addButtonWithTitle(&s(yes));
        p.addButtonWithTitle(ns_string!("Cancel"));
        p.runModal() == NSAlertFirstButtonReturn
    }
    pub fn tell(&self, title: &str, text: &str) { alert(self.mtm(), title, text).runModal(); }
    pub fn pick_folder(&self) -> Option<String> {
        let p = NSOpenPanel::openPanel(self.mtm());
        p.setCanChooseDirectories(true);
        p.setCanChooseFiles(false);
        p.setCanCreateDirectories(true);
        (p.runModal() == NSModalResponseOK).then(|| p.URLs().firstObject().and_then(|u| u.path()).map(|p| p.to_string())).flatten()
    }

    // ── pages ──

    pub fn view(&self, tor: bool) -> View { View::make(self, tor, None) }
    /// Starts over with an empty private data store, through Tor or not.
    pub fn fresh_data(&self, tor: bool) -> Result<(), String> {
        if tor && app::with(|a| a.plat.guard.borrow().is_none()) { return Err("Hush is still starting. Try again in a few seconds.".into()) }
        let data = store_for(true, self.mtm());
        if tor && !super::tor::route(&data) { return Err("Tor couldn't start.".into()) }
        *self.data.borrow_mut() = data;
        Ok(())
    }
}

pub fn inside(r: NSRect, p: NSPoint) -> bool { p.x >= r.origin.x && p.x < r.origin.x + r.size.width && p.y >= r.origin.y && p.y < r.origin.y + r.size.height }
pub fn alert(mtm: MainThreadMarker, title: &str, text: &str) -> Retained<NSAlert> {
    let p = NSAlert::new(mtm);
    p.setMessageText(&s(title));
    p.setInformativeText(&s(text));
    p
}
fn build(items: &[Item], target: &Bar) -> Retained<NSMenu> {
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
                let key = cmd.strip_prefix("run:").and_then(|t| t.parse::<i32>().ok()).and_then(|t| app::MENUS.iter().flat_map(|m| m.1).find(|i| i.3 == t));
                let i = unsafe { NSMenuItem::initWithTitle_action_keyEquivalent(NSMenuItem::alloc(mtm), &s(title), Some(sel!(pick:)), &s(key.map_or("", |k| k.1))) };
                if let Some(k) = key { i.setKeyEquivalentModifierMask(super::mods(k.2)) }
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

/// Panels fade and slide in, quickly.
fn pop(v: &NSView) {
    let Some(l) = v.layer() else { return };
    if NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion() { return }
    let ease = CAMediaTimingFunction::functionWithControlPoints(0.2, 0.9, 0.3, 1.0);
    for (key, from, to) in [("opacity", 0.0, 1.0), ("transform.translation.y", 10.0, 0.0)] {
        let a = CABasicAnimation::animationWithKeyPath(Some(&s(key)));
        unsafe {
            a.setFromValue(Some(&NSNumber::new_f64(from)));
            a.setToValue(Some(&NSNumber::new_f64(to)));
        }
        a.setDuration(0.18);
        a.setTimingFunction(Some(&ease));
        l.addAnimation_forKey(&a, Some(&s(key)));
    }
}

fn field(mtm: MainThreadMarker, hint: &str) -> Retained<NSTextField> {
    let f = NSTextField::new(mtm);
    f.setBezeled(false);
    f.setBordered(false);
    f.setDrawsBackground(false);
    f.setFocusRingType(NSFocusRingType::None);
    f.setFont(Some(&NSFont::systemFontOfSize(13.5)));
    f.setTextColor(Some(&color((1.0, 1.0, 1.0, 0.94))));
    f.setPlaceholderString(Some(&s(hint)));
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
    #[name = "HushBar"]
    #[ivars = BarState]
    pub struct Bar;

    impl Bar {
        #[unsafe(method(isFlipped))]
        fn flipped(&self) -> bool { true }
        #[unsafe(method(mouseDownCanMoveWindow))]
        fn moves(&self) -> bool { false }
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
                w.paint(&Brush, self.bounds().size.width);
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
pub enum Kind { Stage, Drop, Note, Player, Find, Cover, Outline }
pub struct PanelState { kind: Kind, win: Link, hits: RefCell<Vec<(R, usize, &'static str)>> }

define_class!(
    /// Everything Hush draws over the page: suggestions, questions, the player, the lock.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "HushPanel"]
    #[ivars = PanelState]
    pub struct Panel;

    impl Panel {
        #[unsafe(method(isFlipped))]
        fn flipped(&self) -> bool { true }
        #[unsafe(method_id(hitTest:))]
        fn under(&self, p: NSPoint) -> Option<Retained<NSView>> {
            let v: Option<Retained<NSView>> = unsafe { msg_send![super(self), hitTest: p] };
            v.filter(|_| self.ivars().kind != Kind::Outline)
        }
        #[unsafe(method(acceptsFirstMouse:))]
        fn first(&self, _e: Option<&NSEvent>) -> bool { true }
        #[unsafe(method(acceptsFirstResponder))]
        fn responds(&self) -> bool { self.ivars().kind == Kind::Cover }
        #[unsafe(method(keyDown:))]
        fn key(&self, _e: &NSEvent) {}
        #[unsafe(method(drawRect:))]
        fn draw(&self, _r: NSRect) { self.paint(); }
        #[unsafe(method(mouseDown:))]
        fn down(&self, e: &NSEvent) { self.press(self.convertPoint_fromView(e.locationInWindow(), None)); }
    }
);
impl Panel {
    fn new(mtm: MainThreadMarker, kind: Kind) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(PanelState { kind, win: OnceCell::new(), hits: RefCell::default() });
        unsafe { msg_send![super(this), init] }
    }
    fn paint(&self) {
        let Some(w) = self.ivars().win.get().and_then(|w| w.upgrade()) else { return };
        let b = self.bounds().size;
        let (p, accent) = (&Brush as &dyn ui::Paint, app::accent());
        let mut hits = vec![];
        match self.ivars().kind {
            Kind::Stage => p.fill(r(0.0, 0.0, b.width, b.height), 0.0, (0.035, 0.04, 0.052, 1.0)),
            Kind::Drop => ui::drop(p, &w.pick_rows(), w.picked.get(), accent, b.width),
            Kind::Note => { w.asking(|a| { let names: Vec<&str> = a.acts.iter().map(|a| a.0).collect(); hits = ui::note(p, &a.title, &a.sub, &names, accent).into_iter().enumerate().map(|(i, r)| (r, i, "")).collect() }); }
            Kind::Player => if let Some((_, t)) = app::now_playing(w.private) {
                let m = t.media.borrow().clone().unwrap_or_default();
                let art = t.art.borrow().as_ref().and_then(|a| super::Icon::new(&a.1));
                let (title, artist) = (if m.title.is_empty() { t.name() } else { m.title }, if m.artist.is_empty() { t.host() } else { m.artist });
                hits = ui::player(p, &ui::Song { title: &title, artist: &artist, art: art.as_ref(), playing: t.loud(), muted: t.muted.get(), next: m.next, prev: m.prev }, accent).into_iter().map(|(r, n)| (r, 0, n)).collect();
            },
            Kind::Find => {
                p.fill(r(0.0, 0.0, b.width, b.height), 13.0, (0.098, 0.108, 0.135, 1.0));
                p.line(r(0.5, 0.5, b.width - 1.0, b.height - 1.0), 12.5, 1.0, ui::white(0.14));
                p.sign("search", r(14.0, 0.0, 20.0, b.height), 16.0, ui::white(0.55));
            }
            Kind::Cover => ui::locked(p, b.width, b.height, accent, "Click to unlock with Touch ID or your password"),
            Kind::Outline => p.line(r(1.0, 1.0, b.width - 2.0, b.height - 2.0), 15.0, 2.0, ui::tone(accent, 1.0)),
        }
        *self.ivars().hits.borrow_mut() = hits;
    }
    fn press(&self, p: NSPoint) {
        let Some(w) = self.ivars().win.get().and_then(|w| w.upgrade()) else { return };
        let hit = self.ivars().hits.borrow().iter().rev().find(|h| h.0.has(p.x, p.y)).copied();
        match self.ivars().kind {
            Kind::Drop => {
                let i = ((p.y - 6.0) / ui::PICK) as usize;
                if i < w.picks.borrow().len() { w.picked.set(Some(i)); w.submit() }
            }
            Kind::Note => if let Some((_, i, _)) = hit { w.answer(i) },
            Kind::Player => if let Some((_, _, n)) = hit { app::media(w.private, n) },
            Kind::Cover => super::ask_unlock(&w),
            _ => {}
        }
    }
}

define_class!(
    /// The divider between two halves of a split, or between the page and the developer tools.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "HushGrip"]
    #[ivars = (Grip, Link)]
    pub struct GripView;

    impl GripView {
        #[unsafe(method(acceptsFirstMouse:))]
        fn first(&self, _e: Option<&NSEvent>) -> bool { true }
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
        fn draw(&self, _r: NSRect) {
            let b = self.bounds().size;
            let p = &Brush as &dyn ui::Paint;
            if self.ivars().0 == Grip::Split { p.fill(r(b.width / 2.0 - 1.5, b.height / 2.0 - 18.0, 3.0, 36.0), 1.5, ui::white(0.4)) }
            else if b.width > b.height { p.fill(r(0.0, 3.0, b.width, 1.0), 0.0, ui::white(0.1)) } else { p.fill(r(3.0, 0.0, 1.0, b.height), 0.0, ui::white(0.1)) }
        }
    }
);
impl GripView {
    fn new(mtm: MainThreadMarker, g: Grip) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars((g, OnceCell::new()));
        unsafe { msg_send![super(this), init] }
    }
}

/// Runs a block for a completion handler Hush doesn't need.
pub fn nothing() -> RcBlock<dyn Fn()> { RcBlock::new(|| {}) }
