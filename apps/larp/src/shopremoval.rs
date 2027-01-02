//! Explicit removal of one parked vehicle. A catalogue key,
//! a garage bay and the phone's model hash can each describe several cars.
//! The UI retains a complete Candidate through confirmation. Only submit
//! writes to the inventory. Polling never retries or pays out.
//! A vehicle that cannot go now is listed with the reason.
//!
//! A vehicle he called for or drove is in none of his garages: the title moves
//! its item to his personal storage and leaves it there, wherever the vehicle
//! itself stands. Those are listed too, with property and bay 0.

use super::{Item, VEHICLE_SLOTS, call, children, get_item, joaat, player_bays, registration};
use crate::{modsave, shopmoney};
use larp_hle::modules::xgamesave;
use std::time::{Duration, Instant};

type Guid = [u32; 4];
const REMOVED: u32 = 0x2580_f5bb;
const CHANGED: &str = "The vehicle or save changed. Check My Vehicles and select it again.";
const UNCONFIRMED: &str = "Removal unconfirmed. Check My Vehicles before making another request.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Session {
    generation: u64,
    loads: u64,
    player: [u64; 2],
    inventory: u32,
    root: Guid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Candidate {
    pub(crate) spec: u32,
    pub(crate) property: u32,
    pub(crate) bay: usize,
    pub(crate) guid: Guid,
    pub(crate) serial: u32,
    session: Session,
    garage: Guid,
    holder: Guid,
    trunk: Option<Guid>,
}

#[derive(Debug)]
pub(crate) struct Pending {
    selected: Candidate,
    siblings: Vec<Guid>,
    /// What was in it.
    cargo: Vec<Guid>,
    request: u64,
    started: Instant,
    next: Duration,
    verified: bool,
}

// A save load may be noticed before modsave applies the next generation.
// Retain the load counter and the ped as well as the inventory identity.
unsafe fn session(image: usize, original: usize) -> Option<Session> {
    if image == 0 || original == 0 || !modsave::ready() { return None; }
    let generation = modsave::generation();
    let loads = xgamesave::last_load().0;
    // SAFETY: on the same script thread as shop::buy_tick.
    unsafe {
        let me = call(original, &[]);
        let player = [me[0], me[1]];
        if player == [0; 2] { return None; }
        let inventory = call(image + super::INVENTORY_ID_FROM_PED, &player)[0] as u32;
        if !shopmoney::inventory_ready(image, inventory) { return None; }
        let root = shopmoney::top_item(image, inventory)?;
        Some(Session { generation, loads, player, inventory, root })
    }
}

fn same_item(a: Item, b: Item) -> bool {
    a.guid == b.guid && a.id == b.id && a.parent == b.parent && a.slot == b.slot && a.count == b.count
}

/// Its trunk, if it has one. What is in it goes with the vehicle, stash bags
/// too (the owner's wish, 2026-12-22); the page says so first.
fn trunk_of(vehicle: Guid, kids: &[Item]) -> Option<Guid> {
    kids.iter().find(|k| k.parent == vehicle && k.slot == joaat(b"slotid_trunk")).map(|k| k.guid)
}

/// The state of a vehicle that is out in the world (with 0x40, 0x20 or
/// nothing more: seen on his driven cars).
const OUT: u64 = 0x800;

/// One vehicle in this bay and not out. The game's own cars do not all have
/// the state PandaMart gives its own (0x60), nor name their garage in their
/// data: ten of the owner's stood in their bays and read as not parked
/// (2026-12-22). The bay is the inventory's word, checked by the caller.
fn stands_here(item: Item, property: u32, data: &[u64; 14]) -> bool {
    property != 0 && item.count == 1 && item.guid[2..] != [0; 2] && data[4] >> 32 & OUT == 0
}

/// Whether PandaMart sold it, whatever state the game has put it in since.
fn sold_here(item: Item, property: u32, data: &[u64; 14]) -> bool {
    let mut data = *data;
    data[4] = (data[4] & 0xffff_ffff) | u64::from(registration::PARKED) << 32;
    registration::parked_purchase(item, property, &data)
}

/// The state of a vehicle that cannot go, once per vehicle and state.
fn note_state(item: Item, property: u32, data: &[u64; 14]) {
    static SEEN: std::sync::Mutex<Vec<(u32, u64)>> = std::sync::Mutex::new(Vec::new());
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if data[4] >> 32 != u64::from(registration::PARKED) && seen.len() < 60 && !seen.contains(&(item.guid[3], data[4])) {
        seen.push((item.guid[3], data[4]));
        tracing::info!("sale: spec {:08x} in {property:08x} slot {:08x}: data {data:x?}", item.id, item.slot);
    }
}

/// Its trunk, if it has one; or why it cannot go now.
unsafe fn eligible(image: usize, inv: u32, item: Item, property: u32) -> Result<Option<Guid>, &'static str> {
    // SAFETY: read the exact GUID in the current player's loaded inventory.
    unsafe {
        crate::shopvalet::vehicle_model(item.id).ok_or("VC Network does not deal in this model.")?;
        if !get_item(image, inv, item.guid).is_some_and(|v| same_item(item, v)) { return Err("The garage is changing."); }
        let data = super::data_of(image, inv, item.guid).ok_or("The game has no papers for it.")?;
        note_state(item, property, &data);
        if data[4] >> 32 & OUT != 0 { return Err(OUT_NOW); }
        if !stands_here(item, property, &data) { return Err("The game's record of it is not complete."); }
        let mut key = [0u32; 8];
        key[..4].copy_from_slice(&item.guid);
        if call(image + registration::IS_PERSONAL, &[u64::from(inv), key.as_ptr() as u64])[0] & 255 != 0 {
            return Err(OUT_NOW);
        }
        Ok(trunk_of(item.guid, &children(image, inv, item.guid)))
    }
}

/// As `eligible`, for one in his personal storage. That it is not near him in
/// the world is checked at the sale (`nearby`). Its data names no property, so
/// `data_of`, for garages, gives nothing for it: every one of them was refused
/// (2026-12-22).
unsafe fn eligible_personal(image: usize, inv: u32, item: Item) -> Result<Option<Guid>, &'static str> {
    // SAFETY: as in `eligible`.
    unsafe {
        if !get_item(image, inv, item.guid).is_some_and(|v| same_item(item, v)) { return Err("The garage is changing."); }
        if item.count != 1 || item.guid[2..] == [0; 2] || super::vehicle_data(image, inv, item.guid).is_none() {
            return Err("The game's record of it is not complete.");
        }
        Ok(trunk_of(item.guid, &children(image, inv, item.guid)))
    }
}

/// The vehicles of the catalogue anywhere in the inventory that are not
/// listed: where they are, in the log, once each.
unsafe fn note_others(image: usize, inv: u32, root: Guid, listed: &[Found]) {
    static SEEN: std::sync::Mutex<Vec<Guid>> = std::sync::Mutex::new(Vec::new());
    static NEXT: std::sync::Mutex<Option<Instant>> = std::sync::Mutex::new(None);
    let mut next = NEXT.lock().unwrap_or_else(|e| e.into_inner());
    if next.is_some_and(|t| Instant::now() < t) { return; }
    *next = Some(Instant::now() + Duration::from_secs(120));
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    let mut open = vec![(root, String::new(), 0)];
    let mut looked = 0;
    while let Some((guid, path, depth)) = open.pop() {
        looked += 1;
        if looked > 3000 { break; }
        // SAFETY: by contract; reads only.
        for c in unsafe { children(image, inv, guid) } {
            if crate::shopvalet::vehicle_model(c.id).is_some() || crate::shopvalet::other_name(c.id).is_some() {
                if listed.iter().any(|f| f.guid == c.guid) || seen.contains(&c.guid) || seen.len() > 80 { continue; }
                seen.push(c.guid);
                // SAFETY: as above.
                let data = unsafe { super::vehicle_data(image, inv, c.guid) };
                tracing::info!("sale: not listed: spec {:08x} guid {:08x?} slot {:08x} count {} at{path}: data {data:x?}", c.id, c.guid, c.slot, c.count);
            } else if depth < 6 && c.id != shopmoney::CASH {
                open.push((c.guid, format!("{path} {:08x}/{:08x}", c.id, c.slot), depth + 1));
            }
        }
    }
}

fn sorted(mut rows: Vec<Candidate>) -> Result<Vec<Candidate>, String> {
    rows.sort_by_key(|c| (c.property, c.bay, c.guid));
    for (i, car) in rows.iter().enumerate() {
        if rows[..i].iter().any(|other| other.guid == car.guid
            || (other.spec, other.property, other.bay, other.serial) == (car.spec, car.property, car.bay, car.serial)) {
            return Err("Two vehicle records could not be distinguished. Nothing was removed.".into());
        }
    }
    Ok(rows)
}

/// A vehicle in one of his bays: what can be removed, or why it cannot.
pub(crate) struct Found {
    pub(crate) spec: u32,
    pub(crate) property: u32,
    pub(crate) bay: usize,
    pub(crate) guid: Guid,
    pub(crate) ours: bool,
    /// Something is in it.
    pub(crate) cargo: bool,
    pub(crate) car: Result<Candidate, &'static str>,
}

pub(crate) const OUT_NOW: &str = "It is out. Park it first.";
pub(crate) const NOT_YET: &str = "Wait for your save to load.";
pub(crate) const IMPOUNDED: &str = "The police have it. Get it back at the impound.";

/// The police impounds, by the game's own names; one it has no name for here
/// is an impound all the same (`scan` goes by what holds the vehicle).
pub(crate) fn impound(property: u32) -> Option<&'static str> {
    const ALL: [(u32, &str); 7] = [
        (joaat(b"property_impound_key_lento"), "Key Lento Police Impound"), (joaat(b"property_impound_vice_dale"), "Vice-Dale Police Impound"),
        (joaat(b"property_impound_vice_beach"), "Vice Beach Police Impound"), (joaat(b"property_impound_vice_city"), "Vice City Police Impound"),
        (joaat(b"property_impound_hamlet"), "Hamlet Police Impound"), (joaat(b"property_impound_capri"), "Capri Police Impound"),
        (joaat(b"property_impound_leonard"), "Leonard County Sheriff Impound"),
    ];
    ALL.iter().find(|p| p.0 == property).map(|p| p.1)
}

/// Read on demand. A zero spec selects every catalogue vehicle.
///
/// # Safety
/// Call on the shop's script thread with its image and original PLAYER_PED_ID.
pub(crate) unsafe fn scan(image: usize, original: usize, spec: u32) -> Result<Vec<Found>, String> {
    let Some(s) = (unsafe { session(image, original) }) else { return Err(NOT_YET.into()) };
    if [super::GET_ITEM, super::ITEM_CHILD, super::FULL_DATA, registration::IS_PERSONAL, super::REMOVE_REQUEST]
        .iter().any(|&address| image + address == 0) {
        return Err("Vehicle removal is unavailable on this build.".into());
    }
    let inv = s.inventory;
    let mut rows = Vec::new();
    // SAFETY: same two collections as registration::Watch. Walk them from
    // this player's current root, without trusting a remembered garage.
    unsafe {
        for collection in children(image, inv, s.root) {
            if collection.parent != s.root || collection.slot != 0x7802_a00f
                || !matches!(collection.id, 0xbad2_e902 | super::SECOND_COLLECTION) { continue; }
            for property in children(image, inv, collection.guid) {
                if property.parent != collection.guid || property.id == 0 { continue; }
                for holder in children(image, inv, property.guid) {
                    if holder.parent != property.guid || holder.slot != joaat(b"slotid_garage_container") { continue; }
                    for garage in children(image, inv, holder.guid) {
                        if garage.parent != holder.guid { continue; }
                        // The police have what he lost on the run (a Rhino, the
                        // owner's log, 2026-12-25): listed, neither called nor sold.
                        if holder.id == joaat(b"garage_container_impound") {
                            for item in children(image, inv, garage.guid) {
                                let his = crate::shopvalet::vehicle_model(item.id).is_some() || crate::shopvalet::other_name(item.id).is_some();
                                if item.parent != garage.guid || (spec != 0 && item.id != spec) || !his { continue; }
                                rows.push(Found { spec: item.id, property: property.id, bay: 0, guid: item.guid, ours: false, cargo: false, car: Err(IMPOUNDED) });
                            }
                            continue;
                        }
                        let Some(n) = player_bays(holder.slot, &garage) else { continue };
                        for item in children(image, inv, garage.guid) {
                            if item.parent != garage.guid || (spec != 0 && item.id != spec) { continue; }
                            let Some(slot) = VEHICLE_SLOTS[..n].iter().position(|&v| v == item.slot) else { continue };
                            let car = eligible(image, inv, item, property.id).map(|trunk| Candidate {
                                session: s, spec: item.id, property: property.id, bay: slot + 1,
                                guid: item.guid, serial: registration::serial(item.guid[3]),
                                garage: garage.guid, holder: holder.guid, trunk,
                            });
                            let ours = super::data_of(image, inv, item.guid).is_some_and(|d| sold_here(item, property.id, &d));
                            rows.push(Found { spec: item.id, property: property.id, bay: slot + 1, guid: item.guid, ours, cargo: !contents(image, inv, item.guid).is_empty(), car });
                        }
                    }
                }
            }
        }
        let storage = super::personal_storage();
        // His storage, and the holders beside it in the same store: the title
        // had an Elegy of the 7th Avenue Garage in one of them (2026-12-22).
        let places: Vec<Item> = get_item(image, inv, storage).filter(|g| g.guid == storage)
            .map(|own| children(image, inv, own.parent).into_iter().filter(|c| c.parent == own.parent).collect()).unwrap_or_default();
        for own in places {
            for item in children(image, inv, own.guid) {
                if item.parent != own.guid || (spec != 0 && item.id != spec) { continue; }
                let deals = crate::shopvalet::vehicle_model(item.id).is_some();
                // (The title keeps vehicles of the story in there that are not
                // his: a Dominator Buggy, 2026-12-25. Its own count of what he
                // owns, which Scooter Bros goes by, does not have those.)
                let ours = super::vehicle_data(image, inv, item.guid).is_some_and(|d| registration::personal_purchase(item, &d));
                let known = deals || crate::shopvalet::other_name(item.id).is_some();
                if !known || !ours && (!deals || crate::shopvalet::story_model(item.id)) && !counted(image, inv, item.id) {
                    note_story(item.id);
                    continue;
                }
                let car = if deals { eligible_personal(image, inv, item) } else { Err("VC Network does not deal in this model.") }.map(|trunk| Candidate {
                    session: s, spec: item.id, property: 0, bay: 0, guid: item.guid,
                    serial: registration::serial(item.guid[3]), garage: own.guid, holder: own.parent, trunk,
                });
                rows.push(Found { spec: item.id, property: 0, bay: 0, guid: item.guid, ours, cargo: !contents(image, inv, item.guid).is_empty(), car });
            }
        }
        if spec == 0 { note_others(image, inv, s.root, &rows); }
        if session(image, original) != Some(s) { return Err(CHANGED.into()); }
    }
    sorted(rows.iter().filter_map(|f| f.car.ok()).collect())?;
    rows.sort_by_key(|f| (f.property, f.bay, f.guid));
    Ok(rows)
}

/// Whether the game counts one among what he owns.
///
/// # Safety
/// As `scan`.
unsafe fn counted(image: usize, inv: u32, id: u32) -> bool {
    // SAFETY: by contract; reads only.
    unsafe { call(image + super::COUNT_WITH_ITEMID, &[u64::from(inv), u64::from(id), 0])[0] as i64 > 0 }
}

/// A vehicle in his storage that is not his: its name in the log, once.
fn note_story(id: u32) {
    static SEEN: std::sync::Mutex<Vec<u32>> = std::sync::Mutex::new(Vec::new());
    let Some(name) = crate::shopvalet::other_name(id).or_else(|| crate::shopvalet::story_name(id)) else { return };
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if !seen.contains(&id) {
        seen.push(id);
        tracing::info!("garage: {name} ({id:08x}) is in his storage, but the game does not count it as his: not listed");
    }
}

/// The things in the vehicle's trunk and other containers.
///
/// # Safety
/// As `scan`.
unsafe fn contents(image: usize, inv: u32, vehicle: Guid) -> Vec<Guid> {
    // SAFETY: by contract; reads only.
    unsafe { children(image, inv, vehicle).iter().flat_map(|k| children(image, inv, k.guid)).map(|c| c.guid).collect() }
}

fn siblings(selected: Candidate, items: &[Item]) -> Option<Vec<Guid>> {
    let mut others = Vec::new();
    let mut found = false;
    // (In personal storage, bay 0, a vehicle's slot says nothing.)
    let slot = match selected.bay {
        0 => None,
        bay => Some(*VEHICLE_SLOTS.get(bay - 1)?),
    };
    for v in items {
        if v.parent != selected.garage { return None; }
        if v.guid == selected.guid {
            if found || v.id != selected.spec || slot.is_some_and(|slot| v.slot != slot) || v.count != 1 { return None; }
            found = true;
        } else {
            others.push(v.guid);
        }
    }
    others.sort_unstable();
    found.then_some(others)
}

// Physical vehicle handles can differ in their first two GUID words.
// Only the selected vehicle itself, live in the world, is in the way. Another
// of its model with no tie is traffic: it blocked a jet ski's sale by the
// water (2026-12-22).
fn conflict(selected: Candidate, (owner, guid): (u32, Guid)) -> bool {
    owner == selected.session.inventory && guid[2..] == selected.guid[2..]
}

unsafe fn nearby(image: usize, selected: Candidate) -> bool {
    let Some(model) = crate::shopvalet::vehicle_model(selected.spec) else { return true };
    if image + super::GET_ENTITY_COORDS == 0 { return true; }
    let [a, b] = selected.session.player;
    // SAFETY: the caller has checked the current player on this script tick.
    let p = unsafe { call(image + super::GET_ENTITY_COORDS, &[a, b, 1]) };
    let at = [f32::from_bits(p[0] as u32), f32::from_bits((p[0] >> 32) as u32), f32::from_bits(p[1] as u32)];
    if !at.iter().all(|v| v.is_finite()) || crate::shoprooms::vehicle_within(image, at, 100.).is_none() {
        return true;
    }
    for (world_model, _, entry) in crate::shoprooms::vehicles_near(image, at, 100.) {
        if !registration::same_model(selected.spec, model, world_model) { continue; }
        // SAFETY: a live vehicle pool entry on this script tick, as in delivery.
        let handle = unsafe { crate::shoprooms::entity_handle(image, entry) };
        // (One that cannot be read is not this one: its record says it is not out.)
        if handle != [0; 2] && conflict(selected, unsafe { crate::shoprooms::lot::tie(image, handle) }) { return true; }
    }
    false
}

/// Only after a separate confirmation for the exact selected row. The
/// caller owns one Pending and suspends new requests until poll completes.
///
/// # Safety
/// Same as scan. Call outside the shop's purchase locks.
pub(crate) unsafe fn submit(image: usize, original: usize, selected: Candidate) -> Result<Pending, String> {
    if !super::BUY.try_lock().is_ok_and(|b| b.is_none()) || !super::HOUSE.try_lock().is_ok_and(|h| h.is_none())
        || !super::PREPAY.try_lock().is_ok_and(|p| p.is_none()) || !shopmoney::idle() {
        return Err("Finish the current purchase first.".into());
    }
    // SAFETY: fresh read on the script thread, followed by one request
    // for one unit of the selected item. No world entity is deleted here.
    unsafe {
        let s = selected.session;
        if session(image, original) != Some(s) { return Err(CHANGED.into()); }
        if nearby(image, selected) {
            return Err("It stands near you. Go a block away from it and sell it from there.".into());
        }
        if !scan(image, original, selected.spec)?.iter().any(|f| f.car == Ok(selected)) { return Err(CHANGED.into()); }
        let items = children(image, s.inventory, selected.garage);
        let Some(siblings) = siblings(selected, &items) else { return Err(CHANGED.into()) };
        if session(image, original) != Some(s) { return Err(CHANGED.into()); }
        let cargo = contents(image, s.inventory, selected.guid);
        // (Its tie to the inventory may go with the item: looked for before.)
        crate::shoprooms::mine::selling(image, s.inventory, selected.spec, selected.guid);
        let args = super::remove_struct(selected.spec, selected.guid, 1, REMOVED);
        let request = call(image + super::REMOVE_REQUEST, &[u64::from(s.inventory), args as u64])[0] & 0xffff_ffff;
        if request == 0 { return Err("The game refused the removal request.".into()); }
        tracing::info!("shop removal: confirmed spec {:08x} GUID {:08x?} request {request:#x}", selected.spec, selected.guid);
        Ok(Pending { selected, siblings, cargo, request, started: Instant::now(), next: Duration::ZERO, verified: false })
    }
}

fn remaining_match(selected: Candidate, siblings: &[Guid], items: &[Item]) -> bool {
    if items.len() != siblings.len() || items.iter().any(|v| v.parent != selected.garage || v.guid == selected.guid) {
        return false;
    }
    let mut remaining: Vec<_> = items.iter().map(|v| v.guid).collect();
    remaining.sort_unstable();
    remaining == siblings
}

/// Read-only completion check. Requests often disappear before polling
/// (lot runs 918, 919, 923–925). Require two consistent inventory reads.
///
/// # Safety
/// Same as scan. Discard the pending value once a result is returned.
pub(crate) unsafe fn poll(image: usize, original: usize, pending: &mut Pending) -> Option<Result<(), String>> {
    let elapsed = pending.started.elapsed();
    if elapsed < pending.next { return None; }
    pending.next = elapsed + Duration::from_millis(150);
    let car = pending.selected;
    let s = car.session;
    // SAFETY: never use a request handle in another inventory or save.
    unsafe {
        if session(image, original) != Some(s) { return Some(Err(UNCONFIRMED.into())); }
        let inv = s.inventory;
        let state = shopmoney::request_end(image, inv, pending.request).map(|v| v.0);
        let ended = state == Some(5) || (state.is_none() && elapsed >= Duration::from_millis(1500));
        if state == Some(6) { return Some(Err("The game refused the removal request.".into())); }
        let gone = ended && get_item(image, inv, car.garage).is_some_and(|g| g.guid == car.garage && g.parent == car.holder)
            && get_item(image, inv, car.guid).is_none()
            && car.trunk.is_none_or(|g| get_item(image, inv, g).is_none())
            && remaining_match(car, &pending.siblings, &children(image, inv, car.garage))
            && session(image, original) == Some(s);
        if gone && pending.verified {
            let left = pending.cargo.iter().filter(|&&g| get_item(image, inv, g).is_some()).count();
            tracing::info!("shop removal: verified spec {:08x} GUID {:08x?}; {} things were in it, {left} still there", car.spec, car.guid, pending.cargo.len());
            return Some(Ok(()));
        }
        pending.verified = gone;
    }
    if elapsed < Duration::from_secs(10) { return None; }
    // Another vehicle may have come or gone meanwhile, which the strict check
    // above does not allow. This one gone from the same save is what counts.
    // SAFETY: as above.
    let gone = unsafe { get_item(image, s.inventory, car.guid).is_none() && session(image, original) == Some(s) };
    Some(if gone { Ok(()) } else { Err(UNCONFIRMED.into()) })
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAZER: u32 = 0x97f0_1789;
    const BMX: u32 = 0x45b7_21d7;

    fn row(spec: u32, low: u32) -> Candidate {
        Candidate {
            spec, property: 99, bay: 1, guid: [0x8000_0000, 0, 5, low],
            serial: registration::serial(low), garage: [2; 4], holder: [3; 4], trunk: None,
            session: Session { generation: 1, loads: 7, player: [4; 2], inventory: 0xc000_0003, root: [1; 4] },
        }
    }

    fn item(c: Candidate) -> Item {
        Item { guid: c.guid, id: c.spec, parent: c.garage, slot: VEHICLE_SLOTS[c.bay - 1], count: 1 }
    }

    #[test]
    fn old_aircraft_and_bicycles_need_their_own_parked_registration() {
        for spec in [LAZER, BMX] {
            let car = row(spec, 53);
            let vehicle = item(car);
            let data = super::super::purchase_data(1, vehicle.slot, 53, car.property);
            assert!(registration::parked_purchase(vehicle, car.property, &data));
            assert!(!registration::parked_purchase(item(row(spec, 54)), car.property, &data));
            assert!(!registration::parked_purchase(vehicle, car.property + 1, &data));
            assert!(!registration::parked_purchase(Item { count: 2, ..vehicle }, car.property, &data));
            assert!(!registration::parked_purchase(Item { slot: VEHICLE_SLOTS[1], ..vehicle }, car.property, &data));
            for flags in [0u64, 0x20, 0x860, 0xffff] {
                let mut changed = data;
                changed[4] = flags << 32;
                assert!(!registration::parked_purchase(vehicle, car.property, &changed));
            }
        }
    }

    #[test]
    fn the_games_own_vehicle_sells_unless_it_is_out() {
        let car = row(BMX, 53);
        let vehicle = item(car);
        let mut data = super::super::purchase_data(1, vehicle.slot, 53, car.property);
        // Its serial is the game's, not the shop's scheme.
        data[2] = 0x1234 << 32;
        assert!(!sold_here(vehicle, car.property, &data) && stands_here(vehicle, car.property, &data));
        assert!(!stands_here(vehicle, 0, &data));
        assert!(!stands_here(Item { count: 2, ..vehicle }, car.property, &data));
        for (flags, here) in [(0u64, true), (0x20, true), (0x40, true), (0x60, true), (0x800, false), (0x840, false), (0x860, false), (0xffff, false)] {
            let mut other = data;
            other[4] = flags << 32;
            assert_eq!(stands_here(vehicle, car.property, &other), here, "{flags:#x}");
        }
        // PandaMart's own stays PandaMart's in another state of the game's.
        let mut ours = super::super::purchase_data(1, vehicle.slot, 53, car.property);
        ours[4] = 0x40 << 32;
        assert!(sold_here(vehicle, car.property, &ours));
    }

    #[test]
    fn confirmation_is_bound_to_one_copy_and_one_save() {
        fn send<T: Send>() {}
        send::<Candidate>();
        send::<Pending>();
        let a = row(BMX, 12);
        let b = row(BMX, 13);
        assert!(conflict(a, (a.session.inventory, [0, 0, 5, 12])));
        assert!(!conflict(a, (0, [0; 4])));
        assert!(!conflict(a, (a.session.inventory, b.guid)));
        assert!(!conflict(a, (0xc000_0002, b.guid)));
        let c = Candidate { property: 98, ..row(LAZER, 15) };
        let d = Candidate { bay: 2, ..row(BMX, 11) };
        let rows = sorted(vec![d, b, c, a]).unwrap();
        assert_eq!(rows, [c, a, b, d]);
        assert!(sorted(vec![a, a]).is_err());
        assert!(sorted(vec![a, Candidate { guid: [0x8000_0000, 0, 6, 12], ..a }]).is_err());
        for session in [
            Session { generation: 2, ..a.session },
            Session { loads: 8, ..a.session },
            Session { inventory: 0xc000_0002, ..a.session },
            Session { player: [5; 2], ..a.session },
        ] {
            assert!(!rows.contains(&Candidate { session, ..a }));
        }
        let keep = siblings(a, &[item(b), item(a), item(d)]).unwrap();
        assert!(remaining_match(a, &keep, &[item(d), item(b)]));
        assert!(!remaining_match(a, &keep, &[item(a), item(d)]));
        assert!(!remaining_match(a, &keep, &[item(b)]));
        assert!(siblings(a, &[item(b), item(a), item(a)]).is_none());
        assert!(siblings(a, &[item(b), item(d)]).is_none());
        // One in personal storage, whatever its slot, beside other things.
        let own = Candidate { property: 0, bay: 0, ..a };
        let there = Item { slot: 0x1234, ..item(a) };
        let keep = siblings(own, &[there, item(b)]).unwrap();
        assert!(remaining_match(own, &keep, &[item(b)]) && !remaining_match(own, &keep, &[there, item(b)]));
        assert!(siblings(a, &[there, item(b)]).is_none());
    }

    #[test]
    fn the_trunk_is_known_by_its_slot_and_its_vehicle() {
        let car = row(LAZER, 1);
        let trunk = Item {
            guid: [0x8000_0000, 0, 5, 2], parent: car.guid, id: 0x3705_5c7c,
            slot: 0x23c5_38be, count: 1,
        };
        assert_eq!(trunk_of(car.guid, &[]), None);
        assert_eq!(trunk_of(car.guid, &[Item { slot: 0, ..trunk }, trunk]), Some(trunk.guid));
        assert_eq!(trunk_of(car.guid, &[Item { parent: [9; 4], ..trunk }]), None);
    }
}
