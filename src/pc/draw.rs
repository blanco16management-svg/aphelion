//! The Windows brush for `ui`. Everything is painted into a plain picture first, which then goes to
//! the bar or, with its transparency, to the panels that float over the page.
use crate::ui::{self, Align, C, Op, Paint, R, Weight};
use std::mem::ManuallyDrop;
use std::cell::{Cell, RefCell};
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
use windows::Win32::UI::WindowsAndMessaging::GetClientRect;
use windows::core::{HSTRING, Interface, Result, w};
use windows_numerics::{Matrix3x2, Vector2};

struct Kit {
    d2d: ID2D1Factory,
    write: IDWriteFactory,
    wic: IWICImagingFactory,
    target: ID2D1DCRenderTarget,
    round: ID2D1StrokeStyle,
    font: HSTRING,
    /// Aphelion's own font. None before Windows 10 1903, which gets the system's.
    own: Option<(IDWriteFactory6, IDWriteFontCollection2)>,
    fonts: RefCell<HashMap<(u32, i32, i32), IDWriteTextFormat>>,
    /// The same words are drawn again and again while something moves.
    laid: RefCell<HashMap<(String, i32, i32, u32, i32, i32), IDWriteTextLayout>>,
    brush: RefCell<Option<ID2D1SolidColorBrush>>,
}
impl Kit {
    fn new() -> Result<Kit> {
        unsafe {
            let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let write: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            // The app has done this long before. A test has a thread of its own.
            #[cfg(test)]
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            // Small pictures: the processor is quicker than a round trip to the graphics card.
            let target = d2d.CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                ..Default::default()
            })?;
            target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let round = d2d.CreateStrokeStyle(&D2D1_STROKE_STYLE_PROPERTIES { startCap: D2D1_CAP_STYLE_ROUND, endCap: D2D1_CAP_STYLE_ROUND, dashCap: D2D1_CAP_STYLE_ROUND, lineJoin: D2D1_LINE_JOIN_ROUND, miterLimit: 10.0, ..Default::default() }, None)?;
            Ok(Kit { font: HSTRING::from(family(&write)), own: own_font(&write), d2d, write, wic, target, round, fonts: RefCell::default(), laid: RefCell::default(), brush: RefCell::default() })
        }
    }
}
const OWN: &str = "Inter Variable";
fn own_font(write: &IDWriteFactory) -> Option<(IDWriteFactory6, IDWriteFontCollection2)> {
    unsafe {
        let write: IDWriteFactory6 = write.cast().ok()?;
        let loader = write.CreateInMemoryFontFileLoader().ok()?;
        write.RegisterFontFileLoader(&loader).ok()?;
        let file = loader.CreateInMemoryFontFileReference(&write, ui::FONT.as_ptr().cast(), ui::FONT.len() as u32, None).ok()?;
        let five: &IDWriteFactory5 = &write;
        let builder = five.CreateFontSetBuilder().ok()?;
        builder.AddFontFile(&file).ok()?;
        let all = write.CreateFontCollectionFromFontSet(&builder.CreateFontSet().ok()?, DWRITE_FONT_FAMILY_MODEL_TYPOGRAPHIC).ok()?;
        let (mut i, mut found) = (0, windows::core::BOOL(0));
        all.FindFamilyName(&HSTRING::from(OWN), &mut i, &mut found).ok()?;
        found.as_bool().then_some((write, all))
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
/// For the address field, which only knows fonts by name.
pub fn font_name() -> HSTRING {
    // Once: it stays until Aphelion quits.
    static THERE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let mut n = 0;
    let there = *THERE.get_or_init(|| !unsafe { AddFontMemResourceEx(ui::FONT.as_ptr().cast(), ui::FONT.len() as u32, None, &mut n) }.is_invalid());
    // Here it goes by the name of its cut for small sizes. Under the other one Windows hands out Arial without a word.
    if there { HSTRING::from("Inter Variable Text") } else { KIT.with(|k| k.font.clone()) }
}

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
    pub fn paint(w: i32, h: i32, scale: f64, f: impl FnOnce(&Brush)) -> Option<Canvas> { Canvas::paint_in(w, h, scale, None, f) }
    /// Only a part of it, in real pixels. What is outside stays whatever it was.
    pub fn paint_in(w: i32, h: i32, scale: f64, part: Option<RECT>, f: impl FnOnce(&Brush)) -> Option<Canvas> {
        if w <= 0 || h <= 0 { return None }
        unsafe {
            // One of the same size that is no longer needed. Asking Windows for new memory takes longer than drawing.
            let kept = POOL.with(|p| { let mut p = p.borrow_mut(); p.iter().position(|c| c.w == w && c.h == h).map(|i| ManuallyDrop::into_inner(p.remove(i))) });
            let made = if let Some(k) = kept { k } else {
            let dc = CreateCompatibleDC(None);
            let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            let mut bits = std::ptr::null_mut();
            let Ok(bmp) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) else { let _ = DeleteDC(dc); return None };
            let old = SelectObject(dc, bmp.into());
            Canvas { w, h, dc, bmp, old, bits: bits as *const u32 }
            };
            let dc = made.dc;
            KIT.with(|k| {
                let t = &k.target;
                let on = part.unwrap_or(RECT { left: 0, top: 0, right: w, bottom: h });
                t.BindDC(dc, &on)?;
                t.SetDpi((96.0 * scale) as f32, (96.0 * scale) as f32);
                t.BeginDraw();
                t.SetTransform(&Matrix3x2::translation((-on.left as f64 / scale) as f32, (-on.top as f64 / scale) as f32));
                t.Clear(Some(&color((0.0, 0.0, 0.0, 0.0))));
                let only = part.map(|p| R { x: p.left as f64 / scale, y: p.top as f64 / scale, w: (p.right - p.left) as f64 / scale, h: (p.bottom - p.top) as f64 / scale });
                f(&Brush { scale, dim: Cell::new(1.0), only });
                t.EndDraw(None, None)
            }).ok()?;
            Some(made)
        }
    }
    /// What a window shows right now, with round corners. Nothing when Windows only has black to give.
    pub fn of(h: HWND, round: f64) -> Option<Canvas> {
        use windows::Win32::Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow};
        let mut r = RECT::default();
        unsafe { GetClientRect(h, &mut r).ok()? };
        let c = Canvas::paint(r.right, r.bottom, 1.0, |_| {})?;
        // 1: without a frame. 2: also what the graphics card has drawn.
        if !unsafe { PrintWindow(h, c.dc, PRINT_WINDOW_FLAGS(3)) }.as_bool() { return None }
        // SAFETY: the picture is w times h points, and nobody else has it.
        let all = unsafe { let _ = GdiFlush(); std::slice::from_raw_parts_mut(c.bits as *mut u32, (c.w * c.h) as usize) };
        if all.iter().step_by(997).all(|p| p & 0xff_ffff == 0) { return None }
        for p in all.iter_mut() { *p |= 0xff00_0000 }
        let (w, h, n) = (c.w as usize, c.h as usize, (round.ceil() as usize).min(c.w as usize / 2).min(c.h as usize / 2));
        for y in 0..n { for x in 0..n {
            let (dx, dy) = (round - x as f64 - 0.5, round - y as f64 - 0.5);
            let a = (round + 0.5 - (dx * dx + dy * dy).sqrt()).clamp(0.0, 1.0);
            if a >= 1.0 { continue }
            for i in [y * w + x, y * w + w - 1 - x, (h - 1 - y) * w + x, (h - 1 - y) * w + w - 1 - x] {
                let p = all[i];
                all[i] = [24, 16, 8, 0].into_iter().fold(0, |v, s| v | (((p >> s & 0xff) as f64 * a) as u32) << s);
            }
        } }
        Some(c)
    }
    /// The same picture `k` times as large, in a canvas of the same size. The point at `x`, `y` stays where it is. In real pixels.
    pub fn scaled(&self, k: f64, x: f64, y: f64) -> Option<Canvas> {
        // SAFETY: the picture is w times h points of four bytes, and stays as long as `self` does.
        let bits = unsafe { std::slice::from_raw_parts(self.bits as *const u8, (self.w * self.h * 4) as usize) };
        // Painted at scale 1, so a point is a pixel.
        Canvas::paint(self.w, self.h, 1.0, |_| KIT.with(|kit| unsafe {
            let t = &kit.target;
            let how = D2D1_BITMAP_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0 };
            let Ok(b) = t.CreateBitmap(D2D_SIZE_U { width: self.w as u32, height: self.h as u32 }, Some(bits.as_ptr().cast()), (self.w * 4) as u32, &how) else { return };
            let at = R { x: x * (1.0 - k), y: y * (1.0 - k), w: self.w as f64 * k, h: self.h as f64 * k };
            t.DrawBitmap(&b, Some(&rect(at)), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
        }))
    }
    /// The color at a point, as Windows wants it (blue, green, red).
    pub fn pixel(&self, x: i32, y: i32) -> COLORREF {
        if x < 0 || y < 0 || x >= self.w || y >= self.h { return COLORREF(0) }
        let p = unsafe { *self.bits.add((y * self.w + x) as usize) };
        COLORREF((p >> 16 & 0xff) | (p & 0xff00) | (p & 0xff) << 16)
    }
    #[cfg(feature = "drive")]
    pub fn size(&self) -> (i32, i32) { (self.w, self.h) }
    pub fn copy_to(&self, dc: HDC) { self.copy_part(dc, RECT { left: 0, top: 0, right: self.w, bottom: self.h }) }
    pub fn copy_part(&self, dc: HDC, p: RECT) { unsafe { let _ = BitBlt(dc, p.left, p.top, p.right - p.left, p.bottom - p.top, Some(self.dc), p.left, p.top, SRCCOPY); } }
}
thread_local!(static POOL: RefCell<Vec<ManuallyDrop<Canvas>>> = RefCell::default());
impl Drop for Canvas {
    fn drop(&mut self) {
        // The last few are kept for the next picture.
        let mine = || ManuallyDrop::new(Canvas { w: self.w, h: self.h, dc: self.dc, bmp: self.bmp, old: self.old, bits: self.bits });
        let gone = POOL.try_with(|p| { let mut p = p.borrow_mut(); p.push(mine()); if p.len() > 4 { Some(p.remove(0)) } else { None } });
        match gone { Ok(None) => {} Ok(Some(c)) => c.free(), Err(_) => self.free() }
    }
}
impl Canvas {
    fn free(&self) {
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.bmp.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

/// How wide words are, also while nothing is being drawn.
pub fn wide(s: &str, size: f64, w: Weight) -> f64 { Brush { scale: 1.0, dim: Cell::new(1.0), only: None }.width(s, size, w) }
/// Only valid inside `Canvas::paint`.
pub struct Brush { scale: f64, dim: Cell<f64>, /// Nothing outside of this shows, so it needn't be drawn.
    only: Option<R> }
impl Brush {
    fn out(&self, at: &R, more: f64) -> bool { self.only.is_some_and(|o| at.x - more >= o.x + o.w || at.x + at.w + more <= o.x || at.y - more >= o.y + o.h || at.y + at.h + more <= o.y) }
    /// Moves everything painted from here on.
    pub fn shift(&self, x: f64, y: f64) { KIT.with(|k| unsafe { k.target.SetTransform(&Matrix3x2::translation(x as f32, y as f32)) }) }
    fn with(&self, c: C, f: impl FnOnce(&Kit, &ID2D1SolidColorBrush)) {
        KIT.with(|k| unsafe {
            let c = color((c.0, c.1, c.2, c.3 * self.dim.get()));
            let b = k.brush.take().or_else(|| k.target.CreateSolidColorBrush(&c, None).ok());
            if let Some(b) = b { b.SetColor(&c); f(k, &b); *k.brush.borrow_mut() = Some(b) }
        })
    }
    fn layout(&self, s: &str, w: f64, h: f64, size: f64, weight: Weight, a: Align) -> Option<IDWriteTextLayout> {
        KIT.with(|k| unsafe {
            let weight = weight.number() as i32;
            let words = (s.to_string(), (w * 8.0).round() as i32, (h * 8.0).round() as i32, (size * 8.0) as u32, weight, a as i32);
            if let Some(l) = k.laid.borrow().get(&words) { return Some(l.clone()) }
            let align = match a { Align::Left => DWRITE_TEXT_ALIGNMENT_LEADING, Align::Center => DWRITE_TEXT_ALIGNMENT_CENTER, Align::Right => DWRITE_TEXT_ALIGNMENT_TRAILING };
            let key = ((size * 10.0) as u32, weight, align.0);
            let known = k.fonts.borrow().get(&key).cloned();
            let font = match known {
                Some(f) => f,
                None => {
                    let axes = [DWRITE_FONT_AXIS_VALUE { axisTag: DWRITE_FONT_AXIS_TAG_WEIGHT, value: weight as f32 }, DWRITE_FONT_AXIS_VALUE { axisTag: DWRITE_FONT_AXIS_TAG_OPTICAL_SIZE, value: ui::optical(size) as f32 }];
                    let own = k.own.as_ref().and_then(|(w, all)| w.CreateTextFormat(&HSTRING::from(OWN), all, &axes, size as f32, w!("")).ok()?.cast::<IDWriteTextFormat>().ok());
                    let f = match own { Some(f) => f, None => k.write.CreateTextFormat(&k.font, None, DWRITE_FONT_WEIGHT(weight), DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size as f32, w!("")).ok()? };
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
            let made = k.write.CreateTextLayout(&text, &font, w.max(0.0) as f32, h as f32).ok()?;
            let mut laid = k.laid.borrow_mut();
            if laid.len() > 400 { laid.clear() }
            laid.insert(words, made.clone());
            Some(made)
        })
    }
}
impl Paint for Brush {
    fn fill(&self, at: R, radius: f64, c: C) {
        if self.out(&at, 1.0) { return }
        self.with(c, |k, b| unsafe { if radius > 0.0 { k.target.FillRoundedRectangle(&round(at, radius), b) } else { k.target.FillRectangle(&rect(at), b) } })
    }
    fn line(&self, at: R, radius: f64, width: f64, c: C) {
        if self.out(&at, width + 1.0) { return }
        self.with(c, |k, b| unsafe { k.target.DrawRoundedRectangle(&round(at, radius), b, width as f32, None) })
    }
    fn fade(&self, at: R, from: C, to: C, across: bool) {
        if self.out(&at, 1.0) { return }
        KIT.with(|k| unsafe {
            let stops = [D2D1_GRADIENT_STOP { position: 0.0, color: color(from) }, D2D1_GRADIENT_STOP { position: 1.0, color: color(to) }];
            let Ok(s) = k.target.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) else { return };
            let p = |x: f64, y: f64| Vector2 { X: x as f32, Y: y as f32 };
            let ends = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: p(at.x, at.y), endPoint: if across { p(at.x + at.w, at.y) } else { p(at.x, at.y + at.h) } };
            if let Ok(b) = k.target.CreateLinearGradientBrush(&ends, None, &s) { k.target.FillRectangle(&rect(at), &b) }
        })
    }
    fn clip(&self, at: R) { KIT.with(|k| unsafe { k.target.PushAxisAlignedClip(&rect(at), D2D1_ANTIALIAS_MODE_ALIASED) }) }
    fn dim(&self, a: f64) { self.dim.set(a) }
    fn unclip(&self) { KIT.with(|k| unsafe { k.target.PopAxisAlignedClip() }) }
    fn text(&self, s: &str, at: R, size: f64, w: Weight, c: C, a: Align) {
        if self.out(&at, 1.0) { return }
        let Some(l) = self.layout(s, at.w, at.h, size, w, a) else { return };
        self.with(c, |k, b| unsafe { k.target.DrawTextLayout(Vector2 { X: at.x as f32, Y: at.y as f32 }, &l, b, D2D1_DRAW_TEXT_OPTIONS_CLIP | D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT) })
    }
    fn width(&self, s: &str, size: f64, w: Weight) -> f64 {
        let mut m = DWRITE_TEXT_METRICS::default();
        self.layout(s, 4000.0, 40.0, size, w, Align::Left).filter(|l| unsafe { l.GetMetrics(&mut m) }.is_ok()).map_or(0.0, |_| m.widthIncludingTrailingWhitespace.ceil() as f64)
    }
    fn shape(&self, ops: &[Op], stroke: Option<f64>, c: C) {
        if self.only.is_some() {
            let mut b = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
            let mut add = |x: f64, y: f64| b = (b.0.min(x), b.1.min(y), b.2.max(x), b.3.max(y));
            for o in ops { match *o { Op::Move(x, y) | Op::Line(x, y) => add(x, y), Op::Curve(c) => for i in 0..3 { add(c[i * 2], c[i * 2 + 1]) }, Op::Close => {} } }
            if b.0 > b.2 || self.out(&R { x: b.0, y: b.1, w: b.2 - b.0, h: b.3 - b.1 }, stroke.unwrap_or(0.0) + 1.0) { return }
        }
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
    fn scale(&self) -> f64 { self.scale }
    fn pixels(&self, x: f64, y: f64, w: usize, h: usize, data: &mut [u8]) {
        let at = R { x, y, w: w as f64 / self.scale, h: h as f64 / self.scale };
        if w * h == 0 || self.out(&at, 0.0) { return }
        // Windows wants blue first.
        for p in data.chunks_exact_mut(4) { p.swap(0, 2) }
        KIT.with(|k| unsafe {
            let how = D2D1_BITMAP_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0 };
            let Ok(b) = k.target.CreateBitmap(D2D_SIZE_U { width: w as u32, height: h as u32 }, Some(data.as_ptr().cast()), (w * 4) as u32, &how) else { return };
            k.target.DrawBitmap(&b, Some(&rect(at)), self.dim.get() as f32, D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR, None);
        })
    }
    fn picture(&self, img: &Icon, at: R, radius: f64) {
        if self.out(&at, 1.0) { return }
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
            if let Ok(b) = k.target.CreateBitmapBrush(&b, None, Some(&D2D1_BRUSH_PROPERTIES { opacity: self.dim.get() as f32, transform: turn })) { k.target.FillRoundedRectangle(&round(at, radius), &b) }
        })
    }
}
