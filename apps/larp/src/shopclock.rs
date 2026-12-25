//! The title's clock for the mod's businesses and empire (one helper for
//! both; merge of 2026-12-11). The title counts its date and time in
//! seconds since 1970 (VI_GET_CLOCK_EPOCH_SECONDS 0x3cd3220 [D:
//! FUN_140762fd0]) and runs 5,000 ms a game minute here [M, run 180], so the
//! epoch moves about 12 in-game seconds a real second while the game runs,
//! and stands still in its pause menu [M, run 106].
//!
//! Test switch (with `LARP_SHOP=1`; times as `shopgoto::moment`: seconds
//! after the hook's first call, or `w<s>` after the world began):
//! - `LARP_CLOCK_ADVANCE=<hours>@<t>|...`: ADD_TO_CLOCK_TIME(hours, 0, 0) at
//!   that time. The older names still work: `LARP_BUSINESS_CLOCK=<t>:<hours>|...`
//!   and `LARP_EMPIRE_ADVANCE=<hours>@<t>|...`.

use crate::modaddr::Addr;
use std::sync::Mutex;
use std::time::Instant;

use crate::shop::call;

/// VI_GET_CLOCK_EPOCH_SECONDS, GET_CLOCK_HOURS / _MINUTES / _DAY_OF_MONTH,
/// GET_MILLISECONDS_PER_GAME_MINUTE (no argument), ADD_TO_CLOCK_TIME (h, m,
/// s: three u32 cells) [D, M runs 104 and 180: the add moves the epoch
/// exactly].
const CLOCK_EPOCH: Addr = Addr(0x3cd_3220);
const CLOCK_HOURS: Addr = Addr(0x3cd_0e10);
const CLOCK_MINUTES: Addr = Addr(0x3cd_0e60);
const CLOCK_DAY: Addr = Addr(0x3cd_0d70);
const MS_PER_MINUTE: Addr = Addr(0x3cd_24f0);
const ADD_TO_CLOCK: Addr = Addr(0x3cc_d6d0);

/// The in-game time.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Clock {
    /// Seconds since 1970 by the title's clock.
    pub(crate) epoch: i64,
    pub(crate) hours: i64,
    pub(crate) minutes: i64,
    pub(crate) day: i64,
}

/// The epoch last read and when it last changed (for [`standing`]).
static SEEN: Mutex<Option<(i64, Instant)>> = Mutex::new(None);

/// The title's clock in seconds since 1970.
///
/// # Safety
/// On a script thread of the title, inside a native call (as `shop::call`).
pub(crate) unsafe fn epoch(image: usize) -> i64 {
    // SAFETY: by contract; a native with no argument.
    let e = i64::from(unsafe { call(image + CLOCK_EPOCH, &[]) }[0] as i32);
    let mut seen = SEEN.lock().unwrap_or_else(|x| x.into_inner());
    if seen.is_none_or(|s| s.0 != e) {
        *seen = Some((e, Instant::now()));
    }
    e
}

/// How long an in-game minute takes on this machine, in ms: 5,000 in the
/// first measurements, 7,100 in the owner's game (2026-12-24). Learned as it runs.
static MINUTE_MS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(7_100);

pub(crate) fn minute_ms() -> u32 {
    MINUTE_MS.load(std::sync::atomic::Ordering::Relaxed)
}

/// The epoch `e` read at `now` (ms): measured over an in-game minute at a time.
pub(crate) fn learn(e: i64, now: u64) {
    static FROM: Mutex<Option<(i64, u64)>> = Mutex::new(None);
    let mut from = FROM.lock().unwrap_or_else(|x| x.into_inner());
    match *from {
        Some((e0, t0)) if (0..60).contains(&(e - e0)) && now >= t0 => {}
        Some((e0, t0)) => {
            if let Some(ms) = measured(e - e0, now.saturating_sub(t0)) {
                let old = minute_ms();
                MINUTE_MS.store((old * 3 + ms) / 4, std::sync::atomic::Ordering::Relaxed);
            }
            *from = Some((e, now));
        }
        None => *from = Some((e, now)),
    }
}

/// None for a skip (he slept) and for a pause.
fn measured(seconds: i64, ms: u64) -> Option<u32> {
    let seconds = u64::try_from(seconds).ok().filter(|s| (60..600).contains(s))?;
    u32::try_from(ms * 60 / seconds).ok().filter(|ms| (3_000..=9_500).contains(ms))
}

/// The in-game date and time.
///
/// # Safety
/// As [`epoch`].
pub(crate) unsafe fn now(image: usize) -> Clock {
    // SAFETY: by contract; natives with no argument.
    unsafe {
        Clock {
            epoch: epoch(image),
            hours: i64::from(call(image + CLOCK_HOURS, &[])[0] as i32),
            minutes: i64::from(call(image + CLOCK_MINUTES, &[])[0] as i32),
            day: i64::from(call(image + CLOCK_DAY, &[])[0] as i32),
        }
    }
}

/// Real milliseconds per game minute (5,000 here).
///
/// # Safety
/// As [`epoch`].
pub(crate) unsafe fn ms_per_minute(image: usize) -> i64 {
    // SAFETY: by contract; a native with no argument.
    i64::from(unsafe { call(image + MS_PER_MINUTE, &[]) }[0] as i32)
}

/// Whether the clock has stood still for 1.5 s while being read (the
/// title's pause menu): the mod shows no line then and takes no Y.
pub(crate) fn standing() -> bool {
    SEEN.lock().unwrap_or_else(|x| x.into_inner()).is_some_and(|s| s.1.elapsed().as_millis() > 1500)
}

/// Moves the title's clock on `hours` (a test's time advance); logged.
///
/// # Safety
/// As [`epoch`].
pub(crate) unsafe fn advance(image: usize, hours: i64, why: &str) {
    // SAFETY: by contract; ADD_TO_CLOCK_TIME with its three cells.
    unsafe {
        let before = now(image);
        call(image + ADD_TO_CLOCK, &[hours.clamp(0, 96) as u64, 0, 0]);
        let after = now(image);
        tracing::info!(
            "clock: moved on {hours} h ({why}): epoch {} -> {}, {:02}:{:02} day {} -> {:02}:{:02} day {}",
            before.epoch,
            after.epoch,
            before.hours,
            before.minutes,
            before.day,
            after.hours,
            after.minutes,
            after.day
        );
    }
}

/// The test advances asked for: (hours, moment, done).
static ADVANCES: Mutex<Option<Vec<(i64, u64, bool)>>> = Mutex::new(None);

fn advances() -> Vec<(i64, u64, bool)> {
    let var = |n: &str| std::env::var(n).ok().filter(|v| !v.trim().is_empty());
    let mut v = Vec::new();
    // <hours>@<t>|...
    for name in ["LARP_CLOCK_ADVANCE", "LARP_EMPIRE_ADVANCE"] {
        for t in var(name).iter().flat_map(|s| s.split('|')) {
            if let Some((h, at)) = t.trim().split_once('@') {
                if let (Ok(h), Some(at)) = (h.trim().parse::<i64>(), crate::shopgoto::moment(at)) {
                    v.push((h, at, false));
                }
            }
        }
    }
    // <t>:<hours>|... (the businesses' older switch)
    for t in var("LARP_BUSINESS_CLOCK").iter().flat_map(|s| s.split('|')) {
        if let Some((at, h)) = t.trim().split_once(':') {
            if let (Ok(h), Some(at)) = (h.trim().parse::<i64>(), crate::shopgoto::moment(at)) {
                v.push((h, at, false));
            }
        }
    }
    v
}

/// On the hook's calls: the test advances that are due.
///
/// # Safety
/// As [`epoch`].
pub(crate) unsafe fn tick(image: usize, now_ms: u64) {
    let mut guard = ADVANCES.lock().unwrap_or_else(|x| x.into_inner());
    let list = guard.get_or_insert_with(|| {
        let v = advances();
        if !v.is_empty() {
            tracing::info!("clock: {} test advances asked for", v.len());
        }
        v
    });
    for a in list.iter_mut().filter(|a| !a.2 && crate::shopgoto::due(a.1, now_ms)) {
        a.2 = true;
        // SAFETY: by contract.
        unsafe { advance(image, a.0, "test") };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pause_or_a_nights_sleep_does_not_count_for_the_minute() {
        assert_eq!(measured(60, 7_100), Some(7_100));
        assert_eq!([measured(60, 40_000), measured(28_800, 9_000), measured(-60, 7_000)], [None; 3]);
    }
}
