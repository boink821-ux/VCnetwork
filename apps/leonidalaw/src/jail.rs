//! Busted, or dead while wanted: he wakes up in the holding cell of the Hamlet police station in a
//! prisoner's clothes, and walks out in front of the station in his own once he
//! paid his bond ("when player gets busted he gets teleported
//! to hamlet jail with a inmate jumpsuit he then presses y at the bars to pay
//! bond which is a lot of money", "he then gets out infront of the jail", the
//! owner, 2027-01-02).
//!
//! The bond takes the place of the fine, and is paid on VC Network's phone ("add
//! the option to bond out of jail on grifer and grifts", "the prompt now becomes
//! pick the lock", the owner, 2027-01-02): [`bond_due`], [`pay_bond`]. "If a player
//! doesnt have vc network its only pick lock or wait have a timer": [`sits`]. The game's own arrest runs to its end
//! first: our black screen lies over the end of it, and only then is he moved.
//! "Give the door the lock minigame and you can try to break out" (the owner,
//! 2027-01-02): lock.rs, celldoor.rs, and [`Step::Opens`] to [`Step::Runs`] here.
//! All of it on the maker's script thread (the fade and the prompt belong to the
//! thread they were asked on).

use crate::bench::Bench;
use crate::celldoor::{self, Door};
use crate::lock::{self, Outcome};
use crate::modaddr::Addr;
use crate::pay;
use crate::shop::call;
use crate::shopconfig::{self as cfg, K};
use crate::shophud::{self as prompt, Prompt};
use larp_hle::overlay::speedo::clock;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use crate::shoprooms::{FREEZE_ENTITY_POSITION, alley, bribes, dist, place, police, ray, unplace};
use std::sync::{Mutex, MutexGuard};

#[path = "../../larp/src/shoplook.rs"]
mod look;

type Entity = [u64; 2];

/// Where he may wake up (x, y, z of the floor), the better one first. Both are
/// out of the story mission "Protective Custody" (billionaireprecinctassault),
/// which has Jason in these cells: where another prisoner sits, and where the
/// deputy comes with the keys. The owner stood at the bars of the first
/// (-2683.89, -3518.43, looking west, 2027-01-02). The walls and the floor are
/// looked at once he is there ([`look_round`]), and without them he isn't kept.
const CELLS: [[f32; 3]; 2] = [[-2685.3, -3518.8, 9.42], [-2685.6, -3524.0, 9.42]];
/// Where the bars are (x), by where the owner stood before them: no farther east.
const BARS_X: f32 = -2684.4;
/// The bars are to the east, where the mission's people come from.
const TO_BARS: f32 = 270.0;
/// Where he comes out: the owner stood there, looking west (2027-01-02).
const OUT: [f32; 4] = [-2642.59, -3512.32, 7.88, 90.8];

/// What the game's own "Prisoner (1)" for Jason is made of.
const PRISONER: [u32; 5] = [0x0222_a857, 0x32d0_6f51, 0x6d97_86f6, 0xc298_4e81, 0xde72_c037];

const REQUEST_COLLISION: Addr = Addr(0x446_9e80);
const SET_ENTITY_COORDS: Addr = Addr(0x3c1_3760);
const SET_ENTITY_HEADING: Addr = Addr(0x3c1_3b80);
const GET_INTERIOR: Addr = Addr(0x3e8_5e00);
const FADE_OUT: Addr = Addr(0x3cd_38f0);
const FADE_REVOKE: Addr = Addr(0x3cd_6350);
const IS_FADED_OUT: Addr = Addr(0x3cd_4910);
const SWITCHING: Addr = Addr(0x445_fe00);
/// _GET_KIT_TYPE (piece): 1 to 11 for a garment, 0 for what is no clothing.
const KIT_TYPE: Addr = Addr(0x3e8_63f0);
/// PLAYER_IS_BEING_ARRESTED and the ped's are police.rs's; these are what moves him.
const NEEDED: [Addr; 8] = [REQUEST_COLLISION, SET_ENTITY_COORDS, SET_ENTITY_HEADING, GET_INTERIOR, FADE_OUT, FADE_REVOKE, IS_FADED_OUT, SWITCHING];
/// VI_DISABLE_PED_WEAPONS (ped 2, 0, kinds that stay: none) and its opposite: as
/// the game's own scripts take the guns of him. They stay his all the while, so
/// none of them, nor a round, can be lost to a save or a crash in the cell.
const WEAPONS_OFF: Addr = Addr(0x4a8_0b10);
const WEAPONS_ON: Addr = Addr(0x4a8_1440);
/// SET_CURRENT_PED_WEAPON (ped 2, weapon, five ints), _GET_PED_CURRENT_HELD_WEAPON.
const SET_WEAPON: Addr = Addr(0x4a8_eca0);
const HELD_WEAPON: Addr = Addr(0x4a8_5c40);
const UNARMED: u32 = crate::shop::joaat(b"weapon_unarmed");
const FADE_KEY: u32 = crate::shop::joaat(b"leonidalaw_jail");

/// By the stars ("if wasted during stars you spawn in jail", "apply high bond
/// depend on stars", the owner, 2027-01-02).
const BOND: [u32; 6] = [0, 10_000, 25_000, 50_000, 100_000, 200_000];

fn bond(stars: i32, percent: i64) -> u32 {
    (i64::from(BOND[stars.clamp(0, 5) as usize]) * percent / 100).clamp(0, 10_000_000) as u32
}

/// On his feet for so long with the screen black: the game's arrest is over.
/// (Only if the game never says itself that it is over, [`ENDED`].)
const SETTLED_MS: u64 = 12_000;
/// The game's times of the last arrest and the last death that were over: its
/// script writes one as he can move again.
const ENDED: [Addr; 2] = [Addr(0x9e2_4f20), Addr(0x9e2_4f24)];
/// Never black that long after an arrest: he got away, or the game did something
/// else with him.
const NO_ARREST_MS: u64 = 60_000;
/// Our own black screen never lies longer than this.
const BLACK_MOST_MS: u64 = 40_000;
/// This far from the cell (m) he is out of it some other way.
const AWAY_M: f32 = 15.0;
/// With the money and no wish to pay, so many times as long.
const STUBBORN: u64 = 4;
/// However often he broke out, no longer than this.
const SENTENCE_MOST_MS: u64 = 3_600_000;
/// He is told once more how to pay, so long after the first time.
const AGAIN_MS: u64 = 30_000;

/// What he owes, for the phone.
static DUE: AtomicI64 = AtomicI64::new(0);
static PAYS: AtomicBool = AtomicBool::new(false);

/// The bond while he sits there; 0 when he doesn't; -1 while it is being paid.
pub(crate) fn bond_due() -> i64 {
    DUE.load(Ordering::Acquire)
}

/// Pressed on the phone: taken up at the next look.
pub(crate) fn pay_bond() {
    PAYS.store(true, Ordering::Release);
}

fn due(step: Option<Step>, price: u32, paying: bool) -> i64 {
    match step {
        Some(Step::In { .. }) if paying => -1,
        Some(Step::In { .. }) => price.into(),
        _ => 0,
    }
}
/// Broken out: noticed this far from the cell (m) or after so long, with so many
/// stars; his own clothes again this far off once the stars are gone.
const NOTICED_M: f32 = 9.0;
const NOTICED_MS: u64 = 25_000;
const RUNAWAY: u64 = 2;
const CLEAR_M: f32 = 60.0;
/// Less open than this the cell's door is shut; asked so often, and waited for so
/// long behind the black screen. (Busted again a minute after he broke out he found
/// it open still, and walked out: the owner's log, 2027-01-02 05:01 UTC.)
const SHUT: f32 = 0.04;
const SHUT_EVERY_MS: u64 = 700;
const SHUT_MOST_MS: u64 = 7_000;
/// So far past the bars (m) he is out of it.
const PAST_BARS_M: f32 = 0.9;
/// A door that doesn't take its lock is asked again after this.
const LOCK_AGAIN_MS: u64 = 10_000;
/// No look for so long: the game was paused, and that time is none in the cell.
const PAUSED_MS: u64 = 3_000;
/// His own clothes, for a game that was saved while he wore the prisoner's.
const CLOTHES: &str = "LeonidaLaw.clothes";
/// The cell's door is among those this near to the bars (m).
const DOOR_M: f32 = 2.6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    /// The game's arrest still runs.
    Caught { black: Option<u64>, up: Option<u64> },
    /// He was put in the cell, behind the black screen.
    Arrives { at: u64 },
    /// The cell was found and he was put in it, still behind the black screen.
    Wakes { at: u64 },
    In { since: u64 },
    /// The lock is open, and the door goes.
    Opens { at: u64 },
    /// The door can't be had: the screen goes black, and he is put before the bars.
    Slips { at: u64 },
    Slipped { at: u64 },
    /// He is out without leave; `noticed`: since when they know.
    Runs { since: u64, noticed: Option<u64> },
    /// The screen goes black for the way out.
    Leaves { at: u64 },
    /// He was put outside, behind it.
    Outside { at: u64 },
}

struct Jail {
    generation: u64,
    step: Option<(Step, i32, u64)>,
    /// Whether the last arrest ended in the cell (police.rs asks for its fine).
    ended_in: Option<bool>,
    /// The stars of this arrest, and of those before it that he ran from.
    arrests: Vec<i32>,
    /// His own clothes, to have back.
    own: Vec<look::Pair>,
    prompt: Option<Prompt>,
    /// The bond being paid: its payment, how much, and since when.
    payment: Option<(u64, u32, u64)>,
    /// He is held still for the lock.
    picking: bool,
    /// How long he sits, fixed as he wakes up there (ms).
    waits: u64,
    faded: bool,
    looked: bool,
    cleared: u64,
    /// The game's two times as he was caught.
    ended: [u32; 2],
    /// Where he sits, and the bars.
    cell: [f32; 3],
    bars: [f32; 3],
    /// The door the lock is on, if that is one of the game's.
    door: Option<Door>,
    /// When it was last told to shut, and to lock.
    shuts: u64,
    locks: Option<u64>,
    /// The last look.
    ticked: u64,
    bench: Bench,
    /// He was told twice how to pay.
    again: bool,
    /// The guard has his pick.
    no_pick: bool,
    /// His guns are off.
    unarmed: bool,
}

static JAIL: Mutex<Jail> = Mutex::new(Jail::new(0, None));

impl Jail {
    const fn new(generation: u64, ended_in: Option<bool>) -> Jail {
        Jail { generation, step: None, ended_in, arrests: Vec::new(), own: Vec::new(), prompt: None, payment: None, picking: false, waits: 0, faded: false, looked: false, cleared: 0, ended: [0; 2], cell: CELLS[0], bars: CELLS[0], door: None, shuts: 0, locks: None, ticked: 0, bench: Bench::new(), again: false, no_pick: false, unarmed: false }
    }
}

fn jail() -> MutexGuard<'static, Jail> {
    JAIL.lock().unwrap_or_else(|e| e.into_inner())
}

fn on() -> bool {
    cfg::int(K::JAIL) != 0
}

/// He was arrested, or died, with these stars.
pub(crate) fn caught(image: usize, stars: i32, now: u64) {
    let mut j = jail();
    j.ended_in = None;
    if !on() {
        j.ended_in = Some(false);
        return;
    }
    if matches!(j.step, None | Some((Step::Runs { .. }, ..))) {
        let runs = j.step.is_some();
        counts(&mut j.arrests, runs, stars);
        if runs {
            tracing::info!("jail: caught on the run: it adds up, the stars of each time {:?}", j.arrests);
        }
        j.ended = ended(image);
        j.step = Some((Step::Caught { black: None, up: None }, stars, now));
    }
}

/// Caught on the run from the cell, the old bond and the old time stay and the new
/// ones come on top ("yes old bond sticks", "it adds up", "as well as time", the
/// owner, 2027-01-02). Once he got away, or was let out, it starts anew.
fn counts(before: &mut Vec<i32>, runs: bool, stars: i32) {
    if !runs {
        before.clear();
    }
    before.push(stars);
}

/// The bond for all of `arrests`.
fn bonds(arrests: &[i32], percent: i64) -> u32 {
    arrests.iter().map(|&s| bond(s, percent)).fold(0, u32::saturating_add).min(10_000_000)
}

/// The time for all of them; only one arrest's own may be longer than the most.
fn sentence(affords: bool, arrests: &[i32], seconds: i64) -> u64 {
    let each = |s: &i32| sits(affords, *s, seconds);
    arrests.iter().map(each).sum::<u64>().min(SENTENCE_MOST_MS.max(arrests.iter().map(each).max().unwrap_or(0)))
}

#[test]
fn it_adds_up_on_the_run() {
    let mut a = vec![5];
    counts(&mut a, false, 4);
    assert_eq!((bonds(&a, 100), sentence(false, &a, 180)), (100_000, 360_000));
    counts(&mut a, true, 2);
    assert_eq!((bonds(&a, 100), sentence(false, &a, 180), sentence(true, &a, 180)), (125_000, 600_000, 2_400_000));
    // Nobody sits for ever.
    a.extend([5; 40]);
    assert_eq!((sentence(false, &a, 180), sentence(false, &[1], 7_200), bonds(&[], 100)), (SENTENCE_MOST_MS, 7_200_000, 0));
    counts(&mut a, false, 1);
    assert_eq!(bonds(&a, 100), 10_000);
}

/// Whether the arrest ended in the cell; None while that isn't known yet.
pub(crate) fn took_him() -> Option<bool> {
    jail().ended_in
}

/// What to do about an arrest, by what is seen now.
#[derive(Debug, PartialEq, Eq)]
enum Next {
    Wait(Step),
    /// Our black screen over the game's own.
    Cover(Step),
    Move,
    Never,
}

/// `down`: dead or being arrested; `over`: the game says that was the end of it.
fn arrest(step: Step, since: u64, now: u64, black: bool, down: bool, over: bool, switching: bool) -> Next {
    let Step::Caught { black: was, up } = step else { return Next::Never };
    let stands = !down && !switching;
    let Some(b) = was else {
        return if black || over && stands {
            Next::Cover(Step::Caught { black: Some(now), up: None })
        } else if now > since + NO_ARREST_MS {
            Next::Never
        } else {
            Next::Wait(step)
        };
    };
    if now > b + BLACK_MOST_MS {
        return Next::Never;
    }
    let up = if stands { up.or(Some(now)) } else { None };
    if up.is_some_and(|u| now >= u + if over { 600 } else { SETTLED_MS }) { Next::Move } else { Next::Wait(Step::Caught { black: Some(b), up }) }
}

/// The two times now.
fn ended(image: usize) -> [u32; 2] {
    ENDED.map(|a| if image + a == 0 { 0 } else { crate::shopnames::read_u32(image + a).unwrap_or(0) })
}

/// What he wears in the cell: all of him that is no clothing, and the prisoner's
/// clothes; with the piece that must not be lost. None if it can't be told.
fn prisoner(own: &[look::Pair], kinds: &[u32]) -> Option<(Vec<look::Pair>, u32)> {
    let body: Vec<look::Pair> = own.iter().zip(kinds).filter(|(p, k)| p[0] != 0 && !(1..=11).contains(*k)).map(|(p, _)| *p).collect();
    let first = body.first()?[0];
    (body.len() < own.len()).then(|| (body.iter().copied().chain(PRISONER.map(|p| [p, 0])).collect(), first))
}

/// A black screen of somebody's own, and the end of it.
///
/// # Safety
/// On the maker's script thread, both.
pub(crate) unsafe fn darken(image: usize, key: u32, ms: u64) {
    // SAFETY: by contract; asked as VC Network's sleep asks.
    unsafe { call(image + FADE_OUT, &[u64::from(key), ms, 0, 0, 0, 0, 0, 0, 0]) };
}

/// # Safety
/// As [`darken`].
pub(crate) unsafe fn lighten(image: usize, key: u32, ms: u64) {
    // SAFETY: by contract.
    unsafe { call(image + FADE_REVOKE, &[u64::from(key), ms, 0]) };
}

/// # Safety
/// As [`darken`].
pub(crate) unsafe fn darkened(image: usize) -> bool {
    // SAFETY: by contract.
    unsafe { call(image + IS_FADED_OUT, &[])[0] & 0xff != 0 }
}

/// # Safety
/// On the maker's script thread; `me` exists.
unsafe fn black(image: usize, j: &mut Jail, ms: u64) {
    if !j.faded {
        j.faded = true;
        // SAFETY: by contract; asked as VC Network's sleep asks.
        unsafe { call(image + FADE_OUT, &[u64::from(FADE_KEY), ms, 0, 0, 0, 0, 0, 0, 0]) };
    }
}

/// # Safety
/// As [`black`].
unsafe fn bright(image: usize, j: &mut Jail) {
    if std::mem::take(&mut j.faded) {
        // SAFETY: by contract.
        unsafe { call(image + FADE_REVOKE, &[u64::from(FADE_KEY), 800, 0]) };
    }
}

/// # Safety
/// As [`black`].
unsafe fn put(image: usize, me: Entity, to: [f32; 4]) {
    let p = place([to[0], to[1], to[2]]);
    // SAFETY: by contract; as VC Network puts him into a home.
    unsafe {
        call(image + REQUEST_COLLISION, &p);
        call(image + SET_ENTITY_COORDS, &[me[0], me[1], p[0], p[1], 0, 0, 0, 0, 0]);
        call(image + SET_ENTITY_HEADING, &[me[0], me[1], u64::from(to[3].to_radians().to_bits())]);
        // (Held till the floor is there.)
        call(image + FREEZE_ENTITY_POSITION, &[me[0], me[1], 1]);
    }
}

/// How far it is to the walls all round (m), none where there is none near:
/// whether somebody can stand there, shut in.
fn a_cell(walls: &[Option<f32>; 8]) -> bool {
    walls.iter().flatten().all(|&d| d > 0.4) && walls.iter().flatten().count() >= 4
}

/// The first of [`CELLS`] that is one, on its floor, and a place at its bars.
///
/// # Safety
/// As [`black`].
unsafe fn look_round(image: usize) -> Option<[[f32; 3]; 2]> {
    /// So far at most he needn't go for the prompt: it hangs nearer then.
    const REACH_M: f32 = 2.2;
    for [x, y, z] in CELLS {
        // SAFETY: by contract; rays against the map.
        unsafe {
            let Some((_, down)) = ray(image, [x, y, z + 1.0], [x, y, z - 1.0], 1) else { continue };
            let eye = [x, y, down[2] + 1.0];
            let walls: [Option<f32>; 8] = std::array::from_fn(|i| {
                let a = (i as f32 * 45.0).to_radians();
                ray(image, eye, [x + 6.0 * a.sin(), y + 6.0 * a.cos(), eye[2]], 1).map(|h| h.0)
            });
            let yes = a_cell(&walls);
            tracing::info!("jail: at ({x:.1} {y:.1}), floor {:.2}: walls from the north round by the east {walls:.1?}: {}", down[2], if yes { "a cell" } else { "none" });
            if yes {
                // (In the middle between the bars and the wall behind him.)
                let bars = walls[2].map_or(BARS_X, |d| (x + d).min(BARS_X + 0.3));
                let x = walls[6].map_or(x, |d| bars - ((bars - (x - d)) / 2.0).clamp(0.6, REACH_M));
                return Some([[x, y, down[2]], [bars - 0.1, y, down[2] + 1.15]]);
            }
        }
    }
    None
}

/// # Safety
/// As [`black`].
unsafe fn dress(image: usize, me: Entity, j: &mut Jail) {
    if image + KIT_TYPE == 0 {
        j.own.clear();
        return;
    }
    // SAFETY: by contract, throughout.
    unsafe {
        let Some(own) = look::pairs_of(image, me) else {
            j.own.clear();
            return;
        };
        if !j.own.is_empty() && prisoners(&own) {
            // (Caught again before he changed.)
            return;
        }
        j.own.clear();
        let kinds: Vec<u32> = own.iter().map(|p| call(image + KIT_TYPE, &[u64::from(p[0])])[0] as u32).collect();
        tracing::info!("jail: he wears {own:08x?}, of the kinds {kinds:?}");
        let Some((want, head)) = prisoner(&own, &kinds) else { return };
        if look::dress(image, me, &want, head) {
            keep(&own);
            j.own = own;
        } else {
            tracing::warn!("jail: no prisoner's clothes on him");
        }
    }
}

/// Whether these are the prisoner's clothes.
fn prisoners(on: &[look::Pair]) -> bool {
    on.iter().any(|p| PRISONER.contains(&p[0]))
}

/// # Safety
/// As [`black`].
unsafe fn undress(image: usize, me: Entity, j: &mut Jail) {
    let own = std::mem::take(&mut j.own);
    // SAFETY: by contract.
    if unsafe { look::pairs_of(image, me) }.is_some_and(|on| !prisoners(&on)) {
        // (He found something else to wear.)
        return;
    }
    // SAFETY: by contract.
    if let Some(first) = own.iter().find(|p| p[0] != 0 && !PRISONER.contains(&p[0])) && !unsafe { look::dress(image, me, &own, first[0]) } {
        tracing::warn!("jail: his own clothes didn't go back on");
    }
}

/// About ten times a second. `down`: being arrested still.
///
/// # Safety
/// On the maker's script thread, inside a native call, with a save running;
/// `me` is the player's ped.
pub(crate) unsafe fn maker_tick(image: usize, me: Entity, now: u64) {
    let mut guard = jail();
    let j = &mut *guard;
    let generation = crate::modsave::generation();
    // SAFETY: by contract, throughout.
    unsafe {
        if j.generation != generation {
            // (Loaded meanwhile: the game dressed and placed him anew.)
            prompt::gone(image, &mut j.prompt);
            j.bench.leave(image, me, false);
            bright(image, j);
            lock::stop(image);
            unlock(image, j);
            DUE.store(0, Ordering::Release);
            rearm(image, me, j);
            *j = Jail::new(generation, Some(false));
        }
        if !crate::modsave::ready() || NEEDED.iter().any(|&a| image + a == 0) {
            return;
        }
        let gap = now.saturating_sub(std::mem::replace(&mut j.ticked, now));
        if gap > PAUSED_MS && gap < now {
            j.step = j.step.map(|(s, stars, since)| (s.later(gap), stars, since + gap));
            j.payment = j.payment.map(|(p, price, t)| (p, price, t + gap));
        }
        let at = unplace(&call(image + alley::GET_COORDS, &[me[0], me[1], 1]));
        // (Not in a story mission: it has him in these cells, in these clothes.)
        if !std::mem::replace(&mut j.looked, true) && !crate::shoprooms::cops::in_mission() {
            let locked_up = CELLS.iter().any(|c| dist(at, [c[0], c[1], c[2] + 1.0]) < 1.5);
            if j.step.is_none() && let Some(own) = kept().filter(|_| look::pairs_of(image, me).is_some_and(|on| prisoners(&on))) {
                j.own = own;
                if !locked_up {
                    tracing::info!("jail: this save was made on the run from the cell");
                    j.step = Some((Step::Runs { since: now, noticed: Some(now) }, 0, now));
                }
            }
            if locked_up && j.step.is_none() && cfg::int(K::JAIL) != 0 {
                // A save made in the cell: he isn't left behind its bars.
                tracing::info!("jail: this save was made in the cell: out");
                j.step = Some((Step::Leaves { at: now }, 0, now));
                black(image, j, 500);
            }
        }
        let Some((step, stars, since)) = j.step else { return };
        let faded = call(image + IS_FADED_OUT, &[])[0] & 0xff != 0;
        let next = match step {
            Step::Caught { .. } => {
                let dead = call(image + alley::DEAD_OR_DYING, &[me[0], me[1], 1])[0] & 0xff != 0;
                let switching = call(image + SWITCHING, &[])[0] & 0xff != 0;
                match arrest(step, since, now, faded, dead || police::arrested(image, me), ended(image) != j.ended, switching) {
                    Next::Wait(s) => Some(s),
                    Next::Cover(s) => {
                        black(image, j, if faded { 0 } else { 300 });
                        Some(s)
                    }
                    Next::Never => {
                        tracing::info!("jail: it didn't end in a cell");
                        bright(image, j);
                        // (Caught on the run from it, he still wears its clothes.)
                        undress(image, me, j);
                        j.ended_in = Some(false);
                        None
                    }
                    Next::Move => {
                        tracing::info!("jail: the game is done with him (said so: {}): from ({:.1} {:.1} {:.1}) to the cell, {stars} stars, bond ${}", ended(image) != j.ended, at[0], at[1], at[2], bonds(&j.arrests, cfg::int(K::BOND_PERCENT)));
                        call(image + alley::CLEAR_TASKS, &[me[0], me[1], 1, 0]);
                        put(image, me, [CELLS[0][0], CELLS[0][1], CELLS[0][2], TO_BARS]);
                        Some(Step::Arrives { at: now })
                    }
                }
            }
            Step::Arrives { at: asked } => {
                let there = call(image + GET_INTERIOR, &me)[0] as u32 != 0;
                let found = if there && now >= asked + 1_500 { look_round(image) } else { None };
                match found {
                    None if now < asked + 9_000 => Some(step),
                    None => {
                        tracing::warn!("jail: no cell there (inside {there}): out again, and the fine");
                        j.ended_in = Some(false);
                        Some(Step::Leaves { at: now })
                    }
                    Some([cell, bars]) => {
                        j.ended_in = Some(true);
                        (j.cell, j.bars) = (cell, bars);
                        (j.no_pick, j.again) = (false, false);
                        PAYS.store(false, Ordering::Release);
                        j.payment = None;
                        j.bench.find(image, cell[2]);
                        let doors = celldoor::near(image, bars, 8.0);
                        for d in &doors {
                            tracing::info!("jail: a door of the game's: {d:x?}, {:?}", d.stands());
                        }
                        j.door = doors.into_iter().find(|d| (d.at[0] - bars[0]).abs() < 1.0 && (d.at[1] - bars[1]).abs() < DOOR_M);
                        shut(image, j, now);
                        put(image, me, [cell[0], cell[1], cell[2], TO_BARS]);
                        dress(image, me, j);
                        disarm(image, me, j);
                        Some(Step::Wakes { at: now })
                    }
                }
            }
            Step::Wakes { at: put } => {
                let is_shut = shut(image, j, now);
                if now < put + 1_500 || !is_shut && now < put + SHUT_MOST_MS {
                    Some(step)
                } else {
                    if !is_shut {
                        tracing::warn!("jail: the cell's door doesn't shut: {:?}", j.door.map(|d| d.stands()));
                    }
                    call(image + FREEZE_ENTITY_POSITION, &[me[0], me[1], 0]);
                    bright(image, j);
                    let price = bonds(&j.arrests, cfg::int(K::BOND_PERCENT));
                    let affords = afford(image, me, price);
                    j.waits = sentence(affords && price > 0, &j.arrests, cfg::int(K::JAIL_SECONDS));
                    let text = greets(crate::link::there(), affords, price, j.waits, j.arrests.len() > 1);
                    police::line(image, &text, 7_000);
                    tracing::info!("jail: in the cell at {:.2?}, its bars at {:.2?}", j.cell, j.bars);
                    Some(Step::In { since: now })
                }
            }
            Step::In { since } => {
                inside(image, me, j, since, now, at)
            }
            Step::Opens { at: asked } => {
                let open = j.door.and_then(|d| d.stands()).map_or(0.0, |s| s.open);
                if open >= 0.6 {
                    tracing::info!("jail: the cell's door is open ({open:.2})");
                    call(image + FREEZE_ENTITY_POSITION, &[me[0], me[1], 0]);
                    Some(Step::Runs { since: now, noticed: None })
                } else if j.door.is_some() && now < asked + 2_500 {
                    Some(step)
                } else {
                    tracing::info!("jail: no door that opens ({open:.2}): he is put before the bars");
                    black(image, j, 300);
                    Some(Step::Slips { at: now })
                }
            }
            Step::Slips { at: asked } => {
                if !faded && now < asked + 2_000 || now < asked + 400 {
                    Some(step)
                } else {
                    // (Where the owner stood at the bars, from the other side.)
                    put(image, me, [j.bars[0] + 0.9, j.bars[1], j.cell[2], 180.0]);
                    Some(Step::Slipped { at: now })
                }
            }
            Step::Slipped { at: put } => {
                if now < put + 700 {
                    Some(step)
                } else {
                    call(image + FREEZE_ENTITY_POSITION, &[me[0], me[1], 0]);
                    bright(image, j);
                    Some(Step::Runs { since: now, noticed: None })
                }
            }
            Step::Runs { since, noticed } => {
                let away = dist(at, [j.cell[0], j.cell[1], j.cell[2] + 1.0]);
                let wanted = call(image + bribes::GET_WANTED, &me)[0] as i32;
                let dead = call(image + alley::DEAD_OR_DYING, &[me[0], me[1], 1])[0] & 0xff != 0;
                match noticed {
                    None if dead => {
                        // (Nobody knew he was out: the hospital, as ever.)
                        undress(image, me, j);
                        None
                    }
                    None if away < NOTICED_M && now < since + NOTICED_MS => Some(step),
                    None => {
                        if wanted < RUNAWAY as i32 {
                            call(image + bribes::SET_WANTED, &[me[0], me[1], RUNAWAY]);
                        }
                        police::line(image, "He's out of his cell! Lock the place down!", 4_000);
                        tracing::info!("jail: they noticed, {away:.0} m from the cell, {wanted} stars before");
                        Some(Step::Runs { since, noticed: Some(now) })
                    }
                    Some(t) if now >= t + 10_000 && wanted == 0 && away > CLEAR_M => {
                        tracing::info!("jail: he got away");
                        undress(image, me, j);
                        None
                    }
                    Some(_) => Some(step),
                }
            }
            Step::Leaves { at: asked } => {
                if !faded && now < asked + 2_500 || now < asked + 600 {
                    Some(step)
                } else {
                    j.bench.leave(image, me, true);
                    unlock(image, j);
                    put(image, me, OUT);
                    undress(image, me, j);
                    Some(Step::Outside { at: now })
                }
            }
            Step::Outside { at: put } => {
                // (The ground, once it is there: a metre off is a fall or a leg in it.)
                let floor = ray(image, [OUT[0], OUT[1], OUT[2] + 2.0], [OUT[0], OUT[1], OUT[2] - 4.0], 1).map(|h| h.1[2]);
                if now < put + 2_500 || floor.is_none() && now < put + 8_000 {
                    Some(step)
                } else {
                    if let Some(z) = floor {
                        self::put(image, me, [OUT[0], OUT[1], z, OUT[3]]);
                    }
                    tracing::info!("jail: the ground outside is at {floor:?}");
                    call(image + FREEZE_ENTITY_POSITION, &[me[0], me[1], 0]);
                    bright(image, j);
                    tracing::info!("jail: out in front of the station");
                    None
                }
            }
        };
        let since = if matches!(step, Step::Caught { .. }) { since } else { now };
        j.step = next.map(|s| (s, stars, since));
        DUE.store(due(next, bonds(&j.arrests, cfg::int(K::BOND_PERCENT)), j.payment.is_some()), Ordering::Release);
        if j.unarmed {
            let indoors = || call(image + GET_INTERIOR, &me)[0] as u32 != 0;
            if !kept_from_him(j.step.map(|s| s.0), indoors) {
                rearm(image, me, j);
            } else if ![0, UNARMED].contains(&(call(image + HELD_WEAPON, &me)[0] as u32)) {
                disarm(image, me, j);
            }
        }
    }
}

/// # Safety
/// As [`black`].
unsafe fn afford(image: usize, me: Entity, price: u32) -> bool {
    if !crate::link::there() {
        return false;
    }
    // SAFETY: by contract.
    unsafe {
        let inventory = call(image + bribes::INVENTORY_ID_FROM_PED, &me)[0] as u32;
        pay::has(image, inventory).max(pay::bank()) >= i64::from(price)
    }
}

/// "the jail didnt check for guns i pulled out my gun and shot" (the owner,
/// 2027-01-02).
///
/// # Safety
/// As [`black`].
unsafe fn disarm(image: usize, me: Entity, j: &mut Jail) {
    if [WEAPONS_OFF, WEAPONS_ON, SET_WEAPON, HELD_WEAPON].iter().any(|&a| image + a == 0) {
        return;
    }
    // SAFETY: by contract; as the game's scripts call them.
    unsafe {
        let held = call(image + HELD_WEAPON, &me)[0] as u32;
        call(image + SET_WEAPON, &[me[0], me[1], u64::from(UNARMED), 1, 0, 0, 0, 4]);
        call(image + WEAPONS_OFF, &[me[0], me[1], 0, 0]);
        if !std::mem::replace(&mut j.unarmed, true) {
            tracing::info!("jail: his guns are off (held {held:08x})");
        }
    }
}

/// # Safety
/// As [`black`].
unsafe fn rearm(image: usize, me: Entity, j: &mut Jail) {
    if std::mem::take(&mut j.unarmed) {
        // SAFETY: by contract.
        unsafe { call(image + WEAPONS_ON, &[me[0], me[1], 0]) };
        tracing::info!("jail: he has his guns again");
    }
}

/// Broken out, he has them back once he is out of the station.
fn kept_from_him(step: Option<Step>, indoors: impl FnOnce() -> bool) -> bool {
    match step {
        None | Some(Step::Caught { .. } | Step::Arrives { .. }) => false,
        Some(Step::Runs { .. }) => indoors(),
        Some(_) => true,
    }
}

#[test]
fn no_guns_till_he_is_out() {
    let runs = Step::Runs { since: 0, noticed: None };
    assert!(kept_from_him(Some(Step::In { since: 0 }), || false) && kept_from_him(Some(runs), || true));
    assert!(!kept_from_him(Some(runs), || false) && !kept_from_him(None, || true) && !kept_from_him(Some(Step::Arrives { at: 0 }), || true));
}

/// The cell's door goes shut, and is locked then. True: it is, or there is none.
///
/// # Safety
/// As [`black`].
unsafe fn shut(image: usize, j: &mut Jail, now: u64) -> bool {
    let Some((d, s)) = j.door.and_then(|d| Some((d, d.stands()?))) else { return true };
    // SAFETY: by contract.
    unsafe {
        if s.open < SHUT {
            if j.locks.is_none_or(|t| now >= t + LOCK_AGAIN_MS) {
                j.locks = Some(now);
                celldoor::lock(image, &d, true);
            }
            return true;
        }
        if now >= j.shuts + SHUT_EVERY_MS {
            j.shuts = now;
            celldoor::drive(image, &d, false);
        }
    }
    false
}

/// The door as the game has it: it is no business of the next one's there.
///
/// # Safety
/// As [`black`].
unsafe fn unlock(image: usize, j: &mut Jail) {
    j.locks = None;
    if let Some(d) = j.door {
        // SAFETY: by contract; a door that is gone is known by its record.
        unsafe { celldoor::lock(image, &d, false) };
    }
}

impl Step {
    /// The same, begun so much later.
    fn later(self, gap: u64) -> Step {
        match self {
            Step::Caught { black, up } => Step::Caught { black: black.map(|t| t + gap), up: up.map(|t| t + gap) },
            Step::Arrives { at } => Step::Arrives { at: at + gap },
            Step::Wakes { at } => Step::Wakes { at: at + gap },
            Step::In { since } => Step::In { since: since + gap },
            Step::Opens { at } => Step::Opens { at: at + gap },
            Step::Slips { at } => Step::Slips { at: at + gap },
            Step::Slipped { at } => Step::Slipped { at: at + gap },
            Step::Runs { since, noticed } => Step::Runs { since: since + gap, noticed: noticed.map(|t| t + gap) },
            Step::Leaves { at } => Step::Leaves { at: at + gap },
            Step::Outside { at } => Step::Outside { at: at + gap },
        }
    }
}

#[test]
fn a_pause_is_no_time_in_the_cell() {
    assert_eq!(Step::In { since: 1_000 }.later(90_000), Step::In { since: 91_000 });
    assert_eq!(Step::Runs { since: 5, noticed: Some(7) }.later(10), Step::Runs { since: 15, noticed: Some(17) });
}

fn written(own: &[look::Pair]) -> String {
    own.iter().map(|p| format!("{:08x} {:08x}\n", p[0], p[1])).collect()
}

/// (Anything odd in it, and it isn't used.)
fn from_written(text: &str) -> Option<Vec<look::Pair>> {
    let hex = |w: Option<&str>| u32::from_str_radix(w?, 16).ok();
    let own: Vec<look::Pair> = text.lines().map(|l| { let mut w = l.split_whitespace(); Some([hex(w.next())?, hex(w.next())?]) }).collect::<Option<_>>()?;
    ((1..=256).contains(&own.len()) && !prisoners(&own)).then_some(own)
}

fn keep(own: &[look::Pair]) {
    if let Some(home) = crate::front::HOME.get() && let Err(e) = std::fs::write(home.join(CLOTHES), written(own)) {
        tracing::warn!("jail: his own clothes not written down: {e}");
    }
}

fn kept() -> Option<Vec<look::Pair>> {
    from_written(&std::fs::read_to_string(crate::front::HOME.get()?.join(CLOTHES)).ok()?)
}

#[test]
fn his_clothes_are_written_down_and_read_back() {
    let own = vec![[0x025f_155a, 0x44e2_1c90], [7, 0]];
    assert_eq!(from_written(&written(&own)), Some(own));
    assert!(from_written("").is_none() && from_written("025f155a").is_none() && from_written("xyz 1").is_none() && from_written("0222a857 0").is_none());
}

/// Whether he is out past the bars, near the cell still: nobody let him.
fn slipped_out(at: [f32; 3], bars: [f32; 3], away: f32) -> bool {
    away <= AWAY_M && at[0] > bars[0] + PAST_BARS_M
}

#[test]
fn past_the_bars_he_is_on_the_run() {
    let bars = [-2684.5, -3518.8, 10.57];
    assert!(slipped_out([-2683.4, -3518.8, 10.4], bars, 2.4) && !slipped_out([-2684.8, -3518.8, 10.4], bars, 1.0) && !slipped_out([-2600.0, -3518.8, 10.4], bars, 80.0));
}

/// How long he sits (ms): longer with more stars, and with the money for his bond
/// and no wish to pay. Without VC Network there is nothing to pay it with.
fn sits(affords: bool, stars: i32, seconds: i64) -> u64 {
    seconds.max(0) as u64 * 1_000 * (stars.clamp(1, 5) as u64 + 2) / 3 * if affords { STUBBORN } else { 1 }
}

/// What the guard tells him ("make sure it tells the player to pay the bond on
/// the app", the owner, 2027-01-02).
fn greets(phone: bool, affords: bool, price: u32, ms: u64, back: bool) -> String {
    let wait = match (ms + 30_000) / 60_000 {
        0 | 1 => "a minute".to_owned(),
        n => format!("{n} minutes"),
    };
    if back {
        return if phone && price > 0 { format!("Back again? Now it's {}, on your phone in Grifter & Grifts, or {wait}.", pay::shown(price.into())) } else { format!("Back again? Now you're in here for {wait}.") };
    }
    match (phone && price > 0, affords) {
        (false, _) => format!("You're in here for {wait}. Sit down and wait."),
        (true, true) => format!("Your bond is {}. Pay it on your phone, in Grifter & Grifts.", pay::shown(price.into())),
        (true, false) => format!("Your bond is {}, on your phone in Grifter & Grifts. No money? Then you wait {wait}.", pay::shown(price.into())),
    }
}

/// # Safety
/// As [`black`].
#[allow(clippy::too_many_arguments)]
unsafe fn inside(image: usize, me: Entity, j: &mut Jail, since: u64, now: u64, at: [f32; 3]) -> Option<Step> {
    let price = bonds(&j.arrests, cfg::int(K::BOND_PERCENT));
    let away = dist(at, [j.cell[0], j.cell[1], j.cell[2] + 1.0]);
    // SAFETY: by contract, throughout.
    unsafe {
        if call(image + alley::DEAD_OR_DYING, &[me[0], me[1], 1])[0] & 0xff != 0 || away > AWAY_M {
            tracing::info!("jail: he is out of the cell another way ({away:.0} m)");
            prompt::gone(image, &mut j.prompt);
            j.bench.leave(image, me, false);
            j.payment = None;
            if lock::outcome(now).is_some() | std::mem::take(&mut j.picking) {
                lock::stop(image);
                call(image + FREEZE_ENTITY_POSITION, &[me[0], me[1], 0]);
            }
            unlock(image, j);
            undress(image, me, j);
            return None;
        }
        // (Another way than the lock: he has run as well.)
        // (With the bond on its way he is let out as soon as it is paid.)
        if j.payment.is_none() && slipped_out(at, j.bars, away) {
            tracing::info!("jail: he is past the bars without leave, the door {:?}", j.door.map(|d| d.stands()));
            prompt::gone(image, &mut j.prompt);
            j.bench.leave(image, me, false);
            j.payment = None;
            if lock::outcome(now).is_some() | std::mem::take(&mut j.picking) {
                lock::stop(image);
                call(image + FREEZE_ENTITY_POSITION, &[me[0], me[1], 0]);
            }
            unlock(image, j);
            return Some(Step::Runs { since: now, noticed: None });
        }
        shut(image, j, now);
        // (A police station is no place to be: no stars for being locked up in it.)
        if now >= j.cleared + 1_000 && call(image + bribes::GET_WANTED, &me)[0] as i32 > 0 {
            j.cleared = now;
            bribes::clear(image, me);
        }
        let affords = afford(image, me, price);
        // (Only ever shorter: money that comes in meanwhile doesn't put the clock up.)
        j.waits = j.waits.min(sentence(affords && price > 0, &j.arrests, cfg::int(K::JAIL_SECONDS)));
        clock::set((since + j.waits).saturating_sub(now).div_ceil(1_000) as u32);
        let mut free = false;
        // (Not in the middle of something else.)
        if j.payment.is_none() && lock::outcome(now).is_none() && PAYS.swap(false, Ordering::AcqRel) && price > 0 {
            if !affords {
                police::line(image, "You don't have that kind of money. Sit down.", 4_000);
            } else {
                let inventory = call(image + bribes::INVENTORY_ID_FROM_PED, &me)[0] as u32;
                match pay::ask(image, inventory, price, pay::What::Bond) {
                    Ok(payment) => j.payment = Some((payment, price, now)),
                    Err(why) => {
                        tracing::warn!("jail: no bond: {why}");
                        police::line(image, "The payment didn't go through. Try again.", 4_000);
                    }
                }
            }
        }
        if let Some((payment, asked, begun)) = j.payment {
            match pay::taken(payment) {
                None if now < begun + 600_000 => {
                    // (He can still sit and stand up, and the lock waits.)
                    prompt::gone(image, &mut j.prompt);
                    j.bench.tick(image, me, at, j.bars, now);
                    return Some(Step::In { since });
                }
                took => {
                    j.payment = None;
                    let took = took.unwrap_or(0);
                    tracing::info!("jail: bond of {asked}, took {took}");
                    if took > 0 {
                        let text = format!("Bond paid: {}.", pay::shown(took));
                        if !crate::link::told(&text) {
                            police::line(image, &text, 5_000);
                        }
                        free = true;
                    } else {
                        police::line(image, "The payment didn't go through. Try again.", 4_000);
                    }
                }
            }
        }
        match lock::outcome(now) {
            None => {
                // (It stopped by itself, as after a long pause.)
                if std::mem::take(&mut j.picking) {
                    call(image + FREEZE_ENTITY_POSITION, &[me[0], me[1], 0]);
                }
            }
            Some(Outcome::Picks) => return Some(Step::In { since }),
            Some(how) => {
                lock::stop(image);
                j.picking = false;
                if how == Outcome::Open {
                    tracing::info!("jail: the lock is open");
                    if let Some(d) = j.door {
                        celldoor::drive(image, &d, true);
                    }
                    return Some(Step::Opens { at: now });
                }
                call(image + FREEZE_ENTITY_POSITION, &[me[0], me[1], 0]);
                if how == Outcome::Broken {
                    j.no_pick = true;
                    police::line(image, "What's that in your hand? Give me that.", 5_000);
                }
            }
        }
        if !free && now >= since + j.waits {
            police::line(image, "You did your time. Get out of here.", 5_000);
            tracing::info!("jail: he sat it out");
            free = true;
        }
        if !free && !j.again && affords && price > 0 && now >= since + AGAIN_MS {
            j.again = true;
            police::line(image, "Want out? Pay your bond on your phone, in Grifter & Grifts.", 6_000);
        }
        // (One prompt at a time, by which of the two he is nearer to.)
        let picks = cfg::int(K::JAIL_BREAK) != 0 && !j.no_pick && lock::there(image);
        if free || j.bench.tick(image, me, at, j.bars, now) {
            prompt::gone(image, &mut j.prompt);
        } else if price == 0 {
            free = prompt::held(image, &mut j.prompt, j.bars, "Ask to be let out");
        } else if picks {
            if prompt::held(image, &mut j.prompt, j.bars, "Pick the lock") {
                prompt::gone(image, &mut j.prompt);
                call(image + FREEZE_ENTITY_POSITION, &[me[0], me[1], 1]);
                lock::start(image, now);
                j.picking = true;
            }
        } else {
            prompt::gone(image, &mut j.prompt);
        }
        if !free {
            return Some(Step::In { since });
        }
        prompt::gone(image, &mut j.prompt);
        black(image, j, 600);
        Some(Step::Leaves { at: now })
    }
}

#[test]
fn he_is_moved_only_after_the_games_own_arrest() {
    let s = Step::Caught { black: None, up: None };
    assert_eq!(arrest(s, 0, 5_000, false, true, false, false), Next::Wait(s));
    assert_eq!(arrest(s, 0, 61_000, false, false, false, false), Next::Never);
    let Next::Cover(b) = arrest(s, 0, 8_000, true, true, false, false) else { panic!() };
    assert_eq!(arrest(b, 0, 9_000, true, true, false, false), Next::Wait(b));
    let Next::Wait(u) = arrest(b, 0, 10_000, true, false, false, false) else { panic!() };
    assert_eq!(u, Step::Caught { black: Some(8_000), up: Some(10_000) });
    assert_eq!(arrest(u, 0, 13_900, true, false, false, false), Next::Wait(u));
    // The game says it is over, or never says it.
    assert_eq!((arrest(u, 0, 10_700, true, false, true, false), arrest(u, 0, 22_000, true, false, false, false)), (Next::Move, Next::Move));
    // Its black screen was missed: ours first.
    assert_eq!(arrest(s, 0, 9_000, false, false, true, false), Next::Cover(Step::Caught { black: Some(9_000), up: None }));
    // A switch of the two, or down again: from the start; black too long: never.
    assert_eq!(arrest(u, 0, 14_000, true, false, true, true), Next::Wait(b));
    assert_eq!(arrest(u, 0, 14_000, true, true, true, false), Next::Wait(b));
    assert_eq!(arrest(u, 0, 49_000, true, true, false, false), Next::Never);
}

#[test]
fn bonds_and_time() {
    assert_eq!([1, 2, 3, 4, 5, 6].map(|s| bond(s, 100)), [10_000, 25_000, 50_000, 100_000, 200_000, 200_000]);
    assert_eq!((bond(2, 50), bond(3, 0), bond(0, 100)), (12_500, 0, 0));
    assert_eq!((sits(false, 1, 180), sits(true, 1, 180), sits(false, 4, 180), sits(false, 0, 180)), (180_000, 720_000, 360_000, 180_000));
    let s = Some(Step::In { since: 0 });
    assert_eq!((due(s, 10_000, false), due(s, 10_000, true), due(None, 10_000, false), due(Some(Step::Leaves { at: 0 }), 10_000, false)), (10_000, -1, 0, 0));
}

#[test]
fn the_guard_says_how_to_get_out() {
    assert_eq!(greets(true, false, 125_000, 600_000, true), "Back again? Now it's $125,000, on your phone in Grifter & Grifts, or 10 minutes.");
    assert_eq!(greets(true, true, 10_000, 720_000, false), "Your bond is $10,000. Pay it on your phone, in Grifter & Grifts.");
    assert!(greets(true, false, 25_000, 240_000, false).ends_with("Grifter & Grifts. No money? Then you wait 4 minutes."));
    assert!([greets(false, false, 10_000, 180_000, false), greets(true, true, 0, 180_000, false)].iter().all(|t| t == "You're in here for 3 minutes. Sit down and wait."));
}

#[test]
fn only_his_clothes_are_changed() {
    let own = [[1, 7], [2, 7], [3, 7], [0, 0]];
    let (want, head) = prisoner(&own, &[0, 2, 14, 0]).unwrap();
    assert_eq!((want.len(), head, want[0], want[1]), (7, 1, [1, 7], [3, 7]));
    // Nothing of him left, or nothing to change: as he is.
    assert!(prisoner(&own[..2], &[1, 2]).is_none() && prisoner(&own[..2], &[0, 0]).is_none());
}

#[test]
fn a_cell_has_walls_and_room() {
    let some = |v: [f32; 8]| v.map(|d| (d < 6.0).then_some(d));
    assert!(a_cell(&some([1.5, 2.0, 2.2, 2.0, 1.5, 1.2, 1.0, 1.2])) && a_cell(&some([1.5, 9.0, 9.0, 9.0, 1.5, 1.2, 1.0, 9.0])));
    assert!(!a_cell(&some([0.2, 2.0, 2.2, 2.0, 1.5, 1.2, 1.0, 1.2])) && !a_cell(&[None; 8]));
}
