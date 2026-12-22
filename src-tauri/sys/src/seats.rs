//! Окна для рабочих мест: что открыто сейчас и где стоит, поставить окно на место, открыть недостающее. Расчёты — в place.rs.

use super::place::{alive, Area, Screen, Spot};
use super::win::{app_windows, exe_name, file_description, pretty, shell_open};
use std::time::{Duration, Instant};
use windows::core::{w, Interface, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM, POINT, RECT};
use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, MonitorFromWindow, HDC, HMONITOR, MONITORINFO, MONITORINFOEXW, MONITOR_DEFAULTTONEAREST};
use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, IServiceProvider, CLSCTX_ALL, COINIT_MULTITHREADED};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow, PROPERTYKEY};
use windows::Win32::UI::Shell::{
    IFolderView, IPersistFolder2, IShellBrowser, IShellWindows, IWebBrowser, IWebBrowserApp, SHGetNameFromIDList, ShellExecuteW, ShellWindows,
    SID_STopLevelBrowser, SIGDN_DESKTOPABSOLUTEPARSING,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowLongW, GetWindowPlacement, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, IsHungAppWindow, IsIconic, IsWindow, IsZoomed,
    SetForegroundWindow, SetWindowPlacement, SetWindowPos, ShowWindowAsync, GWL_EXSTYLE, HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_NOZORDER, SW_MAXIMIZE, SW_SHOWMINNOACTIVE, SW_SHOWNOACTIVATE, SW_SHOWNORMAL, WINDOWPLACEMENT, WPF_RESTORETOMAXIMIZED,
    WS_EX_TOPMOST,
};

/// Окно, открытое сейчас. В `spot` — то же, что запомнилось бы.
pub struct Open {
    pub hwnd: isize,
    pub spot: Spot,
}

fn area(r: RECT) -> Area {
    Area { x: r.left, y: r.top, w: r.right - r.left, h: r.bottom - r.top }
}

/// Монитор без панели задач и он же целиком.
fn screen_of(monitor: HMONITOR) -> Option<(Screen, Area)> {
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
    unsafe { GetMonitorInfoW(monitor, &mut info as *mut MONITORINFOEXW as *mut MONITORINFO) }.as_bool().then(|| {
        let name = String::from_utf16_lossy(&info.szDevice).trim_end_matches('\0').to_string();
        (Screen { name, work: area(info.monitorInfo.rcWork), main: info.monitorInfo.dwFlags & 1 != 0 }, area(info.monitorInfo.rcMonitor))
    })
}

/// Мониторы, которые включены сейчас.
pub fn screens_now() -> Vec<Screen> {
    unsafe extern "system" fn each(monitor: HMONITOR, _: HDC, _: *mut RECT, list: LPARAM) -> BOOL {
        let list = &mut *(list.0 as *mut Vec<Screen>);
        list.extend(screen_of(monitor).map(|(screen, _)| screen));
        BOOL(1)
    }
    let mut list: Vec<Screen> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(each), LPARAM(&mut list as *mut Vec<Screen> as isize));
    }
    list
}

fn text_of(hwnd: HWND, read: unsafe fn(HWND, &mut [u16]) -> i32) -> String {
    let mut buf = [0u16; 260];
    let len = unsafe { read(hwnd, &mut buf) }.max(0) as usize;
    String::from_utf16_lossy(&buf[..len])
}

/// Имя программы из магазина (AUMID): у запакованной — по её процессу, у рамки ApplicationFrameHost — по свойству самого окна.
fn store_id(hwnd: HWND, frame: bool) -> Option<String> {
    const ID: PROPERTYKEY = PROPERTYKEY { fmtid: windows::core::GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3), pid: 5 };
    unsafe {
        if frame {
            let store: IPropertyStore = SHGetPropertyStoreForWindow(hwnd).ok()?;
            let id = store.GetValue(&ID).ok()?.to_string();
            return (!id.is_empty()).then_some(id);
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 256];
        let mut len = buf.len() as u32;
        let got = GetApplicationUserModelId(process, &mut len, PWSTR(buf.as_mut_ptr()));
        let _ = CloseHandle(process);
        (got.is_ok() && len > 1).then(|| String::from_utf16_lossy(&buf[..len as usize - 1]))
    }
}

/// Папка, открытая в Проводнике.
struct Folder {
    hwnd: isize,
    /// «C:\Users\…», а у «Этого компьютера» и «Корзины» — «shell:::{…}».
    path: String,
    /// Как она названа в заголовке: у окна с вкладками по нему видно, какая из них открыта.
    name: String,
}

/// Окно спрашиваем у IWebBrowserApp, а не у IOleWindow: тот отвечает только потоку со своими окнами (отсюда — ошибка 0x8001010D).
fn folders() -> Vec<Folder> {
    unsafe fn all() -> windows::core::Result<Vec<Folder>> {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let windows: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
        let one = |i: i32| -> windows::core::Result<Folder> {
            let item = windows.Item(&windows::core::VARIANT::from(i))?;
            let app: IWebBrowserApp = item.cast()?;
            let browser: IShellBrowser = item.cast::<IServiceProvider>()?.QueryService(&SID_STopLevelBrowser)?;
            let folder: IPersistFolder2 = browser.QueryActiveShellView()?.cast::<IFolderView>()?.GetFolder()?;
            let list = folder.GetCurFolder()?;
            let full = SHGetNameFromIDList(list, SIGDN_DESKTOPABSOLUTEPARSING);
            CoTaskMemFree(Some(list as *const _));
            let full = full?;
            let path = full.to_string().unwrap_or_default();
            CoTaskMemFree(Some(full.0 as *const _));
            Ok(Folder {
                hwnd: app.HWND()?.0,
                path: if path.starts_with("::") { format!("shell:{path}") } else { path },
                name: app.cast::<IWebBrowser>().and_then(|b| b.LocationName()).map(|n| n.to_string()).unwrap_or_default(),
            })
        };
        Ok((0..windows.Count()?).filter_map(|i| one(i).ok()).collect())
    }
    unsafe { all() }.unwrap_or_default()
}

/// Что открыто сейчас: верхние окна — первыми. Служебные окна Windows и сам Saar — не в счёт.
pub fn windows_now() -> Vec<Open> {
    const NOT_APPS: [&str; 8] = [
        "textinputhost.exe", "shellexperiencehost.exe", "searchhost.exe", "searchapp.exe", "startmenuexperiencehost.exe", "lockapp.exe", "searchui.exe",
        "gamebar.exe",
    ];
    let all = app_windows();
    let folders = if all.iter().any(|(_, path)| exe_name(path) == "explorer.exe") { folders() } else { Vec::new() };
    let mut out = Vec::new();
    for (hwnd, exe) in all {
        let file = exe_name(&exe);
        let mut spot = Spot { title: text_of(hwnd, GetWindowTextW), ..Spot::default() };
        if NOT_APPS.contains(&file.as_str()) {
            continue;
        }
        if file == "explorer.exe" {
            // Рабочий стол и панель задач — тоже окна Проводника; папка — только та, что в списке.
            let mine = || folders.iter().filter(|f| f.hwnd == hwnd.0 as isize);
            let Some(folder) = mine().find(|f| !f.name.is_empty() && spot.title.starts_with(&f.name)).or_else(|| mine().next()) else { continue };
            spot.open = folder.path.clone();
        }
        let frame = file == "applicationframehost.exe";
        spot.id = store_id(hwnd, frame).unwrap_or_default();
        if frame && spot.id.is_empty() {
            continue;
        }
        spot.name = if frame { spot.title.clone() } else { file_description(&exe).unwrap_or_else(|| pretty(file.trim_end_matches(".exe"))) };
        spot.exe = exe;
        let Some((screen, whole)) = screen_of(unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) }) else { continue };
        let (at, max, min) = standing(hwnd);
        spot.full = !max && !min && at.x <= whole.x && at.y <= whole.y && at.x + at.w >= whole.x + whole.w && at.y + at.h >= whole.y + whole.h;
        spot.at = Area { x: at.x - screen.work.x, y: at.y - screen.work.y, ..at };
        (spot.max, spot.min, spot.screen, spot.work) = (max, min, screen.name, screen.work);
        out.push(Open { hwnd: hwnd.0 as isize, spot });
    }
    out
}

/// Где стоит окно и развёрнуто ли оно, свёрнуто ли. Прижатое к половине экрана Windows считает обычным, но помнит старый размер —
/// поэтому у обычного берём то, что видно, а запомненное — только у развёрнутого и свёрнутого.
fn standing(hwnd: HWND) -> (Area, bool, bool) {
    let mut seen = RECT::default();
    let mut kept = WINDOWPLACEMENT { length: std::mem::size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
    unsafe {
        let _ = GetWindowRect(hwnd, &mut seen);
        let (max, min) = (IsZoomed(hwnd).as_bool(), IsIconic(hwnd).as_bool());
        if (max || min) && GetWindowPlacement(hwnd, &mut kept).is_ok() {
            // Запомненное место Windows считает от угла рабочей области главного монитора.
            let zero = work_zero();
            let r = area(kept.rcNormalPosition);
            return (Area { x: r.x + zero.x, y: r.y + zero.y, ..r }, max || kept.flags.contains(WPF_RESTORETOMAXIMIZED), min);
        }
        (area(seen), max, min)
    }
}

fn work_zero() -> POINT {
    screens_now().iter().find(|s| s.main).map_or(POINT::default(), |s| POINT { x: s.work.x, y: s.work.y })
}

/// Где окно сейчас — чтобы потом вернуть.
pub fn stand(hwnd: isize) -> (Area, bool, bool) {
    standing(HWND(hwnd as _))
}

pub fn is_open(hwnd: isize) -> bool {
    unsafe { IsWindow(HWND(hwnd as _)) }.as_bool()
}

/// Стоит ли окно уже там, где надо (программа могла переставить его сама).
pub fn stands(hwnd: isize, to: Area, max: bool, min: bool) -> bool {
    let (at, is_max, is_min) = standing(HWND(hwnd as _));
    is_min == min && is_max == max && (max || min || [at.x - to.x, at.y - to.y, at.w - to.w, at.h - to.h].iter().all(|d| d.abs() <= 2))
}

/// Поставить окно на место, не забирая фокус. Нет — программа зависла или запущена от имени администратора.
pub fn put(hwnd: isize, to: Area, max: bool, min: bool) -> bool {
    let hwnd = HWND(hwnd as _);
    unsafe {
        if IsHungAppWindow(hwnd).as_bool() {
            return false;
        }
        let zero = work_zero();
        let (x, y) = (to.x - zero.x, to.y - zero.y);
        let place = WINDOWPLACEMENT {
            length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
            showCmd: SW_SHOWNOACTIVATE.0 as u32,
            rcNormalPosition: RECT { left: x, top: y, right: x + to.w, bottom: y + to.h },
            ..Default::default()
        };
        let mut ok = SetWindowPlacement(hwnd, &place).is_ok();
        // Второй раз — точно по точкам: у монитора с другим масштабом Windows пересчитывает размер по дороге.
        for _ in 0..2 {
            ok &= SetWindowPos(hwnd, None, to.x, to.y, to.w, to.h, SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOOWNERZORDER).is_ok();
        }
        if max {
            let _ = ShowWindowAsync(hwnd, SW_MAXIMIZE);
        } else if min {
            let _ = ShowWindowAsync(hwnd, SW_SHOWMINNOACTIVE);
        }
        ok
    }
}

/// Поднять над остальными, не забирая фокус: «поверх всех» и сразу обратно — иначе Windows не пускает вперёд чужого окна.
/// То, что и так держится поверх всех (картинка в картинке), таким и остаётся.
pub fn lift(hwnd: isize) {
    let hwnd = HWND(hwnd as _);
    unsafe {
        if IsIconic(hwnd).as_bool() || GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0 {
            return;
        }
        for above in [HWND_TOPMOST, HWND_NOTOPMOST] {
            let _ = SetWindowPos(hwnd, above, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER);
        }
    }
}

/// Отдать окну клавиатуру. Нет — Windows не пустила: человек уже печатает в другом.
pub fn front(hwnd: isize) -> bool {
    unsafe { SetForegroundWindow(HWND(hwnd as _)) }.as_bool()
}

/// Свернуть, не забирая фокус.
pub fn fold(hwnd: isize) {
    unsafe {
        let _ = ShowWindowAsync(HWND(hwnd as _), SW_SHOWMINNOACTIVE);
    }
}

const BROWSERS: [&str; 6] = ["chrome.exe", "msedge.exe", "brave.exe", "opera.exe", "vivaldi.exe", "firefox.exe"];

pub fn is_browser(spot: &Spot) -> bool {
    BROWSERS.contains(&exe_name(&spot.exe).as_str())
}

/// Верхнее окно браузера: в нём и открылась вкладка, которую только что попросили.
pub fn browser_now() -> Option<isize> {
    app_windows().into_iter().find(|(_, exe)| BROWSERS.contains(&exe_name(exe).as_str())).map(|(hwnd, _)| hwnd.0 as isize)
}

/// Открыть то, чего не хватает. `again` — программа уже открыта, нужно ещё одно окно: браузерам для этого говорят особо.
/// `sites` — браузер сразу с этими вкладками, без лишней пустой.
pub fn start(spot: &Spot, again: bool, sites: &[String]) -> bool {
    if !spot.id.is_empty() {
        shell_open(&format!("shell:AppsFolder\\{}", spot.id));
        return true;
    }
    if !spot.open.is_empty() {
        shell_open(&spot.open);
        return true;
    }
    let mut args: Vec<String> = sites.iter().filter(|url| is_web(url)).map(|url| format!("\"{url}\"")).collect();
    if again && is_browser(spot) {
        args.insert(0, "--new-window".into());
    }
    run(&spot.exe, &args.join(" "))
}

/// Сайты — вкладками: в браузере этого места, а нет его — в обычном браузере Windows.
pub fn browse(sites: &[String], browser: Option<&Spot>) {
    if browser.is_some_and(|spot| start(spot, false, sites)) {
        return;
    }
    sites.iter().filter(|url| is_web(url)).for_each(|url| shell_open(url));
}

fn is_web(url: &str) -> bool {
    (url.starts_with("https://") || url.starts_with("http://")) && !url.contains(['"', ' '])
}

fn run(exe: &str, args: &str) -> bool {
    let Some(exe) = alive(exe) else { return false };
    let (path, args) = (HSTRING::from(exe.as_os_str()), HSTRING::from(args));
    let home = HSTRING::from(exe.parent().map(|p| p.as_os_str().to_owned()).unwrap_or_default().as_os_str());
    let done = unsafe { ShellExecuteW(None, w!("open"), PCWSTR(path.as_ptr()), PCWSTR(args.as_ptr()), PCWSTR(home.as_ptr()), SW_SHOWNORMAL) };
    done.0 as isize > 32
}

/// Подождать, пока окно перестанет меняться: многие программы, открывшись, ещё раз сами встают на прежнее место.
pub fn settled(hwnd: isize, most: Duration) {
    let until = Instant::now() + most;
    let mut was = standing(HWND(hwnd as _));
    while Instant::now() < until {
        std::thread::sleep(Duration::from_millis(200));
        let now = standing(HWND(hwnd as _));
        if now == was {
            return;
        }
        was = now;
    }
}
