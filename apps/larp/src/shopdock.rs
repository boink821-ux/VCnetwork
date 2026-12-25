//! Dock Tease: the boats he owns, kept with the mod's save lines (tag
//! `dock`), not in the game's garages: a boat takes no garage spot and is not
//! in the game's own vehicle app. One called for is made in the water nearest
//! to him, for a handling fee, and anchored there until he takes the wheel.
//!
//! Where the water is: shores.bin, places a set way off the coast, with the
//! heading out to sea. Made from the coastline of "Open GTA 6 Map" by
//! fbritoferreira (CC BY 4.0). Each is looked at in the game before use (the
//! water's surface, the sea bed under the hull, other boats), so a place that
//! is wrong is passed over for the next one.
//!
//! The script thread takes the fee and keeps the page; the rooms' maker thread
//! makes the boat. The fee is taken when a good place has been found and the
//! boat can be made at once; if it is not made after all, it is given back.

use super::yacht::water::{self, Hull};
use super::{call, lottest, mm3, place, ray, spawn_allowed, unplace, vehicles_near, IS_MODEL_IN_CDIMAGE};
use crate::modaddr::Addr;
use crate::modsave;
use crate::shopmap::Collection;
use crate::shopmoney::{self, Ask, money};
use larp_hle::settings::shop::{self as menu, docklist::{self, Boat, Press, View}};
use std::sync::{Mutex, MutexGuard};

/// The Sea Enchantress has scuba gear on her rear deck.
pub(crate) const SCUBA_BOAT: u32 = 0x183e_006d;
/// The Squalo, sold as Jason's own of the first chapter.
pub(crate) const JASONS_BOAT: u32 = 0x090e_2137;

pub(crate) fn dives(key: u32) -> bool {
    matches!(key, SCUBA_BOAT | JASONS_BOAT)
}

type Entity = [u64; 2];
type Pos = [f32; 3];

const REQUEST_MODEL: Addr = Addr(0x446_1060);
const MODEL_LOADED: Addr = Addr(0x446_95e0);
const MODEL_RELEASE: Addr = Addr(0x446_0770);
const INVENTORY_ID_FROM_PED: Addr = Addr(0x3e8_a2d0);
const COUNT_WITH_ITEMID: Addr = Addr(0x3e8_a820);
const GET_COORDS: Addr = Addr(0x3c0_9d00);
const SET_COORDS: Addr = Addr(0x3c1_3760);
const SET_ROTATION: Addr = Addr(0x3c1_4d00);
const DOES_EXIST: Addr = Addr(0x3c0_7510);
const MISSION_ENTITY: Addr = Addr(0x3c1_2f00);
const PED_IN_SEAT: Addr = Addr(0x4a8_5110);
const BOAT_ANCHOR: Addr = Addr(0x4a8_e620);
const DOORS_LOCKED: Addr = Addr(0x4a9_2fe0);
const NEEDS_KEYS: Addr = Addr(0x4a9_3ea0);
const SET_ALARM: Addr = Addr(0x4a9_1ba0);
const OWNED_BY_PLAYER: Addr = Addr(0x4a9_35a0);
const SET_STOLEN: Addr = Addr(0x4a9_3af0);
const DELETE_VEHICLE: Addr = Addr(0x4a8_0530);

/// Places off the coast: x, y (i16), metres to the shore, heading out to sea
/// (256ths of a turn). Little-endian.
static SHORES: &[u8] = include_bytes!("shores.bin");

/// The place is looked at, and the boat made, once he is this near.
const NEAR: f32 = 150.0;
/// A place that shows no water, or no sea bed, for this long is judged as it is.
const LOOK_MS: u64 = 5_000;
/// Places tried for one call.
const TRIES: usize = 14;
/// Boats out at once: the oldest empty one is taken in for the next.
const OUT_MOST: usize = 3;
/// The marker goes when he is aboard, or after this long.
const MARK_MS: u64 = 15 * 60_000;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Shore {
    at: [f32; 2],
    room: f32,
    /// Degrees, 0 north, counter-clockwise.
    heading: f32,
}

fn shores() -> impl Iterator<Item = Shore> {
    SHORES.chunks_exact(6).map(|b| Shore {
        at: [f32::from(i16::from_le_bytes([b[0], b[1]])), f32::from(i16::from_le_bytes([b[2], b[3]]))],
        room: f32::from(b[4]),
        heading: f32::from(b[5]) * 360.0 / 256.0,
    })
}

fn flat(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// The nearest places with room for `size`, the nearest first; not two so
/// close together that the second would fail as the first did.
fn nearest(from: [f32; 2], size: Hull) -> Vec<Shore> {
    let need = size.length + 5.0;
    // (The most room there is does for the longest.)
    let need = if shores().any(|s| s.room >= need) { need } else { 0.0 };
    let mut all: Vec<Shore> = shores().filter(|s| s.room >= need).collect();
    all.sort_by(|a, b| flat(a.at, from).total_cmp(&flat(b.at, from)));
    let mut out: Vec<Shore> = Vec::new();
    for s in all {
        if out.iter().all(|o| flat(o.at, s.at) > 45.0) {
            out.push(s);
            if out.len() == TRIES {
                break;
            }
        }
    }
    out
}

enum Phase {
    /// On the way to the first place left, or looking at it since.
    Going { looked: Option<u64> },
    /// The place is good (its water's height): the fee is due.
    Pay(f32),
    Paying { ticket: u64, top: f32 },
    Paid(f32),
    Making { task: usize, pin: [u64; 4], since: u64, top: f32 },
}

struct Job {
    key: u32,
    model: u64,
    size: Hull,
    places: Vec<Shore>,
    /// The place is chosen: it is told, marked, and stays.
    fixed: bool,
    /// Where the same boat lies now: not there again.
    avoid: Option<[f32; 2]>,
    /// The water round him (or round a place that was no good after all),
    /// looked at a part at a time: the points, how far it came, whether a
    /// shallower place will do by now.
    probe: Option<(Vec<[f32; 2]>, usize, bool)>,
    again: bool,
    phase: Phase,
    since: u64,
}

/// How far round him places of its own are looked for.
const ROUND: f32 = 140.0;
/// Points looked at in one tick.
const PART: usize = 48;

/// Points round `c`, the nearest first, from `near` to `far` metres.
fn round(c: [f32; 2], near: f32, far: f32) -> Vec<[f32; 2]> {
    let mut out = Vec::new();
    let mut r = near;
    while r <= far {
        let n = (r * std::f32::consts::TAU / 9.0).ceil().max(6.0) as usize;
        for k in 0..n {
            let a = k as f32 / n as f32 * std::f32::consts::TAU;
            out.push([c[0] + a.sin() * r, c[1] + a.cos() * r]);
        }
        r += 7.0;
    }
    out
}

struct Out {
    key: u32,
    entity: Entity,
    at: Pos,
    since: u64,
    /// He has been at its wheel.
    boarded: bool,
    /// On its anchor; since when nobody is at the wheel.
    held: bool,
    left: Option<u64>,
    /// Paid for: it is taken to storage once he is off it and clear of it.
    fetch: bool,
    /// What is still to be done to a dive boat's parts, and when.
    fit: (u8, u64),
    parts: lottest::copy::Fitting,
    kept: crate::shop::registration::Kept,
}

struct State {
    generation: u64,
    owned: Vec<u32>,
    job: Option<Job>,
    out: Vec<Out>,
    /// Out, and to be taken away.
    away: Vec<Entity>,
    next: u64,
    page: u64,
    /// The one to be taken to storage, and its fee's ticket once asked for.
    pickup: Option<(u32, Option<u64>)>,
}

static STATE: Mutex<State> = Mutex::new(State { generation: 0, owned: Vec::new(), job: None, out: Vec::new(), away: Vec::new(), next: 0, page: 0, pickup: None });

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

impl State {
    /// Entities and tasks of before a load are gone.
    fn sync(&mut self, generation: u64) {
        if self.generation != generation {
            self.generation = generation;
            self.job = None;
            self.out.clear();
            self.away.clear();
            self.pickup = None;
        }
    }
}

pub(crate) fn fee() -> u32 {
    crate::shopconfig::money(crate::shopconfig::K::DOCK_FEE)
}

pub(crate) fn contains(key: u32) -> bool {
    state().owned.contains(&key)
}

pub(crate) fn save_lines() -> Vec<String> {
    let s = state();
    if s.owned.is_empty() {
        return Vec::new();
    }
    vec![format!("dock {}", s.owned.iter().map(|k| format!("{k:08x}")).collect::<Vec<_>>().join(" "))]
}

fn parse(lines: &[String]) -> Vec<u32> {
    let mut all: Vec<u32> = Vec::new();
    for word in modsave::tagged(lines, "dock").flatten() {
        if let Ok(key) = u32::from_str_radix(word, 16) && !all.contains(&key) {
            all.push(key);
        }
    }
    all
}

pub(crate) fn restore(lines: &[String]) {
    let owned = parse(lines);
    tracing::info!("dock: {} boats: {owned:08x?}", owned.len());
    let mut s = state();
    s.owned = owned;
    s.job = None;
}

pub(crate) fn check(key: u32) -> Result<(), &'static str> {
    if !modsave::ready() {
        Err("Wait for your save to load.")
    } else if contains(key) {
        Err("You already own this boat. It's in the Garage app.")
    } else {
        Ok(())
    }
}

/// Paid in full, or free.
pub(crate) fn grant(key: u32, generation: u64) -> Result<(), &'static str> {
    if generation != modsave::generation() {
        return Err("Your save changed during the purchase.");
    }
    check(key)?;
    state().owned.push(key);
    tracing::info!("dock: {key:08x} is his");
    Ok(())
}

/// Where the boat called for is, or will be.
pub(crate) fn marker() -> Option<(Pos, Collection)> {
    let Ok(s) = STATE.try_lock() else { return None };
    if s.generation != modsave::generation() {
        return None;
    }
    let now = crate::shop::now_ms();
    if let Some(p) = s.job.as_ref().filter(|j| j.fixed).and_then(|j| j.places.first()) {
        return Some(([p.at[0], p.at[1], 1.0], Collection::Boat));
    }
    s.out.last().filter(|o| !o.boarded && !o.fetch && now < o.since + MARK_MS).map(|o| (o.at, Collection::Boat))
}

fn name(key: u32) -> String {
    menu::catalog().iter().find(|e| e.key == key).map_or_else(|| "Boat".into(), menu::shown)
}

/// A sale pays half its price here.
unsafe fn sale(image: usize, key: u32) -> u32 {
    // SAFETY: by contract of the callers: on the script thread.
    unsafe { crate::shop::price_of(image, key) }.unwrap_or(0) / 2
}

/// The page, what he presses there, and the fee.
///
/// # Safety
/// On the script thread, `original` the handler that gives the player's ped.
pub(crate) unsafe fn tick(image: usize, original: usize) {
    if !modsave::ready() {
        docklist::take_ask();
        return;
    }
    let asked = docklist::take_ask();
    let now = crate::shop::now_ms();
    let mut s = state();
    s.sync(modsave::generation());
    let due = s.pickup.is_some() || matches!(s.job.as_ref().map(|j| &j.phase), Some(Phase::Pay(_) | Phase::Paying { .. }));
    if asked.is_none() && !due && (!docklist::watched() || now < s.page) {
        return;
    }
    // SAFETY: by contract, throughout.
    unsafe {
        let me = crate::shop::call(original, &[]);
        if me[0] == 0 && me[1] == 0 {
            return;
        }
        let inventory = crate::shop::call(image + INVENTORY_ID_FROM_PED, &[me[0], me[1]])[0] as u32;
        // Bought before there was a Dock Tease: one in a garage of the game's.
        let stored = |key: u32| crate::shop::call(image + COUNT_WITH_ITEMID, &[u64::from(inventory), u64::from(key), 0])[0] as i64 > 0;
        match asked {
            Some(Press::Call(key)) if s.owned.contains(&key) || water::boat_spec(key) && stored(key) => ask(image, &mut s, [me[0], me[1]], key, now),
            Some(Press::Store(key)) => {
                if s.pickup.is_some() || s.out.iter().any(|o| o.key == key && o.fetch) {
                    menu::status("The pickup is already arranged.");
                } else if s.job.as_ref().is_some_and(|j| j.key == key) {
                    menu::status("Your boat is on its way. Wait until it is in the water.");
                } else if s.out.iter().any(|o| o.key == key) {
                    s.pickup = Some((key, None));
                } else {
                    menu::status("That boat is already in storage.");
                }
            }
            Some(Press::Sell(key, price)) if s.owned.contains(&key) => {
                let aboard = s.out.iter().any(|o| o.key == key && driver(image, o.entity) == [me[0], me[1]]);
                if aboard {
                    menu::status("Get off the boat first.");
                } else if price == 0 || price != sale(image, key) {
                    menu::status("The price has changed. Look again.");
                } else {
                    s.owned.retain(|&k| k != key);
                    let (gone, kept) = std::mem::take(&mut s.out).into_iter().partition::<Vec<_>, _>(|o| o.key == key);
                    s.out = kept;
                    s.away.extend(gone.iter().map(|o| o.entity));
                    s.job.take_if(|j| j.key == key && matches!(j.phase, Phase::Going { .. } | Phase::Pay(_)));
                    crate::shopbank::put(price.into(), &format!("Sold: {}", name(key)));
                    menu::selllist::sold(price);
                    tracing::info!("dock: {key:08x} sold for {price}");
                    menu::status_args("{0} sold for {1}.", &[&name(key), &money(price.into())]);
                }
            }
            Some(_) => menu::status("That boat is not yours any more."),
            None => {}
        }
        fee_step(image, inventory, &mut s);
        pickup_step(image, inventory, &mut s);
        if docklist::watched() && now >= s.page || asked.is_some() {
            s.page = now + 500;
            let boats = menu::catalog().iter().filter(|e| water::boat_spec(e.key)).filter_map(|e| {
                let ours = s.owned.contains(&e.key);
                (ours || stored(e.key)).then(|| Boat {
                    key: e.key,
                    name: menu::shown(e),
                    state: said(&s, e.key).into(),
                    sale: if ours { sale(image, e.key) } else { 0 },
                })
            }).collect();
            drop(s);
            docklist::publish(View { ready: true, fee: fee(), boats });
        }
    }
}

fn said(s: &State, key: u32) -> &'static str {
    if s.job.as_ref().is_some_and(|j| j.key == key) {
        "On its way"
    } else if s.pickup.is_some_and(|p| p.0 == key) || s.out.iter().any(|o| o.key == key && o.fetch) {
        "Waiting for pickup"
    } else if s.out.iter().any(|o| o.key == key) {
        "In the water"
    } else {
        "At the dock"
    }
}

/// # Safety
/// As `call`.
unsafe fn ask(image: usize, s: &mut State, me: Entity, key: u32, now: u64) {
    if s.job.as_ref().is_some_and(|j| matches!(j.phase, Phase::Paying { .. } | Phase::Paid(_) | Phase::Making { .. })) {
        menu::status("Your other boat is being put in the water.");
        return;
    }
    let Some(model) = crate::shopvalet::vehicle_model(key) else { return };
    // SAFETY: by contract.
    let at = unsafe {
        if s.out.iter().any(|o| o.key == key && driver(image, o.entity) == me) {
            menu::status("You are already at its wheel.");
            return;
        }
        unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]))
    };
    let size = water::hull(key);
    let mut places = nearest([at[0], at[1]], size);
    // Those where the game itself says there is water go first; from afar it
    // may know of none, and then each is looked at on arrival.
    // SAFETY: by contract.
    let wet = |p: &Shore| unsafe { [20.0, 120.0].into_iter().any(|z| crate::shopphotos::water(image, p.at[0], p.at[1], z).is_some()) };
    let sure = places.iter().filter(|p| wet(p)).count();
    tracing::info!("dock: the game knows of water at {sure} of {} places", places.len());
    places.sort_by_key(|p| !wet(p));
    let avoid = s.out.iter().find(|o| o.key == key).map(|o| [o.at[0], o.at[1]]);
    places.retain(|p| avoid.is_none_or(|a| flat(p.at, a) > 30.0));
    tracing::info!("dock: {key:08x} called from ({:.0} {:.0}), not at {avoid:.0?}", at[0], at[1]);
    menu::status("Looking for one good spot near you...");
    s.job = Some(Job { key, model, size, places, fixed: false, avoid, probe: None, again: false, phase: Phase::Going { looked: None }, since: now });
}

/// # Safety
/// As `call`, on the script thread.
unsafe fn fee_step(image: usize, inventory: u32, s: &mut State) {
    let Some(j) = s.job.as_mut() else { return };
    match j.phase {
        Phase::Pay(top) => {
            let fee = fee();
            if fee == 0 || menu::free() {
                j.phase = Phase::Paid(top);
            } else if shopmoney::idle() {
                // SAFETY: by contract.
                match unsafe { shopmoney::start(image, inventory, Ask::Charge(fee), "a boat's handling") } {
                    Ok(ticket) => j.phase = Phase::Paying { ticket, top },
                    Err(why) => {
                        tracing::info!("dock: the fee was not asked for: {why}");
                        menu::status_args("Your boat stays at the dock. {0}", &[&why]);
                        s.job = None;
                    }
                }
            }
        }
        Phase::Paying { ticket, top } => {
            let Some(o) = shopmoney::take(ticket) else { return };
            if o.charged() {
                tracing::info!("dock: fee {} taken: cash {} -> {}", money(fee().into()), money(o.before), money(o.after));
                j.phase = Phase::Paid(top);
            } else {
                menu::status_args("Your boat stays at the dock: {0}. Nothing was taken.", &[&o.why()]);
                s.job = None;
            }
        }
        _ => {}
    }
}

/// The fee for taking a boat to storage; then the boat may be fetched.
///
/// # Safety
/// As `call`, on the script thread.
unsafe fn pickup_step(image: usize, inventory: u32, s: &mut State) {
    let Some((key, ticket)) = s.pickup else { return };
    match ticket {
        None if !s.out.iter().any(|o| o.key == key) => {
            s.pickup = None;
            menu::status("That boat is already in storage.");
            return;
        }
        None if fee() == 0 || menu::free() => {}
        None => {
            if shopmoney::idle() {
                // SAFETY: by contract.
                match unsafe { shopmoney::start(image, inventory, Ask::Charge(fee()), "a boat's pickup") } {
                    Ok(t) => s.pickup = Some((key, Some(t))),
                    Err(why) => {
                        tracing::info!("dock: the pickup's fee was not asked for: {why}");
                        s.pickup = None;
                        menu::status_args("Your boat stays where it is. {0}", &[&why]);
                    }
                }
            }
            return;
        }
        Some(t) => {
            let Some(o) = shopmoney::take(t) else { return };
            if !o.charged() {
                s.pickup = None;
                menu::status_args("Your boat stays where it is: {0}. Nothing was taken.", &[&o.why()]);
                return;
            }
            tracing::info!("dock: pickup fee taken: cash {} -> {}", money(o.before), money(o.after));
        }
    }
    s.pickup = None;
    for o in s.out.iter_mut().filter(|o| o.key == key) {
        o.fetch = true;
    }
    tracing::info!("dock: {key:08x} is to be fetched");
    menu::status_args("Pickup arranged. {0} goes to storage once you are off it and clear of it.", &[&name(key)]);
}

/// Far enough from a boat of this length that nobody of his stands on it.
fn clear_of(boat: Pos, him: Pos, size: Hull) -> bool {
    flat([boat[0], boat[1]], [him[0], him[1]]) > size.length + 8.0
}

/// # Safety
/// As `call`.
unsafe fn exists(image: usize, e: Entity) -> bool {
    // SAFETY: by contract.
    e != [0; 2] && unsafe { call(image + DOES_EXIST, &e)[0] } & 0xff != 0
}

/// # Safety
/// As `call`.
unsafe fn driver(image: usize, e: Entity) -> Entity {
    // SAFETY: by contract.
    unsafe {
        if !exists(image, e) {
            return [0; 2];
        }
        let d = call(image + PED_IN_SEAT, &[e[0], e[1], u64::from(u32::MAX)]);
        [d[0], d[1]]
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Look {
    Good(f32),
    /// The sea bed, or the water, does not show (yet).
    Unsure(Option<f32>),
    Bad,
}

/// What a place is like, from the height of its water and of what is under
/// each point of the hull.
fn judge(top: Option<f32>, below: &[Option<f32>], size: Hull) -> Look {
    let Some(top) = top else { return Look::Unsure(None) };
    if below.iter().flatten().any(|&z| z > top - size.depth) {
        Look::Bad
    } else if below.iter().any(|b| b.is_none()) {
        Look::Unsure(Some(top))
    } else {
        Look::Good(top)
    }
}

/// # Safety
/// As `call`.
unsafe fn look(image: usize, s: Shore, size: Hull) -> Look {
    // SAFETY: by contract; rays and the title's own water height.
    unsafe {
        let water = |x: f32, y: f32| [20.0, 120.0].into_iter().find_map(|z| crate::shopphotos::water(image, x, y, z));
        let top = water(s.at[0], s.at[1]);
        let (sin, cos) = s.heading.to_radians().sin_cos();
        let (l, w) = (size.length, size.width);
        // The places are of the sea and its rivers: where the game gives no
        // surface, it is the sea's own height, if the bed is well under it.
        let guessed = top.is_none();
        let top = top.or(Some(0.0));
        let below = [(0.0, 0.0), (l, 0.0), (-l, 0.0), (l, w), (l, -w), (-l, w), (-l, -w), (0.0, w), (0.0, -w)].map(|(f, r): (f32, f32)| {
            let (x, y) = (s.at[0] - sin * f + cos * r, s.at[1] + cos * f + sin * r);
            let t = top?;
            ray(image, [x, y, t + size.height], [x, y, t - 60.0], 1).map(|h| h.1[2])
        });
        let look = judge(top, &below, size);
        if guessed && !matches!(look, Look::Good(_)) {
            return Look::Unsure(None);
        }
        if matches!(look, Look::Good(_) | Look::Unsure(Some(_))) && vehicles_near(image, [s.at[0], s.at[1], top.unwrap_or(0.0)], size.length + 5.0).len() > 0 {
            return Look::Bad;
        }
        look
    }
}

/// # Safety
/// As `call`; each native takes the vehicle and one value.
unsafe fn his(image: usize, e: Entity) {
    // (As the yard boat's: unlocked, and no theft to take.)
    for (native, on) in [(DOORS_LOCKED, 1), (NEEDS_KEYS, 0), (SET_ALARM, 0), (OWNED_BY_PLAYER, 1), (SET_STOLEN, 0)] {
        if image + native != 0 {
            // SAFETY: by contract.
            unsafe { call(image + native, &[e[0], e[1], on]) };
        }
    }
}

/// # Safety
/// As `call`, on the maker thread; only what was made here.
unsafe fn remove(image: usize, e: Entity) {
    // SAFETY: by contract.
    unsafe {
        if exists(image, e) {
            let mut h = e;
            call(image + MISSION_ENTITY, &[e[0], e[1], 1, 1]);
            call(image + DELETE_VEHICLE, &[h.as_mut_ptr() as u64]);
        }
    }
}

/// Ends the call. Once the fee was taken it is given back.
fn give_up(job: &Job, why: &str) {
    let paid = matches!(job.phase, Phase::Paid(_) | Phase::Making { .. }) && fee() > 0 && !menu::free();
    tracing::warn!("dock: {:08x} not put in the water: {why} (fee taken: {paid})", job.key);
    if paid {
        crate::shopsale::owe(fee());
        menu::status_args("Your boat could not be put in the water. You get your {0} back.", &[&money(fee().into())]);
    } else {
        menu::status("There is no clear water for your boat near here. Nothing was taken.");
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
    if now < s.next || s.job.is_none() && s.out.is_empty() && s.away.is_empty() {
        return;
    }
    s.next = now + 250;
    // SAFETY: by contract, throughout.
    unsafe {
        for e in std::mem::take(&mut s.away) {
            if driver(image, e) == [0; 2] {
                remove(image, e);
            }
        }
        s.out.retain(|o| exists(image, o.entity));
        if s.out.iter().any(|o| o.fetch) {
            let him = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
            s.out.retain(|o| {
                let at = unplace(&call(image + GET_COORDS, &[o.entity[0], o.entity[1], 1]));
                if !o.fetch || driver(image, o.entity) != [0; 2] || !clear_of(at, him, water::hull(o.key)) {
                    return true;
                }
                remove(image, o.entity);
                tracing::info!("dock: {:08x} fetched from ({:.0} {:.0})", o.key, at[0], at[1]);
                menu::status_args("{0} is in storage. Call it again any time from the Garage app.", &[&name(o.key)]);
                false
            });
        }
        for o in &mut s.out {
            let e = o.entity;
            o.at = unplace(&call(image + GET_COORDS, &[e[0], e[1], 1]));
            let at_wheel = driver(image, e) == me;
            o.kept.watch(image, e, o.key, now);
            if o.fit.0 != 0 && now >= o.fit.1 {
                fit(image, o, now);
            }
            if at_wheel && !o.boarded {
                o.boarded = true;
                tracing::info!("dock: he took the wheel of {:08x}", o.key);
            }
            if at_wheel && o.held {
                o.held = false;
                call(image + BOAT_ANCHOR, &[e[0], e[1], 0]);
            }
            // Left alone it stays where it is: on its anchor again.
            if driver(image, e) != [0; 2] {
                o.left = None;
            } else if !o.held && now >= *o.left.get_or_insert(now) + 1_500 {
                (o.held, o.left) = (true, None);
                call(image + BOAT_ANCHOR, &[e[0], e[1], 1]);
                tracing::info!("dock: {:08x} left at ({:.0} {:.0}): on its anchor", o.key, o.at[0], o.at[1]);
            }
            // (The game may judge it anew when he comes aboard.)
            if !o.boarded || at_wheel {
                his(image, e);
            }
        }
        let Some(mut job) = s.job.take() else { return };
        let here = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
        match advance(image, native, me, [here[0], here[1]], now, &mut job, &mut s.out) {
            Ok(false) => s.job = Some(job),
            Ok(true) => {
                call(image + MODEL_RELEASE, &[job.model]);
                let far = s.out.last().map_or(0.0, |o| flat([o.at[0], o.at[1]], [here[0], here[1]]));
                let line = if dives(job.key) { "{0} is in the water, {1} m from you. Scuba gear is on the back deck." } else { "{0} is in the water, {1} m from you." };
                menu::status_args(line, &[&name(job.key), &format!("{far:.0}")]);
            }
            Err(why) => {
                call(image + MODEL_RELEASE, &[job.model]);
                give_up(&job, why);
            }
        }
    }
}

/// A dive boat's own parts, with time between for the game to load them.
///
/// # Safety
/// As `maker_tick`.
unsafe fn fit(image: usize, o: &mut Out, now: u64) {
    // SAFETY: by contract; the boat was found to exist in this tick.
    let done = unsafe {
        if o.key == JASONS_BOAT {
            lottest::copy::boat_setup(image, o.entity);
            true
        } else {
            lottest::copy::boat_round(image, o.entity, &mut o.parts)
        }
    };
    o.fit = if done { (0, 0) } else { (1, now + 1_000) };
}

/// A good place moved closer: straight towards him, then towards the shore
/// behind it, as far as the whole hull still has water under it.
///
/// # Safety
/// As `look`.
unsafe fn closer(image: usize, spot: Shore, size: Hull, here: [f32; 2]) -> Shore {
    // SAFETY: by contract.
    let good = |s: Shore| unsafe { matches!(look(image, s, size), Look::Good(_)) };
    let mut best = spot;
    let d = flat(spot.at, here);
    let to_him = [(here[0] - spot.at[0]) / d.max(1.0), (here[1] - spot.at[1]) / d.max(1.0)];
    let (sin, cos) = spot.heading.to_radians().sin_cos();
    for (way, step, most) in [(to_him, 4.0, d - size.length - 6.0), ([sin, -cos], 2.0, 20.0)] {
        let from = best.at;
        let mut k = step;
        while k <= most {
            let next = Shore { at: [from[0] + way[0] * k, from[1] + way[1] * k], ..best };
            if flat(next.at, here) < size.length + 4.0 || !good(next) {
                break;
            }
            best = next;
            k += step;
        }
    }
    best
}

/// The one place it goes to, or none yet. First the known places near
/// enough to be seen; then the water round him, looked at a part at a time;
/// then the same with less under the keel; at last a known place further off.
///
/// # Safety
/// As `look`.
unsafe fn choose(image: usize, here: [f32; 2], job: &mut Job) -> Result<Option<Shore>, &'static str> {
    // SAFETY: by contract, throughout.
    unsafe {
        let size = job.size;
        if job.probe.is_none() {
            let seen = job.places.iter().filter(|p| flat(p.at, here) <= NEAR);
            for &p in seen {
                if matches!(look(image, p, size), Look::Good(_)) {
                    return Ok(Some(p));
                }
            }
            job.probe = Some((round(here, size.length + 5.0, ROUND), 0, false));
        }
        let Some((points, at, shallow)) = job.probe.as_mut() else { return Ok(None) };
        let need = Hull { depth: if *shallow { (size.depth * 0.6).max(0.5) } else { size.depth }, ..size };
        let to = (*at + PART).min(points.len());
        for &p in &points[*at..to] {
            if job.avoid.is_some_and(|a| flat(a, p) < 30.0) || flat(p, here) < size.length + 4.0 {
                continue;
            }
            // Its middle first: one ray.
            let Some(top) = [20.0, 120.0].into_iter().find_map(|z| crate::shopphotos::water(image, p[0], p[1], z)) else { continue };
            if ray(image, [p[0], p[1], top + need.height], [p[0], p[1], top - 60.0], 1).is_none_or(|h| h.1[2] > top - need.depth) {
                continue;
            }
            let found = [0.0f32, 45.0, 90.0, 135.0].map(|heading| Shore { at: p, room: size.length, heading }).into_iter().find(|&s| matches!(look(image, s, need), Look::Good(_)));
            if let Some(s) = found {
                // (`need` is what it was judged by, and will be again.)
                job.size = need;
                return Ok(Some(s));
            }
        }
        *at = to;
        if to < points.len() {
            return Ok(None);
        }
        if !*shallow {
            (*at, *shallow) = (0, true);
            return Ok(None);
        }
        // None round here.
        job.places.iter().copied().find(|p| flat(p.at, here) > NEAR).map(Some).ok_or("no clear water")
    }
}

/// One step; true once the boat is in the water.
///
/// # Safety
/// As `maker_tick`.
unsafe fn advance(image: usize, native: usize, me: Entity, here: [f32; 2], now: u64, job: &mut Job, out: &mut Vec<Out>) -> Result<bool, &'static str> {
    let spot = job.places.first().copied();
    // SAFETY: by contract, throughout.
    unsafe {
        match &mut job.phase {
            Phase::Going { looked } => {
                if call(image + IS_MODEL_IN_CDIMAGE, &[job.model])[0] & 0xff == 0 {
                    return Err("the game has no such boat");
                }
                if job.fixed && spot.is_some_and(|s| flat(s.at, here) > NEAR) {
                    *looked = None;
                    return Ok(false);
                }
                let since = *looked.get_or_insert(now);
                call(image + REQUEST_MODEL, &[job.model]);
                if call(image + MODEL_LOADED, &[job.model])[0] & 0xff == 0 {
                    return if now > since + 20_000 { Err("its model did not load") } else { Ok(false) };
                }
                // The hull as it is, now that the game has it.
                if let Some((lo, hi)) = super::measured_box(image, job.model, 60.0).filter(|_| !job.fixed && job.probe.is_none()) {
                    job.size = Hull {
                        length: hi[1].max(-lo[1]) + 1.0,
                        width: hi[0].max(-lo[0]) + 0.7,
                        depth: (-lo[2]).clamp(0.4, 3.0) + 0.3,
                        height: hi[2].max(2.0) + 2.0,
                    };
                }
                if !job.fixed {
                    let Some(place) = choose(image, here, job)? else { return Ok(false) };
                    job.places = vec![place];
                    (job.fixed, job.probe) = (true, None);
                    job.phase = Phase::Going { looked: None };
                    let far = flat(place.at, here);
                    tracing::info!("dock: {:08x} goes to {place:?}, {far:.0} m off", job.key);
                    if !job.again {
                        menu::status_args("{0} is going in the water {1} m from you. It is on your map and stays there.", &[&name(job.key), &format!("{far:.0}")]);
                    }
                    return Ok(false);
                }
                let Some(spot) = spot else { return Err("no place left") };
                let seen = look(image, spot, job.size);
                let top = match seen {
                    Look::Good(top) => Some(top),
                    Look::Unsure(_) if now < since + LOOK_MS => return Ok(false),
                    // Deep water shows no sea bed.
                    Look::Unsure(top) => top,
                    Look::Bad => None,
                };
                tracing::info!("dock: {spot:?}, {:.0} m off: {seen:?} for {:.1} x {:.1} m", flat(spot.at, here), job.size.length * 2.0, job.size.width * 2.0);
                if let Some(top) = top {
                    if matches!(seen, Look::Good(_)) {
                        job.places[0] = closer(image, spot, job.size, here);
                        tracing::info!("dock: moved closer: {:.0} m off, {:.0} m from the first place", flat(job.places[0].at, here), flat(job.places[0].at, spot.at));
                    }
                    job.phase = Phase::Pay(top);
                } else {
                    // It was chosen from afar: the nearest water to it that
                    // is deep enough, once, and no word of it.
                    if job.again {
                        return Err("no water there, nor round it");
                    }
                    (job.again, job.fixed) = (true, false);
                    job.places.clear();
                    job.probe = Some((round(spot.at, 7.0, 90.0), 0, false));
                    *looked = None;
                }
            }
            Phase::Pay(_) | Phase::Paying { .. } => {}
            Phase::Paid(top) => {
                let Some(spot) = spot else { return Err("no place left") };
                if !spawn_allowed(image) {
                    return if now > job.since + 120_000 { Err("the game has no room for it") } else { Ok(false) };
                }
                let top = *top;
                let (task, pin) = lottest::start_vehicle(image, native, job.model, [spot.at[0], spot.at[1], top, spot.heading]).ok_or("it was not started")?;
                job.phase = Phase::Making { task, pin, since: now, top };
            }
            Phase::Making { task, pin, since, top } => {
                let Some((e, status)) = lottest::poll(image, *task, pin, *since, now) else { return Ok(false) };
                let Some(spot) = spot else { return Err("no place left") };
                if e == [0; 2] {
                    tracing::warn!("dock: made nothing (status {status})");
                    return Err("it was not made");
                }
                let q = place([spot.at[0], spot.at[1], *top + 0.4]);
                let r = place([0.0, 0.0, spot.heading.to_radians()]);
                call(image + MISSION_ENTITY, &[e[0], e[1], 1, 1]);
                call(image + SET_COORDS, &[e[0], e[1], q[0], q[1], 0, 0, 0, 0, 0]);
                call(image + SET_ROTATION, &[e[0], e[1], r[0], r[1], 2, 1]);
                call(image + BOAT_ANCHOR, &[e[0], e[1], 1]);
                his(image, e);
                // The same boat out already, and the oldest over the most.
                let mut i = 0;
                while i < out.len() {
                    let extra = out[i].key == job.key || out.len() - i >= OUT_MOST;
                    if extra && driver(image, out[i].entity) != me {
                        remove(image, out.remove(i).entity);
                    } else {
                        i += 1;
                    }
                }
                let at = unplace(&call(image + GET_COORDS, &[e[0], e[1], 1]));
                tracing::info!("dock: {:08x} put in the water at {at:.1?} (water {top:.2}), {} out", job.key, out.len() + 1);
                out.push(Out { key: job.key, entity: e, at, since: crate::shop::now_ms(), boarded: false, held: true, left: None, fetch: false, parts: Default::default(), kept: Default::default(), fit: if dives(job.key) { (1, now + 500) } else { (0, 0) } });
                return Ok(true);
            }
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SMALL: Hull = Hull { length: 5.0, width: 2.0, depth: 1.0, height: 4.0 };
    const LONG: Hull = Hull { length: 16.0, width: 5.0, depth: 3.0, height: 12.0 };

    #[test]
    fn the_nearest_water_is_near_the_coast_and_has_room() {
        assert_eq!(SHORES.len() % 6, 0);
        assert!(shores().count() > 5_000);
        // Bayside, the Keys trailer, the Dalton marina, Vice Beach.
        for (p, most) in [([-472.0, 1237.0], 1_000.0), ([-2681.0, -6051.0], 200.0), ([-1104.0, -2297.0], 200.0), ([1344.0, 2573.0], 700.0)] {
            for size in [SMALL, LONG] {
                let near = nearest(p, size);
                assert_eq!(near.len(), TRIES);
                assert!(near.windows(2).all(|w| flat(w[0].at, p) <= flat(w[1].at, p)));
                assert!(near.iter().all(|s| s.room >= size.length + 5.0));
                assert!(flat(near[0].at, p) < most, "{p:?} {:?}", flat(near[0].at, p));
            }
        }
        // The coast's map has holes in the middle of town that are no water
        // (one beside the downtown highway was taken for a bay).
        for p in [[-798.0, 1186.0], [-854.0, 1106.0], [-1486.0, 785.0]] {
            assert!(shores().all(|s| flat(s.at, p) > 200.0), "{p:?}");
        }
        // From the middle of the land there is some too, even if far.
        assert!(!nearest([-4220.0, 5564.0], LONG).is_empty());
    }

    #[test]
    fn the_water_round_him_is_looked_at_from_the_nearest_on() {
        let p = round([10.0, -5.0], 10.0, ROUND);
        assert!((800..1_200).contains(&p.len()), "{}", p.len());
        let d: Vec<f32> = p.iter().map(|&q| flat(q, [10.0, -5.0])).collect();
        assert!(d.windows(2).all(|w| w[1] > w[0] - 0.01) && d[0] >= 9.9 && *d.last().unwrap() <= ROUND + 0.1);
    }

    #[test]
    fn a_boat_needs_water_under_all_of_its_hull() {
        let deep = [Some(-6.0); 9];
        assert_eq!(judge(Some(0.0), &deep, SMALL), Look::Good(0.0));
        // One corner over a pier, a beach or a shoal.
        let mut one = deep;
        one[4] = Some(-0.4);
        assert_eq!(judge(Some(0.0), &one, SMALL), Look::Bad);
        one[4] = Some(1.8);
        assert_eq!(judge(Some(0.0), &one, SMALL), Look::Bad);
        // Nothing loaded there yet, or too deep to tell.
        one[4] = None;
        assert_eq!(judge(Some(0.0), &one, SMALL), Look::Unsure(Some(0.0)));
        assert_eq!(judge(None, &deep, SMALL), Look::Unsure(None));
    }

    #[test]
    fn owned_boats_are_kept_with_the_save() {
        let lines = vec!["l lot 50".to_owned(), "dock 1499747f dd431655 1499747f".into()];
        assert_eq!(parse(&lines), [0x1499_747f, 0xdd43_1655]);
        assert!(parse(&["bank has 5".into()]).is_empty());
    }

    #[test]
    fn a_load_ends_what_was_under_way() {
        let mut s = State { generation: 1, owned: vec![7], job: None, out: vec![Out { key: 7, entity: [1, 2], at: [0.0; 3], since: 0, boarded: false, held: true, left: None, fetch: false, parts: Default::default(), kept: Default::default(), fit: (0, 0) }], away: vec![[3, 4]], next: 0, page: 0, pickup: None };
        s.sync(1);
        assert_eq!((s.out.len(), said(&s, 7), said(&s, 8)), (1, "In the water", "At the dock"));
        s.pickup = Some((7, None));
        assert_eq!(said(&s, 7), "Waiting for pickup");
        s.pickup = None;
        s.out[0].fetch = true;
        assert_eq!(said(&s, 7), "Waiting for pickup");
        s.pickup = Some((7, Some(3)));
        s.sync(2);
        assert!(s.pickup.is_none());
        // Not from under his feet.
        assert!(!clear_of([0.0; 3], [LONG.length, 0.0, 1.0], LONG) && clear_of([0.0; 3], [40.0, 0.0, 1.0], LONG));
        assert!(s.out.is_empty() && s.away.is_empty() && s.owned == [7]);
    }
}
