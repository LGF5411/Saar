//! Заряд устройств Logitech (G Pro X Superlight 2 и других) по протоколу HID++ 2.0 — без G HUB.
//!
//! Приёмник Lightspeed/Unifying (и мышь на проводе) показывает Windows две HID-коллекции на странице 0xFF00:
//! «короткую» (usage 1, отчёт 0x10, 7 байт) и «длинную» (usage 2, отчёт 0x11, 20 байт).
//! Запрос пишется в короткую, ответ устройства приходит длинным отчётом, ошибка приёмника (HID++ 1.0, 0x8F) — коротким.
//! Так же работает утилита LGSTrayBattery; G HUB при этом может оставаться запущенным.

use super::{Peripheral, PeripheralScan};
use hidapi::{HidApi, HidDevice};
use std::collections::HashMap;
use std::ffi::CString;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const VENDOR: u16 = 0x046D;
/// Номер «программы» в запросах: по нему отличаем свои ответы от ответов G HUB.
const SW_ID: u8 = 0x0E;
const WAIT: Duration = Duration::from_millis(300);

/// Пара коллекций одного приёмника.
struct Link {
    short: HidDevice,
    long: Option<HidDevice>,
}

impl Link {
    /// Выбросить старые отчёты, чтобы не принять чужой ответ за свой.
    fn drain(&self) {
        let mut buf = [0u8; 64];
        for _ in 0..64 {
            if !matches!(self.short.read_timeout(&mut buf, 0), Ok(n) if n > 0) {
                break;
            }
        }
        if let Some(long) = &self.long {
            for _ in 0..64 {
                if !matches!(long.read_timeout(&mut buf, 0), Ok(n) if n > 0) {
                    break;
                }
            }
        }
    }

    /// Вызов функции `func` фичи с номером `feature` у устройства `index`. Возвращает параметры ответа.
    fn call(&self, index: u8, feature: u8, func: u8, params: [u8; 3]) -> Option<[u8; 16]> {
        self.drain();
        let fn_sw = (func << 4) | SW_ID;
        let request = [0x10, index, feature, fn_sw, params[0], params[1], params[2]];
        self.short.write(&request).ok()?;
        let until = Instant::now() + WAIT;
        let mut buf = [0u8; 64];
        while Instant::now() < until {
            for dev in std::iter::once(&self.short).chain(self.long.iter()) {
                let n = dev.read_timeout(&mut buf, 6).ok()?;
                if n < 7 || buf[1] != index {
                    continue;
                }
                // Ошибка приёмника (HID++ 1.0) или устройства (HID++ 2.0) на наш запрос: устройства нет, оно спит или не умеет.
                if (buf[2] == 0x8F || buf[2] == 0xFF) && buf[3] == feature && buf[4] == fn_sw {
                    return None;
                }
                if buf[2] == feature && buf[3] == fn_sw {
                    let mut out = [0u8; 16];
                    let len = (n - 4).min(16);
                    out[..len].copy_from_slice(&buf[4..4 + len]);
                    return Some(out);
                }
            }
        }
        None
    }

    /// Номер фичи по её коду (через IRoot), 0 — фичи нет.
    fn feature(&self, index: u8, code: u16) -> u8 {
        self.call(index, 0x00, 0, [(code >> 8) as u8, code as u8, 0]).map(|p| p[0]).unwrap_or(0)
    }

    /// Отвечает ли устройство по HID++ 2.0 (пинг через IRoot.getProtocolVersion).
    fn ping(&self, index: u8, payload: u8) -> bool {
        matches!(self.call(index, 0x00, 1, [0, 0, payload]), Some(p) if p[0] >= 2 && p[2] == payload)
    }
}

/// Что уже узнали об устройстве: повторно имя и номера фич не спрашиваем.
#[derive(Clone)]
struct Known {
    name: String,
    kind: String,
    /// Код фичи батареи (0x1004, 0x1000 или 0x1001) и её номер у устройства.
    battery: (u16, u8),
}

static KNOWN: Mutex<Option<HashMap<(String, u8), Known>>> = Mutex::new(None);

/// Ключ интерфейса: коллекции одного приёмника различаются только «&Col0N» и последним числом пути.
fn pair_key(path: &str) -> String {
    let lower = path.to_lowercase();
    let mut parts: Vec<String> = lower.split('#').map(str::to_string).collect();
    if parts.len() >= 3 {
        if let Some(i) = parts[1].find("&col") {
            parts[1].truncate(i);
        }
        if let Some(i) = parts[2].rfind('&') {
            parts[2].truncate(i);
        }
    }
    parts.join("#")
}

/// Напряжение → процент для фичи 0x1001 (таблица разряда литиевой батареи мышей Logitech, как в LGSTrayBattery).
fn percent_from_mv(mv: u16) -> u8 {
    const LUT: [u16; 100] = [
        4186, 4156, 4143, 4133, 4122, 4113, 4103, 4094, 4086, 4075, 4067, 4059, 4051, 4043, 4035, 4027, 4019, 4011, 4003, 3997,
        3989, 3983, 3976, 3969, 3961, 3955, 3949, 3942, 3935, 3929, 3922, 3916, 3909, 3902, 3896, 3890, 3883, 3877, 3870, 3865,
        3859, 3853, 3848, 3842, 3837, 3833, 3828, 3824, 3819, 3815, 3811, 3808, 3804, 3800, 3797, 3793, 3790, 3787, 3784, 3781,
        3778, 3775, 3772, 3770, 3767, 3764, 3762, 3759, 3757, 3754, 3751, 3748, 3744, 3741, 3737, 3734, 3730, 3726, 3724, 3720,
        3717, 3714, 3710, 3706, 3702, 3697, 3693, 3688, 3683, 3677, 3671, 3666, 3662, 3658, 3654, 3646, 3633, 3612, 3579, 3537,
    ];
    LUT.iter().position(|&v| mv > v).map(|i| (100 - i) as u8).unwrap_or(0)
}

/// Имя и тип устройства через фичу 0x0005 (DEVICE_NAME).
fn describe(link: &Link, index: u8) -> (String, String) {
    let f = link.feature(index, 0x0005);
    if f == 0 {
        return (crate::say!("Устройство Logitech", "Logitech device"), "other".into());
    }
    let len = link.call(index, f, 0, [0, 0, 0]).map(|p| p[0] as usize).unwrap_or(0).min(48);
    let mut bytes: Vec<u8> = Vec::new();
    while bytes.len() < len {
        let Some(chunk) = link.call(index, f, 1, [bytes.len() as u8, 0, 0]) else { break };
        let take = (len - bytes.len()).min(16);
        bytes.extend_from_slice(&chunk[..take]);
    }
    let name = String::from_utf8_lossy(&bytes).trim_end_matches('\0').trim().to_string();
    let kind = match link.call(index, f, 2, [0, 0, 0]).map(|p| p[0]) {
        Some(0) => "keyboard",
        Some(3) | Some(4) | Some(5) => "mouse",
        Some(8) => "headset",
        _ => "other",
    };
    (if name.is_empty() { crate::say!("Устройство Logitech", "Logitech device") } else { name }, kind.into())
}

/// Прочитать заряд известной фичей.
fn battery(link: &Link, index: u8, known: &Known) -> Option<Peripheral> {
    let (code, f) = known.battery;
    let mut out = Peripheral { name: known.name.clone(), kind: known.kind.clone(), percent: None, charging: false, full: false, level: String::new() };
    match code {
        0x1004 => {
            // get_capabilities: умеет ли устройство отдавать точный процент.
            let exact = link.call(index, f, 0, [0, 0, 0]).map(|p| p[1] & 0x02 != 0).unwrap_or(true);
            let p = link.call(index, f, 1, [0, 0, 0])?;
            if exact {
                out.percent = Some(p[0].min(100));
            }
            out.level = match p[1] {
                l if l & 0x08 != 0 => "full",
                l if l & 0x04 != 0 => "good",
                l if l & 0x02 != 0 => "low",
                l if l & 0x01 != 0 => "critical",
                _ => "",
            }
            .into();
            out.charging = p[2] == 1 || p[2] == 2;
            out.full = p[2] == 3;
        }
        0x1000 => {
            let p = link.call(index, f, 0, [0, 0, 0])?;
            out.percent = Some(p[0].min(100));
            out.charging = matches!(p[2], 1 | 2 | 4);
            out.full = p[2] == 3;
        }
        _ => {
            let p = link.call(index, f, 0, [0, 0, 0])?;
            let mv = ((p[0] as u16) << 8) | p[1] as u16;
            out.percent = Some(percent_from_mv(mv));
            if p[2] & 0x80 != 0 {
                out.charging = p[2] & 0x07 == 0;
                out.full = p[2] & 0x07 == 1;
            }
        }
    }
    if out.full {
        out.percent = Some(100);
    }
    Some(out)
}

/// Найти все устройства Logitech с батареей и прочитать заряд. Занимает до пары секунд: вызывать в фоне.
pub fn peripherals() -> PeripheralScan {
    let mut scan = PeripheralScan::default();
    let api = match HidApi::new() {
        Ok(api) => api,
        Err(error) => {
            scan.note = crate::say!("HID недоступен: {error}", "HID is not available: {error}");
            return scan;
        }
    };
    let mut groups: HashMap<String, (Option<CString>, Option<CString>)> = HashMap::new();
    for info in api.device_list() {
        if info.vendor_id() != VENDOR || info.usage_page() != 0xFF00 {
            continue;
        }
        let slot = groups.entry(pair_key(&info.path().to_string_lossy())).or_default();
        match info.usage() {
            1 => slot.0 = Some(info.path().to_owned()),
            2 => slot.1 = Some(info.path().to_owned()),
            _ => {}
        }
    }
    let mut known_map = KNOWN.lock().unwrap();
    let known_map = known_map.get_or_insert_with(HashMap::new);
    let mut payload: u8 = 0x5A;
    for (key, (short, long)) in groups {
        let Some(short) = short.and_then(|p| api.open_path(&p).ok()) else { continue };
        let long = long.and_then(|p| api.open_path(&p).ok());
        scan.receivers += 1;
        let link = Link { short, long };
        // 1–6 — места в приёмнике, 0xFF — устройство на проводе (спрашиваем, только если в приёмнике никто не ответил:
        // мышь на кабеле может отзываться на оба номера и показалась бы дважды).
        let mut answered = false;
        for index in [1u8, 2, 3, 4, 5, 6, 0xFF] {
            if index == 0xFF && answered {
                break;
            }
            payload = payload.wrapping_add(1);
            if !link.ping(index, payload) {
                continue;
            }
            answered = true;
            let id = (key.clone(), index);
            if !known_map.contains_key(&id) {
                let battery = [0x1004u16, 0x1000, 0x1001]
                    .into_iter()
                    .map(|code| (code, link.feature(index, code)))
                    .find(|(_, f)| *f != 0);
                let Some(battery) = battery else { continue };
                let (name, kind) = describe(&link, index);
                known_map.insert(id.clone(), Known { name, kind, battery });
            }
            if let Some(device) = battery(&link, index, &known_map[&id]) {
                scan.devices.push(device);
            }
        }
    }
    // Мышь первой: ради неё всё и затевалось.
    scan.devices.sort_by_key(|d| if d.kind == "mouse" { 0 } else { 1 });
    if scan.note.is_empty() {
        scan.note = if scan.receivers == 0 {
            crate::say!("Приёмник Logitech не найден", "No Logitech receiver found")
        } else if scan.devices.is_empty() {
            crate::say!("Приёмник есть, мышь не отвечает — пошевели её, она могла уснуть", "The receiver is here but the mouse does not answer. Move it, it may be asleep")
        } else {
            String::new()
        };
    }
    scan
}
