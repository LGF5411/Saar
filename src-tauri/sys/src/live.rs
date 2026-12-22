//! Живой перевод: текст с куска экрана — когда он сменился, что в нём одна фраза, а что — опечатки распознавания.
//! Снимок, распознавание и сам перевод — снаружи; здесь только решения, поэтому всё проверяется тестами без Windows.

/// Строка, как её прочитал распознаватель: текст и место на снимке.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// Распознаватель сам выравнивает наклон, и у короткой строки он ему чудится: место строки он называет на картинке, повёрнутой
/// вокруг середины на `angle` градусов. Вернуть точку на снимок — повернуть обратно (так делает и пример Microsoft).
pub fn upright(x: f32, y: f32, size: (u32, u32), angle: f64) -> (f32, f32) {
    let (cx, cy) = (size.0 as f32 / 2.0, size.1 as f32 / 2.0);
    let (sin, cos) = (angle.to_radians().sin() as f32, angle.to_radians().cos() as f32);
    let (dx, dy) = (x - cx, y - cy);
    (cx + dx * cos - dy * sin, cy + dx * sin + dy * cos)
}

impl Line {
    /// Размер шрифта. Рамка строки — по самим буквам: «or me» вдвое ниже, чем «Listen, boy», хотя шрифт один и тот же.
    pub fn size(&self) -> f32 {
        let tall = self.text.chars().any(|c| c.is_uppercase() || c.is_ascii_digit() || "bdfhijklt!?\"'’“”/()[]|й".contains(c));
        let deep = self.text.chars().any(|c| "gjpqyQ;()[]|/руфцщ".contains(c));
        self.h / (if tall { 0.72 } else { 0.52 } + if deep { 0.21 } else { 0.0 })
    }
}

/// Собрать строки в абзацы. Перенос посреди фразы — это одна фраза («…before I could say» + «a single word»):
/// по частям она переводится криво. Пункты меню, реплики с тире и имя говорящего остаются отдельными строками.
pub fn join(lines: &[Line]) -> String {
    // Строка продолжает ту, что прямо над ней, а не ту, что прочитана перед ней: рядом бывает другая колонка или окошко.
    let mut blocks: Vec<Vec<&Line>> = Vec::new();
    for line in lines.iter().filter(|l| !l.text.trim().is_empty()) {
        let below = |block: &Vec<&Line>| {
            let last = block[block.len() - 1];
            let common = (last.x + last.w).min(line.x + line.w) - last.x.max(line.x);
            line.y > last.y && line.y - (last.y + last.h) < 0.9 * last.size().max(line.size()) && common > 0.3 * last.w.min(line.w)
        };
        match blocks.iter().rposition(below) {
            Some(i) => blocks[i].push(line),
            None => blocks.push(vec![line]),
        }
    }
    blocks.iter().map(|block| paragraphs(block)).collect::<Vec<_>>().join("\n")
}

/// Строки одна под другой: где перенос посреди фразы, а где новая строка.
fn paragraphs(lines: &[&Line]) -> String {
    let wide = lines.iter().map(|l| l.w).fold(0.0, f32::max);
    let mut out = String::new();
    let mut prev: Option<&Line> = None;
    for line in lines {
        let text = line.text.trim();
        if let Some(prev) = prev {
            let (a, b) = (prev.size(), line.size());
            let alike = a.min(b) > 0.7 * a.max(b);
            let full = prev.w > 0.55 * wide;
            let own = text.starts_with(['-', '–', '—', '•', '*', '[', '♪', '>', '·']);
            if alike && full && !own {
                let cut = out.ends_with('-') && out.chars().rev().nth(1).is_some_and(char::is_alphabetic) && text.starts_with(char::is_lowercase);
                if cut {
                    out.pop(); // слово, разорванное переносом: exam- + ple
                } else {
                    out.push(' ');
                }
            } else {
                out.push('\n');
            }
        }
        out.push_str(text);
        prev = Some(line);
    }
    out
}

/// «We're out of time I» — это «time!»: восклицательный знак похож на палочку. В конце строки «I» бывает и настоящим
/// («I never thought I» + «would see…»), а в конце всего текста — почти никогда.
pub fn bang(text: &str) -> String {
    let said = text.strip_suffix(" I").filter(|s| s.contains(' ') && s.split_whitespace().last().is_some_and(|w| w.ends_with(char::is_alphabetic) && !BEFORE_I.contains(&w.to_lowercase().as_str())));
    said.map_or_else(|| text.to_string(), |said| format!("{said}!"))
}

/// После этих слов одинокое «I» в конце — и правда «я»: «So do I», «my friend and I», «…when I».
const BEFORE_I: [&str; 40] = [
    "am", "do", "did", "can", "will", "shall", "could", "should", "would", "have", "had", "was", "may", "might", "must", "and", "or", "nor", "but", "as", "than", "that", "what", "when", "where", "who", "why", "how",
    "if", "because", "so", "like", "think", "is", "it's", "while", "until", "before", "after", "thing",
];

/// Частые опечатки распознавания в английском: «l» вместо «I» («l'm», «lt's»), «|». И точка в «Mr.», «Dr.»:
/// переводчик принимает её за конец фразы. Текст с кириллицей не трогаем.
pub fn tidy(text: &str) -> String {
    if text.chars().any(|c| ('\u{0400}'..='\u{04FF}').contains(&c)) {
        return text.to_string();
    }
    let fix = |word: &str| -> String {
        // Знаки по краям слова остаются как были.
        let start = word.find(|c: char| c.is_alphanumeric() || c == '|').unwrap_or(word.len());
        let end = word.rfind(|c: char| c.is_alphanumeric() || c == '|').map(|i| i + word[i..].chars().next().map_or(1, char::len_utf8)).unwrap_or(start);
        let (head, core, tail) = (&word[..start], &word[start..end], &word[end..]);
        let plain = core.replace('’', "'");
        let better = match plain.as_str() {
            "l" | "|" => "I",
            "l'm" | "|'m" => "I'm",
            "l'll" | "|'ll" | "I'11" | "l'11" => "I'll",
            "l've" | "|'ve" => "I've",
            "l'd" | "|'d" => "I'd",
            "lt" => "It",
            "lt's" => "It's",
            "lts" => "Its",
            "lf" => "If",
            "ls" => "Is",
            "lsn't" => "Isn't",
            "ln" => "In",
            "Mr" | "Mrs" | "Ms" | "Dr" | "St" | "Prof" | "Sgt" | "Lt" | "Capt" | "vs" if tail.starts_with('.') => {
                return format!("{head}{core}{}", &tail[1..]);
            }
            "p.m" | "a.m" if tail.starts_with('.') => return format!("{head}{}{}", plain.replace('.', ""), &tail[1..]),
            _ => return word.to_string(),
        };
        format!("{head}{better}{tail}")
    };
    // Одинокий знак с края строки — обрывок рамки или фона, а не текст.
    let scrap = |word: &str| word.chars().count() == 1 && ")(]}{\\/_~^`=°¦,.'\"".contains(word);
    let clean = |line: &str| {
        let mut words: Vec<String> = line.split(' ').map(fix).collect();
        while words.len() > 1 && scrap(&words[0]) {
            words.remove(0);
        }
        while words.len() > 1 && scrap(&words[words.len() - 1]) {
            words.pop();
        }
        // «Hold the line I Reinforcements…» — тоже «line!»: после «I» слово с заглавной не стоит.
        for i in (1..words.len().saturating_sub(1)).rev() {
            let (before, after) = (&words[i - 1], &words[i + 1]);
            let mut next = after.chars();
            let new = next.next().is_some_and(char::is_uppercase) && next.next().is_some_and(char::is_lowercase);
            if words[i] == "I" && new && before.starts_with(char::is_lowercase) && before.ends_with(char::is_alphanumeric) {
                words[i - 1].push('!');
                words.remove(i);
            }
        }
        words.join(" ")
    };
    text.split('\n').map(clean).collect::<Vec<_>>().join("\n")
}

/// Буквы и цифры без регистра; похожие на вид (l, I, 1, |; O, 0) — одинаковые: распознаватель путает их от раза к разу.
fn plain(text: &str) -> Vec<char> {
    text.chars()
        .filter(|c| c.is_alphanumeric() || *c == '|')
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'l' | '1' | '|' => 'i',
            '0' => 'o',
            c => c,
        })
        .collect()
}

/// Сколько правок между строками, но не больше `most` (дальше считать незачем).
fn edits(a: &[char], b: &[char], most: usize) -> usize {
    if a.len().abs_diff(b.len()) > most {
        return most + 1;
    }
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut last = row[0];
        row[0] = i + 1;
        let mut least = row[0];
        for (j, cb) in b.iter().enumerate() {
            let next = (last + usize::from(ca != cb)).min(row[j] + 1).min(row[j + 1] + 1);
            last = std::mem::replace(&mut row[j + 1], next);
            least = least.min(next);
        }
        if least > most {
            return most + 1;
        }
    }
    row[b.len()]
}

/// Тот же ли это текст, только прочитанный чуть иначе. Числа должны совпасть: «осталось 40» и «осталось 39» — разное.
pub fn same(a: &str, b: &str) -> bool {
    let digits = |t: &str| t.split(|c: char| !c.is_ascii_digit()).filter(|n| !n.is_empty()).map(str::to_string).collect::<Vec<_>>();
    let (pa, pb) = (plain(a), plain(b));
    if pa == pb {
        return true;
    }
    if digits(a) != digits(b) {
        return false;
    }
    let most = pa.len().max(pb.len()) / 14;
    most > 0 && edits(&pa, &pb, most) <= most
}

/// Сколько правок нужно, чтобы найти `part` где-нибудь внутри `whole`.
fn inside(part: &[char], whole: &[char]) -> usize {
    let mut row = vec![0usize; whole.len() + 1];
    for (i, cp) in part.iter().enumerate() {
        let mut last = row[0];
        row[0] = i + 1;
        for (j, cw) in whole.iter().enumerate() {
            let next = (last + usize::from(cp != cw)).min(row[j] + 1).min(row[j + 1] + 1);
            last = std::mem::replace(&mut row[j + 1], next);
        }
    }
    row.into_iter().min().unwrap_or(0)
}

/// Чем новое прочтение приходится показанному тексту.
#[derive(PartialEq, Debug)]
enum Kin {
    /// Совсем другой текст.
    Other,
    /// Похожий: либо то же место прочитано иначе, либо почти такая же реплика.
    Near,
    /// Только кусок показанного: остальное не прочиталось.
    Part,
    /// Показанное и ещё начало, которого раньше не было видно.
    Whole,
}

fn kin(shown: &str, next: &str) -> Kin {
    let (a, b) = (plain(shown), plain(next));
    if a.len() < 3 || b.len() < 3 {
        return Kin::Other;
    }
    if b.len() < a.len() && inside(&b, &a) <= b.len() / 10 {
        return Kin::Part;
    }
    if a.len() < b.len() && inside(&a, &b) <= a.len() / 10 && !grows(shown, next) {
        return Kin::Whole;
    }
    let most = a.len().max(b.len()) * 34 / 100;
    if edits(&a, &b, most) <= most {
        Kin::Near
    } else {
        Kin::Other
    }
}

/// Продолжает ли `next` то, что уже было (в играх реплика печатается по буквам).
fn grows(old: &str, next: &str) -> bool {
    let (a, b) = (plain(old), plain(next));
    !a.is_empty() && b.len() > a.len() && edits(&a, &b[..a.len()], a.len() / 14 + 1) <= a.len() / 14 + 1
}

/// Тот же текст или его чуть подросшее продолжение: «Come clo» → «Come closer» — ещё печатается, а не прочитано иначе.
fn steady(old: &str, next: &str) -> bool {
    same(old, next) && !(plain(next).len() > plain(old).len() + 1 && grows(old, next))
}

/// Где кончается последняя законченная фраза (в байтах), если она есть.
fn finished(text: &str) -> usize {
    let mut end = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if matches!(c, '.' | '!' | '?' | '…' | '。' | '！' | '？') {
            // Кавычки и скобки после точки — ещё эта же фраза; за ней пробел или конец.
            let mut stop = i + c.len_utf8();
            while let Some((j, n)) = chars.peek().copied() {
                if matches!(n, '.' | '!' | '?' | '…' | '"' | '”' | '’' | '\'' | '»' | ')' | ']') {
                    stop = j + n.len_utf8();
                    chars.next();
                } else {
                    break;
                }
            }
            if chars.peek().map_or(true, |(_, n)| n.is_whitespace()) || matches!(c, '。' | '！' | '？') {
                end = stop;
            }
        }
    }
    end
}

#[derive(Clone, Debug, PartialEq)]
pub enum Say {
    /// Показать перевод этого текста.
    Text(String),
    /// Текст с экрана ушёл — убрать перевод.
    Clear,
}

/// Следит за местом: что уже показано и что появляется.
#[derive(Default)]
pub struct Watch {
    shown: String,
    /// Насколько чисто прочитано показанное (1 — всё слова, 0 — каша).
    clear: f32,
    seen: String,
    empty_at: Option<u64>,
    /// С каких пор место читается хуже, чем уже показано; с каких пор новая реплика не читается чисто.
    worse_at: Option<u64>,
    poor_at: Option<u64>,
    /// Реплика печатается по буквам: сколько ещё раз текст должен прочитаться тем же, чтобы поверить, что он допечатан.
    typing: u8,
}

/// Текста нет дольше этого — реплика кончилась (один пустой кадр бывает и посреди неё).
const GONE_MS: u64 = 600;
/// Столько не верим, что реплика сменилась на такую же, только прочитанную хуже; после пустого кадра — меньше.
const WORSE_MS: u64 = 1500;
const WORSE_AFTER_GAP_MS: u64 = 350;
/// Столько ждём, не прочитается ли новая реплика чище.
const POOR_MS: u64 = 700;

impl Watch {
    /// Прочитали место в момент `now` (мс), `clear` — насколько чисто. Что делать: показать новый текст, убрать прежний или ничего.
    pub fn read(&mut self, now: u64, text: &str, clear: f32) -> Option<Say> {
        let mut text = text.trim().to_string();
        if self.typing == 0 && !grows(&self.seen, &text) {
            text = bang(&text);
        }
        let text = text.as_str();
        if text.chars().filter(|c| c.is_alphabetic()).count() < 2 {
            self.seen.clear();
            self.typing = 0;
            if self.shown.is_empty() {
                return None;
            }
            if now - *self.empty_at.get_or_insert(now) < GONE_MS {
                return None;
            }
            *self = Watch::default();
            return Some(Say::Clear);
        }
        let gap = self.empty_at.take().is_some();
        if !self.shown.is_empty() && steady(&self.shown, text) {
            self.seen = text.to_string();
            self.clear = self.clear.max(clear);
            (self.worse_at, self.poor_at) = (None, None);
            return None;
        }
        let kin = if self.shown.is_empty() { Kin::Other } else { kin(&self.shown, text) };
        if kin == Kin::Part || (kin == Kin::Near && clear < self.clear - 0.03) {
            // То же самое, но прочитанное хуже: показанному верим больше. Держится долго — значит, и правда сменилось.
            let since = *self.worse_at.get_or_insert(if gap { now.saturating_sub(WORSE_MS - WORSE_AFTER_GAP_MS) } else { now });
            if now - since < WORSE_MS {
                self.seen = text.to_string();
                return None;
            }
        } else {
            self.worse_at = None;
        }
        if kin == Kin::Whole || (kin == Kin::Near && clear > self.clear + 0.03 && !grows(&self.shown, text)) {
            return self.show(text, clear); // та же реплика, прочитанная лучше
        }
        // Новая реплика читается плохо — вдруг через миг прочитается чище.
        if clear < 0.6 && now - *self.poor_at.get_or_insert(now) < POOR_MS {
            return None;
        }
        let more = grows(&self.seen, text);
        self.typing = if more { 2 } else { self.typing.saturating_sub(1) };
        let settled = steady(&self.seen, text) && self.typing == 0;
        let typed = more || self.typing > 0 || (!self.shown.is_empty() && grows(&self.shown, text));
        self.seen = text.to_string();
        let end = finished(text);
        // Появилась сразу целиком (субтитры) или уже не меняется — показываем; печатается по буквам — по законченным фразам.
        let ready = if settled || (!typed && end == text.len()) { text } else { &text[..end] };
        // Начало уже показанного — не новость: реплика допечатывается, а показана дальше.
        if ready.is_empty() || steady(&self.shown, ready) || (typed && grows(ready, &self.shown)) {
            return None;
        }
        let ready = ready.to_string();
        self.show(&ready, clear)
    }

    fn show(&mut self, text: &str, clear: f32) -> Option<Say> {
        (self.worse_at, self.poor_at) = (None, None);
        (self.shown, self.clear) = (text.to_string(), clear);
        Some(Say::Text(self.shown.clone()))
    }

    /// Ждём, пока текст допечатается, — смотреть чаще.
    pub fn busy(&self) -> bool {
        self.typing > 0 || self.empty_at.is_some() || self.worse_at.is_some() || self.poor_at.is_some() || (!self.seen.is_empty() && !steady(&self.shown, &self.seen))
    }
}

/// Отпечаток картинки: сетка средних яркостей. Совпал — на месте ничего не изменилось, распознавать незачем.
pub fn print_of(w: u32, h: u32, rgba: &[u8]) -> Vec<u8> {
    const COLS: usize = 48;
    const ROWS: usize = 20;
    let (w, h) = (w as usize, h as usize);
    if w == 0 || h == 0 || rgba.len() < w * h * 4 {
        return Vec::new();
    }
    let mut sum = vec![0u32; COLS * ROWS];
    let mut count = vec![0u32; COLS * ROWS];
    for y in 0..h {
        let row = y * ROWS / h * COLS;
        let line = &rgba[y * w * 4..(y + 1) * w * 4];
        for (x, p) in line.chunks_exact(4).enumerate() {
            let cell = row + x * COLS / w;
            sum[cell] += (p[0] as u32 * 3 + p[1] as u32 * 6 + p[2] as u32) / 10;
            count[cell] += 1;
        }
    }
    sum.iter().zip(&count).map(|(s, n)| (s / (*n).max(1)) as u8).collect()
}

/// Заметно ли отличаются отпечатки. Мелкая рябь (сжатие видео) — нет, появившаяся буква — да.
pub fn moved(a: &[u8], b: &[u8]) -> bool {
    a.len() != b.len() || a.iter().zip(b).any(|(x, y)| x.abs_diff(*y) > 3)
}

/// Реплика на картинке: рамка её строк и размер шрифта.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub size: f32,
}

impl Mark {
    pub fn of<'a>(lines: impl IntoIterator<Item = &'a Line>) -> Option<Mark> {
        lines.into_iter().fold(None, |all: Option<Mark>, l| {
            let one = Mark { x: l.x, y: l.y, w: l.w, h: l.h, size: l.size() };
            Some(all.map_or(one, |m| {
                let (x, y) = (m.x.min(one.x), m.y.min(one.y));
                Mark { x, y, w: (m.x + m.w).max(one.x + one.w) - x, h: (m.y + m.h).max(one.y + one.h) - y, size: m.size.max(one.size) }
            }))
        })
    }

    pub fn shifted(self, dx: f32, dy: f32) -> Mark {
        Mark { x: self.x + dx, y: self.y + dy, ..self }
    }
}

/// Где на картинке эта реплика. Окно стало другого размера, а она ещё на экране — значит, видно, куда переехали субтитры.
pub fn find(lines: &[Line], said: &str) -> Option<Mark> {
    let whole = plain(said);
    if whole.len() < 8 {
        return None; // «Yes.» нашлось бы где угодно
    }
    // Строки, что целиком есть в реплике; стоят одна под другой — вместе.
    let mut groups: Vec<(Vec<&Line>, usize)> = Vec::new();
    for line in lines {
        let part = plain(&line.text);
        if part.len() < 3 || inside(&part, &whole) > part.len() / 6 {
            continue;
        }
        let near = |group: &(Vec<&Line>, usize)| {
            let last = group.0[group.0.len() - 1];
            line.y > last.y && line.y - (last.y + last.h) < 1.2 * last.size().max(line.size())
        };
        match groups.iter_mut().rev().find(|g| near(g)) {
            Some(group) => {
                group.0.push(line);
                group.1 += part.len();
            }
            None => groups.push((vec![line], part.len())),
        }
    }
    // Нашлась в двух местах (расшифровка сбоку) — та, что крупнее: субтитры.
    groups.into_iter().filter(|(_, n)| n * 10 >= whole.len() * 7).filter_map(|(lines, _)| Mark::of(lines)).max_by(|a, b| a.size.total_cmp(&b.size))
}

/// Где следили в прошлый раз: программа, размер её окна и место от угла этого окна (x, y, ширина, высота).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Place {
    pub app: String,
    pub win: [i32; 2],
    pub at: [i32; 4],
}

impl Place {
    /// Окно того же размера: пара точек рамки — не в счёт.
    pub fn fits(&self, win: [i32; 2]) -> bool {
        self.win[0].abs_diff(win[0]) < 9 && self.win[1].abs_diff(win[1]) < 9
    }

    /// Реплика лежит в этом месте почти целиком.
    pub fn holds(&self, m: &Mark) -> bool {
        overlap(self.at.map(f64::from), [m.x, m.y, m.w, m.h].map(f64::from)) >= 0.9 * (m.w * m.h) as f64
    }

    /// Место в тех же долях окна другого размера.
    pub fn scaled(&self, win: [i32; 2]) -> Place {
        let by = |i: usize| (self.at[i] as i64 * win[i % 2] as i64 / self.win[i % 2].max(1) as i64) as i32;
        Place { app: self.app.clone(), win, at: [by(0), by(1), by(2), by(3)] }
    }

    /// Перенести место вслед за репликой: была `was`, стала `now` (рамки — от угла окна). Тот же отступ от неё, но в размере
    /// нового шрифта, и запас снизу: пока видна панель плеера, субтитры стоят выше обычного.
    pub fn carried(&self, was: &Mark, now: &Mark, win: [i32; 2]) -> Place {
        let k = (now.size / was.size.max(1.0)).clamp(0.4, 4.0);
        let at = self.at.map(|v| v as f32);
        let left = now.x + now.w / 2.0 + (at[0] - was.x - was.w / 2.0) * k;
        let top = now.y + now.h / 2.0 + (at[1] - was.y - was.h / 2.0) * k;
        let edge = |v: f32, i: usize| (v.round() as i32).clamp(0, win[i]);
        let (x0, y0, x1, y1) = (edge(left, 0), edge(top, 1), edge(left + at[2] * k, 0), edge(top + at[3] * k + 2.2 * now.size, 1));
        Place { app: self.app.clone(), win, at: [x0, y0, x1 - x0, y1 - y0] }
    }
}

/// Запомнить место, свежие — в конце. У каждого размера окна оно своё: видео в окне и на весь экран.
pub fn remember(places: &mut Vec<Place>, place: Place) {
    places.retain(|p| p.app != place.app || !p.fits(place.win));
    places.push(place);
    places.drain(..places.len().saturating_sub(30));
}

/// Место в этой программе: в окне такого размера — то же самое (true), в другом — последнее, в тех же долях.
pub fn recall(places: &[Place], app: &str, win: [i32; 2]) -> Option<(Place, bool)> {
    let mine = || places.iter().rev().filter(|p| p.app == app);
    mine().find(|p| p.fits(win)).map(|p| (p.clone(), true)).or_else(|| mine().next().map(|p| (p.scaled(win), false)))
}

/// Сколько точек общие у двух прямоугольников [x, y, ширина, высота].
pub fn overlap(a: [f64; 4], b: [f64; 4]) -> f64 {
    let side = |i: usize| ((a[i] + a[i + 2]).min(b[i] + b[i + 2]) - a[i].max(b[i])).max(0.0);
    side(0) * side(1)
}

/// Где встать словам перевода — сторона и прямоугольник окна. Под местом; снизу тесно (субтитры у края экрана) — над ним;
/// место во всю высоту (чат сбоку) — рядом; во весь экран — поверх него, сверху под капсулой. k — масштаб Windows.
pub fn spot((mw, mh): (f64, f64), [x, y, w, h]: [f64; 4], k: f64) -> (&'static str, [f64; 4]) {
    let (gap, edge) = (6.0 * k, 12.0 * k);
    let wide = w.clamp(440.0 * k, 980.0 * k).min(mw - 2.0 * edge);
    let left = (x + (w - wide) / 2.0).clamp(edge, (mw - wide - edge).max(edge));
    let (above, below) = (y - gap, mh - (y + h) - gap);
    let over = below < 130.0 * k && above > below;
    let room = if over { above } else { below };
    if room >= 90.0 * k {
        let tall = room.min(360.0 * k);
        return if over { ("over", [left, y - gap - tall, wide, tall]) } else { ("under", [left, y + h + gap, wide, tall]) };
    }
    let (before, after) = (x - gap, mw - (x + w) - gap);
    if before.max(after) >= 240.0 * k {
        // Новое в чате — внизу: перевод там же, вровень с низом места.
        let (wide, tall) = (before.max(after).min(560.0 * k), h.min(420.0 * k));
        let top = y + h - tall;
        return if before > after { ("left", [x - gap - wide, top, wide, tall]) } else { ("right", [x + w + gap, top, wide, tall]) };
    }
    let top = y.max(56.0 * k);
    ("in", [left, top, wide, (200.0 * k).min(mh - top - edge)])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translation_finds_room() {
        let screen = (1920.0, 1080.0);
        // Субтитры внизу кадра — над ними; реплика посередине — под ней; окно не вылезает за край экрана.
        assert_eq!(spot(screen, [400.0, 900.0, 1120.0, 130.0], 1.0), ("over", [470.0, 534.0, 980.0, 360.0]));
        assert_eq!(spot(screen, [600.0, 400.0, 700.0, 150.0], 1.0), ("under", [600.0, 556.0, 700.0, 360.0]));
        assert_eq!(spot(screen, [10.0, 100.0, 200.0, 60.0], 1.0).1[0], 12.0);
        // Чат во всю высоту — сбоку, где просторнее, и вровень с его низом.
        assert_eq!(spot(screen, [1500.0, 20.0, 400.0, 1040.0], 1.0), ("left", [934.0, 640.0, 560.0, 420.0]));
        assert_eq!(spot(screen, [0.0, 0.0, 420.0, 1080.0], 1.0), ("right", [426.0, 660.0, 560.0, 420.0]));
        // Весь экран — поверх, сверху, ниже капсулы.
        assert_eq!(spot(screen, [0.0, 0.0, 1920.0, 1080.0], 1.0), ("in", [470.0, 56.0, 980.0, 200.0]));
        // Масштаб 150 %: те же отступы, но в точках экрана.
        assert_eq!(spot((2880.0, 1620.0), [600.0, 1350.0, 1680.0, 195.0], 1.5), ("over", [705.0, 801.0, 1470.0, 540.0]));
        for place in [[0.0, 0.0, 1920.0, 1080.0], [30.0, 5.0, 1700.0, 1060.0], [0.0, 950.0, 1920.0, 130.0], [900.0, 0.0, 60.0, 1080.0]] {
            let [x, y, w, h] = spot(screen, place, 1.0).1;
            assert!(x >= 0.0 && y >= 0.0 && x + w <= screen.0 && y + h <= screen.1, "{place:?} → {x} {y} {w} {h}");
        }
    }

    #[test]
    fn each_window_size_has_its_place() {
        let place = |app: &str, win, at| Place { app: app.into(), win, at };
        let mut all = Vec::new();
        remember(&mut all, place("Chrome", [1936, 1056], [500, 700, 900, 110]));
        remember(&mut all, place("Chrome", [1920, 1080], [300, 880, 1320, 160]));
        remember(&mut all, place("Terraria", [1600, 1200], [400, 1000, 800, 160]));
        assert_eq!(recall(&all, "Chrome", [1938, 1054]).unwrap(), (all[0].clone(), true));
        assert_eq!(recall(&all, "Chrome", [1920, 1080]).unwrap(), (all[1].clone(), true));
        // Другое разрешение — те же доли; другая программа — ничего.
        assert_eq!(recall(&all, "Terraria", [800, 600]).unwrap(), (place("Terraria", [800, 600], [200, 500, 400, 80]), false));
        assert_eq!(recall(&all, "Dota 2", [800, 600]), None);
        // Выбрали заново — прежнее забыто; больше тридцати не копим.
        remember(&mut all, place("Chrome", [1936, 1056], [1, 2, 3, 4]));
        assert_eq!((all.len(), recall(&all, "Chrome", [1936, 1056]).unwrap().0.at), (3, [1, 2, 3, 4]));
        (0..40).for_each(|i| remember(&mut all, place(&format!("игра {i}"), [800, 600], [0; 4])));
        assert_eq!((all.len(), all[0].app.as_str()), (30, "игра 10"));
    }

    #[test]
    fn place_follows_the_phrase() {
        let at = |text: &str, x: f32, y: f32, w: f32, h: f32| Line { text: text.into(), x, y, w, h };
        let said = "The bridge is gone. We have to find another way before the sun goes down.";
        // Видео развернули: реплика внизу, крупнее; сверху название, сбоку та же фраза мелко — в расшифровке.
        let screen = [
            at("Season 2, episode 4", 40.0, 30.0, 300.0, 22.0),
            at("The bridge is gone. We have to find another way before the sun goes down.", 1500.0, 300.0, 380.0, 12.0),
            at("The bridge is gone. We hawe to find", 560.0, 880.0, 800.0, 37.0),
            at("another way before the sun goes down.", 540.0, 930.0, 840.0, 37.0),
        ];
        let now = find(&screen, said).unwrap();
        assert_eq!((now.x, now.y, now.w, now.h), (540.0, 880.0, 840.0, 87.0));
        assert_eq!(find(&screen, "Who told you that?"), None);
        assert_eq!(find(&[at("Yes", 0.0, 0.0, 30.0, 20.0)], "Yes."), None);
        // Место было в две строки с полями; стало вдвое крупнее, вокруг реплики, с запасом снизу.
        let was = Mark { x: 300.0, y: 500.0, w: 420.0, h: 43.5, size: now.size / 2.0 };
        let place = Place { app: "Chrome".into(), win: [1000, 700], at: [260, 480, 500, 80] };
        assert_eq!(place.carried(&was, &now, [1920, 1200]), Place { app: "Chrome".into(), win: [1920, 1200], at: [460, 840, 1000, 248] });
        // У нижнего края окна запас обрезается.
        let full = place.carried(&was, &now, [1920, 1080]);
        assert_eq!(full.at, [460, 840, 1000, 240]);
        // В том же полном экране другой сайт: его субтитры стоят выше — знакомое место не подходит.
        assert!(full.holds(&now) && !full.holds(&now.shifted(0.0, -90.0)));
    }

    #[test]
    fn own_shapes_are_cut_out() {
        assert_eq!(overlap([0.0, 0.0, 100.0, 50.0], [60.0, 40.0, 100.0, 50.0]), 400.0);
        assert_eq!(overlap([0.0, 0.0, 100.0, 50.0], [100.0, 0.0, 100.0, 50.0]), 0.0);
        // Белая капсула на синем: закрашена синим, остальное не тронуто; за край картинки не выходим.
        let mut shot = crate::Shot { w: 40, h: 20, rgba: [20u8, 40, 90, 255].repeat(800) };
        for y in 0..6 { for x in 10..30 { let p = (y * 40 + x) * 4; shot.rgba[p..p + 3].copy_from_slice(&[255; 3]); } }
        shot.blank(10, -4, 20, 10);
        assert!(shot.rgba.chunks_exact(4).all(|p| p == [20, 40, 90, 255]));
        shot.blank(-5, -5, 100, 100);
        shot.blank(50, 50, 10, 10);
    }

    fn line(text: &str, y: f32, w: f32) -> Line {
        Line { text: text.into(), x: 10.0, y, w, h: 20.0 }
    }

    #[test]
    fn wrapped_phrase_is_one() {
        let said = [line("I was going to tell you the truth, but you left before I could say", 0.0, 600.0), line("a single word about it.", 28.0, 210.0)];
        assert_eq!(join(&said), "I was going to tell you the truth, but you left before I could say a single word about it.");
        // Разорванное переносом слово.
        assert_eq!(join(&[line("This is just an exam-", 0.0, 300.0), line("ple of a long line.", 26.0, 250.0)]), "This is just an example of a long line.");
        // Составное слово с заглавной не склеиваем.
        assert_eq!(join(&[line("We met in Stratford-", 0.0, 300.0), line("Upon it was raining.", 26.0, 250.0)]), "We met in Stratford- Upon it was raining.");
    }

    #[test]
    fn menu_names_and_replies_stay_apart() {
        // Меню: короткие пункты далеко друг от друга.
        let menu = [line("New game", 0.0, 120.0), line("Settings", 60.0, 110.0), line("Quit", 120.0, 60.0)];
        assert_eq!(join(&menu), "New game\nSettings\nQuit");
        // Имя говорящего короче реплики.
        let talk = [line("Old man", 0.0, 90.0), line("I heard there's a witch living deep in the forest.", 28.0, 520.0), line("Be careful out there, traveler.", 56.0, 330.0)];
        assert_eq!(join(&talk), "Old man\nI heard there's a witch living deep in the forest. Be careful out there, traveler.");
        // Реплики с тире.
        assert_eq!(join(&[line("- Where is she?", 0.0, 200.0), line("- I don't know.", 26.0, 190.0)]), "- Where is she?\n- I don't know.");
        // Заголовок заметно крупнее текста.
        let mut head = line("The lost amulet", 0.0, 400.0);
        head.h = 44.0;
        assert_eq!(join(&[head, line("Find it in the old mine", 56.0, 380.0)]), "The lost amulet\nFind it in the old mine");
        assert_eq!(join(&[]), "");
        // Две колонки рядом: строки вперемешку, а фразы — каждая своя.
        let at = |text: &str, x: f32, y: f32| Line { text: text.into(), x, y, w: 200.0, h: 20.0 };
        let columns = [at("Restores health when", 0.0, 0.0), at("Costs twenty mana and", 400.0, 1.0), at("you stand still.", 0.0, 26.0), at("cannot be cancelled.", 400.0, 27.0)];
        assert_eq!(join(&columns), "Restores health when you stand still.\nCosts twenty mana and cannot be cancelled.");
    }

    #[test]
    fn low_letters_are_the_same_font() {
        // У «or me» нет ни высоких букв, ни хвостов — рамка вдвое ниже, а шрифт тот же.
        let mut low = line("or me", 28.0, 60.0);
        low.h = 14.0;
        let mut high = line("Do you want to go with her, my boy", 0.0, 300.0);
        high.h = 25.0;
        assert!((low.size() - high.size()).abs() < 1.0, "{} {}", low.size(), high.size());
        assert_eq!(join(&[high, low]), "Do you want to go with her, my boy or me");
    }

    #[test]
    fn misread_letters() {
        assert_eq!(tidy("l heard it. l'm not going there, lt's dark."), "I heard it. I'm not going there, It's dark.");
        assert_eq!(tidy("\"l'll wait.\" | said"), "\"I'll wait.\" I said");
        assert_eq!(tidy("Mr. Anderson, Dr. Smith is here at 5 p.m. today"), "Mr Anderson, Dr Smith is here at 5 pm today");
        assert_eq!(tidy("Level l0, all well.\nlf you go"), "Level l0, all well.\nIf you go");
        // Русский текст не меняется, даже если в нём есть латинские буквы.
        assert_eq!(tidy("Нажми l и иди к Mr. Smith"), "Нажми l и иди к Mr. Smith");
        assert_eq!(tidy(""), "");
    }

    #[test]
    fn same_text_read_twice() {
        assert!(same("I heard there's a witch", "l heard there's a wltch"), "l вместо I");
        assert!(same("Bring me ten wolf pelts and I'll pay", "Bring me ten wolf pe1ts, and I'll pay."));
        assert!(!same("You have 40 seconds left", "You have 39 seconds left"), "число сменилось");
        assert!(!same("Yes", "No"));
        assert!(!same("Open the door", "Open the gate"));
        assert!(!same("Hello there, my friend", ""));
    }

    #[test]
    fn subtitles_show_at_once() {
        let mut w = Watch::default();
        assert_eq!(w.read(0, "", 1.0), None);
        assert_eq!(w.read(300, "She never told me the truth.", 1.0), Some(Say::Text("She never told me the truth.".into())));
        assert_eq!(w.read(600, "She never told me the truth.", 1.0), None);
        assert_eq!(w.read(900, "She never to1d me the truth", 1.0), None, "то же самое, прочитанное чуть иначе");
        // Без точки в конце — со второго одинакового раза.
        assert_eq!(w.read(1200, "And honestly, I don't think", 1.0), None);
        assert!(w.busy());
        assert_eq!(w.read(1360, "And honestly, I don't think", 1.0), Some(Say::Text("And honestly, I don't think".into())));
        assert!(!w.busy());
        // Один пустой кадр — ещё не конец, дольше полусекунды — конец.
        assert_eq!(w.read(1700, "", 1.0), None);
        assert_eq!(w.read(1860, "And honestly, I don't think", 1.0), None);
        assert_eq!(w.read(2200, "", 1.0), None);
        assert_eq!(w.read(2500, "", 1.0), None);
        assert_eq!(w.read(2900, "", 1.0), Some(Say::Clear));
        assert_eq!(w.read(3200, "", 1.0), None);
    }

    #[test]
    fn typed_letter_by_letter() {
        let full = "Hello, traveler. I have waited for you a long time. Come closer";
        let mut w = Watch::default();
        let mut said = Vec::new();
        let mut now = 0;
        for n in (4..=full.len()).step_by(4).chain([full.len(), full.len(), full.len()]) {
            now += 200;
            if let Some(Say::Text(t)) = w.read(now, &full[..n], 1.0) {
                said.push(t);
            }
        }
        // По законченным фразам, а не на каждую букву; в конце — всё.
        assert_eq!(said.len(), 3, "{said:?}");
        assert_eq!(said[0], "Hello, traveler.");
        assert_eq!(said[1], "Hello, traveler. I have waited for you a long time.");
        assert_eq!(said[2], full);
    }

    #[test]
    fn typed_never_goes_back() {
        let mut w = Watch::default();
        let mut said = Vec::new();
        // По кадрам, как у настоящей игры: одна буква второй фразы, заминка, перенос строки.
        let frames = [
            "The bridge is", "The bridge is gone", "The bridge is gone. W", "The bridge is gone. We ha", "The bridge is gone. We have to", "The bridge is gone. We have to",
            "The bridge is gone. We have to find\na", "The bridge is gone. We have to find another", "The bridge is gone. We have to find another way before the sun goes",
            "The bridge is gone. We have to find another way before the sun goes down.", "The bridge is gone. We have to find another way before the sun goes down.",
        ];
        for (i, text) in frames.iter().enumerate() {
            if let Some(Say::Text(t)) = w.read(i as u64 * 150, text, if i == 2 { 0.94 } else { 1.0 }) {
                said.push(t);
            }
        }
        assert_eq!(said, ["The bridge is gone.", frames[9]]);
        // «I» посреди печати — это «я», а не восклицательный знак.
        let mut w = Watch::default();
        let frames = ["I never", "I never thought", "I never thought I", "I never thought I would", "I never thought I would see it.", "I never thought I would see it."];
        let said: Vec<_> = frames.iter().enumerate().filter_map(|(i, t)| w.read(i as u64 * 150, t, 1.0)).collect();
        assert_eq!(said, [Say::Text(frames[4].into())]);
    }

    #[test]
    fn stick_at_the_end_is_a_bang() {
        assert_eq!(bang("We're out of time I"), "We're out of time!");
        for keep in ["So do I", "My friend and I", "I", "Am I", "time! I", "Level 7 I"] {
            assert_eq!(bang(keep), keep);
        }
        let mut w = Watch::default();
        assert_eq!(w.read(0, "We're out of time I", 1.0), Some(Say::Text("We're out of time!".into())));
        assert_eq!(w.read(300, "We're out of time!", 1.0), None);
        assert_eq!(w.read(600, "We're out of time I", 1.0), None);
        // Посреди текста — перед словом с заглавной.
        assert_eq!(tidy("Hold the line I Reinforcements are on the way."), "Hold the line! Reinforcements are on the way.");
        // Заголовок, где каждое слово с заглавной, — не тот случай.
        assert_eq!(tidy("What I Did Last Summer"), "What I Did Last Summer");
    }

    #[test]
    fn scraps_at_the_edges() {
        assert_eq!(tidy(") It's not what you think it is."), "It's not what you think it is.");
        assert_eq!(tidy("/ Bring me ten wolf pelts ° ("), "Bring me ten wolf pelts");
        assert_eq!(tidy("- Where is she?"), "- Where is she?");
        assert_eq!(tidy("."), ".");
    }

    #[test]
    fn tilted_line_back_in_place() {
        // Строка слева вверху; распознавателю почудился наклон 4,3° — и он назвал место на 23 точки ниже.
        let (x, y) = upright(62.2, 56.9, (740, 130), 4.3);
        assert!((x - 63.4).abs() < 1.5 && (y - 33.9).abs() < 1.0, "{x} {y}");
        assert_eq!(upright(10.0, 20.0, (300, 100), 0.0), (10.0, 20.0));
        assert_eq!(upright(150.0, 50.0, (300, 100), 30.0), (150.0, 50.0));
    }

    #[test]
    fn next_reply_after_shown_one() {
        let mut w = Watch::default();
        assert!(w.read(0, "Who are you?", 1.0).is_some());
        assert_eq!(w.read(300, "I am the guard of this gate.", 1.0), Some(Say::Text("I am the guard of this gate.".into())));
        // Счётчик меняется — перевод меняется вместе с ним.
        assert!(w.read(600, "You have 40 seconds left.", 1.0).is_some());
        assert_eq!(w.read(900, "You have 39 seconds left.", 1.0), Some(Say::Text("You have 39 seconds left.".into())));
        // Значки и цифры без букв — это не текст.
        assert_eq!(w.read(1200, "12:40 *", 1.0), None);
    }

    #[test]
    fn worse_reading_changes_nothing() {
        let mut w = Watch::default();
        assert!(w.read(0, "Who told you that?", 1.0).is_some());
        // То начало не прочиталось, то буквы поплыли — на экране всё то же.
        assert_eq!(w.read(200, "told you that?", 1.0), None);
        assert_eq!(w.read(400, "Wbo tolrl yon that?", 0.3), None);
        assert_eq!(w.read(600, "Who told you that?", 1.0), None);
        assert_eq!(w.read(800, "you that?", 1.0), None);
        assert!(w.busy());
        // Новая реплика — сразу, даже если похожа.
        assert_eq!(w.read(1000, "Who gave you that?", 1.0), Some(Say::Text("Who gave you that?".into())));
        // Начало прежней после паузы — это уже новая короткая реплика.
        assert!(w.read(1300, "Come on, let's go home!", 1.0).is_some());
        assert_eq!(w.read(1600, "", 0.0), None);
        assert_eq!(w.read(1900, "Come on", 1.0), None);
        assert!(w.read(2300, "Come on", 1.0).is_some());
    }

    #[test]
    fn better_reading_replaces() {
        let mut w = Watch::default();
        assert_eq!(w.read(0, "I uever thonght I wonld see tbis place again.", 0.4), None, "вдруг прочитается чище");
        assert!(w.busy());
        assert_eq!(w.read(200, "I never thought I would see this place again.", 1.0), Some(Say::Text("I never thought I would see this place again.".into())));
        // Чище не стало — показываем что есть, а потом поправляем.
        assert_eq!(w.read(3000, "Lisren ro me carefnlly.", 0.2), None);
        assert!(w.read(3800, "Lisren ro me carefnlly.", 0.2).is_some());
        assert_eq!(w.read(4000, "Listen to me carefully.", 1.0), Some(Say::Text("Listen to me carefully.".into())));
        // Начало прочиталось позже.
        assert!(w.read(5000, "is gone. We have to go.", 1.0).is_some());
        assert_eq!(w.read(5200, "The bridge is gone. We have to go.", 1.0), Some(Say::Text("The bridge is gone. We have to go.".into())));
    }

    #[test]
    fn picture_print() {
        let shot = |f: &dyn Fn(usize, usize) -> u8| (0..200 * 60).flat_map(|i| { let v = f(i % 200, i / 200); [v, v, v, 255] }).collect::<Vec<u8>>();
        let blank = print_of(200, 60, &shot(&|_, _| 20));
        assert_eq!(blank.len(), 48 * 20);
        assert!(!moved(&blank, &print_of(200, 60, &shot(&|x, y| 20 + ((x + y) % 2) as u8 * 2))), "рябь — не изменение");
        assert!(moved(&blank, &print_of(200, 60, &shot(&|x, y| if (100..104).contains(&x) && (20..34).contains(&y) { 240 } else { 20 }))), "появилась буква");
        assert!(moved(&blank, &[]));
        assert!(print_of(0, 0, &[]).is_empty());
    }
}
