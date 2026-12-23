//! What Aphelion's own pages play. WebKit plays all of it in one process of its own, and only that one is listened to.
//! macOS asks for permission the first time. Needs macOS 14.2; on an older one there is nothing to hear.
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyClass, AnyObject};
use objc2::msg_send;
use objc2_foundation::{NSArray, NSDictionary, NSNumber, NSString, NSUUID};
use std::ffi::{CString, c_char, c_void};
use std::ptr::null_mut;

#[repr(C)]
struct Address { what: u32, scope: u32, element: u32 }
#[repr(C)]
#[derive(Default)]
struct Format { rate: f64, id: u32, flags: u32, packet: u32, frames: u32, frame: u32, channels: u32, bits: u32, none: u32 }
#[repr(C)]
struct Buffer { channels: u32, size: u32, data: *const f32 }
#[repr(C)]
struct Buffers { count: u32, first: [Buffer; 1] }
type Heard = unsafe extern "C" fn(u32, *const c_void, *const Buffers, *const c_void, *mut Buffers, *const c_void, *mut c_void) -> i32;

#[link(name = "CoreAudio", kind = "framework")]
unsafe extern "C" {
    fn AudioObjectGetPropertyData(id: u32, at: *const Address, known: u32, with: *const c_void, size: *mut u32, out: *mut c_void) -> i32;
    fn AudioHardwareCreateAggregateDevice(how: *const AnyObject, id: *mut u32) -> i32;
    fn AudioHardwareDestroyAggregateDevice(id: u32) -> i32;
    fn AudioDeviceCreateIOProcID(id: u32, f: Heard, with: *mut c_void, out: *mut *mut c_void) -> i32;
    fn AudioDeviceDestroyIOProcID(id: u32, f: *mut c_void) -> i32;
    fn AudioDeviceStart(id: u32, f: *mut c_void) -> i32;
    fn AudioDeviceStop(id: u32, f: *mut c_void) -> i32;
}
unsafe extern "C" { fn dlsym(from: *mut c_void, name: *const c_char) -> *mut c_void; }
/// Missing before macOS 14.2, so Aphelion can't count on it when it starts.
fn find(name: &str) -> Option<*mut c_void> { let n = CString::new(name).unwrap(); let p = unsafe { dlsym(-2isize as *mut c_void, n.as_ptr()) }; (!p.is_null()).then_some(p) }

const SYSTEM: u32 = 1;
const fn four(s: &[u8; 4]) -> u32 { u32::from_be_bytes(*s) }
fn get<T: Default>(id: u32, what: &[u8; 4], with: Option<i32>) -> Result<T, String> {
    let (at, mut out, mut size) = (Address { what: four(what), scope: four(b"glob"), element: 0 }, T::default(), size_of::<T>() as u32);
    let r = unsafe { AudioObjectGetPropertyData(id, &at, if with.is_some() { 4 } else { 0 }, with.as_ref().map_or(std::ptr::null(), |w| (w as *const i32).cast()), &mut size, (&mut out as *mut T).cast()) };
    if r == 0 { Ok(out) } else { Err(format!("{}: {r}", String::from_utf8_lossy(what))) }
}

/// The place in System Settings where you can allow it after all.
pub fn allow() { if let Some(u) = objc2_foundation::NSURL::URLWithString(&NSString::from_str("x-apple.systempreferences:com.apple.preference.security?Privacy_AudioCapture")) { objc2_app_kit::NSWorkspace::sharedWorkspace().openURL(&u); } }

pub struct Tap { tap: u32, device: u32, ask: *mut c_void, rate: Box<f32> }
/// `process`: the number of the one that plays.
pub fn open(process: i32) -> Result<Tap, String> {
    let (Some(create), Some(class)) = (find("AudioHardwareCreateProcessTap"), AnyClass::get(c"CATapDescription")) else { return Err("needs macOS 14.2".into()) };
    let from: u32 = get(SYSTEM, b"id2p", Some(process))?;
    if from == 0 { return Err("nothing plays there yet".into()) }
    let mut t = Tap { tap: 0, device: 0, ask: null_mut(), rate: Box::new(48000.0) };
    // SAFETY: the calls and dictionary keys are those of AudioHardwareTapping.h and AudioHardware.h. What was made is taken away again by `drop`.
    unsafe {
        let create: unsafe extern "C" fn(*const AnyObject, *mut u32) -> i32 = std::mem::transmute(create);
        let made: Allocated<AnyObject> = msg_send![class, alloc];
        let d: Retained<AnyObject> = msg_send![made, initMonoMixdownOfProcesses: &*NSArray::from_retained_slice(&[NSNumber::new_u32(from)])];
        let _: () = msg_send![&d, setPrivate: true];
        let _: () = msg_send![&d, setName: &*NSString::from_str("Aphelion")];
        let r = create(&*d, &mut t.tap);
        if r != 0 { return Err(format!("tap: {r}")) }
        let id: Retained<NSUUID> = msg_send![&d, UUID];
        *t.rate = get::<Format>(t.tap, b"tfmt", None)?.rate as f32;
        let text = |s: &str| -> Retained<AnyObject> { Retained::cast_unchecked(NSString::from_str(s)) };
        let yes = || -> Retained<AnyObject> { Retained::cast_unchecked(NSNumber::new_bool(true)) };
        let dict = |all: Vec<(&str, Retained<AnyObject>)>| { let (k, v): (Vec<_>, Vec<_>) = all.into_iter().map(|(k, v)| (NSString::from_str(k), v)).unzip(); NSDictionary::from_retained_objects(&k.iter().map(|k| &**k).collect::<Vec<_>>(), &v) };
        let part = dict(vec![("uid", text(&id.UUIDString().to_string())), ("drift", yes())]);
        let taps: Retained<AnyObject> = Retained::cast_unchecked(NSArray::from_retained_slice(&[part]));
        // Only this one tap is in it, so no microphone can come along.
        let how = dict(vec![("uid", text(&format!("aphelion.{}", NSUUID::new().UUIDString()))), ("name", text("Aphelion")), ("private", yes()), ("tapautostart", yes()), ("taps", taps)]);
        let r = AudioHardwareCreateAggregateDevice((&*how as *const NSDictionary<NSString, AnyObject>).cast(), &mut t.device);
        if r != 0 { return Err(format!("device: {r}")) }
        let r = AudioDeviceCreateIOProcID(t.device, heard, (&mut *t.rate as *mut f32).cast(), &mut t.ask);
        if r != 0 { return Err(format!("sound: {r}")) }
        let r = AudioDeviceStart(t.device, t.ask);
        if r != 0 { return Err(format!("start: {r}")) }
    }
    Ok(t)
}
unsafe extern "C" fn heard(_: u32, _: *const c_void, from: *const Buffers, _: *const c_void, _: *mut Buffers, _: *const c_void, rate: *mut c_void) -> i32 {
    // SAFETY: macOS keeps these alive during the call, and `rate` lives as long as the tap.
    unsafe {
        if from.is_null() || (*from).count == 0 { return 0 }
        let b = &(*from).first[0];
        if !b.data.is_null() { let all = std::slice::from_raw_parts(b.data, b.size as usize / 4); crate::listen::push(*rate.cast::<f32>(), all.iter().step_by(b.channels.max(1) as usize).copied()) }
    }
    0
}
impl Tap { pub fn pump(&mut self) {} }
impl Drop for Tap {
    fn drop(&mut self) {
        unsafe {
            if !self.ask.is_null() { AudioDeviceStop(self.device, self.ask); AudioDeviceDestroyIOProcID(self.device, self.ask); }
            if self.device != 0 { AudioHardwareDestroyAggregateDevice(self.device); }
            if self.tap != 0 && let Some(f) = find("AudioHardwareDestroyProcessTap") { std::mem::transmute::<*mut c_void, unsafe extern "C" fn(u32) -> i32>(f)(self.tap); }
        }
    }
}
