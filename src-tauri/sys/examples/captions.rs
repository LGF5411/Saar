//! Как речь режется на субтитры: настоящий слух и настоящий звук, но время своё — секунда звука не длится секунду.
//! cargo run --release --example captions -- <saar-voice> <модель.gguf> <пауза, с> <во сколько раз слух медленнее> <a.wav> [b.wav …]
//! Записи (16 кГц, моно) идут подряд. Печатает, что и через сколько секунд после слов показано, и сколько процессора это стоило.
use saar_sys::captions::{Captions, Said};
use saar_sys::voice::{Ears, Heard, RATE};
use std::path::Path;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (gap, slow): (f32, f32) = (args[2].parse().unwrap(), args[3].parse().unwrap());
    let mut sound = vec![0.0f32; RATE];
    let mut ends = Vec::new();
    for file in &args[4..] {
        let bytes = std::fs::read(file).unwrap();
        let data = bytes.windows(4).position(|w| w == b"data").unwrap() + 8;
        sound.extend(bytes[data..].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0));
        ends.push(sound.len());
        sound.extend(std::iter::repeat(0.0).take((gap * RATE as f32) as usize));
    }
    sound.extend(std::iter::repeat(0.0).take(RATE * 2));
    let mut ears = Ears::start(Path::new(&args[0]), Path::new(&args[1]), false).unwrap();
    ears.ready().unwrap();
    let mut cap = Captions::default();
    let mut coming: Option<(f32, Heard)> = None;
    let (mut jobs, mut busy, mut listened) = (0, 0.0, 0.0);
    let show = |now: f32, said: Said| match said {
        Said::Done(text) => println!("{now:6.1}  = {text}"),
        Said::Now(text) => println!("{now:6.1}    {text}"),
    };
    const PIECE: usize = RATE / 25;
    for (i, piece) in sound.chunks(PIECE).enumerate() {
        let now = ((i + 1) * PIECE) as f32 / RATE as f32;
        if ends.first().is_some_and(|e| *e <= (i + 1) * PIECE) {
            ends.remove(0);
            println!("{now:6.1} --- запись кончилась");
        }
        cap.push(piece).into_iter().for_each(|said| show(now, said));
        if let Some((_, heard)) = coming.take_if(|(at, _)| *at <= now) {
            cap.answer(&heard).into_iter().for_each(|said| show(now, said));
        }
        if coming.is_none() {
            if let Some(sound) = cap.ask() {
                let since = std::time::Instant::now();
                let heard = ears.hear(&sound).unwrap();
                let took = since.elapsed().as_secs_f32() * slow;
                (jobs, busy, listened) = (jobs + 1, busy + took, listened + sound.len() as f32 / RATE as f32);
                if std::env::var("CUES").is_ok() {
                    println!("{now:6.1}   ({:.1} с, {:.2} с) {}", sound.len() as f32 / RATE as f32, took, heard.words.iter().map(|w| format!("{}[{}-{}]", w.2, w.0, w.1)).collect::<Vec<_>>().join(" "));
                }
                coming = Some((now + took, heard));
            }
        }
    }
    println!("слушал {jobs} раз, {listened:.0} с звука за {busy:.1} с из {:.0}", sound.len() as f32 / RATE as f32);
}
