//! Одно место, прочитанное несколькими способами: какие строки верные и какими способами смотреть на него дальше.
//! Способов много, а читать всеми каждый раз — долго. Поэтому сначала место читается всеми, а потом — самым коротким
//! набором, который видит не меньше; время от времени и при сомнении — снова всеми.
use crate::lexicon::{shared, Lexicon};
use crate::live::{tidy, Line};
use std::collections::{HashMap, VecDeque};

/// Насколько строка похожа на речь (больше — лучше, ноль и меньше — каша).
pub type Worth<'a> = &'a dyn Fn(&str) -> i64;

/// Лежат ли строки на одном и том же месте.
fn over(a: &Line, b: &Line) -> bool {
    let tall = (a.y + a.h).min(b.y + b.h) - a.y.max(b.y);
    let wide = (a.x + a.w).min(b.x + b.w) - a.x.max(b.x);
    tall > 0.35 * a.h.min(b.h) && wide > 0.12 * a.w.min(b.w)
}

/// По одной лучшей строке на каждое место, сверху вниз. Половинки одной строки, прочитанные порознь, — снова вместе.
pub fn best(readings: &[Vec<Line>], worth: Worth) -> Vec<Line> {
    let mut all: Vec<(i64, &Line)> = readings.iter().flatten().map(|l| (worth(&l.text), l)).filter(|(w, _)| *w > 0).collect();
    all.sort_by_key(|(w, _)| -w);
    let mut taken: Vec<Line> = Vec::new();
    for (_, line) in all {
        if !taken.iter().any(|t| over(t, line)) {
            taken.push(line.clone());
        }
    }
    taken.sort_by(|a, b| (a.y + a.h / 2.0).total_cmp(&(b.y + b.h / 2.0)));
    let mut rows: Vec<Vec<Line>> = Vec::new();
    for line in taken {
        let same = |row: &Vec<Line>| {
            let last = &row[row.len() - 1];
            (last.y + last.h).min(line.y + line.h) - last.y.max(line.y) > 0.5 * last.h.min(line.h)
        };
        match rows.last_mut() {
            Some(row) if same(row) => row.push(line),
            _ => rows.push(vec![line]),
        }
    }
    let mut out: Vec<Line> = Vec::new();
    for mut row in rows {
        row.sort_by(|a, b| a.x.total_cmp(&b.x));
        let from = out.len();
        for line in row {
            match out[from..].last_mut() {
                Some(prev) if line.x - (prev.x + prev.w) < 1.3 * prev.h.max(line.h) => {
                    let (right, bottom) = ((prev.x + prev.w).max(line.x + line.w), (prev.y + prev.h).max(line.y + line.h));
                    prev.text = format!("{} {}", prev.text, line.text);
                    prev.y = prev.y.min(line.y);
                    (prev.w, prev.h) = (right - prev.x, bottom - prev.y);
                }
                _ => out.push(line),
            }
        }
    }
    out
}

fn letters(lines: &[Line]) -> i64 {
    lines.iter().map(|l| l.text.chars().filter(|c| c.is_alphabetic()).count() as i64).sum()
}

/// Чего-то не хватает: одно из прочтений длиннее выбранного на том же месте («… gone. have to» вместо «… gone. We have to»)
/// или там есть слова, а из выбранного на этом месте — ничего: вся строка вышла кашей.
fn lost(lines: &[Line], readings: &[Vec<Line>], worth: Worth) -> bool {
    let count = |t: &str| t.chars().filter(|c| c.is_alphanumeric()).count();
    let speech = |l: &Line| l.text.split_whitespace().any(|w| count(w) > 2 && worth(w) > 2);
    readings.iter().flatten().any(|other| {
        let mut here = lines.iter().filter(|mine| over(mine, other)).peekable();
        if here.peek().is_none() { speech(other) } else { here.any(|mine| count(&other.text) > count(&mine.text) + 1) }
    })
}

/// Доля букв, сложившихся в слова: 1 — прочитано чисто, 0 и меньше — каша или пусто.
pub fn clear(lines: &[Line], worth: Worth) -> f32 {
    lines.iter().map(|l| worth(&l.text)).sum::<i64>() as f32 / letters(lines).max(1) as f32
}

pub struct Eyes {
    ways: usize,
    /// Последние прочтения всеми способами.
    past: VecDeque<Vec<Vec<Line>>>,
    now: Vec<usize>,
    /// Сколько прочтений осталось до следующего взгляда всеми способами.
    left: u32,
    blank: u32,
}

/// Столько раз подряд хватает короткого набора.
const TRUST: u32 = 24;
const KEEP: usize = 4;

impl Eyes {
    pub fn new(ways: usize) -> Eyes {
        Eyes { ways, past: VecDeque::new(), now: (0..ways).collect(), left: 0, blank: 0 }
    }

    /// Прочитать место: `read` читает одним способом. Вернёт лучшие строки.
    pub fn look(&mut self, mut read: impl FnMut(usize) -> Vec<Line>, worth: Worth) -> Vec<Line> {
        let mut all: Vec<Vec<Line>> = vec![Vec::new(); self.ways];
        let plan = if self.left == 0 { (0..self.ways).collect() } else { self.now.clone() };
        plan.iter().for_each(|i| all[*i] = read(*i));
        let mut lines = best(&all, worth);
        if plan.len() < self.ways {
            // Пусто бывает и между репликами, поэтому на пустое всеми способами смотрим через раз из шести.
            self.blank = if lines.is_empty() { self.blank + 1 } else { 0 };
            if !(self.blank > 0 && self.blank % 6 == 0) && (lines.is_empty() || (clear(&lines, worth) > 0.8 && !lost(&lines, &all, worth))) {
                self.left -= u32::from(!lines.is_empty());
                return lines;
            }
            (0..self.ways).filter(|i| !plan.contains(i)).for_each(|i| all[i] = read(i));
            lines = best(&all, worth);
        }
        if !lines.is_empty() {
            self.learn(all, worth);
        }
        lines
    }

    /// Самый короткий набор способов, который на последних прочтениях видел почти столько же, сколько все вместе.
    /// В нём всегда хотя бы два: они проверяют друг друга, а какой из них чаще прав — видно по их собственным очкам.
    fn learn(&mut self, all: Vec<Vec<Line>>, worth: Worth) {
        self.past.push_back(all);
        if self.past.len() > KEEP {
            self.past.pop_front();
        }
        let sees = |set: u32| -> i64 {
            self.past
                .iter()
                .map(|all| {
                    let part: Vec<Vec<Line>> = all.iter().enumerate().filter(|(i, _)| set >> i & 1 == 1).map(|(_, r)| r.clone()).collect();
                    best(&part, worth).iter().map(|l| worth(&l.text)).sum::<i64>()
                })
                .sum()
        };
        let most = sees((1 << self.ways) - 1);
        let alone: Vec<i64> = (0..self.ways).map(|i| sees(1 << i)).collect();
        let good = (1u32..1 << self.ways)
            .filter(|set| set.count_ones() as usize >= self.ways.min(2))
            .map(|set| (set.count_ones(), -sees(set), -(0..self.ways).filter(|i| set >> i & 1 == 1).map(|i| alone[i]).sum::<i64>(), set))
            .filter(|(_, seen, ..)| -seen * 100 >= most * 97)
            .min();
        let set = good.map_or((1 << self.ways) - 1, |(.., set)| set);
        self.now = (0..self.ways).filter(|i| set >> i & 1 == 1).collect();
        // Первые прочтения — все полные: по одному судить рано.
        self.left = if self.past.len() < 2 { 0 } else { TRUST };
    }

    /// Какими способами смотрим сейчас — для журнала.
    pub fn now(&self) -> &[usize] {
        &self.now
    }
}

/// Своя ли латиница распознавателю этого языка: у русского она чужая.
fn latin(lang: &str) -> bool {
    !["ru", "uk", "be", "bg", "mk", "el", "ja", "zh", "ko", "ar"].iter().any(|l| lang.starts_with(l)) && !lang.contains("Cyrl")
}

/// Насколько прочитанное распознавателем этого языка похоже на правду. Русский читает английские слова похожими русскими
/// буквами («more» — «тоге»), и по самим словам этого не видно. Поэтому чужая латиница весит меньше, а сплошь английские
/// слова у английского — больше.
pub fn score(lang: &str, text: &str) -> i64 {
    let all = 4 * crate::ocr_score(text);
    if !latin(lang) {
        let alien = text.split_whitespace().filter(|w| w.contains(|c: char| c.is_ascii_alphabetic())).map(crate::ocr_score);
        return all - alien.filter(|s| *s > 0).sum::<i64>();
    }
    let [known, alike, other] = if lang.starts_with("en") { shared().english(text) } else { [0; 3] };
    all + if known * 3 > (alike + other) * 7 { known } else { 0 }
}

/// Английский текст, где русский распознаватель написал часть слов русскими буквами, — снова английскими.
/// Сомнительное («на YouTube») не трогаем.
pub fn native(text: &str) -> String {
    let [known, alike, other] = shared().english(text);
    if alike > 0 && known > 9 && known > 2 * (alike + other) { shared().native(text) } else { text.to_string() }
}

/// Сколько букв в чистых строках (рябь картинки не в счёт): в английских словах, в их русских двойниках и в остальных.
fn english(lines: &[Line]) -> [i64; 3] {
    let clean = |l: &&Line| crate::ocr_score(&shared().native(&l.text)) * 10 >= 8 * letters(std::slice::from_ref(*l)).max(4);
    let mut sum = [0; 3];
    lines.iter().filter(clean).for_each(|l| (0..3).zip(shared().english(&l.text)).for_each(|(i, n)| sum[i] += n));
    sum
}

/// Словарь — для английского текста, каким бы языком его ни читали: на русской Windows английского распознавателя
/// может и не быть, а английский умеет прочитать и немецкие субтитры.
fn words(lang: &str, [known, _, other]: [i64; 3]) -> Option<&'static Lexicon> {
    let yes = if lang.starts_with("en") { known + other < 40 || known * 3 >= other } else { known > other };
    yes.then(shared)
}

fn fix(lines: &mut [Line], words: Option<&Lexicon>) {
    lines.iter_mut().for_each(|l| l.text = words.map_or_else(|| tidy(&l.text), |w| w.mend(&w.native(&tidy(&l.text)))));
}

/// Что прочитано на месте.
#[derive(Clone, Debug, Default)]
pub struct Seen {
    pub lines: Vec<Line>,
    /// Язык распознавания («en-US»).
    pub lang: String,
    /// Насколько чисто: 1 — одни слова, 0 — каша.
    pub clear: f32,
}

/// Читает одно и то же место много раз: каким языком (их в Windows бывает несколько) и какими способами.
/// Сам распознаватель — снаружи, поэтому всё это проверяется без Windows.
pub struct Judge {
    langs: Vec<String>,
    score: Vec<i64>,
    /// Сколько раз выбирали язык; после трёх он закреплён, пока читается.
    chosen: u32,
    bad: u32,
    eyes: Eyes,
    /// Для каждого языка: сколько в прочитанном английского (см. `english`).
    known: Vec<[i64; 3]>,
}

impl Judge {
    /// `ways` — сколько есть способов посмотреть; первые два — самые полезные, по ним выбирается язык.
    pub fn new(langs: Vec<String>, ways: usize) -> Judge {
        Judge { score: vec![0; langs.len()], known: vec![[0; 3]; langs.len()], langs, chosen: 0, bad: 0, eyes: Eyes::new(ways) }
    }

    /// `see(язык, способ)` — прочитать одним способом.
    pub fn read(&mut self, mut see: impl FnMut(usize, usize) -> Vec<Line>) -> Seen {
        if self.langs.is_empty() {
            return Seen::default();
        }
        let mut done: HashMap<(usize, usize), Vec<Line>> = HashMap::new();
        if self.chosen < 3 {
            let scores: Vec<i64> = (0..self.langs.len())
                .map(|l| (0..2).map(|way| done.entry((l, way)).or_insert_with(|| see(l, way)).iter().map(|x| score(&self.langs[l], &x.text)).sum::<i64>()).max().unwrap_or(0))
                .collect();
            if scores.iter().any(|s| *s > 0) {
                self.score.iter_mut().zip(&scores).for_each(|(all, s)| *all += s);
                self.chosen += 1;
            }
        }
        let lang = self.lang();
        done.iter().filter(|((l, _), _)| *l == lang).for_each(|(_, lines)| hear(&mut self.known[lang], lines));
        let words = words(&self.langs[lang], self.known[lang]);
        let worth = |text: &str| words.map_or_else(|| crate::ocr_score(text), |w| w.worth(text));
        let known = &mut self.known[lang];
        let lines = self.eyes.look(
            |way| {
                let mut lines = done.remove(&(lang, way)).unwrap_or_else(|| {
                    let lines = see(lang, way);
                    hear(known, &lines);
                    lines
                });
                fix(&mut lines, words);
                lines
            },
            &worth,
        );
        let clear = clear(&lines, &worth).clamp(0.0, 1.0);
        // Сплошная каша несколько раз подряд — язык на этом месте сменился: выбираем заново.
        self.bad = if !lines.is_empty() && clear < 0.25 { self.bad + 1 } else { 0 };
        if self.bad > 3 && self.langs.len() > 1 {
            self.score.iter_mut().for_each(|s| *s = 0);
            self.known.iter_mut().for_each(|k| *k = [0; 3]);
            (self.chosen, self.bad, self.eyes) = (0, 0, Eyes::new(self.eyes.ways));
        }
        Seen { lines, lang: self.langs[lang].clone(), clear }
    }

    /// Один снимок, а не слежение: следующим способом — пока два прочтения не сойдутся и не станет чисто.
    pub fn once(&self, mut see: impl FnMut(usize, usize) -> Vec<Line>) -> Seen {
        let (ways, started) = (self.eyes.ways, std::time::Instant::now());
        let (mut lang, mut from) = (0, 0);
        let mut all: Vec<Vec<Line>> = Vec::new();
        // Язык — тот, на котором больше похожего на слова; пусто на всех — смотрим следующим способом.
        while all.iter().all(Vec::is_empty) && from < ways && !self.langs.is_empty() {
            let mut tried: Vec<Vec<Line>> = (0..self.langs.len()).map(|l| see(l, from)).collect();
            let sum = |l: usize| tried[l].iter().map(|x| score(&self.langs[l], &x.text)).sum::<i64>();
            lang = (0..tried.len()).rev().max_by_key(|l| sum(*l)).unwrap_or(0);
            all = vec![tried.swap_remove(lang)];
            from += 1;
        }
        let words = self.langs.get(lang).and_then(|l| words(l, all.first().map_or([0; 3], |lines| english(lines))));
        let worth = |text: &str| words.map_or_else(|| crate::ocr_score(text), |w| w.worth(text));
        all.iter_mut().for_each(|lines| fix(lines, words));
        let mut lines = best(&all, &worth);
        for way in from..ways {
            // Одному прочтению верить нельзя: пропавшую строку сам распознаватель не замечает.
            let agree = all.iter().filter(|r| letters(r) * 10 >= letters(&lines) * 9).count() > 1;
            let done = agree && clear(&lines, &worth) > 0.93 && !lost(&lines, &all, &worth);
            // Страница во весь экран читается долго, а человек ждёт: перечитывать её всеми способами незачем.
            if !lines.is_empty() && (done || started.elapsed().as_millis() > 900) {
                break;
            }
            let mut next = see(lang, way);
            fix(&mut next, words);
            all.push(next);
            lines = best(&all, &worth);
        }
        Seen { clear: clear(&lines, &worth).clamp(0.0, 1.0), lines, lang: self.langs.get(lang).cloned().unwrap_or_default() }
    }

    /// Какими способами смотрим.
    pub fn ways(&self) -> &[usize] {
        self.eyes.now()
    }

    /// Каким языком читаем. При равных очках — первый: языки пользователя стоят впереди.
    pub fn lang(&self) -> usize {
        (0..self.langs.len()).rev().max_by_key(|l| self.score[*l]).unwrap_or(0)
    }

    /// Привести строки, прочитанные этим языком в другом месте, к тому же виду, что и на своём.
    pub fn fix(&self, lines: &mut [Line]) {
        let lang = self.lang();
        fix(lines, self.langs.get(lang).and_then(|l| words(l, self.known[lang])));
    }
}

/// Запомнить, сколько английского в прочитанном; старое постепенно забывается — на том же месте может пойти другой фильм.
fn hear(known: &mut [i64; 3], lines: &[Line]) {
    known.iter_mut().zip(english(lines)).for_each(|(all, n)| *all += n);
    if known.iter().sum::<i64>() > 400 {
        known.iter_mut().for_each(|n| *n /= 2);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(text: &str, x: f32, y: f32, w: f32) -> Line {
        Line { text: text.into(), x, y, w, h: 20.0 }
    }

    /// Для тестов слова — всё, что из одних букв и длиннее одной; остальное — каша.
    fn worth(text: &str) -> i64 {
        text.split(' ').map(|w| if w.len() > 1 && w.chars().all(|c| c.is_alphabetic() || ".?!,'".contains(c)) { w.len() as i64 } else { -(w.len() as i64) }).sum()
    }

    fn texts(lines: &[Line]) -> Vec<&str> {
        lines.iter().map(|l| l.text.as_str()).collect()
    }

    #[test]
    fn best_line_on_each_place() {
        // Один способ верно прочитал верхнюю строку, другой — нижнюю.
        let a = vec![line("What are you doing here?", 100.0, 0.0, 300.0), line("Th1s pl@ce i$ not s4fe", 90.0, 30.0, 320.0)];
        let b = vec![line("Wh4t ar3 y0u d0ing", 102.0, 2.0, 280.0), line("This place is not safe", 91.0, 31.0, 318.0), line("$%#1", 0.0, 80.0, 40.0)];
        assert_eq!(texts(&best(&[a.clone(), b.clone()], &worth)), ["What are you doing here?", "This place is not safe"]);
        assert_eq!(texts(&best(&[b, a], &worth)), ["What are you doing here?", "This place is not safe"]);
        assert!(best(&[], &worth).is_empty() && best(&[vec![line("$ 1", 0.0, 0.0, 9.0)]], &worth).is_empty());
    }

    #[test]
    fn halves_of_one_line_meet() {
        let a = vec![line("you doing here?", 160.0, 1.0, 150.0)];
        let b = vec![line("What are", 60.0, 0.0, 90.0)];
        let met = best(&[a, b], &worth);
        assert_eq!(texts(&met), ["What are you doing here?"]);
        assert_eq!((met[0].x, met[0].w), (60.0, 250.0));
        // Далеко друг от друга — разные надписи: колонки меню, счётчики.
        assert_eq!(texts(&best(&[vec![line("Play", 0.0, 0.0, 60.0), line("Quit", 400.0, 0.0, 60.0)]], &worth)), ["Play", "Quit"]);
    }

    #[test]
    fn short_list_after_a_few_looks() {
        let mut eyes = Eyes::new(4);
        let mut counts = Vec::new();
        for n in 0..40 {
            let mut asked = 0;
            let text = format!("Reply number {}", ["one", "two", "three"][n % 3]);
            // Второй способ видит всё, первый — кашу, остальные — ничего.
            let lines = eyes.look(|way| { asked += 1; match way { 0 => vec![line("R3ply n", 0.0, 0.0, 90.0)], 1 => vec![line(&text, 0.0, 0.0, 200.0)], _ => vec![] } }, &worth);
            assert_eq!(texts(&lines), [text.as_str()]);
            counts.push(asked);
        }
        assert_eq!(&counts[..3], &[4, 4, 2], "два полных взгляда, потом двумя способами: они проверяют друг друга");
        assert!(eyes.now().contains(&1) && eyes.now().len() == 2);
        assert_eq!(counts.iter().filter(|c| **c == 4).count(), 3, "и изредка снова всеми: {counts:?}");
    }

    #[test]
    fn lost_word_is_noticed() {
        // Второй способ потерял слово, но остальное прочитал чисто; первый его видит, хоть и со слипшимся соседом.
        let full = "The bridge is gone. We have to find";
        let mut eyes = Eyes::new(3);
        let mut asked = 0;
        let mut see = |text: &'static str| {
            let lines = eyes.look(|way| { asked += 1; vec![line([text.replace("We have", "W3have"), text.replace("We ", ""), text.into()][way].as_str(), 0.0, 0.0, 300.0)] }, &worth);
            texts(&lines).join("|")
        };
        assert_eq!(see(full), full);
        assert_eq!(see(full), full);
        assert_eq!(see(full), full, "и коротким набором слово на месте");
    }

    #[test]
    fn language_of_the_place() {
        let mut judge = Judge::new(vec!["ru".into(), "en-US".into()], 3);
        let mut asked = HashMap::new();
        let mut see = |lang: usize, way: usize| {
            *asked.entry((lang, way)).or_insert(0) += 1;
            match (lang, way) {
                (0, _) => vec![line("Wпо tоld уоu thаt", 0.0, 0.0, 200.0)],       // русский распознаватель на английском тексте
                (1, 0) => vec![line("Who told you that?", 0.0, 0.0, 200.0)],
                _ => vec![],
            }
        };
        for _ in 0..10 {
            let seen = judge.read(&mut see);
            assert_eq!((texts(&seen.lines), seen.lang.as_str()), (vec!["Who told you that?"], "en-US"));
            assert!(seen.clear > 0.9);
        }
        assert_eq!(asked[&(0, 0)], 3, "лишний язык больше не читаем");
        assert_eq!(asked[&(1, 0)], 10);
        assert!(Judge::new(vec![], 3).read(|_, _| vec![]).lines.is_empty());
    }

    #[test]
    fn english_is_not_russian() {
        // Настоящие прочтения: русский распознаватель Windows пишет «more» и «you» русскими буквами.
        let pairs = [
            ("Show тоге", "Show more"),
            ("Туре here to search", "Type here to search"),
            ("gaming and community streams оп Vk", "gaming and community streams on VK"),
            ("lf уои meant something e]se tied to", "If you meant something else tied to"),
            ("Who told you that?", "Who told you that?"),
            ("Уои аге ту тап!", "You are my man!"),
            ("Yennefer of Vengerberg", "Yennefer of Vengerberg"),
        ];
        for langs in [["ru", "en-US"], ["en-US", "ru"]] {
            for (ru, en) in pairs {
                let see = |lang: usize, _: usize| vec![line(if langs[lang] == "ru" { ru } else { en }, 0.0, 0.0, 300.0)];
                let names = || langs.iter().map(|l| l.to_string()).collect();
                let seen = Judge::new(names(), 3).once(see);
                assert_eq!((texts(&seen.lines), seen.lang.as_str()), (vec![en], "en-US"));
                let seen = Judge::new(names(), 3).read(see);
                assert_eq!((texts(&seen.lines), seen.lang.as_str()), (vec![en], "en-US"));
            }
            // А русский текст — русским: английский видит в нём похожие латинские буквы.
            for (ru, en) in [("Кто тебе это сказал?", "KTO Te6e 3TO cKa3an?"), ("Мы не успеем до рассвета", "Mbl He ycneeM paccBeTa"), ("рус", "py")] {
                let see = |lang: usize, _: usize| vec![line(if langs[lang] == "ru" { ru } else { en }, 0.0, 0.0, 300.0)];
                let seen = Judge::new(langs.iter().map(|l| l.to_string()).collect(), 3).read(see);
                assert_eq!((texts(&seen.lines), seen.lang.as_str()), (vec![ru], "ru"));
            }
        }
    }

    #[test]
    fn one_language_for_everything() {
        // Английского распознавателя нет: русский читает и английский, а словарь возвращает буквы на место.
        let mut judge = Judge::new(vec!["ru".into()], 3);
        let mut say = |text: &str| judge.read(|_, _| vec![line(text, 0.0, 0.0, 300.0)]).lines.iter().map(|l| l.text.clone()).collect::<Vec<_>>().join("|");
        assert_eq!(say("Who told уои that?"), "Who told you that?");
        assert_eq!(say("No тоге."), "No more.", "что здесь английский, уже понятно");
        assert_eq!(say("Уои аге ту тап!"), "You are my man!");
        let mut judge = Judge::new(vec!["ru".into()], 3);
        assert_eq!(judge.read(|_, _| vec![line("Who tоld you that?", 0.0, 0.0, 300.0)]).lines[0].text, "Who told you that?", "русская «о» внутри английского слова");
        let mut judge = Judge::new(vec!["ru".into()], 3);
        let mut say = |text: &str| judge.read(|_, _| vec![line(text, 0.0, 0.0, 300.0)]).lines.iter().map(|l| l.text.clone()).collect::<Vec<_>>().join("|");
        for text in ["Вот тот кот", "На том берегу ни огонька", "Он не был там"] {
            assert_eq!(say(text), text);
        }
        assert_eq!(Judge::new(vec!["ru".into()], 3).once(|_, _| vec![line("Show тоге", 0.0, 0.0, 90.0)]).lines[0].text, "Show more");
        // Весь экран текстом: двойники — только в явно английском.
        assert_eq!(native("Туре here to search, then Show тоге"), "Type here to search, then Show more");
        for text in ["на YouTube", "Смотреть на YouTube", "Вот тот кот", "Who told you that?"] {
            assert_eq!(native(text), text);
        }
        // Есть только английский, а субтитры немецкие: словарь их не выбрасывает.
        let mut judge = Judge::new(vec!["en-US".into()], 3);
        let text = "Ich habe keine Ahnung, was du damit meinst.";
        for _ in 0..6 {
            assert_eq!(texts(&judge.read(|_, _| vec![line(text, 0.0, 0.0, 300.0)]).lines), [text]);
        }
        // Немецкий и английский: каждому своё.
        let mut judge = Judge::new(vec!["de-DE".into(), "en-US".into()], 3);
        assert_eq!(judge.read(|lang, _| vec![line([text, "Ich habe keine Ahnung, was du damit meinst."][lang], 0.0, 0.0, 300.0)]).lang, "de-DE");
        let mut judge = Judge::new(vec!["de-DE".into(), "en-US".into()], 3);
        assert_eq!(judge.read(|_, _| vec![line("The bridge is gone.", 0.0, 0.0, 300.0)]).lang, "en-US");
    }

    #[test]
    fn one_picture_needs_few_looks() {
        let judge = Judge::new(vec!["ru".into(), "en-US".into()], 4);
        // Обычный текст: по разу на язык, ещё один взгляд для верности — и всё.
        let mut asked = 0;
        let seen = judge.once(|lang, _| { asked += 1; vec![line(["Wпо tоld уоu", "Who told you that?"][lang], 0.0, 0.0, 200.0)] });
        assert_eq!((texts(&seen.lines), seen.lang.as_str(), asked), (vec!["Who told you that?"], "en-US", 3));
        // Целая строка вышла кашей: чисто прочитанной второй мало.
        let (top, bottom) = ("What are you doing here?", "This place isn't safe at night!");
        let seen = judge.once(|_, way| vec![line(["What areyouVdoing here?", "Wh@t @re d0ing", top, top][way], 0.0, 0.0, 200.0), line(bottom, 0.0, 30.0, 220.0)]);
        assert_eq!(texts(&seen.lines), [top, bottom]);
        // Поверх картинки: первым способом пусто, вторым — каша, третьим — чисто.
        let mut asked = Vec::new();
        let seen = judge.once(|lang, way| {
            asked.push((lang, way));
            match (lang, way) { (1, 1) => vec![line("Wh0 tQLd yXU that", 0.0, 0.0, 200.0)], (1, 2) => vec![line("Who told you that?", 0.0, 0.0, 200.0)], _ => vec![] }
        });
        assert_eq!(texts(&seen.lines), ["Who told you that?"]);
        assert_eq!(asked, [(0, 0), (1, 0), (0, 1), (1, 1), (1, 2)], "каша на том же месте тоже говорит, сколько там букв");
        // Текста нет совсем.
        let seen = judge.once(|_, _| vec![]);
        assert!(seen.lines.is_empty() && Judge::new(vec![], 4).once(|_, _| vec![]).lines.is_empty());
    }

    #[test]
    fn looks_again_when_it_gets_worse() {
        let mut eyes = Eyes::new(3);
        let see = |light: bool| move |way: usize| if way == usize::from(!light) { vec![line("Good morning", 0.0, 0.0, 200.0)] } else { vec![line("G00d", 0.0, 0.0, 60.0)] };
        (0..3).for_each(|_| assert_eq!(eyes.look(see(true), &worth).len(), 1));
        assert!(eyes.now().contains(&0) && eyes.now().len() == 2);
        // Буквы стали тёмными: прежний способ видит кашу, вместо него находится другой.
        let mut seen = 0;
        for _ in 0..12 {
            seen += eyes.look(see(false), &worth).len();
        }
        assert!(seen >= 7, "{seen}");
        assert!(eyes.now().contains(&1));
        // Пусто — это просто пауза между репликами.
        let mut asked = 0;
        (0..5).for_each(|_| assert!(eyes.look(|_| { asked += 1; vec![] }, &worth).is_empty()));
        assert!(asked <= 5 * eyes.now().len(), "{asked}");
    }
}
