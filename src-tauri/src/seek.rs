//! Файлы в строке. Имена читаются, когда он начал печатать, живут только в памяти и забываются через минуту после того, как
//! строка закрылась: в покое от поиска ничего не остаётся. Сами файлы Saar не открывает и ничего о них никуда не отправляет.
use super::*;
use saar_sys::files::{Hit, Index};
use saar_sys::lang::either;
use std::sync::{Arc, RwLock};

/// Дольше не читаем: сначала идут «Рабочий стол», «Загрузки», «Документы», и на большом диске своё к этому времени уже найдено.
const LONGEST: Duration = Duration::from_secs(12);
/// Строку закрыли — имена ещё минуту под рукой.
const KEEP: Duration = Duration::from_secs(60);
/// Открыл снова позже — за это время файлы могли появиться, прочитать заново.
const FRESH: Duration = Duration::from_secs(20);

struct Search {
    index: Arc<RwLock<Index>>,
    stop: Arc<AtomicBool>,
    done: Arc<AtomicBool>,
    started: Instant,
    /// Когда строка закрылась; пока открыта — ничего.
    left: Option<Instant>,
}

impl Drop for Search {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

static SEARCH: Mutex<Option<Search>> = Mutex::new(None);

#[derive(serde::Serialize)]
pub struct Answer {
    hits: Vec<Hit>,
    /// Прочитано всё; нет — ответ ещё пополнится (событие files-more).
    done: bool,
}

/// Найти файлы по имени. `other` — то же самое в другой раскладке: пробуется, если по набранному ничего нет.
/// Пусто — самые свежие файлы. `fresh` — первый вопрос после открытия строки.
#[tauri::command(async)]
pub fn files_find(app: AppHandle, query: String, other: String, fresh: bool) -> Answer {
    let (index, done) = {
        let mut search = SEARCH.lock().unwrap();
        if search.as_ref().map_or(true, |s| fresh && s.started.elapsed() > FRESH) {
            *search = Some(read(&app));
        }
        let search = search.as_mut().unwrap();
        search.left = None;
        (search.index.clone(), search.done.load(Ordering::Relaxed))
    };
    let start = Instant::now();
    let index = index.read().unwrap();
    let now = unix_ms() / 1000;
    const ROWS: usize = 5;
    let mut hits = if query.trim().is_empty() { index.newest(ROWS) } else { index.find(&query, now, ROWS) };
    if hits.is_empty() && !other.trim().is_empty() && other != query {
        hits = index.find(&other, now, ROWS);
    }
    // В журнал — только числа: что ищут и как называются файлы, знать не нужно никому.
    selftest(format!("files found {} of {} letters={} ms={} done={done}", hits.len(), index.len(), query.chars().count(), start.elapsed().as_millis()));
    Answer { hits, done }
}

/// Строка закрылась: недочитанное бросить, прочитанное забыть через минуту.
#[tauri::command(async)]
pub fn files_close() {
    let mut search = SEARCH.lock().unwrap();
    if search.as_ref().is_some_and(|s| !s.done.load(Ordering::Relaxed)) {
        *search = None;
        selftest("files forgotten half read");
    } else if let Some(s) = search.as_mut() {
        s.left = Some(Instant::now());
    }
}

/// Раз в несколько секунд из общего цикла: забыть имена, если строкой больше не пользуются.
pub fn forget() {
    // Проверка на GitHub: ждать не минуту, а столько секунд.
    let test = std::env::var("SAAR_FILES_TEST").ok().and_then(|secs| secs.parse().ok()).map(Duration::from_secs);
    let mut search = SEARCH.lock().unwrap();
    if search.as_ref().is_some_and(|s| s.left.is_some_and(|at| at.elapsed() > test.unwrap_or(KEEP))) {
        *search = None;
        selftest("files forgotten");
    }
}

/// Начать читать имена в своём потоке. О новых рассказывает событие files-more: сразу после своих папок и потом каждую четверть секунды.
fn read(app: &AppHandle) -> Search {
    let dirs = app.path();
    let known: Vec<(std::path::PathBuf, &str)> = [
        (dirs.desktop_dir(), either("Рабочий стол", "Desktop")),
        (dirs.download_dir(), either("Загрузки", "Downloads")),
        (dirs.document_dir(), either("Документы", "Documents")),
        (dirs.picture_dir(), either("Изображения", "Pictures")),
        (dirs.video_dir(), either("Видео", "Videos")),
        (dirs.audio_dir(), either("Музыка", "Music")),
    ]
    .into_iter()
    .filter_map(|(dir, label)| Some((dir.ok()?, label)))
    .collect();
    let roots = saar_sys::files::roots(&known, dirs.home_dir().ok().as_deref(), &saar_sys::fixed_drives());
    let search = Search {
        index: Arc::new(RwLock::new(Index::new(roots))),
        stop: Arc::default(),
        done: Arc::default(),
        started: Instant::now(),
        left: None,
    };
    let (app, index, stop, done, start) = (app.clone(), search.index.clone(), search.stop.clone(), search.done.clone(), search.started);
    std::thread::spawn(move || {
        let mut said: Option<Instant> = None;
        let mut whole = true;
        loop {
            if stop.load(Ordering::Relaxed) {
                return;
            }
            let Some(job) = index.write().unwrap().next() else { break };
            let found = Index::look(&job);
            index.write().unwrap().put(job, found);
            if start.elapsed() > LONGEST {
                whole = false;
                break;
            }
            if said.map_or(start.elapsed() > Duration::from_millis(40), |at| at.elapsed() > Duration::from_millis(250)) {
                said = Some(Instant::now());
                let _ = app.emit("files-more", ());
            }
        }
        done.store(true, Ordering::Relaxed);
        selftest(format!("files read {} in {} ms whole={whole}", index.read().unwrap().len(), start.elapsed().as_millis()));
        let _ = app.emit("files-more", ());
    });
    search
}
