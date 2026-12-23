//! Диктовка (0.44): держишь клавишу, говоришь — и текст печатается там, где курсор. Нажал коротко — слушает без рук, пока не
//! нажмёшь ещё раз или не замолчишь. Всё на самом ПК: микрофон открыт, только пока слушают, звук и слова живут в памяти и никуда
//! не уходят. Слух — отдельная программа (sys/src/voice.rs): запускается вместе с диктовкой, закрывается через полминуты после неё.
use super::*;
use saar_sys::voice::{able, joined, level, Ears, Heard, Phrases, Switch, Voice, EARS, RATE};
use std::collections::VecDeque;
use std::sync::atomic::AtomicU64;
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::sync::Condvar;

/// Отпустили раньше — слушать без рук, позже — клавишу держали, пока говорили.
const TAP: Duration = Duration::from_millis(350);
/// Последний слог договаривают, уже отпуская клавишу.
const TAIL: Duration = Duration::from_millis(200);
/// Без рук: столько молчат — закончить самому.
const HUSH: Duration = Duration::from_secs(12);
const LONGEST: Duration = Duration::from_secs(600);
/// Слух закрывается через столько после последней фразы, и его 390 МБ возвращаются.
const REST: Duration = Duration::from_secs(30);
/// Слух не отвечает столько — закрыть его и сказать об этом.
const STUCK: Duration = Duration::from_secs(45);

/* ---------- слух ---------- */

pub type Answer = Result<Heard, String>;

enum Job {
    /// Просто проснуться: клавишу нажали, а говорить только начинают.
    Wake,
    Hear(Vec<f32>, Sender<Answer>),
}

struct Engine {
    jobs: Sender<Job>,
    off: Arc<Mutex<Option<Switch>>>,
}

static ENGINE: Mutex<Option<Engine>> = Mutex::new(None);

fn ears_dir(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    app.path().app_local_data_dir().map(|d| d.join("voice")).map_err(|e| e.to_string())
}

/// Распознавание скачано.
pub fn ready(app: &AppHandle) -> bool {
    ears_dir(app).is_ok_and(|dir| EARS.ready(&dir))
}

/// Диктуют прямо сейчас.
pub fn busy() -> bool {
    NOW.lock().unwrap().is_some()
}

/// Разбудить слух заранее. `gently` — пусть уступает другим программам (решает тот, кто разбудил).
pub fn wake(app: &AppHandle, gently: bool) {
    give(app, Job::Wake, gently);
}

/// Отдать слуху работу; спит — разбудить.
fn give(app: &AppHandle, mut job: Job, gently: bool) {
    let mut slot = ENGINE.lock().unwrap();
    if let Some(engine) = slot.as_ref() {
        match engine.jobs.send(job) {
            Ok(()) => return,
            Err(back) => job = back.0,
        }
    }
    let Ok(dir) = ears_dir(app) else { return };
    let (jobs, list) = channel();
    let _ = jobs.send(job);
    let off = Arc::new(Mutex::new(None));
    let switch = off.clone();
    std::thread::spawn(move || engine(&dir, &list, &switch, gently));
    *slot = Some(Engine { jobs, off });
}

fn engine(dir: &std::path::Path, jobs: &Receiver<Job>, off: &Mutex<Option<Switch>>, gently: bool) {
    let since = Instant::now();
    let mut ears = Ears::open(dir, gently).and_then(|mut ears| {
        *off.lock().unwrap() = Some(ears.switch());
        ears.ready().map(|()| ears)
    });
    selftest(format!("ears {} ms={}", ears.as_ref().err().map_or("ready", String::as_str), since.elapsed().as_millis()));
    loop {
        let job = match jobs.recv_timeout(REST) {
            Ok(job) => job,
            Err(_) => {
                // Пока список у нас, отдать работу закрывающемуся слуху никто не успеет.
                let mut slot = ENGINE.lock().unwrap();
                match jobs.try_recv() {
                    Ok(job) => job,
                    Err(_) => {
                        *slot = None;
                        return selftest("ears closed");
                    }
                }
            }
        };
        if let Job::Hear(sound, back) = job {
            let said = ears.as_mut().map_err(|e| e.clone()).and_then(|ears| ears.hear(&sound));
            let broken = said.is_err();
            let _ = back.send(said);
            if broken {
                *ENGINE.lock().unwrap() = None;
                return;
            }
        }
    }
}

pub fn hear(app: &AppHandle, sound: Vec<f32>, gently: bool) -> Receiver<Answer> {
    let (back, answer) = channel();
    give(app, Job::Hear(sound, back), gently);
    answer
}

/// Дождаться ответа. Слух задумался навсегда — закрыть его.
fn wait(answer: &Receiver<Answer>) -> Answer {
    answer.recv_timeout(STUCK).unwrap_or_else(|_| {
        if let Some(switch) = ENGINE.lock().unwrap().as_ref().and_then(|engine| engine.off.lock().unwrap().take()) {
            switch.off();
        }
        Err(say!("программа молчит", "no answer from the program"))
    })
}

/* ---------- одна диктовка ---------- */

struct Talk {
    id: u64,
    since: Instant,
    /// Без рук: клавишу отпустили сразу или начали кнопкой.
    free: AtomicBool,
    stop: AtomicBool,
    /// Начата на странице «Диктовка»: текст остаётся там.
    page: bool,
}

/// Кого слушают прямо сейчас.
static NOW: Mutex<Option<Arc<Talk>>> = Mutex::new(None);
static COUNT: AtomicU64 = AtomicU64::new(0);
/// Чья очередь печатать: можно нажать клавишу снова, пока прошлая фраза ещё превращается в текст, — лягут они по порядку.
static TURN: (Mutex<u64>, Condvar) = (Mutex::new(1), Condvar::new());
/// Куда напечатано за последние минуты: продолжение там же начнётся с пробела, даже если между фразами заглянули в другое окно.
static LAST: Mutex<Vec<(isize, Instant)>> = Mutex::new(Vec::new());

/// Клавиша диктовки нажата или отпущена.
pub fn key(app: &AppHandle, down: bool) {
    let mut now = NOW.lock().unwrap();
    match now.as_ref() {
        None if down => begin(app, &mut now, false, false),
        // Без рук второе нажатие — конец. А держали клавишу — палец соскользнул и вернулся: слушаем ту же фразу дальше.
        Some(talk) if down => talk.stop.store(talk.free.load(Ordering::Relaxed), Ordering::Relaxed),
        Some(talk) if !talk.free.load(Ordering::Relaxed) => {
            if talk.since.elapsed() < TAP {
                talk.free.store(true, Ordering::Relaxed);
                tell(app, talk.id, "free", serde_json::json!({}));
            } else {
                talk.stop.store(true, Ordering::Relaxed);
            }
        }
        _ => {}
    }
}

/// Начать без рук: плитка «Диктовка» на «Главной» или большая кнопка на странице. Уже слушают — закончить.
#[tauri::command]
pub fn talk_start(app: AppHandle, page: bool) {
    let mut now = NOW.lock().unwrap();
    match now.as_ref() {
        Some(talk) => talk.stop.store(true, Ordering::Relaxed),
        None => begin(&app, &mut now, true, page),
    }
}

/// Закончить: всё сказанное ещё станет текстом.
#[tauri::command]
pub fn talk_stop() {
    if let Some(talk) = NOW.lock().unwrap().as_ref() {
        talk.stop.store(true, Ordering::Relaxed);
    }
}

fn begin(app: &AppHandle, now: &mut Option<Arc<Talk>>, free: bool, page: bool) {
    let talk = Arc::new(Talk {
        id: COUNT.fetch_add(1, Ordering::Relaxed) + 1,
        since: Instant::now(),
        free: AtomicBool::new(free),
        stop: AtomicBool::new(false),
        page,
    });
    *now = Some(talk.clone());
    let app = app.clone();
    std::thread::spawn(move || {
        saar_sys::init_thread();
        run(&app, &talk);
        // Следующая печатает после всех, кто начал раньше, даже если эта закончила вперёд них.
        let mut turn = my_turn(talk.id);
        *turn = (*turn).max(talk.id + 1);
        TURN.1.notify_all();
    });
}

/// Дождаться своей очереди печатать.
fn my_turn(id: u64) -> std::sync::MutexGuard<'static, u64> {
    let (mut turn, line) = (TURN.0.lock().unwrap(), &TURN.1);
    while *turn < id {
        let (next, late) = line.wait_timeout(turn, STUCK).unwrap();
        turn = next;
        if late.timed_out() {
            break;
        }
    }
    turn
}

/// Событие «talk» для островка: state — on · free · text · write · done · off.
fn tell(app: &AppHandle, id: u64, state: &str, mut more: serde_json::Value) {
    more["id"] = id.into();
    more["state"] = state.into();
    let _ = app.emit_to("main", "talk", more);
}

/// Дослушали? Да — с этого места нажатие начнёт новую диктовку. Нет — клавишу успели нажать снова, и эта продолжается.
fn over(talk: &Talk) -> bool {
    let mut now = NOW.lock().unwrap();
    let over = talk.stop.load(Ordering::Relaxed);
    if over && now.as_ref().is_some_and(|next| next.id == talk.id) {
        *now = None;
    }
    over
}

fn run(app: &AppHandle, talk: &Talk) {
    let listened = listen(app, talk);
    // Кончилась сама (микрофон пропал, слух не ответил): клавишу можно нажимать снова.
    talk.stop.store(true, Ordering::Relaxed);
    over(talk);
    let Heads { mut said, waiting, mut voice, typed, window, secs, mut error } = match listened {
        Ok(heads) => heads,
        Err(why) => {
            selftest(format!("talk off {why}"));
            return tell(app, talk.id, "off", serde_json::json!({ "why": why }));
        }
    };
    tell(app, talk.id, "write", serde_json::json!({}));
    let since = Instant::now();
    for (answer, level) in &waiting {
        match wait(answer) {
            Ok(heard) => said.push(voice.sift(*level, heard.text)),
            Err(e) => error = e,
        }
    }
    let text = if typed > 0 { joined_long(&said[typed..]) } else { joined(&said) };
    let took = since.elapsed().as_millis();
    if text.is_empty() {
        // Без рук всё уже напечатано по ходу; иначе — не расслышал.
        let why = if typed > 0 { "said" } else if error.is_empty() { "silence" } else { "error" };
        selftest(format!("talk off {why} secs={secs:.1} {error}"));
        return tell(app, talk.id, "off", serde_json::json!({ "why": why, "error": error, "text": joined(&said) }));
    }
    let why = if talk.page { "page" } else { put(app, talk.id, window, &text) };
    selftest(format!("talk done secs={secs:.1} took={took} put={} text={text}", if why.is_empty() { "typed" } else { why }));
    tell(app, talk.id, "done", serde_json::json!({ "text": if typed > 0 { joined(&said) } else { text }, "why": why }));
}

/// Что осталось после того, как перестали слушать.
struct Heads {
    said: Vec<String>,
    /// Ответы, которых ещё ждём, и громкость их звука.
    waiting: VecDeque<(Receiver<Answer>, f32)>,
    voice: Voice,
    /// Сколько фраз уже напечатано (без рук — по ходу).
    typed: usize,
    /// Окно, в котором был курсор.
    window: isize,
    secs: f32,
    /// Слух сломался: что успели услышать, всё равно станет текстом.
    error: String,
}

fn joined_long(phrases: &[String]) -> String {
    phrases.iter().map(|p| p.trim()).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ")
}

/// Слушать, пока держат клавишу (или пока не скажут «хватит»), и по дороге превращать фразы в текст.
fn listen(app: &AppHandle, talk: &Talk) -> Result<Heads, String> {
    if saar_sys::mic_muted() == Some(true) {
        return Err("muted".into());
    }
    wake(app, false);
    let mic = saar_sys::Mic::open().map_err(|deaf| deaf.name())?;
    tell(app, talk.id, "on", serde_json::json!({ "free": talk.free.load(Ordering::Relaxed), "page": talk.page }));
    let in_game = app.state::<Shared>().game.lock().unwrap().is_some();
    let mut phrases = Phrases::new(0.7, 20.0);
    let mut heads = Heads { said: Vec::new(), waiting: VecDeque::new(), voice: Voice::new(saar_sys::lang::english()), typed: 0, window: 0, secs: 0.0, error: String::new() };
    let (mut new, mut samples) = (Vec::new(), 0usize);
    // Догадка: что уже сказано, не дожидаясь паузы. (ответ, по скольким отсчётам, их громкость, когда спросили)
    let mut asked: Option<(Receiver<Answer>, usize, f32, Instant)> = None;
    let (mut guess, mut guessed, mut full) = (String::new(), 0usize, false);
    // В игре процессор нужнее игре, а медленный ПК не успеет — тогда без догадок.
    let mut guessing = !in_game;
    let mut shown = String::new();
    let mut voice_at = Instant::now();
    let mut stop_at: Option<Instant> = None;
    loop {
        new.clear();
        let lost = mic.read(&mut new).is_err();
        samples += new.len();
        phrases.push(&new);
        let _ = app.emit_to("main", "level", phrases.loudness());

        // Договорили: если догадка уже захватила фразу вместе с тишиной после неё, слушать заново незачем.
        let known = guessed > 0 && full && phrases.silent_after(guessed.saturating_sub(RATE / 4));
        let ended = lost || stop_at.is_some_and(|at| at.elapsed() >= TAIL) && over(talk);
        while let Some(phrase) = phrases.take().or_else(|| if ended { phrases.finish() } else { None }) {
            if known && guessed > 0 && heads.waiting.is_empty() {
                heads.said.push(std::mem::take(&mut guess));
            } else {
                let level = level(&phrase);
                heads.waiting.push_back((hear(app, phrase, false), level));
            }
            (asked, guessed) = (None, 0);
            guess.clear();
            voice_at = Instant::now();
        }
        // Готовые фразы — по порядку.
        while let Some((answer, level)) = heads.waiting.front() {
            match answer.try_recv() {
                Ok(Ok(heard)) => heads.said.push(heads.voice.sift(*level, heard.text)),
                Ok(Err(e)) => heads.error = e,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {}
            }
            heads.waiting.pop_front();
        }
        if let Some((answer, len, level, at)) = &asked {
            match answer.try_recv() {
                Ok(Ok(heard)) => {
                    (full, guess, guessed) = (heard.full(*len), heads.voice.sift(*level, heard.text), *len);
                    guessing = at.elapsed() < Duration::from_millis(1200) || heads.said.is_empty();
                    asked = None;
                }
                Ok(Err(e)) => heads.error = e,
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => asked = None,
            }
        }
        if let Some(open) = phrases.open() {
            voice_at = Instant::now();
            // Новых слов набралось на 0,7 с, а слух свободен.
            if guessing && asked.is_none() && heads.waiting.is_empty() && open.len() >= guessed + RATE * 7 / 10 && !ended {
                asked = Some((hear(app, open.to_vec(), false), open.len(), level(open), Instant::now()));
            }
        }
        let text = joined_long(&[joined_long(&heads.said), guess.clone()]);
        if text != shown {
            tell(app, talk.id, "text", serde_json::json!({ "text": text }));
            shown = text;
        }
        if ended || !heads.error.is_empty() {
            break;
        }

        // Без рук фразы ложатся сразу, как договорены.
        let free = talk.free.load(Ordering::Relaxed);
        if free && !talk.page && heads.said.len() > heads.typed && *TURN.0.lock().unwrap() >= talk.id && saar_sys::keys_free() {
            let text = joined_long(&heads.said[heads.typed..]);
            if text.is_empty() || put(app, talk.id, saar_sys::foreground_window(), &text).is_empty() {
                heads.typed = heads.said.len();
            } else {
                // Печатать некуда: дослушать, а всё сказанное отдать целиком.
                heads.typed = 0;
                talk.stop.store(true, Ordering::Relaxed);
            }
        }
        if talk.since.elapsed() > LONGEST || free && voice_at.elapsed() > HUSH {
            talk.stop.store(true, Ordering::Relaxed);
        }
        if !talk.stop.load(Ordering::Relaxed) {
            stop_at = None;
        } else if stop_at.is_none() {
            // Держали клавишу — ещё чуть-чуть дослушать; закончили сами — уже тишина.
            stop_at = Some(Instant::now());
            heads.window = saar_sys::foreground_window();
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    let _ = app.emit_to("main", "level", 0.0);
    heads.secs = samples as f32 / RATE as f32;
    if samples == 0 {
        return Err("lost".into());
    }
    Ok(heads)
}

/// Напечатать там, где курсор. Нельзя — положить в буфер обмена и сказать почему ("" — напечатано).
fn put(app: &AppHandle, id: u64, window: isize, text: &str) -> &'static str {
    drop(my_turn(id));
    let mut why = if app.state::<Shared>().game.lock().unwrap().is_some() { "game" } else { saar_sys::typing_blocked() };
    // С нажатыми Ctrl и Alt буквы стали бы командами: дождаться, пока клавиши отпустят.
    let since = Instant::now();
    while why.is_empty() && !saar_sys::keys_free() {
        if since.elapsed() > STUCK {
            why = "keys";
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    if why.is_empty() {
        let next = {
            // Enter — сообщение ушло, и следующее начинается заново.
            let sent = saar_sys::enter_pressed();
            let mut last = LAST.lock().unwrap();
            last.retain(|(_, at)| !sent && at.elapsed() < Duration::from_secs(300));
            last.iter().any(|(was, _)| *was == window)
        };
        if saar_sys::type_text(window, &format!("{}{text}", if next { " " } else { "" })) {
            let mut last = LAST.lock().unwrap();
            last.retain(|(was, _)| *was != window);
            last.push((window, Instant::now()));
            drop(last);
            saar_sys::enter_pressed();
            return "";
        }
        why = "moved";
    }
    own_clip(|| saar_sys::set_clipboard_text(text));
    why
}

/* ---------- скачать, убрать, клавиша ---------- */

static GETTING: AtomicBool = AtomicBool::new(false);
static GET_STOP: AtomicBool = AtomicBool::new(false);

/// Клавиши на выбор: имя — как в «Настройках» островка.
const KEYS: [(&str, &str); 2] = [("ctrl+alt+d", "ctrl+alt+d"), ("f8", "f8")];

#[tauri::command(async)]
pub fn talk_state(app: AppHandle) -> serde_json::Value {
    let dir = ears_dir(&app).unwrap_or_default();
    let have: u64 = EARS.files.iter().map(|f| [f.name.to_string(), format!("{}.part", f.name)].iter().filter_map(|n| std::fs::metadata(dir.join(n)).ok()).map(|m| m.len()).max().unwrap_or(0)).sum();
    serde_json::json!({ "ready": EARS.ready(&dir), "busy": GETTING.load(Ordering::Relaxed), "size": EARS.size(), "have": have.min(EARS.size()), "able": able() })
}

/// Скачать слух. Как идёт — событие «ears»: { state: "get" | "ready" | "stop" | "error", have, error }.
#[tauri::command]
pub fn talk_get(app: AppHandle) {
    if GETTING.swap(true, Ordering::Relaxed) {
        return;
    }
    GET_STOP.store(false, Ordering::Relaxed);
    std::thread::spawn(move || {
        let mut shown = u64::MAX;
        let got = ears_dir(&app).and_then(|dir| {
            EARS.download(&dir, |n| {
                let part = n * 200 / EARS.size();
                if part != shown {
                    shown = part;
                    let _ = app.emit_to("main", "ears", serde_json::json!({ "state": "get", "have": n }));
                }
                !GET_STOP.load(Ordering::Relaxed)
            })
        });
        GETTING.store(false, Ordering::Relaxed);
        let stopped = GET_STOP.load(Ordering::Relaxed);
        selftest(format!("ears get {}", got.as_ref().map_or_else(|e| e.as_str(), |_| "ready")));
        let _ = app.emit_to("main", "ears", match got {
            Ok(()) => serde_json::json!({ "state": "ready" }),
            Err(_) if stopped => serde_json::json!({ "state": "stop" }),
            Err(error) => serde_json::json!({ "state": "error", "error": error }),
        });
    });
}

/// Остановить загрузку: скачанное остаётся, потом продолжится с этого места.
#[tauri::command]
pub fn talk_hold() {
    GET_STOP.store(true, Ordering::Relaxed);
}

/// Удалить слух с диска.
#[tauri::command(async)]
pub fn talk_remove(app: AppHandle) {
    talk_stop();
    if hear::on() {
        live_stop(app.clone());
    }
    if let Some(engine) = ENGINE.lock().unwrap().take() {
        if let Some(switch) = engine.off.lock().unwrap().take() {
            switch.off();
        }
    }
    if let Ok(dir) = ears_dir(&app) {
        // Программа закрывается не мгновенно, а открытый файл Windows удалить не даёт.
        for _ in 0..20 {
            EARS.remove(&dir);
            if !EARS.files.iter().any(|f| dir.join(f.name).exists()) {
                break;
            }
            std::thread::sleep(Duration::from_millis(150));
        }
    }
}

/// Какой клавишей диктовать ("" — никакой). Ответ — работает ли она: её могла занять другая программа.
#[tauri::command]
pub fn talk_key(app: AppHandle, key: String) -> bool {
    use tauri_plugin_global_shortcut::GlobalShortcutExt;
    if app.try_state::<tauri_plugin_global_shortcut::GlobalShortcut<tauri::Wry>>().is_none() {
        return false;
    }
    let all = app.global_shortcut();
    let mut works = false;
    for (name, keys) in KEYS {
        let on = all.is_registered(keys);
        if name == key {
            let ok = on || all.register(keys).is_ok();
            selftest(format!("hotkey talk {keys} {}", if ok { "ok" } else { "busy" }));
            works = ok;
        } else if on {
            let _ = all.unregister(keys);
        }
    }
    works
}
