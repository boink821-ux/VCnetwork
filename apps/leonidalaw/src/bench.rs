//! "Add a sit down prompt where im standing" (the owner, 2027-01-02, in the cell
//! at (-2685.69, -3518.10), looking north): the bench at the wall there, sat on
//! with the game's own sitting; without one, he sits on the floor.
//!
//! Walking to it he never sat, here as at VC Network's couch and desk (20 s of
//! starting over: "jason sitting down mechanic is kind abugged", 04:50 UTC), so he
//! is put there behind a short black screen, and set right by where his hips are.

use crate::modaddr::Addr;
use crate::shop::{call, joaat};
use crate::shophud::{self as prompt, Prompt};
use crate::shoprooms::{alley, place, ray, unplace};

use std::sync::atomic::{AtomicUsize, Ordering};

type Entity = [u64; 2];

/// As VC Network's couch has them (shopcouch.rs).
const SCENARIO_AT: Addr = Addr(0x44c_8540);
const USING_SCENARIO: Addr = Addr(0x445_fc30);
/// SET_PED_SHOULD_PLAY_NORMAL_SCENARIO_EXIT (ped 2): he gets up, not pops up.
const NORMAL_EXIT: Addr = Addr(0x446_24f0);

/// Where the owner stood, and how far north of it a bench is looked for (m).
const STOOD: [f32; 2] = [-2685.69, -3518.1];
const LOOKED_FOR: f32 = 1.2;
/// A seat is this high over the floor.
const HIGH: std::ops::Range<f32> = 0.25..0.75;
/// He sits so far behind the front edge.
const DEEP: f32 = 0.22;
/// The game's ways to sit, on a bench and on the floor: the first is how its own
/// scripts put somebody on one (a scenario, at once: 0, 1), the second what works
/// at the couch.
/// The last is the one that did begin here on dev10 (05:00 UTC), 5 s after it was
/// asked for, with both flags on: too long for the dark, so it is light for it.
const BENCH: [Way; 3] = [(joaat(b"sit_bench"), false), (joaat(b"dps_sit_sofa_middle"), false), (joaat(b"sit_chair"), true)];
const FLOOR: [Way; 2] = [(joaat(b"rsp_sit_ground"), false), (joaat(b"sit_ground_exhausted"), true)];
/// A scenario, and whether it takes its time.
type Way = (u32, bool);
const BEGINS_MS: u64 = 2_200;
const SLOW_MS: u64 = 9_000;
/// The way that worked is the first to be tried the next time.
static WORKED: AtomicUsize = AtomicUsize::new(0);
/// So long in it, his hips are where they stay; seen again at the latest then.
const SETTLES_MS: u64 = 900;
const SEEN_MS: u64 = 8_000;
const FADE_MS: u64 = 250;
const FADE_KEY: u32 = joaat(b"leonidalaw_bench");
const BONE_INDEX: Addr = Addr(0x3c0_9b00);
const BONE_POSITION: Addr = Addr(0x3c0_ccf0);
const HIPS: [u32; 3] = [joaat(b"skel_pelvis"), joaat(b"skel_pelvis1"), joaat(b"ph_pelvis")];
/// His hips are so far over the seat.
const OVER: f32 = 0.10;
/// Nearer than this to it (m) it is offered.
const NEAR: f32 = 1.3;

#[derive(Clone, Copy)]
struct Seat {
    at: [f32; 3],
    bench: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Sit {
    way: usize,
    at: [f32; 3],
    /// Pressed, and the screen goes black.
    pressed: u64,
    /// Since when he is asked to sit.
    asked: Option<u64>,
    /// Since when he is in it.
    held: Option<u64>,
    righted: bool,
    /// It is light again: he sits, and may get up.
    seen: bool,
}

pub(super) struct Bench {
    seat: Option<Seat>,
    sit: Option<Sit>,
    prompt: Option<Prompt>,
    dark: bool,
}

/// What to do about somebody sitting down.
#[derive(Debug, PartialEq)]
enum Next {
    Waits(Sit),
    /// Black now, or the last way didn't begin: this one.
    Ask(Sit),
    /// He is as he stays: his hips are looked at.
    Settled(Sit),
    Sits,
    /// No way worked, or he stood up by himself.
    Up,
}

fn next(s: Sit, ways: &[Way], dark: bool, using: bool, now: u64) -> Next {
    if s.seen {
        return if using { Next::Sits } else { Next::Up };
    }
    let Some(asked) = s.asked else {
        return if dark || now >= s.pressed + 1_500 { Next::Ask(Sit { asked: Some(now), ..s }) } else { Next::Waits(s) };
    };
    match s.held {
        None if using => Next::Waits(Sit { held: Some(now), ..s }),
        None if now < asked + if slow(ways, s.way) { SLOW_MS } else { BEGINS_MS } => Next::Waits(s),
        None if s.way + 1 < ways.len() => Next::Ask(Sit { way: s.way + 1, asked: Some(now), righted: false, ..s }),
        None => Next::Up,
        Some(_) if !using => Next::Up,
        Some(t) if now < t + SETTLES_MS => Next::Waits(s),
        Some(_) => Next::Settled(s),
    }
}

fn slow(ways: &[Way], way: usize) -> bool {
    ways.get(way).is_some_and(|w| w.1)
}

/// How far he is to be moved so that his hips are on the seat; none if they are,
/// or are so far off that something else is wrong.
fn off(hips: [f32; 3], seat: [f32; 3]) -> Option<[f32; 3]> {
    let d = [seat[0] - hips[0], seat[1] - hips[1], seat[2] + OVER - hips[2]];
    let flat = d[0].hypot(d[1]);
    (flat <= 0.8 && d[2].abs() <= 0.8 && (flat >= 0.15 || d[2].abs() >= 0.10)).then_some(d)
}

/// The seat's middle line, by how high it is at each place northward: the front
/// edge, and as far behind it as he sits.
fn seat(heights: &[(f32, f32)]) -> Option<(f32, f32)> {
    let first = heights.iter().position(|h| HIGH.contains(&h.1))?;
    let (edge, high) = heights[first];
    let deep = heights[first..].iter().take_while(|h| (h.1 - high).abs() < 0.08).count();
    (deep >= 2).then_some((edge + DEEP, high))
}

impl Bench {
    pub(super) const fn new() -> Bench {
        Bench { seat: None, sit: None, prompt: None, dark: false }
    }

    /// # Safety
    /// On the maker's script thread; the cell is there.
    pub(super) unsafe fn find(&mut self, image: usize, floor: f32) {
        if [SCENARIO_AT, USING_SCENARIO, NORMAL_EXIT, BONE_INDEX, BONE_POSITION].iter().any(|&a| image + a == 0) {
            return;
        }
        let heights: Vec<(f32, f32)> = (0..=(LOOKED_FOR / 0.1) as u32).map(|i| {
            let y = STOOD[1] + i as f32 * 0.1;
            // SAFETY: by contract; a ray (17: the map and objects).
            let z = unsafe { ray(image, [STOOD[0], y, floor + 1.3], [STOOD[0], y, floor - 0.1], 17) }.map_or(-1.0, |h| h.1[2] - floor);
            (y, z)
        }).collect();
        let bench = seat(&heights);
        let (y, high) = bench.unwrap_or((STOOD[1], 0.0));
        self.seat = Some(Seat { at: [STOOD[0], y, floor + high], bench: bench.is_some() });
        tracing::info!("jail: to sit down: {} at y {y:.2}, {high:.2} m high (northward {heights:.2?})", if bench.is_some() { "a bench" } else { "the floor" });
    }

    pub(super) fn sits(&self) -> bool {
        self.sit.is_some()
    }

    /// Whether he is nearer to it than to the bars, or sits on it.
    fn his(&self, at: [f32; 3], bars: [f32; 3]) -> bool {
        let flat = |p: [f32; 3]| (at[0] - p[0]).hypot(at[1] - p[1]);
        self.sit.is_some() || self.seat.is_some_and(|s| flat(s.at) < NEAR && flat(s.at) < flat(bars))
    }

    /// True: the button is for the bench now.
    ///
    /// # Safety
    /// As [`Bench::find`]; `me` is the player's ped.
    pub(super) unsafe fn tick(&mut self, image: usize, me: Entity, at: [f32; 3], bars: [f32; 3], now: u64) -> bool {
        let Some(s) = self.seat.filter(|_| self.his(at, bars)) else {
            // SAFETY: by contract.
            unsafe { prompt::gone(image, &mut self.prompt) };
            return false;
        };
        let sign = [s.at[0], s.at[1], s.at[2] + 0.35];
        // SAFETY: by contract, throughout.
        unsafe {
            let using = call(image + USING_SCENARIO, &[me[0], me[1], 0])[0] & 0xff != 0;
            let Some(sit) = self.sit else {
                if using {
                    // (Getting up still.)
                    prompt::gone(image, &mut self.prompt);
                } else if prompt::held(image, &mut self.prompt, sign, "Sit down") {
                    prompt::gone(image, &mut self.prompt);
                    self.dark = true;
                    crate::jail::darken(image, FADE_KEY, FADE_MS);
                    self.sit = Some(Sit { way: WORKED.load(Ordering::Relaxed).min(if s.bench { BENCH.len() } else { FLOOR.len() } - 1), at: s.at, pressed: now, asked: None, held: None, righted: false, seen: false });
                }
                return true;
            };
            let ways: &[Way] = if s.bench { &BENCH } else { &FLOOR };
            let late = now > sit.pressed + SEEN_MS;
            match next(sit, ways, crate::jail::darkened(image), using, now) {
                Next::Waits(n) => self.sit = Some(n),
                Next::Ask(n) => {
                    if n.way > 0 {
                        tracing::info!("jail: he didn't sit down, way {}", sit.way);
                    }
                    if slow(ways, n.way) {
                        self.light(image);
                    }
                    put(image, me, ways[n.way.min(ways.len() - 1)], n.at, n.way);
                    self.sit = Some(n);
                }
                Next::Settled(mut n) => {
                    let hips = HIPS.iter().map(|b| call(image + BONE_INDEX, &[me[0], me[1], u64::from(*b)])[0] as i32).find(|i| *i > 0).map(|i| unplace(&call(image + BONE_POSITION, &[me[0], me[1], i as u64])));
                    let by = hips.filter(|h| s.bench && h.iter().all(|v| v.is_finite())).and_then(|h| off(h, s.at));
                    tracing::info!("jail: he sits, way {}, his hips at {hips:.2?}, the seat at {:.2?}, off by {by:.2?}", n.way, s.at);
                    if let Some(by) = by.filter(|_| !n.righted && !late && !slow(ways, n.way)) {
                        for (a, b) in n.at.iter_mut().zip(by) {
                            *a += b;
                        }
                        (n.righted, n.asked, n.held) = (true, Some(now), None);
                        put(image, me, ways[n.way.min(ways.len() - 1)], n.at, n.way);
                    } else {
                        n.seen = true;
                        WORKED.store(n.way, Ordering::Relaxed);
                        self.light(image);
                    }
                    self.sit = Some(n);
                }
                Next::Sits => {
                    if prompt::held(image, &mut self.prompt, sign, "Stand up") {
                        self.up(image, me);
                    }
                }
                Next::Up => {
                    if !sit.seen {
                        tracing::warn!("jail: no way to sit there works (way {})", sit.way);
                        call(image + alley::CLEAR_TASKS, &[me[0], me[1], 1, 0]);
                        self.seat = None;
                    }
                    self.sit = None;
                    self.light(image);
                    prompt::gone(image, &mut self.prompt);
                }
            }
        }
        true
    }

    /// # Safety
    /// As [`Bench::tick`].
    unsafe fn light(&mut self, image: usize) {
        if std::mem::take(&mut self.dark) {
            // SAFETY: by contract.
            unsafe { crate::jail::lighten(image, FADE_KEY, 500) };
        }
    }

    /// # Safety
    /// As [`Bench::tick`].
    unsafe fn up(&mut self, image: usize, me: Entity) {
        // SAFETY: by contract.
        unsafe {
            prompt::gone(image, &mut self.prompt);
            if self.sit.take().is_some() {
                call(image + NORMAL_EXIT, &me);
                call(image + alley::CLEAR_TASKS, &[me[0], me[1], 0, 0]);
            }
        }
    }

    /// He goes, or is gone: nothing of it is left. `stays`: he is as he was, so he
    /// is on his feet at once.
    ///
    /// # Safety
    /// As [`Bench::tick`].
    pub(super) unsafe fn leave(&mut self, image: usize, me: Entity, stays: bool) {
        // SAFETY: by contract.
        unsafe {
            if stays && self.sit.take().is_some() {
                call(image + alley::CLEAR_TASKS, &[me[0], me[1], 1, 0]);
            }
            prompt::gone(image, &mut self.prompt);
            self.light(image);
        }
        *self = Bench::new();
    }
}

/// On the seat, looking south with his back to the wall.
///
/// # Safety
/// As [`Bench::tick`].
unsafe fn put(image: usize, me: Entity, (kind, slow): Way, at: [f32; 3], way: usize) {
    let q = place(at);
    // SAFETY: by contract; the arguments as the couch has them.
    unsafe {
        call(image + alley::CLEAR_TASKS, &[me[0], me[1], 1, 0]);
        call(image + SCENARIO_AT, &[me[0], me[1], u64::from(kind), q[0], q[1], u64::from(180f32.to_radians().to_bits()), u64::from(u32::MAX), u64::from(slow), 1, 0, u64::from((-1.0f32).to_bits()), 0]);
    }
    tracing::info!("jail: he sits down, way {way}, at {at:.2?}");
}

#[test]
fn a_bench_has_a_height_and_a_depth() {
    let of = |v: &[f32]| v.iter().enumerate().map(|(i, z)| (i as f32 * 0.1, *z)).collect::<Vec<_>>();
    let (y, z) = seat(&of(&[0.0, 0.0, 0.0, 0.45, 0.45, 0.46, 1.3])).unwrap();
    assert!((y - 0.52).abs() < 0.01 && z == 0.45);
    // Only the floor and a wall, or an edge alone.
    assert!(seat(&of(&[0.0, 0.0, 1.3, 1.3])).is_none() && seat(&of(&[0.0, 0.4, 1.3])).is_none());
}

#[test]
fn he_sits_and_stands_up() {
    const W: &[Way] = &[(1, false), (2, true)];
    let s = SITTING;
    assert_eq!(next(s, W, false, false, 100), Next::Waits(s));
    let Next::Ask(a) = next(s, W, true, false, 300) else { panic!() };
    assert_eq!((a.way, a.asked), (0, Some(300)));
    // It doesn't begin: the next way, then no more.
    let Next::Ask(b) = next(a, W, true, false, 2_600) else { panic!() };
    assert_eq!((b.way, next(b, W, false, false, 9_000), next(b, W, false, false, 12_000)), (1, Next::Waits(b), Next::Up));
    let Next::Waits(h) = next(a, W, true, true, 400) else { panic!() };
    assert_eq!((next(h, W, true, true, 1_000), next(h, W, true, true, 1_400)), (Next::Waits(h), Next::Settled(h)));
    let seen = Sit { seen: true, ..h };
    assert_eq!((next(seen, W, false, true, 9_000), next(seen, W, false, false, 9_000)), (Next::Sits, Next::Up));
}

#[cfg(test)]
const SITTING: Sit = Sit { way: 0, at: [0.0; 3], pressed: 0, asked: None, held: None, righted: false, seen: false };

#[test]
fn his_hips_go_on_the_seat() {
    let seat = [1.0, 2.0, 0.45];
    assert!(off([1.05, 2.0, 0.55], seat).is_none() && off([3.0, 2.0, 0.5], seat).is_none());
    let d = off([1.0, 2.3, 0.35], seat).unwrap();
    assert!((d[1] + 0.3).abs() < 0.001 && (d[2] - 0.2).abs() < 0.001);
}

#[test]
fn the_button_is_for_the_nearer_one() {
    let bars = [-2684.5, -3518.8, 10.5];
    let mut b = Bench::new();
    b.seat = Some(Seat { at: [-2685.69, -3517.5, 9.87], bench: true });
    assert!(b.his([-2685.69, -3518.1, 10.4], bars) && !b.his([-2684.9, -3518.8, 10.4], bars));
    b.sit = Some(SITTING);
    assert!(b.his([-2684.9, -3518.8, 10.4], bars));
}
