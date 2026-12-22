//! How Hush looks: the bar, suggestions, corner notes and the little player. Both the Mac and the
//! Windows version draw exactly this; each only supplies the brush.
use std::f64::consts::PI;

pub const ROW1: f64 = 42.0;
pub const BAR: f64 = 84.0;
pub const PICK: f64 = 38.0;

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct R { pub x: f64, pub y: f64, pub w: f64, pub h: f64 }
pub fn r(x: f64, y: f64, w: f64, h: f64) -> R {
    R { x, y, w: w.max(0.0), h: h.max(0.0) }
}
impl R {
    pub fn has(&self, x: f64, y: f64) -> bool { x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h }
    fn inset(&self, d: f64) -> R { r(self.x + d, self.y + d, self.w - 2.0 * d, self.h - 2.0 * d) }
    fn mid(&self, w: f64, h: f64) -> R { r(self.x + (self.w - w) / 2.0, self.y + (self.h - h) / 2.0, w, h) }
}
pub type Rgb = (f64, f64, f64);
/// Red, green, blue, opacity.
pub type C = (f64, f64, f64, f64);
pub fn white(a: f64) -> C { (1.0, 1.0, 1.0, a) }
pub fn tone(c: Rgb, a: f64) -> C { (c.0, c.1, c.2, a) }

#[derive(Clone, Copy, PartialEq)]
pub enum Align { Left, Center, Right }
#[derive(Clone, Copy, PartialEq)]
pub enum Weight { Regular, Medium, Semibold }
use Align::*;
use Weight::*;

pub trait Paint {
    fn fill(&self, at: R, radius: f64, c: C);
    fn line(&self, at: R, radius: f64, width: f64, c: C);
    /// One line, cut with "…", centered in height.
    fn text(&self, s: &str, at: R, size: f64, w: Weight, c: C, a: Align);
    fn width(&self, s: &str, size: f64, w: Weight) -> f64;
    fn shape(&self, ops: &[Op], stroke: Option<f64>, c: C);
    fn picture(&self, img: &crate::plat::Icon, at: R, radius: f64);

    /// One of Hush's own icons, `size` points wide.
    fn sign(&self, name: &str, at: R, size: f64, c: C) {
        let k = size / 20.0;
        let (x, y) = (at.x + (at.w - size) / 2.0, at.y + (at.h - size) / 2.0);
        for (filled, ops) in icon(name) {
            let ops: Vec<Op> = ops.into_iter().map(|o| o.map(|a, b| (x + a * k, y + b * k))).collect();
            self.shape(&ops, if filled { None } else { Some(1.65 * k.max(0.82)) }, c);
        }
    }
    fn letter(&self, name: &str, tint: Rgb, at: R) {
        self.fill(at, at.w * 0.28, tone(tint, 1.0));
        let l: String = name.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().collect()).unwrap_or_default();
        self.text(&l, at, at.h * 0.62, Semibold, white(0.95), Center);
    }
}

// ── icons ──

#[derive(Clone, Copy, Debug)]
pub enum Op { Move(f64, f64), Line(f64, f64), Curve([f64; 6]), Close }
impl Op {
    fn map(self, f: impl Fn(f64, f64) -> (f64, f64)) -> Op {
        match self {
            Op::Move(x, y) => { let p = f(x, y); Op::Move(p.0, p.1) }
            Op::Line(x, y) => { let p = f(x, y); Op::Line(p.0, p.1) }
            Op::Curve(c) => { let (a, b, d) = (f(c[0], c[1]), f(c[2], c[3]), f(c[4], c[5])); Op::Curve([a.0, a.1, b.0, b.1, d.0, d.1]) }
            Op::Close => Op::Close,
        }
    }
}

/// Drawn on a 20 × 20 grid. `!` fills what follows, `~` outlines it. M, L, C and Z as in SVG;
/// O circle (x y r), A arc (x y r from to, in degrees), B rounded box (x y w h r), S star (x y outer inner).
fn icon_src(name: &str) -> &'static str {
    match name {
        "back" => "M 12 4.8 L 6.8 10 L 12 15.2",
        "forward" => "M 8 4.8 L 13.2 10 L 8 15.2",
        "reload" => "A 10 10.3 5.7 15 312 M 14.7 2.9 L 14.7 6.6 L 11 6.6",
        "x" => "M 5.8 5.8 L 14.2 14.2 M 14.2 5.8 L 5.8 14.2",
        "plus" => "M 10 4.6 L 10 15.4 M 4.6 10 L 15.4 10",
        "star" => "S 10 10.4 7.4 3.3",
        "starred" => "! S 10 10.4 7.4 3.3",
        "split" => "B 3 4.4 14 11.2 2.4 M 10 4.4 L 10 15.6",
        "menu" => "! O 4.9 10 1.4 O 10 10 1.4 O 15.1 10 1.4",
        "shield" => "M 10 2.9 L 15.7 5 L 15.7 9.7 C 15.7 13.3 13.3 15.9 10 17.2 C 6.7 15.9 4.3 13.3 4.3 9.7 L 4.3 5 Z M 7.5 10 L 9.3 11.8 L 12.6 8.3",
        "shield-off" => "M 10 2.9 L 15.7 5 L 15.7 9.7 C 15.7 13.3 13.3 15.9 10 17.2 C 6.7 15.9 4.3 13.3 4.3 9.7 L 4.3 5 Z M 7.8 8 L 12.2 12.4 M 12.2 8 L 7.8 12.4",
        "key" => "O 6.9 13.1 3.1 M 9.2 10.8 L 15.8 4.2 M 13.2 6.8 L 15.6 9.2",
        "sound" => "! M 3.2 7.9 L 6 7.9 L 9.9 4.4 L 9.9 15.6 L 6 12.1 L 3.2 12.1 Z ~ A 10.2 10 2.9 -52 52 A 10.2 10 5.9 -52 52",
        "mute" => "! M 3.2 7.9 L 6 7.9 L 9.9 4.4 L 9.9 15.6 L 6 12.1 L 3.2 12.1 Z ~ M 12.9 7.9 L 17.1 12.1 M 17.1 7.9 L 12.9 12.1",
        "clock" => "O 10 10 6.6 M 10 6.2 L 10 10 L 12.6 11.7",
        "go" => "M 4.2 10 L 15.4 10 M 10.9 5.5 L 15.4 10 L 10.9 14.5",
        "search" => "O 8.9 8.9 4.9 M 12.6 12.6 L 16.2 16.2",
        "download" => "M 10 3.6 L 10 12 M 6.4 8.6 L 10 12.2 L 13.6 8.6 M 4.2 15.9 L 15.8 15.9",
        "note" => "! O 5.9 14.5 2.1 O 13.4 13 2.1 ~ M 7.9 14.4 L 7.9 5.4 L 15.4 3.9 L 15.4 12.9",
        "play" => "! M 6.6 4.3 L 15.8 10 L 6.6 15.7 Z",
        "pause" => "! B 5.4 4.4 3.4 11.2 0.9 B 11.2 4.4 3.4 11.2 0.9",
        "next" => "! M 4.8 4.9 L 12.4 10 L 4.8 15.1 Z B 13.2 4.9 1.9 10.2 0.6",
        "previous" => "! M 15.2 4.9 L 7.6 10 L 15.2 15.1 Z B 4.9 4.9 1.9 10.2 0.6",
        "lock" => "B 4.7 9 10.6 7.6 2.2 M 6.9 8.8 L 6.9 6.8 C 6.9 2.7 13.1 2.7 13.1 6.8 L 13.1 8.8",
        "hush" => "! B 2.6 3.6 2.5 12.8 1.25 B 6.8 5.6 2.5 8.8 1.25 B 11 7.4 2.5 5.2 1.25 B 15.2 8.7 2.5 2.6 1.25",
        "minimize" => "M 5 10 L 15 10",
        "maximize" => "B 5.2 5.2 9.6 9.6 1",
        "restore" => "B 4.6 7 8.4 8.4 1 M 7.2 4.6 L 14.2 4.6 C 14.9 4.6 15.4 5.1 15.4 5.8 L 15.4 12.8",
        "alert" => "O 10 10 6.8 M 10 6.4 L 10 10.6 M 10 13.3 L 10 13.4",
        _ => "",
    }
}

fn arc(out: &mut Vec<Op>, x: f64, y: f64, rad: f64, from: f64, to: f64) {
    let n = ((to - from).abs() / 90.0).ceil().max(1.0) as usize;
    let step = (to - from) / n as f64 * PI / 180.0;
    let k = 4.0 / 3.0 * (step / 4.0).tan() * rad;
    let mut a = from * PI / 180.0;
    out.push(Op::Move(x + rad * a.cos(), y + rad * a.sin()));
    for _ in 0..n {
        let b = a + step;
        out.push(Op::Curve([x + rad * a.cos() - k * a.sin(), y + rad * a.sin() + k * a.cos(), x + rad * b.cos() + k * b.sin(), y + rad * b.sin() - k * b.cos(), x + rad * b.cos(), y + rad * b.sin()]));
        a = b;
    }
}

fn icon(name: &str) -> Vec<(bool, Vec<Op>)> {
    let mut out = vec![(false, vec![])];
    let mut words = icon_src(name).split(' ');
    while let Some(w) = words.next() {
        let mut n = || words.next().and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
        let ops = &mut out.last_mut().unwrap().1;
        match w {
            "!" => out.push((true, vec![])),
            "~" => out.push((false, vec![])),
            "M" => ops.push(Op::Move(n(), n())),
            "L" => ops.push(Op::Line(n(), n())),
            "C" => ops.push(Op::Curve([n(), n(), n(), n(), n(), n()])),
            "Z" => ops.push(Op::Close),
            "A" => arc(ops, n(), n(), n(), n(), n()),
            "O" => { arc(ops, n(), n(), n(), 0.0, 360.0); ops.push(Op::Close) }
            "S" => {
                let (x, y, a, b) = (n(), n(), n(), n());
                for i in 0..10 {
                    let (t, d) = ((i as f64 * 36.0 - 90.0) * PI / 180.0, if i % 2 == 0 { a } else { b });
                    let p = (x + d * t.cos(), y + d * t.sin());
                    ops.push(if i == 0 { Op::Move(p.0, p.1) } else { Op::Line(p.0, p.1) });
                }
                ops.push(Op::Close);
            }
            "B" => {
                let (x, y, w, h, c) = (n(), n(), n(), n(), n());
                let k = c * 0.4477;
                ops.extend([Op::Move(x + c, y), Op::Line(x + w - c, y), Op::Curve([x + w - k, y, x + w, y + k, x + w, y + c]), Op::Line(x + w, y + h - c), Op::Curve([x + w, y + h - k, x + w - k, y + h, x + w - c, y + h]),
                    Op::Line(x + c, y + h), Op::Curve([x + k, y + h, x, y + h - k, x, y + h - c]), Op::Line(x, y + c), Op::Curve([x, y + k, x + k, y, x + c, y]), Op::Close]);
            }
            _ => {}
        }
    }
    out.retain(|p| !p.1.is_empty());
    out
}

// ── the bar ──

#[derive(Clone, PartialEq, Debug)]
pub enum Hit {
    Tab(u32), Close(u32), Sound(u32), Group(String), New,
    Back, Forward, Reload, Star, Split, Shield, Login, Address, Music, Downloads, Menu,
    Minimize, Maximize, Exit,
}

pub struct TabLook {
    pub id: u32,
    pub name: String,
    pub group: Option<String>,
    pub icon: Option<crate::plat::Icon>,
    pub color: Rgb,
    pub home: bool,
    pub asleep: bool,
    pub loud: bool,
    pub muted: bool,
}

#[derive(Default)]
pub struct BarLook {
    pub tabs: Vec<TabLook>,
    pub active: u32,
    pub half: Option<u32>,
    pub private: bool,
    pub accent: Rgb,
    pub tint: Option<Rgb>,
    /// Solid behind the bar, or a see-through window.
    pub glass: bool,
    /// Room for the Mac's window buttons, or for Windows' own on the right.
    pub start: f64,
    pub caption: bool,
    pub zoomed: bool,
    pub back: bool,
    pub forward: bool,
    pub loading: bool,
    pub progress: f64,
    pub web: bool,
    pub insecure: bool,
    pub starred: bool,
    pub open_shield: bool,
    pub login: bool,
    pub typing: bool,
    /// Tor: None is off, then whether it is connected.
    pub tor: Option<bool>,
    pub music: Option<bool>,
    /// Running downloads, 0 to 1; above 1 when all are done.
    pub download: Option<f64>,
}

pub const BLUE: Rgb = (0.039, 0.518, 1.0);
pub const ACCENTS: [(&str, Rgb); 6] = [("Blue", BLUE), ("Violet", (0.545, 0.42, 1.0)), ("Pink", (1.0, 0.27, 0.52)), ("Orange", (1.0, 0.5, 0.13)), ("Green", (0.17, 0.76, 0.42)), ("Silver", (0.56, 0.6, 0.67))];
pub fn accent(name: &str) -> Rgb {
    ACCENTS.iter().find(|a| a.0 == name).map_or(BLUE, |a| a.1)
}
fn group_color(name: &str) -> Rgb {
    const C: [Rgb; 8] = [(1.0, 0.35, 0.52), (0.35, 0.68, 1.0), (0.45, 0.83, 0.5), (1.0, 0.67, 0.27), (0.7, 0.53, 1.0), (0.27, 0.82, 0.83), (1.0, 0.86, 0.36), (1.0, 0.48, 0.35)];
    let known = ["Music", "Code", "School", "Shopping", "AI", "Social", "Money", "Watch"];
    C[known.iter().position(|k| *k == name).unwrap_or_else(|| name.bytes().map(usize::from).sum::<usize>() % C.len())]
}

/// Where the address text goes. Matches `bar`.
pub fn address_box(l: &BarLook, full: f64) -> R {
    let mut right = 10.0 + 34.0 * 2.0;
    right += if l.music.is_some() { 34.0 } else { 0.0 } + if l.download.is_some() { 34.0 } else { 0.0 };
    r(118.0, ROW1 + 1.0, full - 118.0 - right - 6.0, 32.0)
}

/// Draws the bar and returns what can be clicked. Later entries lie on top.
pub fn bar(p: &dyn Paint, l: &BarLook, full: f64, over: Option<&Hit>) -> Vec<(R, Hit)> {
    let hot = |h: &Hit| over == Some(h);
    let mut hits = vec![];
    let all = r(0.0, 0.0, full, BAR);
    p.fill(all, 0.0, if l.private { (0.024, 0.024, 0.03, if l.glass { 0.96 } else { 1.0 }) } else { (0.062, 0.068, 0.084, if l.glass { 0.82 } else { 1.0 }) });
    if let Some(c) = l.tint.filter(|_| !l.private) {
        p.fill(all, 0.0, tone(c, 0.15));
    }
    let blue = tone(l.accent, 1.0);

    // Row 1: groups and tabs.
    let open = l.tabs.iter().find(|t| t.id == l.active).and_then(|t| t.group.clone());
    let mut pills: Vec<(&str, usize, bool)> = vec![];
    let mut row: Vec<(Option<usize>, Option<&TabLook>)> = vec![];
    for t in &l.tabs {
        if let Some(g) = &t.group {
            match pills.iter_mut().find(|p| p.0 == g) {
                Some(p) => { p.1 += 1; p.2 |= t.loud && !t.muted }
                None => {
                    pills.push((g, 1, t.loud && !t.muted));
                    row.push((Some(pills.len() - 1), None));
                }
            }
        }
        if t.group.is_none() || t.group == open {
            row.push((None, Some(t)));
        }
    }
    const Y: f64 = 7.0;
    const H: f64 = 30.0;
    let gap = 4.0;
    let pill_w = |q: &(&str, usize, bool)| (p.width(q.0, 12.5, Medium) + p.width(&q.1.to_string(), 12.0, Medium) + 44.0).min(170.0);
    let fixed: f64 = pills.iter().map(|q| pill_w(q) + gap).sum();
    let n = row.iter().filter(|x| x.1.is_some()).count().max(1) as f64;
    let end = if l.caption { 138.0 + 16.0 } else { 10.0 };
    let tab_w = ((full - l.start - fixed - 34.0 - end) / n - gap).clamp(34.0, 216.0);
    let mut x = l.start;
    let mut plain = false;
    for (pill, tab) in &row {
        if let Some(q) = pill.map(|i| &pills[i]) {
            let at = r(x, Y, pill_w(q), H);
            let h = Hit::Group(q.0.into());
            let on = open.as_deref() == Some(q.0);
            p.fill(at, 9.0, white(if hot(&h) { 0.13 } else if on { 0.035 } else { 0.075 }));
            p.fill(r(x + 11.0, Y + 11.5, 7.0, 7.0), 3.5, tone(group_color(q.0), if on { 0.6 } else { 1.0 }));
            let nw = p.width(&q.1.to_string(), 12.0, Medium);
            p.text(q.0, r(x + 24.0, Y, at.w - nw - 41.0, H), 12.5, Medium, white(if on { 0.6 } else { 0.86 }), Left);
            if q.2 && !on {
                p.sign("sound", r(x + at.w - 25.0, Y, 18.0, H), 13.0, white(0.75));
            } else {
                p.text(&q.1.to_string(), r(x + at.w - nw - 11.0, Y, nw + 2.0, H), 12.0, Medium, white(0.5), Left);
            }
            hits.push((at, h));
            x += at.w + gap;
            plain = false;
        }
        let Some(t) = tab else { continue };
        let at = r(x, Y, tab_w, H);
        let on = t.id == l.active;
        let half = Some(t.id) == l.half;
        let hover = [Hit::Tab(t.id), Hit::Close(t.id), Hit::Sound(t.id)].iter().any(&hot);
        if on || half || hover {
            p.fill(at, 9.0, white(if on { 0.135 } else if half { 0.085 } else { 0.06 }));
            if on { p.line(at.inset(0.5), 8.5, 1.0, white(0.05)); }
        } else if plain {
            p.fill(r(x - gap / 2.0 - 0.5, Y + 8.0, 1.0, H - 16.0), 0.0, white(0.09));
        }
        plain = !(on || half || hover);
        hits.push((at, Hit::Tab(t.id)));
        let sound = t.loud || t.muted;
        let small = tab_w < 62.0;
        let mark = |at: R, size: f64| {
            if hot(&Hit::Sound(t.id)) { p.fill(at, 6.0, white(0.13)); }
            p.sign(if t.muted { "mute" } else { "sound" }, at, size, if t.muted { (1.0, 0.45, 0.42, 1.0) } else { white(0.88) });
        };
        let pic = if small { at.mid(16.0, 16.0) } else { r(x + 10.0, Y + 7.0, 16.0, 16.0) };
        if small && sound {
            mark(at.mid(22.0, 22.0), 15.0);
            hits.push((at.mid(22.0, 22.0), Hit::Sound(t.id)));
        } else if t.home {
            p.sign("hush", pic, 14.5, if on { blue } else { white(0.55) });
        } else if let Some(i) = &t.icon {
            // Black marks without a background of their own would vanish on the dark bar.
            if i.dark() { p.fill(pic.inset(-1.5), 5.0, white(0.93)) }
            p.picture(i, pic, 4.0);
        } else {
            p.letter(&t.name, t.color, pic);
        }
        if !small {
            let close = (on || hover) && tab_w >= 84.0;
            let mut right = if close { 29.0 } else { 9.0 };
            if sound {
                let s = r(x + tab_w - right - 21.0, Y + 4.0, 22.0, 22.0);
                mark(s, 14.5);
                hits.push((s, Hit::Sound(t.id)));
                right += 24.0;
            }
            p.text(&t.name, r(x + 34.0, Y, tab_w - 34.0 - right, H), 12.5, if on { Medium } else { Regular }, white(if on { 0.97 } else if t.asleep { 0.45 } else { 0.7 }), Left);
            if close {
                let c = r(x + tab_w - 26.0, Y + 5.0, 20.0, 20.0);
                let h = Hit::Close(t.id);
                if hot(&h) { p.fill(c, 6.0, white(0.15)); }
                p.sign("x", c, 13.0, white(if hot(&h) { 0.95 } else { 0.6 }));
                hits.push((c, h));
            }
        }
        x += tab_w + gap;
    }
    let mut button = |name: &str, at: R, h: Hit, size: f64, c: C| {
        if hot(&h) && c.3 > 0.3 { p.fill(at, 9.0, white(0.09)); }
        p.sign(name, at, size, c);
        hits.push((at, h));
    };
    button("plus", r(x, Y, 30.0, H), Hit::New, 16.0, white(0.7));

    // Row 2: buttons and address.
    let y = ROW1 + 1.0;
    let dim = |on: bool| white(if on { 0.8 } else { 0.22 });
    button("back", r(10.0, y, 32.0, 32.0), Hit::Back, 18.0, dim(l.back));
    button("forward", r(44.0, y, 32.0, 32.0), Hit::Forward, 18.0, dim(l.forward));
    button(if l.loading { "x" } else { "reload" }, r(78.0, y, 32.0, 32.0), Hit::Reload, 17.0, dim(true));
    let mut x = full - 10.0 - 32.0;
    button("menu", r(x, y, 32.0, 32.0), Hit::Menu, 18.0, dim(true));
    x -= 34.0;
    button("split", r(x, y, 32.0, 32.0), Hit::Split, 18.0, if l.half.is_some() { blue } else { dim(true) });
    if let Some(d) = l.download {
        x -= 34.0;
        let at = r(x, y, 32.0, 32.0);
        button("download", at, Hit::Downloads, 16.5, if d > 1.0 { blue } else { dim(true) });
        if d <= 1.0 {
            let mut ring = vec![];
            arc(&mut ring, x + 16.0, y + 16.0, 13.5, -90.0, -90.0 + 360.0 * d.clamp(0.03, 1.0));
            p.shape(&ring, Some(2.0), blue);
        }
    }
    if let Some(on) = l.music {
        x -= 34.0;
        button("note", r(x, y, 32.0, 32.0), Hit::Music, 17.0, if on { blue } else { dim(true) });
    }
    let a = address_box(l, full);
    p.fill(a, 11.0, white(if l.typing { 0.1 } else if hot(&Hit::Address) { 0.095 } else { 0.065 }));
    if l.typing {
        p.line(a.inset(0.75), 10.25, 1.5, blue);
    } else {
        p.line(a.inset(0.5), 10.5, 1.0, white(0.04));
    }
    hits.push((a, Hit::Address));
    if l.typing {
        p.sign("search", r(a.x + 7.0, y, 24.0, 32.0), 15.5, white(0.5));
    } else if l.web {
        let mut small = |name: &str, x: f64, h: Hit, c: C| {
            let at = r(x, y + 3.0, 28.0, 26.0);
            if hot(&h) { p.fill(at, 8.0, white(0.1)); }
            p.sign(name, at, 16.0, c);
            hits.push((at, h));
        };
        small(if l.open_shield { "shield-off" } else { "shield" }, a.x + 4.0, Hit::Shield, if l.open_shield { (1.0, 0.65, 0.3, 1.0) } else { white(0.6) });
        if !l.private {
            small(if l.starred { "starred" } else { "star" }, a.x + a.w - 32.0, Hit::Star, if l.starred { blue } else { white(0.5) });
        }
        if l.login {
            small("key", a.x + a.w - 62.0, Hit::Login, blue);
        }
        if l.insecure {
            p.text("Not secure", r(a.x + 38.0, y, 90.0, 32.0), 12.0, Medium, (1.0, 0.65, 0.3, 1.0), Left);
        }
    }
    if let Some(on) = l.tor.filter(|_| !l.typing) {
        p.text(if on { "Location hidden" } else { "Connecting to Tor" }, r(a.x + a.w - 152.0, y, 140.0, 32.0), 12.0, Medium, if on { blue } else { white(0.6) }, Right);
    }
    if l.loading {
        p.fill(r(0.0, BAR - 1.0, full, 1.0), 0.0, white(0.06));
        p.fill(r(0.0, BAR - 2.5, full * l.progress.clamp(0.04, 1.0), 2.5), 1.25, blue);
    } else {
        p.fill(r(0.0, BAR - 1.0, full, 1.0), 0.0, white(0.07));
    }
    if l.caption { hits.extend(caption(p, full, l.zoomed, over)) }
    hits
}
/// From spots spread over an icon (red, green, blue, opacity): a dark mark on a see-through background.
pub fn is_dark(spots: impl Iterator<Item = [f64; 4]>) -> bool {
    let (mut n, mut solid, mut light) = (0.0, 0.0, 0.0);
    for [r, g, b, a] in spots { n += 1.0; solid += a; light += a * (0.3 * r + 0.59 * g + 0.11 * b); }
    solid > 0.0 && solid < n * 0.9 && light / solid < 0.27
}
/// Windows' own buttons, which Hush draws itself there.
pub fn caption(p: &dyn Paint, full: f64, zoomed: bool, over: Option<&Hit>) -> Vec<(R, Hit)> {
    [("minimize", Hit::Minimize), (if zoomed { "restore" } else { "maximize" }, Hit::Maximize), ("x", Hit::Exit)].into_iter().enumerate().map(|(i, (name, h))| {
        let at = r(full - 138.0 + 46.0 * i as f64, 0.0, 46.0, 36.0);
        if over == Some(&h) { p.fill(at, 0.0, if h == Hit::Exit { (0.77, 0.17, 0.11, 1.0) } else { white(0.1) }); }
        p.sign(name, at, 15.0, white(0.9));
        (at, h)
    }).collect()
}

// ── suggestions, notes, player ──

fn sheet(p: &dyn Paint, b: R, radius: f64) {
    p.fill(b, radius, (0.098, 0.108, 0.135, 1.0));
    p.line(b.inset(0.5), radius - 0.5, 1.0, white(0.13));
}

pub fn drop_height(n: usize) -> f64 { n as f64 * PICK + 12.0 }
/// `rows`: text, note on the right, icon name.
pub fn drop(p: &dyn Paint, rows: &[(String, String, &'static str)], picked: Option<usize>, accent: Rgb, w: f64) {
    sheet(p, r(0.0, 0.0, w, drop_height(rows.len())), 14.0);
    for (i, (title, side, sign)) in rows.iter().enumerate() {
        let y = 6.0 + i as f64 * PICK;
        let on = picked == Some(i);
        if on { p.fill(r(6.0, y, w - 12.0, PICK), 9.0, tone(accent, 1.0)); }
        p.sign(sign, r(16.0, y, 18.0, PICK), 16.0, white(if on { 0.95 } else { 0.55 }));
        let sw = p.width(side, 12.5, Regular).min(240.0);
        p.text(title, r(46.0, y, w - sw - 84.0, PICK), 13.5, Regular, white(0.95), Left);
        p.text(side, r(w - sw - 20.0, y, sw + 4.0, PICK), 12.5, Regular, white(if on { 0.85 } else { 0.5 }), Left);
    }
}

pub const NOTE: (f64, f64) = (372.0, 118.0);
fn note_buttons(p: &dyn Paint, names: &[&str]) -> Vec<R> {
    let mut x = 18.0;
    names.iter().map(|n| {
        let w = p.width(n, 13.0, Medium) + 28.0;
        x += w + 8.0;
        r(x - w - 8.0, 72.0, w, 30.0)
    }).collect()
}
pub fn note(p: &dyn Paint, title: &str, sub: &str, names: &[&str], accent: Rgb) -> Vec<R> {
    sheet(p, r(0.0, 0.0, NOTE.0, NOTE.1), 16.0);
    p.text(title, r(18.0, 14.0, NOTE.0 - 36.0, 22.0), 14.0, Semibold, white(0.96), Left);
    p.text(sub, r(18.0, 38.0, NOTE.0 - 36.0, 20.0), 13.0, Regular, white(0.62), Left);
    let at = note_buttons(p, names);
    for (i, (b, n)) in at.iter().zip(names).enumerate() {
        p.fill(*b, 9.0, if i == 0 { tone(accent, 1.0) } else { white(0.09) });
        p.text(n, *b, 13.0, Medium, white(0.97), Center);
    }
    at
}

pub struct Song<'a> { pub title: &'a str, pub artist: &'a str, pub art: Option<&'a crate::plat::Icon>, pub playing: bool, pub muted: bool, pub next: bool, pub prev: bool }
pub const PLAYER: (f64, f64) = (340.0, 150.0);
/// The names match what the page script and the home screen use.
pub fn player(p: &dyn Paint, s: &Song, accent: Rgb) -> Vec<(R, &'static str)> {
    let (w, h) = PLAYER;
    sheet(p, r(0.0, 0.0, w, h), 18.0);
    let art = r(16.0, 16.0, 60.0, 60.0);
    match s.art {
        Some(i) => p.picture(i, art, 13.0),
        None => { p.fill(art, 13.0, white(0.08)); p.sign("note", art, 26.0, white(0.7)) }
    }
    p.text(s.title, r(90.0, 22.0, w - 108.0, 24.0), 14.5, Semibold, white(0.97), Left);
    p.text(s.artist, r(90.0, 46.0, w - 108.0, 20.0), 13.0, Regular, white(0.6), Left);
    let mut hits = vec![(r(0.0, 0.0, w, 84.0), "show")];
    let y = 92.0;
    let main = r(w / 2.0 - 21.0, y, 42.0, 42.0);
    p.fill(main, 21.0, tone(accent, 1.0));
    p.sign(if s.playing { "pause" } else { "play" }, main, 20.0, white(1.0));
    hits.push((main, "toggle"));
    for (on, name, sign, x) in [(s.prev, "prev", "previous", w / 2.0 - 71.0), (s.next, "next", "next", w / 2.0 + 35.0), (true, "mute", if s.muted { "mute" } else { "sound" }, w - 54.0)] {
        let at = r(x, y + 3.0, 36.0, 36.0);
        if name == "mute" { p.fill(at, 11.0, white(0.07)); }
        p.sign(sign, at, 18.0, if name == "mute" && s.muted { (1.0, 0.45, 0.42, 1.0) } else { white(if on { 0.92 } else { 0.22 }) });
        if on { hits.push((at, name)); }
    }
    hits
}

pub fn locked(p: &dyn Paint, w: f64, h: f64, accent: Rgb, how: &str) {
    p.fill(r(0.0, 0.0, w, h), 0.0, (0.02, 0.022, 0.028, 1.0));
    let m = h / 2.0;
    p.sign("lock", r(0.0, m - 78.0, w, 60.0), 46.0, tone(accent, 1.0));
    p.text("This window is locked", r(0.0, m + 2.0, w, 28.0), 19.0, Semibold, white(0.96), Center);
    p.text(how, r(0.0, m + 32.0, w, 22.0), 13.5, Regular, white(0.6), Center);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_icon_has_a_shape_inside_its_grid() {
        for n in ["back", "forward", "reload", "x", "plus", "star", "starred", "split", "menu", "shield", "shield-off", "key", "sound", "mute", "clock", "go", "search", "download", "note", "play", "pause", "next", "previous", "lock", "hush", "minimize", "maximize", "restore", "alert"] {
            let i = icon(n);
            assert!(!i.is_empty(), "{n}");
            for o in i.iter().flat_map(|p| &p.1) {
                let xs: &[f64] = match o { Op::Move(x, y) | Op::Line(x, y) => &[*x, *y], Op::Curve(c) => c, Op::Close => &[] };
                assert!(xs.iter().all(|v| (0.0..=20.0).contains(v)), "{n} {o:?}");
            }
        }
    }
}
