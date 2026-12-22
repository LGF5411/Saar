//! Индикаторы в капсуле: язык ввода и Caps Lock, яркость мониторов (DDC/CI).
use super::{Region, Screen};
use windows::core::{w, PCWSTR};
use windows::Win32::Devices::Display::{
    DestroyPhysicalMonitors, GetMonitorBrightness, GetNumberOfPhysicalMonitorsFromHMONITOR, GetPhysicalMonitorsFromHMONITOR,
    SetMonitorBrightness, PHYSICAL_MONITOR,
};
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, RECT};
use windows::Win32::Globalization::{GetLocaleInfoEx, GetUserDefaultUILanguage, LCIDToLocaleName, LOCALE_IMEASURE, LOCALE_ITIME, LOCALE_SISO639LANGNAME2, LOCALE_SNATIVELANGUAGENAME};
use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, HDC, HMONITOR};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, GetKeyboardLayout, VK_CAPITAL};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, GetClassNameW, GetForegroundWindow, GetWindowThreadProcessId};

/// На каком языке сама Windows (LANGID).
pub fn windows_lang() -> u16 {
    unsafe { GetUserDefaultUILanguage() }
}

/// Страна и привычные единицы из «Региона» Windows.
pub fn region() -> Region {
    // Пустое имя — настройки этого пользователя, вместе с тем, что он поменял сам.
    let is = |kind: u32, want: char| {
        let mut buf = [0u16; 8];
        let n = unsafe { GetLocaleInfoEx(PCWSTR::null(), kind, Some(&mut buf)) };
        n > 1 && buf[0] == want as u16
    };
    Region { country: crate::country(), hours12: is(LOCALE_ITIME, '0'), inches: is(LOCALE_IMEASURE, '1') }
}

/// Язык ввода у переднего окна (LANGID) и включён ли Caps Lock.
pub fn keyboard() -> (u16, bool) {
    unsafe {
        let fg = GetForegroundWindow();
        let mut thread = if fg.0.is_null() { 0 } else { GetWindowThreadProcessId(fg, None) };
        // Программы из Store рисуются во вложенном окне CoreWindow: язык — у его потока, а не у рамки.
        if !fg.0.is_null() {
            let mut class = [0u16; 64];
            let len = GetClassNameW(fg, &mut class).max(0) as usize;
            if String::from_utf16_lossy(&class[..len]) == "ApplicationFrameWindow" {
                if let Ok(core) = FindWindowExW(fg, HWND::default(), w!("Windows.UI.Core.CoreWindow"), PCWSTR::null()) {
                    if !core.0.is_null() {
                        thread = GetWindowThreadProcessId(core, None);
                    }
                }
            }
        }
        let lang = (GetKeyboardLayout(thread).0 as usize & 0xFFFF) as u16;
        let caps = GetKeyState(VK_CAPITAL.0 as i32) & 1 != 0;
        (lang, caps)
    }
}

/// Язык раскладки: три буквы (ENG, UKR) и название на самом этом языке («English», «Українська»).
pub fn lang_name(lang: u16) -> (String, String) {
    unsafe {
        let mut locale = [0u16; 85];
        if LCIDToLocaleName(lang as u32, Some(&mut locale), 0) <= 0 {
            return (format!("{lang:04X}"), String::new());
        }
        let name = PCWSTR(locale.as_ptr());
        let read = |kind: u32| {
            let mut buf = [0u16; 128];
            let n = GetLocaleInfoEx(name, kind, Some(&mut buf));
            if n <= 1 { String::new() } else { String::from_utf16_lossy(&buf[..(n - 1) as usize]) }
        };
        let short = read(LOCALE_SISO639LANGNAME2).to_uppercase();
        let native = read(LOCALE_SNATIVELANGUAGENAME);
        let mut chars = native.chars();
        let native = chars.next().map(|c| c.to_uppercase().collect::<String>() + chars.as_str()).unwrap_or_default();
        (short, native)
    }
}

/// Мониторы, которые принимают команды по кабелю (DDC/CI). Ручки надо отдать DestroyPhysicalMonitors.
fn physical() -> Vec<PHYSICAL_MONITOR> {
    unsafe extern "system" fn each(monitor: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> BOOL {
        (*(data.0 as *mut Vec<HMONITOR>)).push(monitor);
        true.into()
    }
    let mut monitors: Vec<HMONITOR> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(HDC::default(), None, Some(each), LPARAM(&mut monitors as *mut Vec<HMONITOR> as isize));
    }
    let mut out = Vec::new();
    for monitor in monitors {
        let mut n = 0u32;
        if unsafe { GetNumberOfPhysicalMonitorsFromHMONITOR(monitor, &mut n) }.is_err() || n == 0 {
            continue;
        }
        let mut list = vec![PHYSICAL_MONITOR::default(); n as usize];
        if unsafe { GetPhysicalMonitorsFromHMONITOR(monitor, &mut list) }.is_ok() {
            out.extend(list);
        }
    }
    out
}

/// Яркость мониторов в процентах. Медленно (каждый монитор отвечает по кабелю десятки миллисекунд) —
/// звать только из отдельного потока. Мониторы без DDC/CI (и встроенные экраны ноутбуков) сюда не попадают.
pub fn screens() -> Vec<Screen> {
    let list = physical();
    let mut out = Vec::new();
    for (i, m) in list.iter().enumerate() {
        let (mut min, mut cur, mut max) = (0u32, 0u32, 0u32);
        if unsafe { GetMonitorBrightness(m.hPhysicalMonitor, &mut min, &mut cur, &mut max) } == 0 || max <= min {
            continue;
        }
        let desc = m.szPhysicalMonitorDescription;      // структура упакована — сначала копия, потом ссылка
        let name = String::from_utf16_lossy(&desc).trim_end_matches('\0').trim().to_string();
        let percent = ((cur.clamp(min, max) - min) as f64 * 100.0 / (max - min) as f64).round() as u32;
        out.push(Screen { index: i as u32, name, percent, levels: max - min });
    }
    unsafe {
        let _ = DestroyPhysicalMonitors(&list);
    }
    out
}

/// Поставить яркость монитору (номер — из screens()).
pub fn set_screen(index: u32, percent: u32) -> bool {
    let list = physical();
    let mut ok = false;
    if let Some(m) = list.get(index as usize) {
        let (mut min, mut cur, mut max) = (0u32, 0u32, 0u32);
        unsafe {
            if GetMonitorBrightness(m.hPhysicalMonitor, &mut min, &mut cur, &mut max) != 0 && max > min {
                let value = min + ((max - min) as f64 * percent.min(100) as f64 / 100.0).round() as u32;
                ok = SetMonitorBrightness(m.hPhysicalMonitor, value) != 0;
            }
        }
    }
    unsafe {
        let _ = DestroyPhysicalMonitors(&list);
    }
    ok
}
