//! "Use Tor": a Tor client inside Aphelion, offered to the web engine as a local SOCKS5 proxy.
//! If Tor isn't connected the page waits or fails. It never falls back to the normal connection.
use crate::socks::{self, Door, Doors, Opened, Who};
use arti_client::config::TorClientConfigBuilder;
use arti_client::{BootstrapBehavior, DataStream, TorClient};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use tokio::sync::mpsc;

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
            STATE.store(CONNECTING, Ordering::Relaxed);
            #[allow(deprecated)]
            let _ = rustls::crypto::ring::default_provider().install_default();
            let (doors, asked) = mpsc::unbounded_channel();
            let _ = DOORS.set(doors);
            std::thread::spawn(move || {
                let Ok(rt) = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build() else { return STATE.store(FAILED, Ordering::Relaxed) };
                rt.block_on(async move {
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
    let circuits: Arc<Mutex<HashMap<String, Client>>> = Arc::default();
    let reach = { let circuits = circuits.clone(); move |who, host, port| reach(client.clone(), circuits.clone(), who, host, port) };
    loop {
        tokio::select! {
            s = l.accept() => {
                let (s, who, reach) = (s?.0, Who::Says(secret.clone()), reach.clone());
                tokio::spawn(async move { let _ = socks::connection(s, who, reach).await; });
            }
            Some(o) = asked.recv() => {
                let (name, circuits, reach) = (o.name.clone(), circuits.clone(), reach.clone());
                tokio::spawn(async move { socks::serve(o, reach).await; circuits.lock().unwrap().remove(&name); });
            }
        }
    }
}

/// Every window and profile has a name, so two of them never share a route.
async fn reach(client: Client, circuits: Arc<Mutex<HashMap<String, Client>>>, who: String, host: String, port: u16) -> std::io::Result<DataStream> {
    if host.parse::<std::net::IpAddr>().is_err() { &NAMES } else { &ADDRESSES }.fetch_add(1, Ordering::Relaxed);
    let route = circuits.lock().unwrap().entry(who).or_insert_with(|| client.isolated_client()).clone();
    route.connect((host, port)).await.map_err(|e| std::io::Error::other(e.to_string()))
}

/// Things that open their own connections and could go around the proxy.
pub const GUARD_JS: &str = "(()=>{for(const k of ['RTCPeerConnection','webkitRTCPeerConnection','RTCDataChannel','RTCIceCandidate','WebTransport'])try{Object.defineProperty(window,k,{value:undefined,writable:false,configurable:false})}catch{}
const m=document.createElement('meta');m.httpEquiv='x-dns-prefetch-control';m.content='off';const r=document.documentElement;if(r){r.append(m);m.remove()}})();";
/// Why a page didn't come, when that is because of Tor itself.
pub fn why() -> Option<&'static str> {
    match state() { ON => None, FAILED => Some("Tor can’t connect right now. Aphelion tries again by itself, and doesn’t use your own connection instead."), _ => Some("Tor is still connecting. Try again in a moment.") }
}
/// One of Tor's own sites didn't come, though Tor itself works.
pub const NO_ONION: &str = "This .onion site isn’t online right now, or there is a mistake in its address.";
/// Direct audio and video files can be fetched by macOS itself instead of WebKit, so they stay off here.
#[cfg_attr(windows, allow(dead_code))]
pub const GUARD_RULES: &str = r#"[{"trigger":{"url-filter":"^https?://","resource-type":["media"]},"action":{"type":"block"}}]"#;

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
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
