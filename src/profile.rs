//! Profiles: separate logins and a separate connection for each, side by side in one window.
use crate::app;

/// How a profile reaches the internet.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Route {
    #[default]
    Normal,
    /// Address lookups go encrypted to a lookup service instead of to the network you are on.
    Lookups,
    Tor,
}
impl Route {
    pub const ALL: [Route; 3] = [Route::Normal, Route::Lookups, Route::Tor];
    pub fn key(self) -> &'static str { match self { Route::Normal => "normal", Route::Lookups => "lookups", Route::Tor => "tor" } }
    pub fn from_key(k: &str) -> Route { Route::ALL.into_iter().find(|r| r.key() == k).unwrap_or_default() }
    pub fn name(self) -> &'static str { match self { Route::Normal => "Normal", Route::Lookups => "Encrypted lookups", Route::Tor => "Tor" } }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Profile {
    /// 0 is Everyday: always there, and it keeps the logins Hush already had.
    pub id: u32,
    pub name: String,
    /// One of `ui::ACCENTS`.
    pub color: String,
    pub route: Route,
    /// Names the profile's website data on disk. Empty for Everyday.
    pub key: String,
}
impl Profile {
    pub fn everyday() -> Profile { Profile { id: 0, name: "Everyday".into(), color: "Silver".into(), route: Route::Normal, key: String::new() } }
    /// The key as systems want it written: 8-4-4-4-12.
    #[cfg_attr(windows, allow(dead_code))]
    pub fn uuid(&self) -> Option<String> {
        let k = &self.key;
        (k.len() == 32 && k.bytes().all(|b| b.is_ascii_hexdigit())).then(|| format!("{}-{}-{}-{}-{}", &k[..8], &k[8..12], &k[12..16], &k[16..20], &k[20..]))
    }
}

pub fn all() -> Vec<Profile> { app::with(|a| a.store.borrow().profiles()) }
/// Everyday when it no longer exists.
pub fn get(id: u32) -> Profile { all().into_iter().find(|p| p.id == id).unwrap_or_else(Profile::everyday) }
/// The profile a site was put in, also for its subdomains.
pub fn of(host: &str) -> Option<u32> { app::with(|a| a.store.borrow().profile_of(host)) }
/// Always open this site in that profile. None: anywhere.
pub fn put(host: &str, id: Option<u32>) { app::with(|a| a.store.borrow().put_site(host, id).ok()); }
/// A new one with its own empty website data.
pub fn add(name: &str, color: &str, route: Route) -> Profile {
    let id = all().iter().map(|p| p.id).max().unwrap_or(0) + 1;
    let p = Profile { id, name: name.trim().chars().take(24).collect(), color: color.into(), route, key: crate::tor::token() };
    save(&p);
    p
}
pub fn save(p: &Profile) { app::with(|a| a.store.borrow().save_profile(p).ok()); }
