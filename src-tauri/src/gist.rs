//! Конспект видео (0.49): включил лекцию — Saar слушает то, что играет на ПК, и пишет текст; кончилась — предлагает спросить у Claude главное.
//! Слышит сам ПК, тем же распознаванием, что у диктовки (talk.rs), но не спеша: большими кусками точнее и вчетверо легче, чем субтитры.
//! Звук не сохраняется, микрофон закрыт. Текст — файлом на этом ПК (sys/src/gist.rs), пока его не удалят; к Claude он попадает,
//! только когда человек сам вставит его в чат и отправит.
use super::*;
use saar_sys::captions::{Captions, Said};
use saar_sys::gist::{Card, Gist, Step, Watch, Whose};
use std::sync::atomic::AtomicU32;
use std::sync::mpsc::{Receiver, TryRecvError};

/// Как часто заглядывать за звуком: у Windows его запас на две секунды.
const LOOK: Duration = Duration::from_millis(250);
/// Как часто записывать написанное на диск.
const SAVE: Duration = Duration::from_secs(30);
/// Последние слова: столько ждём слух, когда человек уже закончил.
const LAST: Duration = Duration::from_secs(20);
/// Меньше стольких слов — это не конспект.
const FEW: u32 = 15;

/// Который по счёту конспект пишется; 0 — никакой.
static NOW: AtomicU32 = AtomicU32::new(0);
static COUNT: AtomicU32 = AtomicU32::new(0);
/// Поток ещё дописывает.
static BUSY: AtomicBool = AtomicBool::new(false);

fn dir(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    app.path().app_local_data_dir().map(|d| d.join("gists")).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn gist_start(app: AppHandle) {
    let job = COUNT.fetch_add(1, Ordering::Relaxed) + 1;
    if NOW.compare_exchange(0, job, Ordering::Relaxed, Ordering::Relaxed).is_err() {
        return;
    }
    std::thread::spawn(move || {
        leave_wait();
        BUSY.store(true, Ordering::Relaxed);
        run(&app, job);
        let _ = NOW.compare_exchange(job, 0, Ordering::Relaxed, Ordering::Relaxed);
        BUSY.store(false, Ordering::Relaxed);
    });
}

/// Закончить: последние слова дописываются, и конспект готов.
#[tauri::command]
pub fn gist_stop() {
    NOW.store(0, Ordering::Relaxed);
}

/// Saar закрывают или обновляют: дописать начатое.
pub fn leave() {
    gist_stop();
    leave_wait();
}

fn leave_wait() {
    let since = Instant::now();
    while BUSY.load(Ordering::Relaxed) && since.elapsed() < LAST {
        std::thread::sleep(Duration::from_millis(30));
    }
}

/// Что уже есть, новое сверху.
#[tauri::command(async)]
pub fn gist_list(app: AppHandle) -> Vec<Card> {
    dir(&app).map(|dir| saar_sys::gist::list(&dir)).unwrap_or_default()
}

#[tauri::command(async)]
pub fn gist_read(app: AppHandle, id: u64) -> Option<serde_json::Value> {
    let (card, text) = saar_sys::gist::read(&dir(&app).ok()?, id)?;
    Some(serde_json::json!({ "card": card, "text": text }))
}

#[tauri::command(async)]
pub fn gist_remove(app: AppHandle, id: u64) -> bool {
    dir(&app).is_ok_and(|dir| std::fs::remove_file(saar_sys::gist::file(&dir, id)).is_ok())
}

/// Обычным текстовым файлом в «Документы → Saar» и сразу открыть. `text` собрала страница: в нём и название, и дата.
#[tauri::command(async)]
pub fn gist_save(app: AppHandle, name: String, text: String) -> Result<String, String> {
    let dir = app.path().document_dir().map_err(|e| e.to_string())?.join("Saar");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("{}.txt", saar_sys::gist::file_name(&name)));
    // Блокнот Windows 10 узнаёт UTF-8 и без метки, а программы постарше — только с ней.
    std::fs::write(&path, format!("\u{feff}{}", text.replace('\n', "\r\n"))).map_err(|e| e.to_string())?;
    selftest(format!("gist saved {}", path.display()));
    saar_sys::launch_app(&path.to_string_lossy());
    Ok(path.to_string_lossy().into())
}

/// Один конспект и то, что нужно, чтобы его писать.
struct Notes {
    gist: Gist,
    /// Слова из того, что включилось вместо видео: реклама — выбросить, следующее видео — с них начнётся новый конспект.
    ahead: Vec<(i64, String)>,
    watch: Watch,
    saved: (u32, Instant),
}

impl Notes {
    fn new(watch: Watch) -> Self {
        Self { gist: Gist::new(unix_ms(), &watch.title, &watch.who), ahead: Vec::new(), watch, saved: (0, Instant::now()) }
    }

    /// Договорили: слова и когда сказано каждое. Ответ — стало ли в конспекте слов больше.
    fn add(&mut self, said: &[(i64, String)], now: i64) -> bool {
        let words = self.gist.card.words;
        for (whose, said) in self.watch.split(said) {
            match whose {
                Whose::Nobody => continue,
                Whose::Other => self.ahead.extend_from_slice(said),
                Whose::Ours => {
                    let text: Vec<&str> = said.iter().map(|(_, word)| word.as_str()).collect();
                    self.gist.add(self.watch.place(said[0].0), said[0].0, &text.join(" "));
                }
            }
            self.watch.spoke(now);
        }
        self.gist.card.words > words
    }

    fn save(&mut self, app: &AppHandle) {
        let words = self.gist.card.words;
        if words >= FEW && words != self.saved.0 {
            if let Err(e) = dir(app).and_then(|dir| self.gist.save(&dir).map_err(|e| e.to_string())) {
                selftest(format!("gist not saved {e}"));
            }
        }
        self.saved = (words, Instant::now());
    }

    fn tell(&self, app: &AppHandle, state: &str, why: &str, error: &str) {
        let card = &self.gist.card;
        selftest(format!("gist {state} {why} words={} secs={} title={} {error}", card.words, card.secs, card.title));
        let _ = app.emit_to("main", "gist", serde_json::json!({ "state": state, "why": why, "error": error, "card": card, "tail": self.gist.tail(3) }));
    }

    /// Это была реклама перед видео: ни слов её, ни файла не нужно.
    fn forget(self, app: &AppHandle) {
        selftest(format!("gist forget words={} title={}", self.gist.card.words, self.gist.card.title));
        let _ = dir(app).map(|dir| std::fs::remove_file(saar_sys::gist::file(&dir, self.gist.card.id)));
    }

    /// Готово: на диске, и островок об этом знает. Слов почти нет — и хранить нечего.
    fn done(mut self, app: &AppHandle, why: &str, error: &str) {
        self.save(app);
        let state = if self.gist.card.words >= FEW { "done" } else { "none" };
        self.tell(app, state, why, error);
    }
}

/// Договорили — и это слова, а не вздох.
fn finished(said: &Said) -> bool {
    matches!(said, Said::Done(text) if !text.is_empty())
}

/// Для проверки: за каким видео следим и что о нём говорит плеер.
fn seen(media: Option<&saar_sys::Media>) {
    selftest(format!("gist video {:?}", media.map(|m| (&m.title, &m.app, m.position_ms, m.duration_ms, m.speed))));
}

fn run(app: &AppHandle, job: u32) {
    saar_sys::init_thread();
    let mut notes = Notes::new(Watch::default());
    let mut ear = match hear::Ear::open() {
        Ok(ear) => ear,
        Err(deaf) => return notes.done(app, if deaf == saar_sys::voice::Deaf::None { "sound" } else { "error" }, &deaf.name()),
    };
    notes.tell(app, "on", "", "");
    let mut player = saar_sys::Player::default();
    let (mut captions, mut waiting): (Captions, Option<Receiver<talk::Answer>>) = (Captions::calm(), None);
    let (mut new, mut looked, mut resting, mut broken) = (Vec::new(), Instant::now() - LOOK * 4, false, 0u32);
    let (mut why, mut error) = ("stop", String::new());
    while NOW.load(Ordering::Relaxed) == job {
        std::thread::sleep(LOOK);
        let mut more = false;
        if ear.read(&mut new) && captions.push(&new).as_ref().is_some_and(finished) {
            more |= notes.add(captions.done_words(), captions.now());
        }
        match waiting.as_ref().map(Receiver::try_recv) {
            Some(Ok(Ok(heard))) => {
                (waiting, broken) = (None, 0);
                if captions.answer(&heard).iter().any(finished) {
                    more |= notes.add(captions.done_words(), captions.now());
                }
            }
            Some(answer @ (Ok(Err(_)) | Err(TryRecvError::Disconnected))) => {
                // Распознавание закрылось: один раз поднять его снова.
                broken += 1;
                if broken > 1 {
                    (why, error) = ("error", answer.ok().and_then(Result::err).unwrap_or_default());
                    break;
                }
                waiting = None;
                captions.again();
            }
            _ => {}
        }
        // Диктуют — слух сейчас нужнее им, а конспект подождёт: четыре минуты речи не пропадут.
        if waiting.is_none() && !talk::busy() {
            waiting = captions.ask().map(|sound| talk::hear(app, sound, true));
        }
        if more {
            resting = false;
        }
        if looked.elapsed() >= Duration::from_secs(1) {
            looked = Instant::now();
            let title = notes.watch.title.clone();
            let media = player.with(&title);
            notes.watch.heard(captions.heard_until());
            match notes.watch.tick(captions.now(), media.as_ref()) {
                step @ (Step::Next | Step::Anew) => {
                    let (ahead, watch) = (std::mem::take(&mut notes.ahead), std::mem::take(&mut notes.watch));
                    let before = std::mem::replace(&mut notes, Notes::new(watch));
                    if step == Step::Next { before.done(app, "next", "") } else { before.forget(app) }
                    seen(media.as_ref());
                    // Что успели сказать, пока было неясно, реклама это или нет.
                    notes.add(&ahead, captions.now());
                    (resting, more) = (false, true);
                }
                Step::Over(end) => {
                    why = end;
                    break;
                }
                // Последние слова ещё разбираются — рано говорить, что готово.
                Step::Rest(end) if !resting && waiting.is_none() => {
                    resting = true;
                    notes.save(app);
                    notes.tell(app, "rest", if end { "end" } else { "pause" }, "");
                }
                Step::Go if resting => (resting, more) = (false, true),
                _ => {}
            }
            if notes.watch.title != title {
                seen(media.as_ref());
                (notes.gist.card.title, notes.gist.card.who) = (notes.watch.title.trim().into(), notes.watch.who.trim().into());
                more = true;
            }
            if !notes.ahead.is_empty() && notes.watch.alone() {
                notes.ahead.clear();      // это была реклама
            }
        }
        if more && !resting {
            notes.tell(app, "on", "", "");
        }
        if notes.saved.1.elapsed() >= SAVE {
            notes.save(app);
        }
    }
    drop(ear);
    // Последнее, что успели сказать.
    if why != "error" {
        let rest = captions.finish();
        if !rest.is_empty() {
            notes.tell(app, "write", why, "");
        }
        let mut at = captions.now() - rest.iter().map(|s| s.len() as i64).sum::<i64>() * 1000 / saar_sys::voice::RATE as i64;
        for sound in rest {
            let long = sound.len() as i64 * 1000 / saar_sys::voice::RATE as i64;
            match talk::hear(app, sound, true).recv_timeout(LAST) {
                Ok(Ok(heard)) if !saar_sys::captions::words(&heard.text).is_empty() => {
                    let said: Vec<_> = heard.words.into_iter().map(|w| (at + w.0, w.2)).collect();
                    notes.add(&said, at + long);
                }
                _ => {}
            }
            at += long;
        }
    }
    notes.done(app, why, &error);
}
