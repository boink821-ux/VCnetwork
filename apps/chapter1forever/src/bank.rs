//! The BuckMe account. The story opens it with an award (a list of items the
//! game's inventory takes in) that has the account's first box. How much that
//! box holds is VC Network's matter. This mod looks the box's award up in
//! the game's own table and gives it the way the scripts do, through the grant
//! native (the request's shape after ViceHook's flow.cpp, MIT).

use crate::phone::{HEADER, r32, r64, read};

/// BANK_STORY000_CHAPTER_001, the first box.
const BOXES: [(u32, &str); 1] = [(0x2645_7c8e, "account")];
/// The inventory that holds the account, whoever plays.
const INVENTORY: u64 = 0xC000_0002;
const AWARDS: usize = 0xabb_81f8;
const NEW: usize = 0x7c_d470;
const NEW_ARRAY: usize = 0xae_b590;
const NEW_START: [u8; 7] = [0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x30];
const NEW_ARRAY_START: [u8; 16] = [0x56, 0x48, 0x83, 0xEC, 0x20, 0x85, 0xD2, 0x89, 0xCE, 0x0F, 0x44, 0xD1, 0x4C, 0x89, 0xC1, 0xE8];
const NATIVES: u32 = 0x4839_1b87;
const REQUEST: (u64, u64) = (3079, 0xC2C5_7075_9322_BA5B);
const ATTRIBUTE: (u64, u64) = (1626, 0x66AC_C9FF_6164_2ACB);
const REASON: u32 = 0x43B7_248B;
const IS_READY: u64 = 0x966C_9177_B27F_5C85;
const IS_CLOSED: u64 = 0x3E2B_AA92_DAD8_6190;
const HAS_AWARD: u64 = 0x97EF_00AE_2929_FDB1;
const GRANT: u64 = 0xD164_F954_0BA8_1328;

/// ViceHook's calls to natives.
#[derive(Clone, Copy)]
pub struct Natives {
    pub init: unsafe extern "C" fn(u64),
    pub push: unsafe extern "C" fn(u64),
    pub call: unsafe extern "C" fn() -> *mut u64,
}

impl Natives {
    unsafe fn ask(&self, native: u64, args: &[u64]) -> u64 {
        // SAFETY: on the script fiber, by contract of `open`; the result has a cell.
        unsafe {
            (self.init)(native);
            for a in args {
                (self.push)(*a);
            }
            let r = (self.call)();
            if r.is_null() { 0 } else { *r }
        }
    }
}

/// Whether a list of an award's items (nodes of 0x30 bytes, each with two
/// lists of its own) has `item`.
fn holds(list: u64, count: u16, item: u32, depth: u32) -> bool {
    list != 0
        && depth < 5
        && (0..u64::from(count.min(64))).any(|i| {
            let Some(n) = read::<0x30>(list + i * 0x30) else { return false };
            let at = |o: usize| u64::from_le_bytes(n[o..o + 8].try_into().unwrap());
            let many = |o: usize| u16::from_le_bytes([n[o], n[o + 1]]);
            u32::from_le_bytes([n[0], n[1], n[2], n[3]]) == item || holds(at(0x10), many(0x18), item, depth + 1) || holds(at(0x20), many(0x28), item, depth + 1)
        })
}

/// The awards of the game that give `item`.
fn awards_with(image: usize, item: u32) -> Vec<u32> {
    let Some(table) = r64((image + AWARDS) as u64).filter(|&m| m != 0) else { return Vec::new() };
    let (Some(rows), Some(count)) = (r64(table + 0x18), r32(table + 0x20)) else { return Vec::new() };
    (0..u64::from(count & 0xffff))
        .filter_map(|i| read::<0x70>(rows + i * 0x70))
        .filter(|r| holds(u64::from_le_bytes(r[0x20..0x28].try_into().unwrap()), u16::from_le_bytes([r[0x28], r[0x29]]), item, 0))
        .map(|r| u32::from_le_bytes([r[0], r[1], r[2], r[3]]))
        .collect()
}

/// Gives one award; the transaction's number.
unsafe fn grant(image: usize, natives: &Natives, script: u64, award: u32) -> Result<u32, String> {
    if read::<7>((image + NEW) as u64) != Some(NEW_START) || read::<16>((image + NEW_ARRAY) as u64) != Some(NEW_ARRAY_START) {
        return Err("the game's object makers are not where they were".into());
    }
    let types = r64(script + 0x30).ok_or("no classes")?;
    let (request, attribute) = (types + REQUEST.0 * 0x88, types + ATTRIBUTE.0 * 0x88);
    if (r64(request + 0x10), r64(attribute + 0x10)) != (Some(REQUEST.1), Some(ATTRIBUTE.1)) {
        return Err("the request's classes are not as known".into());
    }
    // SAFETY: the makers' shapes are checked by their first bytes; on the
    // script fiber by contract. Nothing is kept past the native's call.
    unsafe {
        let new: extern "win64" fn(*mut u64, u64) = std::mem::transmute(image + NEW);
        let new_array: extern "win64" fn(u32, u32, u64) -> u64 = std::mem::transmute(image + NEW_ARRAY);
        let mut req = 0u64;
        new(&mut req, request);
        let list = new_array(0, 0, attribute);
        // Made one after the other, or a collection came between and moved the first.
        if req == 0 || list <= req || list - req > 0x100 || r64(req).map(|c| c & HEADER) != Some(request) || r32(list + 8) != Some(0) || r32(list + 0x10) != Some(12) {
            return Err("the request was not made as expected".into());
        }
        std::ptr::write_unaligned((req + 8) as *mut u32, REASON);
        std::ptr::write_unaligned((req + 16) as *mut u32, 0);
        std::ptr::write_unaligned((req + 20) as *mut u32, award);
        std::ptr::write_unaligned((req + 24) as *mut u64, list);
        match natives.ask(GRANT, &[INVENTORY, req]) as u32 {
            0 => Err("the game made no transaction".into()),
            t => Ok(t),
        }
    }
}

/// Opens the account where the save lacks it. Err when
/// it is not to be tried again; `false` with the words when it should be.
///
/// # Safety
/// On ViceHook's script fiber.
pub unsafe fn open(image: usize, natives: &Natives, phone: u64) -> (bool, String) {
    let table = r64(phone + 0x148).unwrap_or(0);
    let count = r32(phone + 0x144).unwrap_or(0).min(64);
    let script = (0..u64::from(count)).filter(|i| r32(table + 24 * i + 8) == Some(NATIVES)).find_map(|i| r64(table + 24 * i));
    let Some(script) = script.filter(|p| r32(p + 0x10) == Some(NATIVES)) else { return (true, "the script of the natives was not found".into()) };
    // SAFETY: natives that only answer; by contract.
    if unsafe { natives.ask(IS_READY, &[INVENTORY]) } & 0xff == 0 {
        return (false, "the inventory is not ready".into());
    }
    let mut told = String::new();
    for (item, holds) in BOXES {
        let awards = awards_with(image, item);
        told += &format!("{holds}: awards {awards:08x?}");
        // SAFETY: as above.
        if awards.iter().any(|a| unsafe { natives.ask(HAS_AWARD, &[INVENTORY, u64::from(*a)]) } & 0xff != 0) {
            told += " has it; ";
            continue;
        }
        // SAFETY: as above.
        let Some(&award) = awards.iter().find(|a| unsafe { natives.ask(IS_CLOSED, &[u64::from(**a), 0]) } & 0xff == 0) else {
            told += " none open; ";
            break;
        };
        // SAFETY: as above.
        match unsafe { grant(image, natives, script, award) } {
            Ok(t) => told += &format!(" gave {award:08x}, transaction {t:08x}; "),
            Err(e) => {
                told += &format!(" {award:08x} not given: {e}");
                break;
            }
        }
    }
    (true, told)
}
