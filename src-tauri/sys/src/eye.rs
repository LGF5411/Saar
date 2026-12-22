//! Живой перевод, часть Windows: снять кусок экрана, прочитать с него строки, узнать, чьё это окно.
use crate::live::{upright, Line, Mark};
use crate::look::{bright, looked, resized, Look};
use crate::pick::{Judge, Seen};
use crate::Shot;
use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetDIBits, ReleaseDC, SelectObject, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, ROP_CODE, SRCCOPY,
};
use windows::Win32::UI::WindowsAndMessaging::{GetAncestor, GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindow, WindowFromPoint, GA_ROOT};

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

/// Чьё окно — название программы: «Google Chrome», «Terraria».
pub fn window_app(hwnd: isize) -> Option<String> {
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(HWND(hwnd as _), Some(&mut pid)) };
    crate::win::process_path(pid).map(|path| crate::app_name(&path))
}

/// Окно ещё есть (программу не закрыли).
pub fn window_alive(hwnd: isize) -> bool {
    unsafe { IsWindow(HWND(hwnd as _)).as_bool() }
}

/// Окно самого Saar.
pub fn window_ours(hwnd: isize) -> bool {
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(HWND(hwnd as _), Some(&mut pid)) };
    pid == std::process::id()
}

/// Где окно: левый верхний угол, ширина и высота. Свёрнутого и закрытого — нигде.
pub fn window_box(hwnd: isize) -> Option<[i32; 4]> {
    let mut r = RECT::default();
    unsafe {
        let hwnd = HWND(hwnd as _);
        if IsIconic(hwnd).as_bool() {
            return None;
        }
        GetWindowRect(hwnd, &mut r).ok()?;
    }
    Some([r.left, r.top, r.right - r.left, r.bottom - r.top])
}

/// Все языки распознавания, что стоят в Windows (сначала языки пользователя), — не больше четырёх.
pub(crate) fn engines() -> Vec<(OcrEngine, String)> {
    let mut engines: Vec<(OcrEngine, String)> = Vec::new();
    // Для проверки: будто в Windows есть распознавание только этого языка.
    let only = std::env::var("SAAR_OCR_TEST").unwrap_or_default();
    let mut add = |engine: OcrEngine| {
        let tag = engine.RecognizerLanguage().and_then(|l| l.LanguageTag()).map(|t| t.to_string()).unwrap_or_default();
        if engines.len() < 4 && tag.starts_with(&only) && !engines.iter().any(|(_, t)| *t == tag) {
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

/// На каких языках Windows умеет читать текст с экрана («ru», «en-US»).
pub fn read_langs() -> Vec<String> {
    engines().into_iter().map(|(_, tag)| tag).collect()
}

/// Поставить в Windows чтение английского: это часть самой Windows, она скачивает её с серверов Microsoft.
/// Нужны права администратора. Возвращает код DISM: 0 — готово.
pub fn add_english_reading() -> u32 {
    use std::os::windows::process::CommandExt;
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
    let parts = ["Basic", "OCR"].map(|part| format!("/CapabilityName:Language.{part}~~~en-US~0.0.1.0"));
    std::process::Command::new(format!("{root}\\System32\\dism.exe"))
        .args(["/Online", "/Add-Capability"])
        .args(parts)
        .args(["/Quiet", "/NoRestart"])
        .creation_flags(0x0800_0000)      // без окна консоли
        .status()
        .ok()
        .and_then(|s| s.code())
        .map_or(1, |code| code as u32)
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
    let Ok(result) = engine.RecognizeAsync(bitmap).and_then(|r| r.get()) else { return Vec::new() };
    let Ok(found) = result.Lines() else { return Vec::new() };
    let angle = result.TextAngle().and_then(|a| a.Value()).unwrap_or(0.0);
    let size = (bitmap.PixelWidth().unwrap_or(0) as u32, bitmap.PixelHeight().unwrap_or(0) as u32);
    let mut out = Vec::new();
    for line in found {
        let (Ok(text), Ok(words)) = (line.Text(), line.Words()) else { continue };
        let (mut left, mut top, mut right, mut bottom) = (f32::MAX, f32::MAX, 0f32, 0f32);
        for r in words.into_iter().filter_map(|w| w.BoundingRect().ok()) {
            (left, top, right, bottom) = (left.min(r.X), top.min(r.Y), right.max(r.X + r.Width), bottom.max(r.Y + r.Height));
        }
        if right > left {
            let (w, h) = (right - left, bottom - top);
            let (x, y) = upright(left + w / 2.0, top + h / 2.0, size, angle);
            out.push(Line { text: text.to_string(), x: (x - w / 2.0) / k, y: (y - h / 2.0) / k, w: w / k, h: h / k });
        }
    }
    out
}

/// Какими способами смотреть на место — от самого полезного (на опыте) к запасным: вид снимка и во сколько раз крупнее.
const WAYS: [(Look, f32); 5] = [(Look::Plain, 2.0), (Look::Light(3), 1.0), (Look::Light(5), 2.0), (Look::Dark(5), 2.0), (Look::Light(5), 1.0)];

/// Прочитать снимок нужным языком и способом; картинка для каждого способа готовится один раз.
fn see<'a>(engines: &'a [OcrEngine], shot: &'a Shot) -> impl FnMut(usize, usize) -> Vec<Line> + 'a {
    let mut ready: [Option<Option<SoftwareBitmap>>; WAYS.len()] = Default::default();
    move |lang, way| {
        let (look, k) = WAYS[way];
        // Большое место крупнее не делаем: буквы в нём и так большие. Способы, которые от этого стали одинаковыми, — один раз.
        let big = shot.w >= 1400 || shot.h >= 900;
        if big && WAYS[..way].iter().any(|(earlier, _)| *earlier == look) {
            return Vec::new();
        }
        let k = if big { 1.0 } else { k };
        let bitmap = ready[way].get_or_insert_with(|| {
            // Обычный снимок распознавателю понятнее, когда увеличен кубиками, а выделенные черты — плавно.
            bitmap_of(&match look {
                Look::Plain if k == 2.0 => shot.doubled(),
                _ if k == 1.0 => looked(shot, look),
                _ => resized(&looked(shot, look), k),
            })
        });
        bitmap.as_ref().map_or_else(Vec::new, |b| lines_of(&engines[lang], b, k))
    }
}

/// Читает одно и то же место много раз.
pub struct Reader {
    engines: Vec<OcrEngine>,
    judge: Judge,
}

impl Reader {
    pub fn new() -> Reader {
        let (engines, langs): (Vec<_>, Vec<_>) = engines().into_iter().unzip();
        Reader { engines, judge: Judge::new(langs, WAYS.len()) }
    }

    pub fn read(&mut self, shot: &Shot) -> Seen {
        let see = see(&self.engines, shot);
        self.judge.read(see)
    }

    /// Один снимок (перевод с экрана), а не слежение за местом.
    pub fn once(&self, shot: &Shot) -> Seen {
        // На странице буквы тёмные: их и ищем вторым взглядом, а не светлые черты.
        let order: [usize; WAYS.len()] = if bright(shot) { [0, 3, 1, 2, 4] } else { [0, 1, 2, 3, 4] };
        let mut see = see(&self.engines, shot);
        self.judge.once(|lang, way| see(lang, order[way]))
    }

    pub fn ways(&self) -> &[usize] {
        self.judge.ways()
    }

    /// Где на большом снимке (целое окно) эта реплика. Смотрим тем же языком и теми же способами, что на прежнем месте.
    pub fn find(&self, shot: &Shot, said: &str) -> Option<Mark> {
        let engine = self.engines.get(self.judge.lang())?;
        self.judge.ways().iter().take(2).find_map(|way| {
            let bitmap = bitmap_of(&looked(shot, WAYS[*way].0))?;
            let mut lines = lines_of(engine, &bitmap, 1.0);
            self.judge.fix(&mut lines);
            crate::live::find(&lines, said)
        })
    }
}

/// Опыты на настоящей Windows (запускаются отдельно): какой вид снимка распознаватель читает лучше и что выходит с живого экрана.
#[cfg(test)]
mod lab {
    use super::*;

    fn load(path: &std::path::Path) -> Shot {
        let mut reader = png::Decoder::new(std::fs::File::open(path).unwrap()).read_info().unwrap();
        let mut buf = vec![0; reader.output_buffer_size()];
        let info = reader.next_frame(&mut buf).unwrap();
        let rgba = match info.color_type {
            png::ColorType::Rgb => buf[..info.buffer_size()].chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
            _ => buf[..info.buffer_size()].to_vec(),
        };
        Shot { w: info.width, h: info.height, rgba }
    }

    /// Доля неверных букв, %.
    fn wrong(truth: &str, read: &str) -> f32 {
        let plain = |t: &str| t.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<Vec<_>>();
        let (a, b) = (plain(truth), plain(read));
        let mut row: Vec<usize> = (0..=b.len()).collect();
        for (i, ca) in a.iter().enumerate() {
            let mut last = row[0];
            row[0] = i + 1;
            for (j, cb) in b.iter().enumerate() {
                let next = (last + usize::from(ca != cb)).min(row[j] + 1).min(row[j + 1] + 1);
                last = std::mem::replace(&mut row[j + 1], next);
            }
        }
        row[b.len()] as f32 * 100.0 / a.len().max(1) as f32
    }

    #[test]
    #[ignore]
    fn looks() {
        crate::init_thread();
        println!("наибольший снимок для распознавания: {:?}; языки: {:?}", OcrEngine::MaxImageDimension(), engines().iter().map(|(_, t)| t.clone()).collect::<Vec<_>>());
        let engine = &engines()[0].0;
        let mut files: Vec<_> = std::fs::read_dir(std::env::var("LAB_IMG").unwrap()).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "png")).collect();
        files.sort();
        type Make = Box<dyn Fn(&Shot) -> Shot>;
        let ways: Vec<(&str, f32, Make)> = vec![
            ("как есть", 1.0, Box::new(|s| looked(s, Look::Plain))),
            ("кубиками ×2", 2.0, Box::new(|s| s.doubled())),
            ("плавно ×1.5", 1.5, Box::new(|s| resized(s, 1.5))),
            ("плавно ×2", 2.0, Box::new(|s| resized(s, 2.0))),
            ("плавно ×3", 3.0, Box::new(|s| if s.w > 800 { looked(s, Look::Plain) } else { resized(s, 3.0) })),
            ("черты 3", 1.0, Box::new(|s| looked(s, Look::Light(3)))),
            ("черты 5", 1.0, Box::new(|s| looked(s, Look::Light(5)))),
            ("черты 8", 1.0, Box::new(|s| looked(s, Look::Light(8)))),
            ("черты 5 ×2", 2.0, Box::new(|s| resized(&looked(s, Look::Light(5)), 2.0))),
            ("черты 5 ×1.5", 1.5, Box::new(|s| resized(&looked(s, Look::Light(5)), 1.5))),
            ("тёмные 5", 1.0, Box::new(|s| looked(s, Look::Dark(5)))),
            ("тёмные 5 ×2", 2.0, Box::new(|s| resized(&looked(s, Look::Dark(5)), 2.0))),
        ];
        let mut groups: std::collections::BTreeMap<String, Vec<(f32, f32, i64)>> = Default::default();
        for file in &files {
            let name = file.file_stem().unwrap().to_string_lossy().to_string();
            let group = name.rsplit_once('-').unwrap().0.to_string();
            let truth = std::fs::read_to_string(file.with_extension("txt")).unwrap();
            let shot = load(file);
            for (i, (way, k, make)) in ways.iter().enumerate() {
                let t = std::time::Instant::now();
                let Some(bitmap) = bitmap_of(&make(&shot)) else { continue };
                let text = lines_of(engine, &bitmap, *k).iter().map(|l| l.text.clone()).collect::<Vec<_>>().join("\n");
                let ms = t.elapsed().as_secs_f32() * 1000.0;
                let bad = wrong(&truth, &text);
                let row = groups.entry(group.clone()).or_insert_with(|| vec![(0.0, 0.0, 0); ways.len()]);
                row[i] = (row[i].0 + bad, row[i].1 + ms, row[i].2 + crate::ocr_score(&text));
                println!("{name} | {way} | {bad:.0}% | {ms:.0} мс | {}", text.replace('\n', " / "));
            }
        }
        println!("\n=== ошибок в буквах, % (мс, правдоподобность) ===");
        for (i, (way, _, _)) in ways.iter().enumerate() {
            let all = groups.values().map(|row| row[i].0).sum::<f32>() / files.len() as f32;
            let cells = groups.iter().map(|(g, row)| { let n = files.iter().filter(|f| f.file_stem().unwrap().to_string_lossy().rsplit_once('-').unwrap().0 == g).count() as f32; format!("{g} {:.0} ({:.0}, {})", row[i].0 / n, row[i].1 / n, row[i].2) }).collect::<Vec<_>>().join(" · ");
            println!("{way}: в среднем {all:.1} | {cells}");
        }
    }

    fn clock() -> u64 {
        let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        ((t.wHour as u64 * 60 + t.wMinute as u64) * 60 + t.wSecond as u64) * 1000 + t.wMilliseconds as u64
    }

    /// Следить за местом на экране, как это делает живой перевод: LAB_RECT=x,y,w,h, LAB_SECS.
    #[test]
    #[ignore]
    fn watch() {
        crate::init_thread();
        let r: Vec<i32> = std::env::var("LAB_RECT").unwrap().split(',').map(|v| v.trim().parse().unwrap()).collect();
        let secs: u64 = std::env::var("LAB_SECS").ok().and_then(|s| s.parse().ok()).unwrap_or(20);
        let (mut reader, mut watch, mut last) = (Reader::new(), crate::live::Watch::default(), Vec::new());
        let started = std::time::Instant::now();
        let (mut grabs, mut reads, mut grab_ms, mut read_ms) = (0u32, 0u32, 0f32, 0f32);
        while started.elapsed().as_secs() < secs {
            let t = std::time::Instant::now();
            let shot = region_grab(r[0], r[1], r[2], r[3]).expect("снимок");
            grab_ms += t.elapsed().as_secs_f32() * 1000.0;
            grabs += 1;
            if grabs == 6 {
                std::fs::write(std::env::var("LAB_SHOT").unwrap_or("watch.png".into()), shot.png().unwrap()).unwrap();
            }
            let print = crate::live::print_of(shot.w, shot.h, &shot.rgba);
            if watch.busy() || crate::live::moved(&print, &last) {
                last = print;
                let t = std::time::Instant::now();
                let Seen { lines, lang, clear } = reader.read(&shot);
                read_ms += t.elapsed().as_secs_f32() * 1000.0;
                reads += 1;
                let text = crate::live::tidy(&crate::live::join(&lines));
                let ms = started.elapsed().as_millis() as u64;
                if let Some(say) = watch.read(ms, &text, clear) {
                    // Миллисекунды от начала суток — те же часы, что у «фильма» (.github/film.cs): видно, через сколько дошло.
                    println!("{} [{lang}] {say:?}", clock());
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(if watch.busy() { 140 } else { 300 }));
        }
        println!("снимков {grabs} по {:.1} мс, чтений {reads} по {:.1} мс", grab_ms / grabs as f32, read_ms / reads.max(1) as f32);
    }
}
