//! Looks for what you type in your history, beside everything else: with years of it that takes longer than one picture of the screen.
//! It has a connection of its own that can only read. Private windows never ask.
use crate::store::{Page, Store};
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

/// A page that fits, and whether you kept it.
pub type Hit = (Page, bool);
/// Most answers are there this quickly, so the list is complete at once. Longer than this nobody waits for one.
const SOON: Duration = Duration::from_millis(3);
/// Then the connection goes, and the memory it needs.
const IDLE: Duration = Duration::from_secs(20);

#[derive(Default)]
struct Answer { hits: Option<Vec<Hit>>, late: bool }
type Slot = Arc<(Mutex<Answer>, Condvar)>;
/// `who`: of two questions from the same field only the newer one is looked for.
struct Ask { who: usize, typed: String, room: usize, to: Slot }
struct Open { who: usize, n: usize, slot: Slot, then: Box<dyn FnOnce(Vec<Hit>)> }
/// Tests make it this many milliseconds slower, as with a very long history on an old disk.
#[cfg(feature = "drive")]
pub static SLOW: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
thread_local! {
    static LINE: RefCell<Option<Sender<Ask>>> = const { RefCell::new(None) };
    static NUMBER: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// Whoever still waits for an answer.
    static WAITING: RefCell<Vec<Open>> = const { RefCell::new(vec![]) };
}

pub fn look(s: &Store, typed: &str, room: usize) -> Vec<Hit> {
    s.suggest(typed, room).unwrap_or_default().into_iter().map(|p| { let kept = p.last == 0 || s.is_bookmarked(&p.url); (p, kept) }).collect()
}

/// `now`: the answer when it is there right away. Otherwise `then` gets it later, unless `who` asks again or forgets it before.
pub fn ask(who: usize, path: Option<PathBuf>, typed: &str, room: usize, then: impl FnOnce(Vec<Hit>) + 'static) -> Option<Vec<Hit>> {
    forget(who);
    // Without a file there is nothing a second connection could read.
    let Some(path) = path else { return Some(crate::app::with(|a| look(&a.store.borrow(), typed, room))) };
    let slot = Slot::default();
    LINE.with_borrow_mut(|l| {
        let ask = Ask { who, typed: typed.into(), room, to: slot.clone() };
        let tx = l.get_or_insert_with(|| begin(path.clone()));
        if let Err(back) = tx.send(ask) { let tx = begin(path); tx.send(back.0).ok(); *l = Some(tx) }
    });
    if let Some(h) = wait(&slot, SOON) { return Some(h) }
    let n = NUMBER.get() + 1;
    NUMBER.set(n);
    WAITING.with_borrow_mut(|w| w.push(Open { who, n, slot, then: Box::new(then) }));
    None
}
/// Nobody wants to know any more.
pub fn forget(who: usize) { WAITING.with_borrow_mut(|w| w.retain(|o| o.who != who)) }
/// Whatever `who` still waits for, now. Only as long as you wouldn't notice.
pub fn hurry(who: usize, most: Duration) {
    let Some(o) = WAITING.with_borrow_mut(|w| w.iter().position(|o| o.who == who).map(|i| w.remove(i))) else { return };
    if let Some(h) = wait(&o.slot, most) { (o.then)(h) }
}
/// The question `who` still waits for, to tell it from the next one.
pub fn latest(who: usize) -> Option<usize> { WAITING.with_borrow(|w| w.iter().find(|o| o.who == who).map(|o| o.n)) }

fn wait(slot: &Slot, most: Duration) -> Option<Vec<Hit>> {
    let mut a = slot.1.wait_timeout_while(slot.0.lock().unwrap(), most, |a| a.hits.is_none()).unwrap().0;
    let h = a.hits.take();
    a.late = h.is_none();
    h
}
/// The late answers that are there.
fn deliver() {
    let ready: Vec<(Open, Vec<Hit>)> = WAITING.with_borrow_mut(|w| {
        let mut l = vec![];
        let mut i = 0;
        while i < w.len() { let h = w[i].slot.0.lock().unwrap().hits.take(); if let Some(h) = h { l.push((w.remove(i), h)) } else { i += 1 } }
        l
    });
    for (o, h) in ready { (o.then)(h) }
}

fn begin(path: PathBuf) -> Sender<Ask> {
    let (tx, rx) = channel::<Ask>();
    std::thread::spawn(move || {
        let mut store: Option<Store> = None;
        loop {
            let first = rx.recv_timeout(IDLE).or_else(|e| { store = None; if e == RecvTimeoutError::Timeout { rx.recv().map_err(|_| e) } else { Err(e) } });
            let Ok(first) = first else { return };
            // What was typed since then is what counts.
            let mut all = vec![first];
            while let Ok(a) = rx.try_recv() { all.retain(|b| b.who != a.who); all.push(a) }
            for a in all {
                #[cfg(feature = "drive")]
                std::thread::sleep(Duration::from_millis(SLOW.load(std::sync::atomic::Ordering::Relaxed)));
                if store.is_none() { store = Store::reader(&path).map_err(|e| eprintln!("aphelion: history: {e}")).ok() }
                let hits = store.as_ref().map(|s| { s.forget_answers(); look(s, &a.typed, a.room) }).unwrap_or_default();
                let late = { let mut to = a.to.0.lock().unwrap(); to.hits = Some(hits); to.late };
                a.to.1.notify_one();
                if late && !cfg!(test) { crate::plat::agents::on_main(deliver) }
            }
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_second_connection_sees_what_the_first_one_writes_and_erases() {
        let dir = std::env::temp_dir().join(format!("aphelion-seek-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let at = dir.join("aphelion.db");
        let s = Store::open(&at).unwrap();
        s.visit("https://nights.example/a", "Återvinning").unwrap();
        let find = |t: &str| ask(7, s.path(), t, 5, |_| ()).or_else(|| { let (tx, rx) = channel(); let mut got = None; let o = WAITING.with_borrow_mut(|w| w.pop()).unwrap(); if let Some(h) = wait(&o.slot, Duration::from_secs(5)) { tx.send(h).ok(); got = rx.recv().ok() } got }).unwrap();
        assert_eq!(find("återvinn").len(), 1);
        s.visit("https://nights.example/b", "Moon").unwrap();
        assert_eq!(find("moon").iter().map(|h| (h.0.url.as_str(), h.1)).collect::<Vec<_>>(), [("https://nights.example/b", false)]);
        // Erasing works while the other connection is open, and nothing comes back from there.
        s.clear_history().unwrap();
        assert!(find("moon").is_empty() && find("återvinn").is_empty());
        // A favorite you add is there at once, too.
        s.set("favs", r#"[["https://moon.example/","Moon"]]"#).unwrap();
        assert_eq!(find("moon").len(), 1);
        // It can't write.
        assert!(Store::reader(&at).unwrap().visit("https://a.example/", "A").is_err());
        // Without a file, no second one.
        assert!(Store::open(std::path::Path::new(":memory:")).unwrap().path().is_none());
        std::fs::remove_dir_all(&dir).ok();
    }
}
