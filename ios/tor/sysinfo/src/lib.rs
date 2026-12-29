//! The one thing Tor wants to know about the device: how much memory it may count on.
//! The real crate also looks at other programs, which an iPhone app can't and shouldn't.
use std::ffi::{c_char, c_int, c_void};

unsafe extern "C" { fn sysctlbyname(name: *const c_char, old: *mut c_void, len: *mut usize, new: *mut c_void, new_len: usize) -> c_int; }
fn memory() -> u64 {
    let (mut n, mut len) = (0u64, size_of::<u64>());
    let ok = unsafe { sysctlbyname(c"hw.memsize".as_ptr(), (&raw mut n).cast(), &mut len, std::ptr::null_mut(), 0) } == 0;
    if ok { n } else { 0 }
}

pub struct MemoryRefreshKind;
impl MemoryRefreshKind {
    pub fn nothing() -> Self { Self }
    pub fn with_ram(self) -> Self { self }
}
/// Only Linux has these.
pub struct CGroupLimits { pub total_memory: u64 }
#[derive(Default)]
pub struct System(u64);
impl System {
    pub fn new() -> Self { Self(0) }
    /// Tor takes up to three quarters of what it hears. iOS closes an app long before that, so it hears a tenth of the truth.
    pub fn refresh_memory_specifics(&mut self, _: MemoryRefreshKind) { self.0 = memory() / 10 }
    pub fn total_memory(&self) -> u64 { self.0 }
    pub fn cgroup_limits(&self) -> Option<CGroupLimits> { None }
}

#[test]
fn knows_the_memory() {
    let mut s = System::new();
    s.refresh_memory_specifics(MemoryRefreshKind::nothing().with_ram());
    assert!((100 << 20..100 << 30).contains(&s.total_memory()));
}
