//! The IAA Agent, once the Unknown Number (the owner, 2027-01-01 05:53 UTC: "once complete a
//! foreign governemt contacts you ... I need you to survive a lecel 5 police
//! response bonus for more casualties"). Once all three of Brian's big jobs
//! were done, somebody writes the next day. He can say no, or yes and begin
//! when he likes. The stars come as the game gives them ("the stars should be
//! gained natively only when reaching five stars is when it tallies the final
//! score then you can escape", 06:12 UTC): what he does on the way up counts, at
//! five the score is final, and then he has to lose them. Ten minutes to get
//! there. Paid into the Bank of Hialeah: the first time in full, with so much
//! for each one he took down ("bystanders count", "only 1000 dollars"). Later
//! runs, with days between ("make it replayable how ever many times with a cool
//! down"), pay by the score alone ("the other repeatable one is like a score
//! payout, but eliminating civilians one or cops"): one time the police count,
//! the next time the others, and more the quicker one follows another.
//!
//! Kept with the save as `stranger` lines; a run that was on is not: after a
//! load he can begin it again.

use super::alley::DEAD_OR_DYING;
use super::police;
use crate::modaddr::Addr;
use crate::shop::call;
use crate::shopconfig::{self, K};
use crate::shopprompt::{self, Source};
use larp_hle::settings::shop as menu;
use larp_hle::settings::shop::chat::{Contact, Line, Sticker, Who};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Mutex, MutexGuard};

type Entity = [u64; 2];

/// (The owner, 2027-01-01 08:43 UTC: "after completing 3 the unknown nummber
/// texts you but call it IAA Agent". The settings' names in the ini stay.)
const NAME: &str = "IAA Agent";
const A_DAY: i64 = 24 * 3600;
/// After the last of the three jobs; after a no or a run he didn't live
/// through; after a paid one.
const FIRST: i64 = A_DAY;
const AGAIN: i64 = 2 * A_DAY;
const ALL_JOBS: u8 = 0b111;
const STARS: i32 = 5;
/// The first run's bonus is never more.
const MOST_BONUS: u64 = 2_500_000;
/// In a score run the next one within so long counts once more, up to so many
/// times.
const STREAK_MS: u64 = 8_000;
const STREAK: u32 = 5;
/// So many down and so long without one star: something may keep them off him
/// (another mod's "never wanted"): he is told.
const NO_STARS_AFTER: u32 = 3;
const NO_STARS_MS: u64 = 25_000;
/// People are looked at so often, and so far from him.
const LOOK_MS: u64 = 500;
const LOOK_R: f32 = 220.0;
const KEEPS: usize = 30;

const GET_COORDS: Addr = Addr(0x3c0_9d00);
const GET_WANTED: Addr = Addr(0x3e8_85a0);
/// SET_PLAYER_WANTED_LEVEL (ped, level), SET_MAX_WANTED_LEVEL (level),
/// GET_MAX_WANTED_LEVEL (), as shopbribes.rs has them.
const SET_WANTED: Addr = Addr(0x3e9_1db0);
const SET_MAX_WANTED: Addr = Addr(0x3e9_0b70);
const GET_MAX_WANTED: Addr = Addr(0x3e8_6760);
const BEING_ARRESTED: Addr = Addr(0x3e8_bb00);
const PED_BEING_ARRESTED: Addr = Addr(0x44c_0500);
/// GET_PED_SOURCE_OF_DEATH (ped): who or what killed him [D: two cells, as the
/// player's own; none is 0, 0].
const KILLED_BY: Addr = Addr(0x4bc_d860);
/// GET_VEHICLE_PED_IS_USING (ped, bool).
const HIS_VEHICLE: Addr = Addr(0x4bf_5050);
const REL_GROUP: Addr = Addr(0x4bc_d6a0);

/// His replies and their texts; the same numbers stand in the log.
const WHO: u8 = 1;
const RELAX: u8 = 2;
const YES: u8 = 3;
const NO: u8 = 4;
const READY: u8 = 5;
const BACK: u8 = 6;
/// (The second time they pay less: "have an explanation", the owner, 05:59.)
const LESS: u8 = 7;
const OLD: u8 = 8;
/// (His yes to the night of the others.)
const COLD: u8 = 9;
/// Theirs.
const HI: u8 = 20;
const SAME_WAY: u8 = 21;
const WANTS: u8 = 22;
const MONEY: u8 = 23;
const RULES: u8 = 24;
const WHEN: u8 = 25;
const SHAME: u8 = 26;
const GO: u8 = 27;
const ENOUGH: u8 = 28;
const PAID: u8 = 29;
const FAILED: u8 = 30;
const ANOTHER: u8 = 31;
const STOPPED: u8 = 32;
const SHOCK: u8 = 33;
const SCORE: u8 = 34;
const COPS: u8 = 35;
const CROWD: u8 = 36;
const BEST: u8 = 37;
const POLITICS: u8 = 38;
const SCORED: u8 = 39;
const RECORD: u8 = 40;
const READY_WHEN: u8 = 41;
/// Notes.
const N_WIRE: u8 = 50;
const N_DOWN: u8 = 51;

fn pick<'a>(from: &[&'a str], v: u64) -> &'a str {
    from[(v % from.len() as u64) as usize]
}

fn money(v: u64) -> String {
    larp_i18n::money(v as i64)
}

fn text(k: u8, v: u64) -> String {
    match k {
        WHO => "Who is this? How'd you get my number?".into(),
        RELAX => "That's supposed to relax me?".into(),
        YES => pick(&["...Keep talking.", "I'm listening.", "For that money? Talk."], v).into(),
        NO => "Lose my number.".into(),
        READY => pick(&["I'm ready.", "Let's get this over with.", "Start the clock."], v).into(),
        BACK => "You got the wrong guy, man.".into(),
        LESS => format!("{} again?", money(v)),
        COLD => "That's cold, man.".into(),
        OLD => "...Old news.".into(),
        SHOCK => "Nobody believed the first one. Shock is expensive. You are old news now.".into(),
        SCORE => "So now we pay by the score. The better the night, the better the pay.".into(),
        COPS => format!("{} {} each. Nobody else counts.", pick(&["Tonight we count badges.", "Only the police count tonight.", "We want fewer sirens."], v % 100), money(v / 100 * 100)),
        CROWD => format!("{} {} each.", pick(&["Forget the police tonight. We want empty streets.", "The police don't count tonight. Everyone else does.", "Tonight nobody should feel safe outside."], v % 100), money(v / 100 * 100)),
        BEST => format!("Your best night was {}. Beat it.", money(v)),
        POLITICS => "That is politics.".into(),
        SCORED => {
            let words: &[&str] = match v {
                300_000.. => &["The anchor was shaking.", "Every channel, all night.", "Even we looked away."],
                50_000.. => &["Loud, but short.", "They will remember it for a week.", "A decent night."],
                _ => &["We have seen worse traffic jams.", "Was that you, or the weather?", "Our interns do better."],
            };
            format!("{} {} sent.", pick(words, v / 1_000), money(v))
        }
        RECORD => "Your best night yet. We framed it.".into(),
        HI => "You hit three government buildings and walked away. Impressive.".into(),
        SAME_WAY => "IAA. The same way we got your bank details. Relax. We like you.".into(),
        WANTS => "They want to cut our budget. One bad night in Leonida and they won't.".into(),
        MONEY => format!("We don't get the wrong guy. {}. By wire.", money(v)),
        RULES => "Make them send everyone. Then we stop counting, and you disappear.".into(),
        READY_WHEN => "Don't let it go quiet. A streak pays up to five times. Write when ready.".into(),
        WHEN => "Every one that drops is extra. Write when you are ready.".into(),
        SHAME => "A shame. The offer will come again.".into(),
        GO => pick(&["We are watching. Ten minutes.", "It begins. Ten minutes.", "Every camera is on. Ten minutes."], v).into(),
        ENOUGH => pick(&["Enough. Now lose them, and you are a rich man.", "That will do. Disappear, then we pay.", "Our point is made. Get away from them."], v).into(),
        PAID => pick(&["We got our budget. Money sent. The Agency never spoke to you.", "They are blaming each other already. Money sent.", "Your governor is crying on television. Money sent."], v).into(),
        FAILED => pick(&["Disappointing.", "We expected more.", "The Agency denies knowing you."], v).into(),
        ANOTHER => pick(&["Budget talks again. We need another bad night.", "Leonida sleeps too well again.", "They have rebuilt. Undo it."], v).into(),
        STOPPED => "That was all? We don't pay for a quiet night. Try again.".into(),
        N_WIRE => format!("{} received by wire", money(v)),
        N_DOWN => format!("{} police and soldiers, {} others", v / 10_000, v % 10_000),
        _ => String::new(),
    }
}

fn who(k: u8) -> Who {
    match k {
        WHO..=COLD => Who::Me,
        N_WIRE.. => Who::Note,
        _ => Who::Friend,
    }
}

/// Where it stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    /// Not written yet, or till the next time.
    Quiet,
    /// First time: "we saw what you did".
    Hello,
    Relax,
    Asked,
    /// The second time, for less: he asks why.
    Less,
    /// He knows what it is about, and says when.
    Told,
    /// On: so many ms are left to get to five stars.
    Run(u64),
    /// Five stars: the score is final, and now he has to lose them.
    Away,
}

const STEPS: [Step; 6] = [Step::Quiet, Step::Hello, Step::Relax, Step::Asked, Step::Told, Step::Less];

fn replies(step: Step) -> &'static [u8] {
    match step {
        Step::Hello => &[WHO],
        Step::Relax => &[RELAX],
        Step::Asked => &[YES, NO],
        Step::Less => &[LESS, NO],
        Step::Told => &[READY, NO],
        _ => &[],
    }
}

/// Who went down by him.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Down {
    cops: u32,
    others: u32,
}

impl Down {
    fn bonus(self, cop: u32, other: u32) -> u64 {
        (u64::from(self.cops) * u64::from(cop) + u64::from(self.others) * u64::from(other)).min(MOST_BONUS)
    }
}

struct Kept {
    /// Brian's big jobs done, a bit each.
    jobs: u8,
    /// Paid runs.
    paid: u32,
    /// They write from then on (the game's clock); 0: not known yet.
    rest: i64,
    /// The best score run.
    best: u32,
    step: Step,
    unread: u32,
    log: Vec<(u8, u64)>,
}

const NEW: Kept = Kept { jobs: 0, paid: 0, rest: 0, best: 0, step: Step::Quiet, unread: 0, log: Vec::new() };

struct State {
    kept: Kept,
    /// Texts to come, and when.
    due: Vec<(u64, u8, u64)>,
    epoch: i64,
    next: u64,
    last: u64,
    down: Down,
    /// A score run's: dollars so far, how many times the last one counted, when.
    score: u64,
    streak: u32,
    struck: u64,
    /// Living people as they were looked at (police or not), and the dead that
    /// were counted or are not his.
    people: HashMap<Entity, bool>,
    dead: HashSet<Entity>,
    looked: bool,
    look_at: u64,
    hold_at: u64,
    low_ms: u64,
    /// There was a star in this run.
    was_up: bool,
    /// The line on the screen, till when; the minute last told.
    said: Option<(String, u64)>,
    minute: u64,
    groups: HashSet<u32>,
    wants: bool,
}

/// The game's own highest level while this holds him at five, -1: it doesn't.
/// (Nobody gets away from six: they hunt him till he is dead, and he would
/// never be paid. Kept over a load, which ends a run too.)
static CEILING: AtomicI32 = AtomicI32::new(-1);

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn fresh(kept: Kept) -> State {
    State {
        kept, due: Vec::new(), epoch: 0, next: 0, last: 0, down: Down::default(), score: 0, streak: 0, struck: 0, people: HashMap::new(), dead: HashSet::new(), looked: false, look_at: 0, hold_at: 0, low_ms: 0, was_up: false,
        said: None, minute: 0, groups: HashSet::new(), wants: false,
    }
}

fn state() -> MutexGuard<'static, Option<State>> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    f(state().get_or_insert_with(|| fresh(NEW)))
}

/// A big job of Brian's is sold: 1, 2 or 3.
pub(crate) fn job_done(job: u8) {
    if (1..=3).contains(&job) {
        with(|s| {
            let was = s.kept.jobs;
            s.kept.jobs |= 1 << (job - 1);
            if s.kept.jobs == ALL_JOBS && was != ALL_JOBS {
                s.kept.rest = 0;
                tracing::info!("stranger: all three of Brian's big jobs are done: they write in a day");
            }
        });
    }
}

/// Whether big job `job` of Brian's was ever sold.
pub(crate) fn sold(job: u8) -> bool {
    STATE.try_lock().is_ok_and(|g| g.as_ref().is_some_and(|s| s.kept.jobs & 1 << job.saturating_sub(1) != 0))
}

/// Whether the police are on him for this now: nothing else of the mod may
/// take them off him.
pub(crate) fn on() -> bool {
    STATE.try_lock().is_ok_and(|g| g.as_ref().is_some_and(|s| matches!(s.kept.step, Step::Run(_) | Step::Away)))
}

/// The bonus so far and how much of the time is left (0 to 100), for the line
/// under the game's money.
pub(crate) fn on_screen() -> Option<(i64, u8)> {
    let g = STATE.try_lock().ok()?;
    let s = g.as_ref()?;
    let left = match s.kept.step {
        Step::Run(left) => (left * 100 / lasts().max(1)).min(100) as u8,
        Step::Away => 0,
        _ => return None,
    };
    Some((s.bonus() as i64, left))
}

fn lasts() -> u64 {
    shopconfig::int(K::STRANGER_MINUTES).max(1) as u64 * 60_000
}

fn test() -> bool {
    shopconfig::int(K::STRANGER_TEST) != 0
}

impl State {
    fn bonus(&self) -> u64 {
        if self.kept.paid > 0 { self.score } else { self.down.bonus(shopconfig::money(K::STRANGER_COP), shopconfig::money(K::STRANGER_OTHER)) }
    }

    /// What he gets whatever he does.
    fn pay(&self) -> u64 {
        if self.kept.paid == 0 { shopconfig::money(K::STRANGER_FIRST_PAY).into() } else { 0 }
    }

    /// Whether the police count in the next score run (or this one).
    fn badges(&self) -> bool {
        self.kept.paid % 2 == 1
    }

    fn each(&self) -> u32 {
        shopconfig::money(if self.badges() { K::STRANGER_SCORE_COP } else { K::STRANGER_OTHER })
    }

    /// One went down by him.
    fn took(&mut self, cop: bool, now: u64) {
        *(if cop { &mut self.down.cops } else { &mut self.down.others }) += 1;
        if self.kept.paid == 0 || cop != self.badges() {
            return;
        }
        let was = self.streak;
        self.streak = if was > 0 && now <= self.struck + STREAK_MS { (was + 1).min(STREAK) } else { 1 };
        self.struck = now;
        self.score = (self.score + u64::from(self.each()) * u64::from(self.streak)).min(shopconfig::money(K::STRANGER_PAY).into());
        if self.streak > 1 && self.streak != was {
            self.said = Some((format!("Streak x{}", self.streak), now + 2_500));
        }
    }

    /// What counts this time, and the score to beat.
    fn terms(&self) -> Vec<(u8, u64)> {
        let v = u64::from(self.each()) / 100 * 100 + u64::from(self.kept.paid / 2) % 3;
        let mut t = vec![(if self.badges() { COPS } else { CROWD }, v)];
        if self.kept.best > 0 {
            t.push((BEST, self.kept.best.into()));
        }
        t
    }

    fn say(&mut self, k: u8, v: u64) {
        self.kept.log.push((k, v));
        let over = self.kept.log.len().saturating_sub(KEEPS);
        self.kept.log.drain(..over);
        if who(k) == Who::Friend {
            self.kept.unread = (self.kept.unread + 1).min(9);
        }
    }

    /// Their texts one after the other, as if typed.
    fn write(&mut self, now: u64, what: &[(u8, u64)]) {
        let from = self.due.iter().map(|d| d.0).max().unwrap_or(now).max(now);
        self.due.extend(what.iter().zip(1..).map(|(&(k, v), i)| (from + 3_000 * i, k, v)));
    }

    fn rest(&mut self, days: i64) {
        self.kept.step = Step::Quiet;
        self.kept.rest = self.epoch + days;
    }

    /// The days that go by.
    fn clock(&mut self, now: u64) {
        if self.epoch <= 0 || self.kept.step != Step::Quiet || !self.due.is_empty() || !(self.kept.jobs == ALL_JOBS || test()) {
            return;
        }
        if self.kept.rest == 0 {
            self.kept.rest = self.epoch + FIRST;
        }
        // (An older save's clock is behind: never longer than the longest wait.)
        self.kept.rest = self.kept.rest.min(self.epoch + days().max(AGAIN));
        if self.epoch < self.kept.rest && !test() {
            return;
        }
        if self.kept.paid == 0 && !self.kept.log.iter().any(|l| l.0 == HI) {
            self.kept.step = Step::Hello;
            self.write(now, &[(HI, 0)]);
        } else {
            // (Why it is not the first sum is told once.)
            let first = self.kept.paid == 1 && !self.kept.log.iter().any(|l| l.0 == LESS);
            self.kept.step = if first { Step::Less } else { Step::Asked };
            let mut say = vec![(ANOTHER, (u64::from(self.kept.paid) + self.kept.log.len() as u64) % 3)];
            if !first && self.kept.paid > 0 {
                say.extend(self.terms());
            }
            if self.kept.paid == 0 {
                say.push((MONEY, self.pay()));
            }
            self.write(now, &say);
        }
        tracing::info!("stranger: they write ({} runs paid)", self.kept.paid);
    }

    /// The words his reply has this time.
    fn worded(&self, reply: u8) -> u8 {
        if reply == YES && self.kept.paid > 0 && !self.badges() { COLD } else { reply }
    }

    fn sent(&mut self, reply: u8, now: u64) {
        let reply = if reply == COLD { YES } else { reply };
        if !replies(self.kept.step).contains(&reply) || !self.due.is_empty() {
            return;
        }
        let v = if reply == LESS { shopconfig::money(K::STRANGER_FIRST_PAY) } else { self.kept.paid }.into();
        let word = self.worded(reply);
        self.say(word, v);
        match reply {
            WHO => {
                self.kept.step = Step::Relax;
                self.write(now, &[(SAME_WAY, 0)]);
            }
            RELAX => {
                self.kept.step = Step::Asked;
                let pay = self.pay();
                self.write(now, &[(WANTS, 0), (BACK, 0), (MONEY, pay)]);
            }
            LESS => {
                self.kept.step = Step::Asked;
                let mut say = vec![(SHOCK, 0), (OLD, 0), (SCORE, 0)];
                say.extend(self.terms());
                self.write(now, &say);
            }
            YES => {
                self.kept.step = Step::Told;
                let mut say = if word == COLD { vec![(POLITICS, 0)] } else { vec![] };
                say.push((RULES, 0));
                say.push((if self.kept.paid == 0 { WHEN } else { READY_WHEN }, 0));
                self.write(now, &say);
            }
            NO => {
                self.rest(AGAIN);
                self.write(now, &[(SHAME, 0)]);
            }
            _ => self.wants = true,
        }
    }

    fn begin(&mut self, now: u64) {
        self.kept.step = Step::Run(lasts());
        self.down = Down::default();
        (self.score, self.streak, self.struck) = (0, 0, 0);
        self.people.clear();
        self.dead.clear();
        self.groups.clear();
        (self.looked, self.look_at, self.low_ms, self.was_up, self.minute) = (false, 0, 0, false, u64::MAX);
        let v = self.kept.paid.into();
        self.write(now, &[(GO, v)]);
        tracing::info!("stranger: run {} begins", self.kept.paid + 1);
    }

    /// He died or was taken.
    fn fail(&mut self, now: u64) {
        tracing::info!("stranger: he is down: {:?}, {:?}", self.kept.step, self.down);
        self.rest(AGAIN);
        self.due.clear();
        let v = self.epoch.unsigned_abs() / 3600;
        self.write(now + 10_000, &[(FAILED, v)]);
        self.said = None;
    }

    /// The police are all out: what he did till now is what counts.
    fn tally(&mut self, now: u64) {
        self.kept.step = Step::Away;
        let v = self.kept.paid.into();
        self.write(now, &[(ENOUGH, v)]);
        self.said = Some((format!("Five stars. Final score {}. Lose the cops to get paid.", money(self.bonus())), now + 10_000));
        tracing::info!("stranger: five stars, the score is final: {} for {:?}", self.bonus(), self.down);
    }

    /// The time goes by; whether it is over now, with no five stars: nothing
    /// is paid, and he can begin again.
    fn runs(&mut self, past: u64, now: u64) -> bool {
        let Step::Run(left) = self.kept.step else { return false };
        let left = left.saturating_sub(past);
        if left == 0 {
            self.kept.step = Step::Told;
            self.due.clear();
            self.write(now, &[(STOPPED, 0)]);
            self.said = Some(("Time's up. You never got to five stars.".into(), now + 8_000));
            tracing::info!("stranger: the time is over without five stars (any: {}): {:?}", self.was_up, self.down);
            return true;
        }
        self.kept.step = Step::Run(left);
        let minute = left.div_ceil(60_000);
        if minute != self.minute {
            self.minute = minute;
            self.said = Some((match minute {
                1 => "Get to five stars. One minute left.".into(),
                n => format!("Get to five stars. {n} minutes left."),
            }, now + 6_000));
        }
        false
    }

    fn paid(&mut self, now: u64) -> u64 {
        let (pay, bonus, v) = (self.pay(), self.bonus(), self.kept.paid.into());
        let all = pay + bonus;
        tracing::info!("stranger: paid {pay} and {bonus} for {:?}", self.down);
        let down = (N_DOWN, u64::from(self.down.cops.min(9_999)) * 10_000 + u64::from(self.down.others.min(9_999)));
        if self.kept.paid == 0 {
            self.write(now, &[(PAID, v), (N_WIRE, all), down]);
        } else {
            let mut say = vec![(SCORED, all), (N_WIRE, all), down];
            if all > self.kept.best.into() {
                if self.kept.best > 0 {
                    say.push((RECORD, 0));
                }
                self.kept.best = all as u32;
            }
            self.write(now, &say);
        }
        self.kept.paid += 1;
        self.rest(days());
        self.said = Some((if all > 0 { format!("{} wired to the Bank of Hialeah.", money(all)) } else { "They paid you nothing. You took nobody down.".into() }, now + 8_000));
        all
    }
}

/// Between paid runs.
fn days() -> i64 {
    shopconfig::int(K::STRANGER_DAYS).max(0) * A_DAY
}

/// He sent `reply`, from the messages page.
pub(crate) fn sent(reply: u8) {
    with(|s| s.sent(reply, crate::shop::now_ms()));
}

/// The contact, with `shown`: the thread is on the screen. None before they
/// first wrote.
pub(crate) fn contact(shown: bool) -> Option<Contact> {
    let now = crate::shop::now_ms();
    with(|s| {
        if s.kept.log.is_empty() {
            return None;
        }
        if shown {
            s.kept.unread = 0;
        }
        let kept = |k, v| super::alley::kept(text(k, v));
        let of = |k| if k == LESS { shopconfig::money(K::STRANGER_FIRST_PAY) } else { s.kept.paid }.into();
        Some(Contact {
            name: NAME,
            photo: None,
            status: match s.kept.step {
                Step::Run(_) => "Watching the news",
                Step::Away => "Waiting for you to get away",
                Step::Quiet => "Unavailable",
                _ => "Has an offer",
            },
            near: false,
            lines: s.kept.log.iter().map(|&(k, v)| Line { who: who(k), text: kept(k, v), sticker: Sticker::None }).collect(),
            replies: if s.due.is_empty() && !s.wants { replies(s.kept.step).iter().map(|&k| s.worded(k)).map(|k| (k, kept(k, of(k)))).collect() } else { vec![] },
            unread: s.kept.unread,
            typing: s.due.iter().any(|d| who(d.1) == Who::Friend && d.0 < now + 2_800),
        })
    })
}

pub(crate) fn save_lines() -> Vec<String> {
    let g = state();
    let Some(k) = g.as_ref().map(|s| &s.kept).filter(|k| k.jobs != 0 || !k.log.is_empty()) else { return vec![] };
    // (A run that is on is begun again.)
    let step = STEPS.iter().position(|&s| s == k.step).unwrap_or(4);
    let mut v = vec![format!("stranger at {} {} {} {step} {} {}", k.jobs, k.paid, k.rest, k.unread, k.best)];
    v.extend(k.log.iter().enumerate().map(|(i, l)| format!("stranger text {i} {} {}", l.0, l.1)));
    v
}

fn parse(lines: &[String]) -> Kept {
    let mut k = NEW;
    for w in crate::modsave::tagged(lines, "stranger") {
        match w[..] {
            ["at", jobs, paid, rest, step, unread, best] => {
                let n = |s: &str| s.parse::<u32>().unwrap_or(0);
                (k.jobs, k.paid, k.rest, k.unread) = ((n(jobs) as u8) & ALL_JOBS, n(paid), rest.parse().unwrap_or(0), n(unread).min(9));
                k.best = n(best);
                k.step = STEPS.get(n(step) as usize).copied().unwrap_or(Step::Quiet);
            }
            ["text", _, kind, v] if k.log.len() < KEEPS => if let (Ok(kind), Ok(v)) = (kind.parse(), v.parse()) {
                k.log.push((kind, v));
            },
            _ => {}
        }
    }
    k
}

pub(crate) fn restore(lines: &[String]) {
    let mut k = parse(lines);
    // (They wrote while the test was on, and it is off: they don't know him.)
    if k.jobs != ALL_JOBS && k.paid == 0 && shopconfig::int(K::STRANGER_TEST) == 0 {
        k = Kept { jobs: k.jobs, ..NEW };
    }
    let mut s = fresh(k);
    // (Saved while a text was still to come: it is there.)
    for &(step, last, and) in &[(Step::Hello, HI, &[][..]), (Step::Relax, SAME_WAY, &[]), (Step::Asked, MONEY, &[WANTS, BACK]), (Step::Told, WHEN, &[RULES]), (Step::Less, ANOTHER, &[])] {
        if s.kept.step == step && !s.kept.log.iter().rev().take_while(|l| who(l.0) == Who::Friend || matches!(l.0, BACK | OLD)).any(|l| matches!(l.0, STOPPED | COPS | CROWD | READY_WHEN) || l.0 == last) {
            if s.kept.paid > 0 && step != Step::Less {
                // (A score run's own.)
                let say = if step == Step::Told { vec![(RULES, 0), (READY_WHEN, 0)] } else { s.terms() };
                say.into_iter().for_each(|(k, v)| s.say(k, v));
                continue;
            }
            let pay = s.pay();
            for &k in and {
                if s.kept.log.last().is_none_or(|l| l.0 != k) {
                    s.say(k, 0);
                }
            }
            s.say(last, pay);
        }
    }
    *state() = Some(s);
}

/// # Safety
/// On the hook's script thread, `original` the handler that gives his ped.
pub(crate) unsafe fn tick(image: usize, original: usize) {
    if !crate::modsave::ready() {
        return;
    }
    let now = crate::shop::now_ms();
    let Ok(mut g) = STATE.try_lock() else { return };
    let s = g.get_or_insert_with(|| fresh(NEW));
    if now < s.next {
        return;
    }
    s.next = now + 250;
    // (After a pause or a slow moment not all of it counts.)
    let past = now.saturating_sub(std::mem::replace(&mut s.last, now)).min(1_000);
    // SAFETY: by contract, throughout.
    unsafe {
        let epoch = crate::shopclock::epoch(image);
        if epoch <= 0 || crate::shopclock::standing() {
            return;
        }
        s.epoch = epoch;
        s.clock(now);
        s.due.sort_by_key(|d| d.0);
        while s.due.first().is_some_and(|d| d.0 <= now) {
            let (_, k, v) = s.due.remove(0);
            s.say(k, v);
            if who(k) == Who::Friend && !crate::shoppopup::text(NAME, crate::shopcontacts::portrait("unknown"), &text(k, v)) {
                menu::status("An IAA agent texted you. Open Messages in VC Network.");
            }
        }
        if s.said.as_ref().is_some_and(|x| now >= x.1) {
            s.said = None;
        }
        // (Far: anything he stands at goes first.)
        shopprompt::offer(Source::Stranger, s.said.as_ref().map(|x| (45.0, x.0.clone())));
        let on = matches!(s.kept.step, Step::Run(_) | Step::Away);
        // (Not while the bribes or the hurricane hold it: they put back what
        // they found, which may be this five.)
        if !on && CEILING.load(Ordering::Relaxed) >= 0 && !super::bribes::left_alone() {
            let was = CEILING.swap(-1, Ordering::Relaxed);
            call(image + SET_MAX_WANTED, &[was as u32 as u64]);
            tracing::info!("stranger: the highest wanted level is the game's own again: {was}");
        }
        if !s.wants && !on {
            return;
        }
        let me = call(original, &[]);
        let me: Entity = [me[0], me[1]];
        if me == [0; 2] {
            return;
        }
        let yes = |a: Addr, cells: &[u64]| image + a != 0 && call(image + a, cells)[0] & 0xff != 0;
        let down = yes(DEAD_OR_DYING, &[me[0], me[1], 1]) || yes(BEING_ARRESTED, &[me[0], me[1], 1]) || yes(PED_BEING_ARRESTED, &me);
        let story = crate::shopweather::story_now(image);
        if std::mem::take(&mut s.wants) {
            let why = if story {
                Some("Not during a story mission.")
            } else if crate::shopweather::wild() {
                Some("Not in the hurricane. No police come.")
            } else if super::bribes::left_alone() {
                Some("The police are paid to leave you alone. Wait till that is over.")
            } else if down {
                Some("Not now.")
            } else if call(image + GET_WANTED, &me)[0] as i32 > 0 {
                // (Five stars he had already would be five at once.)
                Some("Lose the cops first, then tell them you're ready.")
            } else {
                None
            };
            if let Some(why) = why {
                // (As if not sent.)
                s.kept.log.pop();
                menu::status(why);
                s.said = Some((why.into(), now + 6_000));
                return;
            }
            s.begin(now);
            if CEILING.load(Ordering::Relaxed) < 0 {
                CEILING.store((call(image + GET_MAX_WANTED, &[])[0] as i32).max(0), Ordering::Relaxed);
            }
        }
        if down {
            s.fail(now);
            return;
        }
        if story {
            return;
        }
        // (Kept up: a script of the game's may set it too.)
        if now >= s.hold_at && !super::bribes::left_alone() {
            s.hold_at = now + 1_000;
            call(image + SET_MAX_WANTED, &[STARS as u64]);
        }
        let mut stars = call(image + GET_WANTED, &me)[0] as i32;
        if stars > STARS {
            call(image + SET_WANTED, &[me[0], me[1], STARS as u64]);
            let now_has = call(image + GET_WANTED, &me)[0] as i32;
            tracing::info!("stranger: wanted level {stars} held at {STARS}: {now_has}");
            stars = now_has;
        }
        if s.kept.step == Step::Away {
            if stars == 0 {
                let all = s.paid(now);
                crate::shopbank::put(all as i64, "Wire transfer");
            }
            return;
        }
        // (At five once more, so that the last ones are in it.)
        if now >= s.look_at || stars >= STARS {
            s.look_at = now + LOOK_MS;
            count(image, me, s, now);
        }
        if stars >= STARS {
            s.tally(now);
            return;
        }
        s.was_up |= stars > 0;
        if !s.was_up && s.down.cops + s.down.others >= NO_STARS_AFTER {
            s.low_ms += past;
            if s.low_ms >= NO_STARS_MS {
                s.low_ms = 0;
                s.said = Some(("No stars yet. Is Never Wanted on in another mod?".into(), now + 8_000));
                tracing::info!("stranger: {:?} and not one star", s.down);
            }
        }
        s.runs(past, now);
    }
}

/// Who round him is dead by his doing since the last look.
///
/// # Safety
/// As `tick`.
unsafe fn count(image: usize, me: Entity, s: &mut State, now: u64) {
    // SAFETY: by contract, throughout; handles of the ped pool, read now.
    unsafe {
        if image + KILLED_BY == 0 {
            return;
        }
        let him = super::unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
        let car = if image + HIS_VEHICLE == 0 { [0; 2] } else { let c = call(image + HIS_VEHICLE, &[me[0], me[1], 0]); [c[0], c[1]] };
        let my = police::ped_at(image, me);
        for (ped, _, _) in super::people_within(image, him, LOOK_R) {
            if ped == me || s.dead.contains(&ped) {
                continue;
            }
            let dead = call(image + DEAD_OR_DYING, &[ped[0], ped[1], 1])[0] & 0xff != 0;
            // (What he is, is asked while he lives: once each.)
            let cop = match s.people.get(&ped) {
                Some(&c) => c,
                None => {
                    let group = if image + REL_GROUP == 0 { 0 } else { call(image + REL_GROUP, &ped)[0] as u32 };
                    let Some(cop) = police::cop_now(image, ped).map(|c| c || soldier(group)) else { continue };
                    if s.groups.len() < 24 && s.groups.insert(group) {
                        tracing::info!("stranger: somebody of group {group:08x} near him, police {cop}");
                    }
                    s.people.insert(ped, cop);
                    cop
                }
            };
            if !dead {
                continue;
            }
            s.dead.insert(ped);
            // (Who lay there before it began is not counted.)
            if !s.looked {
                continue;
            }
            let by = call(image + KILLED_BY, &ped);
            let by: Entity = [by[0], by[1]];
            let his = by != [0; 2] && (by == me || by == car || my != 0 && police::ped_at(image, by) == my);
            if s.down.cops + s.down.others < 3 || !his && s.dead.len() < 12 {
                tracing::info!("stranger: one down, police {cop}, by {by:x?}: {}", if his { "his" } else { "not his" });
            }
            if his {
                s.took(cop, now);
            }
        }
        s.looked = true;
        if s.people.len() > 600 {
            let dead = &s.dead;
            s.people.retain(|p, _| dead.contains(p));
        }
    }
}

/// The groups of the army and the special police, as the game's data names them.
fn soldier(group: u32) -> bool {
    use crate::shop::joaat;
    const THEM: [u32; 5] = [joaat(b"cop"), joaat(b"army"), joaat(b"swat"), joaat(b"military"), joaat(b"fib")];
    THEM.contains(&group)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told(s: &mut State, now: u64) {
        s.due.sort_by_key(|d| d.0);
        for (_, k, v) in std::mem::take(&mut s.due) {
            s.say(k, v);
        }
        let _ = now;
    }

    #[test]
    fn they_write_the_day_after_all_three_and_it_goes_round() {
        let mut s = fresh(NEW);
        s.epoch = 100 * A_DAY;
        s.clock(0);
        s.kept.jobs = 0b011;
        s.clock(0);
        assert!(s.kept.step == Step::Quiet && s.kept.rest == 0);
        s.kept.jobs = ALL_JOBS;
        s.clock(0);
        assert_eq!((s.kept.step, s.kept.rest), (Step::Quiet, 101 * A_DAY));
        s.epoch = 101 * A_DAY;
        s.clock(0);
        assert_eq!(s.kept.step, Step::Hello);
        // (Nothing to answer before they wrote.)
        s.sent(WHO, 0);
        assert_eq!(s.kept.step, Step::Hello);
        for (reply, then) in [(WHO, Step::Relax), (RELAX, Step::Asked), (YES, Step::Told)] {
            told(&mut s, 0);
            s.sent(NO + 40, 0);
            s.sent(reply, 0);
            assert_eq!(s.kept.step, then);
        }
        told(&mut s, 0);
        assert!(s.kept.log.contains(&(MONEY, 5_000_000)) && text(MONEY, 5_000_000).contains("$5,000,000"));
        s.sent(READY, 0);
        assert!(s.wants);
        s.wants = false;
        s.begin(0);
        told(&mut s, 0);
        // Ten minutes and no five stars: nothing, and he can begin again.
        let mut n = 0;
        while !s.runs(1_000, 0) {
            n += 1;
        }
        assert_eq!((n, s.kept.step, s.kept.paid), (599, Step::Told, 0));
        told(&mut s, 0);
        assert_eq!(s.kept.log.last().unwrap().0, STOPPED);
        s.begin(0);
        told(&mut s, 0);
        s.down = Down { cops: 4, others: 7 };
        s.tally(0);
        assert!(s.kept.step == Step::Away && s.said.as_ref().unwrap().0.contains("Final score $107,000"));
        assert!(!s.runs(1_000_000, 0) && s.kept.step == Step::Away);
        told(&mut s, 0);
        assert_eq!(s.paid(0), 5_000_000 + 107_000);
        told(&mut s, 0);
        assert_eq!(text(N_DOWN, s.kept.log.last().unwrap().1), "4 police and soldiers, 7 others");
        // Three days, then for less.
        s.epoch += 3 * A_DAY - 1;
        s.clock(0);
        assert_eq!(s.kept.step, Step::Quiet);
        s.epoch += 1;
        s.clock(0);
        assert_eq!(s.kept.step, Step::Less);
        told(&mut s, 0);
        assert_eq!(s.kept.log.last().unwrap().0, ANOTHER);
        // Why it is less, once.
        s.sent(LESS, 0);
        told(&mut s, 0);
        assert!(s.kept.step == Step::Asked && s.kept.log.contains(&(LESS, 5_000_000)) && s.kept.log.last() == Some(&(COPS, 10_000)));
        // A score run: only the police count, and quick ones more.
        s.begin(0);
        for (cop, at) in [(true, 0), (false, 1_000), (true, 7_000), (true, 9_000), (true, 30_000)] {
            s.took(cop, at);
        }
        assert_eq!((s.bonus(), s.pay(), s.streak), (70_000, 0, 1));
        for at in 31..60 {
            s.took(true, at * 1_000);
        }
        assert_eq!((s.bonus(), s.streak), (500_000, STREAK));
        s.score = 70_000;
        assert_eq!((s.paid(0), s.kept.best, s.badges()), (70_000, 70_000, false));
        told(&mut s, 0);
        // Then the others, with the best night told.
        s.epoch = s.kept.rest;
        s.clock(0);
        told(&mut s, 0);
        assert_eq!((s.kept.step, s.kept.log.last(), s.worded(YES)), (Step::Asked, Some(&(BEST, 70_000)), COLD));
        assert!(s.kept.log.contains(&(CROWD, 1_001)) && text(CROWD, 1_001).contains("$1,000 each"));
        s.sent(COLD, 0);
        assert!(s.kept.step == Step::Told && s.due[0].1 == POLITICS);
        told(&mut s, 0);
        // A no, and a death: two days.
        s.sent(NO, 0);
        told(&mut s, 0);
        assert_eq!((s.kept.step, s.kept.rest), (Step::Quiet, s.epoch + AGAIN));
        s.begin(0);
        s.fail(0);
        assert_eq!((s.kept.step, s.kept.rest, s.kept.paid), (Step::Quiet, s.epoch + AGAIN, 2));
        // An older save, its clock far behind.
        told(&mut s, 0);
        s.epoch = 5 * A_DAY;
        s.clock(0);
        assert!(s.kept.rest <= 8 * A_DAY);
    }

    #[test]
    fn the_bonus_has_an_end() {
        assert_eq!(Down { cops: 2, others: 3 }.bonus(25_000, 1_000), 53_000);
        assert_eq!(Down { cops: 5_000, others: 3 }.bonus(25_000, 1_000), MOST_BONUS);
    }

    #[test]
    fn it_is_kept_with_the_save() {
        let same = |a: &Kept, b: &Kept| (a.jobs, a.paid, a.rest, a.best, a.step, a.unread, a.log.clone()) == (b.jobs, b.paid, b.rest, b.best, b.step, b.unread, b.log.clone());
        restore(&[]);
        assert!(save_lines().is_empty());
        with(|s| s.kept = Kept { jobs: 7, paid: 2, rest: 88, best: 9, step: Step::Asked, unread: 1, log: vec![(HI, 0), (WHO, 0), (MONEY, 5)] });
        let lines = save_lines();
        let k = parse(&lines);
        assert!(with(|s| same(&s.kept, &k)));
        // A run that was on can be begun again, and nothing to answer is lost.
        with(|s| s.kept.step = Step::Run(5_000));
        assert_eq!(parse(&save_lines()).step, Step::Told);
        with(|s| (s.kept.step, s.kept.paid, s.kept.log) = (Step::Asked, 0, vec![(HI, 0), (RELAX, 0)]));
        let lines = save_lines();
        restore(&lines);
        assert_eq!(with(|s| s.kept.log.iter().map(|l| l.0).collect::<Vec<_>>()), [HI, RELAX, WANTS, BACK, MONEY]);
        let lines = save_lines();
        restore(&lines);
        assert_eq!(with(|s| s.kept.log.len()), 5);
        restore(&[]);
    }

    #[test]
    fn every_text_fits() {
        for k in (WHO..=COLD).chain(HI..=READY_WHEN) {
            for v in 0..6 {
                let t = text(k, v + 10_000_000);
                assert!(!t.is_empty() && t.len() <= 80 && t.is_ascii(), "{t}");
            }
        }
    }
}
