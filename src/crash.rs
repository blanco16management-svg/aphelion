//! When Aphelion closes by itself. What it was doing is written down on this computer: the version, Mac or Windows, and the place in
//! the code. The next start brings the tabs back and asks whether to send that. Nothing is sent unless you say so, and no address,
//! no title and nothing you typed is ever in it.
//!
//! A place like "arm64 SIGSEGV +1a2b3c" is an offset in the program. The same version built again with
//! `--config profile.release.strip=false` has its functions at the same places, and `atos` or `llvm-symbolizer` names them.
use crate::{app, pages, plat};
use serde_json::json;
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

/// There for as long as Aphelion runs. In it: how many starts in a row ended badly within the first minute.
const RUNS: &str = "running";
/// What the last moment left behind.
const LEFT: &str = "stopped";
/// From here on it would only happen again: the tabs come back asleep.
const TOO_OFTEN: u32 = 2;

static AT: OnceLock<PathBuf> = OnceLock::new();
thread_local! {
    static BAD: Cell<bool> = const { Cell::new(false) };
    static TIMES: Cell<u32> = const { Cell::new(0) };
    static STORY: RefCell<Option<Story>> = const { RefCell::new(None) };
}
#[derive(Clone, PartialEq, Debug)]
struct Story { version: String, place: String }

/// Aphelion begins. True when it didn't get to end the last time.
pub fn begin(dir: &Path) -> bool {
    let (bad, times, story) = look(dir);
    let _ = std::fs::write(dir.join(RUNS), times.to_string());
    let _ = AT.set(dir.into());
    BAD.set(bad);
    TIMES.set(times);
    STORY.set(story);
    listen(dir.join(LEFT));
    bad
}
/// Reads what is there and clears it away, so nobody is asked twice.
fn look(dir: &Path) -> (bool, u32, Option<Story>) {
    let was = std::fs::read_to_string(dir.join(RUNS)).ok();
    let left = std::fs::read_to_string(dir.join(LEFT)).ok();
    let _ = std::fs::remove_file(dir.join(LEFT));
    let times = was.as_ref().map_or(0, |t| t.trim().parse::<u32>().unwrap_or(0).saturating_add(1));
    (was.is_some(), times, was.and(left).and_then(|l| read(&l)))
}
fn read(l: &str) -> Option<Story> {
    let (version, place) = l.trim_end().split_once('\n')?;
    let fits = |t: &str, n: usize| !t.is_empty() && t.len() <= n && t.bytes().all(|b| (32..127).contains(&b));
    (fits(version, 24) && fits(place, 240)).then(|| Story { version: version.into(), place: place.into() })
}
/// It ends the way it should: you closed it, or the computer goes off.
pub fn ended() { if let Some(d) = AT.get() { let _ = std::fs::remove_file(d.join(RUNS)); } }
/// Your tabs come back, whatever the setting says.
pub fn bad() -> bool { BAD.get() }
/// It keeps happening right after the start, so nothing loads by itself this time.
pub fn careful() -> bool { TIMES.get() >= TOO_OFTEN }
/// Once the windows are there.
pub fn started() {
    // A minute without trouble: whatever happens now has nothing to do with the start.
    plat::later(60.0, || if let Some(d) = AT.get().filter(|d| d.join(RUNS).exists()) { let _ = std::fs::write(d.join(RUNS), "0"); });
    plat::later(1.2, say);
}
fn say() {
    let (story, careful) = (STORY.take(), careful());
    if story.is_none() && !careful { return }
    let Some(w) = app::windows().into_iter().find(|w| !w.private) else { return };
    let (title, sub) = if careful { ("Aphelion keeps closing by itself", "Your tabs are asleep this time. Click one to open it.") } else { ("Aphelion closed by itself", "Your tabs are back.") };
    let more = " A report helps to fix it. It says the version, the system, and the place in the code, but nothing about you or your websites.";
    let acts: Vec<(&'static str, crate::win::Act)> = match story {
        Some(s) => vec![("Send report", Box::new(move |_| send(s))), ("Don’t send", Box::new(|_| {}))],
        None => vec![("OK", Box::new(|_| {}))],
    };
    let sub = if acts.len() > 1 { format!("{sub}{more}") } else { sub.into() };
    w.ask(crate::win::Ask { page: false, bar: None, title: title.into(), sub, acts, tab: None, skip: None });
}
fn send(s: Story) {
    let body = json!({"version": s.version, "system": if cfg!(windows) { "Windows" } else if cfg!(target_os = "linux") { "Linux" } else { "Mac" }, "place": s.place}).to_string();
    plat::ask("POST", &crate::net::ours("crash"), None, Some(body), |got| if cfg!(feature = "drive") { println!("report {:?}", got.map(|g| (g.0, String::from_utf8_lossy(&g.1).to_string()))) });
}

// ── the last moment ──

static SAID: AtomicBool = AtomicBool::new(false);
/// Only words of the program itself. The rest of a message can have anything in it, such as an address or what someone typed.
fn words(e: &dyn std::any::Any) -> &'static str {
    if let Some(s) = e.downcast_ref::<&'static str>() { return s }
    const KNOWN: &[&str] = &["called `Result::unwrap()` on an `Err` value", "called `Option::unwrap()` on a `None` value", "index out of bounds", "already borrowed", "already mutably borrowed", "RefCell already", "range end index", "range start index",
        "slice index starts at", "byte index", "start byte index", "end byte index", "attempt to", "mid > len", "copy_from_slice", "source slice length", "capacity overflow", "failed to"];
    let t = e.downcast_ref::<String>().map(String::as_str).unwrap_or_default();
    KNOWN.iter().find(|k| t.contains(**k)).copied().unwrap_or("another reason")
}
/// Without the folders of the computer that built it.
fn short(file: &str) -> String {
    let f = file.replace('\\', "/");
    if let Some((_, f)) = f.split_once("/registry/src/") { return f.split_once('/').map_or(f, |x| x.1).into() }
    if let Some((_, f)) = f.split_once("/library/") { return format!("std/{f}") }
    f
}
fn listen(to: PathBuf) {
    if cfg!(test) { return }
    let (path, usual) = (to.clone(), std::panic::take_hook());
    std::panic::set_hook(Box::new(move |i| {
        if !SAID.swap(true, Ordering::Relaxed) {
            let at = i.location().map(|l| format!("{}:{}", short(l.file()), l.line())).unwrap_or_default();
            let _ = std::fs::write(&path, format!("{}\n{at} {}\n", pages::VERSION, words(i.payload())));
        }
        usual(i);
    }));
    catch::listen(&to);
}

/// Text without asking for memory: whoever crashed may have been in the middle of that.
struct Note { b: [u8; 256], n: usize }
impl Note {
    fn new() -> Self { let mut s = Self { b: [0; 256], n: 0 }; s.put(pages::VERSION); s.put("\n"); s.put(if cfg!(target_arch = "aarch64") { "arm64 " } else { "x64 " }); s }
    fn put(&mut self, t: &str) { for c in t.bytes() { if self.n < self.b.len() { self.b[self.n] = c; self.n += 1; } } }
    fn hex(&mut self, v: usize) {
        let (mut d, mut i, mut v) = ([0u8; 16], 16, v);
        loop { i -= 1; d[i] = b"0123456789abcdef"[v & 15]; v >>= 4; if v == 0 || i == 0 { break } }
        self.put(std::str::from_utf8(&d[i..]).unwrap_or("?"));
    }
    /// A place inside Aphelion, from its beginning. Places elsewhere are left out: they belong to the system.
    fn place(&mut self, at: usize, base: usize, size: usize) -> bool {
        let own = at.wrapping_sub(base) < size;
        if own { self.put(" +"); self.hex(at - base); }
        own
    }
}

#[cfg(not(windows))]
mod catch {
    use super::{Note, Ordering, SAID};
    use std::ffi::{CString, c_char, c_int, c_void};
    use std::os::unix::ffi::OsStrExt;
    use std::sync::atomic::{AtomicPtr, AtomicUsize};
    static PATH: AtomicPtr<c_char> = AtomicPtr::new(std::ptr::null_mut());
    static BASE: AtomicUsize = AtomicUsize::new(0);
    static SIZE: AtomicUsize = AtomicUsize::new(0);
    /// Where the stack of the main thread begins. It grows down from there.
    static TOP: AtomicUsize = AtomicUsize::new(0);
    static DEEP: AtomicUsize = AtomicUsize::new(0);
    const ALL: [(c_int, &str); 6] = [(libc::SIGSEGV, "SIGSEGV"), (libc::SIGBUS, "SIGBUS"), (libc::SIGILL, "SIGILL"), (libc::SIGTRAP, "SIGTRAP"), (libc::SIGABRT, "SIGABRT"), (libc::SIGFPE, "SIGFPE")];
    #[cfg(target_os = "macos")]
    unsafe extern "C" { fn getsectiondata(h: *const c_void, segment: *const c_char, section: *const c_char, size: *mut usize) -> *const u8; }

    pub fn listen(to: &std::path::Path) {
        let Ok(p) = CString::new(to.as_os_str().as_bytes()) else { return };
        PATH.store(p.into_raw(), Ordering::Relaxed);
        // SAFETY: plain calls of the system, on the main thread, before anything else runs. The program itself is always picture 0.
        unsafe {
            #[cfg(target_os = "macos")]
            {
                #[allow(deprecated)]
                let h = libc::_dyld_get_image_header(0) as *const c_void;
                let mut n = 0;
                let text = getsectiondata(h, c"__TEXT".as_ptr(), c"__text".as_ptr(), &mut n);
                BASE.store(h as usize, Ordering::Relaxed);
                SIZE.store((text as usize).saturating_sub(h as usize) + n, Ordering::Relaxed);
                let me = libc::pthread_self();
                TOP.store(libc::pthread_get_stackaddr_np(me) as usize, Ordering::Relaxed);
                DEEP.store(libc::pthread_get_stacksize_np(me), Ordering::Relaxed);
            }
            #[cfg(target_os = "linux")]
            {
                libc::dl_iterate_phdr(Some(own), std::ptr::null_mut());
                let (mut a, mut low, mut deep): (libc::pthread_attr_t, _, _) = (std::mem::zeroed(), std::ptr::null_mut(), 0);
                if libc::pthread_getattr_np(libc::pthread_self(), &mut a) == 0 {
                    libc::pthread_attr_getstack(&a, &mut low, &mut deep);
                    TOP.store(low as usize + deep, Ordering::Relaxed);
                    DEEP.store(deep, Ordering::Relaxed);
                    libc::pthread_attr_destroy(&mut a);
                }
            }
            for (s, _) in ALL {
                let mut a: libc::sigaction = std::mem::zeroed();
                a.sa_sigaction = caught as extern "C" fn(c_int, *mut libc::siginfo_t, *mut c_void) as usize;
                a.sa_flags = libc::SA_SIGINFO | libc::SA_ONSTACK;
                libc::sigaction(s, &a, std::ptr::null_mut());
            }
        }
    }
    /// The program itself comes first: where it begins, and how far its code goes.
    #[cfg(target_os = "linux")]
    unsafe extern "C" fn own(i: *mut libc::dl_phdr_info, _n: usize, _x: *mut c_void) -> c_int {
        // SAFETY: the system hands over what it has loaded, and it stays while this runs.
        unsafe {
            let parts = std::slice::from_raw_parts((*i).dlpi_phdr, (*i).dlpi_phnum as usize);
            let end = parts.iter().filter(|p| p.p_type == libc::PT_LOAD && p.p_flags & libc::PF_X != 0).map(|p| (p.p_vaddr + p.p_memsz) as usize).max().unwrap_or(0);
            BASE.store((*i).dlpi_addr as usize, Ordering::Relaxed);
            SIZE.store(end, Ordering::Relaxed);
        }
        1
    }
    /// Only what is allowed in here: no memory, no locks. Afterwards it happens again the usual way, so the system writes its own report too.
    extern "C" fn caught(sig: c_int, _i: *mut libc::siginfo_t, ctx: *mut c_void) {
        // SAFETY: the system hands over where the thread stood. Every step up the stack stays inside the main thread's own.
        unsafe {
            if !SAID.swap(true, Ordering::Relaxed) {
                let mut t = Note::new();
                t.put(ALL.iter().find(|a| a.0 == sig).map_or("signal", |a| a.1));
                let (base, size, top) = (BASE.load(Ordering::Relaxed), SIZE.load(Ordering::Relaxed), TOP.load(Ordering::Relaxed));
                let low = top.saturating_sub(DEEP.load(Ordering::Relaxed));
                let m = (*(ctx as *const libc::ucontext_t)).uc_mcontext;
                #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
                let (pc, back, mut fp) = (m.pc as usize, m.regs[30] as usize, m.regs[29] as usize);
                #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
                let (pc, back, mut fp) = (m.gregs[libc::REG_RIP as usize] as usize, 0usize, m.gregs[libc::REG_RBP as usize] as usize);
                #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
                let (pc, back, mut fp) = ((*m).__ss.__pc as usize, (*m).__ss.__lr as usize, (*m).__ss.__fp as usize);
                #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
                let (pc, back, mut fp) = ((*m).__ss.__rip as usize, 0usize, (*m).__ss.__rbp as usize);
                let mut n = [pc, back].into_iter().filter(|a| t.place(*a, base, size)).count();
                for _ in 0..80 {
                    if n >= 8 || fp < low || fp + 16 > top || fp % 8 != 0 { break }
                    let (next, at) = (*(fp as *const usize), *((fp + 8) as *const usize));
                    if at != back && t.place(at, base, size) { n += 1 }
                    if next <= fp { break }
                    fp = next;
                }
                t.put("\n");
                let f = libc::open(PATH.load(Ordering::Relaxed), libc::O_WRONLY | libc::O_CREAT | libc::O_TRUNC, 0o600);
                if f >= 0 { libc::write(f, t.b.as_ptr().cast(), t.n); libc::close(f); }
            }
            libc::signal(sig, libc::SIG_DFL);
        }
    }
}
#[cfg(windows)]
mod catch {
    use super::{Note, Ordering, SAID};
    use std::sync::atomic::{AtomicPtr, AtomicUsize};
    use windows::Win32::Foundation::{CloseHandle, GENERIC_WRITE};
    use windows::Win32::Storage::FileSystem::*;
    use windows::Win32::System::Diagnostics::Debug::*;
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::core::PCWSTR;
    static PATH: AtomicPtr<u16> = AtomicPtr::new(std::ptr::null_mut());
    static BASE: AtomicUsize = AtomicUsize::new(0);
    static SIZE: AtomicUsize = AtomicUsize::new(0);
    /// The registers have to lie on a round address.
    #[repr(align(16))]
    struct Regs(CONTEXT);

    pub fn listen(to: &std::path::Path) {
        use std::os::windows::ffi::OsStrExt;
        let p: Vec<u16> = to.as_os_str().encode_wide().chain([0]).collect();
        PATH.store(Box::leak(p.into_boxed_slice()).as_mut_ptr(), Ordering::Relaxed);
        // SAFETY: the program's own header, which stays where it is for as long as it runs. Its size stands 80 bytes into the second part of it.
        unsafe {
            let Ok(m) = GetModuleHandleW(None) else { return };
            let h = m.0 as *const u8;
            let more = *(h.add(0x3c) as *const u32) as usize;
            BASE.store(h as usize, Ordering::Relaxed);
            SIZE.store(*(h.add(more + 24 + 56) as *const u32) as usize, Ordering::Relaxed);
            SetUnhandledExceptionFilter(Some(caught));
        }
    }
    /// Nothing in here may ask for memory. Windows then goes on as it would have.
    unsafe extern "system" fn caught(i: *const EXCEPTION_POINTERS) -> i32 {
        // SAFETY: Windows hands over where the thread stood, and its own functions walk up from there.
        unsafe {
            if i.is_null() || SAID.swap(true, Ordering::Relaxed) { return 0 }
            let (base, size) = (BASE.load(Ordering::Relaxed), SIZE.load(Ordering::Relaxed));
            let mut t = Note::new();
            t.hex((*(*i).ExceptionRecord).ExceptionCode.0 as u32 as usize);
            let mut c = Regs(*(*i).ContextRecord);
            let mut n = 0;
            for _ in 0..80 {
                if n >= 8 || c.0.Rip == 0 { break }
                if t.place(c.0.Rip as usize, base, size) { n += 1 }
                let mut own = 0;
                let f = RtlLookupFunctionEntry(c.0.Rip, &mut own, None);
                if f.is_null() {
                    // It called nothing, so the way back lies on top.
                    if c.0.Rsp == 0 { break }
                    c.0.Rip = *(c.0.Rsp as *const u64);
                    c.0.Rsp += 8;
                } else {
                    let (mut data, mut frame) = (std::ptr::null_mut(), 0);
                    let _ = RtlVirtualUnwind(UNW_FLAG_NHANDLER, own, c.0.Rip, f, &mut c.0, &mut data, &mut frame, None);
                }
            }
            t.put("\n");
            if let Ok(f) = CreateFileW(PCWSTR(PATH.load(Ordering::Relaxed)), GENERIC_WRITE.0, FILE_SHARE_NONE, None, CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, None) {
                let _ = WriteFile(f, Some(&t.b[..t.n]), None, None);
                let _ = CloseHandle(f);
            }
        }
        0
    }
}
/// For the tests: the two ways to go.
#[cfg(feature = "drive")]
pub fn fall(how: &str) {
    if how == "panic" { let c = std::cell::RefCell::new(0); let _one = c.borrow_mut(); let _two = c.borrow_mut(); }
    // SAFETY: none, and that is the point.
    unsafe { std::ptr::write_volatile(std::hint::black_box(16usize) as *mut u32, 1) }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn dir(name: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("aphelion-crash-{name}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); d }
    #[test]
    fn knows_how_the_last_time_ended() {
        let d = dir("ended");
        assert_eq!(look(&d), (false, 0, None));
        // The computer lost its power: the tabs come back, and there is nothing to send.
        std::fs::write(d.join(RUNS), "0").unwrap();
        assert_eq!(look(&d), (true, 1, None));
        // Twice within a minute.
        std::fs::write(d.join(RUNS), "1").unwrap();
        std::fs::write(d.join(LEFT), "2.2.3\nsrc/win.rs:12 already borrowed\n").unwrap();
        assert_eq!(look(&d), (true, 2, Some(Story { version: "2.2.3".into(), place: "src/win.rs:12 already borrowed".into() })));
        // Asked once and never again.
        assert_eq!(look(&d).2, None);
        // Closed properly, whatever lies around.
        std::fs::remove_file(d.join(RUNS)).unwrap();
        std::fs::write(d.join(LEFT), "2.2.3\nold\n").unwrap();
        assert_eq!(look(&d), (false, 0, None));
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn half_a_story_is_none() {
        for bad in ["", "2.2.3", "2.2.3\n", "\nx", "2.2.3\nx\u{e5}", "2.2.3\na\nb"] { assert_eq!(read(bad), None, "{bad:?}") }
        assert_eq!(read(&format!("2.2.3\n{}", "x".repeat(300))), None);
    }
    #[test]
    fn nothing_private_gets_into_a_report() {
        let say = |t: &str| words(&t.to_string());
        assert_eq!(say("called `Result::unwrap()` on an `Err` value: https://my.bank/anna"), "called `Result::unwrap()` on an `Err` value");
        assert_eq!(say("byte index 3 is not a char boundary; it is inside 'é' of `my secret`"), "byte index");
        assert_eq!(say("https://my.bank/anna"), "another reason");
        assert_eq!(words(&"no window"), "no window");
        assert_eq!(short("/build/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/adblock-0.13.1/src/engine.rs"), "adblock-0.13.1/src/engine.rs");
        assert_eq!(short(r"C:\Users\anna\.cargo\registry\src\index.crates.io-1949cf8c6b5b557f\url-2.5.4\src\lib.rs"), "url-2.5.4/src/lib.rs");
        assert_eq!(short(r"src\win.rs"), "src/win.rs");
        assert_eq!(short("/rustc/abc/library/core/src/cell.rs"), "std/core/src/cell.rs");
    }
    #[test]
    fn writes_places_without_memory() {
        let mut n = Note::new();
        n.put("SIGSEGV");
        assert!(n.place(0x1_0000_1a2b, 0x1_0000_0000, 0x5000) && !n.place(0x7fff_0000, 0x1_0000_0000, 0x5000) && !n.place(0x1_0000_5000, 0x1_0000_0000, 0x5000));
        n.hex(0);
        let t = std::str::from_utf8(&n.b[..n.n]).unwrap();
        assert!(t.starts_with(&format!("{}\n", pages::VERSION)) && t.ends_with("SIGSEGV +1a2b0"), "{t}");
        for _ in 0..99 { n.put("too long for it") }
        assert_eq!(n.n, 256);
    }
}
