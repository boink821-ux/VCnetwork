//! PandaMart's native map markers. Properties stay on the map through a
//! purchase. Their names change in place. The buyer is always there
//! and a marked parking bay follows the player's selection. Temporary
//! pickup objectives track the booked vehicle without changing GPS.
//!
//! Natives [D, Ghidra pm88-pm90, offsets from the image start]:
//! BLIP_ADD_FOR_COORDS 0x44bbfe0 (cell 0 the u32 style hash, cells 1-2
//! the place, x/y then z) -> the new blip's handle (run 92);
//! SET_BLIP_SPRITE 0x44c29c0 (blip, sprite hash, flag); _SET_BLIP_LABEL_KEY
//! 0x44bc690 (blip, text label hash); REMOVE_BLIP 0x44c2080 (a POINTER to
//! the handle, zeroed when removed). A blip is applied a frame later [M,
//! run 184].
//!
//! Two lessons, one from each feature:
//! - Whether a blip is there is read in the title's blip pool (handle =
//!   slot << 8 | generation, the entry's +0x140 holds it): DOES_BLIP_EXIST
//!   answers for the calling script only and said no for blips the pool held
//!   (run 104: each was made again, a leak of 200 blips).
//! - A blip belongs to the script thread that made it and goes when that
//!   script ends (run 180: blips made on passing threads were gone within
//!   seconds). So all blips are made and removed on ONE host thread: of the
//!   threads seen calling the hook in the last 10 s (20 times at least), the
//!   one seen most; it is kept while it is seen every 10 s (run 182: a 3 s
//!   window moved it to a passing thread). A host whose blips vanish
//!   is put on cooldown. A map rebuild must not permanently exclude the
//!   only long-lived script in a save.

use crate::modaddr::Addr;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Instant;

use crate::{shop::call, shopisland};

const BLIP_ADD_FOR_COORDS: Addr = Addr(0x44b_bfe0);
const ADD_MODIFIER: Addr = Addr(0x44b_c2f0);
const REMOVE_MODIFIER: Addr = Addr(0x44b_c550);
const SET_BLIP_SPRITE: Addr = Addr(0x44c_29c0);
// VISE/shvi SET_BLIP_COORDS, verified on moving coordinate blips. Only
// the owning script updates a handle after checking its slot generation.
const SET_BLIP_COORDS: Addr = Addr(0x44c_28c0);
const GET_BLIP_FROM_ENTITY: Addr = Addr(0x44c_c350);
const SET_BLIP_LABEL: Addr = Addr(0x44b_c690);
/// The blip pool [D: FUN_140c1c150; shopgoto.rs]: +0 base, +8 stride,
/// +0xc capacity, +0x28 flags (u32 a slot), +0x30 mask.
const BLIP_POOL: Addr = Addr(0x7bc_6828);
const REMOVE_BLIP: Addr = Addr(0x44c_2080);
/// GET_ID_OF_THIS_THREAD, GET_HASH_OF_THIS_SCRIPT_NAME (no argument).
const THIS_THREAD: Addr = Addr(0x446_8ff0);
const THIS_SCRIPT: Addr = Addr(0x445_e0b0);

/// A blip wanted: whose (a property or business key, an empire spot),
/// where, its sprite and its text label (0: the sprite's own name).
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Want {
    pub(crate) key: u32,
    pub(crate) at: [f32; 3],
    pub(crate) sprite: u32,
    pub(crate) label: u32,
}

/// No sprite of its own: the style's, which for a goal is the story's pink
/// dot.
pub(crate) const PLAIN: u32 = 1;
/// The title's safehouse sprite (run 91: "Y Hotel", "Bayside Apartment").
pub(crate) const HOME_SPRITE: u32 = 0x9386_a142;

// The style selects the pause-map filter and radar behaviour. A sprite
// alone on style zero produces long-range radar icons with no map category.
// Use the stock property category for all listings and nearby buyers.
const PROPERTY_STYLE: u32 = crate::shop::joaat(b"blip_style_safehouse");
const OBJECTIVE_STYLE: u32 = crate::shop::joaat(b"blip_style_objective");

// Map blips have a separate pool. Never create props or script entities
// for a marker. Leave room for the game's own missions and spawn in batches.
const RESERVE: usize = 32;
// All homes, partnerships, operations, buyers, the airfield and a marked
// bay can be present together. Keep the title's own reserve unchanged.
fn limit() -> usize { 46 + shopisland::listed() as usize + 14 }
const BATCH: usize = 6;

// One vehicle awaiting collection: a new request replaces its icon.
const COLLECTION: u32 = 0x504b_0003;

/// His own car, when the game shows none itself (shopmine.rs).
const HIS_CAR: u32 = 0x504b_0004;
/// The style the game's own scripts give the car it follows as Jason's.
const HIS_CAR_STYLE: u32 = crate::shop::joaat(b"blip_style_personal_vehicle_jason");

fn his_car() -> Option<Marker> {
    let (at, boat) = crate::shoprooms::mine::marker()?;
    let sprite = crate::shop::joaat(if boat { b"blip_boat".as_slice() } else { b"blip_car" });
    Some(Marker::new(Want { key: HIS_CAR, at, sprite, label: 0 }, "Your vehicle", Status::Destination))
}

/// His friends (by their slots): their markers go with them.
const FRIEND: u32 = 0x504b_2000;

fn friend_markers() -> Vec<Marker> {
    crate::shoprooms::guards::friends().into_iter().filter(|f| f.1.iter().all(|v| v.is_finite())).map(|(slot, at, name)| {
        Marker::new(Want { key: FRIEND | slot, at, sprite: crate::shop::joaat(b"blip_friend"), label: 0 }, name, Status::Destination)
    }).collect()
}

/// A job's bag that is off his back (shopworn.rs), in the look the title gives
/// one of its own stash bags left somewhere: its style, icon and colour.
const JOB_BAG: u32 = 0x504b_0005;
const JOB_BAG_STYLE: u32 = crate::shop::joaat(b"blip_style_ambient_bag");
/// The title made none of that style: the bag's icon on the style of a goal.
static NO_BAG_STYLE: AtomicBool = AtomicBool::new(false);

fn job_bag(at: Option<Pos>) -> Option<Marker> {
    let at = at.filter(|p| p.iter().all(|v| v.is_finite()))?;
    let sprite = if NO_BAG_STYLE.load(Ordering::Relaxed) { crate::shop::joaat(b"blip_bag") } else { PLAIN };
    Some(Marker::new(Want { key: JOB_BAG, at, sprite, label: 0 }, "Stash Bag (Brian's job)", Status::Destination))
}

/// The markers that go with a person every frame: his target's skull and the
/// buyer of Silk Alley.
fn follows(key: u32) -> bool {
    crate::shoprooms::hits::is_marker(key) || crate::shoprooms::alley::is_marker(key)
}

fn pickup(key: u32) -> bool {
    key == COLLECTION || key == HIS_CAR || key == JOB_BAG || key & 0xffff_ff00 == FRIEND || follows(key)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Collection { Car, Boat, Aircraft }

type Pos = [f32; 3];

fn pickup_markers(ready: Option<(Pos, Collection)>) -> Vec<Marker> {
    // (Stock sprite names.)
    let mut pins: Vec<Marker> = Vec::new();
    let mut add = |key, at: Pos, sprite: &[u8], name| {
        if !at.iter().all(|v| v.is_finite() && v.abs() < 100_000.) || at[2] <= -1000. {
            return;
        }
        let pin = Want { key, at, sprite: crate::shop::joaat(sprite), label: 0 };
        pins.push(Marker::new(pin, name, Status::Destination));
    };
    match ready {
        Some((at, Collection::Car)) => add(COLLECTION, at, b"blip_car", "Valet pickup"),
        Some((at, Collection::Boat)) => add(COLLECTION, at, b"blip_boat", "Boat pickup"),
        Some((at, Collection::Aircraft)) => add(COLLECTION, at, b"blip_plane", "Hangar pickup"),
        None => {}
    }
    pins
}

fn same_pickup(a: &Marker, b: &Marker) -> bool {
    pickup(a.pin.key) && a.pin.key == b.pin.key && a.pin.sprite == b.pin.sprite && a.name == b.name
}

fn moved(a: Pos, b: Pos) -> bool {
    (a[0] - b[0]).hypot(a[1] - b[1]) >= 0.5 || (a[2] - b[2]).abs() >= 1.
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Status {
    Destination,
    Owned,
    ForSale,
    Locked,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Marker {
    pub(crate) pin: Want,
    name: String,
    status: Status,
}

impl Marker {
    pub(crate) fn new(pin: Want, name: &str, status: Status) -> Self {
        let name = match (pin.key, status) {
            // The named vacation home uses the exact title on the deed.
            (crate::shopentry::BELVILLE, _) | (_, Status::Destination) => name.to_owned(),
            (crate::shopentry::HOTEL, Status::Owned) => format!("{name} (Rented)"),
            (crate::shopentry::HOTEL, Status::ForSale) => format!("{name} (For rent)"),
            (_, Status::Owned) => format!("{name} (Owned)"),
            (_, Status::ForSale) => format!("{name} (For sale)"),
            (_, Status::Locked) => format!("{name} (Locked)"),
        };
        Self { pin, name, status }
    }

    /// Not his yet: a lawful business so is not on the map at all; its page in
    /// the app sets a waypoint (the owner's word, 2026-12-24).
    pub(crate) fn for_sale(&self) -> bool {
        matches!(self.status, Status::ForSale | Status::Locked)
    }

    fn same_pin(&self, other: &Self) -> bool {
        self.pin.key == other.pin.key && self.pin.at == other.pin.at && self.pin.sprite == other.pin.sprite && self.style() == other.style()
    }

    fn style(&self) -> u32 {
        if self.pin.key == HIS_CAR {
            return HIS_CAR_STYLE;
        }
        if self.pin.key == JOB_BAG && self.pin.sprite == PLAIN {
            return JOB_BAG_STYLE;
        }
        // The marked bay is a single explicit selection. The six possible
        // buyers shown while carrying a load are alternatives, not six goals.
        if self.status == Status::Destination && (self.pin.key == crate::shoprooms::lot::LOT || pickup(self.pin.key) || crate::shoprooms::grouper::is_marker(self.pin.key) || crate::shoprooms::flight::is_marker(self.pin.key)) {
            OBJECTIVE_STYLE
        } else {
            PROPERTY_STYLE
        }
    }

    fn visibility(&self) -> Option<u32> {
        match self.status {
            Status::Locked | Status::ForSale => Some(crate::shop::joaat(b"blip_modifier_pause_map_only")),
            Status::Destination if matches!(self.style(), OBJECTIVE_STYLE | HIS_CAR_STYLE | JOB_BAG_STYLE) => None,
            // (On the minimap from any distance: that is where he is to go.)
            Status::Destination if crate::shopempire::is_buyer(self.pin.key) || crate::shopempire::is_acid_lab(self.pin.key) => None,
            Status::Owned | Status::Destination => Some(crate::shop::joaat(b"blip_modifier_short_range")),
        }
    }

    fn coordinate_args(&self) -> [u64; 3] {
        let [xy, z] = place(self.pin.at);
        [u64::from(self.style()), xy, z]
    }
}

// Change only the modifier we applied to this marker. Keep the handle
// (including a player's selection) through a property purchase.
unsafe fn visibility(image: usize, handle: u32, old: Option<u32>, new: Option<u32>) {
    if old == new { return; }
    let (add, remove) = (image + ADD_MODIFIER, image + REMOVE_MODIFIER);
    if add == 0 || remove == 0 { return; }
    // SAFETY: the calling host owns the live handle, both natives take
    // the blip handle and an exact nonzero modifier hash.
    unsafe {
        if let Some(key) = old {
            call(remove, &[u64::from(handle), u64::from(key)]);
        }
        if let Some(key) = new {
            let applied = call(add, &[u64::from(handle), u64::from(key)])[0] & 0xff != 0;
            tracing::info!("shop map: blip {handle:#x} visibility {key:08x} applied {applied}");
        }
    }
}

// shopentry already took its inventory snapshot. Never take its state
// lock here, as the doorway code also calls set_homes under that lock.
// `game_marks`: the game has its own icon at Bayside Apartment. Then there is
// none of ours at all, neither "(Owned)" nor "(For sale)".
fn home_markers(owned: &[Want], game_marks: bool) -> Vec<Marker> {
    crate::shopentry::WAYS.iter().filter(|way| crate::shopentry::switched_on(way.key) && !(game_marks && way.key == crate::shopentry::BAYSIDE)).filter_map(|way| {
        let name = crate::shophud::home_name(way.key)?;
        let [x, y, z, _] = way.door();
        let held = owned.iter().find(|h| h.key == way.key);
        let pin = Want {
            key: way.key,
            at: [x, y, z - 0.5],
            sprite: HOME_SPRITE,
            label: held.map_or(0, |w| w.label),
        };
        Some(Marker::new(pin, name, if held.is_some() { Status::Owned } else { Status::ForSale }))
    }).collect()
}

fn airfield_marker(owned: bool) -> Marker {
    use crate::shoprooms::hangar::{AIRFIELD, PICKUP};
    let pin = Want { key: AIRFIELD, at: PICKUP, sprite: crate::shop::joaat(b"blip_plane"), label: 0 };
    Marker::new(pin, "Southpoint Airfield", if owned { Status::Owned } else { Status::ForSale })
}

/// None while the game has its own icon there, nor while the story keeps it.
fn hotel_marker(his: bool, game_marks: bool) -> Option<Marker> {
    use crate::shopentry::{HOTEL, switched_on};
    if game_marks || !switched_on(HOTEL) { return None; }
    let pin = Want { key: HOTEL, at: crate::shopestate::hotel::LOBBY, sprite: HOME_SPRITE, label: 0 };
    Some(Marker::new(pin, "Y Hotel", if his { Status::Owned } else { Status::ForSale }))
}

// Keep the island pin distinct from the pilot's waypoint. Only read the deed
// when it is listed, so no door lock is needed while holding map state.
fn island_marker(owned: impl FnOnce(u32) -> bool) -> Option<Marker> {
    if !shopisland::listed() { return None; }
    let pin = Want { key: shopisland::KEY, at: shopisland::SITE, sprite: HOME_SPRITE, label: 0 };
    let status = if owned(pin.key) { Status::Owned } else { Status::ForSale };
    Some(Marker::new(pin, shopisland::NAME, status))
}

fn catalog(mut all: Vec<Marker>) -> Vec<Marker> {
    // Give a player-selected destination or an owned home precedence over
    // a listing at the same door. Keep separate entrances to the same motel.
    all.sort_by_key(|m| m.status);
    let mut unique: Vec<Marker> = Vec::new();
    for marker in all {
        let pin = marker.pin;
        if pin.key == 0 || pin.sprite == 0 || !pin.at.iter().all(|v| v.is_finite()) || pin.at[2] <= -1000. {
            continue;
        }
        if unique.iter().any(|m| {
            let [x, y, z] = m.pin.at;
            m.pin.key == pin.key || ((pin.at[0] - x).hypot(pin.at[1] - y) < 1. && (pin.at[2] - z).abs() < 2.)
        }) {
            continue;
        }
        unique.push(marker);
    }
    unique
}

fn update_pickups(s: &mut State, mut pins: Vec<Marker>) {
    // Compare with the position actually applied, so small changes accumulate
    // until worth drawing. Never evict a deed as a vehicle drives past it.
    for pin in &mut pins {
        if let Some(old) = s.have.iter().find(|l| same_pickup(&l.marker, pin)) {
            if !moved(old.marker.pin.at, pin.pin.at) {
                pin.pin.at = old.marker.pin.at;
            }
        }
    }
    s.wanted.retain(|m| !pickup(m.pin.key));
    if !pins.is_empty() {
        s.wanted.splice(..0, pins);
    }
}

struct Live {
    marker: Marker,
    handle: u32,
    thread: u32,
    moved_at: u64,
}

/// A script thread seen calling the hook: id, script name hash, first and
/// last seen (ms), times seen.
#[derive(Clone, Copy)]
struct Seen {
    thread: u32,
    script: u32,
    first: u64,
    last: u64,
    times: u32,
}

#[derive(Default)]
struct State {
    /// Last inventory observation by shopentry and the save it belongs to.
    homes: Vec<Want>,
    homes_generation: Option<u64>,
    have: Vec<Live>,
    threads: Vec<Seen>,
    host: Option<u32>,
    bad_hosts: Vec<(u32, u64)>,
    failed_batches: u8,
    pool_warning_at: u64,
    /// The load (modsave generation) the bad hosts were found in.
    bad_generation: u64,
    checked: u64,
    wanted_at: u64,
    pickup_at: u64,
    /// The next look for the game's own icon at the house for sale.
    house_at: u64,
    wanted: Vec<Marker>,
}

static STATE: Mutex<State> = Mutex::new(State {
    homes: Vec::new(),
    homes_generation: None,
    have: Vec::new(),
    threads: Vec::new(),
    host: None,
    bad_hosts: Vec::new(),
    failed_batches: 0,
    pool_warning_at: 0,
    bad_generation: 0,
    checked: 0,
    wanted_at: 0,
    pickup_at: 0,
    house_at: 0,
    wanted: Vec::new(),
});
static OFF: AtomicBool = AtomicBool::new(false);
static BUSY: AtomicBool = AtomicBool::new(false);
static STARTED: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
static NEXT_MS: AtomicU64 = AtomicU64::new(0);

/// The mod's homes the player owns, with their doors (shopentry.rs).
pub(crate) fn set_homes(homes: Vec<Want>) {
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let generation = crate::modsave::ready().then(crate::modsave::generation);
    if s.homes_generation != generation || s.homes != homes {
        s.homes = homes;
        s.homes_generation = generation;
        s.wanted_at = 0;
    }
}

/// What is wanted changed (a purchase, a load picked up): looked at soon.
/// Takes no lock (the empire calls it holding its own, and this module's
/// step asks the empire for its blips holding this module's).
pub(crate) fn refresh() {
    REFRESH.store(true, Ordering::Release);
}

static REFRESH: AtomicBool = AtomicBool::new(false);

#[cfg(target_os = "linux")]
use larp_loader::win::{GetCurrentProcess, ReadProcessMemory};
#[cfg(windows)]
unsafe extern "system" {
    fn GetCurrentProcess() -> isize;
    fn ReadProcessMemory(process: isize, at: usize, to: *mut u8, len: usize, read: *mut usize) -> i32;
}

/// `len` bytes at `at`, or none if any cannot be read.
fn read(at: usize, len: usize) -> Option<Vec<u8>> {
    if at < 0x1_0000 || at >> 47 != 0 || len == 0 || len > 0x2_0000 {
        return None;
    }
    let mut to = vec![0u8; len];
    let mut got = 0usize;
    // SAFETY: writes at most `len` bytes into `to`; fails, not faults.
    let ok = unsafe { ReadProcessMemory(GetCurrentProcess(), at, to.as_mut_ptr(), len, &mut got) };
    (ok != 0 && got == len).then_some(to)
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    b.get(at..at + 4).map_or(0, |c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
}
fn u64_at(b: &[u8], at: usize) -> u64 {
    b.get(at..at + 8).map_or(0, |c| u64::from_le_bytes(c.try_into().unwrap_or_default()))
}

/// Whether blip `h` is in the title's blip pool: its slot is live and
/// holds that handle. None when the pool cannot be read.
fn in_pool(image: usize, h: u32) -> Option<bool> {
    let pool = u64_at(&read(image + BLIP_POOL, 8)?, 0) as usize;
    let head = read(pool, 0x38)?;
    let (base, stride, capacity) = (u64_at(&head, 0) as usize, u32_at(&head, 8) as usize, u32_at(&head, 0xc) as usize);
    let (flags, mask) = (u64_at(&head, 0x28) as usize, u32_at(&head, 0x30));
    if !(0x150..=0x1000).contains(&stride) || capacity == 0 || capacity > 20_000 || mask == 0 {
        return None;
    }
    let slot = (h >> 8) as usize;
    if slot >= capacity {
        return Some(false);
    }
    let flag = u32_at(&read(flags + slot * 4, 4)?, 0);
    if !flag & mask != 0 {
        return Some(false);
    }
    Some(u32_at(&read(base + slot * stride + 0x140, 4)?, 0) == h)
}

/// A personal vehicle can already have a stock icon. Leave that blip
/// entirely to its original script. We only own our own coordinate pins.
/// # Safety
/// The caller just verified the vehicle on the maker script thread.
pub(crate) unsafe fn already_marked(image: usize, [a, b]: [u64; 2]) -> bool {
    let get = image + GET_BLIP_FROM_ENTITY;
    if get == 0 { return false; }
    let h = unsafe { call(get, &[a, b, 0])[0] as u32 };
    h != 0 && h != u32::MAX && in_pool(image, h) == Some(true)
}

fn pool_usage(image: usize) -> Option<(usize, usize)> {
    let pool = u64_at(&read(image + BLIP_POOL, 8)?, 0) as usize;
    let head = read(pool, 0x38)?;
    let (capacity, flags, mask) = (u32_at(&head, 0xc) as usize, u64_at(&head, 0x28) as usize, u32_at(&head, 0x30));
    if capacity == 0 || capacity > 20_000 || mask == 0 {
        return None;
    }
    let all = read(flags, capacity * 4)?;
    // Live as in_pool reads it: every bit of the mask set.
    Some(((0..capacity).filter(|i| !u32_at(&all, i * 4) & mask == 0).count(), capacity))
}

fn allowance(pool: Option<(usize, usize)>, ours: usize) -> usize {
    let Some((live, slots)) = pool else { return 0 };
    slots.saturating_sub(live).saturating_sub(RESERVE).min(limit().saturating_sub(ours)).min(BATCH)
}

fn place(v: [f32; 3]) -> [u64; 2] {
    [u64::from(v[0].to_bits()) | u64::from(v[1].to_bits()) << 32, u64::from(v[2].to_bits())]
}

/// On every call of the shop's hook.
pub(crate) fn tick(image: usize) {
    if OFF.load(Ordering::Relaxed) || image == 0 {
        return;
    }
    let now = STARTED.get_or_init(Instant::now).elapsed().as_millis() as u64;
    // SAFETY: as below.
    unsafe { follow(image, now) };
    if now < NEXT_MS.load(Ordering::Relaxed) || BUSY.swap(true, Ordering::Acquire) {
        return;
    }
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    // SAFETY: on the hook's script thread inside a native call; the
    // natives are this build's (business.rs checked the build).
    let rest = unsafe { step(image, &mut s, now) };
    drop(s);
    NEXT_MS.store(now + rest, Ordering::Relaxed);
    BUSY.store(false, Ordering::Release);
}

/// The skull over his target goes with them every frame: at the pace of the
/// other markers it lagged behind (the owner, 2026-12-28).
///
/// # Safety
/// As `call`, on a script thread.
unsafe fn follow(image: usize, now: u64) {
    static LAST: AtomicU64 = AtomicU64::new(0);
    // (Several calls come in one frame.)
    if !SKULL.load(Ordering::Relaxed) || now < LAST.load(Ordering::Relaxed) + 8 {
        return;
    }
    let Ok(mut s) = STATE.try_lock() else { return };
    LAST.store(now, Ordering::Relaxed);
    let State { have, wanted, .. } = &mut *s;
    let mut any = false;
    for live in have.iter_mut().filter(|l| follows(l.marker.pin.key)) {
        any = true;
        // SAFETY: by contract; the handle is checked to be ours still.
        let at = unsafe {
            let at = if crate::shoprooms::hits::is_marker(live.marker.pin.key) { crate::shoprooms::hits::skull(image) } else { crate::shoprooms::alley::over_him(image) };
            let Some(at) = at else { continue };
            if image + SET_BLIP_COORDS == 0 || at == live.marker.pin.at || in_pool(image, live.handle) != Some(true) {
                continue;
            }
            let [xy, z] = place(at);
            if call(image + SET_BLIP_COORDS, &[u64::from(live.handle), xy, z])[0] & 255 == 0 {
                continue;
            }
            at
        };
        // (Nothing left to move for `step`.)
        if let Some(m) = wanted.iter_mut().find(|m| same_pickup(m, &live.marker)) {
            m.pin.at = at;
        }
        (live.marker.pin.at, live.moved_at) = (at, now);
    }
    if !any {
        SKULL.store(false, Ordering::Relaxed);
    }
}

/// There is a skull on the map.
static SKULL: AtomicBool = AtomicBool::new(false);

/// The script thread the mod's blips are made on, if one is chosen (the
/// HUD's prompts are made there too: shophud.rs).
pub(crate) fn host() -> Option<u32> {
    STATE.try_lock().ok().and_then(|s| s.host)
}

const HOST_WINDOW: u64 = 10_000;
const MAX_THREADS: usize = 512;

// Keep the handles and their creators across a load until the pool says
// they are gone. Only the script history belongs to the previous world.
fn new_world(s: &mut State, generation: u64) {
    s.bad_generation = generation;
    s.bad_hosts.clear();
    s.threads.clear();
    s.host = None;
    s.failed_batches = 0;
    s.pool_warning_at = 0;
    s.wanted_at = 0;
    s.pickup_at = 0;
    s.checked = 0;
}

fn cool_host(s: &mut State, now: u64) {
    if let Some(thread) = s.host.take() {
        s.bad_hosts.push((thread, now + HOST_WINDOW));
        s.threads.retain(|t| t.thread != thread);
        tracing::info!("shop map: pausing host {thread:#x} for 10 s");
    }
    s.failed_batches = 0;
    s.wanted_at = 0;
}

// Do not switch scripts on a single failed allocation, or if this
// script already owns live markers. A full pool is handled separately.
fn failed_batch(s: &mut State, now: u64) {
    if s.have.is_empty() {
        s.failed_batches = s.failed_batches.saturating_add(1);
        if s.failed_batches >= 3 {
            cool_host(s, now);
        }
    }
}

/// Notes the thread of this call and keeps or picks the host.
fn host_pick(s: &mut State, thread: u32, script: u32, now: u64) {
    let alive = |t: &Seen| now.saturating_sub(t.last) < HOST_WINDOW;
    s.bad_hosts.retain(|&(_, until)| now < until);
    if let Some(t) = s.threads.iter_mut().find(|t| t.thread == thread) {
        if t.script != script || !alive(t) {
            // A reused ID is not evidence of a long-running script.
            if s.host == Some(thread) {
                s.host = None;
                s.failed_batches = 0;
            }
            *t = Seen { thread, script, first: now, last: now, times: 1 };
        } else {
            t.last = now;
            t.times = t.times.saturating_add(1);
        }
    } else {
        if s.threads.len() >= MAX_THREADS {
            s.threads.retain(alive);
        }
        if s.threads.len() < MAX_THREADS {
            s.threads.push(Seen { thread, script, first: now, last: now, times: 1 });
        }
    }
    if s.host.is_some_and(|h| s.threads.iter().any(|t| t.thread == h && alive(t))) {
        return;
    }
    let previous = s.host.take();
    s.failed_batches = 0;
    let pick = s.threads.iter()
        .filter(|t| alive(t) && t.times >= 20 && !s.bad_hosts.iter().any(|&(id, _)| id == t.thread))
        .max_by_key(|t| t.times).copied();
    if let Some(t) = pick {
        tracing::info!("shop map: blips are made on script thread {:#x} (script {:08x}, seen {} times since {} s) from now; was {:x?}", t.thread, t.script, t.times, t.first / 1000, previous);
        s.host = Some(t.thread);
        s.wanted_at = 0;
    }
}

/// The work due; how long until the next look (ms).
///
/// # Safety
/// As `call`.
unsafe fn step(image: usize, s: &mut State, now: u64) -> u64 {
    // SAFETY: by contract, throughout.
    unsafe {
        let thread = call(image + THIS_THREAD, &[])[0] as u32;
        let script = call(image + THIS_SCRIPT, &[])[0] as u32;
        let generation = crate::modsave::generation();
        let new_save = generation != s.bad_generation;
        if new_save {
            new_world(s, generation);
        }
        host_pick(s, thread, script, now);
        if REFRESH.swap(false, Ordering::AcqRel) {
            s.wanted_at = 0;
        }
        if !crate::modsave::ready() {
            s.wanted.clear();
            s.wanted_at = 0;
            s.pickup_at = 0;
        } else if now >= s.wanted_at {
            s.wanted_at = now + 2000;
            let mut wanted = Vec::new();
            if s.homes_generation == Some(generation) {
                wanted.extend(home_markers(&s.homes, crate::shopestate::on_the_map()));
            }
            wanted.extend(island_marker(crate::shopentry::owned));
            wanted.extend(hotel_marker(crate::shoplease::lives(crate::shopentry::HOTEL), crate::shopestate::hotel::on_the_map()));
            wanted.push(airfield_marker(crate::shoprooms::hangar::owned()));
            wanted.extend(crate::business::wanted_blips());
            wanted.extend(crate::shopempire::wanted_blips());
            wanted.push(crate::shoprooms::trap::marker());
            wanted.extend(crate::shoprooms::grouper::markers());
            wanted.extend(crate::shoprooms::flight::markers());
            wanted.extend(crate::shophome::icons::markers());
            wanted.extend(crate::shoprooms::parked::markers());
            wanted.extend(crate::shopentry::jasons::marker());
            if let Some(pin) = crate::shoprooms::lot::marked_bay() {
                if let Some(name) = crate::shoprooms::lot::marked_name() {
                    wanted.push(Marker::new(pin, &name, Status::Destination));
                }
            }
            s.wanted = catalog(wanted);
            s.pickup_at = 0;
        }
        if now >= s.house_at && s.host == Some(thread) && crate::modsave::ready() {
            s.house_at = now + 3000;
            crate::shopentry::jasons::one_icon(image);
        }
        if now >= s.pickup_at && crate::modsave::ready() {
            s.pickup_at = now + 300;
            let mut pins = pickup_markers(crate::shoprooms::dock::marker().or_else(crate::shoprooms::depot::marker).or_else(crate::shopvalet::pickup_marker));
            if pins.is_empty() {
                pins.extend(his_car());
            }
            pins.extend(job_bag(crate::shoprooms::worn::mark()));
            pins.extend(friend_markers());
            pins.extend(crate::shoprooms::hits::marker().into_iter().chain(crate::shoprooms::alley::marker()).map(|mut m| {
                // (`follow` is ahead of what is known here.)
                if let Some(l) = s.have.iter().find(|l| same_pickup(&l.marker, &m) && now < l.moved_at + 250) {
                    m.pin.at = l.marker.pin.at;
                }
                m
            }));
            update_pickups(s, pins);
        }
        if now >= s.checked && !s.have.is_empty() {
            s.checked = now + 5000;
            let before = s.have.len();
            s.have.retain(|live| {
                // An unreadable entry is never a reason to add a duplicate.
                let there = in_pool(image, live.handle).unwrap_or(true);
                if !there {
                    tracing::info!("shop map: blip {:#x} for {:08x} is gone", live.handle, live.marker.pin.key);
                }
                there
            });
            // A single despawn does not invalidate the other markers' host.
            if s.have.is_empty() && !new_save && crate::modsave::ready() {
                tracing::info!("shop map: all {before} markers gone");
                cool_host(s, now);
                return 100;
            }
        }
        if s.have.len() == s.wanted.len() && s.have.iter().all(|live| s.wanted.contains(&live.marker)) {
            return 100;
        }
        // Only the creating script may rename or release one of its own.
        // Verify the slot and generation first, including during a save switch.
        for i in (0..s.have.len()).rev() {
            let live = &mut s.have[i];
            if live.thread != thread || s.wanted.contains(&live.marker) {
                continue;
            }
            let h = live.handle;
            match in_pool(image, h) {
                None => continue,
                Some(false) => {
                    s.have.swap_remove(i);
                    continue;
                }
                Some(true) => {}
            }
            let key = live.marker.pin.key;
            if let Some(next) = s.wanted.iter().find(|m| same_pickup(m, &live.marker)) {
                let set = image + SET_BLIP_COORDS;
                let [xy, z] = place(next.pin.at);
                if set != 0 && call(set, &[u64::from(h), xy, z])[0] & 255 != 0 {
                    live.marker.pin.at = next.pin.at;
                    live.moved_at = now;
                    continue;
                }
                // Some builds cannot resolve the optional move native. Let
                // the normal host replace this blip at most once a second.
                if now.saturating_sub(live.moved_at) < 1000 { continue; }
            }
            if let Some(next) = s.wanted.iter().find(|m| m.same_pin(&live.marker)) {
                visibility(image, h, live.marker.visibility(), next.visibility());
                crate::shophud::name_blip(image, h, &next.name);
                live.marker = next.clone();
                tracing::info!("shop map: updated {h:#x} for {key:08x} to {}", next.name);
            } else {
                let mut cell = u64::from(h);
                call(image + REMOVE_BLIP, &[&mut cell as *mut u64 as u64]);
                if cell == 0 {
                    s.have.swap_remove(i);
                    tracing::info!("shop map: blip {h:#x} for {key:08x} removed");
                }
            }
        }
        let missing = |m: &&Marker| !s.have.iter().any(|live| live.marker.pin.key == m.pin.key);
        let mut pending = s.wanted.iter().filter(missing).take(BATCH).peekable();
        if pending.peek().is_none() {
            // One to move, change or take off, with none to be made: only the
            // script that made it can. Give it a chance on the next hook.
            if s.have.iter().any(|l| Some(l.thread) == s.host
                && l.thread != thread && !s.wanted.contains(&l.marker)) {
                return 0;
            }
            return 100;
        }
        if s.host != Some(thread) {
            return 0;
        }
        let pool = pool_usage(image);
        let limit = allowance(pool, s.have.len());
        if limit == 0 {
            if now >= s.pool_warning_at {
                tracing::warn!("shop map: waiting for marker space, pool {pool:?}, live {}, wanted {}, reserve {RESERVE}", s.have.len(), s.wanted.len());
                s.pool_warning_at = now + HOST_WINDOW;
            }
            return 500;
        }
        s.pool_warning_at = 0;
        let batch: Vec<_> = pending.take(limit).cloned().collect();
        for marker in batch {
            let w = marker.pin;
            let args = marker.coordinate_args();
            let h = call(image + BLIP_ADD_FOR_COORDS, &args)[0] as u32;
            if h == 0 && args[0] == u64::from(JOB_BAG_STYLE) {
                tracing::warn!("shop map: no blip of the style of a stash bag: the bag's icon on a goal's");
                NO_BAG_STYLE.store(true, Ordering::Relaxed);
                continue;
            }
            if h == 0 {
                tracing::warn!("shop map: no blip made for {:08x} at ({:.2} {:.2} {:.2})", w.key, w.at[0], w.at[1], w.at[2]);
                failed_batch(s, now);
                return 500;
            }
            s.failed_batches = 0;
            if w.sprite != PLAIN {
                call(image + SET_BLIP_SPRITE, &[u64::from(h), u64::from(w.sprite), 1]);
            }
            visibility(image, h, None, marker.visibility());
            if w.label != 0 {
                call(image + SET_BLIP_LABEL, &[u64::from(h), u64::from(w.label)]);
            }
            crate::shophud::name_blip(image, h, &marker.name);
            tracing::info!("shop map: blip {h:#x} made for {:08x} at ({:.2} {:.2} {:.2}), sprite {:08x} label {:08x}; pool before batch {pool:?}, style {:08x}", w.key, w.at[0], w.at[1], w.at[2], w.sprite, w.label, args[0]);
            if follows(marker.pin.key) {
                SKULL.store(true, Ordering::Relaxed);
            }
            s.have.push(Live { marker, handle: h, thread, moved_at: now });
        }
        s.checked = now + 1000;
        100
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_jobs_bag_looks_like_the_titles_own() {
        let m = job_bag(Some([1., 2., 3.])).unwrap();
        // (The style as the title's own text and map have it.)
        assert_eq!((m.style(), m.pin.sprite, m.visibility()), (0x871c_fc35, PLAIN, None));
        assert!(pickup(m.pin.key) && job_bag(None).is_none() && job_bag(Some([f32::NAN, 0., 0.])).is_none());
    }

    #[test]
    fn collections_reject_stale_poses() {
        let at = [11., 20., 1.];
        for kind in [Collection::Car, Collection::Boat, Collection::Aircraft] {
            let ready = Some((at, kind));
            assert!(pickup_markers(Some(([f32::NAN; 3], kind))).is_empty());
            let pins = pickup_markers(ready);
            assert_eq!(pins.len(), 1);
            assert_eq!(pins[0].pin.key, COLLECTION);
            assert_eq!(pins[0].style(), OBJECTIVE_STYLE);
        }
    }

    #[test]
    fn pickup_movement_accumulates_against_applied_pose_and_clears_on_cancel() {
        let at = [11., 20., 1.];
        let pins = |x| pickup_markers(Some(([x, at[1], at[2]], Collection::Car)));
        let mut s = State::default();
        let deed = airfield_marker(true);
        s.wanted.push(deed.clone());
        s.have.push(Live { marker: pins(at[0]).remove(0), handle: 3, thread: 7, moved_at: 10 });
        update_pickups(&mut s, pins(11.4));
        assert_eq!(s.wanted[0], s.have[0].marker);
        update_pickups(&mut s, pins(11.6));
        assert_eq!(s.wanted.len(), 2);
        assert!(same_pickup(&s.wanted[0], &s.have[0].marker));
        assert_ne!(s.wanted[0].pin.at, s.have[0].marker.pin.at);
        update_pickups(&mut s, Vec::new());
        assert_eq!(s.wanted, vec![deed]);
    }

    #[test]
    fn airfield_changes_ownership_without_moving_or_duplicating_its_pin() {
        let sale = airfield_marker(false);
        let owned = airfield_marker(true);
        assert!(sale.same_pin(&owned));
        assert_ne!(sale.visibility(), owned.visibility());
        let pins = catalog(vec![sale, owned.clone()]);
        assert_eq!(pins, vec![owned]);
    }

    #[test]
    fn island_uses_one_home_pin_only_when_listed() {
        if !shopisland::listed() {
            assert!(island_marker(|_| unreachable!()).is_none());
            return;
        }
        let sale = island_marker(|_| false).unwrap();
        let owned = island_marker(|key| key == shopisland::KEY).unwrap();
        assert_eq!(sale.pin.sprite, HOME_SPRITE);
        assert_eq!(sale.name, format!("{} (For sale)", shopisland::NAME));
        assert_eq!(owned.name, format!("{} (Owned)", shopisland::NAME));
        assert!(sale.same_pin(&owned));
        assert_ne!(sale.visibility(), owned.visibility());
        assert_eq!(catalog(vec![sale, owned.clone()]), [owned]);
    }

    #[test]
    fn homes_follow_the_door_table_including_the_vacation_home() {
        let homes = home_markers(&[], false);
        let count = crate::shopentry::WAYS.iter().filter(|way| crate::shopentry::is_home(way)).count();
        assert_eq!(homes.len(), count);
        assert!(homes.iter().all(|m| m.status == Status::ForSale && m.pin.sprite == HOME_SPRITE));
        let vacation = homes.iter().find(|m| m.pin.key == crate::shopentry::BELVILLE).unwrap();
        assert_eq!(vacation.name, "RASPUTIN's vacation home");
        let [x, y, z, _] = crate::shopentry::door_of(vacation.pin.key).unwrap();
        assert_eq!(vacation.pin.at, [x, y, z - 0.5]);
        let updated = home_markers(&[vacation.pin, homes[0].pin], false);
        assert!(updated.iter().any(|m| m.same_pin(vacation) && m.status == Status::Owned && m.name == vacation.name));
        assert!(updated[0].same_pin(&homes[0]));
        assert!(updated[0].name.ends_with("(Owned)"));
        assert!(homes[0].name.ends_with("(For sale)"));
    }

    /// Dev183 left out the owned icon only, and the "(For sale)" one came in its place.
    #[test]
    fn no_pin_of_ours_where_the_game_marks_bayside_itself() {
        let bayside = crate::shopentry::BAYSIDE;
        let all = home_markers(&[], false);
        let pin = all.iter().find(|m| m.pin.key == bayside).unwrap().pin;
        for owned in [&[][..], &[pin][..]] {
            let ours = |marks| home_markers(owned, marks).iter().filter(|m| m.pin.key == bayside).count();
            assert_eq!((ours(false), ours(true)), (1, 0));
            assert_eq!(home_markers(owned, true).len(), all.len() - 1);
        }
    }

    #[test]
    fn the_hotel_has_one_icon() {
        assert_eq!(hotel_marker(false, false).unwrap().name, "Y Hotel (For rent)");
        assert_eq!(hotel_marker(true, false).unwrap().name, "Y Hotel (Rented)");
        assert!(hotel_marker(true, true).is_none() && hotel_marker(false, true).is_none());
    }

    #[test]
    fn a_home_turned_off_has_no_pin() {
        let off = crate::shopentry::STAR_POINT;
        let all = home_markers(&[], false).len();
        crate::shopentry::TEST_OFF.with(|x| *x.borrow_mut() = vec![off, shopisland::KEY]);
        let left = home_markers(&[], false);
        assert_eq!(left.len(), all - 1);
        assert!(!left.iter().any(|m| m.pin.key == off));
        assert!(island_marker(|_| true).is_none());
        crate::shopentry::TEST_OFF.with(|x| x.borrow_mut().clear());
    }

    #[test]
    fn condo_marker_stays_at_the_lobby_after_purchase() {
        let listings = home_markers(&[], false);
        let condo = listings.iter().find(|m| m.pin.key == crate::shopentry::VICE_SEVEN_CONDO).unwrap();
        let [x, y, z] = condo.pin.at;
        assert_eq!([x, y], [-1050.49, -1049.05]);
        assert!((z - 1.56).abs() < 0.001);
        assert!(home_markers(&[condo.pin], false).iter().any(|m| m.same_pin(condo) && m.status == Status::Owned));
    }

    #[test]
    fn new_deeds_have_distinct_map_pins_and_only_appear_nearby_once_owned() {
        use crate::shopentry::{EAST_GRACE, MOTOR_LODGE, SKY_LOFT, STAR_POINT, CUBA_UPSTAIRS};
        let homes = home_markers(&[], false);
        for key in [MOTOR_LODGE, EAST_GRACE, SKY_LOFT, STAR_POINT, CUBA_UPSTAIRS] {
            assert_eq!(homes.iter().filter(|m| m.pin.key == key).count(), 1);
            let listing = homes.iter().find(|m| m.pin.key == key).unwrap();
            assert_eq!(listing.visibility(), Some(crate::shop::joaat(b"blip_modifier_pause_map_only")));
            let updated = home_markers(&[listing.pin], false);
            let owned = updated.iter().find(|m| m.pin.key == key).unwrap();
            assert!(owned.same_pin(listing));
            assert_eq!(owned.visibility(), Some(crate::shop::joaat(b"blip_modifier_short_range")));
            assert_eq!(updated.iter().filter(|m| m.status == Status::Owned).count(), 1);
        }
    }

    #[test]
    fn all_sites_fit_alongside_buyers_and_a_marked_bay() {
        let mut markers = home_markers(&[], false);
        markers.extend(island_marker(|_| false));
        let home_count = markers.len();
        let businesses = crate::business::business_markers(&vec![false; crate::business::BUSINESSES.len()]);
        for (business, marker) in crate::business::BUSINESSES.iter().zip(&businesses) {
            assert_eq!(marker.pin.key, business.key);
            assert_eq!(marker.pin.sprite, crate::business::SALE_SPRITE);
            if let Some(door) = business.blip {
                assert_eq!(marker.pin.at, door);
            }
        }
        assert!(crate::business::business_markers(&vec![true; businesses.len()]).iter().all(|m| m.pin.sprite == crate::business::SPRITE));
        markers.extend(businesses);
        let empire = crate::shopempire::empire_markers(true, true, |i| i == 7);
        let buyers = crate::shopempire::SELL_POINTS.len();
        assert_eq!(empire.iter().filter(|m| m.status == Status::Destination).count(), buyers);
        assert_eq!(empire[0].status, Status::Owned);
        assert_eq!(empire[1].status, Status::ForSale);
        let locked = crate::shopempire::empire_markers(false, false, |_| false);
        // The buyer is on the map always: near only while there is nothing to deliver.
        let (buyer, locked): (Vec<_>, Vec<_>) = locked.into_iter().partition(|m| crate::shopempire::is_buyer(m.pin.key));
        assert_eq!(buyer.len(), buyers);
        assert!(buyer.iter().all(|m| m.status == Status::Owned && m.visibility() == Some(0x5252_1b55)));
        assert_eq!(locked.len(), (0..crate::shopempire::OPS.len()).filter(|&i| crate::shopempire::listed(i)).count());
        assert!(locked.iter().all(|m| m.status == Status::Locked));
        assert!(locked[0].same_pin(&empire[0]));
        markers.extend(empire);
        markers.push(airfield_marker(false));
        let bay = Want { key: crate::shoprooms::lot::LOT, at: [1., 2., 3.], sprite: 0x79b2_3f08, label: 0 };
        markers.push(Marker::new(bay, "Bay 4", Status::Destination));
        let total = home_count + crate::business::BUSINESSES.len() + (0..crate::shopempire::OPS.len()).filter(|&i| crate::shopempire::listed(i)).count() + buyers + 2;
        assert_eq!(catalog(markers).len(), total);
        assert!(total <= limit());
    }

    #[test]
    fn full_map_listings_use_the_stock_property_style_in_the_native_call() {
        let mut sites = home_markers(&[], false);
        assert_eq!(sites.len(), 24);
        sites.extend(island_marker(|_| false));
        let home_count = sites.len();
        let businesses = crate::business::BUSINESSES.len();
        sites.push(airfield_marker(false));
        sites.extend(crate::business::business_markers(&vec![false; businesses]));
        sites.extend(crate::shopempire::empire_markers(false, false, |_| false).into_iter().filter(|m| !crate::shopempire::is_buyer(m.pin.key)));
        let sites = catalog(sites);
        assert_eq!(sites.len(), home_count + businesses + (0..crate::shopempire::OPS.len()).filter(|&i| crate::shopempire::listed(i)).count() + 1);
        for m in sites {
            assert!(!m.name.is_empty());
            let [xy, z] = place(m.pin.at);
            assert_eq!(m.coordinate_args(), [0xfa79_d23f, xy, z]);
            let owned = Marker::new(m.pin, "Purchased", Status::Owned);
            assert!(m.same_pin(&owned));
            assert_eq!(owned.coordinate_args(), m.coordinate_args());
            assert_eq!(owned.visibility(), Some(0x5252_1b55));
            assert_eq!(m.visibility(), Some(0xb170_e8af));
        }
    }

    #[test]
    fn buyers_show_from_any_distance_and_are_no_goals() {
        let alternatives = crate::shopempire::empire_markers(true, true, |_| true);
        assert!(alternatives.iter().all(|m| m.coordinate_args()[0] == 0xfa79_d23f));
        let bay = Want { key: crate::shoprooms::lot::LOT, at: [1., 2., 3.], sprite: 0x79b2_3f08, label: 0 };
        assert_eq!(Marker::new(bay, "Bay 4", Status::Destination).visibility(), None);
        for m in &alternatives {
            let near_only = !crate::shopempire::is_buyer(m.pin.key);
            assert_eq!(m.visibility(), near_only.then_some(0x5252_1b55), "{:08x}", m.pin.key);
        }
        assert_eq!(alternatives.iter().filter(|m| m.visibility().is_none()).count(), crate::shopempire::SELL_POINTS.len());
        assert_eq!(Marker::new(bay, "Bay 4", Status::Destination).coordinate_args()[0], 0x1857_a152);
    }

    #[test]
    fn suppress_duplicate_keys_and_doors_and_reject_unknown_locations() {
        let pin = Want { key: 1, at: [1., 2., 3.], sprite: HOME_SPRITE, label: 0 };
        let owned = Marker::new(pin, "Home", Status::Owned);
        let items = catalog(vec![
            Marker::new(pin, "Home", Status::ForSale),
            Marker::new(Want { key: 2, ..pin }, "Other listing", Status::ForSale),
            Marker::new(Want { key: 3, at: [0., 0., -1000.5], ..pin }, "Unknown", Status::ForSale),
            Marker::new(Want { key: 4, at: [0., f32::NAN, 0.], ..pin }, "Invalid", Status::ForSale),
            owned.clone(),
        ]);
        assert_eq!(items, [owned]);
    }

    #[test]
    fn host_requalifies_after_a_map_rebuild_or_rejected_start() {
        let mut s = State::default();
        for now in 0..20 { host_pick(&mut s, 7, 123, now); }
        assert_eq!(s.host, Some(7));
        failed_batch(&mut s, 100);
        failed_batch(&mut s, 600);
        assert_eq!(s.host, Some(7));
        failed_batch(&mut s, 1100);
        assert_eq!(s.host, None);
        for now in 1101..1121 { host_pick(&mut s, 7, 123, now); }
        assert_eq!(s.host, None);
        host_pick(&mut s, 7, 123, 1100 + HOST_WINDOW);
        assert_eq!(s.host, Some(7));
        cool_host(&mut s, 12000);
        for now in 12001..12021 { host_pick(&mut s, 8, 222, now); }
        assert_eq!(s.host, Some(8));
        new_world(&mut s, 2);
        assert!(s.bad_hosts.is_empty() && s.threads.is_empty() && s.host.is_none());
        for now in 12100..12120 { host_pick(&mut s, 7, 123, now); }
        assert_eq!(s.host, Some(7));
    }

    #[test]
    fn expired_thread_ids_do_not_exhaust_or_hijack_host_selection() {
        let mut s = State::default();
        for id in 1..=MAX_THREADS as u32 { host_pick(&mut s, id, 77, 1); }
        assert_eq!(s.threads.len(), MAX_THREADS);
        for now in 1..=20 { host_pick(&mut s, 1000, 456, HOST_WINDOW + now); }
        assert_eq!(s.host, Some(1000));
        assert_eq!(s.threads.len(), 1);
        host_pick(&mut s, 1000, 777, HOST_WINDOW + 21);
        assert_eq!(s.host, None);
        assert_eq!(s.threads[0].times, 1);
    }

    #[test]
    fn respect_pool_capacity_and_local_budget() {
        assert_eq!(allowance(None, 0), 0);
        assert_eq!(allowance(Some((100, 99)), 0), 0);
        assert_eq!(allowance(Some((100, 100 + RESERVE)), 0), 0);
        assert_eq!(allowance(Some((100, 102 + RESERVE)), 0), 2);
        assert_eq!(allowance(Some((100, 1000)), limit() - 1), 1);
        assert_eq!(allowance(Some((100, 1000)), 0), BATCH);
    }
}
