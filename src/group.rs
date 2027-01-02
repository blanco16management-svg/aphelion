//! Tab groups, worked out entirely on this computer: tabs that are about the same thing sit together, whatever site they are on.
//! What counts, strongest first: what you showed it, the words a page is about, what those words mean (see `sense.rs`), the search it came
//! from, and the kind of site.
//! There are only a few groups, and only clear ones: a tab in the wrong group is worse than one that stands on its own.
use crate::sense::{self, Meaning};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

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
    ("Music", &["spotify.com", "soundcloud.com", "splice.com", "genius.com", "bandcamp.com", "beatport.com", "beatstars.com", "native-instruments.com", "distrokid.com", "tunecore.com", "ableton.com", "music.apple.com", "music.youtube.com", "tidal.com", "logicprohelp.com", "slatedigital.com", "plugin-alliance.com", "landr.com", "last.fm", "deezer.com", "qobuz.com", "shazam.com", "musixmatch.com", "discogs.com", "rateyourmusic.com", "amuse.io", "soundtrap.com", "bandlab.com", "ultimate-guitar.com", "musescore.com", "waves.com", "izotope.com", "fabfilter.com"]),
    ("Code", &["github.com", "gitlab.com", "stackoverflow.com", "docs.rs", "crates.io", "npmjs.com", "developer.apple.com", "developer.mozilla.org", "vercel.com", "cloudflare.com", "railway.app", "supabase.com", "rust-lang.org", "swift.org", "pypi.org", "render.com", "bitbucket.org", "netlify.com", "codepen.io", "jsfiddle.net", "replit.com", "readthedocs.io", "w3schools.com", "digitalocean.com", "aws.amazon.com", "firebase.google.com", "console.cloud.google.com", "cloud.google.com", "docker.com", "kubernetes.io", "nodejs.org", "react.dev", "nextjs.org", "tailwindcss.com", "typescriptlang.org", "python.org", "go.dev", "kotlinlang.org", "developer.android.com", "developer.chrome.com", "webkit.org", "web.dev", "learn.microsoft.com", "appstoreconnect.apple.com", "stackexchange.com", "serverfault.com", "superuser.com", "postman.com", "sentry.io", "fly.io", "heroku.com", "leetcode.com", "codewars.com"]),
    ("AI", &["claude.ai", "chatgpt.com", "gemini.google.com", "perplexity.ai", "higgsfield.ai", "midjourney.com", "huggingface.co", "elevenlabs.io", "suno.com", "claude.com", "anthropic.com", "platform.claude.com", "openai.com", "platform.openai.com", "cursor.com", "replicate.com", "runwayml.com", "poe.com", "copilot.microsoft.com", "grok.com", "deepseek.com", "mistral.ai", "aistudio.google.com", "notebooklm.google.com", "udio.com"]),
    ("School", &["classroom.google.com", "exam.net", "studybee.io", "itslearning.com", "schoolsoft.se", "vklass.se", "unikum.net", "infomentor.se", "skolon.com", "ne.se", "binogi.se", "matteboken.se", "quizlet.com", "kahoot.com", "skolverket.se", "instructure.com", "ungforetagsamhet.se", "canvas.net", "khanacademy.org", "coursera.org", "duolingo.com", "wolframalpha.com", "geogebra.org", "desmos.com", "antagning.se", "studera.nu", "gymnasium.se", "csn.se", "nok.se", "gleerups.se", "blackboard.com", "moodle.org"]),
    ("Social", &["discord.com", "instagram.com", "tiktok.com", "x.com", "twitter.com", "reddit.com", "facebook.com", "snapchat.com", "web.whatsapp.com", "messenger.com", "threads.net", "linkedin.com", "threads.com", "pinterest.com", "pinterest.se", "bsky.app", "mastodon.social", "tumblr.com", "telegram.org", "web.telegram.org", "buffer.com", "bereal.com"]),
    ("Watch", &["youtube.com", "netflix.com", "twitch.tv", "svtplay.se", "tv4play.se", "disneyplus.com", "max.com", "primevideo.com", "viaplay.se", "vimeo.com", "hulu.com", "crunchyroll.com", "tv.apple.com", "dailymotion.com", "cmore.se", "play.tv2.no", "imdb.com", "letterboxd.com", "justwatch.com"]),
    ("Games", &["roblox.com", "steampowered.com", "epicgames.com", "steamcommunity.com", "itch.io", "minecraft.net", "ign.com", "nexusmods.com", "unrealengine.com", "playstation.com", "xbox.com", "nintendo.com", "gog.com", "curseforge.com", "modrinth.com", "chess.com", "lichess.org", "speedrun.com", "gamespot.com"]),
    ("Shopping", &["amazon.se", "amazon.com", "blocket.se", "tradera.com", "prisjakt.nu", "pricerunner.se", "webhallen.com", "inet.se", "zalando.se", "ikea.com", "elgiganten.se", "netonnet.se", "ebay.com", "thomann.de", "klarna.com", "aliexpress.com", "temu.com", "etsy.com", "walmart.com", "target.com", "bestbuy.com", "amazon.co.uk", "amazon.de", "zalando.com", "hm.com", "nike.com", "adidas.com", "adidas.se", "asos.com", "boozt.com", "cdon.se", "komplett.se", "kjell.com", "clasohlson.com", "jula.se", "biltema.se", "bauhaus.se", "hornbach.se", "jysk.se", "mio.se", "dustin.se", "apotea.se", "sweetwater.com", "vinted.se", "vinted.com", "sellpy.se", "newegg.com"]),
    ("Mail & docs", &["mail.google.com", "docs.google.com", "drive.google.com", "calendar.google.com", "outlook.live.com", "outlook.office.com", "notion.so", "icloud.com", "sheets.google.com", "proton.me", "mail.proton.me", "outlook.com", "office.com", "onedrive.live.com", "dropbox.com", "slides.google.com", "keep.google.com", "evernote.com"]),
    ("News", &["svt.se", "aftonbladet.se", "expressen.se", "dn.se", "svd.se", "omni.se", "bbc.com", "theverge.com", "macrumors.com", "sr.se", "bbc.co.uk", "cnn.com", "nytimes.com", "theguardian.com", "reuters.com", "apnews.com", "washingtonpost.com", "wsj.com", "ft.com", "bloomberg.com", "economist.com", "techcrunch.com", "wired.com", "arstechnica.com", "engadget.com", "9to5mac.com", "di.se", "gp.se", "sydsvenskan.se", "nrk.no", "aljazeera.com", "politico.com", "axios.com", "time.com", "theatlantic.com", "vox.com", "cnbc.com", "news.google.com", "news.sky.com", "independent.co.uk"]),
    ("Money", &["skatteverket.se", "verksamt.se", "stripe.com", "polar.sh", "bolagsverket.se"]),
    ("Money", BANKS),
    ("Travel", &["booking.com", "airbnb.com", "airbnb.se", "skyscanner.com", "skyscanner.net", "skyscanner.se", "kayak.com", "momondo.se", "momondo.com", "tripadvisor.com", "tripadvisor.se", "expedia.com", "hotels.com", "sas.se", "flysas.com", "norwegian.com", "ryanair.com", "sj.se", "tui.se", "ving.se", "apollo.se", "lonelyplanet.com", "getyourguide.com", "rome2rio.com", "japan-guide.com", "trainline.com", "omio.com", "wikivoyage.org", "flightradar24.com", "vr.fi", "hostelworld.com", "trivago.com", "trivago.se", "agoda.com", "viator.com", "resrobot.se", "sl.se", "vasttrafik.se", "interrail.eu"]),
    ("Food", &["ica.se", "koket.se", "arla.se", "recepten.se", "undertian.com", "allrecipes.com", "seriouseats.com", "bbcgoodfood.com", "epicurious.com", "foodora.se", "ubereats.com", "wolt.com", "coop.se", "willys.se", "mathem.se", "tasteline.com", "matprat.no", "godt.no", "bonappetit.com", "nytcooking.com", "foodnetwork.com", "jamieoliver.com", "hemkop.se", "systembolaget.se"]),
    ("Homes", &["hemnet.se", "booli.se", "zillow.com", "rightmove.co.uk", "idealista.com", "bostad.stockholm.se", "qasa.se", "samtrygg.se", "zoopla.co.uk", "realtor.com"]),
    ("Jobs", &["arbetsformedlingen.se", "indeed.com", "glassdoor.com", "jobbsafari.se", "ledigajobb.se", "monster.com"]),
    ("Cars", &["bytbil.com", "bilweb.se", "wayke.se", "kvd.se", "autotrader.com", "autoscout24.com", "transportstyrelsen.se", "tesla.com"]),
    ("Health", &["1177.se", "kry.se", "doktor.se", "webmd.com", "mayoclinic.org", "nhs.uk", "apoteket.se", "apotea.se", "healthline.com"]),
    ("Design", &["figma.com", "dribbble.com", "behance.net", "canva.com", "coolors.co", "fonts.google.com", "unsplash.com", "pexels.com", "awwwards.com", "mobbin.com", "framer.com", "adobe.com"]),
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
const MIXED: &[&str] = &["youtube.com", "reddit.com", "google.com", "duckduckgo.com", "bing.com", "ecosia.org", "docs.google.com", "notion.so", "wikipedia.org", "x.com", "stackexchange.com"];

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
const EMPTY: &str = "beginner beginners beginner's nybörjare explained explain förklarat förklaring väljer välja välj rätt visually ultimate complete definitive the and for with from that this your you our are was were has have had not all any can how what when where who why which will would should could into over under more most less best top new free now get got one two three first last next about after before between than then them they their there here out off own its it's is it in on of to by as at be do does did done if or an a i we he she my me us so no yes up down just only also very much many some such same other another each every both few back still even well way make made making use using used need needs want like love good great better big small old right left full part day days year years time today week month \
och att det som en ett på är av för med till den har de inte om jag men var sig från vi så kan man när år säger hon under också efter eller nu sin där vid mot ska skulle kommer ut får finns vara hade alla andra mycket än här då sedan över bara in blir upp även vad få två vill ha många hur mer går sverige detta nya procent skall hans utan sina något svenska allt första fick måste mellan blev bli dag någon några sitt stora varit dess del ta tre din ditt dina vår vårt våra er ert era bäst bästa hos oss dig mig allt samt eget andra \
home homepage page site website web www http https com net org html php index login log sign signup account official online app apps download welcome search results result watch video videos view news blog post posts article articles read reading guide guides tips review reviews list help support contact info information details overview dashboard settings profile inbox untitled document doc docs sheet file files share edit draft version update updates latest live open save buy price prices shop store sale order cart free shipping introduction intro tutorial part chapter episode season official wiki wikipedia encyclopedia english swedish language learn learning start getting started create easy simple complete ultimate step steps things everything explained part question questions answer answers forum thread comments reddit youtube google search sök sökresultat resultat hem startsida sida sidan logga logg konto köp pris priser butik handla nyheter artikel läs lär guide hjälp kontakt mina välkommen nytt gratis visa video inloggning";
/// Words that many pages have about themselves, whatever they are about. Two pages that share only these have nothing in common.
const COMMON: &str = "ability able access according account action activity actually additional address advanced again against agree ahead allow allowed almost along already always amazing among amount announce announced anyone anything apply area areas around arrive article ask available average away background based basic beautiful become becomes behind believe below benefit besides better beyond body book books bring brings brought browse building built business call called came care careful case cases category cause central century certain change changed changes check choice choose chosen city class clean clear click close code collection color colors come comes comfortable coming common community company companies compare complete concept condition conditions connect consider contain contains content context continue control convenient copy correct cost could count country countries course cover covered create created creating creative current currently custom customer customers daily data date deal deals deep deliver design designed detail detailed develop developed developer developers development device devices different digital direct directly discover discuss discussion display does done drive during early earth easily effect effective either else enable enough ensure enter entire environment especially essential even event events ever everyone everywhere exactly example examples excellent exclusive expect experience expert experts explore express extra face fact fall family famous fast faster favorite feature featured features feel field fields figure final finally find fine finish focus follow following force foreign forget form format former forms forward found frequently friend friends front fully function future gather general generally generation gets give given gives global goes going gone group groups grow growing grown guarantee half hand happen happened happy hard head hear heard heart held high higher highest highly hold hope hour hours house however huge human idea ideas image images important improve include included includes including increase independent individual industry innovative inside inspiration instead interest interested interesting international internet issue issues item items join joined keep keeping kind know known land language large larger later lead leader leading least leave less level light like likely limited line link links live lives living local location longer look looking lose lost lots main mainly major maker manage management manager market material maybe mean means media meet meeting member members mention message method might mind minute minutes miss mobile model models modern moment money month months morning move movement multiple name named names national native natural nature near nearly necessary network never next nice night nothing notice number numbers object offer offers offering office often once online onto opening option options order original originally others otherwise overall owner owned page pages particular partner partners pass past people perfect perform performance perhaps period person personal phone photo photos pick picture pictures piece place places plan plans platform play player please plus point points policy popular position possible power powerful practice premium present press pretty previous primary privacy private probably problem problems process product products production professional professionals program project projects promise proper protect provide provided provider provides public publish published pure purpose quality quick quickly quite range rate rather reach ready real really reason receive recent recently recommend recommended record reduce region regular related relationship release released reliable remember remove report reports require required research resource resources response rest return role room rule rules running safe safety said sample save scale school science screen second section secure security seem seen select selection send sense series serious serve service services session several short should showing shown shows side sign significant similar simply since single site sites situation size skill skills small smart social society software solution solutions someone something sometimes soon sound source space speak special specific speed spend stand standard star state statement states status stay stop story stories street strong structure stuff style subject success successful such suggest suitable summer sure surface switch system systems table take takes talk task team teams technical technology tell term terms text thank thanks themselves thing think third though thought thousand through throughout tiny together told tool tools topic topics total touch toward town track trade traditional train trust truth turn type types typical under understand unique united unless until upon useful user users usually valid value variety various version versions view views visit visitor visitors voice wait walk wall warm watch wear week weeks weight west wheel whether white whole wide wild wind window winter within without woman women wonderful word words work worked working works world worldwide worry worth write writer writing written wrong young breaking headline headlines coverage analysis opinion million millions billion percent hundreds thousands newsletter subscribe subscription follow followers trending viral member membership register sponsored advertisement cookie cookies javascript browser enabled disabled loading error untitled unknown undefined pro max plus ultra mini lite \
aktuella aktuellt alltid allmän annan annat använda användare användning arbeta arbete barn behov behöver betala bland bara beskrivning besök betyder bild bilder bild bland bort bra butiker byta börja börjar datum dagens dagligen därför digital direkt efter egen egna enda enkel enkelt enligt erbjuda erbjudande erbjudanden erbjuder exempel fakta familj fanns fler flera flest fokus fram framför framtid fråga frågor från funktion funktioner färg följ följa för företag förslag först före förbättra genom ger gemensam gjort göra gör gott grupp gånger gärna handla helt hela hitta hittar hjälpa hjälper håll hög höga högre ihop innehåll innan inne inspiration inte intresse kanske klar klart komma kommun kostar kostnad kund kunder kunna kvalitet känna lagt land ledande leta leverans lite ligger liten lång långt läget lägg lägga länk länkar lätt lösning lösningar medlem medlemmar mest minst möjlighet möjligheter mål måste nära nästa närmare olika område omkring ordning person personer personlig plats platser polis populära populär produkter produkt program projekt prova på redan regler rätt samla samling samma samtidigt senast senaste service sidor skapa skapar ska skillnad skriva slut små smart snabb snabbt som speciellt ställa stor större största stöd svar svensk svenskt system säker säkert säljer sätt söka så tack tid tidigare tidning tillbaka tillgänglig tillsammans tips titta tjänst tjänster total trygg tycker tänk under unik upptäck uppdaterad uppgifter utbud utveckling vanliga varandra varför varje vecka veckans veta vidare viktigt viktig väl välj välja världen värld åtgärder återvänd öppna öppet";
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
fn empty() -> &'static HashSet<&'static str> { static E: std::sync::OnceLock<HashSet<&'static str>> = std::sync::OnceLock::new(); E.get_or_init(|| EMPTY.split_whitespace().chain(COMMON.split_whitespace()).collect()) }
/// How much it says that two pages share this word. Long ones, and those with a number in them, hardly ever come up by chance.
fn rare(w: &str) -> f32 {
    if w.len() > 2 && w.chars().any(|c| c.is_ascii_digit()) { return 1.0 }
    match w.chars().count() { ..=2 => 0.35, 3 => 0.45, 4 => 0.68, 5 => 0.85, 6 | 7 => 0.95, _ => 1.0 }
}
/// What a site is called: the way it says it itself, or after its address.
fn site_name(host: &str, brands: &HashMap<String, String>) -> String {
    // Something you are building on this computer has no name yet.
    let local = host.parse::<std::net::IpAddr>().is_ok() || matches!(host, "localhost" | "[::1]") || host.ends_with(".localhost") || host.ends_with(".local");
    brands.get(host).cloned().unwrap_or_else(|| if local { "Localhost".into() } else { crate::store::site_name(crate::net::site(host)) })
}
/// One form for a word and its closest relatives: flights and flight, resor and resa.
fn stem(w: &str) -> String {
    let n = w.chars().count();
    // Whose it is, in Swedish: revolutionens is about the same thing as revolutionen.
    if n >= 8 && let Some(s) = w.strip_suffix('s') && ["en", "et", "arna", "erna", "orna"].iter().any(|e| s.ends_with(e)) { return stem(s) }
    for (end, least) in [("ingar", 8), ("arna", 8), ("erna", 8), ("orna", 8), ("ies", 7), ("ing", 7), ("ar", 6), ("er", 6), ("or", 6), ("en", 6), ("et", 6), ("es", 6), ("s", 5), ("a", 5), ("e", 5)] {
        if n >= least && let Some(s) = w.strip_suffix(end) { if end == "s" && s.ends_with('s') { return w.into() } return if end == "ies" { format!("{s}y") } else { s.into() } }
    }
    w.into()
}
fn split(s: &str) -> impl Iterator<Item = &str> { s.split(|c: char| !(c.is_alphanumeric() || matches!(c, '+' | '#' | '\'' | '’'))).map(|w| w.trim_matches(['\'', '’'])).filter(|w| !w.is_empty()) }
fn site_words(host: &str) -> Vec<String> { host.split('.').filter(|p| p.len() > 3).map(|p| p.replace('-', "")).collect() }

/// What a page is about: every word that says something, and how much it says.
struct About { words: HashMap<String, f32>, kind: Option<&'static str>, /// Its site is of that kind, or several of its words are.
    sure: bool, place: Option<&'static str>, repo: String, /// What was searched for, on a page with results.
    asked: String, /// What all of it means together.
    means: Meaning }
fn asked(url: &str) -> String { url::Url::parse(url).ok().iter().flat_map(|u| u.query_pairs()).filter(|(k, _)| matches!(&**k, "q" | "query" | "search_query" | "search" | "s" | "k" | "ss" | "text" | "term" | "destination")).map(|(_, v)| v.into_owned()).filter(|v| v.chars().any(char::is_alphabetic)).collect::<Vec<_>>().join(" ") }
thread_local!(static KNOWN: RefCell<HashMap<u64, Rc<About>>> = RefCell::default());
/// The same as `about`, and only worked out again when something about the page changed.
fn known(p: &Page, brands: &HashMap<String, String>) -> Rc<About> {
    use std::hash::{Hash, Hasher};
    let mut h = std::hash::DefaultHasher::new();
    (&p.host, &p.url, &p.title, &p.about, brands.get(&p.host)).hash(&mut h);
    let key = h.finish();
    if let Some(a) = KNOWN.with_borrow(|k| k.get(&key).cloned()) { return a }
    let a = Rc::new(about(p, brands));
    KNOWN.with_borrow_mut(|k| { if k.len() >= 400 { k.clear() } k.insert(key, a.clone()); });
    a
}
/// Nothing of what the pages were about stays behind. For private windows.
pub fn forget() { KNOWN.with_borrow_mut(HashMap::clear) }
/// `brands`: what the sites call themselves at the end of their titles.
fn about(p: &Page, brands: &HashMap<String, String>) -> About {
    let host = p.host.to_lowercase();
    let asked = asked(&p.url);
    let path = url::Url::parse(&p.url).ok().map(|u| percent_encoding::percent_decode_str(u.path()).decode_utf8_lossy().into_owned()).unwrap_or_default();
    let own = site_words(&host);
    let mut words: HashMap<String, f32> = HashMap::new();
    let mut means: Vec<(String, f32)> = vec![];
    let mut take = |s: &str, n: f32| for w in split(s) {
        let low = w.to_lowercase();
        let long = low.chars().count();
        if long < 3 && !matches!(&*low, "ai" | "3d" | "c#" | "go" | "pc" | "tv") || long > 28 || empty().contains(&*low) || low.chars().all(|c| c.is_ascii_digit()) || own.iter().any(|o| *o == low) { continue }
        // Numbers and letters mixed are a picture or a session, unless they are short like a model.
        if long > 9 && low.chars().any(|c| c.is_ascii_digit()) { continue }
        let w = words.entry(stem(&low)).or_default();
        *w = w.max(n);
        means.push((low, n));
    };
    // The headline comes first, and then what it says about itself.
    let (head, more) = p.about.split_once('\n').unwrap_or(("", &p.about));
    // A front page is about everything at once: the only thing it says is which site it is.
    let front = path.len() < 2 && asked.is_empty();
    take(&asked, 1.0);
    take(&title(p, brands), if front { 0.6 } else { 0.95 });
    if !front {
        take(head, 0.85);
        take(&path.replace(['-', '_', '/', '.'], " "), 0.6);
        take(&more.chars().take(700).collect::<String>(), 0.4);
    }
    // What a shop or a newspaper is called often says what it has: footlocker, fotbollskanalen. Not where everything is.
    if !MIXED.iter().chain(HUBS).any(|m| on_site(&host, m)) { means.extend(site_words(crate::net::site(&host)).into_iter().map(|w| (w, 0.5))) }
    if on_site(&host, "stackexchange.com") { means.extend(host.split('.').next().map(|w| (w.to_string(), 0.8))) }
    let kind = kinds(p);
    // Tokio is a city in Swedish, and a library for code on docs.rs.
    if let Some((k, much)) = kind && let Some(w) = KINDS.iter().find(|x| x.0 == k) { means.extend(w.1.split(' ').map(|w| (w.to_string(), if much >= 6.0 { 0.6 } else { 0.35 }))) }
    means.sort_by(|a, b| b.1.total_cmp(&a.1));
    let means = Meaning::of(means.iter().map(|m| (&*m.0, m.1)));
    let all = format!("{} {asked} {path} {}", p.title, if front { "" } else { &p.about }).to_lowercase();
    let place = PLACES.iter().map(|(n, l)| (*n, l.iter().copied().chain([&*n.to_lowercase()]).filter(|c| has(&all, c)).count())).filter(|x| x.1 > 0).max_by_key(|x| x.1).map(|x| x.0);
    if let Some(n) = place { words.insert(stem(&n.to_lowercase()), 1.0); }
    // On these, the first two steps of the address are one project.
    let repo = if ["github.com", "gitlab.com", "bitbucket.org"].iter().any(|s| on_site(&host, s)) { path.split('/').filter(|s| !s.is_empty()).take(2).collect::<Vec<_>>().join("/") } else { String::new() };
    About { words, kind: kind.map(|k| k.0), sure: kind.is_some_and(|k| k.1 >= 3.0), place, repo: if repo.contains('/') { repo } else { String::new() }, asked, means }
}
const ENDS: [&str; 6] = [" - ", " | ", " – ", " — ", " · ", " • "];
/// What a site puts at the end of most of its titles. Two pages that share only that are from the same site, and no more.
fn brands(pages: &[Page]) -> HashMap<String, String> {
    let end = |p: &Page| ENDS.iter().filter_map(|s| p.title.rfind(s).map(|i| (i, i + s.len()))).max().map(|(_, i)| p.title[i..].trim().to_string()).filter(|t| (2..=30).contains(&t.chars().count()));
    let mut seen: HashMap<(&str, String), u32> = HashMap::new();
    for p in pages { if let Some(e) = end(p) { *seen.entry((&p.host, e)).or_default() += 1 } }
    let all = |h: &str| pages.iter().filter(|p| p.host == h).count() as u32;
    seen.into_iter().filter(|x| x.1 > 1 && !x.0.0.is_empty() && x.1 * 2 > all(x.0.0)).map(|((h, e), _)| (h.to_string(), e)).collect()
}
/// A title without the name of its site at the end.
fn title(p: &Page, brands: &HashMap<String, String>) -> String {
    let (own, mut t) = (site_words(&p.host), p.title.trim());
    if let Some(b) = brands.get(&p.host) && let Some(a) = t.strip_suffix(b.as_str()) && let Some(a) = ENDS.iter().find_map(|s| a.strip_suffix(s)) { t = a.trim() }
    for sep in ENDS {
        if let Some((a, b)) = t.rsplit_once(sep) && a.chars().count() > 3 {
            let b = b.to_lowercase().replace([' ', '-', '.'], "");
            if own.iter().any(|o| b.contains(o.as_str()) || o.contains(&b)) || b.chars().count() < 14 && a.chars().count() > b.chars().count() * 2 { t = a.trim() }
        }
    }
    t.trim_start_matches(|c: char| c == '(' || c == ')' || c.is_ascii_digit() || c == ' ').to_string()
}

/// What kind of site or page it is, when that is clear.
#[cfg(test)]
pub fn kind(p: &Page) -> Option<&'static str> { kinds(p).map(|k| k.0) }
/// The same, and how much speaks for it.
fn kinds(p: &Page) -> Option<(&'static str, f32)> {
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
    score.into_iter().filter(|s| s.1 >= 1.5).max_by(|a, b| a.1.total_cmp(&b.1))
}
/// The words to remember about a page you moved.
pub fn words(p: &Page) -> Vec<String> {
    let a = about(p, &HashMap::new());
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

/// How alike two tabs have to be, and bunches of tabs on average.
const ALIKE: f32 = 0.4;
/// What a kind of site is about, in words the model knows. Nothing for those that can be about anything.
const KINDS: &[(&str, &str)] = &[("Music", "music song"), ("Code", "programming code software"), ("School", "school"), ("Games", "game games"), ("Money", "bank money"), ("Travel", "travel hotel flight"), ("Food", "recipe cooking"), ("Homes", "apartment housing"), ("Jobs", "jobs career"), ("Cars", "car cars"), ("Health", "symptoms treatment"), ("Design", "design"), ("Sport", "football sport")];
/// From how alike two meanings are to how much that speaks for one group: nothing below the first, and never more than the last.
/// `sharp`: how clearly a tab has to be about something, see `sense::belongs`. `topics`: how much the topics count, and how much the words themselves.
struct Feel { low: f32, high: f32, most: f32, alike: f32, name: f32, sharp: f32, clear: f32, topics: f32, votes: f32 }
const FEEL: Feel = Feel { low: 0.1, high: 0.62, most: 0.85, alike: ALIKE, name: 0.45, sharp: 16.0, clear: 0.64, topics: 0.82, votes: 0.65 };
#[cfg(test)]
thread_local!(static TRY: std::cell::Cell<Option<[f32; 7]>> = const { std::cell::Cell::new(None) });
fn feel() -> Feel {
    #[cfg(test)]
    if let Some([low, high, sharp, clear, topics, votes, alike]) = TRY.get() { return Feel { low, high, sharp, clear, topics, votes, alike, ..FEEL } }
    FEEL
}
/// Several tabs in one bunch: what they mean together, and how much there is to go by.
struct Bunch { tabs: Vec<usize>, means: Meaning, belongs: Vec<f32> }
/// Many tabs of these have nothing to do with each other: it takes three of them to be worth a group.
const LOOSE: &[&str] = &["Watch", "Mail & docs", "News", "Social"];
/// So many groups at the most: a few that are clear at a glance.
fn most(tabs: usize) -> usize { (tabs + 9) / 5 }

/// Puts every tab in a group, or in none. The same tabs always give the same answer.
pub fn sort(pages: &[Page], learned: &[Taught]) -> Vec<Option<String>> {
    let n = pages.len();
    let brands = brands(pages);
    let all: Vec<Rc<About>> = pages.iter().map(|p| known(p, &brands)).collect();
    let sites: Vec<&str> = pages.iter().map(|p| crate::net::site(&p.host)).collect();
    let mut out: Vec<Option<String>> = pages.iter().zip(&all).map(|(p, a)| p.fixed.clone().or_else(|| if p.before { None } else { taught(p, a, learned) })).collect();
    let placed: Vec<bool> = out.iter().map(Option::is_some).collect();
    // A word most tabs have tells them apart less.
    let mut df: HashMap<&str, f32> = HashMap::new();
    for a in &all { for w in a.words.keys() { *df.entry(w).or_default() += 1.0 } }
    let same = |i: usize, j: usize| -> f32 {
        let (a, b, p, q) = (&all[i], &all[j], &pages[i], &pages[j]);
        let (mut topic, mut faint, mut strong) = (0.0, 0.0, false);
        for (w, x) in &a.words { if let Some(y) = b.words.get(w) {
            let much = df[&**w];
            let v = x * y * rare(w) * if n >= 8 && much > n as f32 * 0.6 { 0.35 } else { 1.0 };
            // What both only mention somewhere is a hint, and never enough by itself.
            if *x < 0.6 && *y < 0.6 { faint += v } else { topic += v; strong = true }
        } }
        topic += f32::min(faint, if strong { 0.5 } else { 0.3 });
        // The same word in two worlds, like an apple in a recipe and one on a desk.
        if let (Some(k), Some(l)) = (a.kind, b.kind) { if k != l && !["Watch", "Mail & docs", "News", "Social", "AI", "Shopping"].iter().any(|m| [k, l].contains(m)) { topic *= 0.55 } else if k == l && topic > 0.3 { topic += if a.sure && b.sure { 0.25 } else { 0.1 } } }
        let mut not = (-topic).exp();
        if !a.repo.is_empty() && a.repo == b.repo { not *= 0.25 }
        let home = !sites[i].is_empty() && sites[i] == sites[j];
        let hub = |i: usize| HUBS.iter().any(|h| on_site(&pages[i].host, h));
        let (child, parent) = if p.from == q.id { (i, j) } else if q.from == p.id { (j, i) } else { (n, n) };
        if child < n {
            // What you opened from a search belongs to it. A link from any other page can lead anywhere, unless it stays on the site.
            not *= if !all[parent].asked.is_empty() { 0.42 } else if hub(parent) { 0.95 } else if home { 0.55 } else if topic > 0.15 { 0.65 } else { 0.85 };
        } else if p.from != 0 && p.from == q.from {
            // Two results of one search belong together almost as much as each does with the search.
            not *= match pages.iter().position(|x| x.id == p.from) { Some(o) if !all[o].asked.is_empty() => 0.6, Some(o) if !hub(o) && (home || topic > 0.15) => 0.75, _ => 0.95 };
        }
        if home { not *= 0.88 }
        // Together once, it takes a little more to part them, so nothing jumps back and forth.
        if p.was.is_some() && p.was == q.was { not *= 0.85 }
        1.0 - not
    };
    let mut near = vec![vec![0.0_f32; n]; n];
    for i in 0..n { for j in i + 1..n { let s = if placed[i] || placed[j] { 0.0 } else { same(i, j) }; near[i][j] = s; near[j][i] = s } }
    // Closest first, two bunches at a time, as long as they are close on average. What they mean is compared as a whole: one tab can be
    // about anything, and three that agree make it clear.
    let feel = feel();
    let mut bunches: Vec<Bunch> = (0..n).filter(|i| !placed[*i]).map(|i| Bunch { tabs: vec![i], means: all[i].means.clone(), belongs: all[i].means.belongs(feel.sharp, feel.clear, feel.votes) }).collect();
    let close = |a: &Bunch, b: &Bunch| {
        let said = a.tabs.iter().flat_map(|i| b.tabs.iter().map(move |j| (*i, *j))).map(|(i, j)| near[i][j]).sum::<f32>() / (a.tabs.len() * b.tabs.len()) as f32;
        let both: f32 = a.belongs.iter().zip(&b.belongs).map(|(a, b)| a * b).sum();
        let meant = ((both * feel.topics + sense::alike(&a.means.at, &b.means.at) * (1.0 - feel.topics) - feel.low) / (feel.high - feel.low)).clamp(0.0, 1.0) * feel.most * (a.means.heard.min(b.means.heard) / 0.8).min(1.0);
        // One project is a thing of its own. Something else about code belongs beside it, not in it.
        let project = |x: &Bunch| x.tabs.len() > 1 && x.tabs.iter().all(|i| !all[*i].repo.is_empty() && all[*i].repo == all[x.tabs[0]].repo);
        let meant = if project(a) || project(b) { meant * 0.45 } else { meant };
        1.0 - (1.0 - said) * (1.0 - meant)
    };
    let mut table: Vec<Vec<f32>> = bunches.iter().map(|a| bunches.iter().map(|b| close(a, b)).collect()).collect();
    loop {
        let mut best = (feel.alike, 0, 0);
        for a in 0..bunches.len() { for b in a + 1..bunches.len() { if table[a][b] > best.0 { best = (table[a][b], a, b) } } }
        let (_, a, b) = best;
        if a == b { break }
        let more = bunches.remove(b);
        table.remove(b);
        for r in &mut table { r.remove(b); }
        let one = &mut bunches[a];
        one.means.add(&more.means);
        one.belongs = one.means.belongs(feel.sharp, feel.clear, feel.votes);
        one.tabs.extend(more.tabs);
        for i in 0..bunches.len() { if i != a { let c = close(&bunches[a], &bunches[i]); table[a][i] = c; table[i][a] = c } }
    }
    // Every group there could be: its tabs, its name, and how clear it is. One without a name for it isn't clear.
    let mut found: Vec<(Vec<usize>, String, f32)> = vec![];
    let mut put = |b: Vec<usize>, name: String, sure: f32| match found.iter_mut().find(|f| f.1.eq_ignore_ascii_case(&name)) { Some(f) => f.0.extend(b), None => found.push((b, name, sure)) };
    let mut left: Vec<usize> = vec![];
    for Bunch { tabs: b, means, .. } in bunches {
        let topic = || means.about(feel.votes).first().filter(|t| t.1 > feel.name).map(|t| t.0.to_string());
        // "Shopping" and "Watch" say where something is, and so does the name of a site with everything on it, like Wikipedia. When it's clear what it is about, that says more.
        let host = &pages[b[0]].host;
        let place = |n: &str| n == "Shopping" || LOOSE.contains(&n) || MIXED.iter().any(|m| on_site(host, m)) && *n == *site_name(host, &brands);
        let name = if b.len() > 1 { name(&b, pages, &all, &brands).filter(|n| !place(n) || topic().is_none()).or_else(topic) } else { None };
        match name { Some(name) => { let all = b.iter().enumerate().flat_map(|(k, i)| b[k + 1..].iter().map(move |j| (*i, *j))).map(|(i, j)| near[i][j]); let s = all.clone().sum::<f32>() / all.count() as f32; put(b, name, 0.5 + s) } None => left.extend(b) }
    }
    let site = |i: usize| site_name(&pages[i].host, &brands);
    // Close to one of a group and of the same kind, or from the site the group is called after: it belongs there.
    left.retain(|i| {
        let mine = site(*i);
        let to = found.iter_mut().find(|f| f.1 == mine || all[*i].kind.is_some() && f.0.iter().any(|j| near[*i][*j] > 0.5 && all[*j].kind == all[*i].kind));
        to.map(|f| f.0.push(*i)).is_none()
    });
    // What is left over joins others of its kind.
    let mut kinds: Vec<(&str, Vec<usize>)> = vec![];
    for i in left.iter().filter(|i| all[**i].sure) { if let Some(k) = all[*i].kind { match kinds.iter_mut().find(|x| x.0 == k) { Some(x) => x.1.push(*i), None => kinds.push((k, vec![*i])) } } }
    let mut known: HashSet<String> = out.iter().flatten().cloned().collect();
    known.extend(found.iter().map(|f| f.1.clone()));
    let mut put = |b: Vec<usize>, name: String, sure: f32| match found.iter_mut().find(|f| f.1.eq_ignore_ascii_case(&name)) { Some(f) => f.0.extend(b), None => found.push((b, name, sure)) };
    for (k, l) in kinds {
        if !known.contains(k) && l.len() < if n >= 12 || LOOSE.contains(&k) { 3 } else { 2 } { continue }
        left.retain(|i| !l.contains(i));
        // All from one site: then that says more than what kind of site it is.
        let name = if !known.contains(k) && l.iter().all(|i| sites[*i] == sites[l[0]]) { site(l[0]) } else { k.into() };
        put(l, name, 0.4);
    }
    // Three or more from one site that fit nowhere else keep each other company.
    while let Some(i) = left.pop() {
        let mut l: Vec<usize> = left.iter().copied().filter(|j| !sites[i].is_empty() && sites[*j] == sites[i]).collect();
        left.retain(|j| !l.contains(j));
        l.push(i);
        if l.len() >= 3 { l.sort(); put(l, site(i), 0.3) }
    }
    // Your own always stay. Of the others only the clearest, and rather one that was there already.
    let clear = |f: &(Vec<usize>, String, f32)| f.0.len() as f32 * 0.5 + f.2 + if f.0.iter().filter(|i| pages[**i].was.as_ref() == Some(&f.1)).count() * 2 >= f.0.len() { 1.0 } else { 0.0 };
    let yours: HashSet<String> = out.iter().flatten().cloned().collect();
    found.sort_by(|a, b| (yours.contains(&b.1), clear(b)).partial_cmp(&(yours.contains(&a.1), clear(a))).unwrap_or(std::cmp::Ordering::Equal).then(a.0.iter().min().cmp(&b.0.iter().min())));
    let room = most(n);
    for (k, (b, name, _)) in found.into_iter().enumerate() { if k < room || yours.contains(&name) { for i in b { out[i] = Some(name.clone()) } } }
    // One alone is no group, unless you made it.
    let mut count: HashMap<String, usize> = HashMap::new();
    for g in out.iter().flatten() { *count.entry(g.clone()).or_default() += 1 }
    for (g, p) in out.iter_mut().zip(pages) { if g.as_ref().is_some_and(|g| g.is_empty() || count[g] < 2 && p.fixed.is_none()) { *g = None } }
    out
}

/// A name begins with a capital, unless it is written in a way of its own, like iPhone. Nothing shouts.
fn proper(s: &str) -> String {
    let loud = s.chars().filter(|c| c.is_alphabetic()).count() > 5 && !s.chars().any(char::is_lowercase);
    let s = if loud { s.to_lowercase() } else { s.to_string() };
    let own = s.split_whitespace().next().is_some_and(|w| w.chars().skip(1).any(char::is_uppercase));
    let mut c = s.chars();
    let s = if own { s } else { c.next().map(|a| a.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() };
    // Whole words only.
    if s.chars().count() <= 24 { return s }
    let cut: String = s.chars().take(25).collect();
    cut.rsplit_once(' ').map_or_else(|| s.chars().take(24).collect(), |c| c.0.to_string())
}
/// What a bunch is called: the place, project, words, search or kind that most of it shares. Nothing, when there is no such thing.
fn name(b: &[usize], pages: &[Page], all: &[Rc<About>], brands: &HashMap<String, String>) -> Option<String> {
    let most = |n: usize| n * 5 >= b.len() * 3 && n >= 2;
    let count = |f: &dyn Fn(usize) -> bool| b.iter().filter(|i| f(**i)).count();
    let kind = b.iter().filter_map(|i| all[*i].kind).find(|k| most(count(&|i| all[i].kind == Some(k))));
    let place = b.iter().filter_map(|i| all[*i].place).find(|p| most(count(&|i| all[i].place == Some(p))));
    // A trip stays one when the page that made it one leaves.
    let travel = count(&|i| all[i].kind == Some("Travel")) > 0 || place.is_some_and(|p| b.iter().all(|i| pages[*i].was.as_deref() == Some(&*format!("{p} trip"))));
    if let Some(p) = place && (travel || kind.is_none()) { return Some(if travel { format!("{p} trip") } else { p.into() }) }
    if let Some(r) = b.iter().map(|i| &all[*i].repo).find(|r| !r.is_empty() && most(count(&|i| all[i].repo == **r))) { return Some(proper(&r.rsplit('/').next().unwrap_or(r).replace(['-', '_'], " "))) }
    // Pages that say the very same thing are called just that, not by one word of it.
    let said = |i: usize| { let t = title(&pages[i], brands); ENDS.iter().filter_map(|s| t.rfind(s)).max().map_or(&*t, |at| &t[..at]).trim().to_string() };
    if let Some(t) = b.iter().map(|i| said(*i)).find(|t| (3..=24).contains(&t.chars().count()) && most(count(&|i| said(i) == *t))) { return Some(proper(&t)) }
    // Words as they are written in the titles, one or two at a time.
    let mut found: HashMap<String, (HashSet<usize>, String, f32)> = HashMap::new();
    for i in b {
        let p = &pages[*i];
        let head = p.about.split_once('\n').map_or("", |h| h.0);
        for s in [&*title(p, brands), &all[*i].asked, head] {
            let l: Vec<&str> = split(s).collect();
            // From one word to another as it stands there, with nothing but a space or a hyphen between them.
            let at = |w: &str| w.as_ptr() as usize - s.as_ptr() as usize;
            let span = |a: usize, b: usize| (a..b).all(|k| matches!(&s[at(l[k]) + l[k].len()..at(l[k + 1])], " " | "-")).then(|| &s[at(l[a])..at(l[b]) + l[b].len()]);
            let good = |w: &str| all[*i].words.contains_key(&stem(&w.to_lowercase()));
            for (k, w) in l.iter().enumerate() {
                let caps = |s: &str| s.split(' ').filter(|w| w.chars().next().is_some_and(char::is_uppercase) && w.chars().any(char::is_lowercase) || w.chars().any(|c| c.is_ascii_digit())).count();
                let mut add = |key: String, show: String, n: f32| { let e = found.entry(key).or_insert_with(|| (HashSet::new(), show.clone(), n)); e.0.insert(*i); if (caps(&show), e.1.len()) > (caps(&e.1), show.len()) { e.1 = show } };
                let low = w.to_lowercase();
                if good(w) { add(stem(&low), w.to_string(), 0.55 + 0.45 * rare(&stem(&low))) }
                // Two that stand together say more, also when the second is short: MacBook Air, Logic Pro, iPhone 18.
                let next = |k: usize| l.get(k).filter(|x| x.chars().count() <= 14 && !EMPTY.split_whitespace().any(|e| e == x.to_lowercase())).map(|x| stem(&x.to_lowercase()));
                if good(w) && let Some(x) = next(k + 1) && let Some(two) = span(k, k + 1) {
                    if let Some(y) = next(k + 2) && let Some(three) = span(k, k + 2) { add(format!("{} {x} {y}", stem(&low)), three.into(), 1.5) }
                    add(format!("{} {x}", stem(&low)), two.into(), 1.35)
                }
            }
        }
    }
    let was = |s: &str| b.iter().any(|i| pages[*i].was.as_deref().is_some_and(|w| w.eq_ignore_ascii_case(s)));
    let best = found.into_values().filter(|f| most(f.0.len()) && f.1.chars().count() <= 24).max_by(|x, y| {
        let n = |f: &(HashSet<usize>, String, f32)| f.0.len() as f32 * f.2 + if f.1.chars().next().is_some_and(char::is_uppercase) { 0.2 } else { 0.0 } + if was(&proper(&f.1)) { 0.5 } else { 0.0 };
        n(x).total_cmp(&n(y)).then_with(|| y.1.cmp(&x.1))
    });
    // A short word in small letters is hardly ever a name.
    if let Some(f) = best && (f.1.chars().count() > 3 || f.1.chars().all(char::is_uppercase) || kind.is_none()) { return Some(proper(&f.1)) }
    if let Some(p) = place { return Some(p.into()) }
    // Nothing they all share, but one search they came from.
    if let Some(i) = b.iter().find(|i| !all[**i].asked.is_empty() && b.iter().any(|j| pages[*j].from == pages[**i].id)) { return Some(proper(&all[*i].asked)) }
    // All from one site: that says more than what kind of site it is.
    let site = crate::net::site(&pages[b[0]].host);
    if !site.is_empty() && b.iter().all(|i| crate::net::site(&pages[*i].host) == site) { return Some(site_name(&pages[b[0]].host, brands)) }
    kind.filter(|k| b.iter().any(|i| all[*i].kind == Some(k) && all[*i].sure)).map(Into::into)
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
    /// The groups there are, each with its tabs (counted from 1).
    fn sets(l: &[(&str, &str, &str, u32)]) -> Vec<(String, Vec<usize>)> {
        let mut all: Vec<(String, Vec<usize>)> = vec![];
        for (i, g) in groups(l).into_iter().enumerate().filter(|g| !g.1.is_empty()) { match all.iter_mut().find(|a| a.0 == g) { Some(a) => a.1.push(i + 1), None => all.push((g, vec![i + 1])) } }
        all
    }
    fn has_set(all: &[(String, Vec<usize>)], name: &str, tabs: &[usize]) { assert!(all.iter().any(|a| a.0 == name && a.1 == tabs), "no {name} {tabs:?} in {all:?}") }
    #[test]
    fn a_link_to_somewhere_else_is_no_group() {
        // A front page says a bit of everything, and a link from there can lead anywhere.
        assert_eq!(sets(&[("bbc.com", "BBC Home - Breaking News, World News, US News, Sports", "", 0), ("apple.com", "Apple", "", 1), ("example.org", "Example Domain", "", 0)]), []);
        // Something you are building isn't about code just because it runs here.
        assert_eq!(sets(&[("developer.mozilla.org", "JavaScript | MDN", "en-US/docs/Web/JavaScript", 0), ("127.0.0.1", "The quiet room | Demo Times", "article", 0), ("github.com", "rust-lang/rust: Empowering everyone to build reliable software", "rust-lang/rust", 0)]), [("Code".to_string(), vec![1, 3])]);
        // One short word in common is no reason.
        assert_eq!(sets(&[("apple.com", "MacBook Pro", "macbook-pro", 0), ("logicprohelp.com", "Logic Pro stops after an update", "forum/1", 0)]), []);
    }
    #[test]
    fn twenty_tabs_become_a_few_clear_groups() {
        let all = sets(&[
            ("google.com", "flights to barcelona - Google Search", "search?q=flights+to+barcelona", 0),
            ("skyscanner.se", "Billiga flyg till Barcelona", "flyg/barcelona", 1),
            ("booking.com", "Hotels in Barcelona, Spain", "city/es/barcelona.html", 0),
            ("youtube.com", "Barcelona in 3 days - Travel guide - YouTube", "watch?v=b1", 0),
            ("github.com", "nova/aphelion: Pull request 12", "nova/aphelion/pull/12", 0),
            ("github.com", "Issues · nova/aphelion", "nova/aphelion/issues", 0),
            ("github.com", "Actions · nova/aphelion", "nova/aphelion/actions", 0),
            ("docs.rs", "objc2 - Rust", "objc2/latest/objc2", 0),
            ("webhallen.com", "Sony WH-1000XM6 hörlurar", "se/product/1", 0),
            ("rtings.com", "Sony WH-1000XM6 Review", "headphones/reviews/sony/wh-1000xm6", 0),
            ("reddit.com", "Sony WH-1000XM6 or Bose? : r/headphones", "r/headphones/comments/1", 0),
            ("mail.google.com", "Inbox (3) - Gmail", "mail/u/0", 0),
            ("svt.se", "SVT Nyheter", "", 0),
            ("example.org", "A page about nothing in particular", "x", 0),
            ("calendar.google.com", "Google Calendar - Week of December 21", "calendar/r", 0),
            ("en.wikipedia.org", "Otter - Wikipedia", "wiki/Otter", 0),
            ("weather.example", "Stockholm 5 days", "stockholm", 0),
            ("x.com", "Home / X", "home", 0),
            ("so-rummet.se", "Franska revolutionens orsaker", "kategorier/franska-revolutionen", 0),
            ("sv.wikipedia.org", "Franska revolutionen – Wikipedia", "wiki/Franska_revolutionen", 0),
        ]);
        has_set(&all, "Spain trip", &[1, 2, 3, 4]);
        has_set(&all, "Aphelion", &[5, 6, 7]);
        has_set(&all, "Sony WH-1000XM6", &[9, 10, 11]);
        has_set(&all, "Franska revolutionen", &[19, 20]);
        assert_eq!(all.len(), 4, "{all:?}");
    }
    #[test]
    fn never_more_groups_than_you_can_take_in() {
        let l: Vec<(String, String)> = (0..24).map(|i| (format!("s{i}.example"), format!("{} topic {i}", ["Giraffes", "Volcanoes", "Accordions", "Submarines", "Cathedrals", "Algebra", "Insomnia", "Mushrooms"][i % 8]))).collect();
        let l: Vec<(&str, &str, &str, u32)> = l.iter().map(|(h, t)| (&**h, &**t, "page", 0)).collect();
        let all = sets(&l);
        assert_eq!(all.len(), 6, "{all:?}");
        assert!(all.iter().all(|a| a.1.len() == 3), "{all:?}");
        // The ones that are there stay, also when another one is just as clear.
        let mut t = tabs(&l);
        let first = sort(&t, &[]);
        for (p, g) in t.iter_mut().zip(&first) { p.was = g.clone() }
        t.rotate_left(5);
        let again = sort(&t, &[]);
        assert!(t.iter().zip(&again).all(|(p, g)| p.was == *g), "{again:?}");
    }
    #[test]
    fn groups_have_names_a_person_would_give() {
        // One site is called by its name, several of a kind by the kind.
        assert_eq!(sets(&[("github.com", "a/one", "a/one", 0), ("github.com", "b/two", "b/two", 0), ("svt.se", "SVT", "", 0)]), [("GitHub".to_string(), vec![1, 2])]);
        assert_eq!(sets(&[("github.com", "a/one", "a/one", 0), ("docs.rs", "tokio - Rust", "tokio", 0), ("svt.se", "SVT", "", 0)])[0].0, "Code");
        assert_eq!(sets(&[("127.0.0.1", "The quiet room | Demo Times", "a", 0), ("127.0.0.1", "A walk by the lake | Demo Times", "b", 0), ("127.0.0.1", "Bread | Demo Times", "c", 0)]), [("Demo Times".to_string(), vec![1, 2, 3])]);
        // The first is a repository, which people write small.
        assert_eq!(sets(&[("github.com", "me/snow-film: issues", "me/snow-film/issues", 0), ("github.com", "me/snow-film: code", "me/snow-film", 0)]), [("Snow film".to_string(), vec![1, 2])]);
        // Opened from one search, without a word in common.
        assert_eq!(sets(&[("google.com", "standing desk - Google Search", "search?q=standing+desk", 0), ("fully.example", "Jarvis Bamboo", "p/1", 1), ("uplift.example", "V3 Frame", "p/2", 1)])[0].0, "Standing desk");
        for (is, want) in [("iPhone 18", "iPhone 18"), ("breaking news", "Breaking news"), ("BBC", "BBC"), ("SUMMER SALE", "Summer sale"), ("a very long name that nobody could read", "A very long name that")] { assert_eq!(proper(is), want) }
        // Nothing to call it: then it is no group either.
        assert_eq!(sets(&[("a.example", "Jarvis Bamboo", "p/1", 0), ("b.example", "V3 Frame", "p/2", 1)]), []);
    }
    #[test]
    fn a_few_pages_do_not_name_a_whole_address() {
        let t = |title: &'static str, u: &'static str| ("127.0.0.1", title, u, 0);
        let all = sets(&[t("The quiet room | Demo Times", "a"), t("White", "b"), t("Dark", "c"), t("Links", "d"), t("A form", "e"), t("The quiet room | Demo Times", "a2")]);
        assert!(!all.is_empty() && all.iter().all(|a| a.0 != "Demo Times"), "{all:?}");
    }
    #[test]
    fn pages_with_the_same_title_are_called_that() {
        let all = sets(&[("example.org", "Example Domain", "", 0), ("example.com", "Example Domain", "", 0), ("news.ycombinator.com", "Hacker News", "", 0)]);
        assert!(all.iter().all(|a| a.0 == "Example Domain"), "{all:?}");
    }
    #[test]
    fn one_site_you_look_around_on_stays_together() {
        let all = sets(&[("thomann.de", "Keyboards", "se/keyboards.html", 0), ("thomann.de", "Yamaha P-225", "se/yamaha_p225.html", 1), ("thomann.de", "Roland FP-30X", "se/roland_fp30x.html", 1), ("aftonbladet.se", "Aftonbladet", "", 0)]);
        assert_eq!(all, [("Thomann".to_string(), vec![1, 2, 3])]);
    }
    #[test]
    fn another_day_with_other_tabs() {
        let all = sets(&[
            ("classroom.google.com", "Matematik 2b - Classroom", "c/1", 0),
            ("youtube.com", "Andragradsekvationer - Matematik 2 - YouTube", "watch?v=m", 0),
            ("matteboken.se", "Andragradsekvationer (Matte 2, Algebra)", "lektioner/matte-2/algebra/andragradsekvationer", 0),
            ("open.spotify.com", "Discover Weekly | Spotify Playlist", "playlist/1", 0),
            ("youtube.com", "Funny cats compilation - YouTube", "watch?v=c", 0),
            ("tiktok.com", "TikTok - Make Your Day", "foryou", 0),
            ("instagram.com", "Instagram", "", 0),
            ("claude.ai", "New chat - Claude", "new", 0),
            ("claude.ai", "Fixing a bug in the menu - Claude", "chat/1", 0),
            ("claude.ai", "Ideas for a film - Claude", "chat/2", 0),
            ("amazon.se", "Amazon.se: USB-C kabel 2m", "s?k=usb-c+kabel+2m", 0),
            ("kjell.com", "USB-C-kabel 2 m - Kjell & Company", "se/produkter/usb-c-kabel", 0),
            ("clasohlson.com", "USB-C-kabel, 2 m | Clas Ohlson", "se/usb-c-kabel/p/1", 0),
            ("news.ycombinator.com", "Hacker News", "news", 0),
            ("someblog.example", "Why we moved away from microservices", "posts/microservices", 14),
            ("nytimes.com", "The New York Times - Breaking News, US News, World News", "", 0),
            ("hemnet.se", "Lägenhet 2 rum, Södermalm", "bostad/1", 0),
            ("smhi.se", "Väder Stockholm", "vader/stockholm", 0),
        ]);
        has_set(&all, "Claude", &[8, 9, 10]);
        assert!(all.iter().any(|a| a.1 == [11, 12, 13] && a.0.to_lowercase().contains("kabel")), "{all:?}");
        assert!(all.iter().any(|a| a.1 == [1, 2, 3] || a.1 == [2, 3]), "{all:?}");
        assert!(all.len() <= 4 && !all.iter().any(|a| a.1.iter().any(|i| [5, 15, 16, 17, 18].contains(i))), "{all:?}");
    }
    #[test]
    fn what_it_is_about_says_more_than_the_site() {
        let all = sets(&[("en.wikipedia.org", "Moon - Wikipedia", "wiki/Moon", 0), ("en.wikipedia.org", "Orbit - Wikipedia", "wiki/Orbit", 0), ("en.wikipedia.org", "Sun - Wikipedia", "wiki/Sun", 0), ("en.wikipedia.org", "Main Page", "wiki/Main_Page", 0)]);
        assert_eq!(all, [("Space".to_string(), vec![1, 2, 3])]);
    }
    #[test]
    fn is_steady() {
        let mut t = tabs(&[("github.com", "me/app: issue 1", "me/app/issues/1", 0), ("github.com", "me/app: pull 2", "me/app/pull/2", 0), ("svt.se", "Nyheter", "", 0), ("open.spotify.com", "Spotify", "", 0), ("soundcloud.com", "Discover", "", 0)]);
        let a = sort(&t, &[]);
        for (p, g) in t.iter_mut().zip(&a) { p.was = g.clone() }
        assert_eq!(a, sort(&t, &[]));
        assert_eq!(a, [Some("App"), Some("App"), None, Some("Music"), Some("Music")].map(|g| g.map(String::from)).to_vec());
        // A hundred tabs take no time to speak of.
        let many: Vec<Page> = (0..100).map(|i| Page { id: i + 1, host: format!("s{}.example", i % 30), title: format!("Topic{} something thing{i}", i % 12), url: format!("https://s{}.example/{i}", i % 30), ..Default::default() }).collect();
        let at = std::time::Instant::now();
        sort(&many, &[]);
        assert!(at.elapsed().as_millis() < 1500);
    }
    /// How often two tabs end up together the way a person would put them, over all tabs in a file of `test/tabs`: how many of the pairs made are
    /// right, how many of the right ones were made, and how many tabs are in a group they have nothing to do with.
    /// One tab of a day: the group a person would put it in (nothing: on its own), what it could sit beside without anybody minding, address, title.
    #[derive(Clone)]
    struct Tab { group: String, near: String, at: String, title: String }
    /// The days of a file, the way they are written there.
    fn days(file: &str) -> Vec<(String, Vec<Tab>)> {
        file.split("\n== ").skip(1).map(|d| { let (name, d) = d.split_once('\n').unwrap(); (name.to_string(), d.lines().filter(|l| !l.is_empty()).enumerate().map(|(k, l)| {
            let mut p = l.splitn(3, " ~ "); let [g, at, title] = [(); 3].map(|_| p.next().expect(l).to_string());
            let near = match g.trim_start_matches('-') { "" => format!("{name}{k}"), n => n.to_string() };
            Tab { group: if g.starts_with('-') { String::new() } else { g }, near, at, title }
        }).collect()) }).collect()
    }
    /// Two days at once, each with each, so that there are twice as many tabs about twice as many things.
    fn two(days: &[(String, Vec<Tab>)]) -> Vec<(String, Vec<Tab>)> { (0..days.len()).flat_map(|a| (a + 1..days.len()).map(move |b| (a, b))).map(|(a, b)| (format!("{} + {}", days[a].0, days[b].0), days[a].1.iter().chain(&days[b].1).cloned().collect())).collect() }
    /// Days put together by chance from a file with subjects, and the same ones every time.
    fn chance(file: &str, many: usize) -> Vec<(String, Vec<Tab>)> {
        let all: Vec<(&str, &str, Vec<(&str, &str)>)> = file.split("\n== ").skip(1).map(|d| { let (name, d) = d.split_once('\n').unwrap(); let (name, near) = name.trim_end_matches(')').split_once(" (").unwrap_or((name, "")); (name, near, d.lines().filter_map(|l| l.split_once(" ~ ")).collect()) }).collect();
        let (alone, all): (Vec<_>, Vec<_>) = all.into_iter().partition(|x| x.0 == "alone");
        let mut seed = 20270102_u64;
        let mut dice = |n: usize| { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; (seed >> 20) as usize % n };
        (0..many).map(|k| {
            let mut l: Vec<(u64, Tab)> = vec![];
            let mut had: Vec<usize> = vec![];
            for _ in 0..3 + dice(4) {
                let s = dice(all.len());
                if had.contains(&s) { continue }
                had.push(s);
                let (name, near, tabs) = &all[s];
                let skip = if tabs.len() > 3 { dice(tabs.len() * 2) } else { 99 };
                for (i, (at, title)) in tabs.iter().enumerate() { if i != skip { l.push((dice(1 << 30) as u64, Tab { group: name.to_string(), near: near.to_string(), at: at.to_string(), title: title.to_string() })) } }
            }
            for _ in 0..2 + dice(3) { let (at, title) = alone[0].2[dice(alone[0].2.len())]; if !l.iter().any(|x| x.1.at == at) { l.push((dice(1 << 30) as u64, Tab { group: String::new(), near: at.to_string(), at: at.to_string(), title: title.to_string() })) } }
            l.sort_by_key(|x| x.0);
            (format!("day {k}"), l.into_iter().map(|x| x.1).collect())
        }).collect()
    }
    /// Of the pairs it made, how many are right, of the pairs there are, how many it found, and of a hundred tabs, how many are in a group that
    /// is mostly about something else. `tell`: 1 prints every tab, 2 those that are wrong, 3 how many pairs of each subject were found.
    fn score(days: &[(String, Vec<Tab>)], tell: u8) -> (f32, f32, f32) {
        let (mut made, mut right, mut all, mut lost, mut tabs) = (0, 0, 0, 0, 0);
        let mut by: HashMap<&str, (u32, u32, HashSet<String>)> = HashMap::new();
        for (name, l) in days {
            let pages: Vec<Page> = l.iter().enumerate().map(|(i, t)| Page { id: i as u32 + 1, host: t.at.split('/').next().unwrap().into(), url: format!("https://{}", t.at), title: t.title.clone(), ..Default::default() }).collect();
            let got = sort(&pages, &[]);
            tabs += l.len();
            let want = |i: usize, j: usize| !l[i].group.is_empty() && l[i].group == l[j].group;
            let fine = |i: usize, j: usize| want(i, j) || l[i].near == l[j].near;
            for i in 0..l.len() {
                for j in i + 1..l.len() {
                    let g = got[i].is_some() && got[i] == got[j];
                    made += (g && (want(i, j) || !fine(i, j))) as u32; all += want(i, j) as u32; right += (g && want(i, j)) as u32;
                    if want(i, j) { let b = by.entry(&l[i].group).or_default(); b.0 += g as u32; b.1 += 1; if g { b.2.insert(got[i].clone().unwrap()); } }
                }
                let others: Vec<usize> = (0..l.len()).filter(|j| *j != i && got[i].is_some() && got[*j] == got[i]).collect();
                if !others.is_empty() && others.iter().filter(|j| fine(i, **j)).count() * 2 < others.len() { lost += 1 }
            }
            let odd = |i: usize| got[i].is_some() && (0..l.len()).any(|j| j != i && got[j] == got[i] && !fine(i, j));
            if tell == 1 || tell == 2 && (0..l.len()).any(odd) { println!("== {name}"); for i in (0..l.len()).filter(|i| tell == 1 || odd(*i)) { println!("   {:16} {:20} {:56} {}", l[i].group, got[i].as_deref().unwrap_or("-"), l[i].title, about(&pages[i], &HashMap::new()).means.about(FEEL.votes).iter().map(|t| format!("{} {:.2}", t.0, t.1)).collect::<Vec<_>>().join(", ")) } }
        }
        if tell == 3 { let mut by: Vec<_> = by.into_iter().collect(); by.sort_by(|a, b| (a.1.0 * b.1.1).cmp(&(b.1.0 * a.1.1)).then(a.0.cmp(b.0))); for (n, (f, a, names)) in by { let mut names: Vec<_> = names.into_iter().collect(); names.sort(); println!("   {:3} of 100  {n}: {}", f * 100 / a, names.join(", ")) } }
        (right as f32 / made.max(1) as f32, right as f32 / all as f32, lost as f32 * 100.0 / tabs as f32)
    }
    /// cargo test find_the_best -- --ignored --nocapture   Looks for the best settings. Only with try.txt and many.txt, never with the others.
    #[test]
    #[ignore]
    fn find_the_best() {
        let (one, more) = (days(include_str!("../test/tabs/try.txt")), chance(include_str!("../test/tabs/many.txt"), 120));
        let both = two(&one);
        let mut seed = 7_u64;
        let mut dice = |a: f32, b: f32| { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; a + (b - a) * ((seed >> 20) % 1000) as f32 / 1000.0 };
        let all: Vec<[f32; 7]> = (0..200).map(|_| [dice(0.0, 0.2), dice(0.35, 0.8), dice(8.0, 30.0), dice(0.35, 0.75), dice(0.5, 1.0), dice(0.0, 0.8), dice(0.38, 0.52)]).collect();
        let mut l: Vec<_> = std::thread::scope(|s| (0..8).map(|t| { let (all, one, both, more) = (&all, &one, &both, &more); s.spawn(move || all.iter().skip(t).step_by(8).map(|x| {
            TRY.set(Some(*x));
            sense::FORGET.set(40);
            let r = [score(one, 0), score(both, 0), score(more, 0)];
            (r.iter().map(|r| r.1 - 4.0 * (1.0 - r.0)).sum::<f32>() + r[2].1 - 4.0 * (1.0 - r[2].0), r, *x)
        }).collect::<Vec<_>>()) }).collect::<Vec<_>>().into_iter().flat_map(|t| t.join().unwrap()).collect());
        l.sort_by(|a, b| b.0.total_cmp(&a.0));
        for x in l.iter().take(12) { println!("{x:.3?}") }
    }
    /// TELL="many 3" cargo test like_a_person -- --nocapture
    #[test]
    fn like_a_person_would() {
        let tell = std::env::var("TELL").unwrap_or_default();
        let many = if tell.is_empty() { 40 } else { 200 };
        let [a, b, c] = [include_str!("../test/tabs/try.txt"), include_str!("../test/tabs/check.txt"), include_str!("../test/tabs/fresh.txt")].map(days);
        for (name, d) in [("try", &a), ("try twice", &two(&a)), ("check", &b), ("check twice", &two(&b)), ("fresh", &c), ("fresh twice", &two(&c)), ("many", &chance(include_str!("../test/tabs/many.txt"), many)), ("real", &chance(include_str!("../test/tabs/real.txt"), many))] {
            let (right, found, lost) = score(d, tell.rsplit_once(' ').filter(|t| t.0 == name).map_or(0, |t| t.1.parse().unwrap()));
            println!("{name}: {:.0} of 100 pairs right, {:.0} of 100 found, {lost:.1} of 100 tabs in a wrong group", right * 100.0, found * 100.0);
            // A wrong group is worse than none. Before it knew what words mean, it found 14 of 100 in "many", and 62 of 100 were right.
            assert!(right >= 0.9 && found >= 0.6 && lost < 5.0, "{name}");
        }
    }
    /// HEAR=christmas,gym cargo test what_it_hears -- --ignored --nocapture   What it makes of the tabs of some subjects.
    #[test]
    #[ignore]
    fn what_it_hears() {
        let want = std::env::var("HEAR").unwrap_or_default();
        for d in include_str!("../test/tabs/many.txt").split("\n== ").skip(1) {
            let (name, d) = d.split_once('\n').unwrap();
            if !want.split(',').any(|w| name.starts_with(w)) { continue }
            println!("== {name}");
            for (at, title) in d.lines().filter_map(|l| l.split_once(" ~ ")) {
                let m = about(&Page { host: at.split('/').next().unwrap().into(), url: format!("https://{at}"), title: title.into(), ..Default::default() }, &HashMap::new()).means;
                println!("   {title:60} {:.1} {}", m.heard, m.about(FEEL.votes).iter().map(|t| format!("{} {:.2}", t.0, t.1)).collect::<Vec<_>>().join(", "));
            }
        }
    }
    /// cargo test --release how_fast -- --ignored --nocapture
    #[test]
    #[ignore]
    fn how_fast() {
        let words = "The quick guide to everything you need to know about this, with pictures, prices, questions and answers from people who have done it before. Köp online med snabb leverans och fri retur.";
        let all: Vec<Page> = include_str!("../test/tabs/many.txt").lines().filter_map(|l| l.split_once(" ~ ")).enumerate().map(|(i, (at, title))| Page { id: i as u32 + 1, host: at.split('/').next().unwrap().into(), url: format!("https://{at}"), title: title.into(), about: format!("{title}\n{title} {words}"), ..Default::default() }).collect();
        for n in [1, 10, 30, 100, 200] { let t = [0, 1].map(|_| { let at = std::time::Instant::now(); sort(&all[..n], &[]); at.elapsed().as_secs_f64() * 1000.0 }); println!("{n} tabs: {:.2} ms, and again {:.2} ms", t[0], t[1]); forget() }
    }
}
