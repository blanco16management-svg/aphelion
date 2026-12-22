//! DNS messages (RFC 1035): one question out, and the addresses and other names that come back.
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

pub const A: u16 = 1;
const CNAME: u16 = 5;
const SOA: u16 = 6;
pub const AAAA: u16 = 28;

#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    /// None at all means there is no such address.
    pub ips: Vec<IpAddr>,
    /// The names the site is an alias for, in order.
    pub aliases: Vec<String>,
    /// How many seconds this stays true.
    pub ttl: u32,
}

/// None when it can't be a name on the internet. Filled up to an even size, so its length says nothing about the name.
pub fn question(host: &str, kind: u16) -> Option<Vec<u8>> {
    let mut m = vec![0, 0, 1, 0, 0, 1, 0, 0, 0, 0, 0, 1];
    if host.len() > 253 { return None }
    for l in host.split('.') {
        if l.is_empty() || l.len() > 63 || !l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') { return None }
        m.push(l.len() as u8);
        m.extend(l.bytes());
    }
    m.push(0);
    m.extend(kind.to_be_bytes());
    m.extend([0, 1]);
    // An OPT record that holds nothing but padding.
    let fill = 128 - (m.len() + 15) % 128;
    m.extend([0, 0, 41, 16, 0, 0, 0, 0, 0]);
    m.extend((fill as u16 + 4).to_be_bytes());
    m.extend([0, 12]);
    m.extend((fill as u16).to_be_bytes());
    m.resize(m.len() + fill, 0);
    Some(m)
}

struct Reader<'a> { m: &'a [u8], at: usize }
impl Reader<'_> {
    fn u8(&mut self) -> Option<u8> { let b = *self.m.get(self.at)?; self.at += 1; Some(b) }
    fn u16(&mut self) -> Option<u16> { Some(u16::from_be_bytes([self.u8()?, self.u8()?])) }
    fn u32(&mut self) -> Option<u32> { Some((self.u16()? as u32) << 16 | self.u16()? as u32) }
    /// Names may point back at an earlier one. Only ever backwards, so this always ends.
    fn name(&mut self) -> Option<String> {
        let (mut out, mut at, mut end, mut least) = (String::new(), self.at, None, self.at);
        loop {
            let n = *self.m.get(at)? as usize;
            match n >> 6 {
                0 if n == 0 => { self.at = end.unwrap_or(at + 1); return Some(out) }
                0 => {
                    let l = self.m.get(at + 1..at + 1 + n)?;
                    // A dot inside a part would make one name look like another.
                    if !l.iter().all(|b| b.is_ascii_graphic() && *b != b'.') || out.len() + n > 254 { return None }
                    if !out.is_empty() { out.push('.') }
                    out.extend(l.iter().map(|b| b.to_ascii_lowercase() as char));
                    at += 1 + n;
                }
                3 => {
                    let to = (n & 63) << 8 | *self.m.get(at + 1)? as usize;
                    if to >= least { return None }
                    end.get_or_insert(at + 2);
                    (least, at) = (to, to);
                }
                _ => return None,
            }
        }
    }
}

/// Reads the answer to exactly that question. None when it is damaged, answers something else, or the service itself failed.
pub fn answer(m: &[u8], host: &str, kind: u16) -> Option<Answer> {
    let mut r = Reader { m, at: 2 };
    let flags = r.u16()?;
    let (asked, answers, authority) = (r.u16()?, r.u16()?, r.u16()?);
    r.u16()?;
    // An answer, whole, and either fine (0) or "no such name" (3).
    if flags & 0xfa00 != 0x8000 || !matches!(flags & 15, 0 | 3) || asked != 1 { return None }
    if r.name()? != host.to_ascii_lowercase() || r.u16()? != kind || r.u16()? != 1 { return None }
    let (mut ips, mut names, mut calm) = (vec![], vec![], 60);
    for i in 0..answers as usize + authority as usize {
        let (owner, k, class, ttl, n) = (r.name()?, r.u16()?, r.u16()?, r.u32()?, r.u16()? as usize);
        let (from, end) = (r.at, r.at + n);
        let data = m.get(from..end)?;
        match k {
            _ if class != 1 => {}
            A if i < answers as usize && kind == A => ips.push((owner, ttl, IpAddr::from(Ipv4Addr::from(<[u8; 4]>::try_from(data).ok()?)))),
            AAAA if i < answers as usize && kind == AAAA => ips.push((owner, ttl, IpAddr::from(Ipv6Addr::from(<[u8; 16]>::try_from(data).ok()?)))),
            CNAME if i < answers as usize => { let to = r.name()?; if r.at != end { return None } names.push((owner, ttl, to)) }
            // How long "there is nothing here" stays true.
            SOA if n >= 20 => calm = ttl.min(u32::from_be_bytes(data[n - 4..].try_into().ok()?)),
            _ => {}
        }
        r.at = end;
    }
    // Follow the aliases from the name that was asked for; records about anything else don't count.
    let (mut now, mut aliases, mut ttl) = (host.to_ascii_lowercase(), vec![], u32::MAX);
    while let Some((_, t, to)) = names.iter().find(|n| n.0 == now) {
        if aliases.len() > 16 { return None }
        ttl = ttl.min(*t);
        now = to.clone();
        aliases.push(now.clone());
    }
    let mine: Vec<_> = ips.into_iter().filter(|i| i.0 == now).collect();
    let ttl = if mine.is_empty() { calm } else { mine.iter().map(|i| i.1).fold(ttl, u32::min) };
    Some(Answer { ips: mine.into_iter().map(|i| i.2).collect(), aliases, ttl })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn name(n: &str) -> Vec<u8> { n.split('.').flat_map(|l| [&[l.len() as u8], l.as_bytes()].concat()).chain([0]).collect() }
    fn record(owner: &[u8], kind: u16, ttl: u32, data: &[u8]) -> Vec<u8> { [owner, &kind.to_be_bytes(), &[0, 1], &ttl.to_be_bytes(), &(data.len() as u16).to_be_bytes(), data].concat() }
    fn message(flags: u16, host: &str, kind: u16, answers: &[Vec<u8>], authority: &[Vec<u8>]) -> Vec<u8> {
        [&[0, 0], &flags.to_be_bytes()[..], &[0, 1], &(answers.len() as u16).to_be_bytes(), &(authority.len() as u16).to_be_bytes(), &[0, 0], &name(host), &kind.to_be_bytes(), &[0, 1], &answers.concat(), &authority.concat()].concat()
    }
    #[test]
    fn asks_in_even_sizes() {
        for h in ["a.se", "www.a-rather-long-name-for-a-site.example.com"] {
            let q = question(h, AAAA).unwrap();
            assert_eq!(q.len() % 128, 0);
            assert_eq!((&q[..12], &q[12..12 + h.len() + 2]), (&[0, 0, 1, 0, 0, 1, 0, 0, 0, 0, 0, 1][..], &name(h)[..]));
        }
        for h in ["", "a..b", ".se", "å.se", "a b.se", &"a".repeat(64), &["abcdefgh"; 30].join(".")] { assert_eq!(question(h, A), None, "{h}") }
    }
    #[test]
    fn follows_aliases_and_ignores_strangers() {
        // The second name is a pointer to the start of the question's name.
        let m = message(0x8180, "shop.example.com", A, &[
            record(&[0xc0, 12], CNAME, 300, &name("Shop.Hosting.Net")), record(&name("shop.hosting.net"), CNAME, 60, &[&[4][..], b"edge", &[0xc0, 17]].concat()),
            record(&name("edge.example.com"), A, 90, &[1, 2, 3, 4]), record(&name("other.com"), A, 5, &[6, 6, 6, 6]),
        ], &[]);
        assert_eq!(answer(&m, "shop.example.com", A), Some(Answer { ips: vec![[1, 2, 3, 4].into()], aliases: vec!["shop.hosting.net".into(), "edge.example.com".into()], ttl: 60 }));
        // Another question, or another kind, isn't an answer.
        assert_eq!(answer(&m, "example.com", A), None);
        assert_eq!(answer(&m, "shop.example.com", AAAA), None);
    }
    #[test]
    fn nothing_there() {
        let soa = record(&name("se"), SOA, 900, &[name("a.se"), name("b.se"), vec![0; 16], 30u32.to_be_bytes().to_vec()].concat());
        assert_eq!(answer(&message(0x8183, "nope.se", A, &[], &[soa]), "nope.se", A), Some(Answer { ips: vec![], aliases: vec![], ttl: 30 }));
        assert_eq!(answer(&message(0x8180, "nope.se", AAAA, &[], &[]), "nope.se", AAAA).unwrap().ips, Vec::<IpAddr>::new());
        // The service failed, refused, or cut the answer short.
        for flags in [0x8182, 0x8185, 0x8380, 0x0100] { assert_eq!(answer(&message(flags, "nope.se", A, &[], &[]), "nope.se", A), None) }
    }
    #[test]
    fn damaged_answers_never_panic_or_hang() {
        let good = message(0x8180, "a.example.com", A, &[record(&[0xc0, 12], CNAME, 9, &[1, b'b', 0xc0, 14]), record(&name("b.example.com"), A, 9, &[1, 2, 3, 4])], &[]);
        assert_eq!(answer(&good, "a.example.com", A).unwrap().ips.len(), 1);
        for n in 0..good.len() { assert_eq!(answer(&good[..n], "a.example.com", A), None, "cut at {n}") }
        for i in 0..good.len() { for b in [0, 1, 12, 63, 64, 0xc0, 0xff] { let mut m = good.clone(); m[i] = b; let _ = answer(&m, "a.example.com", A); } }
        // A name that points at itself, forwards, or in a circle of aliases.
        for p in [[0xc0, 31], [0xc0, 40], [0xff, 0xff]] { assert_eq!(answer(&message(0x8180, "a.example.com", A, &[record(&p, A, 9, &[1, 2, 3, 4])], &[]), "a.example.com", A), None) }
        assert_eq!(answer(&message(0x8180, "a.se", A, &[record(&name("a.se"), CNAME, 9, &name("b.se")), record(&name("b.se"), CNAME, 9, &name("a.se"))], &[]), "a.se", A), None);
        // Addresses of the wrong size.
        assert_eq!(answer(&message(0x8180, "a.se", A, &[record(&name("a.se"), A, 9, &[1, 2, 3])], &[]), "a.se", A), None);
        // A dot hidden inside a part of a name.
        assert_eq!(answer(&message(0x8180, "a.se", A, &[record(&name("a.se"), CNAME, 9, &[4, b'b', b'.', b's', b'e', 0])], &[]), "a.se", A), None);
    }
}
