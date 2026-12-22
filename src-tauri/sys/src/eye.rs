//! Живой перевод, часть Windows: снять кусок экрана, прочитать с него строки, узнать, чьё это окно.
use crate::live::Line;
use crate::Shot;
use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetDIBits, ReleaseDC, SelectObject, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, ROP_CODE, SRCCOPY,
};
use windows::Win32::UI::WindowsAndMessaging::{GetAncestor, GetWindowRect, IsIconic, WindowFromPoint, GA_ROOT};

/// Снять кусок экрана (координаты — пиксели экрана). `extra` — добавка к способу копирования (CAPTUREBLT): живому переводу
/// она не нужна — экран и так собран вместе с полупрозрачными окнами, а от неё при частых снимках мигает курсор.
pub(crate) fn grab(x: i32, y: i32, w: i32, h: i32, extra: u32) -> Option<Shot> {
    if w <= 0 || h <= 0 {
        return None;
    }
    unsafe {
        let screen = GetDC(None);
        let mem = CreateCompatibleDC(screen);
        let bitmap = CreateCompatibleBitmap(screen, w, h);
        let old = SelectObject(mem, bitmap);
        let copied = BitBlt(mem, 0, 0, w, h, screen, x, y, ROP_CODE(SRCCOPY.0 | extra)).is_ok();
        SelectObject(mem, old);
        let mut rgba = vec![0u8; (w as usize) * (h as usize) * 4];
        let mut bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h, // сверху вниз
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let lines = if copied { GetDIBits(screen, bitmap, 0, h as u32, Some(rgba.as_mut_ptr() as *mut _), &mut bmi, DIB_RGB_COLORS) } else { 0 };
        let _ = DeleteObject(bitmap);
        let _ = DeleteDC(mem);
        ReleaseDC(None, screen);
        if lines == 0 {
            return None;
        }
        for p in rgba.chunks_exact_mut(4) {
            p.swap(0, 2); // BGRA → RGBA
            p[3] = 255;
        }
        Some(Shot { w: w as u32, h: h as u32, rgba })
    }
}

/// Снять кусок экрана для живого перевода.
pub fn region_grab(x: i32, y: i32, w: i32, h: i32) -> Option<Shot> {
    grab(x, y, w, h, 0)
}

/// Главное окно программы под точкой экрана. Окна Saar, сквозь которые проходят клики, Windows здесь пропускает.
pub fn window_at(x: i32, y: i32) -> isize {
    unsafe {
        let hwnd = WindowFromPoint(POINT { x, y });
        if hwnd.0.is_null() {
            return 0;
        }
        GetAncestor(hwnd, GA_ROOT).0 as isize
    }
}

/// Где окно: левый верхний угол. Свёрнутого и закрытого — нигде.
pub fn window_corner(hwnd: isize) -> Option<(i32, i32)> {
    let mut r = RECT::default();
    unsafe {
        let hwnd = HWND(hwnd as _);
        if IsIconic(hwnd).as_bool() {
            return None;
        }
        GetWindowRect(hwnd, &mut r).ok()?;
    }
    Some((r.left, r.top))
}

/// Все языки распознавания, что стоят в Windows (сначала языки пользователя), — не больше четырёх.
pub(crate) fn engines() -> Vec<(OcrEngine, String)> {
    let mut engines: Vec<(OcrEngine, String)> = Vec::new();
    let mut add = |engine: OcrEngine| {
        let tag = engine.RecognizerLanguage().and_then(|l| l.LanguageTag()).map(|t| t.to_string()).unwrap_or_default();
        if engines.len() < 4 && !engines.iter().any(|(_, t)| *t == tag) {
            engines.push((engine, tag));
        }
    };
    if let Ok(engine) = OcrEngine::TryCreateFromUserProfileLanguages() {
        add(engine);
    }
    if let Ok(langs) = OcrEngine::AvailableRecognizerLanguages() {
        for i in 0..langs.Size().unwrap_or(0) {
            if let Some(engine) = langs.GetAt(i).ok().and_then(|lang| OcrEngine::TryCreateFromLanguage(&lang).ok()) {
                add(engine);
            }
        }
    }
    engines
}

/// Картинка в том виде, в каком её берёт распознаватель Windows.
pub(crate) fn bitmap_of(shot: &Shot) -> Option<SoftwareBitmap> {
    let mut bgra = shot.rgba.clone();
    for p in bgra.chunks_exact_mut(4) {
        p.swap(0, 2);
    }
    let writer = DataWriter::new().ok()?;
    writer.WriteBytes(&bgra).ok()?;
    let buffer = writer.DetachBuffer().ok()?;
    SoftwareBitmap::CreateCopyFromBuffer(&buffer, BitmapPixelFormat::Bgra8, shot.w as i32, shot.h as i32).ok()
}

/// Прочитать строки вместе с их местом; `k` — во сколько раз картинку увеличили перед чтением.
pub(crate) fn lines_of(engine: &OcrEngine, bitmap: &SoftwareBitmap, k: f32) -> Vec<Line> {
    let Ok(found) = engine.RecognizeAsync(bitmap).and_then(|r| r.get()).and_then(|r| r.Lines()) else { return Vec::new() };
    let mut out = Vec::new();
    for line in found {
        let (Ok(text), Ok(words)) = (line.Text(), line.Words()) else { continue };
        let (mut left, mut top, mut right, mut bottom) = (f32::MAX, f32::MAX, 0f32, 0f32);
        for r in words.into_iter().filter_map(|w| w.BoundingRect().ok()) {
            (left, top, right, bottom) = (left.min(r.X), top.min(r.Y), right.max(r.X + r.Width), bottom.max(r.Y + r.Height));
        }
        if right > left {
            out.push(Line { text: text.to_string(), x: left / k, y: top / k, w: (right - left) / k, h: (bottom - top) / k });
        }
    }
    out
}

/// Мелкому тексту распознаватель рад вдвое крупнее; большой снимок и так разборчив (и вдвое больший он не возьмёт).
pub(crate) fn bigger(shot: &Shot) -> Option<Shot> {
    (shot.w < 1400 && shot.h < 900).then(|| shot.doubled())
}

/// Читает одно и то же место много раз. Язык выбирает по первым прочтениям, дальше читает только на нём — втрое быстрее.
pub struct Reader {
    engines: Vec<(OcrEngine, String)>,
    score: Vec<i64>,
    reads: u32,
}

impl Reader {
    pub fn new() -> Reader {
        let engines = engines();
        Reader { score: vec![0; engines.len()], engines, reads: 0 }
    }

    /// Строки сверху вниз и язык распознавания («en-US»).
    pub fn read(&mut self, shot: &Shot) -> (Vec<Line>, String) {
        let big = bigger(shot);
        let k = if big.is_some() { 2.0 } else { 1.0 };
        let Some(bitmap) = bitmap_of(big.as_ref().unwrap_or(shot)) else { return Default::default() };
        let worth = |lines: &[Line]| lines.iter().map(|l| crate::ocr_score(&l.text)).sum::<i64>();
        if self.reads >= 3 {
            let best = (0..self.score.len()).max_by_key(|i| self.score[*i]).unwrap_or(0);
            if let Some((engine, tag)) = self.engines.get(best) {
                let lines = lines_of(engine, &bitmap, k);
                if worth(&lines) >= 0 {
                    return (lines, tag.clone());
                }
            }
            // Вышла каша — язык на этом месте сменился: выбираем заново.
            self.score.iter_mut().for_each(|s| *s = 0);
            self.reads = 0;
        }
        let mut best: Option<(i64, Vec<Line>, String)> = None;
        for (i, (engine, tag)) in self.engines.iter().enumerate() {
            let lines = lines_of(engine, &bitmap, k);
            let score = worth(&lines);
            self.score[i] += score;
            if best.as_ref().map_or(true, |(top, _, _)| score > *top) {
                best = Some((score, lines, tag.clone()));
            }
        }
        let (score, lines, tag) = best.unwrap_or_default();
        self.reads += u32::from(score > 0);
        (lines, tag)
    }
}

impl Default for Reader {
    fn default() -> Self {
        Self::new()
    }
}
