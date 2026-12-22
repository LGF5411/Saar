//! На каком языке говорит Saar: русский или английский. Решается один раз, при запуске.
//! Страницы островка переводит словарь (lang/en.json → src/en), а то немногое, что пишет сама программа, —
//! меню в трее, ошибки, названия мест, — переведено прямо на месте: say!("Диск {}", "Drive {}", буква).
use std::sync::atomic::{AtomicBool, Ordering};

static ENGLISH: AtomicBool = AtomicBool::new(false);

pub fn speak_english(on: bool) {
    ENGLISH.store(on, Ordering::Relaxed);
}

pub fn english() -> bool {
    ENGLISH.load(Ordering::Relaxed)
}

/// Готовая надпись на языке Saar.
pub fn either(ru: &'static str, en: &'static str) -> &'static str {
    if english() { en } else { ru }
}

/// Язык по языку самой Windows (LANGID, младшие 10 бит): русский, украинский, белорусский, казахский — русский, остальным — английский.
pub fn fits(windows: u16) -> &'static str {
    if matches!(windows & 0x3ff, 0x19 | 0x22 | 0x23 | 0x3f) { "ru" } else { "en" }
}

/// Надпись с подстановками, как в format!, на языке Saar.
#[macro_export]
macro_rules! say {
    ($ru:literal, $en:literal $(, $arg:expr)* $(,)?) => {
        if $crate::lang::english() { format!($en $(, $arg)*) } else { format!($ru $(, $arg)*) }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_of_windows() {
        // ru-RU, ru-MD, uk-UA, be-BY, kk-KZ
        assert_eq!([0x0419, 0x0819, 0x0422, 0x0423, 0x043f].map(fits), ["ru"; 5]);
        // en-US, en-GB, de-DE, et-EE, pl-PL, не узнали
        assert_eq!([0x0409, 0x0809, 0x0407, 0x0425, 0x0415, 0].map(fits), ["en"; 6]);
    }

    #[test]
    fn russian_until_told_otherwise() {
        let code = 5;
        assert_eq!(say!("Диск {}", "Drive {}", 'C'), "Диск C");
        assert_eq!(say!("код {code:X}", "code {code:X}"), "код 5");
        assert_eq!(either("Загрузки", "Downloads"), "Загрузки");
    }
}
