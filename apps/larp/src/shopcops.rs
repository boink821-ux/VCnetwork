//! What both VC Network and Leonida Law (apps/leonidalaw) ask the title about
//! the police: his stars, who is a cop, who sees whom, a road's speed limit. Only
//! questions, and the one way to make him wanted without a face.
//!
//! The harder police themselves (pull overs, the Highway Patrol, fines) are
//! Leonida Law's since dev414.

use super::{call, dist, unplace};
use crate::modaddr::Addr;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

type Entity = [u64; 2];
type Pos = [f32; 3];

fn bits(v: f32) -> u64 {
    u64::from(v.to_bits())
}

pub(crate) const LOST_SIGHT: Addr = Addr(0x3e8_8ec0);

pub(crate) const IS_COP: Addr = Addr(0x3e8_c080);

/// What VI_RAISE_PLAYER_WANTED_LEVEL calls, (ped, level, bool, bool, whether
/// they know him): the native always says yes to the last.
pub(crate) const RAISE_INNER: Addr = Addr(0x236_7480);

pub(crate) const PED_RESOLVE: Addr = Addr(0x526_e340);

pub(crate) const CLEAR_LOS: Addr = Addr(0x3c0_d2c0);

/// A ped's body (its bones) by its id; none while it is still being made.
pub(crate) const PED_BODY: Addr = Addr(0x4fa_1020);

/// The part of a ped that says what kind it is, by its id.
pub(crate) const PED_MIND: Addr = Addr(0x4e5_9150);

/// GET_NTH_CLOSEST_VEHICLE_NODE_ID_WITH_HEADING (place 2, which, heading and
/// lanes out, flags, float, bool): the node's id.
pub(crate) const NODE_ID: Addr = Addr(0x445_e500);

pub(crate) const NODE_PLACE: Addr = Addr(0x445_f5c0);

/// _GET_ROAD_NODE_SPEED_LIMIT (id, in mph): the game's own limit of that road, -1 for none.
pub(crate) const NODE_LIMIT: Addr = Addr(0x445_ec50);

pub(crate) const MPH: f32 = 0.447_04;

/// The police want him at `level`, but nobody can say what he looks like
/// (somebody called, somebody talked).
///
/// # Safety
/// On a script thread; `me` exists.
pub(crate) unsafe fn wanted_unseen(image: usize, me: Entity, level: i32) {
    if image + RAISE_INNER == 0 || image + PED_RESOLVE == 0 {
        return;
    }
    // SAFETY: by contract: the two functions the title's own native calls, in
    // its order and with its values but for the last.
    unsafe {
        let resolve: extern "win64" fn(*const u64) -> usize = std::mem::transmute(image + PED_RESOLVE);
        let raise: extern "win64" fn(usize, i32, bool, bool, bool) = std::mem::transmute(image + RAISE_INNER);
        let ped = resolve(me.as_ptr());
        if ped != 0 {
            raise(ped, level, true, true, false);
        }
    }
}

/// The stars the hook last read, and whether a mission is on.
pub(crate) static STARS: AtomicI32 = AtomicI32::new(0);

pub(crate) static MISSION: AtomicBool = AtomicBool::new(false);

/// No cop sees him now, though he is wanted.
pub(crate) static UNSEEN: AtomicBool = AtomicBool::new(false);

pub(crate) fn says(stars: i32, mission: bool) {
    STARS.store(stars, Ordering::Relaxed);
    MISSION.store(mission, Ordering::Relaxed);
}

/// His stars, and whether they see him.
pub(crate) fn stands() -> (i32, bool) {
    (STARS.load(Ordering::Relaxed), !UNSEEN.load(Ordering::Relaxed))
}

pub(crate) fn in_mission() -> bool {
    MISSION.load(Ordering::Relaxed)
}

/// Where a ped is in memory, 0 for none.
///
/// # Safety
/// On a script thread.
pub(crate) unsafe fn ped_at(image: usize, e: Entity) -> usize {
    if e == [0; 2] || image + PED_RESOLVE == 0 {
        return 0;
    }
    // SAFETY: by contract; it reads, and gives none for what is gone.
    unsafe {
        let resolve: extern "win64" fn(*const u64) -> usize = std::mem::transmute(image + PED_RESOLVE);
        resolve(e.as_ptr())
    }
}

/// The id a ped's parts are found by.
///
/// # Safety
/// On a script thread.
pub(crate) unsafe fn ped_id(image: usize, e: Entity) -> Option<u32> {
    const ID: usize = 0x9c;
    // SAFETY: by contract.
    let ped = unsafe { ped_at(image, e) };
    if ped == 0 { None } else { super::read(ped + ID, 4).filter(|v| v.len() == 4).map(|v| super::u32_at(&v, 0)) }
}

/// Whether nothing is between two peds. The title's own check takes for granted
/// that both have their bodies: on dev325 a cop who had none yet crashed the game
/// (the owner's log, 2026-12-31 03:16 UTC, read of 0x340 at 0x4ef4b4f).
///
/// # Safety
/// On a script thread; both are peds.
pub(crate) unsafe fn sees(image: usize, a: Entity, b: Entity) -> bool {
    if [CLEAR_LOS, PED_BODY].iter().any(|&x| image + x == 0) {
        return false;
    }
    // SAFETY: by contract; the two functions the check itself calls, asked first.
    unsafe {
        let body: extern "win64" fn(u32) -> usize = std::mem::transmute(image + PED_BODY);
        let whole = |e: Entity| {
            let bones = ped_id(image, e).map_or(0, |id| body(id));
            bones != 0 && super::read(bones, 8).filter(|v| v.len() == 8).is_some_and(|v| super::u64_at(&v, 0) != 0)
        };
        whole(a) && whole(b) && call(image + CLEAR_LOS, &[a[0], a[1], b[0], b[1], 1, 0])[0] & 0xff != 0
    }
}

/// The same, and none while that is not known.
///
/// # Safety
/// As `maker_tick`; he exists.
pub(crate) unsafe fn cop_now(image: usize, ped: Entity) -> Option<bool> {
    if image + IS_COP == 0 || image + PED_MIND == 0 {
        return None;
    }
    // SAFETY: by contract; as `is_cop`, with nothing kept.
    unsafe {
        let mind: extern "win64" fn(u32) -> usize = std::mem::transmute(image + PED_MIND);
        Some(ped_id(image, ped).is_some_and(|id| mind(id) != 0) && call(image + IS_COP, &ped)[0] & 0xff != 0)
    }
}

/// The speed limit of the road he is on, in m/s; -1 when it is not known.
///
/// # Safety
/// On a script thread.
pub(crate) unsafe fn road_limit(image: usize, him: Pos) -> f32 {
    /// On that road, not over or under it.
    const NODE_M: f32 = 25.0;
    if [NODE_ID, NODE_PLACE, NODE_LIMIT].iter().any(|&a| image + a == 0) {
        return -1.0;
    }
    // SAFETY: by contract; the natives' own out cells are ours.
    unsafe {
        let [xy, z] = [u64::from(him[0].to_bits()) | u64::from(him[1].to_bits()) << 32, u64::from(him[2].to_bits())];
        // (Written aligned.)
        #[repr(align(16))]
        struct Out([u64; 4]);
        let (mut heading, mut lanes, mut at) = (Out([0; 4]), Out([0; 4]), Out([0; 4]));
        let node = call(image + NODE_ID, &[xy, z, 1, heading.0.as_mut_ptr() as u64, lanes.0.as_mut_ptr() as u64, 1, bits(3.0), 0])[0] & 0xffff_ffff;
        if node == 0 || node == 0xffff_ffff {
            return -1.0;
        }
        call(image + NODE_PLACE, &[node, at.0.as_mut_ptr() as u64]);
        let road = unplace(&at.0);
        if dist(road, him) < NODE_M && (road[2] - him[2]).abs() < 5.0 { f32::from_bits(call(image + NODE_LIMIT, &[node, 0])[0] as u32) } else { -1.0 }
    }
}

/// Whether he is over it: by `over` m/s more than the road's own limit.
pub(crate) fn too_fast(speed: f32, limit: f32, over: f32) -> bool {
    (4.0..=60.0).contains(&limit) && speed > limit + over
}

/// Whether this one is a cop (not known now counts as one).
///
/// # Safety
/// On a script thread; he exists.
pub(crate) unsafe fn cop(image: usize, ped: Entity) -> bool {
    // SAFETY: by contract.
    unsafe { cop_now(image, ped) }.unwrap_or(image + IS_COP == 0)
}

/// Whether no cop sees him now, though he is wanted.
///
/// # Safety
/// On a script thread; `me` exists.
pub(crate) unsafe fn looks(image: usize, me: Entity, stars: i32) {
    // SAFETY: by contract.
    UNSEEN.store(stars > 0 && image + LOST_SIGHT != 0 && unsafe { call(image + LOST_SIGHT, &me) }[0] & 0xff != 0, Ordering::Relaxed);
}

#[test]
fn only_over_a_limit_that_is_known() {
    assert!(too_fast(25.0, 18.0, 4.5) && !too_fast(22.0, 18.0, 4.5) && !too_fast(50.0, -1.0, 4.5) && !too_fast(50.0, 0.0, 4.5));
}
