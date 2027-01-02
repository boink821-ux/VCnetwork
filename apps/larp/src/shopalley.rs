//! Silk Alley: drugs ordered from the cartel (by texts with its man, Juan
//! Gomez, in Crew's messages) come
//! into a stash that is only in the app, and are sold in person. Strangers
//! write for some grams of one kind; he drives to one of `SPOTS` and sells
//! them there. It pays well over the cartel's price, and it bites: some are
//! police, some only want to rob him (the owner's words, 2026-12-23). The
//! bags of his own businesses have no part in it: those are for Key Lento.
//!
//! The script thread keeps the stash and the orders (kept with the save, tag
//! `alley`); the rooms' maker thread makes the one who waits.
//!
//! Where they stand: the points of `SPOTS` were taken from the map of "Open
//! GTA 6 Map" by fbritoferreira (CC BY 4.0), about 4 dots a metre, with the
//! places' names by gtadb.org (CC BY 4.0): the pavement before a shop, a diner,
//! a bar, a hotel or at a bus stop, a few steps off the road. (Looked through
//! one by one on 2026-12-30, when the owner found buyers in a garage and by the
//! prison: twenty of them were garages, mission starts, yards and a prison
//! gate.) Each is looked at again in the game before anyone is made there
//! (`outside`).

use crate::shopempire::whole;
use super::{call, cooks, hands as things, mm3, place, ray, read, respect, spawn_allowed, staff, u64_at, unplace, Prop, GET_INTERIOR_AT_COORDS, IS_MODEL_IN_CDIMAGE};
use crate::modaddr::Addr;
use crate::modsave::{self, field};
use crate::shopmap::{Marker, Status, Want};
use crate::shopmoney::{self, Ask as Money, money};
use crate::shopprompt::{self, Source};
use larp_hle::settings::shop::{self as menu, alleylist::{self, Ask, Order as Shown, Press, View}, chat::{Contact, Line, Sticker, Who}};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard};

type Entity = [u64; 2];
type Pos = [f32; 3];

pub(super) const DOES_EXIST: Addr = Addr(0x3c0_7510);
pub(super) const GET_COORDS: Addr = Addr(0x3c0_9d00);
pub(super) const SET_HEADING: Addr = Addr(0x3c1_3b80);
pub(super) const MISSION_ENTITY: Addr = Addr(0x3c1_2f00);
const INVINCIBLE: Addr = Addr(0x3c1_4370);
pub(super) const BLOCK_EVENTS: Addr = Addr(0x4bd_5cb0);
pub(super) const KEEP_TASK: Addr = Addr(0x4bd_95e0);
pub(super) const FLEE_ATTRIBUTES: Addr = Addr(0x4bd_8d60);
pub(super) const DELETE_PED: Addr = Addr(0x4bc_9280);
const GET_WANTED: Addr = Addr(0x3e8_85a0);
const SET_WANTED: Addr = Addr(0x3e9_1db0);
const IN_ANY_VEHICLE: Addr = Addr(0x4bf_5e90);
pub(super) const DEAD_OR_DYING: Addr = Addr(0x4bd_0030);
/// IS_PLAYER_BEING_ARRESTED (shopempire.rs).
pub(super) const BUSTED: Addr = Addr(0x3e8_bb00);
pub(super) const IS_DEAD: Addr = Addr(0x3c0_ddb0);
/// _IS_PED_INCAPACITATED (ped 2): down and wounded, not dead. Zero where the
/// game has no such function.
const DOWNED: Addr = Addr(0x4bd_0200);
const KNOCKED_OUT: Addr = Addr(0x4bd_ce60);
pub(super) const IS_RAGDOLL: Addr = Addr(0x4bd_1410);
pub(super) const HEALTH: Addr = Addr(0x3c0_9f50);
/// Limp or nearly dead so long is beaten, whatever the title calls it.
const LIMP_MS: u64 = 1_500;
pub(super) const SET_REL: Addr = Addr(0x4bd_a5d0);
pub(super) const REL_BETWEEN: Addr = Addr(0x4bd_b410);
pub(super) const ACCURACY: Addr = Addr(0x4bd_78e0);
pub(super) const COMBAT_ATTR: Addr = Addr(0x3cd_7a40);
pub(super) const GIVE_LOADOUT: Addr = Addr(0x4a8_7ea0);
pub(super) const COMBAT_PED: Addr = Addr(0x44c_4990);
pub(super) const CLEAR_TASKS: Addr = Addr(0x44b_d630);
/// TASK_WANDER_STANDARD (ped 2, heading, flags).
pub(super) const WANDER: Addr = Addr(0x44c_a780);
/// TASK_TURN_PED_TO_FACE_COORD (ped 2, place 2, ms).
const TURN_TO: Addr = Addr(0x44c_8780);
/// REQUEST_ANIM_DICT, HAS_ANIM_DICT_LOADED (dict) and
/// PLAY_ENTITY_SCRIPTED_ANIM (entity 2, settings).
const ASK_DICT: Addr = Addr(0x446_9de0);
const HAS_DICT: Addr = Addr(0x446_9400);
const PLAY_CLIP: Addr = Addr(0x44c_15b0);
/// The title's own hand-over of a small thing, his side and the buyer's (names
/// from DurtyFree's gta-vi-data-dumps, 2026-12-24).
const GIVE_DICT: &[u8] = b"gameplay@interaction_ped@handover@sml_item_generic@hand@give@default@stand@to_stand@hold_rh_mid@rh";
const TAKE_DICT: &[u8] = b"gameplay@interaction_ped@handover@sml_item_generic@hand@receive@default@stand@from_stand@hold_rh_mid@rh";
const HAND_CLIP: &[u8] = b"base";
/// They turn to each other, then the hand is out so long.
const TURN_MS: u64 = 700;
const HAND_MS: u64 = 1_350;
/// The buyer steps up to him so long at the most; then, into a clip, the cash
/// is his, it is in his pocket and the bag comes out, and the bag is the
/// buyer's, who is seen with it so long as he walks off.
const STEP_MS: u64 = 3_500;
const CASH_MS: u64 = 270;
const POCKET_MS: u64 = 800;
const BAG_MS: u64 = 310;
const SHOWN_MS: u64 = 12_000;
/// No more than so many walk off at a time.
const LEAVING_MOST: usize = 4;
/// TASK_GO_STRAIGHT_TO_COORD (ped 2, place 2, pace and ms, ...).
const GO_STRAIGHT: Addr = Addr(0x44c_5be0);
/// IS_POINT_ON_ROAD (place 2) -> bool.
const ON_ROAD: Addr = Addr(0x445_ff20);
/// joaat rel_player_enemy, rel_player_ally, lo_criminal, loadout.
pub(super) const ENEMY: u64 = 0x4bad_542c;
pub(super) const ALLY: u64 = 0xa448_ef1c;
pub(super) const LOADOUT: u64 = 0xad84_84f0;
pub(super) const LOADOUT_STAGE: u64 = 0x0665_32dd;

struct Drug {
    name: &'static str,
    /// "g", " pills".
    unit: &'static str,
    /// Dollars a unit: what the street pays, and the cartel takes for the
    /// smallest package.
    street: u32,
    cartel: u32,
}

const fn drug(name: &'static str, unit: &'static str, street: u32, cartel: u32) -> Drug {
    Drug { name, unit, street, cartel }
}

/// The kinds, by the names the game has for them. New ones at the end: the
/// save counts them by their place.
static DRUGS: [Drug; 11] = [
    drug("Weed", "g", 40, 18),
    drug("Purple Dank", "g", 60, 27),
    drug("Shrooms", "g", 55, 25),
    drug("Pills", " pills", 50, 22),
    drug("Acid", " tabs", 45, 20),
    drug("Molly", "g", 120, 58),
    drug("Crystal", "g", 155, 76),
    drug("Cocaine", "g", 350, 165),
    // His own, cooked at La Casita (shopcasita.rs): the cartel has none. It is
    // counted in tenths of a gram and sold by `ROCKS` and `FAR_ROCKS`.
    drug("Crack (La Casita)", "g", 300, 0),
    // His own, cooked at the Cottonmouth Meth Lab (shopcook.rs): sold as the
    // cartel's crystal is, to buyers all over the map. Its price is the lab's
    // (`price`).
    drug("Meth (Cottonmouth)", "g", 150, 0),
    // His own, from the Acid Lab, by the sheet. Its price is the lab's.
    drug("Acid (Acid Lab)", " sheets", 1_100, 0),
];
const CRACK: usize = 8;
const METH: usize = 9;
const SHEETS: usize = 10;
/// Made in his labs, in their order (shopcooks.rs).
const MADE: [usize; cooks::PLACES] = [CRACK, METH, SHEETS];

/// Dollars a unit on the street.
fn price(i: usize) -> u32 {
    if i == SHEETS {
        return crate::business::upgrades::unit(&crate::shopempire::OPS[crate::shopempire::ACID]).clamp(0, 1_000_000) as u32;
    }
    if i != METH {
        return DRUGS[i].street;
    }
    // (With the lab's Premium product, and by the settings file.)
    let bag = crate::business::upgrades::unit(&crate::shopempire::OPS[crate::shopempire::LAB]);
    (bag / i64::from(crate::shopempire::METH_BAG)).clamp(0, 100_000) as u32
}

/// What crack is sold by (the owner's list, 2026-12-28): tenths of a gram, its
/// names in the app and on the street, dollars, how many of 100 want it. At the
/// front door. (Dearer and bigger since 2026-12-29: "the prices people pay are
/// still too low".)
const ROCKS: [Rock; 6] = [
    (2, "60 piece", "a 60 piece", 60, 5), (10, "gram", "a gram", 300, 15), (17, "teenth", "a teenth", 480, 25), (35, "8-ball", "an 8 ball", 860, 30),
    (70, "quarter", "a quarter", 1_600, 18), (140, "half ounce", "a half ounce", 3_000, 7),
];
/// (Never dearer by the gram than cocaine: the owner, 2026-12-29, "crack shouldnt
/// be more expenisve than cocaine". So the prices came down some and cocaine's went up.)
/// The same all over the map, where he brings it to them: a fifth to a third more,
/// and what the way is worth on top (the owner, 2026-12-29: "sell crack to
/// anyone not just the door but at higher prices").
const FAR_ROCKS: [Rock; 5] = [
    (17, "teenth", "a teenth", 590, 10), (35, "8-ball", "an 8 ball", 1_120, 30), (70, "quarter", "a quarter", 2_100, 32), (140, "half ounce", "a half ounce", 4_000, 18), (280, "ounce", "an ounce", 7_700, 10),
];
type Rock = (u32, &'static str, &'static str, u32, u32);

fn rock(n: u32) -> Option<&'static Rock> {
    ROCKS.iter().chain(&FAR_ROCKS).find(|r| r.0 == n)
}

/// About what a gram of it brings there, for the app.
fn a_gram(all: &[Rock]) -> u32 {
    let (pay, tenths) = all.iter().fold((0, 0), |(p, n), r| (p + r.3 * r.4, n + r.0 * r.4));
    (pay * 10 / tenths + 5) / 10 * 10
}

/// Where he sells crack (bits): at the front door, all over the map.
const DOOR: u8 = 1;
const MAP: u8 = 2;

/// Those who want crack come to the trap house: before its front door, where
/// he himself stood in his log of 2026-12-28 (a meter over the ground). Its
/// number is far off those of `SPOTS`, which the hitman jobs use too.
const HOUSE: usize = 1_000;
static HOUSE_SPOT: Spot = Spot { area: "La Casita", z: 6.4, at: &[[HOUSE_AT[0][0], HOUSE_AT[0][1]], [HOUSE_AT[1][0], HOUSE_AT[1][1]], [HOUSE_AT[2][0], HOUSE_AT[2][1]]] };
/// The places there, with their ground: he himself stood on each in his logs
/// of 2026-12-28 (`GET_ENTITY_COORDS`, a metre less). The look `good` takes at
/// open ground refused every place before the door.
const HOUSE_AT: [[f32; 3]; 3] = [[-2874.31, -3336.59, 6.39], [-2874.11, -3337.68, 6.35], [-2878.28, -3342.30, 6.24]];
/// So near he must be for one to come there, and so far from him, if it can
/// be, one is put.
const HOUSE_NEAR: f32 = 45.0;
const HOUSE_CLEAR: f32 = 4.0;
/// He comes on foot: from a pavement so far off, not this near to him; asked
/// to go there again if he has not moved for a while, and after that he waits
/// where he is.
const STARTS: [f32; 4] = [34.0, 26.0, 42.0, 50.0];
const START_CLEAR: f32 = 18.0;
const STALLS_MS: u64 = 5_000;
/// Only after so long is one made in the open, and then so far off.
const OPEN_AFTER_MS: u64 = 45_000;
const OPEN_CLEAR: f32 = 38.0;
/// The order a place is looked for, the last look, the first one, how many.
static SEEKS: Mutex<(u64, u64, u64, u32)> = Mutex::new((0, 0, 0, 0));
const ARRIVED: f32 = 1.2;
/// TASK_GO_TO_COORD_ANY_MEANS (ped 2, place 2, speed, 0...) and
/// GET_SAFE_COORD_FOR_PED (place 2, pavement, out place, flags) -> bool.
const GO_TO: Addr = Addr(0x44c_5ef0);
/// TASK_FOLLOW_PAVEMENT_TO_COORD (ped 2, place 2, then packed: speed and time
/// in ms, -1 for no end; how near, and the way to look at the end, 40000 for
/// any). Read in the code at 0x44e80a0.
const PAVEMENT_TO: Addr = Addr(0x44c_5780);
/// He leaves the pavement for the door this near to it, or if it leads him so
/// far off (he sets out at up to 56 m).
const LEAVES_PAVEMENT: f32 = 9.0;
const LED_OFF: f32 = 85.0;
/// He got no nearer to the door for so long: this near to it he waits where he
/// is, else he is sent off and another comes (the owner, 2026-12-28: "a buyer
/// got stuck walking to la casita", 69 m off).
const LOST_MS: u64 = 20_000;
const NEAR_DOOR: f32 = 12.0;
const SAFE_COORD: Addr = Addr(0x4bc_e580);
/// The icon is over his head and goes with him; right by him it is off.
const OVER_HEAD: f32 = 1.3;
const ICON_OFF: f32 = 5.0;
const ICON_ON: f32 = 8.0;

fn spot(i: usize) -> &'static Spot {
    if i == HOUSE { &HOUSE_SPOT } else { &SPOTS[i] }
}

/// The most of one kind in the stash, and the least anyone wants of it.
fn room(i: usize) -> u32 {
    match i {
        CRACK => CRACK_ROOM * 10,
        METH => METH_ROOM,
        SHEETS => 0,
        _ => ROOM,
    }
}

/// The most crack La Casita holds, in grams.
pub(super) const CRACK_ROOM: u32 = ROOM / 10;
/// The most meth of his own, in grams: five loads of the lab.
pub(crate) const METH_ROOM: u32 = 1_000;

fn least(i: usize) -> u32 {
    match i {
        CRACK => ROCKS[0].0,
        SHEETS => WANTS_SHEETS[0],
        _ => WANTS[0],
    }
}

/// "113g", "50 pills", "22.4g".
fn amount(i: usize, n: u32) -> String {
    match (i, n % 10) {
        (CRACK, 0) => format!("{}g", n / 10),
        (CRACK, t) => format!("{}.{t}g", n / 10),
        (SHEETS, _) if n == 1 => "1 sheet".into(),
        _ => format!("{n}{}", DRUGS[i].unit),
    }
}
const N: usize = DRUGS.len();

fn plain(i: usize) -> String {
    match i {
        CRACK => "crack".into(),
        METH => "meth".into(),
        SHEETS => "acid".into(),
        _ => DRUGS[i].name.to_lowercase(),
    }
}

/// "28g of crystal", "50 pills".
fn some(i: usize, n: u32) -> String {
    let d = &DRUGS[i];
    if i == CRACK {
        let size = rock(n).map_or(String::new(), |r| format!(" ({})", r.1));
        return format!("{} of crack{size}", amount(i, n));
    }
    if i == SHEETS {
        return format!("{} of acid", amount(i, n));
    }
    match d.unit {
        "g" => format!("{n}g of {}", plain(i)),
        _ if d.name == "Pills" => format!("{n} pills"),
        u => format!("{n}{u} of {}", d.name.to_lowercase()),
    }
}

/// The most of the cartel's goods on one flight, and what all of it at once
/// brings against the street, in percent, before an airfield's own share: like
/// the labs' wholesale, less than one by one. Cocaine by the kilo ($140 a gram)
/// brings about $294 at Wild Hog and $357 in the mountains.
pub(super) const FLIES_MOST: u32 = 500;
const AT_ONCE: i64 = 60;

/// For shopflight.rs, which may not ask for this one's state: `n` units of the
/// cartel's drug `i`, in words and in dollars.
pub(super) fn cargo(i: usize, n: u32) -> String {
    some(i, n)
}

pub(super) fn cargo_worth(i: usize, n: u32) -> i64 {
    i64::from(n) * i64::from(DRUGS[i].street) * AT_ONCE / 100
}

/// How many kinds the cartel has.
pub(super) const CARGOES: usize = CRACK;

pub(super) struct Spot {
    pub(super) area: &'static str,
    /// The ground's height near there, 1 m up (where a player stood).
    pub(super) z: f32,
    pub(super) at: &'static [[f32; 2]],
}

pub(super) static SPOTS: [Spot; 36] = [
    Spot { area: "Belville", z: 11.16, at: &[[-1302.9, 2921.9], [-1309.9, 2922.2], [-1295.9, 2921.9], [-1316.9, 2922.2]] }, // an electronics shop
    Spot { area: "Salton", z: 3.29, at: &[[-1274.1, -403.6], [-1289.6, -369.0], [-1287.1, -422.3], [-1270.3, -411.8], [-1292.8, -360.6]] }, // Liquor Store
    Spot { area: "Bayside", z: 3.0, at: &[[-364.3, 1569.9], [-378.3, 1544.7], [-342.8, 1564.9], [-352.3, 1549.2], [-382.8, 1536.7], [-338.0, 1573.2], [-360.0, 1577.9]] }, // Electric Boulevard
    Spot { area: "Downtown", z: 3.43, at: &[[-774.3, 453.2], [-767.3, 453.0], [-781.3, 453.0], [-760.3, 453.0], [-788.3, 453.2], [-795.3, 453.2]] }, // The Vault, its front
    Spot { area: "Little Cuba", z: 3.35, at: &[[-1606.6, 418.7], [-1589.6, 427.0], [-1662.8, 397.2], [-1642.1, 403.0], [-1653.8, 399.2]] }, // Vice Auto Customs
    Spot { area: "Key Lento", z: 3.64, at: &[[-2234.0, -5268.9], [-2250.7, -5293.2], [-2232.5, -5259.9], [-2232.7, -5296.9], [-2220.0, -5279.2], [-2224.0, -5294.4]] }, // The Rusty Anchor
    Spot { area: "Port Gellhorn", z: 7.72, at: &[[-6363.2, 3552.5], [-6356.0, 3582.5], [-6358.0, 3599.0], [-6390.0, 3598.8]] }, // Delights Cabaret
    Spot { area: "Hamlet", z: 9.65, at: &[[-2774.1, -3368.7], [-2737.6, -3371.7], [-2773.3, -3361.4], [-2736.6, -3364.2], [-2774.6, -3375.7], [-2737.3, -3378.7]] }, // a supermarket
    Spot { area: "Vice Beach", z: 4.0, at: &[[1822.7, 1037.0], [1822.7, 1046.0], [1821.7, 977.5], [1841.7, 1000.5], [1820.2, 968.5], [1850.9, 998.5], [1822.7, 1058.3]] }, // Atlantic Court Garage
    Spot { area: "Washington Beach", z: 5.94, at: &[[1513.0, 2030.0], [1534.0, 2050.0], [1510.3, 2077.2], [1542.8, 2052.5], [1496.3, 2068.0], [1518.6, 2082.7], [1484.3, 2060.0]] }, // Bonita Court Garage
    Spot { area: "Ocean Beach", z: 3.57, at: &[[1650.4, 491.8], [1697.1, 453.5], [1641.1, 495.5], [1695.9, 436.8], [1631.9, 493.0], [1658.1, 423.8], [1694.9, 427.8]] }, // Thompson Court Garage
    Spot { area: "Watson Bay", z: 2.9, at: &[[-5226.9, -3431.2], [-5230.1, -3424.9], [-5224.1, -3437.9], [-5231.4, -3417.9], [-5222.1, -3444.7], [-5234.6, -3411.7]] }, // a restaurant
    Spot { area: "Key Lento", z: 3.77, at: &[[-2966.4, -6404.9], [-2971.7, -6400.1], [-2961.9, -6410.4], [-2959.2, -6416.9], [-2976.7, -6395.1]] }, // by the Wonder Whale
    Spot { area: "Capri", z: 9.45, at: &[[-6943.6, 188.2], [-6953.6, 184.2], [-6959.4, 180.2], [-6936.6, 187.9], [-6972.9, 164.2], [-6965.9, 177.4]] }, // a hair salon at Beacon Circle
    Spot { area: "Tequesta", z: 4.17, at: &[[-648.5, -831.2], [-654.8, -835.0], [-661.5, -837.7], [-628.8, -821.2]] }, // bus stop
    Spot { area: "Ambrosia", z: 24.3, at: &[[-2673.9, 4188.6], [-2680.2, 4185.4], [-2667.2, 4190.6], [-2687.2, 4165.4]] }, // Xero gas station
    Spot { area: "Kelly County", z: 68.48, at: &[[-5463.0, 3599.6], [-5447.0, 3612.8], [-5461.5, 3608.6], [-5464.5, 3625.1], [-5449.8, 3634.1], [-5432.8, 3630.8], [-5441.5, 3621.1]] }, // Mitchel Auto Center
    Spot { area: "La Perle", z: 5.05, at: &[[-933.5, 1536.8], [-927.0, 1530.2], [-932.2, 1525.5], [-939.2, 1531.5], [-920.0, 1537.0], [-937.5, 1520.8]] }, // Jeudy's Food Depot
    Spot { area: "The airport", z: 5.0, at: &[[-1449.1, -1360.4], [-1452.8, -1348.1], [-1445.4, -1369.1], [-1423.8, -1383.4], [-1417.1, -1368.6]] }, // Car Service
    Spot { area: "Watson Bay", z: 2.9, at: &[[-4828.6, -3370.6], [-4828.8, -3377.6], [-4839.1, -3385.6], [-4835.8, -3379.3]] }, // the gun shop
    Spot { area: "Tequesta", z: 4.17, at: &[[-1059.2, -895.0], [-1058.7, -904.4], [-1045.4, -868.2], [-1031.2, -899.2], [-1040.2, -853.4], [-1037.7, -916.0]] }, // AudaCity Stunts 2
    Spot { area: "Key Lento", z: 4.8, at: &[[-2683.2, -6163.0], [-2701.2, -6157.0], [-2680.2, -6171.6], [-2708.2, -6151.3], [-2671.0, -6172.3]] }, // Buck Me
    Spot { area: "Key Lento", z: 3.64, at: &[[-1978.3, -5326.2], [-1993.0, -5327.9], [-2005.0, -5328.7], [-1995.8, -5321.4]] }, // 24/7 Supermarket
    Spot { area: "Downtown", z: 5.33, at: &[[-262.8, -468.4], [-272.8, -466.7], [-279.3, -463.9], [-255.8, -467.9], [-249.3, -470.9], [-242.3, -470.9]] }, // Clarissa Hotel
    Spot { area: "Port Gellhorn", z: 7.72, at: &[[-6488.0, 3137.5], [-6485.2, 3144.0], [-6485.5, 3151.0], [-6490.0, 3130.8], [-6484.0, 3158.0]] }, // Red Raccoon Diner
    Spot { area: "Tequesta", z: 4.17, at: &[[-830.4, -1270.1], [-823.4, -1272.3], [-837.4, -1267.3], [-816.4, -1274.6], [-809.6, -1277.3], [-851.4, -1262.3]] }, // One Stracathro Tower
    Spot { area: "Key Lento", z: 3.77, at: &[[-3180.3, -6666.8], [-3170.3, -6678.8], [-3183.6, -6660.5], [-3182.6, -6675.2], [-3187.3, -6670.0], [-3179.1, -6681.5]] }, // a clothes shop
    Spot { area: "Little Cuba", z: 1.96, at: &[[-1167.4, 5.2], [-1184.6, -0.6], [-1158.4, 4.2], [-1177.4, -19.1], [-1183.6, 29.9], [-1160.6, -19.1], [-1185.6, 42.6]] }, // Bumper to Bumper
    Spot { area: "Vice Beach", z: 4.18, at: &[[1832.6, -80.4], [1832.6, -108.0], [1832.6, -71.4], [1832.6, -117.0], [1848.8, -99.7], [1779.8, -75.2], [1838.0, -142.7]] }, // Mall Rats
    Spot { area: "Waning Sands", z: 11.16, at: &[[-248.4, 3919.3], [-257.1, 3919.6], [-265.1, 3919.8], [-242.6, 3915.3]] }, // the shops
    Spot { area: "Southwind", z: 3.49, at: &[[-6399.1, -6373.4], [-6402.4, -6366.4], [-6396.4, -6379.9], [-6409.1, -6393.1], [-6405.9, -6400.1]] }, // a shop
    Spot { area: "Peacock Bay", z: 4.26, at: &[[-1207.2, -1749.3], [-1210.7, -1739.3], [-1203.9, -1755.6], [-1212.7, -1732.6], [-1215.2, -1725.8]] }, // Au Courant hair salon
    Spot { area: "Vice Beach", z: 4.54, at: &[[1953.4, 1558.1], [1962.4, 1558.1], [1943.9, 1555.4], [1971.4, 1558.1], [1935.4, 1552.1], [1980.4, 1558.1], [1926.4, 1552.4]] }, // Company Cars
    Spot { area: "Watson Bay", z: 3.5, at: &[[-5272.0, -2974.6], [-5263.2, -2972.3], [-5288.8, -2980.3], [-5253.8, -2970.3], [-5297.2, -2983.8], [-5244.0, -2968.8]] }, // The Missing Link
    Spot { area: "Rockridge", z: 3.35, at: &[[-1382.5, 778.1], [-1397.2, 799.1], [-1397.5, 792.1], [-1408.0, 795.4], [-1406.2, 802.4]] }, // Bump & Grind
    Spot { area: "Hamlet", z: 9.65, at: &[[-2566.9, -3593.9], [-2573.7, -3591.9], [-2544.9, -3594.2], [-2551.9, -3593.4]] }, // LTD gas station
];

/// Never more in the stash of one kind.
const ROOM: u32 = 5_000;
/// Of 100 who write, so many are police, and as many robbers: more, the more
/// the deal pays ("the higher the pay the more risk", 2026-12-28).
fn risk(pay: u32) -> u32 {
    match pay {
        0..2_500 => 7,
        2_500..8_000 => 12,
        8_000..14_000 => 16,
        _ => 20,
    }
}
/// What anyone wants at a time (the middle ones more often), and how many
/// orders are open at once.
const WANTS: [u32; 7] = [14, 28, 28, 57, 57, 84, 113];
const WANTS_SHEETS: [u32; 7] = [1, 1, 2, 2, 3, 4, 5];
const OPEN: usize = 3;
/// In-game minutes (five real seconds each): between two orders, how long one
/// is open, and how long the one he goes to waits.
const NEXT: [u32; 2] = [10, 26];
/// After one who wants a rock the next writes sooner: they pay little.
const NEXT_ROCK: [u32; 2] = [4, 10];
const WAITS: i64 = 150;
const STAYS: i64 = 240;
/// They want to meet between these distances of him, if there is a spot.
const NEAREST: f32 = 180.0;
const FARTHEST: f32 = 2_600.0;
const STARS: i32 = 3;
/// So near the deal is offered: the trigger works from some steps off, and the
/// buyer comes the rest.
const TALK: f32 = 3.2;
/// Thrown off his feet he is up again so long after he last lay or slid.
const UP_AGAIN_MS: u64 = 1_500;
/// Farther than this between two looks he was knocked, not standing.
const KNOCKED: f32 = 0.6;
const MAKE_AT: f32 = 85.0;
const LEAVE_AT: f32 = 170.0;
const BLIP: u32 = 0x5341_4c01;
/// (The owner's pick, 2026-12-23.)
const SPRITE: u32 = crate::shop::joaat(b"blip_fence_item_meth");

/// Who comes, by what the deal is worth: the sketchy ones off the title's
/// streets (the owner's word, 2026-12-23) only for small change; "shouldnt be
/// so hobo looking if they are spending a lot of money" (2026-12-28).
const SKETCHY: &[&str] = &[
    "a_m_x_aa_junkie_mixed_mixed_low_00", "a_f_x_aa_tweaker_mixed_mixed_low_00", "a_m_x_aa_tweaker_mixed_mixed_low_00", "a_f_x_aa_junkie_mixed_mixed_low_00",
    "a_m_x_aa_trailerpark_mixed_mixed_low_00", "a_m_x_aa_swampfolk_casual_mixed_low_00", "a_f_x_aa_trailerparkcity_mixed_mixed_low_00", "a_m_x_aa_genpopshabby_casual_mixed_low_00",
    "a_m_x_aa_trailerparkcity_mixed_mixed_low_00", "a_m_x_aa_criminalcity_casual_mixed_mid_00",
];
const REGULAR: &[&str] = &[
    "a_m_x_aa_criminalcity_casual_mixed_mid_00", "a_f_x_aa_hiphop_nightlife_mixed_mid_00", "a_m_x_aa_criminalcitycrime_casual_mixed_mid_00", "a_f_x_aa_criminalcity_mixed_mixed_mid_00",
    "a_m_x_aa_motorcycleclassic_casual_mixed_mid_00", "a_f_x_aa_promotergirl_nightlife_mixed_mid_00", "a_m_x_aa_criminalrural_casual_mixed_mid_00", "a_f_x_aa_criminalcitycrime_mixed_mixed_mid_00",
];
const WEALTHY: &[&str] = &[
    "a_m_x_aa_yachtwear_mixed_mixed_mid_00", "a_f_x_aa_localrefined_nightlife_mixed_high_00", "a_m_m_aa_corporate_formal_mixed_high_00", "a_f_x_aa_wealthymansion_casual_mixed_mid_00",
    "a_m_o_aa_sugardaddy_mixed_mixed_high_00", "a_f_o_aa_plasticsurgery_mixed_mixed_high_00",
];

fn people(pay: u32) -> &'static [&'static str] {
    match pay {
        0..2_500 => SKETCHY,
        2_500..8_000 => REGULAR,
        _ => WEALTHY,
    }
}

/// A big order gets this share of the price a gram, in percent.
fn bulk(n: u32) -> u32 {
    match n {
        0..84 => 100,
        84..113 => 95,
        _ => 90,
    }
}

/// What an order is: an honest one, the police, a robber.
const HONEST: u8 = 0;
const COP: u8 = 1;
const ROBBER: u8 = 2;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Order {
    id: u32,
    drug: usize,
    n: u32,
    pay: u32,
    spot: usize,
    kind: u8,
    /// Picks the words and the face.
    seed: u32,
    /// In-game time he waits till.
    until: i64,
    /// He said he is on his way.
    going: bool,
}

/// So much of something, and how much of it a cook of his made: that one has a
/// share of what it brings.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Heap {
    pub(crate) n: u32,
    pub(crate) cook: u32,
}

impl Heap {
    const NONE: Heap = Heap { n: 0, cook: 0 };

    pub(crate) fn add(&mut self, h: Heap) {
        (self.n, self.cook) = (self.n + h.n, self.cook + h.cook);
    }

    /// `n` of it out, the cook's in proportion.
    pub(crate) fn take(&mut self, n: u32) -> Heap {
        let n = n.min(self.n);
        let cook = if n == self.n { self.cook } else { (u64::from(self.cook) * u64::from(n) / u64::from(self.n.max(1))) as u32 };
        (self.n, self.cook) = (self.n - n, self.cook - cook);
        Heap { n, cook }
    }

    /// The cook's share when it brings `pay`.
    pub(crate) fn cut(&self, pay: i64) -> i64 {
        cooks::share(pay, self.n, self.cook)
    }
}

/// The backpack he sells from (the owner, 2027-01-01: "hold lt and y on tyrone
/// to collect backpack when picking distribute", "if you dont want to sell
/// anymore you can sell the bag whole sale for less profit or store the bag in
/// the car for later"). In tenths of a gram; a sheet takes the room of 10 g.
const BAG_ROOM: u32 = 10_000;

fn weight(i: usize, n: u32) -> u32 {
    match i {
        CRACK => n,
        SHEETS => n * 100,
        _ => n * 10,
    }
}

/// What a unit brings in Key Lento, all at once, times a hundred.
fn whole_each(i: usize) -> i64 {
    match i {
        CRACK => whole::worth(0, 1) * 2,
        METH => whole::plain(1) * 10,
        SHEETS => whole::plain(2) * 100,
        _ => 0,
    }
}

/// On the street, about.
fn street_worth(i: usize, n: u32) -> i64 {
    if i == CRACK { i64::from(n) * i64::from(a_gram(&FAR_ROCKS)) / 10 } else { i64::from(n) * i64::from(price(i)) }
}

/// Sold out of the bag on his back: what his labs make, but for the crack those
/// who come to La Casita's door want.
fn from_bag(drug: usize, spot: usize) -> bool {
    drug >= CRACK && spot != HOUSE
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Kept {
    /// On his back (or where he left the bag).
    bag: [Heap; N],
    /// Out of the stock, in a bag that waits for him there.
    packed: [Heap; N],
    /// How much of the stock a cook made.
    cooked: [u32; N],
    stash: [u32; N],
    /// Up for sale (bits).
    on: u32,
    /// Where he does not sell crack while it is up for sale (`DOOR`, `MAP`).
    not: u8,
    orders: Vec<Order>,
    /// In-game time the next one writes.
    next: i64,
    last_id: u32,
    deals: u32,
}

impl Kept {
    fn lines(&self) -> Vec<String> {
        if *self == Kept::default() {
            return Vec::new();
        }
        let mut v = vec![format!("alley s on {} next {} last {} deals {} not {}", self.on, self.next, self.last_id, self.deals, self.not)];
        v.extend((0..N).filter(|&i| self.stash[i] > 0).map(|i| match i {
            // (Whole grams too: what builds before dev261 read.)
            CRACK => format!("alley d {i} units {} tenths {} # {}", self.stash[i] / 10, self.stash[i], DRUGS[i].name),
            _ => format!("alley d {i} units {} # {}", self.stash[i], DRUGS[i].name),
        }));
        v.extend((0..N).filter(|&i| self.cooked[i] > 0).map(|i| format!("alley k {i} units {}", self.cooked[i])));
        for (tag, all) in [("b", &self.bag), ("p", &self.packed)] {
            v.extend((0..N).filter(|&i| all[i].n > 0).map(|i| format!("alley {tag} {i} units {} cook {}", all[i].n, all[i].cook)));
        }
        v.extend(self.orders.iter().map(|o| format!("alley o {} drug {} n {} pay {} spot {} kind {} seed {} until {} going {}", o.id, o.drug, o.n, o.pay, o.spot, o.kind, o.seed, o.until, u8::from(o.going))));
        v
    }

    fn parse(lines: &[String]) -> Kept {
        let mut k = Kept::default();
        for w in modsave::tagged(lines, "alley") {
            match w.first().copied() {
                Some("s") => {
                    k.on = field(&w, "on").unwrap_or(0);
                    k.next = field(&w, "next").unwrap_or(0);
                    k.last_id = field(&w, "last").unwrap_or(0);
                    k.deals = field(&w, "deals").unwrap_or(0);
                    k.not = field::<u8>(&w, "not").unwrap_or(0).min(2);
                }
                Some("d") => {
                    if let Some(i) = field::<usize>(&w, "d").filter(|&i| i < N) {
                        let units = field::<u32>(&w, "units").unwrap_or(0).min(100_000);
                        k.stash[i] = if i == CRACK { field::<u32>(&w, "tenths").unwrap_or(units * 10).min(1_000_000) } else { units };
                    }
                }
                Some("k") => {
                    if let Some(i) = field::<usize>(&w, "k").filter(|&i| i < N) {
                        k.cooked[i] = field::<u32>(&w, "units").unwrap_or(0).min(1_000_000);
                    }
                }
                Some(t @ ("b" | "p")) => {
                    if let Some(i) = field::<usize>(&w, t).filter(|&i| i < N) {
                        let n = field::<u32>(&w, "units").unwrap_or(0).min(BAG_ROOM);
                        let h = Heap { n, cook: field::<u32>(&w, "cook").unwrap_or(0).min(n) };
                        if t == "b" { k.bag[i] = h } else { k.packed[i] = h }
                    }
                }
                Some("c") => {
                    // (Packages took two minutes for an evening: one that was
                    // on its way is there.)
                    if let (Some(i), Some(n)) = (field::<usize>(&w, "c").filter(|&i| i < N), field::<u32>(&w, "units")) {
                        k.stash[i] += n.min(ROOM);
                    }
                }
                Some("o") => {
                    let n = |name: &str| field::<i64>(&w, name).unwrap_or(-1);
                    let o = Order {
                        id: n("o").max(0) as u32, drug: n("drug").max(0) as usize, n: n("n").clamp(0, 9_999) as u32, pay: n("pay").clamp(0, 10_000_000) as u32,
                        spot: n("spot").max(0) as usize, kind: n("kind").clamp(0, 2) as u8, seed: field(&w, "seed").unwrap_or(0), until: n("until"), going: n("going") == 1,
                    };
                    if o.drug < N && (o.spot < SPOTS.len() || o.spot == HOUSE) && o.n > 0 && k.orders.len() < OPEN {
                        k.orders.push(o);
                    }
                }
                _ => {}
            }
        }
        for i in 0..N {
            k.cooked[i] = k.cooked[i].min(k.stash[i]);
        }
        // (One at a time is gone to.)
        let mut one = false;
        for o in &mut k.orders {
            o.going &= !one;
            one |= o.going;
        }
        k
    }

    fn going(&self) -> Option<Order> {
        self.orders.iter().copied().find(|o| o.going)
    }

    fn on(&self, i: usize) -> bool {
        self.on & 1 << i != 0
    }

    /// Where he sells crack now.
    fn ways(&self) -> u8 {
        if self.on(CRACK) { (DOOR | MAP) & !self.not } else { 0 }
    }

    /// He sells it at `way` too, or no more. Orders from there go with it.
    fn flip(&mut self, way: u8) {
        let ways = self.ways() ^ way;
        self.on = self.on & !(1 << CRACK) | u32::from(ways != 0) << CRACK;
        self.not = if ways == 0 { 0 } else { (DOOR | MAP) & !ways };
        self.orders.retain(|o| o.drug != CRACK || o.going || ways & if o.spot == HOUSE { DOOR } else { MAP } != 0);
    }

    /// What is promised of it, out of the bag or out of the stock.
    fn promised(&self, i: usize, bag: bool) -> u32 {
        self.orders.iter().filter(|o| o.drug == i && from_bag(i, o.spot) == bag).map(|o| o.n).sum()
    }

    /// What of the stock is not promised to anyone yet.
    fn free(&self, i: usize) -> u32 {
        self.stash[i].saturating_sub(self.promised(i, false))
    }

    /// The same of the bag.
    fn free_bag(&self, i: usize) -> u32 {
        self.bag[i].n.saturating_sub(self.promised(i, true))
    }

    /// Orders for what he has no more of, or does not sell, go away.
    fn tidy(&mut self) {
        for i in 0..N {
            for bag in [false, true] {
                let has = if bag { self.bag[i].n } else { self.stash[i] };
                while self.promised(i, bag) > has {
                    let his = |o: &Order| o.drug == i && from_bag(i, o.spot) == bag;
                    let Some(at) = self.orders.iter().rposition(|o| his(o) && !o.going).or_else(|| self.orders.iter().position(his)) else { break };
                    self.orders.remove(at);
                }
            }
            if !self.on(i) {
                self.orders.retain(|o| o.drug != i || o.going);
            }
        }
    }

    /// Out of the stock, and into it.
    fn out(&mut self, i: usize, n: u32) -> Heap {
        let mut h = Heap { n: self.stash[i], cook: self.cooked[i] };
        let got = h.take(n);
        (self.stash[i], self.cooked[i]) = (h.n, h.cook);
        got
    }

    fn back(&mut self, i: usize, h: Heap) {
        (self.stash[i], self.cooked[i]) = (self.stash[i] + h.n, self.cooked[i] + h.cook);
    }

    /// How much room the bag has left, with what waits to go in it.
    fn bag_room(&self) -> u32 {
        BAG_ROOM.saturating_sub((0..N).map(|i| weight(i, self.bag[i].n + self.packed[i].n)).sum())
    }

    /// As much more of `i` as fits.
    fn fits(&self, i: usize) -> u32 {
        self.bag_room() / weight(i, 1).max(1)
    }

    fn has_bag(&self) -> bool {
        self.bag.iter().any(|h| h.n > 0)
    }

    /// What all of it brings in Key Lento, the cooks' share off.
    fn whole_worth(&self) -> i64 {
        (0..N).map(|i| { let pay = i64::from(self.bag[i].n) * whole_each(i) / 100; pay - self.bag[i].cut(pay) }).sum::<i64>() / 10 * 10
    }

    /// He sells `i` on the street from now on.
    fn lists(&mut self, i: usize) {
        if i == CRACK {
            if self.ways() & MAP == 0 {
                self.flip(MAP);
            }
        } else {
            self.on |= 1 << i;
        }
    }

    /// What he carries goes back where it came from; sheets lie packed at the
    /// acid lab till that takes them (`acid`: it is his). What went.
    fn empties(&mut self, acid: bool) -> Vec<(usize, u32)> {
        let mut gone = Vec::new();
        for i in (0..N).filter(|&i| i != SHEETS || acid) {
            let h = std::mem::take(&mut self.bag[i]);
            if h.n > 0 {
                gone.push((i, h.n));
                if i == SHEETS { self.packed[i].add(h) } else { self.back(i, h) }
            }
        }
        self.tidy();
        gone
    }

    /// Of `h` goes on his back what there is room for, in lots of `each`.
    fn packs_up(&mut self, i: usize, h: &mut Heap, each: u32) -> u32 {
        let n = fits(self.fits(i), h.n / each, each) * each;
        if n > 0 {
            self.bag[i].add(h.take(n));
            self.lists(i);
        }
        n
    }

    /// The bag that waits for him goes on his back.
    fn picks_up(&mut self, i: usize) -> Heap {
        let h = std::mem::take(&mut self.packed[i]);
        self.bag[i].add(h);
        if h.n > 0 {
            self.lists(i);
        }
        h
    }
}

/// The one who waits for him.
struct Actor {
    order: Order,
    task: Option<(usize, [u64; 4], u64)>,
    entity: Entity,
    at: [f32; 4],
    phase: Phase,
    /// Till when he carries the bag he bought.
    bag_till: u64,
    /// Where he walks to, if he does.
    goes: Option<Pos>,
    /// The nearest to it he has been, and when that was.
    best: (f32, u64),
    /// When he was last seen off his feet (a car hit him).
    fell: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    Waits,
    /// On foot to the house: when he last got anywhere, where that was, and
    /// how often he was sent.
    Walks { since: u64, from: [f32; 2], sent: u8 },
    /// The deal is on: they turn to each other and reach out (when, step).
    Hands { at: u64, step: u8 },
    /// It changed hands: the deal is reckoned.
    Settles,
    /// To be told to walk off; a robber or a cop, to be set on him.
    WalkOff,
    Turn,
    Gone,
    /// Robbing or arresting him, till one is down or away.
    Fights { told: u64 },
}

impl Phase {
    /// He can be sold to, or called off.
    fn open(self) -> bool {
        matches!(self, Phase::Waits | Phase::Walks { .. })
    }
}

/// An order to the cartel being paid: the drug, how much, the ticket.
type Paying = (usize, usize, u64);

struct State {
    kept: Kept,
    generation: u64,
    epoch: i64,
    next: u64,
    page: u64,
    dice: u32,
    actor: Option<Actor>,
    /// Done with and walking off while the next one is made (the owner,
    /// 2027-01-01: "accepted another buyer right away and it never sent him"):
    /// who, and whether he was at the house. Taken away once out of sight.
    leaving: Vec<(Entity, bool)>,
    swept: u64,
    ground: Option<[f32; 4]>,
    ground_since: Option<u64>,
    look: u64,
    skip: usize,
    paying: Option<Paying>,
    said: Option<(String, u64)>,
    /// What a robber has of his, and whether it was in the bag.
    taken: Option<(usize, Heap, bool)>,
    /// He has his bag with him, not in a car or lying somewhere.
    with_bag: bool,
    /// He was seen dead (or arrested) with it.
    fallen: bool,
    /// Where he is.
    pos: Pos,
    /// Since when he lies limp in the fight.
    limp: Option<u64>,
    /// The most health he was seen with in it.
    whole: i32,
    juan: Juan,
    /// La Casita is his.
    house: bool,
    /// He is right by the buyer: no icon.
    beside: bool,
}

/// The texts with the cartel's man. (Not in the save: what was ordered is.)
struct Juan {
    log: Vec<(Who, String)>,
    /// What he writes next, and when.
    due: Vec<(u64, String)>,
    unread: u32,
    /// The drug they are at.
    drug: Option<usize>,
    /// A package he was asked for, to be paid.
    wants: Option<(usize, usize)>,
    said: u32,
    photo: Option<Option<PathBuf>>,
}

const JUAN: &str = "Juan Gomez";
/// Whoever wants some of his stash: he knows none of them.
pub(crate) const BUYER: &str = "Unknown number";
/// What he can text him: a drug (its place), a package of the one they are
/// at, or another drug.
const A_DRUG: u8 = 0;
const A_PACK: u8 = 40;
const OTHER: u8 = 50;
const ASK_DRUGS: u8 = 51;
/// What La Casita cooks from, which he brings to Tyrone (the owner, 2026-12-28
/// 23:31 UTC): picked as a drug is, so it has a place after theirs. By the
/// package: its words, for how many cooks, dollars. (A cook's crack brings
/// $2,240 by Tyrone.)
const HOUSE_SUPPLIES: usize = 30;
pub(super) const LOADS: [(&str, u32, u32); 3] = [("1 batch, 28g", 1, 600), ("5 batches, 140g", 5, 2_850), ("10 batches, 280g", 10, 5_400)];
const LOG: usize = 14;

impl Juan {
    const fn new() -> Juan {
        Juan { log: Vec::new(), due: Vec::new(), unread: 0, drug: None, wants: None, said: 0, photo: None }
    }

    /// One of his ways to say it, each in turn.
    fn way(&mut self, all: &[&str]) -> String {
        self.said = self.said.wrapping_add(1);
        all[self.said as usize % all.len()].to_owned()
    }

    fn say(&mut self, who: Who, text: String) {
        if who == Who::Friend {
            self.unread += 1;
            // (No picture of his is in the game.)
            crate::shoppopup::text(JUAN, crate::shopcontacts::portrait("juan"), &text);
        }
        self.log.push((who, text));
        let over = self.log.len().saturating_sub(LOG);
        self.log.drain(..over);
    }

    fn soon(&mut self, now: u64, wait: u64, text: String) {
        self.due.push((now + wait, text));
    }

    fn replies(&self) -> Vec<(u8, String)> {
        self.offers(super::trap::owned())
    }

    /// (With `house`: La Casita is his.)
    fn offers(&self, house: bool) -> Vec<(u8, String)> {
        match self.drug {
            Some(HOUSE_SUPPLIES) => LOADS.iter().enumerate().map(|(p, l)| (A_PACK + p as u8, format!("{}: {}", l.0, money(l.2.into())))).chain([(OTHER, "Never mind".to_owned())]).collect(),
            _ if house => vec![(A_DRUG + HOUSE_SUPPLIES as u8, "Supplies for La Casita".to_owned()), (ASK_DRUGS, "You still got drugs?".to_owned())],
            _ => vec![(ASK_DRUGS, "What you got?".to_owned())],
        }
    }

    /// He sent `reply`.
    fn sent(&mut self, reply: u8, now: u64) {
        let Some((_, words)) = self.replies().into_iter().find(|r| r.0 == reply) else { return };
        if self.wants.is_some() {
            return;
        }
        self.say(Who::Me, words);
        match self.drug {
            // (The owner, 2027-01-01: "just keep him to buy supplies".)
            None if reply == ASK_DRUGS => {
                let t = self.way(&["no more product. too many eyes on me. i do supplies now", "drugs is a young mans game. i sell what you cook with", "nah. you got your own labs. i bring supplies", "im out of that. supplies only. legal, if nobody asks"]);
                self.soon(now, 900, t);
            }
            None => {
                self.drug = Some(HOUSE_SUPPLIES);
                let t = self.way(&["for the casita. ok. how many batches", "i got everything you need. how many batches", "so you cook now. good. how many"]);
                self.soon(now, 900, t);
            }
            Some(_) if reply == OTHER => {
                self.drug = None;
                let t = self.way(&["make up your mind", "ok what then", "fine. what you need", "im not a waiter. what you need", "ok. pick again. faster"]);
                self.soon(now, 900, t);
            }
            Some(i) => self.wants = Some((i, usize::from(reply - A_PACK))),
        }
    }

    fn clock(&mut self, now: u64) {
        if self.log.is_empty() && self.due.is_empty() {
            self.log.push((Who::Friend, "its juan. you need supplies you text me. nobody else".into()));
            self.log.push((Who::Friend, "what you need".into()));
        }
        self.due.sort_by_key(|d| d.0);
        while self.due.first().is_some_and(|d| d.0 <= now) {
            let t = self.due.remove(0).1;
            self.say(Who::Friend, t);
        }
    }
}

/// The chat's lines are of the program's life: each different one once.
pub(crate) fn kept(s: String) -> &'static str {
    static ALL: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());
    let mut all = ALL.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(t) = all.iter().find(|t| **t == s) {
        return t;
    }
    let t: &'static str = Box::leak(s.into_boxed_str());
    all.push(t);
    t
}

/// What he writes out of nowhere (shopchat.rs says when).
const CHATS: [&str; 18] = [
    "new phone. same juan. dont save the name",
    "you hear a click on this line? me neither. ok",
    "my cousin says you dont talk much. good",
    "nobody saw nothing. just reminding you",
    "its hot. product dont like hot. keep the stash cool",
    "somebody asked about you. i said who",
    "delete this. then delete the other one",
    "my wife thinks i sell tile. dont ruin it",
    "business is good. dont tell people business is good",
    "i had soup today. good soup. thats all",
    "a guy wanted a refund. he was funny. was",
    "count it twice. then count who is watching",
    "the boss says hi. thats rare. dont ask",
    "if you see my truck its not my truck",
    "i like you. you pay. simple",
    "you still alive? good. for business",
    "my dog bit a mailman. good dog. never liked paper",
    "i dont do holidays. i do deliveries",
];

/// They are not at a drug or a package.
pub(crate) fn idle() -> bool {
    let s = state();
    s.juan.drug.is_none() && s.juan.wants.is_none() && s.juan.due.is_empty()
}

/// He writes, of no deal: one that is not in the thread any more.
pub(crate) fn chats(luck: u32) {
    let mut s = state();
    let at = (0..CHATS.len()).map(|i| (luck as usize + i) % CHATS.len()).find(|&i| s.juan.log.iter().all(|l| l.1 != CHATS[i])).unwrap_or(0);
    s.juan.soon(crate::shop::now_ms(), 0, CHATS[at].into());
}

/// He sent `reply`, from the messages page.
pub(crate) fn sent(reply: u8) {
    state().juan.sent(reply, crate::shop::now_ms());
}

/// The contact, with `shown`: his thread is on the screen.
pub(crate) fn contact(shown: bool) -> Contact {
    let mut s = state();
    let now = crate::shop::now_ms();
    s.juan.clock(now);
    if shown {
        s.juan.unread = 0;
    }
    let j = &mut s.juan;
    let photo = j.photo.get_or_insert_with(|| Some(crate::shopphone::pictures().join("guards").join("juan.png")).filter(|p| p.is_file())).clone();
    Contact {
        name: JUAN,
        photo,
        status: "Brings your supplies",
        near: false,
        lines: j.log.iter().map(|(who, t)| Line { who: *who, text: kept(t.clone()), sticker: Sticker::None }).collect(),
        replies: j.replies().into_iter().map(|(k, t)| (k, kept(t))).collect(),
        unread: j.unread,
        typing: j.wants.is_some() || !j.due.is_empty(),
    }
}

static STATE: Mutex<State> = Mutex::new(State {
    kept: Kept { bag: [Heap::NONE; N], packed: [Heap::NONE; N], cooked: [0; N], stash: [0; N], on: 0, not: 0, orders: Vec::new(), next: 0, last_id: 0, deals: 0 },
    generation: 0, epoch: 0, next: 0, page: 0, dice: 0x1234_5677, actor: None, leaving: Vec::new(), swept: 0, ground: None, ground_since: None, look: 0, skip: 0, paying: None, said: None, taken: None, with_bag: false, fallen: false, limp: None, whole: 1, pos: [0.0; 3], juan: Juan::new(), house: false, beside: false,
});

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

pub(crate) fn save_lines() -> Vec<String> {
    let s = state();
    // (What a robber holds goes with the save as his own: the fight does not.)
    let mut kept = s.kept.clone();
    if let Some((drug, h, bag)) = s.taken {
        if bag { kept.bag[drug].add(h) } else { kept.back(drug, h) }
    }
    kept.lines()
}

pub(crate) fn restore(lines: &[String]) {
    let mut kept = Kept::parse(lines);
    // (Asked at the lower prices of before: the least they pay now.)
    for o in kept.orders.iter_mut().filter(|o| o.drug != CRACK) {
        o.pay = o.pay.max(price(o.drug) * o.n * 90 / 100 * bulk(o.n) / 100 / 10 * 10);
    }
    // (Of before the bag: those who wanted to be brought something from the
    // stock.)
    kept.tidy();
    for o in kept.orders.iter_mut().filter(|o| o.drug == CRACK) {
        let all: &[Rock] = if o.spot == HOUSE { &ROCKS } else { &FAR_ROCKS };
        o.pay = o.pay.max(all.iter().find(|r| r.0 == o.n).map_or(0, |r| if r.0 < 10 { r.3 } else { r.3 * 9 / 10 }));
    }
    let mut s = state();
    tracing::info!("alley: {:?} in the stash, {:?} in the bag, {:?} packed, {} orders", kept.stash, kept.bag.map(|h| h.n), kept.packed.map(|h| h.n), kept.orders.len());
    crate::shopcargo::hold(None, 0);
    crate::shopcargo::sold();
    s.kept = kept;
    (s.paying, s.said, s.taken, s.ground, s.ground_since) = (None, None, None, None, None);
    s.juan = Juan { photo: s.juan.photo.take(), ..Juan::new() };
    (s.limp, s.skip, s.fallen) = (None, 0, false);
    s.leaving.clear();
    if let Some(a) = s.actor.as_mut() {
        // (Of before the load.)
        a.phase = Phase::Gone;
        a.order.id = 0;
    }
    drop(s);
    crate::shopmap::refresh();
}

/// Whether he is out of the fight: dead, wounded on the ground, or limp for a
/// while. In this game most go down without dying: the owner's robber lay
/// there with 10 of his 150 health, neither dead nor incapacitated nor limp,
/// and kept the pills twice (2026-12-24). A fifth of it or less is down.
pub(super) fn beaten(dead: bool, down: bool, health: i32, limp_ms: u64) -> bool {
    dead || down || health <= 0 || limp_ms >= LIMP_MS
}

/// On the ground, wounded or knocked out (the title's life states 3 and 4;
/// dead is 5 and 6). _IS_PED_INCAPACITATED, asked before, reads a flag that
/// says neither: a robber he had looted was "away" with 50 of 150 health
/// (2026-12-28).
///
/// # Safety
/// As `call`; `e` exists.
pub(super) unsafe fn floored(image: usize, e: Entity) -> bool {
    // SAFETY: by contract.
    [DOWNED, KNOCKED_OUT].iter().any(|&n| image + n != 0 && unsafe { call(image + n, &e)[0] } & 0xff != 0)
}

/// He walked away from a robber who was hurt that badly: then he had won, and
/// what was taken is his again.
fn won(alive: bool, health: i32, whole: i32) -> bool {
    alive && health * 3 <= whole
}

pub(super) fn spent(health: i32, whole: i32) -> bool {
    health * 5 <= whole
}

pub(crate) fn is_mod_actor(ped: Entity) -> bool {
    STATE.try_lock().map_or(true, |s| s.actor.as_ref().is_some_and(|a| a.entity == ped) || s.leaving.iter().any(|l| l.0 == ped))
}

pub(crate) fn is_marker(key: u32) -> bool {
    key == BLIP
}

/// The buyer on the map: over his head, wherever he goes, as the skull of the
/// hitman jobs (the owner, 2026-12-28); till he is there, his place. None right
/// by him.
pub(crate) fn marker() -> Option<Marker> {
    let mut s = state();
    let o = s.kept.going()?;
    let him = s.actor.as_ref().filter(|a| a.order.id == o.id && a.entity != [0; 2]).map(|a| [a.at[0], a.at[1], a.at[2]]);
    s.beside = him.is_some_and(|h| (h[0] - s.pos[0]).hypot(h[1] - s.pos[1]) < if s.beside { ICON_ON } else { ICON_OFF });
    if s.beside {
        return None;
    }
    let at = match him {
        Some(h) => [h[0], h[1], h[2] + OVER_HEAD],
        None => {
            let p = points(&o)[0];
            s.ground.map_or([p[0], p[1], spot(o.spot).z], |g| [g[0], g[1], g[2]])
        }
    };
    at.iter().all(|v| v.is_finite()).then(|| Marker::new(Want { key: BLIP, at, sprite: SPRITE, label: 0 }, BUYER, Status::Destination))
}

/// Where that is to be in this frame, once he is there.
///
/// # Safety
/// As `call`, on a script thread.
pub(crate) unsafe fn over_him(image: usize) -> Option<Pos> {
    let e = {
        let s = STATE.try_lock().ok()?;
        // (Not over the one before, who walks off.)
        let id = s.kept.going()?.id;
        s.actor.as_ref().filter(|a| a.order.id == id && a.entity != [0; 2]).map(|a| a.entity)?
    };
    // SAFETY: by contract.
    let at = unsafe {
        if call(image + DOES_EXIST, &e)[0] & 0xff == 0 {
            return None;
        }
        unplace(&call(image + GET_COORDS, &[e[0], e[1], 1]))
    };
    at.iter().all(|v| v.is_finite()).then(|| [at[0], at[1], at[2] + OVER_HEAD])
}

/// The points of the order's place: the one the buyer is promised at (the
/// map shows it from the start: the icon jumped when another was taken near
/// it, the owner, 2026-12-23), then the others, nearest to it first.
fn points(o: &Order) -> Vec<[f32; 2]> {
    let mut all = spot(o.spot).at.to_vec();
    let first = all[o.seed as usize % all.len()];
    let far = |p: &[f32; 2]| (p[0] - first[0]).hypot(p[1] - first[1]);
    all.sort_by(|a, b| far(a).total_cmp(&far(b)));
    all
}

/// Which of the trap house's places a buyer takes, with him at `me`: the first
/// of the order's that is not right beside him, else the farthest.
fn house_place(o: &Order, me: Pos) -> [f32; 3] {
    let away = |p: &[f32; 3]| (p[0] - me[0]).hypot(p[1] - me[1]);
    let from = o.seed as usize % HOUSE_AT.len();
    let mut all = HOUSE_AT;
    all.rotate_left(from);
    all.iter().copied().find(|p| away(p) >= HOUSE_CLEAR).unwrap_or_else(|| all.iter().copied().max_by(|a, b| away(a).total_cmp(&away(b))).unwrap_or(all[0]))
}

fn pick<T: Copy>(all: &[T], seed: u32) -> T {
    all[seed as usize % all.len()]
}

/// What the street calls each of `DRUGS` (the owner's word, 2026-12-28).
const STREET: [&[&str]; N] = [
    &["that loud", "that gas", "that za", "some bud"],
    &["that purp", "that purple", "that grape"],
    &["them caps", "them boomers", "them shrooms"],
    &["percs", "bars", "xans"],
    &["lucy", "that sid", "acid"],
    &["that molly", "that thizz", "them party rocks"],
    &["that ice", "that glass", "them shards"],
    &["that snow", "that blow", "that white", "that yay"],
    &["that hard", "them rocks"],
    &["that ice", "that glass", "them shards", "that crystal", "that tina"],
    &["that acid", "lucy", "that sid", "them trips"],
];

/// How much of it, as the street says it.
fn street(o: &Order) -> String {
    if let Some(r) = rock(o.n).filter(|_| o.drug == CRACK) {
        // ("a 20 piece", and now and then what of.)
        return if o.seed / 7 % 3 == 0 { format!("{} of {}", r.2, pick(STREET[CRACK], o.seed / 21)) } else { r.2.into() };
    }
    let name = pick(STREET[o.drug], o.seed / 7);
    match DRUGS[o.drug].unit {
        " pills" => format!("{} {name}", o.n),
        " sheets" => format!("{} of {name}", amount(o.drug, o.n)),
        unit => format!("{}{unit} of {name}", o.n),
    }
}

/// What he wrote. Some of the bad ones give themselves away, some do not; and
/// some honest ones sound odd.
fn said(o: &Order) -> [String; 2] {
    let odd = o.seed % 10 < 6;
    let hello = match o.kind {
        COP if odd => pick(&["hello. i would like to purchase some drugs", "is this the drug seller? asking for myself, a drug user", "how much can you bring in total. like the most ever", "greetings fellow drug person", "hi. are you selling the illegal kind"], o.seed / 10),
        ROBBER if odd => pick(&["you roll alone right? just asking", "come by yourself. im shy", "what kind of car you got. so i can spot you", "aint nobody with you right", "how much you usually ride with. just curious"], o.seed / 10),
        _ if o.seed % 3 == 0 && respect::percent() >= 65 => pick(&["boss. its an honor fr", "everybody says you the one to see", "didnt think youd answer big man", "heard you run the whole city now", "yo my whole block respects you"], o.seed / 10),
        _ if o.seed % 3 == 0 && respect::percent() >= 25 => pick(&["people talk about you. good things", "heard you dont play around", "my cousin swears by you", "your name keeps coming up", "they said text you first"], o.seed / 10),
        _ => pick(&[
            "hey whats up yo", "yo you the one selling on the alley?", "got your number off the alley", "hey my buddy said youre legit", "you around?", "is this still the number",
            "dont ask how i got this number", "yo whats good", "ayo you up", "wassup big dawg", "whats the word", "yo its me from the thing", "you still got that work?", "say bro",
        ], o.seed / 10),
    };
    // (A cop who gives himself away talks by the book.)
    let what = if o.kind == COP && odd { some(o.drug, o.n) } else { street(o) };
    if o.spot == HOUSE {
        // (He comes to the trap house: nothing is brought to him.)
        let ask = match o.seed / 1_000 % 8 {
            0 => format!("need {what}. can i pull up"),
            1 => format!("lemme get {what}. im round the corner"),
            2 => format!("im by the casita. {what}"),
            3 => format!("you cooking? need {what}"),
            4 => format!("i need {what} asap. i can walk over"),
            5 => format!("lemme hold {what}. money in hand"),
            6 => format!("you got {what}? ill come to you"),
            _ => format!("tryna get {what}. dont short me"),
        };
        return [hello.into(), ask];
    }
    let ask = match o.seed / 1_000 % 10 {
        0 => format!("need {what}. i got cash"),
        1 => format!("lemme get {what}"),
        2 => format!("{what}. can you bring it to me"),
        3 => format!("looking for {what}. ill be outside"),
        4 => format!("i need {what} asap"),
        5 => format!("tryna cop {what}. no games"),
        6 => format!("lemme hold {what}. money in hand"),
        7 => format!("you got {what}? im ready now"),
        8 => format!("slide thru with {what}"),
        _ => format!("run me {what}. dont short me"),
    };
    [hello.into(), ask]
}

fn coming(o: &Order) -> String {
    if o.spot == HOUSE {
        return pick(&["bet. im outside", "say less. im out front", "ok im by the door", "cool. come out"], o.seed / 7).into();
    }
    pick(&["bet. hurry up its hot out here", "ok im standing right here", "cool. dont be weird about it", "say less"], o.seed / 7).into()
}

/// What a buyer `far` metres off pays on top, in percent: up to a quarter.
fn bonus(far: f32) -> u32 {
    ((far - 400.0) / 80.0).clamp(0.0, 25.0) as u32
}

/// How far that is, as the map's own marks say it. In steps a walk does not
/// change all the time (each change draws the page anew).
pub(super) fn away(metres: f32) -> String {
    let feet = metres * 3.28084;
    if feet < 1_000.0 { format!("{} ft", (feet / 50.0).round().max(1.0) as u32 * 50) } else { format!("{:.1} mi", feet / 5_280.0) }
}

/// Where the buyer beside him stands, for the line's place (shophud.rs).
static BESIDE: Mutex<Option<(Pos, Entity)>> = Mutex::new(None);

pub(crate) fn beside() -> Option<Pos> {
    BESIDE.lock().unwrap_or_else(|e| e.into_inner()).map(|b| b.0)
}

/// The buyer himself, for the title's prompt on him.
pub(crate) fn buyer() -> Option<Entity> {
    BESIDE.lock().unwrap_or_else(|e| e.into_inner()).map(|b| b.1)
}

impl State {
    fn roll(&mut self, n: u32) -> u32 {
        self.dice ^= self.dice << 13;
        self.dice ^= self.dice >> 17;
        self.dice ^= self.dice << 5;
        self.dice = self.dice.max(1);
        self.dice % n.max(1)
    }

    fn tell(&mut self, now: u64, text: impl Into<String>) {
        let text = text.into();
        menu::status(text.clone());
        self.said = Some((text, now + 5_500));
    }

    /// A new one writes, if there is something for him to want.
    fn writes(&mut self, pos: Pos) -> Option<Order> {
        // (What his labs made is sold from the bag, so only while he has it with
        // him; crack at the house's door from the stock.)
        let bag = |i: usize| self.with_bag && self.kept.free_bag(i) >= if i == CRACK { FAR_ROCKS[0].0 } else { least(i) };
        let door = self.house && self.kept.ways() & DOOR != 0 && self.kept.free(CRACK) >= least(CRACK);
        let has: Vec<usize> = (0..N).filter(|&i| self.kept.on(i) && match i {
            CRACK => door || self.kept.ways() & MAP != 0 && bag(i),
            METH | SHEETS => bag(i),
            _ => self.kept.free(i) >= least(i),
        }).collect();
        if has.is_empty() || self.kept.orders.len() >= OPEN {
            return None;
        }
        let drug = has[self.roll(has.len() as u32) as usize];
        if drug == CRACK {
            let door = if door { self.kept.free(CRACK) } else { 0 };
            return self.wants_rock(door, if self.with_bag && self.kept.ways() & MAP != 0 { self.kept.free_bag(CRACK) } else { 0 }, pos);
        }
        let free = if drug < CRACK { self.kept.free(drug) } else { self.kept.free_bag(drug) };
        let can: Vec<u32> = if drug == SHEETS { WANTS_SHEETS } else { WANTS }.into_iter().filter(|&n| n <= free && if drug == SHEETS { n * 28 } else { n } <= respect::most()).collect();
        let n = can[self.roll(can.len() as u32) as usize];
        let (spot, off) = self.somewhere(pos);
        // (A tenth up or down, and more for a long way.)
        let pay = price(drug) * n * (90 + self.roll(21)) / 100 * (100 + bonus(off)) / 100 * bulk(n) / 100 * respect::pays() / 100 / 10 * 10;
        let kind = self.who(pay);
        self.kept.last_id = self.kept.last_id % 1_000_000 + 1;
        let seed = self.roll(1_000_000);
        let o = Order { id: self.kept.last_id, drug, n, pay, spot, kind, seed, until: self.epoch + WAITS * 60, going: false };
        self.kept.orders.push(o);
        Some(o)
    }

    /// One of the nearer places where nobody waits, and how far off it is.
    fn somewhere(&mut self, pos: Pos) -> (usize, f32) {
        let far = |i: &usize| (SPOTS[*i].at[0][0] - pos[0]).hypot(SPOTS[*i].at[0][1] - pos[1]);
        let mut near: Vec<usize> = (0..SPOTS.len()).filter(|i| far(i) > NEAREST && !self.kept.orders.iter().any(|o| o.spot == *i)).collect();
        near.sort_by(|a, b| far(a).total_cmp(&far(b)));
        let some = near.iter().filter(|i| far(i) < FARTHEST).count().clamp(3, 7);
        near.truncate(some);
        let spot = near[self.roll(near.len() as u32) as usize];
        (spot, far(&spot))
    }

    /// Who it is that pays so much.
    fn who(&mut self, pay: u32) -> u8 {
        let [cops, robbers] = respect::bad_ones(risk(pay));
        match self.roll(100) {
            r if r < cops => COP,
            r if r < cops + robbers => ROBBER,
            _ => HONEST,
        }
    }

    /// One who wants crack, of which so much is at the house for its `door` and
    /// so much in the `bag`: he comes to La Casita, or waits somewhere on the map.
    fn wants_rock(&mut self, door: u32, bag: u32, pos: Pos) -> Option<Order> {
        let (door_has, bag_has) = (door >= ROCKS[0].0, bag >= FAR_ROCKS[0].0);
        if !door_has && !bag_has {
            return None;
        }
        let map = bag_has && (!door_has || self.roll(2) == 0);
        let free = if map { bag } else { door };
        let all: &[Rock] = if map { &FAR_ROCKS } else { &ROCKS };
        let can: Vec<_> = all.iter().filter(|r| r.0 <= free).collect();
        let mut at = self.roll(can.iter().map(|r| r.4).sum());
        let (n, dollars) = can.iter().find_map(|r| if at < r.4 { Some((r.0, r.3)) } else { at -= r.4; None }).unwrap_or((all[0].0, all[0].3));
        // (A tenth up or down from a gram on.)
        let mut pay = if n < 10 { dollars } else { dollars * (90 + self.roll(21)) / 100 / 5 * 5 };
        let (spot, kind) = if map {
            let (spot, off) = self.somewhere(pos);
            pay = pay * (100 + bonus(off)) / 100 * respect::pays() / 100 / 10 * 10;
            (spot, self.who(pay))
        } else {
            // At home there is less risk; nobody pulls a gun for less than a teenth.
            (HOUSE, match self.roll(100) {
                0..5 => COP,
                5..12 if n >= 17 => ROBBER,
                _ => HONEST,
            })
        };
        self.kept.last_id = self.kept.last_id % 1_000_000 + 1;
        let seed = self.roll(1_000_000);
        let o = Order { id: self.kept.last_id, drug: CRACK, n, pay, spot, kind, seed, until: self.epoch + WAITS * 60, going: false };
        self.kept.orders.push(o);
        Some(o)
    }

    /// The clock: who gives up, who writes.
    fn clock(&mut self, pos: Pos, now: u64) {
        let epoch = self.epoch;
        // (The title's clock went back: a load of an older save.)
        if self.kept.next > epoch + 24 * 3_600 {
            self.kept.next = 0;
        }
        let busy = self.actor.as_ref().is_some_and(|a| !a.phase.open());
        if let Some(o) = self.kept.going().filter(|o| epoch >= o.until && !busy) {
            self.kept.orders.retain(|x| x.id != o.id);
            self.leave();
            self.tell(now, "You took too long. The buyer left.");
        }
        self.kept.orders.retain(|o| o.going || epoch < o.until);
        if self.kept.next == 0 {
            self.kept.next = epoch + 60 * i64::from(NEXT[0] / 2);
        }
        if epoch >= self.kept.next {
            let gap = NEXT[0] + self.roll(NEXT[1] - NEXT[0]);
            self.kept.next = epoch + 60 * i64::from(gap);
            if let Some(o) = self.writes(pos) {
                if o.spot == HOUSE {
                    self.kept.next = epoch + 60 * i64::from(NEXT_ROCK[0] + self.roll(NEXT_ROCK[1] - NEXT_ROCK[0]));
                }
                tracing::info!("alley: {o:?} at {}", spot(o.spot).area);
                // A bubble as from anybody who texts him (the owner's word,
                // 2026-12-28; before: only the red count on the app).
                let [hello, ask] = said(&o);
                let stop = if hello.ends_with('?') { "" } else { "." };
                crate::shoppopup::text(BUYER, crate::shopcontacts::portrait("buyer"), &format!("{hello}{stop} {ask}"));
            }
        }
    }

    /// Whoever stands there walks off; the place is looked for anew.
    fn leave(&mut self) {
        if let Some(a) = self.actor.as_mut().filter(|a| a.phase.open()) {
            a.phase = Phase::WalkOff;
        }
        (self.ground, self.ground_since) = (None, None);
        crate::shopmap::refresh();
    }

    /// To the buyer himself once he stands there, else to the area's first place.
    fn away(&self, o: &Order) -> String {
        let to = self.actor.as_ref().filter(|a| a.order.id == o.id && a.entity != [0; 2]).map_or(spot(o.spot).at[0], |a| [a.at[0], a.at[1]]);
        away((to[0] - self.pos[0]).hypot(to[1] - self.pos[1]))
    }

    /// What is left of what Juan brought when he still had drugs: to buyers, or north by plane ("be able to fly north
    /// any drug from juan", the owner, 2026-12-29).
    fn cartel_ways(&self, i: usize) -> Vec<alleylist::Way> {
        let (tag, on) = super::flight::word(whole::PLACES + i, Some(self.kept.free(i).min(FLIES_MOST)).filter(|&n| n > 0).map(|n| amount(i, n)));
        let each = super::flight::pays(cargo_worth(i, 100)) / 100;
        vec![alleylist::Way { id: 0, name: "Distribute", what: "You bring it to buyers", each: price(i), on: self.kept.on(i), tag: None },
            alleylist::Way { id: 1, name: "Fly it north", what: "Your plane, from Southpoint", each: each as u32, on, tag: Some(tag) }]
    }

    /// Pressed there: to Southpoint, or back from there. What to say.
    fn sends_north(&mut self, i: usize) -> String {
        use super::flight;
        let w = whole::PLACES + i;
        let lies = flight::waits(w);
        if lies > 0 {
            let n = lies.min(room(i).saturating_sub(self.kept.stash[i]));
            self.kept.stash[i] += n;
            flight::takes_back(n);
            return if n == 0 { "Your stock is full. Fly it instead.".into() } else { format!("{} back in your stock.", some(i, n)) };
        }
        if let Some(why) = flight::refuses() {
            return why.into();
        }
        let n = self.kept.free(i).min(FLIES_MOST);
        if n == 0 {
            return "No stock to fly.".into();
        }
        self.kept.stash[i] -= n;
        flight::puts(w, n, 0);
        format!("{} is at Southpoint Airfield. Put your plane on the runway and load it.", some(i, n))
    }

    /// By plane to a buyer in the north (shopflight.rs).
    fn north(&self, i: usize) -> alleylist::Way {
        let w = MADE.iter().position(|&d| d == i).unwrap_or(0);
        let (tag, on, each) = whole::way_north(w, if i == CRACK { self.kept.free(i) / 10 } else { self.kept.free(i) });
        alleylist::Way { id: alleylist::NORTH, name: "Fly it north", what: "Your plane, from Southpoint", each, on, tag: Some(tag) }
    }

    /// What is left of Juan's.
    fn rest(&self) -> Vec<alleylist::Drug> {
        (0..CRACK).filter(|&i| self.kept.stash[i] > 0 || super::flight::waits(whole::PLACES + i) > 0).map(|i| alleylist::Drug {
            at: i, name: DRUGS[i].name, have: amount(i, self.kept.stash[i]), each: price(i), piece: DRUGS[i].unit != "g", on: self.kept.on(i), ways: self.cartel_ways(i),
        }).collect()
    }

    fn labs(&self) -> Vec<alleylist::Lab> {
        let told = whole::told();
        let photo = |key: u32| Some(crate::shopphone::pictures().join("buildings").join(format!("{key:08x}.png"))).filter(|p| p.is_file());
        (0..cooks::PLACES).map(|w| {
            let (i, t) = (MADE[w], &told[w]);
            // (With what he cooked and left on the bench.)
            let tray = if w == 0 { super::casita::tray() * 10 } else { 0 };
            let stock = if w == 2 { t.stock } else { Heap { n: self.kept.stash[i] + tray, cook: self.kept.cooked[i] } };
            let owned = if w == 0 { self.house } else { t.owned };
            let (supplies, cap) = if w == 0 { (super::trap::supplies(), super::trap::SUPPLY_CAP) } else { (t.supplies, t.cap) };
            let step = [280, 40, 1][w];
            let most = if w == 2 { stock.n } else { self.kept.free(i) + tray }.min(self.kept.fits(i));
            let way = |id, name, what, each, on| alleylist::Way { id, name, what, each, on, tag: None };
            let mut ways = match w {
                0 => vec![way(alleylist::DOOR, "Front door", "They walk up to La Casita", a_gram(&ROCKS), self.kept.ways() & DOOR != 0), way(alleylist::TYRONE, "Raymond", "He sells for you", super::trap::a_gram(), super::trap::deals())],
                1 if !owned => vec![],
                1 => { let (tag, on) = whole::adds(); let mut v = vec![way(alleylist::TYRONE, super::dealer::name(super::dealer::METH), "He sells for you", meth_by_dealer(), super::dealer::deals(super::dealer::METH))]; if on { v.push(alleylist::Way { tag: Some(tag), ..way(alleylist::ADD, "Add to stock", "What you carry or cooked", price(METH), true) }); } v }
                _ if owned => vec![way(alleylist::TYRONE, super::dealer::name(super::dealer::ACID), "He sells for you", acid_by_dealer(), super::dealer::deals(super::dealer::ACID))],
                _ => vec![],
            };
            if owned {
                let north = if w == 2 { let (tag, on, each) = whole::way_north(2, stock.n); alleylist::Way { tag: Some(tag), ..way(alleylist::NORTH, "Fly it north", "Your plane, from Southpoint", each, on) } } else { self.north(i) };
                ways.push(north);
            }
            let key = [super::trap::KEY, crate::shopempire::page_key(crate::shopempire::LAB), crate::shopempire::page_key(crate::shopempire::ACID)][w];
            alleylist::Lab {
                acts: vec![],
                note: String::new(),
                key,
                // (Its supplies, and who sells: rows of their own here.)
                skip: if w == 0 { super::trap::on_alley() } else { vec![key | 1] },
                at: w, drug: i,
                name: ["La Casita", "Meth lab", "Acid Lab"][w],
                photo: photo(key),
                owned,
                have: some_of(i, stock.n),
                by_cook: if stock.cook > 0 { amount(i, stock.cook) } else { String::new() },
                hired: t.hired,
                doing: match t.doing {
                    cooks::Doing::Nobody => alleylist::Doing::Nobody,
                    cooks::Doing::Works(m) => alleylist::Doing::Works(m),
                    cooks::Doing::Full => alleylist::Doing::Full,
                    cooks::Doing::Dry => alleylist::Doing::Dry,
                    cooks::Doing::Shut => alleylist::Doing::Shut,
                },
                cut: cooks::cut() as u32,
                supplies, cap,
                coming: if w == 0 { super::trap::coming() } else { 0 },
                batches: supplies / cooks::USES[w],
                loads: if w == 0 { LOADS.iter().map(|l| (l.1, l.2)).collect() } else if t.fill > 0 { vec![((cap - supplies.min(cap)) / cooks::USES[w], t.fill)] } else { vec![] },
                packed: if self.kept.packed[i].n > 0 { amount(i, self.kept.packed[i].n) } else { String::new() },
                steps: amounts(most, step).into_iter().map(|n| (n, amount(i, n))).collect(),
                each: if i == CRACK { a_gram(&FAR_ROCKS) } else { price(i) },
                piece: i == SHEETS,
                ways,
            }
        }).collect()
    }

    fn bag(&self) -> Option<alleylist::Bag> {
        let k = &self.kept;
        k.has_bag().then(|| alleylist::Bag {
            full: ((0..N).map(|i| weight(i, k.bag[i].n)).sum::<u32>() * 100).div_ceil(BAG_ROOM).min(100) as u8,
            place: if super::worn::in_a_car() { alleylist::Place::Car } else if self.with_bag { alleylist::Place::Back } else { alleylist::Place::Away },
            lines: (0..N).filter(|&i| k.bag[i].n > 0).map(|i| alleylist::Drug {
                at: i, name: DRUGS[i].name.split(" (").next().unwrap_or(DRUGS[i].name), have: amount(i, k.bag[i].n), each: if i == CRACK { a_gram(&FAR_ROCKS) } else { price(i) },
                piece: i == SHEETS, on: if i == CRACK { k.ways() & MAP != 0 } else { k.on(i) }, ways: vec![],
            }).collect(),
            street: (0..N).map(|i| street_worth(i, k.bag[i].n)).sum::<i64>().max(0) as u64 / 100 * 100,
            whole: k.whole_worth().max(0) as u64,
            cook: k.bag.iter().any(|h| h.cook > 0),
        })
    }

    fn view(&self) -> View {
        View {
            ready: true,
            labs: self.labs(),
            bag: self.bag(),
            rest: self.rest(),
            orders: self.kept.orders.iter().map(|o| Shown {
                id: o.id, what: some(o.drug, o.n), kind: o.drug, pay: o.pay, area: spot(o.spot).area, away: self.away(o), here: o.spot == HOUSE, going: o.going, said: said(o), coming: coming(o),
            }).collect(),
            deals: self.kept.deals,
            respect: respect::standing(),
            owed: None,
        }
    }

    /// `n` of what a lab made goes in a bag that waits for him.
    fn packs(&mut self, i: usize, n: u32) -> String {
        let n = n.min(self.kept.free(i)).min(self.kept.fits(i));
        if n == 0 {
            return if self.kept.fits(i) == 0 { "Your backpack is full. Sell some of it first.".into() } else { "No stock to pack.".into() };
        }
        let h = self.kept.out(i, n);
        self.packed(i, h)
    }

    /// The words when `h` of it lies packed.
    fn packed(&mut self, i: usize, h: Heap) -> String {
        self.kept.packed[i].add(h);
        let what = some_of(i, h.n);
        tracing::info!("alley: {what} packed ({} by the cook)", h.cook);
        match i {
            CRACK => format!("{what} packed. Hold LT and A on Raymond at La Casita to take the backpack."),
            METH => format!("{what} packed. Hold LT and A on {} at your meth lab to take the backpack.", super::dealer::name(super::dealer::METH)),
            _ => format!("{what} packed. Hold LT and A on {} in the Acid Lab to take the backpack.", super::dealer::name(super::dealer::ACID)),
        }
    }
}

/// "223g of crack", "12 sheets of acid"; never a rock's name.
fn some_of(i: usize, n: u32) -> String {
    format!("{} of {}", amount(i, n), plain(i))
}

/// The amounts to pick from: by `step`, and all of `most` last.
fn amounts(most: u32, step: u32) -> Vec<u32> {
    let mut all: Vec<u32> = (1..=most / step).map(|k| k * step).collect();
    if most > 0 && all.last() != Some(&most) {
        all.push(most);
    }
    all
}

/// Asked for in the app and done before the alley's own state is taken: others
/// ask for it with theirs held.
static PACKS: Mutex<Option<(usize, u32)>> = Mutex::new(None);

/// What lies packed at each lab, for those who can't wait for the alley.
static PACKED: [AtomicU32; cooks::PLACES] = [const { AtomicU32::new(0) }; cooks::PLACES];

/// The bag that waits at lab `w`: what is in it.
pub(crate) fn waits_at(w: usize) -> Option<String> {
    let n = PACKED[w].load(Ordering::Relaxed);
    (n > 0).then(|| some_of(MADE[w], n))
}

/// He takes it: what to tell him.
pub(crate) fn takes_bag(w: usize) -> String {
    let Ok(mut s) = STATE.try_lock() else { return "Try again in a moment.".into() };
    // (Brian's goods may be in it too: one bag for all.)
    if (s.kept.has_bag() || crate::shopcargo::of_a_job()) && (crate::shopcargo::away() || super::worn::in_a_car()) {
        return "Your backpack isn't with you. Get it first. It's marked on the map.".into();
    }
    let h = s.kept.picks_up(MADE[w]);
    PACKED[w].store(0, Ordering::Relaxed);
    if h.n == 0 {
        return "There is nothing packed.".into();
    }
    tracing::info!("alley: he takes the bag at {w}: {h:?}; on him now {:?}", s.kept.bag.map(|h| h.n));
    format!("You have {}. Buyers will text you. If you die with the bag, it's gone.", some_of(MADE[w], h.n))
}

/// He wears a bag with goods: Raymond can have it back.
static WEARS: AtomicBool = AtomicBool::new(false);

pub(crate) fn wears_bag() -> bool {
    WEARS.load(Ordering::Relaxed)
}

/// The bag back to Raymond (the owner, 2027-01-01: "have option to return it to
/// raymond too"), everything to the stock it came from: what to tell him.
pub(crate) fn gives_back(who: &str) -> String {
    let Ok(mut s) = STATE.try_lock() else { return "Try again in a moment.".into() };
    if !s.with_bag {
        return "Your backpack isn't with you.".into();
    }
    let acid = whole::told()[2].owned;
    let gone = s.kept.empties(acid);
    WEARS.store(false, Ordering::Relaxed);
    if gone.is_empty() {
        return format!("{who} can't store that. Sell it first.");
    }
    // (The acid lab keeps its own stock: asked for, done with this one free.)
    if gone.iter().any(|g| g.0 == SHEETS) {
        whole::unpacks();
    }
    tracing::info!("alley: the bag back to {who}: {gone:?}; left in it {:?}", s.kept.bag.map(|h| h.n));
    format!("{} back in your stock.", gone.iter().map(|&(i, n)| some_of(i, n)).collect::<Vec<_>>().join(", "))
}

/// Grams of meth (1) or sheets (2) that his backpack has room for; the last
/// known while the alley is busy.
pub(crate) fn has_room(w: usize) -> u32 {
    static LAST: [AtomicU32; cooks::PLACES] = [const { AtomicU32::new(0) }; cooks::PLACES];
    if let Ok(s) = STATE.try_lock() {
        LAST[w].store(s.kept.fits(MADE[w]), Ordering::Relaxed);
    }
    LAST[w].load(Ordering::Relaxed)
}

/// What lab `w` has made, packed and on his back in one go (he stands there;
/// from the app it waits for him), in the one bag for all he sells. In lots of
/// `each`; `h` keeps what does not go in. The words.
pub(crate) fn packs_here(w: usize, h: &mut Heap, each: u32) -> String {
    let Ok(mut s) = STATE.try_lock() else { return "Try again in a moment.".into() };
    if (s.kept.has_bag() || crate::shopcargo::of_a_job()) && (crate::shopcargo::away() || super::worn::in_a_car()) {
        return "Your backpack isn't with you. Get it first. It's marked on the map.".into();
    }
    let n = s.kept.packs_up(MADE[w], h, each);
    if n == 0 {
        return "Your backpack is full. Sell some of it first.".into();
    }
    tracing::info!("alley: {} packed at the lab, {} left there; on him now {:?}", some_of(MADE[w], n), h.n, s.kept.bag.map(|h| h.n));
    format!("You packed {}. Buyers will text you. If you die with the bag, it's gone.", some_of(MADE[w], n))
}

/// Of La Casita's stock in its crate: the grams no buyer waits for, and those
/// his backpack has room for; the last known while the alley is busy.
pub(crate) fn in_the_crate() -> [u32; 2] {
    static LAST: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];
    if let Ok(s) = STATE.try_lock() {
        LAST[0].store(s.kept.free(CRACK) / 10, Ordering::Relaxed);
        LAST[1].store(s.kept.fits(CRACK) / 10, Ordering::Relaxed);
    }
    [0, 1].map(|i| LAST[i].load(Ordering::Relaxed))
}

/// All of that on his back, as much as goes in: the words.
pub(crate) fn packs_crate() -> String {
    let mut h = {
        let Ok(mut s) = STATE.try_lock() else { return "Try again in a moment.".into() };
        let n = s.kept.free(CRACK);
        s.kept.out(CRACK, n)
    };
    let text = packs_here(0, &mut h, 1);
    state().kept.back(CRACK, h);
    text
}

/// Sheets out of the acid lab's stock (the empire's), packed: the words.
pub(crate) fn packs_sheets(stock: &mut Heap, n: u32) -> String {
    let Ok(mut s) = STATE.try_lock() else { return "Try again in a moment.".into() };
    let n = n.min(s.kept.fits(SHEETS)).min(stock.n);
    if n == 0 {
        return if stock.n == 0 { "No stock to pack.".into() } else { "Your backpack is full. Sell some of it first.".into() };
    }
    s.packed(SHEETS, stock.take(n))
}

/// And back from there.
pub(crate) fn unpacks_sheets() -> Option<Heap> {
    let mut s = STATE.try_lock().ok()?;
    Some(std::mem::take(&mut s.kept.packed[SHEETS]))
}

/// What a cook made, `n` of it, into the stock of crack (0) or meth (1).
pub(crate) fn cooked(w: usize, n: u32) {
    let mut s = state();
    s.kept.back(MADE[w], Heap { n, cook: n });
}

/// Batches there is room for, of crack or meth.
pub(crate) fn batch_room(w: usize) -> u32 {
    let s = state();
    room(MADE[w]).saturating_sub(s.kept.stash[MADE[w]]) / cooks::MAKES[w]
}

/// The bag on his back, its worth, and what became of it: once a look.
///
/// # Safety
/// As `tick`.
unsafe fn carries(image: usize, me: Entity, s: &mut State, now: u64) {
    if let Some(paid) = crate::shopcargo::sold() {
        tracing::info!("alley: the whole bag sold for {paid}: {:?}", s.kept.bag);
        s.kept.bag = Default::default();
        s.kept.deals += 1;
        s.kept.tidy();
    }
    let has = s.kept.has_bag();
    let away = crate::shopcargo::away() || super::worn::in_a_car();
    if has {
        // SAFETY: by contract.
        let down = unsafe { call(image + DEAD_OR_DYING, &[me[0], me[1], 1])[0] & 0xff != 0 || call(image + BUSTED, &[me[0], me[1], 1])[0] & 0xff != 0 };
        if down && !away && !s.fallen {
            tracing::info!("alley: he went down with the bag: {:?} gone", s.kept.bag);
            s.kept.bag = Default::default();
            s.kept.tidy();
            menu::status("You lost your backpack and everything in it.");
            respect::loses();
        }
        s.fallen = down;
    }
    let has = s.kept.has_bag();
    s.with_bag = has && !away;
    WEARS.store(s.with_bag, Ordering::Relaxed);
    let full = ((0..N).map(|i| weight(i, s.kept.bag[i].n)).sum::<u32>()).max(1);
    let worth = s.kept.whole_worth();
    crate::shopcargo::hold(has.then(|| crate::shopcargo::Load { worth, full: worth * i64::from(BAG_ROOM) / i64::from(full) }), now);
    for (w, n) in PACKED.iter().enumerate() {
        n.store(s.kept.packed[MADE[w]].n, Ordering::Relaxed);
    }
}

/// # Safety
/// On the hook's script thread, `original` the handler that gives his ped.
pub(crate) unsafe fn tick(image: usize, original: usize) {
    let now = crate::shop::now_ms();
    let packs = PACKS.try_lock().ok().and_then(|mut p| p.take());
    // (What he cooked and left on the bench is his to sell too.)
    if packs.is_some_and(|p| p.0 == CRACK) {
        super::casita::clears_tray();
    }
    let Ok(mut g) = STATE.try_lock() else {
        if let Some(p) = packs {
            *PACKS.lock().unwrap_or_else(|e| e.into_inner()) = Some(p);
        }
        return;
    };
    let s = &mut *g;
    if let Some((i, n)) = packs {
        menu::status(s.packs(i, n));
    }
    if now < s.next || !modsave::ready() {
        return;
    }
    s.next = now + 100;
    // SAFETY: by contract, throughout.
    unsafe {
        let epoch = crate::shopclock::epoch(image);
        if epoch <= 0 || crate::shopclock::standing() {
            return;
        }
        s.epoch = epoch;
        s.dice ^= now as u32;
        if s.generation != modsave::generation() {
            s.generation = modsave::generation();
            s.paying = None;
        }
        let me = call(original, &[]);
        let me = [me[0], me[1]];
        if me == [0; 2] {
            return;
        }
        let inventory = call(image + crate::shop::INVENTORY_ID_FROM_PED, &me)[0] as u32;
        let pos = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
        s.pos = pos;
        s.house = super::trap::owned();
        carries(image, me, s, now);
        s.clock(pos, now);
        asked(image, s);
        orders(image, inventory, s, now);
        deal(image, me, s, pos, now);
        if now >= s.page {
            s.page = now + 300;
            alleylist::publish(s.view());
        }
    }
}

/// What he pressed in the app.
///
/// # Safety
/// As `tick`.
unsafe fn asked(image: usize, s: &mut State) {
    match alleylist::take_ask() {
        None => {}
        Some(Press::Switch(CRACK)) => s.kept.flip(MAP),
        Some(Press::Switch(i)) if i < N => {
            s.kept.on ^= 1 << i;
            s.kept.tidy();
        }
        Some(Press::Switch(_)) => {}
        Some(Press::Supplies(0, p)) if s.house && p < LOADS.len() => {
            if s.paying.is_some() || s.juan.wants.is_some() {
                menu::status("Juan is busy with your last order. Try again in a moment.");
            } else {
                (s.juan.drug, s.juan.wants) = (None, Some((HOUSE_SUPPLIES, p)));
            }
        }
        Some(Press::Supplies(w, _)) if (1..cooks::PLACES).contains(&w) => whole::buys(w),
        Some(Press::Cook(w)) if w < cooks::PLACES => whole::hires(w),
        Some(Press::Pack(2, n)) => whole::packs(n),
        Some(Press::Pack(w, n)) if w < 2 => *PACKS.lock().unwrap_or_else(|e| e.into_inner()) = Some((MADE[w], n)),
        Some(Press::Unpack(2)) => whole::unpacks(),
        Some(Press::Unpack(w)) if w < 2 => {
            let h = std::mem::take(&mut s.kept.packed[MADE[w]]);
            s.kept.back(MADE[w], h);
            menu::status(format!("{} back in your stock.", some_of(MADE[w], h.n)));
        }
        Some(Press::Supplies(..) | Press::Cook(_) | Press::Pack(..) | Press::Unpack(_) | Press::Place(_)) => {}
        // SAFETY: by contract.
        Some(Press::Whole) => unsafe { crate::shop::waypoint::mark_at(image, crate::shopempire::nearest_buyer(s.pos)) },
        // (Tyrone's own state isn't asked for under this one: he looks.)
        Some(Press::Lab(0, alleylist::TYRONE)) if s.house => super::trap::flip(),
        Some(Press::Lab(1, alleylist::TYRONE)) => super::dealer::flip(super::dealer::METH),
        Some(Press::Lab(2, alleylist::TYRONE)) => super::dealer::flip(super::dealer::ACID),
        Some(Press::Lab(0, alleylist::DOOR)) if s.house => s.kept.flip(DOOR),
        // (Only asked for: it is done with this state free again.)
        Some(Press::Lab(1, alleylist::ADD)) => whole::add(),
        Some(Press::Lab(w, alleylist::NORTH)) if w < cooks::PLACES => whole::asked_north(w),
        Some(Press::Lab(..)) => {}
        Some(Press::Way(i, 0)) if i < CRACK => {
            s.kept.on ^= 1 << i;
            s.kept.tidy();
        }
        Some(Press::Way(i, 1)) if i < CRACK => menu::status(s.sends_north(i)),
        Some(Press::Way(..)) => {}
        Some(Press::Order(id, what)) => {
            let Some(at) = s.kept.orders.iter().position(|o| o.id == id) else {
                menu::status("They found somebody else.");
                return;
            };
            match what {
                Ask::Go if s.kept.going().is_some_and(|o| o.id != id) => menu::status("Finish the other deal first."),
                Ask::Go => {
                    s.kept.orders[at].going = true;
                    s.kept.orders[at].until = s.epoch + STAYS * 60;
                    (s.ground, s.ground_since) = (None, None);
                    let area = spot(s.kept.orders[at].spot).area;
                    tracing::info!("alley: on his way to {:?}", s.kept.orders[at]);
                    menu::status(if s.kept.orders[at].spot == HOUSE { "The buyer is coming to La Casita's front door.".into() } else { format!("The buyer is marked on your map: {area}.") });
                    crate::shopmap::refresh();
                }
                Ask::Drop => {
                    let o = s.kept.orders.remove(at);
                    if o.going {
                        s.leave();
                    }
                }
            }
        }
    }
}

/// The package he asked Juan for: paid from his bank, then on its way.
///
/// # Safety
/// As `tick`.
unsafe fn orders(image: usize, inventory: u32, s: &mut State, now: u64) {
    if let Some((i, p, ticket)) = s.paying {
        let Some(o) = shopmoney::take(ticket) else { return };
        s.paying = None;
        if o.charged() {
            bought(s, i, p, now);
        } else {
            tracing::info!("alley: Juan was not paid: {}", o.why());
            refused(s, now);
        }
        return;
    }
    let Some((i, p)) = s.juan.wants else { return };
    let price = LOADS[p].2;
    if super::trap::supplies() + super::trap::coming() + LOADS[p].1 > super::trap::SUPPLY_CAP {
        (s.juan.wants, s.juan.drug) = (None, None);
        s.juan.soon(now, 900, format!("too much for that little house. {} batches is the most. use what you got", super::trap::SUPPLY_CAP));
    } else if menu::free() {
        bought(s, i, p, now);
    } else if shopmoney::idle() {
        // SAFETY: by contract.
        match unsafe { shopmoney::start(image, inventory, Money::Charge(price), "Juan") } {
            // (Mostly over at once: then what he paid for is his before anything
            // is saved.)
            Ok(t) => match shopmoney::take(t) {
                Some(o) if o.charged() => bought(s, i, p, now),
                Some(o) => {
                    tracing::info!("alley: Juan was not paid: {}", o.why());
                    refused(s, now);
                }
                None => s.paying = Some((i, p, t)),
            },
            Err(why) => {
                tracing::info!("alley: Juan was not paid: {why}");
                refused(s, now);
            }
        }
    }
}

/// So many of `n` bags of `each` as `room` has a place for.
fn fits(room: u32, n: u32, each: u32) -> u32 {
    n.min(room / each.max(1))
}

/// `n` bags of `each` grams of crack into the stock, as many as there is room
/// for: how many; none if the stock is busy just now.
pub(crate) fn takes_crack(n: u32, each: u32) -> Option<u32> {
    let mut s = STATE.try_lock().ok()?;
    let bags = fits(room(CRACK).saturating_sub(s.kept.stash[CRACK]) / 10, n, each);
    let n = bags * each;
    s.kept.back(CRACK, Heap { n: n * 10, cook: 0 });
    tracing::info!("alley: {n}g of crack from La Casita, {} now", amount(CRACK, s.kept.stash[CRACK]));
    Some(bags)
}

/// Package `p` of supplies for La Casita, asked for on its page: paid and
/// brought as if he had texted Juan. False if Juan has an order in hand, or is
/// busy just now.
pub(super) fn orders_supplies(p: usize) -> bool {
    let Ok(mut s) = STATE.try_lock() else { return false };
    if s.paying.is_some() || s.juan.wants.is_some() {
        return false;
    }
    s.juan.wants = Some((HOUSE_SUPPLIES, p));
    true
}

/// `n` bags of `each` grams of meth into the stock, as many as there is room
/// for: how many, and whether it is for sale now; none if the stock is busy
/// just now. The first of it from the stove (`fresh`) is listed at once: that
/// is what it is for.
pub(crate) fn takes_meth(n: u32, each: u32, fresh: bool) -> Option<(u32, bool)> {
    let mut s = STATE.try_lock().ok()?;
    let bags = fits(METH_ROOM.saturating_sub(s.kept.stash[METH]), n, each);
    let n = bags * each;
    if fresh && n > 0 && s.kept.stash[METH] == 0 {
        s.kept.on |= 1 << METH;
    }
    s.kept.back(METH, Heap { n, cook: 0 });
    tracing::info!("alley: {n}g of meth from his lab, {}g now", s.kept.stash[METH]);
    Some((bags, s.kept.on(METH)))
}

/// Grams there is room for.
pub(crate) fn meth_room() -> u32 {
    METH_ROOM.saturating_sub(state().kept.stash[METH])
}

pub(crate) fn meth_grams() -> u32 {
    state().kept.stash[METH]
}

pub(crate) fn meth_worth() -> i64 {
    i64::from(meth_grams()) * i64::from(price(METH))
}

/// What of it is not promised to a buyer, in whole grams; all there is.
pub(crate) fn crack_free() -> u32 {
    state().kept.free(CRACK) / 10
}

pub(crate) fn crack_grams() -> u32 {
    state().kept.stash[CRACK] / 10
}

/// A gram of it by the man at the lab (shopdealer.rs).
pub(crate) fn meth_by_dealer() -> u32 {
    super::dealer::a_gram(price(METH))
}

pub(crate) fn acid_by_dealer() -> u32 {
    super::dealer::a_gram(price(SHEETS))
}

/// What of the meth no buyer waits for, and `n` grams of it gone wholesale.
pub(crate) fn meth_free() -> u32 {
    state().kept.free(METH)
}

pub(crate) fn sells_meth(n: u32) -> Option<Heap> {
    let mut s = state();
    (s.kept.free(METH) >= n).then(|| s.kept.out(METH, n))
}

/// `n` grams of crack are sold, by Tyrone or up north.
pub(crate) fn sells_crack(n: u32) -> Option<Heap> {
    let mut s = state();
    (s.kept.free(CRACK) >= n * 10).then(|| s.kept.out(CRACK, n * 10))
}

/// Back from the airfield: crack (0) or meth (1), as much as there is room for.
/// In whole lots of `each`.
pub(crate) fn given_back(w: usize, h: Heap, each: u32) -> Option<Heap> {
    let mut s = STATE.try_lock().ok()?;
    let mut h = h;
    let fits = room(MADE[w]).saturating_sub(s.kept.stash[MADE[w]]) / each * each;
    let got = h.take(fits);
    s.kept.back(MADE[w], got);
    Some(got)
}

/// Whether he sells it himself, on Silk Alley.
pub(super) fn crack_listed() -> bool {
    state().kept.on(CRACK)
}

/// He sells crack himself, or no more.
pub(super) fn list_crack(on: bool) {
    let mut s = state();
    if s.kept.on(CRACK) != on {
        s.kept.on ^= 1 << CRACK;
        s.kept.tidy();
    }
}

fn refused(s: &mut State, now: u64) {
    (s.juan.wants, s.juan.drug) = (None, None);
    let t = s.juan.way(&["you dont have the money in the bank. dont waste my time", "no money no product. put money in your bank", "bank says no. come back when it says yes", "i dont do credit. i dont do friends either"]);
    s.juan.soon(now, 900, t);
}

fn bought(s: &mut State, i: usize, p: usize, now: u64) {
    super::trap::ordered(LOADS[p].1);
    tracing::info!("alley: supplies {i} for La Casita from Juan: {}", LOADS[p].0);
    (s.juan.wants, s.juan.drug) = (None, None);
    let t = s.juan.way(&["okay. ill give it to raymond", "ok. raymond gets it in a minute", "okay. im giving it to raymond. tell him open the door this time", "paid. ok. ill bring it to raymond"]);
    s.juan.soon(now, 900, t);
}

/// The line by the one who waits, and the deal.
///
/// # Safety
/// As `tick`.
unsafe fn deal(image: usize, me: Entity, s: &mut State, pos: Pos, now: u64) {
    let pressed = shopprompt::pressed(Source::Alley);
    match s.actor.as_ref().map(|a| (a.phase, a.order)) {
        Some((Phase::Hands { .. }, _)) => {
            *BESIDE.lock().unwrap_or_else(|e| e.into_inner()) = None;
            shopprompt::offer(Source::Alley, None);
            return;
        }
        Some((Phase::Settles, o)) => {
            // SAFETY: by contract.
            unsafe { settle(image, me, s, o, now) };
            return;
        }
        _ => {}
    }
    if s.said.as_ref().is_some_and(|x| now >= x.1) {
        s.said = None;
    }
    // His bag in a car he stands by.
    if s.kept.has_bag() && !crate::shopcargo::of_a_job() && super::worn::at_trunk() {
        let other = super::worn::other_bag();
        let line = if other { "Put your other bag down first, then take the backpack.".into() } else { format!("Hold Y   {}", super::grouper::TAKE_PACK) };
        shopprompt::offer_at(Source::Alley, Some((0.0, line)), super::worn::trunk());
        if pressed && !other {
            tracing::info!("alley: he takes the backpack out of the trunk");
            super::worn::take_out();
        }
        *BESIDE.lock().unwrap_or_else(|e| e.into_inner()) = None;
        return;
    }
    let near = s.actor.as_ref().filter(|a| a.phase.open() && a.fell.is_none() && a.entity != [0; 2]).map(|a| (a.order, (a.at[0] - pos[0]).hypot(a.at[1] - pos[1]), (a.at[2] - pos[2]).abs())).filter(|x| x.1 < TALK && x.2 < 2.5);
    // SAFETY: by contract, throughout.
    let (wanted, riding) = unsafe { (call(image + GET_WANTED, &me)[0] as i32, call(image + IN_ANY_VEHICLE, &[me[0], me[1], 0, 0, 0])[0] & 0xff != 0) };
    *BESIDE.lock().unwrap_or_else(|e| e.into_inner()) = near.and_then(|_| s.actor.as_ref()).map(|a| ([a.at[0], a.at[1], a.at[2]], a.entity));
    let Some((o, d, _)) = near.filter(|x| !riding && s.kept.going().is_some_and(|k| k.id == x.0.id)) else {
        // (Far off: any other line goes first.)
        shopprompt::offer(Source::Alley, s.said.as_ref().map(|x| (40.0, x.0.clone())));
        return;
    };
    let what = some(o.drug, o.n);
    if wanted > 0 {
        shopprompt::offer(Source::Alley, Some((d, "They won't deal with cops around. Lose them first.".into())));
        return;
    }
    let bag = from_bag(o.drug, o.spot);
    if bag && crate::shopcargo::away() {
        shopprompt::offer(Source::Alley, Some((d, "Your bag isn't with you. It is marked on the map.".into())));
        return;
    }
    shopprompt::offer(Source::Alley, Some((d, format!("Hold Y   Sell {what} for {}", money(o.pay.into())))));
    if !pressed {
        return;
    }
    if if bag { s.kept.bag[o.drug].n } else { s.kept.stash[o.drug] } < o.n {
        s.tell(now, format!("You don't have {what} {}.", if bag { "in your bag" } else { "in your stock" }));
        return;
    }
    if let Some(a) = s.actor.as_mut() {
        a.phase = Phase::Hands { at: 0, step: 0 };
    }
}

/// What came of it, once it changed hands.
///
/// # Safety
/// As `tick`.
unsafe fn settle(image: usize, me: Entity, s: &mut State, o: Order, now: u64) {
    let what = some(o.drug, o.n);
    let bag = from_bag(o.drug, o.spot);
    if if bag { s.kept.bag[o.drug].n } else { s.kept.stash[o.drug] } < o.n || !s.kept.orders.iter().any(|x| x.id == o.id) {
        if let Some(a) = s.actor.as_mut() {
            a.phase = Phase::WalkOff;
        }
        return;
    }
    // SAFETY: by contract.
    let wanted = unsafe { call(image + GET_WANTED, &me)[0] as i32 };
    let gone = if bag { s.kept.bag[o.drug].take(o.n) } else { s.kept.out(o.drug, o.n) };
    s.kept.orders.retain(|x| x.id != o.id);
    s.kept.tidy();
    s.kept.deals += 1;
    (s.ground, s.ground_since) = (None, None);
    let after = match o.kind {
        COP => {
            // SAFETY: by contract; the ped's two cells and the level.
            let level = unsafe {
                if wanted < STARS {
                    // (He stands before a cop: they know him.)
                    call(image + SET_WANTED, &[me[0], me[1], STARS as u64]);
                }
                call(image + GET_WANTED, &me)[0] as i32
            };
            tracing::info!("alley: a sting: {what} gone, wanted level {level}");
            s.tell(now, format!("It's a sting, he's a cop! You lost the {}. Run or fight!", plain(o.drug)));
            // He draws on him, as a robber does (the owner, 2026-12-23); what
            // he was handed stays lost, whoever wins.
            Phase::Turn
        }
        ROBBER => {
            tracing::info!("alley: a robber took {what}");
            s.taken = Some((o.drug, gone, bag));
            super::gang::come(super::gang::size(o.pay), o.seed);
            s.tell(now, format!("You're being robbed! Take down the buyer to get your {} back.", plain(o.drug)));
            Phase::Turn
        }
        _ => {
            let cut = gone.cut(o.pay.into());
            let mine = i64::from(o.pay) - cut;
            crate::shopbank::put(mine, "Street deal");
            tracing::info!("alley: {what} sold for {}, {cut} of it the cook's, deal {}", o.pay, s.kept.deals);
            s.tell(now, if cut > 0 { format!("Sold {what}. {} is in your bank, {} went to your cook.", money(mine), money(cut)) } else { format!("Sold {what} for {}. It's in your bank.", money(mine)) });
            Phase::WalkOff
        }
    };
    if let Some(a) = s.actor.as_mut() {
        a.phase = after;
    }
    crate::shopmap::refresh();
}

/// A floor a man can stand on at `p`, near height `z`: its height. Solid and
/// flat, with room about him.
///
/// # Safety
/// As `call`; rays against the map only.
pub(super) unsafe fn stands(image: usize, p: [f32; 2], z: f32) -> Option<f32> {
    // SAFETY: by contract, throughout.
    unsafe {
        let down = |x: f32, y: f32| ray(image, [x, y, z + 3.0], [x, y, z - 5.0], 1).map(|h| h.1[2]);
        let g = down(p[0], p[1])?;
        if ![[0.5, 0.0], [-0.5, 0.0], [0.0, 0.5], [0.0, -0.5]].iter().all(|d| down(p[0] + d[0], p[1] + d[1]).is_some_and(|q| (q - g).abs() < 0.22)) {
            return None;
        }
        // (Nothing within reach at the knee and the chest.)
        for h in [0.55, 1.35] {
            for k in 0..8 {
                let a = k as f32 * std::f32::consts::FRAC_PI_4;
                if ray(image, [p[0], p[1], g + h], [p[0] + a.cos() * 1.1, p[1] + a.sin() * 1.1, g + h], 1).is_some() {
                    return None;
                }
            }
        }
        ray(image, [p[0], p[1], g + 0.3], [p[0], p[1], g + 2.4], 1).is_none().then_some(g)
    }
}

/// Ground outside like that: no building he would be in, and no road.
///
/// # Safety
/// As `call`; rays against the map only.
pub(super) unsafe fn good(image: usize, p: [f32; 2], z: f32, road: bool) -> Option<f32> {
    // SAFETY: by contract, throughout.
    unsafe {
        let g = stands(image, p, z)?;
        let q = place([p[0], p[1], g + 0.5]);
        if call(image + GET_INTERIOR_AT_COORDS, &[q[0], q[1]])[0] as u32 != 0 {
            return None;
        }
        if road && image + ON_ROAD != 0 && call(image + ON_ROAD, &[q[0], q[1], 0, 0])[0] & 0xff != 0 {
            return None;
        }
        // Not in the sea or a pool.
        let top = [20.0, 120.0].into_iter().find_map(|h| crate::shopphotos::water(image, p[0], p[1], h));
        top.is_none_or(|t| t < g + 0.05).then_some(g)
    }
}

/// Ground like that under the open sky: nothing over it, no car park's roof
/// and no tower's drive (the owner, 2026-12-30: "why did the buyer spawn in a
/// garage"). `z` is about its height, `mine` that of the player near it.
///
/// # Safety
/// As `call`; rays against the map only.
pub(super) unsafe fn outside(image: usize, p: [f32; 2], z: f32, mine: f32, road: bool) -> Option<f32> {
    // SAFETY: by contract, throughout.
    unsafe {
        let (low, high) = (z.min(mine), z.max(mine));
        let top = ray(image, [p[0], p[1], high + 80.0], [p[0], p[1], low - 14.0], 1)?.1[2];
        if !level(top, z, mine) {
            return None;
        }
        good(image, p, top, road).filter(|g| (g - top).abs() < 0.3)
    }
}

/// Whether what is seen from above can be the ground there, not a roof.
fn level(top: f32, z: f32, mine: f32) -> bool {
    (top - z).abs() < 4.0 || (top - mine).abs() < 6.0
}

/// The title's own pavement about `far` metres from `c`, seen `turn`: open
/// ground there too.
///
/// # Safety
/// As `outside`.
unsafe fn pavement(image: usize, c: [f32; 2], z: f32, mine: f32, far: f32, turn: f32) -> Option<([f32; 2], f32)> {
    #[repr(align(16))]
    struct Out([u64; 4]);
    if image + SAFE_COORD < 0x1_0000 {
        return None;
    }
    let mut out = Out([0; 4]);
    let ask = place([c[0] + turn.cos() * far, c[1] + turn.sin() * far, mine]);
    // SAFETY: by contract; the out block is ours.
    let at = unsafe {
        if call(image + SAFE_COORD, &[ask[0], ask[1], 1, out.0.as_mut_ptr() as u64, 0])[0] & 0xff == 0 {
            return None;
        }
        unplace(&out.0[..2])
    };
    if !at.iter().all(|v| v.is_finite()) || (at[0] - c[0]).hypot(at[1] - c[1]) > 60.0 {
        return None;
    }
    // SAFETY: by contract.
    unsafe { outside(image, [at[0], at[1]], z, mine, true) }.map(|g| ([at[0], at[1]], g))
}

/// # Safety
/// On the rooms' maker thread.
pub(super) unsafe fn maker_tick(image: usize, maker: super::Maker, me: Entity, props: &mut Vec<Prop>, now: u64) {
    let Ok(mut g) = STATE.try_lock() else { return };
    let s = &mut *g;
    if s.actor.is_none() {
        things::away(props, true, true, now);
    }
    let order = s.kept.going().filter(|_| modsave::ready());
    if !s.leaving.is_empty() && now >= s.swept {
        s.swept = now + 400;
        let pos = s.pos;
        // SAFETY: by contract; only buyers made here.
        s.leaving.retain(|&(e, house)| unsafe {
            if call(image + DOES_EXIST, &e)[0] & 0xff == 0 {
                return false;
            }
            let out = out_of_sight(image, e, house, pos);
            if out {
                taken_away(image, e);
            }
            !out
        });
    }
    // The next one does not wait till the one before is out of sight.
    if let (Some(o), Some(a)) = (order, s.actor.as_ref())
        && makes_way(a.phase, a.order.id == o.id, a.entity != [0; 2], a.bag_till, now, s.leaving.len())
    {
        tracing::info!("alley: the buyer {} walks off, the next one is {}", a.order.id, o.id);
        s.leaving.push((a.entity, a.order.spot == HOUSE));
        s.actor = None;
    }
    if order.is_none() && s.actor.is_none() {
        return;
    }
    // SAFETY: by contract, throughout.
    unsafe {
        let pos = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
        if s.actor.is_some() {
            actor(image, me, s, order, pos, props, now);
            return;
        }
        let Some(o) = order else { return };
        let spot = spot(o.spot);
        let all = points(&o);
        let c = s.ground.map_or(all[0], |g| [g[0], g[1]]);
        if (c[0] - pos[0]).hypot(c[1] - pos[1]) > MAKE_AT {
            s.ground_since = None;
            return;
        }
        // (The ground shows a while after he comes near.)
        let since = *s.ground_since.get_or_insert(now);
        if s.ground.is_none() {
            if now < since + 1_200 || now < s.look {
                return;
            }
            s.look = now + 600;
            if o.spot == HOUSE {
                if (c[0] - pos[0]).hypot(c[1] - pos[1]) > HOUSE_NEAR {
                    return;
                }
                let p = house_place(&o, pos);
                let seen = ray(image, [p[0], p[1], p[2] + 0.9], [p[0], p[1], p[2] - 0.6], 1).map(|h| h.1[2]);
                tracing::info!("alley: a buyer comes to La Casita: {p:?}, ground seen at {seen:?}");
                s.ground = Some(feet([p[0], p[1]], seen.unwrap_or(p[2])));
                crate::shopmap::refresh();
                return;
            }
            let strict = now < since + 9_000;
            // The promised point alone at first: its ground may still load.
            let tried = if now < since + 5_000 { 1 } else { all.len() };
            let mut found = all[..tried].iter().copied().find_map(|p| Some((p, outside(image, p, spot.z, pos[2] - 1.0, strict)?)));
            if found.is_none() && !strict {
                let look = ((now - since) / 600) as f32;
                found = (0..4).find_map(|k| pavement(image, all[0], spot.z, pos[2] - 1.0, 6.0 + look, look + k as f32 * std::f32::consts::FRAC_PI_2));
                if let Some(f) = found {
                    tracing::info!("alley: none of the points of place {} is open: the pavement at {:?}", o.spot, f.0);
                }
            }
            let Some((p, z)) = found else {
                if now > since + 16_000 {
                    // Nobody is put in a wall: the deal is off.
                    tracing::warn!("alley: no open ground in {} (place {})", spot.area, o.spot);
                    s.kept.orders.retain(|x| x.id != o.id);
                    s.leave();
                    s.tell(now, "The buyer didn't show up. You keep your stuff.");
                }
                return;
            };
            tracing::info!("alley: {} (place {}): {p:?} at {z:.2}, after {} ms (roads looked at: {strict})", spot.area, o.spot, now - since);
            // (The height of his feet: with 1 m more he floated, the owner's
            // picture of 2026-12-23.)
            s.ground = Some(feet(p, z));
            crate::shopmap::refresh();
        }
        let Some(mut at) = s.ground else { return };
        // He looks to where the other comes from.
        at[3] = (-(pos[0] - at[0])).atan2(pos[1] - at[1]).to_degrees().rem_euclid(360.0);
        let people = people(o.pay);
        if s.skip > people.len() {
            // Everybody was tried: the deal is off, and the next begins anew.
            tracing::warn!("alley: nobody could be made for order {}", o.id);
            s.skip = 0;
            s.kept.orders.retain(|x| x.id != o.id);
            s.leave();
            s.tell(now, "The buyer didn't show up. You keep your stuff.");
            return;
        }
        if !spawn_allowed(image) {
            return;
        }
        let first = o.seed as usize / 13 + s.skip;
        let Some(model) = (0..people.len()).map(|i| mm3(people[(i + first) % people.len()])).find(|&m| call(image + IS_MODEL_IN_CDIMAGE, &[m])[0] & 0xff != 0) else {
            tracing::warn!("alley: none of the people is in the game");
            s.skip = usize::MAX;
            return;
        };
        // (To the house he comes on foot: the owner, 2026-12-28.)
        let door = [at[0], at[1], at[2]];
        // Never made in his sight (the owner, 23:24 UTC: "will the buyers pop in ?
        // that would make it look bad"): a few places a look, till one is not
        // seen. After long, one far off.
        let mut from = None;
        if o.spot == HOUSE {
            if now < s.look {
                return;
            }
            s.look = now + 250;
            let mut seeks = SEEKS.lock().unwrap_or_else(|e| e.into_inner());
            if seeks.0 != u64::from(o.id) || now > seeks.1 + 5_000 {
                *seeks = (u64::from(o.id), now, now, 0);
            }
            seeks.1 = now;
            let late = now > seeks.2 + OPEN_AFTER_MS;
            from = sets_out(image, o.seed, seeks.3, door, pos, late);
            seeks.3 = seeks.3.wrapping_add(1);
            if from.is_none() && !(now > seeks.2 + 4_000 && super::guards::unseen(image, pos, door)) {
                if seeks.3 == 40 {
                    tracing::info!("alley: no place out of his sight to set out from yet");
                }
                return;
            }
            *seeks = (0, 0, 0, 0);
        }
        if let Some(p) = from {
            let way = (-(door[0] - p[0])).atan2(door[1] - p[1]).to_degrees().rem_euclid(360.0);
            at = [p[0], p[1], p[2], way];
        }
        if let Some((task, holder)) = staff::ask(image, maker, model, at) {
            s.actor = Some(Actor { order: o, task: Some((task, holder, now)), entity: [0; 2], at, phase: Phase::Waits, bag_till: u64::MAX, goes: from.map(|_| door), best: (f32::MAX, now), fell: None });
        }
    }
}

/// Whether the one he is done with makes way for the next (`same`: it is his
/// own order still). His bag is put away first; `bag_till` MAX: he has none.
fn makes_way(phase: Phase, same: bool, made: bool, bag_till: u64, now: u64, leaving: usize) -> bool {
    phase == Phase::Gone && !same && made && (bag_till == u64::MAX || now >= bag_till) && leaving < LEAVING_MOST
}

/// # Safety
/// As `call`; `e` is there.
unsafe fn out_of_sight(image: usize, e: Entity, house: bool, pos: Pos) -> bool {
    // SAFETY: by contract.
    unsafe {
        let q = unplace(&call(image + GET_COORDS, &[e[0], e[1], 1]));
        let far = (q[0] - pos[0]).hypot(q[1] - pos[1]);
        far > 130.0 || far > if house { 25.0 } else { 50.0 } && super::guards::unseen(image, pos, [q[0], q[1], q[2] - 1.0])
    }
}

/// # Safety
/// As `call`; `e` was made here and is there.
unsafe fn taken_away(image: usize, e: Entity) {
    let mut h = e;
    // SAFETY: by contract.
    unsafe {
        call(image + MISSION_ENTITY, &[e[0], e[1], 1, 1]);
        call(image + DELETE_PED, &[h.as_mut_ptr() as u64]);
    }
}

/// Where he is made: `ask` takes the height of his feet, as Skeeter's does.
fn feet(p: [f32; 2], ground: f32) -> [f32; 4] {
    [p[0], p[1], ground, 0.0]
}

/// He stands about.
///
/// # Safety
/// As `call`; `e` is a ped that is there.
unsafe fn waits(image: usize, e: Entity) {
    // SAFETY: by contract.
    unsafe { call(image + staff::SCENARIO_IN_PLACE, &[e[0], e[1], u64::from(crate::shop::joaat(b"dps_stand")), 0, 1, 0, u64::from((-1.0f32).to_bits()), 0]) };
}

/// Two values of four bytes in one cell, the first one low.
fn packed(first: f32, second: u32) -> u64 {
    u64::from(first.to_bits()) | u64::from(second) << 32
}

/// One look at him on his way to the house: what is next.
///
/// # Safety
/// As `maker_tick`; he is there.
unsafe fn walks(image: usize, a: &mut Actor, since: u64, from: [f32; 2], sent: u8, far: f32, now: u64) -> Phase {
    let e = a.entity;
    // SAFETY: by contract, throughout.
    unsafe {
        let q = unplace(&call(image + GET_COORDS, &[e[0], e[1], 1]));
        (a.at[0], a.at[1], a.at[2]) = (q[0], q[1], q[2]);
        let Some(to) = a.goes else { return Phase::Waits };
        let left = (to[0] - q[0]).hypot(to[1] - q[1]);
        let moved = (from[0] - q[0]).hypot(from[1] - q[1]) > 0.8;
        if left < a.best.0 - 1.0 {
            a.best = (left, now);
        }
        let lost = now > a.best.1 + LOST_MS;
        // (Not while he himself is beside him: he may be selling to him.)
        if lost && left > NEAR_DOOR && far > 15.0 {
            tracing::info!("alley: the buyer {} lost his way at {q:.2?}, {left:.1} m from the door; another one comes", a.order.id);
            return Phase::WalkOff;
        }
        if left < ARRIVED || (left <= NEAR_DOOR && (lost || sent > 3 && !moved && now > since + STALLS_MS)) {
            tracing::info!("alley: the buyer {} {} at {q:.2?}, {left:.1} m from the door", a.order.id, if left < ARRIVED { "is there" } else { "gets no farther and waits" });
            call(image + CLEAR_TASKS, &[e[0], e[1], 0, 0]);
            waits(image, e);
            return Phase::Waits;
        }
        let stalls = !moved && now > since + STALLS_MS;
        // First along the pavement, then by any way; stuck far from the door,
        // the one and the other in turn: by any way alone he was led off.
        if sent == 0 || stalls || (sent == 1 && !(LEAVES_PAVEMENT..LED_OFF).contains(&left)) {
            let p = place([to[0], to[1], to[2] + 1.0]);
            let pavement = sent == 0 || left > NEAR_DOOR && sent % 2 == 0;
            if pavement && image + PAVEMENT_TO != 0 {
                tracing::info!("alley: the buyer {} takes the pavement, {left:.1} m from the door", a.order.id);
                call(image + PAVEMENT_TO, &[e[0], e[1], p[0], p[1], packed(1.0, u32::MAX), packed(0.5, 40_000f32.to_bits())]);
            } else {
                tracing::info!("alley: the buyer {} leaves the pavement, {left:.1} m from the door", a.order.id);
                call(image + GO_TO, &[e[0], e[1], p[0], p[1], u64::from(1.0f32.to_bits()), 0, 0, 0, 0, 0]);
            }
            return Phase::Walks { since: now, from: [q[0], q[1]], sent: sent.saturating_add(1) };
        }
        if moved { Phase::Walks { since: now, from: [q[0], q[1]], sent: if left > NEAR_DOOR { sent } else { sent.min(2) } } } else { Phase::Walks { since, from, sent } }
    }
}

/// Where a buyer sets out from on foot to the house's door `to`: a pavement,
/// else any ground to walk on; only out of his sight, unless `open`, and then
/// far off. Every look (`look`) tries one distance. The height is the ground's.
///
/// # Safety
/// As `call`.
unsafe fn sets_out(image: usize, seed: u32, look: u32, to: Pos, me: Pos, open: bool) -> Option<Pos> {
    if image + SAFE_COORD == 0 || image + GO_TO == 0 {
        return None;
    }
    #[repr(align(16))]
    struct Out([u64; 4]);
    {
        {
            let pavement = u64::from(look as usize / STARTS.len() % 2 == 0);
            let far = STARTS[look as usize % STARTS.len()];
            for k in 0..8 {
                let turn = ((k + seed / 7) % 8) as f32 * std::f32::consts::FRAC_PI_4;
                let ask = place([to[0] + turn.cos() * far, to[1] + turn.sin() * far, to[2] + 0.5]);
                let mut out = Out([0; 4]);
                // SAFETY: by contract; the out block is ours.
                let at = unsafe {
                    if call(image + SAFE_COORD, &[ask[0], ask[1], pavement, out.0.as_mut_ptr() as u64, 0])[0] & 0xff == 0 {
                        continue;
                    }
                    unplace(&out.0[..2])
                };
                if !at.iter().all(|v| v.is_finite()) || !fair_start(at, to, me) {
                    continue;
                }
                // SAFETY: by contract; rays against the map only.
                let (ground, hidden) = unsafe {
                    let q = place([at[0], at[1], at[2] + 0.5]);
                    if call(image + GET_INTERIOR_AT_COORDS, &[q[0], q[1]])[0] as u32 != 0 {
                        continue;
                    }
                    let Some(g) = ray(image, [at[0], at[1], at[2] + 1.2], [at[0], at[1], at[2] - 1.5], 1) else { continue };
                    (g.1[2], super::guards::unseen(image, me, [at[0], at[1], g.1[2]]))
                };
                let at = [at[0], at[1], ground];
                if hidden || open && (at[0] - me[0]).hypot(at[1] - me[1]) > OPEN_CLEAR {
                    tracing::info!("alley: he sets out at {at:.2?} (pavement {}), {}", pavement == 1, if hidden { "out of sight" } else { "in the open" });
                    return Some(at);
                }
            }
        }
    }
    None
}

/// Far enough from the door to walk, not next to him, and about as high.
fn fair_start(at: Pos, to: Pos, me: Pos) -> bool {
    (15.0..56.0).contains(&(at[0] - to[0]).hypot(at[1] - to[1])) && (at[0] - me[0]).hypot(at[1] - me[1]) >= START_CLEAR && (at[2] - to[2]).abs() < 4.0
}

/// The one there is: made, waiting, walking off or robbing him.
///
/// # Safety
/// As `maker_tick`.
unsafe fn actor(image: usize, me: Entity, s: &mut State, order: Option<Order>, pos: Pos, props: &mut Vec<Prop>, now: u64) {
    let Some(a) = s.actor.as_mut() else { return };
    // SAFETY: by contract, throughout.
    unsafe {
        let there = |e: Entity| e != [0; 2] && call(image + DOES_EXIST, &e)[0] & 0xff != 0;
        if let Some((task, holder, since)) = a.task {
            let Some(b) = read(task, 0x40) else { return };
            let status = b.get(0x12).copied().unwrap_or(0);
            if !(5..=7).contains(&status) && now < since + 30_000 {
                return;
            }
            let e = [u64_at(&b, 0x28), u64_at(&b, 0x30)];
            let unpin = |h: *mut u64| crate::shoprooms::pins::let_go(image, h);
            let mut h = holder;
            unpin(h.as_mut_ptr());
            a.task = None;
            if !there(e) {
                tracing::warn!("alley: the buyer was not made (status {status})");
                s.actor = None;
                s.skip = s.skip.saturating_add(1);
                return;
            }
            a.entity = e;
            s.skip = 0;
            call(image + MISSION_ENTITY, &[e[0], e[1], 1, 1]);
            // (Radians, as everything of the title's here: in degrees he was
            // turned any way at all, 2026-12-24.)
            call(image + SET_HEADING, &[e[0], e[1], u64::from(a.at[3].to_radians().to_bits())]);
            for (native, v) in [(BLOCK_EVENTS, 1u64), (KEEP_TASK, 1), (INVINCIBLE, 1)] {
                call(image + native, &[e[0], e[1], v]);
            }
            call(image + FLEE_ATTRIBUTES, &[e[0], e[1], 0, 0]);
            if a.goes.is_some() {
                a.phase = Phase::Walks { since: now, from: [a.at[0], a.at[1]], sent: 0 };
            } else {
                waits(image, e);
            }
            let at = unplace(&call(image + GET_COORDS, &[e[0], e[1], 1]));
            let over = at[2] - a.at[2];
            tracing::info!("alley: the buyer stands at {at:.2?} (asked {:.2?}), {over:.2} m over the ground{}", a.at, if (0.8..1.2).contains(&over) { "" } else { ": NOT RIGHT" });
            (a.at[0], a.at[1], a.at[2]) = (at[0], at[1], at[2]);
            return;
        }
        let e = a.entity;
        if !there(e) {
            let (phase, id) = (a.phase, a.order.id);
            tracing::info!("alley: the buyer {id} is not there any more ({phase:?})");
            s.actor = None;
            // (A robber the game took away: what he had comes back.)
            back(s, now);
            return;
        }
        let him = unplace(&call(image + GET_COORDS, &[e[0], e[1], 1]));
        let far = (him[0] - pos[0]).hypot(him[1] - pos[1]);
        let mut cut = false;
        let mine = order.is_some_and(|o| o.id == a.order.id);
        match a.phase {
            // (Made before he is asked for them: that takes a moment.)
            Phase::Waits | Phase::Walks { .. } if mine && far < 12.0 => {
                let (o, unit) = (a.order, DRUGS[a.order.drug].unit);
                let whole = if o.drug == CRACK { o.n / 10 } else { o.n };
                things::ask(image, props, [a.at[0], a.at[1], a.at[2]], things::cash(o.pay), things::bag(unit != "g", whole), now);
            }
            Phase::Turn | Phase::Fights { .. } => things::away(props, true, true, now),
            Phase::WalkOff | Phase::Gone => things::away(props, true, now >= a.bag_till, now),
            _ => {}
        }
        let gone = match a.phase {
            Phase::Waits | Phase::Walks { .. } if !mine => {
                a.phase = Phase::WalkOff;
                false
            }
            // (Hit by a car he flew 12 m, while his prompt stayed where he had
            // stood and the deal there came to nothing: the owner, 2026-12-30.)
            Phase::Waits => {
                let slid = (him[0] - a.at[0]).hypot(him[1] - a.at[1]);
                if slid > KNOCKED || call(image + IS_RAGDOLL, &[e[0], e[1]])[0] & 0xff != 0 {
                    if a.fell.is_none() {
                        tracing::info!("alley: the buyer {} is off his feet at {him:.2?}, {slid:.1} m from his place", a.order.id);
                    }
                    a.fell = Some(now);
                    (a.at[0], a.at[1], a.at[2]) = (him[0], him[1], him[2]);
                } else if a.fell.is_some_and(|t| now >= t + UP_AGAIN_MS) {
                    tracing::info!("alley: the buyer {} waits at {him:.2?} now", a.order.id);
                    call(image + CLEAR_TASKS, &[e[0], e[1], 0, 0]);
                    waits(image, e);
                    a.fell = None;
                }
                far > LEAVE_AT
            }
            Phase::Walks { since, from, sent } => {
                a.phase = walks(image, a, since, from, sent, far, now);
                far > LEAVE_AT
            }
            // (Called off: he left, got in a car or went down.)
            Phase::Hands { .. } if !mine => {
                a.phase = Phase::WalkOff;
                false
            }
            Phase::Hands { .. } if far > 4.0 || call(image + IN_ANY_VEHICLE, &[me[0], me[1], 0, 0, 0])[0] & 0xff != 0 || call(image + DEAD_OR_DYING, &[me[0], me[1], 1])[0] & 0xff != 0 => {
                tracing::info!("alley: he left before the hand-over, {far:.1} m off");
                a.phase = Phase::Waits;
                things::away(props, true, true, now);
                // (He may have stepped up to him: he waits where he is now.)
                call(image + CLEAR_TASKS, &[e[0], e[1], 0, 0]);
                (a.at[0], a.at[1], a.at[2]) = (him[0], him[1], him[2]);
                (a.fell, cut) = (Some(now), true);
                false
            }
            Phase::Hands { at, step } => {
                a.phase = hands(image, me, e, pos, a.order.kind == ROBBER, props, at, step, now);
                if a.phase == Phase::Settles {
                    a.bag_till = now + SHOWN_MS;
                }
                false
            }
            Phase::Settles => false,
            Phase::WalkOff => {
                call(image + INVINCIBLE, &[e[0], e[1], 0]);
                call(image + BLOCK_EVENTS, &[e[0], e[1], 0]);
                call(image + CLEAR_TASKS, &[e[0], e[1], 1, 0]);
                call(image + WANDER, &[e[0], e[1], u64::from(10.0f32.to_bits()), 10]);
                a.phase = Phase::Gone;
                false
            }
            Phase::Turn => {
                call(image + INVINCIBLE, &[e[0], e[1], 0]);
                call(image + CLEAR_TASKS, &[e[0], e[1], 1, 0]);
                call(image + SET_REL, &[e[0], e[1], ENEMY]);
                call(image + REL_BETWEEN, &[5, ENEMY, ALLY]);
                // (Always fights, does not flee.)
                for (what, on) in [(7u64, 1u64), (43, 1), (6, 1), (61, 1)] {
                    call(image + COMBAT_ATTR, &[e[0], e[1], what, on]);
                }
                call(image + ACCURACY, &[e[0], e[1], if a.order.kind == COP { 25 } else { 18 }]);
                call(image + GIVE_LOADOUT, &[e[0], e[1], LOADOUT, LOADOUT_STAGE]);
                call(image + COMBAT_PED, &[e[0], e[1], me[0], me[1], 0, 0, u64::from(u32::MAX), 0]);
                tracing::info!("alley: the buyer {} draws a gun on him ({})", a.order.id, if a.order.kind == COP { "a cop" } else { "a robber" });
                a.phase = Phase::Fights { told: now };
                (s.limp, s.whole) = (None, 1);
                false
            }
            Phase::Fights { told } => {
                let dead = call(image + DEAD_OR_DYING, &[e[0], e[1], 1])[0] & 0xff != 0 || call(image + IS_DEAD, &[e[0], e[1], 0])[0] & 0xff != 0;
                let health = call(image + HEALTH, &[e[0], e[1]])[0] as i32;
                let limp = call(image + IS_RAGDOLL, &[e[0], e[1]])[0] & 0xff != 0;
                s.whole = s.whole.max(health);
                let down = health < s.whole && floored(image, e);
                let limp = limp || spent(health, s.whole);
                s.limp = limp.then(|| s.limp.unwrap_or(now));
                let limp_ms = s.limp.map_or(0, |t| now.saturating_sub(t));
                if beaten(dead, down, health, limp_ms) {
                    tracing::info!("alley: the buyer {} is taken down (dead {dead}, down {down}, health {health} of {}, limp {limp_ms} ms)", a.order.id, s.whole);
                    s.limp = None;
                    a.phase = Phase::Gone;
                    back(s, now);
                    return;
                }
                let alive = call(image + DEAD_OR_DYING, &[me[0], me[1], 1])[0] & 0xff == 0;
                if !alive || far > 140.0 {
                    a.phase = Phase::Gone;
                    if won(alive, health, s.whole) {
                        tracing::info!("alley: he left the robber behind, health {health} of {}", s.whole);
                        back(s, now);
                        return;
                    }
                    if let Some((i, h, _)) = s.taken.take() {
                        tracing::info!("alley: the robber got away with {} (health {health} of {}, limp {limp}, {far:.0} m off)", some(i, h.n), s.whole);
                        s.tell(now, format!("He got away with your {}.", plain(i)));
                    }
                    return;
                }
                if now >= told + 6_000 {
                    call(image + COMBAT_PED, &[e[0], e[1], me[0], me[1], 0, 0, u64::from(u32::MAX), 0]);
                    a.phase = Phase::Fights { told: now };
                }
                false
            }
            // (At the trap house the next one waits for his place: there he is
            // gone sooner. Never while he sees him, unless very far.)
            Phase::Gone => out_of_sight(image, e, a.order.spot == HOUSE, pos),
        };
        if gone {
            taken_away(image, e);
            tracing::info!("alley: the buyer {} is taken away", a.order.id);
            s.actor = None;
        }
        if cut {
            s.tell(now, "The deal was cut short. Walk back up to the buyer.");
        }
    }
}

/// One look at the hand-over: what is next.
///
/// # Safety
/// As `maker_tick`.
#[allow(clippy::too_many_arguments)]
unsafe fn hands(image: usize, me: Entity, e: Entity, pos: Pos, robs: bool, props: &mut [Prop], at: u64, step: u8, now: u64) -> Phase {
    let (give, take) = (crate::shop::joaat(GIVE_DICT), crate::shop::joaat(TAKE_DICT));
    // SAFETY: by contract, throughout; the settings are ours and as long as
    // the title's scripts make them.
    unsafe {
        let has = image + ASK_DICT != 0 && image + HAS_DICT != 0 && image + PLAY_CLIP != 0;
        let plays = |who: Entity, dict: u32| {
            let mut b = Block(clip_block(dict, crate::shop::joaat(HAND_CLIP)));
            call(image + PLAY_CLIP, &[who[0], who[1], b.0.as_mut_ptr() as u64]);
        };
        let q = unplace(&call(image + GET_COORDS, &[e[0], e[1], 1]));
        let v = [q[0] - pos[0], q[1] - pos[1]];
        let apart = v[0].hypot(v[1]);
        let d = things::looks(v);
        let turns = |who: Entity, from: Pos, k: f32| {
            let to = place([from[0] + d[0] * k, from[1] + d[1] * k, from[2]]);
            call(image + TURN_TO, &[who[0], who[1], to[0], to[1], TURN_MS]);
        };
        match step {
            0 => {
                if has {
                    call(image + ASK_DICT, &[u64::from(give)]);
                    call(image + ASK_DICT, &[u64::from(take)]);
                }
                call(image + CLEAR_TASKS, &[e[0], e[1], 0, 0]);
                turns(me, pos, 5.0);
                Phase::Hands { at: now, step: 1 }
            }
            // (Not in the moment his tasks are cleared: that undoes it.)
            1 if now < at + 120 => Phase::Hands { at, step },
            1 => {
                if apart > things::APART + 0.1 {
                    let k = things::APART / apart;
                    let to = place([pos[0] + v[0] * k, pos[1] + v[1] * k, q[2]]);
                    let pace = u64::from(1.0f32.to_bits()) | (STEP_MS << 32);
                    call(image + GO_STRAIGHT, &[e[0], e[1], to[0], to[1], pace, 1, u64::from(40_000.0f32.to_bits()), 0, 0, 0, 0, 0]);
                }
                Phase::Hands { at: now, step: 2 }
            }
            2 if apart > things::APART + 0.1 && now < at + STEP_MS => Phase::Hands { at, step },
            2 => {
                call(image + CLEAR_TASKS, &[e[0], e[1], 0, 0]);
                turns(me, pos, 5.0);
                turns(e, q, -5.0);
                tracing::info!("alley: he stands {apart:.2} m off after {} ms", now - at);
                Phase::Hands { at: now, step: 3 }
            }
            3 if now < at + TURN_MS => Phase::Hands { at, step },
            3 => {
                let ready = has && [give, take].iter().all(|d| call(image + HAS_DICT, &[u64::from(*d)])[0] & 0xff != 0);
                // (Without it the deal goes on all the same.)
                if !ready && has && now < at + 2_500 {
                    return Phase::Hands { at, step };
                }
                if !ready {
                    tracing::warn!("alley: no hand-over: its clip did not load (calls there: {has})");
                    return Phase::Settles;
                }
                tracing::info!("alley: the hand-over, {} ms after they turned", now - at);
                if robs {
                    // (A robber shows no money.)
                    return Phase::Hands { at: now - POCKET_MS, step: 5 };
                }
                plays(e, give);
                plays(me, take);
                things::give(image, props, true, e, now);
                Phase::Hands { at: now, step: 4 }
            }
            4 if now < at + CASH_MS => Phase::Hands { at, step },
            4 => {
                things::give(image, props, true, me, now);
                Phase::Hands { at, step: 5 }
            }
            5 if now < at + POCKET_MS => Phase::Hands { at, step },
            5 => {
                things::away(props, true, false, now);
                plays(me, give);
                plays(e, take);
                things::give(image, props, false, me, now);
                Phase::Hands { at: now, step: 6 }
            }
            6 if now < at + BAG_MS => Phase::Hands { at, step },
            6 => {
                things::give(image, props, false, e, now);
                Phase::Hands { at, step: 7 }
            }
            _ if now < at + HAND_MS => Phase::Hands { at, step },
            _ => {
                // (He is not held by it.)
                call(image + CLEAR_TASKS, &[me[0], me[1], 0, 0]);
                Phase::Settles
            }
        }
    }
}

/// Asks for the two clips of a hand-over (a cop's at a car's window too).
///
/// # Safety
/// As `maker_tick`.
pub(super) unsafe fn hand_clips(image: usize) {
    if image + ASK_DICT != 0 {
        for d in [GIVE_DICT, TAKE_DICT] {
            // SAFETY: by contract.
            unsafe { call(image + ASK_DICT, &[u64::from(crate::shop::joaat(d))]) };
        }
    }
}

/// `who` holds something out, or takes it: whether the clip was there.
///
/// # Safety
/// As `maker_tick`; `who` is there.
pub(super) unsafe fn hand_clip(image: usize, who: Entity, gives: bool) -> bool {
    let dict = crate::shop::joaat(if gives { GIVE_DICT } else { TAKE_DICT });
    // SAFETY: by contract; the settings as in `hands`.
    unsafe {
        if image + HAS_DICT == 0 || image + PLAY_CLIP == 0 || call(image + HAS_DICT, &[u64::from(dict)])[0] & 0xff == 0 {
            return false;
        }
        let mut b = Block(clip_block(dict, crate::shop::joaat(HAND_CLIP)));
        call(image + PLAY_CLIP, &[who[0], who[1], b.0.as_mut_ptr() as u64]);
    }
    true
}

#[repr(align(16))]
struct Block([u8; 0x100]);

/// The settings of one clip, once, as the title's scripts fill them (vicehook's
/// `playClip`): behind 8 bytes of header the dictionary, the clip, 1.0 at 12
/// and 16, the blends at 24 and 28, no end at 32, the flags at 48, -1.0 at 72.
fn clip_block(dict: u32, clip: u32) -> [u8; 0x100] {
    let mut b = [0u8; 0x100];
    let mut put = |at: usize, v: &[u8]| b[8 + at..8 + at + v.len()].copy_from_slice(v);
    put(0, &dict.to_le_bytes());
    put(4, &clip.to_le_bytes());
    put(12, &1.0f32.to_le_bytes());
    put(16, &1.0f32.to_le_bytes());
    put(24, &0.25f32.to_le_bytes());
    put(28, &0.25f32.to_le_bytes());
    put(32, &(-1i32).to_le_bytes());
    put(48, &0u64.to_le_bytes());
    put(56, &1u64.to_le_bytes());
    put(64, &0x8000u64.to_le_bytes());
    put(72, &(-1.0f32).to_le_bytes());
    b
}

/// What a robber took, back in the stash.
fn back(s: &mut State, now: u64) {
    if let Some((i, h, bag)) = s.taken.take() {
        if bag { s.kept.bag[i].add(h) } else { s.kept.back(i, h) }
        tracing::info!("alley: {} back from the robber", some(i, h.n));
        respect::gains(respect::ROBBER_DOWN);
        s.tell(now, format!("You got your {} back.", plain(i)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh() -> State {
        State { kept: Kept::default(), generation: 0, epoch: 1_000_000, next: 0, page: 0, dice: 77, actor: None, leaving: Vec::new(), swept: 0, ground: None, ground_since: None, look: 0, skip: 0, paying: None, said: None, taken: None, with_bag: true, fallen: false, limp: None, whole: 1, pos: [0.0; 3], juan: Juan::new(), house: true, beside: false }
    }

    #[test]
    fn the_next_buyer_does_not_wait_for_the_last_to_be_gone() {
        let way = |phase, same, bag, n| makes_way(phase, same, true, bag, 100, n);
        assert!(way(Phase::Gone, false, 100, 0) && way(Phase::Gone, false, u64::MAX, 3));
        assert!(!way(Phase::Gone, true, 0, 0) && !way(Phase::Gone, false, 101, 0) && !way(Phase::Gone, false, 0, LEAVING_MOST));
        assert!(!way(Phase::Fights { told: 0 }, false, 0, 0) && !way(Phase::WalkOff, false, 0, 0) && !way(Phase::Waits, false, 0, 0));
    }

    #[test]
    fn he_sets_out_some_way_off() {
        let (door, me) = (HOUSE_AT[0], [-2868.0, -3352.0, 7.6]);
        assert!(fair_start([-2900.0, -3336.0, 6.0], door, me));
        // (67 m off he never came: the owner's log, 2026-12-28.)
        assert!(!fair_start([-2877.95, -3274.82, 5.6], [-2878.28, -3342.30, 6.24], me));
        assert!(!fair_start([-2880.0, -3336.0, 6.0], door, me) && !fair_start([-2868.0, -3360.0, 6.0], door, me) && !fair_start([-2900.0, -3336.0, 14.0], door, me));
        assert!(Phase::Waits.open() && Phase::Walks { since: 0, from: [0.0; 2], sent: 0 }.open() && !Phase::Gone.open());
    }

    #[test]
    fn a_buyer_at_the_house_is_not_put_on_top_of_him() {
        for seed in 0..9 {
            let o = Order { id: 1, drug: CRACK, n: 1, pay: 10, spot: HOUSE, kind: HONEST, seed, until: 0, going: true };
            // At each of the places, and inside by the door.
            for me in HOUSE_AT.iter().copied().chain([[-2871.0, -3337.7, 7.4], [-2868.0, -3352.0, 7.6]]) {
                let p = house_place(&o, me);
                assert!((p[0] - me[0]).hypot(p[1] - me[1]) > 3.0, "{me:?} {p:?}");
            }
        }
    }

    #[test]
    fn the_clip_is_asked_as_the_title_does() {
        assert_eq!((crate::shop::joaat(GIVE_DICT), crate::shop::joaat(TAKE_DICT)), (0x8402_ed7d, 0xec14_87e9));
        let b = clip_block(0x1122_3344, 0x5566_7788);
        assert_eq!(&b[..8], &[0; 8]);
        assert_eq!((&b[8..12], &b[12..16]), (&[0x44, 0x33, 0x22, 0x11][..], &[0x88, 0x77, 0x66, 0x55][..]));
        assert_eq!((f32::from_le_bytes(b[20..24].try_into().unwrap()), i32::from_le_bytes(b[40..44].try_into().unwrap())), (1.0, -1));
        assert_eq!((u64::from_le_bytes(b[72..80].try_into().unwrap()), f32::from_le_bytes(b[80..84].try_into().unwrap())), (0x8000, -1.0));
    }

    #[test]
    fn the_street_pays_well_over_the_cartel() {
        for (i, d) in DRUGS.iter().take(CRACK).enumerate() {
            assert!(!DRUGS[..i].iter().any(|x| x.name == d.name));
            assert!(d.street > d.cartel * 2 && d.street < d.cartel * 3, "{}", d.name);
        }
        assert_eq!((some(6, 28).as_str(), some(3, 57).as_str(), some(4, 14).as_str()), ("28g of crystal", "57 pills", "14 tabs of acid"));
    }

    #[test]
    fn what_juan_brings_flies_north_at_a_profit_but_under_the_street() {
        use super::super::flight;
        for i in 0..CRACK {
            let brings = flight::pays(cargo_worth(i, 1_000)) as f64 / 1_000.0;
            // Less than to buyers one by one.
            assert!(brings < f64::from(DRUGS[i].street), "{}: {brings}", DRUGS[i].name);
        }
        assert_eq!((flight::pays(cargo_worth(7, 500)), cargo(3, 500)), (147_000, "500 pills".to_owned()));
    }

    #[test]
    fn what_juan_sold_him_stays_his() {
        let mut s = fresh();
        s.kept.stash[6] = 453;
        let v = s.view();
        assert_eq!((v.rest.len(), v.rest[0].have.as_str(), v.rest[0].ways.len()), (1, "453g", 2));
        assert!(s.writes([0.0; 3]).is_none());
        // (From the stock: no bag for those.)
        (s.kept.on, s.with_bag) = (1 << 6, false);
        assert!(s.writes([0.0; 3]).is_some());
    }

    #[test]
    fn the_bag_goes_back_to_raymond() {
        let mut s = fresh();
        s.kept.bag[CRACK] = Heap { n: 2_000, cook: 500 };
        s.kept.bag[METH] = Heap { n: 40, cook: 0 };
        s.kept.bag[SHEETS] = Heap { n: 6, cook: 2 };
        assert_eq!(s.kept.empties(false), [(CRACK, 2_000), (METH, 40)].into_iter().collect::<Vec<_>>());
        assert_eq!((s.kept.stash[CRACK], s.kept.cooked[CRACK], s.kept.stash[METH], s.kept.bag[SHEETS].n), (2_000, 500, 40, 6));
        assert_eq!(s.kept.empties(true), [(SHEETS, 6)]);
        assert_eq!(s.kept.packed[SHEETS], Heap { n: 6, cook: 2 });
        assert!(!s.kept.has_bag());
    }

    #[test]
    fn the_bag_is_packed_taken_and_sold_from() {
        let mut s = fresh();
        (s.kept.stash[CRACK], s.kept.cooked[CRACK]) = (4_000, 1_000);
        // In the stock it is for nobody on the map.
        s.kept.on = 1 << CRACK;
        s.kept.not = DOOR;
        assert!(s.writes([0.0; 3]).is_none());
        assert!(s.packs(CRACK, 2_000).starts_with("200g of crack packed"));
        assert_eq!((s.kept.stash[CRACK], s.kept.cooked[CRACK], s.kept.packed[CRACK]), (2_000, 500, Heap { n: 2_000, cook: 500 }));
        assert!(s.writes([0.0; 3]).is_none() && !s.kept.has_bag());
        let mut acid = Heap { n: 20, cook: 20 };
        assert_eq!((s.kept.fits(SHEETS), s.kept.fits(METH)), (80, 800));
        {
            // (More of it each time, beside what he has of the others.)
            let was = (s.kept.bag, s.kept.on);
            let mut h = Heap { n: 45, cook: 0 };
            assert_eq!((s.kept.packs_up(METH, &mut h, 10), h.n, s.kept.bag[METH].n - was.0[METH].n, s.kept.on(METH)), (40, 5, 40, true));
            let mut h = Heap { n: 12, cook: 12 };
            assert_eq!((s.kept.packs_up(SHEETS, &mut h, 1), h.n, s.kept.bag[SHEETS].cook - was.0[SHEETS].cook), (12, 0, 12));
            let mut h = Heap { n: 2_000, cook: 0 };
            assert!(s.kept.packs_up(METH, &mut h, 10) > 0 && h.n > 0 && s.kept.packs_up(METH, &mut h, 10) == 0 && s.kept.bag[CRACK].n == was.0[CRACK].n);
            (s.kept.bag, s.kept.on) = was;
        }
        s.packed(SHEETS, acid.take(6));
        s.kept.on = 0;
        s.kept.picks_up(CRACK);
        s.kept.picks_up(SHEETS);
        assert!(s.kept.on(CRACK) && s.kept.on(SHEETS) && s.kept.ways() & MAP != 0);
        // 200 g at $100 and 6 sheets at $770, a quarter of it and all of it the
        // cook's, who has 25 %.
        assert_eq!(s.kept.whole_worth(), 20_000 - 1_250 + 4_620 - 1_155 - 5);
        assert_eq!(Kept::parse(&s.kept.lines()), s.kept);
        let b = s.bag().unwrap();
        assert_eq!((b.full, b.lines.len(), b.lines[1].have.as_str(), b.cook), (26, 2, "6 sheets", true));
        for _ in 0..500 {
            while let Some(o) = s.writes([0.0; 3]) {
                assert!(o.spot != HOUSE && matches!(o.drug, CRACK | SHEETS) && !said(&o)[1].is_empty());
                assert!(o.drug != SHEETS || WANTS_SHEETS.contains(&o.n) && (o.n * 800..o.n * 1_600).contains(&o.pay), "{o:?}");
            }
            assert!((0..N).all(|i| s.kept.promised(i, true) <= s.kept.bag[i].n));
            s.kept.orders.clear();
        }
        // In a car nobody new writes.
        s.with_bag = false;
        assert!(s.writes([0.0; 3]).is_none());
        // (Full, and not a gram more.)
        s.kept.stash[METH] = 1_000;
        assert!(s.packs(METH, 1_000).starts_with("740g of meth"));
        assert_eq!(s.kept.bag_room(), 0);
        assert!(s.packs(METH, 10).contains("full"));
        // Sold whole: those who waited for some of it are gone with it.
        s.with_bag = true;
        while s.writes([0.0; 3]).is_some() {}
        assert!(!s.kept.orders.is_empty());
        s.kept.bag = Default::default();
        s.kept.tidy();
        assert!(s.kept.orders.is_empty());
    }

    #[test]
    fn a_heap_is_shared_out_with_its_cook() {
        let mut h = Heap { n: 100, cook: 40 };
        assert_eq!((h.take(50), h), (Heap { n: 50, cook: 20 }, Heap { n: 50, cook: 20 }));
        assert_eq!((h.cut(1_000), h.take(999), h), (100, Heap { n: 50, cook: 20 }, Heap::NONE));
        assert_eq!(amounts(95, 28), [28, 56, 84, 95]);
        assert!(amounts(0, 28).is_empty());
    }

    #[test]
    fn juan_brings_supplies_to_the_house() {
        let _alone = super::super::trap::ALONE.lock().unwrap_or_else(|e| e.into_inner());
        let mut s = fresh();
        s.juan.clock(0);
        assert_eq!((s.juan.offers(false).len(), s.juan.offers(true).len()), (1, 2));
        assert_eq!(s.juan.offers(true)[0], (A_DRUG + HOUSE_SUPPLIES as u8, "Supplies for La Casita".to_owned()));
        assert!(A_DRUG as usize + HOUSE_SUPPLIES < A_PACK as usize && HOUSE_SUPPLIES >= N);
        s.juan.drug = Some(HOUSE_SUPPLIES);
        assert_eq!(s.juan.replies().len(), LOADS.len() + 1);
        s.juan.sent(A_PACK + 1, 0);
        assert_eq!(s.juan.wants, Some((HOUSE_SUPPLIES, 1)));
        let (stash, before) = (s.kept.stash, super::super::trap::coming());
        bought(&mut s, HOUSE_SUPPLIES, 1, 1_000);
        assert_eq!((s.juan.wants, s.juan.drug, s.kept.stash, super::super::trap::coming()), (None, None, stash, before + 5));
        s.juan.clock(3_000);
        assert!(s.juan.log.last().is_some_and(|l| l.1.contains("raymond")));
        super::super::trap::unordered(5);
    }

    #[test]
    fn juan_has_only_supplies_now() {
        let mut s = fresh();
        s.juan.clock(0);
        assert_eq!((s.juan.unread, s.juan.log.len()), (0, 2));
        s.juan.sent(ASK_DRUGS, 0);
        s.juan.clock(1_000);
        assert_eq!((s.juan.drug, s.juan.wants, s.juan.log.len(), s.juan.unread), (None, None, 4, 1));
        // (The house is his: asked there; without it only the first.)
        let all = s.juan.replies();
        s.juan.sent(all[0].0, 1_000);
        if s.juan.drug.is_some() {
            s.juan.sent(OTHER, 1_500);
            assert_eq!(s.juan.drug, None);
        }
        refused(&mut s, 9_000);
        s.juan.clock(12_000);
        assert!(s.juan.log.len() <= LOG && s.juan.log.last().is_some_and(|l| l.1.contains("money") || l.1.contains("credit")));
    }

    #[test]
    fn spots_are_apart_and_have_ways_out() {
        for (i, s) in SPOTS.iter().enumerate() {
            assert!((3..=7).contains(&s.at.len()) && (0.5..80.0).contains(&s.z), "{i}");
            // One place's points are about the same place.
            assert!(s.at.iter().all(|p| (p[0] - s.at[0][0]).hypot(p[1] - s.at[0][1]) < 115.0), "{i}");
            for t in &SPOTS[..i] {
                assert!((t.at[0][0] - s.at[0][0]).hypot(t.at[0][1] - s.at[0][1]) > 250.0, "{i}");
            }
        }
        // Every one is made with his feet on the ground that was found.
        for p in SPOTS.iter().flat_map(|s| s.at) {
            assert_eq!(feet(*p, 3.62), [p[0], p[1], 3.62, 0.0]);
        }
        // The icon starts at the point that is tried first, and every point of
        // the place is there once.
        for seed in 0..40 {
            for (spot, s) in SPOTS.iter().enumerate() {
                let o = Order { id: 1, drug: 0, n: 1, pay: 1, spot, kind: 0, seed, until: 0, going: true };
                let all = points(&o);
                assert_eq!((all[0], all.len()), (s.at[seed as usize % s.at.len()], s.at.len()));
                assert!(s.at.iter().all(|p| all.contains(p)));
            }
        }
        // Not on top of the garage in Key Lento.
        assert!(SPOTS.iter().flat_map(|s| s.at).all(|p| (p[0] + 2327.05).hypot(p[1] + 5701.24) > 12.0));
    }

    /// (The owner, 2026-12-30: "why did the buyer spawn in a garage and some
    /// buyers spawn in the prison parking lot".)
    #[test]
    fn nobody_waits_at_the_prison_or_under_a_tower() {
        for (x, y, clear) in [(-2835.0, -2838.0, 420.0), (0.0, -1000.0, 150.0), (-5056.0, 1830.0, 500.0)] {
            assert!(SPOTS.iter().flat_map(|s| s.at).all(|p| (p[0] - x).hypot(p[1] - y) > clear), "{x} {y}");
        }
        assert!(level(5.0, 5.3, 40.0) && level(24.0, 11.0, 21.0) && !level(14.0, 5.0, 6.0) && !level(f32::NAN, 5.0, 5.0));
    }

    #[test]
    fn big_money_does_not_look_like_a_hobo() {
        assert_eq!([people(570), people(4_340), people(8_830)], [SKETCHY, REGULAR, WEALTHY]);
        assert!(REGULAR.iter().chain(WEALTHY).all(|m| !m.contains("_low_")));
        assert_eq!([14, 57, 84, 113].map(bulk), [100, 100, 95, 90]);
        // Bags: as many as there is room for.
        assert_eq!((fits(300, 12, 28), fits(300, 3, 28), fits(27, 3, 28), fits(0, 3, 28)), (10, 3, 0, 0));
        assert_eq!([570, 4_340, 8_830, 20_000].map(risk), [7, 12, 16, 20]);
    }

    #[test]
    fn buyers_talk_street_and_a_careless_cop_does_not() {
        let o = Order { id: 1, drug: 7, n: 28, pay: 1, spot: 0, kind: HONEST, seed: 0, until: 0, going: false };
        assert_eq!(said(&o), ["hey whats up yo", "need 28g of that snow. i got cash"]);
        assert_eq!(said(&Order { kind: COP, ..o })[1], "need 28g of cocaine. i got cash");
        assert_eq!(street(&Order { drug: 3, n: 57, ..o }), "57 percs");
        assert_eq!(street(&Order { drug: 4, n: 14, ..o }), "14 tabs of lucy");
    }

    #[test]
    fn orders_ask_for_what_there_is() {
        let mut s = fresh();
        assert!(s.writes([0.0; 3]).is_none());
        s.kept.stash[7] = 120;
        s.kept.stash[0] = 200;
        s.kept.stash[1] = 13;
        s.kept.on = 1 << 7 | 2;
        let mut kinds = [0u32; 3];
        for _ in 0..4_000 {
            while s.writes([-1300.0, -400.0, 3.0]).is_some() {}
            assert!(!s.kept.orders.is_empty() && s.kept.orders.len() <= OPEN);
            assert!(s.kept.orders.iter().all(|o| o.drug == 7 && WANTS.contains(&o.n) && (o.n * 350 * 80 / 100..=o.n * 385 * 5 / 4).contains(&o.pay)));
            assert!(s.kept.orders.iter().map(|o| o.n).sum::<u32>() <= 120);
            for o in &s.kept.orders {
                kinds[usize::from(o.kind)] += 1;
                assert!((spot(o.spot).at[0][0] + 1300.0).hypot(spot(o.spot).at[0][1] + 400.0) < FARTHEST);
                assert!(said(o).iter().all(|t| !t.is_empty()) && !coming(o).is_empty());
                assert!(said(o)[1].contains(&o.n.to_string()));
            }
            s.kept.orders.clear();
        }
        let all: u32 = kinds.iter().sum();
        assert!((12..=19).contains(&(kinds[1] * 100 / all)) && (12..=19).contains(&(kinds[2] * 100 / all)), "{kinds:?}");
    }

    #[test]
    fn the_clock_brings_them_and_takes_them_away() {
        let mut s = fresh();
        (s.kept.stash[7], s.kept.on) = (20, 1 << 7);
        s.clock([0.0; 3], 0);
        assert!(s.kept.orders.is_empty() && s.kept.next > s.epoch);
        s.epoch = s.kept.next;
        s.clock([0.0; 3], 0);
        assert_eq!(s.kept.orders.len(), 1);
        s.kept.orders[0].going = true;
        s.kept.orders[0].until = s.epoch + 10;
        s.kept.next = i64::MAX / 2;
        s.epoch += 9;
        s.clock([0.0; 3], 0);
        assert!(s.kept.going().is_some());
        s.epoch += 1;
        s.kept.next = s.epoch + 9_999;
        s.clock([0.0; 3], 0);
        assert!(s.kept.orders.is_empty() && s.kept.stash[7] == 20);
    }

    #[test]
    fn the_save_brings_it_all_back() {
        let mut k = Kept::default();
        assert!(k.lines().is_empty());
        k.stash[7] = 12;
        k.stash[2] = 3;
        (k.on, k.next, k.last_id, k.deals) = (5, 1_568_000_000, 9, 4);
        for (id, going) in [(8, true), (9, false)] {
            k.orders.push(Order { id, drug: 7, n: 3, pay: 7_800, spot: 12, kind: 2, seed: 123_456, until: 1_568_009_999, going });
        }
        assert_eq!(Kept::parse(&k.lines()), k);
        // Two gone to at once are not; what is unknown is left out.
        let mut l = k.lines();
        l.push("alley o 10 drug 7 n 1 pay 1 spot 1 kind 0 seed 1 until 5 going 1".into());
        l.push("alley o 11 drug 99 n 1 pay 1 spot 1 kind 0 seed 1 until 5 going 0".into());
        l.push("alley d 77 units 5".into());
        l.push("alley c 2 units 28 at 1568000500".into());
        let p = Kept::parse(&l);
        assert_eq!((p.orders.iter().filter(|o| o.going).count(), p.orders.len(), p.stash), (1, 3, { let mut all = k.stash; all[2] += 28; all }));
    }

    #[test]
    fn far_is_said_and_paid_for() {
        assert_eq!([bonus(0.0), bonus(400.0), bonus(1_200.0), bonus(9_000.0)], [0, 0, 10, 25]);
        assert_eq!([away(2.0), away(100.0), away(300.0), away(1_000.0), away(4_925.0)], ["50 ft", "350 ft", "1000 ft", "0.6 mi", "3.1 mi"].map(String::from));
    }

    #[test]
    fn crack_goes_by_the_rock_at_the_trap_house() {
        assert!([&ROCKS[..], &FAR_ROCKS[..]].iter().all(|a| a.iter().map(|r| r.4).sum::<u32>() == 100));
        // More a gram on the map than at the door, more there than by Tyrone.
        assert_eq!([super::super::trap::a_gram(), a_gram(&ROCKS), a_gram(&FAR_ROCKS)], [120, 240, 290]);
        // Cocaine is the dearest a gram, of any size.
        let coke = DRUGS[7].street;
        assert!(ROCKS.iter().chain(&FAR_ROCKS).all(|r| r.3 * 10 <= coke * r.0) && DRUGS[..SHEETS].iter().all(|d| d.street <= coke));
        assert!(FAR_ROCKS.iter().all(|f| ROCKS.iter().filter(|r| r.0 == f.0).all(|r| f.3 * 10 >= r.3 * 12)));
        assert_eq!([some(CRACK, 2), some(CRACK, 35), some(CRACK, 2_240)], ["0.2g of crack (60 piece)", "3.5g of crack (8-ball)", "224g of crack"].map(String::from));
        // The whole grams of a save before dev261, and tenths since.
        let old = Kept::parse(&["alley d 8 units 224 # Crack".into()]);
        assert_eq!(old.stash[CRACK], 2_240);
        let mut s = fresh();
        s.kept.stash[CRACK] = 2_237;
        assert_eq!((s.kept.lines()[1].as_str(), s.labs()[0].have.as_str()), ("alley d 8 units 223 tenths 2237 # Crack (La Casita)", "223.7g of crack"));
        assert!(s.writes([0.0; 3]).is_none());
        (s.kept.on, s.kept.not) = (1 << CRACK, MAP);
        let mut kinds = [0u32; 3];
        for _ in 0..4_000 {
            while let Some(o) = s.writes([0.0; 3]) {
                let r = ROCKS.iter().find(|r| r.0 == o.n).unwrap();
                assert!(o.spot == HOUSE && o.pay * 100 >= r.3 * 85 && o.pay * 100 <= r.3 * 110 && (o.kind != ROBBER || o.n >= 17));
                assert!(o.kind == COP || said(&o)[1].contains(r.2));
                assert!(!points(&o).is_empty() && (o.n >= 140 || people(o.pay) == SKETCHY));
                kinds[usize::from(o.kind)] += 1;
            }
            assert_eq!(Kept::parse(&s.kept.lines()), s.kept);
            s.kept.orders.clear();
        }
        assert!(kinds[0] > 10_000 && kinds[1] > 100 && kinds[2] > 50, "{kinds:?}");
        // On the map alone: dearer, at the other buyers' places, from the bag.
        s.kept.not = DOOR;
        s.kept.bag[CRACK].n = 2_000;
        for _ in 0..500 {
            while let Some(o) = s.writes([0.0; 3]) {
                let r = FAR_ROCKS.iter().find(|r| r.0 == o.n).unwrap();
                assert!(o.spot < SPOTS.len() && o.pay * 100 >= r.3 * 89 && o.pay * 100 <= r.3 * 138);
                assert!(!said(&o)[1].contains("casita") && !points(&o).is_empty());
            }
            assert_eq!(Kept::parse(&s.kept.lines()), s.kept);
            s.kept.orders.clear();
        }
        // Both; one of them off takes its orders along; both off is not for sale.
        s.kept.not = 0;
        while s.kept.orders.len() < OPEN || !s.kept.orders.iter().any(|o| o.spot == HOUSE) || s.kept.orders.iter().all(|o| o.spot == HOUSE) {
            s.kept.orders.clear();
            while s.writes([0.0; 3]).is_some() {}
        }
        s.kept.flip(MAP);
        assert!(s.kept.ways() == DOOR && !s.kept.orders.is_empty() && s.kept.orders.iter().all(|o| o.spot == HOUSE));
        s.kept.flip(DOOR);
        assert!(s.kept.ways() == 0 && !s.kept.on(CRACK) && s.kept.orders.is_empty());
        s.kept.flip(MAP);
        assert_eq!((s.kept.ways(), s.kept.on(CRACK)), (MAP, true));
        s.kept.flip(DOOR);
        assert_eq!(s.kept.ways(), DOOR | MAP);
        // Never more than there is.
        (s.kept.stash[CRACK], s.kept.bag[CRACK].n) = (5, 0);
        while s.writes([0.0; 3]).is_some() {}
        assert!(s.kept.orders.iter().map(|o| o.n).sum::<u32>() <= 5 && !s.kept.orders.is_empty());
        // Far from every other place's points, before the door and not in it.
        assert!(HOUSE_SPOT.at.iter().all(|p| p[0] < -2873.5));
    }

    #[test]
    fn down_is_beaten() {
        assert!(!beaten(false, false, 120, 0) && !beaten(false, false, 90, 1_400));
        assert!(beaten(true, false, 0, 0) && beaten(false, true, 60, 0) && beaten(false, false, 0, 0) && beaten(false, false, 60, LIMP_MS));
        assert!(won(true, 50, 150) && !won(false, 50, 150) && !won(true, 90, 150));
        // (Of 150, as the title makes them.)
        assert!(spent(10, 150) && spent(30, 150) && !spent(31, 150) && !spent(150, 150));
    }

    #[test]
    fn less_in_the_stash_is_fewer_orders() {
        let mut k = Kept::default();
        (k.stash[7], k.on) = (6, 1 << 7);
        for (id, going) in [(1, false), (2, true), (3, false)] {
            k.orders.push(Order { id, drug: 7, n: 2, pay: 1, spot: 0, kind: 0, seed: 0, until: 0, going });
        }
        k.tidy();
        assert_eq!((k.orders.len(), k.free(7)), (3, 0));
        k.stash[7] = 2;
        k.tidy();
        assert_eq!(k.orders.iter().map(|o| o.id).collect::<Vec<_>>(), [2]);
        k.on = 0;
        k.tidy();
        assert!(k.going().is_some());
    }
}
