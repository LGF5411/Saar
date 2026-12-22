//! Рабочие места: одно слово — и нужные программы открыты, а их окна стоят там, где он их когда-то поставил. Места хранит
//! страница (saar.places); здесь — посмотреть, что открыто, и вернуть всё как было.
use super::*;
use saar_sys::place::{fit, match_up, same_app, Area, Screen, Spot};
use saar_sys::seats::{self, Open};
use std::sync::atomic::AtomicU32;

/// Дольше не ждём: тяжёлая программа открывается и полминуты, а если окна всё нет — значит, не вышло.
const LONGEST: Duration = Duration::from_secs(40);
/// Все окна на местах и столько времени никто не закрылся и не переехал: заставки сменились самими программами.
const CALM: Duration = Duration::from_millis(1600);

#[derive(serde::Serialize)]
pub struct Look {
    spots: Vec<Spot>,
    screens: Vec<Screen>,
}

/// Что открыто сейчас: верхние окна — первыми. Нужно, чтобы запомнить место и показать его маленькой схемой экрана.
#[tauri::command(async)]
pub fn places_look() -> Look {
    let look = Look { spots: seats::windows_now().into_iter().map(|o| o.spot).collect(), screens: seats::screens_now() };
    selftest(format!("place look windows={} screens={}", look.spots.len(), look.screens.len()));
    look
}

#[derive(serde::Serialize, Clone)]
struct Step {
    name: String,
    ready: usize,
    total: usize,
    done: bool,
    /// Что не открылось или не послушалось: имена программ.
    lost: Vec<String>,
}

/// Номер последнего запуска: начали другое место — прежнее бросаем на полпути.
static TURN: AtomicU32 = AtomicU32::new(0);
/// Как стояли окна до места: (окно, где, развёрнуто, свёрнуто), верхние — первыми. Для «Вернуть как было».
static BEFORE: Mutex<Vec<(isize, Area, bool, bool)>> = Mutex::new(Vec::new());
/// Сайты, уже открытые местами: (адрес, окно браузера, где его вкладка).
static TABS: Mutex<Vec<(String, isize)>> = Mutex::new(Vec::new());

/// Открыть место: что уже открыто — переставить, чего нет — запустить и поставить, когда появится окно. `clear` — остальное свернуть.
#[tauri::command]
pub fn places_go(app: AppHandle, name: String, spots: Vec<Spot>, clear: bool) {
    let turn = TURN.fetch_add(1, Ordering::Relaxed) + 1;
    std::thread::spawn(move || go(&app, turn, name, spots, clear));
}

/// Вернуть окна, как стояли до места. Открытые им программы остаются.
#[tauri::command]
pub fn places_back(app: AppHandle) {
    TURN.fetch_add(1, Ordering::Relaxed);
    std::thread::spawn(move || {
        let was = std::mem::take(&mut *BEFORE.lock().unwrap());
        let live: Vec<_> = was.iter().filter(|w| seats::is_open(w.0)).collect();
        live.iter().filter(|w| seats::stand(w.0) != (w.1, w.2, w.3)).for_each(|w| {
            seats::put(w.0, w.1, w.2, w.3);
        });
        std::thread::sleep(Duration::from_millis(250));
        let up: Vec<isize> = live.iter().filter(|w| !w.3).map(|w| w.0).collect();
        up.iter().rev().for_each(|hwnd| seats::lift(*hwnd));
        if let Some(first) = up.first() {
            seats::front(*first);
        }
        selftest(format!("place back windows={}/{}", live.len(), was.len()));
        let _ = app.emit("places", serde_json::json!({ "back": true }));
    });
}

fn go(app: &AppHandle, turn: u32, name: String, spots: Vec<Spot>, clear: bool) {
    let start = Instant::now();
    let (sites, spots): (Vec<Spot>, Vec<Spot>) = spots.into_iter().partition(Spot::is_site);
    let screens = seats::screens_now();
    let total = spots.len();
    let mut seat: Vec<Option<isize>> = vec![None; total];
    let mut puts = vec![0u8; total];
    let mut stuck = vec![false; total];
    let say = |seat: &[Option<isize>], stuck: &[bool], done: bool| {
        let lost = (0..total).filter(|i| done && (seat[*i].is_none() || stuck[*i])).map(|i| spots[i].name.clone()).collect();
        let _ = app.emit("places", Step { name: name.clone(), ready: seat.iter().flatten().count(), total, done, lost });
    };
    let place = |i: usize, hwnd: isize, puts: &mut [u8], stuck: &mut [bool]| {
        let to = fit(&spots[i], &screens);
        if !spots[i].full && puts[i] < 3 && !seats::stands(hwnd, to, spots[i].max, spots[i].min) {
            puts[i] += 1;
            stuck[i] = !seats::put(hwnd, to, spots[i].max, spots[i].min);
            selftest(format!("place put {} {},{} {}x{} max={} min={} ok={} at={} ms", exe_of(&spots[i]), to.x, to.y, to.w, to.h, spots[i].max, spots[i].min, !stuck[i], start.elapsed().as_millis()));
        }
    };
    // Сайты: окно, где сайт уже открывали, ещё живо — вкладка там же, второй такой не надо.
    let (mut fresh, tabs) = tabs_now(sites.into_iter().map(|s| s.open).collect());

    // Что уже открыто — на места.
    let open = seats::windows_now();
    *BEFORE.lock().unwrap() = open.iter().map(|o| (o.hwnd, seats::stand(o.hwnd))).map(|(hwnd, (at, max, min))| (hwnd, at, max, min)).collect();
    seated(&spots, &open, &mut seat);
    for i in 0..total {
        if let Some(hwnd) = seat[i] {
            place(i, hwnd, &mut puts, &mut stuck);
        }
    }
    if clear {
        open.iter().filter(|o| !o.spot.min && !seat.contains(&Some(o.hwnd)) && !tabs.contains(&o.hwnd)).for_each(|o| seats::fold(o.hwnd));
    }
    // Чего нет — открыть. Второе окно той же программы просим открыть особо; закрытый браузер — сразу с сайтами места.
    let mut asked: Vec<usize> = Vec::new();
    let mut with_sites: Option<(usize, Vec<String>)> = None;
    for i in (0..total).filter(|i| seat[*i].is_none()).collect::<Vec<_>>() {
        let again = open.iter().any(|o| same_app(&o.spot, &spots[i])) || asked.iter().any(|n| same_app(&spots[*n], &spots[i]));
        let urls = if !again && seats::is_browser(&spots[i]) { std::mem::take(&mut fresh) } else { Vec::new() };
        if seats::start(&spots[i], again, &urls) {
            asked.push(i);
        }
        if !urls.is_empty() {
            with_sites = Some((i, urls));
        }
        std::thread::sleep(Duration::from_millis(120));
    }
    selftest(format!("place go spots={total} open={} started={} sites={}", total - asked.len(), asked.len(), fresh.len() + with_sites.as_ref().map_or(0, |(_, urls)| urls.len())));
    say(&seat, &stuck, false);

    // Ждать окон. Заставка закрылась — место снова ждёт; программа встала по-своему — ещё раз.
    let mut calm = Instant::now();
    while TURN.load(Ordering::Relaxed) == turn && start.elapsed() < LONGEST {
        let waiting = asked.iter().any(|i| seat[*i].is_none());
        if !waiting && calm.elapsed() > CALM {
            break;
        }
        std::thread::sleep(Duration::from_millis(300));
        let was = seat.clone();
        seat.iter_mut().filter(|s| s.is_some_and(|hwnd| !seats::is_open(hwnd))).for_each(|s| *s = None);
        if seat.iter().any(Option::is_none) {
            seated(&spots, &seats::windows_now(), &mut seat);
        }
        for i in 0..total {
            let Some(hwnd) = seat[i] else { continue };
            if was[i] != seat[i] {
                puts[i] = 0;
                seats::settled(hwnd, Duration::from_millis(1200));
            }
            place(i, hwnd, &mut puts, &mut stuck);
        }
        if was != seat {
            calm = Instant::now();
            say(&seat, &stuck, false);
        }
    }
    if TURN.load(Ordering::Relaxed) != turn {
        return;
    }
    // Остальные сайты — вкладками в браузере, который уже на месте; поэтому раньше, чем решать, кто над кем.
    let mut tab = with_sites.and_then(|(i, urls)| seat[i].map(|hwnd| tabs_keep(urls, hwnd)));
    if !fresh.is_empty() {
        seats::browse(&fresh, spots.iter().find(|spot| seats::is_browser(spot)));
        std::thread::sleep(Duration::from_millis(900));
        // Браузер был закрыт — его окно появится не сразу.
        let until = Instant::now() + Duration::from_secs(6);
        while seats::browser_now().is_none() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(300));
        }
        tab = seats::browser_now().map(|hwnd| tabs_keep(fresh, hwnd));
    }
    // Кто над кем: верхние поднимаем последними, самому верхнему — фокус. Браузер с сайтами, для которого нет своего места, — сверху.
    let mut up: Vec<isize> = (0..total).filter(|i| !spots[*i].min).filter_map(|i| seat[i]).collect();
    let tab = tab.into_iter().chain(tabs).find(|hwnd| !seat.contains(&Some(*hwnd)));
    tab.into_iter().for_each(|hwnd| up.insert(0, hwnd));
    up.iter().rev().for_each(|hwnd| seats::lift(*hwnd));
    let front = up.first().is_some_and(|hwnd| seats::front(*hwnd));
    selftest(format!("place done ready={}/{total} stuck={} front={front} ms={}", seat.iter().flatten().count(), stuck.iter().filter(|s| **s).count(), start.elapsed().as_millis()));
    say(&seat, &stuck, true);
}

/// Каких сайтов ещё нет и в каких окнах браузера остальные.
fn tabs_now(sites: Vec<String>) -> (Vec<String>, Vec<isize>) {
    let mut tabs = TABS.lock().unwrap();
    tabs.retain(|(_, hwnd)| seats::is_open(*hwnd));
    let fresh = sites.iter().filter(|site| !tabs.iter().any(|(url, _)| url == *site)).cloned().collect();
    (fresh, tabs.iter().filter(|(url, _)| sites.contains(url)).map(|(_, hwnd)| *hwnd).collect())
}

/// Запомнить, в каком окне браузера открылись сайты.
fn tabs_keep(sites: Vec<String>, hwnd: isize) -> isize {
    TABS.lock().unwrap().extend(sites.into_iter().map(|url| (url, hwnd)));
    hwnd
}

/// Рассадить открытые окна по свободным местам.
fn seated(spots: &[Spot], open: &[Open], seat: &mut [Option<isize>]) {
    let want: Vec<usize> = (0..spots.len()).filter(|i| seat[*i].is_none()).collect();
    let free: Vec<&Open> = open.iter().filter(|o| !seat.contains(&Some(o.hwnd))).collect();
    let (asks, have): (Vec<Spot>, Vec<Spot>) = (want.iter().map(|i| spots[*i].clone()).collect(), free.iter().map(|o| o.spot.clone()).collect());
    for (i, n) in want.into_iter().zip(match_up(&asks, &have)) {
        seat[i] = n.map(|n| free[n].hwnd);
    }
}

fn exe_of(spot: &Spot) -> &str {
    if spot.id.is_empty() { spot.exe.rsplit('\\').next().unwrap_or("") } else { &spot.id }
}
