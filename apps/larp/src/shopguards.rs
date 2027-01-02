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
//!   `nolink` (friends are not made the game's own companions).
//!
//! Friends are also made companions of the player the way the game's scripts
//! do it (0xC753288C9B024633, 160 calls in 56 of them; ViceHook's native
//! list calls it VI_ADD_PED_TO_GROUP_OF_PED). Being in his ped group alone
//! does not do that: the companion number of a person (his part for it at
//! +0x680) is only given there, and the game's follow code looks at that part
//! [D: 0x4aeb4a0, 0x39a6ac0]. So the mod leaves a companion's way to the game
//! until he is far behind.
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

use super::{call, cam_off, cam_point, dist, mm3, people_within, place, ray, read, script_pool, token_of, u64_at, unplace, with_program, Rooms, IS_MODEL_IN_CDIMAGE, PED_TASK, RESERVE_FOR_GAME};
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
/// Named _SET_ENABLE_BUDDY_MODE by vise; it only shows or hides the map icon
/// a companion gets from the game [D: 0x39a74a0].
const BUDDY_MODE: Addr = Addr(0x4bd_6a30);
/// _BUDDY_ADD_PED (owner 2, buddy 2) [C: vise name]: recipe `buddyadd`.
const BUDDY_ADD: Addr = Addr(0x4bc_6fa0);
/// 0xC753288C9B024633 (ped 2, the player's ped 2, also into his group, a
/// second flag the scripts mostly leave 0) makes a companion of the player;
/// 0xF3043095112DFF9F undoes it (the scripts pass 1, 1); VI_ARE_PEDS_BUDDIES
/// (ped 2, ped 2) tells whether they are.
const FOLLOWER_LINK: Addr = Addr(0x4bd_5b20);
const FOLLOWER_UNLINK: Addr = Addr(0x4bd_3de0);
const ARE_COMPANIONS: Addr = Addr(0x4bc_6b20);
/// The game's own functions behind them, only looked up in the measured build:
/// a handle's person, and that person's companion part by his number (+0x9c).
/// Their first bytes are checked before use.
const PED_RESOLVE: Addr = Addr(0x526_e340);
const COMPANION_PART: Addr = Addr(0x7b_a8d0);
/// Gives a person the parts companions need, if he has none yet (his record).
/// FOLLOWER_LINK does this itself for both, then writes to them unasked, so
/// it is done first here and looked at.
const COMPANION_GIVE: Addr = Addr(0x2db_3830);
const COMPANION_GIVE_BYTES: [u8; 13] = [0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x50, 0x8b, 0x99, 0x9c, 0, 0, 0];
const PED_RESOLVE_BYTES: [u8; 6] = [0x56, 0x48, 0x83, 0xec, 0x20, 0xe8];
const COMPANION_PART_BYTES: [u8; 12] = [0x89, 0xc8, 0x25, 0, 0, 0x3e, 0, 0x3d, 0, 0, 6, 0];
/// _ADD_PED_BEHAVIOR_TAG (ped 2, tag hash).
const BEHAVIOR_TAG: Addr = Addr(0x4bd_3a00);
/// Takes one off again (ped 2, tag hash): the scripts call the two in pairs.
const BEHAVIOR_TAG_OFF: Addr = Addr(0x4bd_3fc0);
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
/// _HIDE_PED_EQUIPPED_WEAPONS (ped 2, 2, at once): the holster, as the scripts
/// ask for it.
const HOLSTER: Addr = Addr(0x4a8_85a0);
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
/// _SET_ROBBERY_IGNORES_PED (ped 2, on): a store robbery leaves this person
/// out. _IS_PED_INTIMIDATED (ped 2): on the knees with fear, a task of its own
/// that IS_PED_FLEEING does not name. _EASE_PED_OUT_OF_INTIMIDATED_TASK (ped 2,
/// flag) ends it [C: vise names; D: cells].
const ROBBERY_IGNORES: Addr = Addr(0x4bd_b560);
const INTIMIDATED: Addr = Addr(0x4bd_0d20);
const EASE_INTIMIDATED: Addr = Addr(0x44b_dda0);
const INVINCIBLE: Addr = Addr(0x3c1_4370);
/// IS_PED_SWIMMING (ped 2). SET_PED_MAX_TIME_IN_WATER and
/// SET_PED_MAX_TIME_UNDERWATER (ped 2, f32 s; below 0 is the game's default
/// again [D], which has him drown).
const SWIMMING: Addr = Addr(0x4bd_1ab0);
const TIME_IN_WATER: Addr = Addr(0x4bd_99c0);
const TIME_UNDER_WATER: Addr = Addr(0x4bd_9a50);
const NEVER_DROWNS_S: f32 = 1.0e6;
/// GET_SAFE_COORD_FOR_PED (place 2, on ground, out place, flags) -> bool;
/// GET_GAMEPLAY_CAM_ROT.
const SAFE_COORD: Addr = Addr(0x4bc_e580);
const CAMERA_ROT: Addr = Addr(0x3cd_1fc0);
/// A friend's health is this many times what it takes to put him down, so
/// that no single hit kills him; how long he lies there at the most, for the
/// game to take him away out of sight; and how long he is in the hospital
/// then, in seconds of the game's clock (two hours, some 14 minutes).
const SPARE: i32 = 20;
/// How much more than his tier's a friend takes (DWNPLY went down in 22 s among
/// fifteen, the owner, 2026-12-31).
const FRIEND_HEALTH: f32 = 2.5;
/// SET_RAGDOLL_BLOCKING_FLAGS (ped 2, bits): a bullet, a push, a blow doesn't
/// put him on the ground (1, 16, 128, 8192, 16384 by the earlier games).
const RAGDOLL_BLOCKS: Addr = Addr(0x4bd_b3b0);
/// SET_PED_CAN_RAGDOLL_FROM_PLAYER_IMPACT and the same for running into things
/// (ped 2, bool).
const NOT_PUSHED: [Addr; 2] = [Addr(0x4bd_8330), Addr(0x4bd_a460)];
const STANDS_FIRM: u64 = 1 | 16 | 128 | 8_192 | 16_384;
const LIES_MS: u64 = 600_000;
pub(super) const WARD_S: i64 = 2 * 3_600;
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
/// After trouble the guns stay out so long.
const ALERT_MS: u64 = 8_000;
/// SET_PED_INTO_VEHICLE (ped 2, vehicle 2, seat).
const INTO_VEHICLE: Addr = Addr(0x4bf_8ea0);
/// TASK_ENTER_VEHICLE (ped 2, vehicle 2, timeout ms (not 0), seat, f32
/// speed, flags).
const ENTER_VEHICLE: Addr = Addr(0x4bf_a020);
pub(super) const GETTING_IN: Addr = Addr(0x4bf_5b70);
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
/// 801 DisableSurrender: he does not give himself up to the law.
const PCF_NO_SURRENDER: u64 = 801;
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
pub(crate) const CAP: usize = HIRED + 5;

#[path = "shopchat.rs"]
pub(crate) mod chat;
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
/// Panda Key (posted_security, shopislandsecurity.rs);
/// the friends' numbers are those of their slots.
pub(crate) static TIERS: [Tier; 8] = [
    person("Watchman", "watchman", &["s_m_x_aa_navycasual_00", "s_m_x_aa_navycombat_00", "s_m_x_aa_securityguard_00"], &[PISTOL, REVOLVER], 1.0, 35, false),
    person("Agent", "agent", &["s_m_x_privatesecuritybodyguard_00", "s_m_x_aa_privatesecurityhigh_00", "s_m_x_aa_securityguard_00"], &[SMG, SHOTGUN], 2.0, 55, false),
    person("Private contractor", "contractor", &["s_m_x_aa_privatesecurityhighend_00", "s_m_x_di_privatesecurity_00", "s_m_x_aa_privatesecurityhigh_00"], &[CARBINE, ASSAULT], 2.5, 65, false),
    // Mandy of the story, else adults in the title's club wear. Both guns are
    // given (`friend`), so the submachine gun is the best.
    person("Mandy", "Mandy", &["cs_mandy", "a_f_x_aa_promotergirl_nightlife_mixed_mid_00", "a_f_x_aa_localrefined_nightlife_mixed_high_00", "a_f_x_aa_hiphop_nightlife_mixed_mid_00"], &[PISTOL, SMG], 1.5, 55, true),
    person("Cal", "Cal", &["cs_cal", "a_m_x_aa_scubaboat_mixed_mixed_mid_00"], &[PISTOL, SHOTGUN], 1.75, 50, true),
    person("Dunk", "Dunk", &["cs_dunk", "cs_dunk_porter"], &[REVOLVER, SHOTGUN], 1.25, 45, true),
    person("Vicki", "Vicki", &["cs_vicki", "cs_vicky"], &[PISTOL, SMG], 1.5, 55, true),
    // (The rapper; the owner's wish, 2026-12-24.)
    person("DWNPLY", "DWNPLY", &["cs_dwnply"], &[PISTOL, SMG], 1.5, 50, true),
];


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
/// 0 nowhere, 1 a home, 2 his yacht, 4 a business's room
/// (the club). Set by the maker tick, read by the summary's lines.
static OFF_PLACE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

pub(super) fn off_place_now() -> u8 {
    OFF_PLACE.load(std::sync::atomic::Ordering::Relaxed)
}

/// The place the guards stay out of now (OFF_PLACE's numbers): a home or a
/// business entered through its door, aboard his yacht (on its deck, inside its box), or inside a business's room such as the club.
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

// ---------------------------------------------------------------------------
// Pure rules (unit-tested).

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

/// A companion nearer than this is left to the game's own following: the
/// mod's calls and hurry would take him off the way the game found.
const COMPANION_ROOM_M: f32 = 20.0;

/// How far behind somebody counts for the mod's own catching up.
fn left_behind(companion: bool, d: f32) -> f32 {
    if companion && d <= COMPANION_ROOM_M { 0.0 } else { d }
}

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

    /// Whether this stop goes to the log: the first few, then one in twenty.
    fn told(&self) -> bool {
        self.times <= 5 || self.times % 20 == 0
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
    /// Kept out of his trouble with the police (`starts_it`).
    held: bool,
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
    /// The gun last seen in his hands, and when he may be given guns again.
    gun: u32,
    regun_at: u64,
    /// In a vehicle: when the gun may be drawn again.
    draw_at: u64,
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
    /// The game's own companion of the player (last check), and how often
    /// that was asked for in vain.
    companion: bool,
    links_failed: u32,
    group_check_at: u64,
    regroup: Regroup,
    stuck: Still,
    /// Told in the log that the player's vehicle has no seat for him.
    seatless: bool,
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
    /// Whom he was last put on to.
    foe: [u64; 2],
    /// The gun last told in the log.
    fights_with: u32,
    /// Until when he keeps his gun out, when he is next told to put it away,
    /// and how often he was since the last trouble.
    alert_until: u64,
    stow_at: u64,
    stowed: u32,
    /// He is under the tag that keeps a gun in his hands.
    forced: bool,
    look_at: u64,
    called_at: u64,
    /// A friend goes to the hospital with less health than this.
    floor: i32,
    fit: Fit,
    nerve: Nerve,
}

/// A friend's health as the mod set it, to tell the game's own changes to it
/// from harm: made a companion, he has two thirds of it at once (dev250 took
/// that for being shot, and sent him to the hospital as he arrived).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Fit {
    /// What it was set to (0: not a friend), and the maximum and the health
    /// read right after.
    most: i32,
    max: i32,
    health: i32,
    /// Until then a drop comes from being made a companion.
    settles: u64,
    times: u32,
}

/// How long after he is made a companion his health may still change, and how
/// often it is set again for one body (after that only the floor moves).
const SETTLES_MS: u64 = 2000;
const FITS: u32 = 8;

impl Fit {
    const fn none() -> Fit {
        Fit { most: 0, max: 0, health: 0, settles: 0, times: 0 }
    }

    /// Whether the game changed it, not somebody who hurt him.
    fn changed(&self, max: i32, health: i32, now: u64) -> bool {
        self.most != 0 && (max != self.max || (now < self.settles && health < self.health))
    }

    /// The health he goes to the hospital under: his own less than he has.
    fn floor(&self) -> i32 {
        (self.health - self.most / SPARE).max(0)
    }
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
            companion: false,
            links_failed: 0,
            group_check_at: 0,
            regroup: Regroup::NEW,
            stuck: Still { at: [0.0; 3], clock: 0, calls: 0 },
            seatless: false,
            hurries: false,
            car_since: None,
            enter_at: 0,
            seat: None,
            leave_at: 0,
            wait_at: None,
            held: false,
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
            gun: 0, regun_at: 0, draw_at: 0,
            told_at: 0,
            told: 0,
            told_clock: 0,
            foe: [0; 2],
            fights_with: 0,
            alert_until: 0,
            stow_at: 0,
            stowed: 0,
            forced: false,
            look_at: 0,
            called_at: 0,
            floor: 0,
            fit: Fit::none(),
            nerve: Nerve::NEW,
        }
    }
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
    /// Who is in each slot (saved).
    hired: [Option<usize>; CAP],
    /// Whether each friend waits (true) or follows (saved).
    friend_waits: [bool; chat::FRIENDS],
    /// Each friend in the hospital: until when by the game's clock, else 0 (saved).
    ward: [i64; chat::FRIENDS],
    cal: Wear,
    /// The hook's next step (100 ms apart).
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
    /// Rooms ms the player last fired, and who he then had his gun on.
    he_fired_at: u64,
    his_target: Option<([u64; 2], u64)>,
    /// When somebody last fought him or his friends.
    foes_at: u64,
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

pub(crate) fn is_mod_actor(ped: [u64; 2]) -> bool {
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
            hired: [None; CAP],
            friend_waits: [false; chat::FRIENDS],
            ward: [0; chat::FRIENDS],
            cal: Wear::default(),
            hook_at: 0,
            notice: None,
            notices: Vec::new(),
            bodies: [Body::none(); CAP],
            reload: false,
            group: [0; 2],
            groups_ranged: Vec::new(),
            group_made: None,
            he_fired_at: 0,
            his_target: None,
            foes_at: 0,
            away_until: 0,
            away_why: "",
            away: false,
            away_check: switch("LARP_GUARDS_AWAY").as_deref() != Some("0"),
            assist_at: 0,
            step_at: 0,
            log_every: switch("LARP_GUARDS_LOG").and_then(|v| v.parse::<u64>().ok()).unwrap_or(0) * 1000,
            log_at: 0,
            shots: switch("LARP_GUARDS_SHOTS").as_deref() == Some("1"),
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
            "guards: {}; kills {:?}, hostiles {:?}, looks {:?}, log every {} s, recipe {:?}, models {:?}",
            if enabled() { "on" } else { "off (LARP_GUARDS=0)" },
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

    fn waits(&self, slot: usize) -> bool {
        slot >= HIRED && self.friend_waits[slot - HIRED]
    }
}

fn with_state<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut g = STATE.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(State::new))
}

// ---------------------------------------------------------------------------
// The phone's side.

/// The state's lines for the save being written: one per friend with him,
/// `g <slot> <tier>`.
pub(crate) fn save_lines() -> Vec<String> {
    let g = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let Some(s) = g.as_ref() else { return Vec::new() };
    let mut lines = lines_of(&s.hired);
    lines.extend(chat::save_lines(&s.friend_waits));
    lines.extend(ward_lines(&s.ward));
    if s.cal.keeps != 0 {
        lines.push(format!("wear cal {:08x}", s.cal.keeps));
    }
    lines
}

fn lines_of(hired: &[Option<usize>; CAP]) -> Vec<String> {
    (HIRED..CAP).filter_map(|i| hired[i].map(|t| format!("g {} {} # {}", i + 1, t + 1, TIERS[t].name))).collect()
}

/// Who is with him by `lines` (a save's state). The hired units of before are
/// gone, without a cent taken (the owner's word, 2026-12-24).
fn parse_lines(lines: &[String]) -> [Option<usize>; CAP] {
    let mut hired = [None; CAP];
    for w in crate::modsave::tagged(lines, "g") {
        // (Mandy was one of the three before she had a slot of her own.)
        if w.first().is_some_and(|x| x.parse::<usize>().is_ok()) && let Some(t) = w.get(1).and_then(|d| d.parse::<usize>().ok()).filter(|t| (HIRED + 1..=CAP).contains(t)) {
            hired[t - 1] = Some(t - 1);
        }
    }
    hired
}

fn ward_lines(ward: &[i64; chat::FRIENDS]) -> Vec<String> {
    ward.iter().enumerate().filter(|w| *w.1 != 0).map(|(i, until)| format!("ill {i} {until}")).collect()
}

/// Who is in the hospital by a save's lines, and until when. (Not the "ward"
/// lines of dev250: it sent friends there for nothing.)
fn warded(lines: &[String]) -> [i64; chat::FRIENDS] {
    let mut ward = [0; chat::FRIENDS];
    for w in crate::modsave::tagged(lines, "ill") {
        if let (Some(i), Some(until)) = (w.first().and_then(|i| i.parse::<usize>().ok()).filter(|&i| i < chat::FRIENDS), w.get(1).and_then(|t| t.parse().ok())) {
            ward[i] = until;
        }
    }
    ward
}

/// Whether one there until `until` is out again (a clock set back counts too:
/// nobody stays longer than that).
pub(super) fn discharged(until: i64, clock: i64) -> bool {
    clock != 0 && (clock >= until || until - clock > WARD_S)
}

/// The outfit Cal keeps, by a save's lines.
fn worn(lines: &[String]) -> u32 {
    crate::modsave::tagged(lines, "wear").find(|w| w.first() == Some(&"cal")).and_then(|w| u32::from_str_radix(w.get(1)?, 16).ok()).unwrap_or(0)
}

/// The state of the save loaded: its guards (made anew near the player).
pub(crate) fn restore(lines: &[String]) {
    let hired = parse_lines(lines);
    let friend_waits = chat::restore(lines);
    with_state(|s| {
        s.friend_waits = friend_waits;
        s.ward = warded(lines);
        s.cal = Wear { keeps: worn(lines), ..Wear::default() };
        s.hired = hired;
        s.reload = true;
        tracing::info!("guards: state restored: {:?}", hired.iter().flatten().map(|&t| TIERS[t].name).collect::<Vec<_>>());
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
    s.hook_at = now + 100;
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

/// # Safety
/// As `call`.
unsafe fn swims(image: usize, ped: [u64; 2]) -> bool {
    // SAFETY: by contract.
    image + SWIMMING != 0 && yes(unsafe { call(image + SWIMMING, &[ped[0], ped[1]]) })
}

/// Whom the mod made companions, and of whom.
static COMPANIONS: Mutex<Vec<([u64; 2], [u64; 2])>> = Mutex::new(Vec::new());

/// Gives this person the part companions need and tells whether he has it.
/// People get it only when they are first made companions (dev246 only
/// looked, so it always said no). Making one without it a companion could
/// stop the game: it writes to the part unasked when he is the first one
/// [D: 0x39a6cb0].
///
/// # Safety
/// As `call`, for somebody who exists.
unsafe fn can_be_companion(image: usize, ped: [u64; 2]) -> bool {
    let (resolve, part, give) = (image + PED_RESOLVE, image + COMPANION_PART, image + COMPANION_GIVE);
    let same = |at: usize, bytes: &[u8]| at != 0 && read(at, bytes.len()).is_some_and(|b| b == bytes);
    if !crate::modaddr::resolving() || !same(resolve, &PED_RESOLVE_BYTES) || !same(part, &COMPANION_PART_BYTES) || !same(give, &COMPANION_GIVE_BYTES) {
        tracing::info!("guards: no companions: the game's functions for them are not as measured");
        return false;
    }
    // SAFETY: the functions checked just now; the first reads our handle.
    unsafe {
        let resolve: extern "win64" fn(*const u64) -> usize = std::mem::transmute(resolve);
        let part: extern "win64" fn(u32) -> usize = std::mem::transmute(part);
        let give: extern "win64" fn(usize) = std::mem::transmute(give);
        let person = resolve(ped.as_ptr());
        let Some(n) = (person != 0).then(|| read(person + 0x9c, 4)).flatten() else { return false };
        let Ok(n) = <[u8; 4]>::try_from(&n[..]) else { return false };
        let n = u32::from_le_bytes(n);
        if part(n) == 0 {
            give(person);
        }
        let has = part(n) != 0;
        if !has {
            tracing::info!("guards: the game gave {ped:x?} no companion part");
        }
        has
    }
}

/// Makes him the player's companion as the game's scripts do; whether he is.
/// The game's own map icon for him stays off: the mod draws one.
///
/// # Safety
/// As `call`, on the maker thread, both exist.
unsafe fn befriend(image: usize, me: [u64; 2], ped: [u64; 2]) -> bool {
    if [FOLLOWER_LINK, FOLLOWER_UNLINK, ARE_COMPANIONS].iter().any(|&n| image + n == 0) {
        return false;
    }
    // SAFETY: by contract, throughout.
    unsafe {
        if !can_be_companion(image, me) || !can_be_companion(image, ped) {
            return false;
        }
        // (Of the other lead before, if he was.)
        part_ways(image, ped);
        call(image + FOLLOWER_LINK, &[ped[0], ped[1], me[0], me[1], 1, 0]);
        call(image + BUDDY_MODE, &[ped[0], ped[1], 0]);
        let mut all = COMPANIONS.lock().unwrap_or_else(|e| e.into_inner());
        all.retain(|c| exists(image, c.0));
        all.push((ped, me));
        companions(image, me, ped)
    }
}

/// # Safety
/// As `call`.
unsafe fn companions(image: usize, me: [u64; 2], ped: [u64; 2]) -> bool {
    // SAFETY: by contract.
    image + ARE_COMPANIONS != 0 && yes(unsafe { call(image + ARE_COMPANIONS, &[ped[0], ped[1], me[0], me[1]]) })
}

/// Undoes `befriend`, before he waits, goes or is deleted, so that no story
/// script finds him at the player's side.
///
/// # Safety
/// As `call`, on the maker thread.
unsafe fn part_ways(image: usize, ped: [u64; 2]) {
    let mut all = COMPANIONS.lock().unwrap_or_else(|e| e.into_inner());
    let Some(k) = all.iter().position(|c| c.0 == ped) else { return };
    let (_, of) = all.swap_remove(k);
    // SAFETY: by contract.
    unsafe {
        if exists(image, ped) && exists(image, of) && companions(image, of, ped) {
            call(image + FOLLOWER_UNLINK, &[ped[0], ped[1], of[0], of[1], 1, 1]);
        }
    }
}

/// Deleted at once (the calling script takes him first).
///
/// # Safety
/// As `call`, on the maker thread.
unsafe fn delete(image: usize, ped: [u64; 2]) {
    // SAFETY: by contract; the native writes 16 bytes at the handle's address.
    unsafe {
        part_ways(image, ped);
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
        part_ways(image, ped);
        let mut h = ped;
        call(image + NO_LONGER_NEEDED, &[h.as_mut_ptr() as u64]);
    }
}

/// Returning a former employee to ambient AI can restore a hostile
/// faction right beside the player. Keep him friendly until removal.
///
/// # Safety
/// Call on the maker thread, for a live guard created by this slot.
unsafe fn retire(image: usize, ped: [u64; 2]) -> bool {
    unsafe {
        call(image + REMOVE_FROM_GROUP, &ped);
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

/// Nobody made or taken away at `at` (the ground's height) is seen: behind the
/// camera, or a wall before both his chest and his head. `pos` is the player's.
/// Not known counts as seen.
///
/// # Safety
/// As `call`.
pub(super) unsafe fn unseen(image: usize, pos: [f32; 3], at: [f32; 3]) -> bool {
    // SAFETY: by contract, throughout; rays against the map only.
    unsafe {
        if image + CAMERA_ROT != 0 {
            let yaw = unplace(&call(image + CAMERA_ROT, &[2]))[2];
            let yaw = if yaw.abs() > std::f32::consts::TAU + 0.01 { yaw.to_radians() } else { yaw };
            if yaw.is_finite() && behind(yaw, pos, at) {
                return true;
            }
        }
        // (The camera is over his shoulder: from there, a bit high.)
        [1.0, 1.8].iter().all(|h| ray(image, [pos[0], pos[1], pos[2] + 1.2], [at[0], at[1], at[2] + h], 1).is_some())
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

/// Hits and being run into don't throw him down.
///
/// # Safety
/// As `call`, on the maker thread; he exists.
pub(super) unsafe fn stands_firm(image: usize, p: [u64; 2]) {
    if image + RAGDOLL_BLOCKS != 0 {
        // SAFETY: by contract.
        unsafe { call(image + RAGDOLL_BLOCKS, &[p[0], p[1], STANDS_FIRM]) };
    }
    for native in NOT_PUSHED {
        if image + native != 0 {
            // SAFETY: by contract.
            unsafe { call(image + native, &[p[0], p[1], 0]) };
        }
    }
}

/// A man who guards a door (shopdoormen.rs): as a hired one, but he belongs to
/// no group and keeps his place. `share` of his model's health; how much it is.
///
/// # Safety
/// As `stands_firm`.
pub(super) unsafe fn doorman(image: usize, p: [u64; 2], share: f32, pistol: bool) -> i32 {
    // SAFETY: by contract, throughout.
    unsafe {
        make_ally(image, p);
        call(image + FLEE_ATTRIBUTES, &[p[0], p[1], 0, 0]);
        for (a, on) in [(CA_ALWAYS_FIGHT, 1), (CA_DISABLE_FLEE, 1), (CA_ALWAYS_FLEE, 0), (CA_USE_COVER, 1), (CA_EQUIP_BEST, 1)] {
            call(image + COMBAT_ATTR, &[p[0], p[1], a, on]);
        }
        call(image + COMBAT_ABILITY, &[p[0], p[1], 2]);
        call(image + ACCURACY, &[p[0], p[1], 60]);
        if image + SHOOT_RATE != 0 {
            call(image + SHOOT_RATE, &[p[0], p[1], 1000]);
        }
        if image + COMBAT_RANGE != 0 && image + COMBAT_MOVEMENT != 0 {
            call(image + COMBAT_RANGE, &[p[0], p[1], 2]);
            call(image + COMBAT_MOVEMENT, &[p[0], p[1], 2]);
        }
        for flag in [PCF_NO_WANTED, PCF_NO_BLAST_REACTION, PCF_NO_SURRENDER, PCF_CANT_WITNESS_CRIMES] {
            call(image + CONFIG_FLAG, &[p[0], p[1], flag, 1]);
        }
        call(image + SUPPRESS_WITNESSES, &[p[0], p[1], 1]);
        call(image + SUPPRESS_REPORTS, &[p[0], p[1], 1]);
        call(image + ALL_IGNORE_CRIMES, &[p[0], p[1], 1]);
        stands_firm(image, p);
        no_robbery_victim(image, p);
        let base = call(image + GET_MAX_HEALTH, &[p[0], p[1], 0])[0] as i32;
        let most = (base.max(100) as f32 * share).round() as i32;
        call(image + SET_MAX_HEALTH, &[p[0], p[1], most as u64]);
        call(image + SET_HEALTH, &[p[0], p[1], most as u64, 0, 0, 0, 0]);
        for lo in if pistol { &[PISTOL, SMG][..] } else { &[PISTOL, SMG, CARBINE][..] } {
            call(image + GIVE_LOADOUT, &[p[0], p[1], u64::from(*lo), u64::from(LOADOUT_STAGE)]);
        }
        call(image + GET_HEALTH, &[p[0], p[1]])[0] as i32
    }
}

/// His wounds are seen to after a fight. What his health was.
///
/// # Safety
/// As `stands_firm`.
pub(super) unsafe fn mended(image: usize, p: [u64; 2]) -> i32 {
    // SAFETY: by contract, throughout.
    unsafe {
        let was = call(image + GET_HEALTH, &p)[0] as i32;
        let most = call(image + GET_MAX_HEALTH, &[p[0], p[1], 0])[0];
        call(image + SET_HEALTH, &[p[0], p[1], most, 0, 0, 0, 0]);
        was
    }
}

/// His gun out for a fight, or away after it.
///
/// # Safety
/// As `stands_firm`.
pub(super) unsafe fn doorman_gun(image: usize, p: [u64; 2], out: bool) {
    // SAFETY: by contract, throughout.
    unsafe {
        if out {
            // (The gun itself comes with the word to fight: given twice at once he
            // lost the one he had.)
            hardened(image, p);
        } else {
            if image + BEHAVIOR_TAG_OFF != 0 {
                call(image + BEHAVIOR_TAG_OFF, &[p[0], p[1], u64::from(TAG_FORCE_ARMED)]);
            }
            call(image + SET_WEAPON, &[p[0], p[1], u64::from(crate::shop::joaat(b"weapon_unarmed")), 1, 0, 0, 0, 4]);
        }
    }
}

/// Whether he fires, what he holds, whether he lies on the ground, his health.
///
/// # Safety
/// As `stands_firm`.
pub(super) unsafe fn how_he_does(image: usize, p: [u64; 2]) -> (bool, u32, bool, i32) {
    // SAFETY: by contract, throughout.
    unsafe {
        (image + IS_SHOOTING != 0 && yes(call(image + IS_SHOOTING, &p)), call(image + HELD_WEAPON, &p)[0] as u32, yes(call(image + IS_RAGDOLL, &p)), call(image + GET_HEALTH, &p)[0] as i32)
    }
}

/// Whether he stands with the player (his side, or a gang that made peace).
///
/// # Safety
/// As `stands_firm`.
pub(super) unsafe fn takes_his_side(image: usize, p: [u64; 2], now: u64) -> bool {
    // SAFETY: by contract.
    let side = unsafe { call(image + GET_REL, &p)[0] as u32 };
    side == REL_PLAYER_ALLY || super::palmer::at_peace(side, now)
}

/// He falls and is left lying, for the game to take away out of sight.
///
/// # Safety
/// As `stands_firm`.
pub(super) unsafe fn falls(image: usize, p: [u64; 2]) {
    // SAFETY: by contract, throughout.
    unsafe {
        if !yes(call(image + DEAD_OR_DYING, &[p[0], p[1], 1])) && image + KNOCK_OUT != 0 {
            call(image + INVINCIBLE, &[p[0], p[1], 1]);
            call(image + BLOCK_EVENTS, &[p[0], p[1], 1]);
            call(image + KNOCK_OUT, &[p[0], p[1], LIES_MS, 0]);
            call(image + KNOCK_TIME, &[p[0], p[1], LIES_MS]);
        }
        let mut h = p;
        call(image + NO_LONGER_NEEDED, &[h.as_mut_ptr() as u64]);
    }
}

/// A person of the street told to fight: armed by the game's own companions'
/// tag, does not give up, is no robbery's customer. Without these one of them
/// held nothing and ran, whatever the combat attributes said (the owner's log,
/// 2026-12-26).
///
/// # Safety
/// As `call`, on the maker thread; he exists.
pub(super) unsafe fn hardened(image: usize, p: [u64; 2]) {
    // SAFETY: by contract, throughout.
    unsafe {
        for tag in [TAG_ON_MISSION, TAG_FORCE_ARMED] {
            call(image + BEHAVIOR_TAG, &[p[0], p[1], u64::from(tag)]);
        }
        call(image + CONFIG_FLAG, &[p[0], p[1], PCF_NO_SURRENDER, 1]);
        no_robbery_victim(image, p);
        if image + INFINITE_AMMO != 0 {
            call(image + INFINITE_AMMO, &[p[0], p[1], 1]);
        }
    }
}

/// In a fight with empty hands: the best gun he has is put in them; if he has
/// none, he is given one first. What he held, and his best one.
///
/// # Safety
/// As `hardened`.
pub(super) unsafe fn draws(image: usize, p: [u64; 2]) -> (u32, u32) {
    // SAFETY: by contract, throughout.
    unsafe {
        let best = || call(image + BEST_WEAPON, &[p[0], p[1], 0, 1])[0] as u32;
        let held = call(image + HELD_WEAPON, &[p[0], p[1]])[0] as u32;
        let bare = crate::shop::joaat(b"weapon_unarmed");
        if held != 0 && held != bare {
            return (held, held);
        }
        if [0, bare].contains(&best()) {
            for loadout in [HOSTILE_LOADOUT, PISTOL] {
                call(image + GIVE_LOADOUT, &[p[0], p[1], u64::from(loadout), u64::from(LOADOUT_STAGE)]);
            }
        }
        let gun = best();
        if ![0, bare].contains(&gun) {
            call(image + SET_WEAPON, &[p[0], p[1], u64::from(gun), 1, 0, 0, 0, 4]);
        }
        (held, gun)
    }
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

/// The player's robberies leave this one out: he is with the robber, not one
/// of the customers.
///
/// # Safety
/// As `call`, on the maker thread.
unsafe fn no_robbery_victim(image: usize, p: [u64; 2]) {
    if image + ROBBERY_IGNORES != 0 {
        // SAFETY: by contract.
        unsafe { call(image + ROBBERY_IGNORES, &[p[0], p[1], 1]) };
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
        call(image + CONFIG_FLAG, &[p[0], p[1], PCF_NO_SURRENDER, 1]);
        stands_firm(image, p);
        no_robbery_victim(image, p);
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
            s.bodies[i].forced = true;
        }
        let base = call(image + GET_MAX_HEALTH, &[p[0], p[1], 0])[0] as i32;
        let own = ((base.max(100) as f32) * tier.health * if tier.friend { FRIEND_HEALTH } else { 1.0 }).round() as i32;
        // A friend is never killed: he has far more than his own, and is out
        // cold once he has lost what is his.
        let most = if tier.friend { own * SPARE } else { own };
        call(image + SET_MAX_HEALTH, &[p[0], p[1], most as u64]);
        // Beside the player's boat they swim, and drowned bit by bit.
        for time in [TIME_IN_WATER, TIME_UNDER_WATER] {
            if image + time != 0 {
                call(image + time, &[p[0], p[1], f(NEVER_DROWNS_S)]);
            }
        }
        call(image + SET_HEALTH, &[p[0], p[1], most as u64, 0, 0, 0, 0]);
        let health = call(image + GET_HEALTH, &[p[0], p[1]])[0] as i32;
        if tier.friend {
            let max = call(image + GET_MAX_HEALTH, &[p[0], p[1], 0])[0] as i32;
            let fit = Fit { most, max, health, ..Fit::none() };
            s.bodies[i].fit = fit;
            s.bodies[i].floor = fit.floor();
        }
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
            tracing::info!("guards: the player is in {}: the guards wait there", ["", "a home", "his yacht", "", "a business's room"][usize::from(place)]);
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
        // (Four looks a second: once a second missed most of his shots.)
        if image + IS_SHOOTING != 0 && s.bodies.iter().any(|b| b.here == Here::Yes) && yes(call(image + IS_SHOOTING, &[me[0], me[1]])) {
            s.he_fired_at = now;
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
            let unpin = |h: *mut u64| crate::shoprooms::pins::let_go(image, h);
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
                } else if !retire(image, b.ped) {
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
                if i >= HIRED && ok && exists(image, b.ped) && hurt(image, s, i, now) {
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
                    return;
                }
                if !ok {
                    delete(image, b.ped);
                    tracing::info!("guards: guard {} taken away (home, yacht, club, mission, load or the player down)", i + 1);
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

/// Friends do not die: one who is shot down goes to the hospital and is no
/// longer with him (the owner's word, 2026-12-28); he can be asked again once
/// out. True when that happened now.
///
/// # Safety
/// As `call`, on the maker thread, for a body that exists.
unsafe fn hurt(image: usize, s: &mut State, i: usize, now: u64) -> bool {
    let b = s.bodies[i];
    let p = b.ped;
    // SAFETY: by contract, throughout.
    unsafe {
        let dead = yes(call(image + DEAD_OR_DYING, &[p[0], p[1], 1]));
        let health = call(image + GET_HEALTH, &[p[0], p[1]])[0] as i32;
        let max = call(image + GET_MAX_HEALTH, &[p[0], p[1], 0])[0] as i32;
        if !dead && b.fit.changed(max, health, now) {
            let mut fit = b.fit;
            fit.times += 1;
            if fit.times <= FITS {
                call(image + SET_MAX_HEALTH, &[p[0], p[1], fit.most as u64]);
                call(image + SET_HEALTH, &[p[0], p[1], fit.most as u64, 0, 0, 0, 0]);
            }
            fit.max = call(image + GET_MAX_HEALTH, &[p[0], p[1], 0])[0] as i32;
            fit.health = call(image + GET_HEALTH, &[p[0], p[1]])[0] as i32;
            s.bodies[i].fit = fit;
            s.bodies[i].floor = fit.floor();
            if fit.times <= FITS {
                tracing::info!("guards: {}: the game changed his health to {health} of {max}; set again, reads {} of {}, down under {}", TIERS[b.tier].name, fit.health, fit.max, fit.floor());
            }
            return false;
        }
        if !dead && (b.floor == 0 || health >= b.floor) {
            return false;
        }
        let rides = vehicle_of(image, p).is_some();
        tracing::info!("guards: {} is down (health {health} of {}, dead {dead}, in a car {rides}, swimming {}): to the hospital", TIERS[b.tier].name, b.floor, swims(image, p));
        call(image + REMOVE_FROM_GROUP, &p);
        if rides && !dead {
            // (Nobody lies down in a seat.)
            delete(image, p);
        } else {
            // He lies there until the game takes him away out of sight.
            if !dead && image + KNOCK_OUT != 0 {
                call(image + INVINCIBLE, &[p[0], p[1], 1]);
                call(image + BLOCK_EVENTS, &[p[0], p[1], 1]);
                call(image + KNOCK_OUT, &[p[0], p[1], LIES_MS, 0]);
                call(image + KNOCK_TIME, &[p[0], p[1], LIES_MS]);
            }
            let_go(image, p);
        }
    }
    let friend = i - HIRED;
    s.bodies[i] = Body::none();
    s.hired[i] = None;
    s.friend_waits[friend] = false;
    // (The clock is read before every step.)
    s.ward[friend] = EPOCH.load(std::sync::atomic::Ordering::Relaxed) + WARD_S;
    chat::warded(friend);
    s.say(format!("{} is hurt and on the way to the hospital.", chat::name(friend)));
    true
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
                let pin = |h: *mut u64, t: u64| crate::shoprooms::pins::hold(image, h, t);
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
            if w != 0 && w != crate::shop::joaat(b"weapon_unarmed") {
                s.bodies[i].gun = w;
            }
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
        stow(image, s, i, now);
        if s.waits(i) {
            s.bodies[i].regroup = Regroup::NEW;
            if !b.told_wait {
                part_ways(image, p);
                call(image + REMOVE_FROM_GROUP, &[p[0], p[1]]);
                call(image + CLEAR_TASKS, &[p[0], p[1], 1, 0]);
                call(image + STAND_STILL, &[p[0], p[1], u64::from(u32::MAX)]);
                let pose = switch("LARP_GUARDS_WAIT_POSE").map_or(WAIT_POSE, |n| crate::shop::joaat(n.trim().as_bytes()));
                call(image + SCENARIO_IN_PLACE, &[p[0], p[1], u64::from(pose), 0, 1, 0, u64::from((-1.0f32).to_bits()), 0]);
                let bm = &mut s.bodies[i];
                bm.told_wait = true;
                bm.member = false;
                bm.companion = false;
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
        // He does not run from trouble, nor kneel with fear in a robbery.
        if image + FLEEING != 0 {
            let flees = yes(call(image + FLEEING, &[p[0], p[1]]));
            let kneels = image + INTIMIDATED != 0 && yes(call(image + INTIMIDATED, &[p[0], p[1]]));
            match s.bodies[i].nerve.step(flees || kneels, now) {
                Steady::Stop => {
                    let rides = vehicle_of(image, p).is_some();
                    call(image + BLOCK_EVENTS, &[p[0], p[1], 1]);
                    if kneels && image + EASE_INTIMIDATED != 0 {
                        call(image + EASE_INTIMIDATED, &[p[0], p[1], 1]);
                    }
                    // (Out of a car his tasks are his seat's: left alone.)
                    // In a fight he is put back into it: told to come along instead,
                    // DWNPLY stood among fifteen of them and never fired ("why
                    // didnt downplay fire", the owner, 2026-12-31 22:26 UTC).
                    let foe = b.foe;
                    let fights = !rides && !b.held && s.foes_at != 0 && now < s.foes_at + 3_000 && foe != [0; 2] && exists(image, foe) && !yes(call(image + DEAD_OR_DYING, &[foe[0], foe[1], 1]));
                    if fights {
                        call(image + CLEAR_TASKS, &[p[0], p[1], 1, 0]);
                        call(image + COMBAT_PED, &[p[0], p[1], foe[0], foe[1], 0, 0, u64::from(u32::MAX), 0]);
                        s.bodies[i].pushed_at = now;
                    } else if !rides {
                        call(image + CLEAR_TASKS, &[p[0], p[1], 1, 0]);
                        if d > 4.0 && !b.arrives && my_car.is_none() {
                            follow_task(image, me, p, i, true);
                        }
                    }
                    let n = s.bodies[i].nerve;
                    // (One that will not stop is not told twice a second.)
                    if n.told() {
                        let what = if kneels { "was scared in a robbery" } else { "ran from trouble" };
                        tracing::info!("guards: guard {} ({}) {what}, {d:.0} m off, in a car {rides}: stopped, calm for {} s{}", i + 1, TIERS[b.tier].name, (n.calm_until - now) / 1000, if fights { ", back into the fight" } else { "" });
                    }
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
            if !bare {
                s.bodies[i].gun = held;
                // (Every fight starts with the gun put away: that is no lack of one.)
                s.bodies[i].regun_at = 0;
            }
            // (In places the title names no best weapon of one who holds a
            // submachine gun. Given guns over and over for that, he lost the
            // one he had, ran about and was made anew: Mandy, 2026-12-25. So
            // only here, with bare hands in a fight, and not often.)
            let best = if best != 0 { best } else { b.gun };
            // (In a vehicle he often holds nothing by the title's word. Drawn
            // each second there, he began over and over and hardly fired; and
            // guns are not handed out in one: the owner's log, 2026-12-25.)
            let sits = vehicle_of(image, p).is_some();
            let draws = bare && best != 0 && (!sits || now >= b.draw_at);
            if draws {
                s.bodies[i].draw_at = now + 6_000;
                call(image + SET_WEAPON, &[p[0], p[1], u64::from(best), 1, 0, 0, 0, 4]);
            }
            if bare && !sits && now >= b.regun_at {
                // The first look only sets the time: the gun above may do.
                if b.regun_at != 0 {
                    tracing::info!("guards: guard {} fights with bare hands: guns given again", i + 1);
                    arm(image, p, b.tier, 1);
                }
                s.bodies[i].regun_at = now + if b.regun_at == 0 { 4_000 } else { 30_000 };
            }
            if image + INFINITE_AMMO != 0 && best != 0 {
                call(image + INFINITE_AMMO, &[p[0], p[1], 1]);
            }
            // (Told when it changes, not each second.)
            if draws || s.bodies[i].fights_with != held {
                s.bodies[i].fights_with = held;
                tracing::info!("guards: guard {} fights: held {held:08x}, best {best:08x}{}", i + 1, if draws { ", drawn now" } else { "" });
            }
        }
        // In the group (checked each second; joined again if out).
        if now >= b.group_check_at {
            s.bodies[i].group_check_at = now + 1000;
            no_robbery_victim(image, p);
            // A friend first becomes the player's companion: that puts him in
            // the group too, a moment later.
            if i >= HIRED && !s.has("nogroup") && !s.has("nolink") {
                let mut is = companions(image, me, p);
                if !is && b.links_failed < 3 {
                    is = befriend(image, me, p);
                    s.bodies[i].links_failed = if is { 0 } else { b.links_failed + 1 };
                    tracing::info!("guards: guard {} ({}) as the game's own companion: {is}", i + 1, TIERS[b.tier].name);
                    if is {
                        s.bodies[i].fit.settles = now + SETTLES_MS;
                        s.bodies[i].companion = true;
                        return;
                    }
                }
                s.bodies[i].companion = is;
            }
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
        let behind = left_behind(s.bodies[i].companion, d);
        if s.bodies[i].regroup.due(now, behind, || {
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
                if retire(image, p) {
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
            let rate = if my_car.is_none() && his_car.is_none() { hurry(behind) } else { 1.0 };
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
                    if !std::mem::replace(&mut s.bodies[i].seatless, true) {
                        tracing::info!("guards: guard {} finds no free seat of {seats} in the player's car ({d:.0} m, swimming {})", i + 1, swims(image, p));
                    }
                    return;
                };
                // Out of the water straight into the boat: they climb aboard
                // too slowly for one that moves.
                if now >= since + 1_000 && swims(image, p) {
                    call(image + INTO_VEHICLE, &[p[0], p[1], v[0], v[1], seat as u64]);
                    tracing::info!("guards: guard {} taken out of the water into seat {seat} ({d:.0} m away)", i + 1);
                    s.bodies[i].seat = Some(seat);
                    return;
                }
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
                // (Held back from a fight he doesn't mind the group's call.)
                if now < since + if b.held { 500 } else { 3000 } {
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
                    bm.seatless = false;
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

/// Whether he is told now to put the gun away: `trouble` keeps it out a while,
/// and one who draws it again each time is told less and less.
fn stows(b: &mut Body, trouble: bool, armed: bool, now: u64) -> bool {
    if trouble {
        (b.alert_until, b.stowed, b.stow_at) = (now + ALERT_MS, 0, 0);
        return false;
    }
    if !armed || now < b.alert_until || now < b.stow_at {
        return false;
    }
    b.stowed += 1;
    b.stow_at = now + if b.stowed < 4 { 3_000 } else { 15_000 };
    true
}

/// "followers shouldnt idle with guns out" (the owner, 2026-12-31 17:09 UTC):
/// with no trouble about, his hands are empty. (A loadout puts the gun in them.)
///
/// # Safety
/// As `behave`.
unsafe fn stow(image: usize, s: &mut State, i: usize, now: u64) {
    let b = s.bodies[i];
    if now < b.look_at || b.arm_at != 0 {
        return;
    }
    s.bodies[i].look_at = now + 1_000;
    // SAFETY: by contract, throughout.
    unsafe {
        let p = b.ped;
        let recent = |at: u64| at != 0 && now < at + ALERT_MS;
        let trouble = !b.held && (recent(b.fired_at) || recent(b.told_at) || recent(s.he_fired_at) || yes(call(image + IN_COMBAT, &[p[0], p[1], 0, 0])));
        if b.held && s.bodies[i].alert_until > now {
            s.bodies[i].alert_until = now;
        }
        // The tag that arms him is for a fight only: with it on he drew again
        // three seconds after each time (Mandy, the owner's log of dev341).
        if trouble != b.forced && image + BEHAVIOR_TAG_OFF != 0 && !s.has("noarmed") && (trouble || now >= b.alert_until) {
            call(image + if trouble { BEHAVIOR_TAG } else { BEHAVIOR_TAG_OFF }, &[p[0], p[1], u64::from(TAG_FORCE_ARMED)]);
            s.bodies[i].forced = trouble;
            (s.bodies[i].stowed, s.bodies[i].stow_at) = (0, 0);
            tracing::info!("guards: guard {}: {}", i + 1, if trouble { "trouble, gun out" } else { "calm, no gun needed" });
        }
        let bare = crate::shop::joaat(b"weapon_unarmed");
        let held = if trouble || vehicle_of(image, p).is_some() { 0 } else { call(image + HELD_WEAPON, &[p[0], p[1]])[0] as u32 };
        if stows(&mut s.bodies[i], trouble, held != 0 && held != bare, now) {
            // (What he fights with next, if the title names no best one.)
            s.bodies[i].gun = held;
            call(image + SET_WEAPON, &[p[0], p[1], u64::from(bare), 1, 0, 0, 0, 4]);
            if s.bodies[i].stowed > 1 && image + HOLSTER != 0 {
                call(image + HOLSTER, &[p[0], p[1], 2, 0]);
            }
            if s.bodies[i].stowed <= 4 {
                tracing::info!("guards: guard {} puts {held:08x} away, nothing goes on", i + 1);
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

/// One who has not fired is put on to somebody again only after so long: told
/// every four seconds, each time to whoever was nearest then, he began his aim
/// anew each time (DWNPLY, five times in 17 s and not one shot, 2026-12-31).
const PUSH_MS: u64 = 9_000;

/// Whom one at `at` fights: the one he is on to as long as that one is in it,
/// else the nearest.
pub(super) fn foe_of(foe: [u64; 2], all: &[([u64; 2], [f32; 3])], at: [f32; 3]) -> Option<([u64; 2], [f32; 3])> {
    all.iter().find(|a| a.0 == foe).or_else(|| all.iter().min_by(|a, c| dist(a.1, at).total_cmp(&dist(c.1, at)))).copied()
}

/// Guard `i` in a fight: one who has not fired for a while is put on to the
/// nearest of them again; in the player's car he shoots out of it.
///
/// # Safety
/// As `call`, on the maker thread.
unsafe fn press(image: usize, my_car: Option<[u64; 2]>, s: &mut State, i: usize, attackers: &[([u64; 2], [f32; 3])], now: u64) {
    let b = s.bodies[i];
    if b.here != Here::Yes || b.boards || b.arm_at != 0 || image + IS_SHOOTING == 0 {
        return;
    }
    // SAFETY: by contract, throughout.
    unsafe {
        let p = b.ped;
        let at = coords(image, p);
        let rides = my_car.is_some() && vehicle_of(image, p) == my_car;
        let Some((target, tp)) = foe_of(b.foe, attackers, at) else { return };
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
        if now < b.fired_at + 2_500 || now < b.pushed_at + if rides { 4_000 } else { PUSH_MS } || !rides && now < b.told_at + PUSH_MS {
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
        (s.bodies[i].pushed_at, s.bodies[i].foe) = (now, target);
        let held = call(image + HELD_WEAPON, &[p[0], p[1]])[0] as u32;
        let floored = yes(call(image + IS_RAGDOLL, &[p[0], p[1]]));
        tracing::info!("guards: guard {} had not fired: put on to one {:.0} m off{}, held {held:08x}, on the ground {floored}, health {}", i + 1, dist(tp, at), if rides { ", out of the car" } else { "" }, call(image + GET_HEALTH, &[p[0], p[1]])[0] as i32);
    }
}

/// The game's clock, as last read here.
pub(super) fn clock() -> i64 {
    EPOCH.load(std::sync::atomic::Ordering::Relaxed)
}

pub(super) const IS_PLAYER: Addr = Addr(0x4bc_fb50);
/// IS_PLAYER_FREE_AIMING_AT_ENTITY and IS_PLAYER_TARGETTING_ENTITY (player,
/// entity 2, flag), as in shophits.rs.
const HE_AIMS_AT: [Addr; 2] = [Addr(0xf000_0001), Addr(0xf000_0002)];
/// Whom he fires at stays his friends' business this long.
const HIS_FIGHT_MS: u64 = 8_000;

/// How far off a friend takes up a fight, on foot and with the player in a car.
const FRIENDS_FIGHT_M: f32 = 70.0;

/// So long after his own last shot his people still fire at cops.
const HIS_SHOOTOUT_MS: u64 = 15_000;

/// Whether his people may fire at the police: only in a shootout he is in
/// himself, and only while they see him. ("mandy seems too trigger happy like
/// she shoots cops even though they dont know what i look like", "she gives my
/// position away", the owner, 2026-12-31 18:28 UTC: 3 s after a star for
/// speeding she was told to fire out of the car, and it was two.)
fn starts_it(fired_at: u64, stars: i32, seen: bool, now: u64) -> bool {
    fired_at != 0 && now < fired_at + HIS_SHOOTOUT_MS && (stars == 0 || seen)
}

/// The one he has his gun on while he fires, kept for a few seconds.
///
/// # Safety
/// As `call`, on the maker thread.
unsafe fn his_target(image: usize, people: &[([u64; 2], [f32; 3])], s: &mut State, now: u64) -> Option<[u64; 2]> {
    if s.he_fired_at != 0 && now < s.he_fired_at + 1_200 && crate::modaddr::resolving() {
        // SAFETY: by contract.
        let on = people.iter().find(|(h, _)| HE_AIMS_AT.iter().any(|&native| image + native != 0 && yes(unsafe { call(image + native, &[0, h[0], h[1], 0]) })));
        if let Some((h, _)) = on {
            s.his_target = Some((*h, now + HIS_FIGHT_MS));
        }
    }
    s.his_target = s.his_target.filter(|t| now < t.1);
    s.his_target.map(|t| t.0)
}

/// Anyone in combat with the player within 50 m is given to every guard not
/// already fighting (once a second). His friends go further: within 70 m,
/// also for those who fight one of them, and for the one he fires at himself
/// (twice a second while there is a fight). As `call`, on the maker thread.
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
        let friends: Vec<[u64; 2]> = s.bodies[HIRED..].iter().filter(|b| b.here == Here::Yes).map(|b| b.ped).collect();
        let near = if my_car.is_some() { 90.0 } else { 50.0 };
        let people: Vec<([u64; 2], [f32; 3])> = people_within(image, pos, if friends.is_empty() { near } else { near.max(FRIENDS_FIGHT_M) })
            .into_iter()
            .filter(|(h, _, _)| !ours.contains(h) && *h != me)
            // (Himself, when he has just been put somewhere else.)
            .filter(|(h, _, _)| !yes(call(image + IS_PLAYER, &[h[0], h[1]])))
            // (One who has been made to know the owner of the place.)
            .filter(|(h, _, _)| call(image + GET_REL, &[h[0], h[1]])[0] as u32 != REL_PLAYER_ALLY)
            .filter(|(h, _, _)| !super::palmer::at_peace(call(image + GET_REL, &[h[0], h[1]])[0] as u32, now))
            .filter(|(h, _, _)| !yes(call(image + DEAD_OR_DYING, &[h[0], h[1], 1])))
            .map(|(h, _, p)| (h, p))
            .collect();
        let target = if friends.is_empty() { None } else { his_target(image, &people, s, now) };
        let (stars, seen) = super::police::stands();
        let joins = starts_it(s.he_fired_at, stars, seen, now);
        let cop = |h: [u64; 2]| image + super::police::IS_COP.0 != 0 && yes(call(image + super::police::IS_COP, &[h[0], h[1]]));
        // Those against him, and for his friends the wider list.
        let (mut attackers, mut foes) = (Vec::new(), Vec::new());
        for (h, p) in people {
            if !joins && cop(h) {
                continue;
            }
            let fights = yes(call(image + IN_COMBAT, &[h[0], h[1], 0, 0]));
            let against_him = fights && yes(call(image + IN_COMBAT, &[h[0], h[1], me[0], me[1]]));
            if against_him && dist(p, pos) <= near {
                attackers.push((h, p));
            }
            if against_him || target == Some(h) || fights && friends.iter().any(|f| yes(call(image + IN_COMBAT, &[h[0], h[1], f[0], f[1]]))) {
                foes.push((h, p));
            }
        }
        if !foes.is_empty() || !attackers.is_empty() {
            s.foes_at = now;
        }
        if !friends.is_empty() && !foes.is_empty() {
            s.assist_at = now + 500;
        }
        // By themselves they would take his side against the cops too: they mind
        // nothing that goes on while he is wanted and doesn't shoot, and what
        // they began ends.
        let hold = stars > 0 && !joins;
        for i in 0..CAP {
            let b = s.bodies[i];
            if b.here != Here::Yes || b.boards || b.told_wait || !hold && !b.held {
                continue;
            }
            if hold != b.held {
                tracing::info!("guards: guard {}: {}", i + 1, if hold { "holds fire, the police are his business" } else { "free to fight again" });
            }
            s.bodies[i].held = hold;
            call(image + BLOCK_EVENTS, &[b.ped[0], b.ped[1], u64::from(hold)]);
            if hold && foes.is_empty() && attackers.is_empty() && (b.drives_by || yes(call(image + IN_COMBAT, &[b.ped[0], b.ped[1], 0, 0]))) {
                call(image + CLEAR_TASKS, &[b.ped[0], b.ped[1], u64::from(vehicle_of(image, b.ped).is_none()), 0]);
                s.bodies[i].drives_by = false;
                tracing::info!("guards: guard {} stops shooting at the police", i + 1);
            }
        }
        let against = |i: usize| if i >= HIRED { &foes } else { &attackers };
        // The gang of a place that is his now is let be (his guards' last fight
        // with them went on by itself).
        let made_up: Vec<[u64; 2]> = people_within(image, pos, 120.0)
            .into_iter()
            .map(|p| p.0)
            .filter(|h| !ours.contains(h) && super::palmer::at_peace(call(image + GET_REL, &[h[0], h[1]])[0] as u32, now))
            .collect();
        for (i, p) in s.bodies.iter().enumerate().filter(|(_, b)| b.here == Here::Yes).map(|(i, b)| (i, b.ped)) {
            if made_up.iter().any(|h| yes(call(image + IN_COMBAT, &[p[0], p[1], h[0], h[1]]))) {
                call(image + CLEAR_TASKS, &[p[0], p[1], 1, 0]);
                tracing::info!("guards: guard {} lets the gang be: they work for him now", i + 1);
            }
        }
        if attackers.is_empty() && foes.is_empty() {
            for b in s.bodies.iter_mut().filter(|b| b.here == Here::Yes && b.drives_by) {
                b.drives_by = false;
                if vehicle_of(image, b.ped).is_some() {
                    call(image + CLEAR_TASKS, &[b.ped[0], b.ped[1], 0, 0]);
                }
            }
            return;
        }
        for i in 0..CAP {
            press(image, my_car, s, i, against(i), now);
        }
        for i in 0..CAP {
            let b = s.bodies[i];
            if b.here != Here::Yes || b.boards || b.drives_by {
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
            // (The one he fires at himself first, else the nearest.)
            let list = against(i);
            let his = list.iter().find(|f| i >= HIRED && target == Some(f.0));
            let Some((target, tp)) = his.or_else(|| list.iter().min_by(|a, c| dist(a.1, at).total_cmp(&dist(c.1, at)))).copied() else { continue };
            call(image + COMBAT_PED, &[b.ped[0], b.ped[1], target[0], target[1], 0, 0, u64::from(u32::MAX), 0]);
            let clock = EPOCH.load(std::sync::atomic::Ordering::Relaxed);
            let bm = &mut s.bodies[i];
            (bm.told_at, bm.foe) = (now, target);
            // (Nobody can while the game is paused.)
            bm.told += u32::from(clock != b.told_clock);
            bm.told_clock = clock;
            tracing::info!("guards: guard {} told to fight {target:x?} at ({:.1} {:.1} {:.1}), {:.0} m from him; {} in combat with the player, {} the friends' business", i + 1, tp[0], tp[1], tp[2], dist(tp, at), attackers.len(), foes.len());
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
                        let unpin = |h: *mut u64| crate::shoprooms::pins::let_go(image, h);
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
                            let pin = |h: *mut u64, t: u64| crate::shoprooms::pins::hold(image, h, t);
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
            if s.friend_waits.iter().any(|w| *w) { "wait" } else { "follow" },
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
    fn they_leave_the_police_to_him() {
        assert!(!starts_it(0, 1, true, 5_000), "a star for speeding");
        assert!(starts_it(5_000, 2, true, 9_000));
        assert!(!starts_it(5_000, 2, false, 9_000), "he hides");
        assert!(!starts_it(5_000, 2, true, 5_000 + HIS_SHOOTOUT_MS));
    }

    #[test]
    fn the_hospital_is_kept_with_the_save_and_ends() {
        let ward = [0, 5_000 + WARD_S, 0, 9_000, 0];
        assert_eq!(warded(&ward_lines(&ward)), ward);
        assert_eq!(warded(&["ill 9 5".into(), "ill 1 x".into(), "ill".into(), "ward 1 9000".into()]), [0; chat::FRIENDS]);
        let until = 5_000 + WARD_S;
        assert!(!discharged(until, 0) && !discharged(until, 5_000) && !discharged(until, until - 1));
        assert!(discharged(until, until) && discharged(until, 4_999));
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
    fn being_made_a_companion_is_not_being_hurt() {
        let mut fit = Fit { most: 4500, max: 4500, health: 4500, ..Fit::none() };
        assert_eq!(fit.floor(), 4275);
        // The maximum goes with it, or the health alone, a moment after.
        assert!(fit.changed(3000, 3000, 10_000));
        fit.settles = 12_000;
        assert!(fit.changed(4500, 3000, 11_000));
        assert!(!fit.changed(4500, 4500, 11_000));
        // Later a drop is harm, also if the game keeps the lower health.
        assert!(!fit.changed(4500, 4200, 12_000));
        fit = Fit { max: 3000, health: 3000, ..fit };
        assert_eq!(fit.floor(), 2775);
        assert!(!fit.changed(3000, 2700, 12_000));
        // Hired guards have none of this.
        assert!(!Fit::none().changed(500, 300, 0));
    }

    #[test]
    fn a_companion_is_left_to_the_game_until_far_behind() {
        for d in [0.0, 9.0, 12.0, COMPANION_ROOM_M] {
            assert_eq!(left_behind(true, d), 0.0);
            assert_eq!(hurry(left_behind(true, d)), 1.0);
            assert_eq!(left_behind(false, d), d);
        }
        assert_eq!(left_behind(true, 30.0), 30.0);
        assert!(hurry(left_behind(true, 30.0)) > 1.0);
        let mut r = Regroup::NEW;
        assert!(!r.due(1_000, left_behind(true, 15.0), || true));
        assert!(!r.due(2_500, left_behind(true, 15.0), || true));
        assert!(!r.due(3_000, left_behind(true, 30.0), || true));
        assert!(r.due(4_100, left_behind(true, 30.0), || true));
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
    fn friends_have_slots_of_their_own() {
        assert_eq!(TIERS[HIRED..CAP].iter().map(|t| t.name).collect::<Vec<_>>(), ["Mandy", "Cal", "Dunk", "Vicki", "DWNPLY"]);
        assert!(TIERS.iter().enumerate().all(|(i, t)| t.friend == (HIRED..CAP).contains(&i)));
        assert!(TIERS[HIRED..CAP].iter().all(|t| t.loadouts.len() == 2));
        // A save of when she was one of the three, and one with a hired unit: those are gone.
        assert_eq!(parse_lines(&["g 1 4".into(), "g 2 1".into(), "g unit 4 5".into(), "g paid 20441 1".into()]), [None, None, None, Some(3), None, None, None, None]);
        let hired = [None, None, None, None, Some(4), None, Some(6), Some(7)];
        let lines = lines_of(&hired);
        assert_eq!(lines, ["g 5 5 # Cal", "g 7 7 # Vicki", "g 8 8 # DWNPLY"]);
        assert_eq!(parse_lines(&lines), hired);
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
        assert_eq!(TIERS.iter().filter(|t| t.friend).count(), 5);
    }

    #[test]
    fn a_fighter_stays_on_his_man() {
        let all = [([1, 1], [5.0, 0.0, 0.0]), ([2, 2], [2.0, 0.0, 0.0])];
        assert_eq!(foe_of([1, 1], &all, [0.0; 3]).map(|f| f.0), Some([1, 1]));
        assert_eq!(foe_of([3, 3], &all, [0.0; 3]).map(|f| f.0), Some([2, 2]));
        assert_eq!(foe_of([1, 1], &[], [0.0; 3]), None);
    }

    #[test]
    fn guns_are_put_away_when_it_is_calm() {
        let mut b = Body::none();
        assert!(!stows(&mut b, false, false, 1_000));
        assert!(!stows(&mut b, true, true, 1_000) && !stows(&mut b, false, true, 5_000));
        assert!(stows(&mut b, false, true, 9_000) && !stows(&mut b, false, true, 10_000));
        // One who draws it each time is let be, until the next trouble.
        assert!(stows(&mut b, false, true, 12_000) && stows(&mut b, false, true, 15_000) && stows(&mut b, false, true, 18_000));
        assert!(!stows(&mut b, false, true, 30_000) && stows(&mut b, false, true, 33_000));
        assert!(!stows(&mut b, true, true, 34_000) && stows(&mut b, false, true, 42_000));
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
    fn a_friend_who_will_not_get_up_does_not_fill_the_log() {
        let mut n = Nerve::NEW;
        let told = (1..=100).filter(|k| n.step(true, k * 500) == Steady::Stop && n.told()).count();
        assert_eq!(told, 10);
    }

}
