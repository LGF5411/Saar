//! Слух Saar: отдельная маленькая программа, которая превращает речь в текст прямо на ПК. В сеть не ходит, на диск не пишет.
//! Отдельная — чтобы память под модель возвращалась Windows целиком, а поломка движка не роняла сам островок.
//!
//! Запуск: saar-voice <модель.gguf> [потоков]. Модель прочитана — строка {"ready":мс}. Дальше на каждый кусок звука во входном
//! потоке (сколько отсчётов: u32 LE, затем сами отсчёты: f32 LE, моно, 16 кГц) — строка {"text":…,"words":[[с,по,"слово"]…],"ms":…}.
//! Не вышло — {"error":…}. Вход закрылся — программа заканчивается сама.
use serde_json::{json, Value};
use std::io::{BufReader, Read, Write};
use std::time::Instant;
use transcribe_cpp::{Model, RunOptions, Session, SessionOptions, TimestampKind};

/// Длиннее не принимаем: Saar режет речь по паузам на куски короче, а здесь это защита от испорченного потока.
const LONGEST: usize = 16_000 * 120;

fn main() {
    let mut args = std::env::args_os().skip(1);
    let Some(model) = args.next() else {
        eprintln!("saar-voice <модель.gguf> [потоков]");
        std::process::exit(2);
    };
    let threads = args.next().and_then(|a| a.to_str()?.parse().ok()).unwrap_or(0);
    let began = Instant::now();
    let mut session = match open(&model, threads) {
        Ok(session) => session,
        Err(error) => {
            say(json!({ "error": error }));
            std::process::exit(1);
        }
    };
    say(json!({ "ready": began.elapsed().as_millis() as u64 }));
    let mut input = BufReader::with_capacity(1 << 16, std::io::stdin().lock());
    while let Some(sound) = next(&mut input) {
        say(hear(&mut session, &sound));
    }
}

fn open(model: &std::ffi::OsStr, threads: i32) -> Result<Session, String> {
    if !cpu_fits() {
        return Err("cpu".into());
    }
    transcribe_cpp::disable_logging();
    let model = Model::load(model).map_err(|e| e.to_string())?;
    model.session_with(&SessionOptions { n_threads: threads, ..Default::default() }).map_err(|e| e.to_string())
}

/// Движок собран под AVX2 (процессоры с 2013 года): на старом он упал бы посреди работы.
fn cpu_fits() -> bool {
    #[cfg(target_arch = "x86_64")]
    {
        std::arch::is_x86_feature_detected!("avx2") && std::arch::is_x86_feature_detected!("fma") && std::arch::is_x86_feature_detected!("f16c") && std::arch::is_x86_feature_detected!("bmi2")
    }
    #[cfg(not(target_arch = "x86_64"))]
    true
}

fn hear(session: &mut Session, sound: &[f32]) -> Value {
    let began = Instant::now();
    match session.run(sound, &RunOptions { timestamps: TimestampKind::Word, ..Default::default() }) {
        Ok(heard) => {
            let words: Vec<Value> = heard.words.iter().map(|w| json!([w.t0_ms, w.t1_ms, w.text.trim()])).collect();
            json!({ "text": heard.text.trim(), "words": words, "ms": began.elapsed().as_millis() as u64 })
        }
        Err(error) => json!({ "error": error.to_string() }),
    }
}

/// Следующий кусок звука; None — вход закрыт или испорчен.
fn next(input: &mut impl Read) -> Option<Vec<f32>> {
    let mut head = [0; 4];
    input.read_exact(&mut head).ok()?;
    let count = u32::from_le_bytes(head) as usize;
    if count > LONGEST {
        return None;
    }
    let mut bytes = vec![0; count * 4];
    input.read_exact(&mut bytes).ok()?;
    Some(bytes.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect())
}

fn say(line: Value) {
    let mut out = std::io::stdout().lock();
    // Слушать больше некому — заканчиваем.
    if writeln!(out, "{line}").and_then(|()| out.flush()).is_err() {
        std::process::exit(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_sound_piece_by_piece() {
        let mut bytes = Vec::new();
        for piece in [&[0.5f32, -0.25][..], &[][..], &[1.0][..]] {
            bytes.extend((piece.len() as u32).to_le_bytes());
            piece.iter().for_each(|s| bytes.extend(s.to_le_bytes()));
        }
        let mut input = &bytes[..];
        assert_eq!(next(&mut input).unwrap(), [0.5, -0.25]);
        assert_eq!(next(&mut input).unwrap(), [0.0; 0]);
        assert_eq!(next(&mut input).unwrap(), [1.0]);
        assert!(next(&mut input).is_none(), "вход закрылся");
    }

    #[test]
    fn broken_input_ends_the_program() {
        let mut long = &u32::MAX.to_le_bytes()[..];
        assert!(next(&mut long).is_none(), "столько звука не бывает");
        let mut cut = &[2, 0, 0, 0, 1, 2][..];
        assert!(next(&mut cut).is_none(), "кусок оборван");
    }
}
