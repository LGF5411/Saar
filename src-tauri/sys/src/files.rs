//! Файлы в строке: где что лежит на этом ПК. Список имён собирается, когда он начал печатать, живёт только в памяти и пропадает
//! вместе со строкой: ни на диск, ни в интернет имена не попадают, а в покое от поиска ничего не остаётся.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// Больше не читаем: такого ПК, где своих файлов больше, почти не бывает, а память и время — его.
const MOST: usize = 400_000;
/// Сколько своих папок помнит файл: глубже лежит только чужое — программы, кэши, проекты с библиотеками.
const DEEPEST: u8 = 12;

/// Откуда начинать. `weight` — насколько это место «своё»: «Рабочий стол» и «Загрузки» важнее диска D.
#[derive(Clone, Debug, PartialEq)]
pub struct Root {
    pub path: PathBuf,
    pub weight: u8,
    /// Как эту папку называет Windows: на диске она «Downloads», а человек видит и набирает «Загрузки».
    pub label: String,
}

/// Папка, которую пора прочитать.
#[derive(Debug)]
pub struct Job {
    path: PathBuf,
    depth: u8,
    weight: u8,
}

/// Что в ней нашлось.
pub struct Entry {
    name: String,
    folder: bool,
    size: u64,
    changed: u32,
}

struct Item {
    name: u32,
    len: u16,
    depth: u8,
    weight: u8,
    dir: u32,
    /// Минуты с 1970 года: точнее для поиска не нужно.
    changed: u32,
    size: u64,
    folder: bool,
}

/// Список имён. Все имена — в одной строке подряд, папки — отдельно: сто тысяч файлов занимают около 7 МБ, а не 30.
#[derive(Default)]
pub struct Index {
    names: String,
    items: Vec<Item>,
    dirs: Vec<PathBuf>,
    /// Какие из папок — сами корни: у них своё имя («Загрузки»).
    tops: Vec<(u32, usize)>,
    roots: Vec<Root>,
    queue: VecDeque<Job>,
}

#[derive(serde::Serialize, Debug, PartialEq)]
pub struct Hit {
    pub path: String,
    pub name: String,
    /// Папка, в которой лежит: «Документы», а не весь путь.
    pub place: String,
    pub folder: bool,
    pub size: u64,
    /// Секунды с 1970 года.
    pub changed: u64,
    #[serde(skip)]
    pub score: i32,
}

/// Папки, где своих файлов не бывает: система, программы, игры, кэши, чужие библиотеки.
fn skipped(name: &str) -> bool {
    if name.starts_with('.') || name.starts_with('$') {
        return true;
    }
    const NOT_MINE: [&str; 21] = [
        "appdata", "application data", "local settings", "node_modules", "__pycache__", "site-packages", "windows", "windows.old",
        "program files", "program files (x86)", "programdata", "system volume information", "recovery", "perflogs", "msocache",
        "steamapps", "epic games", "windowsapps", "xboxgames", "winsxs", "intel",
    ];
    let low = name.to_lowercase();
    NOT_MINE.contains(&low.as_str())
}

#[cfg(windows)]
fn hidden(meta: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    meta.file_attributes() & 0x6 != 0 // скрытый или системный
}
#[cfg(not(windows))]
fn hidden(_: &std::fs::Metadata) -> bool {
    false
}

impl Index {
    pub fn len(&self) -> usize {
        self.items.len()
    }
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Чтение идёт по одной папке: `next` → `look` → `put`. Между ними список свободен, и строка отвечает уже по прочитанному.
    /// Корни — по очереди вширь: сначала то, что ближе, и даже если времени не хватит, своё уже найдено.
    pub fn new(roots: Vec<Root>) -> Index {
        let queue = roots.iter().map(|r| Job { path: r.path.clone(), depth: 0, weight: r.weight }).collect();
        Index { roots, queue, ..Index::default() }
    }

    /// Следующая папка; ничего — прочитано всё или уже слишком много.
    pub fn next(&mut self) -> Option<Job> {
        if self.items.len() >= MOST {
            self.queue.clear();
        }
        self.queue.pop_front()
    }

    /// Прочитать папку. Диск может ответить не сразу, поэтому список в это время не нужен.
    pub fn look(job: &Job) -> Vec<Entry> {
        let Ok(entries) = std::fs::read_dir(&job.path) else { return Vec::new() };
        let mut out = Vec::new();
        for entry in entries.flatten() {
            // Ярлыки на другие папки (junction) пропускаем: «Мои рисунки» внутри «Документов» ведут по кругу. Файлы OneDrive — не они.
            let Ok(kind) = entry.file_type() else { continue };
            if kind.is_symlink() {
                continue;
            }
            let name = entry.file_name();
            let Some(name) = name.to_str() else { continue };
            let folder = kind.is_dir();
            if (folder && skipped(name)) || name.len() > 1000 || name.eq_ignore_ascii_case("desktop.ini") || name.starts_with("~$") {
                continue;
            }
            let Ok(meta) = entry.metadata() else { continue };
            if hidden(&meta) {
                continue;
            }
            let changed = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| (d.as_secs() / 60) as u32);
            out.push(Entry { name: name.to_string(), folder, size: if folder { 0 } else { meta.len() }, changed });
        }
        out
    }

    pub fn put(&mut self, job: Job, found: Vec<Entry>) {
        let dir = self.dirs.len() as u32;
        if let Some(root) = self.roots.iter().position(|r| r.path == job.path) {
            self.tops.push((dir, root));
        }
        for e in found {
            // Корень внутри другого корня («Загрузки» в папке пользователя) придёт своей очередью, со своим весом и именем.
            let path = e.folder.then(|| job.path.join(&e.name));
            if path.as_ref().is_some_and(|p| self.roots.iter().any(|r| r.path == *p)) {
                continue;
            }
            self.items.push(Item {
                name: self.names.len() as u32,
                len: e.name.len() as u16,
                depth: job.depth,
                weight: job.weight,
                dir,
                changed: e.changed,
                size: e.size,
                folder: e.folder,
            });
            self.names.push_str(&e.name);
            if let Some(path) = path.filter(|_| job.depth < DEEPEST) {
                self.queue.push_back(Job { path, depth: job.depth + 1, weight: job.weight });
            }
        }
        self.dirs.push(job.path);
    }

    fn name(&self, item: &Item) -> &str {
        &self.names[item.name as usize..item.name as usize + item.len as usize]
    }

    /// Как называется папка: корень — своим именем, остальные — как на диске.
    fn place(&self, dir: usize) -> String {
        if let Some((_, root)) = self.tops.iter().find(|(d, _)| *d as usize == dir) {
            return self.roots[*root].label.clone();
        }
        let path = &self.dirs[dir];
        path.file_name().map_or_else(|| path.to_string_lossy().into_owned(), |n| n.to_string_lossy().into_owned())
    }

    /// Лучшие совпадения. Каждое слово запроса должно найтись: в имени, в названии папки или как вид файла («договор pdf», «фото дача»).
    /// Одно слово-вид («фото», «pdf») — самые свежие такие файлы. `now` — секунды с 1970 года.
    pub fn find(&self, query: &str, now: u64, most: usize) -> Vec<Hit> {
        let words: Vec<Word> = plain(query).split_whitespace().take(6).map(Word::new).collect();
        if words.iter().all(|w| w.text.chars().count() < 2) {
            return Vec::new();
        }
        let mut best = Best { most, list: Vec::new() };
        // Сами корни: «загрузки» — это папка «Downloads», по имени на диске она бы не нашлась.
        for (i, root) in self.roots.iter().enumerate() {
            let item = Item { name: 0, len: 0, depth: 0, weight: root.weight, dir: 0, changed: 0, size: 0, folder: true };
            let on_disk = root.path.file_name().map(|n| plain(&n.to_string_lossy()));
            let scores = [Some(plain(&root.label)), on_disk].into_iter().flatten().filter_map(|name| score(&name, "", &item, &words, now));
            if let Some(score) = scores.max() {
                best.add(score, 0, Who::Root(i));
            }
        }
        let mut places: Vec<Option<String>> = vec![None; self.dirs.len()];
        let mut name = String::new();
        for (i, item) in self.items.iter().enumerate() {
            plain_to(self.name(item), &mut name);
            let place = places[item.dir as usize].get_or_insert_with(|| plain(&self.place(item.dir as usize)));
            if let Some(score) = score(&name, place, item, &words, now) {
                best.add(score, item.changed, Who::Item(i));
            }
        }
        best.list.into_iter().map(|(score, _, who)| self.hit(who, score)).collect()
    }

    /// Самые свежие файлы из своих папок: «файлы» без уточнений.
    pub fn newest(&self, most: usize) -> Vec<Hit> {
        let near = self.roots.iter().map(|r| r.weight).max().unwrap_or(0);
        let mut best = Best { most, list: Vec::new() };
        for (i, item) in self.items.iter().enumerate().filter(|(_, item)| !item.folder && item.weight == near) {
            if !technical(self.name(item)) {
                best.add(item.changed as i32, 0, Who::Item(i));
            }
        }
        best.list.into_iter().map(|(_, _, who)| self.hit(who, 0)).collect()
    }

    fn hit(&self, who: Who, score: i32) -> Hit {
        match who {
            Who::Item(i) => {
                let item = &self.items[i];
                Hit {
                    path: self.dirs[item.dir as usize].join(self.name(item)).to_string_lossy().into_owned(),
                    name: self.name(item).to_string(),
                    place: self.place(item.dir as usize),
                    folder: item.folder,
                    size: item.size,
                    changed: item.changed as u64 * 60,
                    score,
                }
            }
            Who::Root(i) => {
                let root = &self.roots[i];
                Hit { path: root.path.to_string_lossy().into_owned(), name: root.label.clone(), place: String::new(), folder: true, size: 0, changed: 0, score }
            }
        }
    }
}

#[derive(Clone, Copy)]
enum Who {
    Item(usize),
    Root(usize),
}

/// Только лучшие: сортировать все совпадения «а» незачем. Поровну — выше тот, что новее.
struct Best {
    most: usize,
    list: Vec<(i32, u32, Who)>,
}

impl Best {
    fn add(&mut self, score: i32, changed: u32, who: Who) {
        let at = self.list.partition_point(|b| (b.0, b.1) >= (score, changed));
        if at < self.most {
            self.list.insert(at, (score, changed, who));
            self.list.truncate(self.most);
        }
    }
}

/// Файлы программ, а не человека: библиотеки, настройки, журналы. Их тоже можно найти, но своё — выше.
fn technical(name: &str) -> bool {
    const EXTS: [&str; 40] = [
        "dll", "sys", "dat", "ini", "log", "tmp", "bak", "cache", "bin", "pak", "db", "json", "js", "ts", "css", "html", "htm", "map", "lock", "xml", "yml",
        "yaml", "toml", "h", "c", "cpp", "o", "obj", "lib", "pdb", "pyc", "py", "rs", "class", "meta", "manifest", "lnk", "url", "torrent", "part",
    ];
    name.rsplit_once('.').is_some_and(|(_, ext)| EXTS.iter().any(|e| ext.eq_ignore_ascii_case(e)))
}

/// Как сравниваем: без заглавных, «ё» как «е», знаки между словами — пробелы.
fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    plain_to(text, &mut out);
    out
}
/// То же в готовую строку: имён сотни тысяч, и заводить новую на каждое — втрое дольше.
fn plain_to(text: &str, out: &mut String) {
    out.clear();
    for c in text.chars() {
        match c {
            'Ё' | 'ё' => out.push('е'),
            '_' | '-' | '(' | ')' | '[' | ']' | ',' | '+' | '«' | '»' | '"' => out.push(' '),
            c if c.is_ascii() => out.push(c.to_ascii_lowercase()),
            'а'..='я' => out.push(c),
            'А'..='Я' => out.push(char::from_u32(c as u32 + 32).unwrap_or(c)),
            c => out.extend(c.to_lowercase()),
        }
    }
}

struct Word {
    text: String,
    /// Слово называет вид файла: «фото», «pdf», «папка».
    kind: Option<Kind>,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Folder,
    Any(&'static [&'static str]),
}

const PICTURES: &[&str] = &["jpg", "jpeg", "png", "heic", "webp", "gif", "bmp", "tif", "tiff", "raw", "cr2", "nef", "arw", "dng", "svg"];
const MOVIES: &[&str] = &["mp4", "mkv", "mov", "avi", "webm", "m4v", "wmv"];
const SOUNDS: &[&str] = &["mp3", "flac", "wav", "m4a", "ogg", "aac", "opus"];
const PAPERS: &[&str] = &["doc", "docx", "pdf", "odt", "rtf", "txt", "md", "pages"];
const TABLES: &[&str] = &["xls", "xlsx", "csv", "ods", "numbers"];
const SLIDES: &[&str] = &["ppt", "pptx", "odp", "key"];
const PACKED: &[&str] = &["zip", "rar", "7z", "tar", "gz"];

impl Word {
    fn new(text: &str) -> Word {
        let kind = match text {
            "фото" | "фотка" | "фотки" | "картинка" | "картинки" | "изображение" | "світлина" | "photo" | "photos" | "image" | "images" | "picture" | "pictures" | "pic" | "pics" => Some(Kind::Any(PICTURES)),
            "видео" | "ролик" | "фильм" | "відео" | "video" | "videos" | "movie" | "movies" | "clip" | "film" => Some(Kind::Any(MOVIES)),
            "музыка" | "песня" | "трек" | "аудио" | "музика" | "пісня" | "music" | "audio" | "song" | "songs" | "track" => Some(Kind::Any(SOUNDS)),
            "документ" | "документы" | "текст" | "word" | "ворд" | "document" | "documents" | "docs" | "text" => Some(Kind::Any(PAPERS)),
            "таблица" | "таблиця" | "excel" | "эксель" | "table" | "tables" | "spreadsheet" | "sheet" => Some(Kind::Any(TABLES)),
            "презентация" | "презентація" | "powerpoint" | "slides" | "presentation" | "deck" => Some(Kind::Any(SLIDES)),
            "архив" | "архів" | "archive" | "archives" => Some(Kind::Any(PACKED)),
            "папка" | "folder" | "folders" => Some(Kind::Folder),
            _ => None,
        };
        Word { text: text.to_string(), kind }
    }
}

/// Где слово стоит в имени и начинает ли оно там слово: в «Предоговор, договор» нужен второй «договор».
fn spot(stem: &str, w: &str) -> Option<(usize, bool)> {
    let starts = |at: usize| !stem[..at].ends_with(char::is_alphanumeric);
    let first = stem.find(w)?;
    Some(stem.match_indices(w).map(|(at, _)| at).find(|at| starts(*at)).map_or((first, false), |at| (at, true)))
}

/// Насколько файл похож на то, что ищут; `None` — не тот.
fn score(name: &str, place: &str, item: &Item, words: &[Word], now: u64) -> Option<i32> {
    let (stem, ext) = match name.rfind('.') {
        Some(dot) if dot > 0 && !item.folder => (&name[..dot], &name[dot + 1..]),
        _ => (name, ""),
    };
    let mut total = 0;
    let (mut named, mut placed, mut kinded) = (0, false, false); // named — сколько букв запроса нашлось в самом имени
    for word in words {
        let w = word.text.as_str();
        let short = w.chars().count() < 2; // одна буква — только начало слова: «диск d», «план б»
        total += if let Some((at, starts)) = spot(stem, w).filter(|(_, starts)| *starts || !short) {
            named += w.len();
            if stem.trim() == w {
                if item.folder { 112 } else { 100 } // набрал имя папки целиком — нужна сама папка
            } else if at == 0 {
                60
            } else if starts {
                40
            } else {
                15
            }
        } else if short {
            return None;
        } else if ext == w || matches!(word.kind, Some(Kind::Any(list)) if list.contains(&ext)) || (word.kind == Some(Kind::Folder) && item.folder) {
            kinded = true;
            20
        } else if name.contains(w) {
            named += w.len(); // «отчёт.p» — набирают вместе с расширением
            40
        } else if w.chars().count() >= 3 && place.contains(w) {
            placed = true;
            10
        } else {
            return None;
        };
    }
    // Папка уточняет, а не находит: «дача» — это сама папка, а не всё, что в ней. «Фото дача» — снимки из неё, «фото» — самые свежие.
    if named == 0 && !(kinded && (placed || words.len() == 1 && words[0].kind != Some(Kind::Folder))) {
        return None;
    }
    if technical(name) && ext != words[words.len() - 1].text {
        total -= 25;
    }
    let age = (now / 60).saturating_sub(item.changed as u64) / (24 * 60);
    total += match age {
        0 => 25,
        1..=6 => 18,
        7..=30 => 10,
        31..=365 => 4,
        _ => 0,
    };
    // Запрос на всё имя точнее, чем кусочек длинного.
    let share = named * 20 / stem.len().max(1);
    Some(total + share.min(20) as i32 + item.weight as i32 - 2 * item.depth as i32)
}

/// Где искать на этом ПК: сначала «Рабочий стол», «Загрузки», «Документы» и медиа, потом остальное в папке пользователя и на дисках.
pub fn roots(known: &[(PathBuf, &str)], home: Option<&Path>, drives: &[PathBuf]) -> Vec<Root> {
    let mut out: Vec<Root> = Vec::new();
    let mut add = |path: &Path, weight: u8, label: String| {
        if !out.iter().any(|r| r.path == path) {
            out.push(Root { path: path.to_path_buf(), weight, label });
        }
    };
    known.iter().for_each(|(p, label)| add(p, 12, label.to_string()));
    if let Some(home) = home {
        add(home, 6, crate::say!("Папка пользователя", "Your folder"));
    }
    drives.iter().for_each(|p| add(p, 0, crate::say!("Диск {}", "Drive {}", p.to_string_lossy().trim_end_matches([':', '\\', '/']))));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    const NOW: u64 = 1_800_000_000;

    /// Настоящая папка с файлами: имя и сколько дней назад меняли.
    fn made(tag: &str, files: &[(&str, u64)]) -> PathBuf {
        let root = std::env::temp_dir().join(format!("saar-files-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for (name, days) in files {
            let path = root.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, b"x").unwrap();
            let at = UNIX_EPOCH + Duration::from_secs(NOW - days * 86400);
            std::fs::File::options().write(true).open(&path).unwrap().set_modified(at).unwrap();
        }
        root
    }
    fn all(roots: Vec<Root>) -> Index {
        let mut index = Index::new(roots);
        while let Some(job) = index.next() {
            let found = Index::look(&job);
            index.put(job, found);
        }
        index
    }
    fn read(root: &Path) -> Index {
        all(vec![Root { path: root.to_path_buf(), weight: 0, label: "Диск D".into() }])
    }
    fn names(index: &Index, query: &str) -> Vec<String> {
        index.find(query, NOW, 5).into_iter().map(|h| h.name).collect()
    }

    #[test]
    fn finds_by_words_kind_and_place() {
        let root = made("words", &[
            ("Договор аренды.docx", 40), ("Договор аренды.pdf", 3), ("Старый договор.docx", 900), ("Отчёт_2026-final.xlsx", 1),
            ("Дача/IMG_2041.jpg", 100), ("Дача/план участка.png", 90), ("Музыка/Дача.mp3", 5), ("node_modules/договор.js", 0),
            (".secret/договор.txt", 0), ("~$Договор аренды.docx", 0), ("заметки.txt", 2),
        ]);
        let index = read(&root);
        assert_eq!(names(&index, "договор"), ["Договор аренды.pdf", "Договор аренды.docx", "Старый договор.docx"]);
        assert_eq!(names(&index, "аренды договор docx"), ["Договор аренды.docx"]);
        assert_eq!(names(&index, "отчет 2026"), ["Отчёт_2026-final.xlsx"], "«ё» и знаки не мешают");
        assert_eq!(names(&index, "фото дача"), ["план участка.png", "IMG_2041.jpg"], "снимки из папки, новее — выше");
        assert_eq!(names(&index, "фото музыка"), Vec::<String>::new(), "в этой папке снимков нет");
        assert_eq!(names(&index, "pdf"), ["Договор аренды.pdf"]);
        assert_eq!(names(&index, "документ")[0], "заметки.txt", "самый свежий документ");
        assert_eq!(names(&index, "диск d"), ["Диск D"]);
        assert_eq!(names(&index, "img дача"), ["IMG_2041.jpg"], "папка уточняет");
        assert_eq!(names(&index, "дача")[0], "Дача", "папка с таким именем");
        assert_eq!(names(&index, "папка дача"), ["Дача"]);
        assert_eq!(names(&index, "музыка дача"), ["Дача.mp3"]);
        assert_eq!(names(&index, "png"), ["план участка.png"]);
        assert_eq!(names(&index, "заметки.t"), ["заметки.txt"], "вместе с расширением");
        assert_eq!(names(&index, "а"), Vec::<String>::new());
        assert_eq!(names(&index, "нет такого"), Vec::<String>::new());
        let hit = &index.find("заметки", NOW, 1)[0];
        assert_eq!((hit.size, hit.folder, hit.changed), (1, false, NOW - 2 * 86400));
        assert!(hit.path.ends_with("заметки.txt") && std::path::Path::new(&hit.path).exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn near_places_first_and_never_twice() {
        let root = made("places", &[("Downloads/план.txt", 30), ("Other/план.txt", 30), ("Other/deep/er/план.txt", 30), ("Downloads/Фильм.mkv", 1), ("Downloads/app.log", 0)]);
        let down = root.join("Downloads");
        let list = roots(&[(down.clone(), "Загрузки"), (down.clone(), "Загрузки")], Some(&root), &[]);
        assert_eq!(list.len(), 2, "одна папка — один раз");
        let index = all(list);
        let hits = index.find("план", NOW, 9);
        assert_eq!(hits.iter().map(|h| h.place.as_str()).collect::<Vec<_>>(), ["Загрузки", "Other", "er"]);
        for name in ["загрузки", "downloads", "загр"] {
            let hit = &index.find(name, NOW, 9)[0];
            assert_eq!((hit.name.as_str(), hit.folder, hit.path.as_str()), ("Загрузки", true, down.to_str().unwrap()), "{name}");
        }
        assert_eq!(names(&index, "downloads").len(), 1, "и на диске, и в списке — одна папка");
        assert_eq!(names(&index, "загрузки план"), ["план.txt"]);
        assert_eq!(index.newest(5).iter().map(|h| h.name.as_str()).collect::<Vec<_>>(), ["Фильм.mkv", "план.txt"], "свежее из своих папок, без журналов программ");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn answers_while_reading() {
        let root = made("steps", &[("a/one.txt", 1), ("b/one more.txt", 1), ("one.dll", 0)]);
        let mut index = Index::new(vec![Root { path: root.clone(), weight: 0, label: "Диск D".into() }]);
        let mut seen = Vec::new();
        while let Some(job) = index.next() {
            let found = Index::look(&job);
            index.put(job, found);
            seen.push(index.find("one", NOW, 9).len());
        }
        assert_eq!(seen, [1, 2, 3]);
        assert_eq!(names(&index, "on"), ["one.txt", "one more.txt", "one.dll"], "файлы программ — после своих");
        assert!(Index::look(&Job { path: root.join("нет такой"), depth: 0, weight: 0 }).is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }
}

#[cfg(test)]
mod speed {
    use super::*;
    use std::time::Instant;
    /// Сколько стоит поиск на большом ПК: `cargo test --release big -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn big() {
        let mut index = Index::default();
        for d in 0..4000u32 {
            index.dirs.push(PathBuf::from(format!("C:\\Users\\me\\Папка {d}")));
            for f in 0..50u32 {
                let name = format!("Документ {d}-{f} за ноябрь IMG_{:04}.jpg", d * 7 + f);
                index.items.push(Item { name: index.names.len() as u32, len: name.len() as u16, depth: 3, weight: 6, dir: d, changed: 1000 + f, size: 1, folder: false });
                index.names.push_str(&name);
            }
        }
        for q in ["документ", "ноябрь img 17", "нет такого", "фото"] {
            let t = Instant::now();
            let n = index.find(q, 1_800_000_000, 6).len();
            println!("{q}: {n} за {} мс из {}", t.elapsed().as_millis(), index.len());
        }
        println!("имена {} КБ, записи {} КБ", index.names.len() / 1024, index.items.len() * std::mem::size_of::<Item>() / 1024);
    }
}
