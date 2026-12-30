//! What WebKitGTK may load: the lists of ads and trackers, the guard for Tor, and the smaller rules. WebKit turns them into a form of
//! its own and keeps that in a file.
use super::{beside, on_main, ways};
use crate::app::{self, with};
use crate::{block, net, tor, webkit};
use gtk4::{gio, glib};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{Arc, OnceLock};
use webkit6::{UserContentFilter, UserContentFilterStore};

pub const GUARD: &str = "guard";
/// Keeps websites away from your own network, except the ones that are in it themselves.
pub const LOCAL: &str = "local";
/// The same without that exception, for everything that goes through Tor.
pub const HOME: &str = "home";
/// Turns the address of a page into the secure one on its way out. WebKitGTK doesn't tell a page from a frame in it, but its rules do.
pub const HTTPS: &str = "https";
/// What knows about single addresses, beside WebKit's own lists.
const ENGINE: &str = "engine";
/// What stops ads and trackers, in the parts WebKit prepares side by side.
pub const BLOCK: [&str; webkit::PARTS] = ["block-0", "block-1"];
const HTTPS_RULES: &str = r#"[{"trigger":{"url-filter":"^http://","resource-type":["document"],"load-context":["top-frame"]},"action":{"type":"make-https"}}]"#;
/// An AI agent reads. It needs no pictures, no sound, and nothing of what stands in frames.
const AGENT_RULES: &str = r#"[{"trigger":{"url-filter":".*","resource-type":["image","media","font","ping"]},"action":{"type":"block"}},{"trigger":{"url-filter":".*","resource-type":["document"],"load-context":["child-frame"]},"action":{"type":"block"}}]"#;

/// A harmless script in the place of one that is stopped: WebKitGTK can't do that, so the script is only stopped.
const NOTHING: fn(&str) -> Option<String> = |_| None;

#[derive(Default)]
pub struct Rules {
    engine: RefCell<Option<adblock::Engine>>,
    all: RefCell<HashMap<&'static str, UserContentFilter>>,
    /// The ones no page may go without that aren't in yet.
    left: RefCell<Vec<&'static str>>,
    turn: Cell<u32>,
    came_of: RefCell<HashMap<&'static str, u32>>,
}
fn rules<T>(f: impl FnOnce(&Rules) -> T) -> T { with(|a| f(&a.plat.rules)) }
thread_local!(static STORE: UserContentFilterStore = UserContentFilterStore::new(&crate::store::data_dir().join("rules").to_string_lossy()));

pub fn get(name: &str) -> Option<UserContentFilter> { rules(|r| r.all.borrow().get(name).cloned()) }
pub fn guarded() -> bool { rules(|r| r.all.borrow().contains_key(GUARD)) }
#[cfg(feature = "drive")]
pub fn count() -> usize { rules(|r| r.all.borrow().len()) }
pub fn engine<T>(f: impl FnOnce(&adblock::Engine) -> T) -> Option<T> { rules(|r| r.engine.borrow().as_ref().map(f)) }

fn local_rules(all: bool) -> String {
    let at = net::local_filters();
    serde_json::Value::from(at.iter().map(|f| {
        let mut when = serde_json::json!({"url-filter": f});
        if !all { when["unless-top-url"] = at.iter().map(|f| f.to_string()).collect() }
        serde_json::json!({"trigger": when, "action": {"type": "block"}})
    }).collect::<Vec<_>>()).to_string()
}
fn named(name: &str, text: &str) -> String { format!("{name}-{}", block::version(text)) }
fn blocker(texts: &[String], strict: bool) -> String { format!("{}-{}-{}", block::version(&texts.concat()), webkit::VERSION, if strict { "strict" } else { "standard" }) }
pub fn load_rules() {
    let small: [(&'static str, String); 4] = [(GUARD, tor::GUARD_RULES.into()), (LOCAL, local_rules(false)), (HOME, local_rules(true)), (HTTPS, HTTPS_RULES.into())];
    // And one for what a page is told to hide.
    rules(|r| r.left.replace(small.iter().map(|x| x.0).chain(BLOCK).chain([ENGINE]).collect()));
    let mut current = vec![named("agent", AGENT_RULES)];
    for (name, text) in small {
        let id = named(name, &text);
        current.push(id.clone());
        find(name, 0, id, move || text);
    }
    load_blocker(current);
}
/// The big ones, in the way that is chosen in Settings. Also when that changes: pages keep the old ones until the new ones are there.
fn load_blocker(mut current: Vec<String>) {
    let strict = block::strict();
    let turn = rules(|r| { r.turn.set(r.turn.get() + 1); r.turn.get() });
    std::thread::spawn(move || {
        let texts = Arc::new(block::texts());
        let mark = blocker(&texts, strict);
        let all = texts.clone();
        on_main(move || {
            // The parts come out of the lists together.
            let made: Arc<OnceLock<[String; webkit::PARTS]>> = Default::default();
            for (i, name) in BLOCK.into_iter().enumerate() {
                let (id, made, texts) = (format!("{name}-{mark}"), made.clone(), all.clone());
                current.push(id.clone());
                find(name, turn, id, move || made.get_or_init(|| webkit::lists(&texts, strict, NOTHING))[i].clone());
            }
            if current.len() > BLOCK.len() { drop_old(current) }
        });
        let (e, js) = (block::load(&texts, true), block::fixes_js(&texts));
        on_main(move || {
            if newest(ENGINE, turn) {
                rules(|r| *r.engine.borrow_mut() = Some(e));
                app::got_fixes(js);
                super::mark("blocker");
            }
            loaded(ENGINE);
        });
    });
}
pub fn blocking_changed() { load_blocker(vec![]) }
/// New lists have come. They count at once.
pub fn lists_changed() { load_blocker(vec![]) }
fn newest(name: &'static str, turn: u32) -> bool { rules(|r| { let mut l = r.came_of.borrow_mut(); let at = l.entry(name).or_default(); let new = turn >= *at; if new { *at = turn } new }) }

/// The copy WebKit has kept, or a new one from what `text` gives. It turns the text around in a process of its own.
fn find(name: &'static str, turn: u32, id: String, text: impl FnOnce() -> String + Send + 'static) {
    let store = STORE.with(Clone::clone);
    let own = id.clone();
    store.load(&id, gio::Cancellable::NONE, move |r| {
        if let Ok(f) = r { return take(name, turn, Some(f)) }
        beside(text, move |t| STORE.with(Clone::clone).save(&own.clone(), &glib::Bytes::from_owned(t), gio::Cancellable::NONE, move |r| {
            if let Err(e) = &r { eprintln!("aphelion: list {own} failed: {e}") }
            take(name, turn, r.ok())
        }));
    });
}
fn take(name: &'static str, turn: u32, f: Option<UserContentFilter>) {
    if let Some(f) = f.filter(|_| newest(name, turn)) {
        rules(|r| r.all.borrow_mut().insert(name, f.clone()));
        for w in app::windows() {
            for v in w.tabs.borrow().iter().filter_map(|t| t.view.borrow().clone()).filter(|v| v.wants(name)) { v.swap_list(name, &f) }
        }
        if name == GUARD { ways::release() }
    }
    loaded(name)
}
/// The lists for AI agents, in a process of its own that has nothing else of Aphelion.
pub fn for_agents(done: impl FnOnce(Vec<UserContentFilter>) + 'static) {
    let strict = block::strict();
    beside(move || { let t = block::texts(); let mark = blocker(&t, strict); (t, mark) }, move |(texts, mark)| {
        let texts = Arc::new(texts);
        let mut want: Vec<(String, Box<dyn FnOnce() -> String + Send>)> = vec![(named("agent", AGENT_RULES), Box::new(|| AGENT_RULES.into())), (named(HOME, &local_rules(true)), Box::new(|| local_rules(true)))];
        for (i, name) in BLOCK.into_iter().enumerate() { let t = texts.clone(); want.push((format!("{name}-{mark}"), Box::new(move || webkit::lists(&t, strict, NOTHING)[i].clone()))) }
        let (n, got, done) = (want.len(), Rc::new(RefCell::new(vec![])), Rc::new(Cell::new(Some(done))));
        let one = move |f: Option<UserContentFilter>| { got.borrow_mut().push(f); if got.borrow().len() == n && let Some(d) = done.take() { d(got.take().into_iter().flatten().collect()) } };
        for (id, text) in want {
            let (own, one) = (id.clone(), one.clone());
            STORE.with(Clone::clone).load(&id, gio::Cancellable::NONE, move |r| match r {
                Ok(f) => one(Some(f)),
                Err(_) => beside(text, move |t| STORE.with(Clone::clone).save(&own, &glib::Bytes::from_owned(t), gio::Cancellable::NONE, move |r| one(r.ok()))),
            });
        }
    });
}
/// Pages may open once the last one is in.
fn loaded(name: &str) {
    let last = rules(|r| { let mut l = r.left.borrow_mut(); let some = !l.is_empty(); l.retain(|n| *n != name); some && l.is_empty() });
    if last { super::mark("rules"); app::ready() }
}
/// Copies of older lists, and halves of one that WebKit was writing when Aphelion quit.
fn drop_old(current: Vec<String>) {
    let dir = crate::store::data_dir().join("rules");
    std::thread::spawn(move || for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = f.file_name().to_string_lossy().into_owned();
        if current.iter().any(|c| name.ends_with(c.as_str())) { continue }
        // Another one may be on its way right now.
        let old = f.metadata().is_ok_and(|m| m.is_file() && m.modified().ok().and_then(|t| t.elapsed().ok()).is_some_and(|t| t.as_secs() > 3600));
        if old && name.starts_with("ContentRuleList") { let _ = std::fs::remove_file(f.path()); }
    });
}
