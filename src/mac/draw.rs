//! The Mac's brush for `ui`.
use crate::ui::{self, Align, C, Op, Paint, R, Weight};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::AllocAnyThread;
use objc2_app_kit::*;
use objc2_core_foundation::CFData;
use objc2_core_graphics::*;
use objc2_core_text::CTFontManagerCreateFontDescriptorFromData;
use objc2_foundation::*;
use std::cell::RefCell;
use std::collections::HashMap;

pub fn rect(x: f64, y: f64, w: f64, h: f64) -> NSRect { NSRect::new(NSPoint::new(x, y), NSSize::new(w.max(0.0), h.max(0.0))) }
pub fn ns(r: R) -> NSRect { rect(r.x, r.y, r.w, r.h) }
pub fn color(c: C) -> Retained<NSColor> { NSColor::colorWithSRGBRed_green_blue_alpha(c.0, c.1, c.2, c.3) }

#[derive(Clone)]
pub struct Icon(pub Retained<NSImage>, bool);
impl Icon {
    pub fn new(data: &[u8]) -> Option<Icon> {
        let data = NSData::with_bytes(data);
        let img = NSImage::initWithData(NSImage::alloc(), &data).filter(|i| i.isValid() && i.size().width > 0.0)?;
        let dark = NSBitmapImageRep::imageRepWithData(&data).is_some_and(|b| {
            let (w, h) = (b.pixelsWide(), b.pixelsHigh());
            ui::is_dark((0..144).filter_map(|i| b.colorAtX_y(w * (2 * (i % 12) + 1) / 24, h * (2 * (i / 12) + 1) / 24)?.colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())).map(|c| [c.redComponent(), c.greenComponent(), c.blueComponent(), c.alphaComponent()]))
        });
        Some(Icon(img, dark))
    }
    pub fn dark(&self) -> bool { self.1 }
}

/// Aphelion's own font. The system's if it can't be read.
pub fn font(size: f64, w: Weight) -> Retained<NSFont> {
    type Key = (u32, u32);
    thread_local! {
        static BASE: Option<Retained<NSFontDescriptor>> = unsafe {
            CTFontManagerCreateFontDescriptorFromData(&CFData::from_static_bytes(ui::FONT)).map(|d| Retained::cast_unchecked(Retained::from(d)))
        };
        static MADE: RefCell<HashMap<Key, Retained<NSFont>>> = RefCell::default();
    }
    let key = ((size * 10.0) as u32, w.number() as u32);
    if let Some(f) = MADE.with(|m| m.borrow().get(&key).cloned()) { return f }
    let made = BASE.with(|b| {
        // The axes go by number: the four letters of their name.
        let axis = |tag: &[u8; 4], v: f64| (NSNumber::new_u32(u32::from_be_bytes(*tag)), NSNumber::new_f64(v));
        let (weight, optical) = (axis(b"wght", w.number()), axis(b"opsz", ui::optical(size)));
        let axes = NSDictionary::from_slices(&[&*weight.0, &*optical.0], &[&*weight.1, &*optical.1]);
        let look: Retained<NSDictionary<NSFontDescriptorAttributeName, AnyObject>> = NSDictionary::from_slices(&[unsafe { NSFontVariationAttribute }], &[axes.as_ref()]);
        NSFont::fontWithDescriptor_size(&*unsafe { b.as_ref()?.fontDescriptorByAddingAttributes(&look) }, size)
    });
    let f = made.unwrap_or_else(|| NSFont::systemFontOfSize_weight(size, match w { Weight::Regular => 0.0, Weight::Medium => 0.23, Weight::Semibold => 0.3 }));
    MADE.with(|m| m.borrow_mut().insert(key, f.clone()));
    f
}
pub fn attrs(size: f64, w: Weight, c: C, a: Align) -> (Retained<NSFont>, Retained<NSDictionary<NSAttributedStringKey, AnyObject>>) {
    let font = font(size, w);
    let para = NSMutableParagraphStyle::new();
    para.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
    // Long names are cut, never squeezed.
    para.setAllowsDefaultTighteningForTruncation(false);
    para.setAlignment(match a { Align::Left => NSTextAlignment::Left, Align::Center => NSTextAlignment::Center, Align::Right => NSTextAlignment::Right });
    let c = color(c);
    let (k, v): ([&NSString; 3], [&AnyObject; 3]) = unsafe { ([NSFontAttributeName, NSForegroundColorAttributeName, NSParagraphStyleAttributeName], [font.as_ref(), c.as_ref(), para.as_ref()]) };
    let d = NSDictionary::from_slices(&k, &v);
    (font, d)
}

/// How wide words are, also while nothing is being drawn.
pub fn wide(s: &str, size: f64, w: Weight) -> f64 { Brush.width(s, size, w) }
pub struct Brush;
// Pictures don't follow the strength of the canvas, so they are told.
thread_local!(static DIM: std::cell::Cell<f64> = const { std::cell::Cell::new(1.0) });
impl Paint for Brush {
    fn fade(&self, at: R, from: C, to: C, across: bool) {
        // In a flipped view 90 degrees is downwards.
        if let Some(g) = NSGradient::initWithStartingColor_endingColor(NSGradient::alloc(), &color(from), &color(to)) { g.drawInRect_angle(ns(at), if across { 0.0 } else { 90.0 }) }
    }
    fn clip(&self, at: R) {
        NSGraphicsContext::saveGraphicsState_class();
        NSBezierPath::bezierPathWithRect(ns(at)).addClip();
    }
    fn unclip(&self) { NSGraphicsContext::restoreGraphicsState_class(); }
    fn dim(&self, a: f64) { DIM.set(a); if let Some(c) = NSGraphicsContext::currentContext() { CGContext::set_alpha(Some(&c.CGContext()), a) } }
    fn fill(&self, at: R, radius: f64, c: C) {
        color(c).setFill();
        NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(ns(at), radius, radius).fill();
    }
    fn line(&self, at: R, radius: f64, width: f64, c: C) {
        color(c).setStroke();
        let p = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(ns(at), radius, radius);
        p.setLineWidth(width);
        p.stroke();
    }
    fn text(&self, s: &str, at: R, size: f64, w: Weight, c: C, a: Align) {
        let (font, d) = attrs(size, w, c, a);
        // Capitals stand exactly in the middle, on whole pixels. Without options the box starts at the baseline.
        let base = ((at.y + at.h / 2.0 + font.capHeight() / 2.0) * 2.0 + 0.25).round() / 2.0;
        // SAFETY: these are the value types AppKit documents for the keys.
        unsafe { NSString::from_str(s).drawWithRect_options_attributes_context(rect(at.x, base, at.w, 0.0), NSStringDrawingOptions::empty(), Some(&d), None) };
    }
    fn width(&self, s: &str, size: f64, w: Weight) -> f64 {
        unsafe { NSString::from_str(s).sizeWithAttributes(Some(&attrs(size, w, (1.0, 1.0, 1.0, 1.0), Align::Left).1)) }.width.ceil()
    }
    fn shape(&self, ops: &[Op], stroke: Option<f64>, c: C) {
        let p = NSBezierPath::bezierPath();
        let pt = NSPoint::new;
        for o in ops {
            match *o {
                Op::Move(x, y) => p.moveToPoint(pt(x, y)),
                Op::Line(x, y) => p.lineToPoint(pt(x, y)),
                Op::Curve(k) => p.curveToPoint_controlPoint1_controlPoint2(pt(k[4], k[5]), pt(k[0], k[1]), pt(k[2], k[3])),
                Op::Close => p.closePath(),
            }
        }
        match stroke {
            Some(w) => {
                p.setLineWidth(w);
                p.setLineCapStyle(NSLineCapStyle::Round);
                p.setLineJoinStyle(NSLineJoinStyle::Round);
                color(c).setStroke();
                p.stroke();
            }
            None => { color(c).setFill(); p.fill() }
        }
    }
    fn picture(&self, img: &Icon, at: R, radius: f64) {
        NSGraphicsContext::saveGraphicsState_class();
        NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(ns(at), radius, radius).addClip();
        let s = img.0.size();
        // Fills the box and crops the rest, for wide video pictures.
        let k = (at.w / s.width).max(at.h / s.height);
        let (w, h) = (s.width * k, s.height * k);
        unsafe { img.0.drawInRect_fromRect_operation_fraction_respectFlipped_hints(rect(at.x + (at.w - w) / 2.0, at.y + (at.h - h) / 2.0, w, h), NSRect::ZERO, NSCompositingOperation::SourceOver, DIM.get(), true, None) };
        NSGraphicsContext::restoreGraphicsState_class();
    }
    fn scale(&self) -> f64 {
        NSGraphicsContext::currentContext().map_or(2.0, |c| { let m = CGContext::ctm(Some(&c.CGContext())); m.a.hypot(m.b).max(1.0) })
    }
    fn pixels(&self, x: f64, y: f64, w: usize, h: usize, data: &mut [u8]) {
        let (Some(c), k) = (NSGraphicsContext::currentContext(), self.scale()) else { return };
        // SAFETY: the data is a copy, and as long as h rows of w pixels.
        let img = unsafe { CGImage::new(w, h, 8, 32, w * 4, CGColorSpace::with_name(Some(kCGColorSpaceSRGB)).as_deref(), CGBitmapInfo(CGImageAlphaInfo::PremultipliedLast.0),
            CGDataProvider::with_cf_data(Some(&CFData::from_bytes(data))).as_deref(), std::ptr::null(), false, CGColorRenderingIntent::RenderingIntentDefault) };
        let c = c.CGContext();
        CGContext::save_g_state(Some(&c));
        // The view counts downwards, and pictures begin at the bottom.
        CGContext::translate_ctm(Some(&c), x, y + h as f64 / k);
        CGContext::scale_ctm(Some(&c), 1.0, -1.0);
        CGContext::draw_image(Some(&c), rect(0.0, 0.0, w as f64 / k, h as f64 / k), img.as_deref());
        CGContext::restore_g_state(Some(&c));
    }
}
