//! «День в цифрах»: сколько времени он провёл за компьютером, в играх и с музыкой — по дням.
//! Всё живёт только на этом ПК (days.json в папке данных Saar) и никуда не отправляется.
//! День начинается в 5:00: ночная игра до трёх часов — это ещё вчерашний вечер, а не новый день.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Сколько дней помнить.
pub const KEEP_DAYS: usize = 35;
/// Сколько программ, игр и песен держать за день: при переполнении отбрасываются самые короткие.
const KEEP_NAMES: usize = 24;
/// Сколько секунд программа должна пробыть на весь экран, чтобы считаться игрой.
pub const GAME_SURE: u32 = 60;
/// С какого часа начинается новый день.
pub const DAY_STARTS: u32 = 5;

/// Один день. Время — в секундах.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Day {
    /// «2026-12-21» — по местному времени, с поправкой на 5:00.
    pub date: String,
    /// За компьютером: была мышь или клавиатура за последние минуты, либо шла игра или видео на весь экран.
    pub pc: u32,
    /// В играх (игра на весь экран).
    pub game: u32,
    /// Играла музыка (или другое, что Windows показывает в своём плеере).
    pub music: u32,
    /// Игры: название → секунды.
    pub games: BTreeMap<String, u32>,
    /// Программа на переднем плане, пока он за компьютером и не в игре: название → секунды.
    pub apps: BTreeMap<String, u32>,
    /// Песни: «Исполнитель — Название» → секунды.
    pub tracks: BTreeMap<String, u32>,
    /// Первая и последняя минута за компьютером: «09:42».
    pub first: String,
    pub last: String,
    /// Что сделано за день: timer, todo, shot, tr… → сколько раз.
    pub done: BTreeMap<String, u32>,
}

/// Что происходит сейчас — один замер.
#[derive(Clone, Copy, Debug, Default)]
pub struct Sample<'a> {
    /// Он за компьютером.
    pub active: bool,
    /// Идёт игра: её название.
    pub game: Option<&'a str>,
    /// Сколько секунд она шла до того, как стало ясно, что это игра: в счёт игр они идут, за компьютером уже посчитаны.
    pub early: u32,
    /// Программа на переднем плане.
    pub app: Option<&'a str>,
    /// Играет музыка: «Исполнитель — Название».
    pub track: Option<&'a str>,
}

/// Все дни: старые сначала. `off` — он выключил подсчёт в «Настройках».
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Days {
    pub off: bool,
    /// Записи до 0.37 уже почищены от «игр», которые играми не были.
    pub tidy: bool,
    pub days: Vec<Day>,
}

fn leap(y: i32) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

fn month_days(y: i32, m: u32) -> u32 {
    match m {
        4 | 6 | 9 | 11 => 30,
        2 if leap(y) => 29,
        2 => 28,
        _ => 31,
    }
}

/// Дата дня для местного времени: до 5:00 — ещё вчерашний день.
pub fn day_of(y: i32, m: u32, d: u32, h: u32) -> String {
    let (y, m, d) = if h >= DAY_STARTS {
        (y, m, d)
    } else if d > 1 {
        (y, m, d - 1)
    } else if m > 1 {
        (y, m - 1, month_days(y, m - 1))
    } else {
        (y - 1, 12, 31)
    };
    format!("{y:04}-{m:02}-{d:02}")
}

fn bump(map: &mut BTreeMap<String, u32>, key: &str, secs: u32) {
    let key: String = key.trim().chars().take(80).collect();
    if key.is_empty() {
        return;
    }
    *map.entry(key).or_insert(0) += secs;
    if map.len() > KEEP_NAMES * 2 {
        let mut all: Vec<(String, u32)> = std::mem::take(map).into_iter().collect();
        all.sort_by(|a, b| b.1.cmp(&a.1));
        all.truncate(KEEP_NAMES);
        map.extend(all);
    }
}

impl Day {
    /// До 0.37 игрой считалось всё, что на миг заняло весь экран: сам Saar, Проводник, рамка снимка. Меньше минуты за
    /// день — это они.
    fn tidy(&mut self) {
        let mut brief = 0;
        self.games.retain(|name, secs| {
            let game = *secs >= GAME_SURE && name != "Saar";
            brief += if game { 0 } else { *secs };
            game
        });
        self.game = self.game.saturating_sub(brief);
    }
}

impl Days {
    /// Прочитать сохранённое; битый или чужой файл — начать заново, а не падать.
    pub fn from_json(text: &str) -> Days {
        let mut days: Days = serde_json::from_str(text).unwrap_or_default();
        if !std::mem::replace(&mut days.tidy, true) {
            days.days.iter_mut().for_each(Day::tidy);
        }
        days
    }

    pub fn to_json(&mut self) -> String {
        self.tidy = true;
        serde_json::to_string(self).unwrap_or_default()
    }

    fn day_mut(&mut self, date: &str) -> &mut Day {
        if let Some(i) = self.days.iter().position(|d| d.date == date) {
            return &mut self.days[i];
        }
        self.days.push(Day { date: date.to_string(), ..Default::default() });
        // Часы перевели назад — новый день может оказаться не последним: держим по порядку.
        self.days.sort_by(|a, b| a.date.cmp(&b.date));
        let extra = self.days.len().saturating_sub(KEEP_DAYS);
        self.days.drain(..extra);
        let i = self.days.iter().position(|d| d.date == date).unwrap_or(self.days.len() - 1);
        &mut self.days[i]
    }

    /// Добавить замер длиной `secs`. Возвращает, изменилось ли что-то (тогда стоит сохранить).
    pub fn add(&mut self, date: &str, hhmm: &str, s: &Sample, secs: u32) -> bool {
        if self.off || secs == 0 || !(s.active || s.track.is_some()) {
            return false;
        }
        let day = self.day_mut(date);
        if s.active {
            day.pc += secs;
            if day.first.is_empty() {
                day.first = hhmm.to_string();
            }
            day.last = hhmm.to_string();
            if let Some(game) = s.game {
                day.game += secs + s.early;
                bump(&mut day.games, game, secs + s.early);
            } else if let Some(app) = s.app {
                bump(&mut day.apps, app, secs);
            }
        }
        if let Some(track) = s.track {
            day.music += secs;
            bump(&mut day.tracks, track, secs);
        }
        true
    }

    /// Отметить сделанное: закончился таймер, вычеркнул пункт, снял экран.
    pub fn mark(&mut self, date: &str, what: &str) -> bool {
        if self.off {
            return false;
        }
        let what: String = what.chars().filter(|c| c.is_ascii_alphanumeric()).take(16).collect();
        if what.is_empty() {
            return false;
        }
        *self.day_mut(date).done.entry(what).or_insert(0) += 1;
        true
    }

    /// Последние `n` дней, старые сначала.
    pub fn recent(&self, n: usize) -> Vec<Day> {
        self.days[self.days.len().saturating_sub(n)..].to_vec()
    }

    pub fn get(&self, date: &str) -> Option<&Day> {
        self.days.iter().find(|d| d.date == date)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(active: bool) -> Sample<'static> {
        Sample { active, ..Default::default() }
    }

    #[test]
    fn day_starts_at_five() {
        assert_eq!(day_of(2026, 12, 21, 5), "2026-12-21");
        assert_eq!(day_of(2026, 12, 21, 23), "2026-12-21");
        assert_eq!(day_of(2026, 12, 22, 2), "2026-12-21");
        assert_eq!(day_of(2026, 1, 1, 3), "2025-12-31");
        assert_eq!(day_of(2024, 3, 1, 4), "2024-02-29");
        assert_eq!(day_of(2026, 3, 1, 0), "2026-02-28");
        assert_eq!(day_of(2026, 5, 1, 1), "2026-04-30");
        assert_eq!(day_of(2000, 3, 1, 1), "2000-02-29");
        assert_eq!(day_of(1900, 3, 1, 1), "1900-02-28");
    }

    #[test]
    fn counts_pc_games_apps_and_music() {
        let mut days = Days::default();
        let d = "2026-12-21";
        assert!(days.add(d, "09:42", &Sample { active: true, app: Some("Google Chrome"), ..Default::default() }, 5));
        assert!(days.add(d, "09:43", &Sample { active: true, app: Some("Google Chrome"), track: Some("M83 — Midnight City"), ..Default::default() }, 5));
        assert!(days.add(d, "20:10", &Sample { active: true, game: Some("Counter-Strike 2"), app: Some("Counter-Strike 2"), ..Default::default() }, 5));
        // Отошёл, а музыка играет: время за ПК не идёт, музыка — идёт.
        assert!(days.add(d, "21:00", &Sample { active: false, track: Some("M83 — Midnight City"), ..Default::default() }, 5));
        // Отошёл, тишина — ничего не считается.
        assert!(!days.add(d, "21:01", &at(false), 5));
        let day = days.get(d).unwrap();
        assert_eq!((day.pc, day.game, day.music), (15, 5, 10));
        assert_eq!(day.apps.get("Google Chrome"), Some(&10));
        assert_eq!(day.apps.get("Counter-Strike 2"), None, "время игры не попадает в программы");
        assert_eq!(day.games.get("Counter-Strike 2"), Some(&5));
        assert_eq!(day.tracks.get("M83 — Midnight City"), Some(&10));
        assert_eq!((day.first.as_str(), day.last.as_str()), ("09:42", "20:10"));
    }

    #[test]
    fn keeps_five_weeks_in_order() {
        let mut days = Days::default();
        for i in 1..=40u32 {
            let date = format!("2026-{:02}-{:02}", 1 + (i - 1) / 28, 1 + (i - 1) % 28);
            days.add(&date, "10:00", &at(true), 60);
        }
        assert_eq!(days.days.len(), KEEP_DAYS);
        assert_eq!(days.days.first().unwrap().date, "2026-01-06");
        assert_eq!(days.days.last().unwrap().date, "2026-02-12");
        // Часы перевели назад: старый день встаёт на своё место, порядок сохраняется.
        days.add("2026-02-01", "10:00", &at(true), 60);
        assert!(days.days.windows(2).all(|w| w[0].date < w[1].date));
        assert_eq!(days.get("2026-02-01").unwrap().pc, 120);
        assert_eq!(days.recent(3).iter().map(|d| d.date.as_str()).collect::<Vec<_>>(), ["2026-02-10", "2026-02-11", "2026-02-12"]);
    }

    #[test]
    fn many_names_keep_the_longest() {
        let mut days = Days::default();
        let d = "2026-12-21";
        for i in 0..100u32 {
            let name = format!("app{i}");
            days.add(d, "10:00", &Sample { active: true, app: Some(&name), ..Default::default() }, i + 1);
        }
        let apps = &days.get(d).unwrap().apps;
        assert!(apps.len() <= KEEP_NAMES * 2);
        assert!(apps.contains_key("app99"), "самая долгая программа остаётся");
        assert!(!apps.contains_key("app0"));
    }

    #[test]
    fn off_counts_nothing_and_marks() {
        let mut days = Days::default();
        assert!(days.mark("2026-12-21", "todo"));
        assert!(days.mark("2026-12-21", "todo"));
        assert!(!days.mark("2026-12-21", "!!"));
        assert_eq!(days.get("2026-12-21").unwrap().done.get("todo"), Some(&2));
        days.off = true;
        assert!(!days.add("2026-12-21", "10:00", &at(true), 5));
        assert!(!days.mark("2026-12-21", "todo"));
        assert_eq!(days.get("2026-12-21").unwrap().pc, 0);
    }

    #[test]
    fn json_round_trip_and_broken_files() {
        let mut days = Days::default();
        days.add("2026-12-21", "10:00", &Sample { active: true, app: Some("Блокнот"), ..Default::default() }, 30);
        let back = Days::from_json(&days.to_json());
        assert_eq!(back, days);
        assert!(Days::from_json("").days.is_empty());
        assert!(Days::from_json("{не json").days.is_empty());
        // Старый или неполный файл: недостающее — по умолчанию.
        let partial = Days::from_json(r#"{"days":[{"date":"2026-12-20","pc":60}]}"#);
        assert_eq!(partial.days[0].pc, 60);
        assert!(!partial.off && partial.days[0].apps.is_empty());
    }

    #[test]
    fn first_minute_joins_the_game_once_it_is_sure() {
        let mut days = Days::default();
        let d = "2026-12-21";
        // Первая минута: он за компьютером, но игра ли это — ещё неизвестно.
        for _ in 0..12 {
            days.add(d, "20:00", &at(true), 5);
        }
        assert_eq!((days.get(d).unwrap().pc, days.get(d).unwrap().game), (60, 0));
        days.add(d, "20:01", &Sample { active: true, game: Some("Terraria"), early: 60, ..Default::default() }, 5);
        days.add(d, "20:01", &Sample { active: true, game: Some("Terraria"), ..Default::default() }, 5);
        let day = days.get(d).unwrap();
        assert_eq!((day.pc, day.game, day.games["Terraria"]), (70, 70, 70));
    }

    #[test]
    fn old_brief_games_are_dropped_once() {
        let mut days = Days::from_json(
            r#"{"days":[{"date":"2026-12-20","pc":9000,"game":7498,"games":{"Counter-Strike 2":7378,"Проводник":55,"Игра":40,"Ножницы":25}},
                        {"date":"2026-12-21","pc":500,"game":90,"games":{"Saar":90}}]}"#,
        );
        let day = days.get("2026-12-20").unwrap();
        assert_eq!((day.pc, day.game, day.games.len()), (9000, 7378, 1));
        let day = days.get("2026-12-21").unwrap();
        assert_eq!((day.pc, day.game, day.games.len()), (500, 0, 0));
        // Своё, уже новое, при следующем запуске не трогает.
        days.add("2026-12-22", "20:00", &Sample { active: true, game: Some("Terraria"), ..Default::default() }, 5);
        let again = Days::from_json(&days.to_json());
        assert_eq!(again.get("2026-12-22").unwrap().games["Terraria"], 5);
    }
}
