//! Counter-Strike 2: счёт и начало раундов из самой игры (Game State Integration — способ Valve, в игру ничего не внедряется).
//! В её папке настроек лежит один текстовый файл с адресом Saar на этом же ПК; игра читает его при запуске и сама шлёт
//! туда счёт и начало раундов. Урон и попадания в голову она отдаёт нулями, поэтому их здесь нет.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

/* ---------- где игра и файл для неё ---------- */

/// Имя файла: игра читает все, что начинаются с gamestate_integration_.
pub const FILE: &str = "gamestate_integration_saar.cfg";
/// Порты по порядку, берётся первый свободный (телефону — 8722–8726).
pub const PORTS: std::ops::RangeInclusive<u16> = 8731..=8739;

/// Значение строки «"ключ" "значение"» в файлах Steam.
fn vdf<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let mut parts = line.trim().split('"').skip(1).step_by(2);
    parts.next().filter(|name| name.eq_ignore_ascii_case(key)).and(parts.next())
}

/// Папка настроек игры. Steam держит игры в нескольких библиотеках, их список — в libraryfolders.vdf.
pub fn folder(steam: &Path) -> Option<PathBuf> {
    let list = std::fs::read_to_string(steam.join("steamapps/libraryfolders.vdf")).unwrap_or_default();
    let more = list.lines().filter_map(|line| vdf(line, "path")).map(|path| PathBuf::from(path.replace("\\\\", "\\")));
    std::iter::once(steam.to_path_buf()).chain(more).find_map(|library| {
        let apps = library.join("steamapps");
        let about = std::fs::read_to_string(apps.join("appmanifest_730.acf")).ok()?;
        let name = about.lines().find_map(|line| vdf(line, "installdir")).unwrap_or("Counter-Strike Global Offensive");
        Some(apps.join("common").join(name).join("game").join("csgo").join("cfg")).filter(|dir| dir.is_dir())
    })
}

/// Текст файла для игры. Латиницей: чем игра читает остальное, неизвестно.
pub fn config(port: u16, token: &str) -> String {
    format!(
        "// Saar: the game sends the score and the start of a round to Saar, on this PC only.\r\n\
         // Delete this file to disconnect. https://github.com/LGF5411/Saar\r\n\
         \"Saar\"\r\n{{\r\n\
         \t\"uri\" \"http://127.0.0.1:{port}/cs2\"\r\n\
         \t\"timeout\" \"1.1\"\r\n\t\"buffer\" \"0.1\"\r\n\t\"throttle\" \"0.5\"\r\n\t\"heartbeat\" \"30.0\"\r\n\
         \t\"auth\"\r\n\t{{\r\n\t\t\"token\" \"{token}\"\r\n\t}}\r\n\
         \t\"data\"\r\n\t{{\r\n\
         \t\t\"provider\" \"1\"\r\n\t\t\"map\" \"1\"\r\n\t\t\"round\" \"1\"\r\n\t\t\"player_id\" \"1\"\r\n\t\t\"player_match_stats\" \"1\"\r\n\
         \t}}\r\n}}\r\n"
    )
}

/// Код, по которому Saar узнаёт свою игру: чужая программа на этом же ПК его не знает.
pub fn code() -> String {
    crate::phone::secret()
}

/// Порт и код из уже лежащего файла.
pub fn config_read(text: &str) -> Option<(u16, String)> {
    let port = text.lines().find_map(|line| vdf(line, "uri")).and_then(|uri| uri.rsplit(':').next()?.split('/').next()?.parse().ok())?;
    let token = text.lines().find_map(|line| vdf(line, "token")).filter(|token| token.len() >= 16)?;
    Some((port, token.to_string()))
}

/* ---------- что она рассказала ---------- */

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stage {
    /// Разминка.
    Warmup,
    #[default]
    Live,
    /// Перерыв между половинами.
    Break,
    /// Матч закончен.
    Over,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Step {
    #[default]
    None,
    /// Все стоят и закупаются: успеть вернуться можно сейчас.
    Freeze,
    Live,
    Over,
}

/// Свои цифры в матче.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Own {
    pub ct: bool,
    pub kills: u32,
    pub assists: u32,
    pub deaths: u32,
    pub mvps: u32,
}

/// Одно сообщение игры.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct News {
    /// Пусто — в главном меню.
    pub map: String,
    pub mode: String,
    pub stage: Stage,
    pub step: Step,
    pub ct: u32,
    pub t: u32,
    /// Только пока игра показывает самого игрока: после смерти в сообщении тот, за кем он наблюдает.
    pub own: Option<Own>,
}

/// Число: игра шлёт их то числом, то строкой.
fn num(value: &Value) -> u32 {
    value.as_u64().or_else(|| value.as_str()?.trim().parse().ok()).unwrap_or(0).min(9999) as u32
}

fn word(value: &Value) -> String {
    value.as_str().unwrap_or("").chars().take(64).collect()
}

/// Прочитать сообщение. None — оно не от нашей игры или без нашего кода.
pub fn read(body: &[u8], token: &str) -> Option<News> {
    let all: Value = serde_json::from_slice(body).ok()?;
    if all["auth"]["token"].as_str() != Some(token) || num(&all["provider"]["appid"]) != 730 {
        return None;
    }
    let (map, player, me) = (&all["map"], &all["player"], word(&all["provider"]["steamid"]));
    let own = (!me.is_empty() && word(&player["steamid"]) == me).then(|| {
        let stats = &player["match_stats"];
        let ct = match player["team"].as_str()? {
            "CT" => true,
            "T" => false,
            _ => return None,
        };
        stats.is_object().then(|| Own { ct, kills: num(&stats["kills"]), assists: num(&stats["assists"]), deaths: num(&stats["deaths"]), mvps: num(&stats["mvps"]) })
    });
    Some(News {
        map: word(&map["name"]),
        mode: word(&map["mode"]),
        stage: match map["phase"].as_str() {
            Some("warmup") => Stage::Warmup,
            Some("intermission") => Stage::Break,
            Some("gameover") => Stage::Over,
            _ => Stage::Live,
        },
        step: match all["round"]["phase"].as_str() {
            Some("freezetime") => Step::Freeze,
            Some("live") => Step::Live,
            Some("over") => Step::Over,
            _ => Step::None,
        },
        ct: num(&map["team_ct"]["score"]),
        t: num(&map["team_t"]["score"]),
        own: own.flatten(),
    })
}

/* ---------- матч ---------- */

/// Сыгранный матч. Хранится только на этом ПК.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Match {
    /// Начало: миллисекунды Unix.
    pub at: u64,
    pub secs: u32,
    pub map: String,
    pub mode: String,
    pub own: u32,
    pub foe: u32,
    pub kills: u32,
    pub assists: u32,
    pub deaths: u32,
    pub mvps: u32,
    /// Раунды по порядку: «+» выигран, «-» проигран. Короче счёта, если Saar подключился посреди матча.
    pub rounds: String,
}

impl Match {
    /// Идёт в историю: счёт есть, и это не «Обычный», не бой насмерть и не гонка. Своих цифр нет — это запись чужого матча.
    pub fn counts(&self) -> bool {
        let play = matches!(
            self.mode.as_str(),
            "" | "casual" | "deathmatch" | "gungameprogressive" | "gungametrbomb" | "skirmish" | "training" | "cooperative" | "coopmission" | "survival" | "custom"
        );
        !play && self.own + self.foe > 0 && self.kills + self.assists + self.deaths > 0
    }
}

/// Что изменилось.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// Карта загрузилась.
    Map,
    /// Новый раунд: все стоят и закупаются.
    Round,
    /// Раунд пошёл.
    Go,
    /// Матч закончен.
    Done,
    /// Вышел в меню или закрыл игру.
    Left,
}

/// Вышел и вернулся (вылетела игра, пропал интернет) — это тот же матч.
const BACK: u64 = 10 * 60_000;

/// Идущий матч: по сообщениям игры — что начался раунд, чей он был и чем всё кончилось.
#[derive(Clone, Debug, Default)]
pub struct Table {
    pub now: Match,
    pub stage: Stage,
    pub step: Step,
    /// Сколько секунд в этом матче длится пауза перед раундом. 0 — ещё не видели.
    pub freeze: u32,
    ct: Option<bool>,
    froze: u64,
    on: bool,
    done: bool,
    left: u64,
}

impl Table {
    /// Матч идёт, и игра в нём.
    pub fn playing(&self) -> bool {
        self.on && !self.done
    }

    /// Счёт «свой : чужой». Свою сторону игра называет, только пока показывает самого игрока; в перерыве стороны меняются —
    /// тогда выручает то, что счёт не убывает.
    fn score(&mut self, news: &News) -> Option<(u32, u32)> {
        let by = |ct: bool| if ct { (news.ct, news.t) } else { (news.t, news.ct) };
        let grew = |(own, foe): (u32, u32)| own >= self.now.own && foe >= self.now.foe;
        if let Some(own) = news.own {
            self.ct = Some(own.ct);
            // Счёт уже переехал, а сторона ещё прежняя, или наоборот: смена сторон пришла двумя сообщениями, матч тот же.
            let swapped = by(!own.ct) == (self.now.own, self.now.foe);
            return if swapped { Some(by(!own.ct)) } else { Some(by(own.ct)).filter(|score| grew(*score)) };
        }
        let ct = self.ct.unwrap_or(true);
        if !grew(by(ct)) && grew(by(!ct)) {
            self.ct = Some(!ct);
            return Some(by(!ct));
        }
        Some(by(ct)).filter(|score| grew(*score))
    }

    pub fn take(&mut self, news: &News, at: u64) -> Vec<Event> {
        let mut events = Vec::new();
        if news.map.is_empty() {
            if self.on {
                (self.on, self.left) = (false, at);
                events.push(Event::Left);
            }
            return events;
        }
        let same = self.now.map == news.map && self.now.mode == news.mode && (self.on || !self.done && at.saturating_sub(self.left) < BACK);
        // Закончился, а игра снова в разминке или раунде — на сервере начался следующий.
        let again = self.done && news.stage != Stage::Over;
        let score = if same && !again { self.score(news) } else { None };
        let loaded = !self.on || self.now.map != news.map;
        let (own, foe) = match score {
            Some(score) => score,
            None => {
                // Новый матч: другая карта, прежний закончен или счёт сброшен после разминки.
                let ct = news.own.map(|own| own.ct);
                *self = Table { ct, now: Match { at, map: news.map.clone(), mode: news.mode.clone(), ..Default::default() }, ..Default::default() };
                let score = if ct.unwrap_or(true) { (news.ct, news.t) } else { (news.t, news.ct) };
                (self.now.own, self.now.foe) = score;
                score
            }
        };
        self.on = true;
        // Раунд дописывается, когда счёт вырос ровно на один: пропустили несколько — чей был какой, уже не узнать.
        match (own - self.now.own, foe - self.now.foe) {
            (1, 0) => self.now.rounds.push('+'),
            (0, 1) => self.now.rounds.push('-'),
            _ => {}
        }
        (self.now.own, self.now.foe) = (own, foe);
        if let Some(own) = news.own {
            (self.now.kills, self.now.assists, self.now.deaths, self.now.mvps) = (own.kills, own.assists, own.deaths, own.mvps);
        }
        // Разминка в матч не входит.
        if self.stage == Stage::Warmup && news.stage != Stage::Warmup {
            self.now.at = at;
        }
        self.now.secs = (at.saturating_sub(self.now.at) / 1000) as u32;
        let step = if matches!(news.stage, Stage::Warmup | Stage::Over) { Step::None } else { news.step };
        if loaded && news.stage != Stage::Over {
            events.push(Event::Map);
        }
        if step == Step::Freeze && self.step != Step::Freeze {
            self.froze = at;
            events.push(Event::Round);
        }
        if step == Step::Live && self.step == Step::Freeze {
            let secs = ((at.saturating_sub(self.froze) + 500) / 1000) as u32;
            // Самая короткая из виденных: тайм-аут растягивает паузу.
            if (3..=30).contains(&secs) && (self.freeze == 0 || secs < self.freeze) {
                self.freeze = secs;
            }
            events.push(Event::Go);
        }
        (self.stage, self.step) = (news.stage, step);
        if news.stage == Stage::Over && !self.done {
            self.done = true;
            events.push(Event::Done);
        }
        events
    }
}

/* ---------- приём ---------- */

/// Слушает игру, пока жив. Только этот ПК: с другого не подключиться, и брандмауэр Windows ни о чём не спрашивает.
pub struct Post {
    stop: Arc<AtomicBool>,
    addr: SocketAddr,
}

impl Post {
    pub fn open(port: u16, token: &str, hear: impl Fn(News) + Send + 'static) -> io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
        let (addr, stop, token) = (listener.local_addr()?, Arc::new(AtomicBool::new(false)), token.to_string());
        let off = stop.clone();
        std::thread::Builder::new().name("cs2".into()).stack_size(256 * 1024).spawn(move || {
            // Игра одна, и сообщения коротки: по одному, без потока на каждое.
            for stream in listener.incoming() {
                if off.load(Ordering::Relaxed) {
                    return;
                }
                match stream {
                    Ok(stream) => {
                        if let Ok(Some(news)) = accept(stream, &token) {
                            hear(news);
                        }
                    }
                    Err(_) => std::thread::sleep(Duration::from_millis(200)),
                }
            }
        })?;
        Ok(Self { stop, addr })
    }

    pub fn port(&self) -> u16 {
        self.addr.port()
    }
}

impl Drop for Post {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        // Разбудить ожидание: иначе поток держал бы порт до следующего сообщения.
        let _ = TcpStream::connect_timeout(&self.addr, Duration::from_millis(500));
    }
}

/// Сообщение игры — около двух килобайт.
const BODY_MAX: usize = 256 * 1024;

/// Тело, присланное кусками: длина куска шестнадцатеричным числом, сам кусок — и так до нулевого. None — пришло ещё не всё.
fn chunks(mut rest: &[u8]) -> Option<Vec<u8>> {
    let mut body = Vec::new();
    loop {
        let line = rest.windows(2).position(|w| w == b"\r\n")?;
        let size = usize::from_str_radix(std::str::from_utf8(&rest[..line]).ok()?.split(';').next()?.trim(), 16).ok()?.min(BODY_MAX);
        if size == 0 {
            // И последняя пустая строка: закрыть раньше — для игры это обрыв связи.
            return (rest.len() >= line + 4).then_some(body);
        }
        body.extend_from_slice(rest.get(line + 2..line + 2 + size)?);
        rest = rest.get(line + 2 + size + 2..)?;
    }
}

fn accept(mut stream: TcpStream, token: &str) -> io::Result<Option<News>> {
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    stream.set_write_timeout(Some(Duration::from_secs(2)))?;
    let (mut buf, mut chunk) = (Vec::with_capacity(4096), [0u8; 4096]);
    // Где начинается тело и сколько в нём; длины нет — оно придёт кусками.
    let mut body = None;
    loop {
        if body.is_none() {
            if let Some(end) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                let head = String::from_utf8_lossy(&buf[..end]).to_ascii_lowercase();
                let value = |name: &str| head.lines().find_map(|line| line.strip_prefix(name)).unwrap_or("").trim().to_string();
                let length = (!value("transfer-encoding:").contains("chunked")).then(|| value("content-length:").parse::<usize>().unwrap_or(0));
                if !head.starts_with("post ") || length.is_some_and(|length| length > BODY_MAX) {
                    stream.write_all(b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")?;
                    return Ok(None);
                }
                // Просит разрешения прислать тело: без ответа ждал бы секунду, а игра столько не ждёт.
                if value("expect:").contains("100-continue") {
                    stream.write_all(b"HTTP/1.1 100 Continue\r\n\r\n")?;
                }
                body = Some((end + 4, length));
            }
        }
        if let Some((from, length)) = body {
            let whole = match length {
                Some(length) => buf.get(from..from + length).map(<[u8]>::to_vec),
                None => chunks(&buf[from..]),
            };
            if let Some(whole) = whole {
                let news = read(&whole, token);
                let status = if news.is_some() { "200 OK" } else { "403 Forbidden" };
                stream.write_all(format!("HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").as_bytes())?;
                return Ok(news);
            }
        }
        if buf.len() > if body.is_some() { BODY_MAX + 32 * 1024 } else { 16 * 1024 } {
            return Ok(None);
        }
        match stream.read(&mut chunk)? {
            0 => return Ok(None),
            n => buf.extend_from_slice(&chunk[..n]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    const TOKEN: &str = "0123456789abcdefghij";

    /// Сообщение, как его шлёт игра: часть чисел строками, свой номер — и игрока, и того, за кем он смотрит.
    fn say(stage: &str, step: &str, ct: u32, t: u32, own: Option<(&str, u32, u32)>) -> Vec<u8> {
        let player = match own {
            Some((team, kills, deaths)) => serde_json::json!({ "steamid": "7656", "team": team, "activity": "playing", "match_stats": { "kills": kills, "assists": 1, "deaths": deaths.to_string(), "mvps": 2, "score": 30 } }),
            None => serde_json::json!({ "steamid": "9999", "team": "CT", "activity": "playing", "match_stats": { "kills": 40, "assists": 9, "deaths": 0, "mvps": 9, "score": 99 } }),
        };
        serde_json::json!({
            "provider": { "name": "Counter-Strike: Global Offensive", "appid": 730, "steamid": "7656", "timestamp": 1 },
            "map": { "mode": "competitive", "name": "de_mirage", "phase": stage, "round": ct + t, "team_ct": { "score": ct }, "team_t": { "score": t.to_string() } },
            "round": { "phase": step },
            "player": player,
            "previously": { "round": { "phase": "live" } },
            "auth": { "token": TOKEN },
        })
        .to_string()
        .into_bytes()
    }

    fn menu() -> Vec<u8> {
        serde_json::json!({ "provider": { "appid": 730, "steamid": "7656" }, "player": { "steamid": "7656", "activity": "menu" }, "auth": { "token": TOKEN } }).to_string().into_bytes()
    }

    struct Game {
        table: Table,
        at: u64,
    }

    impl Game {
        fn new() -> Self {
            Game { table: Table::default(), at: 1_000_000 }
        }
        fn hear(&mut self, secs: u64, body: Vec<u8>) -> Vec<Event> {
            self.at += secs * 1000;
            self.table.take(&read(&body, TOKEN).unwrap(), self.at)
        }
    }

    #[test]
    fn only_our_game_is_heard() {
        assert!(read(&say("live", "live", 1, 0, None), "wrong").is_none());
        assert!(read(b"{\"auth\":{\"token\":\"0123456789abcdefghij\"},\"provider\":{\"appid\":570}}", TOKEN).is_none());
        assert!(read(b"not json", TOKEN).is_none());
        let news = read(&say("live", "freezetime", 3, 4, Some(("T", 7, 5))), TOKEN).unwrap();
        assert_eq!((news.ct, news.t, news.step, news.own), (3, 4, Step::Freeze, Some(Own { ct: false, kills: 7, assists: 1, deaths: 5, mvps: 2 })));
        assert_eq!(read(&menu(), TOKEN).unwrap(), News::default());
    }

    /// Весь матч: разминка, половины со сменой сторон, смерть и наблюдение за другими, конец.
    #[test]
    fn a_whole_match() {
        let mut game = Game::new();
        assert_eq!(game.hear(0, menu()), []);
        assert_eq!(game.hear(5, say("warmup", "live", 0, 0, Some(("CT", 3, 1)))), [Event::Map]);
        assert_eq!(game.hear(60, say("warmup", "live", 0, 0, Some(("CT", 9, 4)))), []);
        // Матч: раунд начинается, идёт, кончается.
        assert_eq!(game.hear(10, say("live", "freezetime", 0, 0, Some(("CT", 0, 0)))), [Event::Round]);
        let began = game.at;
        assert_eq!(game.hear(15, say("live", "live", 0, 0, Some(("CT", 0, 0)))), [Event::Go]);
        assert_eq!(game.table.freeze, 15);
        // Убили — дальше в сообщениях другой игрок, его цифры не наши.
        assert_eq!(game.hear(30, say("live", "live", 0, 0, Some(("CT", 1, 1)))), []);
        assert_eq!(game.hear(5, say("live", "live", 0, 0, None)), []);
        assert_eq!(game.hear(20, say("live", "over", 1, 0, None)), []);
        assert_eq!((game.table.now.own, game.table.now.foe, game.table.now.kills, game.table.now.deaths), (1, 0, 1, 1));
        // Тайм-аут растянул паузу: помнится обычная.
        assert_eq!(game.hear(7, say("live", "freezetime", 1, 0, Some(("CT", 1, 1)))), [Event::Round]);
        assert_eq!(game.hear(29, say("live", "live", 1, 0, Some(("CT", 1, 1)))), [Event::Go]);
        assert_eq!(game.table.freeze, 15);
        assert_eq!(game.hear(60, say("live", "over", 1, 1, Some(("CT", 3, 1)))), []);
        // Дальше половина 7:5, перерыв и смена сторон: счёт переехал вместе с командой, а смотрим ещё на другого.
        for (ct, t) in [(2, 1), (3, 1), (3, 2), (4, 2), (5, 2), (5, 3), (5, 4), (6, 4), (6, 5), (7, 5)] {
            game.hear(80, say("live", "over", ct, t, None));
        }
        assert_eq!(game.table.now.rounds, "+-++-++--+-+");
        // Счёт переехал раньше, чем сменилась сторона: это всё тот же матч.
        assert_eq!(game.hear(5, say("intermission", "over", 5, 7, Some(("CT", 12, 8)))), []);
        assert_eq!((game.table.now.own, game.table.now.foe, game.table.now.rounds.len()), (7, 5, 12));
        assert_eq!(game.hear(5, say("intermission", "over", 5, 7, None)), []);
        assert_eq!((game.table.now.own, game.table.now.foe), (7, 5));
        assert_eq!(game.hear(15, say("live", "freezetime", 5, 7, Some(("T", 12, 8)))), [Event::Round]);
        assert_eq!((game.table.now.own, game.table.now.foe), (7, 5));
        for t in 8..=12 {
            game.hear(80, say("live", "over", 5, t, Some(("T", 12 + t, 9))));
        }
        assert!(game.table.playing());
        assert_eq!(game.hear(90, say("gameover", "over", 5, 13, Some(("T", 25, 9)))), [Event::Done]);
        // Табло висит, сообщения идут — матч один.
        assert_eq!(game.hear(10, say("gameover", "over", 5, 13, Some(("T", 25, 9)))), []);
        assert!(!game.table.playing());
        let now = &game.table.now;
        assert_eq!((now.own, now.foe, now.kills, now.deaths, now.assists, now.mvps), (13, 5, 25, 9, 1, 2));
        assert_eq!((now.rounds.len(), now.at, now.map.as_str()), (18, began, "de_mirage"));
        assert!(now.counts() && now.secs > 1200);
        assert_eq!(game.hear(5, menu()), [Event::Left]);
        assert_eq!(game.hear(5, menu()), []);
    }

    /// Вылетел и вернулся — тот же матч; на том же сервере начался следующий — новый.
    #[test]
    fn back_again_and_the_next_one() {
        let mut game = Game::new();
        game.hear(0, say("live", "live", 4, 2, Some(("CT", 5, 3))));
        assert_eq!(game.table.now.rounds, "");
        game.hear(60, say("live", "over", 5, 2, Some(("CT", 6, 3))));
        assert_eq!(game.hear(1, menu()), [Event::Left]);
        assert_eq!(game.hear(120, say("live", "live", 5, 3, Some(("CT", 6, 3)))), [Event::Map]);
        assert_eq!((game.table.now.rounds.as_str(), game.table.now.own, game.table.now.foe), ("+-", 5, 3));
        game.hear(60, say("gameover", "over", 13, 3, Some(("CT", 20, 5))));
        // Следующий на том же сервере: счёт с нуля, без выхода в меню.
        game.hear(30, say("warmup", "live", 0, 0, Some(("CT", 0, 0))));
        assert_eq!(game.hear(30, say("live", "freezetime", 0, 0, Some(("CT", 0, 0)))), [Event::Round]);
        assert_eq!((game.table.now.own, game.table.now.kills, game.table.now.rounds.as_str(), game.table.playing()), (0, 0, "", true));
        // Перезапуск после разминки сбрасывает счёт — это тоже начало.
        game.hear(60, say("live", "over", 1, 0, Some(("CT", 2, 0))));
        game.hear(5, say("live", "freezetime", 0, 0, Some(("CT", 0, 0))));
        assert_eq!((game.table.now.own, game.table.now.rounds.as_str()), (0, ""));
        // Ушёл на полчаса и вернулся на ту же карту — это другой матч.
        game.hear(60, say("live", "over", 1, 0, Some(("CT", 2, 0))));
        game.hear(1, menu());
        game.hear(1800, say("live", "freezetime", 1, 0, Some(("CT", 0, 0))));
        assert_eq!(game.table.now.rounds, "");
    }

    #[test]
    fn only_real_matches_go_to_history() {
        let of = |mode: &str, own, foe| Match { mode: mode.into(), own, foe, deaths: 1, ..Default::default() }.counts();
        assert!(of("competitive", 13, 9) && of("scrimcomp2v2", 9, 3) && of("premier", 0, 13));
        assert!(!of("casual", 8, 3) && !of("deathmatch", 0, 0) && !of("competitive", 0, 0));
        // Смотрел запись чужого матча: своих цифр в сообщениях не было ни разу.
        assert!(!Match { mode: "competitive".into(), own: 13, foe: 9, ..Default::default() }.counts());
    }

    #[test]
    fn finds_the_game_and_reads_its_own_file() {
        let root = std::env::temp_dir().join(format!("saar-cs-{}", std::process::id()));
        let (steam, second) = (root.join("Steam"), root.join("Games"));
        let cfg = second.join("steamapps/common/Counter-Strike Global Offensive/game/csgo/cfg");
        std::fs::create_dir_all(steam.join("steamapps")).unwrap();
        std::fs::create_dir_all(&cfg).unwrap();
        assert_eq!(folder(&steam), None);
        std::fs::write(steam.join("steamapps/libraryfolders.vdf"), format!("\"libraryfolders\"\n{{\n\t\"0\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n\t\"1\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n}}\n", steam.display(), second.display())).unwrap();
        // Папка игры осталась, а сама она удалена: в библиотеке её нет.
        assert_eq!(folder(&steam), None);
        std::fs::write(second.join("steamapps/appmanifest_730.acf"), "\"AppState\"\n{\n\t\"appid\"\t\t\"730\"\n\t\"installdir\"\t\t\"Counter-Strike Global Offensive\"\n}\n").unwrap();
        assert_eq!(folder(&steam), Some(cfg));
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(vdf("\t\t\"path\"\t\t\"D:\\\\SteamLibrary\"", "path"), Some("D:\\\\SteamLibrary"));
        assert_eq!(config_read(&config(8733, TOKEN)), Some((8733, TOKEN.to_string())));
        assert_eq!(config_read("\"Saar\" { }"), None);
        assert!(config(8731, TOKEN).is_ascii());
    }

    #[test]
    fn hears_over_the_wire() {
        let (tx, rx) = mpsc::channel();
        let post = Post::open(0, TOKEN, move |news| drop(tx.send(news))).unwrap();
        let ask = |body: &[u8], method: &str| {
            let mut stream = TcpStream::connect(post.addr).unwrap();
            stream.write_all(format!("{method} /cs2 HTTP/1.1\r\nHost: x\r\nContent-Length: {}\r\n\r\n", body.len()).as_bytes()).unwrap();
            // Тело вторым куском, как бывает по-настоящему.
            stream.flush().unwrap();
            let _ = stream.write_all(body);
            let mut answer = String::new();
            let _ = stream.read_to_string(&mut answer);
            answer.lines().next().unwrap_or("").to_string()
        };
        assert_eq!(ask(&say("live", "freezetime", 2, 1, Some(("CT", 3, 1))), "POST"), "HTTP/1.1 200 OK");
        assert_eq!(rx.recv_timeout(Duration::from_secs(2)).unwrap().step, Step::Freeze);
        assert_eq!(ask(b"{\"auth\":{\"token\":\"nope\"}}", "POST"), "HTTP/1.1 403 Forbidden");
        assert_eq!(ask(b"", "GET"), "HTTP/1.1 400 Bad Request");
        // Другой способ прислать то же самое: спросить разрешения и отдать тело кусками.
        let mut stream = TcpStream::connect(post.addr).unwrap();
        stream.write_all(b"POST /cs2 HTTP/1.1\r\nTransfer-Encoding: chunked\r\nExpect: 100-continue\r\n\r\n").unwrap();
        let mut answer = [0u8; 25];
        stream.read_exact(&mut answer).unwrap();
        assert_eq!(&answer, b"HTTP/1.1 100 Continue\r\n\r\n");
        let body = say("live", "live", 2, 1, Some(("CT", 3, 1)));
        for piece in body.chunks(300) {
            stream.write_all(format!("{:x}\r\n", piece.len()).as_bytes()).unwrap();
            stream.write_all(piece).unwrap();
            stream.write_all(b"\r\n").unwrap();
        }
        stream.write_all(b"0\r\n\r\n").unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).unwrap();
        assert!(answer.starts_with("HTTP/1.1 200 OK"));
        assert_eq!(rx.recv_timeout(Duration::from_secs(2)).unwrap().step, Step::Live);
        assert!(rx.recv_timeout(Duration::from_millis(100)).is_err());
        let port = post.port();
        drop(post);
        // Порт свободен сразу: подключить заново можно тут же.
        std::thread::sleep(Duration::from_millis(100));
        assert!(TcpListener::bind((Ipv4Addr::LOCALHOST, port)).is_ok());
    }
}
