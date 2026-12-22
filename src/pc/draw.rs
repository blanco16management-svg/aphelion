//! The Windows brush for `ui`. Everything is painted into a plain picture first, which then goes to
//! the bar or, with its transparency, to the panels that float over the page.
use crate::ui::{self, Align, C, Op, Paint, R, Weight};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::*;
use windows::core::{HSTRING, Result, w};
use windows_numerics::{Matrix3x2, Vector2};

struct Kit {
    d2d: ID2D1Factory,
    write: IDWriteFactory,
    wic: IWICImagingFactory,
    target: ID2D1DCRenderTarget,
    round: ID2D1StrokeStyle,
    font: HSTRING,
    fonts: RefCell<HashMap<(u32, i32, i32), IDWriteTextFormat>>,
}
impl Kit {
    fn new() -> Result<Kit> {
        unsafe {
            let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let write: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            // Small pictures: the processor is quicker than a round trip to the graphics card.
            let target = d2d.CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                ..Default::default()
            })?;
            target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let round = d2d.CreateStrokeStyle(&D2D1_STROKE_STYLE_PROPERTIES { startCap: D2D1_CAP_STYLE_ROUND, endCap: D2D1_CAP_STYLE_ROUND, dashCap: D2D1_CAP_STYLE_ROUND, lineJoin: D2D1_LINE_JOIN_ROUND, miterLimit: 10.0, ..Default::default() }, None)?;
            Ok(Kit { font: HSTRING::from(family(&write)), d2d, write, wic, target, round, fonts: RefCell::default() })
        }
    }
}
/// Windows 11 has a newer, clearer version of the system font.
fn family(write: &IDWriteFactory) -> &'static str {
    let new = "Segoe UI Variable Text";
    let mut all = None;
    let (mut i, mut found) = (0, windows::core::BOOL(0));
    unsafe {
        if write.GetSystemFontCollection(&mut all, false).is_ok() && all.is_some_and(|a| a.FindFamilyName(&HSTRING::from(new), &mut i, &mut found).is_ok()) && found.as_bool() { return new }
    }
    "Segoe UI"
}
thread_local!(static KIT: Kit = Kit::new().expect("Direct2D"));
pub fn font_name() -> HSTRING { KIT.with(|k| k.font.clone()) }

pub fn color(c: C) -> D2D1_COLOR_F { D2D1_COLOR_F { r: c.0 as f32, g: c.1 as f32, b: c.2 as f32, a: c.3 as f32 } }
fn rect(r: R) -> D2D_RECT_F { D2D_RECT_F { left: r.x as f32, top: r.y as f32, right: (r.x + r.w) as f32, bottom: (r.y + r.h) as f32 } }
fn round(r: R, radius: f64) -> D2D1_ROUNDED_RECT { let k = radius.min(r.w / 2.0).min(r.h / 2.0).max(0.0) as f32; D2D1_ROUNDED_RECT { rect: rect(r), radiusX: k, radiusY: k } }

// ── pictures ──

pub struct Pix {
    w: u32,
    h: u32,
    data: Vec<u8>,
    dark: bool,
    /// Copies in the sizes it has been drawn, so shrinking happens once and looks good.
    sized: RefCell<HashMap<(u32, u32), Vec<u8>>>,
}
#[derive(Clone)]
pub struct Icon(Rc<Pix>);
impl Icon {
    pub fn new(data: &[u8]) -> Option<Icon> {
        KIT.with(|k| unsafe {
            let s = k.wic.CreateStream().ok()?;
            s.InitializeFromMemory(data).ok()?;
            let d = k.wic.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnDemand).ok()?;
            let size = |f: &IWICBitmapFrameDecode| { let (mut w, mut h) = (0, 0); f.GetSize(&mut w, &mut h).ok().map(|_| (w, h)) };
            // Icon files hold several sizes. The nearest one above what a tab needs is the sharpest.
            let n = if d.GetContainerFormat().ok()? == GUID_ContainerFormatIco { d.GetFrameCount().ok()?.min(24) } else { 1 };
            let f = (0..n).filter_map(|i| d.GetFrame(i).ok()).min_by_key(|f| size(f).map_or(u32::MAX, |(w, _)| if w < 32 { 1000 - w } else { w }))?;
            let (w, h) = size(&f).filter(|(w, h)| *w > 0 && *h > 0 && *w <= 4096 && *h <= 4096)?;
            let src = WICConvertBitmapSource(&GUID_WICPixelFormat32bppPBGRA, &f).ok()?;
            let most = w.max(h);
            let (w, h, src) = if most > 512 {
                let (nw, nh) = ((w * 512 / most).max(1), (h * 512 / most).max(1));
                let s = k.wic.CreateBitmapScaler().ok()?;
                s.Initialize(&src, nw, nh, WICBitmapInterpolationModeFant).ok()?;
                (nw, nh, s.into())
            } else { (w, h, src) };
            let mut data = vec![0; (w * h * 4) as usize];
            src.CopyPixels(std::ptr::null(), w * 4, &mut data).ok()?;
            let dark = ui::is_dark((0..144u32).map(|i| {
                let at = ((h * (2 * (i / 12) + 1) / 24 * w + w * (2 * (i % 12) + 1) / 24) * 4) as usize;
                let v = |k: usize| data[at + k] as f64 / 255.0;
                let a = v(3).max(0.001);
                [v(2) / a, v(1) / a, v(0) / a, v(3)]
            }));
            Some(Icon(Rc::new(Pix { w, h, data, dark, sized: RefCell::default() })))
        })
    }
    pub fn dark(&self) -> bool { self.0.dark }
    fn at(&self, w: u32, h: u32) -> Option<()> {
        if (w, h) == (self.0.w, self.0.h) || self.0.sized.borrow().contains_key(&(w, h)) { return Some(()) }
        KIT.with(|k| unsafe {
            let b = k.wic.CreateBitmapFromMemory(self.0.w, self.0.h, &GUID_WICPixelFormat32bppPBGRA, self.0.w * 4, &self.0.data).ok()?;
            let s = k.wic.CreateBitmapScaler().ok()?;
            s.Initialize(&b, w, h, WICBitmapInterpolationModeFant).ok()?;
            let mut out = vec![0; (w * h * 4) as usize];
            s.CopyPixels(std::ptr::null(), w * 4, &mut out).ok()?;
            self.0.sized.borrow_mut().insert((w, h), out);
            Some(())
        })
    }
}

// ── painting ──

/// A finished picture, in real pixels.
pub struct Canvas { pub w: i32, pub h: i32, pub dc: HDC, bmp: HBITMAP, old: HGDIOBJ, bits: *const u32 }
impl Canvas {
    pub fn paint(w: i32, h: i32, scale: f64, f: impl FnOnce(&Brush)) -> Option<Canvas> {
        if w <= 0 || h <= 0 { return None }
        unsafe {
            let dc = CreateCompatibleDC(None);
            let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            let mut bits = std::ptr::null_mut();
            let Ok(bmp) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) else { let _ = DeleteDC(dc); return None };
            let old = SelectObject(dc, bmp.into());
            let made = Canvas { w, h, dc, bmp, old, bits: bits as *const u32 };
            KIT.with(|k| {
                let t = &k.target;
                t.BindDC(dc, &RECT { left: 0, top: 0, right: w, bottom: h })?;
                t.SetDpi((96.0 * scale) as f32, (96.0 * scale) as f32);
                t.BeginDraw();
                t.SetTransform(&Matrix3x2::identity());
                t.Clear(Some(&color((0.0, 0.0, 0.0, 0.0))));
                f(&Brush { scale });
                t.EndDraw(None, None)
            }).ok()?;
            Some(made)
        }
    }
    /// The color at a point, as Windows wants it (blue, green, red).
    pub fn pixel(&self, x: i32, y: i32) -> COLORREF {
        if x < 0 || y < 0 || x >= self.w || y >= self.h { return COLORREF(0) }
        let p = unsafe { *self.bits.add((y * self.w + x) as usize) };
        COLORREF((p >> 16 & 0xff) | (p & 0xff00) | (p & 0xff) << 16)
    }
    pub fn copy_to(&self, dc: HDC) { unsafe { let _ = BitBlt(dc, 0, 0, self.w, self.h, Some(self.dc), 0, 0, SRCCOPY); } }
}
impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.bmp.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

/// Only valid inside `Canvas::paint`.
pub struct Brush { scale: f64 }
impl Brush {
    /// Moves everything painted from here on.
    pub fn shift(&self, x: f64, y: f64) { KIT.with(|k| unsafe { k.target.SetTransform(&Matrix3x2::translation(x as f32, y as f32)) }) }
    fn with(&self, c: C, f: impl FnOnce(&Kit, &ID2D1SolidColorBrush)) {
        KIT.with(|k| if let Ok(b) = unsafe { k.target.CreateSolidColorBrush(&color(c), None) } { f(k, &b) })
    }
    fn layout(&self, s: &str, w: f64, h: f64, size: f64, weight: Weight, a: Align) -> Option<IDWriteTextLayout> {
        KIT.with(|k| unsafe {
            let weight = match weight { Weight::Regular => DWRITE_FONT_WEIGHT_NORMAL, Weight::Medium => DWRITE_FONT_WEIGHT_MEDIUM, Weight::Semibold => DWRITE_FONT_WEIGHT_SEMI_BOLD };
            let align = match a { Align::Left => DWRITE_TEXT_ALIGNMENT_LEADING, Align::Center => DWRITE_TEXT_ALIGNMENT_CENTER, Align::Right => DWRITE_TEXT_ALIGNMENT_TRAILING };
            let key = ((size * 10.0) as u32, weight.0, align.0);
            let known = k.fonts.borrow().get(&key).cloned();
            let font = match known {
                Some(f) => f,
                None => {
                    let f = k.write.CreateTextFormat(&k.font, None, weight, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size as f32, w!("")).ok()?;
                    f.SetTextAlignment(align).ok()?;
                    f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER).ok()?;
                    f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP).ok()?;
                    let dots = k.write.CreateEllipsisTrimmingSign(&f).ok()?;
                    f.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 }, &dots).ok()?;
                    k.fonts.borrow_mut().insert(key, f.clone());
                    f
                }
            };
            let text: Vec<u16> = s.encode_utf16().take(600).collect();
            k.write.CreateTextLayout(&text, &font, w.max(0.0) as f32, h as f32).ok()
        })
    }
}
impl Paint for Brush {
    fn fill(&self, at: R, radius: f64, c: C) {
        self.with(c, |k, b| unsafe { if radius > 0.0 { k.target.FillRoundedRectangle(&round(at, radius), b) } else { k.target.FillRectangle(&rect(at), b) } })
    }
    fn line(&self, at: R, radius: f64, width: f64, c: C) {
        self.with(c, |k, b| unsafe { k.target.DrawRoundedRectangle(&round(at, radius), b, width as f32, None) })
    }
    fn text(&self, s: &str, at: R, size: f64, w: Weight, c: C, a: Align) {
        let Some(l) = self.layout(s, at.w, at.h, size, w, a) else { return };
        self.with(c, |k, b| unsafe { k.target.DrawTextLayout(Vector2 { X: at.x as f32, Y: at.y as f32 }, &l, b, D2D1_DRAW_TEXT_OPTIONS_CLIP | D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT) })
    }
    fn width(&self, s: &str, size: f64, w: Weight) -> f64 {
        let mut m = DWRITE_TEXT_METRICS::default();
        self.layout(s, 4000.0, 40.0, size, w, Align::Left).filter(|l| unsafe { l.GetMetrics(&mut m) }.is_ok()).map_or(0.0, |_| m.widthIncludingTrailingWhitespace.ceil() as f64)
    }
    fn shape(&self, ops: &[Op], stroke: Option<f64>, c: C) {
        let p = |x: f64, y: f64| Vector2 { X: x as f32, Y: y as f32 };
        self.with(c, |k, b| {
            let draw = || -> Result<()> {
                unsafe {
                    let g = k.d2d.CreatePathGeometry()?;
                    let s = g.Open()?;
                    s.SetFillMode(D2D1_FILL_MODE_WINDING);
                    let mut open = false;
                    for o in ops {
                        match *o {
                            Op::Move(x, y) => {
                                if open { s.EndFigure(D2D1_FIGURE_END_OPEN) }
                                s.BeginFigure(p(x, y), D2D1_FIGURE_BEGIN_FILLED);
                                open = true;
                            }
                            Op::Line(x, y) => s.AddLine(p(x, y)),
                            Op::Curve(c) => s.AddBezier(&D2D1_BEZIER_SEGMENT { point1: p(c[0], c[1]), point2: p(c[2], c[3]), point3: p(c[4], c[5]) }),
                            Op::Close => if open { s.EndFigure(D2D1_FIGURE_END_CLOSED); open = false },
                        }
                    }
                    if open { s.EndFigure(D2D1_FIGURE_END_OPEN) }
                    s.Close()?;
                    match stroke {
                        Some(w) => k.target.DrawGeometry(&g, b, w as f32, &k.round),
                        None => k.target.FillGeometry(&g, b, None),
                    }
                }
                Ok(())
            };
            let _ = draw();
        })
    }
    fn picture(&self, img: &Icon, at: R, radius: f64) {
        // Fills the box and crops the rest, for wide video pictures.
        let k = (at.w * self.scale / img.0.w as f64).max(at.h * self.scale / img.0.h as f64);
        let (w, h) = (((img.0.w as f64 * k).round() as u32).max(1), ((img.0.h as f64 * k).round() as u32).max(1));
        if img.at(w, h).is_none() { return }
        let sized = img.0.sized.borrow();
        let data = sized.get(&(w, h)).unwrap_or(&img.0.data);
        KIT.with(|k| unsafe {
            let dpi = (96.0 * self.scale) as f32;
            let props = D2D1_BITMAP_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: dpi, dpiY: dpi };
            let Ok(b) = k.target.CreateBitmap(D2D_SIZE_U { width: w, height: h }, Some(data.as_ptr().cast()), w * 4, &props) else { return };
            let (dw, dh) = (w as f64 / self.scale, h as f64 / self.scale);
            let turn = Matrix3x2::translation((at.x + (at.w - dw) / 2.0) as f32, (at.y + (at.h - dh) / 2.0) as f32);
            if let Ok(b) = k.target.CreateBitmapBrush(&b, None, Some(&D2D1_BRUSH_PROPERTIES { opacity: 1.0, transform: turn })) { k.target.FillRoundedRectangle(&round(at, radius), &b) }
        })
    }
}
