//! The buttons beside the address that you choose, and in which order. The three dots always stay at the end, and what is only sometimes there comes by itself.
use super::{BarLook, Hit};

pub struct Extra { pub key: &'static str, pub icon: &'static str, pub size: f64, pub name: &'static str, /// The command it stands for.
    pub run: i32 }
const fn one(key: &'static str, icon: &'static str, size: f64, name: &'static str, run: i32) -> Extra { Extra { key, icon, size, name, run } }
pub const EXTRAS: &[Extra] = &[
    one("kit", "kit", 17.0, "Extensions", 28), one("split", "split", 18.0, "Split view", 17), one("home", "home", 17.0, "Home", 0), one("bookmarks", "star", 17.5, "All bookmarks", 31),
    one("history", "clock", 16.5, "History", 22), one("downloads", "download", 16.5, "Downloads", 23), one("find", "search", 16.5, "Find on page", 11),
    one("private", "lock", 16.5, "New private window", 3), one("settings", "gear", 17.5, "Settings", 60),
];
impl Extra {
    pub fn of(key: &str) -> Option<&'static Extra> { EXTRAS.iter().find(|e| e.key == key) }
    /// It is doing something right now.
    pub fn lit(&self, l: &BarLook) -> bool { match self.key { "kit" => l.kit, "split" => l.half.is_some(), _ => false } }
    pub fn hit(&self) -> Hit { match self.key { "kit" => Hit::Kit, "split" => Hit::Split, k => Hit::Extra(k) } }
}
/// The ones you chose, from left to right.
#[derive(Clone)]
pub struct Buttons(pub Vec<&'static Extra>);
impl Default for Buttons { fn default() -> Self { Buttons::read("kit,split") } }
impl Buttons {
    /// Written as names with commas. One that a newer Aphelion knows is passed over, and none is there twice.
    pub fn read(t: &str) -> Buttons {
        let mut all: Vec<&'static Extra> = vec![];
        for e in t.split(',').filter_map(|k| Extra::of(k.trim())) { if !all.iter().any(|a| a.key == e.key) { all.push(e) } }
        Buttons(all)
    }
    pub fn says(&self) -> String { self.0.iter().map(|e| e.key).collect::<Vec<_>>().join(",") }
}
/// What is only there while something happens: music, a download, the VPN, and an answer in the chat.
pub fn sometimes(l: &BarLook) -> usize { [l.music.is_some(), l.download.is_some(), l.vpn.is_some(), l.talk.is_some()].iter().filter(|b| **b).count() }
/// As many of yours as there is room for. In a narrow window those farthest from the three dots go first; everything is in their menu too.
/// While something is downloading its own button is there, and one is enough.
pub fn fitting(l: &BarLook, room: usize) -> Vec<&'static Extra> {
    let all: Vec<&'static Extra> = l.buttons.0.iter().filter(|e| e.key != "downloads" || l.download.is_none()).copied().collect();
    all[all.len().saturating_sub(room.max(2))..].to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn your_buttons_are_read_and_written_the_same() {
        for t in ["kit,split", "", "settings,home,kit", "home"] { assert_eq!(Buttons::read(t).says(), t) }
        assert_eq!(Buttons::read("home, teleport,home,,kit").says(), "home,kit");
        assert_eq!(Buttons::default().says(), crate::store::PREFS.iter().find(|p| p.0 == "buttons").unwrap().1);
        for e in EXTRAS { assert!(crate::icons::has(e.icon), "{}", e.key) }
    }
    #[test]
    fn the_nearest_ones_stay_when_there_is_little_room() {
        let mut l = BarLook { buttons: Buttons::read("home,history,downloads,kit"), ..Default::default() };
        let of = |l: &BarLook, n| fitting(l, n).iter().map(|e| e.key).collect::<Vec<_>>();
        assert_eq!((of(&l, 9), of(&l, 3), of(&l, 0)), (vec!["home", "history", "downloads", "kit"], vec!["history", "downloads", "kit"], vec!["downloads", "kit"]));
        l.download = Some(0.5);
        assert_eq!(of(&l, 9), ["home", "history", "kit"]);
    }
}
