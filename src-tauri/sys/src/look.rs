//! Как подготовить снимок к распознаванию: нужный размер и буквы отдельно от пёстрой картинки под ними.
//! Субтитры лежат поверх фильма, реплики — поверх игры; распознаватель принимает края фона за буквы.
//! Буква — тонкая светлая (или тёмная) черта на другом фоне: «шляпа» (снимок минус он же без тонких деталей) оставляет только её.
use crate::Shot;

/// Каким показать снимок распознавателю.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// Как есть.
    Plain,
    /// Только тонкие светлые черты: белые и жёлтые буквы поверх видео. Число — радиус: черты толще 2r+1 — уже фон.
    Light(u8),
    /// Только тонкие тёмные черты: чёрные буквы поверх картинки.
    Dark(u8),
}

/// Светлая страница: буквы на ней тёмные, а не светлые, как в фильме или игре.
pub fn bright(shot: &Shot) -> bool {
    let (sum, n) = shot.rgba.chunks_exact(4).step_by(7).fold((0u64, 0u64), |(sum, n), p| (sum + u64::from(p[1]), n + 1));
    sum > 185 * n
}

struct Gray {
    w: usize,
    h: usize,
    px: Vec<u8>,
}

/// Для светлых букв берём меньшее из красного и зелёного: белый и жёлтый остаются яркими, а красное, зелёное и синее под ними гаснет.
/// Для тёмных — наоборот, самый яркий цвет: чёрный остаётся чёрным, всё цветное светлеет.
fn gray(shot: &Shot, dark: bool) -> Gray {
    let px = shot.rgba.chunks_exact(4).map(|p| if dark { p[0].max(p[1]).max(p[2]) } else { p[0].min(p[1]) }).collect();
    Gray { w: shot.w as usize, h: shot.h as usize, px }
}

/// Самое маленькое (или большое) значение в окне 2r+1 вдоль строки — за одно и то же время при любом r.
fn slide(line: &[u8], r: usize, most: bool, out: &mut [u8]) {
    let n = line.len();
    let better = |a: u8, b: u8| if most { a >= b } else { a <= b };
    let mut queue: std::collections::VecDeque<usize> = std::collections::VecDeque::with_capacity(2 * r + 2);
    for i in 0..n + r {
        if i < n {
            while queue.back().is_some_and(|b| better(line[i], line[*b])) {
                queue.pop_back();
            }
            queue.push_back(i);
        }
        if i >= r {
            let at = i - r;
            while queue.front().is_some_and(|f| *f + r < at) {
                queue.pop_front();
            }
            out[at] = line[queue[0]];
        }
    }
}

/// То же в квадрате: по строкам, потом по столбцам.
fn spread(g: &Gray, r: usize, most: bool) -> Gray {
    let mut across = vec![0u8; g.px.len()];
    for (from, to) in g.px.chunks_exact(g.w).zip(across.chunks_exact_mut(g.w)) {
        slide(from, r, most, to);
    }
    let mut px = vec![0u8; g.px.len()];
    let (mut column, mut done) = (vec![0u8; g.h], vec![0u8; g.h]);
    for x in 0..g.w {
        for y in 0..g.h {
            column[y] = across[y * g.w + x];
        }
        slide(&column, r, most, &mut done);
        for y in 0..g.h {
            px[y * g.w + x] = done[y];
        }
    }
    Gray { w: g.w, h: g.h, px }
}

/// Тонкие черты чёрным по белому, контраст — на полную.
fn strokes(shot: &Shot, r: u8, dark: bool) -> Gray {
    let g = gray(shot, dark);
    let r = r as usize;
    let without = spread(&spread(&g, r, dark), r, !dark);
    let mut px: Vec<u8> = g.px.iter().zip(&without.px).map(|(a, b)| if dark { b.saturating_sub(*a) } else { a.saturating_sub(*b) }).collect();
    let mut count = [0usize; 256];
    px.iter().for_each(|v| count[*v as usize] += 1);
    // Самое яркое — буквы; полпроцента самых ярких точек — это уже они, даже если реплика короткая.
    let mut left = (px.len() / 200).max(1);
    let mut top = 255;
    while top > 48 && count[top] < left {
        left -= count[top];
        top -= 1;
    }
    // Слабее четверти яркости букв — рябь видео: в белое.
    let low = top / 4;
    px.iter_mut().for_each(|v| *v = 255 - ((*v as usize).saturating_sub(low) * 255 / (top - low)).min(255) as u8);
    Gray { w: g.w, h: g.h, px }
}

fn shot_of(g: Gray) -> Shot {
    Shot { w: g.w as u32, h: g.h as u32, rgba: g.px.iter().flat_map(|v| [*v, *v, *v, 255]).collect() }
}

/// Изменить размер плавно (не «кубиками»), с белым или своим краем не возимся: буквы у самого края и так режутся рамкой.
pub fn resized(shot: &Shot, k: f32) -> Shot {
    let (w, h) = ((shot.w as f32 * k).round().max(1.0) as usize, (shot.h as f32 * k).round().max(1.0) as usize);
    let (sw, sh) = (shot.w as usize, shot.h as usize);
    // Где брать точку: номер левой соседки и доля правой, из 256.
    let along = |n: usize, from: usize| -> Vec<(usize, usize, u32)> {
        (0..n)
            .map(|i| {
                let at = ((i as f32 + 0.5) / k - 0.5).clamp(0.0, from as f32 - 1.0);
                let a = at as usize;
                (a, (a + 1).min(from - 1), ((at - a as f32) * 256.0) as u32)
            })
            .collect()
    };
    let (xs, ys) = (along(w, sw), along(h, sh));
    let mut rgba = Vec::with_capacity(w * h * 4);
    for (y0, y1, fy) in &ys {
        let (a, b) = (&shot.rgba[y0 * sw * 4..(y0 + 1) * sw * 4], &shot.rgba[y1 * sw * 4..(y1 + 1) * sw * 4]);
        for (x0, x1, fx) in &xs {
            for c in 0..4 {
                let up = a[x0 * 4 + c] as u32 * (256 - fx) + a[x1 * 4 + c] as u32 * fx;
                let down = b[x0 * 4 + c] as u32 * (256 - fx) + b[x1 * 4 + c] as u32 * fx;
                rgba.push(((up * (256 - fy) + down * fy) >> 16) as u8);
            }
        }
    }
    Shot { w: w as u32, h: h as u32, rgba }
}

pub fn looked(shot: &Shot, look: Look) -> Shot {
    match look {
        Look::Plain => Shot { w: shot.w, h: shot.h, rgba: shot.rgba.clone() },
        Look::Light(r) => shot_of(strokes(shot, r, false)),
        Look::Dark(r) => shot_of(strokes(shot, r, true)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sliding_window() {
        let line = [5, 1, 4, 9, 2, 6, 7, 3];
        for r in 0..5usize {
            for most in [false, true] {
                let mut out = [0u8; 8];
                slide(&line, r, most, &mut out);
                for i in 0..8usize {
                    let near = &line[i.saturating_sub(r)..(i + r + 1).min(8)];
                    let want = if most { near.iter().max() } else { near.iter().min() };
                    assert_eq!(Some(&out[i]), want, "r={r} most={most} i={i}");
                }
            }
        }
    }
}
