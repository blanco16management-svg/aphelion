//! A connection that stays open, so that news arrives at once: a WebSocket, straight or through the local door of the route Everyday
//! takes. Two threads for each: one waits for what comes, one for what goes, and both sleep in between.

use crate::plat;
use base64::Engine as _;
use base64::prelude::BASE64_STANDARD;
use std::cell::RefCell;
use std::collections::HashMap;
use std::io::{Error, ErrorKind, Read, Result, Write};
use std::net::{Shutdown, TcpStream, ToSocketAddrs};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

/// How Everyday reaches the internet right now.
#[derive(Clone, Debug)]
pub enum Road { Straight, Door { port: u16, who: Option<(String, String)> }, /// Its route isn't there, and it never goes another way.
    #[cfg_attr(windows, allow(dead_code))]
    Shut }
#[derive(Debug, PartialEq)]
pub enum News { Open, Text(String), /// Why it ended: the code the other side gave, the status of an answer that wasn't yes, or 0.
    Gone(u16) }

/// Larger than anything the server sends.
const MOST: usize = 2_000_000;
type Tell = Box<dyn FnMut(News)>;
thread_local!(static OPEN: RefCell<HashMap<u32, Option<Tell>>> = RefCell::default());

pub struct Wire { id: u32, out: mpsc::Sender<Option<String>>, tcp: Arc<Mutex<Option<TcpStream>>> }
impl Wire {
    /// `url`: wss://…, or ws:// for a test on this computer. `tell` hears everything on the main thread, until this is dropped.
    pub fn open(url: String, key: Option<String>, road: Road, tell: impl FnMut(News) + 'static) -> Wire {
        let id = crate::app::next_id();
        OPEN.with(|o| o.borrow_mut().insert(id, Some(Box::new(tell))));
        let (out, wait) = mpsc::channel();
        let tcp = Arc::new(Mutex::new(None));
        let held = tcp.clone();
        std::thread::spawn(move || {
            let say = move |n: News| plat::on_main(move || hear(id, n));
            let why = run(&url, key.as_deref(), &road, &held, wait, &say).unwrap_or(0);
            say(News::Gone(why));
        });
        Wire { id, out, tcp }
    }
    pub fn send(&self, text: String) { self.out.send(Some(text)).ok(); }
}
impl Drop for Wire {
    fn drop(&mut self) {
        // At the very end there is nothing left to tell.
        OPEN.try_with(|o| if let Ok(mut o) = o.try_borrow_mut() { o.remove(&self.id); }).ok();
        self.out.send(None).ok();
        // What was said last still goes out.
        let tcp = self.tcp.clone();
        std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(800)); if let Some(t) = tcp.lock().unwrap().take() { t.shutdown(Shutdown::Both).ok(); } });
    }
}
fn hear(id: u32, n: News) {
    // It can close itself while it hears something.
    let Some(mut tell) = OPEN.with(|o| o.borrow_mut().get_mut(&id).and_then(Option::take)) else { return };
    tell(n);
    OPEN.with(|o| if let Some(t) = o.borrow_mut().get_mut(&id) { *t = Some(tell) });
}

fn bad(s: &str) -> Error { Error::new(ErrorKind::InvalidData, s) }
fn reach(host: &str, port: u16, road: &Road) -> Result<TcpStream> {
    let wait = Duration::from_secs(20);
    let to = |a: (&str, u16)| -> Result<TcpStream> {
        let mut last = bad("no address");
        for a in a.to_socket_addrs()? { match TcpStream::connect_timeout(&a, wait) { Ok(t) => return Ok(t), Err(e) => last = e } }
        Err(last)
    };
    let (door, who) = match road { Road::Straight => return to((host, port)), Road::Shut => return Err(bad("shut")), Road::Door { port, who } => (*port, who) };
    let mut t = to(("127.0.0.1", door))?;
    t.set_read_timeout(Some(Duration::from_secs(45)))?;
    let read = |t: &mut TcpStream, n: usize| -> Result<Vec<u8>> { let mut b = vec![0; n]; t.read_exact(&mut b)?; Ok(b) };
    t.write_all(&[5, 1, if who.is_some() { 2 } else { 0 }])?;
    if read(&mut t, 2)?[1] == 2 {
        let (n, p) = who.as_ref().ok_or_else(|| bad("no name"))?;
        t.write_all(&[&[1, n.len() as u8], n.as_bytes(), &[p.len() as u8], p.as_bytes()].concat())?;
        if read(&mut t, 2)?[1] != 0 { return Err(bad("refused")) }
    }
    t.write_all(&[&[5, 1, 0, 3, host.len() as u8], host.as_bytes(), &port.to_be_bytes()].concat())?;
    let a = read(&mut t, 4)?;
    if a[1] != 0 { return Err(bad("not reached")) }
    let rest = match a[3] { 1 => 6, 4 => 18, _ => read(&mut t, 1)?[0] as usize + 2 };
    read(&mut t, rest)?;
    Ok(t)
}

/// The one side of a connection that knows how it is encrypted. Without: a test.
struct Safe { tls: Option<Mutex<rustls::ClientConnection>>, tcp: TcpStream }
impl Safe {
    /// Waits for something, without keeping the other thread from sending. Nothing more: it is over.
    fn read(&self, into: &mut Vec<u8>) -> Result<bool> {
        let mut raw = [0; 16 * 1024];
        let n = (&self.tcp).read(&mut raw)?;
        if n == 0 { return Ok(false) }
        let Some(tls) = &self.tls else { into.extend(&raw[..n]); return Ok(true) };
        let mut c = tls.lock().unwrap();
        let mut from = &raw[..n];
        while !from.is_empty() {
            c.read_tls(&mut from)?;
            let s = c.process_new_packets().map_err(|_| bad("tls"))?;
            let mut b = vec![0; s.plaintext_bytes_to_read()];
            c.reader().read_exact(&mut b)?;
            into.extend(b);
        }
        // Its own answers, like for new keys.
        while c.wants_write() { c.write_tls(&mut &self.tcp)?; }
        Ok(true)
    }
    fn write(&self, b: &[u8]) -> Result<()> {
        let Some(tls) = &self.tls else { return (&self.tcp).write_all(b) };
        let mut c = tls.lock().unwrap();
        c.writer().write_all(b)?;
        while c.wants_write() { c.write_tls(&mut &self.tcp)?; }
        Ok(())
    }
}
/// One frame from us. They always go out mixed with a random number.
fn frame(kind: u8, data: &[u8]) -> Vec<u8> {
    let mut b = vec![0x80 | kind];
    match data.len() { n if n < 126 => b.push(0x80 | n as u8), n if n < 65536 => { b.push(0x80 | 126); b.extend((n as u16).to_be_bytes()) } n => { b.push(0x80 | 127); b.extend((n as u64).to_be_bytes()) } }
    let m = super::lock::random::<4>();
    b.extend(m);
    b.extend(data.iter().enumerate().map(|(i, d)| d ^ m[i % 4]));
    b
}
/// The first whole frame in `b`: whether it is the last of its message, its kind and what is in it, and how long it was.
#[allow(clippy::type_complexity)]
fn parse(b: &[u8]) -> Result<Option<(bool, u8, Vec<u8>, usize)>> {
    if b.len() < 2 { return Ok(None) }
    if b[0] & 0x70 != 0 || b[1] & 0x80 != 0 { return Err(bad("frame")) }
    let (n, at) = match b[1] & 127 { 126 if b.len() < 4 => return Ok(None), 127 if b.len() < 10 => return Ok(None), 126 => (u16::from_be_bytes([b[2], b[3]]) as usize, 4), 127 => (u64::from_be_bytes(b[2..10].try_into().unwrap()).min(usize::MAX as u64 / 2) as usize, 10), n => (n as usize, 2) };
    if n > MOST { return Err(bad("too long")) }
    Ok((b.len() >= at + n).then(|| (b[0] & 0x80 != 0, b[0] & 15, b[at..at + n].to_vec(), at + n)))
}

#[allow(deprecated)]
fn run(url: &str, key: Option<&str>, road: &Road, held: &Arc<Mutex<Option<TcpStream>>>, wait: mpsc::Receiver<Option<String>>, say: &dyn Fn(News)) -> Result<u16> {
    let u = url::Url::parse(url).map_err(|_| bad("url"))?;
    let (host, safe) = (u.host_str().ok_or_else(|| bad("host"))?, u.scheme() == "wss");
    let port = u.port().unwrap_or(if safe { 443 } else { 80 });
    let tcp = reach(host, port, road)?;
    tcp.set_nodelay(true)?;
    *held.lock().unwrap() = Some(tcp.try_clone()?);
    tcp.set_read_timeout(Some(Duration::from_secs(30)))?;
    tcp.set_write_timeout(Some(Duration::from_secs(30)))?;
    let tls = if safe {
        let roots = rustls::RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.into() };
        let c = rustls::ClientConfig::builder_with_provider(rustls::crypto::ring::default_provider().into()).with_safe_default_protocol_versions().map_err(|_| bad("tls"))?.with_root_certificates(roots).with_no_client_auth();
        let mut c = rustls::ClientConnection::new(c.into(), host.to_string().try_into().map_err(|_| bad("name"))?).map_err(|_| bad("tls"))?;
        while c.is_handshaking() { c.complete_io(&mut &tcp)?; }
        Some(Mutex::new(c))
    } else { None };
    let line = Arc::new(Safe { tls, tcp });
    let nonce = BASE64_STANDARD.encode(super::lock::random::<16>());
    let (path, own) = (&u[url::Position::BeforePath..url::Position::AfterQuery], &u[url::Position::BeforeHost..url::Position::AfterPort]);
    let auth = key.map(|k| format!("Authorization: Bearer {k}\r\n")).unwrap_or_default();
    line.write(format!("GET {path} HTTP/1.1\r\nHost: {own}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: {nonce}\r\nUser-Agent: Aphelion\r\n{auth}\r\n").as_bytes())?;
    let mut b = vec![];
    let end = loop {
        if let Some(i) = b.windows(4).position(|w| w == b"\r\n\r\n") { break i }
        if b.len() > 32_000 || !line.read(&mut b)? { return Err(bad("answer")) }
    };
    let head = String::from_utf8_lossy(&b[..end]).to_string();
    b.drain(..end + 4);
    let status = head.split(' ').nth(1).and_then(|s| s.parse::<u16>().ok()).unwrap_or(0);
    if status != 101 { return Ok(status) }
    let want = BASE64_STANDARD.encode(ring::digest::digest(&ring::digest::SHA1_FOR_LEGACY_USE_ONLY, format!("{nonce}258EAFA5-E914-47DA-95CA-C5AB0DC85B11").as_bytes()));
    if !head.lines().filter_map(|l| l.split_once(':')).any(|(k, v)| k.eq_ignore_ascii_case("sec-websocket-accept") && v.trim() == want) { return Err(bad("accept")) }
    // It says something every 50 seconds, so a longer silence means that nobody is there.
    line.tcp.set_read_timeout(Some(Duration::from_secs(120)))?;
    say(News::Open);
    let to = line.clone();
    std::thread::spawn(move || {
        loop {
            let done = match wait.recv_timeout(Duration::from_secs(50)) {
                Ok(Some(t)) => to.write(&frame(1, t.as_bytes())).is_err(),
                Err(mpsc::RecvTimeoutError::Timeout) => to.write(&frame(1, b"ping")).is_err(),
                Ok(None) | Err(_) => { to.write(&frame(8, &1000u16.to_be_bytes())).ok(); true }
            };
            if done { break }
        }
    });
    let mut whole: Vec<u8> = vec![];
    loop {
        while let Some((last, kind, data, n)) = parse(&b)? {
            b.drain(..n);
            match kind {
                0..=2 => {
                    whole.extend(data);
                    if whole.len() > MOST { return Err(bad("too long")) }
                    if last { let t = String::from_utf8(std::mem::take(&mut whole)).map_err(|_| bad("text"))?; if t != "pong" { say(News::Text(t)) } }
                }
                8 => { line.write(&frame(8, &data[..data.len().min(2)])).ok(); return Ok(if data.len() >= 2 { u16::from_be_bytes([data[0], data[1]]) } else { 1005 }) }
                9 => line.write(&frame(10, &data))?,
                _ => {}
            }
        }
        if !line.read(&mut b)? { return Ok(1006) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frames_are_read_piece_by_piece() {
        // From the server they come as they are.
        let f = |n: usize| { let mut b = vec![0x81]; match n { n if n < 126 => b.push(n as u8), n => { b.push(126); b.extend((n as u16).to_be_bytes()) } } b.extend(vec![b'a'; n]); b };
        for n in [0, 1, 125, 126, 4000] {
            let b = f(n);
            assert_eq!(parse(&b).unwrap().unwrap(), (true, 1, vec![b'a'; n], b.len()));
            for cut in [0, 1, b.len() - 1] { assert!(parse(&b[..cut.min(b.len() - 1)]).unwrap().is_none()) }
        }
        assert!(parse(&[0x81, 127, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff]).is_err() && parse(&[0xc1, 0]).is_err() && parse(&[0x81, 0x81, 0, 0, 0, 0, 0]).is_err());
        let m = frame(1, b"hello");
        assert_eq!((m[0], m[1], m.len()), (0x81, 0x85, 11));
        assert_eq!(m[6..].iter().enumerate().map(|(i, b)| b ^ m[2 + i % 4]).collect::<Vec<_>>(), b"hello");
        assert_eq!((frame(1, &[0; 200])[1], frame(1, &[0; 70000])[1]), (0xfe, 0xff));
    }
}
