//! Печатать там, где курсор: Windows получает текст как нажатия клавиш, поэтому он ложится в любую программу, а буфер обмена
//! остаётся как был. Enter не нажимается никогда: отправляет человек сам.
use crate::game::elevated;
use std::time::Duration;
use windows::core::{Interface, VARIANT};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Security::TOKEN_QUERY;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::Win32::UI::Accessibility::{IAccessible, ObjectFromLresult};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, VIRTUAL_KEY,
    VK_CONTROL, VK_LBUTTON, VK_LWIN, VK_MENU, VK_RBUTTON, VK_RETURN, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetForegroundWindow, GetGUIThreadInfo, GetParent, GetSystemMetrics, GetWindowThreadProcessId, SendMessageTimeoutW, GUITHREADINFO, OBJID_CARET,
    SMTO_ABORTIFHUNG, SM_SWAPBUTTON, WM_GETOBJECT,
};

/// Можно ли печатать в окно, которое сейчас впереди: "" — можно, "desktop" — впереди рабочий стол или панель задач,
/// "button" — выделена кнопка, "field" — курсор не в поле, "admin" — программа запущена от администратора, и Windows не пускает
/// к ней чужие нажатия.
pub fn typing_blocked() -> &'static str {
    let (_, class) = crate::foreground_look();
    if class.is_empty() || matches!(class.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd") {
        return "desktop";
    }
    if let Some((focus, class)) = focused() {
        if is_button(&class) {
            return "button";
        }
        if no_field(focus, &class) {
            return "field";
        }
    }
    let same = unsafe { is_elevated(GetCurrentProcess()) } == Some(true);
    if !same && crate::foreground_pid().is_some_and(|pid| over_us(pid)) {
        return "admin";
    }
    ""
}

/// Окно с фокусом и имя его класса маленькими буквами.
fn focused() -> Option<(HWND, String)> {
    let mut info = GUITHREADINFO { cbSize: std::mem::size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    unsafe {
        let thread = GetWindowThreadProcessId(GetForegroundWindow(), None);
        GetGUIThreadInfo(thread, &mut info).ok()?;
    }
    (!info.hwndFocus.is_invalid()).then(|| (info.hwndFocus, class_of(info.hwndFocus)))
}

fn class_of(hwnd: HWND) -> String {
    let mut name = [0u16; 64];
    let len = unsafe { GetClassNameW(hwnd, &mut name) }.max(0) as usize;
    String::from_utf16_lossy(&name[..len]).to_lowercase()
}

/// Выделена кнопка — чаще всего это вопрос «Сохранить изменения?». Слова печатать некуда, а одна буква нажала бы в нём «Да» или «Нет».
fn is_button(class: &str) -> bool {
    // У Windows Forms своё имя: «WindowsForms10.BUTTON.app.0.…».
    class == "button" || class.starts_with("windowsforms10.button.")
}

/// Поля для текста точно нет: список файлов в Проводнике, где буквы прыгали бы по именам, или страница в браузере, где они нажимали
/// бы клавиши сайта, а сказанное пропало бы. Про программу, по которой этого не видно, — false: печатаем, как раньше.
fn no_field(focus: HWND, class: &str) -> bool {
    let plain = class.strip_prefix("windowsforms10.").and_then(|c| c.split('.').next()).unwrap_or(class);
    if matches!(plain, "syslistview32" | "systreeview32" | "listbox") {
        return true;
    }
    if class == "directuihwnd" {
        return unsafe { GetParent(focus) }.is_ok_and(|parent| class_of(parent) == "shelldll_defview");
    }
    class.starts_with("chrome_widgetwin_") && caret_width(focus) == Some(0)
}

/// Ширина курсора в программе на Chromium (браузеры, Discord, VS Code, Claude): 1 — стоит в поле, 0 — поля нет. Проверено на Edge
/// и Chrome в обеих Windows (25.12). Такой вопрос ничего в них не включает, а UI Automation заставила бы браузер описывать страницы.
fn caret_width(hwnd: HWND) -> Option<i32> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        // Программа зависла — не ждать её: диктовка важнее.
        let mut answer = 0usize;
        let sent = SendMessageTimeoutW(hwnd, WM_GETOBJECT, WPARAM(0), LPARAM(OBJID_CARET.0 as isize), SMTO_ABORTIFHUNG, 300, Some(&mut answer));
        if sent.0 == 0 || answer == 0 {
            return None;
        }
        let mut caret: Option<IAccessible> = None;
        ObjectFromLresult(LRESULT(answer as isize), &IAccessible::IID, WPARAM(0), &mut caret as *mut _ as *mut *mut std::ffi::c_void).ok()?;
        let (mut x, mut y, mut wide, mut high) = (0, 0, 0, 0);
        caret?.accLocation(&mut x, &mut y, &mut wide, &mut high, &VARIANT::from(0)).ok()?;
        Some(wide)
    }
}

/// Программа с правами администратора. Не дают даже спросить — тоже она.
fn over_us(pid: u32) -> bool {
    unsafe {
        let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return true };
        let answer = is_elevated(process);
        let _ = CloseHandle(process);
        answer.unwrap_or(true)
    }
}

unsafe fn is_elevated(process: HANDLE) -> Option<bool> {
    let mut token = HANDLE::default();
    OpenProcessToken(process, TOKEN_QUERY, &mut token).ok()?;
    let answer = elevated(token);
    let _ = CloseHandle(token);
    Some(answer)
}

/// Отпущены ли Ctrl, Alt, Shift и Win: с ними буквы стали бы командами программы.
pub fn keys_free() -> bool {
    [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN].iter().all(|key| unsafe { GetAsyncKeyState(key.0 as i32) } >= 0)
}

/// Держат ли главную кнопку мыши (у левшей это правая).
pub fn mouse_held() -> bool {
    unsafe {
        let button = if GetSystemMetrics(SM_SWAPBUTTON) != 0 { VK_RBUTTON } else { VK_LBUTTON };
        GetAsyncKeyState(button.0 as i32) < 0
    }
}

/// Нажимали ли Enter с прошлого вопроса: сообщение ушло, и новое начинается без пробела.
pub fn enter_pressed() -> bool {
    let state = unsafe { GetAsyncKeyState(VK_RETURN.0 as i32) };
    state & 1 != 0
}

/// Напечатать текст в окно `hwnd`. false — окно сменилось или Windows не приняла нажатия.
pub fn type_text(hwnd: isize, text: &str) -> bool {
    let units: Vec<u16> = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect::<String>().encode_utf16().collect();
    // Понемногу: целую страницу разом старые программы теряют кусками.
    for piece in units.chunks(40) {
        if crate::foreground_window() != hwnd {
            return false;
        }
        let presses: Vec<INPUT> = piece.iter().flat_map(|unit| [key(*unit, KEYEVENTF_UNICODE), key(*unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP)]).collect();
        if unsafe { SendInput(&presses, std::mem::size_of::<INPUT>() as i32) } as usize != presses.len() {
            return false;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    true
}

fn key(unit: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(0), wScan: unit, dwFlags: flags, time: 0, dwExtraInfo: 0 } } }
}
