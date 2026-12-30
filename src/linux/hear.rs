//! What Aphelion's own pages play. Linux has no way yet that works on every desktop, so the home screen moves as it does without music.

pub fn allow() {}
pub struct Tap;
pub fn open(_process: i32) -> Result<Tap, String> { Err("Linux doesn’t hand out the sound of one program.".into()) }
impl Tap { pub fn pump(&mut self) {} }
