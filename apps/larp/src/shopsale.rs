//! What PandaMart owes him for vehicles sold (shopgarageui.rs). The vehicle
//! leaves first; its price is noted here and paid as soon as no other
//! payment is out. It is kept with each save (modsave.rs), so a save made
//! between the two still pays.

use crate::modaddr::Addr;
use crate::shopmoney::{self, Ask, money};
use larp_hle::settings::shop as menu;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const INVENTORY_ID_FROM_PED: Addr = Addr(0x3e8_a2d0);
const RETRY: Duration = Duration::from_secs(30);

struct State {
    owed: i64,
    job: Option<u64>,
    wait: Option<Instant>,
    /// He was told that a payment waits.
    told: bool,
}

const NONE: State = State { owed: 0, job: None, wait: None, told: false };
static STATE: Mutex<State> = Mutex::new(NONE);

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

pub(crate) fn owe(dollars: u32) {
    let mut s = state();
    s.owed = s.owed.saturating_add(i64::from(dollars));
    s.wait = None;
}

pub(crate) fn save_lines() -> Vec<String> {
    let s = state();
    let mut lines = Vec::new();
    if s.owed > 0 {
        lines.push(format!("sold owed {}", s.owed));
    }
    lines
}

pub(crate) fn restore(lines: &[String]) {
    let owed = crate::modsave::tagged(lines, "sold").find_map(|w| crate::modsave::field::<i64>(&w, "owed")).unwrap_or(0).max(0);
    *state() = State { owed, ..NONE };
}

/// After `restore`: what this load cut from BuckMe.
pub(crate) fn give_back(cut: i64) {
    let cut = u32::try_from(cut).unwrap_or(0);
    if cut > 0 {
        tracing::warn!("sale: the load cut {} from BuckMe: it is put back", money(i64::from(cut)));
        owe(cut);
    }
}

impl State {
    /// A payment ended with this much of it paid in.
    fn paid(&mut self, got: i64) {
        self.job = None;
        self.owed = (self.owed - got.max(0)).max(0);
        self.wait = (self.owed > 0).then(|| Instant::now() + RETRY);
        if self.owed == 0 {
            self.told = false;
        }
    }
}

/// # Safety
/// On the script thread, `original` the handler that gives the player's ped.
pub(crate) unsafe fn tick(image: usize, original: usize) {
    if !crate::modsave::ready() {
        return;
    }
    let mut s = state();
    if let Some(ticket) = s.job {
        let Some(o) = shopmoney::take(ticket) else { return };
        s.paid(o.paid_in());
        tracing::info!("sale: paid in {}, {} still owed", money(o.paid_in()), money(s.owed));
        if s.owed > 0 && !std::mem::replace(&mut s.told, true) {
            menu::status(format!("{} for your vehicle is still to come. The game did not take it yet.", money(s.owed)));
        }
        return;
    }
    if s.owed <= 0 || s.wait.is_some_and(|t| Instant::now() < t) || !shopmoney::idle() {
        return;
    }
    // SAFETY: by contract; a native with no argument, then one with the ped.
    let started = unsafe {
        let me = crate::shop::call(original, &[]);
        let inventory = crate::shop::call(image + INVENTORY_ID_FROM_PED, &[me[0], me[1]])[0] as u32;
        shopmoney::start(image, inventory, Ask::Income(s.owed.min(i64::from(u32::MAX)) as u32), "a vehicle sold")
    };
    match started {
        Ok(ticket) => s.job = Some(ticket),
        Err(why) => {
            tracing::info!("sale: {} not paid in yet: {why}", money(s.owed));
            s.wait = Some(Instant::now() + RETRY);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_owed_is_paid_once() {
        let mut s = State { owed: 16_500, job: Some(1), ..NONE };
        s.paid(6_500);
        assert_eq!((s.owed, s.job, s.wait.is_some()), (10_000, None, true));
        s.paid(0);
        assert_eq!(s.owed, 10_000);
        s.paid(10_000);
        assert_eq!((s.owed, s.wait), (0, None));
        s.paid(50);
        assert_eq!(s.owed, 0);
    }

    #[test]
    fn a_save_between_the_sale_and_the_money_still_pays() {
        let lines = vec!["sold owed 16500".to_owned()];
        restore(&lines);
        assert_eq!(save_lines(), lines);
        restore(&[]);
        assert!(save_lines().is_empty());
        // Cut by a load: put back each time it is.
        give_back(0);
        assert!(save_lines().is_empty());
        give_back(500);
        assert_eq!(save_lines(), ["sold owed 500"]);
        restore(&[]);
    }
}
