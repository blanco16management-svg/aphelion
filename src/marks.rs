//! Your bookmarks: the order they stand in, the folders you put them in, and what came along from another browser.
//! The table `bookmarks` is what it always was, so an older Aphelion still understands it, and so does every other device. Where each of
//! them stands is in a table of its own, and stays on this computer.
use crate::app::{self, Item};
use crate::hand::Drop;
use crate::plat;
use crate::sound::{self, Sound};
use crate::store::{Store, host_of, now, short_title, site_name};
use crate::ui::{self, Aim, BAR, Hit, Lifted, MarkLook, R, r};
use crate::win::{Float, Win};
use rusqlite::{OptionalExtension, params};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// A page you saved, or a folder with more of them.
#[derive(Clone, Debug, PartialEq)]
pub enum Mark { Page { url: String, title: String }, Folder { id: i64, name: String, all: Vec<Mark> } }
/// Which one of them: the address of a page, or the number of a folder.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Which { Page(String), Folder(i64) }
impl Mark {
    pub fn which(&self) -> Which { match self { Mark::Page { url, .. } => Which::Page(url.clone()), Mark::Folder { id, .. } => Which::Folder(*id) } }
    fn page(url: &str, title: &str) -> Mark { Mark::Page { url: url.into(), title: title.into() } }
    fn folder(name: &str, all: Vec<Mark>) -> Mark { Mark::Folder { id: 0, name: name.into(), all } }
}
impl Which {
    /// The way it stands in the command of a menu, which is a line of text.
    pub fn says(&self) -> String { match self { Which::Page(u) => format!("p{u}"), Which::Folder(id) => format!("f{id}") } }
    pub fn reads(t: &str) -> Option<Which> { match t.split_at_checked(1)? { ("p", u) => Some(Which::Page(u.into())), ("f", id) => id.parse().ok().map(Which::Folder), _ => None } }
}
/// The folder with this number, wherever it is.
pub fn folder(all: &[Mark], id: i64) -> Option<&Mark> { all.iter().find_map(|m| match m { Mark::Folder { id: i, .. } if *i == id => Some(m), Mark::Folder { all, .. } => folder(all, id), _ => None }) }
/// Every page in here, also those in folders.
pub fn pages(all: &[Mark]) -> Vec<(&str, &str)> { all.iter().flat_map(|m| match m { Mark::Page { url, title } => vec![(&**url, &**title)], Mark::Folder { all, .. } => pages(all) }).collect() }
/// Every folder with how deep it lies, in the order they are seen.
pub fn folders(all: &[Mark], deep: usize) -> Vec<(i64, String, usize)> {
    all.iter().flat_map(|m| match m { Mark::Folder { id, name, all } => { let mut l = vec![(*id, name.clone(), deep)]; l.extend(folders(all, deep + 1)); l } _ => vec![] }).collect()
}
/// For the list of all of them: every folder with its way there, such as "Work / Invoices", and in which one each page is.
pub fn for_page(all: &[Mark]) -> serde_json::Value {
    fn go(all: &[Mark], id: i64, way: &str, dirs: &mut Vec<(i64, String)>, of: &mut serde_json::Map<String, serde_json::Value>) {
        for m in all { match m {
            Mark::Page { url, .. } => if id != 0 { of.insert(url.clone(), id.into()); },
            Mark::Folder { id, name, all } => { let way = if way.is_empty() { name.clone() } else { format!("{way} / {name}") }; dirs.push((*id, way.clone())); go(all, *id, &way, dirs, of) }
        } }
    }
    let (mut dirs, mut of) = (vec![], serde_json::Map::new());
    go(all, 0, "", &mut dirs, &mut of);
    serde_json::json!({"dirs": dirs, "of": of})
}

pub const TABLES: &str = "CREATE TABLE IF NOT EXISTS folders(id INTEGER PRIMARY KEY, name TEXT NOT NULL, folder INTEGER NOT NULL DEFAULT 0, place REAL NOT NULL);
    CREATE TABLE IF NOT EXISTS marks(url TEXT PRIMARY KEY, folder INTEGER NOT NULL, place REAL NOT NULL);
    CREATE INDEX IF NOT EXISTS marks_in ON marks(folder,place);";
/// Folders in folders in folders. Whatever lies deeper is put in the last of these.
const DEEP: usize = 8;
const NAME: usize = 60;
fn named(name: &str) -> String { name.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(NAME).collect() }

impl Store {
    /// Whatever has no place yet stands at the end, the oldest first: what was there before folders came, and what another device added.
    /// Nothing stays behind of a bookmark that is gone, not even where it stood.
    pub fn mark_places(&self) -> rusqlite::Result<()> {
        self.db.execute("INSERT INTO marks SELECT url, 0, (SELECT ifnull(max(p),0) FROM (SELECT max(place) AS p FROM marks WHERE folder=0 UNION ALL SELECT max(place) FROM folders WHERE folder=0)) + row_number() OVER (ORDER BY added,rowid)
            FROM bookmarks WHERE url NOT IN (SELECT url FROM marks)", [])?;
        self.db.execute("DELETE FROM marks WHERE url NOT IN (SELECT url FROM bookmarks)", []).map(|_| ())
    }
    /// The same for one of them, without looking at all the others: another device can send thousands, one after the other.
    pub(crate) fn mark_place(&self, url: &str) -> rusqlite::Result<()> {
        self.db.prepare_cached("INSERT OR IGNORE INTO marks SELECT ?1, 0, max(ifnull((SELECT max(place) FROM marks WHERE folder=0),0), ifnull((SELECT max(place) FROM folders WHERE folder=0),0)) + 1 WHERE EXISTS(SELECT 1 FROM bookmarks WHERE url=?1)")?.execute([url])?;
        self.db.prepare_cached("DELETE FROM marks WHERE url=?1 AND NOT EXISTS(SELECT 1 FROM bookmarks WHERE url=?1)")?.execute([url]).map(|_| ())
    }
    /// All of them the way they stand on the bar. Asked for every picture of it, so the answer is kept until something was written.
    pub fn shelf(&self) -> Rc<Vec<Mark>> { self.known("shelf", "", || Rc::new(self.shelf_now().unwrap_or_default())) }
    fn shelf_now(&self) -> rusqlite::Result<Vec<Mark>> {
        let mut inside: HashMap<i64, Vec<(f64, Mark)>> = HashMap::new();
        let all: Vec<(i64, String, i64, f64)> = self.db.prepare_cached("SELECT id,name,folder,place FROM folders ORDER BY place,id")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<rusqlite::Result<_>>()?;
        let ids: HashSet<i64> = all.iter().map(|f| f.0).collect();
        // In a folder that isn't there any more it would be lost.
        let safe = |f: i64| if ids.contains(&f) { f } else { 0 };
        for (id, name, f, at) in all { inside.entry(safe(f)).or_default().push((at, Mark::Folder { id, name, all: vec![] })) }
        let mut q = self.db.prepare_cached("SELECT b.url,b.title,ifnull(m.folder,0),ifnull(m.place,1e12) FROM bookmarks b LEFT JOIN marks m ON m.url=b.url ORDER BY 4,b.rowid")?;
        for m in q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?, r.get::<_, f64>(3)?)))?.flatten() { inside.entry(safe(m.2)).or_default().push((m.3, Mark::Page { url: m.0, title: m.1 })) }
        fn take(inside: &mut HashMap<i64, Vec<(f64, Mark)>>, of: i64) -> Vec<Mark> {
            let mut l = inside.remove(&of).unwrap_or_default();
            l.sort_by(|a, b| a.0.total_cmp(&b.0));
            l.into_iter().map(|(_, m)| match m { Mark::Folder { id, name, .. } => Mark::Folder { id, name, all: take(inside, id) }, m => m }).collect()
        }
        let mut out = take(&mut inside, 0);
        // Two folders that lie in each other hang from nothing. That can only be a damaged file, and what is in them still counts.
        while let Some(id) = inside.keys().next().copied() { out.extend(take(&mut inside, id)) }
        Ok(out)
    }
    /// What stands in a folder, and where. 0 is the bar itself.
    fn stand_in(&self, folder: i64) -> rusqlite::Result<Vec<(Which, f64)>> {
        let mut l: Vec<(Which, f64)> = self.db.prepare_cached("SELECT url,place FROM marks WHERE folder=?1")?.query_map([folder], |r| Ok((Which::Page(r.get(0)?), r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        l.extend(self.db.prepare_cached("SELECT id,place FROM folders WHERE folder=?1")?.query_map([folder], |r| Ok((Which::Folder(r.get(0)?), r.get(1)?)))?.flatten());
        l.sort_by(|a, b| a.1.total_cmp(&b.1));
        Ok(l)
    }
    fn stand_at(&self, what: &Which, folder: i64, at: f64) -> rusqlite::Result<()> {
        match what {
            Which::Page(u) => self.db.execute("INSERT INTO marks VALUES(?1,?2,?3) ON CONFLICT(url) DO UPDATE SET folder=?2, place=?3", params![u, folder, at]),
            Which::Folder(id) => self.db.execute("UPDATE folders SET folder=?2, place=?3 WHERE id=?1", params![id, folder, at]),
        }.map(|_| ())
    }
    /// To another place, or into a folder: before this one, or at the end. False when it can't go there, such as a folder into itself.
    pub fn mark_to(&self, what: &Which, folder: i64, before: Option<&Which>) -> rusqlite::Result<bool> {
        if before == Some(what) { return Ok(false) }
        let mut up = folder;
        for _ in 0..DEEP * 4 {
            if up == 0 { break }
            if *what == Which::Folder(up) { return Ok(false) }
            match self.db.query_row("SELECT folder FROM folders WHERE id=?1", [up], |r| r.get(0)).optional()? { Some(f) => up = f, None => return Ok(false) }
        }
        let t = self.db.unchecked_transaction()?;
        let mut l: Vec<(Which, f64)> = self.stand_in(folder)?.into_iter().filter(|q| q.0 != *what).collect();
        let i = before.and_then(|b| l.iter().position(|q| q.0 == *b)).unwrap_or(l.len());
        let room = |l: &[(Which, f64)]| (if i > 0 { l[i - 1].1 } else { l.get(i).map_or(0.0, |q| q.1 - 2.0) }, l.get(i).map_or_else(|| l.last().map_or(0.0, |q| q.1) + 2.0, |q| q.1));
        let (mut a, mut b) = room(&l);
        // After many moves to the same spot there is nothing left in between: then all of them are counted anew.
        if b - a < 1e-6 {
            for (n, q) in l.iter_mut().enumerate() { q.1 = n as f64 + 1.0; self.stand_at(&q.0, folder, q.1)?; }
            (a, b) = room(&l);
        }
        self.stand_at(what, folder, (a + b) / 2.0)?;
        t.commit()?;
        Ok(true)
    }
    pub fn folder_new(&self, name: &str, inside: i64, before: Option<&Which>) -> rusqlite::Result<i64> {
        self.db.execute("INSERT INTO folders(name,folder,place) VALUES(?1,?2,1e12)", params![named(name), inside])?;
        let id = self.db.last_insert_rowid();
        self.mark_to(&Which::Folder(id), inside, before)?;
        Ok(id)
    }
    /// An empty name changes nothing: a folder without one could hardly be found again.
    pub fn folder_name(&self, id: i64, name: &str) -> rusqlite::Result<()> {
        let name = named(name);
        if name.is_empty() { return Ok(()) }
        self.db.execute("UPDATE folders SET name=?2 WHERE id=?1", params![id, name]).map(|_| ())
    }
    /// With everything in it, also in the folders in it.
    pub fn folder_gone(&self, id: i64) -> rusqlite::Result<()> {
        let all = self.shelf();
        let Some(f @ Mark::Folder { all: inside, .. }) = folder(&all, id) else { return Ok(()) };
        let t = self.db.unchecked_transaction()?;
        for (u, _) in pages(inside) { self.db.execute("DELETE FROM bookmarks WHERE url=?1", [u])?; self.db.execute("DELETE FROM marks WHERE url=?1", [u])?; }
        for (id, ..) in folders(std::slice::from_ref(f), 0) { self.db.execute("DELETE FROM folders WHERE id=?1", [id])?; }
        t.commit()
    }

    /// What came from another browser. New ones stand at the end, in the order they had there, and a folder you already have takes in what
    /// belongs in it. What Aphelion copied before it knew folders lies loose on the bar: that goes into its folder now.
    pub(crate) fn take_marks(&self, all: &[Mark]) -> rusqlite::Result<usize> {
        self.mark_places()?;
        let mut seen = HashSet::new();
        self.take_level(all, 0, &mut seen)?;
        Ok(seen.len())
    }
    fn take_level(&self, all: &[Mark], into: i64, seen: &mut HashSet<String>) -> rusqlite::Result<()> {
        let mut at = self.stand_in(into)?.last().map_or(0.0, |q| q.1);
        for m in all {
            at += 1.0;
            match m {
                Mark::Page { url, title } => {
                    if !seen.insert(url.clone()) { continue }
                    let new = self.db.execute("INSERT OR IGNORE INTO bookmarks(url,title,added) VALUES(?1,?2,?3)", params![url, title, now()])? > 0;
                    let loose = || self.db.query_row("SELECT folder=0 FROM marks WHERE url=?1", [url], |r| r.get::<_, bool>(0)).optional().map(|q| q.unwrap_or(true));
                    if new || into != 0 && loose()? { self.stand_at(&Which::Page(url.clone()), into, at)? }
                }
                // With nothing in it that can be opened it would only be in the way.
                Mark::Folder { name, all, .. } => {
                    let name = named(name);
                    if pages(all).iter().all(|p| seen.contains(p.0)) { continue }
                    if name.is_empty() { self.take_level(all, into, seen)?; at = self.stand_in(into)?.last().map_or(at, |q| q.1); continue }
                    let id = match self.db.query_row("SELECT id FROM folders WHERE folder=?1 AND name=?2", params![into, name], |r| r.get(0)).optional()? {
                        Some(id) => id,
                        None => { self.db.execute("INSERT INTO folders(name,folder,place) VALUES(?1,?2,?3)", params![name, into, at])?; self.db.last_insert_rowid() }
                    };
                    self.take_level(all, id, seen)?;
                }
            }
        }
        Ok(())
    }
}

// ── in a window ──

/// The bar shows them in every picture it draws. What it shows is made once, until something was written.
#[derive(Default)]
pub struct Seen { of: Option<Rc<Vec<Mark>>>, looks: Option<Rc<[MarkLook]>>, icons: HashMap<String, plat::Icon> }
/// No screen is wide enough for more of them, and no menu is any use with more in it.
const MOST: usize = 200;
/// What a page is called where there is little room: without the name of its site around it.
fn brief(title: &str, url: &str) -> String {
    let host = host_of(url);
    let t = short_title(title.trim(), &host);
    if t.is_empty() || t.starts_with("http") { if host.is_empty() { url.into() } else { site_name(&host) } } else { t }
}
fn cut(t: &str) -> String { if t.chars().count() > 58 { t.chars().take(56).collect::<String>().trim_end().to_string() + "…" } else { t.into() } }
fn all() -> Rc<Vec<Mark>> { app::with(|a| a.store.borrow().shelf()) }
fn st<T>(f: impl FnOnce(&Store) -> T) -> T { app::with(|a| f(&a.store.borrow())) }
/// A folder as a menu, with the folders in it beside it.
fn lines(all: &[Mark]) -> Vec<Item> {
    let mut l: Vec<Item> = all.iter().take(MOST).map(|m| match m {
        Mark::Page { url, title } => Item::act(&cut(&brief(title, url)), &format!("markopen:0:{url}")),
        Mark::Folder { name, all, .. } => Item::Sub(cut(name), lines(all)),
    }).collect();
    if all.is_empty() { l.push(Item::Act { title: "Nothing in here yet".into(), cmd: "none:0".into(), on: false, check: false }) }
    if all.len() > MOST { l.extend([Item::Line, Item::act("Show All Bookmarks", "run:31")]) }
    l
}

impl Win {
    /// They are shown in this window, and there is something to show. A private window shows nothing of yours.
    pub fn has_marks(&self) -> bool { !self.private && app::pref_on("marks") && !all().is_empty() }
    /// How high the bar at the top is, with your bookmarks in it or without.
    pub fn high(&self) -> f64 { if !self.beside() && self.has_marks() && !self.look_alone() { BAR + ui::MARKS } else { BAR } }
    /// There are other ones now, or none any more: then the page gets that room.
    pub fn marks_changed(&self) {
        let high = self.high();
        if self.was_high.replace(high) != high { self.place(); self.shell.layout() }
        self.shell.redraw();
    }
    pub fn mark_looks(&self) -> Option<Rc<[MarkLook]>> {
        if !self.has_marks() { return None }
        let (all, mut s) = (all(), self.marks_seen.borrow_mut());
        if s.of.as_ref().is_some_and(|o| Rc::ptr_eq(o, &all)) { return s.looks.clone() }
        let mut icons = HashMap::new();
        let looks: Rc<[MarkLook]> = all.iter().take(MOST).map(|m| match m {
            Mark::Page { url, title } => {
                let host = host_of(url);
                let icon = icons.get(&host).or_else(|| s.icons.get(&host)).cloned().or_else(|| st(|t| t.icon(&host)).and_then(|d| plat::Icon::new(&d)));
                if let Some(i) = &icon { icons.insert(host, i.clone()); }
                MarkLook { which: m.which(), name: brief(title, url), icon }
            }
            Mark::Folder { name, .. } => MarkLook { which: m.which(), name: name.clone(), icon: None },
        }).collect();
        *s = Seen { of: Some(all), looks: Some(looks.clone()), icons };
        Some(looks)
    }
    pub fn mark_tip(&self, w: &Which) -> Option<String> {
        let Which::Page(u) = w else { return None };
        let all = all();
        let title = pages(&all).into_iter().find(|p| p.0 == u).map(|p| p.1.to_string()).filter(|t| !t.is_empty());
        Some(title.map_or_else(|| u.clone(), |t| format!("{t}\n{}", host_of(u))))
    }
    /// Letting go of a page here makes it a bookmark.
    pub fn mark_zone(&self, x: f64, y: f64) -> bool {
        self.has_marks() && if self.beside() { self.side_lay().marks.has(x, y) } else { x >= 0.0 && x <= self.shell.whole().0 && y >= BAR - 3.0 && y < self.high() + 2.0 }
    }
    /// One of them is in your hand, or a page from somewhere else is over them.
    pub fn lift_mark(&self, which: Option<Which>, x: f64, y: f64, grab: f64) {
        let on = which.is_some() || self.mark_zone(x, y);
        let off = if self.beside() { x > self.shell.reach() + 60.0 } else { y > self.high() + 70.0 || y < -40.0 };
        *self.motion.marks.hand.borrow_mut() = on.then(|| Lifted { which, at: self.along(x, y), grab, off });
    }
    pub fn carry_page(&self, id: u32, x: f64, y: f64) {
        let to = if self.mark_zone(x, y) { Drop::Mark } else { Drop::Nowhere };
        if self.held.get().is_some_and(|h| h.3 != to) { sound::snap() }
        self.hold(Some((id, x, y, to)));
        self.shell.carrying(true);
        self.lift_mark(None, x, y, 0.5);
    }
    fn put_mark(&self, w: &Which, aim: Option<Aim>) -> bool {
        match aim { Some(Aim::Before(b)) => st(|s| s.mark_to(w, 0, b.as_ref())), Some(Aim::Into(id)) => st(|s| s.mark_to(w, id, None)), None => return false }.unwrap_or(false)
    }
    pub fn drop_mark(&self, w: &Which, aim: Option<Aim>) {
        if self.put_mark(w, aim) { sound::play(Sound::Tock) }
        app::bookmarks_changed();
    }
    /// The page of this tab becomes a bookmark, where you let go of it. One you had already moves there.
    pub fn mark_page(&self, id: u32) {
        let Some(t) = self.tab(id).filter(|t| t.web() && !self.private) else { return };
        let (u, n) = (t.url.borrow().clone(), t.name());
        if !st(|s| s.is_bookmarked(&u)) { st(|s| s.toggle_bookmark(&u, &n).ok()); if id == self.active.get() { self.motion.starred() } }
        let aim = self.marks_aim.take();
        self.drop_mark(&Which::Page(u), aim);
    }

    // ── what you can do with one ──

    /// `aside`: in a new tab, and you stay where you are.
    pub fn open_mark(&self, w: &Which, aside: bool) {
        match w {
            Which::Page(u) => self.open_page(u, aside),
            Which::Folder(id) if aside => self.open_all(*id),
            Which::Folder(id) => if let Some(Mark::Folder { all, .. }) = folder(&all(), *id) { self.hang(&Hit::Mark(w.clone()), &lines(all)) },
        }
    }
    fn open_page(&self, u: &str, aside: bool) {
        if aside { drop(self.new_tab_in(u, false, self.current().map(|t| t.profile.get()))) } else { self.end_typing(); self.go(u) }
    }
    fn open_all(&self, id: i64) {
        let all = all();
        let Some(Mark::Folder { all, name, .. }) = folder(&all, id) else { return };
        let l: Vec<&str> = all.iter().filter_map(|m| if let Mark::Page { url, .. } = m { Some(&**url) } else { None }).collect();
        if l.len() > 15 && !self.shell.ask(&format!("Open {} tabs?", l.len()), &format!("That is everything in “{name}”."), "Open") { return }
        for u in l { self.open_page(u, true) }
    }
    /// Under what you clicked, or beside it when that is in the sidebar.
    fn hang(&self, h: &Hit, items: &[Item]) {
        let at = self.hits.borrow().iter().rev().find(|q| q.1 == *h).map(|q| q.0).unwrap_or_default();
        self.shell.menu_from(items, if self.beside() { (at.x + at.w + 6.0, at.y) } else { (at.x + 1.0, at.y + at.h) })
    }
    pub fn more_marks(&self) { let all = all(); self.hang(&Hit::Marks, &lines(&all[self.motion.marks.fits.get().min(all.len())..])) }
    /// Where it can go: the bar, and every folder but itself and those in it. The spaces show how deep one lies.
    fn places_for(&self, w: &Which) -> Item {
        let all = all();
        let inside = |id: i64| if let Which::Folder(own) = w { folder(&all, *own).is_some_and(|f| folders(std::slice::from_ref(f), 0).iter().any(|q| q.0 == id)) } else { false };
        let now = holds(&all, w, 0);
        let mut l = vec![Item::pick("Bookmarks Bar", &format!("markto:0:{}", w.says()), now == Some(0))];
        l.extend(folders(&all, 1).into_iter().filter(|f| !inside(f.0)).map(|(id, name, deep)| Item::pick(&format!("{}{}", "    ".repeat(deep), cut(&name)), &format!("markto:{id}:{}", w.says()), now == Some(id))));
        l.extend([Item::Line, Item::act("New Folder…", &format!("marknew:0:{}", w.says()))]);
        Item::Sub("Move to".into(), l)
    }
    /// The same on the bar, and from the list of all of them.
    pub fn mark_menu(&self, w: &Which) {
        let mut l = match w {
            Which::Page(u) => {
                let mut l = vec![Item::act("Open in New Tab", &format!("markaside:0:{u}")), Item::act("Open in Private Window", &format!("linkprivate:0:{u}"))];
                let here = self.current().map_or(0, |t| t.profile.get());
                let others: Vec<Item> = crate::profile::all().iter().filter(|p| p.id != here).map(|p| Item::act(&p.name, &format!("linkin:{}:{u}", p.id))).collect();
                if !others.is_empty() { l.push(Item::Sub("Open in Profile".into(), others)) }
                l.extend([Item::Line, self.places_for(w), Item::act("Copy Link", &format!("markcopy:0:{u}")), Item::Line, Item::act("Delete Bookmark", &format!("markgone:0:{}", w.says()))]);
                l
            }
            Which::Folder(id) => {
                let n = folder(&all(), *id).map_or(0, |f| if let Mark::Folder { all, .. } = f { all.iter().filter(|m| matches!(m, Mark::Page { .. })).count() } else { 0 });
                let mut l = if n > 0 { vec![Item::act(&if n == 1 { "Open in New Tab".into() } else { format!("Open All {n} in New Tabs") }, &format!("markall:{id}")), Item::Line] } else { vec![] };
                l.extend([Item::act("Rename…", &format!("markname:{id}")), self.places_for(w), Item::Line, Item::act("Delete Folder", &format!("markgone:0:{}", w.says()))]);
                l
            }
        };
        l.extend([Item::Line, self.hides()]);
        self.shell.menu(&l, None)
    }
    fn hides(&self) -> Item { Item::act(if app::pref_on("marks") { "Hide Bookmarks Bar" } else { "Show Bookmarks Bar" }, "run:32") }
    pub fn marks_menu(&self) {
        let mut l = vec![];
        if let Some(t) = self.current().filter(|t| t.web() && !st(|s| s.is_bookmarked(&t.url.borrow()))) { let _ = t; l.push(Item::act("Bookmark This Page", "run:30")) }
        l.extend([Item::act("New Folder…", "marknew:0:"), Item::act("Show All Bookmarks", "run:31"), Item::Line, self.hides()]);
        self.shell.menu(&l, None)
    }
    pub fn mark_chose(&self, what: &str, id: u32, more: &str) {
        let id = id as i64;
        match (what, Which::reads(more)) {
            ("markopen", _) => self.open_page(more, plat::with_command()),
            ("markaside", _) => self.open_page(more, true),
            ("markcopy", _) => plat::copy(more),
            ("markall", _) => self.open_all(id),
            ("markname", _) => self.name_folder(Some(id)),
            ("markto", Some(w)) => { if st(|s| s.mark_to(&w, id, None)).unwrap_or(false) { sound::play(Sound::Tock) } app::bookmarks_changed() }
            // A new folder stands where the first thing in it stood.
            ("marknew", w) => {
                let all = all();
                let inside = w.as_ref().and_then(|w| holds(&all, w, 0)).unwrap_or(0);
                let Ok(f) = st(|s| s.folder_new("New folder", inside, w.as_ref())) else { return };
                if let Some(w) = w { st(|s| s.mark_to(&w, f, None)).ok(); }
                app::bookmarks_changed();
                self.shell.draw_now();
                self.name_folder(Some(f));
            }
            ("markgone", Some(Which::Page(u))) => { st(|s| if s.is_bookmarked(&u) { s.toggle_bookmark(&u, "").ok(); }); sound::play(Sound::Tock); app::bookmarks_changed() }
            ("markgone", Some(Which::Folder(f))) => {
                let all = all();
                let Some(m @ Mark::Folder { name, all: inside, .. }) = folder(&all, f) else { return };
                let n = pages(std::slice::from_ref(m)).len();
                let say = if n == 1 { "The bookmark in it is deleted too.".into() } else { format!("The {n} bookmarks in it are deleted too.") };
                if n > 0 && !self.shell.ask(&format!("Delete “{name}”?"), &say, "Delete") { return }
                let _ = inside;
                st(|s| s.folder_gone(f)).ok();
                sound::play(Sound::Tock);
                app::bookmarks_changed();
            }
            _ => {}
        }
    }

    // ── the name of a folder ──

    /// Under the folder. What you type is its name at once, like that of a group.
    pub fn name_folder(&self, id: Option<i64>) {
        if self.naming.get() == id { return }
        if id.is_some() { self.find_bar(false); self.close_panels(None); }
        self.naming.set(id);
        if let Some(id) = id && let Some(Mark::Folder { name, .. }) = folder(&all(), id) { self.shell.write_name(name) }
        self.show(Float::Group);
        if id.is_some() { self.shell.focus_find() } else { self.shell.stop_naming(); app::bookmarks_changed() }
        self.shell.redraw();
    }
    pub fn folder_named(&self) { if let Some(id) = self.naming.get() { let name = self.shell.finding(); st(|s| s.folder_name(id, &name)).ok(); app::marks_changed() } }
    /// Under it on the bar. One that can't be seen there gets its name where the bar begins.
    pub fn naming_at(&self, id: i64) -> R {
        let at = self.hits.borrow().iter().rev().find(|q| q.1 == Hit::Mark(Which::Folder(id))).map(|q| q.0);
        let (w, h) = self.shell.whole();
        let (x, y) = if self.beside() { at.map_or((self.shell.reach() + 6.0, 90.0), |a| (a.x + a.w + 6.0, a.y - 8.0)) } else { (at.map_or(8.0, |a| a.x), self.high() + 4.0) };
        r(x.min(w - ui::NAMING.0 - 8.0).max(8.0).round(), y.min(h - ui::NAMING.1 - 8.0).max(8.0).round(), ui::NAMING.0, ui::NAMING.1)
    }
}
/// The folder it lies in. 0 is the bar.
fn holds(all: &[Mark], w: &Which, own: i64) -> Option<i64> { all.iter().find_map(|m| if m.which() == *w { Some(own) } else if let Mark::Folder { id, all, .. } = m { holds(all, w, *id) } else { None }) }

// ── what other browsers save ──

fn web(u: &str) -> bool { u.starts_with("http://") || u.starts_with("https://") }
/// Chrome's file: what is on its bar stands on ours, and everything else in a folder with the name it has there.
pub fn from_chrome(v: &serde_json::Value) -> Vec<Mark> {
    let Some(roots) = v["roots"].as_object() else { return vec![] };
    let mut out = roots.get("bookmark_bar").map(|b| level(b, 0)).unwrap_or_default();
    for (k, r) in roots.iter().filter(|r| !matches!(&**r.0, "bookmark_bar" | "trash")) {
        let all = level(r, 1);
        let name = r["name"].as_str().filter(|n| !n.trim().is_empty()).unwrap_or(if k == "synced" { "Mobile bookmarks" } else { OTHER });
        if !all.is_empty() { out.push(Mark::folder(name, all)) }
    }
    out
}
const OTHER: &str = "Other bookmarks";
fn level(v: &serde_json::Value, deep: usize) -> Vec<Mark> {
    v["children"].as_array().into_iter().flatten().flat_map(|c| {
        let name = c["name"].as_str().unwrap_or("");
        match c["url"].as_str() {
            Some(u) if c["type"] == "url" => if web(u) { vec![Mark::page(u, name)] } else { vec![] },
            _ if deep >= DEEP => level(c, deep),
            _ => { let all = level(c, deep + 1); if all.is_empty() { vec![] } else { vec![Mark::folder(name, all)] } }
        }
    }).collect()
}

/// The file every browser can save its bookmarks to. A link is <A HREF="address" …>Title</A>, and a folder is <H3>Name</H3> with a <DL> after
/// it that holds what is in it. In any case, with either kind of quotes, and hardly ever closed the way it should be.
pub fn from_html(html: &str) -> Vec<Mark> {
    // Only plain letters change, so every place in it is the same as in the original.
    let low = html.to_ascii_lowercase();
    #[derive(Clone, Copy, PartialEq)]
    enum Kind { Folder, Bar, Loose }
    let (mut open, mut next, mut bar): (Vec<(String, Kind, Vec<Mark>)>, _, Option<Vec<Mark>>) = (vec![(String::new(), Kind::Loose, vec![])], None, None);
    let mut close = |open: &mut Vec<(String, Kind, Vec<Mark>)>| {
        let Some((name, kind, all)) = open.pop() else { return };
        let Some(up) = open.last_mut() else { return open.push((name, kind, all)) };
        match kind { Kind::Bar => bar.get_or_insert_default().extend(all), Kind::Folder if !all.is_empty() && !name.is_empty() => up.2.push(Mark::folder(&name, all)), _ => up.2.extend(all) }
    };
    let mut at = 0;
    while let Some(i) = low[at..].find('<') {
        let from = at + i;
        let Some(end) = low[from..].find('>').map(|n| from + n) else { break };
        at = end + 1;
        let tag = &low[from + 1..end];
        let inside = |shut: &str| low[end..].find(shut).map(|n| (plain(html[end + 1..end + n].trim()), end + n));
        if tag.starts_with("a ") {
            let Some((title, after)) = inside("</a") else { break };
            at = after;
            let url = tag.find("href=").and_then(|n| { let v = &html[from + 1 + n + 5..end]; let q = v.chars().next().filter(|c| "\"'".contains(*c))?; v[1..].split_once(q).map(|v| plain(v.0)) });
            if let (Some(u), Some(f)) = (url.filter(|u| web(u)), open.last_mut()) { f.2.push(Mark::page(&u, &title)) }
        } else if tag == "h3" || tag.starts_with("h3 ") {
            let Some((name, after)) = inside("</h3") else { break };
            at = after;
            let is = |w: &str| tag.contains(&format!("{w}=\"true\""));
            next = Some((name, if is("personal_toolbar_folder") { Kind::Bar } else if is("unfiled_bookmarks_folder") || open.len() > DEEP { Kind::Loose } else { Kind::Folder }));
        } else if tag == "dl" || tag.starts_with("dl ") { let (name, kind) = next.take().unwrap_or((String::new(), Kind::Loose)); open.push((name, kind, vec![])) }
        else if tag.starts_with("/dl") { close(&mut open) }
    }
    while open.len() > 1 { close(&mut open) }
    let rest = open.pop().map(|f| f.2).unwrap_or_default();
    match bar { Some(mut b) => { if !rest.is_empty() { b.push(Mark::folder(OTHER, rest)) } b } None => rest }
}
/// "Q &amp; A" is "Q & A".
fn plain(s: &str) -> String {
    let (mut out, mut left) = (String::with_capacity(s.len()), s);
    while let Some(i) = left.find('&') {
        out.push_str(&left[..i]);
        left = &left[i..];
        let c = left[1..].split_once(';').and_then(|(n, rest)| Some((match n {
            "amp" => '&', "lt" => '<', "gt" => '>', "quot" => '"', "apos" => '\'', "nbsp" => ' ',
            _ => { let n = n.strip_prefix('#')?; char::from_u32(match n.strip_prefix(['x', 'X']) { Some(h) => u32::from_str_radix(h, 16).ok()?, None => n.parse().ok()? })? }
        }, rest)));
        match c { Some((c, rest)) => { out.push(c); left = rest } None => { out.push('&'); left = &left[1..] } }
    }
    out + left
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn mem() -> Store { Store::open(std::path::Path::new(":memory:")).unwrap() }
    /// "a b [Work: c d]"
    fn says(all: &[Mark]) -> String { all.iter().map(|m| match m { Mark::Page { title, .. } => title.clone(), Mark::Folder { name, all, .. } => format!("[{name}: {}]", says(all)) }).collect::<Vec<_>>().join(" ") }
    fn add(s: &Store, l: &str) { for t in l.split(' ') { s.toggle_bookmark(&url(t), t).unwrap(); } }
    fn url(t: &str) -> String { format!("https://{t}.se/") }
    fn page(t: &str) -> Which { Which::Page(url(t)) }

    #[test]
    fn new_ones_stand_at_the_end_and_move_where_you_want() {
        let s = mem();
        add(&s, "a b c");
        assert_eq!(says(&s.shelf()), "a b c");
        assert!(s.mark_to(&page("c"), 0, Some(&page("a"))).unwrap());
        assert!(s.mark_to(&page("a"), 0, None).unwrap());
        assert_eq!(says(&s.shelf()), "c b a");
        assert!(!s.mark_to(&page("b"), 0, Some(&page("b"))).unwrap());
        add(&s, "d");
        assert_eq!(says(&s.shelf()), "c b a d");
        // Between the same two again and again, until nothing fits there any more.
        for i in 0..200 { s.mark_to(&page(if i % 2 == 0 { "a" } else { "d" }), 0, Some(&page("b"))).unwrap(); }
        assert_eq!(says(&s.shelf()), "c a d b");
    }
    #[test]
    fn folders_hold_pages_and_folders() {
        let s = mem();
        add(&s, "a b c");
        let work = s.folder_new("  Work \n things ", 0, Some(&page("b"))).unwrap();
        assert_eq!(says(&s.shelf()), "a [Work things: ] b c");
        let deep = s.folder_new("Deep", work, None).unwrap();
        assert!(s.mark_to(&page("c"), deep, None).unwrap() && s.mark_to(&page("a"), work, Some(&Which::Folder(deep))).unwrap());
        assert_eq!(says(&s.shelf()), "[Work things: a [Deep: c]] b");
        // Not into itself, not into what is in it, and not into one that isn't there.
        for to in [work, deep, 99] { assert!(!s.mark_to(&Which::Folder(work), to, None).unwrap()) }
        s.folder_name(work, "Job").unwrap();
        s.folder_name(work, "  ").unwrap();
        assert_eq!(for_page(&s.shelf()), json!({"dirs": [[work, "Job"], [deep, "Job / Deep"]], "of": {url("a"): work, url("c"): deep}}));
        assert_eq!(folders(&s.shelf(), 0), [(work, "Job".to_string(), 0), (deep, "Deep".into(), 1)]);
        s.folder_gone(work).unwrap();
        assert_eq!((says(&s.shelf()), s.is_bookmarked(&url("a")), s.is_bookmarked(&url("b"))), ("b".to_string(), false, true));
        assert_eq!(s.db.query_row("SELECT (SELECT count(*) FROM marks)+(SELECT count(*) FROM folders)", [], |r| r.get::<_, i64>(0)).unwrap(), 1);
    }
    /// What you had before folders came, in the order you made them. An older Aphelion can still write to the same file.
    #[test]
    fn what_was_there_before_gets_a_place() {
        let d = std::env::temp_dir().join(format!("aphelion-marks-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let old = rusqlite::Connection::open(d.join("aphelion.db")).unwrap();
        old.execute_batch("CREATE TABLE bookmarks(url TEXT PRIMARY KEY, title TEXT NOT NULL, added INTEGER NOT NULL); INSERT INTO bookmarks VALUES('https://b.se/','b',20),('https://a.se/','a',10),('https://c.se/','c',20);").unwrap();
        let s = Store::open(&d.join("aphelion.db")).unwrap();
        assert_eq!(says(&s.shelf()), "a b c");
        s.mark_to(&page("c"), 0, Some(&page("a"))).unwrap();
        old.execute("INSERT INTO bookmarks VALUES('https://d.se/','d',5)", []).unwrap();
        old.execute("DELETE FROM bookmarks WHERE url='https://a.se/'", []).unwrap();
        drop(s);
        let s = Store::open(&d.join("aphelion.db")).unwrap();
        assert_eq!(says(&s.shelf()), "c b d");
        assert_eq!(s.db.query_row("SELECT count(*) FROM marks", [], |r| r.get::<_, i64>(0)).unwrap(), 3);
        drop((s, old));
        std::fs::remove_dir_all(d).unwrap();
    }
    /// Taking the star away by mistake, or deleting it from the list, and then having it back.
    #[test]
    fn back_where_it_was() {
        let s = mem();
        add(&s, "a b c");
        let f = s.folder_new("F", 0, None).unwrap();
        s.mark_to(&page("a"), f, None).unwrap();
        for t in ["a", "b"] { s.toggle_bookmark(&url(t), "").unwrap(); }
        assert_eq!(says(&s.shelf()), "c [F: ]");
        s.toggle_bookmark(&url("b"), "b").unwrap();
        s.put_back("bookmarks", &url("a"), "a", 7).unwrap();
        assert_eq!(says(&s.shelf()), "b c [F: a]");
        // The folder is gone by then: it stands at the end.
        s.toggle_bookmark(&url("a"), "").unwrap();
        s.folder_gone(f).unwrap();
        s.put_back("bookmarks", &url("a"), "a", 7).unwrap();
        assert_eq!(says(&s.shelf()), "b c a");
        // Another device gives it another title, and it stays where it is.
        s.set_bookmark(&url("b"), Some(("B", 9))).unwrap();
        s.set_bookmark(&url("new"), Some(("new", 9))).unwrap();
        s.set_bookmark(&url("c"), None).unwrap();
        assert_eq!(says(&s.shelf()), "B a new");
    }
    #[test]
    fn chrome_keeps_its_folders() {
        let link = |t: &str| json!({"type": "url", "url": url(t), "name": t});
        let dir = |n: &str, l: Vec<serde_json::Value>| json!({"type": "folder", "name": n, "children": l});
        let v = json!({"roots": {"bookmark_bar": dir("Bookmarks bar", vec![link("a"), dir("Work", vec![link("b"), dir("Deep", vec![link("c")])]), dir("Empty", vec![dir("More", vec![])]), json!({"type": "url", "url": "javascript:alert(1)", "name": "x"}), link("d")]),
            "other": dir("Övriga bokmärken", vec![link("e"), link("a")]), "synced": dir("", vec![link("f")]), "trash": dir("Trash", vec![link("gone")])}});
        assert_eq!(says(&from_chrome(&v)), "a [Work: b [Deep: c]] d [Övriga bokmärken: e a] [Mobile bookmarks: f]");
        let s = mem();
        assert_eq!(s.take_marks(&from_chrome(&v)).unwrap(), 6);
        assert_eq!(says(&s.shelf()), "a [Work: b [Deep: c]] d [Övriga bokmärken: e] [Mobile bookmarks: f]");
        // A second time, or from a second browser, nothing is there twice, and what you moved to another folder stays there.
        let mine = s.folder_new("Mine", 0, None).unwrap();
        s.mark_to(&page("b"), mine, None).unwrap();
        s.take_marks(&from_chrome(&v)).unwrap();
        assert_eq!(says(&s.shelf()), "a [Work: [Deep: c]] d [Övriga bokmärken: e] [Mobile bookmarks: f] [Mine: b]");
        // Folders without an end are no reason to fall.
        let mut deep = dir("0", vec![link("z")]);
        for i in 1..40 { deep = dir(&i.to_string(), vec![deep]) }
        assert_eq!(says(&from_chrome(&json!({"roots": {"bookmark_bar": dir("", vec![deep])}}))).matches('[').count(), DEEP);
    }
    /// Everything was one long row before. The same import again puts it in its folders, and leaves alone what isn't in one.
    #[test]
    fn what_was_copied_without_folders_finds_them() {
        let s = mem();
        add(&s, "a b c mine");
        let v = [Mark::page(&url("a"), "a"), Mark::folder("Work", vec![Mark::page(&url("b"), "b"), Mark::page(&url("c"), "c")])];
        assert_eq!(s.take_marks(&v).unwrap(), 3);
        assert_eq!(says(&s.shelf()), "a mine [Work: b c]");
    }
    #[test]
    fn a_saved_file_keeps_its_folders() {
        let chrome = r#"<!DOCTYPE NETSCAPE-Bookmark-file-1><DL><p><DT><H3 ADD_DATE="1" PERSONAL_TOOLBAR_FOLDER="true">Bookmarks bar</H3><DL><p><DT><A HREF="https://a.se/">a</A><DT><H3>R &amp; D</H3><DL><p><DT><A HREF='https://b.se/'>b</A></DL><p><DT><H3>Nothing</H3><DL><p></DL><p></DL><p><DT><A HREF="https://c.se/">c</A></DL><p>"#;
        assert_eq!(says(&from_html(chrome)), "a [R & D: b] [Other bookmarks: c]");
        let firefox = r#"<DL><p><DT><A HREF="https://a.se/">a</A><DT><H3 PERSONAL_TOOLBAR_FOLDER="true">Toolbar</H3><DL><p><DT><A HREF="https://b.se/">b</A></DL><p><DT><H3 UNFILED_BOOKMARKS_FOLDER="true">Other Bookmarks</H3><DL><p><DT><A HREF="https://c.se/">c</A></DL></DL>"#;
        assert_eq!(says(&from_html(firefox)), "b [Other bookmarks: a c]");
        // Safari says nothing about which one is its bar, and closes nothing twice.
        let safari = r#"<DT><H3 FOLDED>Favourites</H3><DL><p><DT><A HREF="https://a.se/">a</A><DT><H3 FOLDED>Trips</H3><DL><p><DT><A HREF="https://b.se/">b</A></DL><p></DL><p><DT><H3 id="com.apple.ReadingList">Reading List</H3><DL><p><DT><A HREF="https://c.se/">c</A>"#;
        assert_eq!(says(&from_html(safari)), "[Favourites: a [Trips: b]] [Reading List: c]");
        // Broken in every way, it still gives what it has.
        assert_eq!(says(&from_html("</DL></DL><DT><A HREF=\"https://a.se/\">a</A></DL><H3>x")), "a");
        let deep = "<H3>f</H3><DL>".repeat(3000) + r#"<A HREF="https://a.se/">a</A>"#;
        assert_eq!(says(&from_html(&deep)).matches('[').count(), DEEP);
    }
    #[test]
    fn a_folder_that_hangs_from_nothing_loses_nothing() {
        let s = mem();
        add(&s, "a b c");
        let (x, y) = (s.folder_new("X", 0, None).unwrap(), s.folder_new("Y", 0, None).unwrap());
        s.mark_to(&page("a"), x, None).unwrap();
        s.db.execute("UPDATE folders SET folder=?1 WHERE id=?2", [y, x]).unwrap();
        s.db.execute("UPDATE folders SET folder=?1 WHERE id=?2", [x, y]).unwrap();
        s.db.execute("UPDATE marks SET folder=77 WHERE url='https://b.se/'", []).unwrap();
        let all = s.shelf();
        let mut l: Vec<_> = pages(&all).iter().map(|p| p.1.to_string()).collect();
        l.sort();
        assert_eq!(l, ["a", "b", "c"]);
    }
    #[test]
    fn a_menu_can_say_which_one() {
        for w in [page("a:b"), Which::Folder(12)] { assert_eq!(Which::reads(&w.says()), Some(w)) }
        for t in ["", "x", "fx", "é"] { assert_eq!(Which::reads(t), None) }
    }
}
