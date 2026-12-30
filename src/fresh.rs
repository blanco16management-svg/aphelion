//! Holding the keys for reload. The press itself reloads, as always. Held on, the address slowly fills, and when it is full the site starts
//! over: what was kept of it to load faster goes, and all of it comes from the site again. You stay signed in. Then nothing more happens
//! until you let go, however long that takes.
use crate::plat::{self, View};
use crate::sound;
use crate::ui;
use crate::win::Win;
use std::time::Instant;

#[cfg(feature = "drive")]
thread_local!(pub static PRETEND: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) });
/// The key that was pressed last is still down.
fn held() -> bool {
    #[cfg(feature = "drive")]
    if let Some(on) = PRETEND.get() { return on }
    plat::key_held()
}

impl Win {
    /// Reload, by its keys or from the menu. Whether it is the same press as before, which doesn't count again.
    pub fn reload_again(&self) -> bool { self.reloads.get() }
    pub fn reload_pressed(&self, v: &View) {
        v.reload();
        crate::first::reloaded(self);
        if !held() { return }
        self.reloads.set(true);
        // A page of Aphelion's own has nothing to start over.
        let Some(t) = self.current().filter(|t| t.web() && self.web().is_some_and(|own| own.same(v))) else { return self.reload_watch(None) };
        self.motion.pressed.set(Some(Instant::now()));
        self.shell.redraw();
        self.reload_watch(Some(t.id));
    }
    /// Looks whether the key is still down. `id`: the tab that fills, as long as it does.
    fn reload_watch(&self, id: Option<u32>) {
        let me = self.me.clone();
        plat::later(1.0 / 30.0, move || if let Some(w) = me.upgrade() {
            let there = id.is_none_or(|id| w.active.get() == id) && !w.locked.get();
            if !held() || !there {
                w.motion.pressed.set(None);
                w.shell.redraw();
                if !held() { w.reloads.set(false) } else { w.reload_watch(None) }
                return;
            }
            let full = id.is_some() && w.motion.pressed.get().is_some_and(|t| t.elapsed().as_secs_f64() >= ui::FULL);
            if !full { return w.reload_watch(id) }
            w.motion.pressed.set(None);
            w.motion.fresh.set(Some(Instant::now()));
            if let (Some(v), Some(t)) = (w.web(), w.current()) { v.start_over(crate::net::site(&t.host())) }
            sound::snap();
            w.shell.redraw();
            w.reload_watch(None);
        });
    }
    /// What the address says meanwhile.
    pub fn reload_words(&self) -> Option<&'static str> {
        if self.motion.pressed.get().is_some_and(|t| t.elapsed().as_secs_f64() > 0.7) { return Some("Keep holding to start fresh") }
        self.motion.fresh.get().filter(|t| t.elapsed().as_secs_f64() < ui::FRESH).map(|_| "Starting fresh")
    }
}
