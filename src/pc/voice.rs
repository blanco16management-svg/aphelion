//! Plays Aphelion's own short sounds. XAudio2 is made for games: it answers at once and mixes sounds that overlap.
use crate::sound;
use windows::Win32::Media::Audio::*;
use windows::Win32::Media::Audio::XAudio2::*;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
use windows::core::{HRESULT, s, w};

/// How many sounds can overlap. One more takes the place of the oldest.
const MANY: usize = 6;
pub struct Voice { engine: IXAudio2, out: IXAudio2MasteringVoice, all: Vec<IXAudio2SourceVoice>, turn: usize }

impl Voice {
    /// None without a loudspeaker, or on a Windows that came without XAudio2. Then it is simply quiet.
    pub fn new() -> Option<Voice> {
        unsafe {
            type Create = unsafe extern "system" fn(*mut Option<IXAudio2>, u32, u32) -> HRESULT;
            // Looked up instead of linked: Aphelion has to start without it, too.
            let lib = LoadLibraryExW(w!("xaudio2_8.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
            let create: Create = std::mem::transmute(GetProcAddress(lib, s!("XAudio2Create"))?);
            let mut engine = None;
            create(&mut engine, 0, XAUDIO2_DEFAULT_PROCESSOR).ok().ok()?;
            let engine = engine?;
            let mut out = None;
            engine.CreateMasteringVoice(&mut out, XAUDIO2_DEFAULT_CHANNELS, 0, 0, None, None, AudioCategory_SoundEffects).ok()?;
            let mut v = Voice { engine, out: out?, all: vec![], turn: 0 };
            let how = WAVEFORMATEX { wFormatTag: 1, nChannels: 1, nSamplesPerSec: 44100, nAvgBytesPerSec: 88200, nBlockAlign: 2, wBitsPerSample: 16, cbSize: 0 };
            for _ in 0..MANY {
                let mut one = None;
                v.engine.CreateSourceVoice(&mut one, &how, 0, 1.0, None, None, None).ok()?;
                v.all.push(one?);
            }
            Some(v)
        }
    }
    /// False when it can't be heard, and a new one has to be made.
    pub fn play(&mut self, wav: &'static [u8], loud: f32) -> bool {
        let Some((1, 44100, data)) = sound::open_wav(wav) else { return true };
        let v = &self.all[self.turn];
        self.turn = (self.turn + 1) % self.all.len();
        let b = XAUDIO2_BUFFER { Flags: XAUDIO2_END_OF_STREAM, AudioBytes: data.len() as u32, pAudioData: data.as_ptr(), ..Default::default() };
        unsafe {
            v.Stop(0, XAUDIO2_COMMIT_NOW).is_ok() && v.FlushSourceBuffers().is_ok() && v.SetVolume(loud, XAUDIO2_COMMIT_NOW).is_ok()
                && v.SubmitSourceBuffer(&b, None).is_ok() && v.Start(0, XAUDIO2_COMMIT_NOW).is_ok()
        }
    }
}
impl Drop for Voice {
    // In this order, and before the engine goes.
    fn drop(&mut self) { unsafe { for v in &self.all { v.DestroyVoice() } self.out.DestroyVoice(); self.engine.StopEngine() } }
}
