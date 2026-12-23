//! What Aphelion's own pages play. Windows can hand over the sound of one program and what belongs to it, and that is Aphelion
//! itself: the engine's processes are its own. Microsoft promises it from Windows 11 on, and it is in
//! Windows 10 from 2004 as well. On an older one there is nothing to hear, and the home screen moves as it did before.
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::StructuredStorage::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::{CreateEventW, GetCurrentProcessId};
use windows::Win32::System::Variant::VT_BLOB;
use windows::core::{Interface, Ref, Result, implement};

const RATE: u32 = 48000;

#[implement(IActivateAudioInterfaceCompletionHandler)]
struct Ready(Sender<()>);
impl IActivateAudioInterfaceCompletionHandler_Impl for Ready_Impl {
    fn ActivateCompleted(&self, _: Ref<IActivateAudioInterfaceAsyncOperation>) -> Result<()> { let _ = self.0.send(()); Ok(()) }
}

/// Windows doesn't ask.
pub fn allow() {}

pub struct Tap { client: IAudioClient, from: IAudioCaptureClient, bell: HANDLE }
pub fn open(_process: i32) -> std::result::Result<Tap, String> { start().map_err(|e| e.message()) }
fn start() -> Result<Tap> {
    // SAFETY: as in Microsoft's own example for the sound of one process. `how` and `value` live until the answer is there, and
    // `value` only borrows `how`, so nothing may free it.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let how = AUDIOCLIENT_ACTIVATION_PARAMS {
            ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
            Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 { ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS { TargetProcessId: GetCurrentProcessId(), ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE } },
        };
        let mut value = std::mem::ManuallyDrop::new(PROPVARIANT::default());
        let inside = &mut *value.Anonymous.Anonymous;
        inside.vt = VT_BLOB;
        inside.Anonymous.blob = BLOB { cbSize: size_of_val(&how) as u32, pBlobData: (&how as *const AUDIOCLIENT_ACTIVATION_PARAMS as *mut AUDIOCLIENT_ACTIVATION_PARAMS).cast() };
        let (tell, told) = channel();
        let done: IActivateAudioInterfaceCompletionHandler = Ready(tell).into();
        let op = ActivateAudioInterfaceAsync(VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, &IAudioClient::IID, Some(&*value), &done)?;
        let _ = told.recv_timeout(Duration::from_secs(5));
        let (mut r, mut got) = (windows::core::HRESULT(0), None);
        op.GetActivateResult(&mut r, &mut got)?;
        r.ok()?;
        let client: IAudioClient = got.ok_or_else(windows::core::Error::empty)?.cast()?;
        // Numbers with a point, two channels. Windows makes them that way from whatever the page has.
        let f = WAVEFORMATEX { wFormatTag: 3, nChannels: 2, nSamplesPerSec: RATE, nAvgBytesPerSec: RATE * 8, nBlockAlign: 8, wBitsPerSample: 32, cbSize: 0 };
        client.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_EVENTCALLBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM, 2_000_000, 0, &f, None)?;
        let from: IAudioCaptureClient = client.GetService()?;
        // Windows wants something to ring when sound comes in. Aphelion looks by itself, often enough.
        let bell = CreateEventW(None, false, false, None)?;
        let tap = Tap { client, from, bell };
        tap.client.SetEventHandle(bell)?;
        tap.client.Start()?;
        Ok(tap)
    }
}
impl Tap {
    /// Takes over what has come in since the last time.
    pub fn pump(&mut self) {
        unsafe {
            while self.from.GetNextPacketSize().is_ok_and(|n| n > 0) {
                let (mut data, mut n, mut flags) = (std::ptr::null_mut(), 0, 0);
                if self.from.GetBuffer(&mut data, &mut n, &mut flags, None, None).is_err() { return }
                if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null() { crate::listen::push(RATE as f32, (0..n).map(|_| 0.0)) } else {
                    let all = std::slice::from_raw_parts(data as *const f32, n as usize * 2);
                    crate::listen::push(RATE as f32, all.chunks_exact(2).map(|s| (s[0] + s[1]) / 2.0));
                }
                let _ = self.from.ReleaseBuffer(n);
            }
        }
    }
}
impl Drop for Tap { fn drop(&mut self) { unsafe { let _ = self.client.Stop(); let _ = CloseHandle(self.bell); } } }
