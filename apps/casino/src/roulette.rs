//! Roulette with a single zero: where the chips lie, what they pay, the page
//! and the wheel. Chips are only laid out until the spin takes them all as
//! one bet, so leaving the page loses nothing.

use std::time::Instant;

use super::{A, App, B, DOWN, House, LEFT, Page, RIGHT, UP, dollars, short};
use crate::draw::*;
use crate::sound::Sound;

/// The pockets as they go round a real wheel.
pub const WHEEL: [u8; 37] = [
    0, 32, 15, 19, 4, 21, 2, 25, 17, 34, 6, 27, 13, 36, 11, 30, 8, 23, 10, 5, 24, 16, 33, 1, 20, 14, 31, 9, 22, 18, 29, 7, 28, 12, 35, 3, 26,
];
const REDS: [u8; 18] = [1, 3, 5, 7, 9, 12, 14, 16, 18, 19, 21, 23, 25, 27, 30, 32, 34, 36];
/// The numbers, the three dozens, then 1-18, even, red, black, odd, 19-36.
pub const SPOTS: usize = 46;
const DOZENS: usize = 37;
const SIDES: usize = 40;
/// How long the wheel turns, in seconds, and when the ball is in its pocket.
const TURN: f32 = 6.0;
const HOME: f32 = 0.86;
const LAST: usize = 5;

const PINK: u32 = 0xf0447c;
const GREEN: u32 = 0x17a76b;
const REDDISH: u32 = 0xd92c3a;
const BLACK: u32 = 0x141a2e;
const YELLOW: u32 = 0xf5b82e;
const PALE: u32 = 0xc3cde6;
const NAVY: u32 = 0x0a1122;

pub fn is_red(n: u8) -> bool {
    REDS.contains(&n)
}

/// What a spot gives back for each dollar on it, its own dollar with it.
pub fn back(spot: usize, n: u8) -> i64 {
    if spot < DOZENS {
        return if spot == usize::from(n) { 36 } else { 0 };
    }
    if n == 0 {
        return 0;
    }
    if spot < SIDES {
        return if (usize::from(n) - 1) / 12 == spot - DOZENS { 3 } else { 0 };
    }
    let won = match spot - SIDES {
        0 => n <= 18,
        1 => n % 2 == 0,
        2 => is_red(n),
        3 => !is_red(n),
        4 => n % 2 == 1,
        _ => n >= 19,
    };
    if won { 2 } else { 0 }
}

pub(super) struct Turn {
    since: Instant,
    n: u8,
    win: i64,
    /// Pockets the ball passed, and whether it dropped, as heard.
    heard: (usize, bool),
}

pub(super) struct Layout {
    pub(super) spots: [i64; SPOTS],
    /// The cursor: rows 0-2 numbers (column 0 is the zero), 3 the dozens,
    /// 4 the even chances, 5 the buttons.
    at: (usize, usize),
    pub(super) turn: Option<Turn>,
    /// The number and what came back, until he plays on.
    pub(super) ended: Option<(u8, i64)>,
    last: Vec<u8>,
}

impl Layout {
    pub(super) fn new() -> Layout {
        Layout { spots: [0; SPOTS], at: (4, 2), turn: None, ended: None, last: Vec::new() }
    }

    pub(super) fn clear(&mut self) {
        (self.spots, self.ended, self.turn) = ([0; SPOTS], None, None);
    }

    pub(super) fn cursor(&self) -> (usize, usize) {
        self.at
    }

    fn total(&self) -> i64 {
        self.spots.iter().sum()
    }

    fn spot(&self) -> Option<usize> {
        match self.at {
            (0..=2, 0) => Some(0),
            (r @ 0..=2, c) => Some((c - 1) * 3 + 3 - r),
            (3, c) => Some(DOZENS + c),
            (4, c) => Some(SIDES + c),
            _ => None,
        }
    }

    /// The cursor goes to what lies nearest in the next row.
    fn go(&mut self, act: u32) {
        const COLUMNS: [usize; 6] = [13, 13, 13, 3, 6, 3];
        let (r, c) = self.at;
        if act & LEFT != 0 {
            self.at.1 = (c + COLUMNS[r] - 1) % COLUMNS[r];
        } else if act & RIGHT != 0 {
            self.at.1 = (c + 1) % COLUMNS[r];
        } else if act & (UP | DOWN) != 0 {
            let next = if act & UP != 0 { (r + 5) % 6 } else { (r + 1) % 6 };
            if r < 3 && next < 3 {
                self.at = (next, c);
                return;
            }
            // Where the middle of the column is, over the table's width.
            let x = match r {
                0..=2 => (c as f32 - 0.5).max(0.0) / 12.0,
                _ => (c as f32 + 0.5) / COLUMNS[r] as f32,
            };
            self.at = (next, if next < 3 { 1 + ((x * 12.0) as usize).min(11) } else { ((x * COLUMNS[next] as f32) as usize).min(COLUMNS[next] - 1) });
        }
    }
}

/// The middle of a spot on the screen, and its half size.
fn place(spot: usize) -> [f32; 4] {
    const K: f32 = 320.0 / 360.0;
    const CELL: f32 = 24.7;
    let [x, y, w, h] = if spot == 0 {
        [31.0, 432.5, 11.0, 46.5]
    } else if spot < DOZENS {
        let (c, r) = ((spot - 1) / 3, 2 - (spot - 1) % 3);
        [42.0 + (c as f32 + 0.5) * CELL, 386.0 + (r as f32 + 0.5) * 31.0, CELL / 2.0, 15.5]
    } else if spot < SIDES {
        [42.0 + ((spot - DOZENS) as f32 * 4.0 + 2.0) * CELL, 491.5, CELL * 2.0, 12.5]
    } else {
        [42.0 + ((spot - SIDES) as f32 * 2.0 + 1.0) * CELL, 519.0, CELL, 15.0]
    };
    [x * K, y * K, w * K, h * K]
}

const BUTTONS: [[f32; 4]; 3] = [[10.7, 545.8, 74.7, 51.6], [90.7, 545.8, 138.6, 51.6], [234.7, 545.8, 74.6, 51.6]];

/// Seconds into a turn: the wheel's turn, the ball's place (degrees from the
/// top, clockwise) and how far out it is, in radii.
fn motion(n: u8, t: f32) -> (f32, f32, f32) {
    let k = (t / TURN).clamp(0.0, 1.0);
    let step = 360.0 / WHEEL.len() as f32;
    let pocket = WHEEL.iter().position(|x| *x == n).unwrap_or(0) as f32 * step;
    // The wheel ends with the number at the top.
    let wheel = -pocket - 430.0 * (1.0 - k).powi(2);
    let left = (1.0 - k / HOME).max(0.0);
    let ball = wheel + pocket + 1_900.0 * left * left;
    let fall = ((k - 0.62) / (HOME - 0.62)).clamp(0.0, 1.0);
    let hop = if fall > 0.0 && fall < 1.0 { (fall * std::f32::consts::PI * 3.0).sin().abs() * 0.05 * (1.0 - fall) } else { 0.0 };
    (wheel, ball, 0.87 - 0.32 * fall * fall + hop)
}

fn colour(n: u8) -> u32 {
    if n == 0 { GREEN } else if is_red(n) { REDDISH } else { BLACK }
}

fn said(n: u8) -> String {
    if n == 0 { "GREEN".into() } else { format!("{}, {}", if is_red(n) { "RED" } else { "BLACK" }, if n % 2 == 0 { "EVEN" } else { "ODD" }) }
}

impl App {
    pub(super) fn roulette(&mut self, act: u32, house: &mut dyn House, now: Instant) {
        if self.layout.turn.is_some() {
            if act & A != 0 {
                self.end_turn();
            }
            return;
        }
        if self.layout.ended.is_some() {
            if act & (A | B) != 0 {
                self.layout.ended = None;
                self.layout.at = (5, 1);
                if act & B != 0 {
                    self.layout.clear();
                    self.layout.at = (4, 2);
                }
            }
            return;
        }
        if act & B != 0 {
            self.layout.clear();
            (self.page, self.at) = (Page::Lobby, 2);
            return;
        }
        if act & A == 0 {
            return self.layout.go(act);
        }
        if let Some(spot) = self.layout.spot() {
            let most = self.bets()[self.bets().len() - 1];
            if self.layout.spots[spot] + self.bet_now() > most {
                self.say(format!("{} is the most on one spot.", dollars(most)), now);
                self.play(Sound::No);
            } else {
                self.layout.spots[spot] += self.bet_now();
                self.play(Sound::Chips);
            }
            return;
        }
        match self.layout.at.1 {
            0 => {
                self.layout.clear();
                self.play(Sound::Pick);
            }
            1 => self.turn(house, now),
            _ => {
                self.bet = (self.bet + 1) % self.bets().len();
                self.play(Sound::Pick);
            }
        }
    }

    pub(super) fn turn(&mut self, house: &mut dyn House, now: Instant) {
        let bet = self.layout.total();
        if bet == 0 {
            self.say("Put a chip on the table first.", now);
            self.play(Sound::No);
            return;
        }
        if !self.stake(bet, house, now) {
            return;
        }
        let n = self.rng.below(37) as u8;
        let win: i64 = self.layout.spots.iter().enumerate().map(|(s, on)| on * back(s, n)).sum();
        house.log(&format!("roulette: {} on the table, {n}, {} back", dollars(bet), dollars(win)));
        // (Paid at once, shown when the ball is down: leaving loses nothing.)
        self.layout.turn = Some(Turn { since: now, n, win, heard: (0, false) });
        self.said = None;
        self.hidden += win;
        self.win(win, house);
    }

    pub(super) fn end_turn(&mut self) {
        let Some(t) = self.layout.turn.take() else { return };
        self.hidden -= t.win;
        self.layout.ended = Some((t.n, t.win));
        self.layout.last.insert(0, t.n);
        self.layout.last.truncate(LAST);
        let bet = self.layout.total();
        self.play(match t.win {
            0 => Sound::Lose,
            w if w == bet => Sound::Even,
            w if w >= 10 * bet => Sound::Big,
            w if w > bet => Sound::Win,
            _ => Sound::Chips,
        });
        self.dirty = true;
    }

    pub(super) fn step_turn(&mut self, now: Instant) {
        let Some(turn) = &mut self.layout.turn else { return };
        self.dirty = true;
        let t = now.saturating_duration_since(turn.since).as_secs_f32();
        if t >= TURN + 0.4 {
            return self.end_turn();
        }
        let (wheel, ball, _) = motion(turn.n, t);
        // Beside every sixth pocket, or each one as it slows.
        let passed = ((ball - wheel) / if t < TURN * 0.5 { 60.0 } else { 20.0 }) as usize;
        let down = t >= TURN * HOME;
        let heard = std::mem::replace(&mut turn.heard, (passed, down));
        if down && !heard.1 {
            self.play(Sound::Stop);
        } else if !down && passed != heard.0 {
            self.play(Sound::Tick);
        }
    }

    fn chip(&self, c: &mut Canvas, x: f32, y: f32, on: i64) {
        let ink = if on >= 10_000 { 0x7a3fd0 } else if on >= 1_000 { 0x0f9c98 } else if on >= 500 { 0xe8323f } else { YELLOW };
        c.disc(x + 1.0, y + 2.0, 10.4, NAVY, 0.8);
        c.disc(x, y, 10.4, NAVY, 1.0);
        c.disc(x, y, 9.0, ink, 1.0);
        for k in 0..8 {
            let a = (k as f32 * 45.0 + 22.5).to_radians();
            c.disc(x + a.sin() * 7.6, y - a.cos() * 7.6, 1.5, WHITE, 1.0);
        }
        c.disc(x, y, 6.6, 0xffffff, 1.0);
        let line = if on >= 1_000 { short(on) } else { dollars(on) };
        c.label(x, y, 7.4, NAVY, line.trim_start_matches('$'), 12.0, 1);
    }

    pub(super) fn draw_roulette(&self, c: &mut Canvas, now: Instant) {
        c.backdrop(ROULETTE);
        let l = &self.layout;
        let big = l.turn.is_some() || l.ended.is_some();
        c.clip(0.0, 323.5);
        if big {
            c.backdrop(MOONLIGHT);
            let (n, t) = match (&l.turn, l.ended) {
                (Some(t), _) => (t.n, now.saturating_duration_since(t.since).as_secs_f32()),
                (_, Some((n, _))) => (n, TURN),
                _ => (0, TURN),
            };
            let (wheel, ball, out) = motion(n, t);
            let (x, y, r) = (160.0, 254.0, 206.0);
            c.wheel(x, y, r, wheel);
            let (s, k) = ball.to_radians().sin_cos();
            let (bx, by) = (x + s * r * out, y - k * r * out);
            c.disc(bx + 1.2, by + 2.0, 8.8, NAVY, 0.7);
            c.disc(bx, by, 8.8, NAVY, 1.0);
            c.disc(bx, by, 7.4, 0xffffff, 1.0);
        } else {
            c.disc(163.0, 238.0, 123.0, 0x05070f, 0.5);
            c.wheel(160.0, 233.0, 122.5, -34.0);
        }
        c.unclip();
        c.rect(0.0, 323.5, 320.0, 2.7, 0.0, YELLOW, 1.0);
        if big && !l.last.is_empty() {
            // The last numbers, the newest first.
            let w = 13.0 + l.last.len() as f32 * 26.2;
            let x = 160.0 - w / 2.0;
            c.rect(x - 1.5, 27.5, w + 3.0, 30.0, 8.0, YELLOW, 1.0);
            c.rect(x, 29.0, w, 27.0, 7.0, NAVY, 1.0);
            for (i, &n) in l.last.iter().enumerate() {
                let x = x + 8.0 + i as f32 * 26.2;
                c.rect(x, 33.0, 23.0, 19.0, 4.0, if n != 0 && !is_red(n) { 0x2a3b66 } else { colour(n) }, 1.0);
                c.label(x + 11.5, 42.5, 12.5, WHITE, &n.to_string(), 21.0, 1);
            }
        }
        if let Some((n, win)) = l.ended {
            c.rect(73.5, 223.5, 173.0, 87.0, 11.5, YELLOW, 1.0);
            c.rect(76.0, 226.0, 168.0, 82.0, 9.0, NAVY, 1.0);
            c.rect(84.5, 234.5, 60.0, 65.0, 8.0, WHITE, 1.0);
            c.rect(86.5, 236.5, 56.0, 61.0, 6.5, colour(n), 1.0);
            c.label(114.5, 267.0, 40.0, 0xffffff, &n.to_string(), 52.0, 1);
            c.label(194.5, 243.0, 11.5, PALE, &said(n), 90.0, 1);
            if win > 0 {
                c.label(194.5, 267.0, 25.0, YELLOW, &dollars(win), 92.0, 1);
                c.label(194.5, 291.0, 11.5, 0xffffff, if win > l.total() { "YOU WON" } else { "BACK TO YOU" }, 90.0, 1);
            } else {
                c.label(194.5, 272.0, 17.0, PALE, "NO WIN", 90.0, 1);
            }
        }
        // The chips on the table; the winning spots ringed.
        let ring = |c: &mut Canvas, [x, y, w, h]: [f32; 4], ink: u32| {
            c.frame(x - w - 2.4, y - h - 2.4, w * 2.0 + 4.8, h * 2.0 + 4.8, 3.4, 0xffffff);
            c.frame(x - w - 1.7, y - h - 1.7, w * 2.0 + 3.4, h * 2.0 + 3.4, 2.2, ink);
        };
        if let Some((n, _)) = l.ended {
            ring(c, place(usize::from(n)), YELLOW);
            for s in (DOZENS..SPOTS).filter(|&s| l.spots[s] > 0 && back(s, n) > 0) {
                ring(c, place(s), YELLOW);
            }
        }
        for (s, &on) in l.spots.iter().enumerate().filter(|x| *x.1 > 0) {
            let [x, y, w, _] = place(s);
            self.chip(c, if (DOZENS..SIDES).contains(&s) { x + w - 13.0 } else { x }, y, on);
        }
        if !big {
            match l.spot() {
                Some(s) => ring(c, place(s), PINK),
                None => {
                    let [x, y, w, h] = BUTTONS[l.at.1];
                    ring(c, [x + w / 2.0, y + h / 2.0, w / 2.0, h / 2.0], YELLOW);
                }
            }
        }
        let [x, y, w, _] = BUTTONS[2];
        c.label(x + w / 2.0, y + 16.0, 11.5, 0xd6f3f1, "CHIP", 60.0, 1);
        c.label(x + w / 2.0, y + 34.0, 19.0, 0xffffff, &if self.bet_now() >= 10_000 { short(self.bet_now()) } else { dollars(self.bet_now()) }, 66.0, 1);
        if l.turn.is_some() {
            for [x, y, w, h] in BUTTONS {
                c.rect(x, y, w, h + 4.4, 10.6, 0x0f1a35, 0.55);
            }
        }
        self.boxes(c, 518.6, l.total(), l.ended.map_or(0, |e| e.1), l.turn.is_none());
        let keys: &[(&str, &str)] = match (&l.turn, l.ended) {
            (Some(_), _) => &[("A", "SKIP")],
            (_, Some(_)) => &[("A", "SAME BETS"), ("B", "CLEAR THE TABLE")],
            _ => &[("\u{25c4}\u{25ba}", "MOVE"), ("A", "CHOOSE"), ("B", "BACK")],
        };
        self.keys(c, keys);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_spot_keeps_one_part_in_37() {
        for spot in 0..SPOTS {
            assert_eq!((0..37).map(|n| back(spot, n)).sum::<i64>(), 36, "{spot}");
        }
        let mut all = WHEEL.to_vec();
        all.sort_unstable();
        assert_eq!(all, (0..37).collect::<Vec<u8>>());
        // Red and black take turns round the wheel.
        assert!(WHEEL[1..].windows(2).all(|w| is_red(w[0]) != is_red(w[1])));
    }

    #[test]
    fn the_ball_ends_in_the_pocket_at_the_top() {
        for n in 0..37 {
            let (wheel, ball, out) = motion(n, TURN);
            assert!(ball.abs() < 0.01 && (out - 0.55).abs() < 0.01, "{n} {ball} {out}");
            let at = WHEEL.iter().position(|x| *x == n).unwrap() as f32 * 360.0 / 37.0;
            assert!((wheel + at).abs() < 0.01);
            // In the pocket, it goes round with the wheel.
            let (w, b, _) = motion(n, TURN * 0.92);
            assert!((b - w - at).abs() < 0.01);
        }
    }

    #[test]
    fn the_cursor_reaches_every_spot() {
        let mut seen = std::collections::HashSet::new();
        let mut l = Layout::new();
        let mut todo = vec![l.at];
        while let Some(at) = todo.pop() {
            if !seen.insert(at) {
                continue;
            }
            for act in [UP, DOWN, LEFT, RIGHT] {
                l.at = at;
                l.go(act);
                todo.push(l.at);
            }
        }
        let spots: std::collections::HashSet<_> = seen.iter().filter_map(|&at| { l.at = at; l.spot() }).collect();
        assert_eq!(spots.len(), SPOTS);
        assert!((0..3).all(|c| seen.contains(&(5, c))));
        l.at = (1, 9);
        assert_eq!(l.spot(), Some(26));
    }
}
