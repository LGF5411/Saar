//! Игровая строка: разрешение Windows на счётчик кадров, пинг, монитор игры.
//!
//! Кадры игр Windows отдаёт через ETW только администратору или участнику группы
//! «Пользователи журналов производительности» (Performance Log Users, S-1-5-32-559) —
//! так же получает FPS и Xbox Game Bar. В игры ничего не внедряется: античиты это не трогает.
use std::ffi::c_void;
use std::mem::size_of;
use windows::core::{HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, GetLastError, BOOL, HANDLE, HLOCAL, LocalFree};
use windows::Win32::Globalization::GetUserDefaultGeoName;
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::NetworkManagement::IpHelper::{IcmpCloseHandle, IcmpCreateFile, IcmpSendEcho, ICMP_ECHO_REPLY};
use windows::Win32::NetworkManagement::NetManagement::{
    NetApiBufferFree, NetLocalGroupAddMembers, NetLocalGroupGetMembers, LOCALGROUP_MEMBERS_INFO_0, MAX_PREFERRED_LENGTH,
};
use windows::Win32::Security::Authorization::{ConvertSidToStringSidW, ConvertStringSidToSidW};
use windows::Win32::Security::{
    CheckTokenMembership, EqualSid, GetTokenInformation, LookupAccountSidW, TokenElevation, TokenUser, PSID, SID_NAME_USE,
    TOKEN_ELEVATION, TOKEN_QUERY, TOKEN_USER,
};
use windows::Win32::System::Threading::{GetCurrentProcess, GetExitCodeProcess, OpenProcessToken, WaitForSingleObject};
use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId, SW_HIDE};

/// Группа «Пользователи журналов производительности».
const PERF_LOG_USERS: &str = "S-1-5-32-559";
/// ERROR_MEMBER_IN_ALIAS: пользователь уже в группе.
const ALREADY_MEMBER: u32 = 1378;

/// SID, выделенный Windows (ConvertStringSidToSidW): освобождается сам.
struct LocalSid(PSID);
impl Drop for LocalSid {
    fn drop(&mut self) {
        unsafe {
            let _ = LocalFree(HLOCAL(self.0 .0));
        }
    }
}

fn sid_from(text: &str) -> Option<LocalSid> {
    unsafe {
        let mut sid = PSID::default();
        ConvertStringSidToSidW(&HSTRING::from(text), &mut sid).ok()?;
        (!sid.0.is_null()).then_some(LocalSid(sid))
    }
}

/// Токен своего процесса (только чтение).
fn own_token() -> Option<HANDLE> {
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).ok()?;
        Some(token)
    }
}

fn elevated(token: HANDLE) -> bool {
    unsafe {
        let mut info = TOKEN_ELEVATION::default();
        let mut len = 0u32;
        GetTokenInformation(token, TokenElevation, Some(&mut info as *mut _ as *mut c_void), size_of::<TOKEN_ELEVATION>() as u32, &mut len).is_ok()
            && info.TokenIsElevated != 0
    }
}

/// SID текущего пользователя строкой («S-1-5-21-…»): его передаём копии Saar, запущенной от администратора.
pub fn user_sid() -> Option<String> {
    unsafe {
        let token = own_token()?;
        let mut len = 0u32;
        let _ = GetTokenInformation(token, TokenUser, None, 0, &mut len);
        // u64 — чтобы TOKEN_USER (в нём указатель) лёг по выравниванию.
        let mut buf = vec![0u64; (len as usize).div_ceil(8).max(1)];
        let ok = GetTokenInformation(token, TokenUser, Some(buf.as_mut_ptr() as *mut c_void), len, &mut len).is_ok();
        let _ = CloseHandle(token);
        if !ok {
            return None;
        }
        let user = &*(buf.as_ptr() as *const TOKEN_USER);
        let mut text = PWSTR::null();
        ConvertSidToStringSidW(user.User.Sid, &mut text).ok()?;
        let out = text.to_string().ok();
        let _ = LocalFree(HLOCAL(text.0 as *mut c_void));
        out
    }
}

/// Имя учётной записи или группы по SID (у группы оно на языке Windows: «Пользователи журналов производительности»).
fn account_name(sid: PSID) -> Option<String> {
    unsafe {
        let (mut n, mut d) = (0u32, 0u32);
        let mut kind = SID_NAME_USE::default();
        let _ = LookupAccountSidW(PCWSTR::null(), sid, PWSTR::null(), &mut n, PWSTR::null(), &mut d, &mut kind);
        if n == 0 {
            return None;
        }
        let mut name = vec![0u16; n as usize];
        let mut domain = vec![0u16; d.max(1) as usize];
        LookupAccountSidW(PCWSTR::null(), sid, PWSTR(name.as_mut_ptr()), &mut n, PWSTR(domain.as_mut_ptr()), &mut d, &mut kind).ok()?;
        Some(String::from_utf16_lossy(&name[..n as usize]))
    }
}

/// Есть ли учётная запись в группе (даже если Windows ещё не применила это ко входу).
fn account_in_group(user: PSID, group: &str) -> bool {
    unsafe {
        let mut buf: *mut u8 = std::ptr::null_mut();
        let (mut read, mut total) = (0u32, 0u32);
        let rc = NetLocalGroupGetMembers(PCWSTR::null(), &HSTRING::from(group), 0, &mut buf, MAX_PREFERRED_LENGTH, &mut read, &mut total, None);
        if buf.is_null() {
            return false;
        }
        let found = rc == 0
            && std::slice::from_raw_parts(buf as *const LOCALGROUP_MEMBERS_INFO_0, read as usize).iter().any(|m| EqualSid(m.lgrmi0_sid, user).is_ok());
        NetApiBufferFree(Some(buf as *const c_void));
        found
    }
}

/// Можно ли читать кадры игр. "ok" — можно (участник группы или программа запущена от администратора);
/// "relogin" — в группу уже добавлен, Windows применит это после выхода из учётной записи и входа;
/// "none" — нужно разрешение.
pub fn perf_access() -> &'static str {
    let Some(group) = sid_from(PERF_LOG_USERS) else { return "none" };
    if let Some(token) = own_token() {
        let admin = elevated(token);
        unsafe {
            let _ = CloseHandle(token);
        }
        if admin {
            return "ok";
        }
    }
    let mut member = BOOL(0);
    // Пустой токен — Windows берёт токен этого потока или процесса.
    if unsafe { CheckTokenMembership(HANDLE::default(), group.0, &mut member) }.is_ok() && member.as_bool() {
        return "ok";
    }
    let added = match (user_sid().and_then(|s| sid_from(&s)), account_name(group.0)) {
        (Some(user), Some(name)) => account_in_group(user.0, &name),
        _ => false,
    };
    if added {
        "relogin"
    } else {
        "none"
    }
}

/// Добавить пользователя (SID строкой) в группу «Пользователи журналов производительности».
/// Работает только с правами администратора — в копии Saar, запущенной через окно UAC.
/// Ok — добавлен или уже был в группе; Err — код ошибки Windows.
pub fn perf_access_grant(user: &str) -> Result<(), u32> {
    let group = sid_from(PERF_LOG_USERS).ok_or(1u32)?;
    let user = sid_from(user).ok_or(87u32)?;      // ERROR_INVALID_PARAMETER
    let name = account_name(group.0).ok_or(1332u32)?;      // ERROR_NONE_MAPPED
    let info = LOCALGROUP_MEMBERS_INFO_0 { lgrmi0_sid: user.0 };
    let rc = unsafe { NetLocalGroupAddMembers(PCWSTR::null(), &HSTRING::from(name.as_str()), 0, &info as *const _ as *const u8, 1) };
    match rc {
        0 | ALREADY_MEMBER => Ok(()),
        code => Err(code),
    }
}

/// Запустить программу с правами администратора (Windows покажет окно UAC) и дождаться её.
/// Ok(код выхода). Err(1223) — в окне UAC нажали «Нет»; другое Err — код ошибки Windows.
pub fn run_elevated(exe: &str, args: &str, wait_ms: u32) -> Result<u32, u32> {
    let (verb, file, params) = (HSTRING::from("runas"), HSTRING::from(exe), HSTRING::from(args));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        lpVerb: PCWSTR(verb.as_ptr()),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(params.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    unsafe {
        if ShellExecuteExW(&mut info).is_err() {
            return Err(GetLastError().0);
        }
        if info.hProcess.is_invalid() {
            return Ok(0);
        }
        let _ = WaitForSingleObject(info.hProcess, wait_ms);
        let mut code = 0u32;
        let _ = GetExitCodeProcess(info.hProcess, &mut code);
        let _ = CloseHandle(info.hProcess);
        Ok(code)
    }
}

/// Страна из «Региона» Windows двумя буквами («EE»); не узнали — пустая строка.
pub fn country() -> String {
    let mut name = [0u16; 16];
    let len = unsafe { GetUserDefaultGeoName(&mut name) };
    String::from_utf16_lossy(&name[..(len.max(1) as usize - 1).min(name.len())])
}

/// Стоит ли программа, которая открывает ссылки вида «steam://…».
pub fn handles_links(protocol: &str) -> bool {
    use winreg::{enums::HKEY_CLASSES_ROOT, RegKey};
    RegKey::predef(HKEY_CLASSES_ROOT)
        .open_subkey(format!("{protocol}\\shell\\open\\command"))
        .and_then(|key| key.get_value::<String, _>(""))
        .is_ok_and(|command| !command.trim().is_empty())
}

/// Пинг (эхо-запрос ICMP) до адреса: время ответа в мс. Обычному пользователю Windows это разрешает.
pub fn ping_ms(ip: [u8; 4], timeout_ms: u32) -> Option<u32> {
    unsafe {
        let handle = IcmpCreateFile().ok()?;
        let data = *b"saar ping 16 b..";
        // Ответ: заголовок, данные и запас; u64 — выравнивание под указатель внутри ICMP_ECHO_REPLY.
        let mut reply = vec![0u64; (size_of::<ICMP_ECHO_REPLY>() + data.len() + 64) / 8];
        let n = IcmpSendEcho(
            handle,
            u32::from_ne_bytes(ip),
            data.as_ptr() as *const c_void,
            data.len() as u16,
            None,
            reply.as_mut_ptr() as *mut c_void,
            (reply.len() * 8) as u32,
            timeout_ms,
        );
        let out = if n > 0 {
            let echo = &*(reply.as_ptr() as *const ICMP_ECHO_REPLY);
            (echo.Status == 0).then_some(echo.RoundTripTime)
        } else {
            None
        };
        let _ = IcmpCloseHandle(handle);
        out
    }
}

/// Жива ли ещё игра по номеру её процесса: Some — Windows ответила; None — не дала спросить
/// (защищённая игра) или номера нет, тогда судят по имени файла. Alt+Tab — не конец игры, закрыл — конец.
pub fn pid_alive(pid: u32) -> Option<bool> {
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    const STILL_ACTIVE: u32 = 259;
    const ERROR_INVALID_PARAMETER: u32 = 87;
    if pid == 0 {
        return None;
    }
    unsafe {
        match OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            Ok(handle) => {
                let mut code = 0u32;
                let ok = GetExitCodeProcess(handle, &mut code).is_ok();
                let _ = CloseHandle(handle);
                ok.then_some(code == STILL_ACTIVE)
            }
            // Такого процесса уже нет — Windows отвечает «неверный параметр»; «нет доступа» — не знаем.
            Err(e) => (e.code() == windows::core::HRESULT::from_win32(ERROR_INVALID_PARAMETER)).then_some(false),
        }
    }
}

/// Игра на переднем плане: id её процесса и монитор, на котором она (x, y, ширина, высота в пикселях экрана).
pub fn foreground_game() -> Option<(u32, [i32; 4])> {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info).as_bool() {
            return None;
        }
        let m = info.rcMonitor;
        Some((pid, [m.left, m.top, m.right - m.left, m.bottom - m.top]))
    }
}
