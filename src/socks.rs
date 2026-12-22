//! The local side of every route: a SOCKS5 proxy only Aphelion's own web engine can use.
//! What happens behind it, Tor or encrypted lookups, is up to whoever opens the door.
use std::future::Future;
use std::io::{Error, Result};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, copy_bidirectional};
use tokio::net::TcpStream;
use tokio::sync::{mpsc, watch};

/// A way in for one profile or window. Dropping it closes the port and cuts everything that went through it.
pub struct Door {
    pub port: u16,
    #[cfg_attr(windows, allow(dead_code))]
    pub name: String,
    #[cfg_attr(windows, allow(dead_code))]
    pub secret: String,
    _open: watch::Sender<()>,
}
pub struct Opened { l: std::net::TcpListener, pub name: String, secret: String, shut: watch::Receiver<()> }
pub type Doors = mpsc::UnboundedSender<Opened>;

/// Windows' engine can't send a name and password to a proxy, so there the port number is all there is.
const LOCKED: bool = !cfg!(windows);

/// None if the local port couldn't be opened.
pub fn door(to: &Doors) -> Option<Door> {
    let l = std::net::TcpListener::bind("127.0.0.1:0").ok()?;
    l.set_nonblocking(true).ok()?;
    let port = l.local_addr().ok()?.port();
    let (open, shut) = watch::channel(());
    let d = Door { port, name: crate::tor::token(), secret: crate::tor::token(), _open: open };
    to.send(Opened { l, name: d.name.clone(), secret: d.secret.clone(), shut }).ok()?;
    Some(d)
}

/// Takes connections until the door is closed. `reach` gets who asks, the name and the port.
pub async fn serve<S, F>(o: Opened, reach: impl Fn(String, String, u16) -> F + Clone + Send + 'static)
where S: AsyncRead + AsyncWrite + Unpin + Send, F: Future<Output = Result<S>> + Send + 'static {
    let Ok(l) = tokio::net::TcpListener::from_std(o.l) else { return };
    let mut shut = o.shut;
    loop {
        let s = tokio::select! { s = l.accept() => s, _ = shut.changed() => return };
        let Ok((s, _)) = s else { tokio::time::sleep(std::time::Duration::from_millis(50)).await; continue };
        let (reach, mut shut) = (reach.clone(), shut.clone());
        let who = if LOCKED { Who::Named(o.name.clone(), o.secret.clone()) } else { Who::Is(o.name.clone()) };
        tokio::spawn(async move { tokio::select! { _ = connection(s, who, reach) => {}, _ = shut.changed() => {} } });
    }
}

/// Who is behind a connection: known by the port it came in through, by the user name it sends with the
/// password, or both.
pub enum Who { Is(String), Says(String), Named(String, String) }

fn bad() -> Error { Error::other("bad request") }
async fn take(s: &mut TcpStream) -> Result<Vec<u8>> {
    let mut b = vec![0; s.read_u8().await? as usize];
    s.read_exact(&mut b).await?;
    Ok(b)
}
async fn word(s: &mut TcpStream) -> Result<String> { String::from_utf8(take(s).await?).map_err(|_| bad()) }

/// One connection from the web engine, from its greeting to its end.
pub async fn connection<S, F>(mut s: TcpStream, from: Who, reach: impl FnOnce(String, String, u16) -> F) -> Result<()>
where S: AsyncRead + AsyncWrite + Unpin, F: Future<Output = Result<S>> {
    let first = s.read_u8().await?;
    // Aphelion's own downloads on Windows speak the other proxy language.
    if let (b'C', Who::Is(name)) = (first, &from) { return tunnel(s, name.clone(), reach).await }
    if first != 5 { return Err(bad()) }
    let methods = take(&mut s).await?;
    let who = match from {
        Who::Is(name) => { s.write_all(&[5, 0]).await?; name }
        Who::Says(_) | Who::Named(..) if !methods.contains(&2) => { s.write_all(&[5, 0xff]).await?; return Err(bad()) }
        Who::Says(ref secret) | Who::Named(_, ref secret) => {
            s.write_all(&[5, 2]).await?;
            s.read_u8().await?;
            let (user, pass) = (word(&mut s).await?, take(&mut s).await?);
            let ok = pass == secret.as_bytes() && !matches!(&from, Who::Named(n, _) if *n != user);
            s.write_all(&[1, !ok as u8]).await?;
            if !ok { return Err(bad()) }
            user
        }
    };
    let mut h = [0u8; 4];
    s.read_exact(&mut h).await?;
    let host = match h[3] {
        1 => std::net::Ipv4Addr::from(s.read_u32().await?).to_string(),
        4 => std::net::Ipv6Addr::from(s.read_u128().await?).to_string(),
        3 => word(&mut s).await?,
        _ => return Err(bad()),
    };
    let port = s.read_u16().await?;
    if h[1] != 1 {
        s.write_all(&[5, 7, 0, 1, 0, 0, 0, 0, 0, 0]).await?;
        return Err(bad());
    }
    match reach(who, host, port).await {
        Ok(mut out) => {
            s.write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0]).await?;
            copy_bidirectional(&mut s, &mut out).await.map(|_| ())
        }
        Err(e) => {
            s.write_all(&[5, 4, 0, 1, 0, 0, 0, 0, 0, 0]).await?;
            Err(e)
        }
    }
}

/// "CONNECT host:port HTTP/1.1". The C is already read.
async fn tunnel<S, F>(mut s: TcpStream, who: String, reach: impl FnOnce(String, String, u16) -> F) -> Result<()>
where S: AsyncRead + AsyncWrite + Unpin, F: Future<Output = Result<S>> {
    let mut head = vec![b'C'];
    while !head.ends_with(b"\r\n\r\n") {
        if head.len() > 4000 { return Err(bad()) }
        head.push(s.read_u8().await?);
    }
    let head = String::from_utf8(head).map_err(|_| bad())?;
    let (host, port) = head.strip_prefix("CONNECT ").and_then(|h| h.split(' ').next()).and_then(|h| h.rsplit_once(':')).ok_or_else(bad)?;
    let port = port.parse().map_err(|_| bad())?;
    match reach(who, host.trim_matches(['[', ']']).into(), port).await {
        Ok(mut out) => {
            s.write_all(b"HTTP/1.1 200 OK\r\n\r\n").await?;
            copy_bidirectional(&mut s, &mut out).await.map(|_| ())
        }
        Err(e) => {
            s.write_all(b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\n\r\n").await?;
            Err(e)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    fn say(port: u16, parts: &[&[u8]], n: usize) -> Vec<u8> {
        let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.set_read_timeout(Some(std::time::Duration::from_secs(5))).unwrap();
        s.write_all(&parts.concat()).unwrap();
        // Everything asked for, in however many pieces it comes.
        let mut b = vec![];
        let _ = s.take(n as u64).read_to_end(&mut b);
        b
    }
    #[test]
    fn only_with_the_right_name_and_password_and_only_while_open() {
        let echo = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let there = echo.local_addr().unwrap().port();
        std::thread::spawn(move || for s in echo.incoming() { let mut s = s.unwrap(); std::thread::spawn(move || { let mut b = [0; 64]; while let Ok(n) = s.read(&mut b) { if n == 0 || s.write_all(&b[..n]).is_err() { break } } }); });
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().unwrap();
        let (to, mut doors) = mpsc::unbounded_channel();
        rt.spawn(async move { while let Some(o) = doors.recv().await { tokio::spawn(serve(o, |_, h, p| async move { if h == "nowhere" { Err(bad()) } else { TcpStream::connect((h, p)).await } })); } });
        let d = door(&to).unwrap();
        let name = |n: &str, p: &str| [&[1, n.len() as u8], n.as_bytes(), &[p.len() as u8], p.as_bytes()].concat();
        let ask = |h: &str, p: u16| [&[5, 1, 0, 3, h.len() as u8], h.as_bytes(), &p.to_be_bytes()].concat();
        // Windows' engine only says hello.
        let (hello, yes) = if LOCKED { ([&[5, 1, 2][..], &name(&d.name, &d.secret)].concat(), vec![5, 2, 1, 0]) } else { (vec![5, 1, 0], vec![5, 0]) };
        if LOCKED {
            assert_eq!(say(d.port, &[&[5, 1, 0]], 2), [5, 0xff]);
            assert_eq!(say(d.port, &[&[5, 1, 2], &name("someone", &d.secret)], 4), [5, 2, 1, 1]);
            assert_eq!(say(d.port, &[&[5, 1, 2], &name(&d.name, "wrong")], 4), [5, 2, 1, 1]);
        }
        assert_eq!(say(d.port, &[b"GET / HTTP/1.1\r\n\r\n"], 9), b"");
        assert_eq!(say(d.port, &[&hello, &ask("nowhere", 1)], yes.len() + 10)[yes.len()..][..2], [5, 4]);
        // Goes through, and is cut the moment the door closes.
        let mut s = std::net::TcpStream::connect(("127.0.0.1", d.port)).unwrap();
        s.set_read_timeout(Some(std::time::Duration::from_secs(5))).unwrap();
        s.write_all(&[hello, ask("127.0.0.1", there)].concat()).unwrap();
        let mut b = vec![0; yes.len() + 10];
        s.read_exact(&mut b).unwrap();
        assert_eq!(b[..yes.len() + 2], [&yes[..], &[5, 0]].concat());
        s.write_all(b"hello").unwrap();
        s.read_exact(&mut b[..5]).unwrap();
        assert_eq!(&b[..5], b"hello");
        let port = d.port;
        drop(d);
        assert_eq!(s.read(&mut b).unwrap_or(0), 0);
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert!(std::net::TcpStream::connect(("127.0.0.1", port)).is_err());
    }
}
