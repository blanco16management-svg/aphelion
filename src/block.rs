//! The filter lists, and what they mean for a page: what may load, what is loaded instead, what is hidden and which small
//! fixes a site needs. On a Mac WebKit does the stopping itself, from the rules in webkit.rs. The rest is the same everywhere.
use adblock::Engine;
use adblock::lists::{FilterSet, ParseOptions};
#[cfg(any(windows, test))]
use adblock::request::Request;
#[cfg(any(windows, test))]
use adblock::resources::{MimeType, Resource, ResourceType};
use base64::Engine as _;
use base64::prelude::BASE64_STANDARD;
use serde_json::{Value, json};
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

/// name, bundled copy, where newer copies come from
pub const LISTS: &[(&str, &str, &str)] = &[
    ("ads", include_str!("../lists/easylist.txt"), "https://easylist.to/easylist/easylist.txt"),
    ("trackers", include_str!("../lists/easyprivacy.txt"), "https://easylist.to/easylist/easyprivacy.txt"),
    ("extra", include_str!("../lists/ublock-filters.txt"), "https://ublockorigin.github.io/uAssets/filters/filters.txt"),
    ("quick", include_str!("../lists/ublock-quick.txt"), "https://ublockorigin.github.io/uAssets/filters/quick-fixes.txt"),
    // These two hardly stop anything. They say what has to stay, so that sites keep working.
    ("unbreak", include_str!("../lists/ublock-unbreak.txt"), "https://ublockorigin.github.io/uAssets/filters/unbreak.txt"),
    ("unbreak-too", include_str!("../lists/brave-unbreak.txt"), "https://raw.githubusercontent.com/brave/adblock-lists/master/brave-unbreak.txt"),
];

/// Aphelion's own rules, for what these leave.
const OWN: &str = include_str!("../lists/aphelion.txt");

/// Ads that only one country sees, which the lists above leave to these: languages, name, where it is. None is built in. A computer gets the
/// ones for its own languages, two at most, because every list takes room in what WebKit can hold.
const LOCAL: &[(&str, &str, &str)] = &[
    ("ar", "arabic", "https://easylist-downloads.adblockplus.org/Liste_AR.txt"), ("bg", "bulgarian", "https://stanev.org/abp/adblock_bg.txt"),
    ("cs sk", "czech", "https://raw.githubusercontent.com/tomasko126/easylistczechandslovak/master/filters.txt"), ("de", "german", "https://easylist.to/easylistgermany/easylistgermany.txt"),
    ("nb nn no da is", "norwegian", "https://raw.githubusercontent.com/DandelionSprout/adfilt/master/NorwegianList.txt"), ("el", "greek", "https://www.void.gr/kargig/void-gr-filters.txt"),
    ("es", "spanish", "https://easylist-downloads.adblockplus.org/easylistspanish.txt"), ("pt", "portuguese", "https://filters.adtidy.org/extension/ublock/filters/9.txt"),
    ("et", "estonian", "https://ubo-et.lepik.io/list.txt"), ("fi", "finnish", "https://raw.githubusercontent.com/finnish-easylist-addition/finnish-easylist-addition/gh-pages/Finland_adb.txt"),
    ("fr", "french", "https://filters.adtidy.org/extension/ublock/filters/16.txt"), ("he", "hebrew", "https://raw.githubusercontent.com/easylist/EasyListHebrew/master/EasyListHebrew.txt"),
    ("hi bn gu kn ml mr ne pa ta te", "indian", "https://easylist-downloads.adblockplus.org/indianlist.txt"), ("hr sr bs", "croatian", "https://raw.githubusercontent.com/DandelionSprout/adfilt/master/SerboCroatianList.txt"),
    ("hu", "hungarian", "https://cdn.jsdelivr.net/gh/hufilter/hufilter@gh-pages/hufilter-ublock.txt"), ("id ms", "indonesian", "https://raw.githubusercontent.com/ABPindo/indonesianadblockrules/master/subscriptions/abpindo.txt"),
    ("it", "italian", "https://easylist-downloads.adblockplus.org/easylistitaly.txt"), ("ja", "japanese", "https://filters.adtidy.org/extension/ublock/filters/7.txt"),
    ("ko", "korean", "https://cdn.jsdelivr.net/npm/@filteringdev/filterslists-ko@latest/dist/filterslist-uBlockOrigin-classic.txt"), ("lt", "lithuanian", "https://raw.githubusercontent.com/EasyList-Lithuania/easylist_lithuania/master/easylistlithuania.txt"),
    ("lv", "latvian", "https://raw.githubusercontent.com/Latvian-List/adblock-latvian/master/lists/latvian-list.txt"), ("nl", "dutch", "https://filters.adtidy.org/extension/ublock/filters/8.txt"),
    ("pl", "polish", "https://raw.githubusercontent.com/MajkiIT/polish-ads-filter/master/polish-adblock-filters/adblock.txt"), ("ro", "romanian", "https://raw.githubusercontent.com/tcptomato/ROad-Block/master/road-block-filters-light.txt"),
    ("ru be kk", "russian", "https://easylist-downloads.adblockplus.org/ruadlist.txt"), ("sl", "slovenian", "https://raw.githubusercontent.com/betterwebleon/slovenian-list/master/filters.txt"),
    ("sv", "swedish", "https://raw.githubusercontent.com/lassekongo83/Frellwits-filter-lists/master/Frellwits-Swedish-Filter.txt"), ("th", "thai", "https://raw.githubusercontent.com/easylist-thailand/easylist-thailand/master/subscription/easylist-thailand.txt"),
    ("tr", "turkish", "https://filters.adtidy.org/extension/ublock/filters/13.txt"), ("uk", "ukrainian", "https://filters.adtidy.org/extension/ublock/filters/23.txt"),
    ("vi", "vietnamese", "https://raw.githubusercontent.com/abpvn/abpvn/master/filter/abpvn_ublock.txt"), ("zh", "chinese", "https://filters.adtidy.org/extension/ublock/filters/224.txt"),
];
/// Many use their computer in English and live somewhere else: "en-SE". Only countries where one language is nearly everybody's.
const LANDS: &[(&str, &str)] = &[
    ("SE", "sv"), ("DE", "de"), ("AT", "de"), ("FR", "fr"), ("NO", "nb"), ("DK", "da"), ("IS", "is"), ("FI", "fi"), ("NL", "nl"), ("PL", "pl"), ("IT", "it"), ("ES", "es"), ("MX", "es"), ("AR", "es"), ("CL", "es"), ("CO", "es"), ("BR", "pt"), ("PT", "pt"),
    ("JP", "ja"), ("KR", "ko"), ("TR", "tr"), ("UA", "uk"), ("CZ", "cs"), ("SK", "sk"), ("HU", "hu"), ("RO", "ro"), ("GR", "el"), ("IL", "he"), ("VN", "vi"), ("TH", "th"), ("ID", "id"), ("CN", "zh"), ("TW", "zh"), ("RU", "ru"), ("BG", "bg"), ("HR", "hr"), ("SI", "sl"), ("EE", "et"), ("LV", "lv"), ("LT", "lt"),
];
/// From what the system says it speaks, like "sv-SE" or "zh-Hans-CN", the one you like best first.
fn local(tongues: &[String]) -> Vec<(&'static str, &'static str)> {
    let mut l: Vec<(&str, &str)> = vec![];
    for t in tongues {
        let mut parts = t.split(['-', '_']);
        let own = parts.next().unwrap_or("").to_lowercase();
        let land = parts.find(|p| p.len() == 2).and_then(|p| LANDS.iter().find(|l| l.0.eq_ignore_ascii_case(p))).map(|l| l.1);
        for w in [Some(own.as_str()), land].into_iter().flatten() {
            if let Some(f) = LOCAL.iter().find(|f| f.0.split(' ').any(|x| x == w)) && !l.contains(&(f.1, f.2)) { l.push((f.1, f.2)) }
        }
    }
    l.truncate(2);
    l
}
/// Everything that is used here, by name and address.
pub fn sources() -> Vec<(&'static str, &'static str)> {
    // A test says itself where it is, so that it goes the same way everywhere.
    let tongues = if cfg!(feature = "drive") { std::env::var("APHELION_TONGUES").map(|t| t.split(',').map(String::from).collect()).unwrap_or_default() } else { crate::plat::tongues() };
    LISTS.iter().map(|l| (l.0, l.2)).chain(local(&tongues)).collect()
}
/// What only uBlock Origin's own lists may do: put text of their choice into a page or its answers. From a list by others such lines are left out.
fn modest(text: &str) -> String {
    const STRONG: &[&str] = &["rpnt", "text-fetch", "text-xhr", "text-out", "argument", "set-any-local", "set-attr", "not-on", "suppress-native", "same-window"];
    let strong = |l: &str| l.split_once("+js(").is_some_and(|(_, c)| {
        let given = args(c.trim_end().trim_end_matches(')')).remove(0);
        given.starts_with("trusted-") || fix(c.trim_end().trim_end_matches(')')).is_some_and(|f| STRONG.iter().any(|s| f.starts_with(&format!("[\"{s}\""))))
    });
    text.lines().filter(|l| !strong(l)).flat_map(|l| [l, "\n"]).collect()
}

fn file(name: &str) -> std::path::PathBuf {
    crate::store::data_dir().join("lists").join(format!("{name}.txt"))
}

pub fn text(name: &str) -> Cow<'static, str> {
    let bundled = LISTS.iter().find(|l| l.0 == name).map_or("", |l| l.1);
    std::fs::read_to_string(file(name)).ok().filter(|t| sane(t, bundled) && !older(t, bundled)).map_or(Cow::Borrowed(bundled), Cow::Owned)
}
/// Where nothing new has come for a while, the one that came with a newer Aphelion counts, and not what was fetched long before it.
fn older(kept: &str, bundled: &str) -> bool { matches!((made(kept), made(bundled)), (Some(k), Some(b)) if k < b) }
/// When a list was last changed, as it says itself: "Mon, 28 Dec 2026 22:06:44 +0000" or "01 Jan 2027 15:56 UTC". Year, month, day, time.
fn made(text: &str) -> Option<(u16, usize, u8, &str)> {
    let line = text.lines().take(30).find_map(|l| l.strip_prefix("! Last modified:"))?;
    let w: Vec<&str> = line.split_whitespace().skip_while(|w| !w.starts_with(|c: char| c.is_ascii_digit())).collect();
    let [day, month, year, time, ..] = w[..] else { return None };
    let month = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"].iter().position(|m| month.starts_with(m))?;
    Some((year.parse().ok()?, month, day.parse().ok()?, time))
}

/// Whether a day is over since this one came. One that isn't there yet: always.
pub fn due(name: &str, now: i64) -> bool {
    let came = std::fs::metadata(file(name)).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok());
    came.is_none_or(|t| !(0..86400).contains(&(now - t.as_secs() as i64)))
}

/// A real filter list of about the usual size, not an error page or a cut-off download.
fn sane(new: &str, bundled: &str) -> bool {
    let head = new.get(..new.len().min(2000)).unwrap_or("");
    !head.contains("<html") && (new.starts_with('[') || new.starts_with('!')) && new.len() > bundled.len() / 3 && new.len() < 30_000_000
}

/// `texts` finds it from now on.
pub fn keep(name: &str, data: &[u8]) -> bool {
    let bundled = LISTS.iter().find(|l| l.0 == name).map_or("", |l| l.1);
    // Some begin with a sign that only says how they are written.
    let Ok(new) = std::str::from_utf8(data).map(|t| t.trim_start_matches('\u{feff}')) else { return false };
    let path = file(name);
    let tmp = path.with_extension("new");
    sane(new, bundled) && std::fs::create_dir_all(path.parent().unwrap()).is_ok() && std::fs::write(&tmp, new).is_ok() && std::fs::rename(tmp, path).is_ok()
}

/// Standard leaves what belongs to a site itself alone. Strict doesn't.
pub fn strict() -> bool { crate::app::pref("blocking") == "strict" }
/// Every list, without the parts that are meant for other browsers.
pub fn texts() -> Vec<String> { sources().iter().map(|l| { let t = ours(&text(l.0)); if LISTS.iter().any(|m| m.0 == l.0) { t } else { modest(&t) } }).chain([ours(OWN)]).collect() }

/// YouTube's videos have the time in their address until which they load. A rule of uBlock Origin's knows its traps by a time that can't be
/// real, and what can't be real today can be soon: every video from 15 January 2027 on would have been one. `now`: in seconds.
fn too_old(rule: &str, now: i64) -> bool {
    let Some(p) = rule.strip_prefix('/').filter(|r| r.contains(r"\/videoplayback\?expire=")).and_then(|r| r.rsplit_once("/$")).map(|r| r.0) else { return false };
    // An address is good for six hours, and these rules are in use for a day or two.
    regex::Regex::new(p).is_ok_and(|p| [0, 6, 24, 72].iter().any(|h| p.is_match(&format!("https://rr1---sn-a.googlevideo.com/videoplayback?expire={}&ei=a", now + h * 3600))))
}
/// Lists have parts for one browser only: "!#if env_firefox" … "!#else" … "!#endif".
fn ours(text: &str) -> String { ours_at(text, crate::store::now()) }
fn ours_at(text: &str, now: i64) -> String {
    let yes = |w: &str| {
        let (no, w) = w.strip_prefix('!').map_or((false, w), |w| (true, w));
        let is = match w.trim() { "true" | "ext_ublock" | "cap_user_stylesheet" => true, "env_chromium" => cfg!(windows), "env_safari" => !cfg!(windows), _ => false };
        is != no
    };
    let mut out = String::with_capacity(text.len());
    let mut open: Vec<bool> = vec![];
    for l in text.lines() {
        if let Some(c) = l.strip_prefix("!#if ") { open.push(c.split("||").any(|c| c.split("&&").all(|w| yes(w.trim())))) }
        else if l.starts_with("!#else") { if let Some(o) = open.last_mut() { *o = !*o } }
        else if l.starts_with("!#endif") { open.pop(); }
        else if !l.starts_with('!') && open.iter().all(|o| *o) && !too_old(l, now) { out.push_str(l); out.push('\n') }
    }
    out
}

// ── what is loaded instead ──

/// Harmless scripts under the names of the ones that are stopped, for sites that stand still without them.
const SCRIPTS: &str = include_str!("pages/stand/scripts.js");
const STANDS: &[(&[&str], &str, &[u8])] = &[
    (&["1x1.gif", "1x1-transparent.gif"], "image/gif", include_bytes!("pages/stand/1.gif")),
    (&["2x2.png", "2x2-transparent.png", "3x2.png", "3x2-transparent.png"], "image/png", include_bytes!("pages/stand/2.png")),
    (&["32x32.png", "32x32-transparent.png"], "image/png", include_bytes!("pages/stand/32.png")),
    (&["noopmp3-0.1s", "noop-0.1s.mp3", "blank-mp3"], "audio/mp3", include_bytes!("pages/stand/noop.mp3")),
    (&["noopmp4-1s", "noop-1s.mp4", "blank-mp4"], "video/mp4", include_bytes!("pages/stand/noop.mp4")),
    (&["nooptext", "noop.txt", "blank-text", "empty"], "text/plain", b""),
    (&["noopjson", "noop.json"], "application/json", b"{}"),
    (&["noopcss", "noop.css", "blank-css"], "text/css", b""),
    (&["noopframe", "noop.html", "blank-html"], "text/html", b"<!doctype html>"),
    (&["noopvmap-1.0", "noop-vmap1.xml", "noop-vmap1.0.xml"], "text/xml", br#"<vmap:VMAP xmlns:vmap="http://www.iab.net/videosuite/vmap" version="1.0"></vmap:VMAP>"#),
    (&["noopvast-2.0", "noop-vast2.xml", "noopvast-3.0", "noop-vast3.xml", "noopvast-4.0", "noop-vast4.xml"], "text/xml", br#"<VAST version="4.0"></VAST>"#),
];
fn scripts() -> impl Iterator<Item = (Vec<&'static str>, &'static str)> {
    SCRIPTS.split("//= ").skip(1).map(|s| { let (names, js) = s.split_once('\n').unwrap_or((s, "")); (names.split(' ').collect(), js.trim()) })
}
/// What stands in for `name`: its kind and what is in it.
fn stand(name: &str) -> Option<(&'static str, &'static [u8])> {
    STANDS.iter().find(|s| s.0.contains(&name)).map(|s| (s.1, s.2)).or_else(|| scripts().find(|s| s.0.contains(&name)).map(|s| ("application/javascript", s.1.as_bytes())))
}
/// The same as an address, which is how WebKit takes it.
#[cfg_attr(windows, allow(dead_code))]
pub fn stand_in(name: &str) -> Option<String> {
    let (kind, body) = stand(name)?;
    Some(format!("data:{};base64,{}", kind.replace("application/javascript", "text/javascript"), BASE64_STANDARD.encode(body)))
}

// ── what a page is told ──

/// Reads the lists, or the finished result of last time. `all`: also what may load, for where WebKit doesn't do that.
pub fn load(texts: &[String], all: bool) -> Engine {
    let dir = crate::store::data_dir().join("lists");
    let name = format!("ready-{}-{}.bin", version(&texts.concat()), crate::pages::VERSION);
    let mut e = Engine::default();
    if !std::fs::read(dir.join(&name)).is_ok_and(|d| e.deserialize(&d).is_ok()) {
        e = read(texts, all);
        let _ = std::fs::create_dir_all(&dir);
        for old in std::fs::read_dir(&dir).into_iter().flatten().flatten().filter(|f| f.file_name().to_string_lossy().starts_with("ready-")) { let _ = std::fs::remove_file(old.path()); }
        // An agent's Aphelion may do the same at this moment.
        let tmp = dir.join(format!("new-{}.bin", std::process::id()));
        if std::fs::write(&tmp, e.serialize()).is_ok() { let _ = std::fs::rename(tmp, dir.join(name)); }
    }
    #[cfg(any(windows, test))]
    if all { e.use_resources(resources()) }
    e
}
fn read(texts: &[String], all: bool) -> Engine {
    let mut set = FilterSet::new(false);
    for t in texts {
        // The fixes go another way, see below.
        let mine: String = t.lines().filter(|l| !l.contains("#+js") && (all || is_look(l) || ["generichide", "ghide", "elemhide", "ehide"].iter().any(|o| l.contains(o)))).flat_map(|l| [l, "\n"]).collect();
        set.add_filter_list(mine, ParseOptions::default());
    }
    Engine::new_with_filter_set(set)
}
/// About what is on a page, not about requests.
pub fn is_look(l: &str) -> bool {
    l.match_indices('#').any(|(i, _)| { let r = l[i + 1..].trim_start_matches(['@', '?', '$', '%', '^']); r.starts_with('#') && r.len() + 6 > l[i + 1..].len() })
}

/// Sites that bring their ads themselves. They are hidden in Standard as well, and nothing but the small fixes below stops them.
const ALWAYS: &[&str] = &["youtube.com"];
/// How far "Fix this page" has to go on a site until ads are no longer hidden there and the small fixes are left out. The first step says that
/// ads are still blocked. On YouTube that is only true as long as these stay.
pub fn until(host: &str) -> u8 { if ALWAYS.contains(&crate::net::site(host)) { crate::net::FIX_MAX } else { 1 } }
/// The sites that get none of the small fixes: where blocking is off, and where "Fix this page" went far enough.
pub fn bare(fixed: Vec<(String, u8)>, open: Vec<String>) -> Vec<String> { fixed.into_iter().filter(|f| f.1 >= until(&f.0)).map(|f| f.0).chain(open).collect() }
/// What a page is told when it asks what to hide, and the names it has to leave alone.
pub fn look(e: &Engine, url: &str, strict: bool) -> (Value, HashSet<String>) {
    let host = crate::store::host_of(url);
    let r = e.url_cosmetic_resources(url);
    let site = crate::net::site(&host);
    let acts: Vec<Value> = r.procedural_actions.iter().filter_map(|a| serde_json::from_str(a).ok()).collect();
    // A rule that names this very site was written while looking at it, and means exactly that box. The ones for every site are guesses.
    let general: HashSet<String> = e.url_cosmetic_resources("https://nobody.invalid/").hide_selectors.into_iter().collect();
    let (css, sure): (Vec<_>, Vec<_>) = r.hide_selectors.into_iter().partition(|s| general.contains(s));
    (json!({"css": css, "sure": sure, "acts": acts, "more": !r.generichide, "strict": strict || ALWAYS.contains(&site), "site": site}), r.exceptions)
}
/// The page uses these names. Which of them belong to ads?
pub fn more(e: &Engine, names: &str, not: &HashSet<String>) -> Option<Value> {
    let (classes, ids) = serde_json::from_str::<(Vec<String>, Vec<String>)>(names).ok()?;
    let l = e.hidden_class_id_selectors(classes, ids, not);
    (!l.is_empty()).then(|| json!({"css": l}))
}

/// What happens to a request.
#[cfg(any(windows, test))]
#[derive(Debug, PartialEq)]
pub enum Does { Load, Stop, Swap(&'static str, &'static [u8]) }
#[cfg(any(windows, test))]
fn resources() -> Vec<Resource> {
    // Only the name is in it, so that nothing is packed and unpacked for every request.
    let one = |names: &[&str]| Resource { name: names[0].into(), aliases: names[1..].iter().map(|n| n.to_string()).collect(), kind: ResourceType::Mime(MimeType::TextPlain), content: BASE64_STANDARD.encode(names[0]), dependencies: vec![], permission: Default::default() };
    STANDS.iter().map(|s| one(s.0)).chain(scripts().map(|s| one(&s.0))).collect()
}
#[cfg(any(windows, test))]
pub fn check(e: &Engine, url: &str, page: &str, kind: &str, strict: bool) -> Does {
    let Ok(r) = Request::new(url, page, kind, "get") else { return Does::Load };
    if !strict && crate::net::site(&crate::store::host_of(url)) == crate::net::site(&crate::store::host_of(page)) { return Does::Load }
    let b = e.check_network_request(&r);
    if !b.should_block() { return Does::Load }
    let name = b.redirect.as_deref().and_then(|u| u.split_once(";base64,")).and_then(|u| BASE64_STANDARD.decode(u.1).ok()).and_then(|n| String::from_utf8(n).ok());
    name.and_then(|n| stand(&n)).map_or(Does::Stop, |(kind, body)| Does::Swap(kind, body))
}

// ── small fixes for single sites ──

/// The names a fix goes by in the lists. The first is what it is called in fixes.js.
const FIXES: &[&[&str]] = &[
    &["aopr", "abort-on-property-read"], &["aopw", "abort-on-property-write"], &["acs", "acis", "abort-current-script", "abort-current-inline-script"], &["aost", "abort-on-stack-trace"],
    &["set", "set-constant", "trusted-set", "trusted-set-constant"], &["nostif", "no-setTimeout-if", "prevent-setTimeout", "setTimeout-defuser"], &["nosiif", "no-setInterval-if", "prevent-setInterval"],
    &["nano-stb", "nano-setTimeout-booster", "adjust-setTimeout"], &["nano-sib", "nano-setInterval-booster", "adjust-setInterval"], &["aeld", "addEventListener-defuser", "prevent-addEventListener"],
    &["nowoif", "no-window-open-if", "window.open-defuser", "prevent-window-open"], &["no-xhr-if", "prevent-xhr", "trusted-prevent-xhr"], &["no-fetch-if", "prevent-fetch", "trusted-prevent-fetch"],
    &["json-prune"], &["json-prune-fetch-response"], &["json-prune-xhr-response"], &["noeval", "silent-noeval"], &["noeval-if", "prevent-eval-if"], &["nowebrtc"],
    &["ra", "remove-attr"], &["rc", "remove-class"], &["rmnt", "remove-node-text"], &["rpnt", "replace-node-text", "trusted-rpnt", "trusted-replace-node-text"],
    &["set-cookie"], &["set-local-storage-item"], &["remove-cookie", "cookie-remover"], &["refresh-defuser", "prevent-refresh"],
    // These go through what a page reads and writes, by path or by its text. YouTube and Facebook need them.
    &["json-edit", "trusted-json-edit"], &["edit-in", "edit-inbound-object", "trusted-edit-inbound-object"], &["edit-out", "edit-outbound-object", "trusted-edit-outbound-object"],
    &["json-edit-fetch-response", "trusted-json-edit-fetch-response"], &["json-edit-xhr-response", "trusted-json-edit-xhr-response"], &["jsonl-edit-fetch-response", "trusted-jsonl-edit-fetch-response"], &["jsonl-edit-xhr-response", "trusted-jsonl-edit-xhr-response"],
    &["text-fetch", "trusted-rpfr", "trusted-replace-fetch-response"], &["text-xhr", "trusted-replace-xhr-response"], &["text-out", "trusted-replace-outbound-text"], &["argument", "trusted-replace-argument"],
    &["set-any-local", "trusted-set-local-storage-item"], &["set-session-storage-item"], &["set-cookie-reload"], &["set-attr", "trusted-set-attr"], &["href-sanitizer"], &["disable-newtab-links"],
    &["norafif", "no-requestAnimationFrame-if", "prevent-requestAnimationFrame"], &["not-on", "trusted-override-element-method"],
    &["suppress-native", "trusted-suppress-native-method"], &["same-window", "trusted-prevent-dom-bypass"], &["nofab", "nobab", "fuckadblock.js-3.2.0"], &["popads", "popads-dummy", "popads.net", "popads.net.js"],
];
/// What stands between the commas. One that is written as "\\," doesn't end anything, and neither does one between quotes.
fn args(call: &str) -> Vec<String> {
    let (mut l, mut rest) = (vec![], call);
    loop {
        rest = rest.trim_start();
        // In quotes: up to the next one like it, if a comma or the end comes after it.
        let quoted = rest.chars().next().filter(|c| "\"'`".contains(*c)).and_then(|q| {
            let end = rest.char_indices().skip(1).find(|(i, c)| *c == q && !rest[..*i].ends_with('\\'))?.0;
            let after = rest[end + 1..].trim_start();
            (after.is_empty() || after.starts_with(',')).then(|| (rest[1..end].replace(&format!("\\{q}"), &q.to_string()), after))
        });
        let (one, after) = quoted.unwrap_or_else(|| {
            let end = rest.char_indices().find(|(i, c)| *c == ',' && !rest[..*i].ends_with('\\')).map_or(rest.len(), |p| p.0);
            (rest[..end].trim_end().into(), &rest[end..])
        });
        l.push(one.replace("\\,", ","));
        match after.strip_prefix(',') { Some(r) => rest = r, None => return l }
    }
}
/// One fix as the page's half reads it: its name and what it is given.
fn fix(call: &str) -> Option<String> {
    let mut l = args(call);
    let name = l[0].strip_suffix(".js").filter(|n| *n != "popads.net").unwrap_or(&l[0]);
    l[0] = FIXES.iter().find(|f| f.contains(&name) || f.contains(&&*l[0]))?[0].into();
    serde_json::to_string(&l).ok()
}
/// All of them with the sites that need them, as the two texts fixes.js looks things up in.
fn fixes(texts: &[impl AsRef<str>]) -> (String, String) {
    let (mut calls, mut at, mut sites): (Vec<String>, HashMap<String, usize>, HashMap<String, Vec<String>>) = Default::default();
    for l in texts.iter().flat_map(|t| t.as_ref().lines()) {
        let Some((places, call, not)) = l.split_once("#@#+js(").map(|p| (p.0, p.1, true)).or_else(|| l.split_once("##+js(").map(|p| (p.0, p.1, false))) else { continue };
        let Some(call) = call.trim_end().strip_suffix(')') else { continue };
        let id = if not && call.is_empty() { "*".into() } else {
            let Some(c) = fix(call) else { continue };
            at.entry(c.clone()).or_insert_with(|| { calls.push(c); calls.len() - 1 }).to_string()
        };
        // A place can be a pattern, and those have commas of their own.
        if places.contains('/') || places.is_empty() { continue }
        for p in places.split(',') {
            let (off, p) = p.trim().strip_prefix('~').map_or((not, p.trim()), |p| (!not, p));
            let p = if p.is_ascii() { p.to_lowercase() } else { url::Host::parse(p).map(|h| h.to_string()).unwrap_or_default() };
            if !p.is_empty() { sites.entry(p).or_default().push(format!("{}{id}", if off { "-" } else { "" })) }
        }
    }
    let mut l: Vec<_> = sites.into_iter().map(|(s, c)| format!("{s} {}", c.join(" "))).collect();
    l.sort();
    (format!("\n{}\n", l.join("\n")), calls.join("\n"))
}
/// The script that brings them into a page. `%NOT%` is where the sites go that have blocking turned off.
pub fn fixes_js(texts: &[impl AsRef<str>]) -> String {
    let (sites, calls) = fixes(texts);
    let own = |n: &str| stand(n).map(|s| String::from_utf8_lossy(s.1).into_owned()).unwrap_or_default();
    let quote = |s: &str| Value::from(s).to_string().replace('<', "\\u003c").replace('\u{2028}', "\\u2028").replace('\u{2029}', "\\u2029");
    include_str!("pages/fixes.js").replace("%JSONPATH%", include_str!("pages/jsonpath.js")).replace("%NOFAB%", &own("nofab.js")).replace("%POPADS%", &own("popads.js")).replace("%SITES%", &quote(&sites)).replace("%RULES%", &quote(&calls))
}

/// Changes whenever the lists do, so WebKit's compiled copy is reused until then.
pub fn version(text: &str) -> String {
    let h = text.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    format!("{h:x}")
}

/// Domains that are blocked outright, for counting. WebKit doesn't report what it blocked, so Aphelion
/// counts failed loads from these domains: a real number, but on the low side.
pub fn hosts() -> HashSet<String> {
    let texts: Vec<_> = sources().iter().map(|l| text(l.0)).collect();
    texts
        .iter()
        .flat_map(|t| t.lines())
        .filter_map(|l| l.strip_prefix("||"))
        .filter_map(|l| l.split_once('^'))
        .filter(|(h, rest)| !h.contains(['/', '*']) && (rest.is_empty() || rest == &"$third-party"))
        .map(|(h, _)| h.to_string())
        .collect()
}

pub fn is_blocked(hosts: &HashSet<String>, host: &str) -> bool {
    let mut h = host;
    loop {
        if hosts.contains(h) {
            return true;
        }
        match h.split_once('.') {
            Some((_, rest)) => h = rest,
            None => return false,
        }
    }
}

#[cfg(test)]
pub fn texts_bundled() -> Vec<String> { LISTS.iter().map(|l| l.1).chain([OWN]).map(ours).collect() }
#[cfg(test)]
pub fn engine_for(texts: &[String]) -> Engine { let mut e = read(texts, true); e.use_resources(resources()); e }

#[cfg(test)]
mod tests {
    use super::*;
    use super::{engine_for as engine, texts_bundled as all};

    #[test]
    fn refuses_broken_updates() {
        for (name, b, _) in LISTS {
            assert!(sane(b, b), "{name}");
            assert!(!sane(&b[..b.floor_char_boundary(b.len() / 4)], b), "{name}");
        }
        assert!(!sane("<!doctype html><html>", "!"));
    }
    /// One click on "Fix this page" let every ad on YouTube through, for good, and said that ads are still blocked.
    #[test]
    fn fixing_youtube_keeps_its_blocker() {
        let l = |f: &[(&str, u8)], o: &[&str]| bare(f.iter().map(|f| (f.0.into(), f.1)).collect(), o.iter().map(|o| o.to_string()).collect());
        assert_eq!(l(&[("youtube.com", 1), ("m.youtube.com", 1), ("news.se", 1)], &[]), ["news.se"]);
        assert_eq!(l(&[("youtube.com", 2), ("news.se", 2)], &["shop.se"]), ["youtube.com", "news.se", "shop.se"]);
        assert_eq!(l(&[], &["youtube.com"]), ["youtube.com"]);
        assert_eq!((until("www.youtube.com"), until("notyoutube.com"), until("")), (2, 1, 1));
    }
    /// A list that was fetched long ago used to win over the one in a newer Aphelion.
    #[test]
    fn the_newest_list_counts() {
        let l = |d: &str| format!("! Title: a\n! Last modified: {d}\n||a.com^\n");
        assert!(older(&l("Mon, 21 Dec 2026 19:44:29 +0000"), &l("Mon, 28 Dec 2026 22:06:44 +0000")));
        assert!(older(&l("31 Dec 2026 23:59 UTC"), &l("01 Jan 2027 00:00 UTC")));
        assert!(!older(&l("Fri, 01 Jan 2027 13:12:47 +0000"), &l("Mon, 28 Dec 2026 22:06:44 +0000")));
        assert!(!older(&l("01 Jan 2027 15:56 UTC"), &l("01 Jan 2027 15:56 UTC")));
        // One that doesn't say when it was made is newer than nothing.
        assert!(!older("! Title: a\n", &l("01 Jan 2027 15:56 UTC")) && !older(&l("01 Jan 2027 15:56 UTC"), "") && !older(&l("yesterday"), &l("01 Jan 2027 15:56 UTC")));
        for (name, t, _) in LISTS.iter().filter(|l| ["ads", "trackers", "extra", "quick", "unbreak"].contains(&l.0)) { assert!(made(t).is_some_and(|m| m.0 > 2025), "{name}") }
    }
    /// What keeps ads away on YouTube has to be read, or nobody notices until somebody sees one.
    #[test]
    fn reads_all_of_youtubes_fixes() {
        let all = texts_bundled();
        let mine = |l: &&str| l.split_once("##+js(").is_some_and(|(p, _)| p.split(',').any(|p| ["www.youtube.com", "youtube.com"].contains(&p)));
        let lines: Vec<&str> = all.iter().flat_map(|t| t.lines()).filter(mine).collect();
        assert!(lines.len() > 25, "{}", lines.len());
        // The one for videos in the background belongs to Brave.
        for l in lines { let call = l.split_once("##+js(").unwrap().1.trim_end().trim_end_matches(')'); assert!(call.starts_with("brave-") || fix(call).is_some(), "{l}") }
        assert!(all.iter().any(|t| t.contains("adPlacements|adSlots|playerAds") && t.contains("get_watch")));
    }
    #[test]
    fn lists_for_where_you_are() {
        let l = |t: &str| local(&t.split(',').map(String::from).collect::<Vec<_>>()).iter().map(|l| l.0).collect::<Vec<_>>();
        assert_eq!(l("sv-SE,en-SE"), ["swedish"]);
        assert_eq!(l("en-SE"), ["swedish"]);
        assert_eq!(l("en-US,en-GB"), [""; 0]);
        assert_eq!(l("zh-Hans-CN"), ["chinese"]);
        assert_eq!(l("de-DE,fr-FR,it-IT"), ["german", "french"]);
        assert_eq!(l("pt_BR,,x"), ["portuguese"]);
        for (w, name, url) in LOCAL { assert!(url.starts_with("https://") && !w.is_empty() && !LISTS.iter().any(|l| l.0 == *name) && LOCAL.iter().filter(|o| o.1 == *name).count() == 1, "{name}") }
        for (_, w) in LANDS { assert!(LOCAL.iter().any(|f| f.0.split(' ').any(|x| x == *w)), "{w}") }
    }
    /// A list by others can hide and stop things, but it can't write into a page.
    #[test]
    fn others_stay_modest() {
        let t = "a.se##.ad\na.se##+js(set, x, true)\na.se##+js(rpnt, script, a, b)\na.se##+js(trusted-set-cookie, a, b)\na.se##+js('trusted-replace-argument', a)\na.se##+js(argument, a)\na.se##+js(set-attr, a, onclick, b)\na.se#@#+js()\n||ad.se^\n";
        assert_eq!(modest(t), "a.se##.ad\na.se##+js(set, x, true)\na.se#@#+js()\n||ad.se^\n");
    }
    /// Rules that look at the words in a box, or go up from it, only exist while the list reader checks selectors (`css-validation` in
    /// Cargo.toml). Without it they were taken for plain ones no engine can read, and nothing said so.
    #[test]
    fn reads_rules_about_words() {
        let e = engine_for(&texts_bundled());
        let (l, _) = look(&e, "https://www.youtube.com/watch?v=abc", false);
        let has = |l: &Value, t: &str| l["acts"].as_array().unwrap().iter().any(|a| a.to_string().contains(t));
        assert!(has(&l, "Experiencing interruptions?"), "{l}");
        // Aphelion's own rule, for the same words in every language YouTube has.
        for w in ["Film nie odtwarza się płynnie", "Upplever du störningar", "Kommt es zu Unterbrechungen", "El video se interrumpe", "再生が中断されていますか", "هل ينقطع التشغيل", "Problème d.interruptions"] { assert!(has(&l, w), "{w}") }
        // None of them is among the plain ones, where it would be lost.
        for u in ["https://www.youtube.com/", "https://www.reddit.com/", "https://www.facebook.com/", "https://www.google.com/search?q=a", "https://www.linkedin.com/feed/"] {
            let (l, _) = look(&e, u, false);
            // Inside another one they stay unread, and the page leaves them out.
            for s in l["css"].as_array().unwrap().iter().chain(l["sure"].as_array().unwrap()) { let s = s.as_str().unwrap().split(":has(").next().unwrap(); assert!(![":has-text(", ":upward(", ":matches-css", ":matches-path(", ":matches-attr(", ":xpath(", ":min-text-length("].iter().any(|k| s.contains(k)), "{u} {s}") }
        }
    }
    /// The traps are stopped as long as real addresses look different, and no video ever is.
    #[test]
    fn videos_never_count_as_traps() {
        let at = |t: i64| format!("https://rr3---sn-abc.googlevideo.com/videoplayback?expire={t}&ei=abc&itag=137&source=youtube");
        let stops = |now: i64, t: i64| check(&engine(&LISTS.iter().filter(|l| l.0 == "quick").map(|l| ours_at(l.1, now)).collect::<Vec<_>>()), &at(t), "https://www.youtube.com/watch?v=abc", "xmlhttprequest", true) != Does::Load;
        for now in [1798761600, 1799999000, 1800000000, 1812345678, 1900000000] { for h in [1, 6, 24] { assert!(!stops(now, now + h * 3600), "{now} {h}") } }
        assert!(stops(1798761600, 1234567890));
        assert!(!too_old("||ads.com^", 1) && !too_old(r"/\/videoplayback\?expire=(/$xhr", 1) && !too_old("/ads/$xhr", 1));
    }
    #[test]
    fn knows_ad_hosts() {
        let h = hosts();
        assert!(is_blocked(&h, "securepubads.g.doubleclick.net"));
        assert!(!is_blocked(&h, "github.com"));
    }
    /// Aphelion's own rules for ad servers: stopped from another site, left alone on their own, and the stand-ins stay.
    #[test]
    fn stops_ad_servers_of_its_own() {
        let e = engine(&all());
        for h in ["adservice.google.com", "ads-api.tiktok.com", "auction.unityads.unity3d.com", "adtech.yahooinc.com", "an.facebook.com", "data.ads.oppomobile.com", "iadsdk.apple.com", "google-analytics.com", "ssl.google-analytics.com"] {
            assert!(check(&e, &format!("https://{h}/"), "https://example.com/", "xmlhttprequest", false) == Does::Stop, "{h}");
        }
        assert!(check(&e, "https://ads.tiktok.com/app.js", "https://ads.tiktok.com/", "script", false) == Does::Load);
        for u in ["www.google-analytics.com/analytics.js", "www.google-analytics.com/ga.js", "www.googletagmanager.com/gtm.js?id=a", "www.googletagmanager.com/gtag/js?id=a"] { assert!(matches!(check(&e, &format!("https://{u}"), "https://example.com/", "script", false), Does::Swap(..)), "{u}") }
        for u in ["https://www.youtube.com/youtubei/v1/player", "https://www.tiktok.com/api/item", "https://www.apple.com/a.js"] { assert!(check(&e, u, "https://example.com/", "xmlhttprequest", false) == Does::Load, "{u}") }
    }
    #[test]
    fn leaves_out_other_browsers() {
        let t = "a\n!#if env_firefox\nb\n!#else\nc\n!#endif\n!#if !ext_ubol\nd\n!#if env_mobile\ne\n!#endif\n!#endif\n!#if env_firefox || ext_ublock\nf\n!#endif\n! g\n!#if cap_html_filtering && ext_ublock\nh\n!#endif";
        assert_eq!(ours(t), "a\nc\nd\nf\n");
        for (name, t, _) in LISTS { assert_eq!(t.matches("!#if").count(), t.matches("!#endif").count(), "{name}") }
    }
    /// What used to go wrong on Google: 14 000 rules for any site ran there although the lists say not to.
    #[test]
    fn google_keeps_its_results() {
        let e = engine(&all());
        for u in ["https://www.google.com/search?q=pizza", "https://www.google.se/search?q=pizza&udm=2", "https://www.google.co.uk/search?q=shoes&tbm=shop", "https://www.google.de/search?q=x"] {
            let (l, _) = look(&e, u, false);
            assert_eq!(l["more"], false, "{u}");
            let css: Vec<_> = l["css"].as_array().unwrap().iter().chain(l["sure"].as_array().unwrap()).map(|c| c.as_str().unwrap()).collect();
            println!("{u}: {} boxes, {} steps", css.len(), l["acts"].as_array().unwrap().len());
            assert!(css.len() < 200, "{u}: {}", css.len());
            for s in ["#search", "#rso", "#center_col", ".g", "[data-hveid]"] { assert!(!css.contains(&s), "{u} {s}") }
        }
        // Any other site does get them.
        assert_eq!(look(&e, "https://example.com/", false).0["more"], true);
    }
    /// "site#@#.x" means: leave .x alone there. It was read as: hide .x everywhere else.
    #[test]
    fn an_exception_hides_nothing() {
        let e = engine(&["example.com#@#.eyecatcher\n##.ad-box\nshop.com#@#.ad-box\nnews.com##.promo".into()]);
        let ask = |u: &str| { let (l, not) = look(&e, u, true); let m = more(&e, r#"[["eyecatcher","ad-box"],[]]"#, &not); (l["css"].clone(), m) };
        assert_eq!(ask("https://other.org/"), (json!([]), Some(json!({"css": [".ad-box"]}))));
        assert_eq!(ask("https://shop.com/"), (json!([]), None));
        // A rule for this very site counts whatever is in the box, so it goes separately.
        assert_eq!(look(&e, "https://www.news.com/a", false).0["sure"], json!([".promo"]));
        assert_eq!(ask("https://www.news.com/a").0, json!([]));
        assert_eq!(look(&e, "https://other.org/", false).0["sure"], json!([]));
    }
    #[test]
    fn stops_swaps_and_leaves() {
        let e = engine(&all());
        let go = |u: &str, p: &str, k: &str, strict: bool| check(&e, u, p, k, strict);
        assert_eq!(go("https://securepubads.g.doubleclick.net/tag/js/other.js", "https://www.example.com/", "script", false), Does::Stop);
        assert_eq!(go("https://www.google.com/logos/doodles/2026/x.png", "https://www.google.com/", "image", true), Does::Load);
        assert_eq!(go("https://www.google.com/log?x=1", "https://www.google.com/", "ping", true), Does::Stop);
        // The site's own: Standard lets it be.
        assert_eq!(go("https://www.google.com/log?x=1", "https://www.google.com/", "ping", false), Does::Load);
        let own = engine(&["||ads.net^$script,redirect=noopjs\n||t.net^\n*$script,redirect-rule=googletagservices_gpt.js,domain=a.com\n@@||t.net/ok$script".into()]);
        assert!(matches!(check(&own, "https://ads.net/a.js", "https://b.com/", "script", false), Does::Swap("application/javascript", b) if b == b"(()=>{})()"));
        assert_eq!(check(&own, "https://t.net/a.js", "https://b.com/", "script", false), Does::Stop);
        assert!(matches!(check(&own, "https://t.net/a.js", "https://a.com/", "script", false), Does::Swap(..)));
        assert_eq!(check(&own, "https://t.net/ok.js", "https://b.com/", "script", false), Does::Load);
        assert_eq!(check(&own, "https://fine.net/a.js", "https://a.com/", "script", false), Does::Load);
    }
    /// The 20 companies in the ad blocker test on the website. None of their files may ever arrive: each one is stopped, or answered by Aphelion itself with an empty one.
    #[test]
    fn the_test_on_the_website_lets_nobody_through() {
        let e = engine(&all());
        for u in ["https://pagead2.googlesyndication.com/pagead/js/adsbygoogle.js", "https://securepubads.g.doubleclick.net/tag/js/gpt.js", "https://c.amazon-adsystem.com/aax2/apstag.js", "https://static.criteo.net/js/ld/publishertag.js", "https://cdn.taboola.com/libtrc/loader.js", "https://widgets.outbrain.com/outbrain.js", "https://s.adroll.com/j/roundtrip.js", "https://acdn.adnxs.com/ast/ast.js", "https://contextual.media.net/dmedianet.js", "https://www.google-analytics.com/analytics.js", "https://www.googletagmanager.com/gtag/js?id=G-TEST", "https://connect.facebook.net/en_US/fbevents.js", "https://analytics.tiktok.com/i18n/pixel/events.js", "https://static.ads-twitter.com/uwt.js", "https://snap.licdn.com/li.lms-analytics/insight.min.js", "https://sc-static.net/scevent.min.js", "https://s.pinimg.com/ct/core.js", "https://bat.bing.com/bat.js", "https://static.hotjar.com/c/hotjar-1.js", "https://sb.scorecardresearch.com/beacon.js", "https://c.amazon-adsystem.com/bao-csm/aps-comm/aps_csm.js"] {
            let d = check(&e, &format!("{u}{}t=1", if u.contains('?') { '&' } else { '?' }), "https://aphelionbrowser.com/ad-blocker-test", "script", false);
            println!("{} {u}", match d { Does::Load => "arrives", Does::Stop => "stopped", Does::Swap(..) => "answered by Aphelion" });
            assert_ne!(d, Does::Load, "{u}");
        }
    }
    #[test]
    fn every_stand_in_is_there() {
        let mut missing: HashMap<String, usize> = HashMap::new();
        for t in all() {
            for o in t.lines().filter(|l| !l.contains('#')).filter_map(|l| l.rsplit_once('$')).flat_map(|p| p.1.split(',')) {
                let Some((k, n)) = o.split_once('=') else { continue };
                if !["redirect", "redirect-rule", "rewrite"].contains(&k) { continue }
                let n = n.strip_prefix("abp-resource:").unwrap_or(n);
                let n = n.rsplit_once(':').filter(|p| p.1.parse::<i32>().is_ok()).map_or(n, |p| p.0);
                if stand(n).is_none() && n != "none" { *missing.entry(n.into()).or_default() += 1 }
            }
        }
        println!("no stand-in for {missing:?}");
        assert!(missing.values().sum::<usize>() < 8, "{missing:?}");
        for s in STANDS { for n in s.0 { assert!(stand_in(n).unwrap().starts_with("data:")) } }
    }
    #[test]
    fn reads_the_fixes() {
        assert_eq!(fix("set, a.b, 'x'").unwrap(), r#"["set","a.b","x"]"#);
        assert_eq!(fix("abort-on-property-read.js, a").unwrap(), r#"["aopr","a"]"#);
        assert_eq!(fix(r"nostif, /a{1\,2}/, 500").unwrap(), r#"["nostif","/a{1,2}/","500"]"#);
        assert_eq!(fix("something-new, a"), None);
        assert_eq!(fix(r#"json-edit, ..node[?.a=="B"], matches, '/^.{1000,}/'"#).unwrap(), r#"["json-edit","..node[?.a==\"B\"]","matches","/^.{1000,}/"]"#);
        assert_eq!(fix(r#"trusted-rpfr, '"adSlots"', '"no_ads"', player?"#).unwrap(), r#"["text-fetch","\"adSlots\"","\"no_ads\"","player?"]"#);
        assert_eq!(fix(r#"rmnt, script, 'window,"fetch"'"#).unwrap(), r#"["rmnt","script","window,\"fetch\""]"#);
        assert_eq!(fix("nostif, 'a' + 'b', 5").unwrap(), r#"["nostif","'a' + 'b'","5"]"#);
        assert_eq!(fix("rmnt, script, ").unwrap(), r#"["rmnt","script",""]"#);
        let (sites, calls) = fixes(&["a.com,b.*##+js(set, x, true)\na.com##+js(nowoif)\nb.com#@#+js(set, x, true)\nc.com#@#+js()"]);
        assert_eq!((sites.as_str(), calls.as_str()), ("\na.com 0 1\nb.* 0\nb.com -0\nc.com -*\n", "[\"set\",\"x\",\"true\"]\n[\"nowoif\"]"));
        let all = all();
        let lines: usize = all.iter().flat_map(|t| t.lines()).filter(|l| l.contains("##+js(")).count();
        let known = all.iter().flat_map(|t| t.lines()).filter_map(|l| l.split_once("##+js(")).filter(|l| fix(l.1.trim_end_matches(')')).is_some()).count();
        println!("fixes: {known} of {lines}, {} KB", fixes_js(&all).len() / 1024);
        assert!(known * 100 >= lines * 90, "{known} of {lines}");
    }
}
