//! Tab grouping, entirely on this computer. Signals, strongest first: what you taught it, the site,
//! words in the title and address, and the tab it was opened from.
pub struct Hint<'a> {
    pub host: &'a str,
    pub title: &'a str,
    pub url: &'a str,
    pub opener: Option<&'a str>,
    pub learned: Option<String>,
}

const SITES: &[(&str, &[&str])] = &[
    ("Music", &["spotify.com", "soundcloud.com", "splice.com", "genius.com", "bandcamp.com", "beatport.com", "beatstars.com", "native-instruments.com", "distrokid.com", "tunecore.com", "ableton.com", "music.apple.com", "music.youtube.com", "getdropwave.com", "tidal.com", "logicprohelp.com", "slatedigital.com", "plugin-alliance.com", "landr.com", "last.fm"]),
    ("Code", &["github.com", "gitlab.com", "stackoverflow.com", "docs.rs", "crates.io", "npmjs.com", "developer.apple.com", "developer.mozilla.org", "vercel.com", "cloudflare.com", "railway.app", "localhost", "127.0.0.1", "supabase.com", "rust-lang.org", "swift.org", "pypi.org", "render.com", "figma.com"]),
    ("AI", &["claude.ai", "chatgpt.com", "gemini.google.com", "perplexity.ai", "higgsfield.ai", "midjourney.com", "huggingface.co", "elevenlabs.io", "suno.com"]),
    ("School", &["classroom.google.com", "exam.net", "studybee.io", "itslearning.com", "schoolsoft.se", "vklass.se", "unikum.net", "infomentor.se", "skolon.com", "ne.se", "binogi.se", "matteboken.se", "quizlet.com", "kahoot.com", "skolverket.se", "instructure.com", "ungforetagsamhet.se"]),
    ("Social", &["discord.com", "instagram.com", "tiktok.com", "x.com", "twitter.com", "reddit.com", "facebook.com", "snapchat.com", "web.whatsapp.com", "messenger.com", "threads.net", "linkedin.com"]),
    ("Watch", &["youtube.com", "netflix.com", "twitch.tv", "svtplay.se", "tv4play.se", "disneyplus.com", "max.com", "primevideo.com", "viaplay.se"]),
    ("Games", &["roblox.com", "steampowered.com", "epicgames.com", "steamcommunity.com", "itch.io", "minecraft.net", "ign.com", "nexusmods.com", "unrealengine.com"]),
    ("Shopping", &["amazon.se", "amazon.com", "blocket.se", "tradera.com", "prisjakt.nu", "pricerunner.se", "webhallen.com", "inet.se", "zalando.se", "ikea.com", "elgiganten.se", "netonnet.se", "ebay.com", "thomann.de", "klarna.com"]),
    ("Mail & docs", &["mail.google.com", "docs.google.com", "drive.google.com", "calendar.google.com", "outlook.live.com", "outlook.office.com", "notion.so", "icloud.com", "sheets.google.com"]),
    ("News", &["svt.se", "aftonbladet.se", "expressen.se", "dn.se", "svd.se", "omni.se", "bbc.com", "theverge.com", "macrumors.com", "sr.se"]),
    ("Money", &["skatteverket.se", "verksamt.se", "stripe.com", "polar.sh", "bolagsverket.se"]),
    ("Money", BANKS),
];
const BANKS: &[&str] = &["avanza.se", "swedbank.se", "seb.se", "handelsbanken.se", "nordea.se", "nordea.com", "danskebank.se", "danskebank.dk", "lansforsakringar.se", "skandia.se", "icabanken.se", "sbab.se", "nordnet.se", "dnb.no", "sparebank1.no", "op.fi", "revolut.com", "wise.com", "n26.com", "paypal.com",
    "chase.com", "bankofamerica.com", "wellsfargo.com", "citi.com", "capitalone.com", "usbank.com", "hsbc.co.uk", "hsbc.com", "barclays.co.uk", "lloydsbank.com", "natwest.com", "santander.co.uk", "monzo.com", "ing.com", "ing.de", "ing.nl", "deutsche-bank.de", "commerzbank.de", "sparkasse.de", "dkb.de", "rabobank.nl", "abnamro.nl"];

/// A kind of site many like to keep apart, and how Aphelion asks about that.
pub struct Apart { pub name: &'static str, pub color: &'static str, pub ask: &'static str, pub make: &'static str, pub open: &'static str }
const BANK: Apart = Apart { name: "Bank", color: "Green", ask: "Keep your bank separate?", make: "Create Bank profile", open: "Open in Bank" };
const SHOP: Apart = Apart { name: "Shopping", color: "Orange", ask: "Keep shopping separate?", make: "Create Shopping profile", open: "Open in Shopping" };
pub fn apart(host: &str) -> Option<&'static Apart> {
    let shops = SITES.iter().find(|s| s.0 == "Shopping").map_or(&[][..], |s| s.1);
    if BANKS.iter().any(|s| on_site(host, s)) { Some(&BANK) } else if shops.iter().any(|s| on_site(host, s)) { Some(&SHOP) } else { None }
}

const WORDS: &[(&str, &[&str])] = &[
    ("Music", &["logic pro", "mixing", "mastering", "beat", "beats", "vocal", "vocals", "chord", "chords", "synth", "bpm", "instrumental", "remix", "lyrics", "plugin", "vst", "reverb", "compressor", "808", "sample pack", "producer", "music production", "musik", "låt", "låttext", "ackord", "mixa", "trummor", "sång"]),
    ("Code", &["rust", "swift", "javascript", "typescript", "python", "react", "css", "html", "api", "github", "programming", "coding", "compiler", "xcode", "terminal", "sql", "programmering", "koda"]),
    ("School", &["homework", "essay", "exam", "math", "physics", "history lesson", "gymnasiet", "skola", "prov", "läxa", "uppsats", "matte", "matematik", "fysik", "kemi", "samhällskunskap", "historia", "svenska 3", "engelska 6", "gymnasiearbete"]),
    ("Games", &["gameplay", "minecraft", "roblox", "fortnite", "gta", "steam", "walkthrough", "speedrun", "geometry dash", "spel"]),
    ("Shopping", &["buy", "price", "cart", "checkout", "köp", "pris", "varukorg", "rea", "begagnad"]),
    ("AI", &["claude", "chatgpt", "llm", "openai", "anthropic", "ai model"]),
    ("Money", &["skatt", "moms", "egen firma", "enskild firma", "invoice", "faktura", "deklaration", "tax"]),
];

/// Sites that hold everything, so the words on the page say more than the site does.
const MIXED: &[&str] = &["youtube.com", "reddit.com", "google.com", "duckduckgo.com", "bing.com", "ecosia.org", "docs.google.com", "notion.so", "wikipedia.org", "x.com"];

fn on_site(host: &str, site: &str) -> bool {
    host == site || host.strip_suffix(site).is_some_and(|h| h.ends_with('.'))
}

/// Whole words only, so "beat" doesn't match "beaten". Works for åäö.
fn has(text: &str, word: &str) -> bool {
    text.match_indices(word).any(|(i, _)| {
        !text[..i].chars().next_back().is_some_and(char::is_alphanumeric)
            && !text[i + word.len()..].chars().next().is_some_and(char::is_alphanumeric)
    })
}

pub fn classify(h: &Hint) -> Option<String> {
    if let Some(name) = &h.learned {
        return Some(name.clone());
    }
    let host = h.host.to_lowercase();
    let mixed = MIXED.iter().any(|m| on_site(&host, m));
    let mut score: Vec<(&str, f32)> = vec![];
    let mut add = |name: &'static str, n: f32| match score.iter_mut().find(|s| s.0 == name) {
        Some(s) => s.1 += n,
        None => score.push((name, n)),
    };
    // The most specific site wins: music.youtube.com is Music, youtube.com is Watch.
    let site = SITES.iter().flat_map(|(n, l)| l.iter().map(move |s| (*n, *s))).filter(|(_, s)| on_site(&host, s)).max_by_key(|(_, s)| s.len());
    if let Some((name, s)) = site {
        add(name, if mixed && MIXED.contains(&s) { 1.5 } else { 6.0 });
    }
    let title = h.title.to_lowercase();
    let path: String = url::Url::parse(h.url).map(|u| format!("{} {}", u.path(), u.query().unwrap_or(""))).unwrap_or_default().to_lowercase().replace(['-', '_', '+', '/', '='], " ");
    for (name, words) in WORDS {
        let n = words.iter().filter(|w| has(&title, w)).count() as f32 * 1.6 + words.iter().filter(|w| has(&path, w)).count() as f32 * 0.8;
        if n > 0.0 {
            add(name, n.min(5.0));
        }
    }
    if let Some(o) = h.opener {
        if let Some(s) = score.iter_mut().find(|s| s.0 == o) {
            s.1 += 1.2;
        } else if score.is_empty() {
            return Some(o.to_string());
        }
    }
    score.into_iter().filter(|s| s.1 >= 1.5).max_by(|a, b| a.1.total_cmp(&b.1)).map(|s| s.0.to_string())
}

/// Final group per tab. A group needs two tabs; three leftovers from one site become their own group.
pub fn arrange(tabs: &[(Option<String>, String)]) -> Vec<Option<String>> {
    let count = |g: &str| tabs.iter().filter(|t| t.0.as_deref() == Some(g)).count();
    tabs.iter()
        .map(|(g, host)| match g {
            Some(g) if count(g) >= 2 => Some(g.clone()),
            _ if !host.is_empty() => {
                let same = tabs.iter().filter(|(g2, h2)| h2 == host && g2.as_deref().is_none_or(|g| count(g) < 2)).count();
                (same >= 3).then(|| crate::store::site_name(host))
            }
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn c(host: &str, title: &str, url: &str, opener: Option<&str>) -> Option<String> {
        classify(&Hint { host, title, url, opener, learned: None })
    }
    #[test]
    fn sorts_real_looking_tabs() {
        for (host, title, want) in [
            ("open.spotify.com", "Spotify", Some("Music")),
            ("youtube.com", "How to mix vocals in Logic Pro", Some("Music")),
            ("youtube.com", "Funny cats", Some("Watch")),
            ("youtube.com", "Rust tutorial: compiler basics", Some("Code")),
            ("music.youtube.com", "Home", Some("Music")),
            ("google.com", "läxa matte 2b", Some("School")),
            ("docs.google.com", "Gymnasiearbete", Some("School")),
            ("docs.google.com", "Untitled document", Some("Mail & docs")),
            ("github.com", "beats", Some("Code")),
            ("nowhere.example", "Beaten path", None),
            ("notgithub.com", "x", None),
        ] {
            assert_eq!(c(host, title, &format!("https://{host}/"), None).as_deref(), want, "{host} {title}");
        }
    }
    #[test]
    fn banks_and_shops_can_be_kept_apart() {
        let kind = |h: &str| apart(h).map(|k| k.name);
        assert_eq!([kind("internetbanken.swedbank.se"), kind("amazon.se"), kind("skatteverket.se"), kind("notswedbank.se")], [Some("Bank"), Some("Shopping"), None, None]);
        assert_eq!(c("nordea.se", "", "https://nordea.se/", None).as_deref(), Some("Money"));
    }
    #[test]
    fn opener_and_learning() {
        assert_eq!(c("odd.example", "Thing", "https://odd.example/", Some("Music")).as_deref(), Some("Music"));
        assert_eq!(c("github.com", "x", "https://github.com/", Some("Music")).as_deref(), Some("Code"));
        let h = Hint { host: "github.com", title: "", url: "", opener: None, learned: Some("Work".into()) };
        assert_eq!(classify(&h).as_deref(), Some("Work"));
    }
    #[test]
    fn small_groups_stay_loose() {
        let t = |g: Option<&str>, h: &str| (g.map(String::from), h.to_string());
        let out = arrange(&[t(Some("Music"), "a.com"), t(Some("Music"), "b.com"), t(Some("Code"), "c.com"), t(None, "d.com"), t(None, "d.com"), t(None, "d.com"), t(None, "")]);
        assert_eq!(out.iter().map(|o| o.as_deref()).collect::<Vec<_>>(), [Some("Music"), Some("Music"), None, Some("D"), Some("D"), Some("D"), None]);
    }
}
