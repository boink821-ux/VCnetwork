//! The bank's balance and last payments, for its page (bankpage.rs). The
//! script side (shopbank.rs) keeps them and does the transfer.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    pub what: String,
    /// Days ago.
    pub ago: i64,
    /// Under 0: moved to BuckMe.
    pub amount: i64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct View {
    pub balance: i64,
    pub busy: bool,
    /// The newest first.
    pub log: Vec<Line>,
}

static VIEW: Mutex<Option<Arc<View>>> = Mutex::new(None);
static WATCHED: AtomicBool = AtomicBool::new(false);
static ASKED: Mutex<Option<i64>> = Mutex::new(None);

pub fn publish(next: View) {
    {
        let mut view = VIEW.lock().unwrap_or_else(|e| e.into_inner());
        if view.as_deref() == Some(&next) {
            return;
        }
        *view = Some(Arc::new(next));
    }
    // (Never while VIEW is held.)
    super::super::phoneapp::refresh();
}

pub fn view() -> Arc<View> {
    VIEW.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_default()
}

pub fn watch(on: bool) {
    WATCHED.store(on, Ordering::Release);
}

pub fn watched() -> bool {
    WATCHED.load(Ordering::Acquire) && super::phone_page_open()
}

/// Move this much to BuckMe; under 0, from BuckMe into the bank.
pub fn ask(amount: i64) {
    *ASKED.lock().unwrap_or_else(|e| e.into_inner()) = Some(amount);
}

pub fn take_ask() -> Option<i64> {
    ASKED.lock().unwrap_or_else(|e| e.into_inner()).take()
}

/// What is in the bank now, for the pages that sell: their money line, what
/// he can afford and what a purchase leaves.
static BALANCE: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);

pub fn balance() -> i64 {
    BALANCE.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn set_balance(n: i64) {
    if BALANCE.swap(n, std::sync::atomic::Ordering::Relaxed) != n {
        super::super::phoneapp::refresh();
    }
}
