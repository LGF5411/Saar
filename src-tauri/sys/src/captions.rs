//! Перевод на слух: из потока звука — договорённые предложения и то, что говорят прямо сейчас.
//! В диктовке фразы кончаются паузами (voice.rs), а в кино под речью музыка, и ведущий говорит без остановки. Поэтому здесь судит сама
//! модель: она ставит точки и знает время каждого слова. Громкость только подсказывает, когда её спросить. Решения — здесь, звук — в hear.rs.
use crate::voice::{Heard, Phrases, RATE};

/// Первый раз слушаем, когда наговорили столько секунд: по обрывку модель гадает. Дальше — на каждый такой шаг.
const FIRST: f32 = 1.4;
const STEP: f32 = 0.8;
/// Замолчали на столько — спросить сразу, не дожидаясь шага. Последнее слово ещё под вопросом — спросить ещё раз вот через столько.
const HUSH: f32 = 0.35;
const AGAIN: f32 = 0.24;
/// Всё, что громче, — звук, дБ: в кино шёпот идёт сразу за взрывом, и терять его нельзя.
const KEEP: f32 = -70.0;
/// После последнего слова тихо столько мс — договорили: с точкой сразу, без точки могли задуматься на полуслове.
const DOT: i64 = 340;
const THOUGHT: i64 = 700;
/// Точки всё нет — резать по запятой или по самому широкому промежутку, мс.
const TIRED: i64 = 9000;
/// Столько секунд звука ждёт очереди — слух не успевает.
const BEHIND: usize = 20;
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
    sound: Phrases,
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
}

impl Default for Captions {
    fn default() -> Self {
        Self { sound: Phrases::new(HUSH, f32::MAX).keeping(KEEP), asked: None, heard: 0, open: String::new(), end: 0, full: false, rest: THOUGHT, noise: 0 }
    }
}

impl Captions {
    /// Новый звук. Ответ — фраза, которая кончилась сама: после услышанного молчат.
    pub fn push(&mut self, sound: &[f32]) -> Option<Said> {
        self.sound.push(sound);
        let len = self.sound.open().map_or(0, <[f32]>::len);
        if self.asked.is_some() || self.open.is_empty() || !self.full || millis(len) < self.end + self.rest || !self.sound.silent_after(self.heard - RATE / 5) {
            return None;
        }
        self.drop_until(self.end + LEAD);
        Some(Said::Done(std::mem::take(&mut self.open)))
    }

    /// Что послушать сейчас. Ответ вернуть в `answer`; пока его нет, новой работы не будет.
    pub fn ask(&mut self) -> Option<Vec<f32>> {
        // Слух не успевает (медленный ПК, долгая диктовка) — догнать: старое уже не нужно.
        if self.asked.is_none() && self.sound.open().is_some_and(|s| s.len() > BEHIND * RATE) {
            self.sound.skip((BEHIND - 8) * RATE);
            (self.heard, self.full) = (0, false);
            self.open.clear();
        }
        let open = self.sound.open()?;
        let hushed = self.sound.hushed();
        let wait = match self.heard {
            0 => FIRST,
            _ if hushed.is_some() && !self.open.is_empty() && !self.full => AGAIN,
            _ => STEP,
        } * if self.noise > 4 { 2.0 } else { 1.0 };      // одна музыка — слушаем вдвое реже
        let grown = open.len() >= self.heard + (wait * RATE as f32) as usize;
        let paused = hushed.is_some_and(|len| self.heard < len);
        if self.asked.is_some() || !grown && !paused {
            return None;
        }
        self.asked = Some(open.len());
        Some(open.to_vec())
    }

    /// Ответ слуха на последнее `ask`.
    pub fn answer(&mut self, heard: &Heard) -> Vec<Said> {
        let Some(len) = self.asked.take() else { return Vec::new() };
        let all = millis(len);
        let words: Vec<&str> = heard.words.iter().map(|w| w.2.as_str()).collect();
        let text = |words: &[&str]| Some(words.join(" ")).filter(|t| speech(t)).unwrap_or_default();
        // Только что слова были, а теперь модель не слышит ничего — верить тому, что было.
        if words.is_empty() && !self.open.is_empty() {
            self.heard = len;
            self.drop_until(self.end + LEAD);
            return vec![Said::Done(std::mem::take(&mut self.open))];
        }
        let (done, cut) = settled(heard, all);
        self.rest = heard.words.last().map_or(THOUGHT, |w| rest(&w.2));
        (self.heard, self.full) = (len, heard.full(len));
        self.end = heard.end() - cut;
        self.open = text(&words[done..]);
        self.noise = if words.is_empty() { self.noise + 1 } else { 0 };
        self.drop_until(cut);
        let mut out = Vec::new();
        if done > 0 {
            out.push(Said::Done(text(&words[..done])));
        }
        if done < words.len() || done == 0 {
            // Последнее слово могли не договорить, а точку модель ставит и просто потому, что звук кончился.
            let sure = text(&words[done..words.len() - (!self.full && done < words.len()) as usize]);
            out.push(Said::Now(sure.trim_end_matches(['.', ',']).to_string()));
        }
        out
    }

    /// Ответа не будет: спросить потом ещё раз.
    pub fn again(&mut self) {
        self.asked = None;
    }

    fn drop_until(&mut self, ms: i64) {
        self.heard -= self.sound.skip(ms.max(0) as usize * RATE / 1000).min(self.heard);
    }
}

fn millis(samples: usize) -> i64 {
    (samples * 1000 / RATE) as i64
}

/// Что из услышанного уже договорено: сколько слов и до какого места звук больше не нужен, мс.
fn settled(heard: &Heard, all: i64) -> (usize, i64) {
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
    if all < TIRED {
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

/// Слова ли это. Из музыки и вздохов модель иногда слышит одно «Mm» или «Uh».
fn speech(text: &str) -> bool {
    const SOUNDS: &str = " mm mmm mhm hmm hm uh um ah eh oh huh ha э м мм ммм хм а о у ";
    text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).any(|w| !SOUNDS.contains(&format!(" {} ", w.to_lowercase())))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heard(words: &[(i64, i64, &str)]) -> Heard {
        Heard { text: String::new(), words: words.iter().map(|w| (w.0, w.1, w.2.to_string())).collect(), ms: 0 }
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
        assert_eq!(settled(&said, 2900), (0, 0), "«one hundred and fifty copies» ещё говорят");
        assert_eq!(settled(&said, 3200), (2, 2500 + LEAD), "а здесь уже замолчали");
        assert_eq!(settled(&heard(&[(1500, 1900, "see"), (1920, 2200, "you.")]), 2600).0, 2, "после слова хватает короткой паузы");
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
        assert_eq!(settled(&Heard { words, ..Default::default() }, 10_000), (15, 15 * 330 - LEAD.min(15)));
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
    fn sighs_are_not_words() {
        assert!(!speech("Mm-hmm.") && !speech("Uh, uh") && !speech("...") && !speech(""));
        assert!(speech("Oh no") && speech("I") && speech("24") && speech("Да"));
    }
}
