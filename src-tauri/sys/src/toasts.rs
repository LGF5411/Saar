//! Сообщения из других программ (мессенджеры, почта, браузер) — то, что Windows показала уведомлениями.
//! Тот же список, что в «Центре уведомлений». Доступ решает Windows; текст живёт только в памяти Saar.
use super::Toast;
use windows::Foundation::{AsyncOperationCompletedHandler, AsyncStatus, IAsyncOperation, Size};
use windows::Storage::Streams::DataReader;
use windows::UI::Notifications::Management::{UserNotificationListener, UserNotificationListenerAccessStatus as Access};
use windows::UI::Notifications::{NotificationKinds, UserNotification};

fn code(e: &windows::core::Error) -> String {
    format!("error {:#010x}", e.code().0)
}

fn status(access: Access) -> String {
    match access {
        Access::Allowed => "allowed",
        Access::Denied => "denied",
        _ => "unspecified",
    }
    .to_string()
}

/// Разрешён ли Saar доступ к уведомлениям: allowed · denied · unspecified (ещё не спрашивали) · error ….
pub fn toast_access() -> String {
    match UserNotificationListener::Current().and_then(|l| l.GetAccessStatus()) {
        Ok(access) => status(access),
        Err(e) => code(&e),
    }
}

/// Попросить доступ: Windows сам спрашивает человека. Ответ приходит в done (из другого потока).
/// Вызывать из главного потока программы — окно согласия привязано к нему.
pub fn toast_request(done: Box<dyn FnOnce(String) + Send>) {
    let op = match UserNotificationListener::Current().and_then(|l| l.RequestAccessAsync()) {
        Ok(op) => op,
        Err(e) => return done(code(&e)),
    };
    let mut done = Some(done);
    let handler = AsyncOperationCompletedHandler::new(move |op: Option<&IAsyncOperation<Access>>, how: AsyncStatus| {
        let text = match (op, how) {
            (Some(op), AsyncStatus::Completed) => op.GetResults().map(status).unwrap_or_else(|e| code(&e)),
            (_, how) => format!("async {}", how.0),
        };
        if let Some(f) = done.take() {
            f(text);
        }
        Ok(())
    });
    if let Err(e) = op.SetCompleted(&handler) {
        eprintln!("toast_request: {}", code(&e));
    }
}

/// Уведомления, которые сейчас лежат в «Центре уведомлений», новые — в конце.
pub fn toasts() -> Result<Vec<Toast>, String> {
    let listener = UserNotificationListener::Current().map_err(|e| code(&e))?;
    let list = listener.GetNotificationsAsync(NotificationKinds::Toast).and_then(|op| op.get()).map_err(|e| code(&e))?;
    let mut out: Vec<Toast> = list.into_iter().filter_map(|n| read(&n).ok()).collect();
    out.sort_by_key(|t| t.at);
    Ok(out)
}

fn read(n: &UserNotification) -> windows::core::Result<Toast> {
    let info = n.AppInfo()?;
    let app = info.DisplayInfo().and_then(|d| d.DisplayName()).map(|s| s.to_string()).unwrap_or_default();
    let aumid = info.AppUserModelId().map(|s| s.to_string()).unwrap_or_default();
    // Строки текста первого шаблона: заголовок (обычно имя собеседника или чата), дальше — само сообщение.
    let mut lines = Vec::new();
    if let Ok(bindings) = n.Notification().and_then(|x| x.Visual()).and_then(|v| v.Bindings()) {
        if let Some(binding) = bindings.into_iter().next() {
            if let Ok(texts) = binding.GetTextElements() {
                for text in texts {
                    if let Ok(s) = text.Text() {
                        let s = s.to_string();
                        if !s.trim().is_empty() {
                            lines.push(s.trim().to_string());
                        }
                    }
                }
            }
        }
    }
    // Время Windows — сотни наносекунд от 1601 года.
    let at = n.CreationTime().map(|d| (d.UniversalTime - 116_444_736_000_000_000) / 10_000).unwrap_or(0);
    let title = lines.first().cloned().unwrap_or_default();
    let body = lines.iter().skip(1).cloned().collect::<Vec<_>>().join("\n");
    Ok(Toast { id: n.Id()?, app, aumid, title, body, at })
}

/// Значок программы, приславшей уведомление (PNG), — один раз на программу.
pub fn toast_logo(id: u32) -> Option<Vec<u8>> {
    let listener = UserNotificationListener::Current().ok()?;
    let n = listener.GetNotification(id).ok()?;
    let logo = n.AppInfo().ok()?.DisplayInfo().ok()?.GetLogo(Size { Width: 64.0, Height: 64.0 }).ok()?;
    let stream = logo.OpenReadAsync().ok()?.get().ok()?;
    let size = stream.Size().ok()? as u32;
    if size == 0 || size > 2_000_000 {
        return None;
    }
    let reader = DataReader::CreateDataReader(&stream).ok()?;
    reader.LoadAsync(size).ok()?.get().ok()?;
    let mut bytes = vec![0u8; size as usize];
    reader.ReadBytes(&mut bytes).ok()?;
    Some(bytes)
}

/// Ждать перемен в папке Windows с базой уведомлений (%LOCALAPPDATA%\Microsoft\Windows\Notifications):
/// новое уведомление записывается туда — так Saar читает список по событию, а не каждую секунду.
pub struct ToastWatch(windows::Win32::Foundation::HANDLE);

unsafe impl Send for ToastWatch {}

impl ToastWatch {
    pub fn new() -> Option<Self> {
        use windows::core::HSTRING;
        use windows::Win32::Storage::FileSystem::{FindFirstChangeNotificationW, FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE, FILE_NOTIFY_CHANGE_SIZE};
        let dir = std::env::var_os("LOCALAPPDATA")?;
        let dir = std::path::Path::new(&dir).join("Microsoft").join("Windows").join("Notifications");
        if !dir.is_dir() {
            return None;
        }
        let flags = FILE_NOTIFY_CHANGE_LAST_WRITE | FILE_NOTIFY_CHANGE_SIZE | FILE_NOTIFY_CHANGE_FILE_NAME;
        let h = unsafe { FindFirstChangeNotificationW(&HSTRING::from(dir.as_os_str()), false, flags) }.ok()?;
        Some(ToastWatch(h))
    }

    /// true — в папке что-то записали; false — прошло ms без перемен.
    pub fn wait(&self, ms: u32) -> bool {
        use windows::Win32::Foundation::WAIT_OBJECT_0;
        use windows::Win32::Storage::FileSystem::FindNextChangeNotification;
        use windows::Win32::System::Threading::WaitForSingleObject;
        let hit = unsafe { WaitForSingleObject(self.0, ms) } == WAIT_OBJECT_0;
        if hit {
            unsafe {
                let _ = FindNextChangeNotification(self.0);
            }
        }
        hit
    }
}

impl Drop for ToastWatch {
    fn drop(&mut self) {
        unsafe {
            let _ = windows::Win32::Storage::FileSystem::FindCloseChangeNotification(self.0);
        }
    }
}
