//! Surplus State Vehicle Auctions (owner, 2026-12-24): the market's tab with
//! every military vehicle and the state's own. Half of them are up each
//! in-game day. He bids on the vehicle's page, others bid against him, and
//! what he wins goes the shop's normal way: the winning bid is its price, it
//! parks in his garage (planes and helicopters in the hangar) and the game's
//! own apps know it like any other. `surplus_auctions = 0` sells them at
//! their fixed prices. Buy now sells
//! any of them on any day at the full price. Bids are not saved; nothing is
//! paid before a win.

use super::*;
use crate::shopconfig::{self as cfg, K};
use std::sync::Mutex;

/// The models, two halves of a day's sale in turn.
pub(crate) const MODELS: [&str; 10] = ["patriot3", "riot", "rhino", "apc", "ridgway", "polmav", "buzzard", "valkyrie", "cargobob", "lazer"];
const A_DAY: usize = MODELS.len() / 2;

/// Others who bid.
const OTHERS: [&str; 6] = ["a war museum", "a movie studio", "a scrap dealer", "a guy with a bunker", "a rich collector", "a militia in Ambrosia"];

// How long each side has, in ms the game runs.
const THEY_ANSWER: (u64, u64) = (2_500, 6_500);
const GOING_ONCE: u64 = 7_000;
const GOING_TWICE: u64 = 11_000;
const HAMMER: u64 = 15_000;
const YOU_ANSWER: u64 = 45_000;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Phase {
    /// His bid is the highest, since then.
    Yours(u32, u64),
    /// Theirs is.
    Theirs(u32, u64),
    /// The hammer fell for him: to be paid.
    Won(u32),
    /// Over for today; whether he has it.
    Gone(bool, u32),
}

#[derive(Default)]
struct State {
    /// The in-game day, once read.
    day: Option<i64>,
    /// Time that ran while the game did.
    clock: u64,
    last: u64,
    lots: Vec<(u32, i64, Phase)>,
}

static STATE: Mutex<State> = Mutex::new(State { day: None, clock: 0, last: 0, lots: Vec::new() });

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

fn keys() -> &'static [u32; MODELS.len()] {
    static KEYS: std::sync::OnceLock<[u32; MODELS.len()]> = std::sync::OnceLock::new();
    KEYS.get_or_init(|| MODELS.map(|m| joaat(format!("vehiclespec_{m}_base_spec_item").as_bytes())))
}

/// The Buy now buttons' keys ("SU"), by place in MODELS.
const NOW: u32 = 0x5355_0000;

pub(crate) fn rows() -> Vec<menu::Entry> {
    MODELS.iter().enumerate().map(|(i, m)| menu::Entry { key: NOW | i as u32, name: format!("Buy now: {m}") }).collect()
}

/// The vehicle of a Buy now button.
pub(crate) fn buy_now(key: u32) -> Option<u32> {
    if key & 0xffff_0000 != NOW { return None; }
    keys().get((key & 0xffff) as usize).copied()
}

pub(crate) fn is_lot(key: u32) -> bool {
    keys().contains(&key)
}

fn on() -> bool {
    cfg::int(K::SURPLUS_AUCTIONS) != 0 && !menu::free()
}

fn mix(a: i64, b: u32) -> u64 {
    let mut x = (a as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ u64::from(b).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ x >> 30).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ x >> 31
}

/// Whether lot `key` is up on in-game day `day`: every one is up once in two days.
fn up(day: i64, key: u32) -> bool {
    let mut all = *keys();
    all.sort_by_key(|&k| mix(day.div_euclid(2), k));
    let half = day.rem_euclid(2) as usize * A_DAY;
    all[half..half + A_DAY].contains(&key)
}

fn days_until(day: i64, key: u32) -> i64 {
    (1..=4).find(|n| up(day + n, key)).unwrap_or(1)
}

/// Two figures and noughts.
fn round(v: f64) -> u32 {
    let unit = 10f64.powf(v.max(1.).log10().floor() - 1.);
    ((v / unit).round() * unit).max(1.) as u32
}

fn worth(key: u32) -> u32 {
    cfg::vehicle_price(key).or_else(|| unsold_price(key)).unwrap_or(1_000_000)
}

/// The first bid, what each bid adds, and what the others go up to.
fn terms(day: i64, key: u32, worth: u32) -> (u32, u32, u32) {
    let w = f64::from(worth);
    let most = 0.60 + (mix(day, key) % 56) as f64 / 100.;
    (round(w * 0.4), round(w * 0.05), (w * most) as u32)
}

fn other(day: i64, key: u32) -> &'static str {
    OTHERS[(mix(day, key) >> 20) as usize % OTHERS.len()]
}

fn next_bid(phase: Option<Phase>, open: u32, step: u32) -> Option<u32> {
    match phase {
        None => Some(open),
        Some(Phase::Theirs(at, _)) => Some(at.saturating_add(step)),
        _ => None,
    }
}

/// Where a lot is `now`; what is said when that changed.
fn later(phase: Phase, day: i64, key: u32, worth: u32, now: u64) -> Phase {
    let (_, step, most) = terms(day, key, worth);
    match phase {
        Phase::Yours(at, since) => {
            let gone = now.saturating_sub(since);
            let think = THEY_ANSWER.0 + mix(day ^ i64::from(at), key) % (THEY_ANSWER.1 - THEY_ANSWER.0);
            if at.saturating_add(step) <= most {
                if gone >= think { Phase::Theirs(at + step, now) } else { phase }
            } else if gone >= HAMMER {
                Phase::Won(at)
            } else {
                phase
            }
        }
        Phase::Theirs(at, since) if now.saturating_sub(since) >= YOU_ANSWER => Phase::Gone(false, at),
        _ => phase,
    }
}

/// The bid he won lot `key` for and has not paid: its price.
pub(crate) fn won(key: u32) -> Option<u32> {
    if !is_lot(key) { return None; }
    state().lots.iter().find_map(|l| match l.2 { Phase::Won(p) if l.0 == key => Some(p), _ => None })
}

/// It was paid and is his.
pub(crate) fn done(key: u32) {
    if !is_lot(key) { return; }
    let mut s = state();
    for l in s.lots.iter_mut().filter(|l| l.0 == key) {
        if let Phase::Won(p) = l.2 { l.2 = Phase::Gone(true, p); }
    }
    // (Bought at once while others bid: that is over.)
    s.lots.retain(|l| l.0 != key || matches!(l.2, Phase::Gone(..)));
}

/// A load: the bids are off.
pub(crate) fn reset() {
    let mut s = state();
    s.lots.clear();
    s.day = None;
}

/// The button on a lot's page. False: it is bought as anything else is.
///
/// # Safety
/// As `call`, on the hook's script thread.
pub(super) unsafe fn ask(image: usize, key: u32) -> bool {
    if !is_lot(key) || !on() || won(key).is_some() { return false; }
    let shown = menu::catalog().iter().find(|e| e.key == key).map_or_else(String::new, menu::shown);
    let (day, phase) = {
        let s = state();
        let Some(day) = s.day else {
            menu::status("Wait for your save to load.");
            return true;
        };
        (day, s.lots.iter().find(|l| l.0 == key).map(|l| (l.1, l.2)))
    };
    let of = phase.map_or(day, |p| p.0);
    if phase.is_none() && !up(day, key) {
        menu::status("That one isn't up today.");
        return true;
    }
    let (open, step, _) = terms(of, key, worth(key));
    let Some(bid) = next_bid(phase.map(|p| p.1), open, step) else { return true };
    // What would refuse it after the win is looked at first.
    let fits = if uses_hangar(key) {
        hangar::check(key).map_err(str::to_owned)
    } else if depot::ours(key) {
        // SAFETY: by contract.
        depot::check(key).map_err(str::to_owned).and_then(|()| unsafe { room_for_one(image) })
    } else {
        // SAFETY: by contract.
        unsafe {
            let me = call(ORIGINAL.load(Ordering::Acquire), &[]);
            if me[0] == 0 && me[1] == 0 { return true; }
            let inventory = call(image + INVENTORY_ID_FROM_PED, &[me[0], me[1]])[0] as u32;
            lend_costs(image);
            vehicle_check(image, inventory, key)
        }
    };
    if let Err(why) = fits {
        tracing::info!("surplus: no bid on {key:08x}: {why}");
        menu::status(why);
        return true;
    }
    // (What he has bid elsewhere is spoken for.)
    let spoken: i64 = state().lots.iter().filter(|l| l.0 != key).map(|l| match l.2 { Phase::Yours(p, _) | Phase::Won(p) => i64::from(p), _ => 0 }).sum();
    if let Some(have) = menu::money_now() && have - spoken < i64::from(bid) {
        menu::status_args("You need {0} for that bid.", &[&larp_i18n::money(i64::from(bid))]);
        return true;
    }
    let mut s = state();
    let now = s.clock;
    s.lots.retain(|l| l.0 != key);
    s.lots.push((key, of, Phase::Yours(bid, now)));
    tracing::info!("surplus: he bids {bid} on {shown} ({key:08x}), worth {}", worth(key));
    menu::status_args("You bid {0}.", &[&larp_i18n::money(i64::from(bid))]);
    true
}

/// # Safety
/// As `ask`.
pub(super) unsafe fn tick(image: usize) {
    let real = now_ms();
    let mut s = state();
    let passed = real.saturating_sub(s.last);
    if passed < 250 { return; }
    s.last = real;
    if !crate::modsave::ready() || menu::world_ms().is_none() { return; }
    // SAFETY: by contract; a native with no argument.
    let day = unsafe { crate::shopclock::epoch(image) }.div_euclid(86_400);
    if !crate::shopclock::standing() { s.clock += passed.min(1_000); }
    if s.day != Some(day) {
        tracing::info!("surplus: day {day}, up: {}", MODELS.iter().zip(keys()).filter(|m| up(day, *m.1)).map(|m| *m.0).collect::<Vec<_>>().join(" "));
        s.day = Some(day);
        s.lots.retain(|l| !matches!(l.2, Phase::Gone(..)));
    }
    let now = s.clock;
    let mut said = Vec::new();
    for (key, day, phase) in &mut s.lots {
        let next = later(*phase, *day, *key, worth(*key), now);
        if next == *phase { continue; }
        tracing::info!("surplus: {key:08x}: {phase:?} -> {next:?}");
        *phase = next;
        said.push((*key, *day, next));
    }
    drop(s);
    for (key, day, phase) in said {
        let name = menu::catalog().iter().find(|e| e.key == key).map_or_else(String::new, menu::shown);
        let money = |v: u32| larp_i18n::money(i64::from(v));
        match phase {
            Phase::Theirs(p, _) => crate::shoprooms::bribes::note(format!("{name}: {} bid {}.", other(day, key), money(p))),
            Phase::Won(p) => {
                crate::shoprooms::bribes::note(format!("Sold! You won the {name} for {}.", money(p)));
                menu::ask(key);
            }
            Phase::Gone(false, p) => crate::shoprooms::bribes::note(format!("{name}: sold to {} for {}.", other(day, key), money(p))),
            _ => {}
        }
    }
}

/// The lots' pages over what the shop says of any vehicle; the Buy now
/// buttons that are not there now.
pub(crate) fn dress(live: &mut Vec<(u32, menu::Live)>) -> Vec<u32> {
    let mut hidden: Vec<u32> = (0..MODELS.len()).map(|i| NOW | i as u32).collect();
    if !on() { return hidden; }
    let s = state();
    let Some(today) = s.day else { return hidden };
    for (i, &key) in keys().iter().enumerate() {
        let lot = s.lots.iter().find(|l| l.0 == key);
        let at = live.iter().position(|l| l.0 == key);
        // No hangar for it, or the one aircraft of its kind is his.
        if at.is_some_and(|i| live[i].1.disabled) { continue; }
        let mut l = at.map(|i| live.swap_remove(i).1).unwrap_or_default();
        page(&mut l, key, today, lot.map(|l| (l.1, l.2)), worth(key), s.clock);
        live.push((key, l));
        // (Not over a bid of his that may win.)
        if !lot.is_some_and(|l| matches!(l.2, Phase::Yours(..) | Phase::Won(_))) {
            let button = NOW | i as u32;
            hidden.retain(|&k| k != button);
            live.push((button, menu::Live { button: Some("Buy now".into()), price: Some(larp_i18n::money(i64::from(worth(key)))), ..Default::default() }));
        }
    }
    hidden
}

fn page(l: &mut menu::Live, key: u32, today: i64, lot: Option<(i64, Phase)>, worth: u32, now: u64) {
    let money = |v: u32| larp_i18n::money(i64::from(v));
    let day = lot.map_or(today, |l| l.0);
    let (open, step, _) = terms(day, key, worth);
    let who = other(day, key);
    let mut state = |button: &str, tag: String, price: String, disabled| {
        l.button = Some(button.into());
        (l.tag, l.price, l.disabled) = (Some(tag), Some(price), disabled);
    };
    let left = |since: u64, all: u64| all.saturating_sub(now.saturating_sub(since)).div_ceil(1_000);
    let mut lines = vec![format!("Worth about: {}.", money(worth))];
    match lot.map(|l| l.1) {
        None if up(today, key) => {
            state("Bid", "Up now".into(), money(open), false);
            lines.push("Bids start at: ".to_owned() + &money(open) + ".");
        }
        None => {
            let n = days_until(today, key);
            state("Next auction", if n == 1 { "Tomorrow".into() } else { format!("In {n} days") }, money(worth), true);
        }
        Some(Phase::Theirs(p, since)) => {
            state("Bid", "Outbid".into(), money(p.saturating_add(step)), false);
            lines.push(format!("Highest bid: {}.", money(p)));
            lines.push(format!("Bidder: {who}."));
            lines.push(format!("Time left: {} seconds.", left(since, YOU_ANSWER)));
        }
        Some(Phase::Yours(p, since)) => {
            let gone = now.saturating_sub(since);
            state("Your bid", money(p), money(p), true);
            lines.push(format!("Status: {}.", if gone >= GOING_TWICE { "Going twice" } else if gone >= GOING_ONCE { "Going once" } else { "You have the highest bid" }));
        }
        Some(Phase::Won(p)) => {
            state("Pay", "You won".into(), money(p), false);
        }
        Some(Phase::Gone(mine, p)) => {
            state("Sold", if mine { "To you".into() } else { format!("To {who}") }, money(p), true);
        }
    }
    l.lines.splice(0..0, lines);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tracker comes off and it is his, whichever way it is kept: the
    /// airfield's and ours by `registration::Kept`, a garage's by its `live`.
    #[test]
    fn each_military_vehicle_is_kept_where_trackers_come_off() {
        for m in MODELS {
            let key = include_str!("vehicles.tsv").lines().filter_map(|l| l.split_once('\t')).find(|l| l.1.trim() == m).and_then(|l| u32::from_str_radix(l.0.trim_start_matches("0x"), 16).ok()).unwrap_or_else(|| panic!("{m}"));
            let ways = [crate::shoprooms::hangar::supported(key), crate::shoprooms::depot::ours(key), !crate::shoprooms::depot::ours(key) && super::super::garage_eligible(key).is_ok()];
            assert_eq!(ways.iter().filter(|w| **w).count(), 1, "{m}: {ways:?}");
        }
    }

    #[test]
    fn every_lot_is_a_listed_vehicle_and_up_once_in_two_days() {
        for (m, k) in MODELS.iter().zip(keys()) {
            assert_eq!(spec_item_of(m), Some(*k), "{m}");
            assert!(cfg::vehicle_price(*k).is_some(), "{m}");
        }
        for day in [-3, 0, 7_000, 7_001, 20_446] {
            assert_eq!(keys().iter().filter(|k| up(day, **k)).count(), A_DAY);
            for &k in keys() {
                let c = day.div_euclid(2) * 2;
                assert!(up(c, k) != up(c + 1, k));
                assert!((1..=3).contains(&days_until(day, k)) && up(day + days_until(day, k), k));
            }
        }
        assert!(!is_lot(spec_item_of("sultan").unwrap()));
        assert_eq!(rows().iter().map(|r| buy_now(r.key)).collect::<Vec<_>>(), keys().map(Some));
        assert!(rows().iter().all(|r| !is_lot(r.key)) && buy_now(keys()[0]).is_none() && buy_now(NOW | 10).is_none());
    }

    #[test]
    fn bidding_goes_up_ends_and_never_pays_to_sell_again() {
        assert_eq!([round(4_000_000.), round(17_500.), round(245_000.)], [4_000_000, 18_000, 250_000]);
        for day in 0..200 {
            for &key in keys() {
                let w = worth(key);
                let (open, step, _) = terms(day, key, w);
                let (mut phase, mut now, mut bids) = (Phase::Yours(open, 0), 0, 1);
                loop {
                    now += 250;
                    phase = later(phase, day, key, w, now);
                    match phase {
                        Phase::Theirs(..) => {
                            phase = Phase::Yours(next_bid(Some(phase), open, step).unwrap(), now);
                            bids += 1;
                        }
                        Phase::Won(p) => {
                            // (The market gives half its price for it.)
                            assert!(p > w / 2 && f64::from(p) < f64::from(w) * 1.25, "{key:08x} {p} of {w}");
                            break;
                        }
                        Phase::Yours(..) => {}
                        Phase::Gone(..) => panic!(),
                    }
                    assert!(now < 400_000 && bids < 20);
                }
                assert_eq!(later(Phase::Theirs(open, 0), day, key, w, YOU_ANSWER), Phase::Gone(false, open));
            }
        }
    }

    #[test]
    fn the_page_says_what_can_be_done() {
        let key = keys()[2];
        let day = (0..4).find(|d| up(*d, key)).unwrap();
        let show = |lot, now| { let mut l = menu::Live { lines: vec!["You own one of these.".into()], ..Default::default() }; page(&mut l, key, day, lot, 10_000_000, now); l };
        let l = show(None, 0);
        assert_eq!((l.button.as_deref(), l.price.as_deref(), l.disabled), (Some("Bid"), Some("$4,000,000"), false));
        assert_eq!(l.lines.last().unwrap(), "You own one of these.");
        let l = show(Some((day, Phase::Theirs(4_500_000, 0))), 5_000);
        assert_eq!((l.price.as_deref(), l.disabled), (Some("$5,000,000"), false));
        assert!(l.lines.contains(&"Time left: 40 seconds.".to_owned()));
        assert!(show(Some((day, Phase::Yours(5_000_000, 0))), 12_000).lines.contains(&"Status: Going twice.".to_owned()));
        let l = show(Some((day, Phase::Won(5_000_000))), 0);
        assert_eq!((l.button.as_deref(), l.disabled), (Some("Pay"), false));
    }
}
