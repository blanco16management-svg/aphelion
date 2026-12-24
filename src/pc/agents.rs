//! The Windows engine for `crate::agents`: pages in WebView2 that nobody sees.
use super::hstr;
use crate::agents::{self, Tab, host};
use crate::{block, net};
use serde_json::Value;
use std::cell::{Cell, RefCell};
use std::io::{BufRead, Write};
use std::rc::Rc;
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Ole::OleInitialize;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, Interface, PCWSTR, PWSTR, Result, w};

pub use super::on_main;

#[derive(Default)]
struct Engine { env: RefCell<Option<ICoreWebView2Environment>>, lists: RefCell<Option<adblock::Engine>> }
thread_local!(static ENGINE: Engine = Engine::default());

fn text(f: impl FnOnce(*mut PWSTR) -> Result<()>) -> String { let mut p = PWSTR::null(); if f(&mut p).is_ok() { take_pwstr(p) } else { String::new() } }
fn num<T: Default>(f: impl FnOnce(*mut T) -> Result<()>) -> T { let mut n = T::default(); let _ = f(&mut n); n }

pub fn main() {
    // Hush's folder still has to move, and only the browser itself does that.
    if crate::store::moving() { return eprintln!("Open Aphelion once first.") }
    unsafe {
        let _ = OleInitialize(None);
        let me: HINSTANCE = GetModuleHandleW(None).unwrap().into();
        // Another name than the browser's, so a link that is opened never ends up here. Nobody sees it, but an installer that
        // needs the program closed finds it.
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(asked), hInstance: me, lpszClassName: w!("AphelionAgents"), ..Default::default() });
        let h = CreateWindowExW(WS_EX_TOOLWINDOW, w!("AphelionAgents"), w!("Aphelion for AI agents"), WS_POPUP, 0, 0, 0, 0, None, None, Some(me), None).expect("message window");
        super::HUB.store(h.0 as isize, std::sync::atomic::Ordering::Relaxed);
    }
    std::thread::spawn(|| {
        let (mut from, mut line) = (std::io::stdin().lock(), vec![]);
        while from.read_until(b'\n', &mut line).is_ok_and(|n| n > 0) {
            let l = String::from_utf8_lossy(&std::mem::take(&mut line)).into_owned();
            on_main(move || agents::hear(0, &l));
        }
        // The agent has left.
        on_main(leave);
    });
    let mut m = MSG::default();
    unsafe { while GetMessageW(&mut m, None, 0, 0).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); } }
}
unsafe extern "system" fn asked(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_QUERYENDSESSION => LRESULT(1),
        WM_CLOSE => { leave(); LRESULT(0) }
        WM_ENDSESSION => { if wp.0 != 0 { leave() } LRESULT(0) }
        _ => unsafe { super::hub_proc(h, m, wp, lp) },
    }
}
fn leave() {
    agents::close();
    unsafe { let _ = TerminateProcess(GetCurrentProcess(), 0); }
}
pub fn say(_to: u32, v: &Value) {
    let mut to = std::io::stdout().lock();
    if writeln!(to, "{v}").and_then(|_| to.flush()).is_err() { drop(to); leave() }
}
pub fn put_away() { ENGINE.with(|c| { c.env.take(); c.lists.take(); }) }

pub fn begin() {
    std::thread::spawn(|| { let e = block::load(&block::texts(), true); on_main(move || if agents::wanted() { ENGINE.with(|c| *c.lists.borrow_mut() = Some(e)) }) });
    let asked = unsafe {
        let o = CoreWebView2EnvironmentOptions::default();
        // Nobody looks, so there are no pictures, and pages out of sight work as fast as any other.
        o.set_additional_browser_arguments("--blink-settings=imagesEnabled=false --mute-audio --disable-background-timer-throttling --disable-renderer-backgrounding --disable-backgrounding-occluded-windows".into());
        let o: ICoreWebView2EnvironmentOptions = o.into();
        // An older Aphelion may still work for another agent, and one folder can't have two kinds of engine.
        let dir = crate::store::data_dir().join("agents").join(crate::pages::VERSION);
        let _ = std::fs::create_dir_all(&dir);
        CreateCoreWebView2EnvironmentWithOptions(PCWSTR::null(), &hstr(&dir.display().to_string()), &o, &CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(|r, env| {
            if let Err(e) = r { agents::fail(&e.to_string()); return Ok(()) }
            ENGINE.with(|c| *c.env.borrow_mut() = env);
            agents::ready();
            Ok(())
        })))
    };
    if let Err(e) = asked { agents::fail(&e.to_string()) }
}

/// Listens to one engine event. The page is only held weakly, so closed ones go away.
macro_rules! on {
    ($me:expr, $from:expr, $add:ident, $handler:ident, |$v:ident, $a:ident| $do:block) => {{
        let me = Rc::downgrade($me);
        $from.$add(&$handler::create(Box::new(move |_, args| { if let (Some($v), Some($a)) = (me.upgrade(), args) { $do } Ok(()) })), &mut 0)?;
    }};
}
/// Asks for one more page. `agents::made` gets it.
pub fn make() -> std::result::Result<(), String> {
    let Some(env) = ENGINE.with(|c| c.env.borrow().clone()) else { return Err("it is gone.".into()) };
    let ask = || -> Result<()> { unsafe {
        let e10: ICoreWebView2Environment10 = env.cast()?;
        let o = e10.CreateCoreWebView2ControllerOptions()?;
        // Kept in memory only, and apart from everything you do.
        o.SetIsInPrivateModeEnabled(true)?;
        e10.CreateCoreWebView2ControllerWithOptions(HWND_MESSAGE, &o, &CreateCoreWebView2ControllerCompletedHandler::create(Box::new(|r, ctl| {
            agents::made(r.and_then(|_| ctl.ok_or_else(|| E_FAIL.into())).and_then(wire).map_err(|e| e.to_string()));
            Ok(())
        })))
    } };
    ask().map_err(|e| e.to_string())
}
fn wire(ctl: ICoreWebView2Controller) -> Result<Rc<Tab>> {
    unsafe {
        let web = ctl.CoreWebView2()?;
        // High, so that what only loads when you scroll to it loads as well.
        ctl.SetBounds(RECT { left: 0, top: 0, right: 1280, bottom: 3000 })?;
        ctl.SetIsVisible(true)?;
        let s = web.Settings()?;
        s.SetAreHostObjectsAllowed(false)?;
        s.SetIsWebMessageEnabled(false)?;
        s.SetAreDefaultScriptDialogsEnabled(false)?;
        s.SetIsBuiltInErrorPageEnabled(false)?;
        s.SetAreDevToolsEnabled(false)?;
        if let Ok(s) = s.cast::<ICoreWebView2Settings4>() { s.SetIsPasswordAutosaveEnabled(false)?; s.SetIsGeneralAutofillEnabled(false)? }
        // It would tell Microsoft which pages these are, as in a private window.
        if let Ok(s) = s.cast::<ICoreWebView2Settings8>() { s.SetIsReputationCheckingRequired(false)? }
        let t = Tab::new(Page { ctl, web: web.clone() });
        on!(&t, web, add_NavigationStarting, NavigationStartingEventHandler, |t, a| { starting(&t, &a) });
        // Frames hold ads, videos and buttons of other sites, and nothing that is read here.
        on!(&t, web, add_FrameNavigationStarting, NavigationStartingEventHandler, |_t, a| { a.SetCancel(true)? });
        // What was asked for until now belonged to the page before.
        on!(&t, web, add_ContentLoading, ContentLoadingEventHandler, |t, a| { if num(|p| a.NavigationId(p)) == t.nav.get() { t.calls.take(); } });
        on!(&t, web.cast::<ICoreWebView2_2>()?, add_DOMContentLoaded, DOMContentLoadedEventHandler, |t, a| { if num(|p| a.NavigationId(p)) == t.nav.get() { t.look(true) } });
        on!(&t, web, add_NavigationCompleted, NavigationCompletedEventHandler, |t, a| { completed(&t, &a) });
        on!(&t, web, add_NewWindowRequested, NewWindowRequestedEventHandler, |_t, a| { a.SetHandled(true)? });
        on!(&t, web, add_PermissionRequested, PermissionRequestedEventHandler, |_t, a| { a.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)? });
        on!(&t, web.cast::<ICoreWebView2_4>()?, add_DownloadStarting, DownloadStartingEventHandler, |t, a| { a.SetCancel(true)?; a.SetHandled(true)?; t.end(Err("it is a file, not a page.".into())) });
        if let Ok(web) = web.cast::<ICoreWebView2_10>() { on!(&t, web, add_BasicAuthenticationRequested, BasicAuthenticationRequestedEventHandler, |_t, a| { a.SetCancel(true)? }); }
        on!(&t, web, add_ProcessFailed, ProcessFailedEventHandler, |t, a| {
            let kind = num(|p| a.ProcessFailedKind(p));
            if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED { agents::gone() } else if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED { t.end(Err("the page crashed.".into())) }
        });
        on!(&t, web, add_WebResourceRequested, WebResourceRequestedEventHandler, |t, a| { requested(&t, &a)? });
        on!(&t, web.cast::<ICoreWebView2_2>()?, add_WebResourceResponseReceived, WebResourceResponseReceivedEventHandler, |t, a| {
            if !t.calls.borrow().is_empty() { let u = text(|p| a.Request().and_then(|r| r.Uri(p))); t.calls.borrow_mut().remove(&u); }
        });
        let w22: ICoreWebView2_22 = web.cast()?;
        for k in [COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_PING] {
            w22.AddWebResourceRequestedFilterWithRequestSourceKinds(w!("*"), k, COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL)?;
        }
        Ok(t)
    }
}

pub struct Page { ctl: ICoreWebView2Controller, web: ICoreWebView2 }
impl Page {
    pub fn go(&self, url: &str) -> std::result::Result<(), String> { unsafe { self.web.Navigate(&hstr(url)) }.map_err(|e| e.to_string()) }
    pub fn stop(&self) { let _ = unsafe { self.web.Navigate(w!("about:blank")) }; }
    pub fn close(&self) { let _ = unsafe { self.ctl.Close() }; }
    /// Runs a script in the page. False: it didn't even begin.
    pub fn run(&self, js: &str, then: Box<dyn FnOnce(Value)>) -> bool {
        let then = Cell::new(Some(then));
        unsafe { self.web.ExecuteScript(&hstr(js), &ExecuteScriptCompletedHandler::create(Box::new(move |_, v| { if let Some(f) = then.take() { f(serde_json::from_str(&v).unwrap_or(Value::Null)) } Ok(()) }))) }.is_ok()
    }
}
fn starting(t: &Rc<Tab>, a: &ICoreWebView2NavigationStartingEventArgs) {
    if !unsafe { t.starting(text(|p| a.Uri(p)), num(|p| a.NavigationId(p))) } { let _ = unsafe { a.SetCancel(true) }; }
}
fn completed(t: &Rc<Tab>, a: &ICoreWebView2NavigationCompletedEventArgs) {
    unsafe {
        if !t.busy() || num(|p| a.NavigationId(p)) != t.nav.get() { return }
        let code: i32 = a.cast::<ICoreWebView2NavigationCompletedEventArgs2>().map(|a| num(|p| a.HttpStatusCode(p))).unwrap_or(0);
        t.code.set(code);
        if code == 0 && !num::<BOOL>(|p| a.IsSuccess(p)).as_bool() {
            let why = num(|p| a.WebErrorStatus(p));
            if cfg!(feature = "drive") { eprintln!("no answer from {}: {why:?}", t.url.borrow()) }
            // It goes on to another page.
            if why == COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED { return }
            return t.failed(match why {
                COREWEBVIEW2_WEB_ERROR_STATUS_HOST_NAME_NOT_RESOLVED => "there is no site with that name.",
                COREWEBVIEW2_WEB_ERROR_STATUS_TIMEOUT => "the site didn't answer.",
                COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_COMMON_NAME_IS_INCORRECT | COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_EXPIRED | COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_REVOKED | COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_IS_INVALID => "its connection isn't safe: something is wrong with its certificate.",
                _ => "there is no connection to it.",
            });
        }
    }
    t.loaded()
}
fn requested(t: &Tab, a: &ICoreWebView2WebResourceRequestedEventArgs) -> Result<()> {
    unsafe {
        let what = num(|p| a.ResourceContext(p));
        let url = text(|p| a.Request().and_then(|r| r.Uri(p)));
        if !url.starts_with("http") { return Ok(()) }
        let kind = match what {
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT => "script",
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST | COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH => "xmlhttprequest",
            _ => "",
        };
        let does = if kind.is_empty() || net::is_local(&host(&url)) { block::Does::Stop } else { ENGINE.with(|c| c.lists.borrow().as_ref().map_or(block::Does::Load, |e| block::check(e, &url, &t.url.borrow(), kind, false))) };
        let Some(env) = ENGINE.with(|c| c.env.borrow().clone()) else { return Ok(()) };
        match does {
            block::Does::Load => { if kind != "script" && t.busy() { t.calls.borrow_mut().insert(url); } Ok(()) }
            block::Does::Stop => a.SetResponse(&env.CreateWebResourceResponse(None, 403, w!("Blocked by Aphelion"), w!(""))?),
            block::Does::Swap(kind, body) => a.SetResponse(&env.CreateWebResourceResponse(SHCreateMemStream(Some(body)).as_ref(), 200, w!("OK"), &hstr(&format!("Content-Type: {kind}\r\nAccess-Control-Allow-Origin: *")))?),
        }
    }
}
