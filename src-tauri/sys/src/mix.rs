//! Звук по программам — как «Микшер громкости» Windows: у каждой программы своя громкость.
//! Windows сама её помнит; Saar ничего своего не хранит, а программу узнаёт по пути к файлу.
use super::win::{app_name, exe_name, process_path};
use super::{sound_groups, AppSound, SoundPiece};
use std::process::Command;
use std::time::{Duration, Instant};
use windows::core::Interface;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, S_OK, WPARAM};
use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
use windows::Win32::Media::Audio::{
    eRender, AudioSessionStateActive, AudioSessionStateExpired, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator,
    ISimpleAudioVolume, MMDeviceEnumerator, DEVICE_STATE_ACTIVE,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumChildWindows, EnumWindows, GetClassNameW, GetWindowLongW, GetWindowThreadProcessId, IsWindowVisible, SendMessageTimeoutW, BM_CLICK, BM_GETCHECK,
    BS_AUTORADIOBUTTON, BS_RADIOBUTTON, BS_TYPEMASK, GWL_STYLE, SMTO_ABORTIFHUNG, WM_USER,
};

struct Session {
    path: String,
    playing: bool,
    volume: ISimpleAudioVolume,
    meter: Option<IAudioMeterInformation>,
}

/// Все звуковые сеансы на всех включённых устройствах: Discord в наушниках и игра в колонках — тоже здесь.
/// Путь пустой — системные звуки Windows.
unsafe fn sessions() -> Vec<Session> {
    let mut out = Vec::new();
    let Ok(enumerator) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) else { return out };
    let Ok(devices) = enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) else { return out };
    let mut hosts: Option<sysinfo::System> = None;
    for d in 0..devices.GetCount().unwrap_or(0) {
        let Ok(device) = devices.Item(d) else { continue };
        let Ok(manager) = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else { continue };
        let Ok(list) = manager.GetSessionEnumerator() else { continue };
        for n in 0..list.GetCount().unwrap_or(0) {
            let Ok(control) = list.GetSession(n).and_then(|c| c.cast::<IAudioSessionControl2>()) else { continue };
            let Ok(state) = control.GetState() else { continue };
            if state == AudioSessionStateExpired {
                continue;
            }
            let path = if control.IsSystemSoundsSession() == S_OK {
                String::new()
            } else {
                match control.GetProcessId().ok().filter(|pid| *pid != 0).and_then(|pid| owner_path(pid, &mut hosts)) {
                    Some(path) => path,
                    None => continue,
                }
            };
            let Ok(volume) = control.cast::<ISimpleAudioVolume>() else { continue };
            out.push(Session { path, playing: state == AudioSessionStateActive, meter: control.cast().ok(), volume });
        }
    }
    out
}

/// Путь к программе. Сайт внутри другой программы (WebView2) звучит из своего процесса — отвечает та, что его открыла:
/// мини-окно Saar, новый Teams, виджеты.
fn owner_path(pid: u32, hosts: &mut Option<sysinfo::System>) -> Option<String> {
    let path = process_path(pid)?;
    if exe_name(&path) != "msedgewebview2.exe" {
        return Some(path);
    }
    use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
    let sys = hosts.get_or_insert_with(|| {
        let mut sys = System::new();
        sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
        sys
    });
    let mut at = Pid::from_u32(pid);
    for _ in 0..6 {
        at = sys.process(at)?.parent()?;
        let path = process_path(at.as_u32())?;
        if exe_name(&path) != "msedgewebview2.exe" {
            return Some(path);
        }
    }
    None
}

/// Программы, у которых сейчас есть звук: сначала те, что играют, системные звуки — последними.
pub fn app_sounds() -> Vec<AppSound> {
    let pieces: Vec<SoundPiece> = unsafe {
        sessions()
            .into_iter()
            .map(|s| SoundPiece {
                volume: s.volume.GetMasterVolume().unwrap_or(1.0),
                muted: s.volume.GetMute().map(|m| m.as_bool()).unwrap_or(false),
                level: s.meter.and_then(|m| m.GetPeakValue().ok()).unwrap_or(0.0),
                playing: s.playing,
                path: s.path,
            })
            .collect()
    };
    let mut list = sound_groups(pieces);
    for app in &mut list {
        app.name = if app.key.is_empty() { crate::say!("Звуки Windows", "Windows sounds") } else { app_name(&app.key) };
    }
    list
}

/// Громкость программы (0–100) и «без звука»; None — не трогать. Возвращает, сколько её сеансов изменено.
pub fn set_app_sound(key: &str, percent: Option<u8>, muted: Option<bool>) -> u32 {
    let mut done = 0;
    unsafe {
        for s in sessions().iter().filter(|s| s.path.eq_ignore_ascii_case(key)) {
            let a = percent.map_or(true, |v| s.volume.SetMasterVolume(v.min(100) as f32 / 100.0, std::ptr::null()).is_ok());
            let b = muted.map_or(true, |m| s.volume.SetMute(m, std::ptr::null()).is_ok());
            if a && b {
                done += 1;
            }
        }
    }
    done
}

/// Плавно довести громкость программы (0–100) до нужной: резкий скачок режет слух.
pub fn fade_app_sound(key: &str, to: u8, ms: u64) -> bool {
    const STEPS: u64 = 12;
    let to = to.min(100) as f32 / 100.0;
    unsafe {
        let list: Vec<(ISimpleAudioVolume, f32)> = sessions()
            .into_iter()
            .filter(|s| s.path.eq_ignore_ascii_case(key))
            .filter_map(|s| s.volume.GetMasterVolume().ok().map(|from| (s.volume, from)))
            .collect();
        if list.is_empty() {
            return false;
        }
        for step in 1..=STEPS {
            let t = step as f32 / STEPS as f32;
            for (volume, from) in &list {
                let _ = volume.SetMasterVolume(from + (to - from) * t * (2.0 - t), std::ptr::null());
            }
            std::thread::sleep(Duration::from_millis(ms / STEPS));
        }
    }
    true
}

const DUCK_KEY: &str = "Software\\Microsoft\\Multimedia\\Audio";
const DUCK_VALUE: &str = "UserDuckingPreference";

/// Что Windows сама делает с остальным звуком во время разговора («Звук» → «Связь»):
/// 0 — выключает, 1 — тише на 80 % (так по умолчанию), 2 — на 50 %, 3 — ничего.
pub fn windows_ducking() -> u32 {
    use winreg::enums::HKEY_CURRENT_USER;
    winreg::RegKey::predef(HKEY_CURRENT_USER).open_subkey(DUCK_KEY).and_then(|k| k.get_value::<u32, _>(DUCK_VALUE)).unwrap_or(1)
}

/// Поменять эту настройку. Одной записи в реестре мало: служба звука замечает её только после перезапуска (проверено на
/// обеих Windows), а выбор в самом окне «Звук» → «Связь» действует сразу. Поэтому открываем это окно, выбираем строку
/// и нажимаем «ОК» — на экране это миг. Не вышло — окно остаётся открытым: выбрать в нём может и человек.
pub fn set_windows_ducking(how: u32) -> bool {
    const PSM_PRESSBUTTON: u32 = WM_USER + 113;
    const PSBTN_OK: usize = 3;
    let how = how.min(3);
    if windows_ducking() == how {
        return true;
    }
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
    let Ok(mut window) = Command::new(format!("{root}\\System32\\rundll32.exe")).args(["shell32.dll,Control_RunDLL", "mmsys.cpl,,3"]).spawn() else { return false };
    let until = Instant::now() + Duration::from_secs(8);
    let mut pressed = false;
    while Instant::now() < until {
        std::thread::sleep(Duration::from_millis(60));
        if pressed {
            if windows_ducking() == how {
                return true;
            }
            continue;
        }
        let Some(sheet) = dialog_of(window.id()) else {
            // Окно «Звук» уже было открыто: Windows показала его, а наш запуск закончился.
            if matches!(window.try_wait(), Ok(Some(_))) {
                break;
            }
            continue;
        };
        // На вкладке «Связь» ровно четыре строки, по порядку: 0, 1, 2, 3. Меньше — окно ещё строится.
        let rows = radios_of(sheet);
        if rows.len() != 4 {
            continue;
        }
        let row = rows[how as usize];
        send(row, BM_CLICK, 0);
        if send(row, BM_GETCHECK, 0) == 1 {
            send(sheet, PSM_PRESSBUTTON, PSBTN_OK);
            pressed = true;
        }
    }
    windows_ducking() == how
}

fn send(hwnd: HWND, message: u32, wparam: usize) -> usize {
    let mut answer = 0usize;
    unsafe { SendMessageTimeoutW(hwnd, message, WPARAM(wparam), LPARAM(0), SMTO_ABORTIFHUNG, 1500, Some(&mut answer)) };
    answer
}

unsafe fn class_is(hwnd: HWND, name: &str) -> bool {
    let mut class = [0u16; 32];
    let n = GetClassNameW(hwnd, &mut class).max(0) as usize;
    String::from_utf16_lossy(&class[..n]) == name
}

/// Диалог, который показала эта программа.
fn dialog_of(pid: u32) -> Option<HWND> {
    unsafe extern "system" fn each(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let want = &mut *(lparam.0 as *mut (u32, Option<HWND>));
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == want.0 && IsWindowVisible(hwnd).as_bool() && class_is(hwnd, "#32770") {
            want.1 = Some(hwnd);
            return BOOL(0);
        }
        BOOL(1)
    }
    let mut want = (pid, None);
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&mut want as *mut (u32, Option<HWND>) as isize)) };
    want.1
}

/// Строки выбора «одно из» на показанной вкладке, сверху вниз.
fn radios_of(sheet: HWND) -> Vec<HWND> {
    unsafe extern "system" fn each(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let list = &mut *(lparam.0 as *mut Vec<HWND>);
        let kind = GetWindowLongW(hwnd, GWL_STYLE) & BS_TYPEMASK;
        if (kind == BS_AUTORADIOBUTTON || kind == BS_RADIOBUTTON) && class_is(hwnd, "Button") && IsWindowVisible(hwnd).as_bool() {
            list.push(hwnd);
        }
        BOOL(1)
    }
    let mut list: Vec<HWND> = Vec::new();
    let _ = unsafe { EnumChildWindows(sheet, Some(each), LPARAM(&mut list as *mut Vec<HWND> as isize)) };
    list
}

/// Живая проверка на Windows со звуковой картой: `cargo test live_sounds -- --ignored --nocapture`, пока что-нибудь играет.
#[cfg(test)]
mod live {
    use super::*;

    fn show(when: &str) -> Vec<AppSound> {
        let list = app_sounds();
        let rows: Vec<String> = list.iter().map(|a| format!("{} {}%{}{} level={:.3}", a.name, a.volume, if a.muted { " muted" } else { "" }, if a.playing { " playing" } else { "" }, a.level)).collect();
        println!("{when}: {}", rows.join(" | "));
        list
    }

    #[test]
    #[ignore]
    fn live_sounds() {
        crate::init_thread();
        let Some(app) = show("start").into_iter().find(|a| a.playing && !a.key.is_empty()) else { panic!("ничего не играет") };
        println!("program: {} = {}", app.name, app.key);
        let now = |when: &str| {
            std::thread::sleep(Duration::from_millis(700));
            show(when).into_iter().find(|a| a.key == app.key).expect("программа пропала")
        };
        assert!(set_app_sound(&app.key, Some(40), None) > 0);
        assert_eq!(now("40 %").volume, 40);
        assert!(set_app_sound(&app.key, None, Some(true)) > 0);
        assert!(now("mute").muted);
        assert!(set_app_sound(&app.key, None, Some(false)) > 0);
        assert!(fade_app_sound(&app.key, 12, 600));
        let low = now("fade 12 %");
        assert_eq!((low.volume, low.muted), (12, false));
        assert!(fade_app_sound(&app.key, app.volume, 900));
        assert_eq!(now("back").volume, app.volume);
        println!("ducking={}", windows_ducking());
    }
}
