//! The sportsbook: one game a day for each sport, drawn from the day itself,
//! and one bet on each: who wins. The game is then played in a few seconds
//! on the same page. Teams of the game's world, with crests of the mod's own.

use std::time::Instant;

use super::{A, App, B, House, LEFT, Page, RIGHT, UP, DOWN, dollars};
use crate::draw::*;
use crate::rng::Rng;
use crate::sound::Sound;

struct Team {
    city: &'static str,
    name: &'static str,
}

const fn team(city: &'static str, name: &'static str) -> Team {
    Team { city, name }
}

/// In the order of art/crests.bin.
const TEAMS: [Team; 17] = [
    team("Vice City", "Manatees"), team("Vice City", "Mambas"), team("Ambrosia", "Copperheads"), team("LS", "Pounders"), team("Liberty City", "Wrath"),
    team("Vice City", "Narcos"), team("Los Santos", "Panic"), team("Los Santos", "Shrimps"), team("Liberty City", "Penetrators"),
    team("Vice City", "Flamingos"), team("Los Santos", "Corkers"), team("Los Santos", "Saints"), team("LS", "Squeezers"), team("Liberty City", "Swingers"),
    team("Club de Futbol", "Vice City CF"), team("LS", "Jardineros"), team("LS", "Benders"),
];

/// Its name, its first team and how many, and how many of them are Leonida's.
const SPORTS: [(&str, usize, usize, usize); 4] = [("Football", 0, 5, 3), ("Basketball", 5, 4, 1), ("Baseball", 9, 5, 1), ("Soccer", 14, 3, 1)];
/// How long a game takes on the page, in seconds.
const PLAYS: f32 = 14.0;

const NAVY: u32 = 0x0f1a35;
const PANEL: u32 = 0x182648;
const KEY: u32 = 0x22345f;
const DEEP: u32 = 0x070d1d;
const YELLOW: u32 = 0xf5b82e;
const PALE: u32 = 0xc3cde6;
const PINK: u32 = 0xf0447c;
const GREEN: u32 = 0x24d07a;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Bet {
    side: usize,
    stake: i64,
    back: i64,
    score: [u32; 2],
    since: Instant,
    /// Its end was shown (and heard).
    ended: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Game {
    teams: [usize; 2],
    /// How likely the first one wins, of 1000.
    first: u32,
    odds: [i64; 2],
    bet: Option<Bet>,
}

pub(super) struct Book {
    /// The day and the load the games are of.
    of: (u32, u32),
    games: [Game; 4],
    /// Two picks to a game.
    at: usize,
}

/// American odds for a chance of `p` in 1000, the house keeping about 5 %,
/// rounded down to fives.
fn odds(p: u32) -> i64 {
    let gain = 950.0 / f64::from(p) - 1.0;
    if gain >= 1.0 { (gain * 20.0).floor() as i64 * 5 } else { -((20.0 / gain).ceil() as i64 * 5) }
}

/// What a won bet gives back, the stake with it.
fn back(stake: i64, odds: i64) -> i64 {
    stake + if odds > 0 { stake * odds / 100 } else { stake * 100 / -odds }
}

fn signed(odds: i64) -> String {
    if odds > 0 { format!("+{odds}") } else { odds.to_string() }
}

fn games(day: u32) -> [Game; 4] {
    std::array::from_fn(|s| {
        let mut rng = Rng::from_seed(u64::from(day).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ (s as u64 + 1).wrapping_mul(0xd1b5_4a32_d192_ed03));
        for _ in 0..4 {
            rng.below(1000);
        }
        let (_, from, n, ours) = SPORTS[s];
        let home = rng.below(ours as u32) as usize;
        let other = (home + 1 + rng.below(n as u32 - 1) as usize) % n;
        let mut teams = [from + home, from + other];
        if rng.below(2) == 1 {
            teams.swap(0, 1);
        }
        let first = 320 + rng.below(361);
        Game { teams, first, odds: [odds(first), odds(1000 - first)], bet: None }
    })
}

/// A final score of the sport, `won` the side that won.
fn score(sport: usize, won: usize, rng: &mut Rng) -> [u32; 2] {
    let (high, low) = match sport {
        0 => {
            let high = [17, 20, 23, 24, 27, 30, 31, 34, 38][rng.below(9) as usize];
            (high, *[3, 7, 10, 13, 14, 16, 17, 20, 21, 24, 27].iter().filter(|x| **x < high).nth(rng.below(11) as usize % [3u32, 7, 10, 13, 14, 16, 17, 20, 21, 24, 27].iter().filter(|x| **x < high).count()).unwrap_or(&10))
        }
        1 => {
            let high = 98 + rng.below(28);
            (high, high - 1 - rng.below(17))
        }
        2 => {
            let high = 2 + rng.below(8);
            (high, rng.below(high))
        }
        _ => {
            let high = 1 + rng.below(4);
            (high, rng.below(high))
        }
    };
    if won == 0 { [high, low] } else { [low, high] }
}

/// The score `k` (0-1) of the way through: both go up in the sport's steps.
fn sofar(sport: usize, end: [u32; 2], k: f32) -> [u32; 2] {
    std::array::from_fn(|i| {
        let step = [7, 2, 1, 1][sport];
        // The sides do not score at the same moments.
        let k = (k * 1.06 - if i == 0 { 0.02 } else { 0.05 }).clamp(0.0, 1.0);
        if k >= 1.0 { end[i] } else { ((end[i] as f32 * k) as u32 / step * step).min(end[i]) }
    })
}

fn clock(sport: usize, k: f32) -> String {
    let q = ["1ST", "2ND", "3RD", "4TH"];
    match sport {
        0 | 1 => {
            let minutes = [15.0, 12.0][sport];
            let left = (minutes * 60.0 * (1.0 - (k * 4.0).fract())) as u32;
            format!("{} {}:{:02}", q[((k * 4.0) as usize).min(3)], left / 60, left % 60)
        }
        2 => format!("INNING {}", ((k * 9.0) as u32 + 1).min(9)),
        _ => format!("{} MIN", ((k * 90.0) as u32 + 1).min(90)),
    }
}

impl Book {
    pub(super) fn new() -> Book {
        Book { of: (0, 0), games: games(0), at: 0 }
    }

    pub(super) fn cursor(&self) -> usize {
        self.at
    }

    fn sync(&mut self, day: u32, world: u32) -> bool {
        let new = self.of != (day, world);
        if new {
            (self.of, self.games) = ((day, world), games(day));
        }
        new
    }

    /// What is won and not shown yet; all of it is shown now.
    pub(super) fn leave(&mut self) {
        for b in self.games.iter_mut().filter_map(|g| g.bet.as_mut()) {
            b.ended = true;
        }
    }
}

impl App {
    pub(super) fn sports(&mut self, act: u32, house: &mut dyn House, now: Instant) {
        self.day_games();
        if act & B != 0 {
            self.end_games();
            (self.page, self.at) = (Page::Lobby, 4);
            return;
        }
        self.change_bet(act & (LEFT | RIGHT));
        if act & UP != 0 {
            self.book.at = (self.book.at + 7) % 8;
        } else if act & DOWN != 0 {
            self.book.at = (self.book.at + 1) % 8;
        }
        if act & A == 0 {
            return;
        }
        let (sport, side) = (self.book.at / 2, self.book.at % 2);
        let game = self.book.games[sport];
        match game.bet {
            Some(b) if !b.ended => return self.end_game(sport),
            Some(_) => {
                self.say("One bet a day on each sport. New games at midnight.", now);
                return self.play(Sound::No);
            }
            None => {}
        }
        let stake = self.bet_now();
        if !self.stake(stake, house, now) {
            return;
        }
        let won = usize::from(self.rng.below(1000) >= game.first);
        let back = if won == side { back(stake, game.odds[side]) } else { 0 };
        let score = score(sport, won, &mut self.rng);
        house.log(&format!("sports: {} on the {} at {}, {score:?}, {} back", dollars(stake), TEAMS[game.teams[side]].name, signed(game.odds[side]), dollars(back)));
        // (Paid at once, shown at the end: leaving loses nothing.)
        self.book.games[sport].bet = Some(Bet { side, stake, back, score, since: now, ended: false });
        self.said = None;
        self.hidden += back;
        self.win(back, house);
        self.play(Sound::Crowd);
    }

    /// Another day or save has its own games.
    fn day_games(&mut self) {
        if self.book.of != (self.money.day, self.money.world) {
            self.end_games();
            self.book.sync(self.money.day, self.money.world);
            self.dirty = true;
        }
    }

    fn end_game(&mut self, sport: usize) {
        if let Some(b) = self.book.games[sport].bet.as_mut().filter(|b| !b.ended) {
            b.ended = true;
            let (back, stake) = (b.back, b.stake);
            self.hidden = (self.hidden - back).max(0);
            self.play(if back == 0 { Sound::Lose } else if back >= 3 * stake { Sound::Big } else { Sound::Win });
            self.dirty = true;
        }
    }

    pub(super) fn end_games(&mut self) {
        for b in self.book.games.iter_mut().filter_map(|g| g.bet.as_mut()).filter(|b| !b.ended) {
            b.ended = true;
            self.hidden = (self.hidden - b.back).max(0);
        }
    }

    pub(super) fn step_sports(&mut self, now: Instant) {
        if self.page != Page::Sports {
            return;
        }
        // (Not while one is played: it is seen to its end first.)
        let live = |b: &Bet| !b.ended;
        if !self.book.games.iter().any(|g| g.bet.as_ref().is_some_and(live)) {
            self.day_games();
            return;
        }
        self.dirty = true;
        for s in 0..4 {
            if self.book.games[s].bet.is_some_and(|b| !b.ended && now.saturating_duration_since(b.since).as_secs_f32() >= PLAYS) {
                self.end_game(s);
            }
        }
    }

    pub(super) fn draw_sports(&self, c: &mut Canvas, now: Instant) {
        c.rect(0.0, 0.0, 320.0, 640.0, 0.0, NAVY, 1.0);
        c.rect(0.0, 0.0, 320.0, 76.0, 0.0, PANEL, 1.0);
        c.rect(0.0, 75.0, 320.0, 2.2, 0.0, YELLOW, 1.0);
        c.label(17.0, 45.0, 25.0, 0xffffff, "Sportsbook", 160.0, 0);
        c.label(17.0, 64.0, 11.5, PALE, "Today's games. Who wins?", 170.0, 0);
        c.label(303.0, 35.0, 10.5, PALE, "CHIPS", 80.0, 2);
        c.label(303.0, 54.0, 20.0, YELLOW, &dollars((self.money.chips + self.owed - self.hidden).max(0)), 120.0, 2);
        for (s, g) in self.book.games.iter().enumerate() {
            let y = 85.0 + s as f32 * 107.0;
            let here = self.book.at / 2 == s;
            if here {
                c.rect(8.5, y - 2.5, 303.0, 106.0, 13.0, YELLOW, 1.0);
            }
            c.rect(11.0, y, 298.0, 101.0, 11.0, PANEL, 1.0);
            c.label(23.0, y + 13.0, 12.0, PALE, SPORTS[s].0, 120.0, 0);
            let (k, shown) = match g.bet {
                Some(b) if !b.ended => {
                    let k = (now.saturating_duration_since(b.since).as_secs_f32() / PLAYS).min(1.0);
                    (k, Some(sofar(s, b.score, k)))
                }
                Some(b) => (1.0, Some(b.score)),
                None => (0.0, None),
            };
            match g.bet {
                Some(b) if !b.ended => {
                    c.rect(214.0, y + 5.0, 86.0, 17.0, 5.0, 0xe8323f, 1.0);
                    c.label(257.0, y + 13.5, 11.0, 0xffffff, &clock(s, k), 80.0, 1);
                }
                Some(b) => {
                    let (line, ink) = if b.back > 0 { (format!("WON {}", dollars(b.back)), GREEN) } else { ("LOST".to_owned(), 0xff7f86) };
                    c.label(300.0, y + 13.5, 14.0, ink, &format!("FINAL   {line}"), 170.0, 2);
                }
                None => c.label(300.0, y + 13.0, 12.0, PALE, "Today", 80.0, 2),
            }
            for (i, &t) in g.teams.iter().enumerate() {
                let y = y + 24.0 + i as f32 * 37.0;
                c.sprite(&self.art.crests[t], 38.0, y + 17.0, 34.0);
                c.label(62.0, y + 9.5, 10.5, 0x9aa8cc, TEAMS[t].city, 130.0, 0);
                c.label(62.0, y + 23.5, 16.5, 0xffffff, TEAMS[t].name, 130.0, 0);
                let mine = g.bet.is_some_and(|b| b.side == i);
                if mine {
                    c.label(212.0, y + 17.0, 10.5, YELLOW, "YOUR BET", 60.0, 2);
                }
                match shown {
                    Some(p) => c.label(289.0, y + 17.0, 28.0, if g.bet.is_some_and(|b| b.ended) && p[i] < p[1 - i] { 0x7f8cb0 } else { 0xffffff }, &p[i].to_string(), 60.0, 2),
                    None => {
                        let on = self.book.at == s * 2 + i;
                        c.rect(224.0, y + 1.0, 76.0, 32.0, 7.0, if on { YELLOW } else { KEY }, 1.0);
                        c.label(262.0, y + 17.0, 18.0, if on { DEEP } else { 0xffffff }, &signed(g.odds[i]), 70.0, 1);
                    }
                }
            }
        }
        let g = &self.book.games[self.book.at / 2];
        let pays = match g.bet { Some(b) => (b.stake, back(b.stake, g.odds[b.side])), None => (self.bet_now(), back(self.bet_now(), g.odds[self.book.at % 2])) };
        for (x, head, n, ink) in [(11.0, "BET", pays.0, 0xffffff), (163.0, "PAYS", pays.1, YELLOW)] {
            c.rect(x, 516.0, 146.0, 41.0, 9.0, YELLOW, 1.0);
            c.rect(x + 1.8, 517.8, 142.4, 37.4, 7.4, DEEP, 1.0);
            c.label(x + 73.0, 525.0, 10.0, YELLOW, head, 100.0, 1);
            c.label(x + 73.0, 542.0, 19.5, ink, &dollars(n), 134.0, 1);
        }
        let (button, live) = match g.bet { None => ("PLACE BET", true), Some(b) if !b.ended => ("SKIP TO THE END", true), Some(_) => ("NEW GAMES AT MIDNIGHT", false) };
        c.rect(11.0, 570.0, 298.0, 38.0, 10.0, if live { 0x9c1f4c } else { 0x1a2443 }, 1.0);
        c.rect(11.0, 566.0, 298.0, 38.0, 10.0, if live { PINK } else { KEY }, 1.0);
        c.label(160.0, 585.0, if live { 23.0 } else { 16.0 }, if live { 0xffffff } else { PALE }, button, 280.0, 1);
        self.keys(c, &[("\u{25c4}\u{25ba}", "BET"), ("A", if g.bet.is_some_and(|b| !b.ended) { "SKIP" } else { "PLACE" }), ("B", "BACK")]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_day_has_one_fair_game_for_each_sport() {
        let mut seen = std::collections::HashSet::new();
        for day in 0..3_000 {
            let all = games(day);
            assert_eq!(all, games(day));
            for (g, (_, from, n, ours)) in all.iter().zip(SPORTS) {
                assert!(g.teams[0] != g.teams[1] && g.teams.iter().all(|t| (from..from + n).contains(t)));
                assert!(g.teams.iter().any(|t| *t < from + ours));
                g.teams.iter().for_each(|t| { seen.insert(*t); });
                for (p, o) in [(g.first, g.odds[0]), (1000 - g.first, g.odds[1])] {
                    let kept = f64::from(p) / 1000.0 * back(100_000, o) as f64 / 100_000.0;
                    assert!((0.90..0.9501).contains(&kept), "{p} {o} {kept}");
                    assert!(o.abs() >= 100);
                }
            }
        }
        assert_eq!(seen.len(), TEAMS.len());
        assert_eq!((back(500, -150), back(500, 130)), (833, 1_150));
    }

    #[test]
    fn scores_end_as_they_should_and_only_go_up() {
        let mut rng = Rng::from_seed(4);
        for n in 0..4_000 {
            let (sport, won) = (n % 4, n / 4 % 2);
            let end = score(sport, won, &mut rng);
            assert!(end[won] > end[1 - won], "{sport} {end:?}");
            let mut last = [0; 2];
            for k in 0..=100 {
                let p = sofar(sport, end, k as f32 / 100.0);
                assert!(p[0] >= last[0] && p[1] >= last[1]);
                last = p;
            }
            assert_eq!(last, end);
            assert!(clock(sport, 0.99).is_ascii());
        }
    }
}
