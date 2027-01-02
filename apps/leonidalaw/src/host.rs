//! Where the work runs: on a script thread of the game, inside its call of
//! PLAYER_PED_ID, or on ViceHook's script thread when that is there by itself
//! (it takes the call for its own).

use crate::modaddr::Addr;
use crate::shop::{Context, call};
use crate::shoprooms::{bribes, cops, pins, police};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::OnceLock;
use std::time::Instant;

const PLAYER_PED_ID: Addr = Addr(0x450_4480);

static IMAGE: AtomicUsize = AtomicUsize::new(0);
static ORIGINAL: AtomicUsize = AtomicUsize::new(0);
static ME: [AtomicU64; 2] = [AtomicU64::new(0), AtomicU64::new(0)];
static ON: AtomicBool = AtomicBool::new(false);
static BUSY: AtomicBool = AtomicBool::new(false);
static NEXT: AtomicU64 = AtomicU64::new(0);

pub(crate) fn image() -> usize {
    IMAGE.load(Ordering::Acquire)
}

/// The player's ped at the last tick.
pub(crate) fn me() -> [u64; 2] {
    [ME[0].load(Ordering::Relaxed), ME[1].load(Ordering::Relaxed)]
}

pub(crate) fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// The mod's work, on a script thread inside a native call; `me` as the game
/// just gave it.
pub(crate) fn work(me: [u64; 2]) {
    let image = image();
    if image == 0 || !on() || me == [0; 2] || BUSY.swap(true, Ordering::Acquire) {
        return;
    }
    struct Free;
    impl Drop for Free {
        fn drop(&mut self) {
            BUSY.store(false, Ordering::Release);
        }
    }
    let _free = Free;
    ME[0].store(me[0], Ordering::Relaxed);
    ME[1].store(me[1], Ordering::Relaxed);
    if !crate::link::there() {
        // SAFETY: by where this runs. (A payment's record is gone a moment after
        // its end: looked at on every call.)
        unsafe { crate::shopmoney::tick(image) };
    }
    static BEGAN: OnceLock<Instant> = OnceLock::new();
    let now = BEGAN.get_or_init(Instant::now).elapsed().as_millis() as u64;
    // SAFETY: by where this runs. (The stick is read more often than the rest.)
    unsafe { crate::lock::work(image, now) };
    if now < NEXT.load(Ordering::Relaxed) {
        return;
    }
    NEXT.store(now + 100, Ordering::Relaxed);
    // SAFETY: by where this runs, throughout.
    unsafe {
        crate::modsave::tick(image, me, now);
        if !crate::modsave::ready() {
            static WAITS: AtomicU64 = AtomicU64::new(0);
            if crate::modsave::runs() && WAITS.fetch_add(1, Ordering::Relaxed) == 1_200 {
                tracing::warn!("VC Network is there but has not started in two minutes: no police of this mod till it does");
            }
            return;
        }
        let stars = call(image + bribes::GET_WANTED, &me)[0] as i32;
        let incident = call(image + bribes::INCIDENT_FOR_PED, &[me[0], me[1], 0, 0])[0] as i32;
        let alone = bribes::left_alone();
        let off = alone || crate::link::mission().unwrap_or_else(|| crate::story::objective(image)) || crate::story::now(image);
        let stars = if alone { 0 } else { stars };
        cops::says(stars, off);
        police::hook(image, me, stars, incident, off, now);
        crate::shoprooms::tick(image, me, now);
    }
}

#[cfg(not(target_os = "linux"))]
extern "win64" fn player_ped_id(context: *mut Context) {
    // SAFETY: the handler as it was (the detour's trampoline), or the mod's before.
    let original: extern "win64" fn(*mut Context) = unsafe { std::mem::transmute(ORIGINAL.load(Ordering::Acquire)) };
    original(context);
    // SAFETY: the handler has just written its two cells there.
    let me = unsafe {
        let results = (*context).results;
        if results.is_null() { return } else { [*results, *results.add(1)] }
    };
    work(me);
}

/// The hooks of the title's functions, and the first call: false, and it stays off.
/// `scripted`: ViceHook runs the work already.
pub(crate) fn install(image: usize, scripted: bool) -> bool {
    IMAGE.store(image, Ordering::Release);
    // SAFETY: once, in a title whose addresses were found.
    unsafe { pins::install(image) };
    if pins_missing() {
        tracing::warn!("off: the end of a save can't be told on this build of the game");
        return false;
    }
    // SAFETY: as above.
    unsafe { police::install(image) };
    if scripted {
        ON.store(true, Ordering::Release);
        return true;
    }
    #[cfg(not(target_os = "linux"))]
    {
        let at = image + PLAYER_PED_ID;
        if at == 0 {
            return false;
        }
        // SAFETY: a whole function of this image, found by its signature.
        if let Err(e) = unsafe { larp_loader::detour_found(at, at + 0x30, player_ped_id as *const () as usize, &ORIGINAL) } {
            tracing::warn!("off: PLAYER_PED_ID is not ours: {e}");
            return false;
        }
    }
    ON.store(true, Ordering::Release);
    true
}

fn pins_missing() -> bool {
    !pins::watched()
}
