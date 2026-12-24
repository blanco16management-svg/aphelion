//! The widgets for the desktop are a program of their own, that can't see what Aphelion keeps. So Aphelion writes down the little
//! they need, in a folder the two of them share, and tells the system when there is something new. The program is in app/widgets.
use crate::profile::{self, Route};
use crate::{app, ui};
use objc2_foundation::{NSBundle, NSFileManager, NSString, ns_string};
use serde_json::{Value, json};
use std::cell::RefCell;

fn file() -> Option<std::path::PathBuf> {
    let group = NSBundle::mainBundle().objectForInfoDictionaryKey(ns_string!("AphelionGroup"))?.downcast::<NSString>().ok()?;
    let at = NSFileManager::defaultManager().containerURLForSecurityApplicationGroupIdentifier(&group)?.path()?;
    Some(std::path::PathBuf::from(at.to_string()).join("widgets.json"))
}

/// What the widgets may know. Only with a normal connection may they get the weather by themselves.
fn known() -> Value {
    app::with(|a| {
        let s = a.store.borrow();
        let c = ui::accent(&s.pref("accent"));
        let read = |k: &str| serde_json::from_str::<Value>(&s.pref(k)).unwrap_or(Value::Null);
        let kept: Value = s.get("weather").and_then(|w| serde_json::from_str(&w).ok()).unwrap_or(Value::Null);
        let place = read("weather_place");
        // Without a unit of your own it is the one people use there.
        let unit = Some(s.pref("weather_unit")).filter(|u| !u.is_empty()).unwrap_or_else(|| if matches!(place["land"].as_str(), Some("US" | "LR" | "BS" | "BZ" | "KY" | "PW" | "FM" | "MH")) { "F" } else { "C" }.into());
        json!({
            "place": place, "unit": unit, "h24": s.pref("clock") != "12", "week": super::week_starts(), "accent": [c.0, c.1, c.2], "dates": read("home_dates"),
            "forecast": crate::weather::last(&s), "got": kept["at"], "server": if profile::get(0).route == Route::Normal { crate::cloud::at("").trim_end_matches('/').to_string() } else { String::new() },
        })
    })
}

/// Call when something they show has changed.
pub fn tell() {
    thread_local!(static SAID: RefCell<String> = const { RefCell::new(String::new()) });
    let Some(f) = file() else { return };
    let new = known().to_string();
    if SAID.with(|s| *s.borrow() == new) || std::fs::read_to_string(&f).is_ok_and(|old| old == new) { return SAID.set(new) }
    if f.parent().is_some_and(|d| std::fs::create_dir_all(d).is_ok()) && std::fs::write(&f, &new).is_ok() { SAID.set(new); reload() }
}

fn reload() {
    let Some(dir) = NSBundle::mainBundle().privateFrameworksPath() else { return };
    let Ok(at) = std::ffi::CString::new(format!("{dir}/libAphelionReload.dylib")) else { return };
    unsafe extern "C" { fn dlopen(at: *const std::ffi::c_char, how: i32) -> *mut std::ffi::c_void; fn dlsym(lib: *mut std::ffi::c_void, name: *const std::ffi::c_char) -> *mut std::ffi::c_void; }
    unsafe {
        let lib = dlopen(at.as_ptr(), 1);
        if lib.is_null() { return }
        let f = dlsym(lib, c"aphelion_reload_widgets".as_ptr());
        if !f.is_null() { std::mem::transmute::<*mut std::ffi::c_void, extern "C" fn()>(f)() }
    }
}
