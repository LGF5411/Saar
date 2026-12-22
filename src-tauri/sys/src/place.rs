//! Рабочие места: какие окна открыты и где стоят — запомнить, а потом одним словом вернуть. Здесь только расчёты (тесты идут
//! и на Linux): кому из открытых окон какое место и куда его ставить, если монитор уже другой. Сами окна — в seats.rs.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Прямоугольник на общем поле всех мониторов, в точках.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// Монитор и то место на нём, которое не занято панелью задач.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Screen {
    pub name: String,
    pub work: Area,
    pub main: bool,
}

/// Запомненное окно.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Spot {
    /// Путь к программе.
    pub exe: String,
    /// Программа из магазина — её имя в списке приложений Windows (AUMID): по пути такую не запустить.
    pub id: String,
    /// Что в ней открыто: папка Проводника; у сайта, добавленного руками, — его адрес, а программы нет.
    pub open: String,
    /// «Google Chrome».
    pub name: String,
    /// Заголовок: по нему узнаётся нужное из двух окон одной программы.
    pub title: String,
    pub screen: String,
    /// Рабочая область того монитора, когда место запоминали.
    pub work: Area,
    /// Где стояло окно, считая от угла рабочей области.
    pub at: Area,
    pub max: bool,
    pub min: bool,
    /// На весь экран, без рамки и заголовка: игра или фильм. Такое окно только открываем — место оно выбирает само.
    pub full: bool,
}

impl Spot {
    /// Сайт: окна у него своего нет — откроется вкладкой в браузере.
    pub fn is_site(&self) -> bool {
        self.exe.is_empty() && self.id.is_empty()
    }
}

/// Куда поставить окно сейчас. Монитор тот же — точка в точку; другого размера — в той же доле; монитора нет — на главный.
pub fn fit(spot: &Spot, screens: &[Screen]) -> Area {
    let Some(screen) = screens.iter().find(|s| s.name == spot.screen).or_else(|| screens.iter().find(|s| s.main)).or(screens.first()) else {
        return Area { x: spot.work.x + spot.at.x, y: spot.work.y + spot.at.y, ..spot.at };
    };
    let (old, new, at) = (spot.work, screen.work, spot.at);
    let mut to = if (old.w, old.h) == (new.w, new.h) || old.w <= 0 || old.h <= 0 {
        Area { x: new.x + at.x, y: new.y + at.y, ..at }
    } else {
        let across = |v: i32| (v as i64 * new.w as i64 / old.w as i64) as i32;
        let down = |v: i32| (v as i64 * new.h as i64 / old.h as i64) as i32;
        Area { x: new.x + across(at.x), y: new.y + down(at.y), w: across(at.w), h: down(at.h) }
    };
    // За заголовок должно быть можно взяться: окно не уходит за край целиком. Невидимая рамка Windows (8 точек) — не в счёт.
    const GRIP: i32 = 120;
    to.w = to.w.clamp(GRIP, new.w + 16);
    to.h = to.h.clamp(60, new.h + 16);
    to.x = to.x.clamp(new.x + GRIP - to.w, new.x + new.w - GRIP);
    to.y = to.y.clamp(new.y - 8, new.y + new.h - 60);
    to
}

/// Какое из открытых окон встанет на какое место: сначала точные совпадения, потом похожие, потом любое окно той же программы.
/// `open` — в порядке Windows, верхние впереди. Нет такого — пусто: программу нужно запустить.
pub fn match_up(spots: &[Spot], open: &[Spot]) -> Vec<Option<usize>> {
    let mut got: Vec<Option<usize>> = vec![None; spots.len()];
    for close in [3, 2, 1] {
        for i in 0..spots.len() {
            if got[i].is_none() {
                got[i] = (0..open.len()).find(|n| !got.contains(&Some(*n)) && alike(&spots[i], &open[*n]) >= close);
            }
        }
    }
    got
}

/// 3 — то самое окно, 2 — похоже, 1 — хотя бы та же программа, 0 — чужое.
fn alike(a: &Spot, b: &Spot) -> u8 {
    if a.is_site() || !same_app(a, b) {
        return 0;
    }
    if !a.open.is_empty() || !b.open.is_empty() {
        return if same_path(&a.open, &b.open) { 3 } else { 0 }; // в Проводнике важна папка: чужую занимать нельзя
    }
    if a.title == b.title {
        return 3;
    }
    let words = |t: &str| -> Vec<String> { t.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() > 2).map(str::to_string).collect() };
    let (one, two) = (words(&a.title), words(&b.title));
    let shared = one.iter().filter(|w| two.contains(w)).count();
    if shared * 2 > one.len().min(two.len()) {
        2
    } else {
        1
    }
}

pub fn same_app(a: &Spot, b: &Spot) -> bool {
    if !a.id.is_empty() || !b.id.is_empty() {
        return a.id.eq_ignore_ascii_case(&b.id);
    }
    same_path(&a.exe, &b.exe) || (versioned(&a.exe).is_some() && versioned(&a.exe) == versioned(&b.exe))
}

fn same_path(a: &str, b: &str) -> bool {
    a.trim_end_matches('\\').to_lowercase() == b.trim_end_matches('\\').to_lowercase()
}

/// Discord, Figma, Slack живут в папке с номером версии («app-1.0.9175») и после обновления переезжают: общая папка и имя программы.
fn versioned(exe: &str) -> Option<(String, String)> {
    let mut parts: Vec<&str> = exe.split(['\\', '/']).collect();
    let file = parts.pop()?.to_lowercase();
    let folder = parts.pop()?;
    let number = folder.trim_start_matches("app-");
    let looks = number.contains('.') && number.chars().all(|c| c.is_ascii_digit() || c == '.');
    looks.then(|| (parts.join("\\").to_lowercase(), file))
}

/// Где эта программа лежит сейчас: переехала с обновлением — взять самую новую папку рядом.
pub fn alive(exe: &str) -> Option<PathBuf> {
    let path = Path::new(exe);
    if path.is_file() {
        return Some(path.to_path_buf());
    }
    versioned(exe)?;
    let (file, home) = (path.file_name()?, path.parent()?.parent()?);
    std::fs::read_dir(home)
        .ok()?
        .flatten()
        .map(|dir| dir.path().join(file))
        .filter(|p| p.is_file())
        .max_by_key(|p| p.metadata().and_then(|m| m.modified()).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spot(exe: &str, title: &str) -> Spot {
        Spot { exe: exe.into(), title: title.into(), ..Spot::default() }
    }
    fn screen(name: &str, x: i32, w: i32, h: i32, main: bool) -> Screen {
        Screen { name: name.into(), work: Area { x, y: 0, w, h }, main }
    }
    const CHROME: &str = r"C:\Program Files\Google\Chrome\Application\chrome.exe";

    #[test]
    fn same_screen_is_exact() {
        let s = Spot { screen: "B".into(), work: Area { x: 1920, y: 0, w: 1920, h: 1040 }, at: Area { x: 957, y: 0, w: 973, h: 1048 }, ..Spot::default() };
        let screens = [screen("A", 0, 1920, 1040, true), screen("B", 1920, 1920, 1040, false)];
        assert_eq!(fit(&s, &screens), Area { x: 2877, y: 0, w: 973, h: 1048 });
        // Второй монитор теперь слева от главного — окно едет вместе с ним.
        assert_eq!(fit(&s, &[screen("A", 0, 1920, 1040, true), screen("B", -1920, 1920, 1040, false)]).x, -963);
    }

    #[test]
    fn other_screen_keeps_the_share() {
        let s = Spot { screen: "B".into(), work: Area { x: 1920, y: 0, w: 1920, h: 1040 }, at: Area { x: 960, y: 0, w: 960, h: 1040 }, ..Spot::default() };
        assert_eq!(fit(&s, &[screen("A", 0, 2560, 1400, true)]), Area { x: 1280, y: 0, w: 1280, h: 1400 });
    }

    #[test]
    fn never_out_of_reach() {
        let s = Spot { screen: "A".into(), work: Area { x: 0, y: 0, w: 1920, h: 1040 }, at: Area { x: 1900, y: -300, w: 800, h: 600 }, ..Spot::default() };
        assert_eq!(fit(&s, &[screen("A", 0, 1920, 1040, true)]), Area { x: 1800, y: -8, w: 800, h: 600 });
        let snapped = Spot { at: Area { x: -8, y: 0, w: 976, h: 1048 }, ..s };
        assert_eq!(fit(&snapped, &[screen("A", 0, 1920, 1040, true)]), Area { x: -8, y: 0, w: 976, h: 1048 });
    }

    #[test]
    fn each_window_takes_its_own_place() {
        let spots = [spot(CHROME, "Лекции - Google Chrome"), spot(CHROME, "Почта - Google Chrome"), spot(r"C:\Windows\notepad.exe", "план.txt - Блокнот")];
        let open = [spot(CHROME, "Почта - Google Chrome"), spot(CHROME, "YouTube - Google Chrome"), spot(r"c:\windows\NOTEPAD.exe", "Безымянный - Блокнот")];
        assert_eq!(match_up(&spots, &open), [Some(1), Some(0), Some(2)]);
        assert_eq!(match_up(&spots, &open[..1]), [None, Some(0), None]);
    }

    #[test]
    fn a_folder_is_not_any_explorer_window() {
        let folder = |path: &str| Spot { open: path.into(), ..spot(r"C:\Windows\explorer.exe", path) };
        assert_eq!(match_up(&[folder(r"D:\Учёба")], &[folder(r"C:\Users"), folder(r"d:\учёба\")]), [Some(1)]);
        assert_eq!(match_up(&[folder(r"D:\Учёба")], &[folder(r"C:\Users")]), [None]);
    }

    #[test]
    fn store_apps_go_by_their_name() {
        let app = |id: &str| Spot { id: id.into(), ..spot(r"C:\Windows\System32\ApplicationFrameHost.exe", "x") };
        assert_eq!(match_up(&[app("Clock!App")], &[app("Photos!App"), app("Clock!App")]), [Some(1)]);
    }

    #[test]
    fn a_site_never_takes_a_window() {
        let site = Spot { open: "https://claude.ai".into(), ..Spot::default() };
        assert_eq!(match_up(&[site], &[spot(CHROME, "Claude")]), [None]);
    }

    #[test]
    fn updated_program_is_still_itself() {
        let old = spot(r"C:\Users\me\AppData\Local\Discord\app-1.0.9175\Discord.exe", "Друзья - Discord");
        let new = spot(r"C:\Users\me\AppData\Local\Discord\app-1.0.9180\Discord.exe", "#общий - Discord");
        assert!(same_app(&old, &new));
        assert!(!same_app(&old, &spot(r"C:\Users\me\AppData\Local\Slack\app-1.0.9175\slack.exe", "")));
    }

    #[test]
    fn finds_where_the_program_moved() {
        let home = std::env::temp_dir().join(format!("saar-place-{}", std::process::id()));
        for (dir, file) in [("app-1.0.1", "other.exe"), ("app-1.0.3", "chat.exe")] {
            std::fs::create_dir_all(home.join(dir)).unwrap();
            std::fs::write(home.join(dir).join(file), "x").unwrap();
        }
        let gone = home.join("app-1.0.2").join("chat.exe");
        assert_eq!(alive(&gone.to_string_lossy()), Some(home.join("app-1.0.3").join("chat.exe")));
        assert_eq!(alive(&home.join("tools").join("chat.exe").to_string_lossy()), None);
        std::fs::remove_dir_all(&home).unwrap();
    }
}
