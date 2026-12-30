//! Your bookmarks: one thin row under the address, or a part of the sidebar that folds up. What doesn't fit is in a menu at the end.
//! While you hold one, the others make room for it. Nothing is written down before you let go.
use super::{Align::*, Weight::*, *};
use crate::marks::Which;

/// How much higher the bar is with the row in it.
pub const MARKS: f64 = 31.0;
const HIGH: f64 = 26.0;
const TOP: f64 = BAR - 1.0;
/// No name is wider than this, and what stands around it: air, the picture, air, and air again.
const NAME: f64 = 128.0;
const AROUND: (f64, f64, f64) = (9.0, 16.0, 7.0);
const GAP: f64 = 2.0;
/// The button for the rest of them, and the room that opens for a page from somewhere else.
const MORE: f64 = 30.0;
const GUEST: f64 = 112.0;
/// A line of them in the sidebar, and how many there can be at once.
const LINE: f64 = 32.0;
const LINES: usize = 6;

/// A bookmark or a folder as the bar shows it.
#[derive(Clone)]
pub struct MarkLook { pub which: Which, pub name: String, pub icon: Option<crate::plat::Icon> }
/// Where it goes when you let go: before this one, at the end, or into a folder.
#[derive(Clone, PartialEq, Debug)]
pub enum Aim { Before(Option<Which>), Into(i64) }
/// What you hold over them. `which`: one of them, or none when it is a page from somewhere else. `at`: how far along the mouse is, and `grab`
/// what part of it lies before that. `off`: too far away from them to mean anything.
#[derive(Clone, PartialEq, Debug)]
pub struct Lifted { pub which: Option<Which>, pub at: f64, pub grab: f64, pub off: bool }
#[derive(Default)]
pub struct Moves {
    seen: RefCell<HashMap<Which, (f64, f64)>>,
    /// Measuring words takes longer than drawing them.
    wide: RefCell<HashMap<String, f64>>,
    pub hand: RefCell<Option<Lifted>>,
    pub aim: RefCell<Option<Aim>>,
    /// How many of them can be seen. The menu at the end has the others.
    pub fits: Cell<usize>,
}
impl Moves { pub fn forget(&self) { self.seen.take(); self.hand.take(); self.aim.take(); } }

/// How high the bar at the top is.
pub fn tall(l: &BarLook) -> f64 { if l.marks.is_some() && !l.alone { BAR + MARKS } else { BAR } }

/// Each of them with where it begins and how long it is, without the one you hold. `rest`: the first that can't be seen.
fn aim(spots: &[(&Which, f64, f64)], at: f64, rest: Option<&Which>) -> Aim {
    for (w, from, long) in spots {
        // The middle of a folder is the folder, its ends are beside it.
        if let Which::Folder(id) = w && at > from + long * 0.25 && at < from + long * 0.75 { return Aim::Into(*id) }
        if at < from + long / 2.0 { return Aim::Before(Some((*w).clone())) }
    }
    Aim::Before(rest.cloned())
}
/// How many of them fit, one after the other. The button for the others needs room only when there are others.
fn fits(long: &[f64], room: f64) -> usize {
    let n = |room: f64| { let mut x = 0.0; long.iter().take_while(|w| { x += **w + GAP; x - GAP <= room }).count() };
    let all = n(room);
    if all == long.len() { all } else { n(room - MORE) }
}

/// Where each one belongs now that you hold this, and what would happen. `guest`: the room for a page from somewhere else.
fn stand<'a>(all: &[(&'a Which, f64)], from: f64, hand: Option<&Lifted>, rest: Option<&Which>, guest: f64) -> (Vec<(&'a Which, f64, f64)>, Option<Aim>) {
    let own = hand.and_then(|h| h.which.as_ref()).and_then(|w| all.iter().position(|q| q.0 == w));
    let (mut x, mut spots) = (from, vec![]);
    for (i, (w, long)) in all.iter().enumerate() { if Some(i) != own { spots.push((*w, x, *long)); x += long + GAP } }
    let Some(h) = hand else { return (spots, None) };
    let long = own.map_or(guest, |i| all[i].1);
    // The middle of what you hold counts, wherever you took it.
    let to = (!h.off).then(|| aim(&spots, h.at + (0.5 - h.grab) * long, rest));
    let i = match &to { Some(Aim::Before(w)) => w.as_ref().and_then(|w| spots.iter().position(|q| q.0 == w)).unwrap_or(spots.len()), Some(Aim::Into(_)) => usize::MAX, None => own.unwrap_or(usize::MAX) };
    for q in spots.iter_mut().skip(i) { q.1 += long + GAP }
    (spots, to)
}

struct Pen<'a> { p: &'a dyn Paint, l: &'a BarLook, m: &'a Motion, over: Option<&'a Hit> }
impl Pen<'_> {
    fn wide(&self, name: &str) -> f64 {
        if name.is_empty() { return AROUND.0 * 2.0 + AROUND.1 }
        let mut all = self.m.marks.wide.borrow_mut();
        if all.len() > 600 { all.clear() }
        let w = *all.entry(name.into()).or_insert_with(|| self.p.width(name, 12.5, Medium));
        (AROUND.0 + AROUND.1 + AROUND.2 + w.min(NAME) + AROUND.0 + 1.0).ceil()
    }
    /// Glides to where it belongs. Something new is there at once.
    fn glide(&self, w: &Which, to: f64) -> f64 {
        let mut all = self.m.marks.seen.borrow_mut();
        let (mut x, mut v) = all.get(w).copied().unwrap_or((to, 0.0));
        if self.m.still.get() { (x, v) = (to, 0.0) } else {
            swing(&mut x, &mut v, to, (620.0, 0.84), self.m.dt.get());
            if (x - to).abs() < 0.3 && v.abs() < 6.0 { (x, v) = (to, 0.0) } else { self.m.moving.set(true) }
        }
        all.insert(w.clone(), (x, v));
        x
    }
    /// What you hold, over a folder that it would go into: then it is only its picture, so you can read where it goes.
    fn small(&self, into: bool) -> f64 { self.m.ease(&self.m.lift, &Slot::Group(0, "bookmark".into()), into as u8 as f64, 0.0, 22.0) }
    fn one(&self, q: &MarkLook, at: R, held: bool, into: bool) {
        let (p, h, round) = (self.p, Hit::Mark(q.which.clone()), if self.l.beside { 10.0 } else { at.h / 2.0 });
        let (glow, press) = (self.m.lit(&h, self.over), self.m.act(&h, self.over).press.0.clamp(-1.0, 1.0));
        let body = at.inset(if held { -0.8 } else { 0.8 * press });
        if held {
            // It comes off the bar a little, so it throws a shadow.
            for d in [3.0, 2.0, 1.0] { p.fill(r(at.x - d, at.y + 1.0 - d * 0.5, at.w + 2.0 * d, at.h + d * 1.5), round + d, (0.0, 0.0, 0.0, 0.11)) }
            p.fill(body, round + 0.8, (0.15, 0.153, 0.162, 1.0));
        } else if into { p.fill(at, round, tone(self.l.accent, 0.3)); p.line(at.inset(0.5), round - 0.5, 1.0, tone(self.l.accent, 0.9)) }
        else if glow > 0.0 { p.fill(body, round, white(0.07 * glow)) }
        let lit = if held || into { 1.0 } else { glow.min(1.0) };
        let pic = r(at.x + if self.l.beside { 11.0 } else { AROUND.0 }, at.y + (at.h - AROUND.1) / 2.0, AROUND.1, AROUND.1);
        match (&q.which, &q.icon) {
            (Which::Folder(_), _) => p.sign("folder", pic, 15.5, blend(GREY, INK, lit)),
            (_, Some(i)) => site_icon(p, i, pic),
            _ => p.letter(&q.name, pic),
        }
        if held && at.w < 60.0 { return }
        let (x, size) = if self.l.beside { (at.x + 38.0, 13.0) } else { (pic.x + AROUND.1 + AROUND.2, 12.5) };
        p.text(&q.name, r(x, at.y, at.x + at.w - x - if self.l.beside { 10.0 } else { AROUND.0 - 1.0 }, at.h), size, Medium, blend(blend(GREY, SOFT, 0.5), INK, lit), Left);
    }
}

/// The row under the address.
pub fn row(p: &dyn Paint, l: &BarLook, full: f64, over: Option<&Hit>, m: &Motion, hits: &mut Vec<(R, Hit)>) {
    let Some(all) = l.marks.as_deref() else { return m.marks.forget() };
    let pen = Pen { p, l, m, over };
    let (from, room) = (8.0, full - 16.0);
    // Only as many as could ever stand here are measured.
    let mut long = vec![];
    let mut x = 0.0;
    for q in all { if x > room { break } let w = pen.wide(&q.name); long.push(w); x += w + GAP }
    let n = if long.len() < all.len() { fits(&long, room).min(long.len() - 1) } else { fits(&long, room) };
    m.marks.fits.set(n);
    let hand = m.marks.hand.borrow().clone();
    let row: Vec<(&Which, f64)> = all[..n].iter().map(|q| &q.which).zip(long.iter().copied()).collect();
    let (spots, to) = stand(&row, from, hand.as_ref(), all.get(n).map(|q| &q.which), GUEST);
    p.clip(r(0.0, TOP - 4.0, from + room - if n < all.len() { MORE } else { 0.0 } + 4.0, MARKS + 8.0));
    for (w, x, long) in &spots {
        let Some(q) = all[..n].iter().find(|q| q.which == **w) else { continue };
        let into = matches!(&to, Some(Aim::Into(id)) if Which::Folder(*id) == **w);
        pen.one(q, r(pen.glide(w, *x), TOP, *long, HIGH), false, into);
        hits.push((r(x - GAP / 2.0, TOP - 2.0, long + GAP, MARKS), Hit::Mark((*w).clone())));
    }
    if let Some((h, w)) = hand.as_ref().and_then(|h| Some((h, h.which.as_ref()?))) && let Some(i) = row.iter().position(|q| q.0 == w) {
        let x = (h.at - h.grab * row[i].1).clamp(0.0, (full - row[i].1).max(0.0));
        let k = pen.small(matches!(to, Some(Aim::Into(_))));
        let wide = row[i].1 + (AROUND.0 * 2.0 + AROUND.1 - row[i].1) * k;
        pen.one(&all[i], r(x + (h.at - wide / 2.0 - x) * k, TOP + 5.0 * k, wide, HIGH), true, false);
        hits.push((r(x, TOP - 2.0, row[i].1, MARKS), Hit::Mark(w.clone())));
        // From here it goes on to its new place.
        m.marks.seen.borrow_mut().insert(w.clone(), (x, 0.0));
    }
    p.unclip();
    *m.marks.aim.borrow_mut() = to;
    if n < all.len() { more(&pen, r(full - 8.0 - MORE + 2.0, TOP, MORE - 2.0, HIGH), hits) }
}
fn more(pen: &Pen, at: R, hits: &mut Vec<(R, Hit)>) {
    let (glow, a) = (pen.m.lit(&Hit::Marks, pen.over), pen.m.act(&Hit::Marks, pen.over));
    halo(pen.p, at, 26.0, glow, &a);
    pen.p.pose("down", at, 13.0, blend(GREY, INK, glow), Pose { dy: 1.2 * a.hover.0, ..Pose::REST });
    hits.push((at.inset(-1.0), Hit::Marks));
}

/// How much of the sidebar they take: the line with their name, and under it as many of them as there is room for. Never so many that
/// your tabs have none.
pub fn part(l: &BarLook, y: f64, high: f64) -> (f64, usize, bool) {
    let Some(all) = l.marks.as_deref() else { return (0.0, 0, false) };
    if !l.marks_open { return (HEAD + 2.0, 0, false) }
    let room = (((high - y - 300.0) / LINE).max(0.0) as usize).clamp(2, LINES);
    let (n, more) = if all.len() <= room { (all.len(), false) } else { (room - 1, true) };
    (HEAD + 2.0 + LINE * (n + more as usize) as f64 + 6.0, n, more)
}
const HEAD: f64 = 30.0;
pub fn section(p: &dyn Paint, l: &BarLook, at: R, (n, rest): (usize, bool), over: Option<&Hit>, m: &Motion, hits: &mut Vec<(R, Hit)>) {
    let Some(all) = l.marks.as_deref() else { return m.marks.forget() };
    let pen = Pen { p, l, m, over };
    m.marks.fits.set(n);
    let head = r(at.x, at.y, at.w, HEAD);
    let (glow, a) = (m.lit(&Hit::Shelf, over), m.act(&Hit::Shelf, over));
    if glow > 0.0 { p.fill(head, 10.0, white(0.055 * glow)) }
    let open = m.ease(&m.front, &Slot::Group(0, "bookmarks".into()), l.marks_open as u8 as f64, l.marks_open as u8 as f64, 16.0);
    p.sign("star", r(head.x + 11.0, head.y, 16.0, HEAD), 15.0, blend(GREY, INK, glow));
    p.text("Bookmarks", r(head.x + 38.0, head.y, head.w - 80.0, HEAD), 12.5, Semibold, blend(GREY, INK, 0.35 + 0.65 * glow), Left);
    p.pose("down", r(head.x + head.w - 34.0, head.y, 28.0, HEAD), 12.0, blend(GREY, INK, glow), Pose { turn: -90.0 * (1.0 - open), dy: 1.0 * a.hover.0 * open, ..Pose::REST });
    hits.push((head, Hit::Shelf));
    let top = at.y + HEAD + 2.0;
    let hand = m.marks.hand.borrow().clone();
    // All of them are as high as each other, and nothing lies between them: the air is part of each.
    let row: Vec<(&Which, f64)> = all[..n].iter().map(|q| (&q.which, LINE - GAP)).collect();
    // For a page from somewhere else they only move apart a little: there is no line to spare.
    let (spots, to) = stand(&row, top, hand.as_ref(), all.get(n).filter(|_| l.marks_open).map(|q| &q.which), 8.0);
    p.clip(r(0.0, top - 2.0, at.x + at.w + 8.0, at.y + at.h - top + 4.0));
    for (i, (w, y, long)) in spots.iter().enumerate() {
        let Some(q) = all[..n].iter().find(|q| q.which == **w) else { continue };
        let into = matches!(&to, Some(Aim::Into(id)) if Which::Folder(*id) == **w);
        pen.one(q, r(at.x, pen.glide(w, *y), at.w, *long), false, into);
        hits.push((r(at.x, if hand.is_some() { *y } else { top + i as f64 * LINE }, at.w, LINE), Hit::Mark((*w).clone())));
    }
    if let Some((h, w)) = hand.as_ref().and_then(|h| Some((h, h.which.as_ref()?))) && let Some(i) = row.iter().position(|q| q.0 == w) {
        let y = (h.at - h.grab * row[i].1).clamp(top - 6.0, (at.y + at.h - row[i].1).max(top));
        let k = pen.small(matches!(to, Some(Aim::Into(_))));
        let wide = at.w + (38.0 - at.w) * k;
        pen.one(&all[i], r(at.x + (at.w - wide - 8.0) * k, y, wide, row[i].1), true, false);
        m.marks.seen.borrow_mut().insert(w.clone(), (y, 0.0));
    }
    p.unclip();
    *m.marks.aim.borrow_mut() = to;
    if rest {
        let line = r(at.x, top + LINE * n as f64, at.w, LINE - GAP);
        let glow = m.lit(&Hit::Marks, over);
        if glow > 0.0 { p.fill(line, 10.0, white(0.055 * glow)) }
        p.sign("menu", r(line.x + 11.0, line.y, 16.0, line.h), 15.0, blend(GREY, INK, glow));
        p.text("More", r(line.x + 38.0, line.y, line.w - 48.0, line.h), 13.0, Medium, blend(GREY, INK, glow), Left);
        hits.push((line, Hit::Marks));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tests::Blank;
    fn page(i: u32) -> Which { Which::Page(format!("https://{i}.se/")) }
    fn look(n: u32) -> BarLook {
        let all = (0..n).map(|i| MarkLook { which: if i == 2 { Which::Folder(7) } else { page(i) }, name: "Bookmark".repeat(1 + i as usize % 4), icon: None }).collect::<Vec<_>>();
        BarLook { web: true, marks: Some(all.into()), marks_open: true, ..Default::default() }
    }
    fn found(hits: &[(R, Hit)]) -> Vec<(Which, R)> { hits.iter().filter_map(|(r, h)| if let Hit::Mark(w) = h { Some((w.clone(), *r)) } else { None }).collect() }
    fn draw(l: &BarLook, full: f64, m: &Motion) -> Vec<(R, Hit)> { m.still.set(true); let mut hits = vec![]; row(&Blank, l, full, None, m, &mut hits); hits }

    #[test]
    fn the_row_ends_before_the_window_does() {
        for full in [420.0, 700.0, 1280.0, 3800.0] {
            for n in [1, 3, 9, 40, 200] {
                let (l, m) = (look(n), Motion::default());
                let hits = draw(&l, full, &m);
                let all = found(&hits);
                assert_eq!(all.len(), m.marks.fits.get());
                assert!(all.windows(2).all(|q| q[0].1.x + q[0].1.w <= q[1].1.x + 0.01));
                let more = hits.iter().find(|h| h.1 == Hit::Marks);
                assert_eq!(more.is_some(), all.len() < n as usize, "{full} {n}");
                let end = more.map_or(full - 6.0, |q| q.0.x + 1.0);
                assert!(all.last().is_none_or(|q| q.1.x + q.1.w <= end + 1.0), "{full} {n}");
                assert!(hits.iter().all(|h| h.0.y >= 73.0 && h.0.y + h.0.h <= tall(&l)));
            }
        }
    }
    #[test]
    fn the_bar_is_only_higher_with_something_on_it() {
        assert_eq!([tall(&look(1)), tall(&BarLook::default()), tall(&BarLook { alone: true, ..look(1) })], [BAR + MARKS, BAR, BAR]);
    }
    #[test]
    fn what_you_hold_goes_where_the_others_make_room() {
        let (l, m) = (look(6), Motion::default());
        let rest = found(&draw(&l, 1400.0, &m));
        let hold = |w: Option<u32>, at: f64, off: bool| { *m.marks.hand.borrow_mut() = Some(Lifted { which: w.map(page), at, grab: 0.5, off }); let h = draw(&l, 1400.0, &m); (m.marks.aim.borrow().clone(), found(&h)) };
        // To the very front, and behind the last.
        assert_eq!(hold(Some(4), 5.0, false).0, Some(Aim::Before(Some(page(0)))));
        assert_eq!(hold(Some(0), 1390.0, false).0, Some(Aim::Before(None)));
        // On the middle of the folder it goes in, and nothing makes room.
        let folder = rest[2].1;
        let (to, now) = hold(Some(4), folder.x + folder.w / 2.0, false);
        assert_eq!(to, Some(Aim::Into(7)));
        assert_eq!(now.iter().find(|q| q.0 == Which::Folder(7)).unwrap().1.x, folder.x);
        // Too far away: everything stands the way it was, with its own place still free.
        let (to, now) = hold(Some(1), 300.0, true);
        assert_eq!(to, None);
        for q in now.iter().filter(|q| q.0 != page(1)) { assert_eq!(q.1.x, rest.iter().find(|o| o.0 == q.0).unwrap().1.x) }
        // A page from somewhere else: the ones behind it step aside.
        let (to, now) = hold(None, 6.0, false);
        assert_eq!(to, Some(Aim::Before(Some(page(0)))));
        assert!(now[0].1.x > 100.0);
    }
    /// With more than fit, the last place you can see is before the first one you can't.
    #[test]
    fn at_the_end_of_a_full_row() {
        let (l, m) = (look(40), Motion::default());
        draw(&l, 900.0, &m);
        let n = m.marks.fits.get();
        *m.marks.hand.borrow_mut() = Some(Lifted { which: Some(page(0)), at: 890.0, grab: 0.5, off: false });
        draw(&l, 900.0, &m);
        assert_eq!(m.marks.aim.borrow().clone(), Some(Aim::Before(Some(page(n as u32)))));
    }
}
