//! Микрофон — сразу в том виде, какой понимает слух (voice.rs): один канал, 16 000 отсчётов в секунду. Частоту и каналы пересчитывает
//! сама Windows. Открыт, только пока слушают; на диск звук не пишется.
use crate::voice::{Deaf, RATE};
use windows::Win32::Media::Audio::{
    eCapture, eConsole, IAudioCaptureClient, IAudioClient, IMMDeviceEnumerator, MMDeviceEnumerator, AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED,
    AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM, AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, WAVEFORMATEX,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};

/// Открытый микрофон. Закрывается сам, когда переменная пропала. Держать в одном потоке.
pub struct Mic {
    client: IAudioClient,
    capture: IAudioCaptureClient,
}

impl Mic {
    /// Микрофон по умолчанию.
    pub fn open() -> Result<Self, Deaf> {
        const FLOAT: u16 = 3; // WAVE_FORMAT_IEEE_FLOAT
        let format = WAVEFORMATEX {
            wFormatTag: FLOAT,
            nChannels: 1,
            nSamplesPerSec: RATE as u32,
            nAvgBytesPerSec: RATE as u32 * 4,
            nBlockAlign: 4,
            wBitsPerSample: 32,
            cbSize: 0,
        };
        let open = || -> windows::core::Result<Self> {
            unsafe {
                let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
                let client: IAudioClient = devices.GetDefaultAudioEndpoint(eCapture, eConsole)?.Activate(CLSCTX_ALL, None)?;
                let convert = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
                // Запас на две секунды: занятый процессор не съест слово.
                client.Initialize(AUDCLNT_SHAREMODE_SHARED, convert, 20_000_000, 0, &format, None)?;
                let capture = client.GetService()?;
                client.Start()?;
                Ok(Self { client, capture })
            }
        };
        open().map_err(|e| Deaf::from_code(e.code().0))
    }

    /// Забрать всё, что накопилось.
    pub fn read(&self, out: &mut Vec<f32>) -> Result<(), Deaf> {
        let read = |out: &mut Vec<f32>| -> windows::core::Result<()> {
            unsafe {
                while self.capture.GetNextPacketSize()? > 0 {
                    let (mut data, mut frames, mut flags) = (std::ptr::null_mut(), 0u32, 0u32);
                    self.capture.GetBuffer(&mut data, &mut frames, &mut flags, None, None)?;
                    if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null() {
                        out.resize(out.len() + frames as usize, 0.0);
                    } else {
                        out.extend_from_slice(std::slice::from_raw_parts(data as *const f32, frames as usize));
                    }
                    self.capture.ReleaseBuffer(frames)?;
                }
                Ok(())
            }
        };
        read(out).map_err(|e| Deaf::from_code(e.code().0))
    }
}

impl Drop for Mic {
    fn drop(&mut self) {
        let _ = unsafe { self.client.Stop() };
    }
}
