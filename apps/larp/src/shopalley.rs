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
//! GTA 6 Map" by fbritoferreira (CC BY 4.0), about 4 dots a metre: open
//! ground 2.5 to 9 m off a road and 3 m clear of walls, water and tracks,
//! near places whose height is known from the game. Each is looked at again
//! in the game before anyone is made there (`good`).

use super::{call, mm3, place, ray, read, spawn_allowed, staff, u64_at, unplace, GET_INTERIOR_AT_COORDS, IS_MODEL_IN_CDIMAGE, TASK_UNPIN};
use crate::modaddr::Addr;
use crate::modsave::{self, field};
use crate::shopmap::{Marker, Status, Want};
use crate::shopmoney::{self, Ask as Money, money};
use crate::shopprompt::{self, Source};
use larp_hle::settings::shop::{self as menu, alleylist::{self, Ask, Order as Shown, Press, View}, chat::{Contact, Line, Sticker, Who}};
use std::path::PathBuf;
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
pub(super) const IS_DEAD: Addr = Addr(0x3c0_ddb0);
/// _IS_PED_INCAPACITATED (ped 2): down and wounded, not dead. Zero where the
/// game has no such function.
pub(super) const DOWN: Addr = Addr(0x4bd_0032);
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
/// IS_POINT_ON_ROAD (place 2) -> bool.
const ON_ROAD: Addr = Addr(0x445_ff20);
/// joaat rel_player_enemy, rel_player_ally, lo_criminal, loadout.
pub(super) const ENEMY: u64 = 0x4bad_542c;
pub(super) const ALLY: u64 = 0xa448_ef1c;
pub(super) const LOADOUT: u64 = 0xad84_84f0;
pub(super) const LOADOUT_STAGE: u64 = 0x0665_32dd;

struct Drug {
    name: &'static str,
    dot: u32,
    /// "g", " pills".
    unit: &'static str,
    /// Dollars a unit: what the street pays, and the cartel takes for the
    /// smallest package.
    street: u32,
    cartel: u32,
}

const fn drug(name: &'static str, dot: u32, unit: &'static str, street: u32, cartel: u32) -> Drug {
    Drug { name, dot, unit, street, cartel }
}

/// The kinds, by the names the game has for them. New ones at the end: the
/// save counts them by their place.
static DRUGS: [Drug; 8] = [
    drug("Weed", 0x6fcf5f, "g", 60, 18),
    drug("Purple Dank", 0xa66bff, "g", 90, 27),
    drug("Shrooms", 0xc9a27a, "g", 80, 25),
    drug("Pills", 0xff9f5f, " pills", 75, 22),
    drug("Acid", 0x5fe0d0, " tabs", 70, 20),
    drug("Molly", 0xffd15f, "g", 195, 58),
    drug("Crystal", 0x7fd4ff, "g", 255, 76),
    drug("Cocaine", 0xf2f7f4, "g", 315, 95),
];
const N: usize = DRUGS.len();

/// The cartel's packages: by weight and by the piece (what they are called),
/// how many units, and what is off the price in percent.
const PACKS: [(&str, u32, u32); 4] = [("Ounce, 28g", 28, 0), ("Quarter pound, 113g", 113, 5), ("Pound, 453g", 453, 10), ("Kilo, 1,000g", 1_000, 15)];
const COUNTS: [(&str, u32, u32); 4] = [("Bag of 50", 50, 0), ("Bag of 100", 100, 5), ("Box of 500", 500, 10), ("Box of 1,000", 1_000, 15)];

fn packs(i: usize) -> &'static [(&'static str, u32, u32); 4] {
    if DRUGS[i].unit == "g" { &PACKS } else { &COUNTS }
}

/// What the cartel takes for package `p` of drug `i`.
fn cost(i: usize, p: usize) -> u32 {
    let (_, n, off) = packs(i)[p];
    DRUGS[i].cartel * n * (100 - off) / 100
}

/// "28g of crystal", "50 pills".
fn some(i: usize, n: u32) -> String {
    let d = &DRUGS[i];
    match d.unit {
        "g" => format!("{n}g of {}", d.name.to_lowercase()),
        _ if d.name == "Pills" => format!("{n} pills"),
        u => format!("{n}{u} of {}", d.name.to_lowercase()),
    }
}

struct Spot {
    area: &'static str,
    /// The ground's height near there, 1 m up (where a player stood).
    z: f32,
    at: &'static [[f32; 2]],
}

static SPOTS: [Spot; 36] = [
    Spot { area: "Belville", z: 11.16, at: &[[-1387.6, 2854.6], [-1373.8, 2860.1], [-1367.3, 2867.6], [-1365.6, 2877.8], [-1402.3, 2860.1], [-1363.6, 2857.3], [-1365.8, 2886.8]] }, // Peewees - Belville
    Spot { area: "Salton", z: 3.29, at: &[[-1274.1, -403.6], [-1289.6, -369.0], [-1287.1, -422.3], [-1270.3, -411.8], [-1281.3, -365.0], [-1292.8, -360.6], [-1310.8, -368.6]] }, // Liquor Store
    Spot { area: "Bayside", z: 3.0, at: &[[-364.3, 1569.9], [-378.3, 1544.7], [-342.8, 1564.9], [-352.3, 1549.2], [-382.8, 1536.7], [-338.0, 1573.2], [-360.0, 1577.9]] }, // Electric Boulevard
    Spot { area: "Downtown", z: 3.43, at: &[[-777.7, 501.8], [-768.7, 501.8], [-788.2, 511.1], [-809.0, 484.6], [-778.2, 512.8], [-787.5, 501.6], [-797.0, 513.6]] }, // The Vault
    Spot { area: "Little Cuba", z: 3.35, at: &[[-1606.6, 418.7], [-1587.6, 418.0], [-1589.6, 427.0], [-1662.8, 397.2], [-1642.1, 403.0], [-1636.8, 390.7], [-1653.8, 399.2]] }, // Vice Auto Customs
    Spot { area: "Key Lento", z: 3.64, at: &[[-2234.0, -5268.9], [-2250.7, -5293.2], [-2232.5, -5259.9], [-2232.7, -5296.9], [-2246.5, -5302.2], [-2220.0, -5279.2], [-2224.0, -5294.4]] }, // The Rusty Anchor
    Spot { area: "Port Gellhorn", z: 7.72, at: &[[-6395.5, 3564.5], [-6363.2, 3552.5], [-6356.0, 3582.5], [-6358.0, 3599.0], [-6390.0, 3598.8], [-6397.5, 3574.2], [-6371.8, 3544.2]] }, // Delights Cabaret
    Spot { area: "Hamlet", z: 9.65, at: &[[-2364.5, -3417.4], [-2363.5, -3426.4], [-2353.2, -3453.6], [-2362.2, -3453.8], [-2332.7, -3454.1], [-2329.2, -3444.6], [-2371.2, -3453.8]] }, // McClane Garage
    Spot { area: "Vice Beach", z: 4.0, at: &[[1822.7, 1037.0], [1822.7, 1046.0], [1821.7, 977.5], [1841.7, 1000.5], [1820.2, 968.5], [1850.9, 998.5], [1822.7, 1058.3]] }, // Atlantic Court Garage
    Spot { area: "Washington Beach", z: 5.94, at: &[[1513.0, 2030.0], [1534.0, 2050.0], [1510.3, 2077.2], [1542.8, 2052.5], [1496.3, 2068.0], [1518.6, 2082.7], [1484.3, 2060.0]] }, // Bonita Court Garage
    Spot { area: "Ocean Beach", z: 3.57, at: &[[1650.4, 491.8], [1697.1, 453.5], [1641.1, 495.5], [1695.9, 436.8], [1631.9, 493.0], [1658.1, 423.8], [1694.9, 427.8]] }, // Thompson Court Garage
    Spot { area: "Watson Bay", z: 5.15, at: &[[-3974.8, -3008.9], [-4000.1, -3023.6], [-3976.6, -3024.1], [-3964.8, -3021.6], [-3999.8, -3032.9], [-4019.6, -3007.9], [-3953.1, -3003.1]] }, // Paradise Garage
    Spot { area: "Key Lento", z: 4.37, at: &[[-2317.2, -5691.4], [-2336.5, -5691.9], [-2314.2, -5709.4], [-2341.7, -5708.7], [-2325.5, -5684.9], [-2310.0, -5696.9], [-2338.2, -5717.2]] }, // Scuttlebutt Drive Garage
    Spot { area: "Capri", z: 9.45, at: &[[-6816.0, 15.8], [-6809.3, 9.8], [-6832.0, 30.3], [-6828.8, 4.8], [-6800.3, 9.8], [-6818.0, 36.3], [-6791.3, 10.3]] }, // Vela Rota Drive Garage
    Spot { area: "Tequesta", z: 5.33, at: &[[8.1, -1012.0], [-20.6, -998.8], [12.4, -1020.5], [22.4, -1000.8], [25.4, -1009.2], [23.6, -988.0], [17.6, -1028.8]] }, // Pegassi Residences Garage
    Spot { area: "Ambrosia", z: 24.3, at: &[[-2918.8, 4230.1], [-2905.8, 4208.4], [-2902.1, 4223.6], [-2906.6, 4232.4], [-2923.1, 4238.4], [-2895.6, 4217.4], [-2897.1, 4205.6]] }, // Store n' Bolt
    Spot { area: "Kelly County", z: 68.48, at: &[[-5463.0, 3599.6], [-5447.0, 3612.8], [-5461.5, 3608.6], [-5464.5, 3625.1], [-5449.8, 3634.1], [-5432.8, 3630.8], [-5441.5, 3621.1]] }, // Mitchel Auto Center
    Spot { area: "Crosstown", z: 5.05, at: &[[-970.8, 1394.4], [-964.3, 1384.6], [-981.8, 1396.1], [-955.3, 1384.4], [-978.8, 1412.6], [-946.3, 1384.1], [-976.8, 1421.6]] }, // Del Rio Boulevard Garage
    Spot { area: "The airport", z: 5.0, at: &[[-1449.1, -1360.4], [-1452.8, -1348.1], [-1445.4, -1369.1], [-1438.8, -1305.4], [-1423.8, -1383.4], [-1417.1, -1368.6], [-1390.8, -1362.4]] }, // Car Service
    Spot { area: "Watson Bay", z: 2.9, at: &[[-4834.8, -3421.4], [-4866.6, -3396.2], [-4843.4, -3429.6], [-4844.4, -3386.6], [-4855.6, -3404.4], [-4805.4, -3400.6], [-4868.8, -3387.4]] }, // Twin Flames
    Spot { area: "Tequesta", z: 4.17, at: &[[-1059.2, -895.0], [-1058.7, -904.4], [-1045.4, -868.2], [-1077.7, -863.2], [-1031.2, -899.2], [-1040.2, -853.4], [-1037.7, -916.0]] }, // AudaCity Stunts 2
    Spot { area: "Key Lento", z: 4.8, at: &[[-2683.2, -6163.0], [-2674.0, -6149.0], [-2701.2, -6157.0], [-2680.2, -6171.6], [-2666.4, -6144.0], [-2708.2, -6151.3], [-2671.0, -6172.3]] }, // Buck Me
    Spot { area: "The airport", z: 2.8, at: &[[-1919.6, -564.2], [-1883.6, -546.6], [-1927.6, -557.2], [-1885.6, -580.6], [-1930.6, -565.6], [-1910.0, -526.2], [-1899.0, -534.6]] }, // Too Much Baggage
    Spot { area: "Waxman Island", z: 3.04, at: &[[422.6, 209.4], [426.4, 193.2], [417.8, 201.0], [427.8, 221.0], [428.8, 184.4], [416.8, 192.0], [435.6, 226.7]] }, // First Impressions
    Spot { area: "Capri", z: 4.0, at: &[[-6022.4, -173.8], [-6009.0, -172.0], [-6038.4, -194.2], [-6029.2, -220.8], [-6047.7, -186.2], [-6045.4, -204.2], [-6026.7, -229.8]] }, // Pick Up the Kit Car
    Spot { area: "Vice City", z: 5.8, at: &[[-68.0, -1704.6], [-71.2, -1695.4], [-62.7, -1715.6], [-77.2, -1679.9], [-36.2, -1707.4], [-76.7, -1707.4], [-62.4, -1660.6]] }, // VC Oceanarium
    Spot { area: "Key Lento", z: 3.77, at: &[[-3187.4, -6673.2], [-3185.4, -6654.9], [-3181.4, -6681.6], [-3193.2, -6665.4], [-3179.4, -6646.4], [-3175.2, -6689.2], [-3150.4, -6671.2]] }, // Keepsake
    Spot { area: "Little Cuba", z: 1.96, at: &[[-1167.4, 5.2], [-1184.6, -0.6], [-1158.4, 4.2], [-1177.4, -19.1], [-1183.6, 29.9], [-1160.6, -19.1], [-1185.6, 42.6]] }, // Bumper to Bumper
    Spot { area: "Vice Beach", z: 4.18, at: &[[1832.6, -80.4], [1832.6, -108.0], [1832.6, -71.4], [1832.6, -117.0], [1848.8, -99.7], [1779.8, -75.2], [1838.0, -142.7]] }, // Mall Rats
    Spot { area: "Hamlet", z: 12.45, at: &[[-2697.2, -2938.8], [-2711.6, -2952.0], [-2712.2, -2943.0], [-2697.2, -2929.8], [-2680.6, -2972.0], [-2712.2, -2967.5], [-2672.2, -2967.0]] }, // Coming Home
    Spot { area: "Southwind", z: 3.49, at: &[[-6347.4, -6664.0], [-6358.4, -6686.3], [-6343.1, -6655.8], [-6370.4, -6666.6], [-6366.1, -6658.0], [-6374.6, -6675.0], [-6338.1, -6647.0]] }, // Clear Skies
    Spot { area: "Peacock Bay", z: 4.26, at: &[[-1209.9, -1802.5], [-1257.6, -1822.5], [-1197.4, -1785.8], [-1244.6, -1818.2], [-1256.4, -1843.0], [-1193.4, -1800.0], [-1270.2, -1803.0]] }, // Mami Knows Best
    Spot { area: "Vice Beach", z: 4.54, at: &[[1953.4, 1558.1], [1962.4, 1558.1], [1943.9, 1555.4], [1971.4, 1558.1], [1935.4, 1552.1], [1980.4, 1558.1], [1926.4, 1552.4]] }, // Company Cars
    Spot { area: "Watson Bay", z: 3.5, at: &[[-5272.0, -2974.6], [-5263.2, -2972.3], [-5288.8, -2980.3], [-5253.8, -2970.3], [-5297.2, -2983.8], [-5244.0, -2968.8], [-5241.0, -2927.3]] }, // The Missing Link
    Spot { area: "Balsero", z: 3.9, at: &[[-2640.6, 809.6], [-2657.4, 833.4], [-2663.1, 841.2], [-2632.6, 798.2], [-2665.6, 804.4], [-2665.6, 849.9], [-2642.1, 864.9]] }, // Delivery Day
    Spot { area: "Hamlet", z: 3.34, at: &[[-2607.2, -3876.4], [-2607.2, -3893.4], [-2607.5, -3867.4], [-2608.5, -3902.4], [-2619.0, -3884.2], [-2619.0, -3874.0], [-2617.5, -3901.0]] }, // Company Property
];

/// Never more in the stash of one kind.
const ROOM: u32 = 5_000;
/// Of 100 who write: police, and robbers.
const STING: u32 = 12;
const THIEF: u32 = 12;
/// What anyone wants at a time (the middle ones more often), and how many
/// orders are open at once.
const WANTS: [u32; 7] = [14, 28, 28, 57, 57, 84, 113];
const OPEN: usize = 3;
/// In-game minutes (five real seconds each): between two orders, how long one
/// is open, and how long the one he goes to waits.
const NEXT: [u32; 2] = [10, 26];
const WAITS: i64 = 150;
const STAYS: i64 = 240;
/// They want to meet between these distances of him, if there is a spot.
const NEAREST: f32 = 180.0;
const FARTHEST: f32 = 2_600.0;
const STARS: i32 = 3;
const TALK: f32 = 1.7;
const MAKE_AT: f32 = 85.0;
const LEAVE_AT: f32 = 170.0;
const BLIP: u32 = 0x5341_4c01;
/// (The owner's pick, 2026-12-23.)
const SPRITE: u32 = crate::shop::joaat(b"blip_fence_item_meth");

/// The sketchy ones off the title's streets (the owner's word, 2026-12-23).
const PEOPLE: [&str; 16] = [
    "a_m_x_aa_junkie_mixed_mixed_low_00", "a_m_x_aa_criminalcity_casual_mixed_mid_00", "a_f_x_aa_tweaker_mixed_mixed_low_00", "a_m_x_aa_tweaker_mixed_mixed_low_00",
    "a_m_x_aa_criminalcitycrime_casual_mixed_mid_00", "a_f_x_aa_junkie_mixed_mixed_low_00", "a_m_x_aa_vagrant_mixed_mixed_low_00", "a_m_x_aa_trailerpark_mixed_mixed_low_00",
    "a_f_x_aa_criminalcity_mixed_mixed_mid_00", "a_m_x_aa_criminalrural_casual_mixed_mid_00", "a_m_x_aa_swampfolk_casual_mixed_low_00", "a_f_x_aa_trailerparkcity_mixed_mixed_low_00",
    "a_m_x_aa_genpopshabby_casual_mixed_low_00", "a_f_x_aa_criminalcitycrime_mixed_mixed_mid_00", "a_m_x_aa_trailerparkcity_mixed_mixed_low_00", "a_f_x_aa_vagrant_mixed_mixed_low_00",
];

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

#[derive(Clone, Debug, Default, PartialEq)]
struct Kept {
    stash: [u32; N],
    /// Up for sale (bits).
    on: u32,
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
        let mut v = vec![format!("alley s on {} next {} last {} deals {}", self.on, self.next, self.last_id, self.deals)];
        v.extend((0..N).filter(|&i| self.stash[i] > 0).map(|i| format!("alley d {i} units {} # {}", self.stash[i], DRUGS[i].name)));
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
                }
                Some("d") => {
                    if let Some(i) = field::<usize>(&w, "d").filter(|&i| i < N) {
                        k.stash[i] = field::<u32>(&w, "units").unwrap_or(0).min(100_000);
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
                    if o.drug < N && o.spot < SPOTS.len() && o.n > 0 && k.orders.len() < OPEN {
                        k.orders.push(o);
                    }
                }
                _ => {}
            }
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

    /// What is not promised to anyone yet.
    fn free(&self, i: usize) -> u32 {
        self.stash[i].saturating_sub(self.orders.iter().filter(|o| o.drug == i).map(|o| o.n).sum())
    }

    /// Orders for what he has no more of, or does not sell, go away.
    fn tidy(&mut self) {
        for i in 0..N {
            while self.orders.iter().filter(|o| o.drug == i).map(|o| o.n).sum::<u32>() > self.stash[i] {
                let Some(at) = self.orders.iter().rposition(|o| o.drug == i && !o.going).or_else(|| self.orders.iter().position(|o| o.drug == i)) else { break };
                self.orders.remove(at);
            }
            if !self.on(i) {
                self.orders.retain(|o| o.drug != i || o.going);
            }
        }
    }
}

/// The one who waits for him.
struct Actor {
    order: Order,
    task: Option<(usize, [u64; 4], u64)>,
    entity: Entity,
    at: [f32; 4],
    phase: Phase,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    Waits,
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
    ground: Option<[f32; 4]>,
    ground_since: Option<u64>,
    look: u64,
    skip: usize,
    paying: Option<Paying>,
    said: Option<(String, u64)>,
    /// What a robber has of his.
    taken: Option<(usize, u32)>,
    /// Where he is.
    pos: Pos,
    /// Since when he lies limp in the fight.
    limp: Option<u64>,
    /// The most health he was seen with in it.
    whole: i32,
    juan: Juan,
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
/// What he can text him: a drug (its place), a package of the one they are
/// at, or another drug.
const A_DRUG: u8 = 0;
const A_PACK: u8 = 40;
const OTHER: u8 = 50;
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
        self.unread += u32::from(who == Who::Friend);
        self.log.push((who, text));
        let over = self.log.len().saturating_sub(LOG);
        self.log.drain(..over);
    }

    fn soon(&mut self, now: u64, wait: u64, text: String) {
        self.due.push((now + wait, text));
    }

    fn replies(&self) -> Vec<(u8, String)> {
        match self.drug {
            None => (0..N).map(|i| (A_DRUG + i as u8, DRUGS[i].name.to_owned())).collect(),
            Some(i) => (0..PACKS.len()).map(|p| (A_PACK + p as u8, format!("{}: {}", packs(i)[p].0, money(cost(i, p).into())))).chain([(OTHER, "Something else".to_owned())]).collect(),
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
            None => {
                self.drug = Some(usize::from(reply - A_DRUG));
                let t = self.way(&["how much", "i got that. how much you want", "ok. what size"]);
                self.soon(now, 900, t);
            }
            Some(_) if reply == OTHER => {
                self.drug = None;
                let t = self.way(&["make up your mind", "ok what then", "fine. what you need"]);
                self.soon(now, 900, t);
            }
            Some(i) => self.wants = Some((i, usize::from(reply - A_PACK))),
        }
    }

    fn clock(&mut self, now: u64) {
        if self.log.is_empty() && self.due.is_empty() {
            self.log.push((Who::Friend, "its juan. you need product you text me. nobody else".into()));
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
fn kept(s: String) -> &'static str {
    static ALL: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());
    let mut all = ALL.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(t) = all.iter().find(|t| **t == s) {
        return t;
    }
    let t: &'static str = Box::leak(s.into_boxed_str());
    all.push(t);
    t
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
        status: "Cartel contact",
        near: false,
        lines: j.log.iter().map(|(who, t)| Line { who: *who, text: kept(t.clone()), sticker: Sticker::None }).collect(),
        replies: j.replies().into_iter().map(|(k, t)| (k, kept(t))).collect(),
        unread: j.unread,
        typing: j.wants.is_some() || !j.due.is_empty(),
    }
}

static STATE: Mutex<State> = Mutex::new(State {
    kept: Kept { stash: [0; N], on: 0, orders: Vec::new(), next: 0, last_id: 0, deals: 0 },
    generation: 0, epoch: 0, next: 0, page: 0, dice: 0x1234_5677, actor: None, ground: None, ground_since: None, look: 0, skip: 0, paying: None, said: None, taken: None, limp: None, whole: 1, pos: [0.0; 3], juan: Juan::new(),
});

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

pub(crate) fn save_lines() -> Vec<String> {
    state().kept.lines()
}

pub(crate) fn restore(lines: &[String]) {
    let mut kept = Kept::parse(lines);
    // (Asked at the lower prices of before: what they pay now.)
    for o in &mut kept.orders {
        o.pay = o.pay.max(DRUGS[o.drug].street * o.n / 10 * 10);
    }
    let mut s = state();
    tracing::info!("alley: {:?} in the stash, {} orders", kept.stash, kept.orders.len());
    s.kept = kept;
    (s.paying, s.said, s.taken, s.ground, s.ground_since) = (None, None, None, None, None);
    s.juan = Juan { photo: s.juan.photo.take(), ..Juan::new() };
    s.limp = None;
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

pub(super) fn spent(health: i32, whole: i32) -> bool {
    health * 5 <= whole
}

pub(crate) fn is_mod_actor(ped: Entity) -> bool {
    STATE.try_lock().map_or(true, |s| s.actor.as_ref().is_some_and(|a| a.entity == ped))
}

pub(crate) fn is_marker(key: u32) -> bool {
    key == BLIP
}

pub(crate) fn markers() -> Vec<Marker> {
    let s = state();
    let Some(o) = s.kept.going() else { return Vec::new() };
    let p = points(&o)[0];
    let at = s.ground.map_or([p[0], p[1], SPOTS[o.spot].z], |g| [g[0], g[1], g[2]]);
    vec![Marker::new(Want { key: BLIP, at, sprite: SPRITE, label: 0 }, "Unknown number", Status::Destination)]
}

/// The points of the order's place: the one the buyer is promised at (the
/// map shows it from the start: the icon jumped when another was taken near
/// it, the owner, 2026-12-23), then the others, nearest to it first.
fn points(o: &Order) -> Vec<[f32; 2]> {
    let mut all = SPOTS[o.spot].at.to_vec();
    let first = all[o.seed as usize % all.len()];
    let far = |p: &[f32; 2]| (p[0] - first[0]).hypot(p[1] - first[1]);
    all.sort_by(|a, b| far(a).total_cmp(&far(b)));
    all
}

fn pick<T: Copy>(all: &[T], seed: u32) -> T {
    all[seed as usize % all.len()]
}

/// What he wrote. Some of the bad ones give themselves away, some do not; and
/// some honest ones sound odd.
fn said(o: &Order) -> [String; 2] {
    let what = some(o.drug, o.n);
    let hello = match o.kind {
        COP if o.seed % 10 < 6 => pick(&["hello. i would like to purchase some drugs", "is this the drug seller? asking for myself, a drug user", "how much can you bring in total. like the most ever"], o.seed / 10),
        ROBBER if o.seed % 10 < 6 => pick(&["you roll alone right? just asking", "come by yourself. im shy", "what kind of car you got. so i can spot you"], o.seed / 10),
        _ => pick(&["yo you the one selling on the alley?", "got your number off the alley", "hey my buddy said youre legit", "you around? need something", "is this still the number", "dont ask how i got this number"], o.seed / 10),
    };
    let ask = match o.seed / 100 % 4 {
        0 => format!("need {what}. i got cash"),
        1 => format!("lemme get {what}"),
        2 => format!("{what}. can you bring it to me"),
        _ => format!("looking for {what}. ill be outside"),
    };
    [hello.into(), ask]
}

fn coming(o: &Order) -> String {
    pick(&["bet. hurry up its hot out here", "ok im standing right here", "cool. dont be weird about it", "say less"], o.seed / 7).into()
}

/// What a buyer `far` metres off pays on top, in percent: up to a quarter.
fn bonus(far: f32) -> u32 {
    ((far - 400.0) / 80.0).clamp(0.0, 25.0) as u32
}

/// How far that is, as the map's own marks say it. In steps a walk does not
/// change all the time (each change draws the page anew).
fn away(metres: f32) -> String {
    let feet = metres * 3.28084;
    if feet < 1_000.0 { format!("{} ft", (feet / 50.0).round().max(1.0) as u32 * 50) } else { format!("{:.1} mi", feet / 5_280.0) }
}

/// Where the buyer beside him stands, for the line's place (shophud.rs).
static BESIDE: Mutex<Option<Pos>> = Mutex::new(None);

pub(crate) fn beside() -> Option<Pos> {
    *BESIDE.lock().unwrap_or_else(|e| e.into_inner())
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
        let has: Vec<usize> = (0..N).filter(|&i| self.kept.on(i) && self.kept.free(i) >= WANTS[0]).collect();
        if has.is_empty() || self.kept.orders.len() >= OPEN {
            return None;
        }
        let drug = has[self.roll(has.len() as u32) as usize];
        let free = self.kept.free(drug);
        let can: Vec<u32> = WANTS.into_iter().filter(|&n| n <= free).collect();
        let n = can[self.roll(can.len() as u32) as usize];
        let far = |i: &usize| (SPOTS[*i].at[0][0] - pos[0]).hypot(SPOTS[*i].at[0][1] - pos[1]);
        let mut near: Vec<usize> = (0..SPOTS.len()).filter(|i| far(i) > NEAREST && !self.kept.orders.iter().any(|o| o.spot == *i)).collect();
        near.sort_by(|a, b| far(a).total_cmp(&far(b)));
        let some = near.iter().filter(|i| far(i) < FARTHEST).count().clamp(3, 7);
        near.truncate(some);
        let spot = near[self.roll(near.len() as u32) as usize];
        // (A tenth up or down, and more for a long way.)
        let pay = DRUGS[drug].street * n * (90 + self.roll(21)) / 100 * (100 + bonus(far(&spot))) / 100 / 10 * 10;
        let kind = match self.roll(100) {
            r if r < STING => COP,
            r if r < STING + THIEF => ROBBER,
            _ => HONEST,
        };
        self.kept.last_id = self.kept.last_id % 1_000_000 + 1;
        let seed = self.roll(1_000_000);
        let o = Order { id: self.kept.last_id, drug, n, pay, spot, kind, seed, until: self.epoch + WAITS * 60, going: false };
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
        let busy = self.actor.as_ref().is_some_and(|a| a.phase != Phase::Waits);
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
                tracing::info!("alley: {o:?} at {}", SPOTS[o.spot].area);
                // (Nothing on the screen: the red count on the app is enough,
                // the owner's word, 2026-12-23.)
            }
        }
    }

    /// Whoever stands there walks off; the place is looked for anew.
    fn leave(&mut self) {
        if let Some(a) = self.actor.as_mut().filter(|a| a.phase == Phase::Waits) {
            a.phase = Phase::WalkOff;
        }
        (self.ground, self.ground_since) = (None, None);
        crate::shopmap::refresh();
    }

    /// To the buyer himself once he stands there, else to the area's first place.
    fn away(&self, o: &Order) -> String {
        let to = self.actor.as_ref().filter(|a| a.order.id == o.id && a.entity != [0; 2]).map_or(SPOTS[o.spot].at[0], |a| [a.at[0], a.at[1]]);
        away((to[0] - self.pos[0]).hypot(to[1] - self.pos[1]))
    }

    fn view(&self) -> View {
        View {
            ready: true,
            stash: (0..N).filter(|&i| self.kept.stash[i] > 0).map(|i| alleylist::Drug {
                at: i, name: DRUGS[i].name, dot: DRUGS[i].dot, have: format!("{}{}", self.kept.stash[i], DRUGS[i].unit), each: DRUGS[i].street, piece: DRUGS[i].unit != "g",
                on: self.kept.on(i),
            }).collect(),
            orders: self.kept.orders.iter().map(|o| Shown {
                id: o.id, what: some(o.drug, o.n), dot: DRUGS[o.drug].dot, pay: o.pay, area: SPOTS[o.spot].area, away: self.away(o), going: o.going, said: said(o), coming: coming(o),
            }).collect(),
        }
    }
}

/// # Safety
/// On the hook's script thread, `original` the handler that gives his ped.
pub(crate) unsafe fn tick(image: usize, original: usize) {
    let now = crate::shop::now_ms();
    let Ok(mut g) = STATE.try_lock() else { return };
    let s = &mut *g;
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
        s.clock(pos, now);
        asked(s);
        orders(image, inventory, s, now);
        deal(image, me, s, pos, now);
        if now >= s.page {
            s.page = now + 300;
            alleylist::publish(s.view());
        }
    }
}

/// What he pressed in the app.
fn asked(s: &mut State) {
    match alleylist::take_ask() {
        None => {}
        Some(Press::Switch(i)) if i < N => {
            s.kept.on ^= 1 << i;
            s.kept.tidy();
        }
        Some(Press::Switch(_)) => {}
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
                    let area = SPOTS[s.kept.orders[at].spot].area;
                    tracing::info!("alley: on his way to {:?}", s.kept.orders[at]);
                    menu::status(format!("The buyer is marked on your map: {area}."));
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
            tracing::info!("alley: the cartel was not paid: {}", o.why());
            refused(s, now);
        }
        return;
    }
    let Some((i, p)) = s.juan.wants else { return };
    let n = packs(i)[p].1;
    if s.kept.stash[i] + n > ROOM {
        (s.juan.wants, s.juan.drug) = (None, None);
        s.juan.soon(now, 900, format!("you got enough {}. sell that first", DRUGS[i].name.to_lowercase()));
    } else if menu::free() {
        bought(s, i, p, now);
    } else if shopmoney::idle() {
        // SAFETY: by contract.
        match unsafe { shopmoney::start(image, inventory, Money::Charge(cost(i, p)), "the cartel") } {
            Ok(t) => s.paying = Some((i, p, t)),
            Err(why) => {
                tracing::info!("alley: the cartel was not paid: {why}");
                refused(s, now);
            }
        }
    }
}

fn refused(s: &mut State, now: u64) {
    (s.juan.wants, s.juan.drug) = (None, None);
    let t = s.juan.way(&["you dont have the money in the bank. dont waste my time", "no money no product. put money in your bank"]);
    s.juan.soon(now, 900, t);
}

fn bought(s: &mut State, i: usize, p: usize, now: u64) {
    let n = packs(i)[p].1;
    s.kept.stash[i] += n;
    tracing::info!("alley: from the cartel: {}", some(i, n));
    (s.juan.wants, s.juan.drug) = (None, None);
    let t = s.juan.way(&["sent. itll be in your stash shortly", "sent. check your stash", "money is good. sent"]);
    s.juan.soon(now, 900, t);
    s.juan.soon(now, 2_100, "anything else".into());
}

/// The line by the one who waits, and the deal.
///
/// # Safety
/// As `tick`.
unsafe fn deal(image: usize, me: Entity, s: &mut State, pos: Pos, now: u64) {
    let pressed = shopprompt::pressed(Source::Alley);
    match s.actor.as_ref().map(|a| (a.phase, a.order)) {
        Some((Phase::Hands { .. }, _)) => {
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
    let near = s.actor.as_ref().filter(|a| a.phase == Phase::Waits && a.entity != [0; 2]).map(|a| (a.order, (a.at[0] - pos[0]).hypot(a.at[1] - pos[1]), (a.at[2] - pos[2]).abs())).filter(|x| x.1 < TALK && x.2 < 2.5);
    // SAFETY: by contract, throughout.
    let (wanted, riding) = unsafe { (call(image + GET_WANTED, &me)[0] as i32, call(image + IN_ANY_VEHICLE, &[me[0], me[1], 0, 0, 0])[0] & 0xff != 0) };
    *BESIDE.lock().unwrap_or_else(|e| e.into_inner()) = near.and_then(|_| s.actor.as_ref()).map(|a| [a.at[0], a.at[1], a.at[2]]);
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
    shopprompt::offer(Source::Alley, Some((d, format!("Hold Y   Sell {what} for {}", money(o.pay.into())))));
    if !pressed {
        return;
    }
    if s.kept.stash[o.drug] < o.n {
        s.tell(now, format!("You don't have {what} in your stash."));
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
    if s.kept.stash[o.drug] < o.n || !s.kept.orders.iter().any(|x| x.id == o.id) {
        if let Some(a) = s.actor.as_mut() {
            a.phase = Phase::WalkOff;
        }
        return;
    }
    // SAFETY: by contract.
    let wanted = unsafe { call(image + GET_WANTED, &me)[0] as i32 };
    s.kept.stash[o.drug] -= o.n;
    s.kept.orders.retain(|x| x.id != o.id);
    s.kept.tidy();
    s.kept.deals += 1;
    (s.ground, s.ground_since) = (None, None);
    let after = match o.kind {
        COP => {
            // SAFETY: by contract; the ped's two cells and the level.
            let level = unsafe {
                if wanted < STARS {
                    call(image + SET_WANTED, &[me[0], me[1], STARS as u64]);
                }
                call(image + GET_WANTED, &me)[0] as i32
            };
            tracing::info!("alley: a sting: {what} gone, wanted level {level}");
            s.tell(now, format!("It's a sting, he's a cop! You lost the {}. Run or fight!", DRUGS[o.drug].name.to_lowercase()));
            // He draws on him, as a robber does (the owner, 2026-12-23); what
            // he was handed stays lost, whoever wins.
            Phase::Turn
        }
        ROBBER => {
            tracing::info!("alley: a robber took {what}");
            s.taken = Some((o.drug, o.n));
            s.tell(now, format!("You're being robbed! Take him down to get your {} back.", DRUGS[o.drug].name.to_lowercase()));
            Phase::Turn
        }
        _ => {
            crate::shopbank::put(o.pay.into(), "Street deal");
            tracing::info!("alley: {what} sold for {}, deal {}", o.pay, s.kept.deals);
            s.tell(now, format!("Sold {what} for {}. It's in your bank.", money(o.pay.into())));
            Phase::WalkOff
        }
    };
    if let Some(a) = s.actor.as_mut() {
        a.phase = after;
    }
    crate::shopmap::refresh();
}

/// Ground a man can stand on at `p`, near height `z`: its height. Solid and
/// flat, room about him, no roof of a building he would be in, and no road.
///
/// # Safety
/// As `call`; rays against the map only.
unsafe fn good(image: usize, p: [f32; 2], z: f32, road: bool) -> Option<f32> {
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
        if ray(image, [p[0], p[1], g + 0.3], [p[0], p[1], g + 2.4], 1).is_some() {
            return None;
        }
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

/// # Safety
/// On the rooms' maker thread.
pub(super) unsafe fn maker_tick(image: usize, maker: super::Maker, me: Entity, now: u64) {
    let Ok(mut g) = STATE.try_lock() else { return };
    let s = &mut *g;
    let order = s.kept.going().filter(|_| modsave::ready());
    if order.is_none() && s.actor.is_none() {
        return;
    }
    // SAFETY: by contract, throughout.
    unsafe {
        let pos = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
        if s.actor.is_some() {
            actor(image, me, s, order, pos, now);
            return;
        }
        let Some(o) = order else { return };
        let spot = &SPOTS[o.spot];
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
            let strict = now < since + 9_000;
            // The promised point alone at first: its ground may still load.
            let tried = if now < since + 5_000 { 1 } else { all.len() };
            let found = all[..tried].iter().copied().find_map(|p| Some((p, good(image, p, spot.z, strict)?)));
            let Some((p, z)) = found else {
                if now > since + 16_000 {
                    // Nobody is put in a wall: the deal is off.
                    tracing::warn!("alley: no open ground in {} (place {})", spot.area, o.spot);
                    s.kept.orders.retain(|x| x.id != o.id);
                    s.leave();
                    s.tell(now, "The buyer got nervous and left. You keep your stuff.");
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
        if s.skip > PEOPLE.len() || !spawn_allowed(image) {
            return;
        }
        let first = o.seed as usize / 13 + s.skip;
        let Some(model) = (0..PEOPLE.len()).map(|i| mm3(PEOPLE[(i + first) % PEOPLE.len()])).find(|&m| call(image + IS_MODEL_IN_CDIMAGE, &[m])[0] & 0xff != 0) else {
            tracing::warn!("alley: none of the people is in the game");
            s.skip = usize::MAX;
            return;
        };
        if let Some((task, holder)) = staff::ask(image, maker, model, at) {
            s.actor = Some(Actor { order: o, task: Some((task, holder, now)), entity: [0; 2], at, phase: Phase::Waits });
        }
    }
}

/// Where he is made: `ask` takes the height of his feet, as Skeeter's does.
fn feet(p: [f32; 2], ground: f32) -> [f32; 4] {
    [p[0], p[1], ground, 0.0]
}

/// The one there is: made, waiting, walking off or robbing him.
///
/// # Safety
/// As `maker_tick`.
unsafe fn actor(image: usize, me: Entity, s: &mut State, order: Option<Order>, pos: Pos, now: u64) {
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
            let unpin: extern "win64" fn(*mut u64) = std::mem::transmute(image + TASK_UNPIN);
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
            call(image + MISSION_ENTITY, &[e[0], e[1], 1, 1]);
            // (Radians, as everything of the title's here: in degrees he was
            // turned any way at all, 2026-12-24.)
            call(image + SET_HEADING, &[e[0], e[1], u64::from(a.at[3].to_radians().to_bits())]);
            for (native, v) in [(BLOCK_EVENTS, 1u64), (KEEP_TASK, 1), (INVINCIBLE, 1)] {
                call(image + native, &[e[0], e[1], v]);
            }
            call(image + FLEE_ATTRIBUTES, &[e[0], e[1], 0, 0]);
            call(image + staff::SCENARIO_IN_PLACE, &[e[0], e[1], u64::from(crate::shop::joaat(b"dps_stand")), 0, 1, 0, u64::from((-1.0f32).to_bits()), 0]);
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
        let far = { let q = unplace(&call(image + GET_COORDS, &[e[0], e[1], 1])); (q[0] - pos[0]).hypot(q[1] - pos[1]) };
        let mine = order.is_some_and(|o| o.id == a.order.id);
        let gone = match a.phase {
            Phase::Waits if !mine => {
                a.phase = Phase::WalkOff;
                false
            }
            Phase::Waits => far > LEAVE_AT,
            // (Called off: he left, got in a car or went down.)
            Phase::Hands { .. } if !mine => {
                a.phase = Phase::WalkOff;
                false
            }
            Phase::Hands { .. } if far > 4.0 || call(image + IN_ANY_VEHICLE, &[me[0], me[1], 0, 0, 0])[0] & 0xff != 0 || call(image + DEAD_OR_DYING, &[me[0], me[1], 1])[0] & 0xff != 0 => {
                tracing::info!("alley: he left before the hand-over, {far:.1} m off");
                a.phase = Phase::Waits;
                false
            }
            Phase::Hands { at, step } => {
                a.phase = hands(image, me, e, pos, a.at, at, step, now);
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
                let down = image + DOWN != 0 && call(image + DOWN, &[e[0], e[1]])[0] & 0xff != 0;
                let health = call(image + HEALTH, &[e[0], e[1]])[0] as i32;
                let limp = call(image + IS_RAGDOLL, &[e[0], e[1]])[0] & 0xff != 0;
                s.whole = s.whole.max(health);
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
                if call(image + DEAD_OR_DYING, &[me[0], me[1], 1])[0] & 0xff != 0 || far > 140.0 {
                    a.phase = Phase::Gone;
                    if let Some((i, n)) = s.taken.take() {
                        tracing::info!("alley: the robber got away with {} (health {health} of {}, limp {limp}, {far:.0} m off)", some(i, n), s.whole);
                        s.tell(now, format!("He got away with your {}.", DRUGS[i].name.to_lowercase()));
                    }
                    return;
                }
                if now >= told + 6_000 {
                    call(image + COMBAT_PED, &[e[0], e[1], me[0], me[1], 0, 0, u64::from(u32::MAX), 0]);
                    a.phase = Phase::Fights { told: now };
                }
                false
            }
            Phase::Gone => far > 70.0,
        };
        if gone {
            let mut h = e;
            call(image + MISSION_ENTITY, &[e[0], e[1], 1, 1]);
            call(image + DELETE_PED, &[h.as_mut_ptr() as u64]);
            tracing::info!("alley: the buyer {} is taken away", a.order.id);
            s.actor = None;
        }
    }
}

/// One look at the hand-over: what is next.
///
/// # Safety
/// As `maker_tick`.
#[allow(clippy::too_many_arguments)]
unsafe fn hands(image: usize, me: Entity, e: Entity, pos: Pos, his: [f32; 4], at: u64, step: u8, now: u64) -> Phase {
    let (give, take) = (crate::shop::joaat(GIVE_DICT), crate::shop::joaat(TAKE_DICT));
    // SAFETY: by contract, throughout; the settings are ours and as long as
    // the title's scripts make them.
    unsafe {
        let has = image + ASK_DICT != 0 && image + HAS_DICT != 0 && image + PLAY_CLIP != 0;
        match step {
            0 => {
                if has {
                    call(image + ASK_DICT, &[u64::from(give)]);
                    call(image + ASK_DICT, &[u64::from(take)]);
                }
                let (you, him) = (place(pos), place([his[0], his[1], his[2]]));
                call(image + CLEAR_TASKS, &[e[0], e[1], 0, 0]);
                call(image + TURN_TO, &[e[0], e[1], you[0], you[1], TURN_MS]);
                call(image + TURN_TO, &[me[0], me[1], him[0], him[1], TURN_MS]);
                Phase::Hands { at: now, step: 1 }
            }
            1 if now < at + TURN_MS => Phase::Hands { at, step },
            1 => {
                let ready = has && [give, take].iter().all(|d| call(image + HAS_DICT, &[u64::from(*d)])[0] & 0xff != 0);
                // (Without it the deal goes on all the same.)
                if !ready && has && now < at + 2_500 {
                    return Phase::Hands { at, step };
                }
                if !ready {
                    tracing::warn!("alley: no hand-over: its clip did not load (calls there: {has})");
                    return Phase::Settles;
                }
                for (who, dict) in [(e, take), (me, give)] {
                    let mut b = Block(clip_block(dict, crate::shop::joaat(HAND_CLIP)));
                    call(image + PLAY_CLIP, &[who[0], who[1], b.0.as_mut_ptr() as u64]);
                }
                tracing::info!("alley: the hand-over, {} ms after they turned", now - at);
                Phase::Hands { at: now, step: 2 }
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
    if let Some((i, n)) = s.taken.take() {
        s.kept.stash[i] += n;
        tracing::info!("alley: {} back from the robber", some(i, n));
        s.tell(now, format!("You got your {} back.", DRUGS[i].name.to_lowercase()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh() -> State {
        State { kept: Kept::default(), generation: 0, epoch: 1_000_000, next: 0, page: 0, dice: 77, actor: None, ground: None, ground_since: None, look: 0, skip: 0, paying: None, said: None, taken: None, limp: None, whole: 1, pos: [0.0; 3], juan: Juan::new() }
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
        for (i, d) in DRUGS.iter().enumerate() {
            assert!(!DRUGS[..i].iter().any(|x| x.name == d.name));
            assert!(d.street > d.cartel * 3 && d.street < d.cartel * 4, "{}", d.name);
            let each: Vec<f64> = (0..4).map(|p| f64::from(cost(i, p)) / f64::from(packs(i)[p].1)).collect();
            assert!(each.windows(2).all(|w| w[1] < w[0]), "{}: {each:?}", d.name);
            // A quarter of the deals go wrong: it still pays.
            assert!(f64::from(d.street) * 0.75 > each[0] * 1.5);
        }
        assert_eq!((some(6, 28).as_str(), some(3, 57).as_str(), some(4, 14).as_str()), ("28g of crystal", "57 pills", "14 tabs of acid"));
        assert_eq!((cost(6, 0), cost(7, 3)), (2_128, 80_750));
    }

    #[test]
    fn an_order_of_the_cartel_comes_and_is_listed_by_him() {
        let mut s = fresh();
        bought(&mut s, 6, 2, 0);
        assert_eq!((s.kept.stash[6], s.view().stash.len(), s.kept.on(6)), (453, 1, false));
        assert!(s.writes([0.0; 3]).is_none());
        s.kept.on = 1 << 6;
        assert!(s.writes([0.0; 3]).is_some());
    }

    #[test]
    fn juan_is_asked_for_a_drug_then_for_a_size() {
        let mut s = fresh();
        s.juan.clock(0);
        assert_eq!((s.juan.unread, s.juan.log.len(), s.juan.replies().len()), (0, 2, N));
        s.juan.sent(A_PACK, 0);
        assert_eq!(s.juan.log.len(), 2);
        s.juan.sent(A_DRUG + 6, 0);
        s.juan.clock(1_000);
        assert_eq!((s.juan.drug, s.juan.log.len(), s.juan.unread), (Some(6), 4, 1));
        assert_eq!(s.juan.replies()[1].1, "Quarter pound, 113g: $8,158");
        s.juan.sent(OTHER, 1_000);
        assert_eq!(s.juan.drug, None);
        s.juan.sent(A_DRUG + 6, 2_000);
        s.juan.sent(A_PACK + 1, 3_000);
        assert_eq!(s.juan.wants, Some((6, 1)));
        // (Nothing more until that is done.)
        let n = s.juan.log.len();
        s.juan.sent(OTHER, 3_000);
        assert_eq!(s.juan.log.len(), n);
        bought(&mut s, 6, 1, 3_000);
        assert_eq!((s.juan.wants, s.juan.drug, s.kept.stash[6]), (None, None, 113));
        s.juan.clock(9_000);
        assert!(s.juan.log.last().is_some_and(|l| l.1 == "anything else"));
        refused(&mut s, 9_000);
        s.juan.clock(12_000);
        assert!(s.juan.log.len() <= LOG && s.juan.log.last().is_some_and(|l| l.1.contains("money")));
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
            assert!(s.kept.orders.iter().all(|o| o.drug == 7 && WANTS.contains(&o.n) && (o.n * 315 * 89 / 100..=o.n * 347 * 5 / 4).contains(&o.pay)));
            assert!(s.kept.orders.iter().map(|o| o.n).sum::<u32>() <= 120);
            for o in &s.kept.orders {
                kinds[usize::from(o.kind)] += 1;
                assert!((SPOTS[o.spot].at[0][0] + 1300.0).hypot(SPOTS[o.spot].at[0][1] + 400.0) < FARTHEST);
                assert!(said(o).iter().all(|t| !t.is_empty()) && !coming(o).is_empty());
            }
            s.kept.orders.clear();
        }
        let all: u32 = kinds.iter().sum();
        assert!((9..=15).contains(&(kinds[1] * 100 / all)) && (9..=15).contains(&(kinds[2] * 100 / all)), "{kinds:?}");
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
    fn down_is_beaten() {
        assert!(!beaten(false, false, 120, 0) && !beaten(false, false, 90, 1_400));
        assert!(beaten(true, false, 0, 0) && beaten(false, true, 60, 0) && beaten(false, false, 0, 0) && beaten(false, false, 60, LIMP_MS));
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
