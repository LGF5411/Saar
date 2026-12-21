//! Сценарии (0.31): бережно закрыть программы перед игрой, вернуть их после и режим Windows «Не беспокоить» на время фокуса.
use crate::{pid_alive, pids_of, start_apps};
use std::ffi::c_void;
use std::time::{Duration, Instant};
use windows::core::{w, IUnknown, Interface, GUID, HRESULT, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_LOCAL_SERVER};
use windows::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetWindow, GetWindowLongW, GetWindowRect, GetWindowThreadProcessId, IsWindowVisible, PostMessageW,
    SendMessageTimeoutW, GWL_EXSTYLE, GW_OWNER, SMTO_ABORTIFHUNG, SW_SHOWNORMAL, WM_CLOSE, WM_COMMAND, WM_ENDSESSION, WM_NULL,
    WM_QUERYENDSESSION, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
};

/* ---------- закрыть по-хорошему ---------- */

/// Окна этих процессов, которые видит человек: (окно, есть ли у него владелец — так устроен вопрос «Сохранить?»).
/// Оверлеи, всплывающие панельки и невидимые служебные окна не считаются; окна на другом рабочем столе — считаются.
fn windows_of(pids: &[u32]) -> Vec<(HWND, bool)> {
    struct Want<'a> {
        pids: &'a [u32],
        found: Vec<(HWND, bool)>,
    }
    unsafe extern "system" fn each(hwnd: HWND, lparam: LPARAM) -> BOOL {
        const BY_SHELL: u32 = 2;      // DWM_CLOAKED_SHELL: окно живое, но на другом рабочем столе
        let want = &mut *(lparam.0 as *mut Want);
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if !want.pids.contains(&pid) || !IsWindowVisible(hwnd).as_bool() {
            return BOOL(1);
        }
        let style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        if style & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0 | WS_EX_TRANSPARENT.0) != 0 {
            return BOOL(1);
        }
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &mut cloaked as *mut u32 as *mut c_void, 4);
        if cloaked & !BY_SHELL != 0 {
            return BOOL(1);
        }
        let mut rect = RECT::default();
        if GetWindowRect(hwnd, &mut rect).is_ok() && (rect.right - rect.left < 8 || rect.bottom - rect.top < 8) {
            return BOOL(1);
        }
        // У программ из магазина своё окно — внутри чужой рамки, на «закрыть» оно не отвечает.
        let mut class = [0u16; 64];
        let n = GetClassNameW(hwnd, &mut class) as usize;
        if String::from_utf16_lossy(&class[..n]) == "Windows.UI.Core.CoreWindow" {
            return BOOL(1);
        }
        let owned = GetWindow(hwnd, GW_OWNER).map(|owner| !owner.0.is_null()).unwrap_or(false);
        want.found.push((hwnd, owned));
        BOOL(1)
    }
    let mut want = Want { pids, found: Vec::new() };
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut want as *mut Want as isize));
    }
    want.found
}

fn terminate(pid: u32) {
    unsafe {
        if let Ok(handle) = OpenProcess(PROCESS_TERMINATE, false, pid) {
            let _ = TerminateProcess(handle, 1);
            let _ = CloseHandle(handle);
        }
    }
}

/// Браузеры на Chromium: у них одна команда «Выход» на все окна и один способ вернуться с теми же вкладками.
fn chromium(name: &str) -> bool {
    ["chrome.exe", "msedge.exe", "brave.exe", "opera.exe", "vivaldi.exe", "chromium.exe"].iter().any(|b| name.eq_ignore_ascii_case(b))
}

/// Firefox: своей команды «Выход» снаружи у него нет, зато на «сеанс заканчивается» он запоминает все окна.
fn firefox(name: &str) -> bool {
    name.eq_ignore_ascii_case("firefox.exe")
}

/// Браузер работает без окон (фоновые расширения, «Ускорение запуска» Edge): закрывать нечего, а «вернуть» открыло бы лишнее окно.
pub fn windowless_browser(name: &str, pids: &[u32]) -> bool {
    (chromium(name) || firefox(name)) && windows_of(pids).is_empty()
}

/// Закрыть браузер командой «Выход» из его меню: он закрывает все окна разом и помнит их все. Крестики по очереди не годятся —
/// запомнится только последнее окно. Есть несохранённый текст или загрузка — браузер спросит и останется открытым.
/// Ответ: понял ли он команду — окна закрываются или появился вопрос.
fn browser_exit(pids: &[u32], open: &[(HWND, bool)]) -> bool {
    const EXIT: WPARAM = WPARAM(34031);      // IDC_EXIT, chrome/app/chrome_command_ids.h
    fn ids(list: &[(HWND, bool)]) -> Vec<isize> {
        let mut ids: Vec<isize> = list.iter().map(|(hwnd, _)| hwnd.0 as isize).collect();
        ids.sort_unstable();
        ids
    }
    let before = ids(open);
    let mut windows: Vec<HWND> = open.iter().filter(|(_, owned)| !owned).map(|(hwnd, _)| *hwnd).collect();
    // Сначала обычные окна: видео «картинка в картинке» висит поверх всех, но команд не понимает.
    windows.sort_by_key(|hwnd| unsafe { GetWindowLongW(*hwnd, GWL_EXSTYLE) } as u32 & WS_EX_TOPMOST.0 != 0);
    for hwnd in windows.into_iter().take(3) {
        unsafe {
            let _ = PostMessageW(hwnd, WM_COMMAND, EXIT, LPARAM(0));
            // Игра как раз загружается: сначала дождаться, пока браузер вообще ответит.
            SendMessageTimeoutW(hwnd, WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 8000, None);
        }
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(6) {
            std::thread::sleep(Duration::from_millis(100));
            if ids(&windows_of(pids)) != before {
                return true;
            }
        }
    }
    false
}

/// «Сеанс заканчивается»: так Windows просит закрыться при выключении. Браузер сохраняет все окна и вкладки и выходит сам.
/// Этим закрывается Firefox, а для остальных это запасной путь — если «Выход» они не поняли.
/// Ответ: согласился ли он (идёт загрузка — может спросить или отказаться).
fn end_session(hwnd: HWND) -> bool {
    const CLOSE_APP: LPARAM = LPARAM(1);      // ENDSESSION_CLOSEAPP
    let mut answer = 0usize;
    unsafe {
        SendMessageTimeoutW(hwnd, WM_QUERYENDSESSION, WPARAM(0), CLOSE_APP, SMTO_ABORTIFHUNG, 8000, Some(&mut answer));
        if answer != 0 {
            SendMessageTimeoutW(hwnd, WM_ENDSESSION, WPARAM(1), CLOSE_APP, SMTO_ABORTIFHUNG, 8000, None);
        }
    }
    answer != 0
}

/// Закрыть программу по-хорошему: попросить её окна закрыться, как крестиком в углу, и подождать.
/// Спрашивает «Сохранить?» — окно осталось на экране, программу не трогаем: несохранённое важнее.
/// Свернулась в трей или работает без окон — завершить. Возвращает, закрылась ли она.
pub fn close_politely(name: &str, pids: &[u32]) -> bool {
    const ASKING: Duration = Duration::from_secs(20);          // окно всё ещё на экране — программа о чём-то спрашивает (тяжёлые закрываются секунд десять)
    let browser = chromium(name) || firefox(name);
    let finishing = Duration::from_secs(if browser { 12 } else { 4 });      // окон уже нет: дать дописать своё
    let first = windows_of(pids);
    let mut ask = first.clone();
    if browser && !first.is_empty() {
        if chromium(name) && browser_exit(pids, &first) {
            ask.clear();
        } else if let Some((hwnd, _)) = first.iter().find(|(_, owned)| !owned) {
            if end_session(*hwnd) {
                std::thread::sleep(Duration::from_millis(500));
                ask = windows_of(pids);
            } else {
                ask.clear();      // не согласился — крестиками не давить, останется открытым
            }
        }
    }
    for (hwnd, owned) in &ask {
        if !owned {
            unsafe {
                let _ = PostMessageW(*hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
    }
    let start = Instant::now();
    let mut hidden: Option<Instant> = None;
    loop {
        let alive: Vec<u32> = pids.iter().copied().filter(|p| pid_alive(*p) != Some(false)).collect();
        if alive.is_empty() {
            return true;
        }
        if windows_of(&alive).is_empty() {
            let since = *hidden.get_or_insert_with(Instant::now);
            if first.is_empty() || since.elapsed() >= finishing {
                alive.iter().for_each(|p| terminate(*p));
                std::thread::sleep(Duration::from_millis(400));
                return alive.iter().all(|p| pid_alive(*p) == Some(false));      // запущенную от администратора Windows закрыть не даст
            }
        } else {
            hidden = None;
            if start.elapsed() >= ASKING {
                return false;
            }
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// Имя пакета программы из Microsoft Store по пути к её файлу:
/// «…\\WindowsApps\\SpotifyAB.SpotifyMusic_1.2.3.0_x64__zpdnekdrzrea0\\Spotify.exe» → «SpotifyAB.SpotifyMusic_zpdnekdrzrea0».
fn store_family(path: &str) -> Option<String> {
    let mut parts = path.split('\\').skip_while(|p| !p.eq_ignore_ascii_case("WindowsApps"));
    let folder = parts.nth(1)?;
    let (name, publisher) = (folder.split('_').next()?, folder.rsplit('_').next()?);
    (!name.is_empty() && !publisher.is_empty() && name != publisher).then(|| format!("{name}_{publisher}"))
}

/// С какими ключами открыть программу снова: браузеру — вернуть прошлые окна и вкладки.
fn reopen_args(name: &str) -> &'static str {
    if chromium(name) {
        // Без «Что нового» (после обновления Edge открыл бы эту страницу вместо прежних окон) и без вопроса «Восстановить?».
        "--no-first-run --restore-last-session --hide-crash-restore-bubble"
    } else if firefox(name) {
        "-os-restarted"      // «снова запустила Windows»: тогда Firefox сам открывает окна, запомненные при закрытии
    } else {
        ""
    }
}

/// Вернуть программу, закрытую перед игрой. Браузер — с теми же вкладками; программу из Microsoft Store — через «Пуск»
/// (её файл напрямую Windows запустить не даёт). Уже открыл её сам — второй раз не открывать.
pub fn bring_back(path: &str) -> bool {
    let name = path.rsplit('\\').next().unwrap_or(path);
    if name.is_empty() {
        return false;
    }
    let running = pids_of(name);
    if !windows_of(&running).is_empty() {
        return true;
    }
    if chromium(name) && !running.is_empty() {
        // Браузер остался в фоне без окон: запущенный поверх него откроет пустую вкладку, а не прежние.
        running.iter().for_each(|p| terminate(*p));
        std::thread::sleep(Duration::from_millis(700));
    }
    let (target, args, folder) = match store_family(path) {
        Some(family) => {
            let family = format!("{}!", family.to_lowercase());
            let Some((_, id)) = start_apps().into_iter().find(|(_, id)| id.to_lowercase().starts_with(&family)) else { return false };
            (format!("shell:AppsFolder\\{id}"), "", "")
        }
        None => (path.to_string(), reopen_args(name), &path[..path.len() - name.len()]),
    };
    let (target, args, folder) = (HSTRING::from(target), HSTRING::from(args), HSTRING::from(folder));
    unsafe { ShellExecuteW(HWND::default(), w!("open"), &target, &args, &folder, SW_SHOWNORMAL).0 as isize > 32 }
}

/* ---------- «Не беспокоить» ---------- */

const UNRESTRICTED: &str = "Microsoft.QuietHoursProfile.Unrestricted";
const PRIORITY_ONLY: &str = "Microsoft.QuietHoursProfile.PriorityOnly";

/// Какой режим уведомлений выбран; want — выбрать этот. Открытого API у Windows нет: работает недокументированный
/// IQuietHoursSettings, им же пользуются Telegram Desktop и переключатели «Не беспокоить».
pub fn quiet_profile(want: Option<&str>) -> Result<String, String> {
    const CLSID_QUIET_HOURS: GUID = GUID::from_u128(0xf53321fa_34f8_4b7f_b9a3_361877cb94cf);
    const IID_QUIET_HOURS: GUID = GUID::from_u128(0x6bff4732_81ec_4ffb_ae67_b6c1bc29631f);
    type Release = unsafe extern "system" fn(*mut c_void) -> u32;
    type GetProfile = unsafe extern "system" fn(*mut c_void, *mut PWSTR) -> HRESULT;
    type PutProfile = unsafe extern "system" fn(*mut c_void, PCWSTR) -> HRESULT;
    unsafe {
        let unknown: IUnknown = CoCreateInstance(&CLSID_QUIET_HOURS, None, CLSCTX_LOCAL_SERVER).map_err(|e| format!("create {:08X}", e.code().0))?;
        let mut raw: *mut c_void = std::ptr::null_mut();
        let hr = unknown.query(&IID_QUIET_HOURS, &mut raw);
        if hr.is_err() || raw.is_null() {
            return Err(format!("query {:08X}", hr.0));
        }
        // Таблица методов: 3 от IUnknown, затем «узнать выбранный» и «выбрать».
        let vtable = *(raw as *const *const usize);
        let release: Release = std::mem::transmute(*vtable.add(2));
        let get: GetProfile = std::mem::transmute(*vtable.add(3));
        let put: PutProfile = std::mem::transmute(*vtable.add(4));
        let set = want.map_or(HRESULT(0), |profile| {
            let wide = HSTRING::from(profile);
            put(raw, PCWSTR(wide.as_ptr()))
        });
        let mut text = PWSTR::null();
        let got = get(raw, &mut text);
        let now = if text.is_null() { String::new() } else { text.to_string().unwrap_or_default() };
        if !text.is_null() {
            CoTaskMemFree(Some(text.0 as *const c_void));
        }
        release(raw);
        if set.is_err() {
            return Err(format!("put {:08X}", set.0));
        }
        if got.is_err() {
            return Err(format!("get {:08X}", got.0));
        }
        Ok(now)
    }
}

/// Включить «Не беспокоить». Ok(true) — включили мы (потом выключить), Ok(false) — человек включил его сам: не наше, не трогаем.
pub fn quiet_on() -> Result<bool, String> {
    if quiet_profile(None)? != UNRESTRICTED {
        return Ok(false);
    }
    quiet_profile(Some(PRIORITY_ONLY)).map(|_| true)
}

/// Вернуть обычные уведомления (только если тишину включали мы).
pub fn quiet_off() -> Result<(), String> {
    quiet_profile(Some(UNRESTRICTED)).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn store_package_family() {
        let path = r"C:\Program Files\WindowsApps\SpotifyAB.SpotifyMusic_1.252.442.0_x64__zpdnekdrzrea0\Spotify.exe";
        assert_eq!(store_family(path).as_deref(), Some("SpotifyAB.SpotifyMusic_zpdnekdrzrea0"));
        assert_eq!(store_family(r"C:\Program Files\Google\Chrome\Application\chrome.exe"), None);
        assert_eq!(store_family(r"C:\Program Files\WindowsApps\broken\a.exe"), None);
    }
}
