//! The Windows window around the pages: its bar, floating panels, menus and dialogs.
use super::draw::{self, Canvas, font_name};
use super::menu::{self, Line, Place, What};
use super::web::{Env, View};
use super::{hstr, later};
use crate::app::{self, Item};
use crate::ui::{self, BAR, Hit, Paint, R, ROW1, Spot, r};
use crate::win::{FLOATS, Float, Grip, Win, field_in};
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};
use std::time::Instant;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::DataExchange::IsClipboardFormatAvailable;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, HSTRING, PCWSTR, w};

/// How high the piece with Windows' own buttons is that stays over the page while your tabs are in the sidebar.
pub const STRIP: f64 = 32.0;
/// How far the shadow of a sidebar over the page reaches.
const LEE: f64 = 28.0;
const DARK: ui::C = (0.031, 0.035, 0.039, 1.0);
/// Space around a floating panel for its shadow.
pub(super) const SHADE: f64 = 40.0;
/// What the find field lies on; the same as the panel around it.
const SHEET: ui::C = ui::PANEL;

thread_local!(static WINS: RefCell<HashMap<isize, Weak<Win>>> = RefCell::default());
pub fn win_of(h: HWND) -> Option<Rc<Win>> { WINS.with(|w| w.borrow().get(&(h.0 as isize)).and_then(|w| w.upgrade())) }
pub fn root(h: HWND) -> HWND { unsafe { GetAncestor(h, GA_ROOTOWNER) } }

/// The picture of a page that slides away, and the shadow over the one below. Both are windows over the page, and gone when this is.
/// `at`: where they are on the screen.
/// `under`: the page you go to, as it looked the last time. Only where your fingers pull: a button waits for the page itself.
struct Sheet { sheet: HWND, dark: HWND, under: Cell<Option<HWND>>, picture: Rc<Canvas>, at: POINT }
impl Drop for Sheet { fn drop(&mut self) { for h in [Some(self.sheet), Some(self.dark), self.under.get()].into_iter().flatten() { unsafe { let _ = DestroyWindow(h); } } } }

pub struct Shell {
    trip: RefCell<Option<Sheet>>,
    pub hwnd: HWND,
    pub bar: HWND,
    pub stage: HWND,
    /// Over the page, beside the sidebar: minimize, maximize and close, and the rest of it moves the window.
    strip: HWND,
    /// What of it can be pressed, and where the mouse is and which one it holds.
    keys: RefCell<Vec<(R, Hit)>>,
    on_keys: RefCell<(Option<Hit>, Option<Hit>)>,
    /// How wide you made the sidebar, and its shadow while it lies over the page.
    wide: Cell<f64>,
    lee: HWND,
    leeward: Cell<Option<(i32, i32)>>,
    /// When the wheel turned last over the sidebar, to know where one swipe ends.
    wheeled: Cell<Option<Instant>>,
    pub edit: HWND,
    /// Only holds the text box. The panel around it is a picture, and those can't have anything inside.
    find: HWND,
    find_edit: HWND,
    /// What you looked for on a page, while the name of a group is in the field.
    kept: RefCell<Option<String>>,
    cover: HWND,
    /// Darkens the page while you look at another one over it. How far it is, whether it should be there, and since when it moves.
    shade: HWND,
    shaded: Cell<(f64, bool, Option<Instant>)>,
    tips: HWND,
    floats: [Panel; FLOATS.len()],
    pub private: bool,
    /// A private window has an engine of its own. The others use their profiles'.
    pub env: RefCell<Option<Rc<Env>>>,
    win: OnceCell<Weak<Win>>,
    text: RefCell<String>,
    typing: Cell<bool>,
    /// Return comes to Aphelion instead of the page.
    holding: Cell<bool>,
    /// Aphelion itself is changing the text, nobody is typing.
    quiet: Cell<bool>,
    field: Cell<COLORREF>,
    brush: Cell<HBRUSH>,
    font: Cell<HFONT>,
    /// How high a line of it is.
    line: Cell<i32>,
    /// The bar as it was drawn last, without its line of light.
    bare: RefCell<Option<Canvas>>,
    /// How large the area around the page was when it was drawn last.
    was: Cell<(i32, i32)>,
    grips: [Cell<Option<R>>; 4],
    dragging: Cell<Option<Grip>>,
    hot: Cell<Option<Grip>>,
    hint: RefCell<HSTRING>,
    full: Cell<Option<WINDOWPLACEMENT>>,
    zoomed: Cell<bool>,
    leaving: Cell<bool>,
    /// An edge of the window is being pulled, and the pages are to follow with the next picture.
    pulled: Cell<bool>,
    placing: Cell<bool>,
    caption: RefCell<Vec<(R, Hit)>>,
    pub escapes: Cell<(u8, Option<Instant>)>,
    /// A link was just middle-clicked, so its tab opens behind.
    pub middle: Cell<Option<Instant>>,
    /// The window takes the keyboard for itself, so it doesn't pass it on to the page.
    keeping: Cell<bool>,
}

fn class(name: PCWSTR, f: WNDPROC, double: bool) {
    unsafe {
        let me: HINSTANCE = GetModuleHandleW(None).unwrap().into();
        let c = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: f, hInstance: me, lpszClassName: name, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hIcon: LoadIconW(Some(me), PCWSTR(1 as _)).unwrap_or_default(), style: if double { CS_DBLCLKS } else { WNDCLASS_STYLES(0) }, ..Default::default()
        };
        RegisterClassExW(&c);
    }
}
pub fn classes() {
    class(w!("AphelionMain"), Some(main_proc), false);
    class(w!("AphelionBar"), Some(bar_proc), true);
    class(w!("AphelionStrip"), Some(strip_proc), true);
    class(w!("AphelionStage"), Some(stage_proc), false);
    class(w!("AphelionPanel"), Some(panel_proc), false);
    class(w!("AphelionMenu"), Some(menu::proc), false);
    class(w!("AphelionFind"), Some(find_proc), false);
    class(w!("AphelionCover"), Some(cover_proc), true);
    class(w!("AphelionSlot"), Some(slot_proc), false);
    class(w!("AphelionShade"), Some(shade_proc), false);
    class(w!("AphelionSmall"), Some(small_proc), false);
}
pub fn window(name: PCWSTR, title: &str, style: WINDOW_STYLE, ex: WINDOW_EX_STYLE, parent: Option<HWND>) -> HWND {
    unsafe { CreateWindowExW(ex, name, &hstr(title), style, CW_USEDEFAULT, 0, 10, 10, parent, None, Some(GetModuleHandleW(None).unwrap().into()), None).expect("window") }
}
fn dwm(h: HWND, what: DWMWINDOWATTRIBUTE, v: u32) { unsafe { let _ = DwmSetWindowAttribute(h, what, (&v as *const u32).cast(), 4); } }
fn point(l: LPARAM) -> (i32, i32) { (l.0 as i16 as i32, (l.0 >> 16) as i16 as i32) }
fn low(w: WPARAM) -> u32 { (w.0 & 0xffff) as u32 }
fn rgb(c: ui::C) -> COLORREF { let b = |v: f64| (v * 255.0).round() as u32; COLORREF(b(c.0) | b(c.1) << 8 | b(c.2) << 16) }
fn client(h: HWND) -> (i32, i32) { let mut c = RECT::default(); unsafe { let _ = GetClientRect(h, &mut c); } (c.right, c.bottom) }
fn paint(h: HWND, f: impl FnOnce(HDC)) { paint_in(h, |dc, _| f(dc)) }
/// With the part that has to be drawn.
fn paint_in(h: HWND, f: impl FnOnce(HDC, RECT)) {
    let mut p = PAINTSTRUCT::default();
    unsafe { let dc = BeginPaint(h, &mut p); f(dc, p.rcPaint); let _ = EndPaint(h, &p); }
}
fn flat(dc: HDC, w: i32, h: i32, c: ui::C) { unsafe { let b = CreateSolidBrush(rgb(c)); FillRect(dc, &RECT { left: 0, top: 0, right: w, bottom: h }, b); let _ = DeleteObject(b.into()); } }
fn edge(h: HWND) -> i32 { unsafe { let d = GetDpiForWindow(h); GetSystemMetricsForDpi(SM_CYSIZEFRAME, d) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, d) } }

impl Shell {
    pub fn new(private: bool) -> Shell {
        let hwnd = window(w!("AphelionMain"), if private { "Aphelion Private" } else { "Aphelion" }, WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, WINDOW_EX_STYLE(0), None);
        let child = WS_CHILD | WS_VISIBLE | WS_CLIPCHILDREN | WS_CLIPSIBLINGS;
        let none = WINDOW_EX_STYLE(0);
        let stage = window(w!("AphelionStage"), "", child, none, Some(hwnd));
        let strip = window(w!("AphelionStrip"), "", WS_CHILD | WS_CLIPSIBLINGS, none, Some(hwnd));
        let bar = window(w!("AphelionBar"), "", child, none, Some(hwnd));
        let cover = window(w!("AphelionCover"), "", WS_CHILD | WS_CLIPSIBLINGS, none, Some(hwnd));
        let edit_style = WS_CHILD | WINDOW_STYLE(ES_AUTOHSCROLL as u32);
        let edit = window(w!("EDIT"), "", edit_style, none, Some(bar));
        let find = window(w!("AphelionFind"), "", WS_POPUP | WS_CLIPCHILDREN, WS_EX_TOOLWINDOW, Some(hwnd));
        let find_edit = window(w!("EDIT"), "", edit_style | WS_VISIBLE, none, Some(find));
        // The mouse goes right through it.
        let shade = window(w!("AphelionShade"), "", WS_POPUP, WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, Some(hwnd));
        let lee = window(w!("AphelionShade"), "", WS_POPUP, WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, Some(hwnd));
        let tips = window(TOOLTIPS_CLASSW, "", WS_POPUP | WINDOW_STYLE(TTS_ALWAYSTIP | TTS_NOPREFIX), WS_EX_TOPMOST, Some(hwnd));
        dwm(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, 1);
        dwm(find, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND.0 as u32);
        let s = Shell {
            trip: RefCell::default(),
            strip, keys: RefCell::default(), on_keys: RefCell::default(), wide: Cell::new(app::pref("side_width").parse().unwrap_or(ui::WIDE.1)), lee, leeward: Cell::new(None), wheeled: Cell::new(None),
            hwnd, bar, stage, edit, find, find_edit, kept: RefCell::default(), cover, shade, shaded: Cell::default(), tips, floats: FLOATS.map(|f| Panel::new(f, hwnd)), private,
            env: RefCell::new(private.then(|| super::ways::private(false))), win: OnceCell::new(), text: RefCell::default(), typing: Cell::new(false), holding: Cell::new(false), quiet: Cell::new(false),
            pulled: Cell::new(false), placing: Cell::new(false), field: Cell::new(COLORREF(0xffffffff)), brush: Cell::default(), font: Cell::default(), line: Cell::new(19), bare: RefCell::default(), was: Cell::default(), grips: Default::default(), dragging: Cell::new(None), hot: Cell::new(None), hint: RefCell::default(), full: Cell::new(None), zoomed: Cell::new(false), leaving: Cell::new(false),
            caption: RefCell::default(), escapes: Cell::new((0, None)), middle: Cell::new(None), keeping: Cell::new(false),
        };
        unsafe {
            let _ = SetWindowTheme(tips, w!("DarkMode_Explorer"), None);
            let mut t = TTTOOLINFOW { cbSize: size_of::<TTTOOLINFOW>() as u32, uFlags: TTF_IDISHWND | TTF_SUBCLASS, hwnd: bar, uId: bar.0 as usize, lpszText: windows::core::PWSTR(w!("").0 as _), ..Default::default() };
            SendMessageW(tips, TTM_ADDTOOLW, None, Some(LPARAM(&mut t as *mut _ as isize)));
            SendMessageW(tips, TTM_ACTIVATE, Some(WPARAM(0)), None);
            for (e, hint) in [(edit, w!("Search or type a site")), (find_edit, w!("Find on this page"))] {
                SendMessageW(e, EM_SETCUEBANNER, Some(WPARAM(1)), Some(LPARAM(hint.0 as isize)));
                SendMessageW(e, EM_SETLIMITTEXT, Some(WPARAM(30000)), None);
                let _ = SetWindowTheme(e, w!("DarkMode_Explorer"), None);
                let _ = SetWindowSubclass(e, Some(edit_proc), 1, 0);
            }
        }
        // The bar lies over the strip, and that over the pages.
        unsafe { let _ = SetWindowPos(bar, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); }
        s.fonts();
        s.first_place();
        s
    }
    pub fn bind(&self, w: &Rc<Win>) {
        let _ = self.win.set(Rc::downgrade(w));
        for h in self.all() { WINS.with(|m| m.borrow_mut().insert(h.0 as isize, Rc::downgrade(w))); }
        self.layout();
    }
    fn all(&self) -> Vec<HWND> { [self.hwnd, self.bar, self.strip, self.stage, self.edit, self.find, self.find_edit, self.cover].into_iter().chain(self.floats.iter().map(|p| p.hwnd)).collect() }
    /// What every open panel looks like, and where it is.
    #[cfg(feature = "drive")]
    pub fn panels(&self, mut f: impl FnMut(usize, R, &Canvas)) { for p in self.floats.iter().filter(|p| p.on.get()) { if let Some(c) = &*p.picture.borrow() { f(p.kind as usize, p.at.get(), c) } } }
    fn at(&self, f: Float) -> &Panel { &self.floats[f as usize] }
    fn win(&self) -> Option<Rc<Win>> { self.win.get()?.upgrade() }
    pub fn scale(&self) -> f64 { unsafe { GetDpiForWindow(self.hwnd) as f64 / 96.0 } }
    fn px(&self, v: f64) -> i32 { (v * self.scale()).round() as i32 }

    // ── window ──

    /// Where you left the last window, if that is still on a screen.
    fn first_place(&self) {
        let old: Vec<i32> = app::with(|a| a.store.borrow().get("frame")).unwrap_or_default().split(' ').filter_map(|n| n.parse().ok()).collect();
        let others = app::windows().len() as i32;
        unsafe {
            if let [x, y, w, h, z] = old[..] {
                let at = RECT { left: x, top: y, right: x + w, bottom: y + h };
                if w > 300 && h > 200 && !MonitorFromRect(&at, MONITOR_DEFAULTTONULL).is_invalid() {
                    let d = self.px(28.0) * others;
                    let _ = SetWindowPos(self.hwnd, None, x + d, y + d, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
                    return self.zoomed.set(z == 1 && !self.private);
                }
            }
            let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTOPRIMARY), &mut m);
            let (sw, sh) = (m.rcWork.right - m.rcWork.left, m.rcWork.bottom - m.rcWork.top);
            let (w, h) = (self.px(1320.0).min(sw * 94 / 100), self.px(860.0).min(sh * 94 / 100));
            let _ = SetWindowPos(self.hwnd, None, m.rcWork.left + (sw - w) / 2, m.rcWork.top + (sh - h) / 2, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }
    fn on_screen(&self, x: f64, y: f64) -> POINT { let mut p = POINT { x: self.px(x), y: self.px(y) }; unsafe { let _ = ClientToScreen(self.hwnd, &mut p); } p }
    /// The same point, from the top left of another window.
    pub fn point_in(&self, other: &Shell, x: f64, y: f64) -> (f64, f64) {
        let mut p = self.on_screen(x, y);
        unsafe { let _ = ScreenToClient(other.hwnd, &mut p); }
        (p.x as f64 / other.scale(), p.y as f64 / other.scale())
    }
    /// As large as `from`, with its own point `to` where `at` is in that window. All of it stays on the screen.
    pub fn land_at(&self, from: &Shell, at: (f64, f64), to: (f64, f64)) {
        let p = from.on_screen(at.0, at.1);
        self.zoomed.set(false);
        unsafe {
            let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST), &mut m);
            let mut old = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
            let _ = GetWindowPlacement(from.hwnd, &mut old);
            let (o, room) = (old.rcNormalPosition, m.rcWork);
            let (w, h) = ((o.right - o.left).min(room.right - room.left), (o.bottom - o.top).min(room.bottom - room.top));
            // The frame around it can't be seen, and may lie outside.
            let e = edge(self.hwnd);
            let x = (p.x - self.px(to.0) - e).min(room.right - w + e).max(room.left - e);
            let y = (p.y - self.px(to.1)).min(room.bottom - h + e).max(room.top);
            let _ = SetWindowPos(self.hwnd, None, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }
    fn remember_place(&self) {
        let mut p = self.full.get().unwrap_or(WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() });
        if self.private || (self.full.get().is_none() && unsafe { GetWindowPlacement(self.hwnd, &mut p) }.is_err()) { return }
        // This position doesn't count the taskbar when it is on the top or left; close enough to land on the same screen.
        let r = p.rcNormalPosition;
        let big = p.showCmd == SW_SHOWMAXIMIZED.0 as u32 || p.flags.contains(WPF_RESTORETOMAXIMIZED);
        app::with(|a| a.store.borrow().set("frame", &format!("{} {} {} {} {}", r.left, r.top, r.right - r.left, r.bottom - r.top, big as i32)).ok());
    }
    /// Windows itself lets it grow into its place.
    pub fn show(&self, _first: bool) {
        unsafe {
            let _ = ShowWindow(self.hwnd, if self.zoomed.get() { SW_SHOWMAXIMIZED } else { SW_SHOWNORMAL });
            let _ = SetForegroundWindow(self.hwnd);
        }
    }
    /// Leaves the window, and everything that floats over it, out of screenshots and shared screens.
    pub fn unseen(&self, on: bool) {
        let how = if on { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE };
        for h in [self.hwnd, self.find, self.tips].into_iter().chain(self.floats.iter().map(|p| p.hwnd)) { unsafe {
            // Before Windows 10 from 2004 it can only be black there, not gone.
            if SetWindowDisplayAffinity(h, how).is_err() && on { let _ = SetWindowDisplayAffinity(h, WDA_MONITOR); }
        } }
    }
    pub fn front(&self) {
        unsafe {
            if IsIconic(self.hwnd).as_bool() { let _ = ShowWindow(self.hwnd, SW_RESTORE); }
            let _ = SetForegroundWindow(self.hwnd);
        }
    }
    pub fn close(&self) { unsafe { let _ = PostMessageW(Some(self.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)); } }
    pub fn minimize(&self) { unsafe { let _ = ShowWindow(self.hwnd, SW_MINIMIZE); } }
    pub fn zoom(&self) { unsafe { let _ = ShowWindow(self.hwnd, if IsZoomed(self.hwnd).as_bool() { SW_RESTORE } else { SW_MAXIMIZE }); } }
    pub fn redraw(&self) { unsafe { let _ = InvalidateRect(Some(self.bar), None, false); } }
    /// Only this part of the bar has changed.
    pub fn redraw_in(&self, at: R) { unsafe { let _ = InvalidateRect(Some(self.bar), Some(&self.around(at)), false); } }
    fn around(&self, at: R) -> RECT { let k = self.scale(); RECT { left: (at.x * k).floor() as i32, top: (at.y * k).floor() as i32, right: ((at.x + at.w) * k).ceil() as i32, bottom: ((at.y + at.h) * k).ceil() as i32 } }
    /// What is behind the pages, and behind the buttons over them.
    pub fn redraw_stage(&self) { unsafe { let _ = InvalidateRect(Some(self.stage), None, false); let _ = InvalidateRect(Some(self.strip), None, false); } }
    pub fn redraw_stage_in(&self, at: R) {
        let at = RECT { left: self.px(at.x), top: self.px(at.y), right: self.px(at.x + at.w), bottom: self.px(at.y + at.h) };
        unsafe { let _ = InvalidateRect(Some(self.stage), Some(&at), false); }
    }
    /// You asked the system for less movement.
    pub fn calm(&self) -> bool { !moves() }
    /// Only the page is on screen, nothing around it.
    pub fn bare(&self) -> bool { self.is_full() }
    pub fn draw_now(&self) { unsafe { let _ = UpdateWindow(self.bar); } }
    pub fn restyle(&self) {
        let Some(w) = self.win() else { return };
        for p in self.floats.iter().filter(|p| p.on.get()) { p.draw(&w) }
        unsafe { let _ = InvalidateRect(Some(self.hwnd), None, false); let _ = InvalidateRect(Some(self.stage), None, false); }
    }
    pub fn frame(&self) -> (f64, bool, bool) { (if ui::beside() { 8.0 } else { 12.0 }, true, unsafe { IsZoomed(self.hwnd).as_bool() }) }
    pub fn stage(&self) -> (f64, f64) { let (w, h) = client(self.stage); (w as f64 / self.scale(), h as f64 / self.scale()) }
    fn width(&self) -> f64 { client(self.bar).0 as f64 / self.scale() }

    /// The window, sidebar and all.
    pub fn whole(&self) -> (f64, f64) { let ((w, h), k) = (client(self.hwnd), self.scale()); (w as f64 / k, h as f64 / k) }
    /// How wide the sidebar is when it is there. A page always has room beside it.
    pub fn wide(&self) -> f64 { self.wide.get().min(self.whole().0 - 300.0).clamp(ui::WIDE.0, ui::WIDE.2).round() }
    pub fn set_wide(&self, w: f64) { self.wide.set(w) }
    /// Where a window in this one is.
    fn lies(&self, h: HWND) -> RECT {
        let (mut at, mut p) = (RECT::default(), POINT::default());
        unsafe { let _ = GetWindowRect(h, &mut at); let _ = ClientToScreen(self.hwnd, &mut p); }
        RECT { left: at.left - p.x, top: at.top - p.y, right: at.right - p.x, bottom: at.bottom - p.y }
    }
    /// Where the page area begins, from the left and from the top.
    pub fn side(&self) -> f64 { self.lies(self.stage).left as f64 / self.scale() }
    pub fn high(&self) -> f64 { self.lies(self.stage).top as f64 / self.scale() }
    /// How far from the left edge there is sidebar, beside the page or over it.
    pub fn reach(&self) -> f64 { if unsafe { IsWindowVisible(self.bar) }.as_bool() { (self.lies(self.bar).right as f64 / self.scale()).max(0.0) } else { 0.0 } }
    pub fn mouse_in_side(&self) -> bool {
        let (mut p, k) = (POINT::default(), self.scale());
        unsafe { let _ = GetCursorPos(&mut p); let _ = ScreenToClient(self.hwnd, &mut p); }
        let (x, y) = (p.x as f64 / k, p.y as f64 / k);
        // A little beside it still counts, also past the edge of the window.
        x > -60.0 && x < self.wide() + 16.0 && y > -10.0 && y < self.whole().1 + 10.0
    }
    /// Puts the bar and the page area where they belong right now. The sidebar comes in from the left, and the row of tabs from above.
    pub fn stand(&self) {
        let Some(w) = self.win() else { return };
        let ((full, tall), (part, slid, down)) = (client(self.hwnd), w.side_now());
        if full == 0 || tall == 0 { return }
        // The introduction has all of it below the buttons of the window.
        let (only, beside, wide, solo) = (self.is_full(), w.beside(), self.px(self.wide()), w.look_alone());
        let (out, bar) = (part.max(slid), w.high());
        let x = ((out - 1.0) * wide as f64).round() as i32;
        let (from, high) = if only { (0, 0) } else { (((part * wide as f64).round() as i32).max(0), self.px(if solo { 36.0 } else { STRIP + (bar - STRIP) * down })) };
        let gone = if beside { only || out < 0.004 } else { false };
        let put = |h: HWND, after: Option<HWND>, x: i32, y: i32, w: i32, t: i32| unsafe { let _ = SetWindowPos(h, after, x, y, w, t, SWP_NOACTIVATE | if after.is_none() { SWP_NOZORDER } else { SET_WINDOW_POS_FLAGS(0) }); };
        let show = |h: HWND, on: bool| unsafe { if IsWindowVisible(h).as_bool() != on || GetWindowLongPtrW(h, GWL_STYLE) as u32 & WS_VISIBLE.0 != on as u32 * WS_VISIBLE.0 { let _ = ShowWindow(h, if on { SW_SHOWNA } else { SW_HIDE }); } };
        let was = self.lies(self.stage);
        if beside { put(self.bar, None, x, 0, wide, tall) } else { put(self.bar, None, 0, if only || solo { 0 } else { high - self.px(bar) }, full, if only { 0 } else if solo { high } else { self.px(bar) }) }
        put(self.strip, Some(self.bar), from, 0, full - from, self.px(STRIP));
        put(self.stage, Some(self.strip), from, high, full - from, tall - high);
        show(self.bar, !gone);
        show(self.strip, beside && !only);
        self.place_lee((beside && !only && slid > 0.004 && part < 0.5).then_some((x + wide, tall)));
        // What the engine puts over a page itself, like a list to choose from, has to know.
        if (was.left, was.top) != (from, high) { for t in w.tabs.borrow().iter() { if let Some(v) = &*t.view.borrow() { v.moved() } } }
    }
    /// The shadow beside a sidebar that lies over the page. `at`: where that ends, and how high it is.
    fn place_lee(&self, at: Option<(i32, i32)>) {
        let Some((x, tall)) = at else { if self.leeward.take().is_some() { unsafe { let _ = ShowWindow(self.lee, SW_HIDE); } } return };
        let was = self.leeward.replace(at);
        let mut p = POINT { x, y: 0 };
        unsafe { let _ = ClientToScreen(self.hwnd, &mut p); }
        if was.is_some_and(|w| w.1 == tall) { unsafe { let _ = SetWindowPos(self.lee, None, p.x, p.y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE); } return }
        let (k, wide) = (self.scale(), self.px(LEE));
        let made = Canvas::paint(wide, tall, k, |b| {
            let h = tall as f64 / k;
            b.fill(r(0.0, 0.0, 1.0, h), 0.0, (1.0, 1.0, 1.0, 0.08));
            b.fade(r(1.0, 0.0, 9.0, h), (0.0, 0.0, 0.0, 0.34), (0.0, 0.0, 0.0, 0.14), true);
            b.fade(r(10.0, 0.0, LEE - 10.0, h), (0.0, 0.0, 0.0, 0.14), (0.0, 0.0, 0.0, 0.0), true);
        });
        let Some(c) = made else { return };
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        unsafe {
            let _ = UpdateLayeredWindow(self.lee, None, Some(&p), Some(&SIZE { cx: c.w, cy: c.h }), Some(c.dc), Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA);
            // Under every panel.
            let _ = SetWindowPos(self.lee, Some(self.floats[0].hwnd), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
    }
    /// The mouse is on one of Windows' buttons over the page, or on none of them.
    fn over_keys(&self, at: Option<(f64, f64)>) {
        let on = at.and_then(|(x, y)| self.keys.borrow().iter().find(|k| k.0.has(x, y)).map(|k| k.1.clone()));
        if self.on_keys.borrow().0 != on { self.on_keys.borrow_mut().0 = on; unsafe { let _ = InvalidateRect(Some(self.strip), None, false); } }
    }

    pub fn layout(&self) {
        let (w, h) = client(self.hwnd);
        if w == 0 || h == 0 { return }
        self.stand();
        unsafe { let _ = SetWindowPos(self.cover, Some(HWND_TOP), 0, 0, w, h, SWP_NOACTIVATE); }
        self.place_edit();
        self.place_shade();
        if let Some(w) = self.win() { for f in FLOATS { if self.at(f).on.get() { w.show(f) } } }
        self.redraw();
    }
    /// The window moved, and what floats over it goes along.
    fn carry(&self) {
        for p in self.floats.iter().filter(|p| p.on.get()) { p.push() }
        self.place_find();
        self.place_shade();
        self.place_lee(self.leeward.get());
    }
    fn place_shade(&self) {
        if self.shaded.get().0 == 0.0 { return }
        let ((w, h), mut p) = (client(self.stage), POINT::default());
        // Under every panel.
        unsafe { let _ = ClientToScreen(self.stage, &mut p); let _ = SetWindowPos(self.shade, Some(self.floats[0].hwnd), p.x, p.y, w, h, SWP_NOACTIVATE); }
    }
    pub fn dim(&self, on: bool) {
        let (at, was, _) = self.shaded.get();
        if on == was { return }
        self.shaded.set((if self.calm() { on as u8 as f64 } else { at.max(0.01) }, on, Some(Instant::now())));
        self.place_shade();
        self.dimming();
    }
    fn dimming(&self) {
        let (at, on, since) = self.shaded.get();
        let by = since.map_or(0.0, |t| t.elapsed().as_secs_f64());
        let at = (at + if on { by / 0.2 } else { -by / 0.15 }).clamp(0.0, 1.0);
        let done = at == on as u8 as f64;
        self.shaded.set((at, on, (!done).then(Instant::now)));
        unsafe {
            let _ = SetLayeredWindowAttributes(self.shade, COLORREF(0), (at * (2.0 - at) * 120.0) as u8, LWA_ALPHA);
            let _ = ShowWindow(self.shade, if at > 0.0 && !IsWindowVisible(self.cover).as_bool() { SW_SHOWNOACTIVATE } else { SW_HIDE });
        }
        if done { return }
        let me = self.win.get().cloned();
        super::frame(0.0, move || if let Some(w) = me.and_then(|w| w.upgrade()) { w.shell.dimming() });
    }
    /// A page is about to leave: its picture lies where it is.
    pub fn sheet(&self, picture: Rc<Canvas>, at: R, _v: &View, back: bool) {
        let mut p = POINT { x: self.px(at.x), y: self.px(at.y) };
        let (sheet, dark) = (self.pane(), self.pane());
        unsafe {
            let _ = ClientToScreen(self.stage, &mut p);
            let round = self.px(ui::ROUND * 2.0);
            SetWindowRgn(dark, Some(CreateRoundRectRgn(0, 0, picture.w + 1, picture.h + 1, round, round)), false);
            // Under the panels, and the shadow under the sheet.
            let _ = SetWindowPos(sheet, Some(self.floats[0].hwnd), p.x, p.y, picture.w, picture.h, SWP_NOACTIVATE);
            let _ = SetWindowPos(dark, Some(sheet), p.x, p.y, picture.w, picture.h, SWP_NOACTIVATE);
        }
        *self.trip.borrow_mut() = Some(Sheet { sheet, dark, under: Cell::new(None), picture, at: p });
        self.slide_sheet(0.0, back);
        if let Some(q) = &*self.trip.borrow() { unsafe { let _ = ShowWindow(q.sheet, SW_SHOWNOACTIVATE); let _ = ShowWindow(q.dark, SW_SHOWNOACTIVATE); } }
    }
    /// `x`: how far it is, from 0 to 1. Back it goes to the right, forward to the left. Only what is still over the page is shown.
    pub fn slide_sheet(&self, x: f64, back: bool) {
        let q = self.trip.borrow();
        let Some(q) = &*q else { return };
        let gone = ((x * q.picture.w as f64).round() as i32).clamp(0, q.picture.w - 1);
        let (at, from) = if back { (POINT { x: q.at.x + gone, y: q.at.y }, POINT::default()) } else { (q.at, POINT { x: gone, y: 0 }) };
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        unsafe {
            let _ = SetLayeredWindowAttributes(q.dark, COLORREF(0), (82.0 * (1.0 - x)) as u8, LWA_ALPHA);
            let _ = UpdateLayeredWindow(q.sheet, None, Some(&at), Some(&SIZE { cx: q.picture.w - gone, cy: q.picture.h }), Some(q.picture.dc), Some(&from), COLORREF(0), Some(&blend), ULW_ALPHA);
        }
    }
    pub fn no_sheet(&self) { self.trip.take(); }
    /// A window that only shows a picture, and that the mouse goes right through.
    fn pane(&self) -> HWND { window(w!("AphelionShade"), "", WS_POPUP, WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, Some(self.hwnd)) }
    /// What lies below the sheet while your fingers pull it. Nothing: an empty page.
    pub fn under(&self, seen: Option<Rc<Canvas>>) {
        let q = self.trip.borrow();
        let Some(q) = &*q else { return };
        let (w, h) = (q.picture.w, q.picture.h);
        // The window had another size then, so that picture would not fit.
        let Some(c) = seen.filter(|c| (c.w, c.h) == (w, h)).or_else(|| if q.under.get().is_some() { None } else { Canvas::paint(w, h, 1.0, |b| b.fill(R { x: 0.0, y: 0.0, w: w as f64, h: h as f64 }, self.px(ui::ROUND) as f64, (0.067, 0.071, 0.078, 1.0))).map(Rc::new) }) else { return };
        let u = q.under.get().unwrap_or_else(|| { let u = self.pane(); q.under.set(Some(u)); u });
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        unsafe {
            let _ = UpdateLayeredWindow(u, None, Some(&q.at), Some(&SIZE { cx: w, cy: h }), Some(c.dc), Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA);
            let _ = SetWindowPos(u, Some(q.dark), 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW);
        }
    }
    /// The page that is on its way out, as it looked.
    pub fn top(&self) -> Option<Rc<Canvas>> { self.trip.borrow().as_ref().map(|q| q.picture.clone()) }
    /// It has left. What lies below stays a moment longer.
    pub fn no_top(&self) { if let Some(q) = &*self.trip.borrow() { for h in [q.sheet, q.dark] { unsafe { let _ = ShowWindow(h, SW_HIDE); } } } }
    fn place_find(&self) {
        // It lies in whichever panel with a field is open.
        let Some((at, t)) = [Float::Find, Float::Group, Float::Space].into_iter().find_map(|f| Some((self.at(f), field_in(f)?)).filter(|q| q.0.on.get())).map(|q| (q.0.at.get(), q.1)) else { return };
        let mut p = POINT { x: self.px(at.x + t.x), y: self.px(at.y + t.y) };
        unsafe {
            let _ = ClientToScreen(self.hwnd, &mut p);
            let _ = SetWindowPos(self.find, None, p.x, p.y, self.px(t.w), self.px(t.h), SWP_NOZORDER | SWP_NOACTIVATE);
            let _ = SetWindowPos(self.find_edit, None, 0, 0, self.px(t.w), self.px(t.h), SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }
    /// For videos and games that fill the screen, and F11.
    pub fn fullscreen(&self, on: bool) {
        if on == self.full.get().is_some() { return }
        unsafe {
            if on {
                let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
                let _ = GetWindowPlacement(self.hwnd, &mut p);
                self.full.set(Some(p));
                let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
                let _ = GetMonitorInfoW(MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST), &mut m);
                SetWindowLongPtrW(self.hwnd, GWL_STYLE, (WS_POPUP | WS_VISIBLE | WS_CLIPCHILDREN).0 as isize);
                let b = m.rcMonitor;
                let _ = SetWindowPos(self.hwnd, Some(HWND_TOP), b.left, b.top, b.right - b.left, b.bottom - b.top, SWP_FRAMECHANGED);
            } else if let Some(p) = self.full.take() {
                SetWindowLongPtrW(self.hwnd, GWL_STYLE, (WS_OVERLAPPEDWINDOW | WS_VISIBLE | WS_CLIPCHILDREN).0 as isize);
                let _ = SetWindowPlacement(self.hwnd, &p);
                let _ = SetWindowPos(self.hwnd, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED);
            }
        }
        self.layout();
        if let Some(w) = self.win() { w.place() }
    }
    pub fn is_full(&self) -> bool { self.full.get().is_some() }

    // ── address and find ──

    fn fonts(&self) {
        unsafe {
            let f = CreateFontW(-self.px(13.0), 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, &font_name());
            for e in [self.edit, self.find_edit] { SendMessageW(e, WM_SETFONT, Some(WPARAM(f.0 as usize)), Some(LPARAM(1))); }
            let (dc, mut m) = (GetDC(None), TEXTMETRICW::default());
            let was = SelectObject(dc, f.into());
            if GetTextMetricsW(dc, &mut m).as_bool() { self.line.set(m.tmHeight) }
            SelectObject(dc, was);
            ReleaseDC(None, dc);
            let old = self.font.replace(f);
            if !old.is_invalid() { let _ = DeleteObject(old.into()); }
        }
    }
    fn place_edit(&self) {
        let Some(w) = self.win().filter(|_| self.typing.get()) else { return };
        let a = ui::address_text(&w.look(), self.width());
        // As high as its words, so they stand where the others do.
        let h = self.line.get().clamp(1, self.px(a.h));
        unsafe { let _ = SetWindowPos(self.edit, None, self.px(a.x), self.px(a.y) + (self.px(a.h) - h) / 2, self.px(a.w), h, SWP_NOZORDER | SWP_NOACTIVATE); }
    }
    fn read(&self, e: HWND) -> String {
        let mut b = vec![0u16; unsafe { GetWindowTextLengthW(e) } as usize + 1];
        let n = unsafe { GetWindowTextW(e, &mut b) } as usize;
        String::from_utf16_lossy(&b[..n])
    }
    pub fn typing(&self) -> bool { self.typing.get() }
    /// The engine keeps Return to itself, and the page would send its form. A script in the page could stop that, but then the page
    /// could also pretend you pressed it, and get a password you never chose. So Windows holds it, only while you are on a saved login.
    pub fn hold_return(&self, on: bool) {
        if self.holding.replace(on) == on { return }
        unsafe { if !on { let _ = UnregisterHotKey(Some(self.hwnd), 1); } else if RegisterHotKey(Some(self.hwnd), 1, MOD_NOREPEAT, VK_RETURN.0 as u32).is_err() { self.holding.set(false) } }
    }
    /// In the address or in the find field.
    pub fn writing(&self) -> bool { let f = unsafe { GetFocus() }; f == self.edit || f == self.find_edit }
    pub fn address(&self) -> String { if self.typing.get() { self.read(self.edit) } else { self.text.borrow().clone() } }
    pub fn set_address(&self, t: &str) {
        *self.text.borrow_mut() = t.into();
        self.redraw();
    }
    pub fn focus_address(&self, t: &str, hint: &str) {
        self.typing.set(true);
        *self.hint.borrow_mut() = hstr(hint);
        unsafe { SendMessageW(self.edit, EM_SETCUEBANNER, Some(WPARAM(1)), Some(LPARAM(self.hint.borrow().as_ptr() as isize))); }
        self.write(self.edit, t);
        self.place_edit();
        self.redraw();
        self.draw_now();
        unsafe {
            let _ = ShowWindow(self.edit, SW_SHOW);
            let _ = SetFocus(Some(self.edit));
            // The island is still as narrow as its few words and only opens now. Selecting all of a longer address scrolls the field to its
            // end, whichever way round, and it never scrolls back when there is room. So for that moment it is wider than any address.
            let _ = SetWindowPos(self.edit, None, 0, 0, 32_000, self.line.get().max(1), SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOREDRAW);
            SendMessageW(self.edit, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(0)));
            SendMessageW(self.edit, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
        }
        self.place_edit();
    }
    fn write(&self, e: HWND, t: &str) {
        self.quiet.set(true);
        unsafe { let _ = SetWindowTextW(e, &hstr(t)); }
        self.quiet.set(false);
    }
    /// The cursor stands behind the last letter.
    pub fn at_end(&self) -> bool {
        let (mut a, mut b) = (0u32, 0u32);
        unsafe { SendMessageW(self.edit, EM_GETSEL, Some(WPARAM(&mut a as *mut _ as usize)), Some(LPARAM(&mut b as *mut _ as isize))); }
        a == b && b as i32 == unsafe { GetWindowTextLengthW(self.edit) }
    }
    /// Adds this behind what you typed, selected.
    pub fn add(&self, rest: &str) {
        let (at, text) = (unsafe { GetWindowTextLengthW(self.edit) } as usize, hstr(rest));
        self.quiet.set(true);
        unsafe {
            SendMessageW(self.edit, EM_REPLACESEL, Some(WPARAM(1)), Some(LPARAM(text.as_ptr() as isize)));
            // From its end to its beginning, so the field doesn't scroll away from what you typed.
            SendMessageW(self.edit, EM_SETSEL, Some(WPARAM(at + rest.encode_utf16().count())), Some(LPARAM(at as isize)));
        }
        self.quiet.set(false);
    }
    #[cfg(feature = "drive")]
    pub fn write_for_test(&self, t: &str, find: bool) { self.write(if find { self.find_edit } else { self.edit }, t) }
    pub fn stop_typing(&self) {
        if !self.typing.replace(false) { return }
        unsafe {
            if GetFocus() == self.edit { let _ = SetFocus(Some(self.hwnd)); }
            let _ = ShowWindow(self.edit, SW_HIDE);
        }
        self.redraw();
    }
    pub fn focus_find(&self) {
        unsafe {
            let _ = SetFocus(Some(self.find_edit));
            SendMessageW(self.find_edit, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
        }
    }
    pub fn finding(&self) -> String { self.read(self.find_edit) }
    /// The name of a group goes in the field, and what was there comes back when you are done.
    pub fn write_name(&self, t: &str) {
        self.kept.borrow_mut().get_or_insert(self.finding());
        self.write(self.find_edit, t);
    }
    pub fn stop_naming(&self) { if let Some(t) = self.kept.take() { self.write(self.find_edit, &t) } }

    // ── panels ──

    pub fn float(&self, f: Float, on: bool) {
        let Some(w) = self.win() else { return };
        let p = self.at(f);
        let was = p.on.get();
        if on { p.at.set(w.float_now(f)) }
        p.show(&w, on);
        if field_in(f).is_none() { return }
        unsafe {
            if on {
                self.place_find();
                if !was && !w.locked.get() {
                    SendMessageW(self.find_edit, EM_SETCUEBANNER, Some(WPARAM(1)), Some(LPARAM((if f == Float::Find { w!("Find on this page") } else { w!("Name") }).0 as isize)));
                    let _ = ShowWindow(self.find, SW_SHOWNOACTIVATE);
                    let _ = SetWindowPos(self.find, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                }
            } else if was {
                if GetFocus() == self.find_edit { let _ = SetFocus(Some(self.hwnd)); }
                let _ = ShowWindow(self.find, SW_HIDE);
            }
        }
    }
    /// Draws a panel again where it is.
    pub fn refresh(&self, f: Float) { let p = self.at(f); if let (true, Some(w)) = (p.on.get(), self.win()) { p.draw(&w) } }
    /// The window isn't put away.
    pub fn seen(&self) -> bool { unsafe { IsWindowVisible(self.hwnd).as_bool() && !IsIconic(self.hwnd).as_bool() } }
    /// What can be used on a panel right now.
    pub fn spots(&self, f: Float) -> Vec<Spot> { self.at(f).hits.borrow().clone() }
    /// From the page to Aphelion, which then hears every key.
    pub fn take_keys(&self) {
        self.keeping.set(true);
        unsafe { let _ = SetFocus(Some(self.hwnd)); }
        self.keeping.set(false);
    }
    pub fn has_keys(&self) -> bool { unsafe { GetFocus() == self.hwnd && GetForegroundWindow() == self.hwnd } }
    /// The mouse is on it.
    pub fn over(&self, f: Float) -> bool { self.at(f).on.get() && self.at(f).over.get().is_some() }
    /// Which panels can be seen, and how clearly at this moment.
    #[cfg(feature = "drive")]
    pub fn seen_for_test(&self) -> Vec<(Float, f32)> { FLOATS.into_iter().map(|f| (f, self.at(f).shown.get() as f32)).filter(|f| f.1 > 0.0).collect() }
    /// The mouse on a button of a panel, or with `held` pressing it.
    #[cfg(feature = "drive")]
    pub fn point_for_test(&self, f: Float, what: &str, held: bool) {
        let Some((r, ..)) = self.spots(f).into_iter().find(|h| h.2 == what || h.1.to_string() == what) else { return };
        let (Some(w), p, at) = (self.win(), self.at(f), (r.x + r.w / 2.0, r.y + r.h / 2.0)) else { return };
        p.over.set(Some(at));
        p.held.set(held.then(|| w.float_under(f, &p.hits.borrow(), at.0, at.1)));
        p.draw(&w);
    }
    #[cfg(feature = "drive")]
    pub fn press_for_test(&self, f: Float, what: &str) {
        let hits = self.spots(f);
        let Some((r, ..)) = hits.iter().find(|h| h.2 == what || h.1.to_string() == what) else { return println!("no {what} in {f:?}: {:?}", hits.iter().map(|h| h.2).collect::<Vec<_>>()) };
        if let Some(w) = self.win() { w.float_press(f, &hits, r.x + r.w / 2.0, r.y + r.h / 2.0) }
    }
    pub fn tip(&self, t: Option<String>) {
        unsafe {
            SendMessageW(self.tips, TTM_POP, None, None);
            SendMessageW(self.tips, TTM_ACTIVATE, Some(WPARAM(t.is_some() as usize)), None);
            let Some(t) = t else { return };
            let t = hstr(&t);
            let mut i = TTTOOLINFOW { cbSize: size_of::<TTTOOLINFOW>() as u32, hwnd: self.bar, uId: self.bar.0 as usize, lpszText: windows::core::PWSTR(t.as_ptr() as _), ..Default::default() };
            SendMessageW(self.tips, TTM_UPDATETIPTEXTW, None, Some(LPARAM(&mut i as *mut _ as isize)));
        }
    }
    pub fn carrying(&self, on: bool) { unsafe { SetCursor(LoadCursorW(None, if on { IDC_SIZEALL } else { IDC_ARROW }).ok()); } }
    pub fn grip(&self, g: Grip, at: Option<R>) {
        if self.grips[g as usize].replace(at) != at { self.redraw_stage() }
    }
    pub fn cover(&self, on: bool) {
        unsafe {
            let _ = ShowWindow(self.cover, if on { SW_SHOW } else { SW_HIDE });
            let _ = ShowWindow(self.stage, if on { SW_HIDE } else { SW_SHOW });
            if on {
                for p in &self.floats { let _ = ShowWindow(p.hwnd, SW_HIDE); }
                let _ = ShowWindow(self.shade, SW_HIDE);
                self.place_lee(None);
                let _ = ShowWindow(self.find, SW_HIDE);
                let _ = SetFocus(Some(self.cover));
            } else {
                self.stand();
                for p in self.floats.iter().filter(|p| p.on.get()) { let _ = ShowWindow(p.hwnd, SW_SHOWNOACTIVATE); }
                if self.shaded.get().1 { let _ = ShowWindow(self.shade, SW_SHOWNOACTIVATE); }
                if [Float::Find, Float::Group, Float::Space].iter().any(|f| self.at(*f).on.get()) { let _ = ShowWindow(self.find, SW_SHOWNOACTIVATE); }
                let _ = SetFocus(Some(self.hwnd));
            }
        }
    }

    // ── menus and dialogs ──

    pub fn menu(&self, items: &[Item], at: Option<(f64, f64)>) {
        if read_aloud() { return self.menu_of_windows(items, at) }
        let Some(w) = self.win() else { return };
        let me = Rc::downgrade(&w);
        menu::open(&w, Line::all(items), at.map_or(Place::Mouse, |(x, y)| Place::Under(x, y)), move |what| if let (Some(What::Act(cmd)), Some(w)) = (what, me.upgrade()) { later(0.0, move || w.chose(&cmd)) });
    }
    /// Hangs from this point with its left corner: from a folder on the bar.
    pub fn menu_from(&self, items: &[Item], at: (f64, f64)) {
        if read_aloud() { return self.menu_of_windows(items, Some(at)) }
        let Some(w) = self.win() else { return };
        let me = Rc::downgrade(&w);
        menu::open(&w, Line::all(items), Place::From(at.0, at.1), move |what| if let (Some(What::Act(cmd)), Some(w)) = (what, me.upgrade()) { later(0.0, move || w.chose(&cmd)) });
    }
    /// The same, but it stands on that point, with its left corner.
    pub fn menu_up(&self, items: &[Item], at: Option<(f64, f64)>) {
        let Some((x, y)) = at.filter(|_| !read_aloud()) else { return self.menu(items, None) };
        let Some(w) = self.win() else { return };
        let me = Rc::downgrade(&w);
        menu::open(&w, Line::all(items), Place::Over(x, y), move |what| if let (Some(What::Act(cmd)), Some(w)) = (what, me.upgrade()) { later(0.0, move || w.chose(&cmd)) });
    }
    fn menu_of_windows(&self, items: &[Item], at: Option<(f64, f64)>) {
        fn build(items: &[Item], all: &mut Vec<String>) -> HMENU {
            unsafe {
                let m = CreatePopupMenu().unwrap_or_default();
                for i in items {
                    let _ = match i {
                        Item::Line => AppendMenuW(m, MF_SEPARATOR, 0, None),
                        Item::Sub(t, sub) => { let s = build(sub, all); AppendMenuW(m, MF_POPUP, s.0 as usize, &hstr(&t.replace('&', "&&"))) }
                        Item::Act { title, cmd, on, check } => {
                            all.push(cmd.clone());
                            let keys = cmd.strip_prefix("run:").and_then(|t| t.parse().ok()).map(super::shortcut_text).unwrap_or_default();
                            let t = format!("{}{}{keys}", title.replace('&', "&&"), if keys.is_empty() { "" } else { "\t" });
                            AppendMenuW(m, MF_STRING | if *on { MF_ENABLED } else { MF_GRAYED } | if *check { MF_CHECKED } else { MF_UNCHECKED }, all.len(), &hstr(&t))
                        }
                    };
                }
                m
            }
        }
        let mut all = vec![];
        let m = build(items, &mut all);
        let mut p = POINT::default();
        let picked = unsafe {
            match at {
                Some((x, y)) => { p = POINT { x: self.px(x), y: self.px(y) }; let _ = ClientToScreen(self.hwnd, &mut p); }
                None => { let _ = GetCursorPos(&mut p); }
            }
            let n = TrackPopupMenuEx(m, (TPM_RETURNCMD | TPM_RIGHTBUTTON | if at.is_some() { TPM_RIGHTALIGN } else { TPM_LEFTALIGN }).0, p.x, p.y, self.hwnd, None);
            let _ = DestroyMenu(m);
            n.0 as usize
        };
        if let (Some(cmd), Some(w)) = (picked.checked_sub(1).and_then(|i| all.get(i).cloned()), self.win.get().cloned()) { later(0.0, move || if let Some(w) = w.upgrade() { w.chose(&cmd) }) }
    }
    /// Of the address and of the find field. `keyboard`: asked for with a key, so it is not where the mouse is.
    fn text_menu(&self, w: &Rc<Win>, h: HWND, keyboard: bool) {
        const GO: u32 = 1;
        let (mut a, mut b, mut at) = (0u32, 0u32, RECT::default());
        let (undo, paste) = unsafe {
            SendMessageW(h, EM_GETSEL, Some(WPARAM(&mut a as *mut _ as usize)), Some(LPARAM(&mut b as *mut _ as isize)));
            let _ = GetWindowRect(h, &mut at);
            // Text that a clipboard has (CF_UNICODETEXT).
            (SendMessageW(h, EM_CANUNDO, None, None).0 != 0, IsClipboardFormatAvailable(13).is_ok())
        };
        let (some, any, address) = (a != b, !self.read(h).is_empty(), h == self.edit);
        let line = |t: &str, k: &str, on: bool, m: u32| Line::new(t, k, on, What::Edit(m));
        let mut all = vec![line("Undo", "Ctrl+Z", undo, EM_UNDO), Line::gap(), line("Cut", "Ctrl+X", some, WM_CUT), line("Copy", "Ctrl+C", some, WM_COPY), line("Paste", "Ctrl+V", paste, WM_PASTE)];
        if address { all.push(line("Paste and Go", "", paste, GO)) }
        all.extend([Line::gap(), line("Select All", "Ctrl+A", any, EM_SETSEL)]);
        let me = Rc::downgrade(w);
        menu::open(w, all, if keyboard { Place::At(POINT { x: at.left, y: at.bottom }) } else { Place::Mouse }, move |what| unsafe {
            let (Some(What::Edit(m)), Some(w)) = (what, me.upgrade()) else { return };
            let all = || SendMessageW(h, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
            match m { EM_SETSEL => { all(); } GO => { all(); SendMessageW(h, WM_PASTE, None, None); later(0.0, move || w.submit()) } m => { SendMessageW(h, m, None, None); } }
        });
    }
    fn dialog(&self, title: &str, text: &str, yes: Option<&str>) -> bool {
        let (t, b, y) = (hstr(title), hstr(text), hstr(yes.unwrap_or("")));
        let buttons = [TASKDIALOG_BUTTON { nButtonID: 100, pszButtonText: PCWSTR(y.as_ptr()) }];
        let mut c = TASKDIALOGCONFIG { cbSize: size_of::<TASKDIALOGCONFIG>() as u32, hwndParent: self.hwnd, dwFlags: TDF_POSITION_RELATIVE_TO_WINDOW | TDF_ALLOW_DIALOG_CANCELLATION, dwCommonButtons: if yes.is_some() { TDCBF_CANCEL_BUTTON } else { TDCBF_OK_BUTTON }, pszWindowTitle: w!("Aphelion"), pszMainInstruction: PCWSTR(t.as_ptr()), pszContent: PCWSTR(b.as_ptr()), ..Default::default() };
        if yes.is_some() { c.cButtons = 1; c.pButtons = buttons.as_ptr(); c.nDefaultButton = 100 }
        let mut n = 0;
        unsafe { TaskDialogIndirect(&c, Some(&mut n), None, None) }.is_ok() && n == 100
    }
    pub fn ask(&self, title: &str, text: &str, yes: &str) -> bool { self.dialog(title, text, Some(yes)) }
    pub fn tell(&self, title: &str, text: &str) { self.dialog(title, text, None); }
    /// A file that ends in `kind`. None when nothing was chosen.
    pub fn pick_file(&self, kinds: &[&str]) -> Option<String> {
        unsafe {
            let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
            let (name, ends) = (HSTRING::from(format!(".{}", kinds[0])), HSTRING::from(kinds.iter().map(|k| format!("*.{k}")).collect::<Vec<_>>().join(";")));
            d.SetFileTypes(&[windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC { pszName: PCWSTR(name.as_ptr()), pszSpec: PCWSTR(ends.as_ptr()) }]).ok()?;
            d.SetOptions(FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST).ok()?;
            d.Show(Some(self.hwnd)).ok()?;
            path_of(&d.GetResult().ok()?)
        }
    }
    pub fn pick_folder(&self) -> Option<String> {
        unsafe {
            let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
            d.SetOptions(FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM).ok()?;
            d.Show(Some(self.hwnd)).ok()?;
            path_of(&d.GetResult().ok()?)
        }
    }
    pub fn pick_save(&self, path: &str) -> Option<String> {
        let p = std::path::Path::new(path);
        unsafe {
            let d: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER).ok()?;
            if let Some(f) = p.parent() { if let Ok(i) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(f.as_os_str()), None) { let _ = d.SetFolder(&i); } }
            d.SetFileName(&HSTRING::from(p.file_name()?)).ok()?;
            d.Show(Some(self.hwnd)).ok()?;
            path_of(&d.GetResult().ok()?)
        }
    }

    // ── pages ──

    pub fn view(&self, tor: bool, profile: &crate::profile::Profile) -> View { View::make(self, tor, profile, None) }
    /// The same for a tab that goes to `url`. Pages of an extension need nothing else here.
    pub fn view_for(&self, _url: &str, tor: bool, profile: &crate::profile::Profile) -> View { self.view(tor, profile) }
    /// Starts over with an empty private data store, through Tor or not.
    pub fn fresh_data(&self, tor: bool) -> Result<(), String> {
        if tor && crate::tor::proxy().is_none() { return Err("Tor couldn’t start.".into()) }
        *self.env.borrow_mut() = Some(super::ways::private(tor));
        Ok(())
    }

    /// The wheel or two fingers over the sidebar: down the list, or across to another space. Windows doesn't say when fingers are lifted.
    fn wheel(&self, w: &Rc<Win>, by: (f64, f64)) {
        const REST: f64 = 0.16;
        let new = self.wheeled.replace(Some(Instant::now())).is_none_or(|t| t.elapsed().as_secs_f64() > REST);
        if new { w.side_wheel(0.0, 0.0, true, false, false) }
        w.side_wheel(-by.0, by.1, false, false, false);
        if !new { return }
        fn rest(w: Weak<Win>) {
            later(REST, move || if let Some(q) = w.upgrade() {
                if q.shell.wheeled.get().is_some_and(|t| t.elapsed().as_secs_f64() < REST) { return rest(w) }
                q.shell.wheeled.set(None);
                q.side_wheel(0.0, 0.0, false, true, false)
            });
        }
        rest(Rc::downgrade(w));
    }
    /// Nothing but the line of light has moved: it goes over the bar as that was drawn last, and nothing is drawn again. Whether that was enough.
    fn paint_light(&self, w: &Rc<Win>, dc: HDC, dirty: RECT) -> bool {
        let Some(at) = w.motion.lamp.get().map(|at| self.around(at)) else { return false };
        if dirty.right <= dirty.left || dirty.left < at.left || dirty.right > at.right || dirty.top < at.top || dirty.bottom > at.bottom { return false }
        let bare = self.bare.borrow();
        let Some(b) = bare.as_ref().filter(|b| (b.w, b.h) == client(self.bar)) else { return false };
        took!("light moved");
        let Some(l) = w.shine() else { return false };
        self.lay(b, Some(&l), dc, dirty, true);
        true
    }
    /// The bar with its light, on the screen. `calm`: it had this size before. While a window is being resized the bar has to be there at
    /// once, or what was there before shows.
    fn lay(&self, bare: &Canvas, l: Option<&ui::Light>, dc: HDC, part: RECT, calm: bool) {
        let Some(c) = Canvas::any(bare.w, bare.h) else { return bare.copy_part(dc, part) };
        bare.copy_part(c.dc, part);
        if let Some(l) = l { c.shine(l, self.scale(), part) }
        if calm && !off!("beside") { draw::put(self.bar, c, vec![part]) } else { draw::clear_way(self.bar); c.copy_part(dc, part) }
    }
    fn paint_bar(&self, w: &Rc<Win>, dc: HDC, dirty: RECT) {
        took!("bar drawn");
        let (pw, ph) = client(self.bar);
        // All else stood still the last time, and whatever changed since then has asked for all of it. A bar of another size is always
        // drawn whole: while the window reaches past the edge of the screen Windows only ever asks for the part you see, so waiting
        // for it to ask for all of it would never end.
        let calm = self.bare.borrow().as_ref().is_some_and(|b| (b.w, b.h) == (pw, ph));
        let part = (calm && w.motion.isle.get().is_some() && (dirty.left > 0 || dirty.right < pw) && dirty.right > dirty.left && dirty.bottom > dirty.top).then_some(dirty);
        let (scale, width) = (self.scale(), self.width());
        let high = ph as f64 / scale;
        let (mut look, mut light) = (ui::BarLook::default(), None);
        let made = Canvas::paint_in(pw, ph, scale, part, |b| {
            look = w.paint(b, width, high);
            light = b.light.take();
            // The island may have grown just now, and the words go along.
            (look.isle, look.near) = w.motion.island();
            if !self.typing.get() && !look.alone && !look.beside { ui::top::address_words(b, &look, width) }
        });
        let Some(c) = made else { return };
        let a = if look.beside { ui::address_text(&look, width) } else { ui::top::address_box(&look, width) };
        // The text box can't be see-through, so it takes the exact color behind it.
        let under = c.pixel(self.px(a.x + a.w / 2.0), self.px(a.y + 4.0));
        if part.is_none() && self.typing.get() && self.field.replace(under) != under {
            unsafe {
                let old = self.brush.replace(CreateSolidBrush(under));
                if !old.is_invalid() { let _ = DeleteObject(old.into()); }
                let _ = InvalidateRect(Some(self.edit), None, true);
            }
        }
        let mut bare = self.bare.borrow_mut();
        // Only a part was drawn: the rest is still what it was.
        match (part, &*bare) { (Some(p), Some(b)) => c.copy_part(b.dc, p), _ => *bare = Some(c) }
        let on = part.unwrap_or(RECT { left: 0, top: 0, right: pw, bottom: ph });
        if let Some(b) = &*bare { self.lay(b, light.as_ref(), dc, on, calm) }
    }
    fn forget(&self) {
        for h in self.all() { WINS.with(|m| m.borrow_mut().remove(&(h.0 as isize))); }
        unsafe {
            let _ = DeleteObject(self.font.get().into());
            if !self.brush.get().is_invalid() { let _ = DeleteObject(self.brush.get().into()); }
        }
    }
}
fn path_of(i: &IShellItem) -> Option<String> {
    unsafe {
        let p = i.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0.cast()));
        s
    }
}

// ── floating panels ──

/// Its own small see-through window, so it can lie over the page with soft corners and a shadow.
struct Panel { hwnd: HWND, owner: HWND, kind: Float, on: Cell<bool>, at: Cell<R>, over: Cell<Option<(f64, f64)>>, held: Cell<Option<(usize, usize)>>, shown: Cell<f64>, /// How far it still is from its place, 1 where it starts, and how fast that changes.
    away: Cell<(f64, f64)>, last: Cell<Option<Instant>>, picture: RefCell<Option<Canvas>>, hits: RefCell<Vec<Spot>>, ticking: Cell<bool> }
impl Panel {
    fn new(kind: Float, owner: HWND) -> Panel {
        Panel { ticking: Cell::new(false), hwnd: window(w!("AphelionPanel"), "", WS_POPUP, WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, Some(owner)), owner, kind, on: Cell::new(false), at: Cell::default(), over: Cell::new(None), held: Cell::new(None), shown: Cell::new(0.0), away: Cell::new((0.0, 0.0)), last: Cell::new(None), picture: RefCell::default(), hits: RefCell::default() }
    }
    fn scale(&self) -> f64 { unsafe { GetDpiForWindow(self.owner) as f64 / 96.0 } }
    fn show(&self, w: &Win, on: bool) {
        let was = self.on.replace(on);
        unsafe {
            // Clicks go through it once it is on its way out, and always through the card under a tab and the note at a tab in your hand.
            if on != was {
                let style = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE);
                SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, if on && !matches!(self.kind, Float::Card | Float::Held) { style & !(WS_EX_TRANSPARENT.0 as isize) } else { style | WS_EX_TRANSPARENT.0 as isize });
                self.over.set(None);
                self.held.set(None);
                // The find panel is there at once, because its text box can't fade along.
                if field_in(self.kind).is_some() || !moves() { self.shown.set(on as u8 as f64); self.away.set((0.0, 0.0)) } else { if on && self.shown.get() == 0.0 { self.away.set((1.0, 0.0)) } self.last.set(Some(Instant::now())); }
            }
            if on { self.draw(w) } else if was { self.push() }
            if on && !was && !w.locked.get() { let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE); }
        }
    }
    fn draw(&self, w: &Win) {
        took!("panel drawn");
        // On its way out it stays as it was drawn last, whatever happens to what it was about.
        if !self.on.get() { return }
        let (at, scale) = (self.at.get(), self.scale());
        let mut hits = vec![];
        let over = w.float_over(self.kind, &self.hits.borrow(), self.over.get(), self.held.get());
        let side = |v: f64| ((v + SHADE * 2.0) * scale).ceil() as i32;
        let made = Canvas::paint(side(at.w), side(at.h), scale, |p| {
            p.shift(SHADE, SHADE);
            hits = w.float_paint(self.kind, p, at.w, over);
        });
        if let Some(c) = &made { c.shade(r(SHADE, SHADE, at.w, at.h), scale) }
        *self.hits.borrow_mut() = hits;
        *self.picture.borrow_mut() = made;
        self.push();
    }
    fn hover(&self, w: &Win, at: Option<(f64, f64)>) {
        let on = |p: Option<(f64, f64)>| p.map(|(x, y)| w.float_under(self.kind, &self.hits.borrow(), x, y));
        let was = on(self.over.replace(at));
        if self.on.get() && was != on(at) { self.draw(w) }
    }
    /// Puts the finished picture on screen. It springs down from its button, and is gone in a blink. It can turn around on the way.
    fn push(&self) {
        took!("panel moved");
        let on = self.on.get();
        if let Some(b) = self.last.get() {
            let by = b.elapsed().as_secs_f64();
            self.shown.set((self.shown.get() + if on { by / 0.08 } else { -by / ui::FOLD.1 }).clamp(0.0, 1.0));
            let (mut x, mut v) = self.away.get();
            // On its way out it follows how much of it is left. Opened again halfway, it springs back from there.
            if on { ui::swing(&mut x, &mut v, 0.0, ui::UNFOLD.0, by.min(0.05)) } else { (x, v) = (x.max(ui::folded(1.0 - self.shown.get())), 0.0) }
            self.away.set(if on && x.abs() < 0.004 && v.abs() < 0.1 { (0.0, 0.0) } else { (x, v) });
            self.last.set(Some(Instant::now()));
        }
        let t = self.shown.get();
        if t == on as u8 as f64 && (!on || self.away.get() == (0.0, 0.0)) { self.last.set(None); }
        else if self.last.get().is_some() && !self.ticking.replace(true) { let h = self.hwnd.0 as isize; super::frame(0.0, move || unsafe { SendMessageW(HWND(h as _), WM_TIMER, Some(WPARAM(1)), Some(LPARAM(0))); }) }
        if t == 0.0 && !on { unsafe { let _ = ShowWindow(self.hwnd, SW_HIDE); } self.picture.take(); return }
        let pic = self.picture.borrow();
        let Some(c) = &*pic else { return };
        let (at, scale, away) = (self.at.get(), self.scale(), self.away.get().0);
        // Smaller around the point its button is at. A little past its goal it is a little larger, and the shadow leaves room for that.
        // Beside a sidebar they come out of that, and from the buttons at its foot they go up.
        let (side, up) = if ui::beside() { (match self.kind { Float::Find => 0.9, Float::Note | Float::Fill | Float::Held => 0.5, Float::Group | Float::Card => 0.0, _ => 0.12 }, self.kind.at_foot()) } else { (match self.kind { Float::Shelf | Float::Player | Float::Vpn | Float::Kit => 0.92, _ => 0.5 }, false) };
        let (end, way) = if up { (SHADE + at.h, -1.0) } else { (SHADE, 1.0) };
        let small = (away.abs() > 0.002).then(|| c.scaled(1.0 - (1.0 - ui::UNFOLD.1) * away, (SHADE + at.w * side) * scale, end * scale)).flatten();
        let c = small.as_ref().unwrap_or(c);
        let mut p = POINT { x: ((at.x - SHADE) * scale).round() as i32, y: ((at.y - SHADE - way * ui::UNFOLD.2 * away) * scale).round() as i32 };
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: (t * 255.0) as u8, AlphaFormat: AC_SRC_ALPHA as u8 };
        unsafe {
            let _ = ClientToScreen(self.owner, &mut p);
            let _ = UpdateLayeredWindow(self.hwnd, None, Some(&p), Some(&SIZE { cx: c.w, cy: c.h }), Some(c.dc), Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA);
        }
    }
    fn press(&self, w: &Rc<Win>, x: f64, y: f64) {
        let hits = self.hits.borrow().clone();
        w.float_press(self.kind, &hits, x, y);
    }
}
/// Someone has the screen read to them. The menus Windows draws can be read aloud, ours can't.
pub(super) fn read_aloud() -> bool { let mut on = BOOL(0); unsafe { let _ = SystemParametersInfoW(SPI_GETSCREENREADER, 0, Some((&mut on as *mut BOOL).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)); } on.as_bool() }
/// Off when Windows is set to show fewer animations.
pub(super) fn moves() -> bool { let mut on = BOOL(1); unsafe { let _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some((&mut on as *mut BOOL).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)); } on.as_bool() }

/// How far to go for a turn of the wheel: three lines a notch. Wheels that tilt count to the right.
pub(super) fn turned(wp: WPARAM) -> f64 { -((wp.0 >> 16) as i16 as f64) / WHEEL_DELTA as f64 * 72.0 }
/// A taskbar that hides itself comes up when the mouse touches the edge it is behind. A window over the whole screen would keep it
/// from ever noticing, so a maximized one leaves a line free there.
fn leave_for_taskbar(h: HWND, at: &mut RECT) {
    let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    if !unsafe { GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m) }.as_bool() { return }
    let bar = |edge: u32| { let mut q = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, uEdge: edge, rc: m.rcMonitor, ..Default::default() }; unsafe { SHAppBarMessage(ABM_GETAUTOHIDEBAREX, &mut q) != 0 } };
    const LINE: i32 = 2;
    if bar(ABE_BOTTOM) { at.bottom = at.bottom.min(m.rcMonitor.bottom - LINE) }
    if bar(ABE_LEFT) { at.left = at.left.max(m.rcMonitor.left + LINE) }
    if bar(ABE_RIGHT) { at.right = at.right.min(m.rcMonitor.right - LINE) }
    if bar(ABE_TOP) { at.top = at.top.max(m.rcMonitor.top + LINE) }
}
pub(super) fn watch_leave(h: HWND) { unsafe { let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 }); } }
/// One page covers nearly the whole area, so only the strips around it are worth painting.
fn around(cards: &[(R, bool)], w: f64, h: f64) -> Vec<R> {
    let mut all = vec![r(0.0, 0.0, w, h)];
    for (c, _) in cards {
        // Its corners are round, so what lies behind shows there.
        let i = c.inset(ui::ROUND);
        if i.w <= 0.0 || i.h <= 0.0 { continue }
        all = all.into_iter().flat_map(|a| {
            let (x0, y0, x1, y1) = (i.x.max(a.x), i.y.max(a.y), (i.x + i.w).min(a.x + a.w), (i.y + i.h).min(a.y + a.h));
            if x1 <= x0 || y1 <= y0 { return vec![a] }
            vec![r(a.x, a.y, a.w, y0 - a.y), r(a.x, y1, a.w, a.y + a.h - y1), r(a.x, y0, x0 - a.x, y1 - y0), r(x1, y0, a.x + a.w - x1, y1 - y0)]
        }).filter(|s| s.w > 0.0 && s.h > 0.0).collect();
    }
    all
}
#[cfg(test)]
#[test]
fn only_what_no_page_covers_is_drawn() {
    let has = |all: &[R], x: f64, y: f64| all.iter().filter(|a| a.has(x, y)).count();
    let (one, two) = (r(8.0, 0.0, 984.0, 592.0), [(r(8.0, 0.0, 600.0, 592.0), false), (r(616.0, 0.0, 376.0, 592.0), false)]);
    for cards in [&[][..], &[(one, false)], &two] {
        let all = around(cards, 1000.0, 600.0);
        for x in 0..200 { for y in 0..120 {
            let (x, y) = (x as f64 * 5.0 + 0.5, y as f64 * 5.0 + 0.5);
            let under = cards.iter().any(|(c, _)| c.inset(ui::ROUND).has(x, y));
            assert_eq!(has(&all, x, y), !under as usize, "{x} {y}");
        } }
    }
    assert!(around(&two, 1000.0, 600.0).iter().map(|a| a.w * a.h).sum::<f64>() < 1000.0 * 600.0 * 0.12);
}

// ── what Windows sends ──

const DONE: LRESULT = LRESULT(0);
unsafe extern "system" fn main_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let next = || DefWindowProcW(h, m, wp, lp);
        // The page area reaches all the way up: Aphelion draws the title bar itself.
        if m == WM_NCCALCSIZE && wp.0 != 0 {
            let p = &mut *(lp.0 as *mut NCCALCSIZE_PARAMS);
            let top = p.rgrc[0].top;
            let done = next();
            if GetWindowLongPtrW(h, GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0 {
                p.rgrc[0].top = top + if IsZoomed(h).as_bool() { edge(h) } else { 0 };
                if IsZoomed(h).as_bool() { leave_for_taskbar(h, &mut p.rgrc[0]) }
            }
            return done;
        }
        if m == WM_GETMINMAXINFO {
            let s = GetDpiForWindow(h) as i32;
            (*(lp.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: 600 * s / 96, y: 400 * s / 96 };
            return DONE;
        }
        if m == WM_ERASEBKGND { return LRESULT(1) }
        let Some(w) = win_of(h) else { return next() };
        let s = &w.shell;
        let max = low(wp) == HTMAXBUTTON;
        // A menu belongs to a place, and to the window you are in.
        if matches!(m, WM_SIZE | WM_MOVE | WM_CLOSE | WM_DPICHANGED | WM_ENDSESSION) || m == WM_ACTIVATE && low(wp) == WA_INACTIVE || m == WM_ACTIVATEAPP && wp.0 == 0 { menu::close() }
        match m {
            WM_NCHITTEST => {
                let old = next();
                if old.0 != HTCLIENT as isize { return old }
                let mut p = POINT { x: point(lp).0, y: point(lp).1 };
                let _ = ScreenToClient(h, &mut p);
                return LRESULT(zone(&w, p.x, p.y) as isize);
            }
            WM_NCMOUSEMOVE if max => {
                let mut p = POINT { x: point(lp).0, y: point(lp).1 };
                let _ = ScreenToClient(h, &mut p);
                let (x, y) = (p.x as f64 / s.scale(), p.y as f64 / s.scale());
                if w.beside() { s.over_keys(Some((x - s.side(), y))) } else { w.hover(Some((x, y))) }
                let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE | TME_NONCLIENT, hwndTrack: h, dwHoverTime: 0 });
                // Windows shows its window layouts from here.
                return next();
            }
            WM_NCMOUSELEAVE => { s.over_keys(None); w.hover(None) }
            WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if max => return DONE,
            WM_NCLBUTTONUP if max => { s.zoom(); return DONE }
            WM_PAINT => { paint(h, |dc| { let (a, b) = client(h); flat(dc, a, b, DARK) }); return DONE }
            WM_ENTERSIZEMOVE => s.pulled.set(true),
            WM_EXITSIZEMOVE => { s.pulled.set(false); w.place() }
            WM_SIZE => {
                if wp.0 as u32 == SIZE_MINIMIZED { for t in w.tabs.borrow().iter() { if let Some(v) = &*t.view.borrow() { v.unseen_now() } } if let Some(v) = &*w.chat.borrow() { v.unseen_now() } } else {
                    s.layout();
                    // While the edge is being pulled, the pages follow once for every picture on screen.
                    if !s.pulled.get() { w.place() } else if !s.placing.replace(true) { let me = Rc::downgrade(&w); super::frame(0.0, move || if let Some(w) = me.upgrade() { w.shell.placing.set(false); w.place() }) }
                }
                return DONE;
            }
            WM_MOVE => {
                s.carry();
                for t in w.tabs.borrow().iter() { if let Some(v) = &*t.view.borrow() { v.moved() } }
                if let Some(v) = &*w.chat.borrow() { v.moved() }
            }
            WM_ACTIVATE if low(wp) != WA_INACTIVE => { super::touched(h); app::came(&w) }
            WM_ACTIVATE => { app::left(&w); if win_of(HWND(lp.0 as _)).is_none() { w.end_picks(); w.close_panels(None); } }
            WM_HOTKEY => { if menu::is_open() { menu::key(VK_RETURN); } else if GetForegroundWindow() == h { w.returned() } return DONE }
            WM_ACTIVATEAPP if wp.0 == 0 => w.lock(),
            // Given to the page, it would count as a click there and close the panel that asked for it.
            WM_SETFOCUS if s.keeping.get() => return DONE,
            WM_SETFOCUS => {
                if w.locked.get() { let _ = SetFocus(Some(s.cover)); } else if let Some(v) = w.web() { v.focus() }
                return DONE;
            }
            WM_DPICHANGED => {
                let r = &*(lp.0 as *const RECT);
                s.fonts();
                let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                for p in s.floats.iter().filter(|p| p.on.get()) { p.draw(&w) }
                s.place_find();
                return DONE;
            }
            WM_ENDSESSION if wp.0 != 0 => app::leaving(),
            WM_CLOSE => {
                if app::windows().len() == 1 && super::downloading() && !s.ask("Stop the download?", "A download is still running. It stops if you close Aphelion.", "Close anyway") { return DONE }
                s.remember_place();
                // Its engine goes away with it, and what it was still getting as well.
                if s.private { super::stop_downloads_of(h) }
                app::closed(&w);
                s.forget();
                let _ = DestroyWindow(h);
                return DONE;
            }
            _ => {}
        }
        next()
    }
}
/// Which part of the window this is, for resizing by the top edge and for the maximize button.
fn zone(w: &Win, x: i32, y: i32) -> u32 {
    let s = &w.shell;
    if s.is_full() { return HTCLIENT }
    let k = s.scale();
    let (width, _) = client(s.hwnd);
    if !unsafe { IsZoomed(s.hwnd) }.as_bool() && (y as f64) < 5.0 * k {
        let c = (12.0 * k) as i32;
        return if x < c { HTTOPLEFT } else if x > width - c { HTTOPRIGHT } else { HTTOP };
    }
    let (x, y) = (x as f64 / k, y as f64 / k);
    if !w.locked.get() && w.beside() { return if s.keys.borrow().iter().any(|c| c.1 == Hit::Maximize && c.0.has(x - s.side(), y)) { HTMAXBUTTON } else { HTCLIENT } }
    let hit = if w.locked.get() { s.caption.borrow().iter().find(|c| c.0.has(x, y)).map(|c| c.1.clone()) } else { w.hit(x, y) };
    if y < BAR && hit == Some(Hit::Maximize) { HTMAXBUTTON } else { HTCLIENT }
}
/// The bar and the lock let the window itself handle its edges and the maximize button.
fn through(w: &Win, lp: LPARAM) -> LRESULT {
    let mut p = POINT { x: point(lp).0, y: point(lp).1 };
    unsafe { let _ = ScreenToClient(w.shell.hwnd, &mut p); }
    LRESULT(if zone(w, p.x, p.y) == HTCLIENT { HTCLIENT as isize } else { HTTRANSPARENT as isize })
}
fn drag_window(w: &Win) {
    unsafe {
        let _ = ReleaseCapture();
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        SendMessageW(w.shell.hwnd, WM_NCLBUTTONDOWN, Some(WPARAM(HTCAPTION as usize)), Some(LPARAM((p.x as u16 as isize) | (p.y as u16 as isize) << 16)));
    }
}
fn text_colors(w: &Win, dc: HDC, brush: HBRUSH, back: COLORREF) -> LRESULT {
    let _ = w;
    unsafe { SetTextColor(dc, rgb((0.94, 0.94, 0.95, 1.0))); SetBkColor(dc, back); }
    LRESULT(brush.0 as isize)
}

unsafe extern "system" fn bar_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let Some(w) = win_of(h) else { return DefWindowProcW(h, m, wp, lp) };
        let s = &w.shell;
        let k = s.scale();
        let (x, y) = (point(lp).0 as f64 / k, point(lp).1 as f64 / k);
        match m {
            WM_NCHITTEST => return through(&w, lp),
            WM_ERASEBKGND => return LRESULT(1),
            // Buttons come and go beside the address while you type in it.
            WM_PAINT => { let mut all = true; paint_in(h, |dc, at| all = !s.paint_light(&w, dc, at) && { s.paint_bar(&w, dc, at); true }); if all { s.place_edit() } }
            WM_CTLCOLOREDIT => return text_colors(&w, HDC(wp.0 as _), s.brush.get(), s.field.get()),
            WM_COMMAND if (wp.0 >> 16) as u32 == EN_CHANGE && !s.quiet.get() && s.typing.get() => w.typed(),
            WM_MOUSEMOVE => {
                if !s.leaving.replace(true) { watch_leave(h) }
                if GetCapture() == h { w.pull(x, y) } else { w.hover(Some((x, y))) }
            }
            WM_MOUSELEAVE => { s.leaving.set(false); w.hover(None) }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                SetCapture(h);
                if w.press(x, y) {
                    w.shell.stop_typing();
                    if m == WM_LBUTTONDBLCLK { let _ = ReleaseCapture(); s.zoom() } else { drag_window(&w) }
                }
            }
            WM_LBUTTONUP => { let _ = ReleaseCapture(); w.release(x, y) }
            WM_MBUTTONUP => w.middle(x, y),
            WM_RBUTTONUP => w.context(x, y),
            WM_MOUSEWHEEL | WM_MOUSEHWHEEL if w.beside() => s.wheel(&w, if m == WM_MOUSEHWHEEL { (turned(wp), 0.0) } else { (0.0, -turned(wp)) }),
            _ => return DefWindowProcW(h, m, wp, lp),
        }
        DONE
    }
}

/// Windows' own buttons over the page, beside the sidebar.
unsafe extern "system" fn strip_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let Some(w) = win_of(h) else { return DefWindowProcW(h, m, wp, lp) };
        let s = &w.shell;
        let k = s.scale();
        let (x, y) = (point(lp).0 as f64 / k, point(lp).1 as f64 / k);
        let hit = || s.keys.borrow().iter().find(|c| c.0.has(x, y)).map(|c| c.1.clone());
        let again = || { let _ = InvalidateRect(Some(h), None, false); };
        match m {
            WM_NCHITTEST => return through(&w, lp),
            WM_ERASEBKGND => return LRESULT(1),
            WM_PAINT => paint(h, |dc| {
                let (pw, ph) = client(h);
                let on = s.on_keys.borrow().clone();
                let made = Canvas::paint(pw, ph, k, |p| {
                    let (a, b) = (pw as f64 / k, ph as f64 / k);
                    ui::bed(p, a, b, &w.backdrop(), &[]);
                    *s.keys.borrow_mut() = ui::caption(p, a, STRIP, IsZoomed(s.hwnd).as_bool(), on.0.as_ref(), on.1.as_ref());
                });
                if let Some(c) = made { c.copy_to(dc) }
            }),
            WM_MOUSEMOVE => { watch_leave(h); s.over_keys(Some((x, y))); if x < ui::FRAME { w.side_over(true) } }
            WM_MOUSELEAVE => s.over_keys(None),
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => match hit() {
                Some(b) => { SetCapture(h); s.on_keys.borrow_mut().1 = Some(b); again() }
                None => { s.stop_typing(); if m == WM_LBUTTONDBLCLK { s.zoom() } else { drag_window(&w) } }
            },
            WM_LBUTTONUP => {
                let _ = ReleaseCapture();
                let held = s.on_keys.borrow_mut().1.take();
                again();
                if held.is_some() && held == hit() { match held { Some(Hit::Minimize) => s.minimize(), Some(Hit::Maximize) => s.zoom(), Some(Hit::Exit) => s.close(), _ => {} } }
            }
            WM_CAPTURECHANGED => { s.on_keys.borrow_mut().1 = None; again() }
            _ => return DefWindowProcW(h, m, wp, lp),
        }
        DONE
    }
}

unsafe extern "system" fn stage_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let Some(w) = win_of(h) else { return DefWindowProcW(h, m, wp, lp) };
        let s = &w.shell;
        let k = s.scale();
        let grip = |x: f64, y: f64| [Grip::Split, Grip::Dev, Grip::Chat, Grip::Side].into_iter().find(|g| s.grips[*g as usize].get().is_some_and(|r| r.has(x, y)));
        let (x, y) = (point(lp).0 as f64 / k, point(lp).1 as f64 / k);
        match m {
            WM_ERASEBKGND => return LRESULT(1),
            WM_PAINT => paint_in(h, |dc, dirty| {
                took!("stage drawn");
                let (pw, ph) = client(h);
                if s.is_full() { return flat(dc, pw, ph, DARK) }
                if dirty.right <= dirty.left || dirty.bottom <= dirty.top { return }
                let (sw, sh) = (pw as f64 / k, ph as f64 / k);
                let parts = if w.waiting().is_empty() { around(&w.cards.borrow(), sw, sh) } else { vec![r(0.0, 0.0, sw, sh)] };
                // Often it is only the small galaxy of a page that takes long, many times a second. The rest is there already.
                // And each part on its own: together they are as large as the window, and what lies between them is a page.
                let calm = s.was.replace((pw, ph)) == (pw, ph) && !off!("beside");
                if !calm { draw::clear_way(h) }
                let Some(c) = Canvas::any(pw, ph) else { return };
                let parts: Vec<RECT> = parts.into_iter().map(|at| s.around(at))
                    .map(|a| RECT { left: a.left.max(dirty.left), top: a.top.max(dirty.top), right: a.right.min(dirty.right), bottom: a.bottom.min(dirty.bottom) })
                    .filter(|a| a.right > a.left && a.bottom > a.top).collect();
                for part in &parts {
                    c.add(k, Some(*part), |p| {
                        w.paint_stage(p, sw, sh);
                        for g in [Grip::Split, Grip::Dev, Grip::Chat, Grip::Side] { if let Some(at) = s.grips[g as usize].get() { ui::grip(p, at, s.hot.get() == Some(g), g == Grip::Side) } }
                    });
                }
                if calm { draw::put(h, c, parts) } else { for p in parts { c.copy_part(dc, p) } }
            }),
            WM_SETCURSOR => {
                let mut p = POINT::default();
                let _ = GetCursorPos(&mut p);
                let _ = ScreenToClient(h, &mut p);
                let Some(g) = grip(p.x as f64 / k, p.y as f64 / k) else { return DefWindowProcW(h, m, wp, lp) };
                let wide = s.grips[g as usize].get().is_some_and(|r| r.w > r.h);
                SetCursor(LoadCursorW(None, if wide { IDC_SIZENS } else { IDC_SIZEWE }).ok());
                return LRESULT(1);
            }
            // The mouse at the left edge brings a sidebar that is out of the way.
            WM_MOUSEMOVE if x < ui::FRAME && s.dragging.get().is_none() && s.side() < 1.0 => w.side_over(true),
            WM_LBUTTONDOWN => { s.dragging.set(grip(x, y)); if s.dragging.get().is_some() { SetCapture(h); } }
            WM_MOUSEMOVE => {
                if let Some(g) = s.dragging.get() { w.dragged_grip(g, x, y) }
                let g = s.dragging.get().or_else(|| grip(x, y));
                if s.hot.replace(g) != g { s.redraw_stage() }
                watch_leave(h);
            }
            WM_MOUSELEAVE => if s.hot.take().is_some() { s.redraw_stage() },
            WM_LBUTTONUP => { s.dragging.set(None); let _ = ReleaseCapture(); }
            _ => return DefWindowProcW(h, m, wp, lp),
        }
        DONE
    }
}

unsafe extern "system" fn panel_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let Some(w) = win_of(h) else { return DefWindowProcW(h, m, wp, lp) };
        let s = &w.shell;
        let Some(p) = s.floats.iter().find(|p| p.hwnd == h) else { return DONE };
        let at = || { let k = s.scale(); (point(lp).0 as f64 / k - SHADE, point(lp).1 as f64 / k - SHADE) };
        match m {
            WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
            WM_TIMER => { p.ticking.set(false); p.push() }
            // The list under the address goes away as soon as the address loses the keyboard, so it can't wait.
            WM_LBUTTONDOWN if p.kind == Float::Drop => { let (x, y) = at(); p.press(&w, x, y) }
            WM_LBUTTONDOWN => {
                let (x, y) = at();
                p.over.set(Some((x, y)));
                p.held.set(Some(w.float_under(p.kind, &p.hits.borrow(), x, y)));
                if p.kind == Float::Group { w.group_hold(x, y) }
                SetCapture(h);
                p.draw(&w);
            }
            WM_LBUTTONUP => {
                let (x, y) = at();
                let Some(held) = p.held.take() else { return DONE };
                let _ = ReleaseCapture();
                if p.kind == Float::Group && w.group_drop(x) { return DONE }
                let same = w.float_under(p.kind, &p.hits.borrow(), x, y) == held;
                p.draw(&w);
                if same { p.press(&w, x, y) }
            }
            WM_CAPTURECHANGED => p.held.set(None),
            WM_MOUSEMOVE => {
                let (x, y) = at();
                if p.kind == Float::Group && p.held.get().is_some() && w.group_pull(x, y) { return DONE }
                watch_leave(h);
                // The shadow around it isn't the panel.
                p.hover(&w, Some((x, y)).filter(|_| x >= 0.0 && y >= 0.0 && x < p.at.get().w && y < p.at.get().h));
            }
            WM_MOUSELEAVE => p.hover(&w, None),
            WM_MOUSEWHEEL => w.float_wheel(p.kind, turned(wp)),
            _ => return DefWindowProcW(h, m, wp, lp),
        }
        DONE
    }
}

unsafe extern "system" fn find_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let Some(w) = win_of(h) else { return DefWindowProcW(h, m, wp, lp) };
        match m {
            WM_ERASEBKGND => return LRESULT(1),
            WM_PAINT => paint(h, |dc| { let (a, b) = client(h); flat(dc, a, b, SHEET) }),
            WM_CTLCOLOREDIT => {
                thread_local!(static B: HBRUSH = unsafe { CreateSolidBrush(rgb(SHEET)) });
                return text_colors(&w, HDC(wp.0 as _), B.with(|b| *b), rgb(SHEET));
            }
            WM_COMMAND if (wp.0 >> 16) as u32 == EN_CHANGE && !w.shell.quiet.get() => w.wrote(),
            WM_CLOSE => w.find_bar(false),
            _ => return DefWindowProcW(h, m, wp, lp),
        }
        DONE
    }
}

unsafe extern "system" fn shade_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if m == WM_PAINT { paint(h, |dc| { let (a, b) = client(h); flat(dc, a, b, (0.0, 0.0, 0.0, 1.0)) }); return DONE }
    unsafe { DefWindowProcW(h, m, wp, lp) }
}
unsafe extern "system" fn cover_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let Some(w) = win_of(h) else { return DefWindowProcW(h, m, wp, lp) };
        let s = &w.shell;
        let k = s.scale();
        let (x, y) = (point(lp).0 as f64 / k, point(lp).1 as f64 / k);
        let hit = || s.caption.borrow().iter().find(|c| c.0.has(x, y)).map(|c| c.1.clone());
        match m {
            WM_NCHITTEST => return through(&w, lp),
            WM_ERASEBKGND => return LRESULT(1),
            WM_PAINT => paint(h, |dc| {
                let (pw, ph) = client(h);
                let made = Canvas::paint(pw, ph, k, |p| {
                    let (a, b) = (pw as f64 / k, ph as f64 / k);
                    ui::locked(p, a, b, "Click to unlock with Windows Hello.");
                    *s.caption.borrow_mut() = ui::caption(p, a, 36.0, IsZoomed(s.hwnd).as_bool(), None, None);
                });
                if let Some(c) = made { c.copy_to(dc) }
            }),
            WM_LBUTTONDOWN if y < ROW1 && hit().is_none() => drag_window(&w),
            WM_LBUTTONDBLCLK if y < ROW1 && hit().is_none() => s.zoom(),
            WM_LBUTTONUP => match hit() {
                Some(Hit::Minimize) => s.minimize(),
                Some(Hit::Exit) => s.close(),
                _ => super::ask_unlock(&w),
            },
            _ => return DefWindowProcW(h, m, wp, lp),
        }
        DONE
    }
}

/// Holds one web page.
/// A small window over the main one, with one page in it and the name of its site above that. Windows keeps it in front of the
/// main one, and puts it away together with it.
#[derive(Clone)]
pub struct Small { hwnd: HWND, view: View, main: HWND, stage: HWND }
impl Small {
    pub fn new(shell: &Shell, v: &View, size: (f64, f64)) -> Small {
        let peek = v.win().and_then(|w| w.tab_of(v)).is_some_and(|t| t.peek.get());
        let style = WS_CAPTION | WS_SYSMENU | WS_THICKFRAME | WS_CLIPCHILDREN | if peek { WS_MAXIMIZEBOX } else { WINDOW_STYLE(0) };
        let (wide, high) = if peek { (1500.0, 1400.0) } else { (900.0, 900.0) };
        let hwnd = window(w!("AphelionSmall"), "", style, WINDOW_EX_STYLE(0), Some(shell.hwnd));
        dwm(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, 1);
        unsafe {
            let (mut over, mut m) = (RECT::default(), MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() });
            let _ = GetWindowRect(shell.hwnd, &mut over);
            let _ = GetMonitorInfoW(MonitorFromWindow(shell.hwnd, MONITOR_DEFAULTTONEAREST), &mut m);
            let room = m.rcWork;
            // A page may ask for anything. Smaller than this nobody can sign in, and larger it would pass for a whole window.
            let mut r = RECT { left: 0, top: 0, right: shell.px(size.0.clamp(400.0, wide)), bottom: shell.px(size.1.clamp(480.0, high)) };
            let _ = AdjustWindowRectExForDpi(&mut r, style, false, WINDOW_EX_STYLE(0), GetDpiForWindow(shell.hwnd));
            let (w, h) = ((r.right - r.left).min(room.right - room.left), (r.bottom - r.top).min(room.bottom - room.top));
            let mid = |a: i32, b: i32, own: i32, low: i32, most: i32| (a + (b - a - own) / 2).min(most - own).max(low);
            let _ = SetWindowPos(hwnd, None, mid(over.left, over.right, w, room.left, room.right), mid(over.top, over.bottom, h, room.top, room.bottom), w, h, SWP_NOZORDER | SWP_NOACTIVATE);
        }
        if let Some(w) = shell.win.get() { WINS.with(|m| m.borrow_mut().insert(hwnd.0 as isize, w.clone())); }
        let me = Small { hwnd, view: v.clone(), main: shell.hwnd, stage: shell.stage };
        v.move_to(hwnd);
        me.fit(shell);
        me.hide(false);
        me
    }
    /// The page fills it.
    fn fit(&self, shell: &Shell) {
        let ((w, h), k) = (client(self.hwnd), unsafe { GetDpiForWindow(self.hwnd) } as f64 / 96.0);
        self.view.place(shell, Some((r(0.0, 0.0, w as f64 / k, h as f64 / k), 0.0)));
    }
    pub fn name(&self, name: &str) { unsafe { let _ = SetWindowTextW(self.hwnd, &hstr(name)); } }
    #[cfg(feature = "drive")]
    pub fn called(&self) -> String { let mut b = [0u16; 300]; let n = unsafe { GetWindowTextW(self.hwnd, &mut b) }; String::from_utf16_lossy(&b[..n.max(0) as usize]) }
    #[cfg(feature = "drive")]
    pub fn press_close(&self) { unsafe { let _ = PostMessageW(Some(self.hwnd), WM_SYSCOMMAND, WPARAM(SC_CLOSE as usize), LPARAM(0)); } }
    pub fn is_front(&self) -> bool { unsafe { GetForegroundWindow() == self.hwnd } }
    pub fn front(&self) { unsafe { let _ = SetForegroundWindow(self.hwnd); } self.view.focus() }
    pub fn unseen(&self, on: bool) { unsafe { if SetWindowDisplayAffinity(self.hwnd, if on { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE }).is_err() && on { let _ = SetWindowDisplayAffinity(self.hwnd, WDA_MONITOR); } } }
    pub fn hide(&self, on: bool) { unsafe { let _ = ShowWindow(self.hwnd, if on { SW_HIDE } else { SW_SHOWNOACTIVATE }); } }
    /// Windows fades it out by itself.
    pub fn fall(&self, _calm: bool, done: impl FnOnce() + 'static) { done() }
    pub fn close(&self) {
        // The page may have a download to finish, and would go away together with the window it is in.
        self.view.move_to(self.stage);
        // The main window comes to the front first. Otherwise Windows may pick one of another program.
        unsafe { if self.is_front() { let _ = SetForegroundWindow(self.main); } let _ = DestroyWindow(self.hwnd); }
        WINS.with(|m| m.borrow_mut().remove(&(self.hwnd.0 as isize)));
    }
}
unsafe extern "system" fn small_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let next = || DefWindowProcW(h, m, wp, lp);
        if m == WM_ERASEBKGND { return LRESULT(1) }
        if m == WM_PAINT { paint(h, |dc| { let (a, b) = client(h); flat(dc, a, b, DARK) }); return DONE }
        if m == WM_GETMINMAXINFO {
            let s = GetDpiForWindow(h) as i32;
            (*(lp.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: 360 * s / 96, y: 400 * s / 96 };
            return DONE;
        }
        if !matches!(m, WM_SIZE | WM_MOVE | WM_SETFOCUS | WM_ACTIVATE | WM_DPICHANGED | WM_CLOSE) && !(m == WM_SYSCOMMAND && wp.0 as u32 & 0xfff0 == SC_MAXIMIZE) { return next() }
        let Some(w) = win_of(h) else { return next() };
        let it = w.small.borrow().iter().find_map(|s| s.frame.as_ref().filter(|f| f.hwnd == h).map(|f| (s.tab.id, f.clone())));
        match m {
            WM_ACTIVATE => if low(wp) == WA_INACTIVE { app::left(&w) } else { app::came(&w) },
            WM_DPICHANGED => {
                let r = &*(lp.0 as *const RECT);
                let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                return DONE;
            }
            _ => if let Some((id, f)) = it { match m {
                WM_SIZE => if wp.0 as u32 != SIZE_MINIMIZED { f.fit(&w.shell) },
                WM_MOVE => f.view.moved(),
                WM_SETFOCUS => { f.view.focus(); return DONE }
                // As large as it gets is a tab.
                WM_SYSCOMMAND => { later(0.0, move || w.keep_peek()); return DONE }
                _ => { later(0.0, move || w.shut_small(id)); return DONE }
            } }
        }
        next()
    }
}

unsafe extern "system" fn slot_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_ERASEBKGND => LRESULT(1),
            // Only there until the page is.
            WM_PAINT => { took!("slot drawn"); paint(h, |_| {}); draw::fill(h, rgb(DARK)); DONE }
            _ => DefWindowProcW(h, m, wp, lp),
        }
    }
}

/// The address and find fields.
unsafe extern "system" fn edit_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM, _id: usize, _data: usize) -> LRESULT {
    unsafe {
        let Some(w) = win_of(h) else { return DefSubclassProc(h, m, wp, lp) };
        let s = &w.shell;
        let finding = h == s.find_edit;
        match m {
            WM_KEYDOWN => {
                let ctrl = GetKeyState(VK_CONTROL.0 as i32) < 0;
                match VIRTUAL_KEY(wp.0 as u16) {
                    VK_RETURN if finding => w.entered(GetKeyState(VK_SHIFT.0 as i32) < 0),
                    VK_RETURN => w.submit(),
                    VK_ESCAPE => if finding { w.leave_field() } else { w.end_typing() },
                    VK_DOWN if !finding => w.pick_step(1),
                    VK_UP if !finding => w.pick_step(-1),
                    // Removes the word before the cursor. The field itself would type a strange character.
                    VK_BACK if ctrl => {
                        let (mut a, mut b) = (0u32, 0u32);
                        SendMessageW(h, EM_GETSEL, Some(WPARAM(&mut a as *mut _ as usize)), Some(LPARAM(&mut b as *mut _ as isize)));
                        if a == b {
                            let t: Vec<u16> = s.read(h).encode_utf16().take(b as usize).collect();
                            let word = |c: &u16| char::from_u32(*c as u32).is_none_or(|c| c.is_alphanumeric());
                            let end = t.iter().rposition(|c| word(c)).map_or(0, |i| i + 1);
                            a = t[..end].iter().rposition(|c| !word(c)).map_or(0, |i| i + 1) as u32;
                            SendMessageW(h, EM_SETSEL, Some(WPARAM(a as usize)), Some(LPARAM(b as isize)));
                        }
                        SendMessageW(h, EM_REPLACESEL, Some(WPARAM(1)), Some(LPARAM(w!("").0 as isize)));
                    }
                    VK_A if ctrl => { SendMessageW(h, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1))); }
                    _ => return DefSubclassProc(h, m, wp, lp),
                }
                return DONE;
            }
            WM_CONTEXTMENU if !read_aloud() => { s.text_menu(&w, h, lp.0 == -1); return DONE }
            // Older mice and settings send the wheel here instead of to the list under the mouse.
            WM_MOUSEWHEEL if !finding => { w.float_wheel(Float::Drop, turned(wp)); return DONE }
            // Handled above; the field would beep at them.
            WM_CHAR if matches!(wp.0, 1 | 13 | 27 | 127) => return DONE,
            WM_KILLFOCUS if !finding && s.typing.replace(false) => {
                let done = DefSubclassProc(h, m, wp, lp);
                let _ = ShowWindow(h, SW_HIDE);
                w.end_picks();
                let me = Rc::downgrade(&w);
                later(0.0, move || if let Some(w) = me.upgrade() { w.show_address() });
                return done;
            }
            _ => {}
        }
        DefSubclassProc(h, m, wp, lp)
    }
}
