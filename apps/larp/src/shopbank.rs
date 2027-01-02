//! The bank inside VC Network: what its apps earn him (rent, takings, sales)
//! comes in here at once, in the mod's own state, and he moves it to BuckMe
//! when he likes. So a payment never waits for the title, nor meets a limit
//! of its. What he buys in the mod is paid from here (`shopmoney::start`);
//! only the casino's chips and the stashes use his cash.
//!
//! The parts that wait for a payment of the title's (a ticket, then its
//! [`Outcome`]) do the same here: [`start`] and [`take`].

use crate::modaddr::Addr;
use crate::shopmoney::{self, Ask, Outcome, money};
use larp_hle::settings::shop::{self as menu, bank::{self, Line, View}};
use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{Duration, Instant};

const INVENTORY_ID_FROM_PED: Addr = Addr(0x3e8_a2d0);
const DAY: i64 = 86_400;
const KEPT: usize = 12;
const PATIENCE: Duration = Duration::from_secs(20);
const MOST: i64 = 1_000_000_000_000;
/// Marks a ticket of ours.
const OURS: u64 = 1 << 63;

#[derive(Clone, Debug, PartialEq)]
struct Entry {
    day: i64,
    amount: i64,
    what: String,
}

struct State {
    balance: i64,
    log: VecDeque<Entry>,
    /// What was earned on each of the last days there was something: day, sum.
    made: VecDeque<(i64, i64)>,
    /// Payments in that are not fetched yet.
    waiting: Vec<(u64, u32, &'static str)>,
    tickets: u64,
    asked: Option<(i64, Instant)>,
    job: Option<u64>,
    look: Option<Instant>,
    /// Money for testing this save has had (`test_money`).
    given: i64,
}

const NONE: State = State { balance: 0, log: VecDeque::new(), made: VecDeque::new(), waiting: Vec::new(), tickets: 0, asked: None, job: None, look: None, given: 0 };
static STATE: Mutex<State> = Mutex::new(NONE);
/// The title's day at the last tick.
static TODAY: AtomicI64 = AtomicI64::new(0);

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

impl State {
    /// The save has had `want` for testing after this, no more and no less.
    fn give(&mut self, want: i64) -> bool {
        let more = want - std::mem::replace(&mut self.given, want);
        self.book(more, "Test money");
        more != 0
    }

    /// Counts it for its day, for the Master Terminal's graph.
    fn earn(&mut self, amount: i64, what: &str) {
        if !earned(what) {
            return;
        }
        let day = TODAY.load(Ordering::Relaxed);
        match self.made.iter_mut().find(|m| m.0 == day) {
            Some(m) => m.1 += amount,
            None => {
                self.made.push_back((day, amount));
                if self.made.len() > 7 {
                    self.made.pop_front();
                }
            }
        }
    }

    fn book(&mut self, amount: i64, what: &str) {
        if amount == 0 {
            return;
        }
        self.balance = (self.balance + amount).clamp(0, MOST);
        let day = TODAY.load(Ordering::Relaxed);
        // Several small ones of a kind on a day are one line.
        if let Some(e) = self.log.front_mut().filter(|e| e.day == day && e.what == what && (e.amount < 0) == (amount < 0)) {
            e.amount += amount;
        } else {
            self.log.push_front(Entry { day, amount, what: what.into() });
            self.log.truncate(KEPT);
        }
        self.look = None;
        tracing::info!("bank: {what} {}{}, balance {}", if amount < 0 { "-" } else { "+" }, money(amount.abs()), money(self.balance));
    }
}

/// Whether money in under this name is earned: not his own coming back.
fn earned(what: &str) -> bool {
    !(what.ends_with("refund") || matches!(what, "Deposit back" | "Cash stash" | "Test money"))
}

/// The seven days up to `today`, the oldest first.
fn week(made: &VecDeque<(i64, i64)>, today: i64) -> [i64; 7] {
    std::array::from_fn(|i| made.iter().filter(|m| m.0 == today - 6 + i as i64).map(|m| m.1).sum())
}

/// Money in, at once.
pub(crate) fn put(amount: i64, what: &str) {
    if amount > 0 {
        {
            let mut s = state();
            s.book(amount, what);
            s.earn(amount, what);
        }
        crate::shoprooms::respect::earned(what, amount);
    }
}

/// The balance, and the worth of a job's bag on him (shopcargo.rs), for the
/// lines under the game's own money (drawn by the DLL's own window,
/// phonemod-hle overlay/bankline.rs).
pub(crate) fn on_screen(now: u64) {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    if now < NEXT.load(Ordering::Relaxed) || !crate::modsave::ready() {
        return;
    }
    let bank = (crate::shopconfig::int(crate::shopconfig::K::BANK_ON_SCREEN) != 0).then(balance);
    // (The IAA Agent's bonus and time go first; its icon is the cash alone.)
    let bag = crate::shoprooms::stranger::on_screen().map(|(bonus, left)| (bonus, left | larp_gpu::phonescreen::CASH_ALONE, true)).or_else(|| crate::shopcargo::on_screen(now));
    // (Often while the sum goes up.)
    NEXT.store(now + if bag.is_some_and(|b| b.2) { 100 } else { 250 }, Ordering::Relaxed);
    if bank.is_some() || bag.is_some() {
        larp_hle::overlay::bankline::set(bank, bag.map(|b| (b.0, b.1)), bag.is_some_and(|b| b.2));
    }
}

pub(crate) fn balance() -> i64 {
    state().balance
}

/// Money out, at once; whether there was enough.
pub(crate) fn charge(amount: i64, what: &str) -> bool {
    let mut s = state();
    if amount <= 0 || s.balance < amount {
        return false;
    }
    s.book(-amount, what);
    true
}

/// As `shopmoney::start` for an income: in the balance when it is taken.
pub(crate) fn start(amount: u32, what: &'static str) -> u64 {
    let mut s = state();
    s.tickets += 1;
    let ticket = OURS | s.tickets;
    s.waiting.push((ticket, amount, what));
    ticket
}

/// As `shopmoney::take`, for tickets of either.
pub(crate) fn take(ticket: u64) -> Option<Outcome> {
    if ticket & OURS == 0 {
        return shopmoney::take(ticket);
    }
    let mut s = state();
    let i = s.waiting.iter().position(|w| w.0 == ticket)?;
    let (_, amount, what) = s.waiting.remove(i);
    let before = s.balance;
    s.book(amount.into(), what);
    s.earn(amount.into(), what);
    drop(s);
    crate::shoprooms::respect::earned(what, amount.into());
    Some(Outcome { ask: Ask::Income(amount), state: Some(5), code: 0, before, after: before + i64::from(amount) })
}

pub(crate) fn save_lines() -> Vec<String> {
    let s = state();
    let mut lines = Vec::new();
    if s.given > 0 {
        lines.push(format!("bank given {}", s.given));
    }
    if s.balance > 0 || !s.log.is_empty() {
        lines.push(format!("bank has {}", s.balance));
        // (The oldest first; the name last, its spaces kept by a mark.)
        lines.extend(s.log.iter().rev().map(|e| format!("bank log {} {} {}", e.day, e.amount, e.what.replace(' ', "_"))));
        lines.extend(s.made.iter().map(|m| format!("bank made {} {}", m.0, m.1)));
    }
    lines
}

pub(crate) fn restore(lines: &[String]) {
    let mut s = NONE;
    for w in crate::modsave::tagged(lines, "bank") {
        match w[..] {
            ["has", n] => s.balance = n.parse::<i64>().unwrap_or(0).clamp(0, MOST),
            ["given", n] => s.given = n.parse::<i64>().unwrap_or(0).clamp(0, MOST),
            ["made", day, sum] => if let (Ok(day), Ok(sum)) = (day.parse(), sum.parse()) {
                s.made.push_back((day, sum));
                if s.made.len() > 7 {
                    s.made.pop_front();
                }
            },
            ["log", day, amount, what] => if let (Ok(day), Ok(amount)) = (day.parse(), amount.parse()) {
                s.log.push_front(Entry { day, amount, what: what.replace('_', " ") });
                s.log.truncate(KEPT);
            },
            _ => {}
        }
    }
    s.tickets = state().tickets;
    // Nothing asked for in the game before goes on in this one.
    bank::take_ask();
    bank::publish(View { balance: s.balance, ..View::default() });
    bank::set_balance(s.balance);
    *state() = s;
}

/// # Safety
/// On the script thread, `original` the handler that gives the player's ped.
pub(crate) unsafe fn tick(image: usize, original: usize) {
    if !crate::modsave::ready() {
        return;
    }
    // SAFETY: by contract.
    let clock = unsafe { crate::shopclock::epoch(image) };
    if clock > 0 {
        TODAY.store(clock.div_euclid(DAY), Ordering::Relaxed);
    }
    let mut s = state();
    if s.give(crate::shopconfig::int(crate::shopconfig::K::TEST_MONEY).into()) {
        tracing::info!("bank: test money is {} now, balance {}", s.given, s.balance);
    }
    bank::set_balance(s.balance);
    if let Some(ticket) = s.job {
        let Some(o) = shopmoney::take(ticket) else { return };
        s.job = None;
        // SAFETY: by contract. (What the game's own phone shows, for the log.)
        let shows = unsafe { shopmoney::shown_bank(image) }.map(|[a, b]| a + b);
        tracing::info!("bank: the game's own BuckMe amount after it: {}", shows.map_or("not known".into(), money));
        if matches!(o.ask, Ask::Charge(_)) {
            // What was taken is his, even if it is not all he asked for.
            let taken = (-o.delta()).max(0);
            s.book(taken, "Deposit");
            s.look = None;
            menu::status(if taken > 0 { format!("{} deposited in the Bank of Hialeah.", money(taken)) } else { format!("Not deposited. {}.", o.why()) });
            return;
        }
        let got = o.paid_in();
        s.book(-got, "Moved to BuckMe");
        s.look = None;
        let asked = if let Ask::Income(n) = o.ask { i64::from(n) } else { got };
        menu::status(match got {
            0 => format!("Not moved. BuckMe did not take it: {}.", o.why()),
            _ if got < asked => format!("{} moved to BuckMe. It has no room for the other {}.", money(got), money(asked - got)),
            _ => format!("{} moved to BuckMe.", money(got)),
        });
    }
    if let Some(n) = bank::take_ask() {
        s.asked = Some((n, Instant::now()));
    }
    if let Some((n, since)) = s.asked {
        // (Under 0: from BuckMe into the bank.)
        let n = if n < 0 { n.max(-bank::can_deposit(menu::money_now().unwrap_or(0))) } else { n.min(s.balance) };
        if n == 0 {
            s.asked = None;
            s.look = None;
            menu::status("Not moved. There is nothing to move.");
        } else if shopmoney::idle() {
            s.asked = None;
            // SAFETY: by contract; a native with no argument, then one with the ped.
            let started = unsafe {
                let me = crate::shop::call(original, &[]);
                let inventory = crate::shop::call(image + INVENTORY_ID_FROM_PED, &[me[0], me[1]])[0] as u32;
                let most = n.unsigned_abs().min(u64::from(u32::MAX)) as u32;
                shopmoney::start(image, inventory, if n < 0 { Ask::Charge(most) } else { Ask::Income(most) }, "the bank")
            };
            match started {
                Ok(ticket) => s.job = Some(ticket),
                Err(why) => {
                    tracing::info!("bank: {n} not moved: {why}");
                    menu::status(format!("Not moved. {why}"));
                }
            }
            s.look = None;
        } else if since.elapsed() > PATIENCE {
            s.asked = None;
            menu::status("Not moved. Another payment is not done yet.");
        }
    }
    if bank::watched() && s.look.is_none_or(|t| t.elapsed() > Duration::from_secs(1)) {
        s.look = Some(Instant::now());
        let today = TODAY.load(Ordering::Relaxed);
        bank::publish(View {
            balance: s.balance,
            busy: s.job.is_some() || s.asked.is_some(),
            week: week(&s.made, today),
            log: s.log.iter().map(|e| Line { what: e.what.clone(), ago: today - e.day, amount: e.amount }).collect(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    static ONE: Mutex<()> = Mutex::new(());

    #[test]
    fn a_week_of_earnings_is_kept_with_the_save() {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        restore(&[]);
        for (day, sum, what) in [(100, 5, "Rent"), (101, 7, "Drug sale"), (101, 3, "Rent"), (101, 900, "Cash stash"), (104, 20, "Drug sale"), (104, 50, "House refund")] {
            TODAY.store(day, Ordering::Relaxed);
            put(sum, what);
        }
        restore(&save_lines());
        assert_eq!(week(&state().made, 104), [0, 0, 5, 10, 0, 0, 20]);
        assert_eq!(week(&state().made, 107), [10, 0, 0, 20, 0, 0, 0]);
        restore(&[]);
    }

    #[test]
    fn each_save_has_its_own_money() {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        restore(&["bank has 900000".into(), "bank log 18143 900000 Drug_sale".into()]);
        let ticket = start(5_000, "Drug sale");
        bank::ask(900_000);
        // Another slot, with less; then one that never had a bank.
        restore(&["bank has 40".into()]);
        let now = { let s = state(); (s.balance, s.log.len()) };
        assert_eq!((now, bank::take_ask()), ((40, 0), None));
        assert!(take(ticket).is_none());
        assert_eq!((state().balance, bank::view().balance), (40, 40));
        restore(&[]);
        assert_eq!((state().balance, bank::view().balance), (0, 0));
    }

    #[test]
    fn test_money_comes_once_and_goes_again() {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        restore(&["bank has 4900".into()]);
        assert!(state().give(80_000_000) && !state().give(80_000_000));
        assert_eq!(balance(), 80_004_900);
        // Saved with it: not given again. Left at 0: what is left goes.
        restore(&save_lines());
        assert!(!state().give(80_000_000) && balance() == 80_004_900);
        assert!(charge(5_000, "Rent") && state().give(0));
        assert_eq!((balance(), save_lines()[0].as_str()), (0, "bank has 0"));
        restore(&[]);
    }

    #[test]
    fn a_bill_is_paid_whole_or_not_at_all() {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        restore(&["bank has 1000".into()]);
        assert!(!charge(1_001, "Bayside rent") && !charge(0, "Bayside rent") && balance() == 1_000);
        assert!(charge(90, "Bayside rent") && balance() == 910);
        assert_eq!(state().log[0].amount, -90);
        restore(&[]);
    }

    #[test]
    fn what_comes_in_is_kept_once_and_with_the_save() {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        restore(&[]);
        assert!(save_lines().is_empty());
        TODAY.store(18_143, Ordering::Relaxed);
        put(800, "Rent");
        put(200, "Rent");
        put(0, "Rent");
        let ticket = start(5_000, "Drug sale");
        // Not in the balance before the one who asked has heard of it.
        assert_eq!(state().balance, 1_000);
        let o = take(ticket).unwrap();
        assert_eq!((o.paid_in(), o.state, state().balance), (5_000, Some(5), 6_000));
        assert!(take(ticket).is_none());
        state().book(-1_500, "Moved to BuckMe");
        let lines = save_lines();
        assert_eq!(lines, ["bank has 4500", "bank log 18143 1000 Rent", "bank log 18143 5000 Drug_sale", "bank log 18143 -1500 Moved_to_BuckMe", "bank made 18143 6000"]);
        restore(&lines);
        assert_eq!(save_lines(), lines);
        assert_eq!(state().log[1].what, "Drug sale");
        restore(&["bank has -5".into(), "bank log x 1 a".into(), "bank".into()]);
        assert!(save_lines().is_empty());
        restore(&[]);
    }
}
