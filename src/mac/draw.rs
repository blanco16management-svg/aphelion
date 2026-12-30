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
    /// From points: red, green, blue and how solid, row by row, `side` in a row and as many rows.
    pub fn points(p: &[u8], side: u32) -> Option<Icon> {
        let n = side as isize;
        let rep = unsafe { NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(NSBitmapImageRep::alloc(), std::ptr::null_mut(), n, n, 8, 4, true, false, NSDeviceRGBColorSpace, n * 4, 32) }?;
        let to = rep.bitmapData();
        if to.is_null() || p.len() < (side * side * 4) as usize { return None }
        // SAFETY: it was just made this large.
        unsafe { std::ptr::copy_nonoverlapping(p.as_ptr(), to, (side * side * 4) as usize) }
        let img = NSImage::initWithSize(NSImage::alloc(), NSSize::new(side as f64, side as f64));
        img.addRepresentation(&rep);
        Some(Icon(img, false))
    }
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
}

#[link(name = "ImageIO", kind = "framework")]
unsafe extern "C" {
    fn CGImageSourceCreateWithURL(url: &objc2_core_foundation::CFURL, options: *const std::ffi::c_void) -> Option<std::ptr::NonNull<objc2_core_foundation::CFType>>;
    fn CGImageSourceCreateThumbnailAtIndex(source: &objc2_core_foundation::CFType, index: usize, options: Option<&objc2_core_foundation::CFDictionary>) -> Option<std::ptr::NonNull<objc2_core_graphics::CGImage>>;
}
/// A square out of the middle of a picture in a file, `side` points wide: red, green, blue and how solid. Not on the main thread, a large one takes a while.
pub fn small_picture(path: &str, side: u32) -> Option<Vec<u8>> {
    use objc2_core_foundation::{CFBoolean, CFDictionary, CFNumber, CFRetained, CFString, CFType, CFURL, CGPoint, CGRect, CGSize};
    use objc2_core_graphics::{CGBitmapContextCreate, CGColorSpace, CGContext, CGImage, CGImageAlphaInfo};
    let url = CFURL::from_file_path(path)?;
    // Its longest side: enough for a square out of most pictures, turned the way the camera was held.
    let (yes, most) = (CFBoolean::new(true), CFNumber::new_i32(side as i32 * 3));
    let keys = ["kCGImageSourceCreateThumbnailFromImageAlways", "kCGImageSourceCreateThumbnailWithTransform", "kCGImageSourceThumbnailMaxPixelSize"].map(CFString::from_static_str);
    let set = CFDictionary::<CFString, CFType>::from_slices(&[&*keys[0], &*keys[1], &*keys[2]], &[yes.as_ref(), yes.as_ref(), most.as_ref()]);
    // SAFETY: both hand over what they made, and the points are ours until the context is gone.
    unsafe {
        let source = CFRetained::from_raw(CGImageSourceCreateWithURL(&url, std::ptr::null())?);
        let img = CFRetained::from_raw(CGImageSourceCreateThumbnailAtIndex(&source, 0, Some(set.as_opaque()))?);
        let (w, h) = (CGImage::width(Some(&img)) as f64, CGImage::height(Some(&img)) as f64);
        if w < 1.0 || h < 1.0 { return None }
        let mut out = vec![0u8; (side * side * 4) as usize];
        let n = side as usize;
        let space = CGColorSpace::new_device_rgb()?;
        let c = CGBitmapContextCreate(out.as_mut_ptr().cast(), n, n, 8, n * 4, Some(&space), CGImageAlphaInfo::PremultipliedLast.0)?;
        let k = side as f64 / w.min(h);
        CGContext::draw_image(Some(&c), CGRect::new(CGPoint::new((side as f64 - w * k) / 2.0, (side as f64 - h * k) / 2.0), CGSize::new(w * k, h * k)), Some(&img));
        drop(c);
        Some(out)
    }
}
