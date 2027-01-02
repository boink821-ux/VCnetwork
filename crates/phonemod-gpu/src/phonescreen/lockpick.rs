//! Picking a lock: a round gauge with the pick as its hand, the place the pin
//! sits at as a pink part of the ring, and in the middle a circle that fills
//! while the hand is held there. The game's own, for a car's door, can't be had
//! at any other ("give the door the lock minigame", the owner, 2027-01-02); in
//! the speedometer's colours.

use super::pill::{Paint, packed};
use super::text::{Font, Surface};

/// What it shows. Two alike look alike, so nothing is drawn again.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Lock {
    /// Where the hand points, in whole degrees right of the top; none while the
    /// stick is let go.
    pub hand: Option<i32>,
    /// The middle of the place, and how far it goes to each side.
    pub place: i32,
    pub wide: i32,
    /// How full the circle is, of 50.
    pub fill: u32,
    /// Pins done, and misses left.
    pub pins: u32,
    pub left: u32,
    /// Just missed: the ring is red.
    pub missed: bool,
}

pub const PINS: u32 = 3;
pub const MISSES: u32 = 3;
pub const FULL: u32 = 50;

const W: f32 = 230.0;
const H: f32 = 262.0;
/// The ring's middle and its radius; the circle's when it is full.
const X: f32 = W / 2.0;
const Y: f32 = 102.0;
const R: f32 = 82.0;
const INNER: f32 = 44.0;
const CYAN: u32 = 0x40e0f0;
const GROUND: u32 = 0x120a22;
const PINK: u32 = 0xff7cc6;
const RED: u32 = 0xff3d6e;
const WHITE: u32 = 0xffffff;

/// Degrees from `a` to `b`, the short way: -180 to 180.
pub fn turn(a: f32, b: f32) -> f32 {
    (b - a + 540.0).rem_euclid(360.0) - 180.0
}

/// Paints all where `cover` says so, soft over about a pixel: it gives how far
/// inside a place is (px of the drawing).
fn fill(p: &mut Paint, k: f32, b: [f32; 4], rgb: u32, a: f32, cover: impl Fn(f32, f32) -> f32) {
    for y in (b[1] * k).floor().max(0.0) as i32..=((b[3] * k).ceil() as i32).min(p.h - 1) {
        for x in (b[0] * k).floor().max(0.0) as i32..=((b[2] * k).ceil() as i32).min(p.w - 1) {
            let c = (cover((x as f32 + 0.5) / k, (y as f32 + 0.5) / k) * k + 0.5).clamp(0.0, 1.0);
            if c > 0.0 {
                p.over(x, y, rgb, a * c);
            }
        }
    }
}

const ALL: [f32; 4] = [0.0, 0.0, W, H];

fn disc(p: &mut Paint, k: f32, at: [f32; 2], r: f32, rgb: u32, a: f32) {
    fill(p, k, [at[0] - r - 1.0, at[1] - r - 1.0, at[0] + r + 1.0, at[1] + r + 1.0], rgb, a, |x, y| r - (x - at[0]).hypot(y - at[1]));
}

/// A part of a ring `thick` wide, `wide` degrees to each side of `place`.
fn arc(p: &mut Paint, k: f32, r: f32, thick: f32, place: f32, wide: f32, rgb: u32, a: f32) {
    fill(p, k, ALL, rgb, a, |x, y| {
        let (x, y) = (x - X, y - Y);
        let far = x.hypot(y);
        let across = thick / 2.0 - (far - r).abs();
        if wide >= 180.0 {
            return across;
        }
        let along = (wide - turn(place, x.atan2(-y).to_degrees()).abs()).to_radians() * far;
        across.min(along)
    });
}

/// The pick: from the circle out to the ring, thin at its end.
fn hand(p: &mut Paint, k: f32, to: f32, rgb: u32) {
    let (s, c) = to.to_radians().sin_cos();
    fill(p, k, ALL, rgb, 1.0, |x, y| {
        let (x, y) = (x - X, y - Y);
        let (along, side) = (x * s - y * c, (x * c + y * s).abs());
        (3.4 - 2.2 * ((along - INNER) / (R - INNER)).clamp(0.0, 1.0) - side).min(along - INNER - 4.0).min(R + 7.0 - along)
    });
}

/// The gauge for a screen `screen` pixels high; as `pill`'s.
pub fn lockpick(l: &Lock, screen: i32) -> (i32, i32, Vec<u32>) {
    let k = (screen as f32 / 1080.0).clamp(0.6, 3.0);
    let (w, h) = ((W * k).round() as i32, (H * k).round() as i32);
    let mut p = Paint { w, h, px: vec![[0.0; 4]; (w * h) as usize] };
    let on = l.hand.is_some_and(|d| turn(l.place as f32, d as f32).abs() <= l.wide as f32);
    disc(&mut p, k, [X, Y], R + 14.0, GROUND, 0.55);
    arc(&mut p, k, R, 9.0, 0.0, 180.0, if l.missed { RED } else { WHITE }, if l.missed { 0.9 } else { 0.16 });
    if !l.missed {
        arc(&mut p, k, R, 17.0, l.place as f32, l.wide as f32 + 3.0, PINK, 0.28);
        arc(&mut p, k, R, 9.0, l.place as f32, l.wide as f32, PINK, 1.0);
    }
    disc(&mut p, k, [X, Y], INNER, GROUND, 0.6);
    arc(&mut p, k, INNER, 2.0, 0.0, 180.0, if on { PINK } else { WHITE }, if on { 1.0 } else { 0.4 });
    if l.fill > 0 {
        disc(&mut p, k, [X, Y], (INNER - 4.0) * l.fill.min(FULL) as f32 / FULL as f32, PINK, 0.9);
    }
    // (The keyhole, over the filling.)
    let (rgb, a) = if l.fill > 12 { (GROUND, 0.9) } else { (WHITE, 0.3) };
    fill(&mut p, k, ALL, rgb, a, |x, y| (3.0 + (y - Y) * 0.22 - (x - X).abs()).min(y - Y + 4.0).min(Y + 15.0 - y).max(7.0 - (x - X).hypot(y - Y + 6.0)));
    if let Some(d) = l.hand {
        hand(&mut p, k, d as f32, if on { WHITE } else { CYAN });
    }
    // Its pins on the left, the misses left on the right, and what to do.
    p.boxed([6.0 * k, 206.0 * k, (W - 6.0) * k, (H - 2.0) * k], 9.0 * k, GROUND, 0.55, None);
    let small = (13.0 * k).round() as i32;
    let font = Font::new(small, 700, "Bahnschrift SemiCondensed");
    let text = "Right stick: find it and hold";
    let long = Surface::new(1, 1).measure(&font, text) as f32;
    p.words(&font, (X * k - long / 2.0).round() as i32, (238.0 * k) as i32, small * 6 / 5, text, WHITE, 0.9);
    p.words(&font, (20.0 * k) as i32, (214.0 * k) as i32, small * 6 / 5, "Pins", WHITE, 0.7);
    for i in 0..PINS {
        disc(&mut p, k, [58.0 + i as f32 * 15.0, 220.0], 5.0, if i < l.pins { PINK } else { WHITE }, if i < l.pins { 1.0 } else { 0.18 });
    }
    p.words(&font, (122.0 * k) as i32, (214.0 * k) as i32, small * 6 / 5, "Tries", WHITE, 0.7);
    for i in 0..MISSES {
        disc(&mut p, k, [165.0 + i as f32 * 15.0, 220.0], 5.0, if i < l.left { CYAN } else { WHITE }, if i < l.left { 1.0 } else { 0.18 });
    }
    (w, h, packed(&p))
}

#[test]
fn the_short_way_round() {
    assert_eq!((turn(350.0, 10.0), turn(10.0, 350.0), turn(-90.0, 270.0), turn(0.0, 90.0)), (20.0, -20.0, 0.0, 90.0));
}

#[test]
fn it_fills_as_the_pick_is_held() {
    let l = Lock { hand: Some(60), place: 62, wide: 16, fill: 30, pins: 1, left: 2, missed: false };
    let looks = [Lock { hand: None, fill: 0, pins: 0, left: 3, ..l }, Lock { hand: Some(-40), fill: 0, pins: 0, left: 3, ..l }, l, Lock { hand: Some(120), fill: 0, left: 1, missed: true, ..l }];
    for (i, l) in looks.iter().enumerate() {
        for screen in [1080, 2160] {
            let (w, h, px) = lockpick(l, screen);
            assert_eq!((w, h, px.len()), (230 * screen / 1080, 262 * screen / 1080, (w * h) as usize));
            assert_eq!(px[0], 0);
            assert!(px.iter().all(|p| (0..3).all(|s| p >> (8 * s) & 255 <= p >> 24)));
            if let Ok(dir) = std::env::var("PILL_PREVIEW") {
                let raw: Vec<u8> = px.iter().flat_map(|p| p.to_le_bytes()).collect();
                std::fs::write(format!("{dir}/lock{i}-{w}x{h}.bgra"), raw).unwrap();
            }
        }
    }
    let pink = |l: &Lock| lockpick(l, 1080).2.iter().filter(|&&p| p >> 16 & 255 > 190).count();
    assert!(pink(&Lock { fill: 45, ..l }) > pink(&Lock { fill: 5, ..l }));
}
