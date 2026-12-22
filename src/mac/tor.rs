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

/// Sends everything in this private window's data store through Tor. False means it must not be used.
pub fn route(data: &WKWebsiteDataStore) -> bool {
    let Some(p) = proxy() else { return false };
    set(data, Some((p.port, &token(), &p.secret)));
    true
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
    off(p, &["PeerConnectionEnabled", "WebRTCEnabled", "WebTransportEnabled", "DNSPrefetchingEnabled", "LinkPrefetchEnabled", "MediaDevicesEnabled"])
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

