//! Saar — островок для Windows.
//! Окно одно: прозрачное, поверх всех, прижато к верхнему краю экрана.
//! Клики оно ловит только там, где нарисован островок (см. hit_loop).
use base64::Engine;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, State, WebviewWindow};
use tauri_plugin_global_shortcut::ShortcutState;

/// Горячая клавиша «спрятать / показать».
const HOTKEY: &str = "ctrl+shift+space";

#[derive(Default)]
struct Shared {
    /// Где сейчас нарисован островок: x, y, ширина, высота — в логических пикселях окна.
    rect: Mutex<[f64; 4]>,
    /// Интерфейс попросил прислать всё состояние заново.
    resend: AtomicBool,
}

#[tauri::command]
fn set_hit_rect(state: State<Shared>, x: f64, y: f64, w: f64, h: f64) {
    *state.rect.lock().unwrap() = [x, y, w, h];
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

/// Поставить окно по центру верхнего края главного экрана.
fn place(window: &WebviewWindow) {
    if let (Ok(Some(monitor)), Ok(size)) = (window.primary_monitor(), window.outer_size()) {
        let x = monitor.position().x + (monitor.size().width as i32 - size.width as i32) / 2;
        let y = monitor.position().y;
        let _ = window.set_position(PhysicalPosition::new(x, y));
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
    let mut was_fullscreen = false;
    let mut tick: u64 = 0;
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
        if fullscreen != was_fullscreen {
            was_fullscreen = fullscreen;
            if let Some(window) = app.get_webview_window("main") {
                if fullscreen {
                    let _ = window.hide();
                } else {
                    place(&window);
                    let _ = window.show();
                }
            }
        }

        if tick % 2 == 0 {
            match saar_sys::media() {
                Some(media) => {
                    last_media_none = false;
                    let track = (media.title.clone(), media.artist.clone());
                    let _ = app.emit("media", &media);
                    if track != last_track {
                        last_track = track;
                        let art = saar_sys::media_art().map(|bytes| {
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
    let quit = MenuItem::with_id(app, "quit", "Выйти из Saar", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&toggle, &quit])?;
    let mut builder = TrayIconBuilder::new()
        .tooltip("Saar")
        .menu(&menu)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "toggle" => {
                let _ = app.emit("toggle-hide", ());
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
        .manage(Shared::default())
        .invoke_handler(tauri::generate_handler![set_hit_rect, ready, media_control, focus_app])
        .setup(|app| {
            // Если клавиша занята другой программой, островок всё равно запускается.
            if let Ok(builder) = tauri_plugin_global_shortcut::Builder::new().with_shortcuts([HOTKEY]) {
                let plugin = builder
                    .with_handler(|app, _shortcut, event| {
                        if event.state == ShortcutState::Pressed {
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
