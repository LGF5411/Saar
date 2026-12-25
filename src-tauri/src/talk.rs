//! Диктовка (0.44): держишь клавишу, говоришь — и текст печатается там, где курсор. Нажал коротко — слушает без рук, пока не
//! нажмёшь ещё раз или не замолчишь. Всё на самом ПК: микрофон открыт, только пока слушают, звук и слова живут в памяти и никуда
//! не уходят. Слух — отдельная программа (sys/src/voice.rs): запускается вместе с диктовкой, закрывается через полминуты после неё.
//! Держат жучка или Ctrl+Alt+Пробел (0.47) — то же самое, но сказанное становится вопросом в чате Claude; отправляет его человек.
//! Клавиша диктовки вместе с Shift (0.48) — ответ по-английски: говорят по-русски или по-украински, а печатается английский.
use super::*;
use saar_sys::voice::{able, joined, level, Ears, Heard, Phrases, Switch, Voice, EARS, RATE};
use std::collections::VecDeque;
use std::sync::atomic::AtomicU64;
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::sync::Condvar;

/// Отпустили раньше — слушать без рук, позже — клавишу держали, пока говорили.
const TAP: Duration = Duration::from_millis(350);
/// Ctrl+Alt+Пробел держат дольше — это уже вопрос голосом, а не «открыть Claude».
const ASK_HOLD: Duration = Duration::from_millis(300);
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
    /// Услышать; `true` — всё до слова, даже если придётся послушать ещё раз.
    Hear(Vec<f32>, bool, Sender<Answer>),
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
        if let Job::Hear(sound, all, back) = job {
            let said = ears.as_mut().map_err(|e| e.clone()).and_then(|ears| if all { ears.hear_all(&sound) } else { ears.hear(&sound) });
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
    give(app, Job::Hear(sound, false, back), gently);
    answer
}

/// Договорённая фраза диктовки: в ней не должно пропасть ни слова.
fn hear_all(app: &AppHandle, sound: Vec<f32>) -> Receiver<Answer> {
    let (back, answer) = channel();
    give(app, Job::Hear(sound, true, back), false);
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

/// Куда идёт сказанное.
#[derive(Clone, Copy, PartialEq)]
enum Goal {
    /// Туда, где курсор.
    Cursor,
    /// Остаётся на странице «Диктовка».
    Page,
    /// Вопрос для Claude: держат жучка мышью (true) или клавиши.
    Claude { mouse: bool },
}

struct Talk {
    id: u64,
    since: Instant,
    /// Без рук: клавишу отпустили сразу или начали кнопкой.
    free: AtomicBool,
    stop: AtomicBool,
    goal: Goal,
    /// Печатать по-английски.
    english: bool,
}

/// Кого слушают прямо сейчас.
static NOW: Mutex<Option<Arc<Talk>>> = Mutex::new(None);
static COUNT: AtomicU64 = AtomicU64::new(0);
/// Чья очередь печатать: можно нажать клавишу снова, пока прошлая фраза ещё превращается в текст, — лягут они по порядку.
static TURN: (Mutex<u64>, Condvar) = (Mutex::new(1), Condvar::new());
/// Куда напечатано за последние минуты: продолжение там же начнётся с пробела, даже если между фразами заглянули в другое окно.
static LAST: Mutex<Vec<(isize, Instant)>> = Mutex::new(Vec::new());

/// Клавиша диктовки нажата или отпущена; `english` — вместе с Shift.
pub fn key(app: &AppHandle, down: bool, english: bool) {
    let mut now = NOW.lock().unwrap();
    match now.as_ref() {
        None if down => begin(app, &mut now, false, Goal::Cursor, english),
        // Вопрос для Claude эта клавиша не трогает: им правят жучок и Ctrl+Alt+Пробел.
        Some(talk) if matches!(talk.goal, Goal::Claude { .. }) => {}
        // Держат одну клавишу диктовки, а задели другую: слушаем дальше.
        Some(talk) if talk.english != english && !talk.free.load(Ordering::Relaxed) => {}
        // Без рук второе нажатие — конец. А держали клавишу — палец соскользнул и вернулся: слушаем ту же фразу дальше.
        Some(talk) if down => talk.stop.store(talk.free.load(Ordering::Relaxed), Ordering::Relaxed),
        Some(talk) if talk.goal == Goal::Cursor && !talk.free.load(Ordering::Relaxed) => {
            if talk.since.elapsed() < TAP {
                talk.free.store(true, Ordering::Relaxed);
                tell(app, talk, "free", serde_json::json!({}));
            } else {
                talk.stop.store(true, Ordering::Relaxed);
            }
        }
        _ => {}
    }
}

/// Спросить Claude голосом: держат жучка или Ctrl+Alt+Пробел — слушать, отпустили — закончить. Соскользнули и вернулись — тот же вопрос.
pub fn ask(app: &AppHandle, down: bool, mouse: bool) {
    let mut now = NOW.lock().unwrap();
    match now.as_ref() {
        None if down => begin(app, &mut now, false, Goal::Claude { mouse }, false),
        Some(talk) if matches!(talk.goal, Goal::Claude { .. }) => talk.stop.store(!down, Ordering::Relaxed),
        _ => {}
    }
}

/// Ctrl+Alt+Пробел нажат или отпущен. Короткое нажатие открывает и закрывает Claude; пока слушать нечем — сразу, как и раньше,
/// а с распознаванием речи — когда отпустят: сначала надо понять, не держат ли клавиши.
pub fn claude_key(app: &AppHandle, down: bool) {
    static HELD: AtomicBool = AtomicBool::new(false);
    HELD.store(down, Ordering::Relaxed);
    if !down {
        return ask(app, false, false);
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let since = Instant::now();
        while ready(&app) && HELD.load(Ordering::Relaxed) {
            if since.elapsed() >= ASK_HOLD {
                ask(&app, true, false);
                // Отпустили в этот самый миг: никто другой уже не остановит.
                if !HELD.load(Ordering::Relaxed) {
                    ask(&app, false, false);
                }
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        claude_toggle_now(&app);
    });
}

/// Есть ли на странице Claude куда печатать: «field» — курсор в пустом поле, «more» — в поле уже что-то написано, «new» — разговора
/// ещё нет, «chat» — курсора в поле нет. Сам текст страницу не покидает.
const CURSOR: &str = r#"(() => {
  const text = (e) => (e.value ?? e.innerText ?? '').trim(), at = document.activeElement;
  if (at && (at.isContentEditable || at.tagName === 'TEXTAREA')) return text(at) ? 'more' : 'field';
  const draft = [...document.querySelectorAll('textarea, [contenteditable=""], [contenteditable=true]')].some((e) => e.offsetParent && text(e));
  return /^\/(new)?$/.test(location.pathname) && !draft ? 'new' : 'chat';
})()"#;

/// Вопрос голосом, когда чат с Claude уже открыт: он ложится в поле, где стоит курсор, — печатается, как любая диктовка, и Enter
/// не нажимается. Ответ: «typed» — в поле, «new» — разговора там нет, лучше открыть новый чат с готовым вопросом, «clip» — курсора
/// в поле нет, вопрос ждёт в буфере обмена.
#[tauri::command(async)]
pub fn ask_put(app: AppHandle, text: String) -> &'static str {
    let place = calls::ask(&app, CURSOR).map_or(String::new(), |answer| answer.trim_matches('"').to_string());
    let how = match place.as_str() {
        "field" | "more" => {
            if type_there(&app, &format!("{}{text}", if place == "more" { " " } else { "" })) { "typed" } else { "clip" }
        }
        "new" => "new",
        _ => "clip",
    };
    if how == "clip" {
        own_clip(|| saar_sys::set_clipboard_text(&text));
    }
    selftest(format!("ask put={how} place={place} len={}", text.chars().count()));
    how
}

/// Напечатать в окно Claude: поставить его вперёд и дождаться, пока отпустят Ctrl и Alt.
fn type_there(app: &AppHandle, text: &str) -> bool {
    let Some(site) = app.get_webview_window(calls::WINDOW) else { return false };
    let Ok(window) = site.hwnd().map(|hwnd| hwnd.0 as isize) else { return false };
    let _ = site.set_focus();
    let since = Instant::now();
    while saar_sys::foreground_window() != window || !saar_sys::keys_free() {
        if since.elapsed() > Duration::from_secs(3) {
            return false;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    // Окно уже впереди, а само поле получает фокус чуть позже.
    std::thread::sleep(Duration::from_millis(120));
    saar_sys::type_text(window, text)
}

/// Жучка зажали (down) или отпустили. Мышь Saar проверяет сам: палец мог уехать с островка, и страница об этом не узнает.
#[tauri::command]
pub fn talk_ask(app: AppHandle, down: bool, mouse: bool) {
    if down && !ready(&app) {
        // Слушать ещё нечем: островок покажет, что скачать.
        let _ = app.emit_to("main", "talk", serde_json::json!({ "state": "first" }));
        return;
    }
    ask(&app, down, mouse);
}

/// Начать без рук: плитка «Диктовка» на «Главной» или большая кнопка на странице. Уже слушают — закончить.
#[tauri::command]
pub fn talk_start(app: AppHandle, page: bool, english: Option<bool>) {
    let mut now = NOW.lock().unwrap();
    match now.as_ref() {
        Some(talk) => talk.stop.store(true, Ordering::Relaxed),
        None => begin(&app, &mut now, true, if page { Goal::Page } else { Goal::Cursor }, english == Some(true)),
    }
}

/// Закончить: всё сказанное ещё станет текстом.
#[tauri::command]
pub fn talk_stop() {
    if let Some(talk) = NOW.lock().unwrap().as_ref() {
        talk.stop.store(true, Ordering::Relaxed);
    }
}

fn begin(app: &AppHandle, now: &mut Option<Arc<Talk>>, free: bool, goal: Goal, english: bool) {
    let talk = Arc::new(Talk {
        id: COUNT.fetch_add(1, Ordering::Relaxed) + 1,
        since: Instant::now(),
        free: AtomicBool::new(free),
        stop: AtomicBool::new(false),
        goal,
        english,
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

/* ---------- ответ по-английски ---------- */

/// Переводит страница островка (src/reply.js: язык чатов и движок Firefox): просьба — событие «talk-en», ответ — talk_said.
static ASKED: Mutex<Vec<(u64, Sender<Result<String, String>>)>> = Mutex::new(Vec::new());
/// Переводчик просыпается около секунды, а фразу переводит за сотую долю; не ответил и за столько — печатать нечего.
const SLOW: Duration = Duration::from_secs(20);

fn ask_english(app: &AppHandle, text: &str) -> Receiver<Result<String, String>> {
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let (back, answer) = channel();
    let id = COUNT.fetch_add(1, Ordering::Relaxed) + 1;
    let mut asked = ASKED.lock().unwrap();
    // Чьего ответа уже никто не ждёт, тот и не нужен.
    let old = asked.len().saturating_sub(7);
    asked.drain(..old);
    asked.push((id, back));
    drop(asked);
    let _ = app.emit_to("main", "talk-en", serde_json::json!({ "id": id, "text": text }));
    answer
}

/// Страница перевела (text) или не смогла (error).
#[tauri::command]
pub fn talk_said(id: u64, text: Option<String>, error: Option<String>) {
    let mut asked = ASKED.lock().unwrap();
    if let Some(at) = asked.iter().position(|(n, _)| *n == id) {
        let answer = text.filter(|t| !t.trim().is_empty()).ok_or_else(|| error.unwrap_or_default());
        let _ = asked.remove(at).1.send(answer);
    }
}

/// Событие «talk» для островка: state — on · free · text · write · english · done · off.
fn tell(app: &AppHandle, talk: &Talk, state: &str, mut more: serde_json::Value) {
    more["id"] = talk.id.into();
    more["state"] = state.into();
    more["ask"] = matches!(talk.goal, Goal::Claude { .. }).into();
    more["english"] = talk.english.into();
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
    let mut heads = match listened {
        Ok(heads) => heads,
        Err(why) => {
            selftest(format!("talk off {why}"));
            return tell(app, talk, "off", serde_json::json!({ "why": why }));
        }
    };
    tell(app, talk, "write", serde_json::json!({}));
    let since = Instant::now();
    for (answer, level) in std::mem::take(&mut heads.waiting) {
        match wait(&answer) {
            Ok(heard) => heads.hear(level, heard.text),
            Err(e) => heads.error = e,
        }
    }
    let Heads { said, typed, mut english, window, secs, mut error, .. } = heads;
    let mut text = if typed > 0 { joined_long(&said[typed..]) } else { joined(&said) };
    let (took, all) = (since.elapsed().as_millis(), joined(&said));
    if text.is_empty() {
        // Без рук всё уже напечатано по ходу; иначе — не расслышал.
        let why = if typed > 0 { "said" } else if error.is_empty() { "silence" } else { "error" };
        selftest(format!("talk off {why} secs={secs:.1} {error}"));
        let more = if talk.english { serde_json::json!({ "text": joined_long(&english), "from": all }) } else { serde_json::json!({ "text": all }) };
        return tell(app, talk, "off", with(more, serde_json::json!({ "why": why, "error": error })));
    }
    // По-английски: сначала перевести. Не вышло — в буфер ложится то, что сказано.
    let mut lost = false;
    if talk.english {
        tell(app, talk, "english", serde_json::json!({}));
        match ask_english(app, &text).recv_timeout(SLOW).unwrap_or_else(|_| Err(say!("переводчик молчит", "no answer from the translator"))) {
            Ok(said) => text = said,
            Err(e) => (lost, error) = (true, e),
        }
    }
    let why = match talk.goal {
        _ if lost => {
            own_clip(|| saar_sys::set_clipboard_text(&text));
            "words"
        }
        Goal::Cursor => put(app, talk.id, window, &text),
        Goal::Page => "page",
        Goal::Claude { .. } => "claude",
    };
    selftest(format!("talk done secs={secs:.1} took={took} put={} text={text}{}", if why.is_empty() { "typed" } else { why }, if talk.english { format!(" from={all} {error}") } else { String::new() }));
    english.push(text.clone());
    let more = if talk.english && !lost { serde_json::json!({ "text": joined_long(&english), "from": all }) } else { serde_json::json!({ "text": if typed > 0 { all } else { text } }) };
    tell(app, talk, "done", with(more, serde_json::json!({ "why": why, "error": error })));
}

/// Два набора полей в одном событии.
fn with(mut one: serde_json::Value, two: serde_json::Value) -> serde_json::Value {
    if let (Some(one), serde_json::Value::Object(two)) = (one.as_object_mut(), two) {
        one.extend(two);
    }
    one
}

/// Что осталось после того, как перестали слушать.
struct Heads {
    said: Vec<String>,
    /// Ответы, которых ещё ждём, и громкость их звука.
    waiting: VecDeque<(Receiver<Answer>, f32)>,
    voice: Voice,
    /// Сколько фраз уже напечатано (без рук — по ходу).
    typed: usize,
    /// Ответ по-английски: что напечатано — и перевод, которого ждём (вместе с этой фразой их будет столько).
    english: Vec<String>,
    words: Option<(usize, Receiver<Result<String, String>>)>,
    /// Окно, в котором был курсор.
    window: isize,
    secs: f32,
    /// Слух сломался: что успели услышать, всё равно станет текстом.
    error: String,
}

impl Heads {
    /// Фраза договорена: вот её слова — или ничего, если это был вздох, стук или шорох.
    fn hear(&mut self, level: f32, text: String) {
        let phrase = self.voice.sift(level, text.clone());
        selftest(format!("talk heard level={level:.0} words={} text={text}", !phrase.is_empty()));
        self.said.push(phrase);
    }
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
    tell(app, talk, "on", serde_json::json!({ "free": talk.free.load(Ordering::Relaxed), "page": talk.goal == Goal::Page }));
    let in_game = app.state::<Shared>().game.lock().unwrap().is_some();
    let mut phrases = Phrases::new(0.7, 20.0);
    let mut heads = Heads { said: Vec::new(), waiting: VecDeque::new(), voice: Voice::new(saar_sys::lang::english()), typed: 0, english: Vec::new(), words: None, window: 0, secs: 0.0, error: String::new() };
    let (mut new, mut samples) = (Vec::new(), 0usize);
    // Догадка: что уже сказано, не дожидаясь паузы. (ответ, по скольким отсчётам, их громкость, когда спросили)
    let mut asked: Option<(Receiver<Answer>, usize, f32, Instant)> = None;
    let (mut guess, mut guessed, mut full) = (String::new(), 0usize, false);
    // Что она услышала на самом деле и как громко. Голосу по догадке не учимся: в кашле ей чудится слово, которого во фразе потом нет.
    let mut raw = (0f32, String::new());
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
                let (level, text) = std::mem::take(&mut raw);
                heads.hear(level, text);
            } else {
                let level = level(&phrase);
                heads.waiting.push_back((hear_all(app, phrase), level));
            }
            (asked, guessed) = (None, 0);
            guess.clear();
            voice_at = Instant::now();
        }
        // Готовые фразы — по порядку.
        while let Some((answer, level)) = heads.waiting.front() {
            match answer.try_recv() {
                Ok(Ok(heard)) => {
                    let level = *level;
                    heads.hear(level, heard.text)
                }
                Ok(Err(e)) => heads.error = e,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {}
            }
            heads.waiting.pop_front();
        }
        if let Some((answer, len, level, at)) = &asked {
            match answer.try_recv() {
                Ok(Ok(heard)) => {
                    (full, guessed) = (heard.full(*len) && !heard.missed(), *len);
                    guess = heads.voice.clone().sift(*level, heard.text.clone());
                    raw = (*level, heard.text);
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
            tell(app, talk, "text", serde_json::json!({ "text": text }));
            shown = text;
        }
        if ended || !heads.error.is_empty() {
            break;
        }

        // Без рук фразы ложатся сразу, как договорены.
        let free = talk.free.load(Ordering::Relaxed);
        if free && talk.goal == Goal::Cursor && heads.said.len() > heads.typed && *TURN.0.lock().unwrap() >= talk.id && saar_sys::keys_free() {
            let (upto, text) = (heads.said.len(), joined_long(&heads.said[heads.typed..]));
            // По-английски — за переводом приходим, когда он готов: слушать тем временем не перестаём. Не вышел — None.
            let ready = if talk.english && !text.is_empty() {
                let (upto, answer) = heads.words.get_or_insert_with(|| (upto, ask_english(app, &text)));
                match (*upto, answer.try_recv()) {
                    (_, Err(TryRecvError::Empty)) => None,
                    (upto, said) => {
                        heads.words = None;
                        Some((upto, said.ok().and_then(Result::ok)))
                    }
                }
            } else {
                Some((upto, Some(text)))
            };
            if let Some((upto, text)) = ready {
                if text.as_ref().is_some_and(|text| text.is_empty() || put(app, talk.id, saar_sys::foreground_window(), text).is_empty()) {
                    heads.typed = upto;
                    heads.english.extend(text);
                } else {
                    // Печатать некуда: дослушать, а всё сказанное отдать целиком.
                    heads.typed = 0;
                    heads.english.clear();
                    talk.stop.store(true, Ordering::Relaxed);
                }
            }
        }
        if talk.since.elapsed() > LONGEST || free && voice_at.elapsed() > HUSH || talk.goal == (Goal::Claude { mouse: true }) && !saar_sys::mouse_held() {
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
const KEYS: [&str; 2] = ["ctrl+alt+d", "f8"];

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

/// Какой клавишей диктовать ("" — никакой); `english` — она же с Shift, ответ по-английски. Ответ — работает ли она: её могла
/// занять другая программа.
#[tauri::command]
pub fn talk_key(app: AppHandle, key: String, english: Option<bool>) -> bool {
    use tauri_plugin_global_shortcut::GlobalShortcutExt;
    if app.try_state::<tauri_plugin_global_shortcut::GlobalShortcut<tauri::Wry>>().is_none() {
        return false;
    }
    let all = app.global_shortcut();
    let mut works = false;
    for name in KEYS {
        let keys = if english == Some(true) { format!("shift+{name}") } else { name.to_string() };
        let on = all.is_registered(keys.as_str());
        if name == key {
            let ok = on || all.register(keys.as_str()).is_ok();
            selftest(format!("hotkey talk {keys} {}", if ok { "ok" } else { "busy" }));
            works = ok;
        } else if on {
            let _ = all.unregister(keys.as_str());
            selftest(format!("hotkey talk {keys} off"));
        }
    }
    works
}
