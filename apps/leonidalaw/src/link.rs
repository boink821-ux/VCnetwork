//! VC Network, when it is there: it says when the police have to leave him alone,
//! and takes the money and the drugs (shoplawlink.rs).

#[path = "../../larp/src/shoplawlink.rs"]
pub(crate) mod abi;

use abi::LawHost;
use std::sync::OnceLock;

static HOST: OnceLock<LawHost> = OnceLock::new();

pub(crate) fn host() -> Option<&'static LawHost> {
    HOST.get()
}

pub(crate) fn there() -> bool {
    HOST.get().is_some()
}

fn says(bit: u32) -> bool {
    HOST.get().is_some_and(|h| (h.state)() & bit != 0)
}

pub(crate) fn ready() -> bool {
    !there() || says(abi::READY)
}

pub(crate) fn left_alone() -> bool {
    says(abi::LEFT_ALONE)
}

/// A mission as VC Network sees it: it knows its own objectives from the game's.
pub(crate) fn mission() -> Option<bool> {
    HOST.get().map(|h| (h.state)() & abi::MISSION != 0)
}

pub(crate) fn wild() -> bool {
    says(abi::WILD)
}

/// BuckMe tells him; false when it can't.
pub(crate) fn told(text: &str) -> bool {
    HOST.get().is_some_and(|h| (h.told)(text.as_ptr(), text.len()) != 0)
}

/// What is there.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Found {
    /// No VC Network.
    Alone,
    /// It is linked now.
    Linked,
    /// One with its own police still, or one this mod doesn't know.
    Other,
}

fn accept(host: *const LawHost) -> Option<LawHost> {
    if host.is_null() {
        return None;
    }
    // SAFETY: VC Network's own table, for the whole game; its first two words are
    // the same in every version.
    let (version, size) = unsafe { ((*host).version, (*host).size) };
    // SAFETY: as above, of this version and at least this size.
    (version == abi::VERSION && size as usize >= size_of::<LawHost>()).then(|| unsafe { *host })
}

/// Looks through the modules that are loaded.
#[cfg(windows)]
pub(crate) fn find() -> Found {
    use windows_sys::Win32::System::LibraryLoader::GetProcAddress;
    use windows_sys::Win32::System::ProcessStatus::EnumProcessModules;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    use windows_sys::core::s;
    let mut modules = vec![std::ptr::null_mut(); 2048];
    let mut needed = 0u32;
    // SAFETY: our own process; the buffer is ours.
    if unsafe { EnumProcessModules(GetCurrentProcess(), modules.as_mut_ptr(), (modules.len() * 8) as u32, &mut needed) } == 0 {
        return Found::Alone;
    }
    let mut old = false;
    for &m in modules.iter().take(needed as usize / 8) {
        // SAFETY: modules of this process, named exports only.
        unsafe {
            if let Some(f) = GetProcAddress(m, s!("vcn_law_host")) {
                let give: extern "C" fn(u32) -> *const LawHost = std::mem::transmute(f);
                // (VC Network dev416 gives its table of version 2 only to who asks for 1.)
                return match accept(give(abi::VERSION)).or_else(|| accept(give(1))) {
                    Some(h) => {
                        let _ = HOST.set(h);
                        Found::Linked
                    }
                    None => Found::Other,
                };
            }
            old |= GetProcAddress(m, s!("vcn_knows_lent")).is_some();
        }
    }
    if old { Found::Other } else { Found::Alone }
}

#[cfg(not(windows))]
pub(crate) fn find() -> Found {
    Found::Alone
}

#[test]
fn only_a_table_of_this_version_is_taken() {
    extern "C" fn n() -> u32 {
        abi::READY
    }
    extern "C" fn g(_: u64, _: u64, _: u32) -> u32 {
        0
    }
    extern "C" fn m(_: u32) -> i64 {
        5
    }
    extern "C" fn c(_: u32, _: u32, _: u32) -> u64 {
        0
    }
    extern "C" fn d(_: u64, _: *mut i64) -> i32 {
        0
    }
    extern "C" fn l(_: u64, _: u64) {}
    extern "C" fn t(_: *const u8, _: usize) -> i32 {
        0
    }
    extern "C" fn b() -> i64 {
        0
    }
    let mut h = LawHost { version: abi::VERSION, size: size_of::<LawHost>() as u32, state: n, goods: g, money: m, charge: c, charged: d, seize: c, seized: d, clear: l, told: t, bank: b };
    assert_eq!(accept(&h).map(|h| (h.money)(0)), Some(5));
    h.size -= 8;
    assert!(accept(&h).is_none());
    (h.size, h.version) = (h.size + 8, abi::VERSION + 1);
    assert!(accept(&h).is_none() && accept(std::ptr::null()).is_none());
}
