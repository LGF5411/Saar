//! Нагрузка компьютера — прямо у ядра Windows. Библиотека sysinfo ради тех же цифр поднимает счётчики производительности и
//! каждый раз пересчитывает процессы и адреса сетей, а спрашивают нагрузку раз в две секунды всю игру.
use std::mem::{size_of, size_of_val};
use windows::Wdk::System::SystemInformation::{NtQuerySystemInformation, SystemProcessorPerformanceInformation};
use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};
use windows::Win32::NetworkManagement::Ndis::MediaConnectStateDisconnected;
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::WindowsProgramming::SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION;

/// По каждому ядру: сколько оно простояло и сколько прошло всего.
pub fn cores() -> Vec<(u64, u64)> {
    let mut list = [SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION::default(); 64];
    let mut got = 0;
    let answer = unsafe { NtQuerySystemInformation(SystemProcessorPerformanceInformation, list.as_mut_ptr().cast(), size_of_val(&list) as u32, &mut got) };
    let count = if answer.is_ok() { got as usize / size_of::<SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION>() } else { 0 };
    // KernelTime уже включает простой.
    list[..count].iter().map(|c| (c.IdleTime as u64, (c.KernelTime + c.UserTime) as u64)).collect()
}

/// Оперативная память, байт: занято и всего.
pub fn ram() -> (u64, u64) {
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    let _ = unsafe { GlobalMemoryStatusEx(&mut m) };
    (m.ullTotalPhys - m.ullAvailPhys, m.ullTotalPhys)
}

/// Подключённые сетевые карты: номер, сколько всего пришло и ушло, байт. Виртуальные и служебные записи Windows повторяют
/// тот же трафик — берём только сами карты.
pub fn nets() -> Vec<(u32, u64, u64)> {
    const HARDWARE: u8 = 1;
    let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
    unsafe {
        if GetIfTable2(&mut table).is_err() {
            return Vec::new();
        }
        let list = std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize)
            .iter()
            .filter(|r| r.InterfaceAndOperStatusFlags._bitfield & HARDWARE != 0 && r.MediaConnectState != MediaConnectStateDisconnected)
            .map(|r| (r.InterfaceIndex, r.InOctets, r.OutOctets))
            .collect();
        FreeMibTable(table.cast());
        list
    }
}
