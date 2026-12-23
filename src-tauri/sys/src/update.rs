//! Обновление Saar: последняя версия из Releases на GitHub, проверка целостности и тихая установка.
//!
//! Откуда брать обновление, зашито здесь, а не приходит из интерфейса: окно островка
//! не может подсунуть другой адрес. Сеть — через curl из Windows (есть в Windows 10 1803+
//! и Windows 11), без новых библиотек; сертификаты — системные.

use crate::say;
use serde::Serialize;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

/// Последний выпуск в репозитории (черновики и предварительные GitHub сюда не отдаёт).
const LATEST_API: &str = "https://api.github.com/repos/LGF5411/saar/releases/latest";
/// Тот же ответ файлом рядом с установщиком (его кладёт .github/publish.sh). У api.github.com предел — 60 вопросов в час с одного
/// адреса, а за одним адресом бывает целый дом или общежитие.
const LATEST_FILE: &str = "https://github.com/LGF5411/saar/releases/latest/download/latest.json";
/// Установщик скачивается только отсюда (сравнение без учёта регистра: репозиторий переименовывали в Saar).
const DOWNLOAD_PREFIX: &str = "https://github.com/lgf5411/saar/releases/download/";
/// Строка, которую сборка дописывает в каждый выпуск, — в «что нового» она не нужна.
const BOILERPLATE: &str = "Установщик для Windows";

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Release {
    /// Версия без «v»: 0.22.0.
    pub version: String,
    /// Что нового — текст выпуска без служебной строки.
    pub notes: String,
    /// Имя файла установщика: Saar_0.22.0_x64-setup.exe.
    pub name: String,
    pub url: String,
    pub size: u64,
    /// SHA-256 установщика, который GitHub сам посчитал при загрузке (строчные hex-цифры).
    pub sha256: Option<String>,
}

/// Версия как три числа; «v» в начале и хвост вроде «-beta» не мешают.
fn triple(version: &str) -> Option<(u64, u64, u64)> {
    let core = version.trim().trim_start_matches(['v', 'V']).split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let mut next = || -> Option<u64> { parts.next().map(|p| p.parse().ok()).unwrap_or(Some(0)) };
    let triple = (next()?, next()?, next()?);
    parts.next().is_none().then_some(triple)
}

/// Новее ли `candidate`, чем `current`.
pub fn is_newer(candidate: &str, current: &str) -> bool {
    matches!((triple(candidate), triple(current)), (Some(a), Some(b)) if a > b)
}

/// С этой строки в описании выпуска начинается то же самое по-английски (с 0.40).
const ENGLISH_NOTES: &str = "In English";

/// «Что нового» на языке Saar. В старых выпусках английского нет — тогда по-английски ничего, а не русский текст.
fn own_notes(body: &str, english: bool) -> String {
    let mut lines = body.lines();
    let russian: Vec<&str> = lines.by_ref().take_while(|line| line.trim() != ENGLISH_NOTES).collect();
    if english { lines.collect::<Vec<_>>() } else { russian }.join("\n")
}

/// «Что нового»: без служебной строки сборки, без пустых строк по краям, не длиннее 600 символов.
fn clean_notes(body: &str) -> String {
    let text = own_notes(body, crate::lang::english())
        .lines()
        .filter(|line| !line.trim_start().starts_with(BOILERPLATE))
        .collect::<Vec<_>>()
        .join("\n");
    let text = text.trim();
    match text.char_indices().nth(600) {
        Some((cut, _)) => format!("{}…", text[..cut].trim_end()),
        None => text.to_string(),
    }
}

/// Разобрать ответ GitHub о последнем выпуске.
pub fn parse_release(json: &str) -> Result<Release, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| say!("ответ GitHub не разобрался: {e}", "could not read the answer from GitHub: {e}"))?;
    let tag = v["tag_name"].as_str().ok_or_else(|| say!("в ответе GitHub нет версии", "GitHub sent no version"))?;
    let (a, b, c) = triple(tag).ok_or_else(|| say!("странная версия: {tag}", "odd version: {tag}"))?;
    let version = format!("{a}.{b}.{c}");
    // Имя файла собираем сами из чисел версии — оно же станет именем файла на диске.
    let name = format!("Saar_{version}_x64-setup.exe");
    let asset = v["assets"]
        .as_array()
        .and_then(|list| list.iter().find(|x| x["name"].as_str().is_some_and(|n| n.eq_ignore_ascii_case(&name))))
        .ok_or_else(|| say!("в выпуске {version} нет файла {name}", "release {version} has no file {name}"))?;
    let url = asset["browser_download_url"].as_str().unwrap_or_default().to_string();
    if !url.to_ascii_lowercase().starts_with(DOWNLOAD_PREFIX) {
        return Err(say!("чужой адрес установщика: {url}", "the installer address is not ours: {url}"));
    }
    let size = asset["size"].as_u64().unwrap_or(0);
    if !(100_000..=300_000_000).contains(&size) {
        return Err(say!("странный размер установщика: {size}", "odd installer size: {size}"));
    }
    let sha256 = asset["digest"]
        .as_str()
        .and_then(|d| d.strip_prefix("sha256:"))
        .filter(|h| h.len() == 64 && h.chars().all(|c| c.is_ascii_hexdigit()))
        .map(|h| h.to_ascii_lowercase());
    Ok(Release { version, notes: clean_notes(v["body"].as_str().unwrap_or_default()), name, url, size, sha256 })
}

/// SHA-256 строкой из строчных hex-цифр.
pub fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    hex(&Sha256::digest(bytes))
}

/// То же у файла, не читая его в память целиком: модель речи — полгигабайта.
pub(crate) fn sha256_file(path: &Path) -> std::io::Result<String> {
    use sha2::{Digest, Sha256};
    let (mut sum, mut file, mut piece) = (Sha256::new(), std::fs::File::open(path)?, vec![0u8; 1 << 20]);
    loop {
        match file.read(&mut piece)? {
            0 => return Ok(hex(&sum.finalize())),
            n => sum.update(&piece[..n]),
        }
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Совпадает ли скачанный файл с тем, что обещал GitHub: размер и, если GitHub его дал, SHA-256.
pub fn verify(release: &Release, bytes: &[u8]) -> Result<(), String> {
    if bytes.len() as u64 != release.size {
        return Err(say!("скачалось {} байт вместо {}", "downloaded {} bytes instead of {}", bytes.len(), release.size));
    }
    if let Some(want) = &release.sha256 {
        let got = sha256_hex(bytes);
        if &got != want {
            return Err(say!("контрольная сумма не совпала — файл повреждён", "the checksum does not match, the file is damaged"));
        }
    }
    Ok(())
}

fn curl_command(revoke_best_effort: bool) -> Command {
    #[cfg(windows)]
    let mut cmd = {
        use std::os::windows::process::CommandExt;
        let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        let mut cmd = Command::new(Path::new(&root).join("System32").join("curl.exe"));
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: без мигающей консоли
        cmd
    };
    #[cfg(not(windows))]
    let mut cmd = Command::new("curl");
    cmd.args(["-fsSL", "--proto", "=https", "--proto-redir", "=https", "-A", "Saar-updater"]);
    if revoke_best_effort {
        // Сеть, где не видно серверов отзыва сертификатов, — частая причина ошибки 35 у curl в Windows.
        cmd.arg("--ssl-revoke-best-effort");
    }
    cmd
}

fn curl_error(who: &str, code: Option<i32>, stderr: &[u8]) -> String {
    let text = String::from_utf8_lossy(stderr);
    let line = text.lines().map(str::trim).filter(|l| !l.is_empty()).last().unwrap_or("");
    match code {
        Some(6) | Some(7) | Some(28) => say!("нет связи с {who} — проверь интернет", "no connection to {who}, check your internet"),
        Some(22) => say!("{who} ответил ошибкой ({line})", "{who} answered with an error ({line})"),
        Some(23) => say!("файл не записался: хватает ли места на диске?", "the file could not be written: is there enough disk space?"),
        Some(code) => format!("curl {code}: {line}"),
        None => say!("curl остановлен", "curl was stopped"),
    }
}

/// Прочитать страницу по https целиком (не больше 6 МБ). `who` — чей это сайт, для слов об ошибке.
/// Без --compressed: curl из Windows собран без zlib и на такой ключ отвечает ошибкой.
pub(crate) fn fetch(url: &str, who: &str) -> Result<String, String> {
    fetch_with(url, who, &[])
}

fn fetch_with(url: &str, who: &str, extra: &[&str]) -> Result<String, String> {
    let mut last = String::new();
    for revoke_best_effort in [false, true] {
        let out = curl_command(revoke_best_effort)
            .args(["--max-time", "25", "--max-filesize", "6000000"])
            .args(extra)
            .arg(url)
            .stdin(Stdio::null())
            .output()
            .map_err(|e| say!("не запустился curl: {e}", "curl did not start: {e}"))?;
        if out.status.success() {
            return Ok(String::from_utf8_lossy(&out.stdout).into_owned());
        }
        last = curl_error(who, out.status.code(), &out.stderr);
        if out.status.code() != Some(35) {
            break;
        }
    }
    Err(last)
}

/// Спросить GitHub о последнем выпуске.
pub fn latest() -> Result<Release, String> {
    match fetch_with(LATEST_API, "GitHub", &["-H", "Accept: application/vnd.github+json"]) {
        Ok(json) => parse_release(&json),
        Err(error) => fetch(LATEST_FILE, "GitHub").and_then(|json| parse_release(&json)).map_err(|_| error),
    }
}

/// Скачать установщик в `dir`, сверить размер и SHA-256. `progress` получает число скачанных байт.
pub fn download(release: &Release, dir: &Path, mut progress: impl FnMut(u64)) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| say!("не создать папку загрузки: {e}", "could not create the download folder: {e}"))?;
    // Старые установщики от прошлых обновлений больше не нужны.
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    let path = dir.join(&release.name);
    let part = dir.join(format!("{}.part", release.name));
    save(&release.url, &part, "GitHub", release.size, &mut |n| {
        progress(n);
        true
    })?;
    let checked = std::fs::read(&part).map_err(|e| say!("не прочитать скачанное: {e}", "could not read the download: {e}")).and_then(|bytes| verify(release, &bytes));
    if let Err(error) = checked {
        let _ = std::fs::remove_file(&part);
        return Err(error);
    }
    std::fs::rename(&part, &path).map_err(|e| say!("не переименовать установщик: {e}", "could not rename the installer: {e}"))?;
    Ok(path)
}

/// Скачать файл по https в `part`. `who` — чей это сайт, для слов об ошибке; `size` — сколько в файле байт.
/// `progress` получает, сколько уже есть, и отвечает, качать ли дальше.
/// Оборвалось — скачанное остаётся: и новая попытка, и загрузка в другой день продолжат с этого места.
pub(crate) fn save(url: &str, part: &Path, who: &str, size: u64, progress: &mut dyn FnMut(u64) -> bool) -> Result<(), String> {
    let got = || std::fs::metadata(part).map(|m| m.len()).unwrap_or(0);
    if got() > size {
        let _ = std::fs::remove_file(part);
    }
    // Сколько попыток подряд не прибавили ни байта.
    let mut idle = 0;
    let mut revoke_best_effort = false;
    while got() != size {
        let before = got();
        let mut child = curl_command(revoke_best_effort)
            // Медленная сеть — не повод бросать; тридцать секунд почти без единого байта — повод попробовать заново.
            .args(["--connect-timeout", "20", "--speed-limit", "1000", "--speed-time", "30", "-C", "-", "-o"])
            .arg(part)
            .arg(url)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| say!("не запустился curl: {e}", "curl did not start: {e}"))?;
        while child.try_wait().map_err(|e| format!("curl: {e}"))?.is_none() {
            if !progress(got()) {
                let _ = child.kill();
                let _ = child.wait();
                return Err(say!("загрузка остановлена", "the download was stopped"));
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        let out = child.wait_with_output().map_err(|e| format!("curl: {e}"))?;
        if out.status.success() {
            break;
        }
        idle = if got() > before { 0 } else { idle + 1 };
        match out.status.code() {
            Some(35) if !revoke_best_effort => revoke_best_effort = true,
            Some(18 | 22 | 28 | 52 | 56 | 92) if idle < 3 => std::thread::sleep(Duration::from_secs(idle * 2)),
            // Интернет пропал посреди загрузки: полминуты ждём, вдруг вернётся.
            Some(6 | 7) if before > 0 && idle < 6 => std::thread::sleep(Duration::from_secs(idle * 2)),
            code => return Err(curl_error(who, code, &out.stderr)),
        }
    }
    progress(got());
    Ok(())
}

/// Запустить установщик так же, как официальное обновление Tauri: /P — без вопросов, с полоской;
/// /UPDATE — не создавать заново ярлык на рабочем столе; /R — запустить Saar после установки.
/// Островок после этого должен сразу выйти: установщик заменяет его файл.
pub fn run_installer(path: &Path) -> Result<(), String> {
    Command::new(path)
        .args(["/P", "/UPDATE", "/R", "/ARGS"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| say!("не запустился установщик: {e}", "the installer did not start: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(tag: &str, name: &str, url: &str, size: u64, digest: Option<&str>) -> String {
        serde_json::json!({
            "tag_name": tag,
            "body": "Saar 0.22.0: обновление в одно нажатие\n\nУстановщик для Windows — файл, который заканчивается на setup.exe.",
            "assets": [
                { "name": "latest.json", "size": 10, "browser_download_url": "https://github.com/LGF5411/Saar/releases/download/v0.22.0/latest.json" },
                { "name": name, "size": size, "digest": digest, "browser_download_url": url }
            ]
        })
        .to_string()
    }

    #[test]
    fn versions_compare_as_numbers() {
        assert!(is_newer("0.22.0", "0.21.1"));
        assert!(is_newer("v0.10.0", "0.9.9"));
        assert!(is_newer("1.0.0", "0.99.99"));
        assert!(is_newer("0.21.1", "0.0.0"));
        assert!(!is_newer("0.21.1", "0.21.1"));
        assert!(!is_newer("0.21.0", "0.21.1"));
        assert!(!is_newer("garbage", "0.1.0"));
        assert!(!is_newer("0.22.0.1", "0.1.0"));
        assert!(is_newer("0.22", "0.21.9"));
    }

    #[test]
    fn release_is_parsed_and_checked() {
        let url = "https://github.com/LGF5411/Saar/releases/download/v0.22.0/Saar_0.22.0_x64-setup.exe";
        let digest = "sha256:BC83FF138DA64CE52CFD17044C92145EFA2E4E232F39DAFA87B0B9BAF3E3C520";
        let r = parse_release(&sample("v0.22.0", "Saar_0.22.0_x64-setup.exe", url, 2_115_741, Some(digest))).unwrap();
        assert_eq!(r.version, "0.22.0");
        assert_eq!(r.name, "Saar_0.22.0_x64-setup.exe");
        assert_eq!(r.size, 2_115_741);
        assert_eq!(r.sha256.as_deref(), Some("bc83ff138da64ce52cfd17044c92145efa2e4e232f39dafa87b0b9baf3e3c520"));
        assert_eq!(r.notes, "Saar 0.22.0: обновление в одно нажатие");
        // Без контрольной суммы выпуск годится, проверяется только размер.
        assert_eq!(parse_release(&sample("v0.22.0", "Saar_0.22.0_x64-setup.exe", url, 2_115_741, None)).unwrap().sha256, None);
    }

    #[test]
    fn foreign_or_odd_releases_are_refused() {
        let ok = "https://github.com/LGF5411/Saar/releases/download/v0.22.0/Saar_0.22.0_x64-setup.exe";
        assert!(parse_release(&sample("v0.22.0", "Saar_0.22.0_x64-setup.exe", "https://evil.example/Saar_0.22.0_x64-setup.exe", 2_000_000, None)).is_err());
        assert!(parse_release(&sample("v0.22.0", "Saar_0.22.0_x64-setup.exe", "http://github.com/LGF5411/Saar/releases/download/v0.22.0/x.exe", 2_000_000, None)).is_err());
        assert!(parse_release(&sample("v0.22.0", "Other_0.22.0_x64-setup.exe", ok, 2_000_000, None)).is_err());
        assert!(parse_release(&sample("v0.22.0", "Saar_0.22.0_x64-setup.exe", ok, 12, None)).is_err());
        assert!(parse_release(&sample("../../x", "Saar_0.22.0_x64-setup.exe", ok, 2_000_000, None)).is_err());
        assert!(parse_release("not json").is_err());
    }

    #[test]
    fn download_is_verified() {
        let bytes = b"abc".to_vec();
        assert_eq!(sha256_hex(&bytes), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        let mut r = Release { version: "0.22.0".into(), notes: String::new(), name: "x".into(), url: String::new(), size: 3, sha256: Some(sha256_hex(&bytes)) };
        assert!(verify(&r, &bytes).is_ok());
        assert!(verify(&r, b"abd").is_err());
        assert!(verify(&r, b"abcd").is_err());
        r.sha256 = None;
        assert!(verify(&r, b"abd").is_ok());
    }

    #[test]
    fn big_files_are_summed_without_reading_them_whole() {
        let path = std::env::temp_dir().join(format!("saar-sum-{}", std::process::id()));
        let bytes: Vec<u8> = (0..300_000u32).map(|i| (i * 7 % 251) as u8).collect();
        std::fs::write(&path, &bytes).unwrap();
        assert_eq!(sha256_file(&path).unwrap(), sha256_hex(&bytes));
        let _ = std::fs::remove_file(&path);
        assert!(sha256_file(&path).is_err());
    }

    #[test]
    fn notes_in_two_languages() {
        let body = "Saar 0.40.0: для друзей\n\n- раз\n\nIn English\n\nSaar 0.40.0: for friends\n\n- one";
        assert_eq!(own_notes(body, false).trim(), "Saar 0.40.0: для друзей\n\n- раз");
        assert_eq!(own_notes(body, true).trim(), "Saar 0.40.0: for friends\n\n- one");
        // Старый выпуск — только по-русски.
        assert_eq!(own_notes("Saar 0.39.0: места", false), "Saar 0.39.0: места");
        assert_eq!(own_notes("Saar 0.39.0: места", true), "");
    }

    #[test]
    fn notes_are_trimmed() {
        assert_eq!(clean_notes("Установщик для Windows — файл."), "");
        let long = "я".repeat(700);
        let cut = clean_notes(&long);
        assert_eq!(cut.chars().count(), 601);
        assert!(cut.ends_with('…'));
    }
}

/// Настоящая сеть: `cargo test live -- --ignored --nocapture` — спросить GitHub и скачать последний установщик.
#[cfg(test)]
mod live {
    use super::*;

    #[test]
    #[ignore]
    fn live_latest_and_download() {
        let release = latest().expect("GitHub ответил");
        println!("latest {} size={} sha256={:?} notes={:?}", release.version, release.size, release.sha256, release.notes);
        let dir = std::env::temp_dir().join("saar-update-live-test");
        let mut calls = 0;
        let path = download(&release, &dir, |_| calls += 1).expect("скачалось и сошлось");
        println!("downloaded {} progress calls={calls}", path.display());
        assert_eq!(std::fs::metadata(&path).unwrap().len(), release.size);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
