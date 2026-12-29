//! Passwords from another browser or from a password manager. Every one of them can save yours to a file, and the file you choose is all
//! that is read here: never another browser's own vault. What Aphelion has already stays as it is.
use crate::{app, plat, vault};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

pub struct Login { pub origin: String, pub user: String, pass: String }
/// `left`: how many can't be used here, because they have no secure address or no password.
#[derive(Default)]
pub struct Done { pub added: Vec<vault::Saved>, pub had: usize, pub left: usize, pub wrong: Option<String> }

/// The names of the columns. Chrome, Brave, Edge, Firefox, Safari, 1Password, Bitwarden and the others don't agree on them.
const PLACE: &[&str] = &["url", "login_uri", "website", "web site", "login url", "uri", "site"];
const NAME: &[&str] = &["username", "login_username", "user name", "user", "login", "login name"];
const PASS: &[&str] = &["password", "login_password"];
const MAIL: &[&str] = &["email", "e-mail"];

pub fn read(file: &Path) -> Result<(Vec<Login>, usize), String> {
    if file.metadata().map_err(|e| e.to_string())?.len() > 50_000_000 { return Err("That file is too large.".into()) }
    let mut data = std::fs::read(file).map_err(|e| e.to_string())?;
    // Safari packs everything it saves into one file.
    if data.starts_with(b"PK\x03\x04") {
        let is = |p: &Path| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("csv")) && !p.components().any(|c| c.as_os_str() == "__MACOSX");
        let all: Vec<Vec<u8>> = crate::ext::unzip(&data).unwrap_or_default().into_iter().filter(|f| is(&f.0)).map(|f| f.1).collect();
        data = all.iter().find(|d| std::str::from_utf8(d).is_ok_and(|t| logins(t).is_some())).cloned().ok_or(NONE)?;
    }
    // A letter that can't be read would make a wrong password out of a right one.
    let text = std::str::from_utf8(&data).map_err(|_| "Aphelion can’t read the letters in that file. Save it again as CSV, in UTF-8.")?;
    logins(text).filter(|l| !l.0.is_empty() || l.1 > 0).ok_or_else(|| NONE.into())
}
const NONE: &str = "There are no passwords in that file. Choose the CSV file that your other browser saved.";

fn logins(text: &str) -> Option<(Vec<Login>, usize)> {
    let text = text.trim_start_matches('\u{feff}');
    let head = text.lines().next()?;
    // Some countries write a list with semicolons.
    let by = [',', ';', '\t'].into_iter().max_by_key(|c| head.matches(*c).count())?;
    let mut all = rows(text, by).into_iter();
    let head: Vec<String> = all.next()?.iter().map(|c| c.trim().to_lowercase()).collect();
    let find = |names: &[&str]| names.iter().find_map(|n| head.iter().position(|h| h == n));
    let (place, pass, name, mail) = (find(PLACE)?, find(PASS)?, find(NAME), find(MAIL));
    let (mut out, mut at, mut left): (Vec<Login>, HashMap<vault::Saved, (usize, bool)>, usize) = (vec![], HashMap::new(), 0);
    for r in all {
        let cell = |i: Option<usize>| i.and_then(|i| r.get(i)).map_or("", String::as_str);
        let (pass, places) = (cell(Some(pass)), origins(cell(Some(place))));
        let user = [cell(name), cell(mail)].into_iter().map(str::trim).find(|u| !u.is_empty()).unwrap_or_default();
        if pass.is_empty() || places.is_empty() { left += 1; continue }
        for (origin, sure) in places {
            let l = Login { origin, user: user.into(), pass: pass.into() };
            // The same account twice: what was saved on a secure page counts, otherwise the first one.
            match at.get_mut(&(l.origin.clone(), l.user.clone())) {
                Some(old) => if sure && !old.1 { out[old.0] = l; old.1 = true },
                None => { at.insert((l.origin.clone(), l.user.clone()), (out.len(), sure)); out.push(l) }
            }
        }
    }
    Some((out, left))
}
/// Where it belongs, and whether it was a secure address as it stands. A site that was saved years ago without https has it by now, and
/// a password is never filled in without it. Password managers can have several addresses for one account.
fn origins(cell: &str) -> Vec<(String, bool)> {
    let web = |s: &str| s.starts_with("https://") || s.starts_with("http://");
    let mut out: Vec<(String, bool)> = vec![];
    for (i, s) in cell.split(',').map(str::trim).enumerate() {
        let full = if web(s) { s.to_string() } else if i == 0 && !s.is_empty() && !s.contains("://") { format!("https://{s}") } else { continue };
        let Ok(mut u) = url::Url::parse(&full) else { continue };
        let named = matches!(u.host(), Some(url::Host::Domain(d)) if d.contains('.') && !crate::net::is_onion(d));
        let sure = u.scheme() == "https" && web(s);
        if !web(s) && !named { continue }
        if u.scheme() == "http" && named && u.port().is_none() && u.set_scheme("https").is_err() { continue }
        if let Some(o) = vault::origin(u.as_str()) && !out.iter().any(|x| x.0 == o) { out.push((o, sure)) }
    }
    out
}
/// A cell in quotes can have everything in it, also new lines, and a quote twice.
fn rows(text: &str, by: char) -> Vec<Vec<String>> {
    let (mut all, mut row, mut cell, mut quoted) = (vec![], vec![], String::new(), false);
    let mut it = text.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '"' if quoted && it.peek() == Some(&'"') => { cell.push('"'); it.next(); }
            '"' if quoted => quoted = false,
            c if quoted => cell.push(c),
            '"' if cell.is_empty() => quoted = true,
            c if c == by => row.push(std::mem::take(&mut cell)),
            '\r' if it.peek() == Some(&'\n') => {}
            '\n' | '\r' => { row.push(std::mem::take(&mut cell)); all.push(std::mem::take(&mut row)) }
            c => cell.push(c),
        }
    }
    if !cell.is_empty() || !row.is_empty() { row.push(cell); all.push(row) }
    all.retain(|r| r.iter().any(|c| !c.is_empty()));
    all
}

type Then = Box<dyn FnOnce(Done)>;
thread_local! {
    /// The file you chose last, to delete it when you want that. Only this one, and no page can name another.
    static FILE: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
    static THEN: RefCell<Option<Then>> = const { RefCell::new(None) };
    /// Aphelion's own list didn't take them.
    static LOST: RefCell<Option<String>> = const { RefCell::new(None) };
}
fn put(l: &Login) -> Result<(), String> {
    // Nothing gets into the vault of whoever tests it at home.
    #[cfg(feature = "drive")]
    if std::env::var_os("GITHUB_ACTIONS").is_none() { return Ok(()) }
    plat::set_secret(&l.origin, &l.user, &l.pass)
}
/// The system's vault takes its time with hundreds of them, so that happens on the side.
pub fn keep(all: Vec<Login>, left: usize, file: PathBuf, then: impl FnOnce(Done) + 'static) {
    if THEN.with_borrow(Option::is_some) { return then(Done { wrong: Some("Aphelion is still busy with the last file.".into()), ..Default::default() }) }
    let known: HashSet<vault::Saved> = app::with(|a| a.store.borrow().all_accounts()).unwrap_or_default().into_iter().collect();
    let (old, new): (Vec<Login>, Vec<Login>) = all.into_iter().partition(|l| known.contains(&(l.origin.clone(), l.user.clone())));
    FILE.set(Some(file));
    THEN.set(Some(Box::new(then)));
    std::thread::spawn(move || {
        let (mut d, mut bad) = (Done { had: old.len(), left, ..Default::default() }, 0);
        for some in new.chunks(40) {
            let mut here: Vec<vault::Saved> = vec![];
            for l in some {
                // A vault that is closed stays closed. Nobody wants to be asked for it five hundred times.
                if bad > 2 { d.left += 1; continue }
                match put(l) { Ok(()) => { here.push((l.origin.clone(), l.user.clone())); bad = 0 } Err(e) => { d.wrong = Some(e); d.left += 1; bad += 1 } }
            }
            d.added.extend(here.iter().cloned());
            plat::agents::on_main(move || if let Err(e) = app::with(|a| a.store.borrow().add_accounts(&here)) { LOST.set(Some(e.to_string())) });
        }
        plat::agents::on_main(move || if let Some(f) = THEN.take() { d.wrong = LOST.take().or(d.wrong.take()); f(d) });
    });
}
/// Not to the trash: there everybody could still read it.
pub fn erase() -> bool { FILE.take().is_some_and(|f| std::fs::remove_file(f).is_ok()) }

#[cfg(test)]
mod tests {
    use super::*;
    fn found(t: &str) -> Vec<(String, String, String)> { logins(t).unwrap().0.into_iter().map(|l| (l.origin, l.user, l.pass)).collect() }
    fn one(o: &str, u: &str, p: &str) -> (String, String, String) { (o.into(), u.into(), p.into()) }
    #[test]
    fn every_browser_and_password_manager() {
        let is = [one("https://a.example", "nova", "p,1")];
        for t in [
            "name,url,username,password,note\na.example,https://a.example/login,nova,\"p,1\",\n",
            "\u{feff}\"url\",\"username\",\"password\",\"httpRealm\",\"formActionOrigin\",\"guid\"\r\n\"https://a.example\",\"nova\",\"p,1\",\"\",\"https://a.example\",\"{1}\"\r\n",
            "Title,URL,Username,Password,Notes,OTPAuth\nA (nova),https://a.example/,nova,\"p,1\",,\n",
            "Title,Url,Username,Password,OTPAuth,Favorite,Archived,Tags,Notes\nA,https://a.example,nova,\"p,1\",,false,false,,\n",
            "folder,favorite,type,name,notes,fields,reprompt,login_uri,login_username,login_password,login_totp\n,,login,A,,,0,https://a.example/x,nova,\"p,1\",\n",
            "type,name,url,email,username,password\nlogin,A,https://a.example,nova,,\"p,1\"\n",
            "Website;User name;Password\na.example;nova;p,1\n",
        ] { assert_eq!(found(t), is, "{t}") }
    }
    #[test]
    fn a_password_stays_exactly_as_it_is() {
        let t = "url,username,password\nhttps://a.example,u,\" a\"\"b;c\nd,é \"\nhttps://b.example,,\"\"\"\"\"\"\n";
        assert_eq!(found(t), [one("https://a.example", "u", " a\"b;c\nd,é "), one("https://b.example", "", "\"\"")]);
    }
    #[test]
    fn only_what_can_be_used_safely() {
        let t = "url,username,password\nandroid://x@com.app/,u,1\nhttp://10.0.0.1/,u,2\nhttps://a.example,u,\n,u,3\nnote,u,4\nhttp://old.example/login,u,5\nhttp://x.example:8080/,u,6\nhttp://localhost:3000/,u,7\n";
        let (l, left) = logins(t).unwrap();
        assert_eq!(l.iter().map(|l| (l.origin.as_str(), l.pass.as_str())).collect::<Vec<_>>(), [("https://old.example", "5"), ("http://localhost:3000", "7")]);
        assert_eq!(left, 6);
        assert!(logins("Title,Address\nA,https://a.example\n").is_none() && logins("").is_none());
    }
    #[test]
    fn twice_the_same_account() {
        // The secure one counts, wherever it stands, and then the first.
        let t = "url,username,password\nhttp://a.example,u,old\nhttps://a.example/b,u,new\nhttps://a.example/c,u,later\nhttps://a.example,v,other\n";
        assert_eq!(found(t), [one("https://a.example", "u", "new"), one("https://a.example", "v", "other")]);
        // One account with several addresses. A comma in an address doesn't make another one.
        assert_eq!(found("url,username,password\n\"https://a.example,https://b.example\",u,1\n\"https://c.example/x,d.example\",u,2\n").iter().map(|l| l.0.as_str()).collect::<Vec<_>>(), ["https://a.example", "https://b.example", "https://c.example"]);
    }
    #[test]
    fn files_that_are_no_help() {
        let dir = std::env::temp_dir().join(format!("aphelion-bring-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let try_it = |b: &[u8]| { let f = dir.join("p.csv"); std::fs::write(&f, b).unwrap(); read(&f) };
        assert!(try_it(b"hello").is_err() && try_it(b"").is_err() && try_it(b"PK\x03\x04junk").is_err() && try_it(b"url,username,password\n").is_err());
        assert!(try_it(b"url,username,password\nhttps://a.example,u,\xe9\n").err().unwrap().contains("UTF-8"));
        assert_eq!(try_it(b"url,username,password\nhttps://a.example,u,1\n").unwrap().0.len(), 1);
        assert!(read(&dir.join("none.csv")).is_err());
        std::fs::remove_dir_all(&dir).ok();
    }
}
