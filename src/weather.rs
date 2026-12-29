//! The weather on the home screen. You type a city, so nobody asks where you are. The forecast comes from the Norwegian weather
//! service by way of Aphelion's own server, so that service never sees who asks.
use crate::store::{Store, now};
use crate::{app, plat};
use serde_json::{Value, json};
use std::cell::Cell;

/// How long a forecast is good for, and how old the last one may be before nothing is better than it.
const FRESH: i64 = 40 * 60;
const STALE: i64 = 8 * 3600;
/// Every city with more than 15,000 people, the largest first. From GeoNames (CC BY 4.0), made with `server/places.py`.
const PLACES: &str = include_str!("places.txt");

/// Where it is, to about a kilometer. More isn't asked for, and isn't told.
fn spot(s: &Store) -> Option<String> {
    let p: Value = serde_json::from_str(&s.pref("weather_place")).ok()?;
    let (a, b) = (p["lat"].as_f64()?, p["lon"].as_f64()?);
    (a.abs() <= 90.0 && b.abs() <= 180.0).then(|| format!("{a:.2},{b:.2}"))
}
fn kept(s: &Store) -> Option<(i64, Value)> {
    let k: Value = serde_json::from_str(&s.get("weather")?).ok()?;
    (k["spot"].as_str() == spot(s).as_deref()).then(|| (k["at"].as_i64().unwrap_or(0), k["d"].clone()))
}
/// The last forecast, if it still says something.
pub fn last(s: &Store) -> Value { kept(s).filter(|k| now() - k.0 < STALE).map_or(Value::Null, |k| k.1) }

/// The home screen shows the weather and would like it new.
pub fn look() {
    // LOST: the last answer never came.
    thread_local! { static ASKED: Cell<i64> = const { Cell::new(0) }; static LOST: Cell<bool> = const { Cell::new(false) }; }
    let (at, old) = app::with(|a| { let s = a.store.borrow(); (spot(&s).filter(|_| s.on("home_weather")), kept(&s)) });
    let Some(at) = at else { return };
    if let Some((t, d)) = &old && now() - t < FRESH { return tell(d) }
    // Without a connection it asks again, but not all the time.
    if now() - ASKED.get() < 20 { return }
    ASKED.set(now());
    plat::fetch(&crate::cloud::at(&format!("weather/{at}")), move |d| {
        ASKED.set(0);
        let got = d.and_then(|d| serde_json::from_slice::<Value>(&d).ok()).filter(|v| v["hours"].as_array().is_some_and(|h| !h.is_empty()));
        // You may have chosen another city meanwhile.
        if app::with(|a| spot(&a.store.borrow())).as_deref() != Some(&*at) { return look() }
        match got {
            Some(d) => { LOST.set(false); app::with(|a| a.store.borrow().set("weather", &json!({"spot": at, "at": now(), "d": d}).to_string()).ok()); tell(&d); #[cfg(target_os = "macos")] plat::widgets::tell(); }
            None => {
                tell(&app::with(|a| last(&a.store.borrow())));
                // Mostly it was only for a moment. After that the home screen asks every few minutes.
                if !LOST.replace(true) { plat::later(3.0, || { ASKED.set(0); look() }) }
            }
        }
        ASKED.set(now());
    });
}
fn tell(d: &Value) {
    let js = format!("weather({})", d.to_string().replace('<', "\\u003c"));
    for w in app::windows().iter().filter(|w| !w.private) {
        for t in w.tabs.borrow().iter().filter(|t| *t.url.borrow() == crate::win::HOME) { if let Some(v) = &*t.view.borrow() { v.run(&js, false) } }
    }
}

/// Letters as you'd type them without the dots and lines.
fn plain(s: &str) -> String {
    s.chars().flat_map(char::to_lowercase).filter_map(|c| Some(match c {
        'à'..='å' | 'ā' | 'ă' | 'ą' => 'a', 'ç' | 'ć' | 'č' => 'c', 'ď' | 'đ' => 'd', 'è'..='ë' | 'ē' | 'ė' | 'ę' | 'ě' => 'e', 'ğ' => 'g', 'ì'..='ï' | 'ī' | 'ı' => 'i',
        'ł' => 'l', 'ñ' | 'ń' | 'ň' => 'n', 'ò'..='ö' | 'ø' | 'ō' | 'ő' => 'o', 'ř' => 'r', 'ś' | 'š' | 'ş' | 'ș' => 's', 'ť' | 'ţ' | 'ț' => 't', 'ù'..='ü' | 'ū' | 'ů' | 'ű' => 'u', 'ý' | 'ÿ' => 'y', 'ź' | 'ż' | 'ž' => 'z',
        '-' | '\u{2019}' | '\'' | '.' => ' ', '\u{300}'..='\u{36f}' => return None, c => c,
    })).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ")
}
/// The largest cities that begin with these letters, then those that do so in another language, then those with a word that does.
pub fn cities(q: &str) -> Vec<Value> {
    // "Paris, France" is Paris.
    let q = plain(&q.split(',').next().unwrap_or("").chars().take(60).collect::<String>());
    if q.is_empty() { return vec![] }
    let (mut first, mut second, mut then) = (vec![], vec![], vec![]);
    let word = format!(" {q}");
    for l in PLACES.lines() {
        let mut p = l.split('|');
        let (Some(name), Some(also), Some(land), Some(lat), Some(lon), Some(tz)) = (p.next(), p.next(), p.next(), p.next(), p.next(), p.next()) else { continue };
        // The other names are written the way you type them already.
        let own = plain(name);
        let to = if own.starts_with(&q) { &mut first } else if also.split(',').any(|n| n.starts_with(&q)) { &mut second } else if own.contains(&word) || also.contains(&word) { &mut then } else { continue };
        to.push(json!({"name": name, "land": land, "lat": lat.parse::<f64>().unwrap_or(0.0), "lon": lon.parse::<f64>().unwrap_or(0.0), "tz": tz}));
        if first.len() == 6 { break }
    }
    first.extend(second);
    first.extend(then);
    first.truncate(6);
    first
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_city_is_found_the_way_you_type_it() {
        let first = |q: &str| cities(q).first().map(|c| c["name"].as_str().unwrap().to_string());
        assert_eq!(first("stockh").as_deref(), Some("Stockholm"));
        for q in ["goteborg", "Göteborg", "Gothenburg"] { assert_eq!(first(q).as_deref(), Some("Gothenburg"), "{q}") }
        for (q, n) in [("münchen", "Munich"), ("koeln", "Köln"), ("cologne", "Köln"), ("københavn", "Copenhagen"), ("lon", "London"), ("malmo", "Malmö"), ("são p", "São Paulo"), ("łódź", "Łódź"), ("st. louis", "St. Louis")] { assert_eq!(first(q).as_deref(), Some(n), "{q}") }
        assert_eq!(first("Paris, France").as_deref(), Some("Paris"));
        assert_eq!(first("new york").as_deref(), Some("New York City"));
        assert_eq!(first("NYC").as_deref(), Some("New York City"));
        assert_eq!(first("  "), None);
        assert!(cities("a").len() <= 6);
        assert!(PLACES.lines().all(|l| l.split('|').count() == 6), "every line has its six parts");
    }
    #[test]
    fn only_a_rough_place_leaves_the_computer() {
        let s = Store::open(std::path::Path::new(":memory:")).unwrap();
        assert_eq!(spot(&s), None);
        s.set("weather_place", r#"{"name":"Stockholm","lat":59.32938,"lon":18.06871}"#).unwrap();
        assert_eq!(spot(&s).as_deref(), Some("59.33,18.07"));
        s.set("weather", &json!({"spot": "59.33,18.07", "at": now() - 60, "d": {"hours": [1]}}).to_string()).unwrap();
        assert_eq!(last(&s)["hours"][0], 1);
        // Another city, and what was known says nothing anymore.
        s.set("weather_place", r#"{"name":"Paris","lat":48.85,"lon":2.35}"#).unwrap();
        assert_eq!(last(&s), Value::Null);
    }
}
