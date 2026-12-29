//! The card beside a tab while the mouse rests on it: its full name, its site, and how much memory it uses.
use crate::plat;
use crate::profile;
use crate::ui::{self, Hit, R, Slot, Weight, r};
use crate::win::{FLOATS, Float, Tab, Win};
use std::cell::Cell;

/// How long the mouse has to rest on a tab, and how long the card waits for it to reach the next one.
const RESTS: f64 = 0.45;
const WAITS: f64 = 0.12;

/// Not known yet, not to be known on this computer, or so many bytes.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Memory { #[default] Asking, Unknown, Uses(u64) }

#[derive(Default)]
pub struct Card {
    /// The tab it is about, while it is open.
    pub tab: Cell<Option<u32>>,
    memory: Cell<Memory>,
    /// Counts what the mouse did, so something that waited knows it is too late.
    turn: Cell<u64>,
    /// How far along the tabs it is on its way to the next one, and how fast.
    at: Cell<Option<(f64, f64)>>,
    ticking: Cell<bool>,
}

/// "212 MB", "1.4 GB".
pub fn size(bytes: u64) -> String {
    let mb = bytes as f64 / 1_048_576.0;
    if mb >= 1000.0 { format!("{:.1} GB", mb / 1024.0) } else { format!("{:.0} MB", mb.max(1.0)) }
}
/// The last line. None where the computer can't tell.
fn uses(t: &Tab, m: Memory) -> Option<String> {
    match (t.asleep.get(), m) {
        (true, _) if t.view.borrow().is_none() => Some("Asleep, uses no memory".into()),
        (true, Memory::Uses(n)) => Some(format!("Asleep, uses {} of memory", size(n))),
        (true, _) => Some("Asleep".into()),
        (false, Memory::Uses(n)) => Some(format!("Uses {} of memory", size(n))),
        (false, Memory::Asking) => Some(String::new()),
        (false, Memory::Unknown) => None,
    }
}

impl Win {
    /// The mouse is on this now, or on nothing.
    pub fn card_over(&self, h: Option<&Hit>) {
        let to = match h { Some(Hit::Tab(id) | Hit::Close(id)) => Some(*id), _ => None };
        let n = self.card.turn.get() + 1;
        self.card.turn.set(n);
        let late = |secs: f64, to: Option<u32>| { let me = self.me.clone(); plat::later(secs, move || if let Some(w) = me.upgrade().filter(|w| w.card.turn.get() == n) { w.card_show(to) }) };
        match (self.card.tab.get(), to) {
            (Some(_), Some(id)) => self.card_show(Some(id)),
            (Some(_), None) => late(WAITS, None),
            (None, Some(id)) => late(RESTS, Some(id)),
            (None, None) => {}
        }
    }
    /// A click, a key or another panel: it goes, and stays away until the mouse comes to another tab.
    pub fn card_away(&self) { self.card.turn.set(self.card.turn.get() + 1); self.card_show(None) }
    pub fn card_show(&self, id: Option<u32>) {
        // It never covers something you opened yourself.
        let busy = self.locked.get() || self.dragging() || FLOATS.into_iter().any(|f| f != Float::Card && self.is_on(f));
        let id = id.filter(|id| !busy && self.tab(*id).is_some());
        let was = self.card.tab.replace(id);
        if was == id { return }
        if was.is_none() { self.card.at.set(None) }
        if id.is_some() { self.card.memory.set(Memory::Asking); self.card_ask() }
        self.show(Float::Card);
    }
    /// Asks the page's engine, and again every two seconds while the card is open.
    fn card_ask(&self) {
        let Some(t) = self.card.tab.get().and_then(|id| self.tab(id)) else { return };
        let Some(v) = t.view.borrow().clone() else { return };
        let (me, id) = (self.me.clone(), t.id);
        v.memory(move |n| {
            let Some(w) = me.upgrade().filter(|w| w.card.tab.get() == Some(id)) else { return };
            let now = n.map_or(Memory::Unknown, Memory::Uses);
            if w.card.memory.replace(now) != now { w.show(Float::Card) }
            if n.is_none() { return }
            let turn = w.card.turn.get();
            plat::later(2.0, move || if let Some(w) = me.upgrade().filter(|w| w.card.turn.get() == turn && w.card.tab.get() == Some(id)) { w.card_ask() });
        });
    }
    /// Title in one or two lines, the site, and the memory.
    fn card_says(&self) -> Option<(Vec<String>, String, Option<String>)> {
        let t = self.tab(self.card.tab.get()?)?;
        let title = ui::two_lines(&t.name(), ui::CARD - 32.0, |s| plat::draw::wide(s, 13.5, Weight::Medium));
        let site = if t.web() { t.host() } else { "Aphelion".into() };
        let site = match profile::get(t.profile.get()) { p if p.id == 0 => site, p => format!("{site} · {}", p.name) };
        Some((title, site, uses(&t, self.card.memory.get())))
    }
    pub fn card_at(&self) -> R {
        let Some((title, _, uses)) = self.card_says() else { return self.card_last() };
        let tab = self.card.tab.get().and_then(|id| self.motion.places.borrow().iter().find(|q| q.0 == Slot::Tab(id)).map(|q| q.1)).or_else(|| self.hits.borrow().iter().find(|q| self.card.tab.get().is_some_and(|id| q.1 == Hit::Tab(id))).map(|q| q.0));
        let high = ui::card_height(title.len(), uses.is_some());
        if !self.beside() { return r(tab.map_or(8.0, |t| t.x).clamp(8.0, (self.shell.whole().0 - ui::CARD - 8.0).max(8.0)), ui::ROW1, ui::CARD, high) }
        let y = tab.map_or(ui::UNDER, |t| t.y).min(self.shell.whole().1 - high - 12.0).max(8.0);
        r(self.card_x(), y.round(), ui::CARD, high)
    }
    fn card_last(&self) -> R {
        let (at, high) = (self.card.at.get().map(|a| a.0), ui::card_height(1, true));
        if self.beside() { r(self.card_x(), at.unwrap_or(ui::UNDER), ui::CARD, high) } else { r(at.unwrap_or(8.0), ui::ROW1, ui::CARD, high) }
    }
    /// Beside the sidebar, so it never covers another tab.
    fn card_x(&self) -> f64 { (self.shell.wide() + 6.0).min(self.shell.whole().0 - ui::CARD - 8.0).max(8.0) }
    /// From one tab to the next it glides along.
    pub fn card_glide(&self, at: R) -> R {
        let to = self.along(at.x, at.y);
        let (mut a, mut v) = self.card.at.get().unwrap_or((to, 0.0));
        if self.shell.calm() { (a, v) = (to, 0.0) } else { ui::swing(&mut a, &mut v, to, (520.0, 0.9), 1.0 / 60.0) }
        if (a - to).abs() < 0.4 && v.abs() < 8.0 { (a, v) = (to, 0.0) } else if !self.card.ticking.replace(true) {
            let me = self.me.clone();
            plat::frame(0.012, move || if let Some(w) = me.upgrade() { w.card.ticking.set(false); if w.is_on(Float::Card) { w.shell.float(Float::Card, true) } });
        }
        self.card.at.set(Some((a, v)));
        if self.beside() { R { y: a.round(), ..at } } else { R { x: a.round(), ..at } }
    }
    pub fn card_draw(&self, p: &dyn ui::Paint) { if let Some((title, site, uses)) = self.card_says() { ui::card(p, &title, &site, uses.as_deref()) } }
    /// For the tests: what it says.
    #[cfg(feature = "drive")]
    pub fn card_words(&self) -> String { self.card_says().map_or("closed".into(), |(t, s, u)| format!("{} | {s} | {}", t.join(" / "), u.unwrap_or("not known".into()))) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn memory_in_words() {
        assert_eq!((size(0), size(212 << 20), size(999 << 20), size(1434 << 20)), ("1 MB".into(), "212 MB".into(), "999 MB".into(), "1.4 GB".into()));
    }
    #[test]
    fn a_long_file_name_keeps_its_end() {
        let wide = |s: &str| s.chars().count() as f64 * 10.0;
        let cut = |s: &str| ui::middle(s, 300.0, wide);
        assert_eq!(cut("photo.jpg"), "photo.jpg");
        assert_eq!(cut("exactly thirty letters lon.pdf"), "exactly thirty letters lon.pdf");
        assert_eq!(cut("a very long file name that somebody at work liked (final) (2).docx"), "a very long file…al) (2).docx");
        assert_eq!(cut("en väldigt lång fil från åttiotalet nummer två.pptx").chars().count(), 30);
        // No room at all: the end alone, and never a panic.
        assert_eq!(ui::middle("a very long file name that nobody can see.txt", 0.0, wide), "…can see.txt");
        let arabic = "ملف طويل جدا لا يمكن عرضه كاملا هنا.pdf";
        assert_eq!(cut(arabic), arabic);
    }
    #[test]
    fn a_long_title_takes_two_lines_and_no_more() {
        let wide = |s: &str| s.chars().count() as f64 * 10.0;
        let two = |s: &str| ui::two_lines(s, 100.0, wide);
        assert_eq!(two("Short"), ["Short"]);
        assert_eq!(two("One two three four"), ["One two", "three four"]);
        // The rest stays in the second line, which the drawing cuts with dots.
        assert_eq!(two("One two three four five six"), ["One two", "three four five six"]);
        // A word that is too long for a line is cut where the line ends, never dropped.
        assert_eq!(two("abcdefghijklmnop"), ["abcdefghij", "klmnop"]);
        assert_eq!(two("  "), [""]);
        assert_eq!(two("ääääääääääöö"), ["ääääääääää", "öö"]);
    }
}
