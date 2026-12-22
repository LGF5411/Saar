//! Английские слова: похоже ли прочитанное на речь и что там было, если распознаватель промахнулся.
//! Из нескольких прочтений одного места берём то, где слов больше, и чиним обычные промахи:
//! «runancl» → «run and», «VVho» → «Who», «haveto» → «have to».
use std::cmp::Ordering;
use std::collections::HashMap;
use std::io::Read;

/// Слова от четырёх букв по алфавиту, по одному на строке и сразу во всех формах (stopped, wolves): списки SCOWL
/// (лицензия — third-party/scowl-LICENSE.txt) и свой список имён и названий. Собирает words/make.py.
/// Звёздочка после слова — обычное слово: только такими имеет смысл чинить.
static WORDS: &[u8] = include_bytes!("../words/words.gz");

/// Слова до трёх букв — своим списком: в больших словарях среди них слишком много случайных.
const SHORT: &str = "a i am an as at be by do go he hi if in is it me my no of oh ok on or so to tv uh um up us we ah eh ha ow id pc vs mr ms dr \
 ace act add age ago aid aim air all and any arm art ash ask ate axe bad bag ban bar bat bay bed bee beg bet bid big bit bow box boy bug bus but buy bye \
 can cap car cat cop cow cry cup cut dad day den did die dig doc dog dry due ear eat egg elf end era eve eye fan far fat fed fee few fit fix fly fog for fox \
 fun gap gas gem get god got gun guy had has hat her hey hid him his hit hop hot how hug huh ice ill inn its jam jar jaw jet job joy key kid kit lab lap law \
 lay led leg let lid lie lip lit log lot low mad man map may men met mix mom mud nah net new nor not now nut oak odd off oil old one orb ore our out owe owl \
 own pad pal pan pay pen pet pie pig pin pit pop pot pub put ram ran rat raw ray red rid rip rob rod row rub rug run sad sat saw say sea see set sex she shy \
 sin sir sit six sky son spy sue sum sun tab tag tap tax tea ten the tie tin tip toe ton too top toy try two use van via vow war was way web wet who why wig \
 win wit won wow yep yes yet you zip";

/// Служебные и самые частые в речи слова: только рядом с ними имеет смысл разнимать слипшееся.
/// «Haveto» — «have to», а «Stormwind» пусть остаётся названием.
const OFTEN: &str = "a i am an and are as at be been but by can could did do does down for from get go goes going gone got had has have he her here him his how \
 if in into is it its just let me my never no not now of off oh ok on one or our out over own say see she should so some take than that the their them then there \
 these they think this those to too two up us very want was way we well were what when where which who why will with would yes yet you your about after again all \
 always another any back because before being both come came coming each ever every find found give good great know known like look looks looking made make makes \
 many may maybe might mine more most much must myself need nobody nothing only other people really right said something someone still such sure tell thing \
 things thought time told under until went while without years love hate hope feel mean guess everything everyone anything anyone enough even first last left long little night day morning through";

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Often,
    Common,
    Rare,
}

/// Так распознаватель путает буквы: что вышло → что было.
const SLIPS: [(&str, &str); 16] =
    [("cl", "d"), ("rn", "m"), ("m", "rn"), ("I", "l"), ("vv", "w"), ("VV", "W"), ("0", "o"), ("1", "l"), ("l", "I"), ("]", "I"), ("|", "I"), ("]", "l"), ("|", "l"), ("€", "e"), ("5", "s"), ("ii", "n")];

/// Русский распознаватель видит в английском слове похожие русские буквы: «more» — «тоге», «you» — «уои». Что вышло → что могло быть.
const TWINS: &str = "аa вb гr дg еe ёe иu кk мm нh оo пn рp сc тmt уy хx ьb іi їi єe ґr јj ѕs АA ВB ЕE ЁE ИNU КK МM НH ОO ПN РP СC ТT УY ХX ЬB ІI ЇI ЄE ЈJ ЅS ЯR";

/// Словарь большой, а нужен и живому переводу, и каждому снимку экрана: распаковываем один раз.
pub fn shared() -> &'static Lexicon {
    static ONE: std::sync::OnceLock<Lexicon> = std::sync::OnceLock::new();
    ONE.get_or_init(Lexicon::new)
}

fn cyrillic(c: char) -> bool {
    ('\u{0400}'..='\u{04FF}').contains(&c)
}

pub struct Lexicon {
    words: Vec<u8>,
    own: HashMap<&'static str, Kind>,
    /// Тройки букв, какие бывают в английских словах («^co», «omp», «le$»): по ним видно, что незнакомое — всё-таки слово.
    threes: Vec<bool>,
}

impl Lexicon {
    pub fn new() -> Lexicon {
        let mut words = Vec::new();
        let _ = flate2::read::GzDecoder::new(WORDS).read_to_end(&mut words);
        let mut own: HashMap<&str, Kind> = SHORT.split_whitespace().map(|w| (w, Kind::Common)).collect();
        own.extend(OFTEN.split_whitespace().map(|w| (w, Kind::Often)));
        let mut threes = vec![false; 27 * 27 * 27];
        words.split(|b| *b == b'\n').map(|w| w.strip_suffix(b"*").unwrap_or(w)).chain(own.keys().map(|w| w.as_bytes())).for_each(|w| threes_of(w).for_each(|t| threes[t] = true));
        Lexicon { words, own, threes }
    }

    /// Слово в большом списке: строки стоят по алфавиту — ищем делением пополам.
    fn listed(&self, word: &str) -> Option<Kind> {
        let (mut from, mut to) = (0, self.words.len());
        while from < to {
            let mid = (from + to) / 2;
            let start = self.words[..mid].iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);
            let end = self.words[mid..].iter().position(|b| *b == b'\n').map_or(self.words.len(), |i| mid + i);
            let line = &self.words[start..end];
            let plain = line.strip_suffix(b"*").unwrap_or(line);
            match plain.cmp(word.as_bytes()) {
                Ordering::Equal => return Some(if plain.len() < line.len() { Kind::Common } else { Kind::Rare }),
                Ordering::Less => from = end + 1,
                Ordering::Greater => to = start,
            }
        }
        None
    }

    /// Незнакомое, но похоже на слово: только буквы и ни одной невозможной тройки. «Geralt» — да, «qxzrt» — нет.
    fn likely(&self, word: &str) -> bool {
        let w = word.to_ascii_lowercase();
        w.len() > 3 && w.bytes().all(|b| b.is_ascii_lowercase()) && threes_of(w.as_bytes()).all(|t| self.threes[t])
    }

    fn kind(&self, word: &str) -> Option<Kind> {
        let w = word.to_ascii_lowercase();
        if let Some(kind) = self.own.get(w.as_str()) {
            return Some(*kind);
        }
        if let Some((head, tail)) = w.split_once('\'') {
            return match (head, tail) {
                ("won" | "can" | "ain" | "shan", "t") => Some(Kind::Often),
                (head, "t") => self.kind(head.strip_suffix('n')?),
                (head, "s" | "m" | "re" | "ve" | "ll" | "d" | "") => self.kind(head),
                _ => None,
            };
        }
        (w.len() > 3).then(|| self.listed(&w)).flatten()
    }

    fn known(&self, word: &str) -> bool {
        self.kind(word).is_some()
    }

    /// Насколько прочитанное похоже на английскую речь: буквы в знакомых словах, треть — в похожих на слово, минус — за остальное.
    pub fn worth(&self, text: &str) -> i64 {
        text.split_whitespace()
            .map(|token| {
                let (head, core, tail) = parts(token);
                let dirt = head.chars().chain(tail.chars()).filter(|c| !".,!?;:\"'“”‘’«»()…-–—♪#&%$+/".contains(*c)).count() as i64;
                let letters = core.chars().filter(|c| c.is_alphabetic()).count() as i64;
                let odd = core.chars().any(|c| !(c.is_alphanumeric() || matches!(c, '\'' | '’' | '-' | '.' | ',')));
                -dirt + if letters == 0 {
                    0
                } else if core.contains('.') && core.split('.').all(|w| w.chars().count() < 2) {
                    letters                                    // a.m., U.S.
                } else if !odd && core.split('-').all(|w| self.known(&w.replace('’', "'"))) {
                    letters
                } else if !odd && core.split(['-', '\'', '’']).all(|w| w.len() < 3 || self.likely(w)) && one_case(core) {
                    if core.split(['-', '\'', '’']).any(|w| w.len() > 2) { letters / 3 } else { 0 }      // «xz-----z» — рябь картинки
                } else {
                    -letters - 1
                }
            })
            .sum()
    }

    /// Сколько букв в известных английских словах, в русских двойниках английских («тоге») и в остальных.
    pub fn english(&self, text: &str) -> [i64; 3] {
        let mut sum = [0; 3];
        for token in text.split_whitespace() {
            let core = parts(token).1;
            let kind = if self.known(&core.replace('’', "'")) { 0 } else if self.twin(core).is_some() { 1 } else { 2 };
            sum[kind] += core.chars().filter(|c| c.is_alphabetic()).count() as i64;
        }
        sum
    }

    /// Английское слово, в котором русский распознаватель написал похожие русские буквы. «Тоге» → «more».
    fn twin(&self, word: &str) -> Option<String> {
        if word.chars().count() > 14 || !word.contains(cyrillic) {
            return None;
        }
        let mut all = vec![String::new()];
        for c in word.chars() {
            let twins = TWINS.split(' ').find_map(|t| t.strip_prefix(c)).unwrap_or("");
            if cyrillic(c) && twins.is_empty() {
                return None;
            }
            all = all.iter().flat_map(|w| if twins.is_empty() { vec![format!("{w}{c}")] } else { twins.chars().map(|t| format!("{w}{t}")).collect() }).take(64).collect();
        }
        // Имени в словаре может и не быть: «Топу» — «Tony». Но там буквы одинаковые, а не просто похожие: «Видео» — не «Bugeo».
        let same = word.chars().all(|c| !cyrillic(c) || "аеорсухпгтіјѕАВЕКМНОРСТУХІЈЅ".contains(c));
        let known = all.iter().filter_map(|w| self.kind(w).map(|k| (k as u8, w))).min_by_key(|(k, _)| *k).map(|(_, w)| w);
        let found = known.or_else(|| all.iter().find(|w| same && self.likely(w)))?;
        // Малые «к» и «т» похожи на большие: «maКe» — всё-таки «make».
        Some(if one_case(found) { found.clone() } else { found.chars().take(1).chain(found.chars().skip(1).flat_map(char::to_lowercase)).collect() })
    }

    /// Русские буквы в английских словах — обратно в английские. Настоящее русское слово остаётся как есть,
    /// кроме двойников («том»), поэтому звать — только для английского текста.
    pub fn native(&self, text: &str) -> String {
        let word = |token: &str| {
            let (head, core, tail) = parts(token);
            self.twin(core).map_or_else(|| token.to_string(), |w| format!("{head}{w}{tail}"))
        };
        text.split('\n').map(|line| line.split(' ').map(word).collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join("\n")
    }

    /// Починить слова, которых нет в словаре, если понятно, что это было. Не понятно — оставить как есть.
    pub fn mend(&self, text: &str) -> String {
        text.split('\n')
            .map(|line| {
                let mut words: Vec<String> = Vec::new();
                let mut tokens = line.split(' ').peekable();
                while let Some(token) = tokens.next() {
                    let first = words.last().map_or(true, |w| w.ends_with(['.', '!', '?', '…', ':', '-', '—', '"', '“']));
                    // «thought] would» — это «thought I would»: одинокая палочка прилипла к слову. А «[door opens]» — скобка.
                    let stick = token.strip_suffix([']', '|']).filter(|w| self.known(w) && !line.contains('[') && tokens.peek().is_some_and(|t| t.starts_with(char::is_lowercase)));
                    match (words.last_mut(), stick) {
                        (Some(before), _) if self.tail(before, token) => before.extend(["'", token]),
                        (_, Some(word)) => words.push(format!("{word} I")),
                        _ => words.push(self.mend_word(token, first)),
                    }
                }
                words.join(" ")
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// «don t», «it s», «you re»: апостроф не прочитался, а таких слов нет.
    fn tail(&self, before: &str, token: &str) -> bool {
        let head = before.rsplit(|c: char| !c.is_alphabetic()).next().unwrap_or("").to_ascii_lowercase();
        let one = |list: &str| list.split(' ').any(|w| w == head);
        !head.is_empty()
            && match token.trim_end_matches(|c: char| ".,!?;:…\"”".contains(c)) {
                "t" => self.known(&format!("{head}'t")),
                "s" => self.known(&head),
                "m" => head == "i",
                "re" => one("you we they who what there"),
                "ll" => one("i you he she it we they that who there what"),
                "ve" => one("i you we they who would could should might must"),
                "d" => one("i you he she it we they who that there"),
                _ => false,
            }
    }

    /// `first` — слово начинает фразу. Заглавное посреди фразы — это имя («the Overwatch»), его не трогаем.
    fn mend_word(&self, token: &str, first: bool) -> String {
        let (head, core, tail) = parts(token);
        let core = core.replace('’', "'");
        let name = !first && core.starts_with(char::is_uppercase) && !core.starts_with('I');
        if name || core.chars().filter(|c| c.is_alphabetic()).count() < 2 || core.contains(['-', '.', ',', '/', '@']) || self.known(&core) {
            return token.to_string();
        }
        if let Some(good) = self.split(&core) {
            return format!("{head}{good}{tail}");
        }
        for (wrong, right) in SLIPS {
            if wrong == "m" && core.len() < 5 {
                continue;                                   // «Bam!» — не «Barn!»
            }
            for (i, _) in core.match_indices(wrong) {
                let fixed = format!("{}{right}{}", &core[..i], &core[i + wrong.len()..]);
                // Палочка — это «I», только когда с неё начинается слово: «lt», «lwill», — а не «Ariel» → «Arie I».
                let good = if right == "I" {
                    (i == 0).then(|| if self.kind(&fixed) == Some(Kind::Often) { Some(fixed.clone()) } else { self.split(&fixed) }).flatten()
                } else if self.kind(&fixed).is_some_and(|k| k == Kind::Often || (k == Kind::Common && !self.likely(&core))) {
                    Some(fixed)
                } else {
                    self.split(&fixed)
                };
                if let Some(good) = good {
                    return format!("{head}{good}{tail}");
                }
            }
        }
        token.to_string()
    }

    /// Слипшиеся слова: «Ifsomethinghappens» → «If something happens». Без служебного слова не разнимаем («Stormwind»),
    /// а два обычных подряд признаём только длинные: «something happens», но не «fire wood».
    fn split(&self, word: &str) -> Option<String> {
        if !word.is_ascii() || word.len() < 4 {
            return None;
        }
        // Лучшее разбиение начала длины i: чем меньше слов и чем они чаще, тем лучше.
        let mut best: Vec<Option<Cut>> = vec![None; word.len() + 1];
        for end in 1..=word.len() {
            for start in 0..end {
                let before = if start == 0 { None } else { best[start] };
                if start > 0 && before.is_none() {
                    continue;
                }
                let piece = &word[start..end];
                let Some(kind) = self.kind(piece).filter(|k| *k != Kind::Rare) else { continue };
                let earlier = before.filter(|b| b.from > 0).and_then(|b| best[b.from]);
                if !fits(word, earlier, before, start, end, kind) {
                    continue;
                }
                let sum = before.map_or(0, |b| b.sum) - if kind == Kind::Often { 7 } else { 11 };
                if best[end].map_or(true, |had| sum > had.sum) {
                    best[end] = Some(Cut { sum, from: start, kind });
                }
            }
        }
        let (mut cuts, mut often) = (Vec::new(), 0);
        let mut end = word.len();
        while end > 0 {
            let cut = best[end]?;
            often += usize::from(cut.kind == Kind::Often);
            cuts.push(&word[cut.from..end]);
            end = cut.from;
        }
        cuts.reverse();
        // Короткое — чаще обломок: «isten» — это «Listen», а не «is ten». Разнимаем его, только когда оба слова служебные.
        let sure = if word.len() < 6 { cuts.len() == 2 && often == 2 && cuts != ["be", "for"] } else { cuts.len() < 7 && often > 0 };
        (cuts.len() > 1 && sure).then(|| cuts.join(" "))
    }
}

/// Последнее слово лучшего разбиения.
#[derive(Clone, Copy)]
struct Cut {
    sum: i32,
    from: usize,
    kind: Kind,
}

/// Может ли кусок стоять в разбиении на этом месте. Настоящих редких слов и имён больше, чем слипшихся,
/// поэтому похожее на них не трогаем: «effector» — не «effect or», «overlord» — не «over lord», «Andrew» — не «An drew».
fn fits(word: &str, earlier: Option<Cut>, before: Option<Cut>, start: usize, end: usize, kind: Kind) -> bool {
    let (piece, last, often) = (&word[start..end], end == word.len(), kind == Kind::Often);
    let capital = word.starts_with(char::is_uppercase);
    // Из одной буквы — только «I» и «a»; последними в слипшемся «a» и «or» не бывают; заглавная в середине — только «I», иначе это код: isMatch.
    let odd = piece.chars().skip(1).any(char::is_uppercase) || (start > 0 && piece.starts_with(char::is_uppercase) && piece != "I" && !piece.starts_with("I'"));
    if odd || (piece.len() == 1 && !matches!(piece, "I" | "a")) || (last && matches!(piece, "a" | "or")) {
        return false;
    }
    let Some(before) = before else {
        return last || often || !capital;             // заглавное начало — только у служебного слова: «Thebridge», но не «Stormwind»
    };
    let prev = &word[before.from..start];
    let near = before.kind == Kind::Often;
    if !often {
        // «over lord», «out post» и «form a list» — это overlord, outpost и formalist.
        let part = before.from == 0 && ["in", "out", "over", "under", "up", "down", "on", "off", "be"].contains(&prev.to_ascii_lowercase().as_str());
        if part || (!near && (piece.len() < 5 || prev.len() < 5)) || (prev == "a" && earlier.is_some_and(|e| e.kind != Kind::Often)) {
            return false;
        }
    }
    // Имя в начале фразы: «Thebridge», «Wehaveto», «Itis» и «Istill», но не «Ingrid», «Justin» и «Allison».
    let start = ["I", "It", "He", "She", "We", "You", "They", "That", "This", "What", "Who", "Where", "There", "Here", "Let", "Is", "Do", "If", "As", "Go", "Get", "Come"];
    !(capital && last) || if often { piece.len() > 2 || start.contains(&prev) || (earlier.is_some() && near && prev.len() > 2) } else { piece.len() > 4 || prev == "I" }
}

/// Номера всех троек букв слова вместе с его краями.
fn threes_of(word: &[u8]) -> impl Iterator<Item = usize> + '_ {
    let at = |i: usize| word.get(i.wrapping_sub(1)).map_or(0, |b| usize::from(b.wrapping_sub(b'a') % 26) + 1);
    (0..word.len()).map(move |i| (at(i) * 27 + at(i + 1)) * 27 + at(i + 2))
}

/// Слово, Слово или СЛОВО, но не сЛоВо.
fn one_case(word: &str) -> bool {
    let tail = || word.chars().skip(1).filter(|c| c.is_alphabetic());
    tail().all(|c| c.is_lowercase()) || word.chars().filter(|c| c.is_alphabetic()).all(|c| c.is_uppercase())
}

/// Знаки по краям слова отдельно от самого слова.
fn parts(token: &str) -> (&str, &str, &str) {
    let inner = |c: char| c.is_alphanumeric() || matches!(c, ']' | '|' | '€');
    let start = token.find(inner).unwrap_or(token.len());
    let end = token.rfind(char::is_alphanumeric).map_or(start, |i| i + token[i..].chars().next().map_or(1, char::len_utf8)).max(start);
    (&token[..start], &token[start..end], &token[end..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_words() {
        let lex = Lexicon::new();
        assert!(lex.words.len() > 500_000 && lex.words.split(|b| *b == b'\n').map(|w| w.strip_suffix(b"*").unwrap_or(w)).is_sorted());
        for w in ["The", "bridge", "happens", "figured", "stopped", "wolves", "don't", "can't", "I'm", "we're", "helmet", "Goblin", "zoos", "abandon", "Terraria", "ok"] {
            assert!(lex.known(w), "{w}");
        }
        for w in ["wouldsee", "t", "runancl", "zzz", "aaaa", "", "x", "arm\nor"] {
            assert!(!lex.known(w), "{w}");
        }
        assert!(lex.likely("Geralt") && lex.likely("Stormwind") && !lex.likely("qxzrt") && !lex.likely("ab1cd"));
    }

    #[test]
    fn better_reading_is_worth_more() {
        let lex = Lexicon::new();
        let good = "The bridge is gone. We have to find another way before the sun goes down.";
        assert!(lex.worth(good) > lex.worth("Thebridge isgone. We haveto find another waybefore the sun goes down."));
        assert!(lex.worth("I never thought I would see this place again.") > lex.worth("I never thought] wouldsee'this place again."));
        assert!(lex.worth("Who told you that?") > lex.worth("told you that?"));
        assert!(lex.worth("and Geralt went home") > lex.worth("and went home"), "незнакомое, но похожее на слово лучше, чем ничего");
        assert!(lex.worth("3 a.m. and I") > lex.worth("3 aim. and]"));
        assert_eq!(lex.worth("12:40 — 13:00"), 0);
        assert!(lex.worth("qxv zrtk") < 0 && lex.worth("xz-------z O") == 0);
    }

    #[test]
    fn english_in_russian_letters() {
        let lex = Lexicon::new();
        // Так русский распознаватель Windows читает английский текст (настоящие прочтения).
        for (read, right) in [
            ("Show тоге", "Show more"),
            ("Туре here to search", "Type here to search"),
            ("community streams оп Vk", "community streams on Vk"),
            ("lf уои meant something e]se", "If you meant something else"),
            ("popu]ar options include:", "popular options include:"),
            ("«Уои аге ту тап!»", "«You are my man!»"),
            ("tоld уоu, уоиг way", "told you, your way"),
            ("Аппа and Топу", "Anna and Tony"),
            ("The bridge is допе.", "The bridge is gone."),
            ("Listen to те carefully. lf something happens, гип and don't look back.", "Listen to me carefully. If something happens, run and don't look back."),
            ("I'll maКe it worth your while.", "I'll make it worth your while."),
            ("She was here this moming.", "She was here this morning."),
            ("never thought wouId see this place again.", "never thought would see this place again."),
            ("НЕLLО THЕRE", "HELLO THERE"),
        ] {
            assert_eq!(lex.mend(&lex.native(read)), right);
        }
        for keep in ["рус", "Видео", "2:39 дм", "Привет, как дела", "more", "ч. р"] {
            assert_eq!(lex.native(keep), keep);
        }
        assert_eq!(lex.english("Show тоге here, рус"), [8, 4, 3]);
        assert_eq!((lex.english("Who told you that?"), lex.english("I'm late.")), ([14, 0, 0], [6, 0, 0]));
        assert_eq!(lex.english("Привет, как дела")[0], 0);
        assert!({ let [known, _, other] = lex.english("Ich habe keine Ahnung, was du damit meinst"); known * 3 < other });
    }

    #[test]
    fn mends_what_is_clear() {
        let lex = Lexicon::new();
        for (read, right) in [
            ("Thebridge isgone. We haveto find another waybefore the sun goes down.", "The bridge is gone. We have to find another way before the sun goes down."),
            ("Ifsomethinghappens, runancl don't look back.", "If something happens, run and don't look back."),
            ("VVho told youthat?", "Who told you that?"),
            ("I never thought] wouldsee this place again.", "I never thought I would see this place again."),
            ("Nobody. I just figuredit out", "Nobody. I just figured it out"),
            ("run and don t look back. I m sure it s here, you ll see. We can t.", "run and don't look back. I'm sure it's here, you'll see. We can't."),
            ("ten t, section d and I d", "ten t, section d and I'd"),
            ("lt was dark, and lwill go", "It was dark, and I will go"),
            ("but Ijust left", "but I just left"),
            ("Itis late. Comeon, letme doit. Iwas inthe car.", "It is late. Come on, let me do it. I was in the car."),
            ("this isnot whatIwanted", "this is not what I wanted"),
            ("first line\nisgone", "first line\nis gone"),
        ] {
            assert_eq!(lex.mend(read), right);
        }
        // Имена, названия, редкие и незнакомые слова не трогаем.
        for keep in ["Bam! Hmm.", "Ian and Al", "Stormwind", "Geralt of Rivia", "manticore", "half-elf", "tome", "v0.35", "Level 12", "saar@home.com", "I'm late.", "—",
            "armor helmet traitor villain mayor bandit clay clown closet kneel primal", "Armor", "Villain", "in the Overwatch", "Overwatch is back", "to Inverness", "befor", "isten to", "Andrew", "[door opens]", "doc]", "see options] Next", "isMatch", "originalPositionFor", "Iran", "Ivan", "Ingrid and Justin", "Theon"] {
            assert_eq!(lex.mend(keep), keep);
        }
    }
}
