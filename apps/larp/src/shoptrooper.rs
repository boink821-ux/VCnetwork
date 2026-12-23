//! The Leonida Highway Patrol's '19 Buffalo, sold under Cars. Not in the
//! game's garages: once bought it is brought to the road near him each time he
//! asks for it, made here with the troopers' parts, and one is out at a time.
//!
//! The parts are the game's own police configuration 7 of the model (no light
//! bar, black), with the Highway Patrol's livery and light set in place of
//! what that configuration has there. The list is from Save Garage's
//! garagepolicevariants.py and garagepolicekit.py (NotHGM and someasshole,
//! GPL-3.0). Near a real one of theirs its own parts are read and kept instead.

use super::dock::{exists, his, driver, remove};
use super::{call, dist, lottest, mm3, place, ray, spawn_allowed, unplace, vehicles_near, ENTITY_HANDLE, IS_MODEL_IN_CDIMAGE};
use crate::modaddr::Addr;
use crate::modsave;
use crate::shopmap::Collection;
use crate::shopmoney::{self, Ask, money};
use larp_hle::settings::shop as menu;
use std::sync::{Mutex, MutexGuard};

type Entity = [u64; 2];
type Pos = [f32; 3];

pub(crate) const KEY: u32 = 0x4c48_5001;
const NAME: &str = "LHP Buffalo";
const MODEL: &str = "buffalo6";
const LIVERY: u32 = 0x99b7_74ca;
/// The game's roof light bars: a trooper car with one is not read.
const BARS: [u32; 5] = [0x5d95_d924, 0xb7ec_0dd7, 0x6019_9928, 0xe858_eeb0, 0x2d16_f82b];
#[rustfmt::skip]
const PARTS: [u32; 132] = [
    0xb104_4309, 0xd50a_2e64, 0x00d3_4c67, 0x330f_127e, 0xcb9a_3ae5, 0x4fd2_48b1, 0x5654_4852, 0xfb5c_0871,
    0xb3ee_1d37, 0xabaf_ccff, 0x5309_0e84, 0xae79_a167, 0x84d3_4f89, 0x232b_e68a, 0xeaa8_af33, 0x1a07_23f2,
    0x098c_3a4d, 0xdfa3_6f0a, 0x2b2c_47f5, 0xe04d_b9f2, 0x16f1_ee64, 0x9aa0_f688, 0x7307_0847, 0x6f2f_dc35,
    0xf322_8b66, 0xc934_3c65, 0xdc70_043b, 0xfdde_2f44, 0x0cb1_e248, 0x9add_fb04, 0xf827_3c61, 0x2954_c7e7,
    0x5475_68b0, 0x0d4b_6f95, 0xf1cf_0d89, 0xcf38_e03f, 0x3a5e_7f0c, 0xb0ce_883c, 0xa86b_1720, 0x8f6c_99f0,
    0x86dc_1a2a, 0xbbcb_332c, 0x2e64_f7b5, 0xbeea_ae72, 0xaf1f_7f10, 0x99f1_6c5d, 0x6e48_e7fb, 0x5dbe_22d4,
    0xf5ad_699f, 0xfc70_2453, 0x2ea4_43fe, 0xa7ea_e4b2, 0xedb7_89e7, 0xe996_cbd7, 0x9d4b_f146, 0xb8a8_476e,
    0x8882_20fe, 0x8a50_b79b, 0x1f73_b2e9, 0x0cda_4098, 0x5b57_d780, 0x4359_8a94, 0x0180_c1fb, 0x5b4d_a05c,
    0x70ba_620a, 0xa56c_d96e, 0x2b1c_3691, 0x951d_9c0c, 0xfcdf_aa9c, 0x689d_bdba, 0x4082_76de, 0x0532_e745,
    0x1d21_b72d, 0x94c0_4466, 0xc296_6017, 0xca5a_b4b4, 0x3cba_29a6, 0x7ade_d864, 0xebb5_63de, 0xe751_b5c8,
    0x7674_9272, 0x36fc_15ee, 0xd2a8_6560, 0xcba0_e700, 0xfdc9_d78a, 0x713c_8ea9, 0xc90f_0651, 0x18b0_78d1,
    0xc59a_03ab, 0x94d0_c52d, 0x2928_2632, 0x98dc_1ace, 0xfa62_e35f, 0x8b1e_a617, 0x8c8b_c67f, 0xa47c_7007,
    0xce9f_0cf4, 0xd10f_ed8f, 0x1fd9_7ccb, 0x80a4_3924, 0x1753_a9ca, 0x6ea8_7d37, 0xd2f9_d6bd, 0x83a3_deb5,
    0x502b_23b2, 0xd888_2d17, 0xb683_1b62, 0x58d5_4461, 0x3fa3_93c3, 0x102e_7e4e, 0xde0b_b16d, 0x2b98_d3a7,
    0xa20f_4fc3, 0xaf90_89d5, 0x578a_b018, 0xe98f_6ca0, 0xf967_8be7, 0xb622_019b, 0xde2f_9a81, 0x642a_68ca,
    0x1168_2522, 0xcd48_3452, 0x7c77_445a, 0xf61e_7bb8, 0xe5f0_cdef, 0xbcae_8fe5, 0xd892_273a, 0xd750_fe1d,
    0x433c_9d54, 0x9e57_e129, 0x8704_03ea, 0x99b7_74ca,
];

const REQUEST_MODEL: Addr = Addr(0x446_1060);
const MODEL_LOADED: Addr = Addr(0x446_95e0);
const MODEL_RELEASE: Addr = Addr(0x446_0770);
const INVENTORY_ID_FROM_PED: Addr = Addr(0x3e8_a2d0);
const GET_COORDS: Addr = Addr(0x3c0_9d00);
const MISSION_ENTITY: Addr = Addr(0x3c1_2f00);
const CLOSEST_NODE_HEADING: Addr = Addr(0x445_dbe0);
const IS_LAW_VEHICLE: Addr = Addr(0x4a8_9010);
const MARK_MS: u64 = 15 * 60_000;
/// _IS_PED_PRESSING_HORN (ped 2) -> bool: within the last 250 ms.
const HORN: Addr = Addr(0x4bd_1390);
/// (vehicle 2, on): the siren and its lights, the same without its sound,
/// with nobody at the wheel, and the special lights (the siren's mode 4).
const SIREN: Addr = Addr(0x4a9_4660);
const MUTED: Addr = Addr(0x4a9_3600);
const NO_DRIVER: Addr = Addr(0x4bf_9430);
const SPECIAL: Addr = Addr(0x4a9_4780);
/// IS_VEHICLE_SIREN_ON (vehicle 2); _SET_EMERGENCY_VEHICLE_SIREN_STATE
/// (vehicle 2, state 0-5, mode 0-2, time).
const SIREN_ON: Addr = Addr(0x4a8_a7e0);
const SIREN_STATE: Addr = Addr(0x4a8_f360);

/// What the horn button puts on. The title takes the car for an ordinary one
/// and never puts its lights on by itself.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
enum Lights {
    #[default]
    Off,
    Blue,
    Siren,
}

impl Lights {
    fn next(self) -> Self {
        match self {
            Lights::Off => Lights::Blue,
            Lights::Blue => Lights::Siren,
            Lights::Siren => Lights::Off,
        }
    }
}

/// # Safety
/// As `call`, on the maker thread; `e` ours and alive.
unsafe fn show(image: usize, e: Entity, l: Lights, state: u64) {
    let on = u64::from(l != Lights::Off);
    for (native, v) in [(NO_DRIVER, on), (MUTED, u64::from(l != Lights::Siren)), (SIREN, on), (SPECIAL, on)] {
        if image + native != 0 {
            // SAFETY: by contract.
            unsafe { call(image + native, &[e[0], e[1], v]) };
        }
    }
    if image + SIREN_STATE != 0 && (state != 0 || on == 0) {
        // SAFETY: by contract.
        unsafe { call(image + SIREN_STATE, &[e[0], e[1], if on == 1 { state } else { 0 }, 1, 0]) };
    }
}

enum Phase {
    Going { spot: Option<[f32; 4]> },
    Making { task: usize, pin: [u64; 4], since: u64, spot: [f32; 4] },
}

struct Job {
    since: u64,
    phase: Phase,
}

struct Out {
    entity: Entity,
    at: Pos,
    since: u64,
    boarded: bool,
    fit: Option<u64>,
    parts: lottest::copy::Fitting,
    lights: Lights,
    /// The horn was down when last looked at.
    horn: bool,
    /// The siren state tried when the plain way does not take, and when next
    /// to look whether they are on.
    state: u64,
    check: u64,
}

struct State {
    generation: u64,
    owned: bool,
    asked: bool,
    paying: Option<(u64, u64)>,
    job: Option<Job>,
    out: Option<Out>,
    away: Vec<Entity>,
    /// Read off a real one (saved).
    learned: Vec<u32>,
    look: u64,
    next: u64,
}

static STATE: Mutex<State> = Mutex::new(State { generation: 0, owned: false, asked: false, paying: None, job: None, out: None, away: Vec::new(), learned: Vec::new(), look: 0, next: 0 });

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

impl State {
    fn sync(&mut self, generation: u64) {
        if self.generation != generation {
            self.generation = generation;
            (self.asked, self.paying, self.job, self.out) = (false, None, None, None);
            self.away.clear();
        }
    }
}

pub(crate) fn is_ours(key: u32) -> bool {
    key == KEY
}

pub(crate) fn price() -> u32 {
    crate::shopconfig::money(crate::shopconfig::K::TROOPER)
}

pub(crate) fn rows() -> Vec<menu::Entry> {
    vec![menu::Entry { key: KEY, name: NAME.to_owned() }]
}

pub(crate) fn detail(key: u32) -> Option<(String, String)> {
    is_ours(key).then(|| (NAME.to_owned(), "Leonida Highway Patrol state trooper car. '19 Buffalo, push bar, hidden lights. Sold at auction. The troopers would like it back.".to_owned()))
}

pub(crate) fn live() -> Vec<(u32, menu::Live)> {
    let Ok(s) = STATE.try_lock() else { return Vec::new() };
    let mut l = menu::Live { lines: vec!["Livery: State Trooper.".into(), "Lights: All blue.".into(), "Delivery: To the road near you.".into()], ..Default::default() };
    if s.owned {
        l.tag = Some("Owned".into());
        l.price = Some("No charge".into());
        l.button = Some(if s.job.is_some() { "On its way" } else { "Bring it to me" }.into());
        l.disabled = s.job.is_some();
    } else {
        l.price = Some(money(price().into()));
        l.button = Some("Buy".into());
        l.disabled = s.paying.is_some();
    }
    vec![(KEY, l)]
}

pub(crate) fn save_lines() -> Vec<String> {
    let s = state();
    let mut out = Vec::new();
    if s.owned {
        out.push("trooper owned".to_owned());
    }
    if !s.learned.is_empty() {
        out.push(format!("trooper parts {}", s.learned.iter().map(|x| format!("{x:08x}")).collect::<Vec<_>>().join(" ")));
    }
    out
}

fn parse(lines: &[String]) -> (bool, Vec<u32>) {
    let (mut owned, mut parts) = (false, Vec::new());
    for words in modsave::tagged(lines, "trooper") {
        match words.first() {
            Some(&"owned") => owned = true,
            Some(&"parts") => parts = words[1..].iter().filter_map(|w| u32::from_str_radix(w, 16).ok()).collect(),
            _ => {}
        }
    }
    if !whole(&parts) {
        parts.clear();
    }
    (owned, parts)
}

/// Whether a list read off a car is one of ours to use.
fn whole(parts: &[u32]) -> bool {
    (90..=220).contains(&parts.len()) && parts.contains(&LIVERY) && !parts.iter().any(|p| BARS.contains(p))
}

pub(crate) fn restore(lines: &[String]) {
    let (owned, learned) = parse(lines);
    tracing::info!("trooper: owned {owned}, {} parts read before", learned.len());
    let mut s = state();
    (s.owned, s.learned, s.asked, s.paying, s.job) = (owned, learned, false, None, None);
}

pub(crate) fn ask(key: u32) {
    if !is_ours(key) {
        return;
    }
    if !modsave::ready() {
        menu::status("Wait for your save to load.");
        return;
    }
    state().asked = true;
}

pub(crate) fn marker() -> Option<(Pos, Collection)> {
    let s = STATE.try_lock().ok()?;
    if s.generation != modsave::generation() {
        return None;
    }
    let now = crate::shop::now_ms();
    s.out.as_ref().filter(|o| !o.boarded && now < o.since + MARK_MS).map(|o| (o.at, Collection::Car))
}

/// The purchase.
///
/// # Safety
/// On the script thread, `original` the handler that gives the player's ped.
pub(crate) unsafe fn tick(image: usize, original: usize) {
    let Ok(mut g) = STATE.try_lock() else { return };
    let s = &mut *g;
    if !modsave::ready() {
        s.asked = false;
        return;
    }
    let save = modsave::generation();
    s.sync(save);
    let now = crate::shop::now_ms();
    if let Some((ticket, of)) = s.paying {
        let Some(o) = shopmoney::take(ticket) else { return };
        s.paying = None;
        if o.charged() && of == save {
            s.owned = true;
            s.job = Some(Job { since: now, phase: Phase::Going { spot: None } });
            tracing::info!("trooper: bought: cash {} -> {}", money(o.before), money(o.after));
            menu::status("The LHP Buffalo is yours. It is being brought to the road near you.");
        } else {
            menu::status_args("{0} not bought: {1}. Nothing was taken.", &[&NAME, &o.why()]);
        }
        return;
    }
    if !std::mem::take(&mut s.asked) {
        return;
    }
    if s.job.is_some() {
        menu::status("It is on its way already.");
        return;
    }
    if s.owned || price() == 0 || menu::free() {
        s.owned = true;
        s.job = Some(Job { since: now, phase: Phase::Going { spot: None } });
        menu::status("The LHP Buffalo is being brought to the road near you.");
        return;
    }
    if !shopmoney::idle() {
        menu::status("Another payment is under way. Try again in a moment.");
        return;
    }
    // SAFETY: by contract.
    unsafe {
        let me = crate::shop::call(original, &[]);
        if me[0] == 0 && me[1] == 0 {
            return;
        }
        let inventory = crate::shop::call(image + INVENTORY_ID_FROM_PED, &[me[0], me[1]])[0] as u32;
        match shopmoney::start(image, inventory, Ask::Charge(price()), "the trooper car") {
            Ok(ticket) => s.paying = Some((ticket, save)),
            Err(why) => menu::status_args("{0} not bought: {1}. Nothing was taken.", &[&NAME, &why]),
        }
    }
}

/// Degrees, whichever of the two the title gave.
fn degrees(h: f32) -> f32 {
    if h.abs() <= std::f32::consts::TAU + 0.01 { h.to_degrees() } else { h }.rem_euclid(360.0)
}

/// A free place on a road near him, the nearest first, with the road's way.
///
/// # Safety
/// As `call`.
unsafe fn road(image: usize, pos: Pos) -> Option<[f32; 4]> {
    #[repr(align(16))]
    struct Cell<T>(T);
    let cars = vehicles_near(image, pos, 140.0);
    let mut best: Option<(f32, [f32; 4])> = None;
    for far in [18.0f32, 30.0, 45.0, 70.0, 100.0] {
        for k in 0..8 {
            let a = k as f32 * std::f32::consts::FRAC_PI_4;
            let q = place([pos[0] + a.sin() * far, pos[1] + a.cos() * far, pos[2]]);
            let (mut node, mut heading) = (Cell([0u64; 4]), Cell([0f32; 4]));
            // SAFETY: by contract; both out blocks are ours.
            let found = unsafe { call(image + CLOSEST_NODE_HEADING, &[q[0], q[1], node.0.as_mut_ptr() as u64, heading.0.as_mut_ptr() as u64, 1]) }[0] & 0xff != 0;
            let at = unplace(&node.0);
            if !found || !at.iter().all(|v| v.is_finite()) || !heading.0[0].is_finite() {
                continue;
            }
            let d = dist(at, pos);
            if !(9.0..130.0).contains(&d) || (at[2] - pos[2]).abs() > 14.0 || cars.iter().any(|c| dist(c.1, at) < 6.5) {
                continue;
            }
            // SAFETY: by contract.
            let Some((_, floor)) = (unsafe { ray(image, [at[0], at[1], at[2] + 1.5], [at[0], at[1], at[2] - 3.0], 1) }) else { continue };
            if best.is_none_or(|b| d < b.0) {
                best = Some((d, [floor[0], floor[1], floor[2] + 0.3, degrees(heading.0[0])]));
            }
        }
        if best.is_some() {
            break;
        }
    }
    best.map(|b| b.1)
}

/// The parts of a real one near him, read once.
///
/// # Safety
/// As `call`, on the maker thread.
unsafe fn learn(image: usize, pos: Pos, ours: Option<Entity>) -> Option<Vec<u32>> {
    if image + ENTITY_HANDLE == 0 {
        return None;
    }
    let model = mm3(MODEL);
    // SAFETY: by contract; a live vehicle of the pool, its handle by the title.
    unsafe {
        let handle: extern "win64" fn(usize, *mut u64, i32) = std::mem::transmute(image + ENTITY_HANDLE);
        vehicles_near(image, pos, 60.0).into_iter().filter(|v| v.0 == model).find_map(|(_, _, entry)| {
            let mut v = [0u64; 2];
            handle(entry, v.as_mut_ptr(), 2);
            if v == [0; 2] || ours == Some(v) {
                return None;
            }
            let parts = lottest::copy::parts_of(image, v);
            whole(&parts).then_some(parts)
        })
    }
}

/// # Safety
/// On the rooms' maker thread, `native` its script's native module.
pub(super) unsafe fn maker_tick(image: usize, native: usize, me: Entity, now: u64) {
    if !modsave::ready() {
        return;
    }
    let Ok(mut g) = STATE.try_lock() else { return };
    let s = &mut *g;
    s.sync(modsave::generation());
    if now < s.next || !s.owned && s.job.is_none() && s.out.is_none() && s.away.is_empty() {
        return;
    }
    s.next = now + 250;
    // SAFETY: by contract, throughout; removes only what was made here.
    unsafe {
        s.away.retain(|&e| exists(image, e) && {
            let empty = driver(image, e) == [0; 2];
            if empty {
                remove(image, e);
            }
            !empty
        });
        let here = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
        if s.learned.is_empty() && now >= s.look {
            s.look = now + 4_000;
            if let Some(parts) = learn(image, here, s.out.as_ref().map(|o| o.entity)) {
                let new = parts.iter().filter(|p| !PARTS.contains(p)).count();
                tracing::info!("trooper: a real one near: {} parts read, {new} not in our list: {parts:08x?}", parts.len());
                s.learned = parts;
            }
        }
        s.out.take_if(|o| !exists(image, o.entity));
        if let Some(o) = s.out.as_mut() {
            let e = o.entity;
            o.at = unplace(&call(image + GET_COORDS, &[e[0], e[1], 1]));
            let at_wheel = driver(image, e) == me;
            if o.fit.is_some_and(|t| now >= t) {
                let want: &[u32] = if s.learned.is_empty() { &PARTS } else { &s.learned };
                let done = lottest::copy::list_round(image, e, want, &mut o.parts, "trooper");
                o.fit = (!done).then_some(now + 700);
                if done {
                    let law = image + IS_LAW_VEHICLE != 0 && call(image + IS_LAW_VEHICLE, &[e[0], e[1]])[0] & 0xff != 0;
                    tracing::info!("trooper: fitted; the game calls it a police car: {law}");
                }
            }
            if at_wheel && !o.boarded {
                o.boarded = true;
                tracing::info!("trooper: he took the wheel");
                menu::status("Press the horn for the blue lights. Press it again for the siren, and once more to turn them off.");
            }
            if !o.boarded || at_wheel {
                his(image, e);
            }
            if at_wheel {
                // (A short press lasts 250 ms here.)
                s.next = now + 60;
                let horn = image + HORN != 0 && call(image + HORN, &[me[0], me[1]])[0] & 0xff != 0;
                if horn && !o.horn {
                    o.lights = o.lights.next();
                    show(image, e, o.lights, o.state);
                    o.check = now + 700;
                    tracing::info!("trooper: horn: lights {:?}", o.lights);
                }
                o.horn = horn;
            }
            if o.check != 0 && now >= o.check {
                let on = image + SIREN_ON != 0 && call(image + SIREN_ON, &[e[0], e[1]])[0] & 0xff != 0;
                tracing::info!("trooper: lights {:?}, state {}: the game says on {on}", o.lights, o.state);
                o.check = 0;
                if o.lights != Lights::Off && !on && o.state < 5 {
                    o.state += 1;
                    show(image, e, o.lights, o.state);
                    o.check = now + 700;
                }
            }
        }
        let Some(mut job) = s.job.take() else { return };
        let model = mm3(MODEL);
        match &mut job.phase {
            Phase::Going { spot } => {
                if call(image + IS_MODEL_IN_CDIMAGE, &[model])[0] & 0xff == 0 {
                    tracing::warn!("trooper: no such model");
                    menu::status("The LHP Buffalo is not in this version of the game.");
                    return;
                }
                call(image + REQUEST_MODEL, &[model]);
                if call(image + MODEL_LOADED, &[model])[0] & 0xff != 0 && spawn_allowed(image) {
                    *spot = road(image, here);
                    if let Some(at) = *spot
                        && let Some((task, pin)) = lottest::start_vehicle(image, native, model, at)
                    {
                        tracing::info!("trooper: asked at {at:.1?}, {:.0} m off", dist([at[0], at[1], at[2]], here));
                        job.phase = Phase::Making { task, pin, since: now, spot: at };
                    }
                }
                if matches!(job.phase, Phase::Going { .. }) && now > job.since + 45_000 {
                    call(image + MODEL_RELEASE, &[model]);
                    tracing::warn!("trooper: not brought: no road or no room");
                    menu::status("There is no free road near you. Ask for it again by a road. It is still yours.");
                    return;
                }
                s.job = Some(job);
            }
            Phase::Making { task, pin, since, spot } => {
                let Some((e, status)) = lottest::poll(image, *task, pin, *since, now) else {
                    s.job = Some(job);
                    return;
                };
                call(image + MODEL_RELEASE, &[model]);
                if e == [0; 2] {
                    tracing::warn!("trooper: made nothing (status {status})");
                    menu::status("The LHP Buffalo could not be brought. Ask for it again. It is still yours.");
                    return;
                }
                call(image + MISSION_ENTITY, &[e[0], e[1], 1, 1]);
                his(image, e);
                let at = [spot[0], spot[1], spot[2]];
                if let Some(old) = s.out.take() {
                    s.away.push(old.entity);
                }
                s.out = Some(Out { entity: e, at, since: now, boarded: false, fit: Some(now + 500), parts: Default::default(), lights: Lights::Off, horn: false, state: 0, check: 0 });
                let far = dist(at, here);
                tracing::info!("trooper: made at {at:.1?}, {far:.0} m off");
                menu::status_args("The LHP Buffalo is on the road, {0} m from you. It is on your map.", &[&format!("{far:.0}")]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_troopers_parts_are_whole_and_have_no_light_bar() {
        assert!(whole(&PARTS));
        let mut p = PARTS.to_vec();
        p.sort_unstable();
        p.dedup();
        assert_eq!(p.len(), PARTS.len());
        // One light set: the blue one.
        assert!(PARTS.contains(&0x8704_03ea) && !PARTS.contains(&0xecea_bcd5));
    }

    #[test]
    fn his_car_and_what_was_read_are_kept() {
        let lines = vec!["trooper owned".to_owned(), format!("trooper parts {}", PARTS.map(|p| format!("{p:08x}")).join(" "))];
        assert_eq!(parse(&lines), (true, PARTS.to_vec()));
        assert_eq!(parse(&["trooper parts 99b774ca".to_owned()]), (false, Vec::new()));
        assert_eq!(parse(&[]), (false, Vec::new()));
    }

    #[test]
    fn the_horn_goes_round() {
        let l = Lights::Off;
        assert_eq!([l.next(), l.next().next(), l.next().next().next()], [Lights::Blue, Lights::Siren, Lights::Off]);
    }

    #[test]
    fn headings_come_in_either_unit() {
        assert!((degrees(std::f32::consts::PI) - 180.0).abs() < 0.01);
        assert!((degrees(270.0) - 270.0).abs() < 0.01);
    }
}
