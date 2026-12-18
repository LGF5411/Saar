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
const MINI_SIZE: (f64, f64) = (420.0, 640.0);
const MINI_TOP: f64 = 56.0;
const CLAUDE_URL: &str = "https://claude.ai/new";

#[derive(Default)]
struct Shared {
    /// Где сейчас нарисован островок: x, y, ширина, высота — в логических пикселях окна.
    rect: Mutex<[f64; 4]>,
    /// Интерфейс попросил прислать всё состояние заново.
    resend: AtomicBool,
    /// Какое мини-окно сейчас показано: (id, название).
    mini: Mutex<Option<(String, String)>>,
    /// Мини-окно развёрнуто на весь экран.
    mini_full: AtomicBool,
    /// Островок сейчас «танцует» под музыку — нужно слать уровень звука.
    dancing: AtomicBool,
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
    serde_json::json!({
        "demo": std::env::var("SAAR_DEMO").is_ok(),
        "selftest": std::env::var("SAAR_SELFTEST").is_ok(),
        "version": env!("CARGO_PKG_VERSION"),
    })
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

/* ---------- мини-окна: Claude и веб-приложения из дока ---------- */
// В окне открыт настоящий сайт (claude.ai и т. п.): вход и подписка — пользователя, программа ничего не хранит и не видит.
// У каждого сервиса своё окно (страница не теряется), но показано одновременно только одно.

fn mini_label(id: &str) -> String {
    let clean: String = id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').take(40).collect();
    format!("mini-{clean}")
}

fn mini_current(app: &AppHandle) -> Option<(String, String)> {
    app.state::<Shared>().mini.lock().unwrap().clone()
}

fn mini_emit(app: &AppHandle) {
    let current = mini_current(app);
    let full = current.is_some() && app.state::<Shared>().mini_full.load(Ordering::Relaxed);
    selftest(format!("mini open={:?} full={full}", current.as_ref().map(|c| &c.0)));
    let _ = app.emit(
        "mini",
        serde_json::json!({ "id": current.as_ref().map(|c| &c.0), "title": current.as_ref().map(|c| &c.1), "full": full }),
    );
}

/// Маленькое окно под островком, по центру главного экрана.
fn mini_small(window: &WebviewWindow) {
    let _ = window.unmaximize();
    let _ = window.set_decorations(false);
    let _ = window.set_skip_taskbar(true);
    let _ = window.set_always_on_top(true);
    if let Ok(Some(monitor)) = window.primary_monitor() {
        let scale = monitor.scale_factor();
        let screen_h = monitor.size().height as f64 / scale;
        let (w, h) = (MINI_SIZE.0, MINI_SIZE.1.min(screen_h - MINI_TOP - 60.0).max(320.0));
        let _ = window.set_size(LogicalSize::new(w, h));
        let x = monitor.position().x as f64 + (monitor.size().width as f64 - w * scale) / 2.0;
        let y = monitor.position().y as f64 + MINI_TOP * scale;
        let _ = window.set_position(PhysicalPosition::new(x.round() as i32, y.round() as i32));
    }
}

fn mini_hide(app: &AppHandle) {
    let current = app.state::<Shared>().mini.lock().unwrap().take();
    if let Some((id, _)) = current {
        if let Some(window) = app.get_webview_window(&mini_label(&id)) {
            let _ = window.hide();
            // В следующий раз снова открыться маленьким.
            if app.state::<Shared>().mini_full.swap(false, Ordering::Relaxed) {
                mini_small(&window);
            }
        }
    }
    mini_emit(app);
}

/// Открыть мини-окно сервиса; если оно уже открыто — закрыть.
fn mini_toggle_now(app: &AppHandle, id: &str, url: &str, title: &str) {
    if mini_current(app).map(|c| c.0 == id).unwrap_or(false) {
        return mini_hide(app);
    }
    if mini_current(app).is_some() {
        mini_hide(app); // показано другое — убрать его
    }
    let label = mini_label(id);
    let window = match app.get_webview_window(&label) {
        Some(window) => Some(window),
        None => match url.parse() {
            Ok(parsed) if url.starts_with("https://") || url.starts_with("http://") => {
                WebviewWindowBuilder::new(app, &label, WebviewUrl::External(parsed))
                    .title(title)
                    .inner_size(MINI_SIZE.0, MINI_SIZE.1)
                    .min_inner_size(360.0, 320.0)
                    .decorations(false)
                    .shadow(true)
                    .always_on_top(true)
                    .skip_taskbar(true)
                    .visible(false)
                    .additional_browser_args(BROWSER_ARGS)
                    .build()
                    .map_err(|error| selftest(format!("mini build error: {error}")))
                    .ok()
            }
            _ => {
                selftest(format!("mini bad url: {url}"));
                None
            }
        },
    };
    if let Some(window) = window {
        mini_small(&window);
        let _ = window.show();
        let _ = window.set_focus();
        *app.state::<Shared>().mini.lock().unwrap() = Some((id.to_string(), title.to_string()));
    }
    mini_emit(app);
}

fn mini_full_now(app: &AppHandle) {
    let Some((id, _)) = mini_current(app) else { return };
    let Some(window) = app.get_webview_window(&mini_label(&id)) else { return };
    let full = !app.state::<Shared>().mini_full.load(Ordering::Relaxed);
    app.state::<Shared>().mini_full.store(full, Ordering::Relaxed);
    if full {
        let _ = window.set_always_on_top(false);
        let _ = window.set_skip_taskbar(false);
        let _ = window.set_decorations(true);
        let _ = window.maximize();
    } else {
        mini_small(&window);
    }
    let _ = window.show();
    let _ = window.set_focus();
    mini_emit(app);
}

fn claude_toggle_now(app: &AppHandle) {
    mini_toggle_now(app, "claude", CLAUDE_URL, "Claude");
}

// Окна создаются не в потоке команды (на Windows это зависает), а в отдельном.
#[tauri::command]
fn mini_toggle(app: AppHandle, id: String, url: String, title: String) {
    std::thread::spawn(move || mini_toggle_now(&app, &id, &url, &title));
}

#[tauri::command]
fn mini_full(app: AppHandle) {
    std::thread::spawn(move || mini_full_now(&app));
}

#[tauri::command]
fn mini_close(app: AppHandle) {
    std::thread::spawn(move || mini_hide(&app));
}

#[tauri::command]
fn mini_state(app: AppHandle) {
    mini_emit(&app);
}

/* ---------- док приложений ---------- */

/// Открытые сейчас программы со значками — чтобы закрепить нужные в доке.
#[tauri::command]
async fn running_apps() -> Vec<serde_json::Value> {
    saar_sys::running_apps()
        .into_iter()
        .map(|app| {
            let icon = saar_sys::app_icon(&app.path)
                .map(|png| format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png)));
            serde_json::json!({ "name": app.name, "path": app.path, "icon": icon })
        })
        .collect()
}

#[tauri::command]
fn launch_app(path: String) {
    std::thread::spawn(move || saar_sys::launch_app(&path));
}

/// Автозапуск вместе с Windows: узнать (on = None) или переключить.
#[tauri::command]
fn autostart(app: AppHandle, on: Option<bool>) -> bool {
    let manager = app.autolaunch();
    if let Some(on) = on {
        let _ = if on { manager.enable() } else { manager.disable() };
    }
    manager.is_enabled().unwrap_or(false)
}

#[tauri::command]
fn quit(app: AppHandle) {
    app.exit(0);
}

/// Включить или выключить поток уровня звука (нужен только пока островок танцует под музыку).
#[tauri::command]
fn dance(state: State<Shared>, on: bool) {
    state.dancing.store(on, Ordering::Relaxed);
}

/// Положить текст обратно в буфер обмена (из истории).
#[tauri::command]
fn copy_text(text: String) -> bool {
    saar_sys::set_clipboard_text(&text)
}

/// Выключить или включить микрофон; возвращает «выключен ли теперь».
#[tauri::command]
fn mic_toggle() -> Option<bool> {
    saar_sys::init_thread();
    saar_sys::mic_toggle()
}

/// Разрешить окну островка принимать ввод с клавиатуры (для полей) и вернуть обратно.
#[tauri::command]
fn typing(app: AppHandle, on: bool) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.set_focusable(on);
        if on {
            let _ = window.set_focus();
        }
    }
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

/// Пока островок танцует, 25 раз в секунду сообщать, насколько громко сейчас играет звук.
fn level_loop(app: AppHandle) {
    saar_sys::init_thread();
    let mut meter: Option<saar_sys::Meter> = None;
    let mut opened = std::time::Instant::now();
    selftest(format!("probe meter={:?}", saar_sys::Meter::open().and_then(|m| m.peak())));
    loop {
        if !app.state::<Shared>().dancing.load(Ordering::Relaxed) {
            meter = None;
            std::thread::sleep(Duration::from_millis(250));
            continue;
        }
        // Устройство вывода могло смениться (наушники) — измеритель переоткрывается раз в 3 секунды.
        if meter.is_none() || opened.elapsed() > Duration::from_secs(3) {
            meter = saar_sys::Meter::open();
            opened = std::time::Instant::now();
        }
        if let Some(peak) = meter.as_ref().and_then(|m| m.peak()) {
            let _ = app.emit("level", peak);
        }
        std::thread::sleep(Duration::from_millis(40));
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
    let mut last_clip = saar_sys::clipboard_seq();
    let mut last_mic: Option<(Option<String>, Option<bool>)> = None;
    selftest(format!("probe mic={:?} muted={:?} clip_seq={}", saar_sys::mic_in_use(), saar_sys::mic_muted(), last_clip));
    let mut was_fullscreen = false;
    let mut tick: u64 = 0;
    let mut monitor = saar_sys::Monitor::new();
    selftest(format!("probe apps={:?}", saar_sys::running_apps().iter().map(|a| (&a.name, saar_sys::app_icon(&a.path).map(|i| i.len()))).collect::<Vec<_>>()));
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
            last_mic = None;
        }

        if tick % 4 == 0 {
            let stats = monitor.sample();
            if tick == 8 {
                selftest(format!("probe stats={stats:?}"));
            }
            let _ = app.emit("stats", &stats);
        }

        // Буфер обмена: новый текст — в историю островка (хранится только в памяти программы).
        let seq = saar_sys::clipboard_seq();
        if seq != last_clip {
            last_clip = seq;
            if let Some(text) = saar_sys::clipboard_text() {
                let text: String = text.chars().take(4000).collect();
                if !text.trim().is_empty() {
                    selftest(format!("clip len={}", text.chars().count()));
                    let _ = app.emit("clip", text);
                }
            }
        }

        if tick % 4 == 1 {
            let mic = (saar_sys::mic_in_use(), saar_sys::mic_muted());
            if last_mic.as_ref() != Some(&mic) {
                let _ = app.emit("mic", serde_json::json!({ "app": mic.0, "muted": mic.1, "initial": last_mic.is_none() }));
                last_mic = Some(mic);
            }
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
            set_hit_rect, ready, boot, note, media_control, focus_app, mini_toggle, mini_full, mini_close, mini_state,
            running_apps, launch_app, typing, copy_text, mic_toggle, autostart, quit, dance
        ])
        // Крестик у развёрнутого мини-окна не закрывает его насовсем, а прячет — вход в аккаунт сохраняется.
        .on_window_event(|window, event| {
            if window.label().starts_with("mini-") {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    mini_hide(window.app_handle());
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
            let handle = app.handle().clone();
            std::thread::spawn(move || level_loop(handle));
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("не удалось запустить Saar");
}
