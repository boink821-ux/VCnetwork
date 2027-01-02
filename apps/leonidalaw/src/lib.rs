//! Leonida Law: cops pull him over for bad driving and write a ticket, the
//! Leonida Highway Patrol, longer chases, fines. It came out of VC Network
//! (dev413; the owner, 2027-01-02: "have all the police mechanics a stand alone
//! mod that plays well with vc network taking it out from the settings").
//!
//! By itself it takes money and drugs the game's own way; beside VC Network
//! that does both, as it has its own payments, bags and bribes (link.rs).

#![allow(dead_code, unused_imports, clippy::all)]

#[path = "../../larp/src/modaddr.rs"]
mod modaddr;
#[path = "../../larp/src/shopmoney.rs"]
mod shopmoney;

#[path = "bank.rs"]
mod shopbank;
#[path = "config.rs"]
mod shopconfig;
#[path = "cost.rs"]
mod shopcost;
#[path = "names.rs"]
mod shopnames;
#[path = "rooms.rs"]
mod shoprooms;
#[path = "prompt.rs"]
mod shophud;
#[path = "voice.rs"]
mod shopdrunk;
#[path = "save.rs"]
mod modsave;

mod front;
mod goods;
mod host;
mod bench;
mod jail;
mod lock;
mod celldoor;
mod link;
mod pay;
mod shop;
mod story;
#[cfg(windows)]
mod vicehook;

#[cfg(windows)]
#[unsafe(no_mangle)]
extern "system" fn DllMain(module: windows_sys::Win32::Foundation::HINSTANCE, reason: u32, _: *mut std::ffi::c_void) -> i32 {
    if reason == windows_sys::Win32::System::SystemServices::DLL_PROCESS_ATTACH {
        // SAFETY: our own module handle.
        unsafe { windows_sys::Win32::System::LibraryLoader::DisableThreadLibraryCalls(module) };
        front::attach(module as usize);
    }
    1
}

/// For VC Network's bribes: he paid, and what they had on him is gone.
#[unsafe(no_mangle)]
pub extern "C" fn law_forget() {
    shoprooms::police::forget();
}

/// For VC Network's phone ("add the option to bond out of jail on grifer and
/// grifts", the owner, 2027-01-02): the bond while he sits in the cell, 0 when he
/// doesn't, less than 0 while it is being paid.
#[unsafe(no_mangle)]
pub extern "C" fn law_bond() -> i64 {
    jail::bond_due()
}

/// He pays it there.
#[unsafe(no_mangle)]
pub extern "C" fn law_pay_bond() {
    jail::pay_bond();
}
