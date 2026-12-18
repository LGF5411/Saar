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
    pub fn power_action(_action: &str) {}
    pub struct Meter;
    impl Meter {
        pub fn open() -> Option<Self> { None }
        pub fn peak(&self) -> Option<f32> { None }
    }
}
#[cfg(not(windows))]
pub use stub::*;
