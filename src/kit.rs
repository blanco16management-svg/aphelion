//! Aphelion's own extensions, all behind one button in the bar. None of them send anything anywhere. The ones from the Chrome Web Store are in `ext.rs`.
use crate::app::{self, with};
use crate::sound;
use crate::store::now;
use crate::ui;
use crate::win::{Ask, Float, Tab, Win};
use crate::{pages, plat};
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;

/// Sites where Dark is off, and where Always allow copy is.
pub const LIGHT: &str = "x_light";
pub const STRICT: &str = "x_strict";
/// The switches in the panel, from the top, and where they are saved.
const SWITCHES: [&str; 3] = ["x_dark", "x_copy", "x_calm"];
const CALM: [&str; 3] = ["shorts", "next", "talk"];
/// In percent.
const SPEEDS: [u32; 11] = [25, 50, 75, 100, 125, 150, 175, 200, 250, 300, 400];
const LOUDS: [u32; 7] = [100, 125, 150, 175, 200, 250, 300];
/// In minutes.
const TIMES: [u32; 8] = [15, 25, 50, 90, 120, 180, 240, 480];

/// What you chose for one tab. It ends with the tab.
pub struct Tuned {
    pub speed: Cell<u32>,
    pub loud: Cell<u32>,
    pub reading: Cell<bool>,
    /// The page keeps its sound to itself, so it can't be made louder.
    pub deaf: Cell<bool>,
    /// The page is dark by itself, so Dark leaves it as it is.
    pub already: Cell<bool>,
    /// What the panel of Write like a human says when it needs a real key.
    pub token: RefCell<String>,
}
impl Default for Tuned { fn default() -> Self { Tuned { speed: Cell::new(100), loud: Cell::new(100), reading: Cell::new(false), deaf: Cell::new(false), already: Cell::new(false), token: RefCell::default() } } }
impl Tuned { pub fn on(&self) -> bool { self.speed.get() != 100 || self.loud.get() != 100 || self.reading.get() } }

fn step(all: &[u32], now: u32, up: bool) -> u32 {
    if up { all.iter().copied().find(|n| *n > now).unwrap_or(all[all.len() - 1]) } else { all.iter().rev().copied().find(|n| *n < now).unwrap_or(all[0]) }
}
/// One step up or down can be heard and felt. At the end nothing moves, so there is nothing to hear.
fn notched(was: u32, now: u32) { if was != now { sound::step() } }
fn times(speed: u32) -> String { format!("{}×", speed as f64 / 100.0) }
/// `host` itself, or something that belongs to it.
fn under(host: &str, site: &str) -> bool { host.strip_suffix(site).is_some_and(|h| h.is_empty() || h.ends_with('.')) }
pub fn minutes(secs: i64) -> String {
    match (secs + 59) / 60 { ..=1 => "1 minute".into(), m if m < 120 => format!("{m} minutes"), m if m % 60 == 0 => format!("{} hours", m / 60), m => format!("{} h {} min", m / 60, m % 60) }
}
fn short(mins: u32) -> String { if mins >= 120 && mins % 60 == 0 { format!("{} h", mins / 60) } else { format!("{mins} min") } }

// ── one site at a time ──

// What you chose for a site in a private window. Nothing of it is saved.
thread_local!(static HERE: RefCell<HashMap<(&'static str, String), bool>> = RefCell::default());
pub fn private_gone() { HERE.with(|h| h.borrow_mut().clear()) }
fn saved(k: &str) -> Vec<String> { with(|a| a.store.borrow().get(k)).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default() }
fn except(k: &'static str, private: bool) -> Vec<String> {
    let mut l = saved(k);
    if private { HERE.with(|h| for ((_, host), off) in h.borrow().iter().filter(|q| q.0.0 == k) { l.retain(|s| !under(host, s)); if *off { l.push(host.clone()) } }) }
    l
}
fn is_off(k: &'static str, private: bool, host: &str) -> bool { except(k, private).iter().any(|s| under(host, s)) }
/// On or off for this one site.
fn flip(k: &'static str, private: bool, host: &str) {
    let off = !is_off(k, private, host);
    if private { return HERE.with(|h| { h.borrow_mut().insert((k, host.into()), off); }) }
    let mut l = saved(k);
    l.retain(|s| !under(host, s));
    if off { l.push(host.into()); l.sort() }
    with(|a| a.store.borrow().set(k, &json!(l).to_string()).ok());
}
/// From Settings: as everywhere else again.
pub fn unflip(k: &str, host: &str) {
    let Some(k) = [LIGHT, STRICT].into_iter().find(|q| *q == k) else { return };
    if is_off(k, false, host) { flip(k, false, host); spread() }
}
/// For Settings: which sites, for each of the two.
pub fn excepted() -> Value { json!([saved(LIGHT), saved(STRICT)]) }

// ── what pages get ──

fn look() -> Value {
    let calm: Vec<&str> = CALM.into_iter().filter(|c| app::pref_on("x_calm") && app::pref_on(&format!("x_calm_{c}"))).collect();
    json!({"dark": app::pref_on("x_dark"), "calm": calm})
}
/// For every new page. Speed and sound belong to a tab, which tells its page itself.
pub fn start(private: bool) -> String {
    let mut l = look();
    (l["speed"], l["loud"]) = (1.into(), 100.into());
    pages::kit_js(&l, &except(LIGHT, private))
}
/// Always allow copy, if it is on.
pub fn copy(private: bool) -> Option<String> { app::pref_on("x_copy").then(|| pages::copy_js(&except(STRICT, private))) }
/// Every open page hears about it at once, and the next ones start with it.
fn spread() {
    #[cfg(windows)]
    if let Some(v) = plat::web::spare() { v.scripts() }
    for w in app::windows() {
        let (all, copy) = (look(), copy(w.private));
        for t in w.tabs.borrow().iter() { if let Some(v) = &*t.view.borrow() {
            v.scripts();
            if !t.web() { continue }
            // Only what goes for this page. Which other sites you chose is nobody's business there.
            let (host, mut here) = (t.host(), all.clone());
            if is_off(LIGHT, w.private, &host) { here["dark"] = false.into() }
            v.run(&format!("globalThis.__aphelionkit?.({here})"), true);
            let js = copy.clone().filter(|_| !is_off(STRICT, w.private, &host));
            let me = v.clone();
            v.js(&format!("globalThis.__aphelion?.copy({})", js.is_some()), true, move |r| if let (Some(js), Ok(Value::Bool(false))) = (js, r) { me.run(&js, false) });
        } }
        if w.kit.get() { w.turn(); w.show(Float::Kit) }
    }
}
/// A setting of theirs changed.
pub fn changed(k: &str) { if k.starts_with("x_focus") { shown() } else { spread() } }
/// The panels again, where they are open.
fn shown() { for w in app::windows() { w.shell.redraw(); if w.kit.get() { w.show(Float::Kit) } } }

// ── focus ──

fn until() -> Option<i64> { with(|a| a.store.borrow().get("focus_until")).and_then(|t| t.parse().ok()).filter(|t| *t > 0) }
/// Seconds until the sites open again.
pub fn left() -> Option<i64> { until().map(|t| t - now()).filter(|t| *t > 0) }
/// The sites as they were typed: with or without https and www, and with anything between them.
fn sites(typed: &str) -> Vec<String> {
    typed.split(|c: char| c.is_whitespace() || matches!(c, ',' | ';')).filter_map(|s| {
        let s = s.trim().to_lowercase();
        let s = s.split_once("://").map_or(&*s, |q| q.1).split(['/', '?', '#', ':']).next()?;
        let s = s.trim_start_matches("www.").trim_matches('.');
        s.contains('.').then(|| s.to_string())
    }).collect()
}
/// This site is closed for now, for so many more seconds.
pub fn shut(host: &str) -> Option<i64> { left().filter(|_| sites(&app::pref("x_focus_sites")).iter().any(|s| under(host, s))) }
fn focus(on: bool) {
    let mins: i64 = app::pref("x_focus_time").parse().unwrap_or(50);
    with(|a| a.store.borrow().set("focus_until", &if on { now() + mins * 60 } else { 0 }.to_string()).ok());
    if on {
        wait();
        for w in app::windows() { for t in w.tabs.borrow().iter().filter(|t| shut(&t.host()).is_some()) { if let Some(v) = &*t.view.borrow() { v.reload() } } }
    }
    shown();
}
/// It goes on where it was when Aphelion opens again.
pub fn wait() {
    let Some(end) = until() else { return };
    // Never longer than an hour at once, because a computer that sleeps doesn't count the time.
    plat::later(((end - now()) as f64 + 0.3).clamp(0.3, 3600.0), move || if until() == Some(end) {
        if left().is_some() { return wait() }
        with(|a| a.store.borrow().set("focus_until", "0").ok());
        shown();
        if let Some(w) = app::windows().into_iter().rev().find(|w| !w.private) { w.ask(Ask { page: false, bar: None, title: "Focus is over".into(), sub: "Your sites are open again.".into(), acts: vec![("OK", Box::new(|_| {}))], tab: None, skip: None }) }
    });
}

// ── the panel ──

impl Win {
    pub fn show_kit(&self, on: bool) {
        if self.kit.replace(on) == on { return }
        if on { self.close_panels(Some(Float::Kit)); self.shell.take_keys(); self.knobs.set(self.aims()) }
        self.show(Float::Kit);
    }
    /// Where the knobs of its switches belong.
    pub fn aims(&self) -> [f64; 3] { SWITCHES.map(|k| app::pref_on(k) as u8 as f64) }
    pub fn kit_look<T>(&self, f: impl FnOnce(&ui::Kit) -> T) -> T {
        let t = self.current().filter(|t| t.web());
        let here = |k: &'static str, pref: &str| t.as_ref().filter(|_| app::pref_on(pref)).map(|t| !is_off(k, self.private, &t.host()));
        let (speed, loud) = t.as_ref().map_or((100, 100), |t| (t.tuned.speed.get(), t.tuned.loud.get()));
        let left = left();
        let mut yours = crate::ext::here(self.private);
        let fits = self.kit_fits(yours.len());
        let rest = yours.len() - fits;
        yours.truncate(fits);
        let yours: Vec<ui::Yours> = yours.into_iter().map(|e| ui::Yours { badge: plat::ext::badge(self, &e.id), icon: e.face.clone(), opens: e.button && plat::ext::opens(&e) || e.options.is_some(), name: e.name }).collect();
        f(&ui::Kit {
            yours: &yours, rest, knobs: self.knobs.get(), here: [here(LIGHT, "x_dark"), here(STRICT, "x_copy")], page: t.is_some(),
            why: [
                if app::pref_on("x_dark") && t.as_ref().is_some_and(|t| t.tuned.already.get() && !is_off(LIGHT, self.private, &t.host())) { "Already dark" } else { "" }, "",
                if app::pref_on("x_calm") && !t.as_ref().is_some_and(|t| under(&t.host(), "youtube.com")) { "Only on YouTube" } else { "" },
            ],
            speed: &times(speed), loud: &format!("{loud}%"), deaf: t.as_ref().is_some_and(|t| t.tuned.deaf.get()), reading: t.as_ref().is_some_and(|t| t.tuned.reading.get()),
            focus: left.is_some(), time: &left.map_or_else(|| short(app::pref("x_focus_time").parse().unwrap_or(50)), minutes),
        })
    }
    /// Of the extensions you added, how many the panel has room for in this window.
    pub fn kit_fits(&self, all: usize) -> usize { ui::kit_fits(all, self.shell.whole().1 - if self.beside() { 112.0 } else { self.high() + 24.0 }) }
    pub fn kit_press(&self, i: usize, what: &str) {
        match what {
            "use" => if let Some(e) = crate::ext::here(self.private).get(i) { self.use_ext(&e.id) },
            "yours" => if let Some(e) = crate::ext::here(self.private).get(i) { self.ext_menu(&e.id) },
            "get" => { self.show_kit(false); self.new_tab(crate::ext::STORE, true); }
            "dark" | "copy" | "calm" => self.switch(["dark", "copy", "calm"].iter().position(|k| *k == what).unwrap_or(0)),
            "here" => if let (Some(t), Some(k)) = (self.current().filter(|t| t.web()), [LIGHT, STRICT].get(i)) { flip(k, self.private, &t.host()); spread() },
            "slower" | "faster" => self.speed(Some(what == "faster"), false),
            "quieter" | "louder" => self.loud(what == "louder"),
            "read" => self.read_aloud(),
            "write" => self.write(),
            "less" | "more" => { let was = app::pref("x_focus_time").parse().unwrap_or(50); let now = step(&TIMES, was, what == "more"); notched(was, now); app::set_pref("x_focus_time", &now.to_string()) }
            "focus" => focus(left().is_none()),
            _ => { self.show_kit(false); self.page("settings#kit") }
        }
    }
    pub fn switch(&self, i: usize) { let on = !app::pref_on(SWITCHES[i]); sound::flip(on); app::set_pref(SWITCHES[i], if on { "1" } else { "0" }) }
    /// One step up or down, or back to normal. `say`: shows it on the page for a moment, for when it came from the keyboard.
    pub fn speed(&self, up: Option<bool>, say: bool) {
        let Some(t) = self.current().filter(|t| t.web()) else { return };
        let now = up.map_or(100, |up| step(&SPEEDS, t.tuned.speed.get(), up));
        notched(t.tuned.speed.replace(now), now);
        self.tune(&t, say);
    }
    fn loud(&self, up: bool) {
        let Some(t) = self.current().filter(|t| t.web()) else { return };
        let now = step(&LOUDS, t.tuned.loud.get(), up);
        notched(t.tuned.loud.replace(now), now);
        self.tune(&t, false);
    }
    /// Tells the page how fast and how loud this tab is.
    pub fn tune(&self, t: &Tab, say: bool) {
        let (speed, loud) = (t.tuned.speed.get(), t.tuned.loud.get());
        let mut o = json!({"speed": speed as f64 / 100.0, "loud": loud});
        if say { o["say"] = times(speed).into() }
        // As if you had clicked in the page: without that some engines keep the sound off.
        if let Some(v) = &*t.view.borrow() { v.touch(&format!("globalThis.__aphelionkit?.({o})"), |_| {}) }
        self.shell.redraw();
        if self.kit.get() { self.show(Float::Kit) }
    }
    pub fn read_aloud(&self) {
        let (Some(t), Some(v)) = (self.current().filter(|t| t.web()), self.web()) else { return };
        let (me, id) = (self.me.clone(), t.id);
        v.touch(&pages::read_js(), move |r| if let Some((w, t)) = me.upgrade().and_then(|w| w.tab(id).map(|t| (w, t))) {
            w.reads(&t, r == "on");
            match r.as_str() { Some("on" | "off") => {} Some("novoice") => w.unread(false), _ => w.unread(true) }
        });
    }
    fn reads(&self, t: &Tab, on: bool) { t.tuned.reading.set(on); self.shell.redraw(); if self.kit.get() { self.show(Float::Kit) } }
    fn unread(&self, voice: bool) {
        if voice { self.shell.tell("Can’t read this page aloud", "Aphelion couldn’t find any text on it.") } else { self.shell.tell("No voice to read with", plat::NO_VOICE) }
    }
    pub fn write(&self) {
        let (Some(t), Some(v)) = (self.current().filter(|t| t.web()), self.web()) else { return };
        self.show_kit(false);
        let token = crate::tor::token();
        t.tuned.token.replace(token.clone());
        v.focus();
        let me = self.me.clone();
        v.js(&pages::write_js(&token), true, move |r| if r != Ok(Value::Bool(true)) { if let Some(w) = me.upgrade() { w.shell.tell("This doesn’t work here", "Open a page with a text field first.") } });
    }
    /// One letter from Write like a human, for an editor that only believes real keys.
    pub fn press_key(&self, v: &plat::View, x: &str) {
        let (Some(t), Ok((token, c))) = (self.tab_of(v), serde_json::from_str::<(String, String)>(x)) else { return };
        if token.is_empty() || *t.tuned.token.borrow() != token || c.is_empty() || c.len() > 40 { return }
        if c.chars().any(char::is_control) && !["\n", "\u{b}", "\u{8}"].contains(&&*c) { return }
        v.type_in(&c);
    }
    /// A page has something to say about them.
    pub fn kit_message(&self, t: &Tab, x: &str) {
        match x {
            // A page can have sound in several frames. One that works is enough.
            "loud" if t.tuned.loud.get() > 100 => { t.tuned.deaf.set(true); t.tuned.loud.set(100); if self.kit.get() { self.show(Float::Kit) } }
            "already" | "turned" => { t.tuned.already.set(x == "already"); if self.kit.get() { self.show(Float::Kit) } }
            "quiet" => self.reads(t, false),
            "noread" | "novoice" => { self.reads(t, false); self.unread(x == "noread") }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn steps_stop_at_the_ends() {
        assert_eq!([step(&SPEEDS, 100, true), step(&SPEEDS, 100, false), step(&SPEEDS, 400, true), step(&SPEEDS, 25, false), step(&SPEEDS, 110, true)], [125, 75, 400, 25, 125]);
        assert_eq!([times(100), times(125), times(50)], ["1×", "1.25×", "0.5×"]);
        assert_eq!([minutes(5), minutes(61), minutes(3000), minutes(7200), minutes(9000)], ["1 minute", "2 minutes", "50 minutes", "2 hours", "2 h 30 min"]);
    }
    #[test]
    fn a_site_and_what_belongs_to_it() {
        for h in ["youtube.com", "m.youtube.com", "a.b.youtube.com"] { assert!(under(h, "youtube.com"), "{h}") }
        for h in ["notyoutube.com", "youtube.com.evil.io", "com", ""] { assert!(!under(h, "youtube.com"), "{h}") }
    }
    #[test]
    fn sites_can_be_typed_in_any_way() {
        assert_eq!(sites("youtube.com, https://www.Reddit.com/r/all;x.com:443\n news  .se tiktok.com."), ["youtube.com", "reddit.com", "x.com", "tiktok.com"]);
        assert!(sites("  , nothing ").is_empty());
    }
}
