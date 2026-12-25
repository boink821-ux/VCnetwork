//! The Leonida Keys Trailer is Donnie's. It is his until he dies in the story
//! (the mission Swamped, chapter 1), so until then the mod has no such home:
//! not listed, sold, marked, unlocked, slept in, and no boat in its yard. A
//! trailer already bought in a save from before stays bought, and comes back
//! when that save gets that far.
//!
//! Read from the game's own statistics of the save being played, by mission:
//! {statistic, 0, mission, -1}, as shopfitness reads his attributes. A medal
//! or a count above 0 means the mission has been passed. The game's record of its
//! characters who have died for good is asked as well.
//!
//! With the mod Chapter 1 Forever a save stays in Chapter 1 for good, and there
//! it is never for sale (the owner's word, 2026-12-25). On a save past that
//! chapter that mod does nothing, and the story decides as ever.

use super::{call, KEYS_TRAILER};
use crate::modaddr::Addr;
use crate::shoprooms::fitness;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

/// VI_GET_PERSISTENT_CHARACTER (name) -> character 2, zero if none.
const CHARACTER: Addr = Addr(0x4bd_3b00);
/// _IS_PERSISTENT_CHARACTER_PERMANENTLY_DEAD (character 2) -> bool.
const GONE_FOR_GOOD: Addr = Addr(0x4bd_1f30);

/// Whether the save has a tag of the story's (name) -> bool.
const HAS_TAG: Addr = Addr(0x3cc_f7c0);

/// highestmedal, numtimescompleted; then bestcompletiontime, for the log
/// only: what it holds for a mission not played is not known.
const PASSED: [u32; 3] = [0x88b7_a27f, 0x6f7f_6305, 0x6c76_28d0];
/// Swamped (int_air), where he dies; then Don Gone (com_kbos_clean), where
/// his trailer is cleared out.
const HE_DIES: [u32; 2] = [0x30f1_7e42, 0x10be_4c94];
/// Missions before those: read to tell "not yet" from "cannot be read".
const EARLIER: [u32; 6] = [0x6213_1f35, 0x03da_4607, 0xcc31_ef42, 0x2d7d_2164, 0x5ae7_0594, 0xfe5b_fe97];
/// How long a loaded save may take to answer before it counts as unreadable.
const PATIENCE: u64 = 30_000;

static OPEN: AtomicBool = AtomicBool::new(false);

struct Seen {
    save: u64,
    since: u64,
    text: String,
}
static SEEN: Mutex<Seen> = Mutex::new(Seen { save: u64::MAX, since: 0, text: String::new() });

/// Whether the story still keeps this home from him.
#[cfg_attr(test, allow(dead_code))]
pub(crate) fn shut(key: u32) -> bool {
    key == KEYS_TRAILER && !OPEN.load(Ordering::Relaxed)
}

/// The app's rows to leave out for now.
pub(crate) fn hidden() -> Vec<u32> {
    if shut(KEYS_TRAILER) { vec![KEYS_TRAILER] } else { Vec::new() }
}

/// `he_died`: any sign of it. `earlier`: anything read of the missions before.
/// Where nothing at all can be read, a trailer he has already bought is not
/// taken from him; one he has not is not offered.
fn open(he_died: bool, earlier: bool, held: bool, waited: bool) -> bool {
    he_died || !earlier && held && waited
}

/// Never sold on a save that Chapter 1 Forever keeps; one bought before stays his.
fn sold(open: bool, stays: bool, held: bool) -> bool {
    open && (held || !stays)
}

/// Whether the mod Chapter 1 Forever is loaded.
fn forever() -> bool {
    #[cfg(not(windows))]
    return false;
    #[cfg(windows)]
    {
        unsafe extern "system" {
            fn GetModuleHandleW(name: *const u16) -> *mut std::ffi::c_void;
        }
        let name: Vec<u16> = "Chapter1Forever.dll".encode_utf16().chain(Some(0)).collect();
        // SAFETY: asks only, with a name that ends in a zero.
        !unsafe { GetModuleHandleW(name.as_ptr()) }.is_null()
    }
}

/// Every few seconds, with the homes he owns. `held`: the trailer is bought.
///
/// # Safety
/// As `call`, on the hook's script thread.
pub(super) unsafe fn refresh(image: usize, held: bool, now: u64) {
    let Ok(mut seen) = SEEN.try_lock() else { return };
    let save = crate::modsave::generation();
    if seen.save != save {
        *seen = Seen { save, since: now, text: String::new() };
        OPEN.store(false, Ordering::Relaxed);
    }
    if !crate::modsave::ready() {
        return;
    }
    // SAFETY: by contract, throughout.
    let read = |mission: u32| PASSED.map(|kind| unsafe { fitness::stat(image, kind, 0, mission) });
    let passed = |v: &[Option<i32>; 3]| v[..2].iter().flatten().any(|&n| n > 0);
    let (his, before) = (HE_DIES.map(read), EARLIER.map(read));
    let dead = image + CHARACTER != 0 && image + GONE_FOR_GOOD != 0 && {
        // SAFETY: by contract; asked only of a character the game has.
        unsafe {
            let c = call(image + CHARACTER, &[u64::from(crate::shop::joaat(b"donnie"))]);
            [c[0], c[1]] != [0, 0] && call(image + GONE_FOR_GOOD, &[c[0], c[1]])[0] & 0xff != 0
        }
    };
    // (That mod answers for later chapters' tags, never for these two.)
    let stays = forever() && image + HAS_TAG != 0 && {
        // SAFETY: by contract; asks only.
        let has = |tag: &[u8]| unsafe { call(image + HAS_TAG, &[u64::from(crate::shop::joaat(tag))])[0] & 0xff != 0 };
        has(b"flowchapter1") && !has(b"flowchapter1complete")
    };
    let is = sold(open(dead || his.iter().any(passed), before.iter().any(passed), held, now >= seen.since + PATIENCE), stays, held);
    let was = OPEN.swap(is, Ordering::Relaxed);
    let text = format!("Swamped {:?}, Don Gone {:?}, Donnie gone for good {dead}; earlier missions {before:?}; trailer bought {held}; kept in Chapter 1 {stays}; available {is}", his[0], his[1]);
    if text != seen.text {
        tracing::info!("home story: {text}");
        seen.text = text;
    }
    if is != was {
        crate::shopmap::refresh();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_trailer_waits_for_donnie() {
        // Chapter 1 before Swamped, bought early or not.
        assert!(!open(false, true, false, true) && !open(false, true, true, true));
        // After it.
        assert!(open(true, true, false, true) && open(true, true, true, false));
        // A new game: nothing passed, nothing bought.
        assert!(!open(false, false, false, true));
        // Nothing readable: what he bought is left to him, after a while.
        assert!(!open(false, false, true, false) && open(false, false, true, true));
    }

    #[test]
    fn chapter_1_forever_never_sells_it() {
        assert!(!sold(true, true, false) && sold(true, true, true));
        // Without that mod, or on a save past Chapter 1: the story's word.
        assert!(sold(true, false, false) && !sold(false, false, false));
    }

    #[test]
    fn only_the_trailer_waits() {
        for w in super::super::WAYS.iter().filter(|w| w.key != KEYS_TRAILER) {
            assert!(!shut(w.key), "{}", w.name);
        }
        assert_eq!(hidden(), if shut(KEYS_TRAILER) { vec![KEYS_TRAILER] } else { vec![] });
    }

    #[test]
    fn the_missions_are_the_games_own_names() {
        let j = crate::shop::joaat;
        assert_eq!(HE_DIES, [j(b"int_air"), j(b"com_kbos_clean")]);
        assert_eq!(PASSED, [j(b"highestmedal"), j(b"numtimescompleted"), j(b"bestcompletiontime")]);
        assert_eq!(EARLIER[1..], [j(b"int_chase"), j(b"ft_amuco"), j(b"com_kbos_shop"), j(b"com_kbos_colat"), j(b"int_plnsh")]);
        assert_eq!(EARLIER[0], j(b"int_prolo"));
    }
}
