//! Что материнская плата рассказывает о себе и о памяти (таблица SMBIOS): планки, их скорость, плата, ноутбук ли это.
//! Чистая логика, тесты и на Linux; саму таблицу отдаёт Windows (checkup.rs).
use serde::Serialize;

/// Планка памяти.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Stick {
    pub gb: u32,
    /// DDR4, DDR5, LPDDR5… Пусто — плата не сказала.
    pub kind: String,
    /// Модель, как её написал производитель.
    pub part: String,
    /// На скольких мегагерцах работает сейчас.
    pub now: u32,
    /// На сколько рассчитана: по словам платы и по номеру модели (без XMP плата знает только базовую скорость).
    pub rated: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Board {
    pub laptop: bool,
    /// Производитель и модель: у ноутбука — его самого, у настольного — материнской платы.
    pub name: String,
    pub ram: Vec<Stick>,
}

/// Разобрать таблицу структур SMBIOS (без заголовка Windows).
pub fn read(table: &[u8]) -> Board {
    let mut board = Board::default();
    let (mut system, mut plate) = (String::new(), String::new());
    let mut at = 0;
    while at + 4 <= table.len() {
        let (kind, len) = (table[at], table[at + 1] as usize);
        if len < 4 || at + len > table.len() {
            break;
        }
        let body = &table[at..at + len];
        // После структуры — её строки, каждая с нулём на конце; два нуля подряд — конец.
        let mut end = at + len;
        while end + 1 < table.len() && (table[end] != 0 || table[end + 1] != 0) {
            end += 1;
        }
        let words: Vec<String> = table[at + len..end.min(table.len())].split(|b| *b == 0).map(|w| String::from_utf8_lossy(w).trim().to_string()).collect();
        let byte = |i: usize| body.get(i).copied().unwrap_or(0);
        let word = |i: usize| u16::from_le_bytes([byte(i), byte(i + 1)]) as u32;
        let text = |i: usize| (byte(i) as usize).checked_sub(1).and_then(|n| words.get(n)).cloned().unwrap_or_default();
        match kind {
            1 => system = title(&text(4), &text(5)),
            2 if plate.is_empty() => plate = title(&text(4), &text(5)),
            3 => board.laptop |= matches!(byte(5) & 0x7F, 8..=11 | 14 | 30..=32),
            17 => board.ram.extend(stick(&byte, &word, &text)),
            _ => {}
        }
        at = end + 2;
        if kind == 127 {
            break;
        }
    }
    board.name = if board.laptop || plate.is_empty() { system } else { plate };
    board
}

fn stick(byte: &dyn Fn(usize) -> u8, word: &dyn Fn(usize) -> u32, text: &dyn Fn(usize) -> String) -> Option<Stick> {
    let mb = match word(0x0C) {
        0 | 0xFFFF => return None,
        0x7FFF => word(0x1C) | word(0x1E) << 16,
        kb if kb & 0x8000 != 0 => (kb & 0x7FFF) / 1024,
        mb => mb,
    };
    let kind = match byte(0x12) {
        0x18 => "DDR3",
        0x1A => "DDR4",
        0x1B..=0x1D => "LPDDR3",
        0x1E => "LPDDR4",
        0x22 => "DDR5",
        0x23 => "LPDDR5",
        _ => "",
    };
    let part = text(0x1A);
    let real = |v: u32| if (400..20_000).contains(&v) { v } else { 0 };
    let (says, now) = (real(word(0x15)), real(word(0x20)));
    let now = if now > 0 { now } else { says };
    Some(Stick { gb: mb.div_ceil(1024), kind: kind.to_string(), now, rated: says.max(part_speed(&part).unwrap_or(0)), part })
}

fn title(maker: &str, model: &str) -> String {
    let known = |s: &str| !s.is_empty() && !["to be filled by o.e.m.", "system manufacturer", "system product name", "default string", "not applicable"].contains(&s.to_lowercase().as_str());
    let maker = maker.split([',', ' ']).next().unwrap_or("");
    match (known(maker), known(model)) {
        (true, true) if !model.to_lowercase().starts_with(&maker.to_lowercase()) => format!("{maker} {model}"),
        (_, true) => model.to_string(),
        _ => String::new(),
    }
}

/// Скорость, зашитая в номер модели: «F4-3600C16-8GVKC», «CMK16GX4M2B3200C16», «KF432C16BB/8», «BL8G32C16U4B».
pub fn part_speed(part: &str) -> Option<u32> {
    const SPEEDS: [u32; 38] = [
        2133, 2400, 2666, 2800, 2933, 3000, 3200, 3333, 3400, 3466, 3600, 3733, 3800, 3866, 4000, 4133, 4200, 4266, 4333, 4400, 4600, 4800, 5000, 5200, 5600,
        5800, 6000, 6200, 6400, 6600, 6800, 7000, 7200, 7600, 7800, 8000, 8200, 8400,
    ];
    let part = part.trim().to_uppercase();
    let runs = || part.split(|c: char| !c.is_ascii_digit()).filter(|run| !run.is_empty());
    if let Some(speed) = runs().filter(|run| run.len() == 4).filter_map(|run| run.parse().ok()).find(|n| SPEEDS.contains(n)) {
        return Some(speed);
    }
    // Kingston Fury и Crucial Ballistix пишут сотни: «32C16» — 3200.
    let short = match (part.strip_prefix("KF4").or(part.strip_prefix("KF5")), part.strip_prefix("BL")) {
        (Some(rest), _) => rest,
        (_, Some(rest)) => rest.split_once('G')?.1,
        _ => return None,
    };
    let digits: String = short.chars().take_while(char::is_ascii_digit).collect();
    let speed = (digits.len() == 2 && short[2..].starts_with('C')).then(|| digits.parse::<u32>().ok().map(|n| n * 100))??;
    SPEEDS.contains(&speed).then_some(speed)
}

/// Настройка вида «Имя=1;Другое=0;»: включена ли (None — о ней ничего не сказано).
pub fn flag(text: &str, name: &str) -> Option<bool> {
    text.split(';').filter_map(|pair| pair.split_once('=')).find(|(key, _)| key.trim().eq_ignore_ascii_case(name)).map(|(_, value)| value.trim() == "1")
}

/// Та же строка с новым значением одной настройки; остальные не трогаются.
pub fn with_flag(text: &str, name: &str, on: bool) -> String {
    let mut pairs: Vec<String> = text
        .split(';')
        .map(str::trim)
        .filter(|pair| !pair.is_empty() && !pair.split('=').next().unwrap_or("").trim().eq_ignore_ascii_case(name))
        .map(str::to_string)
        .collect();
    pairs.push(format!("{name}={}", on as u8));
    pairs.join(";") + ";"
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(kind: u8, len: usize, set: &[(usize, &[u8])], words: &[&str]) -> Vec<u8> {
        let mut out = vec![0u8; len];
        (out[0], out[1]) = (kind, len as u8);
        for (at, bytes) in set {
            out[*at..*at + bytes.len()].copy_from_slice(bytes);
        }
        for w in words {
            out.extend(w.as_bytes());
            out.push(0);
        }
        if words.is_empty() {
            out.push(0);
        }
        out.push(0);
        out
    }

    fn ram(mb: u16, kind: u8, says: u16, now: u16, part: &str) -> Vec<u8> {
        piece(17, 0x28, &[(0x0C, &mb.to_le_bytes()), (0x12, &[kind]), (0x15, &says.to_le_bytes()), (0x17, &[1]), (0x1A, &[2]), (0x20, &now.to_le_bytes())], &["Corsair", part])
    }

    #[test]
    fn desktop_without_xmp() {
        let mut table = piece(1, 0x1B, &[(4, &[1]), (5, &[2])], &["ASUS", "System Product Name"]);
        table.extend(piece(2, 0x0F, &[(4, &[1]), (5, &[2])], &["ASUSTeK COMPUTER INC.", "TUF GAMING B550-PLUS"]));
        table.extend(piece(3, 0x16, &[(5, &[3])], &["Default string"]));
        table.extend(ram(8192, 0x1A, 2133, 2133, "CMK16GX4M2B3200C16"));
        table.extend(ram(0, 0, 0, 0, "NO DIMM"));
        table.extend(ram(8192, 0x1A, 2133, 2133, "CMK16GX4M2B3200C16"));
        table.extend(piece(127, 4, &[], &[]));
        let b = read(&table);
        assert_eq!((b.laptop, b.name.as_str(), b.ram.len()), (false, "ASUSTeK TUF GAMING B550-PLUS", 2));
        assert_eq!(b.ram[0], Stick { gb: 8, kind: "DDR4".into(), part: "CMK16GX4M2B3200C16".into(), now: 2133, rated: 3200 });
    }

    #[test]
    fn laptop_and_big_stick() {
        let mut table = piece(1, 0x1B, &[(4, &[1]), (5, &[2])], &["LENOVO", "82WQ"]);
        table.extend(piece(3, 0x16, &[(5, &[10])], &["LENOVO"]));
        table.extend(piece(17, 0x5C, &[(0x0C, &[0xFF, 0x7F]), (0x1C, &(48u32 * 1024).to_le_bytes()), (0x12, &[0x22]), (0x15, &5600u16.to_le_bytes()), (0x20, &5200u16.to_le_bytes())], &[]));
        let b = read(&table);
        assert_eq!((b.laptop, b.name.as_str()), (true, "LENOVO 82WQ"));
        assert_eq!((b.ram[0].gb, b.ram[0].kind.as_str(), b.ram[0].now, b.ram[0].rated), (48, "DDR5", 5200, 5600));
    }

    #[test]
    fn broken_table_is_not_a_disaster() {
        assert_eq!(read(&[]), Board::default());
        assert_eq!(read(&[17, 40, 0, 0, 1]), Board::default());
        assert_eq!(read(&[17, 2, 0, 0, 1, 0, 0]), Board::default());
        let whole = ram(8192, 0x1A, 3200, 3200, "X");
        for cut in 0..whole.len() {
            read(&whole[..cut]);
        }
    }

    #[test]
    fn speed_in_part_number() {
        for (part, speed) in [
            ("F4-3600C16-8GVKC", Some(3600)),
            ("F5-6000J3038F16G", Some(6000)),
            ("CMK16GX4M2B3200C16", Some(3200)),
            ("KHX3200C16D4/8GX", Some(3200)),
            ("KF432C16BB/8", Some(3200)),
            ("KF3200C16D4/8GX", Some(3200)),
            ("KF556C40-16", Some(5600)),
            ("BL8G32C16U4B.8FE", Some(3200)),
            ("TEAMGROUP-UD4-3200", Some(3200)),
            ("CT8G4DFS832A.C8FE", None),
            ("M471A1K43DB1-CWE", None),
            ("HMA81GU6CJR8N-VK", None),
            ("AX4U32008G16A-SB", None),
            ("BLS8G4D240FSB", None),
            ("BL", None),
            ("KF4", None),
            ("", None),
        ] {
            assert_eq!(part_speed(part), speed, "{part}");
        }
    }

    #[test]
    fn flags() {
        let text = "VRROptimizeEnable=0;SwapEffectUpgradeEnable=1;";
        assert_eq!((flag(text, "SwapEffectUpgradeEnable"), flag(text, "VRROptimizeEnable"), flag(text, "AutoHDREnable")), (Some(true), Some(false), None));
        assert_eq!(with_flag(text, "SwapEffectUpgradeEnable", false), "VRROptimizeEnable=0;SwapEffectUpgradeEnable=0;");
        assert_eq!(with_flag("", "SwapEffectUpgradeEnable", true), "SwapEffectUpgradeEnable=1;");
        assert_eq!((flag("", "X"), flag("X", "X")), (None, None));
    }
}
