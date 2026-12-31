//! Test builds only: what `drive` needs from Linux. The mouse and the keys go through the real ones of the screen the test runs on.
use super::later;
use crate::win::Win;
use gtk4::prelude::*;
use gtk4::gdk;
use std::process::Command;
use std::rc::Rc;

pub fn quit() { super::quit() }
fn place(w: &Win) -> Option<String> { w.shell.window.surface().and_downcast::<gdk4_x11::X11Surface>().map(|s| s.xid().to_string()) }
pub fn id(w: &Win) -> String { format!("{} key {}", place(w).unwrap_or("-".into()), w.shell.window.is_active()) }
pub fn size(w: &Win, x: f64, y: f64) { w.shell.window.set_default_size(x as i32, y as i32) }
pub fn write(w: &Win, t: &str) { w.shell.write_for_test(t, false); w.typed() }
pub fn write_find(w: &Win, t: &str) { w.shell.write_for_test(t, true) }
/// One letter after the other, as the keyboard does it. "<" takes one away.
pub fn letters(w: &Win, t: &str) {
    let e = w.shell.field_for_test();
    for c in t.chars() {
        let picked = e.selection_bounds().is_some();
        let mut at = e.position();
        if picked { e.delete_selection(); at = e.position() }
        if c == '<' { if !picked && at > 0 { e.delete_text(at - 1, at) } } else { e.insert_text(&c.to_string(), &mut at); e.set_position(at) }
    }
}
/// What the address says, with what is selected in brackets.
pub fn field(w: &Win) -> String {
    let e = w.shell.field_for_test();
    let t: Vec<char> = e.text().chars().collect();
    let (a, b) = e.selection_bounds().unwrap_or((e.position(), e.position()));
    let of = |a: i32, b: i32| t[(a as usize).min(t.len())..(b as usize).min(t.len())].iter().collect::<String>();
    format!("{}[{}]{}", of(0, a), of(a, b), of(b, t.len() as i32))
}
/// Whether the address in the field is there from its first letter on.
pub fn begins(w: &Win) -> bool { w.shell.begins() }
pub fn hardened() -> String { super::web::hardened().to_string() }
pub fn rules() -> usize { super::rules::count() }

fn picture(w: &Win) -> Option<gdk::Texture> {
    let b = w.shell.root_for_test();
    let s = gtk4::Snapshot::new();
    gtk4::WidgetPaintable::new(Some(b)).snapshot(&s, b.width() as f64, b.height() as f64);
    b.native()?.renderer()?.render_texture(s.to_node()?, None).into()
}
pub fn film(w: &Rc<Win>, name: String, left: u32, n: u32) {
    if left == 0 { return println!("film {name} {n}") }
    if let Some(p) = picture(w) { let _ = p.save_to_png(format!("{name}-{n:03}.png")); }
    let w = w.clone();
    super::frame(1.0 / 60.0, move || film(&w, name, left - 1, n + 1));
}
/// The whole screen, with every menu and question on it. Where that can't be had, the window as it draws itself.
pub fn shot(w: &Rc<Win>, path: String) {
    let real = place(w).is_some() && Command::new("import").args(["-window", "root", &path]).status().is_ok_and(|s| s.success());
    let done = real || picture(w).is_some_and(|p| p.save_to_png(&path).is_ok());
    println!("shot {path} {}", if real { "screen" } else if done { "window" } else { "FAILED" });
}
/// The mouse and the keyboard of the screen, one thing after the other. Aphelion goes on meanwhile.
fn hand(all: Vec<String>) { std::thread::spawn(move || match Command::new("xdotool").args(&all).status() { Ok(s) if s.success() => {} r => println!("WRONG: xdotool {all:?}: {r:?}") }); }
fn go(w: &Win, p: (f64, f64)) -> Vec<String> {
    let (dx, dy) = w.shell.window.surface_transform();
    let k = w.shell.window.scale_factor() as f64;
    vec!["mousemove".into(), "--window".into(), place(w).unwrap_or_default(), (((p.0 + dx) * k) as i32).to_string(), (((p.1 + dy) * k) as i32).to_string()]
}
fn words(t: &str) -> impl Iterator<Item = String> { t.split(' ').map(String::from).collect::<Vec<_>>().into_iter() }
pub fn mouse(w: &Rc<Win>, at: &[(f64, f64)]) {
    let mut all = go(w, at[0]);
    all.extend(words("sleep 0.03 mousedown 1"));
    for p in &at[1..] { all.extend(words("sleep 0.03")); all.extend(go(w, *p)) }
    all.extend(words("sleep 0.05 mouseup 1"));
    hand(all)
}
pub fn right(w: &Rc<Win>, x: f64, y: f64) { let mut all = go(w, (x, y)); all.extend(words("sleep 0.05 click 3")); hand(all) }
pub fn tap(w: &Rc<Win>, x: f64, y: f64) { mouse(w, &[(x, y)]) }
/// A click with Shift held down.
pub fn shift_tap(w: &Rc<Win>, x: f64, y: f64) {
    let mut all = vec!["keydown".to_string(), "shift".into()];
    all.extend(go(w, (x, y)));
    all.extend(words("sleep 0.05 click 1 sleep 0.1 keyup shift"));
    hand(all)
}
/// Takes the Mac's key numbers for Esc and Return.
pub fn key(_w: &Win, code: u16, chars: &str) {
    match code { 53 => hand(words("key Escape").collect()), 36 => hand(words("key Return").collect()), 125 => hand(words("key Down").collect()), _ => hand(vec!["type".into(), "--delay".into(), "20".into(), chars.into()]) }
}
/// "ctrl+shift+i"
pub fn press(keys: &str) {
    // again+ctrl+m: held down until it comes a second time.
    let (again, keys) = keys.strip_prefix("again+").map_or((false, keys), |k| (true, k));
    let k: Vec<String> = keys.split('+').map(|k| match k {
        "tab" => "Tab", "left" => "Left", "right" => "Right", "up" => "Up", "down" => "Down", "esc" => "Escape", "enter" => "Return", "back" => "BackSpace", "del" => "Delete", "home" => "Home", "end" => "End", "sign" => "odiaeresis", "dead" => "dead_acute",
        "," => "comma", "." => "period", "-" => "minus", "plus" => "plus", "[" => "bracketleft", "]" => "bracketright", "/" => "slash", "`" => "grave",
        k if k.len() > 1 && k.starts_with('f') => return k.to_uppercase(),
        k => k,
    }.to_string()).collect();
    let k = k.join("+");
    if again { hand(words(&format!("keydown {k} sleep 0.05 keydown {k} sleep 0.05 keyup {k}")).collect()) } else { hand(words(&format!("key {k}")).collect()) }
}
pub fn menus() { println!("open {}", super::menu::told()) }
pub fn menu(title: &str) { super::menu::choose(title) }
pub fn panel(press: &str) { super::menu::panel(press) }
/// What the desktop says when someone locks the computer.
pub fn dark() { super::SCREEN_LOCKED.set(true); crate::app::away(); later(1.0, || super::SCREEN_LOCKED.set(false)) }
/// Windows are really in front in these tests.
pub fn front(_w: &Win, _on: bool) {}
/// Draws the window right away.
pub fn now(w: &Win) { picture(w); }
