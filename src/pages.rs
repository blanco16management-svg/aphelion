//! Hush's own pages, served from hush:// and never from the network, and the scripts it adds to websites.
use crate::store::{ENGINES, PREFS, Store};
use crate::{app, plat, tor, ui};
use base64::Engine;
use serde_json::{Value, json};
use std::sync::OnceLock;

const CSS: &str = include_str!("pages/style.css");
pub const CSP: &str = "default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; img-src data:";
/// Shown in Settings and on the release page.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const HOMEPAGE: &str = "https://github.com/blanco16management-svg/hush";

pub fn today() -> i64 { crate::store::now() / 86400 }

pub fn data_url(d: &[u8]) -> String {
    let kind = match d { [0x89, b'P', ..] => "png", [0xff, 0xd8, ..] => "jpeg", [b'G', b'I', b'F', ..] => "gif", [b'R', b'I', b'F', b'F', ..] => "webp", [0, 0, 1, 0, ..] => "x-icon", _ => "png" };
    format!("data:image/{kind};base64,{}", base64::engine::general_purpose::STANDARD.encode(d))
}

pub fn render(name: &str, store: &Store, private: bool, with_tor: bool, playing: Value) -> Option<String> {
    let icon = |url: &str| store.icon(&crate::store::host_of(url)).map(|d| data_url(&d));
    let rows = |kind: &str, rows: Vec<crate::store::Page>| {
        let mut icons = serde_json::Map::new();
        for r in &rows {
            let h = crate::store::host_of(&r.url);
            if icons.len() < 150 && !icons.contains_key(&h) { if let Some(i) = store.icon(&h) { icons.insert(h, data_url(&i).into()); } }
        }
        json!({"kind": kind, "rows": rows, "icons": icons})
    };
    let (title, body, data) = match name {
        "newtab" if private => ("Private", include_str!("pages/private.html"), json!({"tor": with_tor, "state": tor::state(), "engine": if with_tor { "DuckDuckGo".into() } else { store.pref("engine") }})),
        "newtab" => ("New tab", include_str!("pages/home.html"), json!({
            "favs": store.favorites().iter().map(|(u, t)| json!({"url": u, "title": t, "icon": icon(u)})).collect::<Vec<_>>(), "mine": store.get("favs").is_some(),
            "blocked": store.blocked(today()), "engine": store.pref("engine"), "playing": playing,
            "prefs": {"h24": store.pref("clock") != "12", "motion": store.on("home_motion"), "count": store.on("home_count"), "music": store.on("home_music"), "favs": store.on("home_favs")},
        })),
        // Private windows see none of what normal ones keep.
        _ if private => return None,
        "history" => ("History", include_str!("pages/list.html"), rows("history", store.history("", 1500).ok()?)),
        "bookmarks" => ("Bookmarks", include_str!("pages/list.html"), rows("bookmarks", store.bookmarks().ok()?)),
        "downloads" => ("Downloads", include_str!("pages/list.html"), rows("downloads", store.downloads().ok()?)),
        "settings" => ("Settings", include_str!("pages/settings.html"), json!({
            "prefs": PREFS.iter().map(|p| (p.0.to_string(), Value::from(store.pref(p.0)))).collect::<serde_json::Map<_, _>>(),
            "engines": ENGINES.iter().map(|e| e.0).collect::<Vec<_>>(), "accents": ui::ACCENTS.iter().map(|a| json!([a.0, hex(a.1)])).collect::<Vec<_>>(),
            "logins": store.all_accounts().ok()?, "allowed": store.all_allowed().ok()?, "open": store.open_sites().ok()?, "menus": app::MENUS,
            "version": VERSION, "home": HOMEPAGE, "mac": cfg!(target_os = "macos"), "vault": plat::VAULT, "default": plat::is_default(), "show": plat::SHOW_FILE,
        })),
        "dev" => ("Developer Tools", include_str!("pages/dev.html"), json!({"right": app::is_right(store), "mac": cfg!(target_os = "macos")})),
        _ => return None,
    };
    Some(shell(title, body, &data, &hex(ui::accent(&store.pref("accent")))))
}

fn hex(c: ui::Rgb) -> String {
    let b = |v: f64| (v * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", b(c.0), b(c.1), b(c.2))
}

/// Data is JSON in a non-script element with `<` escaped, so a page title can't become code here.
fn shell(title: &str, body: &str, data: &Value, accent: &str) -> String {
    let data = data.to_string().replace('<', "\\u003c");
    format!("<!doctype html><html lang=en><meta charset=utf-8><meta http-equiv=Content-Security-Policy content=\"{CSP}\"><title>{title}</title><style>{CSS}:root{{--ac:{accent}}}</style><script type=application/json id=data>{data}</script><script>const D=JSON.parse(document.getElementById('data').textContent),send=(a,v='')=>({})('hush',a,String(v));</script>{body}</html>", plat::POST_JS)
}

pub fn error(url: &str, reason: &str) -> String {
    let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;");
    format!("<!doctype html><html lang=en><meta charset=utf-8><meta http-equiv=Content-Security-Policy content=\"{CSP}\"><title>Can't open the page</title><style>{CSS}</style><main class=mid><h1>This page didn't show up</h1><p>{}</p><p class=dim>{}</p><p style=\"margin-top:14px\"><a class=\"btn primary\" href=\"{}\">Try again</a></p></main></html>", esc(reason), esc(&crate::store::host_of(url)), esc(url))
}

// ── scripts for websites ──

/// The two halves talk through page events. The name is new every launch, so sites can't look for it.
fn fill_in(js: &str) -> String {
    static KEY: OnceLock<String> = OnceLock::new();
    js.replace("%KEY%", KEY.get_or_init(|| format!("h{}", &tor::token()[..12]))).replace("%POST%", plat::POST_JS)
}
/// Runs in Hush's own isolated world where the system has one: websites can't see it.
pub fn own_js(private: bool) -> String {
    let perms: serde_json::Map<String, Value> = if private || !app::pref_on("notify") { Default::default() } else {
        app::with(|a| a.store.borrow().all_allowed()).unwrap_or_default().into_iter().filter(|p| p.1 == "notifications").map(|p| (p.0, p.2.into())).collect()
    };
    let login = if private { String::new() } else { crate::vault::CATCH_JS.into() };
    fill_in(&format!("{};\n{login}", include_str!("pages/own.js"))).replace("%PERMS%", &Value::from(perms).to_string().replace('<', "\\u003c")).replace("%WATCH%", if private { "false" } else { "true" })
}
pub fn page_js(tor: bool) -> String {
    format!("{}\n{}\n{}", if tor { tor::GUARD_JS } else { "" }, include_str!("pages/youtube.js"), fill_in(include_str!("pages/page.js")).replace("%NOTIFY%", if plat::NOTIFY_SHIM { "true" } else { "false" }))
}
pub fn agent_js() -> String { fill_in(include_str!("pages/agent.js")) }

/// Safe to put a tab to sleep: nothing playing, nothing typed.
pub const IDLE_JS: &str = "(()=>{if([...document.querySelectorAll('video,audio')].some(m=>!m.paused&&!m.ended))return false;if([...document.querySelectorAll('input,textarea')].some(i=>!['hidden','checkbox','radio','submit','button'].includes(i.type)&&i.value!==i.defaultValue))return false;return ![...document.querySelectorAll('[contenteditable=true],[contenteditable=\"\"]')].some(e=>e.innerText.trim())})()";
pub const ICON_JS: &str = "(()=>{const l=[...document.querySelectorAll('link[rel~=icon],link[rel=apple-touch-icon]')].filter(l=>!/svg/.test(l.type+l.href));const s=l=>parseInt(l.sizes?.value)||16;l.sort((a,b)=>Math.abs(s(a)-64)-Math.abs(s(b)-64));return l[0]?.href||location.origin+'/favicon.ico'})()";
