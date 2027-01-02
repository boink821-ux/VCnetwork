//! Where the targets of the Assassination Market are (the owner, 2026-12-26:
//! farther away, a cop at the police station, a soldier at the base).
//!
//! The first are the street deals' places (`SPOTS`, points that were stood
//! on); the others belong to who they are. Those come from op.gg's map of the
//! game (the middle of a building or a yard, checked against places known
//! here: 10 to 45 m off) and have no height, so the ground is looked for when
//! he comes near. The save knows them by number: new ones at the end.

use super::super::{GET_INTERIOR_AT_COORDS, call, place, ray};
use super::alley::{self, SPOTS};
use super::{Pos, node};
use crate::modaddr::Addr;

const PIN_INTERIOR: Addr = Addr(0x3e8_e980);
const UNPIN_INTERIOR: Addr = Addr(0x3e9_2fc0);
const IS_INTERIOR_READY: Addr = Addr(0x3e8_bdf0);

/// A place of their own for some of them.
pub(super) struct Haunt {
    pub(super) area: &'static str,
    at: [f32; 2],
    /// It has rooms the player can walk into.
    inside: bool,
    /// Whose it is (`Person::file`).
    whose: &'static [&'static str],
}

const fn out(area: &'static str, x: f32, y: f32, whose: &'static [&'static str]) -> Haunt {
    Haunt { area, at: [x, y], inside: false, whose }
}

const fn rooms(area: &'static str, x: f32, y: f32, whose: &'static [&'static str]) -> Haunt {
    Haunt { area, at: [x, y], inside: true, whose }
}

const COPS: &[&str] = &["detective", "narc"];
const LAW: &[&str] = &["judge", "prosecutor"];
const FORCES: &[&str] = &["soldier", "officer"];

pub(super) static HAUNTS: [Haunt; 52] = [
    rooms("Vice Beach Police", 1495.0, 400.0, COPS),
    rooms("Waning Sands Police", 144.0, 4109.0, COPS),
    out("Ambrosia Police", -2839.0, 4266.0, COPS),
    out("Vice City Courthouse", -689.0, 778.0, &["judge", "prosecutor", "detective"]),
    out("Vice City Hall", -958.0, -2188.0, &["mayor", "prosecutor"]),
    out("Harrelson Building", -886.0, 313.0, LAW),
    out("Leonida State Prison", -5056.0, 1831.0, &["warden"]),
    out("Hamlet Prison", -2683.0, -2929.0, &["warden"]),
    out("Mile Zero Air Base", -6956.0, -6403.0, FORCES),
    out("Air Base Hangar", -6623.0, -6347.0, FORCES),
    out("Air Base Tower", -6960.0, -6591.0, FORCES),
    out("Maroon Key Radar", -4277.0, -6805.0, &[]),
    out("Leaf Links Golf Club", 578.0, 2487.0, &["golfer", "judge", "mayor"]),
    out("The Rusty Anchor", -2272.0, -5257.0, &["biker", "fisher"]),
    out("Jacob's Tavern", -1103.0, 6481.0, &["biker"]),
    out("Boone Speedway", -3092.0, -3376.0, &["biker"]),
    out("Port Gellhorn Raceway", -6733.0, 2325.0, &["biker", "tycoon"]),
    out("Kensinger Tower", -744.0, 258.0, &["tycoon", "heiress"]),
    out("Private Jet Terminal", -2426.0, -111.0, &["tycoon", "mayor", "undertaker"]),
    out("Vice City Casino", -173.0, 3109.0, &["tycoon", "socialite"]),
    out("NINE1NINE Nightclub", -671.0, 468.0, &["dj"]),
    out("Jack of Hearts", -686.0, 1195.0, &["dj"]),
    out("The Vault", -774.0, 462.0, &["dj"]),
    out("Courtland Park Courts", -309.0, -1866.0, &["tennis"]),
    out("Washington Beach Courts", 1934.0, 1604.0, &["tennis"]),
    out("Ocean Beach Courts", 1503.0, -81.0, &["tennis"]),
    out("Rialto Islands Courts", 131.0, 1171.0, &["tennis"]),
    out("Port Vice City", 948.0, -828.0, &["builder", "narc"]),
    out("Shipping Terminal", -1420.0, 590.0, &["builder"]),
    out("Allied Crystal Mill", -3016.0, 3347.0, &["builder"]),
    out("Ocean Beach Church", 1703.0, 1300.0, &["undertaker"]),
    out("Port Gellhorn Church", -6293.0, 4061.0, &["undertaker"]),
    out("Southside Hospital", -1716.0, -2289.0, &["undertaker"]),
    out("Ocean View Hotel", 1960.0, 639.0, &["socialite"]),
    out("Clarissa Hotel", -272.0, -501.0, &["socialite", "heiress"]),
    out("South Pointe Park", 1889.0, -434.0, &["cyclist"]),
    out("Lummus Park", 2001.0, 538.0, &["cyclist"]),
    out("Flamingo Park", 1522.0, 886.0, &["cyclist", "tennis"]),
    out("Tequesta Park", -352.0, -1302.0, &["cyclist"]),
    out("Mariana Marina", -2568.0, -4666.0, &["fisher"]),
    out("Brian's Boat Works", -2539.0, -5858.0, &["fisher"]),
    out("Watson Bay Marina", -5152.0, -3397.0, &["fisher"]),
    out("Vice Beach Marina", 1357.0, -112.0, &["yachtsman"]),
    out("Key Lento Marina", -2582.0, -5782.0, &["yachtsman"]),
    out("Sundown Airfield", -817.0, 4360.0, &["yachtsman", "tycoon"]),
    out("Akio Hotel", -372.0, -1209.0, &["heiress", "yachtsman"]),
    out("Hamlet Marina", -2607.0, -3876.0, &["fisher"]),
    out("Millport Docks", -762.0, 6976.0, &["fisher", "narc"]),
    out("Vice Regal Hotel", 1409.0, 2803.0, &["socialite"]),
    out("Vice City Arts Center", -557.0, 769.0, &["mayor", "socialite"]),
    out("Port Gellhorn Docks", -6585.0, 3125.0, &["builder", "narc"]),
    out("Mini Golf Course", -310.0, 3751.0, &["golfer"]),
];

pub(super) const ALL: usize = SPOTS.len() + HAUNTS.len();

pub(super) fn haunt(spot: usize) -> Option<&'static Haunt> {
    HAUNTS.get(spot.checked_sub(SPOTS.len())?)
}

pub(super) fn area(spot: usize) -> &'static str {
    haunt(spot).map_or_else(|| SPOTS[spot].area, |h| h.area)
}

pub(super) fn has_rooms(spot: usize) -> bool {
    haunt(spot).is_some_and(|h| h.inside)
}

/// Its middle, for the map. The height is a guess where nobody stood.
pub(super) fn middle(spot: usize) -> Pos {
    match haunt(spot) {
        Some(h) => {
            let near = SPOTS.iter().min_by(|a, b| off(a.at[0], h.at).total_cmp(&off(b.at[0], h.at)));
            [h.at[0], h.at[1], near.map_or(5.0, |s| s.z)]
        }
        None => [SPOTS[spot].at[0][0], SPOTS[spot].at[0][1], SPOTS[spot].z],
    }
}

/// The places that go with `file`.
pub(super) fn of(file: &str) -> Vec<usize> {
    HAUNTS.iter().enumerate().filter(|(_, h)| h.whose.contains(&file)).map(|(i, _)| SPOTS.len() + i).collect()
}

/// In the Mile Zero air base.
pub(super) fn on_base(spot: usize) -> bool {
    haunt(spot).is_some_and(|h| h.whose == FORCES)
}

/// Near, some way off, far, and across the state, by the metres.
pub(super) fn band(away: f32) -> usize {
    [1_500.0, 3_500.0, 6_000.0].iter().filter(|&&m| away >= m).count()
}

fn off(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// The `k`th of points spread evenly round a middle, the near ones first.
pub(crate) fn spread(c: [f32; 2], k: usize, step: f32) -> [f32; 2] {
    let (a, r) = (k as f32 * 2.399_963, step * (k as f32 + 0.5).sqrt());
    [c[0] + a.cos() * r, c[1] + a.sin() * r]
}

/// How many points are looked at each time, and how many there are: out to
/// 75 m from the middle of a building.
const LOOKS: usize = 12;
const POINTS: usize = 84;

/// A road's height near `c`, or his own.
unsafe fn street(image: usize, c: [f32; 2], him: Pos) -> f32 {
    // SAFETY: by contract.
    unsafe { node(image, [c[0], c[1], him[2]]) }.filter(|n| off([n[0], n[1]], c) < 150.0).map_or(him[2], |n| n[2])
}

/// Open ground by a haunt, where they can stand: some points more each time
/// (`look`). Seen from above, so that nobody is on a roof or in a wall.
///
/// # Safety
/// As `call`; rays against the map only.
pub(super) unsafe fn ground(image: usize, h: &Haunt, him: Pos, look: usize) -> Option<[f32; 3]> {
    // SAFETY: by contract, throughout.
    unsafe {
        let z = street(image, h.at, him);
        let round = look * LOOKS / POINTS;
        (0..LOOKS).find_map(|k| {
            let q = spread(h.at, (look * LOOKS + k) % POINTS, 8.2);
            // (Not right beside him; then also on a car park or a yard road.)
            if round == 0 && off(q, [him[0], him[1]]) < 35.0 {
                return None;
            }
            let top = ray(image, [q[0], q[1], z + 90.0], [q[0], q[1], z - 6.0], 1)?.1[2];
            if top > z + 2.5 {
                return None;
            }
            let g = alley::good(image, q, top, round == 0)?;
            ((g - top).abs() < 0.3).then_some([q[0], q[1], g])
        })
    }
}

/// The id of the rooms at a haunt. 0 is none.
///
/// # Safety
/// As `call`.
pub(super) unsafe fn find(image: usize, h: &Haunt, him: Pos) -> u32 {
    // SAFETY: by contract, throughout.
    unsafe {
        let z = street(image, h.at, him);
        (0..24).flat_map(|k| [(k, 1.2), (k, 2.4)]).find_map(|(k, up)| {
            let q = spread(h.at, k, 3.2);
            let p = place([q[0], q[1], z + up]);
            Some(call(image + GET_INTERIOR_AT_COORDS, &[p[0], p[1]])[0] as u32).filter(|&id| id != 0)
        })
    }
    .unwrap_or(0)
}

/// The same, kept in memory from now on.
///
/// # Safety
/// As `call`.
pub(super) unsafe fn open(image: usize, h: &Haunt, him: Pos) -> u32 {
    // SAFETY: by contract.
    unsafe {
        let id = find(image, h, him);
        if id != 0 {
            call(image + PIN_INTERIOR, &[u64::from(id)]);
        }
        id
    }
}

/// # Safety
/// As `call`; `id` from `open`.
pub(super) unsafe fn close(image: usize, id: u32) {
    // SAFETY: by contract.
    unsafe { call(image + UNPIN_INTERIOR, &[u64::from(id)]) };
}

/// A place on the floor of those rooms, once they are there.
///
/// # Safety
/// As `ground`; `id` from `open`.
pub(super) unsafe fn floor(image: usize, h: &Haunt, id: u32, him: Pos, dice: f32) -> Option<[f32; 3]> {
    // SAFETY: by contract, throughout.
    unsafe {
        if call(image + IS_INTERIOR_READY, &[u64::from(id)])[0] & 0xff == 0 {
            return None;
        }
        let z = street(image, h.at, him);
        let mut all: Vec<[f32; 3]> = (0..48)
            .filter_map(|k| {
                let q = spread(h.at, k, 2.6);
                let g = ray(image, [q[0], q[1], z + 2.6], [q[0], q[1], z - 2.0], 1)?.1[2];
                let p = place([q[0], q[1], g + 0.5]);
                (call(image + GET_INTERIOR_AT_COORDS, &[p[0], p[1]])[0] as u32 == id).then_some([q[0], q[1], g])
            })
            .collect();
        let level = usual(&all.iter().map(|q| q[2]).collect::<Vec<_>>())?;
        all.retain(|q| (q[2] - level).abs() < 0.12);
        let n = all.len();
        all.rotate_left(((dice * n as f32) as usize).min(n));
        all.into_iter().find_map(|q| alley::stands(image, [q[0], q[1]], level - 1.0).map(|g| [q[0], q[1], g]))
    }
}

/// The height most of them have: the floor, not the tables.
fn usual(all: &[f32]) -> Option<f32> {
    let like = |z: f32| all.iter().filter(|q| (**q - z).abs() < 0.08).count();
    all.iter().copied().max_by_key(|&z| like(z)).filter(|&z| like(z) >= 4)
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::PEOPLE;

    #[test]
    fn everyone_has_places_of_their_own() {
        for p in &PEOPLE {
            assert!(of(p.file).len() >= 2, "{}", p.file);
        }
        for (i, h) in HAUNTS.iter().enumerate() {
            assert!(h.area.len() <= 23, "{}", h.area);
            assert!((-8_200.0..2_200.0).contains(&h.at[0]) && (-7_100.0..7_200.0).contains(&h.at[1]));
            assert!(HAUNTS[..i].iter().all(|x| off(x.at, h.at) > 45.0 && x.area != h.area), "{}", h.area);
            assert!(h.whose.iter().all(|w| PEOPLE.iter().any(|p| p.file == *w)), "{}", h.area);
        }
        assert_eq!((area(0), area(SPOTS.len()), has_rooms(SPOTS.len()), has_rooms(0)), ("Belville", "Vice Beach Police", true, false));
    }

    #[test]
    fn the_floor_is_what_most_points_have() {
        assert_eq!(usual(&[3.8, 3.01, 3.0, 3.02, 3.0, 3.8, 4.1]).map(|z| (z * 10.0).round()), Some(30.0));
        assert_eq!(usual(&[3.8, 3.0, 4.6]), None);
    }

    #[test]
    fn points_go_out_from_the_middle() {
        let c = [100.0, -50.0];
        let d: Vec<f32> = (0..POINTS).map(|k| off(spread(c, k, 8.2), c)).collect();
        assert!(d[0] < 6.0 && d.windows(2).all(|w| w[0] < w[1]) && (70.0..80.0).contains(&d[POINTS - 1]));
        assert_eq!([0.0, 1_500.0, 4_000.0, 9_000.0].map(band), [0, 1, 2, 3]);
    }
}
