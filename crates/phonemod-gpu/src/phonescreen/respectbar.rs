//! His respect as one more bar under the game's own at the top left (the owner,
//! 2027-01-01: "it will go under the purple bar on the top left"; picture
//! notes/respect/Respect bar on screen.png), the rank's mark in its circle.
//! Measures are at 1080p, taken from the owner's screenshot.

use super::pill::{Paint, packed};

/// The middle of the circle from the picture's left and top.
pub const MIDDLE: (f32, f32) = (14.0, 14.0);
/// From one of the game's bars to the next.
pub const NEXT: f32 = 30.0;
const W: f32 = 174.0;
const H: f32 = 28.0;
/// Where the bar begins and ends, from the circle's middle.
const BAR: (f32, f32) = (18.0, 156.0);

const GOLD: u32 = 0xffc94a;
const FACE: u32 = 0x3a3a3a;
const RIM: u32 = 0x1d1b30;

/// The ranks' marks as the US Army has them, drawn for the mod (the owner:
/// "more like realistic military ranks"; notes/respect/ins.mjs): eight pictures
/// of 64 by 64, red, green, blue, alpha.
const MARKS: &[u8] = include_bytes!("ranks.rgba");
const SIDE: usize = 64;
pub const RANKS: usize = MARKS.len() / (SIDE * SIDE * 4);
/// How wide one is in the circle.
const WIDE: f32 = 21.5;

/// A mark's picture, made small: each pixel the middle of what it covers.
fn mark(p: &mut Paint, rank: usize, (cx, cy): (f32, f32), wide: f32) {
    let of = &MARKS[rank.min(RANKS - 1) * SIDE * SIDE * 4..][..SIDE * SIDE * 4];
    let step = SIDE as f32 / wide;
    let (x0, y0) = (cx - wide / 2.0, cy - wide / 2.0);
    for y in y0.floor() as i32..=(y0 + wide).ceil() as i32 {
        for x in x0.floor() as i32..=(x0 + wide).ceil() as i32 {
            let mut sum = [0.0f32; 4];
            for i in 0..64 {
                let u = (x as f32 + ((i % 8) as f32 + 0.5) / 8.0 - x0) * step;
                let v = (y as f32 + ((i / 8) as f32 + 0.5) / 8.0 - y0) * step;
                if u < 0.0 || v < 0.0 || u >= SIDE as f32 || v >= SIDE as f32 {
                    continue;
                }
                let c = &of[(v as usize * SIDE + u as usize) * 4..][..4];
                let a = f32::from(c[3]) / 255.0;
                (0..3).for_each(|n| sum[n] += f32::from(c[n]) * a);
                sum[3] += a;
            }
            if sum[3] > 0.0 {
                let rgb = (0..3).fold(0, |all, n| all << 8 | (sum[n] / sum[3]).round() as u32);
                p.over(x, y, rgb, sum[3] / 64.0);
            }
        }
    }
}

/// The bar for `percent` of it, for a screen `screen` pixels high; as `pill`'s.
pub fn respect_bar(rank: usize, percent: u32, screen: i32) -> (i32, i32, Vec<u32>) {
    let k = (screen as f32 / 1080.0).clamp(0.6, 3.0);
    let (w, h) = ((W * k).round() as i32, (H * k).round() as i32);
    let mut p = Paint { w, h, px: vec![[0.0; 4]; (w * h) as usize] };
    let (cx, cy) = (MIDDLE.0 * k, MIDDLE.1 * k);
    let disc = |r: f32| [cx - r * k, cy - r * k, cx + r * k, cy + r * k];
    p.boxed(disc(12.9), 12.9 * k, RIM, 1.0, None);
    p.boxed(disc(11.9), 11.9 * k, FACE, 1.0, None);
    mark(&mut p, rank, (cx, cy), WIDE * k);
    // The rim, what is missing seen through, and what there is.
    let b = [cx + BAR.0 * k, cy - 7.0 * k, cx + BAR.1 * k, cy + 7.0 * k];
    p.boxed(b, 0.0, RIM, 0.55, None);
    let end = b[0] + (b[2] - b[0]) * percent.min(100) as f32 / 100.0;
    if end - b[0] >= 1.0 {
        p.boxed([b[0], b[1], end, b[3]], 0.0, GOLD, 1.0, None);
    }
    let o = k.max(1.0);
    p.boxed([b[0] - o, b[1] - o, b[2] + o, b[3] + o], 0.0, RIM, 1.0, Some(o));
    (w, h, packed(&p))
}

#[test]
fn each_rank_has_a_mark_and_the_bar_fills() {
    for screen in [1080, 2160] {
        let mut marks = std::collections::HashSet::new();
        for rank in 0..RANKS {
            let (w, h, px) = respect_bar(rank, 50, screen);
            let k = screen / 1080;
            assert_eq!((w, h, px.len()), (174 * k, 28 * k, (w * h) as usize));
            let gold = |x: i32| px[(h / 2 * w + x * k) as usize] == 0xff00_0000 | GOLD;
            assert!(gold(36) && gold(98) && !gold(104) && !gold(165));
            let left: Vec<u32> = (0..h).flat_map(|y| (0..28 * k).map(move |x| (y * w + x) as usize)).map(|i| px[i]).collect();
            assert!(marks.insert(left));
            if let Ok(dir) = std::env::var("PILL_PREVIEW") {
                let raw: Vec<u8> = px.iter().flat_map(|p| p.to_le_bytes()).collect();
                std::fs::write(format!("{dir}/respect{rank}-{w}x{h}.bgra"), raw).unwrap();
            }
        }
    }
}
