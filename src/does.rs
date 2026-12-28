//! What you can do by typing it in the address bar: "mute", "dark", "incognito".
use crate::app::MENUS;

/// One of them: its number in `app::command`, its name, other words people have for it, and its icon.
/// `page`: only when there is a website to do it with.
pub struct Do { pub tag: i32, pub name: &'static str, also: &'static str, pub sign: &'static str, page: bool }
const fn any(tag: i32, name: &'static str, also: &'static str, sign: &'static str) -> Do { Do { tag, name, also, sign, page: false } }
const fn page(tag: i32, name: &'static str, also: &'static str, sign: &'static str) -> Do { Do { tag, name, also, sign, page: true } }
const ALL: &[Do] = &[
    any(3, "New private window", "incognito secret", "lock"),
    any(2, "New window", "open", "plus"),
    any(7, "Reopen closed tab", "undo restore last", "restore"),
    any(17, "Split view", "side by two pages", "split"),
    any(42, "Search tabs", "find open list all", "tabs"),
    any(44, "All groups", "tab", "folder"),
    page(43, "Pin tab", "unpin keep", "tabs"),
    page(19, "Mute tab", "unmute sound silence quiet", "mute"),
    page(30, "Bookmark this page", "save favorite favourite star remove", "star"),
    any(31, "Show bookmarks", "saved favorites favourites", "starred"),
    any(22, "Show history", "visited", "clock"),
    any(23, "Show downloads", "files", "download-tray"),
    any(80, "Delete data", "clear history cookies cache remove erase wipe", "trash"),
    page(24, "Reader", "article text", "reader"),
    page(25, "Pop out video", "picture in pip floating", "pop"),
    page(11, "Find on page", "search text word", "search"),
    page(8, "Print", "paper pdf", "file"),
    page(14, "Zoom in", "bigger larger", "look"),
    page(15, "Zoom out", "smaller", "look"),
    page(16, "Actual size", "zoom reset normal", "look"),
    page(90, "Dark pages", "night mode black theme", "moon"),
    page(91, "Faster video", "speed up", "speed"),
    page(92, "Slower video", "slow down speed", "speed"),
    page(94, "Read aloud", "speak voice listen", "sound"),
    page(95, "Write like a human", "type text", "keyboard"),
    page(18, "Fill saved password", "login sign in", "key"),
    any(28, "Show extensions", "addons add-ons plugins", "kit"),
    any(96, "Get extensions", "chrome store addons add-ons plugins", "kit-plus"),
    any(29, "Speed test", "internet connection wifi", "speed"),
    any(60, "Settings", "preferences options", "gear"),
    any(64, "Keyboard shortcuts", "keys hotkeys", "keyboard"),
    any(62, "Profiles", "accounts", "people"),
    any(68, "Your profile", "handle username account picture badges invite", "person"),
    any(69, "Your cards", "wrapped card collection album year rare", "starred"),
    any(66, "Updates", "version new beta stable channel", "download"),
    any(63, "About Aphelion", "version", "info"),
    page(70, "Developer tools", "devtools inspect elements source", "code"),
    page(71, "Console", "javascript errors", "code"),
];
pub fn known(tag: i32) -> bool { ALL.iter().any(|d| d.tag == tag) }

/// The two that fit best with what was typed so far. True beside one whose name starts just like that.
pub fn find(typed: &str, site: bool, private: bool) -> Vec<(bool, &'static Do)> {
    let t = typed.trim().to_lowercase();
    // An address, or too short to mean anything yet.
    if t.chars().count() < 3 || t.contains(['.', '/', ':']) { return vec![] }
    let has = |words: &str, w: &str| words.to_lowercase().split(' ').any(|x| x.starts_with(w));
    let mut l: Vec<(u8, &Do)> = ALL.iter().filter(|d| (site || !d.page) && !(private && d.tag == 80)).filter_map(|d| {
        let low = d.name.to_lowercase();
        let fit = if low.starts_with(&t) { 0 } else if t.split_whitespace().all(|w| has(d.name, w)) { 1 } else if t.split_whitespace().all(|w| has(d.name, w) || has(d.also, w)) { 2 } else { return None };
        Some((fit, d))
    }).collect();
    l.sort_by_key(|d| d.0);
    l.truncate(2);
    l.into_iter().map(|(n, d)| (n == 0, d)).collect()
}
/// The keys for it, so that you need this list only once. Empty when it has none.
pub fn keys(tag: i32) -> String {
    let mac = cfg!(target_os = "macos");
    if !mac { match tag { 22 => return "Ctrl+H".into(), 24 => return "F9".into(), 80 => return "Ctrl+Shift+Del".into(), _ => {} } }
    let (key, more) = if tag == 60 { (",", 0) } else { match MENUS.iter().flat_map(|m| m.1).find(|i| i.3 == tag && !i.1.is_empty()) { Some(i) => (i.1, i.2), None => return String::new() } };
    let key = if key == "\u{8}" { "⌫".into() } else { key.to_uppercase() };
    match (mac, more) { (true, 0) => format!("⌘{key}"), (true, 1) => format!("⇧⌘{key}"), (true, _) => format!("⌥⌘{key}"), (_, 0) => format!("Ctrl+{key}"), _ => format!("Ctrl+Shift+{key}") }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tags(t: &str, site: bool) -> Vec<i32> { find(t, site, false).into_iter().map(|d| d.1.tag).collect() }
    #[test]
    fn finds_what_you_mean() {
        assert_eq!(tags("mute", true), [19]);
        assert_eq!(tags("incog", false), [3]);
        assert_eq!(tags("clear hist", false), [80]);
        assert_eq!(tags("new", false), [3, 2]);
        assert_eq!(tags("NEW WIN", false), [2, 3]);
        assert_eq!(tags("dark", true), [90]);
    }
    #[test]
    fn stays_away_from_addresses_and_searches() {
        for t in ["ne", "mute.com", "settings/x", "how to mute a tab", "dark side of the moon", ""] { assert!(tags(t, true).is_empty(), "{t}") }
        // Nothing to mute on the home screen.
        assert!(tags("mute", false).is_empty());
        assert!(find("clear", false, true).is_empty());
    }
    #[test]
    fn every_one_has_an_icon_and_is_there_once() {
        for (i, d) in ALL.iter().enumerate() {
            assert!(crate::icons::get(d.sign).iter().any(|p| !p.1.is_empty()), "{}", d.name);
            assert!(ALL[i + 1..].iter().all(|x| x.tag != d.tag), "{}", d.name);
        }
    }
    #[test]
    fn says_the_keys() {
        assert_eq!(keys(3), if cfg!(target_os = "macos") { "⇧⌘N" } else { "Ctrl+Shift+N" });
        assert_eq!(keys(60), if cfg!(target_os = "macos") { "⌘," } else { "Ctrl+," });
        assert_eq!(keys(29), "");
    }
}
