//! Brian's runs (a contact in Messages; Pete's until 2026-12-24, and still so
//! in the save's lines and the settings' names): by night he drops bales in the
//! sea off the south-west coast; they are fetched by boat and sold to Skeeter,
//! who waits at a shack on a point of the Grassrivers. A bale is taken up by
//! coming close to it, without a prompt, so that nothing is in the way at the
//! wheel. What it holds is the game's own weed, in the game's own bag.
//!
//! The script thread keeps the run and its texts (kept with the save, tag
//! `pete`); the rooms' maker thread makes the bales (a site's extras) and
//! Skeeter.

use crate::shopbrian::{Lab, Says};
use super::{call, lottest, mm3, place, ray, read, spawn_allowed, staff, u64_at, unplace, vehicles_near, Extra, IS_MODEL_IN_CDIMAGE, TASK_UNPIN};
use crate::modaddr::Addr;
use crate::modsave;
use crate::shopconfig::{self, K};
use crate::shopmap::{Marker, Status, Want};
use crate::shopmoney::money;
use crate::shopprompt::{self, Source};
use larp_hle::settings::shop::{self as menu, chat::{Contact, Line, Sticker, Who}};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

type Entity = [u64; 2];
type Pos = [f32; 3];

const DOES_EXIST: Addr = Addr(0x3c0_7510);
const GET_COORDS: Addr = Addr(0x3c0_9d00);
const SET_HEADING: Addr = Addr(0x3c1_3b80);
const MISSION_ENTITY: Addr = Addr(0x3c1_2f00);
const INVINCIBLE: Addr = Addr(0x3c1_4370);
const BLOCK_EVENTS: Addr = Addr(0x4bd_5cb0);
const KEEP_TASK: Addr = Addr(0x4bd_95e0);
const FLEE_ATTRIBUTES: Addr = Addr(0x4bd_8d60);
const DELETE_PED: Addr = Addr(0x4bc_9280);
const GET_WANTED: Addr = Addr(0x3e8_85a0);
const SET_WANTED: Addr = Addr(0x3e9_1db0);
/// What a run that is talked about brings, once all of it is on board; a big
/// one.
const STARS: i32 = 3;
const BIG_STARS: i32 = 4;
/// Runs before he has cocaine for him too.
const TRUST: u32 = 5;

/// Where a load comes down, by the owner's drawing (2026-12-22): open sea,
/// 130 m and more from any shore on the satellite map.
const DROPS: [[f32; 2]; 21] = [
    [-4738.0, -5038.0], [-4518.0, -5626.0], [-5366.0, -5030.0], [-5548.0, -3984.0], [-3458.0, -5906.0], [-5872.0, -4662.0], [-5122.0, -5850.0],
    [-4008.0, -6198.0], [-4624.0, -6284.0], [-5930.0, -3390.0], [-6030.0, -5340.0], [-6294.0, -4080.0], [-6732.0, -4602.0], [-6602.0, -3104.0],
    [-6908.0, -3982.0], [-7196.0, -3328.0], [-7236.0, -2658.0], [-7372.0, -1994.0], [-8006.0, -3132.0], [-8288.0, -2378.0], [-7978.0, -1814.0],
];
/// The most bales of any run, and those of the usual one.
const BALES: usize = 6;
const FEW: usize = 4;
/// Around the place of the drop, metres.
const SPREAD: [[f32; 2]; BALES] = [[-12.0, 18.0], [26.0, 8.0], [4.0, -24.0], [-34.0, -10.0], [38.0, -22.0], [-8.0, 44.0]];
/// What one bale holds, of the game's weed or its cocaine.
const UNITS: u32 = 5;
const WEED: u32 = crate::shopbag::PRODUCT_ITEMS[1];
const COCAINE: u32 = crate::shopbag::PRODUCT_ITEMS[4];

fn goods(big: bool) -> u32 {
    if big { COCAINE } else { WEED }
}

fn load_of(big: bool) -> usize {
    if big { BALES } else { FEW }
}
/// A bale is taken up this near, at walking pace or by a slow boat.
const REACH: f32 = 7.0;
const REACH_UP: f32 = 6.0;
const SLOW: f32 = 9.0;
const SEEN: f32 = 260.0;
const SITE: u32 = 0x5045_5445;
const BALE_MODELS: [&str; 4] = ["prop_am_coke_bale_01a", "prop_am_coke_bale_02a", "prop_am_coke_bale_damaged_01a", "prop_am_weed_bag_01a"];

/// Where Skeeter waits: the boardwalk of the swamp camp, by the owner's own
/// place on it (the map, 2026-12-22, within some 3 m), and, one run in
/// OLD_ONE_IN, the sand by the lone shack on the point at (-4181, -4378).
const PLACES: [[f32; 2]; 2] = [[-3992.5, -4130.5], [-4165.0, -4384.0]];
const CAMP: u8 = 0;
const OLD: u8 = 1;
const OLD_ONE_IN: u64 = 6;
/// Tried in turn until one is flat, open ground.
const OLD_SPOTS: [[f32; 2]; 14] = [
    [-4170.0, -4384.0], [-4167.0, -4387.0], [-4172.0, -4378.0], [-4165.0, -4380.0], [-4163.0, -4390.0], [-4160.0, -4384.0], [-4169.0, -4372.0],
    [-4193.0, -4376.0], [-4197.0, -4379.0], [-4200.0, -4374.0], [-4204.0, -4378.0], [-4189.0, -4371.0], [-4155.0, -4392.0], [-4150.0, -4378.0],
];

/// The camp's: all round the owner's place, the nearest first. The walk runs
/// east from there, about 2 m wide, over the water.
fn spots(place: u8) -> Vec<[f32; 2]> {
    if place == OLD {
        return OLD_SPOTS.into();
    }
    let c = PLACES[0];
    let mut all: Vec<[f32; 2]> = (-10..=22).flat_map(|i| (-14..=14).map(move |k| [c[0] + i as f32 * 0.5, c[1] + k as f32 * 0.5])).collect();
    let d = |p: &[f32; 2]| (p[0] - c[0]).hypot(p[1] - c[1]);
    all.sort_by(|a, b| d(a).total_cmp(&d(b)));
    all
}
const SKEETER_MODELS: [&str; 3] = ["cs_mangrove_hunter", "cs_hunter", "cs_dealergoon_joe"];
const MAKE_AT: f32 = 90.0;
const LEAVE_AT: f32 = 130.0;
const TALK: f32 = 2.6;

const HOUR: i64 = 3_600;
/// He writes, and takes no for an answer, between these hours; the run ends
/// with the sun.
const DUSK: i64 = 20;
const LAST_CALL: i64 = 3;
const SUNUP: i64 = 7;
/// The least time a run gets.
const LEAST: i64 = 4 * HOUR;
/// To the next one.
const REST: i64 = 14 * HOUR;

const BLIP: u32 = 0x504b_1000;
/// The bales have the story's own goal marker, Skeeter the title's criminal
/// front.
const BLIP_SPRITE: u32 = crate::shopmap::PLAIN;
const SKEETER_SPRITE: u32 = crate::shopempire::OP_SPRITE;

/// Whether a map marker is one of a run's: shown from afar, as a goal.
pub(crate) fn is_marker(key: u32) -> bool {
    key & 0xffff_ff00 == BLIP
}

// The texts. What he can send first; numbers are kept in saves: new ones go
// at the end.
const ME_ASK: u8 = 0;
const ME_WHAT: u8 = 1;
const ME_YES: u8 = 2;
const ME_NO: u8 = 3;
const ME_WAY: u8 = 4;
const ME_OFF: u8 = 5;
const HEY: u8 = 6;
const JOB: u8 = 7;
const PAY: u8 = 8;
const SPOT: u8 = 9;
const NOPE: u8 = 10;
const DAY: u8 = 11;
const RESTING: u8 = 12;
const GO: u8 = 13;
const WALK: u8 = 14;
const PAID: u8 = 15;
const LATE: u8 = 16;
const OFFED: u8 = 17;
const GOOD: u8 = 18;
const LOST: u8 = 19;
const SUN: u8 = 20;
const N_BALE: u8 = 21;
const N_SOLD: u8 = 22;
const COPS: u8 = 23;
const GANG: u8 = 24;
/// The cocaine, once he trusts him.
const ME_BIG: u8 = 25;
const BIG: u8 = 26;
const BIG_SPOT: u8 = 27;
const BIG_COPS: u8 = 28;
/// The acid lab he lets (the owner's wish, 2026-12-24; shopbrian.rs): what he
/// is told, then what he says to it.
const ME_RENT: u8 = 29;
const ME_BACK: u8 = 30;
const ME_SURE: u8 = 31;
const ME_KEEP: u8 = 32;
const ME_OWE: u8 = 33;
const LAB_INTRO: u8 = 34;
const N_RENTED: u8 = 35;
const LAB_YOURS: u8 = 36;
const LAB_BROKE: u8 = 37;
const LAB_STRANGER: u8 = 38;
const LAB_NOT_NOW: u8 = 39;
const N_GAVE: u8 = 40;
const LAB_GAVE: u8 = 41;
const LAB_PAID: u8 = 42;
const LAB_LATE: u8 = 43;
const LAB_TOOK: u8 = 44;
const LAB_BOUGHT: u8 = 45;
const LAB_SURE: u8 = 46;
const LAB_KEEP: u8 = 47;
const LAB_OWE: u8 = 48;
const LAB_SQUARE: u8 = 49;
const KINDS: u8 = 50;

fn who(kind: u8) -> Who {
    match kind {
        ..=ME_OFF | ME_BIG | ME_RENT..=ME_OWE => Who::Me,
        N_BALE | N_SOLD | N_RENTED | N_GAVE => Who::Note,
        _ => Who::Friend,
    }
}

/// `v`: which of its lines, or a note's number.
fn text(kind: u8, v: u32) -> String {
    let pick = |all: &[&str]| all[v as usize % all.len()].to_owned();
    match kind {
        ME_ASK => "Got any work?".into(),
        ME_WHAT => "Depends. What's the job?".into(),
        ME_YES => "I'm in. Send the spot".into(),
        ME_NO => "Not tonight".into(),
        ME_BIG => "Give me the cocaine".into(),
        BIG => format!("or 6 bales of the white stuff. {} but its hot. your call", money(v.into())),
        BIG_SPOT => pick(&["marked it. 6 of them. everybody wants this load so dont hang around", "its on your map. grab all 6 and get out of there"]),
        BIG_COPS => pick(&["they know about the white. every cop in the county is coming", "somebody sold us out. lose them before you go near skeeter"]),
        ME_WAY => "On my way".into(),
        ME_OFF => "Call it off".into(),
        HEY => pick(&["you know how to run an airboat?", "no moon tonight. you around?", "got the plane gassed up. you got a boat?", "couldnt sleep. want to commit a federal crime?", "wind is good, moon is gone, knees hurt. lets fly", "my doctor said rest. so lets move some bales"]),
        JOB => pick(&["flying in low tonight, lights off. 4 bales going down off the coast", "same deal. 4 bales in the water, nobody around", "coming in over the glades, no radio. 4 bales in the drink"]),
        PAY => format!("get them to skeeter before sunup. {} cash", money(v.into())),
        SPOT => pick(&["marked it. pull up slow and grab them", "its on your map. stay off the main channel"]),
        NOPE => pick(&["your loss. ill ask around", "fine. more for me", "you sound like my ex wife. the second one"]),
        DAY => pick(&["not in daylight. hit me after dark", "i dont fly when the sun can see me. tonight"]),
        RESTING => pick(&["let the swamp cool off. tomorrow night", "too hot right now. give it a night", "plane needs a part. i need a nap. tomorrow", "even i sleep kid. rarely"]),
        // (`v`: the place.)
        GO if v == u32::from(OLD) => "thats all of them. skeeter moved tonight, old shack on the point".into(),
        GO => "thats all of them. skeeter is on the boardwalk at the swamp camp".into(),
        WALK => pick(&["walk up slow. he dont like surprises", "dont touch his traps", "if he offers you jerky say no", "he talks to the gators. let him finish"]),
        PAID => pick(&["skeeter counted it twice. says youre alright", "smooth. just like 82", "he paid?? damn he likes you", "last guy got a handshake. you got cash. progress", "good work. dont buy anything shiny"]),
        LATE => pick(&["suns up and the rangers got the rest. next time move faster", "too late. coast guard is having a great morning"]),
        OFFED => pick(&["alright. leave it and lay low", "smart. live to run another night"]),
        GOOD => pick(&["good. keep your lights low", "atta boy", "if you see lights they aint mine", "in 84 we did this with a canoe"]),
        LOST => pick(&["skeeter says you showed up empty. not good man", "no bales no money. you know how this works"]),
        SUN => pick(&["suns up. take skeeter what you got, he pays less in daylight"]),
        COPS => pick(&["somebody talked. cops are on you. shake them before you go near skeeter", "radio is lit up, they know. lose them first, then skeeter"]),
        GANG => pick(&["kingfishers think thats their water. airboat coming your way, dont stop", "heads up, kingfisher patrol saw you load up. move"]),
        // (`v`: how many, and a hundred times the load; of before that, 4.)
        N_BALE => format!("{} of {} bales picked up", v % 100, if v >= 100 { v / 100 } else { FEW as u32 }),
        N_SOLD => format!("Sold to Skeeter for {}", money(v.into())),
        // (`v`: the rent of a day.)
        ME_RENT => format!("Rent me the lab, {} a day", money(v.into())),
        ME_BACK => "I'm done with the lab".into(),
        ME_SURE => "Yeah, take it back".into(),
        ME_KEEP => "Nah, I'll keep it".into(),
        ME_OWE => "Do I owe you?".into(),
        LAB_INTRO => "its brian. i got a lab in key lento if you want to rent it".into(),
        N_RENTED => "You're renting the Acid Lab".into(),
        LAB_YOURS => pick(&["its yours. dont burn it down", "deal. keep it quiet over there"]),
        LAB_BROKE => pick(&["with what money. call me when your bank has some", "your bank says no. so i say no"]),
        LAB_STRANGER => "i dont rent to just anybody. get yourself a real business first".into(),
        LAB_NOT_NOW => pick(&["not now. get out of there first then we talk", "finish up at the lab first"]),
        N_GAVE => "You gave the lab back".into(),
        LAB_GAVE => pick(&["alright. i got it from here", "fine by me. door is always open. for money"]),
        LAB_PAID => pick(&["got the rent. good man", "rent came in. see you tomorrow", "paid on time. i like that"]),
        LAB_LATE => pick(&["rents late man. put money in your bank", "you forget something? rent. today"]),
        LAB_TOOK => "you never paid me man. im taking the lab back".into(),
        LAB_BOUGHT => pick(&["you bought it huh. well its your problem now", "ok big shot. enjoy your lab"]),
        LAB_SURE => pick(&["whatever is in there stays with me. you sure", "you leave it, its all mine. upgrades too. sure about that"]),
        LAB_KEEP => pick(&["thats what i thought", "good. keep the money coming"]),
        // (`v`: what he owes.)
        LAB_OWE => format!("yeah you do. {}. put it in your bank and ill take it", money(v.into())),
        LAB_SQUARE => pick(&["nah youre good. i take it out of your bank every day", "were square. for today"]),
        _ => String::new(),
    }
}

fn sticker(kind: u8) -> Sticker {
    match kind {
        RESTING => Sticker::Beer,
        PAID => Sticker::Laugh,
        _ => Sticker::None,
    }
}

/// The chat's lines are of the program's life: each different one once.
fn kept(s: String) -> &'static str {
    static ALL: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());
    let mut all = ALL.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(t) = all.iter().find(|t| **t == s) {
        return t;
    }
    let t: &'static str = Box::leak(s.into_boxed_str());
    all.push(t);
    t
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Run {
    #[default]
    None,
    /// He wrote; `told`: what the job is.
    Offered { told: bool },
    Fetch { drop: u8, got: u8, until: i64 },
    Deliver { got: u8, until: i64 },
}

/// Kept with the save.
#[derive(Clone, Debug, Default, PartialEq)]
struct Kept {
    run: Run,
    /// No run before this (the game's clock).
    rest: i64,
    runs: u32,
    /// Weed that went in his bag for this run.
    loaded: u32,
    /// What this run pays in full, and where he waits.
    pay: u32,
    place: u8,
    /// Somebody will talk.
    hot: bool,
    /// The Kingfishers will come.
    gang: bool,
    /// It is cocaine; and what he offers for that tonight.
    big: bool,
    big_pay: u32,
    unread: u32,
    log: Vec<(u8, u32)>,
}

const KEEP: usize = 14;

impl Kept {
    fn say(&mut self, kind: u8, v: u32) {
        self.log.push((kind, v));
        if who(kind) == Who::Friend {
            self.unread += 1;
        }
        let over = self.log.len().saturating_sub(KEEP);
        self.log.drain(..over);
    }

    fn lines(&self) -> Vec<String> {
        if *self == Kept::default() {
            return Vec::new();
        }
        let run = match self.run {
            Run::None => "0 0 0 0".to_owned(),
            Run::Offered { told } => format!("1 {} 0 0", u8::from(told)),
            Run::Fetch { drop, got, until } => format!("2 {drop} {got} {until}"),
            Run::Deliver { got, until } => format!("3 0 {got} {until}"),
        };
        vec![format!("pete {run} {} {} {} {} p={} s={} h={} k={} b={} c={}{}", self.rest, self.runs, self.loaded, self.unread, self.pay, self.place, u8::from(self.hot), u8::from(self.gang), u8::from(self.big), self.big_pay, self.log.iter().map(|(k, v)| format!(" {k}.{v}")).collect::<String>())]
    }

    fn parse(lines: &[String]) -> Kept {
        let Some(w) = modsave::tagged(lines, "pete").next() else { return Kept::default() };
        let n = |i: usize| w.get(i).and_then(|x| x.parse::<i64>().ok()).unwrap_or(0);
        let (drop, got) = (n(1).clamp(0, DROPS.len() as i64 - 1) as u8, n(2).clamp(0, (1 << BALES) - 1) as u8);
        Kept {
            run: match n(0) {
                1 => Run::Offered { told: n(1) == 1 },
                2 => Run::Fetch { drop, got, until: n(3) },
                3 if got > 0 => Run::Deliver { got: got.min(BALES as u8), until: n(3) },
                _ => Run::None,
            },
            rest: n(4),
            runs: n(5).clamp(0, 1_000_000) as u32,
            loaded: n(6).clamp(0, 99) as u32,
            pay: tagged(&w, "p=").min(20_000_000),
            place: tagged(&w, "s=").min(1) as u8,
            hot: tagged(&w, "h=") == 1,
            gang: tagged(&w, "k=") == 1,
            big: tagged(&w, "b=") == 1,
            big_pay: tagged(&w, "c=").min(20_000_000),
            unread: n(7).clamp(0, 9) as u32,
            log: w.iter().skip(8).filter_map(|p| {
                let (k, v) = p.split_once('.')?;
                Some((k.parse().ok().filter(|k| *k < KINDS)?, v.parse().ok()?))
            }).take(KEEP).collect(),
        }
    }
}

fn tagged(w: &[&str], tag: &str) -> u32 {
    w.iter().find_map(|x| x.strip_prefix(tag)?.parse().ok()).unwrap_or(0)
}

/// A number for run `runs` of the clock's day `day`, well mixed.
fn chance(epoch: i64, runs: u32) -> u64 {
    let mut h = (epoch as u64) ^ (u64::from(runs) << 40) ^ 0x9e37_79b9_7f4a_7c15;
    for _ in 0..2 {
        h = (h ^ h >> 30).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        h = (h ^ h >> 27).wrapping_mul(0x94d0_49bb_1331_11eb);
    }
    h ^ h >> 31
}

/// Whether the police or the Kingfishers come, by a number under 100: never
/// both on the usual run.
fn trouble(roll: u64, cops: u64, gang: u64) -> (bool, bool) {
    (roll < cops, roll >= cops && roll < cops + gang)
}

/// Tonight's price: from three quarters to a third more, in steps of $500.
fn tonight(base: u32, chance: u64) -> u32 {
    let share = 75 + (chance >> 8) % 59;
    ((u64::from(base) * share / 100 + 250) / 500 * 500).min(20_000_000) as u32
}

fn hour(epoch: i64) -> i64 {
    epoch.rem_euclid(24 * HOUR) / HOUR
}

fn night(epoch: i64) -> bool {
    hour(epoch) >= DUSK || hour(epoch) < LAST_CALL
}

/// Till the next sunrise, and never too short.
fn sunup(epoch: i64) -> i64 {
    let day = epoch - epoch.rem_euclid(24 * HOUR);
    let next = if hour(epoch) < SUNUP { day + SUNUP * HOUR } else { day + (24 + SUNUP) * HOUR };
    next.max(epoch + LEAST)
}

fn bales_of(got: u8) -> u32 {
    got.count_ones()
}

/// Half as much again is lost by daylight; and no more than what is left of
/// what he took up is paid for.
fn pays(full: u32, bales: u32, of: usize, late: bool, loaded: u32, carried: u32) -> u32 {
    let mut p = u64::from(full) * u64::from(bales.min(of as u32)) / of as u64;
    if late {
        p = p * 3 / 4;
    }
    if loaded > 0 {
        p = p * u64::from(carried.min(loaded)) / u64::from(loaded);
    }
    (p / 100 * 100) as u32
}

struct Actor {
    task: Option<(usize, [u64; 4], u64)>,
    entity: Entity,
    at: [f32; 4],
    ready: bool,
    model: usize,
}

struct State {
    kept: Kept,
    generation: u64,
    /// Texts of his to come.
    due: Vec<(u64, u8, u32)>,
    next: u64,
    epoch: i64,
    photo: Option<Option<PathBuf>>,
    /// He asked whether he means to give the lab back.
    asks: bool,
    /// The weed of bale n on its way into the bag, since when, and tries.
    taking: Option<(usize, Option<u64>, u64, u8)>,
    selling: Option<(u64, u32, u64)>,
    bales_at: [Option<Pos>; BALES],
    looked: u64,
    last: Option<(Pos, u64)>,
    skeeter: Option<Actor>,
    ground: Option<[f32; 4]>,
    drop_before: Option<u8>,
    /// When the police hear of it.
    talk: Option<u64>,
    /// When the Kingfishers set out, and they.
    raid: Option<u64>,
    /// Boats of theirs still to come, and those that are out.
    boats: u8,
    patrol: Vec<Patrol>,
    ground_since: Option<u64>,
    look_ground: u64,
    said: Option<(String, u64)>,
}

static STATE: Mutex<State> = Mutex::new(State {
    kept: Kept { run: Run::None, rest: 0, runs: 0, loaded: 0, pay: 0, place: 0, hot: false, gang: false, big: false, big_pay: 0, unread: 0, log: Vec::new() },
    generation: 0, due: Vec::new(), next: 0, epoch: 0, photo: None, asks: false, taking: None, selling: None, bales_at: [None; BALES], looked: 0, last: None, skeeter: None, ground: None, drop_before: None, talk: None, raid: None, boats: 0, patrol: Vec::new(), ground_since: None, look_ground: 0, said: None,
});

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}


pub(crate) fn save_lines() -> Vec<String> {
    state().kept.lines()
}

pub(crate) fn restore(lines: &[String]) {
    let kept = Kept::parse(lines);
    tracing::info!("pete: {:?}, {} runs, rest till {}", kept.run, kept.runs, kept.rest);
    let mut s = state();
    s.kept = kept;
    s.asks = false;
    s.due.clear();
    (s.taking, s.selling, s.said, s.last) = (None, None, None, None);
    (s.ground, s.ground_since, s.talk) = (None, None, None);
    // (Those of before the load are gone with it.)
    (s.raid, s.boats) = (None, 0);
    s.patrol.clear();
    s.bales_at = [None; BALES];
    drop(s);
    crate::shopmap::refresh();
}

pub(crate) fn is_mod_actor(ped: Entity) -> bool {
    STATE.try_lock().map_or(true, |s| s.skeeter.as_ref().is_some_and(|a| a.entity == ped) || s.patrol.iter().any(|p| p.crew.contains(&ped)))
}

/// The bales left, or Skeeter.
pub(crate) fn markers() -> Vec<Marker> {
    let s = state();
    let pin = |n: u32, at: Pos, name: &str| Marker::new(Want { key: BLIP | n, at, sprite: BLIP_SPRITE, label: 0 }, name, Status::Destination);
    match s.kept.run {
        Run::Fetch { drop, got, .. } => (0..load_of(s.kept.big)).filter(|i| got & 1 << i == 0).map(|i| {
            let p = bale(drop, i);
            pin(i as u32 + 1, [p[0], p[1], 1.0], "Brian's bale")
        }).collect(),
        Run::Deliver { .. } => {
            let c = PLACES[usize::from(s.kept.place)];
            let at = s.ground.map_or([c[0], c[1], 2.0], |g| [g[0], g[1], g[2]]);
            vec![Marker::new(Want { key: BLIP | 9, at, sprite: SKEETER_SPRITE, label: 0 }, "Skeeter", Status::Destination)]
        }
        _ => Vec::new(),
    }
}

fn bale(drop: u8, i: usize) -> [f32; 2] {
    let c = DROPS[usize::from(drop) % DROPS.len()];
    [c[0] + SPREAD[i][0], c[1] + SPREAD[i][1]]
}

/// What he can text about the lab: a kind and its number.
fn lab_replies(lab: Lab, asks: bool) -> Vec<(u8, u32)> {
    if lab.rented && asks {
        vec![(ME_SURE, 0), (ME_KEEP, 0)]
    } else if lab.rented {
        vec![(ME_OWE, 0), (ME_BACK, 0)]
    } else if lab.owned {
        vec![]
    } else {
        vec![(ME_RENT, u32::try_from(lab.a_day).unwrap_or(0))]
    }
}

/// All he can text him now, the runs first.
fn all_replies(run: Run, trusts: bool, lab: Lab, asks: bool) -> Vec<(u8, u32)> {
    let runs = if lab.rented && asks { vec![] } else { replies(run, trusts) };
    runs.into_iter().map(|k| (k, 0)).chain(lab_replies(lab, asks)).collect()
}

/// `trusts`: he has cocaine for him too.
fn replies(run: Run, trusts: bool) -> Vec<u8> {
    match run {
        Run::None => vec![ME_ASK],
        Run::Offered { told: false } => vec![ME_WHAT, ME_NO],
        Run::Offered { told: true } if trusts => vec![ME_YES, ME_BIG, ME_NO],
        Run::Offered { told: true } => vec![ME_YES, ME_NO],
        Run::Fetch { .. } | Run::Deliver { .. } => vec![ME_WAY, ME_OFF],
    }
}

impl State {
    fn later(&mut self, now: u64, wait: u64, kind: u8, v: u32) {
        self.due.push((now + wait, kind, v));
    }

    /// What he tells of the job, with tonight's price.
    fn tell(&mut self, now: u64, soon: u64) {
        let c = chance(self.epoch, self.kept.runs);
        self.kept.pay = tonight(shopconfig::money(K::PETE_PAY), c);
        self.kept.run = Run::Offered { told: true };
        self.later(now, soon, JOB, self.kept.runs);
        self.later(now, soon * 2, PAY, self.kept.pay);
        if self.kept.runs >= TRUST {
            self.kept.big_pay = tonight(shopconfig::money(K::PETE_BIG_PAY), c.rotate_right(17));
            self.later(now, soon * 3, BIG, self.kept.big_pay);
        }
    }

    /// This run's full price (one begun before there were prices: the usual).
    fn full(&self) -> u32 {
        if self.kept.pay > 0 { self.kept.pay } else { shopconfig::money(K::PETE_PAY) }
    }

    fn end(&mut self) {
        self.kept.run = Run::None;
        self.kept.loaded = 0;
        (self.kept.hot, self.kept.gang, self.kept.big) = (false, false, false);
        self.kept.rest = self.epoch + REST;
        self.taking = None;
        self.bales_at = [None; BALES];
        super::set_site(SITE, [0.0; 3], 0.0);
        super::set_site_extras(SITE, Vec::new());
        crate::shopmap::refresh();
    }

    fn sent(&mut self, reply: u8, now: u64) {
        if !replies(self.kept.run, self.kept.runs >= TRUST).contains(&reply) {
            return;
        }
        let v = self.kept.runs;
        self.kept.say(reply, 0);
        const SOON: u64 = 1_800;
        match reply {
            ME_ASK => {
                if self.epoch < self.kept.rest {
                    self.later(now, SOON, RESTING, v);
                } else if !night(self.epoch) {
                    self.later(now, SOON, DAY, v);
                } else {
                    self.tell(now, SOON);
                }
            }
            ME_WHAT => self.tell(now, SOON),
            ME_YES | ME_BIG => {
                self.kept.big = reply == ME_BIG;
                let c = chance(self.epoch ^ (now as i64) << 20, self.kept.runs);
                // (Not twice in a row at one place.)
                let mut drop = (c % DROPS.len() as u64) as u8;
                if self.drop_before == Some(drop) {
                    drop = (drop + 1 + (c >> 16) as u8 % 12) % DROPS.len() as u8;
                }
                self.drop_before = Some(drop);
                self.kept.place = if (c >> 24).is_multiple_of(OLD_ONE_IN) { OLD } else { CAMP };
                (self.kept.hot, self.kept.gang) = trouble((c >> 32) % 100, shopconfig::int(K::PETE_HEAT) as u64, shopconfig::int(K::PETE_GANG) as u64);
                if self.kept.big {
                    // (Each by itself: both may come.)
                    if self.kept.big_pay > 0 {
                        self.kept.pay = self.kept.big_pay;
                    }
                    let most = shopconfig::int(K::PETE_BIG_HEAT) as u64;
                    (self.kept.hot, self.kept.gang) = ((c >> 32) % 100 < most, (c >> 44) % 100 < most);
                }
                (self.ground, self.ground_since) = (None, None);
                self.kept.run = Run::Fetch { drop, got: 0, until: sunup(self.epoch) };
                self.kept.loaded = 0;
                self.later(now, SOON, if self.kept.big { BIG_SPOT } else { SPOT }, v);
                tracing::info!("pete: a run for {} (cocaine {}, police {}, Kingfishers {}): Skeeter at place {}, drop {drop} at {:?}, till {}", self.kept.pay, self.kept.big, self.kept.hot, self.kept.gang, self.kept.place, DROPS[usize::from(drop)], sunup(self.epoch));
                menu::status("Brian marked the bales on your map. Bring a boat.");
                crate::shopmap::refresh();
            }
            ME_NO => {
                self.kept.run = Run::None;
                self.kept.rest = self.epoch + REST;
                self.later(now, SOON, NOPE, v);
            }
            ME_WAY => self.later(now, SOON, GOOD, v),
            _ => {
                self.end();
                self.later(now, SOON, OFFED, v);
            }
        }
        tracing::info!("pete: he sent {reply} ({}): {:?}", text(reply, 0), self.kept.run);
    }

    /// He sent something about the lab; what shopempire.rs is to do.
    fn sent_lab(&mut self, reply: u8, lab: Lab, now: u64) -> Option<u8> {
        let (_, v) = lab_replies(lab, self.asks).into_iter().find(|r| r.0 == reply)?;
        self.kept.say(reply, v);
        let v = now as u32 / 1_000;
        self.asks = reply == ME_BACK;
        match reply {
            ME_BACK => self.later(now, 1_200, LAB_SURE, v),
            ME_KEEP => self.later(now, 1_200, LAB_KEEP, v),
            ME_OWE if lab.owed > 0 => self.later(now, 1_200, LAB_OWE, u32::try_from(lab.owed).unwrap_or(0)),
            ME_OWE => self.later(now, 1_200, LAB_SQUARE, v),
            _ => return Some(reply),
        }
        None
    }

    /// What the clock brings.
    fn clock(&mut self, now: u64) {
        let v = self.kept.runs;
        match self.kept.run {
            Run::None if self.epoch >= self.kept.rest && night(self.epoch) && self.due.is_empty() => {
                self.kept.run = Run::Offered { told: false };
                self.later(now, 0, HEY, v);
            }
            Run::Offered { .. } if !night(self.epoch) && self.due.is_empty() => {
                // (Another night.)
                self.kept.run = Run::None;
            }
            Run::Fetch { got, until, .. } if self.epoch >= until && self.taking.is_none() => {
                if got == 0 {
                    self.end();
                    self.later(now, 0, LATE, v);
                    menu::status("The sun is up. Brian's bales are gone.");
                } else {
                    self.kept.run = Run::Deliver { got: bales_of(got) as u8, until };
                    self.later(now, 0, SUN, v);
                    self.drop_bales();
                }
            }
            _ => {}
        }
    }

    fn drop_bales(&mut self) {
        self.bales_at = [None; BALES];
        super::set_site(SITE, [0.0; 3], 0.0);
        super::set_site_extras(SITE, Vec::new());
        crate::shopmap::refresh();
    }

    fn took(&mut self, i: usize, now: u64) {
        let Run::Fetch { drop, got, until } = self.kept.run else { return };
        let got = got | 1 << i;
        let n = bales_of(got);
        self.bales_at[i] = None;
        let of = load_of(self.kept.big);
        self.kept.say(N_BALE, n + 100 * of as u32);
        tracing::info!("pete: bale {n} of {of} ({} units so far)", self.kept.loaded);
        if n as usize == of {
            let v = self.kept.runs;
            self.kept.run = Run::Deliver { got: n as u8, until };
            self.drop_bales();
            self.later(now, 1_500, GO, self.kept.place.into());
            let (hot, gang) = (std::mem::take(&mut self.kept.hot), std::mem::take(&mut self.kept.gang));
            if hot {
                self.talk = Some(now + 9_000);
                self.later(now, 9_500, if self.kept.big { BIG_COPS } else { COPS }, v);
            }
            if gang {
                self.boats = if self.kept.big { 2 } else { 1 };
                // (After the police, if they come too.)
                let wait = if hot { 20_000 } else { 5_000 };
                self.raid = Some(now + wait + 1_000);
                self.later(now, wait, GANG, v);
            }
            if !hot && !gang {
                self.later(now, 4_000, WALK, v);
            }
            menu::status(format!("That's all {of} bales. Take them to Skeeter. He is on your map."));
        } else {
            self.kept.run = Run::Fetch { drop, got, until };
            self.site(drop);
            menu::status(format!("Bale {n} of {of} on board."));
        }
        crate::shopmap::refresh();
    }

    /// The bales left, floating where they were last seen to.
    fn site(&self, drop: u8) {
        let Some(model) = BALE.lock().unwrap_or_else(|e| e.into_inner()).filter(|&m| m != 0) else { return };
        let c = DROPS[usize::from(drop)];
        let all = self.bales_at.iter().enumerate().filter_map(|(i, p)| p.map(|at| Extra { model, at, heading: [20.0, 110.0, 65.0, 160.0, 85.0, 135.0][i], nosnap: true, tilt: 0.0 })).collect();
        super::set_site(SITE, [c[0], c[1], 0.0], SEEN);
        super::set_site_extras(SITE, all);
    }
}

/// The first of the bale models that the game has (0: none).
static BALE: Mutex<Option<u64>> = Mutex::new(None);

/// He sent `reply`, from the messages page.
pub(crate) fn sent(reply: u8) {
    let now = crate::shop::now_ms();
    if !(ME_RENT..=ME_OWE).contains(&reply) {
        state().sent(reply, now);
        return;
    }
    let lab = crate::shopempire::lab_now();
    let does = state().sent_lab(reply, lab, now);
    // (Not with the talk held: the answer comes back through `lab_says`.)
    match does {
        Some(ME_RENT) => crate::shopempire::text_rent(),
        Some(_) => crate::shopempire::text_back(),
        None => {}
    }
}

/// What came of the lab, from shopempire.rs.
pub(crate) fn lab_says(what: Says) {
    let mut s = state();
    let now = crate::shop::now_ms();
    let v = now as u32 / 1_000;
    s.asks = false;
    let kind = match what {
        Says::Rented => {
            s.kept.say(N_RENTED, 0);
            LAB_YOURS
        }
        Says::Broke => LAB_BROKE,
        Says::Stranger => LAB_STRANGER,
        Says::NotNow => LAB_NOT_NOW,
        Says::GaveBack => {
            s.kept.say(N_GAVE, 0);
            LAB_GAVE
        }
        Says::Paid => LAB_PAID,
        Says::Late => LAB_LATE,
        Says::TookBack => LAB_TOOK,
        Says::Bought => LAB_BOUGHT,
    };
    s.later(now, 1_200, kind, v);
}

/// The contact, with `shown`: his thread is on the screen.
pub(crate) fn contact(shown: bool) -> Contact {
    let lab = crate::shopempire::lab_now();
    let mut s = state();
    if s.kept.log.is_empty() && !lab.owned && modsave::ready() {
        s.kept.say(LAB_INTRO, 0);
    }
    if shown {
        s.kept.unread = 0;
    }
    let photo = crate::shopcontacts::photo("brian").or_else(|| s.photo.get_or_insert_with(|| Some(crate::shopphone::pictures().join("guards").join("brian.png")).filter(|p| p.is_file())).clone());
    let now = crate::shop::now_ms();
    let run = s.kept.run;
    Contact {
        name: "Brian",
        photo,
        status: match run {
            _ if lab.owed > 0 => "Wants his rent",
            Run::Offered { .. } => "Has work for you",
            Run::Fetch { .. } | Run::Deliver { .. } => "On a job",
            Run::None if s.epoch < s.kept.rest => "Laying low",
            Run::None if lab.rented => "Your landlord",
            Run::None => "Flies at night",
        },
        near: false,
        lines: s.kept.log.iter().map(|&(k, v)| Line { who: who(k), text: kept(text(k, v)), sticker: sticker(k) }).collect(),
        replies: all_replies(run, s.kept.runs >= TRUST, lab, s.asks).into_iter().map(|(k, v)| (k, kept(text(k, v)))).collect(),
        unread: s.kept.unread,
        typing: s.due.iter().any(|d| d.0 < now + 1_800),
    }
}

/// # Safety
/// On the hook's script thread, `original` the handler that gives his ped.
pub(crate) unsafe fn tick(image: usize, original: usize) {
    let now = crate::shop::now_ms();
    let Ok(mut s) = STATE.try_lock() else { return };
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
            (s.taking, s.selling, s.last) = (None, None, None);
        }
        s.clock(now);
        s.due.sort_by_key(|d| d.0);
        while s.due.first().is_some_and(|d| d.0 <= now) {
            let (_, kind, v) = s.due.remove(0);
            s.kept.say(kind, v);
            if matches!(kind, HEY | LATE) {
                menu::status("Brian texted you. Open Messages in VC Network.");
            }
        }
        if matches!(s.kept.run, Run::None | Run::Offered { .. }) && s.selling.is_none() && s.said.is_none() {
            shopprompt::offer(Source::Pete, None);
            return;
        }
        let me = call(original, &[]);
        let me = [me[0], me[1]];
        if me == [0; 2] {
            return;
        }
        let inventory = call(image + crate::shop::INVENTORY_ID_FROM_PED, &me)[0] as u32;
        let pos = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
        let speed = s.last.filter(|l| now > l.1).map_or(0.0, |(p, t)| (p[0] - pos[0]).hypot(p[1] - pos[1]) * 1000.0 / (now - t) as f32);
        s.last = Some((pos, now));
        if let Run::Fetch { drop, got, .. } = s.kept.run {
            fetch(image, inventory, &mut s, drop, got, pos, speed, now);
        }
        let wanted = call(image + GET_WANTED, &me)[0] as i32;
        if s.talk.is_some_and(|t| now >= t) {
            s.talk = None;
            let stars = if s.kept.big { BIG_STARS } else { STARS };
            if matches!(s.kept.run, Run::Deliver { .. }) && wanted < stars {
                call(image + SET_WANTED, &[me[0], me[1], stars as u64]);
                tracing::info!("pete: somebody talked: wanted level {wanted} -> {}", call(image + GET_WANTED, &me)[0] as i32);
                menu::status("Somebody talked. Lose the cops before you see Skeeter.");
            }
        }
        sell(image, inventory, &mut s, pos, wanted, now);
    }
}

/// # Safety
/// As `tick`.
#[expect(clippy::too_many_arguments)]
unsafe fn fetch(image: usize, inventory: u32, s: &mut State, drop: u8, got: u8, pos: Pos, speed: f32, now: u64) {
    let c = DROPS[usize::from(drop)];
    let far = (c[0] - pos[0]).hypot(c[1] - pos[1]);
    // SAFETY: by contract, throughout.
    unsafe {
        if far < SEEN + 40.0 && now >= s.looked {
            s.looked = now + 2_000;
            let mut b = BALE.lock().unwrap_or_else(|e| e.into_inner());
            if b.is_none() {
                let found = BALE_MODELS.iter().find(|m| call(image + IS_MODEL_IN_CDIMAGE, &[mm3(m)])[0] & 0xff != 0);
                tracing::info!("pete: the bales are {found:?}");
                *b = Some(found.map_or(0, |m| mm3(m)));
            }
            std::mem::drop(b);
            let mut moved = false;
            for i in (0..load_of(s.kept.big)).filter(|i| got & 1 << i == 0) {
                let p = bale(drop, i);
                // (Where the game knows of no surface: the sea's own height.)
                let top = [20.0, 120.0].into_iter().find_map(|z| crate::shopphotos::water(image, p[0], p[1], z)).unwrap_or(0.0);
                let at = [p[0], p[1], top - 0.1];
                // (A flood lifts them; the waves alone do not have them made anew.)
                if s.bales_at[i].is_none_or(|old| (old[2] - at[2]).abs() > 0.9) {
                    s.bales_at[i] = Some(at);
                    moved = true;
                }
            }
            if moved {
                tracing::info!("pete: bales at {:?}", s.bales_at);
                s.site(drop);
            }
        }
        if let Some((i, ticket, since, tries)) = s.taking {
            let Some(t) = ticket else {
                // Another load or sale was under way.
                if now >= since + 500 {
                    s.taking = match crate::shopbag::load(image, inventory, goods(s.kept.big), UNITS) {
                        Ok(t) => Some((i, Some(t), now, tries)),
                        Err(why) if tries < 20 => {
                            tracing::info!("pete: the weed waits: {why}");
                            Some((i, None, now, tries + 1))
                        }
                        Err(why) => {
                            tracing::warn!("pete: bale {i} without its weed: {why}");
                            s.took(i, now);
                            None
                        }
                    };
                }
                return;
            };
            if let Some(d) = crate::shopbag::take(t) {
                tracing::info!("pete: bale {i}: {d:?}");
                s.kept.loaded += d.moved;
                s.taking = None;
                s.took(i, now);
            } else if now > since + 25_000 {
                tracing::warn!("pete: bale {i}: no end of the load");
                s.taking = None;
                s.took(i, now);
            }
            return;
        }
        if speed < SLOW {
            let near = (0..load_of(s.kept.big)).filter(|i| got & 1 << i == 0).find(|&i| s.bales_at[i].is_some_and(|b| (b[0] - pos[0]).hypot(b[1] - pos[1]) < REACH && (b[2] - pos[2]).abs() < REACH_UP));
            if let Some(i) = near {
                s.taking = Some((i, None, 0, 0));
            }
        }
    }
}

/// # Safety
/// As `tick`.
unsafe fn sell(image: usize, inventory: u32, s: &mut State, pos: Pos, wanted: i32, now: u64) {
    if let Some((line, until)) = &s.said {
        if now < *until {
            shopprompt::offer(Source::Pete, Some((0.0, line.clone())));
            return;
        }
        s.said = None;
    }
    let pressed = shopprompt::pressed(Source::Pete);
    // SAFETY: by contract, throughout.
    unsafe {
        if let Some((ticket, pay, since)) = s.selling {
            let done = crate::shopbag::take(ticket);
            if done.is_none() && now < since + 25_000 {
                shopprompt::offer(Source::Pete, Some((0.0, "Skeeter is counting it.".into())));
                return;
            }
            s.selling = None;
            let left = crate::shopbag::carried(image, inventory, goods(s.kept.big));
            tracing::info!("pete: sold: {done:?}, {left} left, pays {pay}");
            if done.is_some_and(|d| d.moved == 0) {
                s.said = Some(("Skeeter could not take the bales. Try again.".into(), now + 4_000));
                return;
            }
            paid(s, pay, now);
            return;
        }
        let Run::Deliver { got, until } = s.kept.run else {
            shopprompt::offer(Source::Pete, None);
            return;
        };
        let here = s.skeeter.as_ref().filter(|a| a.ready).map(|a| (a.at[0] - pos[0]).hypot(a.at[1] - pos[1]) + if (a.at[2] - pos[2]).abs() < 3.0 { 0.0 } else { 100.0 });
        let Some(d) = here.filter(|&d| d < TALK) else {
            shopprompt::offer(Source::Pete, None);
            return;
        };
        if wanted > 0 {
            shopprompt::offer(Source::Pete, Some((d, "Skeeter won't deal with the cops around. Lose them first.".into())));
            return;
        }
        let carried = crate::shopbag::carried(image, inventory, goods(s.kept.big)).clamp(0, 999) as u32;
        let pay = pays(s.full(), got.into(), load_of(s.kept.big), s.epoch >= until, s.kept.loaded, carried);
        shopprompt::offer(Source::Pete, Some((d, format!("Hold Y   Sell the bales for {}", money(pay.into())))));
        if !pressed {
            return;
        }
        if pay == 0 {
            s.said = Some(("\"You came all the way out here with nothing?\"".into(), now + 5_000));
            let v = s.kept.runs;
            s.end();
            s.later(now, 6_000, LOST, v);
            return;
        }
        let n = carried.min(s.kept.loaded);
        if n == 0 {
            paid(s, pay, now);
            return;
        }
        match crate::shopbag::sell(image, inventory, goods(s.kept.big), n) {
            Ok(t) => s.selling = Some((t, pay, now)),
            Err(why) => {
                tracing::warn!("pete: not sold: {why}");
                s.said = Some(("Skeeter is busy. Try again in a moment.".into(), now + 3_000));
            }
        }
    }
}

fn paid(s: &mut State, pay: u32, now: u64) {
    let v = s.kept.runs;
    crate::shopbank::put(pay.into(), "Brian's run");
    s.kept.say(N_SOLD, pay);
    s.kept.runs += 1;
    s.end();
    s.later(now, 5_000, PAID, v);
    s.said = Some((format!("Skeeter paid {}. It is in the Bank of Hialeah.", money(pay.into())), now + 6_000));
    tracing::info!("pete: run {} paid {pay}", s.kept.runs);
}

/// Flat, open ground for him to stand on, if this is some: its height.
///
/// # Safety
/// As `call`; rays against the map only.
unsafe fn stands(image: usize, p: [f32; 2], place: u8) -> Option<f32> {
    // SAFETY: by contract.
    let down = |x: f32, y: f32| unsafe { ray(image, [x, y, 14.0], [x, y, -3.0], 1) }.map(|h| h.1[2]);
    let z = down(p[0], p[1])?;
    let flat = [[0.6, 0.0], [-0.6, 0.0], [0.0, 0.6], [0.0, -0.6]].iter().all(|d| down(p[0] + d[0], p[1] + d[1]).is_some_and(|q| (q - z).abs() < 0.35));
    if place == CAMP {
        // Planks, not mud: well over the water that is under them.
        // SAFETY: by contract.
        let top = [20.0, 120.0].into_iter().find_map(|h| unsafe { crate::shopphotos::water(image, p[0], p[1], h) }).unwrap_or(0.0);
        return (flat && (0.45..3.2).contains(&(z - top))).then_some(z);
    }
    // (Above the tide, and no roof or tree top.)
    (flat && (0.35..4.5).contains(&z)).then_some(z)
}

/// # Safety
/// On the rooms' maker thread.
pub(super) unsafe fn maker_tick(image: usize, maker: super::Maker, me: Entity, now: u64) {
    let Ok(mut g) = STATE.try_lock() else { return };
    let s = &mut *g;
    // SAFETY: by contract.
    unsafe { patrol(image, maker, me, s) };
    let delivers = matches!(s.kept.run, Run::Deliver { .. }) && modsave::ready();
    if !delivers && s.skeeter.is_none() {
        return;
    }
    // SAFETY: by contract, throughout.
    unsafe {
        let pos = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
        let place = s.kept.place;
        let c = s.ground.map_or(PLACES[usize::from(place)], |g| [g[0], g[1]]);
        let far = (c[0] - pos[0]).hypot(c[1] - pos[1]);
        if s.skeeter.is_some() && (far > LEAVE_AT || !delivers && far > 45.0) {
            let a = s.skeeter.take().unwrap_or_else(|| unreachable!());
            if let Some((_, holder, _)) = a.task {
                unpin(image, holder);
            }
            if a.entity != [0; 2] && call(image + DOES_EXIST, &a.entity)[0] & 0xff != 0 {
                let mut e = a.entity;
                call(image + MISSION_ENTITY, &[e[0], e[1], 1, 1]);
                call(image + DELETE_PED, &[e.as_mut_ptr() as u64]);
            }
            tracing::info!("pete: Skeeter went");
            return;
        }
        if let Some(a) = s.skeeter.as_mut() {
            if let Some((task, holder, since)) = a.task {
                let Some(b) = read(task, 0x40) else { return };
                let status = b.get(0x12).copied().unwrap_or(0);
                if !(5..=7).contains(&status) && now < since + 30_000 {
                    return;
                }
                let e = [u64_at(&b, 0x28), u64_at(&b, 0x30)];
                unpin(image, holder);
                a.task = None;
                if e[0] == 0 || call(image + DOES_EXIST, &e)[0] & 0xff == 0 {
                    tracing::warn!("pete: Skeeter not made as {} (status {status})", SKEETER_MODELS[a.model]);
                    s.skeeter = None;
                    SKIP.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    return;
                }
                a.entity = e;
                call(image + MISSION_ENTITY, &[e[0], e[1], 1, 1]);
                call(image + SET_HEADING, &[e[0], e[1], u64::from(a.at[3].to_radians().to_bits())]);
                for (native, v) in [(BLOCK_EVENTS, 1u64), (KEEP_TASK, 1), (INVINCIBLE, 1)] {
                    call(image + native, &[e[0], e[1], v]);
                }
                call(image + FLEE_ATTRIBUTES, &[e[0], e[1], 0, 0]);
                call(image + staff::SCENARIO_IN_PLACE, &[e[0], e[1], u64::from(crate::shop::joaat(b"dps_stand")), 0, 1, 0, u64::from((-1.0f32).to_bits()), 0]);
                let at = unplace(&call(image + GET_COORDS, &[e[0], e[1], 1]));
                a.ready = true;
                tracing::info!("pete: Skeeter ({}) at {at:?}", SKEETER_MODELS[a.model]);
            } else if a.entity != [0; 2] && call(image + DOES_EXIST, &a.entity)[0] & 0xff == 0 {
                tracing::info!("pete: Skeeter is gone: made again");
                s.skeeter = None;
            }
            return;
        }
        if far > MAKE_AT {
            s.ground_since = None;
            return;
        }
        // (The ground shows a while after he comes near.)
        let since = *s.ground_since.get_or_insert(now);
        if s.ground.is_none() {
            if now < since + 1_500 {
                return;
            }
            // (Looked for again each half second.)
            if now < s.look_ground {
                return;
            }
            s.look_ground = now + 500;
            let all = spots(place);
            let found = all.iter().find_map(|&p| Some((p, stands(image, p, place)?)));
            let Some((p, z)) = found else {
                if now > since + 12_000 {
                    // None is good: the first that has any ground.
                    let any = all.iter().find_map(|&p| ray(image, [p[0], p[1], 14.0], [p[0], p[1], -1.0], 1).map(|h| (p, h.1[2])));
                    let (p, z) = any.unwrap_or((all[0], 1.5));
                    tracing::warn!("pete: no open ground at place {place}: {p:?} at {z}");
                    s.ground = Some([p[0], p[1], z, 270.0]);
                }
                return;
            };
            tracing::info!("pete: Skeeter's place {place}: {p:?} at {z:.2} (he at {pos:.2?}), {} vehicles near", vehicles_near(image, [p[0], p[1], z], 30.0).len());
            s.ground = Some([p[0], p[1], z, 270.0]);
            crate::shopmap::refresh();
        }
        let Some(mut at) = s.ground else { return };
        // He looks to where the other comes from.
        at[3] = (-(pos[0] - at[0])).atan2(pos[1] - at[1]).to_degrees().rem_euclid(360.0);
        let from = SKIP.load(std::sync::atomic::Ordering::Relaxed);
        if from > 5 {
            return;
        }
        let Some(model) = (0..SKEETER_MODELS.len()).map(|i| (i + from) % SKEETER_MODELS.len()).find(|&i| call(image + IS_MODEL_IN_CDIMAGE, &[mm3(SKEETER_MODELS[i])])[0] & 0xff != 0) else {
            tracing::warn!("pete: none of Skeeter's models is in the game");
            SKIP.store(9, std::sync::atomic::Ordering::Relaxed);
            return;
        };
        if let Some((task, holder)) = staff::ask(image, maker, mm3(SKEETER_MODELS[model]), at) {
            s.skeeter = Some(Actor { task: Some((task, holder, now)), entity: [0; 2], at, ready: false, model });
        }
    }
}

// The Kingfishers' patrol: their airboat, two of them in it, set in the
// water behind him once he has all of the bales, and after him from there.

const AIRBOAT: &str = "airgator";
const KINGFISHERS: [&str; 2] = ["g_m_m_kingfishers_00", "g_f_m_kingfishers_00"];
const REQUEST_MODEL: Addr = Addr(0x446_1060);
const MODEL_LOADED: Addr = Addr(0x446_95e0);
const MODEL_RELEASE: Addr = Addr(0x446_0770);
const SET_COORDS: Addr = Addr(0x3c1_3760);
const SET_ROTATION: Addr = Addr(0x3c1_4d00);
const GET_HEADING: Addr = Addr(0x3c0_9ed0);
const BOAT_ANCHOR: Addr = Addr(0x4a8_e620);
const ENGINE_ON: Addr = Addr(0x4a9_3160);
const DELETE_VEHICLE: Addr = Addr(0x4a8_0530);
const PED_IN_SEAT: Addr = Addr(0x4a8_4370);
const INTO_VEHICLE: Addr = Addr(0x4bf_8ea0);
const DEAD_OR_DYING: Addr = Addr(0x4bd_0030);
const SET_REL: Addr = Addr(0x4bd_a5d0);
const REL_BETWEEN: Addr = Addr(0x4bd_b410);
const ACCURACY: Addr = Addr(0x4bd_78e0);
const COMBAT_ATTR: Addr = Addr(0x3cd_7a40);
const GIVE_LOADOUT: Addr = Addr(0x4a8_7ea0);
const COMBAT_PED: Addr = Addr(0x44c_4990);
/// TASK_BOAT_MISSION (driver 2, boat 2, target boat 2, target ped 2, place 2,
/// mission, speed, style, radius, boat flags).
const BOAT_MISSION: Addr = Addr(0x44c_44d0);
/// joaat rel_player_enemy, rel_player_ally, lo_criminal, loadout.
const ENEMY: u64 = 0x4bad_542c;
const ALLY: u64 = 0xa448_ef1c;
const LOADOUT: u64 = 0xad84_84f0;
const LOADOUT_STAGE: u64 = 0x0665_32dd;

/// They set out this far off; are lost beyond that; and give up after this.
const BEHIND: [f32; 3] = [150.0, 115.0, 200.0];
const LOST_AT: f32 = 420.0;
const GIVE_UP: u64 = 6 * 60_000;

enum Step {
    Boat { task: usize, pin: [u64; 4], since: u64 },
    /// The crew, one after the other.
    Crew { asked: Option<(usize, [u64; 4], u64)>, tries: u8 },
    After,
    /// Down, lost or done: taken away once he is not near.
    Over,
}

struct Patrol {
    step: Step,
    boat: Entity,
    at: [f32; 4],
    crew: Vec<Entity>,
    since: u64,
    told: u64,
    /// How far off it was then, and whether the driver was told otherwise.
    gap: f32,
    other_way: bool,
    logged: u64,
}

/// Those that are out, and the next to come.
///
/// # Safety
/// As `maker_tick`.
unsafe fn patrol(image: usize, maker: super::Maker, me: Entity, s: &mut State) {
    let now = crate::shop::now_ms();
    let delivers = matches!(s.kept.run, Run::Deliver { .. });
    // SAFETY: by contract.
    unsafe {
        s.patrol.retain_mut(|p| one(image, maker, me, delivers, p, now));
        // (One at a time is made.)
        if s.boats > 0 && s.patrol.iter().all(|p| matches!(p.step, Step::After | Step::Over)) {
            sets_out(image, maker, me, s, delivers, now);
        }
    }
}

/// # Safety
/// As `maker_tick`.
unsafe fn sets_out(image: usize, maker: super::Maker, me: Entity, s: &mut State, delivers: bool, now: u64) {
    // SAFETY: by contract, throughout.
    unsafe {
        let here = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
        let Some(due) = s.raid.filter(|&t| now >= t) else { return };
        if !delivers || now > due + 90_000 || image + BOAT_MISSION == 0 {
            tracing::info!("pete: {} boat(s) did not come", s.boats);
            (s.raid, s.boats) = (None, 0);
            return;
        }
        let model = mm3(AIRBOAT);
        call(image + REQUEST_MODEL, &[model]);
        if call(image + MODEL_LOADED, &[model])[0] & 0xff == 0 || !spawn_allowed(image) {
            return;
        }
        static LOOK: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        if now < LOOK.load(std::sync::atomic::Ordering::Relaxed) {
            return;
        }
        LOOK.store(now + 1_000, std::sync::atomic::Ordering::Relaxed);
        // (The second comes from his side.)
        let turned = if s.patrol.is_empty() { 0.0 } else { 90.0 };
        let facing = f32::from_bits(call(image + GET_HEADING, &me)[0] as u32).to_degrees() + turned;
        let Some(at) = set_out(here, facing, |x, y| {
            let top = [20.0, 120.0].into_iter().find_map(|z| crate::shopphotos::water(image, x, y, z))?;
            let bed = ray(image, [x, y, top + 6.0], [x, y, top - 30.0], 1).map(|h| h.1[2]);
            bed.is_none_or(|b| b < top - 0.8).then_some(top)
        }) else { return };
        s.boats -= 1;
        // (The next has as long to find its water.)
        s.raid = (s.boats > 0).then_some(now + 8_000);
        let Some((task, pin)) = lottest::start_vehicle(image, maker.native, model, at) else {
            tracing::warn!("pete: the airboat was not started");
            return;
        };
        tracing::info!("pete: the Kingfishers set out from {at:.0?}, he is at {here:.0?}, {} more to come", s.boats);
        s.patrol.push(Patrol { step: Step::Boat { task, pin, since: now }, boat: [0; 2], at, crew: Vec::new(), since: now, told: 0, gap: 0.0, other_way: false, logged: 0 });
    }
}

/// One boat's step; false once it is done with.
///
/// # Safety
/// As `maker_tick`.
unsafe fn one(image: usize, maker: super::Maker, me: Entity, delivers: bool, p: &mut Patrol, now: u64) -> bool {
    // SAFETY: by contract, throughout.
    unsafe {
        let pos = |e: Entity| unplace(&call(image + GET_COORDS, &[e[0], e[1], 1]));
        let there = |e: Entity| e != [0; 2] && call(image + DOES_EXIST, &e)[0] & 0xff != 0;
        let here = pos(me);
        let mut over = None;
        match &mut p.step {
            Step::Boat { task, pin, since } => {
                let Some((e, status)) = lottest::poll(image, *task, pin, *since, now) else { return true };
                call(image + MODEL_RELEASE, &[mm3(AIRBOAT)]);
                if e == [0; 2] {
                    tracing::warn!("pete: no airboat (status {status})");
                    return false;
                }
                p.boat = e;
                let (q, r) = (place([p.at[0], p.at[1], p.at[2] + 0.4]), place([0.0, 0.0, p.at[3].to_radians()]));
                call(image + MISSION_ENTITY, &[e[0], e[1], 1, 1]);
                call(image + SET_COORDS, &[e[0], e[1], q[0], q[1], 0, 0, 0, 0, 0]);
                call(image + SET_ROTATION, &[e[0], e[1], r[0], r[1], 2, 1]);
                call(image + BOAT_ANCHOR, &[e[0], e[1], 1]);
                p.step = Step::Crew { asked: None, tries: 0 };
            }
            Step::Crew { asked, tries } => {
                if !there(p.boat) {
                    tracing::warn!("pete: the airboat is gone before its crew came");
                    over = Some("");
                } else if let Some((task, pin, since)) = asked {
                    let Some((e, status)) = lottest::poll(image, *task, pin, *since, now) else { return true };
                    *asked = None;
                    if e == [0; 2] {
                        *tries += 1;
                        tracing::warn!("pete: a Kingfisher was not made (status {status})");
                    } else {
                        // The wheel first, then the seat beside.
                        let seat = if p.crew.is_empty() { u64::from(u32::MAX) } else { 0 };
                        call(image + MISSION_ENTITY, &[e[0], e[1], 1, 1]);
                        call(image + INTO_VEHICLE, &[e[0], e[1], p.boat[0], p.boat[1], seat]);
                        call(image + SET_REL, &[e[0], e[1], ENEMY]);
                        call(image + REL_BETWEEN, &[5, ENEMY, ALLY]);
                        call(image + FLEE_ATTRIBUTES, &[e[0], e[1], 0, 0]);
                        // (Always fights, does not flee, shoots from the boat, stays in it.)
                        for (what, on) in [(7u64, 1u64), (43, 1), (8, 0), (6, 1), (61, 1), (75, 0)] {
                            call(image + COMBAT_ATTR, &[e[0], e[1], what, on]);
                        }
                        call(image + ACCURACY, &[e[0], e[1], 22]);
                        call(image + GIVE_LOADOUT, &[e[0], e[1], LOADOUT, LOADOUT_STAGE]);
                        p.crew.push(e);
                    }
                } else if p.crew.len() == 2 || *tries >= 3 {
                    if p.crew.is_empty() {
                        over = Some("");
                    } else {
                        let b = p.boat;
                        call(image + BOAT_ANCHOR, &[b[0], b[1], 0]);
                        call(image + ENGINE_ON, &[b[0], b[1], 1, 1, 0]);
                        tracing::info!("pete: {} Kingfishers after him", p.crew.len());
                        menu::status("A Kingfisher patrol is after you.");
                        p.step = Step::After;
                    }
                } else {
                    let name = KINGFISHERS[(p.crew.len() + usize::from(*tries)) % 2];
                    let at = [p.at[0], p.at[1], p.at[2] + 1.6, p.at[3]];
                    match staff::ask(image, maker, mm3(name), at) {
                        Some((task, pin)) => *asked = Some((task, pin, now)),
                        None => *tries += 1,
                    }
                }
                if now > p.since + 60_000 {
                    over = Some("");
                }
            }
            Step::After => {
                let up: Vec<Entity> = p.crew.iter().copied().filter(|&e| there(e) && call(image + DEAD_OR_DYING, &[e[0], e[1], 1])[0] & 0xff == 0).collect();
                let lead = up.first().map_or([f32::MAX; 3], |&e| pos(e));
                let gap = (lead[0] - here[0]).hypot(lead[1] - here[1]);
                if up.is_empty() {
                    over = Some("The Kingfishers are down.");
                } else if gap > LOST_AT || now > p.since + GIVE_UP {
                    over = Some("You lost the Kingfishers.");
                } else if !delivers && gap > 150.0 {
                    over = Some("");
                } else if now >= p.told + 6_000 {
                    // (Not closer in the last while, and not near: another way.)
                    let first = p.told == 0;
                    if !first && !p.other_way && gap > 70.0 && gap > p.gap - 5.0 {
                        p.other_way = true;
                        tracing::info!("pete: the airboat does not come ({gap:.0} m): as a fight");
                    }
                    (p.told, p.gap) = (now, gap);
                    let b = p.boat;
                    let d = call(image + PED_IN_SEAT, &[b[0], b[1], u64::from(u32::MAX)]);
                    for &e in &up {
                        if e == [d[0], d[1]] && !p.other_way {
                            let f = |v: f32| u64::from(v.to_bits());
                            // Attack, 32 m/s, the avoiding style, close by, open water.
                            call(image + BOAT_MISSION, &[e[0], e[1], b[0], b[1], 0, 0, me[0], me[1], 0, 0, 6, f(32.0), 786_469, f(12.0), 1_071]);
                        } else if first || p.other_way {
                            call(image + COMBAT_PED, &[e[0], e[1], me[0], me[1], 0, 0, u64::from(u32::MAX), 0]);
                        }
                    }
                }
                if now >= p.logged + 10_000 {
                    p.logged = now;
                    tracing::info!("pete: patrol {gap:.0} m off, {} up", up.len());
                }
            }
            Step::Over => {
                let near = |e: Entity| there(e) && { let a = pos(e); (a[0] - here[0]).hypot(a[1] - here[1]) < 180.0 };
                if near(p.boat) || p.crew.iter().any(|&e| near(e)) {
                    return true;
                }
                for &e in p.crew.iter().filter(|&&e| there(e)) {
                    let mut h = e;
                    call(image + MISSION_ENTITY, &[e[0], e[1], 1, 1]);
                    call(image + DELETE_PED, &[h.as_mut_ptr() as u64]);
                }
                if there(p.boat) {
                    let mut h = p.boat;
                    call(image + MISSION_ENTITY, &[h[0], h[1], 1, 1]);
                    call(image + DELETE_VEHICLE, &[h.as_mut_ptr() as u64]);
                }
                tracing::info!("pete: the patrol is taken away");
                return false;
            }
        }
        if let Some(line) = over {
            tracing::info!("pete: the patrol is over: {line}");
            if !line.is_empty() {
                menu::status(line);
            }
            p.step = Step::Over;
        }
        true
    }
}

/// Water behind him to set out from, else beside, with the heading to him.
fn set_out(here: Pos, facing: f32, water: impl Fn(f32, f32) -> Option<f32>) -> Option<[f32; 4]> {
    for d in BEHIND {
        for turn in [180.0f32, 155.0, 205.0, 130.0, 230.0, 100.0, 260.0, 70.0, 290.0] {
            // (0 north, counter-clockwise.)
            let a = (facing + turn).to_radians();
            let (x, y) = (here[0] - a.sin() * d, here[1] + a.cos() * d);
            if let Some(top) = water(x, y) {
                return Some([x, y, top, (facing + turn + 180.0).rem_euclid(360.0)]);
            }
        }
    }
    None
}

static SKIP: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// # Safety
/// Once for each holder that was pinned.
unsafe fn unpin(image: usize, mut holder: [u64; 4]) {
    // SAFETY: by contract.
    unsafe {
        let unpin: extern "win64" fn(*mut u64) = std::mem::transmute(image + TASK_UNPIN);
        unpin(holder.as_mut_ptr());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brian_lets_the_lab_and_asks_twice_before_he_takes_it_back() {
        let mut s = state();
        let was = std::mem::take(&mut s.kept);
        let mut lab = Lab { a_day: 5_000, ..Lab::default() };
        assert_eq!(all_replies(Run::None, false, lab, false).iter().map(|&(k, v)| text(k, v)).collect::<Vec<_>>(), ["Got any work?", "Rent me the lab, $5,000 a day"]);
        assert_eq!(s.sent_lab(ME_RENT, lab, 10), Some(ME_RENT));
        lab = Lab { owned: true, rented: true, ..lab };
        // (Not offered: nothing is sent.)
        assert_eq!((s.sent_lab(ME_RENT, lab, 30), s.sent_lab(ME_SURE, lab, 30)), (None, None));
        assert_eq!(s.sent_lab(ME_BACK, lab, 30), None);
        assert_eq!(all_replies(Run::None, true, lab, s.asks), [(ME_SURE, 0), (ME_KEEP, 0)]);
        assert_eq!(s.sent_lab(ME_SURE, lab, 40), Some(ME_SURE));
        // Bought: only the runs are left.
        assert_eq!(all_replies(Run::None, false, Lab { owned: true, ..Lab::default() }, false), [(ME_ASK, 0)]);
        assert!((0..KINDS).all(|k| !text(k, 3).is_empty() && text(k, 3).is_ascii()));
        s.kept = was;
        s.due.clear();
        s.asks = false;
    }

    #[test]
    fn every_text_is_there_and_fits() {
        for k in 0..KINDS {
            for v in 0..4 {
                let t = text(k, v);
                assert!(!t.is_empty() && t.len() <= 80 && t.is_ascii(), "{k}: {t}");
            }
            assert_eq!(k <= ME_OFF || k == ME_BIG || (ME_RENT..=ME_OWE).contains(&k), who(k) == Who::Me);
        }
        assert_eq!(kept("same".into()).as_ptr(), kept("same".into()).as_ptr());
        for run in [Run::None, Run::Offered { told: false }, Run::Offered { told: true }, Run::Fetch { drop: 0, got: 0, until: 0 }, Run::Deliver { got: 1, until: 0 }] {
            assert!([false, true].iter().flat_map(|&t| replies(run, t)).collect::<Vec<_>>().iter().all(|&k| who(k) == Who::Me));
        }
    }

    #[test]
    fn he_is_kept_with_the_save() {
        assert!(Kept::default().lines().is_empty());
        for run in [Run::None, Run::Offered { told: true }, Run::Fetch { drop: 20, got: 5, until: 99_000 }, Run::Deliver { got: 4, until: 7 }] {
            let k = Kept { run, rest: 1_234, runs: 3, loaded: 15, pay: 57_500, place: 1, hot: true, gang: true, big: true, big_pay: 150_000, unread: 2, log: vec![(PAY, 60_000), (ME_YES, 0), (N_SOLD, 60_000)] };
            assert_eq!(Kept::parse(&k.lines()), k);
        }
        // A save of before the prices.
        let old = Kept::parse(&["pete 3 0 4 9 5 1 20 0 7.0 2.0".into()]);
        assert_eq!((old.run, old.loaded, old.pay, old.place, old.log.len()), (Run::Deliver { got: 4, until: 9 }, 20, 0, 0, 2));
        let odd = Kept::parse(&["pete 2 77 0 5 0 0 0 0 99.1 x 7.0".into()]);
        assert_eq!((odd.run, odd.log.len()), (Run::Fetch { drop: 20, got: 0, until: 5 }, 1));
    }

    #[test]
    fn a_run_from_the_offer_to_the_last_bale() {
        let mut s = State { kept: Kept::default(), generation: 0, due: Vec::new(), next: 0, epoch: 10 * 24 * HOUR + 12 * HOUR, photo: None, asks: false, taking: None, selling: None, bales_at: [None; BALES], looked: 0, last: None, skeeter: None, ground: None, drop_before: None, talk: None, raid: None, boats: 0, patrol: Vec::new(), ground_since: None, look_ground: 0, said: None };
        // Not by day.
        s.clock(1);
        assert_eq!(s.kept.run, Run::None);
        s.sent(ME_ASK, 1);
        assert_eq!((s.kept.run, s.due[0].1), (Run::None, DAY));
        s.due.clear();
        s.epoch += 9 * HOUR;
        s.clock(2);
        assert_eq!((s.kept.run, s.due[0].1), (Run::Offered { told: false }, HEY));
        s.sent(ME_YES, 3);
        assert_eq!(s.kept.run, Run::Offered { told: false });
        s.sent(ME_WHAT, 3);
        s.sent(ME_YES, 4);
        let Run::Fetch { got: 0, until, .. } = s.kept.run else { panic!() };
        assert_eq!(until, 11 * 24 * HOUR + SUNUP * HOUR);
        for i in 0..FEW {
            s.took(i, 5);
        }
        assert_eq!(s.kept.run, Run::Deliver { got: 4, until });
        paid(&mut s, 60_000, 6);
        assert_eq!((s.kept.run, s.kept.runs, s.kept.rest), (Run::None, 1, s.epoch + REST));
        s.clock(7);
        assert_eq!(s.kept.run, Run::None);
        // Too late with none, and with some.
        s.kept.run = Run::Fetch { drop: 1, got: 0, until: s.epoch };
        s.clock(8);
        assert_eq!(s.kept.run, Run::None);
        s.kept.run = Run::Fetch { drop: 1, got: 0b101, until: s.epoch };
        s.clock(9);
        assert_eq!(s.kept.run, Run::Deliver { got: 2, until: s.epoch });
    }

    #[test]
    fn after_five_runs_he_has_cocaine_too() {
        let k = Kept { run: Run::Offered { told: false }, runs: TRUST - 1, ..Kept::default() };
        let mut s = State { kept: k, generation: 0, due: Vec::new(), next: 0, epoch: 10 * 24 * HOUR + 21 * HOUR, photo: None, asks: false, taking: None, selling: None, bales_at: [None; BALES], looked: 0, last: None, skeeter: None, ground: None, drop_before: None, talk: None, raid: None, boats: 0, patrol: Vec::new(), ground_since: None, look_ground: 0, said: None };
        s.sent(ME_WHAT, 1);
        s.sent(ME_BIG, 2);
        assert_eq!((s.kept.run, s.kept.big), (Run::Offered { told: true }, false));
        s.kept.runs = TRUST;
        s.due.clear();
        s.tell(3, 1);
        assert_eq!(s.due.last().map(|d| (d.1, d.2)), Some((BIG, s.kept.big_pay)));
        assert!((112_000..=200_000).contains(&s.kept.big_pay));
        s.sent(ME_BIG, 4);
        assert!(s.kept.big && s.kept.pay == s.kept.big_pay);
        (s.kept.hot, s.kept.gang) = (true, true);
        for i in 0..BALES - 1 {
            s.took(i, 5);
        }
        assert!(matches!(s.kept.run, Run::Fetch { .. }) && Kept::parse(&s.kept.lines()) == s.kept);
        s.took(BALES - 1, 5);
        assert!(matches!(s.kept.run, Run::Deliver { got: 6, .. }) && s.boats == 2 && s.talk < s.raid);
        assert_eq!(pays(150_000, 6, load_of(true), false, 30, 30), 150_000);
        paid(&mut s, 150_000, 6);
        assert!(!s.kept.big && text(N_BALE, 603) == "3 of 6 bales picked up" && text(N_BALE, 2) == "2 of 4 bales picked up");
        let hot = (0..1_000).filter(|&i| (chance(i, 7) >> 32) % 100 < 60).count();
        assert!((540..660).contains(&hot), "{hot}");
    }

    #[test]
    fn he_pays_for_what_comes() {
        assert_eq!(pays(60_000, 4, FEW, false, 20, 20), 60_000);
        assert_eq!(pays(60_000, 4, FEW, false, 20, 99), 60_000);
        assert_eq!(pays(60_000, 2, FEW, false, 10, 10), 30_000);
        assert_eq!(pays(60_000, 4, FEW, true, 20, 20), 45_000);
        assert_eq!(pays(60_000, 4, FEW, false, 20, 5), 15_000);
        assert_eq!(pays(60_000, 4, FEW, false, 20, 0), 0);
        // The game gave no weed: not his fault.
        assert_eq!(pays(60_000, 4, FEW, false, 0, 0), 60_000);
        assert_eq!(sunup(5 * HOUR), 9 * HOUR);
        assert_eq!(sunup(21 * HOUR), 31 * HOUR);
        assert!(night(22 * HOUR) && night(HOUR) && !night(12 * HOUR) && !night(5 * HOUR));
    }

    #[test]
    fn the_price_and_the_place_change() {
        let all: Vec<u32> = (0..400).map(|i| tonight(60_000, chance(1_568_000_000 + i * 86_400, i as u32))).collect();
        let (lo, hi) = (all.iter().min().unwrap(), all.iter().max().unwrap());
        assert!((45_000..=46_500).contains(lo) && (78_000..=80_000).contains(hi), "{lo} {hi}");
        assert!(all.iter().all(|p| p % 500 == 0) && all.windows(2).filter(|w| w[0] == w[1]).count() < 20);
        let old = (0..3_000).filter(|&i| (chance(i * 4_111, 3) >> 24).is_multiple_of(OLD_ONE_IN)).count();
        assert!((400..600).contains(&old), "{old}");
        // The camp's: his own place first, all within reach of the walk.
        let s = spots(CAMP);
        assert_eq!(s[0], PLACES[0]);
        assert!(s.iter().all(|p| (p[0] - s[0][0]).hypot(p[1] - s[0][1]) < 14.0));
    }

    #[test]
    fn the_patrol_sets_out_from_water_behind_him_and_heads_for_him() {
        // He goes north: they start south of him, heading north.
        let a = set_out([10.0, 20.0, 0.0], 0.0, |_, _| Some(0.5)).unwrap();
        assert!((a[0] - 10.0).abs() < 0.1 && (a[1] + 130.0).abs() < 0.1 && a[2] == 0.5);
        assert!(a[3] < 0.1 || a[3] > 359.9);
        // Land behind: somewhere else, still heading for him.
        let b = set_out([0.0; 3], 90.0, |x, _| (x < 0.0).then_some(0.0)).unwrap();
        let (s, c) = b[3].to_radians().sin_cos();
        let d = b[0].hypot(b[1]);
        assert!((b[0] - s * d).abs() < 0.5 && (b[1] + c * d).abs() < 0.5, "{b:?}");
        assert!(set_out([0.0; 3], 0.0, |_, _| None).is_none());
        let all: Vec<_> = (0..100).map(|r| trouble(r, 35, 40)).collect();
        assert_eq!((all.iter().filter(|t| t.0).count(), all.iter().filter(|t| t.1).count()), (35, 40));
        assert!(all.iter().all(|t| !(t.0 && t.1)));
    }

    #[test]
    fn the_places() {
        for (i, a) in DROPS.iter().enumerate() {
            assert!(DROPS[i + 1..].iter().all(|b| (a[0] - b[0]).hypot(a[1] - b[1]) > 500.0));
        }
        for i in 0..BALES {
            assert!(SPREAD[i][0].hypot(SPREAD[i][1]) < 60.0);
            assert!((i + 1..BALES).all(|k| (SPREAD[i][0] - SPREAD[k][0]).hypot(SPREAD[i][1] - SPREAD[k][1]) > 2.0 * REACH));
        }
        assert!(is_marker(BLIP | 1) && is_marker(BLIP | 9) && !is_marker(0x504b_0003));
        assert_eq!(place([1.0, 2.0, 3.0]).len(), 2);
    }
}
