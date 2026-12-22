//! Посмотреть глазами, что увидит распознаватель: `cargo run --release --example look -- <папка с png> <куда>`.
use saar_sys::look::{looked, Look};
use saar_sys::Shot;

fn load(path: &std::path::Path) -> Shot {
    let mut reader = png::Decoder::new(std::fs::File::open(path).unwrap()).read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).unwrap();
    let rgba = match info.color_type {
        png::ColorType::Rgb => buf[..info.buffer_size()].chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
        png::ColorType::Rgba => buf[..info.buffer_size()].to_vec(),
        other => panic!("{other:?}"),
    };
    Shot { w: info.width, h: info.height, rgba }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let (from, to) = (args.next().unwrap(), args.next().unwrap());
    std::fs::create_dir_all(&to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().flatten() {
        let path = entry.path();
        if path.extension().is_some_and(|e| e == "png") {
            let shot = load(&path);
            let t = std::time::Instant::now();
            let seen = looked(&shot, Look::Light(5));
            let ms = t.elapsed().as_secs_f32() * 1000.0;
            let name = path.file_stem().unwrap().to_string_lossy().to_string();
            println!("{name} {}x{} {ms:.1} мс", shot.w, shot.h);
            std::fs::write(format!("{to}/{name}.png"), seen.png().unwrap()).unwrap();
        }
    }
}
