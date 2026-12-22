//! Перевод с экрана без Windows: на записанных прочтениях картинок (опыт eye::lab::dump) сравнить один взгляд с внимательным.
//! `cargo run --example still -- <stills.jsonl> <папка с картинками и .txt>... [-v]`
use saar_sys::live::{bang, join, tidy, Line};
use saar_sys::pick::Judge;
use std::collections::BTreeMap;

const WAYS: [&str; 5] = ["blocks2", "light3", "light5x2", "dark5x2", "light5"];

fn wrong(truth: &str, read: &str) -> f32 {
    let plain = |t: &str| t.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<Vec<_>>();
    let (a, b) = (plain(truth), plain(read));
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut corner = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let cost = (corner + usize::from(x != y)).min(row[j] + 1).min(row[j + 1] + 1);
            corner = std::mem::replace(&mut row[j + 1], cost);
        }
    }
    row[b.len()] as f32 * 100.0 / a.len().max(1) as f32
}

fn load(path: &str) -> Option<saar_sys::Shot> {
    let mut reader = png::Decoder::new(std::fs::File::open(path).ok()?).read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    let step = info.buffer_size() / (info.width * info.height) as usize;
    let rgba = buf[..info.buffer_size()].chunks_exact(step).flat_map(|p| [p[0], p[step.min(2) - 1], p[step.min(3) - 1], 255]).collect();
    Some(saar_sys::Shot { w: info.width, h: info.height, rgba })
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let loud = args.iter().any(|a| a == "-v");
    let mut seen: BTreeMap<String, BTreeMap<String, Vec<Line>>> = BTreeMap::new();
    for row in std::fs::read_to_string(&args[0]).unwrap().lines() {
        let v: serde_json::Value = serde_json::from_str(row).unwrap();
        let n = |x: &serde_json::Value| x.as_f64().unwrap() as f32;
        let lines = v["lines"].as_array().unwrap().iter().map(|l| Line { text: l[0].as_str().unwrap().into(), x: n(&l[1]), y: n(&l[2]), w: n(&l[3]), h: n(&l[4]) }).collect();
        seen.entry(v["img"].as_str().unwrap().into()).or_default().insert(v["way"].as_str().unwrap().into(), lines);
    }
    let mut sums: BTreeMap<String, (f32, f32, usize, usize)> = BTreeMap::new();
    for (name, ways) in &seen {
        let Some(truth) = args[1..].iter().find_map(|d| std::fs::read_to_string(format!("{d}/{name}.txt")).ok()) else { continue };
        if !WAYS.iter().all(|w| ways.contains_key(*w)) {
            continue;
        }
        let judge = Judge::new(vec!["en-US".into()], WAYS.len());
        let mut looks = 0;
        let order = if args[1..].iter().find_map(|d| load(&format!("{d}/{name}.png"))).is_some_and(|shot| saar_sys::look::bright(&shot)) { [0, 3, 1, 2, 4] } else { [0, 1, 2, 3, 4] };
        let got = judge.once(|_, way| {
            looks += 1;
            ways[WAYS[order[way]]].clone()
        });
        let new = bang(&tidy(&join(&got.lines)));
        let old = ways["blocks2"].iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n");
        let (a, b) = (wrong(&truth, &old), wrong(&truth, &new));
        if loud {
            println!("{name}: {a:.0}% → {b:.0}% взглядов {looks} чисто {:.2}\n    {}\n    {}\n    {}", got.clear, truth.trim().replace('\n', " / "), old.replace('\n', " / "), new.replace('\n', " / "));
        }
        let group = name.rsplit_once('-').map_or(name.as_str(), |(g, _)| g).to_string();
        for key in [group, "= ВСЕ".into()] {
            let s = sums.entry(key).or_default();
            *s = (s.0 + a, s.1 + b, s.2 + looks, s.3 + 1);
        }
    }
    for (group, (a, b, looks, n)) in &sums {
        println!("{group:28} {n:3} картинок: одним взглядом {:5.1}%, внимательно {:5.1}%, взглядов {:.1}", a / *n as f32, b / *n as f32, *looks as f32 / *n as f32);
    }
}
