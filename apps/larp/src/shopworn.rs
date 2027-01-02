//! The game's own duffle on his back, for goods of the mod (the owner,
//! 2026-12-29: "its supposed to work like a vanilla unmodded bag"). As the
//! game's store robbery does it: the way to carry it is loaded, then
//! TASK_CARRIABLE with it and the place on his back. Its strap, how it moves,
//! putting it down or in a car are the game's.
//!
//! It must be on him BEFORE the goods: given to him while a Stash Bag of the
//! inventory's is worn, the game puts that one away with all in it (the
//! owner's log, 02:11 UTC). So shopwhole.rs asks for it here first, and loads
//! once this has answered. A bag of the inventory's alone is not shown by the
//! game; a prop fixed to his spine (dev276, dev278) looked wrong: never again.
//!
//! Since dev368 also for a job's own load (shopcargo.rs), which is no item of
//! the game's: then it is on him as long as he has the load, and never while a
//! bag of his own with something in it is on him.
//!
//! Since dev370 a job's load goes in the game's mission backpack (the owner's
//! plan: "jason then puts on back pack"), carried the same way at its own
//! place; the duffle if the game won't. That backpack's model and carry config
//! were recorded in the mission Dealer's Choice by Maxello1 (Daypack, its
//! docs/animations.md; facts only, none of its code).

use super::{DOES_ENTITY_EXIST, FREEZE_ENTITY_POSITION, GET_ENTITY_MODEL, Prop, PropState, SET_ENTITY_VISIBLE, call, mm3, unplace};
use crate::modaddr::Addr;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

const DUFFLE: &str = "prop_am_con_bag_player_duffle_01a";
/// How the game's store robbery has it carried (its script, as other mods'
/// makers found; the place is `ON_BACK`).
const CONFIG: u64 = 0xf381_087c;
/// The mission backpack, its config and its place.
const PACK: &str = "prop_am_con_bag_player_rucksack_01a";
const PACK_CONFIG: u64 = 0xf2ed_335c;
const PACK_PLACE: u32 = crate::shop::joaat(b"human_rucksack_back");
/// The backpack did not work once: the duffle until the next start.
static NO_PACK: AtomicBool = AtomicBool::new(false);
/// It took a bag with his own loot off him once: from then on not with one on.
/// (The backpack has a place of its own, beside that bag's; the game's missions
/// give it to him whatever he wears. A second duffle does knock it off: dev277.)
static NO_BOTH: AtomicBool = AtomicBool::new(false);

/// The backpack may go on beside a bag of his own.
fn both() -> bool {
    !NO_PACK.load(Ordering::Relaxed) && !NO_BOTH.load(Ordering::Relaxed)
}

/// Model, config and place of what is put on him.
fn kind(pack: bool) -> (&'static str, u64, u32) {
    if pack { (PACK, PACK_CONFIG, PACK_PLACE) } else { (DUFFLE, CONFIG, crate::shopfence::ON_BACK) }
}

/// _REQUEST_CARRIABLE_CONFIG (config, entity 2), and whether it is loaded.
const ASK_CONFIG: Addr = Addr(0x44c_22e0);
const HAS_CONFIG: Addr = Addr(0x44b_f900);
/// TASK_CARRIABLE (object 2, config, carrier 2, place, flags). Read in its
/// code, 0x44eb8b0: no flag is needed for at once, and 0x200 would hide it.
const CARRY: Addr = Addr(0x44c_45b0);
/// _DELETE_CARRIABLE (the address of the handle).
const DELETE_CARRIABLE: Addr = Addr(0x3c0_6f40);
const IS_VISIBLE: Addr = Addr(0x3c0_e7d0);
const GET_COORDS: Addr = Addr(0x3c0_9d00);
const CHANNEL: u8 = 203;
/// One he put down or away: the game's to keep, with what is in it.
const LEFT: u8 = 204;
/// The game has so long to load that, to hang the bag there, and to make its
/// own item of it.
const LOADS: u64 = 6_000;
const HANGS: u64 = 2_500;
const ITS_OWN: u64 = 1_000;
/// Nothing came in it for so long: it goes.
const EMPTY: u64 = 15_000;
/// What was in it is gone for so long (sold): it goes.
const SOLD: u64 = 1_500;

const IDLE: u8 = 0;
const WORKS: u8 = 1;
const ON: u8 = 2;
const NO: u8 = 3;
static ANSWER: AtomicU8 = AtomicU8::new(IDLE);
/// It did not work once: no bag is shown any more until the next start.
static REFUSED: AtomicBool = AtomicBool::new(false);

/// He is to have it on his back.
pub(crate) fn ask() {
    ANSWER.store(if REFUSED.load(Ordering::Relaxed) { NO } else { WORKS }, Ordering::Relaxed);
}

/// Still at it.
pub(crate) fn works() -> bool {
    ANSWER.load(Ordering::Relaxed) == WORKS
}

/// It is on his back.
pub(crate) fn on() -> bool {
    ANSWER.load(Ordering::Relaxed) == ON
}

pub(crate) fn refused() -> bool {
    REFUSED.load(Ordering::Relaxed)
}

/// The goods don't go in it, or it took them off him: without it from now on.
pub(crate) fn refuse(why: &str) {
    tracing::warn!("worn: {why}: no bag is shown until the next start");
    REFUSED.store(true, Ordering::Relaxed);
    ANSWER.store(NO, Ordering::Relaxed);
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    /// None is on its way.
    No,
    /// The way to carry it is being loaded, since then.
    Loads(u64),
    /// Given to the game to carry at this time.
    Asked(u64),
    /// The game carries it since then; whether goods were in it, and since
    /// when the inventory has no bag on him.
    Back { since: u64, held: bool, bare: Option<u64> },
}

struct State {
    next: u64,
    way: Way,
    /// Of which save it is.
    of: u64,
    /// It is for a job's load (shopcargo.rs); tries that failed.
    job: bool,
    tries: u8,
    /// It is the backpack.
    pack: bool,
    /// Where its bag was when he was last near it.
    last: [f32; 3],
    /// On him but not at its own place: since when, and how often it was put
    /// there since.
    wrong: Option<u64>,
    moved: u8,
    /// He put it in a car.
    stowed: Option<Stowed>,
    /// So many of his own things were in the bags he wore as it went on.
    beside: usize,
}

static STATE: Mutex<State> = Mutex::new(State { next: 0, way: Way::No, of: 0, job: false, tries: 0, pack: false, last: [0.0; 3], wrong: None, moved: 0, stowed: None, beside: 0 });

/// A bag hangs on his back, as last seen here.
static HANGS_THERE: AtomicBool = AtomicBool::new(false);

/// He has the bag for the load on, or there will be none.
pub(crate) fn job_ready() -> bool {
    HANGS_THERE.load(Ordering::Relaxed) || REFUSED.load(Ordering::Relaxed)
}

/// Farther than this from his bag he has nothing to sell on him.
const AWAY: f32 = 30.0;
/// In his hand, as good as; and with him in the car he sits in.
const AT_HIM: f32 = 1.2;
const IN_HIS_CAR: f32 = 8.0;

/// Where a job's bag is when it is off him, for its mark on the map (the owner,
/// 2027-01-01: "mark it as a gold stash bag in the map same as a vanilla one but
/// only from our mod").
static MARK: Mutex<Option<[f32; 3]>> = Mutex::new(None);

pub(crate) fn mark() -> Option<[f32; 3]> {
    *MARK.lock().unwrap_or_else(|e| e.into_inner())
}

/// What the map and the buyers know of the bag.
fn known(at: Option<[f32; 3]>, away: bool) {
    *MARK.lock().unwrap_or_else(|e| e.into_inner()) = at;
    crate::shopcargo::set_away(away);
}

/// Whether it is marked, and whether it is too far off to sell.
fn off_him(d: f32, held: bool, in_car: bool) -> (bool, bool) {
    (!held && d > if in_car { IN_HIS_CAR } else { AT_HIM }, !held && d > AWAY)
}

/// It fell through the ground where nothing is loaded: last seen there by him,
/// now straight under it.
fn fell(last: [f32; 3], at: [f32; 3]) -> bool {
    (at[0] - last[0]).hypot(at[1] - last[1]) < 8.0 && at[2] < last[2] - 15.0
}
/// In a car's trunk. The game lets him put it in like a Stash Bag, but a bag
/// that is no item of its own it then takes out of the world, and its trunk has
/// nothing to give back (the owner's log, 2027-01-01, 04:32 UTC). So which car
/// it is in, and where he stood by it, is kept here, and he can take it out
/// there ("i get the option to pull it back out").
#[derive(Clone, Copy, Debug)]
struct Stowed {
    car: [u64; 2],
    /// Where he stood, as the car sees it.
    spot: [f32; 2],
    since: u64,
}

/// He stands where he can take it out; he asked for it.
static AT_TRUNK: AtomicBool = AtomicBool::new(false);
static TAKE_OUT: AtomicBool = AtomicBool::new(false);
/// A car this near was the one; so near the spot he can take it; not at once.
const CAR_NEAR: f32 = 6.0;
const AT_SPOT: f32 = 1.8;
const TRUNK_WAITS: u64 = 1_500;
const GET_HEADING: Addr = Addr(0x3c0_9ed0);

/// It is in a car of his.
static IN_CAR: AtomicBool = AtomicBool::new(false);

/// (For shopcargo.rs itself, which `in_a_car` asks.)
pub(crate) fn in_his_car() -> bool {
    IN_CAR.load(Ordering::Relaxed)
}

/// It is in this one.
pub(super) fn lies_in(car: [u64; 2]) -> bool {
    STATE.try_lock().is_ok_and(|s| s.stowed.is_some_and(|t| t.car == car))
}

pub(crate) fn in_a_car() -> bool {
    IN_CAR.load(Ordering::Relaxed) && crate::shopcargo::has()
}

/// At its trunk, for the prompt.
static TRUNK: Mutex<[f32; 3]> = Mutex::new([0.0; 3]);

pub(crate) fn trunk() -> Option<crate::shopprompt::Hang> {
    at_trunk().then(|| crate::shopprompt::Hang::At(*TRUNK.lock().unwrap_or_else(|e| e.into_inner())))
}

pub(crate) fn at_trunk() -> bool {
    AT_TRUNK.load(Ordering::Relaxed)
}

/// He wears a bag of his own, and that one would be pushed off.
static OTHER_BAG: AtomicBool = AtomicBool::new(false);

pub(crate) fn other_bag() -> bool {
    OTHER_BAG.load(Ordering::Relaxed)
}

/// How many things are in the bags of his own he wears.
unsafe fn loot(image: usize, inventory: u32) -> usize {
    // SAFETY: by contract.
    unsafe { crate::shopfence::worn(image, inventory).iter().map(|b| crate::shop::children(image, inventory, b.guid).len()).sum() }
}

/// What he wears, for `first`.
unsafe fn wears(image: usize, me: [u64; 2]) -> First {
    // SAFETY: by contract.
    unsafe {
        let inventory = call(image + crate::shop::INVENTORY_ID_FROM_PED, &me)[0] as u32;
        let worn: Vec<usize> = crate::shopfence::worn(image, inventory).iter().map(|b| crate::shop::children(image, inventory, b.guid).len()).collect();
        first(crate::shopfence::on_back(image, me).len(), &worn)
    }
}

pub(crate) fn take_out() {
    TAKE_OUT.store(true, Ordering::Relaxed);
}

/// A place by a car as the car sees it, and back.
fn as_seen(car: [f32; 3], heading: f32, p: [f32; 3]) -> [f32; 2] {
    let (x, y, (s, c)) = (p[0] - car[0], p[1] - car[1], heading.sin_cos());
    [x * c + y * s, y * c - x * s]
}

fn in_world(car: [f32; 3], heading: f32, l: [f32; 2]) -> [f32; 2] {
    let (s, c) = heading.sin_cos();
    [car[0] + l[0] * c - l[1] * s, car[1] + l[0] * s + l[1] * c]
}

/// The car he just put it in, if he stands by one.
unsafe fn stowed_in(image: usize, me: [u64; 2], now: u64) -> Option<Stowed> {
    // SAFETY: by contract.
    unsafe {
        let at = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
        let by_him = mark().is_none_or(|m| (m[0] - at[0]).hypot(m[1] - at[1]) < CAR_NEAR);
        if !by_him || call(image + IN_ANY_VEHICLE, &[me[0], me[1], 0, 0, 0])[0] & 0xff != 0 {
            return None;
        }
        let far = |p: [f32; 3]| (p[0] - at[0]).hypot(p[1] - at[1]);
        let (_, place, entry) = super::vehicles_near(image, at, CAR_NEAR).into_iter().filter(|v| (v.1[2] - at[2]).abs() < 3.0).min_by(|a, b| far(a.1).total_cmp(&far(b.1)))?;
        let car = super::entity_handle(image, entry);
        if car == [0; 2] {
            return None;
        }
        let heading = f32::from_bits(call(image + GET_HEADING, &car)[0] as u32);
        Some(Stowed { car, spot: as_seen(place, heading, at), since: now })
    }
}

/// Picked up again the game hangs it where a Stash Bag goes, and the next loot
/// he takes throws it off him (the owner, 2027-01-01: "only when picking up
/// black back pack again"). After so long it goes back to its own place, where
/// the two hang side by side; so often at most, then it is made anew.
const SETTLES: u64 = 1_500;
/// In his hand he may be about to put it down or in a car.
const IN_HAND: u64 = 4_000;
const MOVES: u8 = 2;

#[derive(Debug, PartialEq)]
enum Put {
    Wait,
    /// To its own place.
    Move,
    /// That didn't do it: off, and a new one on his back.
    Anew,
    /// He wears loot of his own: nothing may push that off him.
    Leave,
}

fn put(wrong: u64, now: u64, moved: u8, loot: bool, hand: bool) -> Put {
    if now < wrong + if hand { IN_HAND } else { SETTLES } {
        Put::Wait
    } else if loot {
        Put::Leave
    } else if moved < MOVES {
        Put::Move
    } else {
        Put::Anew
    }
}

/// The places on a person, for the log.
const PLACES: [&str; 6] = ["human_left_hand", "human_right_hand", "human_duffle_back", "human_rucksack_back", "human_left_shoulder", "human_right_shoulder"];

/// The next try after one that failed, and how many.
const AGAIN: u64 = 15_000;
const TRIES: u8 = 3;
const IN_ANY_VEHICLE: Addr = Addr(0x4bf_5e90);
const DEAD_OR_DYING: Addr = Addr(0x4bd_0030);

/// His own bag, with things in it as the backpack went on, went off by it.
fn came_off(beside: usize, filled: bool, after: u64) -> bool {
    beside > 0 && !filled && after < 3_000
}

/// What to do before a job's bag can go on his back.
#[derive(Debug, PartialEq)]
enum First {
    Nothing,
    /// An empty bag of the inventory's, which the game doesn't show: it goes.
    TakeEmpty,
    /// He wears one of his own: that one will do.
    HasOne,
}

/// `back`: things on his back; `worn`: how many things are in each bag he wears.
fn first(back: usize, worn: &[usize]) -> First {
    if back > 0 || worn.iter().any(|&n| n > 0) {
        First::HasOne
    } else if !worn.is_empty() {
        First::TakeEmpty
    } else {
        First::Nothing
    }
}

/// The worn bags with nothing in them are taken out of the inventory.
unsafe fn take_empty(image: usize, inventory: u32) {
    // SAFETY: by contract.
    for b in unsafe { crate::shopfence::worn(image, inventory) } {
        // SAFETY: by contract.
        unsafe {
            if crate::shop::children(image, inventory, b.guid).is_empty() {
                let asked = crate::shopbag::remove_away(image, inventory, &b, b.count.max(1));
                tracing::info!("worn: the empty bag {:08x} goes: asked {asked}", b.id);
            }
        }
    }
}

/// Whether the bag on his back is done with.
fn done(since: u64, held: bool, bare: Option<u64>, now: u64) -> bool {
    if held { bare.is_some_and(|t| now >= t + SOLD) } else { now >= since + EMPTY }
}

/// Off him the game's way first, as shopfence.rs does with a sold one: the
/// props' own delete can pass it by.
unsafe fn off(image: usize, p: &mut Prop, now: u64) {
    p.until = now;
    if p.state == PropState::Made {
        let mut h = p.entity;
        // SAFETY: by contract; the native gets the address of its own copy.
        unsafe {
            if call(image + DOES_ENTITY_EXIST, &h)[0] & 0xff != 0 {
                call(image + DELETE_CARRIABLE, &[h.as_mut_ptr() as u64]);
            }
        }
    }
}

/// # Safety
/// As the rooms' `call`, on the script thread that makes the props.
pub(super) unsafe fn maker_tick(image: usize, me: [u64; 2], props: &mut Vec<Prop>, now: u64) {
    let Ok(mut s) = STATE.try_lock() else { return };
    let load = crate::shopcargo::has();
    IN_CAR.store(s.stowed.is_some(), Ordering::Relaxed);
    if at_trunk() && (works() || refused()) {
        AT_TRUNK.store(false, Ordering::Relaxed);
    }
    if s.stowed.is_some() && refused() {
        s.stowed = None;
        known(None, false);
    }
    if now < s.next || s.way == Way::No && !works() && !(load && !refused()) {
        if s.way == Way::No && !load {
            (s.tries, s.next, s.stowed) = (0, 0, None);
            AT_TRUNK.store(false, Ordering::Relaxed);
            known(None, false);
            HANGS_THERE.store(false, Ordering::Relaxed);
        }
        return;
    }
    s.next = now + 100;
    let mine = props.iter().position(|p| p.channel == CHANNEL && p.until > now && !matches!(p.state, PropState::Failed | PropState::Deleted));
    let generation = u64::from(crate::modsave::generation());
    // SAFETY: by contract, throughout.
    unsafe {
        let ends = |s: &mut State, props: &mut Vec<Prop>, why: Option<&str>| {
            if let Some(i) = mine {
                off(image, &mut props[i], now);
            }
            s.way = Way::No;
            known(None, false);
            HANGS_THERE.store(false, Ordering::Relaxed);
            match why {
                Some(why) if s.pack && s.beside > 0 => {
                    tracing::warn!("worn: {why}, beside his own bag: not with that one on any more");
                    NO_BOTH.store(true, Ordering::Relaxed);
                    s.next = now + 500;
                }
                Some(why) if s.pack => {
                    tracing::warn!("worn: {why}: the duffle instead of the backpack");
                    NO_PACK.store(true, Ordering::Relaxed);
                    s.next = now + 500;
                }
                Some(why) if s.job && s.tries + 1 < TRIES => {
                    tracing::warn!("worn: {why}: tried again soon");
                    s.tries += 1;
                    s.next = now + AGAIN;
                }
                Some(why) => refuse(why),
                None => ANSWER.store(IDLE, Ordering::Relaxed),
            }
        };
        // Another save, or it was refused from outside.
        if s.way != Way::No && (s.of != generation || refused()) {
            ends(&mut s, props, None);
            return;
        }
        if let Some(t) = s.stowed.filter(|_| s.way == Way::No && !works()) {
            s.next = now + 200;
            let other = (at_trunk() || TAKE_OUT.load(Ordering::Relaxed)) && wears(image, me) == First::HasOne && !both();
            OTHER_BAG.store(other, Ordering::Relaxed);
            let asked = TAKE_OUT.swap(false, Ordering::Relaxed) && !other;
            let there = s.of == generation && call(image + DOES_ENTITY_EXIST, &t.car)[0] & 0xff != 0;
            if there && !asked {
                let place = |e: &[u64; 2]| unplace(&call(image + GET_COORDS, &[e[0], e[1], 1]));
                let (a, car) = (place(&me), place(&t.car));
                let spot = in_world(car, f32::from_bits(call(image + GET_HEADING, &t.car)[0] as u32), t.spot);
                let in_car = call(image + IN_ANY_VEHICLE, &[me[0], me[1], 0, 0, 0])[0] & 0xff != 0;
                let d = (a[0] - car[0]).hypot(a[1] - car[1]).hypot(a[2] - car[2]);
                let (marked, away) = off_him(d, false, in_car);
                known(marked.then_some(car), away);
                *TRUNK.lock().unwrap_or_else(|e| e.into_inner()) = [spot[0] + (car[0] - spot[0]) * 0.3, spot[1] + (car[1] - spot[1]) * 0.3, car[2] + 0.3];
                AT_TRUNK.store(!in_car && now >= t.since + TRUNK_WAITS && (a[0] - spot[0]).hypot(a[1] - spot[1]) < AT_SPOT && (a[2] - car[2]).abs() < 3.0, Ordering::Relaxed);
                return;
            }
            tracing::info!("worn: out of the car ({}): on his back", if asked { "he takes it" } else { "the car is gone, or another save" });
            s.stowed = None;
            AT_TRUNK.store(false, Ordering::Relaxed);
            known(None, false);
        }
        let Some(i) = mine else {
            if s.way != Way::No {
                if matches!(s.way, Way::Back { .. }) {
                    ends(&mut s, props, None);
                } else {
                    ends(&mut s, props, Some("the bag could not be made"));
                }
                return;
            }
            if [CARRY, ASK_CONFIG, HAS_CONFIG, DELETE_CARRIABLE, IS_VISIBLE].iter().any(|&a| image + a == 0) {
                refuse("a function of the game's was not found");
                return;
            }
            s.job = !works();
            if s.job {
                // (In a car, or dead: later.)
                s.next = now + 1_000;
                if call(image + IN_ANY_VEHICLE, &[me[0], me[1], 0, 0, 0])[0] & 0xff != 0 || call(image + DEAD_OR_DYING, &[me[0], me[1], 1])[0] & 0xff != 0 {
                    return;
                }
                if !crate::shopfence::hung(image, me, PACK_PLACE).is_empty() {
                    // (A backpack of a mission's.)
                    HANGS_THERE.store(true, Ordering::Relaxed);
                    return;
                }
                let inventory = call(image + crate::shop::INVENTORY_ID_FROM_PED, &me)[0] as u32;
                let wears = wears(image, me);
                s.beside = if wears == First::HasOne { loot(image, inventory) } else { 0 };
                match wears {
                    First::HasOne if both() => tracing::info!("worn: the backpack beside his own bag, {} things in it", s.beside),
                    First::HasOne => {
                        if !HANGS_THERE.swap(true, Ordering::Relaxed) {
                            tracing::info!("worn: no bag for the load, he wears one of his own");
                        }
                        return;
                    }
                    First::TakeEmpty => {
                        HANGS_THERE.store(false, Ordering::Relaxed);
                        take_empty(image, inventory);
                        return;
                    }
                    First::Nothing => {}
                }
                HANGS_THERE.store(false, Ordering::Relaxed);
                s.next = now + 100;
            }
            let at = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
            s.pack = s.job && !NO_PACK.load(Ordering::Relaxed);
            let (model, config, _) = kind(s.pack);
            let mut p = Prop::new(mm3(model), [at[0], at[1], at[2] - 4.0], 0.0, true, None, u64::MAX, now);
            p.channel = CHANNEL;
            props.push(p);
            call(image + ASK_CONFIG, &[config, me[0], me[1]]);
            (s.way, s.of) = (Way::Loads(now), generation);
            return;
        };
        let e = props[i].entity;
        let made = props[i].state == PropState::Made;
        if made && (call(image + DOES_ENTITY_EXIST, &e)[0] & 0xff == 0 || call(image + GET_ENTITY_MODEL, &e)[0] != props[i].model) {
            // (Sold: shopfence.rs took it. Or the game did.)
            props[i].until = now;
            tracing::info!("worn: the bag is gone (it was {:?}, marked at {:.1?})", s.way, mark());
            s.stowed = if s.job && load { stowed_in(image, me, now) } else { None };
            s.way = Way::No;
            if let Some(t) = s.stowed {
                TAKE_OUT.store(false, Ordering::Relaxed);
                HANGS_THERE.store(true, Ordering::Relaxed);
                tracing::info!("worn: he put it in a car: {t:x?}");
                return;
            }
            known(None, false);
            HANGS_THERE.store(false, Ordering::Relaxed);
            if s.job {
                // (A sale takes it a moment before the job knows.)
                s.next = now + 2_000;
                return;
            }
            ANSWER.store(IDLE, Ordering::Relaxed);
            return;
        }
        let (_, config, place_on) = kind(s.pack);
        let there = made && crate::shopfence::hung(image, me, place_on).contains(&e);
        let bags = || {
            let inventory = call(image + crate::shop::INVENTORY_ID_FROM_PED, &me)[0] as u32;
            crate::shopfence::worn(image, inventory)
        };
        match s.way {
            Way::No => ends(&mut s, props, None),
            Way::Loads(t) => {
                if made && call(image + HAS_CONFIG, &[config, me[0], me[1]])[0] & 0xff != 0 {
                    call(image + FREEZE_ENTITY_POSITION, &[e[0], e[1], 0]);
                    call(image + CARRY, &[e[0], e[1], config, me[0], me[1], u64::from(place_on), 0]);
                    s.way = Way::Asked(now);
                } else if now >= t + LOADS {
                    ends(&mut s, props, Some("the bag or the way to carry it did not load"));
                }
            }
            Way::Asked(t) if there => {
                tracing::info!("worn: the game carries the {} on his back, after {} ms", if s.pack { "backpack" } else { "duffle" }, now - t);
                s.way = Way::Back { since: now, held: false, bare: None };
            }
            Way::Asked(t) => {
                if now >= t + HANGS {
                    ends(&mut s, props, Some("the game would not carry it"));
                }
            }
            Way::Back { since, held, bare } => {
                if now < since + 10_000 && there && call(image + IS_VISIBLE, &me)[0] & 0xff == 0 {
                    // (Another mod's maker lost sight of the player so.)
                    // (No second try, for a job's either.)
                    s.tries = TRIES;
                    ends(&mut s, props, Some("he is not to be seen with it"));
                    call(image + SET_ENTITY_VISIBLE, &[me[0], me[1], 1]);
                    return;
                }
                let worn = bags();
                if s.job && !works() {
                    HANGS_THERE.store(there, Ordering::Relaxed);
                    s.tries = 0;
                    s.next = now + 500;
                    let inventory = call(image + crate::shop::INVENTORY_ID_FROM_PED, &me)[0] as u32;
                    let filled = worn.iter().any(|b| !crate::shop::children(image, inventory, b.guid).is_empty());
                    if !load {
                        // (Beside the backpack his loot hangs in a bag of its own.)
                        if there && filled && !s.pack {
                            // Loot of his own went in it: it is his.
                            tracing::info!("worn: the load is gone, his own loot is in the bag: it stays");
                            known(None, false);
                            props[i].channel = LEFT;
                            s.way = Way::No;
                            HANGS_THERE.store(false, Ordering::Relaxed);
                            return;
                        }
                        tracing::info!("worn: the load is gone, and its bag");
                        ends(&mut s, props, None);
                        take_empty(image, inventory);
                    } else if came_off(s.beside, filled, now.saturating_sub(since)) {
                        // His own bag went as this one came: this one off again.
                        ends(&mut s, props, Some("his own bag came off"));
                    } else if there || now < since + 2_000 {
                        (s.wrong, s.moved) = (None, 0);
                        known(None, false);
                    } else {
                        let place = |e: &[u64; 2]| unplace(&call(image + GET_COORDS, &[e[0], e[1], 1]));
                        let (a, b) = (place(&me), place(&e));
                        let d = (a[0] - b[0]).hypot(a[1] - b[1]).hypot(a[2] - b[2]);
                        // (0: any place on him, his hands too.)
                        let held = crate::shopfence::hung(image, me, 0).contains(&e) || PLACES.iter().any(|p| crate::shopfence::hung(image, me, crate::shop::joaat(p.as_bytes())).contains(&e));
                        let in_car = call(image + IN_ANY_VEHICLE, &[me[0], me[1], 0, 0, 0])[0] & 0xff != 0;
                        let (marked, away) = off_him(d, held, in_car);
                        if !held || in_car || call(image + DEAD_OR_DYING, &[me[0], me[1], 1])[0] & 0xff != 0 {
                            s.wrong = None;
                        } else {
                            if s.wrong.is_none() {
                                let at: Vec<&str> = PLACES.into_iter().filter(|p| crate::shopfence::hung(image, me, crate::shop::joaat(p.as_bytes())).contains(&e)).collect();
                                tracing::info!("worn: he has the bag again, at {at:?}; loot of his own on him {filled}");
                            }
                            let wrong = *s.wrong.get_or_insert(now);
                            let hand = PLACES[..2].iter().any(|p| crate::shopfence::hung(image, me, crate::shop::joaat(p.as_bytes())).contains(&e));
                            match put(wrong, now, s.moved, filled && !both(), hand) {
                                Put::Wait | Put::Leave => {}
                                Put::Move if call(image + HAS_CONFIG, &[config, me[0], me[1]])[0] & 0xff == 0 => {
                                    call(image + ASK_CONFIG, &[config, me[0], me[1]]);
                                }
                                Put::Move => {
                                    call(image + CARRY, &[e[0], e[1], config, me[0], me[1], u64::from(place_on), 0]);
                                    s.moved += 1;
                                    s.wrong = Some(now);
                                    tracing::info!("worn: to its own place on his back, try {}", s.moved);
                                }
                                Put::Anew => {
                                    tracing::info!("worn: it stays at the wrong place: a new one");
                                    (s.wrong, s.moved) = (None, 0);
                                    ends(&mut s, props, None);
                                    return;
                                }
                            }
                        }
                        if !away {
                            s.last = b;
                        } else if fell(s.last, b) {
                            tracing::info!("worn: the bag fell through the ground at {b:.1?}: on him again");
                            ends(&mut s, props, None);
                            return;
                        }
                        if marked != mark().is_some() {
                            tracing::info!("worn: the bag is off him at {b:.1?}, {d:.0} m from him, in his hands {held}, he in a car {in_car}: marked {marked}");
                        }
                        known(marked.then_some(b), away);
                    }
                    return;
                }
                if works() {
                    // The game may make its own item of it first.
                    if !worn.is_empty() || now >= since + ITS_OWN {
                        tracing::info!("worn: ready after {} ms; the game's bags on him {:08x?}", now - since, worn.iter().map(|b| b.id).collect::<Vec<_>>());
                        ANSWER.store(ON, Ordering::Relaxed);
                    }
                    return;
                }
                s.next = now + 500;
                if !there {
                    // In his hand, down on the ground or in a car, with what is in it.
                    if held && worn.is_empty() {
                        tracing::info!("worn: he put the bag down or away: it is the game's now");
                        props[i].channel = LEFT;
                        s.way = Way::No;
                        ANSWER.store(IDLE, Ordering::Relaxed);
                    }
                    return;
                }
                let bare = if worn.is_empty() { bare.or(Some(now)) } else { None };
                let held = held || !worn.is_empty();
                s.way = Way::Back { since, held, bare };
                if done(since, held, bare, now) {
                    tracing::info!("worn: nothing is in the bag any more: it goes");
                    ends(&mut s, props, None);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bag_goes_when_it_is_empty_and_not_before() {
        assert!(!done(0, true, None, 99_999) && !done(0, true, Some(1_000), 2_000) && done(0, true, Some(1_000), 2_500));
        // The goods may take a moment to come.
        assert!(!done(0, false, Some(0), 9_000) && done(0, false, Some(0), 15_000));
    }

    #[test]
    fn a_bag_put_down_is_marked_and_stays_where_it_is() {
        // In his hand or at his feet; put down; in his car with him; left behind.
        assert_eq!([off_him(0.6, false, false), off_him(2.0, true, false), off_him(4.0, false, false)], [(false, false), (false, false), (true, false)]);
        assert_eq!([off_him(3.0, false, true), off_him(900.0, false, true)], [(false, false), (true, true)]);
        assert!(fell([10.0, 10.0, 5.0], [11.0, 10.0, -40.0]) && !fell([10.0, 10.0, 5.0], [900.0, 10.0, -40.0]) && !fell([10.0, 10.0, 5.0], [10.0, 10.0, 4.0]));
    }

    #[test]
    fn the_spot_by_the_trunk_goes_with_the_car() {
        // Behind a car that looks north; the same car later, looking west (a
        // quarter turn to the left): behind it is east.
        let l = as_seen([10.0, 20.0, 0.0], 0.0, [10.5, 17.0, 0.0]);
        let w = in_world([100.0, 50.0, 0.0], std::f32::consts::FRAC_PI_2, l);
        assert!((w[0] - 103.0).abs() < 0.01 && (w[1] - 50.5).abs() < 0.01, "{w:?}");
        let h = 1.2345;
        let back = in_world([3.0, 4.0, 0.0], h, as_seen([3.0, 4.0, 0.0], h, [5.0, 1.0, 0.0]));
        assert!((back[0] - 5.0).abs() < 0.001 && (back[1] - 1.0).abs() < 0.001);
    }

    #[test]
    fn a_bag_picked_up_again_goes_back_to_its_own_place() {
        assert_eq!([put(0, 1_000, 0, false, false), put(0, 1_500, 0, false, false), put(0, 1_500, MOVES, false, false), put(0, 9_000, 0, true, false)], [Put::Wait, Put::Move, Put::Anew, Put::Leave]);
        assert_eq!([put(0, 3_900, 0, false, true), put(0, 4_000, 0, false, true)], [Put::Wait, Put::Move]);
    }

    #[test]
    fn the_backpack_goes_off_again_if_his_own_bag_went_by_it() {
        assert!(came_off(6, false, 500));
        // His things are there; he wore an empty one; he sold them later.
        assert!(!came_off(6, true, 500) && !came_off(0, false, 500) && !came_off(6, false, 3_000));
    }

    #[test]
    fn a_jobs_bag_never_pushes_his_own_loot_off_him() {
        assert_eq!([first(0, &[]), first(0, &[0]), first(0, &[3]), first(1, &[]), first(0, &[0, 2])], [First::Nothing, First::TakeEmpty, First::HasOne, First::HasOne, First::HasOne]);
    }

    #[test]
    fn the_bag_and_the_place_are_the_robberys() {
        assert_eq!(mm3(DUFFLE), 0xcc8b_2ec5_037e_818d);
        assert_eq!(crate::shopfence::ON_BACK, 0x831e_3be5);
        // (As recorded in the mission.)
        assert_eq!(mm3(PACK), 0x5714_7a01_fdd7_0491);
        assert_eq!((kind(true).2, kind(false).2), (PACK_PLACE, crate::shopfence::ON_BACK));
    }
}
