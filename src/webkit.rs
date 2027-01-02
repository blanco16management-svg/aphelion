//! Filter lists → WebKit's content rules. WebKit reads a list from the top, and an exception only undoes what stands
//! before it in the same list. So every list that is made here ends with all exceptions there are.
use crate::block::is_look;
use std::collections::HashSet;

/// How many lists the rules are divided over. WebKit prepares them side by side.
pub const PARTS: usize = 2;
/// WebKit refuses a list with more than 150 000 rules.
const MAX: usize = 145_000;
/// Another number whenever this file makes other rules from the same lists, so nobody keeps the old ones.
pub const VERSION: u32 = 1;

// What a request is for.
const SCRIPT: u16 = 1;
const IMAGE: u16 = 1 << 1;
const STYLE: u16 = 1 << 2;
const FONT: u16 = 1 << 3;
const MEDIA: u16 = 1 << 4;
const FETCH: u16 = 1 << 5;
const PING: u16 = 1 << 6;
const SOCKET: u16 = 1 << 7;
const OTHER: u16 = 1 << 8;
const FRAME: u16 = 1 << 9;
/// Everything a rule without a kind is about.
const ALL: u16 = (1 << 10) - 1;
/// The page itself.
const PAGE: u16 = 1 << 10;
/// WebKit has no such kind, or Aphelion does this elsewhere.
const NONE: u16 = 1 << 11;
const KINDS: [(u16, &str); 10] = [(SCRIPT, "script"), (IMAGE, "image"), (STYLE, "style-sheet"), (FONT, "font"), (MEDIA, "media"), (FETCH, "fetch"), (PING, "ping"), (SOCKET, "websocket"), (OTHER, "other"), (FRAME, "document")];

/// One line of a list that is about requests.
#[derive(Clone, Default, Debug, PartialEq, Eq, Hash)]
struct Rule {
    allow: bool,
    important: bool,
    what: String,
    kinds: u16,
    third: Option<bool>,
    /// Only on these sites, and not on these.
    on: Vec<String>,
    off: Vec<String>,
    /// Not when the request goes to one of these.
    spare: Vec<String>,
    case: bool,
    /// The harmless script to load instead, and whether that is all this rule does.
    swap: Option<String>,
    only_swap: bool,
}

fn kind(o: &str) -> Option<u16> {
    Some(match o {
        "script" => SCRIPT, "image" => IMAGE, "stylesheet" | "css" => STYLE, "font" => FONT, "media" => MEDIA, "xmlhttprequest" | "xhr" => FETCH, "ping" | "beacon" => PING, "websocket" => SOCKET, "other" => OTHER, "subdocument" | "frame" => FRAME,
        "document" | "doc" => PAGE, "popup" | "popunder" | "object" | "inline-script" | "inline-font" | "webrtc" => NONE,
        _ => return None,
    })
}
/// Options with a meaning of their own here, or a rule Aphelion leaves out because of them.
const NAMED: [&str; 38] = ["third-party", "3p", "first-party", "1p", "strict1p", "strict3p", "domain", "from", "to", "denyallow", "important", "badfilter", "match-case", "redirect", "redirect-rule", "rewrite", "all", "generichide", "ghide", "specifichide", "shide", "elemhide", "ehide", "genericblock", "csp", "removeparam", "replace", "header", "permissions", "uritransform", "urlskip", "method", "cname", "ipaddress", "tag", "empty", "mp4", "_"];
fn known(o: &str) -> bool { let n = o.trim_start_matches('~').split('=').next().unwrap_or(""); kind(n).is_some() || NAMED.contains(&n) }

/// Where the address ends and the options begin. A `$` can also be part of the address.
fn parts(l: &str) -> (&str, &str) {
    l.match_indices('$').find(|(i, _)| l[i + 1..].split(',').next().is_some_and(known)).map_or((l, ""), |(i, _)| (&l[..i], &l[i + 1..]))
}

/// One line. The second half: it takes away the rule that is the same otherwise.
fn read(line: &str) -> Option<(Rule, bool)> {
    let l = line.trim();
    if l.is_empty() || l.starts_with(['!', '[']) || is_look(l) { return None }
    let (allow, l) = l.strip_prefix("@@").map_or((false, l), |l| (true, l));
    let (what, options) = parts(l);
    let mut r = Rule { allow, what: what.into(), ..Default::default() };
    let (mut only, mut not, mut bad) = (0, 0, false);
    // A comma inside a value has a backslash before it.
    let text = options.replace("\\,", "\u{1}");
    for o in text.split(',').filter(|o| !o.is_empty()) {
        let (no, o) = o.strip_prefix('~').map_or((false, o), |o| (true, o));
        let (name, value) = o.split_once('=').unwrap_or((o, ""));
        if let Some(k) = kind(name) { if no { not |= k } else { only |= k } continue }
        match name {
            "third-party" | "3p" | "strict3p" => r.third = Some(!no),
            "first-party" | "1p" | "strict1p" => r.third = Some(no),
            "domain" | "from" => {
                for d in value.split('|') {
                    let (off, d) = d.strip_prefix('~').map_or((false, d), |d| (true, d));
                    // A pattern instead of a site. Left out, unless nothing else says where the rule belongs.
                    if d.is_empty() || d.starts_with('/') { continue }
                    let into = if off { &mut r.off } else { &mut r.on };
                    match d.to_lowercase().strip_suffix(".*") { Some(d) => into.extend(ENDS.iter().map(|e| format!("{d}.{e}"))), None => into.push(ascii(d)?) }
                }
                if r.on.is_empty() && r.off.is_empty() { return None }
            }
            "denyallow" => r.spare = value.split('|').map(ascii).collect::<Option<_>>()?,
            "important" => r.important = true,
            "badfilter" => bad = true,
            "match-case" => r.case = true,
            "redirect" | "redirect-rule" | "rewrite" => { r.only_swap = name == "redirect-rule"; r.swap = Some(value.split(':').next().filter(|v| *v != "abp-resource").unwrap_or_else(|| value.split(':').nth(1).unwrap_or("")).into()) }
            "all" => only |= ALL,
            "_" => {}
            // An exception for one way of asking is one for all of them.
            "method" if allow => {}
            _ => return None,
        }
    }
    r.kinds = if only != 0 { only } else { ALL } & !not;
    r.on.sort();
    r.off.sort();
    // The page itself is never stopped; a rule about nothing else that WebKit knows is no rule.
    let useful = r.kinds & ALL != 0 || allow && r.kinds & PAGE != 0;
    (useful && r.what.is_ascii() && !r.what.contains(' ')).then_some((r, bad))
}
/// A site the way it is written in an address.
fn ascii(d: &str) -> Option<String> { if d.is_ascii() { Some(d.to_lowercase()) } else { url::Host::parse(d).ok().map(|h| h.to_string()) } }

/// The address part of a rule in WebKit's own patterns: `||` starts at a name, `*` is anything, `^` is where a name ends.
/// More than one when the end of the address counts as well, because WebKit knows no "or". None: it can't be said there.
fn patterns(what: &str) -> Option<Vec<String>> {
    if what.len() > 2 && what.starts_with('/') && what.ends_with('/') { return simple(&what[1..what.len() - 1]).map(|p| vec![p]) }
    let (start, rest) = if let Some(r) = what.strip_prefix("||") { ("^[^:]+://+([^:/]+\\.)?", r) } else if let Some(r) = what.strip_prefix('|') { ("^", r) } else { ("", what) };
    let (rest, end) = rest.strip_suffix('|').map_or((rest, false), |r| (r, true));
    let rest = if start.is_empty() { rest.trim_start_matches('*') } else { rest };
    let rest = if end { rest } else { rest.trim_end_matches('*') };
    let (rest, stop) = if end { (rest, false) } else { rest.strip_suffix('^').map_or((rest, false), |r| (r, true)) };
    // Only a name: an address always goes on after that.
    let name = start.len() > 1 && !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_alphanumeric() || b"-._".contains(&b));
    let mut p = start.to_string();
    for c in rest.chars() {
        match c { '*' => p += ".*", '^' => p += APART, '.' | '+' | '?' | '$' | '{' | '}' | '(' | ')' | '[' | ']' | '|' | '\\' => { p.push('\\'); p.push(c) } _ => p.push(c) }
    }
    if p.is_empty() { p = ".*".into() }
    Some(if end { vec![format!("{p}$")] } else if !stop { vec![p] } else if name { vec![format!("{p}[:/]")] } else { vec![format!("{p}{APART}"), format!("{p}$")] })
}
/// Everything that isn't part of a name.
const APART: &str = "[^a-zA-Z0-9_.%-]";
/// A pattern that was one already, when WebKit can read it. It knows no "or", no counting and few shorthands, and one
/// pattern it can't read would make it refuse the whole list. So only what is sure to work gets through.
fn simple(p: &str) -> Option<String> {
    let p = p.replace("\\/", "/").replace("\\d", "[0-9]").replace("\\w", "[a-zA-Z0-9_]");
    let b = p.as_bytes();
    let (mut i, mut deep, mut had) = (0, 0, false);
    while i < b.len() {
        let was = had;
        had = true;
        match b[i] {
            b'\\' if b.get(i + 1).is_some_and(|c| c.is_ascii_punctuation()) => i += 1,
            b'[' => {
                let from = i + 1 + (b.get(i + 1) == Some(&b'^')) as usize;
                let to = from + b[from..].iter().position(|c| *c == b']')?;
                if to == from || b[from..to].contains(&b'[') || b[from..to].contains(&b'\\') { return None }
                i = to;
            }
            b'(' if b.get(i + 1).is_some_and(|c| c.is_ascii_alphanumeric()) => { deep += 1; had = false }
            b')' if deep > 0 && was => deep -= 1,
            b'*' | b'+' | b'?' if was => had = false,
            b'^' if i == 0 => had = false,
            b'$' if i + 1 == b.len() && i > 0 => {}
            b'.' => {}
            c if c.is_ascii_alphanumeric() || b"_-/:%&=;,~@!#'<>\"".contains(&c) => {}
            _ => return None,
        }
        i += 1;
    }
    (deep == 0 && p.bytes().filter(|c| c.is_ascii_alphanumeric()).count() >= 4).then_some(p)
}

fn quote(s: &str) -> String { serde_json::Value::from(s).to_string() }
fn stars(l: &[String]) -> String { l.iter().map(|d| quote(&format!("*{d}"))).collect::<Vec<_>>().join(",") }
/// One rule as WebKit reads it, for each of its patterns.
fn write(r: &Rule, pattern: &str, on: &[String], off: &[String], act: &str, into: &mut Vec<String>) {
    let mut t = format!("{{\"action\":{act},\"trigger\":{{\"url-filter\":{}", quote(pattern));
    if r.case { t += ",\"url-filter-is-case-sensitive\":true" }
    if r.kinds & ALL != ALL { t += &format!(",\"resource-type\":[{}]", KINDS.iter().filter(|k| r.kinds & k.0 != 0).map(|k| quote(k.1)).collect::<Vec<_>>().join(",")) }
    if let Some(third) = r.third { t += if third { ",\"load-type\":[\"third-party\"]" } else { ",\"load-type\":[\"first-party\"]" } }
    if !on.is_empty() { t += &format!(",\"if-domain\":[{}]", stars(on)) } else if !off.is_empty() { t += &format!(",\"unless-domain\":[{}]", stars(off)) }
    into.push(t + "}}");
}
const BLOCK: &str = r#"{"type":"block"}"#;
const UNDO: &str = r#"{"type":"ignore-previous-rules"}"#;

/// The lists for WebKit. `strict`: a site's own ads and trackers are stopped as well. `stand_in`: the harmless script behind a name, as an address.
pub fn lists(texts: &[impl AsRef<str>], strict: bool, stand_in: impl Fn(&str) -> Option<String>) -> [String; PARTS] {
    let (mut all, mut gone) = (vec![], HashSet::new());
    for (r, bad) in texts.iter().flat_map(|t| t.as_ref().lines()).filter_map(read) { if bad { gone.insert(r); } else { all.push(r) } }
    let (mut blocks, mut swaps, mut allows, mut musts) = (vec![], vec![], vec![], vec![]);
    // Names that never load anything, whatever is asked of them.
    let never: HashSet<&str> = all.iter().filter(|r| !r.allow && r.on.is_empty() && r.off.is_empty() && r.spare.is_empty() && r.kinds == ALL && r.third != Some(false) && r.swap.is_none()).filter_map(|r| r.what.strip_prefix("||")?.strip_suffix('^')).filter(|h| !h.contains(['/', '*', '^'])).collect();
    let mut had = HashSet::new();
    for r in all.iter().filter(|r| !gone.contains(r) && had.insert(*r)) {
        // Everything on this page may load.
        if r.allow && r.kinds & PAGE != 0 {
            let Some(p) = patterns(&r.what) else { continue };
            allows.push(format!("{{\"action\":{UNDO},\"trigger\":{{\"url-filter\":\".*\",\"if-top-url\":[{}]}}}}", p.iter().map(|p| quote(p)).collect::<Vec<_>>().join(",")));
            if r.kinds & ALL == 0 { continue }
        }
        // "Swap what is stopped anyway." WebKit can't ask whether it is, so this is done for the names that always are.
        let ps: Vec<String> = if r.only_swap && !r.allow {
            let own = r.what.strip_prefix("||").map(|w| w.split(['^', '/']).next().unwrap_or(""));
            if own.is_some_and(|h| h.split('.').enumerate().any(|(i, _)| never.contains(h.splitn(i + 1, '.').last().unwrap_or("")))) { patterns(&r.what).unwrap_or_default() }
            else if r.what.trim_matches('*').is_empty() { OFTEN.iter().filter(|h| never.contains(*h)).filter_map(|h| patterns(&format!("||{h}^"))).flatten().collect() }
            else { continue }
        } else { let Some(ps) = patterns(&r.what) else { continue }; ps };
        let swap = match &r.swap { Some(n) => stand_in(n).map(|u| format!("{{\"type\":\"redirect\",\"redirect\":{{\"url\":{}}}}}", quote(&u))), None => None };
        // That exception is about the stand-in, not about the request.
        if r.allow && r.swap.is_some() || r.only_swap && swap.is_none() { continue }
        for p in &ps {
            if r.allow { write(r, p, &r.on, &r.off, UNDO, &mut allows); continue }
            let into = match (r.important, &swap) { (true, _) => &mut musts, (_, Some(_)) => &mut swaps, _ => &mut blocks };
            // What is stopped can't be swapped as well.
            if let Some(s) = &swap { write(r, p, &r.on, &r.off, UNDO, into); write(r, p, &r.on, &r.off, s, into) } else { write(r, p, &r.on, &r.off, BLOCK, into) }
            // Only on these sites and still not on some of them: said in two steps.
            if !r.on.is_empty() && !r.off.is_empty() { write(r, p, &r.off, &[], UNDO, into) }
            for host in &r.spare { for q in patterns(&format!("||{host}^")).into_iter().flatten() { write(r, &q, &r.on, &[], UNDO, into) } }
        }
    }
    let mut end = swaps;
    end.append(&mut allows);
    end.append(&mut musts);
    if !strict { end.push(format!("{{\"action\":{UNDO},\"trigger\":{{\"url-filter\":\".*\",\"load-type\":[\"first-party\"]}}}}")) }
    // A page you open yourself.
    end.push(format!("{{\"action\":{UNDO},\"trigger\":{{\"url-filter\":\".*\",\"resource-type\":[\"document\"],\"load-context\":[\"top-frame\"]}}}}"));
    // Too many: rather an ad more than a site that breaks.
    blocks.truncate((MAX - end.len().min(MAX)) * PARTS);
    let (end, each) = (end.join(","), blocks.len().div_ceil(PARTS).max(1));
    let mut chunks = blocks.chunks(each);
    std::array::from_fn(|_| { let c = chunks.next().unwrap_or_default().join(","); if c.is_empty() { format!("[{end}]") } else { format!("[{c},{end}]") } })
}

/// Where most ads and trackers come from.
const OFTEN: &[&str] = &["doubleclick.net", "googlesyndication.com", "googletagservices.com", "google-analytics.com", "googleadservices.com", "googletagmanager.com", "adservice.google.com", "amazon-adsystem.com", "adnxs.com", "adsafeprotected.com", "criteo.com", "criteo.net", "taboola.com", "outbrain.com", "pubmatic.com", "rubiconproject.com", "openx.net", "casalemedia.com", "moatads.com", "scorecardresearch.com", "quantserve.com", "chartbeat.com", "hotjar.com", "adform.net", "smartadserver.com", "teads.tv", "3lift.com", "yieldmo.com", "indexww.com", "sharethrough.com", "media.net", "mgid.com", "revcontent.com", "propellerads.com", "popads.net", "popcash.net", "exoclick.com", "exosrv.com", "juicyads.com", "adsterra.com", "adskeeper.com", "ad-delivery.net", "btloader.com", "adthrive.com", "mediavine.com", "yandex.ru", "zedo.com", "adcolony.com", "histats.com", "statcounter.com"];

/// What `google.*` stands for. WebKit wants every one of them written out.
const ENDS: &[&str] = &["com", "net", "org", "info", "biz", "io", "co", "me", "tv", "cc", "to", "ws", "app", "dev", "xyz", "site", "online", "live", "club", "top", "fun", "pro", "vip", "one", "link", "lol", "icu", "pw", "la", "gg", "fm", "ai", "eu", "us", "ca", "mx", "br", "ar", "cl", "pe", "ve", "uk", "ie", "fr", "de", "at", "ch", "be", "nl", "lu", "es", "pt", "it", "gr", "se", "no", "dk", "fi", "is", "ee", "lv", "lt", "pl", "cz", "sk", "hu", "ro", "bg", "si", "hr", "rs", "ba", "ua", "by", "ru", "su", "kz", "tr", "il", "ae", "in", "pk", "lk", "cn", "hk", "tw", "jp", "kr", "vn", "th", "my", "sg", "id", "ph", "au", "nz", "za", "ma", "tn",
    "co.uk", "org.uk", "co.jp", "ne.jp", "co.kr", "co.in", "co.id", "co.il", "co.nz", "co.th", "co.za", "co.ke", "com.ar", "com.au", "com.bd", "com.br", "com.cn", "com.co", "com.do", "com.ec", "com.eg", "com.gt", "com.hk", "com.mx", "com.my", "com.ng", "com.pe", "com.ph", "com.pk", "com.pl", "com.pt", "com.sa", "com.sg", "com.tr", "com.tw", "com.ua", "com.uy", "com.ve", "com.vn"];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block;
    use serde_json::Value;

    /// WebKit's side of it, as its own documents describe it: from the top, the last word counts.
    struct Kit(Vec<(Value, String, std::cell::OnceCell<regex::Regex>)>);
    impl Kit {
        fn new(json: &str) -> Kit {
            Kit(serde_json::from_str::<Vec<Value>>(json).unwrap().into_iter().map(|r| {
                let f = r["trigger"]["url-filter"].as_str().unwrap();
                // A piece that has to be in the address, to skip most of the work.
                let plain = f.replace("[^a-zA-Z0-9_.%-]", "\n").replace("^[^:]+://+([^:/]+\\.)?", "\n").replace("[:/]", "\n").replace(".*", "\n").replace("\\.", "\u{1}").replace("\\", "\n");
                let part = if f.contains(['(', '+', '?']) && !f.starts_with("^[^:]+://+([^:/]+\\.)?") { "" } else { plain.split(|c: char| !(c.is_ascii_alphanumeric() || "/_-\u{1}".contains(c))).max_by_key(|p| p.len()).unwrap_or("") };
                let part = part.replace('\u{1}', ".").to_lowercase();
                (r, part, Default::default())
            }).collect())
        }
        /// None: it loads. Some(""): stopped. Anything else: this instead.
        fn ask(&self, url: &str, page: &str, kind: &str, top: bool) -> Option<String> {
            let (host, low) = (crate::store::host_of(page), url.to_lowercase());
            let third = crate::net::site(&crate::store::host_of(url)) != crate::net::site(&host);
            let mut now = None;
            for (r, part, re) in &self.0 {
                if !low.contains(part.as_str()) { continue }
                let (t, act) = (&r["trigger"], r["action"]["type"].as_str().unwrap());
                let has = |k: &str, v: &str| t[k].as_array().is_none_or(|l| l.iter().any(|x| x == v));
                if !has("resource-type", kind) || !has("load-type", if third { "third-party" } else { "first-party" }) || !has("load-context", if top { "top-frame" } else { "child-frame" }) { continue }
                let on = |k: &str| t[k].as_array().map(|l| l.iter().any(|d| { let d = d.as_str().unwrap().trim_start_matches('*'); host == d || host.ends_with(&format!(".{d}")) }));
                if on("if-domain") == Some(false) || on("unless-domain") == Some(true) { continue }
                if t["if-top-url"].as_array().is_some_and(|l| !l.iter().any(|p| regex::Regex::new(p.as_str().unwrap()).unwrap().is_match(page))) { continue }
                if !re.get_or_init(|| regex::RegexBuilder::new(t["url-filter"].as_str().unwrap()).case_insensitive(t["url-filter-is-case-sensitive"] != true).build().unwrap()).is_match(url) { continue }
                now = match act { "block" => Some(String::new()), "redirect" => Some(r["action"]["redirect"]["url"].as_str().unwrap().into()), _ => None };
            }
            now
        }
    }
    /// Every part gets its say, and one that stops is enough.
    fn ask(kits: &[Kit], url: &str, page: &str, kind: &str) -> Option<String> { let l: Vec<_> = kits.iter().filter_map(|k| k.ask(url, page, kind, false)).collect(); l.iter().max_by_key(|s| s.is_empty()).cloned() }
    fn kits(text: &str, strict: bool) -> Vec<Kit> { lists(&[text], strict, block::stand_in).iter().map(|j| Kit::new(j)).collect() }
    fn stops(k: &[Kit], url: &str, page: &str, kind: &str) -> bool { ask(k, url, page, kind).is_some() }

    #[test]
    fn an_address_ends_where_the_rule_says() {
        let k = kits("||google.com/log^\n||counter.de^\n/ads^banner\n|https://x.org/a|\n||y.org/*/ad.js", true);
        let p = "https://www.google.com/";
        for u in ["https://www.google.com/log", "https://www.google.com/log?a=1", "https://google.com/log/x", "https://a.counter.de/x.js", "https://b.com/ads/banner.png", "https://x.org/a", "https://y.org/1/2/ad.js"] { assert!(stops(&k, u, p, "image"), "{u}") }
        // The first one is Google's own logo.
        for u in ["https://www.google.com/logos/doodles/2026/a.png", "https://www.google.com/login", "https://counter.dev/x.js", "https://b.com/ads-banner.png", "https://x.org/ab", "https://y.org/ad.js"] { assert!(!stops(&k, u, p, "image"), "{u}") }
    }
    /// WebKit only undoes what is in the same list, so an exception has to be in every one of them.
    #[test]
    fn exceptions_are_in_every_part() {
        let many: String = (0..50).map(|i| format!("||ad{i}.net^\n")).collect();
        let k = kits(&format!("{many}@@||ad3.net/ok$script\n@@||ad44.net/ok\n@@||free.org^$document"), true);
        assert!(k.iter().all(|k| k.0.iter().any(|r| r.0["action"]["type"] == "block")));
        for n in [3, 44] { assert!(!stops(&k, &format!("https://ad{n}.net/ok.js"), "https://a.com/", "script")); assert!(stops(&k, &format!("https://ad{n}.net/no.js"), "https://a.com/", "script")) }
        assert!(stops(&k, "https://ad3.net/ok.png", "https://a.com/", "image"));
        assert!(!stops(&k, "https://ad5.net/x.js", "https://www.free.org/page", "script"));
    }
    #[test]
    fn important_and_taken_back() {
        let k = kits("||a.net^$important\n@@||a.net^\n||b.net^$script\n||b.net^$script,badfilter\n||c.net^$domain=x.com|~y.x.com\n||d.net^$denyallow=ok.d.net,domain=x.com", true);
        assert!(stops(&k, "https://a.net/", "https://x.com/", "image"));
        assert!(!stops(&k, "https://b.net/", "https://x.com/", "script"));
        assert!(stops(&k, "https://c.net/", "https://x.com/", "script") && !stops(&k, "https://c.net/", "https://y.x.com/", "script") && !stops(&k, "https://c.net/", "https://z.com/", "script"));
        assert!(stops(&k, "https://no.d.net/", "https://x.com/", "script") && !stops(&k, "https://ok.d.net/", "https://x.com/", "script"));
    }
    #[test]
    fn standard_leaves_a_site_its_own() {
        let t = "||shop.com/ads/\n||ads.net^\n||shop.com/must^$important";
        let (s, h) = (kits(t, false), kits(t, true));
        assert!(!stops(&s, "https://www.shop.com/ads/1.png", "https://shop.com/", "image") && stops(&h, "https://www.shop.com/ads/1.png", "https://shop.com/", "image"));
        assert!(stops(&s, "https://ads.net/1.png", "https://shop.com/", "image"));
        assert!(stops(&s, "https://shop.com/ads/1.png", "https://other.com/", "image"));
        // A page you open yourself is never stopped.
        assert!(h.iter().all(|k| k.ask("https://ads.net/", "https://ads.net/", "document", true).is_none()) && stops(&h, "https://ads.net/", "https://shop.com/", "document"));
    }
    #[test]
    fn stand_ins() {
        let k = kits("||ima.com/sdk.js$script,redirect=google-ima.js\n||doubleclick.net^\n*$script,redirect-rule=noopjs,domain=a.com\n||img.net^$image,redirect-rule=1x1.gif\n@@||doubleclick.net/fine^", true);
        assert!(ask(&k, "https://ima.com/sdk.js", "https://b.com/", "script").unwrap().starts_with("data:text/javascript;base64,"));
        assert_eq!(ask(&k, "https://x.doubleclick.net/a.js", "https://b.com/", "script").unwrap(), "");
        assert!(ask(&k, "https://x.doubleclick.net/a.js", "https://a.com/", "script").unwrap().starts_with("data:"));
        // Only what is stopped anyway is swapped: the site's own scripts run.
        for u in ["https://a.com/app.js", "https://cdn.net/lib.js", "https://doubleclick.net/fine"] { assert_eq!(ask(&k, u, "https://a.com/", "script"), None, "{u}") }
        assert_eq!(ask(&k, "https://img.net/a.gif", "https://b.com/", "image"), None);
    }
    /// Sites wait for these. A name that is only stopped for scripts gets its stand-in here as well, the way Windows does it.
    #[test]
    fn counters_get_stand_ins() {
        let texts = block::texts_bundled();
        for strict in [false, true] {
            let k: Vec<Kit> = lists(&texts, strict, block::stand_in).iter().map(|j| Kit::new(j)).collect();
            for u in ["www.google-analytics.com/analytics.js", "www.google-analytics.com/ga.js", "www.googletagmanager.com/gtm.js?id=a", "www.googletagmanager.com/gtag/js?id=a"] {
                assert!(ask(&k, &format!("https://{u}"), "https://example.com/", "script").is_some_and(|s| s.starts_with("data:text/javascript;base64,")), "{u}");
            }
            assert_eq!(ask(&k, "https://www.google-analytics.com/g/collect", "https://example.com/", "fetch").unwrap(), "");
        }
    }
    #[test]
    fn real_lists_fit() {
        let mut texts: Vec<String> = block::LISTS.iter().map(|l| l.1.to_string()).collect();
        // More of them, to see how much room there is: APHELION_MORE=one.txt,two.txt
        for f in std::env::var("APHELION_MORE").iter().flat_map(|m| m.split(',')) { texts.push(std::fs::read_to_string(f).unwrap()) }
        for strict in [false, true] {
            for (i, j) in lists(&texts, strict, block::stand_in).iter().enumerate() {
                let n = serde_json::from_str::<Vec<Value>>(j).unwrap();
                let count = |k: &str| n.iter().filter(|r| r["action"]["type"] == k).count();
                println!("strict {strict}, part {i}: {} rules, {} stop, {} swap, {} undo, {} KB", n.len(), count("block"), count("redirect"), count("ignore-previous-rules"), j.len() / 1024);
                assert!(n.len() <= 150_000 && count("block") > 30_000 && count("ignore-previous-rules") > 3000, "{}", n.len());
                #[cfg(feature = "drive")]
                if let Some(d) = std::env::var_os("APHELION_RULES") { std::fs::write(std::path::Path::new(&d).join(format!("{}-{i}.json", if strict { "strict" } else { "standard" })), j).unwrap() }
            }
        }
    }
    /// The same question to these rules and to Brave's engine, for addresses taken from the lists themselves.
    #[test]
    fn agrees_with_brave() {
        let texts = block::texts_bundled();
        let e = block::engine_for(&texts);
        let k: Vec<Kit> = lists(&texts, true, block::stand_in).iter().map(|j| Kit::new(j)).collect();
        let mut ask_: Vec<(String, String, &str)> = vec![];
        let page = |r: &Rule| r.on.first().map_or("https://news.example.org/".into(), |d| format!("https://{d}/"));
        let rules: Vec<Rule> = texts.iter().flat_map(|t| t.lines()).filter_map(read).filter(|r| !r.1 && r.0.what.starts_with("||") && !r.0.what.contains('%')).map(|r| r.0).collect();
        for r in rules.iter().step_by(rules.len() / 500) {
            let at = r.what[2..].trim_end_matches('|').replace('*', "x");
            let kind = [(SCRIPT, "script"), (IMAGE, "image"), (FETCH, "fetch"), (FRAME, "document")].into_iter().find(|k| r.kinds & k.0 != 0).map_or("image", |k| k.1);
            for end in ["", "er", "/a.js?b=1"] { ask_.push((format!("https://{}{end}", at.replace('^', "/")), page(r), kind)) }
        }
        for u in ["https://www.google.com/logos/doodles/x.png", "https://www.google.com/log?format=json", "https://www.gstatic.com/og/_/js/k=og.js", "https://www.googletagmanager.com/gtm.js?id=GTM-1", "https://www.youtube.com/youtubei/v1/player", "https://i.ytimg.com/vi/a/hq.jpg", "https://connect.facebook.net/en_US/sdk.js", "https://js.stripe.com/v3/", "https://www.paypal.com/sdk/js?client-id=1", "https://accounts.google.com/gsi/client", "https://appleid.cdn-apple.com/appleauth/static/jsapi/appleid/1/en_US/appleid.auth.js", "https://challenges.cloudflare.com/turnstile/v0/api.js", "https://www.google.com/recaptcha/api.js", "https://cdn.shopify.com/s/files/1/a.js", "https://m.media-amazon.com/images/I/a.jpg"] {
            for p in ["https://www.google.com/search?q=a", "https://www.nytimes.com/", "https://shop.example.com/cart"] { for kind in ["script", "image", "fetch"] { ask_.push((u.into(), p.into(), kind)) } }
        }
        let (mut wrong, mut yes) = (vec![], 0);
        for (u, p, kind) in &ask_ {
            let brave = block::check(&e, u, p, match *kind { "fetch" => "xmlhttprequest", "document" => "subdocument", k => k }, true) != block::Does::Load;
            let mine = stops(&k, u, p, kind);
            if brave { yes += 1 }
            if brave != mine { wrong.push(format!("{} {kind} {u} on {p}", if mine { "stops" } else { "loads" })) }
        }
        println!("{} questions, {yes} stopped, {} different", ask_.len(), wrong.len());
        for w in wrong.iter().take(40) { println!("  {w}") }
        assert!(yes > 300 && wrong.len() * 100 <= ask_.len(), "{} of {}", wrong.len(), ask_.len());
    }
}
