//! «Разбор игры»: пока игра идёт, Saar копит замеры, а когда она закрылась — говорит, во что она упиралась.
//! Здесь чистая логика (тесты и на Linux); что советовать — решает страница (src/coach.js). Всё остаётся на этом ПК.
use crate::fps::Tally;
use crate::Stats;
use serde::Serialize;

/// Одна игра от запуска до закрытия. Свернули и вернулись — это та же игра.
#[derive(Clone, Debug, Default)]
pub struct Session {
    pub pid: u32,
    pub exe: String,
    pub path: String,
    /// Частота монитора, на котором она шла.
    pub hz: u32,
    pub frames: Tally,
    /// Сколько секунд она была на экране.
    secs: f64,
    cpu: Vec<u8>,
    core: Vec<u8>,
    gpu: Vec<u8>,
    temp: Vec<u8>,
    vram: Vec<u8>,
    ram: Vec<u8>,
    /// Ответы сети, мс; пропавшие считаются отдельно.
    ping: Vec<u16>,
    lost: u32,
}

/// Что вышло. Чего Saar не видел (нет разрешения на FPS, видеокарта не NVIDIA) — того здесь нет.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Report {
    pub exe: String,
    /// Сколько минут на экране.
    pub mins: u32,
    pub hz: u32,
    pub fps: Option<u32>,
    pub low: Option<u32>,
    /// gpu — видеокарта, cpu — процессор, cap — ограничитель кадров, mix — по очереди, пусто — не видно.
    pub limit: &'static str,
    /// Средняя загрузка, %.
    pub cpu: u8,
    pub gpu: Option<u8>,
    /// Обычный верх (выше — не больше двадцатой части времени): температура, память видеокарты и ПК, %.
    pub temp: Option<u8>,
    pub vram: Option<u8>,
    pub ram: u8,
    /// Пинг: обычный, доля всплесков и пропавших ответов, %.
    pub ping: Option<u16>,
    pub spikes: f32,
    pub lost: f32,
    /// Игра шла через рабочий стол Windows (в окне), а не напрямую.
    pub composed: bool,
    /// Игра лежит на обычном жёстком диске.
    pub hdd: bool,
}

/// Больше четырёх часов подряд — старые замеры уступают место новым.
const KEEP: usize = 7200;

fn mean(list: &[u8]) -> Option<u8> {
    (!list.is_empty()).then(|| (list.iter().map(|v| *v as u32).sum::<u32>() as f32 / list.len() as f32).round() as u8)
}

/// Значение, выше которого только доля top замеров.
fn upper<T: Copy + Ord>(list: &[T], top: f32) -> Option<T> {
    let mut sorted = list.to_vec();
    sorted.sort_unstable();
    sorted.get(((sorted.len() as f32 * (1.0 - top)) as usize).min(sorted.len().saturating_sub(1))).copied()
}

fn put<T>(list: &mut Vec<T>, value: T) {
    if list.len() >= KEEP {
        list.remove(0);
    }
    list.push(value);
}

impl Session {
    pub fn new(pid: u32, exe: &str, path: String, hz: u32) -> Self {
        Session { pid, exe: exe.to_string(), path, hz, ..Default::default() }
    }

    /// Игра на экране: очередной замер и сколько секунд прошло с прошлого.
    pub fn tick(&mut self, now: &Stats, secs: f64) {
        self.secs += secs.min(15.0);
        put(&mut self.cpu, now.cpu);
        put(&mut self.core, now.core);
        put(&mut self.ram, now.ram);
        if let Some(gpu) = &now.gpu {
            put(&mut self.gpu, gpu.load);
            put(&mut self.temp, gpu.temp);
            put(&mut self.vram, gpu.vram);
        }
    }

    /// Ответ сети; None — не пришёл.
    pub fn heard(&mut self, ms: Option<u32>) {
        match ms {
            Some(ms) => put(&mut self.ping, ms.min(u16::MAX as u32) as u16),
            None => self.lost += 1,
        }
    }

    /// Есть ли что сказать: игра шла не меньше mins минут и правда рисовала, а не просто висела на весь экран.
    pub fn worth(&self, mins: f64) -> bool {
        let drew = self.frames.frames() >= 1000 && self.frames.fps() >= 20.0;
        self.secs >= mins * 60.0 && (drew || mean(&self.gpu).is_some_and(|load| load >= 25))
    }

    fn limit(&self) -> &'static str {
        let seen = self.frames.limit();
        if !seen.is_empty() {
            return seen;
        }
        // Без кадров — по загрузке: видеокарта почти всё время на пределе или одно ядро процессора, пока она ждёт.
        match (mean(&self.gpu), mean(&self.core)) {
            (Some(gpu), _) if gpu >= 94 => "gpu",
            (Some(gpu), Some(core)) if gpu < 80 && core >= 88 => "cpu",
            _ => "",
        }
    }

    pub fn report(&self, hdd: bool) -> Report {
        let asked = self.ping.len() as f32 + self.lost as f32;
        // Нет ни одного ответа — сеть закрыта или выключена, это не потери.
        let ping = upper(&self.ping, 0.5);
        let share = |n: f32| if ping.is_some() && asked >= 30.0 { (1000.0 * n / asked).round() / 10.0 } else { 0.0 };
        let spike = ping.map_or(u16::MAX, |usual| usual.saturating_add(60).max(100));
        Report {
            exe: self.exe.clone(),
            mins: (self.secs / 60.0).round() as u32,
            hz: self.hz,
            fps: (self.frames.frames() >= 1000).then(|| self.frames.fps().round() as u32),
            low: Some(self.frames.low().round() as u32).filter(|low| *low > 0),
            limit: self.limit(),
            cpu: mean(&self.cpu).unwrap_or(0),
            gpu: mean(&self.gpu),
            temp: upper(&self.temp, 0.05).filter(|t| *t > 0),
            vram: upper(&self.vram, 0.05),
            ram: upper(&self.ram, 0.05).unwrap_or(0),
            ping,
            spikes: share(self.ping.iter().filter(|ms| **ms >= spike).count() as f32),
            lost: share(self.lost as f32),
            composed: self.frames.composed(),
            hdd,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Gpu;

    fn stats(cpu: u8, core: u8, gpu: Option<(u8, u8, u8)>) -> Stats {
        Stats { cpu, core, ram: 61, gpu: gpu.map(|(load, temp, vram)| Gpu { name: "RTX 3060".into(), load, temp, vram }), ..Default::default() }
    }

    fn play(minutes: u32, each: impl Fn(u32) -> Stats) -> Session {
        let mut game = Session::new(7, "game.exe", String::new(), 144);
        (0..minutes * 30).for_each(|i| game.tick(&each(i), 2.0));
        game
    }

    #[test]
    fn only_load_is_known() {
        let game = play(20, |i| stats(35, 70, Some((97 + (i % 3) as u8, 74 + (i % 40 == 0) as u8 * 9, 88))));
        assert!(game.worth(5.0));
        let said = game.report(false);
        assert_eq!((said.limit, said.mins, said.fps, said.low), ("gpu", 20, None, None));
        assert_eq!((said.gpu, said.vram, said.ram), (Some(98), Some(88), 61));
        assert_eq!(said.temp, Some(74), "редкий пик температуры — не обычный верх");
        assert_eq!(play(20, |_| stats(40, 96, Some((55, 60, 40)))).report(false).limit, "cpu");
        assert_eq!(play(20, |_| stats(40, 60, Some((55, 60, 40)))).report(false).limit, "", "ни то ни другое — не гадать");
        assert_eq!(play(20, |_| stats(40, 99, None)).report(false).limit, "", "видеокарту не видно — не гадать");
    }

    #[test]
    fn not_a_game() {
        // Слайды на весь экран: видеокарта отдыхает, кадров нет.
        assert!(!play(60, |_| stats(5, 20, Some((3, 40, 12)))).worth(5.0));
        assert!(!play(60, |_| stats(5, 20, None)).worth(5.0));
        // Игра на две минуты — рано судить.
        assert!(!play(2, |_| stats(30, 80, Some((99, 70, 50)))).worth(5.0));
    }

    #[test]
    fn network() {
        let mut game = play(10, |_| stats(30, 50, Some((60, 60, 50))));
        for i in 0..300 {
            game.heard(if i % 50 == 0 { None } else if i % 10 == 1 { Some(180) } else { Some(22) });
        }
        let said = game.report(true);
        assert_eq!((said.ping, said.spikes, said.lost, said.hdd), (Some(22), 10.0, 2.0, true));
        // Сеть молчит совсем — это не «100 % потерь».
        let mut deaf = play(10, |_| stats(30, 50, None));
        (0..300).for_each(|_| deaf.heard(None));
        assert_eq!((deaf.report(false).ping, deaf.report(false).lost), (None, 0.0));
    }

    #[test]
    fn long_game_does_not_grow_forever() {
        let game = play(300, |_| stats(30, 50, Some((60, 60, 50))));
        assert_eq!(game.cpu.len(), KEEP);
        assert_eq!(game.report(false).mins, 300);
    }
}
