//! One web page on the Mac (WebKit), and what WebKit reports back.
use super::draw::ns;
use super::shell::{Shell, alert, nothing};
use crate::app;
use crate::pages;
use crate::ui::R;
use crate::win::Win;
use block2::{DynBlock, RcBlock};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool, ProtocolObject, Sel};
use objc2::{AllocAnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::*;
use objc2_foundation::*;
use objc2_quartz_core::CATransaction;
use objc2_web_kit::*;
use serde_json::{Value, json};
use std::cell::{Cell, OnceCell};
use std::ffi::c_void;
use std::ptr::NonNull;
use std::rc::{Rc, Weak};
use std::sync::OnceLock;

fn s(v: &str) -> Retained<NSString> { NSString::from_str(v) }
const KEYS: [&str; 6] = ["title", "URL", "loading", "estimatedProgress", "themeColor", "_isPlayingAudio"];

/// The same user agent as the Safari on this Mac. It is the same engine, and it blends in.
fn user_agent(phone: bool) -> String {
    static V: OnceLock<String> = OnceLock::new();
    let v = V.get_or_init(|| NSBundle::bundleWithPath(ns_string!("/Applications/Safari.app")).and_then(|b| b.objectForInfoDictionaryKey(ns_string!("CFBundleShortVersionString"))).and_then(|o| o.downcast::<NSString>().ok()).map_or("27.2".into(), |s| s.to_string()));
    if phone { format!("Mozilla/5.0 (iPhone; CPU iPhone OS 18_7 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/{v} Mobile/15E148 Safari/604.1") }
    else { format!("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/{v} Safari/605.1.15") }
}
pub fn store_for(private: bool, mtm: MainThreadMarker) -> Retained<WKWebsiteDataStore> {
    unsafe { if private { WKWebsiteDataStore::nonPersistentDataStore(mtm) } else { WKWebsiteDataStore::defaultDataStore(mtm) } }
}

/// A sleeping page: its history and scroll position.
pub struct Saved(Retained<AnyObject>);
#[derive(Default)]
struct Info { private: bool, tor: bool, agent: Cell<bool> }
#[derive(Clone)]
pub struct View { pub web: Retained<WKWebView>, info: Rc<Info> }

impl View {
    /// `popup`: the settings WebKit hands over when a page opens a window; they keep the two connected.
    pub fn make(shell: &Shell, tor: bool, popup: Option<&WKWebViewConfiguration>) -> View {
        let mtm = shell.window.mtm();
        let d = &shell.delegate;
        unsafe {
            let own = WKWebViewConfiguration::new(mtm);
            let c = popup.unwrap_or(&own);
            let control = WKUserContentController::new(mtm);
            let world = WKContentWorld::worldWithName(&s("hush"), mtm);
            control.addScriptMessageHandler_name(ProtocolObject::from_ref(&**d), &s("hush"));
            control.addScriptMessageHandler_contentWorld_name(ProtocolObject::from_ref(&**d), &world, &s("hushwatch"));
            app::with(|a| {
                for r in a.plat.rules.borrow().iter() { control.addContentRuleList(r) }
                if let Some(g) = a.plat.guard.borrow().as_ref().filter(|_| tor) { control.addContentRuleList(g) }
            });
            c.setUserContentController(&control);
            if popup.is_none() {
                c.setWebsiteDataStore(&shell.data.borrow());
                c.setURLSchemeHandler_forURLScheme(Some(ProtocolObject::from_ref(&**d)), &s("hush"));
                let p = c.preferences();
                // WebKit's pretend camera, so tests never touch the real one.
                #[cfg(feature = "drive")]
                let _: () = msg_send![&p, _setMockCaptureDevicesEnabled: true];
                p.setElementFullscreenEnabled(true);
                p.setJavaScriptCanOpenWindowsAutomatically(false);
                p.setTabFocusesLinks(true);
                p.setInactiveSchedulingPolicy(WKInactiveSchedulingPolicy::Throttle);
                if p.respondsToSelector(sel!(_setAllowsPictureInPictureMediaPlayback:)) {
                    let _: () = msg_send![&p, _setAllowsPictureInPictureMediaPlayback: true];
                }
                if tor { super::tor::harden(&p); }
            }
            let web = WKWebView::initWithFrame_configuration(WKWebView::alloc(mtm), shell.stage.bounds(), c);
            web.setNavigationDelegate(Some(ProtocolObject::from_ref(&**d)));
            web.setUIDelegate(Some(ProtocolObject::from_ref(&**d)));
            web.setCustomUserAgent(Some(&s(&user_agent(false))));
            web.setAllowsBackForwardNavigationGestures(true);
            web.setAllowsMagnification(true);
            web.setInspectable(true);
            web.setUnderPageBackgroundColor(Some(&super::draw::color((0.035, 0.04, 0.052, 1.0))));
            for k in KEYS { web.addObserver_forKeyPath_options_context(d, &s(k), NSKeyValueObservingOptions::New, std::ptr::null_mut()) }
            let v = View { web, info: Rc::new(Info { private: shell.private, tor, agent: Cell::new(false) }) };
            v.scripts();
            // Tests stay silent, and also run behind a locked screen where pages would act as if hidden.
            #[cfg(feature = "drive")]
            {
                v.set_muted(true);
                if v.web.respondsToSelector(sel!(_setWindowOcclusionDetectionEnabled:)) { let _: () = msg_send![&v.web, _setWindowOcclusionDetectionEnabled: false]; }
            }
            v
        }
    }
    fn control(&self) -> Retained<WKUserContentController> { unsafe { self.web.configuration().userContentController() } }

    pub fn scripts(&self) {
        let mtm = self.web.mtm();
        let start = WKUserScriptInjectionTime::AtDocumentStart;
        unsafe {
            let c = self.control();
            c.removeAllUserScripts();
            let world = WKContentWorld::worldWithName(&s("hush"), mtm);
            let page = |js: &str| c.addUserScript(&WKUserScript::initWithSource_injectionTime_forMainFrameOnly(WKUserScript::alloc(mtm), &s(js), start, false));
            c.addUserScript(&WKUserScript::initWithSource_injectionTime_forMainFrameOnly_inContentWorld(WKUserScript::alloc(mtm), &s(&pages::own_js(self.info.private)), start, false, &world));
            page(&pages::page_js(self.info.tor));
            if self.info.agent.get() { c.addUserScript(&WKUserScript::initWithSource_injectionTime_forMainFrameOnly(WKUserScript::alloc(mtm), &s(&pages::agent_js()), start, true)) }
        }
    }
    /// The developer tools' helper. Only in pages being inspected.
    pub fn agent(&self, on: bool) {
        let Some(d) = (unsafe { self.web.navigationDelegate() }) else { return };
        if self.info.agent.replace(on) == on { return }
        unsafe {
            if on { let _: () = msg_send![&self.control(), addScriptMessageHandler: &*d, name: ns_string!("hushdev")]; } else { self.control().removeScriptMessageHandlerForName(ns_string!("hushdev")) }
        }
        self.scripts();
        if on { self.run(&pages::agent_js(), false) } else { self.run("window.__hushdev&&__hushdev({c:'off'})", false) }
    }

    pub fn same(&self, o: &View) -> bool { std::ptr::eq(&*self.web, &*o.web) }
    pub fn load(&self, url: &str) {
        if let Some(u) = NSURL::URLWithString(&s(url)) { unsafe { self.web.loadRequest(&NSURLRequest::requestWithURL(&u)) }; }
    }
    pub fn restore(&self, saved: Saved, _url: &str) { unsafe { self.web.setInteractionState(Some(&saved.0)) } }
    pub fn rest(&self) -> Option<Saved> { unsafe { self.web.interactionState() }.map(Saved) }
    pub fn reload(&self) { unsafe { self.web.reload() }; }
    pub fn stop(&self) { unsafe { self.web.stopLoading() } }
    pub fn back(&self) { unsafe { self.web.goBack() }; }
    pub fn forward(&self) { unsafe { self.web.goForward() }; }
    pub fn can_back(&self) -> bool { unsafe { self.web.canGoBack() } }
    pub fn can_forward(&self) -> bool { unsafe { self.web.canGoForward() } }
    pub fn url(&self) -> String { unsafe { self.web.URL() }.and_then(|u| u.absoluteString()).map(|u| u.to_string()).unwrap_or_default() }
    pub fn zoom(&self) -> f64 { unsafe { self.web.pageZoom() } }
    pub fn set_zoom(&self, z: f64) { unsafe { self.web.setPageZoom(z) } }
    pub fn focus(&self) { if let Some(w) = self.web.window() { w.makeFirstResponder(Some(&self.web)); } }
    pub fn recording(&self) -> bool { unsafe { self.web.cameraCaptureState() != WKMediaCaptureState::None || self.web.microphoneCaptureState() != WKMediaCaptureState::None } }
    pub fn set_muted(&self, on: bool) {
        let on = on || cfg!(feature = "drive");
        if self.web.respondsToSelector(sel!(_setPageMuted:)) { let _: () = unsafe { msg_send![&self.web, _setPageMuted: on as usize] }; }
    }
    pub fn phone(&self, on: bool) {
        let ua = user_agent(on);
        if unsafe { self.web.customUserAgent() }.is_none_or(|u| u.to_string() != ua) {
            unsafe { self.web.setCustomUserAgent(Some(&s(&ua))) };
            self.reload();
        }
    }
    /// Safari's own inspector, for breakpoints and everything else Hush's tools don't do.
    pub fn engine_tools(&self) {
        if self.web.respondsToSelector(sel!(_inspector)) {
            let i: Option<Retained<AnyObject>> = unsafe { msg_send![&self.web, _inspector] };
            if let Some(i) = i { let _: () = unsafe { msg_send![&i, show] }; }
        }
    }

    pub fn run(&self, js: &str, own: bool) { self.js(js, own, |_| {}) }
    /// Runs a script and gives its value, or what went wrong.
    pub fn js(&self, js: &str, own: bool, done: impl FnOnce(Result<Value, String>) + 'static) {
        let mtm = self.web.mtm();
        let done = Cell::new(Some(done));
        let b = RcBlock::new(move |r: *mut AnyObject, e: *mut NSError| if let Some(f) = done.take() {
            f(match unsafe { e.as_ref() } {
                // 5: ran fine, but the result is something like a function that can't be handed over.
                Some(e) if e.code() == 5 => Ok(Value::Null),
                Some(e) => Err(e.userInfo().objectForKey(ns_string!("WKJavaScriptExceptionMessage")).and_then(|m| m.downcast::<NSString>().ok()).unwrap_or_else(|| e.localizedDescription()).to_string()),
                None => Ok(value(unsafe { r.as_ref() })),
            })
        });
        unsafe {
            let world = if own { WKContentWorld::worldWithName(&s("hush"), mtm) } else { WKContentWorld::pageWorld(mtm) };
            self.web.evaluateJavaScript_inFrame_inContentWorld_completionHandler(&s(js), None, &world, Some(&b));
        }
    }

    pub fn find(&self, text: &str, back: bool) {
        unsafe {
            let c = WKFindConfiguration::new(self.web.mtm());
            c.setBackwards(back);
            let done = RcBlock::new(|_: NonNull<WKFindResult>| {});
            self.web.findString_withConfiguration_completionHandler(&s(text), Some(&c), &done);
        }
    }
    pub fn print(&self, shell: &Shell) {
        unsafe {
            let op = self.web.printOperationWithPrintInfo(&NSPrintInfo::sharedPrintInfo());
            if let Some(p) = op.view() { p.setFrame(self.web.bounds()) }
            op.runOperationModalForWindow_delegate_didRunSelector_contextInfo(&shell.window, None, None, std::ptr::null_mut());
        }
    }

    /// Where the page goes under the bar, if it has rounded corners, and if it is the active half.
    pub fn place(&self, shell: &Shell, at: Option<(R, bool, bool)>) {
        let v = &self.web;
        let Some((at, round, on)) = at else { return v.removeFromSuperview() };
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        v.setFrame(ns(at));
        v.setWantsLayer(true);
        if let Some(l) = v.layer() {
            l.setCornerRadius(if round { 9.0 } else { 0.0 });
            l.setMasksToBounds(round);
            l.setBorderWidth(if on { 1.5 } else { 0.0 });
            l.setBorderColor(Some(&super::draw::color(crate::ui::tone(app::accent(), 1.0)).CGColor()));
        }
        if unsafe { v.superview() }.is_none() { shell.stage.addSubview(v) }
        CATransaction::commit();
    }
    pub fn close(&self, shell: &Shell) {
        let v = &self.web;
        unsafe {
            for k in KEYS { v.removeObserver_forKeyPath(&shell.delegate, &s(k)) }
            v.setNavigationDelegate(None);
            v.setUIDelegate(None);
            v.stopLoading();
            v.pauseAllMediaPlaybackWithCompletionHandler(None);
            self.control().removeAllScriptMessageHandlers();
        }
        v.removeFromSuperview();
    }

    fn cookie_store(&self) -> Retained<WKHTTPCookieStore> { unsafe { self.web.configuration().websiteDataStore().httpCookieStore() } }
    /// Cookies this page would send, including ones its scripts can't see.
    pub fn cookies(&self, done: impl FnOnce(Value) + 'static) {
        let host = url::Url::parse(&self.url()).ok().and_then(|u| u.host_str().map(String::from)).unwrap_or_default();
        let done = Cell::new(Some(done));
        let b = RcBlock::new(move |all: NonNull<NSArray<NSHTTPCookie>>| {
            let list = unsafe { all.as_ref() }.iter().filter(|c| belongs(&host, &c.domain().to_string()))
                .map(|c| json!({"n": c.name().to_string(), "v": c.value().to_string(), "d": c.domain().to_string(), "p": c.path().to_string(), "s": c.isSecure(), "h": c.isHTTPOnly(), "e": c.expiresDate().map(|d| d.timeIntervalSince1970())})).collect();
            if let Some(f) = done.take() { f(list) }
        });
        unsafe { self.cookie_store().getAllCookies(&b) };
    }
    pub fn drop_cookie(&self, name: &str, domain: &str, path: &str) {
        let (jar, me) = (self.cookie_store(), (name.to_string(), domain.to_string(), path.to_string()));
        let store = jar.clone();
        let b = RcBlock::new(move |all: NonNull<NSArray<NSHTTPCookie>>| for c in unsafe { all.as_ref() }.iter() {
            if (c.name().to_string(), c.domain().to_string(), c.path().to_string()) == me { unsafe { store.deleteCookie_completionHandler(&c, Some(&nothing())) } }
        });
        unsafe { jar.getAllCookies(&b) };
    }
}
pub fn belongs(host: &str, domain: &str) -> bool {
    let d = domain.trim_start_matches('.');
    host == d || (domain.starts_with('.') && host.strip_suffix(d).is_some_and(|h| h.ends_with('.')))
}

fn value(o: Option<&AnyObject>) -> Value {
    let Some(o) = o else { return Value::Null };
    if let Some(s) = o.downcast_ref::<NSString>() { return s.to_string().into() }
    if let Some(n) = o.downcast_ref::<NSNumber>() {
        // Booleans arrive as a special kind of number.
        let yes: bool = unsafe { msg_send![n, isKindOfClass: NSNumber::new_bool(true).class()] };
        return if yes { n.boolValue().into() } else { json!(n.doubleValue()) };
    }
    if unsafe { NSJSONSerialization::isValidJSONObject(o) } {
        return unsafe { NSJSONSerialization::dataWithJSONObject_options_error(o, NSJSONWritingOptions::empty()) }.ok().and_then(|d| serde_json::from_slice(&d.to_vec()).ok()).unwrap_or(Value::Null);
    }
    Value::Null
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HushDelegate"]
    #[ivars = OnceCell<Weak<Win>>]
    pub struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    impl Delegate {
        #[unsafe(method(observeValueForKeyPath:ofObject:change:context:))]
        fn observe(&self, key: Option<&NSString>, obj: Option<&AnyObject>, _c: Option<&NSDictionary>, _x: *mut c_void) {
            if let (Some(k), Some(v)) = (key, obj.and_then(|o| o.downcast_ref::<WKWebView>())) { self.changed(&k.to_string(), v); }
        }
        /// Camera and microphone: Hush asks once per site and remembers.
        #[unsafe(method(webView:requestMediaCapturePermissionForOrigin:initiatedByFrame:type:decisionHandler:))]
        unsafe fn capture(&self, v: &WKWebView, o: &WKSecurityOrigin, _f: &WKFrameInfo, kind: WKMediaCaptureType, done: &DynBlock<dyn Fn(WKPermissionDecision)>) {
            let done = done.copy();
            let Some(w) = self.win() else { return done.call((WKPermissionDecision::Deny,)) };
            let host = unsafe { o.host() }.to_string();
            let kind = match kind { WKMediaCaptureType::Camera => "camera", WKMediaCaptureType::Microphone => "microphone", _ => "camera and microphone" };
            let tab = w.tab_of(&self.view(v)).map(|t| t.id);
            w.permission(tab, host.trim_start_matches("www."), kind, Box::new(move |yes| done.call((if yes { WKPermissionDecision::Grant } else { WKPermissionDecision::Deny },))));
        }
    }

    unsafe impl WKNavigationDelegate for Delegate {
        #[unsafe(method(webView:decidePolicyForNavigationAction:preferences:decisionHandler:))]
        unsafe fn action(&self, v: &WKWebView, a: &WKNavigationAction, p: &WKWebpagePreferences, done: &DynBlock<dyn Fn(WKNavigationActionPolicy, NonNull<WKWebpagePreferences>)>) {
            self.shield(a, p);
            done.call((self.policy(v, a), NonNull::from(p)));
        }
        #[unsafe(method(webView:decidePolicyForNavigationResponse:decisionHandler:))]
        unsafe fn response(&self, _v: &WKWebView, r: &WKNavigationResponse, done: &DynBlock<dyn Fn(WKNavigationResponsePolicy)>) {
            let attached = unsafe { r.response() }.downcast_ref::<NSHTTPURLResponse>().and_then(|h| h.valueForHTTPHeaderField(ns_string!("Content-Disposition"))).is_some_and(|d| d.to_string().trim_start().to_lowercase().starts_with("attachment"));
            done.call((if unsafe { r.canShowMIMEType() } && !attached { WKNavigationResponsePolicy::Allow } else { WKNavigationResponsePolicy::Download },));
        }
        #[unsafe(method(webView:navigationAction:didBecomeDownload:))]
        unsafe fn action_download(&self, _v: &WKWebView, _a: &WKNavigationAction, d: &WKDownload) { self.keep(d); }
        #[unsafe(method(webView:navigationResponse:didBecomeDownload:))]
        unsafe fn response_download(&self, _v: &WKWebView, _r: &WKNavigationResponse, d: &WKDownload) { self.keep(d); }
        #[unsafe(method(webView:didCommitNavigation:))]
        unsafe fn commit(&self, v: &WKWebView, _n: Option<&WKNavigation>) { if let Some(w) = self.win() { w.on_commit(&self.view(v)) } }
        #[unsafe(method(webView:didFinishNavigation:))]
        unsafe fn finish(&self, v: &WKWebView, _n: Option<&WKNavigation>) { if let Some(w) = self.win() { w.on_finish(&self.view(v)) } }
        #[unsafe(method(webView:didFailProvisionalNavigation:withError:))]
        unsafe fn failed(&self, v: &WKWebView, _n: Option<&WKNavigation>, e: &NSError) {
            // -999: cancelled. 102 and 204: became a download or a media plug-in took over.
            if matches!(e.code(), -999 | 102 | 204) { return; }
            let bad = e.userInfo().objectForKey(ns_string!("NSErrorFailingURLStringKey")).and_then(|o| o.downcast::<NSString>().ok()).map(|s| s.to_string());
            let Some(url) = bad.or_else(|| self.win().and_then(|w| w.tab_of(&self.view(v))).map(|t| t.url.borrow().clone())) else { return };
            let html = pages::error(&url, &e.localizedDescription().to_string());
            unsafe { v.loadHTMLString_baseURL(&s(&html), NSURL::URLWithString(&s(&url)).as_deref()); }
        }
        #[unsafe(method(webViewWebContentProcessDidTerminate:))]
        unsafe fn died(&self, v: &WKWebView) { unsafe { v.reload(); } }
    }

    unsafe impl WKUIDelegate for Delegate {
        #[unsafe(method_id(webView:createWebViewWithConfiguration:forNavigationAction:windowFeatures:))]
        unsafe fn create(&self, v: &WKWebView, c: &WKWebViewConfiguration, a: &WKNavigationAction, _f: &WKWindowFeatures) -> Option<Retained<WKWebView>> { self.opened(v, c, a) }
        #[unsafe(method(webViewDidClose:))]
        unsafe fn closed(&self, v: &WKWebView) {
            if let Some(w) = self.win() { if let Some(t) = w.tab_of(&self.view(v)) { w.close_tab(t.id); } }
        }
        #[unsafe(method(webView:runJavaScriptAlertPanelWithMessage:initiatedByFrame:completionHandler:))]
        unsafe fn alert(&self, _v: &WKWebView, m: &NSString, f: &WKFrameInfo, done: &DynBlock<dyn Fn()>) {
            self.panel(f, m, false).runModal();
            done.call(());
        }
        #[unsafe(method(webView:runJavaScriptConfirmPanelWithMessage:initiatedByFrame:completionHandler:))]
        unsafe fn confirm(&self, _v: &WKWebView, m: &NSString, f: &WKFrameInfo, done: &DynBlock<dyn Fn(Bool)>) {
            done.call((Bool::new(self.panel(f, m, true).runModal() == NSAlertFirstButtonReturn),));
        }
        #[unsafe(method(webView:runJavaScriptTextInputPanelWithPrompt:defaultText:initiatedByFrame:completionHandler:))]
        unsafe fn prompt(&self, _v: &WKWebView, m: &NSString, d: Option<&NSString>, f: &WKFrameInfo, done: &DynBlock<dyn Fn(*mut NSString)>) {
            let p = self.panel(f, m, true);
            let t = NSTextField::new(self.mtm());
            t.setFrame(super::draw::rect(0.0, 0.0, 260.0, 24.0));
            t.setStringValue(d.unwrap_or(ns_string!("")));
            p.setAccessoryView(Some(&t));
            if p.runModal() == NSAlertFirstButtonReturn {
                let v = t.stringValue();
                done.call((Retained::as_ptr(&v).cast_mut(),));
            } else {
                done.call((std::ptr::null_mut(),));
            }
        }
        #[unsafe(method(webView:runOpenPanelWithParameters:initiatedByFrame:completionHandler:))]
        unsafe fn choose(&self, _v: &WKWebView, o: &WKOpenPanelParameters, _f: &WKFrameInfo, done: &DynBlock<dyn Fn(*mut NSArray<NSURL>)>) {
            let p = NSOpenPanel::openPanel(self.mtm());
            p.setAllowsMultipleSelection(unsafe { o.allowsMultipleSelection() });
            p.setCanChooseDirectories(unsafe { o.allowsDirectories() });
            if p.runModal() == NSModalResponseOK {
                let u = p.URLs();
                done.call((Retained::as_ptr(&u).cast_mut(),));
            } else {
                done.call((std::ptr::null_mut(),));
            }
        }
    }

    unsafe impl WKScriptMessageHandler for Delegate {
        #[unsafe(method(userContentController:didReceiveScriptMessage:))]
        unsafe fn message(&self, _c: &WKUserContentController, m: &WKScriptMessage) { self.received(m); }
    }

    unsafe impl WKURLSchemeHandler for Delegate {
        #[unsafe(method(webView:startURLSchemeTask:))]
        unsafe fn start(&self, _v: &WKWebView, t: &ProtocolObject<dyn WKURLSchemeTask>) { self.serve(t); }
        #[unsafe(method(webView:stopURLSchemeTask:))]
        unsafe fn stop(&self, _v: &WKWebView, _t: &ProtocolObject<dyn WKURLSchemeTask>) {}
    }

    unsafe impl WKDownloadDelegate for Delegate {
        #[unsafe(method(download:decideDestinationUsingResponse:suggestedFilename:completionHandler:))]
        unsafe fn place(&self, d: &WKDownload, _r: &NSURLResponse, name: &NSString, done: &DynBlock<dyn Fn(*mut NSURL)>) {
            let mut path = app::download_path(&name.to_string());
            if app::pref_on("ask_save") {
                let p = NSSavePanel::savePanel(self.mtm());
                p.setNameFieldStringValue(name);
                if p.runModal() != NSModalResponseOK { return done.call((std::ptr::null_mut(),)) }
                if let Some(u) = p.URL().and_then(|u| u.path()) {
                    path = u.to_string();
                    // The panel already asked about replacing; WebKit refuses to write over a file.
                    NSFileManager::defaultManager().trashItemAtURL_resultingItemURL_error(&NSURL::fileURLWithPath(&u), None).ok();
                }
            }
            let url = unsafe { d.originalRequest() }.and_then(|r| r.URL()).and_then(|u| u.absoluteString()).map(|u| u.to_string()).unwrap_or_default();
            let id = app::download_started(self.win().is_none_or(|w| w.private), &path, &url);
            super::watch_download(id, d);
            let u = NSURL::fileURLWithPath(&s(&path));
            done.call((Retained::as_ptr(&u).cast_mut(),));
        }
        #[unsafe(method(downloadDidFinish:))]
        unsafe fn finished_download(&self, d: &WKDownload) {
            let path = d.progress().fileURL().and_then(|u| u.path()).map(|p| p.to_string());
            if let Some(id) = super::forget_download(d) { app::download_done(self.win(), id, path.as_deref()) }
        }
        #[unsafe(method(download:didFailWithError:resumeData:))]
        unsafe fn failed_download(&self, d: &WKDownload, e: &NSError, _r: Option<&NSData>) {
            if let Some(id) = super::forget_download(d) { app::download_done(self.win(), id, None) }
            if e.code() != -999 { if let Some(w) = self.win() { w.shell.tell("The download stopped", &e.localizedDescription().to_string()) } }
        }
    }

    unsafe impl NSWindowDelegate for Delegate {
        #[unsafe(method(windowDidResize:))]
        fn resized(&self, _n: &NSNotification) { if let Some(w) = self.win() { w.shell.layout(); w.place(); } }
        #[unsafe(method(windowDidExitFullScreen:))]
        fn small(&self, _n: &NSNotification) { if let Some(w) = self.win() { w.shell.layout(); } }
        #[unsafe(method(windowDidResignKey:))]
        fn away(&self, _n: &NSNotification) { if let Some(w) = self.win() { w.end_picks(); w.close_player(); } }
        #[unsafe(method(windowWillClose:))]
        fn closing(&self, _n: &NSNotification) { if let Some(w) = self.win() { app::closed(&w); } }
    }

    unsafe impl NSControlTextEditingDelegate for Delegate {
        #[unsafe(method(controlTextDidChange:))]
        fn typing(&self, n: &NSNotification) {
            let Some(w) = self.win() else { return };
            if self.is(n, &w.shell.find) { if let Some(v) = w.web() { v.find(&w.shell.finding(), false) } } else { w.typed() }
        }
        #[unsafe(method(controlTextDidBeginEditing:))]
        fn began(&self, _n: &NSNotification) { if let Some(w) = self.win() { w.shell.redraw(); } }
        #[unsafe(method(controlTextDidEndEditing:))]
        fn ended(&self, n: &NSNotification) {
            let Some(w) = self.win() else { return };
            if self.is(n, &w.shell.address) {
                w.end_picks();
                let me = Rc::downgrade(&w);
                super::later(0.0, move || if let Some(w) = me.upgrade() { w.show_address() });
            }
        }
        #[unsafe(method(control:textView:doCommandBySelector:))]
        unsafe fn key(&self, c: &NSControl, _t: &NSTextView, k: Sel) -> bool { self.pressed(c, k) }
    }
    unsafe impl NSTextFieldDelegate for Delegate {}
);

impl Delegate {
    pub fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(OnceCell::new());
        unsafe { msg_send![super(this), init] }
    }
    pub fn bind(&self, w: Weak<Win>) { let _ = self.ivars().set(w); }
    fn win(&self) -> Option<Rc<Win>> { self.ivars().get()?.upgrade() }
    fn is(&self, n: &NSNotification, f: &NSTextField) -> bool {
        n.object().is_some_and(|o| std::ptr::eq(Retained::as_ptr(&o) as *const u8, f as *const _ as *const u8))
    }
    /// Hush's own handle for a WebKit view.
    fn view(&self, v: &WKWebView) -> View {
        let known = self.win().and_then(|w| w.tabs.borrow().iter().flat_map(|t| [t.view.borrow().clone(), t.dev.borrow().clone()]).flatten().find(|x| std::ptr::eq(&*x.web, v)));
        known.unwrap_or_else(|| View { web: unsafe { Retained::retain(v as *const _ as *mut WKWebView) }.unwrap(), info: Rc::default() })
    }

    fn opened(&self, v: &WKWebView, c: &WKWebViewConfiguration, a: &WKNavigationAction) -> Option<Retained<WKWebView>> {
        let url = unsafe { a.request() }.URL().and_then(|u| u.absoluteString()).map(|u| u.to_string()).unwrap_or_default();
        let w = self.win().filter(|_| !url.starts_with("hush:") && !url.starts_with("file:"))?;
        let old = self.view(v);
        // Links in Hush's own pages and tools open as normal tabs.
        if old.url().starts_with("hush:") { w.new_tab(&url, true); return None }
        let tor = old.info.tor;
        Some(w.popup(&url, |shell| View::make(shell, tor, Some(c))).web)
    }

    fn pressed(&self, c: &NSControl, k: Sel) -> bool {
        let Some(w) = self.win() else { return false };
        let finding = std::ptr::eq(c as *const _ as *const u8, &*w.shell.find as *const _ as *const u8);
        if k == sel!(cancelOperation:) {
            if finding { w.shell.find_bar(false) }
            w.end_typing();
        } else if k == sel!(insertNewline:) {
            if finding { if let Some(v) = w.web() { v.find(&w.shell.finding(), false) } } else { w.submit() }
        } else if k == sel!(moveDown:) && !finding { w.pick_step(1) }
        else if k == sel!(moveUp:) && !finding { w.pick_step(-1) }
        else { return false }
        true
    }

    fn changed(&self, key: &str, web: &WKWebView) {
        let Some(w) = self.win() else { return };
        let v = self.view(web);
        unsafe {
            match key {
                "title" => w.on_title(&v, web.title().map(|s| s.to_string()).unwrap_or_default()),
                "URL" => w.on_url(&v, v.url()),
                "loading" | "estimatedProgress" => w.on_loading(&v, web.isLoading(), web.estimatedProgress()),
                "themeColor" => w.on_tint(&v, web.themeColor().and_then(|c| c.colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())).map(|c| (c.redComponent(), c.greenComponent(), c.blueComponent()))),
                "_isPlayingAudio" => { let on: bool = msg_send![web, _isPlayingAudio]; w.on_noise(&v, on) }
                _ => {}
            }
        }
    }

    /// Blocking can be off for one site. The setting follows the page, not the window.
    fn shield(&self, a: &WKNavigationAction, p: &WKWebpagePreferences) {
        if unsafe { a.targetFrame() }.is_some_and(|f| !unsafe { f.isMainFrame() }) || !p.respondsToSelector(sel!(_setContentBlockersEnabled:)) { return }
        let host = unsafe { a.request() }.URL().and_then(|u| u.host()).map(|h| h.to_string()).unwrap_or_default();
        let _: () = unsafe { msg_send![p, _setContentBlockersEnabled: !app::site_open(&host)] };
    }

    fn policy(&self, v: &WKWebView, a: &WKNavigationAction) -> WKNavigationActionPolicy {
        use WKNavigationActionPolicy as P;
        let Some(url) = unsafe { a.request() }.URL() else { return P::Cancel };
        let scheme = url.scheme().map(|s| s.to_string().to_lowercase()).unwrap_or_default();
        let text = url.absoluteString().map(|s| s.to_string()).unwrap_or_default();
        let main = unsafe { a.targetFrame() }.is_none_or(|f| unsafe { f.isMainFrame() });
        let kind = unsafe { a.navigationType() };
        let Some(w) = self.win() else { return P::Cancel };
        match scheme.as_str() {
            // Only Hush itself (the address bar and its own pages) may open hush:// or local files.
            "hush" | "file" => {
                let me = self.view(v);
                let from = unsafe { v.URL() }.and_then(|u| u.scheme()).map(|s| s.to_string());
                let typed = kind == WKNavigationType::Other && w.tab_of(&me).is_some_and(|t| *t.url.borrow() == text);
                let history = matches!(kind, WKNavigationType::BackForward | WKNavigationType::Reload);
                if main && (from.as_deref() == Some("hush") || from.is_none() || typed || history) { P::Allow } else { P::Cancel }
            }
            "http" | "https" => {
                if unsafe { a.shouldPerformDownload() } { return P::Download }
                let flags = unsafe { a.modifierFlags() };
                let middle = unsafe { a.buttonNumber() } == 2 || flags.contains(NSEventModifierFlags::Command);
                // The tools' own pane never turns into a website.
                let tools = main && w.dev_of(&self.view(v)).is_some();
                if tools || (middle && kind == WKNavigationType::LinkActivated) {
                    w.new_tab(&text, tools || flags.contains(NSEventModifierFlags::Shift));
                    return P::Cancel;
                }
                P::Allow
            }
            "about" | "blob" | "data" | "javascript" => if unsafe { a.shouldPerformDownload() } { P::Download } else { P::Allow },
            _ => {
                if main && kind == WKNavigationType::LinkActivated && w.shell.ask("Open another app?", &format!("{} wants to open a {scheme} link.", unsafe { v.URL() }.and_then(|u| u.host()).map(|h| h.to_string()).unwrap_or("This page".into())), "Open") {
                    NSWorkspace::sharedWorkspace().openURL(&url);
                }
                P::Cancel
            }
        }
    }

    fn received(&self, m: &WKScriptMessage) {
        let (Some(w), Some(web)) = (self.win(), unsafe { m.webView() }) else { return };
        let body = unsafe { m.body() };
        let Some(d) = body.downcast_ref::<NSDictionary>() else { return };
        let get = |k: &str| d.objectForKey(&*s(k)).and_then(|o| o.downcast::<NSString>().ok()).map(|s| s.to_string()).unwrap_or_default();
        let f = unsafe { m.frameInfo() };
        let o = unsafe { f.securityOrigin() };
        // The page channel exists on every site, so only Hush's own pages count as `own`.
        let (own, host) = unsafe { (o.protocol().to_string() == "hush", o.host().to_string()) };
        w.on_message(&self.view(&web), own, unsafe { f.isMainFrame() }, host.trim_start_matches("www."), &unsafe { m.name() }.to_string(), &get("a"), &get("v"));
    }

    fn serve(&self, t: &ProtocolObject<dyn WKURLSchemeTask>) {
        let req = unsafe { t.request() };
        let Some(url) = req.URL() else { return };
        let doc = req.mainDocumentURL().and_then(|u| u.scheme()).is_none_or(|s| s.to_string() == "hush");
        let name = url.host().map(|h| h.to_string()).unwrap_or_default();
        let (private, tor) = self.win().map_or((true, false), |w| (w.private && name != "dev", w.tor.get()));
        let playing = if name == "newtab" { app::playing_json(private) } else { Value::Null };
        let html = if doc { app::with(|a| pages::render(&name, &a.store.borrow(), private, tor, playing)) } else { None };
        unsafe {
            let Some(html) = html else {
                let e = NSError::errorWithDomain_code_userInfo(NSURLErrorDomain, -1100, None);
                return t.didFailWithError(&e);
            };
            let data = NSData::with_bytes(html.as_bytes());
            let r = NSURLResponse::initWithURL_MIMEType_expectedContentLength_textEncodingName(NSURLResponse::alloc(), &url, Some(ns_string!("text/html")), html.len() as isize, Some(ns_string!("utf-8")));
            t.didReceiveResponse(&r);
            t.didReceiveData(&data);
            t.didFinish();
        }
    }

    fn keep(&self, d: &WKDownload) { unsafe { d.setDelegate(Some(ProtocolObject::from_ref(self))) } super::keep_download(d) }

    fn panel(&self, f: &WKFrameInfo, m: &NSString, cancel: bool) -> Retained<NSAlert> {
        let host = unsafe { f.securityOrigin().host() }.to_string();
        let p = alert(self.mtm(), &format!("{} says", if host.is_empty() { "This page" } else { &host }), &m.to_string().chars().take(2000).collect::<String>());
        p.addButtonWithTitle(ns_string!("OK"));
        if cancel { p.addButtonWithTitle(ns_string!("Cancel")); }
        p
    }
}
