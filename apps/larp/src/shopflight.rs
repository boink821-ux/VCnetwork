//! Drug flights (the owner, 2026-12-29: "utilize the airfield to fly drugs to
//! another airfield north of the map"): the stock of La Casita, the meth lab or
//! the acid lab goes in bags beside the runway at Southpoint, from there into
//! an aircraft of his own, and is sold to a buyer who waits at an airfield in
//! the north. It pays more than Key Lento: high up the radar sees him, some
//! buyers only want to rob him, and a wreck takes the load with it. One flight
//! a day of the game's.
//!
//! The script thread keeps the load and the flight (tag `flight`; a load in
//! the air is saved as lying at Southpoint, since an aircraft that is out isn't
//! kept with the save); the rooms' maker thread makes the buyer, his men and
//! their truck. It may be asked with the empire's or Silk Alley's state held,
//! so it never asks for theirs.

use super::alley::{self, ACCURACY, ALLY, BLOCK_EVENTS, CLEAR_TASKS, COMBAT_ATTR, COMBAT_PED, DEAD_OR_DYING, DELETE_PED, DOES_EXIST, ENEMY, FLEE_ATTRIBUTES, GET_COORDS, GIVE_LOADOUT, HEALTH, IS_DEAD, IS_RAGDOLL, KEEP_TASK, LOADOUT, LOADOUT_STAGE, MISSION_ENTITY, REL_BETWEEN, SET_HEADING, SET_REL};
use super::{IS_MODEL_IN_CDIMAGE, call, casita, hangar, lottest, mm3, ray, spawn_allowed, staff, unplace};
use crate::modaddr::Addr;
use crate::modsave;
use crate::shopempire::whole;
use crate::shopmap::{Marker, Status, Want};
use crate::shopmoney::money;
use crate::shopprompt::{self, Hang, Source};
use larp_hle::settings::shop as menu;
use std::sync::{Mutex, MutexGuard};

type Entity = [u64; 2];
type Pos = [f32; 3];

const GET_WANTED: Addr = Addr(0x3e8_85a0);
const VEHICLE_USING: Addr = Addr(0x4bf_5050);
const IN_ANY_VEHICLE: Addr = Addr(0x4bf_5e90);
const REQUEST_MODEL: Addr = Addr(0x446_1060);
const MODEL_LOADED: Addr = Addr(0x446_95e0);
const MODEL_RELEASE: Addr = Addr(0x446_0770);
const DELETE_VEHICLE: Addr = Addr(0x4a8_0530);
const VEHICLE_RELEASE: Addr = Addr(0x3c1_3060);

struct Field {
    name: &'static str,
    /// About where the buyer stands (feet).
    spot: Pos,
    /// What he pays against Key Lento, in percent.
    share: i64,
}

/// Wild Hog, a dirt strip in the north-west (two others give its place, one of
/// them walked it, within 15 m of each other; the owner landed there), and the
/// one in the mountains, the farthest: where the owner stood when he asked for
/// this (his places, 2026-12-29, 04:13 and 04:17 UTC). He sells at either.
const FIELDS: [Field; 2] = [
    Field { name: "Wild Hog Airfield", spot: [-7241.5, 3421.1, 7.5], share: 140 },
    Field { name: "Lummox", spot: [-3569.6, 7902.6, 94.9], share: 170 },
];
/// The mountains hide him from the radar north of here.
const HILLS: f32 = 5_200.0;
/// The dearer the load, the more can go wrong ("the more money the more risk",
/// the owner, 2026-12-29).
struct Risk {
    /// Loads that bring less than this at the nearer airfield.
    under: i64,
    /// So high over the ground the radar sees him.
    feet: u32,
    /// One in this many is no buyer.
    robs: u64,
    /// The buyer and those with him.
    men: usize,
}
const RISKS: [Risk; 3] = [Risk { under: 25_000, feet: 250, robs: 4, men: 3 }, Risk { under: 75_000, feet: 200, robs: 3, men: 3 }, Risk { under: i64::MAX, feet: 150, robs: 2, men: 5 }];

fn risk(k: &Kept) -> &'static Risk {
    let brings = pays(worth(k.w, k.units));
    RISKS.iter().find(|r| brings < r.under).unwrap_or(&RISKS[0])
}
const DAY: i64 = 24 * 3_600;

/// Beside the runway, out of the way of what is put on it.
const BAGS: [f32; 2] = [hangar::PAD[0] - 11.5, hangar::PAD[1] + 4.0];
const BAG: &str = "prop_am_con_bag_player_duffle_01a";
const SITE: u32 = 0x464c_5900;
const BLIP: u32 = 0x464c_5a00;
const LOAD_AT: f32 = 9.0;
/// So long over the height of `RISKS`, and the radar tells.
const SEEN_MS: u64 = 10_000;
const AGAIN_MS: u64 = 90_000;
/// (The owner, 2026-12-29: "400 feet is 4 stars", then "make heigh limit lower".)
const STARS: i32 = 4;
/// Not over the airfields themselves.
const FIELD_M: f32 = 700.0;
const MEN_AT: f32 = 170.0;
const GONE_AT: f32 = 260.0;
const TALK: f32 = 3.0;
/// The robbers show themselves.
const TURN_AT: f32 = 14.0;
/// He carries it no farther than this from the aircraft.
const PLANE_M: f32 = 160.0;
/// So far from it for so long (he died, or it sank), it is left behind.
const LEFT_M: f32 = 1_000.0;
const LEFT_MS: u64 = 180_000;
const TRUCK: &str = "bobcatxl";
/// The buyer, and his men beside him (metres to his side, and behind him).
const MEN: [[f32; 2]; 5] = [[0.0, 0.0], [3.0, -1.5], [-3.0, -1.5], [5.5, -3.0], [-5.5, -3.0]];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Kept {
    /// Which goods (`GOODS`), how many units; none is 0.
    w: usize,
    units: u32,
    /// How much of it, in a thousand, a cook of his made.
    cook: u32,
    /// The next flight is possible from then on.
    rest: i64,
    flights: u32,
}

/// The places' own goods (`whole`), and after them the cartel's (`alley`).
const GOODS: usize = whole::PLACES + alley::CARGOES;

fn most(w: usize) -> u32 {
    if w < whole::PLACES { crate::shopbag::CARRY_MOST } else { alley::FLIES_MOST }
}

fn amount(w: usize, n: u32) -> String {
    if w < whole::PLACES { whole::amount(w, n) } else { alley::cargo(w - whole::PLACES, n) }
}

/// In Key Lento, or what would be paid there.
fn worth(w: usize, n: u32) -> i64 {
    if w < whole::PLACES { whole::worth(w, n) } else { alley::cargo_worth(w - whole::PLACES, n) }
}

impl Kept {
    fn line(&self) -> Option<String> {
        (*self != Kept::default()).then(|| format!("flight of {} units {} rest {} flights {} cook {}", self.w, self.units, self.rest, self.flights, self.cook))
    }

    fn parse(lines: &[String]) -> Kept {
        let Some(w) = modsave::tagged(lines, "flight").next() else { return Kept::default() };
        let of = modsave::field::<usize>(&w, "of").unwrap_or(0);
        Kept {
            w: of.min(GOODS - 1),
            units: if of < GOODS { modsave::field(&w, "units").unwrap_or(0).min(most(of)) } else { 0 },
            cook: modsave::field::<u32>(&w, "cook").unwrap_or(0).min(1_000),
            rest: modsave::field(&w, "rest").unwrap_or(0),
            flights: modsave::field(&w, "flights").unwrap_or(0),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Man {
    #[default]
    Due,
    Asked { task: usize, pin: [u64; 4], since: u64 },
    There { ped: Entity, told: u64, whole: i32, limp: Option<u64> },
    Beaten(Entity),
    Never,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Truck {
    Due,
    Asked { task: usize, pin: [u64; 4], since: u64 },
    There(Entity),
    Never,
}

#[derive(Clone, Copy, Debug)]
struct Flight {
    plane: Entity,
    /// They only want to rob him.
    robs: bool,
    high: Option<u64>,
    quiet: u64,
    /// Since when the aircraft isn't there.
    gone: Option<u64>,
    /// Since when he is far from it.
    left: Option<u64>,
}

struct State {
    kept: Kept,
    flight: Option<Flight>,
    epoch: i64,
    generation: u64,
    next: u64,
    said: Option<(String, u64)>,
    /// Where the buyer stands (feet, heading in degrees).
    post: Option<[f32; 4]>,
    near: Option<u64>,
    looked: u64,
    men: [Man; MEN.len()],
    tries: u8,
    fights: bool,
    /// Which of `FIELDS` they are at, or he is nearest to.
    at: usize,
    truck: Truck,
    /// The bag's size is known and it was put there.
    bags: bool,
    /// Where his line's prompt hangs.
    hang: Option<Hang>,
}

const FRESH: State = State {
    kept: Kept { w: 0, units: 0, cook: 0, rest: 0, flights: 0 }, flight: None, epoch: 0, generation: 0, next: 0, said: None, post: None, near: None, looked: 0,
    men: [Man::Due; MEN.len()], tries: 0, fights: false, at: 0, truck: Truck::Due, bags: false, hang: None,
};

static STATE: Mutex<State> = Mutex::new(FRESH);

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

pub(crate) fn save_lines() -> Vec<String> {
    state().kept.line().into_iter().collect()
}

pub(crate) fn restore(lines: &[String]) {
    let kept = Kept::parse(lines);
    if kept != Kept::default() {
        tracing::info!("flight: {kept:?}");
    }
    // (The buyer, his men and the aircraft of before are gone with the load.)
    hangar::hold([0; 2]);
    *state() = State { kept, ..FRESH };
}

pub(crate) fn is_mod_actor(ped: Entity) -> bool {
    STATE.try_lock().map_or(true, |s| s.men.iter().any(|m| matches!(m, Man::There { ped: p, .. } | Man::Beaten(p) if *p == ped)))
}

pub(crate) fn is_marker(key: u32) -> bool {
    key & 0xffff_ff00 == BLIP
}

/// The bags at Southpoint, or the buyer.
pub(crate) fn markers() -> Vec<Marker> {
    let s = state();
    let pin = |n: u32, at: Pos, sprite: &[u8], name: &str| Marker::new(Want { key: BLIP | n, at, sprite: crate::shop::joaat(sprite), label: 0 }, name, Status::Destination);
    if s.kept.units == 0 {
        Vec::new()
    } else if s.flight.is_some() {
        FIELDS.iter().enumerate().map(|(i, f)| {
            let at = s.post.filter(|_| i == s.at).map_or(f.spot, |p| [p[0], p[1], p[2]]);
            pin(i as u32 + 2, at, b"blip_ambient_cash", &format!("Drug buyer, {}", f.name))
        }).collect()
    } else {
        vec![pin(1, [BAGS[0], BAGS[1], hangar::PAD[2]], b"blip_ambient_drugs_package", "Drugs to fly north")]
    }
}

/// What a unit's worth in Key Lento brings
/// at the nearer airfield.
pub(crate) fn pays(worth: i64) -> i64 {
    worth * FIELDS[0].share / 100
}

fn nearest(p: Pos) -> usize {
    let d = |i: usize| flat(p, [FIELDS[i].spot[0], FIELDS[i].spot[1]]);
    (0..FIELDS.len()).min_by(|&a, &b| d(a).total_cmp(&d(b))).unwrap_or(0)
}

/// What the button for goods of place `w` says and whether it can be pressed;
/// `ready`, what could go: "250g".
pub(crate) fn word(w: usize, ready: Option<String>) -> (String, bool) {
    let s = state();
    if !hangar::owned() { ("Need airfield".into(), false) } else { said_of(&s.kept, s.flight.is_some(), s.epoch, w, ready) }
}

fn said_of(k: &Kept, flies: bool, epoch: i64, w: usize, ready: Option<String>) -> (String, bool) {
    match ready {
        _ if k.units > 0 && k.w != w => ("Other load".into(), false),
        _ if k.units > 0 && flies => ("In the air".into(), false),
        _ if k.units > 0 => ("Put it back".into(), true),
        _ if epoch < k.rest => ("Tomorrow".into(), false),
        None => ("No stock".into(), false),
        Some(t) => (format!("Fly {t}"), true),
    }
}

/// Why nothing can be put at Southpoint now.
pub(crate) fn refuses() -> Option<&'static str> {
    let s = state();
    if !hangar::owned() {
        Some("Buy Southpoint Airfield first. It's in Homes & Storage.")
    } else if s.kept.units > 0 {
        Some("You already have a load to fly.")
    } else if s.epoch < s.kept.rest {
        Some("The buyer up north only deals once a day. Try again tomorrow.")
    } else {
        None
    }
}

/// `units` of place `w`'s goods lie at Southpoint now, so much in a thousand of
/// them a cook's.
pub(crate) fn puts(w: usize, units: u32, cook: u32) {
    let mut s = state();
    (s.kept.w, s.kept.units, s.kept.cook) = (w, units, cook);
    tracing::info!("flight: {} at Southpoint", amount(w, units));
    drop(s);
    crate::shopmap::refresh();
}

pub(crate) fn by_cook() -> u32 {
    state().kept.cook
}

/// Units of place `w` that wait there, not in the air.
pub(crate) fn waits(w: usize) -> u32 {
    let s = state();
    if s.kept.w == w && s.flight.is_none() { s.kept.units } else { 0 }
}

/// `n` of them went back in his stock.
pub(crate) fn takes_back(n: u32) {
    let mut s = state();
    s.kept.units -= n.min(s.kept.units);
    drop(s);
    crate::shopmap::refresh();
}

impl State {
    fn says(&mut self, now: u64, line: String) {
        self.said = Some((line, now + 6_000));
    }

    /// Sold, or lost: the aircraft is his alone again.
    fn ends(&mut self) {
        self.kept.units = 0;
        self.flight = None;
        hangar::hold([0; 2]);
        crate::shopmap::refresh();
    }

    /// In whole hundreds.
    fn worth(&self) -> i64 {
        worth(self.kept.w, self.kept.units) * FIELDS[self.at].share / 10_000 * 100
    }

    fn sold(&mut self, now: u64, how: &str) {
        let all = self.worth();
        let cut = super::cooks::share(all, 1_000, self.kept.cook);
        let pay = all - cut;
        crate::shopbank::put(pay, "Drug flight");
        self.kept.flights += 1;
        self.kept.rest = self.epoch + DAY;
        tracing::info!("flight: {} {how} for {pay} ({cut} the cook's) at {}, flight {}", amount(self.kept.w, self.kept.units), FIELDS[self.at].name, self.kept.flights);
        self.says(now, if cut > 0 { format!("{} is in the Bank of Hialeah. {} went to your cook.", money(pay), money(cut)) } else { format!("{} is in the Bank of Hialeah.", money(pay)) });
        self.ends();
    }

    /// How many of them are up (those to come with them), and ever came.
    fn stand(&self) -> (usize, usize) {
        let n = |f: fn(&Man) -> bool| self.men.iter().filter(|m| f(m)).count();
        (n(|m| matches!(m, Man::Due | Man::Asked { .. } | Man::There { .. })), n(|m| matches!(m, Man::There { .. } | Man::Beaten(_))))
    }
}

/// Seen by the radar: high up for so long, away from the airfields. The first
/// look says so. (what to say, whether the police hear of it)
fn radar(f: &mut Flight, high: bool, at_field: bool, now: u64) -> (bool, bool) {
    if !high || at_field || now < f.quiet {
        f.high = None;
        return (false, false);
    }
    let since = *f.high.get_or_insert(now);
    let told = now >= since + SEEN_MS;
    if told {
        (f.high, f.quiet) = (None, now + AGAIN_MS);
    }
    (!told, told)
}

/// He is `d` metres from the aircraft: whether he is told to go back, and
/// whether it is left behind for good.
fn left(f: &mut Flight, d: f32, now: u64) -> (bool, bool) {
    if d < LEFT_M {
        f.left = None;
        return (false, false);
    }
    let since = *f.left.get_or_insert(now);
    (since == now, now >= since + LEFT_MS)
}

fn flat(a: Pos, b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// # Safety
/// On the hook's script thread, `original` the handler that gives his ped.
pub(crate) unsafe fn tick(image: usize, original: usize) {
    let now = crate::shop::now_ms();
    let Ok(mut g) = STATE.try_lock() else { return };
    let s = &mut *g;
    if now < s.next || !modsave::ready() {
        return;
    }
    s.next = now + 100;
    // SAFETY: by contract, throughout.
    unsafe {
        let epoch = crate::shopclock::epoch(image);
        if epoch <= 0 || crate::shopclock::standing() {
            return;
        }
        s.epoch = epoch;
        if s.generation != modsave::generation() {
            s.generation = modsave::generation();
            s.flight = None;
            hangar::hold([0; 2]);
        }
        if s.kept.units == 0 && s.said.is_none() {
            shopprompt::offer(Source::Flight, None);
            return;
        }
        let me = call(original, &[]);
        let me = [me[0], me[1]];
        if me == [0; 2] {
            return;
        }
        let pos = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
        let pressed = shopprompt::pressed(Source::Flight);
        if s.kept.units > 0 {
            let was = s.hang.take();
            let line = if s.flight.is_some() { flies(image, me, pos, s, pressed, now) } else { loads(image, me, pos, s, was, pressed, now) };
            if let Some((d, line)) = line {
                let hang = s.hang;
                shopprompt::offer_at(Source::Flight, Some((d, line)), hang);
                return;
            }
        }
        if s.said.as_ref().is_some_and(|x| now >= x.1) {
            s.said = None;
        }
        shopprompt::offer(Source::Flight, s.said.as_ref().map(|x| (0.0, x.0.clone())));
    }
}

/// At Southpoint: into his aircraft.
///
/// # Safety
/// As `tick`.
unsafe fn loads(image: usize, me: Entity, pos: Pos, s: &mut State, was: Option<Hang>, pressed: bool, now: u64) -> Option<(f32, String)> {
    if flat(pos, [hangar::PAD[0], hangar::PAD[1]]) > 260.0 {
        return None;
    }
    // SAFETY: by contract, throughout.
    unsafe {
        if call(image + IN_ANY_VEHICLE, &[me[0], me[1], 0])[0] & 0xff != 0 {
            return None;
        }
        let what = amount(s.kept.w, s.kept.units);
        let Some((plane, d)) = hangar::beside(image, pos) else {
            return (flat(pos, BAGS) < 6.0).then(|| (flat(pos, BAGS), "Put your plane on the runway first (Garage app).".to_owned()));
        };
        // (The bags are by the runway: the aircraft is there too.)
        if d > LOAD_AT {
            return (flat(pos, BAGS) < 3.0).then(|| (flat(pos, BAGS), "Stand next to your plane to load it.".to_owned()));
        }
        if pressed {
            hangar::hold(plane);
            // (Not the time alone: the same second each day would do the same.)
            let seed = now ^ (s.epoch as u64) << 7 ^ plane[0];
            let risk = risk(&s.kept);
            let robs = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 33 & 0xffff;
            s.flight = Some(Flight { plane, robs: robs % risk.robs == 0, high: None, quiet: 0, gone: None, left: None });
            // (Those of an earlier flight are far off by now, or not to be met again.)
            s.fights = false;
            tracing::info!("flight: {what} in his aircraft {:x}, robbers {} (one in {}), under {} feet", plane[0], robs % risk.robs == 0, risk.robs, risk.feet);
            s.said = Some((format!("Loaded. The buyers are on your map. The far one pays more. Stay under {} feet.", risk.feet), now + 9_000));
            crate::shopmap::refresh();
            return None;
        }
        // (On its side toward him, where he first came to it.)
        let at = unplace(&call(image + GET_COORDS, &[plane[0], plane[1], 1]));
        let k = (1.2 / d.max(1.2)).min(1.0);
        let side = [pos[0] + (at[0] - pos[0]) * k, pos[1] + (at[1] - pos[1]) * k, pos[2] + 0.1];
        s.hang = Some(match was { Some(Hang::At(p)) if flat(pos, [p[0], p[1]]) < 2.0 => Hang::At(p), _ => Hang::At(side) });
        Some((d.min(2.0), format!("Hold Y   Load the plane ({what})")))
    }
}

/// On the way, and there.
///
/// # Safety
/// As `tick`.
unsafe fn flies(image: usize, me: Entity, pos: Pos, s: &mut State, pressed: bool, now: u64) -> Option<(f32, String)> {
    let mut f = s.flight?;
    // SAFETY: by contract, throughout.
    unsafe {
        let there = call(image + DOES_EXIST, &f.plane)[0] & 0xff != 0;
        let wreck = there && call(image + IS_DEAD, &[f.plane[0], f.plane[1], 0])[0] & 0xff != 0;
        f.gone = if there { None } else { Some(f.gone.unwrap_or(now)) };
        s.flight = Some(f);
        if wreck || f.gone.is_some_and(|t| now > t + 5_000) {
            tracing::info!("flight: the load is lost (wreck {wreck})");
            s.says(now, "Your plane is gone, and the drugs with it.".into());
            s.ends();
            return None;
        }
        if !there {
            return None;
        }
        let wanted = call(image + GET_WANTED, &me)[0] as i32;
        let car = call(image + VEHICLE_USING, &[me[0], me[1], 0]);
        if [car[0], car[1]] == f.plane {
            f.left = None;
            // (Nor in a mission: that one has its own police.)
            let at_field = crate::shopweather::story_now(image) || flat(pos, [hangar::PAD[0], hangar::PAD[1]]) < FIELD_M || pos[1] > HILLS || FIELDS.iter().any(|f| flat(pos, [f.spot[0], f.spot[1]]) < FIELD_M);
            // (Over the ground, or the sea where a ray meets none.)
            let ground = if at_field { 0.0 } else { ray(image, [pos[0], pos[1], pos[2] - 3.0], [pos[0], pos[1], pos[2] - 400.0], 1).map_or(0.0, |h| h.1[2].max(0.0)) };
            let feet = risk(&s.kept).feet;
            let (warns, told) = radar(&mut f, (pos[2] - ground) * 3.281 > feet as f32, at_field, now);
            s.flight = Some(f);
            if told {
                if wanted < STARS {
                    crate::shoprooms::police::wanted_unseen(image, me, STARS as i32);
                }
                tracing::info!("flight: the radar saw him at {pos:.0?}, ground {ground:.0}: wanted level {wanted} -> {}", call(image + GET_WANTED, &me)[0] as i32);
                s.says(now, "The radar saw you. The cops are coming.".into());
            }
            return warns.then(|| (0.0, format!("You're too high. Get under {feet} feet.")));
        }
        let plane = unplace(&call(image + GET_COORDS, &[f.plane[0], f.plane[1], 1]));
        if !crate::shopweather::story_now(image) {
            let (warns, lost) = left(&mut f, flat(plane, [pos[0], pos[1]]), now);
            s.flight = Some(f);
            if lost && flat(plane, [hangar::PAD[0], hangar::PAD[1]]) < FIELD_M {
                // (It never left: the bags lie beside the runway again.)
                tracing::info!("flight: his aircraft stands at Southpoint without him, unloaded");
                s.flight = None;
                hangar::hold([0; 2]);
                s.says(now, "Your load is back beside the runway at Southpoint.".into());
                crate::shopmap::refresh();
                return None;
            }
            if lost {
                tracing::info!("flight: the load is lost, his aircraft left at {plane:.0?}, he is at {pos:.0?}");
                s.says(now, "You left your plane behind. The drugs are gone.".into());
                s.ends();
                return None;
            }
            if warns {
                s.says(now, "Your drugs are still in the plane. Get back to it within 3 minutes.".into());
            }
        }
        let post = s.post?;
        let d = flat(pos, [post[0], post[1]]);
        s.hang = Some(Hang::At([post[0], post[1], pos[2] + 0.1]));
        let (up, came) = s.stand();
        if d > 60.0 || (pos[2] - post[2]).abs() > 8.0 {
            return None;
        }
        // Nobody could be made: he isn't left standing there with it.
        let alone = up == 0 && came == 0;
        if !alone && matches!(s.men[0], Man::Due | Man::Asked { .. }) && !s.fights {
            return None;
        }
        if s.fights || up == 0 && came > 0 {
            if up > 0 || d > 6.0 {
                return None;
            }
            if pressed {
                s.sold(now, "for the robbers' cash");
                return None;
            }
            return Some((d.min(2.0), format!("Hold Y   Take their cash ({})", money(s.worth()))));
        }
        if f.robs && !alone {
            if d < TURN_AT {
                tracing::info!("flight: the buyers rob him, {d:.0} m from them");
                s.fights = true;
                s.says(now, "It's a robbery! Take them down and grab their cash.".into());
            }
            return None;
        }
        if d > TALK {
            return None;
        }
        if wanted > 0 {
            return Some((d, "The buyer won't deal with the cops around. Lose them first.".into()));
        }
        if flat(plane, [post[0], post[1]]) > PLANE_M {
            return Some((d, "Bring the plane closer. The buyer won't walk that far.".into()));
        }
        if pressed {
            s.sold(now, "sold");
            return None;
        }
        Some((d, format!("Hold Y   Sell {} for {}", amount(s.kept.w, s.kept.units), money(s.worth()))))
    }
}

/// A place by `spot` for the three of them: open, flat ground, the nearest
/// first.
///
/// # Safety
/// As `call`; rays against the map only.
unsafe fn place_for_men(image: usize, spot: Pos, me: Pos) -> Option<[f32; 4]> {
    for r in [0.0f32, 3.0, 6.0, 10.0, 15.0, 21.0, 28.0] {
        for k in 0..if r == 0.0 { 1 } else { 10 } {
            let a = k as f32 * std::f32::consts::TAU / 10.0;
            let p = [spot[0] + a.cos() * r, spot[1] + a.sin() * r];
            // SAFETY: by contract.
            if let Some(z) = unsafe { alley::good(image, p, spot[2], false) } {
                return Some([p[0], p[1], z, faces(p, me)]);
            }
        }
    }
    None
}

/// The way from `p` to him (degrees, 0 north, against the clock).
fn faces(p: [f32; 2], me: Pos) -> f32 {
    (p[0] - me[0]).atan2(me[1] - p[1]).to_degrees().rem_euclid(360.0)
}

/// `side` metres to the right of `post` and `on` before it.
fn beside(post: [f32; 4], side: f32, on: f32) -> [f32; 2] {
    let (sin, cos) = post[3].to_radians().sin_cos();
    [post[0] + cos * side - sin * on, post[1] + sin * side + cos * on]
}

/// # Safety
/// On the rooms' maker thread.
pub(super) unsafe fn maker_tick(image: usize, maker: super::Maker, me: Entity, now: u64) {
    let Ok(mut g) = STATE.try_lock() else { return };
    let s = &mut *g;
    // SAFETY: by contract, throughout.
    unsafe {
        bags(image, s);
        let wanted = s.flight.is_some() && modsave::ready();
        let nobody = s.men.iter().all(|m| matches!(m, Man::Due | Man::Never)) && matches!(s.truck, Truck::Due | Truck::Never);
        if !wanted && nobody {
            (s.post, s.near, s.tries, s.fights, s.truck, s.men) = (None, None, 0, false, Truck::Due, [Man::Due; MEN.len()]);
            return;
        }
        let pos = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
        let spot = FIELDS[s.at].spot;
        let away = flat(pos, s.post.map_or([spot[0], spot[1]], |p| [p[0], p[1]]));
        if away > GONE_AT {
            clear(image, s, me, now);
            // (At the other airfield they know nothing of a fight here.)
            let to = nearest(pos);
            if nobody && to != s.at {
                (s.at, s.post, s.tries, s.fights, s.truck, s.men) = (to, None, 0, false, Truck::Due, [Man::Due; MEN.len()]);
            }
            return;
        }
        if wanted && away < MEN_AT {
            let since = *s.near.get_or_insert(now);
            if s.post.is_none() && now >= s.looked + 1_000 {
                s.looked = now;
                s.post = place_for_men(image, spot, pos);
                if s.post.is_none() && now > since + 20_000 && away < 80.0 {
                    let z = ray(image, [spot[0], spot[1], spot[2] + 12.0], [spot[0], spot[1], spot[2] - 15.0], 1).map(|h| h.1[2]);
                    tracing::warn!("flight: no open ground at {}: {z:?}", FIELDS[s.at].name);
                    s.post = z.map(|z| [spot[0], spot[1], z, faces([spot[0], spot[1]], pos)]);
                }
                if let Some(p) = s.post {
                    tracing::info!("flight: the buyer's place is {p:.2?}, he is at {pos:.1?}");
                    crate::shopmap::refresh();
                }
            }
        }
        let Some(post) = s.post else { return };
        for i in 0..MEN.len() {
            man(image, maker, me, pos, s, post, i, wanted, now);
        }
        truck(image, maker, s, post, wanted, now);
    }
}

/// The bags beside the runway, while a load waits there.
///
/// # Safety
/// As `maker_tick`.
unsafe fn bags(image: usize, s: &mut State) {
    let on = s.kept.units > 0 && s.flight.is_none();
    if on == s.bags {
        return;
    }
    let at = [BAGS[0], BAGS[1], hangar::PAD[2]];
    if !on {
        super::set_site(SITE, at, 0.0);
        super::set_site_extras(SITE, Vec::new());
        s.bags = false;
        return;
    }
    // SAFETY: by contract.
    let Some(size) = unsafe { casita::true_size(image, BAG) }.ok().flatten() else { return };
    let n = (s.kept.units / 25 + 1).min(4);
    super::set_site(SITE, at, 140.0);
    super::set_site_extras(SITE, (0..n).map(|i| super::Extra { nosnap: false, ..casita::put(BAG, size, [at[0] + (i % 2) as f32 * 0.5, at[1] + i as f32 * 0.75, at[2]], 80.0 + i as f32 * 23.0) }).collect());
    s.bags = true;
}

/// He is far off: they go.
///
/// # Safety
/// As `maker_tick`.
unsafe fn clear(image: usize, s: &mut State, me: Entity, now: u64) {
    // SAFETY: by contract, throughout.
    unsafe {
        let gone = |e: Entity, how: Addr| {
            if e != [0; 2] && call(image + DOES_EXIST, &e)[0] & 0xff != 0 {
                let mut h = e;
                call(image + MISSION_ENTITY, &[e[0], e[1], 1, 1]);
                call(image + how, &[h.as_mut_ptr() as u64]);
            }
        };
        for m in &mut s.men {
            match m {
                Man::There { ped, .. } | Man::Beaten(ped) => gone(*ped, DELETE_PED),
                Man::Asked { task, pin, since } => match lottest::poll(image, *task, pin, *since, now) {
                    Some((e, _)) => gone(e, DELETE_PED),
                    None => continue,
                },
                _ => {}
            }
            // (One he has beaten already is not there again.)
            *m = if s.fights && matches!(m, Man::Beaten(_)) { Man::Never } else { Man::Due };
        }
        match &mut s.truck {
            Truck::There(e) => {
                // (He took it: his to drive, the title's to clean up.)
                let car = call(image + VEHICLE_USING, &[me[0], me[1], 0]);
                gone(*e, if [car[0], car[1]] == *e { VEHICLE_RELEASE } else { DELETE_VEHICLE });
            }
            Truck::Asked { task, pin, since } => match lottest::poll(image, *task, pin, *since, now) {
                Some((e, _)) => gone(e, DELETE_VEHICLE),
                None => return,
            },
            _ => {}
        }
        (s.truck, s.near) = (Truck::Due, None);
    }
}

/// # Safety
/// As `maker_tick`.
#[allow(clippy::too_many_arguments)]
unsafe fn man(image: usize, maker: super::Maker, me: Entity, pos: Pos, s: &mut State, post: [f32; 4], i: usize, wanted: bool, now: u64) {
    // SAFETY: by contract, throughout.
    unsafe {
        let there = |e: Entity| e != [0; 2] && call(image + DOES_EXIST, &e)[0] & 0xff != 0;
        match s.men[i] {
            Man::Never | Man::Beaten(_) => {}
            Man::Due => {
                if !wanted || s.men.iter().any(|m| matches!(m, Man::Asked { .. })) || flat(pos, [post[0], post[1]]) > MEN_AT || !spawn_allowed(image) {
                    return;
                }
                if i >= risk(&s.kept).men {
                    s.men[i] = Man::Never;
                    return;
                }
                let p = beside(post, MEN[i][0], MEN[i][1]);
                let z = if i == 0 { Some(post[2]) } else { alley::stands(image, p, post[2]) };
                let Some(z) = z else {
                    s.men[i] = Man::Never;
                    return;
                };
                let people = super::raid::PEOPLE;
                let first = s.kept.flights as usize + i * 3 + usize::from(s.tries);
                let model = (0..people.len()).map(|k| mm3(people[(first + k) % people.len()])).find(|&m| call(image + IS_MODEL_IN_CDIMAGE, &[m])[0] & 0xff != 0);
                match model.and_then(|m| staff::ask(image, maker, m, [p[0], p[1], z, post[3]])) {
                    Some((task, pin)) => s.men[i] = Man::Asked { task, pin, since: now },
                    None => {
                        s.tries = s.tries.saturating_add(1);
                        if s.tries > 60 {
                            tracing::warn!("flight: man {i} could not be asked for");
                            s.men[i] = Man::Never;
                        }
                    }
                }
            }
            Man::Asked { task, mut pin, since } => {
                let Some((e, status)) = lottest::poll(image, task, &mut pin, since, now) else { return };
                if e == [0; 2] {
                    s.tries = s.tries.saturating_add(8);
                    tracing::warn!("flight: man {i} was not made (status {status})");
                    s.men[i] = if s.tries > 40 { Man::Never } else { Man::Due };
                    return;
                }
                call(image + MISSION_ENTITY, &[e[0], e[1], 1, 1]);
                call(image + SET_HEADING, &[e[0], e[1], u64::from(post[3].to_radians().to_bits())]);
                call(image + BLOCK_EVENTS, &[e[0], e[1], 1]);
                call(image + KEEP_TASK, &[e[0], e[1], 1]);
                call(image + FLEE_ATTRIBUTES, &[e[0], e[1], 0, 0]);
                call(image + GIVE_LOADOUT, &[e[0], e[1], LOADOUT, LOADOUT_STAGE]);
                call(image + staff::SCENARIO_IN_PLACE, &[e[0], e[1], u64::from(crate::shop::joaat(if i == 0 { b"stand_smoke" as &[u8] } else { b"dps_stand" })), 0, 1, 0, u64::from((-1.0f32).to_bits()), 0]);
                let at = unplace(&call(image + GET_COORDS, &[e[0], e[1], 1]));
                tracing::info!("flight: man {i} stands at {at:.2?}, {:.0} m from him", flat(pos, [at[0], at[1]]));
                s.men[i] = Man::There { ped: e, told: 0, whole: 1, limp: None };
            }
            Man::There { ped: e, told, whole, limp } => {
                if !there(e) {
                    tracing::info!("flight: man {i} is not there any more");
                    s.men[i] = if s.fights { Man::Never } else { Man::Due };
                    return;
                }
                if !wanted && !s.fights {
                    // (Sold: they stand there till he is gone.)
                    return;
                }
                let dead = call(image + DEAD_OR_DYING, &[e[0], e[1], 1])[0] & 0xff != 0 || call(image + IS_DEAD, &[e[0], e[1], 0])[0] & 0xff != 0;
                let down = alley::floored(image, e);
                let health = call(image + HEALTH, &[e[0], e[1]])[0] as i32;
                let whole = whole.max(health);
                let is_limp = call(image + IS_RAGDOLL, &[e[0], e[1]])[0] & 0xff != 0 || alley::spent(health, whole) || down;
                let limp = is_limp.then(|| limp.unwrap_or(now));
                if wanted && !s.fights && (dead || down || health < whole) {
                    tracing::info!("flight: he attacked them");
                    s.fights = true;
                }
                if alley::beaten(dead, false, health, limp.map_or(0, |t| now.saturating_sub(t))) {
                    tracing::info!("flight: man {i} is down");
                    s.men[i] = Man::Beaten(e);
                    return;
                }
                let mut told = told;
                if s.fights && (told == 0 || now >= told + 6_000) {
                    if told == 0 {
                        call(image + CLEAR_TASKS, &[e[0], e[1], 1, 0]);
                        call(image + SET_REL, &[e[0], e[1], ENEMY]);
                        call(image + REL_BETWEEN, &[5, ENEMY, ALLY]);
                        for (what, on) in [(7u64, 1u64), (43, 1), (6, 1), (61, 1)] {
                            call(image + COMBAT_ATTR, &[e[0], e[1], what, on]);
                        }
                        call(image + ACCURACY, &[e[0], e[1], 18]);
                    }
                    call(image + COMBAT_PED, &[e[0], e[1], me[0], me[1], 0, 0, u64::from(u32::MAX), 0]);
                    told = now;
                }
                s.men[i] = Man::There { ped: e, told, whole, limp };
            }
        }
    }
}

/// Their truck, behind them where there is room for it.
///
/// # Safety
/// As `maker_tick`.
unsafe fn truck(image: usize, maker: super::Maker, s: &mut State, post: [f32; 4], wanted: bool, now: u64) {
    let model = mm3(TRUCK);
    // SAFETY: by contract, throughout.
    unsafe {
        match s.truck {
            Truck::Due if wanted => {
                if call(image + IS_MODEL_IN_CDIMAGE, &[model])[0] & 0xff == 0 {
                    s.truck = Truck::Never;
                    return;
                }
                call(image + REQUEST_MODEL, &[model]);
                if call(image + MODEL_LOADED, &[model])[0] & 0xff == 0 || !spawn_allowed(image) {
                    return;
                }
                // (Its four corners and the middle: level, nothing over it.)
                let spot = [7.0f32, 9.0, 12.0].into_iter().find_map(|back| {
                    let c = beside(post, 0.0, -back);
                    let corners = [[0.0, 0.0], [2.6, 1.3], [2.6, -1.3], [-2.6, 1.3], [-2.6, -1.3]];
                    let level = corners.iter().all(|k| {
                        let p = beside([c[0], c[1], 0.0, post[3]], k[0], k[1]);
                        ray(image, [p[0], p[1], post[2] + 6.0], [p[0], p[1], post[2] - 2.0], 1).is_some_and(|h| (h.1[2] - post[2]).abs() < 0.35)
                    });
                    (level && super::vehicles_near(image, [c[0], c[1], post[2]], 6.0).is_empty()).then_some(c)
                });
                s.truck = match spot.and_then(|c| lottest::start_vehicle(image, maker.native, model, [c[0], c[1], post[2] + 0.3, (post[3] + 90.0).rem_euclid(360.0)])) {
                    Some((task, pin)) => Truck::Asked { task, pin, since: now },
                    None => {
                        tracing::info!("flight: no room for their truck ({spot:?})");
                        call(image + MODEL_RELEASE, &[model]);
                        Truck::Never
                    }
                };
            }
            Truck::Asked { task, mut pin, since } => {
                let Some((e, status)) = lottest::poll(image, task, &mut pin, since, now) else { return };
                call(image + MODEL_RELEASE, &[model]);
                if e == [0; 2] {
                    tracing::warn!("flight: no truck (status {status})");
                    s.truck = Truck::Never;
                    return;
                }
                call(image + MISSION_ENTITY, &[e[0], e[1], 1, 1]);
                s.truck = Truck::There(e);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_load_is_kept_with_the_save() {
        let k = Kept { w: 1, units: 60, cook: 250, rest: 86_400, flights: 2 };
        assert_eq!(Kept::parse(&[k.line().unwrap()]), k);
        assert_eq!((Kept::default().line(), Kept::parse(&[])), (None, Kept::default()));
        assert_eq!(Kept::parse(&["flight of 99 units 500 rest 0 flights 0".into()]).units, 0);
        assert_eq!(Kept::parse(&["flight of 1 units 500 rest 0 flights 0".into()]).units, 99);
        let coke = Kept { w: whole::PLACES + 7, units: 500, ..Kept::default() };
        assert_eq!((Kept::parse(&[coke.line().unwrap()]), amount(coke.w, 28)), (coke, "28g of cocaine".to_owned()));
    }

    #[test]
    fn the_button_says_how_it_stands() {
        let k = Kept::default();
        let is = |k: &Kept, flies, w, ready: Option<&str>| said_of(k, flies, 100, w, ready.map(Into::into));
        assert_eq!(is(&k, false, 0, Some("250g")), ("Fly 250g".into(), true));
        assert!(!is(&k, false, 0, None).1);
        let full = Kept { units: 5, ..k };
        assert_eq!(is(&full, false, 0, None), ("Put it back".into(), true));
        assert!(!is(&full, true, 0, None).1 && !is(&full, false, 1, Some("40g")).1);
        assert_eq!(is(&Kept { rest: 101, ..k }, false, 0, Some("5g")), ("Tomorrow".into(), false));
        assert_eq!(pays(500), 700);
        // 220 g of crack: $30,800 at the first, $37,400 in the mountains.
        let mut s = State { kept: Kept { units: 44, ..k }, ..FRESH };
        assert_eq!(s.worth(), 30_800);
        s.at = nearest([-3500.0, 7000.0, 100.0]);
        assert_eq!((s.at, s.worth(), nearest(hangar::PAD)), (1, 37_400, 0));
    }

    #[test]
    fn the_radar_sees_him_only_high_up_and_for_long() {
        let mut f = Flight { plane: [1, 1], robs: false, high: None, quiet: 0, gone: None, left: None };
        assert_eq!(radar(&mut f, false, false, 1_000), (false, false));
        assert_eq!(radar(&mut f, true, true, 1_000), (false, false));
        assert_eq!(radar(&mut f, true, false, 1_000), (true, false));
        assert_eq!(radar(&mut f, false, false, 5_000), (false, false));
        assert_eq!(radar(&mut f, true, false, 6_000), (true, false));
        assert_eq!(radar(&mut f, true, false, 16_000), (false, true));
        assert_eq!(radar(&mut f, true, false, 17_000), (false, false));
    }

    #[test]
    fn a_dearer_load_is_a_bigger_risk() {
        // 10 g of meth, 250 g of crack, 500 g of cocaine.
        let of = |w, units| { let r = risk(&Kept { w, units, ..Kept::default() }); (r.feet, r.robs, r.men) };
        assert_eq!([of(1, 1), of(0, 50), of(whole::PLACES + 7, 500)], [(250, 4, 3), (200, 3, 3), (150, 2, 5)]);
    }

    #[test]
    fn an_aircraft_left_behind_is_given_up() {
        let mut f = Flight { plane: [1, 1], robs: false, high: None, quiet: 0, gone: None, left: None };
        assert_eq!(left(&mut f, 900.0, 1_000), (false, false));
        assert_eq!(left(&mut f, 1_100.0, 1_000), (true, false));
        assert_eq!(left(&mut f, 1_100.0, 180_000), (false, false));
        assert_eq!(left(&mut f, 1_100.0, 181_000), (false, true));
        assert_eq!(left(&mut f, 900.0, 182_000), (false, false));
        assert_eq!(left(&mut f, 1_100.0, 183_000), (true, false));
    }

    #[test]
    fn they_stand_beside_each_other_and_look_at_him() {
        // He is to the east: they look there, the second to the south of the buyer.
        let post = [0.0, 0.0, 7.5, faces([0.0, 0.0], [50.0, 0.0, 7.5])];
        assert!((post[3] - 270.0).abs() < 0.1);
        let [right, back] = [beside(post, 3.0, 0.0), beside(post, 0.0, -7.0)];
        assert!(right[0].abs() < 0.01 && (right[1] + 3.0).abs() < 0.01, "{right:?}");
        assert!((back[0] + 7.0).abs() < 0.01 && back[1].abs() < 0.01, "{back:?}");
    }
}
