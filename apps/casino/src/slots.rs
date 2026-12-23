//! Flamingo Fever: five reels of 32 stops, three rows and five lines, paid
//! from the left. The flamingo stands for any symbol. Each stop is as likely
//! as another, so the odds follow from the reel and the pay table alone; the
//! test below works them out. Every win is at least the whole bet.

use crate::rng::Rng;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Symbol {
    Flamingo,
    Seven,
    Bar,
    Bell,
    Palm,
    Cherry,
    Lemon,
    Orange,
}

use Symbol::*;

pub const REELS: usize = 5;
pub const ROWS: usize = 3;
pub const STOPS: usize = 32;
/// 1 flamingo, 2 sevens, 3 bars, 4 bells, 4 palms, 5 cherries, 6 lemons, 7
/// oranges, none twice in one window.
pub const REEL: [Symbol; STOPS] = [
    Flamingo, Lemon, Orange, Bar, Bell, Lemon, Cherry, Bell, Bar, Cherry, Orange, Lemon, Palm, Orange, Cherry, Palm, //
    Orange, Bell, Seven, Lemon, Orange, Bar, Palm, Lemon, Cherry, Seven, Lemon, Orange, Bell, Cherry, Orange, Palm,
];

/// What three, four and five from the left pay for each dollar bet, best first.
pub const PAYS: [(Symbol, [i64; 3]); 8] = [
    (Flamingo, [20, 100, 1000]),
    (Seven, [10, 40, 200]),
    (Bar, [7, 20, 100]),
    (Bell, [5, 15, 60]),
    (Palm, [4, 10, 40]),
    (Cherry, [3, 6, 24]),
    (Lemon, [2, 4, 15]),
    (Orange, [1, 3, 12]),
];
/// Two cherries from the left give the bet back.
pub const TWO_CHERRIES: i64 = 1;
/// The row of each line on each reel, 0 the top.
pub const LINES: [[usize; REELS]; 5] = [[1; REELS], [0; REELS], [2; REELS], [0, 1, 2, 1, 0], [2, 1, 0, 1, 2]];

/// How many symbols of a line pay, and what, in bets.
pub fn pay(line: [Symbol; REELS]) -> (usize, i64) {
    let of = |s: Symbol, n: usize| PAYS.iter().find(|p| p.0 == s).filter(|_| n >= 3).map_or(0, |p| p.1[n - 3]);
    let wild = line.iter().take_while(|s| **s == Flamingo).count();
    let mut best = (wild, of(Flamingo, wild));
    if let Some(&s) = line.get(wild) {
        let n = line.iter().take_while(|x| **x == s || **x == Flamingo).count();
        if of(s, n) > best.1 {
            best = (n, of(s, n));
        }
    }
    if best.1 == 0 && line[0] == Cherry && line[1] == Cherry {
        best = (2, TWO_CHERRIES);
    }
    if best.1 == 0 { (0, 0) } else { best }
}

pub fn spin(rng: &mut Rng) -> [usize; REELS] {
    std::array::from_fn(|_| rng.below(STOPS as u32) as usize)
}

/// A reel's symbol in a row (0 the top) when `stop` is in the middle.
pub fn seen(stop: usize, row: usize) -> Symbol {
    REEL[(stop + STOPS + 1 - row) % STOPS]
}

/// The lines that pay: which, how many symbols, and what.
pub fn wins(stops: [usize; REELS]) -> Vec<(usize, usize, i64)> {
    LINES
        .iter()
        .enumerate()
        .map(|(i, rows)| {
            let (n, p) = pay(std::array::from_fn(|r| seen(stops[r], rows[r])));
            (i, n, p)
        })
        .filter(|w| w.2 > 0)
        .collect()
}

pub fn total(stops: [usize; REELS]) -> i64 {
    wins(stops).iter().map(|w| w.2).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_machine_keeps_what_a_real_one_keeps() {
        // Every line a spin can show, weighed by the stops that give it.
        let count = |s: Symbol| REEL.iter().filter(|x| **x == s).count() as i64;
        let (mut paid, mut wins) = (0, 0);
        for k in 0..8usize.pow(REELS as u32) {
            let line: [Symbol; REELS] = std::array::from_fn(|r| PAYS[k / 8usize.pow(r as u32) % 8].0);
            let ways: i64 = line.iter().map(|s| count(*s)).product();
            let p = pay(line).1;
            paid += ways * p;
            wins += if p > 0 { ways } else { 0 };
        }
        let all = (STOPS as i64).pow(REELS as u32);
        let back = paid as f64 * LINES.len() as f64 / all as f64;
        println!("slots: {:.2} % back, a line pays in {:.2} spins", back * 100.0, all as f64 / wins as f64 / LINES.len() as f64);
        assert!((0.955..0.965).contains(&back), "{back}");
    }

    #[test]
    fn the_reel_has_the_stops_the_odds_count_on() {
        for (s, n) in [(Flamingo, 1), (Seven, 2), (Bar, 3), (Bell, 4), (Palm, 4), (Cherry, 5), (Lemon, 6), (Orange, 7)] {
            assert_eq!(REEL.iter().filter(|x| **x == s).count(), n, "{s:?}");
        }
        for i in 0..STOPS {
            assert!(REEL[i] != REEL[(i + 1) % STOPS] && REEL[i] != REEL[(i + 2) % STOPS], "{i}");
        }
    }

    #[test]
    fn lines_pay_from_the_left_and_the_flamingo_is_wild() {
        assert_eq!(pay([Seven, Seven, Flamingo, Seven, Bell]), (4, 40));
        assert_eq!(pay([Flamingo, Flamingo, Seven, Flamingo, Bell]), (4, 40));
        assert_eq!(pay([Bell, Seven, Seven, Seven, Seven]), (0, 0));
        assert_eq!(pay([Flamingo; REELS]), (5, 1000));
        // Three flamingos are worth more than the four oranges they make.
        assert_eq!(pay([Flamingo, Flamingo, Flamingo, Orange, Bell]), (3, 20));
        assert_eq!(pay([Cherry, Cherry, Bell, Cherry, Cherry]), (2, 1));
        assert_eq!(pay([Flamingo, Orange, Orange, Palm, Bar]), (3, 1));
        // The window is what the reel shows, the later stops above.
        assert_eq!([seen(1, 0), seen(1, 1), seen(1, 2)], [Orange, Lemon, Flamingo]);
        assert!(wins([0; REELS]).contains(&(0, 5, 1000)));
    }

    #[test]
    fn spins_are_even() {
        let mut rng = Rng::from_seed(7);
        let mut seen = [0u32; STOPS];
        for _ in 0..320_000 {
            seen[spin(&mut rng)[0]] += 1;
        }
        assert!(seen.iter().all(|n| (9_600..10_400).contains(n)), "{seen:?}");
    }
}
