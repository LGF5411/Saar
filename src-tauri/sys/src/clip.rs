//! Доступ к буферу обмена: открыть, дождавшись очереди, и положить своё. Открываем от имени своего невидимого окна: «ничьих»
//! (без окна) Windows пускает в буфер по двое, второй отбирает его у первого на полпути — и снимок пропадает.

use std::sync::{Mutex, MutexGuard, TryLockError};
use std::time::{Duration, Instant};
use windows::core::w;
use windows::Win32::Foundation::{GlobalFree, HANDLE, HWND};
use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, HWND_MESSAGE, WINDOW_EX_STYLE, WINDOW_STYLE};

/// Открытый буфер обмена. Перестал быть нужен — закрывается сам.
pub(crate) struct Clip {
    own: HWND,
    _turn: MutexGuard<'static, ()>,
}

impl Clip {
    /// Открыть, чтобы прочитать: ждём недолго — не вышло, Saar вернётся к буферу на следующем круге (`clipboard_ready`).
    pub(crate) fn read() -> Option<Clip> {
        Clip::within(150)
    }

    /// Буфер обмена на миг бывает занят другой программой (история буфера Windows, удалённый рабочий стол, менеджеры
    /// буфера) или другим потоком самого Saar.
    fn within(ms: u64) -> Option<Clip> {
        static TURN: Mutex<()> = Mutex::new(());
        let own = unsafe {
            CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!(""), WINDOW_STYLE(0), 0, 0, 0, 0, HWND_MESSAGE, None, None, None)
        }
        .ok()?;
        let until = Instant::now() + Duration::from_millis(ms);
        loop {
            let turn = match TURN.try_lock() {
                Ok(turn) => Some(turn),
                Err(TryLockError::Poisoned(turn)) => Some(turn.into_inner()),
                Err(TryLockError::WouldBlock) => None,
            };
            if let Some(_turn) = turn.filter(|_| unsafe { OpenClipboard(own) }.is_ok()) {
                return Some(Clip { own, _turn });
            }
            if Instant::now() >= until {
                let _ = unsafe { DestroyWindow(own) };
                return None;
            }
            std::thread::sleep(Duration::from_millis(15));
        }
    }
}

impl Drop for Clip {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseClipboard();
            let _ = DestroyWindow(self.own);
        }
    }
}

/// Положить в буфер вместо прежнего: формат и байты. Занятый буфер ждём до секунды — человек уже нажал и рассчитывает,
/// что снимок или текст скопирован. Память готовим заранее: сам буфер тогда занят лишь на миг.
pub(crate) fn put(format: u32, data: &[u8]) -> bool {
    unsafe {
        let Ok(global) = GlobalAlloc(GMEM_MOVEABLE, data.len()) else { return false };
        let ptr = GlobalLock(global) as *mut u8;
        let filled = !ptr.is_null();
        if filled {
            std::ptr::copy_nonoverlapping(data.as_ptr(), ptr, data.len());
            let _ = GlobalUnlock(global);
        }
        let ok = filled && Clip::within(1000).is_some_and(|_clip| EmptyClipboard().is_ok() && SetClipboardData(format, HANDLE(global.0)).is_ok());
        if !ok {
            let _ = GlobalFree(global);      // Windows память не забрала
        }
        ok
    }
}

/// Свободен ли буфер: занятый нельзя прочитать, и новое копирование осталось бы незамеченным.
pub fn clipboard_ready() -> bool {
    Clip::read().is_some()
}
