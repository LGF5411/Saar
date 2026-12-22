//! Страница для телефона без Windows: `cargo run --example phone -- <папка для принятого> [файл или ссылка для телефона…]`.
//! Печатает ссылку и события; нужна, чтобы смотреть src/phone.html в браузере с настоящим сервером.
use saar_sys::phone::{Give, Phone, Setup, PORTS};
use std::io::BufRead;

fn main() {
    let mut args = std::env::args().skip(1);
    let dir = args.next().expect("папка для принятого");
    let give = |line: &str| if line.contains("://") || !std::path::Path::new(line).exists() { Give::Text(line.into()) } else { Give::File(line.into()) };
    let mut items: Vec<Give> = args.map(|a| give(&a)).collect();
    let page = include_str!("../../../src/phone.html").replace("/*жучок*/", include_str!("../../../src/bug.js")).replace("%HAT%", "1");
    let phone = Phone::start(Setup {
        ip: std::net::Ipv4Addr::LOCALHOST,
        ports: PORTS,
        dir: dir.into(),
        page,
        on: Box::new(|e| println!("{}", serde_json::to_string(&e).unwrap())),
        thumb: Box::new(|path| std::fs::read(path).ok().filter(|b| b.starts_with(b"\x89PNG"))),
    })
    .expect("сервер");
    phone.give(items.clone());
    println!("link {}", phone.link());
    // Строка на входе — ещё один файл или текст «С компьютера»; «link» — новый код.
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        if line == "link" {
            println!("link {}", phone.link());
        } else if !line.is_empty() {
            items.insert(0, give(&line));
            phone.give(items.clone());
        }
    }
}
