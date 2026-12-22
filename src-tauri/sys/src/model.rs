//! Переводчик на самом ПК: файлы модели Mozilla — той же, что переводит страницы в Firefox (лицензия MPL-2.0).
//! Скачиваются один раз и только по нажатию, лежат в папке данных Saar; сам текст никуда не отправляется.
//! Берём их из выпуска words-1 в репозитории Saar (его собирает .github/workflows/words.yml с официального склада Mozilla):
//! сервер Mozilla — для Firefox, гонять с него чужие программы нехорошо.
//! Размер и SHA-256 закреплены здесь: другой файл под тем же названием не подойдёт.
use crate::update::{save, sha256_hex};
use std::path::Path;

pub struct Piece {
    pub name: &'static str,
    pub size: u64,
    pub sha256: &'static str,
}

pub struct Model {
    /// С какого языка на какой: «enru».
    pub pair: &'static str,
    /// Сама модель и словарь к ней — сжатые, как их хранит Mozilla.
    pub files: [Piece; 2],
}

pub const EN_RU: Model = Model {
    pair: "enru",
    files: [
        Piece { name: "model.enru.intgemm.alphas.bin.gz", size: 30_698_731, sha256: "3c6e3ffd275c96a220ae28ddb55b8c2b86b44ffecc1eeb6c8195c1536de4ac74" },
        Piece { name: "vocab.enru.spm.gz", size: 419_005, sha256: "07ed9055319f2adc50a16bc7e636fe1547ab745eb986e40b6384956dc1fc6cfd" },
    ],
};

const FROM: &str = "https://github.com/LGF5411/Saar/releases/download/words-1/";

impl Model {
    pub fn size(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }

    /// Всё ли на месте (по размеру; сумма сверяется при загрузке и при чтении).
    pub fn ready(&self, dir: &Path) -> bool {
        self.files.iter().all(|f| std::fs::metadata(dir.join(f.name)).is_ok_and(|m| m.len() == f.size))
    }

    /// Скачать, чего не хватает. `progress` получает, сколько байт из общего размера уже есть.
    pub fn download(&self, dir: &Path, progress: impl FnMut(u64)) -> Result<(), String> {
        self.download_from(FROM, dir, progress)
    }

    fn download_from(&self, from: &str, dir: &Path, mut progress: impl FnMut(u64)) -> Result<(), String> {
        std::fs::create_dir_all(dir).map_err(|e| crate::say!("не создать папку для словаря: {e}", "could not create a folder for the dictionary: {e}"))?;
        let mut done = 0;
        for f in &self.files {
            let path = dir.join(f.name);
            if !matches!(read(&path, f), Ok(_)) {
                let part = dir.join(format!("{}.part", f.name));
                save(&format!("{from}{}", f.name), &part, "GitHub", &mut |n| progress(done + n.min(f.size)))?;
                if let Err(error) = read(&part, f) {
                    let _ = std::fs::remove_file(&part);
                    return Err(error);
                }
                std::fs::rename(&part, &path).map_err(|e| crate::say!("не переименовать словарь: {e}", "could not rename the dictionary: {e}"))?;
            }
            done += f.size;
            progress(done);
        }
        Ok(())
    }

    /// Один из двух файлов целиком — для движка. Испорченный на диске не отдаём.
    pub fn piece(&self, dir: &Path, index: usize) -> Result<Vec<u8>, String> {
        let f = self.files.get(index).ok_or_else(|| crate::say!("нет такого файла", "no such file"))?;
        read(&dir.join(f.name), f)
    }

    /// Убрать скачанное.
    pub fn remove(&self, dir: &Path) {
        for f in &self.files {
            let _ = std::fs::remove_file(dir.join(f.name));
            let _ = std::fs::remove_file(dir.join(format!("{}.part", f.name)));
        }
    }
}

fn read(path: &Path, f: &Piece) -> Result<Vec<u8>, String> {
    let bytes = std::fs::read(path).map_err(|e| crate::say!("не прочитать словарь: {e}", "could not read the dictionary: {e}"))?;
    if bytes.len() as u64 != f.size {
        return Err(crate::say!("в словаре {} байт вместо {}", "the dictionary has {} bytes instead of {}", bytes.len(), f.size));
    }
    if sha256_hex(&bytes) != f.sha256 {
        return Err(crate::say!("контрольная сумма словаря не совпала — файл повреждён", "the dictionary checksum does not match, the file is damaged"));
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SMALL: Model = Model {
        pair: "test",
        files: [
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
        assert!(!SMALL.ready(&dir), "словаря ещё нет");
        std::fs::write(dir.join("b.gz"), "wor1d").unwrap();
        assert!(SMALL.ready(&dir));
        assert_eq!(SMALL.piece(&dir, 0).unwrap(), b"hello");
        assert!(SMALL.piece(&dir, 1).unwrap_err().contains("контрольная сумма"), "размер тот же, а файл другой");
        assert!(SMALL.piece(&dir, 2).is_err());
        std::fs::write(dir.join("b.gz"), "world").unwrap();
        // Всё уже есть — качать нечего, даже если сервера нет.
        let mut seen = Vec::new();
        SMALL.download_from("https://127.0.0.1:9/", &dir, |n| seen.push(n)).unwrap();
        assert_eq!(seen, [5, 10]);
        SMALL.remove(&dir);
        assert!(!SMALL.ready(&dir));
        assert!(SMALL.download_from("https://127.0.0.1:9/", &dir, |_| ()).is_err());
        assert!(std::fs::read_dir(&dir).unwrap().next().is_none(), "недокачанного не остаётся");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn real_model_is_pinned() {
        assert_eq!(EN_RU.pair, "enru");
        assert_eq!(EN_RU.size(), 31_117_736);
        assert!(EN_RU.files.iter().all(|f| f.sha256.len() == 64 && f.name.contains(EN_RU.pair)));
    }
}
