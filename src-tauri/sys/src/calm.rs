//! Поменьше будить процессор: место окна спрашивается прямо у Windows, а не через главный поток, за папкой следит сама
//! Windows, устройство звука открывается один раз, а на время игры Saar работает в экономном режиме.
use super::Audio;
use std::ffi::c_void;
use windows::core::HSTRING;
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, POINT, WAIT_OBJECT_0};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTOPRIMARY};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{eCapture, eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
use windows::Win32::Storage::FileSystem::{FindCloseChangeNotification, FindFirstChangeNotificationW, FindNextChangeNotification, FILE_NOTIFY_CHANGE};
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_ALL, STGM_READ};
use windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS};
use windows::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX, PROCESS_MEMORY_COUNTERS_EX2};
use windows::Win32::System::Threading::{
    OpenProcess, ProcessPowerThrottling, SetPriorityClass, SetProcessInformation, WaitForSingleObject, BELOW_NORMAL_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS,
    PROCESS_POWER_THROTTLING_CURRENT_VERSION, PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_STATE, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_SET_INFORMATION,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;

/// Масштаб монитора, на котором стоит окно: 1,0 — 100 %, 1,5 — 150 %.
pub fn window_scale(hwnd: isize) -> Option<f64> {
    let dpi = unsafe { GetDpiForWindow(HWND(hwnd as *mut c_void)) };
    (dpi > 0).then_some(dpi as f64 / 96.0)
}

/// Главный монитор: x, y, ширина, высота в пикселях экрана.
pub fn main_monitor() -> Option<[i32; 4]> {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe {
        if !GetMonitorInfoW(MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY), &mut info).as_bool() {
            return None;
        }
    }
    let m = info.rcMonitor;
    Some([m.left, m.top, m.right - m.left, m.bottom - m.top])
}

/// Следить за папкой: Windows сама разбудит, когда в ней что-то переменится.
pub struct FolderWatch(HANDLE);

unsafe impl Send for FolderWatch {}

impl FolderWatch {
    pub fn new(dir: &std::path::Path, what: FILE_NOTIFY_CHANGE) -> Option<Self> {
        if !dir.is_dir() {
            return None;
        }
        unsafe { FindFirstChangeNotificationW(&HSTRING::from(dir.as_os_str()), false, what) }.ok().map(FolderWatch)
    }

    /// Появился, пропал или переименован файл (не запись внутрь файлов).
    pub fn names(dir: &std::path::Path) -> Option<Self> {
        Self::new(dir, windows::Win32::Storage::FileSystem::FILE_NOTIFY_CHANGE_FILE_NAME)
    }

    /// true — в папке что-то переменилось; false — прошло ms без перемен.
    pub fn wait(&self, ms: u32) -> bool {
        unsafe {
            let hit = WaitForSingleObject(self.0, ms) == WAIT_OBJECT_0;
            if hit {
                let _ = FindNextChangeNotification(self.0);
            }
            hit
        }
    }
}

impl Drop for FolderWatch {
    fn drop(&mut self) {
        unsafe {
            let _ = FindCloseChangeNotification(self.0);
        }
    }
}

/// Громкость Windows (или микрофон) без повторного открытия устройства: раз за разом читаются только цифры.
#[derive(Default)]
pub struct Speaker {
    mic: bool,
    list: Option<IMMDeviceEnumerator>,
    open: Option<(IAudioEndpointVolume, String, String)>,
}

impl Speaker {
    pub fn mic() -> Self {
        Self { mic: true, ..Default::default() }
    }

    /// check — заодно сверить, туда ли сейчас идёт звук (наушники подключили, монитор выключили).
    pub fn read(&mut self, check: bool) -> Option<Audio> {
        if check || self.open.is_none() {
            self.follow();
        }
        let read = self.open.as_ref().and_then(|(endpoint, _, name)| unsafe {
            let volume = endpoint.GetMasterVolumeLevelScalar().ok()?;
            let muted = endpoint.GetMute().map(|m| m.as_bool()).unwrap_or(false);
            Some(Audio { volume: (volume * 100.0).round().clamp(0.0, 100.0) as u8, muted, device: name.clone() })
        });
        if read.is_none() {
            // Устройство пропало или служба звука перезапустилась — в следующий раз открыть всё заново.
            *self = Self { mic: self.mic, ..Default::default() };
        }
        read
    }

    fn follow(&mut self) -> Option<()> {
        unsafe {
            if self.list.is_none() {
                self.list = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok();
            }
            let Ok(device) = self.list.as_ref()?.GetDefaultAudioEndpoint(if self.mic { eCapture } else { eRender }, eConsole) else {
                self.open = None;
                return None;
            };
            let raw = device.GetId().ok()?;
            let id = raw.to_string().unwrap_or_default();
            CoTaskMemFree(Some(raw.0 as *const c_void));
            if self.open.as_ref().is_some_and(|(_, was, _)| *was == id) {
                return Some(());
            }
            let endpoint: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None).ok()?;
            let name = device.OpenPropertyStore(STGM_READ).and_then(|store| store.GetValue(&PKEY_Device_FriendlyName)).map(|v| v.to_string()).unwrap_or_default();
            self.open = Some((endpoint, id, name));
        }
        Some(())
    }
}

/// Сам Saar и его страницы: процесс root и его WebView2. Программы, которые из Saar запустил человек, — не в счёт.
pub fn own_processes(root: u32) -> Vec<u32> {
    let mut all: Vec<(u32, u32)> = Vec::new();
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return vec![root] };
        let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(snapshot, &mut entry).is_ok();
        while more {
            let len = entry.szExeFile.iter().position(|c| *c == 0).unwrap_or(entry.szExeFile.len());
            if String::from_utf16_lossy(&entry.szExeFile[..len]).eq_ignore_ascii_case("msedgewebview2.exe") {
                all.push((entry.th32ProcessID, entry.th32ParentProcessID));
            }
            more = Process32NextW(snapshot, &mut entry).is_ok();
        }
        let _ = CloseHandle(snapshot);
    }
    let mut own = vec![root];
    let mut i = 0;
    while i < own.len() {
        let parent = own[i];
        own.extend(all.iter().filter(|(_, of)| *of == parent).map(|(pid, _)| *pid));
        all.retain(|(_, of)| *of != parent);
        i += 1;
    }
    own
}

/// Экономный режим процессов Saar на время игры: ядра побыстрее и очередь на них — игре («режим эффективности» Windows, но
/// приоритет только на ступень ниже обычного, чтобы строка с FPS не отставала). Возвращает, для скольких процессов вышло.
pub fn thrift(pids: &[u32], on: bool) -> u32 {
    let state = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        // Выключить — отдать решение обратно Windows, а не запретить ей экономить.
        ControlMask: if on { PROCESS_POWER_THROTTLING_EXECUTION_SPEED } else { 0 },
        StateMask: if on { PROCESS_POWER_THROTTLING_EXECUTION_SPEED } else { 0 },
    };
    let mut done = 0;
    for pid in pids {
        unsafe {
            let Ok(process) = OpenProcess(PROCESS_SET_INFORMATION, false, *pid) else { continue };
            let slow = SetProcessInformation(process, ProcessPowerThrottling, &state as *const _ as *const c_void, size_of_val(&state) as u32).is_ok();
            let below = SetPriorityClass(process, if on { BELOW_NORMAL_PRIORITY_CLASS } else { NORMAL_PRIORITY_CLASS }).is_ok();
            done += (slow && below) as u32;
            let _ = CloseHandle(process);
        }
    }
    done
}

/// Сколько у Saar процессов и сколько памяти они занимают вместе, МБ (своей, не общей с другими программами).
pub fn own_usage() -> (u32, u32) {
    let own = own_processes(std::process::id());
    let bytes = own.iter().filter_map(|pid| memory_of(*pid)).sum::<usize>();
    (own.len() as u32, (bytes >> 20) as u32)
}

fn memory_of(pid: u32) -> Option<usize> {
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        // Новая Windows отвечает точно, старая — чуть с запасом: сколько памяти процессу выделено.
        let mut new = PROCESS_MEMORY_COUNTERS_EX2::default();
        let mut old = PROCESS_MEMORY_COUNTERS_EX::default();
        let found = if K32GetProcessMemoryInfo(process, &mut new as *mut _ as *mut PROCESS_MEMORY_COUNTERS, size_of_val(&new) as u32).as_bool() {
            Some(new.PrivateWorkingSetSize)
        } else {
            K32GetProcessMemoryInfo(process, &mut old as *mut _ as *mut PROCESS_MEMORY_COUNTERS, size_of_val(&old) as u32).as_bool().then_some(old.PrivateUsage)
        };
        let _ = CloseHandle(process);
        found
    }
}
