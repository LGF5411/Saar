//! Советы для игр и отчёт о себе: «Проверка ПК» (что мешает играм и кнопка «Исправить»), «Разбор игры» (во что она
//! упиралась) и «Отчёт для Claude» (что за ПК и что с самим Saar). Что показать и посоветовать — решает src/coach.js.
use super::*;
use saar_sys::session::Session;
use std::collections::VecDeque;

/* ---------- «Проверка ПК» ---------- */
#[tauri::command(async)]
pub fn checkup() -> saar_sys::Checkup {
    let found = saar_sys::checkup();
    selftest(format!("checkup {}", serde_json::to_string(&found).unwrap_or_default()));
    found
}

#[tauri::command(async)]
pub fn checkup_set(what: String, on: bool) -> bool {
    let done = saar_sys::checkup_set(&what, on);
    selftest(format!("checkup set {what}={on} ok={done}"));
    done
}

/// Частота на пробу: монитор и номер попытки. Не нажал «Оставить» — картинка могла пропасть, и всё вернётся само.
static RATE: Mutex<Option<(String, u32, u64)>> = Mutex::new(None);
const RATE_TRIAL: Duration = Duration::from_secs(15);

#[tauri::command(async)]
pub fn rate_try(app: AppHandle, device: String, hz: u32) -> bool {
    let done = saar_sys::rate_set(&device, hz, false);
    selftest(format!("rate try {hz} ok={done}"));
    if done {
        let turn = unix_ms();
        *RATE.lock().unwrap() = Some((device, hz, turn));
        std::thread::spawn(move || {
            std::thread::sleep(RATE_TRIAL);
            let late = RATE.lock().unwrap().take_if(|(_, _, of)| *of == turn);
            if let Some((device, ..)) = late {
                selftest(format!("rate back by itself ok={}", saar_sys::rate_back(&device)));
                let _ = app.emit("rate-back", ());
            }
        });
    }
    done
}

/// «Оставить» или «Вернуть».
#[tauri::command(async)]
pub fn rate_keep(on: bool) -> bool {
    let Some((device, hz, _)) = RATE.lock().unwrap().take() else { return false };
    let done = if on { saar_sys::rate_set(&device, hz, true) } else { saar_sys::rate_back(&device) };
    selftest(format!("rate keep={on} ok={done}"));
    done
}

/* ---------- «Разбор игры» ---------- */
/// Игры, которые сейчас запущены, свёрнутые тоже: замеры копятся до закрытия.
static PLAYED: Mutex<Vec<(Session, Option<Instant>)>> = Mutex::new(Vec::new());
/// Меньше пяти минут — рано судить.
const PLAY_MINS: f64 = 5.0;
/// Игра закрылась — подождать, пока счётчик кадров отдаст последнее.
const PLAY_LAST: Duration = Duration::from_secs(3);

pub fn play_open(pid: u32, exe: &str, path: String, monitor: [i32; 4]) {
    let hz = saar_sys::rate_at(monitor).unwrap_or(0);
    let mut all = PLAYED.lock().unwrap();
    match all.iter_mut().find(|(game, _)| game.pid == pid) {
        Some((game, _)) => game.hz = hz,
        None => all.push((Session::new(pid, exe, path, hz), None)),
    }
}

/// Дописать в счёт игры: замер, кадры, ответ сети.
pub fn play(pid: u32, with: impl FnOnce(&mut Session)) {
    if let Some((game, _)) = PLAYED.lock().unwrap().iter_mut().find(|(game, _)| game.pid == pid) {
        with(game);
    }
}

/// Какие игры закрылись: о каждой, где есть что сказать, — разбор странице.
pub fn play_over(app: &AppHandle) {
    let mut done = Vec::new();
    PLAYED.lock().unwrap().retain_mut(|(game, gone)| {
        if saar_sys::pid_alive(game.pid).unwrap_or_else(|| saar_sys::exe_running(&game.exe)) {
            return true;
        }
        if gone.get_or_insert_with(Instant::now).elapsed() < PLAY_LAST {
            return true;
        }
        done.push(std::mem::take(game));
        false
    });
    for game in done {
        let enough = std::env::var("SAAR_PLAY_TEST").ok().and_then(|v| v.parse().ok()).unwrap_or(PLAY_MINS);
        let said = game.report(saar_sys::on_hard_disk(&game.path).unwrap_or(false));
        let worth = game.worth(enough);
        selftest(format!("played worth={worth} {}", serde_json::to_string(&said).unwrap_or_default()));
        if worth {
            let mut said = serde_json::to_value(said).unwrap_or_default();
            said["name"] = saar_sys::app_name(&game.path).into();
            let _ = app.emit("played", said);
        }
    }
}

/* ---------- «Отчёт для Claude» ---------- */
/// Последние события самого Saar: какие режимы включались и что не вышло. Только в памяти и только то, где не бывает
/// личного, — начала строк перечислены здесь.
static TRAIL: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());
const TRAIL_OF: [&str; 27] = [
    "fps state", "fps exited", "fps lite", "fps start", "perf ", "bar on", "thrift", "rest closed", "fullscreen=", "hotkey", "update ", "snip build error",
    "shell build error", "mini build error", "salute build error", "rec start", "rec stop", "words get", "read add", "live on", "live off", "live black", "quiet ",
    "windows ducking", "toasts access", "toasts error", "rate ",
];

/// Без путей к файлам: в них бывает имя человека. Всё, что после пути, тоже прочь — в нём могут быть пробелы.
fn bare(line: &str) -> String {
    let Some(slash) = line.find('\\') else { return line.to_string() };
    let from = line[..slash].rfind([' ', '=', '"', '(']).map_or(0, |i| i + 1);
    format!("{}…", &line[..from])
}

pub fn trail(line: &str) {
    if !TRAIL_OF.iter().any(|start| line.starts_with(start)) {
        return;
    }
    let mut list = TRAIL.lock().unwrap();
    if list.len() >= 40 {
        list.pop_front();
    }
    let time = saar_sys::local_time();
    list.push_back(format!("{:02}:{:02} {}", time[3], time[4], bare(line).chars().take(160).collect::<String>()));
}

fn faults_file(app: &AppHandle) -> Option<std::path::PathBuf> {
    Some(app.path().app_config_dir().ok()?.join("faults.txt"))
}

/// Сбой внутри программы — строкой в файл: до следующего запуска он дождётся отчёта.
pub fn faults_watch(app: &AppHandle) {
    let Some(file) = faults_file(app) else { return };
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |what| {
        let text = what.payload().downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| what.payload().downcast_ref::<String>().cloned()).unwrap_or_default();
        let place = what.location().map(|l| format!("{}:{}", l.file().rsplit(['/', '\\']).next().unwrap_or(""), l.line())).unwrap_or_default();
        let line = format!("{} {} {place} {}", stamp(), current_version(), bare(&text).chars().take(200).collect::<String>().replace(['\r', '\n'], " "));
        let old = std::fs::read_to_string(&file).unwrap_or_default();
        let mut lines: Vec<&str> = old.lines().collect();
        lines.push(&line);
        let _ = std::fs::write(&file, lines[lines.len().saturating_sub(10)..].join("\n"));
        usual(what);
    }));
}

/// Сколько памяти занимает сам Saar, МБ: сейчас, без дела и в игре (последние два — с долей ядра, %), — строка в «Настройках».
#[tauri::command(async)]
pub fn own_size() -> serde_json::Value {
    let [idle, game] = *rest::IDLE.lock().unwrap();
    serde_json::json!({ "now": saar_sys::own_usage().1, "idle": idle, "game": game })
}

/// Что за ПК и что с самим Saar. Имён, файлов и текстов здесь нет.
#[tauri::command(async)]
pub fn about(app: AppHandle) -> serde_json::Value {
    let (processes, memory_mb) = saar_sys::own_usage();
    serde_json::json!({
        "pc": saar_sys::checkup(),
        "processes": processes,
        "memory": memory_mb,
        "webview": tauri::webview_version().unwrap_or_default(),
        "up": START.elapsed().as_secs() / 60,
        "access": saar_sys::perf_access(),
        "trail": TRAIL.lock().unwrap().iter().collect::<Vec<_>>(),
        "faults": faults_file(&app).and_then(|f| std::fs::read_to_string(f).ok()).map(|t| t.lines().map(String::from).collect::<Vec<_>>()).unwrap_or_default(),
    })
}

/// Когда Saar запустился.
pub static START: std::sync::LazyLock<Instant> = std::sync::LazyLock::new(Instant::now);
