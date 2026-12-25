// Счётчик кадров: как его читал Saar 0.46 (old: консоль спрятана, строка за строкой) и как теперь (new: без консоли, пачками).
#[allow(dead_code)]
mod fps;
use std::io::{BufRead, Read};
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

struct Counted<R>(R, Arc<AtomicU64>, Arc<AtomicU64>);
impl<R: Read> Read for Counted<R> {
    fn read(&mut self, to: &mut [u8]) -> std::io::Result<usize> {
        self.1.fetch_add(1, Relaxed);
        self.2.store(cpu_us(), Relaxed);
        self.0.read(to)
    }
}

extern "system" {
    fn GetCurrentThread() -> isize;
    fn GetThreadTimes(thread: isize, a: *mut u64, b: *mut u64, kernel: *mut u64, user: *mut u64) -> i32;
}
fn cpu_us() -> u64 {
    let (mut a, mut b, mut kernel, mut user) = (0, 0, 0, 0);
    unsafe { GetThreadTimes(GetCurrentThread(), &mut a, &mut b, &mut kernel, &mut user) };
    (kernel + user) / 10
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (new, secs) = (a[3] == "new", a[4].parse::<u64>().unwrap());
    let mut cmd = Command::new(&a[1]);
    cmd.args(["--output_stdout", "--no_console_stats", "--stop_existing_session", "--session_name", "SaarFPS", "--terminate_on_proc_exit", "--process_id", &a[2]]);
    cmd.args(["--no_track_display", "--no_track_gpu", "--no_track_input"]);
    cmd.creation_flags(if new { 0x8 } else { 0x0800_0000 }).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd.spawn().unwrap();
    let (reads, cpu) = (Arc::new(AtomicU64::new(0)), Arc::new(AtomicU64::new(0)));
    let feed = Arc::new(Mutex::new((None::<fps::FrameLog>, Vec::<String>::new())));
    let out = Counted(child.stdout.take().unwrap(), reads.clone(), cpu.clone());
    let reader = std::thread::spawn({
        let feed = feed.clone();
        move || {
            let take = |line: &str| {
                let mut feed = feed.lock().unwrap();
                if let Some(log) = feed.0.as_mut() {
                    log.push(line)
                } else if let Some(log) = fps::FrameLog::from_header(line) {
                    feed.0 = Some(log)
                } else {
                    feed.1.push(line.to_string())
                }
            };
            if new { fps::in_batches(out, |text| text.lines().for_each(&take)) } else { std::io::BufReader::new(out).lines().map_while(Result::ok).for_each(|line| take(&line)) }
        }
    });
    let total = || feed.lock().unwrap().0.as_ref().map_or(0, |log| log.now().total);
    std::thread::sleep(Duration::from_secs(2));
    let (began, r0, t0, c0) = (Instant::now(), reads.load(Relaxed), total(), cpu.load(Relaxed));
    std::thread::sleep(Duration::from_secs(secs));
    let s = began.elapsed().as_secs_f64();
    let (r, t, c) = ((reads.load(Relaxed) - r0) as f64 / s, (total() - t0) as f64 / s, (cpu.load(Relaxed) - c0) as f64 / s / 10_000.0);
    let now = feed.lock().unwrap().0.as_ref().map(|log| log.now()).unwrap_or_default();
    // Кто живёт рядом со счётчиком.
    let ask = format!("Get-CimInstance Win32_Process -Filter 'ParentProcessId={}' | ForEach-Object {{ $_.Name + ' ' + [int]($_.WorkingSetSize / 1KB) + ' KB' }}", child.id());
    let kids = Command::new("powershell").args(["-NoProfile", "-Command", &ask]).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().replace("\r\n", ", ")).unwrap_or_default();
    println!("== {:4} строк/с {t:7.0}  чтений/с {r:7.1}  поток {c:.2} % ядра  fps={:.0} low={:.0} frame={:.2} всего={}  рядом: [{kids}]", a[3], now.fps, now.low, now.frame_ms, now.total);
    let notes = feed.lock().unwrap().1.join(" / ");
    if !notes.is_empty() { println!("   заметки: {notes}"); }
    // Игра закроется сама — должен закрыться и счётчик, а чтение дойти до конца.
    let wait = Instant::now();
    let code = loop {
        if let Ok(Some(code)) = child.try_wait() { break Some(code) }
        if wait.elapsed() > Duration::from_secs(25) { break None }
        std::thread::sleep(Duration::from_millis(50));
    };
    println!("   закрылся сам: {code:?} через {:.1} с", wait.elapsed().as_secs_f32());
    if code.is_none() { let _ = child.kill(); }
    let _ = reader.join();
    println!("   кадров всего: {}", total());
    let end = Command::new(&a[1]).args(["--terminate_existing_session", "--session_name", "SaarFPS"]).creation_flags(if new { 0x8 } else { 0x0800_0000 }).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
    println!("   сеанс закрыт: {end:?}");
}
