//! Save and quit, between its page (quitpage.rs) and the script side
//! (shopquit.rs), which has the game saved and closes it.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stage {
    #[default]
    Asks,
    Saving,
    /// The game did not save in time.
    Refused,
    Closing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    Save,
    Leave,
}

static VIEW: Mutex<(Stage, String)> = Mutex::new((Stage::Asks, String::new()));
static ASKED: Mutex<Option<Ask>> = Mutex::new(None);
static WATCHED: AtomicBool = AtomicBool::new(false);

/// The page opens or closes.
pub fn watch(on: bool) {
    WATCHED.store(on, Ordering::Relaxed);
    if on {
        let mut v = VIEW.lock().unwrap_or_else(|e| e.into_inner());
        if v.0 == Stage::Refused {
            v.0 = Stage::Asks;
        }
    }
}

pub fn watched() -> bool {
    WATCHED.load(Ordering::Relaxed)
}

/// The stage, and when the game last saved ("Last saved 40 seconds ago").
pub fn view() -> (Stage, String) {
    VIEW.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

pub fn publish(stage: Stage, saved: String) {
    {
        let mut v = VIEW.lock().unwrap_or_else(|e| e.into_inner());
        if v.0 == stage && v.1 == saved {
            return;
        }
        *v = (stage, saved);
    }
    // (Never while VIEW is held.)
    super::super::phoneapp::refresh();
}

pub fn ask(what: Ask) {
    *ASKED.lock().unwrap_or_else(|e| e.into_inner()) = Some(what);
}

pub fn take_ask() -> Option<Ask> {
    ASKED.lock().unwrap_or_else(|e| e.into_inner()).take()
}
