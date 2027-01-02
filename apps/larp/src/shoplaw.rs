//! Leonida Law, the police as a mod of their own (apps/leonidalaw; out of VC
//! Network since dev414: "have all the police mechanics a stand alone mod that
//! plays well with vc network", the owner, 2027-01-02). This gives it what it asks
//! VC Network for (shoplawlink.rs), and tells it one thing back.

#[path = "shoplawlink.rs"]
mod link;

use super::bribes;
use crate::shopbag::{self, PRODUCT_ITEMS, carried};
use crate::shopmoney::{self, Ask};
pub(crate) use link::VERSION;
use link::*;
use std::sync::atomic::{AtomicUsize, Ordering};

static IMAGE: AtomicUsize = AtomicUsize::new(0);

pub(crate) fn install(image: usize) {
    IMAGE.store(image, Ordering::Release);
}

/// What `vcn_law_host` answers.
pub(crate) fn host() -> *const LawHost {
    static HOST: LawHost = LawHost { version: VERSION, size: size_of::<LawHost>() as u32, state, goods, money, charge, charged, seize, seized, clear, told, bank };
    &HOST
}

extern "C" fn state() -> u32 {
    bits(crate::modsave::ready(), bribes::left_alone(), super::police::in_mission(), crate::shopweather::wild())
}

fn bits(ready: bool, alone: bool, mission: bool, wild: bool) -> u32 {
    [(ready, READY), (alone, LEFT_ALONE), (mission, MISSION), (wild, WILD)].iter().filter(|b| b.0).map(|b| b.1).sum()
}

/// The drugs they find: in the backpack or Brian's load, on him or in this car,
/// or the game's own on him.
extern "C" fn goods(car0: u64, car1: u64, inventory: u32) -> u32 {
    let image = IMAGE.load(Ordering::Acquire);
    let bag = crate::shopcargo::has().then(|| (super::worn::in_his_car(), super::worn::lies_in([car0, car1]), crate::shopcargo::away()));
    if image == 0 {
        return 0;
    }
    // SAFETY: on a script thread, as the table says.
    found(bag, || PRODUCT_ITEMS.iter().chain(&crate::shopempire::OTHER_DRUGS).any(|&i| unsafe { carried(image, inventory, i) } > 0))
}

/// `bag`, when there is one: in a car of his, in this one, left somewhere.
fn found(bag: Option<(bool, bool, bool)>, on_him: impl Fn() -> bool) -> u32 {
    match bag {
        Some((true, true, _)) => 1,
        Some((false, _, false)) => 2,
        _ if on_him() => 3,
        _ => 0,
    }
}

extern "C" fn money(inventory: u32) -> i64 {
    // SAFETY: as `goods`.
    let (all, own) = unsafe { shopmoney::phone_money(IMAGE.load(Ordering::Acquire), inventory) };
    all.max(own)
}

extern "C" fn charge(inventory: u32, dollars: u32, kind: u32) -> u64 {
    let who = payer(kind, money(inventory), crate::shopbank::balance(), dollars);
    // SAFETY: as `goods`.
    unsafe { shopmoney::start(IMAGE.load(Ordering::Acquire), inventory, Ask::Charge(dollars), who) }.unwrap_or(0)
}

extern "C" fn bank() -> i64 {
    crate::shopbank::balance()
}

/// Who pays: a bond comes out of the bank when his cash is short.
fn payer(kind: u32, cash: i64, bank: i64, dollars: u32) -> &'static str {
    let dollars = i64::from(dollars);
    match kind {
        TICKET => "a traffic ticket",
        BOND if cash < dollars && bank >= dollars => "a bond",
        _ => "a police fine",
    }
}

/// (`took` is the caller's own word.)
fn answer(took: *mut i64, n: Option<i64>) -> i32 {
    let Some(n) = n else { return 0 };
    if !took.is_null() {
        // SAFETY: as said above.
        unsafe { *took = n };
    }
    1
}

extern "C" fn charged(payment: u64, took: *mut i64) -> i32 {
    answer(took, shopmoney::take(payment).map(|o| -o.delta()))
}

extern "C" fn seize(inventory: u32, item: u32, count: u32) -> u64 {
    // SAFETY: as `goods`.
    unsafe { shopbag::sell(IMAGE.load(Ordering::Acquire), inventory, item, count) }.unwrap_or(0)
}

extern "C" fn seized(payment: u64, took: *mut i64) -> i32 {
    answer(took, shopbag::take(payment).map(|d| i64::from(d.moved)))
}

extern "C" fn clear(me0: u64, me1: u64) {
    // SAFETY: as `goods`.
    unsafe { bribes::clear(IMAGE.load(Ordering::Acquire), [me0, me1]) };
}

extern "C" fn told(text: *const u8, len: usize) -> i32 {
    /// BuckMe's own icon in the game (its scripts give it with `ct_payments`).
    const BUCKME_ICON: u64 = 0x156f_0d13_148b_5b28;
    if text.is_null() || len > 500 {
        return 0;
    }
    // SAFETY: the caller's text, of this length.
    let Ok(text) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(text, len) }) else { return 0 };
    i32::from(crate::shoppopup::text("BuckMe", BUCKME_ICON, text))
}

/// An export of Leonida Law's, if it is there.
#[cfg(windows)]
fn export(name: &std::ffi::CStr) -> Option<unsafe extern "system" fn() -> isize> {
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    // SAFETY: names that end; a mod stays loaded for the whole game.
    unsafe {
        let m = GetModuleHandleW(windows_sys::core::w!("LeonidaLaw.dll"));
        if m.is_null() { None } else { GetProcAddress(m, name.as_ptr().cast()) }
    }
}

/// What he could pay a bond with: one purse or the other, never both (`payer`).
pub(crate) fn could_pay(inventory: u32) -> i64 {
    money(inventory).max(bank())
}

/// The bond he owes in Leonida Law's cell: 0 when he isn't in it, less than 0
/// while it is being paid; None without that mod, or with one too old to say.
pub(crate) fn bond() -> Option<i64> {
    #[cfg(windows)]
    if let Some(f) = export(c"law_bond") {
        // SAFETY: its own export, of this shape.
        let f: extern "C" fn() -> i64 = unsafe { std::mem::transmute(f) };
        return Some(f());
    }
    None
}

/// Leonida Law takes it at its next look (through `charge`).
pub(crate) fn pay_bond() {
    #[cfg(windows)]
    if let Some(f) = export(c"law_pay_bond") {
        // SAFETY: as above.
        let f: extern "C" fn() = unsafe { std::mem::transmute(f) };
        f();
    }
}

/// He paid: what they had on him is gone.
pub(crate) fn forget() {
    #[cfg(windows)]
    if let Some(f) = export(c"law_forget") {
        // SAFETY: its own export, of this shape.
        let f: extern "C" fn() = unsafe { std::mem::transmute(f) };
        f();
    }
}

#[test]
fn a_bond_is_paid_from_what_he_has() {
    assert_eq!((payer(BOND, 9_000, 50_000, 5_000), payer(BOND, 100, 50_000, 5_000), payer(BOND, 100, 200, 5_000)), ("a police fine", "a bond", "a police fine"));
    assert_eq!((payer(FINE, 0, 50_000, 5), payer(TICKET, 0, 50_000, 5)), ("a police fine", "a traffic ticket"));
}

#[test]
fn what_a_cop_finds() {
    let no = || false;
    assert_eq!([found(Some((true, true, false)), no), found(Some((true, false, false)), no), found(Some((false, false, false)), no), found(Some((false, false, true)), no)], [1, 0, 2, 0]);
    assert_eq!((found(Some((true, false, false)), || true), found(None, || true), found(None, no)), (3, 3, 0));
    assert_eq!((bits(true, false, true, false), bits(false, true, false, true)), (READY | MISSION, LEFT_ALONE | WILD));
}
