//! Матчи CS2 (0.46): игра сама рассказывает Saar счёт и начало раундов (приём и подсчёт — sys/src/cs.rs).
//! Подключает человек одной кнопкой: в папке настроек игры появляется один файл, «Отключить» его убирает.
//! Свернул игру — Saar видит, что впереди другое окно, и страница зовёт к началу раунда.
//! Сыгранные матчи лежат в cs2.json в папке данных: только на этом ПК.
use super::*;
use saar_sys::cs::{self, Event, Match, News, Post, Stage, Step, Table};
use std::path::PathBuf;
use std::sync::LazyLock;

const EXE: &str = "cs2.exe";
/// Столько матчей помнится.
const KEEP: usize = 300;

#[derive(Default)]
struct Cs {
    post: Option<Post>,
    table: Table,
    /// Игра перед глазами.
    front: bool,
    /// Файл положили при открытой игре, а читает она его только при запуске.
    restart: bool,
    said: serde_json::Value,
}

static CS: LazyLock<Mutex<Cs>> = LazyLock::new(Mutex::default);
/// Идёт матч — кто-то уже смотрит, впереди ли игра.
static WATCHED: AtomicBool = AtomicBool::new(false);

fn now() -> u64 {
    SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

fn in_front() -> bool {
    saar_sys::foreground_path().is_some_and(|path| path.rsplit(['\\', '/']).next().is_some_and(|name| name.eq_ignore_ascii_case(EXE)))
}

/// Папка настроек игры.
fn folder() -> Option<PathBuf> {
    cs::folder(&saar_sys::steam_dir()?)
}

/* ---------- подключить ---------- */

/// При запуске Saar: файл уже лежит в папке игры — слушать её на том же порту.
pub fn start(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let Some(text) = folder().and_then(|dir| std::fs::read_to_string(dir.join(cs::FILE)).ok()) else { return };
        let heard = cs::config_read(&text).ok_or(String::from("file")).and_then(|(port, code)| listen(&app, port, &code));
        // Порт за это время занял кто-то другой или файл испорчен: выбрать новый, игра прочитает его при запуске.
        if let Err(why) = heard {
            selftest(format!("cs2 again: {why}"));
            let _ = connect(&app);
        }
    });
}

fn listen(app: &AppHandle, port: u16, code: &str) -> Result<(), String> {
    let to = app.clone();
    let post = Post::open(port, code, move |news| hear(&to, &news)).map_err(|e| e.to_string())?;
    selftest(format!("cs2 listen port={}", post.port()));
    CS.lock().unwrap().post = Some(post);
    Ok(())
}

fn connect(app: &AppHandle) -> Result<(), String> {
    let dir = folder().ok_or("game")?;
    // Прежний приём закрыть: его порт снова свободен.
    let was = CS.lock().unwrap().post.take();
    drop(was);
    let code = cs::code();
    let port = cs::PORTS.into_iter().find(|port| listen(app, *port, &code).is_ok()).ok_or("port")?;
    if let Err(e) = std::fs::write(dir.join(cs::FILE), cs::config(port, &code)) {
        let post = CS.lock().unwrap().post.take();
        drop(post);
        return Err(e.to_string());
    }
    CS.lock().unwrap().restart = saar_sys::exe_running(EXE);
    selftest("cs2 file written");
    Ok(())
}

/// Подключить: пусто — готово; «game» — игры на этом ПК нет, «port» — все порты заняты, иначе — что ответила Windows.
#[tauri::command(async)]
pub fn cs_connect(app: AppHandle) -> String {
    connect(&app).err().unwrap_or_default()
}

#[tauri::command(async)]
pub fn cs_off(app: AppHandle) {
    if let Some(dir) = folder() {
        let _ = std::fs::remove_file(dir.join(cs::FILE));
    }
    let was = std::mem::take(&mut *CS.lock().unwrap());
    drop(was);
    selftest("cs2 file removed");
    say(&app, &[]);
}

/// Что показать на странице «Матчи CS2».
#[tauri::command(async)]
pub fn cs_state(app: AppHandle) -> serde_json::Value {
    let dir = folder();
    let file = dir.as_ref().is_some_and(|dir| dir.join(cs::FILE).is_file());
    let list = saved(&app);
    let cs = CS.lock().unwrap();
    serde_json::json!({ "found": dir.is_some(), "on": file && cs.post.is_some(), "restart": cs.restart, "play": play(&cs), "matches": list })
}

#[tauri::command(async)]
pub fn cs_open() -> bool {
    let shown = saar_sys::show_app(EXE);
    selftest(format!("cs2 open {shown}"));
    shown
}

/* ---------- матчи ---------- */

fn file(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_data_dir().ok().map(|dir| dir.join("cs2.json"))
}

fn saved(app: &AppHandle) -> Vec<Match> {
    file(app).and_then(|path| std::fs::read(path).ok()).and_then(|text| serde_json::from_slice(&text).ok()).unwrap_or_default()
}

fn save(app: &AppHandle, done: Match) {
    let Some(path) = file(app) else { return };
    let mut list = saved(app);
    list.push(done);
    list.drain(..list.len().saturating_sub(KEEP));
    let _ = std::fs::create_dir_all(path.parent().unwrap_or(&path));
    // Сначала рядом, потом на место: выключился ПК посреди записи — прежние матчи целы.
    let fresh = path.with_extension("new");
    if std::fs::write(&fresh, serde_json::to_vec(&list).unwrap_or_default()).is_ok() {
        let _ = std::fs::rename(&fresh, &path);
    }
    selftest(format!("cs2 saved n={}", list.len()));
}

#[tauri::command(async)]
pub fn cs_forget(app: AppHandle) {
    if let Some(path) = file(&app) {
        let _ = std::fs::remove_file(path);
    }
}

/* ---------- матч идёт ---------- */

fn play(cs: &Cs) -> serde_json::Value {
    let table = &cs.table;
    serde_json::json!({
        "on": table.playing(),
        "front": cs.front,
        "stage": match table.stage { Stage::Warmup => "warmup", Stage::Live => "live", Stage::Break => "break", Stage::Over => "over" },
        "step": match table.step { Step::None => "", Step::Freeze => "freeze", Step::Live => "live", Step::Over => "over" },
        "freeze": table.freeze,
        // Длина матча меняется с каждым сообщением, а показывать её незачем: перерисовывать страницу ради неё не надо.
        "m": Match { secs: 0, ..table.now.clone() },
    })
}

/// Рассказать странице, если что-то изменилось.
fn say(app: &AppHandle, events: &[Event]) {
    let mut cs = CS.lock().unwrap();
    let said = play(&cs);
    if said == cs.said && events.is_empty() {
        return;
    }
    cs.said = said.clone();
    drop(cs);
    let events: Vec<String> = events.iter().map(|event| format!("{event:?}").to_lowercase()).collect();
    let _ = app.emit("cs", serde_json::json!({ "play": said, "events": events }));
}

fn hear(app: &AppHandle, news: &News) {
    let front = in_front();
    let (events, done, playing) = {
        let mut cs = CS.lock().unwrap();
        let events = cs.table.take(news, now());
        (cs.front, cs.restart) = (front, false);
        let done = events.contains(&Event::Done).then(|| cs.table.now.clone()).filter(Match::counts);
        for event in &events {
            selftest(format!("cs2 {event:?} {} {}:{} front={front}", cs.table.now.map, cs.table.now.own, cs.table.now.foe));
        }
        (events, done, cs.table.playing())
    };
    if let Some(done) = done {
        save(app, done);
    }
    say(app, &events);
    if playing && !WATCHED.swap(true, Ordering::Relaxed) {
        let app = app.clone();
        std::thread::spawn(move || {
            watch(&app);
            WATCHED.store(false, Ordering::Relaxed);
        });
    }
}

/// Пока идёт матч: ушёл из игры или вернулся, и жива ли она — сама она об этом не говорит.
fn watch(app: &AppHandle) {
    let (mut last, mut looked) = (saar_sys::foreground_window(), Instant::now());
    loop {
        let front = CS.lock().unwrap().front;
        std::thread::sleep(Duration::from_millis(if front { 1000 } else { 400 }));
        let window = saar_sys::foreground_window();
        let moved = window != last;
        last = window;
        // Закрыли игру — матча больше нет: спрашивать об этом, когда сменилось окно и раз в пять секунд.
        let gone = (moved || looked.elapsed() > Duration::from_secs(5)) && {
            looked = Instant::now();
            !saar_sys::exe_running(EXE)
        };
        let events = {
            let mut cs = CS.lock().unwrap();
            if moved {
                cs.front = in_front();
            }
            if gone { cs.table.take(&News::default(), now()) } else { Vec::new() }
        };
        if gone {
            selftest("cs2 game closed");
        } else if moved {
            selftest(format!("cs2 front={}", CS.lock().unwrap().front));
        }
        say(app, &events);
        if !CS.lock().unwrap().table.playing() {
            return;
        }
    }
}
