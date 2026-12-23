//! The horse races: who runs at what odds, who wins, how the race goes, and
//! the horses' pictures.

use crate::draw::Sprite;
use crate::rng::Rng;

pub const RUNNERS: usize = 5;

pub const NAMES: [&str; 30] = [
    "Cafecito Colada", "Croqueta Express", "305 Till I Trot", "Dale Caballo", "Pastelito Power", "Abuela's Chancla",
    "Stuck on I-95", "No Turn Signal", "Hialeah Hurricane", "Iguana Be First", "Florida Mane", "Publix Sub",
    "Ventanita Vinny", "Flamingo Dancer", "Brickell Broke", "South Beach Botox", "Bail Bond Bonita", "Gator in the Pool",
    "King Tide", "Swamp Donkey", "Sunburnt Steve", "Rent Is Due", "Mojito Mistake", "Calle Ocho Loco",
    "Key Lime Crime", "Domino Park Dave", "Sunpass Violation", "Cat 5 Carlos", "Mosquito Magnet", "Two Hour Brunch",
];

/// What a win pays on top of the bet, in halves of it: evens, 3/2, 2/1 ...
const LADDER: [i64; 17] = [2, 3, 4, 5, 6, 7, 8, 10, 12, 14, 16, 20, 24, 28, 32, 40, 50];
/// A chance of 1, for the weights.
const WHOLE: i64 = 1_000_000_000;
/// All chances the odds stand for, added up: over 1 by the house's share.
const BOOK: std::ops::RangeInclusive<i64> = 1_040_000_000..=1_080_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Runner {
    pub name: &'static str,
    /// Of [`LADDER`].
    halves: i64,
}

impl Runner {
    /// The bet and the winnings, for a bet on this one that won.
    pub fn back(&self, bet: i64) -> i64 {
        bet * (self.halves + 2) / 2
    }

    pub fn odds(&self) -> String {
        match self.halves {
            2 => "Evens".into(),
            h if h % 2 == 0 => format!("{}/1", h / 2),
            h => format!("{h}/2"),
        }
    }

    /// The odds are its chance: 3/1 wins one time in four, less the share.
    fn weight(&self) -> i64 {
        2 * WHOLE / (self.halves + 2)
    }
}

/// A new field: any five names, at odds whose chances make a fair book.
pub fn field(rng: &mut Rng) -> [Runner; RUNNERS] {
    let mut names = NAMES;
    rng.shuffle(&mut names);
    loop {
        let all: [Runner; RUNNERS] = std::array::from_fn(|i| Runner { name: names[i], halves: LADDER[rng.below(LADDER.len() as u32) as usize] });
        if BOOK.contains(&all.iter().map(Runner::weight).sum()) {
            return all;
        }
    }
}

/// The runners in the order they finish, each place drawn by the odds.
pub fn finish(all: &[Runner; RUNNERS], rng: &mut Rng) -> [usize; RUNNERS] {
    let mut left: Vec<usize> = (0..RUNNERS).collect();
    std::array::from_fn(|_| {
        let sum: i64 = left.iter().map(|&i| all[i].weight()).sum();
        let mut at = i64::from(rng.below(sum as u32));
        let k = left.iter().position(|&i| {
            at -= all[i].weight();
            at < 0
        });
        left.remove(k.unwrap_or(0))
    })
}

/// How a race goes: each reaches the line at its own time, and on the way
/// there runs ahead of an even pace or behind it.
#[derive(Clone, Debug)]
pub struct Race {
    pub order: [usize; RUNNERS],
    time: [f32; RUNNERS],
    sway: [[f32; 3]; RUNNERS],
}

impl Race {
    pub fn new(order: [usize; RUNNERS], rng: &mut Rng) -> Race {
        let mut part = |most: f32| (rng.below(2001) as f32 / 1000.0 - 1.0) * most;
        let mut time = [0.0; RUNNERS];
        let mut at = 12.4 + part(0.4);
        for i in order {
            time[i] = at;
            at += 0.2 + part(0.12);
        }
        // (Together under a pace of 1: none ever runs backwards.)
        Race { order, time, sway: std::array::from_fn(|_| [part(0.05), part(0.035), part(0.018)]) }
    }

    /// How far runner `i` is at `t` seconds: 0 the start, 1 the line.
    pub fn place(&self, i: usize, t: f32) -> f32 {
        let k = (t / self.time[i]).max(0.0);
        if k >= 1.0 {
            return k;
        }
        let w = std::f32::consts::PI * k;
        k + self.sway[i][0] * w.sin() + self.sway[i][1] * (2.0 * w).sin() + self.sway[i][2] * (3.0 * w).sin()
    }

    /// The runners, the first of them first.
    pub fn standing(&self, t: f32) -> [usize; RUNNERS] {
        let mut all: [usize; RUNNERS] = std::array::from_fn(|i| i);
        all.sort_by(|&a, &b| self.place(b, t).total_cmp(&self.place(a, t)));
        all
    }

    /// The last is home.
    pub fn over(&self, t: f32) -> bool {
        t > self.time[self.order[RUNNERS - 1]] + 0.5
    }
}

pub const STEPS: usize = 8;
const SIDE: usize = 256;
/// Eight steps of a gallop, then a palm: runs of (length, colour number).
static DRAWN: &[u8] = include_bytes!("horses.bin");
pub const SILKS: [u32; RUNNERS] = [0xff4f8b, 0x38b6ff, 0xffd23f, 0x5ddf9a, 0xb07bff];
const COATS: [(u32, u32); RUNNERS] = [(0x8a4b2a, 0x5a301b), (0x5a3a2a, 0x38231a), (0xc98a4e, 0x8f5d30), (0x7d7a80, 0x55525a), (0xa8643a, 0x6f4024)];

fn cells() -> Vec<u8> {
    DRAWN.as_chunks::<2>().0.iter().flat_map(|r| std::iter::repeat_n(r[1], r[0].into())).collect()
}

fn sprite(cells: &[u8], picture: usize, colours: [u32; 7]) -> Sprite {
    let cells = &cells[picture * SIDE * SIDE..][..SIDE * SIDE];
    let at = |v: f32| (((v + 1.0) / 2.0 * SIDE as f32) as usize).min(SIDE - 1);
    Sprite::new(SIDE / 2, |u, v| match cells[at(v) * SIDE + at(u)] {
        0 => None,
        c => Some(colours[usize::from(c).min(6)]),
    })
}

pub struct Pictures {
    /// Each runner's steps.
    pub horses: Vec<[Sprite; STEPS]>,
    pub palm: Sprite,
}

impl Pictures {
    pub fn new() -> Pictures {
        let cells = cells();
        Pictures {
            horses: (0..RUNNERS).map(|r| std::array::from_fn(|s| sprite(&cells, s, [0, COATS[r].0, 0x241433, SILKS[r], 0xffffff, 0xe8b48c, COATS[r].1]))).collect(),
            palm: sprite(&cells, STEPS, [0x2a0f4f; 7]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_race_is_new_and_pays_by_its_odds() {
        let mut rng = Rng::from_seed(3);
        let (mut bets, mut back, mut seen) = (0i64, 0i64, std::collections::HashSet::new());
        let mut wins = [[0u32; 2]; 2];
        for _ in 0..60_000 {
            let all = field(&mut rng);
            let names: std::collections::HashSet<_> = all.iter().map(|r| r.name).collect();
            assert_eq!(names.len(), RUNNERS);
            seen.extend(names);
            let order = finish(&all, &mut rng);
            let mut sorted = order;
            sorted.sort();
            assert_eq!(sorted, [0, 1, 2, 3, 4]);
            for (i, r) in all.iter().enumerate() {
                bets += 100;
                back += if order[0] == i { r.back(100) } else { 0 };
                for (k, h) in [4, 20].into_iter().enumerate() {
                    if r.halves == h {
                        wins[k][0] += 1;
                        wins[k][1] += u32::from(order[0] == i);
                    }
                }
            }
        }
        assert_eq!(seen.len(), NAMES.len());
        // The house keeps about 6 in 100, whichever horse is bet on.
        let part = back as f64 / bets as f64;
        assert!((0.92..0.97).contains(&part), "{part}");
        // 2/1 wins near one in three, 10/1 near one in eleven.
        let won = wins.map(|w| f64::from(w[1]) / f64::from(w[0]));
        assert!((0.29..0.335).contains(&won[0]) && (0.077..0.095).contains(&won[1]), "{won:?}");
    }

    #[test]
    fn pays_are_whole_and_told_as_odds() {
        let r = |halves| Runner { name: "", halves };
        assert_eq!([r(2).odds(), r(3).odds(), r(4).odds(), r(50).odds()], ["Evens", "3/2", "2/1", "25/1"]);
        assert_eq!([r(2).back(100), r(3).back(10), r(6).back(100), r(50).back(100_000)], [200, 25, 400, 2_600_000]);
    }

    #[test]
    fn the_race_ends_as_it_was_drawn_and_none_runs_backwards() {
        let mut rng = Rng::from_seed(8);
        let mut changes = 0;
        for _ in 0..500 {
            let all = field(&mut rng);
            let race = Race::new(finish(&all, &mut rng), &mut rng);
            let (mut last, mut leader) = ([0.0; RUNNERS], 9);
            let mut t = 0.0;
            while !race.over(t) {
                for (i, l) in last.iter_mut().enumerate() {
                    let p = race.place(i, t);
                    assert!(p >= *l);
                    // The first over the line is the winner.
                    if p >= 1.0 && *l < 1.0 && last_home(&race, t) {
                        assert_eq!(i, race.order[0]);
                    }
                    *l = p;
                }
                let first = race.standing(t)[0];
                changes += usize::from(first != leader);
                leader = first;
                t += 0.02;
            }
            assert_eq!(race.standing(t), race.order);
            assert!(t < 15.0);
        }
        // The lead changes: a race to watch.
        assert!(changes > 1000, "{changes}");
    }

    fn last_home(race: &Race, t: f32) -> bool {
        (0..RUNNERS).filter(|&i| race.place(i, t) >= 1.0).count() == 1
    }

    #[test]
    fn the_pictures_are_whole() {
        assert_eq!(cells().len(), (STEPS + 1) * SIDE * SIDE);
        assert!(cells().iter().all(|c| *c < 7));
    }
}
