//! No limit on BuckMe (`buckme_no_limit` in pandamart.ini, on unless 0).
//!
//! BuckMe is up to four boxes, one more at each step of the story, and each
//! holds cash up to a most of its own: 15,000, 85,000, 400,000 and 1,500,000.
//! The app's limit is their sum. The mosts are in the item database, in
//! currency_cash's record: a list of (most, slot) that
//! _ITEMDATABASE_GET_ITEM_MAX_COUNT_IN_SLOT reads. The first box is there from
//! the day the account is opened, and is filled first and spent from first, so
//! its most alone is raised.
//!
//! In memory only, and only when the list reads as known: the box's own most
//! before its slot, and those of the three others and the wallet. Else nothing is written
//! and the log says so. It is done from a thread of its own, since a save cuts
//! what is above a most as it loads: the list must be raised before that. The
//! database is looked at again now and then, as the title may load it anew.
//!
//! Without this (the mod gone, or 0) the title cuts BuckMe back to its own
//! limit at the next load, and the rest is lost.

use super::{Addr, CASH, call, read, u32_at, u64_at};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// The item definitions, and the global the slot natives check beside them.
/// (0xabb9aa8, tried first, is the *price* database: nothing of this is in
/// it, session of 2026-12-21.) A definition holds a list of (most, slot).
const ITEM_DEFS: [Addr; 2] = [Addr(0xabb_75a0), Addr(0xabb_6920)];
const MAX_IN_SLOT: Addr = Addr(0x3e8_d940);

/// The first box's item and its cash slot.
pub(super) const BOX: u32 = 0x2645_7c8e;
const SLOT: u32 = 0x0068_54cf;
const OWN: u32 = 15_000;
/// Well under 2^31 with the other boxes and the wallet added.
pub(super) const RAISED: u32 = 1_000_000_000;
/// The other boxes' slots and the wallet's, with their mosts.
const KNOWN: [(u32, u32); 4] = [(0x81cc_2559, 85_000), (0x9e5f_7b71, 400_000), (0x33af_f5cf, 1_500_000), (0xf824_8dc6, 20_000)];

/// Where the most stands, once found; 0 not yet.
static AT: AtomicUsize = AtomicUsize::new(0);
static STARTED: AtomicBool = AtomicBool::new(false);

pub(super) fn raised() -> bool {
    AT.load(Ordering::Acquire) != 0
}

/// Every place in some memory (from a multiple of 4) where the known list
/// stands: the byte offset of the first box's most, and what it is. An entry
/// is 16 bytes: the most as an i64 (-1: no limit), then the slot (measured
/// in the title, 2026-12-22; the test below has the list as it stood there).
fn find(b: &[u8]) -> Vec<(usize, u32)> {
    const FAR: usize = 0x400;
    let n = b.len() / 4;
    let w = |i: usize| u32_at(b, i * 4);
    let most = |i: usize| (i >= 2 && w(i - 1) == 0).then(|| w(i - 2));
    let mut found = Vec::new();
    for i in (0..n).filter(|&i| w(i) == SLOT) {
        let Some(own) = most(i).filter(|m| *m == OWN || *m == RAISED) else { continue };
        let near = || (i.saturating_sub(FAR)..(i + FAR).min(n)).filter(|j| j % 4 == i % 4);
        if KNOWN.iter().all(|k| near().any(|j| w(j) == k.0 && most(j) == Some(k.1))) {
            found.push(((i - 2) * 4, own));
        }
    }
    found
}

/// As much as can be read of `len` bytes at `at`.
fn some(at: usize, len: usize) -> Option<Vec<u8>> {
    (0..8).map(|k| len >> k).filter(|&n| n >= 8).find_map(|n| read(at, n & !7))
}

fn pointer(p: usize) -> bool {
    (0x1_0000..1 << 47).contains(&p) && p % 4 == 0
}

/// The place in what the definition at `def` points to.
fn in_definition(def: usize) -> Option<(usize, u32)> {
    let b = some(def, 0x100)?;
    (0..b.len() / 8).map(|i| u64_at(&b, i * 8) as usize).filter(|&p| pointer(p)).find_map(|list| {
        let (off, most) = *find(&some(list, 0x4000)?).first()?;
        Some((list + off, most))
    })
}

/// The place in the database at `db`: one of its tables (a pointer, then a
/// u16 count) names cash, and that entry is or points to its definition.
/// The entries' size is not known, so the whole table is looked through.
fn in_database(db: usize) -> Option<(usize, u32)> {
    const PART: usize = 0x1_0000;
    let head = some(db, 0x180)?;
    let mut tables: Vec<(usize, usize)> = Vec::new();
    for i in 0..(head.len() / 8).saturating_sub(1) {
        let (p, n) = (u64_at(&head, i * 8) as usize, u32_at(&head, i * 8 + 8) as usize & 0xffff);
        if pointer(p) && n >= 8 && !tables.iter().any(|t| t.0 == p) {
            tables.push((p, n));
        }
    }
    for (table, n) in tables {
        let size = (n * 0x80).min(0x40_0000);
        for from in (0..size).step_by(PART) {
            let Some(b) = some(table + from, PART.min(size - from)) else { break };
            for (i, w) in b.as_chunks::<4>().0.iter().enumerate() {
                if u32::from_le_bytes(*w) != CASH {
                    continue;
                }
                let hit = table + from + i * 4;
                let near = read(hit & !7, 0x40).unwrap_or_default();
                let defs = (0..near.len() / 8).map(|k| u64_at(&near, k * 8) as usize).filter(|&p| pointer(p));
                if let Some(at) = std::iter::once(hit & !7).chain(defs).find_map(in_definition) {
                    return Some(at);
                }
            }
        }
    }
    None
}

/// The address of the first box's most in the database in memory now.
fn locate(image: usize) -> Option<(usize, u32)> {
    ITEM_DEFS.iter().map(|&a| image + a).filter(|&g| g != 0).find_map(|g| {
        let to = read(g, 8).map(|b| u64_at(&b, 0) as usize).filter(|&p| pointer(p));
        to.and_then(in_database).or_else(|| in_database(g))
    })
}

fn raise((at, most): (usize, u32)) -> bool {
    if most != RAISED && !crate::shop::poke(at, RAISED) {
        tracing::warn!("money: BuckMe's limit was found but could not be changed");
        return false;
    }
    if AT.swap(at, Ordering::AcqRel) != at {
        tracing::info!("money: BuckMe's first box holds ${RAISED} now (it was ${most})");
    }
    true
}

/// Still the raised number where it was put (the title may load its
/// database anew).
fn holds() -> bool {
    let at = AT.load(Ordering::Acquire);
    at != 0 && read(at, 4).is_some_and(|b| u32_at(&b, 0) == RAISED)
}

/// Starts the thread, once, if the settings ask for no limit.
pub(crate) fn start(image: usize) {
    if crate::shopconfig::int(crate::shopconfig::K::BUCKME_NO_LIMIT) == 0 || STARTED.swap(true, Ordering::AcqRel) {
        return;
    }
    let _ = std::thread::Builder::new().name("BuckMe limit".into()).spawn(move || {
        use larp_hle::modules::xgamesave::last_load;
        let (mut loads, mut loaded, mut looked) = (0, None::<Instant>, None::<Instant>);
        loop {
            let n = last_load().0;
            if n != loads {
                (loads, loaded) = (n, Some(Instant::now()));
            }
            // A save cuts what is above the most within two seconds of the
            // list being there: looked for every 2 s, $207,098 was lost
            // (2026-12-22, a load read 06:58:57.0, raised 06:58:58.6). And
            // the list may be made again elsewhere, the old one left as it is.
            let every = Duration::from_millis(if loaded.is_some_and(|t| t.elapsed() < Duration::from_secs(60)) { 250 } else { 5_000 });
            let began = Instant::now();
            if !holds() || looked.is_none_or(|t| t.elapsed() >= every) {
                looked = Some(began);
                if let Some(found) = locate(image) {
                    raise(found);
                } else if !holds() {
                    AT.store(0, Ordering::Release);
                }
            }
            // Never more than about a third of the thread's time.
            std::thread::sleep((began.elapsed() * 2).clamp(Duration::from_millis(30), Duration::from_millis(300)));
        }
    });
}

/// The first boxes that hold more than their own most, as kept with a save
/// (modsave.rs): what a load would cut them by, should it come before the
/// raising.
pub(crate) fn sample(all: &[super::Item]) -> Vec<String> {
    all.iter().filter(|c| c.id == CASH && c.slot == SLOT && c.count > i64::from(OWN))
        .map(|c| format!("box {} {}", super::buckme::key(c.guid), c.count)).collect()
}

/// What the load took out of the boxes: the whole of the difference between
/// the save's money and what was loaded, to the dollar, or nothing.
pub(crate) fn cut(lines: &[String], saved: i64, loaded: i64) -> Option<i64> {
    let over = crate::modsave::tagged(lines, "box").map(|w| w.get(1)?.parse::<i64>().ok().map(|n| n - i64::from(OWN))).sum::<Option<i64>>()?;
    (over > 0 && over <= i64::from(RAISED) && saved.checked_sub(loaded) == Some(over)).then_some(over)
}

/// The title's own answer: how much of the money fits this slot.
///
/// # Safety
/// As `call`, on a script thread.
unsafe fn most(image: usize, slot: u32) -> i32 {
    // SAFETY: by contract; a query of the database.
    unsafe { call(image + MAX_IN_SLOT, &[u64::from(CASH), u64::from(slot), 0])[0] as u32 as i32 }
}

/// The title itself says that the first box holds the raised number.
///
/// # Safety
/// As `most`.
pub(crate) unsafe fn confirmed(image: usize) -> bool {
    // SAFETY: by contract.
    image + MAX_IN_SLOT != 0 && unsafe { most(image, SLOT) } == RAISED as i32
}

/// With a save in play: what the title answers for the boxes. Not raised
/// yet: tried from the definition a stack of his cash itself points to (the
/// title's object of it, at +0x38), and what stands there is logged.
///
/// # Safety
/// As `call`, on a script thread.
pub(crate) unsafe fn report(image: usize, inventory: u32, all: &[super::Item]) {
    if image + MAX_IN_SLOT == 0 {
        return;
    }
    // SAFETY: by contract, throughout.
    unsafe {
        let log = || tracing::info!("money: the title's mosts: BuckMe {} {} {} {}, wallet {}; raised {}", most(image, SLOT), most(image, KNOWN[0].0), most(image, KNOWN[1].0), most(image, KNOWN[2].0), most(image, KNOWN[3].0), raised());
        log();
        if confirmed(image) || crate::shopconfig::int(crate::shopconfig::K::BUCKME_NO_LIMIT) == 0 {
            return;
        }
        let Some(def) = all.iter().take(8).find_map(|s| super::cash_object(image, inventory, s)).and_then(|o| read(o + 0x38, 8)).map(|b| u64_at(&b, 0) as usize) else {
            tracing::warn!("money: no cash object to find BuckMe's limit from");
            return;
        };
        if let Some(found) = in_definition(def) {
            raise(found);
            log();
            return;
        }
        let hex = |b: &[u8]| b.chunks_exact(4).map(|w| format!("{:08x}", u32_at(w, 0))).collect::<Vec<_>>().join(" ");
        let Some(b) = some(def, 0x80) else { return };
        tracing::warn!("money: the cash definition {def:#x} does not read as known: {}", hex(&b));
        for (i, p) in (0..b.len() / 8).map(|i| (i, u64_at(&b, i * 8) as usize)).filter(|p| pointer(p.1)) {
            if let Some(b) = some(p, 0x400) {
                tracing::info!("money: cash definition +{:#x} -> {}", i * 8, hex(&b));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cash's list and definition as they stood in the title, 2026-12-22.
    const LIST: [u32; 96] = [
        0xffffffff, 0xffffffff, 0xce548cf5, 0x00000000, 0x00001388, 0x00000000, 0x5a709045, 0x00000000, 0x00003a98, 0x00000000, 0x006854cf, 0x00000000,
        0x00014c08, 0x00000000, 0x81cc2559, 0x00000000, 0x00061a80, 0x00000000, 0x9e5f7b71, 0x00000000, 0x0016e360, 0x00000000, 0x33aff5cf, 0x00000000,
        0x000186a0, 0x00000000, 0x3f3827b5, 0x00000000, 0xffffffff, 0xffffffff, 0x8cb0ee3f, 0x00000000, 0xffffffff, 0xffffffff, 0x89b0cc4e, 0x00000000,
        0x00002710, 0x00000000, 0x5eb6df7c, 0x00000000, 0x00004e20, 0x00000000, 0xf8248dc6, 0x00000000, 0x00007530, 0x00000000, 0x294d4374, 0x00000000,
        0x0000c350, 0x00000000, 0x9db6ea77, 0x00000000, 0x0006ddd0, 0x00000000, 0xbf05c3c8, 0x00000000, 0x00001388, 0x00000000, 0x937a1270, 0x00000000,
        0x000186a0, 0x00000000, 0xdb7e8e1c, 0x00000000, 0x004c4b40, 0x00000000, 0x3cff7c31, 0x00000000, 0x000f4240, 0x00000000, 0x3afc3978, 0x00000000,
        0x003d0900, 0x00000000, 0x153116ce, 0x00000000, 0x0000afc8, 0x00000000, 0x45e7f673, 0x00000000, 0x0007a120, 0x00000000, 0x8d339a67, 0x00000000,
        0x0016e360, 0x00000000, 0x5ccc9f66, 0x00000000, 0x00017318, 0x00000000, 0x788d0627, 0x00000000, 0x00061a80, 0x00000000, 0xa4373f43, 0x00000000,
    ];
    const DEFINITION: [u32; 26] = [
        0x152c2110, 0x00000018, 0x7c407083, 0xce91d59e, 0xbe9763a8, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000,
        0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x15650140, 0x00000018, 0x00180018, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000,
        0x7c4421c5, 0x00000000,
    ];

    fn bytes(words: &[u32]) -> Vec<u8> {
        words.iter().flat_map(|w| w.to_le_bytes()).collect()
    }

    #[test]
    fn the_titles_own_list_reads_and_nothing_less_does() {
        let at = find(&bytes(&LIST));
        assert_eq!(at.len(), 1);
        let i = at[0].0 / 4;
        assert_eq!((LIST[i], LIST[i + 1], LIST[i + 2], at[0].1), (OWN, 0, SLOT, OWN));
        // Raised already, and from an odd word.
        let mut again = vec![9];
        again.extend(LIST);
        again[i + 1] = RAISED;
        assert_eq!(find(&bytes(&again)), [(i * 4 + 4, RAISED)]);
        // Any of the known numbers different: not touched.
        for (slot, _) in KNOWN.iter().chain(&[(SLOT, OWN)]) {
            let mut other = LIST;
            let j = other.iter().position(|w| w == slot).unwrap();
            other[j - 2] += 1;
            assert!(find(&bytes(&other)).is_empty(), "{slot:08x}");
        }
        assert!(find(&[]).is_empty() && find(&bytes(&[SLOT, 0, SLOT])).is_empty());
    }

    #[test]
    fn the_first_box_is_found_through_the_database_and_raised_there() {
        let list = LIST.to_vec();
        let at = find(&bytes(&list))[0].0;
        // The definition as it was, but pointing to this list.
        let mut def: Vec<u64> = DEFINITION.chunks_exact(2).map(|w| u64::from(w[0]) | u64::from(w[1]) << 32).collect();
        let p = def.iter().position(|d| *d == 0x18_1565_0140).unwrap();
        assert_eq!(p * 8, 0x40);
        def[p] = list.as_ptr() as u64;
        // In a table of such definitions, 0x68 bytes each, as the title's.
        let n = 300;
        let mut table = vec![0u64; n * 13];
        table[200 * 13..200 * 13 + def.len()].copy_from_slice(&def);
        let mut db = vec![0u64; 0x180 / 8];
        (db[13], db[14]) = (table.as_ptr() as u64, n as u64 | (n as u64) << 16);
        assert_eq!(in_database(db.as_ptr() as usize), Some((list.as_ptr() as usize + at, OWN)));
        assert_eq!(in_definition(table[200 * 13..].as_ptr() as usize), Some((list.as_ptr() as usize + at, OWN)));
        // (The copy too: it can lie right behind the table.)
        def.fill(7);
        table.fill(7);
        assert_eq!(in_database(db.as_ptr() as usize), None);
        assert_eq!(in_database(8), None);
    }

    #[test]
    fn a_cut_is_known_only_to_the_dollar() {
        let item = super::super::Item { id: CASH, parent: [1; 4], guid: [0x8000_0000, 0, 6, 7], count: 222_098, slot: SLOT };
        let lines = sample(&[item, super::super::Item { count: 15_000, ..item }, super::super::Item { slot: 1, ..item }]);
        assert_eq!(lines, ["box 80000000000000000000000600000007 222098"]);
        // The user's own load of 2026-12-22.
        assert_eq!(cut(&lines, 1_245_336, 1_038_238), Some(207_098));
        assert_eq!(cut(&lines, 1_245_336, 1_038_239), None);
        assert_eq!(cut(&lines, 1_245_336, 1_245_336), None);
        assert_eq!(cut(&[], 5, 5), None);
        assert_eq!(cut(&["box 1 x".into()], 5, 4), None);
    }

    #[test]
    fn everything_together_stays_under_the_titles_own_number() {
        let sum: i64 = i64::from(RAISED) + KNOWN.iter().map(|k| i64::from(k.1)).sum::<i64>();
        assert!(sum < i64::from(i32::MAX));
        assert_eq!(KNOWN[3].0, crate::shop::joaat(b"slotid_currency_cash_20000"));
    }
}
