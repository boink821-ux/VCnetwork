//! The clothes of a ped of the mod (friends, guards, targets): what it has on,
//! and putting an outfit on it. Only what is drawn changes.
//!
//! ABI references: VISE, scarlett_runtime.cpp (MIT, Copyright (c) 2026
//! letilav0), and Kerosene (MIT, Copyright (c) 2026 ACDevkit and the
//! Kerosene contributors). The callbacks below belong entirely to the game.

use super::{Addr, call};
use crate::shophud::read;

const COLLECTIONS: Addr = Addr(0x78a_34d0);
const REMOVE: Addr = Addr(0x3e8_f0b0);
const POOL: Addr = Addr(0xabb_6918);

// Restrict all ten functions, including the callbacks, to the exact
// 1794606036 image (resolver) and recheck the loaded bytes before use.
#[rustfmt::skip]
const HELPERS: [(Addr, &[u8]);10] = [
    (Addr(0x526e340), b"\x56\x48\x83\xec\x20\xe8"), // PedResolve
    (Addr(0x1ad8d40), b"\x56\x57\x53\x48\x83\xec\x20\x48\x89\xce"), // LookNewInv
    (Addr(0x1ad8a60), b"\x41\xb0\x02\xe9\xa8\x03\x00\x00"), // LookAttachPed
    (Addr(0x2772770), b"\x55\x41\x57\x41\x56\x41\x55\x41\x54\x56\x57\x53\x48\x81\xec\xa8"), // LookFillItem
    (Addr(0x27993d0), b"\x41\x56\x56\x57\x53\x48\x81\xec\x98\x00\x00\x00\x89\xce"), // OutfitCollectionRequest
    (Addr(0x384fd20), b"\x56\x57\x48\x83\xec\x78\x44\x8b\x01\x49\x81\xf8\xff\xff\x01\x00"), // LookOnBuilt
    (Addr(0x2fa9450), b"\x48\x85\xc9\x74\x0e\x8b\x02\x89\x01"), // LookCopy20
    (Addr(0x2799220), b"\x8b\x09\xe9\x99\x92\xfd\xff"), // LookOnFailedFree
    (Addr(0x13b41f0), b"\x48\x85\xc9\x74\x04\x8b\x02\x89\x01\xc3"), // LookCopy4
    (Addr(0x4380), b"\xc3"), // LookDestroyNop
];

fn word<const N: usize>(bytes: &[u8], offset: usize) -> Option<[u8; N]> {
    bytes.get(offset..offset + N)?.try_into().ok()
}

fn pointer(addr: usize) -> Option<usize> {
    let p = usize::from_le_bytes(word(&read(addr, 8)?, 0)?);
    (0x1_0000..(1usize << 47)).contains(&p).then_some(p)
}

// The game callback needs a pool handle (including its generation), not
// the script's two-cell handle. Only an aligned live ped slot qualifies.
const MASK: u32 = 0x1_ffff;
fn slot(base: usize, stride: usize, cap: usize, ped: usize) -> Option<u32> {
    let delta = ped.checked_sub(base)?;
    if !(0x40..=0x4000).contains(&stride)
        || !(1..=16_384).contains(&cap)
        || !delta.is_multiple_of(stride)
        || delta / stride >= cap
    {
        return None;
    }
    Some((delta / stride) as u32)
}

/// A ped in the game's pool, and the checked functions that dress one.
struct Live {
    funcs: [usize; 10],
    ped: usize,
    handle: u32,
    model: u64,
    kind: u32,
}

/// # Safety
/// On the title script thread, for a handle of this tick.
unsafe fn live(image: usize, player: [u64; 2]) -> Option<Live> {
    if !crate::modaddr::resolving() || player == [0; 2] || [POOL, COLLECTIONS, REMOVE].iter().any(|&addr| image + addr == 0) {
        return None;
    }
    let funcs = HELPERS.map(|(key, _)| image + key);
    for (ptr, (key, sig)) in funcs.into_iter().zip(HELPERS) {
        if ptr == 0 || read(ptr, sig.len()).as_deref() != Some(sig) {
            tracing::warn!("home wardrobe: visual helper {key:#x} unavailable");
            return None;
        }
    }
    #[repr(align(16))]
    struct Player([u64; 2]);
    // SAFETY: validated signature, aligned copy of this tick's live handle.
    let resolve: unsafe extern "win64" fn(*const [u64; 2]) -> usize =
        unsafe { std::mem::transmute(funcs[0]) };
    let ped = unsafe { resolve(&Player(player).0) };
    let pool = read(pointer(image + POOL)?, 0x38)?;
    let base = usize::from_le_bytes(word(&pool, 0)?);
    let stride = u32::from_le_bytes(word(&pool, 8)?) as usize;
    let capacity = u32::from_le_bytes(word(&pool, 12)?) as usize;
    let flags = usize::from_le_bytes(word(&pool, 0x28)?);
    if !(0x1_0000..(1usize << 47)).contains(&base)
        || !(0x1_0000..(1usize << 47)).contains(&flags)
        || u32::from_le_bytes(word(&pool, 0x30)?) != MASK
    {
        return None;
    }
    let index = slot(base, stride, capacity, ped)?;
    let state = u32::from_le_bytes(word(&read(flags + 4 * index as usize, 4)?, 0)?);
    if state & MASK != MASK || read(ped + 0x30, 1)? != [3] {
        return None;
    }
    let mi = pointer(ped + 0x20)?;
    let model = u64::from_le_bytes(word(&read(mi + 0x60, 8)?, 0)?);
    let kind = u32::from_le_bytes(word(&read(mi + 0x264, 4)?, 0)?);
    Some(Live { funcs, ped, handle: (state & !MASK) | index, model, kind })
}

type New = unsafe extern "win64" fn(*mut u32, *mut u8, u8) -> u64;
type Attach = unsafe extern "win64" fn(usize, u32) -> u8;
type Free = unsafe extern "win64" fn(*const u32);
type Submit = unsafe extern "win64" fn(u32, u8, *const Callback, *const Callback) -> u8;
type Fill = unsafe extern "win64" fn(u32, usize, *const u32, u64, u64, u32) -> u64;

/// What has to come off `now` and go on for `want`. The second word of a new
/// piece is the one of the game's file only if it is what the pieces he has
/// of `want` already say there; else 0, as the wardrobe has it.
fn change(now: &[Pair], want: &[Pair]) -> (Vec<u32>, Vec<Pair>) {
    let both: Vec<(u32, u32)> = want.iter().filter_map(|w| now.iter().find(|n| n[0] == w[0]).map(|n| (n[1], w[1]))).collect();
    let same = !both.is_empty() && both.iter().all(|(a, b)| a == b);
    let off = ids(now).into_iter().filter(|&id| id != 0 && !want.iter().any(|w| w[0] == id)).collect();
    let on = want.iter().filter(|w| !now.iter().any(|n| n[0] == w[0])).map(|w| [w[0], if same { w[1] } else { 0 }]).collect();
    (off, on)
}

/// How many of `want` are among `now`.
fn has(now: &[Pair], want: &[Pair]) -> usize {
    want.iter().filter(|w| now.iter().any(|n| n[0] == w[0])).count()
}

/// Dresses a ped of ours in other pieces of its own model's wardrobe, `head`
/// among them. Asked for; it shows a moment later. False: nothing was changed.
///
/// # Safety
/// On the title script thread; `ped` alive and made by the mod.
pub(super) unsafe fn dress(image: usize, ped: [u64; 2], want: &[Pair], head: u32) -> bool {
    // SAFETY: `live` checked the functions on this build; the look is a copy
    // of the ped's own, and the title's once the request takes it.
    unsafe {
        let Some(l) = live(image, ped) else { return false };
        let [_, new, attach, fill, submit, done, copy_done, abort, copy_abort, drop_ctx] = l.funcs;
        let allocate: New = std::mem::transmute(new);
        let copy: Attach = std::mem::transmute(attach);
        let insert: Fill = std::mem::transmute(fill);
        let request: Submit = std::mem::transmute(submit);
        let free: Free = std::mem::transmute(abort);
        let (mut look, mut created) = (u32::MAX, 0u8);
        allocate(&mut look, &mut created, 2);
        if look as u16 == u16::MAX {
            return false;
        }
        let before = if copy(l.ped, look) == 0 { None } else { pieces(image, look) };
        let Some(before) = before.filter(|b| !b.is_empty()) else {
            free(&look);
            return false;
        };
        let (off, on) = change(&before, want);
        tracing::info!("looks: model {:016x} wears {before:08x?}; off {off:08x?} on {on:08x?}", l.model);
        for old in off {
            call(image + REMOVE, &[u64::from(look), u64::from(old)]);
        }
        for pair in &on {
            insert(look, l.ped, pair.as_ptr(), 0, 0, 0);
        }
        let after = pieces(image, look).unwrap_or_default();
        let n = has(&after, want);
        tracing::info!("looks: {n} of {} pieces are in: {after:08x?}", want.len());
        // (Without the head or much else: rather as the game made them.)
        if !after.iter().any(|p| p[0] == head) || n * 10 < want.len() * 8 {
            free(&look);
            return false;
        }
        let data = [l.handle, look, 0, 0, 0];
        let success = Callback { context: data.as_ptr(), invoke: done, copy: copy_done, destroy: drop_ctx };
        let failure = Callback { context: &look, invoke: abort, copy: copy_abort, destroy: drop_ctx };
        if request(look, 1, &success, &failure) == 0 {
            free(&look);
            return false;
        }
        true
    }
}

/// How many of `want` a ped has on, and whether `head` is among them.
///
/// # Safety
/// As `worn_by`.
pub(super) unsafe fn wears(image: usize, ped: [u64; 2], want: &[Pair], head: u32) -> Option<(usize, bool)> {
    // SAFETY: by contract.
    let now: Vec<Pair> = unsafe { worn_by(image, ped) }?.into_iter().map(|id| [id, 0]).collect();
    Some((has(&now, want), now.iter().any(|p| p[0] == head)))
}

// Context copies are made by the title before the request returns. There
// are no DLL callbacks and no pointers retained by our menu between ticks.
#[repr(C)]
struct Callback {
    context: *const u32,
    invoke: usize,
    copy: usize,
    destroy: usize,
}
const _: () = assert!(size_of::<Callback>() == 32);

// The existing shirt can be part of a story character's look even
// without a worn inventory GUID. Inspect the temporary outfit, which is
// game owned, and let the game remove only another known ordinary top.
// Layout per VISE read_collection_pairs. No pool pointer escapes this tick.
fn pieces(image: usize, look: u32) -> Option<Vec<Pair>> {
    let pool = image + COLLECTIONS;
    let cap = u32::from_le_bytes(word(&read(pool + 4, 4)?, 0)?);
    let index = look & 0xffff;
    if cap > 4096 || index >= cap {
        return None;
    }
    let entry = read(pool + 8 + index as usize * 0x80, 0x80)?;
    if u16::from_le_bytes(word(&entry, 0x78)?) != (look >> 16) as u16 || entry[0x7b] != 1 {
        return None;
    }
    let count = u32::from_le_bytes(word(&entry, 0x4c)?) as usize;
    let ptr = usize::from_le_bytes(word(&entry, 0x50)?);
    if count == 0 {
        return Some(Vec::new());
    }
    if count > 64 || !(0x1_0000..(1usize << 47)).contains(&ptr) {
        return None;
    }
    read(ptr, count * 8)?
        .chunks_exact(8)
        .map(|pair| Some([u32::from_le_bytes(word(pair, 0)?), u32::from_le_bytes(word(pair, 4)?)]))
        .collect()
}

/// Every piece a ped has on, through a collection of our own given back at
/// once. None if it does not read.
///
/// # Safety
/// As `call`, on a script thread; `ped` alive.
pub(super) unsafe fn worn_by(image: usize, ped: [u64; 2]) -> Option<Vec<u32>> {
    // SAFETY: by contract.
    unsafe { pairs_of(image, ped) }.map(|l| ids(&l))
}

/// The same with each one's second word.
///
/// # Safety
/// As `worn_by`.
pub(super) unsafe fn pairs_of(image: usize, ped: [u64; 2]) -> Option<Vec<Pair>> {
    /// _REQUEST_OUTFIT_COLLECTION (), _COPY_PED_OUTFIT_TO_COLLECTION (ped 2,
    /// collection), _RELEASE_OUTFIT_COLLECTION (collection).
    const NEW: Addr = Addr(0x3e8_f4a0);
    const COPY: Addr = Addr(0x3e8_3710);
    const FREE: Addr = Addr(0x3e8_ee50);
    if [NEW, COPY, FREE, COLLECTIONS].iter().any(|a| image + *a == 0) {
        return None;
    }
    // SAFETY: by contract.
    unsafe {
        let look = call(image + NEW, &[])[0] as u32;
        if look as u16 == u16::MAX {
            return None;
        }
        let ok = call(image + COPY, &[ped[0], ped[1], u64::from(look)])[0] & 0xff != 0;
        let found = if ok { pieces(image, look) } else { None };
        call(image + FREE, &[u64::from(look)]);
        found.filter(|l| !l.is_empty())
    }
}

/// One entry of an outfit: the item and its second word (kept as read).
pub(super) type Pair = [u32; 2];

fn ids(look: &[Pair]) -> Vec<u32> {
    look.iter().map(|p| p[0]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn somebody_is_dressed_as_in_the_picture() {
        let now = [[1, 7], [2, 7], [3, 7], [0, 0]];
        // The words agree on what both have: taken from the file.
        assert_eq!(change(&now, &[[1, 7], [5, 9]]), (vec![2, 3], vec![[5, 9]]));
        // They do not, or there is nothing to go by: 0.
        assert_eq!(change(&now, &[[1, 8], [5, 9]]).1, [[5, 0]]);
        assert_eq!(change(&now, &[[5, 9]]), (vec![1, 2, 3], vec![[5, 0]]));
        assert_eq!(has(&now, &[[1, 0], [5, 0], [3, 0]]), 2);
    }

    #[test]
    fn only_complete_ped_slots_inside_the_live_pool() {
        assert_eq!(slot(0x10000, 256, 600, 0x10100), Some(1));
        assert_eq!(slot(0x10000, 0, 600, 0x10100), None);
        assert_eq!(slot(0x10000, 256, 600, 0x10101), None);
        assert_eq!(slot(0x10000, 256, 600, 0xffff), None);
        assert_eq!(slot(0x10000, 256, 600, 0x10000 + 600 * 256), None);
    }

}
