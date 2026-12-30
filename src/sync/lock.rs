//! What makes sync private: everything is locked here before it leaves, and the server never has a key. The same as sync/PROTOCOL.md
//! says, and vectors.json has fixed values both sides are tested with.

use base64::Engine as _;
use base64::prelude::BASE64_URL_SAFE_NO_PAD as B64;
use ring::{aead, digest, hkdf, hmac};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use x25519_dalek::{PublicKey, StaticSecret};

pub type Key = [u8; 32];

pub fn hex(b: &[u8]) -> String { b.iter().map(|b| format!("{b:02x}")).collect() }
#[cfg(test)]
pub fn unhex(s: &str) -> Option<Vec<u8>> { (s.len() % 2 == 0 && s.is_ascii()).then(|| (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect())? }
pub fn b64(b: &[u8]) -> String { B64.encode(b) }
pub fn un64(s: &str) -> Option<Vec<u8>> { B64.decode(s.trim_end_matches('=')).ok() }
pub fn random<const N: usize>() -> [u8; N] { let mut b = [0; N]; getrandom::fill(&mut b).expect("random numbers"); b }
fn key32(b: &[u8]) -> Option<Key> { b.try_into().ok() }

pub fn hkdf(ikm: &[u8], salt: &[u8], info: &[u8]) -> Key {
    let mut out = [0; 32];
    hkdf::Salt::new(hkdf::HKDF_SHA256, salt).extract(ikm).expand(&[info], hkdf::HKDF_SHA256).and_then(|k| k.fill(&mut out)).expect("32 bytes");
    out
}
fn aes(key: &Key) -> aead::LessSafeKey { aead::LessSafeKey::new(aead::UnboundKey::new(&aead::AES_256_GCM, key).expect("32 bytes")) }
fn shut(key: &Key, nonce: [u8; 12], about: &str, data: &[u8]) -> Vec<u8> {
    let mut b = data.to_vec();
    aes(key).seal_in_place_append_tag(aead::Nonce::assume_unique_for_key(nonce), aead::Aad::from(about.as_bytes()), &mut b).expect("small enough");
    b
}
fn open(key: &Key, nonce: &[u8], about: &str, data: &[u8]) -> Option<Vec<u8>> {
    let mut b = data.to_vec();
    let n = aes(key).open_in_place(aead::Nonce::assume_unique_for_key(nonce.try_into().ok()?), aead::Aad::from(about.as_bytes()), &mut b).ok()?.len();
    b.truncate(n);
    Some(b)
}
pub fn public(mine: &Key) -> Key { *PublicKey::from(&StaticSecret::from(*mine)).as_bytes() }
/// None for a key that would give the same answer to everyone.
fn shared(mine: &Key, theirs: &Key) -> Option<Key> { let s = StaticSecret::from(*mine).diffie_hellman(&PublicKey::from(*theirs)); s.was_contributory().then(|| *s.as_bytes()) }

pub fn token_hash(token: &str) -> String { hex(digest::digest(&digest::SHA256, format!("aphelion sync token {token}").as_bytes()).as_ref()) }

// ── the ring ──

/// The secret of everything one person syncs.
#[derive(Clone, PartialEq)]
pub struct Ring { pub space: String, pub id: Key, pub keys: BTreeMap<u32, Key> }
impl Ring {
    pub fn new() -> Ring { Ring { space: hex(&random::<16>()), id: random(), keys: BTreeMap::from([(1, random())]) } }
    pub fn json(&self) -> Value { json!({"space": self.space, "idKey": b64(&self.id), "keys": self.keys.iter().map(|(e, k)| (e.to_string(), json!(b64(k)))).collect::<Map<_, _>>()}) }
    pub fn from(v: &Value) -> Option<Ring> {
        let space = v["space"].as_str().filter(|s| s.len() == 32 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))?.to_string();
        let keys = v["keys"].as_object()?.iter().map(|(e, k)| Some((e.parse().ok()?, key32(&un64(k.as_str()?)?)?))).collect::<Option<BTreeMap<u32, Key>>>()?;
        (!keys.is_empty()).then_some(Ring { space, id: key32(&un64(v["idKey"].as_str()?)?)?, keys })
    }
    pub fn epoch(&self) -> u32 { self.keys.last_key_value().map_or(0, |k| *k.0) }
    /// What the server calls an item. It can't tell from this what it is.
    pub fn item(&self, kind: &str, name: &str) -> String { hex(&hmac::sign(&hmac::Key::new(hmac::HMAC_SHA256, &self.id), format!("{kind}\n{name}").as_bytes()).as_ref()[..16]) }
    pub fn lock(&self, item: &str, what: &Value) -> Vec<u8> { self.lock_with(item, self.epoch(), what, random()) }
    fn lock_with(&self, item: &str, epoch: u32, what: &Value, nonce: [u8; 12]) -> Vec<u8> {
        let mut plain = what.to_string().into_bytes();
        // Filled up, so that the size doesn't say how long an address is.
        plain.resize(plain.len().div_ceil(256) * 256, b' ');
        let key = hkdf(&self.keys[&epoch], &[], b"aphelion sync box");
        let mut out = vec![1];
        out.extend(epoch.to_be_bytes());
        out.extend(nonce);
        out.extend(shut(&key, nonce, &format!("aphelion sync 1|{}|{item}|{epoch}", self.space), &plain));
        out
    }
    pub fn unlock(&self, item: &str, b: &[u8]) -> Option<Value> {
        if b.len() < 33 || b[0] != 1 { return None }
        let epoch = u32::from_be_bytes(b[1..5].try_into().ok()?);
        let key = hkdf(self.keys.get(&epoch)?, &[], b"aphelion sync box");
        serde_json::from_slice(&open(&key, &b[5..17], &format!("aphelion sync 1|{}|{item}|{epoch}", self.space), &b[17..])?).ok()
    }
}

// ── connecting ──

/// One code, for one try.
pub struct Code { pub pair: [u8; 16], mine: Key, pub public: Key, secret: [u8; 16] }
impl Code {
    pub fn new() -> Code { Code::with(random(), random(), random()) }
    fn with(pair: [u8; 16], mine: Key, secret: [u8; 16]) -> Code { Code { pair, mine, public: public(&mine), secret } }
    pub fn text(&self) -> String { format!("https://aphelionbrowser.com/pair#{}", b64(&[&[1][..], &self.pair, &self.public, &self.secret].concat())) }
    /// What only these two know, once the phone has sent its key.
    pub fn key(&self, phone: &[u8]) -> Option<Key> { let phone = key32(phone)?; Some(self.mix(&shared(&self.mine, &phone)?, &phone)) }
    fn mix(&self, s: &Key, phone: &Key) -> Key { hkdf(s, &self.secret, &[b"aphelion sync pair", &self.pair[..], &self.public, phone].concat()) }
}
/// Both show this number. When it is the same, nobody stands between them.
pub fn number(key: &Key) -> String { let b = hkdf(key, &[], b"aphelion sync number"); format!("{:06}", u32::from_be_bytes([b[0], b[1], b[2], b[3]]) % 1_000_000) }
pub fn pair_box(key: &Key, side: &str, n: u32, what: &Value) -> Vec<u8> { pair_box_with(key, side, n, what, random()) }
fn pair_box_with(key: &Key, side: &str, n: u32, what: &Value, nonce: [u8; 12]) -> Vec<u8> { [&nonce[..], &shut(key, nonce, &format!("{side}|{n}"), what.to_string().as_bytes())].concat() }
pub fn pair_open(key: &Key, side: &str, n: u32, b: &[u8]) -> Option<Value> { if b.len() < 28 { return None } serde_json::from_slice(&open(key, &b[..12], &format!("{side}|{n}"), &b[12..])?).ok() }

// ── a new key for the devices that stay ──

fn about(space: &str, device: &str, epoch: u32) -> String { format!("aphelion sync lock|{space}|{device}|{epoch}") }
/// The ring, for one device. `old`: the key that was there before, so that the server can't make one of these itself.
pub fn lock_ring(theirs: &Key, old: &Key, device: &str, ring: &Ring) -> Option<Vec<u8>> { lock_ring_with(theirs, old, device, ring, random(), random()) }
fn lock_ring_with(theirs: &Key, old: &Key, device: &str, ring: &Ring, once: Key, nonce: [u8; 12]) -> Option<Vec<u8>> {
    let key = hkdf(&[&shared(&once, theirs)?[..], old].concat(), &[], b"aphelion sync lock");
    Some([&public(&once)[..], &nonce, &shut(&key, nonce, &about(&ring.space, device, ring.epoch()), ring.json().to_string().as_bytes())].concat())
}
pub fn unlock_ring(mine: &Key, old: &Key, space: &str, device: &str, epoch: u32, b: &[u8]) -> Option<Ring> {
    if b.len() < 60 { return None }
    let key = hkdf(&[&shared(mine, &key32(&b[..32])?)?[..], old].concat(), &[], b"aphelion sync lock");
    Ring::from(&serde_json::from_slice(&open(&key, &b[32..44], &about(space, device, epoch), &b[44..])?).ok()?).filter(|r| r.space == space)
}

// ── the recovery code ──

const LETTERS: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
pub fn new_code() -> String { random::<25>().iter().map(|b| LETTERS[*b as usize & 31] as char).collect() }
/// However somebody typed it.
pub fn typed(s: &str) -> Option<String> {
    let c: String = s.to_uppercase().chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| match c { 'O' => '0', 'I' | 'L' => '1', c => c }).collect();
    (c.len() == 25 && c.bytes().all(|b| LETTERS.contains(&b))).then_some(c)
}
pub fn spaced(c: &str) -> String { c.as_bytes().chunks(5).map(|c| String::from_utf8_lossy(c)).collect::<Vec<_>>().join(" ") }
pub struct Recover { pub id: String, pub token: String, pub key: Key, pub auth: Key }
pub fn from_code(code: &str) -> Recover {
    let of = |w: &str| hkdf(code.as_bytes(), &[], format!("aphelion sync recover {w}").as_bytes());
    Recover { id: hex(&of("id")[..16]), token: hex(&of("token")), key: of("key"), auth: of("auth") }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn v() -> Value { serde_json::from_str(include_str!("vectors.json")).unwrap() }
    fn h<const N: usize>(v: &Value) -> [u8; N] { unhex(v.as_str().unwrap()).unwrap().try_into().unwrap() }
    fn ring(v: &Value) -> Ring { Ring { space: v["space"].as_str().unwrap().into(), id: h(&v["idKey"]), keys: BTreeMap::from([(1, h(&v["K1"]))]) } }

    #[test]
    fn boxes_are_the_ones_the_phone_makes() {
        let (v, r) = (v(), ring(&v()));
        let i = &v["item"];
        let id = r.item("favorite", i["what"]["v"]["url"].as_str().unwrap());
        assert_eq!(json!(id), i["id"]);
        assert_eq!(json!(token_hash(v["token"].as_str().unwrap())), v["tokenHash"]);
        // The fields can stand in another order, so what was locked there is what is locked here again.
        let b = un64(i["box"].as_str().unwrap()).unwrap();
        assert_eq!(r.unlock(&id, &b).unwrap(), i["what"]);
        let key = hkdf(&r.keys[&1], &[], b"aphelion sync box");
        let about = format!("aphelion sync 1|{}|{id}|1", r.space);
        assert_eq!(shut(&key, h(&v["nonce"]), &about, i["plain"].as_str().unwrap().as_bytes()), b[17..]);
        // And our own opens again, is filled up, and only as the item it is.
        let mine = r.lock(&id, &i["what"]);
        assert_eq!((mine.len() - 17 - 16) % 256, 0);
        assert_eq!(r.unlock(&id, &mine).unwrap(), i["what"]);
        assert!(r.unlock("00", &mine).is_none() && r.unlock(&id, &mine[..40]).is_none() && r.unlock(&id, &[]).is_none());
    }
    #[test]
    fn a_code_gives_both_the_same_number() {
        let v = v();
        let p = &v["pair"];
        let c = Code::with(h(&p["id"]), h(&p["computer"]), h(&p["secret"]));
        assert_eq!(json!(hex(&c.public)), p["computerPub"]);
        assert_eq!(json!(c.text()), p["qr"]);
        let phone: Key = h(&p["phonePub"]);
        let k = c.key(&phone).unwrap();
        assert_eq!(json!(hex(&k)), p["key"]);
        assert_eq!(c.mix(&shared(&h(&p["phone"]), &c.public).unwrap(), &phone), k);
        assert_eq!(json!(number(&k)), p["number"]);
        assert_eq!(pair_open(&k, "phone", 0, &un64(p["box"].as_str().unwrap()).unwrap()).unwrap(), p["hello"]);
        let b = pair_box(&k, "computer", 1, &p["hello"]);
        assert!(pair_open(&k, "computer", 1, &b).is_some() && pair_open(&k, "computer", 0, &b).is_none() && pair_open(&k, "phone", 1, &b).is_none());
        // A key that would make the answer known to everyone.
        assert!(c.key(&[0; 32]).is_none() && c.key(&[1]).is_none());
    }
    #[test]
    fn a_new_key_only_opens_for_who_had_the_old_one() {
        let v = v();
        let (l, space, device) = (&v["lock"], v["space"].as_str().unwrap(), v["device"].as_str().unwrap());
        let (mine, k1): (Key, Key) = (h(&l["mine"]), h(&v["K1"]));
        let r = Ring::from(&l["ring"]).unwrap();
        assert_eq!(r.json(), l["ring"]);
        assert_eq!(json!(hex(&public(&mine))), l["pub"]);
        assert!(unlock_ring(&mine, &k1, space, device, 2, &un64(l["lock"].as_str().unwrap()).unwrap()).unwrap() == r);
        let b = lock_ring(&public(&mine), &k1, device, &r).unwrap();
        assert!(unlock_ring(&mine, &k1, space, device, 2, &b).unwrap() == r);
        assert!(unlock_ring(&mine, &h(&v["K2"]), space, device, 2, &b).is_none() && unlock_ring(&mine, &k1, space, device, 3, &b).is_none());
    }
    #[test]
    fn the_recovery_code_is_read_however_it_is_typed() {
        let v = v();
        let (r, c) = (&v["recover"], v["recover"]["code"].as_str().unwrap());
        let f = from_code(c);
        assert_eq!(json!([f.id, f.token, hex(&f.key), hex(&public(&f.key)), hex(&f.auth)]), json!([r["id"], r["token"], r["key"], r["pub"], r["auth"]]));
        assert_eq!(typed(&spaced(c)).as_deref(), Some(c));
        assert_eq!(typed(" oi234-56789 abcde fghjk mnpqr ").as_deref(), Some(c));
        assert_eq!(typed("0123"), None);
        assert_eq!(typed(&new_code()).map(|c| c.len()), Some(25));
    }
}
