//! A tab in your hand: beside another page, into a window of its own, or into another window. Its page comes along as it is, so what plays goes on.
use crate::app;
use crate::sound::{self, Sound};
use crate::spaces;
use crate::ui::{self, Hit, R, r};
use crate::win::{Float, HOME, JOURNEY, NEWYEAR, Tab, WRAPPED, Win};
use std::rc::Rc;

/// What happens with it when you let go here.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Drop { Row, Left, Right, Own, Other, /// Another space of this window.
    Space(u32), /// Among your bookmarks, or not there yet with a page that you took from the address.
    Mark, Nowhere }
impl Drop {
    fn says(self) -> String { match self { Drop::Row => "", Drop::Left => "Left side", Drop::Right => "Right side", Drop::Own => "Own window", Drop::Other => "Into this window", Drop::Mark => "Bookmark it here", Drop::Nowhere => "Drop it on your bookmarks", Drop::Space(id) => return spaces::get(id).map(|s| format!("Move to {}", s.name)).unwrap_or_default() }.into() }
}
/// `at`: from the top left of the window, `size`: of the window, `bar`: how much of it is the sidebar at the left, and the row of tabs at the top. One of them is 0. `other`: over the tabs of another window.
/// `alone`: the only tab, which has nothing to be beside, and a window of its own already.
fn lands(at: (f64, f64), size: (f64, f64), bar: (f64, f64), other: bool, alone: bool, may_leave: bool) -> Drop {
    let ((x, y), (w, h)) = (at, size);
    // A hand isn't a ruler: a little beside the sidebar is still in it.
    const NEAR: f64 = 24.0;
    let on = if bar.1 > 0.0 { y <= bar.1 + 20.0 && x <= w + NEAR } else { x <= bar.0 + 20.0 && y <= h + NEAR };
    if on && x >= -NEAR && y >= -NEAR { return Drop::Row }
    let inside = x >= bar.0 && x <= w && y >= bar.1 && y <= h;
    if other && !inside && may_leave { return Drop::Other }
    if alone { return Drop::Row }
    let part = (x - bar.0) / (w - bar.0).max(1.0);
    if inside && (!may_leave || !(1.0 / 3.0..=2.0 / 3.0).contains(&part)) { return if part < 0.5 { Drop::Left } else { Drop::Right } }
    if may_leave { Drop::Own } else { Drop::Row }
}

impl Win {
    /// Private windows each have an engine of their own, and a page can't leave that. The two shows fill the window they are in.
    fn may_leave(&self, t: &Tab) -> bool { !self.private && !self.locked.get() && ![JOURNEY, WRAPPED, NEWYEAR].contains(&&**t.url.borrow()) }
    fn window_under(&self, x: f64, y: f64) -> Option<(Rc<Win>, (f64, f64))> {
        app::windows().into_iter().filter(|w| !w.private && !w.locked.get() && !std::ptr::eq(&**w, self) && w.shell.seen()).find_map(|w| {
            let at = self.shell.point_in(&w.shell, x, y);
            (at.0 >= 0.0 && at.1 >= 0.0 && if w.beside() { at.0 <= w.shell.reach() && at.1 <= w.shell.whole().1 } else { at.0 <= w.shell.whole().0 && at.1 <= w.high() }).then_some((w, at))
        })
    }
    pub fn drops(&self, id: u32, x: f64, y: f64) -> Drop {
        let Some(t) = self.tab(id) else { return Drop::Row };
        if let Some(Hit::Space(to)) = self.hit(x, y).filter(|_| self.beside() && x < self.shell.reach()) && (t.fav.get() || to != t.space.get()) { return Drop::Space(to) }
        if t.web() && self.mark_zone(x, y) { return Drop::Mark }
        lands((x, y), self.shell.whole(), if self.beside() { (self.shell.reach(), 0.0) } else { (0.0, self.high()) }, self.window_under(x, y).is_some(), self.tabs.borrow().len() < 2, self.may_leave(&t))
    }
    /// Shows what would happen, next to the mouse. None: nothing is in your hand any more.
    pub fn hold(&self, held: Option<(u32, f64, f64, Drop)>) {
        let held = held.filter(|h| h.3 != Drop::Row);
        let was = self.held.replace(held);
        if was != held { self.show(Float::Held) }
    }
    pub fn held_at(&self) -> R {
        let (w, h) = self.shell.whole();
        let (x, y) = self.held.get().map_or((0.0, 0.0), |q| (q.1, q.2));
        // Below the mouse, so it covers nothing you aim at.
        r((x + 14.0).clamp(8.0, (w - ui::HELD.0 - 8.0).max(8.0)).round(), (y + 18.0).clamp(8.0, (h - ui::HELD.1 - 8.0).max(8.0)).round(), ui::HELD.0, ui::HELD.1)
    }
    pub fn held_draw(&self, p: &dyn ui::Paint) {
        let Some((id, _, _, to)) = self.held.get() else { return };
        if let Some(t) = self.tab(id) { ui::held(p, &t.name(), t.icon.borrow().as_ref(), &to.says()) }
    }

    /// Let go of a tab outside of the list. `grab`: what part of its width and height is before the mouse.
    pub fn drop_tab(&self, id: u32, x: f64, y: f64, grab: (f64, f64), to: Drop) {
        match to {
            Drop::Row | Drop::Nowhere => {}
            Drop::Mark => return self.mark_page(id),
            Drop::Left | Drop::Right => self.split_with(id, to == Drop::Left),
            Drop::Own => self.take_out(id, Some((x, y, grab))),
            Drop::Other => if let Some((w, at)) = self.window_under(x, y) { self.give(id, &w, Some((at, grab))) },
            Drop::Space(to) => self.to_space(id, to),
        }
        app::save_soon();
    }
    /// Into a window of its own. `at`: that window's tab lies where you let go of it.
    pub fn take_out(&self, id: u32, at: Option<(f64, f64, (f64, f64))>) {
        let Some(t) = self.tab(id).filter(|t| self.may_leave(t)) else { return };
        if self.tabs.borrow().len() < 2 { return }
        // As far from this window's corner as a new window always is, when no hand says where.
        let (x, y, grab) = at.unwrap_or(if ui::beside() { (32.0, ui::FIRST + 32.0, (0.0, 0.5)) } else { (self.shell.frame().0 + 32.0, 22.0 + 32.0, (0.0, 0.5)) });
        let w = app::window_like(self, (x, y), grab);
        t.pinned.set(false);
        t.fav.set(false);
        self.give(id, &w, None);
    }
    /// To another window, page and all. `at`: where the mouse is there, and how much of the tab is before it. Or at the end.
    pub fn give(&self, id: u32, to: &Rc<Win>, at: Option<((f64, f64), (f64, f64))>) {
        let Some(t) = self.tab(id).filter(|t| self.may_leave(t) && !to.private && !std::ptr::eq(&**to, self)) else { return };
        self.close_panels(None);
        self.end_picks();
        // What hangs on the page stays with it, or goes. Nothing in here may think it still has it.
        self.forget_page(&t);
        let order = self.here();
        if self.split.get() == Some(id) { self.split.set(None) }
        self.tabs.borrow_mut().retain(|o| o.id != id);
        t.at.set(R::default());
        t.bare.set(false);
        t.dots.take();
        if let Some(v) = &*t.view.borrow() { v.adopt(&self.shell, &to.shell) }
        to.receive(&t);
        // A new window has a sound of its own.
        if let Some((at, grab)) = at { to.shell.draw_now(); to.carry_tab(id, at, grab); sound::play(Sound::Tock) }
        if self.tabs.borrow().is_empty() { self.shell.close() }
        else if self.active.get() == id {
            let i = order.iter().position(|o| o.id == id).unwrap_or(0);
            let next = self.split.take().or_else(|| order.get(i + 1).or(i.checked_sub(1).and_then(|i| order.get(i))).map(|o| o.id));
            if let Some(n) = next { self.select(n) } else { self.new_tab(HOME, true); }
        } else { self.regroup(); self.place() }
        // The next page took the keyboard, but you are over there now.
        to.shell.front();
        if let Some(v) = to.web().filter(|_| *t.url.borrow() != HOME) { v.focus() }
        app::save_soon();
    }
}

#[cfg(test)]
mod tests {
    use super::{Drop::*, lands};
    const SIZE: (f64, f64) = (1460.0, 860.0);
    const SIDE: (f64, f64) = (260.0, 0.0);
    const TOP: (f64, f64) = (0.0, crate::ui::BAR);
    #[test]
    fn where_a_tab_lands() {
        let at = |x: f64, y: f64| lands((x, y), SIZE, SIDE, false, false, true);
        assert_eq!([at(100.0, 300.0), at(100.0, -20.0), at(-10.0, 30.0), at(SIDE.0 + 15.0, 400.0)], [Row; 4]);
        assert_eq!([at(400.0, 400.0), at(1360.0, 400.0), at(860.0, 400.0)], [Left, Right, Own]);
        assert_eq!([at(100.0, -60.0), at(-200.0, 20.0), at(1600.0, 500.0), at(600.0, 1000.0)], [Own; 4]);
        // With the sidebar out of the way the page begins at the edge.
        assert_eq!(lands((100.0, 400.0), SIZE, (0.0, 0.0), false, false, true), Left);
    }
    #[test]
    fn where_a_tab_lands_from_the_row_at_the_top() {
        let at = |x: f64, y: f64| lands((x, y), SIZE, TOP, false, false, true);
        assert_eq!([at(300.0, 20.0), at(300.0, -20.0), at(-10.0, 30.0), at(300.0, TOP.1 + 15.0)], [Row; 4]);
        assert_eq!([at(100.0, 400.0), at(1400.0, 400.0), at(730.0, 400.0)], [Left, Right, Own]);
        assert_eq!([at(600.0, -60.0), at(-200.0, 20.0), at(1600.0, 500.0), at(600.0, 1000.0)], [Own; 4]);
    }
    #[test]
    fn the_only_tab_goes_nowhere_but_into_another_window() {
        assert_eq!([lands((860.0, 400.0), SIZE, SIDE, false, true, true), lands((-300.0, 400.0), SIZE, SIDE, false, true, true)], [Row; 2]);
        assert_eq!(lands((-300.0, 400.0), SIZE, SIDE, true, true, true), Other);
    }
    #[test]
    fn in_front_of_another_window_this_one_counts() {
        assert_eq!(lands((860.0, 400.0), SIZE, SIDE, true, false, true), Own);
        assert_eq!(lands((-300.0, 400.0), SIZE, SIDE, true, false, true), Other);
    }
    #[test]
    fn a_private_tab_never_leaves() {
        assert_eq!([lands((760.0, 400.0), SIZE, SIDE, true, false, false), lands((960.0, 400.0), SIZE, SIDE, false, false, false), lands((-300.0, 400.0), SIZE, SIDE, true, false, false)], [Left, Right, Row]);
    }
}
