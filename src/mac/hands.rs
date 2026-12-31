//! Test builds only: what `drive` needs from the Mac.
use super::draw::rect;
use crate::win::Win;
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{AllocAnyThread, MainThreadMarker, Message};
use objc2_app_kit::*;
use objc2_foundation::*;
use objc2_web_kit::WKWebView;
use std::cell::Cell;
use std::rc::Rc;

pub fn quit() { NSApplication::sharedApplication(MainThreadMarker::new().unwrap()).terminate(None) }
pub fn id(w: &Win) -> String { format!("{} key {}", w.shell.window.windowNumber(), w.shell.window.isKeyWindow()) }
pub fn size(w: &Win, x: f64, y: f64) { w.shell.window.setContentSize(NSSize::new(x, y)) }
pub fn write_find(w: &Win, t: &str) { w.shell.find.setStringValue(&NSString::from_str(t)) }
pub fn write(w: &Win, t: &str) { w.shell.address.setStringValue(&NSString::from_str(t)); w.typed() }
/// One letter after the other, as the keyboard does it. "<" takes one away.
pub fn letters(w: &Win, t: &str) {
    let Some(e) = w.shell.address.currentEditor().and_then(|e| e.downcast::<NSTextView>().ok()) else { return println!("WRONG: not in the address") };
    for c in t.chars() { if c == '<' { unsafe { e.deleteBackward(None) } } else { unsafe { e.insertText_replacementRange(&NSString::from_str(&c.to_string()), NSRange::new(objc2_foundation::NSNotFound as usize, 0)) } } }
}
/// What the address says, with what is selected in brackets.
pub fn field(w: &Win) -> String {
    let (t, at) = (w.shell.address().encode_utf16().collect::<Vec<_>>(), w.shell.address.currentEditor().map(|e| e.selectedRange()).unwrap_or_default());
    let of = |a: usize, b: usize| String::from_utf16_lossy(&t[a.min(t.len())..b.min(t.len())]);
    format!("{}[{}]{}", of(0, at.location), of(at.location, at.location + at.length), of(at.location + at.length, t.len()))
}
/// Its first letter is where the field begins, and not scrolled out of it.
pub fn begins(w: &Win) -> bool { w.shell.address.currentEditor().is_some_and(|e| e.visibleRect().origin.x < 1.0) }
pub fn hardened() -> String { let p = unsafe { objc2_web_kit::WKPreferences::new(MainThreadMarker::new().unwrap()) }; super::tor::harden(&p).to_string() }
pub fn rules() -> usize { crate::app::with(|a| a.plat.rules.borrow().len()) }
/// "ctrl+o" is ⌘O here. Only the keys that a test needs so far.
pub fn press(keys: &str) {
    let app = NSApplication::sharedApplication(MainThreadMarker::new().unwrap());
    let (mut flags, mut key, mut again) = (NSEventModifierFlags::empty(), None, false);
    // again+ctrl+m: held down until it comes a second time. sign and dead: the keys beside L and Backspace, ö and ´ on a Swedish keyboard.
    for k in keys.split('+') { match k { "again" => again = true, "p" => key = Some((35, "p")), "sign" => key = Some((41, "ö")), "dead" => key = Some((24, "´")), "ctrl" => flags |= NSEventModifierFlags::Command, "shift" => flags |= NSEventModifierFlags::Shift, "alt" => flags |= NSEventModifierFlags::Option, "esc" => key = Some((53, "\u{1b}")), "down" => key = Some((125, "\u{f701}")), "enter" => key = Some((36, "\r")), "o" => key = Some((31, "o")), "w" => key = Some((13, "w")), "t" => key = Some((17, "t")), "k" => key = Some((40, "k")), "m" => key = Some((46, "m")), "n" => key = Some((45, "n")), "c" => key = Some((8, "c")), "f7" => key = Some((98, "\u{f70a}")), "f12" => key = Some((111, "\u{f70f}")), _ => return println!("press: {k} only on Windows") } }
    let (Some((code, c)), Some(at)) = (key, app.keyWindow().or_else(|| super::key_win().filter(|_| super::unseen()).map(|w| w.shell.window.clone()))) else { return println!("press: nothing to press it in") };
    for (kind, more) in [(NSEventType::KeyDown, false), (NSEventType::KeyDown, true), (NSEventType::KeyUp, false)].into_iter().filter(|k| again || !k.1) {
        let e = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(kind, NSPoint::ZERO, flags, NSProcessInfo::processInfo().systemUptime(), at.windowNumber(), None, &NSString::from_str(c), &NSString::from_str(c), more, code);
        if let Some(e) = e { app.postEvent_atStart(&e, false) }
    }
}
/// A click with Shift held down.
pub fn shift_tap(w: &Win, x: f64, y: f64) { for k in [NSEventType::LeftMouseDown, NSEventType::LeftMouseUp] { post_with(w, k, (x, y), NSEventModifierFlags::Shift) } }
pub fn tap(w: &Win, x: f64, y: f64) { post(w, NSEventType::LeftMouseDown, (x, y)); post(w, NSEventType::LeftMouseUp, (x, y)) }

pub fn film(w: &Rc<Win>, name: String, left: u32, n: u32) {
    if left == 0 { return println!("film {name} {n}") }
    let v = &w.shell.bar;
    let rep = v.bitmapImageRepForCachingDisplayInRect(v.bounds()).unwrap();
    v.cacheDisplayInRect_toBitmapImageRep(v.bounds(), &rep);
    let none = NSDictionary::<NSString, AnyObject>::new();
    unsafe { rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &none) }.unwrap().writeToFile_atomically(&NSString::from_str(&format!("{name}-{n:02}.png")), true);
    let w = w.clone();
    super::later(0.03, move || film(&w, name, left - 1, n + 1));
}
/// What the window server shows of this window, right now and in the moments after: `left` pictures, as small as they can be and still tell a page from an empty one.
pub fn seen(w: &Rc<Win>, name: String, left: u32, since: std::time::Instant) {
    type Take = unsafe extern "C" fn(NSRect, u32, u32, u32) -> *mut objc2_core_graphics::CGImage;
    unsafe extern "C" { fn dlsym(from: *mut std::ffi::c_void, name: *const std::ffi::c_char) -> *mut std::ffi::c_void; }
    let f = unsafe { dlsym(-2isize as *mut _, c"CGWindowListCreateImage".as_ptr()) };
    if f.is_null() { return println!("seen: this macOS has no pictures of windows") }
    let take: Take = unsafe { std::mem::transmute(f) };
    // Only this window, without its shadow, one point to a pixel.
    let nowhere = NSRect::new(NSPoint::new(f64::INFINITY, f64::INFINITY), NSSize::new(0.0, 0.0));
    let at = since.elapsed().as_millis();
    let Some(img) = std::ptr::NonNull::new(unsafe { take(nowhere, 8, w.shell.window.windowNumber() as u32, 1 | 16) }) else { return println!("seen: no picture") };
    let rep = NSBitmapImageRep::initWithCGImage(NSBitmapImageRep::alloc(), unsafe { img.as_ref() });
    let none = NSDictionary::<NSString, AnyObject>::new();
    unsafe { rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &none) }.unwrap().writeToFile_atomically(&NSString::from_str(&format!("{name}-{at:04}.png")), true);
    println!("seen {name} at {at} ms, {} x {}", rep.pixelsWide(), rep.pixelsHigh());
    if left > 1 { let w = w.clone(); super::later(0.012, move || seen(&w, name, left - 1, since)) }
}
/// Aphelion photographs its own window: the parts it draws, then each visible page on top.
pub fn shot(w: &Rc<Win>, path: String) {
    let root = w.shell.window.contentView().unwrap();
    let img = NSImage::initWithSize(NSImage::alloc(), root.bounds().size);
    let picture = |v: &NSView| { let rep = v.bitmapImageRepForCachingDisplayInRect(v.bounds()).unwrap(); v.cacheDisplayInRect_toBitmapImageRep(v.bounds(), &rep); rep };
    let paste = |img: &NSImage, rep: &NSBitmapImageRep, at: NSRect| {
        #[allow(deprecated)]
        img.lockFocus();
        let r = NSImage::initWithSize(NSImage::alloc(), at.size);
        r.addRepresentation(rep);
        r.drawInRect(at);
        #[allow(deprecated)]
        img.unlockFocus();
    };
    // Aphelion's own black under everything, so no corner stays see-through.
    #[allow(deprecated)]
    img.lockFocus();
    super::draw::color(crate::ui::NIGHT).setFill();
    NSBezierPath::fillRect(root.bounds());
    #[allow(deprecated)]
    img.unlockFocus();
    paste(&img, &picture(&w.shell.stage), w.shell.stage.frame());
    paste(&img, &picture(&w.shell.bar), w.shell.bar.frame());
    let views: Vec<Retained<WKWebView>> = if w.locked.get() { vec![] } else { w.tabs.borrow().iter().flat_map(|t| [t.view.borrow().clone(), t.dev.borrow().clone()]).flatten().chain(w.chat.borrow().clone()).map(|v| v.web).filter(|v| unsafe { v.superview() }.is_some()).collect() };
    let over: Vec<_> = w.shell.panels().into_iter().filter(|v| !v.isHidden() && unsafe { v.superview() }.is_some()).map(|v| {
        let f = v.convertRect_toView(v.bounds(), None);
        (picture(&v), f)
    }).collect();
    let left = Rc::new(Cell::new(views.len()));
    let finish = Rc::new(move |img: &NSImage| {
        for (rep, at) in &over {
            #[allow(deprecated)]
            img.lockFocus();
            NSGraphicsContext::saveGraphicsState_class();
            let edge = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(*at, crate::ui::SHEET, crate::ui::SHEET);
            let shade = NSShadow::new();
            shade.setShadowBlurRadius(28.0);
            shade.setShadowOffset(NSSize::new(0.0, -10.0));
            shade.setShadowColor(Some(&super::draw::color((0.0, 0.0, 0.0, 0.45))));
            // Not under what is as large as the window or as thin as a divider: those have nothing behind them.
            if at.size.width < img.size().width - 2.0 && at.size.width > 30.0 && at.size.height > 30.0 {
                shade.set();
                super::draw::color((0.1, 0.11, 0.135, 1.0)).setFill();
                edge.fill();
            }
            NSShadow::new().set();
            edge.addClip();
            let r = NSImage::initWithSize(NSImage::alloc(), at.size);
            r.addRepresentation(rep);
            r.drawInRect(*at);
            NSGraphicsContext::restoreGraphicsState_class();
            #[allow(deprecated)]
            img.unlockFocus();
        }
        let rep = NSBitmapImageRep::initWithData(NSBitmapImageRep::alloc(), &img.TIFFRepresentation().unwrap()).unwrap();
        let none = NSDictionary::<NSString, AnyObject>::new();
        unsafe { rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &none) }.unwrap().writeToFile_atomically(&NSString::from_str(&path), true);
        println!("shot {path}");
    });
    if views.is_empty() { return finish(&img) }
    for v in views {
        let f = v.convertRect_toView(v.bounds(), None);
        let (img, left, finish) = (img.clone(), left.clone(), finish.clone());
        let done = RcBlock::new(move |s: *mut NSImage, _: *mut NSError| {
            if let Some(s) = unsafe { s.as_ref() } {
                #[allow(deprecated)]
                img.lockFocus();
                NSGraphicsContext::saveGraphicsState_class();
                NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(f, crate::ui::ROUND, crate::ui::ROUND).addClip();
                s.drawInRect_fromRect_operation_fraction(f, rect(0.0, 0.0, s.size().width, s.size().height), NSCompositingOperation::SourceOver, 1.0);
                NSGraphicsContext::restoreGraphicsState_class();
                #[allow(deprecated)]
                img.unlockFocus();
            }
            left.set(left.get() - 1);
            if left.get() == 0 { finish(&img) }
        });
        unsafe { v.takeSnapshotWithConfiguration_completionHandler(None, &done) };
    }
}

pub fn mouse(w: &Win, at: &[(f64, f64)]) {
    let app = NSApplication::sharedApplication(MainThreadMarker::new().unwrap());
    let window = &w.shell.window;
    let h = window.frame().size.height;
    let send = |kind, p: (f64, f64), n| {
        let e = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(kind, NSPoint::new(p.0, h - p.1), NSEventModifierFlags::empty(), NSProcessInfo::processInfo().systemUptime(), window.windowNumber(), None, n, 1, 1.0).unwrap();
        let web = window.contentView().and_then(|r| r.hitTest(e.locationInWindow())).filter(|v| v.downcast_ref::<WKWebView>().is_some() && !window.isKeyWindow());
        match web {
            Some(v) if kind == NSEventType::LeftMouseDown => v.mouseDown(&e),
            Some(v) if kind == NSEventType::LeftMouseUp => v.mouseUp(&e),
            _ => app.postEvent_atStart(&e, false),
        }
    };
    send(NSEventType::LeftMouseDown, at[0], 1);
    for p in &at[1..] { send(NSEventType::LeftMouseDragged, *p, 1) }
    send(NSEventType::LeftMouseUp, *at.last().unwrap(), 1);
}
/// Straight into the event queue, so the app handles it exactly like a real click.
fn post(w: &Win, kind: NSEventType, p: (f64, f64)) { post_with(w, kind, p, NSEventModifierFlags::empty()) }
fn post_with(w: &Win, kind: NSEventType, p: (f64, f64), flags: NSEventModifierFlags) {
    let e = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(kind, NSPoint::new(p.0, w.shell.window.frame().size.height - p.1), flags, NSProcessInfo::processInfo().systemUptime(), w.shell.window.windowNumber(), None, 1, 1, 1.0).unwrap();
    NSApplication::sharedApplication(MainThreadMarker::new().unwrap()).postEvent_atStart(&e, false);
}
/// Two fingers that go `dx` points to the side in `n` steps, and are lifted.
pub fn swipe(w: &Rc<Win>, dx: f64, n: usize) {
    use objc2_core_graphics::{CGEvent, CGEventField, CGScrollEventUnit};
    let (web, f) = (w.web().unwrap().web, w.shell.window.frame());
    let step = (dx / n as f64).round() as i32;
    // They rest there for a moment before they are lifted.
    let rest = n + 24;
    for i in 0..=rest {
        let (web, window) = (web.clone(), w.shell.window.clone());
        super::later(0.016 * i as f64, move || {
            let e = CGEvent::new_scroll_wheel_event2(None, CGScrollEventUnit::Pixel, 2, 0, if i >= n { 0 } else { step }, 0).unwrap();
            let set = |k: u32, v: i64| CGEvent::set_integer_value_field(Some(&e), CGEventField(k), v);
            // Smooth, and its phase: begins, goes on, ends.
            set(88, 1);
            set(99, if i == 0 { 1 } else if i == rest { 4 } else { 2 });
            for k in [91, 92] { set(k, window.windowNumber() as i64) }
            let high = NSScreen::mainScreen(MainThreadMarker::new().unwrap()).unwrap().frame().size.height;
            CGEvent::set_location(Some(&e), NSPoint::new(f.origin.x + f.size.width / 2.0, high - f.origin.y - f.size.height / 2.0));
            CGEvent::set_timestamp(Some(&e), (NSProcessInfo::processInfo().systemUptime() * 1e9) as u64);
            let e = NSEvent::eventWithCGEvent(&e).unwrap();
            if i < 3 { web.scrollWheel(&e) }
            NSApplication::sharedApplication(MainThreadMarker::new().unwrap()).postEvent_atStart(&e, false);
        });
    }
}
/// Straight to the page, so it also works while another window is in front.
pub fn right(w: &Win, x: f64, y: f64) {
    let e = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(NSEventType::RightMouseDown, NSPoint::new(x, w.shell.window.frame().size.height - y), NSEventModifierFlags::empty(), NSProcessInfo::processInfo().systemUptime(), w.shell.window.windowNumber(), None, 1, 1, 1.0).unwrap();
    if let Some(v) = w.shell.window.contentView().and_then(|r| r.hitTest(e.locationInWindow())) { v.rightMouseDown(&e) }
}
pub fn key(w: &Win, code: u16, chars: &str) {
    let c = NSString::from_str(if code == 53 { "\u{1b}" } else if code == 36 { "\r" } else { chars });
    let e = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(NSEventType::KeyDown, NSPoint::ZERO, NSEventModifierFlags::empty(), NSProcessInfo::processInfo().systemUptime(), w.shell.window.windowNumber(), None, &c, &c, false, code);
    let _ = c.retain();
    NSApplication::sharedApplication(MainThreadMarker::new().unwrap()).postEvent_atStart(&e.unwrap(), false);
}

fn list(m: &NSMenu, deep: usize) {
    m.update();
    for i in m.itemArray().iter() {
        if i.isSeparatorItem() || i.isHidden() { continue }
        let k = i.keyEquivalentModifierMask();
        let key = i.keyEquivalent().to_string();
        let signs: String = [(NSEventModifierFlags::Control, "⌃"), (NSEventModifierFlags::Option, "⌥"), (NSEventModifierFlags::Shift, "⇧"), (NSEventModifierFlags::Command, "⌘")].iter().filter(|(f, _)| k.contains(*f)).map(|x| x.1).collect();
        println!("{}{}{}{}", "  ".repeat(deep), i.title(), if key.is_empty() { String::new() } else { format!("  {signs}{key}") }, if i.isAlternate() { "  (other)" } else if i.isEnabled() || i.hasSubmenu() { "" } else { "  (off)" });
        if let Some(s) = i.submenu() { list(&s, deep + 1) }
    }
}
/// The menu bar and the menu in the Dock, as they are right now.
pub fn menus() {
    let app = NSApplication::sharedApplication(MainThreadMarker::new().unwrap());
    if let Some(m) = app.mainMenu() { list(&m, 0) }
    println!("Dock");
    if let Some(d) = dock() { list(&d, 1) }
}
fn dock() -> Option<Retained<NSMenu>> {
    let app = NSApplication::sharedApplication(MainThreadMarker::new().unwrap());
    let d = app.delegate()?;
    unsafe { objc2::msg_send![&*d, applicationDockMenu: &*app] }
}
/// Chooses something from the menu bar or the Dock, the way a click does.
pub fn menu(title: &str) {
    fn find(m: &NSMenu, t: &str) -> bool {
        m.update();
        for (n, i) in m.itemArray().iter().enumerate() {
            if i.title().to_string() == t && !i.hasSubmenu() { m.performActionForItemAtIndex(n as isize); return true }
            if i.submenu().is_some_and(|s| find(&s, t)) { return true }
        }
        false
    }
    let found = match title.strip_prefix("Dock ") { Some(t) => dock().is_some_and(|d| find(&d, t)), None => NSApplication::sharedApplication(MainThreadMarker::new().unwrap()).mainMenu().is_some_and(|m| find(&m, title)) };
    println!("menu {title}: {}", if found { "chosen" } else { "NOT THERE" });
}
/// The question in front: prints it and presses the button with this name. "stop X" ticks its box first.
pub fn panel(press: &str) {
    let app = NSApplication::sharedApplication(MainThreadMarker::new().unwrap());
    let Some(w) = app.modalWindow() else { return println!("panel none") };
    fn all(v: &NSView, into: &mut Vec<Retained<NSView>>) { for s in v.subviews().iter() { all(&s, into); into.push(s); } }
    let (mut views, mut said, mut buttons) = (vec![], vec![], vec![]);
    if let Some(v) = w.contentView() { all(&v, &mut views) }
    for v in views {
        if v.isHiddenOrHasHiddenAncestor() { continue }
        if let Some(b) = v.downcast_ref::<NSButton>() { buttons.push(b.retain()) } else if let Some(t) = v.downcast_ref::<NSTextField>() { said.push(t.stringValue().to_string()) }
    }
    println!("panel {said:?} {:?}", buttons.iter().map(|b| b.title().to_string()).collect::<Vec<_>>());
    let (stop, name) = press.strip_prefix("stop ").map_or((false, press), |n| (true, n));
    if stop { if let Some(b) = buttons.iter().find(|b| b.title().to_string().starts_with("Don’t let")) { unsafe { b.performClick(None) } } }
    if let Some(b) = buttons.iter().find(|b| b.title().to_string() == name) { unsafe { b.performClick(None) } }
}
/// What macOS tells every app when the screen goes dark. Only told to this one.
pub fn dark() { unsafe { NSWorkspace::sharedWorkspace().notificationCenter().postNotificationName_object(NSWorkspaceScreensDidSleepNotification, None) } }
/// macOS says that a window came to the front, or went. Test windows often stay behind yours.
pub fn front(w: &Win, on: bool) { unsafe { NSNotificationCenter::defaultCenter().postNotificationName_object(if on { NSWindowDidBecomeKeyNotification } else { NSWindowDidResignKeyNotification }, Some(&w.shell.window)) } }
/// Draws the bar right away, whatever the system would like.
pub fn now(w: &Win) { let b = &w.shell.bar; if let Some(r) = b.bitmapImageRepForCachingDisplayInRect(b.bounds()) { b.cacheDisplayInRect_toBitmapImageRep(b.bounds(), &r) } }
