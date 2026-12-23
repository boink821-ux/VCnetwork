//! Bayside Apartment, a home he can rent, buy and sell (its page under Homes).
//! It is his by this state, kept with the save (tag `lease`), and paid for
//! from his bank (shopbank.rs), where its sale and the deposit go too.
//!
//! The price is that of a one-bedroom condo in Edgewater, Miami, in 2026
//! (pandamart.ini `bayside_apartment`); a month's rent follows from it, and is
//! paid by the title's day, a thirtieth each. Three days without it and the
//! lease ends, the deposit kept. Nothing changes hands while he is in or near
//! the apartment: its door locks with it.

use crate::shopentry::BAYSIDE;
use crate::shopmoney::money;
use larp_hle::settings::shop as menu;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const ROWS: u32 = 0x4c45_5300;
const RENT: u32 = ROWS | 1;
const LEAVE: u32 = ROWS | 2;
const SELL: u32 = ROWS | 3;
const AHEAD: u32 = ROWS | 4;
/// Days paid at a press ahead of time, and the most of them.
const WEEK: i64 = 7;
const MOST_AHEAD: i64 = 28;
const DAY: i64 = 86_400;
const MONTH: i64 = 30;
/// Days owed that end the lease.
const PATIENCE: i64 = 3;
/// A clock that jumped costs this many days at most.
const MOST_DAYS: i64 = 30;
const SURE_FOR: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Hold {
    #[default]
    Not,
    /// The last day paid or owed (later than today: paid ahead), the deposit,
    /// what is owed.
    Rented { day: i64, deposit: i64, owed: i64 },
    Bought { paid: i64 },
}

struct State {
    hold: Hold,
    /// The title's day, once read.
    today: i64,
    /// A sale or leaving asked once: it takes a second press.
    sure: Option<(u32, Instant)>,
}

static STATE: Mutex<State> = Mutex::new(State { hold: Hold::Not, today: 0, sure: None });
static AWAY: AtomicBool = AtomicBool::new(false);

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

fn price() -> i64 {
    i64::from(crate::shopconfig::money(crate::shopconfig::K::HOME_BAYSIDE_APARTMENT))
}

/// A month's rent at a price: 0.58 % of it, to the next $50.
fn month(price: i64) -> i64 {
    (price * 58 / 10_000 + 25) / 50 * 50
}

/// What a sale brings: 5 % goes to the agent.
fn sale(price: i64) -> i64 {
    price - price / 20
}

pub(crate) fn lives() -> bool {
    state().hold != Hold::Not
}

pub(crate) fn is_ours(key: u32) -> bool {
    key & !0xff == ROWS
}

pub(crate) fn rows() -> Vec<menu::Entry> {
    if !crate::shopentry::in_settings(BAYSIDE) {
        return Vec::new();
    }
    [(RENT, "Bayside Apartment: rent"), (LEAVE, "Bayside Apartment: move out"), (SELL, "Bayside Apartment: sell"), (AHEAD, "Bayside Apartment: pay rent early")].map(|(key, name)| menu::Entry { key, name: name.into() }).into()
}

/// The home whose page a row is a button of, and its text.
pub(crate) fn detail(key: u32) -> Option<(u32, String, String)> {
    is_ours(key).then(|| (BAYSIDE, "Bayside Apartment".to_owned(), "Paid from your Bank of Hialeah account.".to_owned()))
}

/// The apartment's page and its buttons, and the rows to hide.
pub(crate) fn live() -> (Vec<(u32, menu::Live)>, Vec<u32>) {
    if !crate::shopentry::in_settings(BAYSIDE) {
        return (Vec::new(), vec![RENT, LEAVE, SELL, AHEAD]);
    }
    let s = state();
    let (price, bank) = (price(), crate::shopbank::balance());
    let sure = |key| s.sure.is_some_and(|x| x.0 == key && x.1.elapsed() < SURE_FOR);
    let button = |text: String| menu::Live { button: Some(text), price: Some("No charge".into()), ..Default::default() };
    let in_bank = format!("In your bank: {}.", money(bank));
    match s.hold {
        Hold::Not => {
            let rent = month(price);
            let page = menu::Live {
                button: Some(format!("Buy for {}", money(price))),
                price: Some(money(price)),
                lines: vec![format!("Rent: {} a month.", money(rent)), format!("Deposit to rent: {}.", money(rent)), in_bank],
                ..Default::default()
            };
            (vec![(BAYSIDE, page), (RENT, button(format!("Rent for {} a month", money(rent))))], vec![LEAVE, SELL, AHEAD])
        }
        Hold::Rented { day, deposit, owed } => {
            let ahead = (day - s.today).max(0);
            let mut lines = vec![format!("Rent each day: {}.", money(deposit / MONTH)), format!("Your deposit: {}.", money(deposit)), in_bank];
            if owed > 0 {
                lines.insert(0, format!("Rent you owe: {}.", money(owed)));
            } else if ahead > 0 && s.today > 0 {
                lines.insert(0, format!("Paid ahead: {ahead} {}.", if ahead == 1 { "day" } else { "days" }));
            }
            let page = menu::Live { tag: Some("Rented".into()), button: Some(format!("Buy it for {}", money(price))), price: Some("Rented".into()), lines, ..Default::default() };
            let leave = if sure(LEAVE) { "Press again to move out".into() } else { "Move out".into() };
            let pay = if ahead + WEEK > MOST_AHEAD {
                menu::Live { button: Some("Rent paid ahead".into()), tag: Some(format!("{ahead} days")), disabled: true, ..Default::default() }
            } else {
                button(format!("Pay {WEEK} days early for {}", money(deposit / MONTH * WEEK)))
            };
            (vec![(BAYSIDE, page), (AHEAD, pay), (LEAVE, button(leave))], vec![RENT, SELL])
        }
        Hold::Bought { paid } => {
            let page = menu::Live {
                tag: Some("Owned".into()), button: Some("Owned".into()), price: Some("Owned".into()), disabled: true,
                lines: vec![format!("You paid: {}.", money(paid)), format!("Agent's fee if sold: {}.", money(price / 20)), in_bank],
                ..Default::default()
            };
            let sell = format!("{} for {}", if sure(SELL) { "Press again to sell" } else { "Sell" }, money(sale(price)));
            (vec![(BAYSIDE, page), (SELL, button(sell))], vec![RENT, LEAVE, AHEAD])
        }
    }
}

/// What a press does: money to the bank (less than 0: from it) under a name,
/// how it is held then, and the line for him.
fn press(key: u32, hold: Hold, price: i64, today: i64) -> Option<(Vec<(i64, &'static str)>, Hold, String)> {
    let rent = month(price);
    let back = |hold| match hold {
        // (Days paid ahead come back too.)
        Hold::Rented { day, deposit, owed } => (deposit + (day - today).max(0) * (deposit / MONTH) - owed).max(0),
        _ => 0,
    };
    Some(match (key, hold) {
        (BAYSIDE, Hold::Not | Hold::Rented { .. }) => {
            let mut pay = vec![(-price, "Bayside Apartment")];
            if back(hold) > 0 {
                pay.push((back(hold), "Deposit back"));
            }
            (pay, Hold::Bought { paid: price }, format!("Bayside Apartment is yours, for {}.", money(price)))
        }
        (RENT, Hold::Not) => (vec![(-rent, "Bayside deposit")], Hold::Rented { day: today, deposit: rent, owed: 0 }, format!("You are renting Bayside Apartment. {} a day comes out of your bank.", money(rent / MONTH))),
        (AHEAD, Hold::Rented { day, deposit, owed }) => {
            let paid = day.max(today) + WEEK;
            if paid - today > MOST_AHEAD {
                return None;
            }
            let cost = deposit / MONTH * WEEK + owed;
            (vec![(-cost, "Bayside rent")], Hold::Rented { day: paid, deposit, owed: 0 }, format!("Rent paid. You are {} days ahead at Bayside Apartment.", paid - today))
        }
        (LEAVE, Hold::Rented { .. }) => (vec![(back(hold), "Deposit back")], Hold::Not, format!("You moved out of Bayside Apartment. {} is back in your bank.", money(back(hold)))),
        (SELL, Hold::Bought { .. }) => (vec![(sale(price), "Sold: Bayside Apartment")], Hold::Not, format!("Bayside Apartment sold. {} is in your bank.", money(sale(price)))),
        _ => return None,
    })
}

/// A button of the page, on the script thread.
pub(crate) fn ask(key: u32) {
    if !crate::modsave::ready() {
        menu::status("Wait for your save to load.");
        return;
    }
    let mut s = state();
    if s.today == 0 {
        menu::status("Try again in a moment.");
        return;
    }
    let Some((pay, hold, line)) = press(key, s.hold, price(), s.today) else { return };
    if matches!(key, LEAVE | SELL) {
        if !AWAY.load(Ordering::Relaxed) {
            menu::status("Leave the apartment first. The door locks behind you.");
            return;
        }
        if !s.sure.take().is_some_and(|x| x.0 == key && x.1.elapsed() < SURE_FOR) {
            s.sure = Some((key, Instant::now()));
            menu::status("Are you sure? Press it once more.");
            return;
        }
    }
    s.sure = None;
    let cost: i64 = -pay.iter().map(|p| p.0).filter(|n| *n < 0).sum::<i64>();
    let short = cost - crate::shopbank::balance();
    if short > 0 {
        menu::status(format!("You need {} more in the Bank of Hialeah. Deposit it there first.", money(short)));
        return;
    }
    for (amount, what) in pay {
        if amount < 0 { crate::shopbank::charge(-amount, what); } else { crate::shopbank::put(amount, what); }
    }
    tracing::info!("lease: {:?} -> {hold:?}", s.hold);
    s.hold = hold;
    menu::status(line);
}

/// The days since the last look: how much is to be paid now, all of it owed
/// until it is.
fn days(hold: &mut Hold, today: i64) -> i64 {
    let Hold::Rented { day, deposit, owed } = hold else { return 0 };
    if today > *day {
        *owed += (today - *day).min(MOST_DAYS) * (*deposit / MONTH);
        *day = today;
    }
    *owed
}

/// # Safety
/// On the script thread, now and then; `away` whether he is well clear of
/// the apartment.
pub(crate) unsafe fn tick(image: usize, away: bool) {
    AWAY.store(away, Ordering::Relaxed);
    if !crate::modsave::ready() {
        return;
    }
    // SAFETY: by contract.
    let clock = unsafe { crate::shopclock::epoch(image) };
    if clock <= 0 {
        return;
    }
    let mut s = state();
    let new_day = s.today != clock.div_euclid(DAY);
    s.today = clock.div_euclid(DAY);
    let today = s.today;
    let due = days(&mut s.hold, today);
    let Hold::Rented { deposit, owed, .. } = &mut s.hold else { return };
    if due == 0 {
        return;
    }
    let paid = due.min(crate::shopbank::balance());
    if paid > 0 {
        crate::shopbank::charge(paid, "Bayside rent");
        *owed -= paid;
        tracing::info!("lease: {} rent paid, {} owed", money(paid), money(*owed));
    }
    let (left, day_rent) = (*owed, *deposit / MONTH);
    if left > 0 && left > day_rent * PATIENCE && away {
        s.hold = Hold::Not;
        tracing::info!("lease: ended, {} owed", money(left));
        menu::status("You were evicted from Bayside Apartment. The rent was not paid, so the landlord kept your deposit.");
    } else if left > 0 && new_day {
        menu::status(format!("Rent is late at Bayside Apartment. You owe {}. Put money in the Bank of Hialeah.", money(left)));
    }
}

pub(crate) fn save_lines() -> Vec<String> {
    match state().hold {
        Hold::Not => vec![],
        Hold::Rented { day, deposit, owed } => vec![format!("lease rent day {day} deposit {deposit} owed {owed}")],
        Hold::Bought { paid } => vec![format!("lease own paid {paid}")],
    }
}

pub(crate) fn restore(lines: &[String]) {
    let mut hold = Hold::Not;
    for w in crate::modsave::tagged(lines, "lease") {
        let n = |name| crate::modsave::field::<i64>(&w, name).map(|v| v.max(0));
        match w.first().copied() {
            Some("rent") => if let (Some(day), Some(deposit)) = (n("day"), n("deposit")) {
                hold = Hold::Rented { day, deposit, owed: n("owed").unwrap_or(0) };
            },
            Some("own") => hold = Hold::Bought { paid: n("paid").unwrap_or(0) },
            _ => {}
        }
    }
    let mut s = state();
    (s.hold, s.today, s.sure) = (hold, 0, None);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_rented_bought_and_sold_through_the_bank() {
        let p = 465_000;
        assert_eq!((month(p), month(p) / MONTH, sale(p)), (2_700, 90, 441_750));
        let (pay, rented, _) = press(RENT, Hold::Not, p, 100).unwrap();
        assert_eq!((pay, rented), (vec![(-2_700, "Bayside deposit")], Hold::Rented { day: 100, deposit: 2_700, owed: 0 }));
        // Bought while he rents it: the deposit comes back, less what he owes.
        let late = Hold::Rented { day: 100, deposit: 2_700, owed: 200 };
        let (pay, own, _) = press(BAYSIDE, late, p, 101).unwrap();
        assert_eq!((pay, own), (vec![(-p, "Bayside Apartment"), (2_500, "Deposit back")], Hold::Bought { paid: p }));
        assert_eq!(press(SELL, own, p, 101).unwrap().0, [(441_750, "Sold: Bayside Apartment")]);
        assert_eq!(press(LEAVE, late, p, 101).unwrap().1, Hold::Not);
        // A week early, up to four; what is left of it comes back.
        let mut h = rented;
        for n in 1..=4 {
            let (pay, next, _) = press(AHEAD, h, p, 100).unwrap();
            assert_eq!((pay, next), (vec![(-630, "Bayside rent")], Hold::Rented { day: 100 + 7 * n, deposit: 2_700, owed: 0 }));
            h = next;
        }
        assert!(press(AHEAD, h, p, 100).is_none());
        assert_eq!((days(&mut h, 128), days(&mut h, 129)), (0, 90));
        let early = Hold::Rented { day: 107, deposit: 2_700, owed: 0 };
        assert_eq!(press(LEAVE, early, p, 102).unwrap().0, [(2_700 + 450, "Deposit back")]);
        assert_eq!(press(AHEAD, late, p, 101).unwrap().0, [(-830, "Bayside rent")]);
        for (key, hold) in [(AHEAD, own), (AHEAD, Hold::Not), (SELL, Hold::Not), (SELL, rented), (LEAVE, Hold::Not), (LEAVE, own), (RENT, own), (RENT, rented), (BAYSIDE, own)] {
            assert!(press(key, hold, p, 1).is_none(), "{key:x} {hold:?}");
        }
    }

    #[test]
    fn rent_is_owed_once_for_each_day() {
        let mut h = Hold::Rented { day: 100, deposit: 2_700, owed: 0 };
        assert_eq!((days(&mut h, 100), days(&mut h, 101), days(&mut h, 101)), (0, 90, 90));
        assert_eq!(days(&mut h, 103), 270);
        // The clock jumped a year: a month at most. Back: nothing.
        assert_eq!(days(&mut h, 500), 270 + 2_700);
        assert_eq!(days(&mut h, 400), 2_970);
        assert_eq!(days(&mut Hold::Bought { paid: 1 }, 9), 0);
    }

    #[test]
    fn it_is_kept_with_the_save() {
        for line in ["lease rent day 18145 deposit 2700 owed 90", "lease own paid 465000"] {
            restore(&[line.to_owned()]);
            assert!(lives());
            assert_eq!(save_lines(), [line]);
        }
        restore(&[]);
        assert!(!lives() && save_lines().is_empty());
    }
}
