//! Полка файлов и картинки в буфере. Файлы — через буфер обмена (как Ctrl+C / Ctrl+V в Проводнике), перетаскивание из островка
//! в другие окна, миниатюры и «показать в папке». Сами файлы остаются на месте — полка хранит только пути.

use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::{HANDLE, HGLOBAL, HWND, SIZE};
use windows::Win32::Graphics::Gdi::{
    DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
};
use windows::Win32::System::Com::{CoInitializeEx, CoTaskMemFree, CoUninitialize, IDataObject, COINIT_APARTMENTTHREADED};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE};
use windows::core::{implement, HRESULT};
use windows::Win32::Foundation::{BOOL, DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS, POINT, S_OK};
use windows::Win32::Foundation::{LPARAM, POINTL, TRUE};
use windows::Win32::System::Com::{DVASPECT_CONTENT, FORMATETC, TYMED_HGLOBAL};
use windows::Win32::System::Ole::{
    IDropSource, IDropSource_Impl, IDropTarget, IDropTarget_Impl, RegisterDragDrop, ReleaseStgMedium, RevokeDragDrop, DROPEFFECT,
    DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_NONE,
};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::System::SystemServices::{MODIFIERKEYS_FLAGS, MK_LBUTTON, MK_RBUTTON};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{
    DragQueryFileW, ILCreateFromPathW, ILFree, IShellItemImageFactory, SHCreateItemFromParsingName,
    SHCreateShellItemArrayFromIDLists, SHDoDragDrop, SHEmptyRecycleBinW, SHOpenFolderAndSelectItems, SHQueryRecycleBinW,
    BHID_DataObject, HDROP, SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHERB_NOSOUND, SHQUERYRBINFO, SIIGBF_ICONONLY, SIIGBF_RESIZETOFIT,
};
use windows::Win32::UI::Shell::{
    IEnumShellItems, IShellItem, SHGetKnownFolderItem, BHID_EnumItems, FOLDERID_AppsFolder, KF_FLAG_DEFAULT, SIGDN,
    SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING,
};
use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumChildWindows, GetClassNameW, GetCursorPos, GetSystemMetrics, GetWindowLongW, GetWindowThreadProcessId, SetWindowLongW,
    GWL_EXSTYLE, SM_SWAPBUTTON, WS_EX_LAYERED, WS_EX_TRANSPARENT,
};

const CF_HDROP: u32 = 15;
const CF_DIB: u32 = 8;

/// Оболочка Windows (миниатюры, Проводник) любит однопоточную квартиру COM — делаем работу в своём коротком потоке.
fn on_sta<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    std::thread::spawn(move || unsafe {
        let init = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let out = work();
        if init.is_ok() {
            CoUninitialize();
        }
        out
    })
    .join()
    .ok()
}

/// Программы из меню «Пуск» — папка оболочки «Приложения»: обычные и из Microsoft Store.
/// Пара: название (как в «Пуске», на языке Windows) и id для запуска и значка — shell:AppsFolder\<id>.
pub fn start_apps() -> Vec<(String, String)> {
    on_sta(|| unsafe { start_apps_now() }).unwrap_or_default()
}

unsafe fn start_apps_now() -> Vec<(String, String)> {
    let mut out = Vec::new();
    let Ok(folder) = SHGetKnownFolderItem::<_, IShellItem>(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None) else { return out };
    let Ok(items) = folder.BindToHandler::<_, IEnumShellItems>(None, &BHID_EnumItems) else { return out };
    let text = |item: &IShellItem, kind: SIGDN| -> String {
        match item.GetDisplayName(kind) {
            Ok(p) => {
                let s = p.to_string().unwrap_or_default();
                CoTaskMemFree(Some(p.0 as *const _));
                s
            }
            Err(_) => String::new(),
        }
    };
    while out.len() < 3000 {
        let mut got = [None];
        let mut n = 0u32;
        if items.Next(&mut got, Some(&mut n)).is_err() || n == 0 {
            break;
        }
        let Some(item) = got[0].take() else { break };
        let (name, id) = (text(&item, SIGDN_NORMALDISPLAY), text(&item, SIGDN_PARENTRELATIVEPARSING));
        if crate::useful_app(&name, &id) {
            out.push((name, id));
        }
    }
    out
}

/// Буфер обмена на миг бывает занят другой программой (история буфера Windows, удалённый рабочий стол, менеджеры буфера).
unsafe fn open_clipboard_within(ms: u64) -> bool {
    let until = std::time::Instant::now() + std::time::Duration::from_millis(ms);
    loop {
        if OpenClipboard(None).is_ok() {
            return true;
        }
        if std::time::Instant::now() >= until {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
}

/// Открыть, чтобы прочитать: ждём недолго — не вышло, Saar вернётся к буферу на следующем круге (`clipboard_ready`).
pub(crate) unsafe fn open_clipboard() -> bool {
    open_clipboard_within(150)
}

/// Открыть, чтобы положить своё: до секунды — человек уже нажал и рассчитывает, что снимок или текст скопирован.
pub(crate) unsafe fn take_clipboard() -> bool {
    open_clipboard_within(1000)
}

/// Свободен ли буфер: занятый нельзя прочитать, и новое копирование осталось бы незамеченным.
pub fn clipboard_ready() -> bool {
    unsafe {
        let ready = open_clipboard();
        if ready {
            let _ = CloseClipboard();
        }
        ready
    }
}

/// Пути файлов, скопированных в Проводнике (Ctrl+C).
pub fn clipboard_files() -> Vec<String> {
    let mut out = Vec::new();
    unsafe {
        if IsClipboardFormatAvailable(CF_HDROP).is_err() || !open_clipboard() {
            return out;
        }
        if let Ok(handle) = GetClipboardData(CF_HDROP) {
            let drop = HDROP(handle.0);
            let count = DragQueryFileW(drop, u32::MAX, None).min(200);
            for i in 0..count {
                let len = DragQueryFileW(drop, i, None) as usize;
                let mut buf = vec![0u16; len + 1];
                DragQueryFileW(drop, i, Some(buf.as_mut_slice()));
                out.push(String::from_utf16_lossy(&buf[..len]));
            }
        }
        let _ = CloseClipboard();
    }
    out
}

/// Картинка из буфера обмена (скриншот, скопированное фото) — для истории буфера островка.
pub fn clipboard_image() -> Option<crate::Shot> {
    unsafe {
        if IsClipboardFormatAvailable(CF_DIB).is_err() || !open_clipboard() {
            return None;
        }
        let shot = GetClipboardData(CF_DIB).ok().and_then(|handle| {
            let global = HGLOBAL(handle.0);
            let size = GlobalSize(global);
            let ptr = GlobalLock(global) as *const u8;
            if ptr.is_null() {
                return None;
            }
            let shot = if size >= 40 { crate::Shot::from_dib(std::slice::from_raw_parts(ptr, size)) } else { None };
            let _ = GlobalUnlock(global);
            shot
        });
        let _ = CloseClipboard();
        shot
    }
}

/// Положить файлы в буфер так же, как это делает Проводник: Ctrl+V вставит их в папку, Telegram или письмо.
pub fn set_clipboard_files(paths: &[String]) -> bool {
    if paths.is_empty() {
        return false;
    }
    // DROPFILES: смещение списка (4), точка (8), fNC (4), fWide (4) — 20 байт, затем пути через ноль и ещё один ноль в конце.
    const HEAD: usize = 20;
    let mut wide: Vec<u16> = Vec::new();
    for path in paths {
        wide.extend(path.encode_utf16());
        wide.push(0);
    }
    wide.push(0);
    let mut data = vec![0u8; HEAD + wide.len() * 2];
    data[0..4].copy_from_slice(&(HEAD as u32).to_le_bytes());
    data[16..20].copy_from_slice(&1u32.to_le_bytes());
    for (i, c) in wide.iter().enumerate() {
        data[HEAD + i * 2..HEAD + i * 2 + 2].copy_from_slice(&c.to_le_bytes());
    }
    unsafe {
        if !take_clipboard() {
            return false;
        }
        let mut ok = false;
        if EmptyClipboard().is_ok() {
            if let Ok(global) = GlobalAlloc(GMEM_MOVEABLE, data.len()) {
                let ptr = GlobalLock(global) as *mut u8;
                if !ptr.is_null() {
                    std::ptr::copy_nonoverlapping(data.as_ptr(), ptr, data.len());
                    let _ = GlobalUnlock(global);
                    ok = SetClipboardData(CF_HDROP, HANDLE(global.0)).is_ok();
                }
            }
        }
        let _ = CloseClipboard();
        ok
    }
}

/// Полные идентификаторы оболочки для путей (освобождать через ILFree).
unsafe fn pidls(paths: &[String]) -> Vec<*mut ITEMIDLIST> {
    paths
        .iter()
        .filter_map(|path| {
            let wide = HSTRING::from(path.as_str());
            let pidl = ILCreateFromPathW(PCWSTR(wide.as_ptr()));
            (!pidl.is_null()).then_some(pidl)
        })
        .collect()
}

/// Источник перетаскивания: как стандартный, но если кнопку отпустили, а курсор так и не уехал от места,
/// где перетаскивание началось (быстрый рывок), — отмена, а не «бросить файл туда, что под курсором».
#[implement(IDropSource)]
struct DragSource {
    origin: POINT,
}

fn cursor_now() -> POINT {
    let mut p = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut p);
    }
    p
}

impl IDropSource_Impl for DragSource_Impl {
    fn QueryContinueDrag(&self, escape: BOOL, keys: MODIFIERKEYS_FLAGS) -> HRESULT {
        if escape.as_bool() {
            return DRAGDROP_S_CANCEL;
        }
        if keys.0 & (MK_LBUTTON.0 | MK_RBUTTON.0) != 0 {
            return S_OK;
        }
        let p = cursor_now();
        let (dx, dy) = (p.x - self.origin.x, p.y - self.origin.y);
        if dx * dx + dy * dy >= 12 * 12 { DRAGDROP_S_DROP } else { DRAGDROP_S_CANCEL }
    }

    fn GiveFeedback(&self, _effect: DROPEFFECT) -> HRESULT {
        DRAGDROP_S_USEDEFAULTCURSORS
    }
}

/// Перетащить файлы из островка в другое окно (Проводник, Telegram, браузер).
/// Вызывать в главном потоке окна, пока кнопка мыши ещё нажата: Windows сама ведёт перетаскивание до отпускания.
/// Разрешено только копирование и ярлык: исходные файлы никуда не переезжают.
/// Ответ: действие (0 — отменено, 1 — копия, 4 — ярлык) или почему перетаскивание не началось.
pub fn drag_files(hwnd: isize, paths: &[String]) -> Result<u32, String> {
    unsafe {
        // Состояние кнопки — только для журнала: от быстрого рывка защищает свой источник (DragSource).
        let button = if GetSystemMetrics(SM_SWAPBUTTON) != 0 { 2 } else { 1 };
        let pressed = GetAsyncKeyState(button) as u16;
        let list = pidls(paths);
        if list.is_empty() {
            return Err(crate::say!("файлов нет на месте", "the files are gone"));
        }
        let consts: Vec<*const ITEMIDLIST> = list.iter().map(|p| *p as *const ITEMIDLIST).collect();
        let window = HWND(hwnd as _);
        // Пока тянем, островок не должен ловить файл сам и закрывать собой окна позади:
        // делаем его «сквозным», после — возвращаем как было.
        let style = if hwnd != 0 { GetWindowLongW(window, GWL_EXSTYLE) } else { 0 };
        if hwnd != 0 {
            SetWindowLongW(window, GWL_EXSTYLE, style | (WS_EX_TRANSPARENT.0 | WS_EX_LAYERED.0) as i32);
        }
        let result = SHCreateShellItemArrayFromIDLists(&consts)
            .map_err(|e| format!("список: {e}"))
            .and_then(|array| array.BindToHandler::<_, IDataObject>(None, &BHID_DataObject).map_err(|e| format!("данные: {e}")))
            .and_then(|data| {
                let source: IDropSource = DragSource { origin: cursor_now() }.into();
                SHDoDragDrop(window, &data, &source, DROPEFFECT_COPY | DROPEFFECT_LINK).map_err(|e| format!("перетаскивание: {e} (кнопка {pressed:#06x})"))
            });
        if hwnd != 0 {
            SetWindowLongW(window, GWL_EXSTYLE, style);
        }
        for pidl in list {
            ILFree(Some(pidl as *const ITEMIDLIST));
        }
        result.map(|effect| effect.0)
    }
}

/// Открыть папку с файлом и выделить его в Проводнике.
pub fn show_in_folder(path: &str) -> bool {
    let path = path.to_string();
    on_sta(move || unsafe {
        let list = pidls(&[path]);
        let Some(pidl) = list.first() else { return false };
        let ok = SHOpenFolderAndSelectItems(*pidl as *const ITEMIDLIST, None, 0).is_ok();
        ILFree(Some(*pidl as *const ITEMIDLIST));
        ok
    })
    .unwrap_or(false)
}

/// Миниатюра файла в PNG: у картинок и видео — превью, у остальных — значок типа файла.
pub fn file_thumb(path: &str, size: i32) -> Option<Vec<u8>> {
    let path = path.to_string();
    on_sta(move || thumb_now(&path, size)).flatten()
}

fn thumb_now(path: &str, size: i32) -> Option<Vec<u8>> {
    unsafe {
        let wide = HSTRING::from(path);
        let factory: IShellItemImageFactory = SHCreateItemFromParsingName(PCWSTR(wide.as_ptr()), None).ok()?;
        // На только что включённом ПК Windows первый раз отвечает ошибкой, а через миг рисует; не вышло совсем — хотя бы значок.
        let bitmap = [(0, SIIGBF_RESIZETOFIT), (300, SIIGBF_RESIZETOFIT), (0, SIIGBF_ICONONLY)].into_iter().find_map(|(wait, how)| {
            std::thread::sleep(std::time::Duration::from_millis(wait));
            factory.GetImage(SIZE { cx: size, cy: size }, how).ok()
        })?;
        let mut info = BITMAP::default();
        GetObjectW(bitmap, std::mem::size_of::<BITMAP>() as i32, Some(&mut info as *mut BITMAP as *mut _));
        let (w, h) = (info.bmWidth, info.bmHeight.abs());
        if w <= 0 || h <= 0 || w > 1024 || h > 1024 {
            let _ = DeleteObject(bitmap);
            return None;
        }
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        let mut bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h, // сверху вниз
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let hdc = GetDC(None);
        let lines = GetDIBits(hdc, bitmap, 0, h as u32, Some(rgba.as_mut_ptr() as *mut _), &mut bmi, DIB_RGB_COLORS);
        ReleaseDC(None, hdc);
        let _ = DeleteObject(bitmap);
        if lines == 0 {
            return None;
        }
        // BGRA → RGBA; у фото прозрачности нет вовсе — тогда картинка непрозрачная.
        // Края значков оставляем как есть: на тёмном островке тёмная кайма незаметна, а светлая была бы видна.
        let no_alpha = rgba.chunks_exact(4).all(|p| p[3] == 0);
        for p in rgba.chunks_exact_mut(4) {
            p.swap(0, 2);
            if no_alpha {
                p[3] = 255;
            }
        }
        let shot = crate::Shot { w: w as u32, h: h as u32, rgba };
        shot.png()
    }
}

/// Корзина на всех дисках: (байт, файлов). None — Windows не ответила.
pub fn recycle_bin() -> Option<(u64, u64)> {
    let mut info = SHQUERYRBINFO { cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
    unsafe { SHQueryRecycleBinW(None, &mut info) }.ok()?;
    Some((info.i64Size.max(0) as u64, info.i64NumItems.max(0) as u64))
}

/// Очистить корзину на всех дисках — без окна подтверждения Windows: подтверждение уже было в островке.
pub fn empty_recycle_bin() -> bool {
    let empty = recycle_bin().is_some_and(|(_, items)| items == 0);
    empty || unsafe { SHEmptyRecycleBinW(None, None, SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND) }.is_ok()
}

/* ---------- приём файлов на островок ---------- */

/// Что сообщает приёмник: «enter» (файлы над островком), «leave» (унесли мимо), «drop» (отпустили).
pub type FileDragHandler = std::sync::Arc<dyn Fn(&'static str, Vec<String>) + Send + Sync>;

/// Свой приёмник файлов: принимает только файлы (CF_HDROP) и только копией.
#[implement(IDropTarget)]
struct DropTarget {
    on: FileDragHandler,
    valid: std::cell::Cell<bool>,
}

fn paths_of(data: Option<&IDataObject>) -> Vec<String> {
    let mut out = Vec::new();
    let Some(data) = data else { return out };
    let format = FORMATETC { cfFormat: CF_HDROP as u16, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 };
    unsafe {
        if let Ok(mut medium) = data.GetData(&format) {
            let drop = HDROP(medium.u.hGlobal.0);
            let count = DragQueryFileW(drop, u32::MAX, None).min(200);
            for i in 0..count {
                let len = DragQueryFileW(drop, i, None) as usize;
                let mut buf = vec![0u16; len + 1];
                DragQueryFileW(drop, i, Some(buf.as_mut_slice()));
                out.push(String::from_utf16_lossy(&buf[..len]));
            }
            ReleaseStgMedium(&mut medium);
        }
    }
    out
}

impl IDropTarget_Impl for DropTarget_Impl {
    fn DragEnter(&self, data: Option<&IDataObject>, _keys: MODIFIERKEYS_FLAGS, _pt: &POINTL, effect: *mut DROPEFFECT) -> windows::core::Result<()> {
        let paths = paths_of(data);
        self.valid.set(!paths.is_empty());
        unsafe { *effect = if paths.is_empty() { DROPEFFECT_NONE } else { DROPEFFECT_COPY } };
        (self.on)("enter", paths);
        Ok(())
    }

    fn DragOver(&self, _keys: MODIFIERKEYS_FLAGS, _pt: &POINTL, effect: *mut DROPEFFECT) -> windows::core::Result<()> {
        unsafe { *effect = if self.valid.get() { DROPEFFECT_COPY } else { DROPEFFECT_NONE } };
        Ok(())
    }

    fn DragLeave(&self) -> windows::core::Result<()> {
        if self.valid.replace(false) {
            (self.on)("leave", Vec::new());
        }
        Ok(())
    }

    fn Drop(&self, data: Option<&IDataObject>, _keys: MODIFIERKEYS_FLAGS, _pt: &POINTL, effect: *mut DROPEFFECT) -> windows::core::Result<()> {
        let paths = paths_of(data);
        self.valid.set(false);
        unsafe { *effect = if paths.is_empty() { DROPEFFECT_NONE } else { DROPEFFECT_COPY } };
        (self.on)("drop", paths);
        Ok(())
    }
}

unsafe extern "system" fn collect_window(hwnd: HWND, list: LPARAM) -> BOOL {
    (*(list.0 as *mut Vec<HWND>)).push(hwnd);
    TRUE
}

fn class_of(hwnd: HWND) -> String {
    let mut buf = [0u16; 64];
    let len = unsafe { GetClassNameW(hwnd, &mut buf) }.max(0) as usize;
    String::from_utf16_lossy(&buf[..len])
}

/// Поставить свой приёмник на окно островка и все окна внутри него (вместо встроенного).
/// Вызывать в главном потоке. Ответ — для журнала: какие окна и получилось ли.
pub fn accept_files(hwnd: isize, on: FileDragHandler) -> Vec<String> {
    let target: IDropTarget = DropTarget { on, valid: std::cell::Cell::new(false) }.into();
    let top = HWND(hwnd as _);
    let mut windows = vec![top];
    unsafe {
        let _ = EnumChildWindows(top, Some(collect_window), LPARAM(&mut windows as *mut Vec<HWND> as isize));
    }
    // И окна процесса WebView2 внутри островка: Windows ищет приёмник с самого нижнего окна под курсором.
    let me = unsafe { GetCurrentProcessId() };
    let mut log = Vec::new();
    for window in windows {
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(window, Some(&mut pid as *mut u32)) };
        let revoked = unsafe { RevokeDragDrop(window) }.is_ok();
        let ok = unsafe { RegisterDragDrop(window, &target) }.is_ok();
        log.push(format!("{}{}{}{}", class_of(window), if pid == me { "" } else { "@" }, if revoked { "~" } else { "" }, if ok { "+" } else { "!" }));
    }
    log
}
