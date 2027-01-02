//! The drop-off garage takes the whole stash: everything in the bags the
//! player wears, the game's own loot too (jewelry, marked bills, any drug),
//! and the bags themselves, for what the loot is worth (the owner's request
//! of 2026-12-23).
//!
//! There are many kinds of Stash Bag: what counts is the slot it is worn in
//! and the slot its loot lies in, not the bag's item (as the MIT mods "Merge
//! Da Bags" by NaveeleaL and Kerosene by ACDevkit do it; the loot's names are
//! from their lists).

use crate::modaddr::Addr;
use crate::shop::{Item, call, children, get_item};
use crate::shopnames::{read_u32, read_u64};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

const CHARACTER: u32 = 0x4f31_c2d3;
/// A bag's slot in the character's bag holder, and its loot's slot.
const WORN_SLOT: u32 = 0x2a0d_e6f6;
const LOOT_SLOT: u32 = 0xe2f1_7c38;
const FIND_GUID: Addr = Addr(0x3e8_a200);
/// _GET_CARRIABLE_ENTITY_LIST_FROM_PED (ped 2, carry type, slot) -> a script
/// array (count u32 at +0x8, stride at +0x10, elements from +0x28);
/// _DELETE_CARRIABLE and DELETE_OBJECT (the address of the handle).
const CARRIED_LIST: Addr = Addr(0x3c0_8e50);
const DELETE_CARRIABLE: Addr = Addr(0x3c0_6f40);
const DELETE_OBJECT: Addr = Addr(0x4c1_2de0);
const DOES_EXIST: Addr = Addr(0x3c0_7510);
/// Where a Stash Bag hangs on a character.
pub(crate) const ON_BACK: u32 = crate::shop::joaat(b"human_duffle_back");

/// (item, name, price): the game keeps no price in an item's records (looked
/// for in all of them, 2026-12-23). Pills, cocaine and the jewelry as the
/// owner's map adds them up; three of the marked bills from Merge Da Bags'
/// notes; the rest set to go with them.
const PRICES: [(u32, &str, i64); 24] = [
    (0x8f9d_8cfa, "Pills", 790),
    (0xe60d_02f5, "Cocaine", 1200),
    (0xc406_8de5, "Half Brick Cocaine", 600),
    (0xd298_fd10, "Skimmed Brick of Cocaine", 500),
    (0xbefb_879f, "Weed", 500),
    (0x2344_ad8c, "Purple Dank", 500),
    (0xed5f_ee9f, "Ecstasy", 600),
    (0xb090_43fb, "Cannabis Vape Oil", 500),
    (0x446b_2ffd, "Crystal", 700),
    (0xf7e3_4c21, "Molly", 600),
    (0x849e_fa14, "Shrooms", 500),
    (0x1447_376b, "Acid", 500),
    (0xb86e_6a13, "Anabolics", 500),
    (0x961e_de90, "Jewelry", 120),
    (0xc7e5_9bac, "Jewelry", 1050),
    (0xf0c2_1b48, "Precious Jewelry", 160),
    (0x8f07_f1c7, "Imitation Jewelry", 60),
    (0xb705_af17, "Gems", 800),
    (0xb6fb_86ed, "Gold", 1500),
    (0x0e75_d177, "Marked Bills", 500),
    (0x20b8_75fc, "Marked Bills", 500),
    (0x38aa_25df, "Marked Bills", 1800),
    (0x4d39_4efd, "Marked Bills", 360),
    (0xfaef_2a6a, "Marked Bills", 180),
];
/// Loot no list names.
const OTHER: i64 = 250;

fn unit(id: u32) -> i64 {
    PRICES.iter().find(|r| r.0 == id).map_or(OTHER, |r| r.2)
}

/// What he gets for one: never less than the phone says for what his own
/// operations make. (The list alone paid $500 for the vape oil the phone puts
/// at $2,000 and Premium product did nothing, 2026-12-23.)
pub(crate) fn pays(id: u32) -> i64 {
    unit(id).max(crate::shopempire::fetches(id).unwrap_or(0))
}

fn name(id: u32) -> String {
    PRICES.iter().find(|r| r.0 == id).map_or_else(|| format!("{id:08x}"), |r| r.1.to_owned())
}

/// The bags the player wears, any kind.
///
/// # Safety
/// On the hook's script thread.
pub(crate) unsafe fn worn(image: usize, inventory: u32) -> Vec<Item> {
    // SAFETY: by contract.
    unsafe {
        let bags_of = |who: [u32; 4]| -> Vec<Item> {
            children(image, inventory, who)
                .into_iter()
                .filter(|c| c.id == crate::shopmoney::BAG_HOLDER)
                .flat_map(|h| children(image, inventory, h.guid))
                .filter(|b| b.slot == WORN_SLOT)
                .collect()
        };
        if let Some(me) = crate::shopbag::current_character(image, inventory) {
            return bags_of(me);
        }
        // Not told by the wallet: the one of the two who wears a bag, if only
        // one does.
        let mut found: Vec<Vec<Item>> = Vec::new();
        for slot in [0xd07c_7f8du64, 0xdea7_1bfa] {
            let mut key = [0u32; 16];
            let mut res = [0u32; 64];
            let ok = call(image + FIND_GUID, &[u64::from(inventory), key.as_mut_ptr() as u64, u64::from(CHARACTER), slot, res.as_mut_ptr() as u64]);
            if ok[0] & 0xff != 0 && res[0] == 0x8000_0000 {
                let b = bags_of([res[0], res[1], res[2], res[3]]);
                if !b.is_empty() {
                    found.push(b);
                }
            }
        }
        if found.len() == 1 { found.remove(0) } else { Vec::new() }
    }
}

/// Whether he has a Stash Bag on him, any kind.
///
/// # Safety
/// As `worn`.
pub(crate) unsafe fn has_bag(image: usize, inventory: u32) -> bool {
    // SAFETY: by contract.
    unsafe { crate::shopbag::carried(image, inventory, crate::shopmoney::STASH_BAG) > 0 || !worn(image, inventory).is_empty() }
}

unsafe fn loot_of(image: usize, inventory: u32, bags: &[Item]) -> Vec<Item> {
    // SAFETY: by the callers' contract.
    bags.iter().flat_map(|b| unsafe { children(image, inventory, b.guid) }).filter(|l| l.slot == LOOT_SLOT && l.count > 0).collect()
}

fn value(loot: &[Item]) -> i64 {
    loot.iter().map(|l| l.count * pays(l.id)).sum()
}

/// What the stash on him and the bag of a job (shopcargo.rs) are worth; none if
/// there is neither.
///
/// # Safety
/// As `worn`.
pub(crate) unsafe fn worth(image: usize, inventory: u32) -> Option<i64> {
    // SAFETY: by contract.
    unsafe {
        let v = value(&loot_of(image, inventory, &worn(image, inventory))) + crate::shopcargo::worth();
        (v > 0).then_some(v)
    }
}

/// The stash on him told in the log when it changes, every 15 s at most.
///
/// # Safety
/// As `worn`.
pub(crate) unsafe fn tell(image: usize, inventory: u32, now: u64) {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    static TOLD: Mutex<String> = Mutex::new(String::new());
    if now < NEXT.load(Ordering::Relaxed) {
        return;
    }
    NEXT.store(now + 15_000, Ordering::Relaxed);
    // SAFETY: by contract.
    let text = unsafe {
        let bags = worn(image, inventory);
        let loot = loot_of(image, inventory, &bags);
        let total: i64 = loot.iter().map(|l| l.count * pays(l.id)).sum();
        format!(
            "bags on him {:08x?}; in them [{}]; worth ${total}",
            bags.iter().map(|b| b.id).collect::<Vec<_>>(),
            loot.iter().map(|l| format!("{} x {} {:08x}", l.count, name(l.id), l.id)).collect::<Vec<_>>().join(", ")
        )
    };
    let mut told = TOLD.lock().unwrap_or_else(|e| e.into_inner());
    if *told != text {
        tracing::info!("fence: {text}");
        *told = text;
    }
}

/// The whole stash leaving him: one remove request after another, then the
/// emptied bags.
struct Drop {
    id: u64,
    me: [u64; 2],
    /// The bags' own objects, on his back: the item gone, the object stays
    /// there, empty, for him to put down and find marked (2026-12-23).
    seen: Vec<[u64; 2]>,
    inventory: u32,
    bags: Vec<Item>,
    left: Vec<Item>,
    /// The loot (or bag) the open request takes.
    out: Option<(Item, u64, Instant)>,
    paid: i64,
}
static DROP: Mutex<Option<Drop>> = Mutex::new(None);
static ENDED: Mutex<Vec<(u64, i64)>> = Mutex::new(Vec::new());
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// What hangs on his back.
///
/// # Safety
/// As `worn`.
pub(crate) unsafe fn on_back(image: usize, me: [u64; 2]) -> Vec<[u64; 2]> {
    // SAFETY: by contract.
    unsafe { hung(image, me, ON_BACK) }
}

/// The same at another of his places.
///
/// # Safety
/// As `worn`.
pub(crate) unsafe fn hung(image: usize, me: [u64; 2], place: u32) -> Vec<[u64; 2]> {
    let mut out: Vec<[u64; 2]> = Vec::new();
    for kind in 0..8u64 {
        // SAFETY: by contract; the native reads.
        let list = unsafe { call(image + CARRIED_LIST, &[me[0], me[1], kind, u64::from(place)]) }[0] as usize;
        let (Some(n), Some(stride)) = (read_u32(list + 8), read_u32(list + 0x10)) else { continue };
        if n > 6 || stride != 16 {
            continue;
        }
        for i in 0..n as usize {
            if let (Some(a), Some(b)) = (read_u64(list + 0x28 + i * 16), read_u64(list + 0x30 + i * 16)) {
                let h = [a, b];
                // SAFETY: as above.
                if h != me && !out.contains(&h) && unsafe { call(image + DOES_EXIST, &[a, b]) }[0] & 0xff != 0 {
                    out.push(h);
                }
            }
        }
    }
    out
}

/// Takes the bags' objects out of the world.
///
/// # Safety
/// As `worn`.
unsafe fn take_objects(image: usize, id: u64, seen: &[[u64; 2]]) {
    for &h in seen {
        // SAFETY: by contract; each native gets the address of its own copy.
        unsafe {
            let there = |h: [u64; 2]| call(image + DOES_EXIST, &[h[0], h[1]])[0] & 0xff != 0;
            let mut a = h;
            call(image + DELETE_CARRIABLE, &[a.as_mut_ptr() as u64]);
            let first = there(h);
            if first {
                let mut b = h;
                call(image + DELETE_OBJECT, &[b.as_mut_ptr() as u64]);
            }
            tracing::info!("fence: #{id}: the bag's object {:x?} deleted; still there: {first}, then {}", h, there(h));
        }
    }
}

/// Takes everything he wears in bags, and the bags. (Ticket, what it is
/// worth.)
///
/// # Safety
/// As `worn`.
pub(crate) unsafe fn start(image: usize, me: [u64; 2], inventory: u32) -> Result<(u64, i64), String> {
    let mut drop = DROP.lock().unwrap_or_else(|e| e.into_inner());
    // SAFETY: by contract.
    if drop.is_some() || crate::shopbag::busy() || !unsafe { crate::shopmoney::raw_ready(image) } {
        return Err("The game is busy. Try again in a moment.".into());
    }
    // SAFETY: by contract.
    unsafe {
        let bags = worn(image, inventory);
        let left = loot_of(image, inventory, &bags);
        let worth = value(&left) + crate::shopcargo::worth();
        if worth <= 0 {
            return Err("There is nothing in your bag.".into());
        }
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let seen = on_back(image, me);
        tracing::info!("fence: #{id}: {} kinds of loot in {} bags, ${worth}; on his back {seen:x?}", left.len(), bags.len());
        // (The job's bag is the mod's own: sold at once.)
        let paid = crate::shopcargo::take();
        *drop = Some(Drop { id, me, seen, inventory, bags, left, out: None, paid });
        Ok((id, worth))
    }
}

/// What ticket `id` brought, once all of it is gone.
pub(crate) fn take(id: u64) -> Option<i64> {
    let mut d = ENDED.lock().unwrap_or_else(|e| e.into_inner());
    let i = d.iter().position(|x| x.0 == id)?;
    Some(d.remove(i).1)
}

/// On every call of the shop's hook.
///
/// # Safety
/// As `worn`.
pub(crate) unsafe fn tick(image: usize) {
    let Ok(mut guard) = DROP.try_lock() else { return };
    let Some(d) = guard.as_mut() else { return };
    // SAFETY: by contract, throughout.
    unsafe {
        let inv = d.inventory;
        if let Some((what, request, since)) = d.out {
            let end = crate::shopmoney::request_end(image, inv, request);
            if matches!(end, Some((st, _)) if st != 5 && st != 6) && since.elapsed().as_secs() < 10 {
                return;
            }
            d.out = None;
            // Paid for what is gone, never for what was asked.
            let still = get_item(image, inv, what.guid).filter(|i| i.id == what.id).map_or(0, |i| i.count.max(0));
            let gone = (what.count - still).max(0);
            let bag = what.slot == WORN_SLOT;
            if !bag {
                d.paid += gone * pays(what.id);
            }
            tracing::info!("fence: #{}: {} {:08x}: {gone} of {} taken (state {end:x?})", d.id, if bag { "the bag".to_owned() } else { name(what.id) }, what.id, what.count);
        }
        let next = d.left.pop().or_else(|| {
            // The emptied bags last (the game may have taken them itself); one
            // with something still in it stays his.
            loop {
                let b = d.bags.pop()?;
                if let Some(b) = get_item(image, inv, b.guid).filter(|i| i.id == b.id)
                    && children(image, inv, b.guid).is_empty()
                {
                    return Some(b);
                }
            }
        });
        if let Some(what) = next {
            let r = call(image + crate::shop::REMOVE_REQUEST, &[u64::from(inv), crate::shop::remove_struct(what.id, what.guid, what.count.max(1), crate::shopbag::SOLD) as u64])[0] & 0xffff_ffff;
            if r == 0 {
                tracing::warn!("fence: #{}: the game took no request for {:08x}", d.id, what.id);
            } else {
                d.out = Some((what, r, Instant::now()));
            }
            return;
        }
        // (Only with the bags' items gone: an object whose item stayed is his.)
        if worn(image, inv).is_empty() {
            if d.seen.is_empty() {
                d.seen = on_back(image, d.me);
            }
            take_objects(image, d.id, &d.seen);
        }
        tracing::info!("fence: #{} ended: ${}", d.id, d.paid);
        ENDED.lock().unwrap_or_else(|e| e.into_inner()).push((d.id, d.paid));
        *guard = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_loot_has_a_price_and_the_empires_products_a_name() {
        assert!(PRICES.iter().all(|r| r.2 > 0 && r.2 <= 10_000));
        assert!(unit(0x1234) > 0);
        // The owner's bag: 12 jewelry, 8 precious, 4 imitation read $2,960.
        assert_eq!(12 * unit(0x961e_de90) + 8 * unit(0xf0c2_1b48) + 4 * unit(0x8f07_f1c7), 2_960);
        for id in crate::shopbag::PRODUCT_ITEMS {
            assert!(PRICES.iter().any(|r| r.0 == id), "{id:08x}");
        }
    }
}
