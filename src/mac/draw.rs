//! The Mac's brush for `ui`.
use crate::ui::{self, Align, C, Op, Paint, R, Weight};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::AllocAnyThread;
use objc2_app_kit::*;
use objc2_foundation::*;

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

fn attrs(size: f64, w: Weight, c: C, a: Align) -> (Retained<NSFont>, Retained<NSDictionary<NSAttributedStringKey, AnyObject>>) {
    let font = NSFont::systemFontOfSize_weight(size, match w { Weight::Regular => 0.0, Weight::Medium => 0.23, Weight::Semibold => 0.3 });
    let para = NSMutableParagraphStyle::new();
    para.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
    para.setAlignment(match a { Align::Left => NSTextAlignment::Left, Align::Center => NSTextAlignment::Center, Align::Right => NSTextAlignment::Right });
    let c = color(c);
    let (k, v): ([&NSString; 3], [&AnyObject; 3]) = unsafe { ([NSFontAttributeName, NSForegroundColorAttributeName, NSParagraphStyleAttributeName], [font.as_ref(), c.as_ref(), para.as_ref()]) };
    let d = NSDictionary::from_slices(&k, &v);
    (font, d)
}

pub struct Brush;
impl Paint for Brush {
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
        let line = font.ascender() - font.descender();
        let r = rect(at.x, at.y + (at.h - line) / 2.0 - 0.5, at.w, line + 2.0);
        // SAFETY: these are the value types AppKit documents for the keys.
        unsafe { NSString::from_str(s).drawInRect_withAttributes(r, Some(&d)) };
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
        unsafe { img.0.drawInRect_fromRect_operation_fraction_respectFlipped_hints(rect(at.x + (at.w - w) / 2.0, at.y + (at.h - h) / 2.0, w, h), NSRect::ZERO, NSCompositingOperation::SourceOver, 1.0, true, None) };
        NSGraphicsContext::restoreGraphicsState_class();
    }
}
