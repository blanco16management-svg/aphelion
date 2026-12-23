//! Saved logins. Passwords live in the system's own vault (the Mac keychain, or Windows Credential
//! Manager); Aphelion's own file only knows which accounts exist.
use crate::{app, plat};

/// Tried in Aphelion's isolated world on the main frame. Reports a login when a form is sent.
pub const CATCH_JS: &str = r#"(()=>{if(top!==window)return;const post=(a,v)=>(%POST%)('aphelionwatch',a,v);const vis=e=>e.getClientRects().length>0;let last='';
const grab=()=>{const p=[...document.querySelectorAll('input[type=password]')].filter(e=>e.value&&vis(e));if(!p.length)return;const w=p[p.length-1],all=[...(w.form||document).querySelectorAll('input')];
const before=all.slice(0,all.indexOf(w)).filter(e=>e.type==='text'||e.type==='email'||e.type==='tel').reverse();
const u=(all.find(e=>/username/.test(e.autocomplete)&&e.value)||before.find(e=>e.value)||[...document.querySelectorAll('input[type=email]')].find(e=>e.value))?.value||'';
const k=u+'\n'+w.value;if(k===last)return;last=k;post('login',JSON.stringify([u,w.value]))};
addEventListener('submit',grab,true);addEventListener('keydown',e=>{if(e.isTrusted&&e.key==='Enter')grab()},true);addEventListener('click',e=>{if(e.isTrusted&&e.target.closest?.('button,input[type=submit],[role=button]'))grab()},true)})()"#;

/// What in a page is a box for a password that doesn't exist yet: the page says so, there are two to fill in the same way, or the
/// page is one for making an account. A box for the password you have now never is.
macro_rules! fresh { () => { r#"const vis=e=>e.getClientRects().length>0&&!e.disabled&&!e.readOnly,fresh=e=>{const all=[...(e.form||document).querySelectorAll('input[type=password]')].filter(vis),i=all.indexOf(e),name=x=>x.name+' '+x.id+' '+x.autocomplete,now=x=>/current|old[-_ ]?pass|pass(word)?[-_ ]?old/i.test(name(x));
if(/new-password/.test(e.autocomplete))return true;if(i<0||now(e)||all.length>3)return false;if(all.length===3)return i>0;if(all.length===2)return i===1||!now(all[0]);
return/sign[-_ ]?up|regist|create[-_ ]?(an[-_ ]?)?account|new[-_ ]?account|join|skapa/i.test(location.pathname+' '+(e.form?(e.form.getAttribute('action')||'')+' '+e.form.id+' '+e.form.className:''))};"# } }
/// Says once in a page that you are about to choose a password.
pub const NEW_JS: &str = concat!("(()=>{if(top!==window)return;", fresh!(), r#"let said=false;addEventListener('focusin',e=>{const t=e.composedPath()[0];if(said||!(t instanceof HTMLInputElement)||t.type!=='password'||t.value||!vis(t)||!fresh(t))return;said=true;(%POST%)('aphelionwatch','newpass','')},true)})()"#);
/// Fills it in wherever it belongs, and gives back the name it is for and which of the two it was. Some sites take only letters and digits.
pub fn strong_js(origin: &str, pass: &[String; 2]) -> String {
    format!("(()=>{{if(top!==window||location.origin!=={})return null;{}const all=[...document.querySelectorAll('input[type=password]')].filter(e=>vis(e)&&fresh(e));if(!all.length)return null;\
        const set=(e,v)=>{{Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value').set.call(e,v);for(const t of['input','change'])e.dispatchEvent(new Event(t,{{bubbles:true}}))}};let pass;\
        for(pass of {}){{for(const e of all)set(e,e.maxLength>0?pass.slice(0,e.maxLength):pass);if(!all.some(e=>e.validity.patternMismatch))break}}\
        const f=[...(all[0].form||document).querySelectorAll('input')],text=e=>['text','email','tel'].includes(e.type)&&e.value,u=f.find(e=>/username|email/.test(e.autocomplete)&&e.value)||f.slice(0,f.indexOf(all[0])).filter(text).pop();return[u?u.value:'',all[0].value]}})()",
        serde_json::Value::from(origin), fresh!(), serde_json::json!(pass))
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

/// Still showing a password box means the login probably failed.
pub const STILL_JS: &str = "[...document.querySelectorAll('input[type=password]')].some(e=>e.getClientRects().length>0)";

/// Checks the address again inside the page, in case it changed after the click.
pub fn fill_js(origin: &str, user: &str, pass: &str) -> String {
    let j = |s: &str| serde_json::Value::from(s).to_string();
    format!(
        r#"(()=>{{if(top!==window||location.origin!=={o})return;const vis=e=>e.getClientRects().length>0&&!e.disabled&&!e.readOnly,set=(e,v)=>{{Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value').set.call(e,v);for(const t of['input','change'])e.dispatchEvent(new Event(t,{{bubbles:true}}))}};
const w=[...document.querySelectorAll('input[type=password]')].find(vis),all=[...((w&&w.form)||document).querySelectorAll('input')].filter(vis),text=e=>['text','email','tel'].includes(e.type);
const u=all.find(e=>/username/.test(e.autocomplete))||(w?all.slice(0,all.indexOf(w)).filter(text).pop():all.find(e=>e.type==='email'||(text(e)&&/user|mail|login|account/i.test(e.name+e.id))));
if(u&&{u})set(u,{u});if(w)set(w,{p})}})()"#,
        o = j(origin), u = j(user), p = j(pass)
    )
}

/// The part of an address a login belongs to. Only secure pages, or this Mac itself.
pub fn origin(url: &str) -> Option<String> {
    let u = url::Url::parse(url).ok()?;
    let safe = u.scheme() == "https" || (u.scheme() == "http" && matches!(u.host_str(), Some("localhost" | "127.0.0.1")));
    safe.then(|| u.origin().ascii_serialization())
}

pub fn accounts(origin: &str) -> Vec<String> {
    app::with(|a| a.store.borrow().accounts(origin)).unwrap_or_default()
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
    }
}
