//! Test builds only: what `drive` needs from Windows. Everything goes through real input and the real screen.
use super::later;
use crate::win::Win;
use std::rc::Rc;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Controls::{EM_GETSEL, EM_POSFROMCHAR};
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
/// One letter after the other, as the keyboard does it. "<" takes one away.
pub fn letters(w: &Win, t: &str) { for c in t.encode_utf16() { unsafe { SendMessageW(w.shell.edit, WM_CHAR, Some(WPARAM(if c == b'<' as u16 { 8 } else { c as usize })), Some(LPARAM(1))); } } }
/// What the address says, with what is selected in brackets.
pub fn field(w: &Win) -> String {
    let t: Vec<u16> = w.shell.address().encode_utf16().collect();
    let (mut a, mut b) = (0u32, 0u32);
    unsafe { SendMessageW(w.shell.edit, EM_GETSEL, Some(WPARAM(&mut a as *mut _ as usize)), Some(LPARAM(&mut b as *mut _ as isize))); }
    let of = |a: usize, b: usize| String::from_utf16_lossy(&t[a.min(t.len())..b.min(t.len())]);
    format!("{}[{}]{}", of(0, a as usize), of(a as usize, b as usize), of(b as usize, t.len()))
}
/// Its first letter is where the field begins, and not scrolled out of it.
pub fn begins(w: &Win) -> bool { unsafe { SendMessageW(w.shell.edit, EM_POSFROMCHAR, Some(WPARAM(0)), None) }.0 as i16 >= 0 }
pub fn hardened() -> String { "-".into() }
pub fn rules() -> usize { super::engine(|_| 1).unwrap_or(0) }

/// A photo of the window as it is on screen, with everything floating over it.
/// Asks the bar for its picture instead of the screen, so it also works where nobody can see it.
pub fn film(w: &Rc<Win>, name: String, left: u32, n: u32) {
    if left == 0 { return println!("film {name} {n}") }
    unsafe {
        let mut r = RECT::default();
        let _ = GetClientRect(w.shell.bar, &mut r);
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(Some(screen));
        let bmp = CreateCompatibleBitmap(screen, r.right, r.bottom);
        let old = SelectObject(dc, bmp.into());
        let _ = windows::Win32::Storage::Xps::PrintWindow(w.shell.bar, dc, windows::Win32::Storage::Xps::PRINT_WINDOW_FLAGS(1));
        SelectObject(dc, old);
        let _ = save(bmp, r.right as u32, r.bottom as u32, &format!("{name}-{n:03}.png"));
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(dc);
        ReleaseDC(None, screen);
    }
    let w = w.clone();
    super::frame(1.0 / 60.0, move || film(&w, name, left - 1, n + 1));
}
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
/// The same without the screen: the bar, the page and every open panel, each in its own file. sheet.py puts them together.
pub fn parts(w: &Rc<Win>, name: String) {
    film(w, format!("{name}-bar"), 1, 0);
    println!("island {:?}", w.motion.island());
    w.shell.panels(|i, at, c| unsafe {
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(Some(screen));
        let (cw, ch) = c.size();
        let bmp = CreateCompatibleBitmap(screen, cw, ch);
        let old = SelectObject(dc, bmp.into());
        c.copy_to(dc);
        SelectObject(dc, old);
        println!("part {name}-panel{i}.png {:.0} {:.0} {:?}", at.x, at.y, save(bmp, cw as u32, ch as u32, &format!("{name}-panel{i}.png")));
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(dc);
        ReleaseDC(None, screen);
    });
    let Some(v) = w.current().and_then(|t| t.view.borrow().clone()) else { return };
    let at = v.spot().unwrap_or_default();
    v.with_web(move |web| unsafe {
        let Ok(s) = windows::Win32::UI::Shell::SHCreateStreamOnFileEx(&HSTRING::from(format!("{name}-page.png")), (STGM_CREATE | STGM_WRITE).0, 0, true, None) else { return };
        let _ = web.CapturePreview(webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG, &s.clone(), &webview2_com::CapturePreviewCompletedHandler::create(Box::new(move |r| {
            let _ = s.Commit(STGC_DEFAULT);
            println!("part {name}-page.png {:.0} {:.0} {r:?}", at.x, at.y);
            Ok(())
        })));
    });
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
/// A click with Shift held down.
pub fn shift_tap(w: &Rc<Win>, x: f64, y: f64) {
    let shift = |up| unsafe { SendInput(&[stroke(VK_SHIFT, up)], size_of::<INPUT>() as i32); };
    shift(false);
    tap(w, x, y);
    later(0.3, move || shift(true));
}
fn stroke(k: VIRTUAL_KEY, up: bool) -> INPUT { INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: k, dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, ..Default::default() } } } }
fn send(k: &[VIRTUAL_KEY]) { let all: Vec<INPUT> = k.iter().map(|k| stroke(*k, false)).chain(k.iter().rev().map(|k| stroke(*k, true))).collect(); unsafe { SendInput(&all, size_of::<INPUT>() as i32); } }
/// Takes the Mac's key numbers for Esc and Return.
pub fn key(_w: &Win, code: u16, chars: &str) {
    match code { 53 => send(&[VK_ESCAPE]), 36 => send(&[VK_RETURN]), 125 => send(&[VK_DOWN]), _ => for c in chars.chars() { send(&[VIRTUAL_KEY(unsafe { VkKeyScanW(c as u16) } as u16 & 0xff)]) } }
}
/// "ctrl+shift+i"
pub fn press(keys: &str) {
    // again+ctrl+m: held down until it comes a second time.
    let (again, keys) = keys.strip_prefix("again+").map_or((false, keys), |k| (true, k));
    let mut all = keys.split('+').map(|k| match k {
        "ctrl" => VK_CONTROL, "shift" => VK_SHIFT, "alt" => VK_MENU, "tab" => VK_TAB, "left" => VK_LEFT, "right" => VK_RIGHT, "up" => VK_UP, "down" => VK_DOWN, "esc" => VK_ESCAPE, "enter" => VK_RETURN, "back" => VK_BACK, "plus" => VK_OEM_PLUS, "comma" => VK_OEM_COMMA,
        k if k.len() > 1 && k.starts_with('f') => VIRTUAL_KEY(VK_F1.0 + k[1..].parse::<u16>().unwrap() - 1),
        k => VIRTUAL_KEY(k.to_ascii_uppercase().as_bytes()[0] as u16),
    }).collect::<Vec<_>>();
    if again { all.extend(all.last().copied()) }
    send(&all);
}
/// What the open menu says, and a real click on one of its lines.
pub fn menus() { println!("open {}", super::menu::told()) }
pub fn menu(title: &str) {
    let Some(p) = super::menu::spot(title) else { return println!("WRONG: no line {title} in {}", super::menu::told()) };
    unsafe { let _ = SetCursorPos(p.x, p.y); }
    later(0.10, || button(MOUSEEVENTF_LEFTDOWN));
    later(0.15, || button(MOUSEEVENTF_LEFTUP));
}
pub fn panel(_press: &str) { println!("panel: only on the Mac") }
/// What Windows says when someone locks the computer. Only told to Aphelion.
pub fn dark() { unsafe { let _ = PostMessageW(Some(super::hub()), WM_WTSSESSION_CHANGE, WPARAM(WTS_SESSION_LOCK as usize), LPARAM(0)); } }
/// Windows are really in front in these tests.
pub fn front(_w: &Win, _on: bool) {}
/// Draws the bar right away.
pub fn now(w: &Win) { w.shell.draw_now() }

// ── where it stands still ──

/// When the window started with the message it is busy with. 0: with none.
pub static BUSY: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub fn clock() -> u64 { unsafe { windows::Win32::System::SystemInformation::GetTickCount64() } }
/// The registers of a thread have to lie on a round address.
#[repr(align(16))]
struct Regs(windows::Win32::System::Diagnostics::Debug::CONTEXT);
/// Where a thread is, from the inside out. Nothing in here may ask for memory: the thread that stands still could have that lock.
unsafe fn steps(id: u32, out: &mut [u64; 40]) -> usize {
    use windows::Win32::System::Diagnostics::Debug::*;
    use windows::Win32::System::Threading::*;
    unsafe {
        let Ok(t) = OpenThread(THREAD_SUSPEND_RESUME | THREAD_GET_CONTEXT | THREAD_QUERY_INFORMATION, false, id) else { return 0 };
        let (mut c, mut n) = (Regs(CONTEXT { ContextFlags: CONTEXT_FULL_AMD64, ..Default::default() }), 0);
        if SuspendThread(t) != u32::MAX {
            if GetThreadContext(t, &mut c.0).is_ok() {
                while n < out.len() && c.0.Rip != 0 {
                    out[n] = c.0.Rip;
                    n += 1;
                    let mut base = 0;
                    let f = RtlLookupFunctionEntry(c.0.Rip, &mut base, None);
                    if f.is_null() {
                        // It called nothing, so the way back lies on top.
                        if c.0.Rsp == 0 { break }
                        c.0.Rip = *(c.0.Rsp as *const u64);
                        c.0.Rsp += 8;
                    } else {
                        let (mut data, mut frame) = (std::ptr::null_mut(), 0);
                        let _ = RtlVirtualUnwind(UNW_FLAG_NHANDLER, base, c.0.Rip, f, &mut c.0, &mut data, &mut frame, None);
                    }
                }
            }
            ResumeThread(t);
        }
        let _ = CloseHandle(t);
        n
    }
}
fn called(at: u64) -> String {
    use windows::Win32::System::Diagnostics::Debug::*;
    use windows::Win32::System::{LibraryLoader::*, Threading::GetCurrentProcess};
    unsafe {
        let mut m = Default::default();
        let from = GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, windows::core::PCWSTR(at as _), &mut m).map(|_| { let mut b = [0u16; 260]; let n = GetModuleFileNameW(Some(m), &mut b) as usize; String::from_utf16_lossy(&b[..n]).rsplit(['\\', '/']).next().unwrap_or_default().split('.').next().unwrap_or_default().to_lowercase() }).unwrap_or_default();
        #[repr(C)]
        struct Name { s: SYMBOL_INFO, more: [u8; 200] }
        let mut n = Name { s: SYMBOL_INFO { SizeOfStruct: size_of::<SYMBOL_INFO>() as u32, MaxNameLen: 200, ..Default::default() }, more: [0; 200] };
        let mut off = 0;
        if from != "aphelion" && SymFromAddr(GetCurrentProcess(), at, Some(&mut off), &mut n.s).is_ok() {
            let name = std::slice::from_raw_parts(n.s.Name.as_ptr() as *const u8, n.s.NameLen.min(199) as usize);
            return format!("{from}!{}+{off:x}", String::from_utf8_lossy(name));
        }
        format!("{from}+{:x}", at - m.0 as u64)
    }
}
pub fn watch() {
    use windows::Wdk::System::SystemInformation::{NtQuerySystemInformation, SystemProcessInformation};
    use windows::Win32::System::Diagnostics::Debug::*;
    use windows::Win32::System::Threading::*;
    use windows::Win32::System::WindowsProgramming::{SYSTEM_PROCESS_INFORMATION, SYSTEM_THREAD_INFORMATION};
    let main = unsafe { GetCurrentThreadId() };
    std::thread::spawn(move || unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
        SymSetOptions(SYMOPT_UNDNAME | SYMOPT_DEFERRED_LOADS);
        let _ = SymInitialize(GetCurrentProcess(), None, true);
        let (mut told, mut times) = ((0, 0), 0);
        // Room for everyone, before somebody has the lock for memory.
        let mut room = vec![0u64; 1 << 18];
        loop {
            std::thread::sleep(std::time::Duration::from_millis(20));
            let since = BUSY.load(std::sync::atomic::Ordering::Relaxed);
            if since == 0 || times > 11 { continue }
            // After a quarter of a second, and then every second again.
            let part = (clock() - since + 750) / 1000;
            if part == 0 || told == (since, part) { continue }
            (told, times) = ((since, part), times + 1);
            let mut at = [0; 40];
            let n = steps(main, &mut at);
            let seen = clock() - since;
            let _ = SymRefreshModuleList(GetCurrentProcess());
            println!("standing still for {seen} ms: {}", at[..n].iter().map(|a| called(*a)).collect::<Vec<_>>().join(" < "));
            // How everyone is, without touching them: one that can't get a turn can't be stopped either.
            if NtQuerySystemInformation(SystemProcessInformation, room.as_mut_ptr().cast(), (room.len() * 8) as u32, &mut 0).is_err() { continue }
            let mut p = room.as_ptr() as *const u8;
            loop {
                let one = std::ptr::read_unaligned(p as *const SYSTEM_PROCESS_INFORMATION);
                let own = one.UniqueProcessId.0 as usize as u32 == GetCurrentProcessId();
                let all: Vec<SYSTEM_THREAD_INFORMATION> = (0..one.NumberOfThreads as usize).map(|i| std::ptr::read_unaligned((p as *const SYSTEM_THREAD_INFORMATION).byte_add(size_of::<SYSTEM_PROCESS_INFORMATION>() + i * size_of::<SYSTEM_THREAD_INFORMATION>()))).collect();
                let name = if one.ImageName.Buffer.is_null() { "idle".into() } else { String::from_utf16_lossy(std::slice::from_raw_parts(one.ImageName.Buffer.0, one.ImageName.Length as usize / 2)) };
                // 1: wants a turn and has none, 2: has one, 5: waits for something, and for what.
                let mut turns: Vec<String> = all.iter().filter(|t| t.ThreadState != 5 && name != "idle").map(|t| format!("{}{}", ["new ", "WANTS ", "has ", "next ", "ended ", "waits ", "moves ", "WANTS "][t.ThreadState.min(7) as usize], t.Priority)).collect();
                turns.sort();
                if !turns.is_empty() { println!("  {name} {}: {}", one.UniqueProcessId.0 as usize, turns.join(", ")) }
                if own {
                    for t in &all {
                        let id = t.ClientId.UniqueThread.0 as usize as u32;
                        if id == main { println!("  the window: state {}, waits for {}, turn {}", t.ThreadState, t.WaitReason, t.Priority) }
                        else if t.ThreadState != 5 && id != GetCurrentThreadId() { println!("  thread {id}: state {}, turn {} of {}, began at {}", t.ThreadState, t.Priority, t.BasePriority, called(t.StartAddress as u64)) }
                    }
                }
                if one.NextEntryOffset == 0 { break }
                p = p.byte_add(one.NextEntryOffset as usize);
            }
        }
    });
}
