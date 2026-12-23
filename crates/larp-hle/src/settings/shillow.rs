//! Shillow's market and what the player owns, for its pages. The script side
//! (shopshillow.rs) publishes it while the pages are open and does what they
//! ask; the pages only name a property and the price they showed.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

pub use larp_gpu::phonescreen::Sketch;

#[derive(Clone, Debug, PartialEq)]
pub struct Owned {
    pub paid: i64,
    /// All the rent it has paid.
    pub collected: i64,
    /// Days the tenant stays (rented), or until the next one comes.
    pub rented: bool,
    pub days: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Property {
    pub id: u32,
    pub name: &'static str,
    pub area: &'static str,
    /// The place in Florida it is made after.
    pub real: &'static str,
    /// Of a lot, 0 for a home.
    pub acres: f32,
    pub land: bool,
    pub sketch: Sketch,
    pub photo: Option<PathBuf>,
    pub on_map: bool,
    /// Today's price, yesterday's and a week ago's.
    pub price: i64,
    pub before: i64,
    pub week: i64,
    /// A day's rent, 0 for land.
    pub rent: i64,
    /// Prices to today, for the graph.
    pub worth: Vec<f32>,
    pub owned: Option<Owned>,
}

impl Property {
    /// Not for sale until it has its picture.
    pub fn soon(&self) -> bool {
        self.photo.is_none() && self.owned.is_none()
    }

    /// The agent's share of a sale, 5 %.
    pub fn fee(&self) -> i64 {
        fee(self.price)
    }
}

pub fn fee(price: i64) -> i64 {
    price / 20
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask { Buy(u32, i64), Sell(u32, i64), Mark(u32) }

static VIEW: Mutex<Option<Arc<Vec<Property>>>> = Mutex::new(None);
static WATCHED: AtomicBool = AtomicBool::new(false);
static ASKED: Mutex<Option<Ask>> = Mutex::new(None);

pub fn publish(next: Vec<Property>) {
    {
        let mut view = VIEW.lock().unwrap_or_else(|e| e.into_inner());
        if view.as_deref() == Some(&next) {
            return;
        }
        *view = Some(Arc::new(next));
    }
    // (As selllist: never while VIEW is held.)
    super::super::phoneapp::refresh();
}

pub fn view() -> Arc<Vec<Property>> {
    VIEW.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_default()
}

pub fn watch(on: bool) {
    WATCHED.store(on, Ordering::Release);
}

pub fn watched() -> bool {
    WATCHED.load(Ordering::Acquire) && super::phone_page_open()
}

pub fn ask(what: Ask) {
    *ASKED.lock().unwrap_or_else(|e| e.into_inner()) = Some(what);
}

pub fn take_ask() -> Option<Ask> {
    ASKED.lock().unwrap_or_else(|e| e.into_inner()).take()
}
