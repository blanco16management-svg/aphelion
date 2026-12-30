//! Plays Aphelion's own short sounds, through PulseAudio's simplest door. PipeWire has the same one.
use crate::sound;
use std::ffi::{CStr, c_char, c_int, c_void};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

#[repr(C)]
struct How { format: c_int, rate: u32, channels: u8 }
#[repr(C)]
struct Room { most: u32, wanted: u32, before: u32, least: u32, piece: u32 }
type Open = unsafe extern "C" fn(*const c_char, *const c_char, c_int, *const c_char, *const c_char, *const How, *const c_void, *const Room, *mut c_int) -> *mut c_void;
type Write = unsafe extern "C" fn(*mut c_void, *const c_void, usize, *mut c_int) -> c_int;
type Drain = unsafe extern "C" fn(*mut c_void, *mut c_int) -> c_int;
type Free = unsafe extern "C" fn(*mut c_void);
#[derive(Clone, Copy)]
struct Pulse { open: Open, write: Write, drain: Drain, free: Free }

/// How many sounds can overlap. One more stays silent.
const MANY: usize = 6;
pub struct Voice { with: Pulse, now: Arc<AtomicUsize> }

/// Looked up instead of linked: Aphelion has to start without it, too.
fn pulse() -> Option<Pulse> {
    fn find(l: *mut c_void, name: &CStr) -> Option<*mut c_void> { let p = unsafe { libc::dlsym(l, name.as_ptr()) }; (!p.is_null()).then_some(p) }
    // SAFETY: the names and what they take are as in pulse/simple.h, and the library is never let go of.
    unsafe {
        let l = libc::dlopen(c"libpulse-simple.so.0".as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL);
        if l.is_null() { return None }
        Some(Pulse {
            open: std::mem::transmute::<*mut c_void, Open>(find(l, c"pa_simple_new")?), write: std::mem::transmute::<*mut c_void, Write>(find(l, c"pa_simple_write")?),
            drain: std::mem::transmute::<*mut c_void, Drain>(find(l, c"pa_simple_drain")?), free: std::mem::transmute::<*mut c_void, Free>(find(l, c"pa_simple_free")?),
        })
    }
}
impl Voice {
    /// None without the library. Then it is simply quiet.
    pub fn new() -> Option<Voice> { pulse().map(|with| Voice { with, now: Arc::default() }) }
    /// False when it can't be heard, and a new one has to be made.
    pub fn play(&mut self, wav: &'static [u8], loud: f32) -> bool {
        let Some((1, 44100, data)) = sound::open_wav(wav) else { return true };
        if self.now.fetch_add(1, Ordering::Relaxed) >= MANY { self.now.fetch_sub(1, Ordering::Relaxed); return true }
        let (p, now) = (self.with, self.now.clone());
        let own: Vec<i16> = data.chunks_exact(2).map(|b| (i16::from_le_bytes([b[0], b[1]]) as f32 * loud).clamp(-32768.0, 32767.0) as i16).collect();
        std::thread::spawn(move || {
            let how = How { format: if cfg!(target_endian = "little") { 3 } else { 4 }, rate: 44100, channels: 1 };
            // A click has to be heard at once, so little waits in line.
            let room = Room { most: u32::MAX, wanted: 44100 * 2 / 25, before: u32::MAX, least: u32::MAX, piece: u32::MAX };
            let mut wrong = 0;
            // SAFETY: everything pointed to lives until the call returns, and what was opened is closed once.
            unsafe {
                let s = (p.open)(std::ptr::null(), c"Aphelion".as_ptr(), 1, std::ptr::null(), c"Interface sounds".as_ptr(), &how, std::ptr::null(), &room, &mut wrong);
                if !s.is_null() {
                    if (p.write)(s, own.as_ptr().cast(), own.len() * 2, &mut wrong) == 0 { (p.drain)(s, &mut wrong); }
                    (p.free)(s);
                }
            }
            now.fetch_sub(1, Ordering::Relaxed);
        });
        true
    }
}
