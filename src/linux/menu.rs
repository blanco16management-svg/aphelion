//! Menus, questions and choosing files on Linux.
use crate::app::Item;
use crate::keys::{self, Keys};
use gtk4::prelude::*;
use gtk4::{gdk, gio, glib};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

// ── menus ──

#[cfg(feature = "drive")]
thread_local!(static LAST: RefCell<Option<(Vec<Item>, Rc<dyn Fn(&str)>, glib::WeakRef<gtk4::PopoverMenu>)>> = const { RefCell::new(None) });

/// Opens a menu at a point of `on`. `right`: its top right corner lies there, and otherwise the left one. `up`: it stands on that point.
pub fn open(on: &impl IsA<gtk4::Widget>, items: &[Item], at: (f64, f64), right: bool, up: bool, chose: impl Fn(&str) + 'static) -> gtk4::PopoverMenu {
    let chose: Rc<dyn Fn(&str)> = Rc::new(chose);
    let acts = gio::SimpleActionGroup::new();
    let m = build(items, &acts, &chose);
    let p = gtk4::PopoverMenu::from_model_full(&m, gtk4::PopoverMenuFlags::NESTED);
    p.insert_action_group("m", Some(&acts));
    p.set_has_arrow(false);
    p.add_css_class("aphelion-menu");
    p.set_position(if up { gtk4::PositionType::Top } else { gtk4::PositionType::Bottom });
    p.set_halign(if right { gtk4::Align::End } else { gtk4::Align::Start });
    p.set_pointing_to(Some(&gdk::Rectangle::new(at.0 as i32, at.1 as i32, 1, 1)));
    p.set_parent(on);
    // What was chosen is done after this, and the menu has to be there until then.
    p.connect_closed(|p| { let p = p.clone(); super::later(0.3, move || if p.parent().is_some() { p.unparent() }) });
    #[cfg(feature = "drive")]
    LAST.set(Some((items.to_vec(), chose, p.downgrade())));
    p.popup();
    p
}
/// One group of lines for every part between two dividers.
fn build(items: &[Item], acts: &gio::SimpleActionGroup, chose: &Rc<dyn Fn(&str)>) -> gio::Menu {
    let (all, mut part) = (gio::Menu::new(), gio::Menu::new());
    for i in items {
        match i {
            Item::Line => { if part.n_items() > 0 { all.append_section(None, &part) } part = gio::Menu::new() }
            Item::Sub(t, sub) => part.append_submenu(Some(&plain(t)), &build(sub, acts, chose)),
            Item::Act { title, cmd, on, check } => {
                let name = format!("a{}", acts.list_actions().len());
                let a = if *check { gio::SimpleAction::new_stateful(&name, None, &true.to_variant()) } else { gio::SimpleAction::new(&name, None) };
                a.set_enabled(*on);
                let (f, cmd2) = (chose.clone(), cmd.clone());
                // After the menu has closed: what it does may open a question or another window.
                a.connect_activate(move |_, _| { let (f, c) = (f.clone(), cmd2.clone()); super::later(0.0, move || f(&c)) });
                acts.add_action(&a);
                let line = gio::MenuItem::new(Some(&plain(title)), Some(&format!("m.{name}")));
                // The same shortcut as in Settings.
                if let Some(k) = cmd.strip_prefix("run:").and_then(|t| t.parse::<i32>().ok()).and_then(keys::now) { line.set_attribute_value("accel", Some(&accel(&k).to_variant())) }
                part.append_item(&line);
            }
        }
    }
    if part.n_items() > 0 { all.append_section(None, &part) }
    all
}
/// GTK takes a line under a letter for a key, and leaves the underscore out.
pub fn plain(t: &str) -> String { t.replace('_', "__") }
fn accel(k: &Keys) -> String {
    let held: String = [(keys::MAIN, "<Control>"), (keys::ALT, "<Alt>"), (keys::SHIFT, "<Shift>")].iter().filter(|h| k.how() & h.0 != 0).map(|h| h.1).collect();
    let key = match k.key() {
        "tab" => "Tab", "back" => "BackSpace", "del" => "Delete", "space" => "space", "enter" => "Return", "left" => "Left", "right" => "Right", "up" => "Up", "down" => "Down", "home" => "Home", "end" => "End", "pageup" => "Page_Up", "pagedown" => "Page_Down",
        k if k.len() > 1 => return format!("{held}{}", k.to_uppercase()),
        k => return format!("{held}{}", k.chars().next().and_then(|c| unsafe { <gdk::Key as glib::translate::FromGlib<u32>>::from_glib(gdk::unicode_to_keyval(c as u32)) }.name()).unwrap_or_default()),
    };
    format!("{held}{key}")
}
/// The lines of the menu that opened last, for tests.
#[cfg(feature = "drive")]
pub fn told() -> String {
    fn lines(l: &[Item]) -> Vec<String> { l.iter().map(|i| match i { Item::Line => "-".into(), Item::Sub(t, s) => format!("{t} [{}]", lines(s).join(", ")), Item::Act { title, on, check, .. } => format!("{}{title}{}", if *check { "✓ " } else { "" }, if *on { "" } else { " (off)" }) }).collect() }
    LAST.with_borrow(|l| l.as_ref().map(|l| lines(&l.0).join(" | ")).unwrap_or_default())
}
#[cfg(feature = "drive")]
pub fn choose(title: &str) {
    fn find(l: &[Item], t: &str) -> Option<String> { l.iter().find_map(|i| match i { Item::Act { title, cmd, on: true, .. } if title == t => Some(cmd.clone()), Item::Sub(_, s) => find(s, t), _ => None }) }
    let Some((items, f, p)) = LAST.take() else { return println!("no menu is open") };
    if let Some(p) = p.upgrade() { p.popdown() }
    if title.is_empty() { return }
    match find(&items, title) { Some(c) => f(&c), None => println!("no {title} in the menu") }
}

// ── questions ──

/// What was asked, and what presses its buttons.
type Open = (String, String, Vec<(String, gtk4::Button)>);
thread_local!(static OPEN: RefCell<Vec<Open>> = const { RefCell::new(vec![]) });
/// One of them is on the screen.
pub fn asks() -> bool { OPEN.with_borrow(|o| !o.is_empty()) }
/// For tests: what is asked right now. `press`: the button with this name.
#[cfg(feature = "drive")]
pub fn panel(press: &str) {
    let Some((title, text, all)) = OPEN.with_borrow(|o| o.last().cloned()) else { return println!("panel: none") };
    println!("panel: {title} | {text} | {}", all.iter().map(|b| &*b.0).collect::<Vec<_>>().join(", "));
    if let Some(b) = all.iter().find(|b| b.0 == press) { b.1.emit_clicked() }
}
/// Something to write in a question. `secret`: nobody sees the letters.
pub struct Field<'a> { pub hint: &'a str, pub value: &'a str, pub secret: bool }
/// A question in a window of its own. It waits for the answer: the number of the button, or None when it was closed, and what was written.
/// The first button is the one that Return presses. `check`: a box to tick, and whether it was.
pub fn dialog(on: Option<&gtk4::Window>, title: &str, text: &str, fields: &[Field], buttons: &[&str], check: Option<&str>) -> (Option<usize>, Vec<String>, bool) {
    let w = gtk4::Window::builder().modal(true).resizable(false).title(title).build();
    w.add_css_class("aphelion-ask");
    if let Some(on) = on { w.set_transient_for(Some(on)) }
    let none = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    none.set_visible(false);
    w.set_titlebar(Some(&none));
    let all = gtk4::Box::new(gtk4::Orientation::Vertical, 10);
    for f in [gtk4::prelude::WidgetExt::set_margin_top, WidgetExt::set_margin_bottom, WidgetExt::set_margin_start, WidgetExt::set_margin_end] { f(&all, 22) }
    let words = |t: &str, class: &str| {
        // A page may say very much, or one word without an end.
        let short: String = t.chars().take(1600).collect();
        let l = gtk4::Label::builder().label(short).wrap(true).wrap_mode(gtk4::pango::WrapMode::WordChar).max_width_chars(52).xalign(0.0).lines(18).ellipsize(gtk4::pango::EllipsizeMode::End).build();
        l.set_size_request(340, -1);
        l.add_css_class(class);
        all.append(&l);
    };
    if !title.is_empty() { words(title, "title") }
    if !text.is_empty() { words(text, "text") }
    let written: Vec<gtk4::Entry> = fields.iter().map(|f| {
        let e = gtk4::Entry::builder().placeholder_text(f.hint).text(f.value).activates_default(true).build();
        if f.secret { e.set_visibility(false); e.set_input_purpose(gtk4::InputPurpose::Password) }
        all.append(&e);
        e
    }).collect();
    let tick = check.map(|c| { let b = gtk4::CheckButton::with_label(c); all.append(&b); b });
    let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    row.set_halign(gtk4::Align::End);
    row.set_margin_top(6);
    let (wait, answer) = (glib::MainLoop::new(None, false), Rc::new(Cell::new(None)));
    let made: Vec<gtk4::Button> = buttons.iter().enumerate().map(|(i, t)| {
        let b = gtk4::Button::with_label(t);
        let (wait, answer) = (wait.clone(), answer.clone());
        b.connect_clicked(move |_| { answer.set(Some(i)); wait.quit() });
        b
    }).collect();
    // The one that Return presses stands at the right.
    for b in made.iter().rev() { row.append(b) }
    if let Some(b) = made.first() { b.add_css_class("first"); w.set_default_widget(Some(b)) }
    all.append(&row);
    w.set_child(Some(&all));
    let c = gtk4::EventControllerKey::new();
    let quit = wait.clone();
    c.connect_key_pressed(move |_, k, _, _| if k == gdk::Key::Escape { quit.quit(); glib::Propagation::Stop } else { glib::Propagation::Proceed });
    w.add_controller(c);
    let quit = wait.clone();
    w.connect_close_request(move |_| { quit.quit(); glib::Propagation::Stop });
    let quit = wait.clone();
    // The window it belongs to is gone, and so is the question.
    let gone = on.map(|o| (o.clone(), o.connect_destroy(move |_| quit.quit())));
    OPEN.with_borrow_mut(|o| o.push((title.into(), text.into(), buttons.iter().map(|b| b.to_string()).zip(made.iter().cloned()).collect())));
    w.present();
    match written.first() { Some(e) => { e.grab_focus(); } None => if let Some(b) = made.first() { b.grab_focus(); } }
    wait.run();
    OPEN.with_borrow_mut(|o| o.pop());
    if let Some((o, id)) = gone { o.disconnect(id) }
    let got = (answer.get(), written.iter().map(|e| e.text().to_string()).collect(), tick.is_some_and(|t| t.is_active()));
    w.destroy();
    got
}
pub fn ask(on: Option<&gtk4::Window>, title: &str, text: &str, yes: &str) -> bool { ask_two(on, title, text, yes, "Cancel") }
pub fn ask_two(on: Option<&gtk4::Window>, title: &str, text: &str, yes: &str, no: &str) -> bool { dialog(on, title, text, &[], &[yes, no], None).0 == Some(0) }
pub fn tell(on: Option<&gtk4::Window>, title: &str, text: &str) { dialog(on, title, text, &[], &["OK"], None); }

// ── files ──

thread_local!(static CHOOSING: Cell<bool> = const { Cell::new(false) });
/// Something of Aphelion's is open that isn't one of its windows.
pub fn busy() -> bool { asks() || CHOOSING.get() }
/// Waits until the system's own window has an answer.
fn chosen<T: 'static>(ask: impl FnOnce(Box<dyn FnOnce(Option<T>)>)) -> Option<T> {
    let (wait, got) = (glib::MainLoop::new(None, false), Rc::new(Cell::new(None)));
    let (quit, to) = (wait.clone(), got.clone());
    ask(Box::new(move |f| { to.set(f); quit.quit() }));
    CHOOSING.set(true);
    wait.run();
    // Back in the window it belongs to, a moment later.
    super::later(0.5, || CHOOSING.set(false));
    got.take()
}
fn path(f: gio::File) -> Option<String> { f.path().map(|p| p.to_string_lossy().into_owned()) }
pub fn pick_file(on: &gtk4::Window, kinds: &[&str]) -> Option<String> {
    let d = gtk4::FileDialog::new();
    if !kinds.is_empty() {
        let f = gtk4::FileFilter::new();
        for k in kinds { f.add_suffix(k) }
        let all = gio::ListStore::new::<gtk4::FileFilter>();
        all.append(&f);
        d.set_filters(Some(&all));
    }
    chosen(|then| d.open(Some(on), gio::Cancellable::NONE, move |r| then(r.ok()))).and_then(path)
}
pub fn pick_folder(on: &gtk4::Window) -> Option<String> { let d = gtk4::FileDialog::new(); chosen(|then| d.select_folder(Some(on), gio::Cancellable::NONE, move |r| then(r.ok()))).and_then(path) }
/// Where a file goes, and under which name.
pub fn pick_place(on: Option<&gtk4::Window>, folder: &std::path::Path, name: &str) -> Option<String> {
    let d = gtk4::FileDialog::builder().initial_folder(&gio::File::for_path(folder)).initial_name(name).build();
    chosen(|then| d.save(on, gio::Cancellable::NONE, move |r| then(r.ok()))).and_then(path)
}
