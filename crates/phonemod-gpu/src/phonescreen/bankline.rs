//! The Bank of Hialeah's money on the screen, a third line under the two the
//! game has for BuckMe and the wallet (the owner, 2026-12-31: "you know where
//! im going with this", picture notes/bank-logo/Bank money on screen.jpg).
//! Drawn here from shapes, to stand beside the game's own: measures are at
//! 1080p, taken from the owner's screenshots.

use super::pill::{Paint, packed};

/// How much room a line has, and the middle of its icon from the right.
const ROW: f32 = 38.0;
const ICON: f32 = 21.0;
/// The canvas ends so far right of the middle of the wallet's mark, and its
/// own middle is so far down from there.
pub const FROM_WALLET: (f32, f32) = (ICON + 1.0, 38.0);
/// Where the last digit ends, from the right of the canvas.
const TEXT_END: f32 = 48.0;
const W: f32 = 270.0;
/// A digit's width and height, and from one to the next.
const WIDE: f32 = 15.0;
const HIGH: f32 = 20.7;
const NEXT: f32 = 16.5;
const COMMA: f32 = 8.5;

const PINK: u32 = 0xff7a90;
const FACE: u32 = 0x333333;
const RIM: u32 = 0x1b1a24;
const WHITE: u32 = 0xfafafa;

/// The flamingo's cover, 96 high.
const BIRD: &[u8] = include_bytes!("flamingo.a8");
const BIRD_HIGH: usize = 96;
/// A job's bag: bills and a pill (the owner's pick "C" of 2027-01-01, pictures in
/// notes/drug-bag-icon; blended from the game's blip_fence_item_cash_cassette
/// and blip_location_drugs), each part's cover, 96 by 96.
const JOB_CASH: &[u8] = include_bytes!("jobcash.a8");
const JOB_PILL: &[u8] = include_bytes!("jobpill.a8");
const GREEN: u32 = 0x70e082;
const AMBER: u32 = 0xffb84d;

/// With this in a bag's share, its icon is the bills without the pill.
pub const CASH_ALONE: u8 = 0x80;

type Box4 = [f32; 4];

/// The two holes a digit can have, and the ways into them from the sides.
const TOP: Box4 = [6.2, 4.5, 8.6, 8.0];
const LOW: Box4 = [6.2, 12.6, 8.6, 16.0];
const TOP_LEFT: Box4 = [-1.0, 5.8, 6.3, 8.0];
const TOP_RIGHT: Box4 = [8.5, 5.8, 16.0, 8.0];
const LOW_LEFT: Box4 = [-1.0, 12.6, 6.3, 14.3];
const LOW_RIGHT: Box4 = [8.5, 12.6, 16.0, 14.3];

fn within(b: &Box4, x: f32, y: f32) -> bool {
    x >= b[0] && x < b[2] && y >= b[1] && y < b[3]
}

/// A box with round corners where `round` says: top left, top right, bottom
/// right, bottom left.
fn block(b: Box4, round: [bool; 4], x: f32, y: f32) -> bool {
    const R: f32 = 2.4;
    if !within(&b, x, y) {
        return false;
    }
    let (left, up) = (x < (b[0] + b[2]) / 2.0, y < (b[1] + b[3]) / 2.0);
    let corner = match (left, up) { (true, true) => 0, (false, true) => 1, (false, false) => 2, (true, false) => 3 };
    let (dx, dy) = (R - if left { x - b[0] } else { b[2] - x }, R - if up { y - b[1] } else { b[3] - y });
    !round[corner] || dx <= 0.0 || dy <= 0.0 || dx.hypot(dy) <= R
}

/// Whether `c` is at a place of its box (down from its top, `HIGH` its foot).
fn at(c: u8, x: f32, y: f32) -> bool {
    let all = [0.0, 0.0, WIDE, HIGH];
    let out = |holes: &[Box4]| !holes.iter().any(|b| within(b, x, y));
    let nick = |x: f32| (y - 10.3).abs() < 1.2 - x.max(0.0);
    match c {
        b'0' => block(all, [true; 4], x, y) && out(&[[TOP[0], TOP[1], LOW[2], LOW[3]]]),
        b'1' => {
            block([0.0, 15.8, WIDE, HIGH], [false; 4], x, y)
                || within(&[4.8, 0.0, 11.0, HIGH], x, y)
                || (0.0..4.9).contains(&x) && y >= 4.4 - 0.9 * x && y < 6.6
        }
        b'2' => block(all, [true, true, false, false], x, y) && out(&[TOP, LOW, TOP_LEFT, LOW_RIGHT]),
        b'3' => block(all, [true; 4], x, y) && out(&[TOP, LOW, TOP_LEFT, LOW_LEFT]) && !nick(WIDE - x),
        b'4' => within(&all, x, y) && out(&[[6.3, -1.0, 8.5, 8.0], [-1.0, 12.6, 8.5, 21.0]]),
        b'5' => block(all, [false, false, true, true], x, y) && out(&[TOP, LOW, TOP_RIGHT, LOW_LEFT]),
        b'6' => at(b'9', WIDE - x, HIGH - y),
        b'7' => {
            let down = (y - 3.5).max(0.0) / (HIGH - 3.5);
            within(&all, x, y) && (y < 5.2 && x < WIDE - 8.1 * down || y >= 5.2 && x < WIDE - 8.1 * down && x > 8.2 - 7.9 * (y - 5.2) / (HIGH - 5.2))
        }
        b'8' => block(all, [true; 4], x, y) && out(&[TOP, LOW]) && !nick(WIDE - x) && !nick(x),
        b'9' => block(all, [true; 4], x, y) && out(&[TOP, LOW, LOW_LEFT]),
        b'$' => block(all, [true; 4], x, y) && out(&[TOP, LOW, TOP_RIGHT, LOW_LEFT]) || within(&[4.5, -3.0, 10.7, 2.0], x, y) || within(&[4.5, 18.0, 10.7, 23.7], x, y),
        b',' => block([0.0, 15.4, 7.0, 24.4], [false, false, true, false], x, y) && !within(&[-1.0, 20.7, 3.4, 22.2], x, y),
        _ => false,
    }
}

/// "$47,693".
fn words(money: i64) -> String {
    let digits = money.max(0).to_string();
    let mut s = String::from("$");
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            s.push(',');
        }
        s.push(c);
    }
    s
}

/// The bank's line, a job's bag's (its worth, how full it is from 0 to 100),
/// or one under the other, for a screen `screen` pixels high; as `pill`'s.
pub fn money_lines(bank: Option<i64>, bag: Option<(i64, u8)>, screen: i32) -> (i32, i32, Vec<u32>) {
    let (mut size, mut px) = ((0, 0), Vec::new());
    let mut add = |(w, h, p): (i32, i32, Vec<u32>)| {
        size = (w, size.1 + h);
        px.extend(p);
    };
    if let Some(money) = bank {
        add(row(money, screen, None, &[(BIRD, PINK)]));
    }
    if let Some((worth, share)) = bag {
        let parts: &[(&[u8], u32)] = if share & CASH_ALONE != 0 { &[(JOB_CASH, GREEN)] } else { &[(JOB_CASH, GREEN), (JOB_PILL, AMBER)] };
        add(row(worth, screen, Some(f32::from((share & !CASH_ALONE).min(100)) / 100.0), parts));
    }
    (size.0, size.1, px)
}

/// One line: the sum, and the icon of these parts with a ring that fills.
fn row(money: i64, screen: i32, full: Option<f32>, parts: &[(&[u8], u32)]) -> (i32, i32, Vec<u32>) {
    let k = (screen as f32 / 1080.0).clamp(0.6, 3.0);
    let (w, h) = ((W * k).round() as i32, (ROW * k).round() as i32);
    let mut p = Paint { w, h, px: vec![[0.0; 4]; (w * h) as usize] };
    number(&mut p, k, money);
    // The icon: a dark ring, its face, the mark.
    let (cx, cy) = ((W - ICON) * k, ROW / 2.0 * k);
    let disc = |r: f32| [cx - r * k, cy - r * k, cx + r * k, cy + r * k];
    p.boxed(disc(17.6), 17.6 * k, RIM, 0.92, None);
    p.boxed(disc(17.6), 17.6 * k, 0x2a2a3c, 0.8, Some(1.2 * k));
    if let Some(full) = full.filter(|&f| f > 0.0) {
        ring(&mut p, k, (cx, cy), full);
    }
    p.boxed(disc(12.6), 12.6 * k, FACE, 1.0, None);
    for &(mark, rgb) in parts {
        let wide = mark.len() / BIRD_HIGH;
        let step = 17.5 * k / BIRD_HIGH as f32;
        let (x0, y0) = (cx - wide as f32 * step / 2.0, cy - 17.5 * k / 2.0);
        for y in y0.floor() as i32..=(y0 + 17.5 * k) as i32 {
            for x in x0.floor() as i32..=(x0 + wide as f32 * step) as i32 {
                let sum: f32 = (0..64)
                    .map(|i| {
                        let u = ((x as f32 + ((i % 8) as f32 + 0.5) / 8.0 - x0) / step).floor();
                        let v = ((y as f32 + ((i / 8) as f32 + 0.5) / 8.0 - y0) / step).floor();
                        if u < 0.0 || v < 0.0 || u >= wide as f32 || v >= BIRD_HIGH as f32 { 0.0 } else { f32::from(mark[v as usize * wide + u as usize]) / 255.0 }
                    })
                    .sum();
                p.over(x, y, rgb, (sum / 64.0 * 1.25).min(1.0));
            }
        }
    }
    (w, h, packed(&p))
}

/// How full the bag is: round the icon from its top, clockwise, as the game's
/// wallet has it.
fn ring(p: &mut Paint, k: f32, (cx, cy): (f32, f32), full: f32) {
    let (inner, outer) = (13.8 * k, 15.9 * k);
    for y in (cy - outer) as i32..=(cy + outer) as i32 {
        for x in (cx - outer) as i32..=(cx + outer) as i32 {
            let hits = (0..16)
                .filter(|i| {
                    let (dx, dy) = (x as f32 + ((i % 4) as f32 + 0.5) / 4.0 - cx, y as f32 + ((i / 4) as f32 + 0.5) / 4.0 - cy);
                    let turn = dx.atan2(-dy).rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU;
                    (inner..=outer).contains(&dx.hypot(dy)) && turn <= full
                })
                .count();
            p.over(x, y, AMBER, hits as f32 / 16.0);
        }
    }
}

/// The sum in a row's picture, with its dark edge.
fn number(p: &mut Paint, k: f32, money: i64) {
    let (w, h) = (p.w, p.h);
    let text = words(money);
    // Where each stands, from the last one back.
    let mut places = Vec::new();
    let mut end = W - TEXT_END + NEXT - WIDE;
    for c in text.bytes().rev() {
        end -= if c == b',' { COMMA } else { NEXT };
        places.push((c, end));
    }
    let top = ROW / 2.0 - 11.2;
    let mut cover = vec![0.0f32; (w * h) as usize];
    for &(c, x0) in &places {
        for py in 0..h {
            for px in ((x0 * k).floor() as i32).max(0)..(((x0 + WIDE + 0.5) * k).ceil() as i32).min(w) {
                let hits = (0..16).filter(|i| at(c, (px as f32 + ((i % 4) as f32 + 0.5) / 4.0) / k - x0, (py as f32 + ((i / 4) as f32 + 0.5) / 4.0) / k - top)).count();
                let to = &mut cover[(py * w + px) as usize];
                *to = (*to + hits as f32 / 16.0).min(1.0);
            }
        }
    }
    // The dark edge the game's have, so that they are read on a bright sky.
    let r = (1.6 * k).ceil() as i32;
    for y in 0..h {
        for x in 0..w {
            let mut most = 0.0f32;
            for dy in -r..=r {
                for dx in -r..=r {
                    let (qx, qy) = (x + dx, y + dy);
                    if qx >= 0 && qy >= 0 && qx < w && qy < h {
                        let near = (1.0 - ((dx as f32).hypot(dy as f32) / k - 0.9).max(0.0) / 1.1).clamp(0.0, 1.0);
                        most = most.max(near * cover[(qy * w + qx) as usize]);
                    }
                }
            }
            p.over(x, y, 0x060606, most * 0.8);
        }
    }
    for (i, a) in cover.into_iter().enumerate() {
        p.over(i as i32 % w, i as i32 / w, WHITE, a);
    }
}

#[test]
fn a_jobs_bag_has_its_own_line_under_the_banks() {
    for (i, screen) in [1080, 1440, 2160].into_iter().enumerate() {
        let (bank, bag) = (money_lines(Some(47_693), None, screen), money_lines(None, Some((62_400, 52)), screen));
        let both = money_lines(Some(47_693), Some((62_400, 52)), screen);
        // One whole line under the other: nothing of either is covered.
        assert_eq!((both.0, both.1), (bank.0, bank.1 + bag.1));
        assert_eq!(both.2, [bank.2.clone(), bag.2.clone()].concat());
        let amber = |share: u8| money_lines(None, Some((1, share)), screen).2.iter().filter(|&&p| p == 0xff00_0000 | AMBER).count();
        let (none, half, full) = (amber(0), amber(50), amber(100));
        assert!(none > 10 && half > none && (full - none).abs_diff(2 * (half - none)) < (full - none) / 8, "{none} {half} {full}");
        if let Ok(dir) = std::env::var("PILL_PREVIEW") {
            let raw: Vec<u8> = both.2.iter().flat_map(|p| p.to_le_bytes()).collect();
            std::fs::write(format!("{dir}/bag{i}-{}x{}.bgra", both.0, both.1), raw).unwrap();
        }
    }
}

#[test]
fn the_money_is_written_as_the_games() {
    assert_eq!([0, 429, 3_572, 47_693, 1_204_500, -5].map(words), ["$0", "$429", "$3,572", "$47,693", "$1,204,500", "$0"]);
    for (i, (m, screen)) in [(47_693, 1080), (1_204_508, 1080), (999_999_999, 1080), (47_693, 2160)].into_iter().enumerate() {
        let begun = std::time::Instant::now();
        let (w, h, px) = money_lines(Some(m), None, screen);
        println!("{w}x{h} in {:?}", begun.elapsed());
        assert_eq!((w, h, px.len()), (270 * screen / 1080, 38 * screen / 1080, (w * h) as usize));
        // Nothing is cut off at the left.
        assert!((0..h).all(|y| px[(y * w) as usize] == 0));
        assert!(px.iter().all(|p| (0..3).all(|s| p >> (8 * s) & 255 <= p >> 24)));
        assert!(px.contains(&(0xff00_0000 | WHITE)));
        if let Ok(dir) = std::env::var("PILL_PREVIEW") {
            let raw: Vec<u8> = px.iter().flat_map(|p| p.to_le_bytes()).collect();
            std::fs::write(format!("{dir}/bankline{i}-{w}x{h}.bgra"), raw).unwrap();
        }
    }
}
