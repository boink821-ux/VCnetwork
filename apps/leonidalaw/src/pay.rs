//! His money: through VC Network when it is there, else as the game itself takes it.

use crate::link;
use crate::shopmoney::{self, Ask};

pub(crate) use crate::shopmoney::money as shown;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum What {
    Fine,
    Ticket,
    Bond,
}

/// What he can pay with, BuckMe with it. (The save's own stacks alone are 0 on a
/// start of The World Is Yours with $25,000 on him: the ticket was $0, "heat
/// cleared no fine or nothing", the owner, 2027-01-02.)
///
/// # Safety
/// On a script thread, inside a native call; the inventory is his.
pub(crate) unsafe fn has(image: usize, inventory: u32) -> i64 {
    if let Some(h) = link::host() {
        return (h.money)(inventory);
    }
    // SAFETY: by contract.
    let (all, own) = unsafe { shopmoney::phone_money(image, inventory) };
    all.max(own)
}

/// What VC Network's own bank has of his (a bond can come from there).
pub(crate) fn bank() -> i64 {
    link::host().map_or(0, |h| (h.bank)())
}

/// Asks for `price`; the payment for [`taken`].
///
/// # Safety
/// As [`has`].
pub(crate) unsafe fn ask(image: usize, inventory: u32, price: u32, what: What) -> Result<u64, String> {
    if let Some(h) = link::host() {
        let kind = match what {
            What::Fine => crate::link::abi::FINE,
            What::Ticket => crate::link::abi::TICKET,
            What::Bond => crate::link::abi::BOND,
        };
        return match (h.charge)(inventory, price, kind) {
            0 => Err("VC Network takes no payment now".into()),
            n => Ok(n),
        };
    }
    let who = if what == What::Ticket { "a traffic ticket" } else { "a police fine" };
    // SAFETY: by contract.
    unsafe { shopmoney::start(image, inventory, Ask::Charge(price), who) }
}

/// What a payment took, once it is over.
pub(crate) fn taken(payment: u64) -> Option<i64> {
    if let Some(h) = link::host() {
        let mut took = 0;
        return ((h.charged)(payment, &mut took) != 0).then_some(took);
    }
    shopmoney::take(payment).map(|o| -o.delta())
}
