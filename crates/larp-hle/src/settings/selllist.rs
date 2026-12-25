//! The vehicles parked in his garages, for the page that sells them. The
//! script side reads them while the page is open and does the sale; the
//! page only names a vehicle and the price it showed.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// The row of the catalogue the page opens from.
pub const ROOT: u32 = 0x474d_0100;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Car {
    /// The one item, not the model.
    pub id: u64,
    pub spec: u32,
    /// Its group, for one that is not of the catalogue; else empty.
    pub group: String,
    pub name: String,
    pub garage: String,
    /// 0: one he called for or drove, in no garage.
    pub bay: usize,
    pub price: u32,
    /// Bought from PandaMart; else the game gave or sold it to him.
    pub ours: bool,
    /// Something is in its trunk: it goes with the vehicle.
    pub cargo: bool,
    /// Why it cannot be sold now.
    pub why: Option<String>,
}

#[derive(Default, Debug, PartialEq, Eq)]
pub struct View {
    /// The garages have been read.
    pub ready: bool,
    pub cars: Vec<Car>,
    /// The free spots in his garages, and all.
    pub spots: (usize, usize),
}

static VIEW: Mutex<Option<Arc<View>>> = Mutex::new(None);
static WATCHED: AtomicBool = AtomicBool::new(false);
static REQUEST: Mutex<Option<(u64, u32)>> = Mutex::new(None);

pub fn publish(next: View) {
    {
        let mut view = VIEW.lock().unwrap_or_else(|e| e.into_inner());
        if view.as_deref() == Some(&next) {
            return;
        }
        *view = Some(Arc::new(next));
    }
    // (As lotlist: never while VIEW is held.)
    super::super::phoneapp::refresh();
}

pub fn view() -> Arc<View> {
    VIEW.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_default()
}

/// How many he sold since the game was started, and for how much.
static SOLD: Mutex<(u32, u64)> = Mutex::new((0, 0));

pub fn sold(price: u32) {
    let mut s = SOLD.lock().unwrap_or_else(|e| e.into_inner());
    *s = (s.0 + 1, s.1 + u64::from(price));
}

pub fn sold_so_far() -> (u32, u64) {
    *SOLD.lock().unwrap_or_else(|e| e.into_inner())
}

/// The page is open: the garages are read again and again.
pub fn watch(on: bool) {
    WATCHED.store(on, Ordering::Release);
    if !on {
        *REQUEST.lock().unwrap_or_else(|e| e.into_inner()) = None;
        take_call();
    }
}

pub fn watched() -> bool {
    WATCHED.load(Ordering::Acquire) && super::phone_page_open()
}

static CALL: Mutex<Option<u32>> = Mutex::new(None);

/// Have the game's Scooter Bros opened at this one (its item).
pub fn call(spec: u32) {
    *CALL.lock().unwrap_or_else(|e| e.into_inner()) = Some(spec);
}

pub fn take_call() -> Option<u32> {
    CALL.lock().unwrap_or_else(|e| e.into_inner()).take()
}

/// Sell this one for this much.
pub fn ask(id: u64, price: u32) {
    *REQUEST.lock().unwrap_or_else(|e| e.into_inner()) = Some((id, price));
}

pub fn take_request() -> Option<(u64, u32)> {
    REQUEST.lock().unwrap_or_else(|e| e.into_inner()).take()
}
