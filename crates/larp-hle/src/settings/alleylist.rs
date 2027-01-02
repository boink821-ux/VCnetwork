//! Silk Alley, for its page (alleypage.rs). The
//! script side (shopalley.rs) keeps the stock, the bag and the orders.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drug {
    pub at: usize,
    pub name: &'static str,
    /// "113g".
    pub have: String,
    /// What the street pays for one unit, and whether that is a piece.
    pub each: u32,
    pub piece: bool,
    /// Up for sale.
    pub on: bool,
    /// The ways it can be sold; none: just `on`.
    pub ways: Vec<Way>,
}

/// The ways of a lab's stock.
pub const DOOR: usize = 0;
pub const TYRONE: usize = 1;
pub const NORTH: usize = 2;
pub const ADD: usize = 3;

#[derive(Clone, Debug, PartialEq)]
pub struct Way {
    pub id: usize,
    pub name: &'static str,
    pub what: &'static str,
    /// About what a gram brings.
    pub each: u32,
    pub on: bool,
    /// Something to press, not a switch: what its button says. (`on`: it can be.)
    pub tag: Option<String>,
}

/// What the lab's cook is doing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Doing {
    #[default]
    Nobody,
    /// Minutes till the next batch.
    Works(u32),
    Full,
    Dry,
    Shut,
}

/// One of the place's own buttons: to buy or rent it, an upgrade.
#[derive(Clone, Debug, PartialEq)]
pub struct Act {
    pub key: u32,
    pub name: String,
    /// Its price, or how it stands.
    pub value: String,
    pub on: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lab {
    /// Its page in the shop, and those of that one's buttons not wanted here.
    pub key: u32,
    pub skip: Vec<u32>,
    /// (Put in as the page is made, alleypage.rs.)
    pub acts: Vec<Act>,
    /// What is to say of it: how to get it, or what goes on there.
    pub note: String,
    /// La Casita, the meth lab, the acid lab; its drug.
    pub at: usize,
    pub drug: usize,
    pub name: &'static str,
    pub photo: Option<PathBuf>,
    pub owned: bool,
    /// "223g of crack", and what of it the cook made ("84g", or nothing).
    pub have: String,
    pub by_cook: String,
    pub hired: bool,
    pub doing: Doing,
    /// The cook's share in percent.
    pub cut: u32,
    pub supplies: u32,
    pub cap: u32,
    pub coming: u32,
    /// What the supplies are enough for, and what can be bought: (batches,
    /// price).
    pub batches: u32,
    pub loads: Vec<(u32, u32)>,
    /// What lies packed for him.
    pub packed: String,
    /// What can go in the bag: units, and how that is said.
    pub steps: Vec<(u32, String)>,
    pub each: u32,
    pub piece: bool,
    pub ways: Vec<Way>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Place {
    #[default]
    Back,
    Car,
    Away,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bag {
    /// In percent.
    pub full: u8,
    pub place: Place,
    pub lines: Vec<Drug>,
    /// What all of it brings on the street, about, and at once in Key Lento.
    pub street: u64,
    pub whole: u64,
    /// A cook has a share in some of it.
    pub cook: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Order {
    pub id: u32,
    /// "28g of crystal".
    pub what: String,
    /// Its place among the kinds.
    pub kind: usize,
    pub pay: u32,
    pub area: &'static str,
    /// How far off, "0.4 mi".
    pub away: String,
    /// The buyer comes to La Casita.
    pub here: bool,
    /// He is on his way there.
    pub going: bool,
    pub said: [String; 2],
    pub coming: String,
}

/// What he is called from so many percent of respect on, and what that brings.
/// (The marks: phonescreen/ranks.rgba. "Keep the designs but change the
/// names", the owner, 2027-01-01.)
pub const RANKS: [(u32, &str, &str); 8] = [
    (0, "Prospect", "Buys of 57g at most"), (10, "Runner", "84g at most, +2% pay"), (25, "Soldier", "Big jobs, +5% pay"), (40, "Enforcer", "Any size, +8% pay"),
    (55, "Supplier", "Any size, +11% pay"), (70, "Shot Caller", "Any size, +14% pay"), (80, "Underboss", "Any size, +16% pay"), (90, "Kingpin", "Any size, +18% pay"),
];

pub fn rank_of(percent: u32) -> usize {
    RANKS.iter().rposition(|r| percent >= r.0).unwrap_or(0)
}

#[derive(Clone, Default, Debug, PartialEq)]
pub struct View {
    pub ready: bool,
    pub labs: Vec<Lab>,
    pub bag: Option<Bag>,
    /// What is left of what Juan sold him.
    pub rest: Vec<Drug>,
    pub orders: Vec<Order>,
    /// Deals done.
    pub deals: u32,
    /// What he is called, and his respect in percent.
    pub respect: (&'static str, u32),
    /// Owed to him from sales his bank had no room for: the row that pays it
    /// in, and how much (alleypage.rs).
    pub owed: Option<(u32, i64)>,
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
    /// The same for one way of it.
    Way(usize, usize),
    /// At a lab: which of `loads`; a cook hired or let go; so much in the bag,
    /// or back; one of its ways.
    Supplies(usize, usize),
    Cook(usize),
    /// One of a place's own buttons (the shop's row).
    Place(u32),
    Pack(usize, u32),
    Unpack(usize),
    Lab(usize, usize),
    /// The way to Key Lento on the map.
    Whole,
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
