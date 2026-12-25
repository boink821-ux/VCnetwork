//! The men who rob the acid lab (the owner's words, 2026-12-24): four with
//! guns, two before the Moonstone's front door and two in the shop. They are
//! there when he comes, fight once they see him, and are gone after. The rest
//! of it (when, the time he has, the police, what is lost) is shopempire.rs's.
//!
//! The script thread says when they are wanted (`rob`) and reads how they
//! stand (`stand`); the rooms' maker thread makes them and keeps them.

use super::alley::{ACCURACY, ALLY, BLOCK_EVENTS, CLEAR_TASKS, COMBAT_ATTR, COMBAT_PED, DEAD_OR_DYING, DELETE_PED, DOES_EXIST, DOWN, ENEMY, FLEE_ATTRIBUTES, GET_COORDS, GIVE_LOADOUT, HEALTH, IS_DEAD, IS_RAGDOLL, KEEP_TASK, LOADOUT, LOADOUT_STAGE, MISSION_ENTITY, REL_BETWEEN, SET_HEADING, SET_REL, WANDER, beaten, spent};
use super::{IS_MODEL_IN_CDIMAGE, TASK_UNPIN, call, mm3, ray, read, spawn_allowed, staff, u64_at, unplace};
use std::sync::Mutex;

type Entity = [u64; 2];

/// Where they stand (feet, heading in degrees), and how near he must be for
/// each to be made. All are places where the owner himself stood (his log of
/// 2026-12-24), a metre under what it read for him.
const POSTS: [([f32; 4], f32); 4] = [
    ([-2947.24, -6377.75, 2.13, 226.0], 110.0),
    ([-2938.83, -6370.16, 2.35, 250.0], 110.0),
    // In the shop: once its floor is there.
    ([-2951.88, -6372.91, 2.09, 200.0], 60.0),
    ([-2954.28, -6370.24, 2.09, 180.0], 60.0),
];
/// They see him from here.
const SEEN_M: f32 = 28.0;
/// Nobody is taken away while he could see it.
const GONE_M: f32 = 90.0;
const PEOPLE: [&str; 8] = [
    "a_m_x_aa_criminalcitycrime_casual_mixed_mid_00", "a_m_x_aa_criminalcity_casual_mixed_mid_00", "a_m_x_aa_criminalrural_casual_mixed_mid_00", "a_m_x_aa_tweaker_mixed_mixed_low_00",
    "a_m_x_aa_trailerparkcity_mixed_mixed_low_00", "a_m_x_aa_trailerpark_mixed_mixed_low_00", "a_m_x_aa_junkie_mixed_mixed_low_00", "a_m_x_aa_swampfolk_casual_mixed_low_00",
];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Man {
    /// Not made yet (tries so far).
    #[default]
    Due,
    Asked { task: usize, holder: [u64; 4], since: u64 },
    There { ped: Entity, told: u64, whole: i32, limp: Option<u64> },
    /// Down; the body is taken away later.
    Beaten(Entity),
    /// Let go.
    Leaves(Entity),
    /// Could not be made.
    Never,
}

struct Crew {
    wanted: bool,
    fights: bool,
    men: [Man; POSTS.len()],
    tries: [u8; POSTS.len()],
    /// Since when he is near enough for each.
    near: [Option<u64>; POSTS.len()],
    seed: u64,
    generation: u64,
}

static CREW: Mutex<Crew> = Mutex::new(Crew { wanted: false, fights: false, men: [Man::Due; POSTS.len()], tries: [0; POSTS.len()], near: [None; POSTS.len()], seed: 0, generation: 0 });

fn crew() -> std::sync::MutexGuard<'static, Crew> {
    CREW.lock().unwrap_or_else(|e| e.into_inner())
}

/// How they stand: whether the fight is on, how many are still up (those not
/// made yet with them), and how many were ever there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Stand {
    pub(crate) fights: bool,
    pub(crate) up: usize,
    pub(crate) came: usize,
}

fn stand_of(c: &Crew) -> Stand {
    Stand {
        fights: c.fights,
        up: c.men.iter().filter(|m| matches!(m, Man::Due | Man::Asked { .. } | Man::There { .. })).count(),
        came: c.men.iter().filter(|m| matches!(m, Man::There { .. } | Man::Beaten(_))).count(),
    }
}

pub(crate) fn stand() -> Stand {
    stand_of(&crew())
}

/// They are to be there, or to go.
pub(crate) fn rob(on: bool, seed: u64) {
    let mut c = crew();
    if on {
        // (Those of the last time are taken away.)
        c.men = c.men.map(|m| match m {
            Man::There { ped, .. } | Man::Beaten(ped) | Man::Leaves(ped) => {
                LEFT.lock().unwrap_or_else(|e| e.into_inner()).push(ped);
                Man::Due
            }
            _ => Man::Due,
        });
        (c.tries, c.near, c.fights, c.seed) = ([0; POSTS.len()], [None; POSTS.len()], false, seed);
    }
    c.wanted = on;
}

/// Bodies of an earlier time, to be taken away.
static LEFT: Mutex<Vec<Entity>> = Mutex::new(Vec::new());

/// He is at the lab: they fight, whether they saw him or not.
pub(crate) fn fight() {
    crew().fights = true;
}

pub(crate) fn is_mod_actor(ped: Entity) -> bool {
    CREW.try_lock().map_or(true, |c| c.men.iter().any(|m| matches!(m, Man::There { ped: p, .. } | Man::Beaten(p) | Man::Leaves(p) if *p == ped)))
}

/// # Safety
/// On the rooms' maker thread.
pub(super) unsafe fn maker_tick(image: usize, maker: super::Maker, me: Entity, now: u64) {
    let Ok(mut g) = CREW.try_lock() else { return };
    let c = &mut *g;
    let generation = crate::modsave::generation();
    if c.generation != generation {
        // (After a load the old handles are nobody's.)
        c.generation = generation;
        (c.wanted, c.fights) = (false, false);
        c.men = [Man::Due; POSTS.len()];
        LEFT.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }
    // SAFETY: by contract, throughout.
    unsafe {
        let there = |e: Entity| e != [0; 2] && call(image + DOES_EXIST, &e)[0] & 0xff != 0;
        let away = |e: Entity| {
            let mut h = e;
            call(image + MISSION_ENTITY, &[e[0], e[1], 1, 1]);
            call(image + DELETE_PED, &[h.as_mut_ptr() as u64]);
        };
        if let Ok(mut left) = LEFT.try_lock() {
            for e in left.drain(..) {
                if there(e) {
                    away(e);
                }
            }
        }
        if !c.wanted && c.men.iter().all(|m| matches!(m, Man::Due | Man::Never)) {
            return;
        }
        let pos = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
        let far = |p: [f32; 3]| (p[0] - pos[0]).hypot(p[1] - pos[1]);
        let asking = c.men.iter().any(|m| matches!(m, Man::Asked { .. }));
        for i in 0..POSTS.len() {
            let (post, make) = POSTS[i];
            match c.men[i] {
                Man::Never => {}
                Man::Due => {
                    if !c.wanted || asking || c.men.iter().any(|m| matches!(m, Man::Asked { .. })) || far([post[0], post[1], post[2]]) > make {
                        continue;
                    }
                    let since = *c.near[i].get_or_insert(now);
                    if !spawn_allowed(image) {
                        continue;
                    }
                    // His floor first: nobody falls through the world.
                    let floor = ray(image, [post[0], post[1], post[2] + 1.2], [post[0], post[1], post[2] - 1.0], 1).map(|h| h.1[2]);
                    let Some(z) = floor.filter(|z| (z - post[2]).abs() < 0.6) else {
                        if now > since + 25_000 {
                            tracing::warn!("robbers: no floor for man {} ({floor:?}): he does not come", i + 1);
                            c.men[i] = Man::Never;
                        }
                        continue;
                    };
                    let first = c.seed as usize % PEOPLE.len() + i * 3 + usize::from(c.tries[i]);
                    let model = (0..PEOPLE.len()).map(|k| mm3(PEOPLE[(first + k) % PEOPLE.len()])).find(|&m| call(image + IS_MODEL_IN_CDIMAGE, &[m])[0] & 0xff != 0);
                    match model.and_then(|m| staff::ask(image, maker, m, [post[0], post[1], z, post[3]])) {
                        Some((task, holder)) => c.men[i] = Man::Asked { task, holder, since: now },
                        None => {
                            c.tries[i] += 1;
                            if c.tries[i] > 40 {
                                tracing::warn!("robbers: man {} could not be asked for", i + 1);
                                c.men[i] = Man::Never;
                            }
                        }
                    }
                }
                Man::Asked { task, holder, since } => {
                    let Some(b) = read(task, 0x40) else { continue };
                    let status = b.get(0x12).copied().unwrap_or(0);
                    if !(5..=7).contains(&status) && now < since + 30_000 {
                        continue;
                    }
                    let e = [u64_at(&b, 0x28), u64_at(&b, 0x30)];
                    let unpin: extern "win64" fn(*mut u64) = std::mem::transmute(image + TASK_UNPIN);
                    let mut h = holder;
                    unpin(h.as_mut_ptr());
                    if !there(e) {
                        c.tries[i] += 1;
                        tracing::warn!("robbers: man {} was not made (status {status}, try {})", i + 1, c.tries[i]);
                        c.men[i] = if c.tries[i] > 4 { Man::Never } else { Man::Due };
                        continue;
                    }
                    call(image + MISSION_ENTITY, &[e[0], e[1], 1, 1]);
                    call(image + SET_HEADING, &[e[0], e[1], u64::from(post[3].to_radians().to_bits())]);
                    call(image + BLOCK_EVENTS, &[e[0], e[1], 1]);
                    call(image + KEEP_TASK, &[e[0], e[1], 1]);
                    call(image + FLEE_ATTRIBUTES, &[e[0], e[1], 0, 0]);
                    call(image + GIVE_LOADOUT, &[e[0], e[1], LOADOUT, LOADOUT_STAGE]);
                    call(image + staff::SCENARIO_IN_PLACE, &[e[0], e[1], u64::from(crate::shop::joaat(b"dps_stand")), 0, 1, 0, u64::from((-1.0f32).to_bits()), 0]);
                    let at = unplace(&call(image + GET_COORDS, &[e[0], e[1], 1]));
                    tracing::info!("robbers: man {} stands at {at:.2?} (asked {post:.2?}), {:.0} m from him", i + 1, far(at));
                    c.men[i] = Man::There { ped: e, told: 0, whole: 1, limp: None };
                }
                Man::There { ped: e, told, whole, limp } => {
                    if !there(e) {
                        tracing::info!("robbers: man {} is not there any more", i + 1);
                        // (The title took him: he is not made again in a fight.)
                        c.men[i] = if c.fights { Man::Never } else { Man::Due };
                        continue;
                    }
                    let at = unplace(&call(image + GET_COORDS, &[e[0], e[1], 1]));
                    if !c.wanted {
                        call(image + BLOCK_EVENTS, &[e[0], e[1], 0]);
                        call(image + CLEAR_TASKS, &[e[0], e[1], 1, 0]);
                        call(image + WANDER, &[e[0], e[1], u64::from(10.0f32.to_bits()), 10]);
                        c.men[i] = Man::Leaves(e);
                        continue;
                    }
                    let dead = call(image + DEAD_OR_DYING, &[e[0], e[1], 1])[0] & 0xff != 0 || call(image + IS_DEAD, &[e[0], e[1], 0])[0] & 0xff != 0;
                    // (Down so long, not for a moment: three with all their health read so at once, 2026-12-24.)
                    let down = image + DOWN != 0 && call(image + DOWN, &[e[0], e[1]])[0] & 0xff != 0;
                    let health = call(image + HEALTH, &[e[0], e[1]])[0] as i32;
                    let whole = whole.max(health);
                    let is_limp = call(image + IS_RAGDOLL, &[e[0], e[1]])[0] & 0xff != 0 || spent(health, whole) || down;
                    let limp = is_limp.then(|| limp.unwrap_or(now));
                    if !c.fights && (far(at) < SEEN_M || dead || down || health < whole) {
                        tracing::info!("robbers: they saw him, {:.0} m from man {}", far(at), i + 1);
                        c.fights = true;
                    }
                    if beaten(dead, false, health, limp.map_or(0, |t| now.saturating_sub(t))) {
                        tracing::info!("robbers: man {} is taken down (dead {dead}, down {down}, health {health} of {whole})", i + 1);
                        c.men[i] = Man::Beaten(e);
                        continue;
                    }
                    let mut told = told;
                    if c.fights && (told == 0 || now >= told + 6_000) {
                        if told == 0 {
                            call(image + CLEAR_TASKS, &[e[0], e[1], 1, 0]);
                            call(image + SET_REL, &[e[0], e[1], ENEMY]);
                            call(image + REL_BETWEEN, &[5, ENEMY, ALLY]);
                            // (Always fights, does not flee.)
                            for (what, on) in [(7u64, 1u64), (43, 1), (6, 1), (61, 1)] {
                                call(image + COMBAT_ATTR, &[e[0], e[1], what, on]);
                            }
                            call(image + ACCURACY, &[e[0], e[1], 18]);
                        }
                        call(image + COMBAT_PED, &[e[0], e[1], me[0], me[1], 0, 0, u64::from(u32::MAX), 0]);
                        told = now;
                    }
                    c.men[i] = Man::There { ped: e, told, whole, limp };
                }
                Man::Beaten(e) | Man::Leaves(e) => {
                    if !there(e) {
                        c.men[i] = Man::Never;
                    } else if !c.wanted && far(unplace(&call(image + GET_COORDS, &[e[0], e[1], 1]))) > GONE_M {
                        away(e);
                        c.men[i] = Man::Never;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_robbers_are_counted_till_the_last_is_down() {
        let up = |ped| Man::There { ped, told: 0, whole: 1, limp: None };
        let mut c = Crew { wanted: true, fights: true, men: [up([1, 1]), Man::Due, Man::Never, Man::Beaten([2, 2])], tries: [0; 4], near: [None; 4], seed: 0, generation: 0 };
        assert_eq!(stand_of(&c), Stand { fights: true, up: 2, came: 2 });
        c.men[0] = Man::Beaten([1, 1]);
        c.men[1] = Man::Never;
        assert_eq!(stand_of(&c).up, 0);
    }

    #[test]
    fn two_stand_outside_and_two_in_the_shop() {
        // The front wall runs through the two doors (their hinges, off his log).
        let inside = |p: [f32; 4]| (p[0] + 2949.26) * -0.643 + (p[1] + 6373.72) * 0.766 > 0.0;
        assert_eq!(POSTS.map(|p| inside(p.0)), [false, false, true, true]);
    }
}
