//! Речь в текст на самом ПК: где в звуке кончилась фраза и разговор со слухом — программой saar-voice (ветка voice).
//! Она отдельная: пока никто не диктует, её нет, и модель (386 МБ памяти) ничего не занимает.
use crate::model::{Model, Piece};
use crate::say;
use serde::Deserialize;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{Arc, Mutex};

/// Таким звук понимает модель: один канал, столько отсчётов в секунду.
pub const RATE: usize = 16_000;

/// Программа и модель из выпуска voice-1. Модель — NVIDIA Parakeet, доученная Moondream (CC-BY-4.0), программа — transcribe.cpp (MIT).
pub const EARS: Model = Model {
    from: "https://github.com/LGF5411/Saar/releases/download/voice-1/",
    files: &[
        Piece { name: "saar-voice.exe", size: 4_664_832, sha256: "5140f02fe58f05739c0309b44d808a486860f18cc5c0294913f7b65b296a1822" },
        Piece { name: "parakeet-ultra-Q4_K_M.gguf", size: 486_280_096, sha256: "c69b7a5f9071a7afd8a1818ef7ae542c386c4b01ed0cac380c19a99947646bf9" },
    ],
};

/* ---------- фразы ---------- */

/// Кадр, у которого меряется громкость: 20 мс.
const FRAME: usize = RATE / 50;
/// По стольким последним кадрам видно, какая здесь тишина и какой голос: 8 секунд.
const LOOK_BACK: usize = 400;
/// Меньше стольких кадров голоса — щелчок или вздох, а не слово.
const WORD: usize = 8;

/// Режет поток речи на фразы по паузам. Тишину не копит; говорят без передышки — режет в самом тихом месте.
pub struct Phrases {
    sound: Vec<f32>,
    /// Громкость каждого кадра в `sound`, дБ.
    loud: Vec<f32>,
    /// То же за последние секунды, вместе с тем, что уже отдано.
    past: std::collections::VecDeque<f32>,
    /// Сколько кадров тишины кончают фразу и сколько кадров в ней бывает.
    pause: usize,
    longest: usize,
    /// Громче этого — не выбрасываем, даже если рядом говорили куда громче, дБ.
    keep: f32,
}

impl Phrases {
    /// `pause` и `longest` — в секундах.
    pub fn new(pause: f32, longest: f32) -> Self {
        let frames = |secs: f32| (secs * RATE as f32) as usize / FRAME;
        Self { sound: Vec::new(), loud: Vec::new(), past: Default::default(), pause: frames(pause), longest: frames(longest), keep: 0.0 }
    }

    /// Не терять тихое: после взрыва в кино шёпот тоже речь. Тогда тишина — только то, что тише `db`, а паузы ищем как раньше.
    pub fn keeping(self, db: f32) -> Self {
        Self { keep: db, ..self }
    }

    pub fn push(&mut self, new: &[f32]) {
        self.sound.extend_from_slice(new);
        while (self.loud.len() + 1) * FRAME <= self.sound.len() {
            let at = self.loud.len() * FRAME;
            let db = decibels(&self.sound[at..at + FRAME]);
            self.loud.push(db);
            self.past.push_back(db);
            if self.past.len() > LOOK_BACK {
                self.past.pop_front();
            }
        }
        // Пока молчат, держим только последние 0,4 с: с них начнётся слово.
        if self.sounds(0) == 0 && self.loud.len() > 20 {
            self.cut(self.loud.len() - 20);
        }
    }

    /// Фраза договорена (или стала слишком длинной) — вот её звук.
    pub fn take(&mut self) -> Option<Vec<f32>> {
        let n = self.loud.len();
        if n > self.pause && self.voiced(0, n) >= WORD && self.voiced(n - self.pause, n) == 0 {
            // Половина паузы остаётся фразе, половина — началу следующей.
            return Some(self.cut(n - self.pause / 2));
        }
        if n >= self.longest {
            let from = n / 3;
            let calm = |at: usize| self.loud[at..at + 6].iter().sum::<f32>();
            let at = (from..n - 6).min_by(|a, b| calm(*a).total_cmp(&calm(*b)))?;
            return Some(self.cut(at + 3));
        }
        None
    }

    /// Что ещё договаривают: звук с начала фразы.
    pub fn open(&self) -> Option<&[f32]> {
        (self.sounds(0) >= WORD).then_some(&self.sound[..])
    }

    /// Сколько отсчётов сейчас в руках: вместе с тишиной, с которой начнётся слово.
    pub fn held(&self) -> usize {
        self.sound.len()
    }

    /// Больше ничего не скажут: последняя фраза, если она есть. Здесь хватает и короткого тихого «да»: слушать просили нарочно.
    pub fn finish(&mut self) -> Option<Vec<f32>> {
        let any = self.voiced(0, self.loud.len()) >= WORD / 2;
        self.loud.clear();
        any.then(|| std::mem::take(&mut self.sound)).or_else(|| {
            self.sound.clear();
            None
        })
    }

    /// После стольких отсчётов от начала фразы больше не говорили.
    pub fn silent_after(&self, samples: usize) -> bool {
        self.sounds((samples / FRAME).min(self.loud.len())) == 0
    }

    /// Выбросить начало фразы: эти слова уже услышаны. Ответ — сколько отсчётов выброшено.
    pub fn skip(&mut self, samples: usize) -> usize {
        self.cut((samples / FRAME).min(self.loud.len())).len()
    }

    /// Говорили ли после стольких отсчётов от начала фразы.
    pub fn voice_after(&self, samples: usize) -> bool {
        self.voiced((samples / FRAME).min(self.loud.len()), self.loud.len()) >= WORD
    }

    /// Замолчали: столько отсчётов от начала фразы до конца паузы — той её части, по которой видно, что это пауза.
    pub fn hushed(&self) -> Option<usize> {
        let line = self.line();
        let still = self.loud.iter().rposition(|db| *db > line).map_or(0, |at| at + 1) + self.pause;
        (still <= self.loud.len()).then_some(still * FRAME)
    }

    /// Насколько громко говорят сейчас, от 0 до 1, — для волны на капсуле. Тихий микрофон качает её так же, как громкий.
    pub fn loudness(&self) -> f32 {
        let line = self.line();
        let now = self.past.iter().rev().take(3).copied().fold(-100.0, f32::max);
        let top = self.past.iter().copied().fold(line + 15.0, f32::max);
        ((now - line) / (top - line)).clamp(0.0, 1.0)
    }

    fn cut(&mut self, frames: usize) -> Vec<f32> {
        self.loud.drain(..frames);
        self.sound.drain(..frames * FRAME).collect()
    }

    /// Сколько кадров с голосом. Голос — заметно громче здешней тишины: у каждого микрофона и каждой комнаты она своя.
    fn voiced(&self, from: usize, to: usize) -> usize {
        let line = self.line();
        self.loud[from..to].iter().filter(|db| **db > line).count()
    }

    /// Сколько кадров с этого места — не тишина: голос или то, что велено беречь.
    fn sounds(&self, from: usize) -> usize {
        let line = self.line().min(self.keep);
        self.loud[from..].iter().filter(|db| **db > line).count()
    }

    fn line(&self) -> f32 {
        line(self.past.iter().copied().collect())
    }
}

/// Громче этого — голос, тише — здешняя тишина. По громкости кадров, дБ.
fn line(mut loud: Vec<f32>) -> f32 {
    if loud.len() < 25 {
        return -60.0;
    }
    loud.sort_by(f32::total_cmp);
    let (calm, voice) = (loud[loud.len() / 10], loud[loud.len() * 19 / 20]);
    // Громче −32 дБ — уже не тишина: значит, говорят без единой паузы. А ниже −75 дБ голоса не бывает и у самого тихого микрофона.
    (calm + 6f32.max((voice - calm) * 0.35)).clamp(-75.0, -32.0)
}

/// Громкость куска звука в децибелах: 0 — громче некуда, −100 — тишина.
pub fn decibels(sound: &[f32]) -> f32 {
    let power = sound.iter().map(|s| s * s).sum::<f32>() / sound.len().max(1) as f32;
    (10.0 * power.log10()).max(-100.0)
}

/// Громкость голоса в куске звука: громче неё — одна двадцатая кадров.
pub fn level(sound: &[f32]) -> f32 {
    let mut loud: Vec<f32> = sound.chunks(FRAME).map(decibels).collect();
    loud.sort_by(f32::total_cmp);
    loud.get(loud.len() * 19 / 20).copied().unwrap_or(-100.0)
}

/// На столько тише голоса — уже не слова. Шёпот после обычной речи тише её децибел на двадцать.
const FAINT: f32 = 24.0;
/// В стуке, кашле и шорохе модель находит слово-другое, а столько подряд — уже речь.
const SPEECH: usize = 4;
/// Так модель пишет вздох, смешок и шорох. Буквы подряд — одной: «Ooh», «HAHHHH».
const SIGHS: [&str; 12] = ["ah", "ha", "hah", "haha", "hm", "huh", "m", "mhm", "oh", "uh", "um", "yeah"];

/// Чей голос в этой диктовке: как громко и на каком языке. Модель умеет находить слова и в шорохе: в полутора секундах
/// почти тишины после русской фразы она услышала «Ha ha ha», а в тихих кусках записей — «Yeah.» (23.12).
#[derive(Clone)]
pub struct Voice {
    /// Как громко говорят — и по целой ли фразе это известно: по одному слову мог научить и громкий стук.
    level: Option<(f32, bool)>,
    english: bool,
}

impl Voice {
    /// `english` — чего ждать, пока ничего не сказано.
    pub fn new(english: bool) -> Self {
        Self { level: None, english }
    }

    /// Текст, услышанный в куске такой громкости. Пусто — это были не слова.
    pub fn sift(&mut self, level: f32, text: String) -> String {
        let short = |word: &str| {
            let mut letters: Vec<char> = word.to_lowercase().chars().collect();
            letters.dedup();
            letters.into_iter().collect::<String>()
        };
        let words: Vec<String> = text.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty()).map(short).collect();
        let long = words.len() >= SPEECH;
        // После целой фразы намного тише — уже не этот голос: сосед, телевизор, видео в наушниках.
        let faint = self.level.is_some_and(|(voice, sure)| level < voice - FAINT && (sure || !long));
        let sigh = !self.english && words.iter().all(|word| SIGHS.contains(&word.as_str()));
        if text.is_empty() || faint || sigh {
            return String::new();
        }
        if long || !self.level.is_some_and(|(_, sure)| sure) {
            self.level = Some((level, long));
        }
        self.english = !text.chars().any(|c| c.is_alphabetic() && !c.is_ascii());
        text
    }
}

/* ---------- текст ---------- */

/// Всё сказанное одной строкой. Одна короткая фраза — без точки: её ставят в чат или в поиск, а не в письмо.
pub fn joined(phrases: &[String]) -> String {
    let text = phrases.iter().map(|p| p.trim()).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ");
    let one = !text.trim_end_matches('.').contains(['.', '!', '?', '…']);
    match text.strip_suffix('.') {
        Some(short) if one && !short.ends_with('.') && short.split_whitespace().count() <= 6 => short.to_string(),
        _ => text,
    }
}

/* ---------- слух ---------- */

/// Иногда модель пишет, как слышит: «лжот», «учот». Русские слова так не кончаются («чот» само по себе — не в счёт),
/// а переводчик таких не знает: из «лжот ли человек» пропадала сама ложь (25.12).
fn spelled(text: &str) -> String {
    let fix = |piece: &str| {
        let word = piece.trim_end_matches(|c: char| !c.is_alphabetic());
        let start = word.strip_suffix("от").filter(|start| start.ends_with(['ж', 'ч']) && start.chars().count() > 1);
        start.map_or_else(|| piece.to_string(), |start| format!("{start}ет{}", &piece[word.len()..]))
    };
    text.split_inclusive(|c: char| !c.is_alphabetic()).map(fix).collect()
}

/// Почему не слышно.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deaf {
    /// Микрофона нет.
    None,
    /// Windows не разрешает программам микрофон.
    Denied,
    /// Микрофон целиком занят другой программой.
    Busy,
    /// Отключили посреди фразы.
    Lost,
    /// Код ошибки Windows.
    Other(i32),
}

impl Deaf {
    pub fn from_code(code: i32) -> Self {
        match code as u32 {
            0x8007_0490 => Deaf::None,                 // ERROR_NOT_FOUND
            0x8007_0005 => Deaf::Denied,               // E_ACCESSDENIED
            0x8889_000A => Deaf::Busy,                 // AUDCLNT_E_DEVICE_IN_USE
            0x8889_0004 | 0x8889_0026 => Deaf::Lost,   // AUDCLNT_E_DEVICE_INVALIDATED, AUDCLNT_E_RESOURCES_INVALIDATED
            _ => Deaf::Other(code),
        }
    }

    /// Для страницы: слова — у неё.
    pub fn name(self) -> String {
        match self {
            Deaf::None => "none".into(),
            Deaf::Denied => "denied".into(),
            Deaf::Busy => "busy".into(),
            Deaf::Lost => "lost".into(),
            Deaf::Other(code) => format!("{:08X}", code as u32),
        }
    }
}

/// Потянет ли процессор: программе нужны команды, которые есть у всех с 2013 года. Спросить раньше, чем качать полгигабайта.
pub fn able() -> bool {
    #[cfg(target_arch = "x86_64")]
    let able = is_x86_feature_detected!("avx2") && is_x86_feature_detected!("fma") && is_x86_feature_detected!("f16c") && is_x86_feature_detected!("bmi2");
    #[cfg(not(target_arch = "x86_64"))]
    let able = false;
    able
}

/// Что услышала программа: текст и время каждого слова (мс от начала куска).
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Heard {
    pub text: String,
    #[serde(default)]
    pub words: Vec<(i64, i64, String)>,
    #[serde(default)]
    pub ms: u64,
    /// Самое долгое место, где говорили, а слов нет, — в кадрах.
    #[serde(skip)]
    pub(crate) missed: usize,
}

/// Столько голоса без единого слова — модель пропустила речь.
const MISSED: usize = 40;

impl Heard {
    /// Когда кончилось последнее слово, мс.
    pub fn end(&self) -> i64 {
        self.words.last().map_or(0, end)
    }

    /// Говорили почти секунду, а слов там нет: лучше послушать ещё раз.
    pub fn missed(&self) -> bool {
        self.missed >= MISSED
    }

    /// Последнее слово договорено: после него в этом куске звука ещё что-то есть. Иначе модель могла услышать его обрывок.
    pub fn full(&self, samples: usize) -> bool {
        self.words.is_empty() || self.end() + 240 <= (samples * 1000 / RATE) as i64
    }
}

/// Когда кончилось слово, мс. Его конец модель тянет в тишину, иногда на секунду, — поэтому не дольше, чем такое слово говорят.
fn end((from, to, word): &(i64, i64, String)) -> i64 {
    (*to).min(from + 120 + 70 * letters(word))
}

/// Самое долгое место в звуке, где есть голос, а слов нет, — в кадрах.
fn missed(sound: &[f32], words: &[(i64, i64, String)]) -> usize {
    const NEAR: i64 = 250; // время слова модель знает не точнее
    let loud: Vec<f32> = sound.chunks_exact(FRAME).map(decibels).collect();
    let line = line(loud.clone());
    let frame = |ms: i64| (ms.max(0) as usize / 20).min(loud.len());
    let starts = words.iter().map(|w| frame(w.0 - NEAR)).chain([loud.len()]);
    let ends = std::iter::once(0).chain(words.iter().map(|w| frame(end(w) + NEAR)));
    let voice = |(from, to): (usize, usize)| loud.get(from..to).map_or(0, |gap| gap.iter().filter(|db| **db > line).count());
    ends.zip(starts).map(voice).max().unwrap_or(0)
}

/// Сколько букв в слове на слух: «150» пишут тремя знаками, а говорят целую секунду.
fn letters(word: &str) -> i64 {
    word.chars().map(|c| if c.is_ascii_digit() { 5 } else if "%$€£№&+".contains(c) { 8 } else { 1 }).sum()
}

/// Запущенная программа. Пропала переменная — программа закрыта, память вернулась.
pub struct Ears {
    child: Arc<Mutex<Child>>,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}

/// Выключатель: закрывает программу, даже если она задумалась и `hear` ещё ждёт ответа.
pub struct Switch(Arc<Mutex<Child>>);

impl Switch {
    pub fn off(&self) {
        let _ = self.0.lock().unwrap().kill();
    }
}

impl Ears {
    /// Запустить. Слушать можно после `ready`. `gently` — уступать другим программам.
    pub fn open(dir: &Path, gently: bool) -> Result<Self, String> {
        Self::start(&EARS.checked(dir, 0)?, &dir.join(EARS.files[1].name), gently)
    }

    /// То же, но программа и модель названы прямо: так слух пробуют без Windows (examples/captions.rs).
    pub fn start(program: &Path, model: &Path, gently: bool) -> Result<Self, String> {
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get() / 2).clamp(2, 8);
        let mut cmd = Command::new(program);
        cmd.arg(model).arg(threads.to_string());
        cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // CREATE_NO_WINDOW и, если не к спеху, BELOW_NORMAL_PRIORITY_CLASS.
            cmd.creation_flags(0x0800_0000 | if gently { 0x4000 } else { 0 });
        }
        #[cfg(not(windows))]
        let _ = gently;
        let mut child = cmd.spawn().map_err(|e| say!("программа не запустилась: {e}", "the program did not start: {e}"))?;
        let (Some(input), Some(output)) = (child.stdin.take(), child.stdout.take()) else { return Err("pipe".into()) };
        Ok(Self { child: Arc::new(Mutex::new(child)), input, output: BufReader::new(output) })
    }

    /// Дождаться, пока прочитается модель: из кэша — треть секунды, с диска в первый раз — несколько секунд.
    pub fn ready(&mut self) -> Result<(), String> {
        answer(&mut self.output).map(drop)
    }

    /// Превратить кусок звука в текст.
    pub fn hear(&mut self, sound: &[f32]) -> Result<Heard, String> {
        self.listen(sound, 0, BEFORE)
    }

    /// То же для диктовки, где каждое слово на счету. Говорить начали раньше, чем открылся микрофон, — и кусок, начатый с полуслова,
    /// модель изредка пропускает до следующего предложения, а то и весь. Тогда послушать ещё раз, с другим началом.
    pub fn hear_all(&mut self, sound: &[f32]) -> Result<Heard, String> {
        let mut best = self.hear(sound)?;
        for (skip, before) in AGAIN {
            if !best.missed() {
                break;
            }
            let heard = self.listen(sound, skip, before)?;
            if heard.missed < best.missed {
                best = heard;
            }
        }
        Ok(best)
    }

    /// Послушать без первых `skip` отсчётов и с такой тишиной впереди.
    fn listen(&mut self, sound: &[f32], skip: usize, before: usize) -> Result<Heard, String> {
        ask(&mut self.input, &prepared(&sound[skip.min(sound.len())..], before)).map_err(|e| say!("программа закрылась: {e}", "the program closed: {e}"))?;
        let mut heard: Heard = serde_json::from_value(answer(&mut self.output)?).map_err(|e| e.to_string())?;
        let shift = (skip as i64 - before as i64) * 1000 / RATE as i64;
        heard.words.iter_mut().for_each(|w| *w = ((w.0 + shift).max(0), (w.1 + shift).max(0), spelled(&w.2)));
        heard.text = spelled(&heard.text);
        heard.missed = missed(sound, &heard.words);
        Ok(heard)
    }

    pub fn switch(&self) -> Switch {
        Switch(self.child.clone())
    }
}

impl Drop for Ears {
    fn drop(&mut self) {
        let mut child = self.child.lock().unwrap();
        let _ = child.kill();
        let _ = child.wait();
    }
}

/// Столько тишины добавляем перед словами. Кусок, который начался прямо посреди слова, модель без неё могла не услышать вовсе:
/// 5 пустых ответов из 24, с ней — ни одного (23.12).
const BEFORE: usize = RATE / 5;
/// А если модель всё равно пропустила речь — с другим началом: без стольких отсчётов и с такой тишиной.
const AGAIN: [(usize, usize); 2] = [(0, RATE / 2), (RATE / 10, BEFORE)];

/// Звук в том виде, в каком его лучше слышно: с тишиной впереди, а тихий — громче.
fn prepared(sound: &[f32], before: usize) -> Vec<f32> {
    let peak = sound.iter().fold(0.0, |top: f32, s| top.max(s.abs()));
    let gain = if peak > 0.0 { (0.5 / peak).clamp(1.0, 300.0) } else { 1.0 };
    std::iter::repeat(0.0).take(before).chain(sound.iter().map(|s| s * gain)).collect()
}

fn ask(input: &mut impl Write, sound: &[f32]) -> std::io::Result<()> {
    let mut bytes = Vec::with_capacity(4 + sound.len() * 4);
    bytes.extend((sound.len() as u32).to_le_bytes());
    sound.iter().for_each(|s| bytes.extend(s.to_le_bytes()));
    input.write_all(&bytes)?;
    input.flush()
}

fn answer(output: &mut impl BufRead) -> Result<serde_json::Value, String> {
    let mut line = String::new();
    let read = output.read_line(&mut line).map_err(|e| e.to_string())?;
    if read == 0 {
        return Err(say!("программа закрылась сама", "the program closed by itself"));
    }
    let said: serde_json::Value = serde_json::from_str(&line).map_err(|e| e.to_string())?;
    match said["error"].as_str() {
        Some("cpu") => Err(say!("процессору не хватает команд AVX2", "the processor has no AVX2")),
        Some(error) => Err(error.to_string()),
        None => Ok(said),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Тон — «голос», почти ноль — «тишина» с шумом комнаты.
    fn sound(secs: f32, volume: f32) -> Vec<f32> {
        let mut noise = 7u32;
        (0..(secs * RATE as f32) as usize)
            .map(|i| {
                noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (i as f32 * 0.12).sin() * volume + (noise as f32 / u32::MAX as f32 - 0.5) * 0.002
            })
            .collect()
    }

    /// Подаёт звук, как микрофон, — по 40 мс — и собирает длины фраз в секундах.
    fn split(p: &mut Phrases, parts: &[(f32, f32)]) -> Vec<f32> {
        let mut out = Vec::new();
        for (secs, volume) in parts {
            for piece in sound(*secs, *volume).chunks(640) {
                p.push(piece);
                out.extend(p.take().map(|s| (s.len() as f32 / RATE as f32 * 10.0).round() / 10.0));
            }
        }
        out
    }

    #[test]
    fn phrases_end_at_pauses() {
        let mut p = Phrases::new(0.7, 20.0);
        let got = split(&mut p, &[(1.5, 0.0), (2.0, 0.2), (0.3, 0.0), (1.0, 0.2), (1.2, 0.0), (1.4, 0.2)]);
        // Молчание до речи не копится, короткая заминка фразу не рвёт.
        assert_eq!(got.len(), 1, "{got:?}");
        assert!((got[0] - 4.1).abs() < 0.3, "{got:?}");
        let rest = p.finish().unwrap().len() as f32 / RATE as f32;
        assert!((rest - 1.8).abs() < 0.3, "вторую ещё договаривали: {rest}");
        assert!(p.finish().is_none());
    }

    #[test]
    fn quiet_voice_and_loud_room() {
        // Тихий микрофон: голос в сто раз тише обычного, но громче тишины вокруг.
        let mut p = Phrases::new(0.7, 20.0);
        assert_eq!(split(&mut p, &[(1.0, 0.0), (2.0, 0.006), (1.2, 0.0)]).len(), 1);
        // Гудит вентилятор: тишина здесь громкая, голос всё равно виден.
        let mut p = Phrases::new(0.7, 20.0);
        let hum = |secs: f32, volume: f32| -> Vec<f32> { sound(secs, volume).iter().zip(sound(secs, 0.01)).map(|(a, b)| a + b).collect() };
        let mut got = 0;
        for piece in [hum(2.0, 0.0), hum(2.0, 0.2), hum(1.5, 0.0)].concat().chunks(640) {
            p.push(piece);
            got += p.take().is_some() as u32;
        }
        assert_eq!(got, 1);
    }

    #[test]
    fn rustle_is_not_words() {
        let said = |voice: &mut Voice, level: f32, text: &str| !voice.sift(level, text.into()).is_empty();
        let mut v = Voice::new(false);
        assert!(!said(&mut v, -40.0, "Yeah.") && !said(&mut v, -40.0, "Mm-hmm."), "вздох до первого слова");
        assert!(said(&mut v, -31.0, "Во всех научных вопросах") && said(&mut v, -50.0, "шёпотом тоже"));
        assert!(!said(&mut v, -30.0, "Ha ha ha") && !said(&mut v, -30.0, ""));
        assert!(!said(&mut v, -15.0, "Ooh.") && !said(&mut v, -15.0, "HAHHHHH") && said(&mut v.clone(), -31.0, "Oh no"), "кашель и хвост чужого слова");
        // Хвост записи после фразы: на 36 дБ тише голоса.
        assert!(said(&mut v, -31.0, "были приняты взгляды Аристотеля.") && !said(&mut v, -67.0, "потеря"));
        // Перед диктовкой громко стукнули, и в стуке послышалось слово: целая фраза обычным голосом — всё равно речь (25.12).
        let mut knocked = Voice::new(false);
        assert!(said(&mut knocked, -14.0, "Sorry.") && said(&mut knocked, -55.0, "In some areas, boiling water for a minute is enough"));
        assert!(said(&mut knocked, -58.0, "и дальше") && !said(&mut knocked, -80.0, "Yeah. Ha."), "теперь голос — этот");
        // Голос известен по целой фразе: видео в наушниках намного тише, и чужие слова в текст не попадают, сколько бы их ни было.
        let mut mine = Voice::new(false);
        assert!(said(&mut mine, -28.0, "напиши ему, что я буду позже") && !said(&mut mine, -55.0, "In some areas, boiling water for a minute is enough"));
        assert!(said(&mut mine, -10.0, "Да!") && said(&mut mine, -45.0, "или не приду"), "громкое слово голос не меняет");
        // Перешёл на английский: теперь «Yeah» — ответ, а не вздох.
        assert!(said(&mut v, -31.0, "In some areas") && said(&mut v, -33.0, "Yeah."));
        assert!(said(&mut Voice::new(true), -33.0, "Yeah."));
        // Громкость — по голосу, а не по паузам вокруг слова: полсекунды слова в полутора секундах тишины.
        let word = [sound(0.7, 0.0), sound(0.4, 0.2), sound(0.4, 0.0)].concat();
        assert!((level(&word) - level(&sound(1.0, 0.2))).abs() < 1.0 && level(&[]) == -100.0);
    }

    #[test]
    fn silence_is_never_sent() {
        let mut p = Phrases::new(0.7, 5.0);
        assert!(split(&mut p, &[(30.0, 0.0)]).is_empty());
        assert!(p.open().is_none() && p.finish().is_none());
        assert!(p.sound.len() <= RATE, "молчание не копится");
    }

    #[test]
    fn endless_speech_is_cut_at_the_quietest_place() {
        let mut p = Phrases::new(0.7, 6.0);
        let got = split(&mut p, &[(4.0, 0.2), (0.2, 0.02), (4.0, 0.2)]);
        assert_eq!(got.len(), 1, "{got:?}");
        assert!((got[0] - 4.1).abs() < 0.2, "резать надо в заминке: {got:?}");
    }

    #[test]
    fn words_are_spelled_like_in_books() {
        for (heard, right) in [
            ("можно определить, лжот ли человек", "можно определить, лжет ли человек"), ("Лжот!", "Лжет!"), ("на учот (расчот)", "на учет (расчет)"),
            ("чот не работает", "чот не работает"), ("скриншот и хедшот", "скриншот и хедшот"), ("вот тот год", "вот тот год"), ("a shot.", "a shot."), ("", ""),
        ] {
            assert_eq!(spelled(heard), right);
        }
    }

    #[test]
    fn text_is_joined_like_a_person_types() {
        let s = |list: &[&str]| joined(&list.iter().map(|x| x.to_string()).collect::<Vec<_>>());
        assert_eq!(s(&["Привет, скоро буду."]), "Привет, скоро буду");
        assert_eq!(s(&["Привет.", "Скоро буду."]), "Привет. Скоро буду.");
        assert_eq!(s(&["Ты где?"]), "Ты где?");
        assert_eq!(s(&["Ну ладно..."]), "Ну ладно...");
        assert_eq!(s(&["Завтра в десять утра у нас встреча с командой."]), "Завтра в десять утра у нас встреча с командой.");
        assert_eq!(s(&["", "  Да. ", ""]), "Да");
        assert_eq!(s(&[]), "");
    }

    #[test]
    fn a_number_is_said_longer_than_it_is_written() {
        let end = |word: &str| Heard { words: vec![(0, 400, "between".into()), (420, 1600, word.into())], ..Default::default() }.end();
        assert_eq!(end("1:50."), 1600, "one hundred and fifty");
        assert_eq!(end("me."), 420 + 120 + 210, "короткое слово модель растянула в тишину");
    }

    #[test]
    fn talks_to_the_program() {
        let mut sent = Vec::new();
        ask(&mut sent, &[0.5, -1.0]).unwrap();
        assert_eq!(sent, [2, 0, 0, 0, 0, 0, 0, 63, 0, 0, 128, 191]);
        let line = r#"{"ms":310,"text":"Привет, мир.","words":[[0,400,"Привет,"],[480,900,"мир."]]}"#;
        let heard: Heard = serde_json::from_value(answer(&mut format!("{line}\n").as_bytes()).unwrap()).unwrap();
        assert_eq!((heard.text.as_str(), heard.words.len(), heard.ms), ("Привет, мир.", 2, 310));
        assert!(answer(&mut &b"{\"error\":\"cpu\"}\n"[..]).unwrap_err().contains("AVX2"));
        assert!(answer(&mut &b""[..]).is_err(), "программа закрылась");
    }

    #[test]
    fn a_quiet_piece_is_made_louder_and_starts_with_silence() {
        let quiet = prepared(&[0.001, -0.005], BEFORE);
        assert_eq!(quiet.len(), BEFORE + 2);
        assert!(quiet[..BEFORE].iter().all(|s| *s == 0.0) && (quiet[BEFORE + 1] + 0.5).abs() < 1e-6);
        assert_eq!(prepared(&[0.9], 0), [0.9], "громкое остаётся как есть");
        assert_eq!(prepared(&[0.0, 0.0], BEFORE).len(), BEFORE + 2);
    }

    #[test]
    fn speech_without_words_is_noticed() {
        // Полсекунды тишины, три секунды речи и снова тишина.
        let talk = [sound(0.5, 0.0), sound(3.0, 0.2), sound(0.5, 0.0)].concat();
        let secs = |words: &[(i64, i64, &str)]| missed(&talk, &words.iter().map(|w| (w.0, w.1, w.2.to_string())).collect::<Vec<_>>()) as f32 / 50.0;
        assert!((secs(&[]) - 3.0).abs() < 0.1, "не услышала ничего: {}", secs(&[]));
        let all = [(500, 1100, "Никогда"), (1100, 1900, "не"), (1900, 2600, "забывай"), (2650, 3500, "об этом")];
        assert!(secs(&all) < 0.5, "услышала всё, а «не» просто протянули: {}", secs(&all));
        assert!((secs(&all[2..]) - 1.15).abs() < 0.1, "пропустила начало: {}", secs(&all[2..]));
        assert!(secs(&all[..2]) > 1.0, "и конец");
        // Щелчок и вздох — не речь, а тишина тем более.
        for (part, volume) in [(0.3, 0.2), (3.0, 0.0)] {
            let quiet = Heard { missed: missed(&[sound(1.0, 0.0), sound(part, volume), sound(1.0, 0.0)].concat(), &[]), ..Default::default() };
            assert!(!quiet.missed(), "{part} с: {}", quiet.missed);
        }
        assert_eq!(missed(&[], &[]), 0);
    }

    #[test]
    fn the_last_word_may_be_cut_off() {
        let heard = |from: i64, to: i64| Heard { text: "да".into(), words: vec![(from, to, "да".into())], ..Default::default() };
        assert!(heard(400, 700).full(RATE), "после слова ещё 0,3 с звука");
        assert!(!heard(700, 900).full(RATE));
        assert!(heard(200, 1000).full(RATE), "«да» не говорят 0,8 секунды: это уже тишина");
        assert!(Heard::default().full(RATE));
    }

    /// Подать звук, не забирая фраз: так слушают субтитры.
    fn feed(p: &mut Phrases, parts: &[(f32, f32)]) {
        parts.iter().for_each(|(secs, volume)| sound(*secs, *volume).chunks(640).for_each(|piece| p.push(piece)));
    }

    #[test]
    fn a_whisper_after_a_bang_is_kept() {
        let bang = [(3.0, 0.5), (0.5, 0.0), (1.0, 0.004)];
        let mut p = Phrases::new(0.7, 20.0);
        feed(&mut p, &bang);
        let len = p.open().unwrap().len();
        assert!(p.silent_after(len - RATE), "рядом с громким тихое похоже на тишину");
        let mut p = Phrases::new(0.35, f32::MAX).keeping(-70.0);
        feed(&mut p, &bang);
        let len = p.open().unwrap().len();
        assert!(!p.silent_after(len - RATE), "но выбрасывать его нельзя");
    }

    #[test]
    fn a_pause_is_noticed_once() {
        let mut p = Phrases::new(0.35, f32::MAX).keeping(-70.0);
        feed(&mut p, &[(1.0, 0.0), (1.0, 0.2)]);
        assert!(p.hushed().is_none());
        feed(&mut p, &[(0.5, 0.0)]);
        let at = p.hushed().unwrap();
        feed(&mut p, &[(0.5, 0.0)]);
        assert_eq!(p.hushed(), Some(at), "пауза та же, место то же");
    }

    #[test]
    fn the_wave_is_the_same_for_any_microphone() {
        for volume in [0.5, 0.02] {
            let mut p = Phrases::new(0.7, 20.0);
            split(&mut p, &[(1.0, 0.0)]);
            assert!(p.loudness() < 0.2, "молчат: {}", p.loudness());
            split(&mut p, &[(0.6, volume)]);
            assert!(p.loudness() > 0.8, "говорят: {}", p.loudness());
            split(&mut p, &[(0.2, 0.0)]);
            assert!(p.loudness() < 0.2, "замолчали: {}", p.loudness());
        }
    }

    #[test]
    fn a_guess_made_before_the_silence_is_the_answer() {
        let mut p = Phrases::new(0.7, 20.0);
        split(&mut p, &[(0.5, 0.0), (1.0, 0.2)]);
        let heard = p.open().unwrap().len();
        assert!(!p.silent_after(heard / 2));
        split(&mut p, &[(0.3, 0.0)]);
        assert!(p.silent_after(heard), "после неё только тишина — слушать заново незачем");
        split(&mut p, &[(0.2, 0.2)]);
        assert!(!p.silent_after(heard));
    }

    #[test]
    fn a_short_yes_counts_when_the_key_was_held() {
        let mut p = Phrases::new(0.7, 20.0);
        split(&mut p, &[(0.4, 0.0), (0.1, 0.2), (0.2, 0.0)]);
        assert!(p.open().is_none(), "само по себе — щелчок");
        assert!(p.finish().is_some());
        split(&mut p, &[(0.4, 0.0)]);
        assert!(p.finish().is_none(), "ничего не сказали");
    }
}
