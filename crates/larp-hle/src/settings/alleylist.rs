//! Silk Alley, for its page (alleypage.rs). The
//! script side (shopalley.rs) keeps the stash and the orders.

use std::sync::{Arc, Mutex};

#[derive(Clone, Debug, PartialEq)]
pub struct Drug {
    pub at: usize,
    pub name: &'static str,
    pub dot: u32,
    /// "113g".
    pub have: String,
    /// What the street pays for one unit, and whether that is a piece.
    pub each: u32,
    pub piece: bool,
    /// Up for sale.
    pub on: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Order {
    pub id: u32,
    /// "28g of crystal".
    pub what: String,
    pub dot: u32,
    pub pay: u32,
    pub area: &'static str,
    /// How far off, "0.4 mi".
    pub away: String,
    /// He is on his way there.
    pub going: bool,
    pub said: [String; 2],
    pub coming: String,
}

#[derive(Clone, Default, Debug, PartialEq)]
pub struct View {
    pub ready: bool,
    pub stash: Vec<Drug>,
    pub orders: Vec<Order>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    Go,
    Drop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    /// Up for sale or not.
    Switch(usize),
    Order(u32, Ask),
}

static VIEW: Mutex<Option<Arc<View>>> = Mutex::new(None);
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

pub fn ask(press: Press) {
    *ASKED.lock().unwrap_or_else(|e| e.into_inner()) = Some(press);
}

pub fn take_ask() -> Option<Press> {
    ASKED.lock().unwrap_or_else(|e| e.into_inner()).take()
}
