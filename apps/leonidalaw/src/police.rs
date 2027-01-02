//! Harder police (the owner, 2026-12-31: "any ideas on how ot make the po0lice
//! harder", then "1 3. but for a full day 5. getting wasted while chased also",
//! "add more LHP patrol nothing crazy tho", "makes police cars keep up with
//! you in a chase"):
//! - he has to stay hidden longer before the stars go: the game's own time for
//!   it, made longer by the game's own native (VI_SET_WANTED_INCIDENT_ESCAPE_TIME);
//! - (what they know of his car is the game's own business: "just keep the
//!   vanilla car remembrance", the owner, 2026-12-31 17:41 UTC. Ours, of dev325
//!   to dev342, is gone, with the speedometer's red car;)
//! - busted, or dead while wanted: a fine and a part of the cash on him, and the
//!   drugs that are not the empire's (that takes its own: shopempire.rs);
//! - chasing police cars that fall behind get more power till they are close;
//! - the longer they are after him, the more stars, up to three;
//! - now and then a Leonida Highway Patrol car on a fast road;
//! - too fast, or on the wrong side of the road, where a cop sees him: one star
//!   ("make it simple", the owner, 2026-12-31).
//!
//! None of it in a mission. [`hook`] runs on the hook's script thread (from
//! shopbribes.rs, which reads the stars), [`maker_tick`] on the maker's.

use super::alley::{CLEAR_TASKS, DEAD_OR_DYING, DELETE_PED, DOES_EXIST, GET_COORDS, GIVE_LOADOUT, LOADOUT, LOADOUT_STAGE, MISSION_ENTITY};
pub(super) use super::cops::*;
use super::{IS_MODEL_IN_CDIMAGE, call, ray, dist, entity_handle, hits, lottest, people_within, spawn_allowed, staff, unplace, vehicles_near};
use crate::modaddr::Addr;
use crate::shopconfig::{self as cfg, K};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard};

#[path = "stop.rs"]
mod stop;

type Entity = [u64; 2];
type Pos = [f32; 3];

/// VI_SET_WANTED_INCIDENT_ESCAPE_TIME (incident, seconds, bool): below 0 the
/// game's own time counts.
const ESCAPE_TIME: Addr = Addr(0x3e9_1aa0);
/// The game's own lookup, an incident's id (its number, i32) to its record, and
/// what works out the seconds he has to stay hidden for one. Read only (their
/// code); the time a script set is at [`SET_AT`], -1 for none.
const INCIDENT_BY_ID: Addr = Addr(0x139_7390);
const HIDE_SECONDS: Addr = Addr(0xb9_4700);
/// IS_THIS_MODEL_A_BOAT (model); IS_PED_SWIMMING (ped 2).
const IS_BOAT: Addr = Addr(0x4a8_97e0);
/// IS_THIS_MODEL_A_JETSKI: another kind than a boat to the game.
const IS_JETSKI: Addr = Addr(0x4a8_9900);
const SWIMMING: Addr = Addr(0x4bd_1ab0);
const KIND_AT: usize = 0x2b58;
const SET_AT: usize = 0xacd8;
/// REPORT_CRIME (the record's address): as the title's own scripts tell the
/// police of a dangerous driver, by the car alone.
const REPORT_CRIME: Addr = Addr(0x3e8_f370);
const WANTED_THRESHOLD: Addr = Addr(0x3e8_8540);
const WANTED_SCORE: Addr = Addr(0x3e8_8620);
/// What the police know, 2 or 3 for known (ped 2, 0, in an incident, 0, 1, 0):
/// his face, his clothes, his car.
const KNOWN_FACE: Addr = Addr(0x3e8_71c0);
const KNOWN_CLOTHES: Addr = Addr(0x3e8_7270);
const KNOWN_CAR: Addr = Addr(0x3e8_7320);
const LAW_INCIDENT: Addr = Addr(0x3e8_bd00);
/// What a cop who looks at a ped can tell of its face and clothes, and all of
/// their looks go through it (out, ped, cop) [D: title+0x128b90]. It asks how
/// well he sees it, 0 or 1, or 2 for not, and hands that to the second (out,
/// ped, how well, clothes, face), which writes nothing for 2.
const LOOKED: Addr = Addr(0x12_8b90);
const LOOK_OF: Addr = Addr(0x4fd_5630);
/// Puts such a look into what all of the police know (record, look, ped).
const LEARN: Addr = Addr(0x113_f060);
/// Which law faction a car the game sends comes from (wanted record, faction of
/// the order, out, kind of service); the three places that ask it for a car and
/// the models to have ready; the game's list of factions (how many, where).
const SENT_BY: Addr = Addr(0x9a_7200);
/// (Places within functions of the one build `SENT_BY` is known for: the finder
/// takes only whole functions and data.)
const SENT_CARS: [usize; 3] = [0x9a_4e93, 0x9a_4f1a, 0x6c_d97e];
const FACTIONS: [Addr; 2] = [Addr(0xa9e_8ae0), Addr(0xa9e_8ae8)];
/// GET_NUM_MODELS_IN_POPULATION_SET, GET_PED_MODEL_NAME_IN_POPULATION_SET.
const SET_MODELS: Addr = Addr(0x450_08c0);
const SET_MODEL: Addr = Addr(0x450_0a30);
static SENT_BY_WAS: AtomicUsize = AtomicUsize::new(0);
static IMAGE: AtomicUsize = AtomicUsize::new(0);
/// The faction the police cars come from now, in place of the game's; 0: its own.
static SENDS: AtomicU32 = AtomicU32::new(0);
static LOOKED_WAS: AtomicUsize = AtomicUsize::new(0);
static LOOK_OF_AT: AtomicUsize = AtomicUsize::new(0);
static LEARN_WAS: AtomicUsize = AtomicUsize::new(0);
/// The player's ped while he drives too fast to be made out, else 0: only
/// compared.
static A_BLUR: AtomicUsize = AtomicUsize::new(0);

/// Two places ask for his character record to read the criminal profile in it
/// (+0x144, a float: 0 and up is the best of the levels, far below 0 a psycho):
/// whether a suspect may be taken alive, for a psycho never, and then the cop goes
/// straight to the highest answer; and whether the police may step down from that
/// one. Only these two calls get [`PEACEFUL`] for the player: the story, the phone
/// and everyone else read the real record [D: title+0x1147599, title+0x9b0db9].
const TAKEN_ALIVE: Addr = Addr(0x114_7520);
const STAND_DOWN: Addr = Addr(0x9b_0d70);
const CHARACTER_OF_PED: Addr = Addr(0x51c_caf0);
const ASKS: [(Addr, usize); 2] = [(TAKEN_ALIVE, 0x79), (STAND_DOWN, 0x49)];
/// A record of nobody's with a profile of 0; only read.
static PEACEFUL: [u64; 0x30] = [0; 0x30];
static CHARACTER_AT: AtomicUsize = AtomicUsize::new(0);
/// The player's ped while the police are to take him for a peaceful one, else 0:
/// only compared.
static TAKEN_FOR_PEACEFUL: AtomicUsize = AtomicUsize::new(0);
static ASKED_PEACEFUL: AtomicU32 = AtomicU32::new(0);
/// (Told once for each time the stars go.)
static WAS_WANTED: AtomicBool = AtomicBool::new(false);

/// "cops ... always think your criminal profile is peaceful so they dont shoot on
/// sight with low stars they alway try to arrest you" (the owner, 2027-01-02).
fn seems_peaceful(stars: i32, most: i64, vanilla: bool) -> bool {
    !vanilla && most > 0 && i64::from(stars) <= most
}

unsafe extern "win64" fn character(ped: usize) -> usize {
    if ped != 0 && ped == TAKEN_FOR_PEACEFUL.load(Ordering::Acquire) {
        ASKED_PEACEFUL.fetch_add(1, Ordering::Relaxed);
        return PEACEFUL.as_ptr() as usize;
    }
    // SAFETY: the title's own function, called as it was.
    unsafe {
        let was: unsafe extern "win64" fn(usize) -> usize = std::mem::transmute(CHARACTER_AT.load(Ordering::Acquire));
        was(ped)
    }
}

/// # Safety
/// As [`install`].
unsafe fn watch_profile(image: usize) {
    let of = image + CHARACTER_OF_PED;
    if of == 0 || ASKS.iter().any(|(f, _)| image + *f == 0) {
        tracing::info!("police: this build of the game isn't known: his criminal profile counts as it is");
        return;
    }
    // (All of them looked at before one is changed.)
    let mut calls = Vec::new();
    for (f, off) in ASKS {
        let at = image + f + off;
        // SAFETY: inside a whole function of this image.
        let old: [u8; 5] = unsafe { std::ptr::read_unaligned(at as *const [u8; 5]) };
        let to = at.wrapping_add(5).wrapping_add_signed(i32::from_le_bytes([old[1], old[2], old[3], old[4]]) as isize);
        if old[0] != 0xe8 || to != of {
            tracing::warn!("police: the profile is asked for elsewhere in this build: it counts as it is");
            return;
        }
        calls.push((at, old));
    }
    CHARACTER_AT.store(of, Ordering::Release);
    for (at, old) in calls {
        // SAFETY: a call of the function `character` stands in for, before the title runs.
        if let Err(e) = unsafe { larp_loader::call_site(at, &old, character as *const () as usize) } {
            tracing::warn!("police: a place that asks for the profile stays the game's own: {e}");
        }
    }
    tracing::info!("police: at few stars his criminal profile can look peaceful to them");
}
/// Our own report that a trooper sees him runs: it is of the car alone.
static REPORTS: AtomicBool = AtomicBool::new(false);
static LOOKS_LOST: AtomicU32 = AtomicU32::new(0);
/// 20 mph: from there on a cop sees the car, not who is in it.
const BLUR_MPS: f32 = 9.0;
/// SET_DRIVE_TASK_CRUISE_SPEED (ped, m/s).
const CRUISE_SPEED: Addr = Addr(0x44c_2d50);
const DRIVER_AGGRESSION: Addr = Addr(0x4bd_6800);
/// VI_IS_LAW_VEHICLE (car): by its model.
const LAW_CAR: Addr = Addr(0x4a8_9010);
/// TASK_VEHICLE_CHASE (ped, whom, flags), and the flags the title's own scripts
/// give it for the player.
const CHASE: Addr = Addr(0x44c_8f40);
const CHASE_FLAGS: u64 = 2600;
/// SET_VEHICLE_FORWARD_SPEED (car, m/s), GET_ENTITY_HEADING (radians).
const FORWARD_SPEED: Addr = Addr(0x4a9_33c0);
const HEADING: Addr = Addr(0x3c0_9ed0);
/// SET_VEHICLE_SIREN (car 2, bool), lights and sound, as the title's scripts do
/// before a chase; IS_VEHICLE_SIREN_ON (car 2).
const SIREN: Addr = Addr(0x4a9_4780);
const SIREN_ON: Addr = Addr(0x4a8_a7e0);
/// SET_VEHICLE_HAS_MUTED_SIRENS (car 2, bool).
const MUTED: Addr = Addr(0x4a9_3600);
/// REPORT_POLICE_SPOTTED_PLAYER (ped 2, 0): nothing without an incident.
const SPOTTED: Addr = Addr(0x3e8_f3c0);
/// As in shopdrunk.rs: whether his voice has a line (ped 2, hash, bool), says
/// one (ped 2, block*).
const HAS_LINE: Addr = Addr(0x4bf_3580);
const SAY: Addr = Addr(0x4bf_3050);
/// What a cop shouts through the car's speaker, first to last.
const ORDERS: [&[u8]; 5] = [
    b"STOP_VEHICLE_CAR_MEGAPHONE",
    b"STOP_VEHICLE_GENERIC_MEGAPHONE",
    b"STOP_VEHICLE_CAR_WARNING_MEGAPHONE",
    b"STOP_VEHICLE_GENERIC_WARNING_MEGAPHONE",
    b"CHASE_VEHICLE_MEGAPHONE",
];
const REMOVE_MOD_ITEM: Addr = Addr(0x4a8_cf40);
const GET_WANTED: Addr = Addr(0x3e8_85a0);
const BEING_ARRESTED: Addr = Addr(0x3e8_bb00);
const PED_BEING_ARRESTED: Addr = Addr(0x44c_0500);
const FACING: Addr = Addr(0x4bd_03e0);
const VEHICLE_USING: Addr = Addr(0x4bf_5050);
const PED_IN_SEAT: Addr = Addr(0x4a8_5110);
const ENTITY_MODEL: Addr = Addr(0x3c0_a460);
const ENTITY_SPEED: Addr = Addr(0x3c0_a900);
const MODEL_IS_CAR: Addr = Addr(0x4a8_9840);
const CHEAT_POWER: Addr = Addr(0x4a9_2630);
/// MODIFY_VEHICLE_TOP_SPEED (vehicle, percent more; 0 is its own).
const TOP_SPEED: Addr = Addr(0x4a8_be20);
const DRIVER_ABILITY: Addr = Addr(0x4bd_6770);
/// TASK_VEHICLE_DRIVE_WANDER (ped 2, vehicle 2, speed, style, bool).
const DRIVE_WANDER: Addr = Addr(0x44c_9430);
/// SET_ENTITY_AS_NO_LONGER_NEEDED (the handle's address): the game's own from then on.
const LET_GO: Addr = Addr(0x3c1_3010);
const DELETE_VEHICLE: Addr = Addr(0x4a8_0530);
const REQUEST_MODEL: Addr = Addr(0x446_1060);
const MODEL_LOADED: Addr = Addr(0x446_95e0);
const MODEL_RELEASE: Addr = Addr(0x446_0770);
const INTO_VEHICLE: Addr = Addr(0x4bf_8ea0);
const ENGINE_ON: Addr = Addr(0x4a9_3160);
const ADD_MOD_ITEM: Addr = Addr(0x4a7_e390);
const ITEM_IN_SLOT: Addr = Addr(0x4a8_2780);
const APPLY_PRESET: Addr = Addr(0x4a7_e950);

/// GET_TIME_SINCE_PLAYER_DROVE_AGAINST_TRAFFIC (player): ms.
const AGAINST: Addr = Addr(0x450_21e0);
/// _GET_TIME_SINCE_PLAYER_RAN_RED_LIGHT (player): ms; the game's own count
/// (its scripts weigh it with the other driving offences).
const RAN_RED: Addr = Addr(0x450_2360);
/// IS_POINT_ON_ROAD (x, y, z, vehicle).
const ON_ROAD: Addr = Addr(0x445_ff20);

fn percent(key: K) -> f32 {
    cfg::int(key) as f32 / 100.0
}

fn bits(v: f32) -> u64 {
    u64::from(v.to_bits())
}

// ---- 1. Harder to lose, and 5. busted or wasted: on the hook's thread. ----

/// Whether he is being arrested.
///
/// # Safety
/// On a script thread; `me` exists.
pub(crate) unsafe fn arrested(image: usize, me: Entity) -> bool {
    // SAFETY: by contract.
    let yes = |native: Addr, cells: &[u64]| image + native != 0 && unsafe { call(image + native, cells) }[0] & 0xff != 0;
    yes(BEING_ARRESTED, &[me[0], me[1], 1]) || yes(PED_BEING_ARRESTED, &me)
}

/// Said where the game shows what its people say.
///
/// # Safety
/// As [`arrested`].
pub(crate) unsafe fn line(image: usize, text: &str, ms: u32) {
    // SAFETY: by contract.
    unsafe { stop::ticket::line(image, text, ms) }
}

/// So long after the stars went he still died (or was caught) wanted: the game
/// takes them the moment he does.
const STILL_MS: u64 = 4_000;
/// Drugs the empire does not know (as shopempire.rs' OTHER_DRUGS).
const OTHER_DRUGS: [u32; 3] = [0x2344_ad8c, 0xf7e3_4c21, 0x849e_fa14];

struct Caught {
    stars: i32,
    dead: bool,
    at: u64,
    /// The payment out: (its ticket, how much); whether it is over.
    ticket: Option<(u64, u32)>,
    paid: bool,
    tries: u8,
    drugs: usize,
    bag: Option<u64>,
}

struct Hook {
    generation: u64,
    /// The incident and stars a time was set for, that time, and the game's own
    /// it was made from.
    set: Option<(i32, i32, f32, f32)>,
    /// When the time is looked at again.
    hide_at: u64,
    /// The most stars lately, and when he last had one.
    stars: i32,
    wanted_at: u64,
    caught: Option<Caught>,
    /// Dead or caught at the last look, so it is counted once.
    down: bool,
}

static HOOK: Mutex<Hook> = Mutex::new(Hook { generation: 0, set: None, hide_at: 0, stars: 0, wanted_at: 0, caught: None, down: false });

/// How much longer he has to hide, by the stars: the setting for one star, and
/// 25 points more for each further one.
fn longer(stars: i32, set: f32) -> f32 {
    if set <= 1.0 { 1.0 } else { set + 0.25 * (stars.clamp(1, 6) - 1) as f32 }
}

/// What a bust costs: the fine by the stars (`fine` of the built-in one) and a
/// `share` of his cash; never more than half of what he has on him.
fn cost(stars: i32, cash: i64, fine: f32, share: f32) -> u32 {
    const FINES: [f32; 7] = [0.0, 1_000.0, 2_500.0, 6_000.0, 12_000.0, 20_000.0, 30_000.0];
    const SHARE_MOST: f32 = 25_000.0;
    let cash = cash.max(0);
    let whole = FINES[stars.clamp(0, 6) as usize] * fine + (cash as f32 * share).min(SHARE_MOST);
    (whole.round() as i64).min(cash / 2).max(0) as u32
}

/// He paid to be left alone, or the police look away: nothing is known of him.
pub(crate) fn forget() {
    let Ok(mut h) = HOOK.try_lock() else { return };
    (h.stars, h.wanted_at) = (0, 0);
}

/// # Safety
/// On the hook's script thread inside a native call.
pub(crate) unsafe fn hook(image: usize, me: Entity, stars: i32, incident: i32, mission: bool, now: u64) {
    let Ok(mut guard) = HOOK.try_lock() else { return };
    let h = &mut *guard;
    let generation = crate::modsave::generation();
    if h.generation != generation {
        *h = Hook { generation, set: None, hide_at: 0, stars: 0, wanted_at: 0, caught: None, down: false };
    }
    // SAFETY: by contract, throughout.
    unsafe {
        let yes = |native: Addr, cells: &[u64]| image + native != 0 && call(image + native, cells)[0] & 0xff != 0;
        stop::desk(image, me, incident);
        // The title's own scripts set this time in missions: theirs.
        if stars > 0 && incident >= 0 && !mission {
            hide_longer(image, h, stars, incident, now);
        } else if let Some((of, _, ours, own)) = h.set.take()
            && stars > 0 && mission && of == incident && ours != own
        {
            // (A mission begins in the middle of a chase: the game's own time again.)
            hide_as_was(image, incident, ours, own);
        }
        if stars > 0 {
            h.stars = if now > h.wanted_at + STILL_MS { stars } else { h.stars.max(stars) };
            h.wanted_at = now;
        }
        let dead = yes(DEAD_OR_DYING, &[me[0], me[1], 1]);
        let down = dead || yes(BEING_ARRESTED, &[me[0], me[1], 1]) || yes(PED_BEING_ARRESTED, &me);
        if down && !h.down && h.caught.is_none() && !mission && h.stars > 0 && h.wanted_at != 0 && now <= h.wanted_at + STILL_MS {
            tracing::info!("police: {} with {} stars", if dead { "wasted" } else { "caught" }, h.stars);
            crate::jail::caught(image, h.stars, now);
            h.caught = Some(Caught { stars: h.stars, dead, at: now, ticket: None, paid: false, tries: 0, drugs: 0, bag: None });
        }
        h.down = down;
        if !down && let Some(mut c) = h.caught.take() {
            // (As the empire's: back on his feet, or 15 s after an arrest.)
            if now < c.at + if c.dead { 3_000 } else { 15_000 } || !settle(image, me, &mut c, now) {
                h.caught = Some(c);
            }
        }
    }
}

/// The game's `own` time to hide back in the place of `ours`, unless a script
/// has set another meanwhile.
///
/// # Safety
/// As `hook`.
unsafe fn hide_as_was(image: usize, incident: i32, ours: f32, own: f32) {
    if image + ESCAPE_TIME == 0 || image + INCIDENT_BY_ID == 0 {
        return;
    }
    // SAFETY: by contract; as `hide_longer`.
    unsafe {
        let by_id: extern "win64" fn(i32) -> usize = std::mem::transmute(image + INCIDENT_BY_ID);
        let at = by_id(incident);
        let word = |o: usize| super::read(at + o, 4).filter(|b| b.len() == 4).map(|b| super::u32_at(&b, 0));
        if at != 0 && word(KIND_AT) == Some(1) && word(SET_AT) == Some(ours.to_bits()) {
            call(image + ESCAPE_TIME, &[incident as u32 as u64, bits(own), 0]);
            tracing::info!("police: a mission: hidden for the game's own {own:.0} s again");
        }
    }
}

/// # Safety
/// As `hook`.
unsafe fn hide_longer(image: usize, h: &mut Hook, stars: i32, incident: i32, now: u64) {
    let set = percent(K::POLICE_HIDE_PERCENT);
    let same = h.set.is_some_and(|s| (s.0, s.1) == (incident, stars));
    if set <= 1.0 || same && now < h.hide_at || [ESCAPE_TIME, INCIDENT_BY_ID, HIDE_SECONDS].iter().any(|&a| image + a == 0) {
        return;
    }
    h.hide_at = now + 2_000;
    // SAFETY: by contract: two of the title's own functions that only read,
    // the second on a record the first just gave; then the title's native.
    unsafe {
        let by_id: extern "win64" fn(i32) -> usize = std::mem::transmute(image + INCIDENT_BY_ID);
        let hide: extern "win64" fn(usize) -> f32 = std::mem::transmute(image + HIDE_SECONDS);
        let at = by_id(incident);
        let word = |o: usize| super::read(at + o, 4).filter(|b| b.len() == 4).map(|b| super::u32_at(&b, 0));
        let (Some(1), Some(was)) = (word(KIND_AT).filter(|_| at != 0), word(SET_AT)) else { return };
        let was = f32::from_bits(was);
        let ours = h.set.filter(|s| s.0 == incident);
        if same && ours.is_some_and(|s| s.2 == was) {
            return;
        }
        let id = incident as u32 as u64;
        // The free roam scripts set a time of their own (15 s at one star, the
        // owner's log of 2026-12-31): that one is made longer. Not in missions
        // (the caller's).
        let own = match ours {
            Some(s) if s.2 == was => s.3,
            _ if was >= 0.0 => own_of(&OURS.lock().unwrap_or_else(|e| e.into_inner()), was),
            _ => hide(at),
        };
        let Some(more) = hidden_for(own, stars, set) else {
            h.set = Some((incident, stars, was, own));
            return;
        };
        call(image + ESCAPE_TIME, &[id, bits(more), 0]);
        {
            let mut set = OURS.lock().unwrap_or_else(|e| e.into_inner());
            set.retain(|v| v.0 != more);
            if set.len() >= 16 {
                set.remove(0);
            }
            set.push((more, own));
        }
        if !same {
            tracing::info!("police: {stars} stars: hidden for {more:.0} s, the game's own time is {own:.0} s");
        }
        h.set = Some((incident, stars, more, own));
    }
}

/// The times set here and the game's own each was made from. The game uses its
/// records of a chase again, with the time still in them: taken for its own, it
/// grew with every new star (30, 60, 194, 437 s; the owner's log of 2026-12-31).
static OURS: Mutex<Vec<(f32, f32)>> = Mutex::new(Vec::new());

/// The game's own time, if `was` is one that was set here.
fn own_of(ours: &[(f32, f32)], was: f32) -> f32 {
    ours.iter().find(|v| (v.0 - was).abs() < 0.05).map_or(was, |v| v.1)
}

/// How long he has to hide, made from the game's `own` time.
/// (Never longer than this, unless the game itself asks for more.)
const HIDDEN_MOST: f32 = 180.0;
fn hidden_for(own: f32, stars: i32, set: f32) -> Option<f32> {
    (own.is_finite() && (1.0..600.0).contains(&own)).then(|| (own * longer(stars, set)).min(own.max(HIDDEN_MOST)))
}

// ---- What the police are told. ----

/// The title's record of a crime (its scripts' type 0x7955): a class, so what
/// is handed over is 8 bytes before the first field. The numbers are its own.
#[repr(C, align(16))]
struct Report([u8; 0xb0]);

/// A crime of `me` in `car`: the police know the car, not him.
fn report(crime: u32, me: Entity, car: Entity, at: Pos, score: u32) -> Report {
    /// The fields begin here (the title reads the place aligned).
    const FIELDS: usize = 0x10;
    let mut r = Report([0; 0xb0]);
    let mut put = |o: usize, b: &[u8]| r.0[FIELDS + o..FIELDS + o + b.len()].copy_from_slice(b);
    for (k, v) in at.iter().enumerate() {
        put(0x10 + 4 * k, &v.to_le_bytes());
    }
    put(0x20, &crime.to_le_bytes());
    for (o, e) in [(0x24, me), (0x44, car), (0x54, car)] {
        put(o, &e[0].to_le_bytes());
        put(o + 8, &e[1].to_le_bytes());
    }
    put(0x74, &score.to_le_bytes());
    put(0x84, &(-1i32).to_le_bytes());
    // 8f (his face and clothes) and 92 stay off; 90 is his car.
    for flag in [0x8a, 0x90, 0x95] {
        put(flag, &[1]);
    }
    r
}

/// The police want him at `level` for what he does in `car`: they know the car
/// and have to see him to know his face and clothes, as in the game itself
/// ("the cops shouldnt know my face unless they see me same for clothes",
/// "like vanilla", the owner, 2026-12-31).
///
/// # Safety
/// On a script thread; `me` and `car` exist.
unsafe fn accuse(image: usize, me: Entity, car: Entity, at: Pos, level: i32) {
    /// crime_dangerous_driving.
    const DANGEROUS_DRIVING: u32 = 0xac89_c840;
    // SAFETY: by contract; the title copies the record during the call.
    unsafe {
        if [REPORT_CRIME, WANTED_THRESHOLD, WANTED_SCORE].iter().any(|&a| image + a == 0) {
            return;
        }
        let need = call(image + WANTED_THRESHOLD, &[level as u64])[0] as i32 - call(image + WANTED_SCORE, &me)[0] as i32;
        if !(1..=20_000).contains(&need) {
            return;
        }
        let r = report(DANGEROUS_DRIVING, me, car, at, need as u32);
        call(image + REPORT_CRIME, &[r.0.as_ptr() as u64 + 8]);
    }
}

/// "the cops shouldnt know my face unless they see me same for clothes", "like
/// vanilla", then "cops still know my face and clothes" (the owner, 2026-12-31):
/// the game lets a cop make him out in a car at 90 mph, 41 m away. What they
/// already know stays known, and the car is a look of its own.
unsafe extern "win64" fn looked(out: usize, ped: usize, cop: usize) -> usize {
    // SAFETY: the title's own functions; the second as the first calls it for
    // a cop who sees nothing.
    unsafe {
        if ped != 0 && ped == A_BLUR.load(Ordering::Acquire) {
            LOOKS_LOST.fetch_add(1, Ordering::Relaxed);
            let look: unsafe extern "win64" fn(usize, usize, u32, u32, u32) -> usize = std::mem::transmute(LOOK_OF_AT.load(Ordering::Acquire));
            return look(out, ped, 2, 0, 0);
        }
        let was: unsafe extern "win64" fn(usize, usize, usize) -> usize = std::mem::transmute(LOOKED_WAS.load(Ordering::Acquire));
        was(out, ped, cop)
    }
}

unsafe extern "win64" fn learn(record: usize, look: usize, ped: usize) -> usize {
    if REPORTS.load(Ordering::Acquire) {
        return 0;
    }
    // (By whatever way: on 2027-01-02, 00:28 UTC, at 90 mph, they knew his face and
    // clothes 1.5 s after a cop 86 m off saw the car, and `looked` was never asked.)
    if ped != 0 && ped == A_BLUR.load(Ordering::Acquire) {
        LOOKS_LOST.fetch_add(1, Ordering::Relaxed);
        return 0;
    }
    // SAFETY: the title's own function, called as it was.
    unsafe {
        let was: unsafe extern "win64" fn(usize, usize, usize) -> usize = std::mem::transmute(LEARN_WAS.load(Ordering::Acquire));
        was(record, look, ped)
    }
}

/// Hands on who asks, as a fifth value.
#[unsafe(naked)]
unsafe extern "win64" fn sent_by() {
    core::arch::naked_asm!(
        "mov rax, [rsp]",
        "sub rsp, 0x38",
        "mov [rsp + 0x20], rax",
        "call {inner}",
        "add rsp, 0x38",
        "ret",
        inner = sym sent_by_whom,
    )
}

/// "is there a way instead of spawning it just replaces the police cars that
/// would regulary repond" (the owner, 2027-01-01): the game sends its own police
/// car as always, with its own number of them, and only takes car and crew from
/// the highway patrol's list.
unsafe extern "win64" fn sent_by_whom(record: usize, of: u32, out: *mut u32, kind: u32, asks: usize) {
    /// The service with the police cars (3 is the fire engines, 5 the ambulances).
    const POLICE_CARS: u32 = 1;
    // SAFETY: the title's own function, called as it was; `out` is its caller's.
    unsafe {
        let was: unsafe extern "win64" fn(usize, u32, *mut u32, u32) = std::mem::transmute(SENT_BY_WAS.load(Ordering::Acquire));
        was(record, of, out, kind);
        let sends = SENDS.load(Ordering::Relaxed);
        let image = IMAGE.load(Ordering::Relaxed);
        if sends != 0 && kind == POLICE_CARS && record != 0 && *out != 0 && SENT_CARS.iter().any(|&a| image + a == asks) {
            *out = sends;
        }
    }
}

/// The game's own highway patrol: the law faction with the most crews a trooper
/// is in. Each faction is a list of (usual crew, its own), 8 bytes each.
///
/// # Safety
/// As `maker_tick`, with a save loaded.
unsafe fn highway_patrol(image: usize) -> Option<u32> {
    use crate::shopnames::{read_u32, read_u64};
    if SENT_BY_WAS.load(Ordering::Acquire) == 0 || [SET_MODELS, SET_MODEL, FACTIONS[0], FACTIONS[1]].iter().any(|&a| image + a == 0) {
        return None;
    }
    let count = read_u32(image + FACTIONS[0]).filter(|n| (1..=4_096).contains(n))? as usize;
    let list = read_u64(image + FACTIONS[1])? as usize;
    let mut found = Vec::new();
    let mut all = 0;
    // (Its kind 0 is the law, the rest are gangs and such.)
    let mut law = Vec::new();
    for i in 0..count {
        let (Some(name @ 1..), Some(at @ 1..)) = (read_u32(list + i * 16), read_u64(list + i * 16 + 8)) else { continue };
        let (Some(sets), Some(n)) = (read_u64(at as usize + 0x28), read_u32(at as usize + 0x30)) else { continue };
        all += 1;
        let crews = |which: usize| (0..(n as usize & 0xffff).min(256)).filter_map(|k| read_u32(sets as usize + k * 8 + which)).filter(|&set| {
            // SAFETY: by contract; both only read the game's lists, and give 0 for
            // a set that is no list of people.
            unsafe {
                let models = (call(image + SET_MODELS, &[u64::from(set)])[0] & 0xffff).min(64);
                (0..models).any(|m| TROOPERS.contains(&call(image + SET_MODEL, &[u64::from(set), m])[0]))
            }
        }).count();
        if read_u32(at as usize) == Some(0) {
            law.push(format!("{name:08x} {}/{}", crews(0), n & 0xffff));
        }
        let crews = crews(4);
        if crews > 0 {
            found.push((crews, name, n & 0xffff));
        }
    }
    found.sort_unstable_by(|a, b| b.cmp(a));
    tracing::info!("police: {all} factions; with troopers: {}", found.iter().map(|f| format!("{:08x} ({} of {} lists)", f.1, f.0, f.2)).collect::<Vec<_>>().join(", "));
    if found.is_empty() {
        tracing::info!("police: no faction has troopers; the law's (troopers among the usual crews, of lists): {}", law.join(", "));
    }
    found.first().map(|f| f.1)
}

/// Whether the next police car sent comes from the highway patrol: once they are
/// in this chase, till there are `most`.
fn sends_patrol(theirs: bool, there: usize, most: usize, failed: bool) -> bool {
    theirs && !failed && there < most
}

/// How many cars' worth of living troopers are near him, in their cars or out of
/// them (two to a car).
///
/// # Safety
/// As `maker_tick`.
unsafe fn patrol_cars(image: usize, him: Pos) -> usize {
    let (mut cars, mut on_foot) = (Vec::new(), 0usize);
    // SAFETY: by contract.
    for (e, model, _) in unsafe { people_within(image, him, CHASE_M) } {
        // SAFETY: by contract; a ped of the pool, read now.
        if !TROOPERS.contains(&model) || unsafe { call(image + DEAD_OR_DYING, &[e[0], e[1], 1]) }[0] & 0xff != 0 {
            continue;
        }
        // SAFETY: as above.
        let car = unsafe { call(image + VEHICLE_USING, &[e[0], e[1], 0]) };
        match [car[0], car[1]] {
            [0, 0] => on_foot += 1,
            car if !cars.contains(&car) => cars.push(car),
            _ => {}
        }
    }
    cars.len() + on_foot.div_ceil(2)
}

/// So long without one of them, and the city sends its own again: should the game
/// not get them on the road, he is not left without police.
const NONE_CAME_MS: u64 = 40_000;

/// # Safety
/// As `maker_tick`. False: the game's highway patrol isn't known here.
unsafe fn send_patrol(image: usize, allowed: bool, stars: i32, fast: bool, speed: f32, him: Pos, past: u64, l: &mut Look) -> bool {
    if l.faction.is_none() && stars > 0 {
        // SAFETY: by contract.
        l.faction = Some(unsafe { highway_patrol(image) }.unwrap_or(0));
    }
    let faction = l.faction.unwrap_or(0);
    if stars == 0 || !allowed || faction == 0 {
        SENDS.store(0, Ordering::Relaxed);
        if stars == 0 {
            // (Not found at the last star: asked again at the next.)
            l.faction = l.faction.filter(|&f| f != 0);
            (l.theirs, l.none_came, l.sent_none, l.troopers, l.count_in) = (false, 0, false, 0, 0);
        }
        return faction != 0;
    }
    if !l.theirs {
        // SAFETY: by contract.
        l.theirs = l.patrols.iter().any(|p| p.brain || p.hunts) || fast && highway(speed, unsafe { road_limit(image, him) });
    }
    l.count_in = l.count_in.saturating_sub(past);
    if l.theirs && l.count_in == 0 {
        l.count_in = 2_000;
        // SAFETY: by contract.
        let there = unsafe { patrol_cars(image, him) };
        if there > l.troopers {
            tracing::info!("police: {there} highway patrol cars are after him");
        }
        l.troopers = there;
    }
    let most = 1 + cfg::int(K::LHP_BACKUP).clamp(0, 5) as usize;
    let sends = sends_patrol(l.theirs, l.troopers, most, l.sent_none);
    if sends && l.troopers == 0 {
        // (Hidden from them, few are sent.)
        l.none_came += if l.lost.is_none() { past } else { 0 };
        if l.none_came >= NONE_CAME_MS {
            l.sent_none = true;
            tracing::warn!("police: no highway patrol car came in {} s: the city's own again", NONE_CAME_MS / 1_000);
        }
    } else {
        l.none_came = 0;
    }
    let now = if sends && !l.sent_none { faction } else { 0 };
    if SENDS.swap(now, Ordering::Relaxed) != now {
        tracing::info!("police: the cars the game sends are {} now, {} highway patrol cars after him", if now != 0 { "the highway patrol's" } else { "the city's" }, l.troopers);
    }
    true
}

/// # Safety
/// Once, as the shop's other hooks are placed.
pub(crate) unsafe fn install(image: usize) {
    IMAGE.store(image, Ordering::Release);
    if image + SENT_BY != 0 {
        // SAFETY: a whole function of this image; the hook has its shape.
        match unsafe { larp_loader::detour_found(image + SENT_BY, image + SENT_BY + 0x5f, sent_by as *const () as usize, &SENT_BY_WAS) } {
            Ok(()) => tracing::info!("police: who the game sends can be the highway patrol"),
            Err(e) => tracing::warn!("police: who the game sends stays its own: {e}"),
        }
    }
    // SAFETY: by contract.
    unsafe { watch_profile(image) };
    if [LOOKED, LOOK_OF, LEARN].iter().any(|&a| image + a == 0) {
        tracing::info!("police: this build of the game isn't known: who they make out stays its own");
        return;
    }
    LOOK_OF_AT.store(image + LOOK_OF, Ordering::Release);
    for (at, len, hook, was) in [
        (image + LOOKED, 0xca, looked as *const () as usize, &LOOKED_WAS),
        (image + LEARN, 0x80, learn as *const () as usize, &LEARN_WAS),
    ] {
        // SAFETY: a whole function of this image; the hook has its shape.
        if let Err(e) = unsafe { larp_loader::detour_found(at, at + len, hook, was) } {
            tracing::warn!("police: who they make out is not watched: {e}");
            return;
        }
    }
    tracing::info!("police: who they make out is watched");
}

/// Whether he is only a car going by.
fn a_blur(drives: bool, speed: f32) -> bool {
    drives && speed > BLUR_MPS
}

/// What the police know of him now: his face, clothes and car.
///
/// # Safety
/// On a script thread; `me` exists.
unsafe fn known_of_him(image: usize, me: Entity) -> Option<[bool; 3]> {
    let all = [KNOWN_FACE, KNOWN_CLOTHES, KNOWN_CAR];
    if image + LAW_INCIDENT == 0 || all.iter().any(|&a| image + a == 0) {
        return None;
    }
    // SAFETY: by contract; asked as the title's own scripts do.
    unsafe {
        let incident = call(image + LAW_INCIDENT, &[me[0], me[1], 0, 0])[0] & 0xff;
        Some(all.map(|a| matches!(call(image + a, &[me[0], me[1], 0, incident, 0, 1, 0])[0] as u32, 2 | 3)))
    }
}

/// Whether all of it is over.
///
/// # Safety
/// As `hook`.
unsafe fn settle(image: usize, me: Entity, c: &mut Caught, now: u64) -> bool {
    // SAFETY: by contract, throughout.
    unsafe {
        let inventory = call(image + super::bribes::INVENTORY_ID_FROM_PED, &[me[0], me[1]])[0] as u32;
        if let Some((ticket, asked)) = c.ticket {
            let Some(took) = crate::pay::taken(ticket) else { return now > c.at + 90_000 };
            c.ticket = None;
            c.paid = true;
            tracing::info!("police: asked for {asked}, took {took}");
            if took > 0 {
                let word = if c.dead { "Wasted while wanted" } else { "Busted" };
                let text = format!("{word}. The police took {} of your cash.", crate::pay::shown(took));
                if !crate::link::told(&text) {
                    stop::ticket::line(image, &text, 5_000);
                }
            }
        }
        if !c.paid && c.ticket.is_none() {
            // (In the cell it is the bond.)
            match crate::jail::took_him() {
                None => return now > c.at + 90_000,
                Some(took) => c.paid = took,
            }
        }
        if !c.paid {
            let cash = crate::pay::has(image, inventory);
            let price = cost(c.stars, cash, percent(K::POLICE_FINE_PERCENT), percent(K::POLICE_CASH_PERCENT));
            if price == 0 {
                c.paid = true;
            } else {
                match crate::pay::ask(image, inventory, price, crate::pay::What::Fine) {
                    Ok(ticket) => c.ticket = Some((ticket, price)),
                    Err(why) => {
                        c.tries += 1;
                        c.paid = c.tries > 100;
                        if c.paid {
                            tracing::warn!("police: no fine: {why}");
                        }
                    }
                }
            }
            return false;
        }
        if cfg::int(K::POLICE_TAKE_DRUGS) == 0 {
            return true;
        }
        if let Some(ticket) = c.bag {
            let Some(d) = crate::goods::taken(ticket) else { return now > c.at + 90_000 };
            tracing::info!("police: took {d} of {:08x}", crate::goods::lost(&OTHER_DRUGS).get(c.drugs).copied().unwrap_or(0));
            c.bag = None;
            c.drugs += 1;
        }
        let all = crate::goods::lost(&OTHER_DRUGS);
        while let Some(&item) = all.get(c.drugs) {
            let n = crate::goods::carried(image, inventory, item).clamp(0, 9_999) as u32;
            if n > 0 {
                // (The empire may be taking its own just now: asked again.)
                c.bag = crate::goods::take(image, inventory, item, n);
                return c.bag.is_none() && now > c.at + 90_000;
            }
            c.drugs += 1;
        }
        true
    }
}

// ---- The maker's thread: the look round, the chase, the patrols. ----

const LOOK_MS: u64 = 700;
/// A cop this near sees how he drives.
///
/// 60 m, only ahead of him and twice in a row, was over before the second look
/// when the two pass each other fast ("regularo cops not chasing me also when
/// speeing past them or going wrong way", the owner, 2026-12-31 04:38 UTC).
const SEES_TRAFFIC_M: f32 = 100.0;
/// The same for the one who pulls him over: near enough that he can see him too
/// ("i got a star from a god cop ... no one saw me i think", the owner,
/// 2027-01-02, on one 86 m off).
const SEES_STOP_M: f32 = 60.0;
/// A trooper of a speed trap pulls him over the same way, with a ticket; no: his
/// star is a chase at once, and the arrest at the door is the game's.
const TROOPERS_STOP: bool = true;
/// He had a cop at his door so long ago at most, and drives off: two stars ("he
/// tried opening my door and i drove away and he didnt give me more stars", the
/// owner, 2027-01-02).
const AT_DOOR_M: f32 = 6.0;
const DOOR_MS: u64 = 12_000;
const DROVE_OFF: f32 = 6.0;
fn drove_off(at_door: Option<u64>, now: u64, speed: f32) -> bool {
    speed > DROVE_OFF && at_door.is_some_and(|t| now < t + DOOR_MS)
}
/// On the same road, not on the street under an overpass ("i was on an overpass
/// maybe the cop was on a lower street", "no way for him to see me speeding", the
/// owner, 2027-01-02): so much higher or lower (m), and a tenth of the way more
/// for a road that climbs.
fn same_level(cop: Pos, him: Pos) -> bool {
    (cop[2] - him[2]).abs() < 2.5 + 0.1 * (cop[0] - him[0]).hypot(cop[1] - him[1]).min(25.0)
}
/// This near he needn't look that way: he hears it go by.
const HEARS_M: f32 = 30.0;
/// The same for speeding and the wrong side.
const TRAFFIC_REST_MS: u64 = 15_000;

/// A police car farther away than this gets more; nearer than that, its own.
const BEHIND_M: f32 = 18.0;
const CLOSE_M: f32 = 10.0;
/// From here on twice as much more.
const FAR_BEHIND_M: f32 = 50.0;
/// As fast as they may go in a chase (m/s, 170 mph): their task's own speed is
/// lower at few stars.
const CHASE_SPEED: f32 = 76.0;
const CHASE_M: f32 = 450.0;
/// Nobody (known) at its wheel: asked again after this.
const AGAIN_MS: u64 = 3_000;
/// The chase in the log, this often and so many times at most.
const TELL_MS: u64 = 6_000;
const TELLS: u8 = 20;
/// As far as a trooper tells the others that he sees him.
const TELLS_M: f32 = 100.0;
/// So long out of their sight he is hidden: a bend or a truck is no hiding.
const HIDDEN_MS: u64 = 3_000;
fn hidden(lost: Option<u64>, now: u64) -> bool {
    lost.is_some_and(|t| now >= t + HIDDEN_MS)
}

/// A chase alone never brings more stars than this ("the longer they chase me i
/// gain up to 3 stars unless i shoot", the owner, 2026-12-31).
const CHASE_STARS: i32 = 3;
/// A star that didn't come is asked for the other way after this.
const SECOND_TRY_MS: u64 = 3_000;

/// How long they are after him at the stars he has now.
#[derive(Default, Clone, Copy, PartialEq, Debug)]
struct Climb {
    stars: i32,
    ms: u64,
    asked: bool,
}

/// How much more power a police car gets that is `far` from him.
fn more_power(far: f32, elite: bool, set: f32) -> f32 {
    let times = match (elite, far > FAR_BEHIND_M, far < CLOSE_M) {
        (true, true, _) => 2.5,
        (true, _, false) => 2.0,
        (false, true, _) => 2.0,
        _ => 1.0,
    };
    (set * times).min(1.5)
}

/// The speed a police car on a straight behind him is helped to: engine power
/// alone left them at 50 to 110 mph behind his 130 (the owner's log, 2026-12-31,
/// 04:17 UTC: "they cant keep up"). Bit by bit, as a fast car speeds up, only
/// while it drives, points at him and he drives away from it.
#[allow(clippy::too_many_arguments)]
fn helped(his: f32, its: f32, gap: f32, ahead: [f32; 2], to: [f32; 2], way: [f32; 2], elite: bool, dt: f32) -> Option<f32> {
    let dot = |a: [f32; 2], b: [f32; 2]| (a[0] * b[0] + a[1] * b[1]) / (a[0].hypot(a[1]) * b[0].hypot(b[1])).max(0.01);
    let (from, gains, most) = if elite { (20.0, 10.0, 72.0) } else { (35.0, 7.0, 62.0) };
    let want = (his * 1.08 + (gap * 0.1).min(14.0)).clamp(15.0, most);
    (gap > from && its > 5.0 && its < want && dot(ahead, to) > 0.88 && dot(way, to) > 0.3).then(|| (its + gains * dt).min(want))
}

/// The way he drove, a point each `STEP_M`, and how fast he was there.
const STEP_M: f32 = 8.0;
const TRAIL: usize = 70;
/// How hard they brake (m/s2).
const BRAKES: f32 = 6.0;

/// Where he drove before the car at `at`: how fast it may be here so that it
/// takes each bend at about his speed, and the way the road goes. None when it
/// is not on his way. ("he just freaked out and ran off the road crashing like a
/// maniac", the owner, 2026-12-31 04:29 UTC: it was helped into the bend.)
fn bends(trail: &std::collections::VecDeque<(Pos, f32)>, at: Pos) -> Option<(f32, [f32; 2])> {
    const ON_IT_M: f32 = 25.0;
    let (i, far) = trail.iter().enumerate().map(|(i, p)| (i, dist(p.0, at))).min_by(|a, b| a.1.total_cmp(&b.1))?;
    if far > ON_IT_M || i + 3 >= trail.len() {
        return None;
    }
    let (mut most, mut gone) = (f32::MAX, 0.0);
    for k in i + 1..trail.len() {
        gone += dist(trail[k - 1].0, trail[k].0);
        let there = trail[k].1.max(9.0) * 1.25;
        most = most.min((there * there + 2.0 * BRAKES * (gone - STEP_M).max(0.0)).sqrt());
    }
    let next = trail[(i + 3).min(trail.len() - 1)].0;
    Some((most, [next[0] - trail[i].0[0], next[1] - trail[i].0[1]]))
}

/// The place `back` m behind him on the way he drove, and the way he had there
/// (degrees, 0 north, counter-clockwise).
fn on_his_way(trail: &std::collections::VecDeque<(Pos, f32)>, back: f32) -> Option<[f32; 4]> {
    let mut gone = 0.0;
    for k in (1..trail.len()).rev() {
        let (a, b) = (trail[k - 1].0, trail[k].0);
        gone += dist(a, b);
        if gone >= back {
            let way = [b[0] - a[0], b[1] - a[1]];
            return Some([a[0], a[1], a[2], (-way[0]).atan2(way[1]).to_degrees().rem_euclid(360.0)]);
        }
    }
    None
}

/// How alike two ways are, 1 the same.
fn same_way(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] * b[0] + a[1] * b[1]) / (a[0].hypot(a[1]) * b[0].hypot(b[1])).max(0.01)
}

/// The next car waits for him no sooner than this after the last.
const CALLED_AGAIN_MS: u64 = 60_000;
/// How soon a highway patrol car joins a chase on a fast road, and the next.
const JOINS_MS: u64 = 4_000;
const JOINS_NEXT_MS: u64 = 25_000;
/// How far back on his own way it is put; it takes about a second more to be
/// made. (dev332's log: 269 m back at 45 mph, he at 119 mph: never seen again.)
const JOINS_BACK_M: f32 = 90.0;
const BEHIND_HIM_M: f32 = 170.0;

/// Of a road's two ways the one that is nearer to `way` (degrees, 0 north,
/// counter-clockwise).
fn along(road: f32, way: [f32; 2]) -> f32 {
    let a = road.to_radians();
    if -a.sin() * way[0] + a.cos() * way[1] >= 0.0 { road } else { (road + 180.0).rem_euclid(360.0) }
}

/// What is to be done for a longer chase.
#[derive(PartialEq, Debug)]
enum Up {
    No,
    Ask(i32),
    AskAgain(i32),
}

/// A star more for `set` ms of running in their sight, half as much longer from
/// two on. Any change of the stars that is the game's own starts the count
/// again; at three stars and more it is all the game's.
fn climb(c: &mut Climb, stars: i32, running: bool, past: u64, set: u64) -> Up {
    if c.stars != stars {
        *c = Climb { stars, ..Climb::default() };
    }
    if set == 0 || !(1..CHASE_STARS).contains(&stars) || !running {
        return Up::No;
    }
    c.ms += past;
    let need = if stars == 1 { set } else { set + set / 2 };
    if c.asked && c.ms >= need + SECOND_TRY_MS {
        (c.ms, c.asked) = (0, false);
        return Up::AskAgain(stars + 1);
    }
    if !c.asked && c.ms >= need {
        c.asked = true;
        return Up::Ask(stars + 1);
    }
    Up::No
}

/// The patrol's car, a Buffalo as the police have it: its key, the
/// police preset, the highway patrol's livery and light bar, and the slot the
/// livery goes in (names of the game's files: Flor's library).
const BUFFALO: u64 = 0x006f_b871_5d52_8cae;
const POLICE_PRESET: u32 = 0x845c_4327;
const LHP_LIVERY: u32 = 0x99b7_74ca;
const LHP_LIGHTS: u32 = 0x8704_03ea;
const LIVERY_SLOT: u32 = 0x805d_8f10;
/// s_m_x_highwaypatroldispatch_00, s_f_x_highwaypatroldispatch_00.
const TROOPERS: [u64; 2] = [0xca18_0397_7eeb_cb17, 0xb647_8377_03bb_c0bb];
/// Fast driving (m/s, 36 mph): a highway, or as good as one.
const FAST: f32 = 16.0;
/// From here on (m/s, 50 mph) it counts as a highway, by the road's own limit
/// or by how he drives where the road has none.
const HIGHWAY: f32 = 22.0;
/// Whether he counts as at sea: in a boat; out of it till he is ashore or in
/// another vehicle.
fn at_sea(was: bool, in_boat: bool, in_vehicle: bool, ashore: impl Fn() -> bool) -> bool {
    in_boat || was && !in_vehicle && !ashore()
}

fn highway(speed: f32, limit: f32) -> bool {
    speed >= HIGHWAY || highway_road(limit)
}

/// A highway by the road's own limit alone: 50 mph in a city street is none.
/// ("no speed traps in the city only highways", the owner, 2027-01-02.)
fn highway_road(limit: f32) -> bool {
    /// (54 mph: this map's highways have 70, and a wide street in town can have 50.)
    const LEAST: f32 = 24.2;
    (LEAST..=60.0).contains(&limit)
}
const AHEAD_M: f32 = 300.0;
/// So much driving on highways till the first speed trap; a place for one is
/// looked for so often.
const TRAP_FIRST_MS: u64 = 20_000;
const TRAP_TRIES_MS: u64 = 1_400;

/// Driving on highways till the next one: three quarters of what it takes for a
/// patrol.
fn next_trap(minutes: i64, seed: u32) -> u64 {
    wait(minutes, seed) * 3 / 4
}
const PATROLS: usize = 2;
/// The first of the backup comes so long after he was found, the next so long
/// after the one before.
const BACKUP_FIRST_MS: u64 = 3_000;
const BACKUP_NEXT_MS: u64 = 5_000;

/// How many come: all there can be, or one fewer.
fn partners(most: i64, seed: u32) -> u8 {
    let most = most.clamp(0, 5) as u8;
    if most > 1 { most - (seed >> 16 & 1) as u8 } else { most }
}

#[test]
fn two_or_three_partners_show_up() {
    let mut seen: Vec<u8> = (0..8).map(|i| partners(3, i << 16)).collect();
    seen.sort_unstable();
    seen.dedup();
    assert_eq!((seen, partners(0, 1 << 16), partners(1, 1 << 16), partners(9, 0)), (vec![2, 3], 0, 1, 5));
}
/// From here on the game's own police mind chases him: near him, and rolling. (It
/// was 90 m whatever it did: in the owner's log of 2027-01-02 six of seven
/// handed over at 55 to 89 m then stood still for 4 s and more; the one at 26 m
/// kept up for two minutes.)
fn own_mind(far: f32, its: f32) -> bool {
    far < 25.0 || far < 45.0 && its > 8.0
}
/// This much farther again than he was, and he has passed it, or it lost him.
const PASSED_M: f32 = 30.0;
const CRUISE: f32 = 22.0;
/// Drives as the game's own traffic does (as shopdepot.rs).
const STYLE: u64 = 0x10_4087;

enum Making {
    Model { since: u64 },
    Car { task: usize, pin: [u64; 4], since: u64 },
    Trooper { car: Entity, task: usize, pin: [u64; 4], since: u64 },
}

struct Patrol {
    car: Entity,
    trooper: Entity,
    /// He came near it; the game's own by now.
    met: bool,
    /// After him.
    hunts: bool,
    free: bool,
    /// After him by the game's own police mind, since when; that one stood
    /// still once, so it is ours for the rest.
    /// A speed trap: it rolls along ahead of him on a highway.
    trap: bool,
    /// When it was made and how fast it was to be.
    born: (u64, f32),
    /// The nearest he came to it before it went after him.
    nearest: f32,
    brain: bool,
    brain_at: u64,
    dull: bool,
    /// Its siren was put on here; when it shouts next, and how often it did;
    /// which of `ORDERS` its trooper's voice has; when it last told he is seen.
    siren: bool,
    shout_at: u64,
    shouts: u8,
    lines: Option<Vec<u32>>,
    told_at: u64,
    /// Times its livery was put on again; past the last, it is as it is.
    paint: u8,
}

struct Look {
    generation: u64,
    next: u64,
    /// Looks in a row he was speeding or on the wrong side; whether the
    /// game's own count of that was seen to run.
    traffic: u8,
    counted: bool,
    /// The same for the red lights, and when he last ran one.
    red_counted: bool,
    red_at: u64,
    /// When he last was wanted, and since when no cop sees him.
    wanted_at: u64,
    lost: Option<u64>,
    /// What they knew of him at the last look (for the log).
    knows: Option<[bool; 3]>,
    boosted: Vec<Entity>,
    /// Cars of this chase, whether they are the police's, and till when that
    /// counts.
    drivers: HashMap<Entity, (bool, u64)>,
    chase_at: u64,
    /// The police cars after him, nearest first, and which are the highway
    /// patrol's; where he was and when, at the last help.
    chasers: Vec<(Entity, bool)>,
    him_was: Option<(Pos, u64)>,
    trail: std::collections::VecDeque<(Pos, f32)>,
    cars_were: HashMap<Entity, Pos>,
    /// The one made now joins from behind; looks without a place ahead of him.
    join_behind: bool,
    join_tries: u8,
    /// Fast driving in a chase till one more joins it.
    join_ms: u64,
    /// One of them found him in this chase; how many more are still to come,
    /// and when the next may ("once one finds you 3 show up", "my zone partners
    /// usually 2 or 3 will show up with assistance from the city", the owner,
    /// 2026-12-31 17:51 UTC. The city's come by themselves: 1 to 4 in dev341's
    /// log).
    found: bool,
    backup: u8,
    backup_at: u64,
    /// The next line of the log about it, and how many there were.
    tell_at: u64,
    tells: u8,
    climb: Climb,
    cops: HashMap<Entity, bool>,
    was: Option<(Pos, u64)>,
    fast_ms: u64,
    /// The same on highways alone, for the next speed trap, and when a place for
    /// it is looked for again ("i havent seen any lhp speed traps", "even on the
    /// highway", the owner, 2027-01-02: one count for both was spent in the city).
    road_ms: u64,
    trap_every: u64,
    trap_at: u64,
    /// How long he has been fast enough for a star with nobody seeing it;
    /// whether the car made now is to wait for him; when the last one was.
    over_ms: u64,
    /// Fast driving off the highways since the log last said so.
    no_road_ms: u64,
    /// A cop on foot stood by his car as he stood, at his one star.
    at_door: Option<u64>,
    /// A star was asked for, when and how many: it has to come.
    asked: Option<(u64, i32)>,
    /// A traffic stop (shopstop.rs).
    stop: stop::Stop,
    /// When a car last came at him on his own side, and till when that counts.
    came_at: Option<u64>,
    against_till: u64,
    /// The one being made is a speed trap.
    trap: bool,
    called_at: u64,
    making: Option<(Making, [f32; 4])>,
    patrols: Vec<Patrol>,
    /// The game's highway patrol (0: not found), looked up at the first star;
    /// whether it is in this chase, how many of its cars are, for how long none
    /// came though it was sent, and whether that was given up.
    faction: Option<u32>,
    theirs: bool,
    troopers: usize,
    none_came: u64,
    count_in: u64,
    sent_none: bool,
    /// He is in a boat, or off one and not ashore yet.
    afloat: bool,
    seed: u32,
    every: u64,
}

static LOOK: Mutex<Option<Look>> = Mutex::new(None);

/// The next patrol after so much fast driving: the setting, half as much more
/// or less.
fn wait(minutes: i64, seed: u32) -> u64 {
    minutes.max(1) as u64 * 60_000 / 2 + minutes.max(1) as u64 * 60_000 * u64::from(seed >> 8 & 0xff) / 256
}

/// # Safety
/// On the rooms' maker thread.
pub(super) unsafe fn maker_tick(image: usize, maker: super::Maker, me: Entity, props: &mut Vec<super::Prop>, now: u64) {
    let Ok(mut guard) = LOOK.try_lock() else { return };
    let generation = crate::modsave::generation();
    if guard.as_ref().is_none_or(|l| l.generation != generation) {
        // (After a load the old handles are nobody's.)
        if let Some(l) = guard.as_mut() {
            // SAFETY: by contract; what is gone is asked for first.
            unsafe { stop::ends(image, me, l, "another game is loaded") };
        }
        SENDS.store(0, Ordering::Relaxed);
        let seed = now as u32 ^ 0x9e37_79b9;
        *guard = Some(Look {
            generation, next: now + 5_000, traffic: 0, counted: false, red_counted: false, red_at: 0, wanted_at: 0, lost: None, knows: None, boosted: Vec::new(), drivers: HashMap::new(), chase_at: 0, chasers: Vec::new(), him_was: None, trail: Default::default(), cars_were: HashMap::new(), join_ms: JOINS_MS, join_behind: false, join_tries: 0, found: false, backup: 0, backup_at: 0, tell_at: 0, tells: 0, climb: Climb::default(), cops: HashMap::new(),
            was: None, fast_ms: 0, road_ms: 0, trap_every: TRAP_FIRST_MS, trap_at: 0, no_road_ms: 0, at_door: None, over_ms: 0, asked: None, stop: Default::default(), came_at: None, against_till: 0, trap: false, called_at: 0, making: None, patrols: Vec::new(), faction: None, theirs: false, troopers: 0, none_came: 0, count_in: 0, sent_none: false, afloat: false, seed, every: 25_000,
        });
    }
    let Some(l) = guard.as_mut() else { return };
    // SAFETY: by contract.
    unsafe {
        help(image, me, l, now);
        stop::ticket::scene(image, me, props, l, now);
    }
    if now < l.next || !crate::modsave::ready() || [VEHICLE_USING, ENTITY_MODEL, ENTITY_SPEED, IS_COP, PED_IN_SEAT].iter().any(|&a| image + a == 0) {
        return;
    }
    let past = now.saturating_sub(l.next.saturating_sub(LOOK_MS)).min(2_000);
    l.next = now + LOOK_MS;
    let _t = crate::shopcost::span("maker: police");
    let stars = STARS.load(Ordering::Relaxed);
    // SAFETY: by contract, throughout; handles of the title's pools, read now.
    unsafe {
        let busy = MISSION.load(Ordering::Relaxed) || crate::link::wild() || crate::story::now(image);
        let him = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
        let car = call(image + VEHICLE_USING, &[me[0], me[1], 0]);
        let car = [car[0], car[1]];
        let drives = car != [0; 2] && driver(image, car) == me;
        let speed = if drives { f32::from_bits(call(image + ENTITY_SPEED, &car)[0] as u32) } else { 0.0 };
        // At sea all of it is the game's own (the owner, 2027-01-01: "if im in
        // boat= no fhp or police spawn from the mod keep it vanilla im seeing cops
        // spawn behind me into the water").
        let in_boat = car != [0; 2] && {
            let model = call(image + ENTITY_MODEL, &car)[0];
            [IS_BOAT, IS_JETSKI].iter().any(|&a| image + a != 0 && call(image + a, &[model])[0] & 0xff != 0)
        };
        // (On its deck, or in the water, the map is not right under him.)
        let ashore = || image + SWIMMING != 0 && call(image + SWIMMING, &me)[0] & 0xff == 0 && ray(image, him, [him[0], him[1], him[2] - 2.0], 1).is_some();
        let afloat = at_sea(l.afloat, in_boat, car != [0; 2], ashore);
        if afloat != l.afloat {
            tracing::info!("police: {}", if afloat { "he is in a boat: no cars, stars or help of ours" } else { "he is off the boat" });
            l.afloat = afloat;
        }
        let peaceful = seems_peaceful(stars, cfg::int(K::PEACEFUL_STARS), busy || afloat);
        TAKEN_FOR_PEACEFUL.store(if peaceful { ped_at(image, me) } else { 0 }, Ordering::Release);
        if stars == 0 {
            let asked = ASKED_PEACEFUL.swap(0, Ordering::Relaxed);
            if asked > 0 && WAS_WANTED.swap(false, Ordering::Relaxed) {
                tracing::info!("police: asked {asked} times for his criminal profile, and took him for a peaceful one");
            }
        }
        A_BLUR.store(if a_blur(drives, speed) && !busy && !afloat { ped_at(image, me) } else { 0 }, Ordering::Release);
        if stars > 0 {
            l.wanted_at = now;
            WAS_WANTED.store(true, Ordering::Relaxed);
        }
        // Twice at 100 mph past a trooper on the highway up north the crime was
        // told and no star came (the owner's log, 2026-12-31 16:04 UTC).
        if let Some((at, level)) = l.asked {
            if stars >= level || busy {
                l.asked = None;
            } else if now > at + 1_500 {
                l.asked = None;
                wanted_unseen(image, me, level);
                tracing::info!("police: no star came of it: {level} given, {} now", call(image + GET_WANTED, &me)[0] as i32);
            }
        }
        // "these cops feel like they are ... gods they can know where i am" (the
        // owner, 2026-12-31): out of their sight they only search, as the game
        // has it; nothing of ours leads them to him.
        let was_hidden = hidden(l.lost, now);
        l.lost = if stars > 0 && image + LOST_SIGHT != 0 && call(image + LOST_SIGHT, &me)[0] & 0xff != 0 { l.lost.or(Some(now)) } else { None };
        UNSEEN.store(l.lost.is_some(), Ordering::Relaxed);
        let hides = hidden(l.lost, now);
        if hides != was_hidden && stars > 0 {
            tracing::info!("police: {}", if hides { "they lost him: they search, no help and no new cars" } else { "they see him again" });
        }
        let knows = if stars > 0 { known_of_him(image, me) } else { None };
        if knows != l.knows {
            if let Some([face, clothes, his_car]) = knows {
                tracing::info!("police: they know his face {face}, clothes {clothes}, car {his_car}; {speed:.0} m/s, {} looks at him in a fast car told nothing", LOOKS_LOST.swap(0, Ordering::Relaxed));
            }
            l.knows = knows;
        }
        if l.cops.len() > 400 {
            l.cops.clear();
        }
        if !busy && !afloat && drives {
            let limit = if stars == 0 && speed >= 7.0 { road_limit(image, him) } else { -1.0 };
            l.over_ms = if stars == 0 { speeding_for(l.over_ms, star_speed(speed, limit), past) } else { 0 };
            if stars == 0 {
                traffic(image, me, car, him, speed, limit, l, now);
            }
        } else {
            l.traffic = 0;
            l.over_ms = speeding_for(l.over_ms, false, past);
        }
        if stars == 0 {
            l.drivers.clear();
            (l.tell_at, l.tells) = (0, 0);
        }
        stop::tick(image, me, car, him, stars, busy || afloat, l, now);
        if stars != 1 || busy || afloat || !drives || l.stop.on() || cfg::int(K::POLICE_PULL_OVER) == 0 {
            l.at_door = None;
        } else if speed < 1.5 {
            let near = people_within(image, him, AT_DOOR_M);
            if near.iter().any(|p| p.0 != me && is_cop(image, p.0, l) && call(image + DEAD_OR_DYING, &[p.0[0], p.0[1], 1])[0] & 0xff == 0 && call(image + VEHICLE_USING, &[p.0[0], p.0[1], 0])[..2] == [0; 2]) {
                l.at_door = Some(now);
            }
        } else if drove_off(l.at_door, now, speed) {
            l.at_door = None;
            accuse(image, me, car, him, 2);
            l.asked = Some((now, 2));
            tracing::info!("police: he drove off from a cop at his door: two stars");
        }
        longer_chase(image, me, if drives { car } else { [0; 2] }, him, if busy || afloat { 0 } else { stars }, past, l);
        keep_up(image, him, speed, stars > 0 && (!hides || l.stop.on()) && !busy && !afloat && drives && speed > 8.0, l, now);
        let theirs = send_patrol(image, !busy && !afloat && cfg::int(K::LHP_PATROL_MINUTES) != 0, stars, drives && speed > FAST, speed, him, past, l);
        patrols(image, maker, me, him, speed < 4.0, drives && speed > FAST, busy, theirs, past, l, now);
    }
}

/// # Safety
/// As `maker_tick`; `car` exists.
unsafe fn driver(image: usize, car: Entity) -> Entity {
    // SAFETY: by contract.
    let d = unsafe { call(image + PED_IN_SEAT, &[car[0], car[1], u64::from(u32::MAX)]) };
    [d[0], d[1]]
}

/// # Safety
/// As `maker_tick`.
unsafe fn is_cop(image: usize, ped: Entity, l: &mut Look) -> bool {
    // SAFETY: by contract.
    if let Some(&cop) = l.cops.get(&ped) {
        return cop;
    }
    // SAFETY: by contract; the title's own lookup, asked first: IS_COP takes
    // for granted that the ped has this part.
    unsafe {
        let mind: extern "win64" fn(u32) -> usize = std::mem::transmute(image + PED_MIND);
        if image + PED_MIND == 0 || ped_id(image, ped).is_none_or(|id| mind(id) == 0) {
            return false;
        }
        let cop = call(image + IS_COP, &ped)[0] & 0xff != 0;
        l.cops.insert(ped, cop);
        cop
    }
}

/// A cop within `r` who sees him, and how far away; within `hears` it doesn't
/// matter which way he looks.
///
/// # Safety
/// As `maker_tick`.
unsafe fn watched(image: usize, me: Entity, him: Pos, r: f32, hears: f32, l: &mut Look) -> Option<(Entity, f32)> {
    // SAFETY: by contract.
    unsafe { watched_by(image, me, him, r, hears, None, l) }
}

/// The same; or only one at the wheel of a police car, of the patrols made here
/// (true) or none of them.
///
/// # Safety
/// As `maker_tick`.
unsafe fn watched_by(image: usize, me: Entity, him: Pos, r: f32, hears: f32, drives: Option<bool>, l: &mut Look) -> Option<(Entity, f32)> {
    // SAFETY: by contract, throughout.
    unsafe {
        let yes = |native: Addr, cells: &[u64]| image + native != 0 && call(image + native, cells)[0] & 0xff != 0;
        let mut near = people_within(image, him, r);
        near.retain(|p| is_cop(image, p.0, l));
        let cars: Vec<Entity> = l.patrols.iter().map(|p| p.car).collect();
        near.iter().find(|p| {
            let [a, b] = p.0;
            let at_the_wheel = |ours: bool| {
                let c = call(image + VEHICLE_USING, &[a, b, 0]);
                let car = [c[0], c[1]];
                car != [0; 2] && yes(LAW_CAR, &car) && driver(image, car) == p.0 && ours == cars.contains(&car)
            };
            !yes(DEAD_OR_DYING, &[a, b, 1]) && (drives.is_none() || same_level(p.2, him)) && drives.is_none_or(at_the_wheel) && (dist(p.2, him) < hears || yes(FACING, &[a, b, me[0], me[1], bits(100.0)])) && sees(image, p.0, me)
        }).map(|p| (p.0, dist(p.2, him)))
    }
}

/// How long he has been too fast: kept through a short dip, gone after as long
/// at an ordinary speed.
fn speeding_for(had: u64, over: bool, past: u64) -> u64 {
    if over { had + past } else { had.saturating_sub(past) }
}

/// What the game counts since he drove against the traffic is about now. Its
/// answer is 0 too when it has none, so a real count must have been seen first.
fn wrong_way(since: i32, counted: bool) -> bool {
    counted && (0..=900).contains(&since)
}

/// Whether a car that comes the other way, at `to` from his (right, ahead), shows
/// that he is on the wrong side: here they drive on the right, so it has to pass on
/// his left. On a highway the other way is beyond a barrier, and one in the next
/// lane is enough, on either side.
fn comes_at_him(to: [f32; 2], fast_road: bool) -> bool {
    let least = if fast_road { -4.0 } else { 1.5 };
    (least..12.0).contains(&to[0]) && (2.0..if fast_road { 40.0 } else { 30.0 }).contains(&to[1])
}

/// Two that come at him within so long; he counts as on the wrong side so long
/// after the last.
const CAME_MS: u64 = 5_000;
const AGAINST_MS: u64 = 3_000;

/// The same by the cars around him. ("i drove wrong way infront of him he didnt
/// react", the owner, 2027-01-02: the game's own count said nothing at all.)
///
/// # Safety
/// As `maker_tick`; he drives `car`.
unsafe fn against_them(image: usize, car: Entity, him: Pos, limit: f32) -> bool {
    let fast_road = limit >= 65.0 * MPH;
    // SAFETY: by contract; handles of the title's pool, read now.
    unsafe {
        let turned = |e: Entity| f32::from_bits(call(image + HEADING, &e)[0] as u32);
        let (s, c) = turned(car).sin_cos();
        vehicles_near(image, him, 42.0).into_iter().any(|(_, at, e)| {
            let v = [at[0] - him[0], at[1] - him[1]];
            if (at[2] - him[2]).abs() > 2.5 || !comes_at_him([v[0] * c + v[1] * s, v[1] * c - v[0] * s], fast_road) {
                return false;
            }
            let it = entity_handle(image, e);
            if it == [0; 2] {
                return false;
            }
            let h = turned(it);
            it != car && h.cos() * c + h.sin() * s < -0.94 && f32::from_bits(call(image + ENTITY_SPEED, &it)[0] as u32) > 2.0
        })
    }
}

/// A red light he ran within these ms still counts at a look (they are about
/// 700 ms apart: one or two looks for a cop to have seen it).
const RED_MS: i32 = 1_500;

/// Whether he ran a red light just now; as [`wrong_way`].
fn ran_red(since: i32, counted: bool) -> bool {
    counted && (0..=RED_MS).contains(&since)
}

/// Whether `speed` on a road of `limit` is what a cop gives a star for.
pub(super) fn star_speed(speed: f32, limit: f32) -> bool {
    cfg::int(K::POLICE_TRAFFIC_STAR) != 0 && speed >= 7.0 && too_fast(speed, limit, cfg::int(K::POLICE_SPEEDING_OVER) as f32 * MPH)
}

/// One star for speeding, the wrong side of the road or a red light, if a cop
/// sees it.
///
/// # Safety
/// As `maker_tick`; he drives.
#[allow(clippy::too_many_arguments)]
unsafe fn traffic(image: usize, me: Entity, car: Entity, him: Pos, speed: f32, limit: f32, l: &mut Look, now: u64) {
    if cfg::int(K::POLICE_TRAFFIC_STAR) == 0 {
        l.traffic = 0;
        return;
    }
    // SAFETY: by contract, throughout.
    unsafe {
        let ago = |native: Addr| if image + native == 0 { -1 } else { call(image + native, &[0])[0] as i32 };
        let red_ago = ago(RAN_RED);
        l.red_counted |= red_ago > 5_000;
        let red = ran_red(red_ago, l.red_counted);
        if red {
            let at = now.saturating_sub(red_ago as u64);
            if at > l.red_at + 1_000 {
                tracing::info!("police: he ran a red light at {:.0} mph", speed / MPH);
            }
            l.red_at = at;
        }
        if speed < 7.0 && !red || l.wanted_at != 0 && now < l.wanted_at + TRAFFIC_REST_MS {
            l.traffic = 0;
            return;
        }
        let since = ago(AGAINST);
        l.counted |= since > 5_000;
        // (One such car may be a mistake, two within a few seconds are none.)
        if speed >= 7.0 && against_them(image, car, him, limit) {
            if l.came_at.is_some_and(|t| now < t + CAME_MS) {
                if now > l.against_till {
                    tracing::info!("police: he drives against the traffic, {:.0} mph, limit {:.0}", speed / MPH, limit / MPH);
                }
                l.against_till = now + AGAINST_MS;
            }
            l.came_at = Some(now);
        }
        let against = speed >= 7.0 && (wrong_way(since, l.counted) || now < l.against_till);
        if !red && !against && !star_speed(speed, limit) {
            l.traffic = 0;
            return;
        }
        // (Twice in a row he does it; once is enough for a cop to see it. A red
        // light is over in a moment.)
        l.traffic = l.traffic.saturating_add(1);
        if l.traffic < 2 && !red {
            return;
        }
        // (Only one of the game's own at the wheel pulls him over, no patrol made
        // here; that one gives its star as before. One on foot gives none.)
        let pulls = cfg::int(K::POLICE_PULL_OVER) != 0;
        let seen = watched_by(image, me, him, if pulls { SEES_STOP_M } else { SEES_TRAFFIC_M }, HEARS_M, pulls.then_some(false), l);
        let own = if pulls && seen.is_none() { watched_by(image, me, him, SEES_TRAFFIC_M, HEARS_M, Some(true), l) } else { None };
        let Some((cop, far)) = seen.or(own) else { return };
        l.traffic = 0;
        accuse(image, me, car, him, 1);
        l.asked = Some((now, 1));
        l.wanted_at = now;
        let why = if red { stop::Why::RedLight } else if against { stop::Why::WrongWay } else { stop::Why::Speeding };
        if pulls && (seen.is_some() || TROOPERS_STOP) {
            let c = call(image + VEHICLE_USING, &[cop[0], cop[1], 0]);
            // (One of ours is the stop's from here on, and the game's own after it.)
            l.patrols.retain(|p| p.car != [c[0], c[1]]);
            stop::begins(image, me, l, (cop, [c[0], c[1]]), car, him, why, speed, now);
        }
        let did = if red {
            "running a red light"
        } else if against {
            "on the wrong side"
        } else {
            "speeding"
        };
        tracing::info!("police: a cop {far:.0} m away saw him {did} at {:.0} mph, limit {:.0}: one star asked, {} now", speed / MPH, limit / MPH, call(image + GET_WANTED, &me)[0] as i32);
    }
}

/// A longer chase brings a star more, up to three. It is asked for as a crime
/// more on the game's own count, so what else he does adds to it as always, and
/// only while they see him, so it never gets in the way of losing them.
///
/// # Safety
/// As `maker_tick`; `car` is the one he drives, or none.
unsafe fn longer_chase(image: usize, me: Entity, car: Entity, him: Pos, stars: i32, past: u64, l: &mut Look) {
    let set = cfg::int(K::POLICE_CHASE_STAR_SECONDS).max(0) as u64 * 1_000;
    // SAFETY: by contract, throughout.
    unsafe {
        let running = (1..CHASE_STARS).contains(&stars) && image + LOST_SIGHT != 0 && call(image + LOST_SIGHT, &me)[0] & 0xff == 0 && {
            let e = if car == [0; 2] { me } else { car };
            // (Not while he stands there and gives up.)
            f32::from_bits(call(image + ENTITY_SPEED, &e)[0] as u32) > if car == [0; 2] { 2.0 } else { 5.0 }
        };
        let (again, level) = match climb(&mut l.climb, stars, running, past, set) {
            Up::No => return,
            Up::Ask(level) => (false, level),
            Up::AskAgain(level) => (true, level),
        };
        if again || car == [0; 2] {
            wanted_unseen(image, me, level);
        } else {
            accuse(image, me, car, him, level);
        }
        tracing::info!("police: a long chase at {stars} stars: {level} asked{}, {} now", if again { " again" } else { "" }, call(image + GET_WANTED, &me)[0] as i32);
    }
}

/// # Safety
/// As `maker_tick`.
unsafe fn keep_up(image: usize, him: Pos, speed: f32, chase: bool, l: &mut Look, now: u64) {
    let set = percent(K::POLICE_CHASE_POWER);
    if [CHEAT_POWER, TOP_SPEED, MODEL_IS_CAR].iter().any(|&a| image + a == 0) {
        return;
    }
    // SAFETY: by contract, throughout.
    unsafe {
        let power = |car: Entity, more: f32| {
            call(image + CHEAT_POWER, &[car[0], car[1], bits(1.0 + more)]);
            // (Half as much in top speed, in percent.)
            call(image + TOP_SPEED, &[car[0], car[1], bits(more * 50.0)]);
        };
        if !chase || set <= 0.0 {
            // Over (or he is on foot): all as they were.
            l.chasers.clear();
            for car in std::mem::take(&mut l.boosted) {
                if call(image + DOES_EXIST, &car)[0] & 0xff != 0 {
                    power(car, 0.0);
                }
            }
            return;
        }
        if now < l.chase_at {
            return;
        }
        l.chase_at = now + LOOK_MS;
        l.boosted.retain(|c| call(image + DOES_EXIST, c)[0] & 0xff != 0);
        // Ours are known. (dev333's log, 2026-12-31 05:48 UTC: 0 police cars with
        // two of them after him: in town the parked cars nearer by took all the
        // questions of a look, over and over.)
        for p in &l.patrols {
            l.drivers.insert(p.car, (true, u64::MAX));
        }
        if let Some(car) = l.stop.car() {
            l.drivers.insert(car, (true, u64::MAX));
        }
        let mut all: Vec<_> = vehicles_near(image, him, CHASE_M).into_iter().map(|(_, at, e)| (dist(at, him), e)).filter(|v| v.0 > 1.0).collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (mut asked, mut police) = (0, Vec::new());
        for (far, e) in all {
            let car = entity_handle(image, e);
            if car == [0; 2] {
                continue;
            }
            // Whose car it is, is asked once a chase; few new ones at a look, as
            // each question holds the game up. A car nobody (known) drives yet
            // is asked about again: the police's come first and their drivers
            // after (dev326 never asked again, and helped none of them).
            let ours = match l.drivers.get(&car) {
                Some(&(ours, till)) if now < till => ours,
                _ if asked >= 16 => continue,
                _ => {
                    asked += 1;
                    // (All 64 bits of it: cut to 32, no car was one, which is
                    // why dev325 to dev327 never helped anybody.)
                    let model = call(image + ENTITY_MODEL, &car)[0];
                    let is_car = model != 0 && call(image + MODEL_IS_CAR, &[model])[0] & 0xff != 0;
                    let law = is_car && image + LAW_CAR != 0 && call(image + LAW_CAR, &car)[0] & 0xff != 0;
                    let ped = if is_car && !law { driver(image, car) } else { [0; 2] };
                    let ours = law || ped != [0; 2] && is_cop(image, ped, l);
                    let sure = ours || !is_car || l.cops.contains_key(&ped);
                    let again = if model == 0 || law { AGAIN_MS } else { 10 * AGAIN_MS };
                    l.drivers.insert(car, (ours, if sure && model != 0 { u64::MAX } else { now + again }));
                    ours
                }
            };
            if !ours {
                continue;
            }
            let ped = driver(image, car);
            if ped == [0; 2] || !is_cop(image, ped, l) {
                // (Parked, or somebody took it.)
                if l.boosted.contains(&car) {
                    power(car, 0.0);
                    l.boosted.retain(|c| *c != car);
                }
                continue;
            }
            // "lhp should be the most elite law enforcement unit in the state" (the
            // owner, 2026-12-31): never without more power, and the most of it.
            let elite = TROOPERS.contains(&call(image + ENTITY_MODEL, &ped)[0]);
            police.push((far, car, elite));
            if far < CLOSE_M && !elite {
                if l.boosted.contains(&car) {
                    power(car, 0.0);
                    l.boosted.retain(|c| *c != car);
                }
                continue;
            }
            if far < BEHIND_M && !elite && !l.boosted.contains(&car) {
                continue;
            }
            power(car, more_power(far, elite, set));
            // (Only what drives now has the speed: said again at each look.)
            if image + CRUISE_SPEED != 0 {
                call(image + CRUISE_SPEED, &[ped[0], ped[1], bits(CHASE_SPEED)]);
            }
            if !l.boosted.contains(&car) {
                for (a, v) in [(DRIVER_ABILITY, 1.0), (DRIVER_AGGRESSION, 1.0)] {
                    if image + a != 0 {
                        call(image + a, &[ped[0], ped[1], bits(v)]);
                    }
                }
            }
            if !l.boosted.contains(&car) {
                l.boosted.push(car);
            }
        }
        l.chasers = police.iter().take(4).map(|p| (p.1, p.2)).collect();
        if now >= l.tell_at && l.tells < TELLS {
            (l.tell_at, l.tells) = (now + TELL_MS, l.tells + 1);
            let of = |v: f32| (v / 0.447_04).round() as i32;
            let them: Vec<String> = police.iter().take(4).map(|&(far, car, elite)| format!("{}{far:.0} m {} mph{}", if elite { "LHP " } else { "" }, of(f32::from_bits(call(image + ENTITY_SPEED, &car)[0] as u32)), if l.boosted.contains(&car) { " more power" } else { "" })).collect();
            tracing::info!("police: chase: he does {} mph, {} police cars [{}]", of(speed), police.len(), them.join(", "));
        }
    }
}

/// Those behind him on a straight are helped along, at each of the maker's
/// ticks (about 100 ms), so that it is smooth.
///
/// # Safety
/// As `maker_tick`.
unsafe fn help(image: usize, me: Entity, l: &mut Look, now: u64) {
    if l.chasers.is_empty() && STARS.load(Ordering::Relaxed) == 0 || !crate::modsave::ready() || [FORWARD_SPEED, HEADING].iter().any(|&a| image + a == 0) {
        l.him_was = None;
        l.trail.clear();
        l.cars_were.clear();
        return;
    }
    // SAFETY: by contract, throughout.
    unsafe {
        let place_of = |e: &Entity| unplace(&call(image + GET_COORDS, &[e[0], e[1], 1]));
        let him = place_of(&me);
        let Some((was, t)) = l.him_was.filter(|w| now < w.1 + 600) else {
            l.him_was = Some((him, now));
            return;
        };
        if now < t + 80 {
            return;
        }
        l.him_was = Some((him, now));
        let dt = (now - t) as f32 / 1_000.0;
        let way = [him[0] - was[0], him[1] - was[1]];
        let his = way[0].hypot(way[1]) / dt;
        if his > 120.0 {
            l.trail.clear();
            return;
        }
        if l.trail.back().is_none_or(|p| dist(p.0, him) >= STEP_M) {
            if l.trail.len() >= TRAIL {
                l.trail.pop_front();
            }
            l.trail.push_back((him, his));
        }
        for (car, elite) in &l.chasers {
            if call(image + DOES_EXIST, car)[0] & 0xff == 0 {
                continue;
            }
            let at = place_of(car);
            let to = [him[0] - at[0], him[1] - at[1]];
            let turn = f32::from_bits(call(image + HEADING, car)[0] as u32);
            let ahead = [-turn.sin(), turn.cos()];
            let its = f32::from_bits(call(image + ENTITY_SPEED, car)[0] as u32);
            let Some(was) = l.cars_were.insert(*car, at) else { continue };
            let goes = [at[0] - was[0], at[1] - was[1]];
            // (Never while it slides or turns: it would leave the road.)
            if goes[0].hypot(goes[1]) < 0.3 || same_way(goes, ahead) < 0.985 {
                continue;
            }
            let bend = bends(&l.trail, at);
            if his < 8.0 || bend.is_some_and(|(_, road)| same_way(road, ahead) < 0.97) {
                continue;
            }
            // (Not on his way, it is only helped to a speed any bend allows.)
            let most = bend.map_or(24.0, |b| b.0);
            let Some(v) = helped(his, its, dist(at, him), ahead, to, way, *elite, dt).map(|v| v.min(most)).filter(|v| *v > its) else { continue };
            let r = its.clamp(20.0, 45.0);
            // (1: the map; nothing in its way.)
            if ray(image, [at[0], at[1], at[2] + 1.0], [at[0] + ahead[0] * r, at[1] + ahead[1] * r, at[2] + 1.5], 1).is_none() {
                call(image + FORWARD_SPEED, &[car[0], car[1], bits(v), 0]);
            }
        }
    }
}

/// The highway patrol's livery: the police preset is put on some frames later
/// and brings its own, so it is read back and put on again (dev325's log:
/// livery 888559ca).
///
/// # Safety
/// As `maker_tick`; the patrol's car exists.
unsafe fn paint(image: usize, p: &mut Patrol) {
    const TIMES: u8 = 8;
    if p.paint > TIMES || [ITEM_IN_SLOT, ADD_MOD_ITEM, REMOVE_MOD_ITEM].iter().any(|&a| image + a == 0) {
        return;
    }
    // (No mod part yet: ADD_MOD_ITEM would read from nowhere.)
    // SAFETY: by contract.
    if unsafe { lottest::plate_bytes(image, p.car) }.is_none() {
        return;
    }
    let [a, b] = p.car;
    // SAFETY: by contract.
    unsafe {
        let on = call(image + ITEM_IN_SLOT, &[a, b, u64::from(LIVERY_SLOT)])[0] as u32;
        if on == LHP_LIVERY {
            tracing::info!("police: the patrol car has the highway patrol's livery, after {} more tries", p.paint);
            p.paint = TIMES + 1;
            return;
        }
        if p.paint == TIMES {
            tracing::warn!("police: the patrol car keeps livery {on:08x}");
        } else {
            if on != 0 && p.paint >= 2 {
                call(image + REMOVE_MOD_ITEM, &[a, b, u64::from(on)]);
            }
            for item in [LHP_LIVERY, LHP_LIGHTS] {
                call(image + ADD_MOD_ITEM, &[a, b, u64::from(item)]);
            }
        }
        p.paint += 1;
    }
}

/// What a trooper does on the way: lights and siren, "pull over", and the police
/// hear that he is seen ("the lhp doesnt have lights active", "he doesnt try to
/// tell me to pull over", "the game doesnt detect the lhp car as a cop", the
/// owner, 2026-12-31 04:28 UTC: with a task of ours the trooper's own police mind
/// stands still, so it is done for him).
///
/// # Safety
/// As `maker_tick`; both exist.
unsafe fn after_him(image: usize, p: &mut Patrol, me: Entity, far: f32, now: u64) {
    let ([a, b], [t0, t1]) = (p.car, p.trooper);
    // SAFETY: by contract, throughout.
    unsafe {
        let yes = |native: Addr, cells: &[u64]| image + native != 0 && call(image + native, cells)[0] & 0xff != 0;
        // The game's own mind has its moment to do it. Not before its parts are on
        // (`paint`): new parts, and nothing is heard (dev331: "no siren from lhp",
        // with the game saying it was on). Off first: only going on starts the sound.
        if !p.siren && p.paint > 8 && image + SIREN != 0 && (p.hunts || now > p.brain_at + 2_000) {
            let was = yes(SIREN_ON, &p.car);
            if was && p.brain {
                tracing::info!("police: the highway patrol's siren and lights: the game's own");
            } else {
                if image + MUTED != 0 {
                    call(image + MUTED, &[a, b, 0]);
                }
                if was {
                    call(image + SIREN, &[a, b, 0]);
                }
                call(image + SIREN, &[a, b, 1]);
                tracing::info!("police: the highway patrol's siren and lights: {was} -> {}", yes(SIREN_ON, &p.car));
            }
            p.siren = true;
        }
        // (Only for one with a task of ours: the game's own mind has its own
        // eyes. And only as far as it could know him, looking his way.)
        if p.hunts && far < TELLS_M && now >= p.told_at + 2_000 && (far < HEARS_M || yes(FACING, &[t0, t1, me[0], me[1], bits(100.0)])) && image + SPOTTED != 0 && image + LOST_SIGHT != 0 && sees(image, p.trooper, me) {
            let lost = yes(LOST_SIGHT, &me);
            // (Without a cop to it the game takes a full look at him: face and
            // clothes were known at once. It is done when the call is back.)
            if LEARN_WAS.load(Ordering::Acquire) != 0 {
                REPORTS.store(true, Ordering::Release);
                call(image + SPOTTED, &[me[0], me[1], 0]);
                REPORTS.store(false, Ordering::Release);
            }
            if lost || p.told_at == 0 {
                tracing::info!("police: the highway patrol sees him, {far:.0} m; out of their sight {lost} -> {}", yes(LOST_SIGHT, &me));
            }
            p.told_at = now;
        }
        if far > 60.0 || now < p.shout_at || p.shouts >= 12 || [HAS_LINE, SAY].iter().any(|&a| image + a == 0) {
            return;
        }
        let lines = p.lines.get_or_insert_with(|| ORDERS.iter().map(|n| crate::shopdrunk::joaat(n)).filter(|&h| yes(HAS_LINE, &[t0, t1, u64::from(h), 1])).collect());
        let line = (!lines.is_empty()).then(|| lines[p.shouts as usize % lines.len()]);
        let began = line.is_some_and(|h| {
            let mut block = crate::shopdrunk::to_say(h);
            call(image + SAY, &[t0, t1, block.as_mut_ptr() as u64])[0] & 0xff != 0
        });
        if p.shouts == 0 {
            tracing::info!("police: the trooper has {} of the {} lines to stop a car, said one {began}", lines.len(), ORDERS.len());
        }
        p.shouts += 1;
        p.shout_at = now + 9_000 + u64::from(p.shouts) * 700;
    }
}

/// # Safety
/// As `maker_tick`.
#[allow(clippy::too_many_arguments)]
unsafe fn patrols(image: usize, maker: super::Maker, me: Entity, him: Pos, slow: bool, fast: bool, busy: bool, theirs: bool, past: u64, l: &mut Look, now: u64) {
    let minutes = cfg::int(K::LHP_PATROL_MINUTES);
    // SAFETY: by contract, throughout; only what was made here is touched.
    unsafe {
        let there = |e: Entity| e != [0; 2] && call(image + DOES_EXIST, &e)[0] & 0xff != 0;
        let stars = STARS.load(Ordering::Relaxed);
        let hides = hidden(l.lost, now);
        l.patrols.retain_mut(|p| {
            if !there(p.car) {
                return false;
            }
            paint(image, p);
            let far = dist(unplace(&call(image + GET_COORDS, &[p.car[0], p.car[1], 1])), him);
            // Five of eight stood still a moment after they were made (dev332's
            // log): pushed off again till it rolls.
            if now < p.born.0 + 4_000 && image + FORWARD_SPEED != 0 && there(p.trooper) && driver(image, p.car) == p.trooper {
                let its = f32::from_bits(call(image + ENTITY_SPEED, &p.car)[0] as u32);
                if its < 8.0 {
                    call(image + FORWARD_SPEED, &[p.car[0], p.car[1], bits(p.born.1), 0]);
                    tracing::info!("police: the new patrol car did {its:.0} m/s, pushed off to {:.0}", p.born.1);
                }
            }
            // A star: it goes after him by itself, and is the game's own once he
            // stops (it knows how to arrest him) or the star is gone. Drives he
            // off again, so does it.
            // (Told to chase him at sea it drove into the water.)
            // (And while one of the game's own pulls him over they stay out of it.)
            let chase = stars > 0 && !in_mission() && !l.afloat && !l.stop.on() && image + CHASE != 0;
            // From near it is the game's own police mind that chases him: on dev331
            // the regular cops did 115 mph 4 m behind him and the trooper, with a
            // chase task of ours, fell back ("regular cops do a lot better than
            // lhp", the owner, 2026-12-31 04:46 UTC). Ours brings it near.
            p.brain &= chase;
            if !chase {
                p.nearest = f32::MAX;
            }
            let able = chase && !slow && far < 400.0 && there(p.trooper)
                && call(image + DEAD_OR_DYING, &[p.trooper[0], p.trooper[1], 1])[0] & 0xff == 0
                && driver(image, p.car) == p.trooper;
            // A chase task of ours always knows where he is: given back to the
            // game's own mind, which has to look for him.
            if hides && p.hunts && there(p.trooper) {
                call(image + CLEAR_TASKS, &[p.trooper[0], p.trooper[1], 1, 0]);
                for e in [p.trooper, p.car] {
                    let mut h = e;
                    call(image + LET_GO, &[h.as_mut_ptr() as u64]);
                }
                (p.hunts, p.brain, p.brain_at, p.met, p.free, p.dull) = (false, true, now, true, true, false);
                tracing::info!("police: the highway patrol lost him too, {far:.0} m away: it searches");
            }
            if able {
                let its = f32::from_bits(call(image + ENTITY_SPEED, &p.car)[0] as u32);
                if !p.brain && !p.dull && own_mind(far, its) {
                    call(image + CLEAR_TASKS, &[p.trooper[0], p.trooper[1], 1, 0]);
                    if !p.free {
                        for e in [p.trooper, p.car] {
                            let mut h = e;
                            call(image + LET_GO, &[h.as_mut_ptr() as u64]);
                        }
                    }
                    if p.siren {
                        // (The game puts its own on.)
                        p.siren = false;
                        call(image + SIREN, &[p.car[0], p.car[1], 0]);
                    }
                    (p.brain, p.brain_at, p.hunts, p.met, p.free) = (true, now, false, true, true);
                    tracing::info!("police: the highway patrol goes after him as the game's own cops do, {far:.0} m away");
                } else if !p.hunts && !p.brain && far < p.nearest + PASSED_M {
                    // Ahead of him, or he comes nearer: it waits for him.
                    p.nearest = p.nearest.min(far);
                } else if !hides && !p.hunts && (!p.brain || p.brain_at + 6_000 < now && far > 200.0 || p.brain && p.brain_at + 1_500 < now && far > 30.0 && its < 4.0) {
                    if p.free {
                        for e in [p.trooper, p.car] {
                            call(image + MISSION_ENTITY, &[e[0], e[1], 1, 1]);
                        }
                    }
                    p.dull |= p.brain && its < 4.0;
                    (p.hunts, p.met, p.free, p.brain) = (true, true, false, false);
                    call(image + CHASE, &[p.trooper[0], p.trooper[1], me[0], me[1], CHASE_FLAGS]);
                    tracing::info!("police: the highway patrol goes after him, {far:.0} m away, it does {its:.0} m/s{}", if p.dull { ", the game's own mind stood still" } else { "" });
                }
            }
            if p.siren && (stars == 0 || l.afloat) {
                p.siren = false;
                call(image + SIREN, &[p.car[0], p.car[1], 0]);
            }
            if (p.hunts || p.brain) && chase && there(p.trooper) {
                after_him(image, p, me, far, now);
            }
            if p.free {
                return true;
            }
            if far > 720.0 {
                remove(image, p.car, p.trooper);
                return false;
            }
            if far < 160.0 && !p.met {
                p.met = true;
                tracing::info!("police: a highway patrol car is {far:.0} m from him");
            }
            // He passed it, or they are after him: the game's own from now on,
            // as any patrol. (Given away at 160 m, as on dev326, the game was
            // free to take it off the road before he saw it.)
            if p.hunts && chase && !(slow && far < 45.0) {
                return true;
            }
            if p.met && (p.hunts || far > 260.0 || stars > 0) {
                if p.hunts && there(p.trooper) {
                    call(image + CLEAR_TASKS, &[p.trooper[0], p.trooper[1], 1, 0]);
                }
                (p.free, p.hunts) = (true, false);
                for e in [p.trooper, p.car] {
                    let mut h = e;
                    if there(e) {
                        call(image + LET_GO, &[h.as_mut_ptr() as u64]);
                    }
                }
                tracing::info!("police: a highway patrol car {far:.0} m from him is the game's own now");
            }
            true
        });
        let way = l.was.map(|w| [him[0] - w.0[0], him[1] - w.0[1]]);
        l.was = Some((him, now));
        // (In a chase none is made: those the game sends become the patrol's.)
        let theirs = theirs && stars > 0;
        if theirs && matches!(l.making, Some((Making::Model { .. }, _))) {
            l.making = None;
            call(image + MODEL_RELEASE, &[BUFFALO]);
        }
        if let Some((making, at)) = l.making.take() {
            let mut at = at;
            l.making = make(image, maker, me, him, making, &mut at, l, now).map(|m| (m, at));
            return;
        }
        if theirs {
            return;
        }
        if stars == 0 {
            l.join_ms = JOINS_MS;
            (l.found, l.backup) = (false, 0);
        } else if !l.found && !hides && l.patrols.iter().any(|p| p.brain || p.hunts) {
            l.found = true;
            l.seed = l.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            l.backup = partners(cfg::int(K::LHP_BACKUP), l.seed);
            l.backup_at = now + BACKUP_FIRST_MS;
            tracing::info!("police: the highway patrol found him: {} more are on their way", l.backup);
        }
        let more = stars > 0 && l.backup > 0;
        if minutes == 0 || busy || l.afloat || l.stop.on() || !fast && !more || hides || [DRIVE_WANDER, LET_GO, INTO_VEHICLE].iter().any(|&a| image + a == 0) {
            return;
        }
        // In a chase one joins from behind; else one drives ahead of him.
        // ("where is lhp ... it takes a while for lhp to spawn", the owner, 04:18
        // UTC: none was made while he was wanted, which was most of the time.)
        let wanted = stars > 0;
        let (due, most) = if wanted {
            l.join_ms = l.join_ms.saturating_sub(past);
            if more { (now >= l.backup_at, 1 + cfg::int(K::LHP_BACKUP).max(0) as usize) } else { (l.join_ms == 0, if stars == 1 { 1 } else { PATROLS }) }
        } else {
            l.fast_ms += past;
            (l.fast_ms >= l.every, PATROLS)
        };
        // "if i do 20 over too long they spawn ahead waiting (roleplaying someone
        // called in a speeding driver) like in real life" (the owner, 2026-12-31).
        let seconds = cfg::int(K::LHP_CALLED_SECONDS).max(0) as u64;
        let called = !wanted && seconds > 0 && l.over_ms >= seconds * 1_000 && (l.called_at == 0 || now > l.called_at + CALLED_AGAIN_MS) && image + ON_ROAD != 0;
        // "wouldnt 8 minutes of fast driving be too long", "atleast have like speed
        // traps from lhp in highways" (the owner, 2026-12-31 17:55 UTC): on a
        // highway the patrol that is due stands by the road, out of sight ahead.
        let speed = way.map_or(0.0, |w| w[0].hypot(w[1])) * 1_000.0 / past.max(1) as f32;
        // (By its own count, and there is no other patrol on a highway then.)
        let traps = !called && !wanted && cfg::int(K::LHP_SPEED_TRAPS) != 0 && image + ON_ROAD != 0 && {
            let limit = road_limit(image, him);
            let on = highway_road(limit);
            // (Were the limits of this map's highways other than thought, this tells.)
            if !on && speed >= HIGHWAY {
                l.no_road_ms += past;
                if l.no_road_ms >= 60_000 {
                    l.no_road_ms = 0;
                    tracing::info!("police: a minute at 50 mph or more, no highway: this road's limit is {:.0} mph", limit / MPH);
                }
            }
            on
        };
        if traps {
            l.road_ms += past;
            if l.road_ms < l.trap_every || now < l.trap_at {
                return;
            }
            l.trap_at = now + TRAP_TRIES_MS;
        }
        let trap = traps;
        if !trap && !due && !called || !spawn_allowed(image) {
            return;
        }
        let near = l.patrols.iter().filter(|p| !trap || p.trap).filter(|p| {
            let far = dist(unplace(&call(image + GET_COORDS, &[p.car[0], p.car[1], 1])), him);
            // (One that is stuck far behind is out of it.)
            far < if wanted { 650.0 } else { 600.0 } && !(wanted && far > 100.0 && f32::from_bits(call(image + ENTITY_SPEED, &p.car)[0] as u32) < 5.0)
        }).count();
        if near >= if trap { 1 } else { most } {
            return;
        }
        let Some(way) = way.map(|w| (w, w[0].hypot(w[1]))).filter(|w| w.1 > 4.0) else { return };
        let ([x, y], len) = way;
        let dir = [x / len, y / len];
        let good = |n: [f32; 4], range: std::ops::Range<f32>| {
            let here = [n[0], n[1], n[2]];
            range.contains(&dist(here, him)) && (n[2] - him[2]).abs() < 25.0 && vehicles_near(image, here, 12.0).is_empty()
        };
        // "have him join ahead of me" (the owner, 2026-12-31 04:58 UTC): on the road
        // before him, on his side of it when there is one, going his way. Only when
        // none is found for a while it comes from behind.
        let his = l.trail.back().map_or(0.0, |p| p.1);
        let far_ahead = wanted || called || trap;
        let d = if far_ahead { AHEAD_M + 40.0 + 1.5 * his } else { AHEAD_M };
        // ("so spawn ahead out of sight": something of the map between them, or far
        // enough that a car there is a dot.)
        let mut spot: Option<([f32; 4], f32)> = None;
        'all: for more in if far_ahead { &[0.0, 80.0][..] } else { &[0.0][..] } {
            for side in [0.0, 18.0, -18.0] {
                let far = d + more;
                let p = [him[0] + dir[0] * far + dir[1] * side, him[1] + dir[1] * far - dir[0] * side, him[2]];
                let Some(n) = hits::node(image, p) else { continue };
                if !good(n, if far_ahead { 230.0..620.0 } else { 220.0..420.0 }) {
                    continue;
                }
                let a = n[3].to_radians();
                let same = same_way([-a.sin(), a.cos()], dir);
                // (A speed trap rolls along on his side, so that he comes up to it.)
                if trap && same < 0.6 {
                    continue;
                }
                let hidden = ray(image, [him[0], him[1], him[2] + 1.5], [n[0], n[1], n[2] + 1.2], 1).is_some();
                if far_ahead && !hidden && dist([n[0], n[1], n[2]], him) < 330.0 {
                    continue;
                }
                let score = same + if hidden { 3.0 } else { 0.0 };
                if spot.is_none_or(|s| score > s.1 + 0.05) {
                    spot = Some((n, score));
                }
                if hidden && same > 0.6 {
                    break 'all;
                }
            }
        }
        let behind = wanted && spot.is_none() && l.join_tries >= 6;
        l.join_tries = if spot.is_some() || behind { 0 } else { l.join_tries.saturating_add(1) };
        let spot = if behind {
            on_his_way(&l.trail, JOINS_BACK_M).or_else(|| hits::node(image, [him[0] - dir[0] * BEHIND_HIM_M, him[1] - dir[1] * BEHIND_HIM_M, him[2]]).map(|mut n| {
                n[3] = along(n[3], dir);
                n
            })).filter(|&n| good(n, 60.0..260.0))
        } else {
            spot.map(|s| s.0)
        };
        let Some(n) = spot else { return };
        if call(image + IS_MODEL_IN_CDIMAGE, &[BUFFALO])[0] & 0xff == 0 {
            return;
        }
        if called {
            tracing::info!("police: {} s too fast, somebody called him in: the highway patrol drives {:.0} m ahead", l.over_ms / 1_000, dist([n[0], n[1], n[2]], him));
            (l.over_ms, l.called_at) = (0, now);
        }
        if trap {
            tracing::info!("police: a highway patrol speed trap drives {:.0} m ahead, after {} s on highways", dist([n[0], n[1], n[2]], him), l.road_ms / 1_000);
            l.road_ms = 0;
            l.trap_every = next_trap(minutes, l.seed);
        }
        l.trap = trap;
        l.join_behind = behind;
        if more {
            l.backup -= 1;
            l.backup_at = now + BACKUP_NEXT_MS;
            tracing::info!("police: highway patrol backup, {:.0} m {}, {} more to come", dist([n[0], n[1], n[2]], him), if behind { "behind" } else { "ahead" }, l.backup);
        }
        call(image + REQUEST_MODEL, &[BUFFALO]);
        l.making = Some((Making::Model { since: now }, n));
    }
}

/// # Safety
/// As `maker_tick`.
#[allow(clippy::too_many_arguments)]
unsafe fn make(image: usize, maker: super::Maker, me: Entity, him: Pos, making: Making, at: &mut [f32; 4], l: &mut Look, now: u64) -> Option<Making> {
    let mut here = [at[0], at[1], at[2]];
    // SAFETY: by contract, throughout.
    unsafe {
        match making {
            Making::Model { .. } if l.afloat => {
                call(image + MODEL_RELEASE, &[BUFFALO]);
                None
            }
            Making::Model { since } => {
                if call(image + MODEL_LOADED, &[BUFFALO])[0] & 0xff == 0 {
                    if now > since + 15_000 {
                        call(image + MODEL_RELEASE, &[BUFFALO]);
                        return None;
                    }
                    return Some(Making::Model { since });
                }
                // In a chase the place is taken only now: he goes 50 m a second.
                let joins = l.join_behind && STARS.load(Ordering::Relaxed) > 0;
                if let Some(n) = joins.then(|| on_his_way(&l.trail, JOINS_BACK_M)).flatten() {
                    (*at, here) = (n, [n[0], n[1], n[2]]);
                }
                // (He came near meanwhile: not in front of his eyes.)
                let car = (dist(here, him) > if joins { 60.0 } else { 130.0 } && vehicles_near(image, here, 9.0).is_empty()).then(|| lottest::start_vehicle(image, maker.native, BUFFALO, *at)).flatten();
                if car.is_none() {
                    call(image + MODEL_RELEASE, &[BUFFALO]);
                }
                car.map(|(task, pin)| Making::Car { task, pin, since: now })
            }
            Making::Car { task, mut pin, since } => {
                let Some((car, status)) = lottest::poll(image, task, &mut pin, since, now) else { return Some(Making::Car { task, pin, since }) };
                call(image + MODEL_RELEASE, &[BUFFALO]);
                if car == [0; 2] {
                    tracing::warn!("police: no patrol car (status {status})");
                    if status == 5 && now < since + 400 {
                        super::REFUSED.store(true, Ordering::Relaxed);
                    }
                    l.fast_ms = 0;
                    return None;
                }
                if l.afloat {
                    remove(image, car, [0; 2]);
                    return None;
                }
                let [a, b] = car;
                call(image + MISSION_ENTITY, &[a, b, 1, 1]);
                call(image + APPLY_PRESET, &[a, b, u64::from(POLICE_PRESET)]);
                // (Its livery: `paint`, once the preset is on.)
                l.seed = l.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let model = TROOPERS[(l.seed >> 9) as usize % 2];
                let beside = [at[0] + 3.0, at[1], at[2] + 1.0, at[3]];
                match staff::ask(image, maker, model, beside) {
                    Some((task, pin)) => Some(Making::Trooper { car, task, pin, since: now }),
                    None => {
                        remove(image, car, [0; 2]);
                        None
                    }
                }
            }
            Making::Trooper { car, task, mut pin, since } => {
                let Some((ped, status)) = lottest::poll(image, task, &mut pin, since, now) else { return Some(Making::Trooper { car, task, pin, since }) };
                l.fast_ms = 0;
                l.every = wait(cfg::int(K::LHP_PATROL_MINUTES), l.seed);
                l.join_ms = JOINS_NEXT_MS;
                if l.afloat {
                    remove(image, car, ped);
                    return None;
                }
                if ped == [0; 2] || call(image + DOES_EXIST, &car)[0] & 0xff == 0 {
                    tracing::warn!("police: no trooper (status {status})");
                    remove(image, car, ped);
                    return None;
                }
                let [a, b] = ped;
                call(image + MISSION_ENTITY, &[a, b, 1, 1]);
                call(image + GIVE_LOADOUT, &[a, b, LOADOUT, LOADOUT_STAGE]);
                call(image + INTO_VEHICLE, &[a, b, car[0], car[1], u64::from(u32::MAX)]);
                call(image + ENGINE_ON, &[car[0], car[1], 1, 1, 0]);
                let hunts = l.join_behind && STARS.load(Ordering::Relaxed) > 0 && !in_mission() && image + CHASE != 0;
                if hunts {
                    call(image + CHASE, &[a, b, me[0], me[1], CHASE_FLAGS]);
                } else {
                    call(image + DRIVE_WANDER, &[a, b, car[0], car[1], bits(CRUISE), STYLE, 1]);
                }
                // (It was under way already, as fast as he is.)
                let speed = if hunts { l.trail.back().map_or(30.0, |p| p.1 + 6.0).clamp(15.0, 66.0) } else { CRUISE };
                if image + FORWARD_SPEED != 0 {
                    call(image + FORWARD_SPEED, &[car[0], car[1], bits(speed), 0]);
                }
                let livery = call(image + ITEM_IN_SLOT, &[car[0], car[1], u64::from(LIVERY_SLOT)])[0] as u32;
                tracing::info!(
                    "police: a highway patrol car{} made {:.0} m from him at {here:.0?}, livery {livery:08x} (the patrol's {}), a cop {}",
                    if l.trap { ", a speed trap," } else { "" },
                    dist(here, him),
                    livery == LHP_LIVERY,
                    call(image + IS_COP, &ped)[0] & 0xff != 0
                );
                l.patrols.push(Patrol { car, trooper: ped, met: hunts, hunts, free: false, trap: l.trap, born: (now, speed), nearest: f32::MAX, brain: false, brain_at: 0, dull: false, siren: false, shout_at: 0, shouts: 0, lines: None, told_at: 0, paint: 0 });
                None
            }
        }
    }
}

/// # Safety
/// As `maker_tick`; both made here and still ours.
unsafe fn remove(image: usize, car: Entity, ped: Entity) {
    // SAFETY: by contract.
    unsafe {
        for (e, delete) in [(ped, DELETE_PED), (car, DELETE_VEHICLE)] {
            if e == [0; 2] || call(image + DOES_EXIST, &e)[0] & 0xff == 0 {
                continue;
            }
            let mut h = e;
            if delete == DELETE_PED {
                call(image + CLEAR_TASKS, &[e[0], e[1], 1, 0]);
            }
            call(image + MISSION_ENTITY, &[e[0], e[1], 1, 1]);
            call(image + delete, &[h.as_mut_ptr() as u64]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_city_comes_once_the_patrol_is_there() {
        assert!(!sends_patrol(false, 0, 4, false) && sends_patrol(true, 0, 4, false) && sends_patrol(true, 3, 4, false));
        assert!(!sends_patrol(true, 4, 4, false) && !sends_patrol(true, 0, 4, true));
    }

    #[test]
    fn a_speed_trap_every_minute_or_two_on_a_highway() {
        // (At the setting's 2 minutes.)
        for seed in [0u32, 0x8000, 0xff00, 0x1234_5678] {
            assert!((45_000..=135_000).contains(&next_trap(2, seed)));
        }
        // (A road's own 55 and 70 mph; a street's 40, and one not known.)
        assert_eq!([24.6, 31.3, 22.4, 17.9, -1.0].map(highway_road), [true, true, false, false, false]);
    }

    #[test]
    fn a_psycho_looks_peaceful_at_few_stars_only() {
        assert!([0, 1, 2].iter().all(|&s| seems_peaceful(s, 2, false)) && !seems_peaceful(3, 2, false));
        assert!(!seems_peaceful(1, 2, true) && !seems_peaceful(0, 0, false) && !seems_peaceful(1, 0, false));
        let him = 0x1000;
        TAKEN_FOR_PEACEFUL.store(him, Ordering::Release);
        // SAFETY: the ped it is set for never reaches the title's function.
        let record = unsafe { character(him) };
        TAKEN_FOR_PEACEFUL.store(0, Ordering::Release);
        assert!(std::mem::size_of_val(&PEACEFUL) > 0x148);
        // SAFETY: inside PEACEFUL.
        assert_eq!(unsafe { *((record + 0x144) as *const f32) }, 0.0);
    }

    #[test]
    fn a_cop_under_the_overpass_sees_no_speeding() {
        let him = [0.0, 0.0, 20.0];
        assert!(same_level([40.0, 0.0, 20.5], him) && same_level([50.0, 0.0, 16.5], him));
        assert!(!same_level([10.0, 0.0, 14.0], him) && !same_level([55.0, 0.0, 14.0], him));
    }

    #[test]
    fn driving_off_from_the_door_is_two_stars() {
        assert!(drove_off(Some(1_000), 3_000, 9.0));
        assert!(!drove_off(Some(1_000), 3_000, 2.0) && !drove_off(None, 3_000, 9.0) && !drove_off(Some(1_000), 20_000, 9.0));
    }

    #[test]
    fn a_trooper_is_left_to_himself_near_him_only() {
        assert!(own_mind(20.0, 0.0) && own_mind(40.0, 15.0));
        assert!(!own_mind(40.0, 0.0) && !own_mind(85.0, 30.0));
    }

    #[test]
    fn at_sea_till_he_is_ashore() {
        assert!(at_sea(false, true, true, || false) && at_sea(true, false, false, || false));
        assert!(!at_sea(true, false, false, || true) && !at_sea(true, false, true, || false));
        // (A car, or the street, was never the sea.)
        assert!(!at_sea(false, false, true, || false) && !at_sea(false, false, false, || false));
    }

    #[test]
    fn a_bend_is_no_hiding() {
        assert!(!hidden(None, 90_000));
        assert!(!hidden(Some(10_000), 11_000));
        assert!(hidden(Some(10_000), 13_000));
    }

    #[test]
    fn a_fast_car_hides_who_is_in_it() {
        assert!(a_blur(true, 40.0));
        assert!(!a_blur(true, 3.0));
        assert!(!a_blur(false, 40.0));
    }

    #[test]
    fn a_star_only_for_real_speeding_and_a_count_that_runs() {
        assert!(too_fast(25.0, 18.0, 4.5) && !too_fast(22.0, 18.0, 4.5) && !too_fast(50.0, -1.0, 4.5) && !too_fast(50.0, 0.0, 4.5));
        let mut had = 0;
        for over in [true, true, false, true] {
            had = speeding_for(had, over, 700);
        }
        assert_eq!((had, speeding_for(300, false, 700)), (1_400, 0));
        assert!(ran_red(0, true) && ran_red(1_400, true) && !ran_red(100, false) && !ran_red(1_600, true) && !ran_red(-1, true));
        // (Looked at from his seat: right, ahead.)
        assert!(comes_at_him([3.6, 20.0], false) && !comes_at_him([-3.6, 20.0], false) && !comes_at_him([3.6, -5.0], false));
        assert!(comes_at_him([-3.6, 35.0], true) && !comes_at_him([-8.0, 35.0], true));
        assert!(wrong_way(30, true) && !wrong_way(0, false) && !wrong_way(4_000, true) && !wrong_way(-1, true));
    }

    #[test]
    fn a_long_chase_goes_to_three_stars_and_no_further() {
        let mut c = Climb::default();
        let mut run = |stars, ms, seen| climb(&mut c, stars, seen, ms, 60_000);
        assert_eq!(run(1, 59_000, true), Up::No);
        // Out of their sight it doesn't count.
        assert_eq!(run(1, 50_000, false), Up::No);
        assert_eq!(run(1, 1_000, true), Up::Ask(2));
        assert_eq!(run(1, 700, true), Up::No);
        assert_eq!(run(1, 2_300, true), Up::AskAgain(2));
        assert_eq!(run(2, 89_000, true), Up::No);
        // The game's own star in between: from the start again.
        assert_eq!(run(1, 700, true), Up::No);
        assert_eq!(run(2, 89_000, true), Up::No);
        assert_eq!(run(2, 1_000, true), Up::Ask(3));
        for stars in [0, 3, 4, 5, 6] {
            assert_eq!(run(stars, 1_000_000, true), Up::No);
        }
        assert_eq!(climb(&mut Climb::default(), 1, true, 1_000_000, 0), Up::No);
    }

    #[test]
    fn they_are_helped_on_straights_behind_him_only() {
        let h = |its, gap, ahead, way, elite| helped(55.0, its, gap, ahead, [0.0, gap], way, elite, 0.1);
        let north = [0.0, 1.0];
        let v = h(40.0, 100.0, north, north, true).unwrap();
        assert!(v > 40.5 && v < 41.5);
        assert!(h(40.0, 100.0, north, north, false).unwrap() < v);
        // In a turn, coming the other way, near him, standing, or fast enough.
        assert_eq!(h(40.0, 100.0, [1.0, 0.0], north, true), None);
        assert_eq!(h(40.0, 100.0, north, [0.0, -1.0], true), None);
        assert_eq!((h(40.0, 15.0, north, north, true), h(0.0, 100.0, north, north, true), h(80.0, 100.0, north, north, true)), (None, None, None));
        // Faster than him in the end, so that the gap closes.
        assert!(h(60.0, 100.0, north, north, true).unwrap() > 60.0);
        assert_eq!((along(10.0, [0.0, 1.0]), along(170.0, [0.0, 1.0])), (10.0, 350.0));
    }

    #[test]
    fn a_trooper_brakes_for_the_bend_he_took() {
        // 100 m straight at 45 m/s, then a bend to the right at 15 m/s.
        let mut t = std::collections::VecDeque::new();
        for k in 0..13 {
            t.push_back(([0.0, k as f32 * 8.0, 0.0], if k < 11 { 45.0 } else { 15.0 }));
        }
        for k in 1..8 {
            t.push_back(([k as f32 * 8.0, 96.0, 0.0], 15.0));
        }
        let (far, road) = bends(&t, [1.0, 0.0, 0.0]).unwrap();
        let (near, _) = bends(&t, [0.0, 72.0, 0.0]).unwrap();
        assert!(far > 30.0 && far < 50.0 && near < 25.0, "{far} {near}");
        assert!(same_way(road, [0.0, 1.0]) > 0.99);
        assert!(bends(&t, [90.0, 0.0, 0.0]).is_none());
        assert!(same_way([1.0, 0.0], [0.0, 1.0]).abs() < 0.01);
    }

    #[test]
    fn a_trooper_joins_on_his_own_way() {
        // North, then west.
        let mut t: std::collections::VecDeque<(Pos, f32)> = (0..10).map(|k| ([0.0, k as f32 * 8.0, 1.0], 40.0)).collect();
        assert!(on_his_way(&t, 90.0).is_none());
        let n = on_his_way(&t, 40.0).unwrap();
        assert!((n[1] - 32.0).abs() < 0.1 && n[3].abs() < 0.1, "{n:?}");
        t.extend((1..8).map(|k| ([k as f32 * -8.0, 72.0, 1.0], 40.0)));
        assert!((on_his_way(&t, 20.0).unwrap()[3] - 90.0).abs() < 0.1);
    }

    #[test]
    fn the_highway_patrol_gets_the_most() {
        for far in [5.0, 30.0, 100.0] {
            assert!(more_power(far, true, 0.4) >= more_power(far, false, 0.4));
        }
        assert!(more_power(30.0, true, 0.4) > more_power(30.0, false, 0.4));
        assert_eq!((more_power(300.0, true, 1.0), more_power(300.0, true, 0.0)), (1.5, 0.0));
    }

    #[test]
    fn they_are_told_of_the_car_and_not_of_him() {
        let r = report(0xac89_c840, [1, 2], [3, 4], [5.0, 6.0, 7.0], 100);
        assert_eq!(r.0.as_ptr() as usize % 16, 0);
        let f = &r.0[0x10..];
        assert_eq!((f[0x8f], f[0x92], f[0x90], f[0x95], f[0x8a]), (0, 0, 1, 1, 1));
        assert_eq!(f[0x20..0x24], 0xac89_c840u32.to_le_bytes());
        assert_eq!((f[0x24], f[0x2c], f[0x44], f[0x4c], f[0x54], f[0x5c]), (1, 2, 3, 4, 3, 4));
        assert_eq!((f[0x74], &f[0x84..0x88]), (100, &[0xff; 4][..]));
    }

    #[test]
    fn hiding_is_made_from_the_games_own_time() {
        assert_eq!(hidden_for(15.0, 1, 2.0), Some(30.0));
        assert!(hidden_for(15.0, 3, 2.0).unwrap() > 30.0);
        assert_eq!((hidden_for(0.0, 1, 2.0), hidden_for(f32::NAN, 1, 2.0)), (None, None));
    }

    #[test]
    fn a_time_set_here_is_never_made_longer_again() {
        let mut ours = Vec::new();
        let mut was = 15.0;
        for _ in 0..5 {
            let own = own_of(&ours, was);
            assert_eq!(own, 15.0);
            was = hidden_for(own, 2, 2.0).unwrap();
            ours.push((was, own));
        }
        assert_eq!(own_of(&ours, 20.0), 20.0);
        assert_eq!((hidden_for(100.0, 3, 2.0), hidden_for(300.0, 3, 2.0)), (Some(180.0), Some(300.0)));
    }

    #[test]
    fn hiding_takes_longer_with_every_star() {
        assert_eq!((longer(1, 2.0), longer(3, 2.0), longer(5, 2.0)), (2.0, 2.5, 3.0));
        assert_eq!(longer(5, 1.0), 1.0);
    }

    #[test]
    fn a_bust_hurts_and_ruins_nobody() {
        assert_eq!(cost(1, 20_000, 1.0, 0.1), 3_000);
        assert_eq!(cost(5, 10_000_000, 1.0, 0.1), 45_000);
        // Never more than half of what he has, and nothing from nothing.
        assert_eq!(cost(5, 4_000, 1.0, 0.1), 2_000);
        assert_eq!((cost(3, 0, 1.0, 0.1), cost(3, -5, 1.0, 0.1), cost(0, 100_000, 1.0, 0.0)), (0, 0, 0));
        assert_eq!(cost(4, 100_000, 0.0, 0.0), 0);
    }

    #[test]
    fn patrols_come_now_and_then() {
        for seed in [0, 1 << 15, u32::MAX] {
            let w = wait(5, seed);
            assert!((150_000..=450_000).contains(&w), "{w}");
        }
        assert_eq!([highway(30.0, -1.0), highway(17.0, 25.0), highway(17.0, -1.0), highway(17.0, 14.0)], [true, true, false, false]);
    }
}
