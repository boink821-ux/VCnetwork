//! The picture of the phone's screen: 512 x 1024, laid out in units of a
//! screen 320 wide, the small drawings (suits, the icon) and the pictures of
//! Flamingo Fever and roulette (art/, original drawings).

use crate::text::{Font, Surface};

pub const WIDTH: usize = 512;
pub const HEIGHT: usize = 1024;
const U: f32 = WIDTH as f32 / 320.0;

pub const FELT: u32 = 0x0d3b2a;
pub const DARK: u32 = 0x07130e;
pub const PANEL: u32 = 0x12281f;
pub const GOLD: u32 = 0xe8b84a;
pub const WHITE: u32 = 0xf4f1e6;
pub const SOFT: u32 = 0xa9b8ae;
pub const RED: u32 = 0xc8352e;
pub const INK: u32 = 0x17191c;

/// A small square picture with soft edges (RGBA, not multiplied).
pub struct Sprite {
    side: usize,
    px: Vec<[u8; 4]>,
}

impl Sprite {
    /// `shade` gives the colour at (-1..1, -1..1), none outside the drawing.
    pub fn new(side: usize, shade: impl Fn(f32, f32) -> Option<u32>) -> Sprite {
        const S: usize = 4;
        let mut px = vec![[0; 4]; side * side];
        for (i, p) in px.iter_mut().enumerate() {
            let (mut sum, mut n) = ([0u32; 3], 0u32);
            for k in 0..S * S {
                let at = |c: usize, s: usize| (c as f32 + (s as f32 + 0.5) / S as f32) / side as f32 * 2.0 - 1.0;
                if let Some(c) = shade(at(i % side, k % S), at(i / side, k / S)) {
                    for (j, v) in sum.iter_mut().enumerate() {
                        *v += c >> (16 - 8 * j) & 0xff;
                    }
                    n += 1;
                }
            }
            if n > 0 {
                *p = [(sum[0] / n) as u8, (sum[1] / n) as u8, (sum[2] / n) as u8, (n * 255 / (S * S) as u32) as u8];
            }
        }
        Sprite { side, px }
    }

    pub fn pixels(&self) -> &[[u8; 4]] {
        &self.px
    }
}

pub struct Canvas {
    surface: Surface,
    /// Rows drawn into (the reels are cut at their window).
    clip: (i32, i32),
}

impl Canvas {
    pub fn new() -> Canvas {
        Canvas { surface: Surface::new(WIDTH as i32, HEIGHT as i32), clip: (0, HEIGHT as i32) }
    }

    pub fn clip(&mut self, y0: f32, y1: f32) {
        self.clip = ((y0 * U) as i32, (y1 * U) as i32);
    }

    pub fn unclip(&mut self) {
        self.clip = (0, HEIGHT as i32);
    }

    fn blend(bytes: &mut [u8], i: usize, rgb: u32, cover: f32) {
        if let Some(p) = bytes.get_mut(i * 4..i * 4 + 4) {
            for (k, v) in p.iter_mut().take(3).enumerate() {
                let c = (rgb >> (8 * k) & 0xff) as f32;
                *v = (f32::from(*v) + (c - f32::from(*v)) * cover + 0.5) as u8;
            }
        }
    }

    /// A box with round corners; `cover` how solid it is.
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, rgb: u32, cover: f32) {
        let (x0, y0, x1, y1) = ((x * U).round(), (y * U).round(), ((x + w) * U).round(), ((y + h) * U).round());
        let r = (r * U).min((x1 - x0) / 2.0).min((y1 - y0) / 2.0).max(0.0);
        let (cx0, cx1) = ((x0 as i32).max(0), (x1 as i32).min(WIDTH as i32));
        let (cy0, cy1) = ((y0 as i32).max(self.clip.0), (y1 as i32).min(self.clip.1));
        let bytes = self.surface.bytes();
        for py in cy0..cy1 {
            for px in cx0..cx1 {
                let (fx, fy) = (px as f32 + 0.5, py as f32 + 0.5);
                let (dx, dy) = ((x0 + r - fx).max(fx - (x1 - r)).max(0.0), (y0 + r - fy).max(fy - (y1 - r)).max(0.0));
                let edge = if dx > 0.0 && dy > 0.0 { (r - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0.0, 1.0) } else { 1.0 };
                if edge > 0.0 {
                    Self::blend(bytes, (py * WIDTH as i32 + px) as usize, rgb, edge * cover);
                }
            }
        }
    }

    /// `line` at (x, y); `align` 0 left, 1 centred on x, 2 ending at x. Made
    /// smaller when wider than `max`.
    pub fn text(&mut self, x: f32, y: f32, size: f32, weight: i32, rgb: u32, line: &str, max: f32, align: u8) {
        let mut size = size;
        let (font, wide) = loop {
            let font = Font::new((size * U).round() as i32, weight, "Segoe UI");
            let wide = self.surface.measure(&font, line);
            if wide as f32 <= max * U || size <= 8.0 {
                break (font, wide);
            }
            size -= 0.5;
        };
        let x = (x * U) as i32 - match align { 1 => wide / 2, 2 => wide, _ => 0 };
        self.surface.text(&font, x, (y * U) as i32, rgb, line, [0, self.clip.0, WIDTH as i32, self.clip.1]);
        self.surface.flush();
    }

    /// A sprite centred at (x, y), `size` units across.
    pub fn sprite(&mut self, s: &Sprite, x: f32, y: f32, size: f32) {
        let n = (size * U).round().max(1.0) as i32;
        let (x0, y0) = ((x * U) as i32 - n / 2, (y * U) as i32 - n / 2);
        let step = s.side as f32 / n as f32;
        let clip = self.clip;
        let bytes = self.surface.bytes();
        for j in 0..n {
            let py = y0 + j;
            if py < clip.0 || py >= clip.1 {
                continue;
            }
            for i in 0..n {
                let px = x0 + i;
                if px < 0 || px >= WIDTH as i32 {
                    continue;
                }
                // The mean of four points: smooth when made smaller.
                let mut c = [0u32; 4];
                for (a, b) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                    let at = |v: f32| ((v * step) as usize).min(s.side - 1);
                    let p = s.px[at(j as f32 + b) * s.side + at(i as f32 + a)];
                    let alpha = u32::from(p[3]);
                    for k in 0..3 {
                        c[k] += u32::from(p[k]) * alpha;
                    }
                    c[3] += alpha;
                }
                if c[3] > 0 {
                    let rgb = (c[0] / c[3]) << 16 | (c[1] / c[3]) << 8 | c[2] / c[3];
                    Self::blend(bytes, (py * WIDTH as i32 + px) as usize, rgb, c[3] as f32 / 1020.0);
                }
            }
        }
    }

    /// The whole picture as RGBA.
    pub fn picture(&mut self) -> Vec<[u8; 4]> {
        self.surface.flush();
        self.surface.bytes().as_chunks::<4>().0.iter().map(|p| [p[2], p[1], p[0], 255]).collect()
    }
}

fn ell(u: f32, v: f32, x: f32, y: f32, rx: f32, ry: f32, turn: f32) -> bool {
    let (s, c) = turn.to_radians().sin_cos();
    let (dx, dy) = (u - x, v - y);
    ((dx * c + dy * s) / rx).powi(2) + ((dy * c - dx * s) / ry).powi(2) <= 1.0
}

fn poly(u: f32, v: f32, all: &[(f32, f32)]) -> bool {
    let mut inside = false;
    for (i, &(x0, y0)) in all.iter().enumerate() {
        let (x1, y1) = all[(i + 1) % all.len()];
        if (y0 > v) != (y1 > v) && u < (x1 - x0) * (v - y0) / (y1 - y0) + x0 {
            inside = !inside;
        }
    }
    inside
}

fn heart(u: f32, v: f32) -> bool {
    ell(u.abs(), v, 0.36, -0.28, 0.42, 0.42, 0.0) || poly(u.abs(), v, &[(-0.01, -0.35), (0.72, -0.08), (-0.01, 0.82)])
}

fn stem(u: f32, v: f32) -> bool {
    poly(u.abs(), v, &[(-0.01, 0.1), (0.07, 0.35), (0.3, 0.85), (-0.01, 0.85)])
}

/// Spade, heart, club, diamond.
pub fn suit(kind: u8) -> Sprite {
    Sprite::new(64, move |u, v| {
        let on = match kind {
            0 => heart(u, -v - 0.1) || stem(u, v),
            1 => heart(u, v),
            2 => ell(u, v, 0.0, -0.42, 0.38, 0.38, 0.0) || ell(u.abs(), v, 0.42, 0.18, 0.38, 0.38, 0.0) || ell(u, v, 0.0, 0.05, 0.2, 0.25, 0.0) || stem(u, v),
            _ => u.abs() / 0.62 + v.abs() / 0.86 <= 1.0,
        };
        on.then_some(if kind % 2 == 1 { RED } else { INK })
    })
}

/// The pictures of slots::PAYS, in its order: 112 x 112 RGBA each.
pub fn symbols() -> Vec<(crate::slots::Symbol, Sprite)> {
    const SIDE: usize = 112;
    let all = include_bytes!("art/symbols.bin").as_chunks::<4>().0;
    crate::slots::PAYS.iter().zip(all.chunks_exact(SIDE * SIDE)).map(|(p, px)| (p.0, Sprite { side: SIDE, px: px.to_vec() })).collect()
}

/// The teams' crests, 80 x 80 RGBA each, in the order of sports.rs.
pub fn crests() -> Vec<Sprite> {
    const SIDE: usize = 80;
    include_bytes!("art/crests.bin").as_chunks::<4>().0.chunks_exact(SIDE * SIDE).map(|px| Sprite { side: SIDE, px: px.to_vec() }).collect()
}

/// Whole screens: 256 colours (red, green, blue), then a byte for each pixel.
pub const DAY: &[u8] = include_bytes!("art/day.bin");
pub const NIGHT_BAY: &[u8] = include_bytes!("art/night.bin");
pub const ROULETTE: &[u8] = include_bytes!("art/roulette.bin");
/// Only the upper half, without the title.
pub const MOONLIGHT: &[u8] = include_bytes!("art/moonlight.bin");
const WHEEL: &[u8] = include_bytes!("art/wheel.bin");
const WHEEL_SIDE: usize = 664;
/// The part of the wheel picture's half side that is the wheel, and the part
/// of the wheel that turns inside its rim.
const WHEEL_EDGE: f32 = 232.0 / 233.5;
const WHEEL_TURNS: f32 = 0.805;
/// The letters from space on: how wide each is (quarters of a pixel), then
/// 16 x 6 cells of 64 pixels, drawn at 40 px with the foot at (12, 44).
const LETTERS: &[u8] = include_bytes!("art/letters.bin");

fn colour_of(picture: &[u8], at: usize) -> [f32; 3] {
    let k = usize::from(picture[768 + at]) * 3;
    [picture[k], picture[k + 1], picture[k + 2]].map(f32::from)
}

impl Canvas {
    /// A whole screen (or its upper part) as it was drawn.
    pub fn backdrop(&mut self, picture: &[u8]) {
        let to = self.surface.bytes();
        for (p, &i) in to.as_chunks_mut::<4>().0.iter_mut().zip(&picture[768..]) {
            let k = usize::from(i) * 3;
            (p[0], p[1], p[2]) = (picture[k + 2], picture[k + 1], picture[k]);
        }
    }

    pub fn disc(&mut self, x: f32, y: f32, r: f32, rgb: u32, cover: f32) {
        let (x, y, r) = (x * U, y * U, r * U);
        self.shade([x - r, y - r, x + r, y + r], rgb, |u, v| (r - (u - x).hypot(v - y) + 0.5).clamp(0.0, 1.0) * cover);
    }

    /// A straight line, `w` thick.
    pub fn stroke(&mut self, a: [f32; 2], b: [f32; 2], w: f32, rgb: u32, cover: f32) {
        let (a, b, w) = (a.map(|v| v * U), b.map(|v| v * U), w * U / 2.0);
        let d = [b[0] - a[0], b[1] - a[1]];
        let long = (d[0] * d[0] + d[1] * d[1]).max(0.001);
        self.shade([a[0].min(b[0]) - w, a[1].min(b[1]) - w, a[0].max(b[0]) + w, a[1].max(b[1]) + w], rgb, |u, v| {
            let k = (((u - a[0]) * d[0] + (v - a[1]) * d[1]) / long).clamp(0.0, 1.0);
            (w - (u - a[0] - d[0] * k).hypot(v - a[1] - d[1] * k) + 0.5).clamp(0.0, 1.0) * cover
        });
    }

    /// The outline of a box, `w` thick, inside it.
    pub fn frame(&mut self, x: f32, y: f32, wide: f32, high: f32, w: f32, rgb: u32) {
        self.rect(x, y, wide, w, 0.0, rgb, 1.0);
        self.rect(x, y + high - w, wide, w, 0.0, rgb, 1.0);
        self.rect(x, y, w, high, 0.0, rgb, 1.0);
        self.rect(x + wide - w, y, w, high, 0.0, rgb, 1.0);
    }

    fn shade(&mut self, [x0, y0, x1, y1]: [f32; 4], rgb: u32, cover: impl Fn(f32, f32) -> f32) {
        let clip = self.clip;
        let bytes = self.surface.bytes();
        for py in (y0 as i32 - 1).max(clip.0)..(y1 as i32 + 2).min(clip.1) {
            for px in (x0 as i32 - 1).max(0)..(x1 as i32 + 2).min(WIDTH as i32) {
                let k = cover(px as f32 + 0.5, py as f32 + 0.5);
                if k > 0.0 {
                    Self::blend(bytes, (py * WIDTH as i32 + px) as usize, rgb, k);
                }
            }
        }
    }

    /// The roulette wheel, turned clockwise by `turn` degrees; its rim stays.
    pub fn wheel(&mut self, x: f32, y: f32, r: f32, turn: f32) {
        let (x, y, r) = (x * U, y * U, r * U);
        let (s, c) = turn.to_radians().sin_cos();
        let half = WHEEL_SIDE as f32 / 2.0;
        let clip = self.clip;
        let bytes = self.surface.bytes();
        for py in ((y - r) as i32 - 1).max(clip.0)..((y + r) as i32 + 2).min(clip.1) {
            for px in ((x - r) as i32 - 1).max(0)..((x + r) as i32 + 2).min(WIDTH as i32) {
                let (u, v) = ((px as f32 + 0.5 - x) / r, (py as f32 + 0.5 - y) / r);
                let d = u.hypot(v);
                let edge = ((1.0 - d) * r + 0.5).clamp(0.0, 1.0);
                if edge <= 0.0 {
                    continue;
                }
                let (u, v) = if d < WHEEL_TURNS { (u * c + v * s, v * c - u * s) } else { (u, v) };
                let at = |k: f32| ((k * WHEEL_EDGE + 1.0) * half - 0.5).clamp(0.0, WHEEL_SIDE as f32 - 1.01);
                let (fx, fy) = (at(u), at(v));
                let (ix, iy) = (fx as usize, fy as usize);
                let (kx, ky) = (fx.fract(), fy.fract());
                let mut sum = [0.0f32; 3];
                for (dx, dy, k) in [(0, 0, (1.0 - kx) * (1.0 - ky)), (1, 0, kx * (1.0 - ky)), (0, 1, (1.0 - kx) * ky), (1, 1, kx * ky)] {
                    let p = colour_of(WHEEL, (iy + dy) * WHEEL_SIDE + ix + dx);
                    for i in 0..3 {
                        sum[i] += p[i] * k;
                    }
                }
                let rgb = (sum[0] as u32) << 16 | (sum[1] as u32) << 8 | sum[2] as u32;
                Self::blend(bytes, (py * WIDTH as i32 + px) as usize, rgb, edge);
            }
        }
    }

    /// `line` in the games' own letters, its middle at height `y`; `align` and
    /// `max` as for `text`.
    pub fn label(&mut self, x: f32, y: f32, size: f32, rgb: u32, line: &str, max: f32, align: u8) {
        const CELL: usize = 64;
        let cell = |ch: char| (ch as usize).checked_sub(32).filter(|i| *i < 95).unwrap_or(31);
        let wide: f32 = line.chars().map(|ch| f32::from(LETTERS[cell(ch)]) / 4.0).sum::<f32>() / 40.0;
        let size = size.min(max / wide.max(0.01));
        let k = size * U / 40.0;
        let (mut x, top) = (x * U - wide * 40.0 * k * match align { 1 => 0.5, 2 => 1.0, _ => 0.0 }, y * U - 30.5 * k);
        // Points looked at for one pixel, each way.
        let n = (1.0 / k).ceil().clamp(2.0, 4.0) as usize;
        for ch in line.chars() {
            let i = cell(ch);
            let from = 95 + (i / 16) * CELL * CELL * 16 + (i % 16) * CELL;
            let left = x - 12.0 * k;
            self.shade([left, top, left + CELL as f32 * k, top + CELL as f32 * k], rgb, |u, v| {
                let mut sum = 0u32;
                for j in 0..n * n {
                    let at = |p: f32, o: f32, s: usize| (p - 0.5 + (s as f32 + 0.5) / n as f32 - o) / k;
                    let (a, b) = (at(u, left, j % n), at(v, top, j / n));
                    if a >= 0.0 && b >= 0.0 && a < CELL as f32 && b < CELL as f32 {
                        sum += u32::from(LETTERS[from + b as usize * CELL * 16 + a as usize]);
                    }
                }
                sum as f32 / (n * n * 255) as f32
            });
            x += f32::from(LETTERS[i]) / 4.0 * k;
        }
    }
}

/// The app's icon: a gold chip with a spade, on dark green; `round` cuts it
/// to a circle, else the corners are filled too.
pub fn icon(side: usize, round: bool) -> Sprite {
    Sprite::new(side, |u, v| {
        let d = (u * u + v * v).sqrt();
        if round && d > 1.0 {
            return None;
        }
        let turn = v.atan2(u).to_degrees().rem_euclid(45.0);
        Some(if d < 0.44 {
            if heart(u / 0.36, -v / 0.36 - 0.1) || stem(u / 0.36, v / 0.36) { 0x0b2a1e } else { WHITE }
        } else if d < 0.5 {
            0xa8741c
        } else if d < 0.76 {
            if (11.0..34.0).contains(&turn) { GOLD } else { WHITE }
        } else if d < 0.8 {
            0xa8741c
        } else {
            0x0f5138
        })
    })
}
