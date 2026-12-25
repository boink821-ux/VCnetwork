//! The drug empire (drug-empire engineer, 2026-12-11; notes in
//! `phone-mod\EMPIRE.md`): production sites bought from the phone shop,
//! supplies turned into product over in-game time, the product loaded at
//! the site and sold at a buyer elsewhere (more the farther it is carried)
//! or, for less, back at the site; upgrades per site. Fictional in-game
//! gameplay for the single-player story mode.
//!
//! Merged onto the businesses' framework (2026-12-11; the stand-ins of
//! branch phone-mod-empire, d7b491d, are gone):
//! - the state is kept PER STORY SAVE by `modsave` (lines `e ...`), written
//!   when the title commits a save and read when it loads one, so loading an
//!   older save brings back that save's empire;
//! - money moves only through `shopmoney`, the title's own add request
//!   (purchases are charged, sales paid in); what does not come in of a sale
//!   (a full account) is kept OWED and paid with A, A on "Empire: summary";
//! - the gate: the empire's rows are listed, and operations sold, only to a
//!   player who owns at least one of the mod's businesses (business.rs; a
//!   home does not count);
//! - lines at the spots go through `shopprompt`, blips through `shopmap`,
//!   the clock through `shopclock`.
//!
//! Everything here runs on the shop's PLAYER_PED_ID hook (a script thread,
//! inside a native call; `shop.rs`), only with `LARP_SHOP=1`, and only on
//! build 1794606036 (`shopnames::build_check`). `LARP_EMPIRE=0` turns it off.
//!
//! Places are map points of CptnTrainer's map data (CC BY 4.0; upstream
//! GTAVIMap by Jean Ropke), group `illegal_operations`, and the game's own
//! "Criminal Front" blips (run 91's blip dump); no code of CptnTrainer's is
//! used here.
//!
//! Test switches (environment; times as `shopgoto::moment`: seconds after
//! the hook's first call, or `w<s>` after the world began):
//! - `LARP_EMPIRE_ASK=<what>@<t>|...`: as A, A on that empire row. `<what>`:
//!   `buy:<n>`, `supplies:<n>`, `equipment:<n>`, `staff:<n>`, `security:<n>`,
//!   `summary` (`<n>` = operation 1..7).
//! - `LARP_EMPIRE_GOTO=<where>@<t>|...`: the player is put at `op:<n>` (its
//!   spot) or `sell:<n>` (buyer 1..6) or `x,y,z[,h]`.
//! - `LARP_EMPIRE_SHOTS=<t>|...`: frames asked for then (with `LARP_CAPTURE`).
//! - `LARP_EMPIRE_KILL=<t>`: the player's health set to 0 then (a death test:
//!   a carried load is lost).
//! - `LARP_EMPIRE_TIME_SCALE=<f>`: in-game minutes count `<f>` times.
//! - `LARP_EMPIRE_GATE=0`: no business needed.
//! - `LARP_EMPIRE_HEAT=0|1|force`: a wanted level at a sale (default 1:
//!   [`heat_percent`] of sales at a buyer; `force`: every one).
//! - `LARP_EMPIRE_FREE=1`: the empire's prices are free (as the shop's price
//!   row "free").
//! - The clock: `shopclock` (`LARP_CLOCK_ADVANCE`, `LARP_EMPIRE_ADVANCE`).

use crate::shopbrian::Says;
use crate::modaddr::Addr;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use larp_hle::settings::shop as menu;

use crate::shop::call;
use crate::shopconfig::{self as cfg, K};
use crate::shopmoney::{Ask, daily, money, vault};
use crate::shopprompt::Source;

// ---------------------------------------------------------------------------
// Natives (offsets from the image start, build 1794606036).
// ---------------------------------------------------------------------------

const GET_ENTITY_COORDS: Addr = Addr(0x3c0_9d00);
const SET_ENTITY_COORDS: Addr = Addr(0x3c1_3760);
const SET_ENTITY_HEADING: Addr = Addr(0x3c1_3b80);
/// SET_ENTITY_HEALTH (entity 2 cells, health, source entity 2 cells, two
/// flags) [D: all01, the handler passes cells 0-1, 2, 3-4, 5, 6].
const SET_ENTITY_HEALTH: Addr = Addr(0x3c1_3be0);
const REQUEST_COLLISION_AT_COORD: Addr = Addr(0x446_9e80);
const INVENTORY_ID_FROM_PED: Addr = Addr(0x3e8_a2d0);
const IN_ANY_VEHICLE: Addr = Addr(0x4bf_5e90);
/// IS_PED_DEAD_OR_DYING (ped 2 cells, a flag) [D: emp02, the handler copies
/// the two cells only]; IS_PLAYER_BEING_ARRESTED (ped 2 cells, int) [D].
const DEAD_OR_DYING: Addr = Addr(0x4bd_0030);
const BEING_ARRESTED: Addr = Addr(0x3e8_bb00);
/// IS_PED_BEING_ARRESTED, IS_PED_CUFFED (entity 2 cells) [names list]: an
/// arrest seen from the ped's side too.
const PED_BEING_ARRESTED: Addr = Addr(0x44c_0500);
const PED_CUFFED: Addr = Addr(0x44c_05e0);
/// LAW: VI_RAISE_PLAYER_WANTED_LEVEL(ped 2 cells, level), GET_PLAYER_WANTED_LEVEL(ped 2 cells).
const RAISE_WANTED: Addr = Addr(0x3e9_1db0);
const GET_WANTED: Addr = Addr(0x3e8_85a0);

/// The sprites and label of the game's "Criminal Front" blips (run 91's
/// pool dump): operations and buyers look like the game's own (run 184).
pub(crate) const OP_SPRITE: u32 = 0x944e_8c34;
/// (It was blip_gang_san4san, a gang's logo: nothing said "buyer" to
/// the owner, 2026-12-23.)
const SELL_SPRITE: u32 = crate::shop::joaat(b"blip_tips_cash");
/// The operations' own icon (the owner's choice of 2026-12-23).
const DRUGS_SPRITE: u32 = crate::shop::joaat(b"blip_tips_drugs");
const FRONT_LABEL: u32 = 0x42cc_fd62;

// ---------------------------------------------------------------------------
// THE NUMBERS. One table; EMPIRE.md carries the same with the reasoning.
// ---------------------------------------------------------------------------

/// One operation (a production site).
pub(crate) struct Op {
    /// The shop row's name and the prompts'.
    pub(crate) name: &'static str,
    /// Plural and singular forms of the corresponding game item.
    pub(crate) product: &'static str,
    pub(crate) one: &'static str,
    /// Where the player stands to load / sell (x, y, z, heading in radians).
    pub(crate) spot: [f32; 4],
    /// Price of the operation, cash. (Each number is shopconfig's; read
    /// with the methods of the same name.)
    pub(crate) price: K,
    /// Product units made per in-game hour while supplies last.
    pub(crate) rate: K,
    /// Most product units held.
    pub(crate) cap: K,
    /// Most supply units held; one supply unit makes one product unit.
    pub(crate) supply_cap: K,
    /// Cash per supply unit (bought from the phone).
    pub(crate) supply_cost: K,
    /// Cash per product unit at a buyer, before the distance bonus.
    pub(crate) unit: K,
}

impl Op {
    pub(crate) fn price(&self) -> i64 {
        cfg::int(self.price)
    }
    pub(crate) fn rate(&self) -> f32 {
        cfg::get(self.rate) as f32
    }
    pub(crate) fn cap(&self) -> u32 {
        cfg::int(self.cap) as u32
    }
    pub(crate) fn supply_cap(&self) -> u32 {
        cfg::int(self.supply_cap) as u32
    }
    pub(crate) fn supply_cost(&self) -> i64 {
        cfg::int(self.supply_cost)
    }
    pub(crate) fn unit(&self) -> i64 {
        cfg::int(self.unit)
    }
}

/// Append only. Saves, inventory, map pins and upgrades use these indices.
/// The original five sites use CptnTrainer's illegal_operations map points
/// (CC BY 4.0). The warehouse yards come from a local game survey. The
/// title runs 5,000 ms per game minute (run 180), so a game hour is 5 real
/// minutes and a full stock takes 5 to 8 game hours (25 to 40 minutes).
pub(crate) const OPS: [Op; 9] = [
    // A trailer: Kingfishers' Sunrise RV Park, the far south-west. The spot and the pile are in the open shed, where the
    // owner stood to show them (2026-12-23; they were in the road before).
    Op { name: "Sunrise RV Park Trailer", product: "pills", one: "pill", spot: [-3490.90, -4483.05, 3.0, 0.0], price: K::OP_TRAILER_PRICE, rate: K::OP_TRAILER_RATE, cap: K::OP_TRAILER_CAP, supply_cap: K::OP_TRAILER_SUPPLY_CAP, supply_cost: K::OP_TRAILER_SUPPLY_COST, unit: K::OP_TRAILER_UNIT },
    // A grow house: M7's weed grow, the far north. The map point (-1383.70, 7131.30) is on a greenhouse roof (run
    // 527's frames: the pile lay on its tarp); the spot is the open yard south of the greenhouses (run 531: ground
    // z 31.17 at -1383.70 7122.95, free floor round it).
    Op { name: "Northern Weed Grow", product: "bags of weed", one: "bag of weed", spot: [-1384.50, 7121.50, 32.2, 0.0], price: K::OP_GROW_PRICE, rate: K::OP_GROW_RATE, cap: K::OP_GROW_CAP, supply_cap: K::OP_GROW_SUPPLY_CAP, supply_cost: K::OP_GROW_SUPPLY_COST, unit: K::OP_GROW_UNIT },
    // A warehouse: Kolt & Associates' June Warehouse, Port Gellhorn.
    Op { name: "June Warehouse", product: "half bricks of cocaine", one: "half brick of cocaine", spot: [-6500.52, 3558.10, 6.0, 0.0], price: K::OP_WAREHOUSE_PRICE, rate: K::OP_WAREHOUSE_RATE, cap: K::OP_WAREHOUSE_CAP, supply_cap: K::OP_WAREHOUSE_SUPPLY_CAP, supply_cost: K::OP_WAREHOUSE_SUPPLY_COST, unit: K::OP_WAREHOUSE_UNIT },
    // A lab: The Final Chapter's Farm Fix Meth Lab, Ambrosia's farmland. It makes the game's Ecstasy item (the
    // game has no crystal item an operation could make).
    Op { name: "Farm Fix Lab", product: "bags of ecstasy", one: "bag of ecstasy", spot: [-1200.57, 3728.34, 35.43, 0.0], price: K::OP_LAB_PRICE, rate: K::OP_LAB_RATE, cap: K::OP_LAB_CAP, supply_cap: K::OP_LAB_SUPPLY_CAP, supply_cost: K::OP_LAB_SUPPLY_COST, unit: K::OP_LAB_UNIT },
    // A boat dock: La Polilla Negra's Palmer Fishing Warehouse, the Grassrivers coast.
    Op { name: "Palmer Fishing Dock", product: "kilos of cocaine", one: "kilo of cocaine", spot: [-5355.67, -3131.72, 4.0, 0.0], price: K::OP_DOCK_PRICE, rate: K::OP_DOCK_RATE, cap: K::OP_DOCK_CAP, supply_cap: K::OP_DOCK_SUPPLY_CAP, supply_cost: K::OP_DOCK_SUPPLY_COST, unit: K::OP_DOCK_UNIT },
    // Open ground by the loading bays, clear of the parked forklifts and heavy machinery.
    Op { name: "Westline Warehouse", product: "bottles of cannabis vape oil", one: "bottle of cannabis vape oil", spot: [-4381.25, -250.50, 13.12, 0.90], price: K::OP_WESTLINE_PRICE, rate: K::OP_WESTLINE_RATE, cap: K::OP_WESTLINE_CAP, supply_cap: K::OP_WESTLINE_SUPPLY_CAP, supply_cost: K::OP_WESTLINE_SUPPLY_COST, unit: K::OP_WESTLINE_UNIT },
    Op { name: "Northwood Sawmill", product: "skimmed bricks of cocaine", one: "skimmed brick of cocaine", spot: [-4019.90, 6880.00, 100.40, std::f32::consts::PI], price: K::OP_NORTHWOOD_PRICE, rate: K::OP_NORTHWOOD_RATE, cap: K::OP_NORTHWOOD_CAP, supply_cap: K::OP_NORTHWOOD_SUPPLY_CAP, supply_cost: K::OP_NORTHWOOD_SUPPLY_COST, unit: K::OP_NORTHWOOD_UNIT },
    // The old camper on the beach south of Cottonmouth Lake (the owner's place, 2026-12-23). The spot is before its
    // stove, where he stood to show it (-3840.30 -4955.15 3.39, facing it, his log; read off his map at first, the
    // line stood in the toilet).
    Op { name: "Cottonmouth Meth Lab", product: "bags of crystal", one: "bag of crystal", spot: [-3840.40, -4955.20, 3.39, 1.66], price: K::OP_COTTON_PRICE, rate: K::OP_COTTON_RATE, cap: K::OP_COTTON_CAP, supply_cap: K::OP_COTTON_SUPPLY_CAP, supply_cost: K::OP_COTTON_SUPPLY_COST, unit: K::OP_COTTON_UNIT },
    // The lab behind the Moonstone Boutique (Art & Alice), Key Lento, where the mission Lab Fees takes the acid (the
    // owner's place, 2026-12-24). The spot is at the bench with the flask, where he stood facing it (his log).
    Op { name: "Acid Lab", product: "sheets of acid", one: "sheet of acid", spot: [-2950.66, -6365.53, 3.13, 4.739], price: K::OP_ACID_PRICE, rate: K::OP_ACID_RATE, cap: K::OP_ACID_CAP, supply_cap: K::OP_ACID_SUPPLY_CAP, supply_cost: K::OP_ACID_SUPPLY_COST, unit: K::OP_ACID_UNIT },
];

/// Whether operation `i` is still sold. The weed grow, the June Warehouse, the
/// lab and the dock were taken off (the owner's word, 2026-12-23): each has a
/// gang of the title's about it, and only the RV park's was ever tried. They
/// keep their places in `OPS` for the saves and for goods still carried.
pub(crate) const fn listed(i: usize) -> bool {
    !matches!(i, 1..=4)
}

/// The lab: nothing is made there by itself. He cooks at the stove, all the
/// supplies at once, and the bags lie outside when it is done (the owner's
/// word, 2026-12-23).
pub(crate) const LAB: usize = 7;
pub(crate) const ACID: usize = 8;

/// A place where he makes a batch by hand: what differs from one to the next.
pub(crate) struct Lab {
    pub(crate) op: usize,
    /// The product in one word, and what he does to it: "Hold Y   Cook crystal".
    short: &'static str,
    verb: &'static str,
    doing: &'static str,
    /// What he works at, and what the police search.
    pub(crate) bench: &'static str,
    place: &'static str,
    /// Chance (percent) that somebody calls the police over a batch in clear
    /// air, and what each batch whose smell still hangs there adds.
    smell: [u32; 2],
    /// The floor under a bag.
    floor: f32,
}

pub(crate) const LABS: [Lab; 1] = [
    Lab { op: LAB, short: "crystal", verb: "Cook", doing: "Cooking", bench: "stove", place: "camper", smell: [SMELL_FIRST, SMELL_MORE], floor: LAB_FLOOR },
];

pub(crate) fn lab(i: usize) -> Option<&'static Lab> {
    LABS.iter().find(|l| l.op == i)
}

/// The smoke of a cook, in the in-game minutes it takes to clear, and the most
/// there is of it: each cook on the heels of another is likelier to be told on.
const SMOKE_COOK: u32 = 120;
const SMOKE_MOST: u32 = 480;
/// Chance (percent) that somebody calls the police over a cook in clear air,
/// and what is added for each cook whose smoke still hangs there.
const SMELL_FIRST: u32 = 15;
const SMELL_MORE: u32 = 15;
/// From the call until the police are there, and how near he must be then to
/// be the one they are after (else they take what they find).
const COPS_MS: u64 = 15_000;
const COPS_NEAR: f32 = 150.0;
/// The camper's floor under a bag: he stands 1.03 m over what lies on the
/// ground (his log, 14 bags), at 3.39 in there. Given, not looked for: the
/// bags may be made before the camper's inside is there to stop them.
const LAB_FLOOR: f32 = 2.36;
/// Just above the acid lab's floor (he stood at 3.13 there); the bags are set down on it from here.
const ACID_FLOOR: f32 = 2.16;
/// How near the stove its line shows.
const STOVE_NEAR: f32 = 1.2;

/// A buyer: where the player sells what he carries.
pub(crate) struct SellPoint {
    pub(crate) name: &'static str,
    pub(crate) spot: [f32; 3],
}

/// The buyer: one, before the shutter of the Scuttlebutt Drive garage in Key
/// Lento (the owner's place, 2026-12-23, read off his map to a few metres; the
/// door is the garage's mark in shopentry.rs). There were six, on the game's
/// "Criminal Front" points: gangs stand on those, and shot him as he sold.
pub(crate) const SELL_POINTS: [SellPoint; 1] = [
    SellPoint { name: "Key Lento buyer", spot: [-2327.05, -5701.24, 4.37] },
];
/// How near the buyer's place the line shows.
const BUYER_NEAR: f32 = 5.0;
/// The buyer's row under Underworld: where he is, and his waypoint.
pub(crate) const BUYER_ROW: u32 = SELL_KEY;
pub(crate) const BUYER_ABOUT: &str = "The cartel uses this garage on Scuttlebutt Drive in Key Lento as a drop-off. Bring your Stash Bag to the shutter door and hold Y to leave everything in it. They'll wire you the money. They take jewelry and marked bills too, and they keep the bag.";

// The shares, effects, raids and heat below are shopconfig's (section
// "empire"); each reads its key.
/// Share of the buyer's price paid when the load is sold back at an
/// operation (the fallback).
fn at_site_share() -> f64 { cfg::share(K::AT_SITE_PERCENT) }
/// Bonus per km carried (straight line, operation -> buyer), and its most.
fn bonus_per_km() -> f64 { cfg::share(K::BONUS_PER_KM_PERCENT) }
fn bonus_most() -> f64 { cfg::share(K::BONUS_MOST_PERCENT) }
/// Upgrades: price as a share of the operation's, and their effect.
fn equipment_share() -> f64 { cfg::share(K::EQUIPMENT_PRICE_PERCENT) }
fn equipment_rate() -> f32 { cfg::share(K::EQUIPMENT_RATE_PERCENT) as f32 }
fn staff_share() -> f64 { cfg::share(K::STAFF_PRICE_PERCENT) }
fn staff_cap() -> f32 { cfg::share(K::STAFF_ROOM_PERCENT) as f32 }
fn security_share() -> f64 { cfg::share(K::SECURITY_PRICE_PERCENT) }
/// A raid when stock has been full this many in-game hours: it takes this
/// share of the stock (never with security).
fn raid_after_hours() -> i64 { cfg::int(K::RAID_AFTER_HOURS) }
fn raid_share() -> f64 { cfg::share(K::RAID_PERCENT) }
/// Chance (percent) of a wanted level at a sale at a buyer; security halves
/// it for loads from that operation. Its level.
pub(crate) fn heat_percent() -> u32 { cfg::int(K::HEAT_PERCENT) as u32 }
fn heat_level() -> u64 { cfg::int(K::HEAT_STARS) as u64 }
/// How near (flat metres) a spot must be, and the most height between.
const NEAR: f32 = 3.0;
const NEAR_Z: f32 = 4.0;

/// The empire's catalogue keys: 0xe3e0_0000 | operation << 4 | action
/// (no item of the title's database has one of these: checked in run 180).
const KEY_BASE: u32 = 0xe3e0_0000;
const KEY_MASK: u32 = 0xffff_0000;
const SUMMARY: u32 = KEY_BASE | 0xfff0;
/// The buyers' blips' keys (not rows).
const SELL_KEY: u32 = KEY_BASE | 0xf000;
/// The acid lab's own: rented from Brian, given back to him, sold (the owner's
/// wish, 2026-12-24; the meth trailer is only bought).
const RENT: usize = 5;
const LEAVE: usize = 6;
const SELL: usize = 7;
/// Days owed after which Brian takes it back.
const RENT_LATE: i64 = 3;
/// How far off he must be: its door locks behind him.
const DOOR_CLEAR: f32 = 40.0;
const ACTIONS: [&str; 5] = ["buy", "supplies", "equipment", "staff", "security"];

/// Operation `op`'s product for `n` units: "1 kilo of cocaine", "16 pills".
fn units(op: usize, n: u32) -> String {
    if n == 1 { format!("1 {}", OPS[op].one) } else { format!("{n} {}", OPS[op].product) }
}

/// Units carried of each operation's product (in the order of OPS), as the
/// game counts its items.
type Goods = [u32; OPS.len()];

/// The products in `g` that are carried.
fn kinds(g: &Goods) -> usize {
    g.iter().filter(|&&n| n > 0).count()
}

/// "3 pills", "3 pills and 1 kilo of cocaine", "a, b and c".
fn goods_text(g: &Goods) -> String {
    let parts: Vec<String> = (0..OPS.len()).filter(|&k| g[k] > 0).map(|k| units(k, g[k])).collect();
    match parts.len() {
        0 => "nothing".to_owned(),
        1 => parts[0].clone(),
        n => format!("{} and {}", parts[..n - 1].join(", "), parts[n - 1]),
    }
}

/// What all of `g` fetches at buyer `sell` (each product with the bonus of
/// its own operation's distance), or back at an operation (`None`).
fn goods_value(g: &Goods, sell: Option<usize>) -> i64 {
    (0..OPS.len())
        .filter(|&k| g[k] > 0)
        .map(|k| {
            let l = Load { op: k, units: g[k] };
            sell.map_or_else(|| site_value(l), |j| sale_value(l, j).0)
        })
        .sum()
}

/// The best all of `g` fetches at any buyer.
fn goods_best(g: &Goods) -> i64 {
    (0..SELL_POINTS.len()).map(|j| goods_value(g, Some(j))).max().unwrap_or(0)
}

/// What a purchase is, for the player: the operation, its supplies, or an
/// upgrade of it.
fn thing(op: usize, action: usize) -> String {
    match action {
        0 => OPS[op].name.to_owned(),
        _ => format!("{} for {}", ACTIONS[action], OPS[op].name),
    }
}

/// `s` with its first letter in capitals (a sentence's start).
fn first_up(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
}

fn key(op: usize, action: usize) -> u32 {
    KEY_BASE | (op as u32) << 4 | action as u32
}

/// Whether `key` is one of the empire's rows.
pub(crate) fn is_ours(key: u32) -> bool {
    key & KEY_MASK == KEY_BASE
}

fn off_by_switch() -> bool {
    std::env::var("LARP_EMPIRE").as_deref() == Ok("0")
}

/// The empire's rows for the shop's list: a summary, then per operation
/// its row, supplies and the three upgrades. Named again at run time.
pub(crate) fn rows() -> Vec<menu::Entry> {
    if off_by_switch() {
        return Vec::new();
    }
    let mut v = vec![menu::Entry { key: SUMMARY, name: "Empire: summary".to_owned() }];
    for (i, op) in OPS.iter().enumerate().filter(|(i, _)| listed(*i)) {
        v.push(menu::Entry { key: key(i, 0), name: format!("Empire: {} ({}) {}", op.name, op.product, money(op.price())) });
        for (a, what) in ACTIONS.iter().enumerate().skip(1) {
            v.push(menu::Entry { key: key(i, a), name: format!("  {} {what}", op.name) });
        }
        if i == ACID {
            v.extend([(RENT, "rent"), (LEAVE, "give back"), (SELL, "sell")].map(|(a, what)| menu::Entry { key: key(i, a), name: format!("  {} {what}", op.name) }));
        }
    }
    v.push(menu::Entry { key: BUYER_ROW, name: format!("Buyer: {}", SELL_POINTS[0].name) });
    v
}

fn all_keys() -> Vec<u32> {
    rows().iter().map(|e| e.key).collect()
}

// ---------------------------------------------------------------------------
// The empire's state.
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Default, PartialEq, Debug)]
struct OpState {
    owned: bool,
    supplies: u32,
    stock: u32,
    /// Production progress toward the next unit, thousandths.
    progress: u32,
    equipment: bool,
    staff: bool,
    security: bool,
    /// In-game minute since which stock has been full (0 not full).
    full_since: i64,
    /// The gang there has been cleared out (only the first `GANGS`).
    cleared: bool,
    /// Units on the stove (only the lab's); `progress` is then how far the
    /// whole batch is.
    cooking: u32,
    /// The smoke over the lab, in in-game minutes until it is gone.
    smoke: u32,
    /// Shut by the police: in-game minutes until it opens again.
    shut: u32,
    /// Rented (the acid lab, from Brian): the last day of the title's paid or
    /// owed for (0: not rented), and what he owes.
    rent_day: i64,
    rent_owed: i64,
    /// What he paid when he bought it.
    paid: i64,
}

/// The first operations are a gang's when bought: they are the player's to use
/// once he has cleared them out (shoppalmer.rs counts).
pub(crate) const GANGS: usize = 5;
/// Whether a gang must be taught a lesson before its place is his. Taken out
/// at the owner's word (2026-12-23): the gang works for him once he has paid.
pub(crate) const LESSONS: bool = false;

/// Whose an operation is, as the maker thread may read it at any time: the
/// state is often busy, and for that moment the gang must not be told that he
/// is a stranger again.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Whose {
    /// Not bought (or no save yet).
    Theirs,
    /// Bought, its gang still to be taught a lesson.
    Held,
    His,
}

static WHOSE: [std::sync::atomic::AtomicU8; OPS.len()] = [const { std::sync::atomic::AtomicU8::new(0) }; OPS.len()];

/// Whether the acid lab's front door is open to him: once it is his.
pub(crate) fn acid_open() -> bool {
    whose(ACID) == Whose::His
}

pub(crate) fn whose(i: usize) -> Whose {
    if !crate::modsave::ready() {
        return Whose::Theirs;
    }
    let Some(kept) = WHOSE.get(i) else { return Whose::Theirs };
    if let Ok(guard) = STATE.try_lock() {
        kept.store(guard.as_ref().and_then(|e| e.ops.get(i)).map_or(0, |s| if !s.owned { 0 } else if s.held(i) { 1 } else { 2 }), Ordering::Relaxed);
    }
    match kept.load(Ordering::Relaxed) {
        0 => Whose::Theirs,
        1 => Whose::Held,
        _ => Whose::His,
    }
}

impl OpState {
    fn held(&self, i: usize) -> bool {
        LESSONS && self.owned && i < GANGS && !self.cleared
    }
}

impl OpState {
    /// Puts what the supplies and the room allow on the stove; how many.
    fn cook(&mut self, op: &Op) -> u32 {
        let n = self.can_cook(op);
        self.supplies -= n;
        self.cooking += n;
        self.progress = 0;
        n
    }

    /// Chance (percent) that the next cook is told on.
    fn smell(&self, l: &Lab) -> u32 {
        let c = l.smell[0] + l.smell[1] * self.smoke.min(SMOKE_MOST) / SMOKE_COOK;
        if self.security { c / 2 } else { c }
    }

    /// A batch is done and he has nothing to carry it in.
    fn wants_bag(&self, has: bool) -> bool {
        self.cooking == 0 && self.stock > 0 && !has
    }

    /// The stove off before its time: half of the batch is good.
    fn kill(&mut self) -> u32 {
        let n = self.cooking / 2;
        self.stock += n;
        (self.cooking, self.progress) = (0, 0);
        n
    }

    fn can_cook(&self, op: &Op) -> u32 {
        if self.cooking > 0 { 0 } else { self.supplies.min(self.cap(op).saturating_sub(self.stock)) }
    }

    /// Real seconds until `units` more are made, by fives (as the clock runs here).
    fn wait(&self, op: &Op, units: u32) -> u32 {
        let left = (f64::from(units) - f64::from(self.progress) / 1000.0).max(0.0);
        let seconds = left / f64::from(self.rate(op)).max(0.01) * 60.0 * f64::from(crate::shopclock::minute_ms()) / 1000.0;
        ((seconds / 5.0).round() as u32).max(1) * 5
    }

    /// "5 hours", in-game.
    fn shut_text(&self) -> String {
        match self.shut.div_ceil(60) {
            0 | 1 => "an hour".to_owned(),
            n => format!("{n} hours"),
        }
    }

    /// The line at the acid lab's bench. The sheets lie on the floor as they are
    /// made; with a bag on him, Y is the game's, to pick them up.
    fn bench_line(&self, op: &Op, bag: bool) -> String {
        match self.stock {
            1.. if !bag => "Hold Y   Take a Stash Bag".to_owned(),
            1.. => String::new(),
            0 if self.shut > 0 => format!("The cops shut your lab down. It opens again in {}.", self.shut_text()),
            0 if self.supplies > 0 => format!("Making acid. The next sheet takes {} seconds.", self.wait(op, 1)),
            0 => "You're out of supplies. Order more on your phone.".to_owned(),
        }
    }

    /// The line at the stove.
    fn stove_line(&self, l: &Lab) -> String {
        let op = &OPS[l.op];
        if self.cooking > 0 {
            return format!("{} {}. {} seconds left.", l.doing, units(l.op, self.cooking), self.wait(op, self.cooking));
        }
        match self.can_cook(op) {
            0 if self.stock > 0 => format!("Pick up the {} first.", op.product),
            0 => "You're out of supplies. Order more on your phone.".to_owned(),
            n => format!("Hold Y   {} {} ({}, {} seconds)", l.verb, l.short, units(l.op, n), self.wait(op, n)),
        }
    }

    // (Rooms with the bigger stockroom upgrade: business::upgrades.)
    fn cap(&self, op: &Op) -> u32 {
        let base = if self.staff { op.cap() as f32 * staff_cap() } else { op.cap() as f32 };
        (base * crate::business::upgrades::stock_scale(op)) as u32
    }

    fn rented(&self) -> bool {
        self.owned && self.rent_day > 0
    }

    fn supply_cap(&self, op: &Op) -> u32 {
        let base = if self.staff { op.supply_cap() as f32 * staff_cap() } else { op.supply_cap() as f32 };
        (base * crate::business::upgrades::stock_scale(op)) as u32
    }

    fn rate(&self, op: &Op) -> f32 {
        if self.equipment { op.rate() * equipment_rate() } else { op.rate() }
    }
}

/// What the player carries: from operation `op`, `units` of its product.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Load {
    op: usize,
    units: u32,
}

/// A money request of the empire's under way.
enum Pending {
    /// Operation `i`'s row `action` paid; `units` of supplies for action 1.
    Buy { i: usize, action: usize, price: i64, units: u32 },
    /// Products sold (`sold` units, `paid` cash each), `value` in all: at
    /// buyer `buyer`, or back at operation `site`; `km` carried each.
    Sell { sold: Goods, paid: [i64; OPS.len()], value: i64, buyer: Option<usize>, site: usize, km: [f64; OPS.len()] },
    /// The whole stash left at the garage (shopfence.rs); `goods`: the
    /// empire's own products in it.
    Stash { value: i64, goods: Goods },
    /// What was owed, paid in.
    Owed { amount: i64 },
}

struct Job {
    ticket: u64,
    what: Pending,
}

enum Transfer {
    Idle,
    Pending(vault::Receipt),
    Held,
}

/// The empire's numbers (kept per save) and its run-time state.
struct Empire {
    ops: [OpState; OPS.len()],
    load: Option<Load>,
    /// The in-game minute production was last counted to (-1 never).
    last_minute: i64,
    earned: i64,
    spent: i64,
    sales: i64,
    /// Sale money that did not come in (a full account): paid in later.
    owed: i64,
    /// Cash already earned on the island order. Each operation's share
    /// stays here until its courier reaches the safe, even across loads.
    island_pending: [i64; OPS.len()],
    island_safe: i64,
    transfer: Transfer,
    // Not kept:
    /// Scaled minutes not yet given to production (a test's fast clock).
    scaled_carry: f64,
    job: Option<Job>,
    /// Every product carried, from the game's items (`load` is the first).
    goods: Goods,
    /// The rows' names last given to the menu, and whether they are hidden.
    shown: Vec<(u32, String)>,
    hidden: Option<bool>,
    /// The spot the line is for: (kind, index); kind 0 op, 1 buyer.
    at: Option<(u8, usize)>,
    /// After an action at a spot: its line, until then.
    said: Option<(String, Instant)>,
    asks: Vec<(String, u64, bool)>,
    gotos: Vec<(String, u64, bool)>,
    shot_times: Vec<(u64, bool)>,
    kill: Option<(u64, bool)>,
    scale: f64,
    gate: bool,
    heat: u8,
    next_count_ms: u64,
    next_piles_ms: u64,
    next_rows_ms: u64,
    shots: Vec<u64>,
    sales_seed: u32,
    /// A load into or a sale out of the player's bag under way (shopbag.rs).
    bag: Option<(u64, BagJob)>,
    /// The player died or was arrested carrying stock: (the load, when).
    lost: Option<(Load, u64, bool)>,
    /// The load the state file had, watched against the items for 20 s
    /// after the load (the game moves the bag off the player a few seconds
    /// into the world, run 135): (the load, until when; 0 not started).
    restored: Option<(Load, u64)>,
    /// The product items the player held when last near each operation's
    /// pile (none while away): a rise there is a pickup from the pile.
    pile_seen: [Option<i64>; OPS.len()],
    /// How far the cook is when somebody calls the police, when they are
    /// there, and a line for him wherever he is (until when).
    call_at: [Option<u32>; LABS.len()],
    cops_at: [Option<u64>; LABS.len()],
    /// The acid lab's: what comes now, how long till the next (ms), the title's
    /// clock at the last look.
    trouble: Option<Trouble>,
    trouble_in: Option<i64>,
    trouble_epoch: i64,
    /// How far he is from the acid lab; a sale or giving back asked once; when
    /// the rent is looked at again.
    lab_far: f32,
    sure: Option<(usize, Instant)>,
    rent_at: u64,
    notice: Option<(String, u64)>,
    /// Whether he had a Stash Bag at the last look (the piles' pickups need
    /// it).
    pile_bag: bool,
    heaps: [Heap; OPS.len()],
    /// Goods he had on him and put away without a sale (in his car, for the
    /// drive to a buyer), until when, and the next look at them.
    stowed: Option<(Goods, u64, u64)>,
    /// He wears a bag with loot in it, the game's own loot too.
    loot: bool,
    /// What the bags on him are worth, at the buyer (shopfence.rs).
    stash: Option<i64>,
    /// The whole stash being taken: (ticket, its worth, what he sold with it).
    drop: Option<(u64, i64, Goods)>,
}

/// What a bag job is for.
#[derive(Clone, Copy)]
enum BagJob {
    Load { op: usize, asked: u32 },
    /// Every carried product sold, one remove request after another (the
    /// bag takes one item kind per job): `asked` units each, `sold` so far,
    /// `values` for all of `asked`, the product now out (`now`).
    Sell { asked: Goods, sold: Goods, values: [i64; OPS.len()], km: [f64; OPS.len()], buyer: Option<usize>, site: usize, now: usize },
    /// Carried stock taken away after a death or an arrest, the same way.
    Lose { asked: Goods, lost: Goods, dead: bool, now: usize },
    /// A load from a state file of a build before the bag, put in the bag.
    Restore { load: Load },
    /// The bag the game moved off the player at a load, moved back.
    Fetch { load: Load },
}

/// `<what>@<moment>|...`.
fn timed(var: &str) -> Vec<(String, u64, bool)> {
    std::env::var(var)
        .ok()
        .map(|v| {
            v.split('|')
                .filter_map(|g| {
                    let (what, at) = g.trim().rsplit_once('@')?;
                    Some((what.trim().to_owned(), crate::shopgoto::moment(at)?, false))
                })
                .collect()
        })
        .unwrap_or_default()
}

impl Empire {
    fn new() -> Self {
        Self {
            ops: [OpState::default(); OPS.len()],
            load: None,
            last_minute: -1,
            earned: 0,
            spent: 0,
            sales: 0,
            owed: 0,
            island_pending: [0; OPS.len()],
            island_safe: 0,
            transfer: Transfer::Idle,
            scaled_carry: 0.0,
            job: None,
            goods: [0; OPS.len()],
            shown: Vec::new(),
            hidden: None,
            at: None,
            said: None,
            asks: timed("LARP_EMPIRE_ASK"),
            gotos: timed("LARP_EMPIRE_GOTO"),
            shot_times: std::env::var("LARP_EMPIRE_SHOTS").map(|v| v.split('|').filter_map(crate::shopgoto::moment).map(|t| (t, false)).collect()).unwrap_or_default(),
            kill: std::env::var("LARP_EMPIRE_KILL").ok().and_then(|v| crate::shopgoto::moment(&v)).map(|t| (t, false)),
            scale: std::env::var("LARP_EMPIRE_TIME_SCALE").ok().and_then(|v| v.parse().ok()).filter(|v: &f64| *v > 0.0 && *v <= 10_000.0).unwrap_or(1.0),
            gate: std::env::var("LARP_EMPIRE_GATE").as_deref() != Ok("0"),
            heat: match std::env::var("LARP_EMPIRE_HEAT").as_deref() {
                Ok("0") => 0,
                Ok("force") => 2,
                _ => 1,
            },
            next_count_ms: 0,
            next_piles_ms: 0,
            next_rows_ms: 0,
            shots: Vec::new(),
            sales_seed: 0x9e37_79b9,
            bag: None,
            lost: None,
            restored: None,
            pile_seen: [None; OPS.len()],
            call_at: [None; LABS.len()],
            cops_at: [None; LABS.len()],
            trouble: None,
            trouble_in: None,
            trouble_epoch: 0,
            lab_far: 0.0,
            sure: None,
            rent_at: 0,
            notice: None,
            pile_bag: false,
            heaps: Default::default(),
            stowed: None,
            loot: false,
            stash: None,
            drop: None,
        }
    }

    /// The numbers kept per save back to a new game's.
    fn clear(&mut self) {
        self.ops = [OpState::default(); OPS.len()];
        self.load = None;
        self.restored = None;
        self.lost = None;
        self.goods = [0; OPS.len()];
        self.last_minute = -1;
        self.earned = 0;
        self.spent = 0;
        self.sales = 0;
        self.owed = 0;
        self.island_pending = [0; OPS.len()];
        self.island_safe = 0;
        self.transfer = Transfer::Idle;
        self.scaled_carry = 0.0;
        self.job = None;
        self.bag = None;
        self.pile_seen = [None; OPS.len()];
        (self.call_at, self.cops_at, self.notice) = ([None; LABS.len()], [None; LABS.len()], None);
        (self.trouble, self.trouble_in, self.trouble_epoch) = (None, None, 0);
        TROUBLE.store(false, Ordering::Relaxed);
        crate::shoprooms::raid::rob(false, 0);
        self.heaps = Default::default();
        self.stowed = None;
        self.at = None;
        self.said = None;
        self.next_rows_ms = 0;
    }

    /// Watch for the game stowing a bag just after a save loads. Expiry
    /// and loss must be checked even when the bag is already empty.
    fn restore_candidate(&mut self, now: u64, lost: bool) -> Option<Load> {
        let (load, until) = self.restored?;
        if lost || (until != 0 && now >= until) {
            self.restored = None;
            return None;
        }
        if until == 0 {
            self.restored = Some((load, now + 20_000));
        }
        self.bag.is_none().then_some(load)
    }

    /// Once the bag has released a product for sale, its old saved count
    /// is invalid even if payment is still pending.
    fn sold_from_bag(&mut self, op: usize, moved: u32) {
        if moved > 0 && self.restored.is_some_and(|(load, _)| load.op == op) {
            self.restored = None;
        }
    }

    /// What the operation's stock would fetch at a buyer (no bonus).
    /// A line for him wherever he is, and on the phone.
    fn tell(&mut self, now: u64, text: &str) {
        self.notice = Some((text.to_owned(), now + 6_000));
        menu::status(text.to_owned());
    }

    /// A number under 100.
    fn roll(&mut self) -> u32 {
        self.sales_seed ^= self.sales_seed << 13;
        self.sales_seed ^= self.sales_seed >> 17;
        self.sales_seed ^= self.sales_seed << 5;
        self.sales_seed as u32 % 100
    }

    fn stock_value(&self, i: usize) -> i64 {
        i64::from(self.ops[i].stock) * crate::business::upgrades::unit(&OPS[i])
    }

    /// The phone's buyer price includes Premium product. Take 20% off
    /// each site's subtotal, rounded to the nearest dollar. A site with
    /// a zero price in pandamart.ini keeps its stock.
    fn island_prices(&self) -> [i64; OPS.len()] {
        std::array::from_fn(|i| {
            if self.ops[i].owned && self.ops[i].stock > 0 { (self.stock_value(i) * 4 + 2) / 5 } else { 0 }
        })
    }

    /// The order, its stock and the stats change under the same empire
    /// lock. Like a mixed bag sale this counts once, even with many sites.
    fn sell_for_island(&mut self) -> Result<i64, &'static str> {
        if self.island_pending.iter().any(|&n| n > 0) {
            return Err("Wait for the last delivery to reach the island.");
        }
        if self.bag.is_some() || self.job.is_some() {
            return Err("An operation is busy. Try again in a moment.");
        }
        let amounts = self.island_prices();
        let total = amounts.iter().sum::<i64>();
        if total == 0 {
            return Err("No stock to sell at your operations.");
        }
        // The game can still complete a pickup between two pile checks.
        if amounts.iter().enumerate().any(|(i, &n)| n > 0 && self.pile_seen[i].is_some()) {
            return Err("Step away from the stock pile before selling.");
        }
        if self.island_safe.checked_add(total).is_none() {
            return Err("Collect the cash in your island safe first.");
        }
        for (site, amount) in self.ops.iter_mut().zip(amounts) {
            if amount > 0 {
                site.stock = 0;
                site.full_since = 0;
            }
        }
        self.island_pending = amounts;
        self.earned = self.earned.saturating_add(total);
        self.sales = self.sales.saturating_add(1);
        self.next_rows_ms = 0;
        tracing::info!("empire: island sale {total}, awaiting couriers {amounts:?}");
        Ok(total)
    }

    fn deliver_to_island(&mut self, op: usize, expected: i64) -> bool {
        if expected <= 0 || self.island_pending.get(op) != Some(&expected) {
            return false;
        }
        let Some(balance) = self.island_safe.checked_add(expected) else { return false };
        self.island_pending[op] = 0;
        self.island_safe = balance;
        tracing::info!("empire: island delivery from {} for {expected}, safe {balance}", OPS[op].name);
        true
    }

    fn withdraw_from_island<T>(&mut self, due: i64, credit: impl FnOnce() -> Option<(u32, T)>) -> Option<(u32, T)> {
        if due <= 0 || due > self.island_safe {
            return None;
        }
        let (paid, after) = credit()?;
        if paid == 0 || i64::from(paid) > due { return None; }
        self.island_safe -= i64::from(paid);
        Some((paid, after))
    }

    fn settle(&mut self, result: daily::Result) -> Option<String> {
        let Transfer::Pending(r) = &self.transfer else { return None };
        let (amount, destination) = (r.amount, r.destination());
        let text = match result {
            daily::Result::Waiting => return None,
            daily::Result::Credited(paid) if self.withdraw_from_island(i64::from(amount), || Some((paid, ()))).is_some() => {
                self.transfer = Transfer::Idle;
                tracing::info!("island safe: collected {paid} of {amount} into {destination}");
                let mut line = format!("{} paid into {destination}.", money(i64::from(paid)));
                if self.island_safe > 0 { line.push_str(" Collect the rest later."); }
                line
            }
            daily::Result::Refused => {
                self.transfer = Transfer::Idle;
                tracing::warn!("island safe: native deposit refused, cash retained");
                "Deposit refused. Cash stays in the vault.".into()
            }
            _ => {
                if let Transfer::Pending(r) = &mut self.transfer {
                    if r.held { return None; }
                    r.held = true;
                }
                tracing::warn!("island safe: deposit unconfirmed, repeat collection blocked");
                vault::HELD.into()
            }
        };
        Some(text)
    }

    fn anything(&self) -> bool {
        self.ops.iter().any(|o| o.owned) || self.load.is_some() || self.owed != 0 || self.earned != 0 || self.spent != 0
            || self.island_safe > 0 || self.island_pending.iter().any(|&n| n > 0)
    }

    /// The gate: a business of the mod's (or the switch).
    fn gate_open(&self) -> bool {
        !self.gate || cfg::int(K::UNDERWORLD_GATE) == 0 || crate::business::owns_any()
    }
}

/// Distance in km (flat) between two places.
fn km(a: [f32; 3], b: [f32; 3]) -> f64 {
    (f64::from(a[0] - b[0]).powi(2) + f64::from(a[1] - b[1]).powi(2)).sqrt() / 1000.0
}

/// What `load` fetches at buyer `sell`: units x unit price x (1 + bonus).
fn sale_value(load: Load, sell: usize) -> (i64, f64) {
    let op = &OPS[load.op];
    let d = km([op.spot[0], op.spot[1], op.spot[2]], SELL_POINTS[sell].spot);
    let bonus = (d * bonus_per_km()).min(bonus_most());
    ((f64::from(load.units) * crate::business::upgrades::unit(op) as f64 * (1.0 + bonus)).round() as i64, d)
}

/// What the buyer gives for one of `item` if it is what an operation of his
/// makes: the price the phone shows, upgrades and distance in it.
pub(crate) fn fetches(item: u32) -> Option<i64> {
    let op = crate::shopbag::PRODUCT_ITEMS.iter().position(|&p| p == item)?;
    (listed(op) && WHOSE[op].load(Ordering::Relaxed) == 2).then(|| sale_value(Load { op, units: 1 }, 0).0)
}

/// What `load` fetches sold back at an operation.
fn site_value(load: Load) -> i64 {
    (f64::from(load.units) * crate::business::upgrades::unit(&OPS[load.op]) as f64 * at_site_share()).round() as i64
}

fn upgrade_price(i: usize, action: usize) -> i64 {
    let share = match action {
        2 => equipment_share(),
        3 => staff_share(),
        _ => security_share(),
    };
    (OPS[i].price() as f64 * share).round() as i64
}

// ---------------------------------------------------------------------------
// Kept per save (modsave.rs): lines tagged `e`.
// ---------------------------------------------------------------------------

static STATE: Mutex<Option<Empire>> = Mutex::new(None);
static OFF: AtomicBool = AtomicBool::new(false);
// Only the build check warrants startup guidance. OFF also covers the
// explicit switch and a panic later in the session.
static STARTUP_FAILED: AtomicBool = AtomicBool::new(false);
static BUSY: AtomicBool = AtomicBool::new(false);
static NEXT_MS: AtomicU64 = AtomicU64::new(0);
static STARTED: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
/// Rows asked for from the menu (keys), taken on the next tick.
static ASKED: Mutex<Vec<u32>> = Mutex::new(Vec::new());

/// Turns the empire on (with the shop), its rows hidden until the gate
/// opens. Call once, at the shop's start.
pub(crate) fn install() {
    if off_by_switch() {
        OFF.store(true, Ordering::Relaxed);
        return;
    }
    let e = Empire::new();
    tracing::info!(
        "empire: on: {} operations, {} buyers; state per save (modsave); money through the title's add request (shopmoney); time scale {}; gate {}; heat {}; {} asks, {} moves",
        OPS.len(),
        SELL_POINTS.len(),
        e.scale,
        if e.gate { "a business of the mod's" } else { "off" },
        ["off", "on", "every sale"][usize::from(e.heat)],
        e.asks.len(),
        e.gotos.len()
    );
    if e.gate {
        menu::set_hidden(all_keys());
    }
    *STATE.lock().unwrap_or_else(|x| x.into_inner()) = Some(e);
}

/// The state's lines for the save being written (modsave).
pub(crate) fn save_lines() -> Vec<String> {
    let guard = STATE.lock().unwrap_or_else(|x| x.into_inner());
    let Some(e) = guard.as_ref().filter(|e| e.anything()) else { return Vec::new() };
    let mut v = Vec::new();
    for (i, s) in e.ops.iter().enumerate().filter(|(_, s)| **s != OpState::default()) {
        v.push(format!(
            "e op {} owned {} supplies {} stock {} progress {} equipment {} staff {} security {} full_since {} cleared {} cooking {} smoke {} shut {} rent_day {} rent_owed {} paid {} # {}",
            i + 1,
            u8::from(s.owned),
            s.supplies,
            s.stock,
            s.progress,
            u8::from(s.equipment),
            u8::from(s.staff),
            u8::from(s.security),
            s.full_since,
            u8::from(s.cleared),
            s.cooking,
            s.smoke,
            s.shut,
            s.rent_day,
            s.rent_owed,
            s.paid,
            OPS[i].name
        ));
    }
    if let Some(l) = e.load {
        v.push(format!("e load op {} units {} # {}", l.op + 1, l.units, OPS[l.op].product));
    }
    v.push(format!("e clock last_minute {}", e.last_minute));
    v.push(format!("e stats earned {} spent {} sales {} owed {}", e.earned, e.spent, e.sales, e.owed));
    if e.island_safe > 0 {
        v.push(format!("e island safe {}", e.island_safe));
    }
    let again = RETEST.load(Ordering::Relaxed);
    if again > 0 {
        v.push(format!("e retest {again}"));
    }
    match &e.transfer {
        Transfer::Pending(r) => v.push(format!("e transfer {}", r.record())),
        Transfer::Held => v.push("e transfer held".into()),
        Transfer::Idle => {}
    }
    for (i, amount) in e.island_pending.iter().enumerate() {
        if *amount > 0 {
            v.push(format!("e courier op {} amount {amount} # {}", i + 1, OPS[i].name));
        }
    }
    v
}

/// The number of the last test request this save has had.
static RETEST: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// What a test request (`retest.txt` beside the settings: "<number> <operation>")
/// asks, if it is a newer one than the save has had.
fn request(text: &str, had: u32) -> Option<(u32, usize)> {
    let mut w = text.split_whitespace();
    let n: u32 = w.next()?.parse().ok()?;
    let i = w.next()?.parse::<usize>().ok()?.checked_sub(1).filter(|&i| i < OPS.len())?;
    (n > had).then_some((n, i))
}

/// The operation a test request names is unbought and its price given back,
/// once in each save, so that buying it can be tried again. Nobody has the
/// file unless he puts it there.
pub(crate) fn retest() {
    let Some(text) = cfg::path().and_then(|p| std::fs::read_to_string(p.with_file_name("retest.txt")).ok()) else { return };
    let Some((n, i)) = request(&text, RETEST.load(Ordering::Relaxed)) else { return };
    {
        let mut guard = STATE.lock().unwrap_or_else(|x| x.into_inner());
        let Some(e) = guard.as_mut() else { return };
        if !e.ops[i].owned {
            return;
        }
        e.ops[i] = OpState::default();
    }
    RETEST.store(n, Ordering::Relaxed);
    let price = cfg::int(OPS[i].price);
    crate::shopbank::put(price, &format!("{} refund", OPS[i].name));
    tracing::info!("empire: test request {n}: {} is for sale again, {} to the bank", OPS[i].name, money(price));
}

/// An operation no longer sold that this save still owns: gone, and its price,
/// its upgrades and its stock paid to the bank. Once: the save keeps nothing.
pub(crate) fn refund_removed() {
    let mut back = Vec::new();
    {
        let mut guard = STATE.lock().unwrap_or_else(|x| x.into_inner());
        let Some(e) = guard.as_mut() else { return };
        for i in (0..OPS.len()).filter(|&i| !listed(i)) {
            let s = e.ops[i];
            if !s.owned {
                continue;
            }
            let own: i64 = [(2, s.equipment), (3, s.staff), (4, s.security)].iter().filter(|u| u.1).map(|u| upgrade_price(i, u.0)).sum();
            back.push((i, OPS[i].price() + own + e.stock_value(i)));
            e.ops[i] = OpState::default();
        }
    }
    let mut total = 0;
    for &(i, paid) in &back {
        let paid = paid + crate::business::upgrades::give_up_op(i);
        crate::shopbank::put(paid, &format!("{} refund", OPS[i].name));
        tracing::info!("empire: {} is no longer sold: {} to the bank", OPS[i].name, money(paid));
        total += paid;
    }
    if total > 0 {
        let names: Vec<&str> = back.iter().map(|b| OPS[b.0].name).collect();
        menu::status(format!("No longer part of VC Network: {}. {} is in your bank for it.", names.join(", "), money(total)));
    }
}

#[test]
fn only_operations_that_work_are_sold() {
    let on: Vec<&str> = (0..OPS.len()).filter(|&i| listed(i)).map(|i| OPS[i].name).collect();
    assert_eq!(on, ["Sunrise RV Park Trailer", "Westline Warehouse", "Northwood Sawmill", "Cottonmouth Meth Lab", "Acid Lab"]);
    // Nothing on the phone or the map for the others.
    assert!(rows().iter().all(|r| r.key == SUMMARY || r.key == BUYER_ROW || listed((r.key >> 4 & 0xfff) as usize)));
    assert_eq!(rows().len(), 2 + 5 * ACTIONS.len() + 3);
    assert_eq!(empire_markers(true, false, |_| false).len(), 5 + SELL_POINTS.len());
    assert!(empire_markers(true, false, |_| true).iter().filter(|m| !is_buyer(m.pin.key)).all(|m| m.pin.sprite == crate::shop::joaat(b"blip_tips_drugs")));
    assert_eq!(empire_markers(true, false, |_| true)[0].pin.at, pile_at(0));
    // One with a gang only where it was seen to work.
    assert!((0..GANGS).filter(|&i| listed(i)).eq([0]));
}

#[test]
fn a_test_request_counts_once() {
    assert_eq!(request("1 1\r\n", 0), Some((1, 0)));
    assert_eq!(request("1 1", 1), None);
    assert!(request("", 0).is_none() && request("2 0", 0).is_none() && request("2 99", 0).is_none());
}

/// The state of the save loaded (modsave): only what its lines say.
pub(crate) fn restore(lines: &[String]) {
    let mut guard = STATE.lock().unwrap_or_else(|x| x.into_inner());
    vault::set_busy(false);
    let Some(e) = guard.as_mut() else { return };
    e.clear();
    RETEST.store(0, Ordering::Relaxed);
    use crate::modsave::field;
    for w in crate::modsave::tagged(lines, "e") {
        match w.first().copied() {
            Some("op") => {
                let Some(i) = field::<usize>(&w, "op").and_then(|n| n.checked_sub(1)).filter(|i| *i < OPS.len()) else { continue };
                let n = |name: &str| field::<i64>(&w, name).unwrap_or(0);
                e.ops[i] = OpState {
                    owned: n("owned") != 0,
                    supplies: n("supplies").clamp(0, 100_000) as u32,
                    stock: n("stock").clamp(0, 100_000) as u32,
                    progress: n("progress").clamp(0, if n("cooking") > 0 { 100_000_000 } else { 999 }) as u32,
                    equipment: n("equipment") != 0,
                    staff: n("staff") != 0,
                    security: n("security") != 0,
                    full_since: n("full_since"),
                    cleared: n("cleared") != 0,
                    cooking: if lab(i).is_some() { n("cooking").clamp(0, 100_000) as u32 } else { 0 },
                    smoke: n("smoke").clamp(0, i64::from(SMOKE_MOST)) as u32,
                    shut: n("shut").clamp(0, 60 * 24 * 30) as u32,
                    rent_day: n("rent_day").max(0),
                    rent_owed: n("rent_owed").clamp(0, 1_000_000_000),
                    paid: n("paid").clamp(0, 1_000_000_000),
                };
                // Had for nothing while it was tried out, before what he paid was
                // kept: it is Brian's again (the owner's word, 2026-12-24).
                if i == ACID && tried_out(&e.ops[i]) {
                    tracing::info!("empire: the acid lab from the tests is Brian's again ({} sheets, {} supplies with it)", e.ops[i].stock, e.ops[i].supplies);
                    e.ops[i] = OpState::default();
                }
            }
            Some("load") => {
                let op = field::<usize>(&w, "op").and_then(|n| n.checked_sub(1)).filter(|i| *i < OPS.len());
                let units = field::<u32>(&w, "units").unwrap_or(0).min(100_000);
                e.load = op.filter(|_| units > 0).map(|op| Load { op, units });
                // Checked against the game's items once in the world: a load
                // saved before the bag (a number only) is put in the bag then.
                e.restored = e.load.map(|l| (l, 0));
            }
            Some("retest") => RETEST.store(w.get(1).and_then(|n| n.parse().ok()).unwrap_or(0), Ordering::Relaxed),
            Some("clock") => e.last_minute = field(&w, "last_minute").unwrap_or(-1),
            Some("stats") => {
                e.earned = field(&w, "earned").unwrap_or(0);
                e.spent = field(&w, "spent").unwrap_or(0);
                e.sales = field(&w, "sales").unwrap_or(0);
                e.owed = field::<i64>(&w, "owed").unwrap_or(0).max(0);
            }
            Some("island") => {
                if let Some(safe) = field::<i64>(&w, "safe").filter(|&v| v > 0) {
                    e.island_safe = safe;
                }
            }
            Some("transfer") => {
                e.transfer = match (&e.transfer, vault::Receipt::parse(&w[1..])) {
                    (Transfer::Idle, Some(r)) => Transfer::Pending(r),
                    _ => Transfer::Held,
                };
            }
            Some("courier") => {
                let Some(i) = field::<usize>(&w, "op").and_then(|n| n.checked_sub(1)).filter(|&i| i < OPS.len()) else { continue };
                // Even a damaged file must leave a summable batch.
                if let Some(amount) = field::<i64>(&w, "amount").filter(|&v| v > 0 && v <= i64::MAX / OPS.len() as i64) {
                    e.island_pending[i] = amount;
                }
            }
            _ => {}
        }
    }
    if let Transfer::Pending(r) = &e.transfer {
        if i64::from(r.amount) > e.island_safe { e.transfer = Transfer::Held; }
        else { vault::set_busy(!r.held); }
    }
    tracing::info!("empire: state restored: {}", summary(e));
    drop(guard);
    crate::shopmap::refresh();
}

/// The island checks its own deeds. A courier only needs a copy of the
/// order and its save generation, never access to the empire's lock.
#[derive(Clone, Copy, Debug)]
pub(crate) struct IslandView {
    pub(crate) quote: i64,
    pub(crate) pending: [i64; OPS.len()],
    pub(crate) safe: i64,
    pub(crate) generation: u64,
}

pub(crate) fn island_view() -> Option<IslandView> {
    let guard = STATE.try_lock().ok()?;
    if OFF.load(Ordering::Relaxed) || !crate::modsave::ready() {
        return None;
    }
    let e = guard.as_ref()?;
    Some(IslandView {
        quote: e.island_prices().iter().sum(),
        pending: e.island_pending,
        safe: e.island_safe,
        generation: crate::modsave::generation(),
    })
}

pub(crate) fn island_origin(op: usize) -> Option<(&'static str, [f32; 4])> {
    OPS.get(op).map(|site| (site.name, site.spot))
}

fn operations_unavailable(startup_failed: bool) -> &'static str {
    if startup_failed { crate::business::STARTUP_FAILURE } else { "Your operations are not ready. Try again in a moment." }
}

pub(crate) fn island_sell() -> Result<i64, &'static str> {
    let unavailable = operations_unavailable(STARTUP_FAILED.load(Ordering::Relaxed));
    let mut guard = STATE.try_lock().map_err(|_| unavailable)?;
    if OFF.load(Ordering::Relaxed) || !crate::modsave::ready() {
        return Err(unavailable);
    }
    guard.as_mut().ok_or(unavailable)?.sell_for_island()
}

pub(crate) fn island_deposit(op: usize, expected: i64, generation: u64) -> bool {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    crate::modsave::ready() && generation == crate::modsave::generation()
        && guard.as_mut().is_some_and(|e| e.deliver_to_island(op, expected))
}

/// Keep the balance and any outstanding request together under the save guard.
pub(crate) fn island_withdraw(due: i64, generation: u64,
    credit: impl FnOnce() -> Result<vault::Payment, &'static str>) -> Result<vault::Payment, &'static str> {
    const BUSY: &str = "Vault busy. Try again in a moment.";
    let mut guard = STATE.try_lock().map_err(|_| BUSY)?;
    let e = guard.as_mut().ok_or(BUSY)?;
    if !crate::modsave::ready() || generation != crate::modsave::generation() || due <= 0 || due > e.island_safe {
        return Err(BUSY);
    }
    match &e.transfer {
        Transfer::Pending(r) if r.held => return Err(vault::HELD),
        Transfer::Pending(_) => return Err(BUSY),
        Transfer::Held => return Err(vault::HELD),
        Transfer::Idle => {}
    }
    let payment = credit();
    match &payment {
        Ok(vault::Payment::Paid(paid, _)) => {
            e.withdraw_from_island(due, || Some((*paid, ()))).ok_or(vault::HELD)?;
        }
        Ok(vault::Payment::Sent(r)) => e.transfer = Transfer::Pending(r.clone()),
        Err(why) if *why == vault::HELD => e.transfer = Transfer::Held,
        Err(_) => {}
    }
    payment
}

/// A timed out payment keeps its receipt. Recheck it at idle samples,
/// without dispatching another bank credit or blocking phone purchases.
pub(crate) fn island_credit_outstanding() -> bool {
    STATE.try_lock().map_or(true, |guard| guard.as_ref().is_some_and(|e| matches!(e.transfer, Transfer::Pending(_))))
}

/// # Safety
/// Called before the idle check, under the save sampler write guard, even
/// when the player has left the vault or has put away the phone.
pub(crate) unsafe fn island_settle(image: usize, inventory: u32, now: u64) -> Option<String> {
    let mut guard = STATE.try_lock().ok()?;
    let e = guard.as_mut()?;
    let Transfer::Pending(r) = &e.transfer else { return None };
    // SAFETY: the caller has checked the active world and player inventory.
    let observed = unsafe { r.poll(image, inventory, now) };
    let text = e.settle(observed)?;
    vault::set_busy(false);
    Some(text)
}

/// The operation markers follow the same gate as the phone (these stay on the
/// map while for sale, the owner's word, 2026-12-24). The buyer is
/// always on the map (the owner's word, 2026-12-23); while the player has
/// something to deliver, on the minimap from any distance too.
pub(crate) fn wanted_blips() -> Vec<crate::shopmap::Marker> {
    if !crate::modsave::ready() {
        return Vec::new();
    }
    let guard = STATE.lock().unwrap_or_else(|x| x.into_inner());
    let Some(e) = guard.as_ref() else { return Vec::new() };
    // (Put away in his car for the drive: the buyers stay on the map.)
    empire_markers(e.gate_open(), e.load.is_some() || e.stowed.is_some() || e.loot, |i| e.ops[i].owned)
}

pub(crate) fn empire_markers(open: bool, carrying: bool, owned: impl Fn(usize) -> bool) -> Vec<crate::shopmap::Marker> {
    use crate::shopmap::{Marker, Status, Want};
    let mut v: Vec<_> = OPS.iter().enumerate().filter(|(i, _)| listed(*i)).map(|(i, op)| {
        // (Where the goods lie, not the spot beside them.)
        let pin = Want { key: key(i, 0), at: pile_at(i), sprite: DRUGS_SPRITE, label: FRONT_LABEL };
        let status = if i == ACID && TROUBLE.load(Ordering::Relaxed) { Status::Destination } else if owned(i) { Status::Owned } else if open { Status::ForSale } else { Status::Locked };
        Marker::new(pin, op.name, status)
    }).collect();
    v.extend(SELL_POINTS.iter().enumerate().map(|(j, p)| {
        let pin = Want { key: SELL_KEY | j as u32, at: p.spot, sprite: SELL_SPRITE, label: FRONT_LABEL };
        Marker::new(pin, p.name, if carrying { Status::Destination } else { Status::Owned })
    }));
    v
}

// ---------------------------------------------------------------------------
// The hook's share.
// ---------------------------------------------------------------------------

/// The shop's menu asked for empire row `key` (A, A).
pub(crate) fn ask(key: u32) {
    if STARTUP_FAILED.load(Ordering::Relaxed) {
        menu::status(crate::business::STARTUP_FAILURE);
        return;
    }
    ASKED.lock().unwrap_or_else(|e| e.into_inner()).push(key);
}

/// On every call of the shop's hook (a script thread, inside a native call),
/// with the shop on. Panics are caught: the empire turns itself off.
pub(crate) fn tick(image: usize, handler: usize) {
    if OFF.load(Ordering::Relaxed) || image == 0 || handler == 0 {
        return;
    }
    let now = STARTED.get_or_init(Instant::now).elapsed().as_millis() as u64;
    if now < NEXT_MS.load(Ordering::Relaxed) || BUSY.swap(true, Ordering::Acquire) {
        return;
    }
    let result = std::panic::catch_unwind(|| {
        static CHECKED: AtomicBool = AtomicBool::new(false);
        if !CHECKED.swap(true, Ordering::Relaxed) {
            if let Err(e) = crate::shopnames::build_check(image) {
                tracing::warn!("empire: off: this title build is not the one the empire is made for ({e})");
                STARTUP_FAILED.store(true, Ordering::Relaxed);
                OFF.store(true, Ordering::Relaxed);
                return false;
            }
        }
        let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
        let Some(e) = guard.as_mut() else { return false };
        // SAFETY: on the hook's script thread inside a native call; the
        // natives are this build's (checked) and take these cells.
        unsafe { step(image, handler, e, now) };
        e.job.is_some()
    });
    match result {
        Ok(fast) => NEXT_MS.store(now + if fast { 5 } else { 150 }, Ordering::Relaxed),
        Err(_) => {
            OFF.store(true, Ordering::Relaxed);
            crate::shopprompt::offer(Source::Empire, None);
            tracing::error!("empire: a panic in the empire's tick; the empire is off for this session");
        }
    }
    BUSY.store(false, Ordering::Release);
}

fn place(v: [f32; 3]) -> [u64; 2] {
    [u64::from(v[0].to_bits()) | u64::from(v[1].to_bits()) << 32, u64::from(v[2].to_bits())]
}

/// Puts the ped at `to` facing `to[3]` (as shopentry.rs).
///
/// # Safety
/// As `call`.
unsafe fn put(image: usize, me: [u64; 2], to: [f32; 4]) {
    let p = place([to[0], to[1], to[2]]);
    // SAFETY: by contract; SET_ENTITY_COORDS with its nine cells.
    unsafe {
        call(image + REQUEST_COLLISION_AT_COORD, &[p[0], p[1]]);
        call(image + SET_ENTITY_COORDS, &[me[0], me[1], p[0], p[1], 0, 0, 0, 0, 0]);
        // (The native takes radians, the tables are in degrees.)
        call(image + SET_ENTITY_HEADING, &[me[0], me[1], u64::from(to[3].to_radians().to_bits())]);
    }
}

fn frame(e: &mut Empire, now: u64) {
    e.shots.push(now);
}

/// # Safety
/// As `call`.
// ---------------------------------------------------------------------------
// Drug piles (the owner, 2026-12-12: "At the drug spots ... spawn actual piles
// of drugs the players can pick up like in the normal game"). An operation's
// ready stock shows at its load spot as the game's own pickup objects: the
// game shows its "(Y) <product>" on each and gives one of the product's item
// (runs 520, 522: prop_am_com_drugs_coke_bagged_01a "(Y) COCAINE" +1 Cocaine).
// The mod only watches the product's count while he is at the pile: each unit
// he picks up leaves the stock. The pile is rebuilt from the stock every tick
// (never saved): at most min(stock, PILE_MOST) objects, one unit each, so the
// pile never holds more than the stock. It shows only once he has a Stash Bag
// (the operation's Load line gives him one first); an operation whose product
// has no pickup of the game's gets a pile for show and keeps its Load line.

/// One operation's pile: the game's pickup model that gives the product's
/// item (none: no such pickup is known), the model shown otherwise, and the
/// pile's middle from the load spot (metres east, north).
struct Pile {
    pickup: Option<&'static str>,
    show: &'static str,
    offset: [f32; 2],
}

/// In the order of OPS. The pile's middle stands 3.5 m from the load spot: the
/// operation's line (3 m) does not reach the pile, where its Hold Y would take
/// the presses meant for the game's pickups (run 520).
/// The pickups (census runs 520, 522, 526; one unit each, the object gone
/// after): prop_am_com_drugs_pharma_bagged_01a "(Y) PILLS" gives Pills
/// 8f9d8cfa; _weed_bagged_01a "(Y) WEED" Weed befb879f; _coke_bagged_01b
/// "(Y) HALF BRICK COCAINE" Half Brick Cocaine c4068de5 and _ecstacy_bagged_01a
/// "(Y) ECSTASY" Ecstasy ed5fee9f (both with a held Y, run 526; a 0.6 s tap
/// took nothing in run 522); _coke_bagged_07a and _01a "(Y) COCAINE" Cocaine
/// e60d02f5. Not used: _meth_bagged_01a "(Y) CRYSTAL" gives 446b2ffd, an item
/// only the lab makes.
/// Places from the floor maps of runs 524, 526 and 531: the
/// warehouse and the lab have free ground 3.5 m east; the dock has bins there
/// (free floor 3 m north); the weed grow's yard is free 3.5 m west (IBC tanks
/// stand north-east of its spot).
const PILES: [Pile; OPS.len()] = [
    Pile { pickup: Some("prop_am_com_drugs_pharma_bagged_01a"), show: "prop_am_pill_bag_01a", offset: [-4.5, -1.85] },
    Pile { pickup: Some("prop_am_com_drugs_weed_bagged_01a"), show: "prop_am_weed_bag_01a", offset: [-3.5, 0.0] },
    Pile { pickup: Some("prop_am_com_drugs_coke_bagged_01b"), show: "prop_am_brick_01a", offset: [3.5, 0.0] },
    Pile { pickup: Some("prop_am_com_drugs_ecstacy_bagged_01a"), show: "prop_am_drugs_bag_crystals_01a", offset: [3.5, 0.0] },
    Pile { pickup: Some("prop_am_com_drugs_coke_bagged_07a"), show: "prop_am_coke_bag_01a", offset: [0.0, 3.0] },
    // The verified pickups give other items. Keep these as display props
    // and let the operation's Hold Y prompt load its own item into the bag.
    Pile { pickup: None, show: "prop_am_weed_bag_01a", offset: [-3.5, 0.0] },
    Pile { pickup: None, show: "prop_am_brick_01a", offset: [3.5, 0.0] },
    // On the floor right before the stove (the owner's word, 2026-12-23; they
    // lay outside the camper before).
    Pile { pickup: Some("prop_am_com_drugs_meth_bagged_01a"), show: "prop_am_drugs_bag_crystals_01a", offset: [0.0, 0.25] },
    // Where the owner stood on the lab's open floor (-2949.33 -6367.40, off his picture of the map, 2026-12-24).
    // The first ones lay under the long counter, unseen.
    Pile { pickup: Some("prop_am_com_drugs_acid_bagged_01a"), show: "prop_am_com_drugs_acid_bagged_01a", offset: [1.33, -1.87] },
];
/// The most objects one pile shows (the script entity table: 400 entries, 120
/// kept for the game; one pile at a time is near).
const PILE_MOST: u32 = 50;
/// The piles' site keys (shoprooms::set_site): "PIL" and the operation.
const PILE_KEY: u32 = 0x5049_4c00;
/// How near the player must be for a pile to be made, and for a rise in the
/// product's count to count as a pickup from it.
const PILE_SHOWN_M: f32 = 80.0;
const PILE_PICK_M: f32 = 6.0;

/// The middle of operation `i`'s pile.
pub(crate) fn pile_at(i: usize) -> [f32; 3] {
    let o = &OPS[i];
    [o.spot[0] + PILES[i].offset[0], o.spot[1] + PILES[i].offset[1], o.spot[2]]
}

/// Place `k` of a pile: rows of six across, 0.24 m apart, the first ones
/// nearest the load spot.
fn slot_at(i: usize, k: u8) -> [f32; 3] {
    let c = pile_at(i);
    if let Some(floor) = lab(i).map(|l| l.floor).or((i == ACID).then_some(ACID_FLOOR)) {
        // Five across, along the stove, the rows coming toward the door.
        let (row, col) = (f32::from(k / 5), f32::from(k % 5));
        return [c[0] - 0.3 + row * 0.19, c[1] - 0.4 + col * 0.2, floor];
    }
    let (row, col) = (f32::from(k / 6), f32::from(k % 6));
    [c[0] - 0.6 + row * 0.24, c[1] - 0.6 + col * 0.24, c[2]]
}

/// The objects of a pile, each dropped to the ground and turned a little.
fn pile_layout(i: usize, slots: &[(u8, bool)]) -> Vec<crate::shoprooms::Extra> {
    let model = |pickup: bool| crate::shoprooms::mm3(PILES[i].pickup.filter(|_| pickup).unwrap_or(PILES[i].show));
    slots
        .iter()
        .map(|&(k, pickup)| crate::shoprooms::Extra {
            model: model(pickup),
            at: slot_at(i, k),
            heading: [0.0, 85.0, 12.0, 95.0, 170.0, 80.0, 5.0][usize::from(k % 7)],
            nosnap: lab(i).is_some(),
            tilt: 0.0,
        })
        .collect()
}

/// The acid lab's own marker (shown from any distance while it is in trouble).
pub(crate) fn is_acid_lab(k: u32) -> bool {
    k == key(ACID, 0)
}

/// Whether a marker's key is a buyer's.
pub(crate) fn is_buyer(key: u32) -> bool {
    key & !0xf == SELL_KEY
}

/// Whether a site's key is one of the piles'.
pub(crate) fn is_pile(key: u32) -> bool {
    key & 0xffff_ff00 == PILE_KEY
}

/// Which places of a pile hold an object, and whether that is the game's
/// pickup or the one for show. It was laid out anew from the stock at every
/// look: what he picked up came back at its place and another one vanished,
/// and the whole pile blinked when his bag came or went ("a little jank",
/// 2026-12-23).
#[derive(Clone, Default, Debug, PartialEq)]
struct Heap {
    slots: Vec<(u8, bool)>,
    /// Laid out since he came (else it may change unseen).
    laid: bool,
    /// Since when it does not agree with the stock, and how then.
    off: Option<(u64, usize, usize)>,
    next_swap: u64,
}

/// The game takes the object and gives the item up to 2.5 s apart, in either
/// order: so long nothing is evened out.
const PILE_WAIT_MS: u64 = 3_500;
/// How many change between pickup and show at a time.
const PILE_SWAP: usize = 3;
const PILE_SWAP_MS: u64 = 120;

impl Heap {
    /// The pile for `n` units, as pickups or for show; `taken` are the places
    /// the game took an object from; `near`: he can see it.
    fn settle(&mut self, n: usize, pickup: bool, taken: &[u8], near: bool, now: u64) {
        self.slots.retain(|s| !taken.contains(&s.0));
        if !near || !self.laid || n == 0 {
            // (Unseen, or nothing left: as it should be, at once.)
            self.slots.truncate(n);
            self.fill(n, pickup);
            self.slots.iter_mut().for_each(|s| s.1 = pickup);
            self.laid = near && n > 0;
            self.off = None;
            return;
        }
        let have = self.slots.len();
        if have == n {
            self.off = None;
        } else {
            let since = match self.off {
                Some((t, h, m)) if (h, m) == (have, n) => t,
                _ => now,
            };
            self.off = Some((since, have, n));
            if now.saturating_sub(since) >= PILE_WAIT_MS {
                self.slots.truncate(n);
                self.fill(n, pickup);
                self.off = None;
            }
        }
        if now >= self.next_swap {
            let mut left = PILE_SWAP;
            for s in self.slots.iter_mut().filter(|s| s.1 != pickup) {
                if left == 0 { break; }
                s.1 = pickup;
                left -= 1;
            }
            if left < PILE_SWAP {
                self.next_swap = now + PILE_SWAP_MS;
            }
        }
    }

    /// The first free places, up to `n` in all.
    fn fill(&mut self, n: usize, pickup: bool) {
        for k in 0..PILE_MOST as u8 {
            if self.slots.len() >= n { break; }
            if !self.slots.iter().any(|s| s.0 == k) {
                self.slots.push((k, pickup));
            }
        }
        self.slots.sort_by_key(|s| s.0);
    }
}

/// The piles kept to the stock, and the pickups from them counted.
///
/// # Safety
/// As `step`.
unsafe fn piles(image: usize, inventory: u32, pos: [f32; 3], e: &mut Empire, now: u64) {
    if std::env::var("LARP_EMPIRE_PILES").as_deref() == Ok("0") {
        return;
    }
    // (Looked at ten times a second: every call of it cost ten times what
    // the rest of the empire does, 2026-12-23.)
    if now < e.next_piles_ms {
        return;
    }
    e.next_piles_ms = now + 100;
    // SAFETY: by contract.
    let bag = unsafe { crate::shopfence::has_bag(image, inventory) };
    e.pile_bag = bag;
    for i in 0..OPS.len() {
        let key = PILE_KEY | i as u32;
        let s = e.ops[i];
        let c = pile_at(i);
        let d = ((pos[0] - c[0]).powi(2) + (pos[1] - c[1]).powi(2)).sqrt();
        // A pickup pile only for a player with a Stash Bag; one for show else.
        let pickup = PILES[i].pickup.filter(|_| bag);
        let n = if s.owned { s.stock.min(PILE_MOST) } else { 0 };
        crate::shoprooms::set_site(key, c, if n > 0 { PILE_SHOWN_M } else { 0.0 });
        let taken: Vec<u8> = crate::shoprooms::taken(key).iter().filter_map(|at| (0..PILE_MOST as u8).find(|&k| slot_at(i, k) == *at)).collect();
        // (Without pickups nothing is taken from it: no waiting there.)
        let near = d < PILE_SHOWN_M && PILES[i].pickup.is_some();
        e.heaps[i].settle(n as usize, pickup.is_some(), &taken, near, now);
        crate::shoprooms::set_site_extras(key, pile_layout(i, &e.heaps[i].slots));
        // The pickups: the product's count while he is at a pickup pile and no
        // load or sale of the mod's is out.
        let item = crate::shopbag::PRODUCT_ITEMS[i];
        if pickup.is_none() || d > PILE_PICK_M || e.bag.is_some() || e.job.is_some() {
            e.pile_seen[i] = None;
            continue;
        }
        // SAFETY: by contract.
        let have = unsafe { crate::shopbag::carried(image, inventory, item) };
        if let Some(was) = e.pile_seen[i] {
            if have > was {
                let picked = (have - was).min(i64::from(u32::MAX)) as u32;
                let from_stock = picked.min(e.ops[i].stock);
                e.ops[i].stock -= from_stock;
                tracing::info!(
                    "empire: picked up {} from the pile at {}: stock {} -> {}; carried {was} -> {have}{}",
                    units(i, picked),
                    OPS[i].name,
                    s.stock,
                    e.ops[i].stock,
                    if from_stock < picked { format!(" ({} not from the stock)", picked - from_stock) } else { String::new() }
                );
                e.next_rows_ms = 0;
            }
        }
        e.pile_seen[i] = Some(have);
    }
}

unsafe fn step(image: usize, handler: usize, e: &mut Empire, now: u64) {
    // SAFETY: by contract, throughout.
    unsafe {
        let me = call(handler, &[]);
        let me = [me[0], me[1]];
        if me == [0, 0] || !crate::modsave::ready() {
            crate::shopprompt::offer(Source::Empire, None);
            return;
        }
        let inventory = call(image + INVENTORY_ID_FROM_PED, &[me[0], me[1]])[0] as u32;
        if inventory != 0xc000_0003 && inventory != 0xc000_0002 {
            // Not the player's own inventory yet (0xc0000001 at the start).
            crate::shopprompt::offer(Source::Empire, None);
            return;
        }
        let r = call(image + GET_ENTITY_COORDS, &[me[0], me[1], 1]);
        let pos = [f32::from_bits(r[0] as u32), f32::from_bits((r[0] >> 32) as u32), f32::from_bits(r[1] as u32)];

        // A money request that ended.
        if let Some(job) = e.job.take() {
            match crate::shopbank::take(job.ticket) {
                Some(o) => finish(image, me, e, job.what, &o, now),
                None => e.job = Some(job),
            }
        }
        // A bag job that ended.
        if let Some((ticket, worth, goods)) = e.drop {
            if let Some(value) = crate::shopfence::take(ticket) {
                e.drop = None;
                for k in 0..OPS.len() {
                    e.sold_from_bag(k, goods[k]);
                }
                carried_check(image, inventory, e);
                if value > 0 {
                    let ticket = crate::shopbank::start(value.min(i64::from(u32::MAX)) as u32, "Cartel transfer");
                    e.job = Some(Job { ticket, what: Pending::Stash { value, goods } });
                } else {
                    tracing::warn!("empire: the stash worth {worth} was not taken");
                    let text = "Not sold: the game would not take your stash. You still carry it.".to_owned();
                    menu::status(text.clone());
                    e.said = Some((text, Instant::now() + Duration::from_secs(6)));
                }
            }
        }
        if let Some((ticket, what)) = e.bag {
            if let Some(d) = crate::shopbag::take(ticket) {
                e.bag = None;
                bag_done(image, inventory, e, what, d, now);
            }
        }

        // Test drivers: moves, rows asked for, frames, the death test.
        for g in e.gotos.iter_mut().filter(|g| !g.2 && crate::shopgoto::due(g.1, now)) {
            g.2 = true;
            match goto_place(&g.0) {
                Some(to) => {
                    put(image, me, to);
                    tracing::info!("empire test: moved to {} ({:.2}, {:.2}, {:.2})", g.0, to[0], to[1], to[2]);
                }
                None => tracing::warn!("empire test: no place {:?}", g.0),
            }
        }
        let asked_now: Vec<String> = e
            .asks
            .iter_mut()
            .filter(|a| !a.2 && crate::shopgoto::due(a.1, now))
            .map(|a| {
                a.2 = true;
                a.0.clone()
            })
            .collect();
        for what in asked_now {
            match ask_key(&what) {
                Some(k) => {
                    tracing::info!("empire test: asks for {what} ({k:#x}) as the menu would");
                    ask(k);
                }
                None => tracing::warn!("empire test: no row {what:?}"),
            }
        }
        let shots_due = e.shot_times.iter_mut().filter(|t| !t.1 && crate::shopgoto::due(t.0, now)).map(|t| t.1 = true).count();
        for _ in 0..shots_due {
            frame(e, now);
        }
        if let Some(k) = e.kill.as_mut().filter(|k| !k.1 && crate::shopgoto::due(k.0, now)) {
            k.1 = true;
            call(image + SET_ENTITY_HEALTH, &[me[0], me[1], 0, 0, 0, 0, 0]);
            tracing::info!("empire test: the player's health set to 0 (LARP_EMPIRE_KILL); carrying {:?}", e.load);
            e.shots.extend([now + 1500, now + 4000]);
        }
        if let Some(p) = e.shots.iter().position(|&t| now >= t) {
            e.shots.remove(p);
            if let Ok(dir) = std::env::var("LARP_CAPTURE") {
                let _ = std::fs::write(std::path::Path::new(&dir).join("now"), b"");
                tracing::info!("empire: frame asked for");
            }
        }

        trouble(image, me, pos, e, now);

        // The drug piles at the operations (job 5).
        piles(image, inventory, pos, e, now);

        // Production, once a second; a carried load is lost when the player
        // dies or is arrested.
        if now >= e.next_count_ms {
            e.next_count_ms = now + 1000;
            produce(image, e);
            let dead = call(image + DEAD_OR_DYING, &[me[0], me[1], 1])[0] & 0xff != 0;
            let arrested = call(image + BEING_ARRESTED, &[me[0], me[1], 1])[0] & 0xff != 0
                || call(image + PED_BEING_ARRESTED, &[me[0], me[1]])[0] & 0xff != 0
                || call(image + PED_CUFFED, &[me[0], me[1]])[0] & 0xff != 0;
            // The carried stock is the game's own items: read it from them.
            if let Some(l) = e.restore_candidate(now, dead || arrested) {
                let item = crate::shopbag::PRODUCT_ITEMS[l.op];
                let have = crate::shopbag::carried(image, inventory, item);
                if have <= 0 {
                    e.restored = None;
                    // LARP_BAG_NOFETCH=1 (a probe): leave the bag where the game put it.
                    let fetch_on = std::env::var("LARP_BAG_NOFETCH").as_deref() != Ok("1");
                    if let Some((bag, to)) = crate::shopbag::bag_away(image, inventory, item).filter(|_| fetch_on) {
                        tracing::info!("empire: the state file has {} {} carried; the game moved the bag holding them off the player at the load: it is moved back", l.units, OPS[l.op].product);
                        if let Ok(t) = crate::shopbag::fetch(image, inventory, bag, to, item) {
                            e.bag = Some((t, BagJob::Fetch { load: l }));
                        }
                    } else if fetch_on {
                        tracing::info!("empire: the state file has {} {} carried and the bag has none (a state from before the bag): they are put in the bag", l.units, OPS[l.op].product);
                        if let Ok(t) = crate::shopbag::load(image, inventory, item, l.units) {
                            e.bag = Some((t, BagJob::Restore { load: l }));
                        }
                    }
                }
            }
            if e.bag.is_none() && e.drop.is_none() && e.lost.is_none() && !dead {
                let had = e.goods;
                carried_check(image, inventory, e);
                stowed_check(image, inventory, e, had, now);
                crate::shopfence::tell(image, inventory, now);
                let worth = crate::shopfence::worth(image, inventory);
                e.loot = worth.is_some();
                e.stash = worth.filter(|_| matches!(e.at, Some((1, _))));
            }
            if let Some(l) = e.load {
                let selling = matches!(e.job, Some(Job { what: Pending::Sell { .. }, .. })) || matches!(e.bag, Some((_, BagJob::Sell { .. }))) || e.drop.is_some() || matches!(e.job, Some(Job { what: Pending::Stash { .. }, .. }));
                if (dead || arrested) && !selling && e.lost.is_none() {
                    tracing::info!("empire: {} carrying {}: what the game does with them is checked when that is over", if dead { "died" } else { "arrested" }, goods_text(&e.goods));
                    e.lost = Some((l, now, dead));
                }
            }
            // Over (respawned, or 15 s after an arrest): the items the game
            // kept are taken away (the empire's rule: stock carried is lost),
            // every product.
            if let Some((_, at, was_dead)) = e.lost {
                let over = if was_dead { !dead && now > at + 3000 } else { now > at + 15_000 };
                if over && e.bag.is_none() {
                    e.lost = None;
                    let had = e.goods;
                    let mut left: Goods = [0; OPS.len()];
                    for (k, n) in left.iter_mut().enumerate() {
                        *n = crate::shopbag::carried(image, inventory, crate::shopbag::PRODUCT_ITEMS[k]).clamp(0, i64::from(u32::MAX)) as u32;
                    }
                    tracing::info!("empire: after the {}, the game had left {} of the {} carried", if was_dead { "death" } else { "arrest" }, goods_text(&left), goods_text(&had));
                    if let Some(first) = (0..OPS.len()).find(|&k| left[k] > 0) {
                        match crate::shopbag::sell(image, inventory, crate::shopbag::PRODUCT_ITEMS[first], left[first]) {
                            Ok(t) => e.bag = Some((t, BagJob::Lose { asked: left, lost: [0; OPS.len()], dead: was_dead, now: first })),
                            Err(why) => tracing::warn!("empire: the carried stock could not be taken away: {why}"),
                        }
                    } else {
                        e.load = None;
                        e.goods = [0; OPS.len()];
                        crate::shopmap::refresh();
                        let text = format!("{}. You lost the {} you carried.", if was_dead { "Wasted" } else { "Busted" }, goods_text(&had));
                        tracing::info!("empire: {text} (the game took them)");
                        menu::status(text);
                    }
                }
            }
        }

        // Rows the menu asked for.
        let asked = std::mem::take(&mut *ASKED.lock().unwrap_or_else(|x| x.into_inner()));
        for k in asked {
            act(image, inventory, e, k);
        }

        // The line at a spot.
        prompt(image, me, inventory, pos, e, now);

        // The rows' names, and whether they are listed.
        if now >= e.next_rows_ms {
            e.next_rows_ms = now + 2000;
            rename_rows(e);
        }
    }
}

/// `op:<n>`, `sell:<n>` or `x,y,z[,h]`.
fn goto_place(what: &str) -> Option<[f32; 4]> {
    if let Some(n) = what.strip_prefix("op:") {
        let op = OPS.get(n.parse::<usize>().ok()?.checked_sub(1)?)?;
        return Some(op.spot);
    }
    if let Some(n) = what.strip_prefix("sell:") {
        let s = SELL_POINTS.get(n.parse::<usize>().ok()?.checked_sub(1)?)?;
        return Some([s.spot[0], s.spot[1], s.spot[2], 0.0]);
    }
    let v: Vec<f32> = what.split(',').filter_map(|t| t.trim().parse().ok()).collect();
    (v.len() >= 3).then(|| [v[0], v[1], v[2], v.get(3).copied().unwrap_or(0.0)])
}

/// `buy:<n>`, `supplies:<n>`, ..., `summary`.
fn ask_key(what: &str) -> Option<u32> {
    if what == "summary" {
        return Some(SUMMARY);
    }
    let (action, n) = what.split_once(':')?;
    let a = ACTIONS.iter().position(|x| *x == action)?;
    let i = n.parse::<usize>().ok()?.checked_sub(1)?;
    (i < OPS.len() && listed(i)).then(|| key(i, a))
}

/// Production since the last count, in in-game minutes (times the test's
/// scale): units made while supplies last, up to the cap; a raid on stock
/// left full too long.
///
/// # Safety
/// As `call`.
unsafe fn produce(image: usize, e: &mut Empire) {
    // SAFETY: by contract.
    let c = unsafe { crate::shopclock::now(image) };
    let minute = c.epoch.div_euclid(60);
    if e.last_minute < 0 || minute < e.last_minute {
        if e.last_minute >= 0 {
            tracing::info!("empire clock: went back ({} -> {minute}); production counts from now", e.last_minute);
        }
        e.last_minute = minute;
        return;
    }
    let real = minute - e.last_minute;
    if real == 0 {
        return;
    }
    e.last_minute = minute;
    let scaled = real as f64 * e.scale + e.scaled_carry;
    let minutes = scaled.floor();
    e.scaled_carry = scaled - minutes;
    let mut changed = Vec::new();
    for (i, s) in e.ops.iter_mut().enumerate() {
        // (Nothing is made while the lab is in trouble: what lies there is what there is to save.)
        if !s.owned || s.held(i) || i == ACID && e.trouble.is_some() {
            continue;
        }
        if s.shut > 0 {
            s.shut = s.shut.saturating_sub(minutes as u32);
            if s.shut == 0 {
                changed.push(format!("{}: open again", OPS[i].name));
                menu::status(format!("The cops are off your {}. It's open again.", OPS[i].name.to_lowercase()));
            }
            continue;
        }
        let op = &OPS[i];
        let cap = s.cap(op);
        let before = (s.supplies, s.stock);
        if let Some(l) = lab(i) {
            s.smoke = s.smoke.saturating_sub(minutes as u32);
            if s.cooking > 0 {
                let done = f64::from(s.progress) + f64::from(s.rate(op)) * minutes / 60.0 * 1000.0;
                if done >= f64::from(s.cooking) * 1000.0 {
                    s.stock += s.cooking;
                    (s.cooking, s.progress) = (0, 0);
                    menu::status(format!("Your {} is done. {} are in front of the {}.", l.short, first_up(&units(i, s.stock)), l.bench));
                } else {
                    s.progress = done as u32;
                }
            }
        } else if s.supplies > 0 && s.stock < cap {
            let made = f64::from(s.progress) + f64::from(s.rate(op)) * minutes / 60.0 * 1000.0;
            let units = (made / 1000.0).floor().min(f64::from(u32::MAX)) as u32;
            let units_can = units.min(s.supplies).min(cap - s.stock);
            s.supplies -= units_can;
            s.stock += units_can;
            s.progress = if units_can == units { (made - f64::from(units) * 1000.0) as u32 } else { 0 };
        } else {
            s.progress = 0;
        }
        if s.stock >= cap {
            if s.full_since == 0 {
                s.full_since = minute.max(1);
            } else if !s.security && i != ACID && minute - s.full_since >= raid_after_hours() * 60 {
                let lost = (f64::from(s.stock) * raid_share()).round() as u32;
                s.stock -= lost;
                s.full_since = 0;
                let text = format!("Raid at {}: {lost} {} of stock taken. The stock was full for {} in-game hours. Buy security to stop raids.", op.name, op.product, raid_after_hours());
                tracing::info!("empire: {text}");
                menu::status(text);
            }
        } else {
            s.full_since = 0;
        }
        if before != (s.supplies, s.stock) {
            changed.push(format!("{}: supplies {} -> {}, stock {} -> {}/{}", op.name, before.0, s.supplies, before.1, s.stock, cap));
        }
    }
    if !changed.is_empty() {
        tracing::info!("empire production: {real} in-game min ({minutes} counted, scale {}) at {:02}:{:02} day {} (epoch {}): {}", e.scale, c.hours, c.minutes, c.day, c.epoch, changed.join("; "));
    }
}

/// What buying row `action` of operation `i` does (paid or free); its text.
fn apply(e: &mut Empire, i: usize, action: usize, units: u32, paid: &str) -> String {
    let op = &OPS[i];
    match action {
        0 => {
            // (Bought while he rents it: what is in it stays his.)
            if e.ops[i].rented() {
                crate::shopbrian::says(Says::Bought);
            }
            let was = if e.ops[i].rented() { e.ops[i] } else { OpState::default() };
            e.ops[i] = OpState { owned: true, rent_day: 0, rent_owed: 0, paid: if paid == "free" { 1 } else { op.price().max(1) }, ..was };
            crate::shopmap::refresh();
            if let Some(l) = lab(i) {
                return format!("{} is yours, for {paid}. Buy supplies, then go {} at the {}.", op.name, if i == LAB { "cook" } else { "make a batch" }, l.bench);
            }
            if i < GANGS && !LESSONS {
                return format!("{} is now yours, for {paid}, and its gang works for you. Buy supplies next: it makes {} while supplies last.", op.name, op.product);
            }
            if i < GANGS {
                return format!("You bought {} for {paid}. The gang there does not know it yet. Go and teach them a lesson, and they work for you.", op.name);
            }
            format!("{} is now yours, for {paid}. Buy supplies next: it makes {} while supplies last.", op.name, op.product)
        }
        1 => {
            e.ops[i].supplies = (e.ops[i].supplies + units).min(e.ops[i].supply_cap(op));
            format!("Bought {units} supplies for {} for {paid}. Supplies {}/{}.", op.name, e.ops[i].supplies, e.ops[i].supply_cap(op))
        }
        _ => {
            let what = ACTIONS[action];
            match action {
                2 => e.ops[i].equipment = true,
                3 => e.ops[i].staff = true,
                _ => e.ops[i].security = true,
            }
            let effect = match action {
                2 => format!("production {:.1} an in-game hour", e.ops[i].rate(op)),
                3 => format!("room for {} {} and {} supplies", e.ops[i].cap(op), op.product, e.ops[i].supply_cap(op)),
                _ if i == ACID => "cops and thieves come less often, half the heat at a sale".to_owned(),
                _ => "no raids, half the heat at a sale".to_owned(),
            };
            format!("Bought {what} for {} for {paid}: {effect}.", op.name)
        }
    }
}

fn tried_out(s: &OpState) -> bool {
    s.owned && s.paid == 0 && !s.rented()
}

fn rent_a_day() -> i64 {
    cfg::int(K::OP_ACID_RENT)
}

/// What a sale of the lab brings: 5 % less than he paid.
fn lab_sale(paid: i64) -> i64 {
    // (1: it was free.)
    if paid <= 1 { 0 } else { paid - paid / 20 }
}

/// The acid lab rented, given back or sold: the line for him.
fn brian(e: &mut Empire, a: usize) -> String {
    let s = e.ops[ACID];
    let today = e.trouble_epoch.div_euclid(86_400);
    let fits = match a {
        RENT => !s.owned,
        LEAVE => s.rented(),
        _ => s.owned && !s.rented(),
    };
    if !fits || today <= 0 {
        return "Try again in a moment.".to_owned();
    }
    if a == RENT {
        if !e.gate_open() {
            crate::shopbrian::says(Says::Stranger);
            return "Brian only rents to people who own a business.".to_owned();
        }
        let rent = rent_a_day();
        let short = rent - crate::shopbank::balance();
        if short > 0 {
            crate::shopbrian::says(Says::Broke);
            return format!("You need {} more in the Bank of Hialeah. Deposit it there first.", money(short));
        }
        crate::shopbank::charge(rent, "Lab rent");
        crate::shopbrian::says(Says::Rented);
        e.ops[ACID] = OpState { owned: true, rent_day: today, ..OpState::default() };
        crate::shopmap::refresh();
        return format!("You're renting the Acid Lab from Brian. {} a day comes out of your bank. Buy supplies next.", money(rent));
    }
    if a == LEAVE && (e.trouble.is_some() || e.lab_far < DOOR_CLEAR) {
        crate::shopbrian::says(Says::NotNow);
    }
    if e.trouble.is_some() {
        return "Not while the lab is in trouble.".to_owned();
    }
    if e.lab_far < DOOR_CLEAR {
        return "Leave the lab first. The door locks behind you.".to_owned();
    }
    if !e.sure.take().is_some_and(|x| x.0 == a && x.1.elapsed() < Duration::from_secs(10)) {
        e.sure = Some((a, Instant::now()));
        return "Everything in the lab goes with it, upgrades too. Press it once more to be sure.".to_owned();
    }
    e.ops[ACID] = OpState::default();
    crate::shopmap::refresh();
    if a == LEAVE {
        // (What he still owes is taken as far as it goes.)
        let paid = s.rent_owed.min(crate::shopbank::balance());
        if paid > 0 {
            crate::shopbank::charge(paid, "Lab rent");
        }
        crate::shopbrian::says(Says::GaveBack);
        return "You gave the Acid Lab back to Brian. No more rent.".to_owned();
    }
    let back = lab_sale(s.paid);
    if back > 0 {
        crate::shopbank::put(back, "Sold: Acid Lab");
        format!("Acid Lab sold. {} is in your bank.", money(back))
    } else {
        "You gave up the Acid Lab.".to_owned()
    }
}

/// How the lab stands, for Brian's texts (the last known while the state is busy).
pub(crate) fn lab_now() -> crate::shopbrian::Lab {
    static LAST: Mutex<Option<crate::shopbrian::Lab>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if let Ok(g) = STATE.try_lock() && let Some(e) = g.as_ref() {
        let s = &e.ops[ACID];
        *last = Some(crate::shopbrian::Lab { owned: s.owned, rented: s.rented(), owed: s.rent_owed, a_day: rent_a_day() });
    }
    last.unwrap_or_default()
}

/// By text: he rents the lab.
pub(crate) fn text_rent() {
    ask(key(ACID, RENT));
}

/// By text: he gives it back (Brian asked him twice already).
pub(crate) fn text_back() {
    if let Some(e) = STATE.lock().unwrap_or_else(|x| x.into_inner()).as_mut() {
        e.sure = Some((LEAVE, Instant::now()));
    }
    ask(key(ACID, LEAVE));
}

/// The rent since the last look: what is owed now.
fn rent_due(s: &mut OpState, today: i64, a_day: i64) -> i64 {
    if s.rented() && today > s.rent_day {
        s.rent_owed += (today - s.rent_day).min(30) * a_day;
        s.rent_day = today;
        return s.rent_owed;
    }
    0
}

/// Brian's rent, once a day of the title's; three days late and he takes the
/// lab back.
fn rent(e: &mut Empire, now: u64) {
    let today = e.trouble_epoch.div_euclid(86_400);
    let a_day = rent_a_day();
    let new = rent_due(&mut e.ops[ACID], today, a_day) > 0;
    let owed = e.ops[ACID].rent_owed;
    if owed == 0 || now < e.rent_at && !new {
        return;
    }
    e.rent_at = now + 5_000;
    let paid = owed.min(crate::shopbank::balance());
    if paid > 0 {
        crate::shopbank::charge(paid, "Lab rent");
        e.ops[ACID].rent_owed -= paid;
        e.next_rows_ms = 0;
        tracing::info!("empire: {} rent for the acid lab, {} owed", money(paid), money(e.ops[ACID].rent_owed));
    }
    let left = e.ops[ACID].rent_owed;
    if left > a_day * RENT_LATE && e.lab_far > DOOR_CLEAR && e.trouble.is_none() {
        e.ops[ACID] = OpState::default();
        crate::shopmap::refresh();
        tracing::info!("empire: Brian took the acid lab back, {} owed", money(left));
        crate::shopbrian::says(Says::TookBack);
        e.tell(now, "Brian: you never paid me man. im taking the lab back");
    } else if new && left > 0 {
        crate::shopbrian::says(Says::Late);
        e.tell(now, &format!("Brian: rents late man. you owe me {}", money(left)));
    } else if new {
        crate::shopbrian::says(Says::Paid);
        e.tell(now, &format!("You paid Brian {} rent for the lab.", money(paid)));
    }
}

/// The lab's buttons for Brian, as they stand, and those not shown; None while
/// the state is busy.
pub(crate) fn rent_live() -> Option<(Vec<(u32, menu::Live)>, Vec<u32>)> {
    let guard = STATE.try_lock().ok()?;
    let e = guard.as_ref()?;
    let s = &e.ops[ACID];
    let sure = |a| e.sure.is_some_and(|x| x.0 == a && x.1.elapsed() < Duration::from_secs(10));
    let shown = if !s.owned {
        e.gate_open().then(|| (RENT, "Rent from Brian", format!("{} a day", money(rent_a_day()))))
    } else if s.rented() {
        Some((LEAVE, if sure(LEAVE) { "Press again to confirm" } else { "Give it back to Brian" }, "No charge".to_owned()))
    } else {
        let back = lab_sale(s.paid);
        let name = if sure(SELL) { "Press again to confirm" } else if back > 0 { "Sell it" } else { "Give it up" };
        Some((SELL, name, if back > 0 { money(back) } else { "No charge".to_owned() }))
    };
    let hidden = [RENT, LEAVE, SELL].into_iter().filter(|a| shown.as_ref().is_none_or(|x| x.0 != *a)).map(|a| key(ACID, a)).collect();
    let live = shown.into_iter().map(|(a, name, price)| (key(ACID, a), menu::Live { button: Some(name.into()), price: Some(price), ..Default::default() })).collect();
    Some((live, hidden))
}

/// A row asked for (A, A on it, or a test).
///
/// # Safety
/// As `call`.
unsafe fn act(image: usize, inventory: u32, e: &mut Empire, k: u32) {
    let text = if k == SUMMARY {
        if e.owed > 0 && e.job.is_none() {
            let ticket = crate::shopbank::start(e.owed.min(i64::from(u32::MAX)) as u32, "Drug sale");
            e.job = Some(Job { ticket, what: Pending::Owed { amount: e.owed } });
            format!("Paying in the {} you are owed.", money(e.owed))
        } else {
            summary(e)
        }
    } else {
        let i = ((k >> 4) & 0xfff) as usize;
        let a = (k & 0xf) as usize;
        let Some(op) = OPS.get(i) else { return };
        // The shop's price row ("free"), or a test's LARP_EMPIRE_FREE=1.
        let free = menu::free() || std::env::var("LARP_EMPIRE_FREE").as_deref() == Ok("1");
        // (price, supply units) of what is asked, or why not.
        let wanted: Result<(i64, u32), String> = match a {
            RENT | LEAVE | SELL if i == ACID => Err(brian(e, a)),
            0 if e.ops[i].rented() => Ok((op.price(), 0)),
            0 if e.ops[i].owned => {
                let s = e.ops[i];
                Err(format!(
                    "{}: owned. Supplies {}/{}, stock {}/{} ({} at a buyer), {:.1} {} an in-game hour. Upgrades: equipment {}, staff {}, security {}.",
                    op.name,
                    s.supplies,
                    s.supply_cap(op),
                    s.stock,
                    s.cap(op),
                    money(e.stock_value(i)),
                    s.rate(op),
                    op.product,
                    yes(s.equipment),
                    yes(s.staff),
                    yes(s.security)
                ))
            }
            0 if !e.gate_open() => Err(format!("{} is not for sale yet. Buy a business first.", op.name)),
            0 => Ok((op.price(), 0)),
            _ if !e.ops[i].owned => Err(format!("Buy {} first.", op.name)),
            1 if e.ops[i].shut > 0 => Err(format!("The cops shut {} down. You can buy supplies again in {}.", op.name, e.ops[i].shut_text())),
            1 => {
                let s = e.ops[i];
                let need = s.supply_cap(op).saturating_sub(s.supplies);
                if need == 0 { Err(format!("Supplies for {} are full ({}).", op.name, s.supplies)) } else { Ok((i64::from(need) * crate::business::upgrades::supply_cost(op), need)) }
            }
            2..=4 => {
                let have = match a {
                    2 => e.ops[i].equipment,
                    3 => e.ops[i].staff,
                    _ => e.ops[i].security,
                };
                if have { Err(format!("You already own {} for {}.", ACTIONS[a], op.name)) } else { Ok((upgrade_price(i, a), 0)) }
            }
            _ => return,
        };
        match wanted {
            Err(text) => text,
            Ok((price, units)) if free => {
                tracing::info!("empire: {} {}: free (the shop's price row says free), {} not taken", op.name, ACTIONS[a], money(price));
                apply(e, i, a, units, "free")
            }
            Ok(_) if e.job.is_some() => format!("{} not bought. Another payment is in progress. Try again in a moment.", first_up(&thing(i, a))),
            Ok((price, units)) => {
                // SAFETY: by contract.
                match unsafe { crate::shopmoney::start(image, inventory, Ask::Charge(price.min(i64::from(u32::MAX - 1)) as u32), "the empire") } {
                    Ok(ticket) => {
                        e.job = Some(Job { ticket, what: Pending::Buy { i, action: a, price, units } });
                        format!("Paying {} for {}.", money(price), thing(i, a))
                    }
                    Err(why) => format!("{} not bought. {why}", first_up(&thing(i, a))),
                }
            }
        }
    };
    tracing::info!("empire: {text}");
    menu::status(text);
    e.next_rows_ms = 0;
}

/// A money request of the empire's ended: its outcome applied.
///
/// # Safety
/// As `call`.
unsafe fn finish(image: usize, me: [u64; 2], e: &mut Empire, what: Pending, o: &crate::shopmoney::Outcome, now: u64) {
    let text = match what {
        Pending::Buy { i, action, price, units } => {
            if o.charged() || o.charged_some() {
                let paid = -o.delta();
                e.spent += paid;
                if paid != price {
                    tracing::warn!("empire: {} {}: {} taken, not the price {}", OPS[i].name, ACTIONS[action], money(paid), money(price));
                }
                apply(e, i, action, units, &money(paid))
            } else {
                format!("{} not bought: {}. Nothing was taken.", first_up(&thing(i, action)), o.why())
            }
        }
        Pending::Sell { sold, paid, value, buyer, site, km } => {
            let got = o.paid_in();
            let place = buyer.map_or_else(|| format!("at {}", OPS[site].name), |j| format!("to the {}", SELL_POINTS[j].name));
            // The items left the bag before the payment (shopbag); what is
            // still carried is read from the game's items each second.
            e.earned += value;
            e.sales += 1;
            crate::shopmap::refresh();
            let rest = value - got;
            e.owed += rest;
            let first = (0..OPS.len()).find(|&k| sold[k] > 0).unwrap_or(0);
            // SAFETY: by contract.
            let heat = if buyer.is_some() { unsafe { heat(image, me, e, Load { op: first, units: sold[first] }) } } else { String::new() };
            let carried = |k: usize| if buyer.is_some() { format!(" ({:.1} km carried)", km[k]) } else { String::new() };
            for k in (0..OPS.len()).filter(|&k| sold[k] > 0) {
                tracing::info!("empire: sale {place}: {} for {}{}", units(k, sold[k]), money(paid[k]), carried(k));
            }
            // One product: one sentence; several: the total, then one
            // sentence per product.
            let what = if kinds(&sold) == 1 {
                format!("Sold {} {place} for {}{}.", units(first, sold[first]), money(value), carried(first))
            } else {
                let each: Vec<String> = (0..OPS.len()).filter(|&k| sold[k] > 0).map(|k| format!(" {}: {}{}.", first_up(&units(k, sold[k])), money(paid[k]), carried(k))).collect();
                format!("Sold your load {place} for {}.{}", money(value), each.concat())
            };
            if rest > 0 {
                format!("{what} Your bank is full: {} paid in, {} owed. Select the Empire summary on your phone to pay it in later.{heat}", money(got), money(rest))
            } else {
                format!("{what}{heat}")
            }
        }
        Pending::Stash { value, goods } => {
            let got = o.paid_in();
            let rest = value - got;
            e.earned += value;
            e.sales += 1;
            e.owed += rest;
            crate::shopmap::refresh();
            // SAFETY: by contract.
            let heat = (0..OPS.len()).find(|&k| goods[k] > 0).map(|k| unsafe { heat(image, me, e, Load { op: k, units: goods[k] }) }).unwrap_or_default();
            if rest > 0 {
                format!("The cartel wired you {}. Your bank is full: {} is owed. Select the Empire summary on your phone to pay it in later.{heat}", money(got), money(rest))
            } else {
                format!("The cartel wired you {}.{heat}", money(value))
            }
        }
        Pending::Owed { amount } => {
            let got = o.paid_in().min(e.owed);
            e.owed -= got;
            if got == amount { format!("Paid in the {} you were owed.", money(got)) } else { format!("Paid in {} of the {} you were owed. {} is still owed: your bank is full.", money(got), money(amount), money(e.owed)) }
        }
    };
    tracing::info!("empire: {text}");
    menu::status(text.clone());
    e.said = Some((text, Instant::now() + Duration::from_secs(6)));
    e.next_rows_ms = 0;
    e.shots.push(now + 2000);
}

/// The end of a bag job: what the game took into or out of the bag.
///
/// # Safety
/// As `step`.
unsafe fn bag_done(image: usize, inventory: u32, e: &mut Empire, what: BagJob, d: crate::shopbag::Done, now: u64) {
    let text = match what {
        BagJob::Load { op, asked } => {
            let got = d.moved.min(e.ops[op].stock);
            e.ops[op].stock -= got;
            if got > 0 {
                e.ops[op].full_since = 0;
            }
            // SAFETY: by contract.
            unsafe { carried_check(image, inventory, e) };
            crate::shopmap::refresh();
            let bag = if d.new_bag { " You got a Stash Bag to carry them." } else { "" };
            // SAFETY: by contract.
            let has_bag = unsafe { crate::shopfence::has_bag(image, inventory) };
            match got {
                0 if d.fetched && !has_bag => "Not done: your Stash Bag is in a vehicle and could not be moved back to you.".to_owned(),
                0 if asked == 0 && d.fetched => format!("Your Stash Bag is back with you. Pick up the {} from the pile.", OPS[op].product),
                0 if asked == 0 && d.new_bag => format!("You got a Stash Bag. Pick up the {} from the pile.", OPS[op].product),
                0 if asked == 0 => format!("You have a Stash Bag. Pick up the {} from the pile.", OPS[op].product),
                0 => format!("Your bag is full. Nothing was loaded. Sell what you carry first.{bag}"),
                n if n < asked => format!("Your bag is full. Loaded {n} of {}.{bag}", units(op, asked)),
                n if e.ops[op].stock > 0 => format!("Loaded {} at {}. {} stay: you carry {} at most.{bag}", units(op, n), OPS[op].name, e.ops[op].stock, crate::shopbag::CARRY_MOST),
                n => format!("Loaded {} at {}. Take them to a buyer on the map.{bag}", units(op, n), OPS[op].name),
            }
        }
        BagJob::Sell { asked, mut sold, values, km, buyer, site, now: k } => {
            sold[k] = d.moved.min(asked[k]);
            e.sold_from_bag(k, sold[k]);
            tracing::info!("empire: sale: {} of {} out of the bag", sold[k], units(k, asked[k]));
            // The next product carried, then the money for all of them.
            if let Some(next) = (k + 1..OPS.len()).find(|&j| asked[j] > 0) {
                // SAFETY: by contract.
                match unsafe { crate::shopbag::sell(image, inventory, crate::shopbag::PRODUCT_ITEMS[next], asked[next]) } {
                    Ok(t) => {
                        e.bag = Some((t, BagJob::Sell { asked, sold, values, km, buyer, site, now: next }));
                        return;
                    }
                    Err(why) => tracing::warn!("empire: sale: the {} were not taken out: {why}", OPS[next].product),
                }
            }
            // SAFETY: by contract.
            unsafe { carried_check(image, inventory, e) };
            let mut paid = [0i64; OPS.len()];
            for j in 0..OPS.len() {
                paid[j] = values[j] * i64::from(sold[j]) / i64::from(asked[j].max(1));
            }
            let value: i64 = paid.iter().sum();
            if kinds(&sold) == 0 {
                format!("Not sold: the game would not take the {} out of your bag. You still carry them.", goods_text(&asked))
            } else {
                let ticket = crate::shopbank::start(value.min(i64::from(u32::MAX)) as u32, "Drug sale");
                e.job = Some(Job { ticket, what: Pending::Sell { sold, paid, value, buyer, site, km } });
                return;
            }
        }
        BagJob::Fetch { load } => {
            // SAFETY: by contract.
            unsafe { carried_check(image, inventory, e) };
            tracing::info!("empire: after the move the player carries {} of the {} {} saved as carried", e.load.map_or(0, |l| l.units), load.units, OPS[load.op].product);
            return;
        }
        BagJob::Restore { load } => {
            // SAFETY: by contract.
            unsafe { carried_check(image, inventory, e) };
            tracing::info!("empire: {} of the {} {} saved as carried are in the bag now", d.moved, load.units, OPS[load.op].product);
            return;
        }
        BagJob::Lose { asked, mut lost, dead, now: k } => {
            lost[k] = d.moved.min(asked[k]);
            if let Some(next) = (k + 1..OPS.len()).find(|&j| asked[j] > 0) {
                // SAFETY: by contract.
                match unsafe { crate::shopbag::sell(image, inventory, crate::shopbag::PRODUCT_ITEMS[next], asked[next]) } {
                    Ok(t) => {
                        e.bag = Some((t, BagJob::Lose { asked, lost, dead, now: next }));
                        return;
                    }
                    Err(why) => tracing::warn!("empire: the carried {} could not be taken away: {why}", OPS[next].product),
                }
            }
            // SAFETY: by contract.
            unsafe { carried_check(image, inventory, e) };
            format!("{}. You lost the {} you carried.", if dead { "Wasted" } else { "Busted" }, goods_text(&lost))
        }
    };
    tracing::info!("empire: {text} (bag job: {d:?})");
    menu::status(text.clone());
    e.said = Some((text, Instant::now() + Duration::from_secs(6)));
    e.next_rows_ms = 0;
    e.shots.push(now + 2000);
}

/// The carried load from the game's own items: the first product the
/// player carries (our saved "load" line is only a cross-check).
///
/// # Safety
/// As `step`.
unsafe fn carried_check(image: usize, inventory: u32, e: &mut Empire) {
    let counts: Vec<i64> = crate::shopbag::PRODUCT_ITEMS.iter().map(|&id| {
        // SAFETY: by contract.
        unsafe { crate::shopbag::carried(image, inventory, id) }
    }).collect();
    let now = e.load.map(|l| (l.op, counts[l.op])).filter(|x| x.1 > 0).or_else(|| counts.iter().position(|&c| c > 0).map(|i| (i, counts[i])));
    let new = now.map(|(op, c)| Load { op, units: c.min(i64::from(u32::MAX)) as u32 });
    let mut goods: Goods = [0; OPS.len()];
    for (g, c) in goods.iter_mut().zip(&counts) {
        *g = (*c).clamp(0, i64::from(u32::MAX)) as u32;
    }
    if goods != e.goods || new.is_some() != e.load.is_some() {
        tracing::info!("empire: the carried stock from the game's items: {} (was {})", goods_text(&goods), goods_text(&e.goods));
        crate::shopmap::refresh();
    }
    e.load = new;
    e.goods = goods;
}

fn yes(b: bool) -> &'static str {
    if b { "yes" } else { "no" }
}

fn summary(e: &Empire) -> String {
    let owned: Vec<usize> = (0..OPS.len()).filter(|i| e.ops[*i].owned).collect();
    let value: i64 = owned.iter().map(|i| e.stock_value(*i)).sum();
    let load = match (e.load, kinds(&e.goods)) {
        (None, _) => "nothing carried".to_owned(),
        (Some(l), 0 | 1) => format!("carrying {} from {} ({} at the farthest buyer)", units(l.op, l.units), OPS[l.op].name, money(best_sale(l))),
        (Some(_), _) => format!("carrying {} (up to {} at a buyer)", goods_text(&e.goods), money(goods_best(&e.goods))),
    };
    let owed = if e.owed > 0 { format!(" {} owed: select this again to pay it in.", money(e.owed)) } else { String::new() };
    format!("Empire: {} of {} operations. Stock worth {} at a buyer. {}. Earned {}, spent {}, {} sales.{owed}", owned.len(), (0..OPS.len()).filter(|&i| listed(i)).count(), money(value), first_up(&load), money(e.earned), money(e.spent), e.sales)
}

/// Where the line he sees belongs (for the title's floating prompt).
static LINE_AT: Mutex<Option<[f32; 3]>> = Mutex::new(None);

pub(crate) fn line_at() -> Option<[f32; 3]> {
    *LINE_AT.lock().unwrap_or_else(|e| e.into_inner())
}

/// Where he does business at operation `i`: its spot, but the Stash Bag is
/// taken at the pile itself (the owner's request of 2026-12-23).
fn stand(e: &Empire, i: usize) -> [f32; 3] {
    let s = &e.ops[i];
    let getting = matches!(e.bag, Some((_, BagJob::Load { asked: 0, .. })))
        || e.said.as_ref().is_some_and(|(text, until)| text.contains("Stash Bag") && Instant::now() < *until);
    if s.owned && s.stock > 0 && PILES[i].pickup.is_some() && ((!e.pile_bag && e.load.is_none()) || getting) {
        // (The first units lie at this side of it.)
        let c = pile_at(i);
        [c[0] - 0.5, c[1], c[2]]
    } else if s.owned && s.stock > 0 && PILES[i].pickup.is_none() {
        // (Loaded by the line alone: at the goods too, on the open side.)
        let (c, o) = (pile_at(i), OPS[i].spot);
        [c[0] + (o[0] - c[0]).clamp(-0.9, 0.9), c[1] + (o[1] - c[1]).clamp(-0.9, 0.9), c[2]]
    } else {
        [OPS[i].spot[0], OPS[i].spot[1], OPS[i].spot[2]]
    }
}

/// Goods that left him without a sale: put away in his car, most likely, for
/// the drive. The buyers stay on the map while they are there (they went from
/// it the moment he put his bag in the trunk: 2026-12-23).
///
/// # Safety
/// As `call`.
unsafe fn stowed_check(image: usize, inventory: u32, e: &mut Empire, had: Goods, now: u64) {
    let look = match e.stowed {
        _ if kinds(&e.goods) > 0 => None,
        None if kinds(&had) > 0 && e.job.is_none() => Some((had, now + STOWED_MS)),
        Some((g, until, next)) if now >= next => Some((g, until)).filter(|_| now < until),
        kept => {
            e.stowed = kept;
            return;
        }
    };
    let was = e.stowed;
    e.stowed = look.and_then(|(g, until)| {
        let mut away: Goods = [0; OPS.len()];
        for k in (0..OPS.len()).filter(|&k| g[k] > 0) {
            // SAFETY: by contract.
            away[k] = unsafe { crate::shopbag::put_away(image, inventory, crate::shopbag::PRODUCT_ITEMS[k]) };
        }
        (kinds(&away) > 0).then_some((away, until, now + 10_000))
    });
    if was.is_some() != e.stowed.is_some() {
        tracing::info!("empire: put away: {}", e.stowed.map_or_else(|| "nothing any more".to_owned(), |s| goods_text(&s.0)));
        crate::shopmap::refresh();
    }
}
/// So long the buyers stay for goods put away.
const STOWED_MS: u64 = 30 * 60_000;

/// How many more units of operation `i`'s goods he can load by its line while
/// he carries some already (none at a pile of pickups).
fn more(e: &Empire, i: usize) -> u32 {
    if PILES[i].pickup.is_some() { 0 } else { e.ops[i].stock.min(crate::shopbag::CARRY_MOST.saturating_sub(e.goods[i])) }
}

/// The best a load fetches at any buyer.
fn best_sale(l: Load) -> i64 {
    (0..SELL_POINTS.len()).map(|s| sale_value(l, s).0).max().unwrap_or(0)
}

/// The smoke of a cook: somebody calls, and a little later the police come.
///
/// # Safety
/// As `call`.
unsafe fn cops(image: usize, me: [u64; 2], pos: [f32; 3], e: &mut Empire, now: u64) {
    for (n, l) in LABS.iter().enumerate() {
        // SAFETY: by contract.
        unsafe { cops_of(image, me, pos, e, now, n, l) };
    }
}

/// # Safety
/// As `call`.
#[expect(clippy::too_many_arguments, reason = "the pass's own")]
unsafe fn cops_of(image: usize, me: [u64; 2], pos: [f32; 3], e: &mut Empire, now: u64, n: usize, l: &Lab) {
    let s = e.ops[l.op];
    if let Some(at) = e.call_at[n] {
        if s.cooking == 0 {
            e.call_at[n] = None;
        } else if s.progress >= at {
            e.call_at[n] = None;
            e.cops_at[n] = Some(now + COPS_MS);
            tracing::info!("empire: {} was called in, {} of {} done", OPS[l.op].name, s.progress / 1000, s.cooking);
            e.tell(now, if l.op == LAB { "Somebody called the cops about the smoke." } else { "Somebody called the cops on your lab." });
        }
    }
    if e.cops_at[n].is_none_or(|t| now < t) {
        return;
    }
    e.cops_at[n] = None;
    let spot = OPS[l.op].spot;
    if (pos[0] - spot[0]).hypot(pos[1] - spot[1]) < COPS_NEAR {
        let stars = if s.smoke > SMOKE_COOK * 2 { 2 } else { 1 };
        // SAFETY: by contract; the ped's two cells and the level.
        let (before, after) = unsafe {
            let level = || call(image + GET_WANTED, &[me[0], me[1]])[0] as i32;
            let before = level();
            if before < stars {
                call(image + RAISE_WANTED, &[me[0], me[1], stars as u64]);
            }
            (before, level())
        };
        tracing::info!("empire: the police at the lab: wanted level {before} -> {after}");
        e.tell(now, "The cops are here. Lose them.");
    } else {
        let lost = s.cooking + s.stock;
        let o = &mut e.ops[l.op];
        (o.cooking, o.progress, o.stock, o.full_since) = (0, 0, 0, 0);
        tracing::info!("empire: the police at the lab, nobody there: {lost} taken");
        if lost > 0 {
            e.tell(now, &format!("The cops hit the {} while you were gone. They took {}.", l.place, units(l.op, lost)));
        }
    }
}

/// The acid lab in trouble (the owner's words, 2026-12-24).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Trouble {
    thieves: bool,
    /// Milliseconds till they are there (the police) or gone (thieves).
    left: i64,
}

/// For the map.
static TROUBLE: AtomicBool = AtomicBool::new(false);
/// He is at the lab for the police; the thieves are fought from here on; and
/// this far off he has left them to it.
const LAB_NEAR: f32 = 100.0;
const LAB_LEFT: f32 = 220.0;

/// How long he has, `far` metres off: enough to drive there, and more the
/// farther he is (it was too short from far away: the owner, 2026-12-24).
fn trouble_ms(far: f32) -> i64 {
    (120_000 + (far / 10.0 * 1000.0) as i64).clamp(180_000, 1_200_000)
}

/// "2:05"; by fives until the last half minute.
fn clock_text(ms: i64) -> String {
    let s = (ms.max(0) + 999) / 1000;
    let s = if s > 30 { (s + 4) / 5 * 5 } else { s };
    format!("{}:{:02}", s / 60, s % 60)
}

fn trouble_line(e: &Empire) -> Option<String> {
    let t = e.trouble?;
    Some(if !t.thieves {
        if e.ops[ACID].stock > 0 {
            format!("Cops hit your lab in {}. Get your acid out.", clock_text(t.left))
        } else {
            format!("Get away from the lab. Cops are there in {}.", clock_text(t.left))
        }
    } else {
        let s = crate::shoprooms::raid::stand();
        if s.fights {
            format!("Take out the thieves: {} left.", s.up)
        } else {
            format!("Thieves are robbing your lab. Get there in {}.", clock_text(t.left))
        }
    })
}

/// The acid lab's trouble: when it comes, and how it ends.
///
/// # Safety
/// As `call`.
unsafe fn trouble(image: usize, me: [u64; 2], pos: [f32; 3], e: &mut Empire, now: u64) {
    use crate::shoprooms::{guards::chat, raid};
    // SAFETY: by contract, throughout.
    unsafe {
        // (By the title's clock: it stands while the game is paused.)
        let epoch = crate::shopclock::epoch(image);
        crate::shopclock::learn(epoch, now);
        let was = std::mem::replace(&mut e.trouble_epoch, epoch);
        e.lab_far = (pos[0] - OPS[ACID].spot[0]).hypot(pos[1] - OPS[ACID].spot[1]);
        let passed = if was == 0 { 0 } else { (epoch - was).max(0) * i64::from(crate::shopclock::minute_ms()) / 60 };
        if !e.ops[ACID].owned {
            return;
        }
        let spot = OPS[ACID].spot;
        let far = (pos[0] - spot[0]).hypot(pos[1] - spot[1]);
        rent(e, now);
        if !e.ops[ACID].owned {
            return;
        }
        let level = || call(image + GET_WANTED, &[me[0], me[1]])[0] as i32;
        let end = |e: &mut Empire, say: Option<usize>, text: &str| {
            tracing::info!("empire: the lab's trouble is over ({:?}, {far:.0} m off, stock {}): {text}", e.trouble, e.ops[ACID].stock);
            e.trouble = None;
            e.trouble_in = None;
            e.next_rows_ms = 0;
            TROUBLE.store(false, Ordering::Relaxed);
            raid::rob(false, 0);
            crate::shopmap::refresh();
            if let Some(kind) = say {
                chat::lab(kind);
            }
            e.tell(now, text);
        };
        let Some(mut t) = e.trouble else {
            let s = &e.ops[ACID];
            if cfg::int(K::LAB_RAIDS) == 0 || s.shut > 0 || i64::from(s.stock) < cfg::int(K::LAB_RAID_LEAST) {
                e.trouble_in = None;
                return;
            }
            let left = match e.trouble_in {
                // (Security makes it rarer, it never rules it out: the owner, 2026-12-24.)
                Some(left) => left - if s.security { passed * cfg::int(K::LAB_RAID_SECURITY) / 100 } else { passed },
                // (Half as long to half as long again.)
                None => {
                    e.sales_seed = (e.sales_seed ^ (now as u32).wrapping_mul(0x9e37_79b9)).max(1);
                    let part = i64::from(e.roll());
                    cfg::int(K::LAB_RAID_EVERY) * 600 * (50 + part)
                }
            };
            e.trouble_in = Some(left);
            if left > 0 || level() > 0 || crate::shopweather::mission() {
                return;
            }
            let thieves = e.roll() < 50;
            let left = trouble_ms(far);
            tracing::info!("empire: trouble at the lab: thieves {thieves}, {far:.0} m off, {} s, stock {}", left / 1000, e.ops[ACID].stock);
            e.trouble = Some(Trouble { thieves, left });
            TROUBLE.store(true, Ordering::Relaxed);
            crate::shopmap::refresh();
            if thieves {
                raid::rob(true, now);
            }
            let text = chat::lab(if thieves { chat::LAB_THIEVES } else { chat::LAB_COPS });
            e.tell(now, &format!("Cal: {text}"));
            return;
        };
        if crate::shopweather::mission() {
            end(e, None, "Cal: false alarm bro. youre good");
            return;
        }
        let stock = e.ops[ACID].stock;
        let lose = |e: &mut Empire| {
            let o = &mut e.ops[ACID];
            (o.stock, o.progress, o.full_since) = (0, 0, 0);
        };
        // (A day without the lab.)
        let shut = |e: &mut Empire| {
            e.ops[ACID].shut = cfg::int(K::LAB_SHUT_HOURS).max(0) as u32 * 60;
            tracing::info!("empire: the acid lab is shut for {} in-game minutes", e.ops[ACID].shut);
        };
        if !t.thieves {
            t.left -= passed;
            e.trouble = Some(t);
            if stock == 0 && far > LAB_NEAR {
                end(e, Some(chat::LAB_SAFE), "You got it all out in time. The cops found nothing.");
            } else if t.left <= 0 && far <= LAB_NEAR {
                let (before, stars) = (level(), cfg::int(K::LAB_RAID_STARS) as i32);
                if before < stars {
                    call(image + RAISE_WANTED, &[me[0], me[1], stars as u64]);
                }
                tracing::info!("empire: the police at the acid lab: wanted level {before} -> {}", level());
                shut(e);
                end(e, None, "The cops are here. Lose them.");
            } else if t.left <= 0 {
                lose(e);
                shut(e);
                end(e, Some(chat::LAB_LOST), &format!("The cops raided your lab. They took {}.", units(ACID, stock)));
            }
            return;
        }
        let s = raid::stand();
        let dead = call(image + DEAD_OR_DYING, &[me[0], me[1], 1])[0] & 0xff != 0;
        if !s.fights && far > LAB_NEAR {
            t.left -= passed;
        } else if !s.fights {
            // (He is there: they are fought, however late it is.)
            t.left = (t.left - passed).max(0);
            if t.left == 0 {
                raid::fight();
            }
        }
        e.trouble = Some(t);
        let robbed = |e: &mut Empire| {
            lose(e);
            let text = if stock > 0 { format!("The thieves got away with {}.", units(ACID, stock)) } else { "The thieves got away with nothing.".to_owned() };
            end(e, Some(chat::LAB_LOST).filter(|_| stock > 0), &text);
        };
        if s.up == 0 && s.came > 0 {
            end(e, Some(chat::LAB_SAFE), "You took them all out. Your acid is safe.");
        } else if s.up == 0 {
            end(e, Some(chat::LAB_SAFE), "The thieves ran off. Your acid is safe.");
        } else if s.fights && (dead || far > LAB_LEFT) || t.left <= 0 && !s.fights && far > LAB_NEAR {
            robbed(e);
        }
    }
}

/// The line where the player stands, and what a held Y does there.
///
/// # Safety
/// As `call`.
unsafe fn prompt(image: usize, me: [u64; 2], inventory: u32, pos: [f32; 3], e: &mut Empire, now: u64) {
    // SAFETY: by contract, throughout.
    unsafe {
        // The press first: it belongs to the line that showed.
        let mut pressed = crate::shopprompt::pressed(Source::Empire);
        let flat = |p: [f32; 3]| ((pos[0] - p[0]).powi(2) + (pos[1] - p[1]).powi(2)).sqrt();
        let near = |p: [f32; 3]| flat(p) < NEAR && (pos[2] - p[2]).abs() < NEAR_Z;
        let in_vehicle = call(image + IN_ANY_VEHICLE, &[me[0], me[1], 0, 0, 0])[0] & 0xff != 0;
        // Bought, and the gang still there: nothing else is done at it.
        if let Some(i) = (0..GANGS).find(|&i| e.ops[i].held(i) && flat([OPS[i].spot[0], OPS[i].spot[1], OPS[i].spot[2]]) < 130.0) {
            let line = match crate::shoprooms::gang_left(i) {
                1.. => format!("Teach the gang at {} a lesson: {} to go.", OPS[i].name, crate::shoprooms::gang_left(i)),
                0 => format!("The gang at {}: nobody in sight. Stay close.", OPS[i].name),
                _ => format!("Teach the gang at {} a lesson.", OPS[i].name),
            };
            crate::shopprompt::offer(Source::Empire, Some((0.0, line)));
            e.at = None;
            return;
        }
        cops(image, me, pos, e, now);
        // The acid lab's keypad: shut until he has entered the code (the
        // owner's wish, 2026-12-24), unless the game's own shows there.
        if !in_vehicle && e.ops[ACID].owned && crate::shoprooms::doors::keypad().is_some_and(|p| flat(p) < 1.6 && (pos[2] - p[2]).abs() < 2.5) && !crate::shophome::any_game_prompt_now(image) {
            crate::shopprompt::offer(Source::Empire, Some((0.0, "Hold Y   Enter the code".to_owned())));
            if pressed {
                crate::shoprooms::doors::enter_code();
            }
            e.at = None;
            return;
        }
        let spot = if in_vehicle || larp_hle::settings::shop::world_ms().is_none() {
            None
        } else {
            // (2: the lab's stove. Its owner has no other line there.)
            let outside = |i: usize| lab(i).is_none() && i != ACID || !e.ops[i].owned;
            LABS.iter().map(|l| l.op).chain([ACID]).find(|&i| { let s = OPS[i].spot; let s = [s[0], s[1], s[2]]; e.ops[i].owned && near(s) && flat(s) < STOVE_NEAR }).map(|i| (2u8, i)).or_else(|| (0..OPS.len()).filter(|&i| listed(i) && outside(i)).find(|&i| near(stand(e, i))).map(|i| (0u8, i))).or_else(|| (0..SELL_POINTS.len()).find(|&j| flat(SELL_POINTS[j].spot) < BUYER_NEAR && (pos[2] - SELL_POINTS[j].spot[2]).abs() < NEAR_Z).map(|j| (1u8, j)))
        };
        if spot != e.at {
            if let Some((kind, i)) = spot {
                tracing::info!("empire: at {} {} ({:.2} {:.2} {:.2})", ["operation", "buyer", "the stove of"][usize::from(kind)], if kind == 1 { SELL_POINTS[i].name } else { OPS[i].name }, pos[0], pos[1], pos[2]);
            }
            e.at = spot;
            e.stash = if matches!(spot, Some((1, _))) && e.drop.is_none() { crate::shopfence::worth(image, inventory) } else { None };
            // A held Y from before this spot does not count here.
            pressed = false;
        }
        *LINE_AT.lock().unwrap_or_else(|e| e.into_inner()) = spot.map(|(kind, i)| match kind { 0 => stand(e, i), 1 => SELL_POINTS[i].spot, _ => [OPS[i].spot[0], OPS[i].spot[1], OPS[i].spot[2]] });
        if e.notice.as_ref().is_some_and(|n| now >= n.1) {
            e.notice = None;
        }
        if let Some((line, _)) = e.notice.as_ref().filter(|_| !matches!(spot, Some((2, i)) if e.ops[i].cooking > 0 && LABS.iter().position(|l| l.op == i).is_some_and(|n| e.cops_at[n].is_some()))) {
            crate::shopprompt::offer(Source::Empire, Some((0.0, line.clone())));
            return;
        }
        let Some((kind, i)) = spot else {
            crate::shopprompt::offer(Source::Empire, trouble_line(e).map(|l| (30.0, l)));
            return;
        };
        // (The buyer's line before the garage door's own, for as long as he has
        // something to sell.)
        let dist = if kind == 0 { flat(stand(e, i)) } else { 0.0 };
        if let Some((line, until)) = &e.said {
            if Instant::now() < *until {
                crate::shopprompt::offer(Source::Empire, Some((dist, line.clone())));
                return;
            }
        }
        if let Some(n_lab) = LABS.iter().position(|l| kind == 2 && l.op == i) {
            let l = &LABS[n_lab];
            let coming = e.cops_at[n_lab].filter(|_| e.ops[i].cooking > 0).map(|t| t.saturating_sub(now).div_ceil(1000));
            // Done and no bag on him: he takes one here (the owner's word,
            // 2026-12-23), and the bags of it lie outside.
            let bag = coming.is_none() && e.ops[i].wants_bag(e.pile_bag);
            let line = match coming {
                _ if matches!(e.bag, Some((_, BagJob::Load { asked: 0, .. }))) => "Getting a Stash Bag.".to_owned(),
                None if bag => "Hold Y   Take a Stash Bag".to_owned(),
                Some(n) => format!("Hold Y   {}, cops in {n} seconds (you keep {})", if i == LAB { "Kill the stove" } else { "Shut it down" }, e.ops[i].cooking / 2),
                None => e.ops[i].stove_line(l),
            };
            let can = line.starts_with("Hold Y");
            // The done bags lie right here: Y is the game's, to pick them up.
            if coming.is_none() && !bag && e.ops[i].cooking == 0 && e.ops[i].stock > 0 && e.bag.is_none() {
                crate::shopprompt::offer(Source::Empire, None);
                return;
            }
            crate::shopprompt::offer(Source::Empire, Some((0.0, line)));
            if pressed && can && !(bag && (e.job.is_some() || e.bag.is_some() || e.drop.is_some())) {
                let text = if bag {
                    match crate::shopbag::load(image, inventory, crate::shopbag::PRODUCT_ITEMS[i], 0) {
                        Ok(ticket) => {
                            e.bag = Some((ticket, BagJob::Load { op: i, asked: 0 }));
                            "Getting a Stash Bag.".to_owned()
                        }
                        Err(why) => format!("No bag: {why}"),
                    }
                } else if coming.is_some() {
                    e.cops_at[n_lab] = None;
                    let n = e.ops[i].kill();
                    let text = format!("{} You saved {}.", if i == LAB { "Stove's off." } else { "Lab's shut down." }, units(i, n));
                    e.tell(now, &text);
                    text
                } else {
                    let chance = e.ops[i].smell(l);
                    let n = e.ops[i].cook(&OPS[i]);
                    e.ops[i].smoke = (e.ops[i].smoke + SMOKE_COOK).min(SMOKE_MOST);
                    // (The seed is the same at every start: the moment makes it his.)
                    e.sales_seed = (e.sales_seed ^ (now as u32).wrapping_mul(0x9e37_79b9)).max(1);
                    let (roll, part) = (e.roll(), e.roll());
                    e.call_at[n_lab] = (e.heat == 2 || (e.heat != 0 && roll < chance)).then_some(n * 1000 / 100 * (25 + part * 45 / 100));
                    tracing::info!("empire: cooking {n}: told on by {chance} in 100: {}", e.call_at[n_lab].is_some());
                    format!("{} {}. Done in {} seconds.", l.doing, units(i, n), e.ops[i].wait(&OPS[i], n))
                };
                tracing::info!("empire: {text}");
                menu::status(text);
                e.next_rows_ms = 0;
                frame(e, now + 500);
            }
            return;
        }
        if kind == 2 && i == ACID {
            let line = if matches!(e.bag, Some((_, BagJob::Load { asked: 0, .. }))) { "Getting a Stash Bag.".to_owned() } else { e.ops[i].bench_line(&OPS[i], e.pile_bag) };
            let can = line.starts_with("Hold Y");
            let line = if can { line } else { trouble_line(e).unwrap_or(line) };
            crate::shopprompt::offer(Source::Empire, (!line.is_empty()).then_some((0.0, line)));
            if pressed && can {
                let text = if e.job.is_some() || e.bag.is_some() || e.drop.is_some() {
                    return;
                } else {
                    match crate::shopbag::load(image, inventory, crate::shopbag::PRODUCT_ITEMS[i], 0) {
                        Ok(ticket) => {
                            e.bag = Some((ticket, BagJob::Load { op: i, asked: 0 }));
                            "Getting a Stash Bag.".to_owned()
                        }
                        Err(why) => format!("No bag: {why}"),
                    }
                };
                tracing::info!("empire: {text}");
                menu::status(text);
                e.next_rows_ms = 0;
                frame(e, now + 500);
            }
            return;
        }
        let selling = |g: &Goods, value: i64| {
            if kinds(g) > 1 { format!("Selling your load for {}.", money(value)) } else { format!("Selling {} for {}.", goods_text(g), money(value)) }
        };
        let line = if e.drop.is_some() || matches!(&e.job, Some(Job { what: Pending::Stash { .. }, .. })) {
            Some("Dropping off the stash.".to_owned())
        } else if let Some((_, BagJob::Load { asked: 0, .. })) = &e.bag {
            Some("Getting a Stash Bag.".to_owned())
        } else if let Some((_, BagJob::Load { op, asked })) = &e.bag {
            Some(format!("Loading {} at {}.", units(*op, *asked), OPS[*op].name))
        } else if let Some((_, BagJob::Sell { asked, values, .. })) = &e.bag {
            Some(selling(asked, values.iter().sum()))
        } else if let Some(Job { what: Pending::Sell { sold, value, .. }, .. }) = &e.job {
            Some(selling(sold, *value))
        } else if kind == 0 {
            let s = e.ops[i];
            let op = &OPS[i];
            let g = e.goods;
            Some(match (s.owned, e.load) {
                (false, _) if e.gate_open() => format!("{} is for sale for {}. Buy it in VC Network on your phone.", op.name, money(op.price())),
                (false, _) => format!("{} is for sale once you own a business.", op.name),
                // (What he carries leaves room: more of it, as a pile allows.)
                (true, Some(_)) if more(e, i) > 0 => format!("Hold Y   Load {} (you carry {})", units(i, more(e, i)), goods_text(&g)),
                // (No sale at the operation itself: taken out at the owner's
                // word, 2026-12-23. Y there sold his load for little while he
                // meant to get in his car.)
                (true, Some(_)) if kinds(&g) > 1 => format!("Take your load to a buyer on the map (up to {}).", money(goods_best(&g))),
                (true, Some(l)) => format!("Take the {} to a buyer on the map (up to {}).", units(l.op, l.units), money(best_sale(l))),
                (true, None) if s.stock > 0 => format!("Hold Y   Load {} {} (up to {} at a buyer)", s.stock, op.product, money(best_sale(Load { op: i, units: s.stock }))),
                (true, None) if s.supplies == 0 => format!("{} has no supplies. Buy supplies on your phone.", op.name),
                (true, None) => format!("{} is making {}. Supplies {}/{}, stock 0/{}.", op.name, op.product, s.supplies, s.supply_cap(op), s.cap(op)),
            })
        } else if let Some(v) = e.stash {
            Some(format!("Hold Y   Drop off the stash for {}", money(v)))
        } else {
            let g = e.goods;
            if let (None, Some((away, ..))) = (e.load, e.stowed) {
                Some(format!("Carry your Stash Bag here to sell the {}.", goods_text(&away)))
            } else { e.load.map(|l| {
                if kinds(&g) > 1 {
                    format!("Hold Y   Sell your load for {} ({})", money(goods_value(&g, Some(i))), goods_text(&g))
                } else {
                    let (v, d) = sale_value(l, i);
                    format!("Hold Y   Sell {} for {} ({:.1} km from {})", units(l.op, l.units), money(v), d, OPS[l.op].name)
                }
            }) }
        };
        // At an operation with a pickup pile its stock is loaded by picking the
        // objects up: no Load line (a Sell line stays); and none at all near
        // the pile, where the game's pickups take the presses.
        // Without a Stash Bag the line gives the bag alone first (the pile is
        // one for show until he has it).
        let pickup_op = kind == 0 && PILES[i].pickup.is_some() && e.ops[i].owned && e.ops[i].stock > 0;
        let near_pile = pickup_op && e.pile_bag && crate::shoprooms::site_made(PILE_KEY | i as u32) > 0 && {
            let c = pile_at(i);
            ((pos[0] - c[0]).powi(2) + (pos[1] - c[1]).powi(2)).sqrt() < 2.2
        };
        let line = match line {
            _ if near_pile => None,
            Some(l) if pickup_op && l.starts_with("Hold Y   Load") => Some(if e.pile_bag {
                format!("Pick up the {} from the pile.", OPS[i].product)
            } else {
                format!("Hold Y   Take a Stash Bag for the {}", OPS[i].product)
            }),
            l => l,
        };
        let actionable = line.as_deref().is_some_and(|l| l.starts_with("Hold Y"));
        crate::shopprompt::offer(Source::Empire, line.map(|l| (dist, l)));
        if !pressed || !actionable || e.job.is_some() || e.bag.is_some() || e.drop.is_some() {
            return;
        }
        let text = match (kind, e.load) {
            (0, load) if e.ops[i].owned && e.ops[i].stock > 0 && (load.is_none() || more(e, i) > 0) => {
                // (At a pickup pile: the Stash Bag alone, 0 units.)
                let asked = if PILES[i].pickup.is_some() { 0 } else { e.ops[i].stock.min(crate::shopbag::CARRY_MOST.saturating_sub(e.goods[i])) };
                match crate::shopbag::load(image, inventory, crate::shopbag::PRODUCT_ITEMS[i], asked) {
                    Ok(ticket) => {
                        e.bag = Some((ticket, BagJob::Load { op: i, asked }));
                        if asked == 0 { "Getting a Stash Bag.".to_owned() } else { format!("Loading {} at {}.", units(i, asked), OPS[i].name) }
                    }
                    Err(why) => format!("Not loaded: {why}"),
                }
            }
            (1, _) if e.stash.is_some() => match crate::shopfence::start(image, me, inventory) {
                Ok((ticket, worth)) => {
                    e.drop = Some((ticket, worth, e.goods));
                    e.stash = None;
                    "Dropping off the stash.".to_owned()
                }
                Err(why) => format!("Not sold: {why}"),
            },
            (1, Some(l)) => start_sale(image, inventory, e, Some(i), l.op),
            _ => return,
        };
        tracing::info!("empire: {text}");
        menu::status(text);
        e.next_rows_ms = 0;
        frame(e, now + 500);
    }
}

/// A sale of everything carried: at buyer `buyer`, or back at operation
/// `site` (`buyer` None). The first product's remove request goes out; the
/// rest follow in `bag_done`. The text for the player.
///
/// # Safety
/// As `call`.
unsafe fn start_sale(image: usize, inventory: u32, e: &mut Empire, buyer: Option<usize>, site: usize) -> String {
    // The goods as last read; the first load alone if they were not read yet.
    let mut g = e.goods;
    if kinds(&g) == 0 {
        if let Some(l) = e.load {
            g[l.op] = l.units;
        }
    }
    let Some(first) = (0..OPS.len()).find(|&k| g[k] > 0) else { return "Not sold: you carry nothing.".to_owned() };
    let mut values = [0i64; OPS.len()];
    let mut km = [0f64; OPS.len()];
    for k in (0..OPS.len()).filter(|&k| g[k] > 0) {
        let l = Load { op: k, units: g[k] };
        (values[k], km[k]) = buyer.map_or_else(|| (site_value(l), 0.0), |j| sale_value(l, j));
    }
    let value: i64 = values.iter().sum();
    // SAFETY: by contract.
    match unsafe { crate::shopbag::sell(image, inventory, crate::shopbag::PRODUCT_ITEMS[first], g[first]) } {
        Ok(ticket) => {
            e.bag = Some((ticket, BagJob::Sell { asked: g, sold: [0; OPS.len()], values, km, buyer, site, now: first }));
            let place = buyer.map_or_else(|| format!("at {}", OPS[site].name), |j| format!("to the {}", SELL_POINTS[j].name));
            format!("Selling {} {place} for {}.", goods_text(&g), money(value))
        }
        Err(why) => format!("Not sold: {why}"),
    }
}

/// A wanted level after a sale at a buyer, now and then.
///
/// # Safety
/// As `call`.
unsafe fn heat(image: usize, me: [u64; 2], e: &mut Empire, l: Load) -> String {
    if e.heat == 0 {
        return String::new();
    }
    let roll = e.roll();
    let chance = if e.ops[l.op].security { heat_percent() / 2 } else { heat_percent() };
    if e.heat != 2 && roll >= chance {
        return String::new();
    }
    // SAFETY: by contract; the ped's two cells and the level.
    unsafe {
        let before = call(image + GET_WANTED, &[me[0], me[1]])[0] as i32;
        call(image + RAISE_WANTED, &[me[0], me[1], heat_level()]);
        let after = call(image + GET_WANTED, &[me[0], me[1]])[0] as i32;
        tracing::info!("empire heat: wanted level {before} -> {after}");
    }
    " Someone talked: the police are looking.".to_owned()
}

/// The empire's rows named as they stand, and listed only while the gate
/// is open (or an operation is owned).
fn rename_rows(e: &mut Empire) {
    let open = e.gate_open();
    let hide = !open && !e.ops.iter().any(|o| o.owned);
    if e.hidden != Some(hide) {
        e.hidden = Some(hide);
        tracing::info!("empire: rows {} (owns a business of the mod's: {})", if hide { "hidden" } else { "listed" }, crate::business::owns_any());
        menu::set_hidden(if hide { all_keys() } else { Vec::new() });
    }
    let mut names = vec![(SUMMARY, format!("Empire: {}", summary_short(e)))];
    for (i, op) in OPS.iter().enumerate().filter(|(i, _)| listed(*i)) {
        let s = e.ops[i];
        let row = if s.owned {
            format!("Empire: {}  supplies {}/{}  stock {}/{} ({})", op.name, s.supplies, s.supply_cap(op), s.stock, s.cap(op), money(e.stock_value(i)))
        } else {
            format!("Empire: {} ({}) {}", op.name, op.product, money(op.price()))
        };
        names.push((key(i, 0), row));
        let need = s.supply_cap(op).saturating_sub(s.supplies);
        names.push((
            key(i, 1),
            if !s.owned {
                format!("  {} supplies: buy {} first", op.name, op.name)
            } else if need == 0 {
                format!("  {} supplies: full", op.name)
            } else {
                format!("  {} supplies: fill {need} for {}", op.name, money(i64::from(need) * crate::business::upgrades::supply_cost(op)))
            },
        ));
        for (a, (have, effect)) in [(s.equipment, "faster"), (s.staff, "holds more"), (s.security, if i == ACID { "less trouble" } else { "no raids" })].into_iter().enumerate() {
            let a = a + 2;
            names.push((key(i, a), if have { format!("  {} {}: owned", op.name, ACTIONS[a]) } else { format!("  {} {} ({effect}): {}", op.name, ACTIONS[a], money(upgrade_price(i, a))) }));
        }
    }
    if names != e.shown {
        e.shown = names.clone();
        menu::rename(names);
    }
}

fn summary_short(e: &Empire) -> String {
    let owned = e.ops.iter().filter(|s| s.owned).count();
    let value: i64 = (0..OPS.len()).filter(|i| e.ops[*i].owned).map(|i| e.stock_value(i)).sum();
    let owed = if e.owed > 0 { format!(", {} owed", money(e.owed)) } else { String::new() };
    match e.load {
        Some(_) if kinds(&e.goods) > 1 => format!("{owned} operations, stock {}, carrying {}{owed}", money(value), goods_text(&e.goods)),
        Some(l) => format!("{owned} operations, stock {}, carrying {}{owed}", money(value), units(l.op, l.units)),
        None => format!("{owned} operations, stock {}, earned {}{owed}", money(value), money(e.earned)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_failed_startup_replaces_the_operations_retry_message() {
        assert_eq!(operations_unavailable(false), "Your operations are not ready. Try again in a moment.");
        assert_eq!(operations_unavailable(true), crate::business::STARTUP_FAILURE);
    }

    #[test]
    fn state_lines_round_trip() {
        let mut e = Empire::new();
        e.ops[0] = OpState { owned: true, supplies: 12, stock: 28, progress: 345, equipment: true, staff: false, security: true, full_since: 26_118_000, cleared: true, cooking: 0, smoke: 0, shut: 1_440, rent_day: 18_100, rent_owed: 5_000, paid: 0 };
        e.ops[3] = OpState { owned: true, ..OpState::default() };
        e.ops[5] = OpState { owned: true, stock: 27, progress: 425, equipment: true, ..OpState::default() };
        e.ops[6] = OpState { owned: true, supplies: 41, staff: true, security: true, ..OpState::default() };
        e.ops[LAB] = OpState { owned: true, cooking: 20, progress: 15_000, smoke: 130, ..OpState::default() };
        e.load = Some(Load { op: 6, units: 18 });
        e.last_minute = 26_118_123;
        e.earned = 13_393;
        e.spent = 152_400;
        e.sales = 1;
        e.owed = 777;
        e.island_safe = 960;
        e.island_pending[5] = 1_600;
        e.island_pending[6] = 2_000;
        let before = (e.ops, e.load);
        *STATE.lock().unwrap() = Some(e);
        let lines = save_lines();
        assert!(lines.iter().any(|s| s.starts_with("e op 6 owned 1 supplies 0 stock 27 ")));
        assert!(lines.iter().any(|s| s.starts_with("e op 7 owned 1 supplies 41 stock 0 ")));
        assert!(lines.iter().any(|s| s.starts_with("e load op 7 units 18 ")));
        assert!(lines.iter().any(|s| s == "e island safe 960"));
        assert!(lines.iter().any(|s| s.starts_with("e courier op 7 amount 2000 ")));
        // Unknown lines and names are ignored.
        let mut more = lines.clone();
        more.push("e future thing 1".to_owned());
        more.push("b 4d4a6161 1 15".to_owned());
        more.push("e courier op 0 amount 900".into());
        more.push("e courier op 10 amount 900".into());
        more.push("e courier op 2 amount -50".into());
        more.push("e courier op 7 amount 2000".into());
        more.push("e island safe -1".into());
        restore(&more);
        assert_eq!(save_lines(), lines);
        let mut g = STATE.lock().unwrap();
        let r = g.as_mut().unwrap();
        assert_eq!((r.ops, r.load), before);
        assert_eq!((r.last_minute, r.earned, r.spent, r.sales, r.owed), (26_118_123, 13_393, 152_400, 1, 777));
        assert_eq!(r.island_pending, [0, 0, 0, 0, 0, 1_600, 2_000, 0, 0]);
        assert!(r.deliver_to_island(5, 1_600));
        drop(g);
        let after = save_lines();
        restore(&after);
        let mut g = STATE.lock().unwrap();
        let r = g.as_mut().unwrap();
        assert!(!r.deliver_to_island(5, 1_600));
        assert_eq!(r.island_safe, 2_560);
        assert_eq!(r.island_pending, [0, 0, 0, 0, 0, 0, 2_000, 0, 0]);
        drop(g);

        // A save from the original five operations still addresses the dock
        // as op 5. Neither new property nor the previous load carries over.
        restore(&["e op 5 owned 1 stock 17 # Palmer Fishing Dock".into()]);
        let g = STATE.lock().unwrap();
        let r = g.as_ref().unwrap();
        // One bought before there was a gang to clear out: that comes first.
        // His once bought, a gang about it or not; and a save from when it had
        // to be taught first (no "cleared 1") is let in as well.
        assert_eq!((r.ops[4].cleared, r.ops[4].held(4)), (false, LESSONS));
        assert!(!OpState { cleared: true, ..r.ops[4] }.held(4) && !r.ops[4].held(GANGS));
        assert_eq!(r.ops[4].stock, 17);
        assert!(r.ops[4].owned);
        assert!(r.ops[5..].iter().all(|s| *s == OpState::default()));
        assert!(r.load.is_none());
        assert!(r.restored.is_none());
        assert_eq!(r.island_safe, 0);
        assert_eq!(r.island_pending, [0; OPS.len()]);
    }

    #[test]
    fn island_sale_prices_all_sites_once_and_leaves_the_bag_alone() {
        let mut e = Empire::new();
        let site = OpState { owned: true, supplies: 7, progress: 350, equipment: true, staff: true, security: true, ..OpState::default() };
        for (i, s) in e.ops.iter_mut().enumerate() {
            *s = OpState { stock: i as u32 + 2, full_since: 100, ..site };
        }
        e.owed = 75;
        e.island_safe = 200;
        e.load = Some(Load { op: 0, units: 17 });
        e.goods = [17, 0, 0, 0, 0, 6, 0, 0, 0];
        let held = (e.load, e.goods);
        let prices = [1_440, 960, 2_720, 4_000, 6_384, 11_200, 16_000, 10_800, 8_000];
        assert_eq!(e.island_prices(), prices);
        assert_eq!(e.sell_for_island(), Ok(61_504));
        assert_eq!(e.ops, [site; OPS.len()]);
        assert_eq!((e.load, e.goods), held);
        assert_eq!((e.earned, e.sales, e.owed, e.island_safe), (61_504, 1, 75, 200));
        assert_eq!(e.island_pending, prices);

        // New production cannot replace or enlarge an order in flight.
        e.ops[0].stock = 1;
        assert!(!e.deliver_to_island(0, 0));
        assert!(!e.deliver_to_island(0, 1_439));
        assert!(!e.deliver_to_island(OPS.len(), 1_440));
        assert!(e.deliver_to_island(0, 1_440));
        assert!(!e.deliver_to_island(0, 1_440));
        assert!(e.sell_for_island().is_err());
        assert_eq!(e.ops[0].stock, 1);
        for (i, amount) in prices.into_iter().enumerate().skip(1) {
            assert!(e.deliver_to_island(i, amount));
        }
        assert_eq!((e.island_safe, e.earned, e.sales), (61_704, 61_504, 1));
        assert_eq!(e.sell_for_island(), Ok(720));
        assert_eq!(e.island_safe, 61_704);
    }

    #[test]
    fn island_order_never_consumes_unowned_stock_or_a_load_in_progress() {
        let mut e = Empire::new();
        e.ops[1].stock = 2;
        assert!(e.sell_for_island().is_err());
        e.ops[0] = OpState { owned: true, stock: 3, ..OpState::default() };
        e.bag = Some((7, BagJob::Load { op: 0, asked: 3 }));
        assert!(e.sell_for_island().is_err());
        e.bag = None;
        e.job = Some(Job { ticket: 8, what: Pending::Owed { amount: 10 } });
        assert!(e.sell_for_island().is_err());
        e.job = None;
        e.pile_seen[0] = Some(0);
        assert!(e.sell_for_island().is_err());
        e.pile_seen[0] = None;
        assert_eq!(e.sell_for_island(), Ok(2_160));
        assert_eq!(e.ops[1].stock, 2);
        assert_eq!(e.island_pending, [2_160, 0, 0, 0, 0, 0, 0, 0, 0]);
    }

    #[test]
    fn vault_receipt_deducts_only_once_even_if_another_courier_arrives() {
        let mut e = Empire::new();
        let receipt = vault::Receipt::parse(&["864635288", "80000000000000000000000000000001",
            "80000000000000000000000000000002", "9", "100", "500"]).unwrap();
        e.island_safe = 500;
        e.transfer = Transfer::Pending(receipt.clone());
        e.island_pending[0] = 900;
        assert!(e.settle(daily::Result::Waiting).is_none());
        assert!(e.deliver_to_island(0, 900));
        assert!(e.settle(daily::Result::Credited(300)).is_some());
        assert!(e.settle(daily::Result::Credited(300)).is_none());
        assert_eq!(e.island_safe, 1100);
        e.transfer = Transfer::Pending(receipt.clone());
        assert!(e.settle(daily::Result::Refused).is_some());
        assert!(matches!(e.transfer, Transfer::Idle));
        assert_eq!(e.island_safe, 1100);
        for result in [daily::Result::Uncertain, daily::Result::Credited(501), daily::Result::Credited(0)] {
            e.transfer = Transfer::Pending(receipt.clone());
            assert!(e.settle(result).is_some());
            assert!(matches!(&e.transfer, Transfer::Pending(r) if r.held));
            assert_eq!(e.island_safe, 1100);
        }
        assert!(e.settle(daily::Result::Credited(500)).is_some());
        assert!(e.settle(daily::Result::Credited(500)).is_none());
        assert_eq!(e.island_safe, 600);
    }

    #[test]
    fn island_safe_only_releases_confirmed_credit() {
        let mut e = Empire::new();
        e.island_safe = 800;
        e.island_pending[2] = 680;
        for due in [-1, 0, 801] {
            assert!(e.withdraw_from_island::<()>(due, || panic!("invalid amount reached the bank")).is_none());
        }
        assert_eq!(e.withdraw_from_island::<()>(800, || None), None);
        assert_eq!(e.island_safe, 800);
        assert_eq!(e.withdraw_from_island(800, || Some((300, 900))), Some((300, 900)));
        assert_eq!(e.island_safe, 500);
        assert_eq!(e.island_pending[2], 680);
        assert_eq!(e.withdraw_from_island(500, || Some((500, ()))), Some((500, ())));
        assert_eq!(e.island_safe, 0);
        assert!(e.withdraw_from_island::<()>(500, || panic!("duplicate payment")).is_none());
    }

    #[test]
    fn bag_recovery_stops_after_a_sale_loss_or_timeout() {
        let mut e = Empire::new();
        let load = Load { op: 6, units: 18 };
        e.restored = Some((load, 0));
        assert_eq!(e.restore_candidate(50_000, false), Some(load));
        e.sold_from_bag(5, 9);
        e.sold_from_bag(6, 0);
        assert_eq!(e.restore_candidate(51_000, false), Some(load));
        e.sold_from_bag(6, 18);
        assert_eq!(e.restore_candidate(52_000, false), None);

        e.restored = Some((load, 0));
        assert_eq!(e.restore_candidate(53_000, true), None);
        assert_eq!(e.restore_candidate(54_000, false), None);

        e.restored = Some((load, 0));
        e.bag = Some((1, BagJob::Fetch { load }));
        assert_eq!(e.restore_candidate(60_000, false), None);
        e.bag = None;
        assert_eq!(e.restore_candidate(79_999, false), Some(load));
        assert_eq!(e.restore_candidate(80_000, false), None);
        assert!(e.restored.is_none());
    }

    #[test]
    fn new_operations_keep_distinct_goods_and_catalogue_keys() {
        let items = crate::shopbag::PRODUCT_ITEMS;
        for (i, item) in items.iter().enumerate() {
            assert!(!items[..i].contains(item));
            assert!(crate::shopmoney::BAG_ITEMS.contains(item));
        }
        let mut e = Empire::new();
        for (i, base, item, fill) in [(5, 0xe3e0_0050, 0xb090_43fb, 40_000), (6, 0xe3e0_0060, 0xd298_fd10, 50_000)] {
            let op = &OPS[i];
            assert_eq!(items[i], item);
            assert_eq!(goto_place(&format!("op:{}", i + 1)), Some(op.spot));
            for (a, name) in ACTIONS.iter().enumerate() {
                assert_eq!(ask_key(&format!("{name}:{}", i + 1)), Some(base | a as u32));
                apply(&mut e, i, a, op.supply_cap(), "paid");
            }
            let state = &e.ops[i];
            assert!(state.owned && state.equipment && state.staff && state.security);
            assert_eq!(state.rate(op), op.rate() * 1.5);
            assert_eq!(state.cap(op), 120);
            assert_eq!(i64::from(state.supplies) * op.supply_cost(), fill);
            assert_eq!(op.price(), 20 * i64::from(op.cap()) * (op.unit() - op.supply_cost()));
        }
        assert!(e.ops[..5].iter().all(|s| *s == OpState::default()));
        let mixed: Goods = [0, 0, 0, 0, 0, 2, 1, 0, 0];
        assert_eq!(goods_value(&mixed, None), 3_900);
        for buyer in 0..SELL_POINTS.len() {
            let west = sale_value(Load { op: 5, units: 2 }, buyer).0;
            let east = sale_value(Load { op: 6, units: 1 }, buyer).0;
            assert_eq!(goods_value(&mixed, Some(buyer)), west + east);
        }
    }

    #[test]
    fn brian_is_paid_once_a_day_and_the_lab_keeps_what_is_in_it_when_bought() {
        let mut e = Empire::new();
        e.ops[ACID] = OpState { owned: true, supplies: 7, stock: 3, rent_day: 100, ..OpState::default() };
        let s = &mut e.ops[ACID];
        assert_eq!([rent_due(s, 100, 5_000), rent_due(s, 101, 5_000), rent_due(s, 101, 5_000), rent_due(s, 103, 5_000)], [0, 5_000, 0, 15_000]);
        apply(&mut e, ACID, 0, 0, "$100,000");
        let s = e.ops[ACID];
        assert_eq!((s.rented(), s.supplies, s.stock, s.rent_owed, s.paid), (false, 7, 3, 0, 100_000));
        assert_eq!((lab_sale(s.paid), lab_sale(0)), (95_000, 0));
        // The one from the tests is given up; a bought and a rented one stay.
        assert!(tried_out(&OpState { owned: true, stock: 17, ..OpState::default() }) && !tried_out(&s));
        assert!(!tried_out(&OpState { owned: true, rent_day: 9, ..OpState::default() }) && !tried_out(&OpState::default()));
        // Only the acid lab is let.
        assert_eq!(rows().iter().filter(|r| is_ours(r.key) && r.key & 0xfff0 < 0xf000 && r.key & 0xf > 4).count(), 3);
    }

    #[test]
    fn trouble_at_the_lab_leaves_time_to_drive_there() {
        assert_eq!([trouble_ms(0.0), trouble_ms(3_000.0), trouble_ms(20_000.0)], [180_000, 420_000, 1_200_000]);
        assert_eq!([clock_text(120_000), clock_text(121_000), clock_text(9_001), clock_text(-5)], ["2:00", "2:05", "0:10", "0:00"]);
        assert!(is_acid_lab(key(ACID, 0)) && !is_buyer(key(ACID, 0)) && !is_acid_lab(key(LAB, 0)));
    }

    #[test]
    fn acid_is_made_by_itself_and_lies_on_the_floor() {
        let op = &OPS[ACID];
        assert_eq!(crate::shopbag::PRODUCT_ITEMS[ACID], 0x1447_376b);
        assert!(listed(ACID) && lab(ACID).is_none() && lab(LAB).is_some());
        let mut s = OpState { owned: true, ..OpState::default() };
        assert_eq!(s.bench_line(op, false), "You're out of supplies. Order more on your phone.");
        s.supplies = 20;
        assert_eq!(s.bench_line(op, false), "Making acid. The next sheet takes 45 seconds.");
        s.stock = 8;
        let closed = OpState { shut: 1_380, supplies: 5, ..s };
        assert_eq!(OpState { stock: 0, ..closed }.bench_line(op, true), "The cops shut your lab down. It opens again in 23 hours.");
        // On the floor: a bag first, then the game's own pickups.
        assert_eq!(s.bench_line(op, false), "Hold Y   Take a Stash Bag");
        assert_eq!(s.bench_line(op, true), "");
        assert!(!pile_layout(ACID, &[(0, true)])[0].nosnap && slot_at(ACID, 0)[2] == ACID_FLOOR);
        // All 20 on the open floor between the counter's edge and the far wall (off the title's own map,
        // 28.8 pixels a metre), out of the flask's way.
        for k in 0..20 {
            let [x, y, _] = slot_at(ACID, k);
            let from_counter = (x + 2950.66) * 0.766 + (y + 6367.04) * 0.643;
            assert!((0.25..1.75).contains(&from_counter), "{k}: {from_counter}");
        }
    }

    #[test]
    fn crystal_is_cooked_a_batch_at_a_time() {
        let op = &OPS[LAB];
        assert_eq!((op.price(), op.cap(), op.supply_cap()), (80_000, 20, 20));
        assert_eq!(crate::shopbag::PRODUCT_ITEMS[LAB], 0x446b_2ffd);
        let mut s = OpState { owned: true, ..OpState::default() };
        assert_eq!(s.stove_line(&LABS[0]), "You're out of supplies. Order more on your phone.");
        assert_eq!(s.cook(op), 0);
        s.supplies = 20;
        assert_eq!(s.stove_line(&LABS[0]), "Hold Y   Cook crystal (20 bags of crystal, 85 seconds)");
        // All of it goes on the stove, once.
        assert_eq!((s.cook(op), s.cook(op), s.supplies, s.cooking), (20, 0, 0, 20));
        s.progress = 15_000;
        assert_eq!(s.stove_line(&LABS[0]), "Cooking 20 bags of crystal. 20 seconds left.");
        // What still lies outside leaves less room for the next one.
        let mut s = OpState { owned: true, supplies: 20, stock: 5, ..OpState::default() };
        assert_eq!((s.cook(op), s.supplies), (15, 5));
        let s = OpState { owned: true, supplies: 5, stock: 20, ..OpState::default() };
        assert_eq!(s.stove_line(&LABS[0]), "Pick up the bags of crystal first.");
        // The stash bag is offered at the stove once it is done.
        assert!(s.wants_bag(false) && !s.wants_bag(true));
        assert!(!OpState { cooking: 5, ..s }.wants_bag(false) && !OpState { stock: 0, ..s }.wants_bag(false));
        // Smoke on smoke; half is saved when the stove is killed.
        let at = |smoke, security| OpState { smoke, security, ..OpState::default() }.smell(&LABS[0]);
        assert_eq!((at(0, false), at(120, false), at(480, false), at(0, true)), (15, 30, 75, 7));
        let mut s = OpState { owned: true, cooking: 20, progress: 9_000, stock: 3, ..OpState::default() };
        assert_eq!((s.kill(), s.stock, s.cooking, s.progress), (10, 13, 0, 0));
        // By the owner's log: his line at the stove, none in the toilet, and
        // the bags on the floor before it, on this side of the counter.
        let (o, p) = (op.spot, pile_at(LAB));
        for toilet in [[-3839.98f32, -4957.87f32], [-3840.72, -4958.07], [-3840.71, -4957.95]] {
            assert!((o[0] - toilet[0]).hypot(o[1] - toilet[1]) > STOVE_NEAR + 0.8);
        }
        assert!((p[0] - o[0]).hypot(p[1] - o[1]) < 0.5);
        for k in 0..37 {
            let s = slot_at(LAB, k);
            assert!((-3840.8..-3839.2).contains(&s[0]) && (-4955.5..-4954.4).contains(&s[1]) && s[2] == LAB_FLOOR, "{k}: {s:?}");
        }
        assert!(pile_layout(LAB, &[(0, true)])[0].nosnap && !pile_layout(0, &[(0, true)])[0].nosnap);
    }

    #[test]
    fn a_short_sale_keeps_the_rest_owed_and_nothing_is_lost() {
        let mut e = Empire::new();
        let load = Load { op: 0, units: 24 };
        e.load = Some(load);
        let value = site_value(load);
        // Half came in (an account at its limit): sold, the rest owed.
        let half = crate::shopmoney::Outcome { ask: Ask::Income(value as u32), state: Some(5), code: 0, before: 1_000, after: 1_000 + value / 2 };
        // SAFETY: a sale back at an operation calls no native (no heat).
        unsafe { finish(0, [0, 0], &mut e, Pending::Sell { sold: [24, 0, 0, 0, 0, 0, 0, 0, 0], paid: [value, 0, 0, 0, 0, 0, 0, 0, 0], value, buyer: None, site: 0, km: [0.0; OPS.len()] }, &half, 0) };
        assert_eq!((e.owed, e.earned, e.sales), (value - value / 2, value, 1));
        // Nothing came in: the items already left the bag (shopbag), so the
        // sale stands and the whole value is owed; nothing is lost.
        let none = crate::shopmoney::Outcome { ask: Ask::Income(value as u32), state: Some(5), code: 0, before: 1_000, after: 1_000 };
        let before = e.owed;
        // SAFETY: as above.
        unsafe { finish(0, [0, 0], &mut e, Pending::Sell { sold: [24, 0, 0, 0, 0, 0, 0, 0, 0], paid: [value, 0, 0, 0, 0, 0, 0, 0, 0], value, buyer: None, site: 0, km: [0.0; OPS.len()] }, &none, 0) };
        assert_eq!((e.owed - before, e.sales), (value, 2));
        // The owed money paid in later, in part.
        let owed = e.owed;
        let part = crate::shopmoney::Outcome { ask: Ask::Income(owed as u32), state: Some(5), code: 0, before: 0, after: owed - 100 };
        // SAFETY: as above.
        unsafe { finish(0, [0, 0], &mut e, Pending::Owed { amount: owed }, &part, 0) };
        assert_eq!(e.owed, 100);
    }

    #[test]
    fn two_products_are_named_and_valued_together() {
        let g: Goods = [3, 0, 0, 0, 1, 0, 0, 0, 0];
        assert_eq!(kinds(&g), 2);
        assert_eq!(goods_text(&g), "3 pills and 1 kilo of cocaine");
        assert_eq!(goods_text(&[1, 2, 0, 3, 0, 0, 0, 0, 0]), "1 pill, 2 bags of weed and 3 bags of ecstasy");
        // Each product keeps its own operation's distance bonus.
        assert_eq!(goods_value(&g, Some(0)), sale_value(Load { op: 0, units: 3 }, 0).0 + sale_value(Load { op: 4, units: 1 }, 0).0);
        // Back at an operation: 60 % each (1 kilo alone was $798, run 526).
        assert_eq!(goods_value(&g, None), 1_620 + 798);
    }

    #[test]
    fn a_unit_picked_up_stays_gone_and_the_rest_stay_put() {
        let places = |h: &Heap| h.slots.iter().map(|s| s.0).collect::<Vec<_>>();
        let mut h = Heap::default();
        h.settle(5, true, &[], true, 0);
        assert_eq!(places(&h), [0, 1, 2, 3, 4]);
        // The object first, the item 2 s later: nothing comes back.
        h.settle(5, true, &[1], true, 100);
        h.settle(5, true, &[], true, 2_000);
        assert_eq!(places(&h), [0, 2, 3, 4]);
        h.settle(4, true, &[], true, 2_100);
        assert_eq!(places(&h), [0, 2, 3, 4]);
        // The item first.
        h.settle(3, true, &[], true, 2_200);
        assert_eq!(places(&h), [0, 2, 3, 4]);
        h.settle(3, true, &[3], true, 2_600);
        assert_eq!(places(&h), [0, 2, 4]);
        // Taken, but never his: it is there again after a while.
        h.settle(3, true, &[0], true, 3_000);
        h.settle(3, true, &[], true, 3_000 + PILE_WAIT_MS);
        assert_eq!(places(&h), [0, 2, 4]);
        // The last ones, and a new one made.
        h.settle(3, true, &[0, 2, 4], true, 9_000);
        h.settle(0, true, &[], true, 9_100);
        assert!(h.slots.is_empty());
        h.settle(1, true, &[], true, 9_200);
        assert_eq!(places(&h), [0]);
    }

    #[test]
    fn a_pile_changes_a_few_at_a_time_when_the_bag_goes() {
        let mut h = Heap::default();
        h.settle(8, true, &[], true, 0);
        let show = |h: &Heap| h.slots.iter().filter(|s| !s.1).count();
        for (t, n) in [(10, 3), (50, 3), (130, 6), (250, 8)] {
            h.settle(8, false, &[], true, t);
            assert_eq!((show(&h), h.slots.len()), (n, 8), "{t}");
        }
        // Out of sight: all at once.
        h.settle(4, true, &[], false, 400);
        assert_eq!((show(&h), h.slots.len()), (0, 4));
        // No more than fit.
        h.settle(PILE_MOST as usize + 9, true, &[], false, 500);
        assert_eq!(h.slots.len(), PILE_MOST as usize);
        assert!(is_pile(PILE_KEY | 6) && !is_pile(0xe3e0_0000));
    }

    #[test]
    fn sale_values_match_the_measured_runs() {
        // $900 a pill and 5 % more for each km: 1.7 km from the trailer, 5.8
        // from Westline, 12.7 from the sawmill (the most is 50 %).
        let more = |op| { let (v, km) = sale_value(Load { op, units: 100 }, 0); (v as f64 / (site_value(Load { op, units: 100 }) as f64 / 0.6), km) };
        for (op, km) in [(0, 1.68), (5, 5.83), (6, 12.69)] {
            let (m, d) = more(op);
            assert!((d - km).abs() < 0.03 && (m - (1.0 + (0.05 * km).min(0.5))).abs() < 0.01, "{op}: {m} at {d}");
        }
        // Run 184: 24 pills at the trailer, 60 %.
        assert_eq!(site_value(Load { op: 0, units: 24 }), 12_960);
    }
}

/// One operation as the phone app shows it (shopphone.rs).
pub(crate) struct OpView {
    pub(crate) key: u32,
    pub(crate) owned: bool,
    pub(crate) supplies: u32,
    pub(crate) supply_cap: u32,
    pub(crate) stock: u32,
    pub(crate) cap: u32,
    pub(crate) value: i64,
    pub(crate) rate: f32,
    /// What goes on there, where it does not run by itself.
    pub(crate) now: Option<String>,
    /// Rented, and what there is to say of that.
    pub(crate) rented: bool,
    pub(crate) words: Vec<String>,
    /// Per action 1..4 (supplies, equipment, staff, security): its key, its
    /// price now (None: nothing to buy), whether it is done (bought, full).
    pub(crate) actions: Vec<(u32, &'static str, Option<i64>, bool)>,
}

/// The empire as the phone app shows it.
pub(crate) struct View {
    pub(crate) summary: u32,
    pub(crate) gate_open: bool,
    pub(crate) owned: usize,
    pub(crate) value: i64,
    /// What is carried: "16 pills from Sunrise RV Park Trailer", or every
    /// product ("3 pills and 1 kilo of cocaine").
    pub(crate) load: Option<String>,
    pub(crate) owed: i64,
    pub(crate) earned: i64,
    pub(crate) ops: Vec<OpView>,
}

/// The same, for the Empire's own page: the operations sold, how each stands.
pub(crate) fn page_view(v: &View) -> menu::empire::View {
    use menu::empire::{LESSON, Op as Shown, Stand};
    menu::empire::View {
        ops: v.ops.iter().enumerate().filter(|(i, _)| listed(*i)).map(|(i, o)| Shown {
            key: o.key,
            name: OPS[i].name,
            product: OPS[i].product,
            gang: if i == 0 { "The Kingfishers" } else { "The old owners" },
            stand: match whose(i) {
                _ if !o.owned => Stand::Theirs(v.gate_open),
                // (Not counted yet: he has not been there.)
                Whose::Held => Stand::Lesson(u32::try_from(crate::shoprooms::gang_left(i)).unwrap_or(LESSON)),
                _ => Stand::Runs,
            },
            price: OPS[i].price(),
            stock: o.stock,
            cap: o.cap,
            supplies: o.supplies,
            supply_cap: o.supply_cap,
            worth: o.value,
            most: i64::from(o.cap) * crate::business::upgrades::unit(&OPS[i]),
            rate: o.rate,
            now: o.now.clone(),
            note: o.words.first().cloned(),
        }).collect(),
        // (Without "from <place>": it stands on that place's page.)
        load: v.load.as_ref().map(|l| l.split(" from ").next().unwrap_or(l).to_owned()),
        owed: (v.owed > 0).then_some((v.summary, v.owed)),
    }
}

/// Whether operation `i` is owned (None while the state is busy), for the
/// upgrades' rows (business::upgrades).
pub(crate) fn owns_op(i: usize) -> Option<bool> {
    let guard = STATE.try_lock().ok()?;
    Some(crate::modsave::ready() && guard.as_ref().is_some_and(|e| e.ops.get(i).is_some_and(|s| s.owned)))
}

/// The gang at operation `i` is gone. False while the state is busy.
pub(crate) fn cleared(i: usize) -> bool {
    let Ok(mut guard) = STATE.try_lock() else { return false };
    let Some(s) = guard.as_mut().and_then(|e| e.ops.get_mut(i)) else { return false };
    s.cleared = true;
    let empty = s.supplies == 0;
    drop(guard);
    let op = &OPS[i];
    tracing::info!("empire: the gang at {} is his", op.name);
    menu::status(if empty {
        format!("They got the message. The gang at {} works for you now. Buy supplies next: it makes {} while supplies last.", op.name, op.product)
    } else {
        format!("They got the message. The gang at {} works for you now, making {}.", op.name, op.product)
    });
    true
}

/// The empire's numbers for the phone app; None while the state is busy.
pub(crate) fn phone_view() -> Option<View> {
    if OFF.load(Ordering::Relaxed) {
        return None;
    }
    let guard = STATE.try_lock().ok()?;
    let e = guard.as_ref()?;
    let ops = OPS
        .iter()
        .enumerate()
        .map(|(i, op)| {
            let s = e.ops[i];
            let need = s.supply_cap(op).saturating_sub(s.supplies);
            let mut actions = vec![(key(i, 1), "Fill supplies", (s.owned && need > 0).then(|| i64::from(need) * crate::business::upgrades::supply_cost(op)), s.owned && need == 0)];
            for (a, (have, what)) in [(s.equipment, "Equipment"), (s.staff, "Staff"), (s.security, "Security")].into_iter().enumerate() {
                let a = a + 2;
                actions.push((key(i, a), what, (s.owned && !have).then(|| upgrade_price(i, a)), have));
            }
            OpView {
                key: key(i, 0),
                owned: s.owned,
                supplies: s.supplies,
                supply_cap: s.supply_cap(op),
                stock: s.stock,
                cap: s.cap(op),
                value: e.stock_value(i),
                rate: s.rate(op),
                rented: s.rented(),
                words: match i {
                    ACID if s.rented() && s.rent_owed > 0 => vec![format!("You owe Brian {}", money(s.rent_owed))],
                    ACID if s.rented() => vec![format!("Rented from Brian, {} a day", money(rent_a_day()))],
                    ACID if !s.owned => vec![format!("Or rent it from Brian, {} a day", money(rent_a_day()))],
                    _ => Vec::new(),
                },
                now: (s.shut > 0).then(|| format!("Shut down by the cops. Opens in {}", s.shut_text())).or_else(|| lab(i).filter(|_| s.owned).map(|l| match (s.cooking, s.stock) {
                    (0, 0) if s.supplies > 0 => format!("Ready to {}", if i == LAB { "cook" } else { "make" }),
                    (0, 0) => format!("Nothing {}", if i == LAB { "cooking" } else { "being made" }),
                    (0, _) => "Ready to pick up".to_owned(),
                    (n, _) => format!("{} {n}, {}s left", l.doing, s.wait(op, n)),
                })),
                actions,
            }
        })
        .collect();
    Some(View {
        summary: SUMMARY,
        gate_open: e.gate_open(),
        owned: e.ops.iter().filter(|s| s.owned).count(),
        value: (0..OPS.len()).filter(|i| e.ops[*i].owned).map(|i| e.stock_value(i)).sum(),
        load: e.load.map(|l| if kinds(&e.goods) > 1 { goods_text(&e.goods) } else { format!("{} from {}", units(l.op, l.units), OPS[l.op].name) }),
        owed: e.owed,
        earned: e.earned,
        ops,
    })
}
