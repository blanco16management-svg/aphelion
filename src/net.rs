//! What a page talks to, how far Aphelion steps back when a site breaks, and the rules every connection follows.
use crate::store::Store;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::net::{IpAddr, Ipv4Addr};
use std::sync::{Mutex, OnceLock, RwLock};

/// "Fix this page", one step at a time. 0: full protection. 1: links aren't cleaned, nothing is hidden and
/// no signal is sent. 2: ads and trackers get through as well.
pub const FIX_MAX: u8 = 2;

/// Everything one page has talked to since it was opened.
#[derive(Default, Clone, Debug)]
pub struct Report { pub hosts: BTreeMap<String, Seen> }
#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub struct Seen { pub count: u32, pub stopped: u32 }
/// One line of the report: a company, or the bare address when Aphelion doesn't know whose it is.
#[derive(Clone, Debug, PartialEq)]
pub struct Party { pub name: String, pub count: u32, pub stopped: u32 }

impl Report {
    pub fn note(&mut self, host: &str, stopped: bool) {
        if host.is_empty() || (self.hosts.len() >= 400 && !self.hosts.contains_key(host)) { return }
        let s = self.hosts.entry(host.to_string()).or_default();
        s.count += 1;
        s.stopped += stopped as u32;
    }
    pub fn stopped(&self) -> u32 { self.hosts.values().map(|s| s.stopped).sum() }
    /// Everyone, the most talked to first. The site itself only counts when something of its own was stopped.
    pub fn parties(&self, site: &str) -> Vec<Party> {
        let mut all: Vec<Party> = vec![];
        let own = |h: &str| same_site(h, site);
        let shown = self.hosts.iter().any(|(h, s)| own(h) && s.stopped > 0);
        for (h, s) in self.hosts.iter().filter(|(h, _)| shown || !own(h)) {
            let name = if own(h) { "This site".into() } else { company(h).map_or_else(|| h.clone(), String::from) };
            match all.iter_mut().find(|p| p.name == name) { Some(p) => { p.count += s.count; p.stopped += s.stopped } None => all.push(Party { name, count: s.count, stopped: s.stopped }) }
        }
        all.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.name.cmp(&b.name)));
        all
    }
}
pub fn same_site(a: &str, b: &str) -> bool { a == b || a.strip_suffix(b).is_some_and(|x| x.ends_with('.')) || b.strip_suffix(a).is_some_and(|x| x.ends_with('.')) }
/// Who an address belongs to: the longest ending that is in the list decides.
pub fn company(host: &str) -> Option<&'static str> {
    static ALL: OnceLock<HashMap<&str, &str>> = OnceLock::new();
    let all = ALL.get_or_init(|| include_str!("../lists/companies.txt").lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once(':')).flat_map(|(name, hosts)| hosts.split_whitespace().map(move |h| (h, name))).collect());
    let mut h = host;
    loop {
        if let Some(c) = all.get(h) { return Some(c) }
        h = h.split_once('.')?.1;
    }
}
/// The part of an address someone registered: "bbc.co.uk" for "news.bbc.co.uk".
pub fn site(host: &str) -> &str { if host.parse::<IpAddr>().is_ok() { host } else { psl::domain_str(host).unwrap_or(host) } }

// ── the settings, for code that runs beside the main thread ──

#[derive(Clone, Default, Debug)]
pub struct Rules {
    /// Ads and trackers are blocked, and where they are not.
    pub shield: bool,
    pub open: HashSet<String>,
    /// Sites have to ask before they reach your own network, and the ones that may.
    pub guard: bool,
    pub home: HashSet<String>,
    pub resolver: String,
}
impl Rules {
    pub fn lets_ads(&self, host: &str) -> bool { self.open.iter().any(|o| site(o) == site(host)) }
}
static RULES: RwLock<Option<Rules>> = RwLock::new(None);
pub fn rules() -> Rules { RULES.read().unwrap().clone().unwrap_or(Rules { shield: true, guard: true, ..Default::default() }) }
/// The store calls this whenever one of them changes.
pub fn rules_changed(s: &Store) {
    let open = s.open_sites().unwrap_or_default().into_iter().chain(s.fixes().unwrap_or_default().into_iter().filter(|f| f.1 >= 2).map(|f| f.0)).collect();
    let home = s.all_allowed().unwrap_or_default().into_iter().filter(|a| a.1 == LOCAL && a.2).map(|a| a.0).collect();
    *RULES.write().unwrap() = Some(Rules { shield: s.on("shield"), open, guard: s.on("local"), home, resolver: s.pref("resolver") });
}
/// A private window's answer isn't written down, so it counts from here until Aphelion closes.
pub fn let_home(host: &str) { if let Some(r) = RULES.write().unwrap().as_mut() { r.home.insert(host.into()); } }
/// Addresses you opened as a page in this session, typed or clicked.
static OPENED: Mutex<Option<HashSet<String>>> = Mutex::new(None);
pub fn opened(host: &str) {
    let mut o = OPENED.lock().unwrap();
    let o = o.get_or_insert_default();
    if o.len() > 2000 { o.clear() }
    o.insert(host.into());
}
pub fn was_opened(host: &str) -> bool { OPENED.lock().unwrap().as_ref().is_some_and(|o| o.contains(host)) }

// ── your own network ──

/// The kind of permission a site needs for it.
pub const LOCAL: &str = "local";
/// This computer, your own network, and everything else that isn't on the internet.
pub fn is_private(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => matches!(v.octets(), [0 | 10 | 127, ..] | [100, 64..=127, ..] | [169, 254, ..] | [172, 16..=31, ..] | [192, 168, ..] | [192, 0, 0, _] | [198, 18 | 19, ..] | [224..=255, ..]),
        IpAddr::V6(v) => {
            let w = v.segments();
            // Four ways to write an old address as a new one.
            let old = |a: u16, b: u16| is_private(Ipv4Addr::from((a as u32) << 16 | b as u32).into());
            match w {
                [0, 0, 0, 0, 0, 0 | 0xffff, a, b] | [0x64, 0xff9b, 0, 0, 0, 0, a, b] => old(a, b),
                [0x2002, a, b, ..] => old(a, b),
                _ => w[0] & 0xfe00 == 0xfc00 || w[0] & 0xff80 == 0xfe80 || w[0] & 0xff00 == 0xff00,
            }
        }
    }
}
/// A name that only means something on the network you are on. A dot at its end changes nothing about where it leads.
pub fn is_own_name(host: &str) -> bool { let host = host.trim_end_matches('.'); !host.contains('.') && !host.contains(':') || ["localhost", "local", "lan", "home", "internal", "home.arpa"].iter().any(|e| host.strip_suffix(e).is_some_and(|h| h.ends_with('.'))) }
/// Ports that belong to mail, printers and the like. No browser opens them, because a site could use you to talk to those. The list is the one in the Fetch standard.
#[cfg_attr(target_os = "linux", allow(dead_code))]
const SHUT_PORTS: [u16; 83] = [0, 1, 7, 9, 11, 13, 15, 17, 19, 20, 21, 22, 23, 25, 37, 42, 43, 53, 69, 77, 79, 87, 95, 101, 102, 103, 104, 109, 110, 111, 113, 115, 117, 119, 123, 135, 137, 139, 143, 161, 179, 389, 427, 465, 512, 513, 514, 515, 526, 530, 531, 532, 540, 548, 554, 556, 563, 587, 601, 636, 989, 990, 993, 995, 1719, 1720, 1723, 2049, 3659, 4045, 4190, 5060, 5061, 6000, 6566, 6665, 6666, 6667, 6668, 6669, 6679, 6697, 10080];
/// The same address without its port, if that port is one of them. On Windows the engine says so by itself.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn shut_port(url: &str) -> Option<String> {
    let mut u = url::Url::parse(url).ok()?;
    u.port().filter(|p| SHUT_PORTS.contains(p))?;
    u.set_port(None).ok()?;
    Some(u.into())
}
/// `host` as it is in an address, so with brackets around the long kind of number.
pub fn is_local(host: &str) -> bool { host.trim_end_matches('.').trim_matches(['[', ']']).parse::<IpAddr>().map_or_else(|_| is_own_name(host), is_private) }
/// One of Tor's own sites. Nothing but Tor can find them, and asking anyone else would only tell where you wanted to go.
pub fn is_onion(host: &str) -> bool { host.trim_end_matches('.').to_ascii_lowercase().ends_with(".onion") }
/// The same for a whole address.
pub fn to_onion(url: &str) -> bool { url.starts_with("http") && url::Url::parse(url).ok().is_some_and(|u| u.host_str().is_some_and(is_onion)) }
/// The secure address of a page that was asked for without one. None for your own network and for Tor's own sites, which are secure by themselves.
pub fn secure(url: &str) -> Option<String> {
    let mut u = url::Url::parse(url).ok().filter(|u| u.scheme() == "http" && u.port().is_none())?;
    let host = u.host_str()?.to_string();
    if is_local(&host) || is_onion(&host) || host.trim_matches(['[', ']']).parse::<IpAddr>().is_ok() { return None }
    u.set_scheme("https").ok()?;
    Some(u.into())
}
/// The same for WebKit, which checks each address itself. Its patterns know no "or", so this is a list.
#[cfg_attr(windows, allow(dead_code))]
pub fn local_filters() -> Vec<String> {
    let n = "[0-9]+";
    let mut hosts: Vec<String> = vec![r"[^/:.\[]+".into()];
    hosts.extend(["localhost", "local", "lan", "home", "internal", r"home\.arpa"].map(|e| format!(r"[^/:]*\.{e}")));
    hosts.extend(["0", "10", "127"].map(|a| format!(r"{a}\.{n}\.{n}\.{n}")));
    hosts.extend([r"169\.254", r"192\.168", r"172\.1[6-9]", r"172\.2[0-9]", r"172\.3[01]", r"100\.6[4-9]", r"100\.[7-9][0-9]", r"100\.1[01][0-9]", r"100\.12[0-7]", r"198\.1[89]", r"192\.0\.0"].map(|a| if a.ends_with(r"0\.0") { format!(r"{a}\.{n}") } else { format!(r"{a}\.{n}\.{n}") }));
    hosts.extend([r"22[4-9]", r"23[0-9]", r"24[0-9]", r"25[0-5]"].map(|a| format!(r"{a}\.{n}\.{n}\.{n}")));
    // The engine writes every address of this kind the same way: ::1, ::ffff:c0a8:101.
    hosts.extend(["::[^/]*", "f[cd][^/]*", "fe[89a-f][^/]*", "ff[^/]*", "64:ff9b::[^/]*", "2002:[^/]*"].map(|a| format!(r"\[{a}\]")));
    hosts.into_iter().map(|h| format!(r"^[a-z]+://([^/@]*@)?{h}\.*[:/]")).collect()
}

/// Aphelion's own server, for the two things it can be told. Tests have theirs on this computer.
pub fn ours(what: &str) -> String {
    #[cfg(feature = "drive")]
    return format!("http://127.0.0.1:{}/{what}", crate::drive::port());
    #[cfg(not(feature = "drive"))]
    format!("https://aphelionbrowser.com/{what}")
}

// ── pages where you sign in ──

/// One account for many sites. These pages look closely at the browser, and say it isn't safe when anything in them was
/// changed. So Aphelion changes nothing there: nothing is stopped, hidden, added or sent along.
pub const DOORS: &[&str] = &[
    "accounts.google.com", "accounts.youtube.com",
    "login.microsoftonline.com", "login.microsoft.com", "login.live.com", "account.live.com",
    "appleid.apple.com", "idmsa.apple.com", "account.apple.com",
];
/// The test server plays these two.
const PLAYED: &[&str] = &["login.localhost", "signin.example.org"];
pub fn signs_in(host: &str) -> bool {
    // Google has one for every country as well: accounts.google.se.
    if cfg!(feature = "drive") && PLAYED.contains(&host) { return true }
    DOORS.contains(&host) || host.strip_prefix("accounts.").is_some_and(|s| s.starts_with("google.") && site(host) == s)
}
/// Google said no to signing in: "This browser or app may not be secure" has an address of its own. Gives the number of its reason, and
/// nothing else of the address, which can have your mail address in it.
pub fn refused(url: &str) -> Option<String> {
    let u = url::Url::parse(url).ok()?;
    let host = u.host_str()?;
    let google = signs_in(host) && host.starts_with("accounts.") || cfg!(feature = "drive") && host == "login.localhost";
    if !google || !u.path().contains("/signin") || !u.path().trim_end_matches('/').ends_with("rejected") { return None }
    Some(u.query_pairs().find(|q| q.0 == "rrk").map(|q| q.1.chars().filter(char::is_ascii_digit).take(4).collect()).unwrap_or_default())
}
/// Whether a window that `by` opens with this address may be on its way to one of them. Most start empty, or at an address of
/// the site itself or one that says what it is for, and are sent on from there.
pub fn may_sign_in(url: &str, by: &str) -> bool {
    let Some(u) = url::Url::parse(url).ok().filter(|u| u.scheme().starts_with("http")) else { return true };
    let host = u.host_str().unwrap_or_default();
    let low = format!("{host}{}", u.path()).to_ascii_lowercase();
    signs_in(host) || site(host) == site(by) || ["auth", "login", "signin", "sign-in", "sign_in", "sso"].iter().any(|w| low.contains(w))
}
/// The same for scripts: the page around everything, or this frame itself, is one of them.
pub fn door_js() -> String {
    format!("(()=>{{const l={},is=h=>!!l[h]||/^accounts\\.google\\.[a-z]{{2,3}}(\\.[a-z]{{2}})?$/.test(h),a=location.ancestorOrigins;let t='';try{{t=a&&a.length?new URL(a[a.length-1]).hostname:''}}catch{{}}return is(location.hostname)||is(t)}})()", crate::pages::sites(&DOORS.iter().copied().chain(PLAYED.iter().copied().filter(|_| cfg!(feature = "drive"))).map(String::from).collect::<Vec<_>>()))
}

// ── links that open another app ──

/// These never leave the browser, whoever asks: they are the browser's own, or known ways to start something on a computer that nobody asked for.
const SHUT: &[&str] = &[
    "http", "https", "ws", "wss", "ftp", "about", "blob", "data", "javascript", "vbscript", "file", "filesystem", "view-source", "chrome", "edge", "chrome-extension", "aphelion", "aphelion-invite",
    "afp", "smb", "cifs", "nfs", "disk", "disks", "hcp", "ie.http", "its", "mhtml", "mk", "ms-help", "ms-its", "ms-itss", "ms-msdt", "ms-officecmd", "search", "search-ms", "res", "shell", "nntp", "vnd.ms.radio", "applescript", "x-man-page",
];
/// The kind of link, when it is one that belongs to another app: claude in claude://login.
pub fn for_app(url: &str) -> Option<String> {
    let kind = url.split_once(':')?.0.to_ascii_lowercase();
    let good = kind.starts_with(|c: char| c.is_ascii_lowercase()) && kind.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c));
    (good && kind.len() <= 60 && !SHUT.contains(&&*kind)).then_some(kind)
}
/// The link with everything taken out that could end it early in the command that starts the app: quotes, spaces and signs of the command line.
#[cfg_attr(not(any(windows, test)), allow(dead_code))]
pub fn for_command(url: &str) -> String {
    url.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.!~*();/?:@&=+$,#[]%".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

// ── codes that only follow you around ──

/// Only names that never do anything but count: a site must work the same without them.
pub const CODES: &[&str] = &[
    "utm_source", "utm_medium", "utm_campaign", "utm_term", "utm_content", "utm_id", "utm_name", "utm_cid", "utm_reader", "utm_referrer", "utm_social", "utm_social-type", "utm_brand", "utm_pubreferrer", "utm_swu", "utm_viz_id", "utm_source_platform", "utm_creative", "utm_creative_format", "utm_marketing_tactic", "utm_campaignid", "utm_adgroup", "utm_placement",
    "fbclid", "gclid", "gclsrc", "dclid", "gbraid", "wbraid", "gad_source", "gad_campaignid", "srsltid", "msclkid", "yclid", "ysclid", "ymclid", "twclid", "ttclid", "li_fat_id", "epik", "rdt_cid", "sccid", "igshid", "igsh", "wickedid", "_openstat",
    "mc_cid", "mc_eid", "mkt_tok", "_hsenc", "_hsmi", "__hssc", "__hstc", "__hsfp", "hsctatracking", "vero_id", "vero_conv", "oly_anon_id", "oly_enc_id", "_kx", "ml_subscriber", "ml_subscriber_hash", "sc_eh", "sc_uid",
    "pk_source", "pk_medium", "pk_campaign", "pk_kwd", "pk_keyword", "pk_content", "pk_cid", "piwik_campaign", "piwik_kwd", "mtm_source", "mtm_medium", "mtm_campaign", "mtm_keyword", "mtm_content", "mtm_cid", "mtm_group", "mtm_placement",
];
/// The same address without them. None when there is nothing to take out.
#[cfg_attr(not(any(windows, test)), allow(dead_code))]
pub fn clean(url: &str) -> Option<String> {
    let (head, tail) = url.find('#').map_or((url, ""), |i| url.split_at(i));
    let (base, query) = head.split_once('?').filter(|_| head.starts_with("http"))?;
    let kept: Vec<&str> = query.split('&').filter(|p| !CODES.contains(&&*p.split('=').next().unwrap_or("").to_ascii_lowercase())).collect();
    (kept.len() < query.split('&').count()).then(|| format!("{base}{}{}{tail}", if kept.is_empty() { "" } else { "?" }, kept.join("&")))
}
/// WebKit takes them out itself, before anything is sent. One rule per code, so other addresses stay exactly as they are.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn clean_rules() -> String {
    // The two that are always written with capitals.
    let names: Vec<&str> = CODES.iter().copied().chain(["hsCtaTracking", "ScCid"]).collect();
    serde_json::Value::from(names.iter().map(|c| serde_json::json!({
        "trigger": {"url-filter": format!("^https?://[^#]*[?&]{c}="), "url-filter-is-case-sensitive": true, "resource-type": ["document"], "load-context": ["top-frame"]},
        "action": {"type": "redirect", "priority": 1, "redirect": {"transform": {"query-transform": {"remove-parameters": names}}}},
    })).collect::<Vec<_>>()).to_string()
}

/// The VPN. No company has been chosen yet, so only test builds have one, and it only pretends.
pub mod vpn {
    use std::sync::atomic::{AtomicU8, Ordering};
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub enum Link { Off, Connecting, On, Failed }
    static LINK: AtomicU8 = AtomicU8::new(0);
    /// Whether to show anything about a VPN at all.
    pub fn offered() -> bool { cfg!(feature = "drive") }
    pub fn link() -> Link { match LINK.load(Ordering::Relaxed) { 0 => Link::Off, 1 => Link::Connecting, 2 => Link::On, _ => Link::Failed } }
    /// Code and name of each country.
    pub fn places() -> &'static [(&'static str, &'static str)] { if offered() { &[("se", "Sweden"), ("de", "Germany"), ("us", "United States"), ("jp", "Japan")] } else { &[] } }
    pub fn connect(_place: &str) {
        if !offered() || matches!(link(), Link::Connecting | Link::On) { return }
        LINK.store(1, Ordering::Relaxed);
        crate::plat::later(3.0, || { let _ = LINK.compare_exchange(1, 2, Ordering::Relaxed, Ordering::Relaxed); for w in crate::app::windows() { w.shell.redraw() } });
    }
    pub fn off() { LINK.store(0, Ordering::Relaxed) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn closed_ports_are_known() {
        assert_eq!(shut_port("http://127.0.0.1:1/").as_deref(), Some("http://127.0.0.1/"));
        assert_eq!(shut_port("https://mail.example.com:993/a?b=1#c").as_deref(), Some("https://mail.example.com/a?b=1#c"));
        for open in ["http://127.0.0.1:8931/article", "https://example.com/", "http://example.com:80/", "http://192.168.1.1:8080/", "http://localhost:3000/", "aphelion://newtab", "not an address"] { assert_eq!(shut_port(open), None, "{open}"); }
        assert!(SHUT_PORTS.is_sorted());
    }
    #[test]
    fn report_leaves_out_the_site_itself() {
        let mut r = Report::default();
        for (h, s) in [("news.se", false), ("img.news.se", false), ("ads.example", true), ("ads.example", true), ("cdn.example", false)] { r.note(h, s) }
        assert_eq!(r.stopped(), 2);
        assert_eq!(r.parties("news.se"), [Party { name: "ads.example".into(), count: 2, stopped: 2 }, Party { name: "cdn.example".into(), count: 1, stopped: 0 }]);
        // Its own trackers are in the total, so they are in the list too.
        r.note("stats.news.se", true);
        assert_eq!((r.stopped(), &r.parties("news.se")[0]), (3, &Party { name: "This site".into(), count: 3, stopped: 1 }));
        assert!(!same_site("badnews.se", "news.se"));
    }
    #[test]
    fn sign_in_pages_are_known_by_their_whole_name() {
        for h in ["accounts.google.com", "accounts.google.se", "accounts.google.co.uk", "login.live.com", "appleid.apple.com"] { assert!(signs_in(h), "{h}") }
        for h in ["google.com", "mail.google.com", "accounts.google.com.evil.example", "accounts.google.evil.example", "accounts.googled.com", "myaccounts.google.com", "accounts.spotify.com", ""] { assert!(!signs_in(h), "{h}") }
    }
    #[test]
    fn google_saying_no_is_noticed_without_who_you_are() {
        for (u, n) in [("https://accounts.google.com/v3/signin/rejected?continue=https%3A%2F%2Fmail.google.com&identifier=ada%40example.com&rrk=46&rhlk=js", "46"), ("https://accounts.google.com/signin/rejected?rrk=47", "47"),
            ("https://accounts.google.com/signin/v2/deniedsigninrejected?email=ada%40example.com", ""), ("https://accounts.google.se/signin/rejected/?rrk=ada1%40x", "1")] { assert_eq!(refused(u).as_deref(), Some(n), "{u}") }
        for u in ["https://accounts.google.com/v3/signin/identifier?continue=rejected", "https://accounts.google.com/v3/signin/challenge/pwd", "https://accounts.google.com.evil.example/signin/rejected", "https://login.live.com/signin/rejected", "https://example.com/signin/rejected", "about:blank", ""] { assert_eq!(refused(u), None, "{u}") }
    }
    #[test]
    fn windows_that_may_be_for_signing_in() {
        for u in ["", "about:blank", "https://accounts.google.com/o/oauth2/v2/auth?client_id=1", "https://shop.se/connect/google", "https://app.shop.se/x", "https://demo.firebaseapp.com/__/auth/handler?x=1", "https://login.other.se/", "https://x.supabase.co/auth/v1/authorize"] { assert!(may_sign_in(u, "www.shop.se"), "{u}") }
        for u in ["https://www.facebook.com/sharer/sharer.php?u=login", "https://paypal.com/checkout", "https://notshop.se/"] { assert!(!may_sign_in(u, "www.shop.se"), "{u}") }
    }
    #[test]
    fn links_for_other_apps() {
        for (u, k) in [("claude://login?code=a", "claude"), ("Slack://x", "slack"), ("mailto:a@b.se", "mailto"), ("com.googleusercontent.apps.1-a:/oauth", "com.googleusercontent.apps.1-a"), ("vscode://x", "vscode"), ("ms-settings:", "ms-settings")] { assert_eq!(for_app(u).as_deref(), Some(k), "{u}") }
        for u in ["https://a.se", "HTTP://a.se", "javascript:alert(1)", "file:///etc/passwd", "aphelion://settings", "search-ms:query=x", "ms-msdt:/id", "smb://a/b", "about:blank", "", "claude", "://x", "1a://x", "a b://x", "a\"b://x"] { assert_eq!(for_app(u), None, "{u}") }
        assert_eq!(for_command("claude://a/b?c=d&e=%20f#g"), "claude://a/b?c=d&e=%20f#g");
        assert_eq!(for_command("x:a\" --run \\\\b\\c |<>^`'å"), "x:a%22%20--run%20%5C%5Cb%5Cc%20%7C%3C%3E%5E%60%27%C3%A5");
    }
    #[test]
    fn companies() {
        for (h, c) in [("www.google-analytics.com", Some("Google")), ("stats.g.doubleclick.net", Some("Google")), ("connect.facebook.net", Some("Meta")), ("d111.cloudfront.net", Some("Amazon")), ("github.com", Some("Microsoft")), ("notfacebook.net", None), ("net", None), ("", None)] { assert_eq!(company(h), c, "{h}") }
        let lines: Vec<&str> = include_str!("../lists/companies.txt").lines().filter(|l| !l.starts_with('#')).collect();
        let hosts: Vec<&str> = lines.iter().flat_map(|l| l.split_once(':').expect("name: addresses").1.split_whitespace()).collect();
        assert!(hosts.len() >= 200);
        assert_eq!(hosts.iter().collect::<HashSet<_>>().len(), hosts.len(), "an address is in there twice");
        for h in hosts { assert!(h.contains('.') && url::Url::parse(&format!("https://{h}/")).is_ok_and(|u| u.host_str() == Some(h)), "{h}"); assert_ne!(psl::suffix_str(h).filter(|s| *s == h && !h.contains('.')), Some(h)) }
    }
    #[test]
    fn what_is_on_your_own_network() {
        let home = ["localhost.", "router.lan.", "a.localhost..", "printer.", "localhost", "a.localhost", "printer", "nas.local", "router.lan", "x.home.arpa", "db.internal", "127.0.0.1", "127.9.9.9", "10.0.0.1", "192.168.1.1", "172.16.0.1", "172.31.255.1", "169.254.169.254", "100.64.0.1", "100.127.0.1", "0.0.0.0", "198.18.0.1", "224.0.0.1", "255.255.255.255", "192.0.0.8",
            "[::1]", "[::]", "[fd12:3456::1]", "[fc00::1]", "[fe80::1]", "[febf::1]", "[ff02::1]", "[::ffff:c0a8:101]", "[::ffff:7f00:1]", "[64:ff9b::a00:1]", "[2002:c0a8:101::1]"];
        let away = ["example.com.", "local.example.com.", "example.com", "local.example.com", "notlocal", "mylocal.se", "8.8.8.8", "11.0.0.1", "172.15.0.1", "172.32.0.1", "192.169.0.1", "100.63.0.1", "100.128.0.1", "169.253.0.1", "198.20.0.1", "223.255.255.255", "127.0.0.1.nip.io", "10.example.com", "[2606:4700::1111]", "[2a00:1450::1]", "fd.example.com"];
        let rules: Vec<regex::Regex> = local_filters().iter().map(|f| { assert!(f.is_ascii() && !f.contains(['|', '{'])); regex::Regex::new(f).unwrap() }).collect();
        let stopped = |h: &str| ["http://", "https://", "ws://"].iter().all(|s| ["/", ":8080/x"].iter().all(|e| rules.iter().any(|r| r.is_match(&format!("{s}{h}{e}")))));
        for h in home { assert!(is_local(h), "{h}"); assert!(stopped(h), "rule for {h}") }
        for h in away.iter().filter(|h| **h != "notlocal") { assert!(!is_local(h), "{h}"); assert!(!stopped(h), "rule for {h}"); assert!(!rules.iter().any(|r| r.is_match(&format!("https://{h}/http://10.0.0.1/?a=192.168.1.1"))), "{h}") }
        for (a, b) in [("news.bbc.co.uk", "bbc.co.uk"), ("a.b.example.com", "example.com"), ("192.168.1.1", "192.168.1.1"), ("localhost", "localhost")] { assert_eq!(site(a), b) }
    }
    #[test]
    fn links_lose_only_the_codes() {
        for (a, b) in [
            ("https://a.se/?utm_source=x", Some("https://a.se/")), ("https://a.se/p?id=3&utm_source=x&UTM_Medium=y&b=%20+c&&d#top?utm_source=z", Some("https://a.se/p?id=3&b=%20+c&&d#top?utm_source=z")),
            ("https://a.se/?gclid=1&fbclid=2#x", Some("https://a.se/#x")), ("https://a.se/?utm_source", Some("https://a.se/")),
            ("https://a.se/?id=gclid&my_utm_source=1&source=utm", None), ("https://a.se/utm_source=1", None), ("https://a.se/#?gclid=1", None), ("aphelion://newtab?gclid=1", None), ("https://a.se/?", None),
        ] { assert_eq!(clean(a).as_deref(), b, "{a}") }
        // Names sites really use for something.
        for c in ["id", "q", "ref", "source", "token", "code", "state", "si", "s", "sid", "session", "lang", "cid", "campaign", "redirect", "url"] { assert!(!CODES.contains(&c), "{c}") }
        assert!(CODES.iter().all(|c| *c == c.to_ascii_lowercase()) && CODES.iter().collect::<HashSet<_>>().len() == CODES.len());
        assert_eq!(serde_json::from_str::<Vec<serde_json::Value>>(&clean_rules()).unwrap().len(), CODES.len() + 2);
    }
}
