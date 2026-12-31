//! Extensions are made for Chrome. Before WebKit gets one, Aphelion puts `chrome.js` in front of everything of the extension's own:
//! in front of its background part and at the top of each of its pages. That file says what is missing and what it does about it.
//! It also remembers which way worked for this extension: WebKit can run a background part as a worker or as a page nobody sees, and
//! some only survive one of them.
use crate::ext;
use serde_json::{Value, json};
use std::path::Path;

const JS: &str = include_str!("../pages/chrome.js");
const FILE: &str = "aphelion-fit.js";
const BACK: &str = "aphelion-back.js";
const NOTE: &str = "how.json";
/// NordPass, Tampermonkey and Phantom: known to stand still as a worker, Phantom from the second start on. Others are found out by trying.
const PAGES: &[&str] = &["eiaeiblijfjekdanodkjadfinkhbfgcd", "dhdgffkkebhmkfjojejmpbldmpobfkfo", "bfnaelmomeimhlpmgjnjophhpkkoljpa"];

/// MetaMask, Bitwarden and Dashlane: only work as a worker, however long they take to start.
const WORKERS: &[&str] = &["nkbihfbeogaeaoehlefnkodbefgpgknn", "nngceckbapebfimnlniiiahkandclblb", "fdjamakpfbbddfjaooikfcpapjohcfmg"];
/// MetaMask: only trusts itself at chrome-extension://, so before 2.7.3 it never got as far as saving anything.
const TRUST: &[&str] = &["nkbihfbeogaeaoehlefnkodbefgpgknn"];

/// How WebKit gets this one.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct How {
    /// Its pages are at chrome-extension://, as in Chrome, and some only trust those. The ones from before 2.7.3 keep the name they had,
    /// because what they saved belongs to it.
    pub chrome: bool,
    pub page: bool,
    /// It showed something, so whatever happens later, this is the right way.
    pub fine: bool,
    pub tried: Vec<u64>,
    /// It is known which of the two it needs.
    pub known: bool,
}
impl How {
    /// The first way to try.
    pub fn new(dir: &Path, chrome: bool) -> How {
        // Everything the way it was in 2.7.2, to see what becomes of it.
        #[cfg(feature = "drive")]
        if old() { return How::default() }
        How { chrome: chrome || is(dir, TRUST), page: is(dir, PAGES), known: is(dir, PAGES) || is(dir, WORKERS), ..Default::default() }
    }
    fn code(&self) -> u64 { self.chrome as u64 * 2 + self.page as u64 }
    pub fn read(dir: &Path) -> Option<How> {
        let v: Value = serde_json::from_slice(&std::fs::read(dir.parent()?.join(NOTE)).ok()?).ok()?;
        let on = |k: &str| v[k].as_bool().unwrap_or(false);
        Some(How { known: is(dir, PAGES) || is(dir, WORKERS), chrome: on("chrome"), page: on("page"), fine: on("fine"), tried: v["tried"].as_array().into_iter().flatten().filter_map(Value::as_u64).collect() })
    }
    pub fn save(&self, dir: &Path) {
        let v = json!({"chrome": self.chrome, "page": self.page, "fine": self.fine, "tried": self.tried});
        if let Some(p) = dir.parent() { std::fs::write(p.join(NOTE), v.to_string()).ok(); }
    }
    /// The next way to try. None: all of them were, and it goes back to the first.
    pub fn other(&self) -> Option<How> {
        let mut tried = self.tried.clone();
        if !tried.contains(&self.code()) { tried.push(self.code()) }
        [(true, self.page), (self.chrome, !self.page)].into_iter().map(|(chrome, page)| How { chrome, page, fine: false, tried: tried.clone(), known: self.known }).find(|h| !tried.contains(&h.code()) && (!self.known || h.page == self.page))
    }
    pub fn first(&self) -> How { let c = self.tried.first().copied().unwrap_or(self.code()); How { chrome: c & 2 > 0, page: c & 1 > 0, ..self.clone() } }
    /// From the beginning, because you asked for it or because there is a new version of it.
    pub fn again(&self) -> How { How { tried: vec![], ..self.first() } }
}

/// Another one as soon as anything in the file changes.
fn stamp_of(t: &str) -> String { ring::digest::digest(&ring::digest::SHA256, t.as_bytes()).as_ref()[..8].iter().map(|b| format!("{b:02x}")).collect() }
/// Where a tag that begins with `name` ends.
fn after(b: &[u8], name: &[u8]) -> Option<usize> {
    let at = b.windows(name.len() + 1).position(|w| w[..name.len()].eq_ignore_ascii_case(name) && (w[name.len()] == b'>' || w[name.len()].is_ascii_whitespace()))?;
    b[at..].iter().position(|c| *c == b'>').map(|n| at + n + 1)
}
/// A page with our script before all of its own. None: it has it already.
fn with_script(b: &[u8]) -> Option<Vec<u8>> {
    if b.windows(FILE.len()).any(|w| w == FILE.as_bytes()) { return None }
    let at = [&b"<head"[..], b"<html", b"<!doctype"].iter().find_map(|n| after(b, n)).unwrap_or(0);
    Some([&b[..at], format!("<script src=\"/{FILE}\"></script>").as_bytes(), &b[at..]].concat())
}
fn pages(dir: &Path, base: &Path, skip: &[String]) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let (Ok(kind), path) = (e.file_type(), e.path()) else { continue };
        if kind.is_dir() { pages(&path, base, skip) } else if kind.is_file() && path.extension().is_some_and(|x| x.eq_ignore_ascii_case("html") || x.eq_ignore_ascii_case("htm")) {
            let name = path.strip_prefix(base).unwrap_or(&path).to_string_lossy().into_owned();
            if skip.contains(&name) { continue }
            if let Some(b) = std::fs::read(&path).ok().and_then(|b| with_script(&b)) { std::fs::write(&path, b).ok(); }
        }
    }
}
/// The folder above it is called what it is.
fn is(dir: &Path, l: &[&str]) -> bool { dir.parent().and_then(|p| p.file_name()).is_some_and(|n| l.iter().any(|p| n == *p)) }
#[cfg(feature = "drive")]
fn old() -> bool { std::env::var_os("APHELION_OLD").is_some() }
/// Whether there is anything to press for it.
pub fn has_button(dir: &Path) -> bool { std::fs::read(dir.join("manifest.json")).ok().and_then(|b| ext::read_json(&b)).is_some_and(|m| ["action", "browser_action", "page_action"].iter().any(|k| m[k].is_object())) }
fn clean(v: &Value) -> Option<String> { v.as_str().map(|s| s.trim_start_matches("./").trim_start_matches('/').to_string()).filter(|s| !s.is_empty() && !s.split('/').any(|p| p == "..")) }
/// What the manifest says about the background part, the way `how` wants it, and the file that has to be there for it.
fn background(b: &Value, page: bool) -> (Value, Option<(String, String)>) {
    let module = b["type"] == "module";
    let mut out = b.clone();
    if let Some(w) = clean(&b["service_worker"]) {
        if page {
            out = json!({"scripts": [FILE, w], "persistent": false, "preferred_environment": ["document"]});
            if module { out["type"] = "module".into() }
            return (out, None);
        }
        // Beside its own file, so that what it calls for by a short name is still found.
        let (dir, name) = w.rsplit_once('/').map_or((String::new(), &*w), |(d, n)| (format!("{d}/"), n));
        let at = format!("{dir}{BACK}");
        let js = if module { format!("import '/{FILE}';\nimport {};\n", Value::from(format!("./{name}"))) } else { format!("importScripts('/{FILE}',{});\n", Value::from(name)) };
        out["service_worker"] = at.clone().into();
        if let Some(o) = out.as_object_mut() { o.remove("scripts"); o.remove("page"); o.remove("preferred_environment"); }
        return (out, Some((at, js)));
    }
    if let Some(l) = out["scripts"].as_array_mut() { if l.first().and_then(Value::as_str) != Some(FILE) { l.insert(0, FILE.into()) } }
    (out, None)
}
/// Gets the folder ready. Quick when it was already.
pub fn ready(dir: &Path, how: &How) -> Option<()> {
    #[cfg(feature = "drive")]
    if old() { return Some(()) }
    let at = dir.join("manifest.json");
    let mut m = ext::read_json(&std::fs::read(&at).ok()?)?;
    let stamp = format!("{} {}", stamp_of(JS), how.page);
    if m["aphelion"]["fit"] == *stamp { return Some(()) }
    let own = if m["aphelion"].is_object() { m["aphelion"]["background"].clone() } else { m["background"].clone() };
    std::fs::write(dir.join(FILE), JS).ok()?;
    let sealed: Vec<String> = m["sandbox"]["pages"].as_array().into_iter().flatten().filter_map(clean).collect();
    pages(dir, dir, &sealed);
    if own.is_object() {
        let (b, file) = background(&own, how.page);
        if let Some((name, js)) = file { std::fs::write(dir.join(name), js).ok()? }
        m["background"] = b;
    }
    m["aphelion"] = json!({"fit": stamp, "background": own});
    std::fs::write(at, serde_json::to_vec_pretty(&m).ok()?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn our_script_comes_first() {
        let s = |h: &str| with_script(h.as_bytes()).map(|b| String::from_utf8(b).unwrap());
        let tag = "<script src=\"/aphelion-fit.js\"></script>";
        assert_eq!(s("<!doctype html><html><HEAD lang=a><script src=a.js></script>").unwrap(), format!("<!doctype html><html><HEAD lang=a>{tag}<script src=a.js></script>"));
        assert_eq!(s("<!DOCTYPE html><header>x</header>").unwrap(), format!("<!DOCTYPE html>{tag}<header>x</header>"));
        assert_eq!(s("<p>").unwrap(), format!("{tag}<p>"));
        assert_eq!(s(&s("<head>").unwrap()), None);
    }
    #[test]
    fn the_known_ones_start_as_a_page() {
        let how = |id: &str, chrome| { let h = How::new(&Path::new("extensions").join(id).join("1.0"), chrome); (h.chrome, h.page, h.other().map(|o| (o.chrome, o.page))) };
        assert_eq!(how("ghmbeldphafepmbegfdlkpapadhbakde", true), (true, false, Some((true, true))));
        assert_eq!(how("eiaeiblijfjekdanodkjadfinkhbfgcd", true), (true, true, None));
        assert_eq!(how("nngceckbapebfimnlniiiahkandclblb", false), (false, false, Some((true, false))));
        assert_eq!(how("nkbihfbeogaeaoehlefnkodbefgpgknn", false), (true, false, None));
    }
    #[test]
    fn a_background_part_both_ways() {
        let (b, f) = background(&json!({"service_worker": "/js/back.js"}), false);
        assert_eq!((b, f), (json!({"service_worker": "js/aphelion-back.js"}), Some(("js/aphelion-back.js".into(), "importScripts('/aphelion-fit.js',\"back.js\");\n".into()))));
        let (b, f) = background(&json!({"service_worker": "back.js", "type": "module"}), false);
        assert_eq!((b, f), (json!({"service_worker": "aphelion-back.js", "type": "module"}), Some(("aphelion-back.js".into(), "import '/aphelion-fit.js';\nimport \"./back.js\";\n".into()))));
        assert_eq!(background(&json!({"service_worker": "back.js", "type": "module"}), true), (json!({"scripts": ["aphelion-fit.js", "back.js"], "persistent": false, "preferred_environment": ["document"], "type": "module"}), None));
        // The one Firefox has, and older ones.
        assert_eq!(background(&json!({"scripts": ["a.js"]}), false).0, json!({"scripts": ["aphelion-fit.js", "a.js"]}));
    }
    #[test]
    fn every_way_is_tried_once() {
        let mut h = How::new(Path::new("x/1"), true);
        let mut all = vec![(h.chrome, h.page)];
        while let Some(o) = h.other() { all.push((o.chrome, o.page)); h = o }
        assert_eq!(all, [(true, false), (true, true)]);
        assert_eq!((h.first().page, h.again().other().is_some()), (false, true));
        // One from before 2.7.3 that shows nothing under the name it had gets the one that all the others have.
        let (mut h, mut all) = (How::new(Path::new("x/1"), false), vec![]);
        while let Some(o) = h.other() { all.push((o.chrome, o.page)); h = o }
        assert_eq!(all, [(true, false), (true, true)]);
        assert_eq!((h.first().chrome, h.first().page), (false, false));
    }
    #[test]
    fn a_folder_is_ready_once_and_changes_back() {
        let d = std::env::temp_dir().join(format!("aphelion-fit-{}", std::process::id())).join("1");
        std::fs::create_dir_all(d.join("p")).unwrap();
        std::fs::write(d.join("manifest.json"), r#"{"name":"a","background":{"service_worker":"b.js"},"sandbox":{"pages":["s.html"]}}"#).unwrap();
        for p in ["a.html", "s.html", "p/b.html"] { std::fs::write(d.join(p), "<head>").unwrap() }
        let mut h = How::new(&d, true);
        let back = || ext::read_json(&std::fs::read(d.join("manifest.json")).unwrap()).unwrap()["background"].clone();
        ready(&d, &h).unwrap();
        assert_eq!(back(), json!({"service_worker": "aphelion-back.js"}));
        h = h.other().unwrap();
        ready(&d, &h).unwrap();
        assert_eq!(back()["scripts"], json!(["aphelion-fit.js", "b.js"]));
        ready(&d, &h.first()).unwrap();
        assert_eq!(back(), json!({"service_worker": "aphelion-back.js"}));
        let has = |p: &str| std::fs::read_to_string(d.join(p)).unwrap().matches(FILE).count();
        assert_eq!((has("a.html"), has("p/b.html"), has("s.html")), (1, 1, 0));
        h.fine = true;
        h.save(&d);
        assert_eq!(How::read(&d).unwrap(), h);
        std::fs::remove_dir_all(d.parent().unwrap()).unwrap();
    }
}
