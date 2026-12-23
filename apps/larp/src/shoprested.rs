//! A sleep in the mod's beds, and a meal in its homes, counts as the title's own (issue #13).
//!
//! The title keeps for each character when he last slept. After long enough
//! without, he is tired: bags under his eyes, less from a workout. Only its own
//! safehouse beds write that time; the mod's moved the clock on and healed.
//!
//! [M, the owner's logs of 2026-12-22] The story script holds a record per
//! character (words of 4 bytes from its head):
//!   3 his player hash, 4 his number, 5 his statistics' scope,
//!   20-21 -> what of him is saved, 24 the clock as last looked at,
//!   30 when he last slept, 31 when he last ate.
//! 30 was 13:18:29 and 19:46:08 after two sleeps in the title's bed (woken at
//! 13:17 and 19:45), and did not move at a taxi ride or a sleep in the
//! trailer. What is saved holds six lists at +0x48; one has (time, 8) with
//! the same time, and (time, 9) with the last meal's. Both places are written,
//! or the time would be the old one again after a load.
//!
//! Nothing says where the record is, so it is looked for in the scripts'
//! memory by 3, 4 and 5 together, and taken only while its clock (24) runs
//! with the title's. If anything reads otherwise, nothing is written.

use crate::shop::{call, poke, raw};
use crate::modaddr::Addr;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Player hash, number, statistics' scope.
const WHO: [(&str, u32, u32, u32); 2] = [("Lucia", 0xd058_819f, 1, 0xb363_4b85), ("Jason", 0x072b_3ff4, 0, 0x2535_0e5c)];
const PLAYER_CHARACTER: Addr = Addr(0x450_0a90);

const RECORD: usize = 34 * 4;
const SAVED: usize = 20;
const LOOKED: usize = 24;
const SLEPT: usize = 30;
const ATE: usize = 31;
/// What he did: its word in the record, and its kind in the saved list of times.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Did(usize, u32);
const SLEEP: Did = Did(SLEPT, 8);
const MEAL: Did = Did(ATE, 9);
const LISTS: usize = 0x48;

/// His record's clock is behind the title's by this at most (it is looked at every few seconds).
const BEHIND: i64 = 20 * 60;
const LONG_AGO: i64 = 120 * 86_400;

struct State {
    next: Option<Instant>,
    search: Option<Instant>,
    /// Whose record, where, and the title's time when it was last seen right.
    live: Option<(u32, usize, i64)>,
    /// The clock was just put on: his record follows in a moment. It is not
    /// looked for anew meanwhile.
    jumped: Option<Instant>,
    /// He slept or ate, and it is not written yet.
    owed: Vec<(u32, Did, Instant)>,
}
static STATE: Mutex<State> = Mutex::new(State { next: None, search: None, live: None, jumped: None, owed: Vec::new() });
static FOUND: Mutex<Vec<(u32, usize)>> = Mutex::new(Vec::new());
static BUSY: AtomicBool = AtomicBool::new(false);

fn words(b: &[u8]) -> Vec<u32> {
    b.chunks_exact(4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]])).collect()
}
fn pointer(w: &[u32], i: usize) -> usize {
    (u64::from(w[i]) | u64::from(w[i + 1]) << 32) as usize
}

/// Whether these words are the record of `who`, in use at `now`.
fn right(w: &[u32], who: u32, now: i64) -> bool {
    let Some(&(_, hash, number, scope)) = WHO.iter().find(|x| x.1 == who) else { return false };
    let past = |t: u32| t == 0 || (now - LONG_AGO..=now + 3600).contains(&i64::from(t));
    w.len() * 4 >= RECORD
        && (w[2], w[3], w[4], w[5]) == (0, hash, number, scope)
        && (-60..=BEHIND).contains(&(now - i64::from(w[LOOKED])))
        && w[SLEPT] != 0
        && past(w[SLEPT])
        && past(w[ATE])
}

/// The heads of records in a piece of memory (by player, number and scope).
fn heads(b: &[u8]) -> Vec<(u32, usize)> {
    let mut out = Vec::new();
    // The records lie on 8 bytes, so the player's hash is at 4 past one.
    for at in (12..b.len().saturating_sub(12)).step_by(8) {
        let first = u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]);
        for &(_, hash, number, scope) in &WHO {
            if first == hash && b[at + 4..at + 8] == number.to_le_bytes() && b[at + 8..at + 12] == scope.to_le_bytes() {
                out.push((hash, at - 12));
            }
        }
    }
    out
}

/// Where the saved lists keep the time `old` of this kind.
fn saved(record: &[u32], old: u32, kind: u32, read: &impl Fn(usize, usize) -> Vec<u8>) -> Vec<usize> {
    let mut out = Vec::new();
    let of_him = pointer(record, SAVED);
    let lists = words(&read(of_him + LISTS, 48));
    for i in 0..lists.len() / 2 {
        let list = words(&read(pointer(&lists, i * 2), 24));
        if list.len() < 6 || !(1..=64).contains(&list[4]) {
            continue;
        }
        let items = pointer(&list, 2);
        // The array's head is 0x28 bytes; as many of 8 as the list counts.
        let b = words(&read(items, 0x28 + list[4] as usize * 8));
        out.extend((0x28 / 4..b.len()).step_by(2).filter(|&k| k + 1 < b.len() && b[k] == old && b[k + 1] == kind).map(|k| items + k * 4));
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// All records in the scripts' memory, into FOUND.
#[cfg(windows)]
fn sweep() {
    use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_PRIVATE, MEMORY_BASIC_INFORMATION, PAGE_READWRITE, VirtualQuery};
    const PART: usize = 0x10_0000;
    let since = Instant::now();
    let (mut found, mut at) = (Vec::new(), 0x1_0000_0000usize);
    while at < 0x10_0000_0000 && found.len() < 64 {
        // SAFETY: a query of our own address space into a local.
        let mut m: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
        // SAFETY: as above.
        if unsafe { VirtualQuery(at as *const _, &mut m, size_of::<MEMORY_BASIC_INFORMATION>()) } == 0 {
            break;
        }
        let (base, size) = (m.BaseAddress as usize, m.RegionSize);
        at = base + size.max(0x1000);
        if m.State != MEM_COMMIT || m.Type != MEM_PRIVATE || m.Protect != PAGE_READWRITE {
            continue;
        }
        for from in (0..size).step_by(PART) {
            let b = raw(base + from, (PART + 32).min(size - from));
            found.extend(heads(&b).into_iter().map(|(who, off)| (who, base + from + off)));
        }
        std::thread::yield_now();
    }
    tracing::info!("rested: {} records seen in {:.1} s", found.len(), since.elapsed().as_secs_f32());
    *FOUND.lock().unwrap_or_else(|e| e.into_inner()) = found;
}
#[cfg(not(windows))]
fn sweep() {}

/// Writes that he did this at `now`; `then` is the title's time when his
/// record was last looked at (before the clock was put on, or `now`).
fn put(who: u32, did: Did, at: usize, then: i64, now: i64) -> bool {
    let w = words(&raw(at, RECORD));
    if now <= 0 || !right(&w, who, then) {
        return false;
    }
    let (old, new) = (w[did.0], now as u32);
    let places = saved(&w, old, did.1, &raw);
    let kept = places.iter().filter(|&&p| poke(p, new)).count();
    let own = poke(at + did.0 * 4, new);
    let name = WHO.iter().find(|x| x.1 == who).map_or("?", |x| x.0);
    tracing::info!("rested: {name}'s last {} {old} -> {new} at {at:#x} ({own}); in what is saved {kept} of {}; his words 22-32 {:x?}", if did == SLEEP { "sleep" } else { "meal" }, places.len(), &w[22..=32]);
    if kept == 0 {
        tracing::warn!("rested: the saved time was not found: it lasts until the next load");
    }
    own
}

/// He slept in one of the mod's beds; the clock is on already.
///
/// # Safety
/// As `did`.
pub(crate) unsafe fn slept(image: usize) {
    // SAFETY: by contract.
    unsafe { did(image, SLEEP) };
}

/// He ate in one of the mod's homes; the clock is on already.
///
/// # Safety
/// As `did`.
pub(crate) unsafe fn ate(image: usize) {
    // SAFETY: by contract.
    unsafe { did(image, MEAL) };
}

/// He did this; the clock is on already.
///
/// # Safety
/// As `call`, on a script thread.
unsafe fn did(image: usize, did: Did) {
    // SAFETY: by contract.
    let who = unsafe { call(image + PLAYER_CHARACTER, &[0])[0] } as u32;
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    // At once where the record is known, before the save that follows a sleep.
    // SAFETY: by contract.
    let now = unsafe { crate::shopclock::epoch(image) };
    s.owed.retain(|o| o.1 != did);
    if let Some((of, place, then)) = s.live
        && of == who
        && (put(who, did, place, then, now) || put(who, did, place, now, now))
    {
        s.jumped = Some(Instant::now());
        return;
    }
    // Else once it is found and its own clock has followed.
    s.owed.push((who, did, Instant::now()));
    s.next = None;
}

/// Finds and keeps the player's record while he is in a home of the mod's, and
/// writes what is owed.
///
/// # Safety
/// As `call`, on a script thread.
pub(crate) unsafe fn tick(image: usize) {
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let at = Instant::now();
    if s.next.is_some_and(|n| at < n) {
        return;
    }
    s.next = Some(at + Duration::from_millis(500));
    if !crate::modsave::ready() || (s.owed.is_empty() && crate::shopentry::inside_home().is_none()) {
        return;
    }
    // SAFETY: by contract.
    let (who, now) = unsafe { (s.owed.first().map(|o| o.0).unwrap_or_else(|| call(image + PLAYER_CHARACTER, &[0])[0] as u32), crate::shopclock::epoch(image)) };
    if now <= 0 || !WHO.iter().any(|x| x.1 == who) {
        s.owed.clear();
        return;
    }
    let good = |place: usize| right(&words(&raw(place, RECORD)), who, now);
    if let Some(l) = s.live.as_mut().filter(|l| l.0 == who && good(l.1)) {
        l.2 = now;
        s.jumped = None;
    } else if s.owed.is_empty() && s.live.is_some_and(|l| l.0 == who) && s.jumped.is_some_and(|t| at - t < Duration::from_secs(60)) {
        return;
    } else {
        let all: Vec<usize> = FOUND.lock().unwrap_or_else(|e| e.into_inner()).iter().filter(|f| f.0 == who && good(f.1)).map(|f| f.1).collect();
        // Two that both run are not told apart: neither is touched.
        s.live = match all[..] {
            [one] => {
                tracing::info!("rested: the record of {who:08x} is at {one:#x}");
                Some((who, one, now))
            }
            _ => None,
        };
    }
    if let Some((_, place, _)) = s.live {
        s.owed.retain(|o| o.0 != who || !put(who, o.1, place, now, now));
    } else if !s.search.is_some_and(|t| at - t < Duration::from_secs(20)) && !BUSY.swap(true, Ordering::AcqRel) {
        s.search = Some(at);
        let started = std::thread::Builder::new().name("rested".into()).spawn(|| {
            sweep();
            BUSY.store(false, Ordering::Release);
        });
        if started.is_err() {
            BUSY.store(false, Ordering::Release);
        }
    }
    if s.owed.iter().any(|o| o.2.elapsed() > Duration::from_secs(90)) {
        tracing::warn!("rested: his record was not found; this sleep or meal does not count for the title");
        s.owed.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Both records as the owner's log of 2026-12-22 has them (line 188).
    const LOGGED: &str = "cb50b18 18 0 d058819f 1 b3634b85 64ca01f0 2 64d23350 2 64d490f0 2 64cb93f0 2 64ca1090 2 64cb81d0 2 64c47830 2 64c46b30 2 0 4 5d6ccc09 0 0 4 0 10000 5d6c6128 5d6ae653 100 0 0 0 0 0 0 0 cb825d8 18 0 72b3ff4 0 25350e5c 64ca01f0 2 64d23350 2 64d490f0 2 64cb93f0 2 64ca1090 2 64cb81d0 2 64c47830 2 64c46ab0 2 0 0 5d6ccc09 10000 0 0 0 10101 5d6c2000 5d67ac34 100 0 0 0 0 0 0 0";
    /// The array of his times (session of 05:36, at 0x264c794b0).
    const TIMES: &str = "99014750 7ffc b b 8 0 41 0 41f6810 18 5d67ac34 9 5d6c2000 8 5d6f5d7a 1 5d6f5d7a 0";
    const NOW: i64 = 0x5d6c_cc20;

    fn bytes(s: &str) -> Vec<u8> {
        s.split(' ').flat_map(|w| u32::from_str_radix(w, 16).unwrap().to_le_bytes()).collect()
    }

    #[test]
    fn both_records_are_found_and_only_a_running_one_is_right() {
        let b = bytes(LOGGED);
        assert_eq!(heads(&b), [(0xd058_819f, 0), (0x072b_3ff4, 160)]);
        let jason = words(&b[160..]);
        assert!(right(&jason, 0x072b_3ff4, NOW));
        assert!(!right(&jason, 0xd058_819f, NOW));
        // Left over from a save loaded before.
        assert!(!right(&jason, 0x072b_3ff4, NOW + 8 * 3600));
        assert_eq!(jason[SLEPT], 0x5d6c_2000);
    }

    #[test]
    fn the_saved_sleep_and_meal_are_told_apart() {
        let b = bytes(LOGGED);
        let jason = words(&b[160..]);
        let (of_him, list, array) = (0x2_64c4_6ab0usize, 0x2_64c7_d960usize, 0x2_64c7_94b0usize);
        let read = |at: usize, len: usize| -> Vec<u8> {
            let mut m = if at == of_him + LISTS {
                let mut v = vec![0u8; 40];
                v.extend((list as u64).to_le_bytes());
                v
            } else if at == list {
                bytes("2aa2a260 18 64c794b0 2 4 1")
            } else if at == array {
                bytes(TIMES)
            } else {
                Vec::new()
            };
            m.truncate(len);
            m
        };
        assert_eq!(saved(&jason, jason[SLEPT], SLEEP.1, &read), [array + 0x30]);
        assert_eq!(saved(&jason, jason[ATE], MEAL.1, &read), [array + 0x28]);
        assert!(saved(&jason, jason[ATE], SLEEP.1, &read).is_empty());
        assert!(saved(&jason, 0x5d6b_0000, SLEEP.1, &read).is_empty());
    }
}
