//! Clothing owned by the active protagonist, through paid home wardrobes.
//! No extra save data. The deed and fixture already belong to the current save,
//! and the game owns both the clothing and its equipped state.

use super::{Addr, INVENTORY_ID_FROM_PED, IS_PED_ON_FOOT, NOTICE, PROMPT_AT, Source, call};
use crate::shop::{Item, children};
use crate::shopentry::BELVILLE;
use crate::shopprompt;
use larp_hle::settings::shop as controls;
use std::sync::{LazyLock, Mutex};

const CHARACTER: Addr = Addr(0x450_0a90);
const GET_ITEM: Addr = Addr(0x3e8_a4b0);
const ITEM_INFO: Addr = Addr(0x3e8_cf10);
const EQUIP: Addr = Addr(0x3e8_9dc0);
const SET_ENTITY_HEADING: Addr = Addr(0x3c1_3b80);
const WEARABLE: u32 = 0xc228_6f01; // named clothing in item survey 180
const DEFAULT_SLOT: Addr = Addr(0x3e8_d4c0);
const CLOSET: u32 = 0x350b_cc77;
const JASON_BODY: u32 = 0x28b9_713f;
const LUCIA_BODY: u32 = 0xf318_83a7;

type Guid = [u32; 4];

struct Garment {
    item: Item,
    name: String,
    kind: &'static str,
}

/// The kinds of clothes in the order Up and Down go through them.
const KINDS: [(&str, &str); 5] = [
    ("top", "Tops"),
    ("outerwear", "Jackets"),
    ("bottoms", "Bottoms"),
    ("shoes", "Shoes"),
    ("accessory", "Accessories"),
];

fn rank(kind: &str) -> usize {
    KINDS.iter().position(|k| k.0 == kind).unwrap_or(KINDS.len())
}

/// Clothes being put on the player to look at. Nothing is equipped.
struct Try {
    item: u32,
    sent: u64,
    refreshed: bool,
}

/// The original clothes on their way back.
#[derive(Default)]
struct Closing {
    since: u64,
    sent: Option<u64>,
    tries: u8,
}

struct Menu {
    home: u32,
    ped: [u64; 2],
    generation: u64,
    inventory: u32,
    body: u32,
    /// Sorted by kind, so each kind is one run of the list.
    items: Vec<Garment>,
    selected: usize,
    label: String,
    since: u64,
    requested: Option<u64>,
    visual: Option<u64>,
    refreshed: bool,
    /// What he had on when the wardrobe opened, or since the last A.
    original: Option<Vec<visual::Pair>>,
    moved: Option<u64>,
    trying: Option<Try>,
    shown: Option<u32>,
    accept: bool,
    closing: Option<Closing>,
    note: Option<(&'static str, u64)>,
    view: View,
}

/// Wait this long on a choice before trying it on, so that going quickly
/// through the list does not load every piece.
const SETTLE_MS: u64 = 350;
const IDLE_MS: u64 = 60_000;

/// The run of the list with the same kind as `i`.
fn run_of(kinds: &[&str], i: usize) -> std::ops::Range<usize> {
    let first = kinds.iter().position(|k| *k == kinds[i]).unwrap_or(0);
    first..first + kinds.iter().filter(|k| **k == kinds[i]).count()
}

/// The choice after a press: Left and Right within the kind, Up and Down to
/// the first piece of the kind before or after.
fn moved_to(kinds: &[&str], i: usize, key: u32) -> usize {
    let run = run_of(kinds, i);
    if key & controls::CHOOSE_LEFT != 0 {
        if i == run.start { run.end - 1 } else { i - 1 }
    } else if key & controls::CHOOSE_RIGHT != 0 {
        if i + 1 == run.end { run.start } else { i + 1 }
    } else if key & controls::CHOOSE_DOWN != 0 {
        run.end % kinds.len()
    } else if key & controls::CHOOSE_UP != 0 {
        let before = if run.start == 0 { kinds.len() - 1 } else { run.start - 1 };
        run_of(kinds, before).start
    } else {
        i
    }
}

type View = ([[f32; 3]; 4], [f32; 3]);

/// The camera's places, best first, and what it looks at: the player from
/// the room's side of the wardrobe, who faces it.
fn view(heading: f32, pos: [f32; 3]) -> View {
    let place = |turn: f32, far: f32| {
        let (s, c) = (heading + turn).to_radians().sin_cos();
        [pos[0] + far * s, pos[1] - far * c, pos[2] + 0.35]
    };
    ([place(0.0, 2.4), place(30.0, 2.4), place(-30.0, 2.4), place(55.0, 2.2)], [pos[0], pos[1], pos[2] - 0.05])
}

static CAMERA: Mutex<Option<(View, std::time::Instant)>> = Mutex::new(None);

/// The set camera while the wardrobe is open (drawn by the rooms' maker
/// thread, as the bed's). It lapses by itself if the wardrobe stops asking.
pub(super) fn camera() -> Option<View> {
    CAMERA.lock().unwrap_or_else(|e| e.into_inner()).as_ref()
        .filter(|c| c.1.elapsed().as_millis() < 1500).map(|c| c.0)
}

fn show(view: Option<View>) {
    *CAMERA.lock().unwrap_or_else(|e| e.into_inner()) = view.map(|v| (v, std::time::Instant::now()));
}

#[path = "shoplook.rs"]
mod visual;

static MENU: Mutex<Option<Menu>> = Mutex::new(None);

pub(super) fn reset() {
    show(None);
    if MENU
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take()
        .is_some()
    {
        controls::set_chooser(false);
        shopprompt::offer(Source::Home, None);
    }
}

// The model origin is the back edge. Only offer the prompt on the
// clothes side of the wardrobe, within the current home's floor.
/// Homes with a wardrobe of their own, nothing to buy: the floor where he
/// stands, the way the room is (as a wardrobe's heading) and its door.
/// The trailer's: the cabinet door on the south wall that the door survey of
/// 2026-12-21 found at (-2680.15 -6053.14 4.37). The camera looks across
/// the room at an angle, as it is only 3.6 m deep there.
const CLOSETS: [(u32, [f32; 3], f32, [f32; 3]); 1] = [
    (crate::shopentry::KEYS_TRAILER, [-2680.20, -6052.35, 3.06], 150.0, [-2680.15, -6053.00, 4.20]),
];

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
        return ((pos[0] - at[0]).hypot(pos[1] - at[1]) < 1.0 && (at[2]..at[2] + 2.0).contains(&pos[2]))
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
        && (pos[0] - front[0]).hypot(pos[1] - front[1]) < 1.35)
        .then_some((home, back, front))
}

fn body_for(character: u32) -> Option<u32> {
    // VI_GET_PLAYER_CHARACTER_HASH, as measured in shopfitness.rs.
    match character {
        0x072b_3ff4 => Some(JASON_BODY),
        0xd058_819f => Some(LUCIA_BODY),
        _ => None,
    }
}

fn matches_body(ids: impl Iterator<Item = u32>, body: u32) -> bool {
    let mut matches = ids.filter(|id| matches!(*id, JASON_BODY | LUCIA_BODY));
    matches.next() == Some(body) && matches.next().is_none()
}

fn allowed(item: &Item, wardrobe: Guid, category: u32) -> bool {
    item.parent == wardrobe
        && item.count > 0
        && item.guid[0] == 0x8000_0000
        && !matches!(item.id, 0 | JASON_BODY | LUCIA_BODY)
        && category == WEARABLE
}

#[path = "shopgarments.rs"]
mod catalog;

// The title stores outfit placeholders, story uniforms and even some
// incompatible cuts under the same parent as ordinary owned clothing.
// Match numeric IDs and protagonist independently of the UI language.
fn clothing_kind(body: u32, id: u32) -> Option<&'static str> {
    catalog::GARMENTS
        .iter()
        .find(|(allowed, _, ids)| *allowed == body && ids.binary_search(&id).is_ok())
        .map(|(_, kind, _)| *kind)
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

/// # Safety
/// On the shop script tick with the live player inventory. Both characters
/// can be present, so refuse ambiguous or absent body markers.
unsafe fn clothes(image: usize, inv: u32, body: u32) -> Option<(Guid, Vec<Item>)> {
    // SAFETY: the read helpers use inventory GUIDs obtained on this tick.
    unsafe {
        let top = crate::shopmoney::top_item(image, inv)?;
        let mut found = None;
        for actor in children(image, inv, top)
            .into_iter()
            .filter(|i| i.id == 0x4f31_c2d3 && i.parent == top)
        {
            for closet in children(image, inv, actor.guid)
                .into_iter()
                .filter(|i| i.id == CLOSET && i.parent == actor.guid)
            {
                let items = children(image, inv, closet.guid);
                tracing::info!(
                    "home wardrobe: slot {:08x}, {} entries, body markers {:x?}",
                    actor.slot,
                    items.len(),
                    items
                        .iter()
                        .filter_map(|i| matches!(i.id, JASON_BODY | LUCIA_BODY).then_some(i.id))
                        .collect::<Vec<_>>()
                );
                if matches_body(
                    items
                        .iter()
                        .filter(|i| i.parent == closet.guid)
                        .map(|i| i.id),
                    body,
                ) {
                    if found.is_some() {
                        return None;
                    }
                    found = Some((closet.guid, items));
                }
            }
        }
        found
    }
}

/// # Safety
/// As clothes. Item-info cell 1 holds the category, as in shopgoto.
unsafe fn wearable(image: usize, item: &Item, wardrobe: Guid) -> bool {
    let mut words = [0u64; 16];
    // SAFETY: the handler writes 40 bytes, or leaves the zeroed buffer.
    unsafe {
        call(
            image + ITEM_INFO,
            &[u64::from(item.id), words.as_mut_ptr() as u64, 0],
        )
    };
    allowed(item, wardrobe, words[1] as u32)
}

/// # Safety
/// As clothes. Re-read this exact child. Equipped is the byte at +0x28.
unsafe fn equipped(image: usize, inv: u32, item: &Item) -> Option<bool> {
    let mut out = [0u32; 64];
    let mut id = [0u32; 16];
    id[..4].copy_from_slice(&item.guid);
    // SAFETY: both buffers have the same sizes as shop::get_item.
    let ok = unsafe {
        call(
            image + GET_ITEM,
            &[
                u64::from(inv),
                id.as_mut_ptr() as u64,
                out.as_mut_ptr() as u64,
                0,
            ],
        )
    };
    (ok[0] & 255 != 0
        && out[..4] == item.guid
        && out[4] == item.id
        && out[5..9] == item.parent
        && out[9] == item.slot)
        .then_some(out[10] & 255 != 0)
}

/// # Safety
/// As clothes. No item is given, removed or explicitly unequipped.
unsafe fn wear(image: usize, menu: &Menu) -> Result<(), &'static str> {
    let chosen = &menu.items[menu.selected];
    let item = &chosen.item;
    let inv = menu.inventory;
    // SAFETY: recheck ownership, current character and inventory on confirm.
    unsafe {
        let Some((closet, items)) = clothes(image, inv, menu.body) else {
            return Err("Wardrobe unavailable.");
        };
        if !items.iter().any(|i| {
            i.guid == item.guid
                && i.id == item.id
                && i.slot == item.slot
                && i.parent == closet
                && i.count > 0
        }) || !wearable(image, item, closet)
            || clothing_kind(menu.body, item.id) != Some(chosen.kind)
            || !crate::shopentry::owned(menu.home)
            || !has_wardrobe(menu.home)
        {
            return Err("Clothing unavailable.");
        }
        if visual::prepare(image, menu.ped, menu.body).is_none() {
            return Err("Wardrobe unavailable.");
        }
        match equipped(image, inv, item) {
            // A previous request may have changed the GUID alone. Allow a
            // visual retry without writing the same inventory item again.
            Some(true) => return Ok(()),
            None => return Err("Clothing unavailable."),
            Some(false) => {}
        }
        // 0x7ad89f2f8cbcee1d takes (inventory, GUID*, on, reason=0).
        // The native returns a signed 32-bit status, not a worn flag.
        // Check +0x28 of the same GUID on subsequent inventory ticks.
        #[repr(align(16))]
        struct Aligned([u32; 8]);
        let mut id = Aligned([0; 8]);
        id.0[..4].copy_from_slice(&item.guid);
        let status = call(
            image + EQUIP,
            &[u64::from(inv), id.0.as_mut_ptr() as u64, 1, 0],
        )[0] as i32;
        tracing::info!(
            "home wardrobe: requested {:08x} {:?} slot {:08x} status {status}",
            item.id,
            chosen.name,
            item.slot
        );
        Ok(())
    }
}

fn confirmed(worn: Option<bool>, elapsed: u64) -> Option<bool> {
    if worn == Some(true) {
        Some(true)
    } else if elapsed >= 2500 {
        Some(false)
    } else {
        None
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

fn shut(state: &mut Option<Menu>) {
    *state = None;
    show(None);
    controls::set_chooser(false);
}

/// # Safety
/// On shophome's script tick with the current player and position.
pub(super) unsafe fn step(
    image: usize,
    ped: [u64; 2],
    home: Option<u32>,
    pos: [f32; 3],
    now: u64,
) -> bool {
    static MODEL: LazyLock<std::collections::HashSet<u64>> = LazyLock::new(|| {
        [crate::shoprooms::mm3("prop_am_wardrobe_01a")]
            .into_iter()
            .collect()
    });
    // SAFETY: the live player and image come from the same tick.
    unsafe {
        let mut state = MENU.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(menu) = state.as_mut() {
            // Another character or save: these clothes are not his to put back.
            if menu.ped != ped
                || menu.generation != crate::modsave::generation()
                || menu.inventory != call(image + INVENTORY_ID_FROM_PED, &ped)[0] as u32
                || Some(menu.body) != body_for(call(image + CHARACTER, &[0])[0] as u32)
            {
                shut(&mut state);
                shopprompt::offer(Source::Home, None);
                return true;
            }
            // Moved away or sold meanwhile: his own clothes come back first.
            let here = wardrobe(home, pos).is_some_and(|w| w.0 == menu.home)
                && crate::shopentry::owned(menu.home)
                && has_wardrobe(menu.home);
            if browse(image, menu, here, now) {
                return true;
            }
            let failed = menu.closing.as_ref().is_some_and(|c| c.tries > 2);
            shut(&mut state);
            if failed {
                notice("Could not put your clothes back. Pick them at the wardrobe.", now);
            } else {
                shopprompt::offer(Source::Home, None);
            }
            return true;
        }
        let Some((home, back, front)) = wardrobe(home, pos) else {
            return false;
        };
        if !crate::shopentry::owned(home)
            || !has_wardrobe(home)
            || call(image + IS_PED_ON_FOOT, &ped)[0] & 255 == 0
            || (changing_spot(home).is_none()
                && crate::shoprooms::objects_near(image, back, 0.35, &MODEL).is_empty())
        {
            return false;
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
            return false;
        }
        *PROMPT_AT.lock().unwrap_or_else(|e| e.into_inner()) = Some(front);
        super::set_sign(Some(sign_of(home, back)));
        let distance = (pos[0] - front[0]).hypot(pos[1] - front[1]);
        shopprompt::offer(
            Source::Home,
            Some((distance, "Hold Y   Use wardrobe".into())),
        );
        if shopprompt::pressed(Source::Home) {
            *state = open(image, ped, home, pos, now);
        }
        true
    }
}

/// # Safety
/// As `step`.
unsafe fn open(image: usize, ped: [u64; 2], home: u32, pos: [f32; 3], now: u64) -> Option<Menu> {
    // SAFETY: by contract.
    unsafe {
        let inv = call(image + INVENTORY_ID_FROM_PED, &ped)[0] as u32;
        let character = call(image + CHARACTER, &[0])[0] as u32;
        let Some(body) = body_for(character).filter(|_| image + EQUIP != 0) else {
            tracing::warn!(
                "home wardrobe: unavailable for character {character:08x}, equip resolved {}",
                image + EQUIP != 0
            );
            notice("Wardrobe unavailable.", now);
            return None;
        };
        let Some((closet, owned)) = clothes(image, inv, body) else {
            tracing::warn!("home wardrobe: no matching inventory wardrobe for {body:08x}");
            notice("Wardrobe unavailable.", now);
            return None;
        };
        let count = owned.len();
        let probe = std::env::var_os("LARP_ROOMS_PROBE").is_some();
        let mut items: Vec<Garment> = Vec::new();
        let mut kinds = std::collections::BTreeMap::new();
        for item in owned {
            // Only clothes this character owns are in his closet's list.
            if !wearable(image, &item, closet) {
                continue;
            }
            let name = crate::shopnames::item_name(image, item.id)
                .0
                .unwrap_or_default();
            let kind = clothing_kind(body, item.id);
            if probe {
                let worn = equipped(image, inv, &item);
                tracing::info!(
                    "home wardrobe: catalog {:08x} slot {:08x} {kind:?} {name:?} worn {worn:?}",
                    item.id,
                    item.slot
                );
            }
            if let Some(kind) = kind {
                *kinds.entry(kind).or_insert(0usize) += 1;
                let name = if name.trim().is_empty() {
                    format!("{} {}", kind, items.len() + 1)
                } else {
                    name
                };
                items.push(Garment { item, name, kind });
            }
        }
        items.sort_by_key(|g| rank(g.kind));
        tracing::info!(
            "home wardrobe: {body:08x} has {} clothing items from {count} entries {kinds:?}",
            items.len()
        );
        if items.is_empty() {
            notice("No clothing available.", now);
            return None;
        }
        let original = visual::prepare(image, ped, body).and_then(|actor| actor.outfit());
        tracing::info!("home wardrobe: opened with {original:08x?}");
        // Open at something he has on, so that nothing changes by itself.
        let selected = items.iter()
            .position(|g| original.as_ref().is_some_and(|o| o.iter().any(|p| p[0] == g.item.id)))
            .or_else(|| items.iter().position(|g| equipped(image, inv, &g.item) == Some(true)))
            .unwrap_or(0);
        let heading = changing_spot(home).or_else(|| crate::shoprooms::wardrobe_at(home)).map_or(0.0, |w| w.1);
        // He turns his back to the wardrobe, to face the camera.
        if image + SET_ENTITY_HEADING != 0 && original.is_some() {
            let facing = (heading + 180.0).rem_euclid(360.0);
            call(image + SET_ENTITY_HEADING, &[ped[0], ped[1], u64::from(facing.to_radians().to_bits())]);
        }
        controls::set_chooser(true);
        Some(Menu {
            home,
            ped,
            generation: crate::modsave::generation(),
            inventory: inv,
            body,
            items,
            selected,
            label: String::new(),
            since: now,
            requested: None,
            visual: None,
            refreshed: false,
            original,
            moved: None,
            trying: None,
            shown: None,
            accept: false,
            closing: None,
            note: None,
            view: view(heading, pos),
        })
    }
}

/// Puts `item` over the original clothes. One he already had on is the
/// original outfit itself.
/// # Safety
/// As `step`, for an item just read as owned.
unsafe fn dress(image: usize, menu: &Menu, item: u32, refresh: bool) -> bool {
    let Some(original) = menu.original.as_ref() else { return false };
    let own = original.iter().any(|p| p[0] == item);
    // SAFETY: by contract.
    unsafe {
        visual::prepare(image, menu.ped, menu.body)
            .is_some_and(|actor| actor.apply(original, (!own).then_some(item), refresh && !own))
    }
}

/// One tick of the open wardrobe. False once it can close.
/// # Safety
/// As `step`; the menu's player, save and inventory are the live ones.
unsafe fn browse(image: usize, menu: &mut Menu, here: bool, now: u64) -> bool {
    // SAFETY: by contract, throughout.
    unsafe {
        controls::chooser_keep();
        if menu.original.is_some() {
            show(Some(menu.view));
        }
        let key = controls::chooser_take();
        if menu.closing.is_some() {
            return put_back(image, menu, now);
        }
        if let Some(started) = menu.requested {
            if wearing(image, menu, started, now) {
                shopprompt::offer(Source::Home, Some((0.0, "Changing clothes...".into())));
            }
            return true;
        }
        if !here || key & controls::CHOOSE_B != 0 || now > menu.since + IDLE_MS {
            if menu.original.is_none() || (menu.shown.is_none() && menu.trying.is_none()) {
                return false;
            }
            menu.closing = Some(Closing { since: now, ..Closing::default() });
            return put_back(image, menu, now);
        }
        let kinds: Vec<&str> = menu.items.iter().map(|g| g.kind).collect();
        let to = moved_to(&kinds, menu.selected, key);
        if to != menu.selected {
            menu.selected = to;
            menu.moved = Some(now);
            menu.since = now;
            menu.accept = false;
            menu.note = None;
            menu.label.clear();
        }
        menu.accept |= key & controls::CHOOSE_A != 0;
        try_on(image, menu, now);
        // A is taken once the piece on its way has arrived.
        if menu.accept && menu.trying.is_none() {
            menu.accept = false;
            menu.since = now;
            match wear(image, menu) {
                Ok(()) => {
                    menu.moved = None;
                    menu.requested = Some(now);
                    menu.visual = None;
                    menu.refreshed = false;
                    shopprompt::offer(Source::Home, Some((0.0, "Changing clothes...".into())));
                    return true;
                }
                Err(message) => menu.note = Some((message, now + 2500)),
            }
        }
        if menu.note.is_some_and(|n| n.1 <= now) {
            menu.note = None;
        }
        if menu.label.is_empty() {
            let choice = &menu.items[menu.selected];
            let worn = if equipped(image, menu.inventory, &choice.item) == Some(true) { " (worn)" } else { "" };
            let run = run_of(&kinds, menu.selected);
            tracing::info!(
                "home wardrobe: choice {} of {} item {:08x}{worn} {:?}",
                menu.selected + 1,
                menu.items.len(),
                choice.item.id,
                choice.name
            );
            menu.label = format!(
                "{}  {}/{}  {:.28}{worn}   Up/Down  Type   Left/Right  Item   A  Wear   B  Back",
                KINDS.get(rank(choice.kind)).map_or("", |k| k.1),
                menu.selected - run.start + 1,
                run.len(),
                choice.name
            );
        }
        let line = menu.note.map_or_else(|| menu.label.clone(), |n| n.0.to_owned());
        shopprompt::offer(Source::Home, Some((0.0, line)));
        true
    }
}

/// Shows the chosen piece on the player, one request at a time.
/// # Safety
/// As `browse`.
unsafe fn try_on(image: usize, menu: &mut Menu, now: u64) {
    if menu.original.is_none() {
        return;
    }
    // SAFETY: by contract.
    unsafe {
        if let Some(t) = menu.trying.as_ref() {
            let (item, sent, refreshed) = (t.item, t.sent, t.refreshed);
            let ms = now.saturating_sub(sent);
            if ms < 600 {
                return;
            }
            if visual::check(image, menu.ped, item, ms) {
                let own = menu.original.as_ref().is_some_and(|o| o.iter().any(|p| p[0] == item));
                if clothing_kind(menu.body, item) == Some("top") && !refreshed && !own
                    && dress(image, menu, item, true)
                {
                    menu.trying = Some(Try { item, sent: now, refreshed: true });
                    return;
                }
            } else if ms < 2500 {
                return;
            } else {
                tracing::warn!("home wardrobe: {item:08x} did not show in time");
                if menu.items[menu.selected].item.id == item {
                    menu.note = Some(("No preview for this one.   A  Wear   B  Back", now + 2000));
                }
            }
            menu.trying = None;
            menu.shown = Some(item);
            return;
        }
        if menu.moved.is_none_or(|t| now < t + SETTLE_MS) {
            return;
        }
        menu.moved = None;
        let choice = &menu.items[menu.selected];
        let item = choice.item.id;
        // Still his: the exact piece is read again before it is shown.
        if menu.shown == Some(item) || equipped(image, menu.inventory, &choice.item).is_none() {
            return;
        }
        if dress(image, menu, item, false) {
            menu.trying = Some(Try { item, sent: now, refreshed: false });
        } else {
            tracing::warn!("home wardrobe: no preview of {item:08x}");
            menu.note = Some(("No preview for this one.   A  Wear   B  Back", now + 2000));
        }
    }
}

/// After A: the inventory confirms the piece, then it is shown for good.
/// True while that goes on.
/// # Safety
/// As `browse`.
unsafe fn wearing(image: usize, menu: &mut Menu, started: u64, now: u64) -> bool {
    let (item, kind) = (menu.items[menu.selected].item.id, menu.items[menu.selected].kind);
    // SAFETY: by contract.
    unsafe {
        let worn = equipped(image, menu.inventory, &menu.items[menu.selected].item);
        let done = if let Some(sent) = menu.visual {
            let ms = now.saturating_sub(sent);
            if ms < 850 && worn == Some(true) {
                return true;
            }
            let matched = worn == Some(true) && visual::check(image, menu.ped, item, ms);
            if !matched && worn == Some(true) && ms < 2500 {
                return true;
            }
            if matched && !menu.refreshed && kind == "top" {
                menu.refreshed = true;
                if dress(image, menu, item, true) {
                    menu.visual = Some(now);
                    return true;
                }
                false
            } else {
                matched
            }
        } else {
            let elapsed = now.saturating_sub(started);
            let Some(ok) = confirmed(worn, elapsed) else { return true };
            tracing::info!("home wardrobe: {item:08x} equip {ok} worn {worn:?} after {elapsed} ms");
            if ok && dress_for_good(image, menu, item) {
                menu.visual = Some(now);
                return true;
            }
            tracing::warn!("home wardrobe: no visual request for {item:08x}");
            false
        };
        menu.requested = None;
        menu.visual = None;
        menu.label.clear();
        menu.since = now;
        if done {
            // What he has on now is what B leaves him in.
            let outfit = visual::prepare(image, menu.ped, menu.body).and_then(|actor| actor.outfit());
            if outfit.is_some() {
                menu.original = outfit;
                menu.shown = None;
            }
            menu.note = Some(("Clothing equipped.", now + 1500));
        } else {
            menu.shown = Some(item);
            menu.note = Some(("Could not confirm the change.", now + 2500));
        }
        false
    }
}

/// As `dress`, also when the outfit could not be read as the wardrobe
/// opened: the piece then goes over whatever he has on.
/// # Safety
/// As `dress`.
unsafe fn dress_for_good(image: usize, menu: &mut Menu, item: u32) -> bool {
    // SAFETY: by contract.
    unsafe {
        if menu.original.is_none() {
            menu.original = visual::prepare(image, menu.ped, menu.body).and_then(|actor| actor.outfit());
        }
        dress(image, menu, item, false)
    }
}

/// The original clothes go back on before the wardrobe closes. False once
/// they are on, or after three tries.
/// # Safety
/// As `browse`.
unsafe fn put_back(image: usize, menu: &mut Menu, now: u64) -> bool {
    shopprompt::offer(Source::Home, Some((0.0, "Putting your clothes back...".into())));
    let Some(original) = menu.original.as_ref() else { return false };
    let Some(closing) = menu.closing.as_mut() else { return false };
    // A piece still on its way would arrive after them.
    if menu.trying.as_ref().is_some_and(|t| now < t.sent + 1500) {
        return true;
    }
    // SAFETY: by contract.
    unsafe {
        match closing.sent {
            Some(sent) if now < sent + 600 => true,
            Some(sent) => {
                let back = visual::prepare(image, menu.ped, menu.body)
                    .and_then(|actor| actor.outfit())
                    .is_some_and(|look| visual::same_clothes(menu.body, &look, original));
                if back {
                    tracing::info!("home wardrobe: own clothes back after {} ms", now - closing.since);
                    closing.tries = 0;
                    return false;
                }
                if now < sent + 2500 {
                    return true;
                }
                closing.sent = None;
                closing.tries <= 2
            }
            None => {
                closing.tries += 1;
                let sent = visual::prepare(image, menu.ped, menu.body)
                    .is_some_and(|actor| actor.apply(original, None, false));
                tracing::info!("home wardrobe: own clothes requested {sent}, try {}", closing.tries);
                // A refused request waits as a sent one does.
                closing.sent = Some(now);
                true
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_slots_and_story_equipment_are_not_individual_garments() {
        for id in [
            0,
            JASON_BODY,
            LUCIA_BODY,
            0x08bd_7232,
            0x1b50_1757,
            0x4a19_048d,
            0xfffe_ffff,
        ] {
            assert_eq!(clothing_kind(JASON_BODY, id), None);
            assert_eq!(clothing_kind(LUCIA_BODY, id), None);
        }
        assert_eq!(clothing_kind(JASON_BODY, 0x6042_df35), Some("top"));
        assert_eq!(clothing_kind(LUCIA_BODY, 0x6042_df35), None);
        assert_eq!(clothing_kind(JASON_BODY, 0x45e3_81a0), None);
        assert_eq!(clothing_kind(LUCIA_BODY, 0x45e3_81a0), Some("top"));
        assert_eq!(clothing_kind(0, 0x6042_df35), None);
    }

    #[test]
    fn up_and_down_change_the_kind_and_left_and_right_stay_in_it() {
        use controls::{CHOOSE_DOWN as D, CHOOSE_LEFT as L, CHOOSE_RIGHT as R, CHOOSE_UP as U};
        let k = ["top", "top", "top", "bottoms", "shoes", "shoes"];
        for (from, key, to) in [
            (0, R, 1), (2, R, 0), (0, L, 2), (3, R, 3), (3, L, 3), (5, R, 4),
            (1, D, 3), (3, D, 4), (5, D, 0), (1, U, 4), (3, U, 0), (5, U, 3), (2, 0, 2),
            // A stick held at an angle: Left and Right win.
            (0, R | D, 1),
        ] {
            assert_eq!(moved_to(&k, from, key), to, "{from} {key}");
        }
        assert_eq!(moved_to(&["shoes"], 0, D), 0);
        assert_eq!(moved_to(&["shoes"], 0, U), 0);
        for &(_, kind, _) in catalog::GARMENTS {
            assert!(rank(kind) < KINDS.len(), "{kind}");
        }
    }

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
            [-2682.00, -6051.20, 4.09], // middle of the room
            [-2678.75, -6052.45, 4.11], // bed
            [-2680.90, -6051.70, 1.50], // under the floor
        ] {
            assert!(wardrobe(Some(home), pos).is_none());
        }
        assert!(wardrobe(None, [-2680.25, -6052.26, 4.09]).is_none());
        // The camera stays between the walls.
        let (places, _) = view(changing_spot(home).unwrap().1, [-2680.25, -6052.26, 4.09]);
        assert!((-2685.7..-2677.7).contains(&places[0][0]) && (-6053.6..-6050.0).contains(&places[0][1]));
    }

    #[test]
    fn the_camera_stands_in_the_room_before_the_wardrobe() {
        let home = crate::shopentry::KEY_LENTO_BEACH;
        let (back, heading) = crate::shoprooms::wardrobe_at(home).unwrap();
        let pos = [back[0] - 1.0, back[1], back[2] + 1.0];
        assert!(wardrobe(Some(home), pos).is_some());
        let (places, at) = view(heading, pos);
        for p in places {
            // West of him, away from the wall, near his eyes' height.
            assert!(p[0] < pos[0] - 1.0 && (p[2] - at[2]).abs() < 0.6);
            assert!(((p[0] - pos[0]).hypot(p[1] - pos[1]) - 2.3).abs() < 0.2);
        }
    }

    #[test]
    fn garment_sets_are_sorted_and_disjoint() {
        let mut seen = std::collections::HashSet::new();
        for &(body, kind, ids) in catalog::GARMENTS {
            assert!(matches!(body, JASON_BODY | LUCIA_BODY));
            assert!(!ids.is_empty());
            assert!(ids.windows(2).all(|w| w[0] < w[1]));
            for &id in ids {
                assert!(seen.insert(id));
                assert_eq!(clothing_kind(body, id), Some(kind));
            }
        }
    }

    #[test]
    fn verify_equipment_after_the_game_updates_inventory() {
        assert_eq!(confirmed(Some(false), 120), None);
        assert_eq!(confirmed(None, 480), None);
        assert_eq!(confirmed(Some(true), 600), Some(true));
        assert_eq!(confirmed(None, 2500), Some(false));
        assert_eq!(confirmed(Some(false), 2500), Some(false));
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

    #[test]
    fn both_protagonists_have_distinct_closets_and_no_body_can_be_equipped() {
        assert_eq!(body_for(0x072b_3ff4), Some(JASON_BODY));
        assert_eq!(body_for(0xd058_819f), Some(LUCIA_BODY));
        assert_eq!(body_for(0), None);
        assert!(matches_body([1, LUCIA_BODY].into_iter(), LUCIA_BODY));
        assert!(!matches_body([JASON_BODY].into_iter(), LUCIA_BODY));
        assert!(!matches_body(
            [JASON_BODY, LUCIA_BODY].into_iter(),
            LUCIA_BODY
        ));
        let closet = [0x8000_0000, 0, 1, 2];
        let mut item = Item {
            id: 0x00cf_3d69,
            guid: [0x8000_0000, 0, 1, 3],
            parent: closet,
            count: 1,
            slot: 1,
        };
        assert!(allowed(&item, closet, WEARABLE));
        assert!(!allowed(&item, [0; 4], WEARABLE));
        assert!(!allowed(&item, closet, 0xb9b4_0a57));
        for id in [JASON_BODY, LUCIA_BODY, 0] {
            item.id = id;
            assert!(!allowed(&item, closet, WEARABLE));
        }
    }
}
