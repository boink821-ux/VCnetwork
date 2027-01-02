//! A traffic stop (the owner, 2027-01-01: "also cops pull you over have a pull
//! over mechanic start drafting at one star when they see you speeding or
//! commiting infraction if i flee, dont stop or i have drugs i get two stars",
//! then "okay build it").
//!
//! And on 2027-01-01, 23:47 to 23:51 UTC: "i dotn want gimmicks like that" (on
//! messages and a car made for it), "only if a vanilla unspawned cop sees me then
//! he pulls me over", "COPS SEES INFRACTION (ONE STAR) he tries to pull me over 10
//! seconds but make sure maintains speed behind me if i dont stop 2 stars and
//! chase begins".
//!
//! The star for bad driving (shoppolice.rs, `traffic`) begins it: one of the
//! game's own cops at the wheel saw him, and it is he who comes. He drives behind
//! him at his speed with lights and siren, and the others stay out of it. He
//! stops: the cop parks behind him, and it ends with a ticket (the star is gone)
//! or, with drugs on him, with two stars. Drives he on for 10 s, or off, or gets
//! out, it is two stars too. Everything from two stars on is the game's own.
//! Whatever happens, the hold on its cops is let go.
//!
//! [`tick`] runs on the maker's thread with the rest of the police, [`desk`] on
//! the hook's: what he carries and his money are read there.

#[path = "ticket.rs"]
pub(super) mod ticket;

use super::{Entity, Look, Pos, bits, driver, road_limit};
use super::super::alley::{BLOCK_EVENTS, CLEAR_TASKS, DEAD_OR_DYING, DOES_EXIST, GET_COORDS, KEEP_TASK, MISSION_ENTITY};
use super::super::{call, dist, place, ray, unplace};
use crate::modaddr::Addr;
use crate::shopconfig::{self as cfg, K};
use std::sync::Mutex;
use std::sync::atomic::{AtomicI32, Ordering};

/// VI_SET_WANTED_INCIDENT_DISPATCH_ENABLED (incident, bool): more police may be
/// sent. VI_SET_WANTED_INCIDENT_CAN_BE_EVADED (incident, bool): with no, his
/// hidden time stays at 0.
const DISPATCH: Addr = Addr(0x3e9_0830);
const EVADED: Addr = Addr(0x3e9_00b0);
const DRIVE_TO: Addr = Addr(0x44c_9120);
/// TASK_VEHICLE_ESCORT (ped 2, car 2, whom 2, where, speed, style, metres): at
/// their speed. (Read in the game's code: every `where` it doesn't know, as -1, is
/// the same as 1, behind in a line; 0, 2 and 3 are the other places.)
const ESCORT: Addr = Addr(0x44c_9520);
/// TASK_VEHICLE_PARK (ped 2, car 2, place 2, heading in radians, how, degrees it
/// may be off, engine stays on). Nose in, by what the last game's numbers mean.
const PARK: Addr = Addr(0x44c_9c00);
const NOSE_IN: u64 = 1;
const PARKS_MOST: u8 = 4;
/// So near its place it stands behind him.
const IN_PLACE_M: f32 = 4.0;
/// Slower than this he is stopping, and faster than that he isn't any more: the cop
/// leaves the chase then and rolls up to so far behind him, from so far off on.
/// ("cop pulls up left of me and back ups to get behind ai not smart", the owner,
/// 2027-01-02: he came on at 70 mph till he stood.)
const SLOWS: f32 = 11.0;
const GOES_ON: f32 = 15.0;
const ROLLS_UP_M: f32 = 15.0;
const ROLLS_FROM_M: f32 = 90.0;
const BEHIND: u64 = 0xffff_ffff;
/// As fast as he may go for it (m/s), what he drives round and through for it (as
/// shophits.rs' HURRY), and how near.
const FASTEST: f32 = 60.0;
const HURRY: u64 = 0x10_003c;
const FOLLOWS_M: f32 = 9.0;
const IS_SHOOTING: Addr = Addr(0x4bd_1930);
/// Out of a parked car's standing pose at once (as shophits.rs).
const SCENARIO_EXIT: Addr = Addr(0x446_2480);
/// SET_TASK_VEHICLE_CHASE_IDEAL_PURSUIT_DISTANCE (ped, metres).
const CHASE_GAP: Addr = Addr(0x44c_3dc0);
/// A cop who stands this long is told again; told so many times he doesn't come.
/// (The owner's log, 2027-01-02 00:28 UTC: one parked by the highway saw him, was
/// told to follow, and never moved.)
const STANDS_MS: u64 = 2_500;
const TOLD_MOST: u8 = 4;
/// No look for this long: the game was paused, and that time doesn't count.
const PAUSED_MS: u64 = 3_000;

/// He is behind him from here on, and the time runs; he has so long to get there.
const LIGHTS_M: f32 = 40.0;
const COMES_MS: u64 = 45_000;
/// He stands and waits, and the cop on his way has come no nearer (by so many m) for
/// so long: he goes by the roads then, no more by the chase, which steers straight
/// at him and for one who stands went back and forth 70 to 95 m off for 45 s ("cops
/// got bugged", the owner, 2027-01-02 04:59 UTC). By the roads it may be farther
/// first.
const NEARER_M: f32 = 5.0;
const NO_NEARER_MS: u64 = 4_000;
const BY_ROAD_MS: u64 = 12_000;
const BY_ROAD: f32 = 22.0;
/// Standing, and the cop still not there after so long more: nobody's fault.
const PARKS_FAR_MS: u64 = 30_000;
const CANT_COME: &str = "the cop can't get to him: he may go";
/// The time to stop runs only while the cop is this near; farther than that, and
/// he has run.
const WITH_HIM_M: f32 = 60.0;
const LOST_M: f32 = 180.0;
/// So long he has to stop; more if he is nearly there.
const STOPS_MS: u64 = 10_000;
const SLOWS_MS: u64 = 5_000;
/// (m/s) stopped, slowing down, driving off.
const STOPPED: f32 = 1.5;
const SLOW: f32 = 7.0;
const OFF: f32 = 5.0;
/// He stands: at most so long for the car to park behind him; then the cop comes
/// to his window ("it should just be them to my window instead of opening my door
/// and just give ticket", the owner, 2027-01-02), in at most so long.
const PARKS_MS: u64 = 15_000;
const WALKS_MS: u64 = 40_000;
/// Not at the one window by then: he tries the other.
const OTHER_SIDE_MS: u64 = 14_000;
/// So long after the siren he took his time.
/// (9 s from 100 mph was no long time: the owner's log, 2027-01-02.)
const LATE_MS: u64 = 12_000;
/// Back in his car by then, or he is left to himself.
const BACK_MS: u64 = 40_000;
/// TASK_LEAVE_VEHICLE (ped 2, car 2, flags, whom 2, any, int; the title's scripts
/// give 0 for all of the rest), TASK_ENTER_VEHICLE (shopguards.rs),
/// TASK_GO_STRAIGHT_TO_COORD (shopalley.rs), TASK_TURN_PED_TO_FACE_COORD.
const LEAVE_CAR: Addr = Addr(0x44c_74a0);
const ENTER_CAR: Addr = Addr(0x4bf_a020);
const GO_STRAIGHT: Addr = Addr(0x44c_5be0);
const TURN_TO: Addr = Addr(0x44c_8780);
/// VI_GET_ENTRY_POINT_POSITION_FOR_SEAT (ped 2, car 2, seat): where one stands to
/// get in there, so beside that window.
const BY_THE_DOOR: Addr = Addr(0x4bf_41b0);
/// As near as this he is at the window.
const AT_WINDOW_M: f32 = 1.2;
/// Afterwards they leave him alone for so long, and no cop minds how he drives.
const LEAVES_MS: u64 = 5_000;
const REST_MS: u64 = 30_000;
/// He stands outside his car: so near it he only gets told to get back in, and has
/// so long from the first time on ("what if youre standing outside the car", "the
/// cops should yell get back in your vehicle", the owner, 2027-01-02).
const BY_CAR_M: f32 = 14.0;
const BACK_IN_MS: u64 = 13_000;
const YELLS_MS: u64 = 4_300;
const YELLS_M: f32 = 30.0;
/// The cop waits where he is till he has gone by him so far, or as good as stands.
/// (Told at once he pulled out in front of him at 106 mph: "the cop pulled in front
/// of me", the owner, 2027-01-02 02:32 UTC; he hit him and flew out of the car.)
const PASSED_M: f32 = 6.0;
const CREEPS: f32 = 4.0;
/// Farther off than he was at the nearest by this: he went another way.
const TURNED_OFF_M: f32 = 20.0;
/// How far behind him it parks.
const PARKS_M: f32 = 9.0;

/// What he did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Why {
    Speeding,
    WrongWay,
    RedLight,
}

/// The ticket: $250 to $1,000, for speeding by how far he was `over` (mph).
fn fine(why: Why, over: f32) -> u32 {
    match why {
        Why::RedLight => 250,
        Why::WrongWay => 500,
        Why::Speeding => ((250.0 + (over - 15.0).clamp(0.0, 50.0) * 15.0) / 50.0).round() as u32 * 50,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    /// The star was asked for; the cop is on his way.
    Asked,
    /// He is behind him: he is to stop.
    Lights,
    /// He stands.
    Held,
    /// The cop gets out and comes to his window.
    Walks,
    /// They look at what he has, and write the ticket.
    Desk,
    /// He is at the window: the talk (shopticket.rs).
    Talks,
    /// Done: they go.
    Leaves,
}

/// What a look finds.
#[derive(Clone, Copy)]
struct Seen {
    phase: Phase,
    /// How long this phase has lasted.
    age: u64,
    stars: i32,
    /// He sits in the car he was seen in, and its speed.
    in_car: bool,
    speed: f32,
    /// How far the cop is who comes for him.
    cop_m: f32,
    /// The cop waits for him to go by.
    waits: bool,
    /// How long ago the lights came on, by the clock.
    lit: u64,
    /// How fast he was at the look before.
    was: f32,
    /// Outside: how far from his car (far, if he sits in another), and how long ago
    /// he was first told to get back in.
    off_m: f32,
    told_in: u64,
    /// He shoots, or the cop behind him is down.
    fights: bool,
    /// It stands behind him.
    parked: bool,
    /// Told again and again, his car doesn't move.
    stuck: bool,
    /// The cop is out of his car; he is at the window; he has said it all; he is in
    /// his car again.
    on_foot: bool,
    served: bool,
    talked: bool,
    back: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Turn {
    Stays,
    To(Phase),
    /// Two stars.
    Refused(&'static str),
    /// Nothing more of ours.
    Over(&'static str),
}

fn turn(s: &Seen) -> Turn {
    use Phase::*;
    if s.stars >= 2 && s.phase != Leaves {
        return Turn::Over("more stars: the game's own now");
    }
    if s.stars >= 2 {
        return Turn::Over("done");
    }
    if !s.in_car && !s.fights && s.phase != Leaves {
        // (Nobody gets out at that speed: a crash threw him out.)
        if s.was > OFF {
            return Turn::Over("a crash threw him out of the car");
        }
        if s.off_m > BY_CAR_M {
            return if s.phase == Asked { Turn::Over("he left the car before they came") } else { Turn::Refused("got out and ran") };
        }
        if s.told_in > BACK_IN_MS {
            return Turn::Refused("did not get back in");
        }
    }
    match s.phase {
        // (The star takes a moment to come.)
        Asked | Lights if s.stars == 0 && (s.phase == Lights || s.age > 4_000) => Turn::Over("the star is gone"),
        Asked if s.stuck => Turn::Over("the cop's car doesn't move"),
        Asked if s.stars > 0 && s.cop_m < LIGHTS_M && !s.waits => Turn::To(Lights),
        Asked if s.age > COMES_MS && s.speed < STOPPED && s.cop_m < WITH_HIM_M => Turn::To(Held),
        Asked if s.age > COMES_MS && s.speed < STOPPED => Turn::Over(CANT_COME),
        Asked if s.age > COMES_MS => Turn::Over("the cop never got near him"),
        // (However far back the cop is: he did stop.)
        Lights if s.speed < STOPPED => Turn::To(Held),
        // (He has his ten seconds, however fast he went by.)
        Lights if s.cop_m > LOST_M && s.lit > STOPS_MS => Turn::Refused("left them behind"),
        Lights if s.age > STOPS_MS + if s.speed < SLOW { SLOWS_MS } else { 0 } => Turn::Refused("did not stop"),
        Asked | Lights | Held | Walks | Talks | Desk if s.fights => Turn::Refused("attacked them"),
        Held | Walks | Talks | Desk if s.speed > OFF => Turn::Refused("drove off"),
        Held if s.parked || s.on_foot && s.age > 1_500 || s.age > PARKS_MS && s.cop_m < LIGHTS_M => Turn::To(Walks),
        Held if s.age > PARKS_FAR_MS => Turn::Over(CANT_COME),
        Walks if s.served => Turn::To(Talks),
        Walks if s.age > WALKS_MS => Turn::To(Desk),
        Talks if s.talked => Turn::To(Desk),
        Leaves if s.age > LEAVES_MS && s.back || s.age > BACK_MS => Turn::Over("done"),
        _ => Turn::Stays,
    }
}

struct Now {
    phase: Phase,
    since: u64,
    car: Entity,
    fine: u32,
    /// The incident the hold is on, if it is.
    hold: Option<i32>,
    /// The cop who comes for him, and his car; when he stood and that one parked.
    cop: Option<(Entity, Entity)>,
    sent: u64,
    /// The next line of the log about the two.
    tells_at: u64,
    /// A star that came back after the ticket was taken away once.
    again: bool,
    /// How often the cop was told to follow, since when he stands, and whether it
    /// is the game's chase task now.
    told: u8,
    stands: Option<u64>,
    chases: bool,
    /// The nearest he came, and when; since when he comes by the roads, and how
    /// often he was told to.
    nearest: (f32, u64),
    by_road: Option<u64>,
    roads: u8,
    /// He rolls up behind him as he slows down: to here.
    rolls: Option<Pos>,
    /// How often he was told to park.
    parks: u8,
    /// When he was last told where to go on foot, and since when he is at the
    /// window.
    walked: u64,
    /// That was to the window, no more out of the car.
    comes: bool,
    window: Option<u64>,
    /// He comes to the passenger's window; since when he walks to this one, and
    /// whether he changed his mind; he is past the corner of the car.
    right: Option<bool>,
    side_at: u64,
    changed: bool,
    round: bool,
    /// The talk: what he did, the next step, what was found on him and when, and
    /// what he paid.
    deed: ticket::Deed,
    step: usize,
    caught: Option<u64>,
    turned: Option<u64>,
    took: i64,
    ticked: u64,
    /// The nearest he came to the cop who waits for him to go by; none as he comes.
    waits: Option<f32>,
    lit: u64,
    was: f32,
    /// He is outside his car; when he was first and last told to get back in, and
    /// how often.
    out: bool,
    told_in: Option<u64>,
    yelled: u64,
    yells: u8,
    /// His light bar was put on since he drives, and how often again after that.
    bar: bool,
    bars: u32,
}

/// The one stop there is.
#[derive(Default)]
pub(super) struct Stop(Option<Now>);

impl Stop {
    /// (Then no police car joins but the one that stops him.)
    pub(super) fn on(&self) -> bool {
        self.0.is_some()
    }

    /// The car that comes for him.
    pub(super) fn car(&self) -> Option<Entity> {
        self.0.as_ref()?.cop.map(|c| c.1)
    }
}

/// The incident of his stars, as the hook last read it.
pub(super) static INCIDENT: AtomicI32 = AtomicI32::new(-1);

/// What the hook's thread does for a stop.
#[derive(Debug, Default)]
enum Desk {
    #[default]
    Idle,
    /// Only look for drugs.
    Looks,
    /// Look for drugs, then charge at most this.
    Asks { price: u32, tries: u8 },
    Pays { ticket: u64, price: u32, called_off: bool },
    /// Take the star away (once more).
    Clears,
    Drugs(&'static str),
    Paid(i64),
}

static DESK: Mutex<Desk> = Mutex::new(Desk::Idle);

fn desk_now() -> std::sync::MutexGuard<'static, Desk> {
    DESK.lock().unwrap_or_else(|e| e.into_inner())
}

/// He drove off while they wrote: a payment that is out is still taken in.
fn call_off() {
    let mut d = desk_now();
    *d = match std::mem::take(&mut *d) {
        Desk::Pays { ticket, price, .. } => Desk::Pays { ticket, price, called_off: true },
        _ => Desk::Idle,
    };
}

/// The drugs they find: in a bag, on him or in this car.
///
/// # Safety
/// As `hook`.
unsafe fn drugs(image: usize, me: Entity, inventory: u32) -> Option<&'static str> {
    // SAFETY: by contract, throughout.
    unsafe {
        let car = call(image + super::VEHICLE_USING, &[me[0], me[1], 0]);
        crate::goods::found(image, [car[0], car[1]], inventory, &super::OTHER_DRUGS)
    }
}

/// On the hook's thread, with the stars' own look.
///
/// # Safety
/// As `hook`.
pub(super) unsafe fn desk(image: usize, me: Entity, incident: i32) {
    INCIDENT.store(incident, Ordering::Relaxed);
    let Ok(mut d) = DESK.try_lock() else { return };
    // SAFETY: by contract, throughout.
    unsafe {
        let inventory = || call(image + super::super::bribes::INVENTORY_ID_FROM_PED, &me)[0] as u32;
        match &mut *d {
            Desk::Looks => *d = drugs(image, me, inventory()).map_or(Desk::Idle, Desk::Drugs),
            Desk::Asks { price, tries } => {
                let inventory = inventory();
                if *tries == 0 && let Some(what) = drugs(image, me, inventory) {
                    *d = Desk::Drugs(what);
                    return;
                }
                // (From BuckMe: "take the money from buck me with a notification", the
                // owner, 2027-01-02. Each of its accounts keeps a little.)
                let price = (i64::from(*price)).min(crate::pay::has(image, inventory) - 10).max(0) as u32;
                if price == 0 {
                    super::super::bribes::clear(image, me);
                    *d = Desk::Paid(0);
                    return;
                }
                match crate::pay::ask(image, inventory, price, crate::pay::What::Ticket) {
                    Ok(ticket) => *d = Desk::Pays { ticket, price, called_off: false },
                    Err(why) => {
                        *tries += 1;
                        if *tries > 60 {
                            tracing::warn!("police: no ticket: {why}");
                            super::super::bribes::clear(image, me);
                            *d = Desk::Paid(0);
                        }
                    }
                }
            }
            Desk::Pays { ticket, price, called_off } => {
                let Some(took) = crate::pay::taken(*ticket) else { return };
                tracing::info!("police: a ticket of {price}: {took} taken");
                *d = if *called_off {
                    Desk::Idle
                } else {
                    super::super::bribes::clear(image, me);
                    Desk::Paid(took.max(0))
                };
            }
            Desk::Clears => {
                super::super::bribes::clear(image, me);
                *d = Desk::Idle;
            }
            Desk::Idle | Desk::Drugs(_) | Desk::Paid(_) => {}
        }
    }
}

/// This cop, in this car of his, saw him do it, and the star was asked for.
///
/// # Safety
/// As `tick`.
#[allow(clippy::too_many_arguments)]
pub(super) unsafe fn begins(image: usize, me: Entity, l: &mut Look, cop: (Entity, Entity), car: Entity, him: Pos, why: Why, speed: f32, now: u64) {
    if cfg::int(K::POLICE_PULL_OVER) == 0 || l.stop.on() || [super::super::bribes::POLICE_IGNORE, DRIVE_TO, ESCORT, BLOCK_EVENTS, KEEP_TASK, MISSION_ENTITY, CLEAR_TASKS].iter().any(|&a| image + a == 0) {
        return;
    }
    // SAFETY: by contract.
    let limit = unsafe { road_limit(image, him) }.max(0.0) / super::MPH;
    let over = speed / super::MPH - limit;
    let fine = fine(why, over);
    // SAFETY: by contract; he is the one who saw him.
    let trooper = super::TROOPERS.contains(&unsafe { call(image + super::ENTITY_MODEL, &cop.0)[0] });
    let deed = ticket::Deed { why, speed: speed / super::MPH, limit, trooper, late: false, seed: (now as u32).wrapping_mul(2_654_435_761) >> 8 };
    call_off();
    tracing::info!("police: a stop: {why:?}, {over:.0} mph over, the ticket would be {fine}");
    let mut n = Now { phase: Phase::Asked, since: now, car, fine, hold: None, cop: None, sent: 0, tells_at: 0, again: false, told: 1, stands: None, chases: false, nearest: (f32::MAX, now), by_road: None, roads: 0, rolls: None, parks: 0, walked: 0, comes: false, window: None, right: None, side_at: 0, changed: false, round: false, deed, step: 0, caught: None, turned: None, took: 0, ticked: now, waits: Some(f32::MAX), lit: now, was: speed, out: false, told_in: None, yelled: 0, yells: 0, bar: false, bars: 0 };
    // SAFETY: by contract; all three were asked for just now.
    unsafe {
        takes(image, &mut n, cop.0, cop.1);
        let p = |e: Entity| unplace(&call(image + GET_COORDS, &[e[0], e[1], 1]));
        if gone_by(p(car), p(cop.1), f32::from_bits(call(image + super::HEADING, &car)[0] as u32)) {
            comes(image, &mut n, cop, me);
        } else {
            tracing::info!("police: the stop: the cop is ahead of him and lets him go by first");
        }
    }
    l.stop.0 = Some(n);
}

/// After him now, with lights and siren.
///
/// # Safety
/// As `tick`; both of them exist.
unsafe fn comes(image: usize, n: &mut Now, cop: (Entity, Entity), me: Entity) {
    n.waits = None;
    n.chases = image + super::CHASE != 0;
    // SAFETY: by contract.
    unsafe {
        sets_off(image, cop);
        if n.chases {
            goes_after(image, cop.0, me);
        } else {
            follows(image, cop, n.car);
        }
    }
}

/// He drives behind `him`, at his speed.
///
/// # Safety
/// As `tick`; all of them exist.
unsafe fn follows(image: usize, (ped, its): (Entity, Entity), him: Entity) {
    // SAFETY: by contract; the native's ten cells.
    unsafe { call(image + ESCORT, &[ped[0], ped[1], its[0], its[1], him[0], him[1], BEHIND, bits(FASTEST), HURRY, bits(FOLLOWS_M)]) };
}

/// The game's own chase, which doesn't ram him (so say its flags), and keeps behind
/// him. The escort crept after him at 15 mph while he did 40 to 80 (the owner's
/// log, 2027-01-02 00:33 UTC: "a cop just now moved really slow", "he didnt match
/// my speed"); with this task the patrols keep up.
///
/// # Safety
/// As `tick`; both exist.
unsafe fn goes_after(image: usize, ped: Entity, me: Entity) {
    // SAFETY: by contract.
    unsafe { call(image + super::CHASE, &[ped[0], ped[1], me[0], me[1], super::CHASE_FLAGS]) };
}

/// His light bar stays on till the stop is over. Put on as he sat parked with the
/// engine off it stayed dark ("cop just now didnt turn on his light bar", the
/// owner, 2027-01-02 03:16 UTC): so once more as he drives, off first as only going
/// on does it, and again whenever the game says it is off.
///
/// # Safety
/// As `tick`; the car exists.
unsafe fn light_bar(image: usize, n: &mut Now, its: Entity, drives: bool, speed: f32) {
    if [super::SIREN, super::SIREN_ON].iter().any(|&a| image + a == 0) {
        return;
    }
    // SAFETY: by contract.
    unsafe {
        let on = call(image + super::SIREN_ON, &its)[0] & 0xff != 0;
        let first = bar_again(n.bar, drives, speed);
        if on && !first || n.bars >= 20 {
            return;
        }
        // (No sound out of a car he has left.)
        if image + super::MUTED != 0 {
            call(image + super::MUTED, &[its[0], its[1], u64::from(!drives)]);
        }
        if on {
            call(image + super::SIREN, &[its[0], its[1], 0]);
        }
        call(image + super::SIREN, &[its[0], its[1], 1]);
        n.bar |= first;
        n.bars += 1;
        if n.bars <= 4 {
            tracing::info!("police: the stop: his light bar: {on} -> {}, at the wheel {drives}, {speed:.0} m/s", call(image + super::SIREN_ON, &its)[0] & 0xff != 0);
        }
    }
}

/// Whether it is put on anew: once, as he has set off.
fn bar_again(done: bool, drives: bool, speed: f32) -> bool {
    !done && drives && speed > 2.0
}

#[test]
fn the_bar_goes_on_once_he_drives() {
    assert!(bar_again(false, true, 5.0) && !bar_again(true, true, 5.0) && !bar_again(false, false, 5.0) && !bar_again(false, true, 0.0));
}

/// Out of the pose he sits there in, with the engine running.
///
/// # Safety
/// As `tick`; both exist.
unsafe fn sets_off(image: usize, (ped, its): (Entity, Entity)) {
    // SAFETY: by contract.
    unsafe {
        if image + SCENARIO_EXIT != 0 {
            call(image + SCENARIO_EXIT, &ped);
        }
        if image + super::ENGINE_ON != 0 {
            call(image + super::ENGINE_ON, &[its[0], its[1], 1, 1, 0]);
        }
        if image + super::SIREN != 0 {
            call(image + super::SIREN, &[its[0], its[1], 1]);
        }
    }
}

/// The game's cops leave him alone at his one star, no more are sent, and it
/// does not run out; or all of that as it was.
///
/// # Safety
/// As `tick`.
unsafe fn hold(image: usize, me: Entity, n: &mut Now, on: bool) {
    // SAFETY: by contract.
    unsafe {
        let of = |native: Addr, incident: i32, v: u64| {
            if image + native != 0 && incident >= 0 {
                call(image + native, &[u64::from(incident as u32), v]);
            }
        };
        if on {
            let incident = INCIDENT.load(Ordering::Relaxed);
            if n.hold != Some(incident) {
                n.hold = Some(incident);
                of(DISPATCH, incident, 0);
                of(EVADED, incident, 0);
            }
            call(image + super::super::bribes::POLICE_IGNORE, &[me[0], me[1], 1]);
        } else if let Some(incident) = n.hold.take() {
            // (The bribes' own hold is theirs.)
            if !super::super::bribes::left_alone() {
                call(image + super::super::bribes::POLICE_IGNORE, &[me[0], me[1], 0]);
            }
            // (Only if it is still the one: the game uses the numbers again.)
            if INCIDENT.load(Ordering::Relaxed) == incident {
                of(DISPATCH, incident, 1);
                of(EVADED, incident, 1);
            }
        }
    }
}

/// The one behind him is the game's own again: drives on, or goes after him.
///
/// # Safety
/// As `tick`.
unsafe fn lets_go(image: usize, n: &mut Now, drives_on: bool) {
    let Some((ped, car)) = n.cop.take() else { return };
    // SAFETY: by contract.
    unsafe {
        let there = |e: Entity| call(image + DOES_EXIST, &e)[0] & 0xff != 0;
        if there(car) && image + super::MUTED != 0 {
            call(image + super::MUTED, &[car[0], car[1], 0]);
        }
        if there(ped) {
            call(image + BLOCK_EVENTS, &[ped[0], ped[1], 0]);
            call(image + KEEP_TASK, &[ped[0], ped[1], 0]);
            call(image + CLEAR_TASKS, &[ped[0], ped[1], 1, 0]);
            if drives_on && there(car) && driver(image, car) == ped && image + super::DRIVE_WANDER != 0 {
                if image + super::SIREN != 0 {
                    call(image + super::SIREN, &[car[0], car[1], 0]);
                }
                call(image + super::DRIVE_WANDER, &[ped[0], ped[1], car[0], car[1], bits(super::CRUISE), super::STYLE, 1]);
            }
        }
        for e in [ped, car] {
            let mut h = e;
            if there(e) && image + super::LET_GO != 0 {
                call(image + super::LET_GO, &[h.as_mut_ptr() as u64]);
            }
        }
    }
}

/// He is somebody else now (a load), or it is off: nothing of it stays.
///
/// # Safety
/// As `tick`.
pub(super) unsafe fn ends(image: usize, me: Entity, l: &mut Look, why: &str) {
    let Some(mut n) = l.stop.0.take() else { return };
    tracing::info!("police: the stop is over: {why}");
    call_off();
    // SAFETY: by contract.
    unsafe {
        hold(image, me, &mut n, false);
        lets_go(image, &mut n, false);
    }
}

/// At each of the police's looks (700 ms).
///
/// # Safety
/// As `maker_tick`; `car` is the one he sits in, or none.
#[allow(clippy::too_many_arguments)]
pub(super) unsafe fn tick(image: usize, me: Entity, car: Entity, him: Pos, stars: i32, off: bool, l: &mut Look, now: u64) {
    let Some(mut n) = l.stop.0.take() else { return };
    // SAFETY: by contract, throughout.
    unsafe {
        let yes = |native: Addr, cells: &[u64]| image + native != 0 && call(image + native, cells)[0] & 0xff != 0;
        let down = yes(DEAD_OR_DYING, &[me[0], me[1], 1]) || yes(super::BEING_ARRESTED, &[me[0], me[1], 1]) || yes(super::PED_BEING_ARRESTED, &me);
        if off || down || super::super::bribes::left_alone() {
            l.stop.0 = Some(n);
            ends(image, me, l, if down { "he is down" } else { "a mission, a boat or a bribe" });
            return;
        }
        let gap = now.saturating_sub(n.ticked);
        if gap > PAUSED_MS {
            n.since += gap;
            n.lit += gap;
            n.sent += if n.sent != 0 { gap } else { 0 };
            n.stands = None;
            n.nearest = (f32::MAX, now);
            n.by_road = n.by_road.map(|t| t + gap);
        }
        n.ticked = now;
        let in_car = car == n.car;
        let speed = if in_car { f32::from_bits(call(image + super::ENTITY_SPEED, &car)[0] as u32) } else { 0.0 };
        let of = |e: Entity| unplace(&call(image + GET_COORDS, &[e[0], e[1], 1]));
        let near = n.cop.filter(|c| yes(DOES_EXIST, &c.1)).map(|(ped, car)| (dist(of(car), him), ped, car));
        let its = near.map_or(f32::MAX, |c| f32::from_bits(call(image + super::ENTITY_SPEED, &c.2)[0] as u32));
        let cop_down = n.cop.is_some_and(|(ped, _)| !yes(DOES_EXIST, &ped) || yes(DEAD_OR_DYING, &[ped[0], ped[1], 1]));
        let turned = f32::from_bits(call(image + super::HEADING, &n.car)[0] as u32);
        let spot = behind(of(n.car), turned, PARKS_M);
        let in_place = near.is_some_and(|c| dist(of(c.2), spot) < IN_PLACE_M || stands_well(of(n.car), of(c.2), turned));
        let sits = n.cop.map(|(ped, _)| { let c = call(image + super::VEHICLE_USING, &[ped[0], ped[1], 0]); [c[0], c[1]] });
        let cop_m = near.map_or(f32::MAX, |c| c.0);
        if n.phase == Phase::Lights && cop_m > WITH_HIM_M && gap <= PAUSED_MS {
            n.since += gap;
        }
        if let (Some(least), Some(cop)) = (n.waits, n.cop.filter(|_| !cop_down && near.is_some())) {
            n.waits = Some(least.min(cop_m));
            if gone_by(of(n.car), of(cop.1), turned) || speed < CREEPS || cop_m > least + TURNED_OFF_M {
                tracing::info!("police: the stop: the cop sets off after him, {cop_m:.0} m, he does {speed:.0} m/s");
                comes(image, &mut n, cop, me);
            }
        }
        let was = std::mem::replace(&mut n.was, speed);
        // (The talk and the walk to the window wait for him.)
        if n.out && matches!(n.phase, Phase::Walks | Phase::Talks) && gap <= PAUSED_MS {
            n.since += gap;
            n.side_at += gap;
        }
        n.told_in = n.told_in.map(|t| if gap > PAUSED_MS { t + gap } else { t });
        let off_m = if in_car { 0.0 } else if car != [0; 2] { f32::MAX } else { dist(him, of(n.car)) };
        let seen = Seen {
            waits: n.waits.is_some(),
            lit: now.saturating_sub(n.lit),
            was,
            off_m,
            told_in: n.told_in.map_or(0, |t| now.saturating_sub(t)),
            phase: n.phase,
            age: now.saturating_sub(n.since),
            stars,
            in_car,
            speed,
            cop_m,
            fights: cop_down || yes(IS_SHOOTING, &me),
            parked: n.sent != 0 && now > n.sent + 1_500 && its < 0.5 && in_place,
            stuck: n.told >= TOLD_MOST && n.stands.is_some_and(|t| now > t + STANDS_MS),
            on_foot: sits == Some([0; 2]),
            served: n.window.is_some(),
            talked: seen_talk(&n, now),
            back: n.cop.is_none_or(|c| sits == Some(c.1)),
        };
        match turn(&seen) {
            Turn::Stays => {}
            Turn::To(phase) => {
                tracing::info!("police: the stop: {:?} -> {phase:?} after {} ms, {speed:.1} m/s, a police car {:.0} m away", n.phase, seen.age, seen.cop_m);
                if phase == Phase::Lights {
                    n.lit = now;
                }
                if phase == Phase::Held {
                    n.deed.late = seen.age > LATE_MS;
                }
                (n.phase, n.since, n.walked, n.step) = (phase, now, 0, 0);
                if phase == Phase::Desk {
                    *desk_now() = Desk::Asks { price: n.fine, tries: 0 };
                }
            }
            Turn::Refused(what) => {
                tracing::info!("police: the stop: he {what}: two stars");
                l.stop.0 = Some(n);
                two_stars(image, me, him, l, now);
                return;
            }
            Turn::Over(why) => {
                let done = n.phase == Phase::Leaves;
                if done {
                    hold(image, me, &mut n, false);
                    lets_go(image, &mut n, true);
                    l.wanted_at = now + REST_MS;
                    tracing::info!("police: the stop is over: {stars} stars");
                } else {
                    l.stop.0 = Some(n);
                    ends(image, me, l, why);
                    if why == CANT_COME {
                        // (He stopped, as he was told: the star goes.)
                        l.wanted_at = now + REST_MS;
                        *desk_now() = Desk::Clears;
                    }
                }
                return;
            }
        }
        let was_out = std::mem::replace(&mut n.out, !in_car && !matches!(n.phase, Phase::Asked | Phase::Lights | Phase::Leaves));
        if let Some((ped, _)) = n.cop.filter(|_| !cop_down) {
            if n.out && n.caught.is_none() && (n.told_in.is_none() || now > n.yelled + YELLS_MS) && (seen.on_foot || cop_m < YELLS_M && its < 3.0) {
                n.told_in = n.told_in.or(Some(now));
                n.yelled = now;
                ticket::yells(image, ped, n.yells, n.deed.seed);
                n.yells = n.yells.saturating_add(1);
            }
            // (Not out of his writing: he would drop the notebook.)
            if n.out && seen.on_foot && n.phase == Phase::Walks && image + TURN_TO != 0 {
                let q = place(him);
                call(image + TURN_TO, &[ped[0], ped[1], q[0], q[1], 1_500]);
                n.comes = false;
            }
            if was_out && in_car && n.told_in.take().is_some() {
                n.yells = 0;
                tracing::info!("police: the stop: he is in his car again");
            }
        }
        if n.caught.is_some_and(|t| now > t + ticket::CAUGHT_MS) {
            tracing::info!("police: the stop: drugs: two stars");
            l.stop.0 = Some(n);
            two_stars(image, me, him, l, now);
            return;
        }
        if n.phase == Phase::Desk {
            let d = std::mem::take(&mut *desk_now());
            match d {
                Desk::Drugs(what) => {
                    tracing::info!("police: the stop: drugs, {what}: two stars");
                    l.stop.0 = Some(n);
                    two_stars(image, me, him, l, now);
                    return;
                }
                Desk::Paid(took) => {
                    tracing::info!("police: the stop: a ticket of ${took}");
                    ticket::told(image, &n.deed, took);
                    (n.phase, n.since, n.walked, n.step, n.took) = (Phase::Leaves, now, 0, 0, took);
                    l.wanted_at = now + REST_MS;
                }
                other => *desk_now() = other,
            }
        }
        if n.phase == Phase::Leaves && stars == 1 && !n.again && now > n.since + 1_000 {
            n.again = true;
            *desk_now() = Desk::Clears;
            tracing::info!("police: the star came back after the ticket: taken away once more");
        }
        // (From the star on: the others don't chase him, and nobody on foot pulls
        // him out of the car.)
        if n.phase == Phase::Leaves && now > n.since + LEAVES_MS {
            // (He walks back; the police are as always again.)
            hold(image, me, &mut n, false);
        } else if stars > 0 || matches!(n.phase, Phase::Held | Phase::Walks | Phase::Talks | Phase::Desk | Phase::Leaves) {
            hold(image, me, &mut n, true);
        }
        if let Some(cop) = n.cop.filter(|_| !cop_down && (!n.out || sits != Some([0; 2])) && matches!(n.phase, Phase::Walks | Phase::Leaves)) {
            walks(image, &mut n, cop, him, sits.unwrap_or([0; 2]), of(cop.0), turned, now);
        }
        if matches!(n.phase, Phase::Asked | Phase::Lights) && now >= n.tells_at {
            n.tells_at = now + 3_000;
            let way = near.map(|c| { let (a, b) = (of(c.2), of(n.car)); let [x, y] = beside(a, b, turned); [x, y, a[2] - b[2]] });
            tracing::info!("police: the stop: {:?}, he does {speed:.0} m/s, the cop {its:.0} m/s, {:.0} m away (right, ahead, up {way:.0?})", n.phase, seen.cop_m);
        }
        if n.waits.is_none() && !cop_down && n.phase != Phase::Leaves && let Some((_, ped, its_car)) = near {
            light_bar(image, &mut n, its_car, driver(image, its_car) == ped, its);
        }
        // He stands though he was told to follow: once more, the other way.
        if n.waits.is_none() && matches!(n.phase, Phase::Asked | Phase::Lights) && let Some((far, ped, its_car)) = near {
            n.stands = if its < STOPPED && far > 2.0 * FOLLOWS_M { n.stands.or(Some(now)) } else { None };
            if n.told < TOLD_MOST && n.stands.is_some_and(|t| now > t + STANDS_MS) {
                n.told += 1;
                n.stands = Some(now);
                let sits = driver(image, its_car) == ped;
                // (Only where he can't see it.)
                if !sits && far > 50.0 && image + super::INTO_VEHICLE != 0 {
                    call(image + super::INTO_VEHICLE, &[ped[0], ped[1], its_car[0], its_car[1], u64::from(u32::MAX)]);
                }
                sets_off(image, (ped, its_car));
                n.chases = n.told % 2 == 1 && image + super::CHASE != 0;
                (n.by_road, n.nearest) = (None, (far, now));
                call(image + CLEAR_TASKS, &[ped[0], ped[1], 1, 0]);
                if n.chases {
                    goes_after(image, ped, me);
                } else {
                    follows(image, (ped, its_car), n.car);
                }
                tracing::info!("police: the stop: the cop stands {far:.0} m away, at the wheel {sits}: told again, {}", if n.chases { "the game's chase" } else { "follow" });
            }
            if far < n.nearest.0 - NEARER_M {
                n.nearest = (far, now);
            }
            if n.phase == Phase::Asked && no_nearer(far, speed, now.saturating_sub(n.nearest.1), n.by_road.map(|t| now.saturating_sub(t))) && driver(image, its_car) == ped {
                (n.by_road, n.nearest, n.chases, n.stands) = (Some(now), (far, now), false, None);
                n.roads = n.roads.saturating_add(1);
                let q = place(behind(of(n.car), turned, ROLLS_UP_M));
                // (Past red lights and round the others, and if that is no good as all drive.)
                let style = if n.roads % 2 == 1 { HURRY } else { super::STYLE };
                tracing::info!("police: the stop: he stands and the cop comes no nearer, {far:.0} m: by the roads, {} times now", n.roads);
                call(image + CLEAR_TASKS, &[ped[0], ped[1], 1, 0]);
                call(image + DRIVE_TO, &[ped[0], ped[1], its_car[0], its_car[1], q[0], q[1], bits(BY_ROAD), 0, 0, style, bits(3.0), bits(-1.0)]);
            } else if n.by_road.is_some() && speed > GOES_ON {
                // (He drives on.)
                n.by_road = None;
                n.chases = image + super::CHASE != 0;
                if n.chases {
                    goes_after(image, ped, me);
                } else {
                    follows(image, (ped, its_car), n.car);
                }
            }
            if n.rolls.is_some() && speed > GOES_ON {
                n.rolls = None;
                n.chases = image + super::CHASE != 0;
                if n.chases {
                    goes_after(image, ped, me);
                } else {
                    follows(image, (ped, its_car), n.car);
                }
            } else if (n.rolls.is_some() || speed < SLOWS) && n.phase == Phase::Lights && far < ROLLS_FROM_M && driver(image, its_car) == ped
                && (n.rolls.is_some() || comes_behind(ROLLS_UP_M, of(n.car), of(its_car), turned, f32::from_bits(call(image + super::HEADING, &its_car)[0] as u32)))
            {
                let to = behind(of(n.car), turned, ROLLS_UP_M);
                if n.rolls.is_none_or(|was| dist(was, to) > 4.0) {
                    if n.rolls.is_none() {
                        tracing::info!("police: the stop: he slows down: the cop rolls up behind him, {far:.0} m, {its:.0} m/s");
                    }
                    (n.rolls, n.chases) = (Some(to), false);
                    let q = place(to);
                    call(image + DRIVE_TO, &[ped[0], ped[1], its_car[0], its_car[1], q[0], q[1], bits(rolls_at(speed, dist(of(its_car), to))), 0, 0, super::STYLE, bits(3.0), bits(-1.0)]);
                }
            }
            // (Farther back the faster they go.)
            if n.chases && image + CHASE_GAP != 0 {
                call(image + CHASE_GAP, &[ped[0], ped[1], bits((FOLLOWS_M + 0.4 * speed).min(25.0))]);
            }
        }
        // He parks behind him, and is told again where that went wrong.
        if n.phase == Phase::Held && n.parks < PARKS_MOST && (n.sent == 0 || now > n.sent + 2_500 && its < 0.5 && !in_place)
            && let Some((far, ped, its_car)) = near && driver(image, its_car) == ped
        {
            (n.sent, n.parks) = (now, n.parks + 1);
            let q = place(spot);
            // (From far off by the road; the last bit as a car is put in its place.)
            let parks = far < LIGHTS_M && n.parks != 3 && image + PARK != 0
                && !comes_behind(5.0, of(n.car), of(its_car), turned, f32::from_bits(call(image + super::HEADING, &its_car)[0] as u32));
            tracing::info!("police: the stop: the cop is {far:.0} m away as he stands, {:.0} m from his place behind him: {}", dist(of(its_car), spot), if parks { "parks" } else { "drives there" });
            if parks {
                call(image + PARK, &[ped[0], ped[1], its_car[0], its_car[1], q[0], q[1], bits(turned), NOSE_IN, bits(20.0), 1]);
            } else {
                call(image + DRIVE_TO, &[ped[0], ped[1], its_car[0], its_car[1], q[0], q[1], bits(if far > LIGHTS_M { 18.0 } else { 8.0 }), 0, 0, super::STYLE, bits(3.0), bits(-1.0)]);
            }
        }
    }
    l.stop.0 = Some(n);
}

/// He has said it all, and found nothing.
fn seen_talk(n: &Now, now: u64) -> bool {
    n.phase == Phase::Talks && n.caught.is_none() && (n.turned.is_some_and(|t| now > t + ticket::TURNED_MS) || now > n.since + ticket::TALKS_MS)
}

/// To his window and back to his own car, a step at a time.
///
/// # Safety
/// As `tick`; the cop lives.
#[allow(clippy::too_many_arguments)]
unsafe fn walks(image: usize, n: &mut Now, (ped, its): (Entity, Entity), him: Pos, sits: Entity, at: Pos, turned: f32, now: u64) {
    if [LEAVE_CAR, ENTER_CAR, GO_STRAIGHT].iter().any(|&a| image + a == 0) {
        return;
    }
    // SAFETY: by contract.
    unsafe {
        if n.phase == Phase::Leaves {
            if sits == [0; 2] && now >= n.since + if n.window.is_some() { ticket::GIVES_MS } else { 700 } && (n.walked == 0 || now > n.walked + 15_000) {
                n.walked = now;
                call(image + ENTER_CAR, &[ped[0], ped[1], its[0], its[1], 20_000, u64::from(u32::MAX), bits(1.0), 1]);
                tracing::info!("police: the stop: the cop goes back to his car");
            }
            return;
        }
        if sits != [0; 2] {
            if n.walked == 0 || now > n.walked + 5_000 {
                n.walked = now;
                call(image + LEAVE_CAR, &[ped[0], ped[1], sits[0], sits[1], 0, 0, 0, 0, 0]);
                tracing::info!("police: the stop: the cop gets out");
            }
            return;
        }
        let car = unplace(&call(image + GET_COORDS, &[n.car[0], n.car[1], 1]));
        let door = if image + BY_THE_DOOR == 0 { car } else { unplace(&call(image + BY_THE_DOOR, &[ped[0], ped[1], n.car[0], n.car[1], u64::from(u32::MAX)])) };
        let left = by_window(door, car, turned);
        // "what if cop doesnt have space to come to my window if player pulls to
        // close to a wall on the left" (the owner, 2027-01-02): the other one.
        let right = match n.right {
            Some(r) => r,
            None => {
                let [x, y] = beside(left, car, turned);
                let (l, r) = (has_room(image, car, turned, x, y), has_room(image, car, turned, -x, y));
                tracing::info!("police: the stop: room at his window {l}, at the passenger's {r}");
                (n.right, n.side_at) = (Some(!l && r), now);
                !l && r
            }
        };
        if n.window.is_none() && !n.changed && now > n.side_at + OTHER_SIDE_MS {
            (n.right, n.side_at, n.changed, n.comes, n.round) = (Some(!right), now, true, false, false);
            tracing::info!("police: the stop: he can't get to that window: the other side");
            return;
        }
        let [x, y] = beside(left, car, turned);
        let window = if right { from_beside([-x, y], car, turned) } else { left };
        // (Round the back of the car to the far side, not through it.)
        let corner = from_beside([x.abs().max(1.6) * if right { 1.0 } else { -1.0 }, -4.5], car, turned);
        if (right || n.changed) && !n.round {
            if (corner[0] - at[0]).hypot(corner[1] - at[1]) < 1.5 || beside(at, car, turned)[1] > -4.0 && (beside(at, car, turned)[0] > 0.9) == right && beside(at, car, turned)[0].abs() > 0.9 {
                (n.round, n.comes) = (true, false);
            } else {
                if !n.comes || now > n.walked + 3_500 {
                    (n.walked, n.comes) = (now, true);
                    let q = place([corner[0], corner[1], at[2]]);
                    call(image + GO_STRAIGHT, &[ped[0], ped[1], q[0], q[1], u64::from(1.0f32.to_bits()) | 20_000 << 32, 1, bits(40_000.0), 0, 0, 0, 0, 0]);
                    tracing::info!("police: the stop: the cop walks round the back of the car");
                }
                return;
            }
        }
        let far = (window[0] - at[0]).hypot(window[1] - at[1]);
        if far < AT_WINDOW_M {
            if n.window.is_none() {
                n.window = Some(now);
                let q = place(him);
                if image + TURN_TO != 0 {
                    call(image + TURN_TO, &[ped[0], ped[1], q[0], q[1], 4_000]);
                }
                tracing::info!("police: the stop: the cop is at the window");
            }
        } else if n.window.is_none() && (!n.comes || now > n.walked + 3_500) {
            (n.walked, n.comes) = (now, true);
            let q = place([window[0], window[1], at[2]]);
            call(image + GO_STRAIGHT, &[ped[0], ped[1], q[0], q[1], u64::from(1.0f32.to_bits()) | 20_000 << 32, 1, bits(40_000.0), 0, 0, 0, 0, 0]);
            tracing::info!("police: the stop: the cop walks to the window, {far:.1} m");
        }
    }
}

/// Where `p` is by the car: metres to its right, metres ahead.
fn beside(p: Pos, car: Pos, heading: f32) -> [f32; 2] {
    let (s, c) = heading.sin_cos();
    let d = [p[0] - car[0], p[1] - car[1]];
    [d[0] * c + d[1] * s, d[1] * c - d[0] * s]
}

fn from_beside([x, y]: [f32; 2], car: Pos, heading: f32) -> Pos {
    let (s, c) = heading.sin_cos();
    [car[0] + x * c - y * s, car[1] + x * s + y * c, car[2]]
}

/// Whether one can stand `x` to the right of the car and get there from behind:
/// no wall, fence or other car in the way.
///
/// # Safety
/// As `tick`.
unsafe fn has_room(image: usize, car: Pos, heading: f32, x: f32, y: f32) -> bool {
    /// (The map and things; with other cars too.)
    const SOLID: u64 = 17;
    const ALL: u64 = 19;
    let x = x.abs().max(1.4).copysign(x);
    let p = |x: f32, y: f32| { let p = from_beside([x, y], car, heading); [p[0], p[1], p[2] + 0.5] };
    // SAFETY: by contract.
    unsafe { ray(image, p(0.0, y), p(x + 0.35f32.copysign(x), y), SOLID).is_none() && ray(image, p(x, y - 3.0), p(x, y + 0.5), ALL).is_none() }
}

/// The game's own place by the driver's door, if it is one; else left of the car.
fn by_window(door: Pos, car: Pos, heading: f32) -> Pos {
    if (0.5..3.5).contains(&(door[0] - car[0]).hypot(door[1] - car[1])) {
        return door;
    }
    let (s, c) = heading.sin_cos();
    [car[0] - c * 1.5, car[1] - s * 1.5, car[2]]
}

/// This one is ours till it is over.
///
/// # Safety
/// As `tick`.
unsafe fn takes(image: usize, n: &mut Now, ped: Entity, car: Entity) {
    n.cop = Some((ped, car));
    // SAFETY: by contract.
    unsafe {
        for e in [ped, car] {
            call(image + MISSION_ENTITY, &[e[0], e[1], 1, 1]);
        }
        call(image + BLOCK_EVENTS, &[ped[0], ped[1], 1]);
        call(image + KEEP_TASK, &[ped[0], ped[1], 1]);
    }
}

/// So far behind a car that looks that way (radians: taken for degrees till
/// dev401, and the cop stopped somewhere else, "offset of me intead of directly
/// behind", the owner, 2027-01-02).
fn behind(at: Pos, heading: f32, far: f32) -> Pos {
    let (s, c) = heading.sin_cos();
    [at[0] + s * far, at[1] - c * far, at[2]]
}

/// Whether the cop is behind him and goes the same way. Else the chase brings him
/// round first ("this last stop was perfect", "he even made a u turn", the owner,
/// 2027-01-02, on dev404): the drive task could take him round the block.
fn comes_behind(least: f32, him: Pos, cop: Pos, heading: f32, its: f32) -> bool {
    let (s, c) = heading.sin_cos();
    (cop[0] - him[0]) * s - (cop[1] - him[1]) * c > least && (heading - its).cos() > 0.8
}

/// Whether he has gone by the cop: that one is behind him now.
fn gone_by(him: Pos, cop: Pos, heading: f32) -> bool {
    let (s, c) = heading.sin_cos();
    (cop[0] - him[0]) * s - (cop[1] - him[1]) * c > PASSED_M
}

/// He waits for a cop who gets no nearer: that one is sent by the roads, or once
/// more if that didn't bring him nearer either.
fn no_nearer(far: f32, speed: f32, no_nearer_ms: u64, by_road_ms: Option<u64>) -> bool {
    far > LIGHTS_M && speed < SLOWS && no_nearer_ms > NO_NEARER_MS && by_road_ms.is_none_or(|t| t > BY_ROAD_MS && no_nearer_ms > BY_ROAD_MS)
}

/// How fast the cop rolls up: his speed, and more the farther he has to go.
fn rolls_at(speed: f32, to_go: f32) -> f32 {
    (speed + 0.3 * to_go).clamp(5.0, 22.0)
}

/// Whether a car at `cop` stands behind him well enough to be left there.
fn stands_well(him: Pos, cop: Pos, heading: f32) -> bool {
    let (s, c) = heading.sin_cos();
    let v = [cop[0] - him[0], cop[1] - him[1]];
    (6.0..17.0).contains(&(v[0] * s - v[1] * c)) && (v[0] * c + v[1] * s).abs() < 2.6
}

/// # Safety
/// As `tick`.
unsafe fn two_stars(image: usize, me: Entity, him: Pos, l: &mut Look, now: u64) {
    let car = l.stop.0.as_ref().map_or([0; 2], |n| n.car);
    let cop = l.stop.0.as_ref().and_then(|n| n.cop).map(|c| c.0);
    // SAFETY: by contract.
    unsafe {
        // (He ran from a trooper: his partners come, as in any chase of theirs.)
        if !l.found && cop.is_some_and(|c| call(image + DOES_EXIST, &c)[0] & 0xff != 0 && super::TROOPERS.contains(&call(image + super::ENTITY_MODEL, &c)[0])) {
            l.found = true;
            l.seed = l.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            l.backup = super::partners(cfg::int(K::LHP_BACKUP), l.seed);
            l.backup_at = now + super::BACKUP_FIRST_MS;
            tracing::info!("police: he ran from a trooper: {} more are on their way", l.backup);
        }
        ends(image, me, l, "two stars");
        if call(image + DOES_EXIST, &car)[0] & 0xff != 0 {
            super::accuse(image, me, car, him, 2);
        } else {
            super::wanted_unseen(image, me, 2);
        }
    }
    l.asked = Some((now, 2));
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: Seen = Seen { phase: Phase::Asked, age: 1_000, stars: 1, in_car: true, speed: 30.0, cop_m: f32::MAX, waits: false, lit: 1_000, was: 1.0, off_m: 0.0, told_in: 0, fights: false, parked: false, stuck: false, on_foot: false, served: false, talked: false, back: false };

    #[test]
    fn he_stops_and_gets_a_ticket() {
        assert_eq!(turn(&Seen { stars: 0, cop_m: 20.0, ..S }), Turn::Stays);
        assert_eq!(turn(&Seen { cop_m: 30.0, ..S }), Turn::To(Phase::Lights));
        let lights = Seen { phase: Phase::Lights, cop_m: 30.0, ..S };
        assert_eq!(turn(&lights), Turn::Stays);
        assert_eq!(turn(&Seen { speed: 0.3, ..lights }), Turn::To(Phase::Held));
        let held = Seen { phase: Phase::Held, speed: 0.0, age: 7_000, ..lights };
        assert_eq!(turn(&held), Turn::Stays);
        assert_eq!(turn(&Seen { parked: true, ..held }), Turn::To(Phase::Walks));
        // (It never gets there: he does not wait for ever.)
        assert_eq!(turn(&Seen { age: PARKS_MS + 1, ..held }), Turn::To(Phase::Walks));
        let walks = Seen { phase: Phase::Walks, on_foot: true, ..held };
        assert_eq!(turn(&walks), Turn::Stays);
        assert_eq!(turn(&Seen { served: true, ..walks }), Turn::To(Phase::Talks));
        let talks = Seen { phase: Phase::Talks, served: true, age: 9_000, ..walks };
        assert_eq!(turn(&talks), Turn::Stays);
        assert_eq!(turn(&Seen { talked: true, ..talks }), Turn::To(Phase::Desk));
        assert!(matches!(turn(&Seen { speed: 9.0, ..talks }), Turn::Refused(_)));
        assert_eq!(turn(&Seen { age: WALKS_MS + 1, ..walks }), Turn::To(Phase::Desk));
        // The star being gone by then is no reason to stop.
        assert_eq!(turn(&Seen { phase: Phase::Desk, stars: 0, ..held }), Turn::Stays);
        // He may go; the cop walks back to his car first.
        let leaves = Seen { phase: Phase::Leaves, stars: 0, speed: 20.0, ..held };
        assert_eq!(turn(&leaves), Turn::Stays);
        assert_eq!(turn(&Seen { back: true, ..leaves }), Turn::Over("done"));
        assert_eq!(turn(&Seen { age: BACK_MS + 1, ..leaves }), Turn::Over("done"));
        assert_eq!(turn(&Seen { stars: 2, ..leaves }), Turn::Over("done"));
    }

    #[test]
    fn two_stars_for_running() {
        let lights = Seen { phase: Phase::Lights, cop_m: 30.0, ..S };
        assert!(matches!(turn(&Seen { age: STOPS_MS + 1, ..lights }), Turn::Refused(_)));
        // (10 s. Slowing down he has a little longer.)
        assert_eq!(turn(&Seen { age: STOPS_MS + 1, speed: 4.0, ..lights }), Turn::Stays);
        // (He stopped, and the cop is still far back; or he is gone.)
        assert_eq!(turn(&Seen { speed: 0.5, cop_m: 103.0, ..lights }), Turn::To(Phase::Held));
        // (By 113 mph he is soon far off: he has his ten seconds all the same.)
        assert_eq!(turn(&Seen { cop_m: 200.0, lit: 4_000, ..lights }), Turn::Stays);
        assert!(matches!(turn(&Seen { cop_m: 200.0, lit: STOPS_MS + 1, ..lights }), Turn::Refused(_)));
        // (Out of the car and beside it he is told to get back in; he runs, or does
        // not listen: two stars.)
        let out = Seen { in_car: false, speed: 0.0, off_m: 3.0, ..lights };
        assert_eq!(turn(&out), Turn::To(Phase::Held));
        assert_eq!(turn(&Seen { phase: Phase::Asked, cop_m: 200.0, ..out }), Turn::Stays);
        assert!(matches!(turn(&Seen { off_m: 20.0, ..out }), Turn::Refused(_)));
        assert!(matches!(turn(&Seen { in_car: false, was: 47.0, ..lights }), Turn::Over(_)));
        let held = Seen { phase: Phase::Held, speed: 0.0, ..lights };
        for phase in [Phase::Held, Phase::Walks, Phase::Talks, Phase::Desk] {
            assert_eq!(turn(&Seen { phase, ..out }), Turn::Stays);
        }
        for s in [Seen { speed: 9.0, ..held }, Seen { in_car: false, off_m: 20.0, ..held }, Seen { in_car: false, off_m: 2.0, told_in: BACK_IN_MS + 1, ..held }, Seen { fights: true, ..held }] {
            assert!(matches!(turn(&s), Turn::Refused(_)));
            assert!(matches!(turn(&Seen { phase: Phase::Desk, ..s }), Turn::Refused(_)));
            assert!(matches!(turn(&Seen { phase: Phase::Walks, ..s }), Turn::Refused(_)));
        }
    }

    #[test]
    fn a_second_crime_is_the_games_own() {
        for phase in [Phase::Asked, Phase::Lights, Phase::Held, Phase::Desk] {
            assert!(matches!(turn(&Seen { phase, stars: 2, ..S }), Turn::Over(_)));
        }
        assert!(matches!(turn(&Seen { age: COMES_MS + 1, ..S }), Turn::Over(_)));
        assert!(matches!(turn(&Seen { stuck: true, ..S }), Turn::Over(_)));
        assert_eq!(turn(&Seen { age: COMES_MS + 1, speed: 0.0, cop_m: 50.0, ..S }), Turn::To(Phase::Held));
        assert_eq!(turn(&Seen { age: COMES_MS + 1, speed: 0.0, cop_m: 80.0, ..S }), Turn::Over(CANT_COME));
    }

    #[test]
    fn a_cop_who_gets_no_nearer_comes_by_the_roads() {
        assert!(no_nearer(75.0, 0.0, 4_500, None) && !no_nearer(75.0, 0.0, 3_000, None));
        // (He drives, or the cop is there.)
        assert!(!no_nearer(75.0, 20.0, 9_000, None) && !no_nearer(30.0, 0.0, 9_000, None));
        assert!(!no_nearer(75.0, 0.0, 9_000, Some(9_000)) && !no_nearer(75.0, 0.0, 2_000, Some(20_000)) && no_nearer(75.0, 0.0, 13_000, Some(13_000)));
        // And if he never comes, no walk of 80 m to the window.
        let held = Seen { phase: Phase::Held, speed: 0.0, cop_m: 76.0, age: PARKS_MS + 1, ..S };
        assert_eq!((turn(&held), turn(&Seen { age: PARKS_FAR_MS + 1, ..held })), (Turn::Stays, Turn::Over(CANT_COME)));
    }

    #[test]
    fn tickets_by_how_fast() {
        assert_eq!([0.0, 15.0, 40.0, 65.0, 200.0].map(|v| fine(Why::Speeding, v)), [250, 250, 650, 1_000, 1_000]);
        assert_eq!((fine(Why::RedLight, 90.0), fine(Why::WrongWay, 0.0)), (250, 500));
    }

    #[test]
    fn he_stands_left_of_the_car() {
        // (Looking north the driver's door is west.)
        assert!((by_window([0.0; 3], [10.0, 5.0, 1.0], 0.0)[0] - 8.5).abs() < 0.01);
        assert_eq!(by_window([9.0, 5.2, 1.0], [10.0, 5.0, 1.0], 0.0), [9.0, 5.2, 1.0]);
    }

    #[test]
    fn the_other_window_is_across_the_car() {
        for h in [0.0, 0.7, 2.5, -1.9] {
            let car = [100.0, -50.0, 3.0];
            let p = from_beside([-1.5, 0.4], car, h);
            let b = beside(p, car, h);
            assert!((b[0] + 1.5).abs() < 0.01 && (b[1] - 0.4).abs() < 0.01);
        }
        // (Looking north the right is east; behind is south, as `behind` has it.)
        assert!(from_beside([1.5, 0.0], [0.0; 3], 0.0)[0] > 1.4);
        let (a, b) = (from_beside([0.0, -9.0], [0.0; 3], 1.1), behind([0.0; 3], 1.1, 9.0));
        assert!((a[0] - b[0]).hypot(a[1] - b[1]) < 0.01);
    }

    #[test]
    fn he_turns_round_in_the_chase_first() {
        let him = [0.0; 3];
        assert!(comes_behind(ROLLS_UP_M, him, [3.0, -40.0, 0.0], 0.0, 0.1));
        assert!(!comes_behind(ROLLS_UP_M, him, [3.0, -40.0, 0.0], 0.0, 3.1) && comes_behind(5.0, him, [3.0, -15.0, 0.0], 0.0, 0.0) && !comes_behind(5.0, him, [-3.0, 40.0, 0.0], 0.0, 0.0));
    }

    #[test]
    fn he_lets_him_go_by_first() {
        assert_eq!(turn(&Seen { cop_m: 20.0, waits: true, ..S }), Turn::Stays);
        let him = [0.0; 3];
        // (He looks north.)
        assert!(!gone_by(him, [3.0, 55.0, 0.0], 0.0) && !gone_by(him, [3.0, 0.0, 0.0], 0.0) && gone_by(him, [-4.0, -12.0, 0.0], 0.0));
    }

    #[test]
    fn he_is_not_sent_back_for_a_metre() {
        let him = [0.0; 3];
        // (He looks north: behind is south.)
        assert!(stands_well(him, [1.5, -12.0, 0.0], 0.0) && stands_well(him, [0.0, -7.0, 0.0], 0.0));
        for beside in [[-3.5, -8.0, 0.0], [-3.0, 0.0, 0.0], [0.0, 10.0, 0.0], [0.0, -25.0, 0.0]] {
            assert!(!stands_well(him, beside, 0.0));
        }
        // (West: behind is east.)
        assert!(stands_well(him, [12.0, 1.0, 0.0], std::f32::consts::FRAC_PI_2));
        assert_eq!([rolls_at(0.0, 3.0), rolls_at(5.0, 40.0), rolls_at(10.0, 90.0)], [5.0, 17.0, 22.0]);
    }

    #[test]
    fn it_parks_behind_him() {
        let n = behind([0.0, 0.0, 5.0], 0.0, PARKS_M);
        assert!(n[0].abs() < 0.01 && (n[1] + PARKS_M).abs() < 0.01 && n[2] == 5.0);
        // (90 degrees is west.)
        assert!((behind([0.0; 3], std::f32::consts::FRAC_PI_2, PARKS_M)[0] - PARKS_M).abs() < 0.01);
    }
}
