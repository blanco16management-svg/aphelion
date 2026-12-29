//! "Use Tor" on iPhone: the same Tor client as on Mac and Windows, offered to the private tabs as a
//! local SOCKS5 proxy. If Tor isn't connected the page waits or fails. It never falls back to the
//! normal connection.
#[path = "../../../src/socks.rs"]
mod socks;
mod tor;

use std::ffi::{CStr, c_char, c_void};

#[repr(C)]
pub struct TorDoor { port: u16, name: [c_char; 33], secret: [c_char; 33], handle: *mut c_void }

fn word(s: &str) -> [c_char; 33] {
    let mut b = [0; 33];
    for (to, from) in b.iter_mut().take(32).zip(s.bytes()) { *to = from as c_char }
    b
}

/// # Safety
/// `keep` and `cache` are text that ends with a zero, and `out` can be written to.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tor_open(keep: *const c_char, cache: *const c_char, out: *mut TorDoor) -> bool {
    let (Ok(keep), Ok(cache)) = (unsafe { CStr::from_ptr(keep) }.to_str(), unsafe { CStr::from_ptr(cache) }.to_str()) else { return false };
    let Some(d) = tor::door(keep.into(), cache.into()) else { return false };
    let (port, name, secret) = (d.port, word(&d.name), word(&d.secret));
    unsafe { out.write(TorDoor { port, name, secret, handle: Box::into_raw(Box::new(d)).cast() }) };
    true
}
/// # Safety
/// `handle` comes from `tor_open` and is only given back once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tor_close(handle: *mut c_void) { if !handle.is_null() { drop(unsafe { Box::from_raw(handle.cast::<socks::Door>()) }) } }
#[unsafe(no_mangle)]
pub extern "C" fn tor_state() -> u8 { tor::state() }
#[unsafe(no_mangle)]
pub extern "C" fn tor_again() { tor::again() }
#[unsafe(no_mangle)]
pub extern "C" fn tor_rest(rest: bool) { tor::rest(rest) }
