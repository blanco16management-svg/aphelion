//! Hears what a page plays and tells what it sounds like: how loud it is and where, the beat, the tempo and the key.
//! It works on numbers only. Nothing is written down, and a few seconds later the sound is gone from memory.
use std::f32::consts::PI;

/// How often it looks, in times a second.
pub const RATE: f32 = 100.0;
const N: usize = 2048;
const LONG: usize = 8192;
/// Where the six bars begin and end, in hertz.
const EDGES: [f32; 7] = [38.0, 110.0, 250.0, 600.0, 1500.0, 4000.0, 12000.0];
/// Eight seconds of beats are remembered.
const PAST: usize = 800;
const SLOW: usize = 150;
const FAST: usize = 35;

/// What it sounds like right now. Everything without a unit goes from 0 to 1.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Sound {
    pub level: f32,
    pub bars: [f32; 6],
    /// Counts the drum hits, and how hard the last one was.
    pub hits: u32,
    pub hit: f32,
    /// Beats a minute, 0 while it isn't sure, and the seconds until the next one.
    pub bpm: f32,
    pub next: f32,
    pub sure: f32,
    /// 0 is C, 1 is C sharp, up to 11. Only counts when `clear` is above 0.
    pub key: u8,
    pub minor: bool,
    pub clear: f32,
    /// How this part of the song compares to the whole of it: -1 a quiet part, 1 the loudest.
    pub lift: f32,
}
impl Sound {
    /// For the home screen: a short list instead of names, because it goes over thirty times a second.
    pub fn list(&self) -> String {
        let b = self.bars;
        format!("[{:.2},{:.2},{:.2},{:.2},{:.2},{:.2},{:.2},{},{:.2},{:.1},{:.3},{:.2},{},{},{:.2},{:.2}]", self.level, b[0], b[1], b[2], b[3], b[4], b[5], self.hits, self.hit, self.bpm, self.next, self.sure, self.key, self.minor as u8, self.clear, self.lift)
    }
}

/// Splits a sound into its frequencies, in place. The length is a power of two.
fn split(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 { j ^= bit; bit >>= 1 }
        j |= bit;
        if i < j { re.swap(i, j); im.swap(i, j) }
    }
    let mut len = 2;
    while len <= n {
        let (s, c) = (-2.0 * PI / len as f32).sin_cos();
        for at in (0..n).step_by(len) {
            let (mut wr, mut wi) = (1.0f32, 0.0f32);
            for k in at..at + len / 2 {
                let o = k + len / 2;
                let (r, i) = (re[o] * wr - im[o] * wi, re[o] * wi + im[o] * wr);
                (re[o], im[o]) = (re[k] - r, im[k] - i);
                (re[k], im[k]) = (re[k] + r, im[k] + i);
                (wr, wi) = (wr * c - wi * s, wr * s + wi * c);
            }
        }
        len *= 2;
    }
}
fn hann(n: usize) -> Vec<f32> { (0..n).map(|i| 0.5 - 0.5 * (2.0 * PI * i as f32 / n as f32).cos()).collect() }

/// How well the notes fit C major and C minor, from listening tests by Krumhansl and Kessler.
const MAJOR: [f32; 12] = [6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88];
const MINOR: [f32; 12] = [6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17];
fn alike(a: &[f32; 12], b: &[f32; 12], shift: usize) -> f32 {
    let (ma, mb) = (a.iter().sum::<f32>() / 12.0, b.iter().sum::<f32>() / 12.0);
    let (mut ab, mut aa, mut bb) = (0.0, 0.0, 0.0);
    for i in 0..12 { let (x, y) = (a[(i + shift) % 12] - ma, b[i] - mb); ab += x * y; aa += x * x; bb += y * y }
    if aa * bb > 0.0 { ab / (aa * bb).sqrt() } else { 0.0 }
}

pub struct Ear {
    rate: f32,
    step: f32,
    due: f32,
    /// The last sound, newest at the end.
    ring: Vec<f32>,
    window: Vec<f32>,
    /// A slower copy for the notes, which need a longer look but nothing high.
    low: Vec<f32>,
    long: Vec<f32>,
    skip: usize,
    sieve: Vec<f32>,
    count: usize,
    lines: Vec<(usize, usize)>,
    was: Vec<f32>,
    top: [f32; 6],
    loud: f32,
    /// How much was new at each look, and how much of that was low.
    news: Vec<f32>,
    thumps: Vec<f32>,
    tempo: Vec<f32>,
    period: f32,
    /// Looks since the last beat.
    since: f32,
    frames: u64,
    rest: f32,
    notes: [f32; 12],
    keys: [f32; 24],
    song: f32,
    part: f32,
    now: Sound,
}
impl Ear {
    pub fn new(rate: f32) -> Ear {
        let skip = (rate / 11025.0).round().max(1.0) as usize;
        let taps = skip * 12 + 1;
        // Takes out what is too high for the slower copy.
        let mut sieve: Vec<f32> = (0..taps).map(|i| { let x = (i as f32 - (taps / 2) as f32) / skip as f32 * 0.8; let s = if x == 0.0 { 1.0 } else { (PI * x).sin() / (PI * x) }; s * (0.5 - 0.5 * (2.0 * PI * (i as f32 + 0.5) / taps as f32).cos()) }).collect();
        let sum: f32 = sieve.iter().sum();
        sieve.iter_mut().for_each(|s| *s /= sum);
        // Twenty-four strips, each a third of an octave or so.
        let bin = rate / N as f32;
        let edge = |i: usize| 40.0 * (12000.0f32 / 40.0).powf(i as f32 / 24.0);
        let lines = (0..24).map(|i| { let a = (edge(i) / bin).round() as usize; (a.max(1), ((edge(i + 1) / bin).round() as usize).max(a + 1).min(N / 2)) }).collect();
        Ear {
            rate, step: rate / RATE, due: 0.0, ring: vec![0.0; N], window: hann(N), low: vec![0.0; LONG], long: hann(LONG), skip, sieve, count: 0, lines, was: vec![-9.0; 24], top: [1e-7; 6], loud: 1e-6,
            news: vec![], thumps: vec![], tempo: vec![0.0; SLOW + 1], period: 0.0, since: 0.0, frames: 0, rest: 0.0, notes: [0.0; 12], keys: [0.0; 24], song: 0.0, part: 0.0, now: Sound::default(),
        }
    }
    pub fn now(&self) -> Sound { self.now }
    /// More sound, one number for each moment.
    pub fn hear(&mut self, sound: &[f32]) {
        let mut at = 0;
        while at < sound.len() {
            let n = ((self.step - self.due).ceil().max(1.0) as usize).min(sound.len() - at);
            self.ring.extend_from_slice(&sound[at..at + n]);
            self.thin(n);
            self.due += n as f32;
            at += n;
            if self.due >= self.step { self.due -= self.step; self.look() }
            if self.ring.len() > N * 8 { let cut = self.ring.len() - N; self.ring.drain(..cut); }
        }
    }
    /// Keeps the slower copy going for the last `n` moments.
    fn thin(&mut self, n: usize) {
        let (end, t) = (self.ring.len(), self.sieve.len());
        for i in end - n..end {
            self.count += 1;
            if self.count < self.skip { continue }
            self.count = 0;
            if i + 1 >= t { let v = self.ring[i + 1 - t..=i].iter().zip(&self.sieve).map(|(a, b)| a * b).sum(); self.low.push(v) }
        }
        if self.low.len() > LONG * 3 { let cut = self.low.len() - LONG; self.low.drain(..cut); }
    }
    fn look(&mut self) {
        self.frames += 1;
        self.since += 1.0;
        let end = self.ring.len();
        let mut re: Vec<f32> = self.ring[end - N..].iter().zip(&self.window).map(|(a, b)| a * b).collect();
        let mut im = vec![0.0; N];
        let power = self.ring[end - self.step as usize..].iter().map(|s| s * s).sum::<f32>() / self.step.floor();
        split(&mut re, &mut im);
        let p: Vec<f32> = (0..N / 2).map(|i| (re[i] * re[i] + im[i] * im[i]) / (N * N) as f32 * 16.0).collect();
        // The loudest of the last seconds counts as full, so quiet songs move as much as loud ones. Near silence doesn't.
        let slow = 0.5f32.powf(1.0 / (RATE * 7.0));
        self.loud = (self.loud * slow).max(power).max(2e-6);
        let full = |v: f32, top: f32, range: f32| ((10.0 * (v.max(1e-12) / top).log10() + range) / range).clamp(0.0, 1.0);
        let level = full(power, self.loud, 26.0);
        self.now.level += (level - self.now.level) * if level > self.now.level { 0.5 } else { 0.1 };
        let bin = self.rate / N as f32;
        for i in 0..6 {
            let (a, b) = ((EDGES[i] / bin).round().max(1.0) as usize, ((EDGES[i + 1] / bin) as usize).min(N / 2 - 1));
            let v = p[a..=b].iter().sum::<f32>();
            self.top[i] = (self.top[i] * slow).max(v).max(self.loud * 1e-4);
            let v = full(v, self.top[i], 24.0).powf(1.4);
            let bar = &mut self.now.bars[i];
            *bar += (v - *bar) * if v > *bar { 0.6 } else { 0.13 };
        }
        // What is new since the look before.
        let (mut new, mut thump) = (0.0, 0.0);
        for (i, (a, b)) in self.lines.iter().enumerate() {
            let e = (p[*a..*b].iter().sum::<f32>() / self.loud * 1000.0 + 1.0).ln();
            let up = if self.was[i] < 0.0 { 0.0 } else { (e - self.was[i]).max(0.0) };
            self.was[i] = e;
            if i < 6 { thump += up; new += up * 1.6 } else { new += up }
        }
        if power < 1e-7 { new = 0.0; thump = 0.0 }
        self.beat(new, thump);
        // Quiet for a while: the next song starts fresh.
        self.rest = if power < 1e-7 { self.rest + 1.0 } else { 0.0 };
        if self.rest == RATE * 1.5 { self.fresh() }
        self.part += (level - self.part) / (RATE * 1.6);
        self.song += (level - self.song) / (RATE * (self.frames as f32 / RATE).clamp(2.0, 28.0));
        self.now.lift = ((self.part - self.song) * 3.2).clamp(-1.0, 1.0);
        if self.frames % 25 == 0 && power >= 1e-7 { self.key() }
    }
    /// Another song: what was known about the one before says nothing about it.
    pub fn fresh(&mut self) {
        self.news.clear();
        self.thumps.clear();
        self.tempo.iter_mut().for_each(|t| *t = 0.0);
        (self.period, self.notes, self.keys, self.frames) = (0.0, [0.0; 12], [0.0; 24], 0);
        self.now = Sound { hits: self.now.hits, ..Default::default() };
    }
    fn beat(&mut self, new: f32, thump: f32) {
        let mean = |v: &[f32], n: usize| { let v = &v[v.len().saturating_sub(n)..]; if v.is_empty() { 0.0 } else { v.iter().sum::<f32>() / v.len() as f32 } };
        let (calm, floor) = (mean(&self.news, 60), mean(&self.thumps, 100));
        // A hit is a low sound that stands out from the last second, and not the tail of the one before.
        let n = self.thumps.len();
        let gap = self.thumps[n.saturating_sub(16)..].iter().all(|t| *t < thump * 0.75);
        let most = self.thumps[n.saturating_sub(300)..].iter().copied().fold(0.0f32, f32::max);
        if thump > 0.9 && thump > floor * 3.0 + 0.35 && thump > most * 0.5 && gap { self.now.hits = self.now.hits.wrapping_add(1); self.now.hit = (thump / 7.0).clamp(0.25, 1.0) }
        self.news.push(new.max(calm * 0.5));
        self.thumps.push(thump);
        for v in [&mut self.news, &mut self.thumps] { if v.len() > PAST + 200 { v.drain(..200); } }
        if self.news.len() >= 260 && self.frames % 40 == 0 { self.pace() }
        if self.period > 0.0 {
            if self.since >= self.period { self.since -= self.period }
            self.now.next = (self.period - self.since) / RATE;
            self.now.bpm = 60.0 * RATE / self.period;
        }
    }
    /// The tempo is the distance at which the beats of the last seconds fall on each other.
    fn pace(&mut self) {
        let from = self.news.len().saturating_sub(PAST);
        let raw: Vec<f32> = self.news[from..].iter().zip(&self.thumps[from..]).map(|(n, t)| n + 4.0 * t).collect();
        // A little wider, because a beat can fall between two looks.
        let v: Vec<f32> = (0..raw.len()).map(|i| (-2..=2i32).zip([1.0, 2.0, 3.0, 2.0, 1.0]).map(|(o, w)| raw[(i as i32 + o).clamp(0, raw.len() as i32 - 1) as usize] * w).sum::<f32>() / 9.0).collect();
        let mean = v.iter().sum::<f32>() / v.len() as f32;
        let v: Vec<f32> = v.iter().map(|x| (x - mean).max(-mean * 0.5)).collect();
        let n = v.len();
        let same = |d: usize| if d < n - 60 { (d..n).map(|i| v[i] * v[i - d]).sum::<f32>() / (n - d) as f32 } else { 0.0 };
        let all: Vec<f32> = (0..=SLOW * 4 + 4).map(same).collect();
        if all[0] <= 0.0 { return }
        let near = |d: usize| all[d.saturating_sub(1)..=(d + 1).min(all.len() - 1)].iter().copied().fold(0.0f32, f32::max);
        for d in FAST..=SLOW.min(n - 90) {
            let bpm = 60.0 * RATE / d as f32;
            // People tap along at around two beats a second.
            let liked = (-0.5 * ((bpm / 112.0).log2() / 0.55).powi(2)).exp();
            // Only distances that fit in what it has heard so far, or it would take the slow ones for wrong at the start.
            let (mut s, mut of) = (all[d], 1.0);
            for (k, w) in [(2, 0.6), (3, 0.4), (4, 0.5)] { if d * k + 61 < n { s += w * near(d * k); of += w } }
            let s = s / of / all[0];
            self.tempo[d] = self.tempo[d] * 0.9 + s.max(0.0) * liked * 0.1;
        }
        let best = (FAST..=SLOW).max_by(|a, b| self.tempo[*a].total_cmp(&self.tempo[*b])).unwrap();
        // Another tempo has to be clearly better than the one it has.
        let has = self.period.round() as usize;
        let keep = self.period > 0.0 && (has.max(FAST)..=has.min(SLOW)).chain([has.max(FAST + 1) - 1, (has + 1).min(SLOW)]).any(|d| self.tempo[d] > self.tempo[best] * 0.72);
        let d = if keep { has.clamp(FAST, SLOW) } else { best };
        // Four beats further the same distance is measured four times as exactly.
        let far = (d * 4).saturating_sub(5)..=(d * 4 + 5).min(all.len() - 2);
        let f = far.max_by(|a, b| all[*a].total_cmp(&all[*b])).unwrap_or(d * 4);
        let (a, b, c) = (all[f - 1], all[f], all[f + 1]);
        let bend = a - 2.0 * b + c;
        // On a slope instead of a top there is nothing to measure.
        let exact = if b >= a && b >= c && bend < 0.0 { (f as f32 + 0.5 * (a - c) / bend) / 4.0 } else { d as f32 };
        let new = self.period == 0.0 || !keep;
        self.period = if new { exact } else { self.period + (exact - self.period) * 0.35 };
        self.now.sure = (all[d.min(all.len() - 1)].max(near(d)) / all[0] * 1.6).clamp(0.0, 1.0);
        // Where in that distance the beats are. Low sounds count for more: they are usually the beat itself.
        let (t, w) = (self.news.len(), |i: usize| self.news[i] + 2.0 * self.thumps[i]);
        let score = |back: f32| (0..8).map(|k| { let i = t as f32 - 1.0 - back - k as f32 * self.period; if i < 1.0 { 0.0 } else { let i = i.round() as usize; (w(i) + 0.6 * w(i - 1) + 0.6 * w((i + 1).min(t - 1))) * 0.88f32.powi(k) } }).sum::<f32>();
        let back = (0..self.period as usize).max_by(|a, b| score(*a as f32).total_cmp(&score(*b as f32))).unwrap_or(0) as f32;
        let mut off = back - self.since;
        off -= (off / self.period).round() * self.period;
        self.since += if new || off.abs() > self.period * 0.2 && self.now.sure > 0.35 { off } else { off * 0.35 };
        if self.since < 0.0 { self.since += self.period }
    }
    fn key(&mut self) {
        let end = self.low.len();
        let mut re: Vec<f32> = self.low[end - LONG..].iter().zip(&self.long).map(|(a, b)| a * b).collect();
        let mut im = vec![0.0; LONG];
        split(&mut re, &mut im);
        let bin = self.rate / self.skip as f32 / LONG as f32;
        let m: Vec<f32> = (0..(2100.0 / bin) as usize + 2).map(|i| (re[i] * re[i] + im[i] * im[i]).sqrt()).collect();
        let mut got = [0.0f32; 12];
        for i in (62.0 / bin) as usize..m.len() - 1 {
            if m[i] < m[i - 1] || m[i] < m[i + 1] { continue }
            let bend = m[i - 1] - 2.0 * m[i] + m[i + 1];
            let f = (i as f32 + if bend < 0.0 { 0.5 * (m[i - 1] - m[i + 1]) / bend } else { 0.0 }) * bin;
            let note = 12.0 * (f / 440.0).log2() + 69.0;
            // Drums and voices fall between the notes, so those count for less.
            let off = (note - note.round()).abs();
            got[(note.round() as i32).rem_euclid(12) as usize] += m[i].sqrt() * (1.0 - off * 1.8) * (440.0 / f).powf(0.15);
        }
        let sum: f32 = got.iter().sum();
        if sum <= 0.0 { return }
        for i in 0..12 { self.notes[i] = self.notes[i] * 0.975 + got[i] / sum * 0.025 }
        for k in 0..24 { let fit = alike(&self.notes, if k < 12 { &MAJOR } else { &MINOR }, k % 12); self.keys[k] = self.keys[k] * 0.8 + fit * 0.2 }
        let best = (0..24).max_by(|a, b| self.keys[*a].total_cmp(&self.keys[*b])).unwrap();
        let has = self.now.key as usize + if self.now.minor { 12 } else { 0 };
        if self.now.clear == 0.0 || self.keys[best] > self.keys[has] + 0.05 { (self.now.key, self.now.minor) = ((best % 12) as u8, best >= 12) }
        if self.frames as f32 > RATE * 3.0 { self.now.clear = ((self.keys[best] - 0.35) * 2.0).clamp(0.01, 1.0) }
    }
}

/// A song made of numbers, for trying it out: drums at that tempo and chords in that key.
#[cfg(any(test, feature = "drive"))]
pub fn song(rate: f32, seconds: f32, bpm: f32, chords: &[[f32; 3]], drums: bool) -> Vec<f32> {
    let beat = 60.0 / bpm;
    let hz = |n: f32| 440.0 * 2f32.powf((n - 69.0) / 12.0);
    let mut noise = 7u32;
    (0..(rate * seconds) as usize).map(|i| {
        let t = i as f32 / rate;
        let (b, chord) = (t / beat, &chords[(t / beat / 4.0) as usize % chords.len()]);
        let into = b.fract() * beat;
        noise = noise.wrapping_mul(1664525).wrapping_add(1013904223);
        let hiss = noise as f32 / u32::MAX as f32 * 2.0 - 1.0;
        let mut v = 0.0;
        if drums {
            v += (2.0 * PI * (48.0 * into + 9.0 * (1.0 - (-into * 30.0).exp()) / 3.0)).sin() * (-into * 14.0).exp() * 0.7;
            if b as u32 % 2 == 1 { v += hiss * (-into * 22.0).exp() * 0.25 }
            let half = (b * 2.0).fract() * beat / 2.0;
            v += hiss * (-half * 70.0).exp() * 0.10;
        }
        for n in chord { for (k, a) in [(1.0, 1.0), (2.0, 0.35), (3.0, 0.15)] { v += (2.0 * PI * hz(*n) * k * t).sin() * a * 0.07 * (0.55 + 0.45 * (-into * 3.0).exp()) } }
        v + (2.0 * PI * hz(chord[0] - 24.0) * t).sin() * 0.12
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    const AM: [[f32; 3]; 4] = [[57.0, 60.0, 64.0], [53.0, 57.0, 60.0], [50.0, 53.0, 57.0], [52.0, 56.0, 59.0]];
    const F: [[f32; 3]; 4] = [[53.0, 57.0, 60.0], [58.0, 62.0, 65.0], [60.0, 64.0, 67.0], [53.0, 57.0, 60.0]];
    fn heard(rate: f32, bpm: f32, chords: &[[f32; 3]], drums: bool) -> (Ear, Vec<Sound>) {
        let (mut e, mut all) = (Ear::new(rate), vec![]);
        for part in song(rate, 16.0, bpm, chords, drums).chunks(512) { e.hear(part); all.push(e.now()) }
        (e, all)
    }
    #[test]
    fn finds_the_tempo_and_where_the_beat_is() {
        for bpm in [78.0, 92.0, 104.0, 120.0, 124.0, 140.0, 150.0] {
            let s = heard(48000.0, bpm, &AM, true).0.now();
            assert!((s.bpm - bpm).abs() < 0.3, "{bpm}: {s:?}");
            assert!(s.sure > 0.3, "{bpm}: {s:?}");
            // The song starts on a beat, so after 16 seconds it is known when the next one comes.
            let beat = 60.0 / bpm;
            let mut off = (16.0 + s.next) / beat;
            off -= off.round();
            assert!((off * beat).abs() < 0.045, "{bpm}: off by {:.3} s", off * beat);
        }
    }
    #[test]
    fn knows_the_tempo_after_a_few_seconds() {
        for bpm in [82.0, 87.0, 96.0, 110.0, 120.0, 128.0, 138.0] {
            let mut e = Ear::new(48000.0);
            e.hear(&song(48000.0, 6.0, bpm, &F, true));
            assert!((e.now().bpm - bpm).abs() < 1.0, "{bpm}: {:?}", e.now());
        }
    }
    #[test]
    fn finds_the_key() {
        let a = heard(48000.0, 120.0, &AM, true).0.now();
        assert_eq!((a.key, a.minor), (9, true), "{a:?}");
        let f = heard(44100.0, 96.0, &F, true).0.now();
        assert_eq!((f.key, f.minor), (5, false), "{f:?}");
        assert!(a.clear > 0.3 && f.clear > 0.3);
    }
    #[test]
    fn counts_the_drums_and_moves_the_bars() {
        let (e, all) = heard(48000.0, 120.0, &AM, true);
        let hits = e.now().hits;
        assert!((28..=36).contains(&hits), "{hits} hits in 32 beats");
        let low = all[600..].iter().map(|s| s.bars[0]);
        assert!(low.clone().fold(0.0, f32::max) > 0.85 && low.fold(1.0, f32::min) < 0.75);
    }
    #[test]
    fn silence_is_still_and_a_quiet_song_moves_too() {
        let mut e = Ear::new(48000.0);
        e.hear(&vec![0.0; 96000]);
        assert_eq!(e.now().hits, 0);
        assert!(e.now().level < 0.01 && e.now().bpm == 0.0);
        let soft: Vec<f32> = song(48000.0, 12.0, 120.0, &AM, true).iter().map(|v| v * 0.03).collect();
        e.hear(&soft);
        assert!(e.now().level > 0.3 && (e.now().bpm - 120.0).abs() < 1.0, "{:?}", e.now());
        // Paused: everything comes to rest.
        e.hear(&vec![0.0; 96000]);
        assert!(e.now().level < 0.01 && e.now().bpm == 0.0);
    }
    /// Prints what it hears in a real song: 48000 numbers a second, `SONG=file cargo test real_song -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn real_song() {
        let all: Vec<f32> = std::fs::read(std::env::var("SONG").unwrap()).unwrap().chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
        let mut e = Ear::new(48000.0);
        for (i, part) in all.chunks(48000 * 3).enumerate() {
            e.hear(part);
            let s = e.now();
            println!("{:>3} s  {:6.2} bpm sure {:.2}  {}{} {:.2}  level {:.2} lift {:+.2} hits {}", i * 3 + 3, s.bpm, s.sure, ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"][s.key as usize], if s.minor { "m" } else { "" }, s.clear, s.level, s.lift, s.hits);
        }
    }
}
