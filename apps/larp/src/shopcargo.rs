//! What Jason carries in the mod's backpack, as goods of the mod's own: no item
//! of the game's, so nothing of the game's can count it, split it over two
//! bags, take it off him or pay another price for it (the owner, 2027-01-01:
//! "can you do it more natively instead of using gimmicks"). While there is
//! something in it he wears the game's backpack (shopworn.rs) and its worth has
//! a line of its own on the screen (shopbank.rs `on_screen`).
//!
//! It is a job's load, which the job `carry`s on each of its ticks and keeps
//! with its own line in the save, or what he sells on Silk Alley, which the
//! alley `hold`s the same way. Both can be in it (the owner, 2027-01-01: "cant
//! you combine the items"): Skeeter, the fences and the street's buyers each
//! take only theirs, the buyer in Key Lento `take`s it all; the job learns that from `taken`, the alley from `sold`.

use std::sync::{Mutex, MutexGuard};

/// The line stays so long after the worth changed.
const SHOWS_MS: u64 = 6_000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Load {
    /// What other buyers pay for what is in the bag, and for a full one.
    pub(crate) worth: i64,
    pub(crate) full: i64,
}

struct State {
    load: Option<Load>,
    street: Option<Load>,
    changed: u64,
    taken: bool,
    sold: Option<i64>,
    /// He left the bag somewhere (shopworn.rs): nothing to sell or show.
    away: bool,
}

static STATE: Mutex<State> = Mutex::new(State { load: None, street: None, changed: 0, taken: false, sold: None, away: false });

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// What he has now; none: no job's bag on him.
pub(crate) fn carry(load: Option<Load>, now: u64) {
    let mut s = state();
    // (Sold a moment ago, and the job does not know yet.)
    if s.taken && load.is_some() {
        return;
    }
    if s.load != load {
        s.load = load;
        s.changed = now;
    }
}

/// The same of what he sells on the street.
pub(crate) fn hold(load: Option<Load>, now: u64) {
    let mut s = state();
    if s.sold.is_some() && load.is_some() {
        return;
    }
    if s.street != load {
        s.street = load;
        s.changed = now;
    }
}

impl State {
    fn all(&self) -> Option<Load> {
        match (self.load, self.street) {
            (Some(a), Some(b)) => Some(Load { worth: a.worth + b.worth, full: a.full + b.full }),
            (a, b) => a.or(b),
        }
    }
}

pub(crate) fn has() -> bool {
    state().all().is_some()
}

/// A job's load is in it; what he sells on the street is.
pub(crate) fn of_a_job() -> bool {
    state().load.is_some()
}

/// What he sells on the street is in a bag he left somewhere, or in a car.
pub(crate) fn street_left() -> bool {
    let s = state();
    s.street.is_some() && (s.away || crate::shoprooms::worn::in_his_car())
}

pub(crate) fn worth() -> i64 {
    let s = state();
    s.all().filter(|_| !s.away).map_or(0, |l| l.worth)
}

pub(crate) fn set_away(away: bool) {
    state().away = away;
}

pub(crate) fn away() -> bool {
    state().away
}

/// The buyer in Key Lento takes all of it, for this.
pub(crate) fn take() -> i64 {
    let mut s = state();
    if s.away {
        return 0;
    }
    let mut paid = 0;
    if let Some(l) = s.load.filter(|l| l.worth > 0) {
        (s.load, s.taken, paid) = (None, true, l.worth);
    }
    if let Some(l) = s.street.filter(|l| l.worth > 0) {
        (s.street, s.sold) = (None, Some(l.worth));
        paid += l.worth;
    }
    paid
}

/// Whether he took a job's, since the last call.
pub(crate) fn taken() -> bool {
    std::mem::take(&mut state().taken)
}

/// What he paid for the street's, if he did since the last call.
pub(crate) fn sold() -> Option<i64> {
    state().sold.take()
}

/// For its line: its worth, how full the bag is (0 to 100), and whether the
/// line is to show without the game's own money lines.
pub(crate) fn on_screen(now: u64) -> Option<(i64, u8, bool)> {
    let s = state();
    s.all().filter(|_| !s.away).map(|l| (l.worth, (l.worth * 100 / l.full.max(1)).clamp(0, 100) as u8, now < s.changed + SHOWS_MS))
}

#[test]
fn another_buyer_takes_all_of_it_once() {
    let l = |worth| Some(Load { worth, full: 120_000 });
    carry(l(0), 1_000);
    assert_eq!((has(), worth(), take(), taken(), on_screen(1_500)), (true, 0, 0, false, Some((0, 0, true))));
    carry(l(60_000), 2_000);
    carry(l(60_000), 9_000);
    assert_eq!((on_screen(7_900), on_screen(8_100)), (Some((60_000, 50, true)), Some((60_000, 50, false))));
    // Left somewhere: nothing to sell, and it is still his.
    set_away(true);
    assert_eq!((worth(), take(), on_screen(8_100), has()), (0, 0, None, true));
    set_away(false);
    assert_eq!((take(), take()), (60_000, 0));
    // The job says it once more before it asks.
    carry(l(60_000), 9_100);
    assert!(!has() && taken() && !taken());
    carry(None, 9_200);
    assert_eq!(on_screen(9_200), None);
    // What he sells on the street: the job hears nothing of it.
    hold(l(30_000), 9_300);
    assert!(has() && !of_a_job() && !street_left());
    assert_eq!((take(), taken()), (30_000, false));
    hold(l(30_000), 9_400);
    assert!(!has());
    assert_eq!((sold(), sold()), (Some(30_000), None));
    // Both in one bag: the job's sold alone leaves the street's, or both go.
    hold(l(30_000), 9_500);
    carry(l(60_000), 9_500);
    assert_eq!((worth(), of_a_job()), (90_000, true));
    carry(None, 9_600);
    assert_eq!((worth(), has()), (30_000, true));
    carry(l(60_000), 9_700);
    set_away(true);
    assert!(street_left() && take() == 0);
    set_away(false);
    assert_eq!((take(), taken(), sold()), (90_000, true, Some(30_000)));
    carry(None, 9_800);
    hold(None, 9_800);
}
