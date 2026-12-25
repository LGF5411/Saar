use super::clip::{self, Clip};
use super::who::{judge, Front, Full};
use super::{App, Audio, AudioOut, Media, Power, Shot};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows::core::{w, HSTRING, PCWSTR, PWSTR};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session,
    GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windows::Storage::Streams::DataReader;
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Foundation::{BOOL, CloseHandle, HGLOBAL, HWND, LPARAM, POINT, RECT};
use windows::Win32::System::DataExchange::{
    GetClipboardData, GetClipboardSequenceNumber, IsClipboardFormatAvailable, RegisterClipboardFormatW,
};
use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::Graphics::Gdi::{
    DeleteObject, GetDC, GetDIBits, GetMonitorInfoW, GetPixel, MonitorFromWindow, ReleaseDC, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    CAPTUREBLT, DIB_RGB_COLORS, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioMeterInformation};
use windows::Win32::Media::Audio::{
    eCapture, eCommunications, eConsole, eMultimedia, eRender, ERole, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator,
    DEVICE_STATE_ACTIVE,
};
use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_MULTITHREADED, STGM_READ,
};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::SystemInformation::{GetLocalTime, GetTickCount, GetTickCount64};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, SendInput, INPUT, INPUT_MOUSE, LASTINPUTINFO};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_FORMAT,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Shell::{
    SHQueryUserNotificationState, ShellExecuteW, QUNS_BUSY, QUNS_PRESENTATION_MODE,
    QUNS_RUNNING_D3D_FULL_SCREEN,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, EnumWindows, GetClassNameW, GetCursorPos, GetForegroundWindow, GetIconInfo, GetSystemMetrics, GetWindow,
    GetWindowLongW, GetWindowRect, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible,
    PrivateExtractIconsW, SetForegroundWindow, ShowWindow, GWL_EXSTYLE, GWL_STYLE, GW_OWNER, HICON, ICONINFO,
    SM_CXSCREEN, SM_CYSCREEN, SW_RESTORE, SW_SHOWNORMAL, WS_CAPTION, WS_EX_TOOLWINDOW, HWND_TOPMOST, SWP_NOMOVE, SWP_NOSIZE, SWP_NOACTIVATE, SetWindowPos,
};

/// Вызвать один раз в каждом потоке, который обращается к системе.
pub fn init_thread() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
}

fn session() -> Option<Session> {
    Manager::RequestAsync().ok()?.get().ok()?.GetCurrentSession().ok()
}

/// Что сейчас играет в системе (любой плеер, который сообщает об этом Windows).
pub fn media() -> Option<Media> {
    session().and_then(read_media)
}

/// То же для опроса раз в секунду: список плееров Windows открывается один раз, а не заново при каждом взгляде.
#[derive(Default)]
pub struct Player(Option<(Manager, Instant)>);

impl Player {
    pub fn now(&mut self) -> Option<Media> {
        // Служба могла перезапуститься — раз в минуту взять список заново.
        if self.0.as_ref().map_or(true, |(_, at)| at.elapsed() > Duration::from_secs(60)) {
            self.0 = Manager::RequestAsync().ok().and_then(|ask| ask.get().ok()).map(|manager| (manager, Instant::now()));
        }
        read_media(self.0.as_ref()?.0.GetCurrentSession().ok()?)
    }

    /// То же, но следим за видео с этим названием: Windows показывает один плеер, а играть могут и два. Играет наше —
    /// значит, оно; молчат все — тоже оно, даже если последним трогали другой.
    pub fn with(&mut self, title: &str) -> Option<Media> {
        let now = self.now();
        if title.is_empty() || now.as_ref().is_some_and(|m| m.title == title) {
            return now;
        }
        let all = self.0.as_ref().and_then(|(manager, _)| manager.GetSessions().ok());
        let ours = all.and_then(|all| all.into_iter().filter_map(read_media).find(|m| m.title == title));
        match ours {
            Some(ours) if ours.playing || !now.as_ref().is_some_and(|m| m.playing) => Some(ours),
            _ => now,
        }
    }
}

fn read_media(s: Session) -> Option<Media> {
    let props = s.TryGetMediaPropertiesAsync().ok()?.get().ok()?;
    let title = props.Title().ok()?.to_string();
    if title.is_empty() {
        return None;
    }
    let artist = props.Artist().map(|a| a.to_string()).unwrap_or_default();
    let app = s.SourceAppUserModelId().map(|a| a.to_string()).unwrap_or_default();
    let info = s.GetPlaybackInfo();
    let playing = info.as_ref().is_ok_and(|i| i.PlaybackStatus() == Ok(Status::Playing));
    let speed = info.and_then(|i| i.PlaybackRate()).and_then(|r| r.Value()).unwrap_or(0.0).max(0.0);

    let mut position_ms = 0u64;
    let mut duration_ms = 0u64;
    if let Ok(t) = s.GetTimelineProperties() {
        // TimeSpan и DateTime — в шагах по 100 нс.
        let end = t.EndTime().map(|v| v.Duration).unwrap_or(0).max(0) as u64 / 10_000;
        let mut pos = t.Position().map(|v| v.Duration).unwrap_or(0).max(0) as u64 / 10_000;
        if playing {
            if let Ok(updated) = t.LastUpdatedTime() {
                // DateTime считает от 1601 года, UNIX — от 1970: разница 11 644 473 600 с.
                let now = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_millis() as i64)
                    .unwrap_or(0)
                    + 11_644_473_600_000;
                let then = updated.UniversalTime / 10_000;
                let delta = now - then;
                if delta > 0 && delta < 24 * 3600 * 1000 {
                    // Браузер говорит о месте только при перемотке и паузе, поэтому дальше считаем сами — с его скоростью.
                    pos += (delta as f64 * if speed > 0.0 { speed } else { 1.0 }) as u64;
                }
            }
        }
        duration_ms = end;
        position_ms = if end > 0 { pos.min(end) } else { 0 };
    }

    Some(Media { title, artist, app, playing, position_ms, duration_ms, speed })
}

/// Обложка текущего трека (байты PNG или JPEG), если плеер её отдаёт.
pub fn media_art() -> Option<Vec<u8>> {
    let s = session()?;
    let props = s.TryGetMediaPropertiesAsync().ok()?.get().ok()?;
    let stream = props.Thumbnail().ok()?.OpenReadAsync().ok()?.get().ok()?;
    let size = stream.Size().ok()? as u32;
    if size == 0 || size > 8 * 1024 * 1024 {
        return None;
    }
    let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0).ok()?).ok()?;
    reader.LoadAsync(size).ok()?.get().ok()?;
    let mut buf = vec![0u8; size as usize];
    reader.ReadBytes(&mut buf).ok()?;
    Some(buf)
}

/// action: "toggle" | "next" | "prev"
/// Перемотать текущий трек на нужное место (миллисекунды). Работает, если плеер это умеет.
pub fn media_seek(ms: i64) -> bool {
    session()
        .and_then(|s| s.TryChangePlaybackPositionAsync(ms.max(0) * 10_000).ok())
        .and_then(|op| op.get().ok())
        .unwrap_or(false)
}

pub fn media_control(action: &str) {
    if let Some(s) = session() {
        let op = match action {
            "next" => s.TrySkipNextAsync(),
            "prev" => s.TrySkipPreviousAsync(),
            _ => s.TryTogglePlayPauseAsync(),
        };
        if let Ok(op) = op {
            let _ = op.get();
        }
    }
}

/// Громкость и имя устройства вывода по умолчанию.
pub fn audio() -> Option<Audio> {
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
        let endpoint: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None).ok()?;
        let volume = endpoint.GetMasterVolumeLevelScalar().ok()?;
        let muted = endpoint.GetMute().map(|m| m.as_bool()).unwrap_or(false);
        let name = device
            .OpenPropertyStore(STGM_READ)
            .and_then(|store| store.GetValue(&PKEY_Device_FriendlyName))
            .map(|v| v.to_string())
            .unwrap_or_default();
        Some(Audio {
            volume: (volume * 100.0).round().clamp(0.0, 100.0) as u8,
            muted,
            device: name,
        })
    }
}

pub fn power() -> Option<Power> {
    unsafe {
        let mut st = SYSTEM_POWER_STATUS::default();
        GetSystemPowerStatus(&mut st).ok()?;
        // BatteryFlag 128 — батареи нет (обычный ПК), 255 — неизвестно.
        let has_battery = st.BatteryFlag != 128 && st.BatteryFlag != 255 && st.BatteryLifePercent <= 100;
        Some(Power {
            has_battery,
            plugged: st.ACLineStatus == 1,
            percent: if has_battery { st.BatteryLifePercent } else { 0 },
        })
    }
}

/// Окно на переднем плане: чьё оно, занимает ли весь монитор и есть ли у него заголовок.
fn foreground() -> Option<Front> {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return None;
        }
        let mut class = [0u16; 128];
        let len = GetClassNameW(hwnd, &mut class).max(0) as usize;
        let class = String::from_utf16_lossy(&class[..len]);
        let mut rect = RECT::default();
        GetWindowRect(hwnd, &mut rect).ok()?;
        let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info).as_bool() {
            return None;
        }
        let m = info.rcMonitor;
        let covers = rect.left <= m.left && rect.top <= m.top && rect.right >= m.right && rect.bottom >= m.bottom;
        let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
        let caption = style & WS_CAPTION.0 == WS_CAPTION.0;
        let pid = pid_of(hwnd);
        let ours = pid == std::process::id();
        let exe = if covers && !ours { process_path(pid).map(|path| file_name(&path)).unwrap_or_default() } else { String::new() };
        Some(Front { pid, exe, class, covers, caption, ours, monitor: [m.left, m.top, m.right - m.left, m.bottom - m.top] })
    }
}

fn pid_of(hwnd: HWND) -> u32 {
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    pid
}

/// Имя файла программы маленькими буквами: «C:\\Games\\CS2.exe» → «cs2.exe».
fn file_name(path: &str) -> String {
    path.rsplit(['\\', '/']).next().unwrap_or("").to_lowercase()
}

/// Строка для проверочного журнала: что программа видит на переднем плане.
pub fn foreground_debug() -> String {
    format!("{:?}", foreground().map(|f| (f.class, f.covers, f.caption, f.ours)))
}

/// Что сейчас на весь экран: игра, фильм, презентация. Два признака — Windows сама говорит «занято», и переднее окно
/// закрывает весь монитор; `was` — ответ прошлого круга.
pub fn fullscreen(was: Option<Full>) -> Option<Full> {
    let state = unsafe { SHQueryUserNotificationState() }.ok();
    let busy = state == Some(QUNS_BUSY) || state == Some(QUNS_RUNNING_D3D_FULL_SCREEN);
    let front = foreground();
    let now = judge(front.as_ref(), busy, state == Some(QUNS_PRESENTATION_MODE), was);
    // Осталось прежнее решение — программа за ним должна быть жива.
    now.filter(|full| full.pid == 0 || front.is_some_and(|f| f.pid == full.pid) || super::pid_alive(full.pid) != Some(false))
}

/// Позиция курсора в физических пикселях экрана.
pub fn cursor() -> Option<(i32, i32)> {
    unsafe {
        let mut p = POINT::default();
        GetCursorPos(&mut p).ok()?;
        Some((p.x, p.y))
    }
}

/// Обычные окна программ на экране: (окно, полный путь к exe в нижнем регистре).
/// Служебные, скрытые и «призрачные» окна отброшены.
pub(crate) fn app_windows() -> Vec<(HWND, String)> {
    unsafe extern "system" fn each(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let list = &mut *(lparam.0 as *mut Vec<(HWND, String)>);
        if !IsWindowVisible(hwnd).as_bool() || GetWindowTextLengthW(hwnd) == 0 {
            return BOOL(1);
        }
        if GetWindow(hwnd, GW_OWNER).map(|owner| !owner.0.is_null()).unwrap_or(false) {
            return BOOL(1);
        }
        if GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0 {
            return BOOL(1);
        }
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &mut cloaked as *mut u32 as *mut _, 4);
        if cloaked != 0 {
            return BOOL(1);
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 || pid == std::process::id() {
            return BOOL(1);
        }
        if let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            let mut buf = [0u16; 520];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(handle, PROCESS_NAME_FORMAT(0), PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
            let _ = CloseHandle(handle);
            if ok {
                list.push((hwnd, String::from_utf16_lossy(&buf[..len as usize])));
            }
        }
        BOOL(1)
    }
    let mut list: Vec<(HWND, String)> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut list as *mut Vec<(HWND, String)> as isize));
    }
    list
}

pub(crate) fn exe_name(path: &str) -> String {
    path.rsplit('\\').next().unwrap_or("").to_lowercase()
}

fn to_front(hwnd: HWND) {
    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
        let _ = SetForegroundWindow(hwnd);
    }
}

/// Открыть чужое окно по нажатию на островке: «Открыть», «Плеер», значок в доке.
fn bring_forward(hwnd: HWND) {
    to_front(hwnd);
    unsafe {
        // Windows пускает вперёд только того, кому достался последний ввод, а нажатие на островок достаётся его странице —
        // другому процессу. Пустое движение мыши (на ноль точек) делает последним сам Saar, и окно выходит вперёд.
        if GetForegroundWindow() != hwnd {
            let still = INPUT { r#type: INPUT_MOUSE, ..Default::default() };
            SendInput(&[still], std::mem::size_of::<INPUT>() as i32);
            let _ = SetForegroundWindow(hwnd);
        }
    }
}

/// Окно, в котором сейчас работаешь (0 — нет).
pub fn foreground_window() -> isize {
    unsafe { GetForegroundWindow().0 as isize }
}

/// Вернуть фокус окну, если оно ещё живо. Без пустого движения мыши: впереди сейчас сам Saar, и так пустят. А окно бывает
/// игрой — выдуманному вводу в ней не место; и новое окно той же программы после него открылось бы позади остальных.
pub fn activate_window(hwnd: isize) {
    let hwnd = HWND(hwnd as _);
    if hwnd.0.is_null() || !unsafe { IsWindow(hwnd) }.as_bool() {
        return;
    }
    to_front(hwnd);
}

/// Поднять окно над остальными «поверх всех», не забирая фокус. Повторное always_on_top(true) этого не делает:
/// библиотека окон видит, что признак уже стоит, и пропускает вызов.
pub fn raise(hwnd: isize) {
    let hwnd = HWND(hwnd as _);
    if !hwnd.0.is_null() {
        let _ = unsafe { SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
    }
}

/// Передвинуть и изменить размер одним разом, не забирая фокус: по отдельности окно на миг дёргается.
pub fn place_window(hwnd: isize, x: i32, y: i32, w: i32, h: i32) {
    let hwnd = HWND(hwnd as _);
    if !hwnd.0.is_null() {
        let _ = unsafe { SetWindowPos(hwnd, HWND_TOPMOST, x, y, w, h, SWP_NOACTIVATE) };
    }
}

pub(crate) fn shell_open(target: &str) {
    let target = HSTRING::from(target);
    unsafe {
        ShellExecuteW(None, w!("open"), PCWSTR(target.as_ptr()), None, None, SW_SHOWNORMAL);
    }
}

/// Вывести вперёд окно плеера. aumid — то, что вернул media().app:
/// у обычных программ это имя exe («Spotify.exe», «chrome.exe»),
/// у программ из магазина — идентификатор пакета.
pub fn focus_app(aumid: &str) {
    if aumid.is_empty() {
        return;
    }
    let exe = crate::notifier_exe(aumid);
    let window = || app_windows().into_iter().find(|(_, path)| exe_name(path) == exe);
    if let Some((hwnd, _)) = window() {
        return bring_forward(hwnd);
    }
    // Программа из магазина или спрятавшаяся к часам (так закрывается Claude): открыть её через список приложений Windows.
    // Окно она покажет сама, а вот вперёд его Windows пускает не всегда.
    shell_open(&format!("shell:AppsFolder\\{aumid}"));
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(100));
        if let Some((hwnd, _)) = window() {
            return bring_forward(hwnd);
        }
    }
}

/// Открытые сейчас программы — из них выбирают, что закрепить в доке.
pub fn running_apps() -> Vec<App> {
    const SKIP: [&str; 7] = [
        "applicationframehost.exe", "textinputhost.exe", "shellexperiencehost.exe", "searchhost.exe",
        "startmenuexperiencehost.exe", "systemsettings.exe", "lockapp.exe",
    ];
    let mut apps: Vec<App> = Vec::new();
    for (_, path) in app_windows() {
        let exe = exe_name(&path);
        if SKIP.contains(&exe.as_str()) || apps.iter().any(|a| a.path.eq_ignore_ascii_case(&path)) {
            continue;
        }
        let name = file_description(&path).unwrap_or_else(|| pretty(exe.trim_end_matches(".exe")));
        apps.push(App { name, path });
    }
    apps
}

/// Запустить программу из дока, а если она уже открыта — вывести её окно вперёд.
pub fn launch_app(path: &str) {
    if path.is_empty() {
        return;
    }
    match app_windows().into_iter().find(|(_, p)| p.eq_ignore_ascii_case(path)) {
        Some((hwnd, _)) => bring_forward(hwnd),
        None => shell_open(path),
    }
}

/// Вывести вперёд окно открытой программы по имени её файла. false — такого окна нет: сама она отсюда не запускается.
pub fn show_app(exe: &str) -> bool {
    match app_windows().into_iter().find(|(_, path)| exe_name(path) == exe) {
        Some((hwnd, _)) => {
            bring_forward(hwnd);
            true
        }
        None => false,
    }
}

/// Где стоит Steam.
pub fn steam_dir() -> Option<std::path::PathBuf> {
    use winreg::{enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE}, RegKey};
    let read = |root, key: &str, name: &str| RegKey::predef(root).open_subkey(key).and_then(|key| key.get_value::<String, _>(name)).ok();
    let path = read(HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamPath").or_else(|| read(HKEY_LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\Valve\Steam", "InstallPath"))?;
    Some(path.replace('/', "\\").into())
}

/// Значок программы 64×64 в виде PNG.
pub fn app_icon(path: &str) -> Option<Vec<u8>> {
    const N: i32 = 64;
    let wide: Vec<u16> = path.encode_utf16().collect();
    if wide.is_empty() || wide.len() >= 260 {
        return None;
    }
    let mut file = [0u16; 260];
    file[..wide.len()].copy_from_slice(&wide);
    let mut rgba = vec![0u8; (N * N * 4) as usize];
    unsafe {
        let mut icons = [HICON::default(); 1];
        if PrivateExtractIconsW(&file, 0, N, N, Some(&mut icons), None, 0) == 0 || icons[0].is_invalid() {
            return None;
        }
        let mut info = ICONINFO::default();
        if GetIconInfo(icons[0], &mut info).is_err() {
            let _ = DestroyIcon(icons[0]);
            return None;
        }
        let mut bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: N,
                biHeight: -N, // сверху вниз
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let hdc = GetDC(None);
        let lines = GetDIBits(hdc, info.hbmColor, 0, N as u32, Some(rgba.as_mut_ptr() as *mut _), &mut bmi, DIB_RGB_COLORS);
        ReleaseDC(None, hdc);
        let _ = DeleteObject(info.hbmColor);
        let _ = DeleteObject(info.hbmMask);
        let _ = DestroyIcon(icons[0]);
        if lines == 0 {
            return None;
        }
    }
    // Windows отдаёт BGRA; у старых значков без прозрачности альфа пустая.
    let no_alpha = rgba.chunks_exact(4).all(|p| p[3] == 0);
    for p in rgba.chunks_exact_mut(4) {
        p.swap(0, 2);
        if no_alpha {
            p[3] = 255;
        }
    }
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, N as u32, N as u32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().ok()?;
        writer.write_image_data(&rgba).ok()?;
    }
    Some(out)
}

/* ---------- диски ---------- */
/// Диски, что стоят в самом ПК: «C:\\», «D:\\». Флешки и сетевые папки — нет: они отвечают долго, а то и никогда.
pub fn fixed_drives() -> Vec<std::path::PathBuf> {
    use windows::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
    const FIXED: u32 = 3;
    let mask = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|i| mask & (1 << i) != 0)
        .map(|i| format!("{}:\\", (b'A' + i) as char))
        .filter(|root| unsafe { GetDriveTypeW(&windows::core::HSTRING::from(root.as_str())) } == FIXED)
        .map(Into::into)
        .collect()
}

/* ---------- буфер обмена ---------- */
const CF_UNICODETEXT: u32 = 13;

/// Номер меняется при каждом новом копировании — дешёвый способ заметить изменение.
pub fn clipboard_seq() -> u32 {
    unsafe { GetClipboardSequenceNumber() }
}

/// Текст из буфера обмена (если там текст).
pub fn clipboard_text() -> Option<String> {
    unsafe {
        let _clip = Clip::read()?;
        let mut text = None;
        if let Ok(handle) = GetClipboardData(CF_UNICODETEXT) {
            let global = HGLOBAL(handle.0);
            let ptr = GlobalLock(global) as *const u16;
            if !ptr.is_null() {
                let mut len = 0usize;
                while len < 100_000 && *ptr.add(len) != 0 {
                    len += 1;
                }
                text = Some(String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len)));
                let _ = GlobalUnlock(global);
            }
        }
        text
    }
}

/// Скопированное помечено «не запоминать»: так делают менеджеры паролей, вкладки инкогнито
/// в Chrome и Edge, Диспетчер учётных данных. Такое островок не читает и не хранит.
pub fn clipboard_private() -> bool {
    fn format(name: &str) -> u32 {
        let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe { RegisterClipboardFormatW(PCWSTR(wide.as_ptr())) }
    }
    let has = |f: u32| f != 0 && unsafe { IsClipboardFormatAvailable(f) }.is_ok();
    let exclude = has(format("ExcludeClipboardContentFromMonitorProcessing"));
    let ignore = has(format("Clipboard Viewer Ignore"));
    let (history_f, cloud_f) = (format("CanIncludeInClipboardHistory"), format("CanUploadToCloudClipboard"));
    let (has_history, has_cloud) = (has(history_f), has(cloud_f));
    if exclude || ignore || !(has_history || has_cloud) {
        return crate::clip_is_private(exclude, ignore, None, None);
    }
    // Флажки-числа: 0 — «не запоминать». Прочитать не вышло — считаем, что нельзя.
    unsafe {
        let Some(_clip) = Clip::read() else { return true };
        let read = |f: u32| -> Option<u32> {
            let handle = GetClipboardData(f).ok()?;
            let global = HGLOBAL(handle.0);
            let ptr = GlobalLock(global) as *const u32;
            if ptr.is_null() {
                return None;
            }
            let value = if GlobalSize(global) >= 4 { Some(ptr.read_unaligned()) } else { None };
            let _ = GlobalUnlock(global);
            value
        };
        let history = has_history.then(|| read(history_f).unwrap_or(0));
        let cloud = has_cloud.then(|| read(cloud_f).unwrap_or(0));
        crate::clip_is_private(false, false, history, cloud)
    }
}

/// Положить текст в буфер обмена.
pub fn set_clipboard_text(text: &str) -> bool {
    let wide: Vec<u8> = text.encode_utf16().chain(std::iter::once(0)).flat_map(u16::to_le_bytes).collect();
    clip::put(CF_UNICODETEXT, &wide)
}

/* ---------- микрофон ---------- */

/// Какие программы сейчас пользуются микрофоном (Windows ведёт этот учёт в реестре).
/// После сбоя или пропавшего питания запись остаётся «включённой» навсегда — такие не считаются:
/// начата раньше, чем включили компьютер, или самой программы уже нет. Сам Saar (диктовка) — тоже не в счёт.
pub fn mics_in_use() -> Vec<String> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;
    const STORE: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\microphone";
    const SECOND: u64 = 10_000_000;                             // время в реестре — в сотнях наносекунд от 1601 года
    const EPOCH_1970: u64 = 116_444_736_000_000_000;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64 / 100 + EPOCH_1970).unwrap_or(0);
    let boot = now.saturating_sub(unsafe { GetTickCount64() } * 10_000);
    let active = |key: &RegKey| -> Vec<String> {
        key.enum_keys()
            .flatten()
            .filter(|name| {
                let Ok(sub) = key.open_subkey(name) else { return false };
                let time = |value: &str| sub.get_value::<u64, _>(value).ok();
                time("LastUsedTimeStop") == Some(0) && time("LastUsedTimeStart").map_or(true, |start| start + 60 * SECOND >= boot)
            })
            .collect()
    };
    let Ok(root) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(STORE) else { return Vec::new() };
    let own = std::env::current_exe().ok().and_then(|p| Some(p.file_name()?.to_string_lossy().into_owned())).unwrap_or_default();
    // Обычные программы записаны путём к exe, где «\» заменён на «#».
    let mut list: Vec<String> = root
        .open_subkey("NonPackaged")
        .map(|key| active(&key))
        .unwrap_or_default()
        .iter()
        .map(|name| name.rsplit('#').next().unwrap_or(name))
        .filter(|exe| !own.eq_ignore_ascii_case(exe) && crate::exe_running(exe))
        .map(|exe| pretty(exe.trim_end_matches(".exe").trim_end_matches(".EXE")))
        .collect();
    // Программы из магазина — именем пакета: «Издатель.Программа_код».
    list.extend(active(&root).iter().map(|name| {
        let short = name.split('_').next().unwrap_or(name);
        pretty(short.rsplit('.').next().unwrap_or(short))
    }));
    list.dedup();
    list
}

pub(crate) fn pretty(name: &str) -> String {
    let mut chars = name.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

fn mic_endpoint() -> Option<IAudioEndpointVolume> {
    unsafe {
        let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let device = enumerator.GetDefaultAudioEndpoint(eCapture, eConsole).ok()?;
        device.Activate(CLSCTX_ALL, None).ok()
    }
}

/// Выключен ли микрофон по умолчанию (None — микрофона нет).
pub fn mic_muted() -> Option<bool> {
    unsafe { mic_endpoint()?.GetMute().ok().map(|m| m.as_bool()) }
}

/// Переключить «выключен / включён» у микрофона; возвращает новое состояние.
pub fn mic_toggle() -> Option<bool> {
    unsafe {
        let endpoint = mic_endpoint()?;
        let muted = endpoint.GetMute().ok()?.as_bool();
        endpoint.SetMute(!muted, std::ptr::null()).ok()?;
        Some(!muted)
    }
}

/// Человеческое название программы из свойств файла («Google Chrome», «Блокнот»).
pub(crate) fn file_description(path: &str) -> Option<String> {
    let file = HSTRING::from(path);
    unsafe {
        let size = GetFileVersionInfoSizeW(&file, None);
        if size == 0 {
            return None;
        }
        let mut data = vec![0u8; size as usize];
        GetFileVersionInfoW(&file, 0, size, data.as_mut_ptr() as *mut _).ok()?;
        // Список языков: пары (язык, кодовая страница).
        let mut ptr: *mut core::ffi::c_void = std::ptr::null_mut();
        let mut len = 0u32;
        if !VerQueryValueW(data.as_ptr() as *const _, w!("\\VarFileInfo\\Translation"), &mut ptr, &mut len).as_bool() || len < 4 {
            return None;
        }
        let pair = std::slice::from_raw_parts(ptr as *const u16, 2);
        let key = HSTRING::from(format!("\\StringFileInfo\\{:04x}{:04x}\\FileDescription", pair[0], pair[1]));
        let mut text: *mut core::ffi::c_void = std::ptr::null_mut();
        let mut chars = 0u32;
        if !VerQueryValueW(data.as_ptr() as *const _, &key, &mut text, &mut chars).as_bool() || chars < 2 {
            return None;
        }
        let name = String::from_utf16_lossy(std::slice::from_raw_parts(text as *const u16, chars as usize - 1));
        let name = name.trim().to_string();
        if name.is_empty() || name.chars().count() > 40 {
            None
        } else {
            Some(name)
        }
    }
}

/* ---------- громкость звука прямо сейчас (для «танца» под музыку) ---------- */

/// Измеритель уровня на устройстве вывода по умолчанию. Держать в одном потоке.
pub struct Meter(IAudioMeterInformation);

impl Meter {
    pub fn open() -> Option<Self> {
        unsafe {
            let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
            let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
            device.Activate(CLSCTX_ALL, None).ok().map(Meter)
        }
    }

    /// Пиковый уровень звука за последний миг: 0 — тишина, 1 — максимум.
    pub fn peak(&self) -> Option<f32> {
        unsafe { self.0.GetPeakValue().ok() }
    }
}

/* ---------- вид окна, громкость, питание ---------- */

/// Скруглить углы окна (мини-окна сайтов). На Windows 11 это делает сама система — гладко;
/// на Windows 10 такого нет, там окно обрезается по скруглённой области.
pub fn round_corners(hwnd: isize, width: i32, height: i32, radius: i32) {
    use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWINDOWATTRIBUTE};
    use windows::Win32::Graphics::Gdi::{CreateRoundRectRgn, SetWindowRgn};
    let hwnd = HWND(hwnd as *mut core::ffi::c_void);
    unsafe {
        let round: u32 = 2; // DWMWCP_ROUND
        let by_system = DwmSetWindowAttribute(hwnd, DWMWINDOWATTRIBUTE(33), &round as *const u32 as *const _, 4).is_ok();
        if !by_system && width > 0 && height > 0 {
            let region = CreateRoundRectRgn(0, 0, width + 1, height + 1, radius * 2, radius * 2);
            SetWindowRgn(hwnd, region, true);
        }
    }
}

/// Поставить общую громкость, 0–100.
pub fn set_volume(percent: u8) -> bool {
    unsafe {
        let endpoint: Option<IAudioEndpointVolume> = (|| {
            let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
            enumerator.GetDefaultAudioEndpoint(eRender, eConsole).ok()?.Activate(CLSCTX_ALL, None).ok()
        })();
        match endpoint {
            Some(endpoint) => {
                let _ = endpoint.SetMute(false, std::ptr::null());
                endpoint.SetMasterVolumeLevelScalar(percent.min(100) as f32 / 100.0, std::ptr::null()).is_ok()
            }
            None => false,
        }
    }
}

/// Действия с питанием: "lock" · "sleep" · "restart" · "shutdown".
pub fn power_action(action: &str) {
    use std::os::windows::process::CommandExt;
    use windows::Win32::System::Power::SetSuspendState;
    use windows::Win32::System::Shutdown::LockWorkStation;
    const NO_WINDOW: u32 = 0x0800_0000;
    unsafe {
        match action {
            "lock" => {
                let _ = LockWorkStation();
            }
            "sleep" => {
                use windows::Win32::Foundation::BOOLEAN;
                let _ = SetSuspendState(BOOLEAN(0), BOOLEAN(0), BOOLEAN(0));
            }
            "restart" => {
                let _ = std::process::Command::new("shutdown").args(["/r", "/t", "0"]).creation_flags(NO_WINDOW).spawn();
            }
            "shutdown" => {
                let _ = std::process::Command::new("shutdown").args(["/s", "/t", "0"]).creation_flags(NO_WINDOW).spawn();
            }
            _ => {}
        }
    }
}

/* ---------- экран: снимок, цвет точки, картинка в буфер, текст с картинки ---------- */
/// Снимок основного монитора (на нём живёт островок).
pub fn screen_grab() -> Option<Shot> {
    let (w, h) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
    crate::eye::grab(0, 0, w, h, CAPTUREBLT.0)
}

/// Цвет точки экрана (координаты в пикселях экрана).
pub fn pixel_at(x: i32, y: i32) -> Option<[u8; 3]> {
    unsafe {
        let screen = GetDC(None);
        let color = GetPixel(screen, x, y).0;
        ReleaseDC(None, screen);
        if color == 0xFFFF_FFFF {
            return None;
        }
        Some([(color & 0xFF) as u8, ((color >> 8) & 0xFF) as u8, ((color >> 16) & 0xFF) as u8])
    }
}

const CF_DIB: u32 = 8;

/// Положить картинку в буфер обмена — её можно сразу вставить в чат или редактор.
pub fn set_clipboard_image(shot: &Shot) -> bool {
    let header = BITMAPINFOHEADER {
        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: shot.w as i32,
        biHeight: shot.h as i32, // снизу вверх, как ждёт буфер
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB.0,
        biSizeImage: (shot.w * shot.h * 4) as u32,
        ..Default::default()
    };
    let head = std::mem::size_of::<BITMAPINFOHEADER>();
    let mut data = vec![0u8; head + shot.rgba.len()];
    unsafe {
        std::ptr::copy_nonoverlapping(&header as *const BITMAPINFOHEADER as *const u8, data.as_mut_ptr(), head);
    }
    let row = (shot.w * 4) as usize;
    for y in 0..shot.h as usize {
        let from = &shot.rgba[y * row..(y + 1) * row];
        let to = head + (shot.h as usize - 1 - y) * row;
        for (i, p) in from.chunks_exact(4).enumerate() {
            data[to + i * 4] = p[2];
            data[to + i * 4 + 1] = p[1];
            data[to + i * 4 + 2] = p[0];
            data[to + i * 4 + 3] = 255;
        }
    }
    clip::put(CF_DIB, &data)
}

/// Распознать текст на картинке встроенным в Windows распознавателем (языки — из настроек системы).
pub fn ocr(shot: &Shot) -> Option<String> {
    ocr_best(shot).map(|(text, _)| text)
}

/// Распознать текст на всех языках распознавания, что стоят в Windows (сначала языки пользователя),
/// и взять самый правдоподобный результат (`crate::ocr_score`). Ответ — текст и язык («en-US», «ru»).
/// Так английский текст у пользователя с русской Windows распознаётся английским распознаванием, а не наоборот.
pub fn ocr_best(shot: &Shot) -> Option<(String, String)> {
    let bitmap = crate::eye::bitmap_of(shot)?;
    let mut best: Option<(i64, String, String)> = None;
    for (engine, tag) in crate::eye::engines() {
        let lines = crate::eye::lines_of(&engine, &bitmap, 1.0);
        let text = lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n");
        let score = crate::pick::score(&tag, &text);
        if best.as_ref().map_or(true, |(top, _, _)| score > *top) {
            best = Some((score, text, tag));
        }
    }
    best.map(|(_, text, tag)| (crate::pick::native(&text), tag))
}

/* ---------- игровой режим ---------- */
/// Полный путь программы на переднем плане: из него — название для «Дня в цифрах».
pub fn foreground_path() -> Option<String> {
    process_path(foreground_pid()?)
}

/// Программа Claude сейчас перед глазами.
pub fn claude_in_front() -> bool {
    foreground_path().is_some_and(|path| exe_name(&path) == "claude.exe")
}

/// Чьё окно на переднем плане: номер процесса.
pub fn foreground_pid() -> Option<u32> {
    let hwnd = unsafe { GetForegroundWindow() };
    (!hwnd.0.is_null()).then(|| pid_of(hwnd))
}

/// Заголовок и класс переднего окна: у браузера заголовок — это название вкладки, по классу видно игровой движок.
pub fn foreground_look() -> (String, String) {
    let hwnd = unsafe { GetForegroundWindow() };
    let (mut title, mut class) = ([0u16; 512], [0u16; 128]);
    let (t, c) = unsafe { (GetWindowTextW(hwnd, &mut title), GetClassNameW(hwnd, &mut class)) };
    (String::from_utf16_lossy(&title[..t.max(0) as usize]), String::from_utf16_lossy(&class[..c.max(0) as usize]))
}

/// Полный путь программы по номеру процесса.
pub fn process_path(pid: u32) -> Option<String> {
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 520];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, PROCESS_NAME_FORMAT(0), PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
        let _ = CloseHandle(handle);
        ok.then(|| String::from_utf16_lossy(&buf[..len as usize]))
    }
}

/// Человеческое название программы по пути: из свойств файла, иначе — имя файла без «.exe».
pub fn app_name(path: &str) -> String {
    file_description(path).unwrap_or_else(|| pretty(path.rsplit(['\\', '/']).next().unwrap_or(path).trim_end_matches(".exe")))
}

/// Сколько миллисекунд не было ни мыши, ни клавиатуры (во всей системе).
pub fn idle_ms() -> u32 {
    unsafe {
        let mut info = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        if !GetLastInputInfo(&mut info).as_bool() {
            return 0;
        }
        GetTickCount().wrapping_sub(info.dwTime)
    }
}

/// Местное время: год, месяц, день, час, минута.
pub fn local_time() -> [u32; 5] {
    let t = unsafe { GetLocalTime() };
    [t.wYear as u32, t.wMonth as u32, t.wDay as u32, t.wHour as u32, t.wMinute as u32]
}

/// Схема питания Windows: «Высокая производительность» или «Сбалансированная».
pub fn power_plan(high: bool) -> bool {
    use std::os::windows::process::CommandExt;
    const NO_WINDOW: u32 = 0x0800_0000;
    let scheme = if high { "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c" } else { "381b4222-f694-41f0-9685-ff5bb260df2e" };
    std::process::Command::new("powercfg")
        .args(["/setactive", scheme])
        .creation_flags(NO_WINDOW)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// Какая схема питания включена сейчас (её GUID) — после игры вернуть именно её, а не «Сбалансированную».
/// powercfg пишет на языке Windows, но GUID в строке одинаков на любом языке.
pub fn power_scheme() -> Option<String> {
    use std::os::windows::process::CommandExt;
    const NO_WINDOW: u32 = 0x0800_0000;
    let out = std::process::Command::new("powercfg").arg("/getactivescheme").creation_flags(NO_WINDOW).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    text.split(|c: char| !(c.is_ascii_hexdigit() || c == '-'))
        .find(|w| w.len() == 36 && w.matches('-').count() == 4)
        .map(|w| w.to_ascii_lowercase())
}

/// Включить схему питания по её GUID (ту, что была до игры).
pub fn power_set(guid: &str) -> bool {
    use std::os::windows::process::CommandExt;
    const NO_WINDOW: u32 = 0x0800_0000;
    if guid.len() != 36 || !guid.chars().all(|c| c.is_ascii_hexdigit() || c == '-') {
        return false;
    }
    std::process::Command::new("powercfg")
        .args(["/setactive", guid])
        .creation_flags(NO_WINDOW)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/* ---------- устройства вывода звука ---------- */
unsafe fn device_id(device: &IMMDevice) -> Option<String> {
    let id = device.GetId().ok()?;
    let text = id.to_string().ok();
    CoTaskMemFree(Some(id.0 as *const _));
    text
}

/// Все включённые устройства вывода: колонки, наушники, мониторы. Отмечено то, куда звук идёт сейчас.
pub fn audio_outputs() -> Vec<AudioOut> {
    unsafe {
        let Ok(enumerator) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) else {
            return Vec::new();
        };
        let current = enumerator.GetDefaultAudioEndpoint(eRender, eConsole).ok().and_then(|d| device_id(&d));
        let Ok(list) = enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) else { return Vec::new() };
        let mut out = Vec::new();
        for i in 0..list.GetCount().unwrap_or(0) {
            let Ok(device) = list.Item(i) else { continue };
            let Some(id) = device_id(&device) else { continue };
            let name = device
                .OpenPropertyStore(STGM_READ)
                .and_then(|store| store.GetValue(&PKEY_Device_FriendlyName))
                .map(|v| v.to_string())
                .unwrap_or_default();
            out.push(AudioOut { default: current.as_deref() == Some(id.as_str()), id, name });
        }
        out
    }
}

/// Сделать устройство звуком по умолчанию — как выбор в «Параметрах звука».
/// Открытого API для этого в Windows нет: работает недокументированный IPolicyConfig, им же пользуются SoundSwitch и EarTrumpet.
pub fn set_audio_output(id: &str) -> bool {
    use windows::core::{Interface, IUnknown, GUID, HRESULT};
    const CLSID_POLICY_CONFIG: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
    const IID_POLICY_CONFIG: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);
    type SetDefaultEndpoint = unsafe extern "system" fn(*mut core::ffi::c_void, PCWSTR, ERole) -> HRESULT;
    type Release = unsafe extern "system" fn(*mut core::ffi::c_void) -> u32;
    unsafe {
        let Ok(unknown) = CoCreateInstance::<_, IUnknown>(&CLSID_POLICY_CONFIG, None, CLSCTX_ALL) else { return false };
        let mut raw: *mut core::ffi::c_void = std::ptr::null_mut();
        if unknown.query(&IID_POLICY_CONFIG, &mut raw).is_err() || raw.is_null() {
            return false;
        }
        // Таблица методов: 3 от IUnknown, затем 10 методов форматов и свойств, 14-й — SetDefaultEndpoint.
        let vtable = *(raw as *const *const usize);
        let set: SetDefaultEndpoint = std::mem::transmute(*vtable.add(13));
        let release: Release = std::mem::transmute(*vtable.add(2));
        let wide = HSTRING::from(id);
        let mut ok = true;
        for role in [eConsole, eMultimedia, eCommunications] {
            ok &= set(raw, PCWSTR(wide.as_ptr()), role).is_ok();
        }
        release(raw);
        ok
    }
}
