// Во что обходится каждый вопрос к Windows, который Saar задаёт в игре: процессорное время потока на один вызов.
use std::time::{Duration, Instant};
use sysinfo::{MemoryRefreshKind, Networks, System};
use windows::Wdk::System::SystemInformation::{NtQuerySystemInformation, SystemProcessorPerformanceInformation};
use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfEntry2, GetIfTable2, MIB_IF_ROW2, MIB_IF_TABLE2};
use windows::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
use windows::Win32::System::Threading::{GetCurrentProcess, GetCurrentThread};
use windows::Win32::System::WindowsProgramming::{QueryThreadCycleTime, SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION};

fn cycles() -> u64 {
    let mut c = 0;
    unsafe { let _ = QueryThreadCycleTime(GetCurrentThread(), &mut c); }
    c
}

fn private_kb() -> usize {
    let mut m = PROCESS_MEMORY_COUNTERS_EX::default();
    unsafe { let _ = K32GetProcessMemoryInfo(GetCurrentProcess(), &mut m as *mut _ as *mut PROCESS_MEMORY_COUNTERS, size_of_val(&m) as u32); }
    m.PrivateUsage / 1024
}

struct Bench(f64);
impl Bench {
    fn run<T>(&self, name: &str, times: u32, mut f: impl FnMut() -> T) {
        let before = private_kb();
        let first = cycles();
        let _ = f();
        let first = cycles() - first;
        // Между вызовами — пауза, как в жизни: память процессора успевает остыть.
        let (mut cpu, mut wall) = (Vec::new(), Vec::new());
        for _ in 0..times {
            std::thread::sleep(Duration::from_millis(40));
            let (c, at) = (cycles(), Instant::now());
            let _ = std::hint::black_box(f());
            wall.push(at.elapsed().as_secs_f64() * 1e6);
            cpu.push((cycles() - c) as f64 / self.0);
        }
        cpu.sort_by(f64::total_cmp);
        wall.sort_by(f64::total_cmp);
        println!("{name:44} процессор {:8.0} мкс  по часам {:8.0}  первый раз {:8.0}  память +{} КБ", cpu[cpu.len() / 2], wall[wall.len() / 2], first as f64 / self.0, private_kb() as i64 - before as i64);
    }
}

fn main() {
    saar_sys::init_thread();
    // Сколько тактов в микросекунде на этой машине.
    let (c, at) = (cycles(), Instant::now());
    while at.elapsed() < Duration::from_millis(200) { std::hint::spin_loop(); }
    let b = Bench((cycles() - c) as f64 / at.elapsed().as_secs_f64() / 1e6);
    println!("процессоров {}  такты/мкс {:.0}  памяти сначала {} КБ", std::thread::available_parallelism().map_or(0, |n| n.get()), b.0, private_kb());

    // Новое — до sysinfo, чтобы память не путалась.
    let mut cpus = vec![SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION::default(); 256];
    b.run("NtQuery: время ядер", 40, || unsafe { let mut got = 0; let r = NtQuerySystemInformation(SystemProcessorPerformanceInformation, cpus.as_mut_ptr().cast(), (cpus.len() * size_of::<SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION>()) as u32, &mut got); (r.0, got) });
    let table = || unsafe {
        let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
        if GetIfTable2(&mut table).is_err() { return Vec::new(); }
        let rows = std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize).to_vec();
        FreeMibTable(table as _);
        rows
    };
    b.run("GetIfTable2", 40, table);
    let all = table();
    // Какие сети считает sysinfo (как было) и какие — признак «сама карта» (как стало).
    let old = Networks::new_with_refreshed_list();
    let old: Vec<&String> = old.iter().map(|(name, _)| name).filter(|n| { let n = n.to_lowercase(); !["loopback", "vethernet", "virtual", "vmware"].iter().any(|w| n.contains(w)) }).collect();
    println!("   записей {}, sysinfo берёт: {old:?}", all.len());
    for r in all.iter().filter(|r| r.InterfaceAndOperStatusFlags._bitfield & 1 != 0 || r.PhysicalAddressLength > 0 && r.TransmitLinkSpeed > 0) {
        let end = r.Alias.iter().position(|c| *c == 0).unwrap_or(0);
        println!("   {:3} флаги {:08b} связь {} вошло {:12}  {}", r.InterfaceIndex, r.InterfaceAndOperStatusFlags._bitfield, r.MediaConnectState.0, r.InOctets, String::from_utf16_lossy(&r.Alias[..end]));
    }
    let rows: Vec<u32> = all.iter().filter(|r| r.InterfaceAndOperStatusFlags._bitfield & 1 != 0).map(|r| r.InterfaceIndex).collect();
    if let Some(index) = rows.first().copied() {
        b.run("GetIfEntry2, одна сеть", 40, || unsafe { let mut row = MIB_IF_ROW2 { InterfaceIndex: index, ..Default::default() }; (GetIfEntry2(&mut row).is_ok(), row.InOctets) });
    }
    let mut sys = System::new();
    b.run("sysinfo: только ОЗУ", 40, || sys.refresh_memory_specifics(MemoryRefreshKind::nothing().with_ram()));
    b.run("sysinfo: ОЗУ и подкачка (как сейчас)", 40, || sys.refresh_memory());
    b.run("sysinfo: процессор (как сейчас)", 40, || sys.refresh_cpu_usage());
    let mut nets = Networks::new_with_refreshed_list();
    b.run("sysinfo: сеть (как сейчас)", 40, || nets.refresh(true));
    let mut monitor = saar_sys::Monitor::new();
    b.run("Monitor::sample целиком, как теперь", 40, || monitor.sample().cpu);
    // Те же ли цифры: полторы секунды работы на двух ядрах, потом тишина; sysinfo и Saar меряют одно и то же.
    for load in [2, 0, 1] {
        let stop = std::time::Instant::now() + Duration::from_millis(3200);
        let busy: Vec<_> = (0..load).map(|_| std::thread::spawn(move || while Instant::now() < stop { std::hint::spin_loop(); })).collect();
        std::thread::sleep(Duration::from_millis(600));
        sys.refresh_cpu_usage(); nets.refresh(true); let _ = monitor.sample();
        std::thread::sleep(Duration::from_millis(2000));
        sys.refresh_cpu_usage(); sys.refresh_memory(); nets.refresh(true); let new = monitor.sample();
        let core = sys.cpus().iter().map(|c| c.cpu_usage()).fold(0.0, f32::max);
        println!("   занято ядер {load}: было cpu={:.1} core={core:.1} озу={:.2} ГБ | стало cpu={} core={} озу={:.2} ГБ, сеть {}/{}", sys.global_cpu_usage(), sys.used_memory() as f64 / 1073741824.0, new.cpu, new.core, new.ram_used_gb, new.down, new.up);
        println!("      сеть было: {:?}", nets.iter().map(|(n, d)| (n.as_str(), d.received() / 2, d.transmitted() / 2)).collect::<Vec<_>>());
        for t in busy { let _ = t.join(); }
    }
    b.run("mics_in_use (раз в 4 с)", 40, saar_sys::mics_in_use);
    let (mut mic, mut out, mut player) = (saar_sys::Speaker::mic(), saar_sys::Speaker::default(), saar_sys::Player::default());
    b.run("Speaker::mic().read(true) (раз в 4 с)", 40, || mic.read(true).is_some());
    b.run("Speaker::default().read(true)", 40, || out.read(true).is_some());
    b.run("Player::now (раз в 2 с)", 40, || player.now().is_some());
    b.run("fullscreen (раз в 1 с)", 40, || saar_sys::fullscreen(None).is_some());
    b.run("power (раз в 2 с)", 40, || saar_sys::power().is_some());
    b.run("clipboard_seq (раз в 1 с)", 40, saar_sys::clipboard_seq);
    b.run("own_processes (раз в 30 с)", 40, || saar_sys::own_processes(std::process::id()).len());
    b.run("own_usage", 20, saar_sys::own_usage);
    b.run("cursor (7 раз в с)", 40, saar_sys::cursor);
    b.run("foreground_look (раз в 5 с)", 40, saar_sys::foreground_look);
    println!("памяти в конце {} КБ", private_kb());
}
