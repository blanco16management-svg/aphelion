//! "Encrypted lookups": which sites you visit is asked from a lookup service over an encrypted connection
//! instead of from the network you are on. The web engine reaches it as a local SOCKS5 proxy that finds the
//! address and then connects straight to the site.
//! If the service can't be reached the page fails. The system is never asked instead.
mod dns;
mod doh;

use crate::net::{self, Rules};
use crate::{block, socks};
use dns::{A, AAAA};
use doh::{Line, SERVICES, Service};
use std::collections::{HashMap, HashSet};
use std::io::{Error, Result};
use std::net::IpAddr;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use tokio::net::TcpStream;
use tokio::sync::mpsc;
use tokio::task::JoinSet;
use tokio::time::{sleep, timeout};

/// Calls find each other through helper servers, and the engine asks the system where those are.
pub const GUARD_JS: &str = include_str!("pages/ice.js");

/// A way in for one profile. None if it couldn't be opened.
pub fn door() -> Option<socks::Door> {
    static DOORS: OnceLock<Option<socks::Doors>> = OnceLock::new();
    let to = DOORS.get_or_init(|| {
        let (to, mut asked) = mpsc::unbounded_channel();
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().ok()?;
        std::thread::spawn(move || rt.block_on(async move {
            // Reading the lists takes a moment, so that is done before the first site needs them.
            tokio::task::spawn_blocking(trackers);
            while let Some(o) = asked.recv().await { tokio::spawn(socks::serve(o, |_, host, port| reach(host, port))); }
        }));
        Some(to)
    });
    socks::door(to.as_ref()?)
}
fn trackers() -> &'static HashSet<String> { static T: OnceLock<HashSet<String>> = OnceLock::new(); T.get_or_init(block::hosts) }

// ── why it didn't work, in words for the page that shows it ──

#[derive(Clone, Debug, PartialEq)]
pub enum Why {
    /// The lookup service itself.
    Service(String),
    NoSite,
    /// A name only the network you are on knows.
    OwnName,
    /// An address on the internet that leads to a device at home.
    Local,
    /// The site is really this tracker under another name.
    Tracker(String),
    Silent,
}
impl Why {
    pub fn text(&self) -> String {
        match self {
            Why::Service(s) => format!("{s} isn’t answering. This profile looks up addresses there, and Aphelion doesn’t ask the network you are on instead."),
            Why::NoSite => "There is no site at this address.".into(),
            Why::OwnName => "Encrypted lookups don’t know names on your own network. Use the number address of the device, such as 192.168.1.1.".into(),
            Why::Local => "This address leads to a device on your own network.".into(),
            Why::Tracker(t) => format!("This address leads to a tracker, {t}."),
            Why::Silent => "The site isn’t answering.".into(),
        }
    }
}
static WHYS: Mutex<Option<HashMap<String, Why>>> = Mutex::new(None);
/// What went wrong the last time this name was asked for.
pub fn why(host: &str) -> Option<Why> { WHYS.lock().unwrap().as_ref()?.get(host).cloned() }
fn remember(host: &str, why: Option<Why>) {
    let mut w = WHYS.lock().unwrap();
    let w = w.get_or_insert_default();
    match why { Some(y) => { if w.len() > 500 { w.clear() } w.insert(host.into(), y); } None => { w.remove(host); } }
}

// ── from a name to a connection ──

/// What went through, for tests.
#[cfg(feature = "drive")]
pub static LOG: Mutex<Vec<String>> = Mutex::new(vec![]);

async fn reach(host: String, port: u16) -> Result<TcpStream> {
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    let got = connect(&host, port).await;
    #[cfg(feature = "drive")]
    LOG.lock().unwrap().push(match &got { Ok(s) => format!("{host}:{port} from {}", s.local_addr().map_or(0, |a| a.port())), Err(w) => format!("{host}:{port} {w:?}") });
    remember(&host, got.as_ref().err().cloned());
    got.map_err(|w| Error::other(w.text()))
}
async fn connect(host: &str, port: u16) -> std::result::Result<TcpStream, Why> {
    let ips = if let Ok(ip) = host.parse() { vec![ip] }
        else if host == "localhost" || host.ends_with(".localhost") { vec![[127, 0, 0, 1].into(), IpAddr::V6(std::net::Ipv6Addr::LOCALHOST)] }
        else if net::is_own_name(host) { return Err(Why::OwnName) }
        else {
            let f = find(host).await?;
            check(host, &f, &net::rules(), trackers(), net::was_opened(host))?;
            f.ips
        };
    let s = race(ips, port, Duration::from_secs(20)).await.ok_or(Why::Silent)?;
    let _ = s.set_nodelay(true);
    Ok(s)
}

/// Whether Aphelion goes there. A page you open yourself may be anyone's; links in mails often are.
fn check(host: &str, f: &Found, r: &Rules, trackers: &HashSet<String>, opened: bool) -> std::result::Result<(), Why> {
    if f.ips.is_empty() { return Err(Why::NoSite) }
    if r.guard && !r.home.contains(host) && f.ips.iter().any(|i| net::is_private(*i)) { return Err(Why::Local) }
    if opened || !r.shield || r.lets_ads(host) { return Ok(()) }
    let own = |a: &str| net::same_site(net::site(a), net::site(host)) || net::company(a).is_some_and(|c| net::company(host) == Some(c));
    match f.aliases.iter().find(|a| block::is_blocked(trackers, a) && !own(a)) { Some(a) => Err(Why::Tracker(net::company(a).map_or_else(|| net::site(a).into(), String::from))), None => Ok(()) }
}

/// Tries every address, each a little after the one before it, and keeps the first that connects.
async fn race(mut ips: Vec<IpAddr>, port: u16, patience: Duration) -> Option<TcpStream> {
    // The newer kind first, then in turns.
    let (six, four): (Vec<_>, Vec<_>) = { let mut seen = HashSet::new(); ips.retain(|i| seen.insert(*i)); ips.into_iter().partition(|i| i.is_ipv6()) };
    let mut left = (0..six.len().max(four.len())).flat_map(|i| [six.get(i).copied(), four.get(i).copied()]).flatten().take(8).peekable();
    let mut tries = JoinSet::new();
    loop {
        if let Some(ip) = left.next() { tries.spawn(timeout(patience, TcpStream::connect((ip, port)))); }
        tokio::select! {
            t = tries.join_next() => match t { None => return None, Some(Ok(Ok(Ok(s)))) => return Some(s), _ => {} },
            _ = sleep(Duration::from_millis(250)), if left.peek().is_some() => {}
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Found { ips: Vec<IpAddr>, aliases: Vec<String> }
struct Kept { found: Found, until: Instant }
#[derive(Default)]
struct Memory { known: HashMap<(String, &'static str), Kept>, busy: HashMap<String, Arc<tokio::sync::Mutex<()>>> }
static MEMORY: OnceLock<Mutex<Memory>> = OnceLock::new();

fn service() -> &'static Service { let r = net::rules().resolver; SERVICES.iter().find(|s| s.name == r).unwrap_or(&SERVICES[0]) }

async fn find(host: &str) -> std::result::Result<Found, Why> {
    let (s, memory) = (service(), MEMORY.get_or_init(Mutex::default));
    let key = (host.to_string(), s.name);
    let known = || memory.lock().unwrap().known.get(&key).filter(|k| k.until > Instant::now()).map(|k| k.found.clone());
    if let Some(f) = known() { return Ok(f) }
    // A page opens many connections to one site at once. One of them asks, the rest wait for it.
    let turn = memory.lock().unwrap().busy.entry(host.into()).or_default().clone();
    let _mine = turn.lock().await;
    if let Some(f) = known() { return Ok(f) }
    let got = look_up(s, host).await;
    let mut m = memory.lock().unwrap();
    m.busy.remove(host);
    let (found, ttl) = got?;
    if m.known.len() > 3000 { let now = Instant::now(); m.known.retain(|_, k| k.until > now); if m.known.len() > 3000 { m.known.clear() } }
    m.known.insert(key, Kept { found: found.clone(), until: Instant::now() + Duration::from_secs(ttl.clamp(5, 3600) as u64) });
    Ok(found)
}

/// How long the network you are on and each service take to find a few well-known sites, in milliseconds.
pub fn compare() -> (Option<f64>, Vec<(&'static str, f64)>) {
    const KNOWN: [&str; 5] = ["www.wikipedia.org", "www.apple.com", "www.debian.org", "www.nasa.gov", "www.bbc.com"];
    // Not the fastest, which this computer may still remember, and not one unlucky answer.
    let most = |mut v: Vec<f64>| { v.sort_by(f64::total_cmp); if v.len() < 3 { None } else { v.get(v.len() - 2).copied() } };
    let own = std::thread::spawn(move || {
        let (tx, rx) = std::sync::mpsc::channel();
        for h in KNOWN { let tx = tx.clone(); std::thread::spawn(move || { let t = Instant::now(); if std::net::ToSocketAddrs::to_socket_addrs(&(h, 443)).is_ok_and(|mut a| a.next().is_some()) { tx.send(t.elapsed().as_secs_f64() * 1000.0).ok(); } }); }
        drop(tx);
        let end = Instant::now() + Duration::from_millis(2500);
        let mut v = vec![];
        while let Ok(t) = rx.recv_timeout(end.saturating_duration_since(Instant::now())) { v.push(t) }
        most(v)
    });
    let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { return (own.join().ok().flatten(), vec![]) };
    let all = rt.block_on(async {
        let mut found = vec![];
        for s in SERVICES {
            let Ok(Ok(l)) = timeout(Duration::from_millis(2500), Line::open(s)).await else { continue };
            let mut v = vec![];
            for h in KNOWN { let Some(q) = dns::question(h, A) else { continue }; let t = Instant::now(); if l.ask(q, Duration::from_millis(1200)).await.is_some() { v.push(t.elapsed().as_secs_f64() * 1000.0) } }
            if let Some(m) = most(v) { found.push((s.name, m)) }
        }
        found
    });
    (own.join().ok().flatten(), all)
}

async fn look_up(s: &'static Service, host: &str) -> std::result::Result<(Found, u32), Why> {
    let ask = async |kind: u16| {
        let q = dns::question(host, kind).ok_or(Why::NoSite)?;
        let m = send(s, q).await.ok_or_else(|| Why::Service(s.name.into()))?;
        // The service is there, but couldn't find out.
        dns::answer(&m, host, kind).ok_or(Why::NoSite)
    };
    let (mut four, mut six) = (std::pin::pin!(ask(A)), std::pin::pin!(ask(AAAA)));
    // Both kinds are asked for at once. When one of them has something, the other gets a moment longer.
    let (four, six) = tokio::select! {
        f = &mut four => { let six = if f.as_ref().is_ok_and(|a| !a.ips.is_empty()) { timeout(Duration::from_millis(80), six).await.ok() } else { Some(six.await) }; (Some(f), six) }
        x = &mut six => { let four = if x.as_ref().is_ok_and(|a| !a.ips.is_empty()) { timeout(Duration::from_millis(80), four).await.ok() } else { Some(four.await) }; (four, Some(x)) }
    };
    let (mut out, mut ttl, mut bad) = (Found::default(), 3600, None);
    for a in [six, four].into_iter().flatten() {
        match a { Ok(a) => { ttl = ttl.min(a.ttl); out.ips.extend(a.ips); for n in a.aliases { if !out.aliases.contains(&n) { out.aliases.push(n) } } } Err(e) => bad = Some(e) }
    }
    match bad { Some(e) if out.ips.is_empty() => Err(e), _ => Ok((out, ttl)) }
}

/// Over the open line, or a new one when that has gone quiet.
async fn send(s: &'static Service, q: Vec<u8>) -> Option<Vec<u8>> {
    struct Shared { line: Option<(&'static str, Line)>, failed: Option<(&'static str, Instant)> }
    static SHARED: tokio::sync::Mutex<Shared> = tokio::sync::Mutex::const_new(Shared { line: None, failed: None });
    for patience in [2500, 4000] {
        let line = {
            let mut now = SHARED.lock().await;
            match &now.line {
                Some((n, l)) if *n == s.name && l.alive() => l.clone(),
                _ => {
                    // Everything on the page asks at once; only the first of them has to wait for nothing.
                    if now.failed.is_some_and(|f| f.0 == s.name && f.1.elapsed().as_secs() < 2) { return None }
                    match Line::open(s).await {
                        Ok(l) => { now.line = Some((s.name, l.clone())); now.failed = None; l }
                        Err(e) => { eprintln!("aphelion lookups: {}: {e}", s.name); now.line = None; now.failed = Some((s.name, Instant::now())); return None }
                    }
                }
            }
        };
        if let Some(a) = line.ask(q.clone(), Duration::from_millis(patience)).await { return Some(a) }
        let mut now = SHARED.lock().await;
        if now.line.as_ref().is_some_and(|l| l.1.is(&line)) { now.line = None }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    fn found(ips: &[&str], aliases: &[&str]) -> Found { Found { ips: ips.iter().map(|i| i.parse().unwrap()).collect(), aliases: aliases.iter().map(|a| a.to_string()).collect() } }
    #[test]
    fn trackers_in_disguise_and_addresses_at_home() {
        let bad = HashSet::from(["omtrdc.net".to_string(), "doubleclick.net".into()]);
        let mut r = Rules { shield: true, guard: true, ..Default::default() };
        let go = |r: &Rules, host: &str, f: &Found, opened: bool| check(host, f, r, &bad, opened);
        let hidden = found(&["8.8.8.8"], &["news.se.sc.omtrdc.net"]);
        assert!(matches!(go(&r, "metrics.news.se", &hidden, false), Err(Why::Tracker(_))));
        // Its own site, its own company, a page you opened, and a site where ads are allowed.
        assert_eq!(go(&r, "a.omtrdc.net", &hidden, false), Ok(()));
        assert_eq!(go(&r, "ads.google.com", &found(&["8.8.8.8"], &["x.doubleclick.net"]), false), Ok(()));
        assert_eq!(go(&r, "metrics.news.se", &hidden, true), Ok(()));
        r.open.insert("www.news.se".into());
        assert_eq!(go(&r, "metrics.news.se", &hidden, false), Ok(()));
        assert_eq!(go(&r, "cdn.news.se", &found(&["8.8.8.8"], &["news.fastly.net"]), false), Ok(()));
        for ip in ["192.168.1.1", "127.0.0.1", "::1", "fd00::1", "::ffff:10.0.0.1"] {
            assert_eq!(go(&r, "evil.example", &found(&["8.8.8.8", ip], &[]), true), Err(Why::Local), "{ip}");
        }
        r.home.insert("evil.example".into());
        assert_eq!(go(&r, "evil.example", &found(&["192.168.1.1"], &[]), false), Ok(()));
        assert_eq!(go(&r, "gone.example", &found(&[], &[]), false), Err(Why::NoSite));
    }
    /// Needs the internet: cargo test -- --ignored
    #[test]
    #[ignore]
    fn finds_real_sites_without_the_system() {
        use std::io::{Read, Write};
        let d = door().unwrap();
        let go = |host: &str| {
            let mut s = std::net::TcpStream::connect(("127.0.0.1", d.port)).unwrap();
            s.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
            let mut b = [0; 2];
            if cfg!(windows) { s.write_all(&[5, 1, 0]).unwrap(); s.read_exact(&mut b).unwrap() } else {
                s.write_all(&[&[5, 1, 2, 1, d.name.len() as u8], d.name.as_bytes(), &[d.secret.len() as u8], d.secret.as_bytes()].concat()).unwrap();
                s.read_exact(&mut b).unwrap();
                s.read_exact(&mut b).unwrap();
                assert_eq!(b[1], 0);
            }
            s.write_all(&[&[5, 1, 0, 3, host.len() as u8], host.as_bytes(), &[0, 80]].concat()).unwrap();
            let mut r = [0; 10];
            s.read_exact(&mut r).unwrap();
            (r[1], s)
        };
        let (code, mut s) = go("example.com");
        assert_eq!(code, 0);
        s.write_all(b"GET / HTTP/1.0\r\nHost: example.com\r\n\r\n").unwrap();
        let mut got = String::new();
        s.read_to_string(&mut got).unwrap();
        assert!(got.starts_with("HTTP/1."), "{got}");
        let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap();
        // A long chain of names, and one that doesn't exist.
        let www = rt.block_on(find("www.microsoft.com")).unwrap();
        assert!(!www.ips.is_empty() && !www.aliases.is_empty(), "{www:?}");
        assert_eq!(rt.block_on(find("no-such-name.example.com")).unwrap().ips, Vec::<IpAddr>::new());
        assert_eq!(go("no-such-name.example.com").0, 4);
        assert_eq!(why("no-such-name.example.com"), Some(Why::NoSite));
        // Names that lead home, from a public test service.
        assert_eq!(rt.block_on(find("127.0.0.1.nip.io")).unwrap().ips, ["127.0.0.1".parse::<IpAddr>().unwrap()]);
    }
}
