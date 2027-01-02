//! Clothing owned by the active protagonist, through paid home wardrobes.
//! No extra save data. The deed and fixture already belong to the current save,
//! and the game owns both the clothing and its equipped state.

use super::{Addr, INVENTORY_ID_FROM_PED, IS_PED_ON_FOOT, NOTICE, PROMPT_AT, Source, call};
use crate::shop::{Item, children};
use crate::shopentry::BELVILLE;
use crate::shopprompt;
use larp_hle::settings::shop as controls;
use std::sync::{LazyLock, Mutex};

pub(super) const CHARACTER: Addr = Addr(0x450_0a90);
#[path = "shoplook.rs"]
mod visual;

pub(super) fn reset() {
    super::closet::reset();
}

// The model origin is the back edge. Only offer the prompt on the
// clothes side of the wardrobe, within the current home's floor.
/// Homes with a wardrobe of their own, nothing to buy: the floor where he
/// stands, the way the room is (as a wardrobe's heading) and its door.
/// The trailer's: the cabinet door on the south wall that the door survey of
/// 2026-12-21 found at (-2680.15 -6053.14 4.37).
const CLOSETS: [(u32, [f32; 3], f32, [f32; 3]); 10] = [
    // The map homes: where the owner stood in each, a clear floor. Waning
    // Sands: where the owner wants it, facing the closet (18:40 UTC).
    (crate::shopentry::RAUL_BOAT, [1306.97, -55.65, 1.29], 0.0, [1306.97, -55.65, 2.44]),
    (crate::shopentry::WANING_SANDS, [-9.59, 3510.94, 2.71], 170.0, [-9.68, 3510.45, 3.86]),
    (crate::shopentry::SALTON, [-1352.81, -733.92, 2.77], 0.0, [-1352.81, -733.92, 3.92]),
    (crate::shopentry::SOUTHSIDE, [-1873.69, -2070.84, 4.85], 0.0, [-1873.69, -2070.84, 6.00]),
    (crate::shopentry::KELLY_COUNTY, [-5120.60, 4262.21, 15.25], 0.0, [-5120.60, 4262.21, 16.40]),
    (crate::shopentry::LUMMOX_COUNTY, [-1957.13, 7043.07, 43.82], 0.0, [-1957.13, 7043.07, 44.97]),
    (crate::shopentry::SOUTH_KEYS_TRAILER, [-2887.00, -6526.96, 3.05], 0.0, [-2887.00, -6526.96, 4.20]),
    (crate::shopentry::NORTH_TRAILER, [-1419.04, 7148.41, 31.94], 0.0, [-1419.04, 7148.41, 33.09]),
    (crate::shopentry::NORTHWEST_TRAILER, [-4552.07, 7517.47, 3.66], 0.0, [-4552.07, 7517.47, 4.81]),
    (crate::shopentry::KEYS_TRAILER, [-2680.20, -6052.35, 3.06], 150.0, [-2680.15, -6053.00, 4.20]),
];

/// Where a home's wardrobe is, its own or one the mod put there.
pub(crate) fn place_of(home: u32) -> Option<[f32; 3]> {
    CLOSETS.iter().find(|c| c.0 == home).map(|c| c.1).or_else(|| crate::shoprooms::wardrobe_at(home).map(|w| w.0))
}

/// The point of the wardrobe's front the line is drawn at.
fn sign_of(home: u32, back: [f32; 3]) -> [f32; 3] {
    if let Some(c) = CLOSETS.iter().find(|c| c.0 == home) {
        return c.3;
    }
    let (s, c) = crate::shoprooms::wardrobe_at(home).map_or(0.0, |w| w.1).to_radians().sin_cos();
    [back[0] + 0.75 * s, back[1] - 0.75 * c, back[2] + 1.15]
}

fn changing_spot(home: u32) -> Option<([f32; 3], f32)> {
    CLOSETS.iter().find(|c| c.0 == home).map(|c| (c.1, c.2))
}

/// The trailer's one place and way (the owner, 2026-12-30: "use this one everytime in
/// the key lento trailer"), read in game: the camera then stands over the bed.
/// Its walls let a ray through where curtains and beads hide him.
const TRAILER_POSE: ([f32; 3], f32) = ([-2679.70, -6052.92, 3.07], 4.6595);

/// How the game's wardrobe is asked for at `home`: his place, if it is a
/// fixed one, and the way he faces (radians), his back to the closet. The
/// same every time, whichever way he came (the owner: "its multiple angles everytime").
fn pose(home: u32) -> super::closet::Pose {
    if home == crate::shopentry::KEYS_TRAILER {
        return super::closet::Pose { at: Some(TRAILER_POSE.0), facing: TRAILER_POSE.1 };
    }
    let room = changing_spot(home).or_else(|| crate::shoprooms::wardrobe_at(home)).map_or(0.0, |w| w.1);
    super::closet::Pose { at: None, facing: (room + 180.0).rem_euclid(360.0).to_radians() }
}

/// Whether he can change at `home`: a place of its own, or one he bought.
fn has_wardrobe(home: u32) -> bool {
    changing_spot(home).is_some() || crate::shoprooms::has_fixture(home, "wardrobe")
}

fn wardrobe(home: Option<u32>, pos: [f32; 3]) -> Option<(u32, [f32; 3], [f32; 3])> {
    // Both native and PandaMart homes can have this upgrade. The fixture
    // lookup respects storage and relocation. The caller verifies ownership,
    // purchase and the physical model before offering the prompt.
    let home = home?;
    if let Some((at, _)) = changing_spot(home) {
        return ((pos[0] - at[0]).hypot(pos[1] - at[1]) < 2.2 && (at[2]..at[2] + 2.0).contains(&pos[2]))
            .then_some((home, at, at));
    }
    let (back, heading) = crate::shoprooms::wardrobe_at(home)?;
    let (s, c) = heading.to_radians().sin_cos();
    let front = [back[0] + 0.60 * s, back[1] - 0.60 * c, back[2]];
    let along = (pos[0] - back[0]) * s - (pos[1] - back[1]) * c;
    (along > 0.30
        // The original Belville closet backs onto a kitchen partition.
        // Its world-space cutoff only applies while it is still there.
        && (home != BELVILLE || pos[1] > 2988.35
            || (back[0] + 1438.02).hypot(back[1] - 2989.72) > 0.10)
        && (back[2] - 0.24..=back[2] + 2.16).contains(&pos[2])
        // (Belville's has rooms close by on both sides.)
        && (pos[0] - front[0]).hypot(pos[1] - front[1]) < if home == BELVILLE { 1.35 } else { 2.2 })
        .then_some((home, back, front))
}

/// Dresses a ped of the mod as told (shoplook.rs), and how much of it is on.
///
/// # Safety
/// On the title script thread; `ped` alive and made by the mod.
pub(crate) unsafe fn dress_as(image: usize, ped: [u64; 2], want: &[[u32; 2]], head: u32) -> bool {
    // SAFETY: by contract.
    unsafe { visual::dress(image, ped, want, head) }
}

/// # Safety
/// As `outfit_of`.
pub(crate) unsafe fn wears(image: usize, ped: [u64; 2], want: &[[u32; 2]], head: u32) -> Option<(usize, bool)> {
    // SAFETY: by contract.
    unsafe { visual::wears(image, ped, want, head) }
}

/// All it has on, for `dress_as` another day.
///
/// # Safety
/// As `outfit_of`.
pub(crate) unsafe fn clothes_of(image: usize, ped: [u64; 2]) -> Option<Vec<[u32; 2]>> {
    // SAFETY: by contract.
    unsafe { visual::pairs_of(image, ped) }
}

/// What a ped of the story has on: the hash of his outfit (0 for none), and
/// whether he is dressed (something over or in place of his underwear), if
/// that can be told.
///
/// # Safety
/// As `call`, on a script thread; `ped` alive.
pub(crate) unsafe fn outfit_of(image: usize, ped: [u64; 2]) -> (u32, Option<bool>) {
    /// _GET_EQUIPPED_OUTFIT_FOR_PED (ped 2); _GET_KIT_TYPE (kit): 2, 10 and 11
    /// are for the lower body, 10 the underwear.
    const OUTFIT: Addr = Addr(0x3e8_55a0);
    const KIT_TYPE: Addr = Addr(0x3e8_63f0);
    if image + OUTFIT == 0 || image + KIT_TYPE == 0 {
        return (0, None);
    }
    // SAFETY: by contract.
    unsafe {
        let outfit = call(image + OUTFIT, &[ped[0], ped[1]])[0] as u32;
        let types: Vec<u32> = visual::worn_by(image, ped).unwrap_or_default().iter().map(|&k| call(image + KIT_TYPE, &[u64::from(k)])[0] as u32).collect();
        (outfit, dressed(&types))
    }
}

/// By the types of all he has on; None if none of it is a garment.
fn dressed(types: &[u32]) -> Option<bool> {
    if types.iter().any(|t| matches!(t, 2 | 11)) {
        Some(true)
    } else {
        types.iter().any(|t| (1..=10).contains(t)).then_some(false)
    }
}

fn notice(text: &str, now: u64) {
    *NOTICE.lock().unwrap_or_else(|e| e.into_inner()) = Some((text.into(), now + 2500));
    shopprompt::offer(Source::Home, Some((0.0, text.into())));
}

// The global action list includes remote callers and standing objectives.
// In Belville 160733 the phone hid the wardrobe for 15 s despite no nearby
// interaction target. Yield to an action on a targeted entity only.
fn targeted(action: bool, target: [u64; 2]) -> bool {
    action && target != [0; 2]
}

/// A wardrobe he is by.
pub(super) struct Closet {
    home: u32,
    front: [f32; 3],
    pub(super) sign: [f32; 3],
    pub(super) distance: f32,
}

pub(super) enum Look {
    None,
    /// The game's own wardrobe is open, or just told that it isn't.
    HasHim,
    At(Closet),
}

/// # Safety
/// On shophome's script tick with the current player and position.
pub(super) unsafe fn look(
    image: usize,
    ped: [u64; 2],
    home: Option<u32>,
    pos: [f32; 3],
    now: u64,
) -> Look {
    static MODEL: LazyLock<std::collections::HashSet<u64>> = LazyLock::new(|| {
        [crate::shoprooms::mm3("prop_am_wardrobe_01a")]
            .into_iter()
            .collect()
    });
    // SAFETY: the live player and image come from the same tick.
    unsafe {
        // The game's own wardrobe has him.
        if super::closet::busy() {
            shopprompt::offer(Source::Home, None);
            return Look::HasHim;
        }
        if super::closet::failed() {
            notice("The wardrobe didn't open. Try again.", now);
            return Look::HasHim;
        }
        let Some((home, back, front)) = wardrobe(home, pos) else {
            return Look::None;
        };
        if !crate::shopentry::owned(home)
            || !has_wardrobe(home)
            || call(image + IS_PED_ON_FOOT, &ped)[0] & 255 == 0
            || (changing_spot(home).is_none()
                && crate::shoprooms::objects_near(image, back, 0.35, &MODEL).is_empty())
        {
            return Look::None;
        }
        let mut target = [0u64; 2];
        let action = super::game_prompt(image, now)
            && call(
                image + super::INTERACTION_TARGET,
                &[0, target.as_mut_ptr() as u64, 0, 1],
            )[0] & 255
                != 0;
        if targeted(action, target)
            || NOTICE
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .as_ref()
                .is_some_and(|n| n.1 > now)
        {
            return Look::None;
        }
        let distance = (pos[0] - front[0]).hypot(pos[1] - front[1]);
        Look::At(Closet { home, front, sign: sign_of(home, back), distance })
    }
}

/// Its line, and his press.
pub(super) fn offer(c: &Closet, now: u64) {
    *PROMPT_AT.lock().unwrap_or_else(|e| e.into_inner()) = Some(c.front);
    super::set_sign(Some(c.sign));
    shopprompt::offer(Source::Home, Some((c.distance, "Hold Y   Use wardrobe".into())));
    if shopprompt::pressed(Source::Home) && !super::closet::ask(now, pose(c.home)) {
        notice("The wardrobe can't be opened right now.", now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_trailer_has_a_place_to_change_with_nothing_to_buy() {
        let home = crate::shopentry::KEYS_TRAILER;
        assert!(has_wardrobe(home));
        assert!(crate::shoprooms::wardrobe_at(home).is_none());
        // Standing height read in the log.
        assert!(wardrobe(Some(home), [-2680.25, -6052.26, 4.09]).is_some());
        assert_eq!(sign_of(home, [0.0; 3]), [-2680.15, -6053.00, 4.20]);
        for pos in [
            [-2683.10, -6052.00, 4.09], // fridge
            [-2682.50, -6051.20, 4.09], // middle of the room
            [-2680.90, -6051.70, 1.50], // under the floor
        ] {
            assert!(wardrobe(Some(home), pos).is_none());
        }
        assert!(wardrobe(None, [-2680.25, -6052.26, 4.09]).is_none());
    }

    #[test]
    fn remote_phone_action_does_not_block_the_wardrobe() {
        assert!(!targeted(true, [0; 2]));
        assert!(!targeted(false, [0, 1]));
        assert!(targeted(true, [0, 1]));
        assert!(targeted(true, [1, 0]));
    }

    #[test]
    fn native_homes_use_their_installed_wardrobe_pose() {
        for home in [crate::shopentry::VICE_SEVEN_CONDO, crate::shopentry::KEY_LENTO_HOUSE, crate::shopentry::KEY_LENTO_BEACH] {
            assert!(!crate::shopentry::is_deed(home));
            let (at, heading) = crate::shoprooms::wardrobe_at(home).unwrap();
            let (s, c) = heading.to_radians().sin_cos();
            let front = [at[0] + s, at[1] - c, at[2] + 1.0];
            assert_eq!(wardrobe(Some(home), front).map(|v| v.0), Some(home));
            assert!(wardrobe(None, front).is_none());
            assert!(wardrobe(Some(home), [at[0] - s, at[1] + c, at[2] + 1.0]).is_none());
            assert!(wardrobe(Some(home), [front[0], front[1], front[2] + 3.0]).is_none());
        }
    }

    #[test]
    fn new_wardrobes_only_offer_the_prompt_at_the_front() {
        for home in [crate::shopentry::EAST_GRACE, crate::shopentry::SKY_LOFT,
            crate::shopentry::STAR_POINT, crate::shopentry::CUBA_UPSTAIRS] {
            let (at, heading) = crate::shoprooms::wardrobe_at(home).unwrap();
            let (s, c) = heading.to_radians().sin_cos();
            assert!(wardrobe(Some(home), [at[0] + s, at[1] - c, at[2] + 1.0]).is_some());
            assert!(wardrobe(Some(home), [at[0] - s, at[1] + c, at[2] + 1.0]).is_none());
            assert!(wardrobe(Some(BELVILLE), [at[0] + s, at[1] - c, at[2] + 1.0]).is_none());
        }
    }

    #[test]
    fn wardrobe_faces_the_garage_not_the_kitchen() {
        const FRONT: [f32; 3] = [-1437.42, 2989.72, 14.24];
        let in_reach = |home, pos| wardrobe(home, pos).is_some();
        assert!(in_reach(Some(BELVILLE), [-1436.95, 2989.72, 15.20]));
        for pos in [
            [-1438.67, 2989.72, 15.20],
            [-1436.95, 2988.0, 15.20],
            [-1435.4, 2990.35, 15.20],
            [-1436.95, 2989.72, 17.0],
        ] {
            assert!(!in_reach(Some(BELVILLE), pos));
        }
        assert!(!in_reach(None, FRONT));
        assert!(!in_reach(Some(0x398a_64a7), FRONT));
    }

    #[test]
    fn underwear_alone_is_not_dressed() {
        assert_eq!(dressed(&[0, 0, 5, 11]), Some(true));
        assert_eq!(dressed(&[0, 2]), Some(true));
        assert_eq!(dressed(&[0, 10, 11]), Some(true));
        assert_eq!(dressed(&[0, 10]), Some(false));
        assert_eq!(dressed(&[0, 5]), Some(false));
        assert_eq!(dressed(&[0, 0]), None);
    }

}
