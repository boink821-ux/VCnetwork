//! Homes he can rent: Bayside Apartment and the Pegassi Penthouse (their pages
//! under Homes).
//!
//! The penthouse is bought as any home, by the title's own deed (its three
//! garage bays come with that); here it is only rented, and given back. Rent
//! is that of the dearest condo let in Miami-Dade in 2024, and its price that
//! of a real tower penthouse with room for eleven cars.
//!
//! Bayside is his by this state, kept with the save (tag `lease`), and paid for
//! from his bank (shopbank.rs), where its sale and the deposit go too.
//!
//! The price is that of a one-bedroom condo in Edgewater, Miami, in 2026
//! (pandamart.ini `bayside_apartment`); a month's rent follows from it, and is
//! paid by the title's day, a thirtieth each. Three days without it and the
//! lease ends, the deposit kept. Nothing changes hands while he is in or near
//! the apartment: its door locks with it.

use crate::shopentry::{BAYSIDE, PENTHOUSE};
use crate::shopmoney::money;
use larp_hle::settings::shop as menu;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const ROWS: u32 = 0x4c45_5300;
/// What a row does; the row is this, its place's number and ROWS.
const RENT: u32 = 1;
const LEAVE: u32 = 2;
const SELL: u32 = 3;
const AHEAD: u32 = 4;

struct Place {
    key: u32,
    name: &'static str,
    price: crate::shopconfig::K,
    /// A month's rent, in hundredths of a percent of the price.
    share: i64,
    /// In the save, before the rest of its line.
    tag: &'static str,
    /// In the bank's list.
    rent: &'static str,
    deposit: &'static str,
}

const PLACES: [Place; 2] = [
    Place { key: BAYSIDE, name: "Bayside Apartment", price: crate::shopconfig::K::HOME_BAYSIDE_APARTMENT, share: 58, tag: "", rent: "Bayside rent", deposit: "Bayside deposit" },
    Place { key: PENTHOUSE, name: "Pegassi Penthouse", price: crate::shopconfig::K::HOME_PEGASSI_PENTHOUSE, share: 54, tag: "pegassi", rent: "Penthouse rent", deposit: "Penthouse deposit" },
];
const TOWER: usize = 1;

fn row(place: usize, what: u32) -> u32 {
    ROWS | (place as u32) << 4 | what
}

/// The place and what is to be done, by the key pressed (Bayside's own page: 0,
/// it is bought).
fn meant(key: u32) -> Option<(usize, u32)> {
    if key == BAYSIDE {
        return Some((0, 0));
    }
    let place = (key >> 4 & 0xf) as usize;
    (is_ours(key) && place < PLACES.len()).then_some((place, key & 0xf))
}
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

#[derive(Clone, Copy)]
struct State {
    hold: Hold,
    /// The title's day, once read.
    today: i64,
    /// A sale or leaving asked once: it takes a second press.
    sure: Option<(u32, Instant)>,
}

static STATE: Mutex<[State; 2]> = Mutex::new([State { hold: Hold::Not, today: 0, sure: None }; 2]);
static AWAY: [AtomicBool; 2] = [const { AtomicBool::new(false) }; 2];
/// The penthouse is his by the title's deed; it is to be taken back.
static DEED: AtomicBool = AtomicBool::new(false);
static GIVES_UP: AtomicBool = AtomicBool::new(false);

fn state() -> std::sync::MutexGuard<'static, [State; 2]> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

fn price(p: &Place) -> i64 {
    i64::from(crate::shopconfig::money(p.price))
}

/// A month's rent at a price, to the next $50.
fn month(p: &Place, price: i64) -> i64 {
    (price * p.share / 10_000 + 25) / 50 * 50
}

/// What a sale brings: 5 % goes to the agent.
fn sale(price: i64) -> i64 {
    price - price / 20
}

pub(crate) fn lives(key: u32) -> bool {
    PLACES.iter().position(|p| p.key == key).is_some_and(|i| state()[i].hold != Hold::Not)
}

/// Once: he gave the penthouse's deed back (shopentry.rs takes it).
pub(crate) fn gives_up() -> bool {
    GIVES_UP.swap(false, Ordering::AcqRel)
}

pub(crate) fn is_ours(key: u32) -> bool {
    key & !0xff == ROWS
}

pub(crate) fn rows() -> Vec<menu::Entry> {
    PLACES.iter().enumerate().filter(|(_, p)| crate::shopentry::in_settings(p.key)).flat_map(|(i, p)| {
        [(RENT, "rent"), (LEAVE, "move out"), (SELL, "sell"), (AHEAD, "pay rent early")].map(|(what, name)| menu::Entry { key: row(i, what), name: format!("{}: {name}", p.name) })
    }).collect()
}

/// The home whose page a row is a button of, and its text.
pub(crate) fn detail(key: u32) -> Option<(u32, String, String)> {
    let p = &PLACES[meant(key).filter(|_| is_ours(key))?.0];
    Some((p.key, p.name.to_owned(), "Paid from your Bank of Hialeah account.".to_owned()))
}

/// The homes' pages and their buttons, and the rows to hide.
pub(crate) fn live() -> (Vec<(u32, menu::Live)>, Vec<u32>) {
    let (mut all, mut hidden) = (Vec::new(), Vec::new());
    let states = *state();
    for (i, (p, s)) in PLACES.iter().zip(&states).enumerate() {
        let (page, shown) = if crate::shopentry::in_settings(p.key) { shows(i, p, s, crate::shopbank::balance(), i == TOWER && DEED.load(Ordering::Relaxed)) } else { (None, Vec::new()) };
        hidden.extend([RENT, LEAVE, SELL, AHEAD].into_iter().filter(|w| !shown.iter().any(|x| x.0 == *w)).map(|w| row(i, w)));
        all.extend(page.map(|l| (p.key, l)));
        all.extend(shown.into_iter().map(|(w, l)| (row(i, w), l)));
    }
    (all, hidden)
}

/// The penthouse's page is the shop's own; these are its words here.
pub(crate) fn dress(live: &mut Vec<(u32, menu::Live)>) {
    let s = state()[TOWER];
    if !crate::shopentry::in_settings(PENTHOUSE) || DEED.load(Ordering::Relaxed) {
        return;
    }
    let p = &PLACES[TOWER];
    let mut lines = match s.hold {
        Hold::Rented { day, deposit, owed } => rented(&s, day, deposit, owed),
        _ => {
            let rent = month(p, price(p));
            vec![format!("Rent: {} a month.", money(rent)), format!("Deposit to rent: {}.", money(rent))]
        }
    };
    lines.push(format!("In your bank: {}.", money(crate::shopbank::balance())));
    let at = live.iter().position(|l| l.0 == PENTHOUSE).unwrap_or_else(|| {
        live.push((PENTHOUSE, menu::Live::default()));
        live.len() - 1
    });
    if s.hold != Hold::Not {
        live[at].1.tag = Some("Rented".into());
    }
    live[at].1.lines.splice(0..0, lines);
}

fn rented(s: &State, day: i64, deposit: i64, owed: i64) -> Vec<String> {
    let ahead = (day - s.today).max(0);
    let mut lines = vec![format!("Rent each day: {}.", money(deposit / MONTH)), format!("Your deposit: {}.", money(deposit))];
    if owed > 0 {
        lines.insert(0, format!("Rent you owe: {}.", money(owed)));
    } else if ahead > 0 && s.today > 0 {
        lines.insert(0, format!("Paid ahead: {ahead} {}.", if ahead == 1 { "day" } else { "days" }));
    }
    lines
}

/// One place: its page (Bayside's only) and the buttons shown on it.
fn shows(i: usize, p: &Place, s: &State, bank: i64, deed: bool) -> (Option<menu::Live>, Vec<(u32, menu::Live)>) {
    let price = price(p);
    let sure = |what| s.sure.is_some_and(|x| x.0 == row(i, what) && x.1.elapsed() < SURE_FOR);
    let button = |text: String| menu::Live { button: Some(text), price: Some("No charge".into()), ..Default::default() };
    let in_bank = format!("In your bank: {}.", money(bank));
    let own = |page| (i != TOWER).then_some(page);
    match s.hold {
        Hold::Not if deed => {
            let text = if sure(LEAVE) { "Press again to give it back" } else { "Give it back" };
            (None, vec![(LEAVE, button(text.into()))])
        }
        Hold::Not => {
            let rent = month(p, price);
            let page = menu::Live {
                button: Some(format!("Buy for {}", money(price))),
                price: Some(money(price)),
                lines: vec![format!("Rent: {} a month.", money(rent)), format!("Deposit to rent: {}.", money(rent)), in_bank],
                ..Default::default()
            };
            (own(page), vec![(RENT, button(format!("Rent for {} a month", money(rent))))])
        }
        Hold::Rented { day, deposit, owed } => {
            let ahead = (day - s.today).max(0);
            let mut lines = rented(s, day, deposit, owed);
            lines.push(in_bank);
            let page = menu::Live { tag: Some("Rented".into()), button: Some(format!("Buy it for {}", money(price))), price: Some("Rented".into()), lines, ..Default::default() };
            let leave = if sure(LEAVE) { "Press again to move out".into() } else { "Move out".into() };
            let pay = if ahead + WEEK > MOST_AHEAD {
                menu::Live { button: Some("Rent paid ahead".into()), tag: Some(format!("{ahead} days")), disabled: true, ..Default::default() }
            } else {
                button(format!("Pay {WEEK} days early for {}", money(deposit / MONTH * WEEK)))
            };
            (own(page), vec![(AHEAD, pay), (LEAVE, button(leave))])
        }
        Hold::Bought { paid } => {
            let page = menu::Live {
                tag: Some("Owned".into()), button: Some("Owned".into()), price: Some("Owned".into()), disabled: true,
                lines: vec![format!("You paid: {}.", money(paid)), format!("Agent's fee if sold: {}.", money(price / 20)), in_bank],
                ..Default::default()
            };
            let sell = format!("{} for {}", if sure(SELL) { "Press again to sell" } else { "Sell" }, money(sale(price)));
            (own(page), vec![(SELL, button(sell))])
        }
    }
}

/// What comes back to him as he goes: the deposit and the days paid ahead,
/// less what he owes.
fn back(hold: Hold, today: i64) -> i64 {
    match hold {
        Hold::Rented { day, deposit, owed } => (deposit + (day - today).max(0) * (deposit / MONTH) - owed).max(0),
        _ => 0,
    }
}

/// What a press does: money to the bank (less than 0: from it) under a name,
/// how it is held then, and the line for him.
fn press(p: &Place, what: u32, hold: Hold, price: i64, today: i64) -> Option<(Vec<(i64, &'static str)>, Hold, String)> {
    let (rent, name) = (month(p, price), p.name);
    let returned = back(hold, today);
    Some(match (what, hold) {
        (0, Hold::Not | Hold::Rented { .. }) => {
            let mut pay = vec![(-price, name)];
            if returned > 0 {
                pay.push((returned, "Deposit back"));
            }
            (pay, Hold::Bought { paid: price }, format!("{name} is yours, for {}.", money(price)))
        }
        (RENT, Hold::Not) => (vec![(-rent, p.deposit)], Hold::Rented { day: today, deposit: rent, owed: 0 }, format!("You are renting {name}. {} a day comes out of your bank.", money(rent / MONTH))),
        (AHEAD, Hold::Rented { day, deposit, owed }) => {
            let paid = day.max(today) + WEEK;
            if paid - today > MOST_AHEAD {
                return None;
            }
            let cost = deposit / MONTH * WEEK + owed;
            (vec![(-cost, p.rent)], Hold::Rented { day: paid, deposit, owed: 0 }, format!("Rent paid. You are {} days ahead at {name}.", paid - today))
        }
        (LEAVE, Hold::Rented { .. }) => (vec![(returned, "Deposit back")], Hold::Not, format!("You moved out of {name}. {} is back in your bank.", money(returned))),
        (SELL, Hold::Bought { .. }) => (vec![(sale(price), "Sold: Bayside Apartment")], Hold::Not, format!("{name} sold. {} is in your bank.", money(sale(price)))),
        _ => return None,
    })
}

/// A button of the pages, on the script thread.
pub(crate) fn ask(key: u32) {
    let Some((i, what)) = meant(key) else { return };
    let p = &PLACES[i];
    if !crate::modsave::ready() {
        menu::status("Wait for your save to load.");
        return;
    }
    let mut all = state();
    let s = &mut all[i];
    if s.today == 0 {
        menu::status("Try again in a moment.");
        return;
    }
    let deed = i == TOWER && DEED.load(Ordering::Relaxed);
    if deed && what != LEAVE {
        menu::status("You already own it.");
        return;
    }
    let next = if deed { None } else { press(p, what, s.hold, price(p), s.today) };
    if next.is_none() && !deed {
        return;
    }
    if matches!(what, LEAVE | SELL) {
        if !AWAY[i].load(Ordering::Relaxed) {
            menu::status("Leave the place first. The door locks behind you.");
            return;
        }
        if !s.sure.take().is_some_and(|x| x.0 == key && x.1.elapsed() < SURE_FOR) {
            s.sure = Some((key, Instant::now()));
            menu::status(if deed { "You get nothing back for it. Press it once more to be sure." } else { "Are you sure? Press it once more." });
            return;
        }
    }
    s.sure = None;
    let Some((pay, hold, line)) = next else {
        GIVES_UP.store(true, Ordering::Release);
        return;
    };
    let cost: i64 = -pay.iter().map(|p| p.0).filter(|n| *n < 0).sum::<i64>();
    let short = cost - crate::shopbank::balance();
    if short > 0 {
        menu::status(format!("You need {} more in the Bank of Hialeah. Deposit it there first.", money(short)));
        return;
    }
    for (amount, what) in pay {
        if amount < 0 { crate::shopbank::charge(-amount, what); } else { crate::shopbank::put(amount, what); }
    }
    tracing::info!("lease: {} {:?} -> {hold:?}", p.name, s.hold);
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
/// each place, `deed` whether the penthouse is bought.
pub(crate) unsafe fn tick(image: usize, away: [bool; 2], deed: bool) {
    AWAY.iter().zip(away).for_each(|(a, v)| a.store(v, Ordering::Relaxed));
    if !crate::modsave::ready() {
        return;
    }
    DEED.store(deed, Ordering::Relaxed);
    // SAFETY: by contract.
    let clock = unsafe { crate::shopclock::epoch(image) };
    if clock <= 0 {
        return;
    }
    let today = clock.div_euclid(DAY);
    for (i, s) in state().iter_mut().enumerate() {
        // Bought while he rented it: the deposit comes back.
        if i == TOWER && deed && s.hold != Hold::Not {
            let returned = back(s.hold, today);
            tracing::info!("lease: the penthouse is bought, {} back", money(returned));
            crate::shopbank::put(returned, "Deposit back");
            s.hold = Hold::Not;
        }
        day(&PLACES[i], s, today, away[i]);
    }
}

fn day(p: &Place, s: &mut State, today: i64, away: bool) {
    let new_day = s.today != today;
    s.today = today;
    let due = days(&mut s.hold, today);
    let Hold::Rented { deposit, owed, .. } = &mut s.hold else { return };
    if due == 0 {
        return;
    }
    let paid = due.min(crate::shopbank::balance());
    if paid > 0 {
        crate::shopbank::charge(paid, p.rent);
        *owed -= paid;
        tracing::info!("lease: {}: {} rent paid, {} owed", p.name, money(paid), money(*owed));
    }
    let (left, day_rent) = (*owed, *deposit / MONTH);
    if left > 0 && left > day_rent * PATIENCE && away {
        s.hold = Hold::Not;
        tracing::info!("lease: {} ended, {} owed", p.name, money(left));
        menu::status(format!("You were evicted from {}. The rent was not paid, so the landlord kept your deposit.", p.name));
    } else if left > 0 && new_day {
        menu::status(format!("Rent is late at {}. You owe {}. Put money in the Bank of Hialeah.", p.name, money(left)));
    }
}

pub(crate) fn save_lines() -> Vec<String> {
    PLACES.iter().zip(state().iter()).filter_map(|(p, s)| {
        let line = match s.hold {
            Hold::Not => return None,
            Hold::Rented { day, deposit, owed } => format!("rent day {day} deposit {deposit} owed {owed}"),
            Hold::Bought { paid } => format!("own paid {paid}"),
        };
        Some(if p.tag.is_empty() { format!("lease {line}") } else { format!("lease {} {line}", p.tag) })
    }).collect()
}

pub(crate) fn restore(lines: &[String]) {
    let mut holds = [Hold::Not; 2];
    for w in crate::modsave::tagged(lines, "lease") {
        let i = PLACES.iter().position(|p| w.first() == Some(&p.tag)).unwrap_or(0);
        let w = &w[usize::from(i > 0)..];
        let w = w.to_vec();
        let n = |name| crate::modsave::field::<i64>(&w, name).map(|v| v.max(0));
        match w.first().copied() {
            Some("rent") => if let (Some(day), Some(deposit)) = (n("day"), n("deposit")) {
                holds[i] = Hold::Rented { day, deposit, owed: n("owed").unwrap_or(0) };
            },
            // (The penthouse is owned by its deed alone.)
            Some("own") if i != TOWER => holds[i] = Hold::Bought { paid: n("paid").unwrap_or(0) },
            _ => {}
        }
    }
    for (s, hold) in state().iter_mut().zip(holds) {
        *s = State { hold, today: 0, sure: None };
    }
    DEED.store(false, Ordering::Relaxed);
    GIVES_UP.store(false, Ordering::Release);
}

#[cfg(test)]
mod tests {
    use super::*;

    const B: &Place = &PLACES[0];

    #[test]
    fn it_is_rented_bought_and_sold_through_the_bank() {
        let p = 465_000;
        assert_eq!((month(B, p), month(B, p) / MONTH, sale(p)), (2_700, 90, 441_750));
        let (pay, rented, _) = press(B, RENT, Hold::Not, p, 100).unwrap();
        assert_eq!((pay, rented), (vec![(-2_700, "Bayside deposit")], Hold::Rented { day: 100, deposit: 2_700, owed: 0 }));
        // Bought while he rents it: the deposit comes back, less what he owes.
        let late = Hold::Rented { day: 100, deposit: 2_700, owed: 200 };
        let (pay, own, _) = press(B, 0, late, p, 101).unwrap();
        assert_eq!((pay, own), (vec![(-p, "Bayside Apartment"), (2_500, "Deposit back")], Hold::Bought { paid: p }));
        assert_eq!(press(B, SELL, own, p, 101).unwrap().0, [(441_750, "Sold: Bayside Apartment")]);
        assert_eq!(press(B, LEAVE, late, p, 101).unwrap().1, Hold::Not);
        // A week early, up to four; what is left of it comes back.
        let mut h = rented;
        for n in 1..=4 {
            let (pay, next, _) = press(B, AHEAD, h, p, 100).unwrap();
            assert_eq!((pay, next), (vec![(-630, "Bayside rent")], Hold::Rented { day: 100 + 7 * n, deposit: 2_700, owed: 0 }));
            h = next;
        }
        assert!(press(B, AHEAD, h, p, 100).is_none());
        assert_eq!((days(&mut h, 128), days(&mut h, 129)), (0, 90));
        let early = Hold::Rented { day: 107, deposit: 2_700, owed: 0 };
        assert_eq!(press(B, LEAVE, early, p, 102).unwrap().0, [(2_700 + 450, "Deposit back")]);
        assert_eq!(press(B, AHEAD, late, p, 101).unwrap().0, [(-830, "Bayside rent")]);
        for (key, hold) in [(AHEAD, own), (AHEAD, Hold::Not), (SELL, Hold::Not), (SELL, rented), (LEAVE, Hold::Not), (LEAVE, own), (RENT, own), (RENT, rented), (0, own)] {
            assert!(press(B, key, hold, p, 1).is_none(), "{key:x} {hold:?}");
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
            assert!(lives(BAYSIDE));
            assert_eq!(save_lines(), [line]);
        }
        restore(&[]);
        assert!(!lives(BAYSIDE) && save_lines().is_empty());
    }

    #[test]
    fn the_penthouse_is_rented_beside_the_apartment() {
        let p = &PLACES[TOWER];
        assert_eq!((month(p, 25_000_000), month(p, 25_000_000) / MONTH), (135_000, 4_500));
        assert_eq!((meant(row(TOWER, RENT)), meant(row(0, SELL)), meant(BAYSIDE), meant(PENTHOUSE)), (Some((TOWER, RENT)), Some((0, SELL)), Some((0, 0)), None));
        assert_eq!(detail(row(TOWER, AHEAD)).unwrap().0, PENTHOUSE);
        let (pay, hold, _) = press(p, RENT, Hold::Not, 25_000_000, 50).unwrap();
        assert_eq!((pay, back(hold, 50)), (vec![(-135_000, "Penthouse deposit")], 135_000));
        let lines = ["lease own paid 465000", "lease pegassi rent day 50 deposit 135000 owed 4500"].map(String::from);
        restore(&lines);
        assert!(lives(BAYSIDE) && lives(PENTHOUSE));
        assert_eq!(save_lines(), lines);
        // By its deed: nothing to rent, only to give back.
        let s = State { hold: Hold::Not, today: 50, sure: None };
        let shown = |s: &State, deed| shows(TOWER, p, s, 0, deed).1.iter().map(|x| x.0).collect::<Vec<_>>();
        assert_eq!((shown(&s, true), shown(&s, false), shown(&State { hold, ..s }, false)), (vec![LEAVE], vec![RENT], vec![AHEAD, LEAVE]));
        restore(&[]);
    }
}
