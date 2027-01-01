//! Aphelion's own pages, served from aphelion:// and never from the network, and the scripts it adds to websites.
use crate::store::{ENGINES, PREFS, Store};
use crate::{app, plat, tor, ui};
use base64::Engine;
use serde_json::{Value, json};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

const CSS: &str = include_str!("pages/style.css");
/// Without a word about scripts, so none of them run.
const CSP: &str = "default-src 'none'; style-src 'unsafe-inline'; img-src data: aphelion:; font-src aphelion: data:";
/// Every time a page is made, its own scripts get a mark nobody can guess, and only what carries it runs. `body` has nothing in it yet that came from a website.
fn marked(body: &str) -> (String, String, String) {
    let mark = base64::engine::general_purpose::STANDARD.encode(crate::lock::random::<18>());
    (body.replace("<script>", &format!("<script nonce=\"{mark}\">")), format!("{CSP}; script-src 'nonce-{mark}'"), mark)
}
/// Where Aphelion's own pages get their font. Websites can't load it, or they could tell who uses Aphelion.
pub const FONT_AT: &str = "aphelion://font";
/// The film that plays the first time Aphelion opens, and where setup gets it. README.md beside it says how it is made.
pub const OPENING: &[u8] = include_bytes!("pages/film/opening.mp4");
/// Shown in Settings and on the release page.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Where anyone can get the code this version is made from.
pub const SOURCE: &str = "https://aphelionbrowser.com/get/source";

pub fn today() -> i64 { crate::store::now() / 86400 }

/// What was stopped: each of the last seven days, everything together, and since when.
pub fn nums(store: &Store) -> Value {
    let t = today();
    let (all, since) = store.blocked_all().unwrap_or((0, t));
    json!({"days": (t - 6..=t).map(|d| store.blocked(d)).collect::<Vec<_>>(), "all": all, "since": since})
}

pub fn data_url(d: &[u8]) -> String {
    let kind = match d { [0x89, b'P', ..] => "png", [0xff, 0xd8, ..] => "jpeg", [b'G', b'I', b'F', ..] => "gif", [b'R', b'I', b'F', b'F', ..] => "webp", [0, 0, 1, 0, ..] => "x-icon", _ => "png" };
    format!("data:image/{kind};base64,{}", base64::engine::general_purpose::STANDARD.encode(d))
}

/// The galaxy with its two ready-made pictures inside, for computers that can't draw it.
fn galaxy() -> &'static str {
    static WHOLE: OnceLock<String> = OnceLock::new();
    WHOLE.get_or_init(|| {
        let js = include_str!("pages/galaxy.js").replace("{{still}}", &data_url(include_bytes!("pages/galaxy.webp"))).replace("{{quiet}}", &data_url(include_bytes!("pages/quiet.webp")));
        // A test may take a computer without a graphics chip for one that has it ("soft"), or the other way around ("none").
        #[cfg(feature = "drive")]
        return match std::env::var("APHELION_CHIP").as_deref() { Ok("soft") => js.replace("&&!/swiftshader|basic render|llvmpipe|software/i.test(name)", ""), Ok("none") => js.replace("function able(){", "function able(){return false;"), _ => js };
        #[cfg(not(feature = "drive"))]
        js
    })
}

/// Profile pictures shared with the public page.
const PORTRAITS: &[(&str, &[u8])] = &[
    ("shiba", include_bytes!("pages/portraits/shiba.webp")),
    ("astronaut", include_bytes!("pages/portraits/astronaut.webp")),
    ("alien", include_bytes!("pages/portraits/alien.webp")),
    ("capy", include_bytes!("pages/portraits/capy.webp")),
    ("fox", include_bytes!("pages/portraits/fox.webp")),
    ("owl", include_bytes!("pages/portraits/owl.webp")),
    ("cyclops", include_bytes!("pages/portraits/cyclops.webp")),
    ("ringed", include_bytes!("pages/portraits/ringed.webp")),
    ("moon", include_bytes!("pages/portraits/moon.webp")),
    ("eclipse", include_bytes!("pages/portraits/eclipse.webp")),
    ("comet", include_bytes!("pages/portraits/comet.webp")),
    ("robot", include_bytes!("pages/portraits/robot.webp")),
    ("ghost", include_bytes!("pages/portraits/ghost.webp")),
    ("duck", include_bytes!("pages/portraits/duck.webp")),
    ("star", include_bytes!("pages/portraits/star.webp")),
    ("cool", include_bytes!("pages/portraits/cool.webp")),
    ("moai", include_bytes!("pages/portraits/moai.webp")),
    ("mona", include_bytes!("pages/portraits/mona.webp")),
    ("scream", include_bytes!("pages/portraits/scream.webp")),
    ("pharaoh", include_bytes!("pages/portraits/pharaoh.webp")),
    ("bust", include_bytes!("pages/portraits/bust.webp")),
    ("count", include_bytes!("pages/portraits/count.webp")),
    ("monster", include_bytes!("pages/portraits/monster.webp")),
    ("detective", include_bytes!("pages/portraits/detective.webp")),
    ("wizard", include_bytes!("pages/portraits/wizard.webp")),
    ("pirate", include_bytes!("pages/portraits/pirate.webp")),
    ("ninja", include_bytes!("pages/portraits/ninja.webp")),
    ("frog", include_bytes!("pages/portraits/frog.webp")),
    ("octopus", include_bytes!("pages/portraits/octopus.webp")),
];

/// Only these bundled names resolve, never a path supplied by a page.
pub fn portrait(host: &str) -> Option<&'static [u8]> {
    let name = host.strip_prefix("portrait-")?;
    PORTRAITS.iter().find(|p| p.0 == name).map(|p| p.1)
}

/// The picture you chose for the home screen.
pub fn picture_at() -> std::path::PathBuf { crate::store::data_dir().join("home.jpg") }
/// What is known about it, or nothing when it is gone.
fn picture(store: &Store) -> Value { Some(store.pref("home_picture")).filter(|p| !p.is_empty() && picture_at().exists()).and_then(|p| serde_json::from_str(&p).ok()).unwrap_or(Value::Null) }
/// Keeps a new one: a JPEG the page made small enough, and how light it is at the top, in the middle and at the bottom.
pub fn keep_picture(v: &str) -> Option<Value> {
    let v: Value = serde_json::from_str(v).ok()?;
    let light: Vec<f64> = v["light"].as_array()?.iter().filter_map(Value::as_f64).map(|x| x.clamp(0.0, 1.0)).collect();
    let d = base64::engine::general_purpose::STANDARD.decode(v["data"].as_str()?.strip_prefix("data:image/jpeg;base64,")?).ok()?;
    if light.len() != 3 || d.len() > 12_000_000 || !d.starts_with(&[0xff, 0xd8]) { return None }
    std::fs::create_dir_all(crate::store::data_dir()).ok()?;
    std::fs::write(picture_at(), d).ok()?;
    Some(json!({"at": crate::store::now(), "light": light}))
}

/// Whether the home screen was shown since Aphelion started. The first time, the logo opens into the galaxy.
static OPENED: AtomicBool = AtomicBool::new(false);
/// As many pages of the history as its list has at once. A search goes through all of them.
const MOST: usize = 1500;
/// What a search in the whole history found, for the list: rows and icons.
pub fn found(store: &Store, find: &str) -> Option<(Value, Value)> {
    let rows = store.history(find, 2 * MOST).ok()?;
    let mut icons = serde_json::Map::new();
    for h in rows.iter().map(|r| crate::store::host_of(&r.url)) { if icons.len() < 80 && !icons.contains_key(&h) { if let Some(i) = store.icon(&h) { icons.insert(h, data_url(&i).into()); } } }
    Some((json!(rows), icons.into()))
}
pub fn render(name: &str, store: &Store, private: bool, with_tor: bool, bare: bool, stopped: u32, playing: Value) -> Option<String> {
    let icon = |url: &str| store.icon(&crate::store::host_of(url)).map(|d| data_url(&d));
    let rows = |kind: &str, rows: Vec<crate::store::Page>| {
        let mut icons = serde_json::Map::new();
        for r in &rows {
            let h = crate::store::host_of(&r.url);
            if icons.len() < 150 && !icons.contains_key(&h) { if let Some(i) = store.icon(&h) { icons.insert(h, data_url(&i).into()); } }
        }
        json!({"kind": kind, "rows": rows, "icons": icons, "most": MOST})
    };
    // In a private window too: nothing of it is written down there.
    if name == "voidillion" { return Some(without_net("", "", &crate::fall::call(), &crate::fall::look(store, private), &hex(ui::accent(&store.pref("accent"))))) }
    let (title, body, data) = match name {
        "newtab" if private => ("New tab", include_str!("pages/private.html"), json!({"tor": with_tor, "bare": bare, "always": !with_tor && crate::profile::get(0).route == crate::profile::Route::Tor, "state": tor::state(), "engine": if with_tor || crate::profile::get(0).route == crate::profile::Route::Tor { "DuckDuckGo".into() } else { crate::store::engine(store, true) }, "stopped": stopped})),
        "newtab" => ("New tab", include_str!("pages/home.html"), json!({
            "favs": store.favorites().iter().map(|(u, t)| json!({"url": u, "title": t, "icon": icon(u)})).collect::<Vec<_>>(), "mine": store.get("favs").is_some(),
            "blocked": store.blocked(today()), "engine": store.pref("engine"), "playing": playing, "first": !OPENED.swap(true, Ordering::Relaxed),
            "prefs": {"scene": store.pref("scene"), "h24": store.pref("clock") != "12", "motion": store.on("home_motion"), "beat": store.pref("home_beat"), "count": store.on("home_count"), "me": store.on("home_me"), "music": store.on("home_music"), "favs": store.on("home_favs"),
                "galaxy": store.pref("home_galaxy"), "picture": picture(store), "place": store.pref("home_place"), "size": store.pref("home_clock"), "say": store.pref("home_say"), "words": store.pref("home_words"),
                "day": store.on("home_day"), "dates": store.pref("home_dates"), "weather": store.on("home_weather"), "city": store.pref("weather_place"), "unit": store.pref("weather_unit"), "nums": store.on("home_nums"), "sizes": store.pref("home_sizes")},
            "nums": nums(store), "year": store.year_button(), "note": store.get("note").is_some_and(|n| n == crate::update::NEWS),
            // In another order for everybody, or the first ones would be chosen more often.
            "heard": crate::heard::asks(store), "mac": cfg!(target_os = "macos"), "mix": !cfg!(feature = "drive"), "weather": crate::weather::last(store), "week": plat::week_starts(), "you": crate::me::look(store), "newyear": store.new_year_home(),
        })),
        // The window tells it about its own tabs.
        "groups" => ("Groups", include_str!("pages/groups.html"), json!({})),
        // Only a frame: what is in it comes from chat.rs, which knows which window it stands in.
        "chat" => ("Chat", include_str!("pages/chat.html"), json!({"mac": cfg!(target_os = "macos")})),
        // Private windows see none of what normal ones keep.
        _ if private => return None,
        "devices" => ("Your devices", include_str!("pages/list.html"), {
            let far = crate::sync::far_tabs();
            let rows: Vec<Value> = far.as_array().into_iter().flatten().flat_map(|d| d["tabs"].as_array().into_iter().flatten().map(|t| json!({"url": t["url"], "title": t["title"], "last": t["last"], "group": t["group"], "far": d["name"], "at": d["at"]})).collect::<Vec<_>>()).collect();
            let icons: serde_json::Map<String, Value> = rows.iter().filter_map(|r| r["url"].as_str()).filter_map(|u| Some((crate::store::host_of(u), Value::from(icon(u)?)))).collect();
            json!({"kind": "devices", "far": true, "most": MOST, "icons": icons, "rows": rows})
        }),
        "history" => ("History", include_str!("pages/list.html"), rows("history", store.history("", MOST).ok()?)),
        "bookmarks" => { let mut v = rows("bookmarks", store.bookmarks().ok()?); v["shelf"] = crate::marks::for_page(&store.shelf()); ("Bookmarks", include_str!("pages/list.html"), v) }
        "downloads" => ("Downloads", include_str!("pages/list.html"), json!({"kind": "downloads", "far": crate::sync::on(), "live": app::live_downloads(), "icons": {}, "most": MOST, "rows": store.downloads().ok()?.into_iter().map(|d| {
            let name = d.title.rsplit(['/', '\\']).next().unwrap_or("");
            let size = std::fs::metadata(&d.title).ok().map(|m| m.len());
            json!({"path": d.title, "name": name, "url": d.url, "last": d.last, "kind": ui::file_kind(name), "size": size.map(|s| ui::bytes(s as f64))})
        }).filter(|r| !app::is_coming(r["path"].as_str().unwrap_or(""))).collect::<Vec<_>>()})),
        "settings" => ("Settings", include_str!("pages/settings.html"), json!({ "sync": if app::there() { crate::sync::look() } else { json!({"open": true, "on": false, "devices": []}) }, "thanked": store.get("thanks").is_some_and(|t| t == "2"), "you": crate::me::look(store), "year": store.year_button(), "counted": store.year_any(), "cards": store.cards(), "type": store.year_type(), "picture": picture_at().exists(), "more": plat::PROFILES, "except": crate::kit::excepted(), "exts": crate::ext::json(), "extable": if plat::ext::works() { "" } else { plat::ext::NEEDS }, "extprivate": plat::ext::PRIVATE, "agents": plat::agents(),
            "prefs": PREFS.iter().map(|p| (p.0.to_string(), Value::from(store.pref(p.0)))).collect::<serde_json::Map<_, _>>(),
            "engines": ENGINES.iter().map(|e| e.0).collect::<Vec<_>>(), "extras": ui::tools::EXTRAS.iter().map(|e| json!([e.key, e.name, crate::icons::svg(e.icon, 18)])).collect::<Vec<_>>(), "accents": ui::ACCENTS.iter().map(|a| json!([a.0, hex(a.1)])).collect::<Vec<_>>(),
            "profiles": store.profiles().iter().map(|p| profile_json(store, p)).collect::<Vec<_>>(), "fixes": store.fixes().ok()?,
            "logins": store.all_accounts().ok()?, "allowed": store.all_allowed().ok()?, "open": store.open_sites().ok()?, "menus": app::MENUS, "keys": crate::keys::opening(),
            "browsers": crate::store::browsers().iter().map(|o| json!([o.0, o.1])).collect::<Vec<_>>(), "version": crate::update::words(VERSION), "home": SOURCE, "mac": cfg!(target_os = "macos"), "locks": plat::locks(), "vault": plat::VAULT, "passkeys": passkeys(), "update": crate::update::look(), "default": plat::is_default(), "show": plat::SHOW_FILE,
        })),
        "wrapped" => ("Wrapped", include_str!("pages/wrapped.html"), json!({"year": store.year(), "you": crate::me::look(store), "galaxy": store.pref("home_galaxy"), "h24": store.pref("clock") != "12"})),
        "journey" => ("Journey", include_str!("pages/journey.html"), json!({"playing": playing, "was": store.pref("journey_was"), "beat": store.pref("home_beat"), "self": app::windows().iter().any(|w| w.on_journey() && w.alone.get())})),
        "speed" => ("Speed test", include_str!("pages/speed.html"), json!({"now": crate::meter::look(), "tor": crate::profile::get(0).route == crate::profile::Route::Tor})),
        // It opens the logo itself.
        "welcome" => ("Welcome", include_str!("pages/welcome.html"), json!({ "first": !OPENED.swap(true, Ordering::Relaxed),
            "browsers": crate::store::browsers().iter().map(|o| json!([o.0, o.1])).collect::<Vec<_>>(), "engines": ENGINES.iter().map(|e| e.0).collect::<Vec<_>>(), "engine": store.pref("engine"), "favs": store.favorites(), "side": store.pref("tabs_at") == "side", "phone": app::phone_json(),
            "sounds": store.on("sounds"), "default": plat::is_default(), "mac": cfg!(target_os = "macos"), "vault": plat::VAULT, "light": store.on("light"), "you": crate::me::look(store),
        })),
        "new" => ("What’s new", include_str!("pages/new.html"), {
            OPENED.store(true, Ordering::Relaxed);
            json!({"version": VERSION.strip_suffix(".0").unwrap_or(VERSION), "you": crate::me::look(store), "galaxy": store.pref("home_galaxy"), "h24": store.pref("clock") != "12", "favs": store.favorites().iter().map(|(u, t)| json!({"title": t, "icon": icon(u)})).collect::<Vec<_>>()})
        }),
        // What you try yourself after the introduction: a new tab, and what is in it.
        "try" | "example" => ("Try it", include_str!("pages/try.html"), {
            let first = crate::first::letters(store);
            json!({"part": name, "galaxy": store.pref("home_galaxy"), "side": store.pref("tabs_at") == "side", "keys": crate::keys::now(1).map(|k| k.signs()).unwrap_or_default(), "letters": first.map(|f| f.0), "enter": if cfg!(windows) { "Enter" } else { "↩" }})
        }),
        // Once a year, in the first days of January.
        "newyear" => ("Happy New Year", include_str!("pages/newyear.html"), store.new_year_page()),
        "tour" => ("What’s new", include_str!("pages/tour.html"), {
            OPENED.store(true, Ordering::Relaxed);
            json!({"version": crate::update::words(VERSION), "galaxy": store.pref("home_galaxy"), "channel": store.pref("channel"), "store": plat::update::elsewhere(), "seen": crate::update::seen(store)})
        }),
        "handle" => ("Your @handle", include_str!("pages/handle.html"), json!({"you": crate::me::look(store)})),
        // `type`: what Aphelion Wrapped says about you, for its badge.
        "profile" => ("Profile", include_str!("pages/profile.html"), json!({"you": crate::me::look(store), "type": store.year_type(), "cards": store.cards(), "fall": crate::fall::look(store, false)})),
        // Every card that came out of a pack at the end of Wrapped. `soon`: there is one to open.
        "cards" => ("Your cards", include_str!("pages/cards.html"), json!({"cards": store.cards(), "soon": store.year_button()})),
        "dev" => ("Developer Tools", include_str!("pages/dev.html"), json!({"right": app::is_right(store), "mac": cfg!(target_os = "macos")})),
        _ => return None,
    };
    Some(shell(title, body, &data, &hex(ui::accent(&store.pref("accent")))))
}

/// A profile as Settings lists it.
pub fn profile_json(store: &Store, p: &crate::profile::Profile) -> Value {
    let sites: Vec<String> = store.profile_sites().unwrap_or_default().into_iter().filter(|s| s.1 == p.id).map(|s| s.0).collect();
    json!({"id": p.id, "name": p.name, "color": p.color, "route": p.route.key(), "sites": sites})
}

pub fn hex(c: ui::Rgb) -> String {
    let b = |v: f64| (v * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", b(c.0), b(c.1), b(c.2))
}

/// The button on a page that says why a site didn't open leads here: to the chat beside it. No app and no site has this address.
pub const SUPPORT: &str = "aphelion-support";
/// Data is JSON in a non-script element with `<` escaped, so a page title can't become code here.
fn shell(title: &str, body: &str, data: &Value, accent: &str) -> String {
    let prints_cards = body.contains("/*PRINT*/");
    let body = crate::icons::fill_in(&body.replace("{{mark}}", include_str!("../design/mark.svg").trim()).replace("/*FIELD*/", include_str!("pages/field.js")).replace("/*LOOKSCSS*/", include_str!("pages/looks.css")).replace("/*LOOKS*/", include_str!("pages/looks.js")).replace("/*PAIRCSS*/", include_str!("pages/pair.css")).replace("/*PAIR*/", include_str!("pages/pair.js")).replace("/*PICKSCSS*/", include_str!("pages/picks.css")).replace("/*FIRE*/", include_str!("pages/fire.js")).replace("/*CARDSCSS*/", include_str!("pages/cards.css")).replace("/*CARDS*/", include_str!("pages/cards.js")).replace("/*BUBBLESCSS*/", include_str!("pages/bubbles.css")).replace("/*BUBBLES*/", include_str!("pages/bubbles.js")).replace("/*CHAT*/", include_str!("pages/chat.js")).replace("/*SCENES*/", include_str!("pages/scenes.js")).replace("/*BRING*/", include_str!("pages/bring.js")).replace("/*SHOT*/", include_str!("pages/shot.js")).replace("/*MUSIC*/", include_str!("pages/music.js")).replace("/*DIAL*/", include_str!("pages/dial.js")).replace("/*WIDGETS*/", include_str!("pages/widgets.js")).replace("/*CLOCK*/", include_str!("pages/clock.js")).replace("/*NAMES*/", include_str!("pages/names.js")).replace("/*HANDLE*/", include_str!("pages/handle.js")).replace("/*HANDLECSS*/", include_str!("pages/handle.css")).replace("/*FACES*/", include_str!("pages/faces.js")).replace("/*FACECSS*/", include_str!("pages/faces.css")).replace("/*ROWS*/", include_str!("pages/rows.js")).replace("/*HOLE*/", include_str!("pages/hole.js")).replace("/*SHOWLIBS*/", include_str!("pages/libs/show.js")).replace("/*CINEMA*/", include_str!("pages/cinema.js")).replace("{{little}}", &data_url(include_bytes!("pages/little.webp"))).replace("/*ALBUM*/", include_str!("pages/album.js")).replace("/*PACK*/", include_str!("pages/pack.js")).replace("{{foil}}", &data_url(include_bytes!("pages/foil.webp"))).replace("{{sealed}}", &data_url(include_bytes!("pages/sealed.webp"))).replace("/*PRINT*/", include_str!("pages/print.js")).replace("/*NUMBERS*/", include_str!("pages/numbers.js")).replace("/*PICKS*/", include_str!("pages/picks.js")).replace("/*BRANDS*/", include_str!("pages/brands.js")).replace("/*WORDS*/", include_str!("pages/words.js")).replace("/*FILM*/", include_str!("pages/film.js")).replace("/*FILMCSS*/", include_str!("pages/film.css")).replace("/*GALAXY*/", &galaxy()));
    // A card is drawn into a canvas from a self-contained SVG. Its nested images
    // must be data URLs. Only the card pages need to carry the gallery as text.
    let body = if prints_cards && body.contains("/*PORTRAITS*/{}") {
        static ART: OnceLock<String> = OnceLock::new();
        let data = ART.get_or_init(|| {
            let all: serde_json::Map<String, Value> = PORTRAITS.iter().map(|(key, bytes)| (key.to_string(), Value::from(data_url(bytes)))).collect();
            Value::Object(all).to_string()
        });
        body.replace("/*PORTRAITS*/{}", data)
    } else { body };
    // A test may take a computer for one with less motion.
    #[cfg(feature = "drive")]
    let body = if std::env::var("APHELION_CALM").is_ok() { body.replace("matchMedia('(prefers-reduced-motion:reduce)').matches", "true") } else { body };
    let data = data.to_string().replace('<', "\\u003c");
    // The home screen shows a picture it has drawn itself (shot.js). Only the page that made one can use a blob: address.
    let (body, mut csp, mark) = marked(&body);
    if body.contains("function shot(") { csp = csp.replace("img-src", "img-src blob:") }
    // Setup opens with a film, which Aphelion carries with it.
    if body.contains("<video id=film ") { csp += "; media-src aphelion: blob:; connect-src aphelion:" }
    // A script that stops halfway leaves a page empty without a word. A test hears about it.
    let oops = if cfg!(feature = "drive") { format!("<script nonce=\"{mark}\">{{const f=m=>/^ResizeObserver/.test(m)||({})('aphelion','oops',String(m));addEventListener('error',e=>{{if(/^aphelion/.test(e.filename))f(e.message)}})}}</script>", plat::POST_JS) } else { String::new() };
    format!("<!doctype html><html lang=en><meta charset=utf-8><meta http-equiv=Content-Security-Policy content=\"{csp}\">{oops}<title>{title}</title><style>@font-face{{font-family:Aphelion;src:url({FONT_AT});font-weight:100 900;font-display:block}}{CSS}:root{{--ac:{accent}}}</style><script type=application/json id=data>{data}</script><script nonce=\"{mark}\">const D=JSON.parse(document.getElementById('data').textContent),send=(a,v='')=>({})('aphelion',a,String(v)),[SWING,GLIDE]=['--spring','--calm'].map(n=>getComputedStyle(document.documentElement).getPropertyValue(n).trim()),plate=(m,box)=>{{m.addEventListener('load',()=>{{const c=document.createElement('canvas');c.width=c.height=12;const x=c.getContext('2d');x.drawImage(m,0,0,12,12);const d=x.getImageData(0,0,12,12).data;let s=0,l=0;for(let i=0;i<d.length;i+=4){{const a=d[i+3]/255;s+=a;l+=a*(.3*d[i]+.59*d[i+1]+.11*d[i+2])/255}}if(s&&s<130&&l/s<.27)box.style.background='#e8ecf2'}})}},lamp=(box,rows)=>{{const l=document.createElement('div');l.className='lamp';let on=null,was=0,out=0;box.classList.add('lit');const to=r=>{{if(r===on&&(!r||l.isConnected))return;on=r;if(!r){{l.style.opacity=0;out=performance.now();return}}const b=box.getBoundingClientRect(),q=r.getBoundingClientRect(),y=q.top-b.top,put=()=>{{l.style.top=y+'px';l.style.bottom=b.bottom-q.bottom+'px'}};if(!l.isConnected||l.style.opacity==='0'&&performance.now()-out>110){{box.prepend(l);l.style.transition='none';l.style.opacity=0;put();l.offsetTop}}const down=y>was;was=y;l.style.transition=`top ${{down?.42:.22}}s var(--calm),bottom ${{down?.22:.42}}s var(--calm),opacity .12s ease-out`;put();l.style.opacity=1}};if(rows){{box.addEventListener('pointerover',e=>to(e.target.closest(rows)));box.addEventListener('pointerleave',()=>to(null))}}return to}},leave=(r,then)=>{{const key=r.contains(document.activeElement)&&document.activeElement.matches(':focus-visible'),near=r.nextElementSibling||r.previousElementSibling,end=()=>{{r.remove();if(key)near?.querySelector('button,select')?.focus();then?.()}};if(matchMedia('(prefers-reduced-motion:reduce)').matches)return end();r.style.overflow='hidden';r.style.pointerEvents='none';r.style.minHeight=0;r.animate([{{height:r.offsetHeight+'px',opacity:1}},{{height:0,paddingTop:0,paddingBottom:0,marginTop:0,opacity:0}}],{{duration:340,easing:GLIDE}}).onfinish=end}};</script>{body}</html>", plat::POST_JS)
}

/// An error page has the website's address, so the font comes along inside it.
fn own_font() -> String { format!("@font-face{{font-family:Aphelion;src:url(data:font/ttf;base64,{});font-weight:100 900}}", base64::engine::general_purpose::STANDARD.encode(ui::FONT)) }
/// For a site that only works without encryption. The button is a link to the same address, and the tab knows what it means.
pub fn plain(url: &str) -> String {
    said("This site isn’t secure", url, "It has no encrypted connection. Others on the network can see what you do there, and change it.", "Open anyway", "btn", "")
}
/// A device on your own network that vouches for itself. The button is a link to the same address, as above.
pub fn own_device(url: &str) -> String { said("Is this your device?", url, "It vouches for itself, as most routers and home servers do, so nobody else can confirm that it is the right one. Open it if it is yours.", "Open anyway", "btn", "") }
/// One of Tor's own sites, in a tab without Tor. The button is a link to the same address, and the tab knows what it means.
pub fn onion(url: &str) -> String { said("This site needs Tor", url, "It can only be reached through Tor. It opens in a private window.", "Open with Tor", "btn primary", "") }
/// A site that Focus keeps closed.
pub fn shut(url: &str, left: i64) -> String { said("Closed for now", url, &format!("Focus is on for {} more.", crate::kit::minutes(left)), "Try again", "btn", "") }
/// A page that stopped several times in a row.
pub fn stopped(url: &str) -> String { said("This page keeps stopping", url, "It stopped several times in a row. It may need more memory than this computer has free.", "Try again", "btn primary", HELP) }
/// The page here was the answer to a form, and is gone. The button is a link to the same address, which sends nothing.
#[cfg(target_os = "macos")]
pub fn sent(url: &str) -> String { said("This page came after a form", url, "Aphelion doesn’t send the form again by itself, because you could order something twice.", "Open without sending", "btn", "") }
/// An address of Aphelion's own that leads nowhere. Never for a picture that isn't there.
pub fn nowhere(name: &str) -> Option<String> { (name != "picture" && name != "font").then(|| said("There is no page here", &format!("aphelion://{name}"), "Aphelion has no page at this address.", "Try again", "btn", "")) }
/// `look`: Aphelion is finding out where the problem is, and says so here in a moment.
pub fn error(url: &str, reason: &str, look: bool) -> String { said("Can’t open this page", url, reason, "Try again", "btn primary", &format!("{HELP}{}", if look { "<p id=aphelion-why role=status>Finding out where the problem is…</p>" } else { "" })) }
/// The questions of the game for when there is no internet. trivia/ask.js says how they are written.
const ASKS: &str = concat!(include_str!("pages/trivia/nature.txt"), "\n", include_str!("pages/trivia/world.txt"), "\n", include_str!("pages/trivia/culture.txt"), "\n", include_str!("pages/trivia/life.txt"), "\n", include_str!("pages/trivia/trendy.txt"), "\n", include_str!("pages/trivia/everyday.txt"));
/// There is no internet: the page says so, opens by itself once it is back, and has a game to pass the time. `name`: what Aphelion asks it by for how the game goes. `game`: how it went so far (fall::look).
pub fn offline(url: &str, why: &str, name: &str, game: &Value) -> String { without_net(url, why, name, game, &hex(app::accent())) }
/// Without an address it is only the game, and the page says when it is there (fall::opened).
fn without_net(url: &str, why: &str, name: &str, game: &Value, accent: &str) -> String {
    let (page, csp, _) = marked(&include_str!("pages/offline.html").replace("/*ASK*/", include_str!("pages/trivia/ask.js")).replace("/*SKY*/", include_str!("pages/trivia/sky.js")));
    let text = |s: &str| Value::from(s).to_string().replace('<', "\\u003c");
    page.replace("%CSP%", &csp).replace("%TITLE%", if url.is_empty() { "Voidillion" } else { "You’re offline" }).replace("%ANY%", if url.is_empty() { "true" } else { "false" }).replace("%POST%", plat::POST_JS).replace("%PIXEL%", &base64::engine::general_purpose::STANDARD.encode(include_bytes!("pages/trivia/pixel.woff2"))).replace("%ASKS%", &text(ASKS)).replace("%ROWS%", &text(include_str!("pages/trivia/tables.txt"))).replace("%GAME%", &game.to_string().replace('<', "\\u003c")).replace("%FONT%", &own_font()).replace("%CSS%", CSS)
        .replace("%ACCENT%", accent).replace("%NAME%", name).replace("%WHY%", &esc(why)).replace("%HOST%", &esc(&crate::store::host_of(url))).replace("%URL%", &esc(url))
}
fn esc(s: &str) -> String { s.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;") }
/// Where something is broken, the page also has a way to say so.
const HELP: &str = "<!--help-->";
fn said(title: &str, url: &str, reason: &str, act: &str, look: &str, more: &str) -> String {
    // A .onion name is a row of 56 letters nobody reads.
    let help = if more.starts_with(HELP) && crate::chat::offered() { format!("<a class=\"btn quiet\" href=\"{SUPPORT}:\">Support</a>") } else { String::new() };
    let more = more.trim_start_matches(HELP);
    let host = crate::store::host_of(url);
    let host = if crate::net::is_onion(&host) && host.is_ascii() && host.len() > 34 { format!("{}…{}", &host[..12], &host[host.len() - 14..]) } else { host };
    // The page for when there is no internet may take the place of this one, and on Windows it needs a mark that already counts here (View::stand_in).
    let csp = if more.contains("id=aphelion-why") { marked("").1 } else { CSP.into() };
    format!(include_str!("pages/error.html"), CSP = csp, CSS = CSS, accent = hex(app::accent()), font = own_font(), host = esc(&host), reason = esc(reason), url = esc(url), title = title, act = act, look = look, more = more, help = help)
}

// ── scripts for websites ──

/// What both halves need. They talk through events in the page, under a name that is made up in every page: one that stays the same
/// would tell two sites that it's you. `under`: whether this site is on a list, without handing the list to anything a page could have changed.
const MEET: &str = "const D=document,EV=CustomEvent,RUN=Reflect.apply,T=EventTarget.prototype,ON=T.addEventListener,OFF=T.removeEventListener,SEND=T.dispatchEvent,\
on=(n,f,o)=>RUN(ON,D,[n,f,o]),off=(n,f)=>RUN(OFF,D,[n,f]),send=(n,d)=>RUN(SEND,D,[new EV(n,{detail:d,cancelable:true})]),\
name=()=>{let s='h';for(const n of crypto.getRandomValues(new Uint8Array(12)))s+=(n%36).toString(36);return s},\
meet=(k,n)=>{const hi=()=>!send('aphelion',k+n);if(!hi()){const f=()=>{off('aphelion?',f);hi()};on('aphelion?',f)}},\
under=l=>{let h=location.hostname.replace(/^www\\./,'');for(;;){if(l[h])return true;const i=h.indexOf('.');if(i<0)return false;h=h.slice(i+1)}};";
fn fill_in(js: &str) -> String { js.replace("%MEET%", MEET).replace("%POST%", plat::POST_JS) }
/// A list of sites, to look one up in.
pub fn sites(l: &[String]) -> String {
    format!("({{__proto__:null{}}})", l.iter().map(|s| format!(",{}:1", Value::from(s.as_str()))).collect::<String>()).replace('<', "\\u003c")
}
/// Offers to save a password you type. Part of own_js, and all there is on a page where you sign in.
pub fn login_js(private: bool) -> String { if private { String::new() } else { fill_in(&crate::vault::page_js()) } }
const LEFT_JS: &str = if cfg!(target_os = "macos") { concat!(include_str!("pages/hide.js"), "\n;{", include_str!("pages/left.js"), "\n;if(TOP){", include_str!("pages/place.js"), "}}") } else { include_str!("pages/hide.js") };
/// Runs in Aphelion's own isolated world where the system has one: websites can't see it.
pub fn own_js(private: bool) -> String {
    let perms: serde_json::Map<String, Value> = if private || !app::pref_on("notify") { Default::default() } else {
        app::with(|a| a.store.borrow().all_allowed()).unwrap_or_default().into_iter().filter(|p| p.1 == "notifications").map(|p| (p.0, p.2.into())).collect()
    };
    let login = login_js(private);
    fill_in(&format!("(()=>{{'use strict';%MEET%{}\n{}\n;{login}\n;{}\n;{}\n;{}\n}})()", include_str!("pages/own.js"), LEFT_JS, crate::kit::start(private), include_str!("pages/store.js"), include_str!("pages/whole.js"))).replace("%HIDE%", "'__aphelionlook'").replace("%PERMS%", &Value::from(perms).to_string().replace('<', "\\u003c")).replace("%WATCH%", if private { "false" } else { "true" })
}
/// Aphelion says hello to its own website, and to no other. Never in a private window or through Tor.
fn hello_js(tor: bool, private: bool) -> String {
    if tor || private { return String::new() }
    // Test builds say it to the test server instead.
    let home = if cfg!(feature = "drive") { std::env::var("APHELION_HOME").ok() } else { None };
    include_str!("pages/hello.js").replace("%HOME%", home.as_deref().unwrap_or("https://aphelionbrowser.com"))
}
pub fn page_js(tor: bool, private: bool) -> String { format!("{}\n;{}", scripts_js(tor, private), hello_js(tor, private)) }
fn scripts_js(tor: bool, private: bool) -> String {
    // copy.js before page.js: the other half stops listening when it has met page.js.
    format!("{}\n;if(!{}){{{}\n{}\n;{}\n}}", if tor { tor_js() } else { String::new() }, crate::net::door_js(), app::fixes_js(private), crate::kit::copy(private).unwrap_or_default(), fill_in(include_str!("pages/page.js")).replace("%NOTIFY%", if plat::NOTIFY_SHIM { "true" } else { "false" }))
}
/// What every page gets that comes through Tor, also where you sign in and whatever else is off for a site: nothing of its own
/// that could go around Tor, and as little as possible that tells this computer from another.
fn tor_js() -> String {
    format!("if(location.protocol==='aphelion:'){{{}}}else{{{}\n;{}}}", include_str!("pages/here.js").replace("%ZONE%", &plat::zone()), tor::GUARD_JS, include_str!("pages/cloak.js"))
}
/// Makes this computer harder to recognize, where the engine doesn't do that itself.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn prints_js(seed: &str, tor: bool) -> String {
    // Through Tor there is no way out of it.
    let not: Vec<String> = if tor { vec![] } else { app::with(|a| a.store.borrow().fixes()).unwrap_or_default().into_iter().filter(|f| f.1 > 0).map(|f| f.0).collect() };
    include_str!("pages/prints.js").replace("/*CLOAK*/", if tor { include_str!("pages/cloak.js") } else { "" }).replace("%NOT%", &sites(&not)).replace("%SEED%", seed)
}
pub fn agent_js() -> String { fill_in(include_str!("pages/agent.js")) }

// The extensions. What they do is decided in kit.rs.
/// `light`, `not`: sites where it is off. Part of own_js.
pub fn kit_js(look: &Value, light: &[String]) -> String { include_str!("pages/kit.js").replace("%KIT%", &look.to_string().replace('<', "\\u003c")).replace("%LIGHT%", &sites(light)) }
/// How it is going with passkeys, where Aphelion has a say in it. Windows takes care of them itself.
fn passkeys() -> Option<&'static str> {
    #[cfg(target_os = "macos")]
    return Some(plat::passkeys::state());
    #[cfg(not(target_os = "macos"))]
    None
}
pub fn copy_js(not: &[String]) -> String { fill_in(include_str!("pages/copy.js")).replace("%NOT%", &sites(not)) }
pub fn read_js() -> String { fill_in(include_str!("pages/read.js")).replace("%ARTICLE%", include_str!("pages/article.js")).replace("%VOLUME%", if crate::silent() { "0" } else { "1" }) }
/// `token`: only the panel itself knows it, so no page can have keys pressed.
pub fn write_js(token: &str) -> String { fill_in(include_str!("pages/write.js")).replace("%TOKEN%", &Value::from(token).to_string()).replace("%SHUT%", if cfg!(feature = "drive") { "open" } else { "closed" }).replace("%ACCENT%", &hex(app::accent())) }

/// Safe to put a tab to sleep: nothing playing, nothing typed.
/// Asks the page what it would say if you left now. True: you typed something there that it hasn't saved.
pub const LEAVE_JS: &str = "(()=>{try{if(navigator.userActivation&&!navigator.userActivation.hasBeenActive)return false;const e=document.createEvent('BeforeUnloadEvent');e.initEvent('beforeunload',false,true);dispatchEvent(e);return e.defaultPrevented||(typeof e.returnValue=='string'&&e.returnValue!='')}catch(_){return false}})()";
pub const ABOUT_JS: &str = r#"(()=>{const one=t=>t.replace(/\s+/g,' ').trim(),m=(...n)=>{for(const k of n){const c=document.querySelector(`meta[name="${k}"],meta[property="${k}"]`)?.content;if(c)return c}return''};
const head=one([...document.querySelectorAll('h1')].slice(0,2).map(e=>e.innerText).join(' ')).slice(0,160);let say=m('description','og:description');
if(say.length<60){for(const p of[...document.querySelectorAll('article p,main p,#content p')].slice(0,12)){const t=one(p.textContent);if(t.length>80){say+=' '+t.slice(0,400);break}}}
return head+'\n'+one([m('article:section'),say,m('keywords')].join(' ')).slice(0,640)})()"#;
/// Whether nothing would be lost if this page went to sleep. True, or where you are on it: place.js. left.js knows more, where pages really go: on Windows they rest in place.
pub const IDLE_JS: &str = "(()=>{if(typeof __left==='function'&&__left())return false;if([...document.querySelectorAll('video,audio')].some(m=>!m.paused&&!m.ended))return false;if(typeof __left==='function')return __place();if([...document.querySelectorAll('input,textarea')].some(i=>!['hidden','checkbox','radio','submit','button'].includes(i.type)&&i.value!==i.defaultValue))return false;return ![...document.querySelectorAll('[contenteditable=true],[contenteditable=\"\"]')].some(e=>e.innerText.trim())})()";
/// Puts back what a site kept in a tab that slept, before its own code looks for it. `kept`: its origin, and every name with what it says.
#[cfg(target_os = "macos")]
pub fn kept_js(kept: &Value) -> String { format!("(([o,l])=>{{try{{if(location.origin===o&&!sessionStorage.length)for(const[k,v]of l)sessionStorage.setItem(k,v)}}catch{{}}}})({kept})") }
/// Find marks every match alike, so the one you are at gets a line under it: it is the text that is selected. The marks themselves lie over any
/// background a page could give it.
#[cfg(target_os = "macos")]
pub fn now_js(on: bool) -> String { format!("(on=>{{const d=document;globalThis.__now?.();if(!on||!globalThis.Highlight)return;const s=getSelection();if(!s.rangeCount||s.isCollapsed)return;const c=new CSSStyleSheet();c.replaceSync('::highlight(aphelion-now){{color:#000;text-decoration:underline max(3px,.2em) #f2660a;text-decoration-skip-ink:none}}');\
globalThis.__now=()=>{{globalThis.__now=null;CSS.highlights.delete('aphelion-now');d.adoptedStyleSheets=[...d.adoptedStyleSheets].filter(q=>q!==c)}};d.adoptedStyleSheets=[...d.adoptedStyleSheets,c];CSS.highlights.set('aphelion-now',new Highlight(s.getRangeAt(0).cloneRange()))}})({on})") }
pub const ICON_JS: &str = "(()=>{const l=[...document.querySelectorAll('link[rel~=icon],link[rel=apple-touch-icon]')].filter(l=>!/svg/.test(l.type+l.href));const s=l=>parseInt(l.sizes?.value)||16;l.sort((a,b)=>Math.abs(s(a)-64)-Math.abs(s(b)-64));return l[0]?.href||location.origin+'/favicon.ico'})()";

/// What a search page found, for an AI agent.
pub const FOUND_JS: &str = include_str!("pages/found.js");
/// A page as text for an AI agent.
pub fn markdown_js(links: bool) -> String { format!("(()=>{{{}\n{}\nreturn markdown()}})()", include_str!("pages/article.js"), include_str!("pages/markdown.js").replace("%LINKS%", &links.to_string())) }
/// Is this page an article? Read by the reader itself as well, so both always agree.
pub const ARTICLE_JS: &str = concat!("(()=>{", include_str!("pages/article.js"), "\nreturn !!pick()})()");
pub fn reader_js() -> String {
    let look = serde_json::from_str::<Value>(&app::pref("reader")).unwrap_or(json!({}));
    fill_in(include_str!("pages/reader.js")).replace("%ARTICLE%", include_str!("pages/article.js")).replace("%LOOK%", &look.to_string().replace('<', "\\u003c")).replace("%ACCENT%", &hex(app::accent()))
}
/// Takes the video you are most likely watching out of the page, or puts it back. `want`: which of the two; without it, the other one.
pub fn pop_js(want: Option<bool>) -> String {
    let want = want.map_or("null".into(), |w| w.to_string());
    format!("(w=>{{const out=v=>v.webkitPresentationMode==='picture-in-picture'||document.pictureInPictureElement===v,all=[...document.querySelectorAll('video')],now=all.find(out),area=v=>{{const b=v.getBoundingClientRect();return b.width*b.height}};if(now){{if(w===true)return 1;if(now.webkitSetPresentationMode)now.webkitSetPresentationMode('inline');else document.exitPictureInPicture();return 0}}if(w===false)return 0;const v=all.filter(v=>v.readyState>0&&area(v)>0).sort((a,b)=>(a.paused-b.paused)||area(b)-area(a))[0];if(!v)return -1;v.removeAttribute('disablepictureinpicture');if(v.webkitSetPresentationMode)v.webkitSetPresentationMode('picture-in-picture');else v.requestPictureInPicture().catch(()=>{{}});return 1}})({want})")
}

/// Icons a page's HTML points at, best one for a favorite first.
pub fn icon_links(html: &str, base: &url::Url) -> Vec<String> {
    let low = html.to_ascii_lowercase();
    let mut out: Vec<(i64, String)> = low.match_indices("<link").filter_map(|(i, _)| {
        let end = i + low[i..].find('>')?;
        let attr = |name: &str| {
            let from = i + low[i..end].match_indices(name).map(|(at, _)| at).find(|at| low[..i + at].ends_with(|c: char| c.is_whitespace() || c == '"' || c == '\''))? + name.len();
            let v = html.get(from..end)?;
            Some(match v.chars().next()? { q @ ('"' | '\'') => v[1..].split(q).next()?, _ => v.split(|c: char| c.is_whitespace() || c == '>').next()? }.trim().replace("&amp;", "&"))
        };
        let (rel, href) = (attr("rel=")?.to_ascii_lowercase(), attr("href=")?);
        let touch = rel.contains("apple-touch-icon");
        if !touch && !rel.split_whitespace().any(|r| r == "icon") || href.to_ascii_lowercase().contains(".svg") || href.starts_with("data:") { return None }
        let size = attr("sizes=").and_then(|s| s.split(['x', 'X']).next()?.parse::<i64>().ok()).unwrap_or(if touch { 180 } else { 24 });
        Some(((size - 128).abs() + if size < 64 { 200 } else { 0 }, base.join(&href).ok().filter(|u| u.scheme() == "https" || u.scheme() == "http")?.to_string()))
    }).collect();
    out.sort_by_key(|o| o.0);
    out.into_iter().map(|o| o.1).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn portraits_are_bundled_and_only_resolve_by_name() {
        assert_eq!(super::PORTRAITS.len(), 29);
        for (name, data) in super::PORTRAITS {
            assert_eq!(super::portrait(&format!("portrait-{name}")), Some(*data));
            assert!(data.starts_with(b"RIFF") && &data[8..12] == b"WEBP", "{name}");
        }
        for bad in ["shiba", "portrait-", "portrait-../shiba", "portrait-unknown", "portrait-shiba.webp"] {
            assert!(super::portrait(bad).is_none());
        }
    }

    #[test]
    fn the_offline_page_is_whole_and_safe() {
        let p = super::without_net("https://a.com/?q=\"><script>x()</script>", "No <b>internet</b>.", "abc", &serde_json::json!({"best": 12, "log": "5x</script>"}), "#5e6ad2");
        for left in ["%CSP%", "%FONT%", "%CSS%", "%ACCENT%", "%NAME%", "%WHY%", "%HOST%", "%URL%", "%PIXEL%", "%ASKS%", "%ROWS%", "%GAME%", "%TITLE%", "%ANY%", "%POST%", "/*ASK*/", "/*SKY*/"] { assert!(!p.contains(left), "{left}") }
        assert!(p.contains("\"best\":12") && p.contains("window['abc']") && p.contains("<b>a.com</b>") && p.contains("No &lt;b>internet"));
        assert!(!p.contains("<script>x()") && !p.contains("\"><script>") && p.contains("5x\\u003c/script>"));
        // The questions came along, and nothing in them can end the script.
        assert!(p.contains("Name a planet in our solar system") && p.contains("Liechtenstein") && p.matches("</script>").count() == 3);
    }
    /// Every script of a page carries its mark, and the mark is another one every time. An error page has no scripts at all.
    #[test]
    fn only_our_own_scripts_run() {
        let store = crate::store::Store::open(std::path::Path::new(":memory:")).unwrap();
        store.pretend();
        let made = |name: &str| if name == "offline" { super::without_net("https://a.com/", "why", "abc", &serde_json::json!({}), "#5e6ad2") } else { super::render(name, &store, false, false, false, 0, serde_json::Value::Null).unwrap() };
        let mark = |p: &str| p.split_once("script-src 'nonce-").unwrap().1.split_once('\'').unwrap().0.to_string();
        for name in ["history", "bookmarks", "downloads", "tour", "newyear", "wrapped", "cards", "profile", "handle", "dev", "offline", "voidillion"] {
            let (p, again) = (made(name), made(name)); let m = mark(&p);
            assert!(m.len() == 24 && m != mark(&again), "{name}");
            let json = p.matches("<script type=application/json").count();
            assert_eq!(p.matches("<script").count(), p.matches(&format!("<script nonce=\"{m}\">")).count() + json, "{name}");
            assert!(p.matches("<script nonce").count() > 0 && !p.contains("script-src 'unsafe-inline'"), "{name}");
        }
        assert!(!super::CSP.contains("script-src") && super::CSP.starts_with("default-src 'none'") && !include_str!("pages/error.html").contains("<script"));
    }
    #[test]
    fn the_walkthrough_is_whole() {
        let store = crate::store::Store::open(std::path::Path::new(":memory:")).unwrap();
        let p = super::render("tour", &store, false, false, false, 0, serde_json::Value::Null).unwrap();
        assert!(!p.contains("{{") && !["GALAXY", "FILM", "FILMCSS", "NAMES", "WORDS"].iter().any(|n| p.contains(&format!("/*{n}*/"))));
        assert!(p.contains(&crate::update::words(super::VERSION)));
        // Every step it names is there.
        for id in ["hello", "talk", "out", "card", "edges", "again", "channel", "done"] { assert_eq!(p.matches(&format!("<section id={id}")).count(), 1, "{id}") }
        if let Ok(to) = std::env::var("TOUR_FILE") { std::fs::write(to, p).unwrap() }
        assert!(super::render("tour", &store, true, false, false, 0, serde_json::Value::Null).is_none());
    }
    /// Every page that shows what you did, with something on it. PAGES_DIR: written there, to look at.
    #[test]
    fn the_lists_are_whole() {
        let store = crate::store::Store::open(std::path::Path::new(":memory:")).unwrap();
        store.pretend();
        for name in ["history", "bookmarks", "downloads"] {
            let p = super::render(name, &store, false, false, false, 0, serde_json::Value::Null).unwrap();
            assert!(!p.contains("{{") && !p.contains("/*ROWS*/"), "{name}");
            if let Ok(to) = std::env::var("PAGES_DIR") { std::fs::write(format!("{to}/{name}.html"), p).unwrap() }
            assert!(super::render(name, &store, true, false, false, 0, serde_json::Value::Null).is_none(), "{name}");
        }
    }
    /// Wrapped, the album and the profile share their parts. Each has all of them, and private windows have none of these pages.
    #[test]
    fn wrapped_and_its_cards_are_whole() {
        let store = crate::store::Store::open(std::path::Path::new(":memory:")).unwrap();
        for (name, has) in [("wrapped", &["const TIERS=", "const PACK=", "const NUMBERS=", "const CINEMA=", "function printer("][..]), ("cards", &["const TIERS=", "const PACK=", "const CINEMA=", "const ALBUM=", "function printer("]), ("newyear", &["const TIERS=", "const PACK=", "const NUMBERS=", "const CINEMA=", "const fire=", "function printer("]), ("profile", &["const TIERS=", "function shelf("])] {
            let p = super::render(name, &store, false, false, false, 0, serde_json::Value::Null).unwrap();
            assert!(!p.contains("{{"), "{name}");
            for tag in ["GALAXY", "HOLE", "FILM", "NAMES", "WORDS", "HANDLE", "FACES", "PICKS", "PICKSCSS", "CARDS", "CARDSCSS", "FIRE", "CLOCK", "SHOWLIBS", "CINEMA", "NUMBERS", "PRINT", "PACK", "ALBUM"] { assert!(!p.contains(&format!("/*{tag}*/")), "{name} {tag}") }
            for h in has { assert_eq!(p.matches(h).count(), 1, "{name} {h}") }
            assert!(super::render(name, &store, true, false, false, 0, serde_json::Value::Null).is_none(), "{name}");
        }
    }
    /// Settings with made-up values: what the app knows needs the app.
    #[test]
    fn the_settings_are_whole() {
        let store = crate::store::Store::open(std::path::Path::new(":memory:")).unwrap();
        let prefs: serde_json::Map<_, _> = super::PREFS.iter().map(|p| (p.0.to_string(), store.pref(p.0).into())).collect();
        let d = serde_json::json!({"you": {"me": null}, "year": null, "counted": false, "cards": [], "type": null, "picture": false, "more": true, "except": [[], []], "exts": [], "extable": null, "extprivate": false, "prefs": prefs, "engines": super::ENGINES.iter().map(|e| e.0).collect::<Vec<_>>(),
            "extras": crate::ui::tools::EXTRAS.iter().map(|e| serde_json::json!([e.key, e.name, crate::icons::svg(e.icon, 18)])).collect::<Vec<_>>(), "accents": crate::ui::ACCENTS.iter().map(|a| serde_json::json!([a.0, super::hex(a.1)])).collect::<Vec<_>>(), "profiles": store.profiles().iter().map(|p| super::profile_json(&store, p)).collect::<Vec<_>>(), "fixes": [], "logins": [], "allowed": [["example.org", "camera", true]], "open": [],
            "menus": crate::app::MENUS, "keys": crate::keys::json(), "browsers": [], "version": super::VERSION, "home": "", "mac": false, "locks": true, "vault": "the vault", "passkeys": null, "default": false, "update": {"is": "fresh", "at": 0, "beta": false}, "agents": "aphelion"});
        let p = super::shell("Settings", include_str!("pages/settings.html"), &d, "#0a84ff");
        assert!(!p.contains("{{") && !p.contains("/*ROWS*/"));
        if let Ok(to) = std::env::var("PAGES_DIR") { std::fs::write(format!("{to}/settings.html"), p).unwrap() }
    }
    #[test]
    fn says_hello_to_its_own_website_only() {
        assert!(super::hello_js(false, false).contains("location.origin==='https://aphelionbrowser.com'"));
        for (tor, private) in [(true, false), (false, true), (true, true)] { assert_eq!(super::hello_js(tor, private), "") }
    }
    #[test]
    fn finds_the_sharpest_icon() {
        let u = url::Url::parse("https://a.com/").unwrap();
        let html = r#"<LINK REL="shortcut icon" href="/f.ico"><link rel=icon href=/s.svg><link rel='icon' sizes="32x32" href='x32.png'><link rel="icon" href="/x144.png?a=1&amp;b=2" sizes="144x144"><link rel=stylesheet href=/icon.css><link href="https://b.com/t.png" rel="apple-touch-icon"/>"#;
        assert_eq!(super::icon_links(html, &u), ["https://a.com/x144.png?a=1&b=2", "https://b.com/t.png", "https://a.com/x32.png", "https://a.com/f.ico"]);
        assert!(super::icon_links("<link rel=icon", &u).is_empty() && super::icon_links("å<link rel=icon href=>", &u).len() <= 1);
    }
}
