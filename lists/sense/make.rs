//! Makes src/sense.bin: what 50,000 English and Swedish words mean, small enough to ship. Nothing but this file and the two word lists:
//!   rustc -O --edition 2024 lists/sense/make.rs -o /tmp/make && /tmp/make <folder with wiki.en.part and wiki.sv.part> [check]
//! The lists are the first 150 MB each of wiki.en.align.vec and wiki.sv.align.vec from fastText (Facebook, Inc., CC BY-SA 3.0),
//! https://fasttext.cc/docs/en/aligned-vectors.html. What comes out is made from them, so it is under CC BY-SA as well.
//! 1. Every language loses the direction that only says which language it is.
//! 2. What the words of one topic in topics.txt differ in hardly counts any more. What tells topics apart stays.
//! 3. Everyday words and words that clearly belong to a topic stay, villages and surnames go.
//! 4. Of 300 numbers a word the 64 that say the most are left, with four bits each.
use std::{collections::HashMap, thread};
const N: usize = 300;
const DIMS: usize = 64;
const WORDS: usize = 50000;
/// How carefully step 2 presses. Found with `check`, where the words that are asked for were never learned from.
const SOFT: f64 = 1.0;
struct Word { w: String, rank: usize, v: Vec<f32> }
type Topics = Vec<(String, Vec<String>)>;

fn dot(a: &[f32], b: &[f32]) -> f32 { a.iter().zip(b).map(|(a, b)| a * b).sum() }
fn unit(v: &mut [f32]) { let n = dot(v, v).sqrt().max(1e-9); v.iter_mut().for_each(|x| *x /= n) }
fn read(path: String) -> Vec<Word> {
    let bytes = std::fs::read(path).unwrap();
    let text = String::from_utf8_lossy(&bytes);
    let lines: Vec<&str> = text.lines().skip(1).collect();
    let part = lines.len().div_ceil(5);
    let mut out: Vec<Word> = thread::scope(|s| lines.chunks(part).enumerate().map(|(c, l)| s.spawn(move || l.iter().enumerate().filter_map(|(k, l)| {
        let (w, rest) = l.split_once(' ')?;
        let n = w.chars().count();
        if !(2..=22).contains(&n) || !w.chars().all(|c| c.is_ascii_lowercase() || "åäöéüøæèáóñç".contains(c)) { return None }
        let mut v: Vec<f32> = rest.split(' ').filter_map(|x| x.parse().ok()).collect();
        unit(&mut v);
        (v.len() == N).then(|| Word { w: w.into(), rank: c * part + k, v })
    }).collect::<Vec<_>>())).collect::<Vec<_>>().into_iter().flat_map(|t| t.join().unwrap()).collect());
    let few: Vec<&Word> = out.iter().filter(|x| (300..9000).contains(&x.rank)).collect();
    let m: Vec<f32> = (0..N).map(|k| few.iter().map(|x| x.v[k]).sum::<f32>() / few.len() as f32).collect();
    for x in &mut out { x.v.iter_mut().zip(&m).for_each(|(a, b)| *a -= b); unit(&mut x.v) }
    out
}
/// A word both languages have counts where it is more common.
fn index(all: &[Word]) -> HashMap<&str, usize> { let mut b: HashMap<&str, usize> = HashMap::new(); for (i, x) in all.iter().enumerate() { let e = b.entry(&x.w).or_insert(i); if all[*e].rank > x.rank { *e = i } } b }
fn middle<'a>(l: impl Iterator<Item = &'a Vec<f32>>) -> Vec<f32> { let mut m: Vec<f32> = vec![]; for v in l { if m.is_empty() { m = vec![0f32; v.len()] } m.iter_mut().zip(v).for_each(|(a, b)| *a += b) } unit(&mut m); m }
fn lower(groups: &[Vec<&Vec<f32>>], soft: f64) -> Vec<Vec<f64>> {
    let mut c = vec![vec![0f64; N]; N];
    for l in groups.iter().filter(|l| l.len() > 2) {
        let m: Vec<f32> = (0..N).map(|k| l.iter().map(|v| v[k]).sum::<f32>() / l.len() as f32).collect();
        for v in l { for i in 0..N { let a = (v[i] - m[i]) as f64; for j in 0..=i { c[i][j] += a * (v[j] - m[j]) as f64 } } }
    }
    let tr = (0..N).map(|i| c[i][i]).sum::<f64>() / N as f64;
    let mut l = vec![vec![0f64; N]; N];
    for i in 0..N { for j in 0..=i { let s = c[i][j] / tr + if i == j { soft } else { 0.0 } - (0..j).map(|k| l[i][k] * l[j][k]).sum::<f64>(); l[i][j] = if i == j { s.sqrt() } else { s / l[j][j] } } }
    l
}
fn press(v: &[f32], l: &[Vec<f64>]) -> Vec<f32> {
    let mut y = vec![0f64; N];
    for i in 0..N { y[i] = (v[i] as f64 - (0..i).map(|k| l[i][k] * y[k]).sum::<f64>()) / l[i][i] }
    let mut y: Vec<f32> = y.into_iter().map(|a| a as f32).collect(); unit(&mut y); y
}
fn axes(all: &[Vec<f32>]) -> Vec<Vec<f32>> {
    let c: Vec<Vec<f32>> = thread::scope(|s| (0..6).map(|t| s.spawn(move || (0..N).filter(|i| i % 6 == t).map(|i| (i, (0..N).map(|j| all.iter().step_by(2).map(|v| v[i] * v[j]).sum::<f32>()).collect::<Vec<f32>>())).collect::<Vec<_>>())).collect::<Vec<_>>().into_iter().flat_map(|t| t.join().unwrap()).collect::<std::collections::BTreeMap<_, _>>().into_values().collect());
    let mut q: Vec<Vec<f32>> = (0..DIMS).map(|i| (0..N).map(|j| ((i * 7919 + j * 104729 + 13) % 1009) as f32 / 1009.0 - 0.5).collect()).collect();
    for _ in 0..40 {
        q = q.iter().map(|v| c.iter().map(|r| dot(r, v)).collect()).collect();
        for i in 0..DIMS { for j in 0..i { let d = dot(&q[i], &q[j]); let b = q[j].clone(); q[i].iter_mut().zip(&b).for_each(|(a, b)| *a -= d * b) } unit(&mut q[i]) }
    }
    q
}
/// A fifth of every topic is hidden, from learning as well. Is its own topic still the closest to a hidden word, or among the closest three?
fn check(all: &[Word], t: &Topics) {
    let at = index(all);
    thread::scope(|s| { let l: Vec<_> = [f64::INFINITY, 3.0, 1.0, 0.5, 0.25].map(|soft| { let at = &at; s.spawn(move || {
        let (mut one, mut three, mut n) = (0, 0, 0);
        for fold in 0..5 {
            let hidden = |w: &str| w.bytes().map(|b| b as usize * 31).sum::<usize>() % 5 == fold;
            let seen: Vec<Vec<&Vec<f32>>> = t.iter().map(|t| t.1.iter().filter(|w| !hidden(w)).filter_map(|w| at.get(&**w)).map(|i| &all[*i].v).collect()).collect();
            let l = soft.is_finite().then(|| lower(&seen, soft));
            let go = |v: &Vec<f32>| l.as_ref().map_or_else(|| v.clone(), |l| press(v, l));
            let mid: Vec<Vec<f32>> = seen.iter().map(|l| { let l: Vec<Vec<f32>> = l.iter().map(|v| go(v)).collect(); middle(l.iter()) }).collect();
            for (k, x) in t.iter().enumerate() { for w in x.1.iter().filter(|w| hidden(w)) { let Some(i) = at.get(&**w) else { continue };
                let v = go(&all[*i].v); let mine = dot(&mid[k], &v);
                let better = mid.iter().enumerate().filter(|(j, m)| *j != k && !m.is_empty() && !t[*j].1.contains(w) && dot(m, &v) > mine).count();
                n += 1; one += (better == 0) as u32; three += (better < 3) as u32
            } }
        }
        format!("pressed {soft}: {:.1}% in their own topic, {:.1}% in the first three, of {n} words", one as f32 * 100.0 / n as f32, three as f32 * 100.0 / n as f32)
    }) }).into_iter().collect(); for t in l { println!("{}", t.join().unwrap()) } });
}
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let here = std::path::Path::new(file!()).parent().unwrap();
    let (mut all, more) = thread::scope(|s| { let a = s.spawn(|| read(format!("{}/wiki.en.part", args[1]))); let b = s.spawn(|| read(format!("{}/wiki.sv.part", args[1]))); (a.join().unwrap(), b.join().unwrap()) });
    all.extend(more);
    let t: Topics = std::fs::read_to_string(here.join("topics.txt")).unwrap().lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()).map(|l| { let (n, w) = l.split_once(": ").unwrap(); let mut w: Vec<String> = w.split_whitespace().map(String::from).collect(); w.sort(); w.dedup(); (n.into(), w) }).collect();
    if args.get(2).is_some_and(|a| a == "check") { return check(&all, &t) }
    let at = index(&all);
    let l = lower(&t.iter().map(|t| t.1.iter().filter_map(|w| at.get(&**w)).map(|i| &all[*i].v).collect()).collect::<Vec<_>>(), SOFT);
    let mut one: Vec<(&str, usize)> = at.iter().map(|(w, i)| (*w, *i)).collect(); one.sort();
    let pressed: Vec<Vec<f32>> = thread::scope(|s| one.chunks(one.len().div_ceil(6)).map(|c| { let (all, l) = (&all, &l); s.spawn(move || c.iter().map(|(_, i)| press(&all[*i].v, l)).collect::<Vec<_>>()) }).collect::<Vec<_>>().into_iter().flat_map(|t| t.join().unwrap()).collect());
    let place: HashMap<&str, usize> = one.iter().enumerate().map(|(k, (w, _))| (*w, k)).collect();
    let mid: Vec<Vec<f32>> = t.iter().map(|t| middle(t.1.iter().filter_map(|w| place.get(&**w)).map(|k| &pressed[*k]))).collect();
    let seeds: std::collections::HashSet<&str> = t.iter().flat_map(|t| t.1.iter().map(|w| &**w)).collect();
    let mut worth: Vec<(f32, usize)> = (0..one.len()).map(|k| { let near = mid.iter().map(|m| dot(m, &pressed[k])).fold(f32::MIN, f32::max); (if seeds.contains(one[k].0) { 9.0 } else { near - 0.045 * ((all[one[k].1].rank + 2000) as f32 / 2000.0).ln() }, k) }).collect();
    worth.sort_by(|a, b| b.0.total_cmp(&a.0)); worth.truncate(WORDS);
    let mut keep: Vec<(String, usize, Vec<f32>)> = worth.iter().map(|(_, k)| (one[*k].0.to_string(), all[one[*k].1].rank, pressed[*k].clone())).collect();
    // What the lists have never heard of means what its topics mean: a processor that came out after them, or a shop.
    let mut new: Vec<&str> = seeds.iter().copied().filter(|w| !place.contains_key(w)).collect(); new.sort();
    println!("{} of the topics' words were new: {}", new.len(), new.join(" "));
    for (t, _) in t.iter().zip(&mid).filter(|x| x.1.is_empty()) { println!("nothing is known about {}: {:?}", t.0, t.1) }
    for w in new { keep.push((w.into(), 30000, middle(t.iter().zip(&mid).filter(|(t, m)| !m.is_empty() && t.1.iter().any(|x| x == w)).map(|x| x.1)))) }
    keep.sort_by(|a, b| a.0.cmp(&b.0));
    let ax = axes(&keep.iter().map(|k| k.2.clone()).collect::<Vec<_>>());
    // How many, then how common each is, its numbers, and the words themselves.
    let mut out = (keep.len() as u32).to_le_bytes().to_vec();
    out.extend(keep.iter().map(|k| (((k.1 + 3) as f32).log2() * 15.0).min(255.0) as u8));
    for k in &keep {
        let mut v: Vec<f32> = ax.iter().map(|a| dot(a, &k.2)).collect(); unit(&mut v);
        let top = v.iter().fold(0f32, |m, x| m.max(x.abs()));
        for p in v.chunks(2) { let b = |x: f32| ((x / top * 7.0).round() as i8 + 8) as u8; out.push(b(p[0]) << 4 | b(p[1])) }
    }
    out.extend(keep.iter().map(|k| k.0.as_str()).collect::<Vec<_>>().join("\n").bytes());
    std::fs::write(here.join("../../src/sense.bin"), &out).unwrap();
    println!("{} words, {:.2} MB", keep.len(), out.len() as f32 / 1e6);
}
