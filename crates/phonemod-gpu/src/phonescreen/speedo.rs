//! The speedometer: small, see through, in the colours of Vice City at night.
//! Seven-segment numbers, a row of squares for the engine, a thin one for the
//! fuel. (The owner's pick of 2026-12-31, from the drawing in
//! notes/speedometer/e.html; the numbers here are that drawing's, at 1080p.)

use super::pill::{Paint, packed};
use super::text::{Font, Surface};

/// What it shows. Two alike look alike, so nothing is drawn again.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Dash {
    pub mph: u32,
    /// How many of the [`SQUARES`] are lit.
    pub revs: u32,
    pub fuel: u32,
    /// Fast enough for a star.
    pub over: bool,
    /// The road's speed limit for the little sign beside it; 0: no sign.
    pub limit: u32,
}

pub const SQUARES: u32 = 26;

impl Dash {
    /// From parts of 0 to 1.
    pub fn new(mph: u32, revs: f32, fuel: f32, over: bool, limit: u32) -> Dash {
        let lit = |v: f32| (v.clamp(0.0, 1.0) * SQUARES as f32).round() as u32;
        Dash { mph: mph.min(999), revs: lit(revs), fuel: lit(fuel), over, limit: if (5..=95).contains(&limit) { limit } else { 0 } }
    }
}

const W: f32 = 210.0;
const H: f32 = 66.0;
/// The speed limit's sign (the owner, 2026-12-31: "a little speed limit sign
/// that matches the speedo design"; notes/speedometer/sign.html): its width,
/// the room before it, its digits' size.
const SIGN: f32 = 50.0;
const APART: f32 = 6.0;
const SIGN_SIZE: f32 = 0.56;
const CYAN: u32 = 0x40e0f0;
const GROUND: u32 = 0x120a22;
const SHADE: u32 = 0x0a0418;
const PINK: u32 = 0xff7cc6;
const RED: u32 = 0xff3d6e;
const WHITE: u32 = 0xffffff;
/// Digits: this much of the segments' own size, and how far they lean.
const SIZE: f32 = 0.68;
const LEAN: f32 = -0.105_1;

/// The segments a to g, in a box about 34 wide and 50 high.
const SEGMENTS: [&[[f32; 2]]; 7] = [
    &[[4.0, 0.0], [26.0, 0.0], [21.0, 5.0], [9.0, 5.0]],
    &[[27.0, 1.0], [27.0, 24.0], [22.0, 20.0], [22.0, 6.0]],
    &[[27.0, 26.0], [27.0, 49.0], [22.0, 44.0], [22.0, 30.0]],
    &[[4.0, 50.0], [26.0, 50.0], [21.0, 45.0], [9.0, 45.0]],
    &[[3.0, 26.0], [3.0, 49.0], [8.0, 44.0], [8.0, 30.0]],
    &[[3.0, 1.0], [3.0, 24.0], [8.0, 20.0], [8.0, 6.0]],
    &[[5.0, 25.0], [9.0, 22.5], [21.0, 22.5], [25.0, 25.0], [21.0, 27.5], [9.0, 27.5]],
];
/// Which of them each digit has: bit 0 is a.
const DIGITS: [u8; 10] = [0b011_1111, 0b000_0110, 0b101_1011, 0b100_1111, 0b110_0110, 0b110_1101, 0b111_1101, 0b000_0111, 0b111_1111, 0b110_1111];

/// A filled shape without dents, 4 by 4 looks a pixel.
fn shape(p: &mut Paint, points: &[[f32; 2]], rgb: u32) {
    let span = |k: usize| points.iter().fold((f32::MAX, f32::MIN), |m, q| (m.0.min(q[k]), m.1.max(q[k])));
    let (x, y) = (span(0), span(1));
    let inside = |at: [f32; 2]| {
        let side = |i: usize| {
            let (a, b) = (points[i], points[(i + 1) % points.len()]);
            (b[0] - a[0]) * (at[1] - a[1]) - (b[1] - a[1]) * (at[0] - a[0])
        };
        (0..points.len()).all(|i| side(i) >= 0.0) || (0..points.len()).all(|i| side(i) <= 0.0)
    };
    for py in y.0.floor() as i32..=y.1.ceil() as i32 {
        for px in x.0.floor() as i32..=x.1.ceil() as i32 {
            let hits = (0..16).filter(|i| inside([px as f32 + ((i % 4) as f32 + 0.5) / 4.0, py as f32 + ((i / 4) as f32 + 0.5) / 4.0])).count();
            p.over(px, py, rgb, hits as f32 / 16.0);
        }
    }
}

/// A square of a row, with whole edges at whole pixels.
fn square(p: &mut Paint, b: [f32; 4], rgb: u32, a: f32) {
    let b = b.map(|v| v.round() as i32);
    for y in b[1]..b[3].max(b[1] + 1) {
        for x in b[0]..b[2].max(b[0] + 1) {
            p.over(x, y, rgb, a);
        }
    }
}

/// From cyan to pink, the last part red.
fn heat(i: u32) -> u32 {
    let t = i as f32 / SQUARES as f32;
    if t > 0.85 {
        return RED;
    }
    let mix = |a: f32, b: f32| (a + (b - a) * t).round() as u32;
    mix(64.0, 255.0) << 16 | mix(224.0, 92.0) << 8 | mix(240.0, 178.0)
}

/// How much of the drawing is at each place, softened `r` pixels each way.
fn soft(p: &Paint, r: i32) -> Vec<f32> {
    let (w, h) = (p.w, p.h);
    let mut a: Vec<f32> = p.px.iter().map(|c| c[3]).collect();
    for _ in 0..2 {
        for (dx, dy) in [(1, 0), (0, 1)] {
            let was = a.clone();
            for y in 0..h {
                for x in 0..w {
                    let sum: f32 = (-r..=r).map(|i| (x + i * dx, y + i * dy)).filter(|q| q.0 >= 0 && q.1 >= 0 && q.0 < w && q.1 < h).map(|q| was[(q.1 * w + q.0) as usize]).sum();
                    a[(y * w + x) as usize] = sum / (2 * r + 1) as f32;
                }
            }
        }
    }
    a
}

/// `text` in lit segments, from `x`, `y` on, `size` times their own size.
fn number(p: &mut Paint, k: f32, text: &str, x: f32, y: f32, size: f32, rgb: u32) {
    for (i, c) in text.bytes().enumerate() {
        let on = DIGITS[usize::from(c - b'0')];
        for (_, points) in SEGMENTS.iter().enumerate().filter(|s| on >> s.0 & 1 != 0) {
            let at: Vec<[f32; 2]> = points.iter().map(|q| [(x + i as f32 * 34.0 * size + (q[0] + q[1] * LEAN) * size) * k, (y + q[1] * size) * k]).collect();
            shape(p, &at, rgb);
        }
    }
}

/// The speedometer for a screen `screen` pixels high; as `pill`'s.
pub fn speedo(d: &Dash, screen: i32) -> (i32, i32, Vec<u32>) {
    let k = (screen as f32 / 1080.0).clamp(0.6, 3.0);
    // (With the sign there is as much room on both sides: the speed stays in the
    // middle of the screen.)
    let side = if d.limit != 0 { ((SIGN + APART) * k).round() as i32 } else { 0 };
    let dash = (W * k).round() as i32;
    let (w, h) = (dash + 2 * side, (H * k).round() as i32);
    // Where the speedometer begins, in the drawing's own measure.
    let o = side as f32 / k;
    let clear = || Paint { w, h, px: vec![[0.0; 4]; (w * h) as usize] };
    let mut top = clear();
    let digits = d.mph.to_string();
    let wide = digits.len() as f32 * 34.0 * SIZE;
    number(&mut top, k, &digits, o + W / 2.0 - wide / 2.0 - 2.0, 5.0, SIZE, if d.over { RED } else { PINK });
    let small = (10.0 * k).round() as i32;
    let font = Font::new(small, 700, "Bahnschrift SemiCondensed");
    top.words(&font, ((o + W / 2.0 + wide / 2.0 + 5.0) * k) as i32, (35.0 * k) as i32, small * 6 / 5, "mph", WHITE, 0.82);
    for i in 0..SQUARES {
        let x = o + 14.0 + i as f32 * 7.0;
        let at = |y: f32, high: f32| [x * k, y * k, (x + 5.0) * k, (y + high) * k];
        let (c, a) = if i < d.revs { (heat(i), 1.0) } else { (WHITE, 0.09) };
        square(&mut top, at(46.0, 5.0), c, a);
        let (c, a) = match i < d.fuel {
            true if d.fuel * 5 < SQUARES => (RED, 1.0),
            true => (WHITE, 0.69),
            false => (WHITE, 0.09),
        };
        square(&mut top, at(54.0, 2.0), c, a);
    }
    let sign = (side + dash) as f32 + APART * k;
    if d.limit != 0 {
        let rgb = if d.over { RED } else { CYAN };
        top.boxed([sign + 3.0 * k, 3.0 * k, w as f32 - 3.0 * k, h as f32 - 3.0 * k], 6.5 * k, rgb, 1.0, Some((1.4 * k).max(1.0)));
        let font = Font::new(small, 700, "Bahnschrift SemiCondensed");
        let middle = sign + SIGN / 2.0 * k;
        for (text, y) in [("SPEED", 12.5), ("LIMIT", 22.5)] {
            let long = Surface::new(1, 1).measure(&font, text) as f32;
            top.words(&font, (middle - long / 2.0).round() as i32, (y * k) as i32, small * 6 / 5, text, WHITE, 0.88);
        }
        let digits = d.limit.to_string();
        number(&mut top, k, &digits, middle / k - SIGN_SIZE * (17.0 * digits.len() as f32 - 4.6), 30.0, SIGN_SIZE, rgb);
    }
    let mut p = clear();
    p.boxed([side as f32, 0.0, (side + dash) as f32, h as f32], 9.0 * k, GROUND, 0.42, None);
    if d.limit != 0 {
        p.boxed([sign, 0.0, w as f32, h as f32], 9.0 * k, GROUND, 0.42, None);
    }
    for (i, a) in soft(&top, (1.5 * k).round().max(1.0) as i32).into_iter().enumerate() {
        p.over(i as i32 % w, i as i32 / w, SHADE, a * 0.75);
    }
    for (to, from) in p.px.iter_mut().zip(&top.px) {
        for (t, f) in to.iter_mut().zip(from) {
            *t = *t * (1.0 - from[3]) + f;
        }
    }
    (w, h, packed(&p))
}

/// How long he still sits, in the same look ("wait have a timer", the owner,
/// 2027-01-02, of the jail).
pub fn clock(secs: &u32, screen: i32) -> (i32, i32, Vec<u32>) {
    const WIDE: f32 = 150.0;
    let k = (screen as f32 / 1080.0).clamp(0.6, 3.0);
    let (w, h) = ((WIDE * k).round() as i32, (H * k).round() as i32);
    let mut p = Paint { w, h, px: vec![[0.0; 4]; (w * h) as usize] };
    p.boxed([0.0, 0.0, w as f32, h as f32], 9.0 * k, GROUND, 0.55, None);
    let (m, s) = (secs.min(&5_999) / 60, secs.min(&5_999) % 60);
    let (left, right) = (m.to_string(), format!("{s:02}"));
    let digit = 34.0 * SIZE;
    let x = WIDE / 2.0 - ((left.len() + 2) as f32 * digit + 10.0) / 2.0 + 2.0;
    number(&mut p, k, &left, x, 7.0, SIZE, PINK);
    let colon = x + left.len() as f32 * digit;
    for y in [16.0, 29.0] {
        square(&mut p, [colon * k, y * k, (colon + 4.0) * k, (y + 4.0) * k], PINK, 1.0);
    }
    number(&mut p, k, &right, colon + 10.0, 7.0, SIZE, PINK);
    let small = (11.0 * k).round() as i32;
    let font = Font::new(small, 700, "Bahnschrift SemiCondensed");
    let long = Surface::new(1, 1).measure(&font, "TIME LEFT") as f32;
    p.words(&font, (w as f32 / 2.0 - long / 2.0).round() as i32, (54.0 * k) as i32, small * 6 / 5, "TIME LEFT", WHITE, 0.85);
    (w, h, packed(&p))
}

#[test]
fn the_clock_reads_minutes_and_seconds() {
    for (i, secs) in [161, 9, 720, 99_999].into_iter().enumerate() {
        let (w, h, px) = clock(&secs, 1080);
        assert_eq!((w, h, px.len()), (150, 66, 150 * 66));
        assert!(px.contains(&(0xff00_0000 | PINK)) && px[0] == 0);
        if let Ok(dir) = std::env::var("PILL_PREVIEW") {
            let raw: Vec<u8> = px.iter().flat_map(|p| p.to_le_bytes()).collect();
            std::fs::write(format!("{dir}/clock{i}-{w}x{h}.bgra"), raw).unwrap();
        }
    }
    assert!(clock(&161, 1080) != clock(&160, 1080));
}

#[test]
fn it_is_small_see_through_and_red_when_too_fast() {
    for (i, (d, screen)) in [(Dash::new(42, 0.38, 0.7, false, 0), 1080), (Dash::new(94, 0.92, 0.7, true, 0), 1080), (Dash::new(0, 0.0, 0.1, false, 0), 1080), (Dash::new(128, 0.6, 0.5, false, 0), 2160)].into_iter().enumerate() {
        let begun = std::time::Instant::now();
        let (w, h, px) = speedo(&d, screen);
        println!("{w}x{h} in {:?}", begun.elapsed());
        assert_eq!((w, h, px.len()), (210 * screen / 1080, 66 * screen / 1080, (w * h) as usize));
        assert_eq!(px[0], 0);
        assert!((90..125).contains(&(px[(h / 2 * w + w / 20) as usize] >> 24)));
        assert!(px.iter().all(|p| (0..3).all(|s| p >> (8 * s) & 255 <= p >> 24)));
        let has = |rgb: u32| px.iter().any(|&p| p == 0xff00_0000 | rgb);
        assert_eq!((has(PINK), has(RED)), (!d.over, d.over || d.fuel * 5 < SQUARES && d.fuel > 0));
        if let Ok(dir) = std::env::var("PILL_PREVIEW") {
            let raw: Vec<u8> = px.iter().flat_map(|p| p.to_le_bytes()).collect();
            std::fs::write(format!("{dir}/speedo{i}-{w}x{h}.bgra"), raw).unwrap();
        }
    }
}

#[test]
fn small_changes_are_not_drawn_again() {
    assert_eq!(Dash::new(42, 0.400, 0.7, false, 45), Dash::new(42, 0.401, 0.699, false, 45));
    assert_eq!(Dash::new(5_000, 9.0, -1.0, false, 450), Dash { mph: 999, revs: SQUARES, fuel: 0, over: false, limit: 0 });
}

#[test]
fn the_sign_stands_beside_it_and_moves_nothing() {
    for (i, (d, screen)) in [(Dash::new(42, 0.38, 0.7, false, 45), 1080), (Dash::new(94, 0.92, 0.7, true, 60), 1080), (Dash::new(42, 0.38, 0.7, false, 5), 2160)].into_iter().enumerate() {
        let (w, h, px) = speedo(&d, screen);
        let (w0, h0, bare) = speedo(&Dash { limit: 0, ..d }, screen);
        let side = (w - w0) / 2;
        assert_eq!((w - w0, h), (112 * screen / 1080, h0));
        // The speedometer is the same but for the shade at its edges, with
        // nothing on its left.
        for y in 0..h {
            for x in 6..w0 - 6 {
                assert_eq!(px[(y * w + side + x) as usize], bare[(y * w0 + x) as usize], "{x} {y}");
            }
            assert!((0..side - 6).all(|x| px[(y * w + x) as usize] == 0));
        }
        let has = |rgb: u32| (0..px.len()).any(|i| i as i32 % w > side + w0 && px[i] == 0xff00_0000 | rgb);
        assert_eq!((has(CYAN), has(RED)), (!d.over, d.over));
        if let Ok(dir) = std::env::var("PILL_PREVIEW") {
            let raw: Vec<u8> = px.iter().flat_map(|p| p.to_le_bytes()).collect();
            std::fs::write(format!("{dir}/sign{i}-{w}x{h}.bgra"), raw).unwrap();
        }
    }
}
