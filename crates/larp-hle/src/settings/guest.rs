//! One app of another mod on the phone's home grid. PandaMart holds the
//! phone (its grid, screen and buttons); the other mod registers its name
//! and icon, asks whether it is open, reads the buttons and gives whole
//! pictures of the screen. Nothing here runs until a mod registers.

use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

pub use larp_gpu::phonescreen::GuestIcon;

static ICON: Mutex<Option<Arc<GuestIcon>>> = Mutex::new(None);
static OPEN: AtomicBool = AtomicBool::new(false);
static CLOSE: AtomicBool = AtomicBool::new(false);
/// Buttons pressed and not read yet, oldest first.
static PRESSED: Mutex<Vec<u32>> = Mutex::new(Vec::new());
static SLOT: AtomicU8 = AtomicU8::new(u8::MAX);
static OPENED: AtomicU32 = AtomicU32::new(0);

/// The one place for another app; false when it is taken.
pub fn register(icon: GuestIcon) -> bool {
    let mut at = ICON.lock().unwrap_or_else(|e| e.into_inner());
    if at.is_some() {
        return false;
    }
    tracing::info!("phone guest: {} registered", icon.name);
    *at = Some(Arc::new(icon));
    true
}

pub fn icon() -> Option<Arc<GuestIcon>> {
    ICON.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

pub fn registered() -> bool {
    ICON.lock().unwrap_or_else(|e| e.into_inner()).is_some()
}

pub fn slot() -> Option<u8> {
    Some(SLOT.load(Ordering::Acquire)).filter(|s| *s < 16)
}

/// Where its tile is in the grid now.
pub fn set_slot(slot: Option<u8>) {
    let slot = slot.filter(|s| *s < 16).unwrap_or(u8::MAX);
    let old = SLOT.swap(slot, Ordering::AcqRel);
    if old != slot {
        super::super::phoneapp::release_tile(old);
    }
}

pub fn is_open() -> bool {
    OPEN.load(Ordering::Acquire)
}

/// How often it was opened: a guest that sees another number starts anew.
pub fn times_opened() -> u32 {
    OPENED.load(Ordering::Acquire)
}

pub(in crate::settings) fn set_open(open: bool) {
    if OPEN.swap(open, Ordering::AcqRel) != open {
        PRESSED.lock().unwrap_or_else(|e| e.into_inner()).clear();
        CLOSE.store(false, Ordering::Release);
        if open {
            OPENED.fetch_add(1, Ordering::AcqRel);
        }
        tracing::info!("phone guest: {}", if open { "opened" } else { "closed" });
    }
}

pub(in crate::settings) fn press(act: u32) {
    let mut all = PRESSED.lock().unwrap_or_else(|e| e.into_inner());
    // A guest that stopped reading does not pile them up.
    if act != 0 && all.len() < 16 {
        all.push(act);
    }
}

/// The oldest press not read yet; 0 none.
pub fn next_press() -> u32 {
    let mut all = PRESSED.lock().unwrap_or_else(|e| e.into_inner());
    if all.is_empty() { 0 } else { all.remove(0) }
}

/// The guest wants to leave: done at the next read of the buttons, on the
/// thread that owns the phone's pages.
pub fn ask_close() {
    CLOSE.store(true, Ordering::Release);
}

pub(in crate::settings) fn close_asked() -> bool {
    CLOSE.swap(false, Ordering::AcqRel)
}

/// A whole 512 x 1024 picture (RGBA) for the phone's screen.
pub fn show(picture: Vec<[u8; 4]>) -> bool {
    picture.len() == 512 * 1024 && super::super::phoneapp::show_guest(picture)
}
