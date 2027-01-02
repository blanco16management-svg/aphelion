//! Extensions on Windows. WebView2 runs them; here every profile's engine learns which ones there are, and an extension's small
//! window gets a place under the extensions button. Windows that are private or go through Tor have none.
use super::web::{Env, View};
use super::{hstr, later};
use crate::app::{self, with};
use crate::ext::{self, Ext, What};
use crate::ui::{Hit, r};
use crate::win::{Tab, Win};
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::*;
use windows::core::{BOOL, Interface, PWSTR};

pub const SCHEME: &str = "chrome-extension";
pub const SCHEMES: &[&str] = &[SCHEME];
pub fn scheme(_: &std::path::Path) -> &'static str { SCHEME }
pub const NEEDS: &str = "Extensions from the Chrome Web Store need a newer Microsoft Edge WebView2. Windows updates it by itself.";
/// WebView2 doesn't run them in private windows.
pub const PRIVATE: bool = false;
pub fn works() -> bool { true }
/// Only a small window can be opened from outside. The rest works by itself.
pub fn opens(e: &Ext) -> bool { e.popup.is_some() }
pub fn when_there(f: impl FnOnce() + 'static) { f() }
pub fn sync() { if let Some((w, tab, _)) = OPEN.with(|o| o.borrow().clone()) { if w.upgrade().is_none_or(|w| w.active.get() != tab) { shut() } } }
pub fn changed(_: &Tab, _: What) {}
pub fn locked() {}
pub fn from_before(_: &std::path::Path) {}
pub fn afresh(_: &std::path::Path, _: bool) {}
/// Out of every engine and in again.
pub fn retry(id: &str, done: impl FnOnce() + 'static) {
    let (Some(e), id) = (ext::get(id), id.to_string()) else { return };
    shut();
    everywhere(wanted().into_iter().filter(|w| w.id != id).collect(), Box::new(move |_| load(&e, move |_| later(1.0, done))));
}
pub fn badge(_: &Win, _: &str) -> String { String::new() }
pub fn privately(_: &Ext) {}

// ── which ones an engine has ──

/// What was put in a profile, and which version. The engine keeps them there itself.
fn known(profile: u32) -> HashMap<String, String> { with(|a| a.store.borrow().get(&format!("exts_in:{profile}"))).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default() }
fn note(profile: u32, f: impl FnOnce(&mut HashMap<String, String>)) { let mut k = known(profile); f(&mut k); with(|a| a.store.borrow().set(&format!("exts_in:{profile}"), &json!(k).to_string()).ok()); }
fn text(f: impl FnOnce(*mut PWSTR) -> windows::core::Result<()>) -> String { let mut p = PWSTR::null(); if f(&mut p).is_ok() { take_pwstr(p) } else { String::new() } }
fn version(e: &Ext) -> String { e.dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default() }

type Done = Box<dyn FnOnce(std::result::Result<(), String>)>;
/// Makes an engine have exactly these. `done` comes when all of them are in, with the first thing that went wrong.
#[allow(unused_unsafe)]
fn fit(web: &ICoreWebView2, profile: u32, want: Vec<Ext>, done: Done) {
    let had = known(profile);
    if want.is_empty() && had.is_empty() { return done(Ok(())) }
    let Ok(p) = (unsafe { web.cast::<ICoreWebView2_13>().and_then(|w| w.Profile()).and_then(|p| p.cast::<ICoreWebView2Profile7>()) }) else { return done(if want.is_empty() { Ok(()) } else { Err(NEEDS.into()) }) };
    let done = Rc::new(Cell::new(Some(done)));
    let (p2, late) = (p.clone(), done.clone());
    let asked = unsafe { p.GetBrowserExtensions(&ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(move |_, list| {
        let mut there = HashMap::new();
        if let Some(l) = list {
            let mut n = 0;
            let _ = unsafe { l.Count(&mut n) };
            for i in 0..n { if let Ok(x) = unsafe { l.GetValueAtIndex(i) } { there.insert(text(|p| unsafe { x.Id(p) }), x); } }
        }
        let nothing = || BrowserExtensionEnableCompletedHandler::create(Box::new(|_| Ok(())));
        // Only the ones that were put there. The engine has a few of its own.
        for (id, x) in there.iter().filter(|x| had.contains_key(x.0) && want.iter().all(|w| w.id != *x.0)) {
            // One that is turned off keeps what it saved.
            if ext::get(id).is_some() { let _ = unsafe { x.Enable(false, &nothing()) }; } else { let _ = unsafe { x.Remove(&BrowserExtensionRemoveCompletedHandler::create(Box::new(|_| Ok(())))) }; note(profile, |k| { k.remove(id); }) }
        }
        let left = Rc::new(Cell::new(1_usize));
        let wrong: Rc<RefCell<Option<String>>> = Rc::default();
        let one = { let (left, wrong) = (left.clone(), wrong.clone()); move |bad: Option<String>| {
            if bad.is_some() { *wrong.borrow_mut() = bad }
            left.set(left.get() - 1);
            if left.get() == 0 && let Some(f) = done.take() { let w = wrong.take(); later(0.0, move || f(w.map_or(Ok(()), Err))) }
        } };
        for w in &want {
            if let Some(x) = there.get(&w.id).filter(|_| had.get(&w.id) == Some(&version(w))) {
                let mut on = BOOL(0);
                if unsafe { x.IsEnabled(&mut on) }.is_ok() && !on.as_bool() { let _ = unsafe { x.Enable(true, &nothing()) }; }
                continue;
            }
            left.set(left.get() + 1);
            let (one, id, v) = (one.clone(), w.id.clone(), version(w));
            let added = unsafe { p2.AddBrowserExtension(&hstr(&w.dir.display().to_string()), &ProfileAddBrowserExtensionCompletedHandler::create(Box::new(move |r, x| {
                let name = x.map(|x| text(|p| unsafe { x.Id(p) })).unwrap_or_default();
                if cfg!(feature = "drive") { println!("extension {id} {v} in profile {profile}: {r:?} as {name}") }
                if r.is_ok() { note(profile, |k| { k.insert(id, v); }) }
                one(r.err().map(|e| { eprintln!("aphelion: extension: {e}"); "WebView2, which shows the pages on Windows, can’t run it.".into() }));
                Ok(())
            }))) };
            if let Err(e) = added { left.set(left.get() - 1); eprintln!("aphelion: extension: {e}"); *wrong.borrow_mut() = Some(NEEDS.into()) }
        }
        one(None);
        Ok(())
    }))) };
    if asked.is_err() { if let Some(f) = late.take() { f(Err(NEEDS.into())) } }
}
fn wanted() -> Vec<Ext> { ext::all().into_iter().filter(|e| e.on).collect() }

/// Before the first page of an engine: its extensions. The pages after it wait for the same.
pub fn before(env: &Rc<Env>, web: &ICoreWebView2, profile: u32, then: impl FnOnce() + 'static) {
    if !env.takes_exts() || env.fitted.get() == 2 { return then() }
    env.behind.borrow_mut().push(Box::new(then));
    if env.fitted.replace(1) == 1 { return }
    let me = env.clone();
    let go = move || { me.fitted.set(2); for f in me.behind.take() { f() } };
    // A sick extension never keeps the pages away.
    let go = Rc::new(Cell::new(Some(go)));
    let late = go.clone();
    later(4.0, move || if let Some(f) = late.take() { f() });
    fit(web, profile, wanted(), Box::new(move |_| if let Some(f) = go.take() { f() }));
}
/// One open page of every engine that runs now. The others catch up when they start.
fn engines() -> Vec<(u32, View)> {
    let mut all: Vec<(u32, View)> = vec![];
    for w in app::windows().iter().filter(|w| !w.private) {
        for t in w.tabs.borrow().iter() { if let Some(v) = t.view.borrow().clone().filter(|v| v.engine().takes_exts() && !all.iter().any(|a| a.1.runs_in(v.engine()))) { all.push((v.profile(), v)) } }
    }
    all
}
fn everywhere(want: Vec<Ext>, done: Done) {
    let all = engines();
    let left = Rc::new(Cell::new(all.len()));
    if all.is_empty() { return done(Ok(())) }
    let (done, bad) = (Rc::new(Cell::new(Some(done))), Rc::new(RefCell::new(None)));
    for (profile, v) in all {
        let (left, done, bad, want) = (left.clone(), done.clone(), bad.clone(), want.clone());
        v.with_web(move |web| fit(web, profile, want, Box::new(move |r| {
            if let Err(e) = r { *bad.borrow_mut() = Some(e) }
            left.set(left.get() - 1);
            if left.get() == 0 && let Some(f) = done.take() { let b = bad.take(); f(b.map_or(Ok(()), Err)) }
        })));
    }
}
pub fn load(e: &Ext, done: impl FnOnce(std::result::Result<(), String>) + 'static) {
    let mut want: Vec<Ext> = wanted().into_iter().filter(|w| w.id != e.id).collect();
    want.push(e.clone());
    everywhere(want, Box::new(done));
}
pub fn unload(id: &str) { shut(); everywhere(wanted().into_iter().filter(|w| w.id != id).collect(), Box::new(|_| {})) }
/// It is off the list a moment later, and then it goes from every engine.
pub fn erase(e: &Ext) { shut(); let id = e.id.clone(); later(0.0, move || if ext::get(&id).is_none() { everywhere(wanted(), Box::new(|_| {})) }) }

// ── its small window ──

type Open = (std::rc::Weak<Win>, u32, View);
thread_local!(static OPEN: RefCell<Option<Open>> = RefCell::default());
pub fn shut() { if let Some((w, _, v)) = OPEN.with(|o| o.borrow_mut().take()) { if let Some(w) = w.upgrade() { v.close(&w.shell) } } }
/// Most of them close their own window when you have pressed something, or when they opened a page of their own instead. It is gone at once,
/// but goes on for a moment where nobody sees it: what it asked for just before is lost when it ends while the background part still
/// wakes up. LanguageTool asked for its page that way, and pressing it did nothing.
pub fn closes_itself(v: &View) -> bool {
    let Some((w, _, v)) = OPEN.with(|o| { let mut o = o.borrow_mut(); if o.as_ref().is_some_and(|o| o.2.same(v)) { o.take() } else { None } }) else { return false };
    if cfg!(feature = "drive") { println!("window closed itself") }
    if let Some(w) = w.upgrade() { v.place(&w.shell, None) }
    later(5.0, move || if let Some(w) = w.upgrade() { v.close(&w.shell) });
    true
}
/// It is on the picture of the whole window here.
#[cfg(feature = "drive")]
pub fn photo(_: &str) {}
/// Looks into its small window, for the tests.
#[cfg(feature = "drive")]
pub fn inside(js: &str, done: impl FnOnce(Option<Value>) + 'static) { match OPEN.with(|o| o.borrow().as_ref().map(|o| o.2.clone())) { Some(v) => v.js(js, false, |r| done(Some(r.unwrap_or_default()))), None => done(None) } }
#[cfg(feature = "drive")]
pub fn shown() -> Option<(bool, f64, f64)> { OPEN.with(|o| o.borrow().as_ref().and_then(|o| o.2.spot()).map(|s| (true, s.w, s.h))) }
/// How big it wants to be, the way Chrome asks: as wide as its words need, up to 800 by 600.
/// When all of it fits, no bars: one that shows up while it grows takes room, that calls for the other one, and then both stay.
const SIZE_JS: &str = "(()=>{const h=document.documentElement,b=document.body;if(!b)return null;const was=h.style.cssText;h.style.setProperty('width','max-content','important');h.style.setProperty('min-height','0','important');const r=h.getBoundingClientRect(),w=Math.max(r.width,b.scrollWidth>innerWidth?0:b.offsetWidth),t=Math.max(b.offsetHeight,r.height>=innerHeight?b.scrollHeight:r.height);h.style.cssText=was;if(w<=innerWidth+2&&t<=innerHeight+2)h.style.setProperty('scrollbar-width','none','important');else h.style.removeProperty('scrollbar-width');return[Math.ceil(w),Math.ceil(t)]})()";
/// An extension often asks for something and closes its window in the same breath. The page its background part opens then belongs to the window
/// that was used last, which is this one, and into one that is closing nothing opens: with LanguageTool the first click did nothing, one time in three.
/// So it stays until it has its answer and a moment longer: the answer comes when the page has been asked for, not when it is there. A second
/// and a half at most, and one that asked for nothing goes at once.
const STAYS_JS: &str = "(()=>{const c=globalThis.chrome;let open=0,last=0;const keep=(o,n)=>{const was=o?.[n];if(typeof was!=='function')return;o[n]=function(...a){const f=a.at(-1);let once=()=>{once=()=>{};open--;last=Date.now()};open++;if(typeof f==='function'){a[a.length-1]=function(){once();return f.apply(this,arguments)};try{return was.apply(o,a)}catch(e){once();throw e}}let p;try{p=was.apply(o,a)}catch(e){once();throw e}if(p?.then)p.then(once,once);else once();return p}};keep(c?.runtime,'sendMessage');keep(c?.runtime,'openOptionsPage');keep(c?.tabs,'create');keep(c?.windows,'create');const shut=window.close.bind(window);window.close=()=>{const from=Date.now(),look=()=>(open>0||Date.now()-last<400)&&Date.now()-from<1500?setTimeout(look,30):shut();look()}})();";
/// It has no tab of its own to speak of, so "the tab you are in" is the page behind it. There always is one: LanguageTool closes its window
/// when it hears of none. Its address is only told to those who may see it, so without one it is the page you were in last. And it is the window of the extension, not a tab:
/// Bitwarden only makes itself wide enough when it hears that. Proton Pass asks for its tab and then looks how wide it is, so that answer
/// waits until the window has its size.
fn here_js(url: &str) -> String { format!("{STAYS_JS}(()=>{{const x=globalThis.chrome?.extension,g=x?.getViews;if(g)x.getViews=function(f){{const l=g.apply(x,arguments);return f?.type==='popup'?[...new Set([...l,window])]:f?.type==='tab'?l.filter(v=>v!==window):l}};const t=globalThis.chrome?.tabs,q=t?.query;if(!q)return;let last=0;const from=Date.now();addEventListener('resize',()=>last=Date.now());const own=t.getCurrent?.bind(t);t.getCurrent=function(f){{const p=new Promise(r=>{{const look=()=>{{const n=Date.now();(last?n-last>200:n-from>1500)?r():setTimeout(look,40)}};look()}});if(f)p.then(()=>f());else return p}};const u={};const base=s=>String(s).split('#')[0];t.query=function(o,f){{const p=(async()=>{{const r=await q.call(t,o);if(!o||!o.active||Object.keys(o).some(k=>!/^(active|currentWindow|lastFocusedWindow|windowId|windowType)$/.test(k)))return r;const me=own?(await own().catch(()=>null))?.id:null,all=(await q.call(t,{{}})).filter(t=>t.id!==me),hit=all.find(t=>t.url===u)||all.find(t=>t.pendingUrl===u)||all.find(t=>t.url&&base(t.url)===base(u));if(hit)return[hit];const l=r.filter(t=>t.id!==me);return l.length?l:all.sort((a,b)=>(b.lastAccessed||0)-(a.lastAccessed||0)).slice(0,1)}})();if(f)p.then(f);else return p}}}})()", Value::from(url).to_string().replace('<', "\\u003c")) }
pub fn press(w: &Rc<Win>, e: &Ext) {
    let again = OPEN.with(|o| o.borrow().as_ref().is_some_and(|o| ext::owner(&o.2.url()).is_some_and(|x| x.id == e.id)));
    shut();
    let (Some(t), Some(p)) = (w.current().filter(|t| !again && !w.private && !w.via_tor(t)), &e.popup) else { return };
    let v = w.shell.view(false, &crate::profile::get(t.profile.get()));
    // Only once the engine has the script: a page that is faster hears of no tab behind it, and LanguageTool closes its window then.
    let (me, page) = (v.clone(), e.page(p));
    v.first(&here_js(&t.url.borrow()), move || if OPEN.with(|o| o.borrow().as_ref().is_some_and(|o| o.2.same(&me))) { me.load(&page) });
    OPEN.with(|o| *o.borrow_mut() = Some((Rc::downgrade(w), t.id, v.clone())));
    peer(v.clone(), e.id.clone(), 0);
    let me = v.clone();
    v.on_leave(move || { let me = me.clone(); later(0.12, move || if OPEN.with(|o| o.borrow().as_ref().is_some_and(|o| o.2.same(&me))) { shut() }) });
    measure(v, 0);
}
/// When nothing has come after some seconds, it is closed and said. An empty bubble tells nobody anything.
fn peer(v: View, id: String, n: u32) {
    later(1.0, move || {
        let Some(w) = OPEN.with(|o| o.borrow().as_ref().filter(|o| o.2.same(&v)).and_then(|o| o.0.upgrade())) else { return };
        let me = v.clone();
        v.js(ext::EMPTY_JS, false, move |r| {
            // When it can't be asked, nothing is known, and then nothing is said.
            if r.ok().and_then(|v| v.as_f64()) != Some(0.0) { return }
            if n < 8 { return peer(me, id, n + 1) }
            // You may have closed it in the meantime.
            if !OPEN.with(|o| o.borrow().as_ref().is_some_and(|o| o.2.same(&me))) { return }
            shut();
            ext::elsewhere(&id.clone(), move |works| if !works && let Some(e) = ext::get(&id) { ext::stuck(&w, &e, "empty window") });
        });
    });
}
/// It may still grow, like a list that fills. Looked at often in the beginning, and now and then as long as it is open.
fn measure(v: View, n: u32) {
    later(if n < 12 { 0.08 } else { 0.4 }, move || {
        let Some(w) = OPEN.with(|o| o.borrow().as_ref().filter(|o| o.2.same(&v)).and_then(|o| o.0.upgrade())) else { return };
        let me = v.clone();
        v.js(SIZE_JS, false, move |s| {
            if let Ok(Value::Array(s)) = s && let [Some(a), Some(b)] = [0, 1].map(|i| s.get(i).and_then(Value::as_f64)) && a > 8.0 && b > 8.0 {
                let (wide, high) = w.shell.stage();
                let (a, b) = (a.clamp(25.0, 800.0).min(wide - 24.0), b.clamp(25.0, 600.0).min(high - 24.0));
                let right = w.hits.borrow().iter().find(|h| h.1 == Hit::Kit).map_or(wide - 12.0, |h| h.0.x + h.0.w + 6.0);
                let foot = w.hits.borrow().iter().find(|h| h.1 == Hit::Kit).map_or(high, |h| h.0.y - w.shell.high());
                let to = if w.beside() { r(8.0, (foot + 30.0 - b).clamp(8.0, (high - b - 8.0).max(8.0)), a, b) } else { r((right - a).clamp(8.0, (wide - a - 12.0).max(8.0)), 8.0, a, b) };
                let old = me.spot();
                if old.is_none_or(|o| (o.w - to.w).abs() > 1.0 || (o.h - to.h).abs() > 1.0 || (o.x - to.x).abs() > 1.0) { me.place(&w.shell, Some((to, 12.0))); me.rise(); if old.is_none() { me.focus() } }
            }
        });
        measure(v, n + 1);
    });
}
