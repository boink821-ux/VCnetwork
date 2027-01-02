//! Brian's runs (a contact in Messages; Pete's until 2026-12-24, and still so
//! in the save's lines and the settings' names): he runs the smuggling, his
//! pilot drops bales by night off the south-west coast, now and then on an
//! island's shore; they are fetched by boat within a day and sold to Skeeter,
//! who waits at a shack on a point of the Grassrivers. A bale is taken up by
//! coming close to it, without a prompt, so that nothing is in the way at the
//! wheel. What it holds is the game's own weed, in the game's own bag.
//!
//! His three big jobs (the Coast Guard's station, the air base, Hamlet's police
//! station) are a box or a pile to take
//! from: what comes out of it is the mod's own load (shopcargo.rs), no item of
//! the game's.
//!
//! The script thread keeps the run and its texts (kept with the save, tag
//! `pete`); the rooms' maker thread makes the bales (a site's extras) and
//! Skeeter.

use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU8, AtomicU32, Ordering};
use crate::shopbrian::{Lab, Says};
use super::{call, lottest, mm3, place, ray, read, spawn_allowed, staff, u64_at, unplace, vehicles_near, Extra, IS_MODEL_IN_CDIMAGE};
use crate::modaddr::Addr;
use crate::modsave;
use crate::shopconfig::{self, K};
use crate::shopmap::{Marker, Status, Want};
use crate::shop::Item;
use crate::shopmoney::money;
use crate::shopprompt::{self, Hang, Source};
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
/// What a run that is talked about brings, at the bale that gives it away; a
/// big one.
const STARS: i32 = 3;
const BIG_STARS: i32 = 4;
/// Runs before he has cocaine for him too.
const TRUST: u32 = 5;

/// Where a load comes down: open water, all of it inside the owner's red line
/// round Leonida Bay and the Grassrivers (his drawing of 2026-12-27, fitted to
/// the game's map to some 10 m), as is all of SHORES.
const DROPS: [[f32; 2]; 10] = [
    [-4140.0, -6006.0], [-5239.0, -4454.0], [-4860.0, -5912.0], [-5250.0, -5270.0], [-4397.0, -5064.0], [-4771.0, -5422.0], [-4445.0, -5717.0],
    [-4103.0, -5485.0], [-4524.0, -6143.0], [-4903.0, -4728.0],
];
/// Drops with a place for each bale. The first 10 are by a beach or an island
/// (the owner's word, 2026-12-27: "sometimes the drop fall on land"): the second
/// lies on the sand, and in most the fourth. The others are in the bay and the
/// marsh, all in the water. Numbers go on after DROPS.
const SHORES: [[[f32; 2]; BALES]; 22] = [
    [[-5345.0, -4265.0], [-4934.0, -4044.0], [-4687.0, -3896.0], [-4829.0, -4275.0], [-5076.0, -4333.0], [-5213.0, -4044.0]],
    [[-5081.0, -4354.0], [-5018.0, -4007.0], [-5260.0, -4080.0], [-4818.0, -4217.0], [-5334.0, -4328.0], [-4776.0, -3933.0]],
    [[-5081.0, -4433.0], [-4818.0, -4222.0], [-5318.0, -4280.0], [-5124.0, -4086.0], [-4692.0, -4475.0], [-4892.0, -3954.0]],
    [[-4418.0, -4838.0], [-4497.0, -4554.0], [-4371.0, -4317.0], [-4676.0, -4359.0], [-4929.0, -4428.0], [-4734.0, -4759.0]],
    [[-4150.0, -5206.0], [-4329.0, -4586.0], [-4482.0, -4964.0], [-4087.0, -4933.0], [-3903.0, -4517.0], [-3892.0, -5185.0]],
    [[-4113.0, -5380.0], [-3582.0, -5217.0], [-4155.0, -5017.0], [-3903.0, -5112.0], [-3692.0, -5496.0], [-3997.0, -4817.0]],
    [[-3561.0, -5659.0], [-3256.0, -5306.0], [-3571.0, -5401.0], [-3829.0, -5259.0], [-3250.0, -5596.0], [-3808.0, -5517.0]],
    [[-4255.0, -5438.0], [-3892.0, -5128.0], [-3871.0, -5596.0], [-3745.0, -5370.0], [-4087.0, -5833.0], [-3603.0, -5596.0]],
    [[-4040.0, -5912.0], [-3961.0, -5443.0], [-3671.0, -5538.0], [-3771.0, -5806.0], [-3882.0, -6127.0], [-3419.0, -5575.0]],
    [[-3782.0, -6311.0], [-3661.0, -6054.0], [-3929.0, -6069.0], [-3761.0, -5791.0], [-3445.0, -6185.0], [-3524.0, -5696.0]],
    [[-4918.0, -3965.0], [-4666.0, -4275.0], [-4403.0, -3912.0], [-4387.0, -4175.0], [-4655.0, -3933.0], [-4261.0, -3680.0]],
    [[-4634.0, -4217.0], [-4397.0, -4386.0], [-4382.0, -4717.0], [-4613.0, -4554.0], [-3919.0, -4375.0], [-4140.0, -4596.0]],
    [[-4208.0, -4280.0], [-4671.0, -4170.0], [-4545.0, -3944.0], [-4076.0, -3833.0], [-4471.0, -4333.0], [-4334.0, -3775.0]],
    [[-4366.0, -3796.0], [-3950.0, -3607.0], [-4197.0, -3554.0], [-3819.0, -3944.0], [-4087.0, -3875.0], [-4240.0, -4086.0]],
    [[-5066.0, -4733.0], [-4860.0, -4391.0], [-4808.0, -4870.0], [-5239.0, -4528.0], [-5181.0, -4228.0], [-4592.0, -4512.0]],
    [[-4855.0, -4764.0], [-4529.0, -5070.0], [-4608.0, -4543.0], [-4324.0, -4885.0], [-4803.0, -5159.0], [-5050.0, -4991.0]],
    [[-5097.0, -5843.0], [-4887.0, -6001.0], [-5281.0, -6048.0], [-5318.0, -5491.0], [-5066.0, -5580.0], [-5408.0, -5764.0]],
    [[-3634.0, -5427.0], [-3429.0, -5648.0], [-3782.0, -5954.0], [-4076.0, -5491.0], [-3377.0, -5391.0], [-3961.0, -5738.0]],
    [[-5329.0, -4586.0], [-5518.0, -5001.0], [-5602.0, -4733.0], [-5239.0, -5233.0], [-5197.0, -4870.0], [-5550.0, -5301.0]],
    [[-4255.0, -5533.0], [-4629.0, -5685.0], [-4818.0, -5417.0], [-4508.0, -5312.0], [-4203.0, -5080.0], [-4555.0, -4964.0]],
    [[-3577.0, -4270.0], [-3634.0, -3928.0], [-3455.0, -3659.0], [-3345.0, -3986.0], [-3840.0, -3749.0], [-4071.0, -3886.0]],
    [[-3350.0, -3980.0], [-3503.0, -4207.0], [-3098.0, -4038.0], [-3761.0, -4317.0], [-3619.0, -3975.0], [-3261.0, -4286.0]],
];
const PLACES_OF_DROPS: usize = DROPS.len() + SHORES.len();
/// The most bales of any run, and those of the usual one.
const BALES: usize = 6;
const FEW: usize = 4;
/// At sea: one in the middle, the others this far round it (metres, degrees),
/// so that any two are 250 to 490 m apart ("spread out farther", the owner,
/// 2026-12-27). The whole is turned another way
/// each run.
const RING: f32 = 255.0;
const ROUND: [f32; BALES - 1] = [0.0, 144.0, 216.0, 72.0, 288.0];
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
/// One on land: he has to get out for it.
const REACH_LAND: f32 = 3.0;
/// The ground under a bale is known this near.
const GROUND_AT: f32 = 80.0;
const SLOW: f32 = 9.0;
const SEEN: f32 = 740.0;
/// A bale in the water moves with it this near.
const BOBS: f32 = 130.0;
pub(super) const SITE: u32 = 0x5045_5445;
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
/// He writes, and takes no for an answer, between these hours.
const DUSK: i64 = 20;
const LAST_CALL: i64 = 4;
/// What a run gets, and when he says that little of it is left.
const A_DAY: i64 = 24 * HOUR;
const LOW_AT: i64 = 4 * HOUR;
/// To the next one.
const REST: i64 = 14 * HOUR;

const BLIP: u32 = 0x504b_1000;
/// The owner's picks (2026-12-27).
const BLIP_SPRITE: u32 = crate::shop::joaat(b"blip_ambient_drugs_package");
const SKEETER_SPRITE: u32 = crate::shop::joaat(b"blip_ambient_cash");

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
const LOW: u8 = 20;
const N_BALE: u8 = 21;
const N_SOLD: u8 = 22;
const COPS: u8 = 23;
/// (No longer sent; in the logs of older saves.)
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
/// Out of nowhere: of no job (shopchat.rs says when).
const CHATS: u8 = 50;
// The big jobs: the Coast Guard's station, and the air base.
const C_HEY: u8 = 51;
const C_JOB: u8 = 52;
const C_PAY: u8 = 53;
const C_GO: u8 = 54;
const C_COPS: u8 = 55;
const C_PAID: u8 = 56;
const C_LATE: u8 = 57;
const B_HEY: u8 = 58;
const B_JOB: u8 = 59;
const B_PAY: u8 = 60;
const B_GO: u8 = 61;
const B_COPS: u8 = 62;
const B_OUT: u8 = 63;
const B_PAID: u8 = 64;
const B_LATE: u8 = 65;
/// He died with it.
const R_LOST: u8 = 66;
/// Keep his name out of it.
const R_NAME: u8 = 67;
const R_GOOD: u8 = 68;
const R_LOW: u8 = 69;
const C_OUT: u8 = 70;
const N_FIRST: u8 = 71;
const N_LOADED: u8 = 72;
/// He asks for a big job; ME_ASK is for the boat run.
const ME_BIGJOB: u8 = 73;
const BIG_WAIT: u8 = 74;
/// The owner's own plan, on paper (2027-01-01): "Hey boss man any jobs", then
/// Brian says what there is, then Jason picks.
const ME_JOBS: u8 = 75;
const ME_NONE: u8 = 76;
/// (`v`: 1, he has a big job; 2, a drop; 3, both.)
const MENU: u8 = 77;
const GOT: u8 = 78;
/// Hamlet's police station (the owner, 2027-01-01: "You crazy enough to rob a
/// police department?", "Ugh yea...", "It was nice knowing you", "all in your
/// own words"). What he says to it, in place of ME_YES.
const ME_CRAZY: u8 = 79;
const P_HEY: u8 = 80;
const P_JOB: u8 = 81;
const P_PAY: u8 = 82;
const P_BYE: u8 = 83;
const P_GO: u8 = 84;
const P_COPS: u8 = 85;
const P_OUT: u8 = 86;
const P_PAID: u8 = 87;
const P_LATE: u8 = 88;
/// What is different this time ("so they stay fun to replay", the owner,
/// 2027-01-01): where the goods are (`v`: a hundred times the place, and the
/// line), and what Skeeter adds for (`v`: the extra, a whole hundred, and the
/// line).
const S_COAST: u8 = 89;
const S_BASE: u8 = 90;
const T_QUIET: u8 = 91;
const T_FAST: u8 = 92;
const T_NIGHT: u8 = 93;
const T_RIVALS: u8 = 94;
const T_KEPT: u8 = 95;
const T_MISSED: u8 = 96;
/// Skeeter waits at his old shack this time.
const R_OLD: u8 = 97;
/// The police station is a job for once.
const P_ONCE: u8 = 98;
/// He has not made enough for a big one yet (`v`: what is missing, a whole
/// hundred, and the line).
const BIG_LOCKED: u8 = 99;
const KINDS: u8 = 100;

fn who(kind: u8) -> Who {
    match kind {
        ..=ME_OFF | ME_BIG | ME_BIGJOB | ME_JOBS | ME_NONE | ME_CRAZY | ME_RENT..=ME_OWE => Who::Me,
        N_BALE | N_SOLD | N_RENTED | N_GAVE | N_FIRST | N_LOADED => Who::Note,
        _ => Who::Friend,
    }
}

/// `v`: which of its lines, or a note's number.
fn text(kind: u8, v: u32) -> String {
    let pick = |all: &[&str]| all[v as usize % all.len()].to_owned();
    match kind {
        ME_ASK => "I'll take the drop".into(),
        ME_WHAT => "Depends. What's the job?".into(),
        ME_YES => "I'm in. Send the spot".into(),
        ME_NO => "Not tonight".into(),
        ME_BIG => "Give me the cocaine".into(),
        ME_BIGJOB => "Give me the big job".into(),
        ME_JOBS => "Hey boss man, any jobs?".into(),
        ME_NONE => "Nothing right now".into(),
        MENU => {
            let all: &[&str] = match v % 4 {
                1 => &["i got something big. you want it?", "no drop tonight. but i got a big one sitting here", "my pilot is off. big job though. you in?"],
                2 => &["nothing big right now. but i got a drop coming in tonight", "big one needs more time. theres a drop tonight if you want it", "just a drop coming in tonight. bring the boat"],
                _ => &["you want the big one? i also got a drop coming in tonight", "i got a big one, and a drop coming in tonight. pick", "depends how brave you are. big job, or the drop coming in tonight", "two things. a big one, and a drop tonight. which one"],
            };
            all[(v / 4) as usize % all.len()].into()
        }
        GOT => pick(&["alright heres what i got", "ok listen. heres what i got", "alright. sit down for this one", "good. i was hoping you said that", "ok heres the job"]),
        BIG => format!("or 6 bales of the white stuff. {} but its hot. your call", money(v.into())),
        BIG_SPOT => pick(&["marked it. 6 of them. everybody wants this load so dont hang around", "its on your map. grab all 6 and get out of there"]),
        BIG_COPS => pick(&["they know about the white. every cop in the county is coming", "somebody sold us out. lose them before you go near skeeter"]),
        ME_WAY => "On my way".into(),
        ME_OFF => "Call it off".into(),
        HEY => pick(&["a little birdy told me a plane comes in low tonight. you still got that boat?", "good. my pilot is going up and i need a man on the water", "you ever pick up something that fell out of the sky", "good. no moon tonight, and a load with no driver", "you got good timing. my last boat guy got lazy", "birdy says the coast is quiet tonight. good night for a boat ride", "how do you feel about a federal crime on the water", "good. its wet work. get your boat", "good. i got a load and nobody to carry it"]),
        JOB => pick(&["my pilot drops 4 bales at dark. you fetch. dont make me wait", "same deal. he drops 4 bales, you pick up, i get rich", "he comes in low over the glades, no lights. 4 bales. you go get them", "easy one. 4 bales, dark water, no questions", "he drops 4, you find 4. dont bring me 3"]),
        PAY => format!("you got one day to get them to skeeter. {} cash", money(v.into())),
        SPOT => pick(&["marked on your map. some may hit mud. get out and walk", "its on your map, all spread out. every one you grab, somebody may see"]),
        NOPE => pick(&["your loss. ill ask around", "fine. more for me", "you sound like my ex wife. the second one", "ok. ill call somebody hungry", "no? in this economy?", "suit yourself. boat guys are everywhere"]),
        DAY => pick(&["boat runs start at 8. ask me after", "my planes dont go up in the sun. ask me after 8 tonight", "not in daylight. after 8 you get your boat wet", "sun is up. go to the beach like a normal person. ask me after 8", "you want to do this at lunch? after 8 man"]),
        RESTING => pick(&["let the swamp cool off. ask me tomorrow night", "no run tonight. water is too hot right now", "my pilot is drunk. try me tomorrow night", "no planes, no bales, no nothing. ask me tomorrow", "plane needs a part. tomorrow night", "no boats tonight. enjoy your legal evening"]),
        // (`v`: the place.)
        GO if v == u32::from(OLD) => "thats all of them. skeeter moved tonight, old shack on the point".into(),
        GO => "thats all of them. skeeter is on the boardwalk at the swamp camp".into(),
        WALK => pick(&["walk up slow. he dont like surprises", "dont touch his traps", "if he offers you jerky say no", "he talks to the gators. let him finish", "he smells like smoke and fish. dont say it", "say brian sent you. say it slow"]),
        PAID => pick(&["skeeter counted it twice. says youre alright", "smooth. just like 82", "he paid?? damn he likes you", "last guy got a handshake. you got cash. progress", "good work. dont buy anything shiny", "clean run. i almost smiled", "skeeter said nothing. thats a compliment", "thats how you do it. go take a shower"]),
        LATE => pick(&["too late. load is gone. you cost me money", "i gave you a whole day. a whole day. load is gone", "clock ran out. so did my patience. load is gone"]),
        OFFED => pick(&["fine. i send somebody else. lay low", "you quit on me? ok. i remember that", "ok. boat guy number two gets the call", "fine. but i already bought the gas"]),
        GOOD => pick(&["good. keep your lights low", "atta boy", "if you see lights they aint mine", "in 84 my guys did this with a canoe", "good. no lights, no radio, no singing", "thats my guy. watch the shallows", "dont stop to fish"]),
        LOST => pick(&["skeeter says you showed up empty. not good man", "no bales no money. you know how this works", "zero bales. my dog could bring me zero bales"]),
        LOW => pick(&["clock is running. few hours left. move", "where is my load? you got a few hours, then its gone", "i can hear the clock from here. go"]),
        COPS => pick(&["somebody talked. cops are on you. shake them before you go near skeeter", "radio is lit up, they know. lose them first, then skeeter", "you got company with badges. lose them, then skeeter"]),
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
        LAB_YOURS => pick(&["its yours. dont burn it down", "deal. keep it quiet over there", "all yours. wear a mask. im serious"]),
        LAB_BROKE => pick(&["with what money. call me when your bank has some", "your bank says no. so i say no"]),
        LAB_STRANGER => "i dont rent to just anybody. get yourself a real business first".into(),
        LAB_NOT_NOW => pick(&["not now. get out of there first then we talk", "finish up at the lab first"]),
        N_GAVE => "You gave the lab back".into(),
        LAB_GAVE => pick(&["alright. i got it from here", "fine by me. door is always open. for money"]),
        LAB_PAID => pick(&["got the rent. good man", "rent came in. see you tomorrow", "paid on time. i like that", "money landed. pleasure doing business", "rent is in. you are my favorite tenant. only tenant"]),
        LAB_LATE => pick(&["rents late man. put money in your bank", "you forget something? rent. today", "i checked your bank. it was sad. fix it"]),
        LAB_TOOK => "you never paid me man. im taking the lab back".into(),
        LAB_BOUGHT => pick(&["you bought it huh. well its your problem now", "ok big shot. enjoy your lab"]),
        LAB_SURE => pick(&["whatever is in there stays with me. you sure", "you leave it, its all mine. upgrades too. sure about that"]),
        LAB_KEEP => pick(&["thats what i thought", "good. keep the money coming"]),
        // (`v`: what he owes.)
        LAB_OWE => format!("yeah you do. {}. put it in your bank and ill take it", money(v.into())),
        LAB_SQUARE => pick(&["nah youre good. i take it out of your bank every day", "were square. for today", "all paid up. go make something"]),
        CHATS => pick(&["radar was down for an hour. best hour of my week", "my pilot bought a hat. now he thinks hes a pilot", "you ever land on water by accident. my guy has. twice", "somebody asked what i do. i said logistics", "second ex wife wants the boat. she can swim for it", "watched a movie about smugglers. all wrong. good snacks", "a pelican is living in my plane. he pays no rent", "in 82 we did this with no gps and no pants", "skeeter sent me a photo of a gator. no words. just gator", "my doctor said less stress. i said less doctors", "if a man in a windbreaker says hi you dont know me", "my lawyer has a lawyer now. thats how good it is going", "quiet week. i hate a quiet week", "got a new phone. got rid of the old one. in the ocean", "you know what never goes down. the price of ice", "mechanic says the plane is unsafe. i said thats the look", "i miss pagers. nobody sent me a sticker on a pager", "skeeter wants a birthday cake. where do you even send it", "buy land. or a boat. land dont sink though", "my accountant quit. he read the books"]),
        C_HEY => pick(&["the coast guard seized a crate full of drugs off some boat. vice dale, downtown", "a little birdy told me theres a big bust at the vice dale coast guard, downtown", "you didnt hear this from me. vice dale coast guard station, downtown. big load", "saw the news? vice dale coast guard got lucky. maybe you get lucky too", "birdy says the coast guard seized something pretty. its downtown, vice dale", "a guy i know lost a load to the vice dale coast guard. id like it found", "big bust, coast guard station downtown. you might want to check it out", "they took a boat off the keys today. its all at the vice dale station downtown", "you like boats? vice dale coast guard has a storage problem you can fix", "my cousin mops floors at the coast guard downtown. he says the room is full", "sirens on the bay all night. now i know why. coast guard, downtown. big load"]),
        C_JOB => pick(&["its just sitting there at the station. go get it", "one big box, still sealed. they burn it friday. breaks my heart", "white stuff, a big bag of it. walk in, walk out, try not to get shot", "its in a box under their own noses. they think nobody is that dumb", "a box with a little evidence sticker on it. fill your bag", "they weighed it twice. by morning i want it to weigh zero", "its a whole duffle worth. the same people who took it guard it", "one box, one bag, a lot of guys in nice shoes. bring a boat", "they left it in a box like its leftovers. go eat", "a duffle full, going to the furnace. thats not justice, thats waste"]),
        C_PAY => offer(v),
        C_GO => pick(&["marked it on your map. the dock side is quieter than the front", "its on your map. go in quiet. if nobody sees you, nobody chases you", "marked it. sneak in, sneak out. nobody has to know", "on your map now. have a boat waiting. trust me on that", "its marked. dont wave at the cameras", "marked. if somebody salutes, salute back and keep walking", "on your map. fill the bag, dont stop to read the label"]),
        C_OUT => pick(&["take it to skeeter, swamp camp, on the boardwalk. he pays double what others do", "yasmani will lowball you. skeeter will pay you more. swamp camp, boardwalk", "dont sell it to just anybody. skeeter pays more. hes at the swamp camp", "anybody will buy it. skeeter will pay you more. swamp camp, on the boardwalk", "skeeter pays more than any fence in town. swamp camp. if the boats are on you, lose them first", "you could dump it in the city for half. or see skeeter at the swamp camp", "skeeter will pay you more than tyrone will. swamp camp, he put a clean shirt on"]),
        C_COPS => pick(&["thats the alarm. everybody with a badge is coming. swim if you have to", "they know. get off that island before they raise the bridge", "i can hear it on the scanner. they sound upset. move", "scanner just lit up like christmas. lose them, then skeeter", "they counted and came up short. run", "you woke them up. lose them before you go near skeeter"]),
        C_PAID => pick(&["its on the news. they said professionals. i laughed", "the coast guard says a clerical error. thats you. youre the error", "skeeter hugged somebody. never seen that before", "they never lost that much in one night. i looked it up", "somebody over there is getting yelled at. beautiful", "stole it back from the government. my father would cry", "channel 7 called it bold. i call it tuesday"]),
        C_LATE => pick(&["they burned it. i could smell it from here", "too late. they moved it to the furnace with an escort", "its gone. the whole box, up a chimney. im going to lie down", "they burned it early. whole neighborhood is very awake", "clock ran out. load went up in smoke and so did my weekend"]),
        B_HEY => pick(&["mile zero. the national guard seized a crate full of money from some general", "little birdy told me a plane full of cash got grabbed. its at mile zero", "you ever rob a government. what about two", "i got something big. mile zero big. you sitting down?", "birdy says theres money on the air base that belongs to nobody", "my guy on goose key saw them unload a box. took four men", "how do you feel about soldiers. be honest. its at mile zero", "a general down south lost his savings. a birdy told me where it landed", "mile zero got a delivery today. no flag on the plane", "i have a bad idea and its worth a fortune", "remember when i said never go near the air base. forget that"]),
        B_JOB => pick(&["its just sitting there on the base. go get it", "marked bills off some dictators plane. a duffle full. no paperwork", "a duffle full of somebody elses war money. every bill is marked", "a regime down there paid for missiles. we kept the money. its marked", "seized from people who dont like us. marked bills, a whole duffle", "a big box of marked bills. they wont report it. they cant", "their general wants it back, our general wants to keep it. you take it", "payoff money, all marked. stealing it is almost patriotic", "its in a box on the base till two governments stop arguing"]),
        B_PAY => offer(v),
        B_GO => pick(&["marked it. soldiers shoot first over there. dont stop to explain", "on your map. front gate is a bad idea. the west shore is a better one", "its marked. if you see a tank, be somewhere else", "marked. come by water and stay low. if nobody sees you, you were never there", "on your map now. wear a vest. wear two", "its marked. in and out. they have jets, you have legs", "marked. if they catch you, we met never"]),
        B_COPS => pick(&["every soldier on that rock is looking for you. hurry up", "they know. if something flies over you its not a pelican", "thats the base alarm. ive only heard it in movies. move", "you got the army mad. fill the bag and go", "they locked the gate. so dont use the gate"]),
        B_OUT => pick(&["skeeter is at the swamp camp. he will pay you more than any fence", "fences give you half for marked bills. skeeter pays more. swamp camp", "now vanish. then skeeter, swamp camp, boardwalk. nobody pays more than him", "yasmani takes marked bills too, but skeeter will pay you more. swamp camp", "seen? lose them. then skeeter at the swamp camp, he pays double the others", "dont sell that in the city. skeeter will pay you more. swamp camp, boardwalk", "be a ghost for a while, then see skeeter. he pays more. swamp camp, boardwalk"]),
        B_PAID => pick(&["two governments mad at you and neither can say why. beautiful", "money is clean and in your bank. i need a drink", "its washed. smelled like cigars and jet fuel", "they told the news it was a drill. a drill!", "you robbed the army. i tell nobody, but i want to tell everybody", "its in your bank. somewhere a general is throwing a phone", "in 40 years nobody did that. i tried once. we dont talk about it"]),
        B_LATE => pick(&["plane left with the money. i watched it go over my house", "too late. its in dc now with the other thieves", "they flew it out. i waved", "gone. a day i gave you. it took them 20 minutes", "clock ran out. that money is somebody elses problem now"]),
        R_LOST => pick(&["they took all of it back. be glad they didnt keep you", "you lost it all. happens. not to me, but it happens", "no bag, no money. go heal up, we never spoke", "them one, you zero. rest up", "i heard. its gone, every bit. at least youre breathing"]),
        R_NAME => pick(&["dont mention my name. not even to yourself", "and hey. my name stays out of your mouth", "anybody asks, you thought of this on your own", "if this goes bad i sell fishing rods and i never met you", "delete this after. my name was never in it", "you dont know a brian. brian who. exactly", "no names. specially not mine"]),
        R_GOOD => pick(&["good. breathe. dont run till you have to", "atta boy. i have the scanner on", "ok. im not nervous. youre nervous", "good luck. i mean that, and i never mean that", "ok. if it gets loud, keep moving", "go. i feel young again"]),
        R_LOW => pick(&["few hours left, then its gone for good", "they move it soon. if youre going, go now", "clock is almost out. what are you doing. fishing?", "last call on this one. few hours"]),
        BIG_LOCKED => {
            let all: &[&str] = if v % 2 == 0 {
                &["i got bigger stuff but nobody knows you yet. be a Soldier first", "big jobs are for Soldiers and up. you are not one yet", "not yet. get your respect up. when they call you a Soldier we talk"]
            } else {
                &["i got bigger stuff but nobody knows you yet. sell more first", "big jobs are for people with a name. go make one", "not yet. get your money up first, then we talk"]
            };
            all[v as usize / 2 % all.len()].into()
        }
        BIG_WAIT => pick(&["nothing big yet. ask me later", "birdies are quiet. give it a day or two", "too soon. big jobs need time to cool off", "not yet. they are still counting whats missing from the last one", "you did a big one already. be rich for a minute, then ask me", "nothing big right now. i can smell one coming though", "patience. a job like that dont come every day"]),
        ME_CRAZY => pick(&["Ugh... yeah, I guess", "Ugh. Fine. Yeah", "Yeah... probably am", "Ugh, why not", "Yeah... don't tell my mom"]),
        P_HEY => pick(&["how crazy are you. rob a police station crazy?", "be honest. would you ever steal from a building full of cops", "you dumb enough or brave enough to walk into a police station and take stuff", "question. you scared of cops? like a whole building of them", "you ever want to rob the people who arrest robbers", "on a scale of one to police station, how crazy are you feeling", "i got a job nobody else said yes to. its inside a police station", "you wake up today and think, i should rob some cops? because i did"]),
        P_JOB => pick(&["hamlet police department. a pile of seized drugs upstairs. go collect it", "its the hamlet station. they seized a load and left it sitting upstairs", "hamlet cops took a load off somebody. its in their own building, upstairs", "seized drugs, hamlet police department. no safe, no lock. just cops", "its all stacked up inside the hamlet station. evidence, they call it", "hamlet pd. bales of the white stuff on the floor. they weigh it monday", "the drugs are upstairs at hamlet police. so is everybody with a gun"]),
        P_BYE => pick(&["well. was good knowing you", "i always liked you. i want you to know that", "ok. any last words? i can text them to somebody", "nice working with you. can i have your car", "wow. ok. ill wear something black", "you said yes?? ok. it was a pleasure, kid", "ill pour one out for you. a cheap one"]),
        P_GO => pick(&["marked on your map. walk in like you lost your dog", "its on your map. go in quiet. if nobody sees you, nobody chases you", "marked it. fill your bag fast, they only need a minute", "on your map now. park close. park very close", "its marked. go up the stairs and dont say good morning", "marked. nobody knows youre coming. sneak in, sneak out, leave the donuts"]),
        P_COPS => pick(&["every cop in hamlet just stood up at once. get out of there", "the scanner is only screaming. thats you. run", "they know. you are inside their house. leave their house", "thats the alarm. the whole shift is coming and so is the next one", "they are all coming back from lunch. move"]),
        P_OUT => pick(&["you are alive?? ok. skeeter, swamp camp, boardwalk. he pays double", "nice. skeeter is at the swamp camp. he pays more than any fence", "i owe somebody twenty bucks now. go see skeeter, swamp camp, boardwalk", "cops on you? shake them. then skeeter, swamp camp. fences give you half", "you made it out. dont sell it cheap. skeeter pays more, swamp camp"]),
        P_PAID => pick(&["the police got robbed and had to call the police. i cant breathe", "i already sold your funeral flowers. glad youre ok", "they put up a sign now. please do not steal the evidence", "you robbed the cops and lived. im telling my grandkids", "skeeter asked where its from. i told him. he sat down", "the chief said no comment. best comment i ever heard"]),
        P_LATE => pick(&["they moved it to the lab in vice city. with a lot of escorts", "too late. they weighed it and burned it. what a waste", "its gone. they finally bought a lock", "clock ran out. honestly i think you got lucky"]),
        P_PAY => offer(v),
        S_COAST => {
            let all: &[&str] = match v / 100 {
                1 => &["they moved it outside, by the cargo. fresh air, more eyes", "its out by the cargo this time. no doors to open at least", "look outside by the shipping stuff. they ran out of room indoors"],
                2 => &["its out by the helipad. they want to fly it somewhere", "they put it next to the helipad. a bird comes for it tomorrow", "helipad this time. if you hear a chopper, hide"],
                _ => &["its inside the station. act like you work there", "they keep it indoors this time. doors, hallways, people with guns", "its inside. quiet shoes"],
            };
            all[(v % 100) as usize % all.len()].into()
        }
        S_BASE => {
            let all: &[&str] = match v / 100 {
                1 => &["its on the yard by the big hangar. they unload there", "they left it out by the hangar. a lot of open ground, watch yourself", "hangar yard this time. keep something between you and the soldiers"],
                2 => &["its down the south end where the trucks go in and out", "south end of the base, by the truck road. less eyes there", "they moved it south, near the trucks. it leaves soon"],
                3 => &["its on the east side this time, past the hangar", "east side. they think nobody walks that far", "they moved it east of the hangar. bring a car if you find one"],
                _ => &["same corner as always. north of the hangar, out in the open", "north of the hangar. a box nobody signed for", "its up north of the hangar. easy to see, for you and for them"],
            };
            all[(v % 100) as usize % all.len()].into()
        }
        T_QUIET => {
            let m = money((v / 100 * 100).into());
            match v % 100 % 4 {
                0 => format!("skeeter adds {m} if no cop comes after you. not one star"),
                1 => format!("do it like a ghost. no stars till skeeter, {m} extra"),
                2 => format!("{m} on top if you bring it with no heat. none at all"),
                _ => format!("nobody sees you, skeeter adds {m}. one siren and its off"),
            }
        }
        T_FAST => {
            let m = money((v / 100 * 100).into());
            match v % 100 % 4 {
                0 => format!("skeeter has a boat waiting. get it there in 12 hours, {m} extra"),
                1 => format!("he wants it quick. 12 hours and he adds {m}"),
                2 => format!("half a day, not a whole one, and you get {m} on top"),
                _ => format!("be at skeeters in 12 hours. {m} more. hes impatient"),
            }
        }
        T_NIGHT => {
            let m = money((v / 100 * 100).into());
            match v % 100 % 4 {
                0 => format!("open it between 10 at night and 5. skeeter adds {m}"),
                1 => format!("night job. grab it after 10, before 5, {m} extra"),
                2 => format!("go when its dark, 10 to 5. nobody looks at a clock for {m} more"),
                _ => format!("do it after 10 at night and before 5. {m} on top"),
            }
        }
        T_RIVALS => {
            let m = money((v / 100 * 100).into());
            match v % 100 % 4 {
                0 => format!("kingfishers want it too. they come by boat. {m} extra for the trouble"),
                1 => format!("somebody told the kingfishers. skeeter adds {m} for the risk"),
                2 => format!("watch the water, kingfishers heard about it. {m} on top"),
                _ => format!("kingfishers say its theirs. its not. {m} extra if you show up"),
            }
        }
        T_KEPT => pick(&["skeeter paid the extra. he never pays the extra", "you got the bonus. dont get used to it", "extra money for doing it right. i should try that", "he added it without me asking. i might cry"]),
        T_MISSED => pick(&["no extra this time. its fine. im not mad. im a little mad", "you missed the bonus. still a good day", "skeeter kept the extra. bought himself a hat", "no bonus. next time, slower. or faster. you know which"]),
        R_OLD => pick(&["skeeter moved. hes at the old shack on the point tonight. he pays double", "not the swamp camp. skeeter is at the old shack on the point. he pays more", "somebody was watching the camp. skeeter waits at the old shack on the point", "old shack on the point this time. skeeter says the camp has new neighbors"]),
        P_ONCE => pick(&["hamlet is done for good. they bought locks. and a dog", "we never do hamlet again. nobody gets that lucky twice", "thats the last time for hamlet. i want you to get old"]),
        N_FIRST => "You opened the box".into(),
        N_LOADED => "The bag is full".into(),
        _ => String::new(),
    }
}

/// What he offers for a big job, and what a fence gives (`v`: his price, a whole
/// hundred, and which line): "to Skeeter and he will pay you more or sell it to
/// fence for less up to you" (the owner's plan).
fn offer(v: u32) -> String {
    let (m, f) = (money((v / 100 * 100).into()), money(street(v).into()));
    match v % 100 % 5 {
        0 => format!("get it to skeeter for {m} or a fence for {f}. up to you. one day"),
        1 => format!("skeeter pays {m}. a fence gives you {f}. your call. one day"),
        2 => format!("{m} from skeeter, {f} from any fence. up to you. you got one day"),
        3 => format!("fence it for {f} if youre lazy. skeeter pays {m}. one day"),
        _ => format!("bring it to skeeter, its {m}. fences pay less, {f}. one day"),
    }
}

fn sticker(kind: u8) -> Sticker {
    match kind {
        RESTING => Sticker::Beer,
        PAID | C_PAID | B_PAID | P_PAID => Sticker::Laugh,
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
    /// The bale at which somebody talks (the how manieth; 0: nobody).
    hot: u8,
    /// The bale after which the Kingfishers come (the how manieth; 0: never).
    gang: u8,
    /// It is cocaine; and what he offers for that tonight.
    big: bool,
    big_pay: u32,
    /// He said that time is running out.
    warned: bool,
    /// The big jobs.
    raid: Raid,
    unread: u32,
    log: Vec<(u8, u32)>,
}

/// What a run is when it is none of the usual ones.
const COAST: u8 = 1;
const BASE: u8 = 2;
const STATION: u8 = 3;
/// Where its goods are (the number of a drop, after the usual ones).
const RAID_DROP: u8 = 100;
/// So many packs filled one bag of a job before dev368 (its goods were items of
/// the game's then, in two bags): for saves of that time.
const A_BAG: u32 = 12;
/// The bag is full at this; it takes so long, while he stands by the box.
const FULL: u32 = 1_000;
const FILL_MS: u64 = 6_000;
/// The filling waits this long for the bag to be on his back.
const BAG_WAITS: u64 = 4_000;
const FILLS_AT: f32 = 3.0;
/// The game's kinds of marked bills (shopfence.rs).
const MARKED: [u32; 5] = [0x38aa_25df, 0x0e75_d177, 0x20b8_75fc, 0x4d39_4efd, 0xfaef_2a6a];
const BOXES: [&str; 8] = ["prop_am_crate_wood_01a", "prop_am_crate_wood_02a", "prop_am_crate_wood_03a", "prop_am_crate_wood_04a", "prop_am_crate_wood_05a", "prop_am_crate_wood_06a", "prop_am_crate_wood_07a", "prop_am_ld_wine_crate_large_01a"];
/// This near to the box for its line.
const BOX_TALK: f32 = 2.2;
/// This far from it he is off with what he has.
const OFF_WITH_IT: f32 = 250.0;
/// Two days of the game's clock (the owner, 2027-01-01).
const RAID_REST: i64 = 2 * A_DAY;
/// An offer waits this long for an answer.
const RAID_WAITS: i64 = A_DAY;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Raid {
    /// COAST, BASE or STATION while it is offered or on; 0: a usual run, or none.
    job: u8,
    /// How many he has offered: which one is next, and what he says.
    offers: u32,
    /// None offered before this; while one is: till when it waits.
    rest: i64,
    /// How full his bag is with its load, of `FULL`.
    fill: u32,
    /// Of a save from before dev368: items of the game's still to be taken off
    /// him (what they stood for is in `fill`), and whose.
    old: u32,
    old_job: u8,
    /// The police station is sold: it was for once (the owner, 2027-01-01:
    /// "just leave the hamlet police as one job and done the others
    /// replayable").
    hamlet: bool,
    /// What Skeeter adds something for this time (T_*, 0: nothing), and
    /// whether it is still to be had.
    twist: u8,
    good: bool,
}

/// What he adds: so much of the price, in hundredths.
const EXTRA: u32 = 20;
/// In so long after his yes, and between these hours.
const FAST: i64 = 12 * HOUR;
const LATE_IS: i64 = 22;
const EARLY_IS: i64 = 5;

fn at_night(epoch: i64) -> bool {
    hour(epoch) >= LATE_IS || hour(epoch) < EARLY_IS
}

impl Raid {
    /// The three in turn, the Coast Guard's first; the two that come back once
    /// the police station is done.
    fn next_job(self) -> u8 {
        if self.hamlet { [COAST, BASE][self.offers as usize % 2] } else { [COAST, BASE, STATION][self.offers as usize % 3] }
    }

    /// Which of its places the goods are at: the owner's own the first time,
    /// then another each time.
    fn place(self) -> u8 {
        self.line() as u8 % spots_of(self.job).len().max(1) as u8
    }

    /// What is asked of him this time: nothing the first time. (As many as
    /// don't go into the number of places: twelve times before one comes again.)
    fn asks(self) -> u8 {
        let n = self.line() as usize;
        match self.job {
            _ if n == 0 => 0,
            COAST => [T_RIVALS, T_QUIET, T_NIGHT, T_FAST][n % 4],
            BASE => [T_FAST, T_QUIET, T_NIGHT][n % 3],
            _ => 0,
        }
    }

    /// Where Skeeter waits.
    fn waits(self) -> u8 {
        if self.job != STATION && self.line() % 5 == 2 { OLD } else { CAMP }
    }

    /// What Skeeter adds to `pay`.
    fn extra(self, pay: u32) -> u32 {
        if self.twist > 0 && self.good { (u64::from(pay) * u64::from(EXTRA) / 10_000) as u32 * 100 } else { 0 }
    }

    /// Which of each list of lines: one further each time the same job comes,
    /// and the lists are of different lengths, so the mix is another one.
    fn line(self) -> u32 {
        self.offers.saturating_sub(1) / if self.hamlet { 2 } else { 3 }
    }

    fn what(self) -> &'static str {
        if self.job == BASE { "cash" } else { "drugs" }
    }

    /// What its load was in the game's items before dev368.
    fn items(self) -> &'static [u32] {
        if self.job == BASE { &MARKED } else { &[COCAINE] }
    }

    fn of(self, coast: u8, base: u8, station: u8, usual: u8) -> u8 {
        match self.job {
            COAST => coast,
            BASE => base,
            STATION => station,
            _ => usual,
        }
    }
}

const KEEP: usize = 14;

impl Kept {
    /// How many there are to take.
    fn of(&self) -> usize {
        match self.raid.job {
            // (One box.)
            COAST | BASE | STATION => 1,
            _ => load_of(self.big),
        }
    }

    /// He may have the cocaine run too.
    fn trusts(&self) -> bool {
        self.runs >= TRUST && self.raid.job == 0
    }

    /// Whether it shows as a bubble (shoppopup.rs).
    fn say(&mut self, kind: u8, v: u32) -> bool {
        self.log.push((kind, v));
        if who(kind) == Who::Friend {
            self.unread += 1;
        }
        let over = self.log.len().saturating_sub(KEEP);
        self.log.drain(..over);
        who(kind) == Who::Friend && crate::shoppopup::text("Brian", crate::shopcontacts::portrait("brian"), &text(kind, v))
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
        vec![format!("pete {run} {} {} {} {} p={} s={} h={} k={} b={} c={} w={} j={} o={} t={} f={} q={} m=1 g={} v={}{}", self.rest, self.runs, self.loaded, self.unread, self.pay, self.place, self.hot, self.gang, u8::from(self.big), self.big_pay, u8::from(self.warned), self.raid.job, self.raid.offers, self.raid.rest, self.raid.fill, self.raid.old * 10 + u32::from(self.raid.old_job), u8::from(self.raid.hamlet), u32::from(self.raid.twist) * 10 + u32::from(self.raid.good), self.log.iter().map(|(k, v)| format!(" {k}.{v}")).collect::<String>())]
    }

    fn parse(lines: &[String]) -> Kept {
        let Some(w) = modsave::tagged(lines, "pete").next() else { return Kept::default() };
        let n = |i: usize| w.get(i).and_then(|x| x.parse::<i64>().ok()).unwrap_or(0);
        // (A run of when it ended with the sun gets the day too.)
        let more = if w.iter().any(|x| x.starts_with("w=")) { 0 } else { A_DAY };
        let job = tagged(&w, "j=").min(STATION.into()) as u8;
        let drop = if job > 0 { raid_drop(n(1), job) } else { n(1).clamp(0, PLACES_OF_DROPS as i64 - 1) as u8 };
        let (drop, got) = (drop, n(2).clamp(0, (1 << BALES) - 1) as u8);
        let loaded = n(6).clamp(0, 99) as u32;
        let (fill, old, old_job) = if w.iter().any(|x| x.starts_with("f=")) {
            let q = tagged(&w, "q=");
            (tagged(&w, "f=").min(FULL), (q / 10).min(99), (q % 10).min(STATION.into()) as u8)
        } else if job > 0 && n(0) >= 2 {
            from_items(loaded, tagged(&w, "x=").count_ones(), tagged(&w, "y="), job)
        } else {
            (0, 0, 0)
        };
        Kept {
            run: match n(0) {
                1 => Run::Offered { told: n(1) == 1 },
                2 => Run::Fetch { drop, got, until: n(3) + more },
                3 if got > 0 => Run::Deliver { got: got.min(BALES as u8), until: n(3) + more },
                _ => Run::None,
            },
            rest: n(4),
            runs: n(5).clamp(0, 1_000_000) as u32,
            loaded: if job > 0 { 0 } else { loaded },
            pay: tagged(&w, "p=").min(20_000_000),
            place: tagged(&w, "s=").min(1) as u8,
            hot: tagged(&w, "h=").min(BALES as u32) as u8,
            gang: tagged(&w, "k=").min(BALES as u32) as u8,
            big: tagged(&w, "b=") == 1,
            big_pay: tagged(&w, "c=").min(20_000_000),
            warned: tagged(&w, "w=") == 1,
            raid: Raid { job, // (New first lines since dev369: told from the start, the next job the same.)
            offers: if w.contains(&"m=1") { tagged(&w, "o=") } else { tagged(&w, "o=") % 2 }, rest: w.iter().find_map(|x| x.strip_prefix("t=")?.parse().ok()).unwrap_or(0), fill, old, old_job, hamlet: tagged(&w, "g=") == 1, twist: Some((tagged(&w, "v=") / 10) as u8).filter(|t| (T_QUIET..=T_RIVALS).contains(t)).unwrap_or(0), good: tagged(&w, "v=") % 10 == 1 },
            unread: n(7).clamp(0, 9) as u32,
            log: w.iter().skip(8).filter_map(|p| {
                let (k, v) = p.split_once('.')?;
                Some((k.parse().ok().filter(|k| *k < KINDS)?, v.parse().ok()?))
            }).take(KEEP).collect(),
        }
    }
}

/// A job of before dev368 that is on: how full the bag would be now, and the
/// units of the game's items that go for it.
fn from_items(loaded: u32, packs: u32, sold: u32, job: u8) -> (u32, u32, u8) {
    let left = loaded.saturating_sub(sold);
    // (Ten packs or more were a full bag.)
    let packs = if packs >= 10 || job == COAST && loaded >= 2 * A_BAG { A_BAG } else { packs };
    (FULL * (A_BAG + packs) * left / (2 * A_BAG * loaded.max(1)), left, if left > 0 { job } else { 0 })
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

/// The bale of `of` that gives the run away, each with `percent` (0: none).
fn talks(seed: u64, of: usize, percent: u64) -> u8 {
    (1..=of as u32).find(|&n| chance(seed as i64, n) % 100 < percent).unwrap_or(0) as u8
}

/// The boats that come and how many sit beside the driver of each: another
/// lot each time (the owner, 2026-12-27: "different group sizes"), more of
/// them for cocaine.
fn groups(seed: u64, big: bool) -> Vec<u8> {
    const FEW_COME: [&[u8]; 7] = [&[1], &[2], &[2], &[3], &[4], &[1, 1], &[2, 1]];
    const MANY_COME: [&[u8]; 7] = [&[3], &[4], &[2, 2], &[3, 1], &[3, 3], &[4, 2], &[2, 1, 1]];
    let of = if big { MANY_COME } else { FEW_COME };
    of[(seed >> 20) as usize % of.len()].to_vec()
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

fn bales_of(got: u8) -> u32 {
    got.count_ones()
}

/// No more than what is left of what he took up is paid for.
fn pays(full: u32, bales: u32, of: usize, loaded: u32, carried: u32) -> u32 {
    let mut p = u64::from(full) * u64::from(bales.min(of as u32)) / of as u64;
    if loaded > 0 {
        p = p * u64::from(carried.min(loaded)) / u64::from(loaded);
    }
    (p / 100 * 100) as u32
}

/// What other buyers pay for the whole load of a big job: half of Skeeter's
/// (the owner, 2027-01-01: "make the stash value 120k but skeeter pays 250k").
fn street(pay: u32) -> u32 {
    pay / 200 * 100
}

/// What his load is worth to the other buyers.
fn load_of_job(k: &Kept) -> Option<crate::shopcargo::Load> {
    let on = k.raid.job > 0 && match k.run { Run::Fetch { got, .. } => got != 0, Run::Deliver { .. } => true, _ => false };
    let full = street(k.pay);
    on.then(|| crate::shopcargo::Load { worth: share(full, k.raid.fill).into(), full: full.into() })
}

/// What a bag so full brings, of `full`.
fn share(full: u32, fill: u32) -> u32 {
    (u64::from(full) * u64::from(fill.min(FULL)) / u64::from(FULL) / 100 * 100) as u32
}

/// The game's own fences who take such a load too (the owner, 2027-01-01:
/// "tyrone is a fence vanila game same with yovanni"). They can't see what is
/// the mod's, so the line is ours, on whoever is nearest to the fence's own
/// place (others stand about in both rooms). Both places are the game's:
/// Tyrone's flat has its floor at 7.0, Yasmani's desk.
struct Fence {
    name: &'static str,
    at: Pos,
    r: f32,
    low: f32,
    high: f32,
}
const FENCES: [Fence; 2] = [
    Fence { name: "Tyrone", at: [-811.37, 1422.82, 7.9], r: 9.0, low: 6.3, high: 11.0 },
    Fence { name: "Yasmani", at: [-1220.98, 83.69, 0.86], r: 6.0, low: -1.5, high: 4.0 },
];
/// This near to him.
const FENCE_TALK: f32 = 3.0;
/// So far from his place he may be.
const FENCE_ROOM: f32 = 4.0;

fn apart(a: Pos, b: Pos) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

fn fence_near(pos: Pos) -> Option<&'static Fence> {
    FENCES.iter().find(|f| (f.at[0] - pos[0]).hypot(f.at[1] - pos[1]) < f.r && (f.low..f.high).contains(&pos[2]))
}

struct Actor {
    task: Option<(usize, [u64; 4], u64)>,
    entity: Entity,
    at: [f32; 4],
    ready: bool,
    model: usize,
    /// When to see that he does smoke.
    look: u64,
}

struct State {
    kept: Kept,
    generation: u64,
    /// Texts of his to come.
    due: Vec<(u64, u8, u32)>,
    next: u64,
    epoch: i64,
    /// It is night by the clock he sees (with Real time on, not the mod's own).
    seen_dark: bool,
    photo: Option<Option<PathBuf>>,
    /// He said what he has: a big job, a drop (not kept with the save: he asks
    /// again).
    menu: Option<(bool, bool)>,
    /// He asked whether he means to give the lab back.
    asks: bool,
    /// The weed of bale n on its way into the bag, since when, and tries.
    taking: Option<(usize, Option<u64>, u64, u8)>,
    selling: Option<(u64, u32, u64)>,
    bales_at: [Option<Pos>; BALES],
    /// Those found to lie on land.
    ashore: [bool; BALES],
    /// The ground under each, once the game had it.
    land: [Option<f32>; BALES],
    /// The ground found for a big job's goods at a place that isn't the
    /// owner's own, and how many points were looked at.
    spot: Option<Pos>,
    tried: usize,
    /// Put at its exact height.
    settled: [bool; BALES],
    /// The bales' lowest and highest point about their origin.
    size: Option<[f32; 2]>,
    /// The height of the water at each as it was last put, and the lowest and
    /// highest since the log's last line.
    afloat: [Option<f32>; BALES],
    waves: [f32; 2],
    bobbed: u64,
    waves_at: u64,
    looked: u64,
    last: Option<(Pos, u64)>,
    skeeter: Option<Actor>,
    ground: Option<[f32; 4]>,
    drop_before: Option<u8>,
    /// When the police hear of it.
    talk: Option<u64>,
    /// When the Kingfishers set out, and they.
    raid: Option<u64>,
    /// Boats of theirs still to come (how many beside the driver of each, the
    /// next one last), how many were sent again, and those that
    /// are out.
    groups: Vec<u8>,
    again: u8,
    patrol: Vec<Patrol>,
    ground_since: Option<u64>,
    look_ground: u64,
    said: Option<(String, u64)>,
    /// The bag is being filled: since when he waits for it on his back, and the
    /// last time some went in.
    filling: Option<(u64, u64)>,
    /// A fence of the game's beside him, looked for at this time.
    fence: (u64, Option<(f32, &'static str)>),
    /// The game's items of a job of before dev368, to be taken off him: whose,
    /// how many are left, when, tries.
    lose: Option<(u8, u32, u64, u8)>,
    /// Bags the police have that were emptied then: to go too.
    empties: Vec<[u32; 4]>,
}

static STATE: Mutex<State> = Mutex::new(State {
    kept: Kept { run: Run::None, rest: 0, runs: 0, loaded: 0, pay: 0, place: 0, hot: 0, gang: 0, big: false, big_pay: 0, warned: false, raid: Raid { job: 0, offers: 0, rest: 0, fill: 0, old: 0, old_job: 0, hamlet: false, twist: 0, good: false }, unread: 0, log: Vec::new() },
    generation: 0, due: Vec::new(), next: 0, epoch: 0, seen_dark: false, photo: None, menu: None, asks: false, taking: None, selling: None, bales_at: [None; BALES], ashore: [false; BALES], land: [None; BALES], spot: None, tried: 0, settled: [false; BALES], size: None, afloat: [None; BALES], waves: [f32::MAX, f32::MIN], bobbed: 0, waves_at: 0, looked: 0, last: None, skeeter: None, ground: None, drop_before: None, talk: None, raid: None, groups: Vec::new(), again: 0, patrol: Vec::new(), ground_since: None, look_ground: 0, said: None, filling: None, fence: (0, None), lose: None, empties: Vec::new(),
});

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}


/// Nothing between them that a word about nothing would get into.
pub(crate) fn idle() -> bool {
    let s = state();
    s.kept.run == Run::None && s.due.is_empty() && !s.asks && s.menu.is_none()
}

/// He writes, of no job: the line after the last one of these, or `luck`'s.
pub(crate) fn chats(luck: u32) {
    let mut s = state();
    let last = s.kept.log.iter().rev().find(|l| l.0 == CHATS).map(|l| l.1);
    let now = crate::shop::now_ms();
    s.later(now, 0, CHATS, last.map_or(luck % 1_000, |v| (v + 7) % 1_000));
}

pub(crate) fn save_lines() -> Vec<String> {
    state().kept.lines()
}

pub(crate) fn restore(lines: &[String]) {
    let kept = Kept::parse(lines);
    tracing::info!("pete: {:?}, {} runs, rest till {}", kept.run, kept.runs, kept.rest);
    let mut s = state();
    s.kept = kept;
    (s.asks, s.menu) = (false, None);
    s.due.clear();
    (s.taking, s.selling, s.said, s.last) = (None, None, None, None);
    (s.ground, s.ground_since, s.talk) = (None, None, None);
    (s.spot, s.tried) = (None, 0);
    // (Those of before the load are gone with it.)
    (s.raid, s.groups) = (None, Vec::new());
    s.patrol.clear();
    (s.filling, s.fence) = (None, (0, None));
    s.empties.clear();
    crate::shopcargo::carry(None, 0);
    crate::shopcargo::taken();
    let r = s.kept.raid;
    s.lose = (r.old > 0).then(|| {
        tracing::info!("pete: a job of before dev368: {} of the game's items go for a bag {} of {FULL} full", r.old, r.fill);
        (r.old_job, r.old, crate::shop::now_ms() + 8_000, 0)
    });
    s.bales_at = [None; BALES];
    (s.ashore, s.land, s.settled) = ([false; BALES], [None; BALES], [false; BALES]);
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
        // (They lie close together, inside: one mark for the place.)
        Run::Fetch { drop, .. } if s.kept.raid.job > 0 => s.spot.or_else(|| fixed(drop, 0)).map(|p| {
            pin(1, p, if s.kept.raid.job == BASE { "Seized cash" } else { "Seized drugs" })
        }).into_iter().collect(),
        Run::Fetch { drop, got, until } => (0..load_of(s.kept.big)).filter(|i| got & 1 << i == 0).map(|i| {
            let p = bale(drop, until, i);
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

/// The places of the big jobs' goods, with the height of the floor (the owner
/// stood at each, 2027-01-01).
const COAST_AT: [f32; 4] = [1085.26, -11.39, 4.06, 348.1];
const BASE_AT: [f32; 4] = [-7193.16, -6853.47, 3.01, 31.8];
/// In Hamlet's police station, upstairs.
const STATION_AT: [f32; 4] = [-2642.74, -3521.34, 13.77, 336.9];

/// All the places of each, the owner's first. The others are from the game's
/// own missions there, whose scripts put things on that ground: the cargo on
/// the Coast Guard's dock (coastguardraid) and its helipad; on the air base the
/// yard where a car is put down (robbergetvehicle), where the truck sets off
/// and the middle of the yards (coastguardstealhelis). Theirs are about: open
/// ground is looked for there (`ground_of_bales`), and if there is none the
/// goods are at the owner's. (The helipad's is between its height in the script,
/// 6.93, and the ground of the station, 4.0: with the first alone nothing was
/// found there, his log of dev387.)
const COAST_SPOTS: [[f32; 4]; 3] = [COAST_AT, [1161.39, -10.62, 4.6, 348.1], [1018.03, -63.0, 5.2, 348.1]];
const BASE_SPOTS: [[f32; 4]; 4] = [BASE_AT, [-7140.0, -6920.0, 4.5, 31.8], [-7185.45, -7034.86, 4.23, 31.8], [-7085.26, -6971.97, 3.96, 31.8]];
const STATION_SPOTS: [[f32; 4]; 1] = [STATION_AT];

fn spots_of(job: u8) -> &'static [[f32; 4]] {
    match job {
        BASE => &BASE_SPOTS,
        STATION => &STATION_SPOTS,
        _ => &COAST_SPOTS,
    }
}

/// A big job's drop: the job, and ten times which of its places. `kept`: that
/// of a save.
fn raid_drop(kept: i64, job: u8) -> u8 {
    let n = (kept - i64::from(RAID_DROP)) / 10;
    let n = if (0..spots_of(job).len() as i64).contains(&n) { n as u8 } else { 0 };
    RAID_DROP + job + 10 * n
}

/// Which of its places that is; 0: the owner's own.
fn spot_of(drop: u8) -> u8 {
    drop.saturating_sub(RAID_DROP) / 10
}

/// Where the box of a big job stands: the floor, and as he looked there.
fn box_of(drop: u8) -> [f32; 4] {
    let n = drop.saturating_sub(RAID_DROP);
    let all = spots_of(n % 10);
    all.get(usize::from(n / 10)).copied().unwrap_or(all[0])
}

fn fixed(drop: u8, i: usize) -> Option<Pos> {
    drop.checked_sub(RAID_DROP)?;
    let c = box_of(drop);
    (i == 0).then_some([c[0], c[1], c[2]])
}

/// Where bale `i` came down; `until` turns those at sea (it is kept with the
/// run, so they stay where they are).
fn bale(drop: u8, until: i64, i: usize) -> [f32; 2] {
    if let Some(p) = fixed(drop, i) {
        return [p[0], p[1]];
    }
    let drop = usize::from(drop) % PLACES_OF_DROPS;
    if let Some(shore) = drop.checked_sub(DROPS.len()) {
        return SHORES[shore][i];
    }
    let c = DROPS[drop];
    let Some(k) = i.checked_sub(1) else { return c };
    let (sin, cos) = ((chance(until, drop as u32) % 360) as f32 + ROUND[k]).to_radians().sin_cos();
    [c[0] + RING * sin, c[1] + RING * cos]
}

/// The height of a bale's origin so that it hangs nowhere (the owner's word,
/// 2026-12-27): its underside on the ground, or a third of it under the water.
/// `size`: its lowest and highest point about the origin.
fn rests(water: f32, land: Option<f32>, [lo, hi]: [f32; 2]) -> f32 {
    land.map_or(water - lo - (hi - lo) / 3.0, |g| g - lo - 0.02)
}

/// The bales in the water near him go up and down with it and lean a little,
/// each frame (the owner's word, 2026-12-27: "bob with waves"); they stay over
/// their place, and those on land lie still. They are held by the mod, not by
/// the game's physics, so that none drifts off or is thrown about by a wake.
///
/// # Safety
/// As `tick`.
unsafe fn bobs(image: usize, s: &mut State, now: u64) {
    let Run::Fetch { got, .. } = s.kept.run else { return };
    let (Some((he, _)), Some(size)) = (s.last, s.size) else { return };
    if now < s.bobbed + 8 {
        return;
    }
    let passed = (now - s.bobbed).min(100) as f32 / 1_000.0;
    s.bobbed = now;
    let near: Vec<(usize, Pos)> = s.bales_at.iter().enumerate().filter(|&(i, _)| got & 1 << i == 0 && !s.ashore[i]).filter_map(|(i, p)| Some((i, (*p)?))).filter(|(_, p)| (p[0] - he[0]).hypot(p[1] - he[1]) < BOBS).collect();
    if near.is_empty() {
        return;
    }
    let props = super::site_props();
    for (i, at) in near {
        let Some(&(_, e)) = props.iter().find(|x| x.0 == at) else { continue };
        // SAFETY: by contract; the props are the mod's own, seen this frame.
        unsafe {
            let Some(top) = [20.0, 120.0].into_iter().find_map(|z| crate::shopphotos::water(image, at[0], at[1], z)) else { continue };
            if call(image + DOES_EXIST, &e)[0] & 0xff == 0 {
                continue;
            }
            let z = follows(s.afloat[i], top, passed);
            s.afloat[i] = Some(z);
            s.waves = [s.waves[0].min(top), s.waves[1].max(top)];
            let ([up, pitch, roll], q) = (sways(now, i), at);
            let q = place([q[0], q[1], rests(z, None, size) + up]);
            call(image + PUT, &[e[0], e[1], q[0], q[1], 0, 0, 0, 0]);
            let turn = place([pitch, roll, HEADINGS[i].to_radians()]);
            call(image + SET_ROTATION, &[e[0], e[1], turn[0], turn[1], 2, 1]);
        }
    }
    if now >= s.waves_at + 20_000 {
        s.waves_at = now;
        tracing::info!("pete: bales bob: the water between {:.2} and {:.2}", s.waves[0], s.waves[1]);
        s.waves = [f32::MAX, f32::MIN];
    }
}

/// SET_ENTITY_COORDS_NO_OFFSET.
const PUT: Addr = super::SET_ENTITY_COORDS_NO_OFFSET;
const HEADINGS: [f32; BALES] = [20.0, 110.0, 65.0, 160.0, 85.0, 135.0];

/// The height a bale is at after `passed` seconds, the water being at `top`:
/// it goes after it as something heavy does, and is put there at the start or
/// when it is far from it.
fn follows(was: Option<f32>, top: f32, passed: f32) -> f32 {
    was.filter(|z| (z - top).abs() < 1.5).map_or(top, |z| z + (top - z) * (passed * 5.0).min(1.0))
}

/// Its own small sway: up (metres), pitch and roll (radians). Each to its own
/// time, so that no two go together.
fn sways(now: u64, i: usize) -> [f32; 3] {
    let t = (now % 3_600_000) as f32 / 1_000.0 + i as f32 * 1.7;
    [0.05 * (t * 1.9).sin(), 0.09 * (t * 1.3).sin(), 0.07 * (t * 1.6 + 1.0).sin()]
}

/// The middle of a drop.
fn middle(drop: u8) -> [f32; 2] {
    if let Some(p) = fixed(drop, 0) {
        return [p[0], p[1]];
    }
    let drop = usize::from(drop) % PLACES_OF_DROPS;
    drop.checked_sub(DROPS.len()).map_or_else(|| DROPS[drop], |k| [0, 1].map(|x| SHORES[k].iter().map(|p| p[x]).sum::<f32>() / BALES as f32))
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
fn all_replies(run: Run, trusts: bool, menu: Option<(bool, bool)>, lab: Lab, asks: bool) -> Vec<(u8, u32)> {
    let runs = if lab.rented && asks { vec![] } else { replies(run, trusts, menu) };
    // (While he waits for which of his jobs it is, nothing of the lab.)
    let lab = if run == Run::None && menu.is_some() && !asks { vec![] } else { lab_replies(lab, asks) };
    runs.into_iter().map(|k| (k, 0)).chain(lab).collect()
}

/// `trusts`: he has cocaine for him too. `menu`: what he said he has.
fn replies(run: Run, trusts: bool, menu: Option<(bool, bool)>) -> Vec<u8> {
    match (run, menu) {
        (Run::None, Some((big, drop))) => [(big, ME_BIGJOB), (drop, ME_ASK), (true, ME_NONE)].into_iter().filter(|x| x.0).map(|x| x.1).collect(),
        (Run::None, None) => vec![ME_JOBS],
        (Run::Offered { told: false }, _) => vec![ME_WHAT, ME_NO],
        (Run::Offered { told: true }, _) if trusts => vec![ME_YES, ME_BIG, ME_NO],
        (Run::Offered { told: true }, _) => vec![ME_YES, ME_NO],
        (Run::Fetch { .. } | Run::Deliver { .. }, _) => vec![ME_WAY, ME_OFF],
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
        self.later(now, soon, HEY, self.kept.runs);
        self.later(now, soon * 2, JOB, self.kept.runs);
        self.later(now, soon * 3, PAY, self.kept.pay);
        if self.kept.runs >= TRUST {
            self.kept.big_pay = tonight(shopconfig::money(K::PETE_BIG_PAY), c.rotate_right(17));
            self.later(now, soon * 4, BIG, self.kept.big_pay);
        }
    }

    /// This run's full price (one begun before there were prices: the usual).
    fn full(&self) -> u32 {
        if self.kept.pay > 0 { self.kept.pay } else { shopconfig::money(K::PETE_PAY) }
    }

    /// The big job he has for who asks: every two days, at any hour; or the one
    /// that is being tested, always.
    fn big_job(&self) -> Option<u8> {
        let on = |k| shopconfig::int(k) != 0;
        let r = self.kept.raid;
        if on(K::RAID_TEST_STATION) { Some(STATION) } else if on(K::RAID_TEST_COAST) { Some(COAST) } else if on(K::RAID_TEST_BASE) { Some(BASE) } else { (self.epoch >= r.rest && super::respect::big_jobs()).then(|| r.next_job()) }
    }

    /// He asked for work, and there is a big one.
    fn offer_raid(&mut self, job: u8, now: u64, soon: u64) {
        let mut r = Raid { job, offers: self.kept.raid.offers + 1, rest: self.epoch + RAID_WAITS, fill: 0, ..self.kept.raid };
        (r.twist, r.good) = (r.asks(), true);
        self.kept.raid = r;
        self.later(now, soon, GOT, r.offers - 1);
        self.later(now, soon * 2, r.of(C_HEY, B_HEY, P_HEY, HEY), r.line());
        self.tell_raid(now + soon * 2, soon);
        tracing::info!("pete: big job {} offered (offer {}, place {}, asks {}, Skeeter at {})", r.job, r.offers, r.place(), r.twist, r.waits());
    }

    /// The big job he told of is not taken: there again for the next who asks.
    fn no_raid(&mut self) {
        (self.kept.raid.job, self.kept.raid.rest) = (0, 0);
        self.kept.run = Run::None;
    }

    /// What he tells of a big job.
    fn tell_raid(&mut self, now: u64, soon: u64) {
        let (r, v) = (self.kept.raid, self.kept.raid.line());
        let pay = shopconfig::money(match r.job {
            BASE => K::RAID_BASE_PAY,
            STATION => K::RAID_STATION_PAY,
            _ => K::RAID_COAST_PAY,
        }) / 100 * 100;
        self.kept.pay = pay;
        self.kept.run = Run::Offered { told: true };
        self.later(now, soon, r.of(C_JOB, B_JOB, P_JOB, JOB), v);
        self.later(now, soon * 2, r.of(C_PAY, B_PAY, P_PAY, PAY), pay + v % 100);
        if r.twist > 0 {
            self.later(now, soon * 3, r.twist, r.extra(pay) + v % 100);
        }
    }

    /// He goes for it.
    fn start_raid(&mut self, now: u64, soon: u64) {
        let (r, v) = (self.kept.raid, self.kept.raid.line());
        let drop = RAID_DROP + r.job + 10 * r.place();
        self.kept.big = r.job != BASE;
        self.kept.place = r.waits();
        (self.spot, self.tried, self.land[0]) = (None, 0, None);
        // (The first one he touches sets off the alarm; no Kingfishers.)
        (self.kept.hot, self.kept.gang, self.kept.loaded, self.kept.warned) = (1, 0, 0, false);
        (self.kept.raid.fill, self.filling) = (0, None);
        (self.ground, self.ground_since) = (None, None);
        self.kept.run = Run::Fetch { drop, got: 0, until: self.epoch + A_DAY };
        self.later(now, soon, r.of(C_GO, B_GO, P_GO, SPOT), v);
        if r.job == STATION {
            // (First of all.)
            self.later(now, soon / 2, P_BYE, v);
        } else {
            self.later(now, soon * 2, if r.job == BASE { S_BASE } else { S_COAST }, 100 * u32::from(r.place()) + v % 100);
            self.later(now, soon * 3, R_NAME, r.offers - 1);
        }
        tracing::info!("pete: big job {} (offer {}) for {}, till {}", r.job, r.offers, self.kept.pay, self.epoch + A_DAY);
        menu::status(if r.job == BASE { "Brian marked the money on your map. You have one day." } else { "Brian marked the seized drugs on your map. You have one day." });
        crate::shopmap::refresh();
    }

    /// The police station is sold, for good.
    fn once(&mut self, now: u64) {
        let r = self.kept.raid;
        self.kept.raid.hamlet = true;
        self.later(now, 10_000, P_ONCE, r.line());
    }

    fn end(&mut self) {
        let raid = self.kept.raid.job > 0;
        (self.kept.raid.job, self.kept.raid.fill, self.filling) = (0, 0, None);
        self.kept.run = Run::None;
        self.kept.loaded = 0;
        (self.kept.hot, self.kept.gang, self.kept.big, self.kept.warned) = (0, 0, false, false);
        // (Nothing of this run is told, or comes, in the next.)
        self.talk = None;
        self.due.retain(|d| !matches!(d.1, GO | WALK | COPS | BIG_COPS | GANG | LOW | C_OUT | C_COPS | B_COPS | B_OUT | P_COPS | P_OUT | R_LOW | R_OLD));
        if raid {
            self.kept.raid.rest = self.epoch + RAID_REST;
        } else {
            self.kept.rest = self.epoch + REST;
        }
        self.taking = None;
        self.drop_bales();
    }

    /// The text that stands for reply `k` now, and which of its lines.
    fn worded(&self, k: u8) -> (u8, u32) {
        if k == ME_YES && self.kept.raid.job == STATION { (ME_CRAZY, self.kept.raid.line()) } else { (k, 0) }
    }

    fn sent(&mut self, reply: u8, now: u64) {
        // (His yes to the police station has words of its own.)
        let (word, which) = self.worded(if reply == ME_CRAZY { ME_YES } else { reply });
        let reply = if reply == ME_CRAZY { ME_YES } else { reply };
        if !replies(self.kept.run, self.kept.trusts(), self.menu).contains(&reply) {
            return;
        }
        let v = self.kept.runs;
        self.kept.say(word, which);
        self.menu = None;
        // (Picked before he was done writing.)
        self.due.retain(|d| d.1 != MENU);
        const SOON: u64 = 1_800;
        match reply {
            // (A big job with two days between, or the boat, from 8 pm to 4 am.)
            ME_JOBS => {
                let (big, drop) = (self.big_job().is_some(), self.epoch >= self.kept.rest);
                let luck = now as u32 / 1_000 % 1_000;
                let locked = !big && !super::respect::big_jobs();
                if locked {
                    // (With the ranks off he names none.)
                    self.later(now, SOON, BIG_LOCKED, luck * 2 + u32::from(super::respect::standing().0.is_empty()));
                }
                if big || drop {
                    self.menu = Some((big, drop));
                    self.later(now, if locked { SOON * 2 } else { SOON }, MENU, u32::from(big) + 2 * u32::from(drop) + 4 * luck);
                } else if !locked {
                    self.later(now, SOON, BIG_WAIT, luck);
                }
            }
            ME_NONE => self.later(now, SOON, NOPE, now as u32 / 1_000),
            ME_BIGJOB => match self.big_job() {
                Some(job) => self.offer_raid(job, now, SOON),
                None => self.later(now, SOON, BIG_WAIT, now as u32 / 1_000),
            },
            ME_ASK => {
                if self.epoch < self.kept.rest {
                    self.later(now, SOON, RESTING, v);
                } else if !self.dark() {
                    self.later(now, SOON, DAY, v);
                } else {
                    self.tell(now, SOON);
                }
            }
            ME_WHAT if self.kept.raid.job > 0 => self.tell_raid(now, SOON),
            ME_YES if self.kept.raid.job > 0 => self.start_raid(now, SOON),
            ME_NO if self.kept.raid.job > 0 => {
                let v = self.kept.raid.offers;
                self.no_raid();
                self.later(now, SOON, NOPE, v);
            }
            ME_WAY if self.kept.raid.job > 0 => self.later(now, SOON, R_GOOD, now as u32 / 1_000),
            ME_WHAT => self.tell(now, SOON),
            ME_YES | ME_BIG => {
                self.kept.big = reply == ME_BIG;
                let c = chance(self.epoch ^ (now as i64) << 20, self.kept.runs);
                // (Not twice in a row at one place.)
                let mut drop = (c % PLACES_OF_DROPS as u64) as u8;
                if self.drop_before == Some(drop) {
                    drop = (drop + 1 + (c >> 16) as u8 % 12) % PLACES_OF_DROPS as u8;
                }
                self.drop_before = Some(drop);
                self.kept.place = if (c >> 24).is_multiple_of(OLD_ONE_IN) { OLD } else { CAMP };
                let of = load_of(self.kept.big);
                let cops = shopconfig::int(if self.kept.big { K::PETE_BIG_COPS } else { K::PETE_COPS }) as u64;
                self.kept.hot = talks(c, of, cops);
                // (With the police or without: he asked that the rivals do come, 2026-12-27.)
                // (After any bale, not always the last: he again, the same night.)
                let comes = (c >> 44) % 100 < shopconfig::int(if self.kept.big { K::PETE_BIG_GANG } else { K::PETE_GANG }) as u64;
                self.kept.gang = if comes { 1 + (chance(c as i64, 77) % of as u64) as u8 } else { 0 };
                self.kept.warned = false;
                if self.kept.big {
                    if self.kept.big_pay > 0 {
                        self.kept.pay = self.kept.big_pay;
                    }
                }
                (self.ground, self.ground_since) = (None, None);
                self.kept.run = Run::Fetch { drop, got: 0, until: self.epoch + A_DAY };
                self.kept.loaded = 0;
                self.later(now, SOON, if self.kept.big { BIG_SPOT } else { SPOT }, v);
                tracing::info!("pete: a run for {} (cocaine {}, police at bale {}, Kingfishers at bale {}): Skeeter at place {}, drop {drop} at {:?}, till {}", self.kept.pay, self.kept.big, self.kept.hot, self.kept.gang, self.kept.place, middle(drop), self.epoch + A_DAY);
                menu::status("Brian marked the bales on your map. Bring a boat. You have one day.");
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

    /// Dark by the mod's time or by the clock he sees.
    fn dark(&self) -> bool {
        self.seen_dark || night(self.epoch)
    }

    /// What the clock brings.
    fn clock(&mut self, now: u64) {
        let v = self.kept.runs;
        let r = self.kept.raid;
        match self.kept.run {
            // (He never writes first of work: the owner, 2027-01-01, "he doesnt
            // text you first you text him".)
            Run::Offered { .. } if r.job > 0 => {
                if self.epoch >= r.rest && self.due.is_empty() {
                    self.no_raid();
                }
            }
            Run::Offered { .. } if !self.dark() && self.due.is_empty() => {
                // (Another night.)
                self.kept.run = Run::None;
            }
            Run::Fetch { until, .. } | Run::Deliver { until, .. } if self.epoch >= until && self.taking.is_none() && self.selling.is_none() => {
                tracing::info!("pete: the day is over: {:?}", self.kept.run);
                self.end();
                self.later(now, 0, r.of(C_LATE, B_LATE, P_LATE, LATE), if r.job > 0 { r.line() } else { v });
                menu::status(if r.job == BASE { "Too late. The cash is gone." } else { "Too late. Brian's load is gone." });
            }
            Run::Fetch { until, .. } | Run::Deliver { until, .. } if self.epoch >= until - LOW_AT && !self.kept.warned => {
                self.kept.warned = true;
                self.later(now, 0, if r.job > 0 { R_LOW } else { LOW }, if r.job > 0 { r.offers } else { v });
            }
            Run::Fetch { until, .. } | Run::Deliver { until, .. } if r.job > 0 && r.twist == T_FAST && r.good && self.epoch > until - A_DAY + FAST => self.no_extra("The 12 hours are over. Skeeter won't add the extra."),
            _ => {}
        }
    }

    /// What Skeeter would have added is gone.
    fn no_extra(&mut self, why: &'static str) {
        self.kept.raid.good = false;
        tracing::info!("pete: no extra ({}): {why}", self.kept.raid.twist);
        menu::status(why);
    }

    /// The goods aren't where he was told: they are at the owner's own place.
    fn at_the_first(&mut self) {
        let Run::Fetch { got: 0, until, .. } = self.kept.run else { return };
        self.kept.run = Run::Fetch { drop: RAID_DROP + self.kept.raid.job, got: 0, until };
        (self.spot, self.tried, self.land[0]) = (None, 0, None);
        menu::status("They moved it. Brian marked the new place on your map.");
        crate::shopmap::refresh();
    }

    fn drop_bales(&mut self) {
        (self.spot, self.tried) = (None, 0);
        self.bales_at = [None; BALES];
        (self.ashore, self.land, self.settled) = ([false; BALES], [None; BALES], [false; BALES]);
        super::set_site(SITE, [0.0; 3], 0.0);
        super::set_site_extras(SITE, Vec::new());
        crate::shopmap::refresh();
    }

    fn took(&mut self, i: usize, now: u64) {
        let Run::Fetch { drop, got, until } = self.kept.run else { return };
        let got = got | 1 << i;
        let n = bales_of(got);
        self.bales_at[i] = None;
        let of = self.kept.of();
        let r = self.kept.raid;
        if r.job > 0 {
            self.kept.run = Run::Fetch { drop, got, until };
            self.kept.hot = 0;
            // (No alarm of ours: what stars he gets there are the game's own,
            // so he can sneak in and out. The owner, 2027-01-01: "just leave
            // it native", "let the player sneak in", "same with the other big
            // jobs".)
            self.filling = Some((now, 0));
            if r.twist == T_NIGHT && !at_night(self.epoch) {
                self.no_extra("Opened by day. Skeeter won't add the extra.");
                return;
            }
            menu::status(if r.job == STATION { "Stay by the drugs while the bag fills up." } else { "Stay by the crate while the bag fills up." });
            return;
        }
        self.kept.say(N_BALE, n + 100 * of as u32);
        tracing::info!("pete: bale {n} of {of} ({} units so far)", self.kept.loaded);
        let v = self.kept.runs;
        // (Each bale may be seen; once in a run.)
        let hot = self.kept.hot > 0 && n >= u32::from(self.kept.hot);
        if hot {
            self.kept.hot = 0;
            self.talk = Some(now + 9_000);
            self.later(now, 9_500, if self.kept.big { BIG_COPS } else { COPS }, v);
        }
        if self.kept.gang > 0 && n >= u32::from(self.kept.gang) {
            self.kept.gang = 0;
            (self.groups, self.again) = (groups(chance(self.epoch, v ^ n << 8), self.kept.big), 0);
            tracing::info!("pete: the Kingfishers come after bale {n}: beside their drivers {:?}", self.groups);
            // (After the police, if they come too.)
            self.raid = Some(now + if hot { 21_000 } else { 6_000 });
        }
        if n as usize == of {
            self.kept.run = Run::Deliver { got: n as u8, until };
            self.drop_bales();
            self.later(now, 1_500, GO, self.kept.place.into());
            if !hot && self.raid.is_none() && self.patrol.is_empty() {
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

    /// Off to Skeeter with what he has of the box.
    fn off_with_it(&mut self, now: u64) {
        let Run::Fetch { got, until, .. } = self.kept.run else { return };
        self.filling = None;
        if self.kept.raid.fill >= FULL {
            self.kept.say(N_LOADED, 0);
        }
        self.kept.run = Run::Deliver { got, until };
        self.drop_bales();
        let r = self.kept.raid;
        self.later(now, 4_500, if self.kept.place == OLD { R_OLD } else { r.of(C_OUT, B_OUT, P_OUT, GO) }, r.line());
        if r.twist == T_RIVALS {
            // (As on a boat run: they come once he is by the water.)
            self.groups = groups(chance(self.epoch, r.offers), false);
            self.again = 0;
            self.raid = Some(now + 20_000);
        }
        tracing::info!("pete: off with a bag {} of {FULL} full", self.kept.raid.fill);
        menu::status(format!("Take the {} to Skeeter. He is on your map.", self.kept.raid.what()));
        crate::shopmap::refresh();
    }

    /// The bales left, floating where they were last seen to.
    fn site(&self, drop: u8) {
        let Some(model) = BALE.lock().unwrap_or_else(|e| e.into_inner()).filter(|&m| m != 0) else { return };
        let c = middle(drop);
        let all = self.bales_at.iter().enumerate().filter_map(|(i, p)| p.map(|at| Extra { model, at, heading: HEADINGS[i], nosnap: true, tilt: 0.0 })).collect();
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
            Run::None if s.big_job().is_some() => "Has a big job",
            Run::None if s.epoch < s.kept.rest => "Laying low",
            Run::None if lab.rented => "Your landlord",
            Run::None => "Works at night",
        },
        near: false,
        lines: s.kept.log.iter().map(|&(k, v)| Line { who: who(k), text: kept(text(k, v)), sticker: sticker(k) }).collect(),
        replies: all_replies(run, s.kept.trusts(), s.menu, lab, s.asks).into_iter().map(|(k, v)| if k == ME_YES { s.worded(k) } else { (k, v) }).map(|(k, v)| (k, kept(text(k, v)))).collect(),
        unread: s.kept.unread,
        typing: s.due.iter().any(|d| d.0 < now + 1_800),
    }
}

/// # Safety
/// On the hook's script thread, `original` the handler that gives his ped.
pub(crate) unsafe fn tick(image: usize, original: usize) {
    let now = crate::shop::now_ms();
    let Ok(mut s) = STATE.try_lock() else { return };
    // SAFETY: by contract.
    unsafe { bobs(image, &mut s, now) };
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
        s.seen_dark = night(crate::shopclock::raw_epoch(image));
        if s.generation != modsave::generation() {
            s.generation = modsave::generation();
            (s.taking, s.selling, s.last) = (None, None, None);
        }
        s.clock(now);
        s.due.sort_by_key(|d| d.0);
        while s.due.first().is_some_and(|d| d.0 <= now) {
            let (_, kind, v) = s.due.remove(0);
            if !s.kept.say(kind, v) && matches!(kind, LATE | C_LATE | B_LATE | P_LATE) {
                menu::status("Brian texted you. Open Messages in VC Network.");
            }
        }
        // (Sold before this was kept here.)
        if !s.kept.raid.hamlet && s.kept.raid.job == 0 && super::stranger::sold(STATION) {
            s.kept.raid.hamlet = true;
            tracing::info!("pete: the police station is done: not offered again");
        }
        if s.kept.raid.job > 0 || s.lose.is_some() {
            let me = call(original, &[]);
            if me[0] != 0 {
                let inventory = call(image + crate::shop::INVENTORY_ID_FROM_PED, &[me[0], me[1]])[0] as u32;
                lost(image, inventory, [me[0], me[1]], &mut s, now);
            }
        }
        if crate::shopcargo::taken() && load_of_job(&s.kept).is_some() {
            tracing::info!("pete: big job {} sold to another buyer", s.kept.raid.job);
            super::stranger::job_done(s.kept.raid.job);
            if s.kept.raid.job == STATION {
                s.once(now);
            }
            s.end();
            menu::status("All of it is sold. Brian's job is done.");
        }
        crate::shopcargo::carry(load_of_job(&s.kept), now);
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
        if let Run::Fetch { drop, got, until } = s.kept.run {
            fetch(image, me, inventory, &mut s, (drop, until), got, pos, speed, now);
        }
        let wanted = call(image + GET_WANTED, &me)[0] as i32;
        let r = s.kept.raid;
        if wanted > 0 && r.job > 0 && r.twist == T_QUIET && r.good && matches!(s.kept.run, Run::Fetch { got: 1.., .. } | Run::Deliver { .. }) {
            s.no_extra("The cops are after you. Skeeter won't add the extra.");
        }
        if s.talk.is_some_and(|t| now >= t) {
            s.talk = None;
            let stars = if s.kept.big { BIG_STARS } else { STARS };
            if matches!(s.kept.run, Run::Fetch { .. } | Run::Deliver { .. }) && wanted < stars {
                crate::shoprooms::police::wanted_unseen(image, me, stars as i32);
                tracing::info!("pete: somebody talked: wanted level {wanted} -> {}", call(image + GET_WANTED, &me)[0] as i32);
                menu::status("Somebody talked. Lose the cops before you see Skeeter.");
            }
        }
        // (At the box its own line shows.)
        if s.kept.raid.job > 0 && matches!(s.kept.run, Run::Fetch { .. }) {
            return;
        }
        sell(image, me, inventory, &mut s, pos, wanted, now);
    }
}

/// He died with any of a big job's load: all of it is lost (the owner,
/// 2027-01-01). And what a save from before dev368 still has of such a load in
/// the game's own items goes: in his bags, in his hand, with the police.
///
/// # Safety
/// As `tick`.
unsafe fn lost(image: usize, inventory: u32, me: Entity, s: &mut State, now: u64) {
    // SAFETY: by contract, throughout.
    unsafe {
        let dead = call(image + DEAD_OR_DYING, &[me[0], me[1], 1])[0] & 0xff != 0;
        if dead && load_of_job(&s.kept).is_some() {
            let raid = s.kept.raid;
            tracing::info!("pete: he died with a bag {} of {FULL} full of big job {}: lost", raid.fill, raid.job);
            s.end();
            s.later(now, 15_000, R_LOST, raid.offers);
            menu::status(if raid.job == BASE { "You died. The cash is gone." } else { "You died. The drugs are gone." });
        }
        // Once he is up again.
        let Some((job, left, at, tries)) = s.lose else { return };
        if dead || now < at || crate::shopbag::busy() {
            return;
        }
        let items = Raid { job, ..Raid::default() }.items();
        let next = items.iter().map(|&i| (i, crate::shopbag::carried(image, inventory, i).clamp(0, 999) as u32)).find(|x| x.1 > 0);
        s.lose = None;
        if let Some((item, n)) = next.filter(|_| left > 0 && tries < 6) {
            let n = n.min(left);
            let ticket = crate::shopbag::sell(image, inventory, item, n);
            tracing::info!("pete: {n} of {item:08x} taken off him: {ticket:?}");
            s.lose = Some((job, if ticket.is_ok() { left - n } else { left }, now + 3_000, tries + 1));
            return;
        }
        // The bags emptied here, if nothing else is in them.
        for bag in std::mem::take(&mut s.empties) {
            if let Some(b) = crate::shop::get_item(image, inventory, bag)
                && matches!(b.id, crate::shopmoney::STASH_BAG | 0x970d_49ae)
                && crate::shop::children(image, inventory, bag).is_empty()
            {
                tracing::info!("pete: the emptied bag {:08x}: gone {}", b.id, crate::shopbag::remove_away(image, inventory, &b, b.count.max(1)));
            }
        }
        if left == 0 || tries >= 6 {
            (s.kept.raid.old, s.kept.raid.old_job) = (0, 0);
            return;
        }
        let mut left = left;
        // (In his hand or in a car first.)
        let mut away = crate::shopbag::away(image, inventory, items);
        away.sort_by_key(|a| a.seized);
        for a in &away {
            let n = left.min(a.goods.count.clamp(0, 999) as u32);
            if n > 0 && crate::shopbag::remove_away(image, inventory, &a.goods, n.into()) {
                tracing::info!("pete: {n} of {:08x} taken out of a bag that is not on him", a.goods.id);
                left -= n;
                s.empties.push(a.bag);
            }
        }
        s.lose = Some((job, left, now + 4_000, tries + if s.empties.is_empty() { 2 } else { 1 }));
    }
}

/// # Safety
/// As `tick`.
#[expect(clippy::too_many_arguments)]
unsafe fn fetch(image: usize, me: Entity, inventory: u32, s: &mut State, (drop, until): (u8, i64), got: u8, pos: Pos, speed: f32, now: u64) {
    let c = s.spot.map_or_else(|| middle(drop), |p| [p[0], p[1]]);
    let far = (c[0] - pos[0]).hypot(c[1] - pos[1]);
    // SAFETY: by contract, throughout.
    unsafe {
        if s.kept.raid.job > 0 {
            the_box(image, me, s, got, pos, now);
        } else if far < SEEN + 40.0 && now >= s.looked {
            s.looked = now + 2_000;
            let mut b = BALE.lock().unwrap_or_else(|e| e.into_inner());
            if b.is_none() {
                let found = BALE_MODELS.iter().find(|m| call(image + IS_MODEL_IN_CDIMAGE, &[mm3(m)])[0] & 0xff != 0);
                tracing::info!("pete: the bales are {found:?}");
                *b = Some(found.map_or(0, |m| mm3(m)));
            }
            let size = b.filter(|&m| m != 0).and_then(|m| super::dims(image, m)).map(|(lo, hi)| [lo[2], hi[2]]);
            std::mem::drop(b);
            s.size = size;
            let mut moved = false;
            for i in (0..s.kept.of()).filter(|i| got & 1 << i == 0) {
                let p = bale(drop, until, i);
                // (Where the game knows of no surface: the sea's own height.)
                let top = [20.0, 120.0].into_iter().find_map(|z| crate::shopphotos::water(image, p[0], p[1], z)).unwrap_or(0.0);
                // On land (unless a flood is over it) by the height that the
                // maker thread found.
                let land = s.land[i].filter(|&g| g > top + 0.15);
                let at = [p[0], p[1], rests(top, land, size.unwrap_or([-0.2, 0.2]))];
                if s.ashore[i] != land.is_some() {
                    s.ashore[i] = land.is_some();
                    s.bales_at[i] = None;
                }
                // On land once more to the hand's breadth when he is near: from
                // afar the model may not have been there yet. (Those in the
                // water follow it, see bobs.)
                let exact = land.is_some() && !s.settled[i] && size.is_some() && (p[0] - pos[0]).hypot(p[1] - pos[1]) < GROUND_AT;
                s.settled[i] |= exact;
                // (A flood lifts them; the waves alone do not have them made anew.)
                if s.bales_at[i].is_none_or(|old| (old[2] - at[2]).abs() > if exact { 0.08 } else { 0.9 }) {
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
        if s.kept.raid.job > 0 {
            let d = (c[0] - pos[0]).hypot(c[1] - pos[1]);
            // (Nothing there to open till its ground is found.)
            let shown = spot_of(drop) == 0 || s.spot.is_some();
            let z = s.spot.map_or(box_of(drop)[2], |p| p[2]);
            let by_it = |r: f32| shown && d < r && (z + 1.0 - pos[2]).abs() < 1.5;
            let at_it = by_it(BOX_TALK);
            // (His own goods and the job's share the bag; it has to be with him.)
            if at_it && crate::shopcargo::street_left() {
                shopprompt::offer(Source::Pete, Some((d, "Your backpack isn't with you. Get it first.".into())));
                return;
            }
            if s.filling.is_some() {
                shopprompt::offer(Source::Pete, by_it(FILLS_AT).then(|| (d, if s.kept.raid.job == STATION { "Filling the bag. Stay by the drugs.".into() } else { "Filling the bag. Stay by the crate.".into() })));
                return;
            }
            // (On the box, or the pile.)
            shopprompt::offer_at(Source::Pete, at_it.then(|| (d, if s.kept.raid.job == STATION { COLLECT.into() } else if got == 0 { "Hold Y   Open the crate".into() } else { "Hold Y   Keep filling the bag".into() })), Some(Hang::At([c[0], c[1], z + 0.6])));
            if at_it && shopprompt::pressed(Source::Pete) {
                if got == 0 {
                    s.took(0, now);
                } else {
                    s.filling = Some((now, 0));
                }
            }
        } else if speed < SLOW {
            let near = (0..load_of(s.kept.big)).filter(|i| got & 1 << i == 0).find(|&i| s.bales_at[i].is_some_and(|b| (b[0] - pos[0]).hypot(b[1] - pos[1]) < if s.ashore[i] { REACH_LAND } else { REACH } && (b[2] - pos[2]).abs() < REACH_UP));
            if let Some(i) = near {
                s.taking = Some((i, None, 0, 0));
            }
        }
    }
}

/// The owner's words (2027-01-01: "hold y to collect seized drugs").
const COLLECT: &str = "Hold Y   Collect seized drugs";
/// The police station's pile: so many bales, and the model and size of one.
const PILE: usize = 3;
static PILED: Mutex<Option<(u64, Pos, Pos)>> = Mutex::new(None);

/// The bales still there with the bag so full: two side by side and one on
/// them, which goes first. Places of their origins; `at`: the floor and how
/// he looked there.
fn pile(at: [f32; 4], lo: Pos, hi: Pos, fill: u32) -> Vec<Pos> {
    let (sin, cos) = at[3].to_radians().sin_cos();
    let side = (hi[0] - lo[0]) / 2.0 + 0.02;
    let left = PILE - (fill.min(FULL - 1) as usize * PILE / FULL as usize);
    [(-side, 0.0), (side, 0.0), (0.0, hi[2] - lo[2])].iter().take(left).map(|&(x, up)| [at[0] + x * cos, at[1] + x * sin, at[2] - lo[2] + up]).collect()
}

/// The box and its size about its origin.
static BOX: Mutex<Option<(u64, Pos, Pos)>> = Mutex::new(None);

/// How much more goes in the bag in `ms`.
fn more(ms: u64) -> u32 {
    (u64::from(FULL) * ms.min(500) / FILL_MS) as u32
}

/// A big job's box, and his bag filling up beside it.
///
/// # Safety
/// As `tick`.
unsafe fn the_box(image: usize, me: Entity, s: &mut State, got: u8, pos: Pos, now: u64) {
    let Run::Fetch { drop, .. } = s.kept.run else { return };
    let mut c = box_of(drop);
    if let Some(p) = s.spot {
        c[..3].copy_from_slice(&p);
    }
    let far = (c[0] - pos[0]).hypot(c[1] - pos[1]);
    if let Some((since, last)) = s.filling {
        // SAFETY: by contract.
        let up = unsafe { call(image + DEAD_OR_DYING, &[me[0], me[1], 1]) }[0] & 0xff == 0;
        if far > FILLS_AT || !up {
            s.filling = None;
        } else if last > 0 {
            s.kept.raid.fill = (s.kept.raid.fill + more(now - last)).min(FULL);
            s.filling = Some((since, now));
        } else if super::worn::job_ready() || now > since + BAG_WAITS {
            s.filling = Some((since, now));
        }
    }
    if got != 0 && (s.kept.raid.fill >= FULL || far > OFF_WITH_IT && s.kept.raid.fill > 0) {
        s.off_with_it(now);
        return;
    }
    if far > SEEN || now < s.looked || spot_of(drop) > 0 && s.spot.is_none() {
        return;
    }
    s.looked = now + 1_000;
    let floor = s.land[0].unwrap_or(c[2]);
    if s.kept.raid.job == STATION {
        let mut b = PILED.lock().unwrap_or_else(|e| e.into_inner());
        if b.is_none() {
            // SAFETY: by contract.
            *b = unsafe { BALE_MODELS.iter().map(|m| mm3(m)).filter(|&m| call(image + IS_MODEL_IN_CDIMAGE, &[m])[0] & 0xff != 0).find_map(|m| super::dims(image, m).map(|(lo, hi)| (m, lo, hi))) };
            if b.is_some() {
                tracing::info!("pete: the seized drugs are {b:?}");
            }
        }
        let Some((model, lo, hi)) = *b else { return };
        super::set_site(SITE, [c[0], c[1], c[2]], 150.0);
        super::set_site_extras(SITE, pile([c[0], c[1], floor, c[3]], lo, hi, s.kept.raid.fill).into_iter().map(|at| Extra { model, at, heading: c[3], nosnap: true, tilt: 0.0 }).collect());
        return;
    }
    // SAFETY: by contract.
    let Some((_, model, lo)) = (unsafe { crate_model(image) }) else { return };
    super::set_site(SITE, [c[0], c[1], c[2]], 150.0);
    super::set_site_extras(SITE, vec![Extra { model, at: [c[0], c[1], floor - lo[2]], heading: c[3], nosnap: true, tilt: 0.0 }]);
}

/// The crate of the big jobs: its name, model and low corner. La Casita's stock
/// is in the same one (shopcasita.rs).
///
/// # Safety
/// As `call`.
pub(crate) unsafe fn crate_model(image: usize) -> Option<(&'static str, u64, Pos)> {
    let mut b = BOX.lock().unwrap_or_else(|e| e.into_inner());
    // SAFETY: by contract.
    unsafe {
        if b.is_none() {
            let all: Vec<_> = BOXES.iter().map(|m| mm3(m)).filter(|&m| call(image + IS_MODEL_IN_CDIMAGE, &[m])[0] & 0xff != 0).filter_map(|m| super::dims(image, m).map(|(lo, hi)| (m, lo, hi))).collect();
            *b = biggest(&all);
            if b.is_some() {
                tracing::info!("pete: the box is {b:?}, of {all:?}");
            }
        }
    }
    let (model, lo, _) = (*b)?;
    Some((BOXES.iter().find(|n| mm3(n) == model)?, model, lo))
}

/// A big box that he can still reach over: the biggest of those not over a
/// metre high and 1.7 m long.
fn biggest(all: &[(u64, Pos, Pos)]) -> Option<(u64, Pos, Pos)> {
    let size = |b: &(u64, Pos, Pos)| [0, 1, 2].map(|i| b.2[i] - b.1[i]);
    all.iter().filter(|b| { let d = size(b); (0.4..=1.0).contains(&d[2]) && d[0].max(d[1]) <= 1.7 && d[0].min(d[1]) >= 0.5 })
        .max_by(|a, b| size(a).iter().product::<f32>().total_cmp(&size(b).iter().product()))
        .or_else(|| all.iter().filter(|b| size(b).iter().all(|d| (0.3..=1.7).contains(d))).max_by(|a, b| size(a).iter().product::<f32>().total_cmp(&size(b).iter().product())))
        .copied()
}

/// # Safety
/// As `tick`.
unsafe fn sell(image: usize, me: Entity, inventory: u32, s: &mut State, pos: Pos, wanted: i32, now: u64) {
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
        let Run::Deliver { got, .. } = s.kept.run else {
            shopprompt::offer(Source::Pete, None);
            return;
        };
        if s.kept.raid.job > 0 && super::worn::at_trunk() {
            if super::worn::other_bag() {
                shopprompt::offer(Source::Pete, Some((0.0, "Put your other bag down first, then take the backpack.".into())));
                return;
            }
            shopprompt::offer_at(Source::Pete, Some((0.0, format!("Hold Y   {TAKE_PACK}"))), super::worn::trunk());
            if pressed {
                tracing::info!("pete: he takes the backpack out of the trunk");
                super::worn::take_out();
            }
            return;
        }
        let there = s.skeeter.as_ref().is_some_and(|a| a.ready && (a.at[0] - pos[0]).hypot(a.at[1] - pos[1]) < TALK);
        if s.kept.raid.job > 0 && crate::shopcargo::away() && (there || fence_near(pos).is_some()) {
            shopprompt::offer(Source::Pete, Some((0.0, "Your bag isn't with you. It is marked on the map.".into())));
            return;
        }
        if s.kept.raid.job > 0 && to_a_fence(image, me, s, pos, wanted, pressed, now) {
            return;
        }
        let here = s.skeeter.as_ref().filter(|a| a.ready).map(|a| (a.at[0] - pos[0]).hypot(a.at[1] - pos[1]) + if (a.at[2] - pos[2]).abs() < 3.0 { 0.0 } else { 100.0 });
        let Some(d) = here.filter(|&d| d < TALK) else {
            shopprompt::offer(Source::Pete, None);
            return;
        };
        // (At his chest: he stands still.)
        let on_him = s.skeeter.as_ref().map(|a| Hang::At([a.at[0], a.at[1], pos[2] + 0.1]));
        if wanted > 0 {
            shopprompt::offer(Source::Pete, Some((d, "Skeeter won't deal with the cops around. Lose them first.".into())));
            return;
        }
        if s.kept.raid.job > 0 {
            let pay = share(s.full(), s.kept.raid.fill);
            let pay = pay + s.kept.raid.extra(pay);
            shopprompt::offer_at(Source::Pete, Some((d, format!("Hold Y   Sell the {} for {}", s.kept.raid.what(), money(pay.into())))), on_him);
            if pressed {
                paid(s, pay, now);
            }
            return;
        }
        let carried = crate::shopbag::carried(image, inventory, goods(s.kept.big)).clamp(0, 999) as u32;
        let pay = pays(s.full(), got.into(), s.kept.of(), s.kept.loaded, carried);
        shopprompt::offer_at(Source::Pete, Some((d, format!("Hold Y   Sell the bales for {}", money(pay.into())))), on_him);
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

/// The words of the prompt on a fence, as the owner wrote them (2027-01-01: hold LT on
/// him, then "sell your contraband" on Y; B stays the game's own sale). What it
/// pays is in the line at the top right.
/// At the trunk, where a press of Y opens and shuts it: see shophud.rs.
pub(crate) const TAKE_PACK: &str = "Take the backpack";
pub(crate) const SELL_FENCE: &str = "Sell your contraband";

/// The fence he stands with, for the title's prompt on him.
static FENCE_PED: Mutex<Option<(Entity, &'static str)>> = Mutex::new(None);

pub(crate) fn fence_ped() -> Option<(Entity, &'static str)> {
    *FENCE_PED.lock().unwrap_or_else(|e| e.into_inner())
}

/// Who at a fence's is the fence himself. Another man stands about by the
/// game's Tyrone, and the nearest of the two changed as he walked: the prompt
/// came and went with them ("it showed up for a split second then i couldnt find
/// it", the owner, 2027-01-01; his log, 06:56:39 to 06:56:43). The one he can
/// aim at takes the prompt up, so that one it is; one who doesn't is not.
struct Aim {
    right: Option<Entity>,
    wrong: Vec<Entity>,
    /// Since when LT is held at the one asked for, not taken up.
    since: Option<(Entity, std::time::Instant)>,
}
static AIM: Mutex<Aim> = Mutex::new(Aim { right: None, wrong: Vec::new(), since: None });
const AIMED_FOR: std::time::Duration = std::time::Duration::from_millis(400);

/// The prompt stands on `him`: LT is down, and the game has taken it up.
pub(crate) fn aimed(him: Entity, trigger: bool, taken: bool) {
    let mut a = AIM.lock().unwrap_or_else(|e| e.into_inner());
    if taken {
        (a.right, a.since) = (Some(him), None);
        a.wrong.retain(|w| *w != him);
    } else if trigger {
        if a.since.is_none_or(|s| s.0 != him) {
            a.since = Some((him, std::time::Instant::now()));
        }
    } else if a.since.take().is_some_and(|s| s.0 == him && s.1.elapsed() >= AIMED_FOR) && a.right != Some(him) && !a.wrong.contains(&him) {
        // (Only once LT is up: no change under his thumb.)
        tracing::info!("pete: {him:x?} is not the fence: he can't be aimed at");
        a.wrong.push(him);
    }
}

/// Which of `all` (the nearest to the fence's own place first).
fn the_fence(a: &mut Aim, all: &[Entity], now: Option<Entity>) -> Option<Entity> {
    if all.iter().all(|e| a.wrong.contains(e)) {
        a.wrong.clear();
    }
    a.right.filter(|r| all.contains(r)).or(now.filter(|n| all.contains(n) && !a.wrong.contains(n))).or_else(|| all.iter().copied().find(|e| !a.wrong.contains(e)))
}

/// He picked his other goods: the game's own prompt on the fence has the word
/// for so long, or until he walks off.
static OTHER: Mutex<Option<std::time::Instant>> = Mutex::new(None);
/// (Long: the game's whole sale goes through its own prompt.)
const OTHER_FOR: std::time::Duration = std::time::Duration::from_secs(300);

pub(crate) fn other_goods() {
    *OTHER.lock().unwrap_or_else(|e| e.into_inner()) = Some(std::time::Instant::now());
}

pub(crate) fn others_turn() -> bool {
    OTHER.lock().unwrap_or_else(|e| e.into_inner()).is_some_and(|t| t.elapsed() < OTHER_FOR)
}

/// The line beside one of the game's own fences; whether there is one.
///
/// # Safety
/// As `tick`.
unsafe fn to_a_fence(image: usize, me: Entity, s: &mut State, pos: Pos, wanted: i32, pressed: bool, now: u64) -> bool {
    let Some(f) = fence_near(pos) else {
        *AIM.lock().unwrap_or_else(|e| e.into_inner()) = Aim { right: None, wrong: Vec::new(), since: None };
        return false;
    };
    if now >= s.fence.0 {
        // SAFETY: by contract.
        let mut all: Vec<_> = unsafe {
            super::people_within(image, f.at, FENCE_ROOM)
                .into_iter()
                .filter(|p| p.0 != me && (p.2[2] - pos[2]).abs() < 1.5 && call(image + DEAD_OR_DYING, &[p.0[0], p.0[1], 1])[0] & 0xff == 0)
                .map(|p| (apart(p.2, pos), p.1, p.2, p.0))
                .filter(|n| n.0 < FENCE_TALK)
                .collect()
        };
        all.sort_by(|a, b| apart(a.2, f.at).total_cmp(&apart(b.2, f.at)));
        let who = the_fence(&mut AIM.lock().unwrap_or_else(|e| e.into_inner()), &all.iter().map(|p| p.3).collect::<Vec<_>>(), fence_ped().map(|p| p.0));
        let near = all.iter().copied().find(|p| Some(p.3) == who);
        if let Some((_, model, at, e)) = near.filter(|n| fence_ped().is_none_or(|p| p.0 != n.3)) {
            tracing::info!("pete: {} is taken to be {e:x?}, model {model:x} at {at:.2?}, one of {} (he at {pos:.2?})", f.name, all.len());
        }
        s.fence = (now + 500, near.map(|n| (n.0, f.name)));
        *FENCE_PED.lock().unwrap_or_else(|e| e.into_inner()) = near.map(|n| (n.3, f.name));
    }
    let Some((d, name)) = s.fence.1 else {
        *OTHER.lock().unwrap_or_else(|e| e.into_inner()) = None;
        return false;
    };
    if others_turn() {
        shopprompt::offer(Source::Pete, None);
        return true;
    }
    if wanted > 0 {
        shopprompt::offer(Source::Pete, Some((d, format!("{name} won't deal with the cops around. Lose them first."))));
        return true;
    }
    let pay = share(street(s.kept.pay), s.kept.raid.fill);
    shopprompt::offer(Source::Pete, Some((d, format!("Hold Y   {SELL_FENCE}"))));
    if pressed {
        tracing::info!("pete: big job {} sold to {name} for {pay}", s.kept.raid.job);
        crate::shopbank::put(pay.into(), "Fence, Brian's job");
        s.end();
        s.said = Some((format!("{name} paid {}. It is in the Bank of Hialeah.", money(pay.into())), now + 6_000));
    }
    true
}

fn paid(s: &mut State, pay: u32, now: u64) {
    let (v, r) = (s.kept.runs, s.kept.raid);
    crate::shopbank::put(pay.into(), "Brian's run");
    s.kept.say(N_SOLD, pay);
    super::stranger::job_done(r.job);
    if r.job == 0 {
        s.kept.runs += 1;
    } else if r.job == STATION {
        s.once(now);
    } else if r.twist > 0 {
        s.later(now, 9_000, if r.good { T_KEPT } else { T_MISSED }, r.line());
    }
    s.end();
    s.later(now, 5_000, r.of(C_PAID, B_PAID, P_PAID, PAID), if r.job > 0 { r.line() } else { v });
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

/// Points looked at round a big job's place, and so many at a time.
const AROUND: usize = 40;
const TRIES: usize = 4;

/// The ground under the bales he is near, for those that came down on land.
///
/// # Safety
/// As `maker_tick`; rays against the map only.
unsafe fn ground_of_bales(image: usize, me: Entity, s: &mut State, now: u64) {
    let Run::Fetch { drop, got, until } = s.kept.run else { return };
    // (The box's floor: from his middle down, whatever is over it.)
    if let Some(p) = fixed(drop, 0) {
        // SAFETY: by contract.
        unsafe {
            let pos = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
            let near = (p[0] - pos[0]).hypot(p[1] - pos[1]);
            if spot_of(drop) > 0 {
                if s.spot.is_some() || got != 0 || now < s.look_ground || near > GROUND_AT {
                    return;
                }
                s.look_ground = now + 300;
                // (Some at a time; a yard road too once no other ground was found.)
                let c = box_of(drop);
                let found = (0..TRIES).find_map(|k| {
                    let k = s.tried + k;
                    let q = super::hits::places::spread([c[0], c[1]], k % AROUND, 1.7);
                    let g = super::alley::outside(image, q, c[2], c[2], k < AROUND)?;
                    ((g - c[2]).abs() < 2.5 && vehicles_near(image, [q[0], q[1], g], 4.5).is_empty()).then_some([q[0], q[1], g])
                });
                if let Some(p) = found {
                    tracing::info!("pete: the big job's goods are at {p:.2?}, place {} ({} tried, he at {pos:.1?})", spot_of(drop), s.tried + TRIES);
                    (s.spot, s.land[0]) = (Some(p), Some(p[2]));
                    crate::shopmap::refresh();
                    return;
                }
                s.tried += TRIES;
                if s.tried >= 2 * AROUND {
                    // (From afar the ground may not have been there yet.)
                    if near < 45.0 {
                        let under = [[0.0, 0.0], [6.0, 0.0], [-6.0, 0.0], [0.0, 6.0], [0.0, -6.0]].map(|d: [f32; 2]| ray(image, [c[0] + d[0], c[1] + d[1], c[2] + 60.0], [c[0] + d[0], c[1] + d[1], c[2] - 20.0], 1).map(|h| h.1[2]));
                        tracing::warn!("pete: no open ground at place {} of the big job (heights there {under:.1?}): it is at the first", spot_of(drop));
                        s.at_the_first();
                    } else {
                        s.tried = 0;
                    }
                }
                return;
            }
            if s.land[0].is_none() && now >= s.look_ground && (p[0] - pos[0]).hypot(p[1] - pos[1]) < 30.0 {
                s.look_ground = now + 1_000;
                s.land[0] = ray(image, [p[0], p[1], p[2] + 0.9], [p[0], p[1], p[2] - 1.5], 1).map(|h| h.1[2]).filter(|z| (z - p[2]).abs() < 0.6);
                if let Some(z) = s.land[0] {
                    tracing::info!("pete: the floor of the big job is at {z:.2}");
                }
            }
        }
        return;
    }
    if now < s.look_ground || s.bales_at.iter().all(Option::is_none) {
        return;
    }
    s.look_ground = now + 1_000;
    // SAFETY: by contract, throughout.
    unsafe {
        let pos = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
        for i in (0..load_of(s.kept.big)).filter(|i| got & 1 << i == 0) {
            let p = bale(drop, until, i);
            if s.land[i].is_none() && (p[0] - pos[0]).hypot(p[1] - pos[1]) < GROUND_AT {
                s.land[i] = ray(image, [p[0], p[1], 14.0], [p[0], p[1], -3.0], 1).map(|h| h.1[2]);
                if let Some(z) = s.land[i] {
                    tracing::info!("pete: the ground under bale {i} is at {z:.2}");
                }
            }
        }
    }
}

/// # Safety
/// On the rooms' maker thread.
pub(super) unsafe fn maker_tick(image: usize, maker: super::Maker, me: Entity, now: u64) {
    let Ok(mut g) = STATE.try_lock() else { return };
    let s = &mut *g;
    // SAFETY: by contract.
    unsafe {
        patrol(image, maker, me, s);
        ground_of_bales(image, me, s, now);
    }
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
                call(image + staff::SCENARIO_IN_PLACE, &[e[0], e[1], u64::from(crate::shop::joaat(b"stand_smoke")), 0, 1, 0, u64::from((-1.0f32).to_bits()), 0]);
                let at = unplace(&call(image + GET_COORDS, &[e[0], e[1], 1]));
                a.ready = true;
                a.look = now + 5_000;
                tracing::info!("pete: Skeeter ({}) at {at:?}", SKEETER_MODELS[a.model]);
            } else if a.entity != [0; 2] && call(image + DOES_EXIST, &a.entity)[0] & 0xff == 0 {
                tracing::info!("pete: Skeeter is gone: made again");
                s.skeeter = None;
            } else if a.look != 0 && now >= a.look {
                a.look = 0;
                let e = a.entity;
                let smokes = call(image + staff::USING_SCENARIO, &[e[0], e[1], 0])[0] & 0xff != 0;
                tracing::info!("pete: Skeeter smokes: {smokes}");
                if !smokes {
                    call(image + staff::SCENARIO_IN_PLACE, &[e[0], e[1], u64::from(crate::shop::joaat(b"dps_stand")), 0, 1, 0, u64::from((-1.0f32).to_bits()), 0]);
                }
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
            s.skeeter = Some(Actor { task: Some((task, holder, now)), entity: [0; 2], at, ready: false, model, look: 0 });
        }
    }
}

// The Kingfishers' patrol: their airboat, two of them in it, set in the
// water ahead of him once he has all of the bales, and after him from there.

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
const COMBAT_ABILITY: Addr = Addr(0x3cd_79c0);
const SHOOT_RATE: Addr = Addr(0x3cd_84d0);
const COMBAT_RANGE: Addr = Addr(0x3cd_7d40);
const COMBAT_MOVEMENT: Addr = Addr(0x3cd_7cc0);
const IS_SHOOTING: Addr = Addr(0x4bd_1930);
/// TASK_DRIVE_BY, as the hired guards use it (shopguards.rs).
const DRIVE_BY: Addr = Addr(0x4bf_9e30);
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
const OFF: [f32; 4] = [200.0, 160.0, 240.0, 120.0];
const LOST_AT: f32 = 600.0;
/// Checks (6 s each) without coming closer before they try the other way.
const NO_CLOSER: u8 = 3;
/// SET_VEHICLE_FORWARD_SPEED (vehicle 2, m/s).
const FORWARD_SPEED: Addr = Addr(0x4a9_33c0);
/// Nearer than this they have met him; one that never did is sent again, this
/// many times a run.
const MET: f32 = 90.0;
const AGAIN: u8 = 3;
/// How long they look for water to set out from.
const LOOK_FOR: u64 = 10 * 60_000;
/// He is shot at from this near.
const FIRE_AT: f32 = 150.0;
/// The most beside the driver ("add passenger", the owner, 2026-12-27), if the
/// boat has the seats.
const GUNS: u8 = 4;
const PASSENGERS: Addr = Addr(0x4a8_4370);
const SEAT_FREE: Addr = Addr(0x4a8_a720);
const CLEAR_TASKS: Addr = super::alley::CLEAR_TASKS;
const IN_COMBAT: Addr = super::hits::IN_COMBAT;
/// LO_MISSION_DEFAULT_PISTOL: one hand is free to shoot from a boat.
const PISTOL: u64 = 0x8db3_5c42;
const GIVE_UP: u64 = 6 * 60_000;

const RIVALS: &str = "King Fishers know you got dope they are coming for you";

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
    /// Passengers that were to come, that the boat takes, and that do come.
    wanted: u8,
    room: u8,
    seats: u8,
    /// The seat of each of them.
    sits: [u8; 1 + GUNS as usize],
    /// Where the boat has been since when.
    still: Option<(Pos, u64)>,
    /// Times each of the crew was seen to shoot, and how the gunners were told
    /// last (a fight, or shots from the boat).
    shots: [u32; 1 + GUNS as usize],
    ways: [u8; 1 + GUNS as usize],
    since: u64,
    told: u64,
    /// How far off it was then, and whether the driver was told otherwise.
    gap: f32,
    other_way: bool,
    no_closer: u8,
    /// Where he and the boat were, and when.
    was: Option<(Pos, Pos, u64)>,
    logged: u64,
    fired: u64,
    met: bool,
    /// It came to nothing: another is to come.
    missed: bool,
    /// Just set out after him: to be said on the screen.
    comes: bool,
}

/// Those that are out, and the next to come.
///
/// # Safety
/// As `maker_tick`.
unsafe fn patrol(image: usize, maker: super::Maker, me: Entity, s: &mut State) {
    let now = crate::shop::now_ms();
    // (Or is still at it: they come after any bale.)
    let delivers = matches!(s.kept.run, Run::Fetch { .. } | Run::Deliver { .. });
    // SAFETY: by contract.
    unsafe {
        let (mut missed, mut comes) = (Vec::new(), false);
        s.patrol.retain_mut(|p| {
            let stays = one(image, maker, me, delivers, p, now);
            missed.extend(std::mem::take(&mut p.missed).then_some(p.wanted));
            comes |= std::mem::take(&mut p.comes);
            stays
        });
        if comes {
            // (At the bottom of the screen, in the owner's words; he wants no
            // text of Brian's for it, 2026-12-27.)
            s.said = Some((RIVALS.into(), now + 7_000));
        }
        if !missed.is_empty() && delivers && s.again < AGAIN {
            s.again += 1;
            s.groups.append(&mut missed);
            s.raid = Some(now + 3_000);
            tracing::info!("pete: he left the airboat behind: another comes ({} of {AGAIN})", s.again);
        }
        // (One at a time is made.)
        if !s.groups.is_empty() && s.patrol.iter().all(|p| matches!(p.step, Step::After | Step::Over)) {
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
        if !delivers || now > due + LOOK_FOR || image + BOAT_MISSION == 0 {
            tracing::info!("pete: {} boat(s) did not come", s.groups.len());
            (s.raid, s.groups) = (None, Vec::new());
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
        let Some(wanted) = s.groups.pop() else { return };
        // (The next has as long to find its water.)
        s.raid = (!s.groups.is_empty()).then_some(now + 8_000);
        let Some((task, pin)) = lottest::start_vehicle(image, maker.native, model, at) else {
            tracing::warn!("pete: the airboat was not started");
            s.groups.push(wanted);
            s.raid = Some(due.max(now.saturating_sub(LOOK_FOR / 2)));
            return;
        };
        tracing::info!("pete: the Kingfishers set out from {at:.0?}, he is at {here:.0?}, {} more to come", s.groups.len());
        s.patrol.push(Patrol { step: Step::Boat { task, pin, since: now }, boat: [0; 2], at, crew: Vec::new(), wanted, room: 1, seats: 1, sits: [0; 1 + GUNS as usize], still: None, shots: [0; 1 + GUNS as usize], ways: [0; 1 + GUNS as usize], since: now, told: 0, gap: 0.0, other_way: true, no_closer: 0, was: None, logged: 0, fired: 0, met: false, missed: false, comes: false });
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
                    p.missed = true;
                    return false;
                }
                p.boat = e;
                let (q, r) = (place([p.at[0], p.at[1], p.at[2] + 0.4]), place([0.0, 0.0, p.at[3].to_radians()]));
                call(image + MISSION_ENTITY, &[e[0], e[1], 1, 1]);
                call(image + SET_COORDS, &[e[0], e[1], q[0], q[1], 0, 0, 0, 0, 0]);
                call(image + SET_ROTATION, &[e[0], e[1], r[0], r[1], 2, 1]);
                call(image + BOAT_ANCHOR, &[e[0], e[1], 1]);
                let seats = call(image + PASSENGERS, &e)[0] as i32;
                p.room = seats.clamp(1, 12) as u8;
                p.seats = p.wanted.clamp(1, GUNS.min(p.room));
                tracing::info!("pete: the airboat takes {seats} beside its driver: {} come", p.seats);
                p.step = Step::Crew { asked: None, tries: 0 };
            }
            Step::Crew { asked, tries } => {
                if !there(p.boat) {
                    tracing::warn!("pete: the airboat is gone before its crew came");
                    p.missed = true;
                    over = Some("");
                } else if let Some((task, pin, since)) = asked {
                    let Some((e, status)) = lottest::poll(image, *task, pin, *since, now) else { return true };
                    *asked = None;
                    if e == [0; 2] {
                        *tries += 1;
                        tracing::warn!("pete: a Kingfisher was not made (status {status})");
                    } else {
                        // The wheel first, then the seats beside and behind.
                        let seat = p.crew.len().checked_sub(1).map_or(u64::from(u32::MAX), |k| k as u64);
                        p.sits[p.crew.len()] = p.crew.len().saturating_sub(1) as u8;
                        call(image + MISSION_ENTITY, &[e[0], e[1], 1, 1]);
                        // (Armed before they sit down: in the seats behind none
                        // took a gun up, his run of 2026-12-27, 05:32.)
                        for loadout in [LOADOUT, PISTOL] {
                            call(image + GIVE_LOADOUT, &[e[0], e[1], loadout, LOADOUT_STAGE]);
                        }
                        super::guards::draws(image, e);
                        call(image + INTO_VEHICLE, &[e[0], e[1], p.boat[0], p.boat[1], seat]);
                        // (What goes on round them does not take them off him.)
                        call(image + BLOCK_EVENTS, &[e[0], e[1], 1]);
                        call(image + SET_REL, &[e[0], e[1], ENEMY]);
                        call(image + REL_BETWEEN, &[5, ENEMY, ALLY]);
                        call(image + FLEE_ATTRIBUTES, &[e[0], e[1], 0, 0]);
                        // (Always fights, does not flee, shoots from the boat, stays in it.)
                        for (what, on) in [(7u64, 1u64), (43, 1), (8, 0), (6, 1), (61, 1), (75, 0)] {
                            call(image + COMBAT_ATTR, &[e[0], e[1], what, on]);
                        }
                        // (Able, fast on the trigger, and at him rather than away.)
                        for (native, v) in [(COMBAT_ABILITY, 2u64), (SHOOT_RATE, 1_000), (COMBAT_RANGE, 2), (COMBAT_MOVEMENT, 2)] {
                            if image + native != 0 {
                                call(image + native, &[e[0], e[1], v]);
                            }
                        }
                        call(image + ACCURACY, &[e[0], e[1], 30]);
                        p.crew.push(e);
                    }
                } else if p.crew.len() > usize::from(p.seats) || *tries >= 4 {
                    if p.crew.is_empty() {
                        p.missed = true;
                        over = Some("");
                    } else {
                        let b = p.boat;
                        call(image + BOAT_ANCHOR, &[b[0], b[1], 0]);
                        call(image + ENGINE_ON, &[b[0], b[1], 1, 1, 0]);
                        tracing::info!("pete: {} Kingfishers after him", p.crew.len());
                        p.comes = true;
                        p.step = Step::After;
                    }
                } else {
                    let name = KINGFISHERS[(chance(p.since as i64, p.crew.len() as u32) as usize / 7 + usize::from(*tries)) % 2];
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
                p.met |= gap < MET;
                let b = pos(p.boat);
                if p.still.is_none_or(|(a, _)| (a[0] - b[0]).hypot(a[1] - b[1]) > 15.0) {
                    p.still = Some((b, now));
                }
                if up.is_empty() {
                    over = Some("The Kingfishers are down.");
                } else if gap > LOST_AT || now > p.since + GIVE_UP {
                    // (Lost: another comes, met or not, as often as AGAIN says.)
                    p.missed = delivers && gap > LOST_AT;
                    over = Some(if p.met { "You lost the Kingfishers." } else { "" });
                } else if delivers && gap > 150.0 && p.still.is_some_and(|(_, since)| now > since + 20_000) {
                    tracing::info!("pete: the airboat is stuck at {:.0?}", pos(p.boat));
                    p.missed = true;
                    over = Some("");
                } else if !delivers && gap > 150.0 {
                    over = Some("");
                } else if now >= p.told + 6_000 {
                    // (As a fight he turns and comes back; on the boat task he
                    // ran on past him for 400 m, his run of 05:32. So that is
                    // only for a moment, when the fight gets no closer.)
                    p.no_closer = if p.told != 0 && gap > 70.0 && gap > p.gap - 5.0 { p.no_closer + 1 } else { 0 };
                    if p.no_closer >= if p.other_way { NO_CLOSER } else { 1 } {
                        (p.other_way, p.no_closer) = (!p.other_way, 0);
                        tracing::info!("pete: the airboat does not come closer ({gap:.0} m): {}", if p.other_way { "as a fight" } else { "as a chase" });
                    }
                    (p.told, p.gap) = (now, gap);
                    let b = p.boat;
                    for &e in &up {
                        // (The first of the crew has the wheel. It was asked
                        // of the wrong native before dev202, and so nobody was
                        // ever told to go after him.)
                        if p.crew.first() == Some(&e) && !p.other_way {
                            let f = |v: f32| u64::from(v.to_bits());
                            // Attack, 45 m/s, the avoiding style, close by, open water.
                            call(image + BOAT_MISSION, &[e[0], e[1], b[0], b[1], 0, 0, me[0], me[1], 0, 0, 6, f(45.0), 786_469, f(6.0), 1_071]);
                        } else if p.crew.first() == Some(&e) {
                            call(image + COMBAT_PED, &[e[0], e[1], me[0], me[1], 0, 0, u64::from(u32::MAX), 0]);
                        }
                    }
                }
                // A fast boat left them behind within seconds (his run of
                // 2026-12-27, 04:39): they are helped along, towards him only.
                let driver = p.crew.first().is_some_and(|d| up.contains(d));
                if over.is_none() && driver && there(p.boat) && p.was.is_none_or(|w| now >= w.2 + 200) {
                    let b = p.boat;
                    let at = pos(b);
                    if let Some((his, its, t)) = p.was.replace((here, at, now)).filter(|w| now < w.2 + 1_500) {
                        let moved = |a: Pos, b: Pos| (a[0] - b[0]).hypot(a[1] - b[1]) * 1_000.0 / (now - t) as f32;
                        let heading = f32::from_bits(call(image + GET_HEADING, &b)[0] as u32);
                        let ahead = [-heading.sin(), heading.cos()];
                        let to = [here[0] - at[0], here[1] - at[1]];
                        let onward = (at[0] - its[0]) * ahead[0] + (at[1] - its[1]) * ahead[1] > 0.0;
                        if let Some(v) = braked(moved(at, its), gap, ahead, to).filter(|_| onward && image + FORWARD_SPEED != 0) {
                            call(image + FORWARD_SPEED, &[b[0], b[1], u64::from(v.to_bits())]);
                        } else if let Some(v) = helped(moved(here, his), moved(at, its), gap, ahead, to)
                            && image + FORWARD_SPEED != 0
                            && [20.0, 120.0].into_iter().find_map(|z| crate::shopphotos::water(image, at[0], at[1], z)).is_some_and(|top| (at[2] - top).abs() < 2.0)
                            && ray(image, [at[0], at[1], at[2] + 1.2], [at[0] + ahead[0] * 40.0, at[1] + ahead[1] * 40.0, at[2] + 1.2], 1).is_none()
                        {
                            call(image + FORWARD_SPEED, &[b[0], b[1], u64::from(v.to_bits())]);
                        }
                    }
                }
                // All but the driver shoot at him all the while. Until dev203
                // none was ever seen to (his run of 2026-12-27, 04:39): each now
                // has a gun in hand, and whoever has not fired by the next look
                // is told the other way: shots from the boat, or a fight.
                for (k, e) in p.crew.iter().enumerate().filter(|(_, e)| up.contains(e)) {
                    p.shots[k] += u32::from(call(image + IS_SHOOTING, e)[0] & 0xff != 0);
                }
                if over.is_none() && gap < FIRE_AT && now >= p.fired + 5_000 && image + DRIVE_BY != 0 {
                    p.fired = now;
                    for (k, &e) in p.crew.iter().enumerate().skip(1).filter(|(_, e)| up.contains(e)) {
                        let shots = std::mem::take(&mut p.shots[k]);
                        let (held, gun) = super::guards::draws(image, e);
                        let fights = call(image + IN_COMBAT, &[e[0], e[1], me[0], me[1]])[0] & 0xff != 0;
                        tracing::info!("pete: gunner {k}: {gap:.0} m, seen firing {shots} times, told {}, in combat {fights}, held {held:08x}, best {gun:08x}", ["nothing", "to shoot from the boat", "to fight"][usize::from(p.ways[k])]);
                        // (One that fires is let be, and one at him from afar.)
                        if shots > 0 || p.ways[k] == 2 && fights && gap > 80.0 {
                            continue;
                        }
                        // No gun can be used in this seat: the next free one.
                        if [held, gun] == [0, 0] {
                            let b = p.boat;
                            let next = (1..p.room).map(|n| (p.sits[k] + n) % p.room).find(|&n| call(image + SEAT_FREE, &[b[0], b[1], u64::from(n)])[0] & 0xff != 0);
                            if let Some(n) = next {
                                p.sits[k] = n;
                                call(image + INTO_VEHICLE, &[e[0], e[1], b[0], b[1], u64::from(n)]);
                                tracing::info!("pete: gunner {k} moves to seat {n}: {:08x?}", super::guards::draws(image, e));
                            }
                        }
                        call(image + CLEAR_TASKS, &[e[0], e[1], 0, 0]);
                        if p.ways[k] != 2 {
                            // (This is what they fired on, in his run of 05:32.)
                            p.ways[k] = 2;
                            call(image + COMBAT_PED, &[e[0], e[1], me[0], me[1], 0, 0, u64::from(u32::MAX), 0]);
                        } else {
                            p.ways[k] = 1;
                            let (zero, pattern) = (place([0.0; 3]), u64::from(crate::shop::joaat(b"firing_pattern_full_auto")));
                            call(image + DRIVE_BY, &[e[0], e[1], me[0], me[1], 0, 0, zero[0], zero[1], u64::from(170f32.to_bits()), 100, 0, pattern]);
                        }
                    }
                }
                if now >= p.logged + 5_000 {
                    p.logged = now;
                    let b = pos(p.boat);
                    tracing::info!("pete: patrol {gap:.0} m off, {} up, the boat at {b:.0?}, he at {here:.0?}", up.len());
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

/// The speed the airboat is given when it falls behind: a little more than
/// his, reached bit by bit, and only while it points at him.
fn helped(his: f32, its: f32, gap: f32, ahead: [f32; 2], to: [f32; 2]) -> Option<f32> {
    let points = (ahead[0] * to[0] + ahead[1] * to[1]) / to[0].hypot(to[1]).max(1.0);
    let want = (his + 9.0).clamp(20.0, 48.0);
    (gap > 45.0 && points > 0.8 && its < want).then(|| (its + 3.0).min(want))
}

/// Past him or away from him it slows down, so that it can turn round.
fn braked(its: f32, gap: f32, ahead: [f32; 2], to: [f32; 2]) -> Option<f32> {
    let points = (ahead[0] * to[0] + ahead[1] * to[1]) / to[0].hypot(to[1]).max(1.0);
    (gap > 20.0 && points < 0.2 && its > 9.0).then(|| (its - 3.0).max(8.0))
}

/// Water ahead of him to set out from (a fast boat leaves those behind it
/// long before their crew is made), else beside or behind, heading to him.
fn set_out(here: Pos, facing: f32, water: impl Fn(f32, f32) -> Option<f32>) -> Option<[f32; 4]> {
    for d in OFF {
        for turn in [20.0f32, -20.0, 45.0, -45.0, 70.0, -70.0, 100.0, -100.0, 150.0, -150.0, 180.0] {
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
        let unpin = |h: *mut u64| crate::shoprooms::pins::let_go(image, h);
        unpin(holder.as_mut_ptr());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fence_stays_the_same_man() {
        let (a, b) = ([1, 1], [2, 2]);
        let mut aim = Aim { right: None, wrong: vec![], since: None };
        assert_eq!(the_fence(&mut aim, &[a, b], None), Some(a));
        // The other one is nearer now: still the same.
        assert_eq!(the_fence(&mut aim, &[b, a], Some(a)), Some(a));
        // He can't be aimed at: the other, and that one from then on.
        aim.wrong.push(a);
        assert_eq!(the_fence(&mut aim, &[a, b], Some(a)), Some(b));
        aim.right = Some(b);
        assert_eq!(the_fence(&mut aim, &[a, b], Some(a)), Some(b));
        // Nobody left: from the beginning.
        aim = Aim { right: None, wrong: vec![a], since: None };
        assert_eq!((the_fence(&mut aim, &[a], Some(a)), the_fence(&mut aim, &[], Some(a))), (Some(a), None));
    }

    #[test]
    fn brian_lets_the_lab_and_asks_twice_before_he_takes_it_back() {
        let mut s = state();
        let was = std::mem::take(&mut s.kept);
        let mut lab = Lab { a_day: 5_000, ..Lab::default() };
        assert_eq!(all_replies(Run::None, false, None, lab, false).iter().map(|&(k, v)| text(k, v)).collect::<Vec<_>>(), ["Hey boss man, any jobs?", "Rent me the lab, $5,000 a day"]);
        assert_eq!(s.sent_lab(ME_RENT, lab, 10), Some(ME_RENT));
        lab = Lab { owned: true, rented: true, ..lab };
        // (Not offered: nothing is sent.)
        assert_eq!((s.sent_lab(ME_RENT, lab, 30), s.sent_lab(ME_SURE, lab, 30)), (None, None));
        assert_eq!(s.sent_lab(ME_BACK, lab, 30), None);
        assert_eq!(all_replies(Run::None, true, None, lab, s.asks), [(ME_SURE, 0), (ME_KEEP, 0)]);
        assert_eq!(s.sent_lab(ME_SURE, lab, 40), Some(ME_SURE));
        // Bought: only the runs are left.
        assert_eq!(all_replies(Run::None, false, None, Lab { owned: true, ..Lab::default() }, false), [(ME_JOBS, 0)]);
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
            assert_eq!(k <= ME_OFF || k == ME_BIG || matches!(k, ME_BIGJOB | ME_JOBS | ME_NONE | ME_CRAZY) || (ME_RENT..=ME_OWE).contains(&k), who(k) == Who::Me);
        }
        assert_eq!(kept("same".into()).as_ptr(), kept("same".into()).as_ptr());
        for run in [Run::None, Run::Offered { told: false }, Run::Offered { told: true }, Run::Fetch { drop: 0, got: 0, until: 0 }, Run::Deliver { got: 1, until: 0 }] {
            assert!([false, true].iter().flat_map(|&t| [None, Some((t, !t)), Some((true, true))].into_iter().flat_map(move |m| replies(run, t, m))).collect::<Vec<_>>().iter().all(|&k| who(k) == Who::Me));
        }
    }

    #[test]
    fn he_is_kept_with_the_save() {
        assert!(Kept::default().lines().is_empty());
        for run in [Run::None, Run::Offered { told: true }, Run::Fetch { drop: 28, got: 5, until: 99_000 }, Run::Deliver { got: 4, until: 7 }] {
            let k = Kept { run, rest: 1_234, runs: 3, loaded: 15, pay: 57_500, place: 1, hot: 3, gang: 4, big: true, big_pay: 150_000, warned: true, raid: Raid { job: 0, offers: 3, rest: 77, fill: 520, old: 12, old_job: COAST, hamlet: true, twist: T_QUIET, good: true }, unread: 2, log: vec![(PAY, 60_000), (ME_YES, 0), (N_SOLD, 60_000)] };
            assert_eq!(Kept::parse(&k.lines()), k);
        }
        // A save of before the prices.
        let old = Kept::parse(&["pete 3 0 4 9 5 1 20 0 7.0 2.0".into()]);
        assert_eq!((old.run, old.loaded, old.pay, old.place, old.log.len()), (Run::Deliver { got: 4, until: 9 + A_DAY }, 20, 0, 0, 2));
        let odd = Kept::parse(&["pete 2 77 0 5 0 0 0 0 200.1 x 7.0".into()]);
        assert_eq!((odd.run, odd.log.len()), (Run::Fetch { drop: PLACES_OF_DROPS as u8 - 1, got: 0, until: 5 + A_DAY }, 1));
    }

    #[test]
    fn a_run_from_the_offer_to_the_last_bale() {
        let mut s = State { kept: Kept::default(), generation: 0, due: Vec::new(), next: 0, epoch: 10 * 24 * HOUR + 12 * HOUR, seen_dark: false, photo: None, menu: None, asks: false, taking: None, selling: None, bales_at: [None; BALES], ashore: [false; BALES], land: [None; BALES], spot: None, tried: 0, settled: [false; BALES], size: None, afloat: [None; BALES], waves: [f32::MAX, f32::MIN], bobbed: 0, waves_at: 0, looked: 0, last: None, skeeter: None, ground: None, drop_before: None, talk: None, raid: None, groups: Vec::new(), again: 0, patrol: Vec::new(), ground_since: None, look_ground: 0, said: None, filling: None, fence: (0, None), lose: None, empties: Vec::new() };
        // (No big job in this one.)
        s.kept.raid.rest = i64::MAX;
        // Not by day.
        s.clock(1);
        assert_eq!(s.kept.run, Run::None);
        s.sent(ME_JOBS, 1);
        s.due.clear();
        s.sent(ME_ASK, 1);
        assert_eq!((s.kept.run, s.due[0].1), (Run::None, DAY));
        s.due.clear();
        s.epoch += 9 * HOUR;
        // He never writes first.
        s.clock(2);
        assert!(s.kept.run == Run::None && s.due.is_empty());
        s.sent(ME_YES, 3);
        assert_eq!(s.kept.run, Run::None);
        s.sent(ME_JOBS, 3);
        s.due.clear();
        s.sent(ME_ASK, 3);
        assert_eq!((s.kept.run, s.due.iter().map(|d| d.1).collect::<Vec<_>>()), (Run::Offered { told: true }, vec![HEY, JOB, PAY]));
        s.sent(ME_YES, 4);
        let Run::Fetch { got: 0, until, .. } = s.kept.run else { panic!() };
        assert_eq!(until, s.epoch + A_DAY);
        // Helped along only while behind, slower and pointing at him.
        assert_eq!(helped(30.0, 20.0, 200.0, [0.0, 1.0], [0.0, 200.0]), Some(23.0));
        assert_eq!(helped(30.0, 38.0, 200.0, [0.0, 1.0], [0.0, 200.0]), Some(39.0));
        assert!(helped(30.0, 20.0, 30.0, [0.0, 1.0], [0.0, 30.0]).is_none() && helped(30.0, 20.0, 200.0, [0.0, -1.0], [0.0, 200.0]).is_none());
        // The rivals come on every run.
        assert!((1..=4).contains(&s.kept.gang));
        assert!(braked(20.0, 60.0, [0.0, 1.0], [0.0, -60.0]) == Some(17.0) && braked(20.0, 60.0, [0.0, 1.0], [0.0, 60.0]).is_none() && braked(8.0, 60.0, [0.0, 1.0], [0.0, -60.0]).is_none());
        (s.kept.hot, s.kept.gang) = (2, 3);
        // The second bale is seen: once, and before the rest is on board.
        s.took(0, 5);
        assert!(s.talk.is_none());
        s.took(1, 5);
        assert!(s.talk.take().is_some() && s.kept.hot == 0 && matches!(s.kept.run, Run::Fetch { .. }));
        assert!(s.groups.is_empty() && s.raid.is_none());
        // The rivals after the third, once.
        s.took(2, 5);
        assert!(!s.groups.is_empty() && s.kept.gang == 0 && s.raid.take().is_some());
        s.took(3, 5);
        assert!(s.raid.is_none());
        let all = |big| (0..400).map(|i| groups(chance(i, 1), big)).collect::<std::collections::HashSet<_>>();
        assert!(all(false).len() == 6 && all(true).len() == 7 && all(true).iter().flatten().all(|&n| (1..=GUNS).contains(&n)));
        assert!(s.talk.is_none());
        assert_eq!(s.kept.run, Run::Deliver { got: 4, until });
        // Little time left: said once.
        s.due.clear();
        s.epoch = until - LOW_AT;
        s.clock(5);
        s.clock(5);
        assert_eq!(s.due.iter().map(|d| d.1).collect::<Vec<_>>(), [LOW]);
        paid(&mut s, 60_000, 6);
        assert_eq!((s.kept.run, s.kept.runs, s.kept.rest), (Run::None, 1, s.epoch + REST));
        s.clock(7);
        assert_eq!(s.kept.run, Run::None);
        // Too late: with none, with some and on the way to Skeeter.
        for run in [Run::Fetch { drop: 1, got: 0, until: s.epoch }, Run::Fetch { drop: 1, got: 0b101, until: s.epoch }, Run::Deliver { got: 4, until: s.epoch }] {
            s.kept.run = run;
            s.due.clear();
            s.clock(8);
            assert_eq!((s.kept.run, s.due[0].1), (Run::None, LATE));
        }
    }

    #[test]
    fn after_five_runs_he_has_cocaine_too() {
        let k = Kept { run: Run::Offered { told: false }, runs: TRUST - 1, ..Kept::default() };
        let mut s = State { kept: k, generation: 0, due: Vec::new(), next: 0, epoch: 10 * 24 * HOUR + 21 * HOUR, seen_dark: false, photo: None, menu: None, asks: false, taking: None, selling: None, bales_at: [None; BALES], ashore: [false; BALES], land: [None; BALES], spot: None, tried: 0, settled: [false; BALES], size: None, afloat: [None; BALES], waves: [f32::MAX, f32::MIN], bobbed: 0, waves_at: 0, looked: 0, last: None, skeeter: None, ground: None, drop_before: None, talk: None, raid: None, groups: Vec::new(), again: 0, patrol: Vec::new(), ground_since: None, look_ground: 0, said: None, filling: None, fence: (0, None), lose: None, empties: Vec::new() };
        s.sent(ME_WHAT, 1);
        s.sent(ME_BIG, 2);
        assert_eq!((s.kept.run, s.kept.big), (Run::Offered { told: true }, false));
        s.kept.runs = TRUST;
        s.due.clear();
        s.tell(3, 1);
        assert_eq!(s.due.last().map(|d| (d.1, d.2)), Some((BIG, s.kept.big_pay)));
        assert!((56_000..=100_000).contains(&s.kept.big_pay));
        s.sent(ME_BIG, 4);
        assert!(s.kept.big && s.kept.pay == s.kept.big_pay);
        (s.kept.hot, s.kept.gang) = (6, 6);
        for i in 0..BALES - 1 {
            s.took(i, 5);
        }
        assert!(matches!(s.kept.run, Run::Fetch { .. }) && Kept::parse(&s.kept.lines()) == s.kept);
        s.took(BALES - 1, 5);
        assert!(matches!(s.kept.run, Run::Deliver { got: 6, .. }) && !s.groups.is_empty() && s.talk < s.raid);
        assert_eq!(pays(150_000, 6, load_of(true), 30, 30), 150_000);
        paid(&mut s, 150_000, 6);
        assert!(!s.kept.big && text(N_BALE, 603) == "3 of 6 bales picked up" && text(N_BALE, 2) == "2 of 4 bales picked up");
        // About a third of the usual runs are seen, and six in ten of the big.
        for (of, percent, share) in [(FEW, 10, 344), (BALES, 15, 623)] {
            let hot = (0..4_000).filter(|&i| talks(chance(i, 7), of, percent) > 0).count() / 4;
            assert!(hot.abs_diff(share) < 40, "{hot}");
        }
    }

    #[test]
    fn a_big_job_comes_every_two_days_with_other_words() {
        let mut s = state();
        let was = std::mem::take(&mut s.kept);
        s.due.clear();
        s.epoch = 10 * A_DAY + 12 * HOUR;
        // A nobody hears what he still has to make, and of the drop alone.
        crate::shoprooms::respect::restore(&["respect has 70050 made 70050 open 0".into()]);
        s.sent(ME_JOBS, 0);
        assert_eq!((s.menu, s.due.iter().map(|d| (d.1, d.2)).collect::<Vec<_>>()), (Some((false, true)), vec![(BIG_LOCKED, 0), (MENU, 2)]));
        s.sent(ME_BIGJOB, 0);
        assert!(s.kept.run == Run::None && text(BIG_LOCKED, 2).contains("Soldier") && !text(BIG_LOCKED, 3).contains("Soldier"));
        crate::shoprooms::respect::restore(&["respect has 375000 made 375000 open 0".into()]);
        (s.kept, s.menu) = (Kept::default(), None);
        s.due.clear();
        let (mut said, mut jobs, mut rounds) = (std::collections::HashSet::new(), Vec::new(), Vec::new());
        for n in 0..50u64 {
            // By day too, but only to who asks.
            s.clock(n);
            assert!(s.kept.run == Run::None && s.due.is_empty() && s.kept.raid.job == 0);
            s.sent(ME_JOBS, n);
            s.due.clear();
            s.sent(ME_BIGJOB, n);
            let job = s.kept.raid.job;
            jobs.push(job);
            assert!(s.kept.run == Run::Offered { told: true } && s.kept.trusts() == false);
            s.sent(ME_BIG, n);
            s.due.sort_by_key(|d| d.0);
            let mix: Vec<String> = s.due.iter().map(|d| text(d.1, d.2)).collect();
            let r = s.kept.raid;
            assert!(mix.len() == 4 + usize::from(r.twist > 0) && s.due[0].1 == GOT, "{mix:?}");
            assert!(said.insert(mix[1].clone()) || n >= 18, "{mix:?}");
            // (At night, for the one that is to be done then.)
            s.epoch = s.epoch / A_DAY * A_DAY + 23 * HOUR;
            if job != STATION {
                rounds.push((job, r.place(), r.twist));
            }
            let (most, less) = [("$1,000,000", "$500,000"), ("$2,000,000", "$1,000,000"), ("$700,000", "$350,000")][usize::from(job) - 1];
            assert!(mix[3].contains(most) && mix[3].contains(less) && mix[3].contains("skeeter"), "{mix:?}");
            let yes = s.worded(ME_YES);
            s.due.clear();
            s.sent(yes.0, n);
            assert_eq!(s.kept.log.last(), Some(&yes));
            s.due.sort_by_key(|d| d.0);
            assert_eq!((yes.0 == ME_CRAZY, s.due[0].1 == P_BYE && s.due[1].1 == P_GO), (job == STATION, job == STATION));
            s.due.clear();
            assert_eq!(Kept::parse(&s.kept.lines()), s.kept);
            assert!(load_of_job(&s.kept).is_none());
            // Where he was told; the place is kept, and the owner's is the last resort.
            assert_eq!((spot_of(match s.kept.run { Run::Fetch { drop, .. } => drop, _ => 0 }), s.kept.place), (r.place(), r.waits()));
            if n % 7 == 6 {
                s.at_the_first();
                assert!(matches!(s.kept.run, Run::Fetch { drop, .. } if drop == RAID_DROP + job));
            }
            s.took(0, n);
            // (No alarm of ours, and no text of one.)
            assert!(s.talk.is_none() && !s.due.iter().any(|d| matches!(d.1, C_COPS | B_COPS | P_COPS)) && s.filling.is_some());
            // The bag fills, and is kept so.
            assert_eq!(load_of_job(&s.kept).map(|l| (l.worth, l.full)), Some((0, [500_000, 1_000_000, 350_000][usize::from(job) - 1])));
            s.kept.raid.fill = 520;
            assert_eq!(Kept::parse(&s.kept.lines()), s.kept);
            assert_eq!(load_of_job(&s.kept).map(|l| l.worth), Some([260_000, 520_000, 182_000][usize::from(job) - 1]));
            s.kept.raid.fill = FULL;
            s.off_with_it(n);
            assert_eq!((share(s.kept.pay, s.kept.raid.fill), load_of_job(&s.kept).map(|l| l.worth)), [(1_000_000, Some(500_000)), (2_000_000, Some(1_000_000)), (700_000, Some(350_000))][usize::from(job) - 1]);
            assert!(matches!(s.kept.run, Run::Deliver { .. }) && s.raid.is_some() == (r.twist == T_RIVALS) && s.groups.is_empty() == s.raid.is_none());
            (s.raid, s.groups) = (None, Vec::new());
            assert_eq!(s.due.iter().any(|d| d.1 == if r.waits() == OLD { R_OLD } else { B_OUT }), job == BASE || r.waits() == OLD);
            // A fifth more for doing it as asked.
            assert_eq!(s.kept.raid.extra(s.kept.pay), if r.twist > 0 { s.kept.pay / 5 } else { 0 });
            if r.twist == T_FAST && n % 2 == 0 {
                s.epoch += FAST + 1;
                s.clock(n);
                assert!(s.kept.raid.extra(s.kept.pay) == 0 && Kept::parse(&s.kept.lines()) == s.kept);
            }
            let pay = s.kept.pay;
            paid(&mut s, pay, n);
            assert!(load_of_job(&s.kept).is_none() && s.kept.raid.fill == 0);
            assert!(s.kept.runs == 0 && s.kept.raid.job == 0 && s.due.iter().any(|d| d.1 == [C_PAID, B_PAID, P_PAID][usize::from(job) - 1]));
            s.due.clear();
            // Not before two days are over.
            s.epoch += RAID_REST - 1;
            s.kept.rest = i64::MAX;
            s.sent(ME_JOBS, n);
            assert!(s.menu.is_none());
            assert!(s.kept.run == Run::None && s.due.iter().all(|d| d.1 == BIG_WAIT) && !s.due.is_empty());
            s.due.clear();
            // A drop tonight, if he has that.
            s.kept.rest = 0;
            s.sent(ME_JOBS, n);
            assert_eq!((s.menu, text(s.due[0].1, 2)), (Some((false, true)), "nothing big right now. but i got a drop coming in tonight".into()));
            s.sent(ME_BIGJOB, n);
            assert!(s.kept.run == Run::None && s.kept.raid.job == 0);
            s.sent(ME_NONE, n);
            assert!(s.menu.is_none() && s.due.len() == 1 && s.due[0].1 == NOPE);
            s.due.clear();
            s.epoch += 1;
        }
        // The police station once, the other two in turn.
        assert!(jobs[..3] == [COAST, BASE, STATION] && !jobs[3..].contains(&STATION) && jobs[3..].windows(2).all(|j| j[0] != j[1]), "{jobs:?}");
        assert!(rounds[..2] == [(COAST, 0, 0), (BASE, 0, 0)]);
        for j in [COAST, BASE] {
            let all: Vec<_> = rounds.iter().filter(|r| r.0 == j).collect();
            assert!(all.windows(2).all(|r| r[0].1 != r[1].1 && r[0].2 != r[1].2), "{all:?}");
            assert!(all[1..13].iter().collect::<std::collections::HashSet<_>>().len() >= 11, "{all:?}");
        }
        assert!(at_night(23 * HOUR) && at_night(4 * HOUR) && !at_night(5 * HOUR) && !at_night(21 * HOUR));
        assert_eq!((raid_drop(101, COAST), raid_drop(112, BASE), raid_drop(199, BASE), raid_drop(0, STATION)), (101, 112, 102, 103));
        // Three bales that go one by one, the one on top first.
        let heap = |fill| pile([10.0, 20.0, 5.0, 0.0], [-0.3, -0.2, -0.1], [0.3, 0.2, 0.3], fill);
        assert_eq!([0, 333, 334, 667, FULL].map(|f| heap(f).len()), [3, 3, 2, 1, 1]);
        let h = heap(0);
        assert!((h[1][0] - h[0][0] - 0.64).abs() < 1e-3 && (h[0][2] - 5.1).abs() < 1e-3 && (h[2][2] - 5.5).abs() < 1e-3);
        let all = [(1, [0.0; 3], [0.3, 0.3, 0.3]), (2, [-0.6, -0.5, 0.0], [0.6, 0.5, 0.8]), (3, [0.0; 3], [3.0, 2.0, 2.0])];
        assert!(biggest(&all).is_some_and(|b| b.0 == 2) && biggest(&all[2..]).is_none());
        // Six seconds by the box, whatever the steps are.
        assert_eq!(((0..60).map(|_| more(100)).sum::<u32>() + 50) / 100, FULL / 100);
        // The owner's save of dev367: 25 of the game's units for a full bag; one
        // bag only; half of it sold already; an air base job before the box.
        assert_eq!((from_items(25, 11, 0, COAST), from_items(12, 0, 0, COAST), from_items(24, 12, 12, BASE), from_items(24, 12, 24, BASE)), ((1_000, 25, COAST), (500, 12, COAST), (500, 12, BASE), (1_000 * 0, 0, 0)));
        let old = Kept::parse(&["pete 3 0 1 9 5 1 25 0 p=250000 s=0 h=0 k=0 b=1 c=0 w=0 j=1 o=8 t=7 x=2047 y=0 66.1".into()]);
        assert_eq!((old.raid.fill, old.raid.old, old.raid.old_job, old.loaded, old.pay), (FULL, 25, COAST, 0, 250_000));
        assert_eq!(Kept::parse(&old.lines()), old);
        assert!(fence_near([-1_221.0, 86.0, 1.0]).is_some_and(|f| f.name == "Yasmani") && fence_near([-812.8, 1_422.5, 8.0]).is_some_and(|f| f.name == "Tyrone"));
        // (Down in the street before Tyrone's house; Skeeter's camp.)
        assert!(fence_near([-812.8, 1_420.0, 3.5]).is_none() && fence_near([-3_992.5, -4_132.0, 2.0]).is_none());
        // Left unanswered for a day, or not wanted: there for the next who asks.
        for no in [false, true] {
            s.sent(ME_JOBS, 20);
            s.due.clear();
            s.sent(ME_BIGJOB, 20);
            s.due.clear();
            if no {
                s.sent(ME_NO, 20);
                assert_eq!(s.due[0].1, NOPE);
            } else {
                s.epoch += RAID_WAITS;
                s.clock(20);
            }
            assert!(s.kept.run == Run::None && s.kept.raid.job == 0 && s.big_job().is_some());
            s.due.clear();
        }
        // A boat run, big job or not: from eight to four.
        for (hour, kinds) in [(12, vec![DAY]), (19, vec![DAY]), (4, vec![DAY]), (3, vec![HEY, JOB, PAY]), (20, vec![HEY, JOB, PAY])] {
            (s.epoch, s.kept.rest, s.kept.run) = (s.epoch / A_DAY * A_DAY + hour * HOUR, 0, Run::None);
            s.due.clear();
            s.sent(ME_JOBS, 21);
            s.due.clear();
            s.sent(ME_ASK, 21);
            assert_eq!((s.kept.raid.job, s.due.iter().map(|d| d.1).collect::<Vec<_>>()), (0, kinds), "{hour}");
        }
        s.sent(ME_YES, 21);
        assert!(matches!(s.kept.run, Run::Fetch { drop, .. } if drop < RAID_DROP) && s.big_job().is_some());
        s.drop_bales();
        // Every line of theirs fits, and no list says one thing twice.
        assert!((0..16).all(|v| text(MENU, v).len() <= 80 && text(GOT, v).is_ascii()));
        for k in (C_HEY..=R_LOW).chain(P_HEY..=P_LATE) {
            let all: Vec<String> = (0..10).map(|v| text(k, if matches!(k, C_PAY | B_PAY | P_PAY) { 1_400_000 + v } else { v })).collect();
            assert!(all.iter().all(|t| t.len() <= 80 && t.is_ascii() && !t.contains('\'')), "{all:?}");
        }
        for k in S_COAST..=P_ONCE {
            for v in 0..4 {
                for of in if k <= S_BASE { vec![0, 100, 200, 300] } else { vec![200_000, 2_000_000] } {
                    let t = text(k, of + v);
                    assert!(t.len() <= 80 && t.is_ascii() && !t.contains('\''), "{t}");
                }
            }
        }
        s.kept = was;
        s.due.clear();
        (s.talk, s.raid, s.said, s.epoch) = (None, None, None, 0);
    }

    #[test]
    fn he_pays_for_what_comes() {
        assert_eq!(pays(60_000, 4, FEW, 20, 20), 60_000);
        assert_eq!(pays(60_000, 4, FEW, 20, 99), 60_000);
        assert_eq!(pays(60_000, 2, FEW, 10, 10), 30_000);
        assert_eq!(pays(60_000, 4, FEW, 20, 5), 15_000);
        assert_eq!(pays(60_000, 4, FEW, 20, 0), 0);
        // The game gave no weed: not his fault.
        assert_eq!(pays(60_000, 4, FEW, 0, 0), 60_000);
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
    fn the_patrol_sets_out_from_water_ahead_of_him_and_heads_for_him() {
        // He goes north: they start north of him, coming at him.
        let a = set_out([10.0, 20.0, 0.0], 0.0, |_, _| Some(0.5)).unwrap();
        assert!((a[0] + 58.4).abs() < 0.1 && (a[1] - 207.9).abs() < 0.1 && a[2] == 0.5);
        assert!((a[3] - 200.0).abs() < 0.1);
        // Land behind: somewhere else, still heading for him.
        let b = set_out([0.0; 3], 90.0, |x, _| (x < 0.0).then_some(0.0)).unwrap();
        let (s, c) = b[3].to_radians().sin_cos();
        let d = b[0].hypot(b[1]);
        assert!((b[0] - s * d).abs() < 0.5 && (b[1] + c * d).abs() < 0.5, "{b:?}");
        assert!(set_out([0.0; 3], 0.0, |_, _| None).is_none());
    }

    #[test]
    fn a_bale_follows_the_water() {
        assert_eq!(follows(None, 1.0, 0.016), 1.0);
        assert_eq!(follows(Some(9.0), 1.0, 0.016), 1.0);
        let z = follows(Some(1.0), 1.4, 0.016);
        assert!(z > 1.0 && z < 1.1);
        assert!((0..60_000).step_by(16).all(|t| sways(t, 3).iter().all(|v| v.abs() < 0.1)));
        assert!((sways(1_000, 0)[0] - sways(1_016, 0)[0]).abs() < 0.003);
    }

    #[test]
    fn the_places() {
        for (i, a) in DROPS.iter().enumerate() {
            assert!(DROPS[i + 1..].iter().all(|b| (a[0] - b[0]).hypot(a[1] - b[1]) > 400.0));
        }
        // Its underside: on the ground, or a third of its height under water,
        // wherever the model's origin is.
        for size in [[0.0, 0.6], [-0.3, 0.3]] {
            assert!((rests(1.0, Some(3.0), size) + size[0] - 2.98).abs() < 0.001);
            assert!((rests(1.0, None, size) + size[0] - 0.8).abs() < 0.001);
        }
        for drop in 0..PLACES_OF_DROPS as u8 {
            for until in [0, 77_777] {
                let all: Vec<_> = (0..BALES).map(|i| bale(drop, until, i)).collect();
                let c = middle(drop);
                for (i, a) in all.iter().enumerate() {
                    // The red line's farthest reach each way.
                    assert!((-5720.0..-2720.0).contains(&a[0]) && (-6440.0..-3330.0).contains(&a[1]), "{drop}: {a:?}");
                    assert!((a[0] - c[0]).hypot(a[1] - c[1]) < SEEN - 100.0);
                    // (None by itself, far from the others.)
                    assert!(all.iter().filter(|b| *b != a).any(|b| (a[0] - b[0]).hypot(a[1] - b[1]) < 500.0));
                    assert!(all[i + 1..].iter().all(|b| (249.0..766.0).contains(&(a[0] - b[0]).hypot(a[1] - b[1]))), "{drop}: {all:?}");
                }
            }
        }
        assert!(is_marker(BLIP | 1) && is_marker(BLIP | 9) && !is_marker(0x504b_0003));
        assert_eq!(place([1.0, 2.0, 3.0]).len(), 2);
    }
}
