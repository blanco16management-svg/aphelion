//! Extensions from the Chrome Web Store or from a folder, next to Aphelion's own: getting one, checking who made it, what it may
//! do, and keeping it new. The engines run them, and that half is in `plat::ext`.
use crate::app::{self, with};
use crate::store::{data_dir, now};
use crate::win::{Ask, Float, Win};
use crate::{pages, plat};
use base64::Engine;
use ring::{digest, signature};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Component, Path, PathBuf};
use std::rc::Rc;

/// The store's own page, and where it hands out extensions. The version is the Chrome that Aphelion's engines can stand in for.
pub const STORE: &str = "https://chromewebstore.google.com/";
pub const STORE_HOST: &str = "chromewebstore.google.com";
const GET: &str = "https://clients2.google.com/service/update2/crx?prodversion=143.0.0.0&acceptformat=crx3";
/// No extension is bigger than this, packed or not.
const MOST: usize = 400 << 20;

/// What about a tab is different.
#[derive(Clone, Copy)]
pub enum What { Title, Url, Loading, Sound, Muted, Pinned }

#[derive(Clone)]
pub struct Ext {
    pub id: String,
    pub name: String,
    pub about: String,
    pub version: String,
    pub icon: Option<Rc<Vec<u8>>>,
    pub face: Option<plat::Icon>,
    /// Its small window, its settings, and whether its button does something without a window.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    pub popup: Option<String>,
    pub options: Option<String>,
    pub button: bool,
    /// What it may do, in plain words.
    pub can: Vec<String>,
    pub dir: PathBuf,
    pub on: bool,
    pub private: bool,
    /// From the store, so it gets new versions from there.
    pub web: bool,
    /// What the addresses of its pages begin with.
    pub scheme: &'static str,
}

thread_local! {
    static ALL: RefCell<Vec<Ext>> = RefCell::default();
    /// On their way from the store right now.
    static BUSY: RefCell<HashSet<String>> = RefCell::default();
}
pub fn all() -> Vec<Ext> { ALL.with(|a| a.borrow().clone()) }
pub fn get(id: &str) -> Option<Ext> { ALL.with(|a| a.borrow().iter().find(|e| e.id == id).cloned()) }
/// Those that work in this kind of window.
pub fn here(private: bool) -> Vec<Ext> { ALL.with(|a| a.borrow().iter().filter(|e| e.on && (!private || e.private)).cloned().collect()) }
/// A page of an extension, like its settings.
pub fn is_page(url: &str) -> bool { rest(url).is_some() }
fn rest(url: &str) -> Option<&str> { plat::ext::SCHEMES.iter().find_map(|s| url.strip_prefix(s)?.strip_prefix("://")) }
/// Whose page this is.
/// A page of an extension at the address it has today. A tab may have been saved when that began with something else.
pub fn today(url: String) -> String { match (owner(&url), rest(&url)) { (Some(e), Some(r)) if !url.starts_with(e.scheme) => format!("{}://{r}", e.scheme), _ => url } }
pub fn owner(url: &str) -> Option<Ext> { get(rest(url)?.split(['/', '?', '#']).next()?) }

// ── the package ──

/// The store names an extension after its maker's key: the first half of the key's hash, in letters from a to p.
fn id_of(key: &[u8]) -> String { digest::digest(&digest::SHA256, key).as_ref()[..16].iter().flat_map(|b| [b >> 4, b & 15]).map(|n| (b'a' + n) as char).collect() }
fn is_id(s: &str) -> bool { s.len() == 32 && s.bytes().all(|b| (b'a'..=b'p').contains(&b)) }
/// The id in a link to the store, or typed by itself.
pub fn id_in(text: &str) -> Option<String> {
    let t = text.trim();
    if is_id(t) { return Some(t.into()) }
    let u = url::Url::parse(t).ok().filter(|u| u.scheme() == "https")?;
    if u.host_str() != Some(STORE_HOST) && !(u.host_str() == Some("chrome.google.com") && u.path().starts_with("/webstore")) { return None }
    u.path_segments()?.rev().find(|s| is_id(s)).map(String::from)
}

/// The parts of a protobuf message that hold bytes, with their numbers.
fn parts(mut b: &[u8]) -> Option<Vec<(u64, &[u8])>> {
    fn number(b: &mut &[u8]) -> Option<u64> {
        let mut n = 0_u64;
        for i in 0..10 { let (x, rest) = b.split_first()?; *b = rest; n |= ((x & 127) as u64).checked_shl(7 * i)?; if x & 128 == 0 { return Some(n) } }
        None
    }
    let mut all = vec![];
    while !b.is_empty() {
        let k = number(&mut b)?;
        match k & 7 { 0 => { number(&mut b)?; } 2 => { let n = usize::try_from(number(&mut b)?).ok()?; all.push((k >> 3, b.get(..n)?)); b = &b[n..] } _ => return None }
    }
    Some(all)
}
/// One piece of DER: what kind it is, what is in it, and what comes after.
fn der(b: &[u8]) -> Option<(u8, &[u8], &[u8])> {
    let (kind, n) = (*b.first()?, *b.get(1)? as usize);
    let (at, len) = if n < 128 { (2, n) } else { let k = n & 127; if k == 0 || k > 4 { return None } (2 + k, b.get(2..2 + k)?.iter().fold(0, |a, x| a << 8 | *x as usize)) };
    let end = at.checked_add(len)?;
    Some((kind, b.get(at..end)?, &b[end..]))
}
/// The bare RSA key inside the wrapping it comes in.
fn bare_key(b: &[u8]) -> Option<&[u8]> {
    let (0x30, inner, _) = der(b)? else { return None };
    let (_, _, rest) = der(inner)?;
    let (3, bits, _) = der(rest)? else { return None };
    bits.strip_prefix(&[0])
}
/// Opens a package from the store. Only when it is signed with the very key its name comes from, and nothing in it was changed since.
fn open<'a>(data: &'a [u8], want: &str) -> Option<(Vec<u8>, &'a [u8])> {
    let int = |at: usize| Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?));
    if data.get(..4)? != b"Cr24" || int(4)? != 3 { return None }
    let end = 12_usize.checked_add(int(8)? as usize)?;
    let (head, zip) = (parts(data.get(12..end)?)?, &data[end..]);
    let signed = head.iter().find(|p| p.0 == 10000)?.1;
    let name = parts(signed)?.into_iter().find(|p| p.0 == 1)?.1;
    let mut text = b"CRX3 SignedData\0".to_vec();
    text.extend((signed.len() as u32).to_le_bytes());
    text.extend(signed);
    text.extend(zip);
    head.iter().filter(|p| p.0 == 2).find_map(|p| {
        let proof = parts(p.1)?;
        let (key, sign) = (proof.iter().find(|q| q.0 == 1)?.1, proof.iter().find(|q| q.0 == 2)?.1);
        if id_of(key) != want || digest::digest(&digest::SHA256, key).as_ref().get(..16)? != name { return None }
        // Some makers have had their key since the days when it was this short.
        signature::UnparsedPublicKey::new(&signature::RSA_PKCS1_1024_8192_SHA256_FOR_LEGACY_USE_ONLY, bare_key(key)?).verify(&text, sign).ok()?;
        Some((key.to_vec(), zip))
    })
}

type Files = Vec<(PathBuf, Vec<u8>)>;
/// Where a file in a package goes. None: outside of its folder, or a name no system should have to deal with.
fn place(name: &str) -> Option<PathBuf> {
    if name.is_empty() || name.contains(['\\', ':', '\0']) { return None }
    let p = PathBuf::from(name);
    p.components().all(|c| matches!(c, Component::Normal(_))).then_some(p)
}
pub fn unzip(z: &[u8]) -> Option<Files> {
    let two = |at: usize| Some(u16::from_le_bytes(z.get(at..at.checked_add(2)?)?.try_into().ok()?) as usize);
    let four = |at: usize| Some(u32::from_le_bytes(z.get(at..at.checked_add(4)?)?.try_into().ok()?) as usize);
    // The list of files is at the end, and what says where it begins comes after it.
    let end = (z.len().saturating_sub(66_000)..=z.len().checked_sub(22)?).rev().find(|i| z[*i..].starts_with(b"PK\x05\x06"))?;
    let (n, mut at, mut sum, mut out) = (two(end + 10)?, four(end + 16)?, 0_usize, vec![]);
    for _ in 0..n {
        if !z.get(at..)?.starts_with(b"PK\x01\x02") { return None }
        let (how, small, big, name) = (two(at + 10)?, four(at + 20)?, four(at + 24)?, two(at + 28)?);
        let (head, next) = (four(at + 42)?, at + 46 + name + two(at + 30)? + two(at + 32)?);
        let name = std::str::from_utf8(z.get(at + 46..at + 46 + name)?).ok()?;
        at = next;
        if name.ends_with('/') { continue }
        sum = sum.checked_add(big)?;
        if sum > MOST || !z.get(head..)?.starts_with(b"PK\x03\x04") { return None }
        let from = head + 30 + two(head + 26)? + two(head + 28)?;
        let raw = z.get(from..from.checked_add(small)?)?;
        let body = match how { 0 => raw.to_vec(), 8 => miniz_oxide::inflate::decompress_to_vec_with_limit(raw, big).ok()?, _ => return None };
        if body.len() != big { return None }
        out.push((place(name)?, body));
    }
    Some(out)
}
/// The same from a folder on this computer. Links are left out, because they may lead anywhere.
fn gather(dir: &Path) -> Option<Files> {
    fn walk(base: &Path, dir: &Path, out: &mut Files, sum: &mut usize) -> Option<()> {
        for e in std::fs::read_dir(dir).ok()?.flatten() {
            let (kind, path) = (e.file_type().ok()?, e.path());
            if e.file_name().to_string_lossy().starts_with('.') { continue }
            if kind.is_dir() { walk(base, &path, out, sum)? } else if kind.is_file() {
                *sum += e.metadata().ok()?.len() as usize;
                if *sum > MOST || out.len() > 20_000 { return None }
                out.push((path.strip_prefix(base).ok()?.into(), std::fs::read(&path).ok()?));
            }
        }
        Some(())
    }
    let (mut out, mut sum) = (vec![], 0);
    walk(dir, dir, &mut out, &mut sum)?;
    Some(out)
}

/// A manifest may have comments in it, which JSON doesn't know.
pub fn read_json(b: &[u8]) -> Option<Value> {
    let t = String::from_utf8_lossy(b);
    let t = t.trim_start_matches('\u{feff}');
    if let Ok(v) = serde_json::from_str(t) { return Some(v) }
    let (mut out, mut c, mut quoted) = (String::new(), t.chars().peekable(), false);
    while let Some(x) = c.next() {
        match (x, quoted) {
            ('\\', true) => { out.push(x); out.extend(c.next()); continue }
            ('"', _) => quoted = !quoted,
            ('/', false) if c.peek() == Some(&'/') => { while c.peek().is_some_and(|n| *n != '\n') { c.next(); } continue }
            ('/', false) if c.peek() == Some(&'*') => { let mut last = ' '; c.next(); for n in c.by_ref() { if last == '*' && n == '/' { break } last = n } continue }
            _ => {}
        }
        out.push(x);
    }
    serde_json::from_str(&out).ok()
}

/// Puts the files where the engine will read them, with the maker's key inside, so it has the same name everywhere.
fn unpack(files: Files, key: Vec<u8>, dir: &Path) -> Result<(), &'static str> {
    const ODD: &str = "Aphelion can’t read this extension.";
    let mut m = files.iter().find(|f| f.0 == Path::new("manifest.json")).and_then(|f| read_json(&f.1)).filter(Value::is_object).ok_or("There is no extension in it.")?;
    if m["theme"].is_object() { return Err("This is a theme. Aphelion has a look of its own.") }
    if m["app"].is_object() { return Err("This is an app for Chrome, not an extension.") }
    m["key"] = base64::engine::general_purpose::STANDARD.encode(key).into();
    if let Some(m) = m.as_object_mut() { m.remove("update_url"); }
    std::fs::remove_dir_all(dir).ok();
    for (name, body) in files {
        // Chrome's own notes about the package. Engines refuse a folder that has them.
        if name.starts_with("_metadata") { continue }
        let to = dir.join(&name);
        std::fs::create_dir_all(to.parent().unwrap_or(dir)).map_err(|_| "Aphelion couldn’t save it.")?;
        std::fs::write(&to, if name == Path::new("manifest.json") { serde_json::to_vec_pretty(&m).map_err(|_| ODD)? } else { body }).map_err(|_| "Aphelion couldn’t save it.")?;
    }
    Ok(())
}

// ── what it says about itself ──

/// `__MSG_name__` stands for a text in the extension's own list, in the language it was made in, or English where it has that.
fn say(v: &Value, words: &Value) -> String {
    let t = v.as_str().unwrap_or_default();
    let found = t.strip_prefix("__MSG_").and_then(|t| t.strip_suffix("__")).map(|k| words.as_object().and_then(|w| w.iter().find(|w| w.0.eq_ignore_ascii_case(k))).and_then(|w| w.1["message"].as_str()).unwrap_or_default());
    found.unwrap_or(t).split_whitespace().collect::<Vec<_>>().join(" ")
}
fn words(m: &Value, dir: &Path) -> Value {
    let own = m["default_locale"].as_str().unwrap_or("en");
    ["en", "en_US", own].into_iter().filter(|l| place(l).is_some()).find_map(|l| std::fs::read(dir.join("_locales").join(l).join("messages.json")).ok().and_then(|b| read_json(&b))).unwrap_or_default()
}
fn texts(v: &Value) -> impl Iterator<Item = &str> { v.as_array().into_iter().flatten().filter_map(Value::as_str) }
/// Its rights, in words that anyone understands. The widest one first.
pub fn rights(m: &Value) -> Vec<String> {
    let asked: Vec<&str> = texts(&m["permissions"]).collect();
    let mut sites: Vec<String> = vec![];
    let mut every = false;
    for p in asked.iter().copied().chain(texts(&m["host_permissions"])).chain(m["content_scripts"].as_array().into_iter().flatten().flat_map(|c| texts(&c["matches"]))) {
        if p == "<all_urls>" { every = true; continue }
        let Some((_, rest)) = p.split_once("://") else { continue };
        let host = rest.split('/').next().unwrap_or_default().trim_start_matches("*.");
        if host == "*" { every = true } else if !host.is_empty() && !sites.iter().any(|s| s == host) { sites.push(host.into()) }
    }
    let mut all = vec![];
    if every { all.push("Read and change everything on all sites".to_string()) } else {
        match &sites[..] { [] => {} [a] => all.push(format!("Read and change {a}")), [a, b] if a.len() + b.len() < 26 => all.push(format!("Read and change {a} and {b}")), s => all.push(format!("Read and change {} sites", s.len())) }
    }
    for (keys, text) in [
        (&["history"][..], "See and change your history"), (&["bookmarks"], "See and change your bookmarks"), (&["tabs", "webNavigation", "topSites", "sessions"], "See which pages you have open"),
        (&["cookies"], "Use the logins of those sites"), (&["downloads"], "Manage your downloads"), (&["clipboardRead"], "Read what you copy"), (&["nativeMessaging"], "Talk to other apps on this computer"), (&["geolocation"], "Know where you are"),
        (&["proxy", "vpnProvider"], "Change your internet connection"), (&["privacy", "contentSettings"], "Change privacy settings"), (&["management"], "Manage your extensions"), (&["debugger"], "Take control of pages"), (&["desktopCapture", "tabCapture", "pageCapture"], "Record what is on a page"), (&["notifications"], "Show notifications"),
    ] { if asked.iter().any(|a| keys.contains(a)) { all.push(text.into()) } }
    all
}
fn file(v: &Value) -> Option<String> { v.as_str().map(|s| s.trim_start_matches('/').to_string()).filter(|s| !s.is_empty()) }
impl Ext {
    /// Everything there is to know about it, from its folder.
    fn read(dir: &Path) -> Option<Ext> {
        let m = read_json(&std::fs::read(dir.join("manifest.json")).ok()?)?;
        let words = words(&m, dir);
        let id = id_of(&base64::engine::general_purpose::STANDARD.decode(m["key"].as_str()?).ok()?);
        // Sharp at the size it is shown in, and no bigger than that needs.
        let mut icons: Vec<(u32, String)> = m["icons"].as_object().into_iter().flatten().filter_map(|(k, v)| Some((k.parse().ok()?, file(v)?))).collect();
        icons.sort_by_key(|i| (i.0 < 48, i.0.abs_diff(64)));
        let icon = icons.into_iter().filter(|i| place(&i.1).is_some()).find_map(|i| std::fs::read(dir.join(i.1)).ok().filter(|d| d.len() < 400_000 && plat::Icon::new(d).is_some()));
        let act = [&m["action"], &m["browser_action"], &m["page_action"]].into_iter().find(|a| a.is_object());
        let name = say(&m["name"], &words);
        Some(Ext {
            id, name: if name.is_empty() { "Extension".into() } else { name.chars().take(60).collect() }, about: say(&m["description"], &words).chars().take(200).collect(),
            version: m["version"].as_str().unwrap_or("0").chars().filter(|c| c.is_ascii_digit() || *c == '.').take(40).collect(),
            face: icon.as_ref().and_then(|d| plat::Icon::new(d)), icon: icon.map(Rc::new),
            popup: act.and_then(|a| file(&a["default_popup"])), options: file(&m["options_ui"]["page"]).or_else(|| file(&m["options_page"])), button: act.is_some(),
            can: rights(&m), dir: dir.into(), on: true, private: false, web: false, scheme: plat::ext::scheme(dir),
        })
    }
    pub fn page(&self, file: &str) -> String { format!("{}://{}/{file}", self.scheme, self.id) }
}

// ── the ones you have ──

fn home() -> PathBuf { data_dir().join("extensions") }
/// Starts the ones from last time. Folders that belong to none of them are what was left of a version before.
pub fn start() {
    let (saved, home) = (with(|a| a.store.borrow().extensions()), home());
    for s in &saved { plat::ext::from_before(&home.join(&s.id).join(&s.version)) }
    let all: Vec<Ext> = saved.into_iter().filter_map(|s| { let e = Ext::read(&home.join(&s.id).join(&s.version))?; (e.id == s.id).then_some(Ext { on: s.on, private: s.private, web: s.web, ..e }) }).collect();
    let keep: Vec<PathBuf> = all.iter().map(|e| e.dir.clone()).collect();
    for d in std::fs::read_dir(&home).into_iter().flatten().flatten() {
        let mut any = false;
        for v in std::fs::read_dir(d.path()).into_iter().flatten().flatten().filter(|v| v.path().is_dir()) { if keep.contains(&v.path()) { any = true } else { std::fs::remove_dir_all(v.path()).ok(); } }
        // What was noted about it goes with the last of it.
        if !any { std::fs::remove_dir_all(d.path()).ok(); }
    }
    ALL.with(|a| *a.borrow_mut() = all.clone());
    if plat::ext::works() { for e in all.iter().filter(|e| e.on) { plat::ext::load(e, |_| {}) } }
    plat::later(40.0, refresh);
}
fn keep(e: &Ext) {
    with(|a| a.store.borrow().save_extension(e).ok());
    ALL.with(|a| { let mut a = a.borrow_mut(); match a.iter().position(|x| x.id == e.id) { Some(i) => a[i] = e.clone(), None => a.push(e.clone()) } });
}
/// The panel, the settings and the store's page show how things are now.
fn shown() {
    let (list, have) = (json(), json!(all().iter().map(|e| &e.id).collect::<Vec<_>>()));
    let busy = BUSY.with(|b| json!(b.borrow().iter().collect::<Vec<_>>()));
    for w in app::windows() {
        w.shell.redraw();
        if w.kit.get() { w.show(Float::Kit) }
        for t in w.tabs.borrow().iter() {
            let Some(v) = t.view.borrow().clone() else { continue };
            let u = t.url.borrow().clone();
            if u.starts_with("aphelion://settings") { v.run(&format!("globalThis.exts?.({})", list.to_string().replace('<', "\\u003c")), false) }
            if t.host() == STORE_HOST { v.run(&format!("globalThis.__aphelionstore?.({have},{busy})"), true) }
        }
    }
}
/// For Settings.
pub fn json() -> Value {
    json!(all().iter().map(|e| json!({"id": e.id, "name": e.name, "about": e.about, "version": e.version, "icon": e.icon.as_ref().map(|i| pages::data_url(i)), "options": e.options.is_some(), "can": e.can, "on": e.on, "private": e.private, "web": e.web})).collect::<Vec<_>>())
}
/// What the store's page needs to know when it opens.
pub fn told(v: &plat::View) { let have = json!(all().iter().map(|e| &e.id).collect::<Vec<_>>()); v.run(&format!("globalThis.__aphelionstore?.({have},[])"), true) }

pub fn turn(id: &str, on: bool) {
    let Some(e) = get(id).filter(|e| e.on != on).map(|e| Ext { on, ..e }) else { return };
    keep(&e);
    if on { plat::ext::load(&e, |_| {}) } else { plat::ext::unload(id) }
    shown();
}
pub fn let_private(id: &str, private: bool) {
    let Some(e) = get(id).filter(|e| e.private != private).map(|e| Ext { private, ..e }) else { return };
    keep(&e);
    plat::ext::privately(&e);
    shown();
}
/// Its files and everything it saved go as well.
pub fn remove(id: &str) {
    let Some(e) = get(id) else { return };
    plat::ext::erase(&e);
    with(|a| a.store.borrow().drop_extension(id).ok());
    ALL.with(|a| a.borrow_mut().retain(|x| x.id != id));
    for w in app::windows() { let l: Vec<u32> = w.tabs.borrow().iter().filter(|t| is_page(&t.url.borrow()) && t.url.borrow().contains(id)).map(|t| t.id).collect(); for t in l { if w.tabs.borrow().len() > 1 { w.close_tab(t) } else { w.go(crate::win::HOME) } } }
    // The engine may still be reading in it.
    let dir = home().join(id);
    plat::later(1.0, move || if get(dir.file_name().and_then(|n| n.to_str()).unwrap_or_default()).is_none() { std::fs::remove_dir_all(dir).ok(); });
    shown();
}
pub fn options(w: &Rc<Win>, id: &str) { if let Some(e) = get(id).filter(|e| e.on) { if let Some(o) = &e.options { let w = if w.private && !e.private { app::normal() } else { w.clone() }; w.open_own(&e.page(o)); w.shell.front() } } }

// ── getting one ──

fn sorry(w: &Win, why: &str) { w.ask(Ask { page: false, bar: None, title: "Couldn’t add this extension".into(), sub: why.into(), acts: vec![("OK", Box::new(|_| {}))], tab: None, skip: None }) }
fn busy(id: &str, on: bool) { BUSY.with(|b| if on { b.borrow_mut().insert(id.into()) } else { b.borrow_mut().remove(id) }); shown() }
/// Fetches a package, checks it and lays it out beside the one in use. Nothing of it runs yet.
fn bring(id: &str, url: String, done: impl FnOnce(Result<Ext, &'static str>) + 'static) {
    let (id, dir) = (id.to_string(), home().join(id).join("new"));
    plat::fetch(&url, move |d| {
        let Some(d) = d.filter(|d| !d.is_empty() && d.len() < MOST) else { return done(Err("The Chrome Web Store didn’t send it. It may be gone, or you are offline.")) };
        let (want, to) = (id, dir.clone());
        plat::beside(move || -> Result<(), &'static str> {
            let (key, zip) = open(&d, &want).ok_or("It isn’t signed by its maker, so Aphelion didn’t open it.")?;
            unpack(unzip(zip).ok_or("Aphelion can’t read this extension.")?, key, &to)
        }, move |r| done(r.and_then(|_| Ext::read(&dir).ok_or("Aphelion can’t read this extension.")).inspect_err(|_| { std::fs::remove_dir_all(&dir).ok(); })));
    })
}
/// Moves a folder to where it stays. One that came from a folder on this computer has no place of its own yet.
fn carry(from: &Path, to: &Path) -> bool {
    std::fs::remove_dir_all(to).ok();
    if let Some(p) = to.parent() { std::fs::create_dir_all(p).ok(); }
    std::fs::rename(from, to).is_ok()
}
/// The way of a package that was laid out into use. `old`: the version before, whose settings stay.
fn settle(e: Ext, old: Option<&Ext>, done: impl FnOnce(Result<Ext, String>) + 'static) {
    let to = home().join(&e.id).join(if e.version.is_empty() { "0" } else { &e.version });
    if old.is_some_and(|o| o.on) { plat::ext::unload(&e.id) }
    if to != e.dir && !carry(&e.dir, &to) { return done(Err("Aphelion couldn’t save it.".into())) }
    let e = Ext { dir: to, on: old.is_none_or(|o| o.on), private: old.is_some_and(|o| o.private), ..e };
    plat::ext::afresh(&e.dir, old.is_none());
    let e = Ext { scheme: plat::ext::scheme(&e.dir), ..e };
    if !e.on { keep(&e); return done(Ok(e)) }
    let had = old.is_some();
    plat::ext::load(&e.clone(), move |r| match r {
        // One that was there before stays on the list, so it can be turned off or removed.
        Err(why) if !had => { std::fs::remove_dir_all(&e.dir).ok(); done(Err(why)) }
        Err(why) => { keep(&e); done(Err(why)) }
        Ok(()) => { keep(&e); done(Ok(e)) }
    });
}
/// Asks before anything is added, with what it could do then.
fn propose(w: &Rc<Win>, e: Ext) {
    let (id, dir, name) = (e.id.clone(), e.dir.clone(), short(&e.name));
    let mut lines: Vec<String> = e.can.iter().take(5).cloned().collect();
    if e.can.len() > 5 { lines[4] = format!("And {} more things", e.can.len() - 4) }
    let sub = if lines.is_empty() { "It can’t see your pages.".into() } else { format!("It can:\n{}", lines.join("\n")) };
    let no = { let id = id.clone(); move || { std::fs::remove_dir_all(&dir).ok(); busy(&id, false) } };
    let no = Rc::new(std::cell::Cell::new(Some(no)));
    let skip = no.clone();
    w.ask(Ask { page: false, bar: None, title: format!("Add {name}?"), sub, tab: None, skip: Some(Box::new(move || if let Some(f) = skip.take() { f() })), acts: vec![
        ("Add", Box::new(move |w: &Rc<Win>| {
            no.take();
            let (w, old) = (w.clone(), get(&id));
            settle(e, old.as_ref(), move |r| {
                busy(&id, false);
                match r { Err(why) => sorry(&w, &why), Ok(e) => added(&w, &e) }
            });
        })),
        ("Cancel", Box::new(|_| {})),
    ] });
}
fn short(name: &str) -> String { if name.chars().count() > 34 { name.chars().take(32).collect::<String>().trim_end().to_string() + "…" } else { name.into() } }
fn added(w: &Rc<Win>, e: &Ext) {
    let id = e.id.clone();
    let mut acts: Vec<(&'static str, crate::win::Act)> = vec![("OK", Box::new(|_| {}))];
    if e.options.is_some() { acts.push(("Its settings", Box::new(move |w: &Rc<Win>| options(w, &id)))) }
    w.ask(Ask { page: false, bar: None, title: format!("{} is added", short(&e.name)), sub: if e.button { "Open it with the extensions button in the top bar.".into() } else { "It works by itself.".into() }, acts, tab: None, skip: None });
}
/// From the store. A private window keeps nothing, so there it goes to a normal one.
pub fn add(w: &Rc<Win>, id: &str) {
    if !is_id(id) { return }
    if w.private { let n = app::normal(); n.shell.front(); if n.tabs.borrow().is_empty() { n.new_tab(crate::win::HOME, true); } return add(&n, id) }
    if !plat::ext::works() { return sorry(w, plat::ext::NEEDS) }
    if BUSY.with(|b| b.borrow().contains(id)) { return }
    busy(id, true);
    let (me, id) = (Rc::downgrade(w), id.to_string());
    let url = place_of(&format!("{GET}&response=redirect&x=id%3D{id}%26installsource%3Dondemand%26uc"));
    bring(&id.clone(), url, move |r| {
        let Some(w) = me.upgrade().filter(|w| !w.tabs.borrow().is_empty()) else { return busy(&id, false) };
        match r { Ok(e) => propose(&w, Ext { web: true, ..e }), Err(why) => { busy(&id, false); sorry(&w, why) } }
    });
}
/// Tests have a store of their own.
fn place_of(url: &str) -> String { match std::env::var("APHELION_STORE") { Ok(own) if cfg!(feature = "drive") => url.replace("https://clients2.google.com/", &own), _ => url.into() } }
/// The folder that has the extension in it. Many keep one for Chrome and one for Firefox next to each other and choose the folder
/// around them, so that is looked through as well, and the one for Chrome comes first.
fn heart(dir: &Path) -> PathBuf {
    if dir.join("manifest.json").is_file() { return dir.into() }
    let mut l: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| !p.is_symlink() && p.join("manifest.json").is_file()).collect();
    l.sort_by_key(|p| { let n = p.file_name().unwrap_or_default().to_string_lossy().to_lowercase(); (n.contains("firefox"), !n.contains("chrom"), n) });
    l.into_iter().next().unwrap_or_else(|| dir.into())
}
/// Someone's own, from a folder. Its name comes from where it is, unless it brings a key.
pub fn add_folder(w: &Rc<Win>, from: &str) {
    if !plat::ext::works() { return sorry(w, plat::ext::NEEDS) }
    let (from, dir) = (heart(Path::new(from)), home().join("folder").join("new"));
    let (to, me) = (dir.clone(), Rc::downgrade(w));
    plat::beside(move || -> Result<(), &'static str> {
        let files = gather(&from).ok_or("Aphelion can’t read this folder.")?;
        let own = files.iter().find(|f| f.0 == Path::new("manifest.json")).and_then(|f| read_json(&f.1)).and_then(|m| base64::engine::general_purpose::STANDARD.decode(m["key"].as_str()?).ok());
        unpack(files, own.unwrap_or_else(|| format!("aphelion {}", from.display()).into_bytes()), &to)
    }, move |r| {
        let Some(w) = me.upgrade() else { return };
        match r.and_then(|_| Ext::read(&dir).ok_or("Aphelion can’t read this extension.")) { Ok(e) => propose(&w, e), Err(why) => sorry(&w, why) }
    });
}

// ── one that doesn't work ──

/// What there is in its window: 0 nothing, 1 only a picture, which may be the logo it shows while it starts, 2 words or something to press.
/// null when it can't be looked at: MetaMask takes away most of what a script needs on its pages. Then nothing is known, and nothing is said.
/// A few moving dots don't count: that is what one shows that waits forever.
/// Some put all they have into a part that is closed to everyone but extensions, so this looks there as well.
pub const EMPTY_JS: &str = include_str!("pages/empty.js");
/// What its window says, for the tests.
#[cfg(feature = "drive")]
pub fn says_js() -> String { EMPTY_JS.trim_end().trim_end_matches("()").to_string() + "(1)" }
#[cfg(feature = "drive")]
fn has_popup(id: &str) -> bool { get(id).is_some_and(|e| e.popup.is_some()) }
/// What is wrong with a window that has words in it: they say that it can't run here, or something to press is where nobody can see it.
#[cfg(feature = "drive")]
const ODD_JS: &str = "(()=>{if(innerWidth<200)return 'only '+innerWidth+' wide';const d=document.documentElement;if(innerWidth-d.clientWidth>4&&innerHeight-d.clientHeight>4)return 'scroll bars both ways';const t=document.body.innerText.match(/[^.]*(not supported|unsupported|isn.t supported)[^.]*/i);if(t)return t[0].trim().slice(0,160);const o=[...document.querySelectorAll('button,input,a')].filter(e=>{const r=e.getBoundingClientRect();return r.width>1&&r.height>1&&getComputedStyle(e).visibility==='visible'&&(r.x>=innerWidth||r.right<=0)});return o.length?'out of sight: '+o.map(e=>e.innerText||e.tagName).join(', ').slice(0,160):''})()";
/// Whether you can use it: something is in its window, or in a page of its own that it opened instead. For the tests, which don't care
/// about the words: those change with every version of it.
#[cfg(feature = "drive")]
pub fn fine(name: &str, id: &str) { fine_at(name.to_string(), id.to_string(), true) }
#[cfg(feature = "drive")]
fn fine_at(name: String, id: String, first: bool) {
    plat::ext::inside(EMPTY_JS, move |r| {
        // A strip that shows half a word is not a window. Bitwarden's was 48 wide on Windows, with everything in it.
        if r.as_ref().and_then(Value::as_f64) == Some(2.0) { return plat::ext::inside(ODD_JS, move |r| match r.as_ref().and_then(Value::as_str) { Some("") => println!("fine {name}: its window"), odd => println!("WRONG, the window of {name}: {odd:?}") }) }
        // Its welcome page opened as a new tab just then, and the window went away for it, as it does in Chrome. So it is pressed once more.
        if r.is_none() && first && has_popup(&id) { println!("again {name}"); if let Some(w) = crate::app::windows().first() { w.use_ext(&id) } return crate::plat::later(8.0, move || fine_at(name, id, false)) }
        elsewhere(&id, move |works| if works { println!("fine {name}: its page") } else { println!("WRONG, nothing from {name}") });
    });
}
/// Whether it shows something on a page of its own instead: 1Password opens its setup in a tab, and its window only has the logo. That one
/// works, and nobody should hear that it doesn't.
pub fn elsewhere(id: &str, done: impl FnOnce(bool) + 'static) {
    let page = crate::app::windows().iter().flat_map(|w| w.tabs.borrow().iter().cloned().collect::<Vec<_>>()).find(|t| owner(&t.url.borrow()).is_some_and(|e| e.id == id)).and_then(|t| t.view.borrow().clone());
    match page { Some(v) => v.js(EMPTY_JS, false, move |r| done(r.ok().and_then(|v| v.as_f64()) == Some(2.0))), None => done(false) }
}
/// Its window stays empty, or it never comes. Nobody should have to guess what that means.
pub fn stuck(w: &Rc<Win>, e: &Ext, why: &'static str) {
    let (id, two, three) = (e.id.clone(), e.id.clone(), e.id.clone());
    let version = e.version.clone();
    if cfg!(feature = "drive") { println!("stuck {} {why}", e.name) }
    w.ask(Ask { page: false, bar: None, title: format!("{} doesn’t work in Aphelion yet", short(&e.name)), sub: "Its window stays empty. A report names the extension and the versions, and nothing about you.".into(), tab: None, skip: None, acts: vec![
        ("Try again", Box::new(move |w: &Rc<Win>| { let (w, id) = (w.clone(), id); plat::ext::retry(&id.clone(), move || w.use_ext(&id)); })),
        ("Report", Box::new(move |_| crate::crash::extension(&two, &version, why))),
        ("Remove", Box::new(move |_| remove(&three))),
    ] });
}
/// The same one, read from its folder again. What you chose about it stays.
#[cfg(target_os = "macos")]
pub fn reread(id: &str) -> Option<Ext> {
    let old = get(id)?;
    let e = Ext { on: old.on, private: old.private, web: old.web, ..Ext::read(&old.dir)? };
    ALL.with(|a| if let Some(x) = a.borrow_mut().iter_mut().find(|x| x.id == e.id) { *x = e.clone() });
    Some(e)
}

// ── new versions ──

/// What the store says about the ones you have: the id, the newest version, and where that is.
fn news(xml: &str) -> Vec<(String, String, String)> {
    let attr = |s: &str, k: &str| s.split_once(&format!(" {k}=\"")).and_then(|x| x.1.split_once('"')).map(|x| x.0.replace("&amp;", "&"));
    xml.split("<app ").skip(1).filter_map(|a| {
        let (id, u) = (attr(&format!(" {a}"), "appid")?, a.split_once("<updatecheck")?.1.split('>').next()?);
        (attr(u, "status")? == "ok").then_some(())?;
        Some((id, attr(u, "version")?, attr(u, "codebase")?))
    }).collect()
}
fn newer(a: &str, b: &str) -> bool { let n = |v: &str| { let mut n: Vec<u64> = v.split('.').map(|p| p.parse().unwrap_or(0)).collect(); n.resize(4, 0); n }; n(a) > n(b) }
/// Once a day, unless you turned it off. One that wants more than before waits for your answer.
pub fn refresh() {
    plat::later(3600.0, refresh);
    let (t, mine) = (now(), all().into_iter().filter(|e| e.web).collect::<Vec<_>>());
    if mine.is_empty() || !app::pref_on("ext_update") || with(|a| a.store.borrow().get("exts_at")).and_then(|o| o.parse::<i64>().ok()).is_some_and(|o| t - o < 86400) { return }
    with(|a| a.store.borrow().set("exts_at", &t.to_string()).ok());
    look();
}
pub fn look() {
    let mine: HashMap<String, String> = all().into_iter().filter(|e| e.web).map(|e| (e.id, e.version)).collect();
    if mine.is_empty() || !plat::ext::works() { return }
    let url = mine.iter().fold(format!("{GET}&response=updatecheck"), |u, (id, v)| format!("{u}&x=id%3D{id}%26v%3D{v}%26uc"));
    plat::fetch(&place_of(&url), move |d| for (id, v, from) in news(&String::from_utf8_lossy(&d.unwrap_or_default())) {
        if !from.starts_with("https://") && !cfg!(feature = "drive") || !mine.get(&id).is_some_and(|had| newer(&v, had)) { continue }
        bring(&id.clone(), from, move |r| {
            let (Ok(e), Some(old)) = (r, get(&id)) else { return };
            if !newer(&e.version, &old.version) { return }
            let e = Ext { web: true, ..e };
            if e.can.iter().all(|c| old.can.contains(c)) { return settle(e, Some(&old), |_| shown()) }
            let Some(w) = app::windows().into_iter().rev().find(|w| !w.private) else { return };
            let more: Vec<String> = e.can.iter().filter(|c| !old.can.contains(c)).take(5).cloned().collect();
            w.ask(Ask { page: false, bar: None, title: format!("Update {}?", short(&e.name)), sub: format!("The new version can also:\n{}", more.join("\n")), tab: None, skip: None, acts: vec![
                ("Update", Box::new(move |_| settle(e, Some(&old), |_| shown()))), ("Not now", Box::new(|_| {})),
            ] });
        });
    });
}

// ── in the panel ──

impl Win {
    /// What its button does: opens its small window, or whatever it does without one.
    pub fn use_ext(&self, id: &str) {
        let Some(e) = get(id).filter(|e| e.on) else { return };
        self.show_kit(false);
        if e.button { plat::ext::press(&self.me.upgrade().expect("window alive"), &e) } else if e.options.is_some() { options(&self.me.upgrade().expect("window alive"), id) }
    }
    /// The rest of what there is to do with it.
    pub fn ext_menu(&self, id: &str) {
        use crate::app::Item;
        let Some(e) = get(id) else { return };
        let act = |t: &str, c: &str| Item::act(t, &format!("{c}:0:{id}"));
        let mut m = vec![];
        if e.options.is_some() { m.push(act("Its Settings", "extset")) }
        if plat::ext::PRIVATE && !self.private { m.push(Item::pick("Use in Private Windows", &format!("extprivate:0:{id}"), e.private)) }
        if e.web { m.push(act("Show in the Chrome Web Store", "extshow")) }
        m.extend([act("Turn Off", "extoff"), Item::Line, act("Remove", "extgone")]);
        self.shell.menu(&m, None);
    }
    pub fn ext_chose(&self, what: &str, id: &str) {
        let me = self.me.upgrade().expect("window alive");
        match what {
            "extset" => { self.show_kit(false); options(&me, id) }
            "extprivate" => if let Some(e) = get(id) { let_private(id, !e.private) },
            "extshow" => { self.show_kit(false); self.new_tab(&format!("{STORE}detail/{id}"), true); }
            "extoff" => turn(id, false),
            _ => if let Some(e) = get(id) { if self.shell.ask(&format!("Remove {}?", short(&e.name)), "What it saved goes as well.", "Remove") { remove(id) } },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn an_id_comes_from_the_key_or_a_link() {
        let id = "ddkjiahejlhfcafbddmgiahcphecmpfh";
        for t in [id, &format!(" https://chromewebstore.google.com/detail/ublock-origin-lite/{id}?hl=sv "), &format!("https://chrome.google.com/webstore/detail/{id}")] { assert_eq!(id_in(t).as_deref(), Some(id), "{t}") }
        for t in ["", "uBlock", &id[1..], &id.replace('d', "z"), &format!("https://evil.example/detail/{id}"), &format!("http://chromewebstore.google.com/detail/{id}")] { assert_eq!(id_in(t), None, "{t}") }
        assert_eq!(id_of(b""), "odlameecjipmbmbejkplpemijjgpljce");
    }
    #[test]
    fn nothing_leaves_its_folder() {
        for bad in ["../a", "/etc/a", "a/../../b", "", "C:\\a", "a\\b", "a/./../.."] { assert_eq!(place(bad), None, "{bad}") }
        assert_eq!(place("js/a.js"), Some("js/a.js".into()));
    }
    /// A small package made with tools other than Aphelion's own: see test/ext/make.py.
    #[test]
    fn opens_what_is_signed_and_nothing_else() {
        let (crx, id) = (include_bytes!("../test/ext/hello.crx"), include_str!("../test/ext/hello.id").trim());
        let (key, zip) = open(crx, id).expect("signed");
        assert_eq!(id_of(&key), id);
        let files = unzip(zip).unwrap();
        assert!(files.iter().any(|f| f.0 == Path::new("manifest.json")) && files.iter().any(|f| f.0 == Path::new("_locales/en/messages.json")));
        // Another name, one changed byte anywhere, or a part missing.
        assert!(open(crx, "ddkjiahejlhfcafbddmgiahcphecmpfh").is_none());
        for i in [13, 60, 700, crx.len() - 200, crx.len() - 1] { let mut c = crx.to_vec(); c[i] ^= 1; assert!(open(&c, id).is_none(), "{i}") }
        for n in [0, 3, 11, 12, 500, crx.len() - 1] { assert!(open(&crx[..n], id).is_none(), "{n}") }
        let dir = std::env::temp_dir().join(format!("aphelion-ext-{}", std::process::id()));
        unpack(files, key, &dir).unwrap();
        let e = Ext::read(&dir).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!((&*e.id, &*e.name, &*e.version, e.popup.as_deref(), e.options.as_deref()), (id, "Hello", "1.0", Some("popup.html"), Some("options.html")));
        assert_eq!(e.can, ["Read and change everything on all sites", "See which pages you have open"]);
        assert!(e.icon.is_some());
    }
    /// Until 2.7.2 this never worked: there was no folder to move it into.
    #[test]
    fn a_folder_finds_its_place() {
        let base = std::env::temp_dir().join(format!("aphelion-own-{}", std::process::id()));
        std::fs::remove_dir_all(&base).ok();
        for d in ["mine/firefox", "mine/chromium", "home/folder"] { std::fs::create_dir_all(base.join(d)).unwrap() }
        for d in ["firefox", "chromium"] { std::fs::write(base.join("mine").join(d).join("manifest.json"), format!(r#"{{"name":"{d}","version":"1.2","manifest_version":3}}"#)).unwrap() }
        assert_eq!(heart(&base.join("mine")), base.join("mine/chromium"));
        assert_eq!(heart(&base.join("mine/firefox")), base.join("mine/firefox"));
        let (new, to) = (base.join("home/folder/new"), base.join("home/some-id/1.2"));
        unpack(gather(&heart(&base.join("mine"))).unwrap(), b"key".to_vec(), &new).unwrap();
        assert!(carry(&new, &to) && !new.exists());
        assert_eq!(Ext::read(&to).unwrap().name, "chromium");
        std::fs::remove_dir_all(&base).unwrap();
    }
    #[test]
    fn broken_packages_are_only_refused() {
        let zip = unzip as fn(&[u8]) -> Option<Files>;
        for b in [&b""[..], b"PK\x05\x06", &[0; 64], &[b"PK\x05\x06".as_slice(), &[0xff; 18]].concat()] { zip(b); parts(b); der(b); }
        assert!(zip(&[b"PK\x05\x06".as_slice(), &[0xff; 18]].concat()).is_none());
    }
    #[test]
    fn rights_in_plain_words() {
        let r = |v: Value| rights(&v);
        assert_eq!(r(json!({"permissions": ["storage", "activeTab"]})), Vec::<String>::new());
        assert_eq!(r(json!({"permissions": ["cookies"], "host_permissions": ["https://*.a.com/*", "*://a.com/x"]})), ["Read and change a.com", "Use the logins of those sites"]);
        assert_eq!(r(json!({"content_scripts": [{"matches": ["http://*/*"]}]})), ["Read and change everything on all sites"]);
        assert_eq!(r(json!({"permissions": ["https://a.com/", "https://b.com/", "https://c.com/"]})), ["Read and change 3 sites"]);
    }
    #[test]
    fn manifests_with_comments() {
        let v = read_json("\u{feff}{// a \"b\"\n\"u\":\"http://x/*y*/\\\"\",/* c */\"n\":1}".as_bytes()).unwrap();
        assert_eq!(v, json!({"u": "http://x/*y*/\"", "n": 1}));
    }
    #[test]
    fn versions_and_news() {
        assert!(newer("1.10", "1.9.9") && newer("2", "1.9") && !newer("1.0", "1.0.0") && !newer("1.0", "1.0.1"));
        let x = r#"<gupdate><app appid="a" status="ok"><updatecheck codebase="https://x/a.crx?a=1&amp;b=2" size="1" status="ok" version="2.0"/></app><app appid="b" status="ok"><updatecheck status="noupdate"/></app></gupdate>"#;
        assert_eq!(news(x), [("a".to_string(), "2.0".to_string(), "https://x/a.crx?a=1&b=2".to_string())]);
        assert!(news("").is_empty() && news("<app ").is_empty());
    }
}
