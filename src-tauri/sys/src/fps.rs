//! Счётчик кадров для игровой строки: разбор CSV, который Intel PresentMon печатает по строке на кадр.
//! Здесь только чистая логика (проверяется тестами и на Linux); сам PresentMon запускает приложение.
//! Колонки ищутся по названию: у разных версий PresentMon их набор и порядок различаются.
use serde::Serialize;
use std::collections::VecDeque;
use std::time::Duration;

/// Столько PresentMon копит кадры между чтениями.
const PAUSE: Duration = Duration::from_millis(100);

/// Вывод PresentMon — пачками целых строк, до самого конца. Он отдаёт каждый кадр отдельно, и чтение «как только есть» будило Saar
/// на каждый: в CS2 это 250 раз в секунду, больше, чем всё остальное вместе. Поэтому забираем всё, что набралось, и ждём.
pub fn in_batches(mut out: impl std::io::Read, mut batch: impl FnMut(&str)) {
    // Канал вмещает столько же. Полный остановил бы PresentMon, так что при тысячах кадров в секунду читаем чаще.
    let mut buf = vec![0u8; 64 * 1024];
    let mut len = 0;
    while let Ok(n @ 1..) = out.read(&mut buf[len..]) {
        len += n;
        // Недописанная строка ждёт следующего раза (длиннее всего буфера строк не бывает, но застрять на такой нельзя).
        let end = buf[..len].iter().rposition(|b| *b == b'\n').map_or(if len == buf.len() { len } else { 0 }, |i| i + 1);
        batch(&String::from_utf8_lossy(&buf[..end]));
        buf.copy_within(end..len, 0);
        len -= end;
        std::thread::sleep(if n < buf.len() / 4 { PAUSE } else { PAUSE / 10 });
    }
    batch(&String::from_utf8_lossy(&buf[..len]));
}

/// Что показывают игровая строка и вкладка «Игра».
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct FpsNow {
    /// Кадров в секунду за последнюю секунду.
    pub fps: f32,
    /// «1 % low»: средний FPS самого медленного 1 % кадров за последние 20 секунд; 0 — пока мало кадров.
    pub low: f32,
    /// Среднее время кадра за последнюю секунду, мс.
    pub frame_ms: f32,
    /// Задержка, мс (см. latency).
    pub latency_ms: Option<f32>,
    /// Какая это задержка: "pc" — PC Latency (игры с Reflex), "input" — от нажатия или движения мыши
    /// до кадра на экране, "display" — от начала кадра до экрана (когда ввода не было).
    pub latency: String,
    /// Как кадры попадают на экран: «Hardware: Independent Flip» — напрямую, «Composed: Flip» — через DWM.
    pub mode: String,
    /// Кадров за последнюю секунду.
    pub frames: u32,
    /// Всего кадров с начала — по нему видно, что игра перестала рисовать (пауза, загрузка).
    pub total: u64,
}

#[derive(Clone, Copy, Debug)]
struct Frame {
    /// Время начала кадра, мс.
    t: f64,
    /// Время от прошлого кадра, мс.
    between: f32,
    pcl: Option<f32>,
    input: Option<f32>,
    display: Option<f32>,
}

/// Номера колонок в CSV.
#[derive(Clone, Debug, Default)]
struct Cols {
    count: usize,
    between: usize,
    time: Option<usize>,
    /// Время в секундах (PresentMon 1.x: TimeInSeconds), а не в миллисекундах (2.6: TimeInMs).
    seconds: bool,
    pcl: Option<usize>,
    input: Option<usize>,
    click: Option<usize>,
    display: Option<usize>,
    mode: Option<usize>,
    /// Сколько из времени кадра работал процессор и сколько — видеокарта (для «Разбора игры»).
    cpu: Option<usize>,
    gpu: Option<usize>,
}

/// Кадры за последние 20 секунд и разбор новых строк.
pub struct FrameLog {
    cols: Cols,
    frames: VecDeque<Frame>,
    /// Часы, если в CSV нет колонки времени: сумма интервалов между кадрами.
    clock: f64,
    mode: String,
    total: u64,
    tally: Tally,
}

/// Все кадры игры вместе: сколько каких и чего они ждали. Складываются — игру сворачивали, а счёт один.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Сколько кадров какой длины, шаг 0,1 мс; в последней ячейке — все, что дольше.
    bins: Vec<u32>,
    frames: u64,
    ms: f64,
    /// Сумма длинных кадров из последней ячейки, мс.
    long_ms: f64,
    /// Кадры, о которых известно, кто их держал: видеокарта или процессор.
    known: u64,
    by_gpu: u64,
    by_cpu: u64,
    /// Кадры, показанные через рабочий стол Windows, а не напрямую, и все, о которых это известно.
    composed: u64,
    shown: u64,
}

/// Шаг и число ячеек: до 250 мс.
const BIN_MS: f64 = 0.1;
const BINS: usize = 2501;
/// Дольше секунды — это пауза или загрузка, а не кадр.
const PAUSE_MS: f64 = 1000.0;
/// Кто был занят такую долю кадра, тот его и держал.
const BUSY: f32 = 0.9;

impl Tally {
    fn push(&mut self, between: f32, cpu: Option<f32>, gpu: Option<f32>, mode: &str) {
        let ms = between as f64;
        if ms > PAUSE_MS {
            return;
        }
        if self.bins.is_empty() {
            self.bins = vec![0; BINS];
        }
        let bin = ((ms / BIN_MS) as usize).min(BINS - 1);
        self.bins[bin] += 1;
        if bin == BINS - 1 {
            self.long_ms += ms;
        }
        self.frames += 1;
        self.ms += ms;
        if let Some(gpu) = gpu {
            self.known += 1;
            if gpu >= between * BUSY {
                self.by_gpu += 1;
            } else if cpu.is_some_and(|cpu| cpu >= between * BUSY) {
                self.by_cpu += 1;
            }
        }
        if !mode.is_empty() {
            self.shown += 1;
            self.composed += mode.starts_with("Composed") as u64;
        }
    }

    pub fn add(&mut self, other: &Tally) {
        if self.bins.is_empty() {
            self.bins = other.bins.clone();
        } else {
            self.bins.iter_mut().zip(&other.bins).for_each(|(a, b)| *a += b);
        }
        self.frames += other.frames;
        self.ms += other.ms;
        self.long_ms += other.long_ms;
        self.known += other.known;
        self.by_gpu += other.by_gpu;
        self.by_cpu += other.by_cpu;
        self.composed += other.composed;
        self.shown += other.shown;
    }

    pub fn frames(&self) -> u64 {
        self.frames
    }

    pub fn fps(&self) -> f32 {
        if self.ms > 0.0 { (1000.0 * self.frames as f64 / self.ms) as f32 } else { 0.0 }
    }

    /// «1 % low» за всю игру: средний FPS самого медленного 1 % кадров. Меньше тысячи кадров — рано судить.
    pub fn low(&self) -> f32 {
        if self.frames < 1000 {
            return 0.0;
        }
        let want = self.frames.div_ceil(100);
        let (mut left, mut ms) = (want, 0.0);
        for (i, n) in self.bins.iter().enumerate().rev().filter(|(_, n)| **n > 0) {
            let each = if i == BINS - 1 { self.long_ms / *n as f64 } else { (i as f64 + 0.5) * BIN_MS };
            let take = left.min(*n as u64);
            ms += each * take as f64;
            left -= take;
            if left == 0 {
                break;
            }
        }
        (1000.0 * want as f64 / ms) as f32
    }

    /// Какая доля кадров почти одинаковой длины (±8 % от обычной): ровный строй — это ограничитель или V-Sync.
    fn steady(&self) -> f32 {
        let (mut seen, mut mid) = (0u64, 0.0);
        for (i, n) in self.bins.iter().enumerate() {
            seen += *n as u64;
            if seen * 2 >= self.frames.max(1) {
                mid = (i as f64 + 0.5) * BIN_MS;
                break;
            }
        }
        let near = self.bins.iter().enumerate().filter(|(i, _)| ((*i as f64 + 0.5) * BIN_MS - mid).abs() <= (mid * 0.08).max(BIN_MS)).map(|(_, n)| *n as u64).sum::<u64>();
        near as f32 / self.frames.max(1) as f32
    }

    /// Во что упиралась игра: gpu — видеокарта, cpu — процессор, cap — ограничитель или V-Sync, mix — по очереди;
    /// пусто — по кадрам не видно.
    pub fn limit(&self) -> &'static str {
        if self.known < 1000 {
            return "";
        }
        let share = |n: u64| n as f32 / self.known as f32;
        match (share(self.by_gpu), share(self.by_cpu)) {
            (gpu, _) if gpu >= 0.5 => "gpu",
            _ if self.steady() >= 0.7 => "cap",
            (_, cpu) if cpu >= 0.5 => "cpu",
            (gpu, cpu) if gpu + cpu >= 0.5 => "mix",
            _ => "",
        }
    }

    /// Большую часть времени игра шла через рабочий стол — так бывает в окне.
    pub fn composed(&self) -> bool {
        self.shown > 0 && self.composed * 2 > self.shown
    }
}

const KEEP_MS: f64 = 20_000.0;

/// Название колонки без регистра, кавычек и приставки «Ms»: «MsBetweenPresents» → «betweenpresents».
fn norm(header: &str) -> String {
    let h = header.trim().trim_matches('"').to_ascii_lowercase();
    match h.strip_prefix("ms") {
        Some(rest) if !rest.is_empty() => rest.to_string(),
        _ => h,
    }
}

/// Число из ячейки; «NA», пусто, ноль и мусор — нет значения.
fn num(cell: Option<&&str>) -> Option<f32> {
    let v: f32 = cell?.trim().parse().ok()?;
    (v.is_finite() && v > 0.0).then_some(v)
}

impl FrameLog {
    /// Строка заголовка CSV → разборщик. До заголовка PresentMon может печатать предупреждения — для них None.
    pub fn from_header(line: &str) -> Option<Self> {
        let names: Vec<String> = line.split(',').map(norm).collect();
        let find = |want: &[&str]| names.iter().position(|n| want.contains(&n.as_str()));
        // Интервал между кадрами: MsBetweenPresents (1.x и 2.6); у 2.0–2.4 с метриками v2 — FrameTime.
        let between = find(&["betweenpresents"]).or_else(|| find(&["betweenappstart"])).or_else(|| find(&["frametime"]))?;
        // Время кадра: 2.6 по умолчанию пишет TimeInMs и CPUStartTimeInMs, 1.x — TimeInSeconds, 2.0–2.4 — CPUStartTime (мс).
        let (time, seconds) = [
            ("timeinms", false),
            ("cpustarttimeinms", false),
            ("cpustarttime", false),
            ("cpustartqpctime", false),
            ("timeinseconds", true),
            ("cpustarttimeinseconds", true),
        ]
        .iter()
        .find_map(|(name, seconds)| find(&[name]).map(|i| (Some(i), *seconds)))
        .unwrap_or((None, false));
        let cols = Cols {
            count: names.len(),
            between,
            time,
            seconds,
            pcl: find(&["pclatency"]),
            input: find(&["allinputtophotonlatency"]),
            click: find(&["clicktophotonlatency"]),
            display: find(&["displaylatency"]).or_else(|| find(&["untildisplayed"])),
            mode: find(&["presentmode"]),
            cpu: find(&["cpubusy"]),
            gpu: find(&["gpubusy"]),
        };
        Some(FrameLog { cols, frames: VecDeque::new(), clock: 0.0, mode: String::new(), total: 0, tally: Tally::default() })
    }

    /// Все кадры с начала (или с прошлого раза) — для «Разбора игры».
    pub fn take_tally(&mut self) -> Tally {
        std::mem::take(&mut self.tally)
    }

    /// Строка данных — один кадр. Битые строки пропускаются.
    pub fn push(&mut self, line: &str) {
        let cells: Vec<&str> = line.split(',').collect();
        if cells.len() < self.cols.count {
            return;
        }
        let Some(between) = num(cells.get(self.cols.between)) else { return };
        let t = match self.cols.time.and_then(|i| cells.get(i)).and_then(|c| c.trim().parse::<f64>().ok()) {
            Some(v) if v.is_finite() => if self.cols.seconds { v * 1000.0 } else { v },
            _ => self.clock + between as f64,
        };
        self.clock = t;
        let input = num(self.cols.input.and_then(|i| cells.get(i))).or_else(|| num(self.cols.click.and_then(|i| cells.get(i))));
        let frame = Frame {
            t,
            between,
            pcl: num(self.cols.pcl.and_then(|i| cells.get(i))),
            input,
            display: num(self.cols.display.and_then(|i| cells.get(i))),
        };
        if let Some(mode) = self.cols.mode.and_then(|i| cells.get(i)) {
            let mode = mode.trim();
            if !mode.is_empty() && mode != "NA" && mode != self.mode {
                self.mode = mode.to_string();
            }
        }
        // Здесь ноль — тоже ответ: видеокарта в этом кадре не работала.
        let busy = |col: Option<usize>| cells.get(col?)?.trim().parse::<f32>().ok().filter(|v| v.is_finite());
        self.tally.push(between, busy(self.cols.cpu), busy(self.cols.gpu), &self.mode);
        self.frames.push_back(frame);
        self.total += 1;
        while self.frames.front().is_some_and(|f| f.t < t - KEEP_MS) {
            self.frames.pop_front();
        }
    }

    /// Показания на сейчас.
    pub fn now(&self) -> FpsNow {
        let Some(last) = self.frames.back() else {
            return FpsNow { total: self.total, ..Default::default() };
        };
        let within = |ms: f64| self.frames.iter().rev().take_while(move |f| f.t > last.t - ms);
        let (n, sum) = within(1000.0).fold((0u32, 0f32), |(n, s), f| (n + 1, s + f.between));
        let fps = if sum > 0.0 { 1000.0 * n as f32 / sum } else { 0.0 };
        let frame_ms = if n > 0 { sum / n as f32 } else { 0.0 };
        // «1 % low»: средний FPS самого медленного 1 % кадров за 20 секунд (так считают обзорщики железа:
        // видно рывки, которых не видно в среднем). Меньше 50 кадров — рано судить.
        let low = if self.frames.len() >= 50 {
            let mut times: Vec<f32> = self.frames.iter().map(|f| f.between).collect();
            let k = ((times.len() as f32 * 0.01).ceil() as usize).max(1);
            times.select_nth_unstable_by(k - 1, |a, b| b.total_cmp(a));
            let slow = times[..k].iter().sum::<f32>() / k as f32;
            if slow > 0.0 { 1000.0 / slow } else { 0.0 }
        } else {
            0.0
        };
        let mean = |values: Vec<f32>| (!values.is_empty()).then(|| values.iter().sum::<f32>() / values.len() as f32);
        let (latency_ms, latency) = if let Some(v) = mean(within(2000.0).filter_map(|f| f.pcl).collect()) {
            (Some(v), "pc")
        } else if let Some(v) = mean(within(3000.0).filter_map(|f| f.input).collect()) {
            (Some(v), "input")
        } else if let Some(v) = mean(within(1000.0).filter_map(|f| f.display).collect()) {
            (Some(v), "display")
        } else {
            (None, "")
        };
        FpsNow { fps, low, frame_ms, latency_ms, latency: latency.to_string(), mode: self.mode.clone(), frames: n, total: self.total }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Заголовок консольного PresentMon 2.6.0 с параметрами, с которыми его запускает Saar
    /// (CsvOutput.cpp: WriteCsvHeader<FrameMetrics>, время по умолчанию — в миллисекундах).
    const PM26: &str = "Application,ProcessID,SwapChainAddress,PresentRuntime,SyncInterval,PresentFlags,AllowsTearing,PresentMode,TimeInMs,MsBetweenSimulationStart,MsBetweenPresents,MsBetweenDisplayChange,MsInPresentAPI,MsRenderPresentLatency,MsUntilDisplayed,CPUStartTimeInMs,MsBetweenAppStart,MsCPUBusy,MsCPUWait,MsGPULatency,MsGPUTime,MsGPUBusy,MsGPUWait,MsAnimationError,AnimationTime,MsFlipDelay,MsAllInputToPhotonLatency,MsClickToPhotonLatency";

    /// Вывод, который приходит кусками; считает, сколько раз его читали.
    struct Pieces(std::collections::VecDeque<Vec<u8>>, std::rc::Rc<std::cell::Cell<u32>>);
    impl std::io::Read for Pieces {
        fn read(&mut self, to: &mut [u8]) -> std::io::Result<usize> {
            self.1.set(self.1.get() + 1);
            let Some(piece) = self.0.front_mut() else { return Ok(0) };
            let n = piece.len().min(to.len());
            to[..n].copy_from_slice(&piece[..n]);
            piece.drain(..n);
            if piece.is_empty() {
                self.0.pop_front();
            }
            Ok(n)
        }
    }

    #[test]
    fn frames_come_in_batches() {
        let rows: Vec<String> = (0..900).map(|i| row(i as f64 * 4.0, 4.0, None, Some(9.0))).collect();
        let text = format!("{PM26}\r\n{}\r\nwarning: имя \u{fffd} без конца", rows.join("\r\n"));
        // Куски рвут строки где попало, один — посреди русской буквы; в другом — байт не из UTF-8.
        let mut bytes = text.replace('\u{fffd}', "?").into_bytes();
        let bad = bytes.iter().rposition(|b| *b == b'?').unwrap();
        bytes[bad] = 0xFF;
        let cut = [10, PM26.len() + 1, 40_000, bad - 4, bytes.len()];
        let pieces = cut.iter().scan(0, |from, to| Some(bytes[std::mem::replace(from, *to)..*to].to_vec())).collect();
        let reads = std::rc::Rc::new(std::cell::Cell::new(0));
        let (mut lines, mut log, mut batches) = (Vec::new(), None::<FrameLog>, 0);
        in_batches(Pieces(pieces, reads.clone()), |batch| {
            batches += 1;
            for line in batch.lines() {
                lines.push(line.to_string());
                match log.as_mut() {
                    Some(log) => log.push(line),
                    None => log = FrameLog::from_header(line),
                }
            }
        });
        assert_eq!(lines, text.lines().collect::<Vec<_>>());
        assert_eq!(log.unwrap().now().total, 900);
        // Девятьсот кадров — но читали вывод не девятьсот раз: по разу на кусок (большие — в несколько приёмов) и раз в конце.
        assert!(reads.get() <= 9 && batches <= 10, "{} {batches}", reads.get());
    }

    /// Строка длиннее всего буфера ломает только саму себя, а не чтение.
    #[test]
    fn endless_line_does_not_stop_the_reading() {
        let text = format!("{}\nкадр\n", "x".repeat(200_000));
        let (mut got, mut last) = (0, String::new());
        in_batches(text.as_bytes(), |batch| {
            got += batch.len();
            last = batch.lines().last().map_or(std::mem::take(&mut last), str::to_string);
        });
        assert_eq!((got, last.as_str()), (text.len(), "кадр"));
    }

    fn na(v: Option<f32>) -> String {
        v.map(|v| format!("{v:.4}")).unwrap_or_else(|| "NA".into())
    }

    /// Строка кадра PresentMon 2.6: время (мс), интервал, задержки (None → «NA»).
    fn row(t: f64, between: f32, input: Option<f32>, display: Option<f32>) -> String {
        format!(
            "cs2.exe,4242,0x1F2E3D4C,DXGI,0,512,1,Hardware: Independent Flip,{t:.4},NA,{between:.14},{between:.14},0.21,6.03,{},{:.4},{between:.4},3.1000,1.2000,0.5000,5.0000,4.8000,0.2000,NA,NA,NA,{},NA",
            na(display),
            t - 2.5,
            na(input)
        )
    }

    /// То же с --track_pc_latency: колонка MsPCLatency сразу после MsUntilDisplayed.
    fn with_pcl(header: &str) -> String {
        header.replace("MsUntilDisplayed,", "MsUntilDisplayed,MsPCLatency,")
    }
    fn row_pcl(t: f64, between: f32, pcl: f32) -> String {
        let r = row(t, between, None, Some(10.0));
        let cells: Vec<&str> = r.split(',').collect();
        let pcl = format!("{pcl:.4}");
        let mut out: Vec<&str> = cells[..15].to_vec();
        out.push(&pcl);
        out.extend_from_slice(&cells[15..]);
        out.join(",")
    }

    #[test]
    fn header_and_warnings() {
        assert!(FrameLog::from_header("warning: some processes may not be visible without administrator privilege").is_none());
        assert!(FrameLog::from_header("error: failed to start trace session: access denied.").is_none());
        let log = FrameLog::from_header(PM26).expect("заголовок PresentMon 2.6");
        assert_eq!(log.cols.count, 28);
        assert_eq!(log.cols.between, 10);
        assert_eq!((log.cols.time, log.cols.seconds), (Some(8), false));
        assert_eq!(log.cols.display, Some(14));
        assert_eq!((log.cols.input, log.cols.click, log.cols.pcl), (Some(26), Some(27), None));
        assert_eq!(log.cols.mode, Some(7));
        let log = FrameLog::from_header(&with_pcl(PM26)).unwrap();
        assert_eq!((log.cols.pcl, log.cols.display, log.cols.input), (Some(15), Some(14), Some(27)));
        assert_eq!(row(0.0, 16.6, None, None).split(',').count(), 28);
    }

    #[test]
    fn steady_sixty() {
        let mut log = FrameLog::from_header(PM26).unwrap();
        for i in 0..600 {
            log.push(&row(1000.0 + i as f64 * 16.667, 16.667, None, Some(12.0)));
        }
        let now = log.now();
        assert!((now.fps - 60.0).abs() < 0.5, "{now:?}");
        assert!((now.frame_ms - 16.667).abs() < 0.05);
        assert!((now.low - 60.0).abs() < 0.5);
        assert_eq!(now.latency, "display");
        assert_eq!(now.latency_ms, Some(12.0));
        assert_eq!(now.mode, "Hardware: Independent Flip");
        assert_eq!(now.total, 600);
    }

    #[test]
    fn slow_frames_pull_low_down() {
        let mut log = FrameLog::from_header(PM26).unwrap();
        let mut t = 0.0;
        for i in 0..1000 {
            let between = if i % 100 == 50 { 50.0 } else { 7.0 };     // 1 % кадров по 50 мс (20 FPS)
            t += between as f64;
            log.push(&row(t, between, None, Some(9.0)));
        }
        let now = log.now();
        assert!(now.fps > 120.0, "{now:?}");
        assert!((now.low - 20.0).abs() < 0.5, "{now:?}");
    }

    #[test]
    fn latency_kinds() {
        let mut log = FrameLog::from_header(PM26).unwrap();
        for i in 0..200 {
            let input = (i % 10 == 0).then_some(24.0);      // ввод был не в каждом кадре
            log.push(&row(i as f64 * 8.0, 8.0, input, Some(10.0)));
        }
        let now = log.now();
        assert_eq!(now.latency, "input");
        assert_eq!(now.latency_ms, Some(24.0));
        // Игра с PC Latency (Reflex), PresentMon запущен с --track_pc_latency.
        let mut log = FrameLog::from_header(&with_pcl(PM26)).unwrap();
        for i in 0..200 {
            log.push(&row_pcl(i as f64 * 8.0, 8.0, 15.0));
        }
        assert_eq!(log.now().latency, "pc");
        assert_eq!(log.now().latency_ms, Some(15.0));
    }

    /// Кадр, в котором процессор и видеокарта работали столько-то мс.
    fn row_busy(t: f64, between: f32, cpu: f32, gpu: f32) -> String {
        let r = row(t, between, None, Some(10.0));
        let mut cells: Vec<String> = r.split(',').map(String::from).collect();
        cells[17] = format!("{cpu:.4}");
        cells[21] = format!("{gpu:.4}");
        cells.join(",")
    }

    fn played(frames: u32, each: impl Fn(u32) -> (f32, f32, f32)) -> Tally {
        let mut log = FrameLog::from_header(PM26).unwrap();
        let mut t = 0.0;
        for i in 0..frames {
            let (between, cpu, gpu) = each(i);
            t += between as f64;
            log.push(&row_busy(t, between, cpu, gpu));
        }
        log.take_tally()
    }

    #[test]
    fn whole_game_says_who_held_the_frames() {
        // Время кадра гуляет, как в настоящей игре: от 8 до 14 мс.
        let wave = |i: u32| 11.0 + 3.0 * (i as f32 * 0.05).sin();
        let gpu = played(5000, |i| (wave(i), 4.0, wave(i) * 0.97));
        assert_eq!(gpu.limit(), "gpu");
        let cpu = played(5000, |i| (wave(i), wave(i) * 0.98, 5.0));
        assert_eq!(cpu.limit(), "cpu");
        // Ограничитель на 60: процессор и видеокарта отдыхают.
        let cap = played(5000, |i| (16.667 + if i % 9 == 0 { 0.6 } else { 0.0 }, 5.0, 7.0));
        assert_eq!(cap.limit(), "cap");
        assert!((cap.fps() - 59.8).abs() < 0.5, "{}", cap.fps());
        // Ограничитель внутри игры: процессор «занят» ожиданием, но кадры ровные.
        assert_eq!(played(5000, |_| (2.5, 2.45, 1.4)).limit(), "cap");
        let mix = played(5000, |i| if i % 2 == 0 { (wave(i), 4.0, wave(i) * 0.95) } else { (wave(i), wave(i) * 0.95, 5.0) });
        assert_eq!(mix.limit(), "gpu", "половина кадров — уже видеокарта");
        let third = played(6000, |i| match i % 3 { 0 => (wave(i), 4.0, wave(i) * 0.95), 1 => (wave(i), wave(i) * 0.95, 5.0), _ => (wave(i), 5.0, 5.0) });
        assert_eq!(third.limit(), "mix");
        assert_eq!(played(300, |i| (wave(i), 4.0, wave(i))).limit(), "", "300 кадров — рано судить");
    }

    #[test]
    fn whole_game_low_and_pauses() {
        let mut game = played(20_000, |i| (if i % 100 == 7 { 40.0 } else { 8.0 }, 4.0, 7.9));
        assert!((game.low() - 25.0).abs() < 0.2, "{}", game.low());
        let fps = game.fps();
        // Загрузка на три секунды — не кадр: среднее не меняется.
        let more = played(20_000, |i| (if i == 5 { 3000.0 } else if i % 100 == 7 { 40.0 } else { 8.0 }, 4.0, 7.9));
        assert_eq!(more.frames(), 19_999);
        assert!((more.fps() - fps).abs() < 0.1);
        // Свернули и вернулись: счёт складывается.
        game.add(&more);
        assert_eq!(game.frames(), 39_999);
        assert!((game.low() - 25.0).abs() < 0.2);
        let mut empty = Tally::default();
        assert_eq!((empty.fps(), empty.low(), empty.limit(), empty.composed()), (0.0, 0.0, "", false));
        empty.add(&more);
        assert_eq!(empty, more);
        // Кадры длиннее 250 мс — в последней ячейке, но со своей длиной.
        assert!((played(1000, |i| (if i < 10 { 500.0 } else { 10.0 }, 1.0, 1.0)).low() - 2.0).abs() < 0.01);
    }

    #[test]
    fn frames_only_mode() {
        // --no_track_display --no_track_gpu --no_track_input: только кадры, без режима показа и задержек.
        let lite = "Application,ProcessID,SwapChainAddress,PresentRuntime,SyncInterval,PresentFlags,TimeInMs,MsBetweenSimulationStart,MsBetweenPresents,MsInPresentAPI,MsRenderPresentLatency,CPUStartTimeInMs,MsBetweenAppStart,MsCPUBusy,MsCPUWait";
        let mut log = FrameLog::from_header(lite).expect("только кадры");
        assert_eq!((log.cols.between, log.cols.time, log.cols.display, log.cols.input, log.cols.mode), (8, Some(6), None, None, None));
        for i in 0..200 {
            let t = 5000.0 + i as f64 * 15.625;
            log.push(&format!("powershell.exe,4452,0x2A0B,DXGI,0,0,{t:.4},NA,15.6250,0.0812,0.4100,{:.4},15.6250,0.9000,14.7250", t - 1.0));
        }
        let now = log.now();
        assert!((now.fps - 64.0).abs() < 0.5, "{now:?}");
        assert_eq!((now.latency_ms, now.mode.as_str(), now.total), (None, "", 200));
        assert_eq!(log.take_tally().limit(), "", "без видеокарты в отчёте судить не о чем");
    }

    #[test]
    fn version_two_metrics() {
        // PresentMon 2.0–2.4 (или 2.6 с --v2_metrics): FrameTime вместо MsBetweenPresents, CPUStartTime в мс.
        let v2 = "Application,ProcessID,SwapChainAddress,PresentRuntime,SyncInterval,PresentFlags,AllowsTearing,PresentMode,CPUStartTime,FrameTime,CPUBusy,CPUWait,GPULatency,GPUTime,GPUBusy,GPUWait,DisplayLatency,DisplayedTime,AnimationError,AnimationTime,MsFlipDelay,AllInputToPhotonLatency,ClickToPhotonLatency";
        let mut log = FrameLog::from_header(v2).expect("метрики v2");
        assert_eq!((log.cols.between, log.cols.time, log.cols.seconds, log.cols.display), (9, Some(8), false, Some(16)));
        for i in 0..300 {
            log.push(&format!("game.exe,7,0x1,DXGI,1,0,0,Composed: Flip,{:.4},6.9444,5.0,1.9,0.4,5.1,5.1,0.0,18.5,6.9444,NA,NA,NA,NA,NA", i as f64 * 6.9444));
        }
        let now = log.now();
        assert!((now.fps - 144.0).abs() < 1.0, "{now:?}");
        assert_eq!((now.latency.as_str(), now.latency_ms), ("display", Some(18.5)));
        assert!(log.take_tally().composed(), "игра шла через рабочий стол");
    }

    #[test]
    fn version_one_and_broken_rows() {
        let v1 = "Application,ProcessID,SwapChainAddress,Runtime,SyncInterval,PresentFlags,AllowsTearing,PresentMode,WasBatched,DwmNotified,Dropped,TimeInSeconds,msInPresentAPI,msBetweenPresents,msUntilRenderComplete,msUntilDisplayed";
        let mut log = FrameLog::from_header(v1).expect("заголовок PresentMon 1.x");
        assert!(log.cols.seconds);
        for i in 0..240 {
            log.push(&format!("game.exe,1,0x1,DXGI,1,0,0,Composed: Flip,0,1,0,{:.5},0.1,8.3333,4.0,20.5", i as f64 * 0.0083333));
        }
        log.push("game.exe,1,0x1");                        // обрезанная строка
        log.push("game.exe,1,0x1,DXGI,1,0,0,Composed: Flip,0,1,1,2.0,0.1,NA,4.0,NA");     // кадр без интервала
        let now = log.now();
        assert!((now.fps - 120.0).abs() < 1.0, "{now:?}");
        assert_eq!(now.latency, "display");
        assert_eq!(now.latency_ms, Some(20.5));
        assert_eq!(now.mode, "Composed: Flip");
        assert_eq!(now.total, 240);
        assert_eq!(FrameLog::from_header(v1).unwrap().now(), FpsNow::default());
    }
}
