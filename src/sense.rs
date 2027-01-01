//! What words mean, worked out on this computer: a small model that knows 50,000 English and Swedish words by 64 numbers each. Words that
//! have to do with each other have numbers alike, in both languages: a puppy is close to a valp, and a steak to garlic.
//! It is made by lists/sense/make.rs. Nothing is asked anywhere, and nothing is written down.
use std::collections::HashMap;
use std::sync::OnceLock;

pub const DIMS: usize = 64;
/// The direction something points in. Two of them are alike when they point the same way.
pub type Sense = [f32; DIMS];
pub const NOTHING: Sense = [0.0; DIMS];
pub fn alike(a: &Sense, b: &Sense) -> f32 { a.iter().zip(b).map(|(a, b)| a * b).sum() }
pub fn unit(v: &mut Sense) { let n = alike(v, v).sqrt(); if n > 1e-6 { v.iter_mut().for_each(|x| *x /= n) } }

static FILE: &[u8] = include_bytes!("sense.bin");
struct Book { common: &'static [u8], numbers: &'static [u8], words: Vec<&'static str> }
fn book() -> &'static Book {
    static B: OnceLock<Book> = OnceLock::new();
    B.get_or_init(|| {
        let n = u32::from_le_bytes(FILE[..4].try_into().unwrap()) as usize;
        let (common, rest) = FILE[4..].split_at(n);
        let (numbers, words) = rest.split_at(n * DIMS / 2);
        Book { common, numbers, words: std::str::from_utf8(words).unwrap_or_default().split('\n').collect() }
    })
}
/// Reads everything once, so that nobody has to wait for it later.
pub fn warm() { topics(); seeds(); }
fn find(w: &str) -> Option<usize> { book().words.binary_search(&w).ok() }
fn sense(i: usize) -> Sense {
    let mut v = NOTHING;
    for (p, b) in v.chunks_mut(2).zip(&book().numbers[i * DIMS / 2..]) { p[0] = (b >> 4) as f32 - 8.0; p[1] = (b & 15) as f32 - 8.0 }
    unit(&mut v);
    v
}
/// How much a word says: "the" nothing at all, "photosynthesis" everything. By how far down it is in the list of the most common ones.
fn says(i: usize) -> f32 { let rank = (book().common[i] as f32 / 15.0).exp2(); rank / (rank + 330.0) }

/// Swedish makes one word out of two: kattsand, cykelhjälm, first and last part with an s or nothing in between. Where it can be cut in
/// several places, the one with the longest short part wins, and then the more common words.
fn halves(w: &str) -> Option<(usize, usize)> {
    let cuts: Vec<usize> = w.char_indices().map(|c| c.0).collect();
    let mut best: Option<(f32, usize, usize)> = None;
    for k in 3..cuts.len().saturating_sub(2) {
        let (a, b) = w.split_at(cuts[k]);
        let Some(y) = form(b) else { continue };
        for (a, n) in [(a, k), (a.strip_suffix('s').unwrap_or(""), k - 1)] {
            if n < 3 { continue }
            let Some(x) = find(a) else { continue };
            let s = n.min(cuts.len() - k) as f32 - (book().common[x] as f32 + book().common[y] as f32) / 90.0;
            if best.is_none_or(|b| s > b.0) { best = Some((s, x, y)) }
        }
    }
    best.map(|b| (b.1, b.2))
}
/// A word, or the one it is a form of: hjälmar, hjälmen and hjälmarna are all a hjälm.
fn form(w: &str) -> Option<usize> {
    if let Some(i) = find(w) { return Some(i) }
    for end in ["arnas", "ernas", "ornas", "arna", "erna", "orna", "ens", "ets", "ing", "ies", "ar", "er", "or", "en", "et", "es", "ed", "na", "s", "n", "t", "a", "r"] {
        let Some(s) = w.strip_suffix(end).filter(|s| s.chars().count() > 2) else { continue };
        for more in ["", "a", "e", "y"] { if let Some(i) = if more.is_empty() { find(s) } else { find(&format!("{s}{more}")) } { return Some(i) } }
    }
    // And the other way around: a löparsko is one of the löparskor.
    if w.chars().count() > 3 { ["r", "n", "s", "er", "ar", "or", "en", "et", "a"].iter().find_map(|e| find(&format!("{w}{e}"))) } else { None }
}
/// The known words in a word, one or two, and how much each of them says.
fn parts(w: &str) -> Vec<(usize, f32)> {
    if let Some(i) = form(w) { return if hidden(i) { vec![] } else { vec![(i, says(i))] } }
    if w.chars().count() < 6 { return vec![] }
    // What it was made of says it a little less surely than a word that is known.
    if let Some((a, b)) = halves(w) { return vec![(a, says(a) * 0.9), (b, says(b) * 0.9)] }
    // Only how it begins is known: bostadsförmedlingen has to do with a bostad.
    let cuts: Vec<usize> = w.char_indices().map(|c| c.0).collect();
    (6..cuts.len().saturating_sub(2)).rev().find_map(|k| { let a = &w[..cuts[k]]; find(a).or_else(|| find(a.strip_suffix('s')?)) }).map(|i| (i, says(i) * 0.5)).into_iter().collect()
}
// While the best settings are looked for, a part of what the topics' words are is forgotten. Otherwise it would trust them too much.
#[cfg(test)]
thread_local!(pub static FORGET: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });
#[cfg(test)]
fn forgotten(i: usize) -> bool { i * 2654435761 % 97 < FORGET.get() }
#[cfg(test)]
fn hidden(i: usize) -> bool { book().common[i] == 223 && forgotten(i) && seeds().contains_key(&i) }
#[cfg(not(test))]
fn forgotten(_: usize) -> bool { false }
#[cfg(not(test))]
fn hidden(_: usize) -> bool { false }

/// What people have tabs about, each with the name a group gets.
struct Topic { name: &'static str, at: Sense }
fn lists() -> impl Iterator<Item = (&'static str, &'static str)> { include_str!("../lists/sense/topics.txt").lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once(": ")) }
fn topics() -> &'static [Topic] {
    static T: OnceLock<Vec<Topic>> = OnceLock::new();
    T.get_or_init(|| lists().map(|(name, words)| {
        let mut at = NOTHING;
        for i in words.split_whitespace().filter_map(find) { let s = sense(i); for k in 0..DIMS { at[k] += s[k] } }
        unit(&mut at);
        Topic { name, at }
    }).collect())
}
/// The words of the topics, and which of them each belongs to.
fn seeds() -> &'static HashMap<usize, Vec<usize>> {
    static S: OnceLock<HashMap<usize, Vec<usize>>> = OnceLock::new();
    S.get_or_init(|| { let mut m: HashMap<usize, Vec<usize>> = HashMap::new(); for (t, (_, words)) in lists().enumerate() { for i in words.split_whitespace().filter_map(find) { m.entry(i).or_default().push(t) } } m })
}

/// What several words mean together.
#[derive(Clone)]
pub struct Meaning {
    /// Where they point, on average.
    pub at: Sense,
    /// How much there was to go by.
    pub heard: f32,
    /// Words that were learned with a topic speak for it directly.
    votes: Vec<f32>,
}
impl Meaning {
    /// Every word counts as much as it says and as much as it is given, and only once.
    pub fn of<'a>(words: impl IntoIterator<Item = (&'a str, f32)>) -> Meaning {
        let mut m = Meaning { at: NOTHING, heard: 0.0, votes: vec![0.0; topics().len()] };
        let mut seen: Vec<&str> = vec![];
        for (w, much) in words {
            if seen.contains(&w) { continue }
            seen.push(w);
            let l = parts(w);
            for (i, n) in &l {
                let (s, n) = (sense(*i), n * much / l.len() as f32);
                for k in 0..DIMS { m.at[k] += s[k] * n }
                m.heard += n;
                if let Some(t) = seeds().get(i).filter(|_| !forgotten(*i)) { for x in t { m.votes[*x] += n / (t.len() as f32).sqrt() } }
            }
        }
        unit(&mut m.at);
        m
    }
    pub fn add(&mut self, other: &Meaning) {
        for (x, y) in self.at.iter_mut().zip(&other.at) { *x = *x * self.heard + y * other.heard }
        unit(&mut self.at);
        self.votes.iter_mut().zip(&other.votes).for_each(|(a, b)| *a += b);
        self.heard += other.heard;
    }
    /// How close it is to every topic.
    fn near(&self, votes: f32) -> Vec<f32> { topics().iter().zip(&self.votes).map(|(t, v)| alike(&self.at, &t.at) + votes * v / (self.heard + 0.5)).collect() }
    /// How much it belongs to each topic, as the root of it: two of these multiplied say how much both are about the same. `sharp`: how much the closest ones stand out from the others. What isn't clearly about any of them,
    /// closer than `clear`, mostly belongs to none, and then all of it together is a lot less than 1.
    pub fn belongs(&self, sharp: f32, clear: f32, votes: f32) -> Vec<f32> {
        let mut l = self.near(votes);
        let top = l.iter().copied().fold(f32::MIN, f32::max);
        l.iter_mut().for_each(|n| *n = ((*n - top) * sharp).exp());
        let sum = l.iter().sum::<f32>() + ((clear - top) * sharp).exp();
        l.iter_mut().for_each(|x| *x = (*x / sum).sqrt());
        l
    }
    /// The topics it is closest to, the best one first, and how close.
    pub fn about(&self, votes: f32) -> Vec<(&'static str, f32)> {
        let mut l: Vec<(&'static str, f32)> = topics().iter().zip(self.near(votes)).map(|(t, n)| (t.name, n)).collect();
        l.sort_by(|a, b| b.1.total_cmp(&a.1));
        l.truncate(3);
        l
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn near(a: &str, b: &str) -> f32 { alike(&Meaning::of([(a, 1.0)]).at, &Meaning::of([(b, 1.0)]).at) }
    #[test]
    fn knows_what_belongs_together() {
        for (a, b, not) in [("sneakers", "adidas", "photosynthesis"), ("valp", "puppy", "mortgage"), ("steak", "vitlök", "processor"), ("fotosyntes", "klorofyll", "sneakers"), ("lägenhet", "mortgage", "guitar"), ("gitarr", "chords", "insomnia"), ("geforce", "ryzen", "garlic")] {
            assert!(near(a, b) > near(a, not) + 0.2, "{a}: {b} {:.2}, {not} {:.2}", near(a, b), near(a, not));
        }
    }
    #[test]
    fn takes_swedish_words_apart() {
        for (w, like) in [("kattsand", "cat"), ("cykelhjälmarna", "bicycle"), ("bostadsförmedlingen", "apartment"), ("sömnsvårigheter", "insomnia")] { assert!(near(w, like) > 0.25, "{w} {:.2}", near(w, like)) }
        assert!(parts("xqzvkw").is_empty() && parts("").is_empty());
    }
    #[test]
    fn every_word_can_be_read() {
        let b = book();
        assert!(b.words.len() > 50000 && b.words.len() == b.common.len() && b.words.is_sorted());
        for t in topics() { assert!(alike(&t.at, &t.at) > 0.9, "{}", t.name) }
        assert!(find("the").is_none_or(|i| says(i) < 0.05) && says(find("chlorophyll").unwrap()) > 0.9);
    }
}
