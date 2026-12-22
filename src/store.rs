//! Everything Hush remembers, in one local SQLite file. Private windows never touch it.
use rusqlite::{Connection, OptionalExtension, params};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub struct Store {
    db: Connection,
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
    if let Some(dir) = std::env::var_os("HUSH_DATA") {
        return dir.into();
    }
    if cfg!(windows) {
        return PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("Hush");
    }
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join("Library/Application Support/Hush")
}
pub fn brave_dir() -> PathBuf {
    if cfg!(windows) {
        return PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("BraveSoftware/Brave-Browser/User Data/Default");
    }
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join("Library/Application Support/BraveSoftware/Brave-Browser/Default")
}

/// Every setting and what it is until you change it.
pub const PREFS: &[(&str, &str)] = &[
    ("engine", "Google"), ("start", "tabs"), ("accent", "Blue"), ("tint", "1"), ("clock", "24"),
    ("home_favs", "1"), ("home_music", "1"), ("home_count", "1"), ("home_motion", "1"),
    ("groups", "1"), ("sleep", "30"), ("shield", "1"), ("lock", "1"), ("save_logins", "1"), ("notify", "1"),
    ("ask_save", "0"), ("folder", ""), ("quit_clear", "0"), ("dock", "bottom"), ("dock_size", "360"), ("dock_width", "480"),
];
pub const ENGINES: &[(&str, &str)] = &[
    ("Google", "https://www.google.com/search?q="), ("DuckDuckGo", "https://duckduckgo.com/?q="), ("Brave Search", "https://search.brave.com/search?q="),
    ("Startpage", "https://www.startpage.com/sp/search?query="), ("Ecosia", "https://www.ecosia.org/search?q="), ("Bing", "https://www.bing.com/search?q="),
];

pub fn host_of(url: &str) -> String {
    url::Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(|h| h.trim_start_matches("www.").to_string()))
        .unwrap_or_default()
}

impl Store {
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        let db = Connection::open(path)?;
        db.execute_batch(
            "PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL;
             CREATE TABLE IF NOT EXISTS visits(url TEXT PRIMARY KEY, title TEXT NOT NULL, host TEXT NOT NULL, count INTEGER NOT NULL, last INTEGER NOT NULL);
             CREATE INDEX IF NOT EXISTS visits_last ON visits(last);
             CREATE INDEX IF NOT EXISTS visits_host ON visits(host);
             CREATE TABLE IF NOT EXISTS bookmarks(url TEXT PRIMARY KEY, title TEXT NOT NULL, added INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS learned(host TEXT PRIMARY KEY, name TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS blocked(day INTEGER PRIMARY KEY, n INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS downloads(path TEXT PRIMARY KEY, url TEXT NOT NULL, added INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS open_sites(host TEXT PRIMARY KEY);
             CREATE TABLE IF NOT EXISTS accounts(origin TEXT NOT NULL, user TEXT NOT NULL, PRIMARY KEY(origin,user));
             CREATE TABLE IF NOT EXISTS never(origin TEXT PRIMARY KEY);
             CREATE TABLE IF NOT EXISTS icons(host TEXT PRIMARY KEY, data BLOB NOT NULL);
             CREATE TABLE IF NOT EXISTS allowed(host TEXT NOT NULL, kind TEXT NOT NULL, yes INTEGER NOT NULL, PRIMARY KEY(host,kind));
             CREATE TABLE IF NOT EXISTS settings(k TEXT PRIMARY KEY, v TEXT NOT NULL);",
        )?;
        Ok(Self { db })
    }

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

    /// Address bar matches: the start of a site name wins, then how often and how recently.
    pub fn suggest(&self, typed: &str, limit: usize) -> rusqlite::Result<Vec<Page>> {
        let esc = typed.to_lowercase().replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_");
        let (start, any) = (format!("{esc}%"), format!("%{esc}%"));
        self.pages(
            "SELECT url,title,last FROM visits WHERE host LIKE ?1 ESCAPE '\\' OR title LIKE ?2 ESCAPE '\\' OR url LIKE ?2 ESCAPE '\\'
             ORDER BY (host LIKE ?1 ESCAPE '\\') DESC, count * 1.0 / (1 + (?3 - last) / 604800.0) DESC, length(url) LIMIT ?4",
            params![start, any, now(), limit as i64],
        )
    }

    pub fn history(&self, find: &str, limit: usize) -> rusqlite::Result<Vec<Page>> {
        self.pages(
            "SELECT url,title,last FROM visits WHERE instr(lower(title||' '||url), lower(?1))>0 ORDER BY last DESC LIMIT ?2",
            params![find, limit as i64],
        )
    }

    /// One entry per site: its front door, ranked by all visits to it.
    pub fn top_sites(&self, limit: usize) -> rusqlite::Result<Vec<Page>> {
        let mut rows = self.pages(
            "SELECT 'https://'||host||'/', host, max(last) FROM visits WHERE host<>'' AND url LIKE 'https:%' GROUP BY host ORDER BY sum(count) DESC LIMIT ?1",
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
        self.db.execute_batch("DELETE FROM visits; DELETE FROM downloads; DELETE FROM blocked; DELETE FROM icons; VACUUM;")
    }

    pub fn forget(&self, url: &str) -> rusqlite::Result<()> {
        self.db.execute("DELETE FROM visits WHERE url=?1", [url])?;
        Ok(())
    }

    pub fn is_bookmarked(&self, url: &str) -> bool {
        self.db.query_row("SELECT 1 FROM bookmarks WHERE url=?1", [url], |_| Ok(())).optional().ok().flatten().is_some()
    }

    /// Returns whether the page is bookmarked afterwards.
    pub fn toggle_bookmark(&self, url: &str, title: &str) -> rusqlite::Result<bool> {
        if self.db.execute("DELETE FROM bookmarks WHERE url=?1", [url])? > 0 {
            return Ok(false);
        }
        self.db.execute("INSERT INTO bookmarks VALUES(?1,?2,?3)", params![url, title, now()])?;
        Ok(true)
    }

    pub fn bookmarks(&self) -> rusqlite::Result<Vec<Page>> {
        self.pages("SELECT url,title,added FROM bookmarks ORDER BY added DESC, rowid DESC", [])
    }

    pub fn learn(&self, host: &str, group: &str) -> rusqlite::Result<()> {
        self.db.execute("INSERT OR REPLACE INTO learned VALUES(?1,?2)", [host, group])?;
        Ok(())
    }

    pub fn learned(&self, host: &str) -> Option<String> {
        self.db.query_row("SELECT name FROM learned WHERE host=?1", [host], |r| r.get(0)).optional().ok().flatten()
    }

    pub fn count_blocked(&self, day: i64, n: i64) -> rusqlite::Result<()> {
        self.db.execute("INSERT INTO blocked VALUES(?1,?2) ON CONFLICT(day) DO UPDATE SET n=n+?2", [day, n])?;
        Ok(())
    }

    pub fn blocked(&self, day: i64) -> i64 {
        self.db.query_row("SELECT n FROM blocked WHERE day=?1", [day], |r| r.get(0)).unwrap_or(0)
    }

    pub fn add_download(&self, path: &str, url: &str) -> rusqlite::Result<()> {
        self.db.execute("INSERT OR REPLACE INTO downloads VALUES(?1,?2,?3)", params![path, url, now()])?;
        Ok(())
    }

    pub fn downloads(&self) -> rusqlite::Result<Vec<Page>> {
        self.pages("SELECT url,path,added FROM downloads ORDER BY added DESC LIMIT 200", [])
    }

    /// Sites where the shield is off.
    pub fn is_open(&self, host: &str) -> bool {
        self.db.query_row("SELECT 1 FROM open_sites WHERE host=?1", [host], |_| Ok(())).is_ok()
    }
    pub fn set_open(&self, host: &str, open: bool) -> rusqlite::Result<()> {
        self.db.execute(if open { "INSERT OR IGNORE INTO open_sites VALUES(?1)" } else { "DELETE FROM open_sites WHERE host=?1" }, [host])?;
        Ok(())
    }

    pub fn accounts(&self, origin: &str) -> rusqlite::Result<Vec<String>> {
        let mut q = self.db.prepare_cached("SELECT user FROM accounts WHERE origin=?1 ORDER BY user")?;
        q.query_map([origin], |r| r.get(0))?.collect()
    }
    pub fn all_accounts(&self) -> rusqlite::Result<Vec<(String, String)>> {
        let mut q = self.db.prepare_cached("SELECT origin,user FROM accounts ORDER BY origin,user")?;
        q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect()
    }
    pub fn add_account(&self, origin: &str, user: &str) -> rusqlite::Result<()> {
        self.db.execute("INSERT OR IGNORE INTO accounts VALUES(?1,?2)", [origin, user])?;
        Ok(())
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
        self.db.query_row("SELECT v FROM settings WHERE k=?1", [k], |r| r.get(0)).optional().ok().flatten()
    }

    pub fn pref(&self, k: &str) -> String {
        self.get(k).unwrap_or_else(|| PREFS.iter().find(|p| p.0 == k).map_or("", |p| p.1).into())
    }
    pub fn on(&self, k: &str) -> bool {
        self.pref(k) == "1"
    }

    /// What a site may do: kind is notifications, camera or microphone. None means it still has to ask.
    pub fn allowed(&self, host: &str, kind: &str) -> Option<bool> {
        self.db.query_row("SELECT yes FROM allowed WHERE host=?1 AND kind=?2", [host, kind], |r| r.get(0)).optional().ok().flatten()
    }
    pub fn allow(&self, host: &str, kind: &str, yes: Option<bool>) -> rusqlite::Result<()> {
        match yes {
            Some(y) => self.db.execute("INSERT OR REPLACE INTO allowed VALUES(?1,?2,?3)", params![host, kind, y])?,
            None => self.db.execute("DELETE FROM allowed WHERE host=?1 AND kind=?2", [host, kind])?,
        };
        Ok(())
    }
    pub fn all_allowed(&self) -> rusqlite::Result<Vec<(String, String, bool)>> {
        self.db.prepare("SELECT host,kind,yes FROM allowed ORDER BY host,kind")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect()
    }
    pub fn open_sites(&self) -> rusqlite::Result<Vec<String>> {
        self.db.prepare("SELECT host FROM open_sites ORDER BY host")?.query_map([], |r| r.get(0))?.collect()
    }
    pub fn unlearn(&self) -> rusqlite::Result<()> {
        self.db.execute("DELETE FROM learned", []).map(|_| ())
    }

    /// Favorites on the home screen: yours once you change them, your most visited sites until then.
    pub fn favorites(&self) -> Vec<(String, String)> {
        if let Some(v) = self.get("favs").and_then(|s| serde_json::from_str(&s).ok()) {
            return v;
        }
        let mut out: Vec<(String, String)> = self.top_sites(6).unwrap_or_default().into_iter().map(|p| (p.url, p.title)).collect();
        for (u, t) in [("https://www.youtube.com/", "YouTube"), ("https://open.spotify.com/", "Spotify"), ("https://soundcloud.com/", "SoundCloud"), ("https://claude.ai/", "Claude"), ("https://discord.com/app", "Discord"), ("https://github.com/", "GitHub")] {
            if out.len() < 6 && !out.iter().any(|f| f.1 == t) {
                out.push((u.into(), t.into()));
            }
        }
        out
    }

    pub fn set(&self, k: &str, v: &str) -> rusqlite::Result<()> {
        self.db.execute("INSERT OR REPLACE INTO settings VALUES(?1,?2)", [k, v])?;
        Ok(())
    }

    /// Bookmarks and history from Brave. Works on a copy, so Brave can stay open. Never reads passwords or cookies.
    pub fn import_brave(&mut self, profile: &Path) -> Result<(usize, usize), String> {
        let mut marks = vec![];
        if let Ok(text) = std::fs::read_to_string(profile.join("Bookmarks")) {
            let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
            if let Some(roots) = v["roots"].as_object() {
                roots.values().for_each(|r| walk_bookmarks(r, &mut marks));
            }
        }
        let tmp = data_dir().join("import.tmp");
        let mut visits: Vec<(String, String, i64, i64)> = vec![];
        if profile.join("History").exists() {
            std::fs::copy(profile.join("History"), &tmp).map_err(|e| e.to_string())?;
            let read = || -> rusqlite::Result<Vec<(String, String, i64, i64)>> {
                let src = Connection::open(&tmp)?;
                // Chromium counts microseconds from 1601.
                let mut q = src.prepare(
                    "SELECT url, title, visit_count, last_visit_time/1000000-11644473600 FROM urls WHERE hidden=0 AND url LIKE 'http%' ORDER BY last_visit_time DESC LIMIT 20000",
                )?;
                q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect()
            };
            let got = read();
            for ext in ["", "-wal", "-shm", "-journal"] {
                let _ = std::fs::remove_file(format!("{}{ext}", tmp.display()));
            }
            visits = got.map_err(|e| e.to_string())?;
        }
        if marks.is_empty() && visits.is_empty() {
            return Err("I couldn't find any Brave bookmarks or history.".into());
        }
        let mut save = || -> rusqlite::Result<()> {
            let tx = self.db.transaction()?;
            for (url, title) in &marks {
                tx.execute("INSERT OR IGNORE INTO bookmarks VALUES(?1,?2,?3)", params![url, title, now()])?;
            }
            for (url, title, n, last) in &visits {
                tx.execute("INSERT OR IGNORE INTO visits VALUES(?1,?2,?3,?4,?5)", params![url, title, host_of(url), n.max(&1), last])?;
            }
            tx.commit()
        };
        save().map_err(|e| e.to_string())?;
        Ok((marks.len(), visits.len()))
    }
}

fn walk_bookmarks(v: &serde_json::Value, out: &mut Vec<(String, String)>) {
    if let (Some("url"), Some(url)) = (v["type"].as_str(), v["url"].as_str()) {
        if url.starts_with("http") {
            out.push((url.into(), v["name"].as_str().unwrap_or("").into()));
        }
    }
    v["children"].as_array().into_iter().flatten().for_each(|c| walk_bookmarks(c, out));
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
        n => n,
    };
    let mut c = name.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

/// What the address bar does with typed text: a site if it looks like one, otherwise DuckDuckGo.
pub fn resolve(typed: &str, engine: &str) -> String {
    let t = typed.trim();
    let lower = t.to_ascii_lowercase();
    if ["http://", "https://", "hush://", "file://"].iter().any(|s| lower.starts_with(s)) {
        return t.into();
    }
    let host = t.split(['/', '?', '#']).next().unwrap_or("");
    let bare = host.rsplit_once(':').filter(|(_, p)| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())).map_or(host, |(h, _)| h);
    let is_ip = bare.parse::<std::net::Ipv4Addr>().is_ok();
    let local = bare == "localhost" || is_ip;
    let tld_ok = bare.rsplit_once('.').is_some_and(|(h, tld)| !h.is_empty() && !h.starts_with('.') && tld.len() >= 2 && tld.chars().all(char::is_alphabetic));
    if !t.contains(char::is_whitespace) && !t.contains('@') && (local || tld_ok) {
        return format!("{}://{t}", if local { "http" } else { "https" });
    }
    let q: String = url::form_urlencoded::byte_serialize(t.as_bytes()).collect();
    format!("{}{q}", ENGINES.iter().find(|e| e.0 == engine).unwrap_or(&ENGINES[0]).1)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn mem() -> Store {
        Store::open(Path::new(":memory:")).unwrap()
    }
    #[test]
    fn address_bar() {
        assert_eq!(resolve("youtube.com", "Google"), "https://youtube.com");
        assert_eq!(resolve("localhost:3000/a", "Google"), "http://localhost:3000/a");
        assert_eq!(resolve("127.0.0.1", "Google"), "http://127.0.0.1");
        assert_eq!(resolve("hur gör man å", "Google"), "https://www.google.com/search?q=hur+g%C3%B6r+man+%C3%A5");
        for q in ["what is 3.5", "node.js tutorial", "3.14", "me@mail.com", "hello", "javascript:alert(1)"] {
            assert!(resolve(q, "DuckDuckGo").starts_with("https://duckduckgo.com/?q="), "{q} → {}", resolve(q, ""));
        }
    }
    #[test]
    fn suggestions_prefer_site_start() {
        let s = mem();
        for _ in 0..5 { s.visit("https://example.com/youtube", "about youtube").unwrap(); }
        s.visit("https://www.youtube.com/", "YouTube").unwrap();
        assert_eq!(s.suggest("you", 5).unwrap()[0].url, "https://www.youtube.com/");
        assert!(s.suggest("100%", 5).unwrap().is_empty());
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
        for (h, n) in [("open.spotify.com", "Spotify"), ("bbc.co.uk", "Bbc"), ("svt.se", "Svt"), ("youtube.com", "YouTube"), ("localhost", "Localhost")] {
            assert_eq!(site_name(h), n);
        }
    }
    #[test]
    fn imports_a_made_up_brave_profile() {
        let d = std::env::temp_dir().join(format!("hush-import-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        // SAFETY: this is the only test that reads or writes HUSH_DATA.
        unsafe { std::env::set_var("HUSH_DATA", &d) };
        std::fs::write(d.join("Bookmarks"), r#"{"roots":{"bar":{"type":"folder","children":[{"type":"url","url":"https://b.se/","name":"B"},{"type":"url","url":"javascript:1","name":"x"}]}}}"#).unwrap();
        let c = Connection::open(d.join("History")).unwrap();
        c.execute_batch("CREATE TABLE urls(url,title,visit_count,last_visit_time,hidden); INSERT INTO urls VALUES('https://h.se/','H',3,13400000000000000,0),('chrome://x','x',1,1,0);").unwrap();
        drop(c);
        let mut s = mem();
        assert_eq!(s.import_brave(&d).unwrap(), (1, 1));
        assert_eq!(s.history("", 9).unwrap()[0].last, 13400000000 - 11644473600);
        assert!(!d.join("import.tmp").exists());
        std::fs::remove_dir_all(d).unwrap();
    }
}
