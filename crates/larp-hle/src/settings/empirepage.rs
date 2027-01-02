//! The drug operations among the shop's pages: bought, bettered and run in
//! Silk Alley (alleypage.rs). They had an app of their own, "Empire", until
//! the owner's word of 2027-01-01.

use super::{Action, Target, money, shop};
use shop::empire;

/// The group's name among the shop's: no list shows it.
pub(super) const GROUP: &str = "Empire";

pub(super) fn is_op(key: u32) -> bool {
    empire::view().ops.iter().any(|o| o.key == key)
}

/// What is owed to him is paid in from a place's page too.
pub(super) fn owed() -> Option<Action> {
    empire::view().owed.map(|(key, amount)| Action { key, label: format!("Collect {}", money(amount.unsigned_abs())), value: None, enabled: true, target: Target::Item, detail: None })
}
