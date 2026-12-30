//! Hands WebKit its proxy, and switches off what could go around it.
use crate::socks::Door;
use crate::tor::{proxy, token};
use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_foundation::NSArray;
use objc2_web_kit::{WKPreferences, WKWebsiteDataStore};
use std::ffi::{CString, c_char};

#[link(name = "Network", kind = "framework")]
unsafe extern "C" {
    fn nw_endpoint_create_host(host: *const c_char, port: *const c_char) -> *mut AnyObject;
    fn nw_proxy_config_create_socksv5(endpoint: *mut AnyObject) -> *mut AnyObject;
    fn nw_proxy_config_set_username_and_password(config: *mut AnyObject, user: *const c_char, pass: *const c_char);
    fn nw_proxy_config_set_failover_allowed(config: *mut AnyObject, allowed: bool);
    fn nw_proxy_config_add_match_domain(config: *mut AnyObject, domain: *const c_char);
}

/// Sends everything in this private window's data store through Tor, and says under which name. Nothing means it must not be used.
pub fn route(data: &WKWebsiteDataStore) -> Option<String> {
    let (p, who) = (proxy()?, token());
    set(data, Some((p.port, &who, &p.secret)));
    Some(who)
}
/// Sends a data store, or a session of Aphelion's own, through a door.
/// A door that couldn't be opened leads to a port where nobody answers.
pub fn lead(to: &AnyObject, door: Option<&Door>) { set(to, Some(door.map_or((9, "", ""), |d| (d.port, &d.name, &d.secret)))) }
/// Back to the normal connection. WebKit forgets that it was told to use no proxy when its network part starts again,
/// and takes the last one. So the last one is for a name that doesn't exist.
pub fn free(to: &AnyObject) {
    set(to, None);
    clear(to);
}
pub fn clear(to: &AnyObject) { let _: () = unsafe { msg_send![to, setProxyConfigurations: &*NSArray::<AnyObject>::new()] }; }
fn set(to: &AnyObject, proxy: Option<(u16, &str, &str)>) {
    let text = |s: &str| CString::new(s).unwrap();
    let (port, user, pass) = proxy.unwrap_or((9, "", ""));
    let (host, port, user, pass, none) = (text("127.0.0.1"), text(&port.to_string()), text(user), text(pass), text("aphelion.invalid"));
    // SAFETY: Network.framework objects are Objective-C objects returned with one reference; it only gives none when
    // out of memory. proxyConfigurations exists since macOS 14, the oldest version Aphelion runs on.
    unsafe {
        let end = Retained::from_raw(nw_endpoint_create_host(host.as_ptr(), port.as_ptr())).expect("endpoint");
        let conf = Retained::from_raw(nw_proxy_config_create_socksv5(Retained::as_ptr(&end).cast_mut())).expect("proxy");
        let raw = Retained::as_ptr(&conf).cast_mut();
        nw_proxy_config_set_username_and_password(raw, user.as_ptr(), pass.as_ptr());
        nw_proxy_config_set_failover_allowed(raw, false);
        if proxy.is_none() { nw_proxy_config_add_match_domain(raw, none.as_ptr()) }
        let _: () = msg_send![to, setProxyConfigurations: &*NSArray::from_retained_slice(&[conf])];
    }
}

/// Switches off engine features that could go around the proxy, also inside workers where scripts
/// can't reach. Returns how many were found.
pub fn harden(p: &WKPreferences) -> usize {
    // Checks addresses with Apple's service, straight from this Mac.
    unsafe { p.setFraudulentWebsiteWarningEnabled(false) };
    // First what could leave another way. A passkey on a phone and Apple Pay both talk to someone else. Then what only tells this Mac from another.
    off(p, &["PeerConnectionEnabled", "WebRTCEnabled", "WebTransportEnabled", "DNSPrefetchingEnabled", "LinkPrefetchEnabled", "LinkPreconnect", "LinkPreconnectEnabled", "MediaDevicesEnabled", "WebAuthenticationEnabled", "ApplePayEnabled",
        "WebGPUEnabled", "GamepadsEnabled", "SpeechSynthesisAPIEnabled", "SpeechRecognitionEnabled", "MediaCapabilitiesEnabled", "DeviceOrientationEventEnabled", "WebXREnabled", "BeaconAPIEnabled"])
}
/// Only the fonts every Mac has. The ones you put in are often enough to know you by.
pub fn plain_fonts(p: &WKPreferences) {
    use objc2::{runtime::NSObjectProtocol, sel};
    // SAFETY: a private WebKit call with one yes or no, checked before use.
    if p.respondsToSelector(sel!(_setShouldAllowUserInstalledFonts:)) { let _: () = unsafe { msg_send![p, _setShouldAllowUserInstalledFonts: false] }; }
}
/// Drawing with the graphics chip says much about it. Aphelion's own pages keep it.
pub fn graphics(p: &WKPreferences, on: bool) {
    use objc2::{runtime::NSObjectProtocol, sel};
    // SAFETY: as above.
    if p.respondsToSelector(sel!(_setWebGLEnabled:)) { let _: () = unsafe { msg_send![p, _setWebGLEnabled: on] }; }
}
/// The engine for everything that goes through Tor: it is in Greenwich and speaks American English, like everyone's.
/// None where this WebKit can't be told, and then cloak.js does what it can.
#[allow(deprecated)]
pub fn pool(mtm: objc2::MainThreadMarker) -> Option<Retained<objc2_web_kit::WKProcessPool>> {
    use objc2::{ClassType, MainThreadOnly, runtime::{AnyClass, NSObjectProtocol}, sel};
    use objc2_web_kit::WKProcessPool;
    type Ref = *const AnyObject;
    unsafe extern "C" {
        fn dlsym(from: *mut std::ffi::c_void, name: *const c_char) -> *mut std::ffi::c_void;
    }
    let find = |n: &std::ffi::CStr| Some(unsafe { dlsym(-2isize as *mut _, n.as_ptr()) }).filter(|p| !p.is_null());
    // SAFETY: private calls, each looked up before use. The functions are WebKit's own way to set the languages, with the same object behind it.
    unsafe {
        let conf: Retained<objc2::runtime::NSObject> = msg_send![AnyClass::get(c"_WKProcessPoolConfiguration")?, new];
        if !conf.respondsToSelector(sel!(setTimeZoneOverride:)) || WKProcessPool::class().instance_method(sel!(_initWithConfiguration:)).is_none() { return None }
        let _: () = msg_send![&conf, setTimeZoneOverride: &*super::s("UTC")];
        if let (Some(word), Some(list), Some(set), Some(drop)) = (find(c"WKStringCreateWithUTF8CString"), find(c"WKArrayCreate"), find(c"WKContextConfigurationSetOverrideLanguages"), find(c"WKRelease")) {
            let word: unsafe extern "C" fn(*const c_char) -> Ref = std::mem::transmute(word);
            let list: unsafe extern "C" fn(*const Ref, usize) -> Ref = std::mem::transmute(list);
            let set: unsafe extern "C" fn(Ref, Ref) = std::mem::transmute(set);
            let drop: unsafe extern "C" fn(Ref) = std::mem::transmute(drop);
            let words = [word(c"en-US".as_ptr()), word(c"en".as_ptr())];
            let all = list(words.as_ptr(), words.len());
            set(Retained::as_ptr(&conf).cast(), all);
            for w in words.into_iter().chain([all]) { drop(w) }
        }
        msg_send![WKProcessPool::alloc(mtm), _initWithConfiguration: &*conf]
    }
}
/// With encrypted lookups only what would ask the system for an address has to go.
pub fn no_lookups(p: &WKPreferences) -> usize { off(p, &["WebTransportEnabled", "DNSPrefetchingEnabled"]) }
fn off(p: &WKPreferences, names: &[&str]) -> usize {
    use objc2::{ClassType, runtime::NSObjectProtocol, sel};
    let mut n = 0;
    // SAFETY: private WebKit calls, each checked before use.
    unsafe {
        let responds: bool = msg_send![WKPreferences::class(), respondsToSelector: sel!(_features)];
        if !responds || !p.respondsToSelector(sel!(_setEnabled:forFeature:)) {
            return 0;
        }
        let all: Retained<NSArray<AnyObject>> = msg_send![WKPreferences::class(), _features];
        for f in all.iter() {
            let key: Retained<objc2_foundation::NSString> = msg_send![&f, key];
            if names.contains(&key.to_string().as_str()) {
                let _: () = msg_send![p, _setEnabled: false, forFeature: &*f];
                n += 1;
            }
        }
    }
    n
}

