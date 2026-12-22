//! Hands WebKit the Tor proxy, and switches off what could go around it.
use crate::tor::{proxy, token};
use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_foundation::NSArray;
use objc2_web_kit::WKWebsiteDataStore;
use std::ffi::{CString, c_char};

#[link(name = "Network", kind = "framework")]
unsafe extern "C" {
    fn nw_endpoint_create_host(host: *const c_char, port: *const c_char) -> *mut AnyObject;
    fn nw_proxy_config_create_socksv5(endpoint: *mut AnyObject) -> *mut AnyObject;
    fn nw_proxy_config_set_username_and_password(config: *mut AnyObject, user: *const c_char, pass: *const c_char);
    fn nw_proxy_config_set_failover_allowed(config: *mut AnyObject, allowed: bool);
}

/// Sends everything in this data store through Tor. False means it must not be used.
pub fn route(data: &WKWebsiteDataStore) -> bool {
    let Some(p) = proxy() else { return false };
    let text = |s: String| CString::new(s).unwrap();
    let (host, port, user, pass) = (text("127.0.0.1".into()), text(p.port.to_string()), text(token()), text(p.secret.clone()));
    // SAFETY: Network.framework objects are Objective-C objects returned with one reference;
    // proxyConfigurations exists since macOS 14, the oldest version Hush runs on.
    unsafe {
        let Some(end) = Retained::from_raw(nw_endpoint_create_host(host.as_ptr(), port.as_ptr())) else { return false };
        let Some(conf) = Retained::from_raw(nw_proxy_config_create_socksv5(Retained::as_ptr(&end).cast_mut())) else { return false };
        let raw = Retained::as_ptr(&conf).cast_mut();
        nw_proxy_config_set_username_and_password(raw, user.as_ptr(), pass.as_ptr());
        nw_proxy_config_set_failover_allowed(raw, false);
        let list = NSArray::from_retained_slice(&[conf]);
        let _: () = msg_send![data, setProxyConfigurations: &*list];
        true
    }
}

/// Switches off engine features that could go around the proxy, also inside workers where scripts
/// can't reach. Returns how many were found.
pub fn harden(p: &objc2_web_kit::WKPreferences) -> usize {
    use objc2::{ClassType, runtime::NSObjectProtocol, sel};
    let mut n = 0;
    // SAFETY: private WebKit calls, each checked before use.
    unsafe {
        let responds: bool = msg_send![objc2_web_kit::WKPreferences::class(), respondsToSelector: sel!(_features)];
        if !responds || !p.respondsToSelector(sel!(_setEnabled:forFeature:)) {
            return 0;
        }
        let all: Retained<NSArray<AnyObject>> = msg_send![objc2_web_kit::WKPreferences::class(), _features];
        for f in all.iter() {
            let key: Retained<objc2_foundation::NSString> = msg_send![&f, key];
            if ["PeerConnectionEnabled", "WebRTCEnabled", "WebTransportEnabled", "DNSPrefetchingEnabled", "LinkPrefetchEnabled", "MediaDevicesEnabled"].contains(&key.to_string().as_str()) {
                let _: () = msg_send![p, _setEnabled: false, forFeature: &*f];
                n += 1;
            }
        }
    }
    n
}

