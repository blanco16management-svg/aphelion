//! Everything Aphelion remembers, in one local SQLite file. Private windows never touch it.
use crate::profile::{Profile, Route};
use rusqlite::{Connection, OptionalExtension, params};
use std::any::Any;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

/// An extension as it is saved. The rest of it is in its folder.
pub struct Kept { pub id: String, pub version: String, pub on: bool, pub private: bool, pub web: bool }

pub struct Store {
    pub(crate) db: Connection,
    /// Answers from before, and how much had been written by then. The bar asks the same ten questions for every picture it draws.
    answers: RefCell<(u64, HashMap<&'static str, HashMap<String, Box<dyn Any>>>)>,
    /// Which profile the files came through that you took off the list, for Undo.
    came: RefCell<HashMap<String, u32>>,
    /// And where the bookmarks stood that you took away. Only until Aphelion closes: what is gone leaves nothing in the file.
    stood: RefCell<HashMap<String, (i64, f64)>>,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Page {
    pub url: String,
    pub title: String,
    pub last: i64,
}

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

pub fn data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("APHELION_DATA") {
        return dir.into();
    }
    // Tests never touch what you really have.
    if cfg!(test) {
        return std::env::temp_dir().join("aphelion-tests");
    }
    static AT: OnceLock<PathBuf> = OnceLock::new();
    AT.get_or_init(|| match own_folder() { Some(own) => carry_over(&base(), own.join("Aphelion")), None => settle(&base()) }).clone()
}
/// Where programs keep their data.
fn base() -> PathBuf {
    if cfg!(windows) {
        return PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default());
    }
    if cfg!(target_os = "linux") { return linux_dir("XDG_DATA_HOME", ".local/share") }
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join("Library/Application Support")
}

/// Where a Linux desktop wants such things: at the place it names, and otherwise at the usual one in your folder.
fn linux_dir(name: &str, usual: &str) -> PathBuf {
    std::env::var_os(name).map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(usual))
}

// ── from Hush ──
// Aphelion was called Hush until 1.0. Whoever had it keeps everything.

fn left_behind(base: &Path) -> bool {
    base.join("Hush").is_dir() && std::fs::read_dir(base.join("Aphelion")).map_or(true, |mut d| d.next().is_none())
}
/// Everything still lies in Hush's folder, which a Hush that is running would go on using.
#[cfg_attr(target_os = "linux", allow(dead_code))]
pub fn moving() -> bool { std::env::var_os("APHELION_DATA").is_none() && left_behind(&base()) && own_folder().is_none_or(|o| !o.join("Aphelion").is_dir()) }
/// Moves Hush's folder here the first time. If that doesn't work it is used where it is, so nobody starts empty.
fn settle(base: &Path) -> PathBuf {
    let (old, new) = (base.join("Hush"), base.join("Aphelion"));
    if !left_behind(base) { return new }
    // Only works on an empty folder, which would be in the way.
    let _ = std::fs::remove_dir(&new);
    // On Windows the web engine holds on to its files for a moment after Hush has closed.
    for _ in 0..if cfg!(windows) { 24 } else { 1 } {
        if std::fs::rename(&old, &new).is_ok() { return new }
        std::thread::sleep(std::time::Duration::from_millis(if cfg!(windows) { 250 } else { 0 }));
    }
    old
}

// ── from the version on GitHub to the one from the Microsoft Store ──

/// The edition from the Store has a folder of its own, which Windows deletes together with Aphelion.
#[cfg(windows)]
fn own_folder() -> Option<PathBuf> { crate::plat::shop::folder(&base()) }
#[cfg(not(windows))]
fn own_folder() -> Option<PathBuf> { None }
/// What only makes pages load faster, and is made again by itself. Private windows' folders never move.
const LEAVE: [&str; 9] = ["Cache", "Code Cache", "GPUCache", "GrShaderCache", "ShaderCache", "DawnGraphiteCache", "DawnWebGPUCache", "component_crx_cache", "private"];
/// The first time, everything from the version that was here before is copied, and stays there as well.
/// It gets its name when it is complete, so a start that was cut off begins again.
fn carry_over(base: &Path, own: PathBuf) -> PathBuf {
    if own.is_dir() { return own }
    let full = |d: &PathBuf| std::fs::read_dir(d).is_ok_and(|mut d| d.next().is_some());
    let Some(old) = ["Aphelion", "Hush"].iter().map(|n| base.join(n)).find(full) else { return own };
    let half = own.with_extension("new");
    let _ = std::fs::remove_dir_all(&half);
    if let Err(e) = copy_all(&old, &half) { eprintln!("aphelion: copying {}: {e}", old.display()) }
    if std::fs::rename(&half, &own).is_err() { let _ = std::fs::remove_dir_all(&half); }
    own
}
/// Files before folders, so the database comes first. One that can't be read, such as a lock, doesn't stop the rest.
fn copy_all(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    let mut all: Vec<_> = std::fs::read_dir(from)?.flatten().filter_map(|e| Some((e.file_type().ok()?, e))).collect();
    all.sort_by_key(|e| e.0.is_dir());
    for (kind, e) in all {
        let name = e.file_name();
        if LEAVE.iter().any(|l| name == *l) { continue }
        if kind.is_dir() { copy_all(&e.path(), &to.join(name))? } else if kind.is_file() && let Err(why) = std::fs::copy(e.path(), to.join(&name)) {
            if why.kind() == std::io::ErrorKind::StorageFull { return Err(why) }
        }
    }
    Ok(())
}
/// The database file, which was hush.db. What waits beside it is written into it first, so one rename moves all of it.
/// While a Hush still has it open that fails, and it keeps its name until the next start.
pub fn database(dir: &Path) -> PathBuf {
    let (old, new) = (dir.join("hush.db"), dir.join("aphelion.db"));
    if new.exists() || !old.exists() { return new }
    let whole = || Connection::open(&old)?.query_row("PRAGMA journal_mode=DELETE", [], |r| r.get::<_, String>(0));
    if whole().is_ok_and(|m| m == "delete") && std::fs::rename(&old, &new).is_ok() { new } else { old }
}

/// Browsers Aphelion can copy from: key, name, and where they keep their data on a Mac and on Windows.
const OTHERS: &[(&str, &str, &str, &str)] = &[
    ("chrome", "Chrome", "Google/Chrome", "Google/Chrome/User Data"),
    ("edge", "Edge", "Microsoft Edge", "Microsoft/Edge/User Data"),
    ("brave", "Brave", "BraveSoftware/Brave-Browser", "BraveSoftware/Brave-Browser/User Data"),
    ("arc", "Arc", "Arc/User Data", "Packages/TheBrowserCompany.Arc/LocalCache/Local/Arc/User Data"),
    ("vivaldi", "Vivaldi", "Vivaldi", "Vivaldi/User Data"),
    ("opera", "Opera", "com.operasoftware.Opera", "../Roaming/Opera Software/Opera Stable"),
];
/// Most have the same folder names on Linux as on a Mac.
fn on_linux(key: &str, mac: &'static str) -> &'static str { match key { "chrome" => "google-chrome", "edge" => "microsoft-edge", "vivaldi" => "vivaldi", "opera" => "opera", _ => mac } }
pub struct Other { pub key: &'static str, pub name: &'static str, pub dir: PathBuf }
/// The ones with something to copy, the one used last first.
pub fn others() -> Vec<Other> {
    let base = match std::env::var_os("APHELION_OTHERS").filter(|_| cfg!(feature = "drive")) {
        Some(p) => PathBuf::from(p),
        None if cfg!(windows) => PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()),
        None if cfg!(target_os = "linux") => linux_dir("XDG_CONFIG_HOME", ".config"),
        None => PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join("Library/Application Support"),
    };
    let mut all: Vec<(std::time::SystemTime, Other)> = OTHERS.iter().filter_map(|&(key, name, mac, pc)| {
        let dir = last_used(&base.join(if cfg!(windows) { pc } else if cfg!(target_os = "linux") { on_linux(key, mac) } else { mac }))?;
        let when = ["History"].iter().chain(&MARKS).filter_map(|f| dir.join(f).metadata().ok()?.modified().ok()).max()?;
        Some((when, Other { key, name, dir }))
    }).collect();
    all.sort_by_key(|o| std::cmp::Reverse(o.0));
    all.into_iter().map(|o| o.1).collect()
}
/// The same by key and name, for a page that lists them. Looking takes a moment on a busy disk, so it happens on the side and the page
/// shows what was found last. Only when nobody has looked yet does it wait.
pub fn browsers() -> Vec<(&'static str, &'static str)> {
    if let Some(l) = &*FOUND.lock().unwrap() { return l.clone() }
    find_browsers()
}
static FOUND: std::sync::Mutex<Option<Vec<(&'static str, &'static str)>>> = std::sync::Mutex::new(None);
fn find_browsers() -> Vec<(&'static str, &'static str)> {
    let l: Vec<_> = others().iter().map(|o| (o.key, o.name)).collect();
    *FOUND.lock().unwrap() = Some(l.clone());
    l
}
pub fn look_for_browsers() { std::thread::spawn(find_browsers); }
/// These browsers have profiles too: the one that was open last, or the first.
fn last_used(dir: &Path) -> Option<PathBuf> {
    let full = |d: &PathBuf| ["History"].iter().chain(&MARKS).any(|f| d.join(f).exists());
    let named = || {
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.join("Local State")).ok()?).ok()?;
        let name = v["profile"]["last_used"].as_str()?;
        (!name.contains(['/', '\\', '.'])).then(|| dir.join(name))
    };
    // Older versions of Opera have a single profile, right in the folder.
    named().filter(full).or_else(|| Some(dir.join("Default")).filter(full)).or_else(|| Some(dir.to_path_buf()).filter(full))
}

/// Every setting and what it is until you change it.
pub const PREFS: &[(&str, &str)] = &[
    ("engine", "Google"), ("start", "tabs"), ("accent", "Blue"), ("tint", "1"), ("light", "1"), ("gold", "0"), ("clock", "24"),
    ("scene", "galaxy"), ("home_favs", "1"), ("home_music", "1"), ("home_count", "1"), ("home_me", "1"), ("home_motion", "1"),
    // Your own galaxy and picture, and where everything stands. The galaxy: its colors, arms, how tightly it winds, and where in the noise it lies.
    ("home_galaxy", ""), ("home_picture", ""), ("home_place", ""), ("home_clock", "normal"), ("home_say", "jokes"), ("home_words", ""),
    // What else you want to see there: the day, what you count down to, and the weather in the city you chose.
    ("home_nums", "0"), ("home_sizes", "{}"), ("home_day", "0"), ("home_dates", "[]"), ("home_weather", "0"), ("weather_place", ""), ("weather_unit", ""),
    // A Mac asks for permission first, so there it waits until you turn it on.
    ("home_beat", if cfg!(windows) { "1" } else { "" }),
    ("tabs_at", "top"), ("marks", "1"), ("marks_open", "1"), ("buttons", "kit,split"), ("side_width", "264"), ("side_hidden", "0"), ("groups", "1"), ("sleep", "10"), ("shield", "1"), ("blocking", "standard"), ("lock", "1"), ("save_logins", "1"), ("notify", "1"),
    ("ask_save", "0"), ("folder", ""), ("quit_clear", "0"), ("dock", "bottom"), ("dock_size", "360"), ("dock_width", "480"), ("chat_width", "384"),
    ("update", "1"),
    // Which new versions it gets. Whoever begins with a beta stays with them.
    ("channel", if env!("CARGO_PKG_VERSION_PRE").is_empty() { "stable" } else { "beta" }), ("pop", "0"), ("clean", "1"), ("signal", "1"), ("local", "1"), ("resolver", "Quad9"),
    ("private_engine", ""), ("private_tor", "0"), ("lock_idle", "5"), ("private_hide", "1"), ("private_clip", "0"), ("private_prints", "1"), ("https", "1"),
    // The extensions.
    ("x_dark", "0"), ("x_copy", "0"), ("x_calm", "0"), ("x_calm_shorts", "1"), ("x_calm_next", "1"), ("x_calm_talk", "1"), ("x_focus_time", "50"),
    ("x_focus_sites", "youtube.com instagram.com tiktok.com facebook.com x.com reddit.com twitch.tv netflix.com"),
    // New versions of extensions from the Chrome Web Store.
    ("ext_update", "1"),
    // After so many minutes without you, while music plays, the journey begins by itself. 0: only when you start it.
    ("journey", "0"), ("journey_was", ""),
    // The game for when there is no internet: the best score, and what came of every question (fall.rs). ("best" was the one before it, with the ads.)
    ("fall_best", "0"), ("fall_log", ""), ("best", "0"),
    // Offers a strong password when you make an account.
    ("strong", "1"),
    // Counts what the look back in December shows.
    ("wrapped", "1"),
    // A small tip now and then, in the first two weeks.
    ("tips", "1"),
    // Short recordings of real things when something opens, closes or is done.
    ("sounds", "1"), ("sound_style", "Deep"), ("sound_volume", "normal"),
    // Older history goes by itself after so many days. 0: never.
    ("keep", "0"),
];
pub const ENGINES: &[(&str, &str)] = &[
    ("Google", "https://www.google.com/search?q="), ("DuckDuckGo", "https://duckduckgo.com/?q="), ("Brave Search", "https://search.brave.com/search?q="),
    ("Startpage", "https://www.startpage.com/sp/search?query="), ("Ecosia", "https://www.ecosia.org/search?q="), ("Bing", "https://www.bing.com/search?q="),
];

/// The search engine of normal windows, or the one private windows have for themselves.
pub fn engine(s: &Store, private: bool) -> String { Some(s.pref("private_engine")).filter(|e| private && !e.is_empty()).unwrap_or_else(|| s.pref("engine")) }

/// Asks about a host, then about each address above it, but never about a bare "se" or "com".
fn up<T>(host: &str, ask: impl Fn(&str) -> Option<T>) -> Option<T> {
    let mut h = host;
    loop {
        if let Some(v) = ask(h) { return Some(v) }
        h = h.split_once('.').map(|x| x.1).filter(|x| x.contains('.'))?;
    }
}

/// The favorites of someone who just came.
const FIRST: [(&str, &str); 6] = [("https://www.youtube.com/", "YouTube"), ("https://open.spotify.com/", "Spotify"), ("https://soundcloud.com/", "SoundCloud"), ("https://claude.ai/", "Claude"), ("https://discord.com/app", "Discord"), ("https://github.com/", "GitHub")];
pub fn host_of(url: &str) -> String {
    url::Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(|h| h.trim_start_matches("www.").to_string()))
        .unwrap_or_default()
}

/// How the database was when Aphelion started.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Found { Well, Repaired, Shut }
/// Copies what can still be read out of a damaged database. Every table from both ends, because the damage is often in one place.
fn rescue(from: &Path, to: &Store) -> usize {
    let Ok(old) = Connection::open_with_flags(from, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY) else { return 0 };
    let names = |db: &Connection, t: &str| -> Vec<String> {
        db.prepare(&format!("PRAGMA table_info({t})")).and_then(|mut q| q.query_map([], |r| r.get(1))?.collect()).unwrap_or_default()
    };
    let tables: Vec<String> = to.db.prepare("SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite%'").and_then(|mut q| q.query_map([], |r| r.get(0))?.collect()).unwrap_or_default();
    let mut n = 0;
    let _ = to.db.execute_batch("BEGIN");
    for t in &tables {
        let had = names(&old, t);
        let both: Vec<String> = names(&to.db, t).into_iter().filter(|c| had.contains(c)).collect();
        if both.is_empty() { continue }
        let (cols, holes) = (both.join(","), vec!["?"; both.len()].join(","));
        let Ok(mut put) = to.db.prepare(&format!("INSERT OR IGNORE INTO {t}({cols}) VALUES({holes})")) else { continue };
        for way in ["ASC", "DESC"] {
            let Ok(mut q) = old.prepare(&format!("SELECT {cols} FROM {t} ORDER BY rowid {way}")) else { continue };
            let Ok(mut rows) = q.query([]) else { continue };
            // Ends at the end, or where the damage is.
            while let Ok(Some(r)) = rows.next() {
                let row: Vec<rusqlite::types::Value> = (0..both.len()).filter_map(|i| r.get(i).ok()).collect();
                if row.len() == both.len() { n += put.execute(rusqlite::params_from_iter(row)).unwrap_or(0); }
            }
        }
    }
    let _ = to.db.execute_batch("COMMIT");
    n
}

impl Store {
    /// The database in this folder, whatever state it is in. A damaged one is put aside, and what can be read moves to a new one.
    /// When the file can't be used at all, Aphelion runs without: it opens, but remembers nothing.
    /// `careful`: the last time ended badly, so it is looked through first.
    pub fn start(dir: &Path, careful: bool) -> (Self, Found) {
        use rusqlite::ErrorCode::{DatabaseCorrupt, NotADatabase};
        let at = database(dir);
        let e = match Store::open(&at) {
            Ok(s) if !careful || s.db.query_row("PRAGMA quick_check(1)", [], |r| r.get::<_, String>(0)).is_ok_and(|a| a == "ok") => return (s, Found::Well),
            Ok(_) => None,
            Err(e) => Some(e),
        };
        eprintln!("aphelion: database: {e:?}");
        if e.is_none_or(|e| matches!(e.sqlite_error_code(), Some(DatabaseCorrupt | NotADatabase))) {
            let day = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
            let aside = dir.join(format!("damaged-{day}.db"));
            let with = |p: &Path, end: &str| { let mut n = p.as_os_str().to_owned(); n.push(end); PathBuf::from(n) };
            if std::fs::rename(&at, &aside).is_ok() {
                for end in ["-wal", "-shm"] { let _ = std::fs::rename(with(&at, end), with(&aside, end)); }
                if let Ok(s) = Store::open(&dir.join("aphelion.db")) {
                    let n = rescue(&aside, &s);
                    // Until now it was an empty one, and that is what everything else had heard of.
                    s.mark_places().ok();
                    s.forget_answers();
                    crate::net::rules_changed(&s);
                    eprintln!("aphelion: database: {n} rows are back");
                    return (s, Found::Repaired);
                }
            }
        }
        (Store::open(Path::new(":memory:")).expect("memory"), Found::Shut)
    }
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        #[allow(unused_mut)]
        let mut db = Connection::open(path)?;
        db.execute_batch(
            "PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA secure_delete=ON;
             CREATE TABLE IF NOT EXISTS visits(url TEXT PRIMARY KEY, title TEXT NOT NULL, host TEXT NOT NULL, count INTEGER NOT NULL, last INTEGER NOT NULL);
             CREATE INDEX IF NOT EXISTS visits_last ON visits(last);
             CREATE INDEX IF NOT EXISTS visits_site ON visits(host,count,last);
             DROP INDEX IF EXISTS visits_host;
             CREATE INDEX IF NOT EXISTS visits_top ON visits(host,count,last) WHERE substr(url,1,6)='https:';
             CREATE TABLE IF NOT EXISTS bookmarks(url TEXT PRIMARY KEY, title TEXT NOT NULL, added INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS learned(host TEXT PRIMARY KEY, name TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS taught(host TEXT NOT NULL, words TEXT NOT NULL, name TEXT NOT NULL, at INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS blocked(day INTEGER PRIMARY KEY, n INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS downloads(path TEXT PRIMARY KEY, url TEXT NOT NULL, added INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS open_sites(host TEXT PRIMARY KEY);
             CREATE TABLE IF NOT EXISTS accounts(origin TEXT NOT NULL, user TEXT NOT NULL, PRIMARY KEY(origin,user));
             CREATE TABLE IF NOT EXISTS never(origin TEXT PRIMARY KEY);
             CREATE TABLE IF NOT EXISTS icons(host TEXT PRIMARY KEY, data BLOB NOT NULL);
             CREATE TABLE IF NOT EXISTS allowed(host TEXT NOT NULL, kind TEXT NOT NULL, yes INTEGER NOT NULL, PRIMARY KEY(host,kind));
             CREATE TABLE IF NOT EXISTS profiles(id INTEGER PRIMARY KEY, name TEXT NOT NULL, color TEXT NOT NULL, route TEXT NOT NULL, key TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS profile_sites(host TEXT PRIMARY KEY, profile INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS fixes(host TEXT PRIMARY KEY, level INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS extensions(id TEXT PRIMARY KEY, version TEXT NOT NULL, live INTEGER NOT NULL, private INTEGER NOT NULL, web INTEGER NOT NULL, added INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS sync_items(id TEXT PRIMARY KEY, v TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS settings(k TEXT PRIMARY KEY, v TEXT NOT NULL);",
        )?;
        db.execute_batch(crate::wrapped::TABLE)?;
        db.execute_batch(crate::marks::TABLES)?;
        // Which profile a file came through. Fails when it is already there.
        db.execute("ALTER TABLE downloads ADD COLUMN profile INTEGER NOT NULL DEFAULT 0", []).ok();
        // Aphelion's own pages started with hush:// before 1.0.
        for t in ["visits", "bookmarks", "downloads"] { db.execute(&format!("UPDATE OR IGNORE {t} SET url='aphelion'||substr(url,5) WHERE url>='hush://' AND url<'hush:/0'"), [])?; }
        db.execute(r#"UPDATE settings SET v=replace(v,'"u":"hush://','"u":"aphelion://') WHERE k='session'"#, [])?;
        #[cfg(feature = "drive")]
        crate::drive::count(&mut db);
        let s = Self::with(db)?;
        s.mark_places()?;
        crate::net::rules_changed(&s);
        Ok(s)
    }
    fn with(db: Connection) -> rusqlite::Result<Self> {
        // SQLite's own lower() and LIKE only know A to Z: "Återvinning" was never found with "återvinning".
        // The word has such a letter and is already small, so a text of only A to Z can't have it in it.
        db.create_scalar_function("has", 2, rusqlite::functions::FunctionFlags::SQLITE_UTF8 | rusqlite::functions::FunctionFlags::SQLITE_DETERMINISTIC, |c| {
            let (text, word) = (c.get_raw(0).as_str().unwrap_or(""), c.get_raw(1).as_str().unwrap_or(""));
            Ok(!text.is_ascii() && text.to_lowercase().contains(word))
        })?;
        Ok(Self { db, answers: RefCell::default(), came: RefCell::default(), stood: RefCell::default() })
    }
    /// A second connection to the same file, for seek.rs. It can only read. What it remembers doesn't notice what the first one writes, so
    /// it has to forget that before every question.
    pub fn reader(path: &Path) -> rusqlite::Result<Self> { Self::with(Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX)?) }
    /// Nothing when it is only in memory.
    pub fn path(&self) -> Option<PathBuf> { self.db.path().filter(|p| !p.is_empty()).map(PathBuf::from) }

    /// Asks only when something was written since the last time. Every write counts, whatever it was about, so an answer is never old.
    pub(crate) fn known<T: Clone + 'static>(&self, what: &'static str, of: &str, ask: impl FnOnce() -> T) -> T {
        let now = self.db.total_changes();
        {
            let mut a = self.answers.borrow_mut();
            if a.0 != now || a.1.values().map(|m| m.len()).sum::<usize>() > 400 { *a = (now, HashMap::new()) }
            if let Some(v) = a.1.get(what).and_then(|m| m.get(of)).and_then(|v| v.downcast_ref::<T>()) { return v.clone() }
        }
        let v = ask();
        self.answers.borrow_mut().1.entry(what).or_default().insert(of.into(), Box::new(v.clone()));
        v
    }

    /// A private window looked at sites too.
    pub fn forget_answers(&self) { self.answers.take(); }

    pub fn visit(&self, url: &str, title: &str) -> rusqlite::Result<()> {
        self.db.execute(
            "INSERT INTO visits VALUES(?1,?2,?3,1,?4) ON CONFLICT(url) DO UPDATE SET count=count+1, last=?4,
             title=CASE WHEN ?2='' THEN title ELSE ?2 END",
            params![url, title, host_of(url), now()],
        )?;
        Ok(())
    }

    pub fn retitle(&self, url: &str, title: &str) -> rusqlite::Result<()> {
        self.db.execute("UPDATE visits SET title=?2 WHERE url=?1", params![url, title])?;
        Ok(())
    }

    /// What fits the words you type, from your history, bookmarks and favorites. The start of a site's address wins, then the start of a
    /// word, then how often and how recently you were there.
    pub fn suggest(&self, typed: &str, limit: usize) -> rusqlite::Result<Vec<Page>> {
        let typed = typed.to_lowercase();
        let words: Vec<&str> = typed.split_whitespace().take(8).collect();
        let Some(first) = words.first() else { return Ok(vec![]) };
        let like = |w: &str| w.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_");
        let all = words.iter().enumerate().map(|(i, w)| if w.is_ascii() { format!("(title LIKE ?{0} ESCAPE '\\' OR url LIKE ?{0} ESCAPE '\\')", i + 3) } else { format!("(has(title, ?{0}) OR has(url, ?{0}))", i + 3) }).collect::<Vec<_>>().join(" AND ");
        let mut args: Vec<rusqlite::types::Value> = vec![now().into(), format!("{}%", like(first)).into()];
        args.extend(words.iter().map(|w| if w.is_ascii() { format!("%{}%", like(w)) } else { w.to_string() }.into()));
        let mut q = self.db.prepare_cached(&format!("SELECT url,title,last,count * 1.0 / (1 + max(0, ?1 - last) / 604800.0) AS worth FROM visits WHERE {all} ORDER BY (host LIKE ?2 ESCAPE '\\') DESC, worth DESC LIMIT 60"))?;
        let mut found: Vec<(Page, f64)> = q.query_map(rusqlite::params_from_iter(&args), |r| Ok((Page { url: r.get(0)?, title: r.get(1)?, last: r.get(2)? }, r.get(3)?)))?.collect::<rusqlite::Result<_>>()?;
        // One page has one row, with www. or without.
        fn same(u: &str) -> &str { let u = u.split_once("://").map_or(u, |p| p.1); u.strip_prefix("www.").unwrap_or(u).trim_end_matches('/') }
        let mut seen = std::collections::HashSet::new();
        found.retain(|f| seen.insert(same(&f.0.url).to_string()));
        // What you kept yourself is worth a little more, also when you haven't been there with Aphelion yet.
        let mut q = self.db.prepare_cached(&format!("SELECT url,title,added FROM bookmarks WHERE {all} AND ?1 = ?1 AND ?2 = ?2 LIMIT 60"))?;
        let mut kept: Vec<Page> = q.query_map(rusqlite::params_from_iter(&args), |r| Ok(Page { url: r.get(0)?, title: r.get(1)?, last: r.get(2)? }))?.collect::<rusqlite::Result<_>>()?;
        kept.extend(self.chosen().into_iter().map(|(url, title)| Page { url, title, last: 0 }).filter(|p| { let t = format!("{} {}", p.title, p.url).to_lowercase(); words.iter().all(|w| t.contains(w)) }));
        for p in kept {
            match found.iter_mut().find(|f| same(&f.0.url) == same(&p.url)) { Some(f) => f.1 += 1.0, None => found.push((p, 1.0)) }
        }
        let place = |p: &Page| {
            let title = p.title.to_lowercase();
            if host_of(&p.url).starts_with(first) { 2 } else if words.iter().all(|w| title.split(|c: char| !c.is_alphanumeric()).any(|t| t.starts_with(w))) { 1 } else { 0 }
        };
        found.sort_by(|a, b| place(&b.0).cmp(&place(&a.0)).then(b.1.total_cmp(&a.1)).then(a.0.url.len().cmp(&b.0.url.len())));
        Ok(found.into_iter().map(|f| f.0).take(limit).collect())
    }
    /// The site whose address begins with what you type: "you" is youtube.com. Only one that you have as a favorite or a bookmark, or
    /// opened more than once. What is still missing of its address, and its front door.
    pub fn completes(&self, typed: &str) -> Option<(String, Page)> {
        let t = typed.to_lowercase();
        let t = t.strip_prefix("https://").or(t.strip_prefix("http://")).unwrap_or(&t);
        let t = t.strip_prefix("www.").unwrap_or(t);
        if t.is_empty() || !t.starts_with(char::is_alphanumeric) || !t.chars().all(|c| c.is_alphanumeric() || c == '.' || c == '-') { return None }
        // Its address, what it is worth, its name if you gave it one.
        // This happens before the letter shows, so it only reads the sites that begin like that, and all of it from the index visits_site.
        let mut all: Vec<(String, f64, Option<String>)> = self.db.prepare_cached("SELECT host, sum(count * 1.0 / (1 + max(0, ?3 - last) / 604800.0)), sum(count) FROM visits WHERE host>=?1 AND host<?2 GROUP BY host").ok()?
            .query_map(params![t, format!("{t}\u{10FFFF}"), now()], |r| Ok((r.get::<_, String>(0)?, r.get::<_, f64>(1)?, r.get::<_, i64>(2)?))).ok()?.flatten().filter(|h| h.2 > 1).map(|h| (h.0, h.1, None)).collect();
        let favorites = self.chosen();
        let marks: Vec<String> = self.db.prepare_cached("SELECT url FROM bookmarks WHERE url LIKE ?1").ok()?.query_map([format!("%{t}%")], |r| r.get(0)).ok()?.flatten().collect();
        for (url, name, worth) in favorites.iter().map(|f| (&f.0, Some(&f.1), 2.0)).chain(marks.iter().map(|u| (u, None, 1.0))) {
            let host = host_of(url);
            if !host.starts_with(t) { continue }
            match all.iter_mut().find(|h| h.0 == host) { Some(h) => { h.1 += worth; if h.2.is_none() { h.2 = name.cloned() } } None => all.push((host, worth, name.cloned())) }
        }
        let (host, _, name) = all.into_iter().max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.len().cmp(&a.0.len())).then(b.0.cmp(&a.0)))?;
        let most = |q: &str| self.db.prepare_cached(q).ok()?.query_row([&host], |r| r.get::<_, String>(0)).ok();
        let been = most("SELECT url FROM visits WHERE host=?1 AND substr(url,1,6)='https:' ORDER BY count DESC LIMIT 1").or_else(|| most("SELECT url FROM visits WHERE host=?1 ORDER BY count DESC LIMIT 1"));
        let url = been.or_else(|| favorites.iter().map(|f| &f.0).chain(&marks).find(|u| host_of(u) == host).cloned())?;
        let front = format!("{}/", url::Url::parse(&url).ok()?.origin().ascii_serialization());
        let title = name.or_else(|| self.db.query_row("SELECT title FROM visits WHERE url=?1 AND title<>'' AND length(title)<40", [&front], |r| r.get(0)).ok()).unwrap_or_else(|| site_name(&host));
        Some((host[t.len()..].into(), Page { url: front, title, last: 0 }))
    }

    /// A week of made-up pages, bookmarks and downloads, to look at Aphelion's own pages with something on them.
    #[cfg(test)]
    pub fn pretend(&self) {
        let sites = [("https://en.wikipedia.org/wiki/", "Wikipedia", ["Aphelion", "Andromeda Galaxy", "Halley’s Comet", "Lagrange point"]), ("https://www.youtube.com/watch?v=", "YouTube", ["How a black hole bends light", "Lo-fi for a long night", "Building a telescope at home", "The quiet of deep space"]),
            ("https://github.com/rust-lang/", "GitHub", ["rust-lang/rust: Empowering everyone to build reliable software", "Pull requests", "Issues", "cargo"]), ("https://www.nytimes.com/", "The New York Times", ["A long look at the night sky", "Cooking: weeknight pasta", "The Crossword", "Travel"]),
            ("https://mail.example.com/", "", ["Inbox (3)", "Your ticket for Friday", "Re: photos", "Drafts"]), ("https://www.dn.se/", "DN", ["Senaste nytt", "Kultur", "Ekonomi", "Väder"])];
        for i in 0..96usize {
            let (base, site, names) = &sites[(i * 5 + i / 7) % sites.len()];
            let name = names[(i / 3) % 4];
            let (url, title) = (format!("{base}{}?{i}", name.replace(' ', "_")), if site.is_empty() { name.to_string() } else { format!("{name} - {site}") });
            let at = now() - (i * i * 60 + i * 420) as i64;
            self.db.execute("INSERT OR REPLACE INTO visits VALUES(?1,?2,?3,1,?4)", params![url, title, host_of(&url), at]).unwrap();
            if i % 9 == 0 { self.db.execute("INSERT OR REPLACE INTO bookmarks(url,title,added) VALUES(?1,?2,?3)", params![url, title, at]).unwrap(); }
        }
        for (i, f) in ["Cargo.toml", "Cargo.lock", "README.md", "gone/telescope-manual.pdf", "gone/moon.png"].iter().enumerate() { self.add_download(f, "https://files.example.org/x").unwrap(); self.db.execute("UPDATE downloads SET added=?2 WHERE path=?1", params![f, now() - 50000 * i as i64]).unwrap(); }
    }
    pub fn history(&self, find: &str, limit: usize) -> rusqlite::Result<Vec<Page>> {
        let find = find.to_lowercase();
        let fits = if find.is_ascii() { "instr(lower(title||' '||url), ?1)>0" } else { "has(title||' '||url, ?1)" };
        self.pages(&format!("SELECT url,title,last FROM visits WHERE {fits} ORDER BY last DESC LIMIT ?2"), params![find, limit as i64])
    }

    /// One entry per site: its front door, ranked by all visits to it. Every new tab asks, so it has an index with all it needs: visits_top.
    pub fn top_sites(&self, limit: usize) -> rusqlite::Result<Vec<Page>> {
        let mut rows = self.pages(
            "SELECT 'https://'||host||'/', host, max(last) FROM visits WHERE host<>'' AND substr(url,1,6)='https:' GROUP BY host ORDER BY sum(count) DESC LIMIT ?1",
            params![limit as i64],
        )?;
        for p in &mut rows {
            p.title = site_name(&p.title);
        }
        Ok(rows)
    }

    fn pages(&self, sql: &str, args: impl rusqlite::Params) -> rusqlite::Result<Vec<Page>> {
        let mut q = self.db.prepare_cached(sql)?;
        q.query_map(args, |r| Ok(Page { url: r.get(0)?, title: r.get(1)?, last: r.get(2)? }))?.collect()
    }

    pub fn clear_history(&self) -> rusqlite::Result<()> {
        self.year_gone()?;
        self.db.execute_batch("DELETE FROM visits; DELETE FROM downloads; DELETE FROM blocked; DELETE FROM icons; DELETE FROM settings WHERE k LIKE 'zoom:%'; VACUUM;")
    }

    /// Everything older than so many days. True when there was something. It is overwritten in the file (secure_delete), and gone from what waits beside the file as well.
    pub fn tidy(&self, days: i64) -> rusqlite::Result<bool> {
        let from = now() - days * 86400;
        let n = self.db.execute("DELETE FROM visits WHERE last<?1", [from])? + self.db.execute("DELETE FROM downloads WHERE added<?1", [from])? + self.db.execute("DELETE FROM blocked WHERE day<?1", [from / 86400])? + usize::from(self.year_tidy(days)?);
        if n == 0 { return Ok(false) }
        self.db.execute("DELETE FROM settings WHERE k LIKE 'zoom:%' AND substr(k, 6) NOT IN (SELECT host FROM visits)", [])?;
        // Bookmarks and favorites keep their icons.
        let mut stay: Vec<String> = self.bookmarks()?.iter().map(|b| host_of(&b.url)).collect();
        stay.extend(self.favorites().iter().map(|f| host_of(&f.0)));
        let old: Vec<String> = self.db.prepare("SELECT host FROM icons WHERE host NOT IN (SELECT host FROM visits)")?.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        for h in old.iter().filter(|h| !stay.contains(h)) { self.db.execute("DELETE FROM icons WHERE host=?1", [h])?; }
        self.db.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")?;
        Ok(true)
    }
    /// Gives back the room that deleted things left in the file, when that is a good part of it. This writes the whole file again, so never while somebody is doing something.
    pub fn shrink(&self) -> rusqlite::Result<bool> {
        let n = |what: &str| self.db.query_row(&format!("PRAGMA {what}"), [], |r| r.get::<_, i64>(0));
        let (free, all) = (n("freelist_count")?, n("page_count")?);
        if free < 250 || free * 5 < all { return Ok(false) }
        self.db.execute_batch("VACUUM;").map(|_| true)
    }
    /// Only what was added in the last `secs` seconds.
    pub fn clear_since(&self, secs: i64) -> rusqlite::Result<()> {
        let from = now() - secs;
        self.db.execute("DELETE FROM visits WHERE last>=?1", [from])?;
        self.db.execute("DELETE FROM downloads WHERE added>=?1", [from])?;
        self.year_undone(secs)?;
        self.db.execute("DELETE FROM settings WHERE k LIKE 'zoom:%' AND substr(k, 6) NOT IN (SELECT host FROM visits)", [])?;
        self.db.execute_batch("VACUUM;")
    }

    pub fn forget(&self, url: &str) -> rusqlite::Result<()> {
        let title: String = self.db.query_row("SELECT title FROM visits WHERE url=?1", [url], |r| r.get(0)).optional()?.unwrap_or_default();
        self.db.execute("DELETE FROM visits WHERE url=?1", [url])?;
        self.year_forgets(url, &title)
    }

    pub fn is_bookmarked(&self, url: &str) -> bool {
        self.known("bookmark", url, || self.db.prepare_cached("SELECT 1 FROM bookmarks WHERE url=?1").and_then(|mut q| q.exists([url])).unwrap_or(false))
    }

    /// Returns whether the page is bookmarked afterwards.
    /// Something you removed from a list, and want back after all.
    pub fn put_back(&self, kind: &str, url: &str, name: &str, last: i64) -> rusqlite::Result<()> {
        match kind {
            "history" => self.db.execute("INSERT OR IGNORE INTO visits VALUES(?1,?2,?3,1,?4)", params![url, name, host_of(url), last]),
            "bookmarks" => self.db.execute("INSERT OR IGNORE INTO bookmarks(url,title,added) VALUES(?1,?2,?3)", params![url, name, last]).and_then(|n| self.stand_again(url).map(|_| n)),
            // With the profile it came through: getting it again has to go the same way.
            "downloads" => self.db.execute("INSERT OR IGNORE INTO downloads(path,url,added,profile) VALUES(?1,?2,?3,?4)", params![name, url, last, self.came.borrow_mut().remove(name).unwrap_or(0)]),
            _ => Ok(0),
        }.map(|_| ())
    }
    pub fn toggle_bookmark(&self, url: &str, title: &str) -> rusqlite::Result<bool> {
        let stood = self.db.query_row("SELECT folder,place FROM marks WHERE url=?1", [url], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
        if self.db.execute("DELETE FROM bookmarks WHERE url=?1", [url])? > 0 {
            if let Some(at) = stood { self.stood.borrow_mut().insert(url.into(), at); }
            self.mark_place(url)?;
            return Ok(false);
        }
        self.db.execute("INSERT INTO bookmarks(url,title,added) VALUES(?1,?2,?3)", params![url, title, now()])?;
        self.stand_again(url)?;
        Ok(true)
    }
    /// Back where it stood, if its folder is still there. Otherwise at the end, like a new one.
    fn stand_again(&self, url: &str) -> rusqlite::Result<()> {
        if let Some((folder, at)) = self.stood.borrow_mut().remove(url) { self.db.execute("INSERT OR IGNORE INTO marks SELECT ?1,?2,?3 WHERE ?2=0 OR EXISTS(SELECT 1 FROM folders WHERE id=?2)", params![url, folder, at])?; }
        self.mark_place(url)
    }

    /// As another device has it. Nothing: it was deleted there.
    pub fn set_bookmark(&self, url: &str, is: Option<(&str, i64)>) -> rusqlite::Result<()> {
        match is {
            Some((title, added)) => self.db.execute("INSERT OR REPLACE INTO bookmarks(url,title,added) VALUES(?1,?2,?3)", params![url, title, added]),
            None => self.db.execute("DELETE FROM bookmarks WHERE url=?1", [url]),
        }?;
        self.mark_place(url)?;
        self.forget_answers();
        Ok(())
    }
    // ── what sync saw last ──
    pub fn sync_rows(&self) -> Vec<(String, String)> { self.db.prepare("SELECT id,v FROM sync_items").and_then(|mut q| q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect()).unwrap_or_default() }
    pub fn sync_put(&self, rows: &[(String, String)]) -> rusqlite::Result<()> {
        let t = self.db.unchecked_transaction()?;
        for (id, v) in rows { t.execute("INSERT OR REPLACE INTO sync_items VALUES(?1,?2)", [id, v])?; }
        t.commit()
    }
    pub fn sync_forget(&self) -> rusqlite::Result<()> { self.db.execute("DELETE FROM sync_items", []).map(|_| ()) }
    pub fn bookmarks(&self) -> rusqlite::Result<Vec<Page>> {
        self.pages("SELECT url,title,added FROM bookmarks ORDER BY added DESC, rowid DESC", [])
    }

    /// A page you moved to a group by hand: its site, and the words it is about. The newest say the most, and very old ones go.
    pub fn teach(&self, t: &crate::group::Taught) -> rusqlite::Result<()> {
        let words = t.words.join(" ");
        self.db.execute("DELETE FROM taught WHERE host=?1 AND words=?2", [&t.host, &words])?;
        self.db.execute("INSERT INTO taught VALUES(?1,?2,?3,?4)", params![t.host, words, t.name, now()])?;
        self.db.execute("DELETE FROM taught WHERE rowid NOT IN (SELECT rowid FROM taught ORDER BY at DESC, rowid DESC LIMIT 300)", []).map(|_| ())
    }
    /// Before 1.3 it was a whole site at a time. Those still count where nothing else says more.
    pub fn taught(&self) -> rusqlite::Result<Vec<crate::group::Taught>> {
        Ok(self.known("taught", "", || self.db.prepare("SELECT host, words, name FROM (SELECT host, words, name, 0 AS old, at, rowid AS n FROM taught UNION ALL SELECT host, '', name, 1, 0, rowid FROM learned) ORDER BY old DESC, at, n")
            .and_then(|mut q| q.query_map([], |r| Ok(crate::group::Taught { host: r.get(0)?, words: r.get::<_, String>(1)?.split_whitespace().map(String::from).collect(), name: r.get(2)? }))?.collect::<rusqlite::Result<Vec<_>>>()).unwrap_or_default()))
    }

    pub fn count_blocked(&self, day: i64, n: i64) -> rusqlite::Result<()> {
        self.db.execute("INSERT INTO blocked VALUES(?1,?2) ON CONFLICT(day) DO UPDATE SET n=n+?2", [day, n])?;
        Ok(())
    }

    pub fn blocked(&self, day: i64) -> i64 {
        self.db.query_row("SELECT n FROM blocked WHERE day=?1", [day], |r| r.get(0)).unwrap_or(0)
    }

    /// Everything that was ever stopped, and the first day of it.
    pub fn blocked_all(&self) -> Option<(i64, i64)> {
        self.db.query_row("SELECT sum(n), min(day) FROM blocked", [], |r| Ok((r.get(0)?, r.get(1)?))).ok()
    }

    pub fn add_download(&self, path: &str, url: &str) -> rusqlite::Result<()> {
        self.db.execute("INSERT OR REPLACE INTO downloads(path,url,added) VALUES(?1,?2,?3)", params![path, url, now()])?;
        Ok(())
    }

    /// So getting it again goes the same way, with the same logins.
    pub fn download_came_by(&self, path: &str, profile: u32) -> rusqlite::Result<()> {
        self.db.execute("UPDATE downloads SET profile=?2 WHERE path=?1", params![path, profile]).map(|_| ())
    }
    pub fn download_way(&self, url: &str) -> Option<u32> {
        self.db.query_row("SELECT profile FROM downloads WHERE url=?1 ORDER BY added DESC", [url], |r| r.get(0)).optional().ok().flatten()
    }

    pub fn downloads(&self) -> rusqlite::Result<Vec<Page>> {
        self.pages("SELECT url,path,added FROM downloads ORDER BY added DESC LIMIT 200", [])
    }

    pub fn forget_download(&self, path: &str) -> rusqlite::Result<()> {
        if let Some(p) = self.db.query_row("SELECT profile FROM downloads WHERE path=?1", [path], |r| r.get(0)).optional()? { self.came.borrow_mut().insert(path.into(), p); }
        self.db.execute("DELETE FROM downloads WHERE path=?1", [path]).map(|_| ())
    }
    pub fn forget_downloads(&self) -> rusqlite::Result<()> {
        self.db.execute("DELETE FROM downloads", []).map(|_| ())
    }

    /// Sites where the shield is off.
    pub fn is_open(&self, host: &str) -> bool {
        self.known("open", host, || self.db.query_row("SELECT 1 FROM open_sites WHERE host=?1", [host], |_| Ok(())).is_ok())
    }
    pub fn set_open(&self, host: &str, open: bool) -> rusqlite::Result<()> {
        self.db.execute(if open { "INSERT OR IGNORE INTO open_sites VALUES(?1)" } else { "DELETE FROM open_sites WHERE host=?1" }, [host])?;
        crate::net::rules_changed(self);
        Ok(())
    }

    pub fn accounts(&self, origin: &str) -> rusqlite::Result<Vec<String>> {
        Ok(self.known("accounts", origin, || self.db.prepare_cached("SELECT user FROM accounts WHERE origin=?1 ORDER BY user").and_then(|mut q| q.query_map([origin], |r| r.get(0))?.collect::<rusqlite::Result<Vec<String>>>()).unwrap_or_default()))
    }
    /// Everything saved at this address or at any other secure one, for whoever knows which of those are the same site.
    pub fn site_accounts(&self, origin: &str) -> Vec<(String, String)> {
        self.known("offers", origin, || self.db.prepare_cached("SELECT origin,user FROM accounts WHERE origin=?1 OR origin LIKE 'https:%' ORDER BY user,origin").and_then(|mut q| q.query_map([origin], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<Vec<(String, String)>>>()).unwrap_or_default())
    }
    pub fn all_accounts(&self) -> rusqlite::Result<Vec<(String, String)>> {
        let mut q = self.db.prepare_cached("SELECT origin,user FROM accounts ORDER BY origin,user")?;
        q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect()
    }
    pub fn add_account(&self, origin: &str, user: &str) -> rusqlite::Result<()> {
        self.db.execute("INSERT OR IGNORE INTO accounts VALUES(?1,?2)", [origin, user])?;
        Ok(())
    }
    /// Many at once: all of them or none.
    pub fn add_accounts(&self, all: &[(String, String)]) -> rusqlite::Result<()> {
        let tx = self.db.unchecked_transaction()?;
        for (origin, user) in all { self.add_account(origin, user)? }
        tx.commit()
    }
    pub fn remove_account(&self, origin: &str, user: &str) -> rusqlite::Result<()> {
        self.db.execute("DELETE FROM accounts WHERE origin=?1 AND user=?2", [origin, user])?;
        Ok(())
    }
    pub fn never_save(&self, origin: &str) -> rusqlite::Result<()> {
        self.db.execute("INSERT OR IGNORE INTO never VALUES(?1)", [origin])?;
        Ok(())
    }
    pub fn is_never(&self, origin: &str) -> bool {
        self.db.query_row("SELECT 1 FROM never WHERE origin=?1", [origin], |_| Ok(())).is_ok()
    }

    pub fn set_icon(&self, host: &str, data: &[u8]) -> rusqlite::Result<()> {
        self.db.execute("INSERT OR REPLACE INTO icons VALUES(?1,?2)", params![host, data])?;
        Ok(())
    }
    pub fn icon(&self, host: &str) -> Option<Vec<u8>> {
        self.db.query_row("SELECT data FROM icons WHERE host=?1", [host], |r| r.get(0)).ok()
    }

    pub fn get(&self, k: &str) -> Option<String> {
        self.known("setting", k, || self.db.query_row("SELECT v FROM settings WHERE k=?1", [k], |r| r.get(0)).optional().ok().flatten())
    }

    pub fn pref(&self, k: &str) -> String {
        self.get(k).unwrap_or_else(|| PREFS.iter().find(|p| p.0 == k).map_or("", |p| p.1).into())
    }
    pub fn on(&self, k: &str) -> bool {
        self.pref(k) == "1"
    }

    /// What a site may do: kind is notifications, camera, microphone or local (your own network). None means it still has to ask.
    pub fn allowed(&self, host: &str, kind: &str) -> Option<bool> {
        self.db.query_row("SELECT yes FROM allowed WHERE host=?1 AND kind=?2", [host, kind], |r| r.get(0)).optional().ok().flatten()
    }
    pub fn allow(&self, host: &str, kind: &str, yes: Option<bool>) -> rusqlite::Result<()> {
        match yes {
            Some(y) => self.db.execute("INSERT OR REPLACE INTO allowed VALUES(?1,?2,?3)", params![host, kind, y])?,
            None => self.db.execute("DELETE FROM allowed WHERE host=?1 AND kind=?2", [host, kind])?,
        };
        crate::net::rules_changed(self);
        Ok(())
    }
    pub fn all_allowed(&self) -> rusqlite::Result<Vec<(String, String, bool)>> {
        self.db.prepare("SELECT host,kind,yes FROM allowed ORDER BY host,kind")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect()
    }
    pub fn open_sites(&self) -> rusqlite::Result<Vec<String>> {
        self.db.prepare("SELECT host FROM open_sites ORDER BY host")?.query_map([], |r| r.get(0))?.collect()
    }
    // ── profiles ──

    /// Everyday first, always.
    pub fn profiles(&self) -> Vec<Profile> {
        self.known("profiles", "", || {
            let mut all: Vec<Profile> = self.db.prepare("SELECT id,name,color,route,key FROM profiles ORDER BY id")
                .and_then(|mut q| q.query_map([], |r| Ok(Profile { id: r.get(0)?, name: r.get(1)?, color: r.get(2)?, route: Route::from_key(&r.get::<_, String>(3)?), key: r.get(4)? }))?.collect()).unwrap_or_default();
            if all.first().is_none_or(|p| p.id != 0) { all.insert(0, Profile::everyday()) }
            all
        })
    }
    pub fn save_profile(&self, p: &Profile) -> rusqlite::Result<()> {
        self.db.execute("INSERT OR REPLACE INTO profiles VALUES(?1,?2,?3,?4,?5)", params![p.id, p.name, p.color, p.route.key(), p.key]).map(|_| ())
    }
    /// Its sites open anywhere again. Everyday can't be removed.
    pub fn drop_profile(&self, id: u32) -> rusqlite::Result<()> {
        if id == 0 { return Ok(()) }
        self.db.execute("DELETE FROM profile_sites WHERE profile=?1", [id])?;
        self.db.execute("DELETE FROM profiles WHERE id=?1", [id]).map(|_| ())
    }
    /// Keys of removed profiles whose website data still has to be erased.
    pub fn to_drop(&self) -> Vec<String> { self.get("drops").unwrap_or_default().split_whitespace().map(String::from).collect() }
    pub fn drop_later(&self, key: &str) -> rusqlite::Result<()> { let mut l = self.to_drop(); l.push(key.into()); self.set("drops", &l.join(" ")) }
    pub fn dropped(&self, key: &str) -> rusqlite::Result<()> { let mut l = self.to_drop(); l.retain(|k| k != key); self.set("drops", &l.join(" ")) }
    pub fn put_site(&self, host: &str, id: Option<u32>) -> rusqlite::Result<()> {
        match id {
            Some(id) => self.db.execute("INSERT OR REPLACE INTO profile_sites VALUES(?1,?2)", params![host, id])?,
            None => self.db.execute("DELETE FROM profile_sites WHERE host=?1", [host])?,
        };
        Ok(())
    }
    pub fn profile_sites(&self) -> rusqlite::Result<Vec<(String, u32)>> {
        self.db.prepare("SELECT host,profile FROM profile_sites ORDER BY host")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect()
    }
    pub fn profile_of(&self, host: &str) -> Option<u32> {
        self.known("profile of", host, || up(host, |h| self.db.query_row("SELECT profile FROM profile_sites WHERE host=?1", [h], |r| r.get(0)).optional().ok().flatten()))
    }

    /// How far "Fix this page" went on a site: 0 to `net::FIX_MAX`.
    pub fn fix(&self, host: &str) -> u8 {
        self.known("fix", host, || up(host, |h| self.db.query_row("SELECT level FROM fixes WHERE host=?1", [h], |r| r.get(0)).optional().ok().flatten()).unwrap_or(0))
    }
    pub fn set_fix(&self, host: &str, level: u8) -> rusqlite::Result<()> {
        if level == 0 { self.db.execute("DELETE FROM fixes WHERE host=?1", [host])? } else { self.db.execute("INSERT OR REPLACE INTO fixes VALUES(?1,?2)", params![host, level])? };
        crate::net::rules_changed(self);
        Ok(())
    }
    pub fn fixes(&self) -> rusqlite::Result<Vec<(String, u8)>> {
        self.db.prepare("SELECT host,level FROM fixes ORDER BY host")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect()
    }

    /// Extensions from the Chrome Web Store or a folder, the oldest first.
    pub fn extensions(&self) -> Vec<Kept> {
        let all = |s: &str| -> rusqlite::Result<Vec<Kept>> { self.db.prepare(s)?.query_map([], |r| Ok(Kept { id: r.get(0)?, version: r.get(1)?, on: r.get(2)?, private: r.get(3)?, web: r.get(4)? }))?.collect() };
        all("SELECT id,version,live,private,web FROM extensions ORDER BY added, id").unwrap_or_default()
    }
    pub fn save_extension(&self, e: &crate::ext::Ext) -> rusqlite::Result<()> {
        self.db.execute("INSERT INTO extensions VALUES(?1,?2,?3,?4,?5,?6) ON CONFLICT(id) DO UPDATE SET version=?2, live=?3, private=?4, web=?5", params![e.id, e.dir.file_name().and_then(|n| n.to_str()).unwrap_or("0"), e.on, e.private, e.web, now()]).map(|_| ())
    }
    pub fn drop_extension(&self, id: &str) -> rusqlite::Result<()> { self.db.execute("DELETE FROM extensions WHERE id=?1", [id]).map(|_| ()) }

    pub fn unlearn(&self) -> rusqlite::Result<()> {
        self.db.execute_batch("DELETE FROM learned; DELETE FROM taught;")
    }

    /// Favorites on the home screen: yours once you change them, your most visited sites until then.
    /// The favorites you chose, or those that Aphelion begins with. Not the ones that only stand there because you go there often.
    fn chosen(&self) -> Vec<(String, String)> {
        self.get("favs").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_else(|| FIRST.map(|(u, t)| (u.into(), t.into())).into())
    }
    pub fn favorites(&self) -> Vec<(String, String)> {
        if let Some(v) = self.get("favs").and_then(|s| serde_json::from_str(&s).ok()) {
            return v;
        }
        let mut out: Vec<(String, String)> = self.top_sites(6).unwrap_or_default().into_iter().map(|p| (p.url, p.title)).collect();
        for (u, t) in FIRST {
            if out.len() < 6 && !out.iter().any(|f| f.1 == t) {
                out.push((u.into(), t.into()));
            }
        }
        out
    }

    pub fn set(&self, k: &str, v: &str) -> rusqlite::Result<()> {
        self.db.execute("INSERT OR REPLACE INTO settings VALUES(?1,?2)", [k, v])?;
        if matches!(k, "shield" | "local" | "resolver") { crate::net::rules_changed(self) }
        Ok(())
    }

    /// Bookmarks and history from another browser. Works on a copy, so that one can stay open. Never reads passwords or cookies.
    /// What can't be read doesn't take the rest with it: it only matters when there is nothing else.
    pub fn import(&mut self, profile: &Path) -> Result<(usize, usize), String> {
        let (mut marks, mut wrong) = (vec![], None);
        for f in MARKS {
            let Ok(text) = std::fs::read_to_string(profile.join(f)) else { continue };
            match serde_json::from_str::<serde_json::Value>(&text) {
                Ok(v) => marks.extend(crate::marks::from_chrome(&v)),
                Err(e) => wrong = Some(e.to_string()),
            }
        }
        let visits = if profile.join("History").exists() { read_visits(&profile.join("History")).unwrap_or_else(|e| { wrong = Some(e); vec![] }) } else { vec![] };
        if marks.is_empty() && visits.is_empty() { return Err(wrong.unwrap_or_else(|| "There was nothing to copy.".into())) }
        self.take_in(marks, visits)
    }
    /// The file that every browser can save its bookmarks to: Safari, Firefox and all the others.
    pub fn import_file(&mut self, file: &Path) -> Result<usize, String> {
        if file.metadata().map_err(|e| e.to_string())?.len() > 50_000_000 { return Err("That file is too large.".into()) }
        let mut data = std::fs::read(file).map_err(|e| e.to_string())?;
        // Safari packs everything it saves into one file. Only the bookmarks are read: there can be passwords next to them.
        if data.starts_with(b"PK") {
            let is = |p: &Path| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("html")) && !p.components().any(|c| c.as_os_str() == "__MACOSX");
            data = crate::ext::unzip(&data).and_then(|l| l.into_iter().find(|f| is(&f.0))).ok_or("There are no bookmarks in that file.")?.1;
        }
        let marks = crate::marks::from_html(&String::from_utf8_lossy(&data));
        if marks.is_empty() { return Err("There are no bookmarks in that file.".into()) }
        self.take_in(marks, vec![]).map(|n| n.0)
    }
    /// How many bookmarks and visited pages there are. Two browsers often have the same ones, so what was copied doesn't add up to it.
    pub fn amounts(&self) -> (i64, i64) {
        let n = |t: &str| self.db.query_row(&format!("SELECT count(*) FROM {t}"), [], |r| r.get(0)).unwrap_or(0);
        (n("bookmarks"), n("visits"))
    }
    /// Every address once, in all of it or in nothing.
    fn take_in(&mut self, marks: Vec<crate::marks::Mark>, visits: Vec<Visit>) -> Result<(usize, usize), String> {
        let save = || -> rusqlite::Result<usize> {
            let tx = self.db.unchecked_transaction()?;
            let n = self.take_marks(&marks)?;
            for (url, title, n, last) in &visits {
                tx.execute("INSERT OR IGNORE INTO visits VALUES(?1,?2,?3,?4,?5)", params![url, title, host_of(url), n.max(&1), last])?;
            }
            tx.commit().map(|_| n)
        };
        Ok((save().map_err(|e| e.to_string())?, visits.len()))
    }
}

/// Where Chrome and its relatives keep bookmarks. The second holds those of the account, for whoever is signed in to the browser.
const MARKS: [&str; 2] = ["Bookmarks", "AccountBookmarks"];
type Visit = (String, String, i64, i64);
fn read_visits(from: &Path) -> Result<Vec<Visit>, String> {
    let tmp = data_dir().join("import.tmp");
    let read = || -> rusqlite::Result<Vec<Visit>> {
        let src = Connection::open(&tmp)?;
        // Chromium counts microseconds from 1601.
        let mut q = src.prepare(
            "SELECT url, ifnull(title,''), visit_count, last_visit_time/1000000-11644473600 FROM urls WHERE hidden=0 AND url LIKE 'http%' ORDER BY last_visit_time DESC LIMIT 20000",
        )?;
        q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect()
    };
    let got = std::fs::copy(from, &tmp).map_err(|e| e.to_string()).and_then(|_| read().map_err(|e| e.to_string()));
    for ext in ["", "-wal", "-shm", "-journal"] {
        let _ = std::fs::remove_file(format!("{}{ext}", tmp.display()));
    }
    got
}

/// A title without the site's name around it, for a tab that already shows the site's icon: "Rain - Wikipedia" is "Rain".
pub fn short_title(title: &str, host: &str) -> String {
    let plain = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
    let site = plain(&site_name(host));
    let own = |s: &str| { let s = plain(s); s.len() > 2 && (s == site || plain(host).contains(&s) || site.len() > 3 && s.starts_with(&site) && s.len() < site.len() + 24) };
    let mut left = title;
    for gap in [" - ", " – ", " — ", " | ", " · ", " • "] {
        while let Some((a, _)) = left.rsplit_once(gap).filter(|(a, b)| own(b) && !a.trim().is_empty()) { left = a.trim() }
        while let Some((_, b)) = left.split_once(gap).filter(|(a, b)| own(a) && !b.trim().is_empty()) { left = b.trim() }
    }
    left.into()
}

/// "open.spotify.com" → "Spotify"
pub fn site_name(host: &str) -> String {
    let parts: Vec<&str> = host.split('.').collect();
    let two_part_suffix = parts.len() > 2 && matches!(parts[parts.len() - 2], "co" | "com" | "org" | "net" | "ac" | "gov");
    let i = parts.len().saturating_sub(if two_part_suffix { 3 } else { 2 });
    let name = match parts.get(i).copied().unwrap_or(host) {
        "youtube" => return "YouTube".into(),
        "github" => return "GitHub".into(),
        "duckduckgo" => return "DuckDuckGo".into(),
        "soundcloud" => return "SoundCloud".into(),
        // Abbreviations: BBC, SVT, DN.
        n if n.len() <= 3 && n.is_ascii() => return n.to_uppercase(),
        n => n,
    };
    let mut c = name.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

/// The secret code that opens the game at any time, however it is spaced and in capitals or not.
fn opens_game(t: &str) -> bool { t.len() < 40 && t.chars().filter(|c| !c.is_whitespace()).collect::<String>().eq_ignore_ascii_case("1224gamez") }
/// What the address bar does with typed text: a site if it looks like one, otherwise DuckDuckGo.
pub fn resolve(typed: &str, engine: &str) -> String {
    let t = typed.trim();
    if opens_game(t) { return crate::fall::PAGE.into() }
    let lower = t.to_ascii_lowercase();
    if ["http://", "https://", "aphelion://", "file://"].iter().any(|s| lower.starts_with(s)) {
        return t.into();
    }
    if t.contains(char::is_whitespace) { return search(t, engine) }
    let host = t.split(['/', '?', '#']).next().unwrap_or("");
    let port = host.rsplit_once(':').filter(|(_, p)| p.parse::<u16>().is_ok());
    let bare = port.map_or(host, |(h, _)| h);
    let more = port.is_some() || host.len() < t.len();
    let named = bare.chars().any(char::is_alphabetic) && !bare.starts_with(['.', '-']) && bare.chars().all(|c| c.is_alphanumeric() || "-._".contains(c));
    // This computer and what is on your own network. One word alone is a search, unless something says it is an address: nas/, nas:5000.
    let own = bare.parse::<std::net::Ipv4Addr>().is_ok() || bare.starts_with('[') && bare.ends_with(']') && bare[1..bare.len() - 1].parse::<std::net::Ipv6Addr>().is_ok()
        || bare == "localhost" || named && crate::net::is_own_name(&bare.to_ascii_lowercase()) && (bare.contains('.') || port.is_some() || t.len() == host.len() + 1);
    // Tor's own sites are encrypted by Tor, and most have no other address than this.
    let onion = crate::net::is_onion(bare);
    // An ending nobody can register means it is something else: node.js, notes.txt. With more behind it, it is an address after all.
    let ending = bare.rsplit_once('.').is_some_and(|(h, e)| !h.is_empty() && e.chars().count() >= 2 && (e.chars().all(char::is_alphabetic) || e.starts_with("xn--")));
    let known = || url::Host::parse(bare).ok().is_some_and(|h| psl::suffix(h.to_string().as_bytes()).is_some_and(|s| s.is_known()));
    if own || onion || named && ending && (more || known()) { return format!("{}://{t}", if own || onion { "http" } else { "https" }) }
    search(t, engine)
}
/// Typed without saying how, so the secure address was only a guess: the other one, if that is what it turns out to need.
pub fn guessed(typed: &str, url: &str) -> Option<String> {
    let rest = url.strip_prefix("https://")?;
    (rest == typed.trim()).then(|| format!("http://{rest}"))
}
/// Always a search, also when it looks like an address.
pub fn search(text: &str, engine: &str) -> String {
    let q: String = url::form_urlencoded::byte_serialize(text.as_bytes()).collect();
    format!("{}{q}", ENGINES.iter().find(|e| e.0 == engine).unwrap_or(&ENGINES[0]).1)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn mem() -> Store {
        Store::open(Path::new(":memory:")).unwrap()
    }
    #[test]
    fn old_history_goes_by_itself() {
        let s = mem();
        for (u, days) in [("https://new.se/", 0), ("https://week.se/", 6), ("https://old.se/", 8), ("https://kept.se/", 40)] {
            s.visit(u, "T").unwrap();
            s.db.execute("UPDATE visits SET last=?1 WHERE url=?2", params![now() - days * 86400 - 5, u]).unwrap();
            s.set_icon(&host_of(u), b"i").unwrap();
            s.set(&format!("zoom:{}", host_of(u)), "1.5").unwrap();
        }
        s.toggle_bookmark("https://kept.se/", "K").unwrap();
        s.add_download("/a", "https://old.se/a").unwrap();
        s.db.execute("UPDATE downloads SET added=?1", [now() - 9 * 86400]).unwrap();
        assert!(s.tidy(7).unwrap());
        let mut left: Vec<String> = s.history("", 9).unwrap().into_iter().map(|p| p.url).collect();
        left.sort();
        assert_eq!(left, ["https://new.se/", "https://week.se/"]);
        assert!(s.downloads().unwrap().is_empty() && s.icon("old.se").is_none() && s.icon("kept.se").is_some() && s.icon("week.se").is_some());
        assert!(s.get("zoom:old.se").is_none() && s.get("zoom:week.se").is_some() && s.is_bookmarked("https://kept.se/"));
        assert!(!s.tidy(7).unwrap());
        // Nothing to win by writing the file again.
        assert!(!s.shrink().unwrap());
    }
    #[test]
    fn the_profile_used_last_is_the_one_to_copy() {
        let d = std::env::temp_dir().join(format!("aphelion-others-{}", std::process::id()));
        for p in ["Default", "Profile 2"] { std::fs::create_dir_all(d.join(p)).unwrap(); }
        assert_eq!(last_used(&d), None);
        std::fs::write(d.join("Default/Bookmarks"), "{}").unwrap();
        std::fs::write(d.join("Local State"), r#"{"profile":{"last_used":"Profile 2"}}"#).unwrap();
        assert_eq!(last_used(&d), Some(d.join("Default")));
        std::fs::write(d.join("Profile 2/History"), "").unwrap();
        assert_eq!(last_used(&d), Some(d.join("Profile 2")));
        std::fs::write(d.join("Local State"), r#"{"profile":{"last_used":"../../elsewhere"}}"#).unwrap();
        assert_eq!(last_used(&d), Some(d.join("Default")));
        std::fs::remove_dir_all(&d).unwrap();
    }
    /// The answers it keeps have to be the ones it would get, after every kind of write.
    #[test]
    fn an_answer_is_never_old() {
        let s = mem();
        s.forget_answers();
        for _ in 0..2 { assert!(!s.is_bookmarked("https://a.se/") && !s.is_open("a.se") && s.fix("a.se") == 0 && s.accounts("https://a.se").unwrap().is_empty() && s.pref("tint") == "1" && s.taught().unwrap().is_empty()) }
        let asked = || s.answers.borrow().1.values().map(|m| m.len()).sum::<usize>();
        assert_eq!(asked(), 6);
        s.toggle_bookmark("https://a.se/", "A").unwrap();
        assert!(s.is_bookmarked("https://a.se/") && s.is_bookmarked("https://a.se/"));
        s.toggle_bookmark("https://a.se/", "A").unwrap();
        assert!(!s.is_bookmarked("https://a.se/"));
        s.set_open("a.se", true).unwrap();
        assert!(s.is_open("a.se"));
        s.set_open("a.se", false).unwrap();
        assert!(!s.is_open("a.se"));
        s.set_fix("a.se", 2).unwrap();
        assert_eq!((s.fix("a.se"), s.fix("www.b.a.se")), (2, 2));
        s.set_fix("a.se", 0).unwrap();
        assert_eq!((s.fix("a.se"), s.fix("www.b.a.se")), (0, 0));
        s.add_account("https://a.se", "me").unwrap();
        assert_eq!(s.accounts("https://a.se").unwrap(), ["me"]);
        s.remove_account("https://a.se", "me").unwrap();
        assert!(s.accounts("https://a.se").unwrap().is_empty());
        s.set("tint", "0").unwrap();
        assert_eq!(s.pref("tint"), "0");
        s.set("zoom:a.se", "1.5").unwrap();
        assert_eq!(s.get("zoom:a.se").as_deref(), Some("1.5"));
        s.clear_history().unwrap();
        assert_eq!((s.get("zoom:a.se"), s.pref("tint").as_str()), (None, "0"));
        s.forget_answers();
        assert_eq!(asked(), 0);
    }
    #[test]
    fn profiles_and_their_sites() {
        let s = mem();
        assert_eq!(s.profiles(), [Profile::everyday()]);
        let bank = Profile { id: 1, name: "Bank".into(), color: "Green".into(), route: Route::Lookups, key: "0123456789abcdef0123456789abcdef".into() };
        s.save_profile(&bank).unwrap();
        assert_eq!(s.profiles(), [Profile::everyday(), bank.clone()]);
        assert_eq!(bank.uuid().unwrap(), "01234567-89ab-cdef-0123-456789abcdef");
        s.put_site("swedbank.se", Some(1)).unwrap();
        assert_eq!((s.profile_of("online.swedbank.se"), s.profile_of("notswedbank.se"), s.profile_of("se")), (Some(1), None, None));
        s.drop_profile(1).unwrap();
        s.drop_profile(0).unwrap();
        assert_eq!((s.profiles().len(), s.profile_of("swedbank.se")), (1, None));
        s.set_fix("news.se", 2).unwrap();
        assert_eq!((s.fix("m.news.se"), s.fix("other.se")), (2, 0));
        s.set_fix("news.se", 0).unwrap();
        assert!(s.fixes().unwrap().is_empty());
    }
    #[test]
    fn tab_titles_leave_out_the_site() {
        for (title, host, short) in [
            ("Rain - Wikipedia", "en.wikipedia.org", "Rain"), ("Rain – Wikipedia, the free encyclopedia", "en.wikipedia.org", "Rain"),
            ("GitHub - rust-lang/rust: Empowering everyone", "github.com", "rust-lang/rust: Empowering everyone"), ("Lo-fi beats - live - YouTube", "youtube.com", "Lo-fi beats - live"),
            ("GitHub · Change is constant · GitHub · GitHub", "github.com", "Change is constant"), ("GitHub · GitHub", "github.com", "GitHub"), ("YouTube", "youtube.com", "YouTube"), ("Love - it", "reddit.com", "Love - it"), (" - Wikipedia", "wikipedia.org", " - Wikipedia"), ("Anna | Ben", "example.com", "Anna | Ben"),
        ] { assert_eq!(short_title(title, host), short) }
    }
    #[test]
    fn address_bar() {
        assert_eq!(resolve("youtube.com", "Google"), "https://youtube.com");
        for code in ["1224gamez", " 1224 Gamez ", "1224GAMEZ"] { assert_eq!(resolve(code, "Google"), crate::fall::PAGE) }
        for other in ["1224games", "1224gamez.com", "play 1224gamez"] { assert_ne!(resolve(other, "Google"), crate::fall::PAGE) }
        assert_eq!(resolve("localhost:3000/a", "Google"), "http://localhost:3000/a");
        assert_eq!(resolve("127.0.0.1", "Google"), "http://127.0.0.1");
        assert_eq!(resolve("abcdef.onion/a", "Google"), "http://abcdef.onion/a");
        assert_eq!(resolve("www.abcdef.ONION", "Google"), "http://www.abcdef.ONION");
        assert_eq!(resolve("https://abcdef.onion", "Google"), "https://abcdef.onion");
        assert_eq!(resolve("hur gör man å", "Google"), "https://www.google.com/search?q=hur+g%C3%B6r+man+%C3%A5");
        for (t, to) in [("youtube.com/@name", "https://youtube.com/@name"), ("example.com/a?b=c@d", "https://example.com/a?b=c@d"), ("example.com:8443", "https://example.com:8443"), ("nas.local", "http://nas.local"), ("a.localhost:3000", "http://a.localhost:3000"), ("nas:5000", "http://nas:5000"), ("printer/", "http://printer/"), ("[::1]:8080/x", "http://[::1]:8080/x"),
            ("192.168.1.1/login", "http://192.168.1.1/login"), ("köpa.se", "https://köpa.se"), ("пример.рф", "https://пример.рф"), ("xn--e1afmkfd.xn--p1ai", "https://xn--e1afmkfd.xn--p1ai"), ("a.b.co.uk", "https://a.b.co.uk"), ("site.unknownending/x", "https://site.unknownending/x"), ("my_page.github.io", "https://my_page.github.io")] { assert_eq!(resolve(t, "Google"), to, "{t}") }
        assert_eq!(guessed(" example.com/a ", "https://example.com/a").as_deref(), Some("http://example.com/a"));
        assert_eq!((guessed("https://example.com", "https://example.com"), guessed("cats", "https://duckduckgo.com/?q=cats"), guessed("nas.local", "http://nas.local")), (None, None, None));
        for q in ["what is 3.5", "node.js tutorial", "node.js", "notes.txt", "and/or", "3:30", "a..b", ".com", "me@mail.com/x", "example.com/a b", "3.14", "me@mail.com", "hello", "javascript:alert(1)"] {
            assert!(resolve(q, "DuckDuckGo").starts_with("https://duckduckgo.com/?q="), "{q} → {}", resolve(q, ""));
        }
    }
    #[test]
    fn a_site_is_completed_while_you_type() {
        let s = mem();
        let of = |t: &str| s.completes(t).map(|(rest, p)| (rest, p.url, p.title));
        let is = |rest: &str, url: &str, title: &str| Some((rest.to_string(), url.to_string(), title.to_string()));
        // The favorites that Aphelion begins with, from the first minute on.
        assert_eq!(of("you"), is("tube.com", "https://www.youtube.com/", "YouTube"));
        for t in ["www.you", "https://you", "https://www.you", "YOU"] { assert_eq!(of(t), of("you"), "{t}") }
        assert_eq!(of("youtube.com"), is("", "https://www.youtube.com/", "YouTube"));
        // Once isn't enough, twice is. It leads to the front door, not to the page you were on.
        s.visit("https://news.example/today?id=4", "Today").unwrap();
        assert_eq!(of("new"), None);
        s.visit("https://news.example/today?id=5", "Today").unwrap();
        assert_eq!(of("new"), is("s.example", "https://news.example/", "News"));
        s.visit("https://news.example/", "The News").unwrap();
        assert_eq!(of("new"), is("s.example", "https://news.example/", "The News"));
        // The one you use more, and the shorter one when that is the same.
        for _ in 0..3 { s.visit("https://newer.example/", "Newer").unwrap(); s.visit("https://newer.example/a", "Newer").unwrap(); }
        assert_eq!(of("new").unwrap().1, "https://newer.example/");
        // A bookmark counts without a visit. A site without encryption keeps its address.
        s.db.execute("INSERT INTO bookmarks(url,title,added) VALUES('http://old.example/list','List',0)", []).unwrap();
        assert_eq!(of("old"), is(".example", "http://old.example/", "OLD"));
        // Nothing for what can't be the start of an address.
        for t in ["", "www.", "https://", "you tube", "youtube.com/", "%", "_ou", ".com", "-", "zzz"] { assert_eq!(of(t), None, "{t}") }
    }
    #[test]
    fn capital_letters_of_every_language_are_found() {
        let s = Store::open(Path::new(":memory:")).unwrap();
        s.visit("https://avfall.example/a", "Återvinning i Örebro").unwrap();
        s.visit("https://shop.example/b", "ЧАСЫ and Ελλάδα").unwrap();
        for (typed, at) in [("återvinning", "a"), ("Återvinning", "a"), ("ÅTER", "a"), ("örebro åter", "a"), ("i örebro", "a"), ("часы", "b"), ("ελλάδα shop", "b"), ("ÅTERVINNING Q", "")] {
            assert_eq!(s.suggest(typed, 9).unwrap().iter().map(|p| p.url.rsplit('/').next().unwrap()).collect::<Vec<_>>().join(""), at, "{typed}");
        }
        for (typed, n) in [("återvinning", 1), ("ÖREBRO", 1), ("avfall", 1), ("Часы", 1), ("ä", 0), ("", 2)] { assert_eq!(s.history(typed, 9).unwrap().len(), n, "{typed}"); }
    }
    #[test]
    fn suggestions_prefer_site_start() {
        let s = mem();
        for _ in 0..5 { s.visit("https://example.com/youtube", "about youtube").unwrap(); }
        s.visit("https://www.youtube.com/", "YouTube").unwrap();
        assert_eq!(s.suggest("you", 5).unwrap()[0].url, "https://www.youtube.com/");
        assert!(s.suggest("100%", 5).unwrap().is_empty());
        // Every word counts, in any order, and what you kept is found before you ever went there.
        s.visit("https://en.wikipedia.org/wiki/Silence", "Silence - Wikipedia").unwrap();
        s.db.execute("INSERT INTO bookmarks(url,title,added) VALUES('https://recipes.example/pasta','Easy pasta',0)", []).unwrap();
        for (q, url) in [("wiki silence", "https://en.wikipedia.org/wiki/Silence"), ("silence wikipedia", "https://en.wikipedia.org/wiki/Silence"), ("pasta", "https://recipes.example/pasta"), ("spotify", "https://open.spotify.com/")] { assert_eq!(s.suggest(q, 5).unwrap().first().map(|p| p.url.as_str()), Some(url), "{q}") }
        assert_eq!(s.top_sites(1).unwrap()[0].title, "Example");
    }
    #[test]
    fn settings_permissions_and_favorites() {
        let s = mem();
        assert_eq!((s.pref("engine").as_str(), s.on("shield"), s.on("ask_save")), ("Google", true, false));
        assert_eq!(s.allowed("a.se", "camera"), None);
        s.allow("a.se", "camera", Some(false)).unwrap();
        assert_eq!((s.allowed("a.se", "camera"), s.allowed("a.se", "microphone")), (Some(false), None));
        s.allow("a.se", "camera", None).unwrap();
        assert!(s.all_allowed().unwrap().is_empty());
        assert_eq!(s.favorites().len(), 6);
        s.set("favs", "[]").unwrap();
        assert!(s.favorites().is_empty());
    }
    /// Undo in the lists: it is back with its name, its site and its time, and nothing that came in between is lost.
    #[test]
    fn what_was_removed_comes_back() {
        let s = Store::open(Path::new(":memory:")).unwrap();
        s.pretend();
        let first = |l: Vec<Page>| { let p = &l[1]; (p.url.clone(), p.title.clone(), p.last) };
        let (h, b, d) = (first(s.history("", 9999).unwrap()), first(s.bookmarks().unwrap()), first(s.downloads().unwrap()));
        let all = |s: &Store| [s.history("", 9999), s.bookmarks(), s.downloads()].map(|l| l.unwrap().into_iter().map(|p| (p.url, p.title, p.last)).collect::<Vec<_>>());
        let mut before = all(&s);
        s.forget(&h.0).unwrap();
        assert!(s.is_bookmarked(&b.0));
        s.toggle_bookmark(&b.0, "").unwrap();
        assert!(!s.is_bookmarked(&b.0));
        s.download_came_by(&d.1, 3).unwrap();
        s.forget_download(&d.1).unwrap();
        assert!(all(&s).iter().zip(&before).all(|(a, b)| a.len() + 1 == b.len()));
        for (kind, p) in [("history", &h), ("bookmarks", &b), ("downloads", &d)] { s.put_back(kind, &p.0, &p.1, p.2).unwrap() }
        assert!(s.is_bookmarked(&b.0));
        let mut after = all(&s);
        for l in before.iter_mut().chain(&mut after) { l.sort() }
        assert_eq!(before, after);
        // Getting it again goes the way it came, like through Tor.
        assert_eq!(s.db.query_row("SELECT profile FROM downloads WHERE path=?1", [&d.1], |r| r.get::<_, i64>(0)).unwrap(), 3);
        // Visited again before you pressed Undo: the newer visit stays.
        s.forget(&h.0).unwrap();
        s.visit(&h.0, "Newer").unwrap();
        s.put_back("history", &h.0, &h.1, h.2).unwrap();
        assert_eq!(s.history(&h.0, 1).unwrap()[0].title, "Newer");
        s.put_back("else", "x", "x", 1).unwrap();
    }
    #[test]
    fn bookmarks_toggle() {
        let s = mem();
        assert!(s.toggle_bookmark("https://a.se/", "A").unwrap());
        assert!(s.is_bookmarked("https://a.se/"));
        assert!(!s.toggle_bookmark("https://a.se/", "A").unwrap());
        assert!(s.bookmarks().unwrap().is_empty());
    }
    #[test]
    fn names() {
        for (h, n) in [("open.spotify.com", "Spotify"), ("bbc.co.uk", "BBC"), ("svt.se", "SVT"), ("youtube.com", "YouTube"), ("localhost", "Localhost")] {
            assert_eq!(site_name(h), n);
        }
    }
    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("aphelion-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    #[test]
    fn what_was_in_hush_moves_along() {
        let d = folder("move");
        let (old, new) = (d.join("Hush"), d.join("Aphelion"));
        // Nobody had Hush: the new folder, and nothing is made yet.
        assert_eq!((settle(&d), left_behind(&d), new.exists()), (new.clone(), false, false));
        std::fs::create_dir_all(old.join("web/Default")).unwrap();
        std::fs::write(old.join("web/Default/Cookies"), "c").unwrap();
        // An empty folder in the way doesn't count.
        std::fs::create_dir(&new).unwrap();
        assert!(left_behind(&d));
        assert_eq!(settle(&d), new);
        assert!(!old.exists() && std::fs::read_to_string(new.join("web/Default/Cookies")).unwrap() == "c");
        // Someone opens an old Hush again: Aphelion keeps what it has.
        std::fs::create_dir(&old).unwrap();
        std::fs::write(old.join("hush.db"), "other").unwrap();
        assert_eq!((left_behind(&d), settle(&d)), (false, new.clone()));
        assert!(new.join("web/Default/Cookies").exists() && old.join("hush.db").exists());
        std::fs::remove_dir_all(d).unwrap();
    }
    #[cfg(unix)]
    #[test]
    fn a_folder_that_will_not_move_is_used_where_it_is() {
        use std::os::unix::fs::PermissionsExt;
        let d = folder("stuck");
        let may = |m: u32| std::fs::set_permissions(&d, std::fs::Permissions::from_mode(m)).unwrap();
        std::fs::create_dir(d.join("Hush")).unwrap();
        std::fs::write(d.join("Hush/hush.db"), "x").unwrap();
        may(0o500);
        let got = settle(&d);
        may(0o700);
        assert_eq!(got, d.join("Hush"));
        assert!(!d.join("Aphelion").exists() && d.join("Hush/hush.db").exists());
        // The next start tries again.
        assert_eq!(settle(&d), d.join("Aphelion"));
        assert!(d.join("Aphelion/hush.db").exists());
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn the_store_edition_starts_with_what_was_here() {
        let d = std::env::temp_dir().join(format!("aphelion-carry-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (old, own) = (d.join("Aphelion"), d.join("Packages/x/LocalState/Aphelion"));
        // Nothing here before: nothing is made.
        assert_eq!((carry_over(&d, own.clone()), own.exists()), (own.clone(), false));
        for (f, t) in [("aphelion.db", "tabs"), ("web/Default/Cookies", "in"), ("web/Default/Cache/1", "big"), ("private/7/x", "secret")] { let f = old.join(f); std::fs::create_dir_all(f.parent().unwrap()).unwrap(); std::fs::write(f, t).unwrap(); }
        // A start that was cut off left a half.
        std::fs::create_dir_all(own.with_extension("new").join("half")).unwrap();
        carry_over(&d, own.clone());
        let read = |f: &str| std::fs::read_to_string(own.join(f)).ok();
        assert_eq!((read("aphelion.db").as_deref(), read("web/Default/Cookies").as_deref()), (Some("tabs"), Some("in")));
        assert!(!own.join("web/Default/Cache").exists() && !own.join("private").exists() && !own.join("half").exists() && !own.with_extension("new").exists());
        // The old version keeps its own, and only the first start copies.
        assert!(old.join("aphelion.db").exists());
        std::fs::write(own.join("aphelion.db"), "newer").unwrap();
        carry_over(&d, own.clone());
        assert_eq!(read("aphelion.db").as_deref(), Some("newer"));
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn the_old_database_gets_its_new_name_whole() {
        let d = folder("db");
        assert_eq!(database(&d), d.join("aphelion.db"));
        let old = Store::open(&d.join("hush.db")).unwrap();
        old.visit("https://a.se/", "A").unwrap();
        // Hush still has it open, and part of it is only in the file beside it.
        assert!(d.join("hush.db-wal").exists());
        assert_eq!(database(&d), d.join("hush.db"));
        old.visit("https://b.se/", "B").unwrap();
        drop(old);
        assert_eq!(database(&d), d.join("aphelion.db"));
        assert!(!d.join("hush.db").exists() && !d.join("hush.db-wal").exists());
        assert_eq!(Store::open(&database(&d)).unwrap().history("", 9).unwrap().len(), 2);
        // Later starts leave it alone, also when an old one turns up beside it.
        std::fs::write(d.join("hush.db"), "other").unwrap();
        assert_eq!(database(&d), d.join("aphelion.db"));
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn a_crash_loses_nothing_on_the_way_to_the_new_name() {
        let d = folder("crash");
        let old = Store::open(&d.join("live.db")).unwrap();
        old.visit("https://a.se/", "A").unwrap();
        // What a Hush that was killed leaves: the file, and the newest changes still beside it.
        for e in ["", "-wal"] { std::fs::copy(d.join(format!("live.db{e}")), d.join(format!("hush.db{e}"))).unwrap(); }
        assert!(std::fs::metadata(d.join("hush.db-wal")).unwrap().len() > 0);
        assert_eq!(Store::open(&database(&d)).unwrap().history("", 9).unwrap()[0].url, "https://a.se/");
        drop(old);
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn saved_hush_addresses_still_open() {
        let d = folder("old-addresses");
        let at = d.join("hush.db");
        let s = Store::open(&at).unwrap();
        for u in ["hush://settings#passwords", "https://hush.se/?u=hush://x", "hushed://a"] { s.visit(u, "hush://title").unwrap(); s.toggle_bookmark(u, "T").unwrap(); }
        s.set("session", r#"[{"at":1,"tabs":[{"p":true,"t":"about \"u\":\"hush://x","u":"hush://newtab"},{"t":"H","u":"https://hush.se/"},{"t":"S","u":"hush://settings#home"}]}]"#).unwrap();
        s.set("favs", r#"[["https://hush.se/","Hush"]]"#).unwrap();
        drop(s);
        let s = Store::open(&at).unwrap();
        let mut seen: Vec<String> = s.history("", 9).unwrap().into_iter().map(|p| p.url).collect();
        seen.sort();
        assert_eq!(seen, ["aphelion://settings#passwords", "https://hush.se/?u=hush://x", "hushed://a"]);
        assert!(s.is_bookmarked("aphelion://settings#passwords") && !s.is_bookmarked("hush://settings#passwords") && s.is_bookmarked("https://hush.se/?u=hush://x"));
        let v: serde_json::Value = serde_json::from_str(&s.get("session").unwrap()).unwrap();
        let t = |i: usize, k: &str| v[0]["tabs"][i][k].as_str().unwrap().to_string();
        assert_eq!([t(0, "u"), t(1, "u"), t(2, "u"), t(0, "t")], ["aphelion://newtab", "https://hush.se/", "aphelion://settings#home", r#"about "u":"hush://x"#]);
        assert_eq!(s.favorites(), [("https://hush.se/".to_string(), "Hush".to_string())]);
        drop(s);
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn imports_a_made_up_brave_profile() {
        let d = std::env::temp_dir().join(format!("aphelion-import-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        // SAFETY: this is the only test that reads or writes APHELION_DATA.
        unsafe { std::env::set_var("APHELION_DATA", &d) };
        std::fs::write(d.join("Bookmarks"), r#"{"roots":{"bar":{"type":"folder","children":[{"type":"url","url":"https://b.se/","name":"B"},{"type":"url","url":"javascript:1","name":"x"}]}}}"#).unwrap();
        let c = Connection::open(d.join("History")).unwrap();
        c.execute_batch("CREATE TABLE urls(url,title,visit_count,last_visit_time,hidden); INSERT INTO urls VALUES('https://h.se/','H',3,13400000000000000,0),('chrome://x','x',1,1,0);").unwrap();
        drop(c);
        let mut s = mem();
        assert_eq!(s.import(&d).unwrap(), (1, 1));
        assert_eq!(s.history("", 9).unwrap()[0].last, 13400000000 - 11644473600);
        assert!(!d.join("import.tmp").exists());
        // A history that can't be read, or a broken second file, doesn't take the bookmarks with it.
        std::fs::write(d.join("History"), "this is no database, and it is long enough to be looked at as one".repeat(20)).unwrap();
        std::fs::write(d.join("AccountBookmarks"), "{").unwrap();
        let mut s = mem();
        assert_eq!(s.import(&d).unwrap(), (1, 0));
        // With nothing else to show, it says what went wrong.
        std::fs::remove_file(d.join("Bookmarks")).unwrap();
        assert!(mem().import(&d).is_err());
        assert!(!d.join("import.tmp").exists());
        std::fs::remove_dir_all(d).unwrap();
    }

    /// Saved by Safari, Firefox and Chrome: small and large letters, folders, signs written out, and links that aren't pages.
    #[test]
    fn imports_a_saved_file() {
        let t = "<!DOCTYPE NETSCAPE-Bookmark-file-1>\n<DL><p>\n<DT><H3 FOLDED>Åäö</H3>\n<DL><p>\n<DT><A HREF=\"https://a.se/?x=1&amp;y=2\" ADD_DATE=\"1\">Q &amp; A &#39;ö&#x27; &x</A>\n<dt><a add_date='1' href='http://b.se/'>B</a>\n<DT><A HREF=\"javascript:alert(1)\">No</A>\n<DT><A HREF=\"place:sort=8\">No</A>\n<DT><A HREF=\"https://b.se\"></A></DL></DL><a href=\"https://cut.se";
        let all = crate::marks::from_html(t);
        assert!(matches!(&all[..], [crate::marks::Mark::Folder { name, .. }] if name == "Åäö"));
        assert_eq!(crate::marks::pages(&all), [("https://a.se/?x=1&y=2", "Q & A 'ö' &x"), ("http://b.se/", "B"), ("https://b.se", "")]);
        let f = std::env::temp_dir().join(format!("aphelion-saved-{}.html", std::process::id()));
        std::fs::write(&f, format!("{t}\"></a><A HREF=\"http://b.se/\">Again</A>")).unwrap();
        let mut s = mem();
        assert_eq!(s.import_file(&f).unwrap(), 4);
        assert_eq!(s.bookmarks().unwrap().len(), 4);
        std::fs::write(&f, "a text with & and < in it").unwrap();
        assert!(s.import_file(&f).is_err());
        // The way Safari saves it: packed, with other things beside it.
        let pack = |l: &[(&str, &str)]| {
            let (mut z, mut list) = (vec![], vec![]);
            for (n, b) in l {
                let (at, size, name) = ((z.len() as u32).to_le_bytes(), (b.len() as u32).to_le_bytes(), (n.len() as u16).to_le_bytes());
                z.extend([b"PK\x03\x04".as_slice(), &[0; 14], &size, &size, &name, &[0; 2], n.as_bytes(), b.as_bytes()].concat());
                list.extend([b"PK\x01\x02".as_slice(), &[0; 16], &size, &size, &name, &[0; 12], &at, n.as_bytes()].concat());
            }
            let (at, n) = ((z.len() as u32).to_le_bytes(), (l.len() as u16).to_le_bytes());
            [z, list.clone(), b"PK\x05\x06\0\0\0\0".to_vec(), n.to_vec(), n.to_vec(), (list.len() as u32).to_le_bytes().to_vec(), at.to_vec(), vec![0; 2]].concat()
        };
        let marks = r#"<DT><H3>Favourites</H3><DL><p><DT><A HREF="https://packed.se/">Packed</A></DL>"#;
        std::fs::write(&f, pack(&[("Passwords.csv", "a,b"), ("__MACOSX/Bookmarks.html", "x"), ("Safari Export/Bookmarks.html", marks)])).unwrap();
        assert_eq!(s.import_file(&f).unwrap(), 1);
        std::fs::write(&f, pack(&[("Passwords.csv", "a,b")])).unwrap();
        assert!(s.import_file(&f).is_err());
    }
    /// Chrome keeps the bookmarks of whoever is signed in to it in a second file.
    #[test]
    fn imports_what_belongs_to_the_account() {
        let d = std::env::temp_dir().join(format!("aphelion-account-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("Bookmarks"), r#"{"roots":{"bookmark_bar":{"type":"folder","children":[{"type":"url","url":"https://both.se/","name":"Both"}]}}}"#).unwrap();
        std::fs::write(d.join("AccountBookmarks"), r#"{"roots":{"other":{"type":"folder","children":[{"type":"url","url":"https://both.se/","name":"Both"},{"type":"folder","children":[{"type":"url","url":"https://mine.se/","name":"Mine"}]}]}}}"#).unwrap();
        let mut s = mem();
        assert_eq!(s.import(&d).unwrap(), (2, 0));
        assert_eq!(s.bookmarks().unwrap().len(), 2);
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn a_damaged_database_is_no_dead_end() {
        let d = std::env::temp_dir().join(format!("aphelion-damaged-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let (s, how) = Store::start(&d, true);
        assert_eq!(how, Found::Well);
        for i in 0..4000 { s.visit(&format!("https://site{i}.se/a/rather/long/address/{i}"), "A title").unwrap(); }
        s.set("engine", "Ecosia").unwrap();
        s.set_open("ads-are-fine.se", true).unwrap();
        s.db.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(())).unwrap();
        drop(s);
        // Some of it is overwritten in the middle.
        let at = d.join("aphelion.db");
        let mut b = std::fs::read(&at).unwrap();
        let mid = b.len() / 2;
        for x in &mut b[mid..mid + 12000] { *x = 0xAB }
        std::fs::write(&at, &b).unwrap();
        let (s, how) = Store::start(&d, true);
        assert_eq!(how, Found::Repaired);
        let left: i64 = s.db.query_row("SELECT count(*) FROM visits", [], |r| r.get(0)).unwrap();
        assert!(left > 1000, "{left}");
        assert_eq!(s.pref("engine"), "Ecosia");
        // What runs beside the main thread knows it too.
        assert!(s.is_open("ads-are-fine.se") && crate::net::rules().lets_ads("ads-are-fine.se"));
        drop(s);
        // Nothing in it is a database any more.
        std::fs::write(&at, vec![7u8; 9000]).unwrap();
        let _ = std::fs::remove_file(d.join("aphelion.db-wal"));
        let (s, how) = Store::start(&d, false);
        assert_eq!(how, Found::Repaired);
        s.set("engine", "Bing").unwrap();
        drop(s);
        assert_eq!(Store::start(&d, true).0.pref("engine"), "Bing");
        std::fs::remove_dir_all(&d).unwrap();
        // A folder that doesn't exist and can't be made.
        assert_eq!(Store::start(&d.join("no/such"), false).1, Found::Shut);
    }
}
