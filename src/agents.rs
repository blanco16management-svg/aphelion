//! Pages for AI agents. `aphelion --mcp` has no window: it reads from one pipe what an agent wants, and answers in the
//! other. The pages open out of sight. It shares nothing with the browser you use: no logins, no cookies, no tabs. Only the
//! lists of ads and trackers are the same. This file knows what to do; `plat::agents` has the web engine.
use crate::mcp::{self, Ask, Call, Found, Page};
use crate::net;
use crate::plat::{agents as engine, later};
use serde_json::Value;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::{Rc, Weak};
use std::time::Instant;

/// How many pages load at the same time, and how many stay ready for the next ones.
const AT_ONCE: usize = 6;
const READY: usize = 4;
/// Seconds: for one page, for one that a search opens by itself, and until everything is put away when nobody asks.
const LONG: f64 = 15.0;
const SHORT: f64 = 9.0;
const REST: f64 = 300.0;
const MOVES_JS: &str = "((d,b)=>[d.readyState,b?b.getElementsByTagName('*').length:0,b?b.textContent.length:0])(document,document.body)";
const NOT_PUBLIC: &str = "it is on this computer or its own network. Agents only get public websites.";
const WALL: &str = "the site wants to check that a person is there. Aphelion doesn't get around that; another page may have the same.";
type Heard<T> = Box<dyn FnOnce(Result<T, String>)>;
#[derive(Clone, Copy, PartialEq)]
enum Kind { Search, Read { links: bool } }
struct Job { url: String, kind: Kind, limit: f64, then: Heard<Value> }
/// The pages, and what waits for them.
#[derive(Default)]
struct Crew {
    /// The engine runs, and it was asked to.
    ready: Cell<bool>,
    begun: Cell<bool>,
    queue: RefCell<VecDeque<Job>>,
    all: RefCell<HashMap<u32, Rc<Tab>>>,
    free: RefCell<Vec<Rc<Tab>>>,
    /// Pages on their way, and pages at work.
    coming: Cell<usize>,
    out: Cell<usize>,
    /// Read a moment ago. Agents often come back for the rest.
    kept: RefCell<HashMap<(String, bool), (Instant, Page)>>,
    /// Requests an answer is still wanted for.
    asked: RefCell<HashSet<(u32, String)>>,
    last: Cell<Option<Instant>>,
}
thread_local!(static CREW: Crew = Crew::default());

pub fn host(u: &str) -> String { url::Url::parse(u).ok().and_then(|u| u.host_str().map(String::from)).unwrap_or_default() }

// ── what agents ask ──

/// One line from an agent. `from`: which one, where several can talk at once.
pub fn hear(from: u32, line: &str) {
    match mcp::hear(line) {
        Ask::Nothing => {}
        Ask::Say(v) => engine::say(from, &v),
        Ask::Drop(id) => CREW.with(|c| { c.asked.borrow_mut().remove(&(from, id.to_string())); }),
        Ask::Work { id, new, call } => {
            let key = (from, id.to_string());
            CREW.with(|c| { c.asked.borrow_mut().insert(key.clone()); c.last.set(Some(Instant::now())) });
            work(call, move |r| {
                if CREW.with(|c| c.asked.borrow_mut().remove(&key)) { engine::say(from, &mcp::done(&id, new, r)) }
                CREW.with(|c| c.last.set(Some(Instant::now())));
                later(REST + 1.0, rest);
            });
        }
    }
}
/// An agent has left: nobody waits for its answers.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn left(from: u32) { CREW.with(|c| c.asked.borrow_mut().retain(|k| k.0 != from)) }
/// Nobody asked for a while, so the engine goes and its memory with it. The next question starts it again.
fn rest() { if CREW.with(|c| c.asked.borrow().is_empty() && c.last.get().is_some_and(|t| t.elapsed().as_secs_f64() >= REST)) { close() } }
pub fn close() {
    CREW.with(|c| {
        for t in c.all.take().into_values() { t.page.close() }
        c.free.take(); c.kept.take();
        c.ready.set(false); c.begun.set(false); c.out.set(0); c.coming.set(0);
    });
    engine::put_away();
}

// ── searching and reading ──

fn work(call: Call, done: impl FnOnce(Result<String, String>) + 'static) {
    match call {
        Call::Read { urls, find, from, max, links } => read_all(urls, links, LONG, move |all| done(mcp::pages(&all, &find, from, max))),
        Call::Search { words, count, read, since, max } => search(words.clone(), since, false, Box::new(move |r| match r {
            Err(e) => done(Err(e)),
            Ok((by, mut found)) => {
                found.truncate(count);
                let first = found.iter().take(read).map(|f| f.url.clone()).collect();
                read_all(first, false, SHORT, move |all| done(Ok(mcp::results(&words, by, &found, &all.into_iter().map(|p| p.1).enumerate().collect::<Vec<_>>(), max))));
            }
        })),
    }
}
/// Asks DuckDuckGo, and Bing when that doesn't work. Neither learns who you are.
fn search(words: String, since: Option<char>, again: bool, then: Heard<(&'static str, Vec<Found>)>) {
    let q: String = url::form_urlencoded::byte_serialize(words.as_bytes()).collect();
    let (by, url) = if again {
        ("Bing", format!("https://www.bing.com/search?q={q}{}", match since { Some('d') => "&filters=ex1%3a%22ez1%22", Some('w') => "&filters=ex1%3a%22ez2%22", Some('m') => "&filters=ex1%3a%22ez3%22", _ => "" }))
    } else { ("DuckDuckGo", format!("https://html.duckduckgo.com/html/?q={q}{}", since.map(|c| format!("&df={c}")).unwrap_or_default())) };
    open(Job { url, kind: Kind::Search, limit: SHORT, then: Box::new(move |r| {
        let list = |v: &Value| v["r"].as_array().map(|l| l.iter().map(|r| {
            let s = |i: usize| r[i].as_str().unwrap_or("").to_string();
            Found { title: s(0), url: net::clean(&s(1)).unwrap_or(s(1)), about: s(2) }
        }).collect::<Vec<_>>()).unwrap_or_default();
        match r {
            Ok(v) if !list(&v).is_empty() || v["none"] == true => then(Ok((by, list(&v)))),
            _ if !again => search(words, since, true, then),
            Ok(_) => then(Err("The search engines didn't answer with results. Try again in a moment, or `read` an address you know.".into())),
            Err(e) => then(Err(format!("Couldn't search: {e}"))),
        }
    }) });
}
type Answers = Vec<(String, Result<Page, String>)>;
/// All at the same time. The answers are in the order that was asked.
fn read_all(urls: Vec<String>, links: bool, limit: f64, then: impl FnOnce(Answers) + 'static) {
    if urls.is_empty() { return then(vec![]) }
    let all = Rc::new(RefCell::new(urls.iter().map(|u| (u.clone(), None)).collect::<Vec<_>>()));
    let then = Rc::new(Cell::new(Some(then)));
    for (i, u) in urls.into_iter().enumerate() {
        let (all, then) = (all.clone(), then.clone());
        read(u, links, limit, Box::new(move |r| {
            all.borrow_mut()[i].1 = Some(r);
            let whole = all.borrow().iter().all(|p| p.1.is_some());
            if whole && let Some(f) = then.take() { f(all.take().into_iter().filter_map(|(u, r)| Some((u, r?))).collect()) }
        }));
    }
}
fn read(url: String, links: bool, limit: f64, then: Heard<Page>) {
    let Ok(mut u) = url::Url::parse(&url) else { return then(Err("that isn't an address.".into())) };
    if !matches!(u.scheme(), "http" | "https") || !u.username().is_empty() || u.password().is_some() { return then(Err("only addresses that begin with https:// or http:// work.".into())) }
    if net::is_local(u.host_str().unwrap_or("")) { return then(Err(NOT_PUBLIC.into())) }
    // Some sites keep a whole address behind the #.
    if !u.fragment().is_some_and(|f| f.starts_with('/') || f.starts_with('!')) { u.set_fragment(None) }
    let url = net::clean(u.as_str()).unwrap_or(u.into());
    let key = (url.clone(), links);
    if let Some(p) = CREW.with(|c| c.kept.borrow().get(&key).filter(|k| k.0.elapsed().as_secs_f64() < REST).map(|k| k.1.clone())) { return later(0.0, move || then(Ok(p))) }
    open(Job { url, kind: Kind::Read { links }, limit, then: Box::new(move |r| {
        let v = match r { Ok(v) => v, Err(e) => return then(Err(e)) };
        let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
        let (what, text) = (s("k"), s("x"));
        if what == "application/pdf" { return then(Err("it is a PDF. Aphelion only reads web pages for agents.".into())) }
        if ["image/", "video/", "audio/"].iter().any(|k| what.starts_with(k)) { return then(Err(format!("it is a file ({what}), not a page."))) }
        if v["w"] == true { return then(Err(WALL.into())) }
        // The engine's own page, because the server sent none.
        if s("u").starts_with("chrome-error:") { return then(Err(format!("the server answered with error {}.", v["code"]))) }
        let mut note = vec![];
        if let Some(n) = v["code"].as_i64().filter(|n| *n >= 400) { note.push(format!("The server answered with error {n}.")) }
        if v["late"] == true { note.push("It hadn't finished loading, so something may be missing.".into()) }
        let p = Page { url: s("u"), title: s("t"), date: s("d"), text, note: note.join(" ") };
        if note.is_empty() {
            CREW.with(|c| {
                let mut k = c.kept.borrow_mut();
                k.retain(|_, p| p.0.elapsed().as_secs_f64() < REST);
                if k.len() < 60 { k.insert(key, (Instant::now(), p.clone())); }
            })
        }
        then(Ok(p))
    }) });
}

// ── the engine ──

fn open(job: Job) { CREW.with(|c| c.queue.borrow_mut().push_back(job)); pump() }
/// Gives waiting work to free pages, and makes more of them while there is too much of it.
fn pump() {
    CREW.with(|c| {
        if c.queue.borrow().is_empty() { return }
        if !c.ready.get() { if !c.begun.replace(true) { engine::begin() } return }
        while c.out.get() < AT_ONCE && !c.queue.borrow().is_empty() {
            let Some(t) = c.free.borrow_mut().pop() else { break };
            let job = c.queue.borrow_mut().pop_front();
            c.out.set(c.out.get() + 1);
            if let Some(j) = job { t.go(j) }
        }
        while c.coming.get() < c.queue.borrow().len() && c.coming.get() + c.out.get() < AT_ONCE {
            c.coming.set(c.coming.get() + 1);
            if let Err(e) = engine::make() { c.coming.set(c.coming.get() - 1); return fail(&e) }
        }
    })
}
/// Without an engine nothing can be answered.
pub fn fail(why: &str) {
    let all = CREW.with(|c| { c.begun.set(c.ready.get()); c.queue.take() });
    for j in all { (j.then)(Err(format!("Aphelion's web engine didn't start: {why}"))) }
}
/// The engine runs.
pub fn ready() { CREW.with(|c| c.ready.set(true)); pump() }
/// Whether what is only ready now is still wanted.
pub fn wanted() -> bool { CREW.with(|c| c.begun.get()) }
/// A page that was asked for with `engine::make` is there, or isn't.
pub fn made(t: Result<Rc<Tab>, String>) {
    CREW.with(|c| c.coming.set(c.coming.get().saturating_sub(1)));
    match t {
        Ok(t) => { CREW.with(|c| { c.all.borrow_mut().insert(t.id, t.clone()); c.free.borrow_mut().push(t) }); pump() }
        Err(e) => fail(&e),
    }
}

// ── a page ──

pub struct Tab {
    id: u32,
    pub page: engine::Page,
    job: RefCell<Option<Job>>,
    /// Counts the jobs, so whatever still comes for an old one is known.
    run: Cell<u32>,
    pub nav: Cell<u64>,
    pub url: RefCell<String>,
    began: Cell<Instant>,
    loaded: Cell<Option<Instant>>,
    pub code: Cell<i32>,
    /// What it looked like last time, and how often it was the same.
    was: RefCell<(Value, u32)>,
    asking: Cell<bool>,
    /// The best answer so far, and one that only waits for `checks`.
    best: RefCell<Option<Value>>,
    held: RefCell<Option<Value>>,
    /// The sites it went through, and how many of those are still being looked up.
    hosts: RefCell<HashSet<String>>,
    checks: Cell<u32>,
    /// The address without a secure connection, when the secure one is tried first.
    plain: RefCell<Option<String>>,
    /// Data the page has asked for and doesn't have yet.
    pub calls: RefCell<HashSet<String>>,
}
impl Tab {
    pub fn new(page: engine::Page) -> Rc<Tab> {
        Rc::new(Tab {
            id: crate::app::next_id(), page, job: RefCell::default(), run: Cell::new(0), nav: Cell::new(0), url: RefCell::default(), began: Cell::new(Instant::now()), loaded: Cell::new(None), code: Cell::new(0),
            was: RefCell::default(), asking: Cell::new(false), best: RefCell::default(), held: RefCell::default(), hosts: RefCell::default(), checks: Cell::new(0), plain: RefCell::default(), calls: RefCell::default(),
        })
    }
    pub fn busy(&self) -> bool { self.job.borrow().is_some() }

    fn go(self: &Rc<Self>, job: Job) {
        self.run.set(self.run.get() + 1);
        self.best.take(); self.held.take(); self.was.take(); self.hosts.take(); self.calls.take();
        self.began.set(Instant::now()); self.loaded.set(None); self.code.set(0); self.checks.set(0); self.asking.set(false);
        let safe = net::secure(&job.url);
        let url = safe.clone().unwrap_or_else(|| job.url.clone());
        *self.plain.borrow_mut() = safe.map(|_| job.url.clone());
        let limit = job.limit;
        *self.job.borrow_mut() = Some(job);
        self.after(limit, |t| {
            // Whatever is there by now is better than nothing. A page that is stuck doesn't answer that either.
            if t.best.borrow().is_some() { return t.late() }
            t.asking.set(false);
            t.look(true);
            t.after(1.2, |t| t.late());
        });
        if let Err(e) = self.page.go(&url) { self.end(Err(format!("it didn't open: {e}"))) }
    }
    fn late(self: &Rc<Self>) {
        // Its name may still be being looked up. Without that nothing is handed over.
        if self.checks.get() > 0 { self.checks.set(0); return self.end(Err("it took too long.".into())) }
        let best = self.best.take();
        self.end(match best { Some(mut v) => { v["late"] = true.into(); Ok(v) } None => Err("it took too long.".into()) })
    }
    /// Only when it still works on the same thing.
    fn after(self: &Rc<Self>, secs: f64, f: impl FnOnce(&Rc<Tab>) + 'static) {
        let (me, run): (Weak<Tab>, u32) = (Rc::downgrade(self), self.run.get());
        later(secs, move || if let Some(t) = me.upgrade().filter(|t| t.run.get() == run && t.job.borrow().is_some()) { f(&t) });
    }

    /// It goes to another address. Whether it may. `nav` tells this journey from the others.
    pub fn starting(self: &Rc<Self>, url: String, nav: u64) -> bool {
        if !self.busy() { return true }
        // Pages that want to open another program stay where they are.
        if !url.starts_with("https://") && !url.starts_with("http://") { return false }
        let host = host(&url);
        if net::is_local(&host) { self.end(Err(NOT_PUBLIC.into())); return false }
        self.nav.set(nav);
        *self.url.borrow_mut() = url;
        self.loaded.set(None); self.was.take(); self.calls.take(); self.best.take(); self.held.take(); self.asking.set(false);
        if !self.hosts.borrow_mut().insert(host.clone()) { return true }
        // A public name can lead to your own network. Nothing is handed over before that is known.
        self.checks.set(self.checks.get() + 1);
        let (id, run) = (self.id, self.run.get());
        std::thread::spawn(move || {
            let own = std::net::ToSocketAddrs::to_socket_addrs(&(host.trim_matches(['[', ']']), 443)).is_ok_and(|mut l| l.any(|a| net::is_private(a.ip())));
            engine::on_main(move || {
                let Some(t) = CREW.with(|c| c.all.borrow().get(&id).cloned()).filter(|t| t.run.get() == run) else { return };
                t.checks.set(t.checks.get().saturating_sub(1));
                if own { return t.end(Err(NOT_PUBLIC.into())) }
                if t.checks.get() == 0 { let v = t.held.take(); if let Some(v) = v { t.end(Ok(v)) } }
            });
        });
        true
    }
    /// Everything of it is there.
    pub fn loaded(self: &Rc<Self>) {
        if !self.busy() { return }
        self.loaded.set(Some(Instant::now()));
        self.look(false)
    }
    /// It didn't open. Without a secure connection it may.
    pub fn failed(self: &Rc<Self>, why: &str) {
        if !self.busy() { return }
        let plain = self.plain.take();
        if let Some(p) = plain { let _ = self.page.go(&p); return }
        self.end(Err(why.into()))
    }

    /// `whole`: reads the page. Otherwise it only looks whether anything still changes, which costs nothing.
    pub fn look(self: &Rc<Self>, whole: bool) {
        let Some(kind) = self.job.borrow().as_ref().map(|j| j.kind) else { return };
        if self.held.borrow().is_some() || self.asking.replace(true) { return }
        let js = match kind { Kind::Search => crate::pages::FOUND_JS.into(), Kind::Read { links } if whole => crate::pages::markdown_js(links), _ => MOVES_JS.into() };
        let (me, run, nav) = (Rc::downgrade(self), self.run.get(), self.nav.get());
        let sent = self.page.run(&js, Box::new(move |v| if let Some(t) = me.upgrade().filter(|t| t.run.get() == run && t.nav.get() == nav && t.busy()) { t.asking.set(false); t.saw(kind, whole, v) }));
        if !sent { self.asking.set(false) }
    }
    fn saw(self: &Rc<Self>, kind: Kind, whole: bool, v: Value) {
        // Seconds since everything had come, and since it was asked for.
        let (done, all) = (self.loaded.get().map_or(-1.0, |t| t.elapsed().as_secs_f64()), self.began.get().elapsed().as_secs_f64());
        let again = || self.after(0.1, |t| t.look(false));
        if kind == Kind::Search {
            let found = v["r"].as_array().is_some_and(|l| !l.is_empty());
            return if v["none"] == true || v["w"] == true || found && v["s"] != "loading" || done > 1.5 { self.end(Ok(v)) } else { again() };
        }
        if whole {
            let (n, wall) = (v["x"].as_str().map_or(0, str::len), v["w"] == true);
            // The check for robots is for agents too, so there is no point in waiting for it.
            if wall { return self.end(Ok(v)) }
            // An article is whole as soon as it is there. Short pages often still fill up.
            let settled = !self.was.borrow().0.is_null();
            if cfg!(feature = "drive") { eprintln!("{all:.2} s, loaded {done:.2}: {n} letters, article {}, wall {wall}, waits for {}", v["a"], self.calls.borrow().len()) }
            let error = self.code.get() >= 400 && done >= 0.0 || v["u"].as_str().is_some_and(|u| u.starts_with("chrome-error:"));
            if v["a"] == true || settled && (n >= 400 || error) || done > 2.5 { return self.end(Ok(v)) }
            if n > 0 { *self.best.borrow_mut() = Some(v) }
            self.was.borrow_mut().1 = 0;
            return again();
        }
        // A clock or a counter that runs is not a page that still grows.
        let near = |a: &Value, b: &Value| { let (a, b) = (a.as_f64().unwrap_or(-9e9), b.as_f64().unwrap_or(0.0)); (a - b).abs() <= b * 0.01 };
        let same = { let mut w = self.was.borrow_mut(); if w.0[0] == v[0] && near(&w.0[1], &v[1]) && near(&w.0[2], &v[2]) { w.1 += 1 } else { *w = (v, 0) } w.1 };
        // Nothing moves any more: everything has come, or it takes suspiciously long.
        if same >= 2 && done >= 0.0 && (self.calls.borrow().is_empty() || done > 1.5) || same >= 6 && all > 3.0 || done > 3.0 { self.look(true) } else { again() }
    }
    pub fn end(self: &Rc<Self>, r: Result<Value, String>) {
        if self.job.borrow().is_none() { return }
        let r = r.map(|mut v| { if v.is_object() { v["code"] = self.code.get().into() } v });
        if let (Ok(v), true) = (&r, self.checks.get() > 0) { *self.held.borrow_mut() = Some(v.clone()); return }
        let Some(job) = self.job.take() else { return };
        self.run.set(self.run.get() + 1);
        CREW.with(|c| {
            c.out.set(c.out.get().saturating_sub(1));
            if c.free.borrow().len() < READY || !c.queue.borrow().is_empty() {
                // So it stops working.
                self.page.stop();
                c.free.borrow_mut().push(self.clone());
            } else {
                c.all.borrow_mut().remove(&self.id);
                // Not from inside one of its own events.
                let me = self.clone();
                later(0.0, move || me.page.close());
            }
        });
        (job.then)(r);
        pump()
    }
}
/// The whole engine crashed. What was asked is answered, and the next question starts a new one.
#[cfg(windows)]
pub fn gone() {
    let at_work: Vec<Job> = CREW.with(|c| {
        let all = c.all.take();
        c.free.take(); c.ready.set(false);
        c.begun.set(false); c.out.set(0); c.coming.set(0);
        all.into_values().filter_map(|t| t.job.take()).collect()
    });
    engine::put_away();
    for j in at_work { (j.then)(Err("the web engine stopped. Try again.".into())) }
    later(0.3, pump);
}
