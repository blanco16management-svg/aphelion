//! "Hide my location": a Tor client inside Hush, offered to the web engine as a local SOCKS5 proxy.
//! If Tor isn't connected the page waits or fails. It never falls back to the normal connection.
use arti_client::config::TorClientConfigBuilder;
use arti_client::{BootstrapBehavior, TorClient};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use tokio::io::{AsyncReadExt, AsyncWriteExt, copy_bidirectional};
use tokio::net::TcpStream;
use tokio::sync::{mpsc, oneshot};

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

pub fn state() -> u8 {
    STATE.load(Ordering::Relaxed)
}

#[cfg_attr(windows, allow(dead_code))]
pub struct Proxy {
    pub port: u16,
    pub secret: String,
}
static PROXY: OnceLock<Option<Proxy>> = OnceLock::new();

/// Another way in, for engines that can't send a name and password to a proxy (Windows). Each window gets
/// its own, so two of them never share a route. It closes when this is dropped.
#[cfg_attr(not(windows), allow(dead_code))]
pub struct Door { pub port: u16, _open: oneshot::Sender<()> }
type Opened = (std::net::TcpListener, String, oneshot::Receiver<()>);
static DOORS: OnceLock<mpsc::UnboundedSender<Opened>> = OnceLock::new();
#[cfg_attr(not(windows), allow(dead_code))]
pub fn door() -> Option<Door> {
    proxy()?;
    let l = std::net::TcpListener::bind("127.0.0.1:0").ok()?;
    l.set_nonblocking(true).ok()?;
    let port = l.local_addr().ok()?.port();
    let (open, shut) = oneshot::channel();
    DOORS.get()?.send((l, token(), shut)).ok()?;
    Some(Door { port, _open: open })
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
                        eprintln!("hush tor: {e}");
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
                    eprintln!("hush tor: {e}");
                    STATE.store(FAILED, Ordering::Relaxed);
                    tokio::time::sleep(std::time::Duration::from_secs(10)).await;
                    STATE.store(CONNECTING, Ordering::Relaxed);
                }
            }
        }
    });
    let circuits: Arc<Mutex<HashMap<String, Client>>> = Arc::default();
    let secret = Arc::new(secret);
    loop {
        tokio::select! {
            s = l.accept() => {
                let (s, client, circuits, secret) = (s?.0, client.clone(), circuits.clone(), secret.clone());
                tokio::spawn(async move { let _ = connection(s, client, circuits, Who::Says(&secret)).await; });
            }
            Some((l, name, mut shut)) = asked.recv() => {
                let l = tokio::net::TcpListener::from_std(l)?;
                let (client, circuits) = (client.clone(), circuits.clone());
                tokio::spawn(async move {
                    loop {
                        let Ok((s, _)) = (tokio::select! { s = l.accept() => s, _ = &mut shut => { circuits.lock().unwrap().remove(&name); return } }) else { continue };
                        let (client, circuits, name) = (client.clone(), circuits.clone(), name.clone());
                        tokio::spawn(async move { let _ = connection(s, client, circuits, Who::Is(name)).await; });
                    }
                });
            }
        }
    }
}

/// The window behind a connection: known by its door, or by the username it sends with the password.
enum Who<'a> { Is(String), Says(&'a str) }
/// One SOCKS5 connection. Every window has a name, so two of them never share a route.
async fn connection(mut s: TcpStream, client: Client, circuits: Arc<Mutex<HashMap<String, Client>>>, from: Who<'_>) -> std::io::Result<()> {
    let bad = || std::io::Error::other("bad request");
    if s.read_u8().await? != 5 {
        return Err(bad());
    }
    let n = s.read_u8().await?;
    let methods = take(&mut s, n).await?;
    let who;
    if let Who::Is(name) = from {
        s.write_all(&[5, 0]).await?;
        who = name;
    } else if let (Who::Says(secret), true) = (from, methods.contains(&2)) {
        s.write_all(&[5, 2]).await?;
        s.read_u8().await?;
        let n = s.read_u8().await?;
        who = String::from_utf8(take(&mut s, n).await?).map_err(|_| bad())?;
        let n = s.read_u8().await?;
        let ok = take(&mut s, n).await? == secret.as_bytes();
        s.write_all(&[1, !ok as u8]).await?;
        if !ok {
            return Err(bad());
        }
    } else {
        s.write_all(&[5, 0xff]).await?;
        return Err(bad());
    }
    let mut h = [0u8; 4];
    s.read_exact(&mut h).await?;
    let host = match h[3] {
        1 => std::net::Ipv4Addr::from(s.read_u32().await?).to_string(),
        4 => std::net::Ipv6Addr::from(s.read_u128().await?).to_string(),
        3 => {
            let n = s.read_u8().await?;
            String::from_utf8(take(&mut s, n).await?).map_err(|_| bad())?
        }
        _ => return Err(bad()),
    };
    let port = s.read_u16().await?;
    if h[1] != 1 {
        s.write_all(&[5, 7, 0, 1, 0, 0, 0, 0, 0, 0]).await?;
        return Err(bad());
    }
    if h[3] == 3 { &NAMES } else { &ADDRESSES }.fetch_add(1, Ordering::Relaxed);
    let route = circuits.lock().unwrap().entry(who).or_insert_with(|| client.isolated_client()).clone();
    match route.connect((host, port)).await {
        Ok(mut out) => {
            s.write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0]).await?;
            copy_bidirectional(&mut s, &mut out).await?;
            Ok(())
        }
        Err(e) => {
            s.write_all(&[5, 4, 0, 1, 0, 0, 0, 0, 0, 0]).await?;
            Err(std::io::Error::other(e.to_string()))
        }
    }
}

async fn take(s: &mut TcpStream, n: u8) -> std::io::Result<Vec<u8>> {
    let mut b = vec![0; n as usize];
    s.read_exact(&mut b).await?;
    Ok(b)
}

/// Things that open their own connections and could go around the proxy.
pub const GUARD_JS: &str = "(()=>{for(const k of ['RTCPeerConnection','webkitRTCPeerConnection','RTCDataChannel','RTCIceCandidate','WebTransport'])try{Object.defineProperty(window,k,{value:undefined,writable:false,configurable:false})}catch{}
const m=document.createElement('meta');m.httpEquiv='x-dns-prefetch-control';m.content='off';const r=document.documentElement;if(r){r.append(m);m.remove()}})();";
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
        s.write_all(&[5, 1, 0]).unwrap();
        let mut b = [0; 2];
        s.read_exact(&mut b).unwrap();
        assert_eq!(b, [5, 0]);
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
