//! "Use Tor": a Tor client inside Aphelion, offered to the web engine as a local SOCKS5 proxy.
//! If Tor isn't connected the page waits or fails. It never falls back to the normal connection.
use crate::socks::{self, Door, Doors, Opened, Who};
use arti_client::config::TorClientConfigBuilder;
use arti_client::{BootstrapBehavior, DataStream, IsolationToken, StreamPrefs, TorClient};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicU8, AtomicU32, Ordering};
use std::pin::Pin;
use std::sync::{Arc, LazyLock, Mutex, OnceLock};
use std::task::{Context, Poll};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::sync::{broadcast, mpsc};

type Client = Arc<TorClient<tor_rt::Rt>>;
mod tor_rt {
    pub type Rt = tor_rtcompat::PreferredRuntime;
}

pub const CONNECTING: u8 = 1;
pub const ON: u8 = 2;
pub const FAILED: u8 = 3;
static STATE: AtomicU8 = AtomicU8::new(0);
/// Requests that arrived as a site name, and as a bare address. A bare address would mean WebKit
/// looked the name up outside Tor.
pub static NAMES: AtomicU32 = AtomicU32::new(0);
pub static ADDRESSES: AtomicU32 = AtomicU32::new(0);

static AGAIN: tokio::sync::Notify = tokio::sync::Notify::const_new();
/// "Try again" was pressed: don't wait for the next attempt.
pub fn again() { if state() == FAILED { AGAIN.notify_waiters() } }
pub fn state() -> u8 {
    STATE.load(Ordering::Relaxed)
}

#[cfg_attr(windows, allow(dead_code))]
pub struct Proxy {
    pub port: u16,
    pub secret: String,
}
static PROXY: OnceLock<Option<Proxy>> = OnceLock::new();
static DOORS: OnceLock<Doors> = OnceLock::new();
/// A way in for one profile or window, so two of them never share a route. It closes when this is dropped.
pub fn door() -> Option<Door> {
    proxy()?;
    socks::door(DOORS.get()?)
}

pub fn token() -> String {
    let mut b = [0u8; 16];
    getrandom::fill(&mut b).expect("random numbers");
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Starts Tor the first time it is needed. None if the local port couldn't be opened.
pub fn proxy() -> Option<&'static Proxy> {
    PROXY
        .get_or_init(|| {
            let l = std::net::TcpListener::bind("127.0.0.1:0").ok()?;
            l.set_nonblocking(true).ok()?;
            let port = l.local_addr().ok()?.port();
            let secret = token();
            let pass = secret.clone();
            STATE.store(if pretends() { ON } else { CONNECTING }, Ordering::Relaxed);
            #[allow(deprecated)]
            let _ = rustls::crypto::ring::default_provider().install_default();
            let (doors, asked) = mpsc::unbounded_channel();
            let _ = DOORS.set(doors);
            std::thread::spawn(move || {
                let Ok(rt) = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build() else { return STATE.store(FAILED, Ordering::Relaxed) };
                rt.block_on(async move {
                    #[cfg(feature = "drive")]
                    if pretends() { return pretend(l, pass, asked).await }
                    if let Err(e) = serve(l, pass, asked).await {
                        eprintln!("aphelion tor: {e}");
                        STATE.store(FAILED, Ordering::Relaxed);
                    }
                });
            });
            Some(Proxy { port, secret })
        })
        .as_ref()
}

async fn serve(l: std::net::TcpListener, secret: String, mut asked: mpsc::UnboundedReceiver<Opened>) -> Result<(), Box<dyn std::error::Error>> {
    let l = tokio::net::TcpListener::from_std(l)?;
    let dir = crate::store::data_dir().join("tor");
    let config = TorClientConfigBuilder::from_directories(dir.join("state"), dir.join("cache")).build()?;
    let client = TorClient::builder().config(config).bootstrap_behavior(BootstrapBehavior::OnDemand).create_unbootstrapped()?;
    let c = client.clone();
    tokio::spawn(async move {
        loop {
            match c.bootstrap().await {
                Ok(()) => return STATE.store(ON, Ordering::Relaxed),
                Err(e) => {
                    eprintln!("aphelion tor: {e}");
                    STATE.store(FAILED, Ordering::Relaxed);
                    tokio::select! { _ = tokio::time::sleep(std::time::Duration::from_secs(10)) => {} _ = AGAIN.notified() => {} }
                    STATE.store(CONNECTING, Ordering::Relaxed);
                }
            }
        }
    });
    let routes: Routes = Arc::default();
    let reach = { let routes = routes.clone(); move |who, host, port| reach(client.clone(), routes.clone(), who, host, port) };
    loop {
        tokio::select! {
            s = l.accept() => {
                // One that broke before it began, or no room for another right now. The next one may be fine, so Tor goes on.
                let Ok((s, _)) = s else { tokio::time::sleep(std::time::Duration::from_millis(50)).await; continue };
                let (who, reach) = (Who::Says(secret.clone()), reach.clone());
                tokio::spawn(async move { let _ = socks::connection(s, who, reach).await; });
            }
            Some(o) = asked.recv() => {
                let (name, routes, reach) = (o.name.clone(), routes.clone(), reach.clone());
                tokio::spawn(async move { socks::serve(o, reach).await; routes.lock().unwrap().remove(&name); been(|b| b.plain.retain(|p| p.0 != name)); });
            }
        }
    }
}

/// Every window and profile has a name, and every site in it a route of its own. Two of them never share one, so the last
/// computer on the way never sees that the same person is at both, and neither do the sites.
type Routes = Arc<Mutex<HashMap<String, HashMap<String, IsolationToken>>>>;
async fn reach(client: Client, routes: Routes, who: String, host: String, port: u16) -> std::io::Result<Line<DataStream>> {
    if host.parse::<std::net::IpAddr>().is_err() { &NAMES } else { &ADDRESSES }.fetch_add(1, Ordering::Relaxed);
    let there = (host.clone(), port);
    along(&who.clone(), &host, port, move |to| {
        let (client, there, mut how) = (client.clone(), there.clone(), StreamPrefs::new());
        how.set_isolation(route(&routes, &who, to));
        async move { client.connect_with_prefs(there, &how).await.map_err(|e| std::io::Error::other(e.to_string())) }
    }).await
}
fn route(routes: &Routes, who: &str, site: String) -> IsolationToken {
    let mut all = routes.lock().unwrap();
    let mine = all.entry(who.into()).or_default();
    // A window that has been to very many sites. New routes from here on; what is still loading stays on its own.
    if mine.len() > 500 && !mine.contains_key(&site) { mine.clear() }
    *mine.entry(site).or_insert_with(IsolationToken::new)
}

// ── which route a connection takes ──

/// The sites opened as pages through Tor, the newest last, and the ones that may be opened without encryption: by which window or
/// profile, and which site.
#[derive(Default)]
struct Been { sites: VecDeque<String>, plain: HashSet<(String, String)> }
static BEEN: Mutex<Option<Been>> = Mutex::new(None);
fn been<T>(f: impl FnOnce(&mut Been) -> T) -> T { f(BEEN.lock().unwrap().get_or_insert_default()) }
impl Been {
    fn open(&mut self, host: &str) {
        let s = crate::net::site(host).to_string();
        self.sites.retain(|o| *o != s);
        self.sites.push_back(s);
        if self.sites.len() > 200 { self.sites.pop_front(); }
    }
    /// A site you opened has its own. Everything else came along with a page, and goes the way of the one opened last:
    /// pictures and scripts from elsewhere never connect two sites that both use them.
    fn owner(&self, host: &str) -> String {
        let s = crate::net::site(host);
        if self.sites.iter().any(|o| o == s) { s.into() } else { self.sites.back().map_or(s, String::as_str).into() }
    }
    /// The last computer on the way can read and change what isn't encrypted. So that only gets out for a site you opened that
    /// way on purpose, in the window or profile where you said so, and for Tor's own sites, which are encrypted all the way anyway.
    fn may(&self, who: &str, host: &str) -> bool { crate::net::is_onion(host) || self.plain.contains(&(who.into(), self.owner(host))) }
}
/// A page is being opened through Tor.
pub fn opens(host: &str) { been(|b| b.open(host)); let _ = NEWS.send(crate::net::site(host).into()); }
/// The same with a whole address, before the engine hears of it. An engine connects to a site already while it still asks whether the page may
/// open, and that first connection would go the way of the page before.
pub fn soon(url: &str) { if url.starts_with("http") && let Some(h) = url::Url::parse(url).ok().and_then(|u| u.host_str().map(str::to_lowercase)) { opens(&h) } }
/// You opened this site without a secure connection, though Aphelion said what that means. `who`: the name of the way in that this window or profile has.
pub fn plainly(who: &str, host: &str, on: bool) { let k = (who.to_string(), crate::net::site(host).to_string()); been(|b| if on { b.plain.insert(k) } else { b.plain.remove(&k) }); }
/// Whether you said so, for a page that is about to open.
pub fn may(who: &str, host: &str) -> bool { let s = crate::net::site(host).to_string(); crate::net::is_onion(host) || been(|b| b.plain.contains(&(who.into(), s))) }
/// Which way it goes, and whether it has to be encrypted. The port alone doesn't say that: a site can be without it on any of them.
fn way(who: &str, host: &str, port: u16) -> std::io::Result<(String, bool)> {
    // Your own network isn't reachable through Tor. Nobody out there needs to hear that something asked for it.
    if crate::net::is_local(host) && !pretends() { return Err(std::io::Error::other("only on your own network")) }
    been(|b| { let may = b.may(who, host); if may || port != 80 { Ok((b.owner(host), !may)) } else { Err(std::io::Error::other("not encrypted")) } })
}

/// The sites being opened, as it happens.
static NEWS: LazyLock<broadcast::Sender<String>> = LazyLock::new(|| broadcast::channel(64).0);
type End = Pin<Box<dyn Future<Output = ()> + Send>>;
/// A connection, and what cuts it. `sealed`: nothing was sent yet, and what comes first has to be the beginning of an encrypted one.
struct Line<S> { s: S, end: Option<End>, sealed: bool }
/// How every encrypted connection of the web begins: "handshake".
const HANDSHAKE: u8 = 22;
/// Connects on the way this host goes. When you click a link, Windows' engine connects before it says where you are going, so that
/// connection would go the way of the page you leave. Once Aphelion hears that you open this site it is cut, or never finished, and
/// the engine makes a new one before it sends anything.
async fn along<S, F: Future<Output = std::io::Result<S>>>(who: &str, host: &str, port: u16, connect: impl Fn(String) -> F) -> std::io::Result<Line<S>> {
    // Before anything else, so that nothing is missed.
    let news = NEWS.subscribe();
    let ((to, sealed), site) = (way(who, host, port)?, crate::net::site(host).to_string());
    if to == site { return Ok(Line { s: connect(to).await?, end: None, sealed }) }
    let mut end: End = Box::pin(opened(news, site));
    tokio::select! {
        s = connect(to) => Ok(Line { s: s?, end: Some(end), sealed }),
        _ = &mut end => { let (to, sealed) = way(who, host, port)?; Ok(Line { s: connect(to).await?, end: None, sealed }) }
    }
}
/// Comes when this site is opened within a few seconds. After that the connection belongs to the page it came with, for good.
async fn opened(mut news: broadcast::Receiver<String>, site: String) {
    let comes = async { loop { match news.recv().await { Ok(s) if s == site => return, Err(broadcast::error::RecvError::Closed) => std::future::pending().await, _ => {} } } };
    if tokio::time::timeout(std::time::Duration::from_secs(3), comes).await.is_err() { std::future::pending().await }
}
impl<S: AsyncRead + Unpin> AsyncRead for Line<S> {
    fn poll_read(mut self: Pin<&mut Self>, cx: &mut Context<'_>, b: &mut ReadBuf<'_>) -> Poll<std::io::Result<()>> {
        if self.end.as_mut().is_some_and(|e| e.as_mut().poll(cx).is_ready()) { self.end = None; return Poll::Ready(Err(std::io::ErrorKind::ConnectionAborted.into())) }
        Pin::new(&mut self.s).poll_read(cx, b)
    }
}
impl<S: AsyncWrite + Unpin> AsyncWrite for Line<S> {
    fn poll_write(mut self: Pin<&mut Self>, cx: &mut Context<'_>, b: &[u8]) -> Poll<std::io::Result<usize>> {
        if self.sealed && let Some(first) = b.first() {
            if *first != HANDSHAKE { return Poll::Ready(Err(std::io::Error::other("not encrypted"))) }
            self.sealed = false;
        }
        Pin::new(&mut self.s).poll_write(cx, b)
    }
    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> { Pin::new(&mut self.s).poll_flush(cx) }
    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> { Pin::new(&mut self.s).poll_shutdown(cx) }
}

/// Test builds can do everything Tor windows do without Tor: APHELION_PRETOR=1. What asks for a site then gets this computer.
fn pretends() -> bool { cfg!(feature = "drive") && std::env::var_os("APHELION_PRETOR").is_some() }
#[cfg(feature = "drive")]
async fn pretend(l: std::net::TcpListener, secret: String, mut asked: mpsc::UnboundedReceiver<Opened>) {
    let l = tokio::net::TcpListener::from_std(l).unwrap();
    let routes: Routes = Arc::default();
    let reach = move |who: String, host: String, port: u16| { let routes = routes.clone(); async move {
        if host.parse::<std::net::IpAddr>().is_err() { &NAMES } else { &ADDRESSES }.fetch_add(1, Ordering::Relaxed);
        if way(&who, &host, port).is_err() { println!("tor asked {host}:{port} for nobody") }
        along(&who, &host, port, |to| {
            println!("tor asked {host}:{port} for {to}");
            // How many routes there are by now, all windows together.
            route(&routes, &who, to);
            ROUTES.store(routes.lock().unwrap().values().map(|r| r.len() as u32).sum(), Ordering::Relaxed);
            tokio::net::TcpStream::connect(("127.0.0.1", if port == 80 { crate::drive::port() } else { port }))
        }).await
    } };
    loop {
        tokio::select! {
            s = l.accept() => { let (s, who, reach) = (s.unwrap().0, Who::Says(secret.clone()), reach.clone()); tokio::spawn(async move { let _ = socks::connection(s, who, reach).await; }); }
            Some(o) = asked.recv() => { let reach = reach.clone(); tokio::spawn(async move { socks::serve(o, reach).await }); }
        }
    }
}
#[cfg(feature = "drive")]
pub static ROUTES: AtomicU32 = AtomicU32::new(0);

/// Things that open their own connections and could go around the proxy.
pub const GUARD_JS: &str = "(()=>{for(const k of ['RTCPeerConnection','webkitRTCPeerConnection','RTCDataChannel','RTCIceCandidate','WebTransport'])try{delete window[k];if(k in window)Object.defineProperty(window,k,{value:undefined,writable:false,configurable:false})}catch{}
const m=document.createElement('meta');m.httpEquiv='x-dns-prefetch-control';m.content='off';const r=document.documentElement;if(r){r.append(m);m.remove()}})();";
/// Why a page didn't come, when that is because of Tor itself.
pub fn why() -> Option<&'static str> {
    match state() { ON => None, FAILED => Some("Tor can’t connect right now. Aphelion tries again by itself, and doesn’t use your own connection instead."), _ => Some("Tor is still connecting. Try again in a moment.") }
}
/// One of Tor's own sites didn't come, though Tor itself works.
pub const NO_ONION: &str = "This .onion site isn’t online right now, or there is a mistake in its address.";
/// Direct audio and video files can be fetched by macOS itself instead of WebKit, so they stay off here.
/// And every site hears the same language, whatever this Mac speaks.
#[cfg_attr(windows, allow(dead_code))]
pub const GUARD_RULES: &str = r#"[{"trigger":{"url-filter":"^https?://","resource-type":["media"]},"action":{"type":"block"}},{"trigger":{"url-filter":"^https?://"},"action":{"type":"modify-headers","priority":1,"modify-headers":{"request-headers":[{"header":"Accept-Language","operation":"set","value":"en-US,en;q=0.9"}]}}}]"#;

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    #[test]
    fn every_site_has_its_own_way() {
        let mut b = super::Been::default();
        // Nothing opened yet: whoever is asked for stands for itself.
        assert_eq!(b.owner("cdn.example.net"), "example.net");
        b.open("news.bbc.co.uk");
        assert_eq!((b.owner("static.bbc.co.uk"), b.owner("tracker.example")), ("bbc.co.uk".into(), "bbc.co.uk".into()));
        b.open("www.example.org");
        // What came with the second page doesn't go the way of the first, and the first one keeps its own.
        assert_eq!((b.owner("tracker.example"), b.owner("bbc.co.uk")), ("example.org".into(), "bbc.co.uk".into()));
        for i in 0..400 { b.open(&format!("s{i}.example.com.example{i}.net")) }
        assert_eq!(b.sites.len(), 200);
        let r = super::Routes::default();
        let (one, two) = (super::route(&r, "a", "x.org".into()), super::route(&r, "b", "x.org".into()));
        assert!(one != two && one == super::route(&r, "a", "x.org".into()) && one != super::route(&r, "a", "y.org".into()));
    }
    #[test]
    fn a_connection_that_came_too_early_goes_its_own_way() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(async {
            let far = std::sync::Mutex::new(vec![]);
            let connect = |to: String| { let (a, b) = tokio::io::duplex(64); far.lock().unwrap().push((to, b)); async { Ok(a) } };
            let went = || far.lock().unwrap().iter().map(|f| f.0.clone()).collect::<Vec<_>>();
            super::opens("www.first-page.org");
            // It came with the page, and stays when some other site is opened.
            let mut kept = super::along("a", "cdn.pictures-of-it.net", 443, connect).await.unwrap();
            let mut early = super::along("a", "second-page.org", 443, connect).await.unwrap();
            assert_eq!(went(), ["first-page.org", "first-page.org"]);
            super::opens("second-page.org");
            assert!(early.read_u8().await.is_err());
            super::along("a", "second-page.org", 443, connect).await.unwrap();
            assert_eq!(went()[2], "second-page.org");
            kept.write_all(&[super::HANDSHAKE]).await.unwrap(); far.lock().unwrap()[0].1.write_all(b"y").await.unwrap();
            assert_eq!(kept.read_u8().await.unwrap(), b'y');
            // Tor needs a moment to connect. When the site is opened meanwhile, it begins again.
            let slow = |to: String| async move { if to != "third-page.org" { std::future::pending::<()>().await } Ok(tokio::io::duplex(8).0) };
            let (line, _) = tokio::join!(super::along("a", "third-page.org", 443, slow), async { tokio::task::yield_now().await; super::opens("third-page.org") });
            assert!(line.unwrap().end.is_none());
        });
    }
    #[test]
    fn nothing_leaves_unencrypted_unless_you_asked() {
        let mut b = super::Been::default();
        b.open("old.example.org");
        assert!(!b.may("a", "old.example.org") && !b.may("a", "pictures.example.com"));
        assert!(b.may("a", "duckduckgogg42xjoc72x3sjasowoarfbgcmvfimaftt6twagswzczad.onion"));
        b.plain.insert(("a".into(), "example.org".into()));
        assert!(b.may("a", "old.example.org") && b.may("a", "pictures.example.com"));
        // Another window or profile didn't say so.
        assert!(!b.may("b", "old.example.org"));
        b.open("other.example.net");
        assert!(!b.may("a", "other.example.net"));
    }
    #[test]
    fn no_port_lets_it_out_unencrypted() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(async {
            let far = std::sync::Mutex::new(vec![]);
            let connect = |_: String| { let (a, b) = tokio::io::duplex(64); far.lock().unwrap().push(b); async { Ok(a) } };
            super::opens("ports.example-of-it.org");
            let to = |who: &'static str, port: u16| super::along(who, "ports.example-of-it.org", port, connect);
            assert!(to("one", 80).await.is_err());
            for port in [8080, 443, 8443] {
                assert!(to("one", port).await.unwrap().write_all(b"GET / HTTP/1.1\r\n").await.is_err(), "{port}");
                // Not one letter of it got there.
                let mut got = vec![];
                far.lock().unwrap().pop().unwrap().read_to_end(&mut got).await.unwrap();
                assert!(got.is_empty());
                let mut safe = to("one", port).await.unwrap();
                safe.write_all(&[22, 3, 1]).await.unwrap();
                safe.write_all(b"more").await.unwrap();
            }
            super::plainly("one", "ports.example-of-it.org", true);
            assert!(super::may("one", "ports.example-of-it.org") && !super::may("two", "ports.example-of-it.org"));
            for port in [80, 8080] { to("one", port).await.unwrap().write_all(b"GET /").await.unwrap() }
            assert!(to("two", 80).await.is_err() && to("two", 8080).await.unwrap().write_all(b"GET /").await.is_err());
            super::plainly("one", "ports.example-of-it.org", false);
            assert!(to("one", 80).await.is_err());
        });
    }
    /// Needs the internet: cargo test -- --ignored
    #[test]
    #[ignore]
    fn door_leads_through_tor_and_closes() {
        let d = super::door().unwrap();
        let mut s = std::net::TcpStream::connect(("127.0.0.1", d.port)).unwrap();
        let mut b = [0; 2];
        if cfg!(windows) { s.write_all(&[5, 1, 0]).unwrap(); s.read_exact(&mut b).unwrap(); assert_eq!(b, [5, 0]) } else {
            s.write_all(&[&[5, 1, 2, 1, d.name.len() as u8], d.name.as_bytes(), &[d.secret.len() as u8], d.secret.as_bytes()].concat()).unwrap();
            for want in [[5, 2], [1, 0]] { s.read_exact(&mut b).unwrap(); assert_eq!(b, want) }
        }
        let host = b"check.torproject.org";
        super::opens("check.torproject.org");
        super::plainly(&d.name, "check.torproject.org", true);
        s.write_all(&[&[5, 1, 0, 3, host.len() as u8], &host[..], &[0, 80]].concat()).unwrap();
        let mut r = [0; 10];
        s.read_exact(&mut r).unwrap();
        assert_eq!(r[1], 0);
        s.write_all(b"GET / HTTP/1.0\r\nHost: check.torproject.org\r\n\r\n").unwrap();
        let mut got = String::new();
        s.read_to_string(&mut got).unwrap();
        assert!(got.starts_with("HTTP/1."), "{got}");
        let port = d.port;
        drop(d);
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert!(std::net::TcpStream::connect(("127.0.0.1", port)).is_err());
        // The main way in still needs the password.
        let mut s = std::net::TcpStream::connect(("127.0.0.1", super::proxy().unwrap().port)).unwrap();
        s.write_all(&[5, 1, 0]).unwrap();
        s.read_exact(&mut b).unwrap();
        assert_eq!(b, [5, 0xff]);
    }
}
