//! The drug operations' state, for their page (empirepage.rs). The script
//! side (shopphone.rs) keeps it.

use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stand {
    /// Not his: whether he may buy it.
    Theirs(bool),
    /// His, with so many of its gang still to be taught.
    Lesson(u32),
    Runs,
}

/// All of the gang there is to teach.
pub const LESSON: u32 = 8;

#[derive(Clone, Debug, PartialEq)]
pub struct Op {
    pub key: u32,
    pub name: &'static str,
    /// What it makes, more than one of it.
    pub product: &'static str,
    /// Whose place it was.
    pub gang: &'static str,
    pub stand: Stand,
    pub price: i64,
    pub stock: u32,
    pub cap: u32,
    pub supplies: u32,
    pub supply_cap: u32,
    /// The stock's worth at a buyer, and a full stock's.
    pub worth: i64,
    pub most: i64,
    /// Made in an in-game hour.
    pub rate: f32,
    /// Said in place of that where nothing runs by itself.
    pub now: Option<String>,
    /// More about whose it is: that it can be rented, or is.
    pub note: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct View {
    pub ops: Vec<Op>,
    /// "16 pills".
    pub load: Option<String>,
    /// The row that pays in what is owed to him, and how much.
    pub owed: Option<(u32, i64)>,
}

static VIEW: Mutex<Option<Arc<View>>> = Mutex::new(None);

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
