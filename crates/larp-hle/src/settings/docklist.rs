//! The boats of Dock Tease, for its page (dockpage.rs). The script side
//! (shopdock.rs) keeps them, takes the fee and puts them in the water.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Boat {
    pub key: u32,
    pub name: String,
    /// Where it is, in a few words.
    pub state: String,
    /// What it sells for; 0: not sold here.
    pub sale: u32,
}

#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct View {
    pub ready: bool,
    /// The handling fee of each call.
    pub fee: u32,
    pub boats: Vec<Boat>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Call(u32),
    /// Out of the water and back to storage, for the handling fee.
    Store(u32),
    /// The price the page showed.
    Sell(u32, u32),
}

static VIEW: Mutex<Option<Arc<View>>> = Mutex::new(None);
static WATCHED: AtomicBool = AtomicBool::new(false);
static ASKED: Mutex<Option<Press>> = Mutex::new(None);

pub fn publish(next: View) {
    {
        let mut view = VIEW.lock().unwrap_or_else(|e| e.into_inner());
        if view.as_deref() == Some(&next) {
            return;
        }
        *view = Some(Arc::new(next));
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

pub fn ask(press: Press) {
    *ASKED.lock().unwrap_or_else(|e| e.into_inner()) = Some(press);
}

pub fn take_ask() -> Option<Press> {
    ASKED.lock().unwrap_or_else(|e| e.into_inner()).take()
}
