//! The Bombora on its boat trailer in the yard of the Leonida Keys Trailer.
//! A child of shoplottest (its vehicle makers), ticked on the rooms' maker
//! thread. Only while that home is switched on and owned.
//!
//! Its place was measured in the game (rays down over the whole yard, the same
//! in both sessions of 2026-12-22): flat, clear of the doors, the hitch toward
//! open ground that leads to the road, so a truck can back up to it. It is
//! made while he is far off, so he does not see it come.
//!
//! It is a working rig, not a prop. The boat is put on the trailer with the
//! game's own ATTACH_VEHICLE_ON_TO_TRAILER, as its missions do, so the game's
//! own hitch, launch and reload work on it. Taken away, it stays wherever he
//! leaves it. It is put back in the yard when he nears home and has left both
//! far behind, or wrecked one. Nothing is saved.
//!
//! In the yard it is held still from the start. Once he is near enough for the
//! game to have the ground there, it is let down the last centimetres, once.
//! It is let loose as he drives up to hitch it or boards the boat. Left loose,
//! it hung in the air and came down again each time he came near (2026-12-22).

use super::super::{dims, mm3, place, ray, spawn_allowed, unplace, IS_MODEL_IN_CDIMAGE};
use super::{call, poll, start_vehicle, DELETE_VEHICLE, DOES_EXIST, ENGINE_ON, FREEZE, GET_COORDS, HAS_MODEL_LOADED, MISSION_ENTITY, MODEL_RELEASE, REQUEST_MODEL, SET_COORDS_NO_OFFSET, SET_ROTATION};
use crate::modaddr::Addr;
use std::sync::Mutex;

const SET_INVINCIBLE: Addr = Addr(0x3c1_4370);
const DOORS_LOCKED: Addr = Addr(0x4a9_2fe0);
/// ATTACH_VEHICLE_ON_TO_TRAILER (vehicle 2, trailer 2, slot; -1 any free).
const ON_TO_TRAILER: Addr = Addr(0x4a7_ef50);
/// _DETACH_VEHICLE_FROM_ANY_CARRIER (vehicle 2): off the trailer that carries it.
const OFF_CARRIER: Addr = Addr(0x4a8_06f0);
/// _GET_VEHICLE_TOWING_VEHICLE (vehicle 2, out vehicle) -> bool.
const TOWED_BY: Addr = Addr(0x4a8_71d0);
const DISABLE_TOWING: Addr = Addr(0x4a9_2b60);
/// _IS_TRAILER_ATTACHED (vehicle 2) -> bool: held by another vehicle.
const IS_HELD: Addr = Addr(0x4a8_9a80);
const IS_DEAD: Addr = Addr(0x3c0_ddb0);
const OWNED_BY_PLAYER: Addr = Addr(0x4a9_35a0);
const SET_STOLEN: Addr = Addr(0x4a9_3af0);
const IS_STOLEN: Addr = Addr(0x4a8_a8a0);
/// _SET_VEHICLE_NEEDS_KEYS (vehicle 2, bool). Taking a vehicle that needs keys
/// and is not the ped's own is the theft the law reports (2026-12-21, 20:28: a
/// star 30 s after the boat left its trailer).
const NEEDS_KEYS: Addr = Addr(0x4a9_3ea0);
/// _GET_VEHICLE_PED_WOULD_STEAL (vehicle 2, ped 2) -> bool: that very test.
const WOULD_STEAL: Addr = Addr(0x4a8_6e70);
const SET_ALARM: Addr = Addr(0x4a9_1ba0);
/// _BLOCK_PED_CRIME_TYPE (ped 2, crime, bool).
const BLOCK_CRIME: Addr = Addr(0x3e8_2d00);
const IN_ANY_VEHICLE: Addr = Addr(0x4bf_5e90);
/// Not reported while he boards the boat or is at its wheel.
const THEFTS: [&[u8]; 2] = [b"crime_theft_vehicle", b"crime_theft_boat"];
const BOAT_ANCHOR: Addr = Addr(0x4a8_e620);
const ATTACH: Addr = Addr(0x3c0_5b90);
const DETACH: Addr = Addr(0x3c0_71e0);
const IS_ATTACHED: Addr = Addr(0x3c0_dc90);
const IN_WATER: Addr = Addr(0x3c0_e0a0);
const PED_IN_SEAT: Addr = Addr(0x4a8_5110);

const BOAT: &str = "bombora";
/// Of the game's five boat trailers the one of about its length.
const TRAILER: &str = "trailerboats2";

/// The home's outer walls: west, south, east, north.
const HOME: [f32; 4] = [-2687.5, -6055.2, -2674.8, -6048.4];
/// The trailer's own middle point, the ground there and the heading: the open
/// gravel at the end of the drive, east of the home, where he asked for it.
const SPOT: [f32; 4] = [-2661.98, -6046.0, 2.39, 90.0];

/// It is made, and put back, once he is this near: out of his sight.
const COME: f32 = 300.0;
/// The yard's ground is there for it to be let down on.
const NEAR: f32 = 70.0;
/// Both this far behind him when he nears home: put back in the yard.
const LEFT: f32 = 500.0;
/// The same once either is wrecked.
const WRECKED: f32 = 60.0;
/// In the yard: the trailer this near its place there.
const IN_YARD: f32 = 8.0;
/// Let loose for him at the wheel of something this near the trailer.
const HITCHING: f32 = 18.0;
/// At rest: moved less than this between two looks, for this long. Never
/// waited for longer than the second.
const STILL: f32 = 0.01;
const REST: [u64; 2] = [1_500, 10_000];
/// Map, vehicles, objects, plants. Not people.
const SOLID: u64 = 0xffff_fff3;

type Bounds = ([f32; 3], [f32; 3]);

fn dist2(a: [f32; 2], b: [f32; 2]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

fn middle() -> [f32; 2] {
    [(HOME[0] + HOME[2]) / 2.0, (HOME[1] + HOME[3]) / 2.0]
}

/// A place `side` to the right and `ahead` of `at`, facing `heading` degrees.
fn offset(at: [f32; 2], heading: f32, side: f32, ahead: f32) -> [f32; 2] {
    let (s, c) = heading.to_radians().sin_cos();
    [at[0] + c * side - s * ahead, at[1] + s * side + c * ahead]
}

/// How far ahead of the trailer's own middle point the boat's is: the bow
/// 0.9 m short of the hitch.
fn boat_ahead(boat: Bounds, trailer: Bounds) -> f32 {
    trailer.1[1] - 0.9 - boat.1[1]
}

/// The pair's width and length, and how far ahead of the trailer's own
/// middle point the middle of the pair is.
fn footprint(boat: Bounds, trailer: Bounds) -> (f32, f32, f32) {
    let ahead = boat_ahead(boat, trailer);
    let (back, front) = (trailer.0[1].min(ahead + boat.0[1]), trailer.1[1].max(ahead + boat.1[1]));
    let half = [trailer.0[0], trailer.1[0], boat.0[0], boat.1[0]].into_iter().fold(0.0f32, |a, x| a.max(x.abs()));
    (half * 2.0, front - back, (front + back) / 2.0)
}

/// The boat's own middle point as the game's own trailer slot holds it: the
/// hull on the trailer's top.
fn boat_height(boat: Bounds, trailer: Bounds) -> f32 {
    SPOT[2] + trailer.1[2] - trailer.0[2] - boat.0[2]
}

/// The rig standing in the yard.
struct Rest {
    held: bool,
    /// It was let down on the ground.
    down: bool,
    /// Since when it is loose, and since when it has not moved.
    loose: Option<u64>,
    still: Option<u64>,
    last: [[f32; 3]; 2],
}

impl Rest {
    fn new(held: bool) -> Self {
        Self { held, down: !held, loose: None, still: None, last: [[0.0; 3]; 2] }
    }

    /// Whether to hold it (true) or let it loose, if that changes now.
    /// `use_it`: he is about to use it, or it stands elsewhere. `ground`: it
    /// can be let down.
    fn step(&mut self, now: u64, use_it: bool, ground: bool, at: [[f32; 3]; 2]) -> Option<bool> {
        if use_it {
            let was = self.held;
            *self = Rest::new(false);
            return was.then_some(false);
        }
        if self.held {
            if self.down || !ground {
                return None;
            }
            *self = Rest::new(false);
            self.last = at;
            return Some(false);
        }
        let loose = *self.loose.get_or_insert(now);
        let moved = at.iter().flatten().zip(self.last.iter().flatten()).any(|(a, b)| (a - b).abs() > STILL);
        self.last = at;
        if moved {
            self.still = None;
        }
        let still = *self.still.get_or_insert(now);
        if now < still + REST[0] && now < loose + REST[1] {
            return None;
        }
        self.held = true;
        Some(true)
    }
}

enum Step {
    Away,
    Models { since: u64 },
    Clear,
    Trailer { task: usize, holder: [u64; 4], since: u64 },
    Boat { task: usize, holder: [u64; 4], since: u64 },
    Fix { at: u64, own: [f32; 3] },
    Out { towed: bool, on: bool, rest: Rest },
}

struct State {
    step: Step,
    next: u64,
    failed: u32,
    boat: Bounds,
    trailer: Bounds,
    /// The trailer, then the boat.
    made: [[u64; 2]; 2],
    /// Theft reports of him are off just now.
    hushed: bool,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

/// Puts a vehicle level at `at` and holds it there.
///
/// # Safety
/// As `call`, on the maker thread.
unsafe fn put(image: usize, e: [u64; 2], at: [f32; 3], heading: f32) {
    // SAFETY: by contract, the cells as shoplottest's `settle`.
    unsafe {
        call(image + MISSION_ENTITY, &[e[0], e[1], 1, 1]);
        let p = place(at);
        call(image + SET_COORDS_NO_OFFSET, &[e[0], e[1], p[0], p[1], 0, 0, 0, 0]);
        let r = place([0.0, 0.0, heading.to_radians()]);
        call(image + SET_ROTATION, &[e[0], e[1], r[0], r[1], 2, 1]);
        call(image + FREEZE, &[e[0], e[1], 1]);
        call(image + ENGINE_ON, &[e[0], e[1], 0, 1, 0]);
        call(image + SET_INVINCIBLE, &[e[0], e[1], 1]);
    }
}

/// A vehicle handed over: unlocked, his, and free to be hitched.
///
/// # Safety
/// As `call`, on the maker thread.
unsafe fn hand_over(image: usize, e: [u64; 2]) {
    // SAFETY: by contract.
    unsafe {
        set(image, e, &[(SET_INVINCIBLE, 0), (DOORS_LOCKED, 1), (DISABLE_TOWING, 0)]);
        set(image, e, &HIS);
    }
}

/// What makes a vehicle his in the law's eyes.
const HIS: [(Addr, u64); 4] = [(NEEDS_KEYS, 0), (SET_ALARM, 0), (OWNED_BY_PLAYER, 1), (SET_STOLEN, 0)];

/// # Safety
/// As `call`; each native takes the vehicle and one value.
unsafe fn set(image: usize, e: [u64; 2], list: &[(Addr, u64)]) {
    for &(native, on) in list {
        if image + native != 0 {
            // SAFETY: by contract.
            unsafe { call(image + native, &[e[0], e[1], on]) };
        }
    }
}

/// Whether the law has it as stolen, and whether taking it would be a theft.
///
/// # Safety
/// As `call`.
unsafe fn theft(image: usize, e: [u64; 2], me: [u64; 2]) -> (bool, bool) {
    // SAFETY: by contract.
    unsafe {
        let steals = image + WOULD_STEAL != 0 && call(image + WOULD_STEAL, &[e[0], e[1], me[0], me[1]])[0] & 0xff != 0;
        (is(image, IS_STOLEN, e), steals)
    }
}

/// Theft of a vehicle not reported of him, or reported again as ever.
///
/// # Safety
/// As `call`.
unsafe fn hush(image: usize, me: [u64; 2], s: &mut State, on: bool) {
    if s.hushed == on || image + BLOCK_CRIME == 0 {
        return;
    }
    s.hushed = on;
    for name in THEFTS {
        // SAFETY: by contract.
        unsafe { call(image + BLOCK_CRIME, &[me[0], me[1], u64::from(crate::shop::joaat(name)), u64::from(on)]) };
    }
}

/// # Safety
/// As `call`.
unsafe fn is(image: usize, native: Addr, e: [u64; 2]) -> bool {
    // SAFETY: by contract.
    image + native != 0 && unsafe { call(image + native, &[e[0], e[1]])[0] } & 0xff != 0
}

/// Whether the rig goes back to the yard: he is home, and both are far
/// behind him, or one is wrecked and out of his sight.
fn goes_back(home: f32, trailer: f32, boat: f32, wrecked: bool) -> bool {
    home < COME && trailer.min(boat) > if wrecked { WRECKED } else { LEFT }
}

/// # Safety
/// As `call`.
unsafe fn exists(image: usize, e: [u64; 2]) -> bool {
    // SAFETY: by contract.
    e != [0; 2] && unsafe { call(image + DOES_EXIST, &[e[0], e[1]])[0] } & 0xff != 0
}

/// # Safety
/// As `call`, on the maker thread.
unsafe fn remove(image: usize, s: &mut State) {
    for e in std::mem::take(&mut s.made) {
        // SAFETY: by contract; only what was made here.
        unsafe {
            if exists(image, e) {
                let mut h = e;
                call(image + MISSION_ENTITY, &[e[0], e[1], 1, 1]);
                call(image + DELETE_VEHICLE, &[h.as_mut_ptr() as u64]);
            }
        }
    }
}

/// # Safety
/// As `call`.
unsafe fn models(image: usize, native: Addr) {
    for name in [TRAILER, BOAT] {
        // SAFETY: by contract.
        unsafe { call(image + native, &[mm3(name)]) };
    }
}

/// Gives up for this visit; after three, until the game is started again.
///
/// # Safety
/// As `call`, on the maker thread.
unsafe fn fail(image: usize, s: &mut State, now: u64, why: &str) {
    s.failed += 1;
    tracing::warn!("yard boat: {why} (try {} of 3)", s.failed);
    // SAFETY: by contract.
    unsafe {
        remove(image, s);
        models(image, MODEL_RELEASE);
    }
    s.step = Step::Away;
    s.next = now + 20_000;
}

/// Whether anything stands across the pair at bumper, waist or head height.
///
/// # Safety
/// As `call`.
unsafe fn blocked(image: usize, p: [f32; 4], wide: f32, long: f32) -> bool {
    let (hw, hl) = (wide / 2.0 + 0.2, long / 2.0 + 0.2);
    let n = (wide / 0.4).ceil() as i32;
    (0..=n).any(|i| {
        let side = -hw + 2.0 * hw * i as f32 / n as f32;
        let (a, b) = (offset([p[0], p[1]], p[3], side, -hl), offset([p[0], p[1]], p[3], side, hl));
        // SAFETY: by contract.
        [0.45f32, 1.1, 1.9].iter().any(|h| unsafe { ray(image, [a[0], a[1], p[2] + h], [b[0], b[1], p[2] + h], SOLID) }.is_some())
    })
}

/// On the rooms' maker thread, each of its ticks.
///
/// # Safety
/// As `call`, on the rooms' maker thread.
pub(in crate::shoprooms) unsafe fn tick(image: usize, native: usize, me: [u64; 2], now: u64) {
    use crate::shopentry::{owned_if_free, switched_on, KEYS_TRAILER};
    if !switched_on(KEYS_TRAILER) {
        return;
    }
    let Ok(mut g) = STATE.try_lock() else { return };
    let s = g.get_or_insert_with(|| State { step: Step::Away, next: 0, failed: 0, boat: Bounds::default(), trailer: Bounds::default(), made: [[0; 2]; 2], hushed: false });
    if now < s.next {
        return;
    }
    // SAFETY: by contract, throughout.
    unsafe {
        let here = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
        let far = dist2([here[0], here[1]], middle());
        // Left before anything was made. What is being made is waited for.
        if far > COME + 100.0 && matches!(s.step, Step::Models { .. } | Step::Clear) {
            models(image, MODEL_RELEASE);
            s.step = Step::Away;
            return;
        }
        // Only as he boards his own boat or drives it: any other vehicle he
        // takes is his affair.
        let boat = s.made[1];
        let boards = matches!(s.step, Step::Out { .. }) && exists(image, boat) && {
            let p = unplace(&call(image + GET_COORDS, &[boat[0], boat[1], 1]));
            let d = call(image + PED_IN_SEAT, &[boat[0], boat[1], u64::from(u32::MAX)]);
            let riding = call(image + IN_ANY_VEHICLE, &[me[0], me[1], 0, 0, 0])[0] & 0xff != 0;
            [d[0], d[1]] == me || !riding && dist2([p[0], p[1]], [here[0], here[1]]) < 5.0
        };
        hush(image, me, s, boards);
        match &mut s.step {
            Step::Away => {
                s.next = now + 1_000;
                if s.failed >= 3 || far > COME || !crate::modsave::ready() || owned_if_free(KEYS_TRAILER) != Some(true) || !spawn_allowed(image) {
                    return;
                }
                if call(image + IS_MODEL_IN_CDIMAGE, &[mm3(BOAT)])[0] & 0xff == 0 {
                    s.failed = 2;
                    fail(image, s, now, "the game has no model named bombora");
                    return;
                }
                models(image, REQUEST_MODEL);
                s.step = Step::Models { since: now };
            }
            Step::Models { since } => {
                let loaded = |name: &str| call(image + HAS_MODEL_LOADED, &[mm3(name)])[0] & 0xff != 0;
                if !(loaded(BOAT) && loaded(TRAILER)) {
                    if now < *since + 15_000 {
                        s.next = now + 100;
                    } else {
                        fail(image, s, now, "the boat and its trailer did not load");
                    }
                    return;
                }
                let (Some(boat), Some(trailer)) = (dims(image, mm3(BOAT)), dims(image, mm3(TRAILER))) else {
                    fail(image, s, now, "the boat and its trailer have no size");
                    return;
                };
                (s.boat, s.trailer) = (boat, trailer);
                s.step = Step::Clear;
            }
            Step::Clear => {
                let (wide, long, ahead) = footprint(s.boat, s.trailer);
                let c = offset([SPOT[0], SPOT[1]], SPOT[3], 0.0, ahead);
                let near = dist2([here[0], here[1]], c) < long / 2.0 + 1.5;
                // His own car may stand close beside it, but not in it.
                if near || blocked(image, [c[0], c[1], SPOT[2], SPOT[3]], wide, long) || !spawn_allowed(image) {
                    s.next = now + 2_000;
                    return;
                }
                match start_vehicle(image, native, mm3(TRAILER), SPOT) {
                    Some((task, holder)) => s.step = Step::Trailer { task, holder, since: now },
                    None => fail(image, s, now, "the trailer was not started"),
                }
            }
            Step::Trailer { task, holder, since } => {
                let Some((e, status)) = poll(image, *task, holder, *since, now) else { return };
                let (t, boat) = (s.trailer, s.boat);
                if e == [0; 2] {
                    fail(image, s, now, &format!("the trailer was not made (status {status})"));
                    return;
                }
                s.made[0] = e;
                put(image, e, [SPOT[0], SPOT[1], SPOT[2] - t.0[2]], SPOT[3]);
                let b = offset([SPOT[0], SPOT[1]], SPOT[3], 0.0, boat_ahead(boat, t));
                match start_vehicle(image, native, mm3(BOAT), [b[0], b[1], SPOT[2] + 4.5, SPOT[3]]) {
                    Some((task, holder)) => s.step = Step::Boat { task, holder, since: now },
                    None => fail(image, s, now, "the boat was not started"),
                }
            }
            Step::Boat { task, holder, since } => {
                let Some((e, status)) = poll(image, *task, holder, *since, now) else { return };
                let (t, boat) = (s.trailer, s.boat);
                if e == [0; 2] {
                    fail(image, s, now, &format!("the boat was not made (status {status})"));
                    return;
                }
                s.made[1] = e;
                let (ahead, z) = (boat_ahead(boat, t), boat_height(boat, t));
                let b = offset([SPOT[0], SPOT[1]], SPOT[3], 0.0, ahead);
                put(image, e, [b[0], b[1], z], SPOT[3]);
                call(image + BOAT_ANCHOR, &[e[0], e[1], 0]);
                // The game's own way, as its missions put a boat on a trailer.
                let t2 = s.made[0];
                if image + ON_TO_TRAILER != 0 {
                    call(image + ON_TO_TRAILER, &[e[0], e[1], t2[0], t2[1], u64::from(u32::MAX)]);
                }
                models(image, MODEL_RELEASE);
                s.failed = 0;
                s.step = Step::Fix { at: now + 800, own: [0.0, ahead, z - (SPOT[2] - t.0[2])] };
                tracing::info!("yard boat: put in the yard from {far:.0} m off, boat at {z:.2}");
            }
            Step::Fix { at, own } => {
                if now < *at {
                    return;
                }
                let (t, b) = (s.made[0], s.made[1]);
                let own = *own;
                let by_game = is(image, IS_ATTACHED, b) || is(image, IS_HELD, b);
                if !by_game {
                    let (o, r) = (place(own), place([0.0; 3]));
                    call(image + ATTACH, &[b[0], b[1], t[0], t[1], 0, o[0], o[1], r[0], r[1], 0, 0, 1, 0, 2]);
                }
                hand_over(image, b);
                hand_over(image, t);
                let p = unplace(&call(image + GET_COORDS, &[b[0], b[1], 1]));
                tracing::info!("yard boat: ready: held by {}, attached {}; boat at ({:.2} {:.2} {:.2})", if by_game { "the game's trailer slot" } else { "the mod" }, is(image, IS_ATTACHED, b), p[0], p[1], p[2]);
                s.step = Step::Out { towed: false, on: true, rest: Rest::new(true) };
            }
            Step::Out { towed, on, rest } => {
                s.next = now + 250;
                let (t, b) = (s.made[0], s.made[1]);
                // A load takes them with it, and a sold home its boat.
                let (has_t, has_b) = (exists(image, t), exists(image, b));
                if !has_t || !has_b || owned_if_free(KEYS_TRAILER) == Some(false) {
                    // Not from under him: what is left waits until he is away.
                    let away = |e: [u64; 2], has: bool| {
                        !has || {
                            let p = unplace(&call(image + GET_COORDS, &[e[0], e[1], 1]));
                            dist2([p[0], p[1]], [here[0], here[1]]) > WRECKED
                        }
                    };
                    if away(t, has_t) && away(b, has_b) {
                        remove(image, s);
                        s.step = Step::Away;
                        s.next = now + 5_000;
                        tracing::info!("yard boat: gone (trailer {has_t}, boat {has_b})");
                    }
                    return;
                }
                let from = |e: [u64; 2]| {
                    let p = unplace(&call(image + GET_COORDS, &[e[0], e[1], 1]));
                    dist2([p[0], p[1]], [here[0], here[1]])
                };
                let (dt, db) = (from(t), from(b));
                if goes_back(far, dt, db, is(image, IS_DEAD, t) || is(image, IS_DEAD, b)) {
                    remove(image, s);
                    s.step = Step::Away;
                    tracing::info!("yard boat: back to the yard: he is home, the trailer was {dt:.0} m and the boat {db:.0} m away");
                    return;
                }
                // The game may judge it anew when he hitches or boards it.
                for (name, e) in [("trailer", t), ("boat", b)] {
                    let before = theft(image, e, me);
                    set(image, e, &HIS);
                    if before != (false, false) {
                        tracing::info!("yard boat: the {name} was (stolen, a theft to take) {before:?}, now {:?}", theft(image, e, me));
                    }
                }
                // At its wheel with the boat afloat: off the trailer, if the
                // game's own launch has not already let it go.
                let held = is(image, IS_ATTACHED, b) || is(image, IS_HELD, b);
                if held && db < 6.0 && is(image, IN_WATER, b) {
                    let d = call(image + PED_IN_SEAT, &[b[0], b[1], u64::from(u32::MAX)]);
                    if [d[0], d[1]] == me {
                        if image + OFF_CARRIER != 0 {
                            call(image + OFF_CARRIER, &[b[0], b[1]]);
                        }
                        if is(image, IS_ATTACHED, b) {
                            call(image + DETACH, &[b[0], b[1], 1, 1]);
                        }
                        tracing::info!("yard boat: launched with him at the wheel");
                    }
                }
                let mut by = [0u64; 4];
                let hitched = image + TOWED_BY != 0 && call(image + TOWED_BY, &[t[0], t[1], by.as_mut_ptr() as u64])[0] & 0xff != 0;
                if hitched != *towed || held != *on {
                    let p = unplace(&call(image + GET_COORDS, &[t[0], t[1], 1]));
                    tracing::info!("yard boat: hitched {hitched}, boat on the trailer {held}; trailer at ({:.1} {:.1} {:.1})", p[0], p[1], p[2]);
                    (*towed, *on) = (hitched, held);
                }
                let pos = [t, b].map(|e| unplace(&call(image + GET_COORDS, &[e[0], e[1], 1])));
                let seat = call(image + PED_IN_SEAT, &[b[0], b[1], u64::from(u32::MAX)]);
                let driving = call(image + IN_ANY_VEHICLE, &[me[0], me[1], 0, 0, 0])[0] & 0xff != 0;
                let home = dist2([SPOT[0], SPOT[1]], [pos[0][0], pos[0][1]]) < IN_YARD;
                let under = |z: f32| [SPOT[0], SPOT[1], SPOT[2] + z];
                let ground = far < NEAR && ray(image, under(0.5), under(-0.5), 1).is_some();
                let use_it = !home || hitched || !held || driving && dt < HITCHING || [seat[0], seat[1]] == me;
                if let Some(hold) = rest.step(now, use_it, ground, pos) {
                    for e in [t, b] {
                        set(image, e, &[(FREEZE, u64::from(hold))]);
                    }
                    tracing::info!("yard boat: {}; trailer at {:.2?}, boat at {:.2?}", if hold { "at rest, held still" } else { "let loose" }, pos[0], pos[1]);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const B: Bounds = ([-1.3, -3.8, -0.9], [1.3, 3.9, 1.9]);
    const T: Bounds = ([-1.25, -4.0, -0.5], [1.25, 4.6, 0.9]);

    #[test]
    fn the_rig_stays_where_he_takes_it_until_he_is_home_without_it() {
        // Towing it, at a ramp, or out on the water.
        assert!(!goes_back(4_000.0, 8.0, 10.0, false));
        assert!(!goes_back(4_000.0, 900.0, 2.0, false));
        // Home by truck, the boat left close by at a dock.
        assert!(!goes_back(20.0, 2_000.0, 80.0, false));
        assert!(goes_back(20.0, 2_000.0, 1_500.0, false));
        // Wrecked: only once he is home and not beside it.
        assert!(!goes_back(20.0, 10.0, 10.0, true));
        assert!(goes_back(20.0, 90.0, 90.0, true));
    }

    #[test]
    fn it_is_held_once_it_has_come_to_rest_and_let_loose_to_be_used() {
        let mut r = Rest::new(true);
        let at = |z: f32| [[0.0, 0.0, z], [0.0, 0.0, z + 0.6]];
        // Far off it is held; near, let down once.
        assert_eq!(r.step(0, false, false, at(3.0)), None);
        assert_eq!(r.step(0, false, true, at(3.0)), Some(false));
        // Coming down, then still.
        for k in 0..8 {
            assert_eq!(r.step(k * 250, false, true, at(3.0 - k as f32 * 0.05)), None);
        }
        let done = (8..30).find(|k| r.step(k * 250, false, true, at(2.65)).is_some()).unwrap();
        assert!(r.held && (13..=15).contains(&done), "{done}");
        // Held, near or far, it is left alone.
        assert_eq!(r.step(900_000, false, true, at(2.65)), None);
        // He drives up: loose, once. He drives off: held again.
        assert_eq!((r.step(900_250, true, true, at(2.65)), r.step(900_500, true, true, at(2.65))), (Some(false), None));
        assert!((1..12).any(|k| r.step(901_000 + k * 250, false, true, at(2.65)) == Some(true)));
        // One that never lies still is held in the end.
        let mut r = Rest::new(false);
        assert!((0..60).any(|k| r.step(k * 250, false, true, at((k % 2) as f32)) == Some(true)));
    }

    #[test]
    fn the_bow_stops_short_of_the_hitch() {
        let ahead = boat_ahead(B, T);
        assert!((ahead + B.1[1] - (T.1[1] - 0.9)).abs() < 1e-4);
        let (wide, long, mid) = footprint(B, T);
        assert!(wide >= 2.6 && (8.6..9.6).contains(&long) && mid.abs() < 0.6);
        // As the game's slot held it: 4.09 (2026-12-22).
        let (boat, trailer) = (([-1.19, -2.99, -0.26], [1.17, 2.98, 1.49]), ([-1.23, -3.66, -1.15], [1.24, 3.69, 0.30]));
        assert!((boat_height(boat, trailer) - 4.09).abs() < 0.02);
    }
}
