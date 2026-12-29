use crate::socks::{self, Door, Doors, Opened};
use arti_client::config::TorClientConfigBuilder;
use arti_client::{BootstrapBehavior, DormantMode, TorClient};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tokio::sync::{Notify, mpsc};

type Client = Arc<TorClient<tor_rtcompat::PreferredRuntime>>;

pub const CONNECTING: u8 = 1;
pub const ON: u8 = 2;
pub const FAILED: u8 = 3;
static STATE: AtomicU8 = AtomicU8::new(0);
static AGAIN: Notify = Notify::const_new();
static DOORS: OnceLock<Doors> = OnceLock::new();
static CLIENT: OnceLock<Client> = OnceLock::new();

pub fn state() -> u8 { STATE.load(Ordering::Relaxed) }
/// "Try again" was pressed: don't wait for the next attempt.
pub fn again() { if state() == FAILED { AGAIN.notify_waiters() } }
pub fn rest(rest: bool) { if let Some(c) = CLIENT.get() { c.set_dormant(if rest { DormantMode::Soft } else { DormantMode::Normal }) } }

pub fn token() -> String {
    let mut b = [0u8; 16];
    getrandom::fill(&mut b).expect("random numbers");
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// A way in. Everything through one door shares routes, and nothing with another door.
pub fn door(keep: PathBuf, cache: PathBuf) -> Option<Door> {
    socks::door(DOORS.get_or_init(|| start(keep, cache)))
}

fn start(keep: PathBuf, cache: PathBuf) -> Doors {
    STATE.store(CONNECTING, Ordering::Relaxed);
    let _ = rustls::crypto::ring::default_provider().install_default();
    let (doors, asked) = mpsc::unbounded_channel();
    std::thread::spawn(move || {
        let Ok(rt) = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build() else { return STATE.store(FAILED, Ordering::Relaxed) };
        rt.block_on(async move { if serve(keep, cache, asked).await.is_err() { STATE.store(FAILED, Ordering::Relaxed) } });
    });
    doors
}

async fn serve(keep: PathBuf, cache: PathBuf, mut asked: mpsc::UnboundedReceiver<Opened>) -> Result<(), Box<dyn std::error::Error>> {
    let mut config = TorClientConfigBuilder::from_directories(keep, cache);
    // The folders above the app's own belong to iOS, and Tor would find them odd. No other app can get in there.
    config.storage().permissions().dangerously_trust_everyone();
    let client = TorClient::builder().config(config.build()?).bootstrap_behavior(BootstrapBehavior::OnDemand).create_unbootstrapped()?;
    let _ = CLIENT.set(client.clone());
    let c = client.clone();
    tokio::spawn(async move {
        loop {
            match c.bootstrap().await {
                Ok(()) => return STATE.store(ON, Ordering::Relaxed),
                Err(_) => {
                    STATE.store(FAILED, Ordering::Relaxed);
                    tokio::select! { _ = tokio::time::sleep(Duration::from_secs(10)) => {} _ = AGAIN.notified() => {} }
                    STATE.store(CONNECTING, Ordering::Relaxed);
                }
            }
        }
    });
    while let Some(o) = asked.recv().await {
        let route = client.isolated_client();
        tokio::spawn(socks::serve(o, move |_, host, port| { let route = route.clone(); async move { route.connect((host, port)).await.map_err(|e| std::io::Error::other(e.to_string())) } }));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    /// Needs the internet: cargo test -- --ignored
    #[test]
    #[ignore]
    fn leads_through_tor_with_the_right_password_and_closes() {
        let dir = std::env::temp_dir().join("aphelion-tor-test");
        let d = super::door(dir.join("keep"), dir.join("cache")).unwrap();
        let hello = |secret: &str| {
            let mut s = std::net::TcpStream::connect(("127.0.0.1", d.port)).unwrap();
            s.write_all(&[&[5, 1, 2, 1, d.name.len() as u8], d.name.as_bytes(), &[secret.len() as u8], secret.as_bytes()].concat()).unwrap();
            let mut b = [0; 4];
            s.read_exact(&mut b).unwrap();
            (s, b)
        };
        assert_eq!(hello("wrong").1, [5, 2, 1, 1]);
        let (mut s, b) = hello(&d.secret);
        assert_eq!(b, [5, 2, 1, 0]);
        let host = b"check.torproject.org";
        s.write_all(&[&[5, 1, 0, 3, host.len() as u8], &host[..], &[0, 80]].concat()).unwrap();
        let mut r = [0; 10];
        s.read_exact(&mut r).unwrap();
        assert_eq!(r[1], 0);
        assert_eq!(super::state(), super::ON);
        s.write_all(b"GET / HTTP/1.0\r\nHost: check.torproject.org\r\n\r\n").unwrap();
        let mut got = String::new();
        s.read_to_string(&mut got).unwrap();
        assert!(got.starts_with("HTTP/1."), "{got}");
        let port = d.port;
        drop(d);
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert!(std::net::TcpStream::connect(("127.0.0.1", port)).is_err());
    }
}
