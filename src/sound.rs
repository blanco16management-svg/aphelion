//! The sounds Aphelion makes: short pieces of real recordings, listed with their makers in sounds/README.md. You can turn them off.
//! They play on a thread of their own, so a loudspeaker that has to wake up first never holds up the window.
use crate::app;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Sound {
    /// A key that goes down, and one that comes up again. Those are for everything that opens and closes in a window.
    Down, Up,
    /// The same, softer: for small things.
    Tick, Tock,
    /// A whole window comes or goes.
    Open, Close,
    /// Something you waited for is there.
    Done, Ready,
    Star, Ask,
    /// The line of light around the address closes: the page is there.
    Meet,
    /// A switch, and one step of a slider.
    On, Off, Notch,
    /// A private window and everything in it is gone.
    Erase,
    /// The chat: your words fly off, and an answer lands.
    Sent, Got,
}

macro_rules! wav { ($($n:literal),+) => { &[$(include_bytes!(concat!("../sounds/", $n, ".wav"))),+] } }
type Takes = &'static [&'static [u8]];
/// `style`: Deep, Soft or Crisp. Each is one keyboard, down and up. Three takes of both, so it never sounds like a machine.
fn takes(s: Sound, style: &str) -> Takes {
    match (s, style) {
        (Sound::Down | Sound::Tick, "Soft") => wav!("soft-down-1", "soft-down-2", "soft-down-3"),
        (Sound::Up | Sound::Tock, "Soft") => wav!("soft-up-1", "soft-up-2", "soft-up-3"),
        (Sound::Down | Sound::Tick, "Crisp") => wav!("crisp-down-1", "crisp-down-2", "crisp-down-3"),
        (Sound::Up | Sound::Tock, "Crisp") => wav!("crisp-up-1", "crisp-up-2", "crisp-up-3"),
        (Sound::Down | Sound::Tick, _) => wav!("deep-down-1", "deep-down-2", "deep-down-3"),
        (Sound::Up | Sound::Tock, _) => wav!("deep-up-1", "deep-up-2", "deep-up-3"),
        (Sound::Open, _) => wav!("open"), (Sound::Close, _) => wav!("close"), (Sound::Done, _) => wav!("done"),
        (Sound::Ready, _) => wav!("ready"),
        (Sound::Meet, _) => wav!("meet"), (Sound::On, _) => wav!("on"), (Sound::Off, _) => wav!("off"), (Sound::Notch, _) => wav!("notch"),
        (Sound::Star, _) => wav!("star"), (Sound::Ask, _) => wav!("ask"), (Sound::Erase, _) => wav!("erase"),
        (Sound::Sent, _) => wav!("sent"), (Sound::Got, _) => wav!("got"),
    }
}
/// The one that comes most often.
#[cfg_attr(windows, allow(dead_code))]
pub fn first() -> &'static [u8] { takes(Sound::Down, "")[0] }
/// How loud, before anything else. A pick from Settings.
fn volume(p: &str) -> f32 { match p { "quiet" => 0.22, "loud" => 0.85, _ => 0.45 } }

thread_local! {
    static LAST: RefCell<HashMap<Sound, (Instant, usize)>> = RefCell::default();
    /// Not while the tabs from the last time come back.
    static AWAKE: Cell<bool> = const { Cell::new(false) };
}
/// From now on there is something to hear.
pub fn wake() { AWAKE.set(true) }
#[cfg(feature = "drive")]
thread_local!(pub static HEARD: RefCell<Vec<Sound>> = RefCell::default());

/// Your hand is on its way to something: the loudspeaker wakes up now, so the sound comes right with the press.
pub fn soon() { if AWAKE.get() && !crate::silent() && app::pref_on("sounds") { speaker().send((&[], 0.0)).ok(); } }
/// Something you are holding falls into place: a soft key, and on a Mac you feel it in the trackpad.
pub fn snap() { crate::plat::tap(); play(Sound::Tick) }
/// A switch flips.
pub fn flip(on: bool) { crate::plat::tap(); play(if on { Sound::On } else { Sound::Off }) }
/// One step up or down.
pub fn step() { crate::plat::tap(); play(Sound::Notch) }
/// Something is done, and you feel that too.
pub fn done(s: Sound) { crate::plat::tap(); play(s) }
pub fn play(s: Sound) { if AWAKE.get() && app::pref_on("sounds") { play_now(s, 1.0) } }
/// `hard`: 1 is as usual.
pub fn hit(hard: f32) { if AWAKE.get() && app::pref_on("sounds") { play_now(Sound::Tick, hard * 1.6) } }
/// The sound of the film that opens Aphelion, for where a page may not make any before the first click. Off: somebody doesn't want to wait for the end.
pub fn film(on: bool) {
    if !on { speaker().send((&[], -1.0)).ok(); }
    #[cfg(windows)]
    if on && !crate::silent() && app::pref_on("sounds") { speaker().send((include_bytes!("pages/film/opening.wav"), 0.85)).ok(); }
}
fn play_now(s: Sound, hard: f32) {
    let all = takes(s, &app::pref("sound_style"));
    // Closing twenty tabs at once is one sound, not twenty.
    let Some(i) = LAST.with_borrow_mut(|l| {
        let (at, i) = l.get(&s).copied().unzip();
        if at.is_some_and(|t: Instant| t.elapsed().as_millis() < 28) { return None }
        let i = next(i, all.len(), chance());
        l.insert(s, (Instant::now(), i));
        Some(i)
    }) else { return };
    #[cfg(feature = "drive")]
    HEARD.with_borrow_mut(|h| h.push(s));
    if crate::silent() { return }
    let soft = if matches!(s, Sound::Tick | Sound::Tock) { 0.5 } else { 1.0 };
    // What you listen to comes first.
    let under = if app::now_playing(false).is_some_and(|(_, t)| t.loud()) { 0.5 } else { 1.0 };
    speaker().send((all[i], volume(&app::pref("sound_volume")) * soft * under * hard.clamp(0.0, 1.5))).ok();
}
fn chance() -> f64 { let mut b = [0; 2]; getrandom::fill(&mut b).ok(); u16::from_le_bytes(b) as f64 / 65536.0 }
/// Another take than the last time. `r`: from 0 up to 1.
fn next(last: Option<usize>, n: usize, r: f64) -> usize {
    match last { Some(l) if n > 1 => (l + 1 + (r * (n - 1) as f64) as usize % (n - 1)) % n, _ => (r * n as f64) as usize % n }
}

type Job = (&'static [u8], f32);
fn speaker() -> &'static Sender<Job> {
    static S: OnceLock<Sender<Job>> = OnceLock::new();
    S.get_or_init(|| {
        let (to, from) = channel::<Job>();
        std::thread::spawn(move || {
            let mut voice: Option<crate::plat::voice::Voice> = None;
            loop {
                // Nothing to hear for a while: the loudspeaker may sleep.
                let (wav, loud) = match from.recv_timeout(Duration::from_secs(if voice.is_some() { 12 } else { 3600 })) {
                    Ok(j) => j,
                    Err(RecvTimeoutError::Timeout) => { voice = None; continue }
                    Err(RecvTimeoutError::Disconnected) => return,
                };
                if loud < 0.0 { voice = None; continue }
                if voice.is_none() { voice = crate::plat::voice::Voice::new() }
                if wav.is_empty() { continue }
                // Headphones were pulled out, or the like: once more with a new one.
                if !voice.as_mut().is_some_and(|v| v.play(wav, loud)) {
                    voice = crate::plat::voice::Voice::new();
                    if let Some(v) = &mut voice { v.play(wav, loud); }
                }
            }
        });
        to
    })
}

/// The numbers in front of the sound itself, and where that begins: channels, how many numbers a second, and the numbers.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn open_wav(b: &[u8]) -> Option<(u16, u32, &[u8])> {
    let n = |i: usize, l: usize| b.get(i..i + l).map(|x| x.iter().rev().fold(0usize, |a, v| a << 8 | *v as usize));
    if b.get(..4)? != b"RIFF" || b.get(8..12)? != b"WAVE" { return None }
    let (mut at, mut how) = (12, None);
    loop {
        let (name, len) = (b.get(at..at + 4)?, n(at + 4, 4)?);
        match name {
            b"fmt " if n(at + 8, 2)? == 1 && n(at + 22, 2)? == 16 => how = Some((n(at + 10, 2)? as u16, n(at + 12, 4)? as u32)),
            b"data" => { let (c, r) = how?; return Some((c, r, b.get(at + 8..at + 8 + len)?)) }
            _ => {}
        }
        at += 8 + len + len % 2;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const ALL: [Sound; 15] = [Sound::Ready, Sound::Meet, Sound::On, Sound::Off, Sound::Notch, Sound::Down, Sound::Up, Sound::Tick, Sound::Tock, Sound::Open, Sound::Close, Sound::Done, Sound::Star, Sound::Ask, Sound::Erase];
    const STYLES: [&str; 3] = ["Deep", "Soft", "Crisp"];
    /// Also on a computer without a loudspeaker, where it is simply quiet.
    #[test]
    fn the_loudspeaker_answers_or_is_not_there() { if let Some(mut v) = crate::plat::voice::Voice::new() { for style in STYLES { for s in ALL { for w in takes(s, style) { assert!(v.play(w, 0.0)) } } } } }
    #[test]
    fn every_sound_is_there_short_and_not_too_loud() {
        for style in STYLES { for s in ALL { for w in takes(s, style) {
            let (ch, rate, data) = open_wav(w).expect("a plain sound file");
            assert_eq!((ch, rate), (1, 44100), "{s:?}");
            let v: Vec<f64> = data.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f64 / 32768.0).collect();
            let (secs, top) = (v.len() as f64 / 44100.0, v.iter().fold(0.0f64, |a, x| a.max(x.abs())));
            assert!(secs < if matches!(s, Sound::Done | Sound::Ready) { 1.8 } else if matches!(s, Sound::Star | Sound::Open) { 0.8 } else { 0.42 }, "{s:?} {secs}");
            assert!(top > 0.05 && top < 0.95, "{s:?} {top}");
            // It begins and ends in silence, or the loudspeaker clicks by itself.
            assert!(v[0].abs() < 0.01 && v[v.len() - 1].abs() < 0.01, "{s:?} {} {}", v[0], v[v.len() - 1]);
        } } }
    }
    /// Windows plays it itself. It is as long as the film.
    #[test]
    fn the_film_has_its_sound() {
        let (ch, rate, data) = open_wav(include_bytes!("pages/film/opening.wav")).expect("a plain sound file");
        assert_eq!((ch, rate), (1, 44100));
        assert!((5.0..6.0).contains(&(data.len() as f64 / 88200.0)));
    }
    #[test]
    fn the_same_take_never_comes_twice_in_a_row() {
        let mut last = None;
        for i in 0..300 { let n = next(last, 3, (i as f64 * 0.618).fract()); assert!(n < 3 && Some(n) != last); last = Some(n) }
        assert_eq!((next(Some(0), 1, 0.9), next(None, 3, 0.999)), (0, 2));
    }
}
