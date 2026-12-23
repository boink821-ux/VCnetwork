//! The game's radio on foot, for the Radio app's page. The script side
//! (shopradio.rs) knows the stations and plays them; it goes on playing when
//! the phone is put away.

use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct View {
    /// The stations by name, as on the game's own wheel.
    pub stations: Vec<String>,
    /// The one chosen, and whether it plays (or is about to).
    pub at: usize,
    pub on: bool,
    pub song: String,
    pub volume: u8,
    pub in_vehicle: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    /// Play this one.
    Play(usize),
    Off,
    Volume(u8),
}

static VIEW: Mutex<Option<Arc<View>>> = Mutex::new(None);
static WATCHED: AtomicBool = AtomicBool::new(false);
static ASKED: Mutex<Vec<Ask>> = Mutex::new(Vec::new());

pub fn publish(next: View) {
    {
        let mut v = VIEW.lock().unwrap_or_else(|e| e.into_inner());
        if v.as_deref() == Some(&next) {
            return;
        }
        *v = Some(Arc::new(next));
    }
    // (Never while VIEW is held.)
    super::super::phoneapp::refresh();
}

pub fn view() -> Arc<View> {
    VIEW.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_default()
}

pub fn watch(on: bool) {
    WATCHED.store(on, Ordering::Release);
}

pub fn watched() -> bool {
    WATCHED.load(Ordering::Acquire) && super::phone_page_open()
}

/// Of each sort only the last asked counts.
pub fn ask(a: Ask) {
    let mut all = ASKED.lock().unwrap_or_else(|e| e.into_inner());
    all.retain(|o| matches!(o, Ask::Volume(_)) != matches!(a, Ask::Volume(_)));
    all.push(a);
}

pub fn take_asked() -> Vec<Ask> {
    std::mem::take(&mut *ASKED.lock().unwrap_or_else(|e| e.into_inner()))
}
