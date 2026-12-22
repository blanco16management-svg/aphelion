//! Test builds only: reads commands from the file in HUSH_DRIVE and prints what happened.
use crate::app;
use crate::plat::{hands, key_win, later};

pub fn start() {
    let Ok(text) = std::env::var("HUSH_DRIVE").and_then(|p| std::fs::read_to_string(p).map_err(|_| std::env::VarError::NotPresent)) else { return };
    let mut at = 0.5;
    for line in text.lines().map(String::from).filter(|l| !l.is_empty()) {
        if let Some(s) = line.strip_prefix("wait ") { at += s.parse::<f64>().unwrap() } else {
            later(at, move || run(&line));
            at += 0.05;
        }
    }
}

fn run(line: &str) {
    let (cmd, arg) = line.split_once(' ').unwrap_or((line, ""));
    match cmd {
        "quit" => return hands::quit(),
        "cmd" => return app::command(arg.parse().unwrap(), None),
        "erase" => return app::erase_private(),
        _ => {}
    }
    let Some(w) = key_win() else { return println!("no window") };
    let v = w.web();
    let say = |tag: &'static str| move |r: Result<serde_json::Value, String>| println!("{tag} {}", match r { Ok(v) => v.to_string(), Err(e) => format!("error {e}") });
    match cmd {
        "new" => drop(w.new_tab(arg, true)),
        "bg" => drop(w.new_tab(arg, false)),
        "go" => w.go(&crate::store::resolve(arg, &w.engine())),
        "type" => { w.focus_address(); hands::write(&w, arg); println!("picks {:?}", w.picks.borrow()) }
        "submit" => w.submit(),
        "sleep" => w.sleep_old(-1),
        "lock" => w.lock(),
        "id" => println!("window {}", hands::id(&w)),
        "size" => { let p = nums(arg); hands::size(&w, p[0], p[1]) }
        "dump" => for t in w.order() {
            println!("{}{} [{}] {} | {} | {}{}{}", if t.id == w.active.get() { "*" } else { " " }, t.id, t.group.borrow().as_deref().unwrap_or("-"), t.name(), t.url.borrow(), if t.asleep.get() { "asleep" } else { "awake" }, if t.loud() { " loud" } else { "" }, if t.muted.get() { " muted" } else { "" })
        },
        "hits" => println!("hits {:?}", w.hits.borrow().iter().map(|(r, h)| format!("{h:?}@{:.0},{:.0}", r.x + r.w / 2.0, r.y + r.h / 2.0)).collect::<Vec<_>>()),
        "shot" => hands::shot(&w, arg.to_string()),
        "tor" => w.set_tor(arg == "on"),
        "torstate" => println!("tor {} names {} addresses {}", crate::tor::state(), crate::tor::NAMES.load(std::sync::atomic::Ordering::Relaxed), crate::tor::ADDRESSES.load(std::sync::atomic::Ordering::Relaxed)),
        "features" => println!("features off: {}", hands::hardened()),
        "lists" => app::update_lists(),
        "shield" => app::toggle_shield(&w),
        "fill" => w.logins(),
        "ask" => println!("ask {:?}", w.asking(|a| (a.title.clone(), a.sub.clone(), a.acts.iter().map(|a| a.0).collect::<Vec<_>>()))),
        "answer" => w.answer(arg.parse().unwrap()),
        "mute" => w.mute(w.active.get()),
        "media" => app::media(w.private, arg),
        "playing" => println!("playing {}", { let mut j = app::playing_json(w.private); if j["art"].is_string() { j["art"] = "picture".into() } j }),
        "player" => { w.player.set(arg != "off"); w.shell.player(arg != "off") }
        "dev" => w.dev(arg),
        "devjs" => if let Some(d) = w.current().and_then(|t| t.dev.borrow().clone()) { d.js(arg, false, say("devjs")) },
        "downloads" => println!("downloads {:?}", app::download_look()),
        "wins" => println!("windows {:?}", app::windows().iter().map(|w| (w.private, w.tabs.borrow().len())).collect::<Vec<_>>()),
        // Real mouse and key events, from the window's top left.
        "click" => { let p = nums(arg); hands::mouse(&w, &[(p[0], p[1])]) }
        "tap" => { let p = nums(arg); hands::tap(&w, p[0], p[1]) }
        "hover" => { let p = nums(arg); w.hover(Some((p[0], p[1]))) }
        "drag" => { let p = nums(arg); hands::mouse(&w, &(0..=8).map(|i| { let k = i as f64 / 8.0; (p[0] + (p[2] - p[0]) * k, p[1] + (p[3] - p[1]) * k) }).collect::<Vec<_>>()) }
        "key" => { let (code, chars) = arg.split_once(' ').unwrap_or((arg, "")); hands::key(&w, code.parse().unwrap(), chars) }
        "press" => hands::press(arg),
        "blocked" => println!("blocked {} rules {}", app::with(|a| a.store.borrow().blocked(crate::pages::today())), hands::rules()),
        "js" => if let Some(v) = v { v.js(arg, false, say("js")) },
        "own" => if let Some(v) = v { v.js(arg, true, say("own")) },
        "say" => println!("{arg}"),
        _ => println!("unknown {cmd}"),
    }
}

fn nums(s: &str) -> Vec<f64> { s.split(' ').map(|n| n.parse().unwrap()).collect() }
