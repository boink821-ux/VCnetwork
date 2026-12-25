//! The four phone apps the story gives later. The phone's home screen asks its
//! list of sims (one a phone: Jason's, Lucia's) which app features each has,
//! and puts the apps of those there. The story turns one on with one function
//! of the game's shared script; this mod calls the same one, through ViceHook.
//! The save keeps it, as it does when the story does it.

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

/// (name in the log, the app's feature bit)
pub const APPS: [(&str, u32); 4] = [("BuckMe", 1), ("Scooter Bros", 4), ("RydeMe", 8), ("Vice City Real Estate", 0x20)];
/// Lucia and Jason, as the story names them.
const OWNERS: [u32; 2] = [0xd058_819f, 0x072b_3ff4];
pub const TEXT: u64 = 0x2383_ce86_e9d5_2467;
pub const CLEARED: u64 = 0xe8f9_2156_d811_aa3f;
/// The only game build these places are for.
pub const BUILD: u32 = 0x6af7_83d4;

/// The shared script, its class of the sims and three methods of it: where the
/// class has them, and their code.
const SHARED: u32 = 0x08d1_7348;
const SIMS: u32 = 0x4088;
const SIM_OF: (u64, u32) = (5, 0x34_3d9c);
const TURN_ON: (u64, u32) = (8, 0x6e_c1e4);
const HAS: (u64, u32) = (10, 0x6e_c3c6);
pub const HEADER: u64 = 0x00ff_ffff_ffff_ffff;

const WRAPPER_CLASS: u32 = 0x3300_F2B0;
const ITEM_CLASS: u32 = 0x5E56_4F80;
const SETTINGS: u32 = 0xa4fe_b6f7;

/// ViceHook's scriptFunctionCall.
pub type Call = unsafe extern "C" fn(u32, u32, *const u64, i32, *mut u64, i32) -> i32;

/// The lists emptied last: the phone's is among them when its fill ends.
static EMPTIED: [AtomicU64; 16] = [const { AtomicU64::new(0) }; 16];
static NEXT: AtomicUsize = AtomicUsize::new(0);
/// The app list's field in the home screen's object, until it was looked at.
static HOME: AtomicU64 = AtomicU64::new(0);
/// The phone's script, once the phone was opened: it stays where it is.
pub static PHONE: AtomicU64 = AtomicU64::new(0);

unsafe extern "system" {
    fn GetCurrentProcess() -> isize;
    fn ReadProcessMemory(process: isize, at: usize, to: *mut u8, len: usize, read: *mut usize) -> i32;
}

pub fn read<const N: usize>(at: u64) -> Option<[u8; N]> {
    if at < 0x1_0000 || at >> 47 != 0 {
        return None;
    }
    let (mut b, mut got) = ([0u8; N], 0usize);
    // SAFETY: writes at most N bytes into `b`; fails, not faults.
    let ok = unsafe { ReadProcessMemory(GetCurrentProcess(), at as usize, b.as_mut_ptr(), N, &mut got) };
    (ok != 0 && got == N).then_some(b)
}
pub fn r64(at: u64) -> Option<u64> {
    read::<8>(at).map(u64::from_le_bytes)
}
pub fn r32(at: u64) -> Option<u32> {
    read::<4>(at).map(u32::from_le_bytes)
}

/// A list was emptied: the phone's, perhaps.
pub extern "C" fn emptied(_: u64, args: *const u64, argc: i32, _: *const u64) {
    if argc < 1 || args.is_null() {
        return;
    }
    // SAFETY: the call's own arguments.
    let field = unsafe { *args };
    if EMPTIED.iter().all(|e| e.load(Ordering::Acquire) != field) {
        EMPTIED[NEXT.fetch_add(1, Ordering::AcqRel) % EMPTIED.len()].store(field, Ordering::Release);
    }
}

/// A text was made: one of the three that end the home screen's fill says
/// that the phone is open.
pub extern "C" fn text(_: u64, args: *const u64, argc: i32, _: *const u64) {
    if args.is_null() {
        return;
    }
    // SAFETY: the call's own arguments, as many as it says.
    if !(0..argc.clamp(0, 3) as usize).any(|i| matches!(unsafe { *args.add(i) } as u32, 0xA785_3678 | 0xCC80_8DDD | 0xB779_D600)) {
        return;
    }
    for e in &EMPTIED {
        let field = e.swap(0, Ordering::AcqRel);
        if apps(field).is_some_and(|a| a.contains(&SETTINGS)) {
            HOME.store(field, Ordering::Release);
        }
    }
}

/// The apps of the list in `field`, when every element of it is a phone tile.
fn apps(field: u64) -> Option<Vec<u32>> {
    let list = r64(field).filter(|&l| l != 0)?;
    let storage = r64(list + 8).filter(|&s| s != 0)?;
    let count = r32(list + 0x10)?;
    if count == 0 || count > 64 {
        return None;
    }
    (0..u64::from(count))
        .map(|i| {
            let wrapper = r64(storage + 0x28 + i * 8)?;
            let item = r64(wrapper + 8)?;
            let known = r32((r64(wrapper)? & HEADER) + 0x18)? == WRAPPER_CLASS && r32((r64(item)? & HEADER) + 0x18)? == ITEM_CLASS;
            if known { r32(item + 8) } else { None }
        })
        .collect()
}

/// Whether `at` holds the live object of the sims: its class, and the two
/// lists its methods walk (+0x10 the leads, +0x18 the sims).
fn is_sims(at: u64, class: u64) -> bool {
    let list = |o: u64| r64(at + 8 + o).filter(|&l| l != 0).and_then(r64).and_then(|c| r32((c & HEADER) + 0x1C)).is_some();
    r64(at).is_some_and(|c| c & HEADER == class) && list(0x10) && list(0x18)
}

/// The class of the sims, down to the three methods used, by way of a tile of
/// the open phone.
fn class(field: u64) -> Result<u64, String> {
    apps(field).ok_or("the phone was put away")?;
    // A tile's class is of the phone's script; the shared one is among those it uses.
    let phone = r64(field)
        .and_then(|list| r64(list + 8))
        .and_then(|storage| r64(storage + 0x28))
        .and_then(|wrapper| r64(wrapper + 8))
        .and_then(r64)
        .and_then(|c| r64((c & HEADER) + 0x50))
        .ok_or("the phone's script was not found")?;
    PHONE.store(phone, Ordering::Release);
    let (count, table) = (r32(phone + 0x144).unwrap_or(0).min(64), r64(phone + 0x148).unwrap_or(0));
    let program = (0..u64::from(count))
        .filter(|i| r32(table + 24 * i + 8) == Some(SHARED))
        .find_map(|i| r64(table + 24 * i))
        .filter(|p| r32(p + 0x10) == Some(SHARED))
        .ok_or("the shared script was not found")?;
    let class = r64(program + 0x30).ok_or("no classes")? + u64::from(SIMS) * 0x88;
    let index = r32(class + 0x1C);
    if index != Some(SIMS) {
        return Err(format!("the class of the sims is {index:x?}"));
    }
    let table = r64(class + 0x58).ok_or("no methods")?;
    for (slot, code) in [SIM_OF, TURN_ON, HAS] {
        let has = r32(table + slot * 8);
        if has != Some(code) {
            return Err(format!("method {slot} is {has:x?}, not {code:x}"));
        }
    }
    Ok(class)
}

/// Every object of `class` in the scripts' memory: the old space, where what
/// lives long is, then the young one.
fn objects(image: usize, class: u64) -> Vec<u64> {
    use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEMORY_BASIC_INFORMATION, PAGE_EXECUTE_READWRITE, PAGE_READWRITE, VirtualQuery};
    let mut found = Vec::new();
    let mut walked = 0usize;
    let mut buf: Vec<u64> = Vec::new();
    for space in [0xabc_e1e8usize, 0xabc_e178] {
        let Some(p) = r64((image + space) as u64).filter(|&p| p != 0) else { continue };
        let query = |at: usize| {
            // SAFETY: plain data, filled by the call.
            let mut m: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
            // SAFETY: only asks about the address.
            (unsafe { VirtualQuery(at as *const _, &mut m, size_of::<MEMORY_BASIC_INFORMATION>()) } != 0).then_some(m)
        };
        let Some(first) = query(p as usize) else { continue };
        let block = first.AllocationBase as usize;
        if block == walked {
            continue;
        }
        walked = block;
        let mut at = block;
        while let Some(m) = query(at) {
            // At most 256 MB of a block.
            if m.AllocationBase as usize != block || at - block > 0x1000_0000 {
                break;
            }
            if m.State == MEM_COMMIT && matches!(m.Protect, PAGE_READWRITE | PAGE_EXECUTE_READWRITE) {
                let mut from = at;
                while from < at + m.RegionSize {
                    let len = (at + m.RegionSize - from).min(0x10_0000);
                    buf.resize(len / 8, 0);
                    let mut got = 0;
                    // SAFETY: fills our buffer with up to its own length; fails, not faults.
                    if unsafe { ReadProcessMemory(GetCurrentProcess(), from, buf.as_mut_ptr().cast(), len, &mut got) } != 0 {
                        found.extend(buf[..got / 8].iter().enumerate().filter(|(_, v)| **v & HEADER == class).map(|(i, _)| (from + i * 8) as u64));
                    }
                    from += len;
                }
            }
            at += m.RegionSize;
        }
    }
    found
}

/// The live object of the sims; the last one found is tried first.
fn sims(image: usize, class: u64, last: &mut u64) -> Result<u64, String> {
    if *last != 0 && is_sims(*last, class) {
        return Ok(*last);
    }
    let all = objects(image, class);
    *last = all.iter().copied().find(|&o| is_sims(o, class)).ok_or_else(|| format!("no list of sims in memory ({} looked at)", all.len()))?;
    Ok(*last)
}

/// With the phone open: turns the four apps on for Lucia and Jason where they
/// are off. None until the phone was opened; what was done otherwise.
///
/// # Safety
/// On ViceHook's script fiber, with its scriptFunctionCall.
pub unsafe fn unlock(image: usize, call: Call) -> Option<Result<String, String>> {
    let field = HOME.swap(0, Ordering::AcqRel);
    if field == 0 {
        return None;
    }
    let mut told = format!("on the phone: {:08x?}", apps(field)?);
    let class = match class(field) {
        Ok(c) => c,
        Err(e) => return Some(Err(e)),
    };
    let mut last = 0u64;
    let mut run = |method: (u64, u32), args: &[u64]| -> Result<u64, String> {
        // Read again before every call: one may move the game's objects.
        let mut cells = vec![sims(image, class, &mut last)?];
        cells.extend_from_slice(args);
        let mut out = [0u64; 2];
        // SAFETY: a method of the object's own class (checked), its cells and one result.
        let ok = unsafe { call(SHARED, method.1, cells.as_ptr(), cells.len() as i32, out.as_mut_ptr(), 1) };
        if ok == 0 { Err(format!("the game's function {:x} did not run", method.1)) } else { Ok(out[0]) }
    };
    for owner in OWNERS {
        let sim = match run(SIM_OF, &[owner.into()]) {
            Ok(s) => s & 0xffff_ffff,
            Err(e) => return Some(Err(e)),
        };
        told += &format!("; sim {sim:08x} of {owner:08x}:");
        if sim == 0 {
            told += " none";
            continue;
        }
        for (name, bit) in APPS {
            let done = run(HAS, &[bit.into(), sim]).and_then(|had| {
                if had & 0xff != 0 {
                    return Ok("already on");
                }
                run(TURN_ON, &[bit.into(), sim, 0])?;
                run(HAS, &[bit.into(), sim]).map(|now| if now & 0xff != 0 { "turned on" } else { "stays off" })
            });
            match done {
                Ok(what) => told += &format!(" {name} {what},"),
                Err(e) => return Some(Err(format!("{told} {name}: {e}"))),
            }
        }
    }
    Some(Ok(told))
}
