//! At his window (the owner, 2027-01-02, after "this last stop was perfect":
//! "add some dialogue depending on what i did and an animation for getting license
//! het gets your licenses pulls out notepad and gives you a ticket").
//!
//! The words show as the game's own subtitles, whatever its subtitle setting:
//! nobody recorded such lines, so they can't be heard. Where a cop's own voice has something that fits
//! anywhere (a hello, a thank you), he says it, without a text. The reach and the
//! hand-over are the clips of Silk Alley's deals, the notebook is the pose the
//! game's own cops write in, and it brings its own notebook.

use super::super::super::alley::{self, CLEAR_TASKS, DOES_EXIST};
use super::super::super::{Prop, call, hands, place};
use super::{Desk, Entity, Look, Now, PAUSED_MS, Phase, Pos, SCENARIO_EXIT, TURN_TO, Why, desk_now};
use crate::modaddr::Addr;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

/// What the title calls with each spoken line (read at 0x5212442 and 0x2aac7a8):
/// (the subtitles, ms, the words, copied there) -> a number. It may be called on
/// any thread: it puts the line in a queue. The subtitles' place is what
/// 0x22d3360 gives.
///
/// dev407 used VI_SHOW_SUBTITLE and no words came (the owner, 2027-01-02: "i didnt
/// see any subsititles"): its time comes first, then the label; and it is for
/// "[dog barks]" and the like, shown only with closed captions on.
const SAY_LINE: Addr = Addr(0x27f_76f0);
const SUBTITLES: Addr = Addr(0xab8_3dc8);
const SAY_LINE_STARTS: [u8; 15] = [0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xec, 0x20, 0x4d, 0x89, 0xc6, 0x89, 0xd5];
const SCENARIO_IN_PLACE: Addr = Addr(0x44c_85f0);
/// SET_PED_SHOULD_PLAY_NORMAL_SCENARIO_EXIT, then the tasks cleared: he ends the
/// pose himself and puts the notebook away. With the tasks only cleared, and the
/// pose cut off 1.6 s later, "he dropped the tnotebook" (the owner, 2027-01-02, on
/// dev407).
const NORMAL_EXIT: Addr = Addr(0x446_24f0);
const USING_SCENARIO: Addr = Addr(0x445_fc30);
/// So long he has for it.
const PUTS_AWAY_MS: u64 = 7_000;
const WRITES: &[u8] = b"stand_write_notebook";

/// A card the size of a license, and a sheet of the notebook.
const LICENSE: (u8, &str) = (203, "prop_am_creditcard_want_01a");
const TICKET: (u8, &str) = (204, "prop_am_ped_notepad_paper_01a");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Act {
    Hello,
    Reason,
    License,
    Takes,
    InHand,
    Writes,
    Closes,
    Turns,
    Gives,
    His,
}

/// What happens when (ms), from his first moment at the window.
const TALKS: [(u64, Act); 8] = [(0, Act::Hello), (1_300, Act::Reason), (5_000, Act::License), (6_800, Act::Takes), (7_100, Act::InHand), (8_300, Act::Writes), (13_800, Act::Closes), (15_400, Act::Turns)];
/// The ticket is paid for so long after he turned to him again, at the latest
/// then.
pub(super) const TURNED_MS: u64 = 500;
pub(super) const TALKS_MS: u64 = 25_000;
/// And from when it is paid.
const LEAVES: [(u64, Act); 2] = [(0, Act::Gives), (900, Act::His)];
pub(super) const GIVES_MS: u64 = 3_400;
/// Drugs: he says so, and then it is two stars.
pub(super) const CAUGHT_MS: u64 = 2_200;

/// Something of ours may be in his hand.
static PAPERS: AtomicBool = AtomicBool::new(false);
/// How often he was stopped since the game started.
static STOPS: AtomicU32 = AtomicU32::new(0);

/// What he did, as it is told him.
#[derive(Clone, Copy, Debug)]
pub(super) struct Deed {
    pub why: Why,
    /// (mph) how fast he was, and the limit, or 0.
    pub speed: f32,
    pub limit: f32,
    /// A trooper, no cop of the city.
    pub trooper: bool,
    /// He took his time to stop.
    pub late: bool,
    pub seed: u32,
}

fn one<'a>(of: &[&'a str], seed: u32) -> &'a str {
    of[seed as usize % of.len()]
}

/// As a cop says a speed.
fn round(v: f32) -> u32 {
    (v / 5.0).round().max(0.0) as u32 * 5
}

fn reason(d: &Deed, before: u32) -> String {
    let (v, l) = (round(d.speed), round(d.limit));
    let fits = |lines: [&str; 3]| one(&lines, d.seed).replace("{v}", &v.to_string()).replace("{l}", &l.to_string());
    let said = match d.why {
        Why::RedLight => fits(["That light back there was red.", "You see that red light? I saw you run it.", "Red means stop. You didn't."]),
        Why::WrongWay => fits(["You were on the wrong side of the road.", "Those cars coming at you? That's the wrong way.", "We drive on the right around here."]),
        Why::Speeding if l == 0 || v <= l => fits(["You know how fast you were going back there?", "You in some kind of hurry?", "You want to tell me why you were driving like that?"]),
        Why::Speeding if v >= l + 50 => fits(["{v} in a {l}. You trying to kill somebody?", "{v}. In a {l}. This isn't a racetrack.", "You have any idea how fast {v} is in a {l}?"]),
        Why::Speeding => fits(["You know why I stopped you? {v} in a {l}.", "I clocked you doing {v}. It's {l} out here.", "In a hurry? That was {v} in a {l}."]),
    };
    match (before, d.trooper) {
        (1.., _) => format!("You again. {said}"),
        (0, true) => format!("Highway Patrol. {said}"),
        (0, false) => said,
    }
}

fn license(d: &Deed) -> &'static str {
    if d.late {
        "Took you long enough to pull over. License and registration."
    } else {
        one(&["License and registration.", "Let me see your license and registration.", "License and registration, please."], d.seed >> 3)
    }
}

fn waits(d: &Deed) -> &'static str {
    one(&["Sit tight. I'll write this up.", "Stay in the car. This won't take long.", "Hands where I can see them. Give me a minute."], d.seed >> 6)
}

/// `fine` was the price, `took` what he had of it.
fn goodbye(d: &Deed, fine: u32, took: i64) -> String {
    if took <= 0 {
        return "You can't even pay it, can you? Call it a warning. Go on.".into();
    }
    if took < i64::from(fine) {
        return format!("It's ${fine}, and you've got ${took}. That'll do. Go on.");
    }
    let ends = match d.why {
        Why::Speeding => ["Slow it down.", "Keep it under the limit.", "Next time I tow the car."],
        Why::RedLight => ["Next time, stop.", "Watch the lights.", "Red means stop."],
        Why::WrongWay => ["Stay on your side.", "Watch the signs.", "Stay on the right side."],
    };
    format!("That's a ${took} ticket. {}", one(&ends, d.seed >> 9))
}

fn receipt(d: &Deed, took: i64) -> String {
    let (v, l) = (round(d.speed), round(d.limit));
    let of = match d.why {
        Why::Speeding if l > 0 && v > l => format!("speeding, {v} in a {l}"),
        Why::Speeding => "speeding".into(),
        Why::RedLight => "running a red light".into(),
        Why::WrongWay => "driving on the wrong side".into(),
    };
    format!("You paid {}. Traffic ticket: {of}.", crate::pay::shown(took))
}

/// BuckMe tells him what it paid, in the game's own bubble (or a line, with the
/// phone in his hand).
pub(super) unsafe fn told(image: usize, d: &Deed, took: i64) {
    if took <= 0 {
        return;
    }
    let text = receipt(d, took);
    let bubble = crate::link::told(&text);
    if !bubble {
        // SAFETY: by contract.
        unsafe { line(image, &text, 5_000) };
    }
    tracing::info!("police: the stop: BuckMe: {text} (bubble {bubble})");
}

/// What they found (`drugs`).
fn found(what: &str) -> &'static str {
    match what {
        "a bag in the car" => "What's in that bag back there? Step out of the car!",
        "his bag" => "What's in the bag? Step out of the car!",
        _ => "What's that you've got on you? Step out of the car!",
    }
}

/// He stands outside his car.
///
/// # Safety
/// As `tick`; the cop lives.
pub(super) unsafe fn yells(image: usize, ped: Entity, nth: u8, seed: u32) {
    let text = match nth {
        0 => one(&["Get back in your vehicle!", "Hey! Get back in the vehicle!", "Get back in your vehicle, now!"], seed >> 12),
        1 => one(&["I said get back in your vehicle!", "Back in the vehicle! Now!"], seed >> 15),
        _ => one(&["Last warning! Get in the vehicle!", "Get in, or you're going to jail!"], seed >> 18),
    };
    // SAFETY: by contract.
    unsafe {
        if nth == 0 {
            voice(image, ped, b"DONT_MOVE_HIGH");
        }
        says(image, text, 3_000);
    }
}

/// A line of no one's, in the same place.
///
/// # Safety
/// As `tick`.
pub(in super::super) unsafe fn line(image: usize, text: &str, ms: u32) {
    // SAFETY: by contract.
    unsafe { says(image, text, ms) }
}

/// The words where the game shows what its own people say.
///
/// # Safety
/// As `tick`.
unsafe fn says(image: usize, text: &str, ms: u32) {
    let words = larp_i18n::tr(text);
    let to = if image + SUBTITLES == 0 || image + SAY_LINE == 0 { None } else { crate::shopnames::read_u64(image + SUBTITLES).filter(|&p| p != 0) };
    let shown = to.filter(|_| crate::shopnames::callable(image + SAY_LINE, &SAY_LINE_STARTS).is_ok()).zip(std::ffi::CString::new(&*words).ok()).map(|(to, line)| {
        // SAFETY: the title's function, known by its first bytes, and its own
        // object; it copies the line.
        unsafe {
            let say: extern "win64" fn(u64, u32, *const std::ffi::c_char) -> u32 = std::mem::transmute(image + SAY_LINE);
            say(to, ms, line.as_ptr())
        }
    });
    tracing::info!("police: the stop: he says: {text} (subtitle {shown:?})");
}

/// In his own voice, if it has such a line.
///
/// # Safety
/// As `tick`.
unsafe fn voice(image: usize, who: Entity, line: &[u8]) {
    use super::super::{HAS_LINE, SAY};
    if [HAS_LINE, SAY].iter().any(|&a| image + a == 0) {
        return;
    }
    let hash = crate::shopdrunk::joaat(line);
    // SAFETY: by contract; the block is ours.
    unsafe {
        let has = call(image + HAS_LINE, &[who[0], who[1], u64::from(hash), 1])[0] & 0xff != 0;
        if has {
            let mut block = crate::shopdrunk::to_say(hash);
            call(image + SAY, &[who[0], who[1], block.as_mut_ptr() as u64]);
        }
        tracing::info!("police: the stop: voice {}: {has}", String::from_utf8_lossy(line));
    }
}

/// At each of the maker's ticks: the talk, a step at a time.
///
/// # Safety
/// As `tick`.
pub(in super::super) unsafe fn scene(image: usize, me: Entity, props: &mut Vec<Prop>, l: &mut Look, now: u64) {
    let Some(n) = l.stop.0.as_mut().filter(|n| n.window.is_some() && matches!(n.phase, Phase::Talks | Phase::Desk | Phase::Leaves)) else {
        if PAPERS.swap(false, Ordering::Relaxed) {
            hands::drops(props, &[LICENSE.0, TICKET.0], now);
        }
        return;
    };
    // (After a pause the stop's own look puts its time right first.)
    if now.saturating_sub(n.ticked) > PAUSED_MS || n.caught.is_some() || n.out {
        return;
    }
    let Some((ped, _)) = n.cop else { return };
    let steps: &[(u64, Act)] = match n.phase {
        Phase::Talks => &TALKS,
        Phase::Leaves => &LEAVES,
        _ => return,
    };
    // SAFETY: by contract, throughout.
    unsafe {
        if call(image + DOES_EXIST, &ped)[0] & 0xff == 0 {
            return;
        }
        if n.phase == Phase::Talks {
            let mut d = desk_now();
            if let Desk::Drugs(what) = *d {
                *d = Desk::Idle;
                n.caught = Some(now);
                tracing::info!("police: the stop: drugs, {what}");
                says(image, found(what), CAUGHT_MS as u32 + 1_000);
                return;
            }
        }
        let Some(&(_, act)) = steps.get(n.step).filter(|s| now >= n.since + s.0) else { return };
        // (The notebook goes away before anything else.)
        if act == Act::Turns && now < n.since + 13_800 + PUTS_AWAY_MS && image + USING_SCENARIO != 0 && call(image + USING_SCENARIO, &[ped[0], ped[1], 0])[0] & 0xff != 0 {
            return;
        }
        n.step += 1;
        does(image, me, ped, act, props, n, now);
    }
}

/// # Safety
/// As `tick`; the cop exists.
unsafe fn does(image: usize, me: Entity, ped: Entity, act: Act, props: &mut Vec<Prop>, n: &mut Now, now: u64) {
    // SAFETY: by contract, throughout.
    unsafe {
        let him: Pos = super::unplace(&call(image + super::GET_COORDS, &[me[0], me[1], 1]));
        let faces = || {
            if image + TURN_TO != 0 {
                let q = place(him);
                call(image + TURN_TO, &[ped[0], ped[1], q[0], q[1], 1_500]);
            }
        };
        match act {
            Act::Hello => {
                alley::hand_clips(image);
                hands::ask_one(image, props, him, LICENSE, now);
                hands::ask_one(image, props, him, TICKET, now);
                PAPERS.store(true, Ordering::Relaxed);
                voice(image, ped, b"GENERIC_HOWS_IT_GOING");
            }
            Act::Reason => says(image, &reason(&n.deed, STOPS.fetch_add(1, Ordering::Relaxed)), 3_500),
            Act::License => {
                says(image, license(&n.deed), 2_500);
                faces();
            }
            Act::Takes => {
                voice(image, me, b"GENERIC_AGREE");
                let played = alley::hand_clip(image, ped, false);
                tracing::info!("police: the stop: he reaches for the license: {played}");
            }
            Act::InHand => hands::holds(image, props, LICENSE.0, "license", ped, now),
            Act::Writes => {
                hands::drops(props, &[LICENSE.0], now);
                says(image, waits(&n.deed), 3_000);
                if image + SCENARIO_IN_PLACE != 0 {
                    let pose = u64::from(crate::shop::joaat(WRITES));
                    call(image + SCENARIO_IN_PLACE, &[ped[0], ped[1], pose, 0, 1, 0, u64::from((-1.0f32).to_bits()), 0]);
                    tracing::info!("police: the stop: he takes out his notebook");
                }
                *desk_now() = Desk::Looks;
            }
            Act::Closes => {
                if image + NORMAL_EXIT != 0 {
                    call(image + NORMAL_EXIT, &ped);
                }
                call(image + CLEAR_TASKS, &[ped[0], ped[1], 0, 0]);
            }
            Act::Turns => {
                n.turned = Some(now);
                let still = image + USING_SCENARIO != 0 && call(image + USING_SCENARIO, &[ped[0], ped[1], 0])[0] & 0xff != 0;
                tracing::info!("police: the stop: the notebook is away after {} ms{}", now.saturating_sub(n.since + 13_800), if still { ", cut short" } else { "" });
                if still && image + SCENARIO_EXIT != 0 {
                    call(image + SCENARIO_EXIT, &ped);
                }
                faces();
            }
            Act::Gives => {
                let played = alley::hand_clip(image, ped, true);
                tracing::info!("police: the stop: he hands over the ticket: {played}");
                hands::holds(image, props, TICKET.0, "ticket", ped, now);
                says(image, &goodbye(&n.deed, n.fine, n.took), 3_500);
            }
            Act::His => {
                hands::drops(props, &[LICENSE.0, TICKET.0], now);
                PAPERS.store(false, Ordering::Relaxed);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const D: Deed = Deed { why: Why::Speeding, speed: 109.6, limit: 50.0, trooper: false, late: false, seed: 0 };

    #[test]
    fn he_says_what_was_done() {
        assert_eq!(reason(&D, 0), "110 in a 50. You trying to kill somebody?");
        assert_eq!(reason(&Deed { speed: 71.0, ..D }, 0), "You know why I stopped you? 70 in a 50.");
        assert_eq!(reason(&Deed { why: Why::RedLight, trooper: true, ..D }, 0), "Highway Patrol. That light back there was red.");
        assert!(reason(&Deed { why: Why::WrongWay, ..D }, 1).starts_with("You again. You were on the wrong side"));
        assert!(!reason(&Deed { limit: -2.0, ..D }, 0).contains('{'));
        assert!(license(&Deed { late: true, ..D }).starts_with("Took you"));
    }

    #[test]
    fn the_ticket_is_what_was_paid() {
        assert_eq!(goodbye(&D, 950, 950), "That's a $950 ticket. Slow it down.");
        assert!(goodbye(&D, 950, 120).contains("$120") && goodbye(&D, 950, 0).contains("warning"));
    }

    #[test]
    fn buckme_says_what_for() {
        assert_eq!(receipt(&D, 950), "You paid $950. Traffic ticket: speeding, 110 in a 50.");
        assert_eq!(receipt(&Deed { why: Why::RedLight, ..D }, 250), "You paid $250. Traffic ticket: running a red light.");
    }

    #[test]
    fn every_line_is_short_and_plain() {
        for seed in 0..4_096u32 {
            for why in [Why::Speeding, Why::WrongWay, Why::RedLight] {
                for speed in [40.0, 70.0, 160.0] {
                    let d = Deed { why, speed, seed, trooper: seed & 1 == 0, late: seed & 2 == 0, ..D };
                    for t in [reason(&d, seed & 1), license(&d).into(), waits(&d).into(), goodbye(&d, 950, 950)] {
                        assert!(t.len() <= 90 && t.is_ascii() && !t.contains(['{', '~']), "{t}");
                    }
                }
            }
        }
    }

    #[test]
    fn one_thing_after_the_other() {
        assert!(TALKS.windows(2).all(|w| w[0].0 < w[1].0) && TALKS[6] == (13_800, Act::Closes) && 13_800 + PUTS_AWAY_MS < TALKS_MS && LEAVES[1].0 < GIVES_MS);
    }
}
