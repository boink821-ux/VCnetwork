//! Lucia, after enough mean texts (shopchat.rs): she comes unseen, armed, and
//! goes for him. She can be killed or lost, and is angry again later.
//!
//! She is always a person made here, of the model alone. The story's own
//! Lucia is never looked for, changed or fought: none is made while anybody
//! of her model is about, while he plays as her, or while a mission runs, and
//! only the handle made here is ever acted on.

use super::{call, dist, guards, lottest, mm3, people_within, spawn_allowed, staff, unplace, IS_MODEL_IN_CDIMAGE};
use crate::modaddr::Addr;
use larp_hle::settings::shop as menu;
use std::sync::Mutex;

type Entity = [u64; 2];

const DOES_EXIST: Addr = Addr(0x3c0_7510);
const GET_COORDS: Addr = Addr(0x3c0_9d00);
const GET_MODEL: Addr = Addr(0x3c0_a460);
const GET_MAX_HEALTH: Addr = Addr(0x3c0_a3e0);
const SET_HEALTH: Addr = Addr(0x3c1_3be0);
const SET_MAX_HEALTH: Addr = Addr(0x3c1_4790);
const MISSION_ENTITY: Addr = Addr(0x3c1_2f00);
const DELETE_PED: Addr = Addr(0x4bc_9280);
const DEAD_OR_DYING: Addr = Addr(0x4bd_0030);
const SET_REL: Addr = Addr(0x4bd_a5d0);
const REL_BETWEEN: Addr = Addr(0x4bd_b410);
const FLEE_ATTRIBUTES: Addr = Addr(0x4bd_8d60);
const COMBAT_ATTR: Addr = Addr(0x3cd_7a40);
const ACCURACY: Addr = Addr(0x4bd_78e0);
const GIVE_LOADOUT: Addr = Addr(0x4a8_7ea0);
const INFINITE_AMMO: Addr = Addr(0x4a9_0bd0);
const COMBAT_PED: Addr = Addr(0x44c_4990);
const IN_COMBAT: Addr = Addr(0x3cd_46a0);
/// joaat rel_player_enemy, rel_player_ally, lo_mission_default_pistol, loadout.
const ENEMY: u64 = 0x4bad_542c;
const ALLY: u64 = 0xa448_ef1c;
const PISTOL: u64 = 0x8db3_5c42;
const STAGE: u64 = 0x0665_32dd;

/// Her model as the game has it; the other is what its own code calls her.
/// (2026-12-23: "player_lucia" alone was asked for, and is no ped model.)
const MODELS: [&str; 2] = ["player_story000_00", "player_lucia"];
/// joaat player_lucia: whose stored outfit the copy is given (only read).
const HER: u64 = 0xd058_819f;
/// _GET_PERSCHAR_OUTFIT (person) -> outfit; _GET_HANDLE_OF_PERSCHAR_OUTFIT
/// (person, outfit) -> collection, the game's own, never released here;
/// _FORCE_APPLY_OUTFIT_FROM_COLLECTION_TO_PED (collection, pair, ped 2, flags).
const HER_OUTFIT: Addr = Addr(0x4bc_dfe0);
const OUTFIT_HANDLE: Addr = Addr(0x3e8_5a00);
const DRESS: Addr = Addr(0x3e8_4630);
/// Given this long to be dressed, out of his sight.
const DRESSING: u64 = 6_000;
/// Somebody of her model this near is the story's: none is made.
const STORY: f32 = 400.0;
const LOST: f32 = 220.0;
const GIVES_UP: u64 = 5 * 60_000;
/// Bodies refused for want of clothes before she stays home.
const TRIES: u8 = 6;

enum Now {
    Away,
    Asked { task: usize, pin: [u64; 4], since: u64 },
    /// Made, out of sight, and being dressed.
    Dressing { ped: Entity, since: u64, next: u64 },
    Here { ped: Entity, since: u64, told: u64, close: bool },
}

struct State {
    now: Now,
    tries: u8,
    look: u64,
    /// Why she is not here yet, as last told in the log.
    why: &'static str,
}

static STATE: Mutex<State> = Mutex::new(State { now: Now::Away, tries: 0, look: 0, why: "" });

pub(super) fn is_mod_actor(ped: Entity) -> bool {
    STATE.try_lock().map_or(true, |s| matches!(s.now, Now::Here { ped: p, .. } | Now::Dressing { ped: p, .. } if p == ped))
}

/// `ok`: he is about, on foot ground of the world, and no mission runs.
///
/// # Safety
/// On the rooms' maker thread.
pub(super) unsafe fn step(image: usize, maker: super::Maker, me: Entity, pos: [f32; 3], ok: bool, now: u64) {
    let Ok(mut g) = STATE.try_lock() else { return };
    let s = &mut *g;
    // SAFETY: by contract.
    guards::EPOCH.store(unsafe { crate::shopclock::epoch(image) }, std::sync::atomic::Ordering::Relaxed);
    // SAFETY: by contract, throughout; deletes only what was made here.
    unsafe {
        let there = |e: Entity| e != [0; 2] && call(image + DOES_EXIST, &e)[0] & 0xff != 0;
        let delete = |e: Entity| {
            let mut h = e;
            call(image + MISSION_ENTITY, &[e[0], e[1], 1, 1]);
            call(image + DELETE_PED, &[h.as_mut_ptr() as u64]);
        };
        match &mut s.now {
            Now::Away => {
                if now < s.look || !guards::rage_due() {
                    return;
                }
                s.look = now + 1_000;
                let hers = MODELS.map(mm3);
                let his = call(image + GET_MODEL, &me)[0];
                let model = hers.into_iter().find(|&m| call(image + IS_MODEL_IN_CDIMAGE, &[m])[0] & 0xff != 0);
                let mut at = None;
                let why = if !ok {
                    "he is in a mission, a home or a load"
                } else if hers.contains(&his) {
                    "he plays as her"
                } else if model.is_none() {
                    "no model of her in the game"
                } else if !spawn_allowed(image) {
                    "too many people already"
                } else if people_within(image, pos, STORY).iter().any(|p| hers.contains(&p.1)) {
                    "the story's own is near"
                } else {
                    at = guards::out_of_sight(image, pos, 1);
                    if at.is_some() { "" } else { "nowhere out of his sight" }
                };
                if why != s.why {
                    s.why = why;
                    tracing::info!("lucia: {}", if why.is_empty() { "on her way" } else { why });
                }
                let (Some(model), Some(at)) = (model, at) else { return };
                let facing = (-(pos[0] - at[0])).atan2(pos[1] - at[1]).to_degrees().rem_euclid(360.0);
                let Some((task, pin)) = staff::ask(image, maker, model, [at[0], at[1], at[2], facing]) else { return };
                tracing::info!("lucia: asked at {at:.1?}, {:.0} m off", dist(at, pos));
                s.now = Now::Asked { task, pin, since: now };
            }
            Now::Asked { task, pin, since } => {
                let Some((e, status)) = lottest::poll(image, *task, pin, *since, now) else { return };
                s.now = Now::Away;
                if e == [0; 2] {
                    tracing::warn!("lucia: not made (status {status})");
                    s.look = now + 20_000;
                    return;
                }
                tracing::info!("lucia: made");
                call(image + MISSION_ENTITY, &[e[0], e[1], 1, 1]);
                s.now = Now::Dressing { ped: e, since: now, next: now };
            }
            Now::Dressing { ped, since, next } => {
                let e = *ped;
                if !there(e) {
                    s.now = Now::Away;
                    return;
                }
                if now < *next {
                    return;
                }
                *next = now + 500;
                let (outfit, dressed) = crate::shophome::wardrobe::outfit_of(image, e);
                if ok && dressed != Some(true) && now < *since + DRESSING {
                    let whole = [HER_OUTFIT, OUTFIT_HANDLE, DRESS].iter().all(|a| image + *a != 0);
                    let worn = if whole { call(image + HER_OUTFIT, &[HER])[0] as u32 } else { 0 };
                    let kept = if worn != 0 { call(image + OUTFIT_HANDLE, &[HER, u64::from(worn)])[0] as u32 } else { u32::MAX };
                    let put = kept as u16 != u16::MAX && call(image + DRESS, &[u64::from(kept), 0, e[0], e[1], 0])[0] & 0xff != 0;
                    tracing::info!("lucia: outfit {outfit:08x}, dressed {dressed:?}; given {worn:08x} (collection {kept:08x}): {put}");
                    return;
                }
                tracing::info!("lucia: outfit {outfit:08x}, dressed {dressed:?} after {} ms", now - *since);
                s.now = Now::Away;
                if dressed == Some(false) || !ok {
                    delete(e);
                    s.tries += 1;
                    if s.tries >= TRIES {
                        // She has nothing to wear in this game's list.
                        tracing::warn!("lucia: never dressed: she stays home");
                        s.tries = 0;
                        guards::rage_over(guards::Rage::Gone);
                    }
                    return;
                }
                s.tries = 0;
                call(image + SET_REL, &[e[0], e[1], ENEMY]);
                call(image + REL_BETWEEN, &[5, ENEMY, ALLY]);
                call(image + FLEE_ATTRIBUTES, &[e[0], e[1], 0, 0]);
                // (Always fights, does not flee, uses cover, draws her best.)
                for (what, on) in [(7u64, 1u64), (43, 1), (8, 0), (102, 1), (6, 1)] {
                    call(image + COMBAT_ATTR, &[e[0], e[1], what, on]);
                }
                call(image + ACCURACY, &[e[0], e[1], 35]);
                let most = (call(image + GET_MAX_HEALTH, &[e[0], e[1], 0])[0] as i32).clamp(100, 5_000) as u64 * 2;
                call(image + SET_MAX_HEALTH, &[e[0], e[1], most]);
                call(image + SET_HEALTH, &[e[0], e[1], most, 0, 0, 0, 0]);
                call(image + GIVE_LOADOUT, &[e[0], e[1], PISTOL, STAGE]);
                if image + INFINITE_AMMO != 0 {
                    call(image + INFINITE_AMMO, &[e[0], e[1], 1]);
                }
                s.now = Now::Here { ped: e, since: now, told: 0, close: false };
            }
            Now::Here { ped, since, told, close } => {
                let e = *ped;
                let gone = !there(e);
                if gone || call(image + DEAD_OR_DYING, &[e[0], e[1], 1])[0] & 0xff != 0 {
                    tracing::info!("lucia: down (gone {gone})");
                    if !gone {
                        guards::let_go(image, e);
                    }
                    s.now = Now::Away;
                    menu::status("Lucia is on her way to the hospital. She will remember this.");
                    guards::rage_over(guards::Rage::Beaten);
                    return;
                }
                if !ok {
                    // (A mission, a home, a load, or he is down.)
                    tracing::info!("lucia: taken away");
                    delete(e);
                    s.now = Now::Away;
                    guards::rage_over(guards::Rage::Gone);
                    return;
                }
                let at = unplace(&call(image + GET_COORDS, &[e[0], e[1], 1]));
                let d = dist(at, pos);
                if d > LOST || now > *since + GIVES_UP {
                    tracing::info!("lucia: lost ({d:.0} m)");
                    guards::let_go(image, e);
                    s.now = Now::Away;
                    guards::rage_over(guards::Rage::Gone);
                    return;
                }
                if !*close && d < 25.0 {
                    *close = true;
                    menu::status("Lucia found you.");
                }
                if now >= *told + 4_000 {
                    *told = now;
                    // (Her gun lands a moment after it is given.)
                    if image + INFINITE_AMMO != 0 {
                        call(image + INFINITE_AMMO, &[e[0], e[1], 1]);
                    }
                    if call(image + IN_COMBAT, &[e[0], e[1], me[0], me[1]])[0] & 0xff == 0 {
                        call(image + COMBAT_PED, &[e[0], e[1], me[0], me[1], 0, 0, u64::from(u32::MAX), 0]);
                    }
                }
            }
        }
    }
}
