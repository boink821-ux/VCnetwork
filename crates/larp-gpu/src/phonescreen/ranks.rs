//! His respect: what he is called now, all the ranks with their marks, and how
//! it works. Olive and gold, as the marks are. Logical phone units (320 wide),
//! as network.rs; on the computer the same parts side by side.
use super::{Canvas, SANS};

/// The marks: eight pictures of 64 by 64, red, green, blue, alpha (also on the
/// bar: phonemod-gpu respectbar.rs).
const MARKS: &[u8] = include_bytes!("../../../phonemod-gpu/src/phonescreen/ranks.rgba");
const SIDE: usize = 64;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rank {
    pub name: String,
    pub from: String,
    pub brings: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ranks {
    pub title: String,
    pub name: String,
    pub percent: u32,
    pub said: String,
    pub next: String,
    /// His own among `all`.
    pub at: usize,
    pub all: Vec<Rank>,
    pub how: [[String; 2]; 3],
    pub hints: [String; 2],
}

const NIGHT: u32 = 0x16190f;
const PANEL: u32 = 0x23271a;
const FACE: u32 = 0x373c2b;
const EDGE: u32 = 0x4b5139;
const GOLD: u32 = 0xffc94a;
const WHITE: u32 = 0xf4f4ea;
const SOFT: u32 = 0xb0b59c;
/// What he has not got yet.
const DIM: u32 = 0x838872;

/// A mark `side` wide, each pixel the middle of what it covers.
fn mark(c: &mut Canvas, rank: usize, x: f32, y: f32, side: f32, cover: f32) {
    let Some(of) = MARKS.get(rank * SIDE * SIDE * 4..(rank + 1) * SIDE * SIDE * 4) else { return };
    let (x0, y0, n) = (c.px(x), c.px(y), c.px(side).max(1));
    const S: i32 = 4;
    for v in 0..n {
        for u in 0..n {
            let mut sum = [0.0f32; 4];
            for i in 0..S * S {
                let at = |p: i32, q: i32| (((p * S + q) * 2 + 1) as usize * SIDE / (2 * S * n) as usize).min(SIDE - 1);
                let p = &of[(at(v, i / S) * SIDE + at(u, i % S)) * 4..][..4];
                let a = f32::from(p[3]) / 255.0;
                (0..3).for_each(|k| sum[k] += f32::from(p[k]) * a);
                sum[3] += a;
            }
            if sum[3] > 0.0 {
                let rgb = (0..3).fold(0, |all, k| all << 8 | (sum[k] / sum[3]) as u32);
                c.blend(x0 + u, y0 + v, rgb, cover * sum[3] / (S * S) as f32);
            }
        }
    }
}

/// His own, large; everything `k` times the phone's size.
fn his(c: &mut Canvas, r: &Ranks, [x, y, w]: [f32; 3], k: f32) {
    c.block(x, y, w, 104. * k, 8. * k, PANEL);
    c.block(x + 12. * k, y + 14. * k, 76. * k, 76. * k, 38. * k, EDGE);
    c.block(x + 14. * k, y + 16. * k, 72. * k, 72. * k, 36. * k, FACE);
    mark(c, r.at, x + 20. * k, y + 22. * k, 60. * k, 1.);
    let (tx, tw) = (x + 102. * k, w - 116. * k);
    c.print(tx, y + 13. * k, tw, 23. * k, 700, WHITE, &r.name, 0);
    c.print(tx, y + 42. * k, tw, 13. * k, 600, GOLD, &r.said, 0);
    c.block(tx, y + 62. * k, tw, 8. * k, 4. * k, EDGE);
    if r.percent > 0 {
        c.block(tx, y + 62. * k, (tw * r.percent.min(100) as f32 / 100.).max(8. * k), 8. * k, 4. * k, GOLD);
    }
    c.print(tx, y + 77. * k, tw, 12. * k, 600, SOFT, &r.next, 0);
}

fn list(c: &mut Canvas, r: &Ranks, [x, y, w]: [f32; 3], k: f32) {
    for (i, one) in r.all.iter().enumerate() {
        let y = y + i as f32 * 35. * k;
        let (on, got) = (i == r.at, i <= r.at);
        if on {
            c.block(x, y, w, 32. * k, 6. * k, GOLD);
        }
        let e = if on { 1.5 * k } else { 0. };
        c.block(x + e, y + e, w - 2. * e, 32. * k - 2. * e, 5. * k, PANEL);
        mark(c, i, x + 8. * k, y + 3. * k, 26. * k, if got { 1. } else { 0.45 });
        c.print(x + 42. * k, y + 8. * k, 90. * k, 13.5 * k, 700, if got { WHITE } else { DIM }, &one.name, 0);
        c.print(x + 164. * k, y + 9. * k, 40. * k, 12. * k, 700, if got { GOLD } else { DIM }, &one.from, 2);
        c.print(x + w - 10. * k, y + 9.5 * k, w - 178. * k, 11. * k, 600, if got { SOFT } else { DIM }, &one.brings, 2);
    }
}

fn how(c: &mut Canvas, r: &Ranks, [x, mut y, w]: [f32; 3], k: f32) {
    for [name, text] in &r.how {
        c.print(x, y, 76. * k, 12. * k, 700, GOLD, name, 0);
        let lines = c.wrap_px(text, c.px(w - 80. * k), SANS, 12. * k);
        for l in lines.iter().take(3) {
            c.print(x + 76. * k, y, w - 74. * k, 12. * k, 600, SOFT, l, 0);
            y += 15.5 * k;
        }
        y += 5. * k;
    }
}

pub(super) fn paint(c: &mut Canvas, r: &Ranks) {
    c.block(0., 0., 320., 640., 0., NIGHT);
    c.print(16., 18., 288., 21., 700, WHITE, &r.title, 0);
    his(c, r, [13., 50., 294.], 1.);
    list(c, r, [13., 164., 294.], 1.);
    how(c, r, [16., 452., 290.], 1.);
    c.print(304., 612., 90., 13., 600, DIM, &r.hints[1], 2);
}

/// In its window on the computer's screen (desk.rs).
pub(super) fn desk(c: &mut Canvas, r: &Ranks, area: super::desk::Area) {
    let [x, y, w, _] = area;
    super::desk::sheet(c, area, NIGHT);
    let left = 620.;
    his(c, r, [x + 30., y + 34., left], 2.);
    how(c, r, [x + 36., y + 290., left - 12.], 2.);
    list(c, r, [x + left + 60., y + 34., w - left - 90.], 2.7);
}
