//! The shortcuts: which keys every command has at first, and which ones you gave it instead.
use crate::app::{self, MENUS};
use crate::plat;
use crate::win::Win;
use serde_json::{Map, Value, json};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;

/// Cmd on a Mac, Ctrl on Windows.
pub const MAIN: u8 = 1;
pub const SHIFT: u8 = 2;
pub const ALT: u8 = 4;
/// Ctrl on a Mac.
#[cfg_attr(windows, allow(dead_code))]
pub const CTRL: u8 = 8;
const MAC: bool = cfg!(target_os = "macos");

/// What is held down, and the key: what it writes without Shift, or its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keys { how: u8, key: String }

/// Keys that write nothing: their name, how a Mac shows them, and how Windows does.
const NAMED: &[(&str, &str, &str)] = &[
    ("left", "←", "←"), ("right", "→", "→"), ("up", "↑", "↑"), ("down", "↓", "↓"), ("tab", "⇥", "Tab"), ("back", "⌫", "Backspace"), ("del", "⌦", "Del"), ("space", "Space", "Space"),
    ("enter", "↩", "Enter"), ("home", "↖", "Home"), ("end", "↘", "End"), ("pageup", "⇞", "Page Up"), ("pagedown", "⇟", "Page Down"),
];
impl Keys {
    pub fn new(how: u8, key: &str) -> Keys { Keys { how, key: key.into() } }
    #[cfg_attr(windows, allow(dead_code))]
    pub fn how(&self) -> u8 { self.how }
    #[cfg_attr(windows, allow(dead_code))]
    pub fn key(&self) -> &str { &self.key }
    fn high(&self) -> bool { self.key.strip_prefix('f').and_then(|n| n.parse::<u8>().ok()).is_some_and(|n| (1..=12).contains(&n)) }
    fn read(s: &str) -> Option<Keys> {
        let (how, key) = s.split_once(':')?;
        let k = Keys::new(how.parse().ok().filter(|h| *h < 16)?, key);
        let mut c = key.chars();
        let sign = c.next().is_some_and(|c| !c.is_control() && !c.is_whitespace()) && c.next().is_none();
        (sign || k.high() || NAMED.iter().any(|n| n.0 == key)).then_some(k)
    }
    fn write(&self) -> String { format!("{}:{}", self.how, self.key) }
    /// One after the other, as this system shows them.
    pub fn signs(&self) -> Vec<String> {
        const ON_MAC: [(u8, &str); 4] = [(CTRL, "⌃"), (ALT, "⌥"), (SHIFT, "⇧"), (MAIN, "⌘")];
        const ON_PC: [(u8, &str); 3] = [(MAIN, "Ctrl"), (ALT, "Alt"), (SHIFT, "Shift")];
        let held = if MAC { &ON_MAC[..] } else { &ON_PC[..] };
        let key = NAMED.iter().find(|n| n.0 == self.key).map_or_else(|| self.key.to_uppercase(), |n| if MAC { n.1 } else { n.2 }.into());
        held.iter().filter(|h| self.how & h.0 != 0).map(|h| h.1.to_string()).chain([key]).collect()
    }
    pub fn text(&self) -> String { self.signs().join(if MAC { "" } else { "+" }) }
}

/// Ones that Windows people expect in another place than on a Mac.
const ON_WINDOWS: &[(i32, u8, &str)] = &[(20, ALT, "left"), (21, ALT, "right"), (22, MAIN, "h"), (24, 0, "f9"), (40, MAIN, "tab"), (41, MAIN | SHIFT, "tab"), (80, MAIN | SHIFT, "del")];
/// Second ones, for people who come from other browsers. They stay until you give them to something else.
#[cfg(target_os = "macos")]
const ALSO: &[(i32, u8, &str)] = &[(70, 0, "f12"), (14, MAIN | SHIFT, "=")];
#[cfg(not(target_os = "macos"))]
const ALSO: &[(i32, u8, &str)] = &[(10, 0, "f5"), (10, MAIN, "f5"), (10, MAIN | SHIFT, "r"), (70, 0, "f12"), (11, 0, "f3"), (13, SHIFT, "f3"), (4, ALT, "d"), (4, 0, "f6"), (5, MAIN, "f4"), (40, MAIN, "pagedown"), (41, MAIN, "pageup"), (14, MAIN | SHIFT, "+")];
const SETTINGS: i32 = 60;
/// The first tab, the second… These stay together.
fn fixed(tag: i32) -> bool { (51..=58).contains(&tag) }
fn all() -> impl Iterator<Item = (&'static str, i32)> { MENUS.iter().flat_map(|m| m.1).map(|i| (i.0, i.3)).chain([("Settings", SETTINGS)]).filter(|a| app::offers(a.1)) }

/// The keys a command has when nobody changed anything, on this keyboard: ⌘[ is ⌘Ö on a Swedish one, where [ takes three keys.
pub fn usual(tag: i32) -> Option<Keys> {
    let k = plain(tag)?;
    Some(match HERE.with_borrow(|h| h.get(&k.key).cloned()) { Some(key) => Keys { how: k.how, key }, None => k })
}
/// What the menu bar gets. A Mac moves it to the right key by itself, also when you switch to another keyboard.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn in_menu(tag: i32) -> Option<Keys> { let k = now(tag); if k == usual(tag) { plain(tag) } else { k } }
fn plain(tag: i32) -> Option<Keys> {
    if !MAC && let Some(k) = ON_WINDOWS.iter().find(|k| k.0 == tag) { return Some(Keys::new(k.1, k.2)) }
    if tag == SETTINGS { return Some(Keys::new(MAIN, ",")) }
    let i = MENUS.iter().flat_map(|m| m.1).find(|i| i.3 == tag && !i.1.is_empty())?;
    Some(Keys::new(match i.2 { 0 => MAIN, 2 if MAC => MAIN | ALT, _ => MAIN | SHIFT }, match i.1 { "\u{8}" => "back", "\u{f702}" => "left", "\u{f703}" => "right", k => k }))
}

thread_local! {
    /// Signs that are on another key here, and what that one writes. Asked at the start and for Settings.
    static HERE: RefCell<HashMap<String, String>> = RefCell::default();
    /// What you changed. Nothing in it: you took the keys away. A command whose usual ones you gave to another isn't in here, so it has them again
    /// as soon as they are free.
    static CHOSEN: RefCell<HashMap<i32, Option<Keys>>> = RefCell::default();
    /// The tab with the settings in which you are about to press new ones.
    static LISTENS: Cell<u32> = const { Cell::new(0) };
}
/// The menu bar moves a sign to its key a moment after it got it, so not right after a change.
fn look() { let l = plat::signs_here(); HERE.with_borrow_mut(|h| h.extend(l)) }
pub fn start() {
    // Before your own ones are in the menu bar: afterwards it can't tell any more.
    look();
    let kept = app::with(|a| a.store.borrow().get("keys")).and_then(|t| serde_json::from_str::<HashMap<i32, String>>(&t).ok()).unwrap_or_default();
    if kept.is_empty() { return plat::keys_changed() }
    CHOSEN.set(kept.into_iter().filter(|k| changeable(k.0)).filter_map(|(tag, k)| if k.is_empty() { Some((tag, None)) } else { Keys::read(&k).map(|k| (tag, Some(k))) }).collect());
    plat::keys_changed();
}
fn changeable(tag: i32) -> bool { !fixed(tag) && all().any(|a| a.1 == tag) }
pub fn changed(tag: i32) -> bool { CHOSEN.with_borrow(|c| c.contains_key(&tag)) }
/// The keys a command has now.
pub fn now(tag: i32) -> Option<Keys> { CHOSEN.with_borrow(|c| c.get(&tag).cloned()).unwrap_or_else(|| usual(tag).filter(|k| yours(k).is_none())) }
/// The command you gave these keys to.
pub fn yours(k: &Keys) -> Option<i32> { CHOSEN.with_borrow(|c| c.iter().find(|c| c.1.as_ref() == Some(k) && app::offers(*c.0)).map(|c| *c.0)) }
/// The command that has them, whoever gave them to it.
pub fn holder(k: &Keys) -> Option<i32> { yours(k).or_else(|| all().map(|a| a.1).find(|t| now(*t).as_ref() == Some(k))) }

/// Why these can't be used, if they can't.
fn refused(k: &Keys) -> Option<&'static str> {
    let one = |l: &[(u8, &str)]| l.iter().any(|x| x.0 == k.how && x.1 == k.key);
    let (steps, ends) = (["left", "right", "up", "down"].contains(&&*k.key), ["home", "end", "back", "del", "enter", "space", "tab"].contains(&&*k.key));
    const ELSE: &str = "These keys already do something else in every app.";
    if holder(k).is_some_and(fixed) { return Some("These keys go to a tab.") }
    if MAC {
        if !k.high() && k.how & (MAIN | CTRL) == 0 { return Some("Hold ⌘ as well.") }
        let system = [(MAIN, "q"), (MAIN, "h"), (MAIN | ALT, "h"), (MAIN, "m"), (MAIN, "z"), (MAIN | SHIFT, "z"), (MAIN, "x"), (MAIN, "c"), (MAIN, "v"), (MAIN | ALT | SHIFT, "v"), (MAIN, "a"), (CTRL | MAIN, "f"), (CTRL, "tab"), (CTRL | SHIFT, "tab")];
        let writing = steps && [MAIN, MAIN | SHIFT, CTRL].contains(&k.how) || ends && [MAIN, CTRL].contains(&k.how);
        return (one(&system) || writing).then_some(ELSE);
    }
    // Together they are AltGr.
    if k.how & MAIN != 0 && k.how & ALT != 0 { return Some("Ctrl and Alt together write signs on many keyboards.") }
    if !k.high() && k.how & (MAIN | ALT) == 0 { return Some("Hold Ctrl or Alt as well.") }
    let system = [(MAIN, "c"), (MAIN, "v"), (MAIN | SHIFT, "v"), (MAIN, "x"), (MAIN, "z"), (MAIN | SHIFT, "z"), (MAIN, "y"), (MAIN, "a"), (ALT, "f4"), (ALT, "tab"), (ALT | SHIFT, "tab"), (ALT, "space"), (0, "f11")];
    // Alt with an arrow is back and forward, and those two can have others.
    let writing = (steps || ends) && k.how & MAIN != 0 && holder(k).is_none() && usual_of(k).is_none();
    (one(&system) || writing).then_some(ELSE)
}
/// The command that has these at first.
fn usual_of(k: &Keys) -> Option<i32> { all().map(|a| a.1).find(|t| usual(*t).as_ref() == Some(k)) }

/// New keys for a command, none, or its usual ones again. Whatever you had given them to goes back to its usual ones.
fn give(tag: i32, to: Option<Option<Keys>>) -> bool {
    if !changeable(tag) || to.as_ref().and_then(|k| k.as_ref()).is_some_and(|k| refused(k).is_some()) { return false }
    let next = match &to { Some(k) => k.clone(), None => usual(tag) };
    let first = usual(tag);
    CHOSEN.with_borrow_mut(|c| {
        c.retain(|_, k| k.is_none() || *k != next);
        match to { Some(k) if k != first => { c.insert(tag, k); } _ => { c.remove(&tag); } }
    });
    true
}
/// `v` from Settings: the command, and its keys. Nothing for no keys, null for the usual ones. Null alone: the usual ones for all of them.
pub fn set(v: &str) {
    match serde_json::from_str::<Option<(i32, Option<String>)>>(v) {
        Ok(None) => CHOSEN.set(HashMap::new()),
        Ok(Some((tag, None))) => { give(tag, None); }
        Ok(Some((tag, Some(k)))) => { let to = if k.is_empty() { Some(None) } else { Keys::read(&k).map(Some) }; if to.is_none() || !give(tag, to) { return } }
        Err(_) => return,
    }
    let kept: Map<String, Value> = CHOSEN.with_borrow(|c| c.iter().map(|(t, k)| (t.to_string(), k.as_ref().map_or_else(String::new, Keys::write).into())).collect());
    app::with(|a| a.store.borrow().set("keys", &Value::from(kept).to_string()).ok());
    plat::keys_changed();
}
pub fn opening() -> Value { look(); json() }
/// For Settings: what every command has now, and whether that is yours.
pub fn json() -> Value { Value::Object(all().map(|(_, t)| (t.to_string(), json!({"now": now(t).map(|k| k.signs()), "mine": changed(t)}))).collect()) }

// ── pressing new ones ──

/// `on`: this tab waits. Otherwise it doesn't any more, which says nothing about another one.
pub fn listen(tab: u32, on: bool) { if on { LISTENS.set(tab) } else if LISTENS.get() == tab { LISTENS.set(0) } }
pub fn listening() -> bool { LISTENS.get() != 0 }
/// Keys were pressed while Settings waits for new ones: they only go there. False when nobody waits any more. `again`: they are still held down,
/// which is not the second time that takes them from another command.
pub fn hear(w: &Win, k: Option<Keys>, again: bool) -> bool {
    let Some(v) = w.current().filter(|t| t.id == LISTENS.get()).and_then(|t| t.view.borrow().clone()).filter(|v| v.url().starts_with("aphelion://settings")) else { LISTENS.set(0); return false };
    if again { return true }
    let Some(k) = k else { v.run(r#"keyed({"key":"","no":"This key can’t be used."})"#, false); return true };
    let had = holder(&k).or_else(|| ALSO.iter().find(|a| (a.1, a.2) == (k.how, &*k.key)).map(|a| a.0));
    v.run(&format!("keyed({})", json!({"key": k.write(), "say": k.signs(), "no": refused(&k), "of": had, "name": had.and_then(|t| all().find(|a| a.1 == t)).map(|a| a.0)})), false);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    fn k(s: &str) -> Keys { Keys::read(s).unwrap() }
    fn fresh() { CHOSEN.set(HashMap::new()) }
    #[test]
    fn no_two_commands_have_the_same_keys() {
        let l: Vec<(i32, Keys)> = all().filter_map(|a| usual(a.1).map(|k| (a.1, k))).collect();
        for (i, a) in l.iter().enumerate() { for b in &l[i + 1..] { assert!(a.1 != b.1, "{} and {} are both {}", a.0, b.0, a.1.text()) } }
    }
    #[test]
    fn written_down_and_read_again() {
        for s in ["1:t", "3:+", "1::", "4:left", "0:f9", "12:ö", "3:back"] { assert_eq!(k(s).write(), s) }
        for s in ["", "t", "1:", "99:t", "1:ab", "1: ", "1:\n", "0:f13", "x:t"] { assert!(Keys::read(s).is_none(), "{s}") }
        assert_eq!(k("3:t").text(), if MAC { "⇧⌘T" } else { "Ctrl+Shift+T" });
        assert_eq!(k("0:f5").text(), "F5");
    }
    #[test]
    fn a_command_gets_other_keys() {
        fresh();
        // New tab gets the keys of another one, which then has none.
        assert!(give(1, Some(Some(k("3:m")))));
        assert_eq!((now(1), now(19), holder(&k("3:m")), holder(&k("1:t"))), (Some(k("3:m")), None, Some(1), None));
        // Those are free for others, also for one that never had any.
        assert!(give(43, Some(Some(k("1:t")))));
        assert_eq!(yours(&k("1:t")), Some(43));
        // Back to the usual ones: it takes them again, and what it had goes back to where it was.
        assert!(give(1, None));
        assert_eq!((now(1), now(43), changed(1), changed(43)), (Some(k("1:t")), None, false, false));
        assert_eq!((now(19), changed(19)), (Some(k("3:m")), false));
        // What you had given those keys to gets its own back, and not none.
        assert!(give(8, Some(Some(k("3:m")))) && give(30, Some(Some(k("3:m")))));
        assert_eq!((now(8), now(30), now(19), changed(8)), (usual(8), Some(k("3:m")), None, false));
        // Two that change places, and one of them back.
        fresh();
        assert!(give(1, usual(2).map(Some)) && give(2, usual(1).map(Some)));
        assert_eq!((now(1), now(2)), (usual(2), Some(k("1:t"))));
        assert!(give(1, None));
        assert_eq!((now(1), now(2), changed(2)), (usual(1), usual(2), false));
        // What you took away yourself stays away.
        assert!(give(19, Some(None)) && give(1, Some(Some(k("3:m")))) && give(1, None));
        assert_eq!((now(19), changed(19)), (None, true));
        // None at all.
        assert!(give(1, Some(None)));
        assert_eq!((now(1), holder(&k("1:t"))), (None, None));
        fresh();
    }
    #[test]
    fn some_keys_stay_what_they_are() {
        fresh();
        for s in ["1:c", "1:v", "1:a", "0:t", "2:t", "1:3", "0:enter", "1:left"] { assert!(refused(&k(s)).is_some() && !give(1, Some(Some(k(s)))), "{s}") }
        for s in ["3:k", "0:f7", "1:ö", "1:t", "3:tab"] { assert!(refused(&k(s)).is_none() || MAC && s == "3:tab", "{s}") }
        // The first tab, the second… can't be changed, and neither can what isn't there.
        assert!(!give(51, Some(None)) && !give(12345, Some(Some(k("3:k")))));
        assert!(CHOSEN.with_borrow(HashMap::is_empty));
    }
}
