//! The alarm on the phone's screen, for the bed of a home (the player's
//! choice of three looks, 2026-12-22). Logical phone units, as pandakea.rs.
use super::{Canvas, SANS};

/// What the page shows. The words are the caller's.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Alarm {
    pub title: String,
    /// "4:44 PM" now, with its word before it.
    pub now: String,
    /// "4:00", "PM".
    pub time: (String, String),
    pub length: String,
    /// Name, time, chosen.
    pub presets: Vec<(String, String, bool)>,
    pub button: String,
    pub hints: [String; 3],
}

const NIGHT: u32 = 0x101426;
const TILE: u32 = 0x232a48;
const WHITE: u32 = 0xffffff;
const SOFT: u32 = 0xb9c0dd;
const LAMP: u32 = 0xffb35c;
const INK: u32 = 0x1b1208;

pub(super) fn paint(c: &mut Canvas, a: &Alarm) {
    let mut block = |x: f32, y: f32, w: f32, h: f32, r: f32, rgb: u32| {
        c.round_rect(c.px(x), c.px(y), c.px(x + w), c.px(y + h), r * c.u, rgb);
    };
    block(0., 0., 320., 640., 0., NIGHT);
    for (i, p) in a.presets.iter().take(4).enumerate() {
        let (x, y) = tile(i);
        block(x, y, 140., 70., 14., if p.2 { LAMP } else { TILE });
    }
    block(16., 490., 288., 62., 16., LAMP);
    let mut print = |x: f32, y: f32, w: f32, size: f32, weight: i32, rgb: u32, line: &str, align: u8| {
        c.text(c.px(x), c.px(y), size, weight, SANS, rgb, line, c.px(w), align);
    };
    print(16., 24., 150., 27., 700, WHITE, &a.title, 0);
    print(304., 32., 140., 16., 600, SOFT, &a.now, 2);
    // The hour between its arrows, the half of the day under it.
    print(160., 82., 244., 78., 600, WHITE, &a.time.0, 1);
    print(18., 104., 30., 44., 600, LAMP, "\u{2039}", 0);
    print(302., 104., 30., 44., 600, LAMP, "\u{203a}", 2);
    print(160., 174., 80., 25., 700, WHITE, &a.time.1, 1);
    print(160., 216., 288., 19., 600, SOFT, &a.length, 1);
    for (i, (name, time, on)) in a.presets.iter().take(4).enumerate() {
        let (x, y) = tile(i);
        print(x + 14., y + 9., 114., 19., 700, if *on { INK } else { WHITE }, name, 0);
        print(x + 14., y + 35., 114., 18., 600, if *on { INK } else { SOFT }, time, 0);
    }
    print(160., 505., 260., 23., 700, INK, &a.button, 1);
    print(160., 438., 288., 15.5, 600, SOFT, &a.hints[0], 1);
    print(160., 460., 288., 15.5, 600, SOFT, &a.hints[1], 1);
    print(160., 570., 288., 17., 600, SOFT, &a.hints[2], 1);
}

fn tile(i: usize) -> (f32, f32) {
    (16. + (i % 2) as f32 * 148., 268. + (i / 2) as f32 * 78.)
}
