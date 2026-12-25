//! Saar — островок для Windows.
//! Окно одно: прозрачное, поверх всех, прижато к верхнему краю экрана.
//! Клики оно ловит только там, где нарисован островок (см. hit_loop).
use base64::Engine;
use saar_sys::lang::either;
use saar_sys::say;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};
use tauri::menu::{CheckMenuItem, Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_autostart::ManagerExt as _;
use tauri_plugin_global_shortcut::{Code, Modifiers, ShortcutState};

mod calls;
mod coach;
mod cs;
mod gist;
mod hear;
mod places;
mod rest;
mod seek;
mod talk;

/// Горячая клавиша «спрятать / показать».
const HOTKEY: &str = "ctrl+shift+space";
/// Горячая клавиша «открыть / закрыть мини-окно Claude».
const HOTKEY_CLAUDE: &str = "ctrl+alt+space";
/// Быстрая строка: как у лаунчеров в Windows (PowerToys Run, Raycast). Занята — остальное работает как раньше.
const HOTKEY_QUICK: &str = "alt+space";
static QUICK_HOTKEY: AtomicBool = AtomicBool::new(false);
/// Перевод с экрана: так же устроены переводчики экрана (Ctrl+Alt+буква). Включается в «Настройках» (команда tr_hotkeys).
const HOTKEY_TR: &str = "ctrl+alt+t";
/// Живой перевод одной клавишей, не уходя из игры: включить там же, где в прошлый раз, и выключить (live_key).
const HOTKEY_LIVE: &str = "ctrl+alt+shift+t";
/// Окно, из которого вызвали быструю строку: после Enter или Esc фокус возвращается туда.
static QUICK_PREV: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
/// Те же параметры браузера, что у окна островка (см. tauri.conf.json): окна с разными параметрами
/// не могут делить одну папку данных.
const BROWSER_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --autoplay-policy=no-user-gesture-required";
/// Мини-окно Claude: размер в логических пикселях и отступ от верха экрана (ниже капсулы).
const MINI_SIZE: (f64, f64) = (440.0, 680.0);
/// Верх рамки мини-окна от верха экрана: ниже островка и с местом для жучка над рамкой.
const MINI_TOP: f64 = 78.0;
/// Оболочка: высота зоны жучка над рамкой, высота шапки, толщина рамки.
const SHELL_BUG: f64 = 30.0;
const SHELL_HEAD: f64 = 46.0;
const SHELL_PAD: f64 = 8.0;
const CLAUDE_URL: &str = "https://claude.ai/new";
/// «Спросить Claude про экран»: было ли окно Claude открыто, когда начали выделять (тогда вернётся тот же разговор).
static ASK_CLAUDE: AtomicBool = AtomicBool::new(false);
/// Что для Claude лежит в буфере и когда легло (мс от 1970): только что открытая оболочка сама спросит и покажет подсказку Ctrl+V.
static ASK_HINT: Mutex<(u64, &str)> = Mutex::new((0, ""));

#[derive(Default)]
struct Shared {
    /// Где сейчас нарисован островок: x, y, ширина, высота — в логических пикселях окна.
    rect: Mutex<[f64; 4]>,
    /// Где в игре нарисована строка с FPS: клики проходят сквозь неё, поэтому в rect её нет.
    bar_rect: Mutex<[f64; 4]>,
    /// Интерфейс попросил прислать всё состояние заново.
    resend: AtomicBool,
    /// Какое мини-окно сейчас показано: (id, название).
    mini: Mutex<Option<(String, String)>>,
    /// Мини-окно развёрнуто на весь экран.
    mini_full: AtomicBool,
    /// Островок сейчас «танцует» под музыку — нужно слать уровень звука.
    dancing: AtomicBool,
    /// Игровой режим включён: в игре островок не прячется целиком, а оставляет тонкую строку.
    game_mode: AtomicBool,
    /// Игра на весь экран прямо сейчас.
    game: Mutex<Option<GameNow>>,
    /// Последняя программа, про которую стало ясно, что это игра (номер процесса): вернулись в неё после Alt+Tab — ждать незачем.
    game_sure: std::sync::atomic::AtomicU32,
    /// Фильм, созвон или презентация на весь экран: островок спрятан совсем.
    covered: AtomicBool,
    /// Игровая строка: видна ли, с какой стороны экрана и сколько ей нужно места.
    bar: Mutex<Bar>,
    /// Карточка раскрыта — нагрузку на компьютер мерить чаще.
    watching: AtomicBool,
    /// Счётчик кадров включён на вкладке «Игра».
    fps_on: AtomicBool,
    /// Режим окна выделения области: area · text · qr · color.
    snip: Mutex<String>,
    /// Интерфейс попросил перечитать заряд мыши прямо сейчас.
    logi_refresh: AtomicBool,
    /// Картинки из истории буфера: (отпечаток, картинка). Только в памяти, не больше шести.
    clip_images: Mutex<Vec<(u64, Vec<u8>)>>,
    /// Идущая запись экрана.
    recorder: Mutex<Option<saar_sys::Recorder>>,
    /// «День в цифрах»: дни и куда их сохранять (days.json в папке данных Saar), есть ли несохранённое.
    days: Mutex<saar_sys::day::Days>,
    days_path: Mutex<Option<std::path::PathBuf>>,
    days_dirty: AtomicBool,
    /// Режимы: работает человек, играет или отдыхает.
    doing: Mutex<saar_sys::doing::Doing>,
    /// Сообщения других программ в островке: включено ли и что Windows ответил про доступ.
    toasts_on: AtomicBool,
    /// «Claude зовёт сам»: из всех уведомлений — только его.
    claude_on: AtomicBool,
    toast_access: Mutex<String>,
    /// Страница для телефона: открытый сервер.
    phone: Mutex<Option<saar_sys::phone::Phone>>,
    /// Последний свой снимок области или экрана: размер, место (пиксели от угла основного монитора) и когда снят (мс).
    shot_at: Mutex<Option<ShotAt>>,
    /// Снимок, на котором сейчас рисуют пометки, и его место на экране, если снят только что.
    mark: Mutex<Option<(saar_sys::Shot, Option<(i32, i32)>)>>,
    /// Закреплённые поверх окон снимки: имя окна и картинка.
    pins: Mutex<Vec<Pin>>,
}

/// Игровая строка: видна (игра идёт, островок спрятан), с какой стороны экрана (left · center · right) и размер окна под неё
/// в логических пикселях.
#[derive(Clone, Default, PartialEq)]
struct Bar {
    on: bool,
    side: String,
    size: (f64, f64),
}

/// Звонок потокам, которым пока нечего делать: ждать его дешевле, чем по нескольку раз в секунду спрашивать самим.
struct Bell(Mutex<u64>, std::sync::Condvar);

impl Bell {
    fn ring(&self) {
        *self.0.lock().unwrap() += 1;
        self.1.notify_all();
    }

    /// Ждать следующего звонка, но не дольше max; heard — до какого звонка этот поток уже дослушал.
    fn wait(&self, heard: &mut u64, max: Duration) {
        let (count, _) = self.1.wait_timeout_while(self.0.lock().unwrap(), max, |count| *count == *heard).unwrap();
        *heard = *count;
    }
}

/// Что-то включили или выключили: игра, музыка, счётчик кадров, сообщения.
static BELL: Bell = Bell(Mutex::new(0), std::sync::Condvar::new());

/// Дело, которое в цикле нужно делать не на каждом круге.
#[derive(Default)]
struct Every(Option<Instant>);

impl Every {
    /// Пора ли, если делать раз в every (круги цикла чуть гуляют — десятая доля секунды не в счёт).
    fn due(&mut self, every: Duration) -> bool {
        let due = self.0.map_or(true, |at| at.elapsed() + Duration::from_millis(100) >= every);
        if due {
            self.0 = Some(Instant::now());
        }
        due
    }
}

#[derive(Clone, Copy)]
struct ShotAt {
    size: (u32, u32),
    at: (i32, i32),
    when: u64,
}

#[tauri::command]
fn set_hit_rect(state: State<Shared>, x: f64, y: f64, w: f64, h: f64) {
    *state.rect.lock().unwrap() = [x, y, w, h];
}

#[tauri::command]
fn set_bar_rect(state: State<Shared>, x: f64, y: f64, w: f64, h: f64) {
    *state.bar_rect.lock().unwrap() = [x, y, w, h];
}

/// Раскрыли карточку: поднять островок над другими окнами «поверх всех» (видео в углу, виджеты) — иначе окно,
/// открытое позже, закроет карточку и заберёт нажатия.
#[tauri::command]
fn island_up(app: AppHandle) {
    #[cfg(windows)]
    if let Some(hwnd) = app.get_webview_window("main").and_then(|w| w.hwnd().ok()) {
        saar_sys::raise(hwnd.0 as isize);
    }
    #[cfg(not(windows))]
    let _ = app;
}

/// Проверочный режим (для сборки на GitHub): SAAR_SELFTEST=путь — писать туда, что видит программа.
fn selftest(line: impl AsRef<str>) {
    coach::trail(line.as_ref());
    if let Ok(path) = std::env::var("SAAR_SELFTEST") {
        use std::io::Write;
        if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
            let _ = writeln!(file, "{}", line.as_ref());
        }
    }
}

/// Самый первый запуск на этом ПК: страница познакомит с островком (intro.js). SAAR_INTRO_TEST — так же в проверочном запуске.
static FIRST_RUN: AtomicBool = AtomicBool::new(false);

/// Что интерфейсу нужно знать при запуске. SAAR_DEMO=1 — показать пример данных.
#[tauri::command]
fn boot() -> serde_json::Value {
    serde_json::json!({
        "demo": std::env::var("SAAR_DEMO").is_ok(),
        "selftest": std::env::var("SAAR_SELFTEST").is_ok(),
        "version": env!("CARGO_PKG_VERSION"),
        "region": saar_sys::region(),
        "firstRun": FIRST_RUN.load(Ordering::Relaxed) || std::env::var("SAAR_INTRO_TEST").is_ok(),
        // Проверка «Что нового» на GitHub: сделать вид, что обновились с этой версии (0.41.1).
        "newsTest": std::env::var("SAAR_NEWS_TEST").unwrap_or_default(),
        // Проверка утра и вечера на GitHub: поздороваться сразу и показать итоги через полминуты.
        "dayTest": std::env::var("SAAR_DAY_TEST").is_ok(),
        // Проверка перерывов на GitHub: позвать размяться уже через 2,5 минуты за компьютером.
        "breakTest": std::env::var("SAAR_BREAK_TEST").is_ok(),
        // Проверка сценариев, подсказок жучка и карточки по ситуации на GitHub (0.31): всё сразу, без ожидания.
        "sceneTest": std::env::var("SAAR_SCENE_TEST").is_ok(),
        // Проверка раздач на GitHub: спросить магазины сразу. Без этого в проверочном запуске раздачи молчат.
        "freeTest": std::env::var("SAAR_FREE_TEST").is_ok(),
        // Проверка режимов на GitHub: минуты идут как секунды.
        "modeTest": std::env::var("SAAR_MODE_TEST").is_ok(),
        // Советы для игр на GitHub: demo — пример ПК, у которого есть что исправить; real — проверить этот, не выжидая.
        "coachTest": std::env::var("SAAR_COACH_TEST").unwrap_or_default(),
        // Проверка новогоднего отсчёта на GitHub: сделать вид, что до полуночи столько секунд (0 — как в жизни).
        "nyTest": std::env::var("SAAR_NY_TEST").ok().and_then(|v| v.parse::<u32>().ok()).unwrap_or(0),
    })
}

/* ---------- язык ---------- */
// Русский или английский. Выбор лежит в файле lang рядом с остальными настройками, страницы на английском — в src/en
// (их из русских и словаря делает lang/build.js), а надписи самой программы — say! и either из lang.rs.

fn lang_file(app: &AppHandle) -> Option<std::path::PathBuf> {
    Some(app.path().app_config_dir().ok()?.join("lang"))
}

/// Язык при запуске: выбранный, а при самом первом — по языку Windows. У кого Saar стоял раньше 0.40, остаётся русский.
/// SAAR_LANG — язык проверочного запуска, пока его не сменили в самом Saar.
fn lang_start(app: &AppHandle, first_run: bool) {
    let saved = lang_file(app).and_then(|file| std::fs::read_to_string(file).ok()).or_else(|| std::env::var("SAAR_LANG").ok());
    let lang = match saved.as_deref().map(str::trim) {
        Some("en") => "en",
        Some("ru") => "ru",
        _ if first_run => saar_sys::lang::fits(saar_sys::windows_lang()),
        _ => "ru",
    };
    saar_sys::lang::speak_english(lang == "en");
    if first_run {
        let _ = lang_save(app, lang);
    }
    selftest(format!("lang {lang}"));
}

fn lang_save(app: &AppHandle, lang: &str) -> Result<(), String> {
    let file = lang_file(app).ok_or("lang")?;
    std::fs::create_dir_all(file.parent().unwrap_or(&file)).and_then(|()| std::fs::write(&file, lang)).map_err(|e| e.to_string())
}

/// Страница Saar на выбранном языке.
fn page(file: &str) -> WebviewUrl {
    WebviewUrl::App(if saar_sys::lang::english() { format!("en/{file}") } else { file.to_string() }.into())
}

/// Сменить язык: запомнить и открыть Saar заново. Идёт запись экрана — сначала её нужно закончить.
#[tauri::command]
fn set_lang(app: AppHandle, state: State<Shared>, lang: String) -> Result<(), String> {
    if !["ru", "en"].contains(&lang.as_str()) {
        return Err("lang".into());
    }
    if state.recorder.lock().unwrap().is_some() {
        return Err(say!("сначала останови запись экрана", "stop the screen recording first"));
    }
    lang_save(&app, &lang)?;
    selftest(format!("lang set {lang}"));
    std::thread::spawn(move || {
        wind_up(&app);
        app.request_restart();
    });
    Ok(())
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

/// Перемотка трека: полоска в карточке музыки.
#[tauri::command]
fn media_seek(ms: i64) {
    std::thread::spawn(move || {
        saar_sys::init_thread();
        let ok = saar_sys::media_seek(ms);
        selftest(format!("media_seek {ms} ok={ok}"));
    });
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
        if app.is_empty() {
            // Windows не назвала плеер — вперёд выходит программа, чья музыка звучит.
            if let Some(player) = saar_sys::sound_of("", &saar_sys::app_sounds()) {
                saar_sys::launch_app(&player.key);
            }
            return;
        }
        saar_sys::focus_app(&app);
    });
}

/* ---------- мини-окна: Claude и веб-приложения из дока ---------- */
// В окне открыт настоящий сайт (claude.ai и т. п.): вход и подписка — пользователя, программа ничего не хранит и не видит.
// Мини-окно состоит из двух окон:
//   «shell» — наша оболочка (src/shell.html): чёрная скруглённая рамка, шапка с кнопками и жучок сверху;
//   «mini-<id>» — сам сайт, окно-владелец у него shell, поэтому сайт всегда лежит поверх рамки, внутри неё.
// У каждого сервиса своё окно сайта (страница не теряется), но показано одновременно только одно.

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

/// Оболочка мини-окна: создаётся один раз и переиспользуется.
fn mini_shell(app: &AppHandle) -> Option<WebviewWindow> {
    if let Some(shell) = app.get_webview_window("shell") {
        return Some(shell);
    }
    WebviewWindowBuilder::new(app, "shell", page("shell.html"))
        .title("Saar")
        .inner_size(MINI_SIZE.0, MINI_SIZE.1)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .visible(false)
        .additional_browser_args(BROWSER_ARGS)
        .build()
        .map_err(|error| selftest(format!("shell build error: {error}")))
        .ok()
}

/// Расставить оболочку и окно сайта: маленькими под островком или на весь экран.
fn mini_layout(app: &AppHandle, site: &WebviewWindow) {
    let Some(shell) = mini_shell(app) else { return };
    let Ok(Some(monitor)) = shell.primary_monitor() else { return };
    let full = app.state::<Shared>().mini_full.load(Ordering::Relaxed);
    let scale = monitor.scale_factor();
    let work = monitor.work_area();
    let (wx, wy) = (work.position.x as f64, work.position.y as f64);
    let (ww, wh) = (work.size.width as f64 / scale, work.size.height as f64 / scale);
    // Рамка в логических пикселях относительно рабочей области экрана.
    let (fx, fy, fw, fh) = if full {
        (10.0, MINI_TOP, ww - 20.0, wh - MINI_TOP - 10.0)
    } else {
        let w = MINI_SIZE.0.min(ww - 20.0);
        let h = MINI_SIZE.1.min(wh - MINI_TOP - 30.0).max(320.0);
        ((ww - w) / 2.0, MINI_TOP, w, h)
    };
    let place = |window: &WebviewWindow, x: f64, y: f64, w: f64, h: f64| {
        let _ = window.set_size(LogicalSize::new(w, h));
        let _ = window.set_position(PhysicalPosition::new((wx + x * scale).round() as i32, (wy + y * scale).round() as i32));
    };
    // Оболочка выше рамки на высоту жучка; сайт — внутри рамки под шапкой.
    place(&shell, fx, fy - SHELL_BUG, fw, fh + SHELL_BUG);
    let (sw, sh) = (fw - SHELL_PAD * 2.0, fh - SHELL_HEAD - SHELL_PAD);
    place(site, fx + SHELL_PAD, fy + SHELL_HEAD, sw, sh);
    if let Ok(hwnd) = site.hwnd() {
        saar_sys::round_corners(hwnd.0 as isize, (sw * scale) as i32, (sh * scale) as i32, (16.0 * scale) as i32);
    }
}

fn mini_hide(app: &AppHandle) {
    let current = app.state::<Shared>().mini.lock().unwrap().take();
    if let Some((id, _)) = current {
        if let Some(site) = app.get_webview_window(&mini_label(&id)) {
            rest::hide(&site);
        }
    }
    if let Some(shell) = app.get_webview_window("shell") {
        rest::hide(&shell);
    }
    app.state::<Shared>().mini_full.store(false, Ordering::Relaxed);
    mini_emit(app);
}

/// Спрятать или вернуть показанное мини-окно, не закрывая его: на время снимка «спросить Claude» оно не должно попасть в кадр.
fn mini_peek(app: &AppHandle, show: bool) {
    let Some((id, _)) = mini_current(app) else { return };
    for label in ["shell".to_string(), mini_label(&id)] {
        if let Some(window) = app.get_webview_window(&label) {
            let _ = if show { window.show() } else { window.hide() };
        }
    }
}

/// Открыть мини-окно сервиса; если оно уже открыто — закрыть. Окно, закрытое совсем (rest.rs), откроется на прежнем месте.
fn mini_toggle_now(app: &AppHandle, id: &str, url: &str, title: &str) {
    let _turn = rest::TURN.lock().unwrap();
    if mini_current(app).map(|c| c.0 == id).unwrap_or(false) {
        return mini_hide(app);
    }
    if let Some((other, _)) = mini_current(app) {
        // Показано другое — убрать только его сайт, оболочка остаётся.
        if let Some(site) = app.get_webview_window(&mini_label(&other)) {
            rest::hide(&site);
        }
    }
    let Some(shell) = mini_shell(app) else { return };
    let label = mini_label(id);
    let back = rest::place(&label);
    // Проверка на GitHub: вместо claude.ai — страница с такой же разметкой на этой же машине.
    let test = std::env::var("SAAR_CALLS_TEST").ok().filter(|url| label == calls::WINDOW && url.starts_with("http://127.0.0.1:"));
    let url = test.as_deref().or(back.as_deref()).unwrap_or(url);
    let site = match app.get_webview_window(&label) {
        Some(site) => Some(site),
        None => match url.parse() {
            Ok(parsed) if url.starts_with("https://") || url.starts_with("http://") => {
                WebviewWindowBuilder::new(app, &label, WebviewUrl::External(parsed))
                    .title(title)
                    .inner_size(MINI_SIZE.0 - SHELL_PAD * 2.0, MINI_SIZE.1 - SHELL_HEAD - SHELL_PAD)
                    .decorations(false)
                    .shadow(false)
                    .always_on_top(true)
                    .skip_taskbar(true)
                    .resizable(false)
                    .visible(false)
                    .additional_browser_args(BROWSER_ARGS)
                    .owner(&shell)
                    .and_then(|builder| builder.build())
                    .map_err(|error| selftest(format!("mini build error: {error}")))
                    .ok()
            }
            _ => {
                selftest(format!("mini bad url: {url}"));
                None
            }
        },
    };
    match site {
        Some(site) => {
            *app.state::<Shared>().mini.lock().unwrap() = Some((id.to_string(), title.to_string()));
            mini_layout(app, &site);
            rest::show(&shell);
            rest::show(&site);
            let _ = site.set_focus();
        }
        None => {
            *app.state::<Shared>().mini.lock().unwrap() = None;
            rest::hide(&shell);
        }
    }
    mini_emit(app);
}

/// Уже созданное окно — на новый адрес; адрес, на котором окно закрылось раньше, больше не нужен.
fn mini_go(app: &AppHandle, id: &str, url: &str) {
    let label = mini_label(id);
    let _turn = rest::TURN.lock().unwrap();
    rest::place(&label);
    if let Some(site) = app.get_webview_window(&label) {
        let _ = site.eval(format!("location.href = {}", serde_json::to_string(url).unwrap_or_default()));
    }
}

fn mini_site(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(&mini_label(&mini_current(app)?.0))
}

fn mini_full_now(app: &AppHandle) {
    let Some(site) = mini_site(app) else { return };
    let full = !app.state::<Shared>().mini_full.load(Ordering::Relaxed);
    app.state::<Shared>().mini_full.store(full, Ordering::Relaxed);
    mini_layout(app, &site);
    let _ = site.set_focus();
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

/// Открыть мини-окно на нужном адресе (поиск, вопрос к ИИ): уже созданное окно переходит на новый адрес.
/// `gist` — к вопросу в адресе идёт расшифровка видео, она уже в буфере: подсказать Ctrl+V.
#[tauri::command]
fn mini_open(app: AppHandle, id: String, url: String, title: String, gist: Option<bool>) {
    std::thread::spawn(move || {
        if !url.starts_with("https://") {
            return;
        }
        // В журнал — только есть ли готовый текст и его длина, без самого текста.
        selftest(format!("mini_open {id} q={} len={}", url.contains("?q="), url.len()));
        mini_go(&app, &id, &url);
        if !mini_current(&app).map(|c| c.0 == id).unwrap_or(false) {
            mini_toggle_now(&app, &id, &url, &title);
        }
        if gist == Some(true) {
            paste_hint(&app, "paste-gist");
        }
    });
}

#[tauri::command]
fn mini_full(app: AppHandle) {
    std::thread::spawn(move || mini_full_now(&app));
}

/* ---------- экран: снимок, текст с экрана, QR-код, пипетка ---------- */
/// Что получилось: картинка (путь к файлу), текст, содержимое QR-кода или цвет.
#[derive(Clone, serde::Serialize)]
struct SnipResult {
    kind: String,
    ok: bool,
    text: String,
    path: String,
    w: u32,
    h: u32,
    /// Язык распознавания («en-US»), если распознавали текст.
    lang: String,
    /// Снимок вышел чёрным: программа (фильм с защитой, банк, игра на весь экран) не даёт себя снимать.
    black: bool,
    /// Легло ли это в буфер обмена: занятый другой программой он снимка не примет, и говорить «в буфере» нельзя.
    copied: bool,
}

/// Окно, где работали до выделения (например, игра): после перевода фокус возвращается туда.
static SNIP_PREV: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
/// Номер буфера обмена после того, как его заполнил сам Saar (снимок, текст с экрана, цвет, QR, картинка из истории):
/// такое попадает в историю, но подсказок «перевести?» не вызывает — результат уже на экране.
static OWN_CLIP: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
/// Пока своё кладётся и записывается его номер, спрашивать, своё ли в буфере, рано.
static OWN_TURN: Mutex<()> = Mutex::new(());
/// Это содержимое буфера положил сам Saar?
fn clip_is_own(seq: u32) -> bool {
    let _turn = OWN_TURN.lock().unwrap();
    seq == OWN_CLIP.load(Ordering::Relaxed)
}
/// Положить в буфер своё (`put`) и запомнить номер. Не вышло — буфер целую секунду держала другая программа, там по-прежнему чужое.
fn own_clip(put: impl FnOnce() -> bool) -> bool {
    let start = Instant::now();
    if !saar_sys::clipboard_ready() {
        selftest("clip own waits".to_string());
    }
    let ok = {
        let _turn = OWN_TURN.lock().unwrap();
        let ok = put();
        if ok {
            OWN_CLIP.store(saar_sys::clipboard_seq(), Ordering::Relaxed);
        }
        ok
    };
    selftest(format!("clip own ok={ok} ms={}", start.elapsed().as_millis()));
    ok
}

/// Прозрачное окно поверх основного монитора: в нём выделяют область или выбирают точку.
fn snip_window(app: &AppHandle) -> Option<WebviewWindow> {
    if let Some(window) = app.get_webview_window("snip") {
        return Some(window);
    }
    WebviewWindowBuilder::new(app, "snip", page("snip.html"))
        .title("Saar")
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .visible(false)
        .additional_browser_args(BROWSER_ARGS)
        .build()
        .map_err(|error| selftest(format!("snip build error: {error}")))
        .ok()
}

/// Выделение закончено; окно ещё немного ждёт наготове (rest.rs).
fn snip_hide(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("snip") {
        let _ = window.hide();
        rest::idle("snip");
    }
}

/// Запомнить окно, где работают сейчас, — свои окна не в счёт.
fn snip_front(app: &AppHandle) {
    let prev = saar_sys::foreground_window();
    #[cfg(windows)]
    let own = app.webview_windows().values().any(|w| w.hwnd().map(|h| h.0 as isize == prev).unwrap_or(false));
    #[cfg(not(windows))]
    let own = !app.webview_windows().is_empty() && prev == 0;
    if !own {
        SNIP_PREV.store(prev, Ordering::Relaxed);
    }
}

/// Вернуть фокус окну, где работали до выделения.
fn snip_back() {
    let prev = SNIP_PREV.swap(0, Ordering::Relaxed);
    if prev != 0 {
        saar_sys::activate_window(prev);
    }
}

/// Режимы: full — весь экран сразу; area, text, qr, tr (перевод) — сначала выделить область; color — выбрать точку.
#[tauri::command]
fn snip_start(app: AppHandle, mode: String) {
    *app.state::<Shared>().snip.lock().unwrap() = mode.clone();
    snip_front(&app);
    if mode == "ask" {
        // После снимка фокус получит окно Claude, а не прежнее окно.
        ASK_CLAUDE.store(mini_current(&app).map(|c| c.0 == "claude").unwrap_or(false), Ordering::Relaxed);
        SNIP_PREV.store(0, Ordering::Relaxed);
    }
    // Раскрытая карточка сворачивается: по Ctrl+Alt+T она бы закрывала экран, с которого выделяют.
    let _ = app.emit_to("main", "snip-on", ());
    std::thread::spawn(move || {
        selftest(format!("snip start mode={mode}"));
        if mode == "ask" {
            mini_peek(&app, false);
        }
        if mode == "full" {
            snip_finish(&app, "full", [0.0; 4]);
            return;
        }
        let turn = rest::TURN.lock().unwrap();
        rest::awake("snip");
        let window = snip_window(&app);
        drop(turn);
        let Some(window) = window else { return };
        if let Ok(Some(monitor)) = window.primary_monitor() {
            let _ = window.set_position(*monitor.position());
            let _ = window.set_size(*monitor.size());
        }
        let _ = window.emit("snip-mode", &mode);
        let _ = window.show();
        let _ = window.set_focus();
    });
}

#[tauri::command]
fn snip_mode(state: State<Shared>) -> String {
    state.snip.lock().unwrap().clone()
}

#[tauri::command]
fn snip_cancel(app: AppHandle) {
    snip_hide(&app);
    if app.state::<Shared>().snip.lock().unwrap().as_str() == "ask" {
        // Передумал показывать экран — мини-окно возвращается как было.
        ASK_CLAUDE.store(false, Ordering::Relaxed);
        mini_peek(&app, true);
        if let Some(site) = mini_site(&app) {
            let _ = site.set_focus();
        }
    }
    snip_back();
    selftest("snip cancel");
}

/* ---------- новогодний салют ---------- */

/// Какой год встречаем и докуда сверху экран занят островком (логические пиксели) — для salute.html.
static SALUTE: Mutex<(u32, f64)> = Mutex::new((0, 0.0));
/// Номер салюта: страховка закрывает только своё окно.
static SALUTE_N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Салют на весь экран: прозрачное окно поверх монитора с островком, рисует его salute.html.
/// Клики проходят насквозь, фокус не забирает. Закрывается само (salute_end); зависнет страница — закроем через 40 с,
/// чтобы затемнение не осталось на экране.
#[tauri::command]
fn salute(app: AppHandle, year: u32, top: f64) {
    *SALUTE.lock().unwrap() = (year, top);
    std::thread::spawn(move || {
        if app.get_webview_window("salute").is_some() {
            return; // уже идёт
        }
        let mine = SALUTE_N.fetch_add(1, Ordering::Relaxed) + 1;
        let built = WebviewWindowBuilder::new(&app, "salute", page("salute.html"))
            .title("Saar")
            .decorations(false)
            .transparent(true)
            .shadow(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .resizable(false)
            .focused(false)
            .focusable(false)
            .visible(false)
            .additional_browser_args(BROWSER_ARGS)
            .build();
        if let Err(error) = built {
            selftest(format!("salute build error: {error}"));
            return;
        }
        selftest(format!("salute start year={year}"));
        std::thread::sleep(Duration::from_secs(40));
        if SALUTE_N.load(Ordering::Relaxed) == mine {
            if let Some(window) = app.get_webview_window("salute") {
                selftest("salute closed by timer");
                let _ = window.destroy();
            }
        }
    });
}

#[tauri::command]
fn salute_info() -> (u32, f64) {
    *SALUTE.lock().unwrap()
}

/// Страница готова — показать окно и вернуть островок поверх него.
#[tauri::command(async)]
fn salute_show(app: AppHandle) {
    let (Some(window), Some(main)) = (app.get_webview_window("salute"), app.get_webview_window("main")) else { return };
    if let Ok(Some(monitor)) = main.primary_monitor() {
        let _ = window.set_position(*monitor.position());
        let _ = window.set_size(*monitor.size());
    }
    let _ = window.set_ignore_cursor_events(true);
    let _ = window.show();
    #[cfg(windows)]
    if let Ok(hwnd) = main.hwnd() {
        saar_sys::raise(hwnd.0 as isize);
    }
    selftest(format!("salute shown size={:?}", window.outer_size().ok()));
}

/// Отыграл или хватит.
#[tauri::command(async)]
fn salute_end(app: AppHandle) {
    if let Some(window) = app.get_webview_window("salute") {
        let _ = window.destroy();
        selftest("salute end");
    }
    let _ = app.emit_to("main", "salute-end", ());
}

/// Подсказка Ctrl+V над окном: «paste» — снимок, «paste-text» — текст, «paste-gist» — расшифровка видео.
fn paste_hint(app: &AppHandle, kind: &'static str) {
    *ASK_HINT.lock().unwrap() = (unix_ms(), kind);
    let _ = app.emit_to("shell", "shell-hint", kind);
}

/// Оболочка мини-окна только что открылась: показать ли подсказку Ctrl+V и какую.
#[tauri::command]
fn shell_hint() -> &'static str {
    let (at, kind) = std::mem::take(&mut *ASK_HINT.lock().unwrap());
    if unix_ms().saturating_sub(at) < 10_000 { kind } else { "" }
}

/// Капля после скриншота (или длинного текста): «Спросить Claude» — то, что нужно, уже в буфере.
/// Открыть Claude (был открыт — тот же разговор) и подсказать Ctrl+V; вставляет и отправляет он сам.
#[tauri::command]
fn claude_with_clip(app: AppHandle, text: bool) {
    std::thread::spawn(move || ask_show(&app, true, text));
}

fn unix_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// «Спросить Claude про экран»: снимок уже в буфере. Окно Claude было открыто — возвращается тот же разговор,
/// не было — открывается новый чат. Над окном подсказка «Ctrl+V»: вставляет и отправляет он сам, Saar в сайт ничего не вводит.
fn ask_after(app: &AppHandle, ok: bool) {
    ask_show(app, ok, false);
}

fn ask_show(app: &AppHandle, ok: bool, text: bool) {
    let same = ASK_CLAUDE.swap(false, Ordering::Relaxed);
    let claude_shown = mini_current(app).map(|c| c.0 == "claude").unwrap_or(false);
    if !ok || claude_shown {
        mini_peek(app, true);
        if let Some(site) = mini_site(app) {
            let _ = site.set_focus();
        }
    } else {
        mini_go(app, "claude", CLAUDE_URL);
        mini_toggle_now(app, "claude", CLAUDE_URL, "Claude");
    }
    if ok {
        paste_hint(app, if text { "paste-text" } else { "paste" });
    }
    selftest(format!("ask claude ok={ok} same={same} text={text}"));
}

/// Цвет точки экрана для пипетки: «#rrggbb».
#[tauri::command]
fn pixel_at(x: i32, y: i32) -> Option<String> {
    saar_sys::pixel_at(x, y).map(|c| format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2]))
}

/// Область выбрана (координаты в пикселях экрана от угла основного монитора).
#[tauri::command]
fn snip_done(app: AppHandle, mode: String, x: f64, y: f64, w: f64, h: f64) {
    std::thread::spawn(move || snip_finish(&app, &mode, [x, y, w, h]));
}

/// Дата и время для имени файла (UTC): 2026-12-18 21-40-05.
fn stamp() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64;
    let (days, rem) = (secs.div_euclid(86400), secs.rem_euclid(86400));
    let z = days + 719_468;
    let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + if month <= 2 { 1 } else { 0 };
    format!("{year:04}-{month:02}-{day:02} {:02}-{:02}-{:02}", rem / 3600, rem % 3600 / 60, rem % 60)
}

/// Что островок рисует на экране прямо сейчас (в пикселях экрана): капсула с кружками, карточка или строка в игре.
fn island_shapes(app: &AppHandle) -> Vec<[f64; 4]> {
    let Some(window) = app.get_webview_window("main").filter(|w| w.is_visible().unwrap_or(false)) else { return Vec::new() };
    let (Ok(pos), Ok(k)) = (window.outer_position(), window.scale_factor()) else { return Vec::new() };
    let state = app.state::<Shared>();
    let shapes = [*state.rect.lock().unwrap(), *state.bar_rect.lock().unwrap()];
    shapes.into_iter().filter(|r| r[2] > 0.0 && r[3] > 0.0).map(|[x, y, w, h]| [pos.x as f64 + x * k, pos.y as f64 + y * k, w * k, h * k]).collect()
}

/// Стоит ли сам островок в выделенном месте (r — в пикселях экрана от угла основного монитора).
fn island_in(app: &AppHandle, r: [f64; 4]) -> bool {
    island_shapes(app).iter().any(|s| saar_sys::live::overlap(*s, r) > 0.0)
}

/// Снять выделенное место (full — весь экран). `island`, `overlay` — спрятать на это мгновение островок и окно выделения.
fn snip_grab(app: &AppHandle, mode: &str, r: [f64; 4], island: bool, overlay: bool) -> Option<saar_sys::Shot> {
    let main = app.get_webview_window("main").filter(|_| island);
    let snip = app.get_webview_window("snip").filter(|_| overlay);
    if let Some(main) = &main {
        let _ = main.hide();
    }
    if let Some(snip) = &snip {
        let _ = snip.hide();
    }
    std::thread::sleep(Duration::from_millis(if island || overlay { 220 } else { 120 }));
    let shot = saar_sys::screen_grab();
    if let Some(main) = &main {
        // При фильме на весь экран островок и был спрятан; в игре его окно — это игровая строка.
        if !app.state::<Shared>().covered.load(Ordering::Relaxed) {
            let _ = main.show();
            let _ = main.set_always_on_top(true);
        }
    }
    if let Some(snip) = &snip {
        let _ = snip.show();
    }
    shot.and_then(|s| if mode == "full" { Some(s) } else { s.crop(r[0] as i32, r[1] as i32, r[2] as i32, r[3] as i32) })
}

fn snip_finish(app: &AppHandle, mode: &str, r: [f64; 4]) {
    saar_sys::init_thread();
    // Перевод показывается у выделенного текста, поэтому окно выделения остаётся на экране. Снимку оно не мешает:
    // внутри рамки оно пустое, а карточку страница рисует только после снимка (событие snip-shot). Прятать его от захвата
    // (WDA_EXCLUDEFROMCAPTURE) нельзя: спрятанное и показанное снова, такое окно закрывает снимок экрана чёрным.
    let tr = mode == "tr";
    if !tr {
        snip_hide(app);
        if mode != "ask" {
            snip_back();
        }
    }
    let mut out = SnipResult { kind: mode.to_string(), ok: false, text: String::new(), path: String::new(), w: 0, h: 0, lang: String::new(), black: false, copied: false };
    if mode == "color" {
        std::thread::sleep(Duration::from_millis(140));
        if let Some(c) = saar_sys::pixel_at(r[0] as i32, r[1] as i32) {
            out.text = format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2]);
            out.ok = true;
            out.copied = own_clip(|| saar_sys::set_clipboard_text(&out.text));
        }
    } else {
        // Сам островок в кадр не попадает: на мгновение прячется. Во время записи экрана его на снимках и так нет,
        // а при переводе он прячется, только если стоит в выделенном месте.
        let recording = app.state::<Shared>().recorder.lock().unwrap().is_some();
        let mut part = snip_grab(app, mode, r, !recording && (!tr || island_in(app, r)), false);
        if tr {
            let _ = app.emit_to("snip", "snip-shot", ());
        }
        if let (true, Some(first)) = (matches!(mode, "text" | "tr"), &part) {
            let mut read = snip_read(first, tr);
            // Снимок пустой, одним цветом: снять ещё раз, спрятав всё своё, — вдруг кадр закрыло окно Saar.
            if read.0.is_empty() && first.flat().is_some() {
                selftest(format!("snip flat {:?}, again", first.flat()));
                if let Some(second) = snip_grab(app, mode, r, !recording, tr) {
                    read = snip_read(&second, tr);
                    part = Some(second);
                }
            }
            (out.text, out.lang) = read;
            out.ok = !out.text.is_empty();
        }
        if let Some(part) = part {
            out.w = part.w;
            out.h = part.h;
            out.black = !out.ok && part.flat().is_some_and(|c| c.iter().all(|v| *v < 12));
            match mode {
                // Перевод в буфер не кладётся сам: скопировать — кнопкой или Enter у перевода.
                "tr" => {}
                "text" => {
                    if out.ok {
                        out.copied = own_clip(|| saar_sys::set_clipboard_text(&out.text));
                    }
                }
                "qr" => {
                    if let Some(text) = part.qr().or_else(|| part.doubled().qr()) {
                        out.ok = true;
                        out.text = text;
                        out.copied = own_clip(|| saar_sys::set_clipboard_text(&out.text));
                    }
                }
                // Для Claude: только в буфер (в «Изображения» не кладётся), окно Claude откроется само.
                "ask" => {
                    out.copied = own_clip(|| saar_sys::set_clipboard_image(&part));
                    out.ok = out.copied;
                }
                _ => {
                    if let (Some(png), Ok(dir)) = (part.png(), app.path().picture_dir()) {
                        let dir = dir.join("Saar");
                        let _ = std::fs::create_dir_all(&dir);
                        let file = dir.join(format!("Saar {}.png", stamp()));
                        if std::fs::write(&file, png).is_ok() {
                            out.path = file.to_string_lossy().to_string();
                            out.ok = true;
                        }
                    }
                    out.copied = own_clip(|| saar_sys::set_clipboard_image(&part));
                    let at = if mode == "full" { (0, 0) } else { (r[0].max(0.0) as i32, r[1].max(0.0) as i32) };
                    *app.state::<Shared>().shot_at.lock().unwrap() = Some(ShotAt { size: (part.w, part.h), at, when: unix_ms() });
                    if std::env::var("SAAR_SELFTEST").is_ok() {
                        selftest(format!("ocr probe chars={:?} qr={:?}", saar_sys::ocr(&part).map(|t| t.chars().count()), part.qr().is_some()));
                    }
                }
            }
        }
    }
    if tr {
        // Окно выделения — снова сверху и с фокусом: в нём сейчас появится перевод.
        if let Some(window) = app.get_webview_window("snip") {
            let _ = window.set_always_on_top(true);
            let _ = window.set_focus();
        }
    }
    selftest(format!(
        "snip done mode={mode} ok={} copied={} size={}x{} path={} text_len={} lang={} black={}",
        out.ok,
        out.copied,
        out.w,
        out.h,
        out.path,
        out.text.chars().count(),
        out.lang,
        out.black
    ));
    if mode == "ask" {
        ask_after(app, out.ok);
    }
    let _ = app.emit("snip", out);
}

/// Текст на снимке и язык, на котором он распознан; текста нет — пусто. Мелкий снимок сначала увеличивается.
/// Для перевода строки собираются в фразы, а текст поверх картинки читается так же внимательно, как в живом переводе.
fn snip_read(part: &saar_sys::Shot, tr: bool) -> (String, String) {
    if tr {
        let seen = saar_sys::Reader::new().once(part);
        return (saar_sys::live::bang(&live_text(&seen.lines)), seen.lang);
    }
    let big = (part.w < 1400 && part.h < 900).then(|| part.doubled());
    match saar_sys::ocr_best(big.as_ref().unwrap_or(part)) {
        Some((text, lang)) if !text.trim().is_empty() => (text, lang),
        _ => (String::new(), String::new()),
    }
}

#[tauri::command]
fn mini_close(app: AppHandle) {
    std::thread::spawn(move || mini_hide(&app));
}

/// Кнопки шапки: назад по истории сайта и обновить страницу.
#[tauri::command]
fn mini_nav(app: AppHandle, action: String) {
    if let Some(site) = mini_site(&app) {
        let _ = site.eval(if action == "back" { "history.back()" } else { "location.reload()" });
    }
}

#[tauri::command]
fn mini_state(app: AppHandle) {
    mini_emit(&app);
}

/// Громкость с ползунка островка.
#[tauri::command]
fn set_volume(percent: u8) {
    std::thread::spawn(move || {
        saar_sys::init_thread();
        saar_sys::set_volume(percent);
    });
}

/// Блокировка, сон, перезагрузка, выключение — по кнопкам страницы «Управление».
#[tauri::command]
fn power_action(action: String) {
    selftest(format!("power_action {action}"));
    if std::env::var("SAAR_SELFTEST").is_err() {
        saar_sys::power_action(&action);
    }
}

/* ---------- устройства: выход звука, мышь и клавиатура Logitech ---------- */
/// Куда может идти звук и куда идёт сейчас.
#[tauri::command(async)]
fn audio_outputs() -> Vec<saar_sys::AudioOut> {
    saar_sys::init_thread();
    saar_sys::audio_outputs()
}

/// Переключить звук на другое устройство (колонки, наушники).
#[tauri::command(async)]
fn set_audio_output(id: String) -> bool {
    saar_sys::init_thread();
    let ok = saar_sys::set_audio_output(&id);
    selftest(format!("set_audio_output ok={ok}"));
    ok
}

/* ---------- звук по программам ---------- */

/// Имя файла из пути: «C:\\…\\Spotify.exe» → «Spotify.exe».
fn file_name(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

/// Программы, у которых сейчас есть звук, и громкость каждой; player — чья из них музыка (путь программы).
#[derive(serde::Serialize)]
struct Mix {
    list: Vec<saar_sys::AppSound>,
    player: Option<String>,
}

#[tauri::command(async)]
fn app_sounds(player: String) -> Mix {
    saar_sys::init_thread();
    let list = saar_sys::app_sounds();
    let player = saar_sys::sound_of(&player, &list).map(|a| a.key.clone());
    Mix { list, player }
}

/// Громкость (0–100) и «без звука» одной программы; None — не трогать.
#[tauri::command(async)]
fn set_app_sound(key: String, percent: Option<u8>, muted: Option<bool>) -> bool {
    saar_sys::init_thread();
    let n = saar_sys::set_app_sound(&key, percent, muted);
    selftest(format!("app sound {} percent={percent:?} muted={muted:?} sessions={n}", file_name(&key)));
    n > 0
}

/// Музыка, убавленная на время созвона: чья, сколько было и сколько стало.
#[derive(Clone, serde::Serialize)]
struct Ducked {
    key: String,
    name: String,
    was: u8,
    now: u8,
}

/// Созвон начался — сделать плеер тише (percent — сколько оставить от его громкости).
/// None: плеера не слышно, он уже тихий или говорят в нём же (созвон и музыка в одном браузере — громкость у них общая).
#[tauri::command(async)]
fn music_duck(player: String, call: String, percent: u8) -> Option<Ducked> {
    saar_sys::init_thread();
    let list = saar_sys::app_sounds();
    let found = saar_sys::sound_of(&player, &list);
    let same = found.map(|a| file_name(&a.key).trim_end_matches(".exe").eq_ignore_ascii_case(call.trim_end_matches(".exe")));
    let app = found.filter(|a| same == Some(false) && !a.muted && a.volume >= 10);
    selftest(format!("music duck player={player} call={call} found={:?} same={same:?}", found.map(|a| (file_name(&a.key).to_string(), a.volume, a.muted, a.playing))));
    let app = app?;
    let now = (app.volume as u32 * percent.min(100) as u32 / 100).max(3) as u8;
    if !saar_sys::fade_app_sound(&app.key, now, 600) {
        return None;
    }
    selftest(format!("music duck {} {} -> {now}", file_name(&app.key), app.volume));
    Some(Ducked { key: app.key.clone(), name: app.name.clone(), was: app.volume, now })
}

/// Созвон кончился — вернуть громкость. back — вернул; changed — её уже поменяли руками, не трогаю;
/// absent — программа закрыта или ещё молчит: Windows запомнила тихую громкость, вернуть, когда зазвучит.
#[tauri::command(async)]
fn music_back(key: String, was: u8, now: u8) -> &'static str {
    saar_sys::init_thread();
    let how = match saar_sys::app_sounds().iter().find(|a| a.key.eq_ignore_ascii_case(&key)) {
        None => "absent",
        Some(a) if a.volume.abs_diff(now) > 2 => "changed",
        Some(_) if saar_sys::fade_app_sound(&key, was, 900) => "back",
        Some(_) => "absent",
    };
    selftest(format!("music back {} {now} -> {was}: {how}", file_name(&key)));
    how
}

/// Что сама Windows делает с остальным звуком во время разговора: 0 — выключает, 1 — тише на 80 %, 2 — на 50 %, 3 — ничего.
/// set — поменять (на миг появится окно Windows «Звук» → «Связь»); в ответ — что стоит теперь.
#[tauri::command(async)]
fn windows_ducking(set: Option<u32>) -> u32 {
    if let Some(how) = set {
        let ok = saar_sys::set_windows_ducking(how);
        selftest(format!("windows ducking set={how} ok={ok}"));
    }
    saar_sys::windows_ducking()
}

/* ---------- картинки в истории буфера ---------- */

/// Новая картинка в буфере: в историю — уменьшенная копия для показа, сама картинка остаётся в памяти программы,
/// упакованной: точками один снимок экрана — 8 МБ, а помним шесть.
fn clip_image(app: &AppHandle, shot: saar_sys::Shot, own: bool) {
    let id = shot.hash();
    let (w, h) = (shot.w, shot.h);
    let (Some(png), Some(whole)) = (shot.fit(360, 220).png(), shot.png()) else { return };
    let kept = whole.len();
    {
        let state = app.state::<Shared>();
        let mut list = state.clip_images.lock().unwrap();
        list.retain(|(old, _)| *old != id);
        list.insert(0, (id, whole));
        list.truncate(6);
    }
    selftest(format!("clip image {w}x{h} thumb={} kept={kept} own={own}", png.len()));
    let url = format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png));
    let _ = app.emit("clip-image", serde_json::json!({ "id": id.to_string(), "url": url, "w": w, "h": h, "own": own }));
}

fn clip_png(state: &State<Shared>, id: &str) -> Option<Vec<u8>> {
    state.clip_images.lock().unwrap().iter().find(|(k, _)| k.to_string() == id).map(|(_, png)| png.clone())
}
fn clip_find(state: &State<Shared>, id: &str) -> Option<saar_sys::Shot> {
    saar_sys::Shot::from_png(&clip_png(state, id)?)
}

/// Вернуть картинку из истории в буфер обмена.
#[tauri::command(async)]
fn clip_image_copy(state: State<Shared>, id: String) -> bool {
    let ok = clip_find(&state, &id).is_some_and(|shot| own_clip(|| saar_sys::set_clipboard_image(&shot)));
    selftest(format!("clip image copy ok={ok}"));
    ok
}

/// Сохранить картинку из истории в «Изображения\Saar» — путь к файлу или ничего.
#[tauri::command(async)]
fn clip_image_save(app: AppHandle, state: State<Shared>, id: String) -> Option<String> {
    let png = clip_png(&state, &id)?;
    let dir = app.path().picture_dir().ok()?.join("Saar");
    let _ = std::fs::create_dir_all(&dir);
    let file = dir.join(format!("Saar {}.png", stamp()));
    std::fs::write(&file, png).ok()?;
    selftest(format!("clip image saved {}", file.display()));
    Some(file.to_string_lossy().to_string())
}

#[tauri::command]
fn clip_images_clear(state: State<Shared>) {
    state.clip_images.lock().unwrap().clear();
}

/// Текст на картинке из истории буфера — для подсказки «Перевести скриншот?». Распознаётся на этом ПК, никуда не уходит.
#[tauri::command(async)]
fn clip_image_text(state: State<Shared>, id: String) -> Option<String> {
    let shot = clip_find(&state, &id)?;
    if shot.w < 120 || shot.h < 24 || shot.w as u64 * shot.h as u64 > 3840 * 2160 {
        return None;
    }
    saar_sys::init_thread();
    let source = if shot.w < 1400 && shot.h < 900 { shot.doubled() } else { shot };
    let (text, lang) = saar_sys::ocr_best(&source)?;
    selftest(format!("clip image text lang={lang} chars={}", text.chars().count()));
    Some(text)
}

/* ---------- пометки на снимке и закреплённые снимки ---------- */

/// Закреплённый снимок: окно, картинка (в PNG — раз в десять меньше памяти, чем точками) и её настоящий размер.
struct Pin {
    label: String,
    png: Vec<u8>,
    size: (f64, f64),
}

/// Поля окна закреплённого снимка — для тени, в логических пикселях (столько же в pin.html).
const PIN_PAD: f64 = 20.0;
/// Каждый закреплённый снимок — своё окно: больше восьми не даём.
const PINS_MAX: usize = 8;
static PIN_N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Окно поверх всех: прозрачное, без рамки, на панели задач его нет. Само фокус не берёт: закреплённый снимок
/// не должен перебивать того, кто печатает; окну с пометками фокус даёт mark_show.
fn overlay(app: &AppHandle, label: &str, file: &str) -> Option<WebviewWindow> {
    WebviewWindowBuilder::new(app, label, page(file))
        .title("Saar")
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .visible(false)
        .focused(false)
        .additional_browser_args(BROWSER_ARGS)
        .build()
        .map_err(|error| selftest(format!("{label} build error: {error}")))
        .ok()
}

/// Окно с пометками — на весь основной монитор.
fn mark_fill(window: &WebviewWindow) {
    if let Ok(Some(monitor)) = window.primary_monitor() {
        let _ = window.set_position(*monitor.position());
        let _ = window.set_size(*monitor.size());
    }
}

/// Рисовать на картинке из истории буфера. Снял её только что сам Saar — она встанет туда же, где была на экране.
#[tauri::command]
fn mark_open(app: AppHandle, state: State<Shared>, id: String) -> bool {
    let Some(shot) = clip_find(&state, &id) else { return false };
    let fresh = |a: &ShotAt| a.size == (shot.w, shot.h) && unix_ms().saturating_sub(a.when) < 3 * 60_000;
    let at = state.shot_at.lock().unwrap().filter(fresh).map(|a| a.at);
    selftest(format!("mark open {}x{} at={at:?}", shot.w, shot.h));
    *state.mark.lock().unwrap() = Some((shot, at));
    snip_front(&app);
    std::thread::spawn(move || match app.get_webview_window("mark") {
        Some(window) => {
            let _ = window.emit("mark-load", ());
        }
        None => {
            if let Some(window) = overlay(&app, "mark", "mark.html") {
                mark_fill(&window);
            }
        }
    });
    true
}

#[tauri::command]
fn mark_info(state: State<Shared>) -> Option<serde_json::Value> {
    state.mark.lock().unwrap().as_ref().map(|(_, at)| serde_json::json!({ "x": at.map(|a| a.0), "y": at.map(|a| a.1) }))
}

#[tauri::command(async)]
fn mark_image(state: State<Shared>) -> tauri::ipc::Response {
    let shot = state.mark.lock().unwrap().as_ref().map(|(shot, _)| shot.clone());
    tauri::ipc::Response::new(shot.and_then(|s| s.png()).unwrap_or_default())
}

/// Страница нарисовала снимок — показать окно на весь основной монитор.
#[tauri::command(async)]
fn mark_show(app: AppHandle) {
    let Some(window) = app.get_webview_window("mark") else { return };
    mark_fill(&window);
    let _ = window.show();
    let _ = window.set_focus();
    selftest(format!("mark shown {:?}", window.outer_size().ok()));
}

/// Закрыть пометки и вернуть фокус окну, где работали.
fn mark_end(app: &AppHandle) {
    app.state::<Shared>().mark.lock().unwrap().take();
    if let Some(window) = app.get_webview_window("mark") {
        let _ = window.destroy();
    }
    snip_back();
}

#[tauri::command(async)]
fn mark_cancel(app: AppHandle) {
    mark_end(&app);
    selftest("mark cancel");
}

fn raw_png<'a>(request: &'a tauri::ipc::Request<'_>) -> Option<&'a Vec<u8>> {
    match request.body() {
        tauri::ipc::InvokeBody::Raw(png) => Some(png),
        _ => None,
    }
}

/// Готово: картинка с пометками — в буфер и в «Изображения\Saar», рядом с самим снимком.
#[tauri::command(async)]
fn mark_done(app: AppHandle, request: tauri::ipc::Request) -> bool {
    let Some((png, shot)) = raw_png(&request).and_then(|png| Some((png, saar_sys::Shot::from_png(png)?))) else { return false };
    let mut out = SnipResult { kind: "mark".into(), ok: false, text: String::new(), path: String::new(), w: shot.w, h: shot.h, lang: String::new(), black: false, copied: false };
    if let Ok(dir) = app.path().picture_dir() {
        let dir = dir.join("Saar");
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join(say!("Saar {} с пометками.png", "Saar {} marked up.png", stamp()));
        if std::fs::write(&file, png).is_ok() {
            out.path = file.to_string_lossy().to_string();
        }
    }
    out.copied = own_clip(|| saar_sys::set_clipboard_image(&shot));
    out.ok = out.copied || !out.path.is_empty();
    selftest(format!("mark done {}x{} copied={} path={}", shot.w, shot.h, out.copied, out.path));
    mark_end(&app);
    let _ = app.emit("snip", out);
    true
}

/// Закрепить поверх окон прямо там, где снимок сейчас на экране (заголовок x-place: x,y,ширина,высота в пикселях).
#[tauri::command(async)]
fn mark_pin(app: AppHandle, request: tauri::ipc::Request) -> bool {
    let Some(png) = raw_png(&request) else { return false };
    let Some(shot) = saar_sys::Shot::from_png(png) else { return false };
    let place: Vec<f64> = request.headers().get("x-place").and_then(|v| v.to_str().ok()).unwrap_or("").split(',').filter_map(|v| v.parse().ok()).collect();
    let &[x, y, w, h] = place.as_slice() else { return false };
    let ok = pin_new(&app, png.clone(), (shot.w, shot.h), [x, y, w, h]);
    if ok {
        mark_end(&app);
    }
    ok
}

/// Закрепить картинку из истории буфера: только что снятую — на её месте, остальные — посередине экрана.
#[tauri::command(async)]
fn pin_clip(app: AppHandle, state: State<Shared>, id: String) -> bool {
    let Some(shot) = clip_find(&state, &id) else { return false };
    let Some(monitor) = app.primary_monitor().ok().flatten() else { return false };
    let (mw, mh) = (monitor.size().width as f64, monitor.size().height as f64);
    // На своём месте — один к одному; снимок почти во весь экран так закрыл бы всё, он уменьшается.
    let small = (shot.w as f64 * shot.h as f64) < mw * mh * 0.6;
    let at = state.shot_at.lock().unwrap().filter(|a| small && a.size == (shot.w, shot.h) && unix_ms().saturating_sub(a.when) < 3 * 60_000);
    let k = if at.is_some() { 1.0 } else { (mw * 0.6 / shot.w as f64).min(mh * 0.6 / shot.h as f64).min(1.0) };
    let (w, h) = (shot.w as f64 * k, shot.h as f64 * k);
    let (x, y) = at.map(|a| (a.at.0 as f64, a.at.1 as f64)).unwrap_or(((mw - w) / 2.0, (mh - h) / 2.0));
    let Some(png) = shot.png() else { return false };
    pin_new(&app, png, (shot.w, shot.h), [x, y, w, h])
}

fn pin_new(app: &AppHandle, png: Vec<u8>, size: (u32, u32), r: [f64; 4]) -> bool {
    let state = app.state::<Shared>();
    let label = format!("pin-{}", PIN_N.fetch_add(1, Ordering::Relaxed) + 1);
    {
        let mut pins = state.pins.lock().unwrap();
        if pins.len() >= PINS_MAX {
            return false;
        }
        pins.push(Pin { label: label.clone(), png, size: (size.0 as f64, size.1 as f64) });
    }
    let Some(window) = overlay(app, &label, "pin.html") else {
        state.pins.lock().unwrap().retain(|p| p.label != label);
        return false;
    };
    if let Ok(Some(monitor)) = app.primary_monitor() {
        let (pad, o) = (PIN_PAD * monitor.scale_factor(), monitor.position());
        pin_place(&window, [o.x as f64 + r[0] - pad, o.y as f64 + r[1] - pad, r[2] + 2.0 * pad, r[3] + 2.0 * pad]);
    }
    selftest(format!("{label} new {r:?}"));
    pins_say(app);
    true
}

fn pin_place(window: &WebviewWindow, r: [f64; 4]) {
    #[cfg(windows)]
    if let Ok(hwnd) = window.hwnd() {
        saar_sys::place_window(hwnd.0 as isize, r[0].round() as i32, r[1].round() as i32, r[2].round() as i32, r[3].round() as i32);
    }
    #[cfg(not(windows))]
    let _ = (window, r);
}

/// Сколько закреплено — островку.
fn pins_say(app: &AppHandle) {
    let n = app.state::<Shared>().pins.lock().unwrap().len();
    let _ = app.emit_to("main", "pins", n);
}

#[tauri::command(async)]
fn pin_image(window: WebviewWindow, state: State<Shared>) -> tauri::ipc::Response {
    let png = state.pins.lock().unwrap().iter().find(|p| p.label == window.label()).map(|p| p.png.clone());
    tauri::ipc::Response::new(png.unwrap_or_default())
}

#[tauri::command(async)]
fn pin_show(window: WebviewWindow) {
    let _ = window.show();
    selftest(format!("{} shown pos={:?} size={:?}", window.label(), window.outer_position().ok(), window.outer_size().ok()));
}

#[tauri::command]
fn pin_drag(window: WebviewWindow) {
    let _ = window.start_dragging();
}

/// Колесо над закреплённым снимком: больше или меньше, точка под курсором остаётся на месте (fx, fy — доли картинки).
#[tauri::command]
fn pin_zoom(window: WebviewWindow, state: State<Shared>, up: bool, fx: f64, fy: f64) {
    let Some((sw, sh)) = state.pins.lock().unwrap().iter().find(|p| p.label == window.label()).map(|p| p.size) else { return };
    let (Ok(pos), Ok(size), Ok(scale)) = (window.outer_position(), window.outer_size(), window.scale_factor()) else { return };
    let pad = PIN_PAD * scale;
    let w = size.width as f64 - 2.0 * pad;
    // От 64 точек по короткой стороне до четырёх настоящих размеров.
    let (least, most) = ((64.0 * scale / sw.min(sh)).min(1.0), 4.0);
    let k = (w / sw * if up { 1.12 } else { 1.0 / 1.12 }).clamp(least, most);
    let (nw, nh) = (sw * k, sh * k);
    let (x, y) = (pos.x as f64 + pad + (w - nw) * fx.clamp(0.0, 1.0), pos.y as f64 + pad + (size.height as f64 - 2.0 * pad - nh) * fy.clamp(0.0, 1.0));
    pin_place(&window, [x - pad, y - pad, nw + 2.0 * pad, nh + 2.0 * pad]);
    selftest(format!("{} zoom {k:.2} at {x:.0},{y:.0} size {nw:.0}x{nh:.0}", window.label()));
}

#[tauri::command(async)]
fn pin_copy(window: WebviewWindow, state: State<Shared>) -> bool {
    let png = state.pins.lock().unwrap().iter().find(|p| p.label == window.label()).map(|p| p.png.clone());
    png.and_then(|b| saar_sys::Shot::from_png(&b)).is_some_and(|s| own_clip(|| saar_sys::set_clipboard_image(&s)))
}

#[tauri::command(async)]
fn pin_close(app: AppHandle, window: WebviewWindow) {
    app.state::<Shared>().pins.lock().unwrap().retain(|p| p.label != window.label());
    selftest(format!("{} closed", window.label()));
    let _ = window.destroy();
    pins_say(&app);
}

#[tauri::command(async)]
fn pins_close(app: AppHandle) {
    let all = std::mem::take(&mut *app.state::<Shared>().pins.lock().unwrap());
    for pin in &all {
        if let Some(window) = app.get_webview_window(&pin.label) {
            let _ = window.destroy();
        }
    }
    selftest(format!("pins closed {}", all.len()));
    pins_say(&app);
}

/* ---------- живой перевод ---------- */

/// Номер слежения: начали новое или убрали — прежний поток видит чужой номер и заканчивает.
static LIVE_JOB: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static LIVE_ON: AtomicBool = AtomicBool::new(false);
static LIVE_PAUSED: AtomicBool = AtomicBool::new(false);
/// Окно стало другого размера, место угадано по долям, и текста там пока не видно: клавиша не выключает, а даёт обвести заново.
static LIVE_GUESS: AtomicBool = AtomicBool::new(false);
/// Последний текст: окно перевода открывается дольше, чем читается первая строка.
static LIVE_LAST: Mutex<Option<LiveText>> = Mutex::new(None);
/// С какой стороны от места стоит перевод: under · over · left · right · in.
static LIVE_SIDE: Mutex<&str> = Mutex::new("under");

/// Новый текст на месте, за которым следит живой перевод.
#[derive(Clone, serde::Serialize)]
struct LiveText {
    n: u32,
    text: String,
    lang: String,
    /// Высота строки в логических пикселях: перевод показываем таким же по размеру.
    size: f64,
}

/// Следить за местом на экране (в пикселях основного монитора): сменился текст — показать его перевод рядом.
fn live_start(app: &AppHandle, r: [f64; 4]) {
    let job = LIVE_JOB.fetch_add(1, Ordering::Relaxed) + 1;
    hear::LAST.store(false, Ordering::Relaxed);
    LIVE_ON.store(true, Ordering::Relaxed);
    LIVE_PAUSED.store(false, Ordering::Relaxed);
    LIVE_GUESS.store(false, Ordering::Relaxed);
    *LIVE_LAST.lock().unwrap() = None;
    let app = app.clone();
    std::thread::spawn(move || live_run(app, job, r));
}

/// Слова для перевода со снимка: переносы собраны в фразы, опечатки распознавания исправлены.
fn live_text(lines: &[saar_sys::live::Line]) -> String {
    saar_sys::live::tidy(&saar_sys::live::join(lines))
}

fn live_run(app: AppHandle, job: u32, r: [f64; 4]) {
    saar_sys::init_thread();
    let ours = || LIVE_JOB.load(Ordering::Relaxed) == job;
    let r = r.map(|v| v.round() as i32);
    // Окно выделения только что спряталось: под серединой места теперь окно программы. За ним и следим: сдвинули его —
    // место едет следом; закрыли другим окном, свернули — перевод ждёт, а не читает чужое.
    std::thread::sleep(Duration::from_millis(160));
    let mut owner = saar_sys::window_at(r[0] + r[2] / 2, r[1] + r[3] / 2);
    let mut at = saar_sys::window_box(owner).unwrap_or_default();
    // Место — от угла окна: в следующий раз в этой же программе хватит клавиши или Enter.
    let mut place = saar_sys::live::Place { app: saar_sys::window_app(owner).unwrap_or_default(), win: [at[2], at[3]], at: [r[0] - at[0], r[1] - at[1], r[2], r[3]] };
    live_remember(&app, &place);
    let Some(window) = app.get_webview_window("live").or_else(|| overlay(&app, "live", "live.html")) else { return live_stop(app) };
    let _ = window.set_ignore_cursor_events(true);
    let scale = window.primary_monitor().ok().flatten().map_or(1.0, |m| m.scale_factor());
    let started = std::time::Instant::now();
    let (mut reader, mut watch) = (saar_sys::Reader::new(), saar_sys::live::Watch::default());
    let (mut last, mut placed, mut spot) = (Vec::new(), None, None);
    let mut waiting: Option<&str> = None;
    // Какого размера стало окно и когда; что сейчас на экране и где (от угла окна), когда пропало.
    let mut resized: Option<([i32; 2], std::time::Instant)> = None;
    let mut said: Option<(String, saar_sys::live::Mark, Option<std::time::Instant>)> = None;
    let (mut n, mut reads, mut black) = (0u32, 0u32, 0u32);
    const BLACK: u32 = 20;      // столько раз подряд — около шести секунд
    // Время суток — чтобы в проверке сличить с часами «фильма», через сколько после реплики виден перевод.
    let clock = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.as_millis() % 86_400_000);
    selftest(format!("live on {r:?} owner={owner:#x} clock={clock}"));
    let mut closed: Option<std::time::Instant> = None;
    let _ = app.emit("live-on", serde_json::json!({ "app": place.app }));
    while ours() {
        if READ_FRESH.swap(false, Ordering::Relaxed) {
            (reader, last) = (saar_sys::Reader::new(), Vec::new());
        }
        if LIVE_PAUSED.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(200));
            continue;
        }
        at = saar_sys::window_box(owner).unwrap_or(at);      // свёрнутое — нигде
        if !place.fits([at[2], at[3]]) {
            // Видео на весь экран, другое разрешение в игре: дождаться, пока окно устоится, и найти место заново.
            let win = [at[2], at[3]];
            if resized.map_or(true, |(size, _)| size != win) {
                resized = Some((win, std::time::Instant::now()));
                waiting = Some("size");
                let _ = window.hide();
            } else if resized.is_some_and(|(_, since)| since.elapsed().as_millis() > 350) {
                let seen = said.take().filter(|(.., gone)| gone.map_or(true, |t| t.elapsed().as_secs() < 3)).map(|(text, mark, _)| (text, mark));
                let (next, how) = live_refit(&app, &reader, at, &place, seen, &ours);
                selftest(format!("live resized {}x{} {how} {:?}", at[2], at[3], next.at));
                (place, resized, placed, last, watch) = (next, None, None, Vec::new(), Default::default());
                LIVE_GUESS.store(how == "guess", Ordering::Relaxed);
                if how != "guess" {
                    live_remember(&app, &place);
                }
                let _ = app.emit("live-moved", how == "guess");
            }
            std::thread::sleep(Duration::from_millis(80));
            continue;
        }
        resized = None;
        let [px, py, w, h] = place.at;
        let (x, y) = (at[0] + px, at[1] + py);
        let under = saar_sys::window_at(x + w / 2, y + h / 2);
        // Раскрытая карточка Saar легла на место: читать пришлось бы её же кнопки. Капсула и строка в игре малы — их просто закрасим.
        let (region, own) = ([x as f64, y as f64, w as f64, h as f64], island_shapes(&app));
        let card = own.iter().any(|s| s[3] > 90.0 * scale && saar_sys::live::overlap(*s, region) > region[2] * region[3] * 0.02);
        if under != owner || card {
            if under == owner || saar_sys::window_alive(owner) {
                closed = None;
            } else if under != 0 && !place.app.is_empty() && saar_sys::window_app(under).as_deref() == Some(place.app.as_str()) {
                // Игра пересоздала окно (сменила разрешение, вышла из полного экрана) — следим за новым.
                selftest(format!("live adopts owner={under:#x}"));
                (owner, closed) = (under, None);
                continue;
            } else if closed.get_or_insert_with(std::time::Instant::now).elapsed().as_secs() >= 45 {
                selftest("live owner closed");
                live_stop(app);
                return;
            }
            // Чего ждём: «over» — место закрыто чужим окном, «gone» — программу закрыли, пусто — это карточка самого Saar.
            let why = if closed.is_some() { "gone" } else if card || saar_sys::window_ours(under) { "" } else { "over" };
            if waiting != Some(why) {
                waiting = Some(why);
                if let Some((.., gone @ None)) = &mut said {
                    *gone = Some(std::time::Instant::now());
                }
                let _ = window.hide();
                let _ = app.emit("live-wait", why);
                selftest(format!("live waits {why}"));
            }
            std::thread::sleep(Duration::from_millis(300));
            continue;
        }
        if placed != Some((x, y)) || waiting.is_some() {
            spot = live_place(&window, region);
            placed = Some((x, y));
            if waiting.take().is_some() {
                let _ = window.show();
                let _ = app.emit("live-wait", "");
                selftest("live again");
            }
        }
        if let Some(mut shot) = saar_sys::region_grab(x, y, w, h) {
            // Своё не читаем: ни капсулу поверх места, ни сам перевод, если место во весь экран и встать ему больше негде.
            for s in own.iter().chain(spot.iter()).filter(|s| saar_sys::live::overlap(**s, region) > 0.0) {
                shot.blank(s[0] as i32 - x - 2, s[1] as i32 - y - 2, s[2] as i32 + 4, s[3] as i32 + 4);
            }
            let print = saar_sys::live::print_of(shot.w, shot.h, &shot.rgba);
            // Чернота, и текста ещё не было: фильм с защитой или игра в полном экране не дают себя снимать — сказать один раз.
            // Чёрная полоса под субтитры — не это: само кино над ней видно.
            if n == 0 && black < BLACK {
                black = if print.iter().all(|v| *v < 12) { black + 1 } else { 0 };
                if black == BLACK && !live_dark(at) {
                    black = 0;
                } else if black == BLACK {
                    let game = app.state::<Shared>().game.lock().unwrap().is_some();
                    selftest(format!("live black game={game}"));
                    let _ = app.emit("live-black", game);
                }
            }
            // Картинка та же и дочитывать нечего — распознаватель отдыхает.
            if watch.busy() || saar_sys::live::moved(&print, &last) {
                last = print;
                reads += 1;
                let saar_sys::pick::Seen { lines, lang, clear } = reader.read(&shot);
                let text = live_text(&lines);
                match watch.read(started.elapsed().as_millis() as u64, &text, clear) {
                    Some(saar_sys::live::Say::Text(text)) => {
                        n += 1;
                        let mut tall: Vec<f32> = lines.iter().map(|l| l.size()).collect();
                        tall.sort_by(f32::total_cmp);
                        let size = tall.get(tall.len() / 2).map_or(20.0, |h| *h as f64) / scale;
                        said = saar_sys::live::Mark::of(&lines).map(|m| (text.clone(), m.shifted(px as f32, py as f32), None));
                        if clear > 0.8 && LIVE_GUESS.swap(false, Ordering::Relaxed) {
                            live_remember(&app, &place);      // угадали: текст здесь
                        }
                        selftest(format!("live text n={n} lang={lang} clear={clear:.2} ways={:?} size={size:.0} ms={} reads={reads}: {}", reader.ways(), started.elapsed().as_millis(), text.replace('\n', " / ")));
                        let said = LiveText { n, text, lang, size };
                        *LIVE_LAST.lock().unwrap() = Some(said.clone());
                        let _ = app.emit("live-text", said);
                    }
                    Some(saar_sys::live::Say::Clear) => {
                        selftest(format!("live clear ms={}", started.elapsed().as_millis()));
                        if let Some((.., gone)) = &mut said {
                            *gone = Some(std::time::Instant::now());
                        }
                        *LIVE_LAST.lock().unwrap() = None;
                        let _ = app.emit("live-clear", ());
                    }
                    None => {}
                }
            }
        }
        std::thread::sleep(Duration::from_millis(if watch.busy() { 140 } else { 300 }));
    }
    selftest(format!("live off reads={reads} said={n} secs={}", started.elapsed().as_secs()));
}

/// Середина окна — сплошная чернота.
fn live_dark([x, y, w, h]: [i32; 4]) -> bool {
    saar_sys::region_grab(x + w / 4, y + h / 4, w / 2, h / 2).and_then(|shot| shot.flat()).is_some_and(|c| c.iter().all(|v| *v < 12))
}

/// Окно стало другого размера — где следить теперь. Прежняя реплика ещё на экране — там, где она («found»); в окне такого
/// размера уже следили — там же («known»); иначе — в тех же долях окна («guess»).
fn live_refit(app: &AppHandle, reader: &saar_sys::Reader, at: [i32; 4], place: &saar_sys::live::Place, said: Option<(String, saar_sys::live::Mark)>, ours: &dyn Fn() -> bool) -> (saar_sys::live::Place, &'static str) {
    let win = [at[2], at[3]];
    let known = saar_sys::live::recall(&live_places(app), &place.app, win).and_then(|(place, same)| same.then_some(place));
    // Знакомое место может не подойти: в том же полном экране другой сайт. Поищем реплику, но недолго.
    let (started, patience) = (std::time::Instant::now(), if known.is_some() { 900 } else { 3500 });
    if let (Some((text, was)), Some((sw, sh))) = (said, screen_size(app)) {
        let (x0, y0, x1, y1) = (at[0].max(0), at[1].max(0), (at[0] + at[2]).min(sw), (at[1] + at[3]).min(sh));
        while ours() && x1 > x0 && y1 > y0 && started.elapsed().as_millis() < patience {
            if let Some(mut shot) = saar_sys::region_grab(x0, y0, x1 - x0, y1 - y0) {
                for s in island_shapes(app) {
                    shot.blank(s[0] as i32 - x0, s[1] as i32 - y0, s[2] as i32, s[3] as i32);
                }
                if let Some(now) = reader.find(&shot, &text).map(|m| m.shifted((x0 - at[0]) as f32, (y0 - at[1]) as f32)) {
                    return match known.filter(|k| k.holds(&now)) {
                        Some(known) => (known, "known"),
                        None => (place.carried(&was, &now, win), "found"),
                    };
                }
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    known.map_or_else(|| (place.scaled(win), "guess"), |known| (known, "known"))
}

/// Размер основного монитора в точках.
fn screen_size(app: &AppHandle) -> Option<(i32, i32)> {
    let size = *app.get_webview_window("main")?.primary_monitor().ok()??.size();
    Some((size.width as i32, size.height as i32))
}

/// Где следили в прошлые разы: live.json в папке данных Saar, только на этом ПК.
fn live_places(app: &AppHandle) -> Vec<saar_sys::live::Place> {
    let path = app.path().app_data_dir().ok().map(|d| d.join("live.json"));
    path.and_then(|p| std::fs::read(p).ok()).and_then(|text| serde_json::from_slice(&text).ok()).unwrap_or_default()
}

fn live_remember(app: &AppHandle, place: &saar_sys::live::Place) {
    let Ok(dir) = app.path().app_data_dir() else { return };
    let mut places = live_places(app);
    if place.app.is_empty() || place.win[0] <= 0 {
        return;
    }
    saar_sys::live::remember(&mut places, place.clone());
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join("live.json"), serde_json::to_vec(&places).unwrap_or_default());
}

/// Прежнее место в окне, где работали перед Saar, в точках экрана. Второе — окно того же размера, что тогда.
fn live_known(app: &AppHandle) -> Option<([i32; 4], bool)> {
    let hwnd = SNIP_PREV.load(Ordering::Relaxed);
    let [x, y, w, h] = saar_sys::window_box(hwnd).filter(|_| hwnd != 0)?;
    let (place, same) = saar_sys::live::recall(&live_places(app), &saar_sys::window_app(hwnd)?, [w, h])?;
    let (sw, sh) = screen_size(app)?;
    let r = [x + place.at[0], y + place.at[1], place.at[2], place.at[3]];
    // Окно за краем или на другом мониторе: выделяют только на основном.
    (r[0] > -5 && r[1] > -5 && r[0] + r[2] < sw + 5 && r[1] + r[3] < sh + 5).then_some((r, same))
}

/// Поставить окно перевода рядом с местом (куда — решает live::spot). Ответ — где оно стоит.
fn live_place(window: &WebviewWindow, r: [f64; 4]) -> Option<[f64; 4]> {
    let monitor = window.primary_monitor().ok().flatten()?;
    let (side, at) = saar_sys::live::spot((monitor.size().width as f64, monitor.size().height as f64), r, monitor.scale_factor());
    pin_place(window, at);
    *LIVE_SIDE.lock().unwrap() = side;
    let _ = window.emit_to("live", "live-side", side);
    selftest(format!("live place {side} {:.0},{:.0} {:.0}x{:.0}", at[0], at[1], at[2], at[3]));
    Some(at)
}

/// Следить за местом, которое только что перевели (кнопка «Следить» у перевода).
#[tauri::command(async)]
fn live_here(app: AppHandle, x: f64, y: f64, w: f64, h: f64) {
    snip_hide(&app);
    snip_back();
    live_start(&app, [x, y, w, h]);
}

/// Ctrl+Alt+Shift+T, не уходя из игры: идёт — выключить, не идёт — следить там же, где в прошлый раз. Места в таком окне ещё
/// нет, переводчик не скачан или после смены окна текст не нашёлся — сначала выделить. В прошлый раз слушали — снова слушать.
fn live_key(app: &AppHandle) {
    if hear::LAST.load(Ordering::Relaxed) && (LIVE_ON.load(Ordering::Relaxed) || hear::ready(app)) {
        let (on, paused) = (LIVE_ON.load(Ordering::Relaxed), LIVE_PAUSED.load(Ordering::Relaxed));
        selftest(format!("live key ear on={on} paused={paused}"));
        return if !on { hear::hear_start(app.clone()) } else if paused { live_pause(app.clone(), false) } else { live_stop(app.clone()) };
    }
    snip_front(app);
    let app = app.clone();
    std::thread::spawn(move || {
        saar_sys::init_thread();
        let (on, paused, guess) = (LIVE_ON.load(Ordering::Relaxed), LIVE_PAUSED.load(Ordering::Relaxed), LIVE_GUESS.load(Ordering::Relaxed));
        let known = live_known(&app).filter(|(_, same)| !on && *same && words_dir(&app).is_ok_and(|dir| EN_RU.ready(&dir)));
        selftest(format!("live key on={on} paused={paused} guess={guess} known={known:?}"));
        match known {
            _ if on && (paused || !guess) => {
                SNIP_PREV.store(0, Ordering::Relaxed);
                if paused { live_pause(app, false) } else { live_stop(app) }
            }
            Some((r, _)) => live_here(app, r[0] as f64, r[1] as f64, r[2] as f64, r[3] as f64),
            None => snip_start(app, "live".into()),
        }
    });
}

/// Прежнее место в этой программе — выделение предложит его пунктиром.
#[tauri::command(async)]
fn live_again(app: AppHandle) -> Option<[i32; 4]> {
    live_known(&app).map(|(r, _)| r)
}

/// Что показать, пока страница перевода открывалась: первый текст уже мог прийти. key — работает ли клавиша «выключить».
#[tauri::command]
fn live_info(app: AppHandle) -> serde_json::Value {
    use tauri_plugin_global_shortcut::GlobalShortcutExt;
    let key = app.try_state::<tauri_plugin_global_shortcut::GlobalShortcut<tauri::Wry>>().is_some() && app.global_shortcut().is_registered(HOTKEY_LIVE);
    serde_json::json!({ "last": *LIVE_LAST.lock().unwrap(), "side": *LIVE_SIDE.lock().unwrap(), "key": key })
}

/// Страница перевода готова показать первый текст.
#[tauri::command(async)]
fn live_show(app: AppHandle) {
    if let Some(window) = app.get_webview_window("live") {
        let _ = window.show();
        #[cfg(windows)]
        if let Ok(hwnd) = window.hwnd() {
            saar_sys::raise(hwnd.0 as isize);
        }
    }
}

#[tauri::command]
fn live_pause(app: AppHandle, on: bool) {
    LIVE_PAUSED.store(on, Ordering::Relaxed);
    let _ = app.emit("live-paused", on);
}

/// Убрать живой перевод вместе с его окном: память нужна, только пока он идёт.
#[tauri::command(async)]
fn live_stop(app: AppHandle) {
    LIVE_JOB.fetch_add(1, Ordering::Relaxed);
    LIVE_ON.store(false, Ordering::Relaxed);
    if let Some(window) = app.get_webview_window("live") {
        let _ = window.destroy();
    }
    let _ = app.emit("live-off", ());
}

/* ---------- переводчик на самом ПК ---------- */

/// Модели Mozilla (те же, что у Firefox): скачиваются один раз и только по нажатию, дальше перевод идёт без интернета.
/// Сам движок работает в странице островка (src/tr/worker.js) — файлы модели он получает отсюда.
use saar_sys::model::{Model, EN_RU, TO_EN};

/// Куда переводят: на русский — субтитры и живой перевод, на английский («en») — ответ по-английски.
struct Words {
    model: &'static Model,
    busy: AtomicBool,
    /// Как идёт скачивание: { state: "get" | "ready" | "error" | "none", pct, error }.
    event: &'static str,
}
static WORDS: [Words; 2] = [Words { model: &EN_RU, busy: AtomicBool::new(false), event: "words" }, Words { model: &TO_EN, busy: AtomicBool::new(false), event: "words-en" }];

fn words_to(to: Option<String>) -> &'static Words {
    &WORDS[usize::from(to.as_deref() == Some("en"))]
}

fn words_dir(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    app.path().app_local_data_dir().map(|d| d.join("words")).map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn words_state(app: AppHandle, to: Option<String>) -> serde_json::Value {
    let w = words_to(to);
    let ready = words_dir(&app).is_ok_and(|dir| w.model.ready(&dir));
    serde_json::json!({ "ready": ready, "busy": w.busy.load(Ordering::Relaxed), "size": w.model.size() })
}

/// Скачать модель. Как идёт — событием (Words::event).
#[tauri::command]
fn words_get(app: AppHandle, to: Option<String>) {
    let w = words_to(to);
    if w.busy.swap(true, Ordering::Relaxed) {
        return;
    }
    std::thread::spawn(move || {
        let mut shown = u64::MAX;
        let got = words_dir(&app).and_then(|dir| {
            let tell = |n: u64| {
                let pct = (n * 100 / w.model.size()).min(100);
                if pct != shown {
                    shown = pct;
                    let _ = app.emit(w.event, serde_json::json!({ "state": "get", "pct": pct }));
                }
                true
            };
            w.model.download(&dir, tell)
        });
        w.busy.store(false, Ordering::Relaxed);
        selftest(format!("{} get {}", w.event, got.as_ref().map_or_else(|e| e.as_str(), |_| "ready")));
        let _ = app.emit(w.event, match got {
            Ok(()) => serde_json::json!({ "state": "ready" }),
            Err(error) => serde_json::json!({ "state": "error", "error": error }),
        });
    });
}

/// Файл модели целиком, как есть (без перевода в текст: это десятки мегабайт).
#[tauri::command(async)]
fn words_piece(app: AppHandle, index: usize, to: Option<String>) -> Result<tauri::ipc::Response, String> {
    words_to(to).model.piece(&words_dir(&app)?, index).map(tauri::ipc::Response::new)
}

/// Переводчик проснулся и сказал первое слово. Почти вся память, что ушла на загрузку, ему больше не нужна: из 420 МБ
/// перевод трогает 70 (замер 23.12). Вернуть её Windows, не дожидаясь дремоты.
#[tauri::command(async)]
fn words_warm() {
    let (own, before) = (saar_sys::own_processes(std::process::id()), saar_sys::own_usage().1);
    let done = saar_sys::let_go(&own);
    selftest(format!("words let go processes={done}/{} memory={before} MB", own.len()));
}

/// Удалить скачанное.
#[tauri::command(async)]
fn words_remove(app: AppHandle, to: Option<String>) {
    let w = words_to(to);
    if let Ok(dir) = words_dir(&app) {
        w.model.remove(&dir);
    }
    let _ = app.emit(w.event, serde_json::json!({ "state": "none" }));
}

/* ---------- чтение английского ---------- */

/// Точнее всего английский читает английское распознавание Windows. В русской Windows его может не быть: тогда читает русское,
/// буквы на место возвращает словарь (sys/src/lexicon.rs), но отдельное слово иногда путается. Добавляет его сама Windows —
/// по кнопке и через окно «Разрешить внести изменения?».
const READ_EN_ARG: &str = "--saar-read-en";
static READ_BUSY: AtomicBool = AtomicBool::new(false);
/// Чтение английского только что появилось: идущему переводу пора взять его.
static READ_FRESH: AtomicBool = AtomicBool::new(false);

fn reads_english() -> bool {
    saar_sys::init_thread();
    saar_sys::read_langs().iter().any(|l| l.starts_with("en"))
}

#[tauri::command(async)]
fn read_state() -> serde_json::Value {
    serde_json::json!({ "en": reads_english(), "busy": READ_BUSY.load(Ordering::Relaxed) })
}

/// Добавить чтение английского. Чем кончилось — событие «read»: { en, busy, error }.
#[tauri::command]
fn read_add(app: AppHandle) {
    if READ_BUSY.swap(true, Ordering::Relaxed) {
        return;
    }
    std::thread::spawn(move || {
        let _ = app.emit("read", serde_json::json!({ "en": false, "busy": true }));
        let result = saar_sys::run_elevated(&exe_path(), READ_EN_ARG, 45 * 60_000);
        READ_BUSY.store(false, Ordering::Relaxed);
        let en = reads_english();
        READ_FRESH.store(en, Ordering::Relaxed);
        selftest(format!("read add {result:?} en={en}"));
        let error = match result {
            _ if en => String::new(),
            Err(1223) => say!("ты нажал «Нет», можно попробовать ещё раз", "you pressed No, you can try again"),
            Ok(259) => say!("Windows всё ещё скачивает, загляни сюда позже", "Windows is still downloading, check back later"),
            Ok(code) => say!("Windows не смогла его добавить (код {code:X})", "Windows could not add it (code {code:X})"),
            Err(code) => say!("окно разрешения не открылось (код {code})", "the permission window did not open (code {code})"),
        };
        let _ = app.emit("read", serde_json::json!({ "en": en, "busy": false, "error": error }));
    });
}

/* ---------- запись экрана ---------- */

/// Окно островка. Оно одно на всю жизнь программы: спросить о нём главный поток достаточно один раз.
fn main_hwnd(app: &AppHandle) -> isize {
    #[cfg(windows)]
    {
        static MAIN: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
        if MAIN.load(Ordering::Relaxed) == 0 {
            MAIN.store(app.get_webview_window("main").and_then(|w| w.hwnd().ok()).map_or(0, |h| h.0 as isize), Ordering::Relaxed);
        }
        MAIN.load(Ordering::Relaxed)
    }
    #[cfg(not(windows))]
    {
        let _ = app;
        0
    }
}

/// Спрятать островок от захвата экрана (идёт запись) или вернуть. У Windows 10 здесь две странности:
/// — окну, сквозь которое проходят клики, она в этом иногда отказывает: на миг делаем его обычным;
/// — окно, которое с этим признаком прятали и показали снова, на записи чёрное: признак снимаем и ставим заново.
fn island_unseen(app: &AppHandle, on: bool) -> bool {
    let Some(window) = app.get_webview_window("main") else { return false };
    let hwnd = main_hwnd(app);
    let _ = window.is_visible(); // дождаться, пока окно сделает то, о чём просили раньше (например, покажется)
    saar_sys::hide_from_capture(hwnd, false);
    if !on || saar_sys::hide_from_capture(hwnd, true) {
        return true;
    }
    let _ = window.set_ignore_cursor_events(false);
    let _ = window.is_visible();
    let ok = saar_sys::hide_from_capture(hwnd, true);
    let _ = window.set_ignore_cursor_events(true);
    ok
}

/// Начать запись всего экрана в «Видео → Saar». Островок на записи не виден.
#[tauri::command(async)]
fn rec_start(app: AppHandle, state: State<Shared>, audio: bool) -> Result<String, String> {
    if state.recorder.lock().unwrap().is_some() {
        return Err(say!("запись уже идёт", "a recording is already running"));
    }
    let dir = app.path().video_dir().map_err(|e| e.to_string())?.join("Saar");
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join(format!("Saar {}.mp4", stamp())).to_string_lossy().to_string();
    let hidden = island_unseen(&app, true); // окну нужен главный поток — не держать при этом замок записи
    let started = {
        let mut slot = state.recorder.lock().unwrap();
        if slot.is_some() {
            return Err(say!("запись уже идёт", "a recording is already running"));
        }
        saar_sys::rec_start(&path, 30, audio).map(|rec| *slot = Some(rec))
    };
    if let Err(error) = started {
        island_unseen(&app, false);
        return Err(error);
    }
    selftest(format!("rec start audio={audio} hidden={hidden} path={path}"));
    let _ = app.emit("rec", serde_json::json!({ "on": true, "audio": audio }));
    Ok(path)
}

/// Остановить запись и сохранить файл.
#[tauri::command(async)]
fn rec_stop(app: AppHandle, state: State<Shared>) -> serde_json::Value {
    let Some(rec) = state.recorder.lock().unwrap().take() else { return serde_json::json!({ "ok": false, "error": say!("записи нет", "nothing is being recorded") }) };
    let out = match rec.stop() {
        Ok(i) => {
            let size = std::fs::metadata(&i.path).map(|m| m.len()).unwrap_or(0);
            serde_json::json!({ "ok": true, "path": i.path, "secs": i.secs, "frames": i.frames, "w": i.width, "h": i.height, "audio": i.audio, "note": i.note, "size": size })
        }
        Err(e) => serde_json::json!({ "ok": false, "error": e }),
    };
    island_unseen(&app, false);
    selftest(format!("rec stop {out}"));
    let _ = app.emit("rec", serde_json::json!({ "on": false, "result": out.clone() }));
    out
}

/// Перед выходом: идущую запись экрана сохранить (иначе файл останется битым), «День в цифрах» — тоже, «Не беспокоить» вернуть, как было.
fn wind_up(app: &AppHandle) {
    if let Some(rec) = app.state::<Shared>().recorder.lock().unwrap().take() {
        let _ = rec.stop();
    }
    gist::leave();
    days_save(app);
    if QUIET_OURS.swap(false, Ordering::Relaxed) {
        // Своим потоком: у главного другой режим COM.
        let _ = std::thread::spawn(|| {
            saar_sys::init_thread();
            let _ = saar_sys::quiet_off();
        })
        .join();
    }
}

fn finish_and_exit(app: &AppHandle) {
    wind_up(app);
    app.exit(0);
}

/* ---------- день в цифрах ---------- */
// Saar сам замечает, сколько он за компьютером, в играх и с музыкой (раз в 5 секунд, в poll_loop).
// Хранится только на этом ПК: days.json в папке данных Saar, пять недель. Выключается на странице «Сегодня».

/// Столько без мыши и клавиатуры — он отошёл: время за компьютером не идёт.
const AWAY_AFTER: Duration = Duration::from_secs(3 * 60);
/// Вернулся после такого перерыва (или ПК спал) — островок здоровается, если сегодня ещё не здоровался.
const HELLO_AFTER: Duration = Duration::from_secs(45 * 60);
/// Перерыв — столько без мыши и клавиатуры (не в игре и не в кино на весь экран) или сон ПК.
const BREAK_AFTER: Duration = Duration::from_secs(5 * 60);
/// Служебные окна Windows — не «программы» (мини-окна Saar с Claude считаются как «Saar»).
const NOT_APPS: [&str; 8] = [
    "lockapp.exe", "searchhost.exe", "searchapp.exe", "shellexperiencehost.exe", "startmenuexperiencehost.exe",
    "textinputhost.exe", "applicationframehost.exe", "msedgewebview2.exe",
];

/// Дата сегодняшнего дня (день начинается в 5:00) и время «чч:мм».
fn day_now() -> (String, String) {
    let [y, m, d, h, mi] = saar_sys::local_time();
    (saar_sys::day::day_of(y as i32, m, d, h), format!("{h:02}:{mi:02}"))
}

/// Память замеров между кругами опроса.
#[derive(Default)]
struct DayClock {
    /// Когда был прошлый замер (по настенным часам): большой разрыв — ПК спал.
    last: Option<SystemTime>,
    /// Когда он в последний раз точно был за компьютером.
    seen: Option<SystemTime>,
    /// Названия программ по exe — чтобы не читать свойства файла каждые 5 секунд.
    names: std::collections::HashMap<String, String>,
    count: u32,
    /// С какого момента он за компьютером без перерыва (для мягкого «пора размяться»).
    streak: Option<SystemTime>,
    /// Первые секунды программы на весь экран: подтвердится, что это игра, — они достанутся ей.
    early: u32,
}

fn days_load(app: &AppHandle) {
    let state = app.state::<Shared>();
    let Ok(dir) = app.path().app_data_dir() else { return };
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("days.json");
    if let Ok(text) = std::fs::read_to_string(&path) {
        *state.days.lock().unwrap() = saar_sys::day::Days::from_json(&text);
    }
    let days = state.days.lock().unwrap();
    selftest(format!("day load days={} off={} path={}", days.days.len(), days.off, path.display()));
    drop(days);
    *state.days_path.lock().unwrap() = Some(path);
}

fn days_save(app: &AppHandle) {
    let state = app.state::<Shared>();
    if !state.days_dirty.swap(false, Ordering::Relaxed) {
        return;
    }
    let Some(path) = state.days_path.lock().unwrap().clone() else { return };
    let text = state.days.lock().unwrap().to_json();
    // Сначала во временный файл, потом подменить: выключение посреди записи не испортит сохранённое.
    let tmp = path.with_extension("json.tmp");
    if std::fs::write(&tmp, text).is_ok() && std::fs::rename(&tmp, &path).is_err() {
        state.days_dirty.store(true, Ordering::Relaxed);
    }
}

/// Один замер раз в 5 секунд: за компьютером ли он, что на переднем плане, идёт ли игра, играет ли музыка.
fn day_sample(app: &AppHandle, clock: &mut DayClock, track: Option<&str>, game: Option<GameNow>, fullscreen: bool) {
    let now = SystemTime::now();
    let gap = clock.last.and_then(|t| now.duration_since(t).ok()).unwrap_or_default();
    clock.last = Some(now);
    let idle = Duration::from_millis(saar_sys::idle_ms() as u64);
    // Игра или видео на весь экран — он здесь, даже если играет с геймпада и не трогает мышь.
    let present = game.is_some() || fullscreen;
    let input_at = if present { now } else { now.checked_sub(idle).unwrap_or(now) };
    if let Some(seen) = clock.seen {
        // Вернулся после долгого перерыва (или ПК спал): интерфейс поздоровается, если сегодня ещё не здоровался.
        if let Ok(away) = input_at.duration_since(seen) {
            if away >= HELLO_AFTER && idle < Duration::from_secs(60) {
                selftest(format!("day hello away_min={}", away.as_secs() / 60));
                let _ = app.emit("hello", serde_json::json!({ "away_min": away.as_secs() / 60 }));
            }
        }
    }
    if clock.seen.map_or(true, |s| input_at > s) {
        clock.seen = Some(input_at);
    }
    // Без перерыва: короткие паузы (до 5 минут) не в счёт, игра и кино на весь экран — тоже за компьютером.
    if gap > BREAK_AFTER || !(present || idle < BREAK_AFTER) {
        clock.streak = None;
    }
    if (present || idle < BREAK_AFTER) && clock.streak.is_none() {
        clock.streak = Some(input_at);
    }

    // После сна в счёт идёт только один обычный промежуток: время сна — не время за компьютером.
    let secs = gap.min(Duration::from_secs(10)).as_secs() as u32;
    let active = present || idle < AWAY_AFTER;
    let film = fullscreen && game.is_none();
    // В счёт игры — только пока перед ним она сама: Discord на втором мониторе — это уже Discord.
    let game = game.filter(|g| saar_sys::foreground_pid() == Some(g.pid));
    let mut early = 0;
    match &game {
        Some(g) if g.sure => early = std::mem::take(&mut clock.early),
        Some(_) => clock.early += secs,
        None => clock.early = 0,
    }
    let mut name = None;
    // Для режимов: программа впереди; у мини-окна Saar и браузера занятие видно по заголовку.
    let (mut path, mut look) = (String::new(), <(String, String)>::default());
    if active && game.is_none() {
        if let Some(front) = saar_sys::foreground_path() {
            let exe = front.rsplit(['\\', '/']).next().unwrap_or("").to_lowercase();
            // Впереди мини-окно Saar (Claude, сайт из дока) — считать по сервису, а не «Saar».
            let mini = if exe == "saar.exe" { mini_current(app).map(|c| c.1).filter(|t| !t.is_empty()) } else { None };
            if let Some(title) = mini {
                (path, look.0) = ("chrome.exe".into(), title.clone());
                name = Some(title);
            } else if !exe.is_empty() && !NOT_APPS.contains(&exe.as_str()) {
                name = Some(clock.names.entry(exe).or_insert_with(|| saar_sys::app_name(&front)).clone());
                (path, look) = (front, saar_sys::foreground_look());
            }
        }
    }
    let playing = game.as_ref().filter(|g| g.sure);
    doing_sample(app, gap, active.then(|| saar_sys::doing::Seen {
        path: playing.map_or(&path, |g| &g.exe),
        name: playing.map_or(name.as_deref().unwrap_or(""), |g| &g.name),
        title: &look.0,
        engine: saar_sys::doing::engine(&look.1),
        game: playing.is_some(),
    }));
    let sample = saar_sys::day::Sample {
        active,
        game: game.as_ref().filter(|g| g.sure).map(|g| g.name.as_str()),
        early,
        app: name.as_deref(),
        track,
    };
    let (date, hhmm) = day_now();
    let state = app.state::<Shared>();
    if state.days.lock().unwrap().add(&date, &hhmm, &sample, secs) {
        state.days_dirty.store(true, Ordering::Relaxed);
    }
    clock.count += 1;
    // Сводка сегодняшнего дня для «Главной» и вечерних итогов — раз в 30 секунд; на диск — раз в минуту.
    if clock.count % 6 == 1 {
        let streak = clock.streak.and_then(|t| now.duration_since(t).ok()).unwrap_or_default();
        day_emit(app, idle, streak, film, clock.count % 24 == 1);
    }
    if clock.count % 12 == 0 {
        days_save(app);
    }
}

/// Режимы: чем человек занят, видно по программе впереди — страница узнаёт об этом, только когда занятие сменилось
/// или о незнакомой программе пора спросить. В проверке минута проходит за три секунды.
fn doing_sample(app: &AppHandle, gap: Duration, seen: Option<saar_sys::doing::Seen>) {
    let state = app.state::<Shared>();
    let mut doing = state.doing.lock().unwrap();
    let speed = if std::env::var("SAAR_MODE_TEST").is_ok() { 20 } else { 1 };
    // ПК спал — это тоже «ушёл».
    let slept = if gap > Duration::from_secs(60) { doing.tick(gap.as_secs() as u32, None) } else { None };
    let said = doing.tick(gap.as_secs().min(10) as u32 * speed, seen).or(slept);
    drop(doing);
    if let Some(said) = said {
        selftest(format!("doing {said:?}"));
        let _ = app.emit("doing", &said);
    }
}

/// Что человек ответил про программы («work», «game», «rest», «no») — и чем он занят сейчас, если уже видно.
#[tauri::command]
fn doing_know(state: State<Shared>, apps: std::collections::HashMap<String, String>) -> Option<saar_sys::doing::Kind> {
    let mut doing = state.doing.lock().unwrap();
    doing.know(apps.into_iter().map(|(exe, kind)| (exe.to_lowercase(), saar_sys::doing::Kind::parse(&kind))).collect());
    doing.now()
}

fn day_emit(app: &AppHandle, idle: Duration, streak: Duration, film: bool, log: bool) {
    let (date, _) = day_now();
    let state = app.state::<Shared>();
    let days = state.days.lock().unwrap();
    let day = days.get(&date);
    let payload = serde_json::json!({
        "date": date,
        "pc": day.map_or(0, |d| d.pc),
        "game": day.map_or(0, |d| d.game),
        "music": day.map_or(0, |d| d.music),
        "first": day.map_or("", |d| d.first.as_str()),
        "last": day.map_or("", |d| d.last.as_str()),
        "idle": idle.as_secs(),
        "off": days.off,
        // Сколько он за компьютером без перерыва и не смотрит ли сейчас видео на весь экран.
        "streak": streak.as_secs(),
        "film": film,
    });
    drop(days);
    if log {
        selftest(format!("day now {payload}"));
    }
    let _ = app.emit("day", payload);
}

/// Последние дни для страницы «Сегодня», утра и вечерних итогов.
#[tauri::command]
fn day_get(state: State<Shared>, n: usize) -> serde_json::Value {
    let days = state.days.lock().unwrap();
    serde_json::json!({ "today": day_now().0, "off": days.off, "days": days.recent(n.clamp(1, saar_sys::day::KEEP_DAYS)) })
}

/// Отметить сделанное за день: таймер, пункт списка, снимок, перевод, запись экрана.
#[tauri::command]
fn day_mark(state: State<Shared>, what: String) {
    if state.days.lock().unwrap().mark(&day_now().0, &what) {
        state.days_dirty.store(true, Ordering::Relaxed);
    }
}

/// Включить или выключить подсчёт (страница «Сегодня»).
#[tauri::command]
fn day_track(app: AppHandle, on: bool) {
    let state = app.state::<Shared>();
    state.days.lock().unwrap().off = !on;
    state.days_dirty.store(true, Ordering::Relaxed);
    days_save(&app);
    selftest(format!("day track on={on}"));
}

/// Стереть всю историю дней.
#[tauri::command]
fn day_clear(app: AppHandle) {
    let state = app.state::<Shared>();
    state.days.lock().unwrap().days.clear();
    state.days_dirty.store(true, Ordering::Relaxed);
    days_save(&app);
    selftest("day clear");
}

/* ---------- обновление в одно нажатие ---------- */

/// Найденный выпуск новее этой версии — его ставит кнопка «Обновить».
static UPDATE: Mutex<Option<saar_sys::update::Release>> = Mutex::new(None);
/// Обновление уже скачивается или ставится — второе нажатие ничего не делает.
static UPDATING: AtomicBool = AtomicBool::new(false);
/// Как часто проверять сам: раз в 6 часов, первый раз — вскоре после запуска.
const UPDATE_EVERY: Duration = Duration::from_secs(6 * 3600);

/// Текущая версия. В проверке на GitHub (SAAR_UPDATE_TEST) Saar притворяется старой версией,
/// чтобы пройти обновление целиком: найти, скачать, сверить, поставить и перезапуститься.
fn current_version() -> &'static str {
    if std::env::var("SAAR_UPDATE_TEST").is_ok() {
        "0.0.0"
    } else {
        env!("CARGO_PKG_VERSION")
    }
}

/// Спросить GitHub про новую версию. Ответ — удалось ли спросить.
fn update_check_now(app: &AppHandle) -> bool {
    if UPDATING.load(Ordering::Relaxed) {
        return true;
    }
    let _ = app.emit("update", serde_json::json!({ "state": "checking" }));
    let payload = match saar_sys::update::latest() {
        Ok(release) => {
            let newer = saar_sys::update::is_newer(&release.version, current_version());
            selftest(format!("update: latest {} newer={newer} size={} sha256={}", release.version, release.size, release.sha256.is_some()));
            let payload = if newer {
                serde_json::json!({ "state": "available", "version": release.version, "notes": release.notes, "size": release.size })
            } else {
                serde_json::json!({ "state": "latest", "version": release.version })
            };
            *UPDATE.lock().unwrap() = newer.then_some(release);
            payload
        }
        Err(error) => {
            selftest(format!("update: check error {error}"));
            serde_json::json!({ "state": "error", "error": error })
        }
    };
    let ok = payload["state"] != "error";
    let _ = app.emit("update", payload);
    ok
}

/// Раздачи: что сейчас бесплатно в Epic и Steam. Спрашивает сами магазины (до минуты), поэтому не в главном потоке.
#[tauri::command(async)]
fn free_games() -> saar_sys::free::Found {
    let mut found = saar_sys::free::free_games(&saar_sys::country());
    if !saar_sys::handles_links("steam") {
        found.list.iter_mut().for_each(|game| game.app.clear());
    }
    let count = |store: &str| found.list.iter().filter(|game| game.store == store).count();
    selftest(format!("free: epic={} steam={} errors={:?} {:?}", count("epic"), count("steam"), found.errors, found.list.iter().map(|g| (&g.title, &g.url, g.to)).collect::<Vec<_>>()));
    found
}

/// Проверить, нет ли новой версии; ответ приходит событием «update».
#[tauri::command]
fn update_check(app: AppHandle) {
    std::thread::spawn(move || update_check_now(&app));
}

/// Скачать найденную версию, сверить с тем, что обещал GitHub, тихо поставить и перезапуститься.
#[tauri::command]
fn update_install(app: AppHandle) -> Result<(), String> {
    if app.state::<Shared>().recorder.lock().unwrap().is_some() {
        return Err("rec".into());
    }
    let Some(release) = UPDATE.lock().unwrap().clone() else { return Err("none".into()) };
    if UPDATING.swap(true, Ordering::Relaxed) {
        return Ok(());
    }
    selftest(format!("update: install {}", release.version));
    std::thread::spawn(move || {
        let fail = |error: String| {
            selftest(format!("update: error {error}"));
            UPDATING.store(false, Ordering::Relaxed);
            let _ = app.emit("update", serde_json::json!({ "state": "error", "error": error, "version": release.version }));
        };
        let total = release.size.max(1);
        let mut shown = u64::MAX;
        let dir = std::env::temp_dir().join("Saar-update");
        let downloaded = saar_sys::update::download(&release, &dir, |got| {
            let pct = (got * 100 / total).min(100);
            if pct != shown {
                shown = pct;
                let _ = app.emit("update", serde_json::json!({ "state": "download", "pct": pct, "version": release.version }));
            }
        });
        let path = match downloaded {
            Ok(path) => path,
            Err(error) => return fail(error),
        };
        selftest(format!("update: downloaded and verified {} sha256={}", path.display(), release.sha256.is_some()));
        let _ = app.emit("update", serde_json::json!({ "state": "install", "version": release.version }));
        // Дать интерфейсу показать «Устанавливаю» и сохранить таймеры и заметки.
        std::thread::sleep(Duration::from_millis(900));
        if app.state::<Shared>().recorder.lock().unwrap().is_some() {
            return fail("rec".into());
        }
        match saar_sys::update::run_installer(&path) {
            Ok(()) => {
                selftest("update: installer started, exiting");
                finish_and_exit(&app);
            }
            Err(error) => fail(error),
        }
    });
    Ok(())
}

/* ---------- связь: Wi-Fi и Bluetooth ---------- */

#[tauri::command(async)]
fn radios() -> saar_sys::Radios {
    saar_sys::init_thread();
    saar_sys::radios()
}

#[tauri::command(async)]
fn set_radio(kind: String, on: bool) -> Option<bool> {
    saar_sys::init_thread();
    let done = saar_sys::set_radio(&kind, on);
    selftest(format!("set_radio {kind} on={on} -> {done:?}"));
    done
}

/* ---------- диски и очистка ---------- */

#[derive(serde::Serialize)]
struct CleanScan {
    disks: Vec<saar_sys::DiskInfo>,
    temp_bytes: u64,
    temp_files: u32,
    /// Корзина: None — Windows не ответила.
    bin: Option<(u64, u64)>,
}

#[tauri::command(async)]
fn clean_scan() -> CleanScan {
    saar_sys::init_thread();
    let (temp_bytes, temp_files) = saar_sys::temp_scan();
    let scan = CleanScan { disks: saar_sys::disks(), temp_bytes, temp_files, bin: saar_sys::recycle_bin() };
    selftest(format!("clean scan disks={} temp={}B/{} bin={:?}", scan.disks.len(), scan.temp_bytes, scan.temp_files, scan.bin));
    scan
}

/// Очистить временные файлы (temp) или корзину (bin). В проверочном запуске ничего не удаляется — только считается.
#[tauri::command(async)]
fn clean(what: String) -> serde_json::Value {
    saar_sys::init_thread();
    let dry = std::env::var("SAAR_SELFTEST").is_ok();
    let out = match what.as_str() {
        "temp" => {
            let (freed, removed, skipped) = saar_sys::temp_clean(dry);
            serde_json::json!({ "freed": freed, "removed": removed, "skipped": skipped, "dry": dry })
        }
        "bin" => {
            let before = saar_sys::recycle_bin().map(|b| b.0).unwrap_or(0);
            let ok = dry || saar_sys::empty_recycle_bin();
            serde_json::json!({ "freed": if ok { before } else { 0 }, "ok": ok, "dry": dry })
        }
        _ => serde_json::json!({}),
    };
    selftest(format!("clean {what} {out}"));
    out
}

/* ---------- полка файлов ---------- */

#[derive(serde::Serialize)]
struct ShelfFile {
    path: String,
    name: String,
    size: u64,
    dir: bool,
    exists: bool,
}

/// Имя, размер и есть ли ещё файл: полка помнит только пути, а файл могли переместить или удалить.
#[tauri::command(async)]
fn shelf_info(paths: Vec<String>) -> Vec<ShelfFile> {
    paths
        .into_iter()
        .take(200)
        .map(|path| {
            let meta = std::fs::metadata(&path).ok();
            let name = std::path::Path::new(&path)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.clone());
            ShelfFile {
                size: meta.as_ref().filter(|m| m.is_file()).map(|m| m.len()).unwrap_or(0),
                dir: meta.as_ref().is_some_and(|m| m.is_dir()),
                exists: meta.is_some(),
                name,
                path,
            }
        })
        .collect()
}

/// Файлы, скопированные в Проводнике (Ctrl+C).
#[tauri::command(async)]
fn shelf_paste() -> Vec<String> {
    let files = saar_sys::clipboard_files();
    selftest(format!("shelf paste {}", files.len()));
    files
}

/// Положить файлы в буфер: Ctrl+V вставит их в папку, чат или письмо.
#[tauri::command(async)]
fn shelf_copy(paths: Vec<String>) -> bool {
    let ok = saar_sys::set_clipboard_files(&paths);
    selftest(format!("shelf copy {} ok={ok}", paths.len()));
    ok
}

#[tauri::command(async)]
fn shelf_reveal(path: String) -> bool {
    let ok = saar_sys::show_in_folder(&path);
    selftest(format!("shelf reveal ok={ok}"));
    ok
}

/// Миниатюра: у фото и видео — превью, у остальных — значок типа файла.
#[tauri::command(async)]
fn shelf_thumb(path: String) -> Option<String> {
    let png = saar_sys::file_thumb(&path, 128);
    if png.is_none() {
        selftest(format!("thumb none {path}"));
    }
    png.map(|png| format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png)))
}

/// Свой приёмник файлов на окне островка: тянешь файлы из Проводника — интерфейс узнаёт о них событием «file-drag».
fn accept_files(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        #[cfg(windows)]
        let hwnd = handle.get_webview_window("main").and_then(|w| w.hwnd().ok()).map(|h| h.0 as isize).unwrap_or(0);
        #[cfg(not(windows))]
        let hwnd = 0isize;
        if hwnd == 0 {
            return;
        }
        let emitter = handle.clone();
        let on: saar_sys::FileDragHandler = std::sync::Arc::new(move |kind: &'static str, paths: Vec<String>| {
            selftest(format!("file-drag {kind} {}", paths.len()));
            let _ = emitter.emit("file-drag", serde_json::json!({ "kind": kind, "paths": paths }));
        });
        selftest(format!("accept_files {:?}", saar_sys::accept_files(hwnd, on)));
    });
}

/// Перетаскивание файлов с полки наружу. Windows ведёт его своим циклом до отпускания кнопки,
/// поэтому запускаем в главном потоке — но уже после ответа на вызов: внутри обработчика WebView2 вложенный цикл нельзя.
#[tauri::command]
fn shelf_drag(app: AppHandle, paths: Vec<String>) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        #[cfg(windows)]
        let hwnd = handle.get_webview_window("main").and_then(|w| w.hwnd().ok()).map(|h| h.0 as isize).unwrap_or(0);
        #[cfg(not(windows))]
        let hwnd = 0isize;
        let effect = saar_sys::drag_files(hwnd, &paths);
        selftest(format!("shelf drag {} result={effect:?}", paths.len()));
        let _ = handle.emit("shelf-dragged", serde_json::json!({ "count": paths.len(), "effect": effect.as_ref().copied().unwrap_or(0), "started": effect.is_ok() }));
    });
}

/// Перечитать заряд устройств сейчас, не дожидаясь минуты.
#[tauri::command]
fn peripherals_refresh(state: State<Shared>) {
    state.logi_refresh.store(true, Ordering::Relaxed);
    BELL.ring();
}

/// Заряд устройств Logitech: раз в минуту, пока заряжается — раз в полминуты, по просьбе интерфейса — сразу, а в игре —
/// раз в пять минут: мышь там занята делом.
fn logi_loop(app: AppHandle) {
    let mut last: Option<saar_sys::PeripheralScan> = None;
    let mut force = true;
    let mut heard = 0;
    loop {
        let scan = saar_sys::peripherals();
        if force || last.as_ref() != Some(&scan) {
            selftest(format!("peripherals receivers={} devices={:?} note={}", scan.receivers, scan.devices, scan.note));
            let _ = app.emit("peripherals", &scan);
        }
        let charging = scan.devices.iter().any(|d| d.charging);
        last = Some(scan);
        force = false;
        let read = Instant::now();
        while !force {
            let gaming = app.state::<Shared>().game.lock().unwrap().is_some();
            let pause = Duration::from_secs(if gaming { 300 } else if charging { 30 } else { 60 });
            let Some(left) = pause.checked_sub(read.elapsed()) else { break };
            BELL.wait(&mut heard, left);
            force = app.state::<Shared>().logi_refresh.swap(false, Ordering::Relaxed);
        }
    }
}

/* ---------- игровой режим и «перед игрой» ---------- */
#[tauri::command]
fn game_mode(state: State<Shared>, on: bool) {
    state.game_mode.store(on, Ordering::Relaxed);
}

/* ---------- игровая строка: место, счётчик кадров (Intel PresentMon), пинг ---------- */
/// Копия Saar с этим ключом (её запускает окно UAC) добавляет пользователя в группу
/// «Пользователи журналов производительности» и сразу выходит.
const PERF_ACCESS_ARG: &str = "--saar-perf-access";
/// Своё имя сеанса ETW, чтобы не мешать другим счётчикам (PresentMon, CapFrameX).
const FPS_SESSION: &str = "SaarFPS";
/// В игре: Ctrl+Shift+← → двигают строку, ↑ ↓ — больше или меньше данных. Только пока идёт игра.
const BAR_KEYS: [&str; 4] = ["ctrl+shift+ArrowLeft", "ctrl+shift+ArrowRight", "ctrl+shift+ArrowUp", "ctrl+shift+ArrowDown"];

/// Игра на весь экран: процесс, имя exe, название и монитор (x, y, ширина, высота в пикселях экрана).
#[derive(Clone, Debug)]
struct GameNow {
    pid: u32,
    exe: String,
    name: String,
    monitor: [i32; 4],
    since: Instant,
    /// На весь экран уже минуту (GAME_SURE) — точно игра, а не просмотрщик или загрузчик: её запоминаем и считаем в «День в цифрах».
    sure: bool,
}

/// Через сколько программа на весь экран считается игрой; в проверочном запуске ждать минуту незачем.
fn game_sure_after() -> Duration {
    Duration::from_secs(if std::env::var("SAAR_SELFTEST").is_ok() { 10 } else { saar_sys::day::GAME_SURE as u64 })
}

/// Игра ли это — по имени файла: страница перепроверяет «последнюю игру», сохранённую прежней версией.
#[tauri::command]
fn is_game(exe: String) -> bool {
    saar_sys::who::who(&exe) == saar_sys::Who::Game
}

/// Игровая строка: видна ли (в игре и островок спрятан), с какой стороны экрана и сколько места ей нужно.
#[tauri::command]
fn game_bar(app: AppHandle, state: State<Shared>, on: bool, side: String, w: f64, h: f64) {
    let side = if matches!(side.as_str(), "left" | "right") { side } else { "center".to_string() };
    let bar = Bar { on, side, size: (w.clamp(60.0, WINDOW.0), h.clamp(20.0, WINDOW.1)) };
    let was = std::mem::replace(&mut *state.bar.lock().unwrap(), bar.clone());
    if was != bar {
        selftest(format!("bar on={on} side={} room={:.0}x{:.0}", bar.side, bar.size.0, bar.size.1));
        place(&app);
    }
}

/// Счётчик кадров включён или выключен на вкладке «Игра».
#[tauri::command]
fn fps_enable(state: State<Shared>, on: bool) {
    state.fps_on.store(on, Ordering::Relaxed);
    BELL.ring();
}

/// PresentMon кладёт рядом с программой установщик: bin\PresentMon.exe.
fn presentmon_path() -> Option<std::path::PathBuf> {
    let path = std::env::current_exe().ok()?.parent()?.join("bin").join("PresentMon.exe");
    path.is_file().then_some(path)
}

/// Есть ли разрешение на счётчик кадров и сам счётчик.
#[tauri::command(async)]
fn perf_access() -> serde_json::Value {
    let access = saar_sys::perf_access();
    let tool = presentmon_path().is_some();
    selftest(format!("perf access={access} tool={tool}"));
    serde_json::json!({ "access": access, "tool": tool })
}

/// «Разрешить»: копия Saar с правами администратора (Windows покажет окно UAC) добавляет пользователя
/// в группу «Пользователи журналов производительности» — так же разрешает FPS Xbox Game Bar.
/// Windows применит это после выхода из учётной записи и входа.
#[tauri::command(async)]
fn perf_grant() -> serde_json::Value {
    let (Some(sid), Ok(exe)) = (saar_sys::user_sid(), std::env::current_exe()) else {
        return serde_json::json!({ "ok": false, "error": say!("не удалось узнать учётную запись", "could not read your Windows account") });
    };
    let result = saar_sys::run_elevated(&exe.to_string_lossy(), &format!("{PERF_ACCESS_ARG} {sid}"), 60_000);
    selftest(format!("perf grant {result:?}"));
    match result {
        Ok(0) => serde_json::json!({ "ok": true, "access": saar_sys::perf_access() }),
        Ok(code) => serde_json::json!({ "ok": false, "error": say!("Windows не дала добавить в группу (код {code})", "Windows did not let Saar join the group (code {code})") }),
        Err(1223) => serde_json::json!({ "ok": false, "cancelled": true }),
        Err(code) => serde_json::json!({ "ok": false, "error": say!("окно разрешения не открылось (код {code})", "the permission window did not open (code {code})") }),
    }
}

/// PresentMon — совсем без консоли (DETACHED_PROCESS). С CREATE_NO_WINDOW окна тоже нет, но всю игру рядом живёт conhost.exe, 6 МБ.
#[cfg(windows)]
fn no_console(cmd: &mut std::process::Command) -> &mut std::process::Command {
    use std::os::windows::process::CommandExt;
    cmd.creation_flags(0x0000_0008)
}
#[cfg(not(windows))]
fn no_console(cmd: &mut std::process::Command) -> &mut std::process::Command {
    cmd
}

/// Что прочитано из идущего PresentMon: кадры и строки до заголовка или из ошибок (для журнала и причины отказа).
#[derive(Default)]
struct FpsFeed {
    frames: Option<saar_sys::fps::FrameLog>,
    notes: Vec<String>,
}

struct FpsRun {
    child: std::process::Child,
    target: String,
    /// Процесс игры — ему кадры и пойдут в «Разбор игры».
    game: u32,
    feed: Arc<Mutex<FpsFeed>>,
    started: Instant,
    /// Только кадры, без слежения до экрана: так PresentMon видит кадры там, где полное слежение
    /// ничего не даёт (виртуальные машины, редкие драйверы). Задержки в этом режиме нет.
    lite: bool,
}

/// Сколько ждать первого кадра с полным слежением, прежде чем перейти на «только кадры».
const FPS_LITE_AFTER: Duration = Duration::from_secs(8);

/// Запустить PresentMon для игры: target — id процесса (или имя exe — только в проверочном запуске).
fn fps_start(tool: &std::path::Path, target: &str, game: u32, lite: bool) -> Result<FpsRun, String> {
    use std::io::BufRead;
    use std::process::Stdio;
    let mut cmd = std::process::Command::new(tool);
    cmd.args(["--output_stdout", "--no_console_stats", "--stop_existing_session", "--session_name", FPS_SESSION, "--terminate_on_proc_exit"]);
    match target.parse::<u32>() {
        Ok(pid) => cmd.args(["--process_id", &pid.to_string()]),
        Err(_) => cmd.args(["--process_name", target]),
    };
    if lite {
        cmd.args(["--no_track_display", "--no_track_gpu", "--no_track_input"]);
    }
    no_console(&mut cmd).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| e.to_string())?;
    let feed = Arc::new(Mutex::new(FpsFeed::default()));
    if let Some(out) = child.stdout.take() {
        let feed = feed.clone();
        std::thread::spawn(move || {
            saar_sys::fps::in_batches(out, |text| {
                let mut feed = feed.lock().unwrap();
                for line in text.lines() {
                    if let Some(frames) = feed.frames.as_mut() {
                        frames.push(line);
                    } else if let Some(frames) = saar_sys::fps::FrameLog::from_header(line) {
                        selftest(format!("fps header: {}", line.chars().take(600).collect::<String>()));
                        feed.frames = Some(frames);
                    } else if feed.notes.len() < 8 && !line.trim().is_empty() {
                        feed.notes.push(line.to_string());
                    }
                }
            });
        });
    }
    if let Some(err) = child.stderr.take() {
        let feed = feed.clone();
        std::thread::spawn(move || {
            for line in std::io::BufReader::new(err).lines().map_while(Result::ok) {
                let mut feed = feed.lock().unwrap();
                if feed.notes.len() < 8 && !line.trim().is_empty() {
                    feed.notes.push(line);
                }
            }
        });
    }
    Ok(FpsRun { child, target: target.to_string(), game, feed, started: Instant::now(), lite })
}

/// Счётчик останавливается (игру закрыли или свернули) — его кадры остаются для «Разбора игры».
fn fps_keep(run: &FpsRun) {
    let frames = run.feed.lock().unwrap().frames.as_mut().map(|f| f.take_tally());
    if let Some(frames) = frames {
        coach::play(run.game, |game| game.frames.add(&frames));
    }
}

/// Остановить PresentMon. Сеанс ETW переживает убитый процесс — закрываем его отдельной командой.
fn fps_stop(tool: &std::path::Path, mut run: FpsRun) {
    fps_keep(&run);
    let _ = run.child.kill();
    let _ = run.child.wait();
    let mut cmd = std::process::Command::new(tool);
    cmd.args(["--terminate_existing_session", "--session_name", FPS_SESSION]);
    if let Ok(mut child) = no_console(&mut cmd)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
    {
        for _ in 0..30 {
            if !matches!(child.try_wait(), Ok(None)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        let _ = child.kill();
    }
}

/// Пока идёт игра и счётчик включён: PresentMon для её процесса, 2 раза в секунду — событие «fps».
fn fps_loop(app: AppHandle) {
    let mut run: Option<FpsRun> = None;
    let mut retry_at = Instant::now();
    let mut last_total = 0u64;
    let mut moved_at = Instant::now();
    let mut logged_at = Instant::now();
    let mut said = String::new();
    let mut heard = 0;
    // Игра (процесс), для которой полное слежение не дало кадров: дальше — «только кадры».
    let mut lite_for: Option<String> = None;
    // Состояние без цифр («нет разрешения», «нет счётчика») — один раз, а не каждые полсекунды.
    let say = |app: &AppHandle, said: &mut String, state: &str, note: &str| {
        if said != state {
            *said = state.to_string();
            selftest(format!("fps state={state} {note}"));
            let _ = app.emit("fps", serde_json::json!({ "state": state, "note": note }));
        }
    };
    loop {
        let state = app.state::<Shared>();
        if run.is_none() && (state.game.lock().unwrap().is_none() || !state.fps_on.load(Ordering::Relaxed)) {
            said.clear();
            lite_for = None;
            BELL.wait(&mut heard, Duration::from_secs(60));
            continue;
        }
        // Счётчик идёт — строке хватает новых цифр дважды в секунду.
        std::thread::sleep(Duration::from_millis(if run.is_some() { 500 } else { 250 }));
        let game = state.game.lock().unwrap().clone();
        // В проверочном запуске на машине сборки «игра» ничего не рисует — можно считать кадры другой программы.
        let want = match (&game, state.fps_on.load(Ordering::Relaxed)) {
            (Some(g), true) => Some(std::env::var("SAAR_FPS_TARGET").ok().filter(|t| !t.is_empty()).unwrap_or_else(|| g.pid.to_string())),
            _ => None,
        };
        let Some(tool) = presentmon_path() else {
            if want.is_some() {
                say(&app, &mut said, "missing", "");
            }
            continue;
        };
        if run.as_ref().is_some_and(|r| want.as_deref() != Some(r.target.as_str())) {
            let r = run.take().unwrap();
            selftest(format!("fps stop target={}", r.target));
            fps_stop(&tool, r);
        }
        if want.is_none() {
            said.clear();
            lite_for = None;
            continue;
        }
        if run.is_none() && Instant::now() >= retry_at {
            let target = want.clone().unwrap_or_default();
            match saar_sys::perf_access() {
                "ok" => match fps_start(&tool, &target, game.as_ref().map_or(0, |g| g.pid), lite_for.as_deref() == Some(target.as_str())) {
                    Ok(r) => {
                        selftest(format!("fps start target={target} lite={}", r.lite));
                        say(&app, &mut said, "wait", "");
                        run = Some(r);
                        last_total = 0;
                        moved_at = Instant::now();
                    }
                    Err(e) => {
                        say(&app, &mut said, "error", &e);
                        retry_at = Instant::now() + Duration::from_secs(30);
                    }
                },
                access => {
                    say(&app, &mut said, if access == "relogin" { "relogin" } else { "denied" }, "");
                    retry_at = Instant::now() + Duration::from_secs(20);
                }
            }
        }
        let Some(r) = run.as_mut() else { continue };
        if let Ok(Some(status)) = r.child.try_wait() {
            let notes = r.feed.lock().unwrap().notes.join(" / ");
            let denied = notes.to_lowercase().contains("access denied");
            selftest(format!("fps exited {status:?}: {notes}"));
            fps_keep(r);
            run = None;
            said.clear();
            say(&app, &mut said, if denied { "denied" } else { "stopped" }, &notes.chars().take(300).collect::<String>());
            retry_at = Instant::now() + Duration::from_secs(15);
            continue;
        }
        if !r.lite && r.started.elapsed() > FPS_LITE_AFTER && r.feed.lock().unwrap().frames.is_none() {
            selftest(format!("fps lite target={}: no frames with display tracking in {} s", r.target, FPS_LITE_AFTER.as_secs()));
            lite_for = Some(r.target.clone());
            let r = run.take().unwrap();
            fps_stop(&tool, r);
            retry_at = Instant::now();
            continue;
        }
        let now = r.feed.lock().unwrap().frames.as_ref().map(|f| f.now());
        let Some(now) = now else { continue };
        if now.total != last_total {
            last_total = now.total;
            moved_at = Instant::now();
        }
        // Две секунды без кадров — игра на паузе, грузится или свернулась: старые цифры не показываем.
        let fresh = moved_at.elapsed() < Duration::from_secs(2) && now.total > 0;
        said = if fresh { "ok".into() } else { "wait".into() };
        if fresh && logged_at.elapsed() > Duration::from_secs(5) {
            logged_at = Instant::now();
            selftest(format!(
                "fps now fps={:.0} low={:.0} frame={:.1} latency={:?} kind={} mode={} total={}",
                now.fps, now.low, now.frame_ms, now.latency_ms, now.latency, now.mode, now.total
            ));
        }
        let mut payload = serde_json::to_value(&now).unwrap_or_default();
        payload["state"] = serde_json::json!(if fresh { "ok" } else { "wait" });
        let _ = app.emit("fps", payload);
    }
}

/// Время соединения TCP — когда эхо-запросы ICMP закрыты (бывает в сетях компаний и на серверах).
fn tcp_ping(addr: &str) -> Option<u32> {
    let addr: std::net::SocketAddr = addr.parse().ok()?;
    let started = Instant::now();
    std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(1500)).ok()?;
    Some(started.elapsed().as_millis() as u32)
}

/// Пинг в игре раз в 2 секунды — до ближайшего узла Cloudflare (1.1.1.1): видно, когда интернет «лагает».
/// Пинг до сервера самой игры показывает игра — у каждой свой сервер и свой способ связи.
fn ping_loop(app: AppHandle) {
    let mut logged = 0;
    let mut heard = 0;
    loop {
        let Some(pid) = app.state::<Shared>().game.lock().unwrap().as_ref().map(|g| g.pid) else {
            BELL.wait(&mut heard, Duration::from_secs(60));
            continue;
        };
        std::thread::sleep(Duration::from_secs(2));
        let (ms, via) = match saar_sys::ping_ms([1, 1, 1, 1], 1000) {
            Some(ms) => (Some(ms), "icmp"),
            None => (tcp_ping("1.1.1.1:443"), "tcp"),
        };
        if logged < 3 {
            logged += 1;
            selftest(format!("ping ms={ms:?} via={via}"));
        }
        coach::play(pid, |game| game.heard(ms));
        let _ = app.emit("ping", serde_json::json!({ "ms": ms, "via": via }));
    }
}

/// Клавиши игровой строки: регистрируются только на время игры (вне игры Ctrl+Shift+стрелки выделяют текст).
fn bar_keys(app: &AppHandle, on: bool) {
    use tauri_plugin_global_shortcut::GlobalShortcutExt;
    if app.try_state::<tauri_plugin_global_shortcut::GlobalShortcut<tauri::Wry>>().is_none() {
        return;
    }
    let keys = app.global_shortcut();
    let mut done = 0;
    for key in BAR_KEYS {
        let ok = if on {
            keys.is_registered(key) || keys.register(key).is_ok()
        } else {
            !keys.is_registered(key) || keys.unregister(key).is_ok()
        };
        done += ok as u8;
    }
    selftest(format!("bar keys {} {done}/{}", if on { "on" } else { "off" }, BAR_KEYS.len()));
}

/// Кто сейчас нагружает компьютер.
#[tauri::command(async)]
fn top_apps() -> Vec<saar_sys::Proc> {
    saar_sys::top_apps(8)
}

/// Закрыть программу по имени файла; в проверочном запуске только записывается в журнал.
#[tauri::command(async)]
fn close_app(name: String) -> u32 {
    selftest(format!("close_app {name}"));
    if std::env::var("SAAR_SELFTEST").is_ok() {
        return 0;
    }
    saar_sys::close_app(&name)
}

/// Схема питания: высокая производительность или сбалансированная.
#[tauri::command(async)]
fn power_plan(high: bool) -> bool {
    selftest(format!("power_plan high={high}"));
    if std::env::var("SAAR_SELFTEST").is_ok() {
        return true;
    }
    saar_sys::power_plan(high)
}

/// Сценарий «Игра»: закрыть выбранные для этой игры программы по-хорошему; в ответ — что было открыто, где лежит
/// и закрылось ли, чтобы после игры вернуть одной кнопкой. В проверочном запуске только находит (кроме проверки сценариев).
#[tauri::command(async)]
fn close_apps(names: Vec<String>) -> Vec<saar_sys::Closed> {
    let dry = std::env::var("SAAR_SELFTEST").is_ok() && std::env::var("SAAR_SCENE_TEST").is_err();
    let list = saar_sys::close_apps(&names, dry);
    selftest(format!("close_apps {names:?} dry={dry} found={:?}", list.iter().map(|c| (&c.name, !c.path.is_empty(), c.closed)).collect::<Vec<_>>()));
    list
}

/// Игра закрылась — вернуть программы, закрытые перед ней (браузер — с теми же вкладками).
#[tauri::command(async)]
fn apps_back(paths: Vec<String>) -> Vec<bool> {
    saar_sys::init_thread();
    let done: Vec<bool> = paths.iter().map(|path| saar_sys::bring_back(path)).collect();
    selftest(format!("apps_back {paths:?} -> {done:?}"));
    done
}

/// Фокус начался — включить в Windows «Не беспокоить». ours — его уже включал Saar (до перезапуска).
/// Ответ: true — тишина наша, потом её выключить; false — «Не беспокоить» включён и без нас, не трогать.
#[tauri::command(async)]
fn quiet_on(ours: bool) -> Result<bool, String> {
    saar_sys::init_thread();
    let done = saar_sys::quiet_on();
    selftest(format!("quiet on ours={ours} -> {done:?}"));
    let mine = done? || ours;
    QUIET_OURS.store(mine, Ordering::Relaxed);
    Ok(mine)
}

/// Фокус кончился — вернуть обычные уведомления (зовётся, только если тишину включал Saar).
#[tauri::command(async)]
fn quiet_off() -> Result<(), String> {
    saar_sys::init_thread();
    let done = saar_sys::quiet_off();
    selftest(format!("quiet off -> {done:?}"));
    if done.is_ok() {
        QUIET_OURS.store(false, Ordering::Relaxed);
    }
    done
}
/// «Не беспокоить» сейчас включено нами: выходя, Saar его выключит.
static QUIET_OURS: AtomicBool = AtomicBool::new(false);

/// Идёт ли ещё игра: по номеру процесса, а если Windows не ответила — по имени файла.
/// Alt+Tab — не конец игры (процесс жив); закрыл игру — конец, сценарий возвращает всё как было.
#[tauri::command(async)]
fn game_alive(pid: u32, exe: String) -> bool {
    match saar_sys::pid_alive(pid) {
        Some(alive) => alive,
        None => exe.is_empty() || saar_sys::exe_running(&exe),
    }
}

/// Какая схема питания включена сейчас — после игры вернётся именно она.
#[tauri::command(async)]
fn power_get() -> Option<String> {
    let guid = saar_sys::power_scheme();
    selftest(format!("power_get {guid:?}"));
    guid
}

/// Включить схему питания: вернуть ту, что была до игры, или исправить из «Проверки ПК». В проверочном запуске только
/// записывается в журнал — кроме части про советы: там схема меняется по-настоящему.
#[tauri::command(async)]
fn power_set(guid: String) -> bool {
    selftest(format!("power_set {guid}"));
    if std::env::var("SAAR_SELFTEST").is_ok() && std::env::var("SAAR_COACH_TEST").as_deref() != Ok("real") {
        return true;
    }
    saar_sys::power_set(&guid)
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

/// Быстрая строка: карточка открывается на «Главной», курсор сразу в строке — можно печатать.
fn quick_open(app: &AppHandle) {
    unbar(app);
    if let Some(window) = app.get_webview_window("main") {
        let own = window.hwnd().map(|h| h.0 as isize).unwrap_or(0);
        let prev = saar_sys::foreground_window();
        if prev != 0 && prev != own {
            QUICK_PREV.store(prev, Ordering::Relaxed);
        }
        let _ = window.set_focusable(true);
        let _ = window.set_focus();
    }
    selftest("quick open".to_string());
    let _ = app.emit("quick", ());
}

/// Взять свои клавиши: спрятать островок, Claude, строка. Ответ — все ли взяты: клавишу держит другая программа или прежний
/// Saar, который ещё закрывается после смены языка, — тогда она вот-вот освободится, и стоит попробовать ещё раз.
fn own_keys(app: &AppHandle) -> bool {
    use tauri_plugin_global_shortcut::GlobalShortcutExt;
    let keys = app.global_shortcut();
    let mut all = true;
    for (key, name) in [(HOTKEY, "hide"), (HOTKEY_CLAUDE, "claude"), (HOTKEY_QUICK, "quick")] {
        if keys.is_registered(key) {
            continue;
        }
        let ok = keys.register(key);
        if key == HOTKEY_QUICK {
            QUICK_HOTKEY.store(ok.is_ok(), Ordering::Relaxed);
        }
        selftest(format!("hotkey {name} {}", if ok.is_ok() { "ok".to_string() } else { format!("busy {:?}", ok.as_ref().err()) }));
        all &= ok.is_ok();
    }
    all
}

/// Занята ли клавиша быстрой строки другой программой (для «Настроек»).
#[tauri::command]
fn quick_hotkey() -> bool {
    QUICK_HOTKEY.load(Ordering::Relaxed)
}

/// Включить или выключить клавиши перевода: Ctrl+Alt+T (с экрана) и Ctrl+Alt+Shift+T (живой). Ответ — какие из них
/// работают сейчас: false — выключена или занята другой программой.
#[tauri::command]
fn tr_hotkeys(app: AppHandle, on: bool) -> [bool; 2] {
    use tauri_plugin_global_shortcut::GlobalShortcutExt;
    if app.try_state::<tauri_plugin_global_shortcut::GlobalShortcut<tauri::Wry>>().is_none() {
        return [false; 2];
    }
    let keys = app.global_shortcut();
    [(HOTKEY_TR, "tr"), (HOTKEY_LIVE, "live")].map(|(key, name)| {
        let now = keys.is_registered(key);
        if on && !now {
            let ok = keys.register(key);
            selftest(format!("hotkey {name} {}", if ok.is_ok() { "ok".to_string() } else { format!("busy {:?}", ok.err()) }));
        } else if !on && now {
            let _ = keys.unregister(key);
            selftest(format!("hotkey {name} off"));
        }
        keys.is_registered(key)
    })
}

/// Программы из «Пуска» для быстрой строки: название и id (запуск — shell:AppsFolder\<id>).
#[tauri::command]
async fn start_apps() -> Vec<serde_json::Value> {
    let apps = saar_sys::start_apps();
    let some: Vec<&str> = apps.iter().take(12).map(|(name, _)| name.as_str()).collect();
    selftest(format!("start apps {}: {}", apps.len(), some.join(", ")));
    apps.into_iter().map(|(name, id)| serde_json::json!({ "name": name, "id": id })).collect()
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
    finish_and_exit(&app);
}

/// Включить или выключить поток уровня звука (нужен только пока островок танцует под музыку).
#[tauri::command]
fn dance(state: State<Shared>, on: bool) {
    state.dancing.store(on, Ordering::Relaxed);
    BELL.ring();
}

/// Карточку раскрыли или свернули: пока на неё смотрят, нагрузка меряется раз в 2 секунды, иначе — раз в 10.
#[tauri::command]
fn stats_watch(state: State<Shared>, on: bool) {
    state.watching.store(on, Ordering::Relaxed);
}

/// Положить текст обратно в буфер обмена (из истории). Не на главном потоке: занятый буфер ждём до секунды.
#[tauri::command(async)]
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
    if !on {
        let prev = QUICK_PREV.swap(0, Ordering::Relaxed);
        if prev != 0 {
            saar_sys::activate_window(prev);
        }
    }
}

/// Быстрая строка закрылась не Enter/Esc (ушёл в другое окно, запустил программу) — фокус не трогаем.
#[tauri::command]
fn quick_forget() {
    QUICK_PREV.store(0, Ordering::Relaxed);
}

/// Размер окна островка в логических пикселях — как в tauri.conf.json и в app.js (WIN_W, WIN_H).
const WINDOW: (f64, f64) = (760.0, 740.0);

/// Держать окно по центру верхнего края главного экрана
/// (после смены разрешения, масштаба или монитора оно возвращается на место).
/// В игре, пока видна только игровая строка, окно стоит в углу монитора с игрой — там, где строка не мешает, — и размером
/// с саму строку: пустое прозрачное окно поверх игры Windows всё равно накладывала бы на каждый её кадр.
fn place(app: &AppHandle) {
    let hwnd = main_hwnd(app);
    let state = app.state::<Shared>();
    let bar = state.bar.lock().unwrap().clone();
    let game = state.game.lock().unwrap().as_ref().map(|g| g.monitor);
    let (Some(now), Some(scale)) = (saar_sys::window_box(hwnd), saar_sys::window_scale(hwnd)) else { return };
    let size = |(w, h): (f64, f64)| ((w * scale).round() as i32, (h * scale).round() as i32);
    let want = match (bar.on, game) {
        (true, Some([mx, my, mw, _])) => {
            let (w, h) = size(bar.size);
            let x = match bar.side.as_str() {
                "left" => mx,
                "right" => mx + mw - w,
                _ => mx + (mw - w) / 2,
            };
            [x, my, w, h]
        }
        _ => {
            let Some([mx, my, mw, _]) = saar_sys::main_monitor() else { return };
            let (w, h) = size(WINDOW);
            [mx + (mw - w) / 2, my, w, h]
        }
    };
    if now != want {
        saar_sys::place_window(hwnd, want[0], want[1], want[2], want[3]);
    }
}

/// Островок возвращается из строки: окно — сразу прежнее, чтобы капсула и карточка появились уже на своём месте.
fn unbar(app: &AppHandle) {
    let was = std::mem::take(&mut app.state::<Shared>().bar.lock().unwrap().on);
    if was {
        place(app);
    }
}

/// Пропускать клики сквозь окно везде, кроме самого островка. Курсор далеко — смотрим реже: пока он доедет, успеем.
/// Заодно, раз уж проснулись, — язык ввода и Caps Lock.
fn hit_loop(app: AppHandle) {
    let mut ignoring: Option<bool> = None;
    let mut keys = Keys::default();
    let mut keys_at = Every::default();
    let mut wait = 25;
    loop {
        std::thread::sleep(Duration::from_millis(wait));
        wait = 200;
        let gaming = app.state::<Shared>().game.lock().unwrap().is_some();
        if !gaming && keys_at.due(Duration::from_millis(200)) {
            keys.look(&app);
        }
        let hwnd = main_hwnd(&app);
        let (Some((cx, cy)), Some(at), Some(scale)) = (saar_sys::cursor(), saar_sys::window_box(hwnd), saar_sys::window_scale(hwnd)) else { continue };
        let [x, y, w, h] = *app.state::<Shared>().rect.lock().unwrap();
        let (left, top, w, h) = (at[0] as f64 + x * scale, at[1] as f64 + y * scale, w * scale, h * scale);
        // Сколько пикселей от курсора до островка по каждой оси; ноль — он внутри.
        let (dx, dy) = ((left - cx as f64).max(cx as f64 - (left + w - 1.0)).max(0.0), (top - cy as f64).max(cy as f64 - (top + h - 1.0)).max(0.0));
        let inside = w > 0.0 && h > 0.0 && dx == 0.0 && dy == 0.0;
        // Быстрый рывок мыши — около 5 пикселей за миллисекунду.
        if w > 0.0 && h > 0.0 {
            wait = (dx.max(dy) / 5.0).clamp(25.0, 150.0) as u64;
        }
        if ignoring != Some(!inside) {
            let Some(window) = app.get_webview_window("main") else { continue };
            if window.set_ignore_cursor_events(!inside).is_ok() {
                ignoring = Some(!inside);
                // Ставшее сквозным окно не узнаёт, что мышь ушла (:hover залипает), — сказать интерфейсу самим.
                let _ = app.emit_to("main", "hit", inside);
                selftest(format!("hit: inside={inside} cursor=({cx},{cy}) rect=({left:.0},{top:.0},{w:.0},{h:.0})"));
            }
        }
    }
}

/// Пока островок танцует, 25 раз в секунду сообщать, насколько громко сейчас играет звук.
fn level_loop(app: AppHandle) {
    saar_sys::init_thread();
    let mut meter: Option<saar_sys::Meter> = None;
    let mut heard = 0;
    let mut opened = std::time::Instant::now();
    selftest(format!("probe meter={:?}", saar_sys::Meter::open().and_then(|m| m.peak())));
    loop {
        if !app.state::<Shared>().dancing.load(Ordering::Relaxed) {
            meter = None;
            BELL.wait(&mut heard, Duration::from_secs(60));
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

/* ---------- индикаторы в капсуле: язык ввода, Caps Lock, яркость ---------- */

/// Язык ввода и Caps Lock (спрашивает hit_loop, пять раз в секунду — это пара дешёвых вызовов Windows; в игре молчит).
/// Сменился язык в том же окне или нажат Caps Lock — капсула коротко покажет это.
/// Смена окна с другой раскладкой — не событие: язык поменял не он, а Windows вместе с окном.
#[derive(Default)]
struct Keys {
    last: Option<(u16, bool)>,
    front: isize,
    names: std::collections::HashMap<u16, (String, String)>,
}

impl Keys {
    fn look(&mut self, app: &AppHandle) {
        let front = saar_sys::foreground_window();
        let same = front == std::mem::replace(&mut self.front, front);
        if front == 0 {
            return;
        }
        let (lang, caps) = saar_sys::keyboard();
        if lang == 0 || self.last == Some((lang, caps)) {
            return;
        }
        let show = match self.last {
            None => "",
            Some((_, was_caps)) if was_caps != caps => "caps",
            Some(_) if same => "lang",
            Some(_) => "",
        };
        self.last = Some((lang, caps));
        let (short, name) = self.names.entry(lang).or_insert_with(|| saar_sys::lang_name(lang)).clone();
        selftest(format!("kbd lang={lang:04X} {short} caps={caps} show={show}"));
        let _ = app.emit("kbd", serde_json::json!({ "short": short, "name": name, "caps": caps, "show": show }));
    }
}

/// Мониторы с яркостью по кабелю (DDC/CI). Медленно — отдельно от остального.
#[tauri::command(async)]
fn screens_get() -> Vec<saar_sys::Screen> {
    let _one = SCREEN_LOCK.lock().unwrap();
    let list = saar_sys::screens();
    selftest(format!("screens {:?}", list));
    list
}

/// Яркость монитора. Ползунок шлёт часто — монитору уходит только последнее значение,
/// у каждого монитора своё: два монитора подряд не затирают друг друга (вечер убавляет оба).
#[tauri::command]
fn screen_set(index: u32, percent: u32) {
    {
        let mut want = SCREEN_WANT.lock().unwrap();
        want.retain(|w| w.0 != index);
        want.push((index, percent.min(100)));
    }
    std::thread::spawn(|| {
        let _one = SCREEN_LOCK.lock().unwrap();
        let todo = std::mem::take(&mut *SCREEN_WANT.lock().unwrap());
        for (index, percent) in todo {
            let ok = saar_sys::set_screen(index, percent);
            selftest(format!("screen_set {index} {percent} ok={ok}"));
        }
    });
}
static SCREEN_LOCK: Mutex<()> = Mutex::new(());
static SCREEN_WANT: Mutex<Vec<(u32, u32)>> = Mutex::new(Vec::new());

/* ---------- загрузки из браузера ---------- */

/// Идущая загрузка: временный файл браузера в «Загрузках».
struct Download {
    id: u32,
    /// Имя будущего файла; у Chrome до выбора имени — «Unconfirmed 123».
    name: String,
    unconfirmed: bool,
    size: u64,
    /// Скорость, байт в секунду (сглаженная).
    speed: f64,
    at: Instant,
    since: Instant,
}

/// Загрузки браузеров (Chrome, Edge, Firefox, Opera) в папку «Загрузки»: размер и скорость, пока идёт,
/// и «Загружено» с кнопками, когда готово. Сколько всего осталось, браузер в файле не пишет — поэтому без процентов.
fn dl_loop(app: AppHandle) {
    let Ok(dir) = app.path().download_dir() else {
        selftest("dl: no downloads folder");
        return;
    };
    selftest(format!("dl dir={}", dir.display()));
    let mut active: std::collections::HashMap<String, Download> = std::collections::HashMap::new();
    let mut next_id = 1u32;
    let mut shown = false;
    // Обычные файлы при прошлом взгляде: быстрая загрузка (меньше секунды) проскакивает мимо временного файла,
    // её видно как новый файл с «меткой интернета».
    let mut known: Option<std::collections::HashSet<String>> = None;
    // Новый файл пока без метки: Edge ставит её чуть позже, чем файл получает настоящее имя (21.12 на машине
    // проверки метку не застали дважды) — смотреть ещё 6 с. Имя файла → когда появился.
    let mut unmarked: std::collections::HashMap<String, Instant> = std::collections::HashMap::new();
    let mut watch = saar_sys::FolderWatch::names(&dir);
    selftest(format!("dl watch={}", watch.is_some()));
    loop {
        if active.is_empty() && unmarked.is_empty() && known.is_some() {
            // Тихо — ждать, пока Windows скажет, что в папке появился или пропал файл.
            match &watch {
                Some(w) => {
                    if !w.wait(60_000) {
                        continue;
                    }
                    std::thread::sleep(Duration::from_millis(200));
                }
                None => {
                    std::thread::sleep(Duration::from_millis(1500));
                    watch = saar_sys::FolderWatch::names(&dir);
                }
            }
        } else if known.is_some() {
            std::thread::sleep(Duration::from_millis(1000));
        }
        let now = Instant::now();
        // Временные файлы сейчас: имя файла → (имя будущего файла, имя ещё не выбрано, размер).
        let mut temps: Vec<(String, String, bool, u64)> = Vec::new();
        let mut files: std::collections::HashSet<String> = std::collections::HashSet::new();
        let mut appeared: Vec<(String, u64, bool)> = Vec::new();
        if let Ok(read) = std::fs::read_dir(&dir) {
            for entry in read.flatten() {
                let file = entry.file_name().to_string_lossy().to_string();
                if let Some((name, unconfirmed)) = saar_sys::download_target(&file) {
                    // Размер — у самого файла: в списке папки Windows держит прежний, пока браузер не закроет файл,
                    // и вместо «120 МБ · 9 МБ/с» всю загрузку стояло «0 Б · 0 КБ/с».
                    let size = std::fs::metadata(entry.path()).map(|m| m.len()).unwrap_or(0);
                    temps.push((file, name, unconfirmed, size));
                    continue;
                }
                let Ok(meta) = entry.metadata() else { continue };
                if !meta.is_file() {
                    continue;
                }
                if known.as_ref().is_some_and(|k| !k.contains(&file)) {
                    let recent = meta.created().ok().and_then(|t| t.elapsed().ok()).map_or(false, |e| e < Duration::from_secs(60));
                    appeared.push((file.clone(), meta.len(), recent));
                }
                files.insert(file);
            }
        }
        let mut gone: Vec<String> = active.keys().filter(|f| !temps.iter().any(|t| &t.0 == *f)).cloned().collect();
        for (file, name, unconfirmed, size) in &temps {
            if let Some(d) = active.get_mut(file) {
                let secs = now.duration_since(d.at).as_secs_f64().max(0.2);
                let rate = size.saturating_sub(d.size) as f64 / secs;
                d.speed = if d.speed == 0.0 { rate } else { d.speed * 0.6 + rate * 0.4 };
                d.size = *size;
                d.at = now;
                continue;
            }
            // Chrome дал файлу настоящее имя («Unconfirmed 123» → «фото.jpg») — это та же загрузка.
            let renamed = gone.iter().position(|g| active.get(g).is_some_and(|d| d.unconfirmed));
            let mut d = match renamed {
                Some(i) => active.remove(&gone.remove(i)).unwrap(),
                None => {
                    next_id += 1;
                    selftest(format!("dl start name={name} size={size}"));
                    Download { id: next_id, name: String::new(), unconfirmed: true, size: *size, speed: 0.0, at: now, since: now }
                }
            };
            d.name = name.clone();
            d.unconfirmed = *unconfirmed;
            d.size = *size;
            d.at = now;
            active.insert(file.clone(), d);
        }
        // Временный файл исчез: есть готовый файл — загрузка закончилась, нет — её отменили.
        let mut finished: Vec<String> = Vec::new();
        for file in gone {
            let Some(d) = active.remove(&file) else { continue };
            let target = if d.unconfirmed { newest_file(&dir) } else { Some(dir.join(&d.name)) };
            let fresh = target.as_ref().and_then(|p| std::fs::metadata(p).ok()).filter(|m| {
                m.is_file() && m.len() > 0 && m.modified().ok().and_then(|t| t.elapsed().ok()).map_or(true, |e| e < Duration::from_secs(120))
            });
            match (target, fresh) {
                (Some(path), Some(meta)) => {
                    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    selftest(format!("dl done name={name} size={} secs={:.1}", meta.len(), now.duration_since(d.since).as_secs_f64()));
                    let _ = app.emit("download-done", serde_json::json!({ "id": d.id, "name": name, "path": path.to_string_lossy(), "size": meta.len() }));
                    finished.push(name);
                }
                _ => {
                    selftest(format!("dl gone name={}", d.name));
                    let _ = app.emit("download-gone", d.id);
                }
            }
        }
        // Новый готовый файл без временного: загрузка уложилась между двумя взглядами. Браузеры ставят на скачанное
        // «метку интернета» (Zone.Identifier) — по ней скачанное не путается с файлами, сохранёнными на этом ПК.
        // Сразу много новых файлов — это распаковка или копирование, не загрузка.
        if appeared.len() <= 3 {
            for (file, size, recent) in appeared {
                if finished.contains(&file) || active.values().any(|d| d.name == file) || file.to_ascii_lowercase().ends_with(".tmp") {
                    continue;      // <guid>.tmp — черновик загрузки Edge, готовый файл появится под своим именем
                }
                let path = dir.join(&file);
                let marked = from_internet(&path);
                if !(recent && size > 0 && marked) {
                    selftest(format!("dl new name={file} size={size} recent={recent} internet={marked}"));
                    if recent && size > 0 {
                        unmarked.insert(file, now);
                    }
                    continue;
                }
                next_id += 1;
                selftest(format!("dl done name={file} size={size} quick"));
                let _ = app.emit("download-done", serde_json::json!({ "id": next_id, "name": file, "path": path.to_string_lossy(), "size": size }));
            }
        }
        // Метка появилась позже самого файла — это всё-таки загрузка.
        let mut late: Vec<(String, u64)> = Vec::new();
        unmarked.retain(|file, since| {
            let path = dir.join(file.as_str());
            let Ok(meta) = std::fs::metadata(&path) else { return false };
            if *since != now && from_internet(&path) {
                late.push((file.clone(), meta.len()));
                return false;
            }
            now.duration_since(*since) < Duration::from_secs(6)
        });
        for (file, size) in late {
            next_id += 1;
            let path = dir.join(&file);
            selftest(format!("dl done name={file} size={size} quick late"));
            let _ = app.emit("download-done", serde_json::json!({ "id": next_id, "name": file, "path": path.to_string_lossy(), "size": size }));
        }
        known = Some(files);
        // Идущие — интерфейсу; совсем короткие (меньше секунды) не мигают в капсуле.
        let list: Vec<serde_json::Value> = active
            .iter()
            .filter(|(_, d)| now.duration_since(d.since) >= Duration::from_millis(900))
            .map(|(file, d)| {
                let name = if d.unconfirmed { "" } else { d.name.as_str() };
                selftest(format!("dl going name={name} size={} speed={}", d.size, d.speed.round()));
                serde_json::json!({ "id": d.id, "name": name, "path": dir.join(file).to_string_lossy(), "size": d.size, "speed": d.speed.round() as u64 })
            })
            .collect();
        if !list.is_empty() || shown {
            let _ = app.emit("downloads", &list);
        }
        shown = !list.is_empty();
    }
}

/// Скачан из интернета: браузеры пишут рядом с файлом поток Zone.Identifier («метка интернета»).
fn from_internet(path: &std::path::Path) -> bool {
    let mut mark = path.as_os_str().to_owned();
    mark.push(":Zone.Identifier");
    std::fs::metadata(std::path::PathBuf::from(mark)).is_ok()
}

/// Самый свежий обычный файл в папке (за последние 2 минуты) — куда Chrome переложил загрузку без имени.
fn newest_file(dir: &std::path::Path) -> Option<std::path::PathBuf> {
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter_map(|e| {
            let meta = e.metadata().ok()?;
            let file = e.file_name().to_string_lossy().to_string();
            if !meta.is_file() || saar_sys::download_target(&file).is_some() {
                return None;
            }
            Some((meta.modified().ok()?, e.path()))
        })
        .filter(|(t, _)| t.elapsed().map_or(false, |e| e < Duration::from_secs(120)))
        .max_by_key(|(t, _)| *t)
        .map(|(_, p)| p)
}

/* ---------- сообщения других программ ---------- */

/// Сообщения из мессенджеров, почты и браузера — то, что Windows показала уведомлением.
/// Saar читает список «Центра уведомлений», когда Windows записывает новое уведомление (и раз в 5 с на всякий случай);
/// текст держит только в памяти и никуда не отправляет.
fn toast_loop(app: AppHandle) {
    saar_sys::init_thread();
    let test = std::env::var("SAAR_SELFTEST").is_ok();
    // В проверке слышно всё, а с SAAR_CALLS_TEST — как в жизни: только то, что включено.
    let hears_all = test && std::env::var("SAAR_CALLS_TEST").is_err();
    let access = saar_sys::toast_access();
    selftest(format!("toasts access={access}"));
    *app.state::<Shared>().toast_access.lock().unwrap() = access.clone();
    if test && access == "unspecified" {
        toast_ask(&app);
    }
    let watch = saar_sys::ToastWatch::new();
    selftest(format!("toasts watch={}", watch.is_some()));
    let mut shelf = saar_sys::ToastShelf::default();
    let mut first = true;
    let mut logos: std::collections::HashMap<String, Option<String>> = std::collections::HashMap::new();
    let mut last_err = String::new();
    let mut checked = Instant::now();
    let mut read_at = Instant::now();
    let mut heard = 0;
    // Claude позвал, а программу его ещё не открыли.
    let mut waiting = false;
    loop {
        let state = app.state::<Shared>();
        let all = hears_all || state.toasts_on.load(Ordering::Relaxed);
        let claude = state.claude_on.load(Ordering::Relaxed);
        if !(all || claude) {
            first = true;
            waiting = false;
            shelf.forget();
            BELL.wait(&mut heard, Duration::from_secs(60));
            continue;
        }
        if waiting && saar_sys::claude_in_front() {
            waiting = false;
            selftest("claude seen");
            let _ = app.emit("claude-seen", ());
        }
        match &watch {
            Some(w) => {
                if w.wait(if waiting { 1500 } else { 5000 }) {
                    // Windows пишет базу в несколько приёмов: дать ему закончить.
                    std::thread::sleep(Duration::from_millis(250));
                    for _ in 0..4 {
                        if !w.wait(0) {
                            break;
                        }
                    }
                }
            }
            None => std::thread::sleep(Duration::from_millis(1500)),
        }
        // Не чаще раза в 0,7 с, даже если Windows пишет базу без остановки.
        let since = read_at.elapsed();
        if since < Duration::from_millis(700) {
            std::thread::sleep(Duration::from_millis(700) - since);
        }
        read_at = Instant::now();
        // Доступ включили или выключили в параметрах Windows — заметить без перезапуска.
        let access = state.toast_access.lock().unwrap().clone();
        if access != "allowed" && checked.elapsed() >= Duration::from_secs(5) {
            checked = Instant::now();
            let now = saar_sys::toast_access();
            if now != access {
                selftest(format!("toasts access={now} (changed)"));
                *state.toast_access.lock().unwrap() = now.clone();
                let _ = app.emit("toasts-access", &now);
            }
        }
        let list = match saar_sys::toasts() {
            Ok(list) => list,
            Err(e) => {
                if e != last_err {
                    selftest(format!("toasts error {e}"));
                    last_err = e;
                }
                continue;
            }
        };
        if !last_err.is_empty() {
            last_err.clear();
            let now = saar_sys::toast_access();
            *state.toast_access.lock().unwrap() = now.clone();
            let _ = app.emit("toasts-access", &now);
        }
        if first {
            selftest(format!("toasts first count={}", list.len()));
        }
        let now = SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0);
        for t in &list {
            if !shelf.is_new(t, now) || first || now - t.at > 5 * 60_000 {
                continue;     // уже видели или старое — не новость
            }
            // Включён только Claude — остальных уведомлений Saar не касается.
            let from = t.from_claude();
            if !(all || from) {
                continue;
            }
            if claude && from {
                if saar_sys::claude_in_front() {
                    selftest("claude is in front");      // он и так смотрит на Claude
                    continue;
                }
                waiting = true;
            }
            let logo = logos
                .entry(t.aumid.clone())
                .or_insert_with(|| saar_sys::toast_logo(t.id).map(|png| format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png))))
                .clone();
            selftest(format!("toast new app={} title={:?} body_len={} logo={}", t.app, t.title, t.body.chars().count(), logo.is_some()));
            let _ = app.emit("toast", serde_json::json!({ "id": t.id, "app": t.app, "aumid": t.aumid, "title": t.title, "body": t.body, "at": t.at, "logo": logo, "claude": from }));
        }
        // Убрал уведомление в «Центре уведомлений» — убрать и в островке.
        let gone = shelf.removed(&list);
        if !gone.is_empty() {
            selftest(format!("toast gone={}", gone.len()));
            let _ = app.emit("toast-gone", &gone);
        }
        first = false;
    }
}

/// Спросить у Windows доступ к уведомлениям (окно согласия показывает сам Windows).
fn toast_ask(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let h = handle.clone();
        saar_sys::toast_request(Box::new(move |result| {
            selftest(format!("toasts request={result}"));
            *h.state::<Shared>().toast_access.lock().unwrap() = result.clone();
            let _ = h.emit("toasts-access", &result);
        }));
    });
}

/// Что показывать из уведомлений Windows: все сообщения (on), только зов Claude (claude) или ничего. Ответ — доступ по мнению Windows.
#[tauri::command]
fn toasts_enable(app: AppHandle, state: State<Shared>, on: bool, claude: bool) -> String {
    state.toasts_on.store(on, Ordering::Relaxed);
    state.claude_on.store(claude, Ordering::Relaxed);
    BELL.ring();
    let access = saar_sys::toast_access();
    *state.toast_access.lock().unwrap() = access.clone();
    selftest(format!("toasts enable on={on} claude={claude} access={access}"));
    if (on || claude) && access == "unspecified" {
        toast_ask(&app);
    }
    access
}

/// Открыть программу, приславшую сообщение.
#[tauri::command]
fn toast_open(aumid: String) {
    selftest(format!("toast open {aumid}"));
    std::thread::spawn(move || {
        saar_sys::init_thread();
        saar_sys::focus_app(&aumid);
    });
}

/// Следить за музыкой, звуком, питанием, буфером обмена и полноэкранным режимом. Круг — полсекунды, в игре — секунда;
/// всё, что меняется редко или сейчас никому не нужно, спрашивается не на каждом круге.
fn poll_loop(app: AppHandle) {
    saar_sys::init_thread();
    let test = std::env::var("SAAR_SELFTEST").is_ok();
    let mut last_audio = None;
    let mut last_power = None;
    let mut last_media: Option<Option<saar_sys::Media>> = None;
    let mut last_track = (String::new(), String::new());
    let mut last_fg = String::new();
    let (mut last_clip, mut clip_busy) = (saar_sys::clipboard_seq(), 0);
    let mut last_mic: Option<(Vec<String>, Option<bool>)> = None;
    selftest(format!("probe mic={:?} muted={:?} clip_seq={}", saar_sys::mics_in_use(), saar_sys::mic_muted(), last_clip));
    let mut was_full = None;
    let [mut stats_at, mut mic_at, mut sound_at, mut power_at, mut media_at, mut day_at, mut rest_at, mut thrift_at, mut over_at]: [Every; 9] = Default::default();
    let (mut speaker, mut mic, mut player) = (saar_sys::Speaker::default(), saar_sys::Speaker::mic(), saar_sys::Player::default());
    let mut watched = false;
    let mut samples = 0;
    let mut stats_last = Instant::now();
    let mut thrifty = false;
    let mut doze = rest::Doze::default();
    // «День в цифрах»: что играет сейчас и память замеров.
    let mut now_track: Option<String> = None;
    let mut day_clock = DayClock::default();
    let mut monitor = saar_sys::Monitor::new();
    selftest(format!("probe apps={:?}", saar_sys::running_apps().iter().map(|a| (&a.name, saar_sys::app_icon(&a.path).map(|i| i.len()))).collect::<Vec<_>>()));
    selftest(format!("probe audio={:?}", saar_sys::audio()));
    selftest(format!("probe outputs={:?}", saar_sys::audio_outputs()));
    selftest(format!("probe screens={:?}", saar_sys::screens()));
    selftest(format!("probe radios={:?}", saar_sys::radios()));
    selftest(format!("probe power={:?}", saar_sys::power()));
    selftest(format!("probe media={:?}", saar_sys::media()));
    selftest(format!("probe fullscreen={} cursor={:?}", saar_sys::fullscreen(None).is_some(), saar_sys::cursor()));
    let secs = Duration::from_secs;
    loop {
        let state = app.state::<Shared>();
        let playing = state.game.lock().unwrap().as_ref().map(|g| g.pid);
        let gaming = playing.is_some();
        std::thread::sleep(Duration::from_millis(if gaming { 1000 } else { 500 }));
        if state.resend.swap(false, Ordering::Relaxed) {
            last_audio = None;
            last_power = None;
            last_media = None;
            last_track = (String::new(), String::new());
            last_mic = None;
            stats_at = Every::default();
        }

        // Нагрузка: на неё смотрят (карточка раскрыта или строка в игре) — раз в 2 с, иначе — раз в 10, только ради
        // сообщений о перегреве и памяти.
        let watching = gaming || state.watching.load(Ordering::Relaxed);
        if stats_at.due(secs(if watching || samples < 2 { 2 } else { 10 })) || (watching && !watched) {
            let stats = monitor.sample();
            samples += 1;
            if samples == 2 {
                selftest(format!("probe stats={stats:?}"));
            }
            let _ = app.emit("stats", &stats);
            if let Some(pid) = playing {
                coach::play(pid, |game| game.tick(&stats, stats_last.elapsed().as_secs_f64()));
            }
            stats_last = Instant::now();
        }
        watched = watching;

        // Буфер обмена: новый текст — в историю островка (хранится только в памяти программы).
        // Занят другой программой — прочитаем на следующем круге (до двадцати раз подряд), а не пропустим.
        let seq = saar_sys::clipboard_seq();
        if seq != last_clip && clip_busy < 20 && !saar_sys::clipboard_ready() {
            clip_busy += 1;
            selftest(format!("clip busy {clip_busy}"));
        } else if seq != last_clip {
            (last_clip, clip_busy) = (seq, 0);
            if saar_sys::clipboard_private() {
                // Пароль или инкогнито: Windows просит такое не запоминать — не читаем вовсе.
                selftest("clip private: skipped".to_string());
            } else if let Some(text) = saar_sys::clipboard_text() {
                let text: String = text.chars().take(4000).collect();
                // Буфер сменился, пока читали, — новое разберём на следующем круге.
                if !text.trim().is_empty() && saar_sys::clipboard_seq() == seq {
                    let own = clip_is_own(seq);
                    selftest(format!("clip len={} own={own}", text.chars().count()));
                    let _ = app.emit("clip", serde_json::json!({ "text": text, "own": own }));
                }
            } else if let Some(shot) = saar_sys::clipboard_image() {
                if saar_sys::clipboard_seq() == seq {
                    clip_image(&app, shot, clip_is_own(seq));
                }
            }
        }

        if mic_at.due(secs(if gaming { 4 } else { 2 })) {
            let mic = (saar_sys::mics_in_use(), mic.read(true).map(|m| m.muted));
            if last_mic.as_ref() != Some(&mic) {
                let _ = app.emit("mic", serde_json::json!({ "apps": mic.0, "muted": mic.1, "initial": last_mic.is_none() }));
                last_mic = Some(mic);
            }
        }

        // Туда ли идёт звук, сверяем раз в секунду, саму громкость — на каждом круге; в игре её показывать негде.
        if !gaming {
            let audio = speaker.read(sound_at.due(secs(1)));
            if audio != last_audio {
                // Первое значение — тихо, дальше — как событие.
                let _ = app.emit("audio", serde_json::json!({ "value": audio, "initial": last_audio.is_none() }));
                last_audio = audio;
            }
        }

        if power_at.due(secs(2)) {
            let power = saar_sys::power();
            if power != last_power {
                let _ = app.emit("power", serde_json::json!({ "value": power, "initial": last_power.is_none() }));
                last_power = power;
            }
        }

        let full = saar_sys::fullscreen(was_full);
        let fullscreen = full.is_some();
        if test {
            let now = saar_sys::foreground_debug();
            if now != last_fg {
                selftest(format!("foreground={now}"));
                last_fg = now;
            }
        }
        if full != was_full {
            was_full = full;
            selftest(format!("fullscreen={fullscreen}"));
            full_screen(&app, full);
        }
        let sure = state.game.lock().unwrap().as_mut().filter(|g| !g.sure && g.since.elapsed() >= game_sure_after()).map(|g| {
            g.sure = true;
            (g.pid, g.exe.clone())
        });
        if let Some((pid, exe)) = sure {
            state.game_sure.store(pid, Ordering::Relaxed);
            selftest(format!("game sure exe={exe}"));
            let _ = app.emit("game-sure", exe);
        }
        if !state.covered.load(Ordering::Relaxed) {
            place(&app);
        }

        // Играет — раз в секунду (место в песне), на паузе и в игре — реже; одно и то же второй раз не шлём.
        let paused = last_media.as_ref().is_some_and(|m| m.as_ref().is_some_and(|m| !m.playing));
        if media_at.due(secs(if gaming || paused { 2 } else { 1 })) {
            let media = player.now();
            if last_media.as_ref() != Some(&media) {
                let playing = |m: &Option<saar_sys::Media>| m.as_ref().is_some_and(|m| m.playing);
                if last_media.as_ref().map_or(playing(&media), |last| playing(last) != playing(&media)) {
                    selftest(match &media {
                        Some(m) => format!("media playing={} pos={} dur={}", m.playing, m.position_ms, m.duration_ms),
                        None => "media none".to_string(),
                    });
                }
                let _ = app.emit("media", &media);
                let track = media.as_ref().map(|m| (m.title.clone(), m.artist.clone())).unwrap_or_default();
                if track != last_track {
                    last_track = track;
                    if let Some(m) = &media {
                        let art = saar_sys::media_art();
                        selftest(format!("media track={:?} app={:?} art_bytes={:?}", last_track, m.app, art.as_ref().map(|a| a.len())));
                        let art = art.map(|bytes| {
                            let mime = if bytes.starts_with(&[0x89, b'P', b'N', b'G']) { "image/png" } else { "image/jpeg" };
                            format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes))
                        });
                        let _ = app.emit("media-art", art);
                    }
                }
                now_track = media.as_ref().filter(|m| m.playing).map(|m| {
                    if m.artist.trim().is_empty() { m.title.clone() } else { format!("{} — {}", m.artist.trim(), m.title.trim()) }
                });
                last_media = Some(media);
            }
        }

        if day_at.due(secs(5)) {
            let game = state.game.lock().unwrap().clone();
            day_sample(&app, &mut day_clock, now_track.as_deref(), game, fullscreen);
        }

        let busy = state.watching.load(Ordering::Relaxed) || LIVE_ON.load(Ordering::Relaxed) || mini_current(&app).is_some() || state.recorder.try_lock().map_or(true, |rec| rec.is_some());
        if rest_at.due(secs(15)) {
            rest::tick(&app, gaming, busy);
            seek::forget();
        }
        doze.tick(busy, gaming);

        if over_at.due(secs(2)) {
            coach::play_over(&app);
        }

        // Играют — процессор игре: Saar и его страницы работают в экономном режиме, пока им самим нечего делать на экране.
        let want = gaming && state.bar.lock().unwrap().on && !LIVE_ON.load(Ordering::Relaxed) && state.recorder.lock().unwrap().is_none() && mini_current(&app).is_none();
        if want != thrifty || (want && thrift_at.due(secs(30))) {
            let own = saar_sys::own_processes(std::process::id());
            let done = saar_sys::thrift(&own, want);
            if want != thrifty {
                selftest(format!("thrift on={want} processes={done}/{}", own.len()));
                if let Some(window) = app.get_webview_window("main") {
                    rest::lean(&window, want);
                }
            }
            thrifty = want;
        }
    }
}

/// На весь экран что-то открылось, сменилось другим или закрылось. Игра — островок сменяется строкой; фильм, созвон,
/// презентация — прячется совсем, и страница об этом знает: рисовать ей пока не для кого.
fn full_screen(app: &AppHandle, now: Option<saar_sys::Full>) {
    let Some(window) = app.get_webview_window("main") else { return };
    let state = app.state::<Shared>();
    let path = now.and_then(|full| saar_sys::process_path(full.pid)).unwrap_or_default();
    let exe = path.rsplit(['\\', '/']).next().unwrap_or("").to_lowercase();
    // Режим презентации — без программы (pid 0) и точно не игра.
    let game = now.filter(|full| full.pid != 0 && state.game_mode.load(Ordering::Relaxed) && saar_sys::who::who(&exe) == saar_sys::Who::Game);
    if now.is_some() {
        selftest(format!("fullscreen exe={exe} game={}", game.is_some()));
    }
    let was = state.game.lock().unwrap().clone();
    // Фильм на втором мониторе островку не мешает: он на главном.
    let covered = game.is_none() && now.is_some_and(|full| full.pid == 0 || saar_sys::main_monitor().map_or(true, |main| main == full.monitor));
    let was_covered = state.covered.swap(covered, Ordering::Relaxed);
    let next = game.map(|full| {
        // Та же игра сменила разрешение или монитор — она продолжается.
        let same = was.as_ref().filter(|g| g.pid == full.pid);
        GameNow {
            pid: full.pid,
            exe: exe.clone(),
            name: if path.is_empty() { say!("Игра", "Game") } else { saar_sys::app_name(&path) },
            monitor: full.monitor,
            since: same.map_or_else(Instant::now, |g| g.since),
            sure: same.is_some_and(|g| g.sure) || state.game_sure.load(Ordering::Relaxed) == full.pid,
        }
    });
    // Сначала записать, потом звонить: кто проснётся раньше, увидит прежнее и проспит ещё минуту без FPS и пинга.
    *state.game.lock().unwrap() = next;
    if was.is_some() != game.is_some() {
        BELL.ring();
        bar_keys(app, game.is_some());
    }
    if let Some(full) = game {
        selftest(format!("game monitor={:?}", full.monitor));
        coach::play_open(full.pid, &exe, path, full.monitor);
        if was_covered {
            let _ = window.show();
            let _ = app.emit_to("main", "unseen", false);
        }
        let _ = window.set_always_on_top(true);
        let _ = app.emit("game", serde_json::json!({ "on": true, "exe": exe, "pid": full.pid }));
        return;
    }
    if covered {
        if was.is_some() {
            let _ = app.emit("game", serde_json::json!({ "on": false }));
        }
        let _ = window.hide();
        let _ = app.emit_to("main", "unseen", true);
        return;
    }
    unbar(app);
    let _ = window.show();
    let _ = window.set_always_on_top(true);
    if state.recorder.lock().unwrap().is_some() {
        selftest(format!("rec island unseen={}", island_unseen(app, true)));
    }
    let _ = app.emit_to("main", "unseen", false);
    let _ = app.emit("game", serde_json::json!({ "on": false }));
}

/// Позвать поверх фильма на весь экран (начало раунда в CS2) и снова спрятаться. Без фильма ничего не меняет.
#[tauri::command(async)]
fn peek(app: AppHandle, on: bool) {
    let Some(window) = app.get_webview_window("main").filter(|_| app.state::<Shared>().covered.load(Ordering::Relaxed)) else { return };
    if on {
        place(&app);
        let _ = window.show();
        if let Ok(hwnd) = window.hwnd() {
            saar_sys::raise(hwnd.0 as isize);
        }
    } else {
        let _ = window.hide();
    }
    selftest(format!("peek on={on}"));
    let _ = app.emit_to("main", "unseen", !on);
}

fn tray(app: &tauri::App) -> tauri::Result<()> {
    let toggle = MenuItem::with_id(app, "toggle", either("Спрятать / показать  (Ctrl+Shift+Пробел)", "Hide / show  (Ctrl+Shift+Space)"), true, None::<&str>)?;
    let claude = MenuItem::with_id(app, "claude", either("Claude: открыть / закрыть  (Ctrl+Alt+Пробел)", "Claude: open / close  (Ctrl+Alt+Space)"), true, None::<&str>)?;
    let auto_on = app.autolaunch().is_enabled().unwrap_or(false);
    let auto = CheckMenuItem::with_id(app, "auto", either("Запускать вместе с Windows", "Start with Windows"), true, auto_on, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", either("Выйти из Saar", "Quit Saar"), true, None::<&str>)?;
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
            "quit" => finish_and_exit(app),
            _ => {}
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

/* ---------- телефон ---------- */

/// Скрытый запуск через окно UAC: только разрешить телефону подключаться и выйти.
const PHONE_WALL_ARG: &str = "--saar-phone-wall";

/// Что лежит для телефона: файл с «Полки» или текст.
#[derive(serde::Deserialize)]
#[serde(rename_all = "lowercase")]
enum PhoneItem {
    File(String),
    Text(String),
}

fn phone_items(items: Vec<PhoneItem>) -> Vec<saar_sys::phone::Give> {
    items
        .into_iter()
        .map(|item| match item {
            PhoneItem::File(path) => saar_sys::phone::Give::File(path),
            PhoneItem::Text(text) => saar_sys::phone::Give::Text(text),
        })
        .collect()
}

fn exe_path() -> String {
    std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Открыть страницу для телефона и дать ссылку для QR-кода. Повторный вызов — та же страница; сменился адрес
/// ПК (другой Wi-Fi) — новая. state: on · net (нет домашней сети) · wall (нужно разрешение) · blocked · error.
#[tauri::command(async)]
fn phone_open(app: AppHandle, hat: bool, items: Vec<PhoneItem>) -> serde_json::Value {
    let Some(ip) = saar_sys::phone::lan_pick(&saar_sys::adapters()) else {
        app.state::<Shared>().phone.lock().unwrap().take();
        return serde_json::json!({ "state": "net" });
    };
    match saar_sys::phone_wall(&exe_path()) {
        "ok" => {}
        wall => return serde_json::json!({ "state": if wall == "blocked" { "blocked" } else { "wall" } }),
    }
    let shared = app.state::<Shared>();
    let mut slot = shared.phone.lock().unwrap();
    if slot.as_ref().is_some_and(|p| !p.is_open() || p.addr().ip() != ip) {
        slot.take();
    }
    if slot.is_none() {
        let dir = match app.path().download_dir() {
            Ok(dir) => dir.join("Saar"),
            Err(e) => return serde_json::json!({ "state": "error", "why": e.to_string() }),
        };
        let page = if saar_sys::lang::english() { include_str!("../../src/en/phone.html") } else { include_str!("../../src/phone.html") }.replace("/*жучок*/", include_str!("../../src/bug.js")).replace("%HAT%", if hat { "1" } else { "" });
        let to = app.clone();
        let started = saar_sys::phone::Phone::start(saar_sys::phone::Setup {
            ip,
            ports: saar_sys::phone::PORTS,
            dir,
            page,
            on: Box::new(move |event| {
                let _ = to.emit_to("main", "phone", event);
            }),
            thumb: Box::new(|path| saar_sys::file_thumb(path, 160)),
        });
        match started {
            Ok(phone) => {
                selftest(format!("phone open {}", phone.addr()));
                *slot = Some(phone);
            }
            Err(e) => {
                selftest(format!("phone failed {e}"));
                return serde_json::json!({ "state": "error", "why": e.to_string() });
            }
        }
    }
    let phone = slot.as_ref().unwrap();
    phone.show(true);
    phone.give(phone_items(items));
    serde_json::json!({ "state": "on", "link": phone.link(), "near": phone.near() })
}

/// Код на экране или уже нет: без него и без телефонов страница закроется сама через 5 минут.
#[tauri::command]
fn phone_show(state: State<Shared>, on: bool) {
    if let Some(phone) = state.phone.lock().unwrap().as_ref() {
        phone.show(on);
    }
}

/// Список «С компьютера» на телефоне.
#[tauri::command]
fn phone_give(state: State<Shared>, items: Vec<PhoneItem>) {
    if let Some(phone) = state.phone.lock().unwrap().as_ref() {
        phone.give(phone_items(items));
    }
}

#[tauri::command]
fn phone_close(state: State<Shared>) {
    state.phone.lock().unwrap().take();
}

/// Кнопка «Разрешить»: окно Windows спросит разрешение один раз, правило добавит копия Saar с правами администратора.
#[tauri::command(async)]
fn phone_grant() -> serde_json::Value {
    let exe = exe_path();
    let result = saar_sys::run_elevated(&exe, &format!("{PHONE_WALL_ARG} {}", either("ru", "en")), 60_000);
    let wall = saar_sys::phone_wall(&exe);
    selftest(format!("phone grant {result:?} wall={wall}"));
    match result {
        Ok(0) if wall == "ok" => serde_json::json!({ "ok": true }),
        Ok(code) => serde_json::json!({ "ok": false, "error": say!("Windows не дала разрешить (код {code:X})", "Windows did not allow it (code {code:X})") }),
        Err(1223) => serde_json::json!({ "ok": false, "cancelled": true }),
        Err(code) => serde_json::json!({ "ok": false, "error": say!("окно разрешения не открылось (код {code})", "the permission window did not open (code {code})") }),
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Копия, запущенная через окно UAC кнопкой «Разрешить» (счётчик кадров, телефон, чтение английского): только сделать это одно
    // и выйти — раньше, чем второй экземпляр успеет что-то открыть.
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == READ_EN_ARG) {
        std::process::exit(saar_sys::add_english_reading() as i32);
    }
    if args.iter().any(|a| a == PHONE_WALL_ARG) {
        saar_sys::lang::speak_english(args.iter().any(|a| a == "en"));
        std::process::exit(saar_sys::phone_wall_open(&exe_path()).err().map_or(0, |code| code.max(1) as i32));
    }
    if let Some(i) = args.iter().position(|a| a == PERF_ACCESS_ARG) {
        let code = match saar_sys::perf_access_grant(args.get(i + 1).map(String::as_str).unwrap_or("")) {
            Ok(()) => 0,
            Err(code) => code.max(1) as i32,
        };
        std::process::exit(code);
    }
    tauri::Builder::default()
        // Второй запуск не создаёт второй островок.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            let _ = app.emit("show", ());
        }))
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, None))
        .manage(Shared::default())
        .invoke_handler(tauri::generate_handler![
            set_hit_rect, set_bar_rect, island_up, ready, boot, set_lang, note, media_control, focus_app, mini_toggle, mini_full, mini_close, mini_nav, mini_state, set_volume, power_action,
            running_apps, launch_app, typing, copy_text, mic_toggle, autostart, quit, dance, stats_watch,
            salute, salute_info, salute_show, salute_end, snip_start, snip_mode, snip_cancel, snip_done, pixel_at, game_mode, is_game, top_apps, close_app, close_apps, apps_back, quiet_on, quiet_off, game_alive, power_get, power_set, power_plan, media_seek, mini_open,
            audio_outputs, set_audio_output, app_sounds, set_app_sound, music_duck, music_back, windows_ducking, peripherals_refresh, shelf_info, shelf_paste, shelf_copy, shelf_reveal, shelf_thumb, shelf_drag,
            clip_image_copy, clip_image_save, clip_images_clear, clip_image_text, quick_hotkey, tr_hotkeys, quick_forget, start_apps, radios, set_radio, clean_scan, clean, rec_start, rec_stop,
            update_check, update_install, game_bar, fps_enable, perf_access, perf_grant, day_get, day_mark, day_track, day_clear, doing_know, shell_hint, claude_with_clip,
            screens_get, screen_set, toasts_enable, toast_open, free_games, phone_open, phone_show, phone_give, phone_close, phone_grant,
            mark_open, mark_info, mark_image, mark_show, mark_cancel, mark_done, mark_pin, pin_clip, pin_image, pin_show, pin_drag, pin_zoom, pin_copy, pin_close, pins_close,
            live_here, live_again, live_info, live_show, live_pause, live_stop, words_state, words_get, words_piece, words_warm, words_remove, read_state, read_add,
            coach::checkup, coach::checkup_set, coach::rate_try, coach::rate_keep, coach::own_size, coach::about,
            places::places_look,
            places::places_go, places::places_back,
            seek::files_find, seek::files_close,
            talk::talk_state, talk::talk_get, talk::talk_hold, talk::talk_remove, talk::talk_key, talk::talk_start, talk::talk_stop, talk::talk_ask, talk::talk_said, talk::ask_put,
            hear::hear_set, hear::hear_start,
            gist::gist_start, gist::gist_stop, gist::gist_list, gist::gist_read, gist::gist_remove, gist::gist_save,
            cs::cs_state, cs::cs_connect, cs::cs_off, cs::cs_open, cs::cs_forget, peek
        ])
        // Крестик у развёрнутого мини-окна не закрывает его насовсем, а прячет — вход в аккаунт сохраняется.
        .on_window_event(|window, event| {
            if window.label().starts_with("mini-") || window.label() == "shell" {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    mini_hide(window.app_handle());
                }
            }
            if let WindowEvent::DragDrop(drag) = event {
                selftest(format!("window {} dragdrop {drag:?}", window.label()));
            }
        })
        .on_webview_event(|webview, event| {
            if let tauri::WebviewEvent::DragDrop(drag) = event {
                selftest(format!("webview {} dragdrop {drag:?}", webview.label()));
            }
        })
        .setup(|app| {
            std::sync::LazyLock::force(&coach::START);
            coach::faults_watch(app.handle());
            cs::start(app.handle());
            let marker = app.path().app_config_dir().map(|dir| dir.join("first-run-done"));
            let first_run = std::env::var("SAAR_SELFTEST").is_err() && marker.as_ref().is_ok_and(|file| !file.exists());
            FIRST_RUN.store(first_run, Ordering::Relaxed);
            lang_start(app.handle(), first_run);
            // При самом первом запуске включить автозапуск; дальше решает галочка в трее.
            if let (true, Ok(file)) = (first_run, marker) {
                let _ = std::fs::create_dir_all(file.parent().unwrap_or(&file));
                let _ = std::fs::write(&file, "1");
                let _ = app.autolaunch().enable();
            }
            // Окно островка описано в tauri.conf.json, но открывается здесь: страница зависит от языка.
            let mut island = app.config().app.windows[0].clone();
            island.url = page("index.html");
            WebviewWindowBuilder::from_config(app.handle(), &island)?.build()?;

            // Каждая клавиша — отдельно: если одна занята другой программой (Alt+Пробел — например, PowerToys Run),
            // остальные работают, а островок всё равно запускается.
            let plugin = tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    let down = event.state == ShortcutState::Pressed;
                    // Диктовка: важно и нажать, и отпустить.
                    if shortcut.matches(Modifiers::CONTROL | Modifiers::ALT, Code::KeyD) || shortcut.matches(Modifiers::empty(), Code::F8) {
                        return talk::key(app, down, false);
                    }
                    // Она же с Shift — ответ по-английски.
                    if shortcut.matches(Modifiers::CONTROL | Modifiers::ALT | Modifiers::SHIFT, Code::KeyD) || shortcut.matches(Modifiers::SHIFT, Code::F8) {
                        return talk::key(app, down, true);
                    }
                    // Claude: нажали — открыть или закрыть, держат — спросить голосом.
                    if shortcut.matches(Modifiers::CONTROL | Modifiers::ALT, Code::Space) {
                        return talk::claude_key(app, down);
                    }
                    if !down {
                        return;
                    }
                    if shortcut.matches(Modifiers::ALT, Code::Space) {
                        quick_open(app);
                    } else if shortcut.matches(Modifiers::CONTROL | Modifiers::ALT, Code::KeyT) {
                        snip_start(app.clone(), "tr".into());
                    } else if shortcut.matches(Modifiers::CONTROL | Modifiers::ALT | Modifiers::SHIFT, Code::KeyT) {
                        live_key(app);
                    } else if let Some(key) = [(Code::ArrowLeft, "left"), (Code::ArrowRight, "right"), (Code::ArrowUp, "up"), (Code::ArrowDown, "down")]
                        .into_iter()
                        .find(|(code, _)| shortcut.matches(Modifiers::CONTROL | Modifiers::SHIFT, *code))
                        .map(|(_, key)| key)
                    {
                        selftest(format!("bar key {key}"));
                        let _ = app.emit("bar-key", key);
                    } else {
                        let _ = app.emit("toggle-hide", ());
                    }
                })
                .build();
            if app.handle().plugin(plugin).is_ok() && !own_keys(app.handle()) {
                let handle = app.handle().clone();
                std::thread::spawn(move || {
                    for secs in [1, 2, 4, 8] {
                        std::thread::sleep(Duration::from_secs(secs));
                        if own_keys(&handle) {
                            return;
                        }
                    }
                });
            }

            let _ = tray(app);

            if let Some(window) = app.get_webview_window("main") {
                place(app.handle());
                let _ = window.set_ignore_cursor_events(true);
                let _ = window.show();
            }

            days_load(app.handle());
            let handle = app.handle().clone();
            std::thread::spawn(move || hit_loop(handle));
            let handle = app.handle().clone();
            std::thread::spawn(move || poll_loop(handle));
            let handle = app.handle().clone();
            std::thread::spawn(move || level_loop(handle));
            let handle = app.handle().clone();
            std::thread::spawn(move || logi_loop(handle));
            let handle = app.handle().clone();
            std::thread::spawn(move || fps_loop(handle));
            let handle = app.handle().clone();
            std::thread::spawn(move || ping_loop(handle));
            let handle = app.handle().clone();
            std::thread::spawn(move || dl_loop(handle));
            let handle = app.handle().clone();
            std::thread::spawn(move || toast_loop(handle));
            // Новая версия на GitHub: первый раз — когда островок уже нарисован, дальше раз в 6 часов (не было интернета — через 15 минут).
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                let first = if std::env::var("SAAR_SELFTEST").is_ok() { 8 } else { 40 };
                std::thread::sleep(Duration::from_secs(first));
                loop {
                    let ok = update_check_now(&handle);
                    std::thread::sleep(if ok { UPDATE_EVERY } else { Duration::from_secs(15 * 60) });
                }
            });
            // Свой приёмник файлов — когда окна WebView2 уже созданы.
            let handle = app.handle().clone();
            // Окна WebView2 появляются не сразу — ставим ещё раз чуть позже.
            std::thread::spawn(move || {
                for wait in [1500, 5000, 15000] {
                    std::thread::sleep(Duration::from_millis(wait));
                    accept_files(&handle);
                }
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("не удалось запустить Saar");
}
