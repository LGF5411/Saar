//! Перевод на слух (0.45): русские субтитры к английской речи, кто бы ни говорил, — видео, стрим, кино, созвон, игра.
//! Saar слушает то, что играет на ПК. Звук не записывается и никуда не уходит: слышит и переводит сам ПК. Распознавание — то же, что
//! у диктовки (talk.rs), как речь режется на предложения — sys/src/captions.rs, показывает то же окно, что и живой перевод (live.html).
use super::*;
use saar_sys::captions::{Captions, Said};
use saar_sys::voice::RATE;
use std::sync::mpsc::{Receiver, TryRecvError};

/// Столько никто не говорит по-английски — выключиться: забытые субтитры зря занимали бы процессор и память.
const FORGOTTEN: Duration = Duration::from_secs(20 * 60);
/// Тишина между фразами. Пока ничего не играет, Windows не присылает ни отсчёта, — а без тишины не видно, что договорили.
const GAP: Duration = Duration::from_millis(300);

/// В последний раз включали на слух, а не место на экране: клавиша включит то же самое.
pub static LAST: AtomicBool = AtomicBool::new(false);
/// Субтитры вверху экрана, а не внизу.
static TOP: AtomicBool = AtomicBool::new(false);

/// Всё, что играет на ПК, ровным потоком: пока молчат — тишина, а не пустота; переключили звук на наушники — слушаем там.
pub struct Ear {
    speakers: Option<saar_sys::Mic>,
    device_at: Instant,
    sound_at: Instant,
    filled: usize,
}

impl Ear {
    pub fn open() -> Result<Self, saar_sys::voice::Deaf> {
        let now = Instant::now();
        saar_sys::Mic::speakers().map(|mic| Self { speakers: Some(mic), device_at: now, sound_at: now, filled: 0 })
    }

    /// Что пришло с прошлого раза. `false` — слушать пока негде.
    pub fn read(&mut self, new: &mut Vec<f32>) -> bool {
        new.clear();
        // Звук переключили на наушники или вернули на колонки — слушать там, где он теперь играет.
        if self.speakers.is_none() || self.device_at.elapsed().as_secs() >= 2 {
            self.device_at = Instant::now();
            if self.speakers.as_ref().is_none_or(|s| s.moved()) {
                self.speakers = saar_sys::Mic::speakers().ok();
                selftest(format!("hear speakers {}", if self.speakers.is_some() { "ok" } else { "none" }));
                if self.speakers.is_none() {
                    std::thread::sleep(Duration::from_secs(1));
                    return false;
                }
            }
        }
        if self.speakers.as_ref().is_some_and(|s| s.read(new).is_err()) {
            self.speakers = None;
            return false;
        }
        if new.is_empty() {
            let due = (self.sound_at.elapsed().saturating_sub(GAP).as_millis() as usize) * RATE / 1000;
            new.resize(due.saturating_sub(self.filled).min(RATE), 0.0);
            self.filled = self.filled.max(due);
        } else {
            (self.sound_at, self.filled) = (Instant::now(), 0);
        }
        true
    }

    /// Пока не нужно: колонки отпустить, следующий `read` откроет их снова. Ответ — слушали ли до этого.
    fn rest(&mut self) -> bool {
        self.speakers.take().is_some()
    }

    /// Сколько ничего не играет.
    fn quiet(&self) -> Duration {
        self.sound_at.elapsed()
    }
}

/// Что говорят. `n` — которое по счёту предложение, `open` — его ещё договаривают; пустой текст — убрать.
#[derive(Clone, serde::Serialize)]
struct Line {
    n: u32,
    text: String,
    open: bool,
}

/// Идут ли субтитры на слух.
pub fn on() -> bool {
    LIVE_ON.load(Ordering::Relaxed) && LAST.load(Ordering::Relaxed)
}

/// Что помнит страница: включали ли на слух в прошлый раз и где показывать. Идут — переставить сразу.
#[tauri::command(async)]
pub fn hear_set(app: AppHandle, last: bool, top: bool) {
    TOP.store(top, Ordering::Relaxed);
    if !LIVE_ON.load(Ordering::Relaxed) {
        LAST.store(last, Ordering::Relaxed);
    } else if let Some(window) = app.get_webview_window("live").filter(|_| on()) {
        place(&window);
    }
}

#[tauri::command(async)]
pub fn hear_start(app: AppHandle) {
    let job = LIVE_JOB.fetch_add(1, Ordering::Relaxed) + 1;
    LAST.store(true, Ordering::Relaxed);
    LIVE_ON.store(true, Ordering::Relaxed);
    LIVE_PAUSED.store(false, Ordering::Relaxed);
    LIVE_GUESS.store(false, Ordering::Relaxed);
    *LIVE_LAST.lock().unwrap() = None;
    std::thread::spawn(move || run(app, job));
}

/// Скачаны ли обе модели: слух и переводчик. Английскому островку переводчик не нужен — он показывает то, что сказано.
pub fn ready(app: &AppHandle) -> bool {
    talk::ready(app) && (saar_sys::lang::english() || words_dir(app).is_ok_and(|dir| EN_RU.ready(&dir)))
}

/// Закончить и сказать почему: none — звук играть не на чем, error — распознавание сломалось, quiet — давно никто не говорит.
fn over(app: AppHandle, why: &str, error: String) {
    selftest(format!("hear over {why} {error}"));
    live_stop(app.clone());
    let _ = app.emit("hear-over", serde_json::json!({ "why": why, "error": error }));
}

fn run(app: AppHandle, job: u32) {
    saar_sys::init_thread();
    let ours = || LIVE_JOB.load(Ordering::Relaxed) == job;
    let mut ear = match Ear::open() {
        Ok(ear) => ear,
        Err(deaf) => return over(app, if deaf == saar_sys::voice::Deaf::None { "none" } else { "error" }, deaf.name()),
    };
    talk::wake(&app, true);
    let Some(window) = app.get_webview_window("live").or_else(|| overlay(&app, "live", "live.html")) else { return live_stop(app) };
    let _ = window.set_ignore_cursor_events(true);
    place(&window);
    let _ = app.emit("live-on", serde_json::json!({ "app": "", "ear": true }));
    selftest("hear on");

    let (mut captions, mut waiting): (Captions, Option<Receiver<talk::Answer>>) = (Captions::default(), None);
    let (mut n, mut open, mut lines, mut foreign, mut broken) = (1u32, String::new(), 0u32, 0u32, 0u32);
    let mut new = Vec::new();
    let (started, mut english_at) = (Instant::now(), Instant::now());
    let show = |n: u32, text: &str, open: bool| {
        let _ = app.emit_to("live", "hear-text", Line { n, text: text.into(), open });
    };
    while ours() {
        if LIVE_PAUSED.load(Ordering::Relaxed) {
            if ear.rest() {
                (captions, waiting, open) = (Captions::default(), None, String::new());
                n += 1;
            }
            std::thread::sleep(Duration::from_millis(200));
            english_at = Instant::now();
            continue;
        }
        if !ear.read(&mut new) {
            continue;
        }

        let mut said: Vec<Said> = captions.push(&new).into_iter().collect();
        match waiting.as_ref().map(Receiver::try_recv) {
            Some(Ok(Ok(heard))) => {
                (waiting, broken) = (None, 0);
                said.extend(captions.answer(&heard));
            }
            Some(answer @ (Ok(Err(_)) | Err(TryRecvError::Disconnected))) => {
                // Распознавание закрылось: один раз поднять его снова.
                broken += 1;
                if broken > 1 {
                    return over(app, "error", answer.ok().and_then(Result::err).unwrap_or_default());
                }
                waiting = None;
                captions.again();
            }
            _ => {}
        }
        for said in said {
            let (text, going) = match said {
                Said::Done(text) => (text, false),
                Said::Now(text) => (text, true),
            };
            // Говорят не по-английски — переводить нечем. Сказать об этом после третьей такой фразы подряд.
            let mine = text.is_empty() || saar_sys::captions::english(&text);
            if !going && !text.is_empty() {
                foreign = if mine { 0 } else { foreign + 1 };
                if foreign == 3 || mine && !open.is_empty() {
                    let _ = app.emit("live-wait", if foreign == 3 { "foreign" } else { "" });
                }
            }
            let text = if mine { text } else { String::new() };
            if !text.is_empty() {
                english_at = Instant::now();
            }
            if going {
                if text != open {
                    show(n, &text, true);
                    open = text;
                }
            } else if !text.is_empty() || !open.is_empty() {
                selftest(format!("hear text n={n} ms={}: {text}", started.elapsed().as_millis()));
                show(n, &text, false);
                lines += !text.is_empty() as u32;
                n += 1;
                open.clear();
            }
        }
        // Диктуют — слух сейчас нужнее им.
        if waiting.is_none() && !talk::busy() {
            waiting = captions.ask().map(|sound| talk::hear(&app, sound, true));
        }
        if english_at.elapsed() > FORGOTTEN {
            return over(app, "quiet", String::new());
        }
        std::thread::sleep(Duration::from_millis(if ear.quiet().as_secs() >= 3 { 120 } else { 40 }));
    }
    selftest(format!("hear off lines={lines} secs={}", started.elapsed().as_secs()));
}

/// Внизу посередине, как субтитры в кино, или вверху, под островком.
fn place(window: &WebviewWindow) {
    let Some(monitor) = window.primary_monitor().ok().flatten() else { return };
    let (scale, top) = (monitor.scale_factor(), TOP.load(Ordering::Relaxed));
    let (sw, sh) = (monitor.size().width as f64 / scale, monitor.size().height as f64 / scale);
    let (w, h) = ((sw * 0.62).clamp(560.0, 1300.0).min(sw - 24.0), (sh * 0.3).clamp(200.0, 320.0));
    let (x, y) = ((sw - w) / 2.0, if top { 64.0 } else { sh * 0.92 - h });
    let side = if top { "ear-top" } else { "ear" };
    pin_place(window, [x, y, w, h].map(|v| v * scale));
    *LIVE_SIDE.lock().unwrap() = side;
    let _ = window.emit_to("live", "live-side", side);
    selftest(format!("hear place {side} {x:.0},{y:.0} {w:.0}x{h:.0}"));
}
