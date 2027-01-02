//! The speedometer's readings (the owner, 2026-12-31: "design a simple
//! speedometer", "in the middle of the screen bottom"; his pick: small, see
//! through, Vice City colours; out of VC Network since its dev415: "the spedometer
//! with speed limit should only be in leonida law", 2027-01-02). Read here some ten times a second while he
//! drives, drawn by the DLL's own window (phonemod-hle overlay/speedo.rs).

use super::{call, unplace};
use crate::modaddr::Addr;
use crate::shopconfig::{self as cfg, K};
use larp_hle::overlay::speedo::{self, Reading};
use std::sync::Mutex;

const VEHICLE_USING: Addr = Addr(0x4bf_5050);
const PED_IN_SEAT: Addr = Addr(0x4a8_5110);
const ENTITY_SPEED: Addr = Addr(0x3c0_a900);
const GET_COORDS: Addr = Addr(0x3c0_9d00);
/// Where an entity is in memory, by its handle; 0 for one that is gone. (The
/// title's PED_RESOLVE asks this one, then for the kind.)
const ENTITY_RESOLVE: Addr = Addr(0x437_2d0);
/// The engines of a vehicle, by the id its parts are found by; 0 for none.
/// What is where in it: Kerosene, src/drivetrain_car.cpp (MIT, NOTICE.txt).
const ENGINE_OF: Addr = Addr(0x505_72a0);
/// No road's limit is a boat's, a helicopter's or a plane's business.
const ENTITY_MODEL: Addr = Addr(0x3c0_a460);
const OFF_ROADS: [Addr; 3] = [Addr(0x4a8_97e0), Addr(0x4a8_98a0), Addr(0x4a8_9900)];
/// So often the road's limit is asked for.
const LIMIT_MS: u64 = 700;
const STEP_MS: u64 = 80;

type Entity = [u64; 2];

struct State {
    next: u64,
    limit_at: u64,
    limit: f32,
    sign: Sign,
    told: bool,
}
static STATE: Mutex<State> = Mutex::new(State { next: 0, limit_at: 0, limit: -1.0, sign: Sign::NEW, told: false });

/// The limit on the little sign beside the speed (mph, 0: none): another road's
/// is shown once it was read twice, so a street that is only crossed doesn't
/// flash up, and it stays a few reads past where the road has none.
struct Sign {
    shown: u32,
    next: u32,
    times: u32,
}

impl Sign {
    const NEW: Sign = Sign { shown: 0, next: 0, times: 0 };
    /// Reads without a limit before the sign goes.
    const KEPT: u32 = 5;

    /// `limit` in m/s, as the road has it.
    fn reads(&mut self, limit: f32) -> u32 {
        // (Whole fives, as signs have it.)
        let mph = if (4.0..=60.0).contains(&limit) { (limit / 0.447_04 / 5.0).round() as u32 * 5 } else { 0 };
        self.times = if mph == self.next { self.times + 1 } else { 1 };
        self.next = mph;
        if self.times >= if mph == 0 { Sign::KEPT } else if self.shown == 0 { 1 } else { 2 } {
            self.shown = mph;
        }
        self.shown
    }
}

fn f32_at(b: &[u8], at: usize) -> f32 {
    f32::from_bits(super::u32_at(b, at))
}

/// How far up its range an engine is, by what it does now and its most (both
/// in radians a second); none for numbers no engine has.
fn revs(now: f32, most: f32) -> Option<f32> {
    let rpm = 60.0 / std::f32::consts::TAU;
    ((1_000.0..=25_000.0).contains(&(most * rpm)) && (0.0..=40_000.0).contains(&(now * rpm))).then(|| (now / most).clamp(0.0, 1.0))
}

/// # Safety
/// On a script thread; `v` exists.
unsafe fn engine(image: usize, v: Entity) -> Option<f32> {
    if image + ENTITY_RESOLVE == 0 || image + ENGINE_OF == 0 {
        return None;
    }
    // SAFETY: by contract; both only look things up, and what they give is
    // read with a check.
    unsafe {
        let resolve: extern "win64" fn(*const u64) -> usize = std::mem::transmute(image + ENTITY_RESOLVE);
        let parts: extern "win64" fn(u32) -> usize = std::mem::transmute(image + ENGINE_OF);
        let at = resolve(v.as_ptr());
        let id = super::read(at + 0x9c, 4).map(|b| super::u32_at(&b, 0))?;
        let of = parts(id);
        let head = super::read(of + 0xec, 12)?;
        if !(1..=16).contains(&super::u32_at(&head, 0)) {
            return None;
        }
        let first = super::read(super::u64_at(&head, 4) as usize, 0x78)?;
        revs(f32_at(&first, 0x34), f32_at(&first, 0x70))
    }
}

/// _GET_VEHICLE_PETROL_CAPACITY_AND_LEVEL (vehicle 2, capacity*, level*).
const PETROL: Addr = Addr(0x4a8_6fc0);

/// The fuel fraction now (level over capacity; 0 when unknown), read without
/// adding a stored state to the title's list.
///
/// # Safety
/// As `call`; `v` live.
unsafe fn fuel_now(image: usize, v: [u64; 2]) -> f32 {
    let (mut cap, mut lvl) = (0u64, 0u64);
    // SAFETY: by contract; the native writes one value into each slot.
    unsafe { call(image + PETROL, &[v[0], v[1], &mut cap as *mut u64 as u64, &mut lvl as *mut u64 as u64]) };
    let (c, l) = (f32::from_bits(cap as u32), f32::from_bits(lvl as u32));
    if c > 0.0 && c.is_finite() && l.is_finite() { (l / c).clamp(0.0, 1.0) } else { 0.0 }
}

/// How far over the limit the numbers turn red, in mph: where a cop minds.
fn over() -> f32 {
    if cfg::int(K::POLICE_TRAFFIC_STAR) != 0 { cfg::int(K::POLICE_SPEEDING_OVER) as f32 } else { 15.0 }
}

const CLOCK_SECONDS: Addr = Addr(0x3cd_3220);

/// The game's clock as it was last seen to go on: its seconds, when, and how long
/// it took (about a second with VC Network's Real time).
struct Clock {
    seconds: u64,
    at: u64,
    took: u64,
}

impl Clock {
    /// Whether it stands: the pause menu.
    fn stands(&mut self, seconds: u64, now: u64) -> bool {
        if seconds != self.seconds {
            *self = Clock { seconds, at: now, took: now.saturating_sub(self.at).min(1_500) };
        }
        now > self.at + if self.took > 500 { 2_500 } else { 1_500 }
    }
}

/// # Safety
/// On a script thread.
unsafe fn standing(image: usize, now: u64) -> bool {
    static CLOCK: Mutex<Clock> = Mutex::new(Clock { seconds: 0, at: 0, took: 0 });
    // SAFETY: by contract; a native without an argument.
    let seconds = unsafe { call(image + CLOCK_SECONDS, &[]) }[0];
    CLOCK.lock().unwrap_or_else(|e| e.into_inner()).stands(seconds, now)
}

#[test]
fn the_pause_menu_is_told_by_the_clock() {
    let mut c = Clock { seconds: 0, at: 0, took: 0 };
    assert!(!c.stands(10, 5_000) && !c.stands(12, 5_100) && !c.stands(12, 6_500) && c.stands(12, 6_700));
    // Once a second only, as with Real time.
    assert!(!c.stands(13, 7_000) && !c.stands(14, 8_000) && !c.stands(14, 10_400) && c.stands(14, 10_600));
}

/// # Safety
/// On the rooms' maker thread.
pub(crate) unsafe fn maker_tick(image: usize, me: Entity, now: u64) {
    if cfg::int(K::SPEEDOMETER) == 0 || !crate::modsave::ready() || [VEHICLE_USING, PED_IN_SEAT, ENTITY_SPEED, GET_COORDS].iter().any(|&a| image + a == 0) {
        return;
    }
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    if now < s.next {
        return;
    }
    s.next = now + STEP_MS;
    // SAFETY: by contract, throughout; the handles were read just now.
    unsafe {
        let v = call(image + VEHICLE_USING, &[me[0], me[1], 0]);
        let v = [v[0], v[1]];
        if v == [0; 2] {
            return;
        }
        let d = call(image + PED_IN_SEAT, &[v[0], v[1], u64::from(u32::MAX)]);
        // (The pause menu: the clock stands.)
        if [d[0], d[1]] != me || standing(image, now) {
            return;
        }
        let speed = f32::from_bits(call(image + ENTITY_SPEED, &v)[0] as u32);
        if !speed.is_finite() {
            return;
        }
        if now >= s.limit_at {
            s.limit_at = now + LIMIT_MS;
            let him = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
            let model = if image + ENTITY_MODEL == 0 { 0 } else { call(image + ENTITY_MODEL, &v)[0] };
            let road = model != 0 && !OFF_ROADS.iter().any(|&a| image + a != 0 && call(image + a, &[model])[0] & 0xff != 0);
            let limit = if road { super::cops::road_limit(image, him) } else { -1.0 };
            if s.sign.reads(limit) != 0 && !road {
                s.sign = Sign::NEW;
            }
            s.limit = if speed < 7.0 || super::cops::in_mission() { -1.0 } else { limit };
        }
        let engine = engine(image, v);
        let fuel = fuel_now(image, v);
        if !s.told {
            s.told = true;
            tracing::info!("speedometer: {speed:.1} m/s, engine at {engine:?} of its range, fuel {fuel:.2}, limit {:.1} m/s", s.limit);
        }
        speedo::set(Reading { mph: (speed / 0.447_04).round() as u32, revs: engine.unwrap_or(0.0), fuel, over: speed >= 7.0 && super::cops::too_fast(speed, s.limit, over() * super::cops::MPH), limit: s.sign.shown });
    }
}

#[test]
fn an_engine_is_between_nothing_and_its_most() {
    // 3,000 of 6,500 a minute.
    let r = |rpm: f32| rpm / 60.0 * std::f32::consts::TAU;
    assert!((revs(r(3_000.0), r(6_500.0)).unwrap() - 3.0 / 6.5).abs() < 1e-3);
    assert_eq!(revs(r(7_000.0), r(6_500.0)), Some(1.0));
    assert_eq!(revs(0.0, r(6_500.0)), Some(0.0));
    for (now, most) in [(1.0, 0.0), (1.0, f32::NAN), (f32::NAN, 600.0), (-5.0, 600.0), (1.0, 1e9)] {
        assert_eq!(revs(now, most), None);
    }
}

#[test]
fn the_sign_waits_for_a_road_to_be_his() {
    let mph = |v: f32| v * 0.447_04;
    let mut s = Sign::NEW;
    assert_eq!(s.reads(mph(45.0)), 45);
    // A street he crosses, then one he takes.
    assert_eq!((s.reads(mph(30.0)), s.reads(mph(45.0)), s.reads(mph(30.0)), s.reads(mph(30.0))), (45, 45, 45, 30));
    // No limit: kept a moment, then gone; rubbish counts as none.
    assert_eq!([-1.0, f32::NAN, -1.0, 900.0, -1.0].map(|v| s.reads(v)), [30, 30, 30, 30, 0]);
    assert_eq!(s.reads(mph(59.6)), 60);
}
