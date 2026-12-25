//! Конспект (0.49): что сказали в видео — по порядку, абзацами, с временем. Здесь то, что не зависит от Windows:
//! сам текст и его файл на этом ПК, а ещё когда видео кончилось и началось другое. Слушает src/gist.rs.
use crate::Media;
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};

/// Абзац кончается вместе с предложением, когда набралось столько букв; а предложение всё тянется — вот на стольких.
const FULL: usize = 480;
const LONG: usize = 900;
/// Назад дальше, чем на столько, — видео перемотали; вперёд — долго молчали или перемотали: новый абзац, мс.
const BACK: i64 = 3_000;
const AHEAD: i64 = 45_000;
/// Между двумя кусками речи засчитываем не больше стольких миллисекунд: пауза — это не просмотр.
const APART: i64 = 30_000;

/// О чём файл: первая его строка и строчка в списке.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Card {
    /// Когда начали, мс от 1970 года; оно же — имя файла.
    #[serde(default)]
    pub id: u64,
    pub title: String,
    /// Канал или автор.
    pub who: String,
    /// Сколько слушали и сколько слов услышали.
    pub secs: u32,
    pub words: u32,
}

/// Конспект, который пишется.
#[derive(Clone, Debug, Default)]
pub struct Gist {
    pub card: Card,
    paragraphs: Vec<(i64, String)>,
    /// Место в видео и время прослушивания у последнего куска, мс.
    last: Option<(i64, i64)>,
    heard: i64,
}

impl Gist {
    pub fn new(id: u64, title: &str, who: &str) -> Self {
        Self { card: Card { id, title: title.trim().into(), who: who.trim().into(), ..Card::default() }, ..Self::default() }
    }

    pub fn is_empty(&self) -> bool {
        self.paragraphs.is_empty()
    }

    /// Договорили. `at` — место в видео, `clock` — сколько уже слушаем, мс.
    pub fn add(&mut self, at: i64, clock: i64, text: &str) {
        let text = text.trim();
        let words = text.split_whitespace().filter(|w| w.contains(char::is_alphanumeric)).count();
        if words == 0 {
            return;
        }
        let near = self.last.is_some_and(|(was, _)| at >= was - BACK && at <= was + AHEAD);
        match self.paragraphs.last_mut().filter(|(_, p)| near && !(p.len_chars() >= FULL && ended(p) || p.len_chars() >= LONG)) {
            Some((_, p)) => {
                p.push(' ');
                p.push_str(text);
            }
            None => self.paragraphs.push((at.max(0), text.into())),
        }
        self.heard += self.last.map_or(4_000, |(_, was)| (clock - was).clamp(0, APART));
        self.last = Some((at, clock));
        self.card.words += words as u32;
        self.card.secs = (self.heard / 1000) as u32;
    }

    /// «[12:40] Абзац.» — так текст видит и человек, и Claude.
    pub fn text(&self) -> String {
        self.paragraphs.iter().map(|(at, p)| format!("[{}] {p}", stamp(*at))).collect::<Vec<_>>().join("\n\n")
    }

    /// Последние абзацы — для карточки, пока слушаем.
    pub fn tail(&self, n: usize) -> Vec<(String, String)> {
        self.paragraphs[self.paragraphs.len().saturating_sub(n)..].iter().map(|(at, p)| (stamp(*at), p.clone())).collect()
    }

    /// Записать на диск. Сначала рядом, потом подменить: оборвётся на полпути — прежний файл цел.
    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(dir)?;
        let (file, next) = (file(dir, self.card.id), dir.join(format!("{}.new", self.card.id)));
        std::fs::write(&next, format!("{}\n\n{}\n", serde_json::to_string(&self.card)?, self.text()))?;
        std::fs::rename(next, file)
    }
}

trait Chars {
    fn len_chars(&self) -> usize;
}

impl Chars for String {
    fn len_chars(&self) -> usize {
        self.chars().count()
    }
}

/// Кончается ли кусок концом предложения.
fn ended(text: &str) -> bool {
    text.trim_end_matches(['"', '”', '»', ')', '\'']).ends_with(['.', '!', '?', '…'])
}

/// Место в видео: 0:07, 12:40, 1:02:09.
pub fn stamp(ms: i64) -> String {
    let s = ms.max(0) / 1000;
    let (h, m, s) = (s / 3600, s / 60 % 60, s % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m}:{s:02}") }
}

/* ---------- что уже есть на диске ---------- */

/// Название видео, каким его примет Windows: без знаков, которых в именах файлов не бывает, и не длиннее 80 букв.
pub fn file_name(title: &str) -> String {
    let clean: String = title.chars().map(|c| if c.is_control() || "\\/:*?\"<>|".contains(c) { ' ' } else { c }).collect();
    let short: String = clean.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(80).collect();
    let name = short.trim_matches(['.', ' ']);
    if name.is_empty() { "Saar".into() } else { name.into() }
}

pub fn file(dir: &Path, id: u64) -> PathBuf {
    dir.join(format!("{id}.txt"))
}

/// Все конспекты, новые сверху. Из файла читается только первая строка.
pub fn list(dir: &Path) -> Vec<Card> {
    let ids = std::fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|f| f.file_name().to_str()?.strip_suffix(".txt")?.parse::<u64>().ok());
    let mut all: Vec<Card> = ids.filter_map(|id| card(dir, id)).collect();
    all.sort_by_key(|c| std::cmp::Reverse(c.id));
    all
}

fn card(dir: &Path, id: u64) -> Option<Card> {
    let mut line = String::new();
    BufReader::new(std::fs::File::open(file(dir, id)).ok()?.take(16_384)).read_line(&mut line).ok()?;
    Some(Card { id, ..serde_json::from_str(&line).ok()? })
}

/// Конспект целиком: о чём он и его текст.
pub fn read(dir: &Path, id: u64) -> Option<(Card, String)> {
    let all = std::fs::read_to_string(file(dir, id)).ok()?;
    let (first, text) = all.split_once('\n')?;
    Some((Card { id, ..serde_json::from_str(first).ok()? }, text.trim().into()))
}

/* ---------- когда видео кончилось ---------- */

/// Видео дошло до конца, если до него осталось не больше стольких миллисекунд.
const NEAR_END: u64 = 15_000;
/// Кончилось и молчит столько — конспект готов; ещё столько ждём, не начнётся ли следующее.
const END: i64 = 8_000;
const AFTER_END: i64 = 45_000;
/// На паузе: столько — сказать, что конспект есть, столько — закончить.
const PAUSE: i64 = 3 * 60_000;
const LEFT: i64 = 15 * 60_000;
/// Играет, а не говорят: столько — и дальше слушать незачем.
const MUTE: i64 = 10 * 60_000;
/// Другое название держится столько — это другое видео, а не реклама.
const OTHER: i64 = 45_000;
/// Короче — скорее всего клип: конспект для него сам не начинается, если только и первое видео не было коротким.
const LECTURE: u64 = 8 * 60_000;
/// Дольше подряд не слушаем: забыли выключить.
const FORGOTTEN: i64 = 5 * 3600_000;

#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    /// Слушаем и пишем.
    Go,
    /// Договорили: видео кончилось (`true`) или стоит на паузе. Заговорят — продолжим.
    Rest(bool),
    /// Началось следующее видео: прежний конспект готов, дальше — новый.
    Next,
    /// Дальше слушать незачем: end, quiet, long.
    Over(&'static str),
}

/// Следит за плеером: что играет, где в видео мы сейчас, не кончилось ли оно. Время — сколько уже слушаем, мс.
#[derive(Default)]
pub struct Watch {
    pub title: String,
    pub who: String,
    app: String,
    length: u64,
    /// Когда последний раз говорили.
    spoke: i64,
    /// Играет что-то с другим названием: что, с какого времени и та же ли это программа.
    other: Option<(Media, i64, bool)>,
    /// Где мы в видео: с этого времени место отличается от времени на столько.
    places: Vec<(i64, i64)>,
}

impl Watch {
    /// Раз в секунду: что сейчас с плеером.
    pub fn tick(&mut self, now: i64, media: Option<&Media>) -> Step {
        let playing = media.filter(|m| m.playing);
        if let Some(m) = playing {
            if self.title.is_empty() {
                self.follow(m);
            }
            if m.title == self.title {
                self.other = None;
                self.length = m.duration_ms;
                if m.duration_ms > 0 {
                    let off = m.position_ms as i64 - now;
                    if self.places.last().is_none_or(|(_, was)| (was - off).abs() > 2_500) {
                        self.places.push((now, off));
                    }
                }
            } else if self.other.as_ref().is_none_or(|(o, ..)| o.title != m.title) {
                self.other = Some((m.clone(), now, m.app == self.app));
            }
        }
        if let Some((m, since, same)) = self.other.clone().filter(|_| playing.is_some()) {
            if now - since >= OTHER {
                // Похоже на следующую лекцию — слушаем дальше; клип или музыка из другой программы — прежнее видео, значит, кончилось.
                if !same || m.duration_ms > 0 && m.duration_ms < LECTURE.min(self.length / 3).max(60_000) {
                    return Step::Over("end");
                }
                self.follow(&m);
                (self.other, self.places) = (None, Vec::new());
                return Step::Next;
            }
        }
        if now >= FORGOTTEN {
            return Step::Over("long");
        }
        let quiet = now - self.spoke;
        if playing.is_some() {
            return if quiet >= MUTE { Step::Over("quiet") } else { Step::Go };
        }
        // Плеера не стало или он дошёл до конца. А если его и не было (программа о нём не сообщает), конец — просто тишина.
        let ended = !self.title.is_empty() && media.is_none_or(|m| m.title != self.title || m.duration_ms > 0 && m.position_ms + NEAR_END >= m.duration_ms);
        match quiet {
            _ if ended && quiet >= AFTER_END => Step::Over("end"),
            _ if ended && quiet >= END => Step::Rest(true),
            LEFT.. => Step::Over("quiet"),
            PAUSE.. => Step::Rest(false),
            _ => Step::Go,
        }
    }

    fn follow(&mut self, m: &Media) {
        (self.title, self.who, self.app, self.length) = (m.title.clone(), m.artist.clone(), m.app.clone(), m.duration_ms);
    }

    /// Ничего другого сейчас не играет.
    pub fn alone(&self) -> bool {
        self.other.is_none()
    }

    /// Договорили кусок, начатый в `at`. Куда его: true — в этот конспект, false — это уже другое видео (или реклама, или чужая музыка).
    pub fn spoke(&mut self, at: i64, now: i64) -> bool {
        self.spoke = now;
        self.other.as_ref().is_none_or(|(_, since, _)| at < *since)
    }

    /// Место в видео. Плеер о нём молчит — сколько слушаем с `start`.
    pub fn place(&self, at: i64, start: i64) -> i64 {
        let known = self.places.iter().rev().find(|(from, _)| *from <= at).or(self.places.first());
        known.map_or(at - start, |(_, off)| at + off).max(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn video(title: &str, at: u64, length: u64, playing: bool) -> Media {
        Media { title: title.into(), artist: "MIT".into(), app: "chrome".into(), playing, position_ms: at * 1000, duration_ms: length * 1000 }
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("saar-gist-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn paragraphs_carry_the_time() {
        let mut g = Gist::new(1, " Лекция ", "");
        let line = "Сегодня мы поговорим о том, как устроена память компьютера и почему она бывает разной. ".repeat(2);
        for i in 0..6 {
            g.add(15_000 * i, 15_000 * i, &line);
        }
        let text = g.text();
        assert!(text.starts_with("[0:00] Сегодня мы") && text.contains("разной.\n\n[0:45] Сегодня"), "{text}");
        assert_eq!((g.card.words, g.card.secs, g.card.title.as_str()), (6 * 28, 79, "Лекция"));
        // Перемотали назад — новый абзац с тем временем, куда перемотали.
        g.add(5_000, 95_000, "Ещё раз.");
        assert!(g.text().ends_with("\n\n[0:05] Ещё раз."));
        // Без единой точки абзац всё равно кончается.
        let mut g = Gist::new(1, "", "");
        (0..20).for_each(|i| g.add(i * 10_000, i * 10_000, &"слово ".repeat(20)));
        assert!(g.paragraphs.len() >= 2 && g.paragraphs.iter().all(|(_, p)| p.chars().count() < LONG + 130), "{}", g.paragraphs.len());
        g.add(0, 0, " … ");
        assert_eq!(g.card.words, 400, "не слова не считаются");
    }

    #[test]
    fn stamps() {
        for (ms, text) in [(0, "0:00"), (7_900, "0:07"), (760_000, "12:40"), (3_729_000, "1:02:09"), (-5, "0:00")] {
            assert_eq!(stamp(ms), text);
        }
    }

    #[test]
    fn files_come_back() {
        let dir = folder("files");
        assert!(list(&dir).is_empty(), "папки ещё нет");
        let mut g = Gist::new(1_766_700_000_000, "Как спят \"рыбы\"?\n№ 1", "Канал");
        g.add(0, 0, "Рыбы спят.");
        g.save(&dir).unwrap();
        g.add(20_000, 20_000, "И видят сны.");
        g.save(&dir).unwrap();
        Gist::new(1_766_700_000_500, "Второе", "").save(&dir).unwrap();
        std::fs::write(dir.join("чужой.txt"), "привет").unwrap();
        std::fs::write(dir.join("7.txt"), "не наш").unwrap();
        let all = list(&dir);
        assert_eq!(all.iter().map(|c| c.title.as_str()).collect::<Vec<_>>(), ["Второе", "Как спят \"рыбы\"?\n№ 1"]);
        let (card, text) = read(&dir, 1_766_700_000_000).unwrap();
        assert_eq!((card, text.as_str()), (g.card.clone(), "[0:00] Рыбы спят. И видят сны."));
        assert!(read(&dir, 5).is_none() && !dir.join("1766700000000.new").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn names_for_windows() {
        for (title, name) in [("Что такое TCP/IP? | Урок 1", "Что такое TCP IP Урок 1"), ("  a:b*c\n", "a b c"), ("...", "Saar"), ("", "Saar")] {
            assert_eq!(file_name(title), name);
        }
        assert_eq!(file_name(&"я".repeat(200)).chars().count(), 80);
    }

    #[test]
    fn a_video_that_ends() {
        let mut w = Watch::default();
        assert_eq!(w.tick(1_000, None), Step::Go, "ещё ничего не включили");
        assert_eq!(w.tick(2_000, Some(&video("Лекция", 100, 1200, true))), Step::Go);
        assert!(w.spoke(3_000, 9_000));
        assert_eq!((w.title.as_str(), w.who.as_str(), w.place(3_000, 0)), ("Лекция", "MIT", 101_000));
        let end = video("Лекция", 1200, 1200, false);
        w.spoke(1_090_000, 1_100_000);
        assert_eq!(w.tick(1_103_000, Some(&end)), Step::Go, "только что договорили");
        assert_eq!(w.tick(1_109_000, Some(&end)), Step::Rest(true));
        assert_eq!(w.tick(1_146_000, Some(&end)), Step::Over("end"));
        // Закрыли вкладку.
        assert_eq!(w.tick(1_109_000, None), Step::Rest(true));
    }

    #[test]
    fn a_pause_is_not_the_end() {
        let mut w = Watch::default();
        w.tick(0, Some(&video("Лекция", 0, 1200, true)));
        w.spoke(50_000, 60_000);
        let stop = video("Лекция", 60, 1200, false);
        assert_eq!(w.tick(120_000, Some(&stop)), Step::Go);
        assert_eq!(w.tick(245_000, Some(&stop)), Step::Rest(false));
        assert_eq!(w.tick(300_000, Some(&video("Лекция", 61, 1200, true))), Step::Go, "включили снова");
        assert_eq!(w.place(301_000, 0), 62_000, "место в видео, а не время");
        assert_eq!(w.place(20_000, 0), 20_000);
        assert_eq!(w.tick(961_000, Some(&stop)), Step::Over("quiet"));
        // Плеер о себе не сообщает: конец — тишина.
        let mut w = Watch::default();
        w.spoke(0, 5_000);
        assert_eq!((w.tick(60_000, None), w.tick(190_000, None), w.tick(906_000, None)), (Step::Go, Step::Rest(false), Step::Over("quiet")));
        assert_eq!(w.place(8_000, 2_000), 6_000);
    }

    #[test]
    fn the_next_video_and_an_ad() {
        let mut w = Watch::default();
        w.tick(0, Some(&video("Первая", 0, 2700, true)));
        // Реклама со своим названием: её слова в конспект не идут.
        w.tick(100_000, Some(&video("Реклама", 0, 20, true)));
        assert!(w.spoke(95_000, 110_000) && !w.spoke(105_000, 115_000));
        assert_eq!(w.tick(121_000, Some(&video("Первая", 100, 2700, true))), Step::Go);
        assert!(w.spoke(122_000, 130_000));
        // Следующая лекция — новый конспект.
        w.spoke(2_680_000, 2_695_000);
        assert_eq!(w.tick(2_700_000, Some(&video("Вторая", 0, 2400, true))), Step::Go);
        assert!(!w.spoke(2_705_000, 2_720_000));
        assert_eq!(w.tick(2_746_000, Some(&video("Вторая", 46, 2400, true))), Step::Next);
        assert_eq!(w.title, "Вторая");
        assert_eq!(w.tick(2_747_000, Some(&video("Вторая", 47, 2400, true))), Step::Go);
        assert!(w.spoke(2_746_500, 2_750_000));
        // А клип после лекции — уже не лекция; и музыка из другой программы тоже.
        for next in [video("Клип", 0, 200, true), Media { app: "spotify".into(), ..video("Песня", 0, 900, true) }] {
            w.spoke(4_980_000, 4_990_000);
            w.tick(5_000_000, Some(&next));
            assert_eq!(w.tick(5_046_000, Some(&next)), Step::Over("end"), "{}", next.title);
            w.tick(5_047_000, Some(&video("Вторая", 48, 2400, true)));
        }
        // Короткие уроки идут друг за другом.
        let mut w = Watch::default();
        w.tick(0, Some(&video("Урок 1", 0, 300, true)));
        w.tick(300_000, Some(&video("Урок 2", 0, 240, true)));
        assert_eq!(w.tick(346_000, Some(&video("Урок 2", 46, 240, true))), Step::Next);
    }

    #[test]
    fn nobody_speaks() {
        let mut w = Watch::default();
        let film = video("Рыбки", 5, 36_000, true);
        assert_eq!((w.tick(5_000, Some(&film)), w.tick(599_000, Some(&film)), w.tick(600_000, Some(&film))), (Step::Go, Step::Go, Step::Over("quiet")));
        w.spoke(17_999_000, 17_999_500);
        assert_eq!(w.tick(18_000_000, Some(&film)), Step::Over("long"));
    }
}
