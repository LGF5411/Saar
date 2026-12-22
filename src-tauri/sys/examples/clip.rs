//! Буфер обмена под нагрузкой (только Windows): один поток кладёт, другой тут же читает, как это делает островок.
//! cargo run --example clip [сколько раз]. Печатает, сколько раз положить не вышло.

#[cfg(windows)]
fn main() {
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
    let times: u32 = std::env::args().nth(1).and_then(|n| n.parse().ok()).unwrap_or(300);
    let shot = saar_sys::Shot { w: 1920, h: 1080, rgba: vec![200; 1920 * 1080 * 4] };
    let (stop, seen) = (AtomicBool::new(false), AtomicU32::new(0));
    let (mut images, mut texts, mut longest) = (0, 0, 0);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            let mut last = 0;
            while !stop.load(Relaxed) {
                let seq = saar_sys::clipboard_seq();
                if seq != last && saar_sys::clipboard_ready() {
                    last = seq;
                    if saar_sys::clipboard_text().is_some() || saar_sys::clipboard_image().is_some() {
                        seen.fetch_add(1, Relaxed);
                    }
                }
            }
        });
        for i in 0..times {
            let start = std::time::Instant::now();
            images += u32::from(!saar_sys::set_clipboard_image(&shot));
            longest = longest.max(start.elapsed().as_millis());
            texts += u32::from(!saar_sys::set_clipboard_text(&format!("строка {i}")));
        }
        stop.store(true, Relaxed);
    });
    let last = saar_sys::clipboard_text().unwrap_or_default();
    println!("клали {times}: картинка не легла {images}, текст не лёг {texts}, прочитано {}, самое долгое {longest} мс, в конце «{last}»", seen.load(Relaxed));
}

#[cfg(not(windows))]
fn main() {}
