//! The Assassination Market (the owner's words, 2026-12-26): people there is
//! a price on, shown with a picture, for different money. He takes one, the
//! map shows where they are, and they walk or drive about, or stand somewhere
//! and do what people do (on the phone, a smoke), till he comes.
//!
//! Everyone here is made up; none is of the story. The pictures
//! (larp-gpu, phonescreen/hits.rs) show one of the looks the game has for that
//! kind of person. It gives whom it makes one of them by chance, so they are
//! dressed as in the picture (hitlooks.txt, read from the game's own files).
//!
//! The script thread keeps the list and pays (kept with the save, tag `hit`);
//! the rooms' maker thread makes the target and drives them about. Only the
//! one he took is ever made, and only when he is near.

use super::alley::{self, ACCURACY, ALLY, BLOCK_EVENTS, CLEAR_TASKS, COMBAT_ATTR, COMBAT_PED, DEAD_OR_DYING, DELETE_PED, DOES_EXIST, ENEMY, FLEE_ATTRIBUTES, GET_COORDS, GIVE_LOADOUT, HEALTH, IS_DEAD, KEEP_TASK, LOADOUT, LOADOUT_STAGE, MISSION_ENTITY, REL_BETWEEN, SET_HEADING, SET_REL, WANDER, spent};
use super::{GET_INTERIOR_FROM_ENTITY, IS_MODEL_IN_CDIMAGE, SET_ENTITY_VISIBLE, call, lottest, mm3, place, ray, spawn_allowed, staff, unplace, vehicles_near};
use crate::modaddr::Addr;
use crate::modsave::{self, field};
use crate::shopmap::{Marker, Status, Want};
use crate::shopmoney::money;
use crate::shopprompt::{self, Source};
use larp_hle::settings::shop::{self as menu, hitlist::{self, Press, Target, View}};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, OnceLock};

/// Where they are (hitplaces.rs).
#[path = "hitplaces.rs"]
pub(super) mod places;

type Entity = [u64; 2];
type Pos = [f32; 3];

const REQUEST_MODEL: Addr = Addr(0x446_1060);
const MODEL_LOADED: Addr = Addr(0x446_95e0);
const MODEL_RELEASE: Addr = Addr(0x446_0770);
const SET_COORDS: Addr = Addr(0x3c1_3760);
const SET_ROTATION: Addr = Addr(0x3c1_4d00);
const PED_IN_SEAT: Addr = Addr(0x4a8_5110);
const DELETE_VEHICLE: Addr = Addr(0x4a8_0530);
/// SET_VEHICLE_AS_NO_LONGER_NEEDED (its handle's address).
const VEHICLE_RELEASE: Addr = Addr(0x3c1_3060);
const CLOSEST_NODE_HEADING: Addr = Addr(0x445_dbe0);
/// TASK_VEHICLE_DRIVE_TO_COORD (ped 2, vehicle 2, place 2, speed, 0, 0, style, radius, -1).
const DRIVE_TO: Addr = Addr(0x44c_9120);
const INTO_VEHICLE: Addr = Addr(0x4bf_8ea0);
const LEAVE_ANY_VEHICLE: Addr = Addr(0x44c_7440);
const ENGINE_ON: Addr = Addr(0x4a9_3160);
/// TASK_GO_TO_COORD_ANY_MEANS (ped 2, place 2, speed, 0...).
const GO_TO: Addr = Addr(0x44c_5ef0);
/// IS_PED_SHOOTING and IS_PED_FLEEING (ped 2).
const IS_SHOOTING: Addr = Addr(0x4bd_1930);
const FLEEING: Addr = Addr(0x4bd_05e0);
/// _IS_PED_INTIMIDATED (ped 2): on the knees with fear (shopguards.rs).
const INTIMIDATED: Addr = Addr(0x4bd_0d20);
/// IS_PLAYER_FREE_AIMING_AT_ENTITY (player, entity 2) and
/// IS_PLAYER_TARGETTING_ENTITY (player, entity 2, flag). Found by their ids
/// alone: the keys are made up.
const FREE_AIM: Addr = Addr(0xf000_0001);
const TARGETTING: Addr = Addr(0xf000_0002);
/// TASK_HANDS_UP (ped 2, ms, to face 2, -1, 0).
const HANDS_UP: Addr = Addr(0x44c_6a30);
const ON_GROUND: Addr = Addr(0x4a9_4020);
/// As the hired guards have them (shopguards.rs).
const HELD_WEAPON: Addr = Addr(0x4a8_5c40);
const IS_ARMED: Addr = Addr(0x4a8_9230);
pub(super) const IN_COMBAT: Addr = Addr(0x3cd_46a0);
const COMBAT_ABILITY: Addr = Addr(0x3cd_79c0);
const SHOOT_RATE: Addr = Addr(0x3cd_84d0);
const COMBAT_RANGE: Addr = Addr(0x3cd_7d40);
const COMBAT_MOVEMENT: Addr = Addr(0x3cd_7cc0);

/// Drives as the game's own traffic does (shopdepot.rs), and in a hurry: past
/// lights and round the others. (The second is a guess from what the bits
/// were in the last game. One it does not move gets out, see `STUCK_SCARED`.)
const STYLE: u64 = 0x10_4087;
/// Out of a standing scenario at once: such a one does not take TASK_COMBAT_PED
/// (log of 2026-12-27 10:58: told eight times, never in combat).
const SCENARIO_EXIT: Addr = Addr(0x446_2480);
const CLEAR_NOW: Addr = Addr(0x44b_d5c0);
const COMBAT_HATED: Addr = Addr(0x44c_4930);
const FACING: Addr = Addr(0x4bd_03e0);
/// The game's guards: the role a script gives (3: guards, 0: none), whom they
/// keep an eye on, and how full the bar over them is (0 to 1).
const SET_ROLE: Addr = Addr(0x4bd_a630);
const GUARD_STATE: Addr = Addr(0x4bc_d780);
const RECOGNISE: Addr = Addr(0x4bd_3b60);
const AWARE: Addr = Addr(0x4bc_6bd0);
const SUSPICION: Addr = Addr(0x450_20c0);
const ANY_SUSPICIOUS: Addr = Addr(0x44f_c8b0);
/// The meter in the middle of the game's HUD.
const METER_VISIBLE: Addr = Addr(0x44c_d6e0);
const METER_VALUE: Addr = Addr(0x44c_d690);
const HURRY: u64 = 0x10_003c;
const SPEED: f32 = 15.0;
const FAST: f32 = 32.0;

/// (The owner's pick, 2026-12-26.)
const SPRITE: u32 = crate::shop::joaat(b"blip_emoji_skull");
const BLIP: u32 = 0x4849_5401;
/// The skull is over their head, not on them; in a car over its roof.
const OVER_HEAD: f32 = 1.3;
const OVER_ROOF: f32 = 1.9;
/// This near he has no need of it, and it is in his way; it is back a bit
/// farther off, so that it does not flicker.
const SKULL_OFF: f32 = 20.0;
const SKULL_ON: f32 = 27.0;
/// Not seen till they have the clothes of the picture on, so that they do not
/// change before his eyes: this long, and never this near.
const DRESSES_MS: u64 = 15_000;
const DRESSES_AT: f32 = 40.0;

/// Who wants one of them gone, why, and what for.
struct Case {
    name: &'static str,
    client: &'static str,
    why: &'static str,
    pay: u32,
}

impl Case {
    /// Easy, medium, hard or top, by what it pays: the more, the harder.
    fn level(&self) -> usize {
        PAYS.iter().rposition(|p| self.pay >= p.0).unwrap_or(0)
    }
}

/// The least and the most a job of each level pays; the bodyguards with the
/// target; how many of the level before he does for it (the owner,
/// 2026-12-26: more money is more danger, and the big ones are earned).
const PAYS: [(u32, u32); 4] = [(5_000, 10_000), (12_000, 25_000), (30_000, 45_000), (50_000, 75_000)];
const GUARDS: [usize; 4] = [0, 0, 2, 3];
const TOP: usize = 3;
const EARNED: u32 = 3;
/// In-game minutes after a top job till the next.
const TOP_WAIT: i64 = 48 * 60;
/// Cars without a seat for bodyguards.
const SMALL: [&str; 5] = ["cometretro", "deviant", "slamvan", "walton", "bison3800"];
const GUARD_MODELS: [&str; 3] = ["s_m_x_privatesecuritybodyguard_00", "s_m_x_aa_privatesecurityhigh_00", "s_m_x_aa_securityguard_00"];

struct Person {
    /// The name of a picture of his own in `catalog\targets`.
    file: &'static str,
    /// One after the other, each time they come on the list.
    cases: [Case; 3],
    model: &'static str,
    ways: Ways,
    /// The model and what it is called, the first that the game has.
    cars: &'static [(&'static str, &'static str)],
    /// What they do where they stand, one after the other.
    does: [u32; 3],
}

/// How they get about. Any of them may also just stand somewhere.
#[derive(Clone, Copy, PartialEq)]
enum Ways { Walks, Drives, Either }
use Ways::{Drives, Either, Walks};

#[derive(Clone, Copy, Debug, PartialEq)]
enum How { Walk, Stand, Drive }

impl Person {
    fn can(&self, how: How) -> bool {
        match how {
            How::Stand => true,
            How::Walk => self.ways != Drives,
            How::Drive => self.ways != Walks,
        }
    }
}

/// The game's own scenarios for people in the street, with their props. The
/// hashes are of its scenario files; where a name is known it is beside it.
/// All stand free: none needs a wall, a counter or a seat.
pub(super) mod does {
    /// stand_cellphone, stand_smoke, stand_drink, stand_armscrossed.
    pub(in super::super) const PHONE: u32 = 0xa987_83f1;
    pub(in super::super) const SMOKE: u32 = 0x53c5_566f;
    pub(super) const DRINK: u32 = 0x68aa_60cb;
    pub(in super::super) const ARMS_CROSSED: u32 = 0x2409_64f6;
    pub(super) const SELFIE: u32 = 0x966b_6182;
    pub(super) const EAT: u32 = 0xa399_ea23;
    pub(in super::super) const WAIT: u32 = 0xc631_5488;
    pub(super) const STRESSED: u32 = 0x151c_cb19;
    pub(super) const OUT_OF_BREATH: u32 = 0xcfc2_0df1;
    pub(super) const STRETCH: u32 = 0xd9fb_3c93;
    pub(super) const STRETCH_HER: u32 = 0x6559_1abb;
    pub(super) const SHAKE: u32 = 0x9d69_6a5a;
    pub(super) const NOTEBOOK: u32 = 0x3460_9dac;
    pub(super) const CLIPBOARD: u32 = 0xd5ba_327d;
    pub(super) const GOLF_CARD: u32 = 0xf9bc_476c;
    pub(super) const TABLET: u32 = 0x6715_19d0;
}

/// By the places the save and the faces know them by: new ones at the end.
static PEOPLE: [Person; 20] = [
    Person { file: "golfer", model: "a_m_o_aa_golfer_sport_mixed_mid_00", ways: Walks, cars: &[], does: [does::GOLF_CARD, does::PHONE, does::WAIT], cases: [
        Case { name: "Chip Vandermeer", client: "His wife", why: "Hid the house money before the divorce. She wants him gone first.", pay: 8_000 },
        Case { name: "Skip Hollister", client: "His business partner", why: "The firm has two million on his life. The firm needs two million.", pay: 14_000 },
        Case { name: "Ward Pennington", client: "A rival developer", why: "The last vote against a new beach tower. They vote on Friday.", pay: 18_000 },
    ] },
    Person { file: "biker", model: "a_m_x_aa_motorcycleclassic_casual_mixed_mid_00", ways: Either, cars: &[("deviant", "Schyster Deviant"), ("slamvan", "Vapid Slamvan"), ("stanier55", "Vapid Stanier '55")], does: [does::SMOKE, does::ARMS_CROSSED, does::DRINK], cases: [
        Case { name: "Duke Marrow", client: "His old club", why: "Rode off with the club's money and gave two names to the cops.", pay: 24_000 },
        Case { name: "Tank Oslo", client: "A rival club", why: "Runs guns on a road that another club says is theirs.", pay: 21_000 },
        Case { name: "Rusty Gage", client: "A crime family", why: "Speaks in court against the family next week.", pay: 34_000 },
    ] },
    Person { file: "tycoon", model: "a_m_o_aa_sugardaddy_mixed_mixed_high_00", ways: Drives, cars: &[("cometretro", "Pfister Comet '88"), ("schafters", "Benefactor Schafter S")], does: [does::PHONE, does::SMOKE, does::WAIT], cases: [
        Case { name: "Rex Calloway", client: "His wife", why: "Has a girlfriend and a new will. The old will pays his wife.", pay: 38_000 },
        Case { name: "Monty Sable", client: "Cheated investors", why: "Took the savings of two hundred people and walked free.", pay: 42_000 },
        Case { name: "Grant Lavelle", client: "A foreign government", why: "Paid for a coup that failed. The president there remembers.", pay: 60_000 },
    ] },
    Person { file: "dj", model: "s_m_x_aa_clubdj_00", ways: Walks, cars: &[], does: [does::PHONE, does::SMOKE, does::DRINK], cases: [
        Case { name: "DJ Nightshift", client: "A jealous husband", why: "Sees another man's wife after every show.", pay: 9_000 },
        Case { name: "DJ Low Tide", client: "A drug supplier", why: "Sold the supplier's pills in the club and kept the money.", pay: 13_000 },
        Case { name: "DJ Papaya", client: "His manager", why: "About to quit. The manager's cut is bigger if he dies famous.", pay: 8_000 },
    ] },
    Person { file: "tennis", model: "a_f_x_aa_activeweartennis_sport_mixed_mid_00", ways: Walks, cars: &[], does: [does::STRETCH_HER, does::PHONE, does::SHAKE], cases: [
        Case { name: "Tessa Quill", client: "A betting ring", why: "Took their money to lose the final. Then she won it.", pay: 12_500 },
        Case { name: "Brooke Tamsin", client: "Her ex-husband", why: "Got the house, the boat and the dog. He wants the boat back.", pay: 9_500 },
        Case { name: "Lacey Arden", client: "A rival's father", why: "Ranked one place above his daughter.", pay: 7_500 },
    ] },
    Person { file: "builder", model: "s_m_x_aa_constructionworker_00", ways: Either, cars: &[("bison3800", "Bravado Bison 3800"), ("reclaimer", "Vapid Reclaimer")], does: [does::CLIPBOARD, does::SMOKE, does::EAT], cases: [
        Case { name: "Bobby Pinch", client: "A victim's family", why: "His cheap concrete brought down a balcony. Three people died.", pay: 18_000 },
        Case { name: "Al Dunmore", client: "His boss", why: "Has photos of the bribes and meets a reporter on Monday.", pay: 16_000 },
        Case { name: "Hank Tilley", client: "His wife", why: "Has a second family across the bay. The first one found out.", pay: 9_000 },
    ] },
    Person { file: "undertaker", model: "s_m_x_aa_funeralhomestaff_00", ways: Drives, cars: &[("stanierg2", "Vapid Stanier"), ("stanier55", "Vapid Stanier '55")], does: [does::PHONE, does::SMOKE, does::NOTEBOOK], cases: [
        Case { name: "Victor Crane", client: "A foreign government", why: "Leads the opposition from exile. The election at home is close.", pay: 65_000 },
        Case { name: "Silas Mourne", client: "A drug cartel", why: "A prosecutor. He turned down their money twice.", pay: 45_000 },
        Case { name: "Edgar Vale", client: "A spy agency", why: "A diplomat who sells secrets to both sides. One side noticed.", pay: 58_000 },
    ] },
    Person { file: "socialite", model: "a_f_o_aa_plasticsurgery_mixed_mixed_high_00", ways: Drives, cars: &[("reblagts", "Übermacht Rebla GTS"), ("schafters", "Benefactor Schafter S")], does: [does::SELFIE, does::PHONE, does::SMOKE], cases: [
        Case { name: "Marlene Fontaine", client: "Her fifth husband", why: "Four rich husbands, four funerals. The fifth did some reading.", pay: 32_000 },
        Case { name: "Bibi Lacroix", client: "Her stepchildren", why: "Gets the whole estate if she makes it to the hearing.", pay: 34_000 },
        Case { name: "Delphine Marsh", client: "A senator", why: "Kept his letters. The price for them goes up every month.", pay: 40_000 },
    ] },
    Person { file: "cyclist", model: "a_m_o_aa_cyclist_sports_mixed_mid_00", ways: Walks, cars: &[], does: [does::STRETCH, does::NOTEBOOK, does::OUT_OF_BREATH], cases: [
        Case { name: "Norm Pickett", client: "A neighbor", why: "Reports the whole street to the city. Every single day.", pay: 6_000 },
        Case { name: "Clyde Farrow", client: "A crime family", why: "Kept their books for thirty years. Now he is writing his own.", pay: 24_000 },
        Case { name: "Milt Decker", client: "His nephew", why: "Owns land worth millions and will not sell. The nephew inherits.", pay: 8_500 },
    ] },
    Person { file: "fisher", model: "a_m_x_aa_genpopfishing_casual_mixed_mid_00", ways: Either, cars: &[("walton", "Declasse Walton"), ("bison4", "Bravado Bison")], does: [does::DRINK, does::SMOKE, does::EAT], cases: [
        Case { name: "Gus Tarpley", client: "A smuggler", why: "Found a package at sea and kept it. It had an owner.", pay: 14_000 },
        Case { name: "Earl Bodine", client: "His wife", why: "Goes fishing every weekend. Never once came home with a fish.", pay: 7_000 },
        Case { name: "Lonnie Swails", client: "A drug cartel", why: "Saw a boat unload at night and told the coast guard.", pay: 17_000 },
    ] },
    Person { file: "yachtsman", model: "a_m_x_aa_yachtwear_mixed_mixed_mid_00", ways: Either, cars: &[("schafters", "Benefactor Schafter S"), ("montagne", "Vapid Montagne")], does: [does::PHONE, does::STRESSED, does::SMOKE], cases: [
        Case { name: "Sonny Krell", client: "Three gangs", why: "Washed money for all three and lost some of it. Carries a gun now.", pay: 55_000 },
        Case { name: "Dorian Vance", client: "A foreign government", why: "An arms dealer. They paid him not to sell to the rebels. He did.", pay: 62_000 },
        Case { name: "Lyle Santoro", client: "His business partner", why: "About to sign a deal with the feds. The partner is in it.", pay: 44_000 },
    ] },
    Person { file: "heiress", model: "a_f_x_aa_wealthymansion_casual_mixed_mid_00", ways: Either, cars: &[("cometretro", "Pfister Comet '88"), ("montagne", "Vapid Montagne")], does: [does::PHONE, does::SELFIE, does::TABLET], cases: [
        Case { name: "Carla Voss", client: "Her brothers", why: "Their father left her everything. The brothers got a watch each.", pay: 42_000 },
        Case { name: "Ingrid Bellamy", client: "An oil company", why: "Owns the land under the new pipeline and will not sign.", pay: 52_000 },
        Case { name: "Simone Ashby", client: "A foreign government", why: "A reporter with proof of what a general did.", pay: 68_000 },
    ] },
    // Government officials (the owner, 2026-12-26).
    Person { file: "judge", model: "a_m_m_aa_corporate_formal_mixed_high_00", ways: Either, cars: &[("schafters", "Benefactor Schafter S"), ("montagne", "Vapid Montagne")], does: [does::PHONE, does::NOTEBOOK, does::WAIT], cases: [
        Case { name: "Judge Haskell", client: "A crime family", why: "Sentences their boss on Monday. He can't be bought.", pay: 58_000 },
        Case { name: "Judge Renfield", client: "A man he jailed", why: "Took a bribe to give him ten years. He served all of them.", pay: 36_000 },
        Case { name: "Judge Whitlock", client: "A private prison", why: "Stopped sending them people. Empty beds cost money.", pay: 40_000 },
    ] },
    Person { file: "detective", model: "s_m_x_aa_mutandis_agents_00", ways: Either, cars: &[("stanier55", "Vapid Stanier '55"), ("montagne", "Vapid Montagne")], does: [does::SMOKE, does::NOTEBOOK, does::PHONE], cases: [
        Case { name: "Det. Ray Kessler", client: "His old partner", why: "Kept the drug money for himself. His partner wants it back.", pay: 34_000 },
        Case { name: "Det. Al Marchetti", client: "A drug supplier", why: "Six months into a case that ends with the supplier in jail.", pay: 38_000 },
        Case { name: "Det. Walt Dreyer", client: "A witness", why: "Buried a murder for cash. The one who saw it wants to live.", pay: 22_000 },
    ] },
    Person { file: "narc", model: "s_m_m_dirtycops_00", ways: Either, cars: &[("stanier55", "Vapid Stanier '55")], does: [does::ARMS_CROSSED, does::PHONE, does::SMOKE], cases: [
        Case { name: "Officer Rusk", client: "A corner crew", why: "Robs their dealers and sells it all himself.", pay: 18_000 },
        Case { name: "Officer Tully", client: "His own squad", why: "Wore a wire for a month. The squad found out.", pay: 24_000 },
        Case { name: "Officer Brandt", client: "A gun runner", why: "Took the money and raided the boat anyway.", pay: 21_000 },
    ] },
    Person { file: "mayor", model: "a_m_m_aa_corporate_formal_mixed_high_00", ways: Either, cars: &[("schafters", "Benefactor Schafter S"), ("montagne", "Vapid Montagne")], does: [does::PHONE, does::SELFIE, does::WAIT], cases: [
        Case { name: "Mayor Glenn Abbot", client: "His deputy", why: "Runs again in the fall. His deputy is tired of waiting.", pay: 66_000 },
        Case { name: "Councilman Ferris", client: "A builder", why: "Took the money and voted against the casino anyway.", pay: 32_000 },
        Case { name: "Senator Garrick", client: "A foreign government", why: "Wants to cut off their weapons. The vote is close.", pay: 70_000 },
    ] },
    Person { file: "warden", model: "s_m_m_guard_prison_00", ways: Walks, cars: &[], does: [does::ARMS_CROSSED, does::CLIPBOARD, does::SMOKE], cases: [
        Case { name: "Warden Maddox", client: "A grieving family", why: "Their son died in his prison. The report says he fell.", pay: 16_000 },
        Case { name: "Warden Stroud", client: "A crime family", why: "Found the phones, the guards on their payroll and the tunnel.", pay: 24_000 },
        Case { name: "Warden Teague", client: "A former guard", why: "Fired him for talking about the missing money.", pay: 14_000 },
    ] },
    Person { file: "prosecutor", model: "s_m_x_aa_officeworkermid_00", ways: Either, cars: &[("schafters", "Benefactor Schafter S"), ("montagne", "Vapid Montagne")], does: [does::NOTEBOOK, does::PHONE, does::STRESSED], cases: [
        Case { name: "Dean Kirkwood", client: "A crime family", why: "Their trial starts in a week. No one else knows the case.", pay: 44_000 },
        Case { name: "Miles Ackerman", client: "A bank chief", why: "Won't drop the fraud case. The chief has asked nicely twice.", pay: 30_000 },
        Case { name: "Felix Lind", client: "A jealous coworker", why: "Next in line for the top job in the office.", pay: 9_000 },
    ] },
    // The forces (the owner, 2026-12-26). In the air base, which is hard enough to get into and out of for the most
    // money (2026-12-27): on foot there, without bodyguards.
    Person { file: "soldier", model: "s_m_x_aa_navycombat_00", ways: Either, cars: &[("montagne", "Vapid Montagne")], does: [does::ARMS_CROSSED, does::SMOKE, does::CLIPBOARD], cases: [
        Case { name: "Sgt. Dale Mercer", client: "A gun runner", why: "Sold rifles from the base, then asked for twice the price.", pay: 56_000 },
        Case { name: "Cpl. Wes Hardin", client: "His old squad", why: "Left two men behind and got a medal for it.", pay: 52_000 },
        Case { name: "Lt. Owen Strand", client: "An arms company", why: "Filmed their new missile failing. The contract is worth billions.", pay: 64_000 },
    ] },
    Person { file: "officer", model: "s_m_x_kl_navydressuniform_00", ways: Either, cars: &[("montagne", "Vapid Montagne"), ("schafters", "Benefactor Schafter S")], does: [does::PHONE, does::NOTEBOOK, does::ARMS_CROSSED], cases: [
        Case { name: "Adm. Boyd Larkin", client: "A foreign government", why: "Sank one of their ships and called it an accident.", pay: 70_000 },
        Case { name: "Capt. Neil Sarno", client: "A drug cartel", why: "Stops every boat they send. Eleven so far this year.", pay: 62_000 },
        Case { name: "Cmdr. Hugh Tasker", client: "His wife", why: "Has a wife in every port. Three of them talked.", pay: 56_000 },
    ] },
];
const N: usize = PEOPLE.len();
/// The first of the officials.
const OFFICIALS: usize = 12;

/// On the list at once.
const OPEN: usize = 4;
/// In-game minutes (five real seconds each): till an empty place on the list
/// is filled, how long one stays on it, how long he has for the one he took,
/// and how long one who was killed or got away is not on it.
const NEXT: i64 = 30;
const STAYS: i64 = 24 * 60;
const HAS: i64 = 8 * 60;
const RESTS: i64 = 24 * 60;
const HIDES: i64 = 6 * 60;
/// Not right beside him.
const NEAREST: f32 = 250.0;
/// Of 100, how many are at a place of their own (hitplaces.rs), and how many
/// of those who can are in its rooms.
const AT_HOME: u32 = 80;
const INDOORS: u32 = 85;

/// Made when he is this near to where they are, gone again beyond the other.
const MAKE_WALKS: f32 = 95.0;
const MAKE_DRIVES: f32 = 220.0;
/// In rooms: those are not there from farther off. Rooms not found for so
/// long: outside. He is near for so long and does not get in: they come out.
const MAKE_INSIDE: f32 = 60.0;
const ROOMS_MS: u64 = 10_000;
const COMES_OUT: u64 = 100_000;
/// How fast a driver goes on the map while nobody is near, metres a second.
const ROAMS: f32 = 13.0;
const LEAVE_AT: f32 = 360.0;
/// Shots this near are heard.
const HEARS: f32 = 60.0;
/// One who is scared and so far for so long got away.
const ESCAPE: f32 = 300.0;
const ESCAPE_MS: u64 = 10_000;
const ESCAPE_DRIVES: f32 = 450.0;
const ESCAPE_DRIVES_MS: u64 = 20_000;
/// On the ground and as good as dead for so long is done.
const LIMP_MS: u64 = 1_500;
/// A car that does not get on.
const STUCK_MS: u64 = 15_000;
const STUCK_SCARED: u64 = 4_000;
/// A gun pointed at them is seen from this near, on foot and from a car.
const SEES_GUN: f32 = 35.0;
const SEES_GUN_DRIVES: f32 = 50.0;
/// One with a gun starts it when he comes this near with his in hand.
const PICKS_FIGHT: f32 = 18.0;
/// From how far they begin to notice one with a gun in hand, and from how
/// near they do without a clear view.
const NOTICES: f32 = 25.0;
const FEELS: f32 = 4.0;
/// They are made guards this near.
const GUARD_AT: f32 = 70.0;
/// Hands stay up while it points at them, this long at most.
const HANDS_MS: u64 = 8_000;
/// How often one is made anew to look like the picture, if they cannot be
/// dressed like it, and only this far from him.
const ROLLS: u8 = 8;
const ROLL_M: f32 = 45.0;
/// Bodies and cars are taken away out of sight.
const GONE_M: f32 = 100.0;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Offer {
    id: u32,
    who: usize,
    /// Which of the names.
    name: usize,
    pay: u32,
    spot: usize,
    how: How,
    until: i64,
    taken: bool,
}

impl Offer {
    fn level(&self) -> usize {
        PEOPLE[self.who].cases[self.name].level()
    }

    /// Their bodyguards. In the air base they have the whole base.
    fn guards(&self) -> usize {
        if places::on_base(self.spot) { 0 } else { GUARDS[self.level()] }
    }

    fn armed(&self) -> bool {
        self.level() > 0
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Kept {
    offers: Vec<Offer>,
    /// In-game time the next one comes on the list.
    next: i64,
    last_id: u32,
    /// Of each level.
    done: [u32; 4],
    /// Till when there is no top job.
    top: i64,
    /// Which names of each were on the list (bits), and till when they rest.
    used: [u32; N],
    rest: [i64; N],
    /// A list from before they had places of their own (dev193): made anew.
    renew: bool,
}

impl Kept {
    fn lines(&self) -> Vec<String> {
        if *self == Kept::default() {
            return Vec::new();
        }
        let mut v = vec![format!("hit s next {} last {} easy {} medium {} hard {} top {} topwait {} places 1", self.next, self.last_id, self.done[0], self.done[1], self.done[2], self.done[3], self.top)];
        v.extend((0..N).filter(|&i| self.used[i] > 0 || self.rest[i] > 0).map(|i| format!("hit p {i} used {} rest {}", self.used[i], self.rest[i])));
        v.extend(self.offers.iter().map(|o| format!("hit o {} who {} name {} pay {} spot {} car {} still {} until {} taken {}", o.id, o.who, o.name, o.pay, o.spot, u8::from(o.how == How::Drive), u8::from(o.how == How::Stand), o.until, u8::from(o.taken))));
        v
    }

    fn parse(lines: &[String]) -> Kept {
        let mut k = Kept::default();
        for w in modsave::tagged(lines, "hit") {
            let n = |name: &str| field::<i64>(&w, name).unwrap_or(0);
            match w.first().copied() {
                Some("s") => {
                    let count = |name: &str| n(name).clamp(0, 1_000_000) as u32;
                    k.renew = n("places") == 0;
                    // (Saves of dev188 and dev189 have "done" alone.)
                    (k.next, k.last_id, k.top) = (n("next"), count("last"), n("topwait"));
                    k.done = [count("easy").max(count("done")), count("medium"), count("hard"), count("top")];
                }
                Some("p") => {
                    if let Some(i) = field::<usize>(&w, "p").filter(|&i| i < N) {
                        // (dev188 and dev189 counted: one name after the other.)
                        let before = (1i64 << n("seen").clamp(0, 3)) - 1;
                        (k.used[i], k.rest[i]) = ((n("used").clamp(0, 7) | before) as u32, n("rest"));
                    }
                }
                Some("o") => {
                    let at = |name: &str| field::<usize>(&w, name).unwrap_or(usize::MAX);
                    let o = Offer { id: n("o").clamp(0, 1_000_000) as u32, who: at("who"), name: at("name"), pay: n("pay").clamp(0, 1_000_000) as u32, spot: at("spot"), how: if n("car") == 1 { How::Drive } else if n("still") == 1 { How::Stand } else { How::Walk }, until: n("until"), taken: n("taken") == 1 };
                    // (One at a time is taken, and nobody is on it twice.)
                    let mut o = o;
                    if o.who < N && o.name < 3 && places::on_base(o.spot) {
                        // (Before dev199 they paid less and could drive off.)
                        o.pay = o.pay.max(PAYS[o.level()].0);
                        if o.how == How::Drive {
                            o.how = How::Walk;
                        }
                    }
                    if o.who < N && o.name < 3 && o.spot < places::ALL && k.offers.len() < OPEN && !k.offers.iter().any(|x| x.id == o.id || x.who == o.who) {
                        let taken = o.taken && k.taken().is_none();
                        k.offers.push(Offer { taken, ..o });
                    }
                }
                _ => {}
            }
        }
        k
    }

    /// The hardest level he has earned.
    fn open(&self) -> usize {
        self.done[..TOP].iter().take_while(|&&n| n >= EARNED).count()
    }

    fn taken(&self) -> Option<Offer> {
        self.offers.iter().copied().find(|o| o.taken)
    }
}

/// How the one he took is out there.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Stage {
    /// Not made: too far off, or their ground is not there yet (since when).
    Away { near: Option<u64>, look: u64 },
    /// Their car is asked for (since when), then being made.
    Car { model: u64, since: u64, making: Option<(usize, [u64; 4])>, at: [f32; 4] },
    /// Their car is there: they are asked for next (since when, how often in
    /// vain). Asked for at the car's own tick, nobody was ever made (the
    /// owner's drivers all walked, 2026-12-26).
    Seat { since: u64, look: u64, fails: u8, at: [f32; 4] },
    /// They are being made.
    Ped { task: usize, holder: [u64; 4], since: u64, at: [f32; 4] },
    There,
}

struct Run {
    id: u32,
    stage: Stage,
    ped: Entity,
    car: Entity,
    /// Where they are or were last.
    at: Pos,
    made: u64,
    /// On the wheel; where they are headed, and how they get on.
    drives: bool,
    to: Pos,
    spot: Pos,
    spot_at: u64,
    whole: i32,
    car_whole: i32,
    limp: Option<u64>,
    /// Since when they know.
    scared: Option<u64>,
    told: u64,
    lost: Option<u64>,
    tries: u8,
    doing: Doing,
    look: Look,
    dressed: u8,
    /// Not seen yet; since when their clothes are on.
    unseen: bool,
    ready: Option<u64>,
    /// Their clothes were looked at after they knew (for the log).
    checked: bool,
    /// Their bodyguards, when the next is asked for, and how often in vain;
    /// what was still being made when they were let go.
    crew: Vec<Mate>,
    crew_at: u64,
    crew_fails: u8,
    stale: Vec<Left>,
    rolls: u8,
    /// Looks in a row a gun was on them; since when their hands are up.
    aimed: u8,
    hands: Option<u64>,
    /// They were at the wheel; the last way they went, and how often they
    /// were stuck, one after the other.
    seated: bool,
    way: Option<f32>,
    jams: u8,
    /// How often ground was looked for; the rooms they are to be in (kept in
    /// memory), whether they are, and since when he is by them.
    looks: usize,
    rooms: u32,
    inside: bool,
    outside: bool,
    by: Option<u64>,
    /// How far the attack orders got (`tell`); whether the game was told that
    /// they are a guard; how sure they are of him.
    tells: u8,
    guard: bool,
    bar: Bar,
}

/// How sure they are that he comes for them: full, and they attack.
#[derive(Clone, Copy, Default)]
struct Bar {
    full: f32,
    /// Looked at last, and written to the log last (when, what).
    at: u64,
    logged: u64,
    was: (i32, i32),
    /// The game's own over them has moved: ours is not shown then.
    games: bool,
}

impl Bar {
    /// `d` metres off, seen or not, `dt` seconds on: about three seconds at
    /// the edge of a fight, one right before them.
    fn step(&mut self, seen: bool, d: f32, dt: f32) {
        let takes = 1.0 + 2.0 * ((d - FEELS) / (PICKS_FIGHT - FEELS)).max(0.0);
        self.full = (self.full + if seen && d < NOTICES { dt / takes } else { -dt / 5.0 }).clamp(0.0, 1.0);
    }
}

/// A bodyguard of the target.
struct Mate {
    ped: Entity,
    making: Option<(usize, [u64; 4], u64)>,
    whole: i32,
    /// In their car.
    rides: bool,
    told: u64,
    tells: u8,
    guard: bool,
    /// Stands in a pose.
    stood: bool,
    over: bool,
    /// In the log last: in combat, with what.
    shown: (bool, u32),
}

/// Whether they look as in the picture. The maker thread asks, the script
/// thread, where the game dresses people, does it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Look {
    Want,
    /// Asked for, since when.
    Asked(u64),
    /// As good as it gets.
    Done,
    /// They could not be dressed.
    Not,
}

impl Run {
    fn new(o: &Offer) -> Run {
        Run {
            id: o.id, stage: Stage::Away { near: None, look: 0 }, ped: [0; 2], car: [0; 2], at: home(o), made: 0, drives: false, to: [0.0; 3], spot: [0.0; 3], spot_at: 0, whole: 1, car_whole: 1,
            limp: None, scared: None, told: 0, lost: None, tries: 0, doing: Doing::default(),
            look: Look::Want, dressed: 0, unseen: false, ready: None, checked: false, crew: Vec::new(), crew_at: 0, crew_fails: 0, stale: Vec::new(), rolls: 0, aimed: 0, hands: None, seated: false, way: None, jams: 0,
            looks: 0, rooms: 0, inside: false, outside: false, by: None, tells: 0, guard: false, bar: Bar::default(),
        }
    }

    /// What the meter on the HUD shows of them, if anything.
    fn meter(&self, now: u64) -> Option<f32> {
        if !matches!(self.stage, Stage::There) || self.bar.games || self.bar.full <= 0.0 {
            return None;
        }
        match self.scared {
            None => Some(self.bar.full),
            // (A moment full, then it is a fight.)
            Some(t) => (now < t + 1_000).then_some(1.0),
        }
    }
}

fn home(o: &Offer) -> Pos {
    places::middle(o.spot)
}

/// What came of it, from the maker thread to the script thread.
#[derive(Clone, Copy, Debug, PartialEq)]
enum End {
    Killed(u32),
    Lost(u32),
    /// Nobody could be made there: they are somewhere else.
    Moved(u32),
    /// They came out of the rooms they were in; the job goes on.
    Out(u32),
}

/// Bodies, cars and those let go: taken away once he is far.
struct Left {
    ped: Entity,
    car: Entity,
    /// Still being made when it was over: the task, its pin, whether a car,
    /// and the model to give back.
    making: Option<(usize, [u64; 4], u64)>,
    since: u64,
}

struct State {
    kept: Kept,
    generation: u64,
    epoch: i64,
    next: u64,
    page: u64,
    dice: u32,
    pos: Pos,
    run: Option<Run>,
    ends: Vec<End>,
    left: Vec<Left>,
    /// Places nobody could be put in since the game began.
    bad: Vec<usize>,
    said: Option<(String, u64)>,
    maker: u64,
    /// What the HUD's meter shows because of us.
    meter: Option<f32>,
    /// He is so near that the skull is off.
    near: bool,
}

static STATE: Mutex<State> = Mutex::new(State {
    kept: Kept { offers: Vec::new(), next: 0, last_id: 0, done: [0; 4], top: 0, used: [0; N], rest: [0; N], renew: false },
    generation: 0, epoch: 0, next: 0, page: 0, dice: 0x2545_f491, pos: [0.0; 3], run: None, ends: Vec::new(), left: Vec::new(), bad: Vec::new(), said: None, maker: 0, meter: None, near: false,
});

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

pub(crate) fn save_lines() -> Vec<String> {
    state().kept.lines()
}

pub(crate) fn restore(lines: &[String]) {
    let kept = Kept::parse(lines);
    tracing::info!("hits: {} on the list, {:?} done", kept.offers.len(), kept.done);
    let mut s = state();
    (s.kept, s.said) = (kept, None);
    // (Of before the load: the maker thread lets go of what is still there.)
    s.ends.clear();
    drop(s);
    crate::shopmap::refresh();
}

pub(crate) fn is_mod_actor(ped: Entity) -> bool {
    STATE.try_lock().map_or(true, |s| s.run.as_ref().is_some_and(|r| r.ped == ped || r.crew.iter().any(|m| m.ped == ped)) || s.left.iter().any(|l| l.ped == ped))
}

pub(crate) fn is_marker(key: u32) -> bool {
    key == BLIP
}

/// Whether the skull is off, `d` metres from them.
fn too_near(d: f32, was: bool) -> bool {
    d < if was { SKULL_ON } else { SKULL_OFF }
}

fn above(at: Pos, drives: bool) -> Pos {
    [at[0], at[1], at[2] + if drives { OVER_ROOF } else { OVER_HEAD }]
}

/// The skull on the map: over their head, wherever they go; none right by
/// them.
pub(crate) fn marker() -> Option<Marker> {
    let mut s = state();
    let o = s.kept.taken()?;
    let there = s.run.as_ref().filter(|r| r.id == o.id && r.stage == Stage::There).map(|r| (r.at, r.drives));
    s.near = there.is_some_and(|(at, _)| too_near(flat(at, s.pos).hypot(at[2] - s.pos[2]), s.near));
    if s.near {
        return None;
    }
    let at = match there {
        Some((at, drives)) => above(at, drives),
        None => s.run.as_ref().filter(|r| r.id == o.id).map_or(home(&o), |r| r.at),
    };
    at.iter().all(|v| v.is_finite()).then(|| Marker::new(Want { key: BLIP, at, sprite: SPRITE, label: 0 }, PEOPLE[o.who].cases[o.name].name, Status::Destination))
}

/// Where the skull is to be in this frame, once they are there.
///
/// # Safety
/// As `call`, on a script thread.
pub(crate) unsafe fn skull(image: usize) -> Option<Pos> {
    let (ped, drives) = {
        let s = STATE.try_lock().ok()?;
        let r = s.run.as_ref().filter(|r| r.stage == Stage::There)?;
        (r.ped, r.drives)
    };
    // SAFETY: by contract.
    let at = unsafe {
        if !there(image, ped) {
            return None;
        }
        unplace(&call(image + GET_COORDS, &[ped[0], ped[1], 1]))
    };
    at.iter().all(|v| v.is_finite()).then(|| above(at, drives))
}

fn flat(a: Pos, b: Pos) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// His own picture of them, if he put one there. Looked for once.
fn photo(who: usize) -> Option<PathBuf> {
    static ALL: OnceLock<Vec<Option<PathBuf>>> = OnceLock::new();
    ALL.get_or_init(|| {
        let dir = crate::shopphone::pictures().join("targets");
        PEOPLE.iter().map(|p| Some(dir.join(format!("{}.png", p.file))).filter(|p| p.is_file())).collect()
    })[who].clone()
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
        self.said = Some((text, now + 6_000));
    }

    /// A place for `who`, not beside him and not where another is: mostly one
    /// of their own, and some near, some far off.
    fn place(&mut self, who: usize, inside: bool) -> usize {
        let away = |i: usize| flat(places::middle(i), self.pos);
        let free = |i: &usize| away(*i) > NEAREST && !self.bad.contains(i) && self.kept.offers.iter().all(|o| o.spot != *i);
        let mut all: Vec<usize> = places::of(PEOPLE[who].file).into_iter().filter(free).collect();
        let rooms: Vec<usize> = all.iter().copied().filter(|&i| places::has_rooms(i)).collect();
        let street: Vec<usize> = (0..alley::SPOTS.len()).filter(free).collect();
        // (How many of the list are as far off as each.)
        let mut bands = [0; 4];
        for o in &self.kept.offers {
            bands[places::band(away(o.spot))] += 1;
        }
        let far: Vec<(usize, usize)> = (0..places::ALL).map(|i| (i, bands[places::band(away(i))])).collect();
        if inside && !rooms.is_empty() {
            all = rooms;
        } else if all.is_empty() || (!places::on_base(all[0]) && self.roll(100) >= AT_HOME) {
            all = street;
        }
        let least = all.iter().map(|&i| far[i].1).min().unwrap_or(0);
        all.retain(|&i| far[i].1 == least);
        if all.is_empty() { 0 } else { all[self.roll(all.len() as u32) as usize] }
    }

    /// Another place for one who could not be put where they were: near him,
    /// he came all the way.
    fn other_place(&mut self) -> usize {
        let away = |i: &usize| flat(places::middle(*i), self.pos);
        let mut all: Vec<usize> = (0..alley::SPOTS.len()).filter(|i| away(i) > NEAREST && !self.bad.contains(i) && self.kept.offers.iter().all(|o| o.spot != *i)).collect();
        all.sort_by(|a, b| away(a).total_cmp(&away(b)));
        all.truncate(3);
        if all.is_empty() { 0 } else { all[self.roll(all.len() as u32) as usize] }
    }

    /// Another one on the list, if there is room and somebody for it.
    fn offer(&mut self) -> Option<Offer> {
        if self.kept.offers.len() >= OPEN {
            return None;
        }
        let epoch = self.epoch;
        let open = self.kept.open();
        // (One top job at a time, and none for a while after it.)
        let goal = if open == TOP && (epoch < self.kept.top || self.kept.offers.iter().any(|o| o.level() == TOP)) { TOP - 1 } else { open };
        // One of the hardest he may do is always there; the rest is mixed.
        let mut levels: Vec<usize> = (0..=goal).collect();
        let first = if self.kept.offers.iter().any(|o| o.level() == goal) { self.roll(goal as u32 + 1) as usize } else { goal };
        levels.sort_by_key(|&l| (l != first, std::cmp::Reverse(l)));
        let all: Vec<(usize, usize)> = (0..N).filter(|&i| self.kept.rest[i] <= epoch && !self.kept.offers.iter().any(|o| o.who == i)).flat_map(|i| (0..3).map(move |c| (i, c))).collect();
        let mut who: Vec<(usize, usize)> = levels.iter().map(|&l| all.iter().copied().filter(|&(i, c)| PEOPLE[i].cases[c].level() == l).collect::<Vec<_>>()).find(|v| !v.is_empty())?;
        // (Nobody comes back from the dead while there are others.)
        if who.iter().all(|&(i, c)| self.kept.used[i] >> c & 1 != 0) {
            for &(i, c) in &who {
                self.kept.used[i] &= !(1 << c);
            }
        }
        who.retain(|&(i, c)| self.kept.used[i] >> c & 1 == 0);
        // (An official is there most of the time.)
        if self.kept.offers.iter().all(|o| o.who < OFFICIALS) && who.iter().any(|x| x.0 >= OFFICIALS) {
            who.retain(|x| x.0 >= OFFICIALS);
        }
        // (Always one who walks, one who drives and one who stands among them.)
        let missing: Vec<How> = [How::Drive, How::Walk, How::Stand].into_iter().filter(|&h| self.kept.offers.iter().all(|o| o.how != h)).collect();
        let want = missing.first().copied().filter(|_| self.kept.offers.len() + missing.len() + 1 >= OPEN);
        if let Some(how) = want {
            let can: Vec<(usize, usize)> = who.iter().copied().filter(|&(i, _)| PEOPLE[i].can(how)).collect();
            if !can.is_empty() {
                who = can;
            }
        }
        let (i, name) = who[self.roll(who.len() as u32) as usize];
        let p = &PEOPLE[i];
        let level = p.cases[name].level();
        let ways: Vec<How> = [How::Walk, How::Stand, How::Drive].into_iter().filter(|&h| p.can(h)).collect();
        // (A top one has their car and their people, and gets away in it.)
        let home = places::of(p.file).into_iter().any(places::has_rooms) && self.roll(100) < INDOORS;
        let how = if level == TOP { How::Drive } else if home { How::Stand } else { want.filter(|&h| p.can(h)).unwrap_or_else(|| ways[self.roll(ways.len() as u32) as usize]) };
        let spot = self.place(i, how == How::Stand && home);
        // (In the base they stay in it.)
        let how = if places::on_base(spot) { [How::Walk, How::Stand][self.roll(2) as usize] } else { how };
        // (10 percent up or down, in steps of 250, and never of another level.)
        let pay = ((p.cases[name].pay * (90 + self.roll(21)) / 100 + 125) / 250 * 250).clamp(PAYS[level].0, PAYS[level].1);
        self.kept.last_id = self.kept.last_id % 1_000_000 + 1;
        let o = Offer { id: self.kept.last_id, who: i, name, pay, spot, how, until: epoch + (STAYS - 240 * self.kept.offers.len() as i64) * 60, taken: false };
        self.kept.used[i] |= 1 << name;
        self.kept.offers.push(o);
        Some(o)
    }

    fn drop_offer(&mut self, id: u32, rest: i64) -> Option<Offer> {
        let at = self.kept.offers.iter().position(|o| o.id == id)?;
        let o = self.kept.offers.remove(at);
        self.kept.rest[o.who] = self.epoch + rest * 60;
        self.kept.next = self.kept.next.max(self.epoch + NEXT * 60);
        Some(o)
    }

    fn clock(&mut self, now: u64) {
        let epoch = self.epoch;
        // (The title's clock went back: a load of an older save.)
        if self.kept.next > epoch + 24 * 3_600 {
            self.kept.next = 0;
        }
        self.kept.top = self.kept.top.min(epoch + TOP_WAIT * 60);
        for r in &mut self.kept.rest {
            if *r > epoch + 2 * RESTS * 60 {
                *r = 0;
            }
        }
        for o in &mut self.kept.offers {
            o.until = o.until.min(epoch + STAYS * 60);
        }
        // (Not while he is at it.)
        let at_it = self.run.as_ref().is_some_and(|r| r.stage == Stage::There && (r.scared.is_some() || flat(r.at, self.pos) < 250.0));
        if let Some(o) = self.kept.taken().filter(|o| epoch >= o.until && !at_it) {
            self.drop_offer(o.id, HIDES);
            self.after(&o);
            self.tell(now, format!("You took too long. {} left town.", PEOPLE[o.who].cases[o.name].name));
            crate::shopmap::refresh();
        }
        self.kept.offers.retain(|o| o.taken || epoch < o.until);
        // The first time the list is full at once; also when jobs he has not
        // earned yet are taken off it (a list of dev189).
        let (n, open) = (self.kept.offers.len(), self.kept.open());
        self.kept.offers.retain(|o| o.taken || o.level() <= open);
        if std::mem::take(&mut self.kept.renew) {
            self.kept.offers.retain(|o| o.taken);
        }
        let first = self.kept.last_id == 0 || self.kept.offers.len() < n;
        while (first || epoch >= self.kept.next) && let Some(o) = self.offer() {
            tracing::info!("hits: {o:?}: {} in {}", PEOPLE[o.who].cases[o.name].name, places::area(o.spot));
            self.kept.next = epoch + NEXT * 60;
        }
    }

    /// After a top job there is none for a while.
    fn after(&mut self, o: &Offer) {
        if o.level() == TOP {
            self.kept.top = self.epoch + TOP_WAIT * 60;
        }
    }

    fn ended(&mut self, end: End, now: u64) {
        tracing::info!("hits: {end:?}");
        match end {
            End::Killed(id) => {
                let Some(o) = self.drop_offer(id, RESTS) else { return };
                self.after(&o);
                let open = self.kept.open();
                self.kept.done[o.level()] += 1;
                let more = if self.kept.open() > open { format!(" {} jobs are open now.", hitlist::LEVELS[self.kept.open()]) } else { String::new() };
                crate::shopbank::put(o.pay.into(), "Assassination");
                self.tell(now, format!("{} is dead. {} is in your bank.{more}", PEOPLE[o.who].cases[o.name].name, money(o.pay.into())));
            }
            End::Lost(id) => {
                let Some(o) = self.drop_offer(id, HIDES) else { return };
                self.after(&o);
                self.tell(now, format!("{} got away. The job is gone.", PEOPLE[o.who].cases[o.name].name));
            }
            End::Moved(id) => {
                if let Some(o) = self.kept.offers.iter().find(|o| o.id == id) {
                    self.bad.push(o.spot);
                }
                let spot = self.other_place();
                let Some(o) = self.kept.offers.iter_mut().find(|o| o.id == id) else { return };
                o.spot = spot;
                let name = PEOPLE[o.who].cases[o.name].name;
                self.tell(now, format!("{name} moved to {}. Check your map.", places::area(spot)));
            }
            End::Out(id) => {
                if let Some(o) = self.kept.offers.iter().find(|o| o.id == id) {
                    let name = PEOPLE[o.who].cases[o.name].name;
                    self.tell(now, format!("{name} is outside now."));
                }
            }
        }
        crate::shopmap::refresh();
    }

    fn asked(&mut self, now: u64) {
        match hitlist::take_ask() {
            None => return,
            Some(Press::Take(id)) => {
                if self.kept.taken().is_some() {
                    menu::status("Finish your other job first.");
                    return;
                }
                let until = self.epoch + HAS * 60;
                let Some(o) = self.kept.offers.iter_mut().find(|o| o.id == id) else {
                    menu::status("Somebody else took that job.");
                    return;
                };
                (o.taken, o.until) = (true, until);
                let o = *o;
                tracing::info!("hits: he took {o:?}");
                menu::status(format!("{} is marked on your map: {}.", PEOPLE[o.who].cases[o.name].name, places::area(o.spot)));
            }
            Some(Press::Drop(id)) => {
                if let Some(o) = self.drop_offer(id, HIDES) {
                    self.tell(now, format!("You called off the job on {}.", PEOPLE[o.who].cases[o.name].name));
                }
            }
        }
        crate::shopmap::refresh();
    }

    fn view(&self) -> View {
        View {
            ready: true,
            done: self.kept.done.iter().sum(),
            more: Some(self.kept.open()).filter(|&l| l < TOP).map(|l| (EARNED - self.kept.done[l], l)),
            wait: Some(self.kept.top - self.epoch).filter(|&s| s > 0 && self.kept.open() == TOP).map(|s| (s as u32).div_ceil(3_600)),
            targets: self.kept.offers.iter().map(|o| {
                let p = &PEOPLE[o.who];
                let at = self.run.as_ref().filter(|r| r.id == o.id).map_or(home(o), |r| r.at);
                Target {
                    id: o.id, face: o.who, photo: photo(o.who), name: p.cases[o.name].name, about: p.cases[o.name].why, client: p.cases[o.name].client, pay: o.pay, area: places::area(o.spot), away: alley::away(flat(at, self.pos)),
                    level: o.level(), guards: o.guards(), taken: o.taken,
                }
            }).collect(),
        }
    }
}

/// What they drive: the model and what it is called. (The pages say neither
/// this nor whether they walk or stand: the owner, 2026-12-26.)
fn car_of(o: &Offer) -> (&'static str, &'static str) {
    let mut all = PEOPLE[o.who].cars.to_vec();
    if o.guards() > 0 {
        all.retain(|c| !SMALL.contains(&c.0));
    }
    all.get(o.id as usize % all.len().max(1)).copied().unwrap_or(("stanierg2", "Vapid Stanier"))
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
    s.next = now + if s.meter.is_some() { 100 } else { 200 };
    // SAFETY: by contract, throughout.
    unsafe {
        meter(image, s, now);
        let epoch = crate::shopclock::epoch(image);
        if epoch <= 0 || crate::shopclock::standing() {
            return;
        }
        s.epoch = epoch;
        s.dice ^= now as u32;
        let me = call(original, &[]);
        if [me[0], me[1]] == [0; 2] {
            return;
        }
        s.pos = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
    }
    // SAFETY: as above.
    unsafe { dress(image, s, now) };
    for end in std::mem::take(&mut s.ends) {
        s.ended(end, now);
    }
    s.clock(now);
    s.asked(now);
    if s.said.as_ref().is_some_and(|x| now >= x.1) {
        s.said = None;
    }
    // (Any line of something he stands at goes first.)
    shopprompt::offer(Source::Hits, s.said.as_ref().map(|x| (45.0, x.0.clone())));
    if now >= s.page {
        s.page = now + 600;
        hitlist::publish(s.view());
    }
}

/// The game's own meter on the HUD, while someone notices him and the game
/// shows nothing over them. Only touched for that: missions use it too.
///
/// # Safety
/// On the hook's script thread.
unsafe fn meter(image: usize, s: &mut State, now: u64) {
    let want = s.run.as_ref().and_then(|r| r.meter(now));
    if want == s.meter || image + METER_VISIBLE == 0 || image + METER_VALUE == 0 {
        return;
    }
    // SAFETY: by contract.
    unsafe {
        call(image + METER_VALUE, &[u64::from(want.unwrap_or(0.0).to_bits())]);
        if want.is_some() != s.meter.is_some() {
            call(image + METER_VISIBLE, &[u64::from(want.is_some())]);
            tracing::info!("hits: bar: the HUD's meter {}", if want.is_some() { "on" } else { "off" });
        }
    }
    s.meter = want;
}

/// What each wears in their picture: the game's outfit, the head, and every
/// piece with its state. By the places of PEOPLE.
struct Clothes {
    outfit: u32,
    head: u32,
    pieces: Vec<[u32; 2]>,
}

fn clothes() -> &'static [Option<Clothes>] {
    static ALL: OnceLock<Vec<Option<Clothes>>> = OnceLock::new();
    ALL.get_or_init(|| PEOPLE.iter().map(|p| read_clothes(include_str!("hitlooks.txt"), p.file)).collect())
}

/// "golfer <outfit> <piece>:<state> <piece>:<state>* ...", * the head.
fn read_clothes(all: &str, file: &str) -> Option<Clothes> {
    let mut w = all.lines().map(str::split_whitespace).find_map(|mut w| (w.next() == Some(file)).then_some(w))?;
    let hex = |s: &str| u32::from_str_radix(s, 16).ok();
    let mut c = Clothes { outfit: hex(w.next()?)?, head: 0, pieces: Vec::new() };
    for piece in w {
        let (id, state) = piece.split_once(':')?;
        let id = hex(id)?;
        if state.ends_with('*') {
            c.head = id;
        }
        c.pieces.push([id, hex(state.trim_end_matches('*'))?]);
    }
    (c.head != 0).then_some(c)
}

/// Dresses the one who was just made as in their picture.
///
/// # Safety
/// On the hook's script thread.
unsafe fn dress(image: usize, s: &mut State, now: u64) {
    use crate::shophome::wardrobe;
    let Some(o) = s.kept.taken() else { return };
    let Some(r) = s.run.as_mut().filter(|r| r.id == o.id && r.stage == Stage::There) else { return };
    let Some(c) = &clothes()[o.who] else { return };
    // (Whether they still have it all on a moment after they knew.)
    if !r.checked && r.scared.is_some_and(|t| now >= t + 2_000) {
        r.checked = true;
        // SAFETY: by contract; only read.
        let on = unsafe { there(image, r.ped).then(|| wardrobe::wears(image, r.ped, &c.pieces, c.head)).flatten() };
        tracing::info!("hits: {} knows and has {on:?} of {} pieces on", PEOPLE[o.who].file, c.pieces.len());
    }
    if !matches!(r.look, Look::Want | Look::Asked(_)) {
        return;
    }
    // SAFETY: by contract, throughout.
    unsafe {
        if !there(image, r.ped) || s.generation != modsave::generation() {
            return;
        }
        match r.look {
            // (The game is done with them a moment after they are there.)
            Look::Want if now >= r.made + 500 => {
                let (outfit, _) = wardrobe::outfit_of(image, r.ped);
                let on = wardrobe::wears(image, r.ped, &c.pieces, c.head);
                let same = on.is_some_and(|(n, head)| head && n == c.pieces.len());
                r.look = if same {
                    Look::Done
                } else if wardrobe::dress_as(image, r.ped, &c.pieces, c.head) {
                    Look::Asked(now)
                } else {
                    Look::Not
                };
                tracing::info!("hits: {} came in outfit {outfit:08x}, the picture's is {:08x}, {on:?} of {} pieces on: {:?}", PEOPLE[o.who].file, c.outfit, c.pieces.len(), r.look);
            }
            Look::Asked(since) if now >= since + 1_500 => {
                let on = wardrobe::wears(image, r.ped, &c.pieces, c.head);
                let all = on.is_some_and(|(n, head)| head && n == c.pieces.len());
                // (More of them come in over the seconds. The title takes no
                // second word for one it has not put on yet.)
                if !all && now < since + 12_000 {
                    return;
                }
                // (Some pieces, the head among them, were not on after the
                // first time, 2026-12-26: what is missing is asked for again.)
                r.look = if all {
                    Look::Done
                } else if r.unseen && r.dressed < 1 && wardrobe::dress_as(image, r.ped, &c.pieces, c.head) {
                    r.dressed += 1;
                    Look::Asked(now)
                } else if on.is_some_and(|(n, _)| 2 * n >= c.pieces.len()) {
                    Look::Done
                } else {
                    Look::Not
                };
                tracing::info!("hits: {} has {on:?} of {} pieces on after {} ms (again {}): {:?}", PEOPLE[o.who].file, c.pieces.len(), now - since, r.dressed, r.look);
            }
            _ => {}
        }
    }
}

/// The road nearest to one of some places round `c`, `near` to `far` from him.
///
/// # Safety
/// As `call`.
unsafe fn road(image: usize, c: Pos, him: Pos, turn: f32, near: f32, far: f32) -> Option<[f32; 4]> {
    let cars = vehicles_near(image, c, 280.0);
    for r in [0.0f32, 25.0, 55.0, 90.0, 130.0, 170.0] {
        for k in 0..if r == 0.0 { 1 } else { 6 } {
            let a = turn + k as f32 * std::f32::consts::FRAC_PI_3;
            // SAFETY: by contract.
            let Some(at) = (unsafe { node(image, [c[0] + a.sin() * r, c[1] + a.cos() * r, c[2]]) }) else { continue };
            let here = [at[0], at[1], at[2]];
            if !(near..=far).contains(&flat(here, him)) || flat(here, c) > 260.0 || cars.iter().any(|v| flat(v.1, here) < 7.0) {
                continue;
            }
            // SAFETY: as above; the map's ground, once it is there.
            let Some((_, ground)) = (unsafe { ray(image, [at[0], at[1], at[2] + 3.0], [at[0], at[1], at[2] - 4.0], 1) }) else { continue };
            return Some([at[0], at[1], ground[2], at[3]]);
        }
    }
    None
}

/// The nearest road node: its place and heading in degrees.
///
/// # Safety
/// As `call`.
pub(crate) unsafe fn node(image: usize, p: Pos) -> Option<[f32; 4]> {
    #[repr(align(16))]
    struct Out<T>(T);
    let (q, mut node, mut heading) = (place(p), Out([0u64; 4]), Out([0f32; 4]));
    // SAFETY: by contract; the native's own out cells.
    let found = unsafe { call(image + CLOSEST_NODE_HEADING, &[q[0], q[1], node.0.as_mut_ptr() as u64, heading.0.as_mut_ptr() as u64, 1, u64::from(3.0f32.to_bits()), 0])[0] } & 0xff != 0;
    let at = unplace(&node.0);
    // (Radians, says ViceHook; degrees in other builds.)
    let turn = if heading.0[0].abs() <= std::f32::consts::TAU + 0.01 { heading.0[0].to_degrees() } else { heading.0[0] };
    (found && at.iter().all(|v| v.is_finite()) && at != [0.0; 3]).then_some([at[0], at[1], at[2], turn])
}

/// Which way a leg goes: any at all, back when far from where they belong,
/// away from him when they are scared. `r` is 0 to 1.
fn heading(at: Pos, home: Pos, from: Option<Pos>, r: f32) -> f32 {
    use std::f32::consts::{FRAC_PI_2, TAU};
    let to = |p: Pos, away: f32| ((p[0] - at[0]) * away).atan2((p[1] - at[1]) * away);
    match from {
        Some(him) => to(him, -1.0) + (r - 0.5) * FRAC_PI_2,
        None if flat(at, home) > 650.0 => to(home, 1.0) + (r - 0.5) * FRAC_PI_2,
        None => r * TAU,
    }
}

/// Whether they are done: dead, or down for good for a while. One who only
/// fell over is not.
fn over(dead: bool, health: i32, limp_ms: u64) -> bool {
    dead || health <= 0 || limp_ms >= LIMP_MS
}

/// # Safety
/// On the rooms' maker thread.
pub(super) unsafe fn maker_tick(image: usize, maker: super::Maker, me: Entity, now: u64) {
    if !modsave::ready() {
        return;
    }
    let Ok(mut g) = STATE.try_lock() else { return };
    let s = &mut *g;
    if now < s.maker {
        return;
    }
    s.maker = now + 100;
    if s.generation != modsave::generation() {
        // (After a load the old handles are nobody's.)
        s.generation = modsave::generation();
        s.run = None;
        s.left.clear();
    }
    let taken = s.kept.taken();
    if taken.is_none() && s.run.is_none() && s.left.is_empty() {
        return;
    }
    // SAFETY: by contract, throughout; only what was made here is removed.
    unsafe {
        let him = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
        clear(image, me, him, &mut s.left, now);
        // Called off, over or another one: they go their way.
        if let Some(mut r) = s.run.take_if(|r| taken.is_none_or(|o| o.id != r.id)) {
            shut(image, &mut r);
            let_go(image, r, &mut s.left, now);
        }
        let Some(o) = taken else { return };
        // (Its end is known, and not yet written down.)
        if !s.ends.is_empty() {
            return;
        }
        let dice = s.roll(1 << 16) as f32 / 65_536.0;
        let mut r = s.run.take().unwrap_or_else(|| Run::new(&o));
        let end = step(image, maker, me, him, &o, &mut r, dice, now);
        s.left.append(&mut r.stale);
        match end {
            None => s.run = Some(r),
            Some(end @ End::Out(_)) => {
                s.ends.push(end);
                s.run = Some(r);
            }
            Some(end) => {
                s.ends.push(end);
                shut(image, &mut r);
                if let End::Moved(_) = end {
                    let_go(image, r, &mut s.left, now);
                } else {
                    disband(image, me, &mut r, matches!(end, End::Killed(_)), now);
                    s.left.append(&mut r.stale);
                    s.left.push(Left { ped: r.ped, car: r.car, making: None, since: now });
                    if end == End::Lost(o.id) {
                        tracing::info!("hits: {:.0} m off when lost", flat(r.at, him));
                    }
                }
            }
        }
    }
}

/// # Safety
/// As `call`.
unsafe fn there(image: usize, e: Entity) -> bool {
    // SAFETY: by contract.
    e != [0; 2] && unsafe { call(image + DOES_EXIST, &e)[0] } & 0xff != 0
}

/// # Safety
/// As `call`; `car` exists.
unsafe fn driver(image: usize, car: Entity) -> Entity {
    // SAFETY: by contract.
    let d = unsafe { call(image + PED_IN_SEAT, &[car[0], car[1], u64::from(u32::MAX)]) };
    [d[0], d[1]]
}

/// # Safety
/// As `call`; both ours.
unsafe fn delete(image: usize, native: Addr, e: Entity) {
    // SAFETY: by contract.
    unsafe {
        let mut h = e;
        call(image + MISSION_ENTITY, &[e[0], e[1], 1, 1]);
        call(image + native, &[h.as_mut_ptr() as u64]);
    }
}

/// They are seen from now on.
///
/// # Safety
/// As `maker_tick`; they exist.
unsafe fn seen(image: usize, r: &mut Run) {
    if std::mem::take(&mut r.unseen) {
        // SAFETY: by contract.
        unsafe { call(image + SET_ENTITY_VISIBLE, &[r.ped[0], r.ped[1], 1]) };
    }
}

/// Nobody is after them any more: they walk or drive on till he is far.
///
/// # Safety
/// As `maker_tick`.
unsafe fn let_go(image: usize, mut r: Run, left: &mut Vec<Left>, now: u64) {
    let mut making = None;
    // SAFETY: by contract.
    unsafe {
        disband(image, [0; 2], &mut r, false, now);
        left.append(&mut r.stale);
        match r.stage {
            // (`clear` waits for what is being made.)
            Stage::Car { making: Some((task, pin)), model, .. } => making = Some((task, pin, model)),
            Stage::Car { making: None, model, .. } => {
                call(image + MODEL_RELEASE, &[model]);
            }
            Stage::Ped { task, holder, .. } => making = Some((task, holder, 0)),
            _ => {}
        }
        if there(image, r.ped) {
            seen(image, &mut r);
        }
        if there(image, r.ped) && !r.drives {
            let [a, b] = r.ped;
            // (One who was after him gives up for good.)
            off_guard(image, r.ped, &mut r.guard);
            call(image + BLOCK_EVENTS, &[a, b, u64::from(r.scared.is_some())]);
            call(image + CLEAR_TASKS, &[a, b, 1, 0]);
            call(image + WANDER, &[a, b, u64::from(10.0f32.to_bits()), 10]);
        }
    }
    if r.ped != [0; 2] || r.car != [0; 2] || making.is_some() {
        left.push(Left { ped: r.ped, car: r.car, making, since: now });
    }
}

/// What is over is taken away once he is far from it. A car he took is the
/// game's from then on.
///
/// # Safety
/// As `maker_tick`.
unsafe fn clear(image: usize, me: Entity, him: Pos, left: &mut Vec<Left>, now: u64) {
    // SAFETY: by contract, throughout.
    unsafe {
        left.retain_mut(|l| {
            if let Some((task, pin, model)) = &mut l.making {
                let Some((e, _)) = lottest::poll(image, *task, pin, l.since, now) else { return true };
                // (Nobody has seen it.)
                if there(image, e) {
                    delete(image, if *model != 0 { DELETE_VEHICLE } else { DELETE_PED }, e);
                }
                if *model != 0 {
                    call(image + MODEL_RELEASE, &[*model]);
                }
                l.making = None;
            }
            if there(image, l.car) {
                let far = flat(unplace(&call(image + GET_COORDS, &[l.car[0], l.car[1], 1])), him) > GONE_M;
                let at_wheel = driver(image, l.car);
                if at_wheel == me {
                    let mut h = l.car;
                    call(image + VEHICLE_RELEASE, &[h.as_mut_ptr() as u64]);
                    tracing::info!("hits: he keeps the car");
                    l.car = [0; 2];
                } else if far && (at_wheel == [0; 2] || at_wheel == l.ped) {
                    if at_wheel == l.ped && there(image, l.ped) {
                        delete(image, DELETE_PED, l.ped);
                        l.ped = [0; 2];
                    }
                    delete(image, DELETE_VEHICLE, l.car);
                    l.car = [0; 2];
                }
            } else {
                l.car = [0; 2];
            }
            if !there(image, l.ped) {
                l.ped = [0; 2];
            } else if flat(unplace(&call(image + GET_COORDS, &[l.ped[0], l.ped[1], 1])), him) > GONE_M {
                delete(image, DELETE_PED, l.ped);
                l.ped = [0; 2];
            }
            l.ped != [0; 2] || l.car != [0; 2]
        });
    }
}

/// One look at the one he took.
///
/// # Safety
/// As `maker_tick`.
#[allow(clippy::too_many_arguments)]
unsafe fn step(image: usize, maker: super::Maker, me: Entity, him: Pos, o: &Offer, r: &mut Run, dice: f32, now: u64) -> Option<End> {
    let p = &PEOPLE[o.who];
    // SAFETY: by contract, throughout.
    unsafe {
        match r.stage {
            Stage::Away { near, look } => {
                let d = flat(r.at, him);
                let indoors = o.how == How::Stand && !r.outside && places::has_rooms(o.spot);
                if d > if o.how == How::Drive { MAKE_DRIVES } else if indoors { MAKE_INSIDE } else { MAKE_WALKS } {
                    r.stage = Stage::Away { near: None, look: 0 };
                    if o.how == How::Drive {
                        roams(image, o, r, dice, now);
                    }
                    return None;
                }
                let since = near.unwrap_or(now);
                r.stage = Stage::Away { near: Some(since), look };
                // (The ground shows a while after he comes near.)
                if now < since + 1_000 || now < look || !spawn_allowed(image) {
                    return None;
                }
                r.stage = Stage::Away { near: Some(since), look: now + 700 };
                if r.tries > 6 || now > since + 25_000 {
                    tracing::warn!("hits: nobody could be put in {} (place {}, {} tries)", places::area(o.spot), o.spot, r.tries);
                    return Some(End::Moved(o.id));
                }
                if o.how == How::Drive {
                    let first = car_of(o).0;
                    let model = [first].into_iter().chain(p.cars.iter().map(|c| c.0)).map(mm3).find(|&m| call(image + IS_MODEL_IN_CDIMAGE, &[m])[0] & 0xff != 0);
                    if let Some(model) = model {
                        // (Not before his eyes, if it can be helped.)
                        let away = if now < since + 6_000 { 70.0 } else { 40.0 };
                        let at = road(image, r.at, him, dice * std::f32::consts::TAU, away, 260.0);
                        if let Some(at) = at {
                            call(image + REQUEST_MODEL, &[model]);
                            r.stage = Stage::Car { model, since: now, making: None, at };
                            return None;
                        }
                        // (Never on foot: another place in the end.)
                        return None;
                    }
                    tracing::warn!("hits: the game has no car for {}: on foot", p.file);
                }
                if let Some(h) = places::haunt(o.spot).filter(|_| indoors) {
                    if r.rooms == 0 {
                        r.rooms = places::open(image, h, him);
                        if r.rooms != 0 {
                            tracing::info!("hits: the rooms of {} are {:x}", h.area, r.rooms);
                        }
                    }
                    if r.rooms != 0 && let Some(q) = places::floor(image, h, r.rooms, him, dice) {
                        r.inside = true;
                        make(image, maker, p, [q[0], q[1], q[2], dice * 360.0], r, now);
                        return None;
                    }
                    if now > since + ROOMS_MS {
                        tracing::warn!("hits: nobody could be put in the rooms of {} ({:x}): outside", h.area, r.rooms);
                        r.outside = true;
                        r.stage = Stage::Away { near: None, look: 0 };
                    }
                    return None;
                }
                r.inside = false;
                let found = if let Some(h) = places::haunt(o.spot) {
                    if r.looks == 0 && !r.outside {
                        // (To know which others have rooms.)
                        tracing::info!("hits: by {}, rooms there {:x}", h.area, places::find(image, h, him));
                    }
                    r.looks += 1;
                    places::ground(image, h, him, r.looks - 1)
                } else {
                    let spot = &alley::SPOTS[o.spot];
                    // The ones he does not stand right at first.
                    let mut all = spot.at.to_vec();
                    all.sort_by_key(|q| (q[0] - him[0]).hypot(q[1] - him[1]) < 35.0);
                    let strict = now < since + 9_000;
                    all.into_iter().find_map(|q| Some([q[0], q[1], alley::outside(image, q, spot.z, him[2] - 1.0, strict)?]))
                };
                let Some([x, y, z]) = found else { return None };
                let q = [x, y];
                // (One who stands looks at the street, not at a wall.)
                let street = (o.how == How::Stand).then(|| node(image, [q[0], q[1], z])).flatten().filter(|n| (2.0..60.0).contains(&flat([n[0], n[1], 0.0], [q[0], q[1], 0.0])));
                let turn = street.map_or(dice * 360.0, |n| (q[0] - n[0]).atan2(n[1] - q[1]).to_degrees());
                make(image, maker, p, [q[0], q[1], z, turn], r, now);
            }
            Stage::Car { model, since, making: None, at } => {
                call(image + REQUEST_MODEL, &[model]);
                if call(image + MODEL_LOADED, &[model])[0] & 0xff == 0 {
                    if now > since + 20_000 {
                        call(image + MODEL_RELEASE, &[model]);
                        r.tries += 1;
                        r.stage = Stage::Away { near: None, look: 0 };
                    }
                    return None;
                }
                match lottest::start_vehicle(image, maker.native, model, at) {
                    Some(task) => r.stage = Stage::Car { model, since: now, making: Some(task), at },
                    None => {
                        call(image + MODEL_RELEASE, &[model]);
                        r.tries += 1;
                        r.stage = Stage::Away { near: None, look: 0 };
                    }
                }
            }
            Stage::Car { model, since, making: Some((task, mut pin)), at } => {
                let (e, status) = lottest::poll(image, task, &mut pin, since, now)?;
                call(image + MODEL_RELEASE, &[model]);
                if e == [0; 2] {
                    tracing::warn!("hits: the car was not made (status {status})");
                    r.tries += 1;
                    r.stage = Stage::Away { near: None, look: 0 };
                    return None;
                }
                let (q, turn) = (place([at[0], at[1], at[2] + 1.0]), place([0.0, 0.0, at[3].to_radians()]));
                call(image + MISSION_ENTITY, &[e[0], e[1], 1, 1]);
                call(image + SET_COORDS, &[e[0], e[1], q[0], q[1], 0, 0, 0, 0, 0]);
                call(image + SET_ROTATION, &[e[0], e[1], turn[0], turn[1], 2, 1]);
                call(image + ON_GROUND, &[e[0], e[1], 0, 0, 0]);
                r.car = e;
                // (Made beside it: they sit in it a moment later.)
                r.stage = Stage::Seat { since: now, look: now + 400, fails: 0, at: [at[0] + 3.0, at[1], at[2] + 0.5, at[3]] };
            }
            Stage::Seat { since, look, fails, at } => {
                if !there(image, r.car) || fails >= 12 || now > since + 15_000 {
                    tracing::warn!("hits: nobody for the car of {} ({fails} times)", p.file);
                    back(image, r);
                } else if now >= look {
                    match ask(image, maker, p, at) {
                        Some((task, holder)) => r.stage = Stage::Ped { task, holder, since: now, at },
                        None => r.stage = Stage::Seat { since, look: now + 700, fails: fails + 1, at },
                    }
                }
            }
            Stage::Ped { task, mut holder, since, at } => {
                let (e, status) = lottest::poll(image, task, &mut holder, since, now)?;
                if e == [0; 2] {
                    tracing::warn!("hits: {} was not made (status {status})", p.file);
                    back(image, r);
                    return None;
                }
                let [a, b] = e;
                r.ped = e;
                call(image + MISSION_ENTITY, &[a, b, 1, 1]);
                call(image + SET_HEADING, &[a, b, u64::from(at[3].to_radians().to_bits())]);
                call(image + KEEP_TASK, &[a, b, 1]);
                r.drives = there(image, r.car);
                if r.drives {
                    let car = r.car;
                    call(image + BLOCK_EVENTS, &[a, b, 1]);
                    call(image + INTO_VEHICLE, &[a, b, car[0], car[1], u64::from(u32::MAX)]);
                    call(image + ENGINE_ON, &[car[0], car[1], 1, 1, 0]);
                    r.car_whole = call(image + HEALTH, &car)[0] as i32;
                } else {
                    // (They see and hear what goes on, as anyone in the street.)
                    call(image + BLOCK_EVENTS, &[a, b, 0]);
                    if o.how == How::Stand {
                        r.doing = Doing::default();
                        stands(image, p, r, now);
                    } else {
                        call(image + WANDER, &[a, b, u64::from(10.0f32.to_bits()), 10]);
                    }
                }
                r.at = unplace(&call(image + GET_COORDS, &[a, b, 1]));
                (r.made, r.whole, r.stage, r.to) = (now, call(image + HEALTH, &e)[0] as i32, Stage::There, [0.0; 3]);
                (r.spot, r.spot_at, r.scared, r.limp, r.lost, r.told) = (r.at, now, None, None, None, 0);
                (r.aimed, r.hands, r.seated, r.way, r.jams, r.by) = (0, None, false, None, 0, None);
                (r.tells, r.guard, r.bar) = (0, false, Bar::default());
                if o.level() == TOP {
                    armour(image, e);
                    r.whole = call(image + HEALTH, &e)[0] as i32;
                }
                if o.armed() {
                    // (Nothing scares them off: `lives` sees what he does.)
                    call(image + BLOCK_EVENTS, &[a, b, 1]);
                    tough(image, r.ped);
                }
                // (Not one off the street in their place: that has other clothes.)
                let own = call(image + IS_MODEL_IN_CDIMAGE, &[mm3(p.model)])[0] & 0xff != 0;
                (r.look, r.dressed) = (if own { Look::Want } else { Look::Done }, 0);
                (r.unseen, r.ready, r.checked) = (own && clothes()[o.who].is_some() && flat(r.at, him) > DRESSES_AT, None, false);
                if r.unseen {
                    call(image + SET_ENTITY_VISIBLE, &[a, b, 0]);
                }
                tracing::info!("hits: {} ({}) is at {:.0?}, {:.0} m from him, health {}, {}", p.cases[o.name].name, p.file, r.at, flat(r.at, him), r.whole, if r.drives { "driving" } else if r.inside { "in the rooms" } else if o.how == How::Stand { "standing" } else { "walking" });
            }
            Stage::There => return lives(image, maker, me, him, o, r, dice, now),
        }
    }
    None
}

/// They are asked for at `at` (their feet, degrees).
///
/// # Safety
/// As `maker_tick`.
unsafe fn make(image: usize, maker: super::Maker, p: &Person, at: [f32; 4], r: &mut Run, now: u64) {
    // SAFETY: by contract.
    unsafe {
        match ask(image, maker, p, at) {
            Some((task, holder)) => r.stage = Stage::Ped { task, holder, since: now, at },
            None => back(image, r),
        }
    }
}

/// # Safety
/// As `maker_tick`.
unsafe fn ask(image: usize, maker: super::Maker, p: &Person, at: [f32; 4]) -> Option<(usize, [u64; 4])> {
    // SAFETY: by contract.
    unsafe {
        // (One the game does not have: anyone off the street.)
        let model = [p.model, "a_m_x_aa_criminalcity_casual_mixed_mid_00"].into_iter().map(mm3).find(|&m| call(image + IS_MODEL_IN_CDIMAGE, &[m])[0] & 0xff != 0);
        staff::ask(image, maker, model?, at)
    }
}

/// It did not work: from the start again, a few times.
///
/// # Safety
/// As `maker_tick`.
unsafe fn back(image: usize, r: &mut Run) {
    // SAFETY: by contract; ours.
    unsafe {
        for (native, e) in [(DELETE_PED, r.ped), (DELETE_VEHICLE, r.car)] {
            if there(image, e) {
                delete(image, native, e);
            }
        }
    }
    for m in r.crew.drain(..) {
        // SAFETY: as above.
        unsafe {
            if there(image, m.ped) {
                delete(image, DELETE_PED, m.ped);
            }
        }
        if let Some((task, pin, since)) = m.making {
            r.stale.push(Left { ped: [0; 2], car: [0; 2], making: Some((task, pin, 0)), since });
        }
    }
    (r.ped, r.car, r.drives, r.crew_at, r.crew_fails) = ([0; 2], [0; 2], false, 0, 0);
    r.tries += 1;
    r.stage = Stage::Away { near: None, look: 0 };
}

/// The rooms they were in need not stay in memory for them.
///
/// # Safety
/// As `call`.
unsafe fn shut(image: usize, r: &mut Run) {
    if r.rooms != 0 {
        // SAFETY: by contract; opened here.
        unsafe { places::close(image, r.rooms) };
        r.rooms = 0;
    }
}

/// They are out there: what they do, and whether it is over.
///
/// # Safety
/// As `maker_tick`.
unsafe fn lives(image: usize, maker: super::Maker, me: Entity, him: Pos, o: &Offer, r: &mut Run, dice: f32, now: u64) -> Option<End> {
    let p = &PEOPLE[o.who];
    // SAFETY: by contract, throughout.
    unsafe {
        let yes = |native: Addr, cells: &[u64]| image + native != 0 && call(image + native, cells)[0] & 0xff != 0;
        if !there(image, r.ped) {
            let d = flat(r.at, him);
            tracing::info!("hits: {} is not there any more ({d:.0} m off, scared {})", p.file, r.scared.is_some());
            r.ped = [0; 2];
            if there(image, r.car) && driver(image, r.car) == me {
                r.car = [0; 2];
            }
            if r.scared.is_some() && d < 150.0 {
                return Some(End::Killed(o.id));
            }
            back(image, r);
            return None;
        }
        let [a, b] = r.ped;
        r.at = unplace(&call(image + GET_COORDS, &[a, b, 1]));
        let far = flat(r.at, him);
        let health = call(image + HEALTH, &[a, b])[0] as i32;
        r.whole = r.whole.max(health);
        let dead = yes(DEAD_OR_DYING, &[a, b, 1]) || yes(IS_DEAD, &[a, b, 0]);
        // (The game calls some with all their health down for a moment.)
        let down = spent(health, r.whole) || health < r.whole && alley::floored(image, r.ped);
        r.limp = down.then(|| r.limp.unwrap_or(now));
        if dead || down {
            seen(image, r);
        }
        if over(dead, health, r.limp.map_or(0, |t| now.saturating_sub(t))) {
            tracing::info!("hits: {} is done (dead {dead}, down {down}, health {health} of {}), {far:.0} m from him", p.file, r.whole);
            return Some(End::Killed(o.id));
        }
        if r.unseen {
            // (A moment after the last piece: it is still to be drawn.)
            if matches!(r.look, Look::Done) {
                r.ready.get_or_insert(now);
            }
            if r.ready.is_some_and(|t| now >= t + 700) || now >= r.made + DRESSES_MS || far < DRESSES_AT || health < r.whole || r.scared.is_some() {
                seen(image, r);
                tracing::info!("hits: {} is seen after {} ms, {far:.0} m from him: {:?}", p.file, now - r.made, r.look);
            }
        }
        let has_car = there(image, r.car);
        if r.drives && !r.seated && has_car {
            if driver(image, r.car) == r.ped {
                r.seated = true;
            } else if now > r.made + 6_000 {
                tracing::warn!("hits: {} does not get into the car", p.file);
                back(image, r);
                return None;
            } else if health >= r.whole {
                if now >= r.told + 1_000 {
                    r.told = now;
                    call(image + INTO_VEHICLE, &[a, b, r.car[0], r.car[1], u64::from(u32::MAX)]);
                }
                return None;
            }
        }
        if r.look == Look::Not && r.scared.is_none() {
            if r.unseen && !r.drives && o.guards() == 0 && far > ROLL_M && r.rolls < ROLLS {
                // Another one, who may come as in the picture.
                let (tries, rolls) = (r.tries, r.rolls + 1);
                back(image, r);
                (r.tries, r.rolls, r.at) = (tries, rolls, home(o));
                return None;
            }
            r.look = Look::Done;
        }
        if r.drives && (!has_car || driver(image, r.car) != r.ped) {
            // Out of the car, or pulled out of it.
            tracing::info!("hits: {} is out of the car", p.file);
            r.drives = false;
            r.told = 0;
            r.scared.get_or_insert(now);
        }
        // (Rooms he does not get into, a locked door say: they come out.)
        if r.inside && r.scared.is_none() {
            let with = call(image + GET_INTERIOR_FROM_ENTITY, &me)[0] as u32 == r.rooms;
            r.by = (far < 90.0 && !with).then(|| r.by.unwrap_or(now));
            if with {
                r.by = None;
            } else if r.by.is_some_and(|t| now >= t + COMES_OUT) {
                tracing::info!("hits: {} comes out of the rooms, {far:.0} m from him", p.file);
                back(image, r);
                shut(image, r);
                (r.outside, r.inside, r.tries, r.looks, r.at) = (true, false, 0, 0, home(o));
                return Some(End::Out(o.id));
            }
        }
        let hit = crew(image, maker, me, o, r, far, now);
        if r.scared.is_none() {
            let car = r.drives && far < 200.0 && (call(image + HEALTH, &r.car)[0] as i32) < r.car_whole / 10 * 9;
            let shots = far < HEARS && yes(IS_SHOOTING, &[me[0], me[1]]);
            let runs = !r.drives && far < 80.0 && (yes(FLEEING, &[a, b]) || yes(INTIMIDATED, &[a, b]));
            // (Twice in a row: not one he only swings over.)
            r.aimed = if gun_on(image, r, far) { r.aimed.saturating_add(1) } else { 0 };
            let gun = r.aimed >= 2;
            // One with a gun of their own does not wait for that.
            let sure = o.armed() && !r.drives && notices(image, me, r, far, now);
            let at_him = o.armed() && !r.drives && far < GUARD_AT && yes(IN_COMBAT, &[a, b, me[0], me[1]]);
            if health < r.whole || car || shots || runs || gun || hit || sure || at_him {
                tracing::info!("hits: {} knows, {far:.0} m from him (health {health} of {}, car hit {car}, shots {shots}, runs {runs}, gun {gun}, guard hit {hit}, bar full {sure}, fights by itself {at_him})", p.file, r.whole);
                r.scared = Some(now);
                (r.told, r.to, r.spot, r.spot_at) = (0, [0.0; 3], r.at, now);
                // Some freeze with their hands up, others run at once.
                if gun && !shots && health >= r.whole && !r.drives && !o.armed() && dice < 0.65 {
                    r.hands = Some(now);
                    call(image + BLOCK_EVENTS, &[a, b, 1]);
                    call(image + CLEAR_TASKS, &[a, b, 1, 0]);
                    call(image + HANDS_UP, &[a, b, HANDS_MS + 2_000, me[0], me[1], u64::from(u32::MAX), 0]);
                }
            } else if far > LEAVE_AT {
                // They are made again when he is back: a driver where they
                // were last, one on foot where they belong.
                let was = r.at;
                back(image, r);
                shut(image, r);
                (r.outside, r.looks) = (false, 0);
                (r.tries, r.at) = (0, if o.how == How::Drive { was } else { home(o) });
                tracing::info!("hits: {} is let go, {far:.0} m off", p.file);
                return None;
            }
        } else {
            let (escape, escape_ms) = if r.drives { (ESCAPE_DRIVES, ESCAPE_DRIVES_MS) } else { (ESCAPE, ESCAPE_MS) };
            r.lost = (far > escape).then(|| r.lost.unwrap_or(now));
            if r.lost.is_some_and(|t| now >= t + escape_ms) {
                return Some(End::Lost(o.id));
            }
        }
        if let Some(since) = r.hands {
            // Till he looks away or shoots, or they lose their nerve.
            let calm = health >= r.whole && !yes(IS_SHOOTING, &[me[0], me[1]]);
            if calm && now < since + if gun_on(image, r, far) { HANDS_MS } else { 1_500 } {
                return None;
            }
            (r.hands, r.told) = (None, 0);
        }
        if r.drives {
            if r.jams >= 3 && r.scared.is_none() && far > 70.0 {
                tracing::info!("hits: {} is stuck for good at {:.0?}: made again", p.file, r.at);
                back(image, r);
                (r.tries, r.jams) = (0, 0);
                return None;
            }
            // (Not off without those who ride with them.)
            if r.scared.is_none() && now < r.made + 9_000 && (r.crew.len() < o.guards() || r.crew.iter().any(|m| m.making.is_some())) {
                (r.spot, r.spot_at) = (r.at, now);
                return None;
            }
            drives(image, him, o, r, dice, now);
        } else if r.scared.is_some() && o.armed() {
            fights(image, me, o.how == How::Stand, r, now);
        } else if r.scared.is_some() {
            runs(image, him, r, now);
        } else if o.how == How::Stand {
            stands(image, p, r, now);
        }
    }
    None
}

/// Whether he points a gun at them, or at the car they sit in, near enough
/// to be seen.
///
/// # Safety
/// As `maker_tick`; they exist.
unsafe fn gun_on(image: usize, r: &Run, far: f32) -> bool {
    if far > if r.drives { SEES_GUN_DRIVES } else { SEES_GUN } || !crate::modaddr::resolving() {
        return false;
    }
    let all = [r.ped].into_iter().chain(r.drives.then_some(r.car)).chain(r.crew.iter().filter(|m| m.making.is_none() && !m.over).map(|m| m.ped));
    all.into_iter().any(|[a, b]| {
        // SAFETY: by contract.
        [FREE_AIM, TARGETTING].iter().any(|&native| image + native != 0 && unsafe { call(image + native, &[0, a, b, 0])[0] } & 0xff != 0)
    })
}

/// What one who stands is at.
#[derive(Clone, Copy, Default)]
struct Doing {
    /// Which of theirs, and since when (0: nothing yet).
    at: usize,
    since: u64,
    /// Looked at next, and how often they were not at it, one after the other.
    look: u64,
    not: u8,
    /// How many of theirs did not work, one after the other.
    bad: usize,
}

/// One thing for so long, then the next.
const DOES_MS: u64 = 60_000;

impl Doing {
    /// What to begin now, if anything: `busy` is whether they are at one. A
    /// scenario reads as not in use between its parts (shopstaff.rs), so only
    /// five looks in a row count.
    fn next(&mut self, busy: impl FnOnce() -> bool, now: u64) -> Option<usize> {
        if self.since != 0 {
            if now < self.look {
                return None;
            }
            self.look = now + 1_000;
            if busy() {
                (self.not, self.bad) = (0, 0);
                if now < self.since + DOES_MS {
                    return None;
                }
            } else {
                self.not += 1;
                if self.not < 5 {
                    return None;
                }
                self.bad += 1;
            }
            self.at += 1;
        }
        (self.since, self.look, self.not) = (now, now + 4_000, 0);
        Some(self.at % 3)
    }
}

/// They stand there and do what people do.
///
/// # Safety
/// As `maker_tick`; they exist.
unsafe fn stands(image: usize, p: &Person, r: &mut Run, now: u64) {
    let [a, b] = r.ped;
    // SAFETY: by contract, throughout.
    unsafe {
        let Some(i) = r.doing.next(|| call(image + staff::USING_SCENARIO, &[a, b, 0])[0] & 0xff != 0, now) else { return };
        // (None of theirs: the plain stand of the shop people.)
        let what = if r.doing.bad >= p.does.len() { crate::shop::joaat(b"dps_stand") } else { p.does[i] };
        call(image + staff::SCENARIO_IN_PLACE, &[a, b, u64::from(what), 0, 1, 0, u64::from((-1.0f32).to_bits()), 0]);
        tracing::info!("hits: {} stands and does {what:08x} ({} did not work)", p.file, r.doing.bad);
    }
}

/// A driver nobody is near to: goes on along the roads on the map, so that
/// they are somewhere else when he looks again. Where the game does not know
/// the roads just now they wait.
///
/// # Safety
/// As `call`.
unsafe fn roams(image: usize, o: &Offer, r: &mut Run, dice: f32, now: u64) {
    if now < r.told + 1_000 {
        return;
    }
    let dt = (now - r.told).min(2_000) as f32 / 1_000.0;
    r.told = now;
    let left = flat(r.at, r.to);
    if r.to == [0.0; 3] || left < 20.0 {
        let a = heading(r.at, home(o), None, dice);
        let len = 150.0 + dice * 100.0;
        // SAFETY: by contract.
        let to = unsafe { node(image, [r.at[0] + a.sin() * len, r.at[1] + a.cos() * len, r.at[2]]) };
        r.to = to.map(|n| [n[0], n[1], n[2]]).filter(|&n| (40.0..400.0).contains(&flat(r.at, n))).unwrap_or([0.0; 3]);
        return;
    }
    r.at = ahead(r.at, r.to, ROAMS * dt);
}

/// `m` metres on from `at` to `to`, not beyond it.
fn ahead(at: Pos, to: Pos, m: f32) -> Pos {
    let k = (m / flat(at, to).max(0.1)).min(1.0);
    std::array::from_fn(|i| at[i] + (to[i] - at[i]) * k)
}

/// On the wheel: from one place to the next.
///
/// # Safety
/// As `maker_tick`; both exist, they sit at the wheel or will in a moment.
unsafe fn drives(image: usize, him: Pos, o: &Offer, r: &mut Run, dice: f32, now: u64) {
    if flat(r.at, r.spot) >= 4.0 {
        if flat(r.at, r.spot) < 60.0 {
            r.way = Some((r.at[0] - r.spot[0]).atan2(r.at[1] - r.spot[1]));
        }
        (r.spot, r.spot_at) = (r.at, now);
    }
    let scared = r.scared.is_some();
    // SAFETY: by contract.
    if unsafe { driver(image, r.car) } != r.ped {
        return;
    }
    let stuck = now >= r.spot_at + if scared { STUCK_SCARED } else { STUCK_MS };
    // SAFETY: by contract, throughout.
    unsafe {
        if stuck && scared && (r.jams >= 3 || o.armed() && r.jams >= 1) {
            // (He is out a moment later, and `lives` sees it.)
            if now >= r.told + 3_000 {
                r.told = now;
                call(image + LEAVE_ANY_VEHICLE, &[r.ped[0], r.ped[1], 0, 0]);
            }
            return;
        }
        if r.to != [0.0; 3] && flat(r.at, r.to) > 35.0 && !stuck || now < r.told + 1_000 {
            return;
        }
        r.told = now;
        r.jams = if stuck { r.jams.saturating_add(1) } else { 0 };
        let from = scared.then_some(him);
        for k in 0..8 {
            let d = (dice + k as f32 * 0.37).fract();
            // (On ahead at first: nobody turns round at every corner.)
            let ahead = r.way.filter(|_| k < 4 && !scared && !stuck && flat(r.at, home(o)) <= 650.0);
            let a = ahead.map_or_else(|| heading(r.at, home(o), from, d), |w| w + (d - 0.5) * 2.0);
            let len = 210.0 + dice * 110.0 - k as f32 * 15.0;
            let Some(to) = node(image, [r.at[0] + a.sin() * len, r.at[1] + a.cos() * len, r.at[2]]) else { continue };
            let to = [to[0], to[1], to[2]];
            if !(70.0..600.0).contains(&flat(r.at, to)) {
                continue;
            }
            (r.to, r.spot, r.spot_at) = (to, r.at, now);
            tracing::info!("hits: drives from {:.0?} to {to:.0?} (stuck {stuck}, scared {scared})", r.at);
            let q = place(to);
            let (speed, style) = if scared { (FAST, HURRY) } else { (SPEED, STYLE) };
            call(image + DRIVE_TO, &[r.ped[0], r.ped[1], r.car[0], r.car[1], q[0], q[1], u64::from(speed.to_bits()), 0, 0, style, u64::from(5.0f32.to_bits()), u64::from((-1.0f32).to_bits())]);
            return;
        }
        // (No road known there yet: looked for again in a second.)
    }
}

/// The bodyguards: made one after the other, with the target wherever they
/// go, and at him with the target. Whether one of them was hit.
///
/// # Safety
/// As `maker_tick`; the target exists.
unsafe fn crew(image: usize, maker: super::Maker, me: Entity, o: &Offer, r: &mut Run, far: f32, now: u64) -> bool {
    /// TASK_FOLLOW_TO_OFFSET_OF_ENTITY and GET_VEHICLE_MAX_NUMBER_OF_PASSENGERS
    /// (shopguards.rs); their pose where the target stands.
    const FOLLOW: Addr = Addr(0x44c_58a0);
    const PASSENGERS: Addr = Addr(0x4a8_4370);
    const POSE: u64 = 0x7973_21eb;
    /// Where they stand and walk: to the right and ahead of the target.
    const BY: [[f32; 2]; 3] = [[1.6, -1.6], [-1.6, -1.6], [0.0, 2.2]];
    let mut hit = false;
    let f = |v: f32| u64::from(v.to_bits());
    // SAFETY: by contract, throughout.
    unsafe {
        let mut most = o.guards();
        if r.drives && most > 0 {
            most = most.min(call(image + PASSENGERS, &r.car)[0] as u32 as usize);
        }
        let idle = r.crew.iter().all(|m| m.making.is_none());
        // (Not before his eyes.)
        if r.crew.len() < most && idle && r.scared.is_none() && r.crew_fails < 10 && far > if r.inside { 12.0 } else { 30.0 } && now >= r.crew_at.max(r.made + 700) {
            r.crew_at = now + 500;
            let by = BY[r.crew.len() % 3];
            let model = GUARD_MODELS.iter().cycle().skip((o.id as usize + r.crew.len()) % 3).take(3).map(|m| mm3(m)).find(|&m| call(image + IS_MODEL_IN_CDIMAGE, &[m])[0] & 0xff != 0);
            let side = if r.drives { 3.0 } else { 1.0 };
            match model.and_then(|m| staff::ask(image, maker, m, [r.at[0] + by[0] * side, r.at[1] + by[1] * side, r.at[2] + 0.3, 0.0])) {
                Some((task, pin)) => r.crew.push(Mate { ped: [0; 2], making: Some((task, pin, now)), whole: 1, rides: false, told: 0, tells: 0, guard: false, stood: false, over: false, shown: (false, 1) }),
                None => r.crew_fails += 1,
            }
        }
        for (k, m) in r.crew.iter_mut().enumerate() {
            if let Some((task, pin, since)) = &mut m.making {
                let Some((e, status)) = lottest::poll(image, *task, pin, *since, now) else { continue };
                m.making = None;
                if e == [0; 2] {
                    tracing::warn!("hits: a bodyguard was not made (status {status})");
                    m.over = true;
                    continue;
                }
                let [a, b] = e;
                m.ped = e;
                for (native, on) in [(MISSION_ENTITY, 1u64), (BLOCK_EVENTS, 1), (KEEP_TASK, 1)] {
                    call(image + native, &[a, b, on, 1]);
                }
                tough(image, e);
                if r.drives {
                    m.rides = true;
                    // (They stay in and shoot out of it while it drives.)
                    call(image + COMBAT_ATTR, &[a, b, 75, 0]);
                    call(image + INTO_VEHICLE, &[a, b, r.car[0], r.car[1], k as u64]);
                } else if o.how == How::Stand {
                    m.stood = true;
                    call(image + staff::SCENARIO_IN_PLACE, &[a, b, POSE, 0, 1, 0, f(-1.0), 0]);
                }
                tracing::info!("hits: bodyguard {} of {most} is there, rides {}", k + 1, m.rides);
            }
            if m.over {
                continue;
            }
            let [a, b] = m.ped;
            if !there(image, m.ped) || call(image + DEAD_OR_DYING, &[a, b, 1])[0] & 0xff != 0 || call(image + IS_DEAD, &[a, b, 0])[0] & 0xff != 0 {
                m.over = true;
                hit = true;
                tracing::info!("hits: bodyguard {} is down", k + 1);
                continue;
            }
            let health = call(image + HEALTH, &m.ped)[0] as i32;
            m.whole = m.whole.max(health);
            hit |= health < m.whole;
            if r.scared.is_none() {
                // At the target's side.
                if o.how == How::Walk && !m.rides && now >= m.told + 8_000 {
                    let new = m.told == 0;
                    m.told = now;
                    if new || flat(unplace(&call(image + GET_COORDS, &[a, b, 1])), r.at) > 6.0 {
                        let off = place([BY[k % 3][0], BY[k % 3][1], 0.0]);
                        call(image + FOLLOW, &[a, b, r.ped[0], r.ped[1], off[0], off[1], f(1.5), u64::from(u32::MAX), f(1.5), 0, 0, 1, 0, 1]);
                    }
                }
                continue;
            }
            attacks(image, me, m, r.drives, now);
        }
    }
    hit
}

/// A bodyguard goes for him. `drives`: the target's car is under way.
///
/// # Safety
/// As `maker_tick`; he exists.
unsafe fn attacks(image: usize, me: Entity, m: &mut Mate, drives: bool, now: u64) {
    let [a, b] = m.ped;
    // SAFETY: by contract, throughout.
    unsafe {
        if m.rides && !drives {
            m.rides = false;
            m.told = now;
            call(image + COMBAT_ATTR, &[a, b, 75, 1]);
            call(image + LEAVE_ANY_VEHICLE, &[a, b, 0, 0]);
            return;
        }
        if now < m.told + 1_500 {
            return;
        }
        m.told = now;
        off_guard(image, m.ped, &mut m.guard);
        call(image + SET_REL, &[a, b, ENEMY]);
        call(image + REL_BETWEEN, &[5, ENEMY, ALLY]);
        let at_it = image + IN_COMBAT != 0 && call(image + IN_COMBAT, &[a, b, me[0], me[1]])[0] & 0xff != 0;
        if !m.rides {
            let (held, gun) = super::guards::draws(image, m.ped);
            if m.shown != (at_it, held) {
                m.shown = (at_it, held);
                tracing::info!("hits: a bodyguard fights: in combat {at_it}, held {held:08x}, best {gun:08x}, order {}", m.tells);
            }
        }
        if at_it {
            m.tells = 1;
        } else if m.rides {
            call(image + COMBAT_PED, &[a, b, me[0], me[1], 0, 0, u64::from(u32::MAX), 0]);
        } else {
            m.told = now - 1_500 + tell(image, me, m.ped, m.stood, &mut m.tells);
        }
    }
}

/// The job is over: the bodyguards fight on for one who was killed, else
/// they go their way. All are taken away once he is far.
///
/// # Safety
/// As `maker_tick`.
unsafe fn disband(image: usize, me: Entity, r: &mut Run, fight: bool, now: u64) {
    for mut m in std::mem::take(&mut r.crew) {
        // SAFETY: by contract; ours.
        unsafe {
            if m.making.is_none() && !m.over && there(image, m.ped) {
                let [a, b] = m.ped;
                if fight {
                    m.told = 0;
                    if m.rides {
                        call(image + COMBAT_ATTR, &[a, b, 75, 1]);
                        m.rides = false;
                    }
                    attacks(image, me, &mut m, false, now);
                } else if !m.rides {
                    off_guard(image, m.ped, &mut m.guard);
                    call(image + CLEAR_TASKS, &[a, b, 1, 0]);
                    call(image + WANDER, &[a, b, u64::from(10.0f32.to_bits()), 10]);
                }
            }
        }
        r.stale.push(Left { ped: m.ped, car: [0; 2], making: m.making.map(|(task, pin, _)| (task, pin, 0)), since: now });
    }
}

/// A top target's body armour, and more health than others have (by the
/// guards' natives, shopguards.rs).
///
/// # Safety
/// As `maker_tick`; they exist.
unsafe fn armour(image: usize, [a, b]: Entity) {
    const GET_MAX: Addr = Addr(0x3c0_a3e0);
    const SET_HEALTH: Addr = Addr(0x3c1_3be0);
    const SET_MAX: Addr = Addr(0x3c1_4790);
    const ARMOUR_SET: Addr = Addr(0x4bc_a200);
    // SAFETY: by contract, throughout.
    unsafe {
        let own = call(image + GET_MAX, &[a, b, 0])[0] as i32;
        let most = own.clamp(100, 1_000) * 2;
        call(image + SET_MAX, &[a, b, most as u64]);
        call(image + SET_HEALTH, &[a, b, most as u64, 0, 0, 0, 0]);
        for zone in 0..6u64 {
            if image + ARMOUR_SET != 0 {
                call(image + ARMOUR_SET, &[a, b, u64::from(100.0f32.to_bits()), zone, 0]);
            }
        }
        tracing::info!("hits: armour on, health {own} -> {}", call(image + HEALTH, &[a, b])[0] as i32);
    }
}

/// One with a gun does not run, and shoots as the hired guards do.
///
/// # Safety
/// As `maker_tick`; they exist.
pub(super) unsafe fn tough(image: usize, [a, b]: Entity) {
    // SAFETY: by contract, throughout.
    unsafe {
        call(image + FLEE_ATTRIBUTES, &[a, b, 0, 0]);
        // Always fights, never flees, not in a car either; its best gun, out
        // of a car too (shopguards.rs CA_*).
        for (what, on) in [(7u64, 1u64), (43, 1), (8, 0), (65, 0), (6, 1), (61, 1), (75, 1)] {
            call(image + COMBAT_ATTR, &[a, b, what, on]);
        }
        call(image + COMBAT_ABILITY, &[a, b, 2]);
        call(image + ACCURACY, &[a, b, 30]);
        // (2: goes at him, rather than away to cover.)
        for (native, v) in [(SHOOT_RATE, 1_000u64), (COMBAT_RANGE, 1), (COMBAT_MOVEMENT, 2)] {
            if image + native != 0 {
                call(image + native, &[a, b, v]);
            }
        }
        call(image + GIVE_LOADOUT, &[a, b, LOADOUT, LOADOUT_STAGE]);
        super::guards::hardened(image, [a, b]);
    }
}

/// What an attack order does next.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Order {
    /// Out of whatever they are at; the fight comes a moment later.
    Clear,
    Fight,
    /// The same by whom they hate, without a clear view.
    Hated,
}

/// The next order for one who is not in combat: out of the pose first, then
/// at him, then both once more in another way.
fn order(stood: bool, tells: &mut u8) -> Order {
    if *tells == 0 && !stood {
        *tells = 1;
    }
    let (now, next) = match *tells {
        0 => (Order::Clear, 1),
        1 => (Order::Fight, 2),
        2 => (Order::Clear, 3),
        3 => (Order::Hated, 4),
        _ => (Order::Clear, 1),
    };
    *tells = next;
    now
}

/// One on foot, not in combat, is told once more. How many milliseconds that
/// takes before the next look.
///
/// # Safety
/// As `maker_tick`; they exist.
unsafe fn tell(image: usize, me: Entity, [a, b]: Entity, stood: bool, tells: &mut u8) -> u64 {
    let what = order(stood, tells);
    // SAFETY: by contract, throughout.
    unsafe {
        let poses = call(image + staff::USING_SCENARIO, &[a, b, 0])[0] & 0xff != 0;
        tracing::info!("hits: order {what:?}, in a pose {poses}");
        match what {
            Order::Clear => {
                if image + SCENARIO_EXIT != 0 {
                    call(image + SCENARIO_EXIT, &[a, b]);
                }
                if (stood || poses) && image + CLEAR_NOW != 0 {
                    call(image + CLEAR_NOW, &[a, b, 0, 0]);
                } else {
                    call(image + CLEAR_TASKS, &[a, b, 1, 0]);
                }
                300
            }
            Order::Hated if image + COMBAT_HATED != 0 => {
                call(image + COMBAT_HATED, &[a, b, u64::from(80.0f32.to_bits())]);
                1_500
            }
            _ => {
                call(image + COMBAT_PED, &[a, b, me[0], me[1], 0, 0, u64::from(u32::MAX), 0]);
                1_500
            }
        }
    }
}

/// Made a guard as the game's missions make theirs, so that the game itself
/// shows how sure they are of him.
///
/// # Safety
/// As `maker_tick`; they exist.
unsafe fn on_guard(image: usize, me: Entity, [a, b]: Entity, guard: &mut bool) {
    if *guard || image + SET_ROLE == 0 || image + RECOGNISE == 0 {
        return;
    }
    *guard = true;
    // SAFETY: by contract, throughout.
    unsafe {
        call(image + SET_ROLE, &[a, b, 3, 0]);
        call(image + RECOGNISE, &[a, b, me[0], me[1]]);
        // (Their own senses count; `tough` keeps them from running.)
        call(image + BLOCK_EVENTS, &[a, b, 0]);
        tracing::info!("hits: bar: on guard, state {}", if image + GUARD_STATE != 0 { call(image + GUARD_STATE, &[a, b])[0] as i32 } else { -1 });
    }
}

/// No guard any more: ours to tell what to do.
///
/// # Safety
/// As `maker_tick`; they exist.
unsafe fn off_guard(image: usize, [a, b]: Entity, guard: &mut bool) {
    if std::mem::take(guard) {
        // SAFETY: by contract.
        unsafe {
            call(image + SET_ROLE, &[a, b, 0, 0]);
            call(image + BLOCK_EVENTS, &[a, b, 1]);
        }
    }
}

/// How sure an armed one on foot and their bodyguards are of him: whether
/// that is enough. The game's own measure counts as well as ours.
///
/// # Safety
/// As `maker_tick`; the target exists.
unsafe fn notices(image: usize, me: Entity, r: &mut Run, far: f32, now: u64) -> bool {
    if now < r.bar.at + 200 {
        return false;
    }
    let dt = (now - r.bar.at).min(400) as f32 / 1_000.0;
    r.bar.at = now;
    if far > GUARD_AT {
        r.bar.full = 0.0;
        return false;
    }
    // SAFETY: by contract, throughout.
    unsafe {
        let yes = |native: Addr, cells: &[u64]| image + native != 0 && call(image + native, cells)[0] & 0xff != 0;
        on_guard(image, me, r.ped, &mut r.guard);
        for m in r.crew.iter_mut().filter(|m| m.making.is_none() && !m.over && !m.rides && there(image, m.ped)) {
            on_guard(image, me, m.ped, &mut m.guard);
        }
        let all: Vec<Entity> = [r.ped].into_iter().chain(r.crew.iter().filter(|m| m.guard && !m.over && there(image, m.ped)).map(|m| m.ped)).collect();
        let level = |[a, b]: Entity| {
            let v = if image + SUSPICION != 0 { f32::from_bits(call(image + SUSPICION, &[a, b])[0] as u32) } else { 0.0 };
            if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 }
        };
        let games = all.iter().map(|&e| level(e)).fold(0.0, f32::max);
        r.bar.games |= games > 0.0;
        let gun = far < NOTICES && yes(IS_ARMED, &[me[0], me[1], 6]) && call(image + HELD_WEAPON, &me)[0] as u32 != 0;
        let seen = gun && (far < FEELS || all.iter().any(|&[a, b]| yes(FACING, &[a, b, me[0], me[1], u64::from(100.0f32.to_bits())]) && super::police::sees(image, [a, b], me)));
        r.bar.step(seen, far, dt);
        // (One line for every fifth of a bar, and one now and then beside them.)
        let was = ((r.bar.full * 5.0) as i32, (games * 5.0) as i32);
        if was != r.bar.was || far < NOTICES && now >= r.bar.logged + 5_000 {
            (r.bar.was, r.bar.logged) = (was, now);
            let [a, b] = r.ped;
            tracing::info!(
                "hits: bar: ours {:.2}, the game's {games:.2}, {far:.0} m, gun in hand {gun}, seen {seen}, aware {}, anyone suspicious {}, state {}",
                r.bar.full,
                yes(AWARE, &[a, b, me[0], me[1]]),
                yes(ANY_SUSPICIOUS, &[0]),
                if image + GUARD_STATE != 0 { call(image + GUARD_STATE, &[a, b])[0] as i32 } else { -1 }
            );
        }
        r.bar.full >= 1.0 || games >= 1.0
    }
}

/// One with a gun: as the robbers of shopraid.rs.
///
/// # Safety
/// As `maker_tick`; they exist.
unsafe fn fights(image: usize, me: Entity, stood: bool, r: &mut Run, now: u64) {
    if r.told != 0 && now < r.told + 1_500 {
        return;
    }
    let [a, b] = r.ped;
    // SAFETY: by contract, throughout.
    unsafe {
        if r.told == 0 {
            off_guard(image, r.ped, &mut r.guard);
            r.tells = 0;
            call(image + BLOCK_EVENTS, &[a, b, 1]);
            call(image + CLEAR_TASKS, &[a, b, 1, 0]);
            call(image + SET_REL, &[a, b, ENEMY]);
            call(image + REL_BETWEEN, &[5, ENEMY, ALLY]);
            // (Tough since they were made. Not again: that gives the loadout
            // once more, before his eyes. `draws` sees to it that they have a gun.)
            super::guards::draws(image, r.ped);
        } else {
            // (Still at it: not told again, which would interrupt them.)
            let at_it = image + IN_COMBAT != 0 && call(image + IN_COMBAT, &[a, b, me[0], me[1]])[0] & 0xff != 0;
            let (held, gun) = super::guards::draws(image, r.ped);
            tracing::info!("hits: fights: in combat {at_it}, held {held:08x}, best {gun:08x}, flees {}, {:.0?}", call(image + FLEEING, &[a, b])[0] & 0xff != 0, r.at);
            if at_it {
                (r.told, r.tells) = (now, 1);
                return;
            }
        }
        r.told = now - 1_500 + tell(image, me, r.ped, stood, &mut r.tells);
    }
}

/// One without: the game has them run by itself; if it does not, they are
/// sent off, away from him.
///
/// # Safety
/// As `maker_tick`; they exist.
unsafe fn runs(image: usize, him: Pos, r: &mut Run, now: u64) {
    let first = r.told == 0;
    if !first && now < r.told + 1_500 {
        return;
    }
    r.told = now;
    // SAFETY: by contract, throughout.
    unsafe {
        let [a, b] = r.ped;
        let is = |native: Addr| image + native != 0 && call(image + native, &[a, b])[0] & 0xff != 0;
        if first {
            call(image + BLOCK_EVENTS, &[a, b, 0]);
        }
        if is(FLEEING) || is(INTIMIDATED) {
            return;
        }
        if first {
            // (Out of whatever they were at.)
            call(image + CLEAR_TASKS, &[a, b, 1, 0]);
        }
        // On their way still: not sent again, which would make them hitch.
        let moved = flat(r.at, r.spot);
        r.spot = r.at;
        if !first && moved > 2.0 && flat(r.at, r.to) > 12.0 {
            return;
        }
        // (Held up by something: more to the side.)
        let turn = if first || moved > 2.0 { 0.0 } else { 0.9 };
        let away = (r.at[0] - him[0]).atan2(r.at[1] - him[1]) + turn;
        r.to = [r.at[0] + away.sin() * 80.0, r.at[1] + away.cos() * 80.0, r.at[2]];
        let q = place(r.to);
        call(image + GO_TO, &[a, b, q[0], q[1], u64::from(3.0f32.to_bits()), 0, 0, 0, 0, 0]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh() -> State {
        State {
            kept: Kept::default(), generation: 0, epoch: 1_000_000, next: 0, page: 0, dice: 77, pos: [0.0; 3], run: None, ends: Vec::new(), left: Vec::new(), bad: Vec::new(), said: None, maker: 0, meter: None, near: false,
        }
    }

    #[test]
    fn the_list_is_full_and_mixed_and_comes_back_from_a_save() {
        for seed in 1..400 {
            let mut s = fresh();
            s.dice = seed;
            s.clock(0);
            let l = &s.kept.offers;
            assert_eq!(l.len(), OPEN);
            for how in [How::Walk, How::Stand, How::Drive] {
                assert!(l.iter().any(|o| o.how == how), "{l:?}");
            }
            for (i, o) in l.iter().enumerate() {
                let p = &PEOPLE[o.who];
                assert!(o.pay.is_multiple_of(250) && (PAYS[0].0..=PAYS[0].1).contains(&o.pay) && o.level() == 0);
                assert!(p.can(o.how));
                assert!(l[..i].iter().all(|x| x.who != o.who && x.spot != o.spot && x.id != o.id));
            }
            s.kept.offers[1].taken = true;
            assert_eq!(Kept::parse(&s.kept.lines()), s.kept);
        }
        assert!(Kept::default().lines().is_empty());
        // Nonsense in a save is left out, and only one is taken.
        let bad = ["hit o 1 who 99 name 0 pay 5 spot 0 car 0 until 9 taken 0", "hit o 2 who 1 name 0 pay 5 spot 0 car 0 until 9 taken 1", "hit o 3 who 2 name 1 pay 5 spot 1 car 1 until 9 taken 1", "hit p 44 seen 2 rest 1"].map(String::from);
        let k = Kept::parse(&bad);
        assert_eq!(k.offers.iter().map(|o| (o.id, o.taken)).collect::<Vec<_>>(), [(2, true), (3, false)]);
    }

    #[test]
    fn one_who_is_gone_rests_and_another_comes_later() {
        let mut s = fresh();
        s.clock(0);
        let o = s.kept.offers[0];
        s.kept.offers[0].taken = true;
        s.drop_offer(o.id, RESTS);
        s.clock(0);
        assert_eq!(s.kept.offers.len(), OPEN - 1);
        s.epoch += NEXT * 60;
        s.clock(0);
        assert!(s.kept.offers.len() == OPEN && s.kept.offers.iter().all(|x| x.who != o.who));
        // An older save: nothing waits for a time that is days off.
        s.epoch = 5_000;
        s.clock(0);
        assert!(s.kept.rest.iter().all(|&r| r <= 5_000 + 2 * RESTS * 60) && s.kept.offers.iter().all(|x| x.until <= 5_000 + STAYS * 60));
    }

    #[test]
    fn the_skull_is_over_them_and_off_right_by_them() {
        assert!(!too_near(21.0, false) && too_near(19.0, false) && too_near(25.0, true) && !too_near(28.0, true));
        assert_eq!(above([1.0, 2.0, 3.0], false), [1.0, 2.0, 3.0 + OVER_HEAD]);
        const { assert!(OVER_ROOF > OVER_HEAD && SKULL_ON > SKULL_OFF && DRESSES_AT > SKULL_ON) };
    }

    #[test]
    fn one_in_a_pose_is_taken_out_of_it_before_the_fight() {
        let mut t = 0;
        let all: Vec<Order> = (0..6).map(|_| order(true, &mut t)).collect();
        assert_eq!(all, [Order::Clear, Order::Fight, Order::Clear, Order::Hated, Order::Clear, Order::Fight]);
        // One who walks fights at once, as before.
        assert_eq!(order(false, &mut 0), Order::Fight);
    }

    #[test]
    fn the_bar_fills_while_they_see_him_and_empties_after() {
        let secs = |d: f32| {
            let mut b = Bar::default();
            (1..100).find(|_| { b.step(true, d, 0.2); b.full >= 1.0 }).map_or(99.0, |n| n as f32 * 0.2)
        };
        assert!((0.8..1.5).contains(&secs(2.0)), "{}", secs(2.0));
        assert!((2.6..3.5).contains(&secs(18.0)), "{}", secs(18.0));
        assert_eq!(secs(NOTICES + 1.0), 99.0);
        let mut b = Bar { full: 0.8, ..Bar::default() };
        for _ in 0..25 {
            b.step(false, 5.0, 0.2);
        }
        assert_eq!(b.full, 0.0);
    }

    #[test]
    fn one_who_stands_does_one_thing_after_the_other() {
        let mut d = Doing::default();
        assert_eq!(d.next(|| false, 1_000), Some(0));
        // At it, with a gap between two parts of it.
        for t in 2..60 {
            assert_eq!(d.next(|| t % 9 > 1, t * 1_000), None, "{t}");
        }
        assert_eq!(d.next(|| true, 61_000), Some(1));
        // It does not take: the next one, and it is known how many did not.
        let began: Vec<_> = (62..80).filter_map(|t| d.next(|| false, t * 1_000)).collect();
        assert_eq!((began, d.bad), (vec![2, 0], 2));
    }

    #[test]
    fn the_known_scenarios_are_what_they_are_called() {
        for (name, id) in [("stand_cellphone", does::PHONE), ("stand_smoke", does::SMOKE), ("stand_drink", does::DRINK), ("stand_armscrossed", does::ARMS_CROSSED)] {
            assert_eq!(crate::shop::joaat(name.as_bytes()), id);
        }
    }

    #[test]
    fn everyone_has_the_clothes_of_their_picture() {
        for (p, c) in PEOPLE.iter().zip(clothes()) {
            let c = c.as_ref().unwrap_or_else(|| panic!("{}", p.file));
            assert!(c.outfit != 0 && c.pieces.len() >= 15 && c.pieces.iter().any(|x| x[0] == c.head), "{}", p.file);
        }
        let c = read_clothes("a 1 2:3\nb 0a 0b:0c 0d:0e*", "b").unwrap();
        assert_eq!((c.outfit, c.head, c.pieces), (10, 13, vec![[11, 12], [13, 14]]));
        assert!(read_clothes("b 0a 0b:0c", "b").is_none());
    }

    #[test]
    fn a_driver_goes_on_along_the_map() {
        assert_eq!(ahead([0.0, 0.0, 2.0], [30.0, 40.0, 12.0], 25.0), [15.0, 20.0, 7.0]);
        assert_eq!(ahead([0.0; 3], [3.0, 4.0, 1.0], 13.0), [3.0, 4.0, 1.0]);
    }

    #[test]
    fn the_big_jobs_are_earned_and_rare() {
        for seed in 1..200 {
            let mut s = fresh();
            s.dice = seed;
            let mut most = 0;
            for round in 0..60 {
                s.epoch += RESTS * 60;
                s.clock(0);
                let open = s.kept.open();
                assert!(s.kept.offers.iter().all(|o| o.level() <= open));
                assert!(s.kept.offers.iter().filter(|o| o.level() == TOP).count() <= 1);
                assert!(s.kept.offers.iter().all(|o| o.level() < TOP || (o.how == How::Drive) != places::on_base(o.spot)));
                let o = *s.kept.offers.iter().max_by_key(|o| o.level()).unwrap();
                if round < 8 {
                    assert_eq!(o.level(), open, "one of the hardest he may do is there");
                }
                if o.level() == TOP {
                    assert!(s.epoch >= s.kept.top);
                    most += 1;
                }
                s.drop_offer(o.id, RESTS);
                s.after(&o);
                s.kept.done[o.level()] += 1;
                assert_eq!(s.kept.open() >= 1, s.kept.done[0] >= 3);
            }
            assert!((10..=27).contains(&most), "{most}");
        }
        // A save of dev189: what he did counts as easy ones, and a list with
        // big jobs he has not earned is made anew.
        let old = ["hit s next 5 last 5 done 3", "hit o 4 who 10 name 0 pay 58750 spot 11 car 0 still 1 until 9999999 taken 0"].map(String::from);
        let mut s = fresh();
        s.kept = Kept::parse(&old);
        assert_eq!((s.kept.done, s.kept.open()), ([3, 0, 0, 0], 1));
        assert!(s.kept.renew);
        s.clock(0);
        assert!(!s.kept.renew && !Kept::parse(&s.kept.lines()).renew);
        assert!(s.kept.offers.len() == OPEN && s.kept.offers.iter().all(|o| o.level() <= 1) && s.kept.offers.iter().any(|o| o.level() == 1));
    }

    #[test]
    fn they_are_where_they_belong_and_not_all_near() {
        let (mut own, mut rooms, mut far, mut all) = (0, 0, 0, 0);
        for seed in 1..400 {
            let mut s = fresh();
            (s.dice, s.kept.done) = (seed, [9, 9, 9, 0]);
            s.clock(0);
            let l = &s.kept.offers;
            let away: Vec<f32> = l.iter().map(|o| flat(places::middle(o.spot), s.pos)).collect();
            assert!(away.iter().all(|&m| m > NEAREST));
            far += usize::from(away.iter().any(|&m| m > 3_500.0) && away.iter().any(|&m| m < 3_500.0));
            for o in l {
                all += 1;
                own += usize::from(places::of(PEOPLE[o.who].file).contains(&o.spot));
                rooms += usize::from(places::has_rooms(o.spot) && o.how == How::Stand);
                assert!(places::haunt(o.spot).is_none() || places::of(PEOPLE[o.who].file).contains(&o.spot), "{o:?}");
            }
            // One nobody could be put in is not used again.
            let o = s.kept.offers[0];
            s.ended(End::Moved(o.id), 0);
            assert!(s.kept.offers[0].spot != o.spot && s.bad == [o.spot] && s.place(o.who, false) != o.spot);
        }
        assert!(own * 10 > all * 7 && rooms > 60 && far > 340, "{own} {rooms} {far} of {all}");
    }

    #[test]
    fn the_forces_are_top_jobs_in_the_base() {
        let mut seen = 0;
        for seed in 1..400 {
            let mut s = fresh();
            (s.dice, s.kept.done) = (seed, [9, 9, 9, 0]);
            s.clock(0);
            for o in s.kept.offers.iter().filter(|o| ["soldier", "officer"].contains(&PEOPLE[o.who].file)) {
                assert!(places::on_base(o.spot) && o.guards() == 0 && o.level() == TOP && o.pay >= 50_000 && o.how != How::Drive, "{o:?}");
                seen += 1;
            }
        }
        assert!(seen > 20, "{seen}");
        // The one he had taken before this. Moved out of the base: with bodyguards.
        let old = ["hit s next 5 last 5 easy 4 places 1", "hit o 21 who 19 name 2 pay 20500 spot 44 car 1 still 0 until 9999999 taken 1"].map(String::from);
        let mut o = Kept::parse(&old).offers[0];
        assert!(places::area(o.spot) == "Mile Zero Air Base" && (o.pay, o.how, o.guards(), o.taken) == (50_000, How::Walk, 0, true));
        o.spot = 0;
        assert_eq!(o.guards(), 3);
    }

    #[test]
    fn a_fall_is_no_kill() {
        assert!(!over(false, 200, 0) && !over(false, 200, 900));
        assert!(over(true, 200, 0) && over(false, 0, 0) && over(false, 20, LIMP_MS));
    }

    #[test]
    fn they_drive_home_and_away_from_him() {
        use std::f32::consts::{FRAC_PI_2, PI};
        let near = |a: f32, b: f32| ((a - b + PI).rem_euclid(2.0 * PI) - PI).abs() < 0.001;
        // He is in the east: they go west; home is north.
        assert!(near(heading([0.0; 3], [0.0; 3], Some([50.0, 0.0, 0.0]), 0.5), -FRAC_PI_2));
        assert!(near(heading([0.0; 3], [0.0, 900.0, 0.0], None, 0.5), 0.0));
        assert!(near(heading([0.0; 3], [0.0, 100.0, 0.0], None, 0.25), FRAC_PI_2));
    }

    #[test]
    fn everyone_has_what_they_need() {
        let known = concat!(include_str!("vehiclenames.tsv"), include_str!("vehicleslater.tsv"));
        assert_eq!(PEOPLE[OFFICIALS].file, "judge");
        for p in &PEOPLE {
            assert_eq!(p.cars.is_empty(), p.ways == Walks, "{}", p.file);
            for c in &p.cases {
                let (least, most) = PAYS[c.level()];
                assert!((least..=most).contains(&c.pay), "{}", c.name);
                // The big ones have a car that everyone fits in.
                assert!(GUARDS[c.level()] == 0 || p.cars.is_empty() || p.cars.iter().any(|x| !SMALL.contains(&x.0)), "{}", c.name);
                assert!(c.level() < TOP || p.can(How::Drive), "{}", c.name);
            }
            for c in &p.cases {
                assert!(c.name.len() <= 17 && c.client.len() <= 20 && c.why.len() <= 68, "{}: {}", c.name, c.why.len());
            }
            for (m, _) in p.cars {
                assert!(known.lines().any(|l| l.split('\t').nth(1) == Some(m)), "{m}");
            }
        }
    }
}
