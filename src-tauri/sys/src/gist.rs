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
fn file_name(title: &str) -> String {
    let clean: String = title.chars().map(|c| if c.is_control() || "\\/:*?\"<>|".contains(c) { ' ' } else { c }).collect();
    let short: String = clean.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(80).collect();
    let name = short.trim_matches(['.', ' ']);
    if name.is_empty() { "Saar".into() } else { name.into() }
}

/// Сохранить текст обычным файлом. Файл с таким именем уже есть, а текст в нём другой — его дописал человек или это второе видео
/// с тем же названием: тогда рядом, «Название (2).txt».
pub fn export(dir: &Path, title: &str, text: &str) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let name = file_name(title);
    // Блокнот Windows 10 узнаёт UTF-8 и без метки, а программы постарше — только с ней.
    let text = format!("\u{feff}{}", text.replace('\n', "\r\n"));
    let mut path = dir.join(format!("{name}.txt"));
    for n in 2..100 {
        match std::fs::read(&path) {
            Ok(there) if there != text.as_bytes() => path = dir.join(format!("{name} ({n}).txt")),
            _ => break,
        }
    }
    std::fs::write(&path, text).map(|_| path)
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
const NEAR_END: i64 = 15_000;
/// Кончилось и молчит столько — конспект готов; ещё столько ждём, не начнётся ли следующее.
const END: i64 = 8_000;
const AFTER_END: i64 = 45_000;
/// На паузе: столько — сказать, что конспект есть, столько — закончить.
const PAUSE: i64 = 3 * 60_000;
const LEFT: i64 = 15 * 60_000;
/// Играет, а не говорят: столько — и дальше слушать незачем.
const MUTE: i64 = 10 * 60_000;
/// Другое видео держится столько — это следующее. Раньше решать нельзя: последние слова прежнего ещё разбираются.
const OTHER: i64 = 45_000;
/// А короткое посреди недосмотренного — скорее всего реклама, и бывает её несколько подряд: столько ждём, что видео вернётся.
const ADS: i64 = 3 * 60_000;
/// О том, что заиграло, узнаём с опозданием — не больше, чем на столько.
const LATE: i64 = 10_000;
/// Звук приходит к нам раньше, чем плеер его засчитал (наушники, виртуальная карта): слово чуть раньше начала — уже из этого видео.
const EARLY: i64 = 400;
/// Место в видео дальше от ожидаемого, чем на столько, — перемотали.
const JUMP: i64 = 2_500;
/// Реклама редко длиннее; и меньше этого видео смотрят, только если включили не то.
const MINUTE: i64 = 60_000;
/// Короче — скорее всего клип: конспект для него сам не начинается, если только и первое видео не было коротким.
const LECTURE: i64 = 5 * 60_000;
/// Песня короче стольких; в браузере по длине не понять, но и песни там включают реже, чем видео.
const SONG: u64 = 20 * 60_000;
/// Дольше подряд не слушаем: забыли выключить.
const FORGOTTEN: i64 = 5 * 3600_000;
/// Играет и сейчас.
const STILL: i64 = i64::MAX;

#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    /// Слушаем и пишем.
    Go,
    /// Договорили: видео кончилось (`true`) или стоит на паузе. Заговорят — продолжим.
    Rest(bool),
    /// Началось следующее видео: прежний конспект готов, дальше — новый.
    Next,
    /// То же, но до него была только реклама или включили не то: написанное не нужно.
    Anew,
    /// Дальше слушать незачем: end, quiet, long.
    Over(&'static str),
}

/// Чьи слова.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Whose {
    /// Из видео.
    Ours,
    /// Из того, что включилось вместо него: реклама это или следующее видео, станет ясно чуть позже.
    Other,
    /// Видео в это время не играло, а говорили: реклама, созвон, игра. В конспекте им делать нечего.
    Nobody,
}

/// Видео играет подряд: с этого времени, с этого места и во столько раз быстрее обычного.
#[derive(Clone, Copy, Debug)]
struct Leg {
    from: i64,
    place: i64,
    speed: f64,
}

impl Leg {
    /// Как сейчас; плеер не знает длины — не знает и места.
    fn now(m: &Media, now: i64) -> Option<Self> {
        (m.duration_ms > 0).then(|| Self { from: now, place: m.position_ms as i64, speed: if m.speed > 0.0 { m.speed } else { 1.0 } })
    }

    /// Где видео в это время.
    fn at(&self, time: i64) -> i64 {
        self.place + ((time - self.from) as f64 * self.speed) as i64
    }

    /// Когда оно на этом месте.
    fn when(&self, place: i64) -> i64 {
        self.from + ((place - self.place) as f64 / self.speed) as i64
    }
}

/// Что играет вместо видео.
struct Other {
    media: Media,
    /// Когда мы это заметили и когда оно на самом деле началось.
    seen: i64,
    since: i64,
    /// Когда началось первое из таких, если они идут одно за другим; пауза не в счёт.
    first: i64,
}

impl Other {
    /// С какого времени слова уже его. Прямо перед ним говорила реклама — ровно с начала: её последнее слово тут чужое.
    fn from(&self) -> i64 {
        self.since - if self.first < self.since { 0 } else { EARLY }
    }
}

/// Следит за плеером: что играет, где в видео мы сейчас, не кончилось ли оно. Время — сколько уже слушаем, мс.
#[derive(Default)]
pub struct Watch {
    pub title: String,
    pub who: String,
    app: String,
    length: i64,
    /// С какого времени это видео: следующее начинается не с начала прослушивания.
    since: i64,
    /// Когда последний раз говорили и до какого времени всё уже разобрано.
    spoke: i64,
    heard: i64,
    /// Когда видео играло: с какого времени и по какое.
    played: Vec<(i64, i64)>,
    /// Как играло: новый отрезок — после паузы, перемотки и смены скорости.
    legs: Vec<Leg>,
    /// Что плеер сказал в последний раз, пока видео играло, и место, на котором оно остановилось.
    last: Option<Leg>,
    stop: i64,
    other: Option<Other>,
    /// Когда смотрели на плеер в прошлый раз.
    looked: i64,
}

impl Watch {
    /// Раз в секунду: что сейчас с плеером.
    pub fn tick(&mut self, now: i64, media: Option<&Media>) -> Step {
        let playing = media.filter(|m| m.playing);
        let passed = now - std::mem::replace(&mut self.looked, now);
        if let Some(o) = self.other.as_mut().filter(|_| playing.is_none()) {
            o.first += passed;
        }
        // Уже говорят, а плеера не было — это вебинар или созвон, и видео, которое включат посреди него, тут ни при чём.
        if let Some(m) = playing.filter(|m| self.title.is_empty() && self.spoke == 0 && !song(m)) {
            self.follow(m, 0, now);
        }
        let ours = media.filter(|m| self.ours(m, now));
        match (ours, playing) {
            (Some(m), Some(_)) => self.plays(m, now),
            (Some(m), None) => {
                // На паузе плеер знает место точно — значит, и время, когда её нажали.
                let place = m.position_ms as i64;
                if self.playing() {
                    self.stops(self.last.map(|l| l.when(place)).filter(|at| (now - LATE..=now).contains(at)).unwrap_or(now));
                }
                self.stop = place;
            }
            (None, Some(m)) if !self.title.is_empty() => self.gives_way(m, now),
            _ => self.stops(now),
        }
        if let Some(o) = self.other.as_ref().filter(|_| playing.is_some()) {
            let length = o.media.duration_ms as i64;
            let clip = length > 0 && length < LECTURE.min(self.length / 3).max(MINUTE);
            if o.media.app == self.app && !clip {
                // Похоже на следующую лекцию — слушаем дальше. А если до неё была реклама, ждать нечего.
                let ad = self.brief() && length >= self.length * 4;
                if ad || now - o.since >= OTHER && self.heard >= o.since {
                    let vain = ad || !self.watched() && o.since - self.since < MINUTE;
                    let (media, since, from) = (o.media.clone(), o.since, o.from());
                    self.follow(&media, since, now);
                    if vain {
                        return Step::Anew;
                    }
                    self.played[0].0 = from;
                    return Step::Next;
                }
            } else if now - o.first >= if self.watched() && !self.brief() { OTHER * 2 } else { ADS } {
                return Step::Over("end");      // клип после лекции или музыка из другой программы
            }
        }
        if now >= FORGOTTEN {
            return Step::Over("long");
        }
        let quiet = now - self.spoke;
        if playing.is_some() {
            // Досмотрели, и дальше само включилось другое: этот конспект готов, даже если следующее ещё под вопросом.
            let ready = self.watched() && !self.brief() && self.other.as_ref().is_some_and(|o| self.heard + 1_000 >= o.since);
            return if quiet >= MUTE { Step::Over("quiet") } else if ready { Step::Rest(true) } else { Step::Go };
        }
        // Плеера не стало или он дошёл до конца (реклама на паузе — ещё не конец). А если его и не было — программа о нём
        // не сообщает, — конец — просто тишина.
        let ad = self.other.as_ref().is_some_and(|o| o.media.app == self.app && media.is_some_and(|m| m.title == o.media.title));
        let ended = !self.title.is_empty() && (self.watched() || ours.is_none() && !ad);
        match quiet {
            _ if ended && quiet >= AFTER_END => Step::Over("end"),
            _ if ended && quiet >= END => Step::Rest(true),
            LEFT.. => Step::Over("quiet"),
            PAUSE.. => Step::Rest(false),
            _ => Step::Go,
        }
    }

    /// Слушаем это видео; `since` — когда оно началось.
    fn follow(&mut self, m: &Media, since: i64, now: i64) {
        *self = Self { title: m.title.clone(), who: m.artist.clone(), app: m.app.clone(), since, spoke: self.spoke, heard: self.heard, looked: now, ..Self::default() };
        self.played.push((since, STILL));
        self.plays(m, now);
    }

    /// То же ли это видео. У рекламы внутри него бывает и его название, но длина своя, короткая. А название порой меняется
    /// само («(1) Лекция»), зато длина та же и место идёт дальше — если только видео не кончилось.
    fn ours(&self, m: &Media, now: i64) -> bool {
        if m.title == self.title {
            return !self.title.is_empty() && alike(m.duration_ms as i64, self.length);
        }
        let there = self.last.filter(|_| self.playing()).map_or(self.stop, |l| l.at(now));
        let here = Leg::now(m, now).filter(|_| m.app == self.app && (m.duration_ms as i64 - self.length).abs() <= 1_000);
        here.is_some_and(|l| (l.place - there).abs() <= JUMP && l.place + JUMP < self.length)
    }

    fn playing(&self) -> bool {
        self.played.last().is_some_and(|(_, to)| *to == STILL)
    }

    /// Досмотрели почти до конца.
    fn watched(&self) -> bool {
        self.length > 0 && self.stop + NEAR_END >= self.length
    }

    /// Такое короткое, что скорее реклама, чем видео.
    fn brief(&self) -> bool {
        (1..=MINUTE).contains(&self.length)
    }

    fn plays(&mut self, m: &Media, now: i64) {
        let (here, mut from) = (Leg::now(m, now), now);
        if !self.playing() {
            // Включили снова или кончилась реклама: с тех пор видео ушло дальше места, на котором остановилось.
            let again = here.map(|l| l.when(self.stop)).filter(|at| (now - LATE..=now).contains(at)).unwrap_or(now - 1_000);
            from = again.max(self.played.last().map_or(0, |(_, to)| *to));
            self.played.push((from, STILL));
        }
        self.other = None;
        if let Some(here) = here {
            (self.length, self.last) = (m.duration_ms as i64, Some(here));
            if self.legs.last().is_none_or(|was| was.speed != here.speed || (was.at(now) - here.place).abs() > JUMP) {
                self.legs.push(Leg { from, place: here.at(from), ..here });
            }
        }
    }

    /// Видео больше не играет — с этого времени.
    fn stops(&mut self, at: i64) {
        if let Some((from, to)) = self.played.last_mut().filter(|(_, to)| *to > at) {
            *to = at.max(*from);
            self.stop = self.last.map_or(0, |l| l.at(at));
        }
    }

    /// Вместо видео играет другое. Название приходит позже звука, но где оно сейчас, плеер говорит точно — значит, и когда началось.
    fn gives_way(&mut self, m: &Media, now: i64) {
        let was = self.other.take();
        let first = was.as_ref().map(|o| o.first);
        let same = was.filter(|o| o.media.title == m.title && alike(o.media.duration_ms as i64, m.duration_ms as i64));
        let (seen, since) = same.map_or((now, now), |o| (o.seen, o.since));
        let since = Leg::now(m, now).map(|l| l.when(0)).filter(|at| (seen - LATE..since).contains(at)).unwrap_or(since);
        self.stops(since);
        self.other = Some(Other { media: m.clone(), seen, since, first: first.unwrap_or(since) });
    }

    /// Ничего другого сейчас не играет.
    pub fn alone(&self) -> bool {
        self.other.is_none()
    }

    /// Чьи слова сказаны в это время. Плеер о себе не сообщает — тогда всё, что слышно, и есть видео.
    pub fn whose(&self, at: i64) -> Whose {
        if self.title.is_empty() || self.played.iter().any(|(from, to)| (*from..*to).contains(&at)) {
            return Whose::Ours;
        }
        match &self.other {
            Some(o) if at >= o.from() => Whose::Other,
            _ => Whose::Nobody,
        }
    }

    /// Сказанное подряд — по частям: слова видео и чужие, до перемотки и после.
    pub fn split<'a>(&self, said: &'a [(i64, String)]) -> Vec<(Whose, &'a [(i64, String)])> {
        let part = |at: i64| (self.whose(at), self.legs.partition_point(|l| l.from <= at));
        said.chunk_by(|a, b| part(a.0) == part(b.0)).map(|run| (self.whose(run[0].0), run)).collect()
    }

    /// Говорят.
    pub fn spoke(&mut self, now: i64) {
        self.spoke = now;
    }

    /// До этого времени всё разобрано: пока слова прежнего видео ещё в работе, следующее подождёт.
    pub fn heard(&mut self, until: i64) {
        self.heard = until;
    }

    /// Место в видео. Плеер о нём молчит — сколько слушаем это видео.
    pub fn place(&self, at: i64) -> i64 {
        let leg = self.legs.iter().rev().find(|l| l.from <= at).or(self.legs.first());
        leg.map_or(at - self.since, |l| l.at(at)).max(0)
    }
}

/// Одна ли это длина: реклама короче видео в разы. Не сказали — поверим названию.
fn alike(a: i64, b: i64) -> bool {
    a.min(b) == 0 || a.max(b) / 4 <= a.min(b)
}

/// Песня, а не видео: у музыкальной программы есть и исполнитель, и длина в несколько минут. Её название конспекту ни к чему.
fn song(m: &Media) -> bool {
    // Те же, что в GIST_SITES на странице (gist.js).
    const BROWSERS: [&str; 10] = ["chrome", "edge", "firefox", "mozilla", "opera", "brave", "vivaldi", "browser", "zen", "308046b0af4a39cb"];
    let app = m.app.to_lowercase();
    // Windows 10 не всегда говорит, чей это плеер: Edge там без имени.
    !app.is_empty() && !BROWSERS.iter().any(|b| app.contains(b)) && !m.artist.is_empty() && m.duration_ms > 0 && m.duration_ms < SONG
}

#[cfg(test)]
mod tests {
    use super::*;

    fn video(title: &str, at: u64, length: u64, playing: bool) -> Media {
        Media { title: title.into(), artist: "MIT".into(), app: "chrome".into(), playing, position_ms: at * 1000, duration_ms: length * 1000, speed: 1.0 }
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
    fn a_saved_file_never_replaces_another() {
        let dir = folder("export");
        let save = |text: &str| export(&dir, "Лекция", text).unwrap().file_name().unwrap().to_string_lossy().into_owned();
        assert_eq!(save("[0:00] Раз.\n\n[1:00] Два."), "Лекция.txt");
        let path = dir.join("Лекция.txt");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "\u{feff}[0:00] Раз.\r\n\r\n[1:00] Два.", "как любит Блокнот");
        assert_eq!(save("[0:00] Раз.\n\n[1:00] Два."), "Лекция.txt", "то же самое — тот же файл");
        std::fs::write(&path, "мои заметки").unwrap();
        assert_eq!(save("[0:00] Раз."), "Лекция (2).txt", "дописанное человеком остаётся");
        assert_eq!(save("[0:00] Другое видео."), "Лекция (3).txt");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "мои заметки");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Видео играет, и в нём говорят: от одной секунды до другой, `at` — место в начале. Разбирают на 14 с позже.
    /// Ответ — когда шаг стал другим, кроме «слушаем дальше».
    fn play(w: &mut Watch, secs: std::ops::Range<i64>, title: &str, at: i64, length: u64) -> Vec<(i64, Step)> {
        let from = secs.start;
        let mut step = |t: i64| {
            let step = w.tick(t * 1000, Some(&video(title, (at + t - from) as u64, length, true)));
            w.spoke(t * 1000);
            w.heard(t * 1000 - 14_000);
            (t, step)
        };
        let mut steps: Vec<(i64, Step)> = secs.map(&mut step).collect();
        steps.dedup_by(|next, was| next.1 == was.1);
        steps.retain(|(_, step)| *step != Step::Go);
        steps
    }

    fn whose(w: &Watch, secs: &[i64]) -> Vec<Whose> {
        secs.iter().map(|t| w.whose(t * 1000)).collect()
    }

    use Whose::{Nobody, Other as Alien, Ours};

    #[test]
    fn a_video_that_ends() {
        let mut w = Watch::default();
        assert_eq!(w.tick(1_000, None), Step::Go, "ещё ничего не включили");
        assert_eq!(w.tick(2_000, Some(&video("Лекция", 100, 1200, true))), Step::Go);
        w.spoke(9_000);
        assert_eq!((w.title.as_str(), w.who.as_str(), w.whose(500), w.place(3_000)), ("Лекция", "MIT", Ours, 101_000));
        assert_eq!(play(&mut w, 3..1101, "Лекция", 101, 1200), []);
        let end = video("Лекция", 1200, 1200, false);
        assert_eq!(w.tick(1_103_000, Some(&end)), Step::Go, "только что договорили");
        assert_eq!(w.tick(1_109_000, Some(&end)), Step::Rest(true));
        assert_eq!(whose(&w, &[1_101, 1_105]), [Ours, Nobody], "после конца говорит уже не оно");
        assert_eq!(w.tick(1_146_000, Some(&end)), Step::Over("end"));
        // Закрыли вкладку.
        assert_eq!(w.tick(1_109_000, None), Step::Rest(true));
    }

    #[test]
    fn a_pause_is_not_the_end() {
        let mut w = Watch::default();
        play(&mut w, 0..61, "Лекция", 0, 1200);
        let stop = video("Лекция", 60, 1200, false);
        assert_eq!(w.tick(62_000, Some(&stop)), Step::Go);
        // Паузу нажали на шестидесятой секунде, а не когда мы её заметили; перемотка на паузе этого не меняет.
        w.tick(63_000, Some(&video("Лекция", 55, 1200, false)));
        assert_eq!(whose(&w, &[59, 60, 61]), [Ours, Nobody, Nobody]);
        assert_eq!(w.tick(245_000, Some(&stop)), Step::Rest(false));
        assert_eq!(w.tick(300_000, Some(&video("Лекция", 61, 1200, true))), Step::Go, "включили снова");
        assert_eq!((w.place(301_000), w.place(20_000)), (62_000, 20_000), "место в видео, а не время");
        assert_eq!(whose(&w, &[298, 299, 300]), [Nobody, Ours, Ours], "на секунду раньше, чем заметили");
        assert_eq!(w.tick(961_000, Some(&stop)), Step::Over("quiet"));
    }

    #[test]
    fn a_player_that_says_nothing() {
        let mut w = Watch::default();
        w.spoke(5_000);
        assert_eq!((w.tick(60_000, None), w.tick(190_000, None), w.tick(906_000, None)), (Step::Go, Step::Rest(false), Step::Over("quiet")));
        assert_eq!((w.place(8_000), w.whose(8_000)), (8_000, Ours));
        // Посреди вебинара показали ролик — это не повод ни назвать конспект его именем, ни закончить.
        assert_eq!(play(&mut w, 10..60, "Ролик", 0, 90), []);
        assert_eq!((w.tick(110_000, None), w.title.as_str(), w.whose(61_000)), (Step::Go, "", Ours));
    }

    #[test]
    fn the_next_video_starts_before_its_title() {
        let mut w = Watch::default();
        play(&mut w, 0..80, "Первая", 0, 82);
        w.tick(82_500, Some(&video("Первая", 82, 82, false)));
        // Название приходит через две секунды после звука, а место поначалу ещё от прошлого видео.
        w.tick(85_000, Some(&video("Вторая", 82, 82, true)));
        assert_eq!(whose(&w, &[81, 84, 85]), [Ours, Nobody, Alien]);
        w.tick(86_000, Some(&video("Вторая", 3, 700, true)));
        assert_eq!(whose(&w, &[81, 82, 83, 84, 85]), [Ours, Nobody, Alien, Alien, Alien]);
        assert_eq!((w.whose(82_500), w.whose(82_700)), (Nobody, Alien), "первое слово слышно чуть раньше, чем видео началось");
        assert_eq!(play(&mut w, 87..160, "Вторая", 4, 700), [(97, Step::Rest(true)), (128, Step::Next)], "прежний готов, как только разобрано его последнее слово");
        assert_eq!((w.title.as_str(), w.place(83_000), w.place(100_000)), ("Вторая", 0, 17_000));
        assert_eq!((w.whose(82_500), w.whose(82_700), w.place(82_700)), (Nobody, Ours, 0));
        assert_eq!(whose(&w, &[81, 82, 83, 200]), [Nobody, Nobody, Ours, Ours]);
        // Слова делятся ровно на границе, даже если их услышали одним куском.
        let mut w = Watch::default();
        play(&mut w, 0..80, "Первая", 0, 80);
        w.tick(82_000, Some(&video("Вторая", 2, 700, true)));
        let said: Vec<(i64, String)> = [78_000, 79_500, 80_300, 81_000].iter().zip(["the", "end.", "How", "memory"]).map(|(at, w)| (*at, w.into())).collect();
        assert_eq!(w.split(&said), [(Ours, &said[..2]), (Alien, &said[2..])]);
    }

    #[test]
    fn ads_in_the_middle() {
        // У одной рекламы своё название, у другой — название видео, но своя длина; идут подряд.
        let mut w = Watch::default();
        play(&mut w, 0..100, "Лекция", 0, 2700);
        assert_eq!(play(&mut w, 101..121, "Реклама", 1, 20), []);
        assert_eq!(play(&mut w, 121..151, "Лекция", 1, 30), []);
        assert!(!w.alone());
        assert_eq!(whose(&w, &[99, 101, 119, 125]), [Ours, Nobody, Nobody, Alien], "первая реклама уж точно не следующая лекция");
        assert_eq!(play(&mut w, 151..170, "Лекция", 101, 2700), []);
        assert!(w.alone());
        assert_eq!(whose(&w, &[99, 101, 119, 125, 149, 151, 180]), [Ours, Nobody, Nobody, Nobody, Nobody, Ours, Ours]);
        assert_eq!((w.place(98_000), w.place(160_000)), (98_000, 110_000));
        // Паузу нажали посреди рекламы — это пауза, а не конец.
        assert_eq!(play(&mut w, 170..180, "Реклама", 0, 20), []);
        assert_eq!((w.tick(181_000, Some(&video("Реклама", 10, 20, false))), w.tick(300_000, Some(&video("Реклама", 10, 20, false)))), (Step::Go, Step::Go));
        assert_eq!(w.tick(400_000, Some(&video("Реклама", 10, 20, false))), Step::Rest(false));
        assert_eq!(play(&mut w, 400..410, "Реклама", 10, 20), []);
        assert_eq!(play(&mut w, 410..420, "Лекция", 120, 2700), []);
        assert_eq!(whose(&w, &[165, 175, 300, 405, 415]), [Ours, Nobody, Nobody, Nobody, Ours]);
        // Видео так и не вернулось.
        assert_eq!(play(&mut w, 420..610, "Клип", 0, 240)[0], (600, Step::Over("end")));
    }

    #[test]
    fn an_ad_before_the_video() {
        // Со своим названием, с названием видео и две подряд: как только пошло само видео, начинаем заново.
        for ads in [&["Реклама"][..], &["Лекция"], &["Реклама", "Ещё одна"]] {
            let (mut w, mut now) = (Watch::default(), 0);
            for ad in ads {
                assert_eq!(play(&mut w, now..now + 20, ad, 0, 20), []);
                now += 20;
            }
            assert_eq!(play(&mut w, now + 1..now + 100, "Лекция", 1, 1200), [(now + 1, Step::Anew)], "{ads:?}");
            assert_eq!((w.title.as_str(), whose(&w, &[now - 1, now, now + 50])), ("Лекция", vec![Nobody, Ours, Ours]));
            assert_eq!(w.whose(now * 1000 - 200), Nobody, "последнее слово рекламы");
            assert_eq!(w.place(now * 1000 + 50_000), 50_000);
        }
        // Включили не то и сразу другое.
        let mut w = Watch::default();
        play(&mut w, 0..30, "Не то", 0, 900);
        assert_eq!(play(&mut w, 30..100, "Лекция", 0, 1200), [(75, Step::Anew)]);
    }

    #[test]
    fn after_the_lecture() {
        let mut w = Watch::default();
        play(&mut w, 0..2700, "Первая", 0, 2700);
        assert_eq!(play(&mut w, 2700..5100, "Вторая", 0, 2400), [(2714, Step::Rest(true)), (2745, Step::Next)]);
        // Слух был занят диктовкой: пока конец прежней не разобран, следующая ждёт.
        let mut w = Watch::default();
        play(&mut w, 0..2400, "Первая", 0, 2400);
        assert_eq!((w.tick(2_400_000, Some(&video("Вторая", 0, 1200, true))), w.tick(2_460_000, Some(&video("Вторая", 60, 1200, true)))), (Step::Go, Step::Go));
        w.heard(2_400_000);
        assert_eq!(w.tick(2_461_000, Some(&video("Вторая", 61, 1200, true))), Step::Next);
        // Клип после лекции — уже не лекция; и музыка из другой программы тоже.
        for next in [video("Клип", 0, 200, true), Media { app: "spotify".into(), ..video("Песня", 0, 900, true) }] {
            let mut w = Watch::default();
            play(&mut w, 0..2400, "Лекция", 0, 2400);
            assert_eq!(w.tick(2_401_000, Some(&next)), Step::Go);
            assert_eq!(w.tick(2_490_000, Some(&next)), Step::Go, "ещё не всё разобрано, а перед следующей лекцией бывает реклама");
            w.heard(2_401_000);
            assert_eq!(w.tick(2_490_000, Some(&next)), Step::Rest(true));
            assert_eq!(w.tick(2_492_000, Some(&next)), Step::Over("end"), "{}", next.title);
        }
        // Реклама, а за ней следующая лекция.
        let mut w = Watch::default();
        play(&mut w, 0..2400, "Первая", 0, 2400);
        assert_eq!(play(&mut w, 2400..2460, "Реклама", 0, 60), [(2414, Step::Rest(true))]);
        assert_eq!(play(&mut w, 2460..2600, "Вторая", 0, 2400), [(2474, Step::Rest(true)), (2505, Step::Next)]);
        assert_eq!(whose(&w, &[2399, 2430, 2459, 2460]), [Nobody, Nobody, Nobody, Ours]);
        assert_eq!(w.whose(2_459_800), Nobody, "последнее слово рекламы");
        // Короткие уроки идут друг за другом.
        let mut w = Watch::default();
        play(&mut w, 0..300, "Урок 1", 0, 300);
        assert_eq!(play(&mut w, 300..400, "Урок 2", 0, 240), [(314, Step::Rest(true)), (345, Step::Next)]);
    }

    #[test]
    fn other_voices() {
        // Вкладку закрыли и заговорили по телефону: в конспекте этого нет, и он всё равно кончается.
        let mut w = Watch::default();
        play(&mut w, 0..101, "Лекция", 0, 1200);
        assert_eq!((w.tick(100_000, None), w.whose(99_000), w.whose(101_000)), (Step::Go, Ours, Nobody));
        assert_eq!((w.tick(109_000, None), w.tick(146_000, None)), (Step::Rest(true), Step::Over("end")));
        // Лекция на паузе, а в другой программе играет песня: ждём дольше, чем одну рекламу.
        let mut w = Watch::default();
        play(&mut w, 0..100, "Лекция", 0, 1200);
        w.tick(100_000, Some(&video("Лекция", 100, 1200, false)));
        let song = Media { app: "Spotify.exe".into(), ..video("Песня", 0, 200, true) };
        assert_eq!((w.tick(110_000, Some(&song)), w.whose(111_000)), (Step::Go, Alien));
        assert_eq!(w.tick(200_000, Some(&song)), Step::Go);
        assert_eq!(w.tick(210_000, Some(&video("Лекция", 101, 1200, true))), Step::Go);
        assert_eq!(whose(&w, &[111, 205, 212]), [Nobody, Nobody, Ours]);
        // Музыка в своей программе конспекту имени не даёт.
        let mut w = Watch::default();
        w.tick(1_000, Some(&song));
        assert_eq!((w.title.as_str(), w.whose(2_000)), ("", Ours));
        w.tick(5_000, Some(&video("Лекция", 0, 1200, true)));
        assert_eq!(w.title, "Лекция");
    }

    #[test]
    fn a_title_that_changes() {
        let mut w = Watch::default();
        play(&mut w, 0..100, "Лекция", 0, 1200);
        assert_eq!(play(&mut w, 100..200, "(1) Лекция", 100, 1200), []);
        assert!(w.alone() && whose(&w, &[50, 150]) == [Ours, Ours] && w.title == "Лекция");
        assert_eq!(w.tick(200_000, Some(&video("(2) Лекция", 200, 1200, false))), Step::Go);
        assert_eq!(whose(&w, &[199, 201]), [Ours, Nobody]);
    }

    #[test]
    fn speed_and_seeking() {
        let mut w = Watch::default();
        let fast = |at: u64| Media { speed: 1.5, ..video("Лекция", at, 3600, true) };
        for t in 0..200 {
            w.tick(t * 2_000, Some(&fast(t as u64 * 3)));
        }
        assert_eq!((w.place(10_000), w.place(300_000), w.legs.len()), (15_000, 450_000, 1));
        // Перемотали — дальше другое место, и слова до и после не склеиваются.
        w.tick(400_000, Some(&fast(60)));
        assert_eq!((w.place(398_000), w.place(402_000)), (597_000, 63_000));
        let said: Vec<(i64, String)> = [399_000, 400_500].iter().map(|at| (*at, "слово".into())).collect();
        assert_eq!(w.split(&said), [(Ours, &said[..1]), (Ours, &said[1..])]);
        // Вернули обычную скорость.
        w.tick(410_000, Some(&video("Лекция", 75, 3600, true)));
        assert_eq!((w.place(405_000), w.place(420_000)), (67_500, 85_000));
    }

    #[test]
    fn nobody_speaks() {
        let mut w = Watch::default();
        let film = |now: i64| video("Рыбки", now as u64 / 1000, 36_000, true);
        for (now, step) in [(5_000, Step::Go), (599_000, Step::Go), (600_000, Step::Over("quiet"))] {
            assert_eq!(w.tick(now, Some(&film(now))), step);
        }
        w.spoke(17_999_500);
        assert_eq!(w.tick(18_000_000, Some(&film(18_000_000))), Step::Over("long"));
    }
}
