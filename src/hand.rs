//! A tab in your hand: beside another page, into a window of its own, or into another window. Its page comes along as it is, so what plays goes on.
use crate::app;
use crate::sound::{self, Sound};
use crate::ui::{self, BAR, R, r};
use crate::win::{Float, HOME, JOURNEY, Tab, WRAPPED, Win};
use std::rc::Rc;

/// What happens with it when you let go here.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Drop { Row, Left, Right, Own, Other }
impl Drop {
    fn says(self) -> &'static str { match self { Drop::Row => "", Drop::Left => "Left side", Drop::Right => "Right side", Drop::Own => "Own window", Drop::Other => "Into this window" } }
}
/// `at`: from the top left of the window, `size`: of the page area below the bar. `other`: over the tabs of another window.
/// `alone`: the only tab, which has nothing to be beside, and a window of its own already.
fn lands(at: (f64, f64), size: (f64, f64), other: bool, alone: bool, may_leave: bool) -> Drop {
    let ((x, y), (w, h)) = (at, size);
    // A hand isn't a ruler: a little beside the row is still in it.
    const NEAR: f64 = 24.0;
    if y <= BAR + 20.0 && y >= -NEAR && x >= -NEAR && x <= w + NEAR { return Drop::Row }
    let inside = x >= 0.0 && x <= w && y > BAR && y <= BAR + h;
    if other && !inside && may_leave { return Drop::Other }
    if alone { return Drop::Row }
    if inside && (!may_leave || x < w / 3.0 || x > w * 2.0 / 3.0) { return if x < w / 2.0 { Drop::Left } else { Drop::Right } }
    if may_leave { Drop::Own } else { Drop::Row }
}

impl Win {
    /// Private windows each have an engine of their own, and a page can't leave that. The two shows fill the window they are in.
    fn may_leave(&self, t: &Tab) -> bool { !self.private && !self.locked.get() && ![JOURNEY, WRAPPED].contains(&&**t.url.borrow()) }
    fn window_under(&self, x: f64, y: f64) -> Option<(Rc<Win>, (f64, f64))> {
        app::windows().into_iter().filter(|w| !w.private && !w.locked.get() && !std::ptr::eq(&**w, self) && w.shell.seen()).find_map(|w| {
            let at = self.shell.point_in(&w.shell, x, y);
            (at.0 >= 0.0 && at.0 <= w.shell.stage().0 && at.1 >= 0.0 && at.1 <= BAR).then_some((w, at))
        })
    }
    pub fn drops(&self, id: u32, x: f64, y: f64) -> Drop {
        let Some(t) = self.tab(id) else { return Drop::Row };
        lands((x, y), self.shell.stage(), self.window_under(x, y).is_some(), self.tabs.borrow().len() < 2, self.may_leave(&t))
    }
    /// Shows what would happen, next to the mouse. None: nothing is in your hand any more.
    pub fn hold(&self, held: Option<(u32, f64, f64, Drop)>) {
        let held = held.filter(|h| h.3 != Drop::Row);
        let was = self.held.replace(held);
        if was != held { self.show(Float::Held) }
    }
    pub fn held_at(&self) -> R {
        let (w, h) = self.shell.stage();
        let (x, y) = self.held.get().map_or((0.0, 0.0), |q| (q.1, q.2));
        // Below the mouse, so it covers nothing you aim at.
        r((x + 14.0).clamp(8.0, (w - ui::HELD.0 - 8.0).max(8.0)).round(), (y + 18.0).clamp(8.0, (BAR + h - ui::HELD.1 - 8.0).max(8.0)).round(), ui::HELD.0, ui::HELD.1)
    }
    pub fn held_draw(&self, p: &dyn ui::Paint) {
        let Some((id, _, _, to)) = self.held.get() else { return };
        if let Some(t) = self.tab(id) { ui::held(p, &t.name(), t.icon.borrow().as_ref(), to.says()) }
    }

    /// Let go of a tab outside of the row. `grab`: where on the tab you hold it.
    pub fn drop_tab(&self, id: u32, x: f64, y: f64, grab: f64, to: Drop) {
        match to {
            Drop::Row => {}
            Drop::Left | Drop::Right => self.split_with(id, to == Drop::Left),
            Drop::Own => self.take_out(id, Some((x, y, grab))),
            Drop::Other => if let Some((w, at)) = self.window_under(x, y) { self.give(id, &w, Some(at.0 - grab)) },
        }
        app::save_soon();
    }
    /// Into a window of its own. `at`: that window's tab lies where you let go of it.
    pub fn take_out(&self, id: u32, at: Option<(f64, f64, f64)>) {
        let Some(t) = self.tab(id).filter(|t| self.may_leave(t)) else { return };
        if self.tabs.borrow().len() < 2 { return }
        // As far from this window's corner as a new window always is, when no hand says where.
        let (x, y, grab) = at.unwrap_or((self.shell.frame().0 + 32.0, 22.0 + 32.0, 0.0));
        let w = app::window_like(self, (x, y), grab);
        t.pinned.set(false);
        self.give(id, &w, None);
    }
    /// To another window, page and all. `x`: where in its row, or at the end.
    pub fn give(&self, id: u32, to: &Rc<Win>, x: Option<f64>) {
        let Some(t) = self.tab(id).filter(|t| self.may_leave(t) && !to.private && !std::ptr::eq(&**to, self)) else { return };
        self.close_panels(None);
        self.end_picks();
        // What hangs on the page stays with it, or goes. Nothing in here may think it still has it.
        self.forget_page(&t);
        let order = self.order();
        if self.split.get() == Some(id) { self.split.set(None) }
        self.tabs.borrow_mut().retain(|o| o.id != id);
        t.at.set(R::default());
        t.bare.set(false);
        t.dots.take();
        if let Some(v) = &*t.view.borrow() { v.adopt(&self.shell, &to.shell) }
        to.receive(&t);
        // A new window has a sound of its own.
        if let Some(x) = x { to.shell.draw_now(); to.carry_tab(id, x); sound::play(Sound::Tock) }
        if self.tabs.borrow().is_empty() { self.shell.close() }
        else if self.active.get() == id {
            let i = order.iter().position(|o| o.id == id).unwrap_or(0);
            let next = self.split.take().or_else(|| order.get(i + 1).or(i.checked_sub(1).and_then(|i| order.get(i))).map(|o| o.id));
            if let Some(n) = next { self.select(n) }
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
    use crate::ui::BAR;
    const SIZE: (f64, f64) = (1200.0, 800.0);
    #[test]
    fn where_a_tab_lands() {
        let at = |x: f64, y: f64| lands((x, y), SIZE, false, false, true);
        assert_eq!([at(300.0, 20.0), at(300.0, -20.0), at(-10.0, 30.0), at(300.0, BAR + 15.0)], [Row; 4]);
        assert_eq!([at(100.0, 400.0), at(1100.0, 400.0), at(600.0, 400.0)], [Left, Right, Own]);
        assert_eq!([at(600.0, -60.0), at(-200.0, 20.0), at(1400.0, 500.0), at(600.0, 1000.0)], [Own; 4]);
    }
    #[test]
    fn the_only_tab_goes_nowhere_but_into_another_window() {
        assert_eq!([lands((600.0, 400.0), SIZE, false, true, true), lands((-300.0, 400.0), SIZE, false, true, true)], [Row; 2]);
        assert_eq!(lands((-300.0, 400.0), SIZE, true, true, true), Other);
    }
    #[test]
    fn in_front_of_another_window_this_one_counts() {
        assert_eq!(lands((600.0, 400.0), SIZE, true, false, true), Own);
        assert_eq!(lands((-300.0, 400.0), SIZE, true, false, true), Other);
    }
    #[test]
    fn a_private_tab_never_leaves() {
        assert_eq!([lands((500.0, 400.0), SIZE, true, false, false), lands((700.0, 400.0), SIZE, false, false, false), lands((-300.0, 400.0), SIZE, true, false, false)], [Left, Right, Row]);
    }
}
