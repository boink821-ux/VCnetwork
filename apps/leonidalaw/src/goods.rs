//! The drugs he carries: what there is, and taking them.

use crate::link;
use crate::modaddr::Addr;
use crate::shop::{REMOVE_REQUEST, call, children, get_item, items_with, remove_struct};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const COUNT_WITH_ITEMID: Addr = Addr(0x3e8_a820);
/// "sold": a kind the remove request takes.
const SOLD: u32 = 0x644a_fcbe;
/// The game's own drugs, as VC Network knows them.
const DRUGS: [u32; 9] = [
    0x8f9d_8cfa, // Pills
    0xbefb_879f, // Weed
    0xc406_8de5, // Half Brick Cocaine
    0xed5f_ee9f, // Ecstasy
    0xe60d_02f5, // Cocaine
    0xb090_43fb, // Cannabis Vape Oil
    0xd298_fd10, // Skimmed Brick of Cocaine
    0x446b_2ffd, // Crystal
    0x1447_376b, // Acid
];

/// What is taken from him when he is caught: `others`, or by itself every drug (VC
/// Network takes its own empire's).
pub(crate) fn lost(others: &'static [u32]) -> Vec<u32> {
    if link::there() { others.to_vec() } else { DRUGS.iter().chain(others).copied().collect() }
}

/// How many of `item` he carries, as the game counts it.
///
/// # Safety
/// On a script thread, inside a native call; the inventory is his.
pub(crate) unsafe fn carried(image: usize, inventory: u32, item: u32) -> i64 {
    // SAFETY: by contract; it reads.
    unsafe { call(image + COUNT_WITH_ITEMID, &[u64::from(inventory), u64::from(item), 0])[0] as i64 }
}

/// What a cop finds: in the car he sits in, his bag, or on him.
///
/// # Safety
/// As [`carried`].
pub(crate) unsafe fn found(image: usize, car: [u64; 2], inventory: u32, others: &[u32]) -> Option<&'static str> {
    if let Some(h) = link::host() {
        return *link::abi::FOUND.get((h.goods)(car[0], car[1], inventory) as usize)?;
    }
    // SAFETY: by contract.
    DRUGS.iter().chain(others).any(|&i| unsafe { carried(image, inventory, i) } > 0).then_some("on him")
}

struct Job {
    id: u64,
    image: usize,
    inventory: u32,
    item: u32,
    had: i64,
    asked: Instant,
}

static JOB: Mutex<Option<Job>> = Mutex::new(None);

/// Takes `n` of `item` off him; the number for [`taken`].
///
/// # Safety
/// As [`carried`].
pub(crate) unsafe fn take(image: usize, inventory: u32, item: u32, n: u32) -> Option<u64> {
    if let Some(h) = link::host() {
        return Some((h.seize)(inventory, item, n)).filter(|&t| t != 0);
    }
    // SAFETY: by contract, throughout.
    unsafe {
        let had = carried(image, inventory, item);
        let mut stacks = Vec::new();
        if let Some(me) = crate::shoprooms::character(image, inventory) {
            items_with(image, inventory, me, 5, item, &mut stacks);
        } else if let Some(all) = crate::shop::top(image, inventory) {
            // (No cash on him to know him by: only when all there is is on him.)
            items_with(image, inventory, all, 9, item, &mut stacks);
            if stacks.iter().map(|s| s.count).sum::<i64>() != had {
                stacks.clear();
            }
        }
        let mut left = i64::from(n);
        for s in stacks {
            let now = s.count.min(left);
            if now > 0 && call(image + REMOVE_REQUEST, &[u64::from(inventory), remove_struct(s.id, s.guid, now, SOLD) as u64])[0] & 0xffff_ffff != 0 {
                left -= now;
            }
        }
        let mut job = JOB.lock().unwrap_or_else(|e| e.into_inner());
        let id = job.as_ref().map_or(1, |j| j.id + 1);
        *job = Some(Job { id, image, inventory, item, had, asked: Instant::now() });
        Some(id)
    }
}

/// How many went, once that is over.
pub(crate) fn taken(ticket: u64) -> Option<i64> {
    if let Some(h) = link::host() {
        let mut took = 0;
        return ((h.seized)(ticket, &mut took) != 0).then_some(took);
    }
    let job = JOB.lock().unwrap_or_else(|e| e.into_inner());
    let Some(j) = job.as_ref().filter(|j| j.id == ticket) else { return Some(0) };
    // SAFETY: asked from where `take` was.
    let went = j.had - unsafe { carried(j.image, j.inventory, j.item) };
    (went >= j.had || j.asked.elapsed() > Duration::from_secs(3)).then_some(went)
}
