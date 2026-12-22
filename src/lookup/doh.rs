//! One encrypted connection to a lookup service (DNS over HTTPS, RFC 8484), kept open and shared.
//! Two of the three services only speak HTTP/2, so this holds the small part of it that is needed.
use rustls::pki_types::ServerName;
use rustls::{ClientConfig, ClientConnection, RootCertStore};
use std::collections::HashMap;
use std::io::{Error, ErrorKind, Read, Result, Write};
use std::net::IpAddr;
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::{mpsc, oneshot};
use tokio::time::timeout;

pub struct Service { pub name: &'static str, host: &'static str, at: &'static [&'static str] }
/// Reached by fixed addresses, so finding them needs no lookup.
pub const SERVICES: &[Service] = &[
    Service { name: "Quad9", host: "dns.quad9.net", at: &["9.9.9.9", "149.112.112.112", "2620:fe::fe", "2620:fe::9"] },
    Service { name: "Mullvad", host: "dns.mullvad.net", at: &["194.242.2.2", "2a07:e340::2"] },
    Service { name: "Cloudflare", host: "cloudflare-dns.com", at: &["1.1.1.1", "1.0.0.1", "2606:4700:4700::1111", "2606:4700:4700::1001"] },
];

type Ask = (Vec<u8>, oneshot::Sender<Vec<u8>>);
#[derive(Clone)]
pub struct Line(mpsc::Sender<Ask>);
impl Line {
    /// Whichever of the service's addresses answers first.
    pub async fn open(s: &'static Service) -> Result<Line> {
        let ips = s.at.iter().filter_map(|a| a.parse::<IpAddr>().ok()).collect();
        let tcp = super::race(ips, 443, Duration::from_secs(4)).await.ok_or(ErrorKind::TimedOut)?;
        let mut t = timeout(Duration::from_secs(5), Tls::start(tcp, s.host)).await??;
        t.c.writer().write_all(b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n")?;
        // Nothing the service wasn't asked for.
        t.send(SETTINGS, 0, 0, &[0, 2, 0, 0, 0, 0]).await?;
        let (to, asked) = mpsc::channel(64);
        tokio::spawn(run(t, s.host, asked));
        Ok(Line(to))
    }
    pub fn alive(&self) -> bool { !self.0.is_closed() }
    pub fn is(&self, o: &Line) -> bool { self.0.same_channel(&o.0) }
    /// The service's answer, or None when the connection is gone or too slow.
    pub async fn ask(&self, q: Vec<u8>, patience: Duration) -> Option<Vec<u8>> {
        let (tell, told) = oneshot::channel();
        self.0.send((q, tell)).await.ok()?;
        timeout(patience, told).await.ok()?.ok()
    }
}

struct Tls { tcp: TcpStream, c: ClientConnection, plain: Vec<u8>, raw: Vec<u8> }
impl Tls {
    async fn start(tcp: TcpStream, host: &'static str) -> Result<Tls> {
        static CONFIG: OnceLock<Arc<ClientConfig>> = OnceLock::new();
        let config = CONFIG.get_or_init(|| {
            let roots = RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.into() };
            #[allow(deprecated)]
            let mut c = ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider())).with_safe_default_protocol_versions().expect("TLS versions").with_root_certificates(roots).with_no_client_auth();
            c.alpn_protocols = vec![b"h2".to_vec()];
            Arc::new(c)
        });
        let c = ClientConnection::new(config.clone(), ServerName::try_from(host).map_err(Error::other)?).map_err(Error::other)?;
        let mut t = Tls { tcp, c, plain: vec![], raw: vec![0; 16384] };
        while t.c.is_handshaking() { t.flush().await?; if t.c.is_handshaking() { t.fill().await? } }
        if t.c.alpn_protocol() != Some(b"h2") { return Err(Error::other("no HTTP/2")) }
        Ok(t)
    }
    async fn flush(&mut self) -> Result<()> {
        let mut out = vec![];
        while self.c.wants_write() { self.c.write_tls(&mut out)?; }
        self.tcp.write_all(&out).await
    }
    /// Waits for more to arrive. Nothing is lost when the wait is given up.
    async fn fill(&mut self) -> Result<()> {
        let n = self.tcp.read(&mut self.raw).await?;
        if n == 0 { return Err(ErrorKind::UnexpectedEof.into()) }
        let mut new = &self.raw[..n];
        while !new.is_empty() {
            self.c.read_tls(&mut new)?;
            let state = self.c.process_new_packets().map_err(Error::other)?;
            let at = self.plain.len();
            self.plain.resize(at + state.plaintext_bytes_to_read(), 0);
            self.c.reader().read_exact(&mut self.plain[at..])?;
        }
        Ok(())
    }
    async fn send(&mut self, kind: u8, flags: u8, stream: u32, body: &[u8]) -> Result<()> {
        self.c.writer().write_all(&frame(kind, flags, stream, body))?;
        self.flush().await
    }
}

const DATA: u8 = 0;
const HEADERS: u8 = 1;
const RESET: u8 = 3;
const SETTINGS: u8 = 4;
const PING: u8 = 6;
const GOAWAY: u8 = 7;
const WINDOW: u8 = 8;
fn frame(kind: u8, flags: u8, stream: u32, body: &[u8]) -> Vec<u8> {
    [&(body.len() as u32).to_be_bytes()[1..], &[kind, flags], &stream.to_be_bytes(), body].concat()
}
/// The first whole frame in here: kind, flags, stream and what it holds. An error when it is bigger than was agreed.
fn next(b: &mut Vec<u8>) -> Result<Option<(u8, u8, u32, Vec<u8>)>> {
    if b.len() < 9 { return Ok(None) }
    let n = u32::from_be_bytes([0, b[0], b[1], b[2]]) as usize;
    if n > 16384 { return Err(ErrorKind::InvalidData.into()) }
    if b.len() < 9 + n { return Ok(None) }
    let (kind, flags, stream) = (b[3], b[4], u32::from_be_bytes([b[5], b[6], b[7], b[8]]) & 0x7fff_ffff);
    let body = b[9..9 + n].to_vec();
    b.drain(..9 + n);
    Ok(Some((kind, flags, stream, body)))
}
/// GET /dns-query?dns=…, as HTTP/2 writes it.
fn request(host: &str, q: &[u8]) -> Vec<u8> {
    use base64::Engine;
    // 2: GET, 7: https, then 1: the host, 4: the path and 19: what may come back.
    let mut h = vec![0x82, 0x87];
    let mut field = |name: &[u8], v: &str| {
        h.extend(name);
        if v.len() < 127 { h.push(v.len() as u8) } else { let mut n = v.len() - 127; h.push(127); while n > 127 { h.push(n as u8 & 127 | 128); n >>= 7 } h.push(n as u8) }
        h.extend(v.bytes());
    };
    field(&[1], host);
    field(&[4], &format!("/dns-query?dns={}", base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(q)));
    field(&[15, 4], "application/dns-message");
    h
}

async fn run(mut t: Tls, host: &'static str, mut asked: mpsc::Receiver<Ask>) {
    let mut open: HashMap<u32, (Vec<u8>, oneshot::Sender<Vec<u8>>)> = HashMap::new();
    let (mut id, mut eaten, mut last) = (1, 0u32, false);
    loop {
        // Told to leave, and nobody is waiting any more. Closing the channel makes the next question open a new line.
        if last { asked.close(); if open.is_empty() { return } }
        let step = tokio::select! {
            a = asked.recv(), if !last && open.len() < 90 => match a {
                None => return,
                Some((q, tell)) => {
                    open.insert(id, (vec![], tell));
                    id += 2;
                    t.send(HEADERS, 5, id - 2, &request(host, &q)).await
                }
            },
            r = t.fill() => r,
            _ = tokio::time::sleep(Duration::from_secs(90)) => { open.retain(|_, o| !o.1.is_closed()); if open.is_empty() { return } Ok(()) }
        };
        if step.is_err() { return }
        loop {
            let Ok(f) = next(&mut t.plain) else { return };
            let Some((kind, flags, stream, body)) = f else { break };
            let sent = match kind {
                // The headers aren't read: anything but a real answer fails when it is read as one.
                DATA => {
                    eaten += body.len() as u32;
                    let part = if flags & 8 == 0 { &body[..] } else { body.first().and_then(|p| body.get(1..body.len().checked_sub(*p as usize)?)).unwrap_or(&[]) };
                    if let Some(o) = open.get_mut(&stream) { o.0.extend(part) }
                    if eaten > 16000 { let n = std::mem::take(&mut eaten); t.send(WINDOW, 0, 0, &n.to_be_bytes()).await } else { Ok(()) }
                }
                RESET => { open.remove(&stream); Ok(()) }
                SETTINGS if flags & 1 == 0 => t.send(SETTINGS, 1, 0, &[]).await,
                PING if flags & 1 == 0 => t.send(PING, 1, 0, &body).await,
                GOAWAY => { last = true; Ok(()) }
                _ => Ok(()),
            };
            if sent.is_err() { return }
            if matches!(kind, DATA | HEADERS) && flags & 1 == 1 { if let Some((all, tell)) = open.remove(&stream) { let _ = tell.send(all); } }
        }
        last |= id > 1_000_000;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frames_come_out_whole() {
        let mut b = [frame(DATA, 1, 5, b"abc"), frame(PING, 0, 0, &[7; 8])].concat();
        let rest = b.split_off(14);
        assert_eq!(next(&mut b).unwrap(), Some((DATA, 1, 5, b"abc".to_vec())));
        assert_eq!(next(&mut b).unwrap(), None);
        b.extend(rest);
        assert_eq!(next(&mut b).unwrap(), Some((PING, 0, 0, vec![7; 8])));
        assert!(b.is_empty() && next(&mut vec![0xff; 20]).is_err());
    }
    #[test]
    fn long_paths_are_written_right() {
        let r = request("a.b", &[0; 128]);
        assert_eq!(&r[..8], &[0x82, 0x87, 1, 3, b'a', b'.', b'b', 4]);
        // 15 + 171 letters: 127 and 59 more.
        assert_eq!(&r[8..10], &[127, 59]);
        assert_eq!(&r[10..25], b"/dns-query?dns=");
        assert_eq!(&r[10 + 186..13 + 186], &[15, 4, 23]);
    }
}
