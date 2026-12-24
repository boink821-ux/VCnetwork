//! Bodyguards hired in PandaMart (the owner, 2026-12-12: "Body guards yoy can
//! buy that follow you around different tiers have better weapons").
//!
//! A child of shoprooms: the guards are made, kept and deleted on the rooms'
//! maker thread with shopstretch.rs's method (one frame of the scripts'
//! Native module pushed so its own Task<Ped> type is used, the task pinned
//! until done; STRETCH.md section 3), and every creation passes the guard on
//! the title's 400-entry script entity table (RESERVE_FOR_GAME stays free).
//! The money (hire fee, daily wage) runs on the shop's hook through
//! shopmoney, as the businesses' does.
//!
//! The game's own AI does the guarding. A guard joins the player's ped group
//! (the 16-byte group from GET_PED_GROUP_INDEX, SET_PED_AS_GROUP_MEMBER, the
//! leader teleport, the group's follow switch) and gets the scripts' buddy
//! mode and the "buddy_on_mission" behaviour tag, as the game's own mission
//! companions do. Relationship group rel_player_ally (the scripts' own, 737
//! sites in script_hashes.tsv); combat attributes AlwaysFight,
//! DisableFleeFromCombat, UseCover, no fleeing; config flag
//! DontInfluenceWantedLevel (7). Weapons are the game's loadouts
//! (_GIVE_WEAPON_COLLECTION_TO_PED with the scripts' own loadout names),
//! stowed while he follows and drawn in a fight. Where the group may not do a job, the mod gives the
//! game's tasks: a guard not in the player's car 3 s after he got in is sent
//! to a free seat (TASK_ENTER_VEHICLE) and put in it when far or slow; one
//! drifting on foot gets a short follow task before the 60 m recovery.
//! A person in combat with the player within 50 m is given to every guard
//! not already fighting
//! (TASK_COMBAT_PED). Guards never get a task against anyone else, so they
//! attack the police or bystanders only when those attack the player.
//!
//! At most 3 guards. The group itself takes 19 members [C: vise, the member
//! cap compare in SET_PED_AS_GROUP_MEMBER's handler] and the entity table
//! has room for many; the limit is the car: a four-seat car takes the player
//! and three guards, so all of them ride with him.
//!
//! Life of a guard: he exists only while hired; dead, he is gone (a line
//! says so; hiring again costs the fee again). He waits off the map while
//! the player is inside a mod home or garage (shopentry.rs) and while a
//! mission or cutscene seems to run (a cutscene playing, a person in the
//! player's group who is not a guard, or the title showing an objective of
//! its own: latched 30-90 s), and is made again near the player after it,
//! after a load and when left far behind. The per-save state keeps the
//! guards' tiers, the day their wages are paid to and wait/follow
//! (modsave tag `g`), never the peds.
//!
//! Wages: at each in-game midnight (shopclock's day number) every hired
//! guard's wage is taken through shopmoney, for each day passed (at most 7).
//! If the money is short, the guard with the highest wage leaves (a line
//! says so) and the rest is asked again.
//!
//! Test switches (with LARP_SHOP=1; times as shopgoto::moment, `w<s>` after
//! the world began):
//! - `LARP_GUARDS_HIRE=<tier 1-3>@<t>|...`: the shop asked for that tier then,
//!   as the phone would.
//! - `LARP_GUARDS_DO=wait@<t>|follow@<t>|dismiss<slot 1-3>@<t>|...`: the
//!   summary's button or a dismiss row pressed then.
//! - `LARP_GUARDS_KILL=<slot 1-3>@<t>|...`: that guard's health set to 0.
//! - `LARP_GUARDS_HOSTILE=<ped model>@<t>|...`: one armed person made 12 m
//!   ahead of the player, in rel_player_enemy, told to fight him (behind the
//!   same table guard); let go 90 s on or when dead.
//! - `LARP_GUARDS_LOOK=<slot 1-3>@<t>|...`: the rooms' script camera 2.6 m in
//!   front of that guard, a frame `gd-look<slot>` 1.5 s on.
//! - `LARP_GUARDS_LOG=<s>`: a state line that often (places, distances, seats,
//!   group, health, armour, weapon, combat, the entity table).
//! - `LARP_GUARDS_SHOTS=1`: frames when a guard is ready and when one dies.
//! - `LARP_GUARDS_MODELS=<tier>:<model>,...`: another model for a tier.
//! - `LARP_GUARDS_LOADOUTS=<tier>:<hash hex>,<hash hex>|...`: other loadouts for
//!   a tier, tried in that order (run 700: the SMG and carbine loadouts showed
//!   no weapon in hand).
//! - `LARP_GUARDS_AWAY=0`: no mission or cutscene check.
//! - `LARP_GUARDS_RECIPE=<word>,...`: `nobuddy` (no buddy mode or tag),
//!   `noarmed` (no buddy_force_armed tag), `nogroup` (follow by task only),
//!   `link` (also CptnTrainer's follower call 0xC753288C9B024633, unknown).
//!
//! Credits: CptnTrainer (CptnMath, github.com/CptnMathh/CptnTrainer,
//! AGPL-3.0 with attribution terms; its bodyguard set-up credits worldsmith
//! by worldsmithh, GPL-3.0-or-later): the set of calls that makes a guard
//! (the player's group, leader teleport, group follow, buddy mode, the
//! buddy_on_mission tag, rel_player_ally, a loadout and the best weapon
//! drawn) was followed, re-measured, no code copied. vise (MIT): the cell
//! layouts of the group, buddy, armour and combat natives and the numbers of
//! the combat attributes and config flags; each cell layout used here was
//! checked against the handler's disassembly [D]. Kerosene (ACDevkit, MIT,
//! through vise's ped catalogue): the guards' model names. ScriptHook VI's
//! name tables (CC BY 4.0): loadout and relationship group names.

use super::{call, cam_off, cam_point, dist, mm3, people_within, place, ray, read, script_pool, token_of, u64_at, unplace, with_program, Rooms, IS_MODEL_IN_CDIMAGE, PED_TASK, RESERVE_FOR_GAME, TASK_PIN, TASK_UNPIN};
use crate::modaddr::Addr;
use crate::shopconfig::K;
use crate::shopmoney::{Ask, money};
use crate::shopprompt::Source;
use larp_hle::settings::shop as menu;
use std::sync::Mutex;
use std::time::{Duration, Instant};

// Natives (handler RVAs of build 1794606036; cells checked against each
// handler's reads [D: phone-mod disassembly of the stubs, 2026-12-12]).
const GET_COORDS: Addr = Addr(0x3c0_9d00);
const GET_HEADING: Addr = Addr(0x3c0_9ed0);
/// SET_ENTITY_COORDS (entity 2, place 2, five flags).
/// SET_PED_MOVE_RATE_OVERRIDE (ped 2, f32) and its undo (ped 2).
const MOVE_RATE: Addr = Addr(0x4bd_6370);
const MOVE_RATE_CLEAR: Addr = Addr(0x4bc_8270);
const DOES_EXIST: Addr = Addr(0x3c0_7510);
/// VI_CREATE_PED_FROM_MODEL_ASYNC (13 cells: model, place 2, heading in
/// radians [C: vise, the handler wraps it by 2 pi], flags, the Native
/// module's index of Task<Ped> in cell 12).
const CREATE_PED: Addr = Addr(0x4bc_8dc0);
/// DELETE_PED / SET_PED_AS_NO_LONGER_NEEDED (cell 0: the address of the
/// 16-byte handle; both write 16 zero bytes there [C: vise]).
const DELETE_PED: Addr = Addr(0x4bc_9280);
const NO_LONGER_NEEDED: Addr = Addr(0x3c1_2f70);
/// SET_ENTITY_AS_MISSION_ENTITY (entity 2, two flags): the calling script
/// takes the entity (another maker thread's guard can then be deleted).
const MISSION_ENTITY: Addr = Addr(0x3c1_2f00);
pub(super) const IS_MODEL_A_PED: Addr = Addr(0x446_04e0);
/// IS_PED_DEAD_OR_DYING (ped 2, flag).
const DEAD_OR_DYING: Addr = Addr(0x4bd_0030);
const GET_HEALTH: Addr = Addr(0x3c0_9f50);
const GET_MAX_HEALTH: Addr = Addr(0x3c0_a3e0);
/// SET_ENTITY_HEALTH (entity 2, health, the one who did it 2, flag, int).
const SET_HEALTH: Addr = Addr(0x3c1_3be0);
const SET_MAX_HEALTH: Addr = Addr(0x3c1_4790);
/// _FORCE_SET_PED_ARMOUR_ON_BODY_PART (ped 2, f32 value, zone 0-5, flag) and
/// its reader (ped 2, zone) -> f32 [C: vise names; D: cells].
const ARMOUR_SET: Addr = Addr(0x4bc_a200);
const ARMOUR_GET: Addr = Addr(0x4bc_b960);
/// GET_PED_GROUP_INDEX (ped 2) -> the 16-byte group; CREATE_GROUP () ->
/// group; DOES_GROUP_EXIST (group 2).
const GROUP_OF: Addr = Addr(0x4bc_c890);
const CREATE_GROUP: Addr = Addr(0x4bc_8c20);
const GROUP_EXISTS: Addr = Addr(0x4bc_9780);
/// SET_PED_AS_GROUP_LEADER (ped 2, group 2, replace flag).
const SET_LEADER: Addr = Addr(0x4bd_7af0);
/// SET_PED_AS_GROUP_MEMBER (ped 2, group 2).
const SET_MEMBER: Addr = Addr(0x4bd_7b80);
/// IS_PED_GROUP_MEMBER (ped 2, group 2, pending flag).
const IS_MEMBER: Addr = Addr(0x4bd_0840);
/// GET_GROUP_SIZE (group 2, has-leader out, count out); GET_PED_AS_GROUP_MEMBER
/// (group 2, index) -> ped 2.
const GROUP_SIZE: Addr = Addr(0x4bc_ae70);
const GROUP_MEMBER: Addr = Addr(0x4bc_ba60);
const REMOVE_FROM_GROUP: Addr = Addr(0x4bd_43f0);
/// SET_GROUP_SEPARATION_RANGE (group 2, f32 m).
const SEPARATION: Addr = Addr(0x4bd_70a0);
/// SET_PED_CAN_TELEPORT_TO_GROUP_LEADER (ped 2, group 2, flag).
const TELEPORT_TO_LEADER: Addr = Addr(0x4bd_8430);
/// _SET_ENABLE_GROUP_FOLLOW (group 2, flag) [C: vise name].
const GROUP_FOLLOW: Addr = Addr(0x4bd_6ab0);
/// _SET_ENABLE_BUDDY_MODE (ped 2, flag) [C: vise name].
const BUDDY_MODE: Addr = Addr(0x4bd_6a30);
/// _BUDDY_ADD_PED (owner 2, buddy 2) [C: vise name]: recipe `buddyadd`.
const BUDDY_ADD: Addr = Addr(0x4bc_6fa0);
/// 0xC753288C9B024633 (ped 2, ped 2, flag, flag) and its undo
/// 0xF3043095112DFF9F: CptnTrainer's guard calls them; what they do is not
/// known (recipe `link`).
const FOLLOWER_LINK: Addr = Addr(0x4bd_5b20);
const FOLLOWER_UNLINK: Addr = Addr(0x4bd_3de0);
/// _ADD_PED_BEHAVIOR_TAG (ped 2, tag hash).
const BEHAVIOR_TAG: Addr = Addr(0x4bd_3a00);
/// SET_PED_RELATIONSHIP_GROUP_HASH (ped 2, hash).
const SET_REL: Addr = Addr(0x4bd_a5d0);
const GET_REL: Addr = Addr(0x4bc_d6a0);
/// SET_RELATIONSHIP_BETWEEN_GROUPS (kind 0-5, hash, hash).
const REL_BETWEEN: Addr = Addr(0x4bd_b410);
/// SET_PED_COMBAT_ATTRIBUTES (ped 2, attribute, flag).
const COMBAT_ATTR: Addr = Addr(0x3cd_7a40);
const COMBAT_ABILITY: Addr = Addr(0x3cd_79c0);
const ACCURACY: Addr = Addr(0x4bd_78e0);
/// SET_PED_SHOOT_RATE (ped 2, 0 to 1000), SET_PED_COMBAT_RANGE (ped 2, 2 far),
/// SET_PED_COMBAT_MOVEMENT (ped 2, 2 goes at them), IS_PED_SHOOTING (ped 2) and
/// TASK_DRIVE_BY (ped 2, ped 2, vehicle 2, place 2, range, how often of 100,
/// bool, pattern).
const SHOOT_RATE: Addr = Addr(0x3cd_84d0);
const COMBAT_RANGE: Addr = Addr(0x3cd_7d40);
const COMBAT_MOVEMENT: Addr = Addr(0x3cd_7cc0);
const IS_SHOOTING: Addr = Addr(0x4bd_1930);
const DRIVE_BY: Addr = Addr(0x4bf_9e30);
/// SET_PED_CONFIG_FLAG (ped 2, flag number, on).
const CONFIG_FLAG: Addr = Addr(0x4bd_8670);
const FLEE_ATTRIBUTES: Addr = Addr(0x4bd_8d60);
const BLOCK_EVENTS: Addr = Addr(0x4bd_5cb0);
/// _GIVE_WEAPON_COLLECTION_TO_PED (ped 2, loadout hash, joaat("loadout")).
const GIVE_LOADOUT: Addr = Addr(0x4a8_7ea0);
/// GET_BEST_PED_WEAPON (ped 2, two ints) -> weapon hash.
const BEST_WEAPON: Addr = Addr(0x4a8_21a0);
/// SET_CURRENT_PED_WEAPON (ped 2, weapon, five ints: CptnTrainer's 1 0 0 0 4).
const SET_WEAPON: Addr = Addr(0x4a8_eca0);
/// _GET_PED_CURRENT_HELD_WEAPON (ped 2) -> weapon hash.
const HELD_WEAPON: Addr = Addr(0x4a8_5c40);
const IS_ARMED: Addr = Addr(0x4a8_9230);
/// _SET_PED_INFINITE_AMMO_ALL (ped 2, on).
const INFINITE_AMMO: Addr = Addr(0x4a9_0bd0);
/// TASK_KNOCKED_OUT (ped 2, int, flag); _TASK_KNOCKED_OUT_SET_DURATION (ped 2,
/// ms); _REMOVE_KNOCKED_OUT_STATE and IS_PED_RAGDOLL (ped 2).
const KNOCK_OUT: Addr = Addr(0x44c_7010);
const KNOCK_TIME: Addr = Addr(0x44c_6fb0);
const WAKE: Addr = Addr(0x4bd_3f60);
const IS_RAGDOLL: Addr = Addr(0x4bd_1410);
/// IS_PED_FLEEING (ped 2).
const FLEEING: Addr = Addr(0x4bd_05e0);
const INVINCIBLE: Addr = Addr(0x3c1_4370);
/// GET_SAFE_COORD_FOR_PED (place 2, on ground, out place, flags) -> bool;
/// GET_GAMEPLAY_CAM_ROT.
const SAFE_COORD: Addr = Addr(0x4bc_e580);
const CAMERA_ROT: Addr = Addr(0x3cd_1fc0);
/// A friend's health is this many times what it takes to put him down, so
/// that no single hit kills him; how long he stays down.
const SPARE: i32 = 20;
const DOWN_MS: u64 = 20_000;
const IS_PISTOL: Addr = Addr(0x4a8_b550);
const IS_RIFLE: Addr = Addr(0x4a8_b670);
const IS_SHOTGUN: Addr = Addr(0x4a8_b790);
/// IS_PED_IN_ANY_VEHICLE (ped 2, three flags); GET_VEHICLE_PED_IS_USING
/// (ped 2, int) -> vehicle 2.
const IN_ANY_VEHICLE: Addr = Addr(0x4bf_5e90);
const VEHICLE_USING: Addr = Addr(0x4bf_5050);
/// IS_VEHICLE_SEAT_FREE (vehicle 2, seat); GET_VEHICLE_MAX_NUMBER_OF_PASSENGERS.
const SEAT_FREE: Addr = Addr(0x4a8_a720);
const PASSENGERS: Addr = Addr(0x4a8_4370);
/// SET_PED_INTO_VEHICLE (ped 2, vehicle 2, seat).
const INTO_VEHICLE: Addr = Addr(0x4bf_8ea0);
/// TASK_ENTER_VEHICLE (ped 2, vehicle 2, timeout ms (not 0), seat, f32
/// speed, flags).
const ENTER_VEHICLE: Addr = Addr(0x4bf_a020);
const GETTING_IN: Addr = Addr(0x4bf_5b70);
/// TASK_LEAVE_ANY_VEHICLE (ped 2, int, int).
const LEAVE_ANY_VEHICLE: Addr = Addr(0x44c_7440);
/// TASK_FOLLOW_TO_OFFSET_OF_ENTITY (ped 2, target 2, offset 2, f32 speed,
/// timeout, f32 stop range, two unread cells, persist, an unread cell, flag).
const FOLLOW_OFFSET: Addr = Addr(0x44c_58a0);
/// TASK_STAND_STILL (ped 2, ms; -1 forever).
const STAND_STILL: Addr = Addr(0x44c_84e0);
/// TASK_START_SCENARIO_IN_PLACE_HASH (ped 2, type, 0, enter anim, 0, heading
/// -1.0, false): the wait pose, "stand_police_guard" (0x797321EB; shown to
/// hold on Clear the road's officers, run 855) instead of a bare stand.
/// LARP_GUARDS_WAIT_POSE=<scenario name> (a test) tries another.
const SCENARIO_IN_PLACE: Addr = Addr(0x44c_85f0);
pub(super) const WAIT_POSE: u32 = 0x7973_21eb;
/// CLEAR_PED_TASKS (entity 2, flag, any).
const CLEAR_TASKS: Addr = Addr(0x44b_d630);
/// TASK_COMBAT_PED (ped 2, target 2, four ints: CptnTrainer's 0 0 -1 0).
const COMBAT_PED: Addr = Addr(0x44c_4990);
/// IS_PED_IN_COMBAT (ped 2, target 2; 0 = anyone).
const IN_COMBAT: Addr = Addr(0x3cd_46a0);
/// _IS_CUTSCENE_PLAYING () [C: vise name; the scripts call it].
const CUTSCENE: Addr = Addr(0x4bf_56c0);
const FADED_OUT: Addr = Addr(0x3cd_4910);
const SWITCHING: Addr = Addr(0x445_fe00);
const INVENTORY_ID_FROM_PED: Addr = Addr(0x3e8_a2d0);
/// GET_PLAYER_WANTED_LEVEL (ped 2) [C: vise, a ped handle in this build].
const WANTED: Addr = Addr(0x3e8_85a0);

/// joaat("rel_player_ally") and joaat("rel_player_enemy") (script_hashes.tsv).
const REL_PLAYER_ALLY: u32 = 0xa448_ef1c;
const REL_PLAYER_ENEMY: u32 = 0x4bad_542c;
/// joaat("loadout"): the second argument of every loadout call (639 sites).
const LOADOUT_STAGE: u32 = 0x0665_32dd;
/// Behaviour tags of the game's mission companions.
const TAG_ON_MISSION: u32 = 0xe0d2_835f;
const TAG_FORCE_ARMED: u32 = 0xc078_c60e;
/// The armed person of the fight test (LARP_GUARDS_HOSTILE): lo_criminal.
const HOSTILE_LOADOUT: u32 = 0xad84_84f0;

/// Combat attributes (alphabetical enum, 163 entries [C: vise]).
const CA_EQUIP_BEST: u64 = 6;
const CA_ALWAYS_FIGHT: u64 = 7;
const CA_ALWAYS_FLEE: u64 = 8;
const CA_DISABLE_FLEE: u64 = 43;
const CA_DRIVEBYS: u64 = 61;
const CA_LEAVE_VEHICLES: u64 = 75;
const CA_FLEE_IN_VEHICLE: u64 = 65;
const CA_USE_COVER: u64 = 102;
/// Config flags [C: vise]: 7 DontInfluenceWantedLevel, 222 NeverLeavesGroup.
const PCF_NO_WANTED: u64 = 7;
const PCF_NEVER_LEAVES_GROUP: u64 = 222;
/// 59 DisableExplosionReactions.
const PCF_NO_BLAST_REACTION: u64 = 59;
/// LAW::_SUPPRESS_WITNESSES_FOR_PED and _SUPPRESS_WITNESS_REPORTS_FOR_PED
/// (ped 2, on) [vise's table: medium and low confidence]: a guard's shots and
/// kills not seen or reported as crimes (the owner's play, 19:02: 2 stars 18 s
/// after his guards' fight, though they have DontInfluenceWantedLevel). Off
/// with LARP_GUARDS_WITNESS=0 (a comparison run).
const SUPPRESS_WITNESSES: Addr = Addr(0x3e9_2890);
const SUPPRESS_REPORTS: Addr = Addr(0x3e9_2830);
/// LAW::_SET_ALL_PEDS_IGNORE_PED_CRIMES (ped, b) [law flags bit 27] and
/// config flag 113 CantWitnessCrimes, as vise sets on its companions: nobody
/// reacts to a guard's crimes (the owner's play: guards' fights brought 2
/// stars). LARP_GUARDS_CRIMES=0 leaves them off (a comparison run).
const ALL_IGNORE_CRIMES: Addr = Addr(0x3e8_fef0);
const PCF_CANT_WITNESS_CRIMES: u64 = 113;

/// At most this many guards (see the module text).
pub(crate) const HIRED: usize = 3;
/// With the slots of his friends (shopchat.rs), after the hired ones.
pub(crate) const CAP: usize = HIRED + 4;

#[path = "shopchat.rs"]
mod chat;
/// The game's clock, as the maker thread last read it: it stands still while
/// the game is paused.
static EPOCH: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);
/// Wages for at most this many days at once (a clock jump, a long sleep).
const MOST_DAYS: i64 = 7;

/// One kind of person: how he is made and armed.
pub(crate) struct Tier {
    /// The name in the log, and the name inside a sentence.
    pub(crate) name: &'static str,
    pub(crate) one: &'static str,
    /// Models in order of choice (the first one the title has is used).
    pub(super) models: &'static [&'static str],
    /// Loadouts in order of choice (the next one if the first left him unarmed).
    loadouts: &'static [u32],
    /// Health as a share of the model's own; armour on each of the six zones.
    health: f32,
    armour: f32,
    accuracy: u64,
    ability: u64,
    /// Mandy or Cal: free, called by text, given both guns.
    friend: bool,
}

#[allow(clippy::too_many_arguments)]
const fn person(name: &'static str, one: &'static str, models: &'static [&'static str], loadouts: &'static [u32], health: f32, accuracy: u64, friend: bool) -> Tier {
    Tier { name, one, models, loadouts, health, armour: 0.0, accuracy, ability: if accuracy < 40 { 1 } else { 2 }, friend }
}

/// Loadouts: LO_MISSION_DEFAULT_PISTOL, _REVOLVER_COMPACT, _SMG_TACTICAL,
/// _SHOTGUN_PUMP, _CARBINE, _ASSAULT (loadouts.tsv; the scripts give each with
/// _GIVE_WEAPON_COLLECTION_TO_PED).
const PISTOL: u32 = 0x8db3_5c42;
const REVOLVER: u32 = 0x4bd7_8a34;
const SMG: u32 = 0x6484_b32e;
const SHOTGUN: u32 = 0x2eb5_fe5b;
const CARBINE: u32 = 0x17f4_910c;
const ASSAULT: u32 = 0xb718_0766;

/// Models: vise's ped catalogue. The second and third are also the staff of
/// the cruise ship and of Panda Key (posted_security, shopislandsecurity.rs);
/// the friends' numbers are those of their slots.
pub(crate) static TIERS: [Tier; 12] = [
    person("Watchman", "watchman", &["s_m_x_aa_navycasual_00", "s_m_x_aa_navycombat_00", "s_m_x_aa_securityguard_00"], &[PISTOL, REVOLVER], 1.0, 35, false),
    person("Agent", "agent", &["s_m_x_privatesecuritybodyguard_00", "s_m_x_aa_privatesecurityhigh_00", "s_m_x_aa_securityguard_00"], &[SMG, SHOTGUN], 2.0, 55, false),
    person("Private contractor", "contractor", &["s_m_x_aa_privatesecurityhighend_00", "s_m_x_di_privatesecurity_00", "s_m_x_aa_privatesecurityhigh_00"], &[CARBINE, ASSAULT], 2.5, 65, false),
    // Mandy of the story, else adults in the title's club wear. Both guns are
    // given (`friend`), so the submachine gun is the best.
    person("Mandy", "Mandy", &["cs_mandy", "a_f_x_aa_promotergirl_nightlife_mixed_mid_00", "a_f_x_aa_localrefined_nightlife_mixed_high_00", "a_f_x_aa_hiphop_nightlife_mixed_mid_00"], &[PISTOL, SMG], 1.5, 45, true),
    person("Cal", "Cal", &["cs_cal", "a_m_x_aa_scubaboat_mixed_mixed_mid_00"], &[PISTOL, SHOTGUN], 1.75, 40, true),
    person("Dunk", "Dunk", &["cs_dunk", "cs_dunk_porter"], &[REVOLVER, SHOTGUN], 1.25, 30, true),
    person("Vicki", "Vicki", &["cs_vicki", "cs_vicky"], &[PISTOL, SMG], 1.5, 45, true),
    person("Patrolman", "patrolman", &["s_m_x_aa_navycombat_00", "s_m_x_aa_securityguardwarehouse_00", "s_m_x_aa_securityguard_00"], &[PISTOL, REVOLVER], 1.25, 40, false),
    person("Patrol officer", "patrol officer", &["s_m_x_aa_navycombat_00", "s_m_x_aa_securityguardwarehouse_00", "s_m_x_aa_securityguard_00"], &[SHOTGUN, PISTOL], 1.25, 40, false),
    person("Agent, second", "agent", &["s_m_x_aa_navycombat_00", "s_m_x_privatesecuritybodyguard_00"], &[SMG, PISTOL], 2.0, 55, false),
    person("Contractor", "contractor", &["s_m_x_aa_lightarmoredswat_00", "s_m_x_aa_navycombat_00", "s_m_x_di_privatesecurity_00"], &[CARBINE, ASSAULT], 2.5, 65, false),
    person("Operator", "operator", &["s_m_x_aa_armoredswat_00", "s_m_x_aa_navycombat_00", "s_m_x_aa_privatesecurityhighend_00"], &[ASSAULT, CARBINE], 4.0, 75, false),
];

/// A Merryweather contract: who comes, its deposit and what it costs a day
/// (shopconfig's).
pub(crate) struct Unit {
    pub(crate) name: &'static str,
    /// Tiers, one for each slot taken.
    members: &'static [usize],
    team: &'static str,
    weapons: &'static str,
    fee: K,
    wage: K,
    about: &'static str,
}

pub(crate) static UNITS: [Unit; 5] = [
    Unit { name: "Watchman", members: &[0], team: "1 soldier", weapons: "Pistol", fee: K::MW_WATCH_FEE, wage: K::MW_WATCH_WAGE,
        about: "One ex-soldier in boots and cargo pants, awake for most of the shift. He follows you, rides in your car and fights anyone who attacks you." },
    Unit { name: "Patrol unit", members: &[7, 8, 7], team: "3 soldiers", weapons: "Pistols, shotgun", fee: K::MW_PATROL_FEE, wage: K::MW_PATROL_WAGE,
        about: "Three soldiers in combat fatigues, one training video. They follow you, ride in your car and fight anyone who attacks you." },
    Unit { name: "Close protection", members: &[9, 9], team: "2 operators", weapons: "Submachine guns", fee: K::MW_CLOSE_FEE, wage: K::MW_CLOSE_WAGE,
        about: "Two operators in combat uniform with submachine guns and twice a watchman's health. They clear every room, even the bathroom." },
    Unit { name: "Contractor team", members: &[10, 10, 10], team: "3 contractors", weapons: "Carbine rifles", fee: K::MW_CONTRACTOR_FEE, wage: K::MW_CONTRACTOR_WAGE,
        about: "Three contractors in heavy combat gear who are not allowed back in four countries. Good shots, with two and a half times a watchman's health." },
    Unit { name: "Black ops", members: &[11, 11, 11], team: "3 operators", weapons: "Assault rifles", fee: K::MW_BLACK_FEE, wage: K::MW_BLACK_WAGE,
        about: "Three operators in full armor, with four times a watchman's health. This contract does not exist." },
];

impl Unit {
    pub(crate) fn fee(&self) -> u32 {
        crate::shopconfig::money(self.fee)
    }

    fn wage(&self) -> u32 {
        crate::shopconfig::money(self.wage)
    }

    /// Who is in each slot when all of them are there.
    fn slots(&self) -> [Option<usize>; HIRED] {
        std::array::from_fn(|i| self.members.get(i).copied())
    }
}

// ---------------------------------------------------------------------------
// Catalogue keys: 0x4247_0000 ("BG") | 0xff the summary, | 0x11-0x15 a unit
// (0x01-0x05 were the old guards and are the friends' pictures), | 0x100 the
// row that ends the contract (the shop's other ranges: 0x5041_0000 packs,
// 0x5354_4100 stash, 0x5052_5600 privacy, 0xe3e0_0000 the empire).

const KEY_BASE: u32 = 0x4247_0000;
const KEY_MASK: u32 = 0xffff_0000;
pub(crate) const SUMMARY: u32 = KEY_BASE | 0xff;

const FIRST_UNIT: u32 = 0x11;
const END: u32 = KEY_BASE | 0x100;

fn unit_key(u: usize) -> u32 {
    KEY_BASE | (FIRST_UNIT + u as u32)
}

pub(crate) fn is_ours(key: u32) -> bool {
    key == SUMMARY || key == END || unit_of_key(key).is_some()
}

fn unit_of_key(key: u32) -> Option<usize> {
    (key & KEY_MASK == KEY_BASE).then(|| ((key & 0xffff) as usize).wrapping_sub(FIRST_UNIT as usize)).filter(|&u| u < UNITS.len())
}

/// Bodyguards are on (proven in runs 700-729; the lead, 2026-12-12); a test
/// may turn them off with `LARP_GUARDS=0`: no rows (the phone's Bodyguards
/// group does not show), no ticks; their save lines are kept as they were.
pub(crate) fn enabled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| !std::env::var("LARP_GUARDS").is_ok_and(|v| v.trim() == "0"))
}

/// Whether the player's place has had 6 s to stream in since he last jumped
/// more than 50 m (guards are made only then; those with him stay).
static SETTLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// Where the guards wait while the player is somewhere they do not follow:
/// 0 nowhere, 1 a home, 2 his yacht, 3 the cruise ship, 4 a business's room
/// (the club). Set by the maker tick, read by the summary's lines.
static OFF_PLACE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

pub(super) fn off_place_now() -> u8 {
    OFF_PLACE.load(std::sync::atomic::Ordering::Relaxed)
}

/// The place the guards stay out of now (OFF_PLACE's numbers): a home or a
/// business entered through its door, aboard his yacht (on its deck, inside its box), aboard or below on
/// the cruise ship, or inside a business's room such as the club.
///
/// # Safety
/// As `call`.
unsafe fn off_place(image: usize, me: [u64; 2], pos: [f32; 3]) -> u8 {
    if let Some(k) = crate::shopentry::inside_home().or_else(crate::shopentry::entering_home) {
        return if crate::business::is_business(k) { 4 } else { 1 };
    }
    // SAFETY: by contract.
    if unsafe { aboard_yacht(image, pos) } {
        return 2;
    }
    if super::cruise::aboard() {
        return 3;
    }
    // Inside a business's room: within its radius and in an interior (the
    // club's radius reaches the street outside its door, where they stay;
    // through the door itself a business is a way, inside_home above).
    // SAFETY: by contract.
    if super::table().iter().any(|r| r.business.is_some() && dist(r.at, pos) < r.radius) && unsafe { call(image + super::GET_INTERIOR_FROM_ENTITY, &[me[0], me[1]])[0] as u32 } != 0 {
        return 4;
    }
    0
}

/// Whether the player stands on his yacht: inside its model's box (1 m of
/// margin round it) and above its origin by a metre or more (on a deck, not
/// in the water beside it).
///
/// # Safety
/// As `call`.
unsafe fn aboard_yacht(image: usize, pos: [f32; 3]) -> bool {
    let Some(h) = super::yacht::his_yacht() else { return false };
    // SAFETY: by contract, throughout.
    unsafe {
        if !yes(call(image + super::DOES_ENTITY_EXIST, &[h[0], h[1]])) {
            return false;
        }
        let at = coords(image, h);
        if pos[2] < at[2] + 1.0 || dist([at[0], at[1], 0.0], [pos[0], pos[1], 0.0]) > 60.0 {
            return false;
        }
        let model = call(image + super::GET_ENTITY_MODEL, &[h[0], h[1]])[0];
        let Some((lo, hi)) = super::dims(image, model) else { return dist([at[0], at[1], 0.0], [pos[0], pos[1], 0.0]) < 20.0 };
        // (GET_ENTITY_HEADING answers radians.)
        let r = f32::from_bits(call(image + GET_HEADING, &[h[0], h[1]])[0] as u32);
        let (dx, dy) = (pos[0] - at[0], pos[1] - at[1]);
        // Heading r turns local +y to (-sin r, cos r) and local +x to (cos r, sin r).
        let (lx, ly) = (dx * r.cos() + dy * r.sin(), -dx * r.sin() + dy * r.cos());
        lx > lo[0] - 1.0 && lx < hi[0] + 1.0 && ly > lo[1] - 1.0 && ly < hi[1] + 1.0 && pos[2] < at[2] + hi[2] + 3.0
    }
}

/// The deposit of a unit's row (the catalogue's price for it; none for the
/// other rows).
pub(crate) fn fee_of(key: u32) -> Option<u32> {
    unit_of_key(key).map(|u| UNITS[u].fee())
}

pub(crate) fn rows() -> Vec<menu::Entry> {
    let mut v = vec![menu::Entry { key: SUMMARY, name: "  Merryweather: wait or follow".to_owned() }];
    for (u, unit) in UNITS.iter().enumerate() {
        v.push(menu::Entry { key: unit_key(u), name: format!("  {} {}", unit.name, crate::shopconfig::short_money(unit.fee())) });
    }
    v.push(menu::Entry { key: END, name: "  End the contract".to_owned() });
    v
}

/// The phone's description of row `key`: the page it is a button of (a
/// dismiss row: the summary), its name, its text.
pub(crate) fn detail(key: u32) -> Option<(Option<u32>, String, String)> {
    if key == SUMMARY {
        return Some((None, "Your contract".to_owned(), "Your Merryweather unit. Tell them to wait here or to follow you, or end the contract. The daily rate is taken from your money at midnight, game time. If one of them is killed, another comes at midnight for a tenth of the deposit.".to_owned()));
    }
    if let Some(u) = unit_of_key(key) {
        return Some((None, UNITS[u].name.to_owned(), UNITS[u].about.to_owned()));
    }
    (key == END).then(|| (Some(SUMMARY), "End the contract".to_owned(), String::new()))
}

// ---------------------------------------------------------------------------
// Pure rules (unit-tested).

/// The days of wages owed at day `today` when they are paid to `paid`: none
/// when the clock is behind (an older save), at most MOST_DAYS.
fn days_owed(paid: i64, today: i64) -> i64 {
    (today - paid).clamp(0, MOST_DAYS)
}

/// Those of a unit who are gone.
fn lost(unit: &Unit, hired: &[Option<usize>; CAP]) -> u32 {
    unit.slots().iter().zip(hired).filter(|(m, h)| m.is_some() && h.is_none()).count() as u32
}

/// What the ones sent in their place cost: a tenth of the deposit each.
fn refill(unit: &Unit, hired: &[Option<usize>; CAP]) -> u32 {
    lost(unit, hired) * (unit.fee() / 10)
}

/// The day number of in-game second `epoch` (midnight starts a day).
fn day_of(epoch: i64) -> i64 {
    epoch.div_euclid(86_400)
}

// ---------------------------------------------------------------------------
// State.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Here {
    /// Not in the world.
    No,
    /// Asked of the title; the task polled.
    Making,
    /// In the world.
    Yes,
}

/// Calls to come in a row from the same spot before he is taken for stuck
/// (one every five seconds or so).
const STUCK: u32 = 6;

/// Where he stood when last called, at what time of the game's, and how many
/// calls he has not moved for.
#[derive(Clone, Copy, Default)]
struct Still { at: [f32; 3], clock: i64, calls: u32 }

impl Still {
    fn after(&mut self, at: [f32; 3], clock: i64) -> u32 {
        if dist(at, self.at) > 1.5 {
            *self = Still { at, clock, calls: 0 };
        } else if clock != self.clock {
            (self.clock, self.calls) = (clock, self.calls + 1);
        }
        self.calls
    }
}

const REGROUP_MS: u32 = 3_000;
/// So far behind he drops whatever fight he is in and runs.
const BREAK_OFF_M: f32 = 45.0;

/// How fast a guard moves when he is `d` metres behind on foot (1 as people
/// do). He is never moved to the player: the game takes the whole group along
/// with a member that is put somewhere, the player too (2026-12-23).
fn hurry(d: f32) -> f32 {
    if d > 40.0 { 1.8 } else if d > 20.0 { 1.5 } else if d > 11.0 { 1.25 } else { 1.0 }
}

/// Keeps a friend or a guard from running off when shots fall or somebody is
/// hurt near him: his combat attributes hold in a fight, but the scare of an
/// event round him sent him away for a moment all the same (2026-12-23). Once
/// he runs he is stopped, and deaf to events for a while; longer when it
/// happens again soon.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Nerve {
    /// Deaf to events until then; 0: he hears them.
    calm_until: u64,
    last: u64,
    times: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Steady { Nothing, Stop, Release }

impl Nerve {
    const NEW: Self = Self { calm_until: 0, last: 0, times: 0 };

    fn step(&mut self, flees: bool, now: u64) -> Steady {
        if flees {
            // (Asked again after half a second at the soonest: the stop needs
            // a moment to show.)
            if self.times > 0 && now < self.last + 500 {
                return Steady::Nothing;
            }
            self.times = if self.times > 0 && now < self.last + 60_000 { self.times + 1 } else { 1 };
            self.last = now;
            self.calm_until = now + if self.times > 1 { 20_000 } else { 8_000 };
            return Steady::Stop;
        }
        if self.calm_until != 0 && now >= self.calm_until {
            self.calm_until = 0;
            return Steady::Release;
        }
        Steady::Nothing
    }
}

/// A group member can walk away in response to an ambient event without
/// leaving the group. Give normal group pathfinding time to catch up first.
#[derive(Clone, Copy)]
struct Regroup {
    sample: Option<(u64, f32)>,
    retry_at: u64,
}

impl Regroup {
    const NEW: Self = Self { sample: None, retry_at: 0 };

    fn due(&mut self, now: u64, distance: f32, free_on_foot: impl FnOnce() -> bool) -> bool {
        if now < self.retry_at || !(8.0..=250.0).contains(&distance) || !free_on_foot() {
            self.sample = None;
            return false;
        }
        let (since, previous) = *self.sample.get_or_insert((now, distance));
        if now.saturating_sub(since) < 1_000 {
            return false;
        }
        // A guard already closing the gap should keep his current path.
        if previous - distance >= 0.75 {
            self.sample = Some((now, distance));
            return false;
        }
        self.sample = None;
        self.retry_at = now + u64::from(REGROUP_MS) + 2_000;
        true
    }
}

/// Cal's clothes. The title gives each made body of his one of his outfits
/// by chance, his underwear among them; he is made again until he has on the
/// one he wore before, or at first any that dresses him.
#[derive(Clone, Debug, Default)]
struct Wear {
    /// The outfit he keeps (saved; 0 not known yet).
    keeps: u32,
    /// Those he is not to wear.
    not: Vec<u32>,
    /// Bodies refused in a row.
    rolls: u32,
    /// Told to change.
    change: bool,
}

/// Bodies looked at for the outfit he keeps, and for any that dresses him.
const SAME_ROLLS: u32 = 6;
const ANY_ROLLS: u32 = 14;
/// Bodies looked at for clothes other than those he was told to take off:
/// the title may know him in one dressed outfit only (77 bodies in a row,
/// 2026-12-22: that one and his underwear), and then he has them back.
const OTHER_ROLLS: u32 = 4;
const CAL: usize = HIRED + 1;

impl Wear {
    /// Whether a body with this outfit stays.
    fn takes(&mut self, outfit: u32, dressed: Option<bool>) -> bool {
        if dressed == Some(true) && self.rolls >= OTHER_ROLLS && self.not.contains(&outfit) {
            self.not.retain(|&n| n != outfit);
            self.keeps = 0;
        }
        let good = dressed != Some(false) && !self.not.contains(&outfit);
        if outfit == 0 || self.rolls >= ANY_ROLLS || good && (self.keeps == 0 || self.keeps == outfit || self.rolls >= SAME_ROLLS) {
            if good && self.keeps == 0 {
                self.keeps = outfit;
            }
            self.rolls = 0;
            return true;
        }
        self.rolls += 1;
        if dressed == Some(false) {
            if self.keeps == outfit {
                self.keeps = 0;
            }
            if !self.not.contains(&outfit) {
                self.not.push(outfit);
            }
        }
        false
    }
}

/// A guard's body in the world (the maker's side).
#[derive(Clone, Copy)]
struct Body {
    here: Here,
    /// Getting into the player's car: no fight keeps him from it, and nobody
    /// tells him to fight till he sits.
    boards: bool,
    /// Rooms ms he last fired, was last put on to somebody for not firing,
    /// and of the next line about it; the looks that saw him fire since.
    fired_at: u64,
    pushed_at: u64,
    fire_line_at: u64,
    fired: u32,
    /// Shooting out of the player's car.
    drives_by: bool,
    /// Times he was found without a gun.
    gunless: u32,
    ped: [u64; 2],
    task: usize,
    holder: [u64; 4],
    /// Rooms ms of the request, then of the making.
    since: u64,
    thread: u32,
    tier: usize,
    /// No new request before this (rooms ms).
    retry_at: u64,
    fails: u32,
    /// The weapon check: when, how many loadouts tried.
    arm_at: u64,
    armed_tries: usize,
    /// In the player's group (last check), group checks failed in a row,
    /// the fallback follow task given.
    member: bool,
    joins_failed: u32,
    follow_task: bool,
    group_check_at: u64,
    regroup: Regroup,
    stuck: Still,
    /// Made to run faster than people do, to catch up.
    hurries: bool,
    /// The player's car: since when he is in it without this guard; when the
    /// next enter task may be given; the seat asked for.
    car_since: Option<u64>,
    enter_at: u64,
    seat: Option<i32>,
    leave_at: u64,
    /// Wait mode: where he waits; whether he was told to.
    wait_at: Option<[f32; 3]>,
    told_wait: bool,
    /// A frame of him once he is ready (LARP_GUARDS_SHOTS).
    shot_at: u64,
    /// Where he is, as last seen; made out of sight and on his way over.
    at: [f32; 3],
    arrives: bool,
    /// Told to fight: when last, how often since he last did (while the
    /// game's clock ran), and that clock then.
    told_at: u64,
    told: u32,
    told_clock: i64,
    /// The gun last told in the log.
    fights_with: u32,
    called_at: u64,
    /// A friend is out cold with less health than this; until when; and when
    /// it is looked at whether he got up.
    floor: i32,
    down_until: u64,
    up_check: u64,
    nerve: Nerve,
}

impl Body {
    const fn none() -> Body {
        Body {
            here: Here::No,
            ped: [0; 2],
            task: 0,
            holder: [0; 4],
            since: 0,
            thread: 0,
            tier: 0,
            retry_at: 0,
            fails: 0,
            arm_at: 0,
            armed_tries: 0,
            member: false,
            joins_failed: 0,
            follow_task: false,
            group_check_at: 0,
            regroup: Regroup::NEW,
            stuck: Still { at: [0.0; 3], clock: 0, calls: 0 },
            hurries: false,
            car_since: None,
            enter_at: 0,
            seat: None,
            leave_at: 0,
            wait_at: None,
            told_wait: false,
            shot_at: 0,
            at: [0.0; 3],
            arrives: false,
            boards: false,
            fired_at: 0,
            pushed_at: 0,
            fire_line_at: 0,
            fired: 0,
            drives_by: false,
            gunless: 0,
            told_at: 0,
            told: 0,
            told_clock: 0,
            fights_with: 0,
            called_at: 0,
            floor: 0,
            down_until: 0,
            up_check: 0,
            nerve: Nerve::NEW,
        }
    }
}

/// What the phone asked for, done on the hook's next tick.
#[derive(Clone, Copy, Debug)]
enum Asked {
    Hire(usize),
}

/// A money request out: its ticket and what it is for.
#[derive(Clone, Copy, Debug)]
enum Job {
    Hire { unit: usize, fee: u32 },
    /// `refill`: with those sent for the ones lost.
    Wages { amount: u32, days: i64, refill: bool },
}

/// The fight test's person.
struct Hostile {
    task: usize,
    holder: [u64; 4],
    since: u64,
    ped: [u64; 2],
    until: u64,
    thread: u32,
}

struct State {
    /// The contract (saved), and whether its lost ones are not paid for now.
    unit: Option<usize>,
    bare: bool,
    /// The tier of the guard in each slot (saved).
    hired: [Option<usize>; CAP],
    /// The day their wages are paid to (saved; 0 not known yet).
    paid_day: i64,
    /// Wait here (true) or follow (saved).
    wait: bool,
    /// The same for each friend (saved).
    friend_waits: [bool; chat::FRIENDS],
    cal: Wear,
    asked: Option<Asked>,
    job: Option<(u64, Job)>,
    /// The next wage request not before this (hook ms).
    wage_retry: u64,
    /// The hook's next step (100 ms apart; 5 ms while a request is out).
    hook_at: u64,
    /// The line shown to the player, until.
    notice: Option<(String, Instant)>,
    /// Lines waiting their turn.
    notices: Vec<String>,
    bodies: [Body; CAP],
    /// A load was applied: the bodies are made anew.
    reload: bool,
    /// The player's group, as last read.
    group: [u64; 2],
    groups_ranged: Vec<[u64; 2]>,
    /// When a group was last made for him.
    group_made: Option<Instant>,
    /// Mission or cutscene: guards kept away until (rooms ms), and why.
    away_until: u64,
    away_why: &'static str,
    /// The guards are kept away now (for the phone's lines).
    away: bool,
    /// LARP_GUARDS_AWAY=0: no mission check (a test).
    away_check: bool,
    assist_at: u64,
    step_at: u64,
    log_every: u64,
    log_at: u64,
    shots: bool,
    /// Test switches: (what, moment, done).
    hires: Vec<(usize, u64, bool)>,
    dos: Vec<(String, u64, bool)>,
    kills: Vec<(usize, u64, bool)>,
    hostiles: Vec<(String, u64, bool)>,
    looks: Vec<(usize, u64, bool)>,
    /// The camera test under way: slot, frame at, camera off at.
    look: Option<(usize, u64, u64)>,
    hostile: Option<Hostile>,
    recipe: Vec<String>,
    models: [Option<(String, u64)>; TIERS.len()],
    /// Models checked (tier -> the one the title has).
    chosen: [Option<(String, u64)>; TIERS.len()],
    guard_refusing: bool,
    started: Instant,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

pub(super) fn is_mod_actor(ped: [u64; 2]) -> bool {
    super::staff::protected_by(&STATE, |state| {
        state.as_ref().is_some_and(|s| s.bodies.iter().any(|b| b.ped == ped))
    })
}

/// His friends in the world, for the map: slot, place, name.
pub(crate) fn friends() -> Vec<(u32, [f32; 3], &'static str)> {
    let Ok(g) = STATE.try_lock() else { return LAST_SEEN.lock().map_or_else(|_| Vec::new(), |l| l.clone()) };
    let all: Vec<_> = g.as_ref().map_or_else(Vec::new, |s| (HIRED..CAP).filter(|&i| s.bodies[i].here == Here::Yes && s.bodies[i].at != [0.0; 3]).map(|i| (i as u32, s.bodies[i].at, TIERS[i].name)).collect());
    if let Ok(mut l) = LAST_SEEN.lock() {
        l.clone_from(&all);
    }
    all
}

/// (While the state is held elsewhere, so that no marker blinks.)
static LAST_SEEN: Mutex<Vec<(u32, [f32; 3], &'static str)>> = Mutex::new(Vec::new());

/// LARP_GUARDS_LOADOUTS: a test's own loadouts by tier (empty: the tier's).
static LOADOUTS: Mutex<[Vec<u32>; TIERS.len()]> = Mutex::new([const { Vec::new() }; TIERS.len()]);

/// The loadouts tried for tier `t`: a test's, else the tier's own.
fn loadouts_of(t: usize) -> Vec<u32> {
    let own = LOADOUTS.lock().unwrap_or_else(|e| e.into_inner())[t].clone();
    if own.is_empty() { TIERS[t].loadouts.to_vec() } else { own }
}

fn switch(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.trim().is_empty())
}

/// `<what>@<moment>|...` test lists.
fn timed(name: &str) -> Vec<(String, u64, bool)> {
    switch(name).map_or_else(Vec::new, |v| {
        v.split('|')
            .filter_map(|t| {
                let (what, at) = t.trim().rsplit_once('@')?;
                Some((what.trim().to_owned(), crate::shopgoto::moment(at)?, false))
            })
            .collect()
    })
}

fn slot_list(name: &str) -> Vec<(usize, u64, bool)> {
    timed(name).into_iter().filter_map(|(w, t, d)| Some((w.parse::<usize>().ok().filter(|n| (1..=TIERS.len()).contains(n))? - 1, t, d))).collect()
}

impl State {
    fn new() -> State {
        let mut models: [Option<(String, u64)>; TIERS.len()] = [const { None }; TIERS.len()];
        if let Some(v) = switch("LARP_GUARDS_LOADOUTS") {
            let mut l = LOADOUTS.lock().unwrap_or_else(|e| e.into_inner());
            for part in v.split('|') {
                if let Some((t, list)) = part.split_once(':') {
                    if let Some(t) = t.trim().parse::<usize>().ok().filter(|t| (1..=3).contains(t)) {
                        l[t - 1] = list.split(',').filter_map(|h| u32::from_str_radix(h.trim().trim_start_matches("0x"), 16).ok()).collect();
                    }
                }
            }
        }
        if let Some(v) = switch("LARP_GUARDS_MODELS") {
            for part in v.split(',') {
                if let Some((t, m)) = part.split_once(':') {
                    if let Some(t) = t.trim().parse::<usize>().ok().filter(|t| (1..=3).contains(t)) {
                        let m = m.trim().to_ascii_lowercase();
                        models[t - 1] = Some((m.clone(), mm3(&m)));
                    }
                }
            }
        }
        // Pair consumes the one fixture order. Never leak it through
        // to the single-actor serial queue, even on a rejected drill.
        let s = State {
            unit: None,
            bare: false,
            hired: [None; CAP],
            paid_day: 0,
            wait: false,
            friend_waits: [false; chat::FRIENDS],
            cal: Wear::default(),
            asked: None,
            job: None,
            wage_retry: 0,
            hook_at: 0,
            notice: None,
            notices: Vec::new(),
            bodies: [Body::none(); CAP],
            reload: false,
            group: [0; 2],
            groups_ranged: Vec::new(),
            group_made: None,
            away_until: 0,
            away_why: "",
            away: false,
            away_check: switch("LARP_GUARDS_AWAY").as_deref() != Some("0"),
            assist_at: 0,
            step_at: 0,
            log_every: switch("LARP_GUARDS_LOG").and_then(|v| v.parse::<u64>().ok()).unwrap_or(0) * 1000,
            log_at: 0,
            shots: switch("LARP_GUARDS_SHOTS").as_deref() == Some("1"),
            hires: slot_list("LARP_GUARDS_HIRE"),
            dos: timed("LARP_GUARDS_DO"),
            kills: slot_list("LARP_GUARDS_KILL"),
            hostiles: timed("LARP_GUARDS_HOSTILE"),
            looks: slot_list("LARP_GUARDS_LOOK"),
            look: None,
            hostile: None,
            recipe: switch("LARP_GUARDS_RECIPE").map_or_else(Vec::new, |v| v.split(',').map(|w| w.trim().to_owned()).collect()),
            models,
            chosen: [const { None }; TIERS.len()],
            guard_refusing: false,
            started: Instant::now(),
        };
        tracing::info!(
            "guards: {}, at most {HIRED}; units {}; test hires {:?}, actions {:?}, kills {:?}, hostiles {:?}, looks {:?}, log every {} s, recipe {:?}, models {:?}",
            if enabled() { "on" } else { "off (LARP_GUARDS=0)" },
            UNITS.iter().map(|t| format!("{} {} + {} a day", t.name, money(i64::from(t.fee())), money(i64::from(t.wage())))).collect::<Vec<_>>().join(", "),
            s.hires,
            s.dos,
            s.kills,
            s.hostiles,
            s.looks,
            s.log_every / 1000,
            s.recipe,
            s.models
        );
        s
    }

    fn ms(&self) -> u64 {
        self.started.elapsed().as_millis() as u64
    }

    fn has(&self, word: &str) -> bool {
        self.recipe.iter().any(|w| w == word)
    }

    fn say(&mut self, line: String) {
        tracing::info!("guards: line: {line}");
        menu::status(line.clone());
        self.notices.push(line);
    }

    fn count(&self) -> usize {
        self.hired[..HIRED].iter().flatten().count()
    }

    fn waits(&self, slot: usize) -> bool {
        if slot < HIRED { self.wait } else { self.friend_waits[slot - HIRED] }
    }
}

fn with_state<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut g = STATE.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(State::new))
}

// ---------------------------------------------------------------------------
// The phone's side.

// A hire still goes on the payroll while the guard waits elsewhere.
fn hire_delay(away: bool, place: u8) -> Option<&'static str> {
    match (away, place) {
        (true, _) => Some("Guards return after the mission."),
        (_, 2 | 3) => Some("Guards wait ashore."),
        (_, 1 | 4) => Some("Guards wait outside."),
        _ => None,
    }
}

fn hire_status(away: bool, unit: &Unit, price: &str) -> String {
    let delay = hire_delay(away, OFF_PLACE.load(std::sync::atomic::Ordering::Relaxed));
    format!("Merryweather {} signed for {price}. {}", unit.name, delay.unwrap_or("Your unit is on the way."))
}

/// The rows' live state and the keys to hide (dismiss rows of empty slots).
pub(crate) fn live() -> (Vec<(u32, menu::Live)>, Vec<u32>) {
    let Ok(mut g) = STATE.try_lock() else { return (Vec::new(), Vec::new()) };
    let s = g.get_or_insert_with(State::new);
    let ready = crate::modsave::ready();
    let n = s.count();
    let mut live = Vec::new();
    let mut hidden = Vec::new();
    // The summary.
    let mut lines = vec![s.unit.map_or_else(|| "You have no contract. Pick a unit from this list.".to_owned(), |u| format!("Unit: {}.", UNITS[u].name))];
    if let Some(u) = s.unit {
        let unit = &UNITS[u];
        for i in 0..unit.members.len() {
            let where_ = match (s.hired[i], s.bodies[i].here) {
                (None, _) => "killed, another comes at midnight",
                (_, Here::Yes) if s.bodies[i].arrives => "on the way",
                (_, Here::Yes) if s.wait => "waiting where you left them",
                (_, Here::Yes) => "with you",
                (_, Here::Making) => "on the way",
                _ if s.away => "off duty until the mission ends",
                _ => match OFF_PLACE.load(std::sync::atomic::Ordering::Relaxed) {
                    1 | 4 => "waiting outside",
                    2 | 3 => "waiting ashore",
                    _ => "on the way",
                },
            };
            lines.push(format!("Guard {}: {}, {}.", i + 1, TIERS[unit.members[i]].one, where_));
        }
        lines.push(format!("Rate: {} a day.", money(i64::from(unit.wage()))));
        if lost(unit, &s.hired) > 0 {
            lines.push(format!("Replacements: {} at midnight.", money(i64::from(refill(unit, &s.hired)))));
        }
    }
    let size = s.unit.map_or(HIRED, |u| UNITS[u].members.len());
    let summary = if s.unit.is_none() || !ready {
        menu::Live { lines, disabled: true, price: Some(if ready { "No contract".into() } else { "Loading".into() }), ..Default::default() }
    } else {
        menu::Live { lines, button: Some(if s.wait { "Follow me".into() } else { "Wait here".into() }), price: Some(format!("{n} of {size}")), ..Default::default() }
    };
    live.push((SUMMARY, summary));
    for (u, unit) in UNITS.iter().enumerate() {
        let mut lines = vec![format!("Team: {}.", unit.team), format!("Weapons: {}.", unit.weapons), format!("Rate: {} a day, at midnight.", money(i64::from(unit.wage())))];
        if let Some(have) = s.unit.filter(|&h| h != u) {
            lines.push(format!("Replaces: {}.", UNITS[have].name));
        }
        if let Some(delay) = hire_delay(s.away, OFF_PLACE.load(std::sync::atomic::Ordering::Relaxed)) {
            lines.push(delay.into());
        }
        let price = Some(money(i64::from(unit.fee())));
        live.push((unit_key(u), if !ready {
            menu::Live { lines, button: Some("Sign the contract".into()), price, tag: Some("Loading".into()), disabled: true, ..Default::default() }
        } else if s.unit == Some(u) {
            menu::Live { lines, button: Some("Your unit".into()), price, tag: Some("Your unit".into()), disabled: true, ..Default::default() }
        } else {
            menu::Live { lines, button: Some("Sign the contract".into()), price, ..Default::default() }
        }));
    }
    match s.unit {
        Some(u) if ready => live.push((END, menu::Live { button: Some("End the contract".into()), price: Some(UNITS[u].name.into()), ..Default::default() })),
        _ => hidden.push(END),
    }
    (live, hidden)
}

/// The shop's menu asked for row `key` (the phone or the panel).
pub(crate) fn ask(key: u32) {
    let mut g = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let s = g.get_or_insert_with(State::new);
    if !crate::modsave::ready() {
        menu::status("Nothing done. Wait until the game has loaded.");
        return;
    }
    if key == SUMMARY {
        if s.unit.is_none() {
            menu::status("You have no Merryweather unit. Sign a contract in VC Network.");
            return;
        }
        s.wait = !s.wait;
        for b in s.bodies[..HIRED].iter_mut() {
            b.told_wait = false;
        }
        let line = if s.wait { "Your unit waits here." } else { "Your unit follows you." };
        tracing::info!("guards: mode {}", if s.wait { "wait" } else { "follow" });
        s.say(line.to_owned());
        return;
    }
    if key == END {
        let Some(u) = s.unit.take() else { return };
        s.hired[..HIRED].fill(None);
        s.bare = false;
        tracing::info!("guards: the contract with {} ended by him", UNITS[u].name);
        s.say(format!("Your contract with {} is over.", UNITS[u].name));
        return;
    }
    let Some(u) = unit_of_key(key) else { return };
    let unit = &UNITS[u];
    if s.unit == Some(u) {
        menu::status("That is already your unit.");
        return;
    }
    if s.asked.is_some() || s.job.is_some() {
        menu::status("Not signed. Another payment is in progress. Try again in a moment.");
        return;
    }
    s.asked = Some(Asked::Hire(u));
    menu::status_args("Signing {0} for {1}.", &[&unit.name, &money(i64::from(unit.fee()))]);
}

/// The state's lines for the save being written: `g unit <unit> <who is
/// there, a bit each>`, one per friend, `g <slot> <tier>`, and
/// `g paid <day> <wait 0/1>`; none with nobody.
pub(crate) fn save_lines() -> Vec<String> {
    let g = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let Some(s) = g.as_ref() else { return Vec::new() };
    let mut lines = lines_of(s.unit, &s.hired, s.paid_day, s.wait);
    lines.extend(chat::save_lines(&s.friend_waits));
    if s.cal.keeps != 0 {
        lines.push(format!("wear cal {:08x}", s.cal.keeps));
    }
    lines
}

fn lines_of(unit: Option<usize>, hired: &[Option<usize>; CAP], paid_day: i64, wait: bool) -> Vec<String> {
    let mut v = Vec::new();
    if let Some(u) = unit {
        let there = (0..HIRED).filter(|&i| hired[i].is_some()).fold(0, |m, i| m | 1 << i);
        v.push(format!("g unit {} {there} # {}", u + 1, UNITS[u].name));
    }
    v.extend((HIRED..CAP).filter_map(|i| hired[i].map(|t| format!("g {} {} # {}", i + 1, t + 1, TIERS[t].name))));
    if !v.is_empty() {
        v.push(format!("g paid {paid_day} {}", u8::from(wait)));
    }
    v
}

/// What `lines` (a save's state) say: the contract, the guards, the day paid
/// to, wait. The guards of before there were contracts are gone.
fn parse_lines(lines: &[String]) -> (Option<usize>, [Option<usize>; CAP], i64, bool) {
    let mut hired = [None; CAP];
    let mut unit = None;
    let (mut paid, mut wait) = (0, false);
    for w in crate::modsave::tagged(lines, "g") {
        let n = |i: usize| w.get(i).and_then(|d| d.parse::<usize>().ok());
        match w.first().copied() {
            Some("paid") => {
                paid = w.get(1).and_then(|d| d.parse().ok()).unwrap_or(0);
                wait = w.get(2).is_some_and(|x| *x == "1");
            }
            Some("unit") => {
                unit = n(1).filter(|u| (1..=UNITS.len()).contains(u)).map(|u| u - 1);
                if let Some(u) = unit {
                    let there = n(2).unwrap_or(usize::MAX);
                    for (i, m) in UNITS[u].slots().into_iter().enumerate() {
                        hired[i] = m.filter(|_| there & 1 << i != 0);
                    }
                }
            }
            // (Mandy was one of the three before she had a slot of her own.)
            Some(_) => {
                if let Some(t) = n(1).filter(|t| (HIRED + 1..=CAP).contains(t)) {
                    hired[t - 1] = Some(t - 1);
                }
            }
            None => {}
        }
    }
    if hired[..HIRED].iter().all(Option::is_none) {
        unit = None;
    }
    (unit, hired, paid, wait)
}

/// The outfit Cal keeps, by a save's lines.
fn worn(lines: &[String]) -> u32 {
    crate::modsave::tagged(lines, "wear").find(|w| w.first() == Some(&"cal")).and_then(|w| u32::from_str_radix(w.get(1)?, 16).ok()).unwrap_or(0)
}

/// The state of the save loaded: its guards (made anew near the player).
pub(crate) fn restore(lines: &[String]) {
    let (unit, hired, paid, wait) = parse_lines(lines);
    let friend_waits = chat::restore(lines);
    with_state(|s| {
        s.friend_waits = friend_waits;
        s.cal = Wear { keeps: worn(lines), ..Wear::default() };
        s.unit = unit;
        s.bare = false;
        s.hired = hired;
        s.paid_day = paid;
        s.wait = wait;
        s.asked = None;
        s.job = None;
        s.reload = true;
        tracing::info!("guards: state restored: {:?} {:?}, wages paid to day {paid}, {}", unit.map(|u| UNITS[u].name), hired.iter().map(|h| h.map(|t| TIERS[t].name)).collect::<Vec<_>>(), if wait { "wait" } else { "follow" });
    });
}

// ---------------------------------------------------------------------------
// The hook's side: money, the line, test asks.

/// On every call of the shop's hook (a script thread, inside a native call).
pub(crate) fn tick(image: usize, original: usize) {
    if image == 0 || original == 0 {
        return;
    }
    let Ok(mut g) = STATE.try_lock() else { return };
    let s = g.get_or_insert_with(State::new);
    let now = s.ms();
    if now < s.hook_at {
        return;
    }
    s.hook_at = now + if s.job.is_some() { 5 } else { 100 };
    // The line: one at a time, 6 s each (the title's objective line).
    if s.notice.as_ref().is_some_and(|n| n.1.elapsed() >= Duration::from_secs(6)) {
        s.notice = None;
    }
    if s.notice.is_none() && !s.notices.is_empty() {
        s.notice = Some((s.notices.remove(0), Instant::now()));
    }
    crate::shopprompt::offer(Source::Guards, s.notice.as_ref().map(|n| (0.0, n.0.clone())));
    if !crate::modsave::ready() || menu::world_ms().is_none() {
        return;
    }
    chat::tick(s);
    // Test asks, through the menu as the phone would.
    if let Some(n) = s.hires.iter().position(|h| !h.2 && crate::shopgoto::due(h.1, now)) {
        s.hires[n].2 = true;
        tracing::info!("guards: LARP_GUARDS_HIRE asks for {}", UNITS[s.hires[n].0 % UNITS.len()].name);
        menu::ask(unit_key(s.hires[n].0 % UNITS.len()));
    }
    if let Some(n) = s.dos.iter().position(|d| !d.2 && crate::shopgoto::due(d.1, now)) {
        s.dos[n].2 = true;
        let what = s.dos[n].0.clone();
        let key = match what.as_str() {
            "wait" | "follow" => Some(SUMMARY).filter(|_| (what == "wait") != s.wait),
            d => d.starts_with("dismiss").then_some(END),
        };
        tracing::info!("guards: LARP_GUARDS_DO {what}: {key:x?}");
        if let Some(k) = key {
            menu::ask(k);
        }
    }
    // SAFETY: on the hook's script thread inside a native call.
    unsafe { money_step(image, original, s, now) };
}

/// Starts an asked hire or the day's wages, and settles a request that ended.
///
/// # Safety
/// As `call`, on the hook's script thread.
unsafe fn money_step(image: usize, original: usize, s: &mut State, now: u64) {
    // SAFETY: by contract, throughout.
    unsafe {
        if let Some((ticket, job)) = s.job {
            let Some(o) = crate::shopmoney::take(ticket) else { return };
            s.job = None;
            match job {
                Job::Hire { unit, fee } => {
                    let u = &UNITS[unit];
                    if o.charged() {
                        tracing::info!("guards: {} signed for {}: cash {} -> {}", u.name, money(i64::from(fee)), money(o.before), money(o.after));
                        sign(s, unit, day_of(crate::shopclock::epoch(image)));
                        s.say(hire_status(s.away, u, &money(i64::from(fee))));
                    } else {
                        tracing::warn!("guards: {} not signed: {o:?}", u.name);
                        menu::status_args("Not signed: {0}. Nothing was taken.", &[&o.why()]);
                    }
                }
                Job::Wages { amount, days, refill } => {
                    if o.charged() {
                        s.paid_day += days;
                        tracing::info!("guards: {} for {days} day(s) paid (replacements: {refill}): cash {} -> {}; paid to day {}", money(i64::from(amount)), money(o.before), money(o.after), s.paid_day);
                        s.say(format!("Paid Merryweather {}.{}", money(i64::from(amount)), if refill { " Your replacements are here." } else { "" }));
                        if refill {
                            fill(s);
                        }
                        s.bare = false;
                    } else if o.insufficient_funds() {
                        unpaid(s);
                    } else {
                        tracing::warn!("guards: wages of {} not paid: {o:?}; asked again in 10 s", money(i64::from(amount)));
                        s.wage_retry = now + 10_000;
                    }
                }
            }
            return;
        }
        let me = call(original, &[]);
        if me[0] == 0 && me[1] == 0 {
            return;
        }
        let inventory = call(image + INVENTORY_ID_FROM_PED, &[me[0], me[1]])[0] as u32;
        if let Some(Asked::Hire(u)) = s.asked.take() {
            let unit = &UNITS[u];
            if menu::free() || unit.fee() == 0 {
                sign(s, u, day_of(crate::shopclock::epoch(image)));
                s.say(hire_status(s.away, unit, "free"));
                return;
            }
            match crate::shopmoney::start(image, inventory, Ask::Charge(unit.fee()), "a Merryweather contract") {
                Ok(ticket) => s.job = Some((ticket, Job::Hire { unit: u, fee: unit.fee() })),
                Err(why) => menu::status_args("Not signed. {0}", &[&why]),
            }
            return;
        }
        // The wages, at the first tick of a new in-game day.
        let epoch = crate::shopclock::epoch(image);
        let Some(unit) = s.unit.map(|u| &UNITS[u]).filter(|_| epoch > 0) else { return };
        let today = day_of(epoch);
        if s.paid_day == 0 || s.paid_day > today {
            // Not known yet, or a save older than the state: from today.
            if s.paid_day > today {
                tracing::info!("guards: the clock (day {today}) is behind the wages' day {}; counted from today", s.paid_day);
            }
            s.paid_day = today;
            return;
        }
        let days = days_owed(s.paid_day, today);
        if days == 0 || now < s.wage_retry || !crate::shopmoney::idle() {
            return;
        }
        if today - s.paid_day > MOST_DAYS {
            tracing::info!("guards: {} days since the wages were paid; {MOST_DAYS} are taken", today - s.paid_day);
            s.paid_day = today - MOST_DAYS;
        }
        let back = if s.bare { 0 } else { refill(unit, &s.hired) };
        let amount = unit.wage() * days as u32 + back;
        if amount == 0 {
            // (Rates of $0 in pandamart.ini: nothing to take.)
            s.paid_day = today;
            fill(s);
            return;
        }
        match crate::shopmoney::start(image, inventory, Ask::Charge(amount), "Merryweather") {
            Ok(ticket) => {
                tracing::info!("guards: day {today}: wages of {} for {days} day(s) asked", money(i64::from(amount)));
                s.job = Some((ticket, Job::Wages { amount, days, refill: back > 0 }));
            }
            Err(why) if why.starts_with("Not enough money") => unpaid(s),
            Err(why) => {
                tracing::info!("guards: wages not asked yet: {why}");
                s.wage_retry = now + 5000;
            }
        }
    }
}

/// The contract begins: all of its people, in place of the ones before.
fn sign(s: &mut State, unit: usize, today: i64) {
    if s.unit.is_none() {
        s.paid_day = today;
    }
    s.unit = Some(unit);
    s.bare = false;
    s.wait = false;
    fill(s);
}

/// Everybody of the contract is there (again).
fn fill(s: &mut State) {
    let Some(u) = s.unit else { return };
    for (i, m) in UNITS[u].slots().into_iter().enumerate() {
        s.hired[i] = m;
    }
}

/// The day cannot be paid: first without the replacements; then they leave.
fn unpaid(s: &mut State) {
    let Some(u) = s.unit else { return };
    if !s.bare && lost(&UNITS[u], &s.hired) > 0 {
        tracing::info!("guards: money short: the rate alone");
        s.bare = true;
        return;
    }
    s.unit = None;
    s.bare = false;
    s.hired[..HIRED].fill(None);
    tracing::info!("guards: money short: {} leaves", UNITS[u].name);
    s.say(format!("Merryweather pulled your unit. You could not pay the {} rate.", money(i64::from(UNITS[u].wage()))));
}

// ---------------------------------------------------------------------------
// The maker's side: the bodies.

fn f(v: f32) -> u64 {
    u64::from(v.to_bits())
}

fn yes(r: [u64; 4]) -> bool {
    r[0] & 0xff != 0
}

/// Asks the capture for a frame named `gd-<name>`.
fn shot(name: &str) {
    if let Some(dir) = switch("LARP_CAPTURE") {
        let dir = std::path::PathBuf::from(dir);
        let tmp = dir.join("now.tmp");
        if std::fs::write(&tmp, format!("gd-{name}")).is_ok() {
            let _ = std::fs::rename(&tmp, dir.join("now"));
        }
        tracing::info!("guards: frame gd-{name} asked for");
    }
}

/// # Safety
/// As `call`.
unsafe fn exists(image: usize, e: [u64; 2]) -> bool {
    // SAFETY: by contract.
    e != [0; 2] && yes(unsafe { call(image + DOES_EXIST, &[e[0], e[1]]) })
}

/// # Safety
/// As `call`.
unsafe fn coords(image: usize, e: [u64; 2]) -> [f32; 3] {
    // SAFETY: by contract.
    unplace(&unsafe { call(image + GET_COORDS, &[e[0], e[1], 1]) })
}

/// The vehicle the ped is in, if any.
///
/// # Safety
/// As `call`.
unsafe fn vehicle_of(image: usize, ped: [u64; 2]) -> Option<[u64; 2]> {
    // SAFETY: by contract.
    unsafe {
        if !yes(call(image + IN_ANY_VEHICLE, &[ped[0], ped[1], 0, 0, 0])) {
            return None;
        }
        let v = call(image + VEHICLE_USING, &[ped[0], ped[1], 0]);
        Some([v[0], v[1]]).filter(|v| *v != [0; 2])
    }
}

/// Deleted at once (the calling script takes him first).
///
/// # Safety
/// As `call`, on the maker thread.
unsafe fn delete(image: usize, ped: [u64; 2]) {
    // SAFETY: by contract; the native writes 16 bytes at the handle's address.
    unsafe {
        call(image + MISSION_ENTITY, &[ped[0], ped[1], 1, 1]);
        let mut h = ped;
        call(image + DELETE_PED, &[h.as_mut_ptr() as u64]);
    }
}

/// Handed to the game, which removes him when he is out of sight.
///
/// # Safety
/// As `call`.
pub(super) unsafe fn let_go(image: usize, ped: [u64; 2]) {
    // SAFETY: by contract; the native writes 16 bytes at the handle's address.
    unsafe {
        let mut h = ped;
        call(image + NO_LONGER_NEEDED, &[h.as_mut_ptr() as u64]);
    }
}

/// Returning a former employee to ambient AI can restore a hostile
/// faction right beside the player. Keep him friendly until removal.
///
/// # Safety
/// Call on the maker thread, for a live guard created by this slot.
unsafe fn retire(image: usize, me: [u64; 2], ped: [u64; 2], link: bool) -> bool {
    unsafe {
        call(image + REMOVE_FROM_GROUP, &ped);
        if link {
            call(image + FOLLOWER_UNLINK, &[me[0], me[1], ped[0], ped[1], 1, 1]);
        }
        delete(image, ped);
        !exists(image, ped)
    }
}

/// The model for tier `t`: the switch's, else the first of the tier's list
/// the title has as a ped (checked once).
///
/// # Safety
/// As `call`.
unsafe fn model_of(image: usize, s: &mut State, t: usize) -> Option<u64> {
    if let Some((_, key)) = &s.models[t] {
        return Some(*key);
    }
    if let Some((_, key)) = &s.chosen[t] {
        return Some(*key);
    }
    for name in TIERS[t].models {
        let key = mm3(name);
        if DUDS.lock().unwrap_or_else(|e| e.into_inner()).contains(&key) {
            continue;
        }
        // SAFETY: by contract.
        let (have, ped) = unsafe { (yes(call(image + IS_MODEL_IN_CDIMAGE, &[key])), yes(call(image + IS_MODEL_A_PED, &[key]))) };
        tracing::info!("guards: model {name} ({key:#018x}) for the {}: in the image {have}, a ped {ped}", TIERS[t].one);
        if have && ped {
            s.chosen[t] = Some(((*name).to_owned(), key));
            return Some(key);
        }
    }
    tracing::warn!("guards: no model of the {} list is in the title", TIERS[t].one);
    None
}

/// A place for a guard to appear near the player: behind him (slot to the
/// side), else in front, left or right; clear of walls by a ray at chest
/// height from him.
///
/// # Safety
/// As `call`.
/// An entity's heading in degrees (0 north, 90 west). GET_ENTITY_HEADING
/// answers radians in this title (shoprooms.rs: the ib markers read 1.6, 3.9,
/// 5.2; run 740: staff asked 270 read 4.71); read as degrees before, every
/// guard's place and heading were taken as if he faced north.
///
/// # Safety
/// As `call`.
unsafe fn heading_deg(image: usize, e: [u64; 2]) -> f32 {
    // SAFETY: by contract.
    unsafe { heading_rad(image, e) }.to_degrees().rem_euclid(360.0)
}

/// On the maker thread, with a verified live vehicle or ped.
pub(super) unsafe fn heading_rad(image: usize, e: [u64; 2]) -> f32 {
    if image + GET_HEADING == 0 { return 0.0; }
    let yaw = f32::from_bits(unsafe { call(image + GET_HEADING, &e) }[0] as u32);
    if yaw.is_finite() { yaw } else { 0.0 }
}

/// A place on foot ground some way off that he does not see now: behind the
/// camera, or with something in between.
///
/// # Safety
/// As `call`.
pub(super) unsafe fn out_of_sight(image: usize, pos: [f32; 3], slot: usize) -> Option<[f32; 3]> {
    if image + SAFE_COORD == 0 || image + CAMERA_ROT == 0 {
        return None;
    }
    // SAFETY: by contract, throughout; the out block is ours.
    unsafe {
        let yaw = unplace(&call(image + CAMERA_ROT, &[2]))[2];
        if !yaw.is_finite() {
            return None;
        }
        // (Radians here, degrees in some builds.)
        let yaw = if yaw.abs() > std::f32::consts::TAU + 0.01 { yaw.to_radians() } else { yaw };
        #[repr(align(16))]
        struct Spot([u64; 4]);
        let mut count = [0u32; 2];
        for (far, turn) in tries_round(slot) {
            let a = yaw + turn.to_radians();
            let (x, y) = (pos[0] - a.sin() * far, pos[1] + a.cos() * far);
            let ask = place([x, y, pos[2]]);
            // On a pavement, then on any ground he can walk on (asked for a
            // pavement alone it never answered: 2026-12-23), then the bare
            // ground there, dry and with room to stand.
            let mut found = None;
            for (pavement, flags) in [(1u64, 0u64), (0, 0), (0, 16)] {
                let mut out = Spot([0; 4]);
                if call(image + SAFE_COORD, &[ask[0], ask[1], pavement, out.0.as_mut_ptr() as u64, flags])[0] & 0xff != 0 {
                    let at = unplace(&out.0[..2]);
                    if at.iter().all(|v| v.is_finite()) && (24.0..110.0).contains(&dist(at, pos)) && (at[2] - pos[2]).abs() <= 9.0 {
                        found = Some(at);
                        break;
                    }
                }
            }
            count[usize::from(found.is_none())] += 1;
            let Some(at) = found.or_else(|| {
                let floor = ray(image, [x, y, pos[2] + 5.0], [x, y, pos[2] - 7.0], 1)?.1[2];
                let room = ray(image, [x, y, floor + 0.3], [x, y, floor + 2.3], 1).is_none();
                (room && floor > 0.7).then_some([x, y, floor])
            }) else {
                continue;
            };
            let hidden = ray(image, [pos[0], pos[1], pos[2] + 0.8], [at[0], at[1], at[2] + 1.0], 1).is_some();
            let ground = ray(image, [at[0], at[1], at[2] + 1.0], [at[0], at[1], at[2] - 2.0], 1).is_some();
            if ground && (hidden || behind(yaw, pos, at)) {
                tracing::info!("guards: a place out of sight, {:.0} m off (hidden {hidden}; walkable places {}, without {})", dist(at, pos), count[0], count[1]);
                return Some([at[0], at[1], at[2] + 1.0]);
            }
        }
        tracing::info!("guards: nowhere out of sight (walkable places {}, without {}; camera {yaw:.2})", count[0], count[1]);
        None
    }
}

/// Distances and turns from the camera's own way, straight behind first.
fn tries_round(slot: usize) -> impl Iterator<Item = (f32, f32)> {
    let first = [0.0, 25.0, -25.0, 45.0, -45.0, 12.0, -12.0][slot % 7];
    // (Near first: 53 m off a Watchman was a minute on foot, 2026-12-23.)
    [30.0f32, 38.0, 46.0, 60.0].into_iter().flat_map(move |far| [first, -first, 35.0, -35.0, 60.0, -60.0, 100.0, -100.0].map(|t| (far, 180.0 + t)))
}

/// Whether `at` is well outside what a camera turned to `yaw` shows.
fn behind(yaw: f32, pos: [f32; 3], at: [f32; 3]) -> bool {
    let (dx, dy) = (at[0] - pos[0], at[1] - pos[1]);
    let d = dx.hypot(dy).max(0.1);
    (dx * -yaw.sin() + dy * yaw.cos()) / d < 0.2
}

unsafe fn spot_near(image: usize, me: [u64; 2], pos: [f32; 3], slot: usize) -> ([f32; 3], f32) {
    // SAFETY: by contract.
    let h = unsafe { heading_deg(image, me) };
    let a = h.to_radians();
    let (fw, rt) = ([-a.sin(), a.cos()], [a.cos(), a.sin()]);
    let side = slot as f32 - 1.0;
    let tries = [(-2.6, side * 1.3), (2.6, side * 1.3), (side * 0.8, -2.4), (side * 0.8, 2.4)];
    for (ahead, right) in tries {
        let at = [pos[0] + fw[0] * ahead + rt[0] * right, pos[1] + fw[1] * ahead + rt[1] * right, pos[2]];
        // Clear of walls, and with ground under it within 2 m (run 731: on the
        // Dalton jetty the contractor was made beside it, over the water, and
        // died there).
        // SAFETY: by contract.
        let clear = unsafe { ray(image, [pos[0], pos[1], pos[2] + 0.3], [at[0], at[1], at[2] + 0.3], 1) }.is_none();
        // SAFETY: by contract.
        let ground = unsafe { ray(image, [at[0], at[1], at[2] + 1.0], [at[0], at[1], at[2] - 2.0], 1) }.is_some();
        if clear && ground {
            return (at, h);
        }
    }
    // Nowhere clear with ground: right behind him, where he stands.
    ([pos[0] - fw[0] * 0.8, pos[1] - fw[1] * 0.8, pos[2]], h)
}

/// The player's group, made (with him as its leader) if he has none.
///
/// # Safety
/// As `call`.
unsafe fn player_group(image: usize, me: [u64; 2], s: &mut State) -> [u64; 2] {
    // SAFETY: by contract, throughout.
    unsafe {
        let r = call(image + GROUP_OF, &[me[0], me[1]]);
        let mut g = [r[0], r[1]];
        if g == [0; 2] || !yes(call(image + GROUP_EXISTS, &[g[0], g[1]])) {
            // (After he died the game would not have him lead one: a new group
            // was made three times a second, 2026-12-23. Not again so soon.)
            if s.group_made.is_some_and(|t| t.elapsed() < Duration::from_secs(20)) {
                return s.group;
            }
            s.group_made = Some(Instant::now());
            let r = call(image + CREATE_GROUP, &[]);
            g = [r[0], r[1]];
            call(image + SET_LEADER, &[me[0], me[1], g[0], g[1], 1]);
            tracing::info!("guards: the player had no group; group {g:x?} made with him as leader");
        }
        if !s.groups_ranged.contains(&g) {
            s.groups_ranged.push(g);
            call(image + SEPARATION, &[g[0], g[1], f(300.0)]);
            call(image + GROUP_FOLLOW, &[g[0], g[1], 1]);
            tracing::info!("guards: the player's group {g:x?}: separation range 300 m, group follow on");
        }
        s.group = g;
        g
    }
}

/// The guard joins the player's group (and, per the recipe, his buddy
/// links); whether the game counts him a member now.
///
/// # Safety
/// As `call`, on the maker thread.
unsafe fn join(image: usize, me: [u64; 2], ped: [u64; 2], s: &mut State) -> bool {
    // SAFETY: by contract, throughout.
    unsafe {
        let g = player_group(image, me, s);
        let p = ped;
        call(image + SET_MEMBER, &[p[0], p[1], g[0], g[1]]);
        call(image + TELEPORT_TO_LEADER, &[p[0], p[1], g[0], g[1], 1]);
        if s.has("link") {
            call(image + FOLLOWER_LINK, &[me[0], me[1], p[0], p[1], 1, 0]);
        }
        if s.has("buddyadd") {
            call(image + BUDDY_ADD, &[me[0], me[1], p[0], p[1]]);
        }
        yes(call(image + IS_MEMBER, &[p[0], p[1], g[0], g[1], 0]))
    }
}

/// A permanent walking fallback for guards outside the group, or a short
/// jog back into formation for a member whose normal follow has stalled.
///
/// # Safety
/// As `call`.
unsafe fn follow_task(image: usize, me: [u64; 2], ped: [u64; 2], slot: usize, regroup: bool) {
    let off = place([slot as f32 - 1.0, -2.5, 0.0]);
    let (speed, timeout, persist) = if regroup { (3.0, 2 * REGROUP_MS, 0) } else { (2.0, u32::MAX, 1) };
    // SAFETY: by contract.
    unsafe { call(image + FOLLOW_OFFSET, &[ped[0], ped[1], me[0], me[1], off[0], off[1], f(speed), u64::from(timeout), f(1.5), 0, 0, persist, 0, 1]) };
}

/// Weapons: the tier's loadout `n` (the last one if past the list) given; the
/// best weapon read at once (it reads 0 until the loadout lands: run 700).
/// Nothing is drawn here: a guard's weapon stays stowed until a fight.
///
/// # Safety
/// As `call`.
unsafe fn arm(image: usize, ped: [u64; 2], t: usize, n: usize) -> u32 {
    let list = loadouts_of(t);
    let lo = list[n.min(list.len() - 1)];
    // SAFETY: by contract, throughout.
    unsafe {
        call(image + GIVE_LOADOUT, &[ped[0], ped[1], u64::from(lo), u64::from(LOADOUT_STAGE)]);
        let w = call(image + BEST_WEAPON, &[ped[0], ped[1], 0, 1])[0] as u32;
        tracing::info!("guards: the {} given loadout {lo:08x}: best weapon {w:08x}", TIERS[t].one);
        w
    }
}

/// Give a stationary employee the existing Security detail role without
/// enrolling them in the player's following group or payroll.
///
/// # Safety
/// On the maker thread, for a newly created member of our staff.
pub(super) unsafe fn posted_security(image: usize, ped: [u64; 2]) {
    unsafe { post_tier(image, ped, 1) }
}

/// Use the matching existing staff tier for a stationary or patrolling employee.
/// Called by the maker thread with a validated member of our own staff.
pub(super) unsafe fn post_tier(image: usize, ped: [u64; 2], tier: usize) {
    unsafe {
        make_ally(image, ped);
        arm(image, ped, tier, 0);
    }
}

/// Assign only a newly created employee. Emergency drivers should share
/// the team's allegiance without inheriting its combat task or leaving the cab.
pub(super) unsafe fn make_ally(image: usize, ped: [u64; 2]) {
    unsafe { call(image + SET_REL, &[ped[0], ped[1], u64::from(REL_PLAYER_ALLY)]); }
}

/// What the guard holds, for the log: hash, armed, the weapon's kind.
///
/// # Safety
/// As `call`.
unsafe fn weapon_text(image: usize, ped: [u64; 2]) -> (u32, String) {
    // SAFETY: by contract, throughout.
    unsafe {
        let w = call(image + HELD_WEAPON, &[ped[0], ped[1]])[0] as u32;
        let armed = yes(call(image + IS_ARMED, &[ped[0], ped[1], 6]));
        let kind = if w == 0 {
            "none"
        } else if yes(call(image + IS_PISTOL, &[u64::from(w)])) {
            "pistol"
        } else if yes(call(image + IS_RIFLE, &[u64::from(w)])) {
            "rifle"
        } else if yes(call(image + IS_SHOTGUN, &[u64::from(w)])) {
            "shotgun"
        } else {
            "other (an SMG has no check of its own)"
        };
        (w, format!("held {w:08x} ({kind}), armed {armed}"))
    }
}

/// A made guard's set-up: relationship, combat, wanted level, buddy tags,
/// health, armour, weapons, then follow or wait.
///
/// # Safety
/// As `call`, on the maker thread.
unsafe fn configure(image: usize, me: [u64; 2], s: &mut State, i: usize, now: u64) {
    let b = s.bodies[i];
    let (p, t) = (b.ped, b.tier);
    let tier = &TIERS[t];
    // SAFETY: by contract, throughout.
    unsafe {
        call(image + MISSION_ENTITY, &[p[0], p[1], 1, 1]);
        call(image + SET_REL, &[p[0], p[1], u64::from(REL_PLAYER_ALLY)]);
        call(image + BLOCK_EVENTS, &[p[0], p[1], 0]);
        call(image + FLEE_ATTRIBUTES, &[p[0], p[1], 0, 0]);
        for (a, on) in [(CA_ALWAYS_FIGHT, 1), (CA_DISABLE_FLEE, 1), (CA_ALWAYS_FLEE, 0), (CA_FLEE_IN_VEHICLE, 0), (CA_USE_COVER, 1), (CA_LEAVE_VEHICLES, 1), (CA_EQUIP_BEST, 1), (CA_DRIVEBYS, 1)] {
            call(image + COMBAT_ATTR, &[p[0], p[1], a, on]);
        }
        call(image + COMBAT_ABILITY, &[p[0], p[1], tier.ability]);
        call(image + ACCURACY, &[p[0], p[1], tier.accuracy]);
        // Left at the title's own they aimed and hardly fired (the owner,
        // 2026-12-24).
        if image + SHOOT_RATE != 0 {
            call(image + SHOOT_RATE, &[p[0], p[1], 1000]);
        }
        if image + COMBAT_RANGE != 0 && image + COMBAT_MOVEMENT != 0 {
            call(image + COMBAT_RANGE, &[p[0], p[1], 2]);
            call(image + COMBAT_MOVEMENT, &[p[0], p[1], 2]);
        }
        call(image + CONFIG_FLAG, &[p[0], p[1], PCF_NO_WANTED, 1]);
        call(image + CONFIG_FLAG, &[p[0], p[1], PCF_NEVER_LEAVES_GROUP, 1]);
        call(image + CONFIG_FLAG, &[p[0], p[1], PCF_NO_BLAST_REACTION, 1]);
        if switch("LARP_GUARDS_WITNESS").as_deref() != Some("0") {
            call(image + SUPPRESS_WITNESSES, &[p[0], p[1], 1]);
            call(image + SUPPRESS_REPORTS, &[p[0], p[1], 1]);
        }
        if switch("LARP_GUARDS_CRIMES").as_deref() != Some("0") {
            call(image + ALL_IGNORE_CRIMES, &[p[0], p[1], 1]);
            call(image + CONFIG_FLAG, &[p[0], p[1], PCF_CANT_WITNESS_CRIMES, 1]);
        }
        if !s.has("nobuddy") {
            call(image + BEHAVIOR_TAG, &[p[0], p[1], u64::from(TAG_ON_MISSION)]);
            call(image + BUDDY_MODE, &[p[0], p[1], 1]);
        }
        if !s.has("noarmed") {
            call(image + BEHAVIOR_TAG, &[p[0], p[1], u64::from(TAG_FORCE_ARMED)]);
        }
        let base = call(image + GET_MAX_HEALTH, &[p[0], p[1], 0])[0] as i32;
        let own = ((base.max(100) as f32) * tier.health).round() as i32;
        // A friend is never killed: he has far more than his own, and is out
        // cold once he has lost what is his.
        let most = if tier.friend { own * SPARE } else { own };
        s.bodies[i].floor = if tier.friend { most - own } else { 0 };
        call(image + SET_MAX_HEALTH, &[p[0], p[1], most as u64]);
        call(image + SET_HEALTH, &[p[0], p[1], most as u64, 0, 0, 0, 0]);
        let health = call(image + GET_HEALTH, &[p[0], p[1]])[0] as i32;
        let mut armour = Vec::new();
        for zone in 0..6u64 {
            let before = f32::from_bits(call(image + ARMOUR_GET, &[p[0], p[1], zone])[0] as u32);
            let answer = if tier.armour > 0.0 { Some(call(image + ARMOUR_SET, &[p[0], p[1], f(tier.armour), zone, 0])[0]) } else { None };
            let after = f32::from_bits(call(image + ARMOUR_GET, &[p[0], p[1], zone])[0] as u32);
            armour.push(match answer {
                Some(r) => format!("{before:.0}->{after:.0} (set answered {r:#x})"),
                None => format!("{before:.0}->{after:.0}"),
            });
        }
        let mut w = arm(image, p, t, 0);
        if tier.friend {
            w = arm(image, p, t, 1);
        }
        if image + INFINITE_AMMO != 0 {
            call(image + INFINITE_AMMO, &[p[0], p[1], 1]);
        }
        let rel = call(image + GET_REL, &[me[0], me[1]])[0] as u32;
        tracing::info!(
            "guards: guard {} ({}) set up: health {base} -> {most} (reads {health}), armour by zone {}, weapon {w:08x}; the player's relationship group {rel:08x}",
            i + 1,
            tier.name,
            armour.join(" ")
        );
        let b = &mut s.bodies[i];
        b.arm_at = now + 2500;
        b.armed_tries = 1;
        b.member = false;
        b.joins_failed = 0;
        b.follow_task = false;
        b.group_check_at = 0;
        b.told_wait = false;
        b.shot_at = if s.shots { now + 2500 } else { 0 };
    }
}

/// On the maker thread, with the world begun (shoprooms' step).
///
/// # Safety
/// As `call`, on the rooms' maker thread.
pub(super) unsafe fn maker_tick(image: usize, me: [u64; 2], rooms: &mut Rooms, now: u64, world: u64) {
    let Some(maker) = rooms.maker else { return };
    let Ok(mut g) = STATE.try_lock() else { return };
    let s = g.get_or_insert_with(State::new);
    // SAFETY: by contract, throughout.
    unsafe {
        poll(image, me, s, maker.thread, now);
        if now < s.step_at {
            return;
        }
        s.step_at = now + 250;
        let pos = coords(image, me);
        // A load: every old body goes (the new ones are made near him).
        if s.reload {
            s.reload = false;
            for b in s.bodies.iter_mut() {
                if b.here == Here::Yes && exists(image, b.ped) {
                    delete(image, b.ped);
                    tracing::info!("guards: a guard of the state before the load deleted");
                }
                let retry = b.retry_at;
                *b = Body::none();
                b.retry_at = retry;
            }
        }
        // Bodies of another maker thread (it ended): this one takes them.
        for b in s.bodies.iter_mut().filter(|b| b.here == Here::Yes && b.thread != maker.thread) {
            call(image + MISSION_ENTITY, &[b.ped[0], b.ped[1], 1, 1]);
            tracing::info!("guards: a guard of thread {:#x} taken over by thread {:#x}", b.thread, maker.thread);
            b.thread = maker.thread;
        }
        let away = away_now(image, me, s, now);
        let player_ok = !yes(call(image + DEAD_OR_DYING, &[me[0], me[1], 1])) && !yes(call(image + FADED_OUT, &[])) && !yes(call(image + SWITCHING, &[]));
        let place = off_place(image, me, pos);
        if OFF_PLACE.swap(place, std::sync::atomic::Ordering::Relaxed) != place && place != 0 {
            tracing::info!("guards: the player is in {}: the guards wait there", ["", "a home", "his yacht", "the cruise ship", "a business's room"][usize::from(place)]);
        }
        let in_home = place != 0;
        s.away = away.is_some();
        // A jump of more than 50 m since the last tick (going ashore, a
        // teleport): 6 s for the place to stream in before guards are made
        // there (run 731: made 8.6 s into a 5 km jump they stood T-posed a
        // metre off the unloaded ground).
        let settled = {
            static LAST: std::sync::Mutex<([f32; 3], u64)> = std::sync::Mutex::new(([0.0; 3], 0));
            let mut l = LAST.lock().unwrap_or_else(|e| e.into_inner());
            if dist(l.0, pos) > 50.0 {
                l.1 = now + 6000;
            }
            l.0 = pos;
            now >= l.1
        };
        SETTLED.store(settled, std::sync::atomic::Ordering::Relaxed);
        let ok = crate::modsave::ready() && world >= 10_000 && player_ok && !in_home && away.is_none();
        let my_car = vehicle_of(image, me);
        held_back(s, now, [(!crate::modsave::ready(), "the save is not read yet"), (world < 10_000, "the world just started"), (!player_ok, "the player is dead, faded out or switching"), (in_home, "he is indoors or at sea"), (away.is_some(), away.unwrap_or("")), (!settled, "he just jumped to a new place"), (my_car.is_some_and(|v| !free_seat(image, v)), "his vehicle has no free seat")]);
        EPOCH.store(crate::shopclock::epoch(image), std::sync::atomic::Ordering::Relaxed);
        for i in 0..CAP {
            slot_step(image, me, pos, my_car, s, i, maker, ok, now);
        }
        assist(image, me, pos, s, now);
        tests(image, me, pos, rooms, s, maker, now);
        if s.log_every != 0 && now >= s.log_at {
            s.log_at = now + s.log_every;
            log_line(image, me, pos, my_car, s, ok, in_home, away);
        }
    }
}

/// Requests out: their end (status 5, 6 or 7 at +0x12, the entity at +0x28),
/// unpinned on this thread.
///
/// # Safety
/// As `call`, on the maker thread.
unsafe fn poll(image: usize, me: [u64; 2], s: &mut State, thread: u32, now: u64) {
    // SAFETY: by contract, throughout.
    unsafe {
        for i in 0..CAP {
            let b = s.bodies[i];
            if b.here != Here::Making {
                continue;
            }
            if b.thread != thread {
                // Pinned on a thread that ended: given up (its pin stays).
                if now > b.since + 30_000 {
                    s.bodies[i].here = Here::No;
                }
                continue;
            }
            let Some(blk) = read(b.task, 0x40) else { continue };
            let status = blk.get(0x12).copied().unwrap_or(0);
            if !(status == 5 || status == 6 || status == 7 || now > b.since + 30_000) {
                continue;
            }
            let entity = [u64_at(&blk, 0x28), u64_at(&blk, 0x30)];
            let unpin: extern "win64" fn(*mut u64) = std::mem::transmute(image + TASK_UNPIN);
            let mut h = b.holder;
            unpin(h.as_mut_ptr());
            if exists(image, entity) {
                let at = coords(image, entity);
                s.bodies[i].ped = entity;
                s.bodies[i].here = Here::Yes;
                s.bodies[i].since = now;
                s.bodies[i].fails = 0;
                tracing::info!("guards: guard {} ({}) made after {} ms at ({:.2} {:.2} {:.2}); script entity table {:?}", i + 1, TIERS[b.tier].name, now - b.since, at[0], at[1], at[2], script_pool(image));
                if i == CAL && s.hired[i] == Some(b.tier) {
                    let (outfit, dressed) = crate::shophome::wardrobe::outfit_of(image, entity);
                    let stays = s.cal.takes(outfit, dressed);
                    tracing::info!("guards: Cal wears outfit {outfit:08x}, dressed {dressed:?}: {} {:?}", if stays { "stays" } else { "made again" }, s.cal);
                    if !stays {
                        delete(image, entity);
                        s.bodies[i] = Body { retry_at: now, wait_at: b.wait_at, told_wait: b.told_wait, ..Body::none() };
                        continue;
                    }
                }
                if s.hired[i] == Some(b.tier) {
                    configure(image, me, s, i, now);
                } else {
                    // Dismissed while he was being made.
                    delete(image, entity);
                    s.bodies[i] = Body::none();
                }
            } else {
                s.bodies[i].here = Here::No;
                s.bodies[i].fails += 1;
                s.bodies[i].retry_at = now + 5000 * u64::from(s.bodies[i].fails.min(12));
                tracing::warn!("guards: guard {} not made: status {status} after {} ms (try {})", i + 1, now - b.since, s.bodies[i].fails);
            }
        }
    }
}

/// Logs, once for each reason, why a hired guard is not in the world yet
/// (2026-12-23: a Watchman came 41 s after he was hired, and no line said why).
fn held_back(s: &mut State, now: u64, why: [(bool, &'static str); 7]) {
    static LAST: std::sync::Mutex<&'static str> = std::sync::Mutex::new("");
    // (One told to wait somewhere else is where he should be.)
    let due: Vec<usize> = (0..CAP).filter(|&i| s.hired[i].is_some() && s.bodies[i].here == Here::No && !(s.waits(i) && s.bodies[i].wait_at.is_some())).collect();
    let missing = !due.is_empty();
    let retry = due.iter().any(|&i| now < s.bodies[i].retry_at);
    let reason = match why.iter().find(|w| w.0) {
        _ if !missing => "",
        Some(w) => w.1,
        None if retry => "a new try is due shortly",
        None => "nothing",
    };
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if *last != reason {
        *last = reason;
        if missing {
            tracing::info!("guards: a hired guard is not here yet; holding him back: {reason}");
        }
        if reason == "his vehicle has no free seat" {
            s.say("No free seat. Your guard comes when you get out.".to_owned());
        }
    }
}

/// Whether a passenger seat of vehicle `v` is free.
///
/// # Safety
/// As `call`, with a live vehicle.
unsafe fn free_seat(image: usize, v: [u64; 2]) -> bool {
    // SAFETY: by contract.
    unsafe {
        let seats = (call(image + PASSENGERS, &[v[0], v[1]])[0] as i32).clamp(0, 15);
        (0..seats).any(|k| yes(call(image + SEAT_FREE, &[v[0], v[1], k as u64])))
    }
}

/// Why the guards keep away now, if they do: a cutscene, a person in the
/// player's group who is not a guard (a mission companion), or the title's
/// own objective showing (each latched: a mission's objective shows only now
/// and then).
///
/// # Safety
/// As `call`.
unsafe fn away_now(image: usize, me: [u64; 2], s: &mut State, now: u64) -> Option<&'static str> {
    if !s.away_check {
        return None;
    }
    // SAFETY: by contract, throughout.
    unsafe {
        if yes(call(image + CUTSCENE, &[])) {
            s.away_until = now + 15_000;
            s.away_why = "a cutscene";
        }
        if s.group != [0; 2] && yes(call(image + GROUP_EXISTS, &[s.group[0], s.group[1]])) {
            let (mut leader, mut count) = ([0u64; 1], [0u64; 1]);
            call(image + GROUP_SIZE, &[s.group[0], s.group[1], leader.as_mut_ptr() as u64, count.as_mut_ptr() as u64]);
            let ours: Vec<[u64; 2]> = s.bodies.iter().filter(|b| b.here == Here::Yes).map(|b| b.ped).collect();
            let members = (count[0] as u32).min(19);
            // Each member by index: one that exists and is neither the player
            // nor a guard is someone else's companion.
            let other = (0..members).map(|k| call(image + GROUP_MEMBER, &[s.group[0], s.group[1], u64::from(k)])).map(|r| [r[0], r[1]]).find(|m| *m != [0; 2] && *m != me && !ours.contains(m) && exists(image, *m));
            if let Some(m) = other {
                if s.away_why != "a companion in his group" || now >= s.away_until {
                    tracing::info!("guards: the player's group has {members} members (leader {}), {m:x?} not a guard: a mission's companion", leader[0] as u32);
                }
                s.away_until = now + 30_000;
                s.away_why = "a companion in his group";
            }
        }
        if crate::shophud::title_objective_shows(image) {
            if now >= s.away_until {
                tracing::info!("guards: the title shows an objective of its own: a mission");
            }
            s.away_until = now + 90_000;
            s.away_why = "the title's objective";
        }
        (now < s.away_until).then_some(s.away_why)
    }
}

/// One slot: made, kept, taken away.
///
/// # Safety
/// As `call`, on the maker thread.
#[allow(clippy::too_many_arguments)]
unsafe fn slot_step(image: usize, me: [u64; 2], pos: [f32; 3], my_car: Option<[u64; 2]>, s: &mut State, i: usize, maker: super::Maker, ok: bool, now: u64) {
    // SAFETY: by contract, throughout.
    unsafe {
        let b = s.bodies[i];
        // A slot can be hired again between the phone event and this
        // callback. Retire the old body before spawning a replacement.
        if b.here == Here::Yes && s.hired[i] != Some(b.tier) {
            if exists(image, b.ped) {
                if yes(call(image + DEAD_OR_DYING, &[b.ped[0], b.ped[1], 1])) {
                    let_go(image, b.ped);
                } else if !retire(image, me, b.ped, s.has("link")) {
                    // Keep ownership and retry on the next maker step.
                    return;
                }
            }
            tracing::info!("guards: guard {} removed from the world", i + 1);
            s.bodies[i] = Body::none();
            return;
        }
        match (s.hired[i], b.here) {
            (_, Here::Making) | (None, _) => {}
            (Some(t), Here::No) => {
                if !ok || now < b.retry_at {
                    return;
                }
                if let Some(v) = my_car {
                    if !free_seat(image, v) {
                        return;
                    }
                }
                if !SETTLED.load(std::sync::atomic::Ordering::Relaxed) {
                    return;
                }
                // Wait mode: made again at his waiting place, once the
                // player is near it; else near the player.
                let mut comes = false;
                let (at, heading) = match b.wait_at.filter(|_| s.waits(i)) {
                    Some(w) if dist(w, pos) < 150.0 => (w, 0.0),
                    Some(_) => return,
                    None => match out_of_sight(image, pos, i) {
                        Some(at) => {
                            comes = true;
                            (at, (-(pos[0] - at[0])).atan2(pos[1] - at[1]).to_degrees())
                        }
                        None => spot_near(image, me, pos, i),
                    },
                };
                make(image, s, i, t, at, heading, maker, now);
                if s.bodies[i].here == Here::Making {
                    s.bodies[i].arrives = comes;
                }
            }
            (Some(_), Here::Yes) => {
                if i >= HIRED && ok && exists(image, b.ped) && spared(image, s, i, now) {
                    return;
                }
                if !exists(image, b.ped) {
                    tracing::info!("guards: guard {} is gone from the world (not dead): made again", i + 1);
                    s.bodies[i] = Body { retry_at: now + 2000, wait_at: b.wait_at, ..Body::none() };
                    return;
                }
                if yes(call(image + DEAD_OR_DYING, &[b.ped[0], b.ped[1], 1])) {
                    if i >= HIRED {
                        // (During a mission or a load: he is made again after it.)
                        let_go(image, b.ped);
                        s.bodies[i] = Body { retry_at: now + 1_000, ..Body::none() };
                        return;
                    }
                    let t = s.hired[i].unwrap_or(b.tier);
                    s.hired[i] = None;
                    tracing::info!("guards: guard {} ({}) died; health {}", i + 1, TIERS[t].name, call(image + GET_HEALTH, &[b.ped[0], b.ped[1]])[0] as i32);
                    if s.shots {
                        shot(&format!("dead{}", i + 1));
                    }
                    let_go(image, b.ped);
                    s.bodies[i] = Body::none();
                    if let Some(u) = s.unit {
                        if s.count() == 0 {
                            s.unit = None;
                            s.bare = false;
                            tracing::info!("guards: all of {} are dead: the contract is over", UNITS[u].name);
                            s.say("Your whole unit was killed. The Merryweather contract is over.".to_owned());
                        } else {
                            s.say(format!("Your {} was killed. Merryweather sends another at midnight for {}.", TIERS[t].one, money(i64::from(UNITS[u].fee() / 10))));
                        }
                    }
                    return;
                }
                if !ok {
                    delete(image, b.ped);
                    tracing::info!("guards: guard {} taken away (home, yacht, cruise ship, club, mission, load or the player down)", i + 1);
                    s.bodies[i] = Body { retry_at: now + 1000, wait_at: b.wait_at, ..Body::none() };
                    return;
                }
                if i == CAL && std::mem::take(&mut s.cal.change) {
                    let (outfit, _) = crate::shophome::wardrobe::outfit_of(image, b.ped);
                    s.cal.keeps = 0;
                    s.cal.rolls = 0;
                    if s.cal.not.len() > 8 {
                        s.cal.not.clear();
                    }
                    s.cal.not.push(outfit);
                    tracing::info!("guards: Cal changes his clothes (not {outfit:08x})");
                    delete(image, b.ped);
                    s.bodies[i] = Body { retry_at: now, wait_at: b.wait_at, told_wait: b.told_wait, ..Body::none() };
                    return;
                }
                behave(image, me, pos, my_car, s, i, now);
            }
        }
    }
}

/// Mandy and Cal do not die: out cold for a while, then on their feet and
/// with him again. True while that is all there is to do with them.
///
/// # Safety
/// As `call`, on the maker thread, for a body that exists.
unsafe fn spared(image: usize, s: &mut State, i: usize, now: u64) -> bool {
    let b = s.bodies[i];
    let p = b.ped;
    // SAFETY: by contract, throughout.
    unsafe {
        let dead = yes(call(image + DEAD_OR_DYING, &[p[0], p[1], 1]));
        let health = call(image + GET_HEALTH, &[p[0], p[1]])[0] as i32;
        if b.down_until == 0 {
            if b.up_check != 0 && now >= b.up_check {
                s.bodies[i].up_check = 0;
                if yes(call(image + IS_RAGDOLL, &[p[0], p[1]])) {
                    tracing::info!("guards: {} did not get up: made again", TIERS[b.tier].name);
                    delete(image, p);
                    s.bodies[i] = Body { retry_at: now, wait_at: b.wait_at, ..Body::none() };
                    return true;
                }
            }
            if !dead && (b.floor == 0 || health >= b.floor) {
                return false;
            }
            let rides = vehicle_of(image, p).is_some();
            tracing::info!("guards: {} is down (health {health} of {}, dead {dead}, in a car {rides})", TIERS[b.tier].name, b.floor);
            if !dead {
                call(image + INVINCIBLE, &[p[0], p[1], 1]);
                if !rides && image + KNOCK_OUT != 0 {
                    call(image + BLOCK_EVENTS, &[p[0], p[1], 1]);
                    call(image + KNOCK_OUT, &[p[0], p[1], DOWN_MS, 0]);
                    call(image + KNOCK_TIME, &[p[0], p[1], DOWN_MS]);
                }
            }
            s.bodies[i].down_until = now + DOWN_MS;
            chat::down(i - HIRED);
            s.say(format!("{} is down. Give it a moment.", chat::name(i - HIRED)));
            return true;
        }
        if now < b.down_until {
            return true;
        }
        if dead {
            // The body as it lies does not wake: another, beside him.
            delete(image, p);
            s.bodies[i] = Body { retry_at: now, wait_at: b.wait_at, ..Body::none() };
        } else {
            let most = call(image + GET_MAX_HEALTH, &[p[0], p[1], 0])[0];
            call(image + WAKE, &[p[0], p[1]]);
            call(image + CLEAR_TASKS, &[p[0], p[1], 1, 0]);
            call(image + SET_HEALTH, &[p[0], p[1], most, 0, 0, 0, 0]);
            call(image + BLOCK_EVENTS, &[p[0], p[1], 0]);
            call(image + INVINCIBLE, &[p[0], p[1], 0]);
            let bm = &mut s.bodies[i];
            (bm.down_until, bm.up_check) = (0, now + 6_000);
            (bm.member, bm.joins_failed, bm.group_check_at, bm.told_wait) = (false, 0, 0, false);
        }
        tracing::info!("guards: {} is back up (body anew: {dead})", TIERS[b.tier].name);
        s.say(format!("{} is back up.", chat::name(i - HIRED)));
        true
    }
}

/// Asks the title for guard `i`'s body (the table guard first).
///
/// # Safety
/// As `call`, on the maker thread.
#[allow(clippy::too_many_arguments)]
unsafe fn make(image: usize, s: &mut State, i: usize, t: usize, at: [f32; 3], heading: f32, maker: super::Maker, now: u64) {
    let pending = s.bodies.iter().filter(|b| b.here == Here::Making).count() as i32;
    if let Some((in_use, cap)) = script_pool(image) {
        if switch("LARP_ROOMS_GUARD").as_deref() != Some("0") && in_use + pending + 1 > cap as i32 - RESERVE_FOR_GAME {
            if !s.guard_refusing {
                tracing::warn!("guards: the script entity table has {in_use} of {cap} in use and {pending} of ours out; guard {} waits (the game keeps {RESERVE_FOR_GAME} free)", i + 1);
            }
            s.guard_refusing = true;
            s.bodies[i].retry_at = now + 2000;
            return;
        }
    }
    s.guard_refusing = false;
    // SAFETY: by contract, throughout.
    unsafe {
        let Some(model) = model_of(image, s, t) else {
            s.bodies[i].retry_at = now + 60_000;
            return;
        };
        let Some(token) = token_of(maker.native, PED_TASK) else {
            tracing::warn!("guards: no Task<Ped> type in the Native module");
            s.bodies[i].retry_at = now + 10_000;
            return;
        };
        let q = place(at);
        let cells = [model, q[0], q[1], f(heading.to_radians()), 0, 1, 0, 0, 0, 1, 0, 0, u64::from(token)];
        let mut holder = [0u64; 4];
        let task = with_program(image, maker.native, || {
            let r = call(image + CREATE_PED, &cells);
            let task = r[0] as usize;
            if task != 0 {
                let pin: extern "win64" fn(*mut u64, u64) = std::mem::transmute(image + TASK_PIN);
                pin(holder.as_mut_ptr(), task as u64);
            }
            task
        })
        .unwrap_or(0);
        let header = super::read_u64(task).unwrap_or(0) as usize;
        let typed = (maker.native..maker.native + 0x400_0000).contains(&header);
        if task == 0 || holder[0] as u32 == 0 || !typed {
            tracing::warn!("guards: guard {} not asked: task {task:#x}, pin {:#x}, its type in the Native module {typed}", i + 1, holder[0]);
            s.bodies[i].retry_at = now + 10_000;
            return;
        }
        tracing::info!("guards: guard {} ({}) asked at ({:.2} {:.2} {:.2})", i + 1, TIERS[t].name, at[0], at[1], at[2]);
        let wait_at = s.bodies[i].wait_at;
        s.bodies[i] = Body { here: Here::Making, task, holder, since: now, thread: maker.thread, tier: t, wait_at, ..Body::none() };
    }
}

/// A guard in the world: weapon check, follow or wait, the car, catching up.
///
/// # Safety
/// As `call`, on the maker thread.
unsafe fn behave(image: usize, me: [u64; 2], pos: [f32; 3], my_car: Option<[u64; 2]>, s: &mut State, i: usize, now: u64) {
    // SAFETY: by contract, throughout.
    unsafe {
        let b = s.bodies[i];
        let p = b.ped;
        let at = coords(image, p);
        let d = dist(at, pos);
        s.bodies[i].at = at;
        if b.shot_at != 0 && now >= b.shot_at {
            s.bodies[i].shot_at = 0;
            shot(&format!("ready{}", i + 1));
        }
        // The weapon: still unarmed 2.5 s on, the next loadout.
        // (Run 700: the best weapon reads 0 just after a loadout is given, so
        // it is read here, 2.5 s on. A weapon he has stays stowed while he
        // follows: drawn in a fight, or by LARP_GUARDS_LOOK for a frame; the
        // lead, 2026-12-12. Only when he has none is the next loadout tried.)
        if b.arm_at != 0 && now >= b.arm_at {
            let (w, text) = weapon_text(image, p);
            let best = call(image + BEST_WEAPON, &[p[0], p[1], 0, 1])[0] as u32;
            tracing::info!("guards: guard {} weapon check: {text}, best weapon {best:08x}", i + 1);
            // (Given with the guns it did nothing: they land a moment later, and
            // a shotgun was empty after a minute: 2026-12-23.)
            if best != 0 && image + INFINITE_AMMO != 0 {
                call(image + INFINITE_AMMO, &[p[0], p[1], 1]);
            }
            let tries = loadouts_of(b.tier).len() + 1;
            if w == 0 && best == 0 && b.armed_tries < tries {
                arm(image, p, b.tier, b.armed_tries);
                s.bodies[i].armed_tries += 1;
                s.bodies[i].arm_at = now + 2500;
            } else {
                s.bodies[i].arm_at = 0;
            }
        }
        if s.waits(i) {
            s.bodies[i].regroup = Regroup::NEW;
            if !b.told_wait {
                call(image + REMOVE_FROM_GROUP, &[p[0], p[1]]);
                call(image + CLEAR_TASKS, &[p[0], p[1], 1, 0]);
                call(image + STAND_STILL, &[p[0], p[1], u64::from(u32::MAX)]);
                let pose = switch("LARP_GUARDS_WAIT_POSE").map_or(WAIT_POSE, |n| crate::shop::joaat(n.trim().as_bytes()));
                call(image + SCENARIO_IN_PLACE, &[p[0], p[1], u64::from(pose), 0, 1, 0, u64::from((-1.0f32).to_bits()), 0]);
                let bm = &mut s.bodies[i];
                bm.told_wait = true;
                bm.member = false;
                bm.wait_at = Some(at);
                tracing::info!("guards: guard {} waits at ({:.2} {:.2} {:.2})", i + 1, at[0], at[1], at[2]);
            }
            // Far from his place: taken away, made again there when the
            // player comes back near it.
            if d > 300.0 {
                delete(image, p);
                tracing::info!("guards: guard {} waits off the map ({d:.0} m from the player)", i + 1);
                s.bodies[i] = Body { wait_at: b.wait_at.or(Some(at)), ..Body::none() };
            }
            return;
        }
        if b.told_wait || b.wait_at.is_some() {
            // Told to follow again.
            let bm = &mut s.bodies[i];
            bm.told_wait = false;
            bm.wait_at = None;
            bm.group_check_at = 0;
            call(image + CLEAR_TASKS, &[p[0], p[1], 1, 0]);
        }
        // He does not run from trouble.
        if image + FLEEING != 0 {
            let flees = yes(call(image + FLEEING, &[p[0], p[1]]));
            match s.bodies[i].nerve.step(flees, now) {
                Steady::Stop => {
                    let rides = vehicle_of(image, p).is_some();
                    call(image + BLOCK_EVENTS, &[p[0], p[1], 1]);
                    // (Out of a car his tasks are his seat's: left alone.)
                    if !rides {
                        call(image + CLEAR_TASKS, &[p[0], p[1], 1, 0]);
                        if d > 4.0 && !b.arrives && my_car.is_none() {
                            follow_task(image, me, p, i, true);
                        }
                    }
                    let n = s.bodies[i].nerve;
                    tracing::info!("guards: guard {} ({}) ran from trouble, {d:.0} m off, in a car {rides}: stopped, calm for {} s", i + 1, TIERS[b.tier].name, (n.calm_until - now) / 1000);
                }
                Steady::Release => {
                    call(image + BLOCK_EVENTS, &[p[0], p[1], 0]);
                }
                Steady::Nothing => {}
            }
        }
        // On his way over: he runs to him, or to a seat of his car.
        if b.arrives {
            let rides = my_car.is_some() && vehicle_of(image, p) == my_car;
            // (In his car: near enough to be seen to as the others are, fight or no fight.)
            if d < 9.0 || (my_car.is_some() && d < 28.0) || rides || d > 170.0 || now > b.since + 30_000 {
                tracing::info!("guards: guard {} ({}) is there after {} s, {d:.0} m off", i + 1, TIERS[b.tier].name, (now - b.since) / 1000);
                let bm = &mut s.bodies[i];
                (bm.arrives, bm.group_check_at) = (false, 0);
                call(image + CLEAR_TASKS, &[p[0], p[1], 0, 0]);
            } else {
                if now >= b.called_at && now >= b.told_at + 4_000 && !yes(call(image + IN_COMBAT, &[p[0], p[1], 0, 0])) && !yes(call(image + GETTING_IN, &[p[0], p[1]])) {
                    s.bodies[i].called_at = now + 5_000;
                    let seat = my_car.and_then(|v| {
                        let taken: Vec<i32> = (0..CAP).filter(|&j| j != i).filter_map(|j| s.bodies[j].seat).collect();
                        let seats = (call(image + PASSENGERS, &[v[0], v[1]])[0] as i32).clamp(0, 15);
                        (0..seats).find(|k| !taken.contains(k) && yes(call(image + SEAT_FREE, &[v[0], v[1], *k as u64]))).map(|k| (v, k))
                    });
                    match seat {
                        Some((v, k)) => {
                            call(image + ENTER_VEHICLE, &[p[0], p[1], v[0], v[1], 20_000, k as u64, f(3.0), 1]);
                            s.bodies[i].seat = Some(k);
                        }
                        None => {
                            let off = place([(i % 3) as f32 - 1.0, -2.0, 0.0]);
                            call(image + FOLLOW_OFFSET, &[p[0], p[1], me[0], me[1], off[0], off[1], f(3.0), u64::from(u32::MAX), f(2.0), 0, 0, 1, 0, 1]);
                        }
                    }
                }
                // He hurries over as he does when left behind (the rate is
                // set back below once he is in the group).
                if image + MOVE_RATE != 0 && image + MOVE_RATE_CLEAR != 0 && vehicle_of(image, p).is_none() {
                    let rate = hurry(d);
                    if rate > 1.0 {
                        call(image + MOVE_RATE, &[p[0], p[1], f(rate)]);
                        s.bodies[i].hurries = true;
                    }
                }
                return;
            }
        }
        // Far behind (a teleport, a fast car he could not board): made again
        // near the player.
        if d > 250.0 {
            call(image + REMOVE_FROM_GROUP, &p);
            delete(image, p);
            tracing::info!("guards: guard {} left {d:.0} m behind: made again near the player", i + 1);
            s.bodies[i] = Body { retry_at: now + 500, ..Body::none() };
            return;
        }
        // Nobody stays without a gun: one lost or shot empty since (seen five
        // minutes into a shootout, 2026-12-23) is given again, both loadouts,
        // and the check above looks at it.
        if b.arm_at == 0 && now >= b.group_check_at {
            let best = call(image + BEST_WEAPON, &[p[0], p[1], 0, 1])[0] as u32;
            if best == 0 || best == crate::shop::joaat(b"weapon_unarmed") {
                // Given again to the same body it never took (Mandy, 12 times
                // in two minutes, 2026-12-24): another comes in his place.
                s.bodies[i].gunless += 1;
                if s.bodies[i].gunless > 1 && now > b.since + 30_000 && d < 250.0 {
                    let link = s.has("link");
                    if retire(image, me, p, link) {
                        tracing::info!("guards: guard {} takes no gun: made anew", i + 1);
                        s.bodies[i] = Body { retry_at: now + 500, ..Body::none() };
                        return;
                    }
                }
                tracing::info!("guards: guard {} has no gun (best {best:08x}): armed again", i + 1);
                arm(image, p, b.tier, 0);
                arm(image, p, b.tier, 1);
                if image + INFINITE_AMMO != 0 {
                    call(image + INFINITE_AMMO, &[p[0], p[1], 1]);
                }
                (s.bodies[i].arm_at, s.bodies[i].armed_tries) = (now + 2500, 1);
            }
        }
        // Whether he fires: seen four times a second.
        if image + IS_SHOOTING != 0 && yes(call(image + IS_SHOOTING, &[p[0], p[1]])) {
            let bm = &mut s.bodies[i];
            bm.fired_at = now;
            bm.fired += 1;
        }
        // In a fight with empty hands: the best weapon he has is put in them
        // (once a second; the log tells what he fights with).
        if now >= b.group_check_at && yes(call(image + IN_COMBAT, &[p[0], p[1], 0, 0])) {
            let held = call(image + HELD_WEAPON, &[p[0], p[1]])[0] as u32;
            let best = call(image + BEST_WEAPON, &[p[0], p[1], 0, 1])[0] as u32;
            if i >= HIRED {
                chat::fought(i - HIRED);
            }
            let bare = held == 0 || held == crate::shop::joaat(b"weapon_unarmed");
            if bare && best != 0 {
                call(image + SET_WEAPON, &[p[0], p[1], u64::from(best), 1, 0, 0, 0, 4]);
            }
            if image + INFINITE_AMMO != 0 && best != 0 {
                call(image + INFINITE_AMMO, &[p[0], p[1], 1]);
            }
            // (Told when it changes, not each second.)
            if bare || s.bodies[i].fights_with != held {
                s.bodies[i].fights_with = held;
                tracing::info!("guards: guard {} fights: held {held:08x}, best {best:08x}{}", i + 1, if bare && best != 0 { ", drawn now" } else { "" });
            }
        }
        // In the group (checked each second; joined again if out).
        if now >= b.group_check_at {
            s.bodies[i].group_check_at = now + 1000;
            let member = !s.has("nogroup") && {
                let g = player_group(image, me, s);
                yes(call(image + IS_MEMBER, &[p[0], p[1], g[0], g[1], 0]))
            };
            if !member && !s.has("nogroup") && s.bodies[i].joins_failed < 3 {
                let now_member = join(image, me, p, s);
                tracing::info!("guards: guard {} joined the player's group: member {now_member}", i + 1);
                if now_member {
                    s.bodies[i].joins_failed = 0;
                } else {
                    s.bodies[i].joins_failed += 1;
                }
                s.bodies[i].member = now_member;
            } else {
                s.bodies[i].member = member;
            }
            if !s.bodies[i].member && !s.bodies[i].follow_task && my_car.is_none() && (s.has("nogroup") || s.bodies[i].joins_failed >= 3) {
                follow_task(image, me, p, i, false);
                s.bodies[i].follow_task = true;
                tracing::info!("guards: guard {} follows by task (not in the group)", i + 1);
            }
        }
        let his_car = vehicle_of(image, p);
        // Keep native events enabled so combat and boarding can take
        // priority. Only poll these natives while observing actual drift.
        let member = s.bodies[i].member;
        if s.bodies[i].regroup.due(now, d, || {
            member && my_car.is_none() && his_car.is_none()
                && now >= b.enter_at && now >= b.leave_at
                && !yes(call(image + GETTING_IN, &[me[0], me[1]]))
                && !yes(call(image + GETTING_IN, &[p[0], p[1]]))
                && (d > BREAK_OFF_M || !yes(call(image + IN_COMBAT, &[p[0], p[1], 0, 0])))
        }) {
            if d > BREAK_OFF_M {
                call(image + CLEAR_TASKS, &[p[0], p[1], 1, 0]);
            }
            // Called again and again and never a step: he cannot (seen 60 m
            // off for a minute and more, 2026-12-23). Only while the game's
            // clock runs; a paused game holds everybody.
            let clock = EPOCH.load(std::sync::atomic::Ordering::Relaxed);
            let still = s.bodies[i].stuck.after(at, clock);
            if still >= STUCK && d > 20.0 {
                let link = s.has("link");
                if retire(image, me, p, link) {
                    tracing::info!("guards: guard {} has not moved for {still} calls, {d:.0} m off: another comes for him", i + 1);
                    s.bodies[i] = Body { retry_at: now + 500, ..Body::none() };
                    return;
                }
            }
            follow_task(image, me, p, i, true);
            tracing::info!("guards: guard {} regrouping on foot ({d:.1} m behind)", i + 1);
        }
        // The farther behind, the faster he runs.
        if image + MOVE_RATE != 0 && image + MOVE_RATE_CLEAR != 0 {
            let rate = if my_car.is_none() && his_car.is_none() { hurry(d) } else { 1.0 };
            if rate > 1.0 {
                call(image + MOVE_RATE, &[p[0], p[1], f(rate)]);
            } else if s.bodies[i].hurries {
                call(image + MOVE_RATE_CLEAR, &[p[0], p[1]]);
            }
            s.bodies[i].hurries = rate > 1.0;
        }
        match my_car {
            Some(v) => {
                if his_car == Some(v) {
                    let bm = &mut s.bodies[i];
                    if bm.car_since.is_some() {
                        tracing::info!("guards: guard {} rides in the player's car", i + 1);
                    }
                    bm.car_since = None;
                    bm.seat = None;
                    if std::mem::take(&mut bm.boards) {
                        call(image + BLOCK_EVENTS, &[p[0], p[1], 0]);
                    }
                    return;
                }
                let since = *s.bodies[i].car_since.get_or_insert(now);
                let taken: Vec<i32> = (0..CAP).filter(|&j| j != i).filter_map(|j| s.bodies[j].seat).collect();
                let seats = (call(image + PASSENGERS, &[v[0], v[1]])[0] as i32).clamp(0, 15);
                let Some(seat) = (0..seats).find(|&k| !taken.contains(&k) && yes(call(image + SEAT_FREE, &[v[0], v[1], k as u64]))) else {
                    if std::mem::take(&mut s.bodies[i].boards) {
                        call(image + BLOCK_EVENTS, &[p[0], p[1], 0]);
                    }
                    return;
                };
                // In a shootout he went back to it each time he let go of it
                // to get in, told so by `assist` (the owner, 2026-12-24).
                s.bodies[i].boards = true;
                if yes(call(image + GETTING_IN, &[p[0], p[1]])) {
                    return;
                }
                let fights = yes(call(image + IN_COMBAT, &[p[0], p[1], 0, 0]));
                if fights {
                    call(image + BLOCK_EVENTS, &[p[0], p[1], 1]);
                    if now + 3_500 >= b.enter_at {
                        call(image + CLEAR_TASKS, &[p[0], p[1], 0, 0]);
                        call(image + ENTER_VEHICLE, &[p[0], p[1], v[0], v[1], 10_000, seat as u64, f(3.0), 1]);
                        tracing::info!("guards: guard {} breaks off the fight for seat {seat} of the player's car ({d:.0} m)", i + 1);
                        let bm = &mut s.bodies[i];
                        bm.enter_at = now + 6_000;
                        bm.seat = Some(seat);
                        return;
                    }
                }
                // The group's own boarding first.
                if now < since + 3000 {
                    return;
                }
                let car_at = coords(image, v);
                if now >= since + 15_000 || dist(at, car_at) > 30.0 {
                    call(image + INTO_VEHICLE, &[p[0], p[1], v[0], v[1], seat as u64]);
                    tracing::info!("guards: guard {} put in seat {seat} of the player's car ({:.0} m away, {} s on)", i + 1, dist(at, car_at), (now - since) / 1000);
                    s.bodies[i].seat = Some(seat);
                } else if now >= b.enter_at {
                    call(image + ENTER_VEHICLE, &[p[0], p[1], v[0], v[1], 10_000, seat as u64, f(2.0), 1]);
                    tracing::info!("guards: guard {} sent to seat {seat} of the player's car", i + 1);
                    let bm = &mut s.bodies[i];
                    bm.enter_at = now + 6000;
                    bm.seat = Some(seat);
                }
            }
            None => {
                {
                    let bm = &mut s.bodies[i];
                    bm.car_since = None;
                    bm.seat = None;
                    if std::mem::take(&mut bm.boards) {
                        // (Out again before he sat: back to it.)
                        call(image + BLOCK_EVENTS, &[p[0], p[1], 0]);
                        call(image + CLEAR_TASKS, &[p[0], p[1], 0, 0]);
                    }
                }
                if his_car.is_some() {
                    if now >= b.leave_at {
                        call(image + LEAVE_ANY_VEHICLE, &[p[0], p[1], 0, 0]);
                        s.bodies[i].leave_at = now + 4000;
                        tracing::info!("guards: guard {} told to leave the car (the player is on foot)", i + 1);
                    }
                    return;
                }
            }
        }
    }
}

/// Told this often without once fighting: his model never will.
const DUD: u32 = 4;
/// The models found so, this session.
static DUDS: Mutex<Vec<u64>> = Mutex::new(Vec::new());

/// Guard `i`'s model is given up and he is taken away, to be made again of
/// the next; false if his tier has no other.
///
/// # Safety
/// As `call`, on the maker thread.
unsafe fn dud(image: usize, s: &mut State, i: usize) -> bool {
    let b = s.bodies[i];
    let list = TIERS[b.tier].models;
    let Some((name, key)) = s.chosen[b.tier].clone() else { return false };
    // SAFETY: by contract.
    let other = list.iter().map(|m| mm3(m)).any(|m| m != key && !DUDS.lock().unwrap_or_else(|e| e.into_inner()).contains(&m) && yes(unsafe { call(image + IS_MODEL_IN_CDIMAGE, &[m]) }));
    if !other {
        s.bodies[i].told = 0;
        return false;
    }
    let mut duds = DUDS.lock().unwrap_or_else(|e| e.into_inner());
    if !duds.contains(&key) {
        duds.push(key);
    }
    drop(duds);
    tracing::info!("guards: {name} does not fight for us: guard {} is sent anew as another", i + 1);
    for m in s.chosen.iter_mut().filter(|m| m.as_ref().is_some_and(|m| m.1 == key)) {
        *m = None;
    }
    // SAFETY: by contract; one of ours.
    unsafe {
        call(image + REMOVE_FROM_GROUP, &b.ped);
        delete(image, b.ped);
    }
    s.bodies[i] = Body::none();
    true
}

/// Guard `i` in a fight: one who has not fired for a while is put on to the
/// nearest of them again; in the player's car he shoots out of it.
///
/// # Safety
/// As `call`, on the maker thread.
unsafe fn press(image: usize, my_car: Option<[u64; 2]>, s: &mut State, i: usize, attackers: &[([u64; 2], [f32; 3])], now: u64) {
    let b = s.bodies[i];
    if b.here != Here::Yes || b.down_until != 0 || b.boards || b.arm_at != 0 || image + IS_SHOOTING == 0 {
        return;
    }
    // SAFETY: by contract, throughout.
    unsafe {
        let p = b.ped;
        let at = coords(image, p);
        let rides = my_car.is_some() && vehicle_of(image, p) == my_car;
        let Some((target, tp)) = attackers.iter().min_by(|a, c| dist(a.1, at).total_cmp(&dist(c.1, at))).copied() else { return };
        if now >= b.fire_line_at {
            let bm = &mut s.bodies[i];
            bm.fire_line_at = now + 8_000;
            if b.fire_line_at != 0 {
                tracing::info!("guards: guard {} in a fight{}: seen firing {} times, {} against the player, the nearest {:.0} m off", i + 1, if rides { " in the car" } else { "" }, std::mem::take(&mut bm.fired), attackers.len(), dist(tp, at));
            }
        }
        if !rides {
            s.bodies[i].drives_by = false;
        }
        if now < b.fired_at + 2_500 || now < b.pushed_at + 4_000 {
            return;
        }
        if rides {
            if image + DRIVE_BY == 0 || dist(tp, at) > 90.0 {
                return;
            }
            let here = place([0.0; 3]);
            let pattern = u64::from(crate::shop::joaat(b"firing_pattern_full_auto"));
            call(image + DRIVE_BY, &[p[0], p[1], target[0], target[1], 0, 0, here[0], here[1], f(120.0), 100, 0, pattern]);
            s.bodies[i].drives_by = true;
        } else if dist(tp, at) < 60.0 && yes(call(image + IN_COMBAT, &[p[0], p[1], 0, 0])) {
            call(image + COMBAT_PED, &[p[0], p[1], target[0], target[1], 0, 0, u64::from(u32::MAX), 0]);
        } else {
            return;
        }
        s.bodies[i].pushed_at = now;
        tracing::info!("guards: guard {} had not fired: put on to one {:.0} m off{}", i + 1, dist(tp, at), if rides { ", out of the car" } else { "" });
    }
}

pub(super) const IS_PLAYER: Addr = Addr(0x4bc_fb50);
/// Anyone in combat with the player within 50 m is given to every guard not
/// already fighting (once a second). As `call`, on the maker thread.
unsafe fn assist(image: usize, me: [u64; 2], pos: [f32; 3], s: &mut State, now: u64) {
    if now < s.assist_at || !s.bodies.iter().any(|b| b.here == Here::Yes) {
        return;
    }
    s.assist_at = now + 1000;
    // SAFETY: by contract, throughout.
    unsafe {
        let ours: Vec<[u64; 2]> = s.bodies.iter().filter(|b| b.here == Here::Yes).map(|b| b.ped).collect();
        // (From a car they are farther off.)
        let my_car = vehicle_of(image, me);
        let attackers: Vec<([u64; 2], [f32; 3])> = people_within(image, pos, if my_car.is_some() { 90.0 } else { 50.0 })
            .into_iter()
            .filter(|(h, _, _)| !ours.contains(h) && *h != me)
            // (Himself, when he has just been put somewhere else.)
            .filter(|(h, _, _)| !yes(call(image + IS_PLAYER, &[h[0], h[1]])))
            // (One who has been made to know the owner of the place.)
            .filter(|(h, _, _)| call(image + GET_REL, &[h[0], h[1]])[0] as u32 != REL_PLAYER_ALLY)
            .filter(|(h, _, _)| !super::palmer::at_peace(call(image + GET_REL, &[h[0], h[1]])[0] as u32, now))
            .filter(|(h, _, _)| yes(call(image + IN_COMBAT, &[h[0], h[1], me[0], me[1]])) && !yes(call(image + DEAD_OR_DYING, &[h[0], h[1], 1])))
            .map(|(h, _, p)| (h, p))
            .collect();
        // The gang of a place that is his now is let be (his guards' last fight
        // with them went on by itself).
        let made_up: Vec<[u64; 2]> = people_within(image, pos, 120.0)
            .into_iter()
            .map(|p| p.0)
            .filter(|h| !ours.contains(h) && super::palmer::at_peace(call(image + GET_REL, &[h[0], h[1]])[0] as u32, now))
            .collect();
        for (i, p) in s.bodies.iter().enumerate().filter(|(_, b)| b.here == Here::Yes && b.down_until == 0).map(|(i, b)| (i, b.ped)) {
            if made_up.iter().any(|h| yes(call(image + IN_COMBAT, &[p[0], p[1], h[0], h[1]]))) {
                call(image + CLEAR_TASKS, &[p[0], p[1], 1, 0]);
                tracing::info!("guards: guard {} lets the gang be: they work for him now", i + 1);
            }
        }
        if attackers.is_empty() {
            for b in s.bodies.iter_mut().filter(|b| b.here == Here::Yes && b.drives_by) {
                b.drives_by = false;
                if vehicle_of(image, b.ped).is_some() {
                    call(image + CLEAR_TASKS, &[b.ped[0], b.ped[1], 0, 0]);
                }
            }
            return;
        }
        for i in 0..CAP {
            press(image, my_car, s, i, &attackers, now);
        }
        for i in 0..CAP {
            let b = s.bodies[i];
            if b.here != Here::Yes || b.down_until != 0 || b.boards || b.drives_by {
                continue;
            }
            if yes(call(image + IN_COMBAT, &[b.ped[0], b.ped[1], 0, 0])) {
                s.bodies[i].told = 0;
                continue;
            }
            // (Time for the last word to take.)
            if now < b.told_at + 2_500 {
                continue;
            }
            // Some models never fight for us (the coast guard's did not once
            // in 972 times: 2026-12-23): the next of his tier in their place.
            if b.told >= DUD && i < HIRED && dud(image, s, i) {
                s.bodies[i].retry_at = now + 300;
                continue;
            }
            let at = coords(image, b.ped);
            // (A guard waiting far off is not called over.)
            if dist(at, pos) > 80.0 {
                continue;
            }
            let Some((target, tp)) = attackers.iter().min_by(|a, c| dist(a.1, at).total_cmp(&dist(c.1, at))).copied() else { continue };
            call(image + COMBAT_PED, &[b.ped[0], b.ped[1], target[0], target[1], 0, 0, u64::from(u32::MAX), 0]);
            let clock = EPOCH.load(std::sync::atomic::Ordering::Relaxed);
            let bm = &mut s.bodies[i];
            bm.told_at = now;
            // (Nobody can while the game is paused.)
            bm.told += u32::from(clock != b.told_clock);
            bm.told_clock = clock;
            tracing::info!("guards: guard {} told to fight {target:x?} at ({:.1} {:.1} {:.1}), {:.0} m from him; {} in combat with the player", i + 1, tp[0], tp[1], tp[2], dist(tp, at), attackers.len());
        }
    }
}

/// The test switches of the maker's side.
///
/// # Safety
/// As `call`, on the maker thread.
unsafe fn tests(image: usize, me: [u64; 2], pos: [f32; 3], rooms: &mut Rooms, s: &mut State, maker: super::Maker, now: u64) {
    // SAFETY: by contract, throughout.
    unsafe {
        if let Some(n) = s.kills.iter().position(|k| !k.2 && crate::shopgoto::due(k.1, now)) {
            s.kills[n].2 = true;
            let i = s.kills[n].0;
            let b = s.bodies[i];
            if b.here == Here::Yes {
                call(image + SET_HEALTH, &[b.ped[0], b.ped[1], 0, 0, 0, 0, 0]);
                tracing::info!("guards: LARP_GUARDS_KILL: guard {}'s health set to 0", i + 1);
            } else {
                tracing::warn!("guards: LARP_GUARDS_KILL: guard {} is not in the world", i + 1);
            }
        }
        if let Some(n) = s.looks.iter().position(|k| !k.2 && crate::shopgoto::due(k.1, now)) {
            s.looks[n].2 = true;
            let i = s.looks[n].0;
            let b = s.bodies[i];
            if b.here == Here::Yes {
                let at = coords(image, b.ped);
                let h = f32::from_bits(call(image + GET_HEADING, &[b.ped[0], b.ped[1]])[0] as u32);
                let from = [at[0] - h.sin() * 2.6, at[1] + h.cos() * 2.6, at[2] + 0.4];
                if cam_point(image, rooms, from, [at[0], at[1], at[2] + 0.1], 50.0) {
                    // His weapon drawn for the frame (a buddy puts it away
                    // when nothing threatens: run 700).
                    let best = call(image + BEST_WEAPON, &[b.ped[0], b.ped[1], 0, 1])[0] as u32;
                    if best != 0 {
                        call(image + SET_WEAPON, &[b.ped[0], b.ped[1], u64::from(best), 1, 0, 0, 0, 4]);
                    }
                    s.look = Some((i, now + 1500, now + 2600));
                    tracing::info!("guards: LARP_GUARDS_LOOK: camera in front of guard {}", i + 1);
                }
            } else {
                tracing::warn!("guards: LARP_GUARDS_LOOK: guard {} is not in the world", i + 1);
            }
        }
        if let Some((i, frame, off)) = s.look {
            if frame != 0 && now >= frame {
                let (_, text) = weapon_text(image, s.bodies[i].ped);
                tracing::info!("guards: look at guard {}: {text}", i + 1);
                shot(&format!("look{}", i + 1));
                s.look = Some((i, 0, off));
            } else if frame == 0 && now >= off {
                cam_off(image, rooms);
                s.look = None;
            }
        }
        // The fight test's person.
        if let Some(h) = s.hostile.as_mut() {
            if h.task != 0 && h.thread == maker.thread {
                if let Some(blk) = read(h.task, 0x40) {
                    let status = blk.get(0x12).copied().unwrap_or(0);
                    if status == 5 || status == 6 || status == 7 || now > h.since + 30_000 {
                        let entity = [u64_at(&blk, 0x28), u64_at(&blk, 0x30)];
                        let unpin: extern "win64" fn(*mut u64) = std::mem::transmute(image + TASK_UNPIN);
                        let mut hh = h.holder;
                        unpin(hh.as_mut_ptr());
                        h.task = 0;
                        if exists(image, entity) {
                            h.ped = entity;
                            let e = entity;
                            call(image + MISSION_ENTITY, &[e[0], e[1], 1, 1]);
                            call(image + SET_REL, &[e[0], e[1], u64::from(REL_PLAYER_ENEMY)]);
                            call(image + REL_BETWEEN, &[5, u64::from(REL_PLAYER_ENEMY), u64::from(REL_PLAYER_ALLY)]);
                            call(image + COMBAT_ATTR, &[e[0], e[1], CA_ALWAYS_FIGHT, 1]);
                            call(image + GIVE_LOADOUT, &[e[0], e[1], u64::from(HOSTILE_LOADOUT), u64::from(LOADOUT_STAGE)]);
                            call(image + COMBAT_PED, &[e[0], e[1], me[0], me[1], 0, 0, u64::from(u32::MAX), 0]);
                            tracing::info!("guards: the hostile person made and told to fight the player");
                        } else {
                            tracing::warn!("guards: the hostile person was not made (status {status})");
                        }
                    }
                }
            } else if h.ped != [0; 2] {
                let dead = !exists(image, h.ped) || yes(call(image + DEAD_OR_DYING, &[h.ped[0], h.ped[1], 1]));
                if dead || now >= h.until {
                    tracing::info!("guards: the hostile person {}", if dead { "is down" } else { "is let go (90 s)" });
                    if exists(image, h.ped) {
                        let_go(image, h.ped);
                    }
                    s.hostile = None;
                }
            }
        }
        if s.hostile.is_none() {
            if let Some(n) = s.hostiles.iter().position(|k| !k.2 && crate::shopgoto::due(k.1, now)) {
                s.hostiles[n].2 = true;
                let name = s.hostiles[n].0.to_ascii_lowercase();
                let model = mm3(&name);
                let allowed = script_pool(image).is_none_or(|(u, c)| u + 1 <= c as i32 - RESERVE_FOR_GAME);
                let token = token_of(maker.native, PED_TASK);
                if allowed && let Some(token) = token {
                    let h = heading_deg(image, me);
                    let a = h.to_radians();
                    let at = [pos[0] - a.sin() * 12.0, pos[1] + a.cos() * 12.0, pos[2]];
                    let q = place(at);
                    let cells = [model, q[0], q[1], f((h + 180.0).to_radians()), 0, 1, 0, 0, 0, 1, 0, 0, u64::from(token)];
                    let mut holder = [0u64; 4];
                    let task = with_program(image, maker.native, || {
                        let r = call(image + CREATE_PED, &cells);
                        let task = r[0] as usize;
                        if task != 0 {
                            let pin: extern "win64" fn(*mut u64, u64) = std::mem::transmute(image + TASK_PIN);
                            pin(holder.as_mut_ptr(), task as u64);
                        }
                        task
                    })
                    .unwrap_or(0);
                    tracing::info!("guards: LARP_GUARDS_HOSTILE {name} asked at ({:.2} {:.2} {:.2}): task {task:#x}", at[0], at[1], at[2]);
                    if task != 0 && holder[0] as u32 != 0 {
                        s.hostile = Some(Hostile { task, holder, since: now, ped: [0; 2], until: now + 90_000, thread: maker.thread });
                    }
                } else {
                    tracing::warn!("guards: LARP_GUARDS_HOSTILE {name} refused (table guard {allowed}, Task<Ped> {token:?})");
                }
            }
        }
    }
}

/// LARP_GUARDS_LOG's line.
///
/// # Safety
/// As `call`.
#[allow(clippy::too_many_arguments)]
unsafe fn log_line(image: usize, me: [u64; 2], pos: [f32; 3], my_car: Option<[u64; 2]>, s: &mut State, ok: bool, in_home: bool, away: Option<&str>) {
    // SAFETY: by contract, throughout.
    unsafe {
        let wanted = call(image + WANTED, &[me[0], me[1]])[0] as i32;
        let mut parts = vec![format!(
            "player ({:.2} {:.2} {:.2}) car {:x?} wanted {wanted}; {} ; ok {ok} (home {in_home}, away {away:?}); group {:x?}",
            pos[0],
            pos[1],
            pos[2],
            my_car,
            if s.wait { "wait" } else { "follow" },
            s.group
        )];
        for i in 0..CAP {
            let b = s.bodies[i];
            let Some(t) = s.hired[i] else { continue };
            if b.here != Here::Yes {
                parts.push(format!("{} {} {:?}", i + 1, TIERS[t].one, b.here));
                continue;
            }
            let p = b.ped;
            let at = coords(image, p);
            let car = vehicle_of(image, p);
            let health = call(image + GET_HEALTH, &[p[0], p[1]])[0] as i32;
            let most = call(image + GET_MAX_HEALTH, &[p[0], p[1], 0])[0] as i32;
            let armour = f32::from_bits(call(image + ARMOUR_GET, &[p[0], p[1], 0])[0] as u32);
            let (_, weapon) = weapon_text(image, p);
            let combat = yes(call(image + IN_COMBAT, &[p[0], p[1], 0, 0]));
            parts.push(format!(
                "{} {} ({:.2} {:.2} {:.2}) {:.1} m, member {}, car {} (the player's {}), health {health}/{most}, armour zone0 {armour:.0}, {weapon}, combat {combat}",
                i + 1,
                TIERS[t].one,
                at[0],
                at[1],
                at[2],
                dist(at, pos),
                b.member,
                car.is_some(),
                car.is_some() && car == my_car
            ));
        }
        parts.push(format!("script entity table {:?}", script_pool(image)));
        tracing::info!("guards look: {}", parts.join("; "));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shop::joaat;

    #[test]
    fn hiring_explains_why_personal_guards_cannot_arrive_yet() {
        assert_eq!(hire_delay(false, 0), None);
        assert_eq!(hire_delay(false, 2), Some("Guards wait ashore."));
        assert_eq!(hire_delay(false, 3), Some("Guards wait ashore."));
        assert_eq!(hire_delay(false, 1), Some("Guards wait outside."));
        assert_eq!(hire_delay(false, 4), Some("Guards wait outside."));
        assert_eq!(hire_delay(true, 3), Some("Guards return after the mission."));
    }

    #[test]
    fn they_come_from_where_he_does_not_look() {
        for slot in 0..CAP {
            // Looking north, then west.
            for yaw in [0.0f32, std::f32::consts::FRAC_PI_2] {
                let (far, turn) = tries_round(slot).next().unwrap();
                let a = yaw + turn.to_radians();
                assert!(behind(yaw, [0.0; 3], [-a.sin() * far, a.cos() * far, 0.0]));
            }
        }
        assert!(!behind(0.0, [0.0; 3], [0.0, 40.0, 0.0]) && !behind(0.0, [0.0; 3], [30.0, 30.0, 0.0]) && behind(0.0, [0.0; 3], [5.0, -40.0, 0.0]));
    }

    #[test]
    fn only_who_never_moves_is_stuck() {
        let mut s = Still::default();
        let here = [9.0, 9.0, 2.0];
        assert_eq!(s.after(here, 100), 0);
        // Paused: the clock stands, nothing counts.
        assert_eq!((s.after(here, 100), s.after(here, 100)), (0, 0));
        assert_eq!((s.after(here, 160), s.after(here, 220)), (1, 2));
        assert_eq!(s.after([12.0, 9.0, 2.0], 280), 0);
    }

    #[test]
    fn the_farther_behind_the_faster_he_runs() {
        assert_eq!(hurry(8.0), 1.0);
        assert!(hurry(15.0) > 1.0 && hurry(30.0) > hurry(15.0) && hurry(100.0) > hurry(30.0));
        // From far behind he is still called (250 m: left there).
        let mut r = Regroup::NEW;
        assert!(!r.due(0, 100.0, || true) && r.due(1_500, 100.0, || true));
    }

    #[test]
    fn regroup_requires_sustained_drift_and_leaves_a_gap_between_tasks() {
        let mut r = Regroup::NEW;
        assert!(!r.due(0, 7.9, || panic!("nearby guard")));
        assert!(!r.due(250, 8.0, || true));
        assert!(!r.due(1_249, 9.0, || true));
        assert!(r.due(1_250, 10.0, || true));
        let retry = 1_250 + u64::from(REGROUP_MS) + 2_000;
        assert!(!r.due(retry - 1, 10.0, || panic!("cooldown")));
        assert!(!r.due(retry, 10.0, || true));
        assert!(r.due(retry + 1_000, 10.0, || true));
    }

    #[test]
    fn regroup_yields_to_progress_and_restarts_after_interruptions() {
        let mut r = Regroup::NEW;
        assert!(!r.due(0, 16.0, || true));
        assert!(!r.due(1_000, 14.0, || true));
        assert!(!r.due(2_000, 13.0, || true));
        assert!(!r.due(3_000, 15.0, || false)); // Combat or vehicle transition.
        assert!(!r.due(3_250, 16.0, || true));
        assert!(!r.due(4_250, 251.0, || panic!("long-distance recovery")));
        assert!(!r.due(4_500, 12.0, || true));
        assert!(!r.due(5_500, 5.0, || true));
        assert!(!r.due(5_750, 12.0, || true));
        assert!(r.due(6_750, 12.0, || true));
    }

    #[test]
    fn hashes_are_the_scripts_own() {
        // script_hashes.tsv / loadouts.tsv (ScriptHook VI name tables).
        assert_eq!(joaat(b"rel_player_ally"), REL_PLAYER_ALLY);
        assert_eq!(joaat(b"rel_player_enemy"), REL_PLAYER_ENEMY);
        assert_eq!(joaat(b"loadout"), LOADOUT_STAGE);
        assert_eq!(joaat(b"buddy_on_mission"), TAG_ON_MISSION);
        assert_eq!(joaat(b"buddy_force_armed"), TAG_FORCE_ARMED);
        assert_eq!(joaat(b"lo_criminal"), HOSTILE_LOADOUT);
        assert_eq!(joaat(b"lo_mission_default_pistol"), 0x8db3_5c42);
        assert_eq!(joaat(b"lo_mission_default_revolver_compact"), 0x4bd7_8a34);
        assert_eq!(joaat(b"lo_mission_default_smg_tactical"), 0x6484_b32e);
        assert_eq!(joaat(b"lo_mission_default_shotgun_pump"), 0x2eb5_fe5b);
        assert_eq!(joaat(b"lo_mission_default_carbine"), 0x17f4_910c);
        assert_eq!(joaat(b"lo_mission_default_assault"), 0xb718_0766);
    }

    #[test]
    fn model_keys_match_the_catalogue() {
        // vise's ped catalogue (Kerosene's names, MurmurHash3 low 64 bits).
        for (name, key) in [
            ("s_m_x_privatesecuritybodyguard_00", 0x4c52_6f3b_ba2d_8444),
            ("s_m_x_aa_privatesecurityhigh_00", 0x416b_e529_f932_4d33),
            ("s_m_x_aa_securityguard_00", 0x0f02_0235_cf8c_75c3),
            ("s_m_x_aa_privatesecurityhighend_00", 0x338c_29cb_996d_7d58),
            ("s_m_x_di_privatesecurity_00", 0xb665_2b39_f971_b7f6),
            ("cs_mandy", 0x9546_0bfd_b390_7738),
            ("a_f_x_aa_promotergirl_nightlife_mixed_mid_00", 0x2511_f824_a75a_f21e),
            ("a_f_x_aa_localrefined_nightlife_mixed_high_00", 0x2f49_4440_329f_bce4),
            ("a_f_x_aa_hiphop_nightlife_mixed_mid_00", 0xd7be_f0bf_9aed_c957),
            ("cs_hotel_bartender", 0xee5d_d294_d292_8521),
        ] {
            assert_eq!(mm3(name), key, "{name}");
        }
        for t in &TIERS {
            assert!(!t.models.is_empty() && !t.loadouts.is_empty());
        }
    }

    #[test]
    fn keys_are_ours_and_apart() {
        assert!(is_ours(SUMMARY) && is_ours(unit_key(0)) && is_ours(unit_key(4)) && !is_ours(unit_key(5)) && is_ours(END));
        assert!(!is_ours(KEY_BASE) && !is_ours(KEY_BASE | 5) && !is_ours(KEY_BASE | 0x10) && !is_ours(END + 1) && !is_ours(0x5041_0001));
        assert_eq!(unit_of_key(unit_key(1)), Some(1));
        assert_eq!((unit_of_key(SUMMARY), unit_of_key(END)), (None, None));
        assert_eq!(rows().len(), 1 + UNITS.len() + 1);
        // No vehicle or property item of the catalogue has a key in our range.
        for line in include_str!("vehicles.tsv").lines() {
            if let Some(k) = line.split('\t').next().and_then(|k| u32::from_str_radix(k.trim_start_matches("0x"), 16).ok()) {
                assert!(k & KEY_MASK != KEY_BASE, "{line}");
            }
        }
        for k in crate::shop::HOUSES {
            assert!(k & KEY_MASK != KEY_BASE);
        }
        for b in &crate::business::BUSINESSES {
            assert!(b.key & KEY_MASK != KEY_BASE);
        }
    }

    #[test]
    fn friends_have_slots_of_their_own() {
        assert_eq!(TIERS[HIRED..CAP].iter().map(|t| t.name).collect::<Vec<_>>(), ["Mandy", "Cal", "Dunk", "Vicki"]);
        assert!(TIERS.iter().enumerate().all(|(i, t)| t.friend == (HIRED..CAP).contains(&i)));
        assert!(TIERS[HIRED..CAP].iter().all(|t| t.loadouts.len() == 2));
        assert!(rows().iter().all(|r| !r.name.contains("Mandy") && !r.name.contains("Cal ")));
        // A save of when she was one of the three; the old guards are gone.
        assert_eq!(parse_lines(&["g 1 4".into(), "g 2 1".into()]), (None, [None, None, None, Some(3), None, None, None], 0, false));
        // They stay when the unit is pulled.
        let mut s = State::new();
        (s.hired[3], s.hired[4]) = (Some(3), Some(4));
        sign(&mut s, 4, 9);
        assert_eq!((s.count(), s.paid_day), (3, 9));
        unpaid(&mut s);
        assert_eq!((s.unit, s.hired), (None, [None, None, None, Some(3), Some(4), None, None]));
    }

    #[test]
    fn a_contract_from_its_deposit_to_its_end() {
        assert!(UNITS.windows(2).all(|w| w[0].fee() < w[1].fee() && w[0].wage() < w[1].wage()));
        assert!(UNITS.iter().all(|u| !u.members.is_empty() && u.members.len() <= HIRED && u.members.iter().all(|&m| !TIERS[m].friend)));
        let mut s = State::new();
        sign(&mut s, 3, 20);
        assert_eq!((s.count(), refill(&UNITS[3], &s.hired)), (3, 0));
        // One is lost: another for a tenth, or none if the money is short.
        s.hired[1] = None;
        assert_eq!((lost(&UNITS[3], &s.hired), refill(&UNITS[3], &s.hired)), (1, UNITS[3].fee() / 10));
        unpaid(&mut s);
        assert_eq!((s.unit, s.bare, s.count()), (Some(3), true, 2));
        fill(&mut s);
        assert_eq!(s.count(), 3);
        // A bigger unit takes the place of this one, a smaller one too.
        sign(&mut s, 0, 25);
        assert_eq!((s.unit, s.hired, s.paid_day, s.bare), (Some(0), [Some(0), None, None, None, None, None, None], 20, false));
        unpaid(&mut s);
        assert_eq!(s.unit, None);
    }

    #[test]
    fn days_of_wages() {
        assert_eq!(day_of(86_400 * 20 - 1), 19);
        assert_eq!(day_of(86_400 * 20), 20);
        assert_eq!(days_owed(19, 20), 1);
        assert_eq!(days_owed(20, 19), 0);
        assert_eq!(days_owed(1, 30), MOST_DAYS);
        // A night's sleep from 22:00 to 06:00 crosses one midnight.
        assert_eq!(days_owed(day_of(86_400 * 20 + 22 * 3600), day_of(86_400 * 21 + 6 * 3600)), 1);
    }

    #[test]
    fn save_lines_read_back_the_same() {
        let hired = [Some(10), None, Some(10), None, Some(4), None, Some(6)];
        let lines = lines_of(Some(3), &hired, 20_441, true);
        assert_eq!(lines, ["g unit 4 5 # Contractor team", "g 5 5 # Cal", "g 7 7 # Vicki", "g paid 20441 1"]);
        // modsave strips comments before the owners see the lines.
        let stripped: Vec<String> = lines.iter().map(|l| l.split('#').next().unwrap_or("").trim().to_owned()).collect();
        assert_eq!(parse_lines(&stripped), (Some(3), hired, 20_441, true));
        assert!(lines_of(None, &[None; CAP], 5, false).is_empty());
        let odd = vec!["g 7 1".to_owned(), "g unit 9 7".to_owned(), "g 2 9".to_owned(), "b 4d4a6161 1 15".to_owned()];
        assert_eq!(parse_lines(&odd), (None, [None; CAP], 0, false));
        assert_eq!(parse_lines(&["g unit 2 0".to_owned()]).0, None);
    }

    #[test]
    fn cal_keeps_his_clothes_and_never_only_his_underwear() {
        let mut w = Wear::default();
        assert!(!w.takes(7, Some(false)));
        assert!(!w.takes(7, None));
        assert!(w.takes(8, Some(true)) && w.keeps == 8 && w.rolls == 0);
        // Another body of his: only the same clothes, for a while.
        assert!(!w.takes(9, Some(true)));
        assert!(w.takes(8, Some(true)));
        for _ in 0..SAME_ROLLS {
            assert!(!w.takes(9, Some(true)));
        }
        assert!(w.takes(9, Some(true)) && w.keeps == 8);
        // Told to change: not those.
        (w.keeps, w.not) = (0, vec![7, 8]);
        assert!(!w.takes(8, Some(true)) && w.takes(9, Some(true)) && w.keeps == 9);
        // The title has these and his underwear, no more: he has them back
        // within a few bodies, and at once the next time.
        let mut w = Wear { not: vec![7, 8, 7], ..Wear::default() };
        let n = (0..40).position(|i| if i % 2 == 0 { w.takes(7, Some(false)) } else { w.takes(8, Some(true)) }).unwrap();
        assert!(n <= OTHER_ROLLS as usize + 1 && w.keeps == 8 && w.not == [7, 7], "{n} {w:?}");
        assert!(!w.takes(7, Some(false)) && w.takes(8, Some(true)));
        // It ends, whatever the title gives.
        let mut w = Wear::default();
        assert!((0..=ANY_ROLLS).any(|_| w.takes(7, Some(false))));
        assert_eq!(worn(&["g 5 5".to_owned(), "wear cal 0000001f".to_owned()]), 0x1f);
    }

    #[test]
    fn every_friend_carries_two_guns() {
        for t in TIERS.iter().filter(|t| t.friend) {
            assert!(t.loadouts.len() == 2 && t.loadouts[0] != t.loadouts[1], "{}", t.name);
        }
        assert_eq!(TIERS.iter().filter(|t| t.friend).count(), 4);
    }

    #[test]
    fn every_hired_tier_has_somebody_who_is_known_to_fight() {
        // (Seen in fights: the private security and the security guards.)
        for t in UNITS.iter().flat_map(|u| u.members).map(|&t| &TIERS[t]) {
            let last = t.models.last().unwrap();
            assert!(t.models.len() > 1 && last.contains("security"), "{}: {last}", t.name);
        }
    }

    #[test]
    fn a_friend_who_runs_is_stopped_and_hears_again_later() {
        let mut n = Nerve::NEW;
        assert_eq!(n.step(false, 1_000), Steady::Nothing);
        assert_eq!(n.step(true, 1_100), Steady::Stop);
        // The stop takes a moment; no second one at once.
        assert_eq!(n.step(true, 1_300), Steady::Nothing);
        assert_eq!(n.step(false, 5_000), Steady::Nothing);
        assert_eq!(n.step(false, 9_100), Steady::Release);
        assert_eq!(n.step(false, 9_200), Steady::Nothing);
        // Again within the minute: calm for longer.
        assert_eq!((n.step(true, 9_300), n.calm_until), (Steady::Stop, 29_300));
        assert_eq!(n.step(false, 29_300), Steady::Release);
        // Much later it counts anew.
        assert_eq!((n.step(true, 100_000), n.calm_until), (Steady::Stop, 108_000));
    }

    #[test]
    fn texts_follow_the_style() {
        let mut all: Vec<String> = UNITS.iter().map(|t| t.about.to_owned()).collect();
        all.extend(rows().into_iter().map(|e| e.name));
        all.extend([SUMMARY, unit_key(0), unit_key(4), END].iter().filter_map(|&k| detail(k)).map(|d| d.2));
        for t in &all {
            assert!(!t.contains('!') && !t.to_lowercase().contains("please") && !t.to_lowercase().contains("successfully"), "{t}");
        }
        // The rows' names fit the panel's 31 characters.
        for e in rows() {
            assert!(e.name.len() <= 31, "{}", e.name);
        }
    }
}
