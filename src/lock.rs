//! The lock of the chat, version 1. The same rules are written three times: here, in the owner's panel and in the app on the owner's iPhone.
//! test/chat-vectors.json holds examples that all three have to open.
//!
//! The owner has one key: X-Wing, which is X25519 and ML-KEM-768 together. Both would have to be broken to get in, the second one also by a
//! quantum computer. You make up 32 random bytes, the chat key. Everything else comes from it with HKDF-SHA256:
//!   id     which chat it is             token   shows the server that it is yours; the server only keeps its hash
//!   user   locks what you write         owner   locks what the owner answers
//! The chat key itself is locked for the owner's key, and that is the only way anyone but the two of you gets it. So an answer that opens can
//! only come from someone who could open the chat key: the owner, whose key is written into Aphelion. The server sees none of it.
//! Every message has its own key, made from 24 random bytes, and is locked with AES-256-GCM. It only opens in its chat, under its own id, from
//! its own side. Before that it is filled up to a multiple of 512 bytes (a picture 65536), so its length says little.
use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use ring::aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey};
use ring::{digest, hkdf};
use x_wing::{EncapsulationKey, TryKeyInit};

const V: &str = "aphelion chat 1 ";
pub fn hex(b: &[u8]) -> String { b.iter().map(|b| format!("{b:02x}")).collect() }
pub fn unhex<const N: usize>(s: &str) -> Option<[u8; N]> {
    if s.len() != 2 * N || !s.bytes().all(|b| b.is_ascii_hexdigit()) { return None }
    let mut out = [0; N];
    for (i, b) in out.iter_mut().enumerate() { *b = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).ok()? }
    Some(out)
}
pub fn random<const N: usize>() -> [u8; N] { let mut b = [0; N]; getrandom::fill(&mut b).expect("random numbers"); b }

struct Len(usize);
impl hkdf::KeyType for Len { fn len(&self) -> usize { self.0 } }
fn derive<const N: usize>(key: &[u8], salt: &[u8], info: &str) -> [u8; N] {
    let mut out = [0; N];
    let info = [V.as_bytes(), info.as_bytes()];
    // Only asks for lengths that HKDF has.
    hkdf::Salt::new(hkdf::HKDF_SHA256, salt).extract(key).expand(&info, Len(N)).and_then(|o| o.fill(&mut out)).expect("a short key");
    out
}
/// 32 bytes of key and 12 of nonce, both made for one single use.
fn gcm(k: &[u8; 44]) -> (LessSafeKey, Nonce) {
    (LessSafeKey::new(UnboundKey::new(&AES_256_GCM, &k[..32]).expect("32 bytes")), Nonce::try_assume_unique_for_key(&k[32..]).expect("12 bytes"))
}

/// The owner's open key, as it is written into Aphelion.
pub struct Owner { open: Vec<u8>, key: EncapsulationKey }
impl Owner {
    pub fn new(b64: &str) -> Option<Owner> { let open = B64.decode(b64.trim()).ok()?; let key = EncapsulationKey::new_from_slice(&open).ok()?; Some(Owner { open, key }) }
    /// Its short name: what both sides can compare.
    pub fn name(&self) -> String { hex(&digest::digest(&digest::SHA256, &self.open).as_ref()[..8]) }
}

/// One chat: its key and what comes from it.
#[derive(Clone)]
pub struct Chat { pub key: [u8; 32], pub id: String, pub token: String, user: [u8; 32], owner: [u8; 32] }
impl Chat {
    pub fn new(key: [u8; 32]) -> Chat { Chat { key, id: hex(&derive::<16>(&key, &[], "id")), token: hex(&derive::<32>(&key, &[], "token")), user: derive(&key, &[], "user"), owner: derive(&key, &[], "owner") } }
    /// The chat key, locked for the owner.
    pub fn lock(&self, to: &Owner) -> String { self.lock_with(to, random()) }
    fn lock_with(&self, to: &Owner, dice: [u8; 64]) -> String {
        let (sealed, secret) = to.key.encapsulate_deterministic(&dice.into());
        let salt = digest::digest(&digest::SHA256, &[&sealed[..], &to.open].concat());
        let (k, nonce) = gcm(&derive(&secret, salt.as_ref(), &format!("lock {}", self.id)));
        let mut key = self.key.to_vec();
        k.seal_in_place_append_tag(nonce, Aad::empty(), &mut key).expect("a short message");
        B64.encode([&sealed[..], &key].concat())
    }
    fn place(&self, mid: &str, mine: bool, pic: bool) -> String { format!("{V}{} {mid} {} {}", self.id, if mine { "owner" } else { "user" }, if pic { "picture" } else { "message" }) }
    fn one(&self, salt: &[u8], mine: bool) -> (LessSafeKey, Nonce) { gcm(&derive(if mine { &self.owner } else { &self.user }, salt, "message")) }
    /// `mine`: from the owner, as the server calls it. `pic`: a picture, not a message.
    fn shut(&self, mid: &str, mine: bool, b: &[u8], pic: bool, salt: [u8; 24]) -> Vec<u8> {
        let step = if pic { 65536 } else { 512 };
        let mut full = (b.len() as u32).to_be_bytes().to_vec();
        full.extend(b);
        full.resize(full.len().div_ceil(step) * step, 0);
        let (k, nonce) = self.one(&salt, mine);
        k.seal_in_place_append_tag(nonce, Aad::from(self.place(mid, mine, pic)), &mut full).expect("not that long");
        [&salt[..], &full].concat()
    }
    fn open(&self, mid: &str, mine: bool, b: &[u8], pic: bool) -> Option<Vec<u8>> {
        let (salt, rest) = b.split_at_checked(24)?;
        let (k, nonce) = self.one(salt, mine);
        let mut rest = rest.to_vec();
        let full = k.open_in_place(nonce, Aad::from(self.place(mid, mine, pic)), &mut rest).ok()?;
        let (n, words) = full.split_first_chunk::<4>()?;
        words.get(..u32::from_be_bytes(*n) as usize).map(<[u8]>::to_vec)
    }
    /// What you write, locked.
    pub fn write(&self, mid: &str, words: &str) -> String { B64.encode(self.shut(mid, false, words.as_bytes(), false, random())) }
    pub fn write_picture(&self, mid: &str, b: &[u8]) -> Vec<u8> { self.shut(mid, false, b, true, random()) }
    /// None: it is broken, or not from who it says.
    pub fn read(&self, mid: &str, mine: bool, body: &str) -> Option<serde_json::Value> { serde_json::from_slice(&self.open(mid, mine, &B64.decode(body).ok()?, false)?).ok() }
    pub fn read_picture(&self, mid: &str, b: &[u8]) -> Option<Vec<u8>> { self.open(mid, false, b, true) }
    /// How you keep it somewhere else: the 32 bytes, eight signs at a time.
    pub fn words(&self) -> String { hex(&self.key).as_bytes().chunks(8).map(|c| std::str::from_utf8(c).unwrap_or("")).collect::<Vec<_>>().join("-") }
    pub fn from_words(s: &str) -> Option<Chat> { unhex(&s.chars().filter(|c| !c.is_whitespace() && *c != '-').collect::<String>().to_lowercase()).map(Chat::new) }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn examples() -> serde_json::Value { serde_json::from_str(include_str!("../test/chat-vectors.json")).unwrap() }
    /// What the panel and the iPhone make is exactly what comes out here.
    #[test]
    fn all_three_locks_are_the_same() {
        let v = examples();
        let s = |k: &str| v[k].as_str().unwrap().to_string();
        let (to, c) = (Owner::new(&s("open")).unwrap(), Chat::new(unhex(&s("key")).unwrap()));
        assert_eq!((to.name(), c.id.clone(), c.token.clone()), (s("name"), s("id"), s("token")));
        assert_eq!(c.lock_with(&to, unhex(&s("dice")).unwrap()), s("lock"));
        for m in v["says"].as_array().unwrap() {
            let (mid, mine, words, body) = (m["mid"].as_str().unwrap(), m["mine"].as_bool().unwrap(), m["words"].as_str().unwrap(), m["body"].as_str().unwrap());
            assert_eq!(c.read(mid, mine, body).unwrap(), serde_json::from_str::<serde_json::Value>(words).unwrap());
            let salt = <[u8; 24]>::try_from(&B64.decode(body).unwrap()[..24]).unwrap();
            assert_eq!(B64.encode(c.shut(mid, mine, words.as_bytes(), false, salt)), body);
            // Another side, another message, one sign changed: nothing opens.
            assert!(c.read(mid, !mine, body).is_none() && c.read("0000000000000000", mine, body).is_none());
            let mut b = B64.decode(body).unwrap(); b[40] ^= 1;
            assert!(c.read(mid, mine, &B64.encode(b)).is_none());
        }
        let p = &v["picture"];
        let (mid, body) = (p["mid"].as_str().unwrap(), B64.decode(p["body"].as_str().unwrap()).unwrap());
        assert_eq!(B64.encode(c.read_picture(mid, &body).unwrap()), p["bytes"].as_str().unwrap());
        assert!(c.open(mid, false, &body, false).is_none() && c.read_picture(mid, &body[..20]).is_none() && c.read_picture(mid, &[]).is_none());
    }
    #[test]
    fn a_new_chat_opens_only_with_its_key() {
        let (a, b) = (Chat::new(random()), Chat::new(random()));
        let m = a.write("00112233445566aa", "{\"k\":\"text\",\"text\":\"Hej\"}");
        assert_eq!(a.read("00112233445566aa", false, &m).unwrap()["text"], "Hej");
        assert!(b.read("00112233445566aa", false, &m).is_none());
        // Short and long messages up to 500 signs look the same from outside.
        assert_eq!(m.len(), a.write("00112233445566aa", &"x".repeat(500)).len());
        assert_ne!(m, a.write("00112233445566aa", "{\"k\":\"text\",\"text\":\"Hej\"}"));
        let again = Chat::from_words(&format!("  {} ", a.words().to_uppercase())).unwrap();
        assert_eq!((again.key, a.words().len()), (a.key, 71));
        for bad in ["", "abc", &a.words()[1..], &format!("{}00", a.words()), "ååååååååååååååååååååååååååååååååååå"] { assert!(Chat::from_words(bad).is_none(), "{bad}") }
    }
}
