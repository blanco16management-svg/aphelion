//! Extensions from the Chrome Web Store: WebKitGTK can't run them, so on Linux there are none.
use crate::ext::{Ext, What};
use crate::win::{Tab, Win};
use std::rc::Rc;

pub const SCHEME: &str = "webkit-extension";
pub const NEEDS: &str = "Aphelion for Linux can’t run extensions yet.";
pub const PRIVATE: bool = false;
pub fn works() -> bool { false }
pub fn opens(_: &Ext) -> bool { false }
pub fn when_there(f: impl FnOnce() + 'static) { f() }
pub fn sync() {}
pub fn changed(_: &Tab, _: What) {}
pub fn badge(_: &Win, _: &str) -> String { String::new() }
pub fn privately(_: &Ext) {}
pub fn load(_: &Ext, done: impl FnOnce(Result<(), String>) + 'static) { done(Err(NEEDS.into())) }
pub fn unload(_: &str) {}
pub fn erase(_: &Ext) {}
pub fn press(_: &Rc<Win>, _: &Ext) {}
#[cfg(feature = "drive")]
pub fn shown() -> Option<(bool, f64, f64)> { None }
