//! The Windows window around the pages: its bar, floating panels, menus and dialogs.
use super::draw::{Brush, Canvas, font_name};
use super::web::{Env, View};
use super::{hstr, later};
use crate::app::{self, Item};
use crate::ui::{self, BAR, Hit, Paint, R, ROW1, r};
use crate::win::{Grip, Win};
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};
use std::time::Instant;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, HSTRING, PCWSTR, w};

const DARK: ui::C = (0.035, 0.04, 0.052, 1.0);
/// Space around a floating panel for its shadow.
const SHADE: f64 = 30.0;
/// Private windows show a frame in your accent color.
const EDGE: i32 = 2;

thread_local!(static WINS: RefCell<HashMap<isize, Weak<Win>>> = RefCell::default());
pub fn win_of(h: HWND) -> Option<Rc<Win>> { WINS.with(|w| w.borrow().get(&(h.0 as isize)).and_then(|w| w.upgrade())) }
pub fn root(h: HWND) -> HWND { unsafe { GetAncestor(h, GA_ROOTOWNER) } }

pub struct Shell {
    pub hwnd: HWND,
    bar: HWND,
    pub stage: HWND,
    edit: HWND,
    find: HWND,
    find_edit: HWND,
    cover: HWND,
    tips: HWND,
    drop: Panel,
    note: Panel,
    player: Panel,
    pub private: bool,
    pub env: RefCell<Rc<Env>>,
    win: OnceCell<Weak<Win>>,
    text: RefCell<String>,
    typing: Cell<bool>,
    /// Hush itself is changing the text, nobody is typing.
    quiet: Cell<bool>,
    field: Cell<COLORREF>,
    brush: Cell<HBRUSH>,
    font: Cell<HFONT>,
    grips: [Cell<Option<R>>; 2],
    dragging: Cell<Option<Grip>>,
    /// Around the active half of a split.
    pub ring: Cell<Option<R>>,
    full: Cell<Option<WINDOWPLACEMENT>>,
    zoomed: Cell<bool>,
    leaving: Cell<bool>,
    caption: RefCell<Vec<(R, Hit)>>,
    pub escapes: Cell<(u8, Option<Instant>)>,
    /// A link was just middle-clicked, so its tab opens behind.
    pub middle: Cell<Option<Instant>>,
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
    class(w!("HushMain"), Some(main_proc), false);
    class(w!("HushBar"), Some(bar_proc), true);
    class(w!("HushStage"), Some(stage_proc), false);
    class(w!("HushPanel"), Some(panel_proc), false);
    class(w!("HushFind"), Some(find_proc), false);
    class(w!("HushCover"), Some(cover_proc), true);
    class(w!("HushSlot"), Some(slot_proc), false);
}
pub fn window(name: PCWSTR, title: &str, style: WINDOW_STYLE, ex: WINDOW_EX_STYLE, parent: Option<HWND>) -> HWND {
    unsafe { CreateWindowExW(ex, name, &hstr(title), style, CW_USEDEFAULT, 0, 10, 10, parent, None, Some(GetModuleHandleW(None).unwrap().into()), None).expect("window") }
}
fn dwm(h: HWND, what: DWMWINDOWATTRIBUTE, v: u32) { unsafe { let _ = DwmSetWindowAttribute(h, what, (&v as *const u32).cast(), 4); } }
fn point(l: LPARAM) -> (i32, i32) { (l.0 as i16 as i32, (l.0 >> 16) as i16 as i32) }
fn low(w: WPARAM) -> u32 { (w.0 & 0xffff) as u32 }
fn rgb(c: ui::C) -> COLORREF { let b = |v: f64| (v * 255.0).round() as u32; COLORREF(b(c.0) | b(c.1) << 8 | b(c.2) << 16) }
fn client(h: HWND) -> (i32, i32) { let mut c = RECT::default(); unsafe { let _ = GetClientRect(h, &mut c); } (c.right, c.bottom) }
fn paint(h: HWND, f: impl FnOnce(HDC)) {
    let mut p = PAINTSTRUCT::default();
    unsafe { let dc = BeginPaint(h, &mut p); f(dc); let _ = EndPaint(h, &p); }
}
fn flat(dc: HDC, w: i32, h: i32, c: ui::C) { unsafe { let b = CreateSolidBrush(rgb(c)); FillRect(dc, &RECT { left: 0, top: 0, right: w, bottom: h }, b); let _ = DeleteObject(b.into()); } }
fn edge(h: HWND) -> i32 { unsafe { let d = GetDpiForWindow(h); GetSystemMetricsForDpi(SM_CYSIZEFRAME, d) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, d) } }

impl Shell {
    pub fn new(private: bool) -> Shell {
        let hwnd = window(w!("HushMain"), if private { "Hush Private" } else { "Hush" }, WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, WINDOW_EX_STYLE(0), None);
        let child = WS_CHILD | WS_VISIBLE | WS_CLIPCHILDREN | WS_CLIPSIBLINGS;
        let none = WINDOW_EX_STYLE(0);
        let stage = window(w!("HushStage"), "", child, none, Some(hwnd));
        let bar = window(w!("HushBar"), "", child, none, Some(hwnd));
        let cover = window(w!("HushCover"), "", WS_CHILD | WS_CLIPSIBLINGS, none, Some(hwnd));
        let edit_style = WS_CHILD | WINDOW_STYLE(ES_AUTOHSCROLL as u32);
        let edit = window(w!("EDIT"), "", edit_style, none, Some(bar));
        let find = window(w!("HushFind"), "", WS_POPUP | WS_CLIPCHILDREN, WS_EX_TOOLWINDOW, Some(hwnd));
        let find_edit = window(w!("EDIT"), "", edit_style | WS_VISIBLE, none, Some(find));
        let tips = window(TOOLTIPS_CLASSW, "", WS_POPUP | WINDOW_STYLE(TTS_ALWAYSTIP | TTS_NOPREFIX), WS_EX_TOPMOST, Some(hwnd));
        dwm(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, 1);
        dwm(find, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND.0 as u32);
        if private { dwm(hwnd, DWMWA_BORDER_COLOR, rgb(ui::tone(app::accent(), 1.0)).0) }
        let s = Shell {
            hwnd, bar, stage, edit, find, find_edit, cover, tips, drop: Panel::new(Kind::Drop, hwnd), note: Panel::new(Kind::Note, hwnd), player: Panel::new(Kind::Player, hwnd), private,
            env: RefCell::new(if private { Env::new(true, None) } else { super::shared_env() }), win: OnceCell::new(), text: RefCell::default(), typing: Cell::new(false), quiet: Cell::new(false),
            field: Cell::new(COLORREF(0xffffffff)), brush: Cell::default(), font: Cell::default(), grips: Default::default(), dragging: Cell::new(None), ring: Cell::new(None), full: Cell::new(None), zoomed: Cell::new(false), leaving: Cell::new(false),
            caption: RefCell::default(), escapes: Cell::new((0, None)), middle: Cell::new(None),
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
        s.fonts();
        s.first_place();
        s
    }
    pub fn bind(&self, w: &Rc<Win>) {
        let _ = self.win.set(Rc::downgrade(w));
        for h in self.all() { WINS.with(|m| m.borrow_mut().insert(h.0 as isize, Rc::downgrade(w))); }
        self.layout();
    }
    fn all(&self) -> [HWND; 10] { [self.hwnd, self.bar, self.stage, self.edit, self.find, self.find_edit, self.cover, self.drop.hwnd, self.note.hwnd, self.player.hwnd] }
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
    fn remember_place(&self) {
        let mut p = self.full.get().unwrap_or(WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() });
        if self.private || (self.full.get().is_none() && unsafe { GetWindowPlacement(self.hwnd, &mut p) }.is_err()) { return }
        // This position doesn't count the taskbar when it is on the top or left; close enough to land on the same screen.
        let r = p.rcNormalPosition;
        let big = p.showCmd == SW_SHOWMAXIMIZED.0 as u32 || p.flags.contains(WPF_RESTORETOMAXIMIZED);
        app::with(|a| a.store.borrow().set("frame", &format!("{} {} {} {} {}", r.left, r.top, r.right - r.left, r.bottom - r.top, big as i32)).ok());
    }
    pub fn show(&self) {
        unsafe {
            let _ = ShowWindow(self.hwnd, if self.zoomed.get() { SW_SHOWMAXIMIZED } else { SW_SHOWNORMAL });
            let _ = SetForegroundWindow(self.hwnd);
        }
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
    pub fn draw_now(&self) { unsafe { let _ = UpdateWindow(self.bar); } }
    pub fn restyle(&self) {
        let Some(w) = self.win() else { return };
        for p in [&self.note, &self.player, &self.drop] { if p.on.get() { p.draw(&w) } }
        if self.private { dwm(self.hwnd, DWMWA_BORDER_COLOR, rgb(ui::tone(app::accent(), 1.0)).0) }
        unsafe { let _ = InvalidateRect(Some(self.hwnd), None, false); let _ = InvalidateRect(Some(self.stage), None, false); }
    }
    pub fn frame(&self) -> (f64, bool, bool, bool) { (12.0, true, unsafe { IsZoomed(self.hwnd).as_bool() }, false) }
    pub fn stage(&self) -> (f64, f64) { let (w, h) = client(self.stage); (w as f64 / self.scale(), h as f64 / self.scale()) }
    fn width(&self) -> f64 { client(self.bar).0 as f64 / self.scale() }

    pub fn layout(&self) {
        let (w, h) = client(self.hwnd);
        if w == 0 || h == 0 { return }
        let bar = if self.full.get().is_some() { 0 } else { self.px(BAR) };
        let e = if self.private && bar > 0 { EDGE } else { 0 };
        unsafe {
            let _ = SetWindowPos(self.bar, None, 0, 0, w, bar, SWP_NOZORDER | SWP_NOACTIVATE);
            let _ = SetWindowPos(self.stage, None, e, bar, w - 2 * e, h - bar - e, SWP_NOZORDER | SWP_NOACTIVATE);
            let _ = SetWindowPos(self.cover, Some(HWND_TOP), 0, 0, w, h, SWP_NOACTIVATE);
        }
        self.place_edit();
        self.place_panels();
        self.redraw();
    }
    fn place_panels(&self) {
        let w = self.width();
        self.note.go(r(w - ui::NOTE.0 - 14.0, BAR + 10.0, ui::NOTE.0, ui::NOTE.1));
        self.player.go(r(w - ui::PLAYER.0 - 12.0, BAR + 10.0, ui::PLAYER.0, ui::PLAYER.1));
        if self.drop.on.get() { self.show_picks() }
        let mut p = POINT { x: self.px(w - 294.0 - 14.0), y: self.px(BAR + 10.0) };
        unsafe {
            let _ = ClientToScreen(self.hwnd, &mut p);
            let _ = SetWindowPos(self.find, None, p.x, p.y, self.px(294.0), self.px(44.0), SWP_NOZORDER | SWP_NOACTIVATE);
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
            let f = CreateFontW(-self.px(13.5), 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, &font_name());
            for e in [self.edit, self.find_edit] { SendMessageW(e, WM_SETFONT, Some(WPARAM(f.0 as usize)), Some(LPARAM(1))); }
            let old = self.font.replace(f);
            if !old.is_invalid() { let _ = DeleteObject(old.into()); }
            let _ = SetWindowPos(self.find_edit, None, self.px(42.0), self.px(12.0), self.px(236.0), self.px(20.0), SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }
    fn place_edit(&self) {
        let Some(w) = self.win().filter(|_| self.typing.get()) else { return };
        let a = ui::address_box(&w.look(), self.width());
        let h = self.px(19.0);
        unsafe { let _ = SetWindowPos(self.edit, None, self.px(a.x + 34.0), self.px(a.y) + (self.px(a.h) - h) / 2, self.px(a.w - 46.0), h, SWP_NOZORDER | SWP_NOACTIVATE); }
    }
    fn read(&self, e: HWND) -> String {
        let mut b = vec![0u16; unsafe { GetWindowTextLengthW(e) } as usize + 1];
        let n = unsafe { GetWindowTextW(e, &mut b) } as usize;
        String::from_utf16_lossy(&b[..n])
    }
    pub fn typing(&self) -> bool { self.typing.get() }
    pub fn address(&self) -> String { if self.typing.get() { self.read(self.edit) } else { self.text.borrow().clone() } }
    pub fn set_address(&self, t: &str) {
        *self.text.borrow_mut() = t.into();
        self.redraw();
    }
    pub fn focus_address(&self, t: &str) {
        self.typing.set(true);
        self.write(t);
        self.place_edit();
        self.redraw();
        self.draw_now();
        unsafe {
            let _ = ShowWindow(self.edit, SW_SHOW);
            let _ = SetFocus(Some(self.edit));
            SendMessageW(self.edit, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
        }
    }
    fn write(&self, t: &str) {
        self.quiet.set(true);
        unsafe { let _ = SetWindowTextW(self.edit, &hstr(t)); }
        self.quiet.set(false);
    }
    #[cfg(feature = "drive")]
    pub fn write_for_test(&self, t: &str) { self.write(t) }
    pub fn stop_typing(&self) {
        if !self.typing.replace(false) { return }
        unsafe {
            if GetFocus() == self.edit { let _ = SetFocus(Some(self.hwnd)); }
            let _ = ShowWindow(self.edit, SW_HIDE);
        }
        self.redraw();
    }
    pub fn find_bar(&self, on: bool) {
        unsafe {
            if on {
                self.place_panels();
                let _ = ShowWindow(self.find, SW_SHOW);
                let _ = SetFocus(Some(self.find_edit));
                SendMessageW(self.find_edit, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
            } else if IsWindowVisible(self.find).as_bool() {
                let _ = ShowWindow(self.find, SW_HIDE);
                if let Some(v) = self.win().and_then(|w| w.web()) { v.end_find() }
            }
        }
    }
    pub fn finding(&self) -> String { self.read(self.find_edit) }
    pub fn show_picks(&self) {
        let Some(w) = self.win() else { return };
        let n = w.picks.borrow().len();
        if n > 0 {
            let a = ui::address_box(&w.look(), self.width());
            self.drop.go(r(a.x, BAR - 1.0, a.w.max(420.0), ui::drop_height(n)));
        }
        self.drop.show(&w, n > 0);
    }

    // ── panels ──

    pub fn note(&self, on: bool) { if let Some(w) = self.win() { self.note.show(&w, on) } }
    pub fn player(&self, on: bool) { if let Some(w) = self.win() { self.player.show(&w, on) } }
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
        self.grips[g as usize].set(at);
        if g == Grip::Split && at.is_none() { self.ring.set(None) }
        unsafe { let _ = InvalidateRect(Some(self.stage), None, false); }
    }
    pub fn cover(&self, on: bool) {
        unsafe {
            let _ = ShowWindow(self.cover, if on { SW_SHOW } else { SW_HIDE });
            let _ = ShowWindow(self.stage, if on { SW_HIDE } else { SW_SHOW });
            if on {
                for p in [&self.note, &self.player, &self.drop] { let _ = ShowWindow(p.hwnd, SW_HIDE); }
                let _ = ShowWindow(self.find, SW_HIDE);
                let _ = SetFocus(Some(self.cover));
            } else {
                for p in [&self.note, &self.player] { if p.on.get() { let _ = ShowWindow(p.hwnd, SW_SHOWNOACTIVATE); } }
                let _ = SetFocus(Some(self.hwnd));
            }
        }
    }

    // ── menus and dialogs ──

    pub fn menu(&self, items: &[Item], at: Option<(f64, f64)>) {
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
    fn dialog(&self, title: &str, text: &str, yes: Option<&str>) -> bool {
        let (t, b, y) = (hstr(title), hstr(text), hstr(yes.unwrap_or("")));
        let buttons = [TASKDIALOG_BUTTON { nButtonID: 100, pszButtonText: PCWSTR(y.as_ptr()) }];
        let mut c = TASKDIALOGCONFIG { cbSize: size_of::<TASKDIALOGCONFIG>() as u32, hwndParent: self.hwnd, dwFlags: TDF_POSITION_RELATIVE_TO_WINDOW | TDF_ALLOW_DIALOG_CANCELLATION, dwCommonButtons: if yes.is_some() { TDCBF_CANCEL_BUTTON } else { TDCBF_OK_BUTTON }, pszWindowTitle: w!("Hush"), pszMainInstruction: PCWSTR(t.as_ptr()), pszContent: PCWSTR(b.as_ptr()), ..Default::default() };
        if yes.is_some() { c.cButtons = 1; c.pButtons = buttons.as_ptr(); c.nDefaultButton = 100 }
        let mut n = 0;
        unsafe { TaskDialogIndirect(&c, Some(&mut n), None, None) }.is_ok() && n == 100
    }
    pub fn ask(&self, title: &str, text: &str, yes: &str) -> bool { self.dialog(title, text, Some(yes)) }
    pub fn tell(&self, title: &str, text: &str) { self.dialog(title, text, None); }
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

    pub fn view(&self, tor: bool) -> View { View::make(self, tor, None) }
    /// Starts over with an empty private data store, through Tor or not.
    pub fn fresh_data(&self, tor: bool) -> Result<(), String> {
        let door = if tor { Some(crate::tor::door().ok_or("Tor couldn't start.")?) } else { None };
        *self.env.borrow_mut() = Env::new(true, door);
        Ok(())
    }

    fn paint_bar(&self, w: &Rc<Win>, dc: HDC) {
        let (pw, ph) = client(self.bar);
        let (scale, width) = (self.scale(), self.width());
        let a = ui::address_box(&w.look(), width);
        let made = Canvas::paint(pw, ph, scale, |b| {
            w.paint(b, width);
            if !self.typing.get() {
                let t = self.text.borrow();
                let at = r(a.x + 66.0, a.y, a.w - 132.0, a.h);
                if t.is_empty() { b.text("Search or type a site", at, 13.5, ui::Weight::Regular, ui::white(0.42), ui::Align::Center) } else { b.text(&t, at, 13.5, ui::Weight::Regular, ui::white(0.94), ui::Align::Center) }
            }
            if self.private {
                let (c, e) = (ui::tone(app::accent(), 1.0), EDGE as f64 / scale);
                for at in [r(0.0, 0.0, width, e), r(0.0, 0.0, e, BAR), r(width - e, 0.0, e, BAR)] { b.fill(at, 0.0, c) }
            }
        });
        let Some(c) = made else { return };
        // The text box can't be see-through, so it takes the exact color behind it.
        let under = c.pixel(self.px(a.x + a.w / 2.0), self.px(a.y + 4.0));
        if self.typing.get() && self.field.replace(under) != under {
            unsafe {
                let old = self.brush.replace(CreateSolidBrush(under));
                if !old.is_invalid() { let _ = DeleteObject(old.into()); }
                let _ = InvalidateRect(Some(self.edit), None, true);
            }
        }
        c.copy_to(dc);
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

#[derive(Clone, Copy, PartialEq)]
enum Kind { Drop, Note, Player }
/// Its own small see-through window, so it can lie over the page with soft corners and a shadow.
struct Panel { hwnd: HWND, owner: HWND, kind: Kind, on: Cell<bool>, at: Cell<R>, born: Cell<Option<Instant>>, picture: RefCell<Option<Canvas>>, hits: RefCell<Vec<(R, usize, &'static str)>> }
impl Panel {
    fn new(kind: Kind, owner: HWND) -> Panel {
        Panel { hwnd: window(w!("HushPanel"), "", WS_POPUP, WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, Some(owner)), owner, kind, on: Cell::new(false), at: Cell::default(), born: Cell::new(None), picture: RefCell::default(), hits: RefCell::default() }
    }
    fn scale(&self) -> f64 { unsafe { GetDpiForWindow(self.owner) as f64 / 96.0 } }
    fn go(&self, at: R) { self.at.set(at); if self.on.get() { self.push() } }
    fn show(&self, w: &Win, on: bool) {
        let was = self.on.replace(on);
        unsafe {
            if !on { if was { let _ = ShowWindow(self.hwnd, SW_HIDE); self.picture.take(); } return }
            if !was && moves() { self.born.set(Some(Instant::now())); SetTimer(Some(self.hwnd), 1, 10, None); }
            self.draw(w);
            if !was && !w.locked.get() { let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE); }
        }
    }
    fn draw(&self, w: &Win) {
        let (at, scale, accent) = (self.at.get(), self.scale(), app::accent());
        let mut hits = vec![];
        let side = |v: f64| ((v + SHADE * 2.0) * scale).ceil() as i32;
        let made = Canvas::paint(side(at.w), side(at.h), scale, |p| {
            p.shift(SHADE, SHADE);
            for i in 0..13 { let d = i as f64 * 1.6; p.fill(r(-d, 9.0 - d, at.w + 2.0 * d, at.h + 2.0 * d), 14.0 + d, (0.0, 0.0, 0.0, 0.034)) }
            hits = self.content(w, p, at, accent);
        });
        *self.hits.borrow_mut() = hits;
        *self.picture.borrow_mut() = made;
        self.push();
    }
    fn content(&self, w: &Win, p: &Brush, at: R, accent: ui::Rgb) -> Vec<(R, usize, &'static str)> {
        match self.kind {
            Kind::Drop => { ui::drop(p, &w.pick_rows(), w.picked.get(), accent, at.w); vec![] }
            Kind::Note => w.asking(|a| { let names: Vec<&str> = a.acts.iter().map(|a| a.0).collect(); ui::note(p, &a.title, &a.sub, &names, accent).into_iter().enumerate().map(|(i, r)| (r, i, "")).collect() }).unwrap_or_default(),
            Kind::Player => app::now_playing(w.private).map(|(_, t)| {
                let m = t.media.borrow().clone().unwrap_or_default();
                let art = t.art.borrow().as_ref().and_then(|a| super::Icon::new(&a.1));
                let (title, artist) = (if m.title.is_empty() { t.name() } else { m.title }, if m.artist.is_empty() { t.host() } else { m.artist });
                ui::player(p, &ui::Song { title: &title, artist: &artist, art: art.as_ref(), playing: t.loud(), muted: t.muted.get(), next: m.next, prev: m.prev }, accent).into_iter().map(|(r, n)| (r, 0, n)).collect()
            }).unwrap_or_default(),
        }
    }
    /// Puts the finished picture on screen, partly faded while it appears.
    fn push(&self) {
        let pic = self.picture.borrow();
        let Some(c) = &*pic else { return };
        let t = self.born.get().map_or(1.0, |b| (b.elapsed().as_secs_f64() / 0.17).min(1.0));
        if t >= 1.0 { self.born.set(None); unsafe { let _ = KillTimer(Some(self.hwnd), 1); } }
        let k = 1.0 - (1.0 - t).powi(3);
        let (at, scale) = (self.at.get(), self.scale());
        let mut p = POINT { x: ((at.x - SHADE) * scale).round() as i32, y: ((at.y - SHADE - 9.0 * (1.0 - k)) * scale).round() as i32 };
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: (k * 255.0) as u8, AlphaFormat: AC_SRC_ALPHA as u8 };
        unsafe {
            let _ = ClientToScreen(self.owner, &mut p);
            let _ = UpdateLayeredWindow(self.hwnd, None, Some(&p), Some(&SIZE { cx: c.w, cy: c.h }), Some(c.dc), Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA);
        }
    }
    fn press(&self, w: &Rc<Win>, x: f64, y: f64) {
        let hit = self.hits.borrow().iter().rev().find(|h| h.0.has(x, y)).copied();
        match self.kind {
            Kind::Drop => {
                let i = ((y - 6.0) / ui::PICK) as usize;
                if y >= 6.0 && x >= 0.0 && x < self.at.get().w && i < w.picks.borrow().len() { w.picked.set(Some(i)); w.submit() }
            }
            Kind::Note => if let Some((_, i, _)) = hit { w.answer(i) },
            Kind::Player => if let Some((_, _, n)) = hit { app::media(w.private, n) },
        }
    }
}
/// Off when Windows is set to show fewer animations.
fn moves() -> bool { let mut on = BOOL(1); unsafe { let _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some((&mut on as *mut BOOL).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)); } on.as_bool() }

// ── what Windows sends ──

const DONE: LRESULT = LRESULT(0);
unsafe extern "system" fn main_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let next = || DefWindowProcW(h, m, wp, lp);
        // The page area reaches all the way up: Hush draws the title bar itself.
        if m == WM_NCCALCSIZE && wp.0 != 0 {
            let p = &mut *(lp.0 as *mut NCCALCSIZE_PARAMS);
            let top = p.rgrc[0].top;
            let done = next();
            if GetWindowLongPtrW(h, GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0 { p.rgrc[0].top = top + if IsZoomed(h).as_bool() { edge(h) } else { 0 } }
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
                w.hover(Some((p.x as f64 / s.scale(), p.y as f64 / s.scale())));
                let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE | TME_NONCLIENT, hwndTrack: h, dwHoverTime: 0 });
                // Windows shows its window layouts from here.
                return next();
            }
            WM_NCMOUSELEAVE => w.hover(None),
            WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if max => return DONE,
            WM_NCLBUTTONUP if max => { s.zoom(); return DONE }
            WM_PAINT => { paint(h, |dc| { let (a, b) = client(h); flat(dc, a, b, if s.private { ui::tone(app::accent(), 1.0) } else { DARK }) }); return DONE }
            WM_SIZE => {
                if wp.0 as u32 == SIZE_MINIMIZED { for t in w.tabs.borrow().iter() { if let Some(v) = &*t.view.borrow() { v.seen(false) } } } else { s.layout(); w.place() }
                return DONE;
            }
            WM_MOVE => {
                s.place_panels();
                for t in w.tabs.borrow().iter() { if let Some(v) = &*t.view.borrow() { v.moved() } }
            }
            WM_ACTIVATE if low(wp) != WA_INACTIVE => super::touched(h),
            WM_ACTIVATE if low(wp) == WA_INACTIVE && win_of(HWND(lp.0 as _)).is_none() => { w.end_picks(); w.close_player() }
            WM_ACTIVATEAPP if wp.0 == 0 && super::can_unlock() => w.lock(),
            WM_SETFOCUS => {
                if w.locked.get() { let _ = SetFocus(Some(s.cover)); } else if let Some(v) = w.web() { v.focus() }
                return DONE;
            }
            WM_DPICHANGED => {
                let r = &*(lp.0 as *const RECT);
                s.fonts();
                let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                for p in [&s.note, &s.player, &s.drop] { if p.on.get() { p.draw(&w) } }
                return DONE;
            }
            WM_ENDSESSION if wp.0 != 0 => app::save(),
            WM_CLOSE => {
                if app::windows().len() == 1 && super::downloading() && !s.ask("Stop the download?", "Something is still downloading. Closing Hush stops it.", "Close anyway") { return DONE }
                s.remember_place();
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
    let hit = if w.locked.get() { s.caption.borrow().iter().find(|c| c.0.has(x, y)).map(|c| c.1.clone()) } else { w.hit(x, y) };
    if y < BAR && hit == Some(Hit::Maximize) { HTMAXBUTTON } else { HTCLIENT }
}
/// The bar and the lock let the window itself handle its edges and the maximize button.
fn through(h: HWND, w: &Win, lp: LPARAM) -> LRESULT {
    let mut p = POINT { x: point(lp).0, y: point(lp).1 };
    unsafe { let _ = ScreenToClient(h, &mut p); }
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
            WM_NCHITTEST => return through(h, &w, lp),
            WM_ERASEBKGND => return LRESULT(1),
            // Buttons come and go beside the address while you type in it.
            WM_PAINT => { s.place_edit(); paint(h, |dc| s.paint_bar(&w, dc)) }
            WM_CTLCOLOREDIT => return text_colors(&w, HDC(wp.0 as _), s.brush.get(), s.field.get()),
            WM_COMMAND if (wp.0 >> 16) as u32 == EN_CHANGE && !s.quiet.get() && s.typing.get() => w.typed(),
            WM_MOUSEMOVE => {
                if !s.leaving.replace(true) { let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 }); }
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
        let grip = |x: f64, y: f64| [Grip::Split, Grip::Dev].into_iter().find(|g| s.grips[*g as usize].get().is_some_and(|r| r.has(x, y)));
        let (x, y) = (point(lp).0 as f64 / k, point(lp).1 as f64 / k);
        match m {
            WM_ERASEBKGND => return LRESULT(1),
            WM_PAINT => paint(h, |dc| {
                let (pw, ph) = client(h);
                if s.grips.iter().all(|g| g.get().is_none()) { return flat(dc, pw, ph, DARK) }
                let made = Canvas::paint(pw, ph, k, |p| {
                    p.fill(r(0.0, 0.0, pw as f64 / k, ph as f64 / k), 0.0, DARK);
                    if let Some(a) = s.ring.get() { p.line(r(a.x - 1.5, a.y - 1.5, a.w + 3.0, a.h + 3.0), 10.0, 1.5, ui::tone(app::accent(), 1.0)) }
                    if let Some(g) = s.grips[Grip::Split as usize].get() { p.fill(r(g.x + g.w / 2.0 - 1.5, g.y + g.h / 2.0 - 18.0, 3.0, 36.0), 1.5, ui::white(0.4)) }
                    if let Some(g) = s.grips[Grip::Dev as usize].get() {
                        let wide = g.w > g.h;
                        p.fill(if wide { r(g.x + g.w / 2.0 - 18.0, g.y + 1.5, 36.0, 3.0) } else { r(g.x + 1.5, g.y + g.h / 2.0 - 18.0, 3.0, 36.0) }, 1.5, ui::white(0.3));
                    }
                });
                if let Some(c) = made { c.copy_to(dc) }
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
            WM_LBUTTONDOWN => { s.dragging.set(grip(x, y)); if s.dragging.get().is_some() { SetCapture(h); } }
            WM_MOUSEMOVE => if let Some(g) = s.dragging.get() { w.dragged_grip(g, x, y) },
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
        let Some(p) = [&s.drop, &s.note, &s.player].into_iter().find(|p| p.hwnd == h) else { return DONE };
        match m {
            WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
            WM_TIMER => p.push(),
            WM_LBUTTONDOWN => { let k = s.scale(); p.press(&w, point(lp).0 as f64 / k - SHADE, point(lp).1 as f64 / k - SHADE) }
            _ => return DefWindowProcW(h, m, wp, lp),
        }
        DONE
    }
}

unsafe extern "system" fn find_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        const BACK: ui::C = (0.098, 0.108, 0.135, 1.0);
        let Some(w) = win_of(h) else { return DefWindowProcW(h, m, wp, lp) };
        match m {
            WM_ERASEBKGND => return LRESULT(1),
            WM_PAINT => paint(h, |dc| {
                let ((pw, ph), k) = (client(h), w.shell.scale());
                let made = Canvas::paint(pw, ph, k, |p| {
                    let (a, b) = (pw as f64 / k, ph as f64 / k);
                    p.fill(r(0.0, 0.0, a, b), 0.0, BACK);
                    p.line(r(0.5, 0.5, a - 1.0, b - 1.0), 8.0, 1.0, ui::white(0.14));
                    p.sign("search", r(14.0, 0.0, 20.0, b), 16.0, ui::white(0.55));
                });
                if let Some(c) = made { c.copy_to(dc) }
            }),
            WM_CTLCOLOREDIT => {
                thread_local!(static B: HBRUSH = unsafe { CreateSolidBrush(rgb(BACK)) });
                return text_colors(&w, HDC(wp.0 as _), B.with(|b| *b), rgb(BACK));
            }
            WM_COMMAND if (wp.0 >> 16) as u32 == EN_CHANGE => if let Some(v) = w.web() { v.find(&w.shell.finding(), false) },
            WM_CLOSE => w.shell.find_bar(false),
            _ => return DefWindowProcW(h, m, wp, lp),
        }
        DONE
    }
}

unsafe extern "system" fn cover_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let Some(w) = win_of(h) else { return DefWindowProcW(h, m, wp, lp) };
        let s = &w.shell;
        let k = s.scale();
        let (x, y) = (point(lp).0 as f64 / k, point(lp).1 as f64 / k);
        let hit = || s.caption.borrow().iter().find(|c| c.0.has(x, y)).map(|c| c.1.clone());
        match m {
            WM_NCHITTEST => return through(h, &w, lp),
            WM_ERASEBKGND => return LRESULT(1),
            WM_PAINT => paint(h, |dc| {
                let (pw, ph) = client(h);
                let made = Canvas::paint(pw, ph, k, |p| {
                    let (a, b) = (pw as f64 / k, ph as f64 / k);
                    ui::locked(p, a, b, app::accent(), "Click to unlock with Windows Hello");
                    p.line(r(1.0, 1.0, a - 2.0, b - 2.0), 0.0, 2.0, ui::tone(app::accent(), 1.0));
                    *s.caption.borrow_mut() = ui::caption(p, a, IsZoomed(s.hwnd).as_bool(), None);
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
unsafe extern "system" fn slot_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_ERASEBKGND => LRESULT(1),
            WM_PAINT => { paint(h, |dc| { let (a, b) = client(h); flat(dc, a, b, DARK) }); DONE }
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
                    VK_RETURN if finding => if let Some(v) = w.web() { v.find(&s.finding(), GetKeyState(VK_SHIFT.0 as i32) < 0) },
                    VK_RETURN => w.submit(),
                    VK_ESCAPE => { if finding { s.find_bar(false) } w.end_typing() }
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
