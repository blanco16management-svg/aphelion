//! Tab groups, worked out entirely on this computer: tabs that are about the same thing sit together, whatever site they are on.
//! What counts, strongest first: what you showed it, the words a page is about, the tab it was opened from, and the kind of site.
use std::collections::{HashMap, HashSet};

/// One open tab, as far as sorting is concerned.
#[derive(Clone, Default, Hash)]
pub struct Page {
    pub id: u32,
    pub host: String,
    pub url: String,
    pub title: String,
    /// What the page says about itself: its description and its headline.
    pub about: String,
    /// The tab it was opened from.
    pub from: u32,
    pub was: Option<String>,
    /// You put it there yourself, so there it stays.
    pub fixed: Option<String>,
    /// It was open already when you moved others like it, so that says nothing about this one.
    pub before: bool,
}
/// A page you moved by hand: the next one like it goes to the same group.
#[derive(Clone, Default, Hash)]
pub struct Taught { pub host: String, pub words: Vec<String>, pub name: String }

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
    ("Travel", &["booking.com", "airbnb.com", "airbnb.se", "skyscanner.com", "skyscanner.net", "skyscanner.se", "kayak.com", "momondo.se", "momondo.com", "tripadvisor.com", "tripadvisor.se", "expedia.com", "hotels.com", "sas.se", "flysas.com", "norwegian.com", "ryanair.com", "sj.se", "tui.se", "ving.se", "apollo.se", "lonelyplanet.com", "getyourguide.com", "rome2rio.com", "japan-guide.com", "trainline.com", "omio.com", "wikivoyage.org"]),
    ("Food", &["ica.se", "koket.se", "arla.se", "recepten.se", "undertian.com", "allrecipes.com", "seriouseats.com", "bbcgoodfood.com", "epicurious.com", "foodora.se", "ubereats.com", "wolt.com", "coop.se", "willys.se", "mathem.se", "tasteline.com"]),
    ("Homes", &["hemnet.se", "booli.se", "zillow.com", "rightmove.co.uk", "idealista.com", "bostad.stockholm.se", "qasa.se", "samtrygg.se", "zoopla.co.uk", "realtor.com"]),
    ("Jobs", &["arbetsformedlingen.se", "indeed.com", "glassdoor.com", "jobbsafari.se", "ledigajobb.se", "monster.com"]),
    ("Cars", &["bytbil.com", "bilweb.se", "wayke.se", "kvd.se", "autotrader.com", "autoscout24.com", "transportstyrelsen.se", "tesla.com"]),
    ("Health", &["1177.se", "kry.se", "doktor.se", "webmd.com", "mayoclinic.org", "nhs.uk", "apoteket.se", "apotea.se", "healthline.com"]),
    ("Sport", &["espn.com", "svenskafans.com", "fotbollskanalen.se", "strava.com", "fifa.com", "uefa.com", "nba.com", "nhl.com", "flashscore.com", "formula1.com"]),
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
    ("Travel", &["flight", "flights", "hotel", "hotels", "hostel", "itinerary", "travel", "trip", "vacation", "airport", "visa", "sightseeing", "flyg", "hotell", "resa", "resor", "semester", "biljetter", "things to do", "rail pass", "att göra i"]),
    ("Food", &["recipe", "recipes", "cooking", "baking", "restaurant", "restaurants", "recept", "matlagning", "baka", "middag", "restaurang"]),
    ("Homes", &["apartment", "apartments", "mortgage", "real estate", "lägenhet", "bostad", "hyresrätt", "bostadsrätt", "bolån", "villa"]),
    ("Jobs", &["job", "jobs", "career", "careers", "resume", "cover letter", "salary", "jobb", "lediga jobb", "personligt brev", "sommarjobb", "lön"]),
    ("Health", &["symptoms", "treatment", "workout", "symptom", "behandling", "träning", "vårdcentral"]),
];

/// Sites that hold everything, so the words on the page say more than the site does.
const MIXED: &[&str] = &["youtube.com", "reddit.com", "google.com", "duckduckgo.com", "bing.com", "ecosia.org", "docs.google.com", "notion.so", "wikipedia.org", "x.com"];

/// Places and what belongs to them, so a page about Kyoto finds the one about Tokyo.
const PLACES: &[(&str, &[&str])] = &[
    ("Japan", &["tokyo", "kyoto", "osaka", "hokkaido", "sapporo", "hiroshima", "nara", "fuji", "shinkansen", "shibuya", "okinawa"]),
    ("Italy", &["italien", "rome", "rom", "milan", "milano", "venice", "venedig", "florence", "florens", "naples", "neapel", "sicily", "sicilien", "amalfi", "tuscany", "toscana"]),
    ("Spain", &["spanien", "madrid", "barcelona", "malaga", "málaga", "seville", "sevilla", "valencia", "mallorca", "ibiza", "tenerife", "gran canaria", "alicante", "marbella"]),
    ("France", &["frankrike", "paris", "nice", "lyon", "marseille", "bordeaux", "provence", "chamonix"]),
    ("Greece", &["grekland", "athens", "aten", "crete", "kreta", "santorini", "rhodos", "rhodes", "corfu", "korfu", "mykonos"]),
    ("Portugal", &["lisbon", "lissabon", "porto", "algarve", "madeira", "azores"]),
    ("Germany", &["tyskland", "berlin", "munich", "münchen", "hamburg", "cologne", "köln", "frankfurt"]),
    ("Britain", &["storbritannien", "england", "scotland", "skottland", "london", "edinburgh", "manchester", "liverpool"]),
    ("Thailand", &["bangkok", "phuket", "krabi", "chiang mai", "koh samui", "koh lanta"]),
    ("USA", &["new york", "los angeles", "san francisco", "las vegas", "miami", "chicago", "california", "kalifornien", "florida", "hawaii"]),
    ("Turkey", &["turkiet", "istanbul", "antalya", "alanya", "bodrum"]),
    ("Croatia", &["kroatien", "split", "dubrovnik", "zagreb", "hvar"]),
    ("Netherlands", &["nederländerna", "amsterdam", "rotterdam", "utrecht"]),
    ("Denmark", &["danmark", "copenhagen", "köpenhamn", "aarhus", "legoland"]),
    ("Norway", &["norge", "oslo", "bergen", "tromsø", "lofoten"]),
    ("Iceland", &["island", "reykjavik", "blue lagoon"]),
    ("Austria", &["österrike", "vienna", "wien", "salzburg", "innsbruck"]),
    ("Korea", &["sydkorea", "seoul", "busan", "jeju"]),
];
/// Words that say nothing about what a page is about. English, Swedish and what websites say of themselves.
const EMPTY: &str = "the and for with from that this your you our are was were has have had not all any can how what when where who why which will would should could into over under more most less best top new free now get got one two three first last next about after before between than then them they their there here out off own its it's is it in on of to by as at be do does did done if or an a i we he she my me us so no yes up down just only also very much many some such same other another each every both few back still even well way make made making use using used need needs want like love good great better big small old right left full part day days year years time today week month \
och att det som en ett på är av för med till den har de inte om jag men var sig från vi så kan man när år säger hon under också efter eller nu sin där vid mot ska skulle kommer ut får finns vara hade alla andra mycket än här då sedan över bara in blir upp även vad få två vill ha många hur mer går sverige detta nya procent skall hans utan sina något svenska allt första fick måste mellan blev bli dag någon några sitt stora varit dess del ta tre din ditt dina vår vårt våra er ert era bäst bästa hos oss dig mig allt samt eget andra \
home homepage page site website web www http https com net org html php index login log sign signup account official online app apps download welcome search results result watch video videos view news blog post posts article articles read reading guide guides tips review reviews list help support contact info information details overview dashboard settings profile inbox untitled document doc docs sheet file files share edit draft version update updates latest live open save buy price prices shop store sale order cart free shipping introduction intro tutorial part chapter episode season official wiki wikipedia encyclopedia english swedish language learn learning start getting started create easy simple complete ultimate step steps things everything explained part question questions answer answers forum thread comments reddit youtube google search sök sökresultat resultat hem startsida sida sidan logga logg konto köp pris priser butik handla nyheter artikel läs lär guide hjälp kontakt mina välkommen nytt gratis visa video inloggning";
/// Places where everything passes through: being opened from one of them says little.
const HUBS: &[&str] = &["youtube.com", "reddit.com", "x.com", "facebook.com", "instagram.com", "mail.google.com", "outlook.live.com", "news.ycombinator.com", "tiktok.com"];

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
fn empty() -> &'static HashSet<&'static str> { static E: std::sync::OnceLock<HashSet<&'static str>> = std::sync::OnceLock::new(); E.get_or_init(|| EMPTY.split_whitespace().collect()) }
/// One form for a word and its closest relatives: flights and flight, resor and resa.
fn stem(w: &str) -> String {
    let n = w.chars().count();
    for (end, least) in [("ingar", 8), ("arna", 8), ("erna", 8), ("orna", 8), ("ies", 7), ("ing", 7), ("ar", 6), ("er", 6), ("or", 6), ("en", 6), ("et", 6), ("es", 6), ("s", 5), ("a", 5), ("e", 5)] {
        if n >= least && let Some(s) = w.strip_suffix(end) { if end == "s" && s.ends_with('s') { return w.into() } return if end == "ies" { format!("{s}y") } else { s.into() } }
    }
    w.into()
}
fn split(s: &str) -> impl Iterator<Item = &str> { s.split(|c: char| !(c.is_alphanumeric() || matches!(c, '+' | '#' | '\'' | '’'))).map(|w| w.trim_matches(['\'', '’'])).filter(|w| !w.is_empty()) }
fn site_words(host: &str) -> Vec<String> { host.split('.').filter(|p| p.len() > 3).map(|p| p.replace('-', "")).collect() }

/// What a page is about: every word that says something, and how much it says.
struct About { words: HashMap<String, f32>, kind: Option<&'static str>, place: Option<&'static str>, repo: String, search: bool }
fn about(p: &Page) -> About {
    let host = p.host.to_lowercase();
    let url = url::Url::parse(&p.url).ok();
    let asked: String = url.iter().flat_map(|u| u.query_pairs()).filter(|(k, _)| matches!(&**k, "q" | "query" | "search_query" | "search" | "s" | "k" | "ss" | "text" | "term" | "destination")).map(|(_, v)| format!("{v} ")).collect();
    let path = url.as_ref().map(|u| percent_encoding::percent_decode_str(u.path()).decode_utf8_lossy().into_owned()).unwrap_or_default();
    let own = site_words(&host);
    let mut words: HashMap<String, f32> = HashMap::new();
    let mut take = |s: &str, n: f32| for w in split(s) {
        let low = w.to_lowercase();
        let long = low.chars().count();
        if long < 3 && !matches!(&*low, "ai" | "3d" | "c#" | "go") || long > 28 || empty().contains(&*low) || low.chars().all(|c| c.is_ascii_digit()) || own.iter().any(|o| *o == low) { continue }
        // Numbers and letters mixed are a picture or a session, unless they are short like a model.
        if long > 9 && low.chars().any(|c| c.is_ascii_digit()) { continue }
        let w = words.entry(stem(&low)).or_default();
        *w = w.max(n);
    };
    take(&asked, 1.0);
    take(&title(p), 0.95);
    take(&path.replace(['-', '_', '/', '.'], " "), 0.6);
    take(&p.about.chars().take(500).collect::<String>(), 0.5);
    let all = format!("{} {asked} {path} {}", p.title, p.about).to_lowercase();
    let place = PLACES.iter().map(|(n, l)| (*n, l.iter().copied().chain([&*n.to_lowercase()]).filter(|c| has(&all, c)).count())).filter(|x| x.1 > 0).max_by_key(|x| x.1).map(|x| x.0);
    if let Some(n) = place { words.insert(stem(&n.to_lowercase()), 1.0); }
    // On these, the first two steps of the address are one project.
    let repo = if ["github.com", "gitlab.com", "bitbucket.org"].iter().any(|s| on_site(&host, s)) { path.split('/').filter(|s| !s.is_empty()).take(2).collect::<Vec<_>>().join("/") } else { String::new() };
    About { words, kind: kind(p), place, repo: if repo.contains('/') { repo } else { String::new() }, search: !asked.is_empty() }
}
/// A title without the name of its site at the end.
fn title(p: &Page) -> String {
    let (own, mut t) = (site_words(&p.host), p.title.trim());
    for sep in [" - ", " | ", " – ", " — ", " · ", " • ", ": "] {
        if let Some((a, b)) = t.rsplit_once(sep) && sep != ": " && a.chars().count() > 3 {
            let b = b.to_lowercase().replace([' ', '-', '.'], "");
            if own.iter().any(|o| b.contains(o.as_str()) || o.contains(&b)) || b.chars().count() < 14 && a.chars().count() > b.chars().count() * 2 { t = a.trim() }
        }
    }
    t.trim_start_matches(|c: char| c == '(' || c == ')' || c.is_ascii_digit() || c == ' ').to_string()
}

/// What kind of site or page it is, when that is clear.
pub fn kind(p: &Page) -> Option<&'static str> {
    let host = p.host.to_lowercase();
    let mixed = MIXED.iter().any(|m| on_site(&host, m));
    let mut score: Vec<(&'static str, f32)> = vec![];
    let mut add = |name: &'static str, n: f32| match score.iter_mut().find(|s| s.0 == name) { Some(s) => s.1 += n, None => score.push((name, n)) };
    // The most specific site wins: music.youtube.com is Music, youtube.com is Watch.
    let site = SITES.iter().flat_map(|(n, l)| l.iter().map(move |s| (*n, *s))).filter(|(_, s)| on_site(&host, s)).max_by_key(|(_, s)| s.len());
    if let Some((name, s)) = site { add(name, if mixed && MIXED.contains(&s) { 1.5 } else { 6.0 }) }
    let title = p.title.to_lowercase();
    let path: String = url::Url::parse(&p.url).map(|u| format!("{} {}", u.path(), u.query().unwrap_or(""))).unwrap_or_default().to_lowercase().replace(['-', '_', '+', '/', '='], " ");
    let more = p.about.to_lowercase();
    for (name, words) in WORDS {
        let n = |t: &str| words.iter().filter(|w| has(t, w)).count() as f32;
        let n = n(&title) * 1.6 + n(&path) * 0.8 + n(&more).min(3.0) * 0.5;
        if n > 0.0 { add(name, n.min(5.0)) }
    }
    score.into_iter().filter(|s| s.1 >= 1.5).max_by(|a, b| a.1.total_cmp(&b.1)).map(|s| s.0)
}
/// The words to remember about a page you moved.
pub fn words(p: &Page) -> Vec<String> {
    let a = about(p);
    let mut l: Vec<_> = a.words.into_iter().filter(|w| w.1 >= 0.6).collect();
    l.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    l.truncate(12);
    l.into_iter().map(|w| w.0).chain(a.kind.map(|k| format!("={k}"))).collect()
}
/// The group you showed for pages like this one.
fn taught(p: &Page, a: &About, all: &[Taught]) -> Option<String> {
    all.iter().filter_map(|t| {
        let same = t.words.iter().filter(|w| a.words.get(*w).is_some_and(|n| *n >= 0.5)).count() as f32;
        let kind = a.kind.is_some_and(|k| t.words.iter().any(|w| w.strip_prefix('=') == Some(k)));
        let home = t.host == p.host;
        // From the same site, one word or the same kind of page is enough. From another one it takes more.
        let n = same * 0.5 + if home { 0.5 } else { 0.0 } + if kind { 0.3 } else { 0.0 } + if home && t.words.is_empty() { 0.5 } else { 0.0 };
        (n >= if home { 0.8 } else { 1.3 }).then_some((n, &t.name))
    }).max_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1.clone())
}

/// Puts every tab in a group, or in none. The same tabs always give the same answer.
pub fn sort(pages: &[Page], learned: &[Taught]) -> Vec<Option<String>> {
    let n = pages.len();
    let all: Vec<About> = pages.iter().map(about).collect();
    let mut out: Vec<Option<String>> = pages.iter().zip(&all).map(|(p, a)| p.fixed.clone().or_else(|| if p.before { None } else { taught(p, a, learned) })).collect();
    let placed: Vec<bool> = out.iter().map(Option::is_some).collect();
    // A word most tabs have tells them apart less.
    let mut df: HashMap<&str, f32> = HashMap::new();
    for a in &all { for w in a.words.keys() { *df.entry(w).or_default() += 1.0 } }
    let same = |i: usize, j: usize| -> f32 {
        let (a, b, p, q) = (&all[i], &all[j], &pages[i], &pages[j]);
        let mut topic = 0.0;
        for (w, x) in &a.words { if let Some(y) = b.words.get(w) {
            let much = df[&**w];
            topic += x * y * if n >= 8 && much > n as f32 * 0.6 { 0.35 } else { 1.0 };
        } }
        // The same word in two worlds, like an apple in a recipe and one on a desk.
        if let (Some(k), Some(l)) = (a.kind, b.kind) { if k != l && !["Watch", "Mail & docs", "News", "Social", "AI", "Shopping"].iter().any(|m| [k, l].contains(m)) { topic *= 0.55 } else if k == l && topic > 0.3 { topic += 0.25 } }
        let mut not = (-topic).exp();
        if !a.repo.is_empty() && a.repo == b.repo { not *= 0.25 }
        let (child, parent) = if p.from == q.id { (i, j) } else if q.from == p.id { (j, i) } else { (n, n) };
        if child < n {
            let hub = HUBS.iter().any(|h| on_site(&pages[parent].host, h));
            // Coming from there isn't enough on its own, unless it was a search.
            not *= if all[parent].search { 0.42 } else if hub { 0.92 } else { 0.62 };
        } else if p.from != 0 && p.from == q.from {
            // Two results of one search belong together almost as much as each does with the search.
            let of = pages.iter().position(|x| x.id == p.from);
            not *= match of { Some(o) if all[o].search => 0.6, Some(o) if !HUBS.iter().any(|h| on_site(&pages[o].host, h)) => 0.75, _ => 0.95 };
        }
        if p.host == q.host { not *= 0.88 }
        // Together once, it takes a little more to part them, so nothing jumps back and forth.
        if p.was.is_some() && p.was == q.was { not *= 0.85 }
        1.0 - not
    };
    let mut near = vec![vec![0.0_f32; n]; n];
    for i in 0..n { for j in i + 1..n { let s = if placed[i] || placed[j] { 0.0 } else { same(i, j) }; near[i][j] = s; near[j][i] = s } }
    // Closest first, two bunches at a time, as long as they are close on average.
    let mut bunches: Vec<Vec<usize>> = (0..n).filter(|i| !placed[*i]).map(|i| vec![i]).collect();
    loop {
        let mut best = (0.44, 0, 0);
        for a in 0..bunches.len() { for b in a + 1..bunches.len() {
            let s = bunches[a].iter().flat_map(|i| bunches[b].iter().map(move |j| (*i, *j))).map(|(i, j)| near[i][j]).sum::<f32>() / (bunches[a].len() * bunches[b].len()) as f32;
            if s > best.0 { best = (s, a, b) }
        } }
        if best.1 == best.2 { break }
        let more = bunches.remove(best.2);
        bunches[best.1].extend(more);
    }
    // What is left over joins others of its kind.
    let mut kinds: Vec<(&str, Vec<usize>)> = vec![];
    for b in bunches.iter().filter(|b| b.len() == 1) { if let Some(k) = all[b[0]].kind { match kinds.iter_mut().find(|x| x.0 == k) { Some(x) => x.1.push(b[0]), None => kinds.push((k, vec![b[0]])) } } }
    let mut used: HashSet<String> = out.iter().flatten().cloned().collect();
    bunches.retain(|b| b.len() > 1);
    bunches.sort_by_key(|b| (std::cmp::Reverse(b.len()), b.iter().min().copied()));
    for b in &bunches {
        let name = name(b, pages, &all);
        used.insert(name.clone());
        for i in b { out[*i] = Some(name.clone()) }
    }
    for (k, l) in kinds { if l.len() > 1 || used.contains(k) { for i in l { out[i] = Some(k.into()) } } }
    // Three or more from one site that fit nowhere else keep each other company.
    for i in 0..n { if out[i].is_none() && !pages[i].host.is_empty() {
        let l: Vec<usize> = (0..n).filter(|j| out[*j].is_none() && pages[*j].host == pages[i].host).collect();
        if l.len() >= 3 { for j in l { out[j] = Some(crate::store::site_name(&pages[i].host)) } }
    } }
    // One alone is no group, unless you made it.
    let mut count: HashMap<String, usize> = HashMap::new();
    for g in out.iter().flatten() { *count.entry(g.clone()).or_default() += 1 }
    for (g, p) in out.iter_mut().zip(pages) { if g.as_ref().is_some_and(|g| g.is_empty() || count[g] < 2 && p.fixed.is_none()) { *g = None } }
    out
}

/// What a bunch is called: the place, project, words or site that most of it shares.
fn name(b: &[usize], pages: &[Page], all: &[About]) -> String {
    let most = |n: usize| n * 5 >= b.len() * 3 && n >= 2;
    let count = |f: &dyn Fn(usize) -> bool| b.iter().filter(|i| f(**i)).count();
    let kind = b.iter().filter_map(|i| all[*i].kind).find(|k| most(count(&|i| all[i].kind == Some(k))));
    let place = b.iter().filter_map(|i| all[*i].place).find(|p| most(count(&|i| all[i].place == Some(p))));
    // A trip stays one when the page that made it one leaves.
    let travel = count(&|i| all[i].kind == Some("Travel")) > 0 || place.is_some_and(|p| b.iter().all(|i| pages[*i].was.as_deref() == Some(&*format!("{p} trip"))));
    if let Some(p) = place && (travel || kind.is_none()) { return if travel { format!("{p} trip") } else { p.into() } }
    if let Some(r) = b.iter().map(|i| &all[*i].repo).find(|r| !r.is_empty() && count(&|i| all[i].repo == **r) * 2 >= b.len()) { return r.rsplit('/').next().unwrap_or(r).chars().take(22).collect() }
    // Words as they are written in the titles, one or two at a time.
    let mut found: HashMap<String, (HashSet<usize>, String, f32)> = HashMap::new();
    for i in b {
        let p = &pages[*i];
        let asked: String = url::Url::parse(&p.url).ok().iter().flat_map(|u| u.query_pairs()).filter(|(k, _)| matches!(&**k, "q" | "query" | "search_query")).map(|(_, v)| v.into_owned()).collect::<Vec<_>>().join(" ");
        for s in [title(p), asked] {
            let l: Vec<&str> = split(&s).collect();
            let good = |w: &str| all[*i].words.contains_key(&stem(&w.to_lowercase()));
            for (k, w) in l.iter().enumerate() {
                let mut add = |key: String, show: String, n: f32| { let e = found.entry(key).or_insert_with(|| (HashSet::new(), show.clone(), n)); e.0.insert(*i); if show.chars().filter(|c| c.is_uppercase()).count() > e.1.chars().filter(|c| c.is_uppercase()).count() { e.1 = show } };
                let low = w.to_lowercase();
                if good(w) { add(stem(&low), w.to_string(), 1.0) }
                // Two that stand together say more, also when the second is short: MacBook Air, Logic Pro, iPhone 18.
                if let Some(x) = l.get(k + 1) && good(w) && !empty().contains(&*x.to_lowercase()) && x.chars().count() <= 14 { add(format!("{} {}", stem(&low), stem(&x.to_lowercase())), format!("{w} {x}"), 1.35) }
            }
        }
    }
    let was = |s: &str| b.iter().any(|i| pages[*i].was.as_deref().is_some_and(|w| w.eq_ignore_ascii_case(s)));
    let best = found.into_values().filter(|f| most(f.0.len()) && f.1.chars().count() <= 24).max_by(|x, y| {
        let n = |f: &(HashSet<usize>, String, f32)| f.0.len() as f32 * f.2 + if f.1.chars().next().is_some_and(char::is_uppercase) { 0.2 } else { 0.0 } + if was(&f.1) { 0.5 } else { 0.0 };
        n(x).total_cmp(&n(y)).then_with(|| y.1.cmp(&x.1))
    });
    if let Some(f) = best { let mut c = f.1.chars(); return c.next().map(|a| a.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() }
    if let Some(p) = place { return p.into() }
    if let Some(k) = kind { return k.into() }
    let host = &pages[b[0]].host;
    if b.iter().all(|i| pages[*i].host == *host) { return crate::store::site_name(host) }
    // Nothing they all share: called after the one the others came from.
    let first = b.iter().find(|i| b.iter().any(|j| pages[*j].from == pages[**i].id)).unwrap_or(&b[0]);
    split(&title(&pages[*first])).filter(|w| !empty().contains(&*w.to_lowercase())).take(2).collect::<Vec<_>>().join(" ").chars().take(24).collect::<String>()
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A line per tab: host, title, the rest of the address, the tab it came from (counted from 1).
    fn tabs(l: &[(&str, &str, &str, u32)]) -> Vec<Page> { l.iter().enumerate().map(|(i, (h, t, u, f))| Page { id: i as u32 + 1, host: h.to_string(), url: format!("https://{h}/{u}"), title: t.to_string(), from: *f, ..Default::default() }).collect() }
    fn groups(l: &[(&str, &str, &str, u32)]) -> Vec<String> { sort(&tabs(l), &[]).into_iter().map(Option::unwrap_or_default).collect() }
    fn one(host: &str, title: &str) -> Option<&'static str> { kind(&Page { host: host.into(), title: title.into(), url: format!("https://{host}/"), ..Default::default() }) }
    #[test]
    fn knows_kinds() {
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
        ] { assert_eq!(one(host, title), want, "{host} {title}") }
    }
    #[test]
    fn banks_and_shops_can_be_kept_apart() {
        let kind = |h: &str| apart(h).map(|k| k.name);
        assert_eq!([kind("internetbanken.swedbank.se"), kind("amazon.se"), kind("skatteverket.se"), kind("notswedbank.se")], [Some("Bank"), Some("Shopping"), None, None]);
        assert_eq!(one("nordea.se", ""), Some("Money"));
    }
    #[test]
    fn sorts_by_what_you_are_doing() {
        let g = groups(&[
            ("google.com", "flights to tokyo - Google Search", "search?q=flights+to+tokyo", 0),
            ("booking.com", "Hotels in Kyoto, Japan", "city/jp/kyoto.html", 0),
            ("youtube.com", "10 Things I Wish I Knew Before Visiting Japan - YouTube", "watch?v=abc", 0),
            ("japan-guide.com", "Japan Rail Pass", "e/e2361.html", 0),
            ("prisjakt.nu", "Sony WH-1000XM6 - Hitta bästa pris", "produkt.php?p=1", 0),
            ("rtings.com", "Sony WH-1000XM6 Review", "headphones/reviews/sony/wh-1000xm6", 0),
            ("reddit.com", "Sony WH-1000XM6 vs Bose QC Ultra : r/headphones", "r/headphones/comments/1", 0),
            ("github.com", "tokio-rs/tokio: A runtime for writing asynchronous Rust", "tokio-rs/tokio", 0),
            ("docs.rs", "tokio::sync - Rust", "tokio/latest/tokio/sync/index.html", 0),
            ("svt.se", "SVT Nyheter", "", 0),
        ]);
        assert_eq!(g[..4], ["Japan trip"; 4]);
        assert!(g[4].contains("Sony") && g[4] == g[5] && g[5] == g[6], "{g:?}");
        assert!(!g[7].is_empty() && g[7] == g[8] && g[7] != g[4], "{g:?}");
        assert_eq!(g[9], "");
    }
    #[test]
    fn sorts_swedish_school_work() {
        let g = groups(&[
            ("docs.google.com", "Gymnasiearbete: Franska revolutionen - Google Dokument", "document/d/1x", 0),
            ("sv.wikipedia.org", "Franska revolutionen – Wikipedia", "wiki/Franska_revolutionen", 0),
            ("so-rummet.se", "Franska revolutionens orsaker och följder", "kategorier/franska-revolutionen", 0),
            ("koket.se", "Klassisk carbonara", "klassisk-carbonara", 0),
            ("ica.se", "Pannkakor recept", "recept/pannkakor", 0),
            ("aftonbladet.se", "Aftonbladet", "", 0),
        ]);
        assert!(g[0].starts_with("Franska") && g[0] == g[1] && g[1] == g[2], "{g:?}");
        assert_eq!(g[3..], ["Food", "Food", ""]);
    }
    #[test]
    fn follows_the_tab_you_came_from() {
        let g = groups(&[
            ("google.com", "standing desk - Google Search", "search?q=standing+desk", 0),
            ("fully.example", "Jarvis Bamboo", "p/1", 1),
            ("uplift.example", "V3 Frame", "p/2", 1),
            ("reddit.com", "reddit", "", 0),
            ("oddity.example", "A strange clock", "", 4),
        ]);
        assert!(g[0].eq_ignore_ascii_case("standing desk") && g[0] == g[1] && g[1] == g[2], "{g:?}");
        assert_eq!(g[3..], ["", ""]);
    }
    #[test]
    fn one_word_in_two_worlds_stays_apart() {
        let g = groups(&[("ica.se", "Apple pie recipe", "recept/apple-pie", 0), ("developer.apple.com", "Apple Developer Documentation: Swift", "documentation", 0), ("koket.se", "Äppelpaj recept", "appelpaj", 0), ("docs.rs", "swift bindings", "swift", 0)]);
        assert_eq!((&*g[0], &*g[2]), ("Food", "Food"), "{g:?}");
        assert!(g[1] != "Food" && g[1] == g[3], "{g:?}");
    }
    #[test]
    fn learns_the_kind_of_page_not_the_site() {
        let t = tabs(&[("youtube.com", "Physics 1: Momentum lecture", "watch?v=1", 0), ("youtube.com", "Physics 2: Energy lecture", "watch?v=2", 0), ("youtube.com", "Funny cats compilation", "watch?v=3", 0)]);
        let l = [Taught { host: "youtube.com".into(), words: words(&t[0]), name: "Exam".into() }];
        assert_eq!(sort(&t, &l).iter().map(Option::as_deref).collect::<Vec<_>>(), [Some("Exam"), Some("Exam"), None]);
        let mut alone = tabs(&[("a.example", "Thing", "", 0)]);
        alone[0].fixed = Some("Mine".into());
        assert_eq!(sort(&alone, &[]), [Some("Mine".to_string())]);
    }
    #[test]
    fn taken_out_by_hand_stays_out() {
        let mut l = tabs(&[("en.wikipedia.org", "Kyoto - Wikipedia", "wiki/Kyoto", 0), ("japan-guide.com", "Japan Rail Pass (JR Pass)", "e/e2361.html", 0), ("sv.wikipedia.org", "Tokyo – Wikipedia", "wiki/Tokyo", 0)]);
        let first = sort(&l, &[]);
        assert_eq!(first, vec![Some("Japan trip".to_string()); 3]);
        for (p, g) in l.iter_mut().zip(first) { p.was = g }
        l[1].fixed = Some(String::new());
        let want = vec![Some("Japan trip".to_string()), None, Some("Japan trip".to_string())];
        // Also the next time, when nobody remembers it was in there.
        for _ in 0..2 { let now = sort(&l, &[]); assert_eq!(now, want); for (p, g) in l.iter_mut().zip(now) { p.was = g } }
    }
    #[test]
    fn is_steady() {
        let mut t = tabs(&[("github.com", "me/app: issue 1", "me/app/issues/1", 0), ("github.com", "me/app: pull 2", "me/app/pull/2", 0), ("svt.se", "Nyheter", "", 0), ("open.spotify.com", "Spotify", "", 0), ("soundcloud.com", "Discover", "", 0)]);
        let a = sort(&t, &[]);
        for (p, g) in t.iter_mut().zip(&a) { p.was = g.clone() }
        assert_eq!(a, sort(&t, &[]));
        assert_eq!(a, [Some("app"), Some("app"), None, Some("Music"), Some("Music")].map(|g| g.map(String::from)).to_vec());
        // A hundred tabs take no time to speak of.
        let many: Vec<Page> = (0..100).map(|i| Page { id: i + 1, host: format!("s{}.example", i % 30), title: format!("Topic{} something thing{i}", i % 12), url: format!("https://s{}.example/{i}", i % 30), ..Default::default() }).collect();
        let at = std::time::Instant::now();
        sort(&many, &[]);
        assert!(at.elapsed().as_millis() < 1500);
    }
}
