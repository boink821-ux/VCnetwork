//! Small reads of the title's memory, and whether its code is the one known here
//! (VC Network's shopnames.rs).

use crate::modaddr::Addr;
use std::sync::Mutex;

#[cfg(target_os = "linux")]
use larp_loader::win::{GetCurrentProcess, ReadProcessMemory};
#[cfg(windows)]
unsafe extern "system" {
    fn GetCurrentProcess() -> isize;
    fn ReadProcessMemory(process: isize, at: usize, to: *mut u8, len: usize, read: *mut usize) -> i32;
}

/// `len` bytes at `at`, or none if any of them cannot be read.
pub(crate) fn read(at: usize, len: usize) -> Option<Vec<u8>> {
    if at < 0x1_0000 || at >> 47 != 0 || len == 0 || len > 0x1000 {
        return None;
    }
    let mut to = vec![0u8; len];
    let mut got = 0usize;
    // SAFETY: writes at most `len` bytes into `to`; fails, not faults, on
    // memory that cannot be read.
    let ok = unsafe { ReadProcessMemory(GetCurrentProcess(), at, to.as_mut_ptr(), len, &mut got) };
    (ok != 0 && got == len).then_some(to)
}

pub(crate) fn read_u32(at: usize) -> Option<u32> {
    read(at, 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

pub(crate) fn read_u64(at: usize) -> Option<u64> {
    read(at, 8).map(|b| u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]))
}

/// Whether the function at `at`, which is only called (never hooked by us),
/// is the one that starts with `want`: as built, or with nothing but its
/// first five bytes changed to a jump. LarpMoreBetter 0.9 puts its own
/// version of the title's lock there (E9 to a stub `FF 25`, the rest as
/// built); a call goes on to that and takes the lock as before. Another
/// hook (GitHub issue 7) also fills the rest of the instructions it moved
/// away with int3. Any other difference is another build. An error gives the bytes found.
pub(crate) fn callable(at: usize, want: &[u8]) -> Result<(), String> {
    let found = read(at, want.len()).ok_or("cannot be read")?;
    if found == want {
        return Ok(());
    }
    let shown = found.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(" ");
    let Some(to) = jumped(&found, want, at) else { return Err(shown) };
    let Some(stub) = read(to, 6) else { return Err(format!("{shown}, a jump to nowhere")) };
    static SAID: Mutex<Vec<usize>> = Mutex::new(Vec::new());
    if let Ok(mut said) = SAID.lock()
        && !said.contains(&at)
    {
        said.push(at);
        tracing::info!("title function at {at:#x}: the port's or another mod's own version is in its place ({shown}; jumps to {to:#x}, {stub:02x?}): used");
    }
    Ok(())
}

/// Why this build is not the one the offsets are for, if it is not.
pub(crate) fn build_check(image: usize) -> Result<(), String> {
    if read(image, 2).as_deref() != Some(b"MZ") {
        return Err("no image header".into());
    }
    let pe = read_u32(image + 0x3c).ok_or("no PE offset")? as usize;
    let stamp = read_u32(image + pe + 8).ok_or("no PE time stamp")?;
    if stamp != BUILD && !crate::modaddr::resolving() {
        return Err(format!("time stamp {stamp:#x}, not build 1794606036's {BUILD:#x}"));
    }
    // With the native trace on, the lock's first bytes are its detour
    // (nativetrace.rs), which takes the lock as before (run 90).
    let traced = std::env::var_os("LARP_NATIVE_TRACE").is_some();
    for (rva, bytes) in PROLOGUES {
        if rva == LOCK && traced {
            continue;
        }
        callable(image + rva, bytes).map_err(|found| format!("title+{rva:#x} does not start as expected ({found})"))?;
    }
    if read_u64(image + LABEL_VTABLE + 0x18) != Some((image + GET_TEXT) as u64) {
        return Err("the label string's vtable is not as expected".into());
    }
    Ok(())
}

/// The PE time stamp of build 1794606036.
pub(crate) const BUILD: u32 = 0x6af7_83d4;

/// The first bytes of the functions called directly (not natives): this
/// build's, checked before the first call.
pub(crate) const PROLOGUES: [(Addr, &[u8]); 5] = [
    (LOCK, &[0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xec, 0x28, 0x8b, 0x69, 0x1c]),
    (UNLOCK, &[0x48, 0x8b, 0x01, 0xff, 0x49, 0x10, 0x75, 0x2a, 0x49, 0xb8, 0x00, 0x00, 0x00, 0x00, 0xff, 0xff]),
    (MAKE, &[0x56, 0x57, 0x48, 0x83, 0xec, 0x48, 0x48, 0x89, 0xce]),
    (GET_TEXT, &[0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x20]),
    (RELEASE, &[0x56, 0x48, 0x83, 0xec, 0x20, 0x48, 0x89, 0xce]),
];

pub(crate) const LOCK: Addr = Addr(0x4b40);

pub(crate) const UNLOCK: Addr = Addr(0x4d9_dab0);

pub(crate) const MAKE: Addr = Addr(0x375_6d50);

pub(crate) const GET_TEXT: Addr = Addr(0x100_b8d0);

pub(crate) const RELEASE: Addr = Addr(0x11e_2830);

pub(crate) const LABEL_VTABLE: Addr = Addr(0x650_1920);

/// Where a function that starts with `want`, but for a five-byte jump at its
/// very start (and int3 or nop fill right after it), jumps to.
pub(crate) fn jumped(found: &[u8], want: &[u8], at: usize) -> Option<usize> {
    // (Enough of the rest to know it by.)
    if want.len() < 12 || found.len() != want.len() || found[0] != 0xe9 {
        return None;
    }
    // Past the fill at least three bytes must be left to know it by.
    let past = |fill: u8| 5 + found[5..].iter().take_while(|b| **b == fill).count();
    let same = |from: usize| from + 3 <= want.len() && found[from..] == want[from..];
    if ![5, past(0xcc), past(0x90)].into_iter().any(same) {
        return None;
    }
    let by = i32::from_le_bytes([found[1], found[2], found[3], found[4]]);
    Some((at + 5).wrapping_add_signed(by as isize))
}
