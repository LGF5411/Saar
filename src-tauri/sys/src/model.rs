//! Модели, которые работают на самом ПК: скачиваются один раз и только по нажатию, лежат в папке данных Saar; ни текст, ни звук
//! никуда не отправляются. Берём их из своих выпусков в репозитории Saar (их собирают words.yml и voice.yml с официальных складов):
//! сервер Mozilla — для Firefox, гонять с него чужие программы нехорошо.
//! Размер и SHA-256 закреплены здесь: другой файл под тем же названием не подойдёт.
use crate::update::{save, sha256_file, sha256_hex};
use std::path::{Path, PathBuf};

pub struct Piece {
    pub name: &'static str,
    pub size: u64,
    pub sha256: &'static str,
}

pub struct Model {
    /// Выпуск, в котором лежат файлы.
    pub from: &'static str,
    pub files: &'static [Piece],
}

/// Переводчик с английского: модель Mozilla, та же, что переводит страницы в Firefox (лицензия MPL-2.0), и словарь к ней — сжатые,
/// как их хранит Mozilla.
pub const EN_RU: Model = Model {
    from: "https://github.com/LGF5411/Saar/releases/download/words-1/",
    files: &[
        Piece { name: "model.enru.intgemm.alphas.bin.gz", size: 30_698_731, sha256: "3c6e3ffd275c96a220ae28ddb55b8c2b86b44ffecc1eeb6c8195c1536de4ac74" },
        Piece { name: "vocab.enru.spm.gz", size: 419_005, sha256: "07ed9055319f2adc50a16bc7e636fe1547ab745eb986e40b6384956dc1fc6cfd" },
    ],
};

/// Переводчик на английский (0.48): две модели Mozilla, с русского (файлы 0 и 1) и с украинского (2 и 3).
pub const TO_EN: Model = Model {
    from: "https://github.com/LGF5411/Saar/releases/download/words-2/",
    files: &[
        Piece { name: "model.ruen.intgemm.alphas.bin.gz", size: 22_805_722, sha256: "1dc70ffc7dce84d46ad13b8c1908c46f0dfbf4e2ed1daaffb8b8b04315e00aa3" },
        Piece { name: "vocab.ruen.spm.gz", size: 441_622, sha256: "20f7d8032b12a7c1bba99784fca60ccf1d49e782f3cad8791e8cf0c2063b334c" },
        Piece { name: "model.uken.intgemm.alphas.bin.gz", size: 12_677_432, sha256: "7cbdd1d664b22e757320ba47f79c7f658d3a581383e1f73868fce83b3fcad3d1" },
        Piece { name: "vocab.uken.spm.gz", size: 415_266, sha256: "7dbbba94effd24a118ade251686c0cea991217c29123362b36f56ea5f2de6362" },
    ],
};

impl Model {
    pub fn size(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }

    /// Всё ли на месте (по размеру; сумма сверяется при загрузке и при чтении).
    pub fn ready(&self, dir: &Path) -> bool {
        self.files.iter().all(|f| std::fs::metadata(dir.join(f.name)).is_ok_and(|m| m.len() == f.size))
    }

    /// Скачать, чего не хватает. `progress` получает, сколько байт из общего размера уже есть, и отвечает, качать ли дальше.
    /// Прервали или пропал интернет — в следующий раз загрузка продолжится с того же места.
    pub fn download(&self, dir: &Path, progress: impl FnMut(u64) -> bool) -> Result<(), String> {
        self.download_from(self.from, dir, progress)
    }

    fn download_from(&self, from: &str, dir: &Path, mut progress: impl FnMut(u64) -> bool) -> Result<(), String> {
        std::fs::create_dir_all(dir).map_err(|e| crate::say!("не создать папку: {e}", "could not create a folder: {e}"))?;
        let mut done = 0;
        for f in self.files {
            let path = dir.join(f.name);
            if check(&path, f).is_err() {
                let part = dir.join(format!("{}.part", f.name));
                // Начало могло остаться от прежней версии модели — тогда один раз качаем с нуля.
                let mut old = part.exists();
                loop {
                    save(&format!("{from}{}", f.name), &part, "GitHub", f.size, &mut |n| progress(done + n))?;
                    let Err(error) = check(&part, f) else { break };
                    let _ = std::fs::remove_file(&part);
                    if !std::mem::take(&mut old) {
                        return Err(error);
                    }
                }
                std::fs::rename(&part, &path).map_err(|e| crate::say!("не переименовать файл: {e}", "could not rename the file: {e}"))?;
            }
            done += f.size;
            progress(done);
        }
        Ok(())
    }

    /// Один из файлов целиком — для движка. Испорченный на диске не отдаём.
    pub fn piece(&self, dir: &Path, index: usize) -> Result<Vec<u8>, String> {
        let f = self.files.get(index).ok_or_else(|| crate::say!("нет такого файла", "no such file"))?;
        let bytes = std::fs::read(dir.join(f.name)).map_err(unread)?;
        fits(f, bytes.len() as u64, || Ok(sha256_hex(&bytes)))?;
        Ok(bytes)
    }

    /// Где лежит файл — если он тот самый.
    pub fn checked(&self, dir: &Path, index: usize) -> Result<PathBuf, String> {
        let f = self.files.get(index).ok_or_else(|| crate::say!("нет такого файла", "no such file"))?;
        let path = dir.join(f.name);
        check(&path, f).map(|()| path)
    }

    /// Убрать скачанное.
    pub fn remove(&self, dir: &Path) {
        for f in self.files {
            let _ = std::fs::remove_file(dir.join(f.name));
            let _ = std::fs::remove_file(dir.join(format!("{}.part", f.name)));
        }
    }
}

fn unread(e: std::io::Error) -> String {
    crate::say!("не прочитать файл: {e}", "could not read the file: {e}")
}

fn check(path: &Path, f: &Piece) -> Result<(), String> {
    let size = std::fs::metadata(path).map_err(unread)?.len();
    fits(f, size, || sha256_file(path).map_err(unread))
}

fn fits(f: &Piece, size: u64, sha256: impl FnOnce() -> Result<String, String>) -> Result<(), String> {
    if size != f.size {
        return Err(crate::say!("в файле {size} байт вместо {}", "the file has {size} bytes instead of {}", f.size));
    }
    if sha256()? != f.sha256 {
        return Err(crate::say!("контрольная сумма не совпала — файл повреждён", "the checksum does not match, the file is damaged"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SMALL: Model = Model {
        from: "https://127.0.0.1:9/",
        files: &[
            Piece { name: "a.gz", size: 5, sha256: "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824" }, // hello
            Piece { name: "b.gz", size: 5, sha256: "486ea46224d1bb4fb680f34f7c9ad96a8f24ec88be73ea8e5a6c65260e9cb8a7" }, // world
        ],
    };

    #[test]
    fn only_the_pinned_files_fit() {
        let dir = std::env::temp_dir().join(format!("saar-model-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert!(!SMALL.ready(&dir));
        std::fs::write(dir.join("a.gz"), "hello").unwrap();
        assert!(!SMALL.ready(&dir), "второго файла ещё нет");
        std::fs::write(dir.join("b.gz"), "wor1d").unwrap();
        assert!(SMALL.ready(&dir));
        assert_eq!(SMALL.piece(&dir, 0).unwrap(), b"hello");
        assert!(SMALL.piece(&dir, 1).unwrap_err().contains("контрольная сумма"), "размер тот же, а файл другой");
        assert!(SMALL.piece(&dir, 2).is_err());
        assert_eq!(SMALL.checked(&dir, 0).unwrap(), dir.join("a.gz"));
        assert!(SMALL.checked(&dir, 1).is_err());
        std::fs::write(dir.join("b.gz"), "world").unwrap();
        // Всё уже есть — качать нечего, даже если сервера нет.
        let mut seen = Vec::new();
        SMALL.download(&dir, |n| { seen.push(n); true }).unwrap();
        assert_eq!(seen, [5, 10]);
        SMALL.remove(&dir);
        assert!(!SMALL.ready(&dir));
        assert!(SMALL.download(&dir, |_| true).is_err());
        assert!(std::fs::read_dir(&dir).unwrap().next().is_none(), "недокачанного не остаётся");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn real_models_are_pinned() {
        assert_eq!(EN_RU.size(), 31_117_736);
        assert_eq!(TO_EN.size(), 36_340_042);
        assert!(crate::voice::EARS.size() > 490_000_000);
        for f in EN_RU.files.iter().chain(TO_EN.files).chain(crate::voice::EARS.files) {
            assert!(f.sha256.len() == 64 && f.sha256.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()), "{}", f.name);
        }
    }
}
