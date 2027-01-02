//! The empire's carried stock as the game's own drug items in the
//! character's Stash Bag (the owner's request of 2026-12-11: "When you pick
//! up drugs it should go into bags you carry like the real game does").
//!
//! Where the game keeps them [M runs 129-130]: a drug item's default
//! placement (property 0xe4df46d5) is the current character's item, slot
//! 5e21b84f (a holder item add53a2d every character has), slot 2a0de6f6 (a
//! bag: the "Stash Bag" 8c703474 fits there) and the bag's slot e2f17c38.
//! An add naming no destination with that placement key puts the items there
//! as the game itself would, up to the game's carry maximum of 99 per kind
//! (definition +0x40), and the game counts them as carried
//! (COUNT_WITH_ITEMID): its map screen shows their value as a third money
//! line with a bag icon (run 130, $7,550 for 5 Pills and 3 Cocaine).
//!
//! A load: a Stash Bag first if the character has none, then the product's
//! items; what the game accepted is what the count rose by. A sale: the
//! remove request (handler 0x3e8b8b0, kind "sold") on the product's stacks;
//! what was removed is what the count fell by. The items are free to add:
//! shopmoney lends them our free cost record (their own only cost is cash).

use crate::modaddr::Addr;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use crate::shop::{Item, call};

const COUNT_WITH_ITEMID: Addr = Addr(0x3e8_a820);
/// "sold" [hash; research 2026-12-11]: a kind the remove request takes.
pub(crate) const SOLD: u32 = 0x644a_fcbe;

/// The game's item for each operation's product, in the order of
/// shopempire's OPS (whose product names follow these items). Each carries
/// 99 at most (run 122).
pub(crate) const PRODUCT_ITEMS: [u32; crate::shopempire::OPS.len()] = [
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
/// The most of one kind a character carries [M run 122: definition +0x40].
pub(crate) const CARRY_MOST: u32 = 99;

/// How many of `item` the player carries, as the game counts it.
///
/// # Safety
/// On the hook's script thread.
pub(crate) unsafe fn carried(image: usize, inventory: u32, item: u32) -> i64 {
    // SAFETY: by contract; the native reads.
    unsafe { call(image + COUNT_WITH_ITEMID, &[u64::from(inventory), u64::from(item), 0])[0] as i64 }
}

/// How a bag job ended.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Done {
    /// Units the game took into the bag (a load) or out of it (a sale).
    pub(crate) moved: u32,
    /// The bag was given in this job.
    pub(crate) new_bag: bool,
    /// His own Stash Bag was found away from him (a vehicle's trunk) and
    /// moved back in this job, in place of a new one.
    pub(crate) fetched: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Start,
    BagAsked,
    /// His Stash Bag found in a vehicle, moved back to him.
    BagFetched,
    ItemsAsked,
}

enum Kind {
    Load { item: u32, units: u32, phase: Phase },
    /// `had`: how many he carried when the last request went out.
    Sell { item: u32, units: u32, had: Option<i64> },
    /// The player's Stash Bag found away from him after a load (run 133: the
    /// game moved it into item d9f82267, slot 334bdc73), moved back to his
    /// bag holder by the game's own move request.
    Fetch { bag: [u32; 4], to: [u32; 4], item: u32, sent: bool },
}

struct Job {
    id: u64,
    inventory: u32,
    kind: Kind,
    before: i64,
    request: Option<u64>,
    since: Instant,
    new_bag: bool,
    fetched: bool,
}

static JOB: Mutex<Option<Job>> = Mutex::new(None);
static DONE: Mutex<Vec<(u64, Done)>> = Mutex::new(Vec::new());
static NEXT: AtomicU64 = AtomicU64::new(1);

/// Asks the game to put `units` of `item` in the player's bag. The ticket.
///
/// # Safety
/// As `carried`.
/// (`units` 0: only the Stash Bag, if he has none.)
pub(crate) unsafe fn load(image: usize, inventory: u32, item: u32, units: u32) -> Result<u64, String> {
    // SAFETY: by contract.
    unsafe { begin(image, inventory, Kind::Load { item, units: units.min(CARRY_MOST), phase: Phase::Start }) }
}

/// Asks the game to take `units` of `item` out of the player's bag. The
/// ticket.
///
/// # Safety
/// As `carried`.
pub(crate) unsafe fn sell(image: usize, inventory: u32, item: u32, units: u32) -> Result<u64, String> {
    // SAFETY: by contract.
    unsafe { begin(image, inventory, Kind::Sell { item, units, had: None }) }
}

unsafe fn begin(image: usize, inventory: u32, kind: Kind) -> Result<u64, String> {
    let mut job = JOB.lock().unwrap_or_else(|e| e.into_inner());
    if job.is_some() {
        return Err("Another load or sale is in progress. Try again in a moment.".into());
    }
    // SAFETY: by contract.
    unsafe {
        if !crate::shopmoney::raw_ready(image) {
            return Err("The game is not ready yet. Try again in a moment.".into());
        }
        let item = match kind {
            Kind::Load { item, .. } | Kind::Sell { item, .. } | Kind::Fetch { item, .. } => item,
        };
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        *job = Some(Job { id, inventory, kind, before: carried(image, inventory, item), request: None, since: Instant::now(), new_bag: false, fetched: false });
        Ok(id)
    }
}

/// The current character's item (4f31c2d3): the wallet's holder's parent
/// [M run 129: the wallet path is character c83ae766 / 7b78a969 58dd14da /
/// ed7f9a66 f8248dc6].
///
/// # Safety
/// As `carried`.
pub(crate) unsafe fn current_character(image: usize, inventory: u32) -> Option<[u32; 4]> {
    // SAFETY: by contract.
    unsafe {
        let pocket = carried(image, inventory, crate::shopmoney::CASH);
        let all = crate::shopmoney::stacks(image, inventory);
        let w = all.iter().find(|c| c.count == pocket)?;
        let wallet = crate::shop::get_item(image, inventory, w.parent)?;
        let holder = crate::shop::get_item(image, inventory, wallet.parent)?;
        let ch = crate::shop::get_item(image, inventory, holder.parent)?;
        (ch.id == 0x4f31_c2d3).then_some(ch.guid)
    }
}

/// A Stash Bag holding `item` (none: any) that is not on the player (the game
/// moves it off him at a load, run 133), and his bag holder to put it back in.
/// The bag counts as his still when another duffle took its place on his back
/// (the owner's log, 2026-12-29: goods put away, and no new ones went in), so
/// what is asked is whether he wears one.
///
/// # Safety
/// As `carried`.
pub(crate) unsafe fn bag_away(image: usize, inventory: u32, item: Option<u32>) -> Option<([u32; 4], [u32; 4])> {
    // SAFETY: by contract.
    unsafe {
        if !crate::shopfence::worn(image, inventory).is_empty() {
            return None;
        }
        let ch = current_character(image, inventory)?;
        let holder = crate::shop::children(image, inventory, ch).into_iter().find(|c| c.id == crate::shopmoney::BAG_HOLDER)?;
        let bags = stacks_of(image, inventory, crate::shopmoney::STASH_BAG);
        let bag = bags.into_iter().find(|b| match item {
            Some(item) => crate::shop::children(image, inventory, b.guid).iter().any(|c| c.id == item && c.count > 0),
            // (One in the other character's holder is not his.)
            None => b.parent == holder.guid || crate::shop::get_item(image, inventory, b.parent).is_none_or(|p| p.id != crate::shopmoney::BAG_HOLDER),
        })?;
        tracing::info!("bag: his Stash Bag {:08x}:{:08x} is not worn: in item {:08x}, slot {:08x}, {} of it counted on him", bag.guid[2], bag.guid[3], crate::shop::get_item(image, inventory, bag.parent).map_or(0, |p| p.id), bag.slot, carried(image, inventory, crate::shopmoney::STASH_BAG));
        Some((bag.guid, holder.guid))
    }
}

/// Every Stash Bag in the inventory, garages and the vehicles in them
/// included (`stacks_of` leaves garages out; run 530 found no bag there while
/// the game still said "Your stash was lost" at a new one), each with the
/// chain of items it sits in (id, name, slot), innermost first. Slow (a
/// walk of the whole tree): for a hold, not for every tick.
///
/// # Safety
/// As `carried`.
pub(crate) unsafe fn stash_bags(image: usize, inventory: u32) -> Vec<(Item, Vec<String>)> {
    unsafe fn walk(image: usize, inventory: u32, guid: [u32; 4], depth: usize, seen: &mut usize, out: &mut Vec<Item>) {
        // SAFETY: by contract.
        for c in unsafe { crate::shop::children(image, inventory, guid) } {
            *seen += 1;
            if c.id == crate::shopmoney::STASH_BAG {
                out.push(c);
            } else if depth > 0 && *seen < 20_000 {
                // SAFETY: by contract.
                unsafe { walk(image, inventory, c.guid, depth - 1, seen, out) };
            }
        }
    }
    let mut bags = Vec::new();
    let mut seen = 0usize;
    // SAFETY: by contract.
    unsafe {
        let mut key = [0u32; 16];
        let mut res = [0u32; 64];
        let ok = call(image + Addr(0x3e8_a200), &[u64::from(inventory), key.as_mut_ptr() as u64, 0x48c5_8e62, 0xa121_2100, res.as_mut_ptr() as u64]);
        if ok[0] & 0xff == 0 || res[0] != 0x8000_0000 {
            return Vec::new();
        }
        walk(image, inventory, [res[0], res[1], res[2], res[3]], 8, &mut seen, &mut bags);
        let out = bags
            .into_iter()
            .map(|b| {
                let mut chain = Vec::new();
                let mut at = b.parent;
                for _ in 0..6 {
                    let Some(p) = crate::shop::get_item(image, inventory, at) else { break };
                    chain.push(format!("{:08x} {:?} slot {:08x}", p.id, crate::shopnames::item_name(image, p.id).0, p.slot));
                    at = p.parent;
                }
                (b, chain)
            })
            .collect::<Vec<_>>();
        tracing::info!("bag: {} items walked, {} Stash Bags: {:?}", seen, out.len(), out.iter().map(|(b, c)| format!("{:08x}:{:08x} slot {:08x} in {c:?}", b.guid[2], b.guid[3], b.slot)).collect::<Vec<_>>());
        out
    }
}

/// The bag on his back, among the children of his bag holder (the one in his
/// hand hangs there too, in another slot, and the game's own count leaves it
/// out): that slot.
const ON_HIS_BACK: u32 = 0x2a0d_e6f6;

/// Goods that are not on his back: the stack, the bag they lie in, and whether the
/// police have it.
pub(crate) struct Away {
    pub(crate) goods: Item,
    pub(crate) bag: [u32; 4],
    pub(crate) seized: bool,
}

/// Whether an item up the chain says that the police hold what is in it: their
/// containers by the game's own names, or one of their places.
fn police_has(id: u32) -> bool {
    use crate::shop::joaat;
    const HOLD: [u32; 4] = [joaat(b"garage_container_impound"), joaat(b"garage_container_impound_ambient"), joaat(b"property_storage_impound"), joaat(b"container_confiscated_items_impound")];
    HOLD.contains(&id) || crate::shop::removal::impound(id).is_some()
}

/// All of `items` that the player has anywhere but on his back: the bag in his
/// hand, garages and the police's
/// places included. (When he dies, and at some loads, the game has the police
/// take his Stash Bag: the owner, 2027-01-01, "my stash bag was impounded".)
/// Slow, as `stash_bags`.
///
/// # Safety
/// As `carried`.
pub(crate) unsafe fn away(image: usize, inventory: u32, items: &[u32]) -> Vec<Away> {
    struct Walk<'a> {
        image: usize,
        inventory: u32,
        holder: Option<[u32; 4]>,
        items: &'a [u32],
        seen: usize,
        out: Vec<(Away, String)>,
    }
    unsafe fn walk(w: &mut Walk, guid: [u32; 4], chain: &mut Vec<u32>) {
        // SAFETY: by contract.
        for c in unsafe { crate::shop::children(w.image, w.inventory, guid) } {
            w.seen += 1;
            if c.slot == ON_HIS_BACK && w.holder == Some(guid) {
                continue;
            }
            if w.items.contains(&c.id) && c.count > 0 {
                let seized = chain.iter().any(|&id| police_has(id));
                w.out.push((Away { goods: c, bag: guid, seized }, format!("{chain:08x?}")));
            } else if chain.len() < 9 && w.seen < 20_000 {
                chain.push(c.id);
                // SAFETY: by contract.
                unsafe { walk(w, c.guid, chain) };
                chain.pop();
            }
        }
    }
    // SAFETY: by contract.
    unsafe {
        let mut key = [0u32; 16];
        let mut res = [0u32; 64];
        let ok = call(image + Addr(0x3e8_a200), &[u64::from(inventory), key.as_mut_ptr() as u64, 0x48c5_8e62, 0xa121_2100, res.as_mut_ptr() as u64]);
        if ok[0] & 0xff == 0 || res[0] != 0x8000_0000 {
            return Vec::new();
        }
        let began = Instant::now();
        let mut w = Walk { image, inventory, holder: holder(image, inventory), items, seen: 0, out: Vec::new() };
        if w.holder.is_none() {
            return Vec::new();
        }
        walk(&mut w, [res[0], res[1], res[2], res[3]], &mut Vec::new());
        tracing::info!("bag: {} items walked in {} ms; of {items:08x?} not on his back: {:?}", w.seen, began.elapsed().as_millis(), w.out.iter().map(|(a, c)| format!("{} x {:08x}{} in {c}", a.goods.count, a.goods.id, if a.seized { ", the police have it," } else { "" })).collect::<Vec<_>>());
        w.out.into_iter().map(|x| x.0).collect()
    }
}

/// Asks the game to take `n` of what lies away from him. Whether it took it up.
///
/// # Safety
/// As `carried`.
pub(crate) unsafe fn remove_away(image: usize, inventory: u32, what: &Item, n: i64) -> bool {
    // SAFETY: by contract.
    unsafe { call(image + crate::shop::REMOVE_REQUEST, &[u64::from(inventory), crate::shop::remove_struct(what.id, what.guid, n, SOLD) as u64])[0] & 0xffff_ffff != 0 }
}

/// A Stash Bag of his that is not on him, empty or not (run 527: one left in
/// a car's trunk at a load; giving him a second one made the game say "Your
/// stash was lost and can't be recovered"), and his bag holder to put it
/// back in. A bag in a character's holder is not his (he carries none): it
/// is left alone.
///
/// # Safety
/// As `carried`.
unsafe fn bag_anywhere(image: usize, inventory: u32) -> Option<(Item, [u32; 4])> {
    // SAFETY: by contract.
    unsafe {
        if crate::shopfence::has_bag(image, inventory) {
            return None;
        }
        let ch = current_character(image, inventory)?;
        let holder = crate::shop::children(image, inventory, ch).into_iter().find(|c| c.id == crate::shopmoney::BAG_HOLDER)?;
        let bag = stash_bags(image, inventory)
            .into_iter()
            .map(|b| b.0)
            .find(|b| crate::shop::get_item(image, inventory, b.parent).is_none_or(|p| p.id != crate::shopmoney::BAG_HOLDER))?;
        Some((bag, holder.guid))
    }
}

/// The player's bag holder.
///
/// # Safety
/// As `carried`.
pub(crate) unsafe fn holder(image: usize, inventory: u32) -> Option<[u32; 4]> {
    // SAFETY: by contract.
    unsafe { crate::shop::children(image, inventory, current_character(image, inventory)?) }.into_iter().find(|c| c.id == crate::shopmoney::BAG_HOLDER).map(|c| c.guid)
}

/// Moves the player's Stash Bag `bag` back into his bag holder `to`. The
/// ticket; its outcome's `moved` is the carried count of `item` after.
///
/// # Safety
/// As `carried`.
pub(crate) unsafe fn fetch(image: usize, inventory: u32, bag: [u32; 4], to: [u32; 4], item: u32) -> Result<u64, String> {
    // SAFETY: by contract.
    unsafe { begin(image, inventory, Kind::Fetch { bag, to, item, sent: false }) }
}

/// A load or a sale is under way.
pub(crate) fn busy() -> bool {
    JOB.lock().unwrap_or_else(|e| e.into_inner()).is_some()
}

/// The outcome of ticket `id` once the job has ended.
pub(crate) fn take(id: u64) -> Option<Done> {
    let mut d = DONE.lock().unwrap_or_else(|e| e.into_inner());
    let i = d.iter().position(|x| x.0 == id)?;
    Some(d.remove(i).1)
}

/// The stacks of `item` under the current character (in its bag).
///
/// # Safety
/// As `carried`.
unsafe fn stacks_of(image: usize, inventory: u32, item: u32) -> Vec<Item> {
    let mut found = Vec::new();
    // SAFETY: by contract.
    unsafe {
        let mut key = [0u32; 16];
        let mut res = [0u32; 64];
        let ok = call(image + Addr(0x3e8_a200), &[u64::from(inventory), key.as_mut_ptr() as u64, 0x48c5_8e62, 0xa121_2100, res.as_mut_ptr() as u64]);
        if ok[0] & 0xff != 0 && res[0] == 0x8000_0000 {
            crate::shop::items_with(image, inventory, [res[0], res[1], res[2], res[3]], 5, item, &mut found);
        }
    }
    found
}

/// The stack of `item` to sell from: one in the Stash Bag he has on him, never
/// one he put away. The biggest of all was taken before: a sale of the 2 pills
/// on him took the 12 he had put away as well, two at a time, for the price of
/// 2 (2026-12-23).
///
/// # Safety
/// As `carried`.
unsafe fn on_him(image: usize, inventory: u32, item: u32, carries: i64) -> Option<Item> {
    // SAFETY: by contract.
    unsafe {
        let stacks = stacks_of(image, inventory, item);
        let me = current_character(image, inventory);
        // The items each lies in, innermost first.
        let chains: Vec<Vec<Item>> = stacks
            .iter()
            .map(|s| {
                let mut v: Vec<Item> = Vec::new();
                let mut at = s.parent;
                while v.len() < 6 && let Some(p) = crate::shop::get_item(image, inventory, at) {
                    at = p.parent;
                    v.push(p);
                }
                v
            })
            .collect();
        // (What the police have is not to be sold: thirteen of theirs beside
        // the thirteen on his back, and none were, 2027-01-01 02:57.)
        let (mut chains, all) = (chains, stacks);
        let mut stacks = Vec::new();
        let mut kept = Vec::new();
        for (s, c) in all.into_iter().zip(chains.drain(..)) {
            if !c.iter().any(|p| police_has(p.id)) {
                stacks.push(s);
                kept.push(c);
            }
        }
        let chains = kept;
        let list: Vec<Lies> = stacks
            .iter()
            .zip(&chains)
            .map(|(s, c)| Lies { count: s.count, parent: s.parent, his: me.is_some_and(|m| c.iter().any(|p| p.guid == m)), worn: c.windows(2).any(|w| w[0].slot == ON_HIS_BACK && w[1].id == crate::shopmoney::BAG_HOLDER) && me.is_some_and(|m| c.iter().any(|p| p.guid == m)) })
            .collect();
        let pick = his_stack(&list, carries);
        let told: Vec<String> = list.iter().zip(&chains).map(|(l, c)| format!("{}{} in {:08x?}", l.count, if l.worn { " worn" } else { "" }, c.iter().map(|p| p.id).collect::<Vec<_>>())).collect();
        tracing::info!("bag: {carries} of {item:08x} on him; all of them: {told:?}; sold from {pick:?}");
        pick.map(|i| stacks.swap_remove(i))
    }
}

/// How many of `item` are his and not on him (a car's trunk, a bag put in it),
/// garages left out: all of them less what the game counts on him. A walk of
/// the inventory: not for every tick.
///
/// # Safety
/// As `carried`.
pub(crate) unsafe fn put_away(image: usize, inventory: u32, item: u32) -> u32 {
    // SAFETY: by contract.
    let mut stacks = unsafe { stacks_of(image, inventory, item) };
    // (The walk can come to one stack by several ways: 4 bags were told as 12, 2026-12-29.)
    let mut seen = Vec::new();
    stacks.retain(|s| !seen.contains(&s.guid) && { seen.push(s.guid); true });
    if stacks.len() > 1 {
        tracing::debug!("bag: {item:08x} lies in {:?}", stacks.iter().map(|s| (s.count, s.guid[3], s.parent[3])).collect::<Vec<_>>());
    }
    let all: i64 = stacks.iter().map(|s| s.count.max(0)).sum();
    // SAFETY: by contract.
    (all - unsafe { carried(image, inventory, item) }).clamp(0, i64::from(u32::MAX)) as u32
}

/// Where a stack lies: how many, in what, and whether that is a bag the
/// current character wears.
#[derive(Clone, Copy, Debug)]
struct Lies {
    count: i64,
    parent: [u32; 4],
    /// Somewhere under the current character.
    his: bool,
    worn: bool,
}

/// The stack to sell from, when the game counts `carries` on him. Sure ways
/// only: all there is is on him; it is in the bag he wears, or at least under
/// him in the tree; or one place alone holds just as many. (The bag's place in the tree alone was asked before, and
/// did not hold: "Not sold", with the one pill there was on him, 2026-12-23.)
fn his_stack(stacks: &[Lies], carries: i64) -> Option<usize> {
    let biggest = |pass: &dyn Fn(&Lies) -> bool| (0..stacks.len()).filter(|&i| stacks[i].count > 0 && pass(&stacks[i])).max_by_key(|&i| stacks[i].count);
    let sum = |pass: &dyn Fn(&Lies) -> bool| stacks.iter().filter(|s| pass(s)).map(|s| s.count.max(0)).sum::<i64>();
    if carries <= 0 {
        return None;
    }
    if sum(&|_| true) == carries {
        return biggest(&|_| true);
    }
    if sum(&|s| s.worn) == carries {
        return biggest(&|s| s.worn);
    }
    if sum(&|s| s.his) == carries {
        return biggest(&|s| s.his);
    }
    let mut places: Vec<[u32; 4]> = stacks.iter().map(|s| s.parent).collect();
    places.sort_unstable();
    places.dedup();
    places.retain(|p| sum(&|s| s.parent == *p) == carries);
    if places.len() > 1 {
        places.retain(|p| stacks.iter().any(|s| s.parent == *p && s.his));
    }
    match places[..] {
        [p] => biggest(&|s| s.parent == p),
        _ => None,
    }
}

/// On every call of the shop's hook: the job's next request, or its end.
///
/// # Safety
/// As `carried`.
pub(crate) unsafe fn tick(image: usize) {
    let Ok(mut guard) = JOB.try_lock() else { return };
    let Some(job) = guard.as_mut() else { return };
    // SAFETY: by contract, throughout.
    unsafe {
        let mut last = (None, 0u32);
        if let Some(r) = job.request {
            let end = crate::shopmoney::request_end(image, job.inventory, r);
            if matches!(end, Some((st, _)) if st != 5 && st != 6 && job.since.elapsed().as_secs() < 10) {
                return;
            }
            last = (end.map(|e| e.0), end.map_or(0, |e| e.1));
            job.request = None;
            tracing::info!("bag: #{} request {r:#x} ended: state {:?} code {:#x}", job.id, last.0, last.1);
        }
        let inv = job.inventory;
        let next: Option<u64> = match &mut job.kind {
            Kind::Load { item, units, phase } => {
                let add = |id: u32, n: u32| call(image + crate::shop::ADD_REQUEST, &[u64::from(inv), crate::shop::add_struct_default(id, n, crate::shopmoney::INCOME_KEY) as u64])[0] & 0xffff_ffff;
                let has_bag = crate::shopfence::has_bag(image, inv);
                match *phase {
                    // His own bag away from him: moved back, never a second one.
                    Phase::Start if !has_bag => match bag_anywhere(image, inv) {
                        Some((bag, to)) => {
                            *phase = Phase::BagFetched;
                            job.fetched = true;
                            let at = crate::shop::get_item(image, inv, bag.parent).map_or(0, |p| p.id);
                            tracing::info!(
                                "bag: #{}: the player carries no Stash Bag; his bag {:08x}:{:08x} ({} items in it) is in item {at:08x}, slot {:08x}: moved back to his bag holder, no new one",
                                job.id,
                                bag.guid[2],
                                bag.guid[3],
                                crate::shop::children(image, inv, bag.guid).len(),
                                bag.slot
                            );
                            Some(call(image + crate::shop::MOVE_REQUEST_AT, &[u64::from(inv), crate::shop::move_struct_count(bag.guid, to, 0x2a0d_e6f6, 1) as u64])[0] & 0xffff_ffff)
                        }
                        None => {
                            *phase = Phase::BagAsked;
                            job.new_bag = true;
                            tracing::info!("bag: #{}: the player has no Stash Bag anywhere; one is given where the game keeps it", job.id);
                            // (With the game's duffle on his back too: 970d49ae, the duffle's
                            // own item, is refused there, f535bf14, the owner's log, 2026-12-29
                            // 03:01; a Stash Bag moved to him with it on stayed, 02:41.)
                            Some(add(crate::shopmoney::STASH_BAG, 1))
                        }
                    },
                    Phase::BagFetched if !has_bag => {
                        tracing::warn!("bag: #{}: the move did not bring his Stash Bag back; no second bag is given", job.id);
                        None
                    }
                    // What the fetched bag already held is his, not a load
                    // from the operation (run 532: 8 pills in it were taken off
                    // the trailer's stock): the count starts again here.
                    Phase::BagFetched if job.before != carried(image, inv, *item) => {
                        let now = carried(image, inv, *item);
                        tracing::info!("bag: #{}: his fetched bag holds {now} of {:08x} already; counted from there", job.id, *item);
                        job.before = now;
                        if *units == 0 {
                            None
                        } else {
                            *phase = Phase::ItemsAsked;
                            Some(add(*item, *units))
                        }
                    }
                    // (A load of 0 units is the Stash Bag alone: done once he
                    // has it; the empire's piles need it first.)
                    Phase::Start | Phase::BagAsked | Phase::BagFetched if has_bag && *units == 0 => None,
                    Phase::Start | Phase::BagAsked | Phase::BagFetched if has_bag => {
                        *phase = Phase::ItemsAsked;
                        Some(add(*item, *units))
                    }
                    // Refused, as the bag counted as his isn't worn: that one
                    // back on him, and once more.
                    Phase::ItemsAsked if last.0 == Some(6) && !job.fetched => bag_away(image, inv, None).map(|(bag, to)| {
                        *phase = Phase::BagFetched;
                        job.fetched = true;
                        call(image + crate::shop::MOVE_REQUEST_AT, &[u64::from(inv), crate::shop::move_struct_count(bag, to, 0x2a0d_e6f6, 1) as u64])[0] & 0xffff_ffff
                    }),
                    _ => None,
                }
            }
            Kind::Fetch { bag, to, sent, .. } => {
                if *sent {
                    None
                } else {
                    *sent = true;
                    tracing::info!("bag: #{}: the Stash Bag {:08x}:{:08x} is away from the player; moved back to his bag holder", job.id, bag[2], bag[3]);
                    Some(call(image + crate::shop::MOVE_REQUEST_AT, &[u64::from(inv), crate::shop::move_struct_count(*bag, *to, 0x2a0d_e6f6, 1) as u64])[0] & 0xffff_ffff)
                }
            }
            Kind::Sell { item, units, had } => {
                let now = carried(image, inv, *item);
                let left = i64::from(*units) - (job.before - now);
                // (A request that took nothing off him took it elsewhere, or
                // nowhere: no second one.)
                let stuck = had.is_some_and(|h| now >= h);
                if stuck && left > 0 {
                    tracing::warn!("bag: #{}: a request took none of the {now} of {:08x} on him; the sale ends", job.id, *item);
                }
                let stack = (left > 0 && !stuck && last.0 != Some(6)).then(|| on_him(image, inv, *item, now)).flatten();
                stack.map(|s| {
                    *had = Some(now);
                    let n = left.min(s.count);
                    call(image + crate::shop::REMOVE_REQUEST, &[u64::from(inv), crate::shop::remove_struct(s.id, s.guid, n, SOLD) as u64])[0] & 0xffff_ffff
                })
            }
        };
        match next.filter(|r| *r != 0) {
            Some(r) => {
                job.request = Some(r);
                job.since = Instant::now();
            }
            None => {
                let item = match job.kind {
                    Kind::Load { item, .. } | Kind::Sell { item, .. } | Kind::Fetch { item, .. } => item,
                };
                let now = carried(image, inv, item);
                let moved = (now - job.before).unsigned_abs().min(u64::from(u32::MAX)) as u32;
                let done = Done { moved, new_bag: job.new_bag, fetched: job.fetched };
                tracing::info!("bag: #{} ended: {:08x} carried {} -> {now}; last request state {:?} code {:#x}", job.id, item, job.before, last.0, last.1);
                let id = job.id;
                *guard = None;
                drop(guard);
                DONE.lock().unwrap_or_else(|e| e.into_inner()).push((id, done));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sale_takes_what_is_on_him_and_never_what_he_put_away() {
        let (bag, trunk, other) = ([1, 2, 3, 4], [5, 6, 7, 8], [9, 9, 9, 9]);
        let s = |count, parent, worn| Lies { count, parent, his: worn, worn };
        // The one pill there is, wherever the game keeps it.
        assert_eq!(his_stack(&[s(1, bag, false)], 1), Some(0));
        assert_eq!(his_stack(&[s(10, bag, false), s(3, bag, false)], 13), Some(0));
        // 12 put away, 2 on him: the 2, known by the bag or by the number.
        assert_eq!(his_stack(&[s(12, trunk, false), s(2, bag, true)], 2), Some(1));
        assert_eq!(his_stack(&[s(12, trunk, false), s(2, bag, false)], 2), Some(1));
        assert_eq!(his_stack(&[s(10, trunk, false), s(10, bag, false), s(2, bag, false)], 12), Some(1));
        // Not to be told apart: none.
        assert_eq!(his_stack(&[s(2, trunk, false), s(2, bag, false)], 2), None);
        assert_eq!(his_stack(&[s(2, trunk, false), s(2, bag, true)], 2), Some(1));
        assert_eq!(his_stack(&[s(2, trunk, false), Lies { his: true, ..s(2, bag, false) }], 2), Some(1));
        assert_eq!(his_stack(&[s(5, trunk, false), s(1, bag, false), s(1, other, false)], 2), None);
        assert_eq!(his_stack(&[s(12, trunk, false)], 0), None);
        assert_eq!(his_stack(&[], 3), None);
        // 13 on his back, 9 in his hand, 13 and 9 somewhere else.
        let hand = Lies { his: true, ..s(9, other, false) };
        assert_eq!(his_stack(&[s(9, trunk, false), s(13, trunk, false), s(13, bag, true), hand], 13), Some(2));
        assert_eq!(his_stack(&[s(13, trunk, false), Lies { his: true, ..s(13, bag, false) }, hand], 13), Some(1));
    }
}
