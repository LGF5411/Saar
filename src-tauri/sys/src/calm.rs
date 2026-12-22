//! Поменьше будить процессор: место окна спрашивается прямо у Windows, а не через главный поток, за папкой следит сама
//! Windows, устройство звука открывается один раз, а на время игры Saar работает в экономном режиме.
use super::Audio;
use std::ffi::c_void;
use std::time::Duration;
use windows::core::HSTRING;
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Wdk::System::SystemInformation::{NtQuerySystemInformation, SystemProcessInformation};
use windows::Win32::Foundation::{CloseHandle, FILETIME, HANDLE, HWND, POINT, STATUS_INFO_LENGTH_MISMATCH, WAIT_OBJECT_0};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTOPRIMARY};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{eCapture, eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
use windows::Win32::Storage::FileSystem::{FindCloseChangeNotification, FindFirstChangeNotificationW, FindNextChangeNotification, FILE_NOTIFY_CHANGE};
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_ALL, STGM_READ};
use windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS};
use windows::Win32::System::ProcessStatus::{K32EmptyWorkingSet, K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
use windows::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, ProcessPowerThrottling, SetPriorityClass, SetProcessInformation, WaitForSingleObject, BELOW_NORMAL_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS,
    PROCESS_POWER_THROTTLING_CURRENT_VERSION, PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_STATE, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_SET_INFORMATION, PROCESS_SET_QUOTA,
};
use windows::Win32::System::WindowsProgramming::SYSTEM_PROCESS_INFORMATION;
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

/// Вернуть Windows память, к которой процессы сейчас не притрагиваются. Понадобится — вернётся сама и сразу: Windows держит
/// её рядом, пока она не нужна кому-то ещё. Возвращает, для скольких процессов вышло.
pub fn let_go(pids: &[u32]) -> u32 {
    let one = |pid: &&u32| unsafe {
        let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_QUOTA, false, **pid) else { return false };
        let done = K32EmptyWorkingSet(process).as_bool();
        let _ = CloseHandle(process);
        done
    };
    pids.iter().filter(one).count() as u32
}

/// Сколько у Saar процессов и сколько памяти они занимают вместе, МБ (своей, не общей с другими программами).
pub fn own_usage() -> (u32, u32) {
    let own = own_processes(std::process::id());
    let bytes = private_sets(&own).unwrap_or_else(|| own.iter().filter_map(|pid| committed(*pid)).sum());
    (own.len() as u32, (bytes >> 20) as u32)
}

/// Сколько процессор уже поработал на Saar: все его процессы и все ядра вместе.
pub fn own_work() -> Duration {
    let worked = |pid: u32| unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let [mut born, mut gone, mut kernel, mut user] = [FILETIME::default(); 4];
        let ok = GetProcessTimes(process, &mut born, &mut gone, &mut kernel, &mut user).is_ok();
        let _ = CloseHandle(process);
        let ticks = |t: FILETIME| (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64;
        ok.then(|| Duration::from_nanos((ticks(kernel) + ticks(user)) * 100))
    };
    own_processes(std::process::id()).into_iter().filter_map(worked).sum()
}

/// Своя память процессов из того же списка, по которому её показывает «Диспетчер задач». По одному процессу Windows
/// называет её только в новых версиях, а в прежних отвечает нулём.
fn private_sets(pids: &[u32]) -> Option<usize> {
    // u64 — чтобы записи лежали ровно; полмегабайта хватает почти всегда, иначе Windows скажет, сколько нужно.
    let mut list = vec![0u64; 64 * 1024];
    loop {
        let mut need = 0u32;
        let answer = unsafe { NtQuerySystemInformation(SystemProcessInformation, list.as_mut_ptr().cast(), (list.len() * 8) as u32, &mut need) };
        if answer.is_ok() {
            break;
        }
        if answer != STATUS_INFO_LENGTH_MISMATCH || list.len() > 2 * 1024 * 1024 {
            return None;
        }
        list.resize((need as usize / 8 + 8 * 1024).max(list.len() * 2), 0);
    }
    let (mut at, mut sum) = (0usize, 0usize);
    loop {
        let row = unsafe { &*list.as_ptr().cast::<u8>().add(at).cast::<SYSTEM_PROCESS_INFORMATION>() };
        if pids.contains(&(row.UniqueProcessId.0 as usize as u32)) {
            // Первые восемь байт «зарезервированного» — своя память процесса в ОЗУ (WorkingSetPrivateSize).
            sum += u64::from_le_bytes(row.Reserved1[..8].try_into().ok()?) as usize;
        }
        if row.NextEntryOffset == 0 {
            return (sum > 0).then_some(sum);
        }
        at += row.NextEntryOffset as usize;
    }
}

/// Запасной ответ, чуть с запасом: сколько памяти процессу выделено.
fn committed(pid: u32) -> Option<usize> {
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut memory = PROCESS_MEMORY_COUNTERS_EX::default();
        let ok = K32GetProcessMemoryInfo(process, &mut memory as *mut _ as *mut PROCESS_MEMORY_COUNTERS, size_of_val(&memory) as u32).as_bool();
        let _ = CloseHandle(process);
        ok.then_some(memory.PrivateUsage)
    }
}
