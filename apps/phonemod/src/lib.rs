//! The phone mod as a DLL for a loader's mods folder. Stock LARP loads every
//! `.asi` and `.dll` in its `mods` folders with `LoadLibraryW` before it maps
//! the title, and gives a mod nothing else (phone-mod\PATCH.md 1.3). This DLL
//! starts a thread, waits for the title, finds every address the mod uses in
//! whatever exe the user has (crates\modsig), and runs the mod's own files,
//! the same files larp compiles in (apps\larp\src), with `larp_hle`,
//! `larp_loader` and `larp_gpu` given by the DLL's stand-ins.
//!
//! On Linux the same crate is a native mod of PengVIn (pengvin.rs).

// The mod's files carry test switches and probes a player build never uses.
#![allow(dead_code, unused_imports, clippy::all)]

#[path = "../../larp/src/business.rs"]
mod business;
#[path = "../../larp/src/modaddr.rs"]
mod modaddr;
#[path = "../../larp/src/modsave.rs"]
mod modsave;
#[path = "../../larp/src/shop.rs"]
mod shop;
#[path = "../../larp/src/shopbag.rs"]
mod shopbag;
#[path = "../../larp/src/shopfence.rs"]
mod shopfence;
#[path = "../../larp/src/shopcargo.rs"]
mod shopcargo;
#[path = "../../larp/src/shopclock.rs"]
mod shopclock;
#[path = "../../larp/src/shopbrian.rs"]
mod shopbrian;
#[path = "../../larp/src/shopcontacts.rs"]
mod shopcontacts;
#[path = "../../larp/src/shopconfig.rs"]
mod shopconfig;
#[path = "../../larp/src/shopsettings.rs"]
mod shopsettings;
#[path = "../../larp/src/shopempire.rs"]
mod shopempire;
#[path = "../../larp/src/shopentry.rs"]
mod shopentry;
#[path = "../../larp/src/shopgoto.rs"]
mod shopgoto;
#[path = "../../larp/src/shoppopup.rs"]
mod shoppopup;
#[path = "../../larp/src/shopsound.rs"]
mod shopsound;
#[path = "../../larp/src/shopmap.rs"]
mod shopmap;
#[path = "../../larp/src/shopmoney.rs"]
mod shopmoney;
#[path = "../../larp/src/shopnames.rs"]
mod shopnames;
#[path = "../../larp/src/shopprobe.rs"]
mod shopprobe;
#[path = "../../larp/src/shopprompt.rs"]
mod shopprompt;
#[path = "../../larp/src/shophud.rs"]
mod shophud;
#[path = "../../larp/src/shophudprobe.rs"]
mod shophudprobe;
#[path = "../../larp/src/shopphone.rs"]
mod shopphone;
#[path = "../../larp/src/shopphonepage.rs"]
mod shopphonepage;
#[path = "../../larp/src/shopphotos.rs"]
mod shopphotos;
#[path = "../../larp/src/phonegrid.rs"]
mod phonegrid;
#[path = "../../larp/src/memscan.rs"]
mod memscan;
#[path = "../../larp/src/shoprooms.rs"]
mod shoprooms;
#[cfg(test)]
#[path = "../../larp/src/shopspacing.rs"]
mod shopspacing;
#[path = "../../larp/src/shophome.rs"]
mod shophome;
#[path = "../../larp/src/shopchips.rs"]
mod shopchips;
#[path = "../../larp/src/shopcost.rs"]
mod shopcost;
#[path = "../../larp/src/shopsale.rs"]
mod shopsale;
#[path = "../../larp/src/shopshillow.rs"]
mod shopshillow;
#[path = "../../larp/src/shopbank.rs"]
mod shopbank;
#[path = "../../larp/src/shoppad.rs"]
mod shoppad;
#[path = "../../larp/src/shoplease.rs"]
mod shoplease;
#[path = "../../larp/src/shopestate.rs"]
mod shopestate;
#[path = "../../larp/src/shopflood.rs"]
mod shopflood;
#[path = "../../larp/src/shoppower.rs"]
mod shoppower;
#[path = "../../larp/src/shopdrunk.rs"]
mod shopdrunk;
#[path = "../../larp/src/shopurge.rs"]
mod shopurge;
#[path = "../../larp/src/shopweather.rs"]
mod shopweather;
#[path = "../../larp/src/shoprested.rs"]
mod shoprested;
#[path = "../../larp/src/shoppacks.rs"]
mod shoppacks;
#[path = "../../larp/src/shopisland.rs"]
mod shopisland;
#[path = "../../larp/src/shopstash.rs"]
mod shopstash;
#[path = "../../larp/src/shopvoice.rs"]
mod shopvoice;
#[path = "../../larp/src/shopvalet.rs"]
mod shopvalet;

mod casinohost;
mod front;
mod guesthost;
#[cfg(target_os = "linux")]
mod pengvin;
#[cfg(windows)]
mod vicehook;
mod world;
#[cfg(windows)]
mod xinput;

#[cfg(windows)]
use std::ffi::c_void;

#[cfg(windows)]
use windows_sys::Win32::Foundation::HINSTANCE;
#[cfg(windows)]
use windows_sys::Win32::System::LibraryLoader::DisableThreadLibraryCalls;
#[cfg(windows)]
use windows_sys::Win32::System::SystemServices::DLL_PROCESS_ATTACH;

/// For other mods (GetProcAddress): whether he lives in the home `key` by the
/// mod's own lease: 1 if so, 0 if not, -1 while the state of the save in play
/// is not read yet. The penthouse's lease is a rent only; bought, it is the
/// title's deed. Any thread; it changes nothing.
#[unsafe(no_mangle)]
pub extern "C" fn vcn_lives_in(key: u32) -> i32 {
    lives_in(modsave::ready(), shoplease::lives(key))
}

/// For Leonida Law, the police mod: what it asks of this one (shoplawlink.rs), or
/// null for a version of it this build doesn't know.
#[unsafe(no_mangle)]
pub extern "C" fn vcn_law_host(version: u32) -> *const std::ffi::c_void {
    if version == shoprooms::law::VERSION { shoprooms::law::host().cast() } else { std::ptr::null() }
}

#[test]
fn leonida_law_of_the_same_version_gets_its_table() {
    // (dev416 still asked for 1 here with a table of version 2: Leonida Law was off.)
    let v = shoprooms::law::VERSION;
    assert!(!vcn_law_host(v).is_null() && vcn_law_host(v + 1).is_null());
    // SAFETY: the table's first word is its version.
    assert_eq!(unsafe { *vcn_law_host(v).cast::<u32>() }, v);
}

/// For The World Is Yours: whether Jason's house in Key Lento is his. -1 while the
/// save isn't read yet, 0 while it is still for sale, 1 if it is his.
#[unsafe(no_mangle)]
pub extern "C" fn vcn_jasons_house() -> i32 {
    shopentry::jasons::state()
}

/// For other mods: this build tells a penthouse deed lent to a renter (the mark
/// TheWorldIsYoursTowerLent, shoplease.rs) from a bought one.
#[unsafe(no_mangle)]
pub extern "C" fn vcn_knows_lent() -> i32 {
    1
}

/// For other mods: asks for the penthouse's deed, to be lent to him while he rents it
/// (the mark TheWorldIsYoursTowerLent must be on). 1 if it will be asked for, 0 if he
/// doesn't rent it. It comes, or not, some seconds later.
#[unsafe(no_mangle)]
pub extern "C" fn vcn_lend_deed() -> i32 {
    i32::from(modsave::ready() && shoplease::lend_deed())
}

fn lives_in(ready: bool, lives: bool) -> i32 {
    if ready { i32::from(lives) } else { -1 }
}

#[test]
fn the_lease_is_told_only_once_the_save_is_read() {
    assert_eq!([lives_in(false, true), lives_in(false, false), lives_in(true, false), lives_in(true, true)], [-1, -1, 0, 1]);
}

#[cfg(windows)]
#[unsafe(no_mangle)]
extern "system" fn DllMain(module: HINSTANCE, reason: u32, _: *mut c_void) -> i32 {
    if reason == DLL_PROCESS_ATTACH {
        // SAFETY: our own module handle.
        unsafe { DisableThreadLibraryCalls(module) };
        front::attach(module as usize);
    }
    1
}
