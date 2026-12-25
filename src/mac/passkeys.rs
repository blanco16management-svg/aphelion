//! Passkeys on the Mac. WebKit does all the work, but macOS only lets a browser near them that Apple has approved, and that you said yes to.
use super::s;
use crate::net;
use block2::RcBlock;
use objc2_app_kit::NSWorkspace;
use objc2_authentication_services::{ASAuthorizationWebBrowserPublicKeyCredentialManager as Manager, ASAuthorizationWebBrowserPublicKeyCredentialManagerAuthorizationState as State};
use objc2_foundation::*;
use std::cell::Cell;

/// build.sh writes this down when it had Apple's approval to put into the app. Without that approval macOS turns every passkey away.
fn approved() -> bool { NSBundle::mainBundle().objectForInfoDictionaryKey(ns_string!("AphelionPasskeys")).is_some() }
/// "soon": not approved yet. "ask": you haven't been asked. "on" and "off": what you said.
pub fn state() -> &'static str {
    if !approved() { return "soon" }
    match unsafe { Manager::new().authorizationStateForPlatformCredentials() } { State::Authorized => "on", State::Denied => "off", _ => "ask" }
}
/// macOS asks you, once. After a no it only changes in System Settings, so that opens instead.
pub fn ask(done: impl FnOnce() + 'static) {
    match state() {
        "ask" => {
            let done = Cell::new(Some(done));
            // The answer may come in on any thread.
            let hand = dispatch2::MainThreadBound::new(done, objc2::MainThreadMarker::new().expect("main thread"));
            let hand = std::sync::Arc::new(hand);
            let b = RcBlock::new(move |_: State| { let h = hand.clone(); dispatch2::DispatchQueue::main().exec_async(move || if let Some(f) = h.get(objc2::MainThreadMarker::new().expect("main thread")).take() { f() }) });
            unsafe { Manager::new().requestAuthorizationForPublicKeyCredentials(&b) }
        }
        "off" => if let Some(u) = NSURL::URLWithString(&s("x-apple.systempreferences:com.apple.preference.security")) { NSWorkspace::sharedWorkspace().openURL(&u); },
        _ => {}
    }
}
/// You came to a page where you sign in: the moment it makes sense to be asked. Once each time Aphelion runs, at most.
pub fn at(url: &str) {
    thread_local!(static ASKED: Cell<bool> = const { Cell::new(false) });
    if url.starts_with("http") && !ASKED.get() && net::may_sign_in(url, "") && approved() && !ASKED.replace(true) && state() == "ask" { ask(|| {}) }
}
