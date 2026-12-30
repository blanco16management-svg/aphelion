//! Aphelion's own menus on Windows, drawn like its panels, so they look and move the same.
//! A menu takes the keyboard from nobody: a page keeps its field and its selection. The arrows and Esc come by way of `pressed` in mod.rs,
//! and Windows itself holds Return while a menu is open. Around the menu lies a window you can't see. A click on it closes the menu, and then
//! goes to what is under it, as you are used to on Windows.
use super::draw::Canvas;
use super::later;
use super::shell::{SHADE, moves, watch_leave, window};
use crate::app::Item;
use crate::ui::{self, Choice, Hit};
use crate::win::Win;
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::time::Instant;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

/// What a line does. `Engine` is a number of the page's engine, `Edit` a message for a text field.
#[derive(Clone, Debug, PartialEq)]
pub enum What { Act(String), Engine(i32), Edit(u32), Sub(Vec<Line>), Nothing }
#[derive(Clone, Debug, PartialEq)]
pub struct Line { pub look: Choice, pub what: What }
impl Line {
    pub fn gap() -> Line { Line { look: Choice::default(), what: What::Nothing } }
    pub fn new(title: &str, keys: &str, on: bool, what: What) -> Line { Line { look: Choice { title: title.into(), keys: keys.into(), on, check: false, more: matches!(what, What::Sub(_)) }, what } }
    pub fn all(items: &[Item]) -> Vec<Line> {
        items.iter().map(|i| match i {
            Item::Line => Line::gap(),
            Item::Sub(t, sub) => Line::new(t, "", true, What::Sub(Line::all(sub))),
            Item::Act { title, cmd, on, check } => {
                let keys = cmd.strip_prefix("run:").and_then(|t| t.parse().ok()).map(super::shortcut_text).unwrap_or_default();
                let mut l = Line::new(title, &keys, *on, What::Act(cmd.clone()));
                l.look.check = *check;
                l
            }
        }).collect()
    }
}
/// No space at the ends, and never two of them together.
pub fn tidy(all: Vec<Line>) -> Vec<Line> {
    let mut out: Vec<Line> = vec![];
    for l in all { if l.look.title.is_empty() && out.last().is_none_or(|p| p.look.title.is_empty()) { continue } out.push(l) }
    if out.last().is_some_and(|l| l.look.title.is_empty()) { out.pop(); }
    out
}
/// A menu says "Save &as", and means that A chooses it. Two of these signs are a real one.
pub fn plain(t: &str) -> String {
    let (mut out, mut c) = (String::new(), t.split('\t').next().unwrap_or(t).chars().peekable());
    while let Some(x) = c.next() { if x != '&' { out.push(x) } else if c.peek() == Some(&'&') { out.push('&'); c.next(); } }
    out
}

/// At the mouse, or under a button of the bar with its right side there. In points of the window.
/// `From`: under it as well, with its left side.
pub enum Place { Mouse, Under(f64, f64), From(f64, f64), Over(f64, f64), At(POINT) }
type Done = Box<dyn FnOnce(Option<What>)>;

struct Sheet {
    hwnd: HWND, lines: Vec<Line>, looks: Vec<Choice>, scale: f64,
    /// On the screen, in pixels, without its shadow. The size in points.
    at: POINT, size: (f64, f64), whole: f64,
    /// The corner it comes out of.
    from: (f64, f64),
    picked: Cell<Option<usize>>, held: Cell<bool>, top: Cell<f64>, on: Cell<bool>, leaving: Cell<bool>,
    shown: Cell<f64>, away: Cell<(f64, f64)>, last: Cell<Option<Instant>>, ticking: Cell<bool>,
    picture: RefCell<Option<Canvas>>, touch: RefCell<ui::Touch>,
}
struct Open {
    win: Weak<Win>, owner: HWND, catcher: HWND, under: bool,
    sheets: RefCell<Vec<Rc<Sheet>>>, done: RefCell<Option<Done>>,
    /// Goes up whenever the mouse changes its mind, so that what was planned before no longer happens.
    turn: Cell<u32>, mouse: Cell<POINT>,
}
thread_local! {
    static OPEN: RefCell<Option<Rc<Open>>> = const { RefCell::new(None) };
    /// These have been chosen from or closed, and are still fading.
    static GOING: RefCell<Vec<Rc<Sheet>>> = const { RefCell::new(vec![]) };
}
fn now() -> Option<Rc<Open>> { OPEN.with(|o| o.borrow().clone()) }
pub fn is_open() -> bool { now().is_some() }
const RETURN: i32 = 2;

pub fn open(w: &Rc<Win>, lines: Vec<Line>, place: Place, done: impl FnOnce(Option<What>) + 'static) {
    close();
    let lines = tidy(lines);
    if lines.is_empty() || w.locked.get() { return done(None) }
    crate::crash::step(&"a menu opens");
    let owner = w.shell.hwnd;
    unsafe {
        let catcher = window(w!("AphelionMenu"), "", WS_POPUP, WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, Some(owner));
        // Windows only gives the mouse to a window that can be seen, so it is as good as not there.
        let _ = SetLayeredWindowAttributes(catcher, COLORREF(0), 1, LWA_ALPHA);
        let mut a = RECT::default();
        let _ = GetWindowRect(owner, &mut a);
        let _ = SetWindowPos(catcher, Some(HWND_TOP), a.left, a.top, a.right - a.left, a.bottom - a.top, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        let mut p = POINT::default();
        // From a button: at the top the menu hangs under it, at the foot of the sidebar it stands on it.
        let (under, over, from) = (matches!(place, Place::Under(..)), matches!(place, Place::Over(..)), matches!(place, Place::From(..)));
        match place {
            Place::Mouse => { let _ = GetCursorPos(&mut p); }
            Place::Under(x, y) | Place::From(x, y) => { let k = w.shell.scale(); p = POINT { x: (x * k).round() as i32, y: (y * k).round() as i32 }; let _ = ClientToScreen(owner, &mut p); }
            Place::Over(x, y) => { let k = w.shell.scale(); p = POINT { x: (x * k).round() as i32, y: (y * k).round() as i32 }; let _ = ClientToScreen(owner, &mut p); }
            Place::At(q) => p = q,
        }
        let o = Rc::new(Open { win: Rc::downgrade(w), owner, catcher, under: under || over || from, sheets: RefCell::default(), done: RefCell::new(Some(Box::new(done))), turn: Cell::new(0), mouse: Cell::new(p) });
        OPEN.with(|n| *n.borrow_mut() = Some(o.clone()));
        let s = Sheet::new(owner, p, lines, |w, h, room| {
            // To the other side, or up, where it would leave the screen.
            let left = if under { p.x - w } else if p.x + w > room.right { p.x - w } else { p.x };
            let up = (over || p.y + h > room.bottom) && p.y - h >= room.top;
            (left, if up { p.y - h } else { p.y }, (if left < p.x { 1.0 } else { 0.0 }, up as u8 as f64))
        });
        if let Some(s) = s { o.sheets.borrow_mut().push(s.clone()); s.show() } else { return close() }
        let _ = RegisterHotKey(Some(owner), RETURN, HOT_KEY_MODIFIERS(MOD_NOREPEAT.0), VK_RETURN.0 as u32);
    }
}
/// Nothing was chosen, or something else came in between.
pub fn close() { end(None) }
fn end(what: Option<What>) {
    let Some(o) = OPEN.with(|o| o.borrow_mut().take()) else { return };
    unsafe {
        let _ = UnregisterHotKey(Some(o.owner), RETURN);
        let _ = DestroyWindow(o.catcher);
    }
    for s in o.sheets.take() { s.hide() }
    if let Some(f) = o.done.take() { f(what) }
}
impl Open {
    fn deep(&self) -> usize { self.sheets.borrow().len() }
    /// A press beside the menu closes it and counts for what is there. Only the button that opened it does nothing more: its shadow
    /// reaches over that one, so it would open again at once.
    fn beside(&self, m: u32) {
        let mut p = POINT::default();
        unsafe { let _ = GetCursorPos(&mut p); let _ = ScreenToClient(self.owner, &mut p); }
        let own = self.win.upgrade().is_some_and(|w| { let k = w.shell.scale(); self.under && matches!(w.hit(p.x as f64 / k, p.y as f64 / k), Some(Hit::Menu | Hit::Login | Hit::Marks | Hit::Mark(crate::marks::Which::Folder(_)))) });
        close();
        if !own && matches!(m, WM_LBUTTONDOWN | WM_RBUTTONDOWN) { pass_on(m == WM_RBUTTONDOWN) }
    }
    fn sheet(&self, i: usize) -> Option<Rc<Sheet>> { self.sheets.borrow().get(i).cloned() }
    fn index(&self, h: HWND) -> Option<usize> { self.sheets.borrow().iter().position(|s| s.hwnd == h) }
    /// Only the first `n` stay open.
    fn cut(&self, n: usize) { let gone: Vec<_> = { let mut s = self.sheets.borrow_mut(); let n = n.min(s.len()); s.drain(n..).collect() }; for s in gone { s.hide() } }
    /// Opens the menu that line `i` of sheet `n` leads to. With the keyboard you are on its first line at once.
    fn go_in(&self, n: usize, i: usize, keyboard: bool) {
        let Some(s) = self.sheet(n) else { return };
        let What::Sub(lines) = &s.lines[i].what else { return };
        if self.deep() == n + 2 && s.picked.get() == Some(i) && !keyboard { return }
        self.cut(n + 1);
        s.pick(Some(i));
        let (k, y) = (s.scale, ui::menu_line(&s.looks, i).0 - s.top.get() - 6.0);
        let (left, right, top) = (s.at.x, s.at.x + (s.size.0 * k) as i32, s.at.y + (y * k) as i32);
        let over = (4.0 * k) as i32;
        let new = Sheet::new(self.owner, s.at, tidy(lines.clone()), |w, h, room| {
            let other = right - over + w > room.right && left - w + over >= room.left;
            (if other { left - w + over } else { right - over }, top.min(room.bottom - h).max(room.top), (other as u8 as f64, 0.0))
        });
        let Some(new) = new else { return };
        if keyboard { new.picked.set(ui::menu_step(&new.looks, None, true)) }
        self.sheets.borrow_mut().push(new.clone());
        new.show();
    }
    fn choose(&self, n: usize, i: usize) {
        let Some(s) = self.sheet(n) else { return };
        if !s.looks[i].works() { return }
        match &s.lines[i].what { What::Sub(_) => self.go_in(n, i, false), What::Nothing => {} what => { let what = what.clone(); s.pick(Some(i)); end(Some(what)) } }
    }
    /// The mouse is on sheet `n`.
    fn over(self: &Rc<Self>, n: usize, x: f64, y: f64) {
        let Some(s) = self.sheet(n) else { return };
        let mut p = POINT::default();
        unsafe { let _ = GetCursorPos(&mut p); }
        let was = self.mouse.replace(p);
        let inside = x >= 0.0 && y >= 0.0 && x < s.size.0 && y < s.size.1;
        let to = inside.then(|| ui::menu_under(&s.looks, y + s.top.get())).flatten().filter(|i| s.looks[*i].works());
        // Its menu is open beside it. On the way there the mouse crosses other lines, and none of them is meant.
        if self.deep() > n + 1 {
            if to == s.picked.get() { self.turn.set(self.turn.get() + 1); return }
            let beside = self.sheet(n + 1).map_or(0, |b| b.at.x - s.at.x);
            let turn = self.turn.get() + 1;
            self.turn.set(turn);
            if (p.x - was.x).signum() == beside.signum() && p.x != was.x { let me = self.clone(); return later(0.24, move || if me.turn.get() == turn && is_open() { me.settle(n, to) }) }
        }
        self.settle(n, to);
    }
    fn settle(self: &Rc<Self>, n: usize, to: Option<usize>) {
        let Some(s) = self.sheet(n) else { return };
        if s.picked.get() == to && self.deep() == n + 1 { return }
        self.cut(n + 1);
        s.pick(to);
        let turn = self.turn.get() + 1;
        self.turn.set(turn);
        let Some(i) = to.filter(|i| s.looks[*i].more) else { return };
        let me = self.clone();
        later(0.11, move || if me.turn.get() == turn && is_open() && me.sheet(n).is_some_and(|s| s.picked.get() == Some(i)) { me.go_in(n, i, false) });
    }
}

/// A key while a menu is open. Everything belongs to the menu then; what means nothing to it closes it.
pub fn key(k: VIRTUAL_KEY) -> bool {
    let Some(o) = now() else { return false };
    if matches!(k, VK_SHIFT | VK_CONTROL | VK_LSHIFT | VK_RSHIFT | VK_LCONTROL | VK_RCONTROL | VK_CAPITAL) { return true }
    let Some((n, s)) = o.deep().checked_sub(1).and_then(|n| Some((n, o.sheet(n)?))) else { return false };
    o.turn.set(o.turn.get() + 1);
    let to = |i: Option<usize>| if i.is_some() { s.pick(i); s.bring(i) };
    match k {
        VK_DOWN => to(ui::menu_step(&s.looks, s.picked.get(), true)),
        VK_UP => to(ui::menu_step(&s.looks, s.picked.get(), false)),
        VK_HOME | VK_PRIOR => to(ui::menu_step(&s.looks, None, true)),
        VK_END | VK_NEXT => to(ui::menu_step(&s.looks, None, false)),
        VK_TAB => to(ui::menu_step(&s.looks, s.picked.get(), unsafe { GetKeyState(VK_SHIFT.0 as i32) } >= 0)),
        VK_RIGHT => if let Some(i) = s.picked.get().filter(|i| s.looks[*i].more) { o.go_in(n, i, true) },
        VK_LEFT => if n > 0 { o.cut(n) },
        VK_ESCAPE => if n > 0 { o.cut(n) } else { close() },
        VK_RETURN | VK_SPACE => if let Some(i) = s.picked.get() { if s.looks[i].more { o.go_in(n, i, true) } else { o.choose(n, i) } },
        // Its first letter goes to it, and to the next one with the same letter.
        k if (0x30..=0x5a).contains(&k.0) => {
            let from = s.picked.get().map_or(0, |i| i + 1);
            let all = s.looks.len();
            to((from..from + all).map(|i| i % all).find(|i| s.looks[*i].works() && s.looks[*i].title.chars().next().is_some_and(|c| c.to_uppercase().eq([k.0 as u8 as char]))));
        }
        _ => close(),
    }
    // Alt+F4 still closes the window.
    k != VK_F4
}

impl Sheet {
    /// `near`: a point on the screen it belongs to. `place` gets the size and the room there in pixels, and says where the menu goes and out of which corner it comes.
    fn new(owner: HWND, near: POINT, lines: Vec<Line>, place: impl FnOnce(i32, i32, RECT) -> (i32, i32, (f64, f64))) -> Option<Rc<Sheet>> {
        let scale = unsafe { GetDpiForWindow(owner) } as f64 / 96.0;
        let looks: Vec<Choice> = lines.iter().map(|l| l.look.clone()).collect();
        let (mut w, mut whole) = (0.0, 0.0);
        Canvas::paint(8, 8, scale, |p| (w, whole) = ui::menu_size(p, &looks))?;
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        unsafe { let _ = GetMonitorInfoW(MonitorFromPoint(near, MONITOR_DEFAULTTONEAREST), &mut m); }
        let (room, gap) = (m.rcWork, (6.0 * scale) as i32);
        let h = whole.min((room.bottom - room.top - 2 * gap) as f64 / scale);
        let px = |v: f64| (v * scale).ceil() as i32;
        let (x, y, from) = place(px(w), px(h), RECT { left: room.left + gap, top: room.top + gap, right: room.right - gap, bottom: room.bottom - gap });
        let at = POINT { x: x.min(room.right - gap - px(w)).max(room.left + gap), y: y.min(room.bottom - gap - px(h)).max(room.top + gap) };
        let hwnd = window(w!("AphelionMenu"), "", WS_POPUP, WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, Some(owner));
        Some(Rc::new(Sheet { hwnd, lines, looks, scale, at, size: (w, h), whole, from, picked: Cell::new(None), held: Cell::new(false), top: Cell::new(0.0), on: Cell::new(true), leaving: Cell::new(false), shown: Cell::new(0.0), away: Cell::new((1.0, 0.0)), last: Cell::new(None), ticking: Cell::new(false), picture: RefCell::default(), touch: RefCell::default() }))
    }
    fn show(self: &Rc<Self>) {
        if moves() { self.last.set(Some(Instant::now())) } else { self.shown.set(1.0); self.away.set((0.0, 0.0)) }
        self.draw();
        unsafe { let _ = SetWindowPos(self.hwnd, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW); }
    }
    fn hide(self: Rc<Self>) {
        self.on.set(false);
        if !moves() { self.shown.set(0.0) }
        unsafe { SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE) | WS_EX_TRANSPARENT.0 as isize); }
        self.last.set(Some(Instant::now()));
        GOING.with(|g| g.borrow_mut().push(self.clone()));
        self.push();
    }
    fn pick(self: &Rc<Self>, to: Option<usize>) { if self.picked.replace(to) != to { self.draw() } }
    /// Scrolls until you see this line.
    fn bring(self: &Rc<Self>, i: Option<usize>) {
        let Some((y, h)) = i.map(|i| ui::menu_line(&self.looks, i)) else { return };
        self.scroll(self.top.get().min(y - 30.0).max(y + h + 30.0 - self.size.1));
    }
    fn scroll(self: &Rc<Self>, to: f64) { let to = to.clamp(0.0, (self.whole - self.size.1).max(0.0)); if self.top.replace(to) != to { self.draw() } }
    fn draw(self: &Rc<Self>) {
        if !self.on.get() { return }
        let side = |v: f64| ((v + SHADE * 2.0) * self.scale).ceil() as i32;
        let mut again = false;
        let made = Canvas::paint(side(self.size.0), side(self.size.1), self.scale, |p| {
            p.shift(SHADE, SHADE);
            again = ui::touching(&self.touch, !moves(), || ui::menu(p, &self.looks, self.picked.get(), self.held.get(), self.size, self.top.get())).1;
        });
        if let Some(c) = &made { c.shade(ui::r(SHADE, SHADE, self.size.0, self.size.1), self.scale) }
        if made.is_some() { *self.picture.borrow_mut() = made }
        self.push();
        if again { self.tick(true) }
    }
    fn tick(self: &Rc<Self>, draw: bool) {
        if self.ticking.replace(true) { return }
        let me = Rc::downgrade(self);
        super::frame(0.0, move || if let Some(s) = me.upgrade() { s.ticking.set(false); if draw && s.on.get() { s.draw() } else { s.push() } });
    }
    /// Puts the picture on the screen, a little further in or out than the last time.
    fn push(self: &Rc<Self>) {
        let on = self.on.get();
        if let Some(b) = self.last.get() {
            let by = b.elapsed().as_secs_f64();
            self.shown.set((self.shown.get() + if on { by / 0.07 } else { -by / ui::FOLD.1 }).clamp(0.0, 1.0));
            let (mut x, mut v) = self.away.get();
            if on { ui::swing(&mut x, &mut v, 0.0, ui::UNFOLD.0, by.min(0.05)) } else { v = 0.0 }
            self.away.set(if on && x.abs() < 0.004 && v.abs() < 0.1 { (0.0, 0.0) } else { (x, v) });
            self.last.set(Some(Instant::now()));
        }
        let t = self.shown.get();
        if !on && t == 0.0 {
            unsafe { let _ = DestroyWindow(self.hwnd); }
            let h = self.hwnd;
            return GOING.with(|g| g.borrow_mut().retain(|s| s.hwnd != h));
        }
        if on && t == 1.0 && self.away.get() == (0.0, 0.0) { self.last.set(None) } else { self.tick(on) }
        let pic = self.picture.borrow();
        let Some(c) = &*pic else { return };
        let (k, away) = (self.scale, self.away.get().0);
        let small = (away.abs() > 0.002).then(|| c.scaled(1.0 - 0.08 * away, (SHADE + self.size.0 * self.from.0) * k, (SHADE + self.size.1 * self.from.1) * k)).flatten();
        let c = small.as_ref().unwrap_or(c);
        let p = POINT { x: self.at.x - (SHADE * k).round() as i32, y: self.at.y - (SHADE * k).round() as i32 };
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: (t * 255.0) as u8, AlphaFormat: AC_SRC_ALPHA as u8 };
        let (w, h) = (c.w, c.h);
        unsafe { let _ = UpdateLayeredWindow(self.hwnd, None, Some(&p), Some(&SIZE { cx: w, cy: h }), Some(c.dc), Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA); }
    }
}

/// The click that closed the menu goes to what is under it. The button is still down, so only its beginning is told again.
fn pass_on(right: bool) {
    let swapped = unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0;
    let f = if right != swapped { MOUSEEVENTF_RIGHTDOWN } else { MOUSEEVENTF_LEFTDOWN };
    unsafe { SendInput(&[INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: f, ..Default::default() } } }], size_of::<INPUT>() as i32); }
}
pub unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        if m == WM_MOUSEACTIVATE { return LRESULT(MA_NOACTIVATE as isize) }
        let Some(o) = now() else { return DefWindowProcW(h, m, wp, lp) };
        if h == o.catcher {
            match m {
                WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN => o.beside(m),
                WM_MOUSEMOVE => { o.turn.set(o.turn.get() + 1); }
                WM_MOUSEWHEEL => {}
                _ => return DefWindowProcW(h, m, wp, lp),
            }
            return LRESULT(0);
        }
        let Some((n, s)) = o.index(h).and_then(|n| Some((n, o.sheet(n)?))) else { return DefWindowProcW(h, m, wp, lp) };
        let at = || ((lp.0 as i16) as f64 / s.scale - SHADE, ((lp.0 >> 16) as i16) as f64 / s.scale - SHADE);
        match m {
            WM_MOUSEMOVE => {
                if !s.leaving.replace(true) { watch_leave(h) }
                let (x, y) = at();
                o.over(n, x, y);
            }
            WM_MOUSELEAVE => { s.leaving.set(false); s.held.set(false); if o.deep() == n + 1 { o.turn.set(o.turn.get() + 1); s.pick(None) } }
            WM_LBUTTONDOWN | WM_RBUTTONDOWN => {
                let (x, y) = at();
                // The shadow isn't the menu.
                if x < 0.0 || y < 0.0 || x >= s.size.0 || y >= s.size.1 { o.beside(m) } else { s.held.set(true); s.draw() }
            }
            WM_LBUTTONUP | WM_RBUTTONUP => {
                s.held.set(false);
                let (x, y) = at();
                match (x >= 0.0 && x < s.size.0 && y >= 0.0 && y < s.size.1).then(|| ui::menu_under(&s.looks, y + s.top.get())).flatten() { Some(i) => o.choose(n, i), None => s.draw() }
            }
            WM_MOUSEWHEEL => s.scroll(s.top.get() + super::shell::turned(wp)),
            _ => return DefWindowProcW(h, m, wp, lp),
        }
        LRESULT(0)
    }
}

/// Test builds: what is on the open menus, and a click on one of the lines.
#[cfg(feature = "drive")]
pub fn told() -> String {
    now().map_or("no menu".into(), |o| o.sheets.borrow().iter().map(|s| format!("{:?} on {:?}", s.looks.iter().filter(|l| !l.title.is_empty()).map(|l| format!("{}{}{}", if l.check { "✓ " } else { "" }, l.title, if l.on { "" } else { " (off)" })).collect::<Vec<_>>(), s.picked.get().map(|i| s.looks[i].title.clone()))).collect::<Vec<_>>().join(" → "))
}
/// Where a line is, in points of its window, for a real click.
#[cfg(feature = "drive")]
pub fn spot(title: &str) -> Option<POINT> {
    let o = now()?;
    let all = o.sheets.borrow();
    all.iter().rev().find_map(|s| { let i = s.looks.iter().position(|l| l.title == title)?; let (y, h) = ui::menu_line(&s.looks, i); Some(POINT { x: s.at.x + (40.0 * s.scale) as i32, y: s.at.y + ((y + h / 2.0 - s.top.get()) * s.scale) as i32 }) })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_menu_is_tidy() {
        let a = |t: &str| Line::new(t, "", true, What::Act(t.into()));
        let all = tidy(vec![Line::gap(), a("One"), Line::gap(), Line::gap(), a("Two"), Line::gap()]);
        assert_eq!(all.iter().map(|l| l.look.title.as_str()).collect::<Vec<_>>(), ["One", "", "Two"]);
        assert!(tidy(vec![Line::gap(), Line::gap()]).is_empty());
    }
    #[test]
    fn the_engines_words_are_plain() {
        assert_eq!([plain("Save &as\tCtrl+S"), plain("Rock && roll"), plain("&Kopiera"), plain("&")], ["Save as", "Rock & roll", "Kopiera", ""].map(String::from));
    }
    #[test]
    fn items_become_lines() {
        let all = Line::all(&[Item::act("New Tab", "run:1"), Item::Line, Item::Sub("More".into(), vec![Item::pick("A", "x:1", true)])]);
        assert_eq!((all[0].look.keys.as_str(), all[0].look.works(), all[1].look.works(), all[2].look.more), ("Ctrl+T", true, false, true));
        assert!(matches!(&all[2].what, What::Sub(s) if s[0].look.check && s[0].what == What::Act("x:1".into())));
    }
}
