//! Перевод на слух: из потока звука — договорённые предложения и то, что говорят прямо сейчас.
//! В диктовке фразы кончаются паузами (voice.rs), а в кино под речью музыка, и ведущий говорит без остановки. Поэтому здесь судит сама
//! модель: она ставит точки и знает время каждого слова. Громкость только подсказывает, когда её спросить. Решения — здесь, звук — в hear.rs.
use crate::voice::{Heard, Phrases, RATE};

/// Как часто спрашивать слух, в секундах.
struct Pace {
    /// Первый раз — когда наговорили столько: по обрывку модель гадает. Дальше — на каждый такой шаг.
    first: f32,
    step: f32,
    /// Замолчали на столько — спросить сразу, не дожидаясь шага. Последнее слово ещё под вопросом — спросить ещё раз вот через столько.
    hush: f32,
    again: f32,
    /// Одна музыка — во столько раз реже.
    noise: f32,
    /// Точки всё нет — резать по запятой или по самому широкому промежутку.
    tired: f32,
    /// Больше за один раз не слушать.
    most: f32,
    /// Столько звука ждёт очереди — слух не успевает: оставить только последние `keep`.
    behind: f32,
    keep: f32,
}

/// Субтитрам каждое слово нужно сразу.
const QUICK: Pace = Pace { first: 1.4, step: 0.8, hush: 0.35, again: 0.24, noise: 2.0, tired: 9.0, most: f32::MAX, behind: 20.0, keep: 8.0 };
/// Конспекту спешить некуда: большой кусок модель понимает точнее, а процессору это вчетверо легче. И терять слова нельзя.
const CALM: Pace = Pace { first: 14.0, step: 14.0, hush: 1.6, again: 1.0, noise: 1.0, tired: 18.0, most: 24.0, behind: 300.0, keep: 240.0 };
/// Всё, что громче, — звук, дБ: в кино шёпот идёт сразу за взрывом, и терять его нельзя.
const KEEP: f32 = -70.0;
/// После последнего слова тихо столько мс — договорили: с точкой сразу, без точки могли задуматься на полуслове.
const DOT: i64 = 340;
const THOUGHT: i64 = 700;
/// Столько звука оставляем перед словом, с которого начнётся следующий кусок, мс.
const LEAD: i64 = 120;

/// Что показать.
#[derive(Clone, Debug, PartialEq)]
pub enum Said {
    /// Договорили: этот текст уже не изменится.
    Done(String),
    /// Ещё говорят: пока вот это. Пусто — ничего не разобрать.
    Now(String),
}

pub struct Captions {
    pace: Pace,
    sound: Phrases,
    /// Сколько отсчётов пришло с самого начала, вместе с тишиной, — это и есть время.
    came: usize,
    /// Сколько отсчётов слушают прямо сейчас.
    asked: Option<usize>,
    /// Сколько отсчётов уже слышали, что в них было и когда кончилось последнее слово, мс.
    heard: usize,
    open: String,
    end: i64,
    full: bool,
    /// Сколько тишины после этих слов кончает фразу, мс.
    rest: i64,
    /// Столько раз подряд не разобрали ни слова: музыка или шум.
    noise: u32,
    /// Слова того, что ещё не договорено, и того, что договорили последним, — когда сказано каждое, мс от начала.
    open_words: Vec<(i64, String)>,
    done_words: Vec<(i64, String)>,
}

impl Default for Captions {
    fn default() -> Self {
        Self::at_pace(QUICK)
    }
}

impl Captions {
    /// Для конспекта: не спеша, большими кусками.
    pub fn calm() -> Self {
        Self::at_pace(CALM)
    }

    fn at_pace(pace: Pace) -> Self {
        let sound = Phrases::new(pace.hush, f32::MAX).keeping(KEEP);
        Self { pace, sound, came: 0, asked: None, heard: 0, open: String::new(), end: 0, full: false, rest: THOUGHT, noise: 0, open_words: Vec::new(), done_words: Vec::new() }
    }

    /// Сколько уже слушаем, мс.
    pub fn now(&self) -> i64 {
        millis(self.came)
    }

    /// До какого времени всё уже разобрано, мс. Обрывок короче слова разбирать незачем: он может лежать до следующего звука.
    pub fn heard_until(&self) -> i64 {
        millis(self.came - if self.asked.is_some() { self.sound.held() } else { self.sound.open().map_or(0, <[f32]>::len) })
    }

    /// Последнее `Said::Done` по словам: когда сказано каждое, мс от начала.
    pub fn done_words(&self) -> &[(i64, String)] {
        &self.done_words
    }

    /// Новый звук. Ответ — фраза, которая кончилась сама: после услышанного молчат.
    pub fn push(&mut self, sound: &[f32]) -> Option<Said> {
        self.came += sound.len();
        self.sound.push(sound);
        let len = self.sound.open().map_or(0, <[f32]>::len);
        if self.asked.is_some() || self.open.is_empty() || !self.full || millis(len) < self.end + self.rest || !self.sound.silent_after(self.heard - RATE / 5) {
            return None;
        }
        self.drop_until(self.end + LEAD);
        Some(self.close())
    }

    /// Что послушать сейчас. Ответ вернуть в `answer`; пока его нет, новой работы не будет.
    pub fn ask(&mut self) -> Option<Vec<f32>> {
        let samples = |secs: f32| (secs * RATE as f32) as usize;
        // Слух не успевает (медленный ПК, долгая диктовка) — догнать: старое уже не нужно.
        if self.asked.is_none() && self.sound.open().is_some_and(|s| s.len() > samples(self.pace.behind)) {
            self.sound.skip(samples(self.pace.behind - self.pace.keep));
            (self.heard, self.full) = (0, false);
            self.open.clear();
            self.open_words.clear();
        }
        let open = self.sound.open()?;
        let hushed = self.sound.hushed();
        let wait = match self.heard {
            0 => self.pace.first,
            _ if hushed.is_some() && !self.open.is_empty() && !self.full => self.pace.again,
            _ => self.pace.step,
        } * if self.noise > 4 { self.pace.noise } else { 1.0 };
        let grown = open.len() >= self.heard + samples(wait);
        let paused = hushed.is_some_and(|len| self.heard < len);
        if self.asked.is_some() || !grown && !paused {
            return None;
        }
        let len = open.len().min(samples(self.pace.most));
        self.asked = Some(len);
        Some(open[..len].to_vec())
    }

    /// Ответ слуха на последнее `ask`.
    pub fn answer(&mut self, heard: &Heard) -> Vec<Said> {
        let Some(len) = self.asked.take() else { return Vec::new() };
        let all = millis(len);
        let start = millis(self.came - self.sound.held());
        let words: Vec<&str> = heard.words.iter().map(|w| w.2.as_str()).collect();
        let text = |words: &[&str]| Some(words.join(" ")).filter(|t| speech(t)).unwrap_or_default();
        // Только что слова были, а теперь модель не слышит ничего — верить тому, что было.
        if words.is_empty() && !self.open.is_empty() {
            self.heard = len;
            self.drop_until(self.end + LEAD);
            return vec![self.close()];
        }
        let (mut done, mut cut) = settled(heard, all, (self.pace.tired * 1000.0) as i64);
        // Больше за раз не слушаем, а резать негде: слова только в конце куска. Начать с них, иначе этот кусок спрашивали бы вечно.
        if cut == 0 && len >= (self.pace.most * RATE as f32) as usize {
            (done, cut) = match heard.words.first().map_or(0, |w| w.0 - LEAD) {
                late if late > 3000 => (0, late),
                _ => (words.len(), all),
            };
        }
        self.rest = heard.words.last().map_or(THOUGHT, |w| rest(&w.2));
        (self.heard, self.full) = (len, heard.full(len));
        self.end = heard.end() - cut;
        self.open = text(&words[done..]);
        self.open_words = heard.words[done..].iter().map(|w| (start + w.0, w.2.clone())).collect();
        self.noise = if words.is_empty() { self.noise + 1 } else { 0 };
        self.drop_until(cut);
        let mut out = Vec::new();
        if done > 0 {
            self.done_words = heard.words[..done].iter().map(|w| (start + w.0, w.2.clone())).collect();
            out.push(Said::Done(text(&words[..done])));
        }
        if done < words.len() || done == 0 {
            // Последнее слово могли не договорить, а точку модель ставит и просто потому, что звук кончился.
            let sure = text(&words[done..words.len() - (!self.full && done < words.len()) as usize]);
            out.push(Said::Now(sure.trim_end_matches(['.', ',']).to_string()));
        }
        out
    }

    /// Ждать больше нечего: всё сказанное договорено.
    fn close(&mut self) -> Said {
        self.done_words = std::mem::take(&mut self.open_words);
        Said::Done(std::mem::take(&mut self.open))
    }

    /// Ответа не будет: спросить потом ещё раз.
    pub fn again(&mut self) {
        self.asked = None;
    }

    /// Больше слушать не будем: всё, что ещё не договорено, — кусками, какие слух берёт за раз. Первый кусок начинается в `now()` минус их длина.
    pub fn finish(&mut self) -> Vec<Vec<f32>> {
        self.asked = None;
        let most = (self.pace.most.min(60.0) * RATE as f32) as usize;
        self.sound.open().map_or(Vec::new(), |s| s.chunks(most).map(<[f32]>::to_vec).collect())
    }

    fn drop_until(&mut self, ms: i64) {
        self.heard -= self.sound.skip(ms.max(0) as usize * RATE / 1000).min(self.heard);
    }
}

fn millis(samples: usize) -> i64 {
    (samples * 1000 / RATE) as i64
}

/// Что из услышанного уже договорено: сколько слов и до какого места звук больше не нужен, мс.
fn settled(heard: &Heard, all: i64, tired: i64) -> (usize, i64) {
    let w = &heard.words;
    // Ни слова за две секунды — это не речь, второй раз слушать незачем.
    let Some(last) = w.last() else { return (0, if all > 2000 { all - 500 } else { 0 }) };
    if all - heard.end() >= rest(&last.2) {
        return (w.len(), heard.end() + LEAD);
    }
    let gap = |i: usize| w[i].0 - w[i - 1].1;
    let cut = |i: usize| (i, ((w[i - 1].1 + w[i].0) / 2).max(w[i].0 - LEAD));
    // Последняя точка, после которой уже говорят дальше.
    if let Some(i) = (1..w.len()).rev().find(|&i| ends(&w[i - 1].2, &w[i].2)) {
        return cut(i);
    }
    if all < tired {
        return (0, 0);
    }
    let middle = |i: &usize| (all * 3 / 10..all * 17 / 20).contains(&w[*i].0);
    (1..w.len()).filter(middle).max_by_key(|&i| gap(i) + if w[i - 1].2.ends_with([',', ';', ':', '—']) { 400 } else { 0 }).map_or((0, 0), cut)
}

/// Сколько тишины после этого слова кончает фразу. За числом обычно идёт ещё что-то («150 copies»), а точку модель ставит и потому,
/// что кончился звук.
fn rest(word: &str) -> i64 {
    if ends(word, "") && !word.contains(|c: char| c.is_ascii_digit()) { DOT } else { THOUGHT }
}

/// Кончилось ли предложение на этом слове: «Mr. Smith» и «U.S. Army» — нет.
fn ends(word: &str, next: &str) -> bool {
    const TITLES: &str = " mr mrs ms dr st jr sr vs no prof gen sgt capt lt col ";
    let core = word.trim_end_matches(['"', '”', '’', '\'', ')']);
    let Some(start) = core.strip_suffix(['.', '!', '?', '…']) else { return false };
    let low = start.trim_start_matches(['"', '“', '‘', '\'', '(']).to_lowercase();
    let short = core.ends_with('.') && (TITLES.contains(&format!(" {low} ")) || low.contains('.') || low.chars().count() == 1 && low != "i");
    !short && !next.starts_with(char::is_lowercase)
}

/// По-английски ли это: хотя бы половина букв — в знакомых английских словах.
pub fn english(text: &str) -> bool {
    let [known, twins, other] = crate::lexicon::shared().english(text);
    known > 0 && known >= twins + other
}

/// Услышанное целиком — или пусто, если это не слова.
pub fn words(text: &str) -> String {
    if speech(text) { text.trim().into() } else { String::new() }
}

/// Слова ли это. Из музыки и вздохов модель иногда слышит одно «Mm» или «Uh».
fn speech(text: &str) -> bool {
    const SOUNDS: &str = " mm mmm mhm hmm hm uh um ah eh oh huh ha э м мм ммм хм а о у ";
    text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).any(|w| !SOUNDS.contains(&format!(" {} ", w.to_lowercase())))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heard(words: &[(i64, i64, &str)]) -> Heard {
        Heard { text: String::new(), words: words.iter().map(|w| (w.0, w.1, w.2.to_string())).collect(), ..Default::default() }
    }

    /// Когда начали говорить последнее договорённое.
    fn done_at(c: &Captions) -> i64 {
        c.done_words()[0].0
    }

    /// Тон — «голос», почти ноль — тишина между фразами.
    fn sound(secs: f32, volume: f32) -> Vec<f32> {
        (0..(secs * RATE as f32) as usize).map(|i| (i as f32 * 0.12).sin() * volume).collect()
    }

    fn feed(c: &mut Captions, secs: f32, volume: f32) -> Option<Said> {
        let mut said = None;
        for piece in sound(secs, volume).chunks(640) {
            said = said.or(c.push(piece));
        }
        said
    }

    #[test]
    fn a_sentence_is_done_when_the_next_one_begins() {
        let mut c = Captions::default();
        feed(&mut c, 3.0, 0.2);
        assert_eq!(c.ask().unwrap().len(), 3 * RATE);
        assert!(c.ask().is_none(), "пока слушают, новой работы нет");
        let said = c.answer(&heard(&[(100, 500, "I"), (500, 900, "know."), (1200, 1600, "What"), (1600, 2100, "about"), (2700, 2980, "yo")]));
        assert_eq!(said, [Said::Done("I know.".into()), Said::Now("What about".into())]);
        // Звук первого предложения больше не нужен: осталось то, что после него.
        feed(&mut c, 0.9, 0.2);
        let left = c.ask().unwrap().len() as f32 / RATE as f32;
        assert!((left - 2.82).abs() < 0.05, "{left}");
    }

    #[test]
    fn a_phrase_ends_with_silence() {
        let mut c = Captions::default();
        feed(&mut c, 1.3, 0.2);
        feed(&mut c, 0.3, 0.0);
        c.ask().unwrap();
        assert_eq!(c.answer(&heard(&[(100, 500, "Come"), (500, 900, "on,"), (900, 1300, "let's")])), [Said::Now("Come on, let's".into())]);
        // Без точки ждём дольше: могли задуматься. Ничего нового не слышно — спрашивать модель ещё раз незачем.
        assert_eq!(feed(&mut c, 0.3, 0.0), None);
        assert_eq!(feed(&mut c, 0.6, 0.0), Some(Said::Done("Come on, let's".into())));
        assert_eq!(feed(&mut c, 2.0, 0.0), None);
        assert!(c.ask().is_none(), "тишину не слушают");
    }

    #[test]
    fn a_number_is_not_the_end_yet() {
        let said = heard(&[(1500, 1900, "between"), (1920, 2500, "1:50.")]);
        assert_eq!(settled(&said, 2900, 9000), (0, 0), "«one hundred and fifty copies» ещё говорят");
        assert_eq!(settled(&said, 3200, 9000), (2, 2500 + LEAD), "а здесь уже замолчали");
        assert_eq!(settled(&heard(&[(1500, 1900, "see"), (1920, 2200, "you.")]), 2600, 9000).0, 2, "после слова хватает короткой паузы");
    }

    #[test]
    fn a_pause_is_asked_about_at_once() {
        let mut c = Captions::default();
        feed(&mut c, 1.5, 0.2);
        c.ask().unwrap();
        c.answer(&heard(&[(100, 500, "Wait"), (1200, 1500, "fo")]));
        assert!(c.ask().is_none());
        feed(&mut c, 0.2, 0.2);
        assert!(c.ask().is_none(), "нового мало");
        feed(&mut c, 0.4, 0.0);
        assert!(c.ask().is_some(), "замолчали — слушаем сразу");
        assert_eq!(c.answer(&heard(&[(100, 500, "Wait"), (1200, 1500, "for"), (1500, 1650, "me.")])), [Said::Done("Wait for me.".into())]);
    }

    #[test]
    fn endless_speech_is_cut_at_a_comma() {
        let words: Vec<(i64, i64, String)> = (0..30).map(|i| (i * 330, i * 330 + 300, if i == 14 { "so,".into() } else { "word".into() })).collect();
        assert_eq!(settled(&Heard { words, ..Default::default() }, 10_000, 9000), (15, 15 * 330 - LEAD.min(15)));
    }

    #[test]
    fn music_is_not_listened_to_twice() {
        let mut c = Captions::default();
        for _ in 0..4 {
            feed(&mut c, 3.0, 0.2);
            c.ask().unwrap();
            assert_eq!(c.answer(&heard(&[])), [Said::Now(String::new())]);
            assert!(c.sound.open().map_or(0, <[f32]>::len) <= RATE / 2 + 640, "услышанная музыка не копится");
        }
        // Слова были, а на том же звуке модель вдруг молчит — слова не пропадают.
        feed(&mut c, 1.7, 0.2);
        c.ask().unwrap();
        assert_eq!(c.answer(&heard(&[(1500, 1700, "Hold"), (1700, 1900, "on")])), [Said::Now("Hold on".into())]);
        feed(&mut c, 1.7, 0.2);
        c.ask().unwrap();
        assert_eq!(c.answer(&heard(&[])), [Said::Done("Hold on".into())]);
    }

    #[test]
    fn what_ends_a_sentence() {
        for (word, next, yes) in [("done.", "Then", true), ("you?", "No", true), ("Mr.", "Smith", false), ("U.S.", "Army", false), ("J.", "Smith", false), ("dr.", "House", false), ("up.", "and", false), ("go!”", "He", true), ("so,", "Then", false), ("I.", "You", true)] {
            assert_eq!(ends(word, next), yes, "{word} {next}");
        }
    }

    #[test]
    fn only_english_is_shown() {
        for text in ["Many people don't think about them as dinosaurs", "Welcome back to Stormwind, guys.", "Dunlap broadsides were made", "No."] {
            assert!(english(text), "{text}");
        }
        for text in ["Многие люди не думают об этом", "Ich habe das nicht gewusst, aber es ist schön", "Je ne sais pas ce que vous voulez dire", "No creo que podamos hacerlo hoy", "Ma ei tea, mida sa mõtled"] {
            assert!(!english(text), "{text}");
        }
    }

    #[test]
    fn a_slow_pc_catches_up() {
        let mut c = Captions::default();
        feed(&mut c, 1.5, 0.2);
        assert!(c.ask().is_some());
        feed(&mut c, 40.0, 0.2);
        c.again();
        assert!(c.ask().unwrap().len() <= 30 * RATE);
        feed(&mut c, 1.0, 0.2);
        c.again();
        assert!(c.ask().unwrap().len() <= 22 * RATE);
    }

    #[test]
    fn notes_are_not_in_a_hurry() {
        let mut c = Captions::calm();
        feed(&mut c, 2.0, 0.0);
        feed(&mut c, 12.0, 0.2);
        feed(&mut c, 0.6, 0.0);
        assert!(c.ask().is_none(), "короткая пауза — ещё не повод");
        feed(&mut c, 2.0, 0.2);
        assert_eq!(c.ask().unwrap().len(), 15 * RATE, "тишина в начале не нужна: от неё остаётся 0,4 с");
        assert_eq!(c.heard_until(), 1600, "до первого слова — тишина");
        // Предложение кончилось на четвёртой секунде куска, а кусок начался через 1,6 с после начала.
        let said = c.answer(&heard(&[(500, 900, "Hello"), (1000, 4000, "there."), (4600, 5000, "Now"), (14_400, 14_800, "listen")]));
        assert_eq!(said, [Said::Done("Hello there.".into()), Said::Now("Now".into())], "последнее слово могли не договорить");
        assert_eq!((done_at(&c), c.now()), (1600 + 500, 16_600));
        // Замолчали надолго — договорено и остальное, со своим временем.
        feed(&mut c, 1.0, 0.0);
        assert!(c.ask().is_none());
        feed(&mut c, 0.8, 0.0);
        c.ask().unwrap();
        c.answer(&heard(&[(120, 500, "Now"), (9900, 10_300, "listen.")]));
        assert_eq!(done_at(&c), 1600 + 4600, "{}", done_at(&c));
        assert_eq!(c.heard_until(), c.now(), "всё договорено");
    }

    #[test]
    fn a_long_talk_goes_piece_by_piece() {
        let mut c = Captions::calm();
        feed(&mut c, 100.0, 0.2);
        assert_eq!(c.ask().unwrap().len(), 24 * RATE);
        // Слова только в самом конце куска: резать негде, но дальше идти надо.
        assert_eq!(c.answer(&heard(&[(23_200, 23_600, "at"), (23_620, 23_960, "last")])), [Said::Now("at".into())]);
        assert_eq!(c.ask().unwrap().len(), 24 * RATE);
        assert_eq!(c.answer(&heard(&[(120, 520, "At"), (540, 900, "last.")])), [Said::Done("At last.".into())]);
        assert_eq!(done_at(&c), 23_200);
        // Закончили посреди слова: остаток — тоже кусками.
        assert_eq!(c.finish().iter().map(Vec::len).collect::<Vec<_>>(), [24 * RATE, 24 * RATE, 24 * RATE, (100_000 - 23_080 - 900 - 120) * 16 - 72 * RATE]);
        // Слух занят другим: четыре последние минуты не пропадают.
        let mut c = Captions::calm();
        feed(&mut c, 290.0, 0.2);
        assert!(c.ask().is_some());
        feed(&mut c, 20.0, 0.2);
        c.again();
        c.ask();
        assert!(c.sound.held() / RATE >= 239);
    }

    #[test]
    fn sighs_are_not_words() {
        assert!(!speech("Mm-hmm.") && !speech("Uh, uh") && !speech("...") && !speech(""));
        assert!(speech("Oh no") && speech("I") && speech("24") && speech("Да"));
    }
}
