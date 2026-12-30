//! Linux's brush for `ui`: Cairo draws, and Pango sets the words.
use crate::ui::{self, Align, C, Op, Paint, R, Weight};
use gtk4::prelude::*;
use gtk4::{cairo, gdk, gdk_pixbuf, glib, pango};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::f64::consts::{FRAC_PI_2, PI};

// ── pictures ──

/// A small picture, its points already multiplied by how solid they are, the way Cairo wants them.
#[derive(Clone)]
pub struct Icon(cairo::ImageSurface, bool);
impl Icon {
    pub fn new(data: &[u8]) -> Option<Icon> {
        let l = gdk_pixbuf::PixbufLoader::new();
        // An SVG says how large it wants to be, and that can be a single point.
        l.connect_size_prepared(|l, w, h| if w.max(h) < 32 && w > 0 && h > 0 && l.format().is_some_and(|f| f.is_scalable()) { let k = 64.0 / w.max(h) as f64; l.set_size((w as f64 * k).ceil() as i32, (h as f64 * k).ceil() as i32) });
        let wrote = l.write(data);
        // It has to be closed either way.
        let closed = l.close();
        wrote.ok().and(closed.ok())?;
        Icon::of(&l.pixbuf()?)
    }
    fn of(p: &gdk_pixbuf::Pixbuf) -> Option<Icon> {
        const MOST: i32 = 1400;
        let (w, h) = (p.width(), p.height());
        if w < 1 || h < 1 { return None }
        let small = if w.max(h) > MOST { let k = MOST as f64 / w.max(h) as f64; p.scale_simple(((w as f64 * k) as i32).max(1), ((h as f64 * k) as i32).max(1), gdk_pixbuf::InterpType::Bilinear)? } else { p.clone() };
        let (w, h, n, row) = (small.width() as usize, small.height() as usize, small.n_channels() as usize, small.rowstride() as usize);
        let bytes = small.read_pixel_bytes();
        let at = |x: usize, y: usize| { let i = y * row + x * n; [bytes[i], bytes[i + 1], bytes[i + 2], if n > 3 { bytes[i + 3] } else { 255 }] };
        let dark = ui::is_dark((0..144).map(|i| at(w * (2 * (i % 12) + 1) / 24, h * (2 * (i / 12) + 1) / 24).map(|v| v as f64 / 255.0)));
        surface(w, h, at).map(|s| Icon(s, dark))
    }
    pub fn dark(&self) -> bool { self.1 }
    /// From points: red, green, blue and how solid, row by row, `side` in a row and as many rows.
    pub fn points(p: &[u8], side: u32) -> Option<Icon> {
        let n = side as usize;
        if n == 0 || p.len() < n * n * 4 { return None }
        surface(n, n, |x, y| { let i = (y * n + x) * 4; [p[i], p[i + 1], p[i + 2], p[i + 3]] }).map(|s| Icon(s, false))
    }
}
fn surface(w: usize, h: usize, at: impl Fn(usize, usize) -> [u8; 4]) -> Option<cairo::ImageSurface> {
    let mut s = cairo::ImageSurface::create(cairo::Format::ARgb32, w as i32, h as i32).ok()?;
    let row = s.stride() as usize;
    {
        let mut d = s.data().ok()?;
        for y in 0..h {
            for x in 0..w {
                let [r, g, b, a] = at(x, y).map(|v| v as u32);
                let less = |v: u32| (v * a + 127) / 255;
                let i = y * row + x * 4;
                d[i..i + 4].copy_from_slice(&(a << 24 | less(r) << 16 | less(g) << 8 | less(b)).to_ne_bytes());
            }
        }
    }
    Some(s)
}
/// A square out of the middle of a picture in a file, `side` points wide: red, green, blue and how solid. Not on the main thread, a large one takes a while.
pub fn small_picture(path: &str, side: u32) -> Option<Vec<u8>> {
    let p = gdk_pixbuf::Pixbuf::from_file(path).ok()?;
    // Turned the way the camera was held.
    let p = p.apply_embedded_orientation().unwrap_or(p);
    let (w, h, n) = (p.width(), p.height(), p.width().min(p.height()));
    if n < 1 { return None }
    let p = p.new_subpixbuf((w - n) / 2, (h - n) / 2, n, n).scale_simple(side as i32, side as i32, gdk_pixbuf::InterpType::Hyper)?;
    let (n, row, side) = (p.n_channels() as usize, p.rowstride() as usize, side as usize);
    let bytes = p.read_pixel_bytes();
    let mut out = Vec::with_capacity(side * side * 4);
    for y in 0..side { for x in 0..side { let i = y * row + x * n; out.extend_from_slice(&[bytes[i], bytes[i + 1], bytes[i + 2], if n > 3 { bytes[i + 3] } else { 255 }]) } }
    Some(out)
}

/// What a page looked like, for the moment it slides away.
pub struct Canvas(pub gdk::Texture);

// ── words ──

/// Aphelion brings its own font. It has to be known before anything asks which fonts there are.
pub fn own_font() {
    #[link(name = "fontconfig")]
    unsafe extern "C" { fn FcConfigAppFontAddFile(config: *mut std::ffi::c_void, file: *const std::ffi::c_char) -> std::ffi::c_int; }
    let at = crate::store::data_dir().join("InterVariable.ttf");
    if at.metadata().map_or(true, |m| m.len() != ui::FONT.len() as u64) && let Err(e) = std::fs::write(&at, ui::FONT) { eprintln!("aphelion: font: {e}") }
    use std::os::unix::ffi::OsStrExt;
    let Ok(p) = std::ffi::CString::new(at.as_os_str().as_bytes()) else { return };
    // SAFETY: it reads the name and keeps a copy. Without a set of its own it takes the one everything here uses.
    if unsafe { FcConfigAppFontAddFile(std::ptr::null_mut(), p.as_ptr()) } == 0 { eprintln!("aphelion: font: {} can't be used", at.display()) }
}
pub const FAMILY: &str = "Inter Variable, Inter, Cantarell, Noto Sans, sans-serif";
pub fn font(size: f64, w: Weight) -> pango::FontDescription {
    let mut d = pango::FontDescription::new();
    d.set_family(FAMILY);
    d.set_weight(match w { Weight::Regular => pango::Weight::Normal, Weight::Medium => pango::Weight::Medium, Weight::Semibold => pango::Weight::Semibold });
    d.set_variations(Some(&format!("wght={},opsz={}", w.number(), ui::optical(size))));
    d.set_absolute_size(size * pango::SCALE as f64);
    d
}
/// How high a capital is, for a letter of size 1.
const CAP: f64 = 1490.0 / 2048.0;

type Key = (String, u32, u8, i32);
/// The words that were set last, for one scale of the screen.
struct Type { scale: f64, context: pango::Context, fonts: HashMap<(u32, u8), pango::FontDescription>, set: HashMap<Key, (pango::Layout, f64, f64)> }
thread_local!(static TYPE: RefCell<Option<Type>> = const { RefCell::new(None) });
impl Type {
    fn new(scale: f64) -> Type {
        let context = pangocairo::FontMap::default().create_context();
        let mut o = cairo::FontOptions::new().expect("font options");
        // Letters stand where they belong and not on whole points, so words look the same at every size.
        o.set_hint_style(cairo::HintStyle::None);
        o.set_hint_metrics(cairo::HintMetrics::Off);
        o.set_antialias(cairo::Antialias::Gray);
        pangocairo::functions::context_set_font_options(&context, Some(&o));
        context.set_round_glyph_positions(false);
        let m = pango::Matrix::new(scale, 0.0, 0.0, scale, 0.0, 0.0);
        context.set_matrix(Some(&m));
        Type { scale, context, fonts: HashMap::new(), set: HashMap::new() }
    }
    /// The words, how wide they are, and how far down their line is. `most`: cut to so many points, or 0.
    fn set(&mut self, s: &str, size: f64, w: Weight, most: f64) -> (pango::Layout, f64, f64) {
        let (big, heavy) = ((size * 10.0).round() as u32, w as u8);
        let key = (s.to_string(), big, heavy, (most * 4.0) as i32);
        if let Some(l) = self.set.get(&key) { return l.clone() }
        if self.set.len() > 900 { self.set.clear() }
        let l = pango::Layout::new(&self.context);
        l.set_font_description(Some(self.fonts.entry((big, heavy)).or_insert_with(|| font(size, w))));
        l.set_single_paragraph_mode(true);
        l.set_text(s);
        if most > 0.0 { l.set_ellipsize(pango::EllipsizeMode::End); l.set_width((most * pango::SCALE as f64) as i32) }
        let k = pango::SCALE as f64;
        let all = (l.clone(), l.extents().1.width() as f64 / k, l.baseline() as f64 / k);
        self.set.insert(key, all.clone());
        all
    }
}
fn typed<T>(scale: f64, f: impl FnOnce(&mut Type) -> T) -> T {
    TYPE.with_borrow_mut(|t| {
        if t.as_ref().is_none_or(|t| t.scale != scale) { *t = Some(Type::new(scale)) }
        f(t.as_mut().expect("just made"))
    })
}
thread_local!(static SCALE: Cell<f64> = const { Cell::new(1.0) });
/// How wide words are, also while nothing is being drawn.
pub fn wide(s: &str, size: f64, w: Weight) -> f64 { if s.is_empty() { 0.0 } else { typed(SCALE.get(), |t| t.set(s, size, w, 0.0).1).ceil() } }

// ── the brush ──

pub struct Brush<'a> { c: &'a cairo::Context, dim: Cell<f64> }
impl<'a> Brush<'a> {
    /// `scale`: how many points of the screen one of ours is.
    pub fn new(c: &'a cairo::Context, scale: f64) -> Brush<'a> { SCALE.set(scale); Brush { c, dim: Cell::new(1.0) } }
    fn ink(&self, c: C) { self.c.set_source_rgba(c.0, c.1, c.2, c.3 * self.dim.get()) }
    fn round(&self, at: R, radius: f64) {
        let (c, q) = (self.c, radius.min(at.w / 2.0).min(at.h / 2.0));
        c.new_path();
        if q <= 0.0 { return c.rectangle(at.x, at.y, at.w, at.h) }
        let (x, y) = (at.x + at.w, at.y + at.h);
        c.arc(x - q, at.y + q, q, -FRAC_PI_2, 0.0);
        c.arc(x - q, y - q, q, 0.0, FRAC_PI_2);
        c.arc(at.x + q, y - q, q, FRAC_PI_2, PI);
        c.arc(at.x + q, at.y + q, q, PI, 1.5 * PI);
        c.close_path();
    }
    fn done(&self, r: Result<(), cairo::Error>) { if let Err(e) = r && cfg!(feature = "drive") { println!("cairo: {e}") } }
}
impl Paint for Brush<'_> {
    fn fill(&self, at: R, radius: f64, c: C) {
        if at.w <= 0.0 || at.h <= 0.0 { return }
        self.ink(c);
        self.round(at, radius);
        self.done(self.c.fill());
    }
    fn line(&self, at: R, radius: f64, width: f64, c: C) {
        self.ink(c);
        self.round(at, radius);
        self.c.set_line_width(width);
        self.done(self.c.stroke());
    }
    fn text(&self, s: &str, at: R, size: f64, w: Weight, c: C, a: Align) {
        if s.is_empty() || at.w <= 0.0 { return }
        let scale = SCALE.get();
        let (l, wide, down) = typed(scale, |t| { let l = t.set(s, size, w, 0.0); if l.1 > at.w + 0.6 { t.set(s, size, w, at.w) } else { l } });
        let x = match a { Align::Left => at.x, Align::Center => at.x + (at.w - wide) / 2.0, Align::Right => at.x + at.w - wide };
        // Capitals stand exactly in the middle, on whole points of the screen.
        let base = ((at.y + at.h / 2.0 + size * CAP / 2.0) * scale + 0.25).round() / scale;
        self.ink(c);
        self.c.move_to(x, base - down);
        pangocairo::functions::show_layout(self.c, &l);
    }
    fn width(&self, s: &str, size: f64, w: Weight) -> f64 { wide(s, size, w) }
    fn fade(&self, at: R, from: C, to: C, across: bool) {
        let g = if across { cairo::LinearGradient::new(at.x, 0.0, at.x + at.w, 0.0) } else { cairo::LinearGradient::new(0.0, at.y, 0.0, at.y + at.h) };
        let k = self.dim.get();
        g.add_color_stop_rgba(0.0, from.0, from.1, from.2, from.3 * k);
        g.add_color_stop_rgba(1.0, to.0, to.1, to.2, to.3 * k);
        self.done(self.c.set_source(&g));
        self.round(at, 0.0);
        self.done(self.c.fill());
    }
    fn clip(&self, at: R) {
        self.done(self.c.save());
        self.round(at, 0.0);
        self.c.clip();
    }
    fn unclip(&self) { self.done(self.c.restore()) }
    fn dim(&self, a: f64) { self.dim.set(a) }
    fn shape(&self, ops: &[Op], stroke: Option<f64>, c: C) {
        self.c.new_path();
        for o in ops {
            match *o {
                Op::Move(x, y) => self.c.move_to(x, y),
                Op::Line(x, y) => self.c.line_to(x, y),
                Op::Curve(k) => self.c.curve_to(k[0], k[1], k[2], k[3], k[4], k[5]),
                Op::Close => self.c.close_path(),
            }
        }
        self.ink(c);
        match stroke {
            Some(w) => {
                self.c.set_line_width(w);
                self.c.set_line_cap(cairo::LineCap::Round);
                self.c.set_line_join(cairo::LineJoin::Round);
                self.done(self.c.stroke());
            }
            None => self.done(self.c.fill()),
        }
    }
    fn picture(&self, img: &Icon, at: R, radius: f64) {
        if at.w <= 0.0 || at.h <= 0.0 { return }
        let c = self.c;
        self.done(c.save());
        self.round(at, radius);
        c.clip();
        let (w, h) = (img.0.width() as f64, img.0.height() as f64);
        // Fills the box and crops the rest, for wide video pictures.
        let k = (at.w / w).max(at.h / h);
        c.translate(at.x + (at.w - w * k) / 2.0, at.y + (at.h - h * k) / 2.0);
        c.scale(k, k);
        self.done(c.set_source_surface(&img.0, 0.0, 0.0));
        c.source().set_filter(cairo::Filter::Good);
        // At its edge it would mix with nothing.
        c.source().set_extend(cairo::Extend::Pad);
        self.done(c.paint_with_alpha(self.dim.get()));
        self.done(c.restore());
    }
}

// ── what a part of the window keeps of itself ──

/// What was drawn last, so a change only costs what it touches.
#[derive(Default)]
pub struct Sheet { kept: RefCell<Option<(cairo::ImageSurface, f64, (i32, i32))>>, shown: RefCell<Option<gdk::MemoryTexture>>, dirty: RefCell<Vec<R>>, all: Cell<bool> }
impl Sheet {
    pub fn again(&self) { self.all.set(true); self.dirty.borrow_mut().clear() }
    pub fn again_in(&self, at: R) { if !self.all.get() { let mut d = self.dirty.borrow_mut(); if !d.contains(&at) { d.push(at) } } }
    /// Draws what has changed, and hands over how it looks now. `size` in our points.
    pub fn look(&self, size: (f64, f64), scale: f64, paint: impl FnOnce(&Brush)) -> Option<gdk::MemoryTexture> {
        let (w, h) = (((size.0 * scale).round() as i32).max(1), ((size.1 * scale).round() as i32).max(1));
        let mut kept = self.kept.borrow_mut();
        if kept.as_ref().is_none_or(|k| k.1 != scale || k.2 != (w, h)) {
            *kept = Some((cairo::ImageSurface::create(cairo::Format::ARgb32, w, h).ok()?, scale, (w, h)));
            self.all.set(true);
        }
        let s = &kept.as_ref()?.0;
        let (all, parts) = (self.all.replace(false), self.dirty.take());
        if all || !parts.is_empty() {
            {
                let c = cairo::Context::new(s).ok()?;
                if !all {
                    // Whole points of the screen, or a thin line of the old picture would stay around it.
                    for p in &parts {
                        let (x, y) = ((p.x * scale).floor() - 1.0, (p.y * scale).floor() - 1.0);
                        c.rectangle(x, y, ((p.x + p.w) * scale).ceil() + 1.0 - x, ((p.y + p.h) * scale).ceil() + 1.0 - y);
                    }
                    c.clip();
                }
                c.set_operator(cairo::Operator::Clear);
                c.paint().ok()?;
                c.set_operator(cairo::Operator::Over);
                c.scale(scale, scale);
                paint(&Brush::new(&c, scale));
            }
            s.flush();
            let mut bytes = None;
            s.with_data(|d| bytes = Some(glib::Bytes::from(d))).ok()?;
            let how = if cfg!(target_endian = "little") { gdk::MemoryFormat::B8g8r8a8Premultiplied } else { gdk::MemoryFormat::A8r8g8b8Premultiplied };
            *self.shown.borrow_mut() = Some(gdk::MemoryTexture::new(w, h, how, &bytes?, s.stride() as usize));
        }
        self.shown.borrow().clone()
    }
}
