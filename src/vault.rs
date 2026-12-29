//! Saved logins. Passwords live in the system's own vault (the Mac keychain, or Windows Credential
//! Manager); Aphelion's own file only knows which accounts exist.
use crate::{app, plat};

const BOXES: &str = include_str!("pages/boxes.js");
fn boxes(js: &str) -> String { js.replace("/*BOXES*/", BOXES) }

/// Runs in Aphelion's isolated world on the main frame. Reports a login when it is sent, where the field for one is that you are in,
/// and once in a page that you are about to choose a password.
pub fn page_js() -> String { format!("{}\n;{}", boxes(include_str!("pages/login.js")), boxes(NEW_JS)) }
const NEW_JS: &str = "(()=>{if(top!==window)return;/*BOXES*/let said=false;addEventListener('focusin',e=>{const t=e.composedPath()[0];if(said||!(t instanceof HTMLInputElement)||t.type!=='password'||t.value||!writes(t)||!fresh(t))return;said=true;(%POST%)('aphelionwatch','newpass','')},true)})()";
/// Fills it in wherever it belongs, and gives back the name it is for and which of the two it was. Some sites take only letters and digits.
pub fn strong_js(origin: &str, pass: &[String; 2]) -> String {
    boxes("(()=>{if(top!==window||location.origin!==%ORIGIN%)return null;/*BOXES*/const l=inputs(),all=l.filter(e=>e.type==='password'&&writes(e)&&fresh(e));if(!all.length)return null;\
        const set=(e,v)=>{Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value').set.call(e,v);for(const t of['input','change'])e.dispatchEvent(new Event(t,{bubbles:true,composed:true}))};let pass;\
        for(pass of %PASS%){for(const e of all)set(e,e.maxLength>0?pass.slice(0,e.maxLength):pass);if(!all.some(e=>e.validity.patternMismatch))break}\
        return[whose(l.filter(e=>e.value),all[0])?.value||'',all[0].value]})()")
        .replace("%ORIGIN%", &quoted(origin)).replace("%PASS%", &serde_json::json!(pass).to_string())
}
/// Three times six letters and digits, without the ones that look alike, and the same kind without anything between them.
pub fn strong() -> [String; 2] {
    let pick = |from: &[u8]| loop {
        let mut b = [0u8; 1];
        getrandom::fill(&mut b).expect("random numbers");
        // The rest of 256 would make the first ones a little more likely.
        if (b[0] as usize) < 256 / from.len() * from.len() { break from[b[0] as usize % from.len()] as char }
    };
    const SMALL: &[u8] = b"abcdefghjkmnpqrstuvwxyz";
    const BIG: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ";
    const DIGITS: &[u8] = b"23456789";
    let one = |n: usize| {
        let mut p: Vec<char> = (0..n).map(|_| pick(SMALL)).collect();
        // One big letter and two digits, in three different places.
        let spots: Vec<u8> = (0..n as u8).collect();
        let (a, mut b, mut c) = (pick(&spots), pick(&spots), pick(&spots));
        while b == a { b = pick(&spots) }
        while c == a || c == b { c = pick(&spots) }
        (p[a as usize], p[b as usize], p[c as usize]) = (pick(BIG), pick(DIGITS), pick(DIGITS));
        p
    };
    let parts = one(18);
    [parts.chunks(6).map(|c| c.iter().collect::<String>()).collect::<Vec<_>>().join("-"), one(16).into_iter().collect()]
}

/// Still showing a password box means the login probably failed. One that was only made invisible is gone.
pub fn still_js() -> String { boxes("(()=>{/*BOXES*/return inputs().some(e=>e.type==='password'&&seen(e)&&(!e.checkVisibility||e.checkVisibility({opacityProperty:true,visibilityProperty:true})))})()") }

fn quoted(s: &str) -> String { serde_json::Value::from(s).to_string() }
/// Says whether there was a field for the name, and one for the password.
pub fn fill_js(origin: &str, user: &str, pass: &str) -> String {
    // In one go, so that nothing in a name or a password can be taken for another place to fill in.
    let (mut out, js) = (String::new(), boxes(include_str!("pages/fill.js")));
    let mut parts = js.split('%');
    out += parts.next().unwrap_or_default();
    let mut open = false;
    for p in parts {
        let v = match p { "ORIGIN" => Some(origin), "USER" => Some(user), "PASS" => Some(pass), _ => None };
        match v { Some(v) => { out += &quoted(v); open = true } None => { if !std::mem::take(&mut open) { out.push('%') } out += p } }
    }
    out
}

/// The part of an address a login belongs to. Only secure pages, Tor's own sites, which Tor encrypts, or this computer itself.
pub fn origin(url: &str) -> Option<String> {
    let u = url::Url::parse(url).ok()?;
    let safe = u.scheme() == "https" || (u.scheme() == "http" && u.host_str().is_some_and(|h| matches!(h, "localhost" | "127.0.0.1") || crate::net::is_onion(h)));
    safe.then(|| u.origin().ascii_serialization())
}

/// A saved login: where it was saved, and the name.
pub type Saved = (String, String);
/// What can be filled in on this page: first what was saved right here, then what was saved elsewhere on the same site. Many sites
/// have you make your account at www and log in at accounts.
pub fn offers(url: &str) -> Vec<Saved> {
    let Some(here) = origin(url) else { return vec![] };
    pick(&here, app::with(|a| a.store.borrow().site_accounts(&here)))
}
fn pick(here: &str, all: Vec<Saved>) -> Vec<Saved> {
    let (mut own, other): (Vec<Saved>, Vec<Saved>) = all.into_iter().partition(|a| a.0 == here);
    let more: Vec<Saved> = other.into_iter().filter(|a| same_site(&a.0, here) && !own.iter().any(|o| o.1 == a.1)).collect();
    own.extend(more);
    own
}
pub fn accounts(origin: &str) -> Vec<String> {
    app::with(|a| a.store.borrow().accounts(origin)).unwrap_or_default()
}
/// Only between secure pages, and never between two customers of the same host, like a.github.io and b.github.io.
pub fn same_site(a: &str, b: &str) -> bool {
    let site = |o: &str| url::Url::parse(o).ok().filter(|u| u.scheme() == "https" && u.port().is_none()).and_then(|u| u.host_str().filter(|h| h.contains('.') && !crate::net::is_onion(h)).map(|h| crate::net::site(h).to_string()));
    a == b || site(a).is_some_and(|s| site(b) == Some(s))
}
pub fn save(origin: &str, user: &str, pass: &str) -> Result<(), String> {
    plat::set_secret(origin, user, pass)?;
    app::with(|a| a.store.borrow().add_account(origin, user)).map_err(|e| e.to_string())
}
pub fn remove(origin: &str, user: &str) {
    plat::drop_secret(origin, user);
    app::with(|a| a.store.borrow().remove_account(origin, user).ok());
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn logins_belong_to_one_exact_site() {
        assert_eq!(origin("https://a.se/login?x").as_deref(), Some("https://a.se"));
        assert_eq!(origin("https://a.se:8443/").as_deref(), Some("https://a.se:8443"));
        assert_ne!(origin("https://a.se/"), origin("https://evil.a.se/"));
        assert_eq!(origin("http://a.se/"), None);
        assert_eq!(origin("http://localhost:3000/").as_deref(), Some("http://localhost:3000"));
        assert_eq!(origin("data:text/html,x"), None);
        assert_eq!(origin("http://abc.onion/login").as_deref(), Some("http://abc.onion"));
    }
    #[test]
    fn logins_of_the_same_site_come_after_its_own() {
        let l = |a: &[(&str, &str)]| a.iter().map(|q| (q.0.to_string(), q.1.to_string())).collect::<Vec<_>>();
        let all = l(&[("https://shop.se", "ann"), ("https://shop.se", "bo"), ("https://login.shop.se", "ann"), ("https://notes.work.se", "ann"), ("http://localhost:3000", "dev"), ("https://shop.se:8443", "eve")]);
        assert_eq!(pick("https://login.shop.se", all.clone()), l(&[("https://login.shop.se", "ann"), ("https://shop.se", "bo")]));
        assert_eq!(pick("https://www.work.se", all.clone()), l(&[("https://notes.work.se", "ann")]));
        assert_eq!(pick("http://localhost:3000", all.clone()), l(&[("http://localhost:3000", "dev")]));
        assert_eq!(pick("https://shop.se:8443", all), l(&[("https://shop.se:8443", "eve")]));
        assert!(pick("https://b.github.io", l(&[("https://a.github.io", "x")])).is_empty() && pick("https://b.co.uk", l(&[("https://a.co.uk", "x")])).is_empty());
    }
    #[test]
    fn strong_passwords_are_strong_and_never_the_same() {
        let all: std::collections::HashSet<String> = (0..200).flat_map(|_| strong()).collect();
        assert_eq!(all.len(), 400);
        for p in &all {
            let n = |f: fn(&char) -> bool| p.chars().filter(f).count();
            assert_eq!((n(char::is_ascii_uppercase), n(char::is_ascii_digit)), (1, 2), "{p}");
            assert!(matches!((p.len(), n(|c| *c == '-')), (20, 2) | (16, 0)) && !p.contains(['l', 'I', 'O', '0', '1', 'o', 'i']), "{p}");
        }
    }
    #[test]
    fn values_cannot_break_out_of_the_script() {
        let js = fill_js("https://a.se", "u\"</script>", "p\\\");alert(1)//");
        assert!(js.contains(r#""p\\\");alert(1)//""#));
        // Nothing in them is a place to fill in, and nothing is lost.
        let js = fill_js("https://a.se", "50%PASS%", "%USER%ORIGIN%");
        assert!(js.contains(r#"set(u,"50%PASS%")"#) && js.contains(r#"set(w,"%USER%ORIGIN%")"#) && js.contains(r#"location.origin!=="https://a.se")"#), "{js}");
    }
}
