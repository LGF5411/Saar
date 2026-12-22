//! Запись экрана в MP4: картинка главного монитора с курсором (H.264) и, по желанию, звук системы (AAC).
//! Кодирует Media Foundation — на видеокарте, если она умеет, иначе процессором.
use crate::lang::either;
use crate::{say, RecInfo};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::HSTRING;
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GdiFlush, GetDC, ReleaseDC, SelectObject, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, CAPTUREBLT, DIB_RGB_COLORS, SRCCOPY,
};
use windows::Win32::Media::Audio::{
    eConsole, eRender, IAudioCaptureClient, IAudioClient, IMMDeviceEnumerator, MMDeviceEnumerator, AUDCLNT_BUFFERFLAGS_SILENT,
    AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK,
};
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_MULTITHREADED};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    DrawIconEx, GetCursorInfo, GetIconInfo, GetSystemMetrics, SetWindowDisplayAffinity, CURSORINFO, CURSOR_SHOWING, DI_NORMAL, HICON,
    ICONINFO, SM_CXSCREEN, SM_CYSCREEN, WDA_EXCLUDEFROMCAPTURE, WDA_NONE,
};

/// Спрятать окно от записи и снимков экрана (само окно на экране видно как обычно). Windows 10 2004 и новее.
pub fn hide_from_capture(hwnd: isize, hide: bool) -> bool {
    unsafe { SetWindowDisplayAffinity(HWND(hwnd as _), if hide { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE }) }.is_ok()
}

/// Идёт запись: остановить — `stop()`, она вернёт, что получилось.
pub struct Recorder {
    stop: Arc<AtomicBool>,
    done: Receiver<Result<RecInfo, String>>,
}

impl Recorder {
    pub fn stop(self) -> Result<RecInfo, String> {
        self.stop.store(true, Ordering::Relaxed);
        self.done.recv_timeout(Duration::from_secs(30)).map_err(|_| say!("запись не завершилась", "the recording did not finish"))?
    }
}

/// Начать запись в файл `path`. Ответ приходит, когда запись реально пошла (или почему не пошла).
pub fn rec_start(path: &str, fps: u32, audio: bool) -> Result<Recorder, String> {
    let stop = Arc::new(AtomicBool::new(false));
    let (done_tx, done) = channel();
    let (ready_tx, ready) = channel();
    let (flag, file) = (stop.clone(), path.to_string());
    std::thread::spawn(move || {
        let result = unsafe { record(&file, fps.clamp(10, 60), audio, &flag, &ready_tx) };
        if let Err(e) = &result {
            let _ = ready_tx.send(Err(e.clone()));
        }
        let _ = done_tx.send(result);
    });
    ready.recv_timeout(Duration::from_secs(10)).map_err(|_| say!("запись не запустилась", "the recording did not start"))??;
    Ok(Recorder { stop, done })
}

fn err(step: &'static str) -> impl Fn(windows::core::Error) -> String {
    move |e| format!("{step}: {e}")
}

unsafe fn set_size(t: &IMFMediaType, key: &windows::core::GUID, a: u32, b: u32) -> windows::core::Result<()> {
    t.SetUINT64(key, ((a as u64) << 32) | b as u64)
}

unsafe fn video_type(subtype: &windows::core::GUID, w: u32, h: u32, fps: u32, bitrate: Option<u32>) -> windows::core::Result<IMFMediaType> {
    let t = MFCreateMediaType()?;
    t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
    t.SetGUID(&MF_MT_SUBTYPE, subtype)?;
    if let Some(rate) = bitrate {
        t.SetUINT32(&MF_MT_AVG_BITRATE, rate)?;
    }
    t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
    set_size(&t, &MF_MT_FRAME_SIZE, w, h)?;
    set_size(&t, &MF_MT_FRAME_RATE, fps, 1)?;
    set_size(&t, &MF_MT_PIXEL_ASPECT_RATIO, 1, 1)?;
    Ok(t)
}

unsafe fn audio_type(subtype: &windows::core::GUID, rate: u32, bytes_per_second: u32) -> windows::core::Result<IMFMediaType> {
    let t = MFCreateMediaType()?;
    t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
    t.SetGUID(&MF_MT_SUBTYPE, subtype)?;
    t.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, rate)?;
    t.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2)?;
    t.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
    t.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, bytes_per_second)?;
    if *subtype == MFAudioFormat_PCM {
        t.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 4)?;
    }
    Ok(t)
}

unsafe fn write(writer: &IMFSinkWriter, stream: u32, bytes: &[u8], time: i64, duration: i64) -> windows::core::Result<()> {
    let buffer = MFCreateMemoryBuffer(bytes.len() as u32)?;
    let mut ptr = std::ptr::null_mut();
    buffer.Lock(&mut ptr, None, None)?;
    std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, bytes.len());
    buffer.Unlock()?;
    buffer.SetCurrentLength(bytes.len() as u32)?;
    let sample = MFCreateSample()?;
    sample.AddBuffer(&buffer)?;
    sample.SetSampleTime(time)?;
    sample.SetSampleDuration(duration)?;
    writer.WriteSample(stream, &sample)
}

/// Звук системы «петлёй»: то же, что слышно в колонках или наушниках.
struct Loopback {
    _client: IAudioClient,
    capture: IAudioCaptureClient,
    rate: u32,
    channels: usize,
    float: bool,
}

unsafe fn loopback() -> Result<Loopback, String> {
    let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(err(either("звук", "sound")))?;
    let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole).map_err(err(either("устройство звука", "sound device")))?;
    let client: IAudioClient = device.Activate(CLSCTX_ALL, None).map_err(err(either("звук: клиент", "sound: client")))?;
    let format = client.GetMixFormat().map_err(err(either("звук: формат", "sound: format")))?;
    let (rate, channels, bits, tag) = ((*format).nSamplesPerSec, (*format).nChannels as usize, (*format).wBitsPerSample, (*format).wFormatTag);
    let started = client
        .Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, 10_000_000, 0, format, None)
        .map_err(err(either("звук: запуск", "sound: starting")));
    CoTaskMemFree(Some(format as *const _));
    started?;
    // AAC умеет только 44,1 и 48 кГц; 32 бита в общем режиме — это числа с плавающей точкой.
    if !matches!(rate, 44_100 | 48_000) || channels == 0 || !matches!(bits, 16 | 32) {
        return Err(say!("звук: формат {rate} Гц, {channels} кан., {bits} бит, тег {tag:#x} не подходит", "sound: {rate} Hz, {channels} ch, {bits} bit, tag {tag:#x} is not supported"));
    }
    let capture: IAudioCaptureClient = client.GetService().map_err(err(either("звук: захват", "sound: capture")))?;
    client.Start().map_err(err(either("звук: старт", "sound: start")))?;
    Ok(Loopback { _client: client, capture, rate, channels, float: bits == 32 })
}

impl Loopback {
    /// Забрать всё, что накопилось, в 16-битное стерео. Ответ: сколько кадров (пар отсчётов) добавлено.
    unsafe fn drain(&self, out: &mut Vec<i16>) -> u64 {
        let mut frames_total = 0u64;
        while let Ok(size) = self.capture.GetNextPacketSize() {
            if size == 0 {
                break;
            }
            let (mut data, mut frames, mut flags) = (std::ptr::null_mut(), 0u32, 0u32);
            if self.capture.GetBuffer(&mut data, &mut frames, &mut flags, None, None).is_err() {
                break;
            }
            let silent = flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null();
            for f in 0..frames as usize {
                for c in 0..2 {
                    let ch = c.min(self.channels - 1);
                    let v = if silent {
                        0
                    } else if self.float {
                        let x = *(data as *const f32).add(f * self.channels + ch);
                        (x.clamp(-1.0, 1.0) * 32767.0) as i16
                    } else {
                        *(data as *const i16).add(f * self.channels + ch)
                    };
                    out.push(v);
                }
            }
            frames_total += frames as u64;
            let _ = self.capture.ReleaseBuffer(frames);
        }
        frames_total
    }
}

unsafe fn record(path: &str, fps: u32, with_audio: bool, stop: &AtomicBool, ready: &Sender<Result<(), String>>) -> Result<RecInfo, String> {
    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    MFStartup(MF_VERSION, MFSTARTUP_FULL).map_err(err("Media Foundation"))?;
    let result = record_inner(path, fps, with_audio, stop, ready);
    let _ = MFShutdown();
    result
}

unsafe fn record_inner(path: &str, fps: u32, with_audio: bool, stop: &AtomicBool, ready: &Sender<Result<(), String>>) -> Result<RecInfo, String> {
    // Главный монитор целиком; кодеру нужны чётные стороны.
    let (w, h) = ((GetSystemMetrics(SM_CXSCREEN) & !1).max(2), (GetSystemMetrics(SM_CYSCREEN) & !1).max(2));
    let (wu, hu) = (w as u32, h as u32);

    let mut attrs: Option<IMFAttributes> = None;
    MFCreateAttributes(&mut attrs, 2).map_err(err(either("настройки", "settings")))?;
    let attrs = attrs.ok_or(either("настройки: пусто", "settings: empty"))?;
    let _ = attrs.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1);
    let writer = MFCreateSinkWriterFromURL(&HSTRING::from(path), None, &attrs).map_err(err(either("файл", "file")))?;

    // ~0,1 бита на точку: 1080p при 30 к/с — около 6 Мбит/с, чётко и не огромно.
    let bitrate = ((wu as u64 * hu as u64 * fps as u64) / 10).clamp(2_000_000, 24_000_000) as u32;
    let video = writer.AddStream(&video_type(&MFVideoFormat_H264, wu, hu, fps, Some(bitrate)).map_err(err(either("видео", "video")))?).map_err(err(either("видео: поток", "video: stream")))?;
    writer.SetInputMediaType(video, &video_type(&MFVideoFormat_RGB32, wu, hu, fps, None).map_err(err(either("видео: вход", "video: input")))?, None).map_err(err(either("видео: формат", "video: format")))?;

    // Звук — по желанию; если не вышло, пишем без него и говорим почему.
    let mut audio_note = String::new();
    let sound = if with_audio {
        match loopback() {
            Ok(lb) => {
                let stream = audio_type(&MFAudioFormat_AAC, lb.rate, 24_000)
                    .and_then(|t| writer.AddStream(&t))
                    .and_then(|s| audio_type(&MFAudioFormat_PCM, lb.rate, lb.rate * 4).and_then(|t| writer.SetInputMediaType(s, &t, None)).map(|_| s));
                match stream {
                    Ok(s) => Some((lb, s)),
                    Err(e) => {
                        audio_note = say!("звук: кодер {e}", "sound: encoder {e}");
                        None
                    }
                }
            }
            Err(e) => {
                audio_note = e;
                None
            }
        }
    } else {
        None
    };

    writer.BeginWriting().map_err(err(either("начало записи", "starting to write")))?;

    // Кадр — в DIB-секцию «снизу вверх»: именно так Media Foundation ждёт RGB32 по умолчанию.
    let screen = GetDC(None);
    let mem = CreateCompatibleDC(screen);
    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits = std::ptr::null_mut();
    let section = match CreateDIBSection(mem, &bmi, DIB_RGB_COLORS, &mut bits, None, 0) {
        Ok(b) if !bits.is_null() => b,
        _ => {
            let _ = DeleteDC(mem);
            ReleaseDC(None, screen);
            let _ = writer.Finalize();
            return Err(say!("кадр: память", "frame: memory"));
        }
    };
    let old = SelectObject(mem, section);
    let _ = ready.send(Ok(()));

    let frame_len = (w * h * 4) as usize;
    let frame_time = 10_000_000i64 / fps as i64;
    let start = Instant::now();
    let (mut frames, mut audio_frames, mut failure) = (0u32, 0u64, None::<String>);
    let mut pcm: Vec<i16> = Vec::new();
    let mut hotspot: (isize, i32, i32) = (0, 0, 0);
    while !stop.load(Ordering::Relaxed) {
        let t = start.elapsed().as_nanos() as i64 / 100;
        let _ = BitBlt(mem, 0, 0, w, h, screen, 0, 0, SRCCOPY | CAPTUREBLT);
        // Курсор поверх кадра — иначе на записи непонятно, куда нажимали.
        let mut ci = CURSORINFO { cbSize: std::mem::size_of::<CURSORINFO>() as u32, ..Default::default() };
        if GetCursorInfo(&mut ci).is_ok() && ci.flags.0 & CURSOR_SHOWING.0 != 0 && !ci.hCursor.is_invalid() {
            if hotspot.0 != ci.hCursor.0 as isize {
                let mut info = ICONINFO::default();
                if GetIconInfo(HICON(ci.hCursor.0), &mut info).is_ok() {
                    hotspot = (ci.hCursor.0 as isize, info.xHotspot as i32, info.yHotspot as i32);
                    let _ = DeleteObject(info.hbmColor);
                    let _ = DeleteObject(info.hbmMask);
                }
            }
            let _ = DrawIconEx(mem, ci.ptScreenPos.x - hotspot.1, ci.ptScreenPos.y - hotspot.2, HICON(ci.hCursor.0), 0, 0, 0, None, DI_NORMAL);
        }
        let _ = GdiFlush();
        let pixels = std::slice::from_raw_parts(bits as *const u8, frame_len);
        if let Err(e) = write(&writer, video, pixels, t, frame_time) {
            failure = Some(say!("кадр {frames}: {e}", "frame {frames}: {e}"));
            break;
        }
        frames += 1;

        if let Some((lb, stream)) = &sound {
            pcm.clear();
            let mut got = lb.drain(&mut pcm);
            // Тишина: петля ничего не отдаёт, пока ничего не играет — дописываем нули, чтобы звук не отставал от картинки.
            let expected = start.elapsed().as_secs_f64() * lb.rate as f64;
            let behind = expected - (audio_frames + got) as f64;
            if got == 0 && behind > lb.rate as f64 * 0.1 {
                let fill = (behind - lb.rate as f64 * 0.02) as u64;
                pcm.resize(fill as usize * 2, 0);
                got = fill;
            }
            if got > 0 {
                let bytes = std::slice::from_raw_parts(pcm.as_ptr() as *const u8, pcm.len() * 2);
                let at = audio_frames as i64 * 10_000_000 / lb.rate as i64;
                let duration = got as i64 * 10_000_000 / lb.rate as i64;
                if write(&writer, *stream, bytes, at, duration).is_ok() {
                    audio_frames += got;
                }
            }
        }

        // Следующий кадр — по часам, а не «через N мс»: так запись не уплывает.
        let next = Duration::from_nanos(frames as u64 * 1_000_000_000 / fps as u64);
        if let Some(wait) = next.checked_sub(start.elapsed()) {
            std::thread::sleep(wait.min(Duration::from_millis(200)));
        }
    }
    let secs = start.elapsed().as_secs_f64();
    SelectObject(mem, old);
    let _ = DeleteObject(section);
    let _ = DeleteDC(mem);
    ReleaseDC(None, screen);
    let finished = writer.Finalize().map_err(err(either("сохранение", "saving")));
    if let Some(f) = failure {
        return Err(f);
    }
    finished?;
    Ok(RecInfo { path: path.to_string(), secs, frames, width: wu, height: hu, audio: sound.is_some(), note: audio_note })
}
