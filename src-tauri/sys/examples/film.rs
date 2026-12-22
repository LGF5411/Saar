//! Весь живой перевод без Windows: на записанном «фильме» (опыт eye::lab::film) прогнать выбор способа, строк и момента.
//! `cargo run --example film -- <vocab.spm.gz | -> <films.jsonl> <films.log> <способы через запятую> [фильм] [подробно]`
use saar_sys::lexicon::Lexicon;
use saar_sys::live::{join, tidy, Line, Say, Watch};
use saar_sys::pick::Judge;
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
    let ways: Vec<&str> = args[3].split(',').collect();
    let only = args.get(4).filter(|m| *m != "-");
    let loud = args.get(5).is_some();
    // фильм → кадр (мс) → способ → (строки, мс)
    let mut films: BTreeMap<String, BTreeMap<u64, BTreeMap<String, (Vec<Line>, u64)>>> = BTreeMap::new();
    for row in std::fs::read_to_string(&args[1]).unwrap().lines() {
        let v: serde_json::Value = serde_json::from_str(row).unwrap();
        let n = |x: &serde_json::Value| x.as_f64().unwrap() as f32;
        let lines = v["lines"].as_array().unwrap().iter().map(|l| Line { text: l[0].as_str().unwrap().into(), x: n(&l[1]), y: n(&l[2]), w: n(&l[3]), h: n(&l[4]) }).collect();
        films.entry(v["film"].as_str().unwrap().into()).or_default().entry(v["at"].as_u64().unwrap()).or_default().insert(v["way"].as_str().unwrap().into(), (lines, v["ms"].as_u64().unwrap()));
    }
    let mut truth: BTreeMap<String, Vec<(u64, String)>> = BTreeMap::new();
    for row in std::fs::read_to_string(&args[2]).unwrap().trim_start_matches('\u{feff}').lines() {
        let p: Vec<&str> = row.trim().splitn(3, ' ').collect();
        if p.len() == 3 {
            truth.entry(p[0].into()).or_default().push((p[1].parse().unwrap(), p[2].replace(" / ", " ")));
        }
    }
    let (mut sum_bad, mut sum_delay, mut sum_says, mut sum_n, mut missed) = (0f32, 0u64, 0usize, 0usize, 0usize);
    for (film, frames) in films.iter().filter(|(f, _)| only.map_or(true, |o| *f == o)) {
        let lexicon = (args[0] != "-").then(|| Lexicon::from_gz(&std::fs::read(&args[0]).unwrap()).unwrap());
        let (mut judge, mut watch) = (Judge::new(vec!["en-US".into()], ways.len(), lexicon), Watch::default());
        let (mut says, mut looks, mut cost, mut reads, mut skip): (Vec<(u64, Option<String>)>, usize, u64, usize, bool) = (Vec::new(), 0, 0, 0, false);
        let zero = *frames.keys().next().unwrap();
        for (at, seen) in frames {
            // Ничего не ждём — смотрим вдвое реже.
            if skip {
                skip = false;
                continue;
            }
            reads += 1;
            let got = judge.read(|_, way| {
                looks += 1;
                let (lines, ms) = &seen[ways[way]];
                cost += ms;
                lines.clone()
            });
            let text = tidy(&join(&got.lines));
            if loud {
                println!("    {:6} {:.2} {:?} {:?}", at - zero, got.clear, judge.ways(), text);
            }
            match watch.read(at - zero, &text, got.clear) {
                Some(Say::Text(t)) => {
                    if loud {
                        println!("    {:6} >>> {t:?}", at - zero);
                    }
                    says.push((*at, Some(t)))
                }
                Some(Say::Clear) => says.push((*at, None)),
                None => {}
            }
            skip = !watch.busy();
        }
        println!("== {film}: кадров {}, чтений {reads}, взглядов на чтение {:.1}, мс на чтение {:.0}", frames.len(), looks as f32 / reads as f32, cost as f32 / reads as f32);
        let real = truth.get(film).cloned().unwrap_or_default();
        let last = *frames.keys().last().unwrap();
        for (i, (from, line)) in real.iter().enumerate() {
            let to = real.get(i + 1).map_or(u64::MAX, |(t, _)| *t);
            if from + 2300 > last {
                continue;
            }
            // Кадр помечен временем до снимка, а реплика — временем после показа: на стыке они расходятся на кадр.
            let mine: Vec<&(u64, Option<String>)> = says.iter().filter(|(at, t)| *at + 160 >= *from && at.saturating_add(160) < to && t.is_some()).collect();
            let bad = |t: &str| 100.0 * distance(&t.replace('\n', " "), line) as f32 / line.chars().count() as f32;
            let end = mine.last().map_or(100.0, |(_, t)| bad(t.as_ref().unwrap()));
            let delay = mine.iter().find(|(_, t)| bad(t.as_ref().unwrap()) <= end + 3.0).map(|(at, _)| at.saturating_sub(*from));
            println!("  {:>5} мс, показов {}, ошибок {end:3.0}%  {}", delay.map_or("—".into(), |d| d.to_string()), mine.len(), mine.iter().map(|(_, t)| t.clone().unwrap().replace('\n', " / ")).collect::<Vec<_>>().join("  →  "));
            sum_bad += end.min(100.0);
            sum_delay += delay.unwrap_or(0);
            sum_says += mine.len();
            missed += usize::from(mine.is_empty());
            sum_n += 1;
        }
    }
    println!("ИТОГО: ошибок {:.1}%, задержка {} мс, показов на реплику {:.2}, пропущено {missed} из {sum_n}", sum_bad / sum_n as f32, sum_delay / sum_n.max(1) as u64, sum_says as f32 / sum_n as f32);
}
