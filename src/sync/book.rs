//! What every item looked like when it was last seen, here or on the server. Aphelion itself knows nothing of sync: what is there now is
//! compared with this, and what is different has changed.

use super::lock::{Ring, b64, un64};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Entry {
    pub kind: String,
    pub name: String,
    pub rev: i64,
    pub t: i64,
    pub d: String,
    pub v: Value,
    pub gone: bool,
    /// It changed here, and the server doesn't know yet.
    pub fresh: bool,
    /// Aphelion has it. So when it's missing there, you deleted it.
    pub here: bool,
}
impl Entry {
    pub fn json(&self) -> Value { json!({"k": self.kind, "n": self.name, "r": self.rev, "t": self.t, "d": self.d, "v": self.v, "g": self.gone, "f": self.fresh, "h": self.here}) }
    pub fn from(v: &Value) -> Option<Entry> {
        let s = |k: &str| v[k].as_str().map(String::from);
        Some(Entry { kind: s("k")?, name: s("n")?, rev: v["r"].as_i64()?, t: v["t"].as_i64()?, d: s("d")?, v: v["v"].clone(), gone: v["g"] == true, fresh: v["f"] == true, here: v["h"] == true })
    }
    pub fn text(&self, k: &str) -> &str { self.v[k].as_str().unwrap_or("") }
}

/// Only what a page can be, and never one that is too long.
pub fn web(u: &str) -> bool { (u.starts_with("http://") || u.starts_with("https://")) && u.len() <= 2000 }

#[derive(Default)]
pub struct Book {
    pub items: HashMap<String, Entry>,
    pub rev: i64,
    pub newest: i64,
    /// This device.
    pub me: String,
    /// What has to be written down.
    pub changed: HashSet<String>,
}
/// How many favorites the home screen has room for. The others wait until one goes.
pub const FAVORITES: usize = 12;

impl Book {
    fn next(&mut self, now: i64) -> i64 { self.newest = now.max(self.newest + 1); self.newest }
    pub fn of<'a>(&'a self, kind: &'a str) -> impl Iterator<Item = (&'a String, &'a Entry)> { self.items.iter().filter(move |e| e.1.kind == kind && !e.1.gone) }
    pub fn find(&self, ring: &Ring, kind: &str, name: &str) -> Option<&Entry> { self.items.get(&ring.item(kind, name)).filter(|e| !e.gone) }
    /// Something is like this here now.
    pub fn put(&mut self, ring: &Ring, kind: &str, name: &str, v: Value, now: i64) {
        let id = ring.item(kind, name);
        // Others can know more about it than this version does.
        let same = self.items.get(&id).is_some_and(|e| !e.gone && v.as_object().is_some_and(|v| v.iter().all(|(k, x)| e.v[k] == *x || e.v[k].as_f64().is_some() && e.v[k].as_f64() == x.as_f64())));
        if same {
            if self.items[&id].here { return }
            self.items.get_mut(&id).unwrap().here = true;
        } else {
            let t = self.next(now);
            let e = self.items.entry(id.clone()).or_insert_with(|| Entry { kind: kind.into(), name: name.into(), ..Default::default() });
            if e.gone || !e.v.is_object() { e.v = json!({}) }
            if let Value::Object(v) = v { for (k, x) in v { e.v[k] = x } }
            (e.t, e.d, e.gone, e.fresh, e.here) = (t, self.me.clone(), false, true, true);
        }
        self.changed.insert(id);
    }
    pub fn delete(&mut self, id: &str, now: i64) {
        let t = self.next(now);
        let Some(e) = self.items.get_mut(id).filter(|e| !e.gone) else { return };
        (e.v, e.t, e.d, e.gone, e.fresh, e.here) = (Value::Null, t, self.me.clone(), true, true, false);
        self.changed.insert(id.into());
    }
    /// What Aphelion had of a kind, and hasn't any more.
    pub fn missing(&self, kind: &str, now: &HashSet<String>) -> Vec<String> { self.of(kind).filter(|(id, e)| e.here && !now.contains(*id)).map(|e| e.0.clone()).collect() }
    pub fn is_here(&mut self, id: &str, here: bool) { if let Some(e) = self.items.get_mut(id).filter(|e| e.here != here) { e.here = here; self.changed.insert(id.into()); } }

    /// One item from the server. Gives back its kind when something is different now.
    pub fn take(&mut self, ring: &Ring, i: &Value, now: i64) -> Option<String> {
        let (id, rev) = (i["id"].as_str()?, i["rev"].as_i64()?);
        if rev == 0 {
            // It isn't there any more, so ours is a new one.
            if let Some(e) = self.items.get_mut(id) { e.rev = 0; self.changed.insert(id.into()); }
            return None;
        }
        let what = i["box"].as_str().and_then(un64).and_then(|b| ring.unlock(id, &b));
        let good = what.as_ref().and_then(|w| {
            let (k, v, gone) = (w["k"].as_str()?, &w["v"], w["gone"] == true);
            let name = match k { "favorite" | "bookmark" => v["url"].as_str(), "setting" => v["key"].as_str(), "tabs" => w["d"].as_str(), "recover" => Some("recover"), _ => None };
            // What something says it is and what it is called have to belong together.
            if !gone && name.is_some_and(|n| ring.item(k, n) != id) || self.items.get(id).is_some_and(|e| e.kind != k) { return None }
            Some((k.to_string(), name.or(v["id"].as_str()).unwrap_or("").to_string(), w["t"].as_i64()?, w["d"].as_str()?.to_string(), v.clone(), gone))
        });
        let Some((kind, name, t, d, v, gone)) = good else {
            // It can't be opened here, so it stays as it is, and ours never goes on top of it.
            if let Some(e) = self.items.get_mut(id) { (e.rev, e.fresh) = (rev, false); self.changed.insert(id.into()); }
            return None;
        };
        // A clock that is far ahead would win forever.
        self.newest = self.newest.max(t.min(now + 86_400_000));
        self.changed.insert(id.into());
        if let Some(e) = self.items.get_mut(id) {
            e.rev = rev;
            if e.fresh && (e.t, &e.d) > (t, &d) { return None }
            let same = e.gone == gone && (gone || e.v == v);
            (e.t, e.d, e.fresh) = (t, d, false);
            if same { return None }
            (e.v, e.gone) = (v, gone);
        } else { self.items.insert(id.into(), Entry { kind: kind.clone(), name, rev, t, d, v, gone, ..Default::default() }); }
        Some(kind)
    }
    /// The next ones to send, as many as fit in one go, with the time of each: it can change again while they are on their way.
    pub fn parcel(&self, ring: &Ring) -> Vec<(String, i64, Value)> {
        let mut fresh: Vec<_> = self.items.iter().filter(|e| e.1.fresh).collect();
        fresh.sort_by_key(|e| e.1.t);
        let mut size = 0;
        fresh.into_iter().take(100).map(|(id, e)| {
            let mut w = json!({"k": e.kind, "t": e.t, "d": e.d});
            if e.gone { w["gone"] = json!(true) } else { w["v"] = e.v.clone() }
            let mut i = json!({"id": id, "base": e.rev, "box": b64(&ring.lock(id, &w))});
            if e.gone { i["gone"] = json!(true) }
            size += i["box"].as_str().map_or(0, str::len) + 100;
            (id.clone(), e.t, i, size)
        }).enumerate().take_while(|(n, x)| *n == 0 || x.3 < 900_000).map(|(_, x)| (x.0, x.1, x.2)).collect()
    }
    pub fn sent(&mut self, id: &str, t: i64, rev: i64) {
        let Some(e) = self.items.get_mut(id) else { return };
        e.rev = rev;
        if e.t == t { e.fresh = false }
        self.changed.insert(id.into());
    }
    pub fn favorites(&self) -> Vec<(&String, &Entry)> {
        let mut l: Vec<_> = self.of("favorite").filter(|e| web(&e.1.name)).collect();
        l.sort_by(|a, b| (order(a.1), a.0).cmp(&(order(b.1), b.0)));
        l
    }
}
/// Without one it comes last.
fn order(e: &Entry) -> &str { Some(e.text("order")).filter(|o| !o.is_empty()).unwrap_or("~") }

/// Something that sorts between two others. Nothing: the beginning, or the end.
pub fn between(a: &str, b: &str) -> String {
    const D: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let at = |s: &str, i: usize| s.as_bytes().get(i).and_then(|c| D.iter().position(|d| d == c));
    let (mut out, mut i, mut open) = (String::new(), 0, b.is_empty());
    loop {
        let (x, y) = (at(a, i).unwrap_or(0), if open { 36 } else { at(b, i).unwrap_or(0) });
        if y > x + 1 { out.push(D[(x + y) / 2] as char); return out }
        // No room at this place, so it goes on behind it.
        out.push(D[x] as char);
        if y > x { open = true }
        i += 1;
        if i > 200 { return out + "i" }
    }
}
/// The places in a list. As many as possible keep the one they had, so that moving one changes one.
pub fn places(had: &[Option<String>]) -> Vec<String> {
    let good = |i: usize| had[i].as_deref().filter(|o| !o.is_empty() && !o.ends_with('0') && o.bytes().all(|b| b.is_ascii_digit() || b.is_ascii_lowercase()));
    // The longest row that is in order already.
    let mut best: Vec<(usize, Option<usize>)> = vec![(0, None); had.len()];
    for i in 0..had.len() {
        let Some(o) = good(i) else { continue };
        best[i] = (1, None);
        for j in 0..i { if good(j).is_some_and(|p| p < o) && best[j].0 + 1 > best[i].0 { best[i] = (best[j].0 + 1, Some(j)) } }
    }
    let mut keep = HashSet::new();
    let mut at = (0..had.len()).filter(|i| best[*i].0 > 0).max_by_key(|i| best[*i].0);
    while let Some(i) = at { keep.insert(i); at = best[i].1 }
    let mut out: Vec<String> = vec![];
    for i in 0..had.len() {
        let o = if keep.contains(&i) { had[i].clone().unwrap() } else {
            let next = (i + 1..had.len()).find(|j| keep.contains(j)).and_then(|j| had[j].as_deref()).unwrap_or("");
            between(out.last().map_or("", |s| s), next)
        };
        out.push(o);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn two() -> (Ring, Book, Book) { let r = Ring::new(); (r, Book { me: "a".into(), ..Default::default() }, Book { me: "b".into(), ..Default::default() }) }
    /// As the server does: nothing goes on top of what it doesn't know.
    struct Server(HashMap<String, Value>, i64);
    impl Server {
        fn sync(&mut self, r: &Ring, b: &mut Book) -> Vec<String> {
            let mut kinds: Vec<String> = self.0.values().filter(|i| i["rev"].as_i64() > Some(b.rev)).cloned().collect::<Vec<_>>().iter().filter_map(|i| b.take(r, i, 1000)).collect();
            b.rev = self.1;
            for _ in 0..5 {
                let p = b.parcel(r);
                if p.is_empty() { return kinds }
                for (id, t, i) in p {
                    let was = self.0.get(&id).and_then(|i| i["rev"].as_i64()).unwrap_or(0);
                    if i["base"].as_i64() != Some(was) { let o = self.0.get(&id).cloned().unwrap_or(json!({"id": id, "rev": 0})); kinds.extend(b.take(r, &o, 1000)); continue }
                    self.1 += 1;
                    self.0.insert(id.clone(), json!({"id": id, "rev": self.1, "box": i["box"], "gone": i["gone"]}));
                    b.sent(&id, t, self.1);
                }
            }
            panic!("it never ends")
        }
    }
    #[test]
    fn two_devices_end_up_the_same() {
        let ((r, mut a, mut b), mut s) = (two(), Server(HashMap::new(), 0));
        let m = |t: &str| json!({"url": "https://a.se/", "title": t, "added": 1});
        a.put(&r, "bookmark", "https://a.se/", m("One"), 10);
        a.put(&r, "bookmark", "https://a.se/", m("One"), 11);
        assert_eq!(a.newest, 10);
        s.sync(&r, &mut a);
        assert_eq!(s.sync(&r, &mut b), ["bookmark"]);
        assert_eq!(b.find(&r, "bookmark", "https://a.se/").unwrap().v, m("One"));
        // Both change it without knowing of each other. The later one wins, whoever comes first.
        a.put(&r, "bookmark", "https://a.se/", m("Two"), 20);
        b.put(&r, "bookmark", "https://a.se/", m("Three"), 30);
        for _ in 0..2 { for x in [&mut b, &mut a] { s.sync(&r, x); } }
        for x in [&a, &b] { assert_eq!((x.find(&r, "bookmark", "https://a.se/").unwrap().v.clone(), x.parcel(&r).len()), (m("Three"), 0)) }
        // Deleted in one, and it comes back in neither.
        let id = r.item("bookmark", "https://a.se/");
        b.is_here(&id, true);
        assert_eq!(b.missing("bookmark", &HashSet::new()), [id.clone()]);
        b.delete(&id, 40);
        for x in [&mut b, &mut a] { s.sync(&r, x); }
        assert!(a.find(&r, "bookmark", "https://a.se/").is_none() && a.items[&id].gone);
        // The server forgot it: ours is new again.
        a.put(&r, "bookmark", "https://a.se/", m("Four"), 50);
        s.0.clear();
        s.sync(&r, &mut a);
        assert_eq!(s.0.len(), 1);
    }
    #[test]
    fn what_cant_be_opened_is_left_alone() {
        let ((r, mut a, _), other) = (two(), Ring::new());
        let id = r.item("setting", "accent");
        a.put(&r, "setting", "accent", json!({"key": "accent", "value": "Pink"}), 5);
        let strange = |i: &str, w: Value| json!({"id": i, "rev": 7, "box": b64(&r.lock(i, &w))});
        assert_eq!(a.take(&r, &json!({"id": id, "rev": 7, "box": b64(&other.lock(&id, &json!({"k": "setting", "t": 9, "d": "z", "v": {"key": "accent", "value": "Green"}})))}), 9), None);
        assert!(a.parcel(&r).is_empty() && a.items[&id].text("value") == "Pink");
        // A server that swaps two items, or calls one something else.
        assert_eq!(a.take(&r, &strange("00", json!({"k": "setting", "t": 9, "d": "z", "v": {"key": "accent", "value": "Green"}})), 9), None);
        assert_eq!(a.items.len(), 1);
        // A clock years ahead doesn't take the others along.
        a.take(&r, &strange(&id, json!({"k": "setting", "t": 9_000_000_000_000_i64, "d": "z", "v": {"key": "accent", "value": "Green"}})), 9);
        assert_eq!(a.newest, 9 + 86_400_000);
        assert_eq!(Entry::from(&a.items[&id].json()).unwrap(), a.items[&id]);
    }
    #[test]
    fn there_is_always_room_between() {
        for (a, b) in [("", ""), ("", "1"), ("a", "b"), ("a", ""), ("z", ""), ("az", "b"), ("a", "a1"), ("", "01"), ("zzz", ""), ("i", "ii")] {
            let m = between(a, b);
            assert!(m.as_str() > a && (b.is_empty() || m.as_str() < b) && !m.ends_with('0'), "{a} {m} {b}");
        }
        let (mut a, b) = (between("", ""), String::new());
        for _ in 0..60 { let n = between(&a, &b); assert!(n > a); a = n }
        let mut b = between("", "");
        for _ in 0..60 { let n = between("", &b); assert!(n < b); b = n }
        let had = |l: &[&str]| l.iter().map(|s| Some(s.to_string()).filter(|s| !s.is_empty())).collect::<Vec<_>>();
        assert_eq!(places(&had(&["b", "d", "f"])), ["b", "d", "f"]);
        // The last one went to the front: only that one changes.
        let p = places(&had(&["f", "b", "d"]));
        assert_eq!(p[1..], ["b", "d"]);
        for l in [&["", "", ""][..], &["d", "c", "b"], &["", "a", "a", ""], &["x", "", "y"]] { let p = places(&had(l)); assert!(p.windows(2).all(|w| w[0] < w[1]), "{p:?}") }
    }
}
