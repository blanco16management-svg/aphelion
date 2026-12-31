//! Aphelion Wrapped: a look back on the year, from December to February. Everything it shows is counted here, on this computer,
//! by the hour. It goes when the history goes, and private windows and Tor are never in it.
use crate::app::{self, with};
use crate::plat::{self, View};
use crate::store::{ENGINES, Store, host_of, now, site_name};
use crate::win::{Tab, Win};
use rusqlite::params;
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::time::Instant;

/// One row for each hour and thing. `at` counts hours in the time of the clock on the wall, so a day is 24 of them.
/// page, search, blocked, file: how many. site: how many pages, under its name. song: how many seconds. tabs, fell, speed: the most there was. score: the same for the game that was there before.
pub const TABLE: &str = "CREATE TABLE IF NOT EXISTS year(at INTEGER NOT NULL, what TEXT NOT NULL, name TEXT NOT NULL, n INTEGER NOT NULL, PRIMARY KEY(at,what,name)) WITHOUT ROWID;
    CREATE TABLE IF NOT EXISTS cards(id TEXT PRIMARY KEY, at INTEGER NOT NULL, tier INTEGER NOT NULL, data TEXT NOT NULL, picture BLOB NOT NULL);";
/// Between who sings, what, and on which site.
const GAP: char = '\u{1f}';
/// So many days with pages, and so many pages, before there is anything to look back on.
const DAYS: usize = 7;
const PAGES: i64 = 50;

// ── the calendar ──

/// The number of a day, counted from 1970.
pub(crate) fn day_of(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let (era, yoe) = (y.div_euclid(400), y.rem_euclid(400));
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468
}
/// Year, month and day.
pub(crate) fn civil(day: i64) -> (i64, i64, i64) {
    let z = day + 719468;
    let (era, doe) = (z.div_euclid(146097), z.rem_euclid(146097));
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, doy - (153 * mp + 2) / 5 + 1)
}

/// Which days it is about. `Year`: from January, or from when counting began. `First`: it began so late that there is next to nothing of
/// that year, so it goes on until today. `Since`: the same, for someone who isn't new but deleted what there was.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind { Year, First, Since }
#[derive(Debug, PartialEq)]
struct Span { kind: Kind, year: i64, from: i64, to: i64 }
/// `from`: the hour since when everything was counted. Nothing outside of December, January and February.
fn span(from: i64, new: bool, now: i64) -> Option<Span> {
    let today = now.div_euclid(24);
    let (y, m, _) = civil(today);
    let year = match m { 12 => y, 1 | 2 => y - 1, _ => return None };
    let from = from.div_euclid(24).max(day_of(year, 1, 1));
    Some(if from > day_of(year, 10, 31) { Span { kind: if new { Kind::First } else { Kind::Since }, year, from, to: today } }
    else { Span { kind: Kind::Year, year, from, to: today.min(day_of(year, 12, 31)) } })
}

// ── counting ──

/// Test builds may live on another day. It goes on from there.
pub(crate) fn clock() -> i64 {
    #[cfg(feature = "drive")]
    if let Some(t) = std::env::var("APHELION_TODAY").ok().and_then(|t| t.parse::<i64>().ok()) { static START: std::sync::OnceLock<i64> = std::sync::OnceLock::new(); return t + now() - START.get_or_init(now) }
    now()
}

impl Store {
    /// The hour it is on the wall at this moment.
    pub(crate) fn hour(&self, at: i64) -> i64 {
        self.db.query_row("SELECT CAST(strftime('%s',?1,'unixepoch','localtime') AS INTEGER)", [at], |r| r.get::<_, i64>(0)).unwrap_or(at).div_euclid(3600)
    }
    /// Since when everything was counted, and whether nothing was ever deleted.
    fn counted(&self) -> Option<(i64, bool)> {
        let v = self.get("year_from")?;
        let (h, new) = v.split_once(' ')?;
        Some((h.parse().ok()?, new == "1"))
    }
    fn count_from(&self, hour: i64, new: bool) -> rusqlite::Result<()> { self.set("year_from", &format!("{hour} {}", u8::from(new))) }
    /// When Aphelion starts. What can't be shown any more goes: a year is kept until the end of February after it.
    pub fn year_begins(&self) { self.year_at(self.hour(clock())).ok(); }
    fn year_at(&self, now: i64) -> rusqlite::Result<()> {
        if !self.on("wrapped") { return Ok(()) }
        let Some((from, new)) = self.counted() else { return self.count_from(now, true) };
        let (y, m, _) = civil(now.div_euclid(24));
        let first = day_of(if m <= 2 { y - 1 } else { y }, 1, 1) * 24;
        self.db.execute("DELETE FROM year WHERE at<?1", [first])?;
        if from < first { self.count_from(first, new)? }
        Ok(())
    }
    fn add(&self, at: i64, what: &str, name: &str, n: i64) -> rusqlite::Result<()> {
        self.db.prepare_cached("INSERT INTO year VALUES(?1,?2,?3,?4) ON CONFLICT DO UPDATE SET n=n+?4")?.execute(params![at, what, name, n]).map(|_| ())
    }
    /// One more of something in this hour.
    pub fn tally(&self, what: &str, name: &str, n: i64) { if n > 0 && self.on("wrapped") { self.add(self.hour(clock()), what, name, n).ok(); } }
    /// The most there was at once.
    pub fn peak(&self, what: &str, n: i64) {
        if n <= 0 || !self.on("wrapped") { return }
        self.db.prepare_cached("INSERT INTO year VALUES(?1,?2,'',?3) ON CONFLICT DO UPDATE SET n=max(n,?3)").and_then(|mut q| q.execute(params![self.hour(clock()), what, n])).ok();
    }

    // Whatever deletes history deletes this as well.

    /// All of it. Counting begins anew.
    pub fn year_gone(&self) -> rusqlite::Result<()> {
        self.db.execute("DELETE FROM year", [])?;
        if self.on("wrapped") { self.count_from(self.hour(clock()), false) } else { self.db.execute("DELETE FROM settings WHERE k IN ('year_from','year_seen')", []).map(|_| ()) }
    }
    /// The last so many seconds, and the rest of the hour they began in.
    pub fn year_undone(&self, secs: i64) -> rusqlite::Result<()> {
        let at = self.hour(clock() - secs);
        self.db.execute("DELETE FROM year WHERE at>=?1", [at])?;
        if self.counted().is_some_and(|c| c.0 >= at) { return self.year_gone() }
        Ok(())
    }
    /// What is older than so many days. True when there was something.
    pub fn year_tidy(&self, days: i64) -> rusqlite::Result<bool> {
        let at = self.hour(clock() - days * 86400);
        let n = self.db.execute("DELETE FROM year WHERE at<?1", [at])?;
        if self.counted().is_some_and(|c| c.0 < at) { self.count_from(at, false)? }
        Ok(n > 0)
    }
    /// One page was taken out of the history. The site goes too when nothing else from it is left there, and so does what you heard on it,
    /// or a song that this page was about.
    pub fn year_forgets(&self, url: &str, title: &str) -> rusqlite::Result<()> {
        let host = host_of(url);
        let site = crate::net::site(&host);
        if site.is_empty() { return Ok(()) }
        let left = self.db.prepare("SELECT 1 FROM visits WHERE host=?1 OR substr(host,-length(?1)-1)='.'||?1")?.exists([site])?;
        if !left { self.db.execute("DELETE FROM year WHERE what='site' AND name=?1", [site])?; }
        for (name, by) in self.songs(i64::MIN, i64::MAX)?.into_iter().map(|s| (s.0.clone(), s.0.rsplit(GAP).next().unwrap_or("").to_string())) {
            let song = name.split(GAP).nth(1).unwrap_or("");
            if by == site && (!left || song.len() > 1 && title.contains(song)) { self.db.execute("DELETE FROM year WHERE what='song' AND name=?1", [name])?; }
        }
        Ok(())
    }
    /// You don't want to see this one here. The next one takes its place.
    fn leave_out(&self, what: &str, name: &str) -> rusqlite::Result<()> {
        match what {
            "site" => self.db.execute("DELETE FROM year WHERE what='site' AND name=?1", [name])?,
            "artist" => self.db.execute("DELETE FROM year WHERE what='song' AND substr(name,1,length(?1)+1)=?1||char(31)", [name])?,
            _ => 0,
        };
        Ok(())
    }

    // ── looking back ──

    fn sum(&self, what: &str, a: i64, b: i64) -> i64 { self.db.query_row("SELECT coalesce(sum(n),0) FROM year WHERE what=?1 AND at BETWEEN ?2 AND ?3", params![what, a, b], |r| r.get(0)).unwrap_or(0) }
    fn top(&self, what: &str, a: i64, b: i64) -> i64 { self.db.query_row("SELECT coalesce(max(n),0) FROM year WHERE what=?1 AND at BETWEEN ?2 AND ?3", params![what, a, b], |r| r.get(0)).unwrap_or(0) }
    fn songs(&self, a: i64, b: i64) -> rusqlite::Result<Vec<(String, i64)>> {
        self.db.prepare("SELECT name,sum(n) FROM year WHERE what='song' AND at BETWEEN ?1 AND ?2 GROUP BY name")?.query_map([a, b], |r| Ok((r.get(0)?, r.get(1)?)))?.collect()
    }
    /// How many pages in each hour that had any.
    fn hours(&self, a: i64, b: i64) -> Vec<(i64, i64)> {
        self.db.prepare_cached("SELECT at,n FROM year WHERE what='page' AND at BETWEEN ?1 AND ?2 ORDER BY at").and_then(|mut q| q.query_map([a, b], |r| Ok((r.get(0)?, r.get(1)?)))?.collect()).unwrap_or_default()
    }
    fn site_icon(&self, site: &str) -> Option<Vec<u8>> {
        self.db.query_row("SELECT data FROM icons WHERE host=?1 OR substr(host,-length(?1)-1)='.'||?1 ORDER BY length(host) LIMIT 1", [site], |r| r.get(0)).ok()
    }
    /// The button on the home screen: what it says, and whether you have been there. Nothing while there is nothing to see.
    pub fn year_button(&self) -> Value { self.button_at(self.hour(clock())) }
    fn button_at(&self, now: i64) -> Value {
        if !self.on("wrapped") { return Value::Null }
        let Some(s) = self.counted().and_then(|(f, new)| span(f, new, now)) else { return Value::Null };
        if !ready(&self.hours(s.from * 24, s.to * 24 + 23)) { return Value::Null }
        json!({"title": title(&s), "seen": self.get("year_seen").is_some_and(|v| v == seen(&s))})
    }
    /// Whether anything was counted that turning it off would delete.
    pub fn year_any(&self) -> bool { self.db.query_row("SELECT EXISTS(SELECT 1 FROM year)", [], |r| r.get(0)).unwrap_or(false) }
    /// Everything the page shows.
    pub fn year(&self) -> Value { self.year_look(self.hour(clock())) }
    fn year_look(&self, now: i64) -> Value {
        if !self.on("wrapped") { return json!({"kind": "off"}) }
        let Some(s) = self.counted().and_then(|(f, new)| span(f, new, now)) else { return json!({"kind": "closed"}) };
        let (a, b) = (s.from * 24, s.to * 24 + 23);
        let hours = self.hours(a, b);
        let mut days = vec![0; (s.to - s.from + 1).max(0) as usize];
        let mut clock = [0; 24];
        for (at, n) in &hours { days[(at.div_euclid(24) - s.from) as usize] += n; clock[at.rem_euclid(24) as usize] += n }
        let active = days.iter().filter(|n| **n > 0).count();
        if !ready(&hours) {
            // Whoever has their history deleted before there is enough of it would wait forever.
            let clears = self.on("quit_clear") || self.pref("keep").parse::<i64>().is_ok_and(|k| k > 0 && k < 14);
            return json!({"kind": "few", "days": active, "need": DAYS, "clears": clears});
        }
        let sites: Vec<(String, i64)> = self.db.prepare("SELECT name,sum(n) FROM year WHERE what='site' AND at BETWEEN ?1 AND ?2 GROUP BY name ORDER BY 2 DESC, name")
            .and_then(|mut q| q.query_map([a, b], |r| Ok((r.get(0)?, r.get(1)?)))?.collect()).unwrap_or_default();
        let songs = self.songs(a, b).unwrap_or_default();
        let f = Facts {
            pages: days.iter().sum(), days: active, sites: sites.len(), top3: sites.iter().take(3).map(|s| s.1).sum(), on_sites: sites.iter().map(|s| s.1).sum(), clock,
            // 1970 began on a Thursday.
            weekend: days.iter().enumerate().filter(|(i, _)| matches!((s.from + *i as i64).rem_euclid(7), 2 | 3)).map(|d| d.1).sum(),
            music: songs.iter().map(|s| s.1).sum(), searches: self.sum("search", a, b), tabs: self.top("tabs", a, b),
        };
        let (busy, most) = days.iter().enumerate().max_by_key(|(i, n)| (**n, std::cmp::Reverse(*i))).map_or((0, 0), |(i, n)| (i as i64, *n));
        let (row, row_to) = longest(&days);
        let blocked = self.sum("blocked", a, b);
        let goals = goals(days.len() < 150, [f.pages, f.sites as i64, blocked, row, most, f.music / 3600, f.tabs, f.searches]);
        json!({
            "kind": match s.kind { Kind::Year => "year", Kind::First => "first", Kind::Since => "since" }, "title": title(&s), "year": s.year, "from": s.from, "to": s.to, "days": days, "active": active,
            // Said when a good part of January is missing, or more.
            "late": s.kind == Kind::Year && s.from > day_of(s.year, 1, 14),
            "blocked": blocked, "pages": f.pages, "sites": f.sites, "hours": clock, "busiest": [s.from + busy, most], "row": [row, s.from + row_to],
            "top": sites.iter().take(5).map(|(h, n)| json!({"host": h, "name": site_name(h), "n": n, "icon": self.site_icon(h).map(|d| crate::pages::data_url(&d))})).collect::<Vec<_>>(),
            "searches": f.searches, "files": self.sum("file", a, b), "tabs": f.tabs, "score": match self.top("fell", a, b) { 0 => self.top("score", a, b), n => n }, "speed": self.top("speed", a, b),
            "goals": goals.iter().map(|g| json!([g.0, g.1, g.2])).collect::<Vec<_>>(), "tier": tier(&goals),
            "music": f.music, "artists": best(&songs, |s| s.split(GAP).next().map(|a| (a.to_string(), String::new()))), "songs": best(&songs, |s| { let mut p = s.split(GAP); Some((p.next()?.to_string(), p.next()?.to_string())) }),
            "type": f.kind(),
        })
    }
}

// ── the card, and how rare it is ──

/// Eight things to reach, each with how far you came and what it takes. Whoever began a short while ago has smaller ones.
fn goals(short: bool, n: [i64; 8]) -> Vec<(&'static str, i64, i64)> {
    let names = ["Pages", "Different sites", "Ads and trackers stopped", "Days in a row", "Pages in one day", "Hours of music", "Tabs open at once", "Searches"];
    let of = if short { [2_000, 100, 10_000, 10, 150, 10, 20, 200] } else { [10_000, 300, 100_000, 30, 300, 100, 40, 1_000] };
    names.into_iter().zip(n).zip(of).map(|((name, n), of)| (name, n, of)).collect()
}
/// Common, uncommon, rare, epic, legendary. Nobody knows what others have, so only your own goals decide: every two make it one rarer, and it takes all eight for the last.
fn tier(goals: &[(&str, i64, i64)]) -> i64 { goals.iter().filter(|g| g.1 >= g.2).count() as i64 / 2 }

impl Store {
    /// The pack was opened, so its card goes into the album. Only sums are kept with it, and never which sites or songs they came from.
    /// `galaxy`: the one drawn from these numbers. One card for each Wrapped: a later one takes its place, unless it would be less rare.
    fn keep_card(&self, galaxy: &str, picture: &[u8], now: i64) -> Option<()> {
        let y = self.year_look(now);
        let galaxy = serde_json::from_str::<Value>(galaxy).ok().filter(|g| g.is_object() && g.to_string().len() < 200)?;
        let id = seen(&span_of(&y)?);
        let mut d = json!({"galaxy": galaxy, "me": self.card_me()});
        for k in ["kind", "title", "year", "from", "to", "active", "pages", "sites", "blocked", "music", "row", "type", "goals", "tier"] { d[k] = y[k].clone() }
        self.put_card(&id, y["tier"].as_i64()?, &d, picture)
    }
    /// Who you were on that day, for the foot of a card.
    pub(crate) fn card_me(&self) -> Value {
        let me = crate::me::look(self)["me"].take();
        if me.is_object() { json!({"name": me["name"], "no": me["no"], "rare": me["rare"], "face": me["face"]}) } else { Value::Null }
    }
    pub(crate) fn put_card(&self, id: &str, tier: i64, d: &Value, picture: &[u8]) -> Option<()> {
        if !picture.starts_with(&[0xff, 0xd8]) || picture.len() > 1_500_000 { return None }
        self.db.execute("INSERT INTO cards VALUES(?1,?2,?3,?4,?5) ON CONFLICT DO UPDATE SET at=?2,tier=?3,data=?4,picture=?5 WHERE ?3>=tier", params![id, clock(), tier, d.to_string(), picture]).ok().map(|_| ())
    }
    /// All your cards, the newest first.
    pub fn cards(&self) -> Vec<Value> {
        self.db.prepare("SELECT id,data,picture FROM cards ORDER BY at DESC").and_then(|mut q| q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, Vec<u8>>(2)?)))?.collect::<rusqlite::Result<Vec<_>>>()).unwrap_or_default()
            .into_iter().filter_map(|(id, data, picture)| { let mut v: Value = serde_json::from_str(&data).ok()?; v["id"] = id.into(); v["picture"] = crate::pages::data_url(&picture).into(); Some(v) }).collect()
    }
    fn drop_card(&self, id: &str) { self.db.execute("DELETE FROM cards WHERE id=?1", [id]).ok(); }
    /// What Wrapped says you are, for the badge: now, or when you last opened a pack.
    pub fn year_type(&self) -> Value {
        // Read, never taken out: there is no type outside of the season, and taking something out of nothing would stop Aphelion.
        let now = self.year()["type"][0].clone();
        if now.is_string() { return now }
        self.db.query_row("SELECT data FROM cards WHERE id NOT LIKE '% NewYear' ORDER BY at DESC LIMIT 1", [], |r| r.get::<_, String>(0)).ok().and_then(|d| serde_json::from_str::<Value>(&d).ok()).map_or(Value::Null, |d| d["type"][0].clone())
    }
}
/// Which look back this is, from what the page gets.
fn span_of(y: &Value) -> Option<Span> {
    let kind = match y["kind"].as_str()? { "year" => Kind::Year, "first" => Kind::First, "since" => Kind::Since, _ => return None };
    Some(Span { kind, year: y["year"].as_i64()?, from: y["from"].as_i64()?, to: y["to"].as_i64()? })
}

fn ready(hours: &[(i64, i64)]) -> bool {
    let mut d: Vec<i64> = hours.iter().map(|h| h.0.div_euclid(24)).collect();
    d.dedup();
    d.len() >= DAYS && hours.iter().map(|h| h.1).sum::<i64>() >= PAGES
}
fn title(s: &Span) -> String {
    match s.kind {
        Kind::Year => format!("Your {}", s.year),
        Kind::First => "Your first weeks".into(),
        Kind::Since => { let (_, m, d) = civil(s.from); format!("Since {} {d}", ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"][m as usize - 1]) }
    }
}
fn seen(s: &Span) -> String { format!("{} {:?}", s.year, s.kind) }
/// The most days in a row with pages, and the last of them.
fn longest(days: &[i64]) -> (i64, i64) {
    let (mut best, mut run) = ((0, 0), 0);
    for (i, n) in days.iter().enumerate() { run = if *n > 0 { run + 1 } else { 0 }; if run > best.0 { best = (run, i as i64) } }
    best
}
/// The five you heard longest, for at least a minute. The same name in other letters is the same.
fn best(songs: &[(String, i64)], of: impl Fn(&str) -> Option<(String, String)>) -> Vec<Value> {
    let mut all: HashMap<String, (String, String, i64)> = HashMap::new();
    for (name, n) in songs {
        let Some((who, what)) = of(name).filter(|w| !w.0.is_empty()) else { continue };
        all.entry(format!("{who}{GAP}{what}").to_lowercase()).or_insert((who, what, 0)).2 += n;
    }
    let mut l: Vec<_> = all.into_values().filter(|s| s.2 >= 60).collect();
    l.sort_by(|a, b| b.2.cmp(&a.2).then(a.0.cmp(&b.0)).then(a.1.cmp(&b.1)));
    l.into_iter().take(5).map(|(who, what, n)| json!([who, what, n])).collect()
}

// ── what kind of browser you are ──

#[derive(Default)]
struct Facts { pages: i64, days: usize, sites: usize, top3: i64, on_sites: i64, clock: [i64; 24], weekend: i64, music: i64, searches: i64, tabs: i64 }
impl Facts {
    /// The one that stands out most, with the number that says why. Nothing as long as it would be a guess.
    fn kind(&self) -> Option<Value> {
        if self.pages < 200 || self.days < DAYS { return None }
        let of = |n: i64, all: i64| if all > 0 { n as f64 / all as f64 } else { 0.0 };
        let hours = |h: &[usize]| of(h.iter().map(|h| self.clock[*h]).sum(), self.pages);
        let pct = |x: f64| format!("{:.0}%", x * 100.0);
        let (night, early, weekend, few) = (hours(&[22, 23, 0, 1, 2, 3]), hours(&[5, 6, 7, 8]), of(self.weekend, self.pages), of(self.top3, self.on_sites));
        let (music, wide, asks) = (self.music as f64 / 3600.0 / self.days as f64, self.sites as f64 / self.pages as f64, of(self.searches, self.pages));
        // Each next to what it takes to stand out. From 1 on it does.
        let all = [
            ("Night owl", night / 0.30, format!("You opened {} of your pages between 10 in the evening and 4 in the morning.", pct(night))),
            ("Early bird", early / 0.26, format!("You opened {} of your pages between 5 and 9 in the morning.", pct(early))),
            ("Music lover", music / 1.0, format!("You listened to music for {} on a normal day.", long(music))),
            ("Explorer", if self.sites >= 40 { wide / 0.12 } else { 0.0 }, format!("You opened {} different sites.", comma(self.sites as i64))),
            ("Regular", few / 0.60, format!("{} of your pages were on your three favorite sites.", pct(few))),
            ("Searcher", asks / 0.30, format!("{} of your pages were searches.", pct(asks))),
            ("Tab collector", self.tabs as f64 / 45.0, format!("You had {} tabs open at once.", comma(self.tabs))),
            ("Weekender", weekend / 0.45, format!("You opened {} of your pages on a Saturday or Sunday.", pct(weekend))),
        ];
        let (name, _, why) = all.into_iter().filter(|t| t.1 >= 1.0).reduce(|a, b| if b.1 > a.1 { b } else { a }).unwrap_or(("All-rounder", 1.0, "A bit of everything, at every time of the day.".into()));
        Some(json!([name, why]))
    }
}
fn comma(n: i64) -> String {
    let s = n.to_string();
    s.chars().enumerate().flat_map(|(i, c)| (i > 0 && (s.len() - i) % 3 == 0).then_some(',').into_iter().chain([c])).collect()
}
fn long(hours: f64) -> String {
    let m = (hours * 60.0).round() as i64;
    let part = |n: i64, one: &str| format!("{n} {one}{}", if n == 1 { "" } else { "s" });
    match (m / 60, m % 60) { (0, m) => part(m, "minute"), (h, 0) => part(h, "hour"), (h, m) => format!("{} and {}", part(h, "hour"), part(m, "minute")) }
}

// ── where it is counted ──

thread_local! {
    /// The page counted last, so one that reloads itself all day counts once.
    static LAST: RefCell<String> = RefCell::default();
    static HEARD: Cell<Option<Instant>> = const { Cell::new(None) };
}
/// A page was opened in a normal window, and not through Tor.
pub fn opened(url: &str) {
    if LAST.with(|l| l.replace(url.into()) == url) { return }
    with(|a| {
        let s = a.store.borrow();
        s.tally("page", "", 1);
        // The words of a search are never kept here, and a page of results isn't a site you went to.
        if searches(url) { s.tally("search", "", 1) } else { let h = host_of(url); s.tally("site", crate::net::site(&h), 1) }
    });
}
fn searches(url: &str) -> bool {
    let bare = |u: &str| u.split_once("://").map_or(u, |x| x.1).trim_start_matches("www.").to_string();
    let url = bare(url);
    ENGINES.iter().any(|e| { let e = bare(e.1); e.rsplit_once('?').is_some_and(|(at, key)| url.strip_prefix(at).and_then(|r| r.strip_prefix('?')).is_some_and(|q| q.split('&').any(|p| p.starts_with(key) && p.len() > key.len()))) })
}
/// Every ten seconds: what plays right now. Only songs, and only from normal tabs that don't use Tor.
pub fn heard() {
    let secs = HEARD.with(|h| h.replace(Some(Instant::now()))).map_or(0.0, |t| t.elapsed().as_secs_f64());
    // The computer slept in between.
    if !(1.0..=30.0).contains(&secs) { return }
    let Some((w, t)) = app::now_playing(false) else { return };
    let Some(m) = t.media.borrow().clone().filter(|m| m.playing && !t.muted.get()) else { return };
    if let Some(name) = song(&t.host(), &m.artist, &m.title).filter(|_| !w.via_tor(&t)) { with(|a| a.store.borrow().tally("song", &name, secs.round() as i64)) }
}
/// Sites where what plays is music. On YouTube only what says that it is.
const MUSIC: &[&str] = &["spotify.com", "soundcloud.com", "music.apple.com", "music.youtube.com", "tidal.com", "deezer.com", "bandcamp.com", "qobuz.com", "pandora.com", "audiomack.com", "music.amazon.com", "suno.com", "last.fm", "mixcloud.com", "beatport.com", "udio.com"];
fn song(host: &str, artist: &str, title: &str) -> Option<String> {
    let on = |s: &str| host == s || host.ends_with(&format!(".{s}"));
    let low = title.to_lowercase();
    let says = ["official video", "official audio", "official music video", "official lyric", "music video", "lyric video", "lyrics", "visualizer", "visualiser", "official remix"].iter().any(|w| low.contains(w));
    if !MUSIC.iter().any(|s| on(s)) && !(on("youtube.com") && (artist.ends_with(" - Topic") || artist.ends_with("VEVO") || says)) { return None }
    let who = artist.trim_end_matches(" - Topic").trim_end_matches("VEVO").trim();
    let mut what = title.to_string();
    // "Song (Official Video) [4K]" is "Song".
    for (a, b) in [('(', ')'), ('[', ']')] {
        while let Some((i, j)) = what.char_indices().filter(|c| c.1 == a).find_map(|(i, _)| what[i..].find(b).map(|j| (i, i + j)).filter(|(i, j)| ["official", "video", "audio", "lyric", "visuali", "4k", "hd"].iter().any(|w| what[*i..*j].to_lowercase().contains(w)))) { what.replace_range(i..=j, "") }
    }
    let what = what.split_whitespace().collect::<Vec<_>>().join(" ");
    let what = who_first(&what, who);
    if what.is_empty() || matches!(low.as_str(), "advertisement" | "spotify" | "soundcloud") { return None }
    Some(format!("{}{GAP}{}{GAP}{}", who.replace(GAP, " "), what.replace(GAP, " "), crate::net::site(host)))
}
/// "Artist - Song" by that artist is "Song".
fn who_first(title: &str, who: &str) -> String {
    title.split_once(" - ").filter(|(a, b)| a.to_lowercase() == who.to_lowercase() && !b.trim().is_empty()).map_or(title, |x| x.1).trim().to_string()
}
/// How many tabs are open in all normal windows.
pub fn tabs(open: &[(&Win, &Tab)]) { with(|a| a.store.borrow().peak("tabs", open.iter().filter(|(w, t)| !w.via_tor(t)).count() as i64)) }

// ── from the page ──

pub fn act(w: &Win, view: &View, v: &str) {
    let Ok(l) = serde_json::from_str::<Vec<String>>(v) else { return };
    match l.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["began"] => { with(|a| { let s = a.store.borrow(); if let Some(p) = s.counted().and_then(|(f, new)| span(f, new, s.hour(clock()))) { s.set("year_seen", &seen(&p)).ok(); } }); w.fill_screen(true) }
        ["left"] => w.fill_screen(false),
        ["leave", what, name] => { with(|a| a.store.borrow().leave_out(what, name).ok()); view.run(&format!("again({})", with(|a| a.store.borrow().year())), false) }
        ["opened", galaxy, picture] => { use base64::Engine; if let Some(p) = picture.strip_prefix("data:image/jpeg;base64,").and_then(|p| base64::engine::general_purpose::STANDARD.decode(p).ok()) { with(|a| { let s = a.store.borrow(); s.keep_card(galaxy, &p, s.hour(clock())); }) } }
        ["dropcard", id] => with(|a| a.store.borrow().drop_card(id)),
        ["on"] => { app::set_pref("wrapped", "1"); view.reload() }
        ["save", name, data] => { let p = save(name, data); view.run(&format!("saved({})", Value::from(p.is_some())), false); if let Some(p) = p { if cfg!(feature = "drive") { println!("saved {p}") } else { plat::reveal(&p) } } }
        _ => {}
    }
}
/// The picture goes where downloads go.
fn save(name: &str, data: &str) -> Option<String> {
    use base64::Engine;
    let d = base64::engine::general_purpose::STANDARD.decode(data.strip_prefix("data:image/png;base64,")?).ok()?;
    if d.len() > 40_000_000 || !d.starts_with(b"\x89PNG") { return None }
    let to = app::download_path(&format!("{name}.png"));
    std::fs::create_dir_all(std::path::Path::new(&to).parent()?).ok()?;
    std::fs::write(&to, d).ok().map(|_| to)
}

/// Made-up numbers to look at: full, thin, first, or empty. They end on the day it is.
#[cfg(feature = "drive")]
pub fn pretend(how: &str) {
    with(|a| {
        let s = a.store.borrow();
        let now = s.hour(clock());
        let (y, m, _) = civil(now / 24);
        let first = day_of(if m <= 2 { y - 1 } else { y }, 1, 1);
        let last = if m <= 2 { day_of(y - 1, 12, 31) } else { now / 24 };
        s.db.execute("DELETE FROM year", []).unwrap();
        let mut seed = 7u64;
        let mut rnd = |n: i64| { seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); ((seed >> 33) % n.max(1) as u64) as i64 };
        let (from, days, new) = match how { "full" => (first, (first..=last).collect::<Vec<_>>(), true), "thin" => (first + 160, (0..11).map(|i| first + 165 + i * 15).filter(|d| *d <= last).collect(), true), "first" => (now / 24 - 12, (now / 24 - 12..=now / 24).collect(), true), _ => (now / 24 - 2, vec![now / 24 - 1, now / 24], true) };
        s.count_from(from * 24, new).unwrap();
        let sites = [("youtube.com", 30), ("github.com", 22), ("claude.ai", 17), ("spotify.com", 9), ("reddit.com", 7), ("wikipedia.org", 5), ("figma.com", 4), ("svt.se", 3)];
        let songs = [("Tame Impala", "The Less I Know the Better", 9), ("Tame Impala", "Let It Happen", 7), ("Fred again..", "Delilah", 8), ("ODESZA", "Line of Sight", 6), ("Bonobo", "Kerala", 5), ("Four Tet", "Baby", 4), ("Kiasmos", "Looped", 3)];
        s.db.execute_batch("BEGIN").unwrap();
        for d in days {
            // A few days off, and weekends are quieter.
            if how == "full" && rnd(11) == 0 { continue }
            let n = match how { "full" => 14 + rnd(46) - if d.rem_euclid(7) == 2 { 8 } else { 0 }, "thin" => 9 + rnd(9), "first" => 20 + rnd(30), _ => 6 };
            for _ in 0..n {
                let h = d * 24 + [8, 9, 11, 13, 15, 17, 19, 20, 21, 21, 22, 22, 22, 23, 23, 0, 1][rnd(17) as usize];
                if h > now { continue }
                s.add(h, "page", "", 1).unwrap();
                s.add(h, "blocked", "", 6 + rnd(17)).unwrap();
                if rnd(6) == 0 { s.add(h, "search", "", 1).unwrap(); continue }
                let k = rnd(130);
                let mut left = k;
                let known = sites.iter().find(|x| { left -= x.1; left < 0 }).map(|x| x.0.to_string());
                s.add(h, "site", &known.unwrap_or_else(|| format!("site{}.com", rnd(if how == "full" { 700 } else { 30 }))), 1).unwrap();
                if how != "thin" && rnd(3) == 0 { let mut k = rnd(42); if let Some(x) = songs.iter().find(|x| { k -= x.2; k < 0 }) { s.add(h, "song", &format!("{}{GAP}{}{GAP}spotify.com", x.0, x.1), 150 + rnd(120)).unwrap() } }
            }
            if rnd(4) == 0 { s.add(d * 24 + 12, "file", "", 1 + rnd(3)).unwrap() }
            if how != "thin" { s.db.execute("INSERT OR REPLACE INTO year VALUES(?1,'tabs','',?2)", [d * 24 + 13, 5 + rnd(33)]).unwrap(); }
        }
        if how == "full" { s.db.execute("INSERT OR REPLACE INTO year VALUES(?1,'fell','',412),(?1,'speed','',618)", [last * 24]).unwrap(); }
        s.db.execute_batch("COMMIT").unwrap();
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    fn mem() -> Store { Store::open(std::path::Path::new(":memory:")).unwrap() }
    fn at(y: i64, m: i64, d: i64, h: i64) -> i64 { day_of(y, m, d) * 24 + h }
    /// So many pages on each of these days, at one hour.
    fn browse(s: &Store, days: std::ops::Range<i64>, hour: i64, pages: i64) { for d in days { s.add(d * 24 + hour, "page", "", pages).unwrap(); s.add(d * 24 + hour, "site", "a.se", pages).unwrap(); } }

    #[test]
    fn days_and_dates() {
        assert_eq!((day_of(1970, 1, 1), civil(0), civil(-1)), (0, (1970, 1, 1), (1969, 12, 31)));
        for d in (-1000..60000).step_by(7) { let (y, m, x) = civil(d); assert_eq!(day_of(y, m, x), d) }
        assert_eq!(day_of(2028, 3, 1) - day_of(2028, 2, 28), 2);
        assert_eq!((day_of(2026, 12, 26) % 7, day_of(2026, 12, 27) % 7), (2, 3)); // a Saturday and a Sunday
    }
    #[test]
    fn open_from_december_to_february() {
        let from = at(2027, 1, 1, 0);
        for m in 3..=11 { assert_eq!(span(from, true, at(2027, m, 15, 9)), None) }
        assert_eq!(span(from, true, at(2027, 12, 1, 0)), Some(Span { kind: Kind::Year, year: 2027, from: day_of(2027, 1, 1), to: day_of(2027, 12, 1) }));
        // After New Year it is still about the old one, now all of it.
        for d in [at(2028, 1, 1, 0), at(2028, 2, 29, 23)] { assert_eq!(span(from, true, d), Some(Span { kind: Kind::Year, year: 2027, from: day_of(2027, 1, 1), to: day_of(2027, 12, 31) })) }
        assert_eq!(span(from, true, at(2028, 3, 1, 0)), None);
    }
    #[test]
    fn whoever_is_new_sees_their_first_weeks() {
        let from = at(2026, 12, 27, 15);
        let s = span(from, true, at(2027, 1, 20, 9)).unwrap();
        assert_eq!((s.kind, s.from, s.to, title(&s).as_str()), (Kind::First, day_of(2026, 12, 27), day_of(2027, 1, 20), "Your first weeks"));
        // Someone who came in January, too.
        assert_eq!(span(at(2027, 1, 10, 9), true, at(2027, 2, 10, 9)).unwrap().kind, Kind::First);
        // And who deleted everything isn't called new.
        assert_eq!(title(&span(from, false, at(2027, 1, 20, 9)).unwrap()), "Since December 27");
        // From June on it is that year, and the page says since when.
        assert_eq!(span(at(2027, 6, 4, 9), true, at(2027, 12, 20, 9)).unwrap(), Span { kind: Kind::Year, year: 2027, from: day_of(2027, 6, 4), to: day_of(2027, 12, 20) });
    }
    #[test]
    fn a_full_year() {
        let s = mem();
        s.count_from(at(2027, 1, 1, 0), true).unwrap();
        browse(&s, day_of(2027, 1, 1)..day_of(2027, 3, 1), 23, 10);
        browse(&s, day_of(2027, 6, 1)..day_of(2027, 6, 4), 14, 40);
        s.add(at(2027, 6, 2, 14), "page", "", 5).unwrap();
        // The year before and after don't count.
        s.add(at(2026, 12, 31, 23), "page", "", 1000).unwrap();
        s.add(at(2028, 1, 1, 0), "page", "", 1000).unwrap();
        for (h, n) in [(1, 30), (2, 12)] { s.add(at(2027, 5, 1, h), "blocked", "", n).unwrap() }
        for (h, n) in [(1, 9), (2, 21), (3, 4)] { s.db.execute("INSERT INTO year VALUES(?1,'tabs','',?2)", [at(2027, 5, 1, h), n]).unwrap(); }
        let v = s.year_look(at(2028, 1, 15, 12));
        assert_eq!((v["kind"].as_str(), v["title"].as_str(), v["late"].as_bool()), (Some("year"), Some("Your 2027"), Some(false)));
        assert_eq!((v["pages"].as_i64(), v["active"].as_i64(), v["days"].as_array().unwrap().len()), (Some(715), Some(62), 365));
        assert_eq!((v["blocked"].as_i64(), v["tabs"].as_i64(), v["files"].as_i64()), (Some(42), Some(21), Some(0)));
        assert_eq!((v["busiest"].clone(), v["row"].clone()), (json!([day_of(2027, 6, 2), 45]), json!([59, day_of(2027, 2, 28)])));
        assert_eq!((v["hours"][23].as_i64(), v["hours"][14].as_i64()), (Some(590), Some(125)));
        assert_eq!((v["top"][0]["host"].as_str(), v["top"][0]["n"].as_i64()), (Some("a.se"), Some(710)));
        assert_eq!(s.button_at(at(2028, 1, 15, 12)), json!({"title": "Your 2027", "seen": false}));
        assert_eq!((s.button_at(at(2027, 11, 30, 12)), s.year_look(at(2027, 11, 30, 12))), (Value::Null, json!({"kind": "closed"})));
    }
    #[test]
    fn a_card_is_as_rare_as_your_goals() {
        let of = |short, n: [i64; 8]| tier(&goals(short, n));
        assert_eq!((of(true, [0; 8]), of(true, [2_000, 0, 0, 0, 0, 0, 0, 0])), (0, 0));
        assert_eq!((of(true, [2_000, 100, 0, 0, 0, 0, 0, 0]), of(false, [2_000, 100, 0, 0, 0, 0, 0, 0])), (1, 0));
        assert_eq!((of(true, [2_000, 100, 10_000, 10, 150, 10, 20, 199]), of(true, [2_000, 100, 10_000, 10, 150, 10, 20, 200])), (3, 4));
    }
    #[test]
    fn opened_cards_stay() {
        let s = mem();
        let jpeg = [0xff, 0xd8, 1, 2, 3];
        s.count_from(at(2026, 12, 24, 0), true).unwrap();
        // Nothing to look back on yet, so there is no card either.
        assert_eq!((s.keep_card("{}", &jpeg, at(2026, 12, 26, 1)), s.cards().len()), (None, 0));
        browse(&s, day_of(2026, 12, 24)..day_of(2027, 1, 5), 12, 40);
        let now_ = at(2027, 1, 5, 9);
        assert!(s.keep_card("not json", &jpeg, now_).is_none() && s.keep_card("{}", b"GIF89a", now_).is_none());
        s.keep_card(r#"{"arms":3}"#, &jpeg, now_).unwrap();
        let c = s.cards();
        // Twelve days in a row is one of the eight goals.
        assert_eq!((c.len(), c[0]["id"].as_str(), c[0]["title"].as_str(), c[0]["pages"].as_i64(), c[0]["tier"].as_i64(), c[0]["galaxy"]["arms"].as_i64()), (1, Some("2026 First"), Some("Your first weeks"), Some(480), Some(0), Some(3)));
        assert!(c[0]["picture"].as_str().unwrap().starts_with("data:image/jpeg;base64,"));
        // No sites, no songs and no days: whoever deletes their history finds nothing of it here.
        assert!(!s.db.query_row("SELECT data FROM cards", [], |r| r.get::<_, String>(0)).unwrap().contains("a.se"));
        // Opened again a while later, it is the same card with more on it. A rarer one is never lost.
        s.add(at(2027, 1, 4, 5), "page", "", 2_000).unwrap();
        s.keep_card("{}", &jpeg, now_).unwrap();
        assert_eq!((s.cards().len(), s.cards()[0]["tier"].as_i64(), s.cards()[0]["pages"].as_i64()), (1, Some(1), Some(2_480)));
        s.db.execute("DELETE FROM year WHERE what='page' AND n>=2000", []).unwrap();
        s.keep_card("{}", &jpeg, now_).unwrap();
        assert_eq!(s.cards()[0]["pages"].as_i64(), Some(2_480));
        s.clear_history().unwrap();
        // The type for the badge is on the card, also when the year is gone.
        assert_eq!((s.cards().len(), s.year_type()), (1, "Early bird".into()));
        s.drop_card("2026 First");
        assert!(s.cards().is_empty() && s.year_type().is_null());
    }
    #[test]
    fn too_little_is_not_shown() {
        let s = mem();
        s.count_from(at(2026, 12, 24, 0), true).unwrap();
        assert_eq!(s.year_look(at(2026, 12, 24, 5)), json!({"kind": "few", "days": 0, "need": 7, "clears": false}));
        browse(&s, day_of(2026, 12, 24)..day_of(2026, 12, 30), 12, 100);
        assert_eq!((s.year_look(at(2026, 12, 30, 5))["days"].as_i64(), s.button_at(at(2026, 12, 30, 5))), (Some(6), Value::Null));
        browse(&s, day_of(2026, 12, 30)..day_of(2026, 12, 31), 12, 1);
        assert_eq!(s.year_look(at(2027, 1, 3, 5))["kind"], "first");
        // Seven days with next to nothing on them aren't enough either.
        let t = mem();
        t.count_from(at(2026, 12, 24, 0), true).unwrap();
        browse(&t, day_of(2026, 12, 24)..day_of(2027, 1, 5), 12, 1);
        assert_eq!(t.year_look(at(2027, 1, 6, 5))["kind"], "few");
        // Whoever has the history deleted after a day never gets there, and is told.
        t.set("keep", "1").unwrap();
        assert_eq!(t.year_look(at(2027, 1, 6, 5))["clears"], true);
    }
    #[test]
    fn deleting_history_deletes_this() {
        let s = mem();
        let now_ = s.hour(clock());
        s.count_from(now_ - 1000, true).unwrap();
        for h in [900, 200, 30, 3, 0] { s.add(now_ - h, "page", "", 1).unwrap(); s.add(now_ - h, "song", &format!("A{GAP}B{GAP}c.se"), 9).unwrap() }
        let left = || s.db.query_row("SELECT count(*) FROM year", [], |r| r.get::<_, i64>(0)).unwrap();
        s.clear_since(3600).unwrap();
        assert_eq!((left(), s.counted()), (8, Some((now_ - 1000, true))));
        // After a week by itself.
        assert!(s.tidy(7).unwrap() && !s.tidy(7).unwrap());
        assert_eq!((left(), s.counted()), (4, Some((now_ - 168, false))));
        s.clear_since(8 * 86400).unwrap();
        assert_eq!((left(), s.counted()), (0, Some((s.hour(clock()), false))));
        s.tally("page", "", 1);
        assert_eq!(left(), 1);
        s.clear_history().unwrap();
        assert_eq!(left(), 0);
    }
    #[test]
    fn one_page_out_of_the_history() {
        let s = mem();
        for u in ["https://www.youtube.com/watch?v=1", "https://m.youtube.com/", "https://a.se/"] { s.visit(u, "Delilah - YouTube").unwrap(); s.tally("site", crate::net::site(&host_of(u)), 1) }
        for n in ["Fred\u{1f}Delilah\u{1f}youtube.com", "Fred\u{1f}Kammy\u{1f}youtube.com", "Fred\u{1f}Delilah\u{1f}spotify.com"] { s.tally("song", n, 100) }
        let have = |w: &str| s.db.prepare("SELECT name FROM year WHERE what=?1 ORDER BY name").unwrap().query_map([w], |r| r.get::<_, String>(0)).unwrap().map(Result::unwrap).collect::<Vec<_>>();
        s.forget("https://www.youtube.com/watch?v=1").unwrap();
        assert_eq!((have("site"), have("song").len()), (vec!["a.se".to_string(), "youtube.com".into()], 2));
        s.forget("https://m.youtube.com/").unwrap();
        assert_eq!((have("site"), have("song")), (vec!["a.se".to_string()], vec!["Fred\u{1f}Delilah\u{1f}spotify.com".to_string()]));
        s.leave_out("artist", "Fre").unwrap();
        assert_eq!(have("song").len(), 1);
        s.leave_out("artist", "Fred").unwrap();
        s.leave_out("site", "a.se").unwrap();
        assert!(have("song").is_empty() && have("site").is_empty());
    }
    #[test]
    fn off_counts_nothing_and_old_years_go() {
        let s = mem();
        s.year_at(at(2027, 3, 5, 1)).unwrap();
        assert_eq!(s.counted(), Some((at(2027, 3, 5, 1), true)));
        for y in [2027, 2028] { s.add(at(y, 6, 1, 1), "page", "", 1).unwrap() }
        let left = || s.db.query_row("SELECT count(*) FROM year", [], |r| r.get::<_, i64>(0)).unwrap();
        s.year_at(at(2028, 2, 29, 1)).unwrap();
        assert_eq!(left(), 2);
        s.year_at(at(2028, 3, 1, 1)).unwrap();
        assert_eq!((left(), s.counted()), (1, Some((at(2028, 1, 1, 0), true))));
        s.set("wrapped", "0").unwrap();
        s.year_gone().unwrap();
        s.tally("page", "", 1);
        s.peak("tabs", 4);
        assert_eq!((left(), s.counted(), s.year_look(at(2028, 12, 5, 1)), s.button_at(at(2028, 12, 5, 1))), (0, None, json!({"kind": "off"}), Value::Null));
    }
    #[test]
    fn songs_and_searches() {
        let j = |a: &str, b: &str, c: &str| Some(format!("{a}{GAP}{b}{GAP}{c}"));
        assert_eq!(song("open.spotify.com", "Bonobo", "Kerala"), j("Bonobo", "Kerala", "spotify.com"));
        assert_eq!(song("youtube.com", "Bonobo - Topic", "Kerala"), j("Bonobo", "Kerala", "youtube.com"));
        assert_eq!(song("youtube.com", "ODESZA", "ODESZA - Line Of Sight (feat. WYNNE) [Official Video] (4K)"), j("ODESZA", "Line Of Sight (feat. WYNNE)", "youtube.com"));
        // Not every video is music, and neither is the ad between two songs.
        assert_eq!((song("youtube.com", "Veritasium", "Why gravity is not a force"), song("open.spotify.com", "", "Advertisement"), song("notspotify.com", "A", "B")), (None, None, None));
        assert!(searches("https://www.google.com/search?client=x&q=a+b") && searches("https://duckduckgo.com/?q=a&ia=web"));
        assert!(!searches("https://www.google.com/search?q=") && !searches("https://duckduckgo.com/about") && !searches("https://a.se/search?q=a") && !searches("https://google.com/maps?q=a"));
        let l = [(format!("A{GAP}One{GAP}x.se"), 50), (format!("a{GAP}Two{GAP}x.se"), 70), (format!("B{GAP}One{GAP}x.se"), 90), (format!("C{GAP}One{GAP}x.se"), 20), (format!("{GAP}One{GAP}x.se"), 900)];
        let v = best(&l, |s| s.split(GAP).next().map(|a| (a.to_string(), String::new())));
        assert_eq!((v.len(), v[0][2].as_i64(), v[1].clone()), (2, Some(120), json!(["B", "", 90])));
    }
    #[test]
    fn what_kind_you_are() {
        let mut f = Facts { pages: 1000, days: 100, sites: 60, top3: 300, on_sites: 900, weekend: 280, searches: 100, tabs: 12, ..Default::default() };
        f.clock[12] = 1000;
        let name = |f: &Facts| f.kind().map(|v| v[0].as_str().unwrap().to_string());
        assert_eq!(name(&f).as_deref(), Some("All-rounder"));
        (f.clock[12], f.clock[23], f.clock[4]) = (550, 400, 50);
        assert_eq!(f.kind(), Some(json!(["Night owl", "You opened 40% of your pages between 10 in the evening and 4 in the morning."])));
        f.sites = 300;
        assert_eq!(f.kind(), Some(json!(["Explorer", "You opened 300 different sites."])));
        f.music = 100 * 3 * 3600 + 100 * 60;
        assert_eq!(f.kind(), Some(json!(["Music lover", "You listened to music for 3 hours and 1 minute on a normal day."])));
        // Too little to say anything about someone.
        f.pages = 150;
        assert_eq!(name(&f), None);
        assert_eq!([comma(7), comma(1234), comma(1234567)], ["7", "1,234", "1,234,567"]);
    }
}
