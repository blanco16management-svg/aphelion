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
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_WARP;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::WindowsAndMessaging::GetClientRect;
use windows::core::{HSTRING, Interface, Result, w};
use windows_numerics::{Matrix3x2, Vector2};

/// What everything is painted on.
enum Ground { /// A surface of our own, that the processor paints with a single thread. The finished picture is copied out of it.
    /// One like it is kept for every size that was drawn lately, with the one it is read from.
    Own(ID2D1DeviceContext, RefCell<Vec<(i32, i32, ID2D1Bitmap1, ID2D1Bitmap1)>>), /// Straight into a picture of Windows. That takes more than twice as long, but it is always there.
    Plain(ID2D1DCRenderTarget) }
impl Ground {
    fn own(d2d: &ID2D1Factory) -> Result<Ground> {
        let mut d = None;
        // Small pictures: the processor is quicker than a round trip to the graphics card. And with many threads they only wake each other up.
        let how = D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_SINGLETHREADED | D3D11_CREATE_DEVICE_PREVENT_INTERNAL_THREADING_OPTIMIZATIONS;
        unsafe {
            D3D11CreateDevice(None, D3D_DRIVER_TYPE_WARP, HMODULE::default(), how, None, D3D11_SDK_VERSION, Some(&mut d), None, None)?;
            let d = d.ok_or(E_FAIL)?.cast::<IDXGIDevice>()?;
            Ok(Ground::Own(d2d.cast::<ID2D1Factory1>()?.CreateDevice(&d)?.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?, RefCell::default()))
        }
    }
    fn plain(d2d: &ID2D1Factory) -> Result<Ground> {
        unsafe {
            Ok(Ground::Plain(d2d.CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                ..Default::default()
            })?))
        }
    }
    fn target(&self) -> Result<ID2D1RenderTarget> { match self { Ground::Own(c, _) => c.cast(), Ground::Plain(t) => t.cast() } }
}
/// The surface to paint on in this size, and the one to read it from.
fn sheets(c: &ID2D1DeviceContext, all: &RefCell<Vec<(i32, i32, ID2D1Bitmap1, ID2D1Bitmap1)>>, w: i32, h: i32) -> Result<(ID2D1Bitmap1, ID2D1Bitmap1)> {
    let mut all = all.borrow_mut();
    let it = if let Some(i) = all.iter().position(|p| (p.0, p.1) == (w, h)) { all.remove(i) } else {
        let new = |o| unsafe { c.CreateBitmap(D2D_SIZE_U { width: w as u32, height: h as u32 }, None, 0, &D2D1_BITMAP_PROPERTIES1 { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0, bitmapOptions: o, ..Default::default() }) };
        (w, h, new(D2D1_BITMAP_OPTIONS_TARGET)?, new(D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW)?)
    };
    let two = (it.2.clone(), it.3.clone());
    // One as large as the whole window is seldom drawn, and would only take up memory until then.
    if w as i64 * h as i64 <= 1_000_000 { all.push(it) }
    // The bar, its island, the edges around the page and a panel or two. While a window is being resized there are new ones with every picture.
    if all.len() > 9 { all.remove(0); }
    Ok(two)
}
struct Kit {
    d2d: ID2D1Factory,
    write: IDWriteFactory,
    wic: IWICImagingFactory,
    target: ID2D1RenderTarget,
    ground: Ground,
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
            let ground = if off!("own") { Ground::plain(&d2d)? } else { Ground::own(&d2d).or_else(|_| Ground::plain(&d2d))? };
            let target = ground.target()?;
            target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let round = d2d.CreateStrokeStyle(&D2D1_STROKE_STYLE_PROPERTIES { startCap: D2D1_CAP_STYLE_ROUND, endCap: D2D1_CAP_STYLE_ROUND, dashCap: D2D1_CAP_STYLE_ROUND, lineJoin: D2D1_LINE_JOIN_ROUND, miterLimit: 10.0, ..Default::default() }, None)?;
            Ok(Kit { font: HSTRING::from(family(&write)), own: own_font(&write), d2d, write, wic, target, ground, round, fonts: RefCell::default(), laid: RefCell::default(), brush: RefCell::default() })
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
thread_local!(static KIT: RefCell<Option<Rc<Kit>>> = RefCell::default());
fn kit<T>(f: impl FnOnce(&Kit) -> T) -> T {
    let k = KIT.with(|k| k.borrow_mut().get_or_insert_with(|| Rc::new(Kit::new().expect("Direct2D"))).clone());
    f(&k)
}
/// For the address field, which only knows fonts by name.
pub fn font_name() -> HSTRING {
    // Once: it stays until Aphelion quits.
    static THERE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let mut n = 0;
    let there = *THERE.get_or_init(|| !unsafe { AddFontMemResourceEx(ui::FONT.as_ptr().cast(), ui::FONT.len() as u32, None, &mut n) }.is_invalid());
    // Here it goes by the name of its cut for small sizes. Under the other one Windows hands out Arial without a word.
    if there { HSTRING::from("Inter Variable Text") } else { kit(|k| k.font.clone()) }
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
        kit(|k| unsafe {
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
    /// From points: red, green, blue and how solid, row by row, `side` in a row and as many rows.
    pub fn points(p: &[u8], side: u32) -> Option<Icon> {
        if p.len() < (side * side * 4) as usize { return None }
        let data = p.chunks_exact(4).flat_map(|c| [c[2], c[1], c[0], c[3]]).collect();
        Some(Icon(Rc::new(Pix { w: side, h: side, data, dark: false, sized: RefCell::default() })))
    }
    fn at(&self, w: u32, h: u32) -> Option<()> {
        if (w, h) == (self.0.w, self.0.h) || self.0.sized.borrow().contains_key(&(w, h)) { return Some(()) }
        kit(|k| unsafe {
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

/// A square out of the middle of a picture in a file, `side` points wide: red, green, blue and how solid. Not on the main thread, a large one takes a while.
pub fn small_picture(path: &str, side: u32) -> Option<Vec<u8>> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let d = wic.CreateDecoderFromFilename(&HSTRING::from(path), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand).ok()?;
        let f = d.GetFrame(0).ok()?;
        let (mut w, mut h) = (0, 0);
        f.GetSize(&mut w, &mut h).ok()?;
        if w == 0 || h == 0 || w > 20000 || h > 20000 { return None }
        let k = side as f64 / w.min(h) as f64;
        let (nw, nh) = (((w as f64 * k).round() as u32).clamp(side, 8192), ((h as f64 * k).round() as u32).clamp(side, 8192));
        let s = wic.CreateBitmapScaler().ok()?;
        s.Initialize(&f, nw, nh, WICBitmapInterpolationModeFant).ok()?;
        let c = wic.CreateBitmapClipper().ok()?;
        c.Initialize(&s, &WICRect { X: ((nw - side) / 2) as i32, Y: ((nh - side) / 2) as i32, Width: side as i32, Height: side as i32 }).ok()?;
        let src = WICConvertBitmapSource(&GUID_WICPixelFormat32bppPRGBA, &c).ok()?;
        let mut out = vec![0; (side * side * 4) as usize];
        src.CopyPixels(std::ptr::null(), side * 4, &mut out).ok()?;
        Some(out)
    }
}

// ── painting ──

/// How far the shadow of a panel reaches.
const SOFT: f64 = 30.0;
/// A finished picture, in real pixels.
pub struct Canvas { pub w: i32, pub h: i32, pub dc: HDC, bmp: HBITMAP, old: HGDIOBJ, bits: *const u32 }
impl Canvas {
    pub fn paint(w: i32, h: i32, scale: f64, f: impl FnOnce(&Brush)) -> Option<Canvas> { Canvas::paint_in(w, h, scale, None, f) }
    /// Only a part of it, in real pixels. What is outside stays whatever it was.
    pub fn paint_in(w: i32, h: i32, scale: f64, part: Option<RECT>, f: impl FnOnce(&Brush)) -> Option<Canvas> {
        let made = Canvas::any(w, h)?;
        made.add(scale, part, f).then_some(made)
    }
    /// Draws this part of it anew. Whether that worked.
    pub fn add(&self, scale: f64, part: Option<RECT>, f: impl FnOnce(&Brush)) -> bool {
        let (made, w, h, dc) = (self, self.w, self.h, self.dc);
        unsafe {
            let done = kit(|k| {
                let t = &k.target;
                let on = part.map_or(RECT { left: 0, top: 0, right: w, bottom: h }, |p| RECT { left: p.left.clamp(0, w), top: p.top.clamp(0, h), right: p.right.clamp(0, w), bottom: p.bottom.clamp(0, h) });
                if on.right <= on.left || on.bottom <= on.top { return Ok(()) }
                let sheet = match &k.ground {
                    // A little larger, so that something that grows doesn't need a new one with every picture.
                    Ground::Own(c, all) => { let up = |n: i32| (n + 31) / 32 * 32; let two = sheets(c, all, up(on.right - on.left), up(on.bottom - on.top))?; c.SetTarget(&two.0); Some((c, two)) }
                    Ground::Plain(t) => { t.BindDC(dc, &on)?; None }
                };
                t.SetDpi((96.0 * scale) as f32, (96.0 * scale) as f32);
                t.BeginDraw();
                let only = part.map(|p| R { x: p.left as f64 / scale, y: p.top as f64 / scale, w: (p.right - p.left) as f64 / scale, h: (p.bottom - p.top) as f64 / scale });
                // The surface begins where the part does.
                t.SetTransform(&Matrix3x2::translation((-on.left as f64 / scale) as f32, (-on.top as f64 / scale) as f32));
                t.Clear(Some(&color((0.0, 0.0, 0.0, 0.0))));
                f(&Brush { scale, dim: Cell::new(1.0), only, light: Cell::new(None) });
                t.EndDraw(None, None)?;
                let Some((c, (from, to))) = sheet else { return Ok(()) };
                c.SetTarget(None);
                let (wide, high) = ((on.right - on.left) as usize, (on.bottom - on.top) as usize);
                to.CopyFromBitmap(None, &from, Some(&D2D_RECT_U { left: 0, top: 0, right: wide as u32, bottom: high as u32 }))?;
                let m = { took!("  painted"); to.Map(D2D1_MAP_OPTIONS_READ)? };
                let _ = GdiFlush();
                // SAFETY: the surface is at least as large as `on`, which lies inside of w times h.
                for y in 0..high {
                    std::ptr::copy_nonoverlapping(m.bits.add(y * m.pitch as usize).cast::<u32>(), (made.bits as *mut u32).add((y + on.top as usize) * w as usize + on.left as usize), wide)
                }
                to.Unmap()
            });
            // Windows has taken the surface away. The next picture begins with new tools.
            if done.is_err() { KIT.with(|k| k.take()); }
            done.is_ok()
        }
    }
    /// One of the same size that is no longer needed, with whatever is on it. Asking Windows for new memory takes longer than drawing.
    pub fn any(w: i32, h: i32) -> Option<Canvas> { kept(w, h).or_else(|| Canvas::blank(w, h)) }
    fn blank(w: i32, h: i32) -> Option<Canvas> {
        if w <= 0 || h <= 0 { return None }
        unsafe {
            let dc = CreateCompatibleDC(None);
            let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            let mut bits = std::ptr::null_mut();
            let Ok(bmp) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) else { let _ = DeleteDC(dc); return None };
            let old = SelectObject(dc, bmp.into());
            Some(Canvas { w, h, dc, bmp, old, bits: bits as *const u32 })
        }
    }
    /// Lays the line of light over this part of it.
    pub fn shine(&self, l: &ui::Light, scale: f64, on: RECT) {
        // SAFETY: the picture is w times h points, this thread is the only one that has it, and Windows is done with it.
        let all = unsafe { let _ = GdiFlush(); std::slice::from_raw_parts_mut(self.bits as *mut u32, (self.w * self.h) as usize) };
        l.over(all, self.w as usize, scale, [on.left, on.top, on.right, on.bottom].map(|v| v.max(0) as usize));
    }
    /// The soft shadow of a panel that lies at `at` in it, under everything that is there already. By hand, because drawn it is twenty
    /// layers as large as the panel, and that was most of the work for every letter you type.
    pub fn shade(&self, at: R, scale: f64) {
        // SAFETY: as in `shine`.
        let all = unsafe { let _ = GdiFlush(); std::slice::from_raw_parts_mut(self.bits as *mut u32, (self.w * self.h) as usize) };
        let (px, wide) = (1.0 / scale, self.w as usize);
        // Of the rounded shape, a bit lower than the panel.
        let q = ui::SHEET.min(at.w / 2.0).min(at.h / 2.0);
        let (cx, cy, hw, hh) = (at.x + at.w / 2.0, at.y + at.h / 2.0 + 10.0, at.w / 2.0 - q, at.h / 2.0 - q);
        for (iy, row) in all.chunks_exact_mut(wide).enumerate() {
            let dy = (((iy as f64 + 0.5) * px - cy).abs() - hh).max(0.0);
            if dy - q >= SOFT { continue }
            for (ix, p) in row.iter_mut().enumerate() {
                let a = *p >> 24;
                if a == 255 { continue }
                let dx = (((ix as f64 + 0.5) * px - cx).abs() - hw).max(0.0);
                let d = if dx == 0.0 { dy } else if dy == 0.0 { dx } else { (dx * dx + dy * dy).sqrt() } - q;
                let d = if d <= 0.0 { 0.0 } else { (d + 0.75) / SOFT };
                if d >= 1.0 { continue }
                let dark = 0.3 * (1.0 - d) * (1.0 - d);
                // Black below what is there: only how much shows through changes.
                *p = *p & 0xff_ffff | (a + ((255 - a) as f64 * dark + 0.5) as u32) << 24;
            }
        }
    }
    /// The same as `of`, on a thread of its own: Windows takes up to a tenth of a second for it, and the whole window would stand still.
    pub fn of_beside(h: HWND, round: f64, f: impl FnOnce(Option<Canvas>) + 'static) {
        type Then = Box<dyn FnOnce(Option<Canvas>)>;
        thread_local!(static THEN: RefCell<HashMap<u64, Then>> = RefCell::default());
        static TAKES: std::sync::OnceLock<std::sync::mpsc::Sender<(isize, f64, u64)>> = std::sync::OnceLock::new();
        static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        THEN.with(|t| t.borrow_mut().insert(n, Box::new(f)));
        let to = TAKES.get_or_init(|| {
            let (to, from) = std::sync::mpsc::channel::<(isize, f64, u64)>();
            std::thread::spawn(move || for (h, round, n) in from {
                let got = Canvas::of(HWND(h as _), round);
                super::on_main(move || if let Some(f) = THEN.with(|t| t.borrow_mut().remove(&n)) { f(got) });
            });
            to
        });
        to.send((h.0 as isize, round, n)).ok();
    }
    /// What a window shows right now, with round corners. Nothing when Windows only has black to give.
    pub fn of(h: HWND, round: f64) -> Option<Canvas> {
        use windows::Win32::Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow};
        let mut r = RECT::default();
        unsafe { GetClientRect(h, &mut r).ok()? };
        let c = Canvas::blank(r.right, r.bottom)?;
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
        Canvas::paint(self.w, self.h, 1.0, |_| kit(|kit| unsafe {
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
    pub fn copy_part(&self, dc: HDC, p: RECT) { took!("  copied"); unsafe { let _ = BitBlt(dc, p.left, p.top, p.right - p.left, p.bottom - p.top, Some(self.dc), p.left, p.top, SRCCOPY); } }
}
// SAFETY: whoever has it is the only one, and these are pictures in memory: Windows doesn't mind which thread uses them, one at a time.
unsafe impl Send for Canvas {}
/// The last few are kept for the next picture.
static POOL: std::sync::Mutex<Vec<ManuallyDrop<Canvas>>> = std::sync::Mutex::new(vec![]);
fn kept(w: i32, h: i32) -> Option<Canvas> {
    let mut p = POOL.lock().unwrap();
    p.iter().position(|c| (c.w, c.h) == (w, h)).map(|i| ManuallyDrop::into_inner(p.remove(i)))
}
impl Drop for Canvas {
    fn drop(&mut self) {
        let gone = {
            let mut p = POOL.lock().unwrap();
            p.push(ManuallyDrop::new(Canvas { w: self.w, h: self.h, dc: self.dc, bmp: self.bmp, old: self.old, bits: self.bits }));
            if p.len() > 6 { Some(p.remove(0)) } else { None }
        };
        if let Some(c) = gone { c.free() }
    }
}
// Copying a picture to the screen takes nothing, except while the graphics chip is busy with a page: then Windows lets it wait, up to a
// tenth of a second. So that happens on a thread of its own, and the window goes on.
enum What { Picture(Vec<RECT>, Canvas), /// The same color everywhere.
    Plain(COLORREF) }
struct Bound(isize, What);
#[derive(Default)]
struct Way { waits: Vec<Bound>, /// The window it is copying to right now.
    now: isize }
static WAY: std::sync::Mutex<Way> = std::sync::Mutex::new(Way { waits: vec![], now: 0 });
static TURN: std::sync::Condvar = std::sync::Condvar::new();
/// Puts these parts of a finished picture on a window. Never waits for it. A newer one takes the place of one that didn't get there yet.
pub fn put(h: HWND, c: Canvas, parts: Vec<RECT>) { send(h, What::Picture(parts, c)) }
pub fn fill(h: HWND, c: COLORREF) { send(h, What::Plain(c)) }
fn send(h: HWND, what: What) {
    static ON: std::sync::Once = std::sync::Once::new();
    ON.call_once(|| { std::thread::spawn(|| loop {
        let Bound(h, what) = {
            let mut w = TURN.wait_while(WAY.lock().unwrap(), |w| w.waits.is_empty()).unwrap();
            let next = w.waits.remove(0);
            w.now = next.0;
            next
        };
        // The window may be gone by now.
        unsafe {
            let to = HWND(h as _);
            let dc = GetDC(Some(to));
            if !dc.is_invalid() {
                match &what {
                    What::Picture(parts, c) => for p in parts { c.copy_part(dc, *p) },
                    What::Plain(c) => { let (b, mut all) = (CreateSolidBrush(*c), RECT::default()); let _ = GetClientRect(to, &mut all); FillRect(dc, &all, b); let _ = DeleteObject(b.into()); }
                }
                let _ = GdiFlush();
                ReleaseDC(Some(to), dc);
            }
        }
        drop(what);
        WAY.lock().unwrap().now = 0;
        TURN.notify_all();
    }); });
    let mut w = WAY.lock().unwrap();
    let old = w.waits.extract_if(.., |b| b.0 == h.0 as isize && match (&b.1, &what) {
        (What::Picture(old, _), What::Picture(new, _)) => old.iter().all(|o| new.iter().any(|n| o.left >= n.left && o.top >= n.top && o.right <= n.right && o.bottom <= n.bottom)),
        (_, What::Plain(_)) => true,
        _ => false,
    }).collect::<Vec<_>>();
    w.waits.push(Bound(h.0 as isize, what));
    drop(w);
    drop(old);
    TURN.notify_all();
}
/// Nothing older comes to this window any more. For when it is drawn right away, as while it is being resized.
pub fn clear_way(h: HWND) {
    let h = h.0 as isize;
    let mut w = WAY.lock().unwrap();
    let old = w.waits.extract_if(.., |b| b.0 == h).collect::<Vec<_>>();
    let w = TURN.wait_while(w, |w| w.now == h).unwrap();
    drop(w);
    drop(old);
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
pub fn wide(s: &str, size: f64, w: Weight) -> f64 { Brush { scale: 1.0, dim: Cell::new(1.0), only: None, light: Cell::new(None) }.width(s, size, w) }
/// Only valid inside `Canvas::paint`.
pub struct Brush { scale: f64, dim: Cell<f64>, /// Nothing outside of this shows, so it needn't be drawn.
    only: Option<R>, /// The line of light, for whoever lays it over the finished picture.
    pub light: Cell<Option<ui::Light>> }
impl Brush {
    fn out(&self, at: &R, more: f64) -> bool { self.only.is_some_and(|o| at.x - more >= o.x + o.w || at.x + at.w + more <= o.x || at.y - more >= o.y + o.h || at.y + at.h + more <= o.y) }
    /// Moves everything painted from here on.
    pub fn shift(&self, x: f64, y: f64) { kit(|k| unsafe { k.target.SetTransform(&Matrix3x2::translation(x as f32, y as f32)) }) }
    fn with(&self, c: C, f: impl FnOnce(&Kit, &ID2D1SolidColorBrush)) {
        kit(|k| unsafe {
            let c = color((c.0, c.1, c.2, c.3 * self.dim.get()));
            let b = k.brush.take().or_else(|| k.target.CreateSolidColorBrush(&c, None).ok());
            if let Some(b) = b { b.SetColor(&c); f(k, &b); *k.brush.borrow_mut() = Some(b) }
        })
    }
    fn layout(&self, s: &str, w: f64, h: f64, size: f64, weight: Weight, a: Align) -> Option<IDWriteTextLayout> {
        kit(|k| unsafe {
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
    fn lays(&self, l: &ui::Light) -> bool { self.light.set(Some(*l)); true }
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
        kit(|k| unsafe {
            let stops = [D2D1_GRADIENT_STOP { position: 0.0, color: color(from) }, D2D1_GRADIENT_STOP { position: 1.0, color: color(to) }];
            let Ok(s) = k.target.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) else { return };
            let p = |x: f64, y: f64| Vector2 { X: x as f32, Y: y as f32 };
            let ends = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: p(at.x, at.y), endPoint: if across { p(at.x + at.w, at.y) } else { p(at.x, at.y + at.h) } };
            if let Ok(b) = k.target.CreateLinearGradientBrush(&ends, None, &s) { k.target.FillRectangle(&rect(at), &b) }
        })
    }
    fn glow(&self, x: f64, y: f64, size: f64, c: C) {
        kit(|k| unsafe {
            let stop = |at: f32, a: f64| D2D1_GRADIENT_STOP { position: at, color: color((c.0, c.1, c.2, c.3 * a * self.dim.get())) };
            let Ok(s) = k.target.CreateGradientStopCollection(&[stop(0.0, 1.0), stop(0.25, 0.55), stop(0.6, 0.13), stop(1.0, 0.0)], D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) else { return };
            let mid = Vector2 { X: x as f32, Y: y as f32 };
            if let Ok(b) = k.target.CreateRadialGradientBrush(&D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES { center: mid, radiusX: size as f32, radiusY: size as f32, ..Default::default() }, None, &s) { k.target.FillEllipse(&D2D1_ELLIPSE { point: mid, radiusX: size as f32, radiusY: size as f32 }, &b) }
        })
    }
    fn clip(&self, at: R) { kit(|k| unsafe { k.target.PushAxisAlignedClip(&rect(at), D2D1_ANTIALIAS_MODE_ALIASED) }) }
    fn dim(&self, a: f64) { self.dim.set(a) }
    fn unclip(&self) { kit(|k| unsafe { k.target.PopAxisAlignedClip() }) }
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
    fn picture(&self, img: &Icon, at: R, radius: f64) {
        if self.out(&at, 1.0) { return }
        // Fills the box and crops the rest, for wide video pictures.
        let k = (at.w * self.scale / img.0.w as f64).max(at.h * self.scale / img.0.h as f64);
        let (w, h) = (((img.0.w as f64 * k).round() as u32).max(1), ((img.0.h as f64 * k).round() as u32).max(1));
        if img.at(w, h).is_none() { return }
        let sized = img.0.sized.borrow();
        let data = sized.get(&(w, h)).unwrap_or(&img.0.data);
        kit(|k| unsafe {
            let dpi = (96.0 * self.scale) as f32;
            let props = D2D1_BITMAP_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: dpi, dpiY: dpi };
            let Ok(b) = k.target.CreateBitmap(D2D_SIZE_U { width: w, height: h }, Some(data.as_ptr().cast()), w * 4, &props) else { return };
            let (dw, dh) = (w as f64 / self.scale, h as f64 / self.scale);
            let turn = Matrix3x2::translation((at.x + (at.w - dw) / 2.0) as f32, (at.y + (at.h - dh) / 2.0) as f32);
            if let Ok(b) = k.target.CreateBitmapBrush(&b, None, Some(&D2D1_BRUSH_PROPERTIES { opacity: self.dim.get() as f32, transform: turn })) { k.target.FillRoundedRectangle(&round(at, radius), &b) }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The same for the shadow of a panel, also where the panel itself is see-through.
    #[test]
    fn the_shadow_by_hand_looks_like_the_drawn_one() {
        const LAYERS: usize = 20;
        let dark = |i: usize| 0.3 * (1.0 - i as f64 / LAYERS as f64).powi(2);
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let at = R { x: 40.0, y: 40.0, w: 300.0, h: 180.0 };
            let (w, h) = ((380.0 * scale) as i32, (260.0 * scale) as i32);
            let sheet = |b: &Brush| { b.fill(at, ui::SHEET, (0.1, 0.1, 0.12, 0.9)); b.fill(at.inset(30.0), 4.0, (1.0, 1.0, 1.0, 1.0)) };
            let drawn = Canvas::paint(w, h, scale, |b| {
                for i in (0..LAYERS).rev() { let d = i as f64 * 1.5; b.fill(R { x: at.x - d, y: at.y + 10.0 - d, w: at.w + 2.0 * d, h: at.h + 2.0 * d }, ui::SHEET + d, (0.0, 0.0, 0.0, 1.0 - (1.0 - dark(i)) / (1.0 - dark(i + 1)))) }
                sheet(b)
            }).unwrap();
            let laid = Canvas::paint(w, h, scale, sheet).unwrap();
            laid.shade(at, scale);
            let of = |c: &Canvas| unsafe { let _ = GdiFlush(); std::slice::from_raw_parts(c.bits, (w * h) as usize).to_vec() };
            let off: Vec<i32> = of(&drawn).iter().zip(of(&laid)).flat_map(|(a, b)| [0, 8, 16, 24].map(|s| ((a >> s & 255) as i32 - (b >> s & 255) as i32).abs())).collect();
            let most = *off.iter().max().unwrap();
            println!("shadow {scale}: at most {most} of 255 apart, {} over 6", off.iter().filter(|d| **d > 6).count());
            assert!(most <= 12);
        }
    }
    /// The line of light is laid over the bar by hand. It has to look the way Windows drew it.
    #[test]
    fn the_light_by_hand_looks_like_the_drawn_one() {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            for (part, lit, flash) in [(0.1, 1.0, 0.0), (0.45, 1.0, 0.0), (0.8, 1.0, 0.0), (1.0, 1.0, 1.0), (1.0, 0.6, 0.1)] {
                let l = ui::Light { body: R { x: 40.0, y: 20.0, w: 260.0, h: 32.0 }, round: 16.0, part, lit, flash, spark: part * 0.6, gold: false, edge: 0.0 };
                let (w, h) = ((340.0 * scale) as i32, (72.0 * scale) as i32);
                let all = R { x: 0.0, y: 0.0, w: 400.0, h: 100.0 };
                let bed = |b: &Brush| b.fill(all, 0.0, (0.05, 0.05, 0.06, 1.0));
                let drawn = Canvas::paint(w, h, scale, |b| { bed(b); ui::light(b, &l) }).unwrap();
                let laid = Canvas::paint(w, h, scale, bed).unwrap();
                laid.shine(&l, scale, RECT { left: 0, top: 0, right: w, bottom: h });
                let of = |c: &Canvas| unsafe { let _ = GdiFlush(); std::slice::from_raw_parts(c.bits, (w * h) as usize).iter().map(|p| (p & 255) as i32).collect::<Vec<_>>() };
                let (a, b) = (of(&drawn), of(&laid));
                let off: Vec<i32> = a.iter().zip(&b).map(|(a, b)| (a - b).abs()).collect();
                let lit_up = a.iter().filter(|v| **v > 40).count().max(1);
                let (most, mean) = (off.iter().max().unwrap(), off.iter().sum::<i32>() as f64 / lit_up as f64);
                println!("{scale} {part} {flash}: at most {most} of 255 apart, {mean:.1} on average where it shines, {} over 40", off.iter().filter(|d| **d > 40).count());
                assert!(mean < 12.0 && off.iter().filter(|d| **d > 60).count() * 50 < lit_up, "{scale} {part} {flash}: {most} {mean}");
            }
        }
    }
}
