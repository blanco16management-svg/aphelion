//! When Aphelion closes by itself. What it was doing is written down on this computer: the version, Mac or Windows, the place in the code
//! and the way there, and which of its own buttons were pressed last. The next start brings the tabs back and asks whether to send that.
//! Nothing is sent unless you say so, and no address, no title and nothing you typed is ever in it.
//!
//! A place like "arm64 SIGSEGV +1a2b3c" is an offset in the program. The same version built again with
//! `--config profile.release.strip=false` has its functions at the same places, and `atos` or `llvm-symbolizer` names them.
use crate::{app, pages, plat};
use serde_json::json;
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, AtomicUsize, Ordering};
use std::time::Instant;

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
/// `place` says which crash it is: the same one again has the same. The rest says how it came to that, and is another one each time.
#[derive(Clone, Default, PartialEq, Debug)]
struct Story { version: String, place: String, ran: Option<u32>, look: String, way: String, did: Vec<(f64, String)> }

/// Aphelion begins. True when it didn't get to end the last time.
pub fn begin(dir: &Path) -> bool {
    let (bad, times, story) = look(dir);
    let _ = std::fs::write(dir.join(RUNS), times.to_string());
    let _ = (AT.set(dir.into()), START.set(Instant::now()));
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
    let (version, more) = l.trim_end().split_once('\n')?;
    let (place, more) = more.split_once('\n').unwrap_or((more, ""));
    let fits = |t: &str, n: usize| !t.is_empty() && t.len() <= n && t.bytes().all(|b| (32..127).contains(&b));
    if !fits(version, 24) || !fits(place, 240) { return None }
    let mut s = Story { version: version.into(), place: place.into(), ..Default::default() };
    // It was written while everything fell apart, so a line may be missing or broken off.
    for (what, v) in more.lines().filter_map(|l| l.split_once(' ')).filter(|l| fits(l.1, 240)) {
        match what {
            "ran" => s.ran = v.parse().ok(),
            "look" => s.look = v.into(),
            "way" => s.way = v.into(),
            "did" if s.did.len() < STEPS => if let Some((t, w)) = v.split_once(' ') && let Ok(t) = t.parse::<u32>() { s.did.push((t as f64 / 10.0, w.into())) },
            _ => {}
        }
    }
    Some(s)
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
    let more = " A report helps us fix it. It says what Aphelion ran on, where it stopped, and which of its buttons you pressed last. It has nothing about you or your websites.";
    let acts: Vec<(&'static str, crate::win::Act)> = match story {
        Some(s) => vec![("Send report", Box::new(move |_| send(s))), ("Don’t send", Box::new(|_| {}))],
        None => vec![("OK", Box::new(|_| {}))],
    };
    let sub = if acts.len() > 1 { format!("{sub}{more}") } else { sub.into() };
    w.ask(crate::win::Ask { page: false, bar: None, title: title.into(), sub, acts, tab: None, skip: None });
}
fn body(s: &Story) -> serde_json::Value {
    json!({"version": s.version, "system": if cfg!(windows) { "Windows" } else if cfg!(target_os = "linux") { "Linux" } else { "Mac" }, "place": s.place,
        "more": {"on": plat::system(), "chip": CHIP, "ran": s.ran, "look": s.look, "way": s.way, "did": s.did}})
}
fn send(s: Story) {
    let body = body(&s).to_string();
    #[cfg(feature = "drive")]
    println!("sends {body}");
    plat::ask("POST", &crate::net::ours("crash"), None, Some(body), |got| if cfg!(feature = "drive") { println!("report {:?}", got.map(|g| (g.0, String::from_utf8_lossy(&g.1).to_string()))) });
}

// ── what was pressed last ──

const CHIP: &str = if cfg!(target_arch = "aarch64") { "arm64" } else { "x64" };
/// So many of them are remembered.
const STEPS: usize = 14;
/// Each one is a word that stands in the program itself: a text that was made while it runs, such as an address, a title or what someone
/// typed, doesn't fit in here. They are only in memory, and only written down when Aphelion falls.
static DID: [AtomicPtr<&'static str>; STEPS] = [const { AtomicPtr::new(std::ptr::null_mut()) }; STEPS];
/// When, in tenths of a second since the start.
static WHEN: [AtomicU32; STEPS] = [const { AtomicU32::new(0) }; STEPS];
static COUNT: AtomicUsize = AtomicUsize::new(0);
static START: OnceLock<Instant> = OnceLock::new();
fn clock() -> u32 { START.get().map_or(0, |s| (s.elapsed().as_millis() / 100) as u32) }
/// Something you did, or something that happened to a page. `crash::step(&"menu closes")`.
pub fn step(what: &'static &'static str) {
    let i = COUNT.fetch_add(1, Ordering::Relaxed) % STEPS;
    WHEN[i].store(clock(), Ordering::Relaxed);
    DID[i].store(std::ptr::from_ref(what).cast_mut(), Ordering::Relaxed);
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
            let mut n = Note { n: 0, ..Note::new() };
            for t in [pages::VERSION, "\n", &at, " ", words(i.payload()), "\n"] { n.put(t) }
            let mut way = [0; WAY];
            let own = catch::here(&mut way);
            n.rest(&way[..own]);
            let _ = std::fs::write(&path, &n.b[..n.n]);
        }
        usual(i);
    }));
    catch::listen(&to);
}

/// Text without asking for memory: whoever crashed may have been in the middle of that.
struct Note { b: [u8; 1600], n: usize }
/// So many places on the way there, the last one first.
const WAY: usize = 24;
impl Note {
    fn new() -> Self { let mut s = Self { b: [0; 1600], n: 0 }; s.put(pages::VERSION); s.put("\n"); s.put(CHIP); s.put(" "); s }
    fn put(&mut self, t: &str) { for c in t.bytes() { if self.n < self.b.len() { self.b[self.n] = c; self.n += 1; } } }
    fn hex(&mut self, v: usize) {
        let (mut d, mut i, mut v) = ([0u8; 16], 16, v);
        loop { i -= 1; d[i] = b"0123456789abcdef"[v & 15]; v >>= 4; if v == 0 || i == 0 { break } }
        self.put(std::str::from_utf8(&d[i..]).unwrap_or("?"));
    }
    fn number(&mut self, v: u32) {
        let (mut d, mut i, mut v) = ([0u8; 10], 10, v);
        loop { i -= 1; d[i] = b'0' + (v % 10) as u8; v /= 10; if v == 0 || i == 0 { break } }
        self.put(std::str::from_utf8(&d[i..]).unwrap_or("?"));
    }
    /// The first eight places say which crash it is.
    fn ends(&mut self, way: &[usize]) { for w in way.iter().take(8) { self.put(" +"); self.hex(*w) } self.put("\n"); self.rest(way) }
    /// How it came to that: how long it ran, where the tabs stood, the way through the code, and what was pressed last, the latest first.
    fn rest(&mut self, way: &[usize]) {
        let now = clock();
        self.put("ran "); self.number(now / 10);
        self.put(if crate::ui::beside() { "\nlook tabs in the sidebar" } else { "\nlook tabs at the top" });
        if !way.is_empty() { self.put("\nway"); for w in way { self.put(" +"); self.hex(*w) } }
        let n = COUNT.load(Ordering::Relaxed);
        for k in 1..=n.min(STEPS) {
            let i = (n - k) % STEPS;
            // SAFETY: only `step` writes here, and only what stays for as long as the program runs.
            let Some(t) = (unsafe { DID[i].load(Ordering::Relaxed).as_ref() }) else { continue };
            self.put("\ndid "); self.number(now.saturating_sub(WHEN[i].load(Ordering::Relaxed))); self.put(" "); self.put(t);
        }
        self.put("\n");
    }
}

#[cfg(not(windows))]
mod catch {
    use super::{AtomicPtr, AtomicUsize, Note, Ordering, SAID, WAY};
    use std::ffi::{CString, c_char, c_int, c_void};
    use std::os::unix::ffi::OsStrExt;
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
                let (low, top) = stack();
                TOP.store(top, Ordering::Relaxed);
                DEEP.store(top - low, Ordering::Relaxed);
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
    /// Where the stack of this thread begins and ends. Two times nothing when the system doesn't say.
    #[cfg(target_os = "linux")]
    fn stack() -> (usize, usize) {
        let (mut low, mut deep) = (std::ptr::null_mut(), 0);
        // SAFETY: the system fills in what it is handed, and gets it back afterwards.
        unsafe {
            let mut a: libc::pthread_attr_t = std::mem::zeroed();
            if libc::pthread_getattr_np(libc::pthread_self(), &mut a) != 0 { return (0, 0) }
            libc::pthread_attr_getstack(&a, &mut low, &mut deep);
            libc::pthread_attr_destroy(&mut a);
        }
        (low as usize, low as usize + deep)
    }
    /// The places inside Aphelion on the way to here, from its beginning. Places elsewhere are left out: they belong to the system.
    /// SAFETY: `low` and `top` are the ends of the stack that `fp` lies on. Every step up stays between them.
    unsafe fn walk(first: [usize; 2], mut fp: usize, low: usize, top: usize, way: &mut [usize; WAY]) -> usize {
        let (base, size, mut n) = (BASE.load(Ordering::Relaxed), SIZE.load(Ordering::Relaxed), 0);
        let mut put = |at: usize| { let own = at.wrapping_sub(base) < size && n < WAY; if own { way[n] = at - base; n += 1 } };
        for a in first { put(a) }
        for _ in 0..200 {
            if fp < low || fp + 16 > top || fp % 8 != 0 { break }
            let (next, at) = unsafe { (*(fp as *const usize), *((fp + 8) as *const usize)) };
            if at != first[1] { put(at) }
            if next <= fp { break }
            fp = next;
        }
        n
    }
    /// The way to whoever asks, on any thread.
    #[inline(never)]
    pub fn here(way: &mut [usize; WAY]) -> usize {
        let fp: usize;
        // SAFETY: reads one register, and asks the system where the stack of this thread is.
        unsafe {
            #[cfg(target_arch = "aarch64")]
            std::arch::asm!("mov {}, x29", out(reg) fp, options(nomem, nostack, preserves_flags));
            #[cfg(target_arch = "x86_64")]
            std::arch::asm!("mov {}, rbp", out(reg) fp, options(nomem, nostack, preserves_flags));
            #[cfg(target_os = "macos")]
            let (low, top) = { let me = libc::pthread_self(); let top = libc::pthread_get_stackaddr_np(me) as usize; (top.saturating_sub(libc::pthread_get_stacksize_np(me)), top) };
            #[cfg(target_os = "linux")]
            let (low, top) = stack();
            walk([0; 2], fp, low, top, way)
        }
    }
    /// Only what is allowed in here: no memory, no locks. Afterwards it happens again the usual way, so the system writes its own report too.
    extern "C" fn caught(sig: c_int, _i: *mut libc::siginfo_t, ctx: *mut c_void) {
        // SAFETY: the system hands over where the thread stood. Every step up the stack stays inside the main thread's own.
        unsafe {
            if !SAID.swap(true, Ordering::Relaxed) {
                let mut t = Note::new();
                t.put(ALL.iter().find(|a| a.0 == sig).map_or("signal", |a| a.1));
                let top = TOP.load(Ordering::Relaxed);
                let low = top.saturating_sub(DEEP.load(Ordering::Relaxed));
                let m = (*(ctx as *const libc::ucontext_t)).uc_mcontext;
                #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
                let (pc, back, fp) = (m.pc as usize, m.regs[30] as usize, m.regs[29] as usize);
                #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
                let (pc, back, fp) = (m.gregs[libc::REG_RIP as usize] as usize, 0usize, m.gregs[libc::REG_RBP as usize] as usize);
                #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
                let (pc, back, fp) = ((*m).__ss.__pc as usize, (*m).__ss.__lr as usize, (*m).__ss.__fp as usize);
                #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
                let (pc, back, fp) = ((*m).__ss.__rip as usize, 0usize, (*m).__ss.__rbp as usize);
                let mut way = [0; WAY];
                let n = walk([pc, back], fp, low, top, &mut way);
                t.ends(&way[..n]);
                let f = libc::open(PATH.load(Ordering::Relaxed), libc::O_WRONLY | libc::O_CREAT | libc::O_TRUNC, 0o600);
                if f >= 0 { libc::write(f, t.b.as_ptr().cast(), t.n); libc::close(f); }
            }
            libc::signal(sig, libc::SIG_DFL);
        }
    }
}
#[cfg(windows)]
mod catch {
    use super::{AtomicPtr, AtomicUsize, Note, Ordering, SAID, WAY};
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
    /// The places inside Aphelion on the way to whoever asks, from its beginning.
    pub fn here(way: &mut [usize; WAY]) -> usize {
        let (base, size, mut all) = (BASE.load(Ordering::Relaxed), SIZE.load(Ordering::Relaxed), [std::ptr::null_mut(); 100]);
        // SAFETY: Windows writes at most as many as fit.
        let n = unsafe { RtlCaptureStackBackTrace(0, &mut all, None) } as usize;
        let own = all[..n].iter().map(|a| (*a as usize).wrapping_sub(base)).filter(|a| *a < size);
        way.iter_mut().zip(own).map(|(w, a)| *w = a).count()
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
            let (mut n, mut way) = (0, [0; WAY]);
            for _ in 0..200 {
                if n >= WAY || c.0.Rip == 0 { break }
                let at = (c.0.Rip as usize).wrapping_sub(base);
                if at < size { way[n] = at; n += 1 }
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
            t.ends(&way[..n]);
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
        assert_eq!(look(&d), (true, 2, Some(Story { version: "2.2.3".into(), place: "src/win.rs:12 already borrowed".into(), ..Default::default() })));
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
        for bad in ["", "2.2.3", "2.2.3\n", "\nx", "2.2.3\nx\u{e5}"] { assert_eq!(read(bad), None, "{bad:?}") }
        assert_eq!(read(&format!("2.2.3\n{}", "x".repeat(300))), None);
        // The rest may be missing or broken off, and the place is still worth sending.
        let s = read("2.8.0\nsrc/win.rs:1330 RefCell already\nran 243\nlook tabs in the sidebar\nway +1a2b +3c\ndid 0 a menu opens\ndid 42 setting tabs_at\ndid x\ndid 1\nnew thing\ndi").unwrap();
        assert_eq!((s.ran, &*s.look, &*s.way, s.did), (Some(243), "tabs in the sidebar", "+1a2b +3c", vec![(0.0, "a menu opens".into()), (4.2, "setting tabs_at".into())]));
        assert!(read(&format!("2.8.0\nx\n{}", "did 1 a\n".repeat(99))).unwrap().did.len() == STEPS);
    }
    #[test]
    fn a_report_says_what_was_pressed_last_and_fits_into_one() {
        for _ in 0..40 { step(&"hide or show the sidebar") }
        for w in [&"three dots", &"a menu opens"] { step(w) }
        let mut n = Note::new();
        for t in ["src/", &"x".repeat(200), "\n"] { n.put(t) }
        n.rest(&[0xfffffff; WAY]);
        assert!(n.n < n.b.len(), "{}", n.n);
        let (t, s) = (std::str::from_utf8(&n.b[..n.n]).unwrap(), read(std::str::from_utf8(&n.b[..n.n]).unwrap()).unwrap());
        assert_eq!((s.did.len(), &*s.did[0].1, &*s.did[1].1, &*s.did[2].1), (STEPS, "a menu opens", "three dots", "hide or show the sidebar"), "{t}");
        assert_eq!(s.way.split(' ').count(), WAY);
        assert!(s.ran.is_some() && s.look.starts_with("tabs "));
        // The server takes this much and no more.
        assert!(body(&s).to_string().len() < 1500, "{}", body(&s).to_string().len());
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
        n.ends(&[0x1a2b, 0, 3, 4, 5, 6, 7, 8, 9]);
        let t = std::str::from_utf8(&n.b[..n.n]).unwrap();
        assert!(t.starts_with(&format!("{}\n{CHIP} SIGSEGV +1a2b +0 +3 +4 +5 +6 +7 +8\nran 0\n", pages::VERSION)) && t.contains("\nway +1a2b +0 +3 +4 +5 +6 +7 +8 +9\n"), "{t}");
        for _ in 0..200 { n.put("too long for it") }
        assert_eq!(n.n, n.b.len());
    }
}
