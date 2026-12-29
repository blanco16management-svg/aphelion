//! Plays Aphelion's own short sounds.
use objc2::AllocAnyThread;
use objc2::rc::Retained;
use objc2_avf_audio::AVAudioPlayer;
use objc2_foundation::NSData;

/// One player for every sound that was heard, ready to go again.
pub struct Voice { all: Vec<(*const u8, Retained<AVAudioPlayer>)> }

impl Voice {
    pub fn new() -> Option<Voice> {
        let mut v = Voice { all: vec![] };
        // Wakes the loudspeaker, so that the first one isn't late.
        v.one(crate::sound::first());
        Some(v)
    }
    fn one(&mut self, wav: &'static [u8]) -> Option<Retained<AVAudioPlayer>> {
        // The same sound twice at once needs two.
        if let Some((_, p)) = self.all.iter().find(|(at, p)| *at == wav.as_ptr() && !unsafe { p.isPlaying() }) { return Some(p.clone()) }
        let p = unsafe { AVAudioPlayer::initWithData_error(AVAudioPlayer::alloc(), &NSData::with_bytes(wav)) }.ok()?;
        unsafe { p.prepareToPlay() };
        self.all.push((wav.as_ptr(), p.clone()));
        Some(p)
    }
    /// False when it can't be heard, and a new one has to be made.
    pub fn play(&mut self, wav: &'static [u8], loud: f32) -> bool {
        let Some(p) = self.one(wav) else { return false };
        unsafe { p.setVolume(loud); p.setCurrentTime(0.0); p.play() }
    }
}
