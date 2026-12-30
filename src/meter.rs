//! The speed test, and finding out where it stops when a page doesn't come. Both only when there is a reason:
//! the test when you press Start, the check when a page couldn't be opened.
use crate::app::{self, with};
use crate::plat::{View, beside, later};
use crate::store::now;
use crate::net;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

pub const PAGE: &str = "aphelion://speed";
/// Who sends and takes the test files. Apple's servers are the ones a Mac measures with itself (`networkQuality`); they are
/// close by almost everywhere and send without an end. Cloudflare's stop answering after a few tests in a row.
struct Server { host: &'static str, down: &'static str, up: &'static str, send: usize }
const SERVERS: [Server; 2] = [
    Server { host: "mensura.cdn-apple.com", down: "/api/v1/gm/large", up: "/api/v1/gm/slurp", send: 200_000_000 },
    Server { host: "speed.cloudflare.com", down: "/__down?bytes=25000000", up: "/__up", send: 10_000_000 },
];
/// How many tests are remembered.
const KEPT: usize = 60;
const SILENT: &str = "The test server isn’t answering. Check that you are connected.";
const REFUSED: &str = "The test server needs a short break. Try again in a few minutes.";

// ── what the page shows ──

/// Speeds in megabits per second, the delay in milliseconds.
#[derive(Default)]
struct State { round: u32, phase: &'static str, now: f64, delay: f64, down: f64, up: f64, why: &'static str, first: usize }
thread_local!(static STATE: RefCell<State> = RefCell::new(State { phase: "ready", ..Default::default() }));
fn change<T>(f: impl FnOnce(&mut State) -> T) -> T { STATE.with(|s| f(&mut s.borrow_mut())) }

/// When, down, up and delay of the tests before, the last one first.
fn past() -> Vec<[f64; 4]> { with(|a| a.store.borrow().get("speeds")).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default() }
fn keep(l: &[[f64; 4]]) { with(|a| a.store.borrow().set("speeds", &json!(l).to_string()).ok()); }
pub fn look() -> Value {
    let mut v = change(|s| json!({"phase": s.phase, "now": s.now, "delay": s.delay, "down": s.down, "up": s.up, "why": s.why, "words": if s.phase == "done" { words(s.down, s.up, s.delay) } else { "" }}));
    if !matches!(v["phase"].as_str(), Some("delay" | "down" | "up")) { v["past"] = json!(past()) }
    v["tune"] = crate::faster::look();
    v
}
/// Tells every open speed test. False when there is none any more.
pub fn tell() -> bool {
    let js = format!("window.meter?.({})", look());
    let pages: Vec<View> = app::windows().iter().filter(|w| !w.private).flat_map(|w| w.tabs.borrow().iter().filter(|t| t.url.borrow().starts_with(PAGE)).filter_map(|t| t.view.borrow().clone()).collect::<Vec<_>>()).collect();
    for v in &pages { v.run(&js, false) }
    !pages.is_empty()
}
/// From the page.
pub fn asked(what: &str) {
    match what {
        "start" => { crate::faster::clear(); return start() }
        "optimize" => return optimize(),
        w if w.starts_with("press ") => return crate::faster::pressed(&w[6..]),
        "stop" => { crate::faster::clear(); change(|s| { s.round += 1; s.phase = "ready"; s.now = 0.0 }) }
        "clear" => keep(&[]),
        when => if let Ok(t) = when.parse::<f64>() { let mut l = past(); l.retain(|p| p[0] != t); keep(&l) },
    }
    tell();
}
/// Repairs what can be repaired, and measures again.
fn optimize() {
    let Some(was) = change(|s| (s.phase == "done").then(|| { s.phase = "tune"; [s.down, s.up, s.delay] })) else { return };
    crate::faster::start(was, |go| if go && tell() { start() });
    tell();
}
fn start() {
    let round = change(|s| { *s = State { round: s.round + 1, phase: "delay", ..Default::default() }; s.round });
    tell();
    beside(delays, move |d| if change(|s| s.round) == round { match d { Some((first, d)) => { change(|s| { s.delay = d; s.first = first }); measure(round, false) } None => fail(SILENT) } });
}
fn fail(why: &'static str) { change(|s| { s.phase = "failed"; s.now = 0.0; s.why = why }); tell(); }

fn measure(round: u32, up: bool) {
    let tally = Arc::new(Tally::default());
    let first = change(|s| { s.phase = if up { "up" } else { "down" }; s.now = 0.0; s.first });
    let crew = Crew { tally, first, up, size: 0, best: 0.0 };
    tell();
    tick(round, crew, Instant::now(), vec![(0.0, 0)]);
}
/// The connections at work. There are more of them for as long as more make it faster: few are enough for a slow line, and a fast one isn't filled by few.
struct Crew { tally: Arc<Tally>, first: usize, up: bool, size: usize, best: f64 }
impl Crew {
    fn grow(&mut self, t: f64, now: f64) {
        let more = if self.size == 0 { 4 } else if t > 0.4 * (self.size / 4) as f64 && t < 3.0 && self.size < MOST && now > self.best * 1.12 { 4 } else { 0 };
        if more > 0 { self.best = now }
        for _ in 0..more {
            // Every fourth goes to the other server, in case the first one is the slow part.
            let to = (self.first + (self.size % 4 == 3) as usize) % SERVERS.len();
            let (t, up) = (self.tally.clone(), self.up);
            std::thread::spawn(move || lane(&t, up, to));
            self.size += 1;
        }
    }
}
/// Ten times a second: how fast it goes, and whether that is enough to know.
fn tick(round: u32, mut crew: Crew, began: Instant, mut marks: Vec<Mark>) {
    crew.grow(began.elapsed().as_secs_f64(), rate(&marks, Some((began.elapsed().as_secs_f64() - 0.5).max(0.0))));
    later(0.1, move || {
        let (tally, up) = (crew.tally.clone(), crew.up);
        let (t, n) = (began.elapsed().as_secs_f64(), tally.bytes.load(Relaxed));
        marks.push((t, n));
        change(|s| if s.round == round { s.now = rate(&marks, Some((t - 1.0).max(0.0))) });
        // Stopped, started again, or the page was closed: nothing more is used.
        if change(|s| s.round) != round || !tell() { tally.closed.store(true, Relaxed); return change(|s| if s.round == round { s.round += 1; s.phase = "ready"; s.now = 0.0 }) }
        let (refused, broken) = (tally.refused.load(Relaxed) >= PATIENCE, tally.broken.load(Relaxed) >= PATIENCE);
        let enough = t >= 8.0 || n >= if up { 300_000_000 } else { 600_000_000 } && t >= 2.5 || steady(&marks) || refused && n > 2_000_000 && t > 1.0;
        if !enough && !refused && !(n == 0 && broken) { return tick(round, crew, began, marks) }
        tally.closed.store(true, Relaxed);
        if n == 0 || !enough { return fail(if refused { REFUSED } else { SILENT }) }
        let v = rate(&marks, None);
        if !up { change(|s| s.down = v); return measure(round, true) }
        let one = change(|s| { s.up = v; s.now = s.down; s.phase = "done"; [now() as f64, s.down, s.up, s.delay] });
        let mut l = past();
        l.insert(0, one);
        l.truncate(KEPT);
        keep(&l);
        with(|a| a.store.borrow().peak("speed", one[1].round() as i64));
        tell();
    });
}

/// What the connection is good enough for.
fn words(down: f64, up: f64, delay: f64) -> &'static str {
    if down >= 5.0 && delay > 150.0 { return "Fast, but slow to answer. Calls and games may lag." }
    if down >= 100.0 && up >= 20.0 { return "Good for everything, also with many people at once." }
    if down >= 25.0 && up >= 3.0 { return "Good for 4K video and calls." }
    if down >= 5.0 && up >= 1.5 { return "Good for HD video and calls." }
    if down >= 1.5 { return "Good for reading and music. Video may stop now and then." }
    "Slow. Pages take a while."
}

// ── measuring ──

/// After so many seconds, so many bytes.
type Mark = (f64, u64);
/// Megabits per second. Every connection starts slowly, so the start doesn't count.
fn rate(m: &[Mark], since: Option<f64>) -> f64 {
    let Some(&end) = m.last().filter(|e| e.1 > 0) else { return 0.0 };
    let from = m.iter().rev().copied().find(|k| k.0 <= since.unwrap_or((end.0 * 0.3).min(1.5))).unwrap_or(m[0]);
    if end.0 > from.0 { (end.1 - from.1) as f64 * 8.0 / 1e6 / (end.0 - from.0) } else { 0.0 }
}
/// The speed has stopped changing, so more of the same would only use your data.
fn steady(m: &[Mark]) -> bool {
    let Some(end) = m.last().filter(|e| e.0 >= 4.0) else { return false };
    let parts: Vec<f64> = (0..4).map(|i| { let a = end.0 - (4 - i) as f64 * 0.6; rate(&m.iter().copied().filter(|k| k.0 <= a + 0.61).collect::<Vec<_>>(), Some(a)) }).collect();
    let (low, high) = parts.iter().fold((f64::MAX, 0.0f64), |(l, h), p| (l.min(*p), h.max(*p)));
    high > 0.0 && (high - low) / high < 0.05
}
fn middle(mut v: Vec<f64>) -> Option<f64> { v.sort_by(f64::total_cmp); v.get(v.len() / 2).copied() }

const MOST: usize = 16;
/// So many refusals or broken connections, all lanes together, and it gives up.
const PATIENCE: u32 = 8;
/// What has come through on all lanes together.
#[derive(Default)]
struct Tally { bytes: AtomicU64, refused: AtomicU32, broken: AtomicU32, closed: AtomicBool }
/// A file to send. It counts what the connection takes.
struct Load { left: usize, tally: Arc<Tally> }
impl Read for Load {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        if self.tally.closed.load(Relaxed) { return Err(std::io::Error::other("stopped")) }
        let n = b.len().min(self.left);
        b[..n].fill(0);
        self.left -= n;
        self.tally.bytes.fetch_add(n as u64, Relaxed);
        Ok(n)
    }
}
/// One of several connections at the same time. When a file is through, it takes the next one, and when a server doesn't want to, it asks the other.
fn lane(t: &Arc<Tally>, up: bool, mut to: usize) {
    let wait = |s| Some(Duration::from_secs(s));
    // Otherwise the name and version of the library would go along.
    let web: ureq::Agent = ureq::Agent::config_builder().http_status_as_error(false).user_agent("Mozilla/5.0").timeout_connect(wait(5)).timeout_recv_response(wait(12)).timeout_per_read(wait(8)).timeout_per_write(wait(8)).build().into();
    let mut room = vec![0; 1 << 17];
    while !t.closed.load(Relaxed) {
        let s = &SERVERS[to];
        let answer = if up {
            web.post(format!("https://{}{}", s.host, s.up)).header("Accept-Language", "en").header("Content-Type", "application/octet-stream").header("Content-Length", s.send.to_string()).send(ureq::SendBody::from_owned_reader(Load { left: s.send, tally: t.clone() }))
        } else { web.get(format!("https://{}{}", s.host, s.down)).header("Accept-Language", "en").header("Accept-Encoding", "identity").call() };
        let fault = match answer {
            Ok(r) if r.status() == 200 => {
                let mut body = r.into_body().into_reader();
                loop {
                    if t.closed.load(Relaxed) { return }
                    match body.read(&mut room) { Ok(0) => break None, Ok(n) => if !up { t.bytes.fetch_add(n as u64, Relaxed); }, Err(_) => break Some(&t.broken) }
                }
            }
            Ok(_) => Some(&t.refused),
            Err(_) => Some(&t.broken),
        };
        if let Some(n) = fault {
            if t.closed.load(Relaxed) || n.fetch_add(1, Relaxed) + 1 >= PATIENCE { return }
            to = (to + 1) % SERVERS.len();
            std::thread::sleep(Duration::from_millis(150));
        }
    }
}

/// Milliseconds until the other side has said hello back, or None when nobody answers.
fn hello(at: &std::net::SocketAddr, within: u64) -> Option<f64> {
    let t = Instant::now();
    TcpStream::connect_timeout(at, Duration::from_secs(within)).ok().map(|_| t.elapsed().as_secs_f64() * 1000.0)
}
/// Which server answers fastest, and how fast. The two are asked at once, and each several times after another.
fn delays() -> Option<(usize, f64)> {
    let ask = |host| {
        let at = find(host, 443, 6)?;
        // The way that works: some computers have a new kind of address that leads nowhere.
        let at = at.into_iter().find(|a| hello(a, 2).is_some())?;
        middle((0..7).filter_map(|_| hello(&at, 2)).collect())
    };
    let all: Vec<_> = SERVERS.iter().map(|s| std::thread::spawn(move || ask(s.host))).collect();
    let all: Vec<Option<f64>> = all.into_iter().map(|t| t.join().ok().flatten()).collect();
    let fast = all.iter().flatten().copied().min_by(f64::total_cmp)?;
    // The first one sends without an end, so it is used unless it is much further away.
    let to = if all[0].is_some_and(|d| d < fast * 2.0 + 25.0) { 0 } else { 1 };
    Some((to, fast))
}
/// The addresses of a name. Looking them up can hang for a very long time, so this one doesn't wait for that.
fn find(host: &'static str, port: u16, within: u64) -> Option<Vec<std::net::SocketAddr>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || drop(tx.send((host, port).to_socket_addrs().map(|a| a.collect::<Vec<_>>()))));
    rx.recv_timeout(Duration::from_secs(within)).ok()?.ok().filter(|a| !a.is_empty())
}

// ── where it stops ──

#[derive(Clone, Copy, PartialEq, Debug)]
enum Verdict { Offline, SignIn, Silent, Names, Site }
impl Verdict {
    /// `lost`: the site's name wasn't found.
    fn words(self, lost: bool) -> &'static str {
        match self {
            Verdict::Offline => "This computer isn’t connected to Wi-Fi or a cable right now.",
            Verdict::SignIn => "This network wants you to sign in first.",
            Verdict::Silent => "You are connected, but nothing comes through. The problem is the router or your internet provider.",
            Verdict::Names => "Your internet works, but it can’t find sites by name. The problem is the router or your internet provider.",
            Verdict::Site if lost => "Your internet works. Check that the address is spelled right.",
            Verdict::Site => "Your internet works. The problem is the site.",
        }
    }
}
/// The page every computer of this kind asks for to see whether a network works, and what it says then.
const KNOWN: (&str, &str, &str) = if cfg!(windows) { ("www.msftconnecttest.com", "/connecttest.txt", "Microsoft Connect Test") } else if cfg!(target_os = "linux") { ("nmcheck.gnome.org", "/check_network_status.txt", "NetworkManager is online") } else { ("captive.apple.com", "/hotspot-detect.html", "Success") };

fn judge(page: Option<&str>, plain: bool) -> Verdict {
    match page { Some(p) if p.contains(KNOWN.2) => Verdict::Site, Some(_) => Verdict::SignIn, None if plain => Verdict::Names, None => Verdict::Silent }
}
/// Whether there is any way out at all. Nothing is sent for this.
pub fn routed() -> bool {
    // A test can pull the plug, and put it back in.
    #[cfg(feature = "drive")]
    if std::env::var_os("APHELION_UNPLUGGED").is_some_and(|f| std::path::Path::new(&f).exists()) { return false }
    [("0.0.0.0:0", "1.1.1.1:443"), ("[::]:0", "[2606:4700:4700::1111]:443")].iter().any(|(me, to)| UdpSocket::bind(me).and_then(|s| s.connect(to)).is_ok())
}
fn page() -> Option<String> {
    let at = find(KNOWN.0, 80, 5)?;
    let mut c = at.iter().find_map(|a| TcpStream::connect_timeout(a, Duration::from_secs(3)).ok())?;
    c.set_read_timeout(Some(Duration::from_secs(4))).ok()?;
    c.write_all(format!("GET {} HTTP/1.0\r\nHost: {}\r\nConnection: close\r\n\r\n", KNOWN.1, KNOWN.0).as_bytes()).ok()?;
    let mut all = vec![];
    let _ = c.take(32768).read_to_end(&mut all);
    (!all.is_empty()).then(|| String::from_utf8_lossy(&all).into())
}
fn find_out() -> Verdict {
    if !routed() { return Verdict::Offline }
    let known = std::thread::spawn(page);
    let plain = hello(&([1, 1, 1, 1], 443).into(), 4).is_some();
    judge(known.join().ok().flatten().as_deref(), plain)
}
/// Only for sites out on the internet.
pub fn helps(url: &str) -> bool {
    let host = url::Url::parse(url).ok().and_then(|u| u.host_str().map(String::from)).unwrap_or_default();
    host.contains('.') && !net::is_local(&host) && !net::is_onion(&host) && host.trim_matches(['[', ']']).parse::<std::net::IpAddr>().is_err()
}
/// Finds out where the problem is, and says so on the error page that is open now. The site isn't asked, and nobody hears which one it was.
pub fn explain(v: &View, url: &str, lost: bool, private: bool) {
    let (v, url) = (v.clone(), url.to_string());
    // Once the error page is there.
    later(0.4, move || beside(find_out, move |found| {
        let me = v.clone();
        v.js(&format!("(()=>{{const e=document.getElementById('aphelion-why');if(e)e.textContent={};return e?1:0}})()", Value::from(found.words(lost))), true, move |r| {
            if matches!(found, Verdict::Offline | Verdict::Silent) && r.is_ok_and(|r| r.as_f64() == Some(1.0)) { offline(&me, &url, found.words(lost), private, true) }
        })
    }));
}
/// No way out at all: the page says so at once.
pub fn cut_off(v: &View, url: &str, private: bool, plain: bool) -> bool {
    let real = url::Url::parse(url).ok().and_then(|u| u.host_str().map(String::from)).unwrap_or_default();
    if real.is_empty() || net::is_local(&real) || routed() { return false }
    offline(v, url, Verdict::Offline.words(false), private, plain);
    true
}
/// The page for when there is no internet, with the game. `plain`: not through Tor or your own lookups, so Aphelion may look for itself whether anything comes through.
fn offline(v: &View, url: &str, why: &str, private: bool, plain: bool) {
    let mut n = [0; 8];
    let _ = getrandom::fill(&mut n);
    let name = format!("a{:016x}", u64::from_le_bytes(n));
    v.stand_in(url, &crate::pages::offline(url, why, app::pref("best").parse().unwrap_or(0), &name));
    wait(v.clone(), url.into(), name, private, plain, 8);
}
/// Every second: is that page still there, what is the best score, and is the internet back? Then the page you wanted opens at once.
fn wait(v: View, url: String, name: String, private: bool, plain: bool, patience: u32) {
    later(1.0, move || {
        let ask = format!("window['{name}']?window['{name}']():-1");
        let me = v.clone();
        v.js(&ask.clone(), false, move |r| {
            let best = r.ok().and_then(|r| r.as_f64()).filter(|b| *b >= 0.0);
            // It may still be on its way in.
            let Some(best) = best else { if patience > 0 { wait(me, url, name, private, plain, patience - 1) } return };
            if !private && best > app::pref("best").parse().unwrap_or(0.0) { app::set_pref("best", &(best as u32).to_string()); with(|a| a.store.borrow().peak("score", best as i64)) }
            beside(move || if plain { matches!(find_out(), Verdict::Site | Verdict::SignIn) } else { routed() }, move |back| {
                if !back { return wait(me, url, name, private, plain, 0) }
                let v = me.clone();
                me.js(&ask, false, move |r| if r.is_ok_and(|r| r.as_f64().is_some_and(|b| b >= 0.0)) { v.load(&url) })
            });
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_start_does_not_count() {
        // Nothing for a second, then 10 MB a second.
        let m: Vec<Mark> = (0..=50).map(|i| (i as f64 / 10.0, (i as u64).saturating_sub(10) * 1_000_000)).collect();
        assert!((rate(&m, None) - 80.0).abs() < 0.01);
        assert!((rate(&m, Some(4.0)) - 80.0).abs() < 0.01);
        assert_eq!([rate(&[], None), rate(&[(0.0, 0), (1.0, 0)], None)], [0.0, 0.0]);
    }
    #[test]
    fn it_ends_when_the_speed_is_steady() {
        let m = |f: fn(f64) -> f64, to: usize| (0..=to).map(|i| (i as f64 / 10.0, (f(i as f64 / 10.0) * 1e6) as u64)).collect::<Vec<Mark>>();
        assert!(steady(&m(|t| t * 5.0, 45)));
        assert!(!steady(&m(|t| t * 5.0, 30)), "too early to say");
        assert!(!steady(&m(|t| t * t, 45)), "still getting faster");
        assert!(!steady(&m(|_| 0.0, 60)));
    }
    #[test]
    fn it_says_what_a_speed_is_good_for() {
        for (d, u, w, says) in [(300.0, 100.0, 5.0, "Good for everything"), (300.0, 100.0, 400.0, "Fast, but slow"), (30.0, 5.0, 20.0, "Good for 4K"), (8.0, 2.0, 20.0, "Good for HD"), (2.0, 0.5, 20.0, "Good for reading"), (0.4, 0.1, 900.0, "Slow.")] { assert!(words(d, u, w).starts_with(says), "{d} {u} {w}") }
        assert_eq!([middle(vec![9.0, 1.0, 5.0]), middle(vec![])], [Some(5.0), None]);
    }
    #[test]
    fn it_finds_where_the_problem_is() {
        assert_eq!(judge(Some(&format!("HTTP/1.0 200 OK\r\n\r\n{}", KNOWN.2)), true), Verdict::Site);
        assert_eq!(judge(Some("HTTP/1.0 302 Found\r\nLocation: http://hotel.example/login"), false), Verdict::SignIn);
        assert_eq!([judge(None, true), judge(None, false)], [Verdict::Names, Verdict::Silent]);
    }
    #[test]
    fn it_never_looks_for_your_own_devices() {
        for u in ["https://nytimes.com/", "http://a.b.se/x"] { assert!(helps(u), "{u}") }
        for u in ["http://192.168.1.1/", "http://localhost:3000/", "http://printer/", "http://nas.local/", "https://8.8.8.8/", "http://abc.onion/", "aphelion://home", "x"] { assert!(!helps(u), "{u}") }
    }
    #[test]
    fn a_stopped_upload_sends_nothing_more() {
        let tally = Arc::new(Tally::default());
        let mut l = Load { left: 100, tally: tally.clone() };
        let mut b = [1u8; 64];
        assert_eq!((l.read(&mut b).unwrap(), l.read(&mut b).unwrap(), l.read(&mut b).unwrap()), (64, 36, 0));
        assert_eq!(tally.bytes.load(Relaxed), 100);
        tally.closed.store(true, Relaxed);
        assert!(Load { left: 9, tally }.read(&mut b).is_err_and(|e| e.kind() != std::io::ErrorKind::Interrupted));
    }
}
