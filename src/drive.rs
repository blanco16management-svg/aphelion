//! Test builds only: reads commands from the file in APHELION_DRIVE and prints what happened.
use crate::app;
use crate::plat::{hands, key_win, later};
use crate::win::{FLOATS, Float, Win};
use std::rc::Rc;

/// How long parts of Aphelion took, and every message Windows had for it: that long the window couldn't do anything else.
pub struct Took(&'static str, std::time::Instant);
thread_local!(static SPENT: std::cell::RefCell<Vec<(&'static str, f64)>> = std::cell::RefCell::default());
/// A question to a page that has no answer yet. It counts until the answer is printed, or the page is gone.
struct Asked;
thread_local!(static OPEN: std::cell::Cell<u32> = const { std::cell::Cell::new(0) });
impl Asked { fn new() -> Self { OPEN.set(OPEN.get() + 1); Asked } }
impl Drop for Asked { fn drop(&mut self) { OPEN.try_with(|o| o.set(o.get().saturating_sub(1))).ok(); } }
/// What the list says once your history has answered, at the latest after four seconds.
fn then(w: Rc<Win>, owed: Asked, tries: u32) {
    if crate::seek::latest(w.seeker(0)).is_some() && tries < 32 { return later(0.1, move || then(w, owed, tries + 1)) }
    println!("then {:?}", w.picks.borrow().iter().map(|p| p.row.title.clone()).collect::<Vec<_>>());
    drop(owed)
}
/// A slow computer may still owe the last answers. Three seconds are enough, some pages never answer.
fn quit(tries: u32) { if OPEN.get() > 0 && tries < 30 { later(0.1, move || quit(tries + 1)) } else { hands::quit() } }
thread_local!(pub static CHOSEN: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) });
/// Where a test keeps the files it chooses: with everything else that is thrown away after it.
fn files() -> std::path::PathBuf { let d = std::env::var_os("APHELION_DATA").map_or_else(std::env::temp_dir, std::path::PathBuf::from).join("chosen"); std::fs::create_dir_all(&d).ok(); d }
/// Every question the database got.
static ASKED: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(vec![]);
pub fn count(db: &mut rusqlite::Connection) {
    use rusqlite::trace::{TraceEvent, TraceEventCodes};
    db.trace_v2(TraceEventCodes::SQLITE_TRACE_STMT, Some(|e: TraceEvent<'_>| if let TraceEvent::Stmt(_, q) = e { ASKED.lock().unwrap().push(q.into()) })).unwrap();
}
/// APHELION_OFF=photo,light: what this run does without.
pub fn off(what: &str) -> bool {
    static ALL: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    ALL.get_or_init(|| std::env::var("APHELION_OFF").unwrap_or_default()).split(',').any(|w| w == what)
}
impl Took { pub fn new(n: &'static str) -> Took { Took(n, std::time::Instant::now()) } }
impl Drop for Took { fn drop(&mut self) { let ms = self.1.elapsed().as_secs_f64() * 1000.0; SPENT.with_borrow_mut(|s| s.push((self.0, ms))) } }
#[cfg(windows)]
pub fn since(n: &'static str, t: std::time::Instant) { let ms = t.elapsed().as_secs_f64() * 1000.0; SPENT.with_borrow_mut(|s| s.push((n, ms))) }
/// One message that took so long that you could see it, and what was done in it.
#[cfg(windows)]
pub struct Slow(u32, usize, std::time::Instant);
#[cfg(windows)]
impl Slow { pub fn new(kind: u32) -> Self { hands::BUSY.store(hands::clock(), std::sync::atomic::Ordering::Relaxed); Self(kind, SPENT.with_borrow(Vec::len), std::time::Instant::now()) } }
#[cfg(windows)]
impl Drop for Slow {
    fn drop(&mut self) {
        hands::BUSY.store(0, std::sync::atomic::Ordering::Relaxed);
        let took = self.2.elapsed().as_secs_f64() * 1000.0;
        if took < 24.0 { return }
        let what = SPENT.with_borrow(|s| s.get(self.1..).unwrap_or_default().iter().filter(|a| a.0 != "message").map(|a| format!("{} {:.0}", a.0.trim(), a.1)).collect::<Vec<_>>().join(", "));
        println!("slow {took:.0} ms, message {:#x}: {what}", self.0)
    }
}
/// Since the last time: how long the window was busy in all, how often for longer than a picture takes, and with what.
fn busy(what: &str) {
    let all = SPENT.take();
    let of = |n: &str| all.iter().filter(|a| a.0 == n).map(|a| a.1).collect::<Vec<_>>();
    let (m, worst) = (of("message"), |l: &[f64]| l.iter().copied().fold(0.0, f64::max));
    println!("busy {what}: {:.0} ms in all, {} over 8 ms, {} over 16 ms, longest {:.1} ms", m.iter().sum::<f64>(), m.iter().filter(|t| **t > 8.0).count(), m.iter().filter(|t| **t > 16.0).count(), worst(&m));
    let mut names: Vec<&str> = all.iter().map(|a| a.0).filter(|n| *n != "message").collect();
    names.sort(); names.dedup();
    let mut l: Vec<_> = names.into_iter().map(|n| { let l = of(n); (l.iter().sum::<f64>(), n, l.len(), worst(&l)) }).collect();
    l.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (sum, n, times, longest) in l { println!("  {n}: {times} times, {sum:.1} ms, longest {longest:.1}") }
    let asked = std::mem::take(&mut *ASKED.lock().unwrap());
    let mut by = std::collections::HashMap::<&str, usize>::new();
    for q in &asked { *by.entry(&q[..q.len().min(70)]).or_default() += 1 }
    let mut by: Vec<_> = by.into_iter().collect();
    by.sort_by(|a, b| b.1.cmp(&a.1));
    println!("  database: {} questions, most often {:?}", asked.len(), by.iter().take(6).collect::<Vec<_>>())
}

/// APHELION_LIVE: a file that commands are still being written to. For bench/, which can't know beforehand how long a page takes.
fn follow(path: String, mut at: usize) {
    let text = std::fs::read(&path).unwrap_or_default();
    if let Some(end) = text.get(at..).and_then(|t| t.iter().rposition(|b| *b == b'\n')) {
        for line in String::from_utf8_lossy(&text[at..at + end]).lines().filter(|l| !l.is_empty()) { run(line) }
        at += end + 1;
    }
    later(0.1, move || follow(path, at));
}

pub fn start() {
    if let Ok(path) = std::env::var("APHELION_LIVE") { return later(0.1, move || follow(path, 0)) }
    let Ok(text) = std::env::var("APHELION_DRIVE").and_then(|p| std::fs::read_to_string(p).map_err(|_| std::env::VarError::NotPresent)) else { return };
    // APHELION_READY: a slow computer first gets its block lists ready. Otherwise the waits in a script would measure that.
    if std::env::var_os("APHELION_READY").is_some() && !app::is_ready() { return later(0.2, start) }
    let (mut at, mut steps) = (0.5, vec![]);
    for line in text.lines().map(String::from).filter(|l| !l.is_empty()) {
        if let Some(s) = line.strip_prefix("wait ") { at += s.parse::<f64>().unwrap() } else {
            steps.push((at, line));
            at += 0.05;
        }
    }
    step(steps.into(), 0, std::time::Instant::now(), 0.0, 0);
    // Another thread watches: a window that stands still can't say so itself.
    std::thread::spawn(|| loop {
        std::thread::sleep(std::time::Duration::from_secs(5));
        let Some((line, _)) = LAST.lock().unwrap().take_if(|l| l.1.elapsed().as_secs() > 25) else { continue };
        println!("standing still since: {line}");
    });
}
/// The line of the script that ran last, and when.
static LAST: std::sync::Mutex<Option<(String, std::time::Instant)>> = std::sync::Mutex::new(None);
/// Every line at its time. Before a heading, and before what is printed at once, a slow computer first gives the answers it still owes, and everything after it is that much later.
/// `held`: how often this heading waited. After four seconds it goes on: some pages never answer, and nothing waits for those again.
fn step(all: Rc<[(f64, String)]>, i: usize, began: std::time::Instant, late: f64, held: u32) {
    thread_local!(static LOST: std::cell::Cell<u32> = const { std::cell::Cell::new(0) });
    let Some((at, line)) = all.get(i) else { return };
    let due = at + late - began.elapsed().as_secs_f64();
    if due > 0.0 { let all = all.clone(); return later(due, move || step(all, i, began, late, held)) }
    if line.starts_with("say ") || ["windows", "dump", "ask", "menus", "leave"].contains(&line.as_str()) || line.starts_with("quick ") {
        LOST.set(LOST.get().min(OPEN.get()));
        if OPEN.get() > LOST.get() && held < 40 { let (all, late) = (all.clone(), began.elapsed().as_secs_f64() + 0.1 - at); return later(0.1, move || step(all, i, began, late, held + 1)) }
        if held >= 40 { LOST.set(OPEN.get()) }
    }
    // until ask Add: as long as a download takes, but not longer than a minute. What comes after it is that much later.
    if let Some(what) = line.strip_prefix("until ask ") && held < 600 && !key_win().is_some_and(|w| w.asking(|a| a.title.contains(what)).unwrap_or(false)) {
        let (all, late) = (all.clone(), began.elapsed().as_secs_f64() + 0.1 - at);
        return later(0.1, move || step(all, i, began, late, held + 1));
    }
    let next = all.clone();
    later(0.0, move || step(next, i + 1, began, late, 0));
    run(line);
}

fn stalls(from: std::time::Instant, was: std::time::Instant, over: f64) {
    let gap = was.elapsed().as_secs_f64() * 1000.0;
    if gap > over { println!("stall at {:.0} for {gap:.0}", (was - from).as_secs_f64() * 1000.0) }
    let was = std::time::Instant::now();
    later(0.004, move || stalls(from, was, over));
}

fn run(line: &str) {
    LAST.lock().unwrap().replace((line.into(), std::time::Instant::now()));
    let (cmd, arg) = line.split_once(' ').unwrap_or((line, ""));
    match cmd {
        "quit" => return quit(0),
        "menus" => return hands::menus(),
        "menu" => return hands::menu(arg),
        // panel Leave: the question in front, and which button.
        "panel" => return hands::panel(arg),
        "dark" => return hands::dark(),
        // clip some text: copies it. clip: whether anything is there.
        "clip" => { if !arg.is_empty() { crate::plat::copy(arg) } return println!("clip {}", crate::plat::clip_full()) }
        "cmd" => return app::command(arg.parse().unwrap(), None),
        // sounds: every sound Aphelion made since the last time, in order.
        "sounds" => return println!("sounds {:?}", crate::sound::HEARD.take()),
        // felt: how often the trackpad tapped since the last time.
        #[cfg(target_os = "macos")]
        "felt" => return println!("felt {}", crate::plat::TAPS.take()),
        "erase" => return app::erase_private(),
        // busy open tabs: what kept the window busy since the last time.
        "busy" => return busy(arg),
        // memory kinds: every process of this Aphelion, what it does and what it needs, as the Task Manager counts it.
        #[cfg(windows)]
        "memory" if arg == "kinds" => {
            let ask = r#"$w = @{}; Get-CimInstance Win32_PerfRawData_PerfProc_Process | ForEach-Object { $w[[int]$_.IDProcess] = $_.WorkingSetPrivate }; $all = 0; Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe' or Name='aphelion.exe'" | ForEach-Object { $k = if ($_.Name -eq 'aphelion.exe') { 'aphelion' } elseif ($_.CommandLine -match '--utility-sub-type=([\w.]+)') { $Matches[1] } elseif ($_.CommandLine -match '--type=([\w-]+)') { $Matches[1] } else { 'browser' }; $m = $w[[int]$_.ProcessId] / 1MB; $all += $m; 'kind {0} {1:N0} MB' -f $k, $m }; 'kinds together {0:N0} MB' -f $all"#;
            let o = std::process::Command::new("powershell").args(["-NoProfile", "-Command", ask]).output();
            return println!("{}", o.map(|o| format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)).replace('\r', "").trim().to_string()).unwrap_or_default());
        }
        // memory: what all engines need together. spare off: the page kept ready goes.
        #[cfg(windows)]
        "memory" => { let o = std::process::Command::new("powershell").args(["-NoProfile", "-Command", "$p = Get-Process msedgewebview2; '{0} engines, {1:N0} MB' -f $p.Count, (($p | Measure-Object PrivateMemorySize64 -Sum).Sum / 1MB)"]).output(); return println!("memory {}", o.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()) }
        #[cfg(windows)]
        "spare" => { crate::plat::web::KEEPS.set(arg != "off"); crate::plat::web::HASTY.set(arg == "hasty"); if arg == "off" { crate::plat::web::no_spare(None) } return println!("spare {}", crate::plat::web::spare().is_some()) }
        // stalls: from now on, every time Aphelion itself stood still for longer than a picture takes. stalls 12: for longer than that.
        "stalls" => { let now = std::time::Instant::now(); return stalls(now, now, arg.parse().unwrap_or(24.0)) }
        // cost: how long each thing that Settings asks for takes, in milliseconds.
        "cost" => {
            fn t<T>(what: &str, f: impl FnOnce() -> T) { let a = std::time::Instant::now(); let _ = f(); println!("cost {what} {:.1}", a.elapsed().as_secs_f64() * 1000.0) }
            t("default", crate::plat::is_default); t("browsers", crate::store::others); t("locks", crate::plat::can_unlock); t("extensions", crate::ext::json); t("update", crate::update::look); t("you", || app::with(|a| crate::me::look(&a.store.borrow())));
            for _ in 0..2 { t("whole page", || app::with(|a| crate::pages::render("settings", &a.store.borrow(), false, false, false, 0, serde_json::Value::Null))) }
            return t("home", || app::with(|a| crate::pages::render("newtab", &a.store.borrow(), false, false, false, 0, serde_json::Value::Null)));
        }
        _ => {}
    }
    let Some(w) = key_win() else { return println!("no window") };
    let v = w.web();
    let say = |tag: &'static str| { let asked = Asked::new(); move |r: Result<serde_json::Value, String>| { println!("{tag} {}", match r { Ok(v) => v.to_string(), Err(e) => format!("error {e}") }); drop(asked) } };
    match cmd {
        "new" => drop(w.new_tab(if arg.is_empty() { crate::win::HOME } else { arg }, true)),
        "bg" => drop(w.new_tab(arg, false)),
        "go" => { w.end_typing(); w.go_typed(arg) }
        "type" => { w.focus_address(); hands::write(&w, arg); w.all_found(); println!("picks {:?}", w.picks.borrow().iter().map(|p| (&p.to, &p.row.title)).collect::<Vec<_>>()) }
        "letters" => { if !w.shell.typing() { w.focus_address() } hands::letters(&w, arg); w.all_found(); println!("field {} picks {:?}", hands::field(&w), w.picks.borrow().iter().map(|p| (&p.to, &p.row.title)).collect::<Vec<_>>()) }
        // slow 60: looking through the history takes that much longer. quick tub: types that and tells the list right away, and again when it is complete.
        "slow" => crate::seek::SLOW.store(arg.parse().unwrap(), std::sync::atomic::Ordering::Relaxed),
        "quick" => { if !w.shell.typing() { w.focus_address() } hands::letters(&w, arg); let tell = |w: &Win, when: &str| println!("{when} {:?}", w.picks.borrow().iter().map(|p| p.row.title.clone()).collect::<Vec<_>>()); tell(&w, "now"); let (w, owed) = (w.clone(), Asked::new()); later(0.8, move || then(w, owed, 0)) }
        "leave" => w.end_typing(),
        "arrow" => { w.pick_step(if arg == "up" { -1 } else { 1 }); println!("arrow {arg} {:?}", w.picked.get().map(|i| w.picks.borrow()[i].row.title.clone())) }
        "field" => println!("field {}", hands::field(&w)),
        // begins: whether the address in the field is there from its first letter on.
        "begins" => println!("begins {} of {}", hands::begins(&w), w.shell.address()),
        "submit" => w.submit(),
        // swipe 300 12: two fingers go so far to the side, in so many steps.
        #[cfg(target_os = "macos")]
        "swipe" => { let (x, n) = arg.split_once(' ').unwrap(); hands::swipe(&w, x.parse().unwrap(), n.parse().unwrap()) }
        "sleep" => w.sleep_old(-1),
        // write hello: real letters into the field of the page that is in focus.
        "write" => if let Some(v) = &v { for c in arg.chars() { v.type_in(&c.to_string()) } },
        // nonet https://example.com/: the page you get there without internet.
        "nonet" => if let Some(v) = &v { v.stand_in(arg, &crate::pages::offline(arg, "This computer isn’t connected to Wi-Fi or a cable right now.", "", &serde_json::json!({"best": 412}))) },
        "invite" => crate::me::invited(arg),
        // wrapped full, thin, first or empty: a made-up year to look back on.
        "wrapped" => crate::wrapped::pretend(arg),
        "lock" => w.lock(),
        "front" => hands::front(&w, arg != "off"),
        "id" => println!("window {}", hands::id(&w)),
        "size" => { let p = nums(arg); hands::size(&w, p[0], p[1]) }
        "dump" => for t in w.order() {
            println!("{}{} [{}] {} | {} | {}{}{}{}", if t.id == w.active.get() { "*" } else { " " }, t.id, t.group.borrow().as_deref().unwrap_or("-"), t.name(), t.url.borrow(), if t.asleep.get() { "asleep" } else { "awake" }, if t.loud() { " loud" } else { "" }, if t.muted.get() { " muted" } else { "" }, if t.pinned.get() { " pinned" } else { "" })
        },
        "hits" => println!("hits {:?}", w.hits.borrow().iter().map(|(r, h)| format!("{h:?}@{:.0},{:.0}", r.x + r.w / 2.0, r.y + r.h / 2.0)).collect::<Vec<_>>()),
        // The whole screen with everything on it. A shot is only the window itself.
        #[cfg(target_os = "macos")]
        "screen" => println!("screen {arg} {:?}", std::process::Command::new("/usr/sbin/screencapture").args(["-x", arg]).status().map(|s| s.success())),
        #[cfg(windows)]
        "screen" => {}
        "shot" => hands::shot(&w, arg.to_string()),
        #[cfg(windows)]
        "parts" => hands::parts(&w, arg.into()),
        // film name 12: that many pictures of the bar, one after the other, to look at how it moves.
        "film" => { let (n, k) = arg.split_once(' ').unwrap_or((arg, "12")); hands::film(&w, n.into(), k.parse().unwrap(), 0) }
        // seen 3 name 6: goes to the third tab, and what is on the screen from that moment on.
        #[cfg(target_os = "macos")]
        "seen" => { let p: Vec<&str> = arg.split(' ').collect(); let id = w.tabs.borrow().get(p[0].parse::<usize>().unwrap() - 1).map(|t| t.id); if let Some(id) = id { let now = std::time::Instant::now(); if w.active.get() != id { w.select(id) }; println!("select took {} ms", now.elapsed().as_millis()); hands::seen(&w, p[1].into(), p[2].parse().unwrap(), now) } }
        // pace 120: how evenly the bar gets drawn, and how long it takes.
        "pace" => pace(&w, arg.parse().unwrap_or(120), vec![], std::time::Instant::now()),
        "tor" => w.set_tor(arg == "on"),
        // anyway one.example.com: as if you had pressed "Open anyway" for that site in this window.
        "anyway" => if let Some(v) = &v {
            #[cfg(target_os = "macos")]
            let who = v.who(Some(&w));
            #[cfg(windows)]
            let who = v.who();
            app::let_plain(&format!("http://{arg}/"), w.private, who.as_deref())
        },
        "bare" => w.set_bare(arg == "on"),
        // How many routes through Tor there are, and how large the page in front is.
        "routes" => println!("routes {} page {:?}", crate::tor::ROUTES.load(std::sync::atomic::Ordering::Relaxed), w.current().map(|t| { let a = t.at.get(); (a.w, a.h) })),
        "torstate" => println!("tor {} names {} addresses {}", crate::tor::state(), crate::tor::NAMES.load(std::sync::atomic::Ordering::Relaxed), crate::tor::ADDRESSES.load(std::sync::atomic::Ordering::Relaxed)),
        "features" => println!("features off: {}", hands::hardened()),
        "lists" => app::update_lists(),
        "shield" => app::toggle_shield(&w),
        // The page says its address while somebody is reading the old one: that ended everything once, but only now and then.
        "reading" => if let (Some(v), Some(t)) = (v, w.current()) { let u = t.url.borrow(); w.on_url(&v, v.url()); println!("reading {u}") },
        "fill" => w.logins(),
        // offered: the logins under the field you are in. offered 1: a real click on the second one.
        "offered" => { println!("offered {}", w.offered()); if let Some(i) = arg.parse::<f64>().ok().filter(|_| w.offered() != "nothing") { let a = w.float_at(Float::Fill); hands::mouse(&w, &[(a.x + 60.0, a.y + 6.0 + crate::ui::PICK * (i + 0.5))]) } }
        // ext add <id>, folder <path>, use/on/off/private/remove/options <id>, look, list, menu <what:0:id>.
        "ext" => { let (what, x) = arg.split_once(' ').unwrap_or((arg, "")); match what {
            "add" => crate::ext::add(&w, x), "folder" => crate::ext::add_folder(&w, x), "use" => w.use_ext(x), "on" => crate::ext::turn(x, true), "off" => crate::ext::turn(x, false),
            "private" => crate::ext::let_private(x, true), "remove" => crate::ext::remove(x), "options" => crate::ext::options(&w, x), "look" => crate::ext::look(), "locked" => crate::plat::ext::locked(), "photo" => crate::plat::ext::photo(x), "peek" => { let js = if x.is_empty() { crate::ext::says_js() } else { x.into() }; crate::plat::ext::inside(&js, |r| println!("peek {}", r.map_or("nothing".into(), |v| v.to_string()))) }
            // ext fine proton <its id>: whether it shows anything.
            "fine" => { let (name, id) = x.split_once(' ').unwrap(); crate::ext::fine(name, id) }
            _ => for e in crate::ext::all() { println!("ext {} {} {} on {} private {} badge {:?} popup {:?} can {:?}", e.id, e.name, e.version, e.on, e.private, crate::plat::ext::badge(&w, &e.id), crate::plat::ext::shown(), e.can) },
        } }
        "ask" => println!("ask {:?}", w.asking(|a| (a.title.clone(), a.sub.clone(), a.acts.iter().map(|a| a.0).collect::<Vec<_>>()))),
        // As if the engine had said that this page no longer answers. It does, so the question is gone in a moment.
        "stuck" => if let Some(v) = w.web() { w.on_stuck(&v); println!("stuck asks {:?}", w.asking(|a| a.sub.lines().map(String::from).collect::<Vec<_>>())) },
        "answer" => w.answer(arg.parse().unwrap()),
        // small: the small windows, and whose name stands over each. small close: as if you closed the one in front. small js 1+1: runs that in it.
        // Whether it is the front app: without that a Mac sends it no keys.
        #[cfg(target_os = "macos")]
        "active" => println!("active {}", objc2_app_kit::NSApplication::sharedApplication(objc2::MainThreadMarker::new().unwrap()).isActive()),
        // Tells from now on where the window stands when it stands still, and what everyone else does at that moment.
        #[cfg(windows)]
        "watch" => hands::watch(),
        // Reads the block lists again.
        #[cfg(windows)]
        "relist" => crate::plat::lists_changed(),
        // first off: the window waits for the processor like everyone else, to see what it is worth.
        #[cfg(windows)]
        "first" => crate::plat::first(arg != "off"),
        "small" => { let all: Vec<_> = w.small.borrow().iter().map(|s| (s.tab.clone(), s.frame.clone())).collect(); match arg.split_once(' ').unwrap_or((arg, "")) {
            ("", _) => println!("small {:?}", all.iter().map(|(t, f)| (t.host(), f.as_ref().map(|f| (f.called(), f.is_front())))).collect::<Vec<_>>()),
            ("close", _) => for (t, _) in &all { w.close_small(t.id, false); },
            // The button in its corner.
            ("button", _) => for (_, f) in &all { if let Some(f) = f { f.press_close() } },
            (_, js) => match all.first().and_then(|a| a.0.view.borrow().clone()) { Some(v) => v.js(js, false, say("small js")), None => println!("no small window") },
        } }
        "mute" => w.mute(w.active.get()),
        "media" => app::media(w.private, arg),
        // hear 124 minor: a made-up song instead of the page's own. hear off.
        "hear" => crate::listen::fake(arg),
        "journey" => match arg { "off" => w.end_journey(), a => w.journey(a == "alone") },
        "heard" => println!("heard {}", crate::listen::heard()),
        "playing" => println!("playing {}", { let mut j = app::playing_json(w.private); if j["art"].is_string() { j["art"] = "picture".into() } j }),
        "player" => { w.player.set(arg != "off"); w.show(Float::Player) }
        "sync" => crate::sync::drive(arg),
        "shelf" => w.show_shelf(arg != "off"),
        "tabs" => { w.list_tabs(arg); println!("picks {:?}", w.picks.borrow().iter().map(|p| (&p.to, &p.row.title)).collect::<Vec<_>>()) }
        "pin" => w.pin(w.active.get(), arg != "off"),
        "find" => { w.find_bar(true); hands::write_find(&w, arg); w.find(false) }
        "group" => match arg.split_once(' ') { Some((k, n)) => { w.show_group(Some(k), true); hands::write_find(&w, n); w.wrote() } None => w.show_group(Some(arg).filter(|a| *a != "off"), false) },
        // The sidebar: space 2, newspace, clear, fav, side, sideover, wheel dx dy n.
        "space" => w.go_space(arg.parse().unwrap()),
        "newspace" => w.new_space(),
        "clear" => w.clear(),
        "fav" => { let t = w.current().unwrap(); w.favor(t.id, !t.fav.get()) }
        // held on, held off: as if the last key was still down.
        "held" => crate::fresh::PRETEND.set(Some(arg == "on")),
        "side" => w.toggle_side(),
        "sideover" => w.side_over(arg != "off"),
        "where" => println!("where {:?} at {} side {:?} {:?}", w.here().iter().map(|t| (t.id, t.space.get(), t.fav.get(), t.pinned.get(), t.group.borrow().clone())).collect::<Vec<_>>(), w.space.get(), w.side_now(), w.shell.stage()),
        "wheel" => { let n = nums(arg); w.side_wheel(0.0, 0.0, true, false, false); for _ in 0..n[2] as u32 { w.side_wheel(n[0], n[1], false, false, false) } if n.get(3) != Some(&1.0) { w.side_wheel(0.0, 0.0, false, true, false) } }
        "newgroup" => drop(w.new_group(w.active.get())),
        "groups" => println!("groups {:?}", w.order().iter().map(|t| (t.id, t.group.borrow().as_deref().map(|g| crate::groups::look(g, w.private).name))).collect::<Vec<_>>()),
        // Where the bar says everything is, and whether that is what a drag counted on.
        "laid" => { let was = w.motion.places.borrow().clone(); w.shell.redraw(); hands::now(&w); let now = w.motion.places.borrow().clone(); let off = was.iter().map(|q| now.iter().find(|n| n.0 == q.0).map_or(999.0, |n| (n.1.x - q.1.x).abs().max((n.1.y - q.1.y).abs()))).fold(0.0, f64::max); println!("laid {} off by {off:.1}", was.len() == now.len()) }
        "places" => println!("places {:?}", w.motion.places.borrow().iter().map(|(s, r)| format!("{s:?}@{:.0},{:.0}+{:.0}x{:.0}", r.x, r.y, r.w, r.h)).collect::<Vec<_>>()),
        "read" => w.read(),
        // profile Bank Green tor swedbank.se: a new one, with a site in it.
        "profile" => { let p: Vec<&str> = arg.split(' ').collect(); let new = crate::profile::add(p[0], p[1], crate::profile::Route::from_key(p[2])); for h in &p[3..] { crate::profile::put(h, Some(new.id)) } println!("profile {} {}", new.id, new.name) }
        // route 0 lookups: another way for a profile, as Settings does it.
        "route" => { let (id, r) = arg.split_once(' ').unwrap(); let mut p = crate::profile::get(id.parse().unwrap()); p.route = crate::profile::Route::from_key(r); crate::profile::save(&p); for w in app::windows() { w.profile_changed(p.id) } }
        "gone" => { let p = crate::profile::get(arg.parse().unwrap()); for w in app::windows() { let l: Vec<u32> = w.tabs.borrow().iter().filter(|t| t.profile.get() == p.id).map(|t| t.id).collect(); l.into_iter().for_each(|t| w.close_tab(t)) } app::with(|a| a.store.borrow().drop_profile(p.id).ok()); crate::plat::drop_profile(&p) }
        "wipe" => crate::plat::wipe(&w),
        "setfix" => { let (h, n) = arg.split_once(' ').unwrap(); app::with(|a| a.store.borrow().set_fix(h, n.parse().unwrap()).unwrap()) }
        "set" => { let (k, v) = arg.split_once(' ').unwrap(); app::set_pref(k, v) }
        // protects: what guards you, as it is now.
        "protects" => println!("protects {}", ["shield", "https", "clean", "signal"].map(|k| format!("{k}={}", app::pref(k))).join(" ")),
        "pref" => { let (k, v) = arg.split_once(' ').unwrap(); app::with(|a| a.store.borrow().set(k, v).unwrap()) }
        "lookups" => println!("lookups {:?}", std::mem::take(&mut *crate::lookup::LOG.lock().unwrap())),
        "again" => if let Some(i) = arg.parse::<usize>().ok() { app::shelf_press(&w, i, "retry") },
        "in" => { let (id, u) = arg.split_once(' ').unwrap(); w.new_tab_in(u, true, Some(id.parse().unwrap())); }
        "refused" => println!("refused {:?}", app::last_refused()),
        "profiles" => println!("profiles {:?} tabs {:?}", crate::profile::all().iter().map(|p| (p.id, p.name.clone(), p.route)).collect::<Vec<_>>(), w.order().iter().map(|t| (t.id, t.profile.get(), t.host())).collect::<Vec<_>>()),
        "report" => println!("report {:?}", w.current().map(|t| { let r = t.report.borrow(); (r.stopped(), r.parties(&t.host())) })),
        // stopped https://ads.example/x 12: as if the page had asked for that, so many times.
        "stopped" | "asked" => if let (Some(v), Some((u, n))) = (&v, arg.split_once(' ')) { for _ in 0..n.parse().unwrap() { w.seen(v, u, cmd == "stopped") } },
        "site" => w.show_site(arg != "off"),
        "fix" => w.fix(),
        "vpn" => w.show_vpn(arg != "off"),
        "choose" => w.chose(arg),
        // Cleaning up at the worst moment: the new version waits already.
        #[cfg(windows)]
        "update" if arg == "tidy" => crate::plat::update::tidy(),
        "update" => crate::update::asked(arg),
        "pop" => w.pop_video(w.active.get()),
        // over Site fix, or: down Site fix. How a button looks under the mouse, and while it is pressed.
        "over" | "down" => { let (f, what) = arg.split_once(' ').unwrap(); w.shell.point_for_test(FLOATS.into_iter().find(|x| format!("{x:?}") == f).unwrap(), what, cmd == "down") }
        "card" => println!("card {}", w.card_words()),
        // grip tab2 20 640 400: takes hold there and moves here, without letting go. let 640 400: lets go.
        "grip" => { let p = spots(&w, arg); w.press(p[0], p[1]); w.pull(p[2], p[3]); println!("held {:?}", w.held.get().map(|h| h.3)) }
        "let" => { let p = spots(&w, arg); w.release(p[0], p[1]) }
        // over there 400: the first tab of this window into the row of the other one, that far from its left edge.
        "there" => if let Some(o) = app::windows().into_iter().find(|o| !Rc::ptr_eq(o, &w)) {
            let (from, to) = (spots(&w, "tab1 20"), o.shell.point_in(&w.shell, arg.parse().unwrap(), 20.0));
            w.press(from[0], from[1]);
            w.pull(to.0, to.1);
            println!("held {:?}", w.held.get().map(|h| h.3));
            w.release(to.0, to.1);
        },
        "panels" => println!("panels {:?}", w.shell.seen_for_test()),
        "press_on" => { let (f, what) = arg.split_once(' ').unwrap(); let f = FLOATS.into_iter().find(|x| format!("{x:?}") == f).unwrap(); w.shell.press_for_test(f, what) }
        "state" => println!("state reader {:?} video {} found {:?} shelf {:?}", w.current().and_then(|t| t.reader.get()), w.current().is_some_and(|t| t.video.get()), w.found(), app::shelf(w.private).iter().map(|d| { let l = d.look(); (l.name, l.line, l.state) }).collect::<Vec<_>>()),
        "dev" => w.dev(arg),
        // chat: opens the chat beside the tabs. chat site: begins with a website. chat off: closes it. talkjs …: in its page.
        "chat" => if arg == "off" { w.show_chat(false, "") } else { w.show_chat(true, arg) },
        "talkjs" => { let v = w.chat.borrow().clone(); match v { Some(v) => v.js(arg, false, say("talkjs")), None => println!("talkjs no chat") } }
        "devjs" => if let Some(d) = w.current().and_then(|t| t.dev.borrow().clone()) { d.js(arg, false, say("devjs")) },
        "downloads" => println!("downloads {:?}", app::download_look(w.private)),
        "wins" => println!("windows {:?}", app::windows().iter().map(|w| (w.private, w.tabs.borrow().len())).collect::<Vec<_>>()),
        // Real mouse and key events, from the window's top left.
        "click" => { let p = nums(arg); hands::mouse(&w, &[(p[0], p[1])]) }
        // on a.btn: a real click in the middle of that part of the page.
        "on" => if let (Some(v), Some(t)) = (v, w.current()) {
            let (at, z, w) = (t.at.get(), v.zoom(), w.clone());
            v.js(&format!("(()=>{{const r=document.querySelector({}).getBoundingClientRect();return[r.x+r.width/2,r.y+r.height/2]}})()", serde_json::Value::from(arg)), false, move |r| {
                let n: Vec<f64> = r.ok().and_then(|r| r.as_array().map(|a| a.iter().filter_map(|n| n.as_f64()).collect())).unwrap_or_default();
                match n[..] { [x, y] => hands::tap(&w, w.shell.side() + at.x + x * z, w.shell.high() + at.y + y * z), _ => println!("on: nothing there") }
            });
        }
        // fall panic, fall fault: Aphelion itself stops, in one way or the other.
        "fall" => crate::crash::fall(arg),
        // die: the engine under the page you see stops, die 3: under the third tab.
        "die" => { let t = arg.parse::<usize>().ok().and_then(|n| w.tabs.borrow().get(n - 1).cloned()).or_else(|| w.current()); if let Some(v) = t.and_then(|t| t.view.borrow().clone()) { v.cut_short() } }
        "tap" => { let p = nums(arg); hands::tap(&w, p[0], p[1]) }
        "shiftclick" => { let p = nums(arg); hands::shift_tap(&w, p[0], p[1]) }
        // hit Shield, or: hit Kit dark. A real click on a button of the bar, or of a panel.
        "hit" => {
            // hit #3: the third tab, whatever its number is.
            let nth = arg.strip_prefix('#').and_then(|n| n.parse::<usize>().ok()).and_then(|n| w.tabs.borrow().get(n - 1).map(|t| format!("Tab({})", t.id)));
            let arg = nth.as_deref().unwrap_or(arg);
            let at = match arg.split_once(' ') {
                Some((f, what)) => FLOATS.into_iter().find(|x| format!("{x:?}") == f).and_then(|f| { let a = w.float_at(f); w.shell.spots(f).iter().find(|h| h.2 == what).map(|h| (a.x + h.0.x + h.0.w / 2.0, a.y + h.0.y + h.0.h / 2.0)) }),
                None => w.hits.borrow().iter().find(|h| format!("{:?}", h.1) == arg).map(|h| (h.0.x + h.0.w / 2.0, h.0.y + h.0.h / 2.0)),
            };
            match at { Some(p) => hands::tap(&w, p.0, p.1), None => println!("no {arg}") }
        }
        // Right click. Prints the menu of the page instead of opening it.
        "rclick" => { let p = nums(arg); hands::right(&w, p[0], p[1]) }
        // context Menu, or: context #1. A right click on a button of the bar, or on a tab.
        "context" => {
            let nth = arg.strip_prefix('#').and_then(|n| n.parse::<usize>().ok()).and_then(|n| w.tabs.borrow().get(n - 1).map(|t| format!("Tab({})", t.id)));
            let arg = nth.as_deref().unwrap_or(arg);
            let at = w.hits.borrow().iter().find(|h| format!("{:?}", h.1) == arg).map(|h| (h.0.x + h.0.w / 2.0, h.0.y + h.0.h / 2.0));
            match at { Some(p) => w.context(p.0, p.1), None => println!("no {arg}") }
        }
        // Holds the button down until "drop".
        "hold" => { let p = spots(&w, arg); w.hover(Some((p[0], p[1]))); w.press(p[0], p[1]); }
        "drop" => { let p = if arg.is_empty() { vec![-1.0, -1.0] } else { spots(&w, arg) }; w.release(p[0], p[1]) }
        // Moves the mouse with the button down.
        "carry" => { let p = spots(&w, arg); w.pull(p[0], p[1]) }
        "hover" => { let p = spots(&w, arg); w.hover(Some((p[0], p[1]))) }
        "drag" => { let p = spots(&w, arg); hands::mouse(&w, &(0..=8).map(|i| { let k = i as f64 / 8.0; (p[0] + (p[2] - p[0]) * k, p[1] + (p[3] - p[1]) * k) }).collect::<Vec<_>>()) }
        "key" => { let (code, chars) = arg.split_once(' ').unwrap_or((arg, "")); hands::key(&w, code.parse().unwrap(), chars) }
        "press" => hands::press(arg),
        // take saved.html: the bookmarks out of a file that "file" wrote. marks: all of them in their order, folders in brackets, and which can be seen.
        "take" => { println!("take {:?}", app::with(|a| a.store.borrow_mut().import_file(&files().join(arg)))); app::bookmarks_changed() }
        "marks" => {
            fn says(l: &[crate::marks::Mark]) -> String { l.iter().map(|m| match m { crate::marks::Mark::Page { title, .. } => title.clone(), crate::marks::Mark::Folder { name, all, .. } => format!("[{name}: {}]", says(all)) }).collect::<Vec<_>>().join(" ") }
            println!("marks {} | seen {} high {} page {:.0}", says(&app::with(|a| a.store.borrow().shelf())), w.hits.borrow().iter().filter(|h| matches!(h.1, crate::ui::Hit::Mark(_))).count(), w.high(), w.shell.high());
        }
        // naming Work: writes that where a folder or a group gets its name.
        "naming" => { hands::write_find(&w, arg); w.wrote() }
        // file passwords.csv url,username,password\n…: writes that file, and it is the next one you choose.
        // file many.csv *400: the same with that many logins.
        "file" => {
            let (name, text) = arg.split_once(' ').unwrap_or((arg, ""));
            let text = match text.strip_prefix('*').and_then(|n| n.parse::<u32>().ok()) { Some(n) => (0..n).fold(String::from("url,username,password\n"), |t, i| t + &format!("https://s{i}.example/,u{i},p{i}\n")), None => text.replace("\\n", "\n") };
            std::fs::write(files().join(name), text).unwrap();
            CHOSEN.set(Some(files().join(name).to_string_lossy().into()))
        }
        // chosen /a/picture.heic: the next file you choose, also on a page.
        "chosen" => CHOSEN.set(Some(arg.into())),
        "files" => println!("files {}", std::fs::read_dir(files()).unwrap().count()),
        "blocked" => println!("blocked {} rules {}", app::with(|a| a.store.borrow().blocked(crate::pages::today())), hands::rules()),
        "js" => if let Some(v) = v { v.js(arg, false, say("js")) },
        "own" => if let Some(v) = v { v.js(arg, true, say("own")) },
        // page newtab home.html: one of Aphelion's own pages as a file, to look at in another engine.
        "page" => { let (n, to) = arg.split_once(' ').unwrap(); let p = app::playing_json(w.private); let html = if n == "offline" { Some(crate::pages::offline("https://example.com/", "This computer isn’t connected to Wi-Fi or a cable right now.", "a", &serde_json::json!({}))) } else if n == "plain" { Some(crate::pages::plain("http://neverssl.com/")) } else if n == "error" { Some(crate::pages::error("https://nowhere.invalid/", "There is no site at this address, or you are offline.", true)) } else { app::with(|a| crate::pages::render(n, &a.store.borrow(), w.private, w.tor.get(), w.bare_pages.get(), w.stopped.get(), p)) }; std::fs::write(to, html.unwrap()).unwrap() }
        "say" => println!("{arg}"),
        _ => println!("unknown {cmd}"),
    }
}

/// "mid" is the middle of the window, where the divider of a split starts.
/// mid: halfway. tab2: the middle of the second tab, across and down.
fn spots(w: &crate::win::Win, s: &str) -> Vec<f64> {
    let mut s = s.replace("mid", &format!("{:.0}", w.shell.whole().0 / 2.0));
    for (i, t) in w.order().iter().enumerate().rev() {
        if let Some(q) = w.motion.places.borrow().iter().find(|q| q.0 == crate::ui::Slot::Tab(t.id)) { s = s.replace(&format!("tab{}", i + 1), &format!("{:.0} {:.0}", q.1.x + q.1.w / 2.0, q.1.y + q.1.h / 2.0)) }
    }
    // mark3: the third bookmark or folder you can see, and marks: the button for the others.
    let hits = w.hits.borrow();
    let at = |r: &crate::ui::R| format!("{:.0} {:.0}", r.x + r.w / 2.0, r.y + r.h / 2.0);
    if let Some(h) = hits.iter().find(|h| h.1 == crate::ui::Hit::Marks) { s = s.replace("marks", &at(&h.0)) }
    let seen: Vec<_> = hits.iter().filter(|h| matches!(h.1, crate::ui::Hit::Mark(_))).collect();
    for (i, h) in seen.iter().enumerate().rev() { s = s.replace(&format!("mark{}", i + 1), &at(&h.0)) }
    nums(&s)
}
fn nums(s: &str) -> Vec<f64> { s.split(' ').map(|n| n.parse().unwrap()).collect() }

fn pace(w: &Rc<Win>, left: usize, mut all: Vec<(f64, f64)>, last: std::time::Instant) {
    let ms = |l: &mut Vec<f64>| { l.sort_by(f64::total_cmp); format!("middle {:.1} slow {:.1} worst {:.1}", l[l.len() / 2], l[l.len() * 95 / 100], l[l.len() - 1]) };
    if left == 0 { all.remove(0); return println!("pace: between {} ms, drawing {} ms", ms(&mut all.iter().map(|a| a.0).collect()), ms(&mut all.iter().map(|a| a.1).collect())) }
    let w = w.clone();
    crate::plat::frame(1.0 / 60.0, move || {
        let (now, between) = (std::time::Instant::now(), last.elapsed().as_secs_f64() * 1000.0);
        w.shell.redraw();
        w.shell.draw_now();
        all.push((between, now.elapsed().as_secs_f64() * 1000.0));
        pace(&w, left - 1, all, now);
    });
}

/// Where the test server listens. Another one when somebody else is testing on this computer at the same time.
pub fn port() -> u16 { std::env::var("APHELION_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(8931) }
