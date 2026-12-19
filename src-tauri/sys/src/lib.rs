//! Системная часть Saar: всё, что зависит от Windows, собрано здесь,
//! чтобы приложение (src-tauri/src) оставалось простым.
use serde::Serialize;

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Media {
    pub title: String,
    pub artist: String,
    pub app: String,
    pub playing: bool,
    pub position_ms: u64,
    pub duration_ms: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Audio {
    pub volume: u8,
    pub muted: bool,
    pub device: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Power {
    pub has_battery: bool,
    pub plugged: bool,
    pub percent: u8,
}

/// Программа из дока: имя для подписи и полный путь к exe.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct App {
    pub name: String,
    pub path: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Gpu {
    pub name: String,
    pub load: u8,
    pub temp: u8,
    pub vram: u8,
}

/// Нагрузка на компьютер в один момент времени.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Stats {
    pub cpu: u8,
    pub ram: u8,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
    pub gpu: Option<Gpu>,
    /// Скорость сети, байт в секунду.
    pub down: u64,
    pub up: u64,
}

/// Снимает показания: процессор, память, сеть (sysinfo) и видеокарта NVIDIA (её родная библиотека).
/// Живёт в одном потоке: создать и опрашивать там же.
pub struct Monitor {
    sys: sysinfo::System,
    nets: sysinfo::Networks,
    last: std::time::Instant,
    #[cfg(windows)]
    nvml: Option<nvml_wrapper::Nvml>,
}

impl Monitor {
    pub fn new() -> Self {
        let mut sys = sysinfo::System::new();
        sys.refresh_cpu_usage();
        sys.refresh_memory();
        Self {
            sys,
            nets: sysinfo::Networks::new_with_refreshed_list(),
            last: std::time::Instant::now(),
            #[cfg(windows)]
            nvml: nvml_wrapper::Nvml::init().ok(),
        }
    }

    pub fn sample(&mut self) -> Stats {
        self.sys.refresh_cpu_usage();
        self.sys.refresh_memory();
        self.nets.refresh(true);
        let secs = self.last.elapsed().as_secs_f64().max(0.2);
        self.last = std::time::Instant::now();
        let (mut down, mut up) = (0u64, 0u64);
        for (name, data) in &self.nets {
            // Виртуальные и петлевые адаптеры повторяют тот же трафик — их не считаем.
            let n = name.to_lowercase();
            if n.contains("loopback") || n.contains("vethernet") || n.contains("virtual") || n.contains("vmware") {
                continue;
            }
            down += data.received();
            up += data.transmitted();
        }
        let total = self.sys.total_memory().max(1);
        let used = self.sys.used_memory();
        const GB: f32 = 1024.0 * 1024.0 * 1024.0;
        Stats {
            cpu: self.sys.global_cpu_usage().round().clamp(0.0, 100.0) as u8,
            ram: ((used as f64 / total as f64) * 100.0).round().clamp(0.0, 100.0) as u8,
            ram_used_gb: used as f32 / GB,
            ram_total_gb: total as f32 / GB,
            gpu: self.gpu(),
            down: (down as f64 / secs) as u64,
            up: (up as f64 / secs) as u64,
        }
    }

    #[cfg(windows)]
    fn gpu(&self) -> Option<Gpu> {
        use nvml_wrapper::enum_wrappers::device::TemperatureSensor;
        let device = self.nvml.as_ref()?.device_by_index(0).ok()?;
        let memory = device.memory_info().ok()?;
        Some(Gpu {
            name: device.name().unwrap_or_default().replace("NVIDIA ", "").replace("GeForce ", ""),
            load: device.utilization_rates().ok()?.gpu.min(100) as u8,
            temp: device.temperature(TemperatureSensor::Gpu).unwrap_or(0).min(255) as u8,
            vram: ((memory.used as f64 / memory.total.max(1) as f64) * 100.0).round() as u8,
        })
    }

    #[cfg(not(windows))]
    fn gpu(&self) -> Option<Gpu> {
        None
    }
}

impl Default for Monitor {
    fn default() -> Self {
        Self::new()
    }
}

/* ---------- перед игрой: кто нагружает компьютер ---------- */
/// Программа и сколько она сейчас берёт (все её процессы вместе).
#[derive(Clone, Debug, Serialize)]
pub struct Proc {
    pub name: String,
    pub cpu: u8,
    pub ram_mb: u32,
    pub count: u32,
}

/// Системные процессы: в списке не показываются и не закрываются.
fn protected(name: &str) -> bool {
    let n = name.to_lowercase();
    matches!(
        n.as_str(),
        "system" | "idle" | "system idle process" | "registry" | "memory compression" | "secure system" | "svchost.exe" | "csrss.exe"
            | "wininit.exe" | "winlogon.exe" | "services.exe" | "lsass.exe" | "smss.exe" | "dwm.exe" | "explorer.exe" | "fontdrvhost.exe"
            | "sihost.exe" | "ctfmon.exe" | "taskhostw.exe" | "runtimebroker.exe" | "searchhost.exe" | "startmenuexperiencehost.exe"
            | "shellexperiencehost.exe" | "audiodg.exe" | "conhost.exe" | "msmpeng.exe" | "nissrv.exe" | "securityhealthservice.exe"
            | "spoolsv.exe" | "wudfhost.exe" | "dllhost.exe" | "saar.exe" | "msedgewebview2.exe"
    )
}

/// Самые тяжёлые программы прямо сейчас (замер занимает около полусекунды).
pub fn top_apps(limit: usize) -> Vec<Proc> {
    use sysinfo::{ProcessesToUpdate, System};
    let mut sys = System::new();
    sys.refresh_processes(ProcessesToUpdate::All, true);
    std::thread::sleep(std::time::Duration::from_millis(450));
    sys.refresh_processes(ProcessesToUpdate::All, true);
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1) as f32;
    let me = std::process::id();
    let mut map: std::collections::HashMap<String, (f32, u64, u32)> = std::collections::HashMap::new();
    for (pid, process) in sys.processes() {
        let name = process.name().to_string_lossy().to_string();
        if pid.as_u32() == me || name.is_empty() || protected(&name) {
            continue;
        }
        let entry = map.entry(name).or_insert((0.0, 0, 0));
        entry.0 += process.cpu_usage() / cores;
        entry.1 += process.memory();
        entry.2 += 1;
    }
    let mut list: Vec<Proc> = map
        .into_iter()
        .map(|(name, (cpu, ram, count))| Proc { name, cpu: cpu.round().clamp(0.0, 100.0) as u8, ram_mb: (ram / 1024 / 1024) as u32, count })
        .filter(|p| p.cpu >= 1 || p.ram_mb >= 120)
        .collect();
    // Сначала те, кто грузит процессор, потом — кто занял больше памяти.
    list.sort_by(|a, b| (b.cpu as u32 * 60 + b.ram_mb).cmp(&(a.cpu as u32 * 60 + a.ram_mb)));
    list.truncate(limit);
    list
}

/// Закрыть программу по имени файла (все её процессы). Системные не трогает. Возвращает, сколько закрыто.
pub fn close_app(name: &str) -> u32 {
    use sysinfo::{ProcessesToUpdate, System};
    if protected(name) {
        return 0;
    }
    let mut sys = System::new();
    sys.refresh_processes(ProcessesToUpdate::All, true);
    let me = std::process::id();
    let mut closed = 0;
    for (pid, process) in sys.processes() {
        if pid.as_u32() != me && process.name().to_string_lossy().eq_ignore_ascii_case(name) && process.kill() {
            closed += 1;
        }
    }
    closed
}

/* ---------- экран: снимки, QR ---------- */
/// Картинка с экрана: пиксели RGBA, строки сверху вниз.
pub struct Shot {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

impl Shot {
    /// Вырезать прямоугольник (обрезается по границам картинки).
    pub fn crop(&self, x: i32, y: i32, w: i32, h: i32) -> Option<Shot> {
        let x0 = x.clamp(0, self.w as i32) as u32;
        let y0 = y.clamp(0, self.h as i32) as u32;
        let x1 = (x + w).clamp(0, self.w as i32) as u32;
        let y1 = (y + h).clamp(0, self.h as i32) as u32;
        if x1 <= x0 || y1 <= y0 {
            return None;
        }
        let (cw, ch) = (x1 - x0, y1 - y0);
        let mut rgba = Vec::with_capacity((cw * ch * 4) as usize);
        for row in y0..y1 {
            let from = ((row * self.w + x0) * 4) as usize;
            rgba.extend_from_slice(&self.rgba[from..from + (cw * 4) as usize]);
        }
        Some(Shot { w: cw, h: ch, rgba })
    }

    /// Увеличить вдвое (ближайший сосед) — мелкий текст так распознаётся увереннее.
    pub fn doubled(&self) -> Shot {
        let (w, h) = (self.w as usize, self.h as usize);
        let mut rgba = vec![0u8; w * h * 16];
        for y in 0..h * 2 {
            for x in 0..w * 2 {
                let from = ((y / 2) * w + x / 2) * 4;
                let to = (y * w * 2 + x) * 4;
                rgba[to..to + 4].copy_from_slice(&self.rgba[from..from + 4]);
            }
        }
        Shot { w: self.w * 2, h: self.h * 2, rgba }
    }

    pub fn png(&self) -> Option<Vec<u8>> {
        let mut out = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut out, self.w, self.h);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            encoder.set_compression(png::Compression::Fast);
            let mut writer = encoder.write_header().ok()?;
            writer.write_image_data(&self.rgba).ok()?;
        }
        Some(out)
    }

    /// Прочитать QR-код с картинки.
    pub fn qr(&self) -> Option<String> {
        let w = self.w as usize;
        let rgba = &self.rgba;
        let mut image = rqrr::PreparedImage::prepare_from_greyscale(w, self.h as usize, |x, y| {
            let i = (y * w + x) * 4;
            ((rgba[i] as u32 * 299 + rgba[i + 1] as u32 * 587 + rgba[i + 2] as u32 * 114) / 1000) as u8
        });
        image.detect_grids().into_iter().find_map(|grid| grid.decode().ok().map(|(_, text)| text))
    }
}

/* ---------- устройства: выход звука, мышь и клавиатура Logitech ---------- */
/// Устройство вывода звука (колонки, наушники, монитор по HDMI).
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct AudioOut {
    pub id: String,
    pub name: String,
    /// Сейчас звук идёт сюда.
    pub default: bool,
}

/// Устройство Logitech с батареей: мышь, клавиатура, гарнитура.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Peripheral {
    pub name: String,
    /// mouse · keyboard · headset · other
    pub kind: String,
    /// Точный процент, если устройство его отдаёт.
    pub percent: Option<u8>,
    pub charging: bool,
    pub full: bool,
    /// Грубый уровень (critical · low · good · full), когда процента нет.
    pub level: String,
}

/// Итог поиска устройств Logitech.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct PeripheralScan {
    /// Сколько приёмников (или устройств на проводе) с HID++ нашлось.
    pub receivers: u32,
    pub devices: Vec<Peripheral>,
    /// Пояснение, если устройств нет: его видно в «Управлении».
    pub note: String,
}

#[cfg(windows)]
mod logi;
#[cfg(windows)]
mod shelf;
#[cfg(windows)]
pub use shelf::{clipboard_files, drag_files, file_thumb, set_clipboard_files, show_in_folder};
#[cfg(windows)]
pub use logi::peripherals;
#[cfg(windows)]
mod win;
#[cfg(windows)]
pub use win::*;

#[cfg(not(windows))]
mod stub {
    use super::*;
    pub fn init_thread() {}
    pub fn media() -> Option<Media> { None }
    pub fn media_art() -> Option<Vec<u8>> { None }
    pub fn media_control(_action: &str) {}
    pub fn media_seek(_ms: i64) -> bool { false }
    pub fn audio() -> Option<Audio> { None }
    pub fn power() -> Option<Power> { None }
    pub fn fullscreen() -> bool { false }
    pub fn foreground_debug() -> String { String::new() }
    pub fn cursor() -> Option<(i32, i32)> { None }
    pub fn focus_app(_aumid: &str) {}
    pub fn running_apps() -> Vec<App> { Vec::new() }
    pub fn app_icon(_path: &str) -> Option<Vec<u8>> { None }
    pub fn launch_app(_path: &str) {}
    pub fn clipboard_seq() -> u32 { 0 }
    pub fn clipboard_text() -> Option<String> { None }
    pub fn set_clipboard_text(_text: &str) -> bool { false }
    pub fn mic_in_use() -> Option<String> { None }
    pub fn mic_muted() -> Option<bool> { None }
    pub fn mic_toggle() -> Option<bool> { None }
    pub fn round_corners(_hwnd: isize, _width: i32, _height: i32, _radius: i32) {}
    pub fn set_volume(_percent: u8) -> bool { false }
    pub fn audio_outputs() -> Vec<AudioOut> { Vec::new() }
    pub fn set_audio_output(_id: &str) -> bool { false }
    pub fn peripherals() -> PeripheralScan { PeripheralScan { note: "только Windows".into(), ..Default::default() } }
    pub fn power_action(_action: &str) {}
    pub fn screen_grab() -> Option<Shot> { None }
    pub fn foreground_exe() -> Option<String> { None }
    pub fn power_plan(_high: bool) -> bool { false }
    pub fn pixel_at(_x: i32, _y: i32) -> Option<[u8; 3]> { None }
    pub fn set_clipboard_image(_shot: &Shot) -> bool { false }
    pub fn ocr(_shot: &Shot) -> Option<String> { None }
    pub fn clipboard_files() -> Vec<String> { Vec::new() }
    pub fn set_clipboard_files(_paths: &[String]) -> bool { false }
    pub fn drag_files(_hwnd: isize, _paths: &[String]) -> Option<u32> { None }
    pub fn show_in_folder(_path: &str) -> bool { false }
    pub fn file_thumb(_path: &str, _size: i32) -> Option<Vec<u8>> { None }
    pub struct Meter;
    impl Meter {
        pub fn open() -> Option<Self> { None }
        pub fn peak(&self) -> Option<f32> { None }
    }
}
#[cfg(not(windows))]
pub use stub::*;
