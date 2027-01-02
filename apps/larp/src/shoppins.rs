//! The title's tasks (a person, prop or car being made) the mod holds on to.
//!
//! A held task lives in the title's own pool, and as a save is closed (a load
//! from the pause menu) the title empties its scripts and stops the game with
//! a breakpoint if that pool still has one in it (title+0x3dde8ad, his two
//! crashes of 2026-12-30: 256 places, all else let go). So every hold is
//! written down here, and all of them are let go as the title begins to close
//! its scripts. One let go so is not let go again by whoever asked for it.

use super::{TASK_PIN, TASK_UNPIN};
use crate::modaddr::Addr;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

type Holder = [u64; 4];

/// The title's own end of its scripts: (what), 8 = a save is closed. Runs on
/// the title's main thread, no script running; collects what nobody holds,
/// then looks at the pools [D: title+0x29dfaf0].
const SCRIPTS_END: Addr = Addr(0x29d_faf0);

static HELD: Mutex<Vec<Holder>> = Mutex::new(Vec::new());
static IMAGE: AtomicUsize = AtomicUsize::new(0);
static ORIGINAL: AtomicUsize = AtomicUsize::new(0);

fn held() -> std::sync::MutexGuard<'static, Vec<Holder>> {
    HELD.lock().unwrap_or_else(|e| e.into_inner())
}

/// Takes `h` off the list: whether it was on it.
fn take(list: &mut Vec<Holder>, h: &Holder) -> bool {
    list.iter().position(|x| x == h).map(|i| list.swap_remove(i)).is_some()
}

/// Holds `task` with the title's own pin.
///
/// # Safety
/// On a script thread; `holder` is four cells, `task` a task just made.
pub(crate) unsafe fn hold(image: usize, holder: *mut u64, task: u64) {
    // SAFETY: by contract.
    unsafe {
        let pin: extern "win64" fn(*mut u64, u64) = std::mem::transmute(image + TASK_PIN);
        pin(holder, task);
        let h = *holder.cast::<Holder>();
        if h[0] as u32 != 0 {
            held().push(h);
        }
    }
}

/// Lets go of what `hold` held, once.
///
/// # Safety
/// On a script thread; `holder` is the four cells `hold` filled.
pub(crate) unsafe fn let_go(image: usize, holder: *mut u64) {
    // SAFETY: by contract.
    unsafe {
        if take(&mut held(), &*holder.cast::<Holder>()) {
            let unpin: extern "win64" fn(*mut u64) = std::mem::transmute(image + TASK_UNPIN);
            unpin(holder);
        }
    }
}

/// Whether `holder` still holds its task.
pub(crate) fn holds(holder: &Holder) -> bool {
    held().contains(holder)
}

/// How often a save was closed.
pub(crate) static CLOSED: AtomicU64 = AtomicU64::new(0);

extern "win64" fn scripts_end(what: u32) {
    let image = IMAGE.load(Ordering::Relaxed);
    if what == 8 {
        CLOSED.fetch_add(1, Ordering::Release);
        let all = std::mem::take(&mut *held());
        let unpin = image + TASK_UNPIN;
        if !all.is_empty() && unpin != 0 {
            tracing::info!("pins: the save is closed; {} still being made let go", all.len());
            for mut h in all {
                // SAFETY: the title's own function, on the thread and in the
                // place where it lets go of its own.
                unsafe {
                    let unpin: extern "win64" fn(*mut u64) = std::mem::transmute(unpin);
                    unpin(h.as_mut_ptr());
                }
            }
        }
    }
    // SAFETY: the function as it was (the detour's trampoline).
    let original: extern "win64" fn(u32) = unsafe { std::mem::transmute(ORIGINAL.load(Ordering::Acquire)) };
    original(what);
}

/// Whether [`install`] could place its hook.
pub(crate) fn watched() -> bool {
    ORIGINAL.load(Ordering::Acquire) != 0
}

/// # Safety
/// Once, as the shop's other hooks are placed.
pub(crate) unsafe fn install(image: usize) {
    IMAGE.store(image, Ordering::Relaxed);
    let at = image + SCRIPTS_END;
    if at == 0 {
        return;
    }
    // SAFETY: a whole function of this image, found by its signature.
    match unsafe { larp_loader::detour_found(at, at + 0x30, scripts_end as *const () as usize, &ORIGINAL) } {
        Ok(()) => tracing::info!("pins: the end of the title's scripts is watched"),
        Err(e) => tracing::warn!("pins: the end of the title's scripts is not watched: {e}"),
    }
}

#[test]
fn what_was_held_is_let_go_once() {
    let mut list = vec![[1, 0, 0, 0], [2, 0, 0, 0]];
    assert!(take(&mut list, &[1, 0, 0, 0]));
    assert!(!take(&mut list, &[1, 0, 0, 0]));
    assert_eq!(list, [[2, 0, 0, 0]]);
}
