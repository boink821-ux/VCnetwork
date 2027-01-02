//! Calls of the title's natives, and its inventory as the payments need it:
//! from VC Network's shop.rs. The prices of cars and homes are not touched here;
//! only cash gets the payments' own cost (`lend_costs`).

use crate::modaddr::Addr;
use std::sync::atomic::{AtomicBool, Ordering};

#[cfg(target_os = "linux")]
use larp_loader::win::GetCurrentProcess;
#[cfg(windows)]
unsafe extern "system" {
    fn GetCurrentProcess() -> isize;
}

pub(crate) const INVENTORY_ID_FROM_PED: Addr = Addr(0x3e8_a2d0);

pub(crate) const GUID_FROM_ITEMID: Addr = Addr(0x3e8_a200);

/// The add request: (inventory, struct*) -> request id.
pub(crate) const ADD_REQUEST: Addr = Addr(0x3e8_9820);

pub(crate) const REMOVE_REQUEST: Addr = Addr(0x3e8_b8b0);

/// The cost key that takes nothing (a Manchez had with it unpaid, run 51).
pub(crate) const FREE_KEY: u32 = 0x82f1_e033;

/// The add request's struct type and its item entry's, the kind the game's
/// registration uses, its cost key, and where a registered vehicle goes
/// (phone-mod\FINDINGS.md: the moped registration).
pub(crate) const ADD_TYPE: u64 = 0xf6d4_fcb9_b1a6_f05f;

pub(crate) const ADD_KIND: u32 = 0x05a6_c39d;

pub(crate) const COST_KEY: u32 = 0xf845_93a4;

/// Zeroed memory that lives as long as the process, as 8-byte cells.
pub(crate) fn cells(n: usize) -> &'static mut [u64] {
    Box::leak(vec![0u64; n].into_boxed_slice())
}

/// A script array as the natives read it: count at +8, stride at +0x10,
/// elements from +0x28.
pub(crate) fn array(count: u32, stride: u32, data: &[u8]) -> *const u64 {
    let a = cells(5 + data.len().div_ceil(8) + 1);
    a[1] = u64::from(count) | u64::from(count) << 32;
    a[2] = u64::from(stride);
    // SAFETY: `a` has room for the header's 0x28 bytes and `data` after it.
    unsafe { std::ptr::copy_nonoverlapping(data.as_ptr(), a.as_mut_ptr().cast::<u8>().add(0x28), data.len()) };
    a.as_ptr()
}

/// A remove request (native 0x57630A15EAAA0AC4, handler 0x3e8b8b0; research
/// 2026-12-11: processor FUN_1413b6f50 takes `count` from the stack and
/// deletes it at 0). `kind`: "sold" 0x644afcbe, "removed" 0x2580f5bb.
pub(crate) fn remove_struct(id: u32, guid: [u32; 4], count: i64, kind: u32) -> *const u64 {
    let block = cells(4);
    block[2] = 0x5c1d_1191_fbc3_6cf7;
    let s = cells(8);
    s[0] = block.as_ptr() as u64;
    s[1] = u64::from(kind);
    s[2] = u64::from(id) << 32;
    s[3] = u64::from(guid[0]) | u64::from(guid[1]) << 32;
    s[4] = u64::from(guid[2]) | u64::from(guid[3]) << 32;
    s[5] = count as u64;
    s.as_ptr()
}

/// Reads of the inventory: one item by its GUID (inventory, GUID*, out*, 0),
/// a parent's child by index (inventory, GUID*, index, out*), and the GUID
/// of an item id under a parent in a slot (inventory, GUID*, id, slot, out*).
pub(crate) const GET_ITEM: Addr = Addr(0x3e8_a4b0);

pub(crate) const ITEM_CHILD: Addr = Addr(0x3e8_a3f0);

/// An item as the read natives return it.
#[derive(Clone, Copy)]
pub(crate) struct Item {
    pub(crate) guid: [u32; 4],
    pub(crate) id: u32,
    pub(crate) parent: [u32; 4],
    pub(crate) slot: u32,
    pub(crate) count: i64,
}

pub(crate) fn item_of(out: &[u32; 64]) -> Item {
    Item { guid: [out[0], out[1], out[2], out[3]], id: out[4], parent: [out[5], out[6], out[7], out[8]], slot: out[9], count: i64::from(out[12]) | i64::from(out[13]) << 32 }
}

/// The item with `guid`, if the inventory has it.
///
/// # Safety
/// As `call`.
pub(crate) unsafe fn get_item(image: usize, inventory: u32, guid: [u32; 4]) -> Option<Item> {
    let mut key = [0u32; 16];
    key[..4].copy_from_slice(&guid);
    let mut out = [0u32; 64];
    // SAFETY: by contract; both buffers are larger than what the native uses.
    let ok = unsafe { call(image + GET_ITEM, &[u64::from(inventory), key.as_mut_ptr() as u64, out.as_mut_ptr() as u64, 0]) };
    (ok[0] & 0xff != 0 && out[0] == 0x8000_0000).then(|| item_of(&out))
}

/// The children of `guid`, at most 1024.
///
/// # Safety
/// As `call`.
pub(crate) unsafe fn children(image: usize, inventory: u32, guid: [u32; 4]) -> Vec<Item> {
    let mut all = Vec::new();
    for index in 0..1024u64 {
        let mut key = [0u32; 16];
        key[..4].copy_from_slice(&guid);
        let mut out = [0u32; 64];
        // SAFETY: by contract; both buffers are larger than what the native uses.
        let ok = unsafe { call(image + ITEM_CHILD, &[u64::from(inventory), key.as_mut_ptr() as u64, index, out.as_mut_ptr() as u64]) };
        if ok[0] & 0xff == 0 || out[0] != 0x8000_0000 {
            break;
        }
        all.push(item_of(&out));
    }
    all
}

/// garage_01, garage_02, garage_03 with the vehicle spots each is said to
/// have, and slotid_vehicle_0..2.
pub(crate) const GARAGES: [(u32, usize); 3] = [(0xb614_395b, 1), (0x87d5_5cde, 2), (0xfb90_4456, 3)];

/// The title's name hash (Jenkins one-at-a-time, lower case).
pub(crate) const fn joaat(name: &[u8]) -> u32 {
    let mut h = 0u32;
    let mut i = 0;
    while i < name.len() {
        h = h.wrapping_add(name[i].to_ascii_lowercase() as u32);
        h = h.wrapping_add(h << 10);
        h ^= h >> 6;
        i += 1;
    }
    h = h.wrapping_add(h << 3);
    h ^= h >> 11;
    h.wrapping_add(h << 15)
}

/// Every item of `id` under `guid`, `depth` levels down.
///
/// # Safety
/// As `call`.
pub(crate) unsafe fn items_with(image: usize, inventory: u32, guid: [u32; 4], depth: usize, id: u32, found: &mut Vec<Item>) {
    // SAFETY: by contract.
    for c in unsafe { children(image, inventory, guid) } {
        if c.id == id {
            found.push(c);
        } else if depth > 0 && !GARAGES.iter().any(|g| g.0 == c.id) {
            // SAFETY: by contract.
            unsafe { items_with(image, inventory, c.guid, depth - 1, id, found) };
        }
    }
}

pub(crate) unsafe fn cash_items(image: usize, inventory: u32, guid: [u32; 4], depth: usize, found: &mut Vec<Item>) {
    // SAFETY: by contract.
    for c in unsafe { children(image, inventory, guid) } {
        if c.id == 0x7c40_7083 {
            found.push(c);
        } else if depth > 0 && !GARAGES.iter().any(|g| g.0 == c.id) {
            // SAFETY: by contract.
            unsafe { cash_items(image, inventory, c.guid, depth - 1, found) };
        }
    }
}

pub(crate) const PERSONAL_STORAGE_CITY: [u32; 4] = [0x8000_0000, 0, 0x40d8_afd4, 0xcf45_7ea7];

/// The property collection of the city save and the slot its properties
/// sit in (phone-mod\FINDINGS.md: the property tree).
pub(crate) const PROPERTIES_CITY: [u32; 4] = [0x8000_0000, 0, 0x40d8_afd4, 0xcf45_7eaa];

pub(crate) static PLACES: std::sync::Mutex<Option<([u32; 4], [u32; 4])>> = std::sync::Mutex::new(None);

/// This save's personal storage (vehicles) item.
pub(crate) fn personal_storage() -> [u32; 4] {
    places().0
}

/// Both collections: the city save's addresses when they are items, else
/// found by item id and slot from the top of the inventory (runs 70-71:
/// top 48c58e62 in slot a1212100; below it bad2e902 in 7802a00f, and
/// 87c367a9 in 54952067 with 9d966c16 in 55a21112 below that).
/// Looked for again on every call until found; on a script thread only.
pub(crate) fn places() -> ([u32; 4], [u32; 4]) {
    let mut guard = PLACES.lock().unwrap();
    if let Some(p) = *guard {
        return p;
    }
    let fallback = (PERSONAL_STORAGE_CITY, PROPERTIES_CITY);
    let image = crate::host::image();
    let me = crate::host::me();
    if image == 0 || me == [0; 2] {
        return fallback;
    }
    // SAFETY: called from the shop's ticks, inside a script's native call.
    unsafe {
        let inventory = call(image + INVENTORY_ID_FROM_PED, &[me[0], me[1]])[0] as u32;
        if get_item(image, inventory, PERSONAL_STORAGE_CITY).is_some() && get_item(image, inventory, PROPERTIES_CITY).is_some() {
            *guard = Some(fallback);
            return fallback;
        }
        let find = |parent: [u32; 4], id: u32, slot: u32| -> Option<[u32; 4]> {
            let mut key = [0u32; 16];
            key[..4].copy_from_slice(&parent);
            let mut out = [0u32; 64];
            let ok = call(image + GUID_FROM_ITEMID, &[u64::from(inventory), key.as_mut_ptr() as u64, u64::from(id), u64::from(slot), out.as_mut_ptr() as u64]);
            (ok[0] & 0xff != 0 && out[0] == 0x8000_0000).then(|| [out[0], out[1], out[2], out[3]])
        };
        let top = find([0; 4], 0x48c5_8e62, 0xa121_2100);
        let ps = top.and_then(|t| find(t, 0x87c3_67a9, 0x5495_2067)).and_then(|m| find(m, 0x9d96_6c16, 0x55a2_1112));
        let pr = top.and_then(|t| find(t, 0xbad2_e902, 0x7802_a00f));
        static SAID: AtomicBool = AtomicBool::new(false);
        match (ps, pr) {
            (Some(a), Some(b)) => {
                tracing::info!("shop places: found by item id: personal storage {a:x?}, properties {b:x?}");
                *guard = Some((a, b));
                (a, b)
            }
            _ => {
                if !SAID.swap(true, Ordering::Relaxed) {
                    tracing::warn!("shop places: not found yet: top {top:x?}, personal storage {ps:x?}, properties {pr:x?}");
                }
                fallback
            }
        }
    }
}

/// A vehicle the title sells, whose costs the unsold ones borrow.
pub(crate) const VEHICLE_DONOR: u32 = 0x2077_09b7;

/// What a native handler is given: the argument cells, the result cells,
/// the number of argument cells.
#[repr(C)]
pub(crate) struct Context {
    args: *mut u64,
    pub(crate) results: *mut u64,
    argc: i32,
    reserved: u32,
}

/// Calls the native handler at `at` with `args`; its four result cells.
///
/// # Safety
/// On a script thread of the title, inside a native call; `at` is a native
/// handler and `args` are what it takes.
pub(crate) unsafe fn call(at: usize, args: &[u64]) -> [u64; 4] {
    if at < 0x1_0000 {
        return [0; 4];
    }
    let mut cells = [0u64; 32];
    cells[..args.len()].copy_from_slice(args);
    let mut results = [0u64; 4];
    let mut context = Context { args: cells.as_mut_ptr(), results: results.as_mut_ptr(), argc: args.len() as i32, reserved: 0 };
    // SAFETY: by contract.
    let handler: extern "win64" fn(*mut Context) = unsafe { std::mem::transmute(at) };
    handler(&mut context);
    results
}

/// Four bytes at `at`, just read as something known.
pub(crate) fn poke(at: usize, value: u32) -> bool {
    poke_bytes(at, &value.to_le_bytes())
}

/// The add request's struct for `count` of item `key` under `parent` in
/// `slot`, asked with `cost_key`, paid from the cash items `payers` in turn
/// (none: unpaid). Uses no shared setting (shopmoney.rs builds with it).
pub(crate) fn add_struct_paid(key: u32, count: u32, parent: [u32; 4], slot: u32, cost_key: u32, payers: &[[u32; 4]]) -> *const u64 {
    let kind = cells(4);
    kind[2] = ADD_TYPE;
    let mut place = Vec::new();
    for w in parent {
        place.extend_from_slice(&w.to_le_bytes());
    }
    place.extend_from_slice(&slot.to_le_bytes());
    let places = array(1, 0x14, &place);
    let mut to = [0u8; 16];
    to[8..].copy_from_slice(&(places as u64).to_le_bytes());
    let destinations = array(1, 0x10, &to);
    let s = cells(16);
    s[0] = kind.as_ptr() as u64;
    s[1] = u64::from(ADD_KIND);
    s[2] = u64::from(key) << 32;
    s[3] = u64::from(count) | u64::from(cost_key) << 32;
    s[5] = destinations as u64;
    // The cash items that pay, as the game's registration names them
    // (currency_cash, then the items' GUIDs).
    if !payers.is_empty() {
        let mut guid = Vec::new();
        for p in payers {
            for w in p {
                guid.extend_from_slice(&w.to_le_bytes());
            }
        }
        let list = array(payers.len() as u32, 0x10, &guid);
        let mut cost = [0u8; 16];
        cost[..4].copy_from_slice(&0x7c40_7083u32.to_le_bytes());
        cost[8..].copy_from_slice(&(list as u64).to_le_bytes());
        s[7] = array(1, 0x10, &cost) as u64;
    }
    s.as_ptr()
}

/// Cash gets the payments' own two costs in the title's cost table: a longer copy
/// of it, in memory only. Never beside VC Network, which has its own.
///
/// # Safety
/// As `call`; the database is loaded (the player has an inventory).
pub(crate) unsafe fn lend_costs(image: usize) -> bool {
    static DONE: AtomicBool = AtomicBool::new(false);
    if crate::link::there() || image + COST_TABLES == 0 || DONE.swap(true, Ordering::Relaxed) {
        return false;
    }
    // SAFETY: by contract.
    unsafe {
        let base = *((image + COST_TABLES) as *const usize);
        if base == 0 {
            DONE.store(false, Ordering::Relaxed);
            return false;
        }
        let table = *((base + 0x30) as *const usize);
        let count = usize::from(*((base + 0x38) as *const u16));
        let old = std::slice::from_raw_parts(table as *const [u8; 0x28], count);
        let key_of = |e: &[u8; 0x28]| u32::from_le_bytes([e[0], e[1], e[2], e[3]]);
        let Ok(car) = old.binary_search_by_key(&VEHICLE_DONOR, key_of).map(|i| old[i]) else {
            tracing::warn!("money: the title's cost table is not as known: nothing can be charged");
            return false;
        };
        let mut all = old.to_vec();
        crate::shopmoney::lend_cash(&mut all, car);
        all.sort_by_key(key_of);
        let Ok(n) = u16::try_from(all.len()) else { return false };
        let ours = Box::leak(all.into_boxed_slice());
        *((base + 0x30) as *mut usize) = ours.as_ptr() as usize;
        *((base + 0x38) as *mut [u16; 2]) = [n, n];
        true
    }
}

const COST_TABLES: Addr = Addr(0xabb_9aa8);

/// `value` at `at`, all in one write. The system's own call first:
/// WriteProcessMemory looks at (and changes) the page's protection each time,
/// which is slow, and the flood writes some 20 times for each of its cells.
#[cfg(windows)]
pub(crate) fn poke_bytes(at: usize, value: &[u8]) -> bool {
    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn NtWriteVirtualMemory(process: isize, at: usize, from: *const u8, len: usize, written: *mut usize) -> i32;
    }
    unsafe extern "system" {
        fn WriteProcessMemory(process: isize, at: usize, from: *const u8, len: usize, written: *mut usize) -> i32;
    }
    let mut done = 0usize;
    // SAFETY: reads from a slice of ours; both fail, not fault, on memory that
    // cannot be written.
    unsafe {
        if NtWriteVirtualMemory(GetCurrentProcess(), at, value.as_ptr(), value.len(), &mut done) >= 0 && done == value.len() {
            return true;
        }
        WriteProcessMemory(GetCurrentProcess(), at, value.as_ptr(), value.len(), &mut done) != 0 && done == value.len()
    }
}

#[cfg(not(windows))]
pub(crate) fn poke_bytes(_: usize, _: &[u8]) -> bool {
    false
}

/// The top of his inventory.
///
/// # Safety
/// As `call`.
pub(crate) unsafe fn top(image: usize, inventory: u32) -> Option<[u32; 4]> {
    let mut key = [0u32; 16];
    let mut res = [0u32; 64];
    // SAFETY: by contract; the cells are ours.
    let ok = unsafe { call(image + GUID_FROM_ITEMID, &[u64::from(inventory), key.as_mut_ptr() as u64, 0x48c5_8e62, 0xa121_2100, res.as_mut_ptr() as u64]) };
    (ok[0] & 0xff != 0 && res[0] == 0x8000_0000).then(|| [res[0], res[1], res[2], res[3]])
}
