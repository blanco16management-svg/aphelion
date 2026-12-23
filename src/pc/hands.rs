//! Test builds only: what `drive` needs from Windows. Everything goes through real input and the real screen.
use super::later;
use crate::win::Win;
use std::rc::Rc;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::HSTRING;

pub fn quit() { super::quit() }
pub fn id(w: &Win) -> String { format!("{:?} key {}", w.shell.hwnd.0, unsafe { GetForegroundWindow() } == w.shell.hwnd) }
pub fn size(w: &Win, x: f64, y: f64) {
    let k = w.shell.scale();
    unsafe { let _ = SetWindowPos(w.shell.hwnd, None, 0, 0, (x * k) as i32, (y * k) as i32, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE); }
}
pub fn write(w: &Win, t: &str) { w.shell.write_for_test(t, false); w.typed() }
pub fn write_find(w: &Win, t: &str) { w.shell.write_for_test(t, true) }
pub fn hardened() -> String { "-".into() }
pub fn rules() -> usize { super::engine(|_| 1).unwrap_or(0) }

/// A photo of the window as it is on screen, with everything floating over it.
pub fn film(_w: &Rc<Win>, _name: String, _left: u32, _n: u32) {}
pub fn shot(w: &Rc<Win>, path: String) {
    let r = unsafe {
        let mut r = RECT::default();
        let _ = GetWindowRect(w.shell.hwnd, &mut r);
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(Some(screen));
        let bmp = CreateCompatibleBitmap(screen, w, h);
        let old = SelectObject(dc, bmp.into());
        let _ = BitBlt(dc, 0, 0, w, h, Some(screen), r.left, r.top, SRCCOPY);
        SelectObject(dc, old);
        let done = save(bmp, w as u32, h as u32, &path);
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(dc);
        ReleaseDC(None, screen);
        done
    };
    println!("shot {path} {r:?}");
}
unsafe fn save(bmp: HBITMAP, w: u32, h: u32, path: &str) -> windows::core::Result<()> {
    unsafe {
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let b = f.CreateBitmapFromHBITMAP(bmp, HPALETTE::default(), WICBitmapIgnoreAlpha)?;
        let s = f.CreateStream()?;
        s.InitializeFromFilename(&HSTRING::from(path), GENERIC_WRITE.0)?;
        let e = f.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
        e.Initialize(&s, WICBitmapEncoderNoCache)?;
        let mut fr = None;
        e.CreateNewFrame(&mut fr, std::ptr::null_mut())?;
        let fr = fr.unwrap();
        fr.Initialize(None)?;
        fr.SetSize(w, h)?;
        fr.WriteSource(&b, std::ptr::null())?;
        fr.Commit()?;
        e.Commit()
    }
}

fn place(w: &Win, p: (f64, f64)) {
    let k = w.shell.scale();
    let mut q = POINT { x: (p.0 * k) as i32, y: (p.1 * k) as i32 };
    unsafe { let _ = ClientToScreen(w.shell.hwnd, &mut q); let _ = SetCursorPos(q.x, q.y); }
}
fn button(f: MOUSE_EVENT_FLAGS) { unsafe { SendInput(&[INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: f, ..Default::default() } } }], size_of::<INPUT>() as i32); } }
pub fn mouse(w: &Rc<Win>, at: &[(f64, f64)]) {
    place(w, at[0]);
    for (i, p) in at.iter().copied().enumerate() {
        let w = Rc::downgrade(w);
        later(0.03 + 0.03 * i as f64, move || { if let Some(w) = w.upgrade() { place(&w, p) } if i == 0 { button(MOUSEEVENTF_LEFTDOWN) } });
    }
    later(0.08 + 0.03 * at.len() as f64, || button(MOUSEEVENTF_LEFTUP));
}
pub fn right(w: &Rc<Win>, x: f64, y: f64) {
    place(w, (x, y));
    later(0.05, || button(MOUSEEVENTF_RIGHTDOWN));
    later(0.10, || button(MOUSEEVENTF_RIGHTUP));
}
pub fn tap(w: &Rc<Win>, x: f64, y: f64) { mouse(w, &[(x, y)]) }
fn stroke(k: VIRTUAL_KEY, up: bool) -> INPUT { INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: k, dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, ..Default::default() } } } }
fn send(k: &[VIRTUAL_KEY]) { let all: Vec<INPUT> = k.iter().map(|k| stroke(*k, false)).chain(k.iter().rev().map(|k| stroke(*k, true))).collect(); unsafe { SendInput(&all, size_of::<INPUT>() as i32); } }
/// Takes the Mac's key numbers for Esc and Return.
pub fn key(_w: &Win, code: u16, chars: &str) {
    match code { 53 => send(&[VK_ESCAPE]), 36 => send(&[VK_RETURN]), _ => for c in chars.chars() { send(&[VIRTUAL_KEY(unsafe { VkKeyScanW(c as u16) } as u16 & 0xff)]) } }
}
/// "ctrl+shift+i"
pub fn press(keys: &str) {
    send(&keys.split('+').map(|k| match k {
        "ctrl" => VK_CONTROL, "shift" => VK_SHIFT, "alt" => VK_MENU, "tab" => VK_TAB, "left" => VK_LEFT, "right" => VK_RIGHT, "up" => VK_UP, "down" => VK_DOWN, "esc" => VK_ESCAPE, "enter" => VK_RETURN, "back" => VK_BACK, "plus" => VK_OEM_PLUS, "comma" => VK_OEM_COMMA,
        k if k.len() > 1 && k.starts_with('f') => VIRTUAL_KEY(VK_F1.0 + k[1..].parse::<u16>().unwrap() - 1),
        k => VIRTUAL_KEY(k.to_ascii_uppercase().as_bytes()[0] as u16),
    }).collect::<Vec<_>>());
}
pub fn menus() { println!("menus: only on the Mac") }
pub fn menu(_title: &str) { println!("menu: only on the Mac") }
pub fn panel(_press: &str) { println!("panel: only on the Mac") }
/// What Windows says when someone locks the computer. Only told to Aphelion.
pub fn dark() { unsafe { let _ = PostMessageW(Some(super::hub()), WM_WTSSESSION_CHANGE, WPARAM(WTS_SESSION_LOCK as usize), LPARAM(0)); } }
/// Windows are really in front in these tests.
pub fn front(_w: &Win, _on: bool) {}
