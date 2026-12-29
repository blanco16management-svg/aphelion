//! How Aphelion's own menus look on Windows. A Mac has its own.
use super::*;

/// One line of a menu. Without a title it is the space between two groups.
#[derive(Default, Clone, Debug, PartialEq)]
pub struct Choice {
    pub title: String,
    pub keys: String,
    pub on: bool,
    pub check: bool,
    /// Opens another menu beside it.
    pub more: bool,
}
impl Choice {
    fn high(&self) -> f64 { if self.title.is_empty() { 11.0 } else { 30.0 } }
    /// It can be chosen.
    pub fn works(&self) -> bool { self.on && !self.title.is_empty() }
}
const MENU: f64 = 6.0;
/// Where the words of a menu begin. The check marks have a column of their own, if there are any.
fn menu_left(all: &[Choice]) -> f64 { if all.iter().any(|c| c.check) { 36.0 } else { 18.0 } }
pub fn menu_size(p: &dyn Paint, all: &[Choice]) -> (f64, f64) {
    let wide = |c: &Choice| p.width(&c.title, 13.0, Regular) + if c.more { 30.0 } else if c.keys.is_empty() { 0.0 } else { 34.0 + p.width(&c.keys, 12.0, Regular) };
    ((menu_left(all) + all.iter().map(wide).fold(0.0, f64::max) + 20.0).clamp(168.0, 400.0).ceil(), all.iter().map(Choice::high).sum::<f64>() + 2.0 * MENU)
}
/// How far down a line begins, and how high it is.
pub fn menu_line(all: &[Choice], i: usize) -> (f64, f64) { (MENU + all[..i].iter().map(Choice::high).sum::<f64>(), all[i].high()) }
/// The line at this height.
pub fn menu_under(all: &[Choice], y: f64) -> Option<usize> { (0..all.len()).find(|i| { let (a, h) = menu_line(all, *i); y >= a && y < a + h }) }
/// The next line that can be chosen, from `from` on. After the last one comes the first.
pub fn menu_step(all: &[Choice], from: Option<usize>, down: bool) -> Option<usize> {
    let n = all.len();
    let start = match (from, down) { (Some(i), _) => i, (None, true) => n.wrapping_sub(1), (None, false) => 0 };
    (1..=n).map(|k| if down { start.wrapping_add(k) % n } else { (start + n * 2 - k) % n }).find(|i| all[*i].works())
}
/// `h`: how high it is on screen. Of a longer one you see a part, from `top` on.
pub fn menu(p: &dyn Paint, all: &[Choice], picked: Option<usize>, held: bool, (w, h): (f64, f64), top: f64) {
    let whole = all.iter().map(Choice::high).sum::<f64>() + 2.0 * MENU;
    sheet(p, r(0.0, 0.0, w, h));
    let part = h < whole - 0.5;
    if part { p.clip(r(0.0, MENU, w, h - 2.0 * MENU)) }
    let line = |i: usize| { let (y, high) = menu_line(all, i); r(MENU, y - top, w - 2.0 * MENU, high) };
    run(p, 0, picked.filter(|i| all.get(*i).is_some_and(Choice::works)).map(line), 6.0, if held { 0.13 } else { 0.08 });
    let left = menu_left(all);
    for (i, c) in all.iter().enumerate().filter(|c| !c.1.title.is_empty()) {
        let at = line(i);
        if at.y > h || at.y + at.h < 0.0 { continue }
        let here = picked == Some(i) && c.on;
        let ink = if !c.on { tone((GREY.0, GREY.1, GREY.2), 0.55) } else if here { INK } else { SOFT };
        if c.check { p.sign("check", r(12.0, at.y, 18.0, at.h), 14.0, ink) }
        let mut right = w - 18.0;
        if c.more { p.pose("down", r(right - 12.0, at.y, 12.0, at.h), 13.0, if here { INK } else { GREY }, Pose { turn: -90.0, ..Pose::REST }); right -= 22.0 }
        if !c.keys.is_empty() { let k = p.width(&c.keys, 12.0, Regular); p.text(&c.keys, r(right - k, at.y, k + 2.0, at.h), 12.0, Regular, if c.on { GREY } else { ink }, Left); right -= k + 16.0 }
        p.text(&c.title, r(left, at.y, right - left, at.h), 13.0, Regular, ink, Left);
    }
    if !part { return }
    p.unclip();
    // A hint that it goes on, over the last line you see.
    for (show, y, from, to, sign) in [(top > 0.5, 0.0, 1.0, 0.0, "up"), (top < whole - h - 0.5, h - 30.0, 0.0, 1.0, "down")] {
        if !show { continue }
        let c = |a: f64| (PANEL.0, PANEL.1, PANEL.2, a);
        p.fade(r(SHEET, y + if sign == "up" { MENU } else { 0.0 }, w - 2.0 * SHEET, 30.0 - MENU), c(from), c(to), false);
        p.sign(sign, r(0.0, if sign == "up" { 3.0 } else { h - 17.0 }, w, 14.0), 11.0, GREY);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn c(t: &str, on: bool) -> Choice { Choice { title: t.into(), on, ..Default::default() } }
    #[test]
    fn a_line_is_where_you_click() {
        let all = [c("One", true), c("", false), c("Two", true)];
        assert_eq!((menu_line(&all, 0), menu_line(&all, 1), menu_line(&all, 2)), ((6.0, 30.0), (36.0, 11.0), (47.0, 30.0)));
        assert_eq!([3.0, 6.0, 35.9, 40.0, 47.0, 76.9, 77.5].map(|y| menu_under(&all, y)), [None, Some(0), Some(0), Some(1), Some(2), Some(2), None]);
    }
    #[test]
    fn the_arrows_skip_what_cannot_be_chosen() {
        let all = [c("Off", false), c("One", true), c("", false), c("Two", true), c("Off", false)];
        assert_eq!((menu_step(&all, None, true), menu_step(&all, None, false)), (Some(1), Some(3)));
        assert_eq!((menu_step(&all, Some(1), true), menu_step(&all, Some(3), true), menu_step(&all, Some(1), false)), (Some(3), Some(1), Some(3)));
        assert_eq!((menu_step(&all[..1], None, true), menu_step(&[], None, true), menu_step(&all[1..2], Some(0), true)), (None, None, Some(0)));
    }
}
