//! The bank: all of the balance to BuckMe, or an amount chosen with left
//! and right, there or from BuckMe into the bank.

use super::{App, BACK, CONFIRM, DOWN, LEFT, NEXT_PAGE, PREV_PAGE, Page, RIGHT, UP, money, moved, shop, tr, tr_args};
use larp_gpu::phonescreen::Bank;
use shop::bank::{self, View};

const AMOUNTS: [i64; 9] = [500, 1_000, 5_000, 10_000, 25_000, 50_000, 100_000, 500_000, 1_000_000];

pub(super) struct Browser {
    pub(super) open: bool,
    at: usize,
    amount: usize,
}

impl Default for Browser {
    fn default() -> Browser {
        Browser { open: false, at: 0, amount: 3 }
    }
}

pub(super) fn open(a: &mut App) {
    a.bank = Browser { open: true, ..Browser::default() };
}

impl Browser {
    /// What the press does: how much to move (under 0, into the bank).
    fn input(&mut self, v: &View, cash: i64, act: u32) -> Option<i64> {
        if act & BACK != 0 {
            self.open = false;
        } else if act & (UP | DOWN) != 0 {
            self.at = moved(self.at, 3, act & (UP | DOWN));
        } else if act & (LEFT | PREV_PAGE) != 0 {
            (self.at, self.amount) = (self.at.max(1), self.amount.saturating_sub(usize::from(self.at > 0)));
        } else if act & (RIGHT | NEXT_PAGE) != 0 {
            (self.at, self.amount) = (self.at.max(1), (self.amount + usize::from(self.at > 0)).min(AMOUNTS.len() - 1));
        } else if act & CONFIRM != 0 && self.at == 2 {
            return (!v.busy && cash > 0).then(|| -AMOUNTS[self.amount].min(cash));
        } else if act & CONFIRM != 0 && !v.busy && v.balance > 0 {
            return Some(if self.at == 0 { v.balance } else { AMOUNTS[self.amount].min(v.balance) });
        }
        None
    }
}

pub(super) fn act(a: &mut App, act: u32) -> bool {
    if !a.bank.open {
        return false;
    }
    let view = bank::view();
    let line = match a.bank.input(&view, shop::money_now().unwrap_or(0), act) {
        Some(n) => {
            bank::ask(n);
            tracing::info!("phone shop: asked to move {n} from the bank");
            tr_args(if n < 0 { "Depositing {0}..." } else { "Moving {0} to BuckMe..." }, &[&dollars(n)])
        }
        None if act & CONFIRM != 0 && a.bank.open => tr(if view.busy { "One transfer at a time." } else if a.bank.at == 2 { "There is nothing in BuckMe to deposit." } else { "There is nothing to move yet." }),
        None => return true,
    };
    a.notice_refused = false;
    a.notice = Some((line, std::time::Instant::now()));
    true
}

fn dollars(n: i64) -> String {
    money(n.unsigned_abs())
}

pub(super) fn balance() -> String {
    dollars(bank::view().balance)
}

pub(super) fn page(a: &mut App, cash: Option<String>, notice: Option<String>) -> Page {
    let v = bank::view();
    let b = &a.bank;
    let turn = format!("\u{25c4}  {}  \u{25ba}", dollars(AMOUNTS[b.amount]));
    let none = v.busy || v.balance <= 0;
    Page {
        bank: Some(Bank {
            balance: dollars(v.balance),
            cash: cash.unwrap_or_default(),
            acts: [(tr("Move all to BuckMe"), dollars(v.balance)), (tr("Move some"), turn.clone()), (tr("Deposit"), turn)],
            chosen: b.at,
            off: [none, none, v.busy || shop::money_now().unwrap_or(0) <= 0],
            log: v.log.iter().map(|l| (tr(&l.what), match l.ago { ..=0 => tr("Today"), 1 => tr("Yesterday"), n => tr_args("{0} days ago", &[&n.to_string()]) }, format!("{}{}", if l.amount < 0 { "-" } else { "+" }, dollars(l.amount)), l.amount >= 0)).collect(),
            hints: [tr("A  Move the money"), tr("B  Back")],
            notice,
        }),
        ..Page::default()
    }
}

#[test]
fn all_or_some_is_moved_and_never_more_than_there_is() {
    let v = View { balance: 7_200, ..View::default() };
    let mut b = Browser { open: true, ..Browser::default() };
    assert_eq!(b.input(&v, 900, CONFIRM), Some(7_200));
    // The first press goes to the amount, the next ones change it.
    assert_eq!((b.input(&v, 900, LEFT), b.at, b.amount), (None, 1, 3));
    assert_eq!(b.input(&v, 900, CONFIRM), Some(7_200));
    b.input(&v, 900, LEFT);
    assert_eq!(b.input(&v, 900, CONFIRM), Some(5_000));
    assert_eq!(b.input(&View { busy: true, ..v.clone() }, 900, CONFIRM), None);
    assert_eq!(b.input(&View::default(), 900, CONFIRM), None);
    // Into the bank: never more than BuckMe has.
    b.input(&v, 900, DOWN);
    assert_eq!((b.at, b.input(&v, 900, CONFIRM), b.input(&v, 9_000, CONFIRM)), (2, Some(-900), Some(-5_000)));
    assert_eq!((b.input(&v, 0, CONFIRM), b.input(&View::default(), 9_000, CONFIRM)), (None, Some(-5_000)));
    b.input(&v, 900, BACK);
    assert!(!b.open);
}
