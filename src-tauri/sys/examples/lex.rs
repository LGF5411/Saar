//! Опыт без Windows: сколько даёт словарь на уже прочитанном. `cargo run --example lex -- <vocab.spm.gz> <итоги опыта.txt> <папка с правдой>`.
//! Строка итогов: «картинка | как смотрели | ошибка | мс | прочитанное / вторая строка».
use saar_sys::lexicon::Lexicon;
use std::collections::BTreeMap;

fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut corner = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let cost = if x == *y { corner } else { 1 + corner.min(row[j]).min(row[j + 1]) };
            corner = row[j + 1];
            row[j + 1] = cost;
        }
    }
    row[b.len()]
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let lex = Lexicon::from_gz(&std::fs::read(&args[0]).unwrap()).unwrap();
    let mut seen: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    for line in std::fs::read_to_string(&args[1]).unwrap().lines() {
        let p: Vec<&str> = line.splitn(5, " | ").collect();
        if p.len() == 5 && p[2].ends_with('%') {
            seen.entry(p[0].into()).or_default().push((p[1].into(), p[4].replace(" / ", "\n")));
        }
    }
    let one = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut sums: BTreeMap<String, (f32, f32, usize)> = BTreeMap::new();
    for (name, all) in &seen {
        let truth = one(&std::fs::read_to_string(format!("{}/{name}.txt", args[2])).unwrap());
        let fail = |text: &str| 100.0 * distance(&one(text), &truth) as f32 / truth.chars().count() as f32;
        for (how, text) in all {
            let sum = sums.entry(how.clone()).or_default();
            *sum = (sum.0 + fail(text).min(100.0), sum.1 + fail(&lex.mend(text)).min(100.0), sum.2 + 1);
        }
        let best = all.iter().max_by_key(|(_, t)| lex.worth(&lex.mend(t))).unwrap();
        let ideal = all.iter().map(|(_, t)| fail(t)).fold(100.0, f32::min);
        let mended = lex.mend(&best.1);
        let sum = sums.entry("ЛУЧШИЙ ПО СЛОВАРЮ".into()).or_default();
        *sum = (sum.0 + fail(&best.1).min(100.0), sum.1 + fail(&mended).min(100.0), sum.2 + 1);
        let sum = sums.entry("(идеальный выбор)".into()).or_default();
        *sum = (sum.0 + ideal, sum.1 + ideal, sum.2 + 1);
        if std::env::args().nth(4).is_some_and(|only| name.contains(&only)) {
            all.iter().for_each(|(how, t)| println!("    {how:14} {:4} | {}", lex.worth(&lex.mend(t)), lex.mend(t).replace('\n', " / ")));
        }
        println!("{name:22} {:14} {:4.0}% → {:3.0}% (лучшее {ideal:3.0}%)  {}", best.0, fail(&best.1), fail(&mended), mended.replace('\n', " / "));
    }
    // Какого набора видов хватит: лучший по словарю из набора, средняя ошибка.
    let ways: Vec<String> = seen.values().next().unwrap().iter().map(|(how, _)| how.clone()).collect();
    let table: Vec<Vec<(i64, f32)>> = seen
        .iter()
        .map(|(name, all)| {
            let truth = one(&std::fs::read_to_string(format!("{}/{name}.txt", args[2])).unwrap());
            all.iter()
                .map(|(_, t)| {
                    let m = lex.mend(t);
                    (lex.worth(&m), (100.0 * distance(&one(&m), &truth) as f32 / truth.chars().count() as f32).min(100.0))
                })
                .collect()
        })
        .collect();
    let mut sets: Vec<(u32, f32, Vec<&str>)> = (1u32..1 << ways.len())
        .filter(|mask| mask.count_ones() <= 6)
        .map(|mask| {
            let on = |i: &usize| mask >> i & 1 == 1;
            let bad: f32 = table.iter().map(|row| (0..ways.len()).filter(on).map(|i| row[i]).max_by_key(|(w, _)| *w).unwrap().1).sum();
            (mask.count_ones(), bad / table.len() as f32, (0..ways.len()).filter(on).map(|i| ways[i].as_str()).collect())
        })
        .collect();
    sets.sort_by(|a, b| a.1.total_cmp(&b.1));
    println!();
    for n in 1..=6 {
        sets.iter().filter(|s| s.0 == n).take(4).for_each(|(_, bad, names)| println!("{n}: {bad:4.1}%  {}", names.join(" + ")));
    }
    println!();
    for (how, (raw, mended, n)) in sums {
        println!("{how:24} {:5.1}%  с починкой {:5.1}%  ({n})", raw / n as f32, mended / n as f32);
    }
}
