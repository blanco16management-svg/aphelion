//! One browser window: its tabs, groups, split view, music and tools. No drawing and no web engine
//! here; those live in `plat`, once for the Mac and once for Windows.
use crate::app::{self, Item};
use crate::plat::{self, Shell, View};
use crate::store::{host_of, now, resolve, site_name};
use crate::ui::{self, Hit, PICK, R, ROW1, Spot, r};
use crate::net::{self, vpn::Link};
use crate::profile::Route;
use crate::ext::What;
use crate::sound::{self, Sound};
use crate::{ext, group, kit, pages, profile, spaces, vault};
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::{Rc, Weak};

pub const HOME: &str = "aphelion://newtab";
/// The introduction. Alone in a window, it has the whole window to itself.
pub const WELCOME: &str = "aphelion://welcome";
pub const JOURNEY: &str = "aphelion://journey";
pub const WRAPPED: &str = "aphelion://wrapped";
pub const NEWYEAR: &str = "aphelion://newyear";

#[derive(Clone, Default, serde::Deserialize)]
#[serde(default)]
pub struct Media {
    pub playing: bool,
    pub title: String,
    pub artist: String,
    pub art: String,
    pub next: bool,
    pub prev: bool,
    /// How far it is and how long it lasts, in seconds, and when the page said so. 0 long: it doesn't end, or nobody knows.
    pub at: f64,
    pub long: f64,
    #[serde(skip)]
    pub when: Option<std::time::Instant>,
}

pub struct Tab {
    pub id: u32,
    pub view: RefCell<Option<View>>,
    pub url: RefCell<String>,
    pub title: RefCell<String>,
    /// The address and the name it had when the name went away. A page that crashes on a Mac loses its name first.
    pub unnamed: RefCell<Option<(String, String)>>,
    /// What the page says it is about, for sorting. Never saved.
    pub about: RefCell<String>,
    /// The group you put it in yourself. Empty: in none.
    pub fixed: RefCell<Option<String>>,
    /// Where it was when you moved another tab: on this site, in this group or in none. There it stays until it goes to another site.
    pub rests: RefCell<Option<(String, Option<String>)>>,
    pub group: RefCell<Option<String>>,
    /// The tab it was opened from.
    pub from: u32,
    /// You went somewhere else in it since, so where it was opened from says nothing about it any more.
    pub strayed: Cell<bool>,
    pub used: Cell<i64>,
    pub saved: RefCell<Option<plat::Saved>>,
    /// Where you were on the page, and for which address that is. place.js goes back there.
    place: RefCell<Option<(String, Value)>>,
    /// Frames of other sites in this page in which you wrote something that isn't sent. left.js tells.
    left: RefCell<HashSet<String>>,
    pub asleep: Cell<bool>,
    pub tint: Cell<Option<ui::Rgb>>,
    pub icon: RefCell<Option<plat::Icon>>,
    pub loading: Cell<bool>,
    pub progress: Cell<f64>,
    /// A login that was just sent: site, name, password. Offered for saving once it seems to have worked.
    pub login: RefCell<Option<(String, String, String)>>,
    /// The name you gave on the page before: many sites only ask for the password on the next one. The site, and the name.
    pub called: RefCell<Option<(String, String)>>,
    /// The site, name and password of an account you are making, when Aphelion chose the password.
    pub made: RefCell<Option<(String, String, String)>>,
    /// The engine says sound is coming out.
    pub noise: Cell<bool>,
    pub muted: Cell<bool>,
    pub media: RefCell<Option<Media>>,
    pub art: RefCell<Option<(String, Vec<u8>)>>,
    /// When it last started playing, to pick what "now playing" means.
    pub heard: Cell<u64>,
    /// It stands above today's tabs, and is never closed by accident.
    pub pinned: Cell<bool>,
    /// A tile at the top, in every space. Those are always pinned as well.
    pub fav: Cell<bool>,
    /// The space it belongs to. 0 in a private window.
    pub space: Cell<u32>,
    /// There is an article to read; true while it is shown that way.
    pub reader: Cell<Option<bool>>,
    /// There is a video that can pop out.
    pub video: Cell<bool>,
    /// Nothing has been shown in it yet. If its address turns out to be a download, it closes again.
    pub empty: Cell<bool>,
    /// It shows Aphelion's own page about what went wrong, which doesn't belong in the history.
    pub failed: Cell<bool>,
    /// The same, for as long as that page stands there. Only then its Support button counts.
    pub broken: Cell<bool>,
    /// The engine under it stopped while nobody was looking. It loads again when you come back.
    pub died: Cell<bool>,
    /// How often that happened in sight lately, and when last.
    pub falls: Cell<(u32, i64)>,
    /// You want to wait for a page that doesn't answer: until then nobody asks again.
    pub patient: Cell<i64>,
    /// Its site has no secure connection, and that is on screen with the question whether to open it anyway.
    pub plain: RefCell<String>,
    /// Its page is on the way and the view is still bare. After a moment the dots show meanwhile, at `at`.
    pub bare: Cell<bool>,
    /// Only for a look, in a small window of its own.
    pub peek: Cell<bool>,
    pub dots: RefCell<Option<Rc<ui::Swirl>>>,
    pub at: Cell<R>,
    /// "Fix this page" loads it again; then comes the question whether that helped.
    pub fixing: Cell<bool>,
    /// How fast and how loud it plays, and whether it is being read to you.
    pub tuned: kit::Tuned,
    /// Which profile it belongs to.
    pub profile: Cell<u32>,
    /// Who the page has talked to.
    pub report: RefCell<net::Report>,
    /// How big a page wanted the window it opened, and when. Taken out once that window is a small one.
    pub wanted: Cell<Option<((f64, f64), std::time::Instant)>>,
    /// The kinds of links for other apps that this page came with by itself. It gets one try with each.
    pub tried: RefCell<Vec<String>>,
    pub dev: RefCell<Option<View>>,
    /// A pretend screen size, from the developer tools.
    pub device: Cell<Option<(f64, f64)>>,
    /// A website that comes through Tor, whose page only has sizes that many have.
    pub boxed: Cell<bool>,
}

impl Tab {
    pub fn name(&self) -> String {
        let t = self.title.borrow();
        if !t.is_empty() {
            return t.clone();
        }
        let u = self.url.borrow();
        let host = host_of(&u);
        // The number of a router or a server is its name.
        if *u == HOME { "New tab".into() } else if host.parse::<std::net::IpAddr>().is_ok() { host } else { site_name(&host) }
    }
    pub fn web(&self) -> bool { self.url.borrow().starts_with("http") }
    pub fn host(&self) -> String { host_of(&self.url.borrow()) }
    pub fn loud(&self) -> bool { self.noise.get() || self.media.borrow().as_ref().is_some_and(|m| m.playing) }
}

/// How a saved login looks in a list: its name, and where it was saved when that isn't right here.
fn login_row(a: &vault::Saved, url: &str) -> (String, String) {
    (if a.1.is_empty() { "No username".into() } else { a.1.clone() }, if vault::origin(url).as_ref() == Some(&a.0) { String::new() } else { host_of(&a.0) })
}

/// What stands over a page in a small window: always whose it is, never what the page calls itself.
fn small_name(t: &Tab, url: &str) -> String {
    let host = host_of(url);
    let name = if host.is_empty() { "Sign in".into() } else if url.starts_with("http:") && !net::is_onion(&host) { format!("Not secure: {host}") } else { host };
    if t.peek.get() { format!("{name}, {} keeps it as a tab", if cfg!(windows) { "Ctrl+O" } else { "⌘O" }) } else { name }
}

/// The chat is never narrower or wider than this.
const CHAT: (f64, f64) = (320.0, 560.0);
const STUCK: &str = "This page isn’t answering";
const TYPE: &str = "Search or type a site";
/// Aphelion's own pages that a private window doesn't have.
const PAGES: [&str; 15] = ["try", "example", "newyear", "downloads", "history", "bookmarks", "settings", "speed", "new", "tour", "journey", "handle", "profile", "wrapped", "cards"];
const FIND_TAB: &str = "Search tabs";
/// How it is going with Tor, in words. `on`: also when all is well.
fn tor_says(on: bool) -> Option<&'static str> {
    match crate::tor::state() { crate::tor::ON => on.then_some("Tor is on"), crate::tor::FAILED => Some("Can’t connect to Tor"), _ => Some("Connecting to Tor") }
}

/// The steps Tor Browser takes for the size of a page.
fn even(n: f64) -> f64 { let step = match n { n if n <= 500.0 => 50.0, n if n <= 1600.0 => 100.0, _ => 200.0 }; ((n / step).floor() * step).max(step) }
#[test]
fn sizes_go_in_steps() { assert_eq!([1264.0, 733.0, 499.0, 1601.0, 2543.0, 20.0].map(even), [1200.0, 700.0, 450.0, 1600.0, 2400.0, 50.0]) }

/// A question or message in the corner. `skip` runs if it goes away without an answer.
pub struct Ask {
    pub title: String,
    pub sub: String,
    pub acts: Vec<(&'static str, Act)>,
    pub tab: Option<u32>,
    /// The page itself asks this, so the question goes together with it.
    pub page: bool,
    pub skip: Option<Box<dyn FnOnce()>>,
    /// How far something is, 0 to 1, drawn between the words and the buttons.
    pub bar: Option<Rc<Cell<f64>>>,
}
pub type Act = Box<dyn FnOnce(&Rc<Win>)>;
impl Drop for Ask {
    fn drop(&mut self) {
        if let Some(s) = self.skip.take() { s() }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Grip { Split, Dev, Chat, Side }
/// Which click of a divider this is: one every 28 points.
fn notch(at: f64) -> i32 { (at / 28.0).round() as i32 }

/// What floats over the page, from the lowest to the topmost.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Float { Fill, Find, Shelf, Player, Site, Vpn, Kit, Group, Space, Note, Drop, Card, Held }
/// Keys for a panel: to the next or the last button, use it, away from it, and to the panel in the first place.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Key { Next, Back, Down, Up, Go, Leave, Into }
pub const FLOATS: [Float; 13] = [Float::Fill, Float::Find, Float::Shelf, Float::Player, Float::Site, Float::Vpn, Float::Kit, Float::Group, Float::Space, Float::Note, Float::Drop, Float::Card, Float::Held];
/// The one text field for panels, and where it lies in those that have it: what you look for on the page, or the name of a group.
impl Float {
    /// What a click in it is called in a report.
    pub fn word(self) -> &'static &'static str {
        match self {
            Float::Fill => &"in the list of logins", Float::Find => &"in find on page", Float::Shelf => &"in downloads", Float::Player => &"in the music player", Float::Site => &"in the panel of the site", Float::Vpn => &"in vpn",
            Float::Kit => &"in extensions", Float::Group => &"in the panel of a group", Float::Space => &"in the panel of a space", Float::Note => &"in a question", Float::Drop => &"in the suggestions", Float::Card => &"on the card of a tab", Float::Held => &"on something held",
        }
    }
    /// At the foot of the sidebar, when there is one, so it opens upwards.
    pub fn at_foot(self) -> bool { matches!(self, Float::Shelf | Float::Player | Float::Vpn | Float::Kit) }
}
pub fn field_in(f: Float) -> Option<R> { match f { Float::Find => Some(ui::FIND_TEXT), Float::Group | Float::Space => Some(ui::GROUP_TEXT), _ => None } }

/// Your saved logins, under the field of a page that you are in.
pub struct Logins { tab: u32, field: R, all: Vec<vault::Saved>, picked: Option<usize>, first: f64 }
/// As many as show at once.
const LOGINS: usize = 6;

/// One line under the address, and where it leads.
#[derive(Clone)]
pub struct Pick { pub to: To, pub row: ui::Row }
#[derive(Clone, Debug)]
pub enum To { Url(String), Tab(u32), Do(i32) }
/// A closed tab, or all tabs of a closed window.
pub struct Shut { pub tabs: Vec<Gone>, pub window: bool }
/// What it takes to open a closed tab again: `at` is its place in the bar, `saved` its history and how far it was scrolled.
pub struct Gone { pub url: String, title: String, pub profile: u32, pinned: bool, fav: bool, space: u32, at: usize, saved: Option<plat::Saved> }
/// As many as "Reopen Closed Tab" goes back.
const SHUT: usize = 25;
#[derive(Clone, Copy)]
/// `page`: not the tab itself but the page in it, taken from the address.
struct Drag { id: u32, from: (f64, f64), grab: (f64, f64), moved: bool, page: bool }

/// A page in a window of its own, for signing in somewhere. It isn't in the bar, and nothing keeps it for later.
/// Without a frame nobody sees it yet: its page may only be on its way there.
pub struct Small { pub tab: Rc<Tab>, pub frame: Option<plat::Small> }

pub struct Win {
    pub me: Weak<Win>,
    pub shell: Shell,
    pub private: bool,
    pub tor: Cell<bool>,
    /// No scripts on the pages of this Tor window.
    pub bare_pages: Cell<bool>,
    pub tabs: RefCell<Vec<Rc<Tab>>>,
    pub small: RefCell<Vec<Small>>,
    pub active: Cell<u32>,
    pub split: Cell<Option<u32>>,
    /// The page you go to comes from this side, -1 or 1: the one its tab is on.
    comes: Cell<f64>,
    /// The tab that just opened in front, and the one you were on. Forgotten once you go to another tab yourself.
    came: Cell<(u32, u32)>,
    /// The active tab is the right half of the split.
    pub right: Cell<bool>,
    pub ratio: Cell<f64>,
    pub travel: crate::travel::Travel,
    /// The last click of the divider in your hand.
    notch: Cell<i32>,
    /// What was closed in a private window, the newest last. It ends with the window. Normal windows share one list in `App`.
    pub closed: RefCell<Vec<Shut>>,
    /// How far you zoomed in on sites in a private window. Normal windows keep that in the store.
    pub zooms: RefCell<HashMap<String, f64>>,
    /// Ads and trackers stopped since this private window was opened or emptied.
    pub stopped: Cell<u32>,
    pub picks: RefCell<Vec<Pick>>,
    pub picked: Cell<Option<usize>>,
    /// The pages from your history in that list, and in the one on the home screen, and for which words they are.
    past: [RefCell<(String, Vec<Pick>)>; 2],
    /// What you typed yourself, all that the field says since then, and the site that Aphelion completed it to.
    wrote: RefCell<(String, String, Option<String>)>,
    adding: Cell<bool>,
    /// The address field is searching open tabs. `first` is how far that list is scrolled.
    listing: Cell<bool>,
    first: Cell<f64>,
    faces: RefCell<HashMap<String, Option<plat::Icon>>>,
    /// Your bookmarks the way the bar shows them, where what you held over them goes, how high the bar was, and the folder that gets a name.
    pub(crate) marks_seen: RefCell<crate::marks::Seen>,
    pub(crate) marks_aim: RefCell<Option<ui::Aim>>,
    pub(crate) was_high: Cell<f64>,
    pub(crate) naming: Cell<Option<i64>>,
    pub locked: Cell<bool>,
    pub hits: RefCell<Vec<(R, Hit)>>,
    pub over: RefCell<Option<Hit>>,
    pub motion: ui::Motion,
    /// The panels that made their sound when they opened.
    heard: RefCell<Vec<Float>>,
    ticking: Cell<bool>,
    pub card: crate::card::Card,
    /// The chat beside your tabs, how much room it takes, and whether it is about to come in.
    pub chat: RefCell<Option<View>>,
    talks: Cell<f64>,
    coming: Cell<bool>,
    /// The keys for reload are down, and that press has done what it does.
    pub reloads: Cell<bool>,
    glowing: Cell<bool>,
    /// The tab in your hand off the row, where the mouse is, and what happens when you let go.
    pub held: Cell<Option<(u32, f64, f64, crate::hand::Drop)>>,
    drag: Cell<Option<Drag>>,
    /// What the tabs were like when they were last sorted.
    sorted: Cell<u64>,
    /// Where the pages lie, and which one has the ring. `back` is what was last painted behind them.
    pub cards: RefCell<Vec<(R, bool)>>,
    /// The pages that show the dots, the last time all of that was drawn.
    dotted: RefCell<Vec<u32>>,
    back: Cell<Option<ui::Backdrop>>,
    asks: RefCell<Vec<Ask>>,
    /// The little player is open.
    pub player: Cell<bool>,
    /// The tab you were on before the journey, and whether the journey made this window fill the screen.
    pub before: Cell<u32>,
    pub filled: Cell<bool>,
    /// The journey began by itself.
    pub alone: Cell<bool>,
    /// What the music sounds like at this moment, while the player is open.
    pub sound: Cell<Option<crate::beat::Sound>>,
    /// The downloads panel is open. `peek`: it opened by itself and goes away by itself.
    pub shelf: Cell<bool>,
    peek: Cell<u64>,
    /// The panel under the name of a group, while it is open. `telling`: the page with all groups hears about something in a moment.
    pub fold: RefCell<Option<crate::groups::Fold>>,
    fields: RefCell<Option<Logins>>,
    pub telling: Cell<bool>,
    /// The space you are in, the tab you were on in each of them, and the groups you closed.
    pub space: Cell<u32>,
    pub lasts: RefCell<HashMap<u32, u32>>,
    pub folded: RefCell<Vec<(u32, String)>>,
    /// The panel of the space is open.
    pub titled: Cell<bool>,
    pub side: spaces::Side,
    /// The panel about the site is open. `whole`: with all companies, scrolled this far. `soon`: news is on its way to it.
    pub site: Cell<bool>,
    whole: Cell<bool>,
    /// Deleting what the site saved: 0 not asked for, 1 asked whether you are sure, 2 done.
    erased: Cell<u8>,
    down: Cell<f64>,
    soon: Cell<bool>,
    /// The extensions panel is open, and where the knobs of its switches are.
    pub kit: Cell<bool>,
    pub knobs: Cell<[f64; 3]>,
    /// What moves on each panel under the mouse, and whether that panel is about to be drawn again.
    touch: [(RefCell<ui::Touch>, Cell<bool>); FLOATS.len()],
    /// How high each open panel is while it grows or shrinks, and whether it is about to go on.
    tall: [(Cell<Option<ui::Tall>>, Cell<bool>); FLOATS.len()],
    /// The VPN panel, its ball and the country that was picked.
    pub vpn: Cell<bool>,
    globe: RefCell<Option<ui::Swirl>>,
    place: Cell<usize>,
    /// Where the keyboard is on a panel, once it was used there.
    focus: Cell<Option<(Float, usize, &'static str)>>,
    /// Where the knob of the site panel's switch is.
    knob: Cell<f64>,
    /// Something with dots in it is being drawn again and again.
    turning: Cell<bool>,
    finding: Cell<bool>,
    found: Cell<Option<(usize, usize)>>,
    /// What was searched for last, and how many steps that search has taken.
    sought: RefCell<String>,
    stride: Cell<i64>,
    /// Private windows forget permissions when they close.
    perms: RefCell<HashMap<(String, String), bool>>,
}

impl Win {
    pub fn new(shell: Shell, private: bool) -> Rc<Win> {
        Rc::new_cyclic(|me| Win {
            me: me.clone(), shell, private, tor: Cell::new(false), bare_pages: Cell::new(false), tabs: RefCell::default(), small: RefCell::default(), active: Cell::new(0), split: Cell::new(None), comes: Cell::new(0.0), came: Cell::new((0, 0)), right: Cell::new(false), ratio: Cell::new(0.5), notch: Cell::new(0), travel: Default::default(),
            sorted: Cell::new(0), dotted: RefCell::default(), closed: RefCell::default(), zooms: RefCell::default(), stopped: Cell::new(0), picks: RefCell::default(), picked: Cell::new(None), past: Default::default(), wrote: RefCell::default(), adding: Cell::new(false), listing: Cell::new(false), first: Cell::new(0.0), faces: RefCell::default(), marks_seen: RefCell::default(), marks_aim: RefCell::default(), was_high: Cell::new(0.0), naming: Cell::new(None), locked: Cell::new(false), hits: RefCell::default(), over: RefCell::default(), motion: ui::Motion::default(), heard: RefCell::default(), ticking: Cell::new(false), drag: Cell::new(None), cards: RefCell::default(), back: Cell::new(None),
            touch: Default::default(), tall: Default::default(), card: Default::default(), chat: RefCell::default(), talks: Cell::new(0.0), coming: Cell::new(false), glowing: Cell::new(false), reloads: Cell::new(false), held: Cell::new(None), asks: RefCell::default(), player: Cell::new(false), before: Cell::new(0), filled: Cell::new(false), alone: Cell::new(false), sound: Cell::new(None), shelf: Cell::new(false), peek: Cell::new(0), fold: RefCell::default(), fields: RefCell::default(), telling: Cell::new(false), space: Cell::new(if private { 0 } else { spaces::first() }), lasts: RefCell::default(), folded: RefCell::default(), titled: Cell::new(false), side: Default::default(), site: Cell::new(false), whole: Cell::new(false), erased: Cell::new(0), down: Cell::new(0.0), soon: Cell::new(false), kit: Cell::new(false), knobs: Cell::default(), vpn: Cell::new(false), globe: RefCell::default(), place: Cell::new(0), focus: Cell::new(None), knob: Cell::new(1.0), turning: Cell::new(false), finding: Cell::new(false), found: Cell::new(None), sought: RefCell::default(), stride: Cell::new(0), perms: RefCell::default(),
        })
    }
    /// A tab or a group is in your hand.
    pub fn dragging(&self) -> bool { self.drag.get().is_some_and(|d| d.moved) }
    pub fn rc(&self) -> Rc<Win> { self.me.upgrade().expect("window alive") }

    // ── tabs ──

    pub fn tab(&self, id: u32) -> Option<Rc<Tab>> { self.tabs.borrow().iter().find(|t| t.id == id).cloned() }
    pub fn current(&self) -> Option<Rc<Tab>> { self.tab(self.active.get()) }
    /// Also a page in a small window, which no other list of tabs has.
    pub fn tab_of(&self, v: &View) -> Option<Rc<Tab>> {
        let has = |t: &&Rc<Tab>| t.view.borrow().as_ref().is_some_and(|x| x.same(v));
        self.tabs.borrow().iter().find(has).cloned().or_else(|| self.small.borrow().iter().map(|s| &s.tab).find(has).cloned())
    }
    fn small_tab(&self, id: u32) -> Option<Rc<Tab>> { self.small.borrow().iter().find(|s| s.tab.id == id).map(|s| s.tab.clone()) }
    pub fn any_tab(&self, id: u32) -> Option<Rc<Tab>> { self.tab(id).or_else(|| self.small_tab(id)) }
    /// The page in the small window you are in.
    pub fn small_front(&self) -> Option<Rc<Tab>> { self.small.borrow().iter().find(|s| s.frame.as_ref().is_some_and(|f| f.is_front())).map(|s| s.tab.clone()) }
    /// Every website that is open, also in small windows.
    #[cfg(target_os = "macos")]
    pub fn views(&self) -> Vec<View> { self.tabs.borrow().iter().chain(self.small.borrow().iter().map(|s| &s.tab)).filter_map(|t| t.view.borrow().clone()).collect() }
    pub fn dev_of(&self, v: &View) -> Option<Rc<Tab>> { self.tabs.borrow().iter().find(|t| t.dev.borrow().as_ref().is_some_and(|x| x.same(v))).cloned() }
    pub fn web(&self) -> Option<View> { self.current().and_then(|t| t.view.borrow().clone()) }

    fn insert(&self, url: &str, title: &str, near: bool) -> Rc<Tab> {
        let tab = Rc::new(self.blank(url, title, near));
        self.put_in(&tab, near);
        tab
    }
    fn put_in(&self, tab: &Rc<Tab>, near: bool) {
        let cur = self.current();
        let mut tabs = self.tabs.borrow_mut();
        let at = cur.filter(|_| near).and_then(|c| tabs.iter().position(|t| t.id == c.id)).map_or(tabs.len(), |i| i + 1);
        tabs.insert(at, tab.clone());
    }
    fn blank(&self, url: &str, title: &str, near: bool) -> Tab {
        let cur = self.current();
        let tab = Tab {
            id: app::next_id(), view: RefCell::default(), url: RefCell::new(url.into()), title: RefCell::new(title.into()), unnamed: RefCell::default(),
            about: RefCell::default(), fixed: RefCell::default(), rests: RefCell::default(), group: RefCell::default(), from: cur.as_ref().filter(|t| near && t.web()).map_or(0, |t| t.id), strayed: Cell::new(false),
            used: Cell::new(now()), saved: RefCell::default(), place: RefCell::default(), left: RefCell::default(), asleep: Cell::new(false), tint: Cell::new(None), icon: RefCell::default(), loading: Cell::new(false), progress: Cell::new(0.0), login: RefCell::default(), called: RefCell::default(),
            boxed: Cell::new(false), noise: Cell::new(false), muted: Cell::new(false), media: RefCell::default(), art: RefCell::default(), heard: Cell::new(0), pinned: Cell::new(false), fav: Cell::new(false), space: Cell::new(self.space.get()), reader: Cell::new(None), video: Cell::new(false), empty: Cell::new(true), died: Cell::new(false), falls: Cell::new((0, 0)), patient: Cell::new(0), failed: Cell::new(false), broken: Cell::new(false), plain: RefCell::default(), bare: Cell::new(false), peek: Cell::new(false), dots: RefCell::default(), at: Cell::default(), fixing: Cell::new(false), made: RefCell::default(), tuned: Default::default(), profile: Cell::new(0), report: RefCell::default(), tried: RefCell::default(), wanted: Cell::new(None), dev: RefCell::default(), device: Cell::new(None),
        };
        // Aphelion's own pages belong to no profile, so they start in Everyday.
        // A new tab in a space with a profile opens there.
        let own = url.starts_with("aphelion:") && url != HOME;
        tab.profile.set(if own { 0 } else { cur.as_ref().filter(|_| near).map_or_else(|| self.space_profile(), |t| t.profile.get()) });
        tab
    }

    /// Opens in the profile the site was put in, or else where you are.
    pub fn new_tab(&self, url: &str, front: bool) -> Rc<Tab> { self.new_tab_in(url, front, None) }
    pub fn new_tab_in(&self, url: &str, front: bool, profile: Option<u32>) -> Rc<Tab> {
        let url = crate::first::opens(self, url, front);
        let tab = self.insert(url, "", url != HOME);
        if !self.private { if let Some(p) = profile.or_else(|| profile::of(&tab.host())) { tab.profile.set(p) } }
        self.wake(&tab);
        // One that opens behind this page is a small thing.
        if self.tabs.borrow().len() > 1 { sound::play(if front { Sound::Down } else { Sound::Tick }) }
        if front { self.open_front(tab.id) } else { self.regroup() }
        crate::first::more(self);
        tab
    }

    /// A tab from last time. It loads only when clicked.
    pub fn restore(&self, url: &str, title: &str, group: Option<String>) -> Rc<Tab> {
        let tab = self.insert(url, title, false);
        tab.asleep.set(true);
        *tab.group.borrow_mut() = group;
        self.known_icon(&tab);
        tab
    }

    /// A window the page `by` opened. That page keeps its link to it, which sign-in pop-ups need. `size`: how big it should be,
    /// for one that isn't meant to be a tab.
    pub fn popup(&self, url: &str, by: &View, size: Option<(f64, f64)>, profile: u32, make: impl FnOnce(&Shell) -> View) -> View {
        let mut t = self.blank(url, "", true);
        // It stays with the page that opened it, also when another tab was in front.
        let by = self.tab_of(by);
        if let Some(b) = &by { t.from = if self.tab(b.id).is_some() { b.id } else { b.from }; if !b.fav.get() { t.space.set(b.space.get()) } }
        t.profile.set(profile);
        t.wanted.set(size.map(|s| (s, std::time::Instant::now())));
        let (t, v) = (Rc::new(t), make(&self.shell));
        *t.view.borrow_mut() = Some(v.clone());
        if size.is_some() && net::may_sign_in(url, &by.map(|b| b.host()).unwrap_or_default()) {
            self.small.borrow_mut().push(Small { tab: t.clone(), frame: None });
            if net::signs_in(&host_of(url)) { self.lift(&t) } else { self.land_in(1.5, t.id) }
            return v;
        }
        sound::play(Sound::Down);
        self.put_in(&t, true);
        self.open_front(t.id);
        v
    }

    // ── a look at a link ──

    /// Shift and a click on a link: the page lies over this one, for a look. Nothing in here moves for it.
    /// `make`: the engine has it ready, along with what a form sent.
    pub fn peek(&self, url: &str, by: &View, make: Option<(u32, Box<dyn FnOnce(&Shell) -> View>)>) {
        let Some(from) = self.tab_of(by).filter(|_| !self.locked.get()) else { return };
        let from = if self.tab(from.id).is_some() { from.id } else { from.from };
        self.close_smalls(|t| t.peek.get());
        let mut t = self.blank(url, "", true);
        t.from = from;
        match &make { Some((p, _)) => t.profile.set(*p), None => if !self.private { if let Some(p) = profile::of(&t.host()) { t.profile.set(p) } } }
        t.peek.set(true);
        // The page you came from stays in sight on every side.
        let (w, h) = self.shell.stage();
        t.wanted.set(Some(((w * 0.76, h * 0.88), std::time::Instant::now())));
        let t = Rc::new(t);
        if let Some((_, make)) = make { let v = make(&self.shell); *t.view.borrow_mut() = Some(v) }
        self.small.borrow_mut().push(Small { tab: t.clone(), frame: None });
        if t.view.borrow().is_none() { self.wake(&t) }
        // First, so it comes under the new window.
        self.dim();
        self.lift(&t);
        sound::play(Sound::Down);
    }
    /// The page behind it is darker for as long as you look.
    fn dim(&self) { self.shell.dim(self.small.borrow().iter().any(|s| s.tab.peek.get())) }
    pub fn peeks(&self) -> bool { self.small_front().is_some_and(|t| t.peek.get()) }
    /// What you looked at stays, as a tab.
    pub fn keep_peek(&self) {
        let Some(s) = ({ let mut l = self.small.borrow_mut(); l.iter().position(|s| s.tab.peek.get()).map(|i| l.remove(i)) }) else { return };
        s.tab.peek.set(false);
        self.dim();
        if let Some(v) = &*s.tab.view.borrow() { v.place(&self.shell, None) }
        if let Some(f) = s.frame { f.close() }
        self.put_in(&s.tab, true);
        self.select(s.tab.id);
        self.shell.front();
        sound::play(Sound::Tick);
    }
    pub fn end_peek(&self) {
        let Some(s) = ({ let mut l = self.small.borrow_mut(); l.iter().position(|s| s.tab.peek.get()).map(|i| l.remove(i)) }) else { return };
        sound::play(Sound::Up);
        self.dim();
        let Some(f) = s.frame else { return self.detach(&s.tab) };
        if f.is_front() && !self.locked.get() { self.shell.front() }
        let (me, tab, frame) = (self.me.clone(), s.tab, f.clone());
        f.fall(self.shell.calm(), move || {
            if let Some(w) = me.upgrade() { w.detach(&tab) }
            frame.close();
        });
    }
    /// You pressed on the page behind it. What you typed in there, or what plays there, isn't closed for that.
    pub fn beside_peek(&self, v: Option<&View>) {
        let Some(t) = self.small.borrow().iter().find(|s| s.tab.peek.get()).map(|s| s.tab.clone()) else { return };
        let Some(own) = t.view.borrow().clone().filter(|own| v.is_none_or(|v| !own.same(v))) else { return };
        let me = self.me.clone();
        own.js(pages::IDLE_JS, true, move |r| if matches!(r, Ok(Value::Bool(true) | Value::Object(_))) { if let Some(w) = me.upgrade().filter(|w| w.small_tab(t.id).is_some()) { w.end_peek() } });
    }

    // ── small windows, for signing in ──

    /// A page is on its way somewhere. A window that a page opened a moment ago becomes a small one when it turns out to be for signing in.
    pub fn heads(&self, v: &View, url: &str) {
        let Some(t) = self.tab_of(v).filter(|t| t.wanted.get().is_some_and(|w| w.1.elapsed().as_secs() < 20) && net::signs_in(&host_of(url))) else { return };
        let me = self.me.clone();
        plat::later(0.0, move || if let Some(w) = me.upgrade() { w.lift(&t) });
    }
    /// It wasn't for signing in after all: a tab like any other.
    fn land_in(&self, secs: f64, id: u32) {
        let me = self.me.clone();
        plat::later(secs, move || if let Some(w) = me.upgrade() {
            let Some(t) = ({ let mut l = w.small.borrow_mut(); l.iter().position(|s| s.tab.id == id && s.frame.is_none()).map(|i| l.remove(i).tab) }) else { return };
            w.put_in(&t, true);
            w.select(id);
        });
    }
    /// Gives a page a small window over this one.
    fn lift(&self, t: &Rc<Tab>) {
        let Some(v) = t.view.borrow().clone() else { return };
        let was = self.tab(t.id).is_some();
        // The only tab stays: a window without one would close.
        if was && self.tabs.borrow().len() < 2 { return }
        let Some((size, _)) = t.wanted.take() else { return };
        if was {
            self.small.borrow_mut().push(Small { tab: t.clone(), frame: None });
            self.tabs.borrow_mut().retain(|x| x.id != t.id);
            if self.split.get() == Some(t.id) { self.split.set(None) }
            if self.active.get() == t.id {
                // Back to the page that asked for it.
                let next = self.split.take().or_else(|| self.tab(t.from).map(|t| t.id)).or_else(|| self.order().into_iter().max_by_key(|t| t.used.get()).map(|t| t.id));
                if let Some(n) = next { self.select(n) }
            } else { self.regroup(); self.place() }
        }
        t.at.set(R::default());
        t.dots.take();
        t.bare.set(false);
        let frame = plat::Small::new(&self.shell, &v, size);
        frame.name(&small_name(t, &t.url.borrow()));
        if self.private && app::pref_on("private_hide") { frame.unseen(true) }
        if self.locked.get() { frame.hide(true) }
        if let Some(s) = self.small.borrow_mut().iter_mut().find(|s| s.tab.id == t.id) { s.frame = Some(frame) }
        if !self.locked.get() { self.frames(|f| f.front(), Some(t.id)) }
        // One that was a tab, and a look at a link, were heard already.
        if !was && !t.peek.get() { sound::play(Sound::Down) }
    }
    /// Does something with one small window, or with all of them.
    pub fn frames(&self, f: impl Fn(&plat::Small), id: Option<u32>) {
        let all: Vec<plat::Small> = self.small.borrow().iter().filter(|s| id.is_none_or(|i| i == s.tab.id)).filter_map(|s| s.frame.clone()).collect();
        all.iter().for_each(f);
    }
    /// `itself`: the page closed it. When you had just sent a password there, that was the right one.
    pub fn close_small(&self, id: u32, itself: bool) -> bool {
        let Some(s) = ({ let mut l = self.small.borrow_mut(); l.iter().position(|s| s.tab.id == id).map(|i| l.remove(i)) }) else { return false };
        self.dim();
        let front = s.frame.as_ref().is_some_and(|f| f.is_front());
        let sent = s.tab.login.take().filter(|_| itself);
        self.detach(&s.tab);
        if let Some(f) = s.frame { f.close() }
        if front && !self.locked.get() { self.shell.front() }
        if let Some(l) = sent { self.offer_login(l) }
        true
    }
    /// Its page goes to another window: questions about it, small windows it opened and its developer tools don't come along.
    pub fn forget_page(&self, t: &Rc<Tab>) {
        let id = t.id;
        self.close_smalls(|s| s.from == id);
        if let Some(d) = t.dev.take() { d.close(&self.shell) }
        let gone: Vec<Ask> = { let mut a = self.asks.borrow_mut(); let (g, k) = a.drain(..).partition(|x| x.tab == Some(id)); *a = k; g };
        drop(gone);
    }
    /// A tab from another window, in front.
    pub fn receive(&self, t: &Rc<Tab>) {
        t.space.set(self.space.get());
        t.fav.set(false);
        self.put_in(t, false);
        self.select(t.id);
    }
    fn close_smalls(&self, which: impl Fn(&Tab) -> bool) {
        let ids: Vec<u32> = self.small.borrow().iter().filter(|s| which(&s.tab)).map(|s| s.tab.id).collect();
        for id in ids { self.close_small(id, false); }
    }
    /// You close it: with its button or with a key.
    pub fn shut_small(&self, id: u32) {
        let Some(t) = self.small_tab(id) else { return };
        if t.peek.get() { return self.end_peek() }
        sound::play(Sound::Up);
        self.close_small(id, false);
    }
    /// A page closes its own window.
    pub fn closes_itself(&self, id: u32) { if self.small_tab(id).is_some() { sound::play(Sound::Up) } if !self.close_small(id, true) { self.close_tab(id) } }

    /// The icon saved from an earlier visit, so tabs don't flicker.
    pub fn known_icon(&self, tab: &Tab) {
        let host = tab.host();
        let data = if self.private { None } else { app::with(|a| a.store.borrow().icon(&host)) };
        *tab.icon.borrow_mut() = data.and_then(|d| plat::Icon::new(&d));
    }

    pub fn detach(&self, tab: &Tab) {
        let (view, dev) = (tab.view.take(), tab.dev.take());
        for v in [view, dev].into_iter().flatten() { v.close(&self.shell) }
        tab.noise.set(false);
        *tab.media.borrow_mut() = None;
        tab.reader.set(None);
        tab.video.set(false);
        tab.bare.set(false);
        tab.dots.take();
    }

    fn wake(&self, tab: &Rc<Tab>) {
        tab.asleep.set(false);
        let old = tab.view.borrow().clone();
        if let Some(v) = old {
            if tab.died.take() { v.reload() }
            return;
        }
        let at = ext::today(tab.url.borrow().clone());
        tab.url.replace(at.clone());
        let v = self.shell.view_for(&at, self.tor.get(), &profile::get(tab.profile.get()));
        *tab.view.borrow_mut() = Some(v.clone());
        #[cfg(target_os = "macos")]
        v.behind(&at);
        if tab.muted.get() { v.set_muted(true) }
        if tab.web() {
            tab.bare.set(true);
            let (me, id, v) = (self.me.clone(), tab.id, v.clone());
            plat::later(1.0, move || if let Some((w, t)) = me.upgrade().and_then(|w| w.tab(id).map(|t| (w, t))) {
                if t.bare.get() && t.view.borrow().as_ref().is_some_and(|x| x.same(&v)) {
                    *t.dots.borrow_mut() = Some(Rc::new(ui::Swirl::new(ui::SLOW, 0.0)));
                    w.place();
                    w.turn();
                }
            });
        }
        #[cfg(target_os = "macos")]
        if let Some(s) = tab.place.borrow().as_ref().map(|p| p.1["s"].clone()).filter(Value::is_array) { v.first(&pages::kept_js(&s)) }
        // The engine reports the new address while these run, so nothing may stay borrowed.
        let (saved, url) = (tab.saved.take(), tab.url.borrow().clone());
        app::when_ready(&url.clone(), move || match saved.filter(|_| !ext::is_page(&url)) {
            Some(s) => v.restore(s, &url),
            None => v.load(&url),
        });
    }

    /// An extension was started again. Its open pages belonged to the one before and hear nothing any more, so they load again.
    #[cfg(target_os = "macos")]
    pub fn renew(&self, id: &str) {
        let all: Vec<Rc<Tab>> = self.tabs.borrow().iter().filter(|t| !t.asleep.get() && ext::owner(&t.url.borrow()).is_some_and(|e| e.id == id)).cloned().collect();
        if all.is_empty() { return }
        for t in &all { self.detach(t); t.asleep.set(true) }
        if let Some(t) = self.split.get().and_then(|s| self.tab(s)).filter(|t| t.asleep.get()) { self.wake(&t) }
        self.select(self.active.get());
    }
    /// The engine stopped under every page here. Open ones load again now, the rest when you go to them.
    #[cfg(windows)]
    pub fn reopen(&self) {
        self.close_smalls(|_| true);
        let all = self.tabs.borrow().clone();
        for t in all { self.detach(&t); t.asleep.set(true) }
        if let Some(t) = self.split.get().and_then(|s| self.tab(s)) { self.wake(&t) }
        self.select(self.active.get());
    }

    /// The engine under a page is gone: the page crashed, or the system needed the memory. In sight it loads again, but not over and
    /// over. Out of sight it sleeps until you come back to it.
    pub fn on_died(&self, v: &View) {
        crate::crash::step(&"a page crashed");
        let Some(t) = self.tab_of(v) else { return v.reload() };
        if let Some((u, name)) = t.unnamed.take() && t.title.borrow().is_empty() && u == *t.url.borrow() { *t.title.borrow_mut() = name }
        self.unask(|a| a.tab == Some(t.id) && a.title == STUCK);
        if t.id != self.active.get() && Some(t.id) != self.split.get() && self.small_tab(t.id).is_none() {
            t.asleep.set(true);
            t.loading.set(false);
            match v.rest() { Some(s) => { *t.saved.borrow_mut() = Some(s); self.detach(&t) } None => t.died.set(true) }
            return self.shell.redraw();
        }
        let (n, last) = t.falls.get();
        let n = if now() - last < 90 { n + 1 } else { 1 };
        t.falls.set((n, now()));
        if n < 3 { return v.reload() }
        t.falls.set((0, 0));
        t.failed.set(true);
        t.broken.set(true);
        let url = t.url.borrow().clone();
        v.instead(&url, &pages::stopped(&url));
    }
    /// A page doesn't answer any more. Whether to wait is yours to say, and the question goes away when it answers after all.
    pub fn on_stuck(&self, v: &View) {
        crate::crash::step(&"a page is stuck");
        let Some(t) = self.tab_of(v).filter(|t| t.patient.get() <= now()) else { return };
        let id = t.id;
        if self.asks.borrow().iter().any(|a| a.tab == Some(id) && a.title == STUCK) { return }
        let me = self.me.clone();
        v.js("1", true, move |_| if let Some(w) = me.upgrade() { w.unask(|a| a.tab == Some(id) && a.title == STUCK) });
        self.ask(Ask { page: false, bar: None, title: STUCK.into(), sub: "Loading it again helps most of the time. What you typed there may be lost.".into(), tab: Some(id), skip: None, acts: vec![
            ("Load again", Box::new(move |w| { let v = w.tab(id).and_then(|t| t.view.borrow().clone()); if let Some(v) = v { v.cut_short() } })),
            ("Wait", Box::new(move |w| if let Some(t) = w.tab(id) { t.patient.set(now() + 45) })),
        ] });
    }

    /// Frees the page but remembers its history and scroll position.
    pub fn sleep_old(&self, minutes: i64) {
        let before = now() - minutes * 60;
        let all = self.tabs.borrow().clone();
        let rested = move |me: &Win, t: &Tab| !me.small.borrow().iter().any(|s| s.tab.from == t.id) && t.id != me.active.get() && Some(t.id) != me.split.get() && t.used.get() <= before && !t.loading.get() && !t.loud() && t.dev.borrow().is_none() && t.left.borrow().is_empty() && !t.view.borrow().as_ref().is_some_and(|v| v.sent());
        for tab in all {
            let Some(v) = tab.view.borrow().clone() else { continue };
            if tab.asleep.get() || !rested(self, &tab) || v.recording() { continue }
            let (me, id) = (self.me.clone(), tab.id);
            v.clone().js(pages::IDLE_JS, true, move |r| {
                let Some((me, tab)) = me.upgrade().and_then(|m| m.tab(id).map(|t| (m, t))) else { return };
                if let Ok(place @ (Value::Bool(true) | Value::Object(_))) = r && rested(&me, &tab) {
                    tab.asleep.set(true);
                    if let Some(s) = v.rest() {
                        *tab.saved.borrow_mut() = Some(s);
                        *tab.place.borrow_mut() = Some((v.url(), place)).filter(|p| p.1.is_object());
                        me.detach(&tab);
                    }
                    me.shell.redraw();
                }
            });
        }
    }

    /// A new tab comes to the front, and knows where you were.
    fn open_front(&self, id: u32) {
        let was = self.active.get();
        self.select(id);
        self.came.set((id, was));
    }
    pub fn select(&self, id: u32) {
        took!("select");
        let Some(tab) = self.tab(id) else { return };
        if id != self.active.get() { self.forget_past(1); self.end_trip(); self.end_field(); self.show_site(false); self.show_kit(false); self.beside_peek(None) }
        crate::plat::later(0.2, crate::listen::look);
        if id != self.active.get() { self.came.set((0, 0)) }
        let before = self.current().map(|t| t.id).filter(|o| *o != id && self.split.get().is_none());
        if let Some(old) = self.current() {
            // Whoever goes to another tab has left the journey.
            if old.id != id && *old.url.borrow() == JOURNEY { let (me, gone) = (self.me.clone(), old.id); crate::plat::later(0.0, move || if let Some(w) = me.upgrade() { w.close_tab(gone) }) }
            if old.id != id && *old.url.borrow() == WRAPPED { self.fill_screen(false) }
            old.used.set(now());
            crate::first::moved(self, &old, &tab);
            // The video you were watching comes along, and goes back when you do.
            if app::pref_on("pop") && old.id != id && self.split.get().is_none() {
                if old.video.get() && old.loud() { if let Some(v) = old.view.borrow().clone() { v.pop_out(Some(true)) } }
                if tab.video.get() { if let Some(v) = tab.view.borrow().clone() { v.pop_out(Some(false)) } }
            }
        }
        if self.split.get() == Some(id) {
            self.split.set(Some(self.active.get()).filter(|a| *a != id));
            self.right.set(!self.right.get());
        }
        // A tab of another space brings you there.
        if !tab.fav.get() && tab.space.get() != self.space.get() { if ui::beside() { self.split.set(None) } self.space.set(tab.space.get()) }
        self.touch_space(&tab);
        self.active.set(id);
        self.wake(&tab);
        self.regroup();
        if let Some(old) = before { self.comes.set(self.side_of(old, id)) }
        self.place();
        self.comes.set(0.0);
        self.find_bar(false);
        self.end_picks();
        self.shell.stop_typing();
        self.show_address();
        self.show_ask();
        crate::chat::moved(self);
        if self.private && *tab.url.borrow() == HOME { if let Some(v) = self.web() { v.run(&format!("globalThis.stopped?.({})", self.stopped.get()), false) } }
        if *tab.url.borrow() == HOME && !(self.beside() && self.side.hidden.get()) { self.shell.focus_address("", TYPE) } else if let Some(v) = self.web() { v.focus(); if *tab.url.borrow() == HOME { v.run("document.getElementById('q')?.focus()", false) } }
    }

    /// Which side the tab `to` is on, seen from `from`. 0: nothing moves, because one of them isn't there yet or you want less movement.
    fn side_of(&self, from: u32, to: u32) -> f64 {
        let there = |id: u32| self.tab(id).is_some_and(|t| !t.bare.get() && !t.asleep.get() && t.device.get().is_none() && t.view.borrow().is_some());
        if self.shell.calm() || self.shell.bare() || self.split.get().is_some() || !there(from) || !there(to) { return 0.0 }
        let order = self.order();
        let at = |id: u32| order.iter().position(|t| t.id == id);
        match (at(from), at(to)) { (Some(a), Some(b)) if a != b => if b > a { 1.0 } else { -1.0 }, _ => 0.0 }
    }
    pub fn close_tab(&self, id: u32) {
        took!("close_tab");
        if self.close_small(id, false) { return }
        let order = self.here();
        let Some(tab) = self.tab(id) else { return };
        let came = self.came.get();
        // Nobody waits for what happens in them any more.
        self.close_smalls(|t| t.from == id);
        self.remember(vec![tab.clone()], false);
        crate::first::closed(self, &tab);
        let was_split = self.split.get();
        if was_split == Some(id) { self.split.set(None) }
        if *tab.url.borrow() == JOURNEY { crate::plat::awake(false); self.fill_screen(false) }
        if *tab.url.borrow() == WRAPPED { self.fill_screen(false) }
        self.detach(&tab);
        // The last one takes the window with it, which has a sound of its own.
        if self.tabs.borrow().len() > 1 { sound::play(Sound::Up) }
        self.tabs.borrow_mut().retain(|t| t.id != id);
        let gone: Vec<Ask> = { let mut a = self.asks.borrow_mut(); let (g, k) = a.drain(..).partition(|x| x.tab == Some(id)); *a = k; g };
        drop(gone);
        self.media_changed();
        if self.tabs.borrow().is_empty() {
            return self.shell.close();
        }
        if self.active.get() == id {
            let all: Vec<_> = order.iter().map(|t| (t.id, if t.strayed.get() { 0 } else { t.from })).collect();
            match self.split.take().or_else(|| after(&all, id, if came.0 == id { came.1 } else { 0 })) {
                Some(n) => self.select(n),
                // Nothing is left in this space. Closing an empty new tab in it takes you to where you were before.
                None => { let old = self.tabs.borrow().iter().max_by_key(|t| t.used.get()).map(|t| t.id); match old.filter(|_| *tab.url.borrow() == HOME) { Some(o) => self.select(o), None => drop(self.new_tab(HOME, true)) } }
            }
        } else {
            self.regroup();
            self.place();
        }
    }

    /// You close a tab. A page that would lose what you typed is asked first. Closing it twice needs no answer.
    pub fn leave_tab(&self, id: u32) { self.leave_tab_then(id, |_| {}) }
    /// `then` runs when it closed without a question.
    fn leave_tab_then(&self, id: u32, then: impl Fn(&Rc<Win>) + Clone + 'static) {
        const ASK: &str = "Close this tab?";
        let Some(tab) = self.tab(id) else { return };
        let v = tab.view.borrow().clone().filter(|_| tab.web() && !tab.asleep.get());
        let asked = self.asks.borrow().iter().any(|a| a.tab == Some(id) && a.title == ASK);
        let Some(v) = v.filter(|_| !asked) else { self.close_tab(id); return then(&self.rc()) };
        let (me, open) = (self.me.clone(), Rc::new(Cell::new(true)));
        let answer = move |typed: bool| {
            let Some(w) = me.upgrade().filter(|w| open.replace(false) && w.tab(id).is_some()) else { return };
            if !typed { w.close_tab(id); return then(&w) }
            w.end_picks();
            w.select(id);
            w.asks.borrow_mut().insert(0, Ask { page: false, bar: None, title: ASK.into(), sub: "What you typed there may not be saved.".into(), acts: vec![("Close", Box::new(move |w| w.close_tab(id))), ("Keep", Box::new(|_| {}))], tab: Some(id), skip: None });
            w.show_ask();
        };
        let late = answer.clone();
        v.js(crate::pages::LEAVE_JS, true, move |r| answer(r == Ok(Value::Bool(true))));
        // A page that hangs doesn't answer, and closes all the same.
        plat::later(0.6, move || late(false));
    }

    // ── closed tabs ──

    fn shut<R>(&self, f: impl FnOnce(&mut Vec<Shut>) -> R) -> R { if self.private { f(&mut self.closed.borrow_mut()) } else { app::with(|a| f(&mut a.shut.borrow_mut())) } }
    /// Keeps websites that are about to close, so they can come back.
    pub fn remember(&self, tabs: Vec<Rc<Tab>>, window: bool) {
        let gone: Vec<Gone> = tabs.iter().filter(|t| t.web()).map(|t| Gone {
            url: t.url.borrow().clone(), title: t.name(), profile: t.profile.get(), pinned: t.pinned.get(), fav: t.fav.get(), space: t.space.get(), at: self.tabs.borrow().iter().position(|x| x.id == t.id).unwrap_or(usize::MAX),
            saved: t.saved.take().or_else(|| t.view.borrow().as_ref().and_then(|v| v.keep())),
        }).collect();
        if gone.is_empty() { return }
        self.shut(|l| { l.push(Shut { tabs: gone, window }); if l.len() > SHUT { l.remove(0); } });
    }
    /// The newest one, or the one at this place in the list.
    pub fn reopen_closed(&self, i: Option<usize>) {
        let Some(s) = self.shut(|l| match i { Some(i) => (i < l.len()).then(|| l.remove(i)), None => l.pop() }) else { return };
        let w = if s.window && !self.private { app::window(false) } else { sound::play(Sound::Down); self.rc() };
        let back: Vec<u32> = s.tabs.into_iter().map(|g| w.bring_back(g).id).collect();
        w.regroup();
        if let Some(id) = if s.window { back.first() } else { back.last() } { w.select(*id) }
    }
    fn bring_back(&self, g: Gone) -> Rc<Tab> {
        let t = self.restore(&g.url, &g.title, None);
        if !self.private { t.profile.set(profile::get(g.profile).id) }
        t.pinned.set(g.pinned);
        t.fav.set(g.fav);
        if !self.private && spaces::get(g.space).is_some() { t.space.set(g.space) }
        *t.saved.borrow_mut() = g.saved;
        let mut all = self.tabs.borrow_mut();
        all.retain(|x| x.id != t.id);
        let at = g.at.min(all.len());
        all.insert(at, t.clone());
        t
    }
    /// The newest first, as a menu shows them.
    fn shut_menu(&self) -> Vec<Item> {
        let short = |t: &str| { let s: String = t.chars().take(60).collect(); if s.len() < t.len() { format!("{}…", s.trim_end()) } else { s } };
        self.shut(|l| l.iter().enumerate().rev().take(12).map(|(i, s)| {
            let name = short(s.tabs.first().map_or("", |g| &g.title));
            Item::act(&if s.window && s.tabs.len() > 1 { format!("Window with {} tabs: {name}", s.tabs.len()) } else { name }, &format!("back:{i}"))
        }).collect())
    }

    pub fn close_all(&self) {
        self.drop_asks();
        self.close_smalls(|_| true);
        for t in self.tabs.take() { self.detach(&t) }
        if let Some(v) = self.chat.take() { v.close(&self.shell) }
        #[cfg(windows)]
        plat::web::no_spare(Some(self.shell.hwnd));
    }

    /// From top to bottom, one space after the other: the favorites, then in each space its pinned tabs, and each group together where its
    /// first tab is.
    pub fn order(&self) -> Vec<Rc<Tab>> {
        let tabs = self.tabs.borrow();
        let mut out: Vec<Rc<Tab>> = Vec::with_capacity(tabs.len());
        out.extend(tabs.iter().filter(|t| t.fav.get()).cloned());
        // The row at the top knows no spaces: all of them are one there.
        let one = !ui::beside();
        let all: Vec<u32> = if self.private || one { vec![0] } else { spaces::all().iter().map(|s| s.id).collect() };
        for s in &all {
            // One whose space is gone is in the first.
            let mine: Vec<&Rc<Tab>> = tabs.iter().filter(|t| !t.fav.get() && (one || t.space.get() == *s || *s == all[0] && !all.contains(&t.space.get()))).collect();
            let from = out.len();
            out.extend(mine.iter().filter(|t| t.pinned.get()).map(|t| (*t).clone()));
            for t in mine.iter().filter(|t| !t.pinned.get()) {
                if out[from..].iter().any(|o| o.id == t.id) { continue }
                match &*t.group.borrow() {
                    Some(g) => out.extend(mine.iter().filter(|x| !x.pinned.get() && x.group.borrow().as_ref() == Some(g)).map(|t| (*t).clone())),
                    None => out.push((*t).clone()),
                }
            }
        }
        out
    }

    pub fn step(&self, by: isize) {
        let o = self.here();
        if let Some(i) = o.iter().position(|t| t.id == self.active.get()) {
            self.select(o[(i as isize + by).rem_euclid(o.len() as isize) as usize].id);
        }
    }

    pub fn move_tab(&self, id: u32, before: Option<u32>) {
        // In the order you see them.
        let order = self.order();
        let mut tabs = self.tabs.borrow_mut();
        *tabs = order;
        let Some(i) = tabs.iter().position(|t| t.id == id) else { return };
        let t = tabs.remove(i);
        let at = before.and_then(|b| tabs.iter().position(|t| t.id == b)).unwrap_or(tabs.len());
        tabs.insert(at, t);
        drop(tabs);
        self.shell.redraw();
    }

    pub fn pin(&self, id: u32, on: bool) {
        let Some(t) = self.tab(id).filter(|t| t.pinned.get() != on) else { return };
        if t.fav.replace(false) { t.space.set(self.space.get()) }
        // After the other pinned ones, or first of the rest: right where it was.
        let next = self.order().iter().find(|x| !x.pinned.get() && x.id != id && (!ui::beside() || x.space.get() == t.space.get())).map(|x| x.id);
        t.pinned.set(on);
        sound::play(if on { Sound::Tick } else { Sound::Tock });
        plat::ext::changed(&t, What::Pinned);
        self.move_tab(id, next);
        self.regroup();
    }
    /// What the keyboard does. A pinned tab stays: you go to the tab beside the pinned ones instead.
    pub fn close_current(&self) {
        let id = self.active.get();
        if !self.current().is_some_and(|t| t.pinned.get()) { return self.leave_tab(id) }
        match self.here().into_iter().filter(|t| !t.pinned.get()).max_by_key(|t| t.used.get()) { Some(t) => self.select(t.id), None if ui::beside() => drop(self.new_tab(HOME, true)), None => self.shell.close() }
    }

    // ── groups ──

    /// Asks the page what it is about, and sorts again when it says something new.
    pub fn guess(&self, tab: &Tab) {
        let (me, id, Some(v)) = (self.me.clone(), tab.id, tab.view.borrow().clone().filter(|_| tab.web())) else { return };
        v.js(pages::ABOUT_JS, true, move |r| if let (Some((w, t)), Ok(Value::String(s))) = (me.upgrade().and_then(|w| w.tab(id).map(|t| (w, t))), r) {
            if t.about.replace(s.clone()) != s { w.regroup() }
        });
    }
    fn page_of(&self, t: &Tab) -> group::Page {
        let rests = t.rests.borrow().clone().filter(|r| r.0 == t.host());
        group::Page { before: rests.is_some(), id: t.id, host: t.host(), url: t.url.borrow().clone(), title: t.title.borrow().clone(), about: t.about.borrow().clone(), from: if t.strayed.get() { 0 } else { t.from }, was: t.group.borrow().clone(), fixed: t.fixed.borrow().clone().or(rests.and_then(|r| r.1)) }
    }

    pub fn drop_asks(&self) { let gone = self.asks.take(); drop(gone) }
    pub fn regroup(&self) {
        took!("regroup");
        let tabs: Vec<Rc<Tab>> = self.tabs.borrow().clone();
        let on = app::pref_on("groups");
        // What isn't a website, or is pinned, stands on its own.
        let (sorted, loose): (Vec<_>, Vec<_>) = tabs.iter().partition(|t| !t.pinned.get() && t.web());
        let pages: Vec<group::Page> = sorted.iter().map(|t| { let mut p = self.page_of(t); if !on { (p.host, p.url, p.title, p.about, p.from, p.was) = Default::default() } p }).collect();
        let taught = if self.private || !on { vec![] } else { app::with(|a| a.store.borrow().taught()).unwrap_or_default() };
        // Only when something changed: this is asked often.
        let homes: Vec<u32> = sorted.iter().map(|t| if ui::beside() { t.space.get() } else { 0 }).collect();
        let sign = { use std::hash::{Hash, Hasher}; let mut h = std::hash::DefaultHasher::new(); (&pages, &taught, &homes).hash(&mut h); h.finish() };
        let groups = if self.sorted.get() == sign { sorted.iter().map(|t| t.group.borrow().clone()).collect() } else {
            // Every space is sorted on its own.
            let mut all = vec![None; pages.len()];
            let mut left: Vec<u32> = homes.clone();
            left.sort_unstable();
            left.dedup();
            for s in left {
                let at: Vec<usize> = (0..pages.len()).filter(|i| homes[*i] == s).collect();
                let of: Vec<group::Page> = at.iter().map(|i| pages[*i].clone()).collect();
                for (i, g) in at.into_iter().zip(group::sort(&of, &taught)) { all[i] = g }
            }
            if self.private { group::forget() }
            all
        };
        for (t, g) in sorted.iter().copied().zip(groups).chain(loose.into_iter().map(|t| (t, None))) {
            *t.group.borrow_mut() = g;
        }
        crate::groups::colors(&sorted.iter().filter_map(|t| t.group.borrow().clone()).collect::<Vec<_>>(), self.private);
        let after: Vec<group::Page> = sorted.iter().zip(pages).map(|(t, mut p)| { if on { p.was = t.group.borrow().clone() } p }).collect();
        self.sorted.set({ use std::hash::{Hash, Hasher}; let mut h = std::hash::DefaultHasher::new(); (&after, &taught, &homes).hash(&mut h); h.finish() });
        self.shell.redraw();
        self.group_changed();
        self.tell_groups();
        app::save_soon();
        plat::ext::sync();
    }

    /// You move this tab, and only this one: whatever else is open stays where it is.
    pub fn keep_others(&self, id: u32) {
        for t in self.tabs.borrow().iter().filter(|t| t.id != id && t.web() && t.fixed.borrow().is_none()) { *t.rests.borrow_mut() = Some((t.host(), t.group.borrow().clone())) }
    }
    /// Moving a tab by hand: it stays there, and pages like it go there from now on. An empty name takes it out of its group.
    pub fn teach(&self, id: u32, name: &str) {
        let Some(tab) = self.tab(id) else { return };
        self.keep_others(id);
        *tab.fixed.borrow_mut() = Some(name.into());
        let p = self.page_of(&tab);
        if !self.private && !p.host.is_empty() { app::with(|a| a.store.borrow().teach(&group::Taught { words: group::words(&p), host: p.host, name: name.into() }).ok()); }
        self.regroup();
    }

    // ── layout ──

    /// Through Tor a website is as wide and as high as many others. The exact size of your window would tell it apart from them.
    /// Known before the page comes, so it never sees the real one.
    pub fn boxes(&self, v: &View, web: bool) {
        let Some(t) = self.tab_of(v) else { return };
        if t.boxed.replace(web) != web { self.place() }
    }
    /// Whether scripts run on the pages of this Tor window. What is open loads again, so it counts for everything at once.
    pub fn set_bare(&self, on: bool) {
        if !self.tor.get() || self.bare_pages.replace(on) == on { return }
        let open: Vec<(View, String)> = self.tabs.borrow().iter().filter(|t| t.web()).filter_map(|t| Some((t.view.borrow().clone()?, t.url.borrow().clone()))).collect();
        for (v, url) in open { v.load(&url) }
    }

    /// Nothing but the page: the introduction has the whole window to itself, and so has the film of a new year.
    pub fn look_alone(&self) -> bool { !self.shell.typing() && self.current().is_some_and(|t| { let u = t.url.borrow(); *u == NEWYEAR || *u == WELCOME && self.tabs.borrow().len() == 1 }) }
    /// Puts every page where it belongs. Coordinates start at the top left, beside the sidebar.
    pub fn place(&self) {
        took!("place");
        self.side_settle();
        const GAP: f64 = ui::FRAME;
        self.shell.stand();
        let (w, full) = self.shell.stage();
        // A page that fills the screen has nothing around it.
        let (edge, round) = if self.shell.bare() || self.look_alone() { (0.0, 0.0) } else { (GAP, ui::ROUND) };
        let active = self.current();
        let split = self.split.get().and_then(|id| self.tab(id));
        if let Some(t) = &split { self.wake(t) }
        let dev = active.as_ref().and_then(|t| t.dev.borrow().clone());
        let bottom = app::pref("dock") != "right";
        // Under a row of tabs, or under the buttons of the window, there is air already.
        let top = if self.shell.high() > 0.5 || !self.beside() { 0.0 } else { edge };
        let mut area = r(edge, top, w - 2.0 * edge, full - top - edge);
        // The chat stands at the right edge, over the whole height, and everything else moves up. A page that is a world of its own has nothing beside it.
        let chat = self.chat.borrow().clone();
        let alone = self.shell.bare() || active.as_ref().is_some_and(|t| [JOURNEY, WRAPPED, WELCOME, NEWYEAR].contains(&&**t.url.borrow()));
        let talk = chat.as_ref().filter(|_| !alone).map(|_| {
            let n = app::pref("chat_width").parse::<f64>().unwrap_or(384.0).clamp(CHAT.0, CHAT.1.min((area.w * 0.56).round()).max(CHAT.0)).round();
            area.w -= n + GAP;
            r(area.x + area.w + GAP, top, n, area.h)
        });
        self.talks.set(talk.map_or(0.0, |t| t.w + GAP));
        let mut tools = None;
        if dev.is_some() {
            let n = app::pref(if bottom { "dock_size" } else { "dock_width" }).parse::<f64>().unwrap_or(400.0).round();
            if bottom {
                let n = n.clamp(160.0, (area.h - 120.0).max(160.0));
                area.h -= n + GAP;
                tools = Some(r(area.x, area.y + area.h + GAP, area.w, n));
            } else {
                let n = n.clamp(320.0, (area.w - 280.0).max(320.0));
                area.w -= n + GAP;
                tools = Some(r(area.x + area.w + GAP, top, n, area.h));
            }
        }
        let left = ((area.w - GAP) * self.ratio.get()).round();
        let half = |right: bool| if right { r(area.x + left + GAP, top, area.w - GAP - left, area.h) } else { r(area.x, top, left, area.h) };
        let all = self.tabs.borrow().clone();
        let (mut cards, mut gone, mut shown) = (vec![], vec![], vec![]);
        for t in &all {
            let on = t.id == self.active.get();
            let at = if on { Some(if split.is_some() { half(self.right.get()) } else { area }) } else if split.as_ref().is_some_and(|x| x.id == t.id) { Some(half(!self.right.get())) } else { None };
            let at = at.map(|a| match t.device.get() {
                None if t.boxed.get() && !self.shell.bare() => { let (bw, bh) = (even(a.w), even(a.h)); r((a.x + (a.w - bw) / 2.0).round(), a.y, bw, bh) }
                Some((dw, dh)) => { let (dw, dh) = (dw.min(a.w), dh.min(a.h)); r((a.x + (a.w - dw) / 2.0).round(), (a.y + (a.h - dh) / 2.0).round(), dw, dh) }
                None => a,
            });
            if let Some(a) = at { cards.push((a, on && split.is_some())) }
            t.at.set(at.unwrap_or_default());
            // Until its page arrives there is nothing in the view, so it stays out of the way instead of flashing white.
            let at = at.filter(|_| !t.bare.get());
            if let Some(v) = t.view.borrow().clone() { if let Some(a) = at { shown.push(a); if on && self.comes.get() != 0.0 { v.aside(self.comes.get()) } v.place(&self.shell, Some((a, round))) } else { gone.push(v) } }
            if let Some(d) = t.dev.borrow().clone() { d.place(&self.shell, tools.filter(|_| on).map(|t| (t, round))) }
        }
        if let Some(c) = &chat { if let Some(t) = talk { if self.coming.take() && !self.shell.calm() { c.aside((t.w + GAP) / ui::ASIDE) } } c.place(&self.shell, talk.map(|t| (t, round))) }
        // The new page is there before the old one goes, so there is never a hole between them.
        for v in gone {
            if v.spot().is_some_and(|a| shown.contains(&a)) { v.covered(); continue }
            v.place(&self.shell, None);
        }
        cards.extend(tools.into_iter().chain(talk).map(|t| (t, false)));
        // What lies behind the pages takes longer to draw than anything else in here, and mostly nothing of it changed.
        let cards = if self.shell.bare() || self.look_alone() { vec![] } else { cards };
        let dots: Vec<u32> = self.waiting().iter().map(|t| t.id).collect();
        let same = *self.cards.borrow() == cards && *self.dotted.borrow() == dots;
        *self.cards.borrow_mut() = cards;
        *self.dotted.borrow_mut() = dots;
        self.shell.grip(Grip::Split, split.is_some().then(|| r(area.x + left - 1.0, top, GAP + 2.0, area.h)));
        self.shell.grip(Grip::Dev, tools.map(|t| if bottom { r(t.x, t.y - GAP - 1.0, t.w, GAP + 2.0) } else { r(t.x - GAP - 1.0, top, GAP + 2.0, t.h) }));
        self.shell.grip(Grip::Side, (self.beside() && self.shell.side() > 1.0).then(|| r(0.0, 0.0, GAP, full)));
        self.shell.grip(Grip::Chat, talk.map(|t| r(t.x - GAP - 1.0, top, GAP + 2.0, t.h)));
        if !same { self.shell.redraw_stage() }
        self.shell.redraw();
    }
    pub fn paint_stage(&self, p: &dyn ui::Paint, w: f64, h: f64) {
        ui::bed(p, w, h, &self.backdrop(), &self.cards.borrow());
        for t in self.waiting() {
            let (at, dots) = (t.at.get(), t.dots.borrow().clone());
            let says = self.via_tor(&t).then(|| tor_says(false)).flatten();
            if let Some(d) = dots { ui::slow(p, &d, at, says, self.shell.calm()) }
        }
    }
    /// Tabs on screen that show the dots because their page takes long.
    pub fn waiting(&self) -> Vec<Rc<Tab>> { self.tabs.borrow().iter().filter(|t| t.dots.borrow().is_some() && t.at.get().w > 0.0).cloned().collect() }
    /// The page is here, or won't come: the view shows again.
    fn arrived(&self, t: &Tab) {
        t.dots.take();
        if !t.bare.replace(false) { return }
        self.place();
        if t.id == self.active.get() && !self.shell.typing() { if let Some(v) = self.web() { v.focus() } }
    }
    /// 1 while ads and trackers are blocked on this site.
    fn shielded(&self) -> f64 { self.current().map_or(1.0, |t| !app::site_open(&t.host(), self.private) as u8 as f64) }
    /// Keeps the dots and the switch moving for as long as they have somewhere to go.
    pub fn turn(&self) {
        if self.turning.get() { return }
        let slow = self.waiting();
        for t in &slow { self.shell.redraw_stage_in(ui::slow_box(t.at.get())) }
        if self.vpn.get() { self.show(Float::Vpn) }
        let (to, at) = (self.shielded(), self.knob.get());
        let slides = self.site.get() && to != at;
        if slides {
            let next = at + (to - at) * 0.3;
            self.knob.set(if self.shell.calm() || (next - to).abs() < 0.02 { to } else { next });
            self.show(Float::Site);
        }
        let (to, at) = (self.aims(), self.knobs.get());
        let kit = self.kit.get() && to != at;
        if kit {
            self.knobs.set(std::array::from_fn(|i| { let next = at[i] + (to[i] - at[i]) * 0.3; if self.shell.calm() || (next - to[i]).abs() < 0.02 { to[i] } else { next } }));
            self.show(Float::Kit);
        }
        if (slow.is_empty() && !self.vpn.get() && !slides && !kit) || self.shell.calm() { return }
        self.turning.set(true);
        let me = self.me.clone();
        plat::frame(1.0 / 60.0, move || if let Some(w) = me.upgrade() { w.turning.set(false); w.turn() });
    }

    /// Something you drag along a line clicks as it goes, like the wheel of a good tool. `at`: how far it is, in points.
    fn ratchet(&self, at: f64) { let n = notch(at); if self.notch.replace(n) != n { sound::hit(0.45) } }

    /// A divider was dragged to this point beside the sidebar.
    pub fn dragged_grip(&self, g: Grip, x: f64, y: f64) {
        const GAP: f64 = ui::FRAME;
        let (whole, h) = self.shell.stage();
        // What the chat doesn't take.
        let w = whole - self.talks.get();
        match g {
            Grip::Split => {
                let wide = self.cards.borrow().iter().map(|c| c.0).filter(|c| c.y <= GAP).fold(0.0_f64, |a, c| a.max(c.x + c.w)) - self.talks.get();
                let wide = if self.current().is_some_and(|t| t.dev.borrow().is_some()) && app::pref("dock") == "right" { wide - app::pref("dock_width").parse::<f64>().unwrap_or(0.0) - GAP } else { wide };
                let at = ((x - GAP * 1.5) / (wide - GAP * 2.0)).clamp(0.2, 0.8);
                // The middle pulls a little, and you notice when you are there.
                let at = if ((at - 0.5) * wide).abs() < 12.0 { 0.5 } else { at };
                let was = self.ratio.replace(at);
                if was != at && [0.2, 0.5, 0.8].contains(&at) { sound::snap(); self.notch.set(notch(at * wide)) } else { self.ratchet(at * wide) }
            }
            Grip::Dev => {
                let (k, n) = if app::pref("dock") != "right" { ("dock_size", h - y - GAP * 1.5) } else { ("dock_width", w - x - GAP * 1.5) };
                app::with(|a| a.store.borrow().set(k, &format!("{:.0}", n.max(160.0))).ok());
                self.ratchet(n.max(160.0));
            }
            Grip::Side => {
                let n = (self.shell.side() + x - GAP / 2.0).clamp(ui::WIDE.0, ui::WIDE.2);
                // The usual width pulls a little.
                let n = if (n - ui::WIDE.1).abs() < 6.0 { ui::WIDE.1 } else { n };
                self.shell.set_wide(n);
                app::with(|a| a.store.borrow().set("side_width", &format!("{n:.0}")).ok());
                self.ratchet(n);
            }
            Grip::Chat => {
                let n = (whole - x - GAP * 1.5).clamp(CHAT.0, CHAT.1);
                app::with(|a| a.store.borrow().set("chat_width", &format!("{n:.0}")).ok());
                self.ratchet(n);
            }
        }
        self.place();
    }

    /// Opens the chat beside your tabs, or closes it. `about`: "site" when a website doesn't work, so it begins with that.
    pub fn show_chat(&self, on: bool, about: &str) {
        let open = self.chat.borrow().clone();
        if on {
            if self.locked.get() { return }
            // Without the owner's key nothing could be locked, so then it is the page with the mail address.
            if !crate::chat::offered() { drop(app::normal().new_tab("https://aphelionbrowser.com/support", true)); return }
            if let Some(v) = open { v.focus(); return v.run(&format!("globalThis.begin?.({})", Value::from(about)), false) }
            let v = self.shell.view(false, &profile::Profile::everyday());
            v.dark();
            *self.chat.borrow_mut() = Some(v.clone());
            v.load(&format!("aphelion://chat#{about}"));
            self.coming.set(true);
            sound::play(Sound::Down);
            self.place();
            v.focus();
        } else if let Some(v) = open {
            self.chat.take();
            v.close(&self.shell);
            sound::play(Sound::Up);
            self.place();
            if let Some(v) = self.web() { v.focus() }
        }
    }
    /// What is in it leaves first, and then says that it is gone.
    fn leave_chat(&self) {
        let Some(v) = self.chat.borrow().clone() else { return };
        v.run("globalThis.bye?.()", false);
        let me = self.me.clone();
        plat::later(0.5, move || if let Some(w) = me.upgrade().filter(|w| w.chat.borrow().as_ref().is_some_and(|x| x.same(&v))) { w.show_chat(false, "") });
    }
    pub fn is_chat(&self, v: &View) -> bool { self.chat.borrow().as_ref().is_some_and(|x| x.same(v)) }

    pub fn toggle_split(&self) {
        if self.split.take().is_none() {
            let o = self.here();
            let i = o.iter().position(|t| t.id == self.active.get()).unwrap_or(0);
            let other = o.get(i + 1).or(i.checked_sub(1).and_then(|i| o.get(i))).map(|t| t.id);
            let other = other.unwrap_or_else(|| self.new_tab(HOME, false).id);
            self.split.set(Some(other));
            self.right.set(false);
            self.ratio.set(0.5);
        }
        sound::play(if self.split.get().is_some() { Sound::Down } else { Sound::Up });
        self.place();
    }

    pub fn split_with(&self, id: u32, on_left: bool) {
        let cur = self.active.get();
        let other = if id == cur { self.here().into_iter().map(|t| t.id).find(|t| *t != id) } else { Some(cur) };
        let Some(other) = other else { return };
        let (a, b) = if on_left { (id, other) } else { (other, id) };
        self.split.set(None);
        self.ratio.set(0.5);
        self.select(a);
        self.split.set(Some(b));
        self.right.set(false);
        self.place();
    }

    /// Clicking the other half of a split makes it the active one.
    pub fn page_clicked(&self, v: &View) {
        if let Some(t) = self.tab_of(v).filter(|t| Some(t.id) == self.split.get()) { self.select(t.id) }
        self.page_has_keys()
    }
    /// What you type goes to the page now, and what was open over it closes.
    pub fn page_has_keys(&self) {
        // The page itself says when you leave a field.
        self.close_panels(Some(Float::Fill));
        if let Some((f, ..)) = self.focus.take() { self.show(f) }
    }

    // ── the bar ──

    pub fn backdrop(&self) -> ui::Backdrop {
        let tint = self.current().and_then(|t| t.tint.get()).filter(|_| app::pref_on("tint"));
        ui::Backdrop { private: self.private, accent: app::accent(), tint }
    }

    /// Profiles that show: the ones in use here, except Everyday.
    fn marks(&self) -> Vec<profile::Profile> {
        if self.tabs.borrow().iter().all(|t| t.profile.get() == 0) { return vec![] }
        profile::all().into_iter().filter(|p| p.id != 0).collect()
    }

    pub fn look(&self) -> ui::BarLook {
        took!("look");
        let t = self.current();
        let url = t.as_ref().map(|t| t.url.borrow().clone()).unwrap_or_default();
        let web = url.starts_with("http");
        let v = self.web();
        let marks = self.marks();
        let tabs: Vec<ui::TabLook> = self.order().iter().map(|t| ui::TabLook {
            id: t.id, profile: marks.iter().find(|m| m.id == t.profile.get()).map(|m| ui::accent(&m.color)), name: if t.icon.borrow().is_some() { crate::store::short_title(&t.name(), &t.host()) } else { t.name() }, group: t.group.borrow().clone(), icon: t.icon.borrow().clone(),
            home: t.url.borrow().starts_with("aphelion:"), sign: ui::own_sign(&t.url.borrow()), asleep: t.asleep.get(), loud: t.loud(), muted: t.muted.get(), pinned: t.pinned.get(), fav: t.fav.get(), space: t.space.get(),
        }).collect();
        let mut groups: Vec<ui::GroupLook> = vec![];
        for g in self.tabs.borrow().iter().filter_map(|t| t.group.borrow().clone()) { if !groups.iter().any(|q| q.key == g) { groups.push(crate::groups::look(&g, self.private)) } }
        if let Some(k) = self.group_open() { if let Some(g) = groups.iter_mut().find(|g| g.key == k) { g.open = true } }
        let host = host_of(&url);
        let (starred, open_shield) = (!self.private && app::with(|a| a.store.borrow().is_bookmarked(&url)), app::site_open(&host, self.private) && !net::signs_in(&host));
        // A tab in a Tor profile only speaks up while it can't load anything yet.
        let tor = if self.tor.get() { tor_says(true) } else { t.as_ref().filter(|t| t.web() && self.via_tor(t)).and_then(|_| tor_says(false)) };
        let vpn = if net::vpn::offered() && !self.private { match net::vpn::link() { Link::On => Some(true), Link::Connecting => Some(false), _ => None } } else { None };
        let (start, caption, zoomed) = self.shell.frame();
        let ((isle, near), beside) = (self.motion.island(), self.beside());
        let all: Vec<ui::SpaceLook> = if self.private { vec![] } else { spaces::all().into_iter().map(|s| ui::SpaceLook { id: s.id, mark: s.profile.map(profile::get).filter(|p| p.id != 0).map(|p| ui::accent(&p.color)), name: s.name, icon: s.icon }).collect() };
        // A tab in your hand near the top could become the first favorite.
        let grabbing = beside && !self.private && self.motion.drag.get().is_some_and(|h| h.y < 142.0 && self.tab(h.id).is_some_and(|t| t.web()));
        ui::BarLook {
            beside, alone: self.look_alone(), spaces: all, space: self.space.get(), folded: self.folded.borrow().clone(), titled: self.titled.get(), grabbing, tabs, active: self.active.get(), groups, unlined: !app::pref_on("group_lines"), half: self.split.get(), back_drop: self.backdrop(), private: self.private, accent: app::accent(), start, caption, zoomed,
            back: v.as_ref().is_some_and(|v| v.can_back()), forward: v.as_ref().is_some_and(|v| v.can_forward()), loading: t.as_ref().is_some_and(|t| t.loading.get()), progress: t.as_ref().map_or(0.0, |t| t.progress.get()), light: app::pref_on("light"), gold: app::pref_on("gold") && crate::chat::thanked(),
            web, empty: url.is_empty() || url == HOME, insecure: url.starts_with("http:") && !net::is_onion(&host) && !matches!(host.as_str(), "localhost" | "127.0.0.1"), starred, open_shield,
            login: web && !self.private && !vault::offers(&url).is_empty(),
            reader: t.as_ref().and_then(|t| t.reader.get()), video: web && t.as_ref().is_some_and(|t| t.video.get()),
            words: self.reload_words().map_or_else(|| self.words(), String::from), held: self.site.get(), isle, near,
            typing: self.shell.typing(), listing: self.listing.get(), tor, vpn,
            music: app::now_playing(self.private).map(|(_, t)| t.loud() && !t.muted.get()), marks: self.mark_looks(), marks_open: app::pref_on("marks_open"), buttons: ui::tools::Buttons::read(&app::pref("buttons")), download: app::download_look(self.private), kit: t.as_ref().is_some_and(|t| t.tuned.on()), talk: crate::chat::mark(self), update: crate::update::ready().is_some(),
        }
    }

    /// Draws the bar, and says what it showed.
    pub fn paint(&self, p: &dyn ui::Paint, width: f64, height: f64) -> ui::BarLook {
        let look = self.look();
        self.motion.still.set(self.shell.calm());
        let hits = ui::bar(p, &look, width, height, self.over.borrow().as_ref(), &self.motion);
        *self.hits.borrow_mut() = hits;
        // The area around the page takes the same faint tint.
        if self.back.replace(Some(look.back_drop)) != Some(look.back_drop) { self.shell.redraw_stage() }
        // The dot of an answer breathes. That needs far fewer pictures than something that moves.
        if self.motion.news.get().is_some_and(|t| t.elapsed().as_secs_f64() < ui::NEWS) && !self.shell.calm() && !self.glowing.replace(true) {
            let me = self.me.clone();
            plat::later(1.0 / 24.0, move || if let Some(w) = me.upgrade() { w.glowing.set(false); let at = w.hits.borrow().iter().find(|h| h.1 == Hit::Talk).map(|h| h.0); if let Some(at) = at { w.shell.redraw_in(at) } });
        }
        self.go_on();
        look
    }
    /// The next picture of the line of light, when it is all that moves.
    #[cfg(windows)]
    pub fn shine(&self) -> Option<ui::Light> { let l = self.motion.shine()?; self.go_on(); Some(l) }
    /// Something still moves: the next picture comes in time with the screen.
    fn go_on(&self) {
        if self.motion.met.take() { let me = self.me.clone(); plat::later(0.0, move || if let Some(w) = me.upgrade() { w.page_there() }) }
        if self.motion.moving.get() && !self.ticking.replace(true) {
            let me = self.me.clone();
            plat::frame(0.008, move || if let Some(w) = me.upgrade() { w.ticking.set(false); match w.motion.lamp.get().or_else(|| w.motion.isle.get().filter(|_| cfg!(windows))) { Some(at) => w.shell.redraw_in(at), None => w.shell.redraw() } });
        }
    }
    /// The line of light around the address closed. You hear and feel that, if you are there: a page that loads itself again and again
    /// while you are away, or behind another app, has nothing to say.
    fn page_there(&self) {
        if plat::idle() > 45.0 || plat::front_win().is_none_or(|w| !std::ptr::eq(&*w, self)) { return }
        sound::done(Sound::Meet);
    }
    pub fn hit(&self, x: f64, y: f64) -> Option<Hit> {
        self.hits.borrow().iter().rev().find(|(r, _)| r.has(x, y)).map(|(_, h)| h.clone())
    }
    pub fn hover(&self, at: Option<(f64, f64)>) {
        let h = at.and_then(|(x, y)| self.hit(x, y));
        // Done closing tabs: the rest may spread out again.
        if at.is_none_or(|(_, y)| y > ROW1) && self.motion.top.hold.take().is_some() { self.shell.redraw() }
        if *self.over.borrow() != h {
            self.shell.tip(h.as_ref().and_then(|h| self.tip(h)));
            self.card_over(h.as_ref());
            if self.over.borrow().is_none() { sound::soon() }
            *self.over.borrow_mut() = h;
            self.shell.redraw();
        }
    }
    fn tip(&self, h: &Hit) -> Option<String> {
        let t = self.current();
        Some(match h {
            // The card says it.
            Hit::Tab(_) | Hit::Close(_) => return None,
            Hit::Extra(k) => ui::tools::Extra::of(k)?.name.into(),
            Hit::Mark(w) => return self.mark_tip(w), Hit::Marks => "More bookmarks".into(),
            Hit::Sound(id) => if self.tab(*id)?.muted.get() { "Unmute tab" } else { "Mute tab" }.into(),
            Hit::New => "New tab".into(), Hit::Tabs => "All tabs".into(), Hit::Group(g) => crate::groups::look(g, self.private).name, Hit::Talk => if crate::chat::mark(self) == Some(true) { "Aphelion answered you" } else { "Talk to Aphelion" }.into(),
            Hit::Clear => "Close these tabs".into(), Hit::Side => if self.side.hidden.get() { "Keep the sidebar open" } else { "Hide the sidebar" }.into(), Hit::AddSpace => "New space".into(), Hit::Space(id) => spaces::get(*id)?.name, Hit::Reader => if t?.reader.get() == Some(true) { "Close reader" } else { "Open in reader" }.into(), Hit::Pop => "Pop out video".into(), Hit::Back => "Back".into(), Hit::Forward => "Forward".into(),
            Hit::Reload => if t?.loading.get() { "Stop" } else { "Reload" }.into(), Hit::Star => "Bookmark".into(), Hit::Split => "Split view".into(), Hit::Shield => "About this site".into(), Hit::Vpn => "VPN".into(), Hit::Kit => "Extensions".into(),
            Hit::Login => "Fill in saved password".into(), Hit::Music => "Music player".into(), Hit::Downloads => "Downloads".into(), Hit::Menu => if crate::update::ready().is_some() { "Menu (update ready)" } else { "Menu" }.into(),
            _ => return None,
        })
    }

    /// True when the press landed on empty bar, which moves the window.
    pub fn press(&self, x: f64, y: f64) -> bool {
        self.drag.set(None);
        let h = self.hit(x, y);
        self.card_away();
        *self.motion.down.borrow_mut() = h.clone();
        self.shell.redraw();
        self.close_panels(match h { Some(Hit::Music) => Some(Float::Player), Some(Hit::Downloads) => Some(Float::Shelf), Some(Hit::Shield) => Some(Float::Site), Some(Hit::Vpn) => Some(Float::Vpn), Some(Hit::Kit) => Some(Float::Kit), Some(Hit::Title) => Some(Float::Space), Some(Hit::Group(_)) if !self.beside() => Some(Float::Group), _ => None });
        match h {
            Some(Hit::Tab(id)) => {
                // What part of it is before the mouse. As a tile it is another size than as a row.
                let grab = self.motion.places.borrow().iter().find(|q| q.0 == ui::Slot::Tab(id)).map_or((0.5, 0.5), |q| (((x - q.1.x) / q.1.w).clamp(0.0, 1.0), ((y - q.1.y) / q.1.h).clamp(0.0, 1.0)));
                self.drag.set(Some(Drag { id, from: (x, y), grab, moved: false, page: false }));
                self.select(id);
            }
            // Its whole group comes along.
            Some(Hit::Group(g)) => {
                let slot = ui::Slot::Group(if self.beside() { self.space.get() } else { 0 }, g);
                let grab = self.motion.places.borrow().iter().find(|q| q.0 == slot).map_or(0.0, |q| self.along(x, y) - self.along(q.1.x, q.1.y));
                self.drag.set(Some(Drag { id: 0, from: (x, y), grab: (grab, grab), moved: false, page: false }));
            }
            Some(Hit::Mark(_)) => {
                let part = self.hits.borrow().iter().rev().find(|q| q.0.has(x, y)).map_or(0.5, |q| if self.beside() { (y - q.0.y) / q.0.h } else { (x - q.0.x) / q.0.w });
                self.drag.set(Some(Drag { id: 0, from: (x, y), grab: (part, part), moved: false, page: false }));
            }
            // The page itself can be taken from the address, by the shield or the star.
            Some(Hit::Shield | Hit::Star) if self.has_marks() => self.drag.set(Some(Drag { id: self.active.get(), from: (x, y), grab: (0.5, 0.5), moved: false, page: true })),
            Some(Hit::Address) => self.focus_address(),
            None => return true,
            _ => {}
        }
        false
    }

    pub fn pull(&self, x: f64, y: f64) {
        let Some(d) = self.drag.get() else { return self.hover(Some((x, y))) };
        let group = self.motion.down.borrow().as_ref().and_then(|h| if let Hit::Group(g) = h { Some(g.clone()) } else { None });
        if let Some(g) = group {
            let at = self.along(x, y);
            if !d.moved && (at - self.along(d.from.0, d.from.1)).abs() < 6.0 { return }
            if !d.moved { sound::hit(0.5) }
            self.drag.set(Some(Drag { moved: true, ..d }));
            self.show_group(None, false);
            self.roll_along(y);
            *self.motion.group.borrow_mut() = Some((g.clone(), at - d.grab.1));
            self.shell.redraw();
            return self.carry_group(&g, at - d.grab.1);
        }
        let mark = if let Some(Hit::Mark(w)) = &*self.motion.down.borrow() { Some(w.clone()) } else { None };
        if mark.is_some() || d.page {
            if !d.moved && (x - d.from.0).hypot(y - d.from.1) < 6.0 { return }
            if !d.moved { sound::hit(0.5) }
            self.drag.set(Some(Drag { moved: true, ..d }));
            if mark.is_some() { self.lift_mark(mark, x, y, d.grab.0) } else { self.carry_page(d.id, x, y) }
            return self.shell.redraw();
        }
        // In the row it goes along only, and up and down is nothing yet.
        let far = if self.beside() { (x - d.from.0).hypot(y - d.from.1) } else if y < ui::BAR { (x - d.from.0).abs() } else { 9.0 };
        if !d.moved && far < 6.0 { return }
        // Off the bar, into your hand.
        if !d.moved { sound::hit(0.5) }
        self.drag.set(Some(Drag { moved: true, ..d }));
        let to = self.drops(d.id, x, y);
        let down = to != crate::hand::Drop::Row;
        // From here on, letting go does something else. Back up it is a tab in the row again.
        if to != self.held.get().map_or(crate::hand::Drop::Row, |h| h.3) { sound::snap() }
        self.hold(Some((d.id, x, y, to)));
        self.shell.carrying(down);
        self.lift_mark(None, x, y, 0.5);
        self.motion.drag.set((!down).then_some(ui::Hand { id: d.id, x, y, fx: d.grab.0, fy: d.grab.1 }));
        self.shell.redraw();
        if down { return }
        self.roll_along(y);
        self.carry_tab(d.id, (x, y), d.grab);
    }

    pub fn release(&self, x: f64, y: f64) {
        // Where it lands is known once the bar has been drawn with it right there.
        let aim = if self.motion.marks.hand.borrow().is_some() { self.shell.draw_now(); self.motion.marks.hand.take(); self.motion.marks.aim.take() } else { None };
        self.motion.landing.set(self.motion.drag.take().map(|d| d.id));
        let held = self.motion.down.take();
        self.motion.group.take();
        self.shell.redraw();
        self.hold(None);
        if let Some(Drag { id, moved: true, grab, page, .. }) = self.drag.take() {
            self.shell.carrying(false);
            self.shell.redraw();
            if let Some(Hit::Mark(w)) = &held { return self.drop_mark(w, aim) }
            self.marks_aim.replace(aim);
            if page { return if self.mark_zone(x, y) { self.mark_page(id) } }
            let to = if id == 0 { crate::hand::Drop::Row } else { self.drops(id, x, y) };
            if to != crate::hand::Drop::Row { return self.drop_tab(id, x, y, grab, to) }
            sound::play(Sound::Tock);
            // Where you let go of it is where pages like it belong. A group has no such place.
            if let Some(g) = self.tab(id).and_then(|t| t.fixed.borrow().clone()).filter(|g| !g.is_empty()) { self.teach(id, &g) }
            return app::save_soon();
        }
        let v = self.web();
        // Moving away before letting go calls it off.
        let Some(h) = self.hit(x, y).filter(|h| held.as_ref() == Some(h)) else { return };
        if !matches!(h, Hit::Star | Hit::Reload) { self.motion.nudge(&h) }
        crate::crash::step(h.word());
        match h {
            Hit::Close(id) => { self.motion.top.hold.set(Some(self.motion.top.width.get())); self.leave_tab(id) }
            Hit::Tabs => if self.listing.get() { self.end_typing() } else { self.list_tabs("") },
            Hit::Side => self.toggle_side(),
            Hit::Clear => self.clear(),
            Hit::Title => self.show_space(!self.titled.get(), false),
            Hit::Space(id) => self.go_space(id),
            Hit::AddSpace => self.new_space(),
            Hit::Reader => self.read(),
            Hit::Pop => self.pop_video(self.active.get()),
            Hit::Sound(id) => self.mute(id),
            Hit::New => drop(self.new_tab(HOME, true)),
            Hit::Group(g) if self.beside() => self.fold_group(&g),
            Hit::Group(g) => { let open = self.group_open().as_ref() == Some(&g); self.show_group((!open).then_some(&g), false) }
            Hit::Back => self.travel(true),
            Hit::Forward => self.travel(false),
            Hit::Reload => if let Some(v) = v { if self.current().is_some_and(|t| t.loading.get()) { v.stop() } else { v.reload() } },
            Hit::Star => app::bookmark(self),
            Hit::Split => self.toggle_split(),
            // Without a site report there is nothing to show, so the shield is a plain switch.
            Hit::Shield => if plat::PROFILES { self.show_site(!self.site.get()) } else { app::toggle_shield(self) },
            Hit::Vpn => self.show_vpn(!self.vpn.get()),
            Hit::Kit => self.show_kit(!self.kit.get()),
            Hit::Extra("home") if plat::with_command() => drop(self.new_tab(HOME, true)),
            Hit::Extra("home") => { self.end_typing(); self.go(HOME) }
            Hit::Extra(k) => if let Some(e) = ui::tools::Extra::of(k) { app::command(e.run, Some(self.rc())) },
            Hit::Talk => if self.chat.borrow().is_some() { self.leave_chat() } else { self.show_chat(true, "") },
            Hit::Login => self.logins(),
            Hit::Music => { self.show_player(!self.player.get()) }
            Hit::Downloads => { self.peek.set(0); self.show_shelf(!self.shelf.get()); if self.shelf.get() { self.shell.take_keys() } }
            Hit::Menu if !self.beside() => self.shell.menu(&self.main_menu(), Some((self.shell.whole().0 - 12.0, ui::BAR - 4.0))),
            Hit::Menu => {
                // On its own line, so that the list is free again: the bar is drawn while the menu is open, and writes it anew.
                let at = self.hits.borrow().iter().find(|q| q.1 == Hit::Menu).map(|q| (q.0.x, q.0.y - 4.0));
                self.shell.menu_up(&self.main_menu(), at)
            }
            Hit::Mark(w) => self.open_mark(&w, plat::with_command()),
            Hit::Marks => self.more_marks(),
            Hit::Shelf => app::set_pref("marks_open", if app::pref_on("marks_open") { "0" } else { "1" }),
            Hit::Minimize => self.shell.minimize(),
            Hit::Maximize => self.shell.zoom(),
            Hit::Exit => self.shell.close(),
            _ => {}
        }
    }
    /// What you hold comes near the end of the list: that goes on under it.
    fn roll_along(&self, y: f64) {
        if !self.beside() { return }
        let l = self.side_lay().list;
        if y > l.y && y < l.y + 28.0 { self.motion.roll(self.space.get(), -9.0) } else if y > l.y + l.h - 28.0 && y < l.y + l.h + 20.0 { self.motion.roll(self.space.get(), 9.0) }
    }
    /// Your tabs stand in a sidebar right now. The introduction has the window to itself either way.
    pub fn beside(&self) -> bool { ui::beside() && !self.look_alone() }
    /// How far along the tabs a point is: down the sidebar, or across the row.
    pub fn along(&self, x: f64, y: f64) -> f64 { if self.beside() { y } else { x } }
    pub fn stands(&self, f: Float) -> bool { f.at_foot() && self.beside() }
    pub fn side_lay(&self) -> ui::Lay { let h = self.shell.whole().1; ui::lay(&self.look(), self.shell.wide(), h) }

    /// A button answers to its keyboard shortcut as well.
    pub fn tapped(&self, h: Hit) {
        if !matches!(h, Hit::Star | Hit::Reload) { self.motion.nudge(&h) }
        *self.motion.tapped.borrow_mut() = Some(h);
        self.shell.redraw();
        let me = self.me.clone();
        plat::later(0.12, move || if let Some(w) = me.upgrade() { w.motion.tapped.take(); w.shell.redraw() });
    }
    pub fn middle(&self, x: f64, y: f64) {
        if let Some(Hit::Mark(w)) = self.hit(x, y) { return self.open_mark(&w, true) }
        if let Some(Hit::Tab(id) | Hit::Close(id) | Hit::Sound(id)) = self.hit(x, y) { if self.tab(id).is_some_and(|t| !t.pinned.get()) { self.motion.top.hold.set(Some(self.motion.top.width.get())); self.close_tab(id) } }
    }

    fn main_menu(&self) -> Vec<Item> {
        let c = |t: &str, tag: i32| Item::act(t, &format!("run:{tag}"));
        let mut all = if crate::update::ready().is_some() { vec![c("Restart to Update Aphelion", 61), Item::Line] } else { vec![] };
        let t = self.current();
        all.push(c("New Tab", 1));
        if plat::PROFILES && !self.private { all.push(Item::Sub("New Tab in".into(), self.profile_menu())) }
        all.extend([c("New Window", 2), c("New Private Window", 3)]);
        if self.private { all.extend([Item::Line, c("Delete Everything", 80), c("Lock Private Windows", 81)]) }
        let shut = self.shut_menu();
        if !shut.is_empty() { all.extend([Item::Line, c("Reopen Closed Tab", 7), Item::Sub("Recently Closed".into(), shut)]) }
        all.extend([Item::Line, c("History", 22), c("Bookmarks", 31), c("Downloads", 23)]);
        if crate::sync::on() && !self.private { all.push(Item::act("Your Devices", "page:0:devices")) }
        all.extend([Item::Line,
            c("Find on Page", 11)]);
        if net::vpn::offered() && !self.private { all.push(c("VPN", 26)) }
        if let Some(on) = t.as_ref().and_then(|t| t.reader.get()) { all.push(c(if on { "Close Reader" } else { "Open in Reader" }, 24)) }
        if t.as_ref().is_some_and(|t| t.video.get()) { all.push(c("Pop Out Video", 25)) }
        all.push(c("Extensions", 28));
        if !self.private { all.push(c("Speed Test", 29)) }
        all.extend([c("Zoom In", 14), c("Zoom Out", 15), c("Print", 8), Item::Line, c("Developer Tools", 70), c("Settings", 60), c("Send Feedback…", 65)]);
        all
    }

    /// One saved login fills straight away; several show a list.
    pub fn logins(&self) {
        let small = self.small_front();
        let Some(t) = small.clone().or_else(|| self.current()).filter(|_| !self.private) else { return };
        let url = t.url.borrow().clone();
        let all = vault::offers(&url);
        let name = |a: &vault::Saved| match login_row(a, &url) { (n, side) if side.is_empty() => n, (n, side) => format!("{n}, {side}") };
        match &all[..] {
            [] => {}
            [one] => self.fill(&t, one),
            all => self.shell.menu(&all.iter().map(|a| Item::act(&name(a), &format!("fill:{}:{}\n{}", t.id, a.0, a.1))).collect::<Vec<_>>(), if small.is_some() { None } else if self.beside() { Some((self.shell.wide() - 8.0, ui::UNDER)) } else { Some((self.shell.whole().0 - 220.0, ui::BAR - 4.0)) }),
        }
    }

    /// Only ever called by a click or a menu choice.
    fn fill(&self, t: &Tab, login: &vault::Saved) {
        let (Some(v), url) = (t.view.borrow().clone(), t.url.borrow().clone()) else { return };
        // The page may have gone somewhere else since.
        let Some(here) = vault::origin(&url).filter(|_| !self.private && vault::offers(&url).contains(login)) else { return };
        match plat::secret(&login.0, &login.1) {
            Some(pass) => { v.run(&vault::fill_js(&here, &login.1, &pass), true); sound::done(Sound::Tick) }
            None if plat::refused(&login.0, &login.1) => self.shell.tell("Couldn’t get the password", "macOS didn’t hand it out. Try again, and allow it when macOS asks."),
            None => self.shell.tell("Couldn’t get the password", &format!("It is no longer in {}. Log in once more to save it again.", plat::VAULT)),
        }
    }
    /// The page says you are in a field for a login, and where that is. `first`: you just went there. Otherwise it only moved. Nothing: you left.
    fn field(&self, v: &View, at: &str, first: bool) {
        let Some(t) = self.tab_of(v) else { return };
        let was = self.fields.borrow().as_ref().is_some_and(|f| f.tab == t.id);
        let n: Vec<f64> = at.split(' ').filter_map(|n| n.parse().ok()).filter(|n: &f64| n.is_finite()).collect();
        let [x, y, w, h] = n[..] else { if was { self.end_field() } return };
        let shown = t.id == self.active.get() || self.split.get() == Some(t.id);
        if self.private || self.locked.get() || !shown || self.small_tab(t.id).is_some() || self.shell.typing() { return if was { self.end_field() } }
        let (z, on) = (v.zoom(), t.at.get());
        let field = r(self.shell.side() + on.x + x * z, self.shell.high() + on.y + y * z, w * z, h * z);
        if first {
            let all = vault::offers(&v.url());
            if all.is_empty() { return if was { self.end_field() } }
            *self.fields.borrow_mut() = Some(Logins { tab: t.id, field, all, picked: None, first: 0.0 });
        } else if was { if let Some(f) = &mut *self.fields.borrow_mut() { f.field = field } } else { return }
        self.show(Float::Fill);
    }
    #[cfg(feature = "drive")]
    pub fn offered(&self) -> String {
        let Some((names, picked)) = self.fields.borrow().as_ref().map(|f| (f.all.iter().map(|a| format!("{} at {}", a.1, a.0)).collect::<Vec<_>>(), f.picked)) else { return "nothing".into() };
        let a = self.float_at(Float::Fill);
        format!("{names:?} picked {picked:?} at {:.0},{:.0} {:.0}x{:.0}", a.x, a.y, a.w, a.h)
    }
    pub fn end_field(&self) { if self.fields.take().is_some() { self.show(Float::Fill) } }
    /// Which of them can be seen.
    fn logins_shown(&self) -> std::ops::Range<usize> { self.fields.borrow().as_ref().map_or(0..0, |f| { let a = f.first.clamp(0.0, f.all.len().saturating_sub(LOGINS) as f64) as usize; a..(a + LOGINS).min(f.all.len()) }) }
    fn use_login(&self, i: usize) {
        let Some(f) = self.fields.take() else { return };
        self.show(Float::Fill);
        if let (Some(t), Some(l)) = (self.tab(f.tab), f.all.get(i)) { self.fill(&t, l) }
    }
    /// Return, while you are on one of them and this window is the one in front (Windows).
    #[cfg(windows)]
    pub fn returned(&self) { if !self.locked.get() && !self.shell.writing() { self.field_key(Key::Go); } }
    /// The arrows go through the list, Return takes the one you are on. Everything else belongs to the page you are typing in.
    fn field_key(&self, k: Key) -> bool {
        let shown = self.logins_shown();
        let picked = {
            let mut f = self.fields.borrow_mut();
            let Some(f) = &mut *f else { return false };
            let n = f.all.len();
            match (k, f.picked) {
                (Key::Down | Key::Up, i) => {
                    let to = match (k, i) { (Key::Down, None) => 0, (Key::Down, Some(i)) => (i + 1) % n, (_, i) => (i.unwrap_or(0) + n - 1) % n };
                    f.picked = Some(to);
                    if to < shown.start { f.first = to as f64 } else if to >= shown.end { f.first = (to + 1 - shown.len()) as f64 }
                    None
                }
                (Key::Go, Some(i)) => Some(i),
                (Key::Leave, _) => None,
                _ => return false,
            }
        };
        match picked { Some(i) => self.use_login(i), None if k == Key::Leave => self.end_field(), None => self.show(Float::Fill) }
        true
    }

    /// A new tab in a profile of your choice, and the way to make one.
    fn profile_menu(&self) -> Vec<Item> {
        let mut all: Vec<Item> = profile::all().iter().map(|p| Item::act(&p.name, &format!("new:{}", p.id))).collect();
        all.extend([Item::Line, Item::act("Edit Profiles", "run:62")]);
        all
    }

    pub fn context(&self, x: f64, y: f64) {
        let hit = self.hit(x, y);
        crate::crash::step(&"right click");
        if let Some(h) = &hit { crate::crash::step(h.word()) }
        if hit == Some(Hit::New) && plat::PROFILES && !self.private { return self.shell.menu(&self.profile_menu(), None) }
        if let Some(Hit::Group(g)) = hit { return self.show_group(Some(&g), false) }
        if let Some(Hit::Mark(w)) = hit { return self.mark_menu(&w) }
        if matches!(hit, Some(Hit::Marks | Hit::Shelf)) || hit.is_none() && self.mark_zone(x, y) { return self.marks_menu() }
        if let Some(h) = &hit && let Some(e) = ui::tools::EXTRAS.iter().find(|e| e.hit() == *h) { return self.button_menu(e.key) }
        if matches!(hit, Some(Hit::Menu | Hit::Back | Hit::Forward | Hit::Reload)) || hit.is_none() && !self.beside() && y >= ROW1 { return self.shell.menu(&[Item::act("Choose Buttons…", "page:0:settings#buttons")], None) }
        if !self.beside() && (hit.is_some() || y >= ROW1) && !matches!(hit, Some(Hit::Tab(_) | Hit::Close(_) | Hit::Sound(_))) { return }
        if hit == Some(Hit::Title) { return self.show_space(true, false) }
        if let Some(Hit::Space(id)) = hit { self.go_space(id); return self.show_space(true, false) }
        // Where it is empty: the sidebar itself.
        if hit.is_none() && !self.private && self.beside() { return self.shell.menu(&[Item::act("New Tab", "run:1"), Item::act("New Space", "run:48"), Item::act("Reopen Closed Tab", "run:7"), Item::act("Clear Tabs", "run:49"), Item::Line, Item::act("Search Tabs", "run:42"), Item::act("All Groups", "run:44"), Item::Line, Item::act(if self.side.hidden.get() { "Show Sidebar" } else { "Hide Sidebar" }, "run:45")], None) }
        if hit.is_none() { return self.shell.menu(&[Item::act("New Tab", "run:1"), Item::act("Reopen Closed Tab", "run:7"), Item::Line, Item::act("Search Tabs", "run:42"), Item::act("All Groups", "run:44")], None) }
        let Some(Hit::Tab(id) | Hit::Close(id) | Hit::Sound(id)) = hit else { return };
        let Some(t) = self.tab(id) else { return };
        let act = |t: &str, c: &str| Item::act(t, &format!("{c}:{id}"));
        let mut names: Vec<String> = self.order().iter().filter_map(|t| t.group.borrow().clone()).collect();
        if !self.private { names.extend(crate::groups::others()) }
        names.extend(["Music", "Code", "School", "AI", "Social", "Watch", "Games", "Shopping", "Money"].map(String::from));
        let mut seen: Vec<String> = vec![];
        names.retain(|n| { let new = !seen.contains(n); seen.push(n.clone()); new });
        let mut sub: Vec<Item> = vec![act("New Group", "newgroup"), Item::Line];
        sub.extend(names.iter().map(|n| Item::pick(&crate::groups::look(n, self.private).name, &format!("group:{id}:{n}"), t.group.borrow().as_ref() == Some(n))));
        let mut items = vec![];
        if self.beside() && t.web() && !self.private { items.push(act(if t.fav.get() { "Remove from Favorites" } else { "Add to Favorites" }, "fav")) }
        if !t.fav.get() || !self.beside() { items.push(act(if t.pinned.get() { "Unpin Tab" } else { "Pin Tab" }, "pin")) }
        if self.beside() { items.extend(self.space_menu(&t)); items.push(Item::Line) }
        if t.video.get() { items.push(act("Pop Out Video", "pop")) }
        items.extend([act(if t.muted.get() { "Unmute Tab" } else { "Mute Tab" }, "mute"), act("Mute All Other Tabs", "muteothers"), Item::Line, act("Open Side by Side", "split"), act("Duplicate", "copy")]);
        if !self.private && self.tabs.borrow().len() > 1 { items.push(act("Move to Own Window", "out")) }
        if t.web() && !t.pinned.get() { if t.group.borrow().is_some() { sub.push(Item::Line); sub.push(Item::act("No Group", &format!("group:{id}:"))) } items.push(Item::Sub("Move to Group".into(), sub)) }
        // To another device of yours.
        let far = if self.private || !t.web() { vec![] } else { crate::sync::others() };
        match &far[..] {
            [] => {}
            [one] => items.push(Item::act(&format!("Send to {}", one.1), &format!("sendto:{id}:{}", one.0))),
            l => items.push(Item::Sub("Send to".into(), l.iter().map(|d| Item::act(&d.1, &format!("sendto:{id}:{}", d.0))).collect())),
        }
        let all = if self.private { vec![] } else { profile::all() };
        if all.len() > 1 {
            let home = profile::of(&t.host());
            let each = |cmd: &str, on: Option<u32>| all.iter().map(|p| Item::pick(&p.name, &format!("{cmd}:{id}:{}", p.id), on == Some(p.id))).collect::<Vec<_>>();
            items.push(Item::Line);
            items.push(Item::Sub("Open in Profile".into(), each("into", Some(t.profile.get()))));
            if t.web() {
                let mut sites = each("always", home);
                sites.extend([Item::Line, Item::pick("Any Profile", &format!("always:{id}:any"), home.is_none())]);
                items.push(Item::Sub("Always Open This Site in".into(), sites));
            }
        }
        if t.web() && !self.private { items.extend([Item::Line, act("Open in Private Window", "private")]) }
        items.extend([Item::Line, act("Close Tab", "close"), act("Close Other Tabs", "others")]);
        self.shell.menu(&items, None);
    }

    /// What you can do with a button beside the address, right where it is.
    fn button_menu(&self, key: &str) {
        let all = ui::tools::Buttons::read(&app::pref("buttons")).0;
        let Some(i) = all.iter().position(|e| e.key == key) else { return };
        let mut l = vec![];
        if i > 0 { l.push(Item::act("Move Left", &format!("button:0:{key}"))) }
        if i + 1 < all.len() { l.push(Item::act("Move Right", &format!("button:1:{key}"))) }
        l.extend([Item::act("Hide This Button", &format!("button:2:{key}")), Item::Line, Item::act("Choose Buttons…", "page:0:settings#buttons")]);
        self.shell.menu(&l, None)
    }
    /// A menu choice: "what:tab:more".
    pub fn chose(&self, cmd: &str) {
        let mut p = cmd.splitn(3, ':');
        let (Some(what), Some(id)) = (p.next(), p.next().and_then(|i| i.parse::<u32>().ok())) else { return };
        let more = p.next().unwrap_or("");
        if what != "run" { crate::crash::step(&"a line of a menu") }
        match what {
            "extset" | "extprivate" | "extshow" | "extoff" | "extgone" => self.ext_chose(what, more),
            "run" => app::command(id as i32, Some(self.rc())),
            "split" => self.split_with(id, false),
            "out" => self.take_out(id, None),
            "fill" => if let (Some(t), Some((from, user))) = (self.any_tab(id), more.split_once('\n')) { self.fill(&t, &(from.into(), user.into())) },
            "mute" => self.mute(id),
            "pin" => if let Some(t) = self.tab(id) { self.pin(id, !t.pinned.get()) },
            "fav" => if let Some(t) = self.tab(id) { self.favor(id, !t.fav.get()) },
            "space" => if let Ok(to) = more.parse() { self.to_space(id, to) },
            "pop" => self.pop_video(id),
            "muteothers" => for t in self.order() { if t.id != id && !t.muted.get() { self.mute(t.id) } },
            "copy" => if let Some(t) = self.tab(id) { let u = t.url.borrow().clone(); self.new_tab_in(&u, true, Some(t.profile.get())); },
            "new" => drop(self.new_tab_in(HOME, true, Some(id))),
            "into" => if let Ok(p) = more.parse() { self.move_to(id, p) },
            "always" => self.always(id, more.parse().ok()),
            "group" => self.teach(id, more),
            "newgroup" => if let Some(k) = self.new_group(id) { self.shell.draw_now(); self.show_group(Some(&k), true) },
            "back" => self.reopen_closed(Some(id as usize)),
            "private" => if let Some(t) = self.tab(id) { let u = t.url.borrow().clone(); app::open_private(&u) },
            "close" => self.leave_tab(id),
            // From the menu of a page.
            "link" => { let p = self.current().map(|t| t.profile.get()); self.new_tab_in(more, false, p); }
            "peek" => if let Some(v) = self.small_front().or_else(|| self.current()).and_then(|t| t.view.borrow().clone()) { self.peek(more, &v, None) },
            "linkin" => drop(self.new_tab_in(more, false, Some(id))),
            "page" => self.page(more),
            "button" => {
                let mut all = ui::tools::Buttons::read(&app::pref("buttons"));
                let Some(i) = all.0.iter().position(|e| e.key == more) else { return };
                match id { 0 if i > 0 => all.0.swap(i, i - 1), 1 if i + 1 < all.0.len() => all.0.swap(i, i + 1), 2 => drop(all.0.remove(i)), _ => return }
                app::set_pref("buttons", &all.says());
            }
            _ if what.starts_with("mark") => self.mark_chose(what, id, more),
            "sendto" => if let Some(t) = self.tab(id) { let (u, n) = (t.url.borrow().clone(), t.name()); crate::sync::send_page(&self.rc(), more, &u, &n) },
            "linkprivate" => app::open_private(more),
            "seek" => { let p = self.current().map(|t| t.profile.get()); self.new_tab_in(&crate::store::search(more, &self.engine()), true, p); }
            "others" => {
                self.select(id);
                for t in self.here().iter().filter(|t| t.id != id && !t.pinned.get()) { self.leave_tab(t.id) }
            }
            _ => {}
        }
    }

    /// What Aphelion adds to the menu of a page: `link` is under the mouse, and `text` is selected.
    pub fn page_menu(&self, link: &str, text: &str) -> Vec<Item> {
        let mut m = vec![];
        if link.starts_with("http://") || link.starts_with("https://") {
            m.push(Item::act("Open Link in New Tab", &format!("link:0:{link}")));
            m.push(Item::act("Peek at Link", &format!("peek:0:{link}")));
            if !self.private {
                m.push(Item::act("Open Link in Private Window", &format!("linkprivate:0:{link}")));
                let here = self.current().map_or(0, |t| t.profile.get());
                let all: Vec<Item> = profile::all().iter().filter(|p| p.id != here).map(|p| Item::act(&p.name, &format!("linkin:{}:{link}", p.id))).collect();
                if !all.is_empty() { m.push(Item::Sub("Open Link in Profile".into(), all)) }
            }
        }
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        // The engine selects the words of a link by itself, and nobody means to search for those.
        if m.is_empty() && !text.is_empty() {
            let short: String = if text.chars().count() > 28 { text.chars().take(26).collect::<String>().trim_end().to_string() + "…" } else { text.clone() };
            m.push(Item::act(&format!("Search {} for “{short}”", self.engine()), &format!("seek:0:{text}")));
        }
        m
    }

    pub fn page(&self, name: &str) {
        // A private window has no settings or lists of its own.
        if self.private && name != "groups" { let w = app::normal(); w.page(name); return w.shell.front() }
        let url = format!("aphelion://{name}");
        if name == "downloads" { self.show_shelf(false) }
        // Settings and lists open once; asking again goes to the open one, freshly loaded.
        let old = self.tabs.borrow().iter().find(|t| t.url.borrow().split('#').next() == url.split('#').next()).cloned();
        match old {
            Some(t) => {
                self.select(t.id);
                let Some(v) = t.view.borrow().clone() else { return };
                // Only the page itself knows whether it has arrived. One that waited from last time, or that you asked for a moment ago, is still
                // on its way: refreshing it would cut that off, and what was there before stayed: nothing at all, or the home screen.
                let (plain, part) = (url.split('#').next().unwrap_or_default(), name.split_once('#').map(|n| n.1));
                let then = part.map_or("location.reload()".into(), |p| format!("go({})", Value::from(p)));
                let js = format!("(()=>{{if(location.href.split('#')[0].replace(/\\/$/,'')!=={})return false;{then};return true}})()", Value::from(plain));
                let (me, url) = (v.clone(), url.clone());
                v.js(&js, false, move |r| if !matches!(r, Ok(Value::Bool(true))) { me.load(&url) });
            }
            None if self.current().is_some_and(|t| *t.url.borrow() == HOME && t.profile.get() == 0) => self.go(&url),
            None => drop(self.new_tab(&url, true)),
        }
    }

    // ── address bar ──

    pub fn show_address(&self) {
        took!("show_address");
        if self.shell.typing() { return }
        self.shell.set_address(&self.words());
        self.shell.redraw();
    }
    /// What the address says while you don't type.
    fn words(&self) -> String {
        let url = self.current().map(|t| t.url.borrow().clone()).unwrap_or_default();
        if url == HOME { String::new() } else if url == crate::first::TRY || url == crate::first::EXAMPLE { "Try it".into() } else if url.starts_with(crate::meter::PAGE) { "Speed test".into() } else if url.starts_with(crate::update::PAGE) || url.starts_with(crate::update::TOUR) { "What’s new".into() } else if url.starts_with("http") { host_of(&url) } else { url.strip_prefix("aphelion://").map(|n| { let mut c = n.split(['#', '?']).next().unwrap_or("").chars(); c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect()) }).unwrap_or(url) }
    }
    pub fn focus_address(&self) {
        let url = self.current().map(|t| t.url.borrow().clone()).unwrap_or_default();
        self.listing.set(false);
        let url = if url == HOME || url == crate::first::EXAMPLE { "" } else { &url };
        *self.wrote.borrow_mut() = (url.into(), url.into(), None);
        self.shell.focus_address(url, TYPE);
    }

    pub fn typed(&self) {
        took!("typed");
        if self.adding.get() { return }
        let t = self.shell.address();
        self.picked.set(None);
        self.first.set(0.0);
        let site = self.complete(&t);
        crate::first::typed(self, &t, site.as_ref().map(|s| &*s.url));
        let show = |w: &Win, p: Vec<Pick>| { *w.picks.borrow_mut() = p; w.show(Float::Drop) };
        if self.listing.get() { crate::seek::forget(self.seeker(0)); return show(self, self.tab_picks(&t)) }
        // Once you walk through the list it stays as it is.
        self.guesses(0, &t, site.as_ref(), move |w, p, _| if w.picked.get().is_none() { show(w, p) });
    }
    /// Adds the rest of a site's address while you type it, selected, so that the next letter takes its place. Not when you take
    /// something away, paste, or write in the middle. Private windows don't show where you were.
    fn complete(&self, t: &str) -> Option<crate::store::Page> {
        let (typed, full, _) = self.wrote.replace((t.into(), t.into(), None));
        let n = t.chars().count();
        let one = t.starts_with(&typed) && n == typed.chars().count() + 1 || n == 1 && !full.starts_with(t);
        if !one || self.listing.get() || self.private || !self.shell.at_end() { return None }
        let (rest, site) = app::with(|a| a.store.borrow().completes(t))?;
        if !rest.is_empty() {
            self.adding.set(true);
            self.shell.add(&rest);
            self.adding.set(false);
        }
        *self.wrote.borrow_mut() = (t.into(), format!("{t}{rest}"), Some(site.url.clone()));
        Some(site)
    }
    /// The row that Return is for, as long as you haven't chosen another one.
    fn lead(&self) -> Option<usize> {
        let picks = self.picks.borrow();
        if picks.is_empty() { return None }
        // In the list of all tabs it is the one you are on, until you look for another.
        Some(if self.listing.get() && self.shell.address().is_empty() { picks.iter().position(|p| p.row.here).unwrap_or(0) } else { 0 })
    }
    /// All your tabs in a list, with the address field as its search.
    pub fn list_tabs(&self, find: &str) {
        self.shell.focus_address(find, FIND_TAB);
        self.listing.set(true);
        self.typed();
        // Opens where you are, not at the top of a long list.
        if find.is_empty() {
            let at = self.order().iter().position(|t| t.id == self.active.get()).unwrap_or(0);
            self.first.set((at as f64 - 3.0).max(0.0));
        }
        self.show(Float::Drop);
        self.shell.redraw();
    }
    fn tab_picks(&self, find: &str) -> Vec<Pick> {
        let words: Vec<String> = find.to_lowercase().split_whitespace().map(String::from).collect();
        let marks = self.marks();
        let name = |t: &Tab| marks.iter().find(|m| m.id == t.profile.get()).map(|m| m.name.clone());
        self.order().iter().filter(|t| {
            let all = format!("{} {} {} {}", t.name(), t.url.borrow(), t.group.borrow().as_deref().map(|g| crate::groups::look(g, self.private).name).unwrap_or_default(), name(t).unwrap_or_default()).to_lowercase();
            words.iter().all(|w| all.contains(w))
        }).map(|t| Pick { to: To::Tab(t.id), row: ui::Row { side: [name(t), t.web().then(|| t.host())].into_iter().flatten().collect::<Vec<_>>().join(", "), dot: t.group.borrow().as_deref().map(|g| crate::groups::look(g, self.private).color), here: t.id == self.active.get(), close: true, ..self.tab_row(t) } }).collect()
    }
    fn tab_row(&self, t: &Tab) -> ui::Row {
        let icon = t.icon.borrow().clone();
        let letter = icon.is_none() && t.web();
        let mark = Some(profile::get(t.profile.get())).filter(|p| p.id != 0).map(|p| ui::accent(&p.color));
        ui::Row { title: t.name(), side: "Open tab".into(), sign: "aphelion", icon, letter, mark, loud: t.loud() && !t.muted.get(), ..Default::default() }
    }
    fn face(&self, host: &str) -> Option<plat::Icon> {
        if self.private { return None }
        self.faces.borrow_mut().entry(host.into()).or_insert_with(|| app::with(|a| a.store.borrow().icon(host)).and_then(|d| plat::Icon::new(&d))).clone()
    }
    /// Who asks seek.rs: the address field (0) or the one on the home screen (1) of this window.
    pub(crate) fn seeker(&self, field: usize) -> usize { self as *const Win as usize + field }
    /// `site`: what it was completed to. `show` gets the list right away, with all of it that doesn't come from your history. That is there
    /// a moment later when you have been to very many pages, and `show` gets the whole list again, then with `true`.
    fn guesses(&self, field: usize, t: &str, site: Option<&crate::store::Page>, show: impl Fn(&Win, Vec<Pick>, bool) + 'static) {
        let (before, after, room) = self.sure_guesses(t, site);
        let (who, low, was) = (self.seeker(field), t.trim().to_lowercase(), self.past[field].take());
        // One letter fits nearly everything.
        if self.private || room == 0 || t.trim().chars().count() < 2 { crate::seek::forget(who); return show(self, [before, after].concat(), false) }
        // Not what is in the list already.
        let open: Vec<String> = before.iter().filter_map(|p| match &p.to { To::Tab(id) => self.tab(*id).map(|t| t.url.borrow().clone()), To::Url(u) => Some(u.clone()), _ => None }).collect();
        let word = low.clone();
        let put = Rc::new(move |w: &Win, mut past: Vec<Pick>, late: bool| {
            past.retain(|p| !matches!(&p.to, To::Url(u) if open.contains(u)));
            past.truncate(room);
            *w.past[field].borrow_mut() = (word.clone(), past.clone());
            show(w, before.iter().cloned().chain(past).chain(after.iter().cloned()).collect(), late)
        });
        let path = app::with(|a| a.store.borrow().path());
        let (me, late) = (self.me.clone(), put.clone());
        match crate::seek::ask(who, path, t.trim(), room, move |h| if let Some(w) = me.upgrade() { late(&w, w.past_picks(h), true) }) {
            Some(h) => put(self, self.past_picks(h), false),
            None => {
                // The rows from the letter before stay until then, or the list would shrink and grow with every letter.
                let same = low.starts_with(&was.0) || was.0.starts_with(&low);
                put(self, if same { was.1 } else { vec![] }, false);
                // On a very slow disk, only the ones that still fit.
                let (me, asked) = (self.me.clone(), crate::seek::latest(who));
                plat::later(0.12, move || if let Some(w) = me.upgrade().filter(|_| asked.is_some() && crate::seek::latest(who) == asked) {
                    let fits = |p: &Pick| { let all = format!("{} {}", p.row.title, if let To::Url(u) = &p.to { u } else { "" }).to_lowercase(); low.split_whitespace().all(|w| all.contains(w)) };
                    let past = w.past[field].borrow().1.iter().filter(|p| fits(p)).cloned().collect();
                    put(&w, past, true)
                });
            }
        }
    }
    /// Nothing from your history is kept for this field any more, and an answer that is still on its way won't be shown.
    pub fn forget_past(&self, field: usize) {
        crate::seek::forget(self.seeker(field));
        self.past[field].take();
    }
    /// Something was erased from your history, so no list may show it again, not for a moment either.
    pub fn history_gone(&self) {
        for f in [0, 1] { self.forget_past(f) }
        self.faces.borrow_mut().clear();
        if !self.listing.get() && !self.picks.borrow().is_empty() { self.end_picks() }
        // A home screen with a word in its field looks again.
        let views: Vec<View> = self.tabs.borrow().iter().filter_map(|t| t.view.borrow().clone()).collect();
        for v in views.iter().filter(|v| v.url() == HOME) { v.run("window.anew?.()", false) }
    }
    /// Tests see the whole list, however slow the computer is.
    #[cfg(feature = "drive")]
    pub fn all_found(&self) { took!("rest"); crate::seek::hurry(self.seeker(0), std::time::Duration::from_secs(5)) }
    fn past_picks(&self, hits: Vec<crate::seek::Hit>) -> Vec<Pick> {
        hits.into_iter().map(|(p, kept)| {
            let side = host_of(&p.url);
            Pick { row: ui::Row { title: if p.title.is_empty() { p.url.clone() } else { p.title }, icon: self.face(&side), side, sign: if kept { "starred" } else { "clock" }, ..Default::default() }, to: To::Url(p.url) }
        }).collect()
    }
    /// Everything that is known without looking through your history: what comes before that and after it, and how many rows are left for it.
    fn sure_guesses(&self, t: &str, site: Option<&crate::store::Page>) -> (Vec<Pick>, Vec<Pick>, usize) {
        let mut picks = vec![];
        if t.trim().is_empty() { return (picks, vec![], 0) }
        // What Return does comes first: the site, the address, or a search for anything that isn't one, whatever the engine.
        let to = resolve(t, &self.engine());
        picks.push(if let Some(s) = site {
            let host = host_of(&s.url);
            Pick { to: To::Url(s.url.clone()), row: ui::Row { title: s.title.clone(), icon: self.face(&host), side: host, sign: "go", ..Default::default() } }
        } else if resolve(t, "Google") != resolve(t, "Bing") {
            Pick { to: To::Url(to), row: ui::Row { title: format!("Search {} for “{}”", self.engine(), t.trim()), sign: "search", ..Default::default() } }
        } else { Pick { to: To::Url(to), row: ui::Row { title: format!("Go to {}", t.trim()), sign: "go", ..Default::default() } } });
        if t.trim().chars().count() < 2 { return (picks, vec![], 0) }
        // Then open tabs, so you jump back to one instead of opening it twice.
        let low = t.to_lowercase();
        picks.extend(self.tabs.borrow().iter().filter(|x| x.id != self.active.get() && x.web() && (x.name().to_lowercase().contains(&low) || x.host().starts_with(&low))).take(2).map(|x| Pick { to: To::Tab(x.id), row: self.tab_row(x) }));
        // What you can do with it. Only choosing one of these does anything.
        let site = self.current().filter(|t| t.web());
        let (sure, maybe): (Vec<_>, Vec<_>) = crate::does::find(t, site.is_some(), self.private).into_iter().partition(|d| d.0);
        let does = |l: Vec<(bool, &'static crate::does::Do)>| l.into_iter().map(|(_, d)| {
            // Said the way it is now.
            let title = match (d.tag, &site) {
                (19, Some(t)) if t.muted.get() => "Unmute tab",
                (43, Some(t)) if t.pinned.get() => "Unpin tab",
                (24, Some(t)) if t.reader.get() == Some(true) => "Close Reader",
                (30, Some(t)) if app::with(|a| a.store.borrow().is_bookmarked(&t.url.borrow())) => "Remove bookmark",
                (17, _) if self.split.get().is_some() => "Close split view",
                _ => d.name,
            };
            Pick { to: To::Do(d.tag), row: ui::Row { title: title.into(), side: crate::does::keys(d.tag), sign: d.sign, ..Default::default() } }
        }).collect::<Vec<_>>();
        let room = 6_usize.saturating_sub(sure.len() + maybe.len());
        picks.extend(does(sure));
        (picks, does(maybe), room)
    }
    /// The same for the field on the home screen. `add`: a letter was added at its end, so a site may be completed. The first row is what
    /// Return does, and `rest` what is missing of its address.
    pub fn page_guesses(&self, view: &View, t: &str, add: bool) {
        took!("page_guesses");
        let site = if add && !self.private { app::with(|a| a.store.borrow().completes(t)) } else { None };
        let (view, typed, rest) = (view.clone(), Value::from(t), site.as_ref().map(|s| s.0.clone()));
        self.guesses(1, t, site.as_ref().map(|s| &s.1), move |w, l, late| {
            // By then another page may be there, and it is none of its business.
            if !late { view.run(&format!("guessed({typed},{})", w.page_rows(l, &rest)), false) } else if view.url() == HOME { view.run(&format!("guessed({typed},{},1)", w.page_rows(l, &rest)), false) }
        });
    }
    fn page_rows(&self, l: Vec<Pick>, rest: &Option<String>) -> Value {
        let icon = |host: &str| if self.private { None } else { app::with(|a| a.store.borrow().icon(host)).map(|d| pages::data_url(&d)) };
        l.into_iter().enumerate().map(|(i, p)| { let mut row = match p.to {
            To::Tab(id) => json!({"tab": id, "title": p.row.title, "side": p.row.side, "sign": p.row.sign, "icon": self.tab(id).and_then(|t| icon(&t.host()))}),
            To::Do(n) => json!({"do": n, "title": p.row.title, "side": p.row.side, "svg": crate::icons::svg(p.row.sign, 18)}),
            To::Url(u) => json!({"title": p.row.title, "side": p.row.side, "sign": p.row.sign, "icon": (!p.row.side.is_empty()).then(|| icon(&host_of(&u))).flatten(), "url": u}),
        }; if i == 0 { row["first"] = true.into(); row["rest"] = rest.clone().into() } row }).collect::<Vec<_>>().into()
    }
    /// This tab's pages come through Tor, so nothing about it may be fetched any other way. A private window goes the way of Everyday, unless it has Tor for itself.
    pub fn via_tor(&self, t: &Tab) -> bool { self.tor.get() || profile::get(if self.private { 0 } else { t.profile.get() }).route == Route::Tor }
    /// Google turns most Tor visitors away, so there the search is DuckDuckGo.
    pub fn engine(&self) -> String {
        if self.tor.get() || self.current().is_some_and(|t| self.via_tor(&t)) { "DuckDuckGo".into() } else { app::with(|a| crate::store::engine(&a.store.borrow(), self.private)) }
    }
    /// The rows on screen: all of them, or the part a long list of tabs is scrolled to.
    fn shown(&self) -> std::ops::Range<usize> {
        let n = self.picks.borrow().len();
        if !self.listing.get() { return 0..n }
        let most = (((self.shell.stage().1 - 96.0) / PICK) as usize).clamp(3, 12);
        self.first.set(self.first.get().clamp(0.0, n.saturating_sub(most) as f64));
        let a = self.first.get() as usize;
        a..(a + most).min(n)
    }
    pub fn pick_step(&self, by: isize) {
        // The list is complete before you walk through it.
        crate::seek::hurry(self.seeker(0), std::time::Duration::from_millis(if cfg!(feature = "drive") { 2000 } else { 100 }));
        let n = self.picks.borrow().len() as isize;
        if n > 0 {
            let i = self.picked.get().or(self.lead()).map_or(0, |i| (i as isize + by).rem_euclid(n)) as usize;
            self.picked.set(Some(i));
            let on = self.shown();
            if i < on.start { self.first.set(i as f64) } else if i >= on.end { self.first.set((i + 1 - on.len()) as f64) }
            self.show(Float::Drop);
        }
    }
    pub fn end_picks(&self) {
        self.forget_past(0);
        self.picks.borrow_mut().clear();
        self.picked.set(None);
        self.listing.set(false);
        self.show(Float::Drop);
    }
    pub fn submit(&self) {
        let i = self.picked.get().or(self.lead().filter(|_| self.listing.get()));
        let target = match i.and_then(|i| self.picks.borrow().get(i).cloned()) {
            Some(p) => p.to,
            None => {
                let t = self.shell.address();
                if t.trim().is_empty() || self.listing.get() { return }
                let site = self.wrote.borrow().2.clone().filter(|_| self.wrote.borrow().1 == t);
                self.end_typing();
                return if let Some(u) = site { self.go(&u) } else { self.go_typed(&t) };
            }
        };
        self.end_typing();
        match target {
            To::Tab(id) => self.select(id),
            To::Url(u) => self.go(&u),
            To::Do(n) => app::command(n, Some(self.rc())),
        }
    }
    pub fn end_typing(&self) {
        self.end_picks();
        self.shell.stop_typing();
        if let Some(v) = self.web() { v.focus() }
        self.show_address();
    }

    // ── what floats over the page ──

    pub fn is_on(&self, f: Float) -> bool {
        match f {
            Float::Fill => self.fields.borrow().is_some(),
            Float::Drop => self.listing.get() || !self.picks.borrow().is_empty(),
            Float::Find => self.finding.get(),
            Float::Shelf => self.shelf.get(),
            Float::Player => self.player.get(),
            Float::Site => self.site.get(),
            Float::Vpn => self.vpn.get(),
            Float::Kit => self.kit.get(),
            Float::Group => self.fold.borrow().is_some() || self.naming.get().is_some(),
            Float::Space => self.titled.get(),
            Float::Note => self.now_asking().is_some(),
            Float::Card => self.card.tab.get().is_some(),
            Float::Held => self.held.get().is_some(),
        }
    }
    /// A key was pressed that a panel may want. True when it did.
    pub fn key(&self, k: Key) -> bool {
        if self.is_on(Float::Fill) && self.field_key(k) { return true }
        let open = |f: Float| self.is_on(f) && f != Float::Drop && f != Float::Find;
        // Keys belong to a panel you opened yourself, or went to. One that came by itself leaves them to the page.
        let mine = self.focus.get().map(|q| q.0).filter(|f| open(*f)).or_else(|| [Float::Site, Float::Vpn, Float::Kit, Float::Group, Float::Space, Float::Player, Float::Shelf].into_iter().find(|f| open(*f) && (*f != Float::Shelf || self.peek.get() == 0)));
        let f = match (k, mine) {
            (Key::Leave, _) => {
                let was = self.focus.take();
                if let Some((f, ..)) = was { self.show(f) }
                let done = self.close_panels(None) || was.is_some();
                if let Some(v) = self.web().filter(|_| done) { v.focus() }
                return done;
            }
            // On to the next panel, or into the first.
            (Key::Into, now) => {
                let all: Vec<Float> = [Float::Note, Float::Site, Float::Vpn, Float::Kit, Float::Group, Float::Space, Float::Player, Float::Shelf].into_iter().filter(|f| open(*f)).collect();
                let Some(f) = all.iter().position(|f| self.focus.get().is_some() && Some(*f) == now).map_or(all.first(), |i| all.get((i + 1) % all.len())) else { return false };
                self.focus.set(None);
                self.shell.take_keys();
                *f
            }
            (_, Some(f)) => f,
            _ => return false,
        };
        let mut all = self.shell.spots(f);
        all.sort_by_key(|s| ((s.0.y + s.0.h / 2.0) as i32, s.0.x as i32));
        let at = self.focus.get().filter(|q| q.0 == f).and_then(|q| all.iter().position(|s| (s.1, s.2) == (q.1, q.2)));
        // A long list of companies scrolls with the arrows.
        if let (Key::Down | Key::Up, Float::Site, true) = (k, f, self.whole.get()) { self.float_wheel(f, if k == Key::Down { ui::PARTY } else { -ui::PARTY }); return true }
        let n = all.len();
        let to = match (k, at) {
            (Key::Go, Some(i)) => { let s = all[i]; self.float_press(f, &[s], s.0.x + s.0.w / 2.0, s.0.y + s.0.h / 2.0); return true }
            (Key::Go, None) => return self.focus.get().is_some(),
            _ if n == 0 => return false,
            (Key::Back | Key::Up, i) => i.map_or(n - 1, |i| (i + n - 1) % n),
            (_, i) => i.map_or(0, |i| (i + 1) % n),
        };
        self.focus.set(Some((f, all[to].1, all[to].2)));
        self.show(f);
        true
    }

    /// What a panel sounds like when it comes and goes. The list under the address is there with every letter, so it says nothing.
    fn heard(&self, f: Float) {
        let on = self.is_on(f);
        let was = { let mut l = self.heard.borrow_mut(); let was = l.contains(&f); if on && !was { l.push(f) } else if !on { l.retain(|x| *x != f) } was };
        if on != was && !matches!(f, Float::Drop | Float::Fill | Float::Card | Float::Held) { sound::play(match (f, on) { (Float::Note, true) => Sound::Ask, (_, true) => Sound::Tick, _ => Sound::Tock }) }
    }
    /// Shows, hides or repaints it, and moves the ones around it out of the way.
    pub fn show(&self, f: Float) {
        if f != Float::Card && self.is_on(f) { self.card_away() }
        self.heard(f);
        // These hang from something in the sidebar, so that has to be there.
        if self.is_on(f) && matches!(f, Float::Drop | Float::Site | Float::Vpn | Float::Kit | Float::Group | Float::Space) { self.side_over(true) }
        if !self.is_on(f) && self.focus.get().is_some_and(|q| q.0 == f) { self.focus.set(None) }
        // Opened again, nothing on it is lit from the last time.
        if !self.is_on(f) { self.touch[f as usize].0.take(); self.tall[f as usize].0.set(None); }
        self.shell.float(f, self.is_on(f));
        if f == Float::Fill { self.shell.hold_return(self.fields.borrow().as_ref().is_some_and(|f| f.picked.is_some())) }
        if !matches!(f, Float::Note | Float::Card | Float::Held) && self.is_on(Float::Note) { self.shell.float(Float::Note, true) }
        // The last panel closed: the page gets the keyboard back, unless something else took it by then.
        if !matches!(f, Float::Card | Float::Held) && !self.is_on(f) && self.shell.has_keys() && let Some(v) = self.web() {
            plat::later(0.0, move || if let Some(w) = app::windows().into_iter().find(|w| w.tab_of(&v).is_some()) {
                let open = [Float::Site, Float::Vpn, Float::Kit, Float::Group, Float::Space, Float::Player, Float::Shelf, Float::Note].into_iter().any(|f| w.is_on(f));
                if !open && w.shell.has_keys() { v.focus() }
            });
        }
    }
    /// Where it goes, from the window's top left.
    /// Where a panel is right now. One that gets more or fewer rows grows or shrinks to that, and one that opens has its size at once.
    pub fn float_now(&self, f: Float) -> R {
        let (at, (tall, soon)) = (self.float_at(f), &self.tall[f as usize]);
        let q = tall.get().filter(|_| !self.shell.calm()).map_or_else(|| ui::Tall::new(at.h), |q| q.towards(at.h));
        tall.set(Some(q));
        if q.h != at.h && !soon.replace(true) {
            let me = self.me.clone();
            plat::frame(0.008, move || if let Some(w) = me.upgrade() { w.tall[f as usize].1.set(false); if w.is_on(f) { w.shell.float(f, true) } });
        }
        // What stands on its button grows upwards.
        let at = R { h: q.h, y: if self.stands(f) { at.y + at.h - q.h } else { at.y }, ..at };
        if f == Float::Card { self.card_glide(at) } else { at }
    }
    pub fn float_at(&self, f: Float) -> R { if self.beside() { self.float_side(f) } else { self.float_top(f) } }
    /// Hanging from the row at the top.
    fn float_top(&self, f: Float) -> R {
        let (w, high) = self.shell.whole();
        let top = self.high() + 8.0;
        // Hangs from its button in the bar.
        let under = |h: Hit, wide: f64| { let b = self.hits.borrow().iter().find(|q| q.1 == h).map_or(w - 12.0, |q| q.0.x + q.0.w + 6.0); (b - wide).clamp(8.0, (w - wide - 16.0).max(8.0)) };
        let below = |all: &[(Float, f64)]| all.iter().filter(|q| self.is_on(q.0)).map(|q| q.1 + 10.0).sum::<f64>();
        match f {
            // Under the field, or above it where there is no room.
            Float::Fill => {
                let (n, a) = (self.logins_shown().len(), self.fields.borrow().as_ref().map(|f| f.field).unwrap_or_default());
                let (wide, tall, end) = (a.w.clamp(260.0, 420.0).min(w - 16.0), ui::drop_height(n, false), high - 8.0);
                let under = a.y + a.h + 6.0;
                let y = if under + tall > end && a.y - 6.0 - tall > self.high() { a.y - 6.0 - tall } else { under };
                r(a.x.clamp(8.0, (w - wide - 8.0).max(8.0)).round(), y.round(), wide.round(), tall)
            }
            Float::Drop => {
                let a = ui::address_most(&self.look(), w);
                let wide = a.w.max(460.0).min(w - 16.0);
                r((a.x + (a.w - wide) / 2.0).clamp(8.0, (w - wide - 8.0).max(8.0)), top, wide, ui::drop_height(self.shown().len(), self.listing.get()))
            }
            Float::Find => r((w - ui::FIND.0 - 18.0).max(8.0), top, ui::FIND.0, ui::FIND.1),
            Float::Shelf => { let h = ui::shelf_height(app::shelf(self.private).len()); r(under(Hit::Downloads, ui::SHELF), top + below(&[(Float::Find, ui::FIND.1)]), ui::SHELF, h) }
            Float::Player => r(under(Hit::Music, ui::PLAYER.0), top + below(&[(Float::Find, ui::FIND.1)]), ui::PLAYER.0, ui::PLAYER.1),
            // Under the shield, at the left end of the address. Under the middle of an island, as if it had opened.
            Float::Site => { let a = ui::address_most(&self.look(), w); r((a.x + (a.w - ui::SITE) / 2.0).min(w - ui::SITE - 8.0).max(8.0), top, ui::SITE, self.about(|s| ui::site_height(s)).unwrap_or(0.0)) }
            Float::Vpn => r(under(Hit::Menu, ui::VPN), top, ui::VPN, ui::vpn_height(net::vpn::places().len())),
            Float::Kit => { let n = ext::here(self.private).len(); let fits = self.kit_fits(n); r(under(Hit::Kit, ui::KIT), top, ui::KIT, ui::kit_height(fits, n - fits)) }
            Float::Group => self.group_at(),
            Float::Space => R::default(),
            Float::Card => self.card_at(),
            Float::Held => self.held_at(),
            // In the middle, below whatever is open there.
            Float::Note => {
                let x = ((w - ui::NOTE) / 2.0).max(8.0);
                let y = FLOATS.into_iter().filter(|q| !matches!(q, Float::Note | Float::Fill | Float::Card | Float::Held) && self.is_on(*q)).map(|q| self.float_at(q)).filter(|q| q.x < x + ui::NOTE + 10.0 && q.x + q.w > x - 10.0).map(|q| q.y + q.h + 10.0).fold(top, f64::max);
                r(x, y, ui::NOTE, self.asking(|a| ui::note_height(&a.sub, a.bar.is_some())).unwrap_or(0.0))
            }
        }
    }
    /// Beside or at the foot of the sidebar.
    fn float_side(&self, f: Float) -> R {
        let (w, h) = self.shell.whole();
        let top = 2.0 * ui::FRAME;
        // Stands on its button at the foot of the sidebar.
        let on = |b: Hit, wide: f64, tall: f64| { let (x, y) = self.hits.borrow().iter().find(|q| q.1 == b).map_or((0.0, h - 82.0), |q| (q.0.x + q.0.w / 2.0 - 40.0, q.0.y)); r(x.clamp(8.0, (w - wide - 8.0).max(8.0)).round(), (y - 6.0 - tall).max(8.0), wide, tall) };
        match f {
            // Under the field, or above it where there is no room.
            Float::Fill => {
                let (n, a) = (self.logins_shown().len(), self.fields.borrow().as_ref().map(|f| f.field).unwrap_or_default());
                let (wide, tall, end) = (a.w.clamp(260.0, 420.0).min(w - 16.0), ui::drop_height(n, false), h - 8.0);
                let under = a.y + a.h + 6.0;
                let y = if under + tall > end && a.y - 6.0 - tall > 8.0 { a.y - 6.0 - tall } else { under };
                r(a.x.clamp(8.0, (w - wide - 8.0).max(8.0)).round(), y.round(), wide.round(), tall)
            }
            Float::Drop => {
                let wide = (self.shell.wide() - 8.0).max(500.0).min(w - 16.0);
                r(8.0, ui::UNDER, wide, ui::drop_height(self.shown().len(), self.listing.get()))
            }
            Float::Find => r((w - ui::FIND.0 - 18.0).max(8.0), top, ui::FIND.0, ui::FIND.1),
            Float::Shelf => on(Hit::Downloads, ui::SHELF, ui::shelf_height(app::shelf(self.private).len())),
            Float::Player => on(Hit::Music, ui::PLAYER.0, ui::PLAYER.1),
            Float::Site => r(8.0, ui::UNDER, ui::SITE, self.about(|s| ui::site_height(s)).unwrap_or(0.0)),
            Float::Vpn => on(Hit::Vpn, ui::VPN, ui::vpn_height(net::vpn::places().len())),
            Float::Kit => { let n = ext::here(self.private).len(); let fits = self.kit_fits(n); on(Hit::Kit, ui::KIT, ui::kit_height(fits, n - fits)) }
            Float::Group => self.group_at(),
            Float::Space => self.space_at(),
            Float::Card => self.card_at(),
            Float::Held => self.held_at(),
            // In the middle of the page, below whatever is open there.
            Float::Note => {
                let side = self.shell.side();
                let x = (side + (w - side - ui::NOTE) / 2.0).max(8.0).round();
                let y = FLOATS.into_iter().filter(|q| !matches!(q, Float::Note | Float::Fill | Float::Card | Float::Held) && self.is_on(*q)).map(|q| self.float_at(q)).filter(|q| q.y < 120.0 && q.x < x + ui::NOTE + 10.0 && q.x + q.w > x - 10.0).map(|q| q.y + q.h + 10.0).fold(top, f64::max);
                r(x, y, ui::NOTE, self.asking(|a| ui::note_height(&a.sub, a.bar.is_some())).unwrap_or(0.0))
            }
        }
    }
    pub fn float_paint(&self, f: Float, p: &dyn ui::Paint, w: f64, over: ui::At) -> Vec<Spot> {
        let (touch, soon) = &self.touch[f as usize];
        touch.borrow_mut().tall = self.tall[f as usize].0.get().map(|q| q.h);
        let (hits, again) = ui::touching(touch, self.shell.calm(), || self.float_draw(f, p, w, over));
        if again && !soon.replace(true) {
            let me = self.me.clone();
            plat::frame(0.008, move || if let Some(w) = me.upgrade() { w.touch[f as usize].1.set(false); w.shell.refresh(f) });
        }
        if let Some((_, i, what)) = self.focus.get().filter(|q| q.0 == f) { if let Some(s) = hits.iter().find(|h| (h.1, h.2) == (i, what)) { ui::focus(p, s, app::accent()) } }
        hits
    }
    fn float_draw(&self, f: Float, p: &dyn ui::Paint, w: f64, over: ui::At) -> Vec<Spot> {
        match f {
            Float::Fill => {
                let (on, f) = (self.logins_shown(), self.fields.borrow());
                let Some((f, url)) = f.as_ref().and_then(|f| Some((f, self.tab(f.tab)?.url.borrow().clone()))) else { return vec![] };
                let rows: Vec<ui::Row> = f.all[on.clone()].iter().map(|a| { let (title, side) = login_row(a, &url); ui::Row { title, side, sign: "key", ..Default::default() } }).collect();
                ui::drop(p, &rows, f.picked.and_then(|i| i.checked_sub(on.start)), w, over, None, (on.start > 0, on.end < f.all.len()))
            }
            Float::Drop => {
                let (on, picks) = (self.shown(), self.picks.borrow());
                let rows: Vec<ui::Row> = picks[on.clone()].iter().map(|p| p.row.clone()).collect();
                let head = self.listing.get().then(|| match self.tabs.borrow().len() { 1 => "1 tab".into(), n if picks.len() < n => format!("{} of {n} tabs", picks.len()), n => format!("{n} tabs") });
                ui::drop(p, &rows, self.picked.get().or(self.lead()).and_then(|i| i.checked_sub(on.start)), w, over, head.as_deref(), (on.start > 0, on.end < picks.len()))
            }
            Float::Find => ui::finder(p, self.found.get(), over),
            Float::Shelf => ui::shelf(p, &app::shelf(self.private).iter().map(|d| d.look()).collect::<Vec<_>>(), over),
            Float::Player => app::now_playing(self.private).map(|(_, t)| {
                let m = t.media.borrow().clone().unwrap_or_default();
                let art = t.art.borrow().as_ref().and_then(|a| plat::Icon::new(&a.1));
                let (title, artist) = (if m.title.is_empty() { t.name() } else { m.title }, if m.artist.is_empty() { t.host() } else { m.artist });
                ui::player(p, &ui::Song { title: &title, artist: &artist, art: art.as_ref(), playing: t.loud(), muted: t.muted.get(), next: m.next, prev: m.prev, video: t.video.get(), journey: !self.private, bars: self.sound.get().map(|s| s.bars) }, over)
            }).unwrap_or_default(),
            Float::Site => self.about(|s| ui::site(p, s, app::accent(), over)).unwrap_or_default(),
            Float::Vpn => {
                let places = net::vpn::places();
                let name = places.get(self.place.get()).map_or("", |q| q.1);
                let (how, says) = match net::vpn::link() {
                    Link::Off => (ui::Gather::Apart, ("VPN is off", "Click the dots to connect")), Link::Connecting => (ui::Gather::Coming, ("Connecting", name)),
                    Link::On => (ui::Gather::Whole, ("VPN is on", name)), Link::Failed => (ui::Gather::Apart, ("Can’t connect", "Click the dots to try again")),
                };
                ui::vpn(p, self.globe.borrow_mut().get_or_insert_with(ui::vpn_ball), how, says, places, self.place.get(), over, self.shell.calm())
            }
            Float::Kit => self.kit_look(|k| ui::kit(p, k, app::accent(), over)),
            Float::Group => self.group_draw(p, over),
            Float::Space => self.space_draw(p, over),
            Float::Card => { self.card_draw(p); vec![] }
            Float::Held => { self.held_draw(p); vec![] }
            Float::Note => self.asking(|a| { let names: Vec<&str> = a.acts.iter().map(|a| a.0).collect(); ui::note(p, &a.title, &a.sub, a.bar.as_ref().map(|b| b.get()), &names, over) }).unwrap_or_default(),
        }
    }
    /// What the mouse is on, so a panel only repaints when that changes.
    pub fn float_under(&self, f: Float, hits: &[Spot], x: f64, y: f64) -> (usize, usize) {
        let row = match f { Float::Drop => ui::drop_row(y, self.shown().len(), self.listing.get()), Float::Fill => ui::drop_row(y, self.logins_shown().len(), false), _ => None }.map_or(0, |i| i + 1);
        (row, hits.iter().rposition(|h| h.0.has(x, y)).map_or(0, |i| i + 1))
    }
    /// Where the mouse is, as the panel is drawn. `held`: what was pressed and not let go of yet.
    pub fn float_over(&self, f: Float, hits: &[Spot], at: Option<(f64, f64)>, held: Option<(usize, usize)>) -> ui::At {
        at.map(|(x, y)| (x, y, held.is_some_and(|h| h == self.float_under(f, hits, x, y))))
    }
    pub fn float_press(&self, f: Float, hits: &[Spot], x: f64, y: f64) {
        crate::crash::step(f.word());
        let hit = hits.iter().rev().find(|h| h.0.has(x, y)).copied();
        match (f, hit) {
            (Float::Fill, _) => if let Some(i) = ui::drop_row(y, self.logins_shown().len(), false) { self.use_login(self.logins_shown().start + i) },
            (Float::Drop, Some((_, i, "close"))) => {
                let at = self.shown().start + i;
                let to = self.picks.borrow().get(at).map(|p| p.to.clone());
                let (find, first) = (self.shell.address(), self.first.get());
                if let Some(To::Tab(id)) = to {
                    // The list stays open, without the one that is gone.
                    self.leave_tab_then(id, move |w| if !w.tabs.borrow().is_empty() {
                        w.list_tabs(&find);
                        w.first.set(first);
                        w.show(Float::Drop);
                    })
                }
            }
            (Float::Drop, _) => if let Some(i) = ui::drop_row(y, self.shown().len(), self.listing.get()) { self.picked.set(Some(self.shown().start + i)); self.submit() },
            (Float::Find, Some((_, _, what))) => match what { "back" => self.find(true), "next" => self.find(false), _ => { self.find_bar(false); self.end_typing() } },
            (Float::Shelf, Some((_, i, what))) => app::shelf_press(&self.rc(), i, what),
            (Float::Player, Some((_, _, "pop"))) => if let Some((w, t)) = app::now_playing(self.private) { w.pop_video(t.id) },
            (Float::Player, Some((_, _, "journey"))) => self.journey(false),
            (Float::Player, Some((_, _, n))) => app::media(self.private, n),
            (Float::Site, Some((_, _, what))) => match what {
                "all" => { self.whole.set(!self.whole.get()); self.down.set(0.0); self.show(Float::Site) }
                "shield" => { app::toggle_shield(self); sound::flip(self.shielded() > 0.5); self.turn() }
                "settings" => { self.show_site(false); self.page("settings#privacy") }
                "undo" => self.unfix(),
                "erase" => match self.erased.get() {
                    0 => { self.erased.set(1); self.show(Float::Site) }
                    1 => {
                        self.erased.set(2);
                        self.show(Float::Site);
                        if let (Some(v), Some(t)) = (self.web(), self.current()) { let me = v.clone(); for w in app::windows() { w.forget_kept(Some(net::site(&t.host()))) } v.forget_site(net::site(&t.host()), move || me.reload()) }
                    }
                    _ => {}
                },
                _ => self.fix(),
            },
            (Float::Vpn, Some((_, i, what))) => {
                let place = |i: usize| net::vpn::places().get(i).map_or("", |q| q.0);
                let live = matches!(net::vpn::link(), Link::On | Link::Connecting);
                if what == "place" { self.place.set(i); if live { net::vpn::off(); net::vpn::connect(place(i)) } } else if live { net::vpn::off() } else { net::vpn::connect(place(self.place.get())) }
                for w in app::windows() { w.shell.redraw() }
                self.turn();
            }
            (Float::Kit, Some((_, i, what))) => self.kit_press(i, what),
            (Float::Group, Some((_, i, what))) => self.group_press(i, what),
            (Float::Space, Some((_, i, what))) => self.space_press(i, what),
            (Float::Note, Some((_, i, _))) => self.answer(i),
            _ => {}
        }
    }
    pub fn float_wheel(&self, f: Float, by: f64) {
        if f == Float::Site && self.whole.get() { self.down.set(self.down.get() + by / ui::PARTY); self.show(Float::Site) }
        if f == Float::Group { self.group_wheel(by) }
        if f == Float::Fill {
            if let Some(f) = &mut *self.fields.borrow_mut() { f.first = (f.first + by / PICK).clamp(0.0, f.all.len().saturating_sub(LOGINS) as f64) }
            self.show(f)
        }
        if f == Float::Drop && self.listing.get() { self.first.set(self.first.get() + by / PICK); self.show(Float::Drop) }
    }

    pub fn show_shelf(&self, on: bool) {
        if !on { self.peek.set(0) }
        if self.shelf.replace(on) != on {
            if on { self.close_panels(Some(Float::Shelf)); } else { app::downloads_seen(self.private) }
            self.show(Float::Shelf);
            self.shell.redraw();
        }
    }
    /// Only one panel is open at a time, and a click anywhere else closes it.
    pub fn close_panels(&self, but: Option<Float>) -> bool {
        let open = [Float::Player, Float::Shelf, Float::Site, Float::Vpn, Float::Kit, Float::Group, Float::Space].into_iter().any(|f| Some(f) != but && self.is_on(f));
        if but != Some(Float::Card) { self.card_away() }
        if but != Some(Float::Fill) { self.end_field() }
        if but != Some(Float::Player) { self.show_player(false) }
        if but != Some(Float::Shelf) { self.show_shelf(false) }
        if but != Some(Float::Site) { self.show_site(false) }
        if but != Some(Float::Vpn) { self.show_vpn(false) }
        if but != Some(Float::Kit) { self.show_kit(false) }
        if but != Some(Float::Group) { self.show_group(None, false) }
        if but != Some(Float::Space) { self.show_space(false, false) }
        open
    }
    pub fn show_site(&self, on: bool) {
        let on = on && self.current().is_some_and(|t| t.web());
        if self.site.replace(on) == on { return }
        self.whole.set(false);
        self.erased.set(0);
        self.down.set(0.0);
        if on { self.close_panels(Some(Float::Site)); self.shell.take_keys(); self.knob.set(self.shielded()) }
        self.show(Float::Site);
        // The address stays wide over it.
        self.shell.redraw();
    }
    pub fn show_vpn(&self, on: bool) {
        let on = on && net::vpn::offered() && !self.private;
        if self.vpn.replace(on) == on { return }
        if on { self.close_panels(Some(Float::Vpn)); self.shell.take_keys(); self.turn() }
        self.show(Float::Vpn);
    }
    /// What the site panel says about the page in front.
    fn about<T>(&self, f: impl FnOnce(&ui::Site) -> T) -> Option<T> {
        let t = self.current().filter(|t| t.web())?;
        let (host, report) = (t.host(), t.report.borrow());
        let line = if self.private { if self.tor.get() { "Private window through Tor".into() } else { "Private window".to_string() } } else {
            let p = profile::get(t.profile.get());
            match p.route { Route::Normal => format!("{}, normal connection", p.name), Route::Lookups => format!("{}, encrypted lookups", p.name), Route::Tor => format!("{} through Tor", p.name) }
        };
        let all = report.parties(&host);
        let room = (((self.shell.stage().1 - 270.0) / ui::PARTY) as usize).clamp(ui::FEW, 14);
        let most = if self.whole.get() { room } else { ui::FEW }.min(all.len());
        self.down.set(self.down.get().clamp(0.0, (all.len() - most) as f64));
        let from = self.down.get() as usize;
        let fix = app::fix(&host, self.private);
        Some(f(&ui::Site {
            host: &host, line: &line, stopped: report.stopped(), parties: &all[from..from + most], all: all.len(), open: self.whole.get(),
            door: net::signs_in(&host), shield: app::pref_on("shield").then(|| self.knob.get()), fix, further: fix < net::FIX_MAX && !self.private, erased: self.erased.get(),
        }))
    }
    /// Opens by itself when something happens, and leaves again unless you are looking at it.
    pub fn peek_shelf(&self) {
        // The page shows the same, and more of it.
        if self.current().is_some_and(|t| *t.url.borrow() == "aphelion://downloads") { return }
        if self.shelf.get() && self.peek.get() == 0 { return self.show(Float::Shelf) }
        let n = app::tick();
        self.show_shelf(true);
        self.show(Float::Shelf);
        self.peek.set(n);
        fn leave(me: Weak<Win>, n: u64, secs: f64) {
            plat::later(secs, move || if let Some(w) = me.upgrade().filter(|w| w.peek.get() == n) {
                if w.shell.over(Float::Shelf) { leave(w.me.clone(), n, 1.5) } else { w.shelf.set(false); w.peek.set(0); w.show(Float::Shelf) }
            });
        }
        leave(self.me.clone(), n, 5.0);
    }

    // ── find on page ──

    pub fn find_bar(&self, on: bool) {
        if on { self.show_group(None, false) }
        let was = self.finding.replace(on);
        if !on && !was { return }
        self.found.set(None);
        self.sought.borrow_mut().clear();
        self.show(Float::Find);
        if on { self.shell.focus_find(); self.find(false) } else if let Some(v) = self.web() { v.end_find() }
    }
    // The same field holds the name of a group while its panel is open.
    pub fn wrote(&self) { if self.titled.get() { self.space_named() } else if self.naming.get().is_some() { self.folder_named() } else if self.group_open().is_some() { self.named() } else { self.find(false) } }
    pub fn entered(&self, back: bool) { if self.titled.get() || self.is_on(Float::Group) { self.leave_field() } else { self.find(back) } }
    pub fn leave_field(&self) {
        if self.titled.get() { self.show_space(false, false) } else if self.is_on(Float::Group) { self.show_group(None, false) } else { self.find_bar(false) }
        self.end_typing();
    }
    /// The next match, or the first when the words changed.
    pub fn find(&self, back: bool) {
        let t = self.shell.finding();
        if t.is_empty() { self.found.set(None); if let Some(v) = self.web() { v.end_find() } return self.show(Float::Find) }
        let new = *self.sought.borrow() != t;
        self.stride.set(if new { 0 } else { self.stride.get() + if back { -1 } else { 1 } });
        if let Some(v) = self.web() { v.find(&t, back && !new, new) }
        *self.sought.borrow_mut() = t;
    }
    #[cfg(feature = "drive")]
    pub fn found(&self) -> Option<(usize, usize)> { self.found.get() }
    /// The engine counted. Which match this is comes from the engine as well, or from counting the steps since the first one.
    pub fn on_found(&self, v: &View, at: Option<usize>, all: usize) {
        let at = at.unwrap_or(if all > 0 { self.stride.get().rem_euclid(all as i64) as usize + 1 } else { 0 });
        if self.finding.get() && self.tab_of(v).is_some_and(|t| t.id == self.active.get()) { self.found.set(Some((at, all))); self.show(Float::Find) }
    }

    // ── reading and watching ──

    pub fn read(&self) {
        let (Some(t), Some(v)) = (self.current(), self.web()) else { return };
        let Some(on) = t.reader.get() else { return };
        if on { return v.run("globalThis.__aphelionread?.close()", true) }
        let (me, id) = (self.me.clone(), t.id);
        v.js(&pages::reader_js(), true, move |r| if let Some((w, t)) = me.upgrade().and_then(|w| w.tab(id).map(|t| (w, t))) {
            let ok = r == Ok(Value::Bool(true));
            t.reader.set(ok.then_some(true));
            w.shell.redraw();
            if !ok { w.shell.tell("The reader doesn’t work here", "Aphelion couldn’t find an article on this page.") }
        });
    }
    /// Asks the page whether it is an article. Again a moment later, for sites that build themselves slowly.
    fn look_for_article(&self, v: &View, id: u32) {
        // Where you sign in is nothing to read, and Aphelion leaves those pages alone.
        if net::signs_in(&host_of(&v.url())) { return }
        let me = self.me.clone();
        v.js(pages::ARTICLE_JS, true, move |r| if let Some((w, t)) = me.upgrade().and_then(|w| w.tab(id).map(|t| (w, t))) {
            if t.reader.get() != Some(true) { let new = (r == Ok(Value::Bool(true))).then_some(false); if t.reader.replace(new) != new { w.shell.redraw() } }
        });
    }
    /// Into a small window that stays on top. Again brings it back.
    pub fn pop_video(&self, id: u32) {
        if let Some(v) = self.tab(id).and_then(|t| t.view.borrow().clone()) { v.pop_out(None) }
        self.show_player(false);
    }

    /// The same tab with another kind of page: from a website to one of an extension, or back.
    #[cfg(target_os = "macos")]
    pub fn trade(&self, t: &Tab, url: &str) {
        self.detach(t);
        t.saved.take();
        t.title.borrow_mut().clear();
        *t.url.borrow_mut() = url.into();
        t.asleep.set(true);
        if self.active.get() == t.id { self.select(t.id) } else if self.split.get() == Some(t.id) { self.place() } else { self.shell.redraw() }
    }
    /// An extension sends a tab somewhere.
    #[cfg(target_os = "macos")]
    pub fn load_in(&self, t: &Rc<Tab>, url: &str) {
        self.wake(t);
        *t.url.borrow_mut() = url.into();
        let v = t.view.borrow().clone();
        if let Some(v) = v { let u = url.to_string(); app::when_ready(url, move || v.load(&u)) }
        self.show_address();
    }
    /// A page of an extension: the tab that has it already, or a new one.
    pub fn open_own(&self, url: &str) {
        let old = self.tabs.borrow().iter().find(|t| t.url.borrow().split('#').next() == url.split('#').next()).map(|t| t.id);
        match old { Some(id) => self.select(id), None => drop(self.new_tab(url, true)) }
    }

    /// What you typed: an address, or something to look for.
    pub fn go_typed(&self, text: &str) {
        let to = resolve(text, &self.engine());
        app::guess(crate::store::guessed(text, &to));
        self.go(&to);
    }
    pub fn go(&self, url: &str) {
        let Some(t) = self.current() else { return };
        if self.shell.typing() { self.end_typing() }
        // Typed into a private window, these open where they belong.
        if let Some(name) = url.strip_prefix("aphelion://").filter(|n| self.private && PAGES.contains(&n.split('#').next().unwrap_or_default())) { return self.page(name) }
        crate::first::went(self, &t, url);
        if self.reroute(&t, url) { return }
        self.wake(&t);
        if !t.web() || t.host() != host_of(url) { t.strayed.set(true) }
        let alone = self.look_alone();
        *t.url.borrow_mut() = url.into();
        // The introduction has the window to itself. After it the bar comes back.
        if alone != self.look_alone() { self.place() }
        if let Some(v) = self.web() {
            let u = url.to_string();
            app::when_ready(url, move || v.load(&u));
        }
        self.show_address();
    }

    /// The site belongs to another profile: it opens there, next to this tab, or instead of it when nothing
    /// was in it yet. True means this tab must not load it. For addresses you typed and links you clicked,
    /// never for redirects or forms: signing in with another site would break.
    pub fn reroute(&self, t: &Tab, url: &str) -> bool {
        if self.private || !url.starts_with("http") { return false }
        let Some(to) = profile::of(&host_of(url)).filter(|p| *p != t.profile.get()) else { return false };
        let bare = *t.url.borrow() == HOME;
        self.new_tab_in(url, true, Some(to));
        if bare { self.close_tab(t.id) }
        true
    }
    /// The same tab, in another profile: the page loads again there, with that profile's logins.
    pub fn move_to(&self, id: u32, to: u32) {
        let Some(t) = self.tab(id).filter(|t| !self.private && t.profile.get() != to) else { return };
        self.detach(&t);
        t.saved.take();
        t.profile.set(to);
        t.asleep.set(true);
        if self.active.get() == id { return self.select(id) }
        self.place();
        self.shell.redraw();
        app::save_soon();
    }
    /// From now on this site opens in that profile, or in any when there is none.
    fn always(&self, id: u32, to: Option<u32>) {
        let Some(t) = self.tab(id).filter(|t| !self.private && t.web()) else { return };
        // It may be there through a wider address, like the site around this subdomain.
        for (h, _) in app::with(|a| a.store.borrow().profile_sites()).unwrap_or_default() { if net::same_site(&h, &t.host()) { profile::put(&h, None) } }
        if let Some(p) = to { profile::put(&t.host(), Some(p)); self.move_to(id, p) }
    }
    /// The engine saw the page ask for something.
    pub fn seen(&self, v: &View, url: &str, stopped: bool) {
        let Some(t) = self.tab_of(v) else { return };
        t.report.borrow_mut().note(&host_of(url), stopped);
        if stopped { self.stopped.set(self.stopped.get() + 1) }
        // The open panel follows along, a few times a second at most.
        if self.site.get() && t.id == self.active.get() && !self.soon.replace(true) {
            let me = self.me.clone();
            plat::later(0.2, move || if let Some(w) = me.upgrade() { w.soon.set(false); if w.site.get() { w.show(Float::Site) } });
        }
    }
    /// The profile is being deleted: its tabs close and nothing here remembers it.
    pub fn profile_gone(&self, id: u32) {
        let mine: Vec<u32> = self.tabs.borrow().iter().filter(|t| t.profile.get() == id).map(|t| t.id).collect();
        if mine.len() == self.tabs.borrow().len() { self.new_tab(HOME, true); }
        for t in mine { self.close_tab(t) }
    }
    /// Its pages load again, with the profile as it is now.
    pub fn profile_changed(&self, id: u32) {
        self.close_smalls(|t| t.profile.get() == id);
        let all = self.tabs.borrow().clone();
        for t in all.into_iter().filter(|t| t.profile.get() == id && t.view.borrow().is_some()) {
            self.detach(&t);
            t.asleep.set(true);
        }
        plat::route_changed(id);
        if let Some(t) = self.split.get().and_then(|s| self.tab(s)) { self.wake(&t) }
        self.select(self.active.get());
    }

    // ── what the engine reports ──

    pub fn on_title(&self, v: &View, title: String) {
        let Some(t) = self.tab_of(v).filter(|t| !(title.is_empty() && t.died.get())) else { return };
        let old = t.title.replace(title.clone());
        if !title.is_empty() || !old.is_empty() { *t.unnamed.borrow_mut() = (title.is_empty() && !t.loading.get()).then(|| (t.url.borrow().clone(), old)) }
        plat::ext::changed(&t, What::Title);
        // Sites that swap pages without loading only say it with a new title.
        if t.web() && !t.loading.get() { let (me, id) = (self.me.clone(), t.id); plat::later(0.8, move || if let Some((w, t)) = me.upgrade().and_then(|w| w.tab(id).map(|t| (w, t))) { w.guess(&t); w.regroup() }) }
        let u = t.url.borrow().clone();
        if !self.private && !title.is_empty() && u.starts_with("http") {
            app::with(|a| a.store.borrow().retitle(&u, &title).ok());
        }
        self.shell.redraw();
    }
    pub fn on_url(&self, v: &View, url: String) {
        let Some(t) = self.tab_of(v).filter(|_| url != "about:blank" && !url.is_empty()) else { return };
        // WebKit can say it in the middle of `load`. Whoever is reading the address right then gets to finish, instead of everything stopping.
        if t.url.try_borrow_mut().is_err() {
            let (me, v) = (self.me.clone(), v.clone());
            return plat::later(0.0, move || if let Some(w) = me.upgrade() { w.on_url(&v, v.url()) });
        }
        let host = host_of(&url);
        // Back to another part of the same page: nothing loads for that, so this is all there is to hear of it.
        if t.id == self.active.get() { let me = self.me.clone(); plat::later(0.02, move || if let Some(w) = me.upgrade().filter(|w| w.current().is_some_and(|t| !t.loading.get())) { w.landed() }) }
        // A site that swaps pages without loading: the article is another one now, or gone.
        if !t.loading.get() && t.reader.get() != Some(true) && url.split('#').next() != t.url.borrow().split('#').next() && url.starts_with("http") {
            let (me, v, id) = (self.me.clone(), v.clone(), t.id);
            plat::later(1.5, move || if let Some(w) = me.upgrade() { w.look_for_article(&v, id) });
        }
        // Also when the address was typed: then the tab knows the new one already, and still has the zoom of the site before.
        if host != t.host() || url.starts_with("http") {
            let z = if self.private { self.zooms.borrow().get(&host).copied() } else { app::with(|a| a.store.borrow().get(&format!("zoom:{host}"))).and_then(|z| z.parse().ok()) }.unwrap_or(1.0);
            if (v.zoom() - z).abs() > 0.01 { v.set_zoom(z) }
        }
        if !self.private && !self.via_tor(&t) && *t.url.borrow() != url && let Some(n) = net::refused(&url) { app::sign_in_refused(&n, t.profile.get()) }
        let alone = self.look_alone();
        *t.url.borrow_mut() = url;
        if alone != self.look_alone() { self.place() }
        plat::ext::changed(&t, What::Url);
        if t.id == self.active.get() { self.show_address(); crate::chat::moved(self) }
        self.shell.redraw();
    }
    /// You zoomed in on a site or out of it. The next time you are there it looks like that again.
    pub fn keep_zoom(&self, t: &Tab, z: f64) {
        if !t.web() { return }
        if self.private { self.zooms.borrow_mut().insert(t.host(), z); } else { app::with(|a| a.store.borrow().set(&format!("zoom:{}", t.host()), &format!("{z:.2}")).ok()); }
    }
    pub fn on_loading(&self, v: &View, on: bool, progress: f64) {
        if let Some(t) = self.tab_of(v) {
            if t.loading.replace(on) != on { plat::ext::changed(&t, What::Loading) }
            t.progress.set(progress);
            if !on { self.arrived(&t) }
            self.shell.redraw();
        }
    }
    pub fn on_tint(&self, v: &View, c: Option<ui::Rgb>) {
        if let Some(t) = self.tab_of(v) { t.tint.set(c); self.shell.redraw() }
    }
    /// You had a site forget you, or all of them. What sleeping tabs kept for them goes too, or waking up would sign you in again.
    pub fn forget_kept(&self, site: Option<&str>) {
        for t in self.tabs.borrow().iter() {
            let Some((at, p)) = &mut *t.place.borrow_mut() else { continue };
            let its = url::Url::parse(at).ok().and_then(|u| u.host_str().map(|h| net::site(h).to_string()));
            if (site.is_none() || its.as_deref() == site) && let Some(p) = p.as_object_mut() { p.remove("s"); }
        }
    }
    pub fn on_commit(&self, v: &View) {
        crate::crash::step(&"a page opens");
        let Some(t) = self.tab_of(v) else { return };
        if self.small_tab(t.id).is_some() {
            // Only now, with the page itself: a name that was there before it could stand over another page.
            self.frames(|f| f.name(&small_name(&t, &v.url())), Some(t.id));
            // Its first page is here, and pages that send you on do that right away.
            if v.url().starts_with("http") { self.land_in(0.4, t.id) }
        }
        // Another page is there now, and it never asked for what the last one did.
        self.unask(|a| a.page && a.tab == Some(t.id));
        t.left.borrow_mut().clear();
        // Only right after it wakes up, and only on the same page.
        // Without the page it waits for the next try.
        if !t.failed.get() && let Some((at, mut p)) = t.place.take() {
            // It is back where it was, and nobody else needs to know it.
            if p.as_object_mut().and_then(|p| p.remove("s")).is_some_and(|s| s.is_array()) { v.scripts() }
            if at == v.url() { v.run(&format!("typeof __back==='function'&&__back({p})"), true) }
        }
        self.known_icon(&t);
        if t.id == self.active.get() { self.landed() }
        if self.fields.borrow().as_ref().is_some_and(|f| f.tab == t.id) { self.end_field() }
        *t.media.borrow_mut() = None;
        *t.report.borrow_mut() = Default::default();
        t.tried.borrow_mut().clear();
        t.broken.set(t.failed.get());
        self.arrived(&t);
        if t.id == self.active.get() && self.site.get() { if t.web() { self.show(Float::Site) } else { self.show_site(false) } }
        t.empty.set(false);
        t.reader.set(None);
        t.video.set(false);
        if t.id == self.active.get() { self.find_bar(false) }
        // A new page starts at normal speed, and nobody reads it yet.
        t.tuned.reading.set(false);
        t.tuned.deaf.set(false);
        if t.tuned.on() && t.web() { self.tune(&t, false) }
        if t.id == self.active.get() && self.kit.get() { self.show(Float::Kit) }
        if let Some(d) = t.dev.borrow().clone() { d.run("recv({k:'reset'})", false) }
        self.media_changed();
    }
    pub fn on_finish(&self, v: &View) {
        let Some(t) = self.tab_of(v) else { return };
        if t.failed.take() { return }
        if t.tuned.on() && t.web() { self.tune(&t, false) }
        if t.web() && !self.private {
            let (url, title) = (t.url.borrow().clone(), t.name());
            app::with(|a| a.store.borrow().visit(&url, &title).ok());
            if !self.via_tor(&t) { crate::wrapped::opened(&url) }
            if t.icon.borrow().is_none() && !self.via_tor(&t) { self.fetch_icon(v, t.id) }
        }
        if *t.url.borrow() == HOME && self.via_tor(&t) { v.run(&format!("engine({})", Value::from(self.engine())), false) }
        self.check_login(t.id);
        self.ask_fixed(t.id);
        self.offer(&t);
        self.guess(&t);
        self.regroup();
        if t.web() { self.look_for_article(v, t.id) }
        // Single-page sites set the title late; look once more.
        let (me, id) = (self.me.clone(), t.id);
        plat::later(2.0, move || if let Some((w, t)) = me.upgrade().and_then(|w| w.tab(id).map(|t| (w, t))) {
            w.guess(&t);
            w.regroup();
            let v = t.view.borrow().clone();
            if let Some(v) = v.filter(|_| t.web()) { w.look_for_article(&v, t.id) }
        });
    }
    pub fn on_noise(&self, v: &View, on: bool) {
        // The clicks when someone chooses an @handle are not something that plays.
        if let Some(t) = self.tab_of(v).filter(|t| { let on = on && !t.url.borrow().starts_with("aphelion:"); t.noise.replace(on) != on }) {
            if on { t.heard.set(app::tick()) }
            plat::ext::changed(&t, What::Sound);
            self.media_changed();
        }
    }

    /// Normal windows only: a private window makes no requests outside its own data store.
    fn fetch_icon(&self, v: &View, id: u32) {
        let me = self.me.clone();
        v.js(pages::ICON_JS, true, move |r| {
            let Some(u) = r.ok().and_then(|u| u.as_str().map(String::from)).filter(|u| u.starts_with("https:")) else { return };
            let from = me.upgrade().and_then(|w| w.tab(id)).map_or(0, |t| t.profile.get());
            plat::fetch_in(from, &u, move |d| {
                let (Some((w, t)), Some(d)) = (me.upgrade().and_then(|w| w.tab(id).map(|t| (w, t))), d) else { return };
                let icon = plat::Icon::new(&d);
                if icon.is_some() && d.len() < 150_000 {
                    app::with(|a| a.store.borrow().set_icon(&t.host(), &d).ok());
                }
                *t.icon.borrow_mut() = icon;
                w.shell.redraw();
            });
        });
    }

    /// `own`: from Aphelion's own page. `host`: the site that sent it, for everything else.
    pub fn on_message(&self, v: &View, own: bool, main: bool, host: &str, channel: &str, a: &str, x: &str) {
        match channel {
            "aphelion" if own && main => match self.dev_of(v) {
                Some(t) => self.dev_message(&t, a, x),
                None => app::page_action(&self.rc(), v, a, x),
            },
            // Comes from the website, so it has to be plain data before it may enter the tools' own page.
            "apheliondev" => if let (Some(d), Ok(j)) = (self.tab_of(v).and_then(|t| t.dev.borrow().clone()), serde_json::from_str::<Value>(x)) { d.run(&format!("recv({})", j.to_string().replace('<', "\\u003c")), false) },
            "aphelionwatch" => match a {
                // The button on the store's own page.
                "store" if main && host == ext::STORE_HOST => if x.is_empty() { ext::told(v) } else { ext::add(&self.rc(), x) },
                "failed" if !self.private => app::count(x, self.tab_of(v).is_some_and(|t| self.via_tor(&t))),
                "login" if main => self.login(v, x),
                "name" if main && !self.private => if let (Some(t), Some(o)) = (self.tab_of(v), vault::origin(&v.url())) { *t.called.borrow_mut() = Some((o, x.chars().take(300).collect())) },
                #[cfg(windows)]
                "drag" if main => self.drag(v, x),
                "field" | "moved" if main => self.field(v, x, a == "field"),
                "media" => self.media_message(v, x),
                "newpass" => self.new_pass(v),
                "wall" if main && host == "youtube.com" && app::blocks(&host, self.private) && !self.tab_of(v).is_some_and(|t| self.via_tor(&t)) => app::walled(v),
                "type" if main => self.press_key(v, x),
                "kit" => if let Some(t) = self.tab_of(v) { self.kit_message(&t, x) },
                "video" if main => if let Some(t) = self.tab_of(v) { if t.video.replace(x == "1") != (x == "1") { self.shell.redraw(); if self.player.get() { self.show(Float::Player) } } },
                "reader" if main => if let Some(t) = self.tab_of(v).filter(|t| t.reader.get() == Some(true)) {
                    if x == "closed" { t.reader.set(Some(false)); self.shell.redraw() } else if !self.private { app::reader_look(x) }
                },
                "left" if x.len() < 40 => if let Some(t) = self.tab_of(v) { match x.split_at_checked(1) { Some(("+", id)) if t.left.borrow().len() < 200 => { t.left.borrow_mut().insert(id.into()); } Some(("-", id)) => { t.left.borrow_mut().remove(id); } _ => {} } },
                "askperm" if main => {
                    let (me, v) = (self.me.clone(), v.clone());
                    self.permission(self.tab_of(&v).map(|t| t.id), host, "notifications", Box::new(move |yes| {
                        if me.upgrade().is_some() { v.run(&format!("__aphelion.perm({yes})"), true) }
                    }));
                }
                "notify" if main && self.may(host, "notifications") == Some(true) => {
                    let (Some(t), Ok(n)) = (self.tab_of(v), serde_json::from_str::<Value>(x)) else { return };
                    let g = |k: &str| n[k].as_str().unwrap_or("").chars().take(400).collect::<String>();
                    plat::notify(&g("title"), &g("body"), host, t.id, &g("id"));
                }
                _ => {}
            },
            _ => {}
        }
    }

    // ── questions in the corner ──

    pub fn ask(&self, mut a: Ask) {
        // A small window has no room for questions, so they are asked in the page that opened it.
        if let Some(t) = a.tab.and_then(|id| self.small_tab(id)) { a.tab = self.tab(t.from).map(|t| t.id); if !self.locked.get() { self.shell.front() } }
        // A line that is too long goes on in the next one.
        a.sub = a.sub.lines().flat_map(|l| ui::two_lines(l, ui::NOTE - 36.0, |s| plat::draw::wide(s, 13.0, ui::Weight::Regular))).collect::<Vec<_>>().join("\n");
        self.asks.borrow_mut().push(a);
        self.show_ask();
    }
    fn now_asking(&self) -> Option<usize> {
        self.asks.borrow().iter().position(|a| a.tab.is_none_or(|t| t == self.active.get()))
    }
    pub fn show_ask(&self) { self.show(Float::Note) }
    pub fn asking<T>(&self, f: impl FnOnce(&Ask) -> T) -> Option<T> {
        let i = self.now_asking()?;
        self.asks.borrow().get(i).map(f)
    }
    /// Takes away a question that has answered itself.
    pub fn unask(&self, which: impl Fn(&Ask) -> bool) {
        let gone: Vec<Ask> = { let mut all = self.asks.borrow_mut(); let (gone, stay) = std::mem::take(&mut *all).into_iter().partition(|a| which(a)); *all = stay; gone };
        if !gone.is_empty() { drop(gone); self.show_ask() }
    }
    pub fn answer(&self, button: usize) {
        let Some(i) = self.now_asking() else { return };
        let mut a = self.asks.borrow_mut().remove(i);
        let act = (button < a.acts.len()).then(|| a.acts.swap_remove(button).1);
        if act.is_some() { a.skip = None }
        // Dropping the rest also forgets a password that wasn't saved.
        drop(a);
        self.show_ask();
        if let Some(f) = act { f(&self.rc()) }
    }

    pub fn may(&self, host: &str, kind: &str) -> Option<bool> {
        if self.private { self.perms.borrow().get(&(host.into(), kind.into())).copied() } else { app::with(|a| a.store.borrow().allowed(host, kind)) }
    }
    /// Asks once per site; the answer is remembered. `done` is always called.
    pub fn permission(&self, tab: Option<u32>, host: &str, kind: &'static str, done: Box<dyn FnOnce(bool)>) {
        // A notification stays in the system's own list, so a private window never sends one.
        if host.is_empty() || (kind == "notifications" && (self.private || !app::pref_on("notify"))) { return done(false) }
        if let Some(y) = self.may(host, kind) { return done(y) }
        let done = Rc::new(Cell::new(Some(done)));
        let act = |yes: bool| -> Act {
            let (done, host) = (done.clone(), host.to_string());
            Box::new(move |w: &Rc<Win>| {
                if w.private { w.perms.borrow_mut().insert((host.clone(), kind.into()), yes); } else {
                    app::with(|a| a.store.borrow().allow(&host, kind, Some(yes)).ok());
                    if kind == "notifications" { app::scripts_changed() }
                }
                if let Some(d) = done.take() { d(yes) }
            })
        };
        let (allow, block, skip) = (act(true), act(false), done.clone());
        self.ask(Ask { page: true,
            bar: None, title: match kind { "notifications" => format!("Allow notifications from {host}?"), "local" => format!("Allow {host} to reach devices on your network?"), _ => format!("Allow {host} to use your {kind}?") },
            sub: if self.private { "Aphelion forgets your answer when you close this window." } else { "You can change this later in Settings." }.into(), acts: vec![("Allow", allow), ("Don’t allow", block)], tab, skip: Some(Box::new(move || if let Some(d) = skip.take() { d(false) })),
        });
    }

    // ── other apps ──

    /// A page wants to open another app. That is how an app gets you back after you signed in here. `who` is the site that asks.
    /// `clicked`: you pressed something for it. Without that a page gets one try with each app, until it loads again.
    pub fn open_app(&self, v: &View, who: &str, url: &str, clicked: bool) {
        let (Some(kind), Some(t)) = (net::for_app(url), self.tab_of(v)) else { return };
        // Out of a small window the question goes to the page that opened it. One that was only on its way to the app isn't needed any more.
        let t = if self.small_tab(t.id).is_some() {
            let by = self.tab(t.from).or_else(|| self.current());
            if t.empty.get() { self.close_small(t.id, false); } else if !self.locked.get() { self.shell.front() }
            let Some(by) = by else { return };
            by
        } else { t };
        if !clicked && t.tried.borrow().contains(&kind) { return }
        t.tried.borrow_mut().push(kind.clone());
        let Some(app) = plat::opener(url) else {
            // A page may only be trying which apps you have, so that says nothing. You pressing something for it is another matter.
            if clicked { self.ask(Ask { page: false, bar: None, title: "No app opens this link".into(), sub: format!("Nothing on this computer opens {kind} links."), acts: vec![("OK", Box::new(|_| {}))], tab: Some(t.id), skip: None }) }
            return self.spent(t.id);
        };
        let (who, rule, id) = (who.trim_start_matches("www.").to_string(), format!("app:{kind}"), t.id);
        let go = { let (app, url) = (app.clone(), url.to_string()); move |w: &Rc<Win>| {
            if !plat::open_app(&url) { w.shell.tell(&format!("Couldn’t open {app}"), "The app didn’t take the link. Open it yourself and try again.") }
            w.spent(id);
        } };
        // Blocked in Settings.
        if !who.is_empty() && self.may(&who, &rule) == Some(false) { return self.spent(id) }
        if !who.is_empty() && self.may(&who, &rule) == Some(true) { let me = self.me.clone(); return plat::later(0.0, move || if let Some(w) = me.upgrade() { go(&w) }) }
        let title = format!("Open {app}?");
        // The page tries again with a newer link: only the newest one still works.
        self.unask(|a| a.tab == Some(id) && a.title == title);
        let mut sub = if who.is_empty() { "This page wants to open this app.".into() } else { format!("{who} wants to open this app.") };
        if self.via_tor(&t) { sub += "\nThe app itself doesn’t go through Tor." }
        let mut acts: Vec<(&'static str, Act)> = vec![("Yes", Box::new(go.clone()))];
        if !who.is_empty() {
            acts.push(("Yes, don’t ask again", Box::new(move |w: &Rc<Win>| {
                if w.private { w.perms.borrow_mut().insert((who, rule), true); } else { app::with(|a| a.store.borrow().allow(&who, &rule, Some(true)).ok()); }
                go(w)
            })));
        }
        acts.push(("No", Box::new(move |w: &Rc<Win>| w.spent(id))));
        self.ask(Ask { page: false, bar: None, title, sub, acts, tab: Some(id), skip: None });
    }
    /// The tab was only ever on its way to an app: nothing to look at, so it goes away.
    fn spent(&self, id: u32) {
        let me = self.me.clone();
        plat::later(0.0, move || if let Some(w) = me.upgrade().filter(|w| w.tabs.borrow().len() > 1 && w.tab(id).is_some_and(|t| t.empty.get())) { w.close_tab(id) });
    }

    // ── when a page doesn't work ──

    /// Aphelion steps back one step on this site and loads the page again. Nothing is remembered from a private window,
    /// so there it goes all the way at once and ends with the window.
    pub fn fix(&self) {
        let Some(t) = self.current().filter(|t| t.web()) else { return };
        let host = t.host();
        self.set_fix(&t, if self.private { net::FIX_MAX } else { (app::fix(&host, false) + 1).min(net::FIX_MAX) });
        t.fixing.set(true);
        // Some pages never say that they are done.
        let (me, id) = (self.me.clone(), t.id);
        plat::later(8.0, move || if let Some(w) = me.upgrade() { w.ask_fixed(id) });
    }
    pub fn unfix(&self) { if let Some(t) = self.current().filter(|t| t.web()) { t.fixing.set(false); self.set_fix(&t, 0) } }
    fn set_fix(&self, t: &Tab, level: u8) {
        self.show_site(false);
        app::set_fix(self.private, &t.host(), level);
        let v = t.view.borrow().clone();
        // The engine may say the new address before `load` is back, and then nobody may be reading the old one.
        let url = t.url.borrow().clone();
        if let Some(v) = v { v.load(&url) }
        self.shell.redraw();
    }
    fn ask_fixed(&self, id: u32) {
        let Some(t) = self.tab(id).filter(|t| t.web() && t.fixing.take()) else { return };
        let most = app::fix(&t.host(), self.private) >= net::FIX_MAX;
        let mut acts: Vec<(&'static str, Act)> = vec![("Yes", Box::new(|_| {}))];
        if !most { acts.push(("Try more", Box::new(|w| w.fix()))) }
        acts.push(("Undo", Box::new(|w| w.unfix())));
        if most && crate::chat::offered() { acts.push(("Tell us", Box::new(|w| w.show_chat(true, "site")))) }
        self.ask(Ask { page: false,
            bar: None, title: "Does the page work now?".into(),
            sub: if most && t.view.borrow().as_ref().is_some_and(|v| v.tor()) { "Ads and trackers aren’t blocked on this site now. Tor stays on.\nIf it still doesn’t work, the site itself may be broken." }
                else if most { "Aphelion’s protection is off on this site now.\nIf it still doesn’t work, the site itself may be broken." } else { "Aphelion no longer changes this page, but still blocks ads." }.into(),
            acts, tab: Some(id), skip: None,
        });
    }

    /// A bank or a shop, open among everything else: maybe it should have a profile of its own. One question
    /// for each kind and at most one a day, and a no is never asked about again.
    fn offer(&self, t: &Tab) {
        if !plat::PROFILES || self.private || t.profile.get() != 0 || t.id != self.active.get() || !t.web() { return }
        let host = t.host();
        let Some(kind) = group::apart(&host) else { return };
        let (key, site, today) = (format!("offer:{}", kind.name), format!("offer:{host}"), pages::today().to_string());
        let old = profile::all().into_iter().find(|p| p.id != 0 && p.name == kind.name);
        let quiet = app::with(|a| { let s = a.store.borrow(); s.profile_of(&host).is_some() || s.get("offered").as_ref() == Some(&today) || s.get(if old.is_some() { &site } else { &key }).is_some() });
        if quiet { return }
        app::with(|a| a.store.borrow().set("offered", &today).ok());
        let (id, no) = (t.id, if old.is_some() { site } else { key });
        let (title, sub, yes) = match &old {
            None => (kind.ask.to_string(), "It gets its own logins, apart from everything else.".into(), kind.make),
            Some(p) => (format!("Open {host} in {}?", p.name), "It then always opens there, with that profile’s logins.".into(), kind.open),
        };
        self.ask(Ask { page: false, bar: None,
            title, sub,
            acts: vec![(yes, Box::new(move |w: &Rc<Win>| {
                let to = old.unwrap_or_else(|| profile::add(kind.name, kind.color, Route::Normal));
                profile::put(&host, Some(to.id));
                w.move_to(id, to.id);
            })), ("No thanks", Box::new(move |_| { app::with(|a| a.store.borrow().set(&no, "no").ok()); }))],
            tab: Some(id), skip: None,
        });
    }

    /// A form with a password was sent. Asks to save it once the password box is gone.
    fn login(&self, v: &View, x: &str) {
        let (Some(t), Ok([user, pass])) = (self.tab_of(v), serde_json::from_str::<[String; 2]>(x)) else { return };
        let Some(origin) = vault::origin(&v.url()) else { return };
        if self.private || pass.is_empty() || app::with(|a| !a.store.borrow().on("save_logins") || a.store.borrow().is_never(&origin)) { return }
        self.end_field();
        // The page didn't show the name: it was on the page before, or this is the only login you have here.
        let user = if user.is_empty() {
            let before = t.called.borrow().clone().filter(|c| vault::same_site(&c.0, &origin)).map(|c| c.1);
            before.or_else(|| match &vault::accounts(&origin)[..] { [one] => Some(one.clone()), _ => None }).unwrap_or_default()
        } else { user };
        // The one Aphelion made, now with the name you really chose. Nothing to ask.
        let made = t.made.borrow().clone().filter(|m| m.0 == origin && m.2 == pass);
        if let Some((_, was, _)) = made {
            let user = if user.is_empty() { was.clone() } else { user };
            match vault::save(&origin, &user, &pass) {
                Ok(()) => { if was != user && plat::secret(&origin, &was).as_deref() == Some(&pass) { vault::remove(&origin, &was) } }
                Err(e) => self.shell.tell("Couldn’t save the password", &e),
            }
            *t.made.borrow_mut() = Some((origin, user, pass));
            return self.shell.redraw();
        }
        *t.login.borrow_mut() = Some((origin, user, pass));
        let (me, id) = (self.me.clone(), t.id);
        // Some sites take their time to let you in, and don't load a new page for it.
        for after in [2.5, 6.0, 12.0, 25.0] { let me = me.clone(); plat::later(after, move || if let Some(w) = me.upgrade() { w.check_login(id) }) }
    }
    /// You are about to choose a password for a new account.
    fn new_pass(&self, v: &View) {
        let (Some(t), Some(origin)) = (self.tab_of(v).filter(|t| self.small_tab(t.id).is_none()), vault::origin(&v.url())) else { return };
        if self.private || app::with(|a| { let s = a.store.borrow(); !s.on("save_logins") || !s.on("strong") || s.is_never(&origin) }) { return }
        self.ask(Ask { page: false,
            bar: None, title: "Use a strong password?".into(), sub: format!("Aphelion makes one for {} and saves it.", host_of(&origin)),
            acts: vec![("Use it", Box::new(move |w| w.make_pass(&t, origin))), ("Not now", Box::new(|_| {}))], tab: self.tab_of(v).map(|t| t.id), skip: None,
        });
    }
    fn make_pass(&self, t: &Rc<Tab>, origin: String) {
        let (Some(v), me, id) = (t.view.borrow().clone(), self.me.clone(), t.id) else { return };
        v.js(&vault::strong_js(&origin, &vault::strong()), true, move |r| {
            let Some((w, t)) = me.upgrade().and_then(|w| w.tab(id).map(|t| (w, t))) else { return };
            let Some([user, pass]) = r.ok().and_then(|r| serde_json::from_value::<[String; 2]>(r).ok()).filter(|r| !r[1].is_empty()) else { return w.shell.tell("Couldn’t fill in a password", "Aphelion no longer found the field for it.") };
            // Saved at once, so it can't get lost. An older password for the same name stays until the new one is sent.
            if plat::secret(&origin, &user).is_none() { if let Err(e) = vault::save(&origin, &user, &pass) { w.shell.tell("Couldn’t save the password", &e) } }
            *t.made.borrow_mut() = Some((origin, user, pass));
            sound::done(Sound::Tick);
            w.shell.redraw();
        });
    }
    fn check_login(&self, id: u32) {
        let Some(t) = self.any_tab(id).filter(|t| t.login.borrow().is_some()) else { return };
        let Some(v) = t.view.borrow().clone() else { return };
        let me = self.me.clone();
        v.js(&vault::still_js(), true, move |r| {
            let Some((w, t)) = me.upgrade().and_then(|w| w.any_tab(id).map(|t| (w, t))).filter(|_| r == Ok(Value::Bool(false))) else { return };
            let l = t.login.take();
            if let Some(l) = l { w.offer_login(l) }
        });
    }
    /// The site, name and password of a login that worked: asks to save it, unless it is saved already.
    fn offer_login(&self, (origin, user, pass): (String, String, String)) {
        let old = plat::secret(&origin, &user);
        // It may be missing from the list, after starting over with an empty one.
        if old.as_deref() == Some(&pass) { app::with(|a| a.store.borrow().add_account(&origin, &user).ok()); return self.shell.redraw() }
        // Filled in from another part of the same site, so it is saved there.
        if old.is_none() && vault::offers(&origin).iter().any(|a| a.1 == user && plat::secret(&a.0, &a.1).as_deref() == Some(&pass)) { return }
        let o = origin.clone();
        self.ask(Ask { page: false,
            bar: None, title: format!("{} for {}?", if old.is_some() { "Update password" } else { "Save password" }, host_of(&origin)),
            sub: if user.is_empty() { format!("It is saved in {}.", plat::VAULT) } else { user.clone() },
            acts: vec![("Save", Box::new(move |w| {
                if let Err(e) = vault::save(&origin, &user, &pass) { w.shell.tell("Couldn’t save the password", &e) }
                w.shell.redraw();
            })), ("Not now", Box::new(|_| {})), ("Never for this site", Box::new(move |_| { app::with(|a| a.store.borrow().never_save(&o).ok()); }))],
            tab: None, skip: None,
        });
    }

    // ── music ──

    pub fn mute(&self, id: u32) {
        let Some(t) = self.tab(id) else { return };
        t.muted.set(!t.muted.get());
        sound::play(if t.muted.get() { Sound::Tock } else { Sound::Tick });
        plat::ext::changed(&t, What::Muted);
        if let Some(v) = t.view.borrow().clone() { v.set_muted(t.muted.get()) }
        self.media_changed();
    }
    fn media_message(&self, v: &View, x: &str) {
        let Some(t) = self.tab_of(v) else { return };
        let mut new: Option<Media> = serde_json::from_str(x).ok();
        if let Some(m) = &mut new {
            m.when = Some(std::time::Instant::now());
            for s in [&mut m.title, &mut m.artist] { *s = s.chars().take(140).collect() }
            if m.playing && !t.media.borrow().as_ref().is_some_and(|o| o.playing) { t.heard.set(app::tick()) }
            let same = t.art.borrow().as_ref().is_some_and(|a| a.0 == m.art);
            if !same {
                *t.art.borrow_mut() = None;
                if !self.private && !self.via_tor(&t) && m.art.starts_with("https:") {
                    let (me, id, url) = (self.me.clone(), t.id, m.art.clone());
                    plat::fetch_in(t.profile.get(), &m.art, move |d| if let (Some((w, t)), Some(d)) = (me.upgrade().and_then(|w| w.tab(id).map(|t| (w, t))), d.filter(|d| d.len() < 600_000)) {
                        *t.art.borrow_mut() = Some((url, d));
                        w.media_changed();
                    });
                }
            }
        }
        *t.media.borrow_mut() = new;
        self.media_changed();
    }
    /// Something started, stopped or was muted: redraw it everywhere it shows.
    pub fn media_changed(&self) {
        took!("media_changed");
        for w in app::windows() {
            w.shell.redraw();
            if w.player.get() {
                if app::now_playing(w.private).is_none() { w.show_player(false) } else { w.show(Float::Player) }
            }
            let js = format!("playing({})", app::playing_json(w.private));
            let homes: Vec<View> = w.tabs.borrow().iter().filter(|t| [HOME, JOURNEY].contains(&t.url.borrow().as_str())).filter_map(|t| t.view.borrow().clone()).collect();
            for v in homes { v.run(&js, false) }
        }
        crate::listen::look();
    }
    /// The journey through the song that plays, over the whole screen. `alone`: it begins by itself, and ends when you touch anything.
    pub fn journey(&self, alone: bool) {
        if self.private || self.locked.get() || app::now_playing(false).is_none() { return }
        self.close_panels(None);
        self.show_player(false);
        let old = self.tabs.borrow().iter().find(|t| *t.url.borrow() == JOURNEY).map(|t| t.id);
        if let Some(id) = old { return self.select(id) }
        self.alone.set(alone);
        self.before.set(self.active.get());
        self.new_tab(JOURNEY, true);
    }
    pub fn on_journey(&self) -> bool { self.current().is_some_and(|t| *t.url.borrow() == JOURNEY) }
    /// Back to where you were.
    pub fn end_journey(&self) {
        let Some(id) = self.tabs.borrow().iter().find(|t| *t.url.borrow() == JOURNEY).map(|t| t.id) else { return };
        if self.active.get() == id && self.tab(self.before.get()).is_some() { self.select(self.before.get()) }
        self.close_tab(id);
    }
    /// The journey's page fills the screen. On a Mac the page does so itself, the way a video does.
    pub fn fill_screen(&self, on: bool) {
        // A test stays in its own window, unless it is about this.
        #[cfg(feature = "drive")]
        if on && std::env::var_os("APHELION_FILL").is_none() { return }
        // Behind the lock screen nothing can fill it.
        if on && plat::away() && !(cfg!(feature = "drive") && std::env::var("APHELION_FILL").is_ok_and(|v| v == "locked")) { return }
        #[cfg(windows)]
        if on != self.filled.get() && (!on || !self.shell.is_full()) { self.filled.set(on); self.shell.fullscreen(on) }
        #[cfg(target_os = "macos")]
        if on && !self.filled.get() && self.current().is_some_and(|t| [JOURNEY, WRAPPED].contains(&t.url.borrow().as_str())) { if let Some(v) = self.web() { v.fill() } }
        #[cfg(target_os = "macos")]
        self.filled.set(on);
    }
    pub fn show_player(&self, on: bool) {
        if self.player.replace(on) == on { return }
        if on { self.close_panels(Some(Float::Player)); self.shell.take_keys() }
        self.show(Float::Player);
        crate::listen::look();
    }

    // ── private windows ──

    /// Turns Tor on or off for this private window. Both ways start over with an empty data store,
    /// so nothing connects what you did before with what you do after.
    pub fn set_tor(&self, on: bool) {
        if !self.private || self.tor.get() == on { return }
        if self.tabs.borrow().len() > 1 && !self.shell.ask(if on { "Turn on Tor?" } else { "Turn off Tor?" }, "This closes all tabs in this window and starts over.", if on { "Turn On" } else { "Turn Off" }) { return }
        self.empty(on, "Couldn’t turn on Tor");
    }
    /// Deletes everything from this private window and keeps it open. With Tor it also gets another route.
    pub fn start_over(&self) { if self.private { self.empty(self.tor.get(), "Couldn’t start over") } }
    fn empty(&self, tor: bool, failed: &str) {
        if let Err(e) = self.shell.fresh_data(tor) { return self.shell.tell(failed, &e) }
        self.close_smalls(|_| true);
        let old: Vec<u32> = self.tabs.borrow().iter().map(|t| t.id).collect();
        self.close_panels(None);
        if let Some(v) = self.chat.take() { v.close(&self.shell) }
        let was = crate::chat::way(self);
        self.tor.set(tor);
        if !tor { self.bare_pages.set(false) }
        crate::chat::private_gone(self, was);
        self.stopped.set(0);
        self.new_tab(HOME, true);
        for id in old { self.close_tab(id) }
        self.closed.borrow_mut().clear();
        self.perms.borrow_mut().clear();
        self.zooms.borrow_mut().clear();
        app::private_gone(self);
        // You are still in it, so what you copy from here on counts again.
        app::came(self);
    }
    /// For a new private window, before it has a page. False when Tor can't be used yet.
    pub fn begin_with_tor(&self) -> bool {
        let ok = self.shell.fresh_data(true);
        self.tor.set(ok.is_ok());
        ok.is_ok()
    }
    /// You left. Only when that is wanted, in Settings.
    pub fn lock(&self) { if app::pref_on("lock") { self.lock_now(); } }
    /// True when it is locked. A window that couldn't be opened again never is.
    pub fn lock_now(&self) -> bool {
        if !self.private || !plat::can_unlock() { return false }
        if self.locked.get() { return true }
        // The picture of a page would lie over the lock.
        self.end_trip();
        self.close_panels(None);
        self.find_bar(false);
        self.end_picks();
        self.shell.stop_typing();
        // A video in its own small window would stay in sight.
        for t in self.tabs.borrow().iter().filter(|t| t.video.get()) { if let Some(v) = &*t.view.borrow() { v.pop_out(Some(false)) } }
        self.locked.set(true);
        sound::play(Sound::Down);
        self.frames(|f| f.hide(true), None);
        self.shell.cover(true);
        true
    }
    pub fn unlock(&self) {
        if self.locked.replace(false) { sound::play(Sound::Up); self.shell.cover(false); self.frames(|f| f.hide(false), None) }
    }

    // ── developer tools ──

    pub fn dev(&self, panel: &str) {
        let Some(t) = self.current().filter(|t| !t.url.borrow().starts_with("aphelion:")) else { return self.shell.tell("Developer tools only work on websites", "Open a website first.") };
        let open = t.dev.borrow().clone();
        match open {
            Some(d) if panel.is_empty() => {
                t.dev.take();
                d.close(&self.shell);
                if t.device.take().is_some() { if let Some(v) = t.view.borrow().clone() { v.phone(false) } }
                if let Some(v) = t.view.borrow().clone() { v.agent(false) }
            }
            Some(d) => d.run(&format!("show({})", Value::from(panel)), false),
            None => {
                let d = self.shell.view(false, &profile::Profile::everyday());
                *t.dev.borrow_mut() = Some(d.clone());
                d.load(&format!("aphelion://dev#{panel}"));
                if let Some(v) = t.view.borrow().clone() { v.agent(true) }
            }
        }
        self.place();
    }
    fn dev_message(&self, t: &Rc<Tab>, a: &str, x: &str) {
        let (Some(v), Some(d)) = (t.view.borrow().clone(), t.dev.borrow().clone()) else { return };
        match a {
            "agent" => v.run(&format!("window.__apheliondev&&__apheliondev({x})"), false),
            "eval" => {
                let Ok([id, code]) = serde_json::from_str::<[String; 2]>(x) else { return };
                let wrap = if code.contains("await") { format!("__apheliondev.run({id},async($0,$,$$)=>(\n{code}\n));0") } else { format!("__apheliondev.run({id},($0,$,$$)=>(\n{code}\n));0") };
                v.run("window.__apheliondev&&__apheliondev({c:'typed'})", false);
                let (v2, d) = (v.clone(), d.clone());
                v.js(&wrap, false, move |r| if r.is_err() {
                    // Not one expression: run it as statements, like typing it in a script.
                    v2.js(&code, false, move |r| d.run(&format!("recv({})", match r { Ok(v) => json!({"k": "raw", "id": id, "v": v}), Err(e) => json!({"k": "raw", "id": id, "e": e}) }), false));
                });
            }
            "close" => self.dev(""),
            "dock" => { app::with(|a| a.store.borrow().set("dock", if app::is_right(&a.store.borrow()) { "bottom" } else { "right" }).ok()); self.place() }
            "reload" => v.reload(),
            "engine" => v.engine_tools(),
            "device" => {
                let size = serde_json::from_str::<(f64, f64, bool)>(x).ok();
                let phone = size.is_some_and(|s| s.2);
                t.device.set(size.map(|s| (s.0, s.1)));
                v.phone(phone);
                self.place();
            }
            "cookies" => { let d = d.clone(); v.cookies(move |c| d.run(&format!("recv({})", json!({"k": "cookies", "v": c})), false)) }
            "uncookie" => if let Ok([n, dom, p]) = serde_json::from_str::<[String; 3]>(x) { v.drop_cookie(&n, &dom, &p) },
            "copy" => plat::copy(x),
            _ => {}
        }
    }
}

/// Which tab is in front once `id` is closed. `all`: each tab and the one it was opened from. `was`: where you were when it opened.
/// Back to where you were; else on to the next one from the same page, then to that page, then to the one beside it.
fn after(all: &[(u32, u32)], id: u32, was: u32) -> Option<u32> {
    let i = all.iter().position(|t| t.0 == id)?;
    let (there, from) = (|n: u32| (n != 0 && n != id && all.iter().any(|t| t.0 == n)).then_some(n), all[i].1);
    let next = all.get(i + 1).map(|t| t.0);
    there(was)
        .or_else(|| next.filter(|_| from != 0 && all[i + 1].1 == from))
        .or_else(|| there(from))
        .or(next)
        .or_else(|| i.checked_sub(1).map(|i| all[i].0))
}

#[cfg(all(test, not(feature = "drive")))]
mod tests {
    #[test]
    fn closing_a_tab_goes_back_to_where_you_were() {
        use super::after;
        // 2 and 3 were opened from 1.
        let all = [(1, 0), (2, 1), (3, 1), (4, 0), (5, 0)];
        assert_eq!(after(&all, 2, 0), Some(3));
        assert_eq!(after(&all, 3, 0), Some(1));
        assert_eq!(after(&all, 5, 1), Some(1));
        assert_eq!(after(&all, 5, 0), Some(4));
        assert_eq!(after(&all, 4, 0), Some(5));
        assert_eq!(after(&all, 1, 0), Some(2));
        // Where it came from is gone, or it is the only one.
        assert_eq!(after(&[(2, 1), (4, 0)], 2, 1), Some(4));
        assert_eq!(after(&[(2, 1)], 2, 1), None);
        assert_eq!(after(&all, 9, 1), None);
    }
    #[test]
    fn normal_builds_offer_no_vpn() { assert!(!crate::net::vpn::offered() && crate::net::vpn::places().is_empty()) }
}
