//! What a buyer and the player pass each other: the cash first, then the bag,
//! each a prop of the title's in the giver's right hand and then in the
//! taker's. The clips are the title's own (shopalley.rs plays them).
//!
//! The idea of showing the cash and the package, and the order of the two,
//! are from VICEHUSTLING by sylvester; the code here is our own.

use super::{call, mm3, place, Prop, PropState, FREEZE_ENTITY_POSITION, IS_MODEL_IN_CDIMAGE, NOT_CARRIABLE};
use crate::modaddr::Addr;

type Entity = [u64; 2];

/// ATTACH_ENTITY_TO_ENTITY (entity 2, entity 2, bone, offset 2, rotation 2 in
/// radians, four flags, rotation order); GET_ENTITY_BONE_INDEX_BY_NAME.
const ATTACH: Addr = Addr(0x3c0_5b90);
const BONE_INDEX: Addr = Addr(0x3c0_9b00);

/// Our props among the rooms' own, by their channel.
const CASH: u8 = 201;
const BAG: u8 = 202;

/// How far apart they stand, and how far to the right of where each looks the
/// other is, so that the two right hands meet.
pub(super) const APART: f32 = 1.26;
const ASIDE: f32 = 0.23;

const ROLL: &str = "prop_am_com_cash_roll_pocket_01a";
const ENVELOPE: &str = "prop_am_com_cash_envelope_pocket_01a";
const BAGGIE: &str = "prop_am_coke_bag_01a";
const PILLS: &str = "prop_am_pill_bag_medium_01a";
const PAPER: &str = "prop_am_paper_bag_01a";

/// The bag for so many whole units of a drug, and the cash for so many dollars.
pub(super) fn bag(counted: bool, n: u32) -> &'static str {
    match n {
        0..=27 if counted => PILLS,
        0..=27 => BAGGIE,
        _ => PAPER,
    }
}

pub(super) fn cash(pay: u32) -> &'static str {
    if pay >= 1_000 { ENVELOPE } else { ROLL }
}

/// Where a thing is held, in the hand's own axes, and how it is turned.
fn grip(model: u64) -> ([f32; 3], [f32; 3]) {
    let quarter = std::f32::consts::FRAC_PI_2;
    if model == mm3(PAPER) {
        ([0.03, 0.0, -0.01], [quarter * 2.0, 0.0, 0.0])
    } else if model == mm3(ENVELOPE) {
        ([0.05, 0.015, -0.035], [0.0; 3])
    } else {
        // Between finger and thumb.
        ([0.10, 0.06, -0.08], [quarter, quarter, 0.0])
    }
}

/// Where one looks who has the other at `v` (east, north): a unit vector.
pub(super) fn looks(v: [f32; 2]) -> [f32; 2] {
    let l = v[0].hypot(v[1]).max(0.01);
    let (x, y, (s, c)) = (v[0] / l, v[1] / l, ASIDE.sin_cos());
    [x * c - y * s, x * s + y * c]
}

/// Both things asked for, out of sight under the ground at `at`.
///
/// # Safety
/// As the rooms' `call`.
pub(super) unsafe fn ask(image: usize, props: &mut Vec<Prop>, at: [f32; 3], cash: &str, bag: &str, now: u64) {
    for what in [(CASH, cash), (BAG, bag)] {
        // SAFETY: by contract.
        unsafe { ask_one(image, props, at, what, now) };
    }
}

/// One thing, by its channel.
///
/// # Safety
/// As the rooms' `call`.
pub(super) unsafe fn ask_one(image: usize, props: &mut Vec<Prop>, at: [f32; 3], (channel, name): (u8, &str), now: u64) {
    if !props.iter().any(|p| p.channel == channel && p.until > now) {
        let model = mm3(name);
        // SAFETY: by contract.
        if unsafe { call(image + IS_MODEL_IN_CDIMAGE, &[model])[0] } & 0xff == 0 {
            tracing::warn!("hands: {name} is not in the game");
            return;
        }
        let mut p = Prop::new(model, [at[0], at[1], at[2] - 4.0 - f32::from(channel - CASH)], 0.0, true, None, u64::MAX, now);
        p.channel = channel;
        props.push(p);
    }
}

/// The cash (or else the bag) into the right hand of `who`.
///
/// # Safety
/// As the rooms' `call`; `who` is a ped that is there.
pub(super) unsafe fn give(image: usize, props: &[Prop], is_cash: bool, who: Entity, now: u64) {
    let channel = if is_cash { CASH } else { BAG };
    let what = if is_cash { "cash" } else { "bag" };
    // SAFETY: by contract.
    unsafe { holds(image, props, channel, what, who, now) };
}

/// The thing of `channel` into the right hand of `who`.
///
/// # Safety
/// As `give`.
pub(super) unsafe fn holds(image: usize, props: &[Prop], channel: u8, what: &str, who: Entity, now: u64) {
    let Some(p) = props.iter().find(|p| p.channel == channel && p.until > now && p.state == PropState::Made) else {
        tracing::info!("hands: the {what} is not there yet, they go on without it");
        return;
    };
    let e = p.entity;
    // SAFETY: by contract.
    unsafe {
        let bone = call(image + BONE_INDEX, &[who[0], who[1], u64::from(crate::shop::joaat(b"skel_r_hand"))])[0] as i32;
        if bone <= 0 {
            tracing::warn!("hands: no right hand for the {what}");
            return;
        }
        let (off, turn) = grip(p.model);
        let (off, turn) = (place(off), place(turn));
        call(image + NOT_CARRIABLE, &e);
        call(image + FREEZE_ENTITY_POSITION, &[e[0], e[1], 0]);
        // (No collision: it must not push either of them.)
        call(image + ATTACH, &[e[0], e[1], who[0], who[1], bone as u64, off[0], off[1], turn[0], turn[1], 0, 0, 0, 0, 2]);
    }
    tracing::info!("hands: the {what} is in a hand");
}

/// The things of these channels put away.
pub(super) fn drops(props: &mut [Prop], channels: &[u8], now: u64) {
    for p in props.iter_mut().filter(|p| channels.contains(&p.channel) && p.until > now) {
        p.until = now;
    }
}

/// The cash, the bag or both put away.
pub(super) fn away(props: &mut [Prop], cash: bool, bag: bool, now: u64) {
    for p in props.iter_mut().filter(|p| (cash && p.channel == CASH || bag && p.channel == BAG) && p.until > now) {
        p.until = now;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_has_the_other_a_little_to_the_right() {
        // The other is north: he looks a little to the west of it, so the
        // other is on his right; the other one, looking back, the same.
        let d = looks([0.0, 2.0]);
        assert!(d[0] < -0.2 && d[1] > 0.95);
        let e = looks([0.0, -2.0]);
        assert!((d[0] + e[0]).abs() < 1e-6 && (d[1] + e[1]).abs() < 1e-6);
    }

    #[test]
    fn small_deals_go_by_the_baggie() {
        assert_eq!((bag(false, 1), bag(true, 20), bag(false, 28)), (BAGGIE, PILLS, PAPER));
        assert_eq!((cash(20), cash(1_000)), (ROLL, ENVELOPE));
    }

    #[test]
    fn they_are_put_away_one_by_one() {
        let made = |channel| {
            let mut p = Prop::new(1, [0.0; 3], 0.0, true, None, u64::MAX, 0);
            p.channel = channel;
            p
        };
        let mut all = vec![made(CASH), made(BAG), made(0)];
        away(&mut all, true, false, 9);
        assert_eq!(all.iter().map(|p| p.until == 9).collect::<Vec<_>>(), [true, false, false]);
        away(&mut all, false, true, 10);
        assert_eq!(all.iter().map(|p| p.until).collect::<Vec<_>>(), [9, 10, u64::MAX]);
    }
}
