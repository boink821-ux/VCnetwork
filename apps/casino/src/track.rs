//! The race track's pages: the field and the bet, the race, how it ended.

use std::time::Instant;

use super::{A, App, B, DOWN, House, LEFT, Page, RIGHT, UP, dollars, step};
use crate::draw::*;
use crate::horses::{self, Pictures, RUNNERS, Race, Runner, SILKS, STEPS};
use crate::rng::Rng;
use crate::sound::Sound;

const SKY: u32 = 0x0c0f14;
const CARD: u32 = 0x181e26;
const PINK: u32 = 0xff6f8f;
const DIM: u32 = 0xa7b1ba;
/// The course on the screen's scale: how long it looks.
const LONG: f32 = 1_900.0;
/// They stand at the post this long.
const POST: f32 = 1.3;

struct Run {
    race: Race,
    since: Instant,
    win: i64,
    /// What was heard: the start, the last stretch, the hoof beats.
    heard: (bool, bool, usize),
}

pub(super) struct Track {
    field: [Runner; RUNNERS],
    number: u32,
    at: usize,
    run: Option<Run>,
    /// The race just run: the order, the bet, what came back.
    ended: Option<([usize; RUNNERS], i64, i64)>,
    art: Pictures,
}

impl Track {
    pub(super) fn new(rng: &mut Rng) -> Track {
        Track { field: horses::field(rng), number: 1 + rng.below(9), at: 0, run: None, ended: None, art: Pictures::new() }
    }

    /// On the lobby's row.
    pub(super) fn badge(&self, c: &mut Canvas, x: f32, y: f32) {
        c.rect(x - 19.5, y - 19.5, 39.0, 39.0, 8.0, 0xff7a6a, 1.0);
        c.sprite(&self.art.horses[1][2], x, y + 1.0, 45.0);
    }

    pub(super) fn leave(&mut self) {
        self.run = None;
    }
}

fn lerp(a: u32, b: u32, k: f32) -> u32 {
    (0..3).fold(0, |all, i| {
        let c = |v: u32| (v >> (16 - 8 * i) & 0xff) as f32;
        all << 8 | (c(a) + (c(b) - c(a)) * k).round() as u32
    })
}

fn sunset(k: f32) -> u32 {
    if k < 0.5 { lerp(0x5b1fb0, 0xff3d8b, k * 2.0) } else { lerp(0xff3d8b, 0xffb347, k * 2.0 - 1.0) }
}

impl App {
    pub(super) fn track(&mut self, act: u32, house: &mut dyn House, now: Instant) {
        if self.track.run.is_some() {
            // A again: how it ends, at once.
            if act & A != 0 {
                self.end_race();
            }
            return;
        }
        if act & B != 0 {
            self.track.ended = None;
            (self.page, self.at) = (Page::Lobby, 3);
            return;
        }
        if self.track.ended.is_some() {
            if act & A != 0 {
                self.track.ended = None;
                self.track.field = horses::field(&mut self.rng);
                self.track.number = self.track.number % 12 + 1;
                self.track.at = 0;
            }
            return;
        }
        self.track.at = step(self.track.at, RUNNERS, act & (UP | DOWN));
        self.change_bet(act & (LEFT | RIGHT));
        if act & A != 0 && self.stake(self.bet_now(), house, now) {
            let bet = self.bet_now();
            let mine = self.track.field[self.track.at];
            let order = horses::finish(&self.track.field, &mut self.rng);
            let first = self.track.field[order[0]];
            let win = if order[0] == self.track.at { mine.back(bet) } else { 0 };
            house.log(&format!("races: {} on {} at {}, {} won at {}, {} back", dollars(bet), mine.name, mine.odds(), first.name, first.odds(), dollars(win)));
            // (Paid at once, shown when they are home: leaving loses nothing.)
            self.track.run = Some(Run { race: Race::new(order, &mut self.rng), since: now, win, heard: (false, false, 0) });
            self.said = None;
            self.hidden += win;
            self.win(win, house);
            self.play(Sound::Post);
        }
    }

    fn end_race(&mut self) {
        if let Some(r) = self.track.run.take() {
            self.hidden -= r.win;
            let bet = self.bet_now();
            self.track.ended = Some((r.race.order, bet, r.win));
            self.play(match r.win {
                0 => Sound::Lose,
                w if w >= 8 * bet => Sound::Big,
                _ => Sound::Win,
            });
            self.dirty = true;
        }
    }

    pub(super) fn step_race(&mut self, now: Instant) {
        let Some(r) = &mut self.track.run else { return };
        self.dirty = true;
        let t = now.saturating_duration_since(r.since).as_secs_f32() - POST;
        if r.race.over(t) {
            return self.end_race();
        }
        if t < 0.0 {
            return;
        }
        let lead = r.race.place(r.race.standing(t)[0], t);
        let beat = (t * 5.6) as usize;
        let heard = std::mem::replace(&mut r.heard, (true, lead > 0.78, beat));
        if !heard.0 {
            self.play(Sound::Off);
        }
        if beat != heard.2 {
            self.play(Sound::Hoof);
        }
        if lead > 0.78 && !heard.1 {
            self.play(Sound::Crowd);
        }
    }

    fn line_card(&self, c: &mut Canvas, y: f32, h: f32) {
        c.rect(14.0, y, 292.0, h, 13.0, CARD, 1.0);
    }

    fn number(&self, c: &mut Canvas, x: f32, y: f32, r: f32, i: usize) {
        c.rect(x - r, y - r, 2.0 * r, 2.0 * r, r, SILKS[i], 1.0);
        c.text(x, y - r * 0.82, r * 1.15, 700, 0x14042e, &(i + 1).to_string(), 2.0 * r, 1);
    }

    pub(super) fn draw_track(&self, c: &mut Canvas, now: Instant) {
        c.rect(0.0, 0.0, 320.0, 640.0, 0.0, SKY, 1.0);
        if let Some(r) = &self.track.run {
            return self.draw_race(c, r, now.saturating_duration_since(r.since).as_secs_f32() - POST);
        }
        c.text(18.0, 34.0, 22.0, 700, WHITE, "Gator Downs", 170.0, 0);
        if self.room == 1 {
            c.text(18.0, 20.0, 10.5, 700, GOLD, "HIGH ROLLER", 140.0, 0);
        }
        c.text(302.0, 24.0, 11.5, 600, DIM, "Chips", 90.0, 2);
        c.text(302.0, 38.0, 17.0, 700, WHITE, &dollars((self.money.chips + self.owed - self.hidden).max(0)), 130.0, 2);
        self.banner(c);
        match self.track.ended {
            Some(end) => self.draw_ended(c, end),
            None => self.draw_field(c),
        }
        if let Some((line, _)) = &self.said {
            c.rect(14.0, 560.0, 292.0, 34.0, 8.0, PINK, 1.0);
            c.text(160.0, 568.0, 14.0, 600, 0x0c0f14, line, 276.0, 1);
        }
    }

    /// The horse in question, before the sun.
    fn banner(&self, c: &mut Canvas) {
        let (x, y, w, h) = (14.0, 70.0, 292.0, 118.0);
        let who = self.track.ended.map_or(self.track.at, |e| e.0[0]);
        c.rect(x, y, w, h, 14.0, 0x2a0f4f, 1.0);
        for i in 0..43 {
            // (The corners stay round.)
            let k = i as f32 / 43.0;
            let edge = if i < 7 { 14.0 - (196.0 - (14.0 - i as f32 * 2.0 - 1.0).powi(2)).max(0.0).sqrt() } else { 0.0 };
            c.rect(x + edge, y + i as f32 * 2.0, w - 2.0 * edge, 2.0, 0.0, sunset(k), 1.0);
        }
        c.clip(y, y + 86.0);
        c.rect(118.0, y + 38.0, 84.0, 84.0, 42.0, 0xffe9b0, 1.0);
        c.sprite(&self.track.art.palm, 52.0, y + 48.0, 84.0);
        c.sprite(&self.track.art.palm, 274.0, y + 56.0, 72.0);
        c.unclip();
        c.sprite(&self.track.art.horses[who][2], 160.0, y + 60.0, 116.0);
    }

    fn draw_field(&self, c: &mut Canvas) {
        c.text(18.0, 196.0, 13.0, 600, DIM, &format!("Race {}. Pick your horse.", self.track.number), 280.0, 0);
        for (i, r) in self.track.field.iter().enumerate() {
            let y = 220.0 + i as f32 * 50.0;
            if i == self.track.at {
                c.rect(14.0, y, 292.0, 46.0, 11.0, PINK, 1.0);
                c.rect(16.4, y + 2.4, 287.2, 41.2, 9.0, CARD, 1.0);
            }
            self.number(c, 37.0, y + 23.0, 12.0, i);
            c.text(58.0, y + 13.0, 15.5, 600, WHITE, r.name, 170.0, 0);
            c.text(293.0, y + 11.0, 18.0, 700, SILKS[i], &r.odds(), 60.0, 2);
        }
        let mine = self.track.field[self.track.at];
        self.line_card(c, 482.0, 66.0);
        c.text(28.0, 492.0, 15.0, 700, WHITE, "Your bet", 100.0, 0);
        c.text(293.0, 490.0, 18.0, 700, GOLD, &format!("\u{25c4}  {}  \u{25ba}", dollars(self.bet_now())), 170.0, 2);
        c.text(28.0, 519.0, 13.0, 400, DIM, &format!("{} to win", mine.name), 150.0, 0);
        c.text(293.0, 519.0, 13.5, 600, 0x7cc0ff, &format!("Pays {}", dollars(mine.back(self.bet_now()))), 120.0, 2);
        c.text(18.0, 604.0, 13.0, 600, DIM, "A  Bet", 80.0, 0);
        c.text(160.0, 604.0, 13.0, 600, DIM, "\u{25c4} \u{25ba}  Change bet", 130.0, 1);
        c.text(302.0, 604.0, 13.0, 600, DIM, "B  Back", 80.0, 2);
    }

    fn draw_ended(&self, c: &mut Canvas, (order, bet, back): ([usize; RUNNERS], i64, i64)) {
        c.text(18.0, 196.0, 13.0, 600, DIM, &format!("Race {}, the result", self.track.number), 280.0, 0);
        for (k, i) in order.into_iter().enumerate() {
            let y = 220.0 + k as f32 * 50.0;
            let mine = i == self.track.at;
            if mine {
                c.rect(14.0, y, 292.0, 46.0, 11.0, CARD, 1.0);
            }
            c.text(34.0, y + 13.0, 15.0, 700, if k == 0 { GOLD } else { DIM }, ["1st", "2nd", "3rd", "4th", "5th"][k], 34.0, 1);
            self.number(c, 68.0, y + 23.0, 11.0, i);
            c.text(88.0, y + if mine { 6.0 } else { 13.0 }, 15.0, 600, if k == 0 { WHITE } else { 0xc9d0d6 }, self.track.field[i].name, 145.0, 0);
            if mine {
                c.text(88.0, y + 26.0, 11.5, 600, PINK, "Your horse", 140.0, 0);
            }
            c.text(293.0, y + 12.0, 16.0, 700, SILKS[i], &self.track.field[i].odds(), 60.0, 2);
        }
        self.line_card(c, 482.0, 66.0);
        let (line, ink) = if back > 0 { (format!("You won {}!", dollars(back - bet)), GOLD) } else { (format!("You lost {}", dollars(bet)), WHITE) };
        c.text(160.0, 491.0, 21.0, 700, ink, &line, 270.0, 1);
        let line = if back > 0 { format!("{} paid out with your bet", dollars(back)) } else { "There is always the next one.".into() };
        c.text(160.0, 521.0, 13.0, 400, DIM, &line, 270.0, 1);
        c.text(18.0, 604.0, 13.0, 600, DIM, "A  Next race", 120.0, 0);
        c.text(302.0, 604.0, 13.0, 600, DIM, "B  Back", 80.0, 2);
    }

    fn draw_race(&self, c: &mut Canvas, r: &Run, t: f32) {
        let ran = t.max(0.0);
        let standing = r.race.standing(ran);
        let lead = r.race.place(standing[0], ran);
        // The leader moves up the screen, then the course goes by.
        let front = 78.0 + 146.0 * (lead / 0.12).min(1.0) + 40.0 * ((lead - 0.93) / 0.07).clamp(0.0, 1.0);
        let gone = lead * LONG - front;
        for i in 0..58 {
            c.rect(0.0, i as f32 * 4.0, 320.0, 4.0, 0.0, sunset(i as f32 / 58.0), 1.0);
        }
        c.clip(0.0, 232.0);
        c.rect(160.0, 112.0, 126.0, 126.0, 63.0, 0xffe9b0, 1.0);
        // Towers far off, palms nearer: each goes by at its own pace.
        let pass = |every: f32, pace: f32, k: usize| (k as f32 * every - gone * pace).rem_euclid(every * 9.0) - every;
        for (k, (w, h)) in [(34.0, 70.0), (22.0, 104.0), (40.0, 56.0), (26.0, 88.0), (30.0, 48.0), (22.0, 78.0), (38.0, 40.0), (28.0, 92.0), (36.0, 60.0)].into_iter().enumerate() {
            c.rect(pass(44.0, 0.05, k), 232.0 - h, w, h, 0.0, 0x5a1f7a, 1.0);
        }
        for k in 0..9 {
            c.sprite(&self.track.art.palm, pass(92.0, 0.35, k), 164.0 + (k % 3) as f32 * 7.0, 128.0);
        }
        c.unclip();
        c.text(16.0, 22.0, 17.0, 700, WHITE, &format!("Race {}", self.track.number), 120.0, 0);
        let line = if t < 0.0 { "At the post" } else if lead < 0.12 { "And they're off!" } else if lead > 0.78 { "The final stretch!" } else { "" };
        c.text(304.0, 22.0, 15.0, 700, WHITE, line, 170.0, 2);
        c.rect(0.0, 230.0, 320.0, 22.0, 0.0, 0x4f7a3a, 1.0);
        c.rect(0.0, 230.0, 320.0, 6.0, 0.0, WHITE, 1.0);
        for k in 0..10 {
            c.rect((k as f32 * 40.0 - gone).rem_euclid(400.0) - 40.0, 232.0, 4.0, 18.0, 0.0, WHITE, 1.0);
        }
        const TOP: f32 = 252.0;
        const LANE: f32 = 54.0;
        for i in 0..RUNNERS {
            let y = TOP + i as f32 * LANE;
            c.rect(0.0, y, 320.0, LANE, 0.0, if i % 2 == 0 { 0x7a3f2f } else { 0x86472f }, 1.0);
            for k in 0..6 {
                // Marks on the ground, so the speed shows.
                c.rect((k as f32 * 70.0 + i as f32 * 31.0 - gone).rem_euclid(420.0) - 40.0, y + 46.0, 26.0, 2.0, 1.0, 0xd9a883, 0.35);
            }
        }
        let line = LONG - gone;
        for k in 0..40 {
            let (x, y) = (line + 26.0 + (k % 2) as f32 * 8.0, TOP + k as f32 * LANE * RUNNERS as f32 / 40.0);
            if (-20.0..330.0).contains(&x) {
                c.rect(x, y, 8.0, LANE * RUNNERS as f32 / 40.0, 0.0, WHITE, 1.0);
            }
        }
        for i in 0..RUNNERS {
            let (y, p) = (TOP + i as f32 * LANE, r.race.place(i, ran));
            let x = p * LONG - gone;
            let stride = if t < 0.0 { 0 } else { (ran * 2.8 * STEPS as f32 + i as f32 * 3.0) as usize % STEPS };
            c.rect(x - 24.0, y + 45.0, 52.0, 4.0, 2.0, 0x2b120c, 0.35);
            c.sprite(&self.track.art.horses[i][stride], x, y + 17.0, 72.0);
            if i == self.track.at {
                c.rect(0.0, y, 4.0, LANE, 0.0, SILKS[i], 1.0);
            }
            self.number(c, 17.0, y + 14.0, 9.0, i);
        }
        self.line_card(c, 532.0, 58.0);
        for (k, i) in standing.into_iter().take(2).enumerate() {
            let y = 539.0 + k as f32 * 23.0;
            c.text(28.0, y, 15.0, 700, if k == 0 { WHITE } else { DIM }, &format!("{}  {}", ["1st", "2nd"][k], self.track.field[i].name), 190.0, 0);
            if i == self.track.at {
                c.text(293.0, y, 14.0, 700, GOLD, "yours", 60.0, 2);
            }
        }
        c.text(160.0, 604.0, 13.0, 600, DIM, "A  Skip to the finish", 200.0, 1);
    }
}

/// For a test: a race's time.
#[cfg(test)]
pub(super) const WHOLE: std::time::Duration = std::time::Duration::from_millis(17_000);
