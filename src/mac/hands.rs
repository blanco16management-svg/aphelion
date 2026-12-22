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
pub fn hardened() -> String { let p = unsafe { objc2_web_kit::WKPreferences::new(MainThreadMarker::new().unwrap()) }; super::tor::harden(&p).to_string() }
pub fn rules() -> usize { crate::app::with(|a| a.plat.rules.borrow().len()) }
pub fn press(_keys: &str) { println!("press: only on Windows") }
pub fn tap(w: &Win, x: f64, y: f64) { post(w, NSEventType::LeftMouseDown, (x, y)); post(w, NSEventType::LeftMouseUp, (x, y)) }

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
    let views: Vec<Retained<WKWebView>> = if w.locked.get() { vec![] } else { w.tabs.borrow().iter().flat_map(|t| [t.view.borrow().clone(), t.dev.borrow().clone()]).flatten().map(|v| v.web).filter(|v| unsafe { v.superview() }.is_some()).collect() };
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
fn post(w: &Win, kind: NSEventType, p: (f64, f64)) {
    let e = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(kind, NSPoint::new(p.0, w.shell.window.frame().size.height - p.1), NSEventModifierFlags::empty(), NSProcessInfo::processInfo().systemUptime(), w.shell.window.windowNumber(), None, 1, 1, 1.0).unwrap();
    NSApplication::sharedApplication(MainThreadMarker::new().unwrap()).postEvent_atStart(&e, false);
}
pub fn key(w: &Win, code: u16, chars: &str) {
    let c = NSString::from_str(if code == 53 { "\u{1b}" } else if code == 36 { "\r" } else { chars });
    let e = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(NSEventType::KeyDown, NSPoint::ZERO, NSEventModifierFlags::empty(), NSProcessInfo::processInfo().systemUptime(), w.shell.window.windowNumber(), None, &c, &c, false, code);
    let _ = c.retain();
    NSApplication::sharedApplication(MainThreadMarker::new().unwrap()).postEvent_atStart(&e.unwrap(), false);
}
