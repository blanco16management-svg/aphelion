//! One web page on Linux (WebKitGTK), and what WebKitGTK reports back.
use super::draw::Canvas;
use super::menu::{self, Field};
use super::rules::{self, BLOCK, GUARD, HOME, HTTPS, LOCAL};
use super::shell::{Link, Shell, leave_parent};
use super::{later, ways};
use crate::app::{self, End, Item};
use crate::profile::{self, Profile, Route};
use crate::store::host_of;
use crate::ui::R;
use crate::win::Win;
use crate::{block, lookup, net, pages};
use gtk4::prelude::*;
use gtk4::{gdk, gio, glib};
use serde_json::{Value, json};
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::{Rc, Weak};
use std::sync::OnceLock;
use std::time::Instant;
use webkit6::prelude::*;
use webkit6::*;

/// Aphelion's own scripts run in here, where no website can see or change them.
const WORLD: &str = "aphelion";
const AGAIN: &str = "Send the form again?";
/// A word that only Aphelion's own pages know, another one every time it starts.
fn key() -> &'static str { static K: OnceLock<String> = OnceLock::new(); K.get_or_init(|| crate::lock::random::<16>().iter().map(|b| format!("{b:02x}")).collect()) }
/// The address as the engine writes it.
fn norm(url: &str) -> String { url::Url::parse(url).map_or_else(|_| url.into(), String::from) }
fn name_of(url: &str) -> String { url::Url::parse(url).ok().and_then(|u| u.host_str().map(str::to_lowercase)).unwrap_or_default() }
/// Aphelion counts blocked requests as they fail. Nothing is held back that would have to be written down at the end.
pub fn save_count() {}

/// A sleeping page: its history and scroll position, and whether it was the answer to a form.
pub struct Saved(WebViewSessionState, bool);
#[derive(Default)]
struct Info {
    /// The window it is in.
    home: RefCell<Link>,
    private: bool,
    route: Route,
    profile: u32,
    /// A website opened it, and can go on sending it places.
    by_page: bool,
    agent: Cell<bool>,
    gone: Cell<bool>,
    /// Asked for your own network since the page was opened.
    asked: Cell<bool>,
    /// The lists that are meant to count for the page that is open, and the ones that are in it.
    wish: RefCell<HashSet<&'static str>>,
    lists: RefCell<HashMap<&'static str, UserContentFilter>>,
    /// The address of the page that is there, and the one Aphelion itself sent it to.
    at: RefCell<String>,
    going: RefCell<String>,
    /// The website it was last on its way to, also when that one only sends it on.
    heading: RefCell<String>,
    /// A page of Aphelion stands at this address, in the place of the one that is really there.
    stands: RefCell<String>,
    standing: Cell<bool>,
    /// The page on its way, and the one that is open, is the answer to a form. Loading it again would send that again: an order would be placed twice.
    sending: RefCell<String>,
    comes: Cell<bool>,
    sent: Cell<bool>,
    /// You said that it may be sent again.
    again: Cell<bool>,
    /// The next page would be that answer once more, in a tab that wakes up or whose engine stopped.
    woken: Cell<bool>,
    there: Cell<bool>,
    /// A page has begun, and its end hasn't been told yet.
    began: Cell<bool>,
    /// How many questions this page has put up, and whether you had enough of them.
    says: Cell<(u32, bool)>,
    /// The address without a secure connection that this page had before the secure one was tried.
    plain: RefCell<Option<(String, Instant)>>,
    /// The address the codes were last taken out of. A site that puts them back is left alone.
    cleaned: RefCell<String>,
    /// The device on your own network that the page here asks about, and what it showed to prove who it is.
    own: RefCell<Option<(String, gio::TlsCertificate)>>,
    /// The names that stay on screen, for each page and frame that asked what to hide.
    spared: RefCell<HashMap<String, HashSet<String>>>,
    /// What was selected where the menu opens.
    picked: RefCell<String>,
    /// Scripts that are only for the next page.
    once: RefCell<Vec<UserScript>>,
    /// Another page lies on top of it, and it goes in a moment.
    under: Cell<bool>,
    phone: Cell<bool>,
    logins: Cell<u32>,
}
#[derive(Clone)]
pub struct View { pub web: WebView, info: Rc<Info> }

// ── what pages share ──

/// Everything that goes through Tor has an engine of its own: it is in Greenwich and speaks American English, like everyone's.
pub fn context(tor: bool) -> WebContext {
    thread_local!(static ALL: [OnceCell<WebContext>; 2] = const { [const { OnceCell::new() }; 2] });
    ALL.with(|c| c[tor as usize].get_or_init(|| {
        let c = if tor { WebContext::builder().time_zone_override("UTC").build() } else { WebContext::new() };
        c.set_cache_model(CacheModel::WebBrowser);
        let tongues: Vec<String> = if tor { vec!["en-US".into()] } else { super::tongues() };
        if tor { c.set_preferred_languages(&["en-US"]) }
        c.set_spell_checking_enabled(true);
        let words: Vec<String> = tongues.iter().filter(|t| t.contains('-')).map(|t| t.replace('-', "_")).collect();
        c.set_spell_checking_languages(&words.iter().map(|w| &**w).collect::<Vec<_>>());
        c.register_uri_scheme("aphelion", serve);
        if let Some(s) = c.security_manager() {
            s.register_uri_scheme_as_secure("aphelion");
            s.register_uri_scheme_as_cors_enabled("aphelion");
            // No website may show one of them, or lead to it.
            s.register_uri_scheme_as_display_isolated("aphelion");
        }
        c
    }).clone())
}
/// How pages behave.
pub fn settings(route: Route) -> Settings {
    let s = Settings::new();
    let tor = route == Route::Tor;
    s.set_enable_back_forward_navigation_gestures(true);
    s.set_javascript_can_open_windows_automatically(false);
    s.set_enable_media_stream(!tor);
    s.set_enable_webrtc(!tor);
    s.set_enable_mediasource(true);
    s.set_enable_page_cache(!tor);
    s.set_enable_smooth_scrolling(!super::weak());
    // Without a graphics card its work would be done twice: drawn by the processor as if it were one, and then copied.
    if super::no_graphics_card() { s.set_hardware_acceleration_policy(HardwareAccelerationPolicy::Never); s.set_enable_2d_canvas_acceleration(false) }
    if tor { s.set_enable_media_capabilities(false) }
    match route { Route::Tor => { off(&s, TOR_OFF); } Route::Lookups => { off(&s, &["WebTransportEnabled", "DNSPrefetchingEnabled"]); } Route::Normal => {} }
    // WebKit's pretend camera, so tests never touch a real one.
    #[cfg(feature = "drive")]
    s.set_enable_mock_capture_devices(true);
    s
}
/// What could go around Tor, also inside workers where scripts can't reach. Then what only tells this computer from another.
const TOR_OFF: &[&str] = &["PeerConnectionEnabled", "WebRTCEnabled", "WebTransportEnabled", "DNSPrefetchingEnabled", "LinkPrefetchEnabled", "LinkPreconnect", "LinkPreconnectEnabled", "MediaDevicesEnabled", "WebAuthenticationEnabled",
    "WebGPUEnabled", "GamepadsEnabled", "SpeechSynthesisAPIEnabled", "SpeechRecognitionEnabled", "MediaCapabilitiesEnabled", "DeviceOrientationEventEnabled", "WebXREnabled", "BeaconAPIEnabled"];
/// Switches parts of the engine off, and says how many it found.
pub fn off(s: &Settings, names: &[&str]) -> usize {
    let Some(all) = Settings::all_features() else { return 0 };
    let found: Vec<Feature> = (0..all.length()).filter_map(|i| all.get(i)).filter(|f| f.identifier().is_some_and(|n| names.contains(&&*n))).collect();
    for f in &found { s.set_feature_enabled(f, false) }
    found.len()
}
#[cfg(feature = "drive")]
pub fn hardened() -> usize { off(&Settings::new(), TOR_OFF) }
/// The phone that a page is shown as in the developer tools.
fn phone_agent() -> String { let v = WebViewExt::settings(&WebView::new()).and_then(|s| s.user_agent()).and_then(|a| a.split("Version/").nth(1).and_then(|v| v.split(' ').next().map(String::from))).unwrap_or("26.0".into()); format!("Mozilla/5.0 (iPhone; CPU iPhone OS 18_7 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/{v} Mobile/15E148 Safari/604.1") }

/// The page a message or a question is from, and its window.
fn view_of(web: &WebView) -> Option<(Rc<Win>, View)> {
    app::windows().into_iter().find_map(|w| {
        let more: Vec<View> = w.tabs.borrow().iter().filter_map(|t| t.dev.borrow().clone()).chain(w.chat.borrow().clone()).collect();
        let v = w.views().into_iter().chain(more).find(|v| v.web == *web)?;
        Some((w, v))
    })
}
/// Hands over Aphelion's own pages, and only to themselves.
fn serve(r: &URISchemeRequest) {
    let url = r.uri().map(String::from).unwrap_or_default();
    let name = name_of(&url);
    let web = r.web_view();
    let own = web.as_ref().and_then(|w| w.uri()).is_some_and(|u| u.starts_with("aphelion:"));
    let hit = web.as_ref().and_then(view_of);
    let refuse = || r.finish_error(&mut glib::Error::new(NetworkError::FileDoesNotExist, "There is no such page."));
    if !own { return refuse() }
    let (private, tor, bare, stopped) = hit.map_or((true, false, false, 0), |(w, _)| (w.private && name != "dev", w.tor.get(), w.bare_pages.get(), w.stopped.get()));
    if name == "font" { return answer(r, "font/ttf", glib::Bytes::from_static(crate::ui::FONT)) }
    if !private && let Some(data) = pages::portrait(&name) { return answer(r, "image/webp", glib::Bytes::from_static(data)) }
    if name == "picture" && !private && let Ok(d) = std::fs::read(pages::picture_at()) { return answer(r, "image/jpeg", glib::Bytes::from_owned(d)) }
    let playing = if matches!(&*name, "newtab" | "journey") { app::playing_json(private) } else { Value::Null };
    let html = app::with(|a| pages::render(&name, &a.store.borrow(), private, tor, bare, stopped, playing)).or_else(|| pages::nowhere(&name));
    match html { Some(h) => answer(r, "text/html; charset=utf-8", glib::Bytes::from_owned(h.replace("%KEY%", key()).into_bytes())), None => refuse() }
}
fn answer(r: &URISchemeRequest, kind: &str, body: glib::Bytes) {
    let n = body.len() as i64;
    let a = URISchemeResponse::new(&gio::MemoryInputStream::from_bytes(&body), n);
    a.set_content_type(kind);
    // Fonts are only used when the answer says who may.
    let h = soup::MessageHeaders::new(soup::MessageHeadersType::Response);
    h.append("Content-Type", kind);
    h.append("Access-Control-Allow-Origin", "*");
    a.set_http_headers(h);
    a.set_status(200, None);
    r.finish_with_response(&a);
}

impl View {
    /// `popup`: the page that opened this one. They stay connected.
    pub fn make(shell: &Shell, tor: bool, profile: &Profile, popup: Option<&WebView>) -> View {
        let (data, route) = if !shell.private { ways::data(profile.id) } else { (shell.data.borrow().clone().unwrap_or_else(ways::nowhere), if tor { Route::Tor } else { ways::private_route() }) };
        let own = UserContentManager::new();
        let set = settings(route);
        let b = WebView::builder().user_content_manager(&own).settings(&set);
        let web = match popup { Some(p) => b.related_view(p), None => b.web_context(&context(route == Route::Tor)).network_session(&data) }.build();
        let info = Info { home: RefCell::new(shell.link()), private: shell.private, route, profile: profile.id, by_page: popup.is_some(), ..Default::default() };
        let v = View { web, info: Rc::new(info) };
        v.web.set_background_color(&DARK);
        v.hear(&own);
        v.scripts();
        if v.tor() { v.set_list(GUARD, true); v.set_list(HOME, true) }
        v.set_list(HTTPS, v.tor() || app::pref_on("https"));
        for b in BLOCK { v.set_list(b, true) }
        v.set_list(LOCAL, app::pref_on("local"));
        // Tests stay silent.
        #[cfg(feature = "drive")]
        v.set_muted(true);
        v
    }
    /// The window it is in.
    fn win(&self) -> Option<Rc<Win>> { if self.info.gone.get() { return None } self.info.home.borrow().get().and_then(Weak::upgrade) }
    /// What websites keep goes in here.
    pub fn data(&self) -> Option<NetworkSession> { self.web.network_session() }
    pub fn widget(&self) -> gtk4::Widget { self.web.clone().upcast() }
    fn control(&self) -> Option<UserContentManager> { self.web.user_content_manager() }

    /// Everything the page and its engine tell Aphelion comes in here.
    fn hear(&self, own: &UserContentManager) {
        let weak = Rc::downgrade(&self.info);
        // The page again, for as long as it is there.
        macro_rules! on { ($call:ident, |$v:ident $(, $a:ident)*| $do:expr, $or:expr) => {{ let weak = weak.clone(); self.web.$call(move |web $(, $a)*| { let Some(info) = weak.upgrade().filter(|i| !i.gone.get()) else { return $or }; let $v = View { web: web.clone(), info }; $do }); }} }
        on!(connect_title_notify, |v| if let Some(w) = v.win() { w.on_title(&v, v.web.title().map(String::from).unwrap_or_default()) }, ());
        on!(connect_uri_notify, |v| if let Some(w) = v.win() { w.on_url(&v, v.url()) }, ());
        on!(connect_is_loading_notify, |v| v.moves(), ());
        on!(connect_estimated_load_progress_notify, |v| v.moves(), ());
        on!(connect_theme_color_notify, |v| if let Some(w) = v.win() { w.on_tint(&v, v.web.theme_color().map(|c| (c.red() as f64, c.green() as f64, c.blue() as f64))) }, ());
        on!(connect_is_playing_audio_notify, |v| if let Some(w) = v.win() { w.on_noise(&v, v.web.is_playing_audio()) }, ());
        on!(connect_is_web_process_responsive_notify, |v| if !v.web.is_web_process_responsive() { later(0.0, move || if let Some(w) = v.win() { w.on_stuck(&v) }) }, ());
        on!(connect_load_changed, |v, e| match e { LoadEvent::Started => v.started(), LoadEvent::Redirected => v.on_its_way(), LoadEvent::Committed => v.committed(), LoadEvent::Finished => v.finished(), _ => {} }, ());
        on!(connect_load_failed, |v, _e, url, why| { v.failed(url, why); true }, true);
        on!(connect_load_failed_with_tls_errors, |v, url, cert, _f| { v.unproven(url, cert); true }, true);
        on!(connect_decide_policy, |v, d, kind| v.decide(d, kind), false);
        on!(connect_create, |v, a| v.opened(a), None);
        on!(connect_close, |v| later(0.0, move || if let Some(w) = v.win() && let Some(t) = w.tab_of(&v) { w.closes_itself(t.id) }), ());
        on!(connect_permission_request, |v, r| v.asks(r), false);
        on!(connect_authenticate, |v, r| v.challenge(r), false);
        on!(connect_script_dialog, |v, d| { let d = d.clone(); later(0.0, move || v.says(&d)); true }, true);
        on!(connect_context_menu, |v, m, h| v.menu(m, h), true);
        on!(connect_print, |v, op| { let op = op.clone(); later(0.0, move || if let Some(w) = v.win().filter(|w| w.web().is_some_and(|x| x.same(&v)) && !w.locked.get() && !menu::asks()) { v.print_as(&w.shell, &op) }); true }, true);
        // Aphelion shows those itself.
        on!(connect_show_notification, |_v, _n| true, true);
        on!(connect_web_process_terminated, |v, _r| {
            v.info.there.set(false);
            v.info.woken.set(v.sent());
            // Not from inside this call: the page may go away with it.
            later(0.0, move || if let Some(w) = v.win() { w.on_died(&v) });
        }, ());
        let click = gtk4::GestureClick::builder().button(0).propagation_phase(gtk4::PropagationPhase::Capture).build();
        let (me, web) = (weak.clone(), self.web.downgrade());
        click.connect_pressed(move |_, _, _, _| if let (Some(info), Some(web)) = (me.upgrade(), web.upgrade()) {
            super::used();
            let v = View { web, info };
            later(0.0, move || if let Some(w) = v.win().filter(|w| !w.locked.get()) { w.page_clicked(&v); w.beside_peek(Some(&v)) });
        });
        self.web.add_controller(click);

        let (me, web) = (weak.clone(), self.web.downgrade());
        let view = move || Some(View { info: me.upgrade()?, web: web.upgrade()? });
        let found = self.web.find_controller();
        if let Some(f) = found {
            let v = view.clone();
            f.connect_found_text(move |_, n| if let Some(v) = v() { v.run(&pages::now_js(true), true); if let Some(w) = v.win() { w.on_found(&v, None, n as usize) } });
            let v = view.clone();
            f.connect_failed_to_find_text(move |_| if let Some(v) = v() { v.run(&pages::now_js(false), true); if let Some(w) = v.win() { w.on_found(&v, Some(0), 0) } });
        }
        own.register_script_message_handler("aphelion", None);
        own.register_script_message_handler_with_reply("aphelionwatch", Some(WORLD));
        let v = view.clone();
        own.connect_script_message_received(Some("aphelion"), move |_, m| if let Some(v) = v() { v.received("aphelion", &m.to_str()); });
        let v = view.clone();
        own.connect_script_message_received(Some("apheliondev"), move |_, m| if let Some(v) = v() { v.received("apheliondev", &m.to_str()); });
        let v = view;
        own.connect_script_message_with_reply_received(Some("aphelionwatch"), move |_, m, reply| {
            let said = v().and_then(|v| v.received("aphelionwatch", &m.to_str()));
            if let Some(c) = m.context() { reply.return_value(&javascriptcore::Value::new_string(&c, said.as_deref())) }
            true
        });
    }

    // ── scripts ──

    pub fn scripts(&self) {
        let Some(c) = self.control() else { return };
        c.remove_all_scripts();
        let (all, start) = (UserContentInjectedFrames::AllFrames, UserScriptInjectionTime::Start);
        let page = |js: &str| c.add_script(&UserScript::new(js, all, start, &[], &[]));
        c.add_script(&UserScript::for_world(&format!("{}\n;{}", pages::own_js(self.info.private), PICKED_JS.replace("%POST%", super::POST_JS)), all, start, WORLD, &[], &[]));
        // Another look for every private window. It is forgotten along with it.
        let seed = || format!("{}{:p}", crate::tor::token(), self.web.network_session().map_or(std::ptr::null_mut(), |s| s.as_ptr()));
        if self.tor() { page(&pages::prints_js(&seed(), true)) }
        page(&pages::page_js(self.tor(), self.info.private));
        let more = format!("{}\n;{}", signal_js(), if !self.tor() && self.info.private && app::pref_on("private_prints") { pages::prints_js(&seed(), false) } else { String::new() });
        page(&format!("if(!{}){{{more}\n}}", net::door_js()));
        if self.info.route == Route::Lookups { page(lookup::GUARD_JS) }
        if self.info.agent.get() { c.add_script(&UserScript::new(&pages::agent_js(), UserContentInjectedFrames::TopFrame, start, &[], &[])) }
        self.info.once.borrow_mut().clear();
    }
    /// Runs once, before anything of the next page does. It goes with the next `scripts`.
    pub fn first(&self, js: &str) {
        let u = UserScript::for_world(js, UserContentInjectedFrames::TopFrame, UserScriptInjectionTime::Start, WORLD, &[], &[]);
        if let Some(c) = self.control() { c.add_script(&u) }
        self.info.once.borrow_mut().push(u);
    }
    /// The developer tools' helper. Only in pages being inspected.
    pub fn agent(&self, on: bool) {
        let Some(c) = self.control() else { return };
        if self.info.agent.replace(on) == on { return }
        if on { c.register_script_message_handler("apheliondev", None); } else { c.unregister_script_message_handler("apheliondev", None) }
        self.scripts();
        if on { self.run(&pages::agent_js(), false) } else { self.run("window.__apheliondev&&__apheliondev({c:'off'})", false) }
    }
    pub fn run(&self, js: &str, own: bool) { self.js(js, own, |_| {}) }
    /// As if you had clicked in the page, which sound and voices wait for. Here every script counts as that, for as long as it runs.
    pub fn touch(&self, js: &str, done: impl FnOnce(Value) + 'static) { self.js(js, true, |r| done(r.unwrap_or(Value::Null))) }
    /// Runs a script and gives its value, or what went wrong. `own`: apart from the page's own scripts.
    pub fn js(&self, js: &str, own: bool, done: impl FnOnce(Result<Value, String>) + 'static) {
        self.web.evaluate_javascript(js, own.then_some(WORLD), None, gio::Cancellable::NONE, move |r| done(match r {
            Ok(v) => Ok(v.to_json(0).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null)),
            // Ran fine, but the result is something like a function that can't be handed over.
            Err(e) if e.matches(JavascriptError::InvalidResult) => Ok(Value::Null),
            Err(e) => Err(e.message().to_string()),
        }));
    }
    /// A letter in the page, a new line, or one step back.
    pub fn type_in(&self, c: &str) {
        match c {
            "\n" => self.web.execute_editing_command("InsertNewline"),
            "\u{b}" => self.web.execute_editing_command("InsertLineBreak"),
            "\u{8}" => self.web.execute_editing_command("DeleteBackward"),
            _ => self.web.execute_editing_command_with_argument("InsertText", c),
        }
    }

    // ── what counts for the page ──

    pub fn tor(&self) -> bool { self.info.route == Route::Tor }
    /// Whether a list that is only ready now belongs in this page.
    pub fn wants(&self, list: &str) -> bool { self.info.wish.borrow().contains(list) }
    /// A newer list in the place of the one before.
    pub fn swap_list(&self, name: &'static str, new: &UserContentFilter) {
        let Some(c) = self.control() else { return };
        if let Some(old) = self.info.lists.borrow_mut().insert(name, new.clone()) { c.remove_filter(&old) }
        c.add_filter(new);
    }
    fn set_list(&self, name: &'static str, on: bool) {
        if !on {
            self.info.wish.borrow_mut().remove(name);
            if let (Some(old), Some(c)) = (self.info.lists.borrow_mut().remove(name), self.control()) { c.remove_filter(&old) }
        } else if self.info.wish.borrow_mut().insert(name) && let Some(f) = rules::get(name) { self.swap_list(name, &f) }
    }
    /// Which lists count for this page. That follows the site in the address bar, also for frames inside it. `there`: it has come, and the
    /// page before it is gone.
    fn pick_lists(&self, url: &str, there: bool) {
        let host = name_of(url);
        let short = host.trim_start_matches("www.");
        let fix = if net::signs_in(short) { net::FIX_MAX } else { app::fix(short, self.info.private) };
        let open = app::site_open(&host, self.info.private) || fix > 1;
        for b in BLOCK { self.set_list(b, !open) }
        // Devices at home are open to each other, that is in the list itself. The page that is still there gets nothing more by leaving.
        let shut = app::pref_on("local") && !url.starts_with("aphelion:") && !url.starts_with("file:") && self.win().and_then(|w| w.may(short, net::LOCAL)) != Some(true);
        if there || shut { self.set_list(LOCAL, shut) }
    }
    /// Through Tor, drawing with the graphics chip says much about it, and scripts are where most break-ins begin. Aphelion's own pages keep both.
    /// What is set here already counts for the page that is about to come.
    fn harden(&self, url: &str) {
        if !self.tor() { return }
        let (Some(s), web) = (WebViewExt::settings(&self.web), url.starts_with("http")) else { return };
        s.set_enable_webgl(!web);
        let bare = web && self.win().is_some_and(|w| w.tor.get() && w.bare_pages.get());
        #[cfg(feature = "drive")]
        if s.enables_javascript() == bare { println!("scripts {} for {url}", !bare) }
        s.set_enable_javascript(!bare);
        let me = self.clone();
        later(0.0, move || if let Some(w) = me.win() { w.boxes(&me, web) });
    }

    // ── going somewhere ──

    pub fn load(&self, url: &str) {
        let (me, to) = (self.clone(), url.to_string());
        // Also when the shield or "Fix this page" asks for it again: right after launch the block lists may not be there yet.
        app::when_ready(url, move || { let m = me.clone(); me.calm(&to.clone(), move || m.go(&to, None)) });
    }
    /// Aphelion's own pages never wait.
    fn calm(&self, url: &str, f: impl FnOnce() + 'static) { if url.starts_with("aphelion:") { f() } else { ways::when_calm(self.tor(), f) } }
    /// `from`: the page with the link to it.
    fn go(&self, url: &str, from: Option<String>) {
        if self.info.gone.get() { return }
        let mut to = norm(url);
        let host = name_of(&to);
        if to.starts_with("http") {
            // Nothing is sent to a site that Focus keeps closed, and only Tor finds one of its own.
            if let Some(left) = crate::kit::shut(&host_of(&to)) { return self.stand_in(&to, &pages::shut(&to, left)) }
            if !self.tor() && net::to_onion(&to) { return self.stand_in(&to, &pages::onion(&to)) }
            if let Some(c) = self.without_codes(&to) { to = c }
            if to.starts_with("http:") {
                let who = self.who();
                // Nothing secure to try first, so through Tor you decide before anything is sent.
                if app::needs_word(&to, who.as_deref()) { return self.no_secure(to) }
                let up = app::secure_first(&to, self.info.private, who.as_deref());
                self.set_list(HTTPS, up.is_some());
                if let Some(up) = up { self.may_go_back(to); to = norm(&up) } else { self.info.plain.take(); }
            } else if let Some(plain) = app::guessed(&to).filter(|_| !self.tor()) { self.may_go_back(plain) } else { self.info.plain.take(); }
            net::opened(&host);
            if self.tor() { crate::tor::soon(&to) }
            self.pick_lists(&to, false);
        }
        self.harden(&to);
        *self.info.going.borrow_mut() = to.clone();
        let r = URIRequest::new(&to);
        if let (Some(f), Some(h)) = (from.filter(|f| f.starts_with("http")), r.http_headers()) { h.replace("Referer", &f) }
        self.web.load_request(&r);
    }
    /// The page here as others may know it: only its site.
    fn origin(&self) -> Option<String> { url::Url::parse(&self.info.at.borrow()).ok().filter(|u| u.scheme() == "https").map(|u| format!("{}/", u.origin().ascii_serialization())) }
    /// The address without the codes that only follow you around. None: there is nothing to take out.
    fn without_codes(&self, url: &str) -> Option<String> {
        let short = host_of(url);
        if !app::pref_on("clean") || net::signs_in(&short) || app::fix(&short, self.info.private) > 0 { return None }
        let to = net::clean(url).filter(|c| *self.info.cleaned.borrow() != *c)?;
        *self.info.cleaned.borrow_mut() = to.clone();
        Some(to)
    }
    /// The secure address is on its way. When there is nothing behind it, the page opens at this one.
    fn may_go_back(&self, plain: String) {
        let began = Instant::now();
        *self.info.plain.borrow_mut() = Some((plain.clone(), began));
        // Some sites never answer at all on the secure address. Through Tor and in private you decide, and there it may take longer.
        if self.info.private || self.tor() { return }
        let me = self.clone();
        later(7.0, move || if me.info.plain.borrow().as_ref().is_some_and(|p| p.1 == began) { me.no_secure(plain) });
    }
    /// A site without a secure connection: opened after all in a normal window. A private one says so and leaves it to you.
    fn no_secure(&self, url: String) {
        self.info.plain.take();
        if self.info.gone.get() { return }
        // Through Tor the last computer on the way could make the secure address fail just for this, so there you decide.
        if !self.info.private && !self.tor() { app::let_plain(&url, false, None); return self.load(&url) }
        if let Some(t) = self.win().and_then(|w| w.tab_of(self)) { *t.plain.borrow_mut() = host_of(&url) }
        self.stand_in(&url, &pages::plain(&url));
    }
    /// A page of Aphelion in the place of the one at this address, which couldn't be opened.
    pub fn stand_in(&self, url: &str, html: &str) {
        if let Some(t) = self.win().and_then(|w| w.tab_of(self)) { t.failed.set(true) }
        self.info.woken.set(false);
        self.info.plain.take();
        self.info.standing.set(true);
        *self.info.stands.borrow_mut() = url.into();
        // It needs its scripts, also in a window that does without.
        if let Some(s) = WebViewExt::settings(&self.web) { s.set_enable_javascript(true) }
        self.web.load_alternate_html(html, url, Some(url));
    }
    /// Words of Aphelion in the place of the page at this address, whose engine is gone.
    pub fn instead(&self, url: &str, html: &str) { self.stand_in(url, html) }
    /// Dark behind Aphelion's own pages, so nothing flashes before they have drawn. White is what websites expect.
    pub fn behind(&self, url: &str) { self.web.set_background_color(if url.starts_with("aphelion:") { &DARK } else { &gdk::RGBA::WHITE }) }
    /// Until the page has painted itself, the window's own dark shows.
    pub fn dark(&self) { self.web.set_background_color(&DARK) }
    pub fn restore(&self, saved: Saved, url: &str) {
        let (me, to) = (self.clone(), url.to_string());
        self.info.woken.set(saved.1);
        self.calm(url, move || {
            me.pick_lists(&to, false);
            me.harden(&to);
            me.web.restore_session_state(&saved.0);
            match me.web.back_forward_list().and_then(|l| l.current_item()) { Some(i) => me.web.go_to_back_forward_list_item(&i), None => me.go(&to, None) }
        });
    }
    pub fn rest(&self) -> Option<Saved> { self.web.session_state().map(|s| Saved(s, self.sent())) }
    /// The same, for a page that goes on until it is closed.
    pub fn keep(&self) -> Option<Saved> { self.rest() }
    /// How much memory the page's own engine uses. WebKitGTK doesn't say which process that is.
    pub fn memory(&self, done: impl FnOnce(Option<u64>) + 'static) { done(None) }
    /// Ends the engine under a page that doesn't answer. `on_died` hears about it, and the page loads again.
    pub fn cut_short(&self) { self.web.terminate_web_process() }
    /// The page is the answer to a form you sent, and can't be had again without sending that again.
    pub fn sent(&self) -> bool { self.info.sent.get() }
    fn ask_again(&self, url: &str) {
        let Some((w, tab)) = self.win().and_then(|w| w.tab_of(self).map(|t| (w, t.id))) else { return };
        let (v, url) = (self.clone(), url.to_string());
        w.unask(|a| a.tab == Some(tab) && a.title == AGAIN);
        w.ask(crate::win::Ask { page: false, bar: None, title: AGAIN.into(), sub: "You could order something twice.".into(), tab: Some(tab), skip: None, acts: vec![
            ("Don’t send", Box::new(|_| ())),
            ("Send again", Box::new(move |_| {
                v.info.again.set(true);
                // You were on your way back to it, or it is the page you see.
                let l = v.web.back_forward_list();
                let near = if v.url() == url { None } else { l.and_then(|l| [l.back_item(), l.forward_item()].into_iter().flatten().find(|i| i.uri().is_some_and(|u| u == url))) };
                match near { Some(i) => v.web.go_to_back_forward_list_item(&i), None => v.web.reload() }
            })),
        ] });
    }
    pub fn reload(&self) {
        // The page that says a site is closed for now isn't the site.
        let stands = self.info.stands.borrow().clone();
        if stands.is_empty() { self.web.reload() } else { self.load(&stands) }
    }
    /// All of the site comes from the site again. What was kept to load it faster goes, but not that you are signed in.
    pub fn start_over(&self, site: &str) {
        let web = self.web.clone();
        self.erase(site, WebsiteDataTypes::DISK_CACHE | WebsiteDataTypes::MEMORY_CACHE | WebsiteDataTypes::DOM_CACHE | WebsiteDataTypes::SERVICE_WORKER_REGISTRATIONS, "fresh", move || web.reload_bypass_cache());
    }
    /// Everything `site` and what belongs to it saved with this profile.
    pub fn forget_site(&self, site: &str, done: impl FnOnce() + 'static) { self.erase(site, WebsiteDataTypes::all(), "erased", done) }
    fn erase(&self, site: &str, kinds: WebsiteDataTypes, _what: &'static str, done: impl FnOnce() + 'static) {
        let Some(m) = self.web.network_session().and_then(|s| s.website_data_manager()) else { return done() };
        let (site, all) = (site.to_string(), m.clone());
        m.fetch(kinds, gio::Cancellable::NONE, move |r| {
            let its: Vec<WebsiteData> = r.unwrap_or_default().into_iter().filter(|d| d.name().is_some_and(|n| net::site(&n) == site)).collect();
            #[cfg(feature = "drive")]
            println!("{_what} {:?}", its.iter().filter_map(|d| d.name()).collect::<Vec<_>>());
            if its.is_empty() { return done() }
            // It comes back on this very thread.
            let done = glib::thread_guard::ThreadGuard::new(done);
            all.remove(kinds, &its.iter().collect::<Vec<_>>(), gio::Cancellable::NONE, move |_| (done.into_inner())());
        });
    }
    pub fn stop(&self) { self.web.stop_loading() }
    pub fn back(&self) { self.web.go_back() }
    pub fn forward(&self) { self.web.go_forward() }
    pub fn can_back(&self) -> bool { self.web.can_go_back() }
    pub fn can_forward(&self) -> bool { self.web.can_go_forward() }
    /// The name this page's window or profile has in Tor. Nothing: it doesn't go there.
    pub fn who(&self) -> Option<String> {
        self.tor().then(|| if !self.info.private { ways::who(self.info.profile) } else { self.win().map_or_else(String::new, |w| if w.tor.get() { w.shell.way.borrow().clone() } else { ways::who(ways::PRIVATE) }) })
    }
    pub fn url(&self) -> String { self.web.uri().map(String::from).unwrap_or_default() }

    // ── what the engine tells ──

    fn moves(&self) { if let Some(w) = self.win() { w.on_loading(self, self.web.is_loading(), self.web.estimated_load_progress()) } }
    /// Only the page itself says this, never a frame in it.
    fn started(&self) {
        let (url, me) = (self.url(), &self.info);
        me.going.borrow_mut().clear();
        me.began.set(true);
        me.comes.set(!url.is_empty() && *me.sending.borrow() == url);
        me.sending.borrow_mut().clear();
        if me.standing.get() { return }
        me.stands.borrow_mut().clear();
        self.on_its_way();
    }
    /// It goes there, or was sent on to there.
    fn on_its_way(&self) {
        let (url, me) = (self.url(), &self.info);
        if me.standing.get() || !url.starts_with("http") { return }
        if let Some(left) = crate::kit::shut(&host_of(&url)) {
            let me = self.clone();
            return later(0.0, move || { me.web.stop_loading(); me.stand_in(&url, &pages::shut(&url, left)) });
        }
        net::opened(&name_of(&url));
        if self.tor() { crate::tor::opens(&name_of(&url)) }
        self.pick_lists(&url, false);
        *me.heading.borrow_mut() = host_of(&url);
        if let Some(w) = self.win() { w.heads(self, &url) }
    }
    fn committed(&self) {
        let (url, me) = (self.url(), &self.info);
        me.asked.set(false);
        me.sent.set(me.comes.take());
        me.there.set(true);
        me.says.set((0, false));
        me.logins.set(0);
        if !me.standing.get() { me.plain.take(); }
        me.spared.borrow_mut().clear();
        *me.at.borrow_mut() = url.clone();
        self.pick_lists(&url, true);
        self.behind(&url);
        if let Some(w) = self.win() { w.on_commit(self) }
    }
    fn finished(&self) {
        // One that failed ends as well, and what Aphelion shows in its place comes after that.
        if !self.info.began.take() { return }
        self.info.standing.set(false);
        self.info.cleaned.borrow_mut().clear();
        thread_local!(static FIRST: Cell<bool> = const { Cell::new(true) });
        if FIRST.replace(false) { super::mark("first page") }
        if let Some(w) = self.win() { w.on_finish(self) }
    }
    /// The site showed something that nobody vouches for.
    fn unproven(&self, url: &str, cert: &gio::TlsCertificate) {
        self.info.began.set(false);
        let url = norm(url);
        if self.tor() || !app::own_device(&url) { return self.broken(url, "The connection to this site isn’t secure, so Aphelion didn’t open it.", false, false) }
        *self.info.own.borrow_mut() = Some((url.clone(), cert.clone()));
        let me = self.clone();
        later(0.0, move || me.stand_in(&url, &pages::own_device(&url)));
    }
    fn failed(&self, url: &str, e: &glib::Error) {
        use gio::{IOErrorEnum as Io, ResolverError as Name};
        let is = |k: Io| e.matches(k);
        if e.matches(NetworkError::Cancelled) || e.matches(PolicyError::FrameLoadInterruptedByPolicyChange) || is(Io::Cancelled) { return self.info.began.set(false) }
        self.info.began.set(false);
        #[cfg(feature = "drive")]
        println!("failed {:?} {}", e.domain(), e.message());
        let url = if url.is_empty() { self.url() } else { url.to_string() };
        let away = !gio::NetworkMonitor::default().is_network_available() && !net::is_local(&name_of(&url));
        let lost = e.matches(Name::NotFound) || e.matches(Name::TemporaryFailure) || is(Io::HostNotFound);
        let why = if away || is(Io::NetworkUnreachable) { "You are offline." }
            else if lost { "There is no site at this address." }
            else if is(Io::TimedOut) { "The site took too long to answer." }
            else if is(Io::ConnectionRefused) || is(Io::HostUnreachable) { "The site isn’t answering." }
            else if is(Io::BrokenPipe) || is(Io::PartialInput) { "The connection was cut." }
            else if e.is::<gio::TlsError>() { "The connection to this site isn’t secure, so Aphelion didn’t open it." }
            else if e.matches(PolicyError::CannotUseRestrictedPort) { "Browsers keep addresses like this one closed, to protect you." }
            else { "The page couldn’t be loaded." };
        let plain = self.info.plain.take().map(|p| p.0).filter(|p| !lost && !away && host_of(p) == host_of(&url));
        if let Some(p) = plain { let me = self.clone(); return later(0.0, move || me.no_secure(p)) }
        self.broken(url, why, lost, true);
    }
    /// `lost`: nobody knows that name. `look`: finding out where the problem is may help.
    fn broken(&self, url: String, why: &'static str, lost: bool, look: bool) {
        let me = self.clone();
        // Not inside of what the engine is telling right now.
        later(0.0, move || {
            let info = &me.info;
            // You are on your way to somewhere else already.
            if info.gone.get() || info.began.get() { return }
            let real = name_of(&url);
            let known = if info.route == Route::Lookups { lookup::why(&real) } else { None };
            if known == Some(lookup::Why::Local) { me.ask_local() }
            let own = match info.route {
                Route::Normal => None,
                Route::Lookups => known.map(|k| k.text()),
                Route::Tor if net::is_local(&real) => Some("Tor doesn’t reach your own network. Open it in a normal window instead.".into()),
                Route::Tor => crate::tor::why().or_else(|| net::is_onion(&real).then_some(crate::tor::NO_ONION)).map(String::from),
            };
            if let Some(t) = me.win().and_then(|w| w.tab_of(&me)) { t.failed.set(true) }
            if look && crate::meter::cut_off(&me, &url, info.private, info.route == Route::Normal) { return }
            let look = look && info.route == Route::Normal && crate::meter::helps(&url);
            me.stand_in(&url, &pages::error(&url, &own.unwrap_or_else(|| why.into()), look));
            if look { crate::meter::explain(&me, &url, lost, info.private) }
        });
    }

    /// True: decided.
    fn decide(&self, d: &PolicyDecision, kind: PolicyDecisionType) -> bool {
        match kind {
            PolicyDecisionType::Response => {
                let Some(r) = d.downcast_ref::<ResponsePolicyDecision>() else { return false };
                let attached = r.response().and_then(|x| x.http_headers()).and_then(|h| h.one("Content-Disposition")).is_some_and(|c| c.trim_start().to_lowercase().starts_with("attachment"));
                if r.is_mime_type_supported() && !attached { d.use_() } else { d.download() }
            }
            PolicyDecisionType::NavigationAction => {
                let a = d.downcast_ref::<NavigationPolicyDecision>().and_then(|n| n.navigation_action());
                if a.is_some_and(|mut a| self.may_go(&mut a)) { d.use_() } else { d.ignore() }
            }
            // `opened` hears about it next.
            _ => d.use_(),
        }
        true
    }
    /// The page wants to go somewhere, or a frame in it does: WebKitGTK doesn't say which. So what would take the place of the whole page only
    /// happens after a click, or when Aphelion itself sent it there. Everything else about the page waits for `started`, which only pages tell.
    fn may_go(&self, a: &mut NavigationAction) -> bool {
        let Some(r) = a.request() else { return false };
        let Some(w) = self.win() else { return self.info.by_page };
        let (text, me, kind) = (r.uri().map(String::from).unwrap_or_default(), &self.info, a.navigation_type());
        let scheme = text.split(':').next().unwrap_or("").to_ascii_lowercase();
        let at = me.at.borrow().clone();
        let typed = *me.going.borrow() == text;
        let click = kind == NavigationType::LinkClicked;
        let back = matches!(kind, NavigationType::BackForward | NavigationType::Reload);
        // The chat is one page and never becomes another.
        if scheme != "aphelion" && scheme != "about" && w.is_chat(self) { return false }
        match &*scheme {
            // Only Aphelion itself (the address bar and its own pages) may open aphelion:// or local files.
            "aphelion" | "file" => {
                let ok = typed || back || at.starts_with("aphelion:") || at.is_empty() && !me.by_page;
                if ok { self.harden(&text) }
                ok
            }
            "http" | "https" => {
                let plain_get = r.http_method().is_none_or(|m| m == "GET");
                if !plain_get { *me.sending.borrow_mut() = text.clone() }
                // Reload, or a page in a tab that wakes up, that you closed, or whose engine stopped.
                let woken = me.woken.take();
                if (woken || kind == NavigationType::FormResubmitted) && !me.again.take() {
                    let v = self.clone();
                    later(0.0, move || if v.info.there.get() { v.ask_again(&text) } else { v.stand_in(&text, &pages::sent(&text)) });
                    return false;
                }
                let held = gdk::ModifierType::from_bits_truncate(a.modifiers());
                let (ctrl, shift, alt) = (held.contains(gdk::ModifierType::CONTROL_MASK), held.contains(gdk::ModifierType::SHIFT_MASK), held.contains(gdk::ModifierType::ALT_MASK));
                // The tools' own pane never turns into a website.
                let tools = w.dev_of(self).is_some();
                if tools || click && (a.mouse_button() == 2 || ctrl) { w.new_tab(&text, tools || shift); return false }
                // Shift and a click: only a look.
                if click && shift && !alt && !net::signs_in(&host_of(&text)) {
                    let v = self.clone();
                    later(0.0, move || w.peek(&text, &v, None));
                    return false;
                }
                // A click on a link to a site that has a profile of its own. Forms, redirects and everything a page does by itself stay in this one.
                if click && plain_get && !a.is_redirect() && w.tab_of(self).is_some_and(|t| w.reroute(&t, &text)) { return false }
                // Sent on to your own network by a site.
                if a.is_redirect() && self.tor() && net::is_local(&name_of(&text)) { return false }
                // Only Tor finds this one. A click on the button of the page that says so goes there.
                if !self.tor() && net::to_onion(&text) {
                    let v = self.clone();
                    if click && *me.stands.borrow() == text { later(0.0, move || app::with_tor(&text)) } else if click || typed || back || a.is_redirect() || a.is_user_gesture() { later(0.0, move || v.stand_in(&text, &pages::onion(&text))) }
                    return false;
                }
                let sure = click || typed || back;
                if text.starts_with("http:") {
                    let (short, who) = (host_of(&text), self.who());
                    // "Open anyway" on the page that says there is no secure connection.
                    if click && *me.stands.borrow() == text && w.tab_of(self).is_some_and(|t| *t.plain.borrow() == short) { app::let_plain(&text, me.private, who.as_deref()) }
                    if app::needs_word(&text, who.as_deref()) { let v = self.clone(); later(0.0, move || v.no_secure(text)); return false }
                    let up = app::secure_first(&text, me.private, who.as_deref());
                    // Everything else that goes to the page's own place becomes secure on the way out.
                    self.set_list(HTTPS, up.is_some());
                    if up.is_some() {
                        // The secure address sent it straight back here, so there is no page behind it.
                        if a.is_redirect() && me.plain.borrow().as_ref().is_some_and(|p| host_of(&p.0) == short) { let v = self.clone(); later(0.0, move || v.no_secure(text)); return false }
                        if sure && plain_get { let (v, from) = (self.clone(), self.origin()); later(0.0, move || v.go(&text, from)); return false }
                        *me.plain.borrow_mut() = Some((text.clone(), Instant::now()));
                    }
                } else {
                    self.set_list(HTTPS, self.tor() || app::pref_on("https"));
                    // "Open anyway" on the page about a device that vouches for itself.
                    let own = me.own.take().filter(|o| click && o.0 == text && *me.stands.borrow() == text);
                    if let Some((_, cert)) = own {
                        app::trust(&text, me.private);
                        if let Some(s) = self.web.network_session() { s.allow_tls_certificate_for_host(&cert, name_of(&text).trim_matches(['[', ']'])) }
                    }
                    if click && plain_get && !typed && let Some(to) = self.without_codes(&text) { let (v, from) = (self.clone(), self.origin()); later(0.0, move || v.go(&to, from)); return false }
                }
                // A window that was opened empty goes somewhere now. WebKit doesn't show that address before its page is there, so `started` can't tell.
                if at.is_empty() || at == "about:blank" { w.heads(self, &text) }
                // The part of the engine that keeps count of names has to know before anything is asked for.
                if sure || a.is_redirect() { net::opened(&name_of(&text)); if self.tor() { crate::tor::opens(&name_of(&text)) } }
                self.harden(&text);
                true
            }
            // Someone's page, open right here. Only a click counts.
            "aphelion-invite" => {
                if let Some(by) = crate::me::from_link(&text).filter(|_| click) { later(0.0, move || crate::me::invited(&by)) }
                false
            }
            // The button of a page that says why a site didn't open. Only there, and only a click counts.
            pages::SUPPORT => {
                if click && w.tab_of(self).is_some_and(|t| t.broken.get()) { later(0.0, move || w.show_chat(true, "site")) }
                false
            }
            "about" | "blob" | "data" | "javascript" => true,
            _ => { self.to_app(text, click || a.is_user_gesture(), a.is_redirect()); false }
        }
    }
    /// The page wants to open another app. Pages where you sign in for an app send you on by themselves, so that counts as much as a click.
    fn to_app(&self, url: String, clicked: bool, sent_on: bool) {
        let here = self.info.at.borrow().clone();
        // A site that sends you straight on to the app. There is none when you typed the address.
        let who = if here.starts_with("http") && !sent_on { name_of(&here) } else if sent_on { self.info.heading.borrow().clone() } else { String::new() };
        let me = self.clone();
        later(0.0, move || if let Some(w) = me.win() { w.open_app(&me, &who, &url, clicked) });
    }
    /// The page opens a window.
    fn opened(&self, a: &NavigationAction) -> Option<gtk4::Widget> {
        let a = a.clone();
        let url = a.request().and_then(|r| r.uri()).map(String::from).unwrap_or_default();
        let w = self.win().filter(|_| !url.starts_with("aphelion:") && !url.starts_with("file:"))?;
        // A link for another app needs no tab.
        if net::for_app(&url).is_some() { self.to_app(url, a.is_user_gesture(), false); return None }
        // Links in Aphelion's own pages and tools open as normal tabs.
        if self.info.at.borrow().starts_with("aphelion:") { later(0.0, move || drop(w.new_tab(&url, true))); return None }
        if self.tor() { crate::tor::soon(&url) }
        let from = profile::get(self.info.profile);
        let new = View::make(&w.shell, w.tor.get(), &from, Some(&self.web));
        // How large it wants to be is known right after this. A moment later WebKit makes 100 by 100 of a window that asked for nothing, and
        // then the two look the same.
        let asked: Rc<Cell<Option<gdk::Rectangle>>> = Rc::default();
        glib::idle_add_local_full(glib::Priority::HIGH, { let (web, asked) = (new.web.clone(), asked.clone()); move || { asked.set(web.window_properties().map(|p| p.geometry())); glib::ControlFlow::Break } });
        let (old, held) = (self.clone(), Cell::new(Some(new.clone())));
        new.web.connect_ready_to_show(move |_| if let (Some(v), Some(w)) = (held.take(), old.win()) {
            // One that comes with a size isn't meant to be a tab.
            let size = asked.get().filter(|g| g.width() > 0 || g.height() > 0).map(|g| (if g.width() > 0 { g.width() as f64 } else { 500.0 }, if g.height() > 0 { g.height() as f64 } else { 650.0 }));
            let at = if v.url().is_empty() { url.clone() } else { v.url() };
            w.popup(&at, &old, size, from.id, |_| v);
        });
        Some(new.widget())
    }

    // ── questions ──

    /// Camera, microphone and where you are: Aphelion asks once per site and remembers.
    fn asks(&self, r: &PermissionRequest) -> bool {
        let (Some(w), at) = (self.win(), self.info.at.borrow().clone()) else { r.deny(); return true };
        let kind = if let Some(m) = r.downcast_ref::<UserMediaPermissionRequest>() {
            match (m.is_for_video_device(), m.is_for_audio_device()) {
                (true, true) => "camera and microphone", (true, false) => "camera", (false, true) => "microphone",
                // Your screen. The system asks which part of it, and whether at all.
                _ => { if self.tor() { r.deny() } else { r.allow() } return true }
            }
        } else if r.is::<GeolocationPermissionRequest>() { "location" } else {
            // What a site kept where it is a frame in another one, and a mouse that a game holds on to. WebKit has its own rules for both.
            let fine = r.is::<PointerLockPermissionRequest>() || r.is::<WebsiteDataAccessPermissionRequest>() || r.is::<DeviceInfoPermissionRequest>();
            // The clipboard only right after a click, which WebKit has looked at already.
            if !self.tor() && (fine || r.is::<ClipboardPermissionRequest>()) { r.allow() } else { r.deny() }
            return true;
        };
        // Through Tor a site gets nothing of the kind. A private window doesn't give away where you are, and doesn't bother you with it.
        if self.tor() || kind == "location" && w.private { r.deny(); return true }
        let (tab, r) = (w.tab_of(self).map(|t| t.id), r.clone());
        w.permission(tab, name_of(&at).trim_start_matches("www."), kind, Box::new(move |yes| if yes { r.allow() } else { r.deny() }));
        true
    }
    /// The page wants something on your own network. Asks once, and opens the page again when it may.
    fn ask_local(&self) {
        let Some(w) = self.win() else { return };
        if self.tor() || self.info.asked.replace(true) { return }
        let Some(t) = w.tab_of(self) else { return };
        let site = host_of(&self.url());
        let (win, id, home) = (Rc::downgrade(&w), t.id, site.clone());
        w.permission(Some(id), &site, net::LOCAL, Box::new(move |yes| if let Some(t) = win.upgrade().filter(|_| yes).and_then(|w| w.any_tab(id)) {
            net::let_home(&home);
            // Only when you are still there.
            let url = t.url.borrow().clone();
            if host_of(&url) == home { if let Some(v) = t.view.borrow().clone() { v.load(&url) } }
        }));
    }
    /// A site wants a name and a password before it shows anything, as routers and company pages do.
    fn challenge(&self, r: &AuthenticationRequest) -> bool {
        // Aphelion's own doors get theirs along with the address.
        if r.is_for_proxy() { r.cancel(); return true }
        if !matches!(r.scheme(), AuthenticationScheme::HttpBasic | AuthenticationScheme::HttpDigest | AuthenticationScheme::Ntlm) { return false }
        let (host, port, here) = (r.host().map(String::from).unwrap_or_default(), r.port(), name_of(&self.url()));
        let n = self.info.logins.replace(self.info.logins.get() + 1);
        // Only the site you are on may ask. A picture from somewhere else could pretend to be it.
        if !host.eq_ignore_ascii_case(&here) || n > 4 { r.authenticate(None); return true }
        let name = if matches!(port, 80 | 443) { host } else { format!("{host}:{port}") };
        self.sign_in(r.clone(), name, self.url().starts_with("https:"), r.is_retry());
        true
    }
    /// In a tab you aren't looking at it waits until you are.
    fn sign_in(&self, r: AuthenticationRequest, site: String, secure: bool, again: bool) {
        let Some((w, t)) = self.win().and_then(|w| w.tab_of(self).map(|t| (w, t))) else { return r.cancel() };
        let seen = (t.id == w.active.get() || w.any_tab(t.id).is_some() && w.tab(t.id).is_none()) && !w.locked.get() && !menu::asks();
        let me = self.clone();
        if !seen { return later(0.4, move || me.sign_in(r, site, secure, again)) }
        later(0.0, move || {
            let say = match (again, secure) {
                (true, true) => "That name or password wasn’t right.",
                (true, false) => "That name or password wasn’t right. This connection isn’t encrypted, so others on the network could read them.",
                (false, true) => "The site asks for them before it shows this page.",
                (false, false) => "This connection isn’t encrypted, so others on the network could read them.",
            };
            #[cfg(feature = "drive")]
            let who = {
                // Nobody is there to type, so a test says beforehand what it would be.
                println!("sign in {site:?} {say}");
                let _ = &w;
                std::env::var("APHELION_SIGN").ok().filter(|_| !again).and_then(|s| s.split_once(' ').map(|(a, b)| (a.to_string(), b.to_string())))
            };
            #[cfg(not(feature = "drive"))]
            let who = {
                let (b, said, _) = menu::dialog(Some(&w.shell.window), &format!("Sign in to {site}"), say, &[Field { hint: "Name", value: "", secret: false }, Field { hint: "Password", value: "", secret: true }], &["Sign In", "Cancel"], None);
                (b == Some(0)).then(|| (said[0].clone(), said[1].clone()))
            };
            match who { Some((n, p)) => r.authenticate(Some(&Credential::new(&n, &p, CredentialPersistence::ForSession))), None => r.cancel() }
        });
    }
    /// The page says something, or asks.
    fn says(&self, d: &ScriptDialog) {
        let kind = d.dialog_type();
        let (n, enough) = self.info.says.get();
        let leaving = kind == ScriptDialogType::BeforeUnloadConfirm;
        let Some(w) = self.win().filter(|_| !enough) else { if leaving { d.confirm_set_confirmed(true) } return d.close() };
        let on = Some(&w.shell.window);
        if leaving {
            let yes = menu::ask_two(on, "Leave this page?", "What you typed here may not be saved.", "Leave", "Stay");
            d.confirm_set_confirmed(yes);
            d.close();
            if yes { return }
            // You stay, so the address field shows where you are, not where you were going.
            let me = self.clone();
            return later(0.1, move || if let Some(w) = me.win() { me.stop(); w.on_loading(&me, false, 1.0); let at = me.info.at.borrow().clone(); w.on_url(&me, at) });
        }
        self.info.says.set((n + 1, false));
        let host = name_of(&self.info.at.borrow());
        let title = format!("{} says", if host.is_empty() { "This page" } else { &host });
        let text = d.message().map(String::from).unwrap_or_default();
        let first = d.prompt_get_default_text().map(String::from).unwrap_or_default();
        let field = [Field { hint: "", value: &first, secret: false }];
        let asks = kind == ScriptDialogType::Prompt;
        // From the third one on it could be a page that won't let you go.
        let (b, said, stop) = menu::dialog(on, &title, &text, if asks { &field } else { &[] }, if kind == ScriptDialogType::Alert { &["OK"] } else { &["OK", "Cancel"] }, (n >= 2).then_some("Don’t let this page ask again"));
        match kind { ScriptDialogType::Confirm => d.confirm_set_confirmed(b == Some(0)), ScriptDialogType::Prompt if b == Some(0) => d.prompt_set_text(&said[0]), _ => {} }
        d.close();
        if stop { self.info.says.set((n + 1, true)) }
    }
    /// The menu of a page. True: there is none.
    fn menu(&self, m: &ContextMenu, h: &HitTestResult) -> bool {
        let Some(w) = self.win() else { return true };
        let link = h.link_uri().map(String::from).unwrap_or_default();
        let (text, own) = (self.info.picked.take(), self.info.at.borrow().starts_with("aphelion:"));
        for i in m.items() {
            let named = |a: ContextMenuAction, t: &str| { let n = m.items().iter().position(|x| *x == i).unwrap_or(0); m.remove(&i); m.insert(&ContextMenuItem::from_stock_action_with_label(a, t), n as i32) };
            match i.stock_action() {
                ContextMenuAction::OpenLinkInNewWindow | ContextMenuAction::OpenFrameInNewWindow | ContextMenuAction::InspectElement | ContextMenuAction::InputMethods | ContextMenuAction::Unicode => m.remove(&i),
                a @ ContextMenuAction::OpenImageInNewWindow => named(a, "Open Image in New Tab"),
                a @ ContextMenuAction::OpenVideoInNewWindow => named(a, "Open Video in New Tab"),
                a @ ContextMenuAction::DownloadImageToDisk => named(a, "Save Image to Downloads"),
                ContextMenuAction::Reload if own => m.remove(&i),
                _ => {}
            }
        }
        let ours = w.page_menu(&link, &text);
        if !ours.is_empty() && m.n_items() > 0 { m.prepend(&ContextMenuItem::new_separator()) }
        for i in ours.iter().rev() { m.prepend(&line(i, &w)) }
        // No two dividers in a row where something was taken out, and none at the ends.
        let mut was = true;
        for i in m.items() { if i.is_separator() && was { m.remove(&i) } else { was = i.is_separator() } }
        if let Some(i) = m.last().filter(|i| i.is_separator()) { m.remove(&i) }
        #[cfg(feature = "drive")]
        {
            println!("menu {:?}", m.items().iter().map(|i| if i.is_separator() { "-".into() } else { i.gaction().map(|a| a.name().to_string()).unwrap_or_else(|| format!("{:?}", i.stock_action())) }).collect::<Vec<_>>());
            return true;
        }
        #[cfg(not(feature = "drive"))]
        { m.n_items() == 0 }
    }

    // ── messages ──

    /// A script says something. What comes back goes to the frame it is from.
    fn received(&self, channel: &str, body: &str) -> Option<String> {
        let (w, d) = (self.win()?, serde_json::from_str::<Value>(body).ok()?);
        let get = |k: &str| d[k].as_str().unwrap_or("");
        let (a, v, watch, at) = (get("a"), get("v"), channel == "aphelionwatch", self.info.at.borrow().clone());
        // The page channel exists on every site, so only Aphelion's own pages count as `own`. The other one no site can reach, so it is
        // believed what it says about the frame it is from.
        let own = !watch && get("k") == key() && at.starts_with("aphelion:");
        let host = if watch { get("h").to_string() } else { name_of(&at) };
        if watch {
            match a {
                "seen" => { v.split(' ').take(200).for_each(|u| w.seen(self, u, false)); return None }
                "look" | "names" => return self.hide(d["m"] == true, a, v),
                "picked" => { *self.info.picked.borrow_mut() = v.into(); return None }
                // WebKitGTK has no small window for a video.
                "video" => return None,
                "failed" => self.stopped(&w, v),
                _ => {}
            }
        }
        w.on_message(self, own, d["m"] == true, host.trim_start_matches("www."), channel, a, v);
        None
    }
    /// These addresses didn't load. The ones on the lists were stopped, and one at home may be what the page wants to ask for.
    fn stopped(&self, w: &Rc<Win>, hosts: &str) {
        let at = self.info.at.borrow().clone();
        for h in hosts.split(' ').take(200) {
            if app::stops(h) { if self.wants(BLOCK[0]) { w.seen(self, &format!("https://{h}/"), true) } }
            else if at.starts_with("http") && net::is_local(h) && !net::is_local(&name_of(&at)) && self.wants(LOCAL) { self.ask_local() }
        }
    }
    /// A page, or a frame in it, asks what is left of ads there.
    fn hide(&self, main: bool, what: &str, v: &str) -> Option<String> {
        let host = host_of(&self.info.at.borrow());
        if app::site_open(&host, self.info.private) || app::fix(host.trim_start_matches("www."), self.info.private) > 0 { return None }
        let (url, names) = if what == "look" { (serde_json::from_str::<String>(v).ok()?, String::new()) } else { serde_json::from_str::<(String, Value)>(v).ok().map(|(u, n)| (u, n.to_string()))? };
        if what == "look" && main { self.info.spared.borrow_mut().clear() }
        rules::engine(|e| {
            let mut spared = self.info.spared.borrow_mut();
            if names.is_empty() || !spared.contains_key(&url) {
                let (l, not) = block::look(e, &url, block::strict());
                if spared.len() > 200 { spared.clear() }
                spared.insert(url.clone(), not);
                if names.is_empty() { return Some(l) }
            }
            block::more(e, &names, &spared[&url])
        }).flatten().map(|a| a.to_string())
    }

    // ── how it looks ──

    /// What the page looks like right now, for the moment it slides away.
    pub fn picture(&self, f: impl FnOnce(Option<Canvas>) + 'static) { self.web.snapshot(SnapshotRegion::Visible, SnapshotOptions::NONE, gio::Cancellable::NONE, move |r| f(r.ok().map(Canvas))) }
    /// The same as a file, for you to look at and send.
    pub fn snap(&self, f: impl FnOnce(Option<Vec<u8>>) + 'static) { self.picture(move |p| f(p.map(|p| p.0.save_to_png_bytes().to_vec()))) }
    /// `f` runs when what the page is now has been drawn.
    pub fn drawn(&self, f: impl FnOnce() + 'static) { self.js("1", true, move |_| later(0.04, f)) }
    pub fn zoom(&self) -> f64 { self.web.zoom_level() }
    pub fn set_zoom(&self, z: f64) { self.web.set_zoom_level(z) }
    pub fn focus(&self) { self.web.grab_focus(); }
    /// The process that plays what is heard from here. Not known here.
    pub fn sound_from(&self) -> i32 { 0 }
    pub fn recording(&self) -> bool { self.web.camera_capture_state() != MediaCaptureState::None || self.web.microphone_capture_state() != MediaCaptureState::None }
    pub fn set_muted(&self, on: bool) { self.web.set_is_muted(on || crate::silent()) }
    pub fn phone(&self, on: bool) {
        if self.info.phone.replace(on) == on { return }
        if let Some(s) = WebViewExt::settings(&self.web) { s.set_user_agent(on.then(phone_agent).as_deref()) }
        self.reload();
    }
    /// WebKit's own inspector, for breakpoints and everything else Aphelion's tools don't do.
    pub fn engine_tools(&self) {
        if let Some(s) = WebViewExt::settings(&self.web) { s.set_enable_developer_extras(true) }
        if let Some(i) = self.web.inspector() { i.show() }
    }
    /// `new`: other words than before, which start at the top of the page.
    pub fn find(&self, text: &str, back: bool, new: bool) {
        let Some(f) = self.web.find_controller() else { return };
        if !new { return if back { f.search_previous() } else { f.search_next() } }
        if text.is_empty() { return self.end_find() }
        self.run("getSelection().removeAllRanges()", true);
        // Any case, and around the end.
        let how = FindOptions::CASE_INSENSITIVE | FindOptions::WRAP_AROUND | if back { FindOptions::BACKWARDS } else { FindOptions::NONE };
        f.search(text, how.bits(), 1000);
    }
    pub fn end_find(&self) { self.run(&pages::now_js(false), true); if let Some(f) = self.web.find_controller() { f.search_finish() } }
    /// WebKitGTK has no small window for a video.
    pub fn pop_out(&self, _want: Option<bool>) {}
    pub fn print(&self, shell: &Shell) { self.print_as(shell, &PrintOperation::new(&self.web)) }
    fn print_as(&self, _shell: &Shell, _op: &PrintOperation) {
        #[cfg(feature = "drive")]
        println!("prints {:?}", (true, _shell.window.is_visible()));
        #[cfg(not(feature = "drive"))]
        _op.run_dialog(Some(&_shell.window));
    }

    /// Where the page goes under the bar, and how round its corners are.
    pub fn place(&self, shell: &Shell, at: Option<(R, f64)>) {
        if at.is_none() && self.info.under.get() { return }
        self.info.under.set(false);
        shell.put_page(self.web.upcast_ref(), at);
    }
    /// Where it is, unless it is on its way out.
    pub fn spot(&self) -> Option<R> { self.win().filter(|_| !self.info.under.get()).and_then(|w| w.shell.page_at(self.web.upcast_ref())) }
    /// Another page is on top of all of it now. It stays until that one has arrived.
    pub fn covered(&self) {
        self.info.under.set(true);
        let me = self.clone();
        later(0.3, move || if me.info.under.replace(false) { if let Some(w) = me.win() { w.shell.put_page(me.web.upcast_ref(), None) } });
    }
    /// Comes in from the left, -1, or the right, 1, over the page you leave.
    pub fn aside(&self, side: f64) { if let Some(w) = self.win() { w.shell.page_aside(self.web.upcast_ref(), side) } }
    /// From one window to another, while it goes on with whatever it does.
    pub fn adopt(&self, from: &Shell, to: &Shell) {
        from.drop_page(self.web.upcast_ref());
        *self.info.home.borrow_mut() = to.link();
    }
    pub fn close(&self, shell: &Shell) {
        self.info.gone.set(true);
        self.web.stop_loading();
        self.web.set_is_muted(true);
        shell.drop_page(self.web.upcast_ref());
        leave_parent(self.web.upcast_ref());
        if let Some(c) = self.control() {
            c.remove_all_scripts();
            c.remove_all_filters();
            for (n, w) in [("aphelion", None), ("apheliondev", None), ("aphelionwatch", Some(WORLD))] { c.unregister_script_message_handler(n, w) }
        }
        self.info.lists.borrow_mut().clear();
    }
    pub fn same(&self, o: &View) -> bool { self.web == o.web }

    // ── cookies ──

    /// Cookies this page would send, including ones its scripts can't see.
    pub fn cookies(&self, done: impl FnOnce(Value) + 'static) {
        let (host, Some(jar)) = (name_of(&self.url()), self.web.network_session().and_then(|s| s.cookie_manager())) else { return done(json!([])) };
        jar.all_cookies(gio::Cancellable::NONE, move |r| done(r.unwrap_or_default().into_iter().filter_map(|mut c| {
            let of = c.domain()?.to_string();
            belongs(&host, &of).then(|| json!({"n": c.name().map(String::from), "v": c.value().map(String::from), "d": of, "p": c.path().map(String::from), "s": c.is_secure(), "h": c.is_http_only(), "e": c.expires().map(|t| t.to_unix())}))
        }).collect()));
    }
    pub fn drop_cookie(&self, name: &str, domain: &str, path: &str) {
        let Some(jar) = self.web.network_session().and_then(|s| s.cookie_manager()) else { return };
        let (all, me) = (jar.clone(), [name.to_string(), domain.to_string(), path.to_string()]);
        jar.all_cookies(gio::Cancellable::NONE, move |r| for mut c in r.unwrap_or_default() {
            if [c.name(), c.domain(), c.path()].map(|t| t.map(String::from).unwrap_or_default()) == me { all.delete_cookie(&c, gio::Cancellable::NONE, |_| {}) }
        });
    }
}
const DARK: gdk::RGBA = gdk::RGBA::new(0.035, 0.04, 0.052, 1.0);
/// What is selected goes ahead of the menu. What is typed into a password field stays out of it.
const PICKED_JS: &str = "addEventListener('contextmenu',()=>{const a=document.activeElement;let s=String(getSelection());if(!s&&a&&a.type!=='password'&&a.selectionStart!=null)s=a.value.slice(a.selectionStart,a.selectionEnd);(%POST%)('aphelionwatch','picked',s.slice(0,400))},true)";
/// The Global Privacy Control signal for scripts. Not on sites where "Fix this page" was used.
fn signal_js() -> String {
    if !app::pref_on("signal") { return String::new() }
    let not: Vec<String> = app::with(|a| a.store.borrow().fixes()).unwrap_or_default().into_iter().filter(|f| f.1 > 0).map(|f| f.0).collect();
    format!("(()=>{{'use strict';if(!{}[location.hostname.replace(/^www\\./,'')])try{{Object.defineProperty(Navigator.prototype,'globalPrivacyControl',{{get:()=>true,enumerable:true,configurable:true}})}}catch{{}}}})()", pages::sites(&not))
}
/// One line of Aphelion's own in the menu of a page.
fn line(i: &Item, w: &Rc<Win>) -> ContextMenuItem {
    match i {
        Item::Line => ContextMenuItem::new_separator(),
        Item::Sub(t, sub) => ContextMenuItem::with_submenu(&menu::plain(t), &ContextMenu::with_items(&sub.iter().map(|i| line(i, w)).collect::<Vec<_>>())),
        Item::Act { title, cmd, on, .. } => {
            let a = gio::SimpleAction::new(if cfg!(feature = "drive") { title } else { "line" }, None);
            a.set_enabled(*on);
            let (w, cmd) = (Rc::downgrade(w), cmd.clone());
            a.connect_activate(move |_, _| { let (w, cmd) = (w.clone(), cmd.clone()); later(0.0, move || if let Some(w) = w.upgrade() { w.chose(&cmd) }) });
            ContextMenuItem::from_gaction(&a, &menu::plain(title), None)
        }
    }
}
pub fn belongs(host: &str, domain: &str) -> bool {
    let d = domain.trim_start_matches('.');
    host == d || (domain.starts_with('.') && host.strip_suffix(d).is_some_and(|h| h.ends_with('.')))
}

// ── downloads ──

/// Everything that is downloaded with this website data comes by here.
pub fn hear_downloads(s: &NetworkSession) { let private = s.is_ephemeral(); s.connect_download_started(move |_, d| download(d, private)); }
fn download(d: &Download, private: bool) {
    // A page that is only a file is gone before it is here.
    let hit = d.web_view().and_then(|w| view_of(&w));
    let way = hit.as_ref().map_or((0, private), |(_, v)| (v.info.profile, v.tor()));
    let (id, wrong) = (Rc::new(Cell::new(0u32)), Rc::new(RefCell::new(None::<End>)));
    let (n, from) = (id.clone(), hit.clone());
    d.connect_decide_destination(move |d, name| {
        if let Some((w, v)) = &from { app::only_download(w, v) }
        let url = d.request().and_then(|r| r.uri()).map(String::from).unwrap_or_default();
        let path = app::download_path(name);
        let (d, n, view) = (d.clone(), n.clone(), from.as_ref().map(|f| f.1.clone()));
        let to = move |d: &Download, path: &str| {
            n.set(app::download_started(private, path, &url));
            super::came_by(n.get(), path, &url, private, way);
            app::with(|a| a.plat.downloads.borrow_mut().insert(n.get(), (d.clone(), view.clone())));
            d.set_destination(path);
        };
        if !app::pref_on("ask_save") { to(&d, &path); return true }
        let on = from.as_ref().map(|f| f.0.shell.window.clone());
        later(0.0, move || {
            let p = std::path::Path::new(&path);
            match menu::pick_place(on.as_ref(), p.parent().unwrap_or(p), &p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()) {
                // The system already asked about replacing.
                Some(p) => { d.set_allow_overwrite(true); to(&d, &p) }
                None => d.cancel(),
            }
        });
        true
    });
    let (n, last) = (id.clone(), Cell::new(Instant::now()));
    d.connect_received_data(move |d, _| {
        if n.get() == 0 || last.get().elapsed().as_millis() < 120 { return }
        last.set(Instant::now());
        app::download_moved(n.get(), d.received_data_length() as f64, d.response().map_or(0.0, |r| r.content_length() as f64));
    });
    let bad = wrong.clone();
    d.connect_failed(move |_, e| *bad.borrow_mut() = Some(if e.matches(DownloadError::CancelledByUser) { End::Stopped } else { End::Failed(e.message().trim_end_matches('.').into()) }));
    d.connect_finished(move |d| {
        if id.get() == 0 { return }
        app::with(|a| a.plat.downloads.borrow_mut().remove(&id.get()));
        let end = wrong.take().unwrap_or(End::Done);
        if matches!(end, End::Done) { let n = d.received_data_length() as f64; app::download_moved(id.get(), n, n) }
        app::download_ended(hit.as_ref().map(|h| h.0.clone()), id.get(), end);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cookies_belong_to_their_site() {
        assert!(belongs("a.shop.test", ".shop.test") && belongs("shop.test", ".shop.test") && belongs("shop.test", "shop.test"));
        assert!(!belongs("a.shop.test", "shop.test") && !belongs("othershop.test", ".shop.test"));
    }
}
