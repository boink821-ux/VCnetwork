//! Which save is in play, and whether it runs: he has a place, and the game's
//! clock has gone on four times in a row, half a second apart.

use crate::modaddr::Addr;
use crate::shop::call;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

const GET_ENTITY_COORDS: Addr = Addr(0x3c0_9d00);
const CLOCK_SECONDS: Addr = Addr(0x3cd_3220);

/// The generation that was found running.
static RUNS: AtomicU64 = AtomicU64::new(0);

/// One more with every save closed (from 1).
pub(crate) fn generation() -> u64 {
    crate::shoprooms::pins::CLOSED.load(Ordering::Acquire) + 1
}

pub(crate) fn runs() -> bool {
    RUNS.load(Ordering::Acquire) == generation()
}

pub(crate) fn ready() -> bool {
    runs() && crate::link::ready()
}

pub(crate) fn tagged<'a>(lines: &'a [String], tag: &str) -> impl Iterator<Item = Vec<&'a str>> + 'a {
    let tag = tag.to_owned();
    lines.iter().filter_map(move |l| {
        let mut w = l.split_whitespace();
        (w.next() == Some(tag.as_str())).then(|| w.collect())
    })
}

struct Steady {
    next: u64,
    clock: u64,
    times: u32,
    there: u32,
}

/// # Safety
/// On a script thread; `me` is the player's ped.
pub(crate) unsafe fn tick(image: usize, me: [u64; 2], now: u64) {
    static STEADY: Mutex<Steady> = Mutex::new(Steady { next: 0, clock: 0, times: 0, there: 0 });
    let generation = generation();
    if RUNS.load(Ordering::Relaxed) == generation {
        return;
    }
    let Ok(mut s) = STEADY.try_lock() else { return };
    if now < s.next {
        return;
    }
    s.next = now + 500;
    // SAFETY: by contract; both only read.
    let (at, clock) = unsafe { (call(image + GET_ENTITY_COORDS, &[me[0], me[1], 1]), call(image + CLOCK_SECONDS, &[])[0]) };
    // (VC Network's Real time goes on once a second; a trainer may hold the clock.)
    let placed = at[0] != 0 || at[1] != 0;
    s.there = if placed { s.there + 1 } else { 0 };
    if !placed || clock < s.clock {
        s.times = 0;
    } else if clock > s.clock {
        s.times += 1;
    }
    s.clock = clock;
    if s.times >= 4 || s.there >= 40 {
        s.there = 0;
        s.times = 0;
        RUNS.store(generation, Ordering::Release);
        tracing::info!("the game runs (save {generation})");
    }
}
