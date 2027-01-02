//! The lock picking's gauge in a small window of its own, in the middle of the
//! game's a little below its centre: see through and never clicked.

pub use larp_gpu::phonescreen::{LOCK_FULL as FULL, LOCK_MISSES as MISSES, LOCK_PINS as PINS, Lock, turn};
use std::sync::Mutex;
use std::time::{Duration, Instant};

static NOW: Mutex<Option<(Lock, Instant)>> = Mutex::new(None);
/// The game stands, or loads: it goes away.
const STALE: Duration = Duration::from_millis(600);

/// He picks, and this is how it stands.
pub fn set(l: Lock) {
    *NOW.lock().unwrap_or_else(|e| e.into_inner()) = Some((l, Instant::now()));
    #[cfg(windows)]
    {
        static STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        super::speedo::shown::start(&STARTED, super::speedo::shown::Small {
            name: "lock",
            class: "phonemod-lock",
            look: showing,
            draw: |l, high| larp_gpu::phonescreen::lockpick(l, high),
            bottom: 300,
            every_ms: 16,
        });
    }
}

/// He is done.
pub fn away() {
    *NOW.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// What to show now, if anything.
pub fn showing() -> Option<Lock> {
    NOW.lock().unwrap_or_else(|e| e.into_inner()).filter(|n| n.1.elapsed() < STALE).map(|n| n.0)
}
