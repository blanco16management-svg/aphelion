//! Lets the home screen and the player move with the music. Aphelion listens to its own pages only, only while one of the two
//! is on screen and something plays, and keeps nothing: the sound is turned into a few numbers and is gone.
use crate::app;
use crate::beat::{Ear, Sound};
use crate::plat::{self, View, later};
use crate::win::{HOME, JOURNEY, Win};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, Instant};

static IN: Mutex<(f32, Vec<f32>)> = Mutex::new((48000.0, vec![]));
static OUT: Mutex<Option<Sound>> = Mutex::new(None);
/// Goes up whenever it starts or stops, and the thread of the round before ends.
static ROUND: AtomicU32 = AtomicU32::new(0);
/// Something else than perfect silence came in. Without permission a Mac hands over nothing but that.
static HEARD: AtomicBool = AtomicBool::new(false);
static NEW: AtomicBool = AtomicBool::new(false);
#[cfg(feature = "drive")]
static FAKE: AtomicBool = AtomicBool::new(false);
thread_local!(static RUNS: Cell<bool> = const { Cell::new(false) }; static IDLE: Cell<u32> = const { Cell::new(0) }; static DEAF: Cell<bool> = const { Cell::new(false) }; static WATCHES: Cell<bool> = const { Cell::new(false) }; static SONG: RefCell<(u32, String)> = RefCell::default());

/// The system hands over a piece of sound. Called on its own sound thread, so it never waits: what doesn't fit in now comes along next time.
#[cfg_attr(target_os = "linux", allow(dead_code))]
pub fn push(rate: f32, sound: impl Iterator<Item = f32>) {
    thread_local!(static LATE: RefCell<Vec<f32>> = const { RefCell::new(vec![]) });
    LATE.with_borrow_mut(|late| {
        late.extend(sound);
        // Nobody took it for a second: that is over.
        if late.len() > rate as usize { late.clear() }
        if let Ok(mut i) = IN.try_lock() {
            i.0 = rate;
            if i.1.len() > rate as usize { i.1.clear() }
            i.1.append(late);
        }
    })
}
fn work(round: u32, target: i32) {
    let fake = cfg!(feature = "drive") && target < 0;
    // Waits here for as long as the system's own question is on screen. One at a time, so it is never asked twice at once.
    static ONE: Mutex<()> = Mutex::new(());
    let open = || {
        let _one = ONE.lock();
        if fake || ROUND.load(Ordering::Relaxed) != round { None } else { plat::hear::open(target).inspect_err(|e| eprintln!("aphelion: listening: {e}")).ok() }
    };
    let (mut tap, mut tries, mut began) = (open(), 0, Instant::now());
    let (mut ear, mut rate, mut last) = (Ear::new(48000.0), 48000.0, Instant::now());
    while ROUND.load(Ordering::Relaxed) == round {
        if let Some(t) = &mut tap { t.pump() }
        let (r, got) = { let mut i = IN.lock().unwrap(); (i.0, std::mem::take(&mut i.1)) };
        if r != rate { (rate, ear) = (r, Ear::new(r)) }
        if NEW.swap(false, Ordering::Relaxed) { ear.fresh() }
        if !got.is_empty() {
            last = Instant::now();
            if got.iter().any(|s| *s != 0.0) { HEARD.store(true, Ordering::Relaxed) }
            ear.hear(&got);
        } else if last.elapsed().as_millis() > 120 {
            // Paused: nothing comes at all, and that is silence too.
            ear.hear(&vec![0.0; (last.elapsed().as_secs_f32().min(0.5) * rate) as usize]);
            last = Instant::now();
        }
        *OUT.lock().unwrap() = Some(ear.now());
        // Your answer to the system's question only counts for a new start, and a page's sound may not have been there yet.
        if !fake && !HEARD.load(Ordering::Relaxed) && began.elapsed().as_secs() >= 5 && tries < 12 { drop(tap.take()); tap = open(); tries += 1; began = Instant::now() }
        std::thread::sleep(Duration::from_millis(8));
    }
}
fn on() -> bool { app::pref_on("home_beat") }
/// A test window is often behind others.
fn seen(w: &Win) -> bool {
    #[cfg(feature = "drive")]
    if FAKE.load(Ordering::Relaxed) || std::env::var_os("APHELION_SEEN").is_some() { return true }
    // The journey has the whole screen, and on a Mac that is a window of its own.
    w.shell.seen() || w.on_journey()
}
fn plays(private: bool) -> bool {
    #[cfg(feature = "drive")]
    if FAKE.load(Ordering::Relaxed) { return true }
    app::now_playing(private).is_some_and(|(_, t)| t.loud() && !t.muted.get())
}
/// Where it shows: the home screens on screen, and the windows with an open player.
fn shows() -> (Vec<View>, Vec<Rc<Win>>) {
    let (mut homes, mut wins) = (vec![], vec![]);
    for w in app::windows() {
        if w.locked.get() || !seen(&w) || !plays(w.private) { continue }
        if w.player.get() { wins.push(w.clone()) }
        if w.private { continue }
        let front = [Some(w.active.get()), w.split.get()];
        homes.extend(w.tabs.borrow().iter().filter(|t| front.contains(&Some(t.id)) && [HOME, JOURNEY].contains(&t.url.borrow().as_str())).filter_map(|t| t.view.borrow().clone()));
    }
    (homes, wins)
}
/// A tab, a window or the music changed: perhaps there is something to listen to now.
pub fn look() {
    let song = app::now_playing(false).map(|(_, t)| (t.id, t.media.borrow().as_ref().map(|m| m.title.clone()).unwrap_or_default())).unwrap_or_default();
    if SONG.with(|s| s.replace(song.clone()) != song) { NEW.store(true, Ordering::Relaxed); DEAF.set(false) }
    if RUNS.get() || !on() || DEAF.get() { return }
    watch();
    let (homes, wins) = shows();
    if homes.is_empty() && wins.is_empty() { return }
    let target = {
        #[cfg(feature = "drive")]
        let fake = FAKE.load(Ordering::Relaxed);
        #[cfg(not(feature = "drive"))]
        let fake = false;
        if fake { -1 } else { app::now_playing(false).or_else(|| app::now_playing(true)).and_then(|(_, t)| t.view.borrow().as_ref().map(|v| v.sound_from())).unwrap_or(0) }
    };
    RUNS.set(true);
    IDLE.set(0);
    let round = ROUND.fetch_add(1, Ordering::Relaxed) + 1;
    std::thread::spawn(move || work(round, target));
    tick(0);
}
/// While something plays, it looks once a second whether you have come to a place where it shows.
fn watch() {
    if WATCHES.get() || !(plays(false) || plays(true)) { return }
    WATCHES.set(true);
    later(1.0, || { WATCHES.set(false); look() });
}
fn tick(n: u32) {
    let (homes, wins) = shows();
    let some = on() && !(homes.is_empty() && wins.is_empty());
    IDLE.set(if some { 0 } else { IDLE.get() + 1 });
    // A moment longer than needed, so going from tab to tab doesn't start it over.
    if IDLE.get() > 45 || !on() { return stop() }
    let heard = *OUT.lock().unwrap();
    if let Some(s) = heard {
        let js = format!("window.beat&&beat({})", s.list());
        for v in homes { v.run(&js, false) }
        for w in wins { w.sound.set(Some(s)); w.shell.refresh(crate::win::Float::Player) }
    }
    // A minute of nothing at all, while something plays: it isn't allowed to.
    if n == 30 * 60 && !HEARD.load(Ordering::Relaxed) {
        DEAF.set(true);
        if cfg!(target_os = "macos") { for v in shows().0 { v.run("window.deaf&&deaf()", false) } }
        return stop()
    }
    later(1.0 / 30.0, move || tick(n + heard.is_some() as u32));
}
pub fn stop() {
    ROUND.fetch_add(1, Ordering::Relaxed);
    RUNS.set(false);
    *OUT.lock().unwrap() = None;
    if !DEAF.get() { watch() }
    IN.lock().unwrap().1.clear();
    for w in app::windows() { if w.sound.take().is_some() { w.shell.refresh(crate::win::Float::Player) } }
}
/// Turned on in the settings or on the home screen: it may try again.
pub fn again() { DEAF.set(false); look() }

/// Plays a made-up song into it, as fast as a real one: "124 minor", "96 major", "off".
#[cfg(feature = "drive")]
pub fn fake(what: &str) {
    static SONG: AtomicU32 = AtomicU32::new(0);
    let me = SONG.fetch_add(1, Ordering::Relaxed) + 1;
    let Some(bpm) = what.split(' ').next().and_then(|b| b.parse::<f32>().ok()) else { return FAKE.store(false, Ordering::Relaxed) };
    let minor = [[57.0, 60.0, 64.0], [53.0, 57.0, 60.0], [50.0, 53.0, 57.0], [52.0, 56.0, 59.0]];
    let major = [[53.0, 57.0, 60.0], [58.0, 62.0, 65.0], [60.0, 64.0, 67.0], [53.0, 57.0, 60.0]];
    FAKE.store(true, Ordering::Relaxed);
    NEW.store(true, Ordering::Relaxed);
    let what = what.to_string();
    // Composing takes a while, and nothing should stand still for it.
    std::thread::spawn(move || {
        // "124 whole" is a song with parts and a melody.
        let song = if what.contains("whole") { crate::beat::whole(48000.0, bpm, [8, 8, 16, 8, 12]) } else { crate::beat::song(48000.0, 60.0, bpm, if what.contains("major") { &major } else { &minor }, !what.contains("calm")) };
        let began = Instant::now();
        for (i, part) in song.chunks(480).cycle().enumerate() {
            if SONG.load(Ordering::Relaxed) != me { return }
            push(48000.0, part.iter().copied());
            if let Some(d) = Duration::from_millis(10 * i as u64).checked_sub(began.elapsed()) { std::thread::sleep(d) }
        }
    });
    later(0.1, again);
}
#[cfg(feature = "drive")]
pub fn heard() -> String { let (h, w) = shows(); format!("{:?} runs {} on {} seen {:?} homes {} players {}", *OUT.lock().unwrap(), RUNS.get(), on(), app::windows().iter().map(|w| w.shell.seen()).collect::<Vec<_>>(), h.len(), w.len()) }
