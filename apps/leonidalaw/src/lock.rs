//! Picking the cell door's lock ("give the door the lock minigame and you can
//! try to break out", the owner, 2027-01-02). The game's own is a part of
//! getting into a locked car and can't be had at a door, so this is one like it:
//! the stick points the pick, and held at the pin's place a circle fills. Three
//! pins, three slips.

use crate::modaddr::Addr;
use crate::shop::{call, joaat};
use larp_hle::overlay::lockpick as shown;
use larp_hle::overlay::lockpick::{FULL, Lock, MISSES, PINS, turn};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

const CONTROL_NORMAL: Addr = Addr(0x4bc_a980);
/// The game's own set of controls for its minigames, on top of the usual ones
/// (shared script: "minigamedefault", 2, the slot called "minigame").
const CONTEXT_ON: Addr = Addr(0x4bc_6130);
const CONTEXT_OFF: Addr = Addr(0x4bc_9180);
const CONTEXT_SLOT: Addr = Addr(0x4bc_adb0);

/// DISABLE_CONTROL_ACTION (group, control, bool): till the next look at the
/// controls, so again every frame.
const DISABLE: Addr = Addr(0x4bc_94f0);
/// The camera about him, in radians: its heading and its pitch, and both set.
const CAM_HEADING: Addr = Addr(0x3cd_1f00);
const CAM_PITCH: Addr = Addr(0x3cd_1f60);
const CAM_CUT: Addr = Addr(0x3cd_0020);

/// How the camera is kept still ("the lock pick mini game moves the camera
/// around", the owner, 2027-01-02): looking about is off, and the stick is read
/// as the scripts' own axes; where those give nothing, the camera is put back
/// where it was, every frame.
const LOOK_OFF: u32 = 1;
const PUT_BACK: u32 = 2;
/// The stick not pushed for so long, and never read while looking is off.
/// (1.5 s was sooner than the owner pushed it, 04:50 UTC.)
const DEAF_MS: u64 = 3_500;
static STILL: AtomicU32 = AtomicU32::new(0);
static CAMERA: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];
/// The right stick was read with looking off: that way works here.
static HEARD: AtomicBool = AtomicBool::new(false);

/// Where a stick may be read: whichever is pushed most counts, the first of those alike. The last is the
/// left one.
const STICKS: [(u64, &[u8], &[u8]); 6] = [
    (2, b"INPUT_SCRIPT_RIGHT_AXIS_X", b"INPUT_SCRIPT_RIGHT_AXIS_Y"),
    (0, b"INPUT_SCRIPT_RIGHT_AXIS_X", b"INPUT_SCRIPT_RIGHT_AXIS_Y"),
    (2, b"input_minigame_move_lr", b"input_minigame_move_ud"),
    (2, b"INPUT_LOOK_LR", b"INPUT_LOOK_UD"),
    (0, b"INPUT_LOOK_LR", b"INPUT_LOOK_UD"),
    (0, b"INPUT_MOVE_LR", b"INPUT_MOVE_UD"),
];
/// From here on they are what looks about; and the left stick.
const LOOKS: usize = 3;
const LEFT: usize = STICKS.len() - 1;
const STEP_MS: u64 = 30;
/// By the pins already done: degrees to each side, the time to fill (s), and how
/// fast the place creeps away while it does (degrees a second).
const PIN: [(f32, f32, f32); PINS as usize] = [(18.0, 1.3, 0.0), (14.0, 1.7, 10.0), (11.0, 2.1, 18.0)];
/// So full, and a slip costs a try; and so long off the place is a slip.
const COSTS: f32 = 0.12;
const SLIP_MS: u64 = 300;
const RED_MS: u64 = 700;
/// Without a hand on the stick so long he gives up.
const IDLE_MS: u64 = 7_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Picks,
    Open,
    /// Out of tries.
    Broken,
    GaveUp,
}

#[derive(Clone, Copy, Debug)]
struct Pick {
    hand: Option<f32>,
    place: f32,
    creeps: f32,
    fill: f32,
    pins: u32,
    left: u32,
    red: u64,
    off: Option<u64>,
    idle: u64,
    last: u64,
    seed: u64,
    outcome: Outcome,
}

impl Pick {
    fn new(now: u64, seed: u64) -> Pick {
        let mut p = Pick { hand: None, place: 180.0, creeps: 1.0, fill: 0.0, pins: 0, left: MISSES, red: 0, off: None, idle: now, last: now, seed: seed | 1, outcome: Outcome::Picks };
        p.moves();
        p
    }

    /// Another place, at least a sixth of the way round from the last.
    fn moves(&mut self) {
        self.seed = self.seed.wrapping_mul(0x5851_f42d_4c95_7f2d).wrapping_add(0x1405_7b7e_f767_814f);
        let r = self.seed >> 33;
        self.place = (self.place + 60.0 + (r % 241) as f32) % 360.0;
        self.creeps = if r & 0x1000 == 0 { 1.0 } else { -1.0 };
        (self.fill, self.off) = (0.0, None);
    }

    /// `hand`: where the stick points, if it is pushed.
    fn step(&mut self, hand: Option<f32>, now: u64) -> Outcome {
        if self.outcome != Outcome::Picks {
            return self.outcome;
        }
        let dt = now.saturating_sub(self.last).min(100) as f32 / 1_000.0;
        self.last = now;
        self.hand = hand;
        if hand.is_some() {
            self.idle = now;
        } else if now > self.idle + IDLE_MS {
            self.outcome = Outcome::GaveUp;
            return self.outcome;
        }
        if now < self.red {
            return Outcome::Picks;
        }
        let (wide, fills, creep) = PIN[(self.pins as usize).min(PIN.len() - 1)];
        if hand.is_some_and(|h| turn(self.place, h).abs() <= wide) {
            self.off = None;
            self.fill += dt / fills;
            self.place = (self.place + self.creeps * creep * dt).rem_euclid(360.0);
            if self.fill >= 1.0 {
                self.pins += 1;
                self.moves();
                if self.pins >= PINS {
                    self.outcome = Outcome::Open;
                }
            }
        } else if self.fill >= COSTS {
            if now >= *self.off.get_or_insert(now) + SLIP_MS {
                self.left = self.left.saturating_sub(1);
                self.red = now + RED_MS;
                self.moves();
                if self.left == 0 {
                    self.outcome = Outcome::Broken;
                }
            }
        } else {
            self.fill = (self.fill - dt).max(0.0);
        }
        self.outcome
    }

    fn look(&self, now: u64) -> Lock {
        let pin = PIN[(self.pins as usize).min(PIN.len() - 1)];
        Lock {
            hand: self.hand.map(|h| h.round() as i32),
            place: self.place.round() as i32,
            wide: pin.0 as i32,
            fill: (self.fill * FULL as f32) as u32,
            pins: self.pins,
            left: self.left,
            missed: now < self.red,
        }
    }
}

struct Now {
    pick: Pick,
    context: u32,
    /// Keys turn it: where it points.
    keys: f32,
    keyed: bool,
    /// Steps without a key since it last turned.
    still: u64,
    asked: u64,
    told: bool,
}

static NOW: Mutex<Option<Now>> = Mutex::new(None);
static ON: AtomicBool = AtomicBool::new(false);
static NEXT: AtomicU64 = AtomicU64::new(0);

fn now_in() -> std::sync::MutexGuard<'static, Option<Now>> {
    NOW.lock().unwrap_or_else(|e| e.into_inner())
}

/// Whether the stick can be read on this build of the game at all.
pub(crate) fn there(image: usize) -> bool {
    image + CONTROL_NORMAL != 0
}

/// # Safety
/// On a script thread inside a native call.
pub(crate) unsafe fn start(image: usize, now: u64) {
    // SAFETY: by contract.
    unsafe {
        stop(image);
        let context = if image + CONTEXT_ON != 0 && image + CONTEXT_OFF != 0 && image + CONTEXT_SLOT != 0 {
            let slot = call(image + CONTEXT_SLOT, &[u64::from(joaat(b"minigame"))])[0] & 0xffff;
            call(image + CONTEXT_ON, &[u64::from(joaat(b"minigamedefault")), 2, slot])[0] as u32
        } else {
            0
        };
        tracing::info!("lock: he picks it, controls {context:#x}");
        *now_in() = Some(Now { pick: Pick::new(now, now.wrapping_mul(0x9e37_79b9_7f4a_7c15)), context, keys: 0.0, keyed: false, still: 0, asked: now, told: false });
        for (to, from) in CAMERA.iter().zip([CAM_HEADING, CAM_PITCH]) {
            to.store(if image + from == 0 { 0 } else { call(image + from, &[])[0] as u32 }, Ordering::Relaxed);
        }
        STILL.store(LOOK_OFF, Ordering::Relaxed);
        ON.store(true, Ordering::Release);
    }
}

/// Every frame while he picks.
///
/// # Safety
/// As [`start`].
unsafe fn keep_still(image: usize) {
    // SAFETY: by contract.
    unsafe {
        match STILL.load(Ordering::Relaxed) {
            LOOK_OFF if image + DISABLE != 0 => {
                for look in [b"INPUT_LOOK_LR", b"INPUT_LOOK_UD"] {
                    call(image + DISABLE, &[0, u64::from(joaat(look)), 1]);
                }
            }
            PUT_BACK if [CAM_HEADING, CAM_PITCH, CAM_CUT].iter().all(|&a| image + a != 0) => {
                let [h, p] = [0, 1].map(|i| u64::from(CAMERA[i].load(Ordering::Relaxed)));
                call(image + CAM_CUT, &[h, p]);
            }
            _ => {}
        }
    }
}

/// Whether to stop waiting for the scripts' axes.
fn deaf(still: u32, heard: bool, last_hand: u64, now: u64) -> bool {
    still == LOOK_OFF && !heard && now > last_hand + DEAF_MS
}

/// The controls are his own again.
///
/// # Safety
/// As [`start`].
pub(crate) unsafe fn stop(image: usize) {
    ON.store(false, Ordering::Release);
    if let Some(n) = now_in().take()
        && n.context != 0
    {
        // SAFETY: by contract; a handle the game gave.
        unsafe { call(image + CONTEXT_OFF, &[u64::from(n.context)]) };
    }
}

/// How it stands, asked about ten times a second; none when nobody picks.
pub(crate) fn outcome(now: u64) -> Option<Outcome> {
    let mut g = now_in();
    let n = g.as_mut()?;
    n.asked = now;
    Some(n.pick.outcome)
}

/// Where the stick points, in degrees right of the top, if it is pushed.
fn points(x: f32, y: f32) -> Option<f32> {
    (x.is_finite() && y.is_finite() && x.hypot(y) >= 0.45).then(|| x.atan2(-y).to_degrees().rem_euclid(360.0))
}

/// A key is all the way or not at all, and only sideways.
fn key(s: [f32; 2]) -> bool {
    s[0].abs() >= 0.999 && s[1] == 0.0
}

/// Every so often while he picks, on any script thread.
///
/// # Safety
/// As [`start`].
pub(crate) unsafe fn work(image: usize, now: u64) {
    if !ON.load(Ordering::Acquire) {
        return;
    }
    // SAFETY: by contract.
    unsafe { keep_still(image) };
    if now < NEXT.load(Ordering::Relaxed) {
        return;
    }
    NEXT.store(now + STEP_MS, Ordering::Relaxed);
    let mut g = now_in();
    let Some(n) = g.as_mut() else { return };
    if now > n.asked + 3_000 {
        // (Nobody asks any more: a load, or he is gone from there.)
        drop(g);
        // SAFETY: by contract.
        unsafe { stop(image) };
        return;
    }
    if deaf(STILL.load(Ordering::Relaxed), HEARD.load(Ordering::Relaxed), n.pick.idle, now) {
        STILL.store(PUT_BACK, Ordering::Relaxed);
        tracing::info!("lock: nothing read with looking about off: the camera is put back instead");
    }
    let was_keys = n.keys;
    // SAFETY: by contract; only reads of the controls.
    let hand = unsafe {
        let axis = |group: u64, name: &[u8]| f32::from_bits(call(image + CONTROL_NORMAL, &[group, u64::from(joaat(name))])[0] as u32);
        let all = STICKS.map(|(group, lr, ud)| [axis(group, lr), axis(group, ud)]);
        let most = all.iter().enumerate().rev().filter(|s| s.1.iter().all(|v| v.is_finite())).max_by(|a, b| a.1[0].hypot(a.1[1]).total_cmp(&b.1[0].hypot(b.1[1])));
        let hand = most.and_then(|(_, s)| points(s[0], s[1]));
        if hand.is_some() && STILL.load(Ordering::Relaxed) == LOOK_OFF {
            match most.map_or(LEFT, |m| m.0) {
                LEFT => {}
                i if i < LOOKS => HEARD.store(true, Ordering::Relaxed),
                // (Looking about isn't off at all.)
                _ => STILL.store(PUT_BACK, Ordering::Relaxed),
            }
        }
        if hand.is_some() && !n.told {
            n.told = true;
            tracing::info!("lock: the stick is read at {:?}: {all:.2?}", most.map(|m| m.0));
        }
        match most {
            Some((_, s)) if key(*s) => {
                // (A and D on a keyboard: they turn it, and let go it stays.)
                n.keyed = true;
                n.keys = (n.keys + s[0].signum() * 130.0 * now.saturating_sub(n.pick.last).min(100) as f32 / 1_000.0).rem_euclid(360.0);
                Some(n.keys)
            }
            _ if hand.is_none() && n.keyed && n.still < IDLE_MS / STEP_MS => {
                n.still += 1;
                Some(n.keys)
            }
            _ => {
                n.keyed = false;
                n.keys = hand.unwrap_or(n.keys);
                hand
            }
        }
    };
    if hand.is_some_and(|h| h != was_keys) {
        n.still = 0;
    }
    let was = (n.pick.pins, n.pick.left);
    let outcome = n.pick.step(hand, now);
    if was != (n.pick.pins, n.pick.left) || outcome != Outcome::Picks {
        tracing::info!("lock: {} pins, {} tries left: {outcome:?}", n.pick.pins, n.pick.left);
    }
    if outcome == Outcome::Picks {
        shown::set(n.pick.look(now));
    } else {
        ON.store(false, Ordering::Release);
        shown::away();
    }
}

#[cfg(test)]
fn holds(p: &mut Pick, now: &mut u64, ms: u64, hand: impl Fn(&Pick) -> Option<f32>) {
    let end = *now + ms;
    while *now < end {
        *now += 30;
        let h = hand(p);
        p.step(h, *now);
    }
}

#[test]
fn held_at_every_place_it_opens() {
    let (mut p, mut now) = (Pick::new(1_000, 7), 1_000);
    holds(&mut p, &mut now, 1_400, |p| Some(p.place));
    assert_eq!((p.pins, p.left, p.outcome), (1, 3, Outcome::Picks));
    holds(&mut p, &mut now, 6_000, |p| Some(p.place + 5.0));
    assert_eq!((p.pins, p.left, p.outcome), (3, 3, Outcome::Open));
}

#[test]
fn three_slips_and_it_is_over_but_looking_costs_nothing() {
    let (mut p, mut now) = (Pick::new(0, 9), 0);
    // All the way round: over the place, but never held there.
    holds(&mut p, &mut now, 5_000, |p| Some((p.last / 4) as f32 % 360.0));
    assert_eq!(p.left, 3);
    for left in [2, 1, 0] {
        holds(&mut p, &mut now, 1_000, |p| Some(p.place));
        let place = p.place;
        holds(&mut p, &mut now, 420, |_| Some(place + 90.0));
        assert_eq!(p.left, left);
        holds(&mut p, &mut now, 800, |_| None);
    }
    assert_eq!(p.outcome, Outcome::Broken);
}

#[test]
fn a_shaky_thumb_is_forgiven_and_nobody_at_it_is_not_waited_for() {
    let (mut p, mut now) = (Pick::new(0, 11), 0);
    holds(&mut p, &mut now, 600, |p| Some(p.place));
    let full = p.fill;
    holds(&mut p, &mut now, 200, |p| Some(p.place + 40.0));
    holds(&mut p, &mut now, 300, |p| Some(p.place));
    assert!(p.left == 3 && p.fill > full);
    let (mut p, mut now) = (Pick::new(0, 11), 0);
    holds(&mut p, &mut now, 7_200, |_| None);
    assert_eq!(p.outcome, Outcome::GaveUp);
}

#[test]
fn the_camera_is_put_back_only_if_the_stick_is_not_heard() {
    assert!(deaf(LOOK_OFF, false, 1_000, 4_600) && !deaf(LOOK_OFF, false, 1_000, 4_400));
    assert!(!deaf(LOOK_OFF, true, 0, 9_000) && !deaf(PUT_BACK, false, 0, 9_000));
    assert_eq!((STICKS[LEFT].1, STICKS[LOOKS].1, STICKS[LOOKS - 1].1), (&b"INPUT_MOVE_LR"[..], &b"INPUT_LOOK_LR"[..], &b"input_minigame_move_lr"[..]));
}

#[test]
fn up_is_up() {
    assert_eq!((points(0.0, -1.0), points(1.0, 0.0), points(0.0, 1.0), points(0.2, 0.2)), (Some(0.0), Some(90.0), Some(180.0), None));
    assert!(key([-1.0, 0.0]) && !key([0.98, 0.02]) && !key([0.0, 1.0]));
}
