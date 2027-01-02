//! The guards of La Casita ("add some body guards to la casitas door i just
//! got merked by the whole neighborhood", the owner, 2026-12-31), and Tyrone
//! beside them ("have tyrone help me out too he just stood there"). The guards
//! come with the house once it is his. Each stands where he stood to show it,
//! at an idle of his own, and is not pushed over. Whoever fights him or one of
//! them near the house is their business; police never are. Afterwards each
//! goes back to his place. A guard who died is replaced after a while, never
//! before his eyes; Tyrone goes to the hospital (shoptrap.rs).

use super::alley::{BLOCK_EVENTS, CLEAR_TASKS, COMBAT_PED, DEAD_OR_DYING, DELETE_PED, DOES_EXIST, GET_COORDS, KEEP_TASK, MISSION_ENTITY, SET_HEADING};
use super::hits::does;
use super::{GET_INTERIOR_FROM_ENTITY, IS_MODEL_IN_CDIMAGE, call, casita, dist, guards, lottest, mm3, people_within, place, police, ray, spawn_allowed, staff, trap, unplace};
use crate::modaddr::Addr;
use crate::modsave;
use std::sync::Mutex;

type Entity = [u64; 2];

struct Post {
    /// x, y, the ground, and the way he faces (radians, the game's heading).
    at: [f32; 4],
    idle: u32,
    /// In the house: made once its floor is there.
    indoors: bool,
}

/// (Number 2 was to be on his phone: that idle never took, and no other after
/// it, in every log up to dev388.)
const POSTS: [Post; 3] = [
    Post { at: [-2871.48, -3338.73, 6.48, 1.664], idle: does::ARMS_CROSSED, indoors: false },
    Post { at: [-2872.24, -3333.67, 6.49, 1.778], idle: does::SMOKE, indoors: false },
    Post { at: [-2862.54, -3336.67, 6.69, 2.309], idle: does::SMOKE, indoors: true },
];
/// Tyrone's place among them.
const TYRONE: usize = POSTS.len();
const MEN: usize = POSTS.len() + 1;
/// Guys from the block (the owner, 2026-12-31: "use hood peds not professional
/// security"): each post starts with its own, the others stand in.
const MODELS: [&str; 3] = ["g_m_m_san4san_00", "a_m_x_aa_criminalcitycrime_casual_mixed_mid_00", "a_m_x_aa_criminalcity_casual_mixed_mid_00"];
const HOME: [f32; 3] = [-2871.5, -3338.0, 7.4];
/// Health as a share of the model's own.
const GUARD_HEALTH: f32 = 5.0;
const TYRONE_HEALTH: f32 = 4.0;

const IN_COMBAT: Addr = Addr(0x3cd_46a0);
const GO_TO: Addr = Addr(0x44c_5ef0);
const SCENARIO_EXIT: Addr = Addr(0x446_2480);
const INVINCIBLE: Addr = Addr(0x3c1_4370);

const MAKE_AT: f32 = 80.0;
const LEAVE_AT: f32 = 130.0;
/// Fights so near the house are theirs.
const THEIRS: f32 = 55.0;
/// Not made nearer than this where he can be seen coming.
const UNSEEN: f32 = 45.0;
/// Nearer than this at the first look, he did not drive up; so long after it
/// they are made before his eyes, all at once ("one guard took a bit to spawn",
/// the owner, 2027-01-01).
const DROVE_UP: f32 = 65.0;
const ARRIVES_MS: u64 = 12_000;
const OFF_POST: f32 = 1.2;
const CALM_MS: u64 = 6_000;
const REPLACED_MS: u64 = 5 * 60_000;
/// So long on the way back, he is put there anew once nobody looks.
const LOST_MS: u64 = 45_000;
/// One who does not fight is told again after so long, and one who fights but
/// never fired only after this: told every few seconds he begins his aim anew
/// (`PUSH_MS` in shopguards.rs).
const DEAF_MS: u64 = 2_500;
const AGAIN_MS: u64 = 9_000;

#[derive(Default)]
struct Man {
    making: Option<(usize, [u64; 4], u64)>,
    ped: Entity,
    foe: Entity,
    told_at: u64,
    fired_at: u64,
    fired: u32,
    line_at: u64,
    /// The last trouble (0: none yet), and whether his gun is out.
    trouble_at: u64,
    armed: bool,
    /// On the way back since then, and told so last.
    back_at: u64,
    walks_at: u64,
    /// He stands at his idle: since when, how often that was looked at.
    stands_at: u64,
    looks: u32,
    not_before: u64,
    /// Made at that time; looked at once whether he is in the house.
    made_at: u64,
    remade: bool,
}

struct Doors {
    next: u64,
    generation: u64,
    thread: u32,
    near_since: Option<u64>,
    /// He was suddenly near (a jump, a load), not driven up.
    arrived: bool,
    men: [Man; MEN],
}

/// Tyrone's last moment in a fight.
static TYRONE_FOUGHT: Mutex<Option<std::time::Instant>> = Mutex::new(None);

/// Whether he is in a fight, or was a moment ago: he sells and talks after it.
pub(super) fn tyrone_busy() -> bool {
    TYRONE_FOUGHT.lock().unwrap_or_else(|e| e.into_inner()).is_some_and(|t| t.elapsed().as_millis() < u128::from(CALM_MS))
}

static DOORS: Mutex<Option<Doors>> = Mutex::new(None);

pub(super) fn is_mod_actor(ped: Entity) -> bool {
    staff::protected_by(&DOORS, |d| d.as_ref().is_some_and(|d| d.men.iter().any(|m| m.ped == ped)))
}

/// What a man does now.
#[derive(Debug, PartialEq)]
enum Does {
    Fights,
    Waits,
    WalksBack,
    Stands,
}

fn does_now(foe: bool, trouble_at: u64, off_post: f32, now: u64) -> Does {
    if foe {
        Does::Fights
    } else if trouble_at != 0 && now < trouble_at + CALM_MS {
        Does::Waits
    } else if off_post > OFF_POST {
        Does::WalksBack
    } else {
        Does::Stands
    }
}

/// Whether he is told (again) to fight.
fn told(same: bool, fighting: bool, told_at: u64, fired_at: u64, now: u64) -> bool {
    if told_at == 0 {
        return true;
    }
    match (same, fighting) {
        (_, false) => now >= told_at + DEAF_MS,
        (false, true) => now >= told_at + DEAF_MS,
        (true, true) => now >= told_at.max(fired_at) + AGAIN_MS,
    }
}

/// Whether the guards are all made at once, seen or not.
fn arrives(arrived: bool, near_since: Option<u64>, now: u64) -> bool {
    arrived && near_since.is_some_and(|t| now < t + ARRIVES_MS)
}

fn post_of(i: usize) -> [f32; 4] {
    if i < TYRONE {
        return POSTS[i].at;
    }
    let [x, y, z] = staff::tyrone();
    [x, y, z, staff::tyrone_faces().to_radians()]
}

fn off(at: [f32; 3], post: &[f32; 4]) -> f32 {
    (at[0] - post[0]).hypot(at[1] - post[1]).max((at[2] - post[2] - 1.0).abs() - 0.8)
}

/// Out of an idle at once: one in it does not take up a fight.
///
/// # Safety
/// As `call`; `e` is one of ours, there.
unsafe fn clear(image: usize, e: Entity) {
    // SAFETY: by contract.
    unsafe {
        if image + SCENARIO_EXIT != 0 {
            call(image + SCENARIO_EXIT, &e);
        }
        call(image + CLEAR_TASKS, &[e[0], e[1], 1, 0]);
    }
}

/// # Safety
/// As `clear`.
unsafe fn idles(image: usize, e: Entity, i: usize, pose: u32) {
    let faces = post_of(i)[3];
    // SAFETY: by contract.
    unsafe {
        call(image + SET_HEADING, &[e[0], e[1], u64::from(faces.to_bits())]);
        call(image + staff::SCENARIO_IN_PLACE, &[e[0], e[1], u64::from(pose), 0, 1, 0, u64::from((-1.0f32).to_bits()), 0]);
    }
}

fn idle_of(i: usize) -> u32 {
    POSTS.get(i).map_or(does::SMOKE, |p| p.idle)
}

fn name(i: usize) -> String {
    if i == TYRONE { "Raymond".into() } else { format!("number {}", i + 1) }
}

/// # Safety
/// On the rooms' maker thread, `me` the player's own ped.
pub(super) unsafe fn maker_tick(image: usize, maker: super::Maker, me: Entity, now: u64) {
    let Ok(mut g) = DOORS.try_lock() else { return };
    let d = g.get_or_insert_with(|| Doors { next: 0, generation: 0, thread: 0, near_since: None, arrived: false, men: Default::default() });
    if now < d.next {
        return;
    }
    d.next = now + 400;
    let generation = modsave::generation();
    if d.generation != generation {
        // (After a load the old handles are nobody's.)
        *d = Doors { next: now + 1_000, generation, thread: maker.thread, near_since: None, arrived: false, men: Default::default() };
        return;
    }
    let owned = trap::owned() && modsave::ready();
    if !owned && d.men.iter().all(|m| m.ped == [0; 2] && m.making.is_none()) {
        return;
    }
    // SAFETY: by contract, throughout; only who was made here, and Tyrone, is changed.
    unsafe {
        let him = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
        let far = dist(him, HOME);
        let yes = |a: Addr, cells: &[u64]| call(image + a, cells)[0] & 0xff != 0;
        let there = |e: Entity| e != [0; 2] && yes(DOES_EXIST, &e);
        let delete = |e: Entity| {
            let mut h = e;
            call(image + MISSION_ENTITY, &[e[0], e[1], 1, 1]);
            call(image + DELETE_PED, &[h.as_mut_ptr() as u64]);
        };
        // The making is seen to first, whatever goes on.
        for (i, m) in d.men.iter_mut().enumerate().take(TYRONE) {
            let Some((task, pin, since)) = &mut m.making else { continue };
            let Some((e, status)) = lottest::poll(image, *task, pin, *since, now) else { continue };
            m.making = None;
            if e == [0; 2] {
                tracing::warn!("la casita guards: {} not made (status {status})", name(i));
                m.not_before = now + 20_000;
                continue;
            }
            *m = Man { ped: e, made_at: now, stands_at: now, remade: m.remade, ..Man::default() };
            call(image + MISSION_ENTITY, &[e[0], e[1], 1, 1]);
            let health = guards::doorman(image, e, GUARD_HEALTH, false);
            guards::doorman_gun(image, e, false);
            call(image + BLOCK_EVENTS, &[e[0], e[1], 1]);
            call(image + KEEP_TASK, &[e[0], e[1], 1]);
            idles(image, e, i, idle_of(i));
            let at = unplace(&call(image + GET_COORDS, &[e[0], e[1], 1]));
            tracing::info!("la casita guards: {} stands at {at:.2?}, health {health}", name(i));
        }
        let story = police::in_mission();
        if !owned || far > LEAVE_AT || story {
            for m in d.men.iter_mut().take(TYRONE).filter(|m| m.making.is_none()) {
                if there(m.ped) {
                    delete(m.ped);
                }
                *m = Man { not_before: m.not_before, ..Man::default() };
            }
            if d.men[TYRONE].ped != [0; 2] {
                d.men[TYRONE] = Man::default();
            }
            d.near_since = None;
            return;
        }
        // Tyrone is the staff's: whoever he is now.
        let tyrone = staff::tyrone_ped().filter(|&e| there(e)).unwrap_or([0; 2]);
        if d.men[TYRONE].ped != tyrone {
            d.men[TYRONE] = Man { ped: tyrone, stands_at: now, ..Man::default() };
            if tyrone != [0; 2] {
                guards::make_ally(image, tyrone);
                // ("raymond is able to be knocked down when sprinting", the
                // owner, 2027-01-01: he stood firm only once he had fought.)
                guards::stands_firm(image, tyrone);
            }
        }
        let new_thread = std::mem::replace(&mut d.thread, maker.thread) != maker.thread;
        for (i, m) in d.men.iter_mut().enumerate().filter(|m| m.1.ped != [0; 2]) {
            let e = m.ped;
            let gone = !there(e);
            if !gone && !yes(DEAD_OR_DYING, &[e[0], e[1], 1]) {
                if new_thread && i < TYRONE {
                    call(image + MISSION_ENTITY, &[e[0], e[1], 1, 1]);
                }
                continue;
            }
            tracing::info!("la casita guards: {} is down (gone {gone}), fired {} times", name(i), m.fired);
            if i == TYRONE {
                staff::tyrone_goes(true);
                trap::hurt(guards::clock());
            }
            if !gone {
                guards::falls(image, e);
            }
            *m = Man { not_before: now + REPLACED_MS, ..Man::default() };
        }
        // One made at a time, but for an arrival.
        let at_once = arrives(d.arrived, d.near_since, now);
        if far < MAKE_AT && spawn_allowed(image) && (at_once || d.men.iter().all(|m| m.making.is_none())) {
            // (The ground shows a while after he comes near.)
            if d.near_since.is_none() {
                d.arrived = far < DROVE_UP;
            }
            let near = now > *d.near_since.get_or_insert(now) + if d.arrived { 1_000 } else { 2_000 };
            let wants: Vec<usize> = (0..TYRONE).filter(|&i| near && trap::guarded() && d.men[i].ped == [0; 2] && d.men[i].making.is_none() && now >= d.men[i].not_before && (!POSTS[i].indoors || casita::inside() || casita::floored())).collect();
            for i in wants {
                let p = POSTS[i].at;
                let spot = [p[0], p[1], p[2]];
                let Some(z) = ray(image, [p[0], p[1], p[2] + 0.9], [p[0], p[1], p[2] - 0.6], 1).map(|h| h.1[2]) else { continue };
                let hidden = at_once || dist(him, spot) > UNSEEN || guards::unseen(image, him, spot);
                if !hidden || off(him, &p) < 2.0 || !people_within(image, [p[0], p[1], z + 1.0], 0.9).is_empty() {
                    continue;
                }
                let Some(model) = MODELS.iter().cycle().skip(i).take(MODELS.len()).map(|m| mm3(m)).find(|&m| call(image + IS_MODEL_IN_CDIMAGE, &[m])[0] & 0xff != 0) else { break };
                if let Some((task, pin)) = staff::ask(image, maker, model, [p[0], p[1], z, p[3].to_degrees().rem_euclid(360.0)]) {
                    d.men[i].making = Some((task, pin, now));
                }
                if !at_once {
                    break;
                }
            }
        }
        let ours: Vec<Entity> = d.men.iter().map(|m| m.ped).filter(|p| *p != [0; 2]).collect();
        if ours.is_empty() {
            return;
        }
        // Who fights him or one of them, near the house.
        let fights = |a: Entity, b: Entity| yes(IN_COMBAT, &[a[0], a[1], b[0], b[1]]);
        let foes: Vec<(Entity, [f32; 3])> = people_within(image, HOME, THEIRS)
            .into_iter()
            .map(|(h, _, p)| (h, p))
            .filter(|(h, _)| *h != me && !ours.contains(h) && !yes(guards::IS_PLAYER, h) && fights(*h, [0; 2]))
            .filter(|(h, _)| !yes(DEAD_OR_DYING, &[h[0], h[1], 1]) && !guards::takes_his_side(image, *h, now) && !police::cop(image, *h))
            .filter(|(h, _)| fights(*h, me) || ours.iter().any(|o| fights(*h, *o)))
            .collect();
        for (i, m) in d.men.iter_mut().enumerate().filter(|m| m.1.ped != [0; 2]) {
            let e = m.ped;
            let post = post_of(i);
            let at = unplace(&call(image + GET_COORDS, &[e[0], e[1], 1]));
            let away = off(at, &post);
            let foe = guards::foe_of(m.foe, &foes, at);
            match does_now(foe.is_some(), m.trouble_at, away, now) {
                Does::Fights => {
                    let Some((foe, fp)) = foe else { continue };
                    m.trouble_at = now;
                    if i == TYRONE {
                        *TYRONE_FOUGHT.lock().unwrap_or_else(|e| e.into_inner()) = Some(std::time::Instant::now());
                    }
                    (m.stands_at, m.back_at, m.walks_at) = (0, 0, 0);
                    if !m.armed {
                        m.armed = true;
                        (m.told_at, m.line_at, m.fired) = (0, now + 5_000, 0);
                        clear(image, e);
                        if i == TYRONE {
                            call(image + INVINCIBLE, &[e[0], e[1], 0]);
                            // (His health is made up once: it is his own from then on.)
                            if !m.remade {
                                m.remade = true;
                                guards::doorman(image, e, TYRONE_HEALTH, true);
                            }
                        }
                        call(image + BLOCK_EVENTS, &[e[0], e[1], 0]);
                        guards::doorman_gun(image, e, true);
                        tracing::info!("la casita guards: {} takes it up, {} against them", name(i), foes.len());
                    }
                    let (fires, held, floored, health) = guards::how_he_does(image, e);
                    if fires {
                        (m.fired_at, m.fired) = (now, m.fired + 1);
                    }
                    let fighting = fights(e, [0; 2]);
                    if told(m.foe == foe, fighting, m.told_at, m.fired_at, now) {
                        guards::draws(image, e);
                        call(image + COMBAT_PED, &[e[0], e[1], foe[0], foe[1], 0, 0, u64::from(u32::MAX), 0]);
                        (m.foe, m.told_at) = (foe, now);
                    }
                    if now >= m.line_at {
                        m.line_at = now + 8_000;
                        tracing::info!("la casita guards: {}: fights {fighting}, seen firing {} times, held {held:08x}, on the ground {floored}, health {health}, {} against them, his {:.0} m off", name(i), m.fired, foes.len(), dist(fp, at));
                    }
                }
                Does::Waits => {}
                what => {
                    if m.armed {
                        m.armed = false;
                        m.foe = [0; 2];
                        call(image + BLOCK_EVENTS, &[e[0], e[1], 1]);
                        clear(image, e);
                        guards::doorman_gun(image, e, false);
                        // Shot down to 10 he stayed where he lay and never came
                        // back to his post (the owner's log of dev352).
                        let was = guards::mended(image, e);
                        if i == TYRONE {
                            call(image + INVINCIBLE, &[e[0], e[1], 1]);
                        }
                        tracing::info!("la casita guards: {} is calm again, {away:.1} m from his place, fired {} times, health was {was}", name(i), m.fired);
                    }
                    if what == Does::WalksBack {
                        m.stands_at = 0;
                        if m.back_at == 0 {
                            m.back_at = now;
                        }
                        let spot = [post[0], post[1], post[2]];
                        let hidden = |p: [f32; 3]| dist(him, p) > UNSEEN || guards::unseen(image, him, p);
                        if now > m.back_at + LOST_MS && hidden(at) && hidden(spot) {
                            tracing::info!("la casita guards: {} does not find back ({away:.1} m off): put there anew", name(i));
                            if i == TYRONE {
                                staff::tyrone_goes(false);
                            } else {
                                delete(e);
                            }
                            *m = Man::default();
                        } else if now >= m.walks_at {
                            m.walks_at = now + 8_000;
                            clear(image, e);
                            let q = place([spot[0], spot[1], spot[2] + 1.0]);
                            call(image + GO_TO, &[e[0], e[1], q[0], q[1], u64::from(1.0f32.to_bits()), 0, 0, 0, 0, 0]);
                        }
                        continue;
                    }
                    (m.back_at, m.walks_at) = (0, 0);
                    if m.stands_at == 0 {
                        (m.stands_at, m.looks) = (now, 0);
                        clear(image, e);
                        idles(image, e, i, idle_of(i));
                        continue;
                    }
                    // Made in the house but not of it: he would not be drawn there.
                    if i < TYRONE && POSTS[i].indoors && !m.remade && now > m.made_at + 3_000 && casita::inside() {
                        m.remade = true;
                        let room = |e: Entity| call(image + GET_INTERIOR_FROM_ENTITY, &e)[0] as u32;
                        let (his, hers) = (room(me), room(e));
                        tracing::info!("la casita guards: {} is in interior {hers:#x} (his {his:#x})", name(i));
                        if his != 0 && hers != his {
                            delete(e);
                            *m = Man { remade: true, ..Man::default() };
                            continue;
                        }
                    }
                    // His idle, looked at now and then: not taken or lost, it is
                    // begun again, then the plain stand.
                    // (Tyrone's first one is the staff's to see to.)
                    let look = 5_000 * u64::from(m.looks + 1);
                    if m.looks < 60 && now >= m.stands_at + look && !(i == TYRONE && m.trouble_at == 0) {
                        m.looks += 1;
                        if !yes(staff::USING_SCENARIO, &[e[0], e[1], 0]) {
                            let pose = if m.looks < 3 { idle_of(i) } else { crate::shop::joaat(b"dps_stand") };
                            clear(image, e);
                            idles(image, e, i, pose);
                            if m.looks < 7 {
                                tracing::info!("la casita guards: {} had no idle: {pose:08x}", name(i));
                            }
                        }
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
    fn he_fights_then_waits_then_walks_back_then_stands() {
        assert_eq!(does_now(true, 0, 0.0, 1), Does::Fights);
        assert_eq!(does_now(false, 10_000, 9.0, 12_000), Does::Waits);
        assert_eq!(does_now(false, 10_000, 9.0, 17_000), Does::WalksBack);
        assert_eq!((does_now(false, 10_000, 0.3, 17_000), does_now(false, 0, 0.3, 100)), (Does::Stands, Does::Stands));
    }

    #[test]
    fn they_are_there_at_once_only_after_an_arrival() {
        assert!(arrives(true, Some(1_000), 5_000) && !arrives(true, Some(1_000), 1_000 + ARRIVES_MS));
        assert!(!arrives(false, Some(1_000), 5_000) && !arrives(true, None, 5_000));
        assert!(DROVE_UP < MAKE_AT && DROVE_UP > UNSEEN);
    }

    #[test]
    fn he_is_left_to_aim() {
        assert!(told(false, false, 0, 0, 100));
        // On to the same one and fighting: nine seconds from the word or his last shot.
        assert!(!told(true, true, 1_000, 0, 9_000) && told(true, true, 1_000, 0, 10_000) && !told(true, true, 1_000, 5_000, 13_000));
        // Not fighting, or his man is gone: soon.
        assert!(told(true, false, 1_000, 0, 3_500) && told(false, true, 1_000, 0, 3_500) && !told(false, true, 1_000, 0, 3_000));
    }

    #[test]
    fn they_stand_apart_and_clear_of_the_door() {
        // (The panel of the front door, and where buyers stand.)
        let clear = [[-2870.14f32, -3336.44], [-2874.31, -3336.59], [-2874.11, -3337.68]];
        for p in &POSTS {
            assert!(clear.iter().all(|c| (p.at[0] - c[0]).hypot(p.at[1] - c[1]) > 1.5), "{:?}", p.at);
        }
        assert!(off([POSTS[0].at[0], POSTS[0].at[1], POSTS[0].at[2] + 1.0], &POSTS[0].at) < 0.1);
        assert!(trap::in_the_rooms([POSTS[2].at[0], POSTS[2].at[1], POSTS[2].at[2]]));
        assert!(!trap::in_the_rooms([POSTS[0].at[0], POSTS[0].at[1], POSTS[0].at[2]]));
    }
}
