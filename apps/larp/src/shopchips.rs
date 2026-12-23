//! Chips for another mod's app on the phone (guest.rs): bought with the
//! player's cash and paid back in cash. The title takes a few seconds for
//! each payment, so an app that takes many small bets holds chips between.
//!
//! The chips are kept with the state of each save (modsave.rs), so a load
//! has the chips that go with that save's cash. Chips are only out while
//! the app is open: with it closed, or gone from the mods folder, whatever
//! is left is paid back by itself.

use crate::modaddr::Addr;
use crate::shopmoney::{self, Ask};
use larp_hle::settings::shop::{self as menu, guest};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const INVENTORY_ID_FROM_PED: Addr = Addr(0x3e8_a2d0);
/// The most chips one player can hold.
pub(crate) const MOST: i64 = 1_000_000_000;
/// The app has this long after it closes to settle a hand.
const SETTLE: Duration = Duration::from_secs(3);
const RETRY: Duration = Duration::from_secs(10);
/// How long a purchase waits for another payment to end.
const PATIENCE: Duration = Duration::from_secs(20);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Want {
    Buy(u32),
    Out(u32),
}

/// The day in the game, for an app whose games are of a day.
static DAY: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
use std::sync::atomic::Ordering;

pub(crate) fn day() -> u32 {
    DAY.load(Ordering::Relaxed)
}

struct State {
    /// Counts the loads: a bet from before one is not taken after it.
    world: u32,
    chips: i64,
    /// All bets of this save together.
    bet: i64,
    asked: Option<(Want, Instant)>,
    job: Option<(u64, Want)>,
    /// Payments ended, and how the last did: 1 done, 2 not enough money,
    /// 3 refused.
    ended: u32,
    result: u32,
    closed: Option<Instant>,
    wait: Option<Instant>,
}

static STATE: Mutex<State> = Mutex::new(State { world: 0, chips: 0, bet: 0, asked: None, job: None, ended: 0, result: 0, closed: None, wait: None });

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// What the app may know.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Seen {
    pub(crate) ready: bool,
    pub(crate) world: u32,
    pub(crate) cash: i64,
    pub(crate) chips: i64,
    pub(crate) busy: bool,
    pub(crate) ended: u32,
    pub(crate) result: u32,
    pub(crate) bet: i64,
}

pub(crate) fn seen() -> Seen {
    let cash = menu::money_now();
    let s = state();
    Seen { ready: crate::modsave::ready() && cash.is_some(), world: s.world, cash: cash.unwrap_or(0), chips: s.chips, busy: s.asked.is_some() || s.job.is_some(), ended: s.ended, result: s.result, bet: s.bet }
}

impl State {
    fn ask(&mut self, want: Want) -> bool {
        let fits = match want {
            Want::Buy(n) => n > 0 && self.chips + i64::from(n) <= MOST,
            Want::Out(n) => n > 0 && i64::from(n) <= self.chips,
        };
        if !fits || self.asked.is_some() || self.job.is_some() {
            return false;
        }
        self.asked = Some((want, Instant::now()));
        true
    }

    /// A bet (less) or winnings (more); false changes nothing. No bet while
    /// chips are being paid out; winnings always arrive.
    fn change(&mut self, by: i64, world: u32) -> bool {
        let out = matches!(self.asked, Some((Want::Out(_), _))) || matches!(self.job, Some((_, Want::Out(_))));
        let after = self.chips.saturating_add(by);
        if world != self.world || after < 0 || (by < 0 && out) {
            return false;
        }
        self.chips = after.min(MOST);
        self.bet = self.bet.saturating_add(by.min(0).saturating_neg());
        true
    }

    /// A payment ended with the cash changed by `delta`: the chips follow
    /// the cash that really moved.
    fn settle(&mut self, want: Want, delta: i64, poor: bool) {
        let done = match want {
            Want::Buy(n) => {
                let paid = (-delta).clamp(0, i64::from(n));
                self.chips = (self.chips + paid).min(MOST);
                paid == i64::from(n)
            }
            Want::Out(n) => {
                let got = delta.clamp(0, i64::from(n));
                self.chips = (self.chips - got).max(0);
                got == i64::from(n)
            }
        };
        self.finish(if done { 1 } else if poor { 2 } else { 3 });
        if !done {
            self.wait = Some(Instant::now() + RETRY);
        }
    }

    fn finish(&mut self, result: u32) {
        self.ended = self.ended.wrapping_add(1);
        self.result = result;
    }
}

fn all_of(chips: i64) -> Want {
    Want::Out(chips.clamp(0, MOST) as u32)
}

pub(crate) fn buy(dollars: u32) -> bool {
    crate::modsave::ready() && state().ask(Want::Buy(dollars))
}

pub(crate) fn cash_out() -> bool {
    let mut s = state();
    let want = all_of(s.chips);
    crate::modsave::ready() && s.ask(want)
}

pub(crate) fn change(by: i64, world: u32) -> bool {
    crate::modsave::ready() && state().change(by, world)
}

pub(crate) fn save_lines() -> Vec<String> {
    let s = state();
    if s.chips > 0 || s.bet > 0 { vec![format!("chips {} bet {}", s.chips, s.bet)] } else { Vec::new() }
}

pub(crate) fn restore(lines: &[String]) {
    let line = crate::modsave::tagged(lines, "chips").next().unwrap_or_default();
    let chips = line.get(1).and_then(|v| v.parse::<i64>().ok()).unwrap_or(0).clamp(0, MOST);
    let bet = crate::modsave::field::<i64>(&line, "bet").unwrap_or(0).max(0);
    let mut s = state();
    *s = State { world: s.world.wrapping_add(1), chips, bet, asked: None, job: None, ended: s.ended, result: 0, closed: None, wait: None };
}

/// # Safety
/// On the script thread, `original` the handler that gives the player's ped.
pub(crate) unsafe fn tick(image: usize, original: usize) {
    // SAFETY: by contract.
    DAY.store(unsafe { crate::shopclock::epoch(image) }.div_euclid(86_400) as u32, Ordering::Relaxed);
    if !crate::modsave::ready() {
        return;
    }
    let mut s = state();
    if let Some((ticket, want)) = s.job {
        let Some(o) = shopmoney::take(ticket) else { return };
        s.job = None;
        s.settle(want, o.delta(), o.insufficient_funds());
        tracing::info!("chips: {want:?} ended {}: cash {} -> {}, chips {}", s.result, o.before, o.after, s.chips);
        return;
    }
    // Chips left with the app closed go back to cash.
    if guest::is_open() {
        s.closed = None;
    } else if s.asked.is_none() && s.chips > 0 {
        let since = *s.closed.get_or_insert_with(Instant::now);
        if since.elapsed() >= SETTLE && s.wait.is_none_or(|t| Instant::now() >= t) {
            let want = all_of(s.chips);
            s.ask(want);
        }
    }
    let Some((want, since)) = s.asked else { return };
    if !shopmoney::idle() {
        if since.elapsed() > PATIENCE {
            s.asked = None;
            s.wait = Some(Instant::now() + RETRY);
            s.finish(3);
        }
        return;
    }
    s.asked = None;
    // SAFETY: by contract; a native with no argument, then one with the ped.
    let started = unsafe {
        let me = crate::shop::call(original, &[]);
        let inventory = crate::shop::call(image + INVENTORY_ID_FROM_PED, &[me[0], me[1]])[0] as u32;
        let ask = match want {
            Want::Buy(n) => Ask::Charge(n),
            Want::Out(n) => Ask::Income(n),
        };
        shopmoney::start(image, inventory, ask, "casino chips")
    };
    match started {
        Ok(ticket) => s.job = Some((ticket, want)),
        Err(e) => {
            tracing::info!("chips: {want:?} not started: {e}");
            s.wait = Some(Instant::now() + RETRY);
            let poor = matches!(want, Want::Buy(n) if menu::money_now().is_some_and(|m| m < i64::from(n)));
            s.finish(if poor { 2 } else { 3 });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(chips: i64) -> State {
        State { world: 4, chips, bet: 0, asked: None, job: None, ended: 0, result: 0, closed: None, wait: None }
    }

    #[test]
    fn chips_follow_only_the_cash_that_moved() {
        let mut s = with(0);
        s.settle(Want::Buy(1000), -1000, false);
        assert_eq!((s.chips, s.result), (1000, 1));
        s.settle(Want::Buy(1000), 0, true);
        assert_eq!((s.chips, s.result), (1000, 2));
        s.settle(Want::Buy(1000), -300, false);
        assert_eq!((s.chips, s.result), (1300, 3));
        // Cash that came from elsewhere meanwhile never makes chips.
        s.settle(Want::Buy(1000), 500, false);
        assert_eq!(s.chips, 1300);
        s.settle(Want::Out(1300), 400, false);
        assert_eq!((s.chips, s.result), (900, 3));
        s.settle(Want::Out(900), 5000, false);
        assert_eq!((s.chips, s.result), (0, 1));
    }

    #[test]
    fn a_bet_needs_the_chips_and_the_same_world() {
        let mut s = with(100);
        assert!(!s.change(-101, 4) && !s.change(-10, 3) && !s.change(50, 3));
        assert!(s.change(-100, 4) && s.change(250, 4));
        assert_eq!((s.chips, s.bet), (250, 100));
        assert!(s.ask(Want::Out(250)));
        // Being paid out: they cannot be bet as well, but a win still counts.
        assert!(!s.change(-10, 4) && s.change(10, 4));
        assert!(!s.ask(Want::Buy(10)));
        s.asked = None;
        s.settle(Want::Out(250), 250, false);
        assert_eq!(s.chips, 10);
    }

    #[test]
    fn nothing_is_asked_for_more_than_there_is() {
        let mut s = with(0);
        assert!(!s.ask(Want::Out(0)) && !s.ask(Want::Out(5)) && !s.ask(Want::Buy(0)));
        s.chips = MOST;
        assert!(!s.ask(Want::Buy(10)) && s.ask(all_of(MOST)));
    }
}
