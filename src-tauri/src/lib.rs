//! Saar — островок для Windows.
//! Окно одно: прозрачное, поверх всех, прижато к верхнему краю экрана.
//! Клики оно ловит только там, где нарисован островок (см. hit_loop).
use base64::Engine;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use tauri::menu::{CheckMenuItem, Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_autostart::ManagerExt as _;
use tauri_plugin_global_shortcut::{Code, Modifiers, ShortcutState};

/// Горячая клавиша «спрятать / показать».
const HOTKEY: &str = "ctrl+shift+space";
/// Горячая клавиша «открыть / закрыть мини-окно Claude».
const HOTKEY_CLAUDE: &str = "ctrl+alt+space";
/// Те же параметры браузера, что у окна островка (см. tauri.conf.json): окна с разными параметрами
/// не могут делить одну папку данных.
const BROWSER_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --autoplay-policy=no-user-gesture-required";
/// Мини-окно Claude: размер в логических пикселях и отступ от верха экрана (ниже капсулы).
const CLAUDE_SIZE: (f64, f64) = (420.0, 640.0);
const CLAUDE_TOP: f64 = 56.0;

#[derive(Default)]
struct Shared {
    /// Где сейчас нарисован островок: x, y, ширина, высота — в логических пикселях окна.
    rect: Mutex<[f64; 4]>,
    /// Интерфейс попросил прислать всё состояние заново.
    resend: AtomicBool,
    /// Окно Claude развёрнуто на весь экран.
    claude_full: AtomicBool,
}

#[tauri::command]
fn set_hit_rect(state: State<Shared>, x: f64, y: f64, w: f64, h: f64) {
    *state.rect.lock().unwrap() = [x, y, w, h];
}

/// Проверочный режим (для сборки на GitHub): SAAR_SELFTEST=путь — писать туда, что видит программа.
fn selftest(line: impl AsRef<str>) {
    if let Ok(path) = std::env::var("SAAR_SELFTEST") {
        use std::io::Write;
        if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
            let _ = writeln!(file, "{}", line.as_ref());
        }
    }
}

/// Что интерфейсу нужно знать при запуске. SAAR_DEMO=1 — показать пример данных.
#[tauri::command]
fn boot() -> serde_json::Value {
    serde_json::json!({ "demo": std::env::var("SAAR_DEMO").is_ok(), "version": env!("CARGO_PKG_VERSION") })
}

/// Сообщение из интерфейса в проверочный журнал.
#[tauri::command]
fn note(text: String) {
    selftest(format!("ui: {text}"));
}

#[tauri::command]
fn ready(state: State<Shared>) {
    state.resend.store(true, Ordering::Relaxed);
}

#[tauri::command]
fn media_control(action: String) {
    std::thread::spawn(move || {
        saar_sys::init_thread();
        saar_sys::media_control(&action);
    });
}

#[tauri::command]
fn focus_app(app: String) {
    std::thread::spawn(move || {
        saar_sys::init_thread();
        saar_sys::focus_app(&app);
    });
}

/* ---------- мини-окно Claude ---------- */
// В окне открыт настоящий claude.ai: вход и подписка — пользователя, программа ничего не хранит и не видит.

fn claude_emit(app: &AppHandle) {
    let open = app.get_webview_window("claude").map(|w| w.is_visible().unwrap_or(false)).unwrap_or(false);
    let full = open && app.state::<Shared>().claude_full.load(Ordering::Relaxed);
    selftest(format!("claude open={open} full={full}"));
    let _ = app.emit("claude", serde_json::json!({ "open": open, "full": full }));
}

/// Маленькое окно под островком, по центру главного экрана.
fn claude_mini(window: &WebviewWindow) {
    let _ = window.unmaximize();
    let _ = window.set_decorations(false);
    let _ = window.set_skip_taskbar(true);
    let _ = window.set_always_on_top(true);
    if let Ok(Some(monitor)) = window.primary_monitor() {
        let scale = monitor.scale_factor();
        let screen_h = monitor.size().height as f64 / scale;
        let (w, h) = (CLAUDE_SIZE.0, CLAUDE_SIZE.1.min(screen_h - CLAUDE_TOP - 60.0).max(320.0));
        let _ = window.set_size(LogicalSize::new(w, h));
        let x = monitor.position().x as f64 + (monitor.size().width as f64 - w * scale) / 2.0;
        let y = monitor.position().y as f64 + CLAUDE_TOP * scale;
        let _ = window.set_position(PhysicalPosition::new(x.round() as i32, y.round() as i32));
    }
}

fn claude_hide(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("claude") {
        let _ = window.hide();
        // В следующий раз снова открыться маленьким.
        if app.state::<Shared>().claude_full.swap(false, Ordering::Relaxed) {
            claude_mini(&window);
        }
    }
    claude_emit(app);
}

fn claude_toggle_now(app: &AppHandle) {
    match app.get_webview_window("claude") {
        Some(window) if window.is_visible().unwrap_or(false) => return claude_hide(app),
        Some(window) => {
            claude_mini(&window);
            let _ = window.show();
            let _ = window.set_focus();
        }
        None => {
            let url = "https://claude.ai/new".parse().expect("адрес claude.ai");
            let built = WebviewWindowBuilder::new(app, "claude", WebviewUrl::External(url))
                .title("Claude")
                .inner_size(CLAUDE_SIZE.0, CLAUDE_SIZE.1)
                .min_inner_size(360.0, 320.0)
                .decorations(false)
                .shadow(true)
                .always_on_top(true)
                .skip_taskbar(true)
                .visible(false)
                .additional_browser_args(BROWSER_ARGS)
                .build();
            match built {
                Ok(window) => {
                    claude_mini(&window);
                    let _ = window.show();
                    let _ = window.set_focus();
                }
                Err(error) => selftest(format!("claude build error: {error}")),
            }
        }
    }
    claude_emit(app);
}

fn claude_full_now(app: &AppHandle) {
    let Some(window) = app.get_webview_window("claude") else { return };
    let full = !app.state::<Shared>().claude_full.load(Ordering::Relaxed);
    app.state::<Shared>().claude_full.store(full, Ordering::Relaxed);
    if full {
        let _ = window.set_always_on_top(false);
        let _ = window.set_skip_taskbar(false);
        let _ = window.set_decorations(true);
        let _ = window.maximize();
    } else {
        claude_mini(&window);
    }
    let _ = window.show();
    let _ = window.set_focus();
    claude_emit(app);
}

// Окна создаются не в потоке команды (на Windows это зависает), а в отдельном.
#[tauri::command]
fn claude_toggle(app: AppHandle) {
    std::thread::spawn(move || claude_toggle_now(&app));
}

#[tauri::command]
fn claude_full(app: AppHandle) {
    std::thread::spawn(move || claude_full_now(&app));
}

#[tauri::command]
fn claude_state(app: AppHandle) {
    claude_emit(&app);
}

/// Держать окно по центру верхнего края главного экрана
/// (после смены разрешения, масштаба или монитора оно возвращается на место).
fn place(window: &WebviewWindow) {
    if let (Ok(Some(monitor)), Ok(size), Ok(now)) = (window.primary_monitor(), window.outer_size(), window.outer_position()) {
        let x = monitor.position().x + (monitor.size().width as i32 - size.width as i32) / 2;
        let y = monitor.position().y;
        if now.x != x || now.y != y {
            let _ = window.set_position(PhysicalPosition::new(x, y));
        }
    }
}

/// Пропускать клики сквозь окно везде, кроме самого островка.
fn hit_loop(app: AppHandle) {
    let mut ignoring: Option<bool> = None;
    loop {
        std::thread::sleep(Duration::from_millis(25));
        let Some(window) = app.get_webview_window("main") else { continue };
        let Some((cx, cy)) = saar_sys::cursor() else { continue };
        let (Ok(pos), Ok(scale)) = (window.outer_position(), window.scale_factor()) else { continue };
        let [x, y, w, h] = *app.state::<Shared>().rect.lock().unwrap();
        let left = pos.x as f64 + x * scale;
        let top = pos.y as f64 + y * scale;
        let inside = (cx as f64) >= left
            && (cx as f64) < left + w * scale
            && (cy as f64) >= top
            && (cy as f64) < top + h * scale;
        if ignoring != Some(!inside) {
            if window.set_ignore_cursor_events(!inside).is_ok() {
                ignoring = Some(!inside);
                selftest(format!("hit: inside={inside} cursor=({cx},{cy}) rect=({left:.0},{top:.0},{:.0},{:.0})", w * scale, h * scale));
            }
        }
    }
}

/// Следить за музыкой, звуком, питанием и полноэкранным режимом.
fn poll_loop(app: AppHandle) {
    saar_sys::init_thread();
    let mut last_audio = None;
    let mut last_power = None;
    let mut last_track = (String::new(), String::new());
    let mut last_media_none = false;
    let mut last_playing = false;
    let mut last_fg = String::new();
    let mut was_fullscreen = false;
    let mut tick: u64 = 0;
    selftest(format!("probe audio={:?}", saar_sys::audio()));
    selftest(format!("probe power={:?}", saar_sys::power()));
    selftest(format!("probe media={:?}", saar_sys::media()));
    selftest(format!("probe fullscreen={} cursor={:?}", saar_sys::fullscreen(), saar_sys::cursor()));
    loop {
        std::thread::sleep(Duration::from_millis(500));
        tick += 1;
        let state = app.state::<Shared>();
        if state.resend.swap(false, Ordering::Relaxed) {
            last_audio = None;
            last_power = None;
            last_track = (String::new(), String::new());
            last_media_none = false;
        }

        let audio = saar_sys::audio();
        if audio != last_audio {
            // Первое значение — тихо, дальше — как событие.
            let _ = app.emit("audio", serde_json::json!({ "value": audio, "initial": last_audio.is_none() }));
            last_audio = audio;
        }

        let power = saar_sys::power();
        if power != last_power {
            let _ = app.emit("power", serde_json::json!({ "value": power, "initial": last_power.is_none() }));
            last_power = power;
        }

        let fullscreen = saar_sys::fullscreen();
        if tick % 4 == 0 && std::env::var("SAAR_SELFTEST").is_ok() {
            let now = saar_sys::foreground_debug();
            if now != last_fg {
                selftest(format!("foreground={now}"));
                last_fg = now;
            }
        }
        if let Some(window) = app.get_webview_window("main") {
            if fullscreen != was_fullscreen {
                was_fullscreen = fullscreen;
                selftest(format!("fullscreen={fullscreen}"));
                if fullscreen {
                    let _ = window.hide();
                } else {
                    let _ = window.show();
                    let _ = window.set_always_on_top(true);
                }
            }
            if !fullscreen {
                place(&window);
            }
        }

        if tick % 2 == 0 {
            match saar_sys::media() {
                Some(media) => {
                    last_media_none = false;
                    let track = (media.title.clone(), media.artist.clone());
                    let _ = app.emit("media", &media);
                    if media.playing != last_playing {
                        last_playing = media.playing;
                        selftest(format!("media playing={} pos={} dur={}", media.playing, media.position_ms, media.duration_ms));
                    }
                    if track != last_track {
                        last_track = track;
                        let art = saar_sys::media_art();
                        selftest(format!("media track={:?} app={:?} art_bytes={:?}", last_track, media.app, art.as_ref().map(|a| a.len())));
                        let art = art.map(|bytes| {
                            let mime = if bytes.starts_with(&[0x89, b'P', b'N', b'G']) { "image/png" } else { "image/jpeg" };
                            format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes))
                        });
                        let _ = app.emit("media-art", art);
                    }
                }
                None => {
                    if !last_media_none {
                        last_media_none = true;
                        last_track = (String::new(), String::new());
                        let _ = app.emit("media", Option::<saar_sys::Media>::None);
                    }
                }
            }
        }
    }
}

fn tray(app: &tauri::App) -> tauri::Result<()> {
    let toggle = MenuItem::with_id(app, "toggle", "Спрятать / показать  (Ctrl+Shift+Пробел)", true, None::<&str>)?;
    let claude = MenuItem::with_id(app, "claude", "Claude: открыть / закрыть  (Ctrl+Alt+Пробел)", true, None::<&str>)?;
    let auto_on = app.autolaunch().is_enabled().unwrap_or(false);
    let auto = CheckMenuItem::with_id(app, "auto", "Запускать вместе с Windows", true, auto_on, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Выйти из Saar", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&toggle, &claude, &auto, &quit])?;
    let mut builder = TrayIconBuilder::new()
        .tooltip("Saar")
        .menu(&menu)
        .on_menu_event(move |app, event| match event.id.as_ref() {
            "toggle" => {
                let _ = app.emit("toggle-hide", ());
            }
            "claude" => {
                let app = app.clone();
                std::thread::spawn(move || claude_toggle_now(&app));
            }
            "auto" => {
                let manager = app.autolaunch();
                let on = manager.is_enabled().unwrap_or(false);
                let _ = if on { manager.disable() } else { manager.enable() };
                let _ = auto.set_checked(manager.is_enabled().unwrap_or(!on));
            }
            "quit" => app.exit(0),
            _ => {}
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // Второй запуск не создаёт второй островок.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            let _ = app.emit("show", ());
        }))
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, None))
        .manage(Shared::default())
        .invoke_handler(tauri::generate_handler![
            set_hit_rect, ready, boot, note, media_control, focus_app, claude_toggle, claude_full, claude_state
        ])
        // Крестик у развёрнутого окна Claude не закрывает его насовсем, а прячет — вход в аккаунт сохраняется.
        .on_window_event(|window, event| {
            if window.label() == "claude" {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    claude_hide(window.app_handle());
                }
            }
        })
        .setup(|app| {
            // При самом первом запуске включить автозапуск; дальше решает галочка в трее.
            if let Ok(dir) = app.path().app_config_dir() {
                let marker = dir.join("first-run-done");
                if !marker.exists() && std::env::var("SAAR_SELFTEST").is_err() {
                    let _ = std::fs::create_dir_all(&dir);
                    let _ = std::fs::write(&marker, "1");
                    let _ = app.autolaunch().enable();
                }
            }

            // Если клавиша занята другой программой, островок всё равно запускается.
            if let Ok(builder) = tauri_plugin_global_shortcut::Builder::new().with_shortcuts([HOTKEY, HOTKEY_CLAUDE]) {
                let plugin = builder
                    .with_handler(|app, shortcut, event| {
                        if event.state != ShortcutState::Pressed {
                            return;
                        }
                        if shortcut.matches(Modifiers::CONTROL | Modifiers::ALT, Code::Space) {
                            let app = app.clone();
                            std::thread::spawn(move || claude_toggle_now(&app));
                        } else {
                            let _ = app.emit("toggle-hide", ());
                        }
                    })
                    .build();
                let _ = app.handle().plugin(plugin);
            }

            let _ = tray(app);

            if let Some(window) = app.get_webview_window("main") {
                place(&window);
                let _ = window.set_ignore_cursor_events(true);
                let _ = window.show();
            }

            let handle = app.handle().clone();
            std::thread::spawn(move || hit_loop(handle));
            let handle = app.handle().clone();
            std::thread::spawn(move || poll_loop(handle));
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("не удалось запустить Saar");
}
