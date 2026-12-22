//! «Проверка ПК» для игр: что в железе и в настройках Windows им мешает. Смотреть можно сколько угодно — ничего не меняется;
//! меняет только нажатие, и у каждой перемены есть дорога назад.
use crate::bios;
use serde::Serialize;
use std::ffi::c_void;
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, HWND, POINT};
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE};
use windows::Win32::Graphics::Gdi::{
    ChangeDisplaySettingsExW, EnumDisplayDevicesW, EnumDisplaySettingsW, GetMonitorInfoW, MonitorFromPoint, CDS_TYPE, CDS_UPDATEREGISTRY, DEVMODEW,
    DISPLAY_DEVICEW, DISPLAY_DEVICE_ACTIVE, DISPLAY_DEVICE_PRIMARY_DEVICE, DISP_CHANGE_SUCCESSFUL, ENUM_CURRENT_SETTINGS, ENUM_DISPLAY_SETTINGS_MODE, MONITORINFO,
    MONITORINFOEXW, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::Storage::FileSystem::{CreateFileW, GetDiskFreeSpaceExW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING};
use windows::Win32::System::Ioctl::{
    PropertyStandardQuery, StorageDeviceSeekPenaltyProperty, DEVICE_SEEK_PENALTY_DESCRIPTOR, IOCTL_STORAGE_QUERY_PROPERTY, STORAGE_PROPERTY_QUERY,
};
use windows::Win32::System::SystemInformation::{GetSystemFirmwareTable, GetTickCount64, RSMB};
use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SPI_GETMOUSE, SPI_SETMOUSE};
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
use winreg::RegKey;

/// Монитор и его частота.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Rate {
    /// Имя для Windows: \\.\DISPLAY1.
    pub device: String,
    pub main: bool,
    pub w: u32,
    pub h: u32,
    pub hz: u32,
    /// Самая высокая частота при этом же разрешении.
    pub best: u32,
}

/// Видеокарта.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Card {
    pub name: String,
    /// nvidia · amd · intel
    pub maker: &'static str,
    pub vram_mb: u32,
    /// Сколько мониторов в неё включено.
    pub outputs: u32,
    /// Дата драйвера ГГГГ-ММ-ДД и его версия.
    pub date: String,
    pub driver: String,
    /// Resizable BAR (только NVIDIA): процессор видит всю память карты, а не окошко в 256 МБ.
    pub rebar: Option<bool>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Checkup {
    pub win11: bool,
    /// Windows 11 24H2 (26100.1742)
    pub windows: String,
    pub cpu: String,
    #[serde(flatten)]
    pub board: bios::Board,
    pub rates: Vec<Rate>,
    pub cards: Vec<Card>,
    /// Игровой режим Windows.
    pub game_mode: bool,
    /// Запись «того, что было»: Windows всё время пишет игру в фоне.
    pub recording: bool,
    /// Оптимизация игр в окне (Windows 11); None — такой настройки здесь нет.
    pub windowed: Option<bool>,
    /// Схема питания (GUID).
    pub plan: String,
    /// Повышенная точность указателя — ускорение мыши.
    pub pointer: bool,
    /// Системный диск, ГБ.
    pub disk_free: u32,
    pub disk_total: u32,
    /// Сколько дней без перезагрузки.
    pub days: u32,
}

const GAME_BAR: &str = "Software\\Microsoft\\GameBar";
const GAME_DVR: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\GameDVR";
const DIRECTX: &str = "Software\\Microsoft\\DirectX\\UserGpuPreferences";
const DIRECTX_ALL: &str = "DirectXUserGlobalSettings";
const WINDOWED: &str = "SwapEffectUpgradeEnable";

pub fn checkup() -> Checkup {
    let user = RegKey::predef(HKEY_CURRENT_USER);
    let number = |path: &str, name: &str| user.open_subkey(path).and_then(|key| key.get_value::<u32, _>(name)).ok();
    let (windows, build) = windows_name();
    let (disk_free, disk_total) = system_disk();
    Checkup {
        win11: build >= 22000,
        windows,
        cpu: RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey("HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0")
            .and_then(|key| key.get_value::<String, _>("ProcessorNameString"))
            .map(|name| name.trim().to_string())
            .unwrap_or_default(),
        board: board(),
        rates: rates(),
        cards: cards(),
        // Записи нет — режим включён: таким его ставит сама Windows.
        game_mode: number(GAME_BAR, "AutoGameModeEnabled") != Some(0) && number(GAME_BAR, "AllowAutoGameMode") != Some(0),
        recording: number(GAME_DVR, "HistoricalCaptureEnabled") == Some(1) && number(GAME_DVR, "AppCaptureEnabled") != Some(0),
        windowed: (build >= 22000).then(|| directx().and_then(|text| bios::flag(&text, WINDOWED)).unwrap_or(false)),
        plan: crate::power_scheme().unwrap_or_default(),
        pointer: pointer().is_some_and(|m| m[2] != 0),
        disk_free,
        disk_total,
        days: (unsafe { GetTickCount64() } / 86_400_000) as u32,
    }
}

/// Поменять одну настройку: gamemode, recording, windowed, pointer. Обратно — тем же вызовом.
pub fn checkup_set(what: &str, on: bool) -> bool {
    let user = RegKey::predef(HKEY_CURRENT_USER);
    let put = |path: &str, name: &str, value: u32| user.create_subkey(path).and_then(|(key, _)| key.set_value(name, &value)).is_ok();
    match what {
        "gamemode" => put(GAME_BAR, "AutoGameModeEnabled", on as u32) && (!on || put(GAME_BAR, "AllowAutoGameMode", 1)),
        "recording" => put(GAME_DVR, "HistoricalCaptureEnabled", on as u32),
        "windowed" => {
            let text = bios::with_flag(&directx().unwrap_or_default(), WINDOWED, on);
            user.create_subkey(DIRECTX).and_then(|(key, _)| key.set_value(DIRECTX_ALL, &text)).is_ok()
        }
        "pointer" => {
            // Как галочка «Повышенная точность указателя»: пороги 6 и 10 с ускорением или нули без него.
            let mut mouse: [i32; 3] = if on { [6, 10, 1] } else { [0, 0, 0] };
            unsafe { SystemParametersInfoW(SPI_SETMOUSE, 0, Some(mouse.as_mut_ptr() as *mut c_void), SPIF_UPDATEINIFILE | SPIF_SENDCHANGE) }.is_ok()
        }
        _ => false,
    }
}

fn directx() -> Option<String> {
    RegKey::predef(HKEY_CURRENT_USER).open_subkey(DIRECTX).and_then(|key| key.get_value(DIRECTX_ALL)).ok()
}

fn pointer() -> Option<[i32; 3]> {
    let mut mouse = [0i32; 3];
    unsafe { SystemParametersInfoW(SPI_GETMOUSE, 0, Some(mouse.as_mut_ptr() as *mut c_void), Default::default()) }.ok()?;
    Some(mouse)
}

/// «Windows 11 24H2 (26100.1742)» и номер сборки. ProductName у Windows 11 так и остался «Windows 10» — судим по сборке.
fn windows_name() -> (String, u32) {
    let Ok(key) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion") else { return Default::default() };
    let text = |name: &str| key.get_value::<String, _>(name).unwrap_or_default();
    let build: u32 = text("CurrentBuildNumber").parse().unwrap_or(0);
    let product = text("ProductName");
    let name = if product.contains("Server") { product } else { format!("Windows {}", if build >= 22000 { 11 } else { 10 }) };
    (format!("{name} {} ({build}.{})", text("DisplayVersion"), key.get_value::<u32, _>("UBR").unwrap_or(0)), build)
}

fn board() -> bios::Board {
    unsafe {
        let size = GetSystemFirmwareTable(RSMB, 0, None) as usize;
        let mut raw = vec![0u8; size];
        let got = GetSystemFirmwareTable(RSMB, 0, Some(&mut raw)) as usize;
        // Первые 8 байт — заголовок Windows: версия и длина таблицы.
        raw.truncate(got);
        bios::read(raw.get(8..).unwrap_or_default())
    }
}

fn wide(text: &[u16]) -> String {
    String::from_utf16_lossy(&text[..text.iter().position(|c| *c == 0).unwrap_or(text.len())])
}

fn mode(device: &HSTRING, number: ENUM_DISPLAY_SETTINGS_MODE) -> Option<DEVMODEW> {
    let mut mode = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
    unsafe { EnumDisplaySettingsW(device, number, &mut mode) }.as_bool().then_some(mode)
}

/// Все режимы монитора с тем же разрешением и цветом, что сейчас, — отличаются только частотой. Чересстрочные не в счёт.
fn same_size(device: &HSTRING) -> Option<(DEVMODEW, Vec<DEVMODEW>)> {
    const INTERLACED: u32 = 2;
    let now = mode(device, ENUM_CURRENT_SETTINGS)?;
    let list = (0..5000)
        .map_while(|i| mode(device, ENUM_DISPLAY_SETTINGS_MODE(i)))
        .filter(|m| (m.dmPelsWidth, m.dmPelsHeight, m.dmBitsPerPel) == (now.dmPelsWidth, now.dmPelsHeight, now.dmBitsPerPel))
        .filter(|m| unsafe { m.Anonymous2.dmDisplayFlags } & INTERLACED == 0)
        .collect();
    Some((now, list))
}

fn rates() -> Vec<Rate> {
    let mut out = Vec::new();
    for i in 0..16 {
        let mut dev = DISPLAY_DEVICEW { cb: size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() };
        if !unsafe { EnumDisplayDevicesW(PCWSTR::null(), i, &mut dev, 0) }.as_bool() {
            break;
        }
        if dev.StateFlags & DISPLAY_DEVICE_ACTIVE == 0 {
            continue;
        }
        let device = wide(&dev.DeviceName);
        if let Some((now, list)) = same_size(&HSTRING::from(&device)) {
            let hz = now.dmDisplayFrequency;
            let best = list.iter().map(|m| m.dmDisplayFrequency).max().unwrap_or(hz).max(hz);
            out.push(Rate { device, main: dev.StateFlags & DISPLAY_DEVICE_PRIMARY_DEVICE != 0, w: now.dmPelsWidth, h: now.dmPelsHeight, hz, best });
        }
    }
    out
}

/// Включить частоту hz: keep — насовсем, иначе на пробу (Windows вернёт прежнюю сама после перезахода или rate_back).
pub fn rate_set(device: &str, hz: u32, keep: bool) -> bool {
    let device = HSTRING::from(device);
    let Some((_, list)) = same_size(&device) else { return false };
    let Some(want) = list.iter().find(|m| m.dmDisplayFrequency == hz) else { return false };
    unsafe { ChangeDisplaySettingsExW(&device, Some(want), HWND::default(), if keep { CDS_UPDATEREGISTRY } else { CDS_TYPE(0) }, None) == DISP_CHANGE_SUCCESSFUL }
}

/// Вернуть монитору частоту, что записана в Windows.
pub fn rate_back(device: &str) -> bool {
    unsafe { ChangeDisplaySettingsExW(&HSTRING::from(device), None, HWND::default(), CDS_TYPE(0), None) == DISP_CHANGE_SUCCESSFUL }
}

/// Частота монитора, на котором лежит это место экрана (x, y, ширина, высота).
pub fn rate_at(r: [i32; 4]) -> Option<u32> {
    let mut info = MONITORINFOEXW { monitorInfo: MONITORINFO { cbSize: size_of::<MONITORINFOEXW>() as u32, ..Default::default() }, ..Default::default() };
    unsafe {
        let monitor = MonitorFromPoint(POINT { x: r[0] + r[2] / 2, y: r[1] + r[3] / 2 }, MONITOR_DEFAULTTONEAREST);
        GetMonitorInfoW(monitor, &mut info as *mut _ as *mut MONITORINFO).ok().ok()?;
    }
    Some(mode(&HSTRING::from(wide(&info.szDevice)), ENUM_CURRENT_SETTINGS)?.dmDisplayFrequency)
}

fn cards() -> Vec<Card> {
    let mut out: Vec<Card> = Vec::new();
    let Ok(factory) = (unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }) else { return out };
    for i in 0..8 {
        let Ok(adapter) = (unsafe { factory.EnumAdapters1(i) }) else { break };
        let Ok(desc) = (unsafe { adapter.GetDesc1() }) else { continue };
        if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
            continue;
        }
        let maker = match desc.VendorId {
            0x10DE => "nvidia",
            0x1002 | 0x1022 => "amd",
            0x8086 => "intel",
            _ => "",
        };
        let outputs = (0..16).take_while(|n| unsafe { adapter.EnumOutputs(*n) }.is_ok()).count() as u32;
        let (date, driver) = driver_of(desc.VendorId, desc.DeviceId);
        out.push(Card { name: wide(&desc.Description), maker, vram_mb: (desc.DedicatedVideoMemory >> 20) as u32, outputs, date, driver, rebar: None });
    }
    // Одна и та же карта иногда приходит дважды (виртуальные мониторы): мониторы сложить.
    let mut one: Vec<Card> = Vec::new();
    for card in out {
        match one.iter_mut().find(|c| c.name == card.name && c.vram_mb == card.vram_mb) {
            Some(same) => same.outputs += card.outputs,
            None => one.push(card),
        }
    }
    if let Some(card) = one.iter_mut().find(|c| c.maker == "nvidia") {
        card.rebar = rebar();
    }
    one
}

/// Дата и версия драйвера видеокарты по её номерам — из раздела видеоадаптеров в реестре.
fn driver_of(vendor: u32, device: u32) -> (String, String) {
    const CLASS: &str = "SYSTEM\\CurrentControlSet\\Control\\Class\\{4d36e968-e325-11ce-bfc1-08002be10318}";
    let id = format!("ven_{vendor:04x}&dev_{device:04x}");
    let Ok(class) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(CLASS) else { return Default::default() };
    class
        .enum_keys()
        .flatten()
        .filter_map(|name| class.open_subkey(name).ok())
        .filter(|key| key.get_value::<String, _>("MatchingDeviceId").is_ok_and(|m| m.to_lowercase().contains(&id)))
        .map(|key| {
            let text = |name: &str| key.get_value::<String, _>(name).unwrap_or_default();
            // «11-20-2025» → «2025-11-20»
            let date = text("DriverDate");
            let part: Vec<&str> = date.split('-').collect();
            let date = if part.len() == 3 { format!("{}-{:0>2}-{:0>2}", part[2], part[0], part[1]) } else { String::new() };
            (date, text("DriverVersion"))
        })
        .max()
        .unwrap_or_default()
}

fn rebar() -> Option<bool> {
    let nvml = nvml_wrapper::Nvml::init().ok()?;
    let device = nvml.device_by_index(0).ok()?;
    let (window, memory) = (device.bar1_memory_info().ok()?.total, device.memory_info().ok()?.total);
    Some(window * 2 > memory)
}

fn system_disk() -> (u32, u32) {
    let root = HSTRING::from(std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into()) + "\\");
    let (mut free, mut total) = (0u64, 0u64);
    let _ = unsafe { GetDiskFreeSpaceExW(&root, Some(&mut free), Some(&mut total), None) };
    ((free >> 30) as u32, (total >> 30) as u32)
}

/// Лежит ли файл на обычном жёстком диске (не SSD). None — Windows не сказала.
pub fn on_hard_disk(path: &str) -> Option<bool> {
    let drive = path.get(..2).filter(|d| d.ends_with(':'))?;
    unsafe {
        // Права нулевые: читать диск не нужно, только спросить о нём.
        let disk = CreateFileW(&HSTRING::from(format!("\\\\.\\{drive}")), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None).ok()?;
        let ask = STORAGE_PROPERTY_QUERY { PropertyId: StorageDeviceSeekPenaltyProperty, QueryType: PropertyStandardQuery, ..Default::default() };
        let mut told = DEVICE_SEEK_PENALTY_DESCRIPTOR::default();
        let ok = DeviceIoControl(
            disk,
            IOCTL_STORAGE_QUERY_PROPERTY,
            Some(&ask as *const _ as *const c_void),
            size_of_val(&ask) as u32,
            Some(&mut told as *mut _ as *mut c_void),
            size_of_val(&told) as u32,
            Some(&mut 0),
            None,
        );
        let _ = CloseHandle(disk);
        ok.ok()?;
        Some(told.IncursSeekPenalty.as_bool())
    }
}
