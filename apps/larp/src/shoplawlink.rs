//! What VC Network gives Leonida Law (apps/leonidalaw), its police, when both are
//! there: one table of functions, from VC Network's export `vcn_law_host`. Both
//! mods have this file; a change to it is a new [`VERSION`].
//!
//! All but `state` are called on a script thread, inside a native call.

pub(crate) const VERSION: u32 = 2;

/// The save in play is read: the rest may be asked.
pub(crate) const READY: u32 = 1;
/// A bribe, a paid clear or the hurricane keeps the police off him.
pub(crate) const LEFT_ALONE: u32 = 2;
/// A mission or an objective of the title's own.
pub(crate) const MISSION: u32 = 4;
/// The hurricane's hours in which people go wild.
pub(crate) const WILD: u32 = 8;

/// What `goods` answers, as index: what they find on him.
pub(crate) const FOUND: [Option<&str>; 4] = [None, Some("a bag in the car"), Some("his bag"), Some("on him")];

/// The kinds of `charge`.
pub(crate) const FINE: u32 = 0;
pub(crate) const TICKET: u32 = 1;
/// His bond: from his cash, or the bank when that is short (since 2).
pub(crate) const BOND: u32 = 2;

#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct LawHost {
    pub(crate) version: u32,
    pub(crate) size: u32,
    pub(crate) state: extern "C" fn() -> u32,
    /// Drugs in the car he sits in (or none), his bag or on him: one of [`FOUND`].
    pub(crate) goods: extern "C" fn(car0: u64, car1: u64, inventory: u32) -> u32,
    /// What he can pay with.
    pub(crate) money: extern "C" fn(inventory: u32) -> i64,
    /// Takes dollars: a payment to ask `charged` about, 0 for not now.
    pub(crate) charge: extern "C" fn(inventory: u32, dollars: u32, kind: u32) -> u64,
    /// 1 once it is over, with what was taken.
    pub(crate) charged: extern "C" fn(payment: u64, took: *mut i64) -> i32,
    /// Takes so many of an item he carries: as `charge`.
    pub(crate) seize: extern "C" fn(inventory: u32, item: u32, count: u32) -> u64,
    pub(crate) seized: extern "C" fn(payment: u64, took: *mut i64) -> i32,
    /// His stars and his record go.
    pub(crate) clear: extern "C" fn(me0: u64, me1: u64),
    /// BuckMe tells him (UTF-8): 1 if it shows.
    pub(crate) told: extern "C" fn(text: *const u8, len: usize) -> i32,
    /// What is in VC Network's own bank (since 2).
    pub(crate) bank: extern "C" fn() -> i64,
}
