//! Частые английские слова — из словаря самой модели перевода (vocab.enru.spm.gz: слово и насколько оно частое).
//! По ним видно, похоже ли прочитанное на речь: из нескольких прочтений одного места берём то, где слов больше,
//! и чиним обычные промахи распознавания: «runancl» → «run and», «VVho» → «Who», «haveto» → «have to».
use std::collections::{HashMap, HashSet};
use std::io::Read;

pub struct Lexicon {
    words: HashMap<String, f32>,
    /// Тройки букв, какие бывают в английских словах («^co», «omp», «le$»): по ним видно, что незнакомое — всё-таки слово.
    threes: HashSet<[u8; 3]>,
}

/// Короткие куски в словаре модели — чаще приставки («pe», «co»), чем слова, поэтому слова до трёх букв — своим списком.
const SHORT: &str = " a i am an as at be by do go he hi if in is it me my no of oh ok on or so to tv uh um up us we ah eh ha ow id pc vs mr ms dr \
 ace act add age ago aid aim air all and any arm art ash ask ate axe bad bag ban bar bat bay bed bee beg bet bid big bit bow box boy bug bus but buy bye \
 can cap car cat cop cow cry cup cut dad day den did die dig doc dog dry due ear eat egg elf end era eve eye fan far fat fed fee few fit fix fly fog for fox \
 fun gap gas gem get god got gun guy had has hat her hey hid him his hit hop hot how hug huh ice ill inn its jam jar jaw jet job joy key kid kit lab lap law \
 lay led leg let lid lie lip lit log lot low mad man map may men met mix mom mud nah net new nor not now nut oak odd off oil old one orb ore our out owe owl \
 own pad pal pan pay pen pet pie pig pin pit pop pot pub put ram ran rat raw ray red rid rip rob rod row rub rug run sad sat saw say sea see set sex she shy \
 sin sir sit six sky son spy sue sum sun tab tag tap tax tea ten the tie tin tip toe ton too top toy try two use van via vow war was way web wet who why wig \
 win wit won wow yep yes yet you zip ";

/// Служебные слова встречаются в каждой фразе: только с ними имеет смысл разнимать слипшееся.
/// «Haveto» — «have to», а «Stormwind» пусть остаётся названием.
const OFTEN: f32 = -8.7;

/// Так распознаватель путает буквы: что вышло → что было.
const SLIPS: [(&str, &str); 12] = [("cl", "d"), ("rn", "m"), ("vv", "w"), ("VV", "W"), ("0", "o"), ("1", "l"), ("l", "I"), ("]", "I"), ("|", "I"), ("€", "e"), ("5", "s"), ("ii", "n")];

impl Lexicon {
    pub fn from_gz(gz: &[u8]) -> Option<Lexicon> {
        let mut raw = Vec::new();
        flate2::read::GzDecoder::new(gz).read_to_end(&mut raw).ok()?;
        Lexicon::from_spm(&raw)
    }

    /// Файл SentencePiece: список кусков слов, у каждого — вес. Нам нужны целые слова: они начинаются со знака «▁».
    pub fn from_spm(raw: &[u8]) -> Option<Lexicon> {
        let mut words = HashMap::new();
        let mut at = 0;
        while at < raw.len() {
            let (field, body) = next_field(raw, &mut at)?;
            let (1, Value::Bytes(piece)) = (field, body) else { continue };
            let (mut text, mut weight, mut i) = ("", 0f32, 0);
            while i < piece.len() {
                match next_field(piece, &mut i)? {
                    (1, Value::Bytes(b)) => text = std::str::from_utf8(b).unwrap_or(""),
                    (2, Value::Four(b)) => weight = f32::from_le_bytes(b),
                    _ => {}
                }
            }
            if let Some(word) = text.strip_prefix('▁').filter(|w| !w.is_empty() && w.chars().all(|c| c.is_ascii_alphabetic())) {
                let best = words.entry(word.to_ascii_lowercase()).or_insert(f32::MIN);
                *best = best.max(weight);
            }
        }
        words.retain(|w: &String, _| w.len() > 3 || SHORT.contains(&format!(" {w} ")));
        if words.len() < 100 {
            return None;
        }
        for w in SHORT.split_whitespace() {
            words.entry(w.to_string()).or_insert(-10.0);
        }
        let threes = words.keys().flat_map(|w| threes_of(w)).collect();
        Some(Lexicon { words, threes })
    }

    /// Незнакомое, но похоже на слово: только буквы и ни одной невозможной тройки. «compile» — да, «opifpelts» — нет.
    fn likely(&self, word: &str) -> bool {
        let w = word.to_ascii_lowercase();
        w.len() > 3 && w.bytes().all(|b| b.is_ascii_lowercase()) && threes_of(&w).iter().all(|t| self.threes.contains(t))
    }

    /// Насколько частое слово (0 — самое частое, −12 — редкое); None — такого нет. Формы и сокращения считаем по основе.
    fn known(&self, word: &str) -> Option<f32> {
        let w = word.to_ascii_lowercase();
        if let Some(weight) = self.words.get(&w) {
            return Some(*weight);
        }
        if let Some((head, tail)) = w.split_once('\'') {
            return match (head, tail) {
                ("won" | "can" | "ain" | "shan", "t") => Some(-8.0),
                (head, "t") => self.words.get(head.strip_suffix('n')?).copied(),
                (head, "s" | "m" | "re" | "ve" | "ll" | "d" | "") => self.words.get(head).copied(),
                _ => None,
            };
        }
        let base = |cut: &str, add: &str| w.strip_suffix(cut).filter(|b| b.len() > 2).and_then(|b| self.words.get(&format!("{b}{add}"))).copied();
        let twice = |cut: &str| {
            let b = w.strip_suffix(cut)?;                     // stopped → stop
            let mut letters = b.chars().rev();
            let (a, c) = (letters.next()?, letters.next()?);
            (a == c && b.len() > 3).then(|| self.words.get(&b[..b.len() - 1])).flatten().copied()
        };
        base("s", "").or_else(|| base("es", "")).or_else(|| base("ies", "y")).or_else(|| base("ed", "")).or_else(|| base("ed", "e")).or_else(|| base("ied", "y"))
            .or_else(|| base("ing", "")).or_else(|| base("ing", "e")).or_else(|| base("ly", "")).or_else(|| base("er", "")).or_else(|| base("er", "e")).or_else(|| base("est", ""))
            .or_else(|| twice("ed")).or_else(|| twice("ing"))
            .map(|weight| weight - 1.0)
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
                } else if !odd && core.split('-').all(|w| self.known(&w.replace('’', "'")).is_some()) {
                    letters
                } else if !odd && core.split(['-', '\'', '’']).all(|w| w.len() < 3 || self.likely(w)) && one_case(core) {
                    letters / 3
                } else {
                    -letters - 1
                }
            })
            .sum()
    }

    /// Починить слова, которых нет в словаре, если понятно, что это было. Не понятно — оставить как есть.
    pub fn mend(&self, text: &str) -> String {
        text.split('\n')
            .map(|line| {
                let mut words: Vec<String> = Vec::new();
                for token in line.split(' ') {
                    match words.last_mut() {
                        Some(before) if self.tail(before, token) => before.extend(["'", token]),
                        _ => words.push(self.mend_word(token)),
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
                "t" => self.known(&format!("{head}'t")).is_some(),
                "s" => self.known(&head).is_some(),
                "m" => head == "i",
                "re" => one("you we they who what there"),
                "ll" => one("i you he she it we they that who there what"),
                "ve" => one("i you we they who would could should might must"),
                "d" => one("i you he she it we they who that there"),
                _ => false,
            }
    }

    fn mend_word(&self, token: &str) -> String {
        // «thought]» — это «thought I»: одинокая палочка прилипла к слову.
        if let Some(word) = token.strip_suffix([']', '|']).filter(|w| !w.contains('[') && self.known(w).is_some()) {
            return format!("{word} I");
        }
        let (head, core, tail) = parts(token);
        let core = core.replace('’', "'");
        if core.chars().filter(|c| c.is_alphabetic()).count() < 2 || core.contains(['-', '.', ',', '/', '@']) || self.known(&core).is_some() {
            return token.to_string();
        }
        let sure = |word: &str| self.known(word).map(|_| word.to_string()).or_else(|| self.split(word));
        if let Some(good) = self.split(&core) {
            return format!("{head}{good}{tail}");
        }
        for (wrong, right) in SLIPS {
            for (i, _) in core.match_indices(wrong) {
                let fixed = format!("{}{right}{}", &core[..i], &core[i + wrong.len()..]);
                if let Some(good) = sure(&fixed) {
                    return format!("{head}{good}{tail}");
                }
            }
        }
        token.to_string()
    }

    /// Слипшиеся слова: «Ifsomethinghappens» → «If something happens». Без служебного слова не разнимаем («Stormwind»),
    /// а два обычных подряд признаём только длинные: «something happens», но не «fire wood».
    fn split(&self, word: &str) -> Option<String> {
        if !word.is_ascii() || word.len() < 5 {      // короткое — чаще своё слово: tome, toad, atom
            return None;
        }
        // Лучшее разбиение начала длины i: сумма весов и где начинается последнее слово.
        let mut best: Vec<Option<(f32, usize, f32)>> = vec![None; word.len() + 1];
        best[0] = Some((0.0, 0, 0.0));
        for end in 1..=word.len() {
            for start in 0..end {
                let Some((sum, _, before)) = best[start] else { continue };
                let piece = &word[start..end];
                let lone = piece.len() == 1 && !matches!(piece, "I" | "a");
                let Some(weight) = self.known(piece).filter(|_| !lone) else { continue };
                // Заглавная посреди слова — начало нового; заглавное начало — только у служебного слова: «Thebridge», но не «Stormwind».
                if piece.chars().skip(1).any(|c| c.is_uppercase()) || (start == 0 && word.starts_with(char::is_uppercase) && end < word.len() && weight < OFTEN) {
                    continue;
                }
                let last = best[start].map_or(0, |(_, from, _)| start - from);
                if start > 0 && weight < OFTEN && before < OFTEN && (piece.len() < 5 || last < 5) {
                    continue;
                }
                let total = sum + weight - 1.5;
                if best[end].map_or(true, |(had, _, _)| total > had) {
                    best[end] = Some((total, start, weight));
                }
            }
        }
        let mut cuts = Vec::new();
        let mut end = word.len();
        while end > 0 {
            let (_, start, _) = best[end]?;
            cuts.push(&word[start..end]);
            end = start;
        }
        cuts.reverse();
        let often = cuts.iter().filter(|w| self.known(w).is_some_and(|weight| weight >= OFTEN)).count();
        (cuts.len() > 1 && cuts.len() < 7 && often > 0).then(|| cuts.join(" "))
    }
}

fn threes_of(word: &str) -> Vec<[u8; 3]> {
    let edged: Vec<u8> = std::iter::once(b'^').chain(word.bytes()).chain(std::iter::once(b'$')).collect();
    edged.windows(3).map(|w| [w[0], w[1], w[2]]).collect()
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

enum Value<'a> {
    Bytes(&'a [u8]),
    Four([u8; 4]),
    Other,
}

/// Следующее поле protobuf: номер и значение.
fn next_field<'a>(raw: &'a [u8], at: &mut usize) -> Option<(u64, Value<'a>)> {
    let tag = varint(raw, at)?;
    let value = match tag & 7 {
        0 => {
            varint(raw, at)?;
            Value::Other
        }
        1 => {
            *at += 8;
            Value::Other
        }
        2 => {
            let n = varint(raw, at)? as usize;
            let body = raw.get(*at..at.checked_add(n)?)?;
            *at += n;
            Value::Bytes(body)
        }
        5 => {
            let b = raw.get(*at..*at + 4)?;
            *at += 4;
            Value::Four([b[0], b[1], b[2], b[3]])
        }
        _ => return None,
    };
    Some((tag >> 3, value))
}

fn varint(raw: &[u8], at: &mut usize) -> Option<u64> {
    let mut value = 0u64;
    for shift in (0..64).step_by(7) {
        let b = *raw.get(*at)?;
        *at += 1;
        value |= u64::from(b & 127) << shift;
        if b < 128 {
            return Some(value);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Маленький словарь в том же виде, в каком он лежит в файле модели.
    fn small() -> Lexicon {
        let often = "the a i to and is it in of on you we they he she that this have not do if but so what who are was my me your for with be will can all at from as there how when where why no or an way before would see";
        let rare = "bridge go gone find another sun down tell told thought place again never look back run something happen listen careful figure stop time late out just nobody truth hold storm wind force for age man or tome help work thing compare pile impish";
        let mut raw = Vec::new();
        let mut piece = |word: &str, weight: f32| {
            let text = format!("▁{word}");
            let mut body = vec![0x0a, text.len() as u8];
            body.extend(text.as_bytes());
            body.push(0x15);
            body.extend(weight.to_le_bytes());
            raw.extend([0x0a, body.len() as u8]);
            raw.extend(body);
        };
        often.split(' ').enumerate().for_each(|(i, w)| piece(w, -4.0 - i as f32 * 0.05));
        rare.split(' ').filter(|w| !often.split(' ').any(|o| o == *w)).for_each(|w| piece(w, -9.5));
        (0..40).for_each(|i| piece(&format!("zz{}", ["a", "b", "c", "d", "e", "f", "g", "h"][i % 8].repeat(i / 8 + 1)), -11.0));
        Lexicon::from_spm(&raw).unwrap()
    }

    #[test]
    fn reads_the_vocabulary() {
        let lex = small();
        assert!(lex.known("The").is_some() && lex.known("bridge").is_some());
        assert!(lex.known("happens").is_some() && lex.known("figured").is_some() && lex.known("stopped").is_some() && lex.known("carefully").is_some());
        assert!(lex.known("don't").is_some() && lex.known("can't").is_some() && lex.known("I'm").is_some() && lex.known("we're").is_some());
        assert!(lex.known("wouldsee").is_none() && lex.known("t").is_none() && lex.known("runancl").is_none());
        assert!(Lexicon::from_spm(b"").is_none() && Lexicon::from_spm(b"\x0a\xff").is_none() && Lexicon::from_gz(b"not gz").is_none());
    }

    #[test]
    fn better_reading_is_worth_more() {
        let lex = small();
        let good = "The bridge is gone. We have to find another way before the sun goes down.";
        assert!(lex.worth(good) > lex.worth("Thebridge isgone. We haveto find another waybefore the sun goes down."));
        assert!(lex.worth("I never thought I would see this place again.") > lex.worth("I never thought] wouldsee'this place again."));
        assert!(lex.worth("Who told you that?") > lex.worth("told you that?"));
        assert!(lex.worth("why this thing won't compile.") > lex.worth("why this thing"), "незнакомое, но похожее на слово лучше, чем ничего");
        assert!(lex.worth("3 a.m. and I") > lex.worth("3 aim. and]"));
        assert_eq!(lex.worth("12:40 — 13:00"), 0);
        assert!(lex.worth("qxv zrtk") < 0);
    }

    #[test]
    fn mends_what_is_clear() {
        let lex = small();
        assert_eq!(lex.mend("Thebridge isgone. We haveto find another waybefore the sun goes down."), "The bridge is gone. We have to find another way before the sun goes down.");
        assert_eq!(lex.mend("Ifsomethinghappens, runancl don't look back."), "If something happens, run and don't look back.");
        assert_eq!(lex.mend("VVho told youthat?"), "Who told you that?");
        assert_eq!(lex.mend("I never thought] wouldsee this place again."), "I never thought I would see this place again.");
        assert_eq!(lex.mend("Nobody. I just figuredit out"), "Nobody. I just figured it out");
        assert_eq!(lex.mend("run and don t look back. I m sure it s here, you ll see. We can t."), "run and don't look back. I'm sure it's here, you'll see. We can't.");
        assert_eq!(lex.mend("ten t, section d and I d"), "ten t, section d and I'd");
        // Имена, названия и незнакомые слова не трогаем.
        for keep in ["Stormwind", "Geralt of Rivia", "manticore", "half-elf", "tome", "v0.35", "Level 12", "saar@home.com", "I'm late.", "—"] {
            assert_eq!(lex.mend(keep), keep);
        }
        assert_eq!(lex.mend("first line\nisgone"), "first line\nis gone");
    }
}
