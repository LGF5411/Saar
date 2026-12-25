//! Системная часть Saar: всё, что зависит от Windows, собрано здесь,
//! чтобы приложение (src-tauri/src) оставалось простым.
use serde::Serialize;

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Media {
    pub title: String,
    pub artist: String,
    pub app: String,
    pub playing: bool,
    pub position_ms: u64,
    pub duration_ms: u64,
    /// Во сколько раз быстрее обычного: лекции часто смотрят на 1,5×. 0 — плеер не сказал.
    pub speed: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Audio {
    pub volume: u8,
    pub muted: bool,
    pub device: String,
}

/// Монитор с яркостью по кабелю (DDC/CI): номер, название, яркость в процентах и сколько у неё ступеней.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Screen {
    pub index: u32,
    pub name: String,
    pub percent: u32,
    pub levels: u32,
}

/// «Регион» Windows: страна («EE»), часы на 12 («6:05 PM») и американские меры — от них в английском Saar градусы и ветер.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Region {
    pub country: String,
    pub hours12: bool,
    pub inches: bool,
}

/// Уведомление другой программы (мессенджер, почта, браузер). Хранится только в памяти.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Toast {
    pub id: u32,
    /// Название программы, как его показывает Windows («Telegram Desktop», «WhatsApp»).
    pub app: String,
    /// Её AppUserModelID — по нему программу можно открыть.
    pub aumid: String,
    /// Первая строка (обычно собеседник или чат) и остальное — само сообщение.
    pub title: String,
    pub body: String,
    /// Когда пришло: миллисекунды Unix.
    pub at: i64,
}

impl Toast {
    /// Это зовёт Claude — его программа для Windows (обычный установщик или Microsoft Store). Сайт claude.ai в браузере так не узнать:
    /// адрес сайта под уведомлением Windows другим программам не показывает.
    pub fn from_claude(&self) -> bool {
        let id = self.aumid.to_lowercase();
        id.starts_with("claude_") || id.contains("anthropic") || self.app.trim().eq_ignore_ascii_case("claude")
    }
}

/// Какой программе принадлежит имя для уведомлений (AppUserModelID): у окон ищем её файл.
pub fn notifier_exe(aumid: &str) -> String {
    let id = aumid.to_lowercase();
    if id.starts_with("claude_") || id.contains("anthropic") {
        return "claude.exe".into();
    }
    if id.ends_with(".exe") { id } else { id + ".exe" }
}

/// Какие уведомления новые, а какие человек убрал. Программе из магазина Windows хранит их в «Центре уведомлений», а многим
/// остальным в Windows 10 — нет: уведомление пропадает само, едва погаснет его окошко, и это ещё не «прочитано».
/// Остаются ли они у программы, видно по делу: хоть одно пролежало дольше любого окошка.
#[derive(Default)]
pub struct ToastShelf {
    seen: std::collections::HashMap<u32, String>,
    stay: std::collections::HashSet<String>,
}

impl ToastShelf {
    /// Дольше окошко на экране не держится, мс.
    const SHOWN: i64 = 120_000;

    /// Запомнить уведомление; true — раньше его не было.
    pub fn is_new(&mut self, t: &Toast, now: i64) -> bool {
        if t.aumid.contains('!') || now - t.at > Self::SHOWN {
            self.stay.insert(t.aumid.clone());
        }
        self.seen.insert(t.id, t.aumid.clone()).is_none()
    }

    /// Каких больше нет в списке, потому что их убрали.
    pub fn removed(&mut self, list: &[Toast]) -> Vec<u32> {
        let gone: Vec<u32> = self.seen.keys().filter(|id| !list.iter().any(|t| t.id == **id)).copied().collect();
        gone.into_iter().filter(|id| self.seen.remove(id).is_some_and(|aumid| self.stay.contains(&aumid))).collect()
    }

    pub fn forget(&mut self) {
        self.seen.clear();
    }
}

/// Временный файл идущей загрузки браузера → имя будущего файла.
/// Chrome, Edge и другие на Chromium пишут «имя.crdownload» (а до выбора имени — «Unconfirmed 123.crdownload»),
/// Firefox — «имя.part», Opera — «имя.opdownload». None — это не загрузка.
/// Второе значение — имя ещё не известно (Chrome не решил, как назвать файл).
pub fn download_target(file: &str) -> Option<(String, bool)> {
    let lower = file.to_lowercase();
    let stem = [".crdownload", ".part", ".opdownload", ".partial"]
        .iter()
        .find(|ext| lower.ends_with(*ext) && lower.len() > ext.len())
        .map(|ext| &file[..file.len() - ext.len()])?;
    let unconfirmed = stem.starts_with("Unconfirmed ") && stem[12..].chars().all(|c| c.is_ascii_digit());
    Some((stem.to_string(), unconfirmed))
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Power {
    pub has_battery: bool,
    pub plugged: bool,
    pub percent: u8,
}

/// Программа из дока: имя для подписи и полный путь к exe.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct App {
    pub name: String,
    pub path: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Gpu {
    pub name: String,
    pub load: u8,
    pub temp: u8,
    pub vram: u8,
}

/// Нагрузка на компьютер в один момент времени.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Stats {
    pub cpu: u8,
    /// Самое занятое ядро: игра часто держится за одно, и общая загрузка его прячет.
    pub core: u8,
    pub ram: u8,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
    pub gpu: Option<Gpu>,
    /// Скорость сети, байт в секунду.
    pub down: u64,
    pub up: u64,
}

/// Снимает показания: процессор, память, сеть и видеокарта NVIDIA (её родная библиотека).
/// Живёт в одном потоке: создать и опрашивать там же.
pub struct Monitor {
    cores: Vec<(u64, u64)>,
    nets: Vec<(u32, u64, u64)>,
    last: std::time::Instant,
    #[cfg(windows)]
    nvml: Option<nvml_wrapper::Nvml>,
}

/// Загрузка между двумя замерами, %: весь процессор и самое занятое ядро.
fn busy(was: &[(u64, u64)], now: &[(u64, u64)]) -> (f32, f32) {
    let (mut idle, mut all, mut top) = (0, 0, 0.0f32);
    for ((idle_was, all_was), (idle_now, all_now)) in was.iter().zip(now) {
        let (i, a) = (idle_now.saturating_sub(*idle_was), all_now.saturating_sub(*all_was));
        if a > 0 {
            top = top.max(100.0 - 100.0 * i as f32 / a as f32);
        }
        (idle, all) = (idle + i, all + a);
    }
    (if all > 0 { 100.0 - 100.0 * idle as f32 / all as f32 } else { 0.0 }, top)
}

/// Сколько байт пришло и ушло между двумя замерами. Только что подключённая карта — со следующего раза.
fn moved(was: &[(u32, u64, u64)], now: &[(u32, u64, u64)]) -> (u64, u64) {
    now.iter()
        .filter_map(|n| was.iter().find(|w| w.0 == n.0).map(|w| (n.1.saturating_sub(w.1), n.2.saturating_sub(w.2))))
        .fold((0, 0), |sum, one| (sum.0 + one.0, sum.1 + one.1))
}

impl Monitor {
    pub fn new() -> Self {
        Self {
            cores: load::cores(),
            nets: load::nets(),
            last: std::time::Instant::now(),
            #[cfg(windows)]
            nvml: nvml_wrapper::Nvml::init().ok(),
        }
    }

    pub fn sample(&mut self) -> Stats {
        let secs = self.last.elapsed().as_secs_f64().max(0.2);
        self.last = std::time::Instant::now();
        let (cores, nets) = (load::cores(), load::nets());
        let (cpu, core) = busy(&self.cores, &cores);
        let (down, up) = moved(&self.nets, &nets);
        (self.cores, self.nets) = (cores, nets);
        let (used, total) = load::ram();
        const GB: f32 = 1024.0 * 1024.0 * 1024.0;
        Stats {
            cpu: cpu.round().clamp(0.0, 100.0) as u8,
            core: core.round().clamp(0.0, 100.0) as u8,
            ram: ((used as f64 / total.max(1) as f64) * 100.0).round().clamp(0.0, 100.0) as u8,
            ram_used_gb: used as f32 / GB,
            ram_total_gb: total as f32 / GB,
            gpu: self.gpu(),
            down: (down as f64 / secs) as u64,
            up: (up as f64 / secs) as u64,
        }
    }

    #[cfg(windows)]
    fn gpu(&self) -> Option<Gpu> {
        use nvml_wrapper::enum_wrappers::device::TemperatureSensor;
        let device = self.nvml.as_ref()?.device_by_index(0).ok()?;
        let memory = device.memory_info().ok()?;
        Some(Gpu {
            name: device.name().unwrap_or_default().replace("NVIDIA ", "").replace("GeForce ", ""),
            load: device.utilization_rates().ok()?.gpu.min(100) as u8,
            temp: device.temperature(TemperatureSensor::Gpu).unwrap_or(0).min(255) as u8,
            vram: ((memory.used as f64 / memory.total.max(1) as f64) * 100.0).round() as u8,
        })
    }

    #[cfg(not(windows))]
    fn gpu(&self) -> Option<Gpu> {
        None
    }
}

impl Default for Monitor {
    fn default() -> Self {
        Self::new()
    }
}

/* ---------- перед игрой: кто нагружает компьютер ---------- */
/// Программа и сколько она сейчас берёт (все её процессы вместе).
#[derive(Clone, Debug, Serialize)]
pub struct Proc {
    pub name: String,
    /// Доля всего процессора в процентах, с точностью до десятых: на многих ядрах занятая программа берёт и меньше 1 %.
    pub cpu: f32,
    pub ram_mb: u32,
    pub count: u32,
    /// На ней держится сама игра (магазин, вход, античит) — перед игрой не закрывать.
    pub keep: bool,
}

/// Магазины игр, их службы и античиты: закрыть их перед игрой — значит закрыть и игру.
fn game_needs(name: &str) -> bool {
    const KEEP: [&str; 25] = [
        "steam", "steamwebhelper", "steamservice", "gameoverlayui", "gameoverlayui64", "epicgameslauncher", "epicwebhelper", "battle.net",
        "upc", "ubisoftconnect", "uplaywebcore", "eadesktop", "eabackgroundservice", "ealauncher", "origin", "originwebhelperservice",
        "galaxyclient", "galaxyclient helper", "rockstarservice", "socialclubhelper", "xboxpcapp", "gamingservices", "vgc", "vgtray", "beservice",
    ];
    let name = name.to_lowercase();
    let name = name.trim_end_matches(".exe");
    KEEP.contains(&name) || ["riotclient", "riot client", "leagueclient", "easyanticheat", "faceit"].iter().any(|k| name.starts_with(k))
}

/// Системные процессы: в списке не показываются и не закрываются.
fn protected(name: &str) -> bool {
    let n = name.to_lowercase();
    matches!(
        n.as_str(),
        "system" | "idle" | "system idle process" | "registry" | "memory compression" | "secure system" | "svchost.exe" | "csrss.exe"
            | "wininit.exe" | "winlogon.exe" | "services.exe" | "lsass.exe" | "smss.exe" | "dwm.exe" | "explorer.exe" | "fontdrvhost.exe"
            | "sihost.exe" | "ctfmon.exe" | "taskhostw.exe" | "runtimebroker.exe" | "searchhost.exe" | "startmenuexperiencehost.exe"
            | "shellexperiencehost.exe" | "audiodg.exe" | "conhost.exe" | "msmpeng.exe" | "nissrv.exe" | "securityhealthservice.exe"
            | "spoolsv.exe" | "wudfhost.exe" | "dllhost.exe" | "saar.exe" | "msedgewebview2.exe"
    )
}

/// Самые тяжёлые программы прямо сейчас (замер занимает около полусекунды).
pub fn top_apps(limit: usize) -> Vec<Proc> {
    use sysinfo::{ProcessesToUpdate, System};
    let mut sys = System::new();
    sys.refresh_processes(ProcessesToUpdate::All, true);
    std::thread::sleep(std::time::Duration::from_millis(450));
    sys.refresh_processes(ProcessesToUpdate::All, true);
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1) as f32;
    let me = std::process::id();
    let mut map: std::collections::HashMap<String, (f32, u64, u32)> = std::collections::HashMap::new();
    for (pid, process) in sys.processes() {
        let name = process.name().to_string_lossy().to_string();
        if pid.as_u32() == me || name.is_empty() || protected(&name) {
            continue;
        }
        let entry = map.entry(name).or_insert((0.0, 0, 0));
        entry.0 += process.cpu_usage() / cores;
        entry.1 += process.memory();
        entry.2 += 1;
    }
    let mut list: Vec<Proc> = map
        .into_iter()
        .map(|(name, (cpu, ram, count))| Proc { keep: game_needs(&name), name, cpu: (cpu * 10.0).round().clamp(0.0, 1000.0) / 10.0, ram_mb: (ram / 1024 / 1024) as u32, count })
        .filter(|p| p.cpu >= 1.0 || p.ram_mb >= 120)
        .collect();
    // Сначала те, кто грузит процессор, потом — кто занял больше памяти.
    let weight = |p: &Proc| p.cpu * 60.0 + p.ram_mb as f32;
    list.sort_by(|a, b| weight(b).total_cmp(&weight(a)));
    list.truncate(limit);
    list
}

/// Закрыть программу по имени файла (все её процессы). Системные не трогает. Возвращает, сколько закрыто.
pub fn close_app(name: &str) -> u32 {
    use sysinfo::{ProcessesToUpdate, System};
    if protected(name) {
        return 0;
    }
    let mut sys = System::new();
    sys.refresh_processes(ProcessesToUpdate::All, true);
    let me = std::process::id();
    let mut closed = 0;
    for (pid, process) in sys.processes() {
        if pid.as_u32() != me && process.name().to_string_lossy().eq_ignore_ascii_case(name) && process.kill() {
            closed += 1;
        }
    }
    closed
}

/// Программа, которую закрывали перед игрой: имя файла, название («Google Chrome»), путь (после игры её можно вернуть
/// одной кнопкой) и закрылась ли она — спросила «Сохранить?», значит осталась открытой.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Closed {
    pub name: String,
    pub title: String,
    pub path: String,
    pub closed: bool,
}

/// Закрыть программы по именам файлов по-хорошему (как крестиком) и запомнить, где они лежат.
/// Не запущенные, системные, нужные самой игре и браузер без окон пропускает. dry — только найти.
pub fn close_apps(names: &[String], dry: bool) -> Vec<Closed> {
    use sysinfo::{ProcessesToUpdate, System};
    let mut sys = System::new();
    sys.refresh_processes(ProcessesToUpdate::All, true);
    let me = std::process::id();
    let mut jobs: Vec<(Closed, Vec<u32>)> = Vec::new();
    for name in names {
        if protected(name) || game_needs(name) || jobs.iter().any(|(c, _)| c.name.eq_ignore_ascii_case(name)) {
            continue;
        }
        let found: Vec<_> = sys.processes().iter().filter(|(pid, p)| pid.as_u32() != me && p.name().to_string_lossy().eq_ignore_ascii_case(name)).collect();
        if found.is_empty() {
            continue;
        }
        let pids: Vec<u32> = found.iter().map(|(pid, _)| pid.as_u32()).collect();
        if windowless_browser(name, &pids) {
            continue;
        }
        let path = found.iter().find_map(|(_, p)| p.exe()).map(|exe| exe.to_string_lossy().to_string()).unwrap_or_default();
        let title = if path.is_empty() { name.trim_end_matches(".exe").to_string() } else { app_name(&path) };
        jobs.push((Closed { name: name.clone(), title, path, closed: true }, pids));
    }
    if !dry {
        // Каждую — в своём потоке: одна спрашивает про сохранение, остальные её не ждут.
        std::thread::scope(|scope| {
            for (closed, pids) in jobs.iter_mut() {
                scope.spawn(move || closed.closed = close_politely(&closed.name, pids));
            }
        });
    }
    jobs.into_iter().map(|(closed, _)| closed).collect()
}

/// Процессы с таким именем файла.
pub fn pids_of(name: &str) -> Vec<u32> {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};
    let mut sys = System::new();
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
    sys.processes().iter().filter(|(_, p)| p.name().to_string_lossy().eq_ignore_ascii_case(name)).map(|(pid, _)| pid.as_u32()).collect()
}

/// Идёт ли ещё программа с таким именем файла: игра закрылась или только ушла с переднего плана (Alt+Tab).
pub fn exe_running(name: &str) -> bool {
    !pids_of(name).is_empty()
}

/* ---------- диски и очистка ---------- */
#[derive(Clone, Debug, Default, Serialize)]
pub struct DiskInfo {
    /// «C:» — как диск подписан в Проводнике.
    pub mount: String,
    /// Метка тома, если есть.
    pub name: String,
    pub total: u64,
    pub free: u64,
    pub removable: bool,
}

/// Диски компьютера (флешки и всё меньше гигабайта — в конце списка и без мелочи).
pub fn disks() -> Vec<DiskInfo> {
    let list = sysinfo::Disks::new_with_refreshed_list();
    let mut out: Vec<DiskInfo> = list
        .list()
        .iter()
        .filter(|d| d.total_space() >= 1 << 30)
        .map(|d| DiskInfo {
            mount: d.mount_point().to_string_lossy().trim_end_matches(['\\', '/']).to_string(),
            name: d.name().to_string_lossy().to_string(),
            total: d.total_space(),
            free: d.available_space(),
            removable: d.is_removable(),
        })
        .collect();
    out.sort_by(|a, b| a.removable.cmp(&b.removable).then(a.mount.cmp(&b.mount)));
    out.dedup_by(|a, b| a.mount == b.mount);
    out.truncate(4);
    out
}

/// Старые временные файлы: старше суток, без ярлыков и переходов в другие папки (их не трогаем вовсе).
fn walk_old(dir: &std::path::Path, cutoff: std::time::SystemTime, budget: &mut u32, found: &mut dyn FnMut(&std::path::Path, u64)) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        if *budget == 0 {
            return;
        }
        *budget -= 1;
        let path = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&path) else { continue };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            walk_old(&path, cutoff, budget, found);
        } else if meta.modified().is_ok_and(|m| m < cutoff) {
            found(&path, meta.len());
        }
    }
}

fn temp_cutoff() -> std::time::SystemTime {
    std::time::SystemTime::now() - std::time::Duration::from_secs(24 * 3600)
}

/// Сколько места занимают старые временные файлы: (байт, файлов).
pub fn temp_scan() -> (u64, u32) {
    let (mut bytes, mut files, mut budget) = (0u64, 0u32, 300_000u32);
    walk_old(&std::env::temp_dir(), temp_cutoff(), &mut budget, &mut |_, len| {
        bytes += len;
        files += 1;
    });
    (bytes, files)
}

/// Удалить старые временные файлы. Занятые программами пропускаются — Windows их не отдаст, и это нормально.
/// dry — только посчитать (проверочный запуск). Ответ: (освобождено байт, удалено, пропущено).
pub fn temp_clean(dry: bool) -> (u64, u32, u32) {
    let (mut freed, mut removed, mut skipped, mut budget) = (0u64, 0u32, 0u32, 300_000u32);
    walk_old(&std::env::temp_dir(), temp_cutoff(), &mut budget, &mut |path, len| {
        if dry || std::fs::remove_file(path).is_ok() {
            freed += len;
            removed += 1;
        } else {
            skipped += 1;
        }
    });
    (freed, removed, skipped)
}

/* ---------- экран: снимки, QR ---------- */
/// Картинка с экрана: пиксели RGBA, строки сверху вниз.
#[derive(Clone)]
pub struct Shot {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

impl Shot {
    /// Вырезать прямоугольник (обрезается по границам картинки).
    pub fn crop(&self, x: i32, y: i32, w: i32, h: i32) -> Option<Shot> {
        let x0 = x.clamp(0, self.w as i32) as u32;
        let y0 = y.clamp(0, self.h as i32) as u32;
        let x1 = (x + w).clamp(0, self.w as i32) as u32;
        let y1 = (y + h).clamp(0, self.h as i32) as u32;
        if x1 <= x0 || y1 <= y0 {
            return None;
        }
        let (cw, ch) = (x1 - x0, y1 - y0);
        let mut rgba = Vec::with_capacity((cw * ch * 4) as usize);
        for row in y0..y1 {
            let from = ((row * self.w + x0) * 4) as usize;
            rgba.extend_from_slice(&self.rgba[from..from + (cw * 4) as usize]);
        }
        Some(Shot { w: cw, h: ch, rgba })
    }

    /// Закрасить прямоугольник средним цветом остальной картинки: сам островок поверх текста распознавать не надо.
    pub fn blank(&mut self, x: i32, y: i32, w: i32, h: i32) {
        let (sw, sh) = (self.w as i32, self.h as i32);
        let (x0, y0, x1, y1) = (x.clamp(0, sw), y.clamp(0, sh), (x + w).clamp(0, sw), (y + h).clamp(0, sh));
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let at = |px: i32, py: i32| ((py * sw + px) * 4) as usize;
        let (mut sum, mut n) = ([0u64; 3], 0u64);
        for py in (0..sh).step_by(5) {
            for px in (0..sw).step_by(5).filter(|px| !((x0..x1).contains(px) && (y0..y1).contains(&py))) {
                (0..3).for_each(|i| sum[i] += self.rgba[at(px, py) + i] as u64);
                n += 1;
            }
        }
        let mean = sum.map(|s| (s / n.max(1)) as u8);
        for py in y0..y1 {
            for p in self.rgba[at(x0, py)..at(x1, py)].chunks_exact_mut(4) {
                p[..3].copy_from_slice(&mean);
            }
        }
    }

    /// Картинка одного цвета (чёрная, белая, пустой фон) — этот цвет. Отличаться может одна точка из пятисот:
    /// след рамки, курсор.
    pub fn flat(&self) -> Option<[u8; 3]> {
        let total = self.rgba.len() / 4;
        let middle = (self.h as usize / 2 * self.w as usize + self.w as usize / 2) * 4;
        let c = [*self.rgba.get(middle)?, self.rgba[middle + 1], self.rgba[middle + 2]];
        let other = self.rgba.chunks_exact(4).filter(|p| (0..3).any(|i| p[i].abs_diff(c[i]) > 6)).count();
        (other * 500 <= total).then_some(c)
    }

    /// Увеличить вдвое (ближайший сосед) — мелкий текст так распознаётся увереннее.
    pub fn doubled(&self) -> Shot {
        let (w, h) = (self.w as usize, self.h as usize);
        let mut rgba = vec![0u8; w * h * 16];
        for y in 0..h * 2 {
            for x in 0..w * 2 {
                let from = ((y / 2) * w + x / 2) * 4;
                let to = (y * w * 2 + x) * 4;
                rgba[to..to + 4].copy_from_slice(&self.rgba[from..from + 4]);
            }
        }
        Shot { w: self.w * 2, h: self.h * 2, rgba }
    }

    /// Картинка из DIB — так Windows хранит картинки в буфере обмена: 24 или 32 бита на точку,
    /// строки снизу вверх (или сверху вниз при отрицательной высоте), цвета по маскам при BI_BITFIELDS.
    pub fn from_dib(b: &[u8]) -> Option<Shot> {
        let u32at = |o: usize| b.get(o..o + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]));
        let header = u32at(0)? as usize;
        let width = u32at(4)? as i32;
        let height = u32at(8)? as i32;
        let bits = b.get(14..16).map(|s| u16::from_le_bytes([s[0], s[1]]))?;
        let compression = u32at(16)?;
        let colors = u32at(32)? as usize;
        if header < 40 || width <= 0 || height == 0 || width > 16384 || height.unsigned_abs() > 16384 {
            return None;
        }
        // 0 — BI_RGB, 3 — BI_BITFIELDS; сжатые и палитровые картинки в буфере почти не встречаются.
        if !matches!(compression, 0 | 3) || !matches!(bits, 24 | 32) {
            return None;
        }
        let (w, h) = (width as usize, height.unsigned_abs() as usize);
        // Маски цветов: в коротком заголовке идут сразу после него, в длинном (V4/V5) — внутри, на тех же местах.
        let masks = if compression == 3 { [u32at(40)?, u32at(44)?, u32at(48)?, if header >= 56 { u32at(52)? } else { 0 }] } else { [0x00FF_0000, 0x0000_FF00, 0x0000_00FF, 0xFF00_0000] };
        let extra = if compression == 3 && header == 40 { 12 } else { 0 };
        let offset = header + extra + colors.min(256) * 4;
        let stride = (w * bits as usize / 8 + 3) & !3;
        if b.len() < offset + stride * h {
            return None;
        }
        let channel = |v: u32, m: u32| -> u8 {
            if m == 0 {
                return 0;
            }
            let shift = m.trailing_zeros();
            let max = m >> shift;
            let x = (v & m) >> shift;
            if max == 255 { x as u8 } else { ((x as u64 * 255 + max as u64 / 2) / max as u64) as u8 }
        };
        let mut rgba = vec![0u8; w * h * 4];
        for y in 0..h {
            let row = if height > 0 { h - 1 - y } else { y };
            let line = &b[offset + row * stride..];
            for x in 0..w {
                let to = (y * w + x) * 4;
                if bits == 24 {
                    let p = &line[x * 3..x * 3 + 3];
                    rgba[to..to + 4].copy_from_slice(&[p[2], p[1], p[0], 255]);
                } else {
                    let v = u32::from_le_bytes([line[x * 4], line[x * 4 + 1], line[x * 4 + 2], line[x * 4 + 3]]);
                    rgba[to..to + 4].copy_from_slice(&[channel(v, masks[0]), channel(v, masks[1]), channel(v, masks[2]), channel(v, masks[3])]);
                }
            }
        }
        // У большинства программ четвёртый байт пустой — тогда картинка непрозрачная.
        if bits == 32 && rgba.chunks_exact(4).all(|p| p[3] == 0) {
            rgba.chunks_exact_mut(4).for_each(|p| p[3] = 255);
        }
        Some(Shot { w: w as u32, h: h as u32, rgba })
    }

    /// Уменьшить, чтобы влезло в рамку (среднее по площади — без «лесенки»). Меньше рамки — как есть.
    pub fn fit(&self, max_w: u32, max_h: u32) -> Shot {
        let k = (max_w as f64 / self.w as f64).min(max_h as f64 / self.h as f64);
        if k >= 1.0 {
            return self.clone();
        }
        let tw = ((self.w as f64 * k).round() as u32).max(1);
        let th = ((self.h as f64 * k).round() as u32).max(1);
        let mut rgba = vec![0u8; (tw * th * 4) as usize];
        for ty in 0..th {
            let y0 = (ty as u64 * self.h as u64 / th as u64) as u32;
            let y1 = (((ty + 1) as u64 * self.h as u64 / th as u64) as u32).max(y0 + 1);
            for tx in 0..tw {
                let x0 = (tx as u64 * self.w as u64 / tw as u64) as u32;
                let x1 = (((tx + 1) as u64 * self.w as u64 / tw as u64) as u32).max(x0 + 1);
                let mut sum = [0u64; 4];
                for y in y0..y1 {
                    let from = ((y * self.w + x0) * 4) as usize;
                    for p in self.rgba[from..from + ((x1 - x0) * 4) as usize].chunks_exact(4) {
                        for c in 0..4 {
                            sum[c] += p[c] as u64;
                        }
                    }
                }
                let n = ((y1 - y0) * (x1 - x0)) as u64;
                let to = ((ty * tw + tx) * 4) as usize;
                for c in 0..4 {
                    rgba[to + c] = ((sum[c] + n / 2) / n) as u8;
                }
            }
        }
        Shot { w: tw, h: th, rgba }
    }

    /// Отпечаток картинки: одинаковые картинки в истории буфера не повторяются.
    pub fn hash(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325 ^ ((self.w as u64) << 32 | self.h as u64);
        for (i, b) in self.rgba.iter().enumerate() {
            if i % 7 == 0 {
                h = (h ^ *b as u64).wrapping_mul(0x0100_0000_01b3);
            }
        }
        h
    }

    pub fn png(&self) -> Option<Vec<u8>> {
        let mut out = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut out, self.w, self.h);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            encoder.set_compression(png::Compression::Fast);
            let mut writer = encoder.write_header().ok()?;
            writer.write_image_data(&self.rgba).ok()?;
        }
        Some(out)
    }

    /// Картинка из PNG (её прислало окно пометок). Больше 64 Мпикс — не берём: это уже не снимок экрана.
    pub fn from_png(b: &[u8]) -> Option<Shot> {
        let mut decoder = png::Decoder::new(b);
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        let mut reader = decoder.read_info().ok()?;
        let (w, h) = (reader.info().width, reader.info().height);
        if w == 0 || h == 0 || w as u64 * h as u64 > 64_000_000 {
            return None;
        }
        let mut raw = vec![0; reader.output_buffer_size()];
        let info = reader.next_frame(&mut raw).ok()?;
        raw.truncate(info.buffer_size());
        let rgba = match info.color_type {
            png::ColorType::Rgba => raw,
            png::ColorType::Rgb => raw.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
            png::ColorType::GrayscaleAlpha => raw.chunks_exact(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect(),
            png::ColorType::Grayscale => raw.iter().flat_map(|g| [*g, *g, *g, 255]).collect(),
            png::ColorType::Indexed => return None,      // EXPAND уже развернул палитру в цвета
        };
        (rgba.len() == w as usize * h as usize * 4).then_some(Shot { w, h, rgba })
    }

    /// Прочитать QR-код с картинки.
    pub fn qr(&self) -> Option<String> {
        let w = self.w as usize;
        let rgba = &self.rgba;
        let mut image = rqrr::PreparedImage::prepare_from_greyscale(w, self.h as usize, |x, y| {
            let i = (y * w + x) * 4;
            ((rgba[i] as u32 * 299 + rgba[i + 1] as u32 * 587 + rgba[i + 2] as u32 * 114) / 1000) as u8
        });
        image.detect_grids().into_iter().find_map(|grid| grid.decode().ok().map(|(_, text)| text))
    }
}

/* ---------- устройства: выход звука, мышь и клавиатура Logitech ---------- */
/// Устройство вывода звука (колонки, наушники, монитор по HDMI).
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct AudioOut {
    pub id: String,
    pub name: String,
    /// Сейчас звук идёт сюда.
    pub default: bool,
}

/// Программа в «Громкости программ»: её звук отдельно от общего.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct AppSound {
    /// Полный путь к программе; пустой — системные звуки Windows.
    pub key: String,
    pub name: String,
    /// 0–100, как её ползунок в микшере Windows.
    pub volume: u8,
    pub muted: bool,
    /// Сейчас звучит (или держит звук открытым).
    pub playing: bool,
    /// Насколько громко прямо сейчас, 0–1.
    pub level: f32,
}

/// Один звуковой сеанс: у браузера или игры их бывает несколько.
#[derive(Clone, Debug, Default)]
pub(crate) struct SoundPiece {
    pub path: String,
    pub volume: f32,
    pub muted: bool,
    pub playing: bool,
    pub level: f32,
}

/// Сеансы одной программы — одна строка. Громкость — у того сеанса, что звучит (если звучат несколько — у самого громкого
/// ползунка), «без звука» — только когда выключены все. Сначала звучащие, системные звуки Windows — последними.
pub(crate) fn sound_groups(pieces: Vec<SoundPiece>) -> Vec<AppSound> {
    struct Group {
        app: AppSound,
        slider: f32,
    }
    let mut groups: Vec<Group> = Vec::new();
    for p in pieces {
        let i = groups.iter().position(|g| g.app.key.eq_ignore_ascii_case(&p.path)).unwrap_or_else(|| {
            groups.push(Group { app: AppSound { key: p.path.clone(), muted: true, ..Default::default() }, slider: -1.0 });
            groups.len() - 1
        });
        let g = &mut groups[i];
        if p.playing && !g.app.playing {
            g.app.playing = true;
            g.slider = p.volume;
        } else if p.playing == g.app.playing {
            g.slider = g.slider.max(p.volume);
        }
        g.app.muted &= p.muted;
        g.app.level = g.app.level.max(p.level);
    }
    let mut list: Vec<AppSound> = groups
        .into_iter()
        .map(|g| AppSound { volume: (g.slider.clamp(0.0, 1.0) * 100.0).round() as u8, ..g.app })
        .collect();
    list.sort_by_key(|a| (a.key.is_empty(), !a.playing));
    list
}

/// Имя файла программы маленькими буквами: «spotify.exe».
fn exe_of(a: &AppSound) -> String {
    a.key.rsplit(['\\', '/']).next().unwrap_or("").to_lowercase()
}

/// Windows не сказала, чья это музыка (на Windows Server 2022, а значит, и на Windows 10 так бывает): программа, которая
/// сейчас звучит и умеет играть музыку. Сначала плееры, потом браузеры; звучат две — та, что громче. Все на паузе —
/// единственная из открытых.
fn likely_player(list: &[AppSound]) -> Option<&AppSound> {
    const PLAYERS: [&str; 20] = [
        "spotify.exe", "applemusic.exe", "itunes.exe", "microsoft.media.player.exe", "music.ui.exe", "wmplayer.exe", "vlc.exe",
        "foobar2000.exe", "musicbee.exe", "winamp.exe", "mpc-hc.exe", "mpc-hc64.exe", "mpc-be64.exe", "mpv.exe", "potplayermini64.exe",
        "tidal.exe", "deezer.exe", "qobuz.exe", "amazon music.exe", "youtube music.exe",
    ];
    const BROWSERS: [&str; 6] = ["chrome.exe", "msedge.exe", "firefox.exe", "opera.exe", "brave.exe", "vivaldi.exe"];
    let of = |kind: &'static [&'static str], playing: bool| list.iter().filter(move |a| a.playing == playing && kind.contains(&exe_of(a).as_str()));
    let loudest = |kind| of(kind, true).max_by(|a, b| a.level.total_cmp(&b.level));
    let mut paused = of(&PLAYERS, false).chain(of(&BROWSERS, false));
    loudest(&PLAYERS).or_else(|| loudest(&BROWSERS)).or_else(|| paused.next().filter(|_| paused.next().is_none()))
}

/// Чей звук у плеера: Windows называет плеер по-своему («Chrome», «SpotifyAB.SpotifyMusic_…!Spotify», «Spotify.exe»),
/// а громкость — у программы по её пути. Не называет никак — пустая строка.
pub fn sound_of<'a>(player: &str, list: &'a [AppSound]) -> Option<&'a AppSound> {
    let id = player.trim().to_lowercase();
    if id.is_empty() {
        return likely_player(list);
    }
    let known: &[(&str, &str)] = &[
        ("chrome", "chrome.exe"),
        ("msedge", "msedge.exe"),
        ("microsoftedge", "msedge.exe"),
        ("308046b0af4a39cb", "firefox.exe"), // так Windows называет обычный Firefox
        ("firefox", "firefox.exe"),
        ("brave", "brave.exe"),
        ("vivaldi", "vivaldi.exe"),
        ("opera", "opera.exe"),
        ("microsoft.zunemusic", "microsoft.media.player.exe"),
    ];
    let base = id.rsplit(['\\', '/']).next().unwrap_or(&id).to_string();
    let by_exe = |exe: &str| list.iter().find(|a| exe_of(a) == exe);
    // Программа из магазина: имя пакета — папка в WindowsApps.
    let package = id.split('!').next().unwrap_or(&id);
    let package = package.rsplit_once('_').map_or(package, |(name, _)| name);
    by_exe(&base)
        .or_else(|| by_exe(&format!("{base}.exe")))
        .or_else(|| known.iter().find(|(start, _)| id.starts_with(start)).and_then(|(_, exe)| by_exe(exe)))
        .or_else(|| list.iter().find(|a| package.contains('.') && a.key.to_lowercase().contains(&format!("\\windowsapps\\{package}_"))))
        .or_else(|| {
            list.iter().find(|a| {
                let stem = exe_of(a);
                let stem = stem.trim_end_matches(".exe");
                stem.len() >= 4 && id.contains(stem)
            })
        })
}

/// Устройство Logitech с батареей: мышь, клавиатура, гарнитура.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Peripheral {
    pub name: String,
    /// mouse · keyboard · headset · other
    pub kind: String,
    /// Точный процент, если устройство его отдаёт.
    pub percent: Option<u8>,
    pub charging: bool,
    pub full: bool,
    /// Грубый уровень (critical · low · good · full), когда процента нет.
    pub level: String,
}

/// Итог поиска устройств Logitech.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct PeripheralScan {
    /// Сколько приёмников (или устройств на проводе) с HID++ нашлось.
    pub receivers: u32,
    pub devices: Vec<Peripheral>,
    /// Пояснение, если устройств нет: его видно в «Управлении».
    pub note: String,
}

/// Связь: Wi-Fi, Bluetooth и сеть, через которую сейчас интернет.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Radios {
    /// Разрешено ли программам переключать радио (настройка конфиденциальности Windows).
    pub access: bool,
    /// None — такого модуля нет; Some(включён ли).
    pub wifi: Option<bool>,
    pub bluetooth: Option<bool>,
    /// Имя сети, через которую идёт интернет (у Wi-Fi обычно это и есть название сети).
    pub network: Option<String>,
    /// Интернет сейчас через Wi-Fi.
    pub wlan: bool,
    /// Сила сигнала Wi-Fi: 0–5 делений.
    pub bars: Option<u8>,
    pub online: bool,
    /// Что подключено по Bluetooth сейчас (имена).
    pub devices: Vec<String>,
}

/// Что получилось после записи экрана.
#[derive(Clone, Debug, Default, Serialize)]
pub struct RecInfo {
    pub path: String,
    pub secs: f64,
    pub frames: u32,
    pub width: u32,
    pub height: u32,
    /// Звук системы попал в запись.
    pub audio: bool,
    /// Почему без звука, если просили со звуком.
    pub note: String,
}

/// Язык Saar и надписи, которые пишет сама программа.
pub mod lang;

/// Обновление из Releases на GitHub (чистая логика проверяется и на Linux).
pub mod update;

/// Файлы в строке: имена файлов этого ПК и поиск по ним (чистая логика, тесты и на Linux).
pub mod files;

/// Рабочие места: какое окно где стояло и куда его вернуть (чистая логика, тесты и на Linux).
pub mod place;

/// Счётчик кадров: разбор CSV Intel PresentMon (чистая логика, тесты и на Linux).
pub mod fps;

/// «День в цифрах»: время за ПК, в играх и с музыкой по дням (чистая логика, тесты и на Linux).
pub mod day;

/// Что плата знает о памяти (SMBIOS) — для «Проверки ПК» (чистая логика, тесты и на Linux).
pub mod bios;

/// «Разбор игры»: замеры за всю игру и во что она упиралась (чистая логика, тесты и на Linux).
pub mod session;

/// Дописал ли Claude, пока его окно закрыто.
pub mod reply;

/// Кто занял весь экран: игра, фильм или только система (чистая логика, тесты и на Linux).
pub mod who;
pub use who::{Full, Who};

/// Режимы: работает человек, играет или отдыхает (чистая логика, тесты и на Linux).
pub mod doing;

/// Раздачи: что сейчас отдают бесплатно Epic и Steam (разбор ответов — чистая логика, тесты и на Linux).
pub mod free;

/// Counter-Strike 2: счёт и начало раундов из самой игры (приём и подсчёт без Windows API, тесты и на Linux).
pub mod cs;

/// Телефон и ПК: страница Saar для телефона в домашнем Wi-Fi (сервер без Windows API, тесты и на Linux).
pub mod phone;

// Живой перевод: когда сменился текст на куске экрана, где в нём одна фраза и что напутал распознаватель.
pub mod live;

/// Снимок для распознавания: размер и буквы отдельно от пёстрого фона.
pub mod look;

/// Модели на самом ПК — переводчик и слух: скачать, проверить, отдать движку.
pub mod model;

/// Диктовка: где кончилась фраза и разговор со слухом (чистая логика, тесты и на Linux).
pub mod voice;

/// Перевод на слух: где в речи без пауз кончаются предложения (чистая логика, тесты и на Linux).
pub mod captions;
pub mod gist;

/// Частые слова из словаря модели: похоже ли прочитанное на речь, и починка промахов распознавания.
pub mod lexicon;

/// Несколько прочтений одного места: лучшая строка на каждом и какими способами смотреть дальше.
pub mod pick;
#[cfg(windows)]
mod eye;
#[cfg(windows)]
pub use eye::{add_english_reading, read_langs, region_grab, window_alive, window_app, window_at, window_box, window_ours, Reader};
#[cfg(windows)]
mod checkup;
#[cfg(windows)]
pub use checkup::{checkup, checkup_set, on_hard_disk, rate_at, rate_back, rate_set, Checkup};
#[cfg(windows)]
mod load;
#[cfg(not(windows))]
mod load {
    pub fn cores() -> Vec<(u64, u64)> { Vec::new() }
    pub fn ram() -> (u64, u64) { (0, 0) }
    pub fn nets() -> Vec<(u32, u64, u64)> { Vec::new() }
}
#[cfg(windows)]
mod calm;
#[cfg(windows)]
pub use calm::{let_go, main_monitor, own_processes, own_usage, own_work, thrift, window_scale, FolderWatch, Speaker};
#[cfg(windows)]
mod wall;
#[cfg(windows)]
pub use wall::{adapters, phone_wall, phone_wall_open};

#[cfg(windows)]
mod mic;
#[cfg(windows)]
pub use mic::Mic;
#[cfg(windows)]
mod keys;
#[cfg(windows)]
pub use keys::{enter_pressed, keys_free, mouse_held, type_text, typing_blocked};

#[cfg(windows)]
mod rec;
#[cfg(windows)]
pub use rec::{hide_from_capture, rec_start, Recorder};

#[cfg(windows)]
mod game;
#[cfg(windows)]
pub use game::{country, handles_links, perf_access, perf_access_grant, pid_alive, ping_ms, run_elevated, user_sid};

#[cfg(windows)]
mod scene;
#[cfg(windows)]
pub use scene::{bring_back, close_politely, quiet_off, quiet_on, quiet_profile, windowless_browser};

#[cfg(windows)]
mod mix;
#[cfg(windows)]
pub use mix::{app_sounds, fade_app_sound, set_app_sound, set_windows_ducking, windows_ducking};

/// Рабочие места: окна, открытые сейчас, и возвращение на место.
#[cfg(windows)]
pub mod seats;
#[cfg(windows)]
mod logi;
#[cfg(windows)]
mod net;
#[cfg(windows)]
pub use net::{radios, set_radio};
#[cfg(windows)]
mod clip;
#[cfg(windows)]
pub use clip::clipboard_ready;
#[cfg(windows)]
mod shelf;
#[cfg(windows)]
pub use shelf::{accept_files, clipboard_files, clipboard_image, drag_files, empty_recycle_bin, file_thumb, recycle_bin, set_clipboard_files, show_in_folder, start_apps, FileDragHandler};
#[cfg(windows)]
pub use logi::peripherals;
#[cfg(windows)]
mod indic;
#[cfg(windows)]
pub use indic::{keyboard, lang_name, region, screens, set_screen, windows_lang};
#[cfg(windows)]
mod toasts;
#[cfg(windows)]
pub use toasts::{toast_access, toast_logo, toast_request, toasts, ToastWatch};
/// Решение «не запоминать» по форматам истории буфера Windows (их ставят менеджеры паролей
/// и инкогнито): есть ExcludeClipboardContentFromMonitorProcessing или «Clipboard Viewer Ignore»,
/// либо CanIncludeInClipboardHistory / CanUploadToCloudClipboard равны 0.
pub fn clip_is_private(exclude: bool, viewer_ignore: bool, history: Option<u32>, cloud: Option<u32>) -> bool {
    exclude || viewer_ignore || history == Some(0) || cloud == Some(0)
}

/// Насколько распознанный текст похож на настоящие слова — по этому выбирается язык распознавания.
/// Слово из одной письменности, с гласной (или короткое), без скачков регистра внутри («Word», «WORD») —
/// плюс столько, сколько в нём букв. Смесь латиницы с кириллицей («Нello») или «nPMBeT» — минус вдвое.
pub fn ocr_score(text: &str) -> i64 {
    const VOWELS: &str = "aeiouyаеёиоуыэюяіїєAEIOUYАЕЁИОУЫЭЮЯІЇЄ";
    let mut score = 0i64;
    for word in text.split_whitespace() {
        let letters: Vec<char> = word.chars().filter(|c| c.is_alphabetic()).collect();
        let n = letters.len();
        if n < 2 {
            continue;
        }
        let latin = letters.iter().filter(|c| c.is_ascii_alphabetic()).count();
        let cyrillic = letters.iter().filter(|c| ('\u{0400}'..='\u{04FF}').contains(*c)).count();
        let mixed = latin > 0 && cyrillic > 0;
        let other = latin == 0 && cyrillic == 0;      // иероглифы, арабское письмо и т. п. — гласные не ищем
        let vowel = letters.iter().any(|c| VOWELS.contains(*c));
        let upper = letters.iter().skip(1).filter(|c| c.is_uppercase()).count();
        let lower = letters.iter().skip(1).filter(|c| c.is_lowercase()).count();
        let good = !mixed && !(upper > 0 && lower > 0) && (vowel || other || n <= 3);
        score += if good { n as i64 } else { -2 * n as i64 };
    }
    score
}

/// Что из папки «Приложения» показывать в быстрой строке: программы, а не «Удалить…», справки и ссылки на сайты.
pub fn useful_app(name: &str, id: &str) -> bool {
    let (n, i) = (name.trim().to_lowercase(), id.trim().to_lowercase());
    if n.is_empty() || i.is_empty() || i.starts_with("http") {
        return false;
    }
    const SKIP_NAME: [&str; 8] = ["uninstall", "удалить", "удаление", "видалити", "readme", "release notes", "license", "лицензи"];
    const SKIP_EXT: [&str; 9] = [".url", ".txt", ".htm", ".html", ".chm", ".pdf", ".rtf", ".ini", ".log"];
    !SKIP_NAME.iter().any(|w| n.contains(w)) && !SKIP_EXT.iter().any(|e| i.ends_with(e))
}

#[cfg(windows)]
mod win;
#[cfg(windows)]
pub use win::*;

#[cfg(not(windows))]
mod stub {
    use super::*;
    pub fn init_thread() {}
    pub fn media() -> Option<Media> { None }
    #[derive(Default)]
    pub struct Player;
    impl Player {
        pub fn now(&mut self) -> Option<Media> { None }
        pub fn with(&mut self, _title: &str) -> Option<Media> { None }
    }
    pub fn media_art() -> Option<Vec<u8>> { None }
    pub fn media_control(_action: &str) {}
    pub fn media_seek(_ms: i64) -> bool { false }
    pub fn audio() -> Option<Audio> { None }
    pub fn power() -> Option<Power> { None }
    pub fn fullscreen(_was: Option<Full>) -> Option<Full> { None }
    pub fn foreground_debug() -> String { String::new() }
    pub fn cursor() -> Option<(i32, i32)> { None }
    pub fn focus_app(_aumid: &str) {}
    pub fn running_apps() -> Vec<App> { Vec::new() }
    pub fn app_icon(_path: &str) -> Option<Vec<u8>> { None }
    pub fn launch_app(_path: &str) {}
    pub fn show_app(_exe: &str) -> bool { false }
    pub fn steam_dir() -> Option<std::path::PathBuf> { None }
    pub fn clipboard_seq() -> u32 { 0 }
    pub fn clipboard_text() -> Option<String> { None }
    pub fn clipboard_private() -> bool { false }
    pub fn clipboard_ready() -> bool { true }
    pub fn fixed_drives() -> Vec<std::path::PathBuf> { Vec::new() }
    pub fn start_apps() -> Vec<(String, String)> { Vec::new() }
    pub fn foreground_window() -> isize { 0 }
    pub fn activate_window(_hwnd: isize) {}
    pub fn raise(_hwnd: isize) {}
    pub fn place_window(_hwnd: isize, _x: i32, _y: i32, _w: i32, _h: i32) {}
    pub fn set_clipboard_text(_text: &str) -> bool { false }
    pub fn mics_in_use() -> Vec<String> { Vec::new() }
    pub struct Mic;
    impl Mic {
        pub fn open() -> Result<Self, voice::Deaf> { Err(voice::Deaf::None) }
        pub fn speakers() -> Result<Self, voice::Deaf> { Err(voice::Deaf::None) }
        pub fn moved(&self) -> bool { false }
        pub fn read(&self, _out: &mut Vec<f32>) -> Result<(), voice::Deaf> { Ok(()) }
    }
    pub fn typing_blocked() -> &'static str { "desktop" }
    pub fn keys_free() -> bool { true }
    pub fn mouse_held() -> bool { false }
    pub fn enter_pressed() -> bool { false }
    pub fn type_text(_hwnd: isize, _text: &str) -> bool { false }
    pub fn mic_muted() -> Option<bool> { None }
    pub fn mic_toggle() -> Option<bool> { None }
    pub fn round_corners(_hwnd: isize, _width: i32, _height: i32, _radius: i32) {}
    pub fn set_volume(_percent: u8) -> bool { false }
    pub fn audio_outputs() -> Vec<AudioOut> { Vec::new() }
    pub fn set_audio_output(_id: &str) -> bool { false }
    pub fn app_sounds() -> Vec<AppSound> { Vec::new() }
    pub fn set_app_sound(_key: &str, _percent: Option<u8>, _muted: Option<bool>) -> u32 { 0 }
    pub fn fade_app_sound(_key: &str, _to: u8, _ms: u64) -> bool { false }
    pub fn windows_ducking() -> u32 { 3 }
    pub fn set_windows_ducking(_how: u32) -> bool { false }
    pub fn peripherals() -> PeripheralScan { PeripheralScan { note: "только Windows".into(), ..Default::default() } }
    pub fn power_action(_action: &str) {}
    pub fn screen_grab() -> Option<Shot> { None }
    pub fn foreground_pid() -> Option<u32> { None }
    pub fn process_path(_pid: u32) -> Option<String> { None }
    pub fn foreground_path() -> Option<String> { None }
    pub fn claude_in_front() -> bool { false }
    pub fn foreground_look() -> (String, String) { Default::default() }
    pub fn app_name(path: &str) -> String { path.rsplit(['\\', '/']).next().unwrap_or(path).trim_end_matches(".exe").to_string() }
    pub fn idle_ms() -> u32 { 0 }
    pub fn local_time() -> [u32; 5] {
        // Только для проверки на Linux: время по UTC.
        let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let (days, rest) = ((secs / 86400) as i64, secs % 86400);
        // Дата из числа дней с 1970-01-01 (алгоритм Хиннанта).
        let z = days + 719468;
        let era = z.div_euclid(146097);
        let doe = z - era * 146097;
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
        let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
        let y = (yoe + era * 400 + if m <= 2 { 1 } else { 0 }) as u32;
        [y, m, d, (rest / 3600) as u32, (rest % 3600 / 60) as u32]
    }
    pub fn power_plan(_high: bool) -> bool { false }
    pub fn power_scheme() -> Option<String> { None }
    pub fn power_set(_guid: &str) -> bool { false }
    pub fn pixel_at(_x: i32, _y: i32) -> Option<[u8; 3]> { None }
    pub fn set_clipboard_image(_shot: &Shot) -> bool { false }
    pub fn ocr(_shot: &Shot) -> Option<String> { None }
    pub fn ocr_best(_shot: &Shot) -> Option<(String, String)> { None }
    pub fn read_langs() -> Vec<String> { Vec::new() }
    pub fn add_english_reading() -> u32 { 1 }
    pub fn region_grab(_x: i32, _y: i32, _w: i32, _h: i32) -> Option<Shot> { None }
    pub fn window_at(_x: i32, _y: i32) -> isize { 0 }
    pub fn window_box(_hwnd: isize) -> Option<[i32; 4]> { None }
    pub fn window_app(_hwnd: isize) -> Option<String> { None }
    pub fn window_scale(_hwnd: isize) -> Option<f64> { None }
    #[derive(Clone, Debug, Default, Serialize)]
    pub struct Checkup;
    pub fn checkup() -> Checkup { Checkup }
    pub fn checkup_set(_what: &str, _on: bool) -> bool { false }
    pub fn rate_set(_device: &str, _hz: u32, _keep: bool) -> bool { false }
    pub fn rate_back(_device: &str) -> bool { false }
    pub fn rate_at(_r: [i32; 4]) -> Option<u32> { None }
    pub fn on_hard_disk(_path: &str) -> Option<bool> { None }
    pub fn main_monitor() -> Option<[i32; 4]> { None }
    pub fn own_processes(root: u32) -> Vec<u32> { vec![root] }
    pub fn thrift(_pids: &[u32], _on: bool) -> u32 { 0 }
    pub fn let_go(_pids: &[u32]) -> u32 { 0 }
    pub fn own_usage() -> (u32, u32) { (0, 0) }
    pub fn own_work() -> std::time::Duration { Default::default() }
    #[derive(Default)]
    pub struct Speaker;
    impl Speaker {
        pub fn mic() -> Self { Speaker }
        pub fn read(&mut self, _check: bool) -> Option<Audio> { None }
    }
    pub struct FolderWatch;
    impl FolderWatch {
        pub fn names(_dir: &std::path::Path) -> Option<Self> { None }
        pub fn wait(&self, _ms: u32) -> bool { false }
    }
    pub fn window_alive(_hwnd: isize) -> bool { false }
    pub fn window_ours(_hwnd: isize) -> bool { false }
    #[derive(Default)]
    pub struct Reader;
    impl Reader {
        pub fn new() -> Self { Reader }
        pub fn read(&mut self, _shot: &Shot) -> pick::Seen { Default::default() }
        pub fn ways(&self) -> &[usize] { &[] }
        pub fn find(&self, _shot: &Shot, _said: &str) -> Option<live::Mark> { None }
    }
    pub fn clipboard_files() -> Vec<String> { Vec::new() }
    pub fn set_clipboard_files(_paths: &[String]) -> bool { false }
    pub fn drag_files(_hwnd: isize, _paths: &[String]) -> Result<u32, String> { Err("только Windows".into()) }
    pub fn show_in_folder(_path: &str) -> bool { false }
    pub fn file_thumb(_path: &str, _size: i32) -> Option<Vec<u8>> { None }
    pub fn clipboard_image() -> Option<Shot> { None }
    pub type FileDragHandler = std::sync::Arc<dyn Fn(&'static str, Vec<String>) + Send + Sync>;
    pub fn accept_files(_hwnd: isize, _on: FileDragHandler) -> Vec<String> { Vec::new() }
    pub struct Recorder;
    impl Recorder {
        pub fn stop(self) -> Result<RecInfo, String> { Err("только Windows".into()) }
    }
    pub fn rec_start(_path: &str, _fps: u32, _audio: bool) -> Result<Recorder, String> { Err("только Windows".into()) }
    pub fn hide_from_capture(_hwnd: isize, _hide: bool) -> bool { false }
    pub fn radios() -> Radios { Radios::default() }
    pub fn recycle_bin() -> Option<(u64, u64)> { None }
    pub fn empty_recycle_bin() -> bool { false }
    pub fn set_radio(_kind: &str, _on: bool) -> Option<bool> { None }
    pub fn perf_access() -> &'static str { "none" }
    pub fn perf_access_grant(_user: &str) -> Result<(), u32> { Err(50) }
    pub fn run_elevated(_exe: &str, _args: &str, _wait_ms: u32) -> Result<u32, u32> { Err(50) }
    pub fn user_sid() -> Option<String> { None }
    pub fn adapters() -> Vec<phone::Adapter> { Vec::new() }
    pub fn phone_wall(_exe: &str) -> &'static str { "none" }
    pub fn phone_wall_open(_exe: &str) -> Result<(), u32> { Err(50) }
    pub fn country() -> String { String::new() }
    pub fn handles_links(_protocol: &str) -> bool { false }
    pub fn ping_ms(_ip: [u8; 4], _timeout_ms: u32) -> Option<u32> { None }
    pub fn pid_alive(_pid: u32) -> Option<bool> { None }
    pub fn close_politely(_name: &str, _pids: &[u32]) -> bool { false }
    pub fn bring_back(_path: &str) -> bool { false }
    pub fn windowless_browser(_name: &str, _pids: &[u32]) -> bool { false }
    pub fn quiet_profile(_want: Option<&str>) -> Result<String, String> { Err("только Windows".into()) }
    pub fn quiet_on() -> Result<bool, String> { Err("только Windows".into()) }
    pub fn quiet_off() -> Result<(), String> { Err("только Windows".into()) }
    pub fn windows_lang() -> u16 { 0 }
    pub fn region() -> Region { Region::default() }
    pub fn keyboard() -> (u16, bool) { (0, false) }
    pub fn lang_name(lang: u16) -> (String, String) { (format!("{lang:04X}"), String::new()) }
    pub fn screens() -> Vec<Screen> { Vec::new() }
    pub fn set_screen(_index: u32, _percent: u32) -> bool { false }
    pub fn toast_access() -> String { "none".into() }
    pub fn toast_request(done: Box<dyn FnOnce(String) + Send>) { done("none".into()) }
    pub fn toasts() -> Result<Vec<Toast>, String> { Err("только Windows".into()) }
    pub fn toast_logo(_id: u32) -> Option<Vec<u8>> { None }
    pub struct ToastWatch;
    impl ToastWatch {
        pub fn new() -> Option<Self> { None }
        pub fn wait(&self, _ms: u32) -> bool { false }
    }
    pub struct Meter;
    impl Meter {
        pub fn open() -> Option<Self> { None }
        pub fn peak(&self) -> Option<f32> { None }
    }
}
#[cfg(not(windows))]
pub use stub::*;

#[cfg(test)]
mod tests {
    use super::Shot;

    #[test]
    fn toast_shelf_knows_removed_from_faded() {
        let toast = |id: u32, aumid: &str, at: i64| super::Toast { id, aumid: aumid.into(), at, ..Default::default() };
        let mut shelf = super::ToastShelf::default();
        // Программа из магазина: исчезло — значит, убрали, даже сразу.
        let store = toast(1, "Claude_abc!Claude", 0);
        assert!(shelf.is_new(&store, 1_000) && !shelf.is_new(&store, 2_000));
        assert_eq!(shelf.removed(&[]), [1]);
        assert!(shelf.removed(&[]).is_empty());
        // Обычная в Windows 10: погасло окошко, и уведомления нет — это не «прочитано».
        let faded = toast(2, "com.squirrel.app", 10_000);
        assert!(shelf.is_new(&faded, 11_000));
        assert!(shelf.removed(&[]).is_empty());
        // А если у неё хоть одно лежит давно, значит, остаются: исчезновение снова что-то говорит.
        let (old, fresh) = (toast(3, "com.squirrel.app", 10_000), toast(4, "com.squirrel.app", 200_000));
        assert!(shelf.is_new(&old, 201_000) && shelf.is_new(&fresh, 201_000));
        assert_eq!(shelf.removed(&[old]), [4]);
        // Чужая программа от этого «остающейся» не становится.
        assert!(shelf.is_new(&toast(5, "com.squirrel.other", 200_000), 202_000));
        assert_eq!(shelf.removed(&[]), [3]);
    }

    #[test]
    fn claude_is_known_by_its_notifications() {
        let from = |aumid: &str, app: &str| super::Toast { aumid: aumid.into(), app: app.into(), title: "Claude".into(), ..Default::default() }.from_claude();
        assert!(from("com.squirrel.AnthropicClaude.claude", "Claude"));
        assert!(from("Claude_pzs8sxrjxfjjc!Claude", "Claude"));
        // друг пишет про Claude, похожее имя
        assert!(!from("Telegram.TelegramDesktop", "Telegram Desktop"));
        assert!(!from("Monet.App", "Claude Monet"));
        assert_eq!(super::notifier_exe("com.squirrel.AnthropicClaude.claude"), "claude.exe");
        assert_eq!(super::notifier_exe("Claude_pzs8sxrjxfjjc!Claude"), "claude.exe");
        assert_eq!(super::notifier_exe("Chrome"), "chrome.exe");
        assert_eq!(super::notifier_exe("Spotify.exe"), "spotify.exe");
    }

    fn dib(w: i32, h: i32, bits: u16, compression: u32, masks: Option<[u32; 3]>, pixels: &[u8]) -> Vec<u8> {
        let mut b = Vec::new();
        for v in [40u32, w as u32, h as u32] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&bits.to_le_bytes());
        b.extend_from_slice(&compression.to_le_bytes());
        b.extend_from_slice(&[0u8; 20]);
        if let Some(m) = masks {
            for v in m {
                b.extend_from_slice(&v.to_le_bytes());
            }
        }
        b.extend_from_slice(pixels);
        b
    }

    #[test]
    fn sounds_of_one_program_are_one_row() {
        let piece = |path: &str, volume: f32, muted: bool, playing: bool, level: f32| super::SoundPiece { path: path.into(), volume, muted, playing, level };
        let list = super::sound_groups(vec![
            piece("", 1.0, false, false, 0.0),
            piece("C:\\Games\\cs2.exe", 0.5, false, false, 0.0),
            // у браузера два сеанса: молчащий на 100 % и звучащий на 30 % — показываем тот, что слышно
            piece("C:\\Chrome\\chrome.exe", 1.0, false, false, 0.0),
            piece("c:\\chrome\\CHROME.exe", 0.3, false, true, 0.42),
            // выключены оба сеанса — программа «без звука»
            piece("C:\\Spotify\\Spotify.exe", 0.8, true, false, 0.0),
            piece("C:\\Spotify\\Spotify.exe", 0.6, true, false, 0.0),
        ]);
        let row = |i: usize| (list[i].key.as_str(), list[i].volume, list[i].muted, list[i].playing);
        assert_eq!(list.len(), 4);
        assert_eq!(row(0), ("C:\\Chrome\\chrome.exe", 30, false, true));
        assert_eq!(list[0].level, 0.42);
        assert_eq!(row(1), ("C:\\Games\\cs2.exe", 50, false, false));
        assert_eq!(row(2), ("C:\\Spotify\\Spotify.exe", 80, true, false));
        assert_eq!(row(3), ("", 100, false, false));
    }

    #[test]
    fn player_finds_its_program() {
        let app = |key: &str| super::AppSound { key: key.into(), ..Default::default() };
        let list = [
            app(""),
            app("C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe"),
            app("C:\\Program Files\\Mozilla Firefox\\firefox.exe"),
            app("C:\\Program Files\\WindowsApps\\SpotifyAB.SpotifyMusic_1.271.443.0_x64__zpdnekdrzrea0\\Spotify.exe"),
            app("C:\\Users\\me\\AppData\\Local\\Discord\\app-1.0.9\\Discord.exe"),
            app("C:\\Program Files\\WindowsApps\\AppleInc.AppleMusicWin_1.5.0.0_x64__nzyj5cx40ttqa\\AppleMusic.exe"),
        ];
        let exe = |player: &str| super::sound_of(player, &list).map(|a| a.key.rsplit('\\').next().unwrap_or("").to_string());
        for (player, want) in [
            ("Chrome", "chrome.exe"),
            ("Chrome.UserData.Profile1", "chrome.exe"),
            ("308046B0AF4A39CB", "firefox.exe"),
            ("Spotify.exe", "Spotify.exe"),
            ("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify", "Spotify.exe"),
            ("AppleInc.AppleMusicWin_nzyj5cx40ttqa!App", "AppleMusic.exe"),
            ("com.squirrel.Discord.Discord", "Discord.exe"),
        ] {
            assert_eq!(exe(player).as_deref(), Some(want), "{player}");
        }
        for none in ["", "MSEdge", "vlc.exe", "Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic"] {
            assert_eq!(exe(none), None, "{none}");
        }
    }

    #[test]
    fn load_between_two_looks() {
        // Два ядра за секунду (в шагах по 100 нс): первое простояло четверть, второе — всё время.
        let was = [(1_000, 5_000), (7_000, 9_000)];
        let now = [(1_000 + 2_500_000, 5_000 + 10_000_000), (7_000 + 10_000_000, 9_000 + 10_000_000)];
        assert_eq!(super::busy(&was, &now), (37.5, 75.0));
        // Ни одного тика между замерами, первый замер, новое ядро — не деление на ноль и не выдумка.
        assert_eq!(super::busy(&now, &now), (0.0, 0.0));
        assert_eq!(super::busy(&[], &now), (0.0, 0.0));
        assert_eq!(super::busy(&was[..1], &now), (75.0, 75.0));
        // Карта подключилась заново и считает с нуля, другая только что появилась — их прежний трафик в скорость не попадает.
        assert_eq!(super::moved(&[(3, 1_000, 200), (9, 50_000, 60_000)], &[(3, 1_700, 250), (9, 10, 20), (12, 900_000, 900_000)]), (700, 50));
    }

    #[test]
    fn unnamed_player_is_the_one_that_sounds() {
        let app = |key: &str, playing: bool, level: f32| super::AppSound { key: key.into(), playing, level, ..Default::default() };
        let who = |list: &[super::AppSound]| super::sound_of("", list).map(|a| a.key.rsplit('\\').next().unwrap_or("").to_string());
        let (game, chrome, edge) = (app("C:\\Games\\cs2.exe", true, 0.9), app("C:\\Google\\chrome.exe", true, 0.2), app("C:\\Edge\\msedge.exe", true, 0.4));
        assert_eq!(who(&[game.clone(), app("", true, 0.5)]), None, "игра и звуки Windows — не музыка");
        assert_eq!(who(&[game.clone(), chrome.clone()]).as_deref(), Some("chrome.exe"));
        assert_eq!(who(&[chrome.clone(), edge.clone()]).as_deref(), Some("msedge.exe"), "звучат два браузера — тот, что громче");
        assert_eq!(who(&[edge.clone(), app("C:\\Spotify\\Spotify.exe", true, 0.1)]).as_deref(), Some("Spotify.exe"), "плеер важнее браузера");
        let paused = app("C:\\Spotify\\Spotify.exe", false, 0.0);
        assert_eq!(who(&[edge, paused.clone()]).as_deref(), Some("msedge.exe"), "плеер молчит, звучит браузер");
        assert_eq!(who(&[game.clone(), paused.clone()]).as_deref(), Some("Spotify.exe"), "на паузе, но другого плеера нет");
        assert_eq!(who(&[game, paused, app("C:\\Google\\chrome.exe", false, 0.0)]), None, "на паузе оба — чья музыка, не угадать");
    }

    #[test]
    fn png_there_and_back() {
        let shot = super::Shot { w: 3, h: 2, rgba: (0..24).map(|i| if i % 4 == 3 { 255 } else { i * 9 }).collect() };
        let back = super::Shot::from_png(&shot.png().unwrap()).unwrap();
        assert!(back.w == 3 && back.h == 2 && back.rgba == shot.rgba);
        assert!(super::Shot::from_png(b"not a png").is_none() && super::Shot::from_png(&[]).is_none());
    }

    #[test]
    fn ocr_language_choice() {
        use super::ocr_score as score;
        // Английский текст: английское распознавание честнее, чем «кириллица вместо латиницы».
        assert!(score("Hello world, this is a test") > score("Нello wоrld, this is а test"));
        // Русский текст: русское распознавание лучше, чем латинская каша вместо кириллицы.
        assert!(score("Привет, как дела у тебя") > score("npnBeT, Kak geAa y Te6R"));
        assert!(score("Открой Steam и YouTube") > score("OTKpoN Steam n YouTube"));
        // Обычные слова и аббревиатуры не штрафуются, пустое — ноль.
        assert!(score("WORD Word word GPU") > 0);
        assert_eq!(score(""), 0);
        assert_eq!(score("1 2 3 — !"), 0);
        // Иероглифы без гласных не считаются мусором.
        assert!(score("你好 世界") > 0);
    }

    #[test]
    fn start_menu_filter() {
        use super::useful_app as ok;
        assert!(ok("Steam", "{7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8E}\\Steam\\steam.exe"));
        assert!(ok("Калькулятор", "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"));
        assert!(!ok("Uninstall Steam", "{7C5A40EF}\\Steam\\uninstall.exe"));
        assert!(!ok("Удалить Saar", "C:\\x\\uninstall.exe"));
        assert!(!ok("Saar website", "https://github.com/LGF5411/saar"));
        assert!(!ok("Read me", "C:\\x\\readme.txt"));
        assert!(!ok("", "x"));
    }

    #[test]
    fn clipboard_private_flags() {
        use super::clip_is_private as private;
        assert!(!private(false, false, None, None), "обычное копирование");
        assert!(private(true, false, None, None), "менеджер паролей: Exclude…");
        assert!(private(false, true, None, None), "Clipboard Viewer Ignore");
        assert!(private(false, false, Some(0), Some(0)), "инкогнито Chrome/Edge");
        assert!(private(false, false, None, Some(0)), "запрет облака — тоже не храним");
        assert!(!private(false, false, Some(1), Some(1)), "явно разрешено");
    }

    #[test]
    fn dib_24_bottom_up_with_padding() {
        // 2×2, строки снизу вверх, каждая строка 6 байт + 2 байта выравнивания.
        let px = [0, 0, 255, 0, 255, 0, 0, 0, /* низ: красный, зелёный */ 255, 0, 0, 255, 255, 255, 0, 0 /* верх: синий, белый */];
        let s = Shot::from_dib(&dib(2, 2, 24, 0, None, &px)).unwrap();
        assert_eq!((s.w, s.h), (2, 2));
        assert_eq!(&s.rgba[0..8], &[0, 0, 255, 255, 255, 255, 255, 255]);
        assert_eq!(&s.rgba[8..16], &[255, 0, 0, 255, 0, 255, 0, 255]);
    }

    #[test]
    fn dib_32_bitfields_top_down_empty_alpha() {
        let px = [10, 20, 30, 0, 40, 50, 60, 0];
        let s = Shot::from_dib(&dib(2, -1, 32, 3, Some([0x00FF_0000, 0x0000_FF00, 0x0000_00FF]), &px)).unwrap();
        assert_eq!(s.rgba, vec![30, 20, 10, 255, 60, 50, 40, 255]);
    }

    #[test]
    fn dib_rejects_short_or_odd() {
        assert!(Shot::from_dib(&[0u8; 10]).is_none());
        assert!(Shot::from_dib(&dib(4, 4, 24, 0, None, &[0u8; 8])).is_none());
        assert!(Shot::from_dib(&dib(1, 1, 8, 0, None, &[0u8; 4])).is_none());
    }

    #[test]
    fn temp_walk_counts_only_old_files_and_skips_links() {
        let root = std::env::temp_dir().join(format!("saar-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("deep")).unwrap();
        std::fs::write(root.join("old.txt"), b"12345").unwrap();
        std::fs::write(root.join("deep/old2.bin"), b"123").unwrap();
        std::fs::write(root.join("new.txt"), b"1").unwrap();
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(3 * 24 * 3600);
        for f in ["old.txt", "deep/old2.bin"] {
            std::fs::File::options().write(true).open(root.join(f)).unwrap().set_modified(old).unwrap();
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink("/etc", root.join("link")).unwrap();
        let (mut bytes, mut files, mut budget) = (0u64, 0u32, 1000u32);
        super::walk_old(&root, super::temp_cutoff(), &mut budget, &mut |_, len| { bytes += len; files += 1; });
        assert_eq!((bytes, files), (8, 2));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn flat_pictures() {
        let plain = |w: u32, h: u32, c: [u8; 3]| Shot { w, h, rgba: [c[0], c[1], c[2], 255].repeat((w * h) as usize) };
        assert_eq!(plain(100, 50, [0, 0, 0]).flat(), Some([0, 0, 0]));
        assert_eq!(plain(100, 50, [250, 250, 250]).flat(), Some([250, 250, 250]));
        // Пара чужих точек (курсор, след рамки) — всё равно пустая; строка текста — уже нет.
        let mut dots = plain(100, 50, [0, 0, 0]);
        for i in 0..10 {
            dots.rgba[i * 4] = 255;
        }
        assert_eq!(dots.flat(), Some([0, 0, 0]));
        for i in 0..60 {
            dots.rgba[i * 4] = 255;
        }
        assert_eq!(dots.flat(), None);
        assert_eq!(Shot { w: 0, h: 0, rgba: vec![] }.flat(), None);
    }

    #[test]
    fn fit_averages_and_keeps_small() {
        let s = Shot { w: 4, h: 2, rgba: [[0u8, 0, 0, 255], [255, 255, 255, 255]].iter().cycle().take(8).flatten().copied().collect() };
        let t = s.fit(2, 2);
        assert_eq!((t.w, t.h), (2, 1));
        assert!(t.rgba.chunks_exact(4).all(|p| p[0] == 128 && p[3] == 255));
        assert_eq!(s.fit(100, 100).w, 4);
        assert_ne!(s.hash(), t.hash());
    }

    #[test]
    fn download_names() {
        use super::download_target as t;
        assert_eq!(t("photo.jpg.crdownload"), Some(("photo.jpg".into(), false)));
        assert_eq!(t("Unconfirmed 381245.crdownload"), Some(("Unconfirmed 381245".into(), true)));
        assert_eq!(t("Unconfirmed story.pdf.crdownload"), Some(("Unconfirmed story.pdf".into(), false)));
        assert_eq!(t("setup.exe.part"), Some(("setup.exe".into(), false)));
        assert_eq!(t("Видео.MP4.CRDOWNLOAD"), Some(("Видео.MP4".into(), false)));
        assert_eq!(t("x.opdownload"), Some(("x".into(), false)));
        assert_eq!(t(".part"), None);
        assert_eq!(t("photo.jpg"), None);
        assert_eq!(t("report.partial.pdf"), None);
    }
}
