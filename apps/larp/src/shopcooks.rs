//! Cooks for hire at the three labs (the owner, 2027-01-01: "also you can hire
//! a cook for your business with a cut for each sale", "make sure you can hire
//! cooks for acid and meth labs"). One costs nothing to hire and can be let go
//! at any time. He makes a batch at a time from the supplies that are there,
//! stops when there are none or the lab is full, and has a share of every sale
//! of what he made; nothing of what Jason made himself. While he is there the
//! stove is his. What he does is counted with the empire's own clock
//! (shopempire.rs `produce`), so also while Jason is away or asleep; here are
//! his numbers and the man himself at his work.

use super::alley::{BLOCK_EVENTS, DEAD_OR_DYING, DELETE_PED, DOES_EXIST, GET_COORDS, KEEP_TASK, MISSION_ENTITY, SET_HEADING};
use super::hits::does;
use super::{GET_INTERIOR_FROM_ENTITY, IS_MODEL_IN_CDIMAGE, call, casita, dist, guards, lottest, mm3, people_within, police, ray, spawn_allowed, staff, unplace};
use crate::modaddr::Addr;
use crate::shopconfig::{self as cfg, K};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU8, Ordering};

type Entity = [u64; 2];

/// La Casita, the meth lab, the acid lab.
pub(crate) const PLACES: usize = 3;
/// For one batch: so many supplies, and what comes of it (tenths of a gram of
/// crack, grams of meth, sheets of acid).
pub(crate) const USES: [u32; PLACES] = [1, 4, 5];
pub(crate) const MAKES: [u32; PLACES] = [280, 40, 5];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum Doing {
    #[default]
    Nobody,
    /// Minutes till his next batch is done.
    Works(u32),
    Full,
    Dry,
    Shut,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Cook {
    pub(crate) hired: bool,
    /// Milliseconds he has been at this batch.
    pub(crate) at: u64,
    pub(crate) doing: Doing,
    /// He wrote that he is out of supplies.
    pub(crate) told: bool,
}

fn batch_ms() -> u64 {
    cfg::int(K::COOK_MINUTES).clamp(1, 1_000) as u64 * 60_000
}

/// Out of 100 of what he made.
pub(crate) fn cut() -> i64 {
    cfg::int(K::COOK_CUT).clamp(0, 90)
}

/// His share of `pay` for `n` of something of which he made `his`.
pub(crate) fn share(pay: i64, n: u32, his: u32) -> i64 {
    if n == 0 { 0 } else { pay * i64::from(his.min(n)) * cut() / (i64::from(n) * 100) }
}

impl Cook {
    /// So long went by (at `speed` percent: the lab's equipment), with supplies for `batches` more and room for `room`:
    /// how many he made.
    pub(crate) fn works(&mut self, ms: u64, batches: u32, room: u32, shut: bool, speed: u32) -> u32 {
        if !self.hired {
            *self = Cook::default();
            return 0;
        }
        let can = batches.min(room);
        let whole = (batch_ms() * 100 / u64::from(speed.max(1))).max(1);
        let mut made = 0;
        if !shut && can > 0 {
            self.at += ms;
            made = (self.at / whole).min(u64::from(can)) as u32;
            self.at = if made == can { 0 } else { self.at % whole };
        } else if !shut {
            self.at = 0;
        }
        self.doing = if shut {
            Doing::Shut
        } else if room <= made {
            Doing::Full
        } else if batches <= made {
            Doing::Dry
        } else {
            Doing::Works((whole - self.at).div_ceil(60_000) as u32)
        };
        if matches!(self.doing, Doing::Works(_)) {
            self.told = false;
        }
        made
    }

    /// What he has to write of it, once.
    pub(crate) fn news(&mut self, w: usize) -> Option<&'static str> {
        let text = match (self.doing, w) {
            (Doing::Dry, 0) => "no more supplies at the casita. i cant cook till you order some",
            (Doing::Dry, 1) => "meth lab ran out of pseudoephedrine. buy more and i keep going",
            (Doing::Dry, _) => "acid lab ran out of supplies. buy more and i keep going",
            (Doing::Full, 0) => "no room left at the casita. take some of this crack out of here",
            (Doing::Full, 1) => "no room left for more meth. move some of it",
            (Doing::Full, _) => "acid lab is full. come get some of these sheets",
            _ => return None,
        };
        (!std::mem::replace(&mut self.told, true)).then_some(text)
    }
}

/// What the man himself is to be seen at: 0 not there, 1 at work, 2 idle.
static SEEN: [AtomicU8; PLACES] = [const { AtomicU8::new(0) }; PLACES];

pub(crate) fn known(all: &[Cook; PLACES], his: [bool; PLACES]) {
    for (i, c) in all.iter().enumerate() {
        SEEN[i].store(if !c.hired || !his[i] { 0 } else if matches!(c.doing, Doing::Works(_)) { 1 } else { 2 }, Ordering::Relaxed);
    }
}

/// One is hired at `w`: the stove is his.
pub(crate) fn there(w: usize) -> bool {
    SEEN[w].load(Ordering::Relaxed) != 0
}

/// Where each works: the floor, and the way he faces (radians). As Jason stands
/// there when he cooks himself.
const POSTS: [[f32; 4]; PLACES] = [
    [-2867.75, -3352.02, 6.64, std::f32::consts::PI],
    [-3840.40, -4955.20, 2.36, 1.66],
    [-2950.66, -6365.53, 2.16, 4.739],
];
const MODELS: [&str; PLACES] = ["a_m_x_aa_criminalcity_casual_mixed_mid_00", "a_m_x_aa_trailerpark_mixed_mixed_low_00", "a_f_x_aa_criminalcity_mixed_mixed_mid_00"];
const INVINCIBLE: Addr = Addr(0x3c1_4370);
const MAKE_AT: f32 = 45.0;
const LEAVE_AT: f32 = 90.0;
const OFF_POST: f32 = 1.0;
const LOOK_MS: u64 = 5_000;

#[derive(Default)]
struct Man {
    making: Option<(usize, [u64; 4], u64)>,
    ped: Entity,
    made_at: u64,
    not_before: u64,
    /// He is at his work (or stands about): which of the ways, and when begun.
    works: bool,
    way: usize,
    since: u64,
    remade: bool,
}

struct Men {
    next: u64,
    generation: u64,
    men: [Man; PLACES],
}

static MEN: Mutex<Option<Men>> = Mutex::new(None);

pub(super) fn is_mod_actor(ped: Entity) -> bool {
    staff::protected_by(&MEN, |m| m.as_ref().is_some_and(|m| m.men.iter().any(|m| m.ped == ped)))
}

/// What he does there, the next if the game won't have one of them.
fn poses(works: bool) -> [u32; 4] {
    let stand = crate::shop::joaat(b"dps_stand");
    if works { [casita::COOKING[0], casita::COOKING[1], casita::COOKING[2], stand] } else { [does::SMOKE, does::ARMS_CROSSED, does::WAIT, stand] }
}

/// # Safety
/// On the rooms' maker thread, `me` the player's own ped.
pub(super) unsafe fn maker_tick(image: usize, maker: super::Maker, me: Entity, now: u64) {
    let Ok(mut g) = MEN.try_lock() else { return };
    let m = g.get_or_insert_with(|| Men { next: 0, generation: 0, men: Default::default() });
    if now < m.next {
        return;
    }
    m.next = now + 500;
    let generation = crate::modsave::generation();
    if m.generation != generation {
        // (After a load the old handles are nobody's.)
        *m = Men { next: now + 2_000, generation, men: Default::default() };
        return;
    }
    if m.men.iter().all(|x| x.ped == [0; 2] && x.making.is_none()) && !(0..PLACES).any(there) {
        return;
    }
    // SAFETY: by contract, throughout; only who was made here is changed.
    unsafe {
        let him = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
        let yes = |a: Addr, cells: &[u64]| call(image + a, cells)[0] & 0xff != 0;
        let delete = |e: Entity| {
            let mut h = e;
            call(image + MISSION_ENTITY, &[e[0], e[1], 1, 1]);
            call(image + DELETE_PED, &[h.as_mut_ptr() as u64]);
        };
        for (w, x) in m.men.iter_mut().enumerate() {
            let p = POSTS[w];
            let spot = [p[0], p[1], p[2]];
            let far = dist(him, spot);
            let wanted = there(w) && crate::modsave::ready() && !police::in_mission();
            let works = SEEN[w].load(Ordering::Relaxed) == 1;
            if let Some((task, pin, since)) = &mut x.making {
                let Some((e, status)) = lottest::poll(image, *task, pin, *since, now) else { continue };
                x.making = None;
                if e == [0; 2] {
                    tracing::warn!("cooks: {w} not made (status {status})");
                    x.not_before = now + 20_000;
                    continue;
                }
                (x.ped, x.made_at, x.since, x.way) = (e, now, 0, 0);
                for (native, v) in [(BLOCK_EVENTS, 1u64), (KEEP_TASK, 1), (INVINCIBLE, 1)] {
                    call(image + native, &[e[0], e[1], v]);
                }
                guards::stands_firm(image, e);
                let at = unplace(&call(image + GET_COORDS, &[e[0], e[1], 1]));
                tracing::info!("cooks: {w} is there at {at:.2?}, he at {him:.2?}");
            }
            if x.ped == [0; 2] {
                if !wanted || far > MAKE_AT || now < x.not_before || !spawn_allowed(image) {
                    continue;
                }
                let Some(z) = ray(image, [p[0], p[1], p[2] + 0.9], [p[0], p[1], p[2] - 0.6], 1).map(|h| h.1[2]).filter(|z| (z - p[2]).abs() < 0.4) else { continue };
                // (Jason may stand there himself; and never before his eyes.)
                if far < 2.0 || !guards::unseen(image, him, spot) || !people_within(image, [p[0], p[1], z + 1.0], 0.9).is_empty() {
                    continue;
                }
                let Some(model) = MODELS.iter().cycle().skip(w).take(PLACES).map(|n| mm3(n)).find(|&n| call(image + IS_MODEL_IN_CDIMAGE, &[n])[0] & 0xff != 0) else { continue };
                if let Some((task, pin)) = staff::ask(image, maker, model, [p[0], p[1], z, p[3].to_degrees().rem_euclid(360.0)]) {
                    x.making = Some((task, pin, now));
                }
                continue;
            }
            let e = x.ped;
            if !yes(DOES_EXIST, &e) {
                *x = Man { not_before: now + 5_000, ..Man::default() };
                continue;
            }
            let at = unplace(&call(image + GET_COORDS, &[e[0], e[1], 1]));
            let hidden = || guards::unseen(image, him, [at[0], at[1], at[2] - 1.0]);
            let off = (at[0] - p[0]).hypot(at[1] - p[1]) > OFF_POST || yes(DEAD_OR_DYING, &[e[0], e[1], 1]);
            // Let go, or out of the way of the story; pushed off his place.
            if far > LEAVE_AT || (!wanted || off) && hidden() {
                delete(e);
                *x = Man { remade: x.remade && far < LEAVE_AT, not_before: now + 1_000, ..Man::default() };
                continue;
            }
            // Made in the room but not of it, he would not be drawn there.
            if !x.remade && now > x.made_at + 1_500 && far < 4.0 {
                let room = |e: &Entity| call(image + GET_INTERIOR_FROM_ENTITY, e)[0] as u32;
                let (his, hers) = (room(&me), room(&e));
                x.remade = true;
                tracing::info!("cooks: {w} is in interior {hers:#x} (his {his:#x})");
                if his != 0 && hers != his {
                    delete(e);
                    *x = Man { remade: true, ..Man::default() };
                    continue;
                }
            }
            if x.since == 0 || x.works != works {
                if x.since != 0 {
                    casita::lets_go(image, e);
                }
                (x.works, x.way, x.since) = (works, 0, now);
            } else if x.way + 1 < poses(works).len() && now >= x.since + LOOK_MS && !yes(staff::USING_SCENARIO, &[e[0], e[1], 0]) {
                // (One that did not take is in the way of the next.)
                casita::lets_go(image, e);
                (x.way, x.since) = (x.way + 1, now);
            } else {
                continue;
            }
            call(image + SET_HEADING, &[e[0], e[1], u64::from(p[3].to_bits())]);
            call(image + staff::SCENARIO_IN_PLACE, &[e[0], e[1], u64::from(poses(works)[x.way]), 0, 1, 0, u64::from((-1.0f32).to_bits()), 0]);
            tracing::info!("cooks: {w} at work {works}, way {}", x.way);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn he_cooks_while_there_is_something_to_cook() {
        let ten = batch_ms();
        let mut c = Cook { hired: true, ..Cook::default() };
        assert_eq!((c.works(ten / 2, 3, 9, false, 100), c.doing), (0, Doing::Works(5)));
        assert_eq!((c.works(ten / 2, 3, 9, false, 100), c.at), (1, 0));
        // A night's sleep: as many as he had supplies for, and no more after.
        assert_eq!((c.works(ten * 50, 2, 9, false, 100), c.doing, c.at), (2, Doing::Dry, 0));
        assert_eq!((c.works(ten * 50, 0, 9, false, 100), c.doing), (0, Doing::Dry));
        assert_eq!((c.works(ten, 9, 1, false, 100), c.doing), (1, Doing::Full));
        // Shut by the police he keeps what he began.
        c.works(ten / 2, 3, 9, false, 100);
        assert_eq!((c.works(ten, 3, 9, true, 100), c.doing, c.at), (0, Doing::Shut, ten / 2));
        // (New equipment: faster.)
        let mut fast = Cook { hired: true, told: true, ..Cook::default() };
        assert_eq!((fast.works(ten, 9, 9, false, 200), fast.told), (2, false));
        assert!(fast.works(ten * 9, 1, 9, false, 200) == 1 && fast.news(1).is_some() && fast.news(1).is_none());
        let mut none = Cook::default();
        assert_eq!((none.works(ten * 9, 9, 9, false, 100), none.doing), (0, Doing::Nobody));
    }

    #[test]
    fn his_share_is_of_what_he_made() {
        assert_eq!([share(1_000, 10, 10), share(1_000, 10, 5), share(1_000, 10, 0), share(1_000, 0, 0)], [250, 125, 0, 0]);
    }
}
