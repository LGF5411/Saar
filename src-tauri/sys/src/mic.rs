//! Микрофон или то, что играет на ПК, — сразу в том виде, какой понимает слух (voice.rs): один канал, 16 000 отсчётов в секунду.
//! Частоту и каналы пересчитывает сама Windows. Открыт, только пока слушают; на диск звук не пишется.
use crate::voice::{Deaf, RATE};
use windows::Win32::Media::Audio::{
    eCapture, eConsole, eRender, IAudioCaptureClient, IAudioClient, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, AUDCLNT_BUFFERFLAGS_SILENT,
    AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM, AUDCLNT_STREAMFLAGS_LOOPBACK, AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, WAVEFORMATEX,
};
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_ALL};

/// Открытый микрофон или колонки. Закрывается сам, когда переменная пропала. Держать в одном потоке.
pub struct Mic {
    client: IAudioClient,
    capture: IAudioCaptureClient,
    /// Какие колонки слушаем; у микрофона пусто.
    speakers: String,
}

/// Колонки или микрофон по умолчанию.
unsafe fn device(speakers: bool) -> windows::core::Result<IMMDevice> {
    let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
    devices.GetDefaultAudioEndpoint(if speakers { eRender } else { eCapture }, eConsole)
}

unsafe fn id(device: &IMMDevice) -> windows::core::Result<String> {
    let id = device.GetId()?;
    let text = id.to_string().unwrap_or_default();
    CoTaskMemFree(Some(id.0 as *const _));
    Ok(text)
}

impl Mic {
    /// Микрофон по умолчанию.
    pub fn open() -> Result<Self, Deaf> {
        Self::from(false)
    }

    /// Всё, что играет на ПК. Пока ничего не играет, отсчётов нет вовсе.
    pub fn speakers() -> Result<Self, Deaf> {
        Self::from(true)
    }

    /// Звук теперь играет в другом месте: переключили на наушники.
    pub fn moved(&self) -> bool {
        let now = unsafe { device(true).and_then(|d| id(&d)) };
        now.is_ok_and(|now| now != self.speakers)
    }

    fn from(speakers: bool) -> Result<Self, Deaf> {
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
                let device = device(speakers)?;
                let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
                let convert = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY | if speakers { AUDCLNT_STREAMFLAGS_LOOPBACK } else { 0 };
                // Запас на две секунды: занятый процессор не съест слово.
                client.Initialize(AUDCLNT_SHAREMODE_SHARED, convert, 20_000_000, 0, &format, None)?;
                let capture = client.GetService()?;
                client.Start()?;
                Ok(Self { client, capture, speakers: if speakers { id(&device)? } else { String::new() } })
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
