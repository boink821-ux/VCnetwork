//! The two armoured cars the game has but never made into something to own
//! (no inventory item: not for its garages, nor Scooter Bros). They are kept
//! with the mod's save lines (tag `depot`), as the boats are, and one asked
//! for is brought to him: it is made on a road a little way off with a driver,
//! who drives it over, gets out and walks away (the owner's word, 2026-12-25:
//! as Scooter Bros does). How to send a driver somewhere and tell that he is
//! stuck: ViceHook's nav.lua and docs/DRIVING.md (MIT, Ethan Aldrich).

use crate::shop::registration::Kept;
use super::{call, lottest, mm3, place, ray, read, spawn_allowed, staff, u64_at, unplace, vehicles_near, IS_MODEL_IN_CDIMAGE, TASK_UNPIN};
use crate::modaddr::Addr;
use crate::modsave;
use crate::shopmap::Collection;
use larp_hle::settings::shop as menu;
use std::sync::{Mutex, MutexGuard};

type Entity = [u64; 2];
type Pos = [f32; 3];

const APC: u32 = crate::shop::joaat(b"vehiclespec_apc_base_spec_item");
const RIDGWAY: u32 = crate::shop::joaat(b"vehiclespec_ridgway_base_spec_item");

const REQUEST_MODEL: Addr = Addr(0x446_1060);
const MODEL_LOADED: Addr = Addr(0x446_95e0);
const MODEL_RELEASE: Addr = Addr(0x446_0770);
const GET_COORDS: Addr = Addr(0x3c0_9d00);
const SET_COORDS: Addr = Addr(0x3c1_3760);
const SET_ROTATION: Addr = Addr(0x3c1_4d00);
const DOES_EXIST: Addr = Addr(0x3c0_7510);
const MISSION_ENTITY: Addr = Addr(0x3c1_2f00);
const PED_IN_SEAT: Addr = Addr(0x4a8_5110);
const DOORS_LOCKED: Addr = Addr(0x4a9_2fe0);
const NEEDS_KEYS: Addr = Addr(0x4a9_3ea0);
const SET_ALARM: Addr = Addr(0x4a9_1ba0);
const OWNED_BY_PLAYER: Addr = Addr(0x4a9_35a0);
const SET_STOLEN: Addr = Addr(0x4a9_3af0);
const DELETE_VEHICLE: Addr = Addr(0x4a8_0530);
const CLOSEST_NODE_HEADING: Addr = Addr(0x445_dbe0);
/// TASK_VEHICLE_DRIVE_TO_COORD (ped 2, vehicle 2, place 2, speed, 0, 0, style, radius, -1).
const DRIVE_TO: Addr = Addr(0x44c_9120);
const INTO_VEHICLE: Addr = Addr(0x4bf_8ea0);
const LEAVE_ANY_VEHICLE: Addr = Addr(0x44c_7440);
const WANDER: Addr = Addr(0x44c_a780);
const BLOCK_EVENTS: Addr = Addr(0x4bd_5cb0);
const ENGINE_ON: Addr = Addr(0x4a9_3160);
const DELETE_PED: Addr = Addr(0x4bc_9280);
const KEEP_TASK: Addr = Addr(0x4bd_95e0);
/// A driver who got out is taken away this far from him, or after this long.
const DRIVER_FAR: f32 = 35.0;
const DRIVER_MS: u64 = 60_000;
/// So long after he got in, nothing about it is a crime (the owner, 2026-12-25:
/// it was taken for the driver's, and two stars came 18 s after he got in).
const HIS_MS: u64 = 6_000;
const HIS_MOST_MS: u64 = 25_000;
/// Drives as the game's own traffic does.
const STYLE: u64 = 0x10_4087;
const SPEED: f32 = 15.0;
/// Near enough to stop; stuck so long is told again, twice; all in all.
const THERE: f32 = 9.0;
const STUCK_MS: u64 = 9_000;
const MOST_MS: u64 = 75_000;

/// Who brings it.
const DRIVERS: [&str; 3] = ["a_m_x_aa_trailerparkcity_mixed_mixed_low_00", "a_m_x_aa_criminalcity_casual_mixed_mid_00", "a_m_x_aa_trailerpark_mixed_mixed_low_00"];

/// The marker goes when he is in it, or after this long.
const MARK_MS: u64 = 10 * 60_000;
/// Not on top of him, and not out of his sight.
const NEAR: f32 = 12.0;
const FAR: f32 = 110.0;

pub(crate) fn ours(key: u32) -> bool {
    key == APC || key == RIDGWAY
}

/// (The game has no text for a vehicle that is no item.)
pub(crate) fn called(key: u32) -> Option<&'static str> {
    match key {
        APC => Some("APC"),
        RIDGWAY => Some("Ridgway"),
        _ => None,
    }
}

enum Phase {
    Asked,
    Making { task: usize, pin: [u64; 4], since: u64, at: [f32; 4] },
    /// It stands there; its driver is being made.
    Driver { car: Entity, task: usize, pin: [u64; 4], since: u64, at: [f32; 4] },
}

/// On the way to him.
#[derive(Clone, Copy)]
struct Trip { ped: Entity, to: Pos, since: u64, sent: u64, spot: Pos, spot_at: u64, tries: u8 }

/// A driver who got out: he walks off and is taken away out of sight. Never
/// let go to the game: he would tell the police that his car is gone.
struct Gone { ped: Entity, at: u64, walks: bool }

struct Job { key: u32, model: u64, since: u64, phase: Phase, paid: u32 }

struct Out { key: u32, entity: Entity, at: Pos, since: u64, boarded: Option<u64>, trip: Option<Trip>, kept: Kept }

struct State { generation: u64, owned: Vec<u32>, job: Option<Job>, out: Vec<Out>, gone: Vec<Gone>, next: u64 }

static STATE: Mutex<State> = Mutex::new(State { generation: 0, owned: Vec::new(), job: None, out: Vec::new(), gone: Vec::new(), next: 0 });

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

pub(crate) fn contains(key: u32) -> bool {
    state().owned.contains(&key)
}

pub(crate) fn save_lines() -> Vec<String> {
    let s = state();
    if s.owned.is_empty() { return Vec::new(); }
    vec![format!("depot {}", s.owned.iter().map(|k| format!("{k:08x}")).collect::<Vec<_>>().join(" "))]
}

fn parse(lines: &[String]) -> Vec<u32> {
    let mut all = Vec::new();
    for word in modsave::tagged(lines, "depot").flatten() {
        if let Ok(key) = u32::from_str_radix(word, 16) && ours(key) && !all.contains(&key) {
            all.push(key);
        }
    }
    all
}

pub(crate) fn restore(lines: &[String]) {
    let owned = parse(lines);
    if !owned.is_empty() { tracing::info!("depot: {owned:08x?}"); }
    let mut s = state();
    s.owned = owned;
    s.job = None;
}

pub(crate) fn check(key: u32) -> Result<(), &'static str> {
    if !modsave::ready() {
        Err("Wait for your save to load.")
    } else if contains(key) {
        Err("You already own this one.")
    } else {
        Ok(())
    }
}

/// Paid in full, or free.
pub(crate) fn grant(key: u32, generation: u64) -> Result<(), &'static str> {
    if generation != modsave::generation() { return Err("Your save changed during the purchase."); }
    check(key)?;
    state().owned.push(key);
    tracing::info!("depot: {key:08x} is his");
    Ok(())
}

fn name(key: u32) -> String {
    menu::catalog().iter().find(|e| e.key == key).map_or_else(|| "Vehicle".into(), menu::shown)
}

/// "Bring it to me".
const DELIVERY: &str = "Vehicle delivery";

/// What the driver takes each time (the owner, 2026-12-25: more than Scooter
/// Bros, for what is kept for him).
pub(crate) fn fee() -> u32 {
    if menu::free() { 0 } else { crate::shopconfig::money(crate::shopconfig::K::BIG_DELIVERY) }
}

pub(crate) fn ask(key: u32) {
    let Some(model) = crate::shopvalet::vehicle_model(key).filter(|_| modsave::ready() && contains(key)) else {
        menu::status("You don't own this one.");
        return;
    };
    let mut s = state();
    if s.job.is_some() || s.out.iter().any(|o| o.key == key && o.trip.is_some()) {
        menu::status("It's already on its way.");
        return;
    }
    // (The driver is paid first; it comes back if he cannot come.)
    let paid = fee();
    if paid > 0 && !crate::shopbank::charge(paid.into(), DELIVERY) {
        menu::status_args("The driver costs {0}. Put more money in your bank first.", &[&larp_i18n::money(paid.into())]);
        return;
    }
    tracing::info!("depot: {key:08x} called for {paid}");
    s.job = Some(Job { key, model, since: crate::shop::now_ms(), phase: Phase::Asked, paid });
    drop(s);
    menu::status("Calling your driver...");
}

pub(crate) fn marker() -> Option<(Pos, Collection)> {
    let Ok(s) = STATE.try_lock() else { return None };
    if s.generation != modsave::generation() { return None; }
    let now = crate::shop::now_ms();
    s.out.last().filter(|o| o.boarded.is_none() && now < o.since + MARK_MS).map(|o| (o.at, Collection::Car))
}

/// # Safety
/// As `call`.
unsafe fn exists(image: usize, e: Entity) -> bool {
    // SAFETY: by contract.
    e != [0; 2] && unsafe { call(image + DOES_EXIST, &e)[0] } & 0xff != 0
}

/// # Safety
/// As `call`; `e` exists.
unsafe fn driver(image: usize, e: Entity) -> Entity {
    // SAFETY: by contract.
    let d = unsafe { call(image + PED_IN_SEAT, &[e[0], e[1], u64::from(u32::MAX)]) };
    [d[0], d[1]]
}

/// Whether getting into it now, or having just done so, is no crime. Only at
/// its door: beside a parked one the police are the police.
fn is_his(driven: bool, boarded: Option<u64>, far: f32, witness: bool) -> bool {
    match boarded {
        None => !driven && far < 5.0,
        Some(t) => t < HIS_MS || witness && t < HIS_MOST_MS,
    }
}

/// Points round him whose nearest road is looked at.
fn points(c: Pos, rings: &'static [f32]) -> impl Iterator<Item = Pos> {
    rings.iter().copied().flat_map(move |r| (0..8).map(move |k| {
        let a = k as f32 * std::f32::consts::FRAC_PI_4;
        [c[0] + a.sin() * r, c[1] + a.cos() * r, c[2]]
    }))
}

/// Where it is brought to, and where it sets out from, the best first.
const CLOSE: &[f32] = &[14.0, 24.0, 38.0, 55.0, 75.0];
const AWAY: &[f32] = &[110.0, 135.0, 90.0, 160.0];

fn fits(at: Pos, him: Pos, near: f32, far: f32) -> bool {
    let d = flat(at, him);
    at.iter().all(|v| v.is_finite()) && (near..=far).contains(&d) && (at[2] - him[2]).abs() < 25.0
}

fn flat(a: Pos, b: Pos) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// # Safety
/// As `call`.
unsafe fn spot(image: usize, him: Pos, rings: &'static [f32], near: f32, far: f32) -> Option<[f32; 4]> {
    for p in points(him, rings) {
        let (q, mut node, mut nh) = (place(p), [0u64; 4], [0f32; 4]);
        // SAFETY: by contract; the native's own out cells.
        let found = unsafe { call(image + CLOSEST_NODE_HEADING, &[q[0], q[1], node.as_mut_ptr() as u64, nh.as_mut_ptr() as u64, 1])[0] } & 0xff != 0;
        let at = unplace(&node);
        if !found || !fits(at, him, near, far) || !vehicles_near(image, at, 7.0).is_empty() { continue; }
        // SAFETY: as above.
        let Some((_, ground)) = (unsafe { ray(image, [at[0], at[1], at[2] + 3.0], [at[0], at[1], at[2] - 4.0], 1) }) else { continue };
        return Some([at[0], at[1], ground[2], nh[0]]);
    }
    None
}

/// # Safety
/// On the rooms' maker thread.
pub(super) unsafe fn maker_tick(image: usize, maker: super::Maker, me: Entity, now: u64) {
    if !modsave::ready() { return; }
    let Ok(mut g) = STATE.try_lock() else { return };
    let s = &mut *g;
    if s.generation != modsave::generation() {
        // Entities and tasks of before a load are gone.
        s.generation = modsave::generation();
        s.job = None;
        s.out.clear();
        s.gone.clear();
        super::bribes::car_hold(false);
    }
    if now < s.next || s.job.is_none() && s.out.is_empty() && s.gone.is_empty() { return; }
    s.next = now + 250;
    // SAFETY: by contract, throughout; only what was made here is removed.
    unsafe {
        // (Gone on its way, blown up perhaps: its driver goes home as after a trip.)
        let State { out, gone, .. } = &mut *s;
        out.retain(|o| {
            let there = exists(image, o.entity);
            if !there && let Some(t) = o.trip {
                tracing::info!("depot: {:08x} was lost on its way", o.key);
                menu::status_args("{0} was wrecked on the way. Call it again.", &[&name(o.key)]);
                gone.push(Gone { ped: t.ped, at: now, walks: false });
            }
            there
        });
        for o in &mut s.out {
            o.at = unplace(&call(image + GET_COORDS, &[o.entity[0], o.entity[1], 1]));
            // (Not while our driver is at its wheel: then it is his to drive.)
            if o.trip.is_none() { o.kept.watch(image, o.entity, o.key, now); }
            if o.boarded.is_none() && driver(image, o.entity) == me {
                o.boarded = Some(now);
                tracing::info!("depot: he is in {:08x}", o.key);
            }
        }
        let him = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
        for o in &mut s.out {
            let Some(trip) = o.trip else { continue };
            o.trip = drives(image, o, trip, him, now);
            if o.trip.is_none() {
                // (It may just have been put nearer.)
                o.at = unplace(&call(image + GET_COORDS, &[o.entity[0], o.entity[1], 1]));
                o.since = now;
                o.kept = Kept::default();
                o.kept.watch(image, o.entity, o.key, now);
                s.gone.push(Gone { ped: trip.ped, at: now, walks: false });
                menu::status_args("{0} is here, {1} m from you.", &[&name(o.key), &format!("{:.0}", flat(o.at, him))]);
            }
        }
        // He got out a moment ago: off he walks.
        s.gone.retain_mut(|g| {
            if !exists(image, g.ped) { return false; }
            let [a, b] = g.ped;
            if !g.walks && now >= g.at + 3_500 {
                g.walks = true;
                call(image + KEEP_TASK, &[a, b, 1]);
                call(image + WANDER, &[a, b, u64::from(10.0f32.to_bits()), 10]);
            }
            let far = flat(unplace(&call(image + GET_COORDS, &[a, b, 1])), him);
            if g.walks && (far > DRIVER_FAR || now >= g.at + DRIVER_MS) {
                let mut h = g.ped;
                call(image + DELETE_PED, &[h.as_mut_ptr() as u64]);
                return false;
            }
            true
        });
        let witness = !s.gone.is_empty();
        super::bribes::car_hold(s.out.iter().any(|o| is_his(o.trip.is_some(), o.boarded.map(|t| now - t), flat(o.at, him), witness)));
        let Some(mut job) = s.job.take() else { return };
        match advance(image, maker, me, him, now, &mut job, &mut s.out) {
            Ok(false) => s.job = Some(job),
            Ok(true) => {
                call(image + MODEL_RELEASE, &[job.model]);
                let (far, driven) = s.out.last().map_or((0.0, false), |o| (flat(o.at, him), o.trip.is_some()));
                tracing::info!("depot: {:08x} made {far:.0} m off, driven {driven}", job.key);
                let line = if driven { "{0} is on its way, {1} m from you. It's on your map." } else { "{0} is on the road, {1} m from you. It's on your map." };
                menu::status_args(line, &[&name(job.key), &format!("{far:.0}")]);
            }
            Err(why) => {
                call(image + MODEL_RELEASE, &[job.model]);
                tracing::warn!("depot: {:08x} not made: {why}", job.key);
                crate::shopbank::put(job.paid.into(), "Delivery refund");
                menu::status(why);
            }
        }
    }
}

/// # Safety
/// As `maker_tick`.
unsafe fn advance(image: usize, maker: super::Maker, me: Entity, him: Pos, now: u64, job: &mut Job, out: &mut Vec<Out>) -> Result<bool, &'static str> {
    // SAFETY: by contract, throughout.
    unsafe {
        match &mut job.phase {
            Phase::Asked => {
                if out.iter().any(|o| o.key == job.key && driver(image, o.entity) == me) {
                    return Err("You're already driving it.");
                }
                if call(image + IS_MODEL_IN_CDIMAGE, &[job.model])[0] & 0xff == 0 {
                    return Err("Your game doesn't have this vehicle.");
                }
                call(image + REQUEST_MODEL, &[job.model]);
                if call(image + MODEL_LOADED, &[job.model])[0] & 0xff == 0 || !spawn_allowed(image) {
                    return if now > job.since + 30_000 { Err("It couldn't be brought right now. Try again.") } else { Ok(false) };
                }
                // A way off with somewhere to go; else where it is wanted.
                let close = spot(image, him, CLOSE, NEAR, FAR).ok_or("There's no free road near you. Go closer to one.")?;
                let at = if image + DRIVE_TO != 0 { spot(image, him, AWAY, 60.0, 220.0).unwrap_or(close) } else { close };
                let (task, pin) = lottest::start_vehicle(image, maker.native, job.model, at).ok_or("It couldn't be brought right now. Try again.")?;
                job.phase = Phase::Making { task, pin, since: now, at };
                Ok(false)
            }
            Phase::Making { task, pin, since, at } => {
                let Some((e, status)) = lottest::poll(image, *task, pin, *since, now) else { return Ok(false) };
                if e == [0; 2] {
                    tracing::warn!("depot: made nothing (status {status})");
                    return Err("It couldn't be brought right now. Try again.");
                }
                let (q, r) = (place([at[0], at[1], at[2] + 1.2]), place([0.0, 0.0, at[3].to_radians()]));
                call(image + MISSION_ENTITY, &[e[0], e[1], 1, 1]);
                call(image + SET_COORDS, &[e[0], e[1], q[0], q[1], 0, 0, 0, 0, 0]);
                call(image + SET_ROTATION, &[e[0], e[1], r[0], r[1], 2, 1]);
                // (Unlocked, and no theft to take.)
                for (native, on) in [(DOORS_LOCKED, 1), (NEEDS_KEYS, 0), (SET_ALARM, 0), (OWNED_BY_PLAYER, 1), (SET_STOLEN, 0)] {
                    if image + native != 0 { call(image + native, &[e[0], e[1], on]); }
                }
                // The same one out already goes.
                out.retain(|o| {
                    if o.key != job.key { return true; }
                    if driver(image, o.entity) == [0; 2] {
                        let mut h = o.entity;
                        call(image + MISSION_ENTITY, &[h[0], h[1], 1, 1]);
                        call(image + DELETE_VEHICLE, &[h.as_mut_ptr() as u64]);
                    }
                    false
                });
                let at = *at;
                let here = [at[0], at[1], at[2]];
                let man = (flat(here, him) > 55.0).then(|| DRIVERS.iter().map(|m| mm3(m)).find(|&m| call(image + IS_MODEL_IN_CDIMAGE, &[m])[0] & 0xff != 0)).flatten();
                // (Made beside it: he sits in it a moment later.)
                let beside = [at[0] + 3.0, at[1], at[2] + 1.0, at[3]];
                if let Some((task, pin)) = man.and_then(|m| staff::ask(image, maker, m, beside)) {
                    job.phase = Phase::Driver { car: e, task, pin, since: now, at };
                    return Ok(false);
                }
                bring_here(image, e, him);
                out.push(Out { key: job.key, entity: e, at: here, since: now, boarded: None, trip: None, kept: Kept::default() });
                Ok(true)
            }
            Phase::Driver { car, task, pin, since, at } => {
                let car = *car;
                let here = [at[0], at[1], at[2]];
                let b = read(*task, 0x40);
                let status = b.as_ref().and_then(|b| b.get(0x12).copied()).unwrap_or(0);
                if !(5..=7).contains(&status) && now < *since + 12_000 { return Ok(false); }
                let ped = b.map_or([0; 2], |b| [u64_at(&b, 0x28), u64_at(&b, 0x30)]);
                let unpin: extern "win64" fn(*mut u64) = std::mem::transmute(image + TASK_UNPIN);
                unpin(pin.as_mut_ptr());
                let to = spot(image, him, CLOSE, NEAR, FAR);
                let mut trip = None;
                if let (true, true, Some(to)) = (exists(image, ped), exists(image, car), to) {
                    let [a, b] = ped;
                    call(image + MISSION_ENTITY, &[a, b, 1, 1]);
                    call(image + BLOCK_EVENTS, &[a, b, 1]);
                    call(image + INTO_VEHICLE, &[a, b, car[0], car[1], u64::from(u32::MAX)]);
                    call(image + ENGINE_ON, &[car[0], car[1], 1, 1, 0]);
                    let to = [to[0], to[1], to[2]];
                    send(image, ped, car, to);
                    tracing::info!("depot: {:08x} is driven from {here:.0?} to {to:.0?}", job.key);
                    trip = Some(Trip { ped, to, since: now, sent: now, spot: here, spot_at: now, tries: 0 });
                } else {
                    tracing::warn!("depot: no driver (status {status}): put on the road near him");
                    if exists(image, ped) {
                        let mut h = ped;
                        call(image + MISSION_ENTITY, &[h[0], h[1], 1, 1]);
                        call(image + DELETE_PED, &[h.as_mut_ptr() as u64]);
                    }
                    bring_here(image, car, him);
                }
                out.push(Out { key: job.key, entity: car, at: here, since: now, boarded: None, trip, kept: Kept::default() });
                Ok(true)
            }
        }
    }
}

/// # Safety
/// As `call`; both exist, he sits at the wheel.
unsafe fn send(image: usize, ped: Entity, car: Entity, to: Pos) {
    let q = place(to);
    // SAFETY: by contract; the native's twelve cells.
    unsafe { call(image + DRIVE_TO, &[ped[0], ped[1], car[0], car[1], q[0], q[1], u64::from(SPEED.to_bits()), 0, 0, STYLE, u64::from(5.0f32.to_bits()), u64::from((-1.0f32).to_bits())]) };
}

/// Nobody drives it: it is put on the free road nearest to him.
///
/// # Safety
/// As `call`.
unsafe fn bring_here(image: usize, car: Entity, him: Pos) {
    // SAFETY: by contract; one made here, nobody in it but its driver.
    unsafe {
        let Some(at) = spot(image, him, CLOSE, NEAR, FAR) else { return };
        let (q, r) = (place([at[0], at[1], at[2] + 1.2]), place([0.0, 0.0, at[3].to_radians()]));
        call(image + SET_COORDS, &[car[0], car[1], q[0], q[1], 0, 0, 0, 0, 0]);
        call(image + SET_ROTATION, &[car[0], car[1], r[0], r[1], 2, 1]);
    }
}

/// How the trip goes on; None: it is over and he gets out.
///
/// # Safety
/// As `maker_tick`; `o` exists.
unsafe fn drives(image: usize, o: &Out, mut t: Trip, him: Pos, now: u64) -> Option<Trip> {
    // SAFETY: by contract.
    unsafe {
        let out = |why: &str| {
            tracing::info!("depot: {:08x} {why} after {} s, {:.0} m from him", o.key, (now - t.since) / 1000, flat(o.at, him));
            if exists(image, t.ped) { call(image + LEAVE_ANY_VEHICLE, &[t.ped[0], t.ped[1], 0, 0]); }
        };
        let at_wheel = exists(image, t.ped) && driver(image, o.entity) == t.ped;
        // (He is in his seat a moment after he was put there, not at once.)
        if !at_wheel && now < t.since + 2_500 { return Some(t); }
        if !at_wheel {
            out("lost its driver");
            return None;
        }
        // (He walked over to it: near enough.)
        if flat(o.at, t.to) <= THERE || flat(o.at, him) <= 11.0 {
            out("is there");
            return None;
        }
        if flat(o.at, t.spot) >= 3.0 {
            (t.spot, t.spot_at) = (o.at, now);
        }
        let stuck = now >= t.spot_at + STUCK_MS;
        if now >= t.since + MOST_MS || stuck && t.tries >= 2 {
            if flat(o.at, him) > 45.0 { bring_here(image, o.entity, him); }
            out("did not get through");
            return None;
        }
        // (Told again too when he has gone far from where he was.)
        if stuck || flat(t.to, him) > FAR && now >= t.sent + 5_000 {
            if stuck { t.tries += 1; }
            (t.spot_at, t.sent) = (now, now);
            if let Some(to) = spot(image, him, CLOSE, NEAR, FAR) { t.to = [to[0], to[1], to[2]]; }
            send(image, t.ped, o.entity, t.to);
        }
        Some(t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taking_what_was_brought_is_no_crime() {
        // On its way it is the driver's; then his while he is beside it.
        assert!(!is_his(true, None, 5.0, false) && is_his(false, None, 3.0, true) && !is_his(false, None, 8.0, true));
        // In it: a moment, longer while the driver looks on, never for good.
        assert!(is_his(false, Some(1_000), 0.0, false) && !is_his(false, Some(7_000), 0.0, false));
        assert!(is_his(false, Some(20_000), 0.0, true) && !is_his(false, Some(26_000), 0.0, true));
    }

    #[test]
    fn only_the_two_are_kept_and_come_back_from_a_save() {
        assert_eq!([APC, RIDGWAY], [0x94ed_63a4, 0xefd2_4926]);
        let lines = vec!["dock 1499747f".to_owned(), format!("depot {APC:08x} {APC:08x} 5082e933 zz {RIDGWAY:08x}")];
        assert_eq!(parse(&lines), [APC, RIDGWAY]);
        assert!([APC, RIDGWAY].iter().all(|k| crate::shopvalet::vehicle_model(*k).is_some()));
    }

    #[test]
    fn a_place_is_near_him_but_not_on_him() {
        let him = [100.0, -50.0, 5.0];
        assert!(points(him, CLOSE).count() == 40 && points(him, CLOSE).all(|p| fits(p, him, NEAR, FAR)));
        assert!(points(him, AWAY).all(|p| fits(p, him, 60.0, 220.0)));
        assert!(!fits(him, him, NEAR, FAR) && !fits([100.0, 100.0, 5.0], him, NEAR, FAR) && !fits([120.0, -50.0, 60.0], him, NEAR, FAR));
    }
}
