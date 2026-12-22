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
    fn values_cannot_break_out_of_the_script() {
        let js = fill_js("https://a.se", "u\"</script>", "p\\\");alert(1)//");
        assert!(js.contains(r#""p\\\");alert(1)//""#));
    }
}
