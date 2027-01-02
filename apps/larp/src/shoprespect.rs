//! Respect, as in San Andreas (the owner, 2027-01-01: "add a reputation", "like
//! gta san andreas respect", "brian big mission unlocks once you made money").
//! What his business makes brings it, and jobs bring some of their own; who dies
//! with his bag loses a tenth of it. With more of it buyers pay better, want
//! more at once and talk to him another way, fewer of them try to rob him, and
//! more of them are police. Brian tells of his big jobs once he is a Soldier
//! ("unlock brian big missions at soldier", "make ranks harder to achieve").
//!
//! Kept with the save: `respect has <dollars' worth> made <dollars> open <0|1>`.

use crate::modsave::{field, tagged};
use crate::shopconfig::{self, K};
use crate::shopprompt::{self, Source};
use larp_hle::settings::shop::alleylist::{RANKS, rank_of};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard};

/// What it takes for all of it, in dollars made (2,000,000 till dev392).
const TOP: u64 = 6_000_000;
/// Brian's big jobs are for this rank and up, and stay once he had it.
const SOLDIER: usize = 2;
/// The jobs bring this much, whatever they pay: a big one pays as much as half
/// the climb.
const A_RUN: u64 = 30_000;
const A_HIT: u64 = 20_000;
const A_BIG_JOB: u64 = 150_000;
/// A robber put down.
pub(super) const ROBBER_DOWN: u64 = 5_000;
/// Between two lines of it, and after what was just said of the money.
const SAYS_MS: u64 = 6_500;
/// How long one is on the screen, and how long it waits for its turn there.
const SEEN_MS: u64 = 5_000;
const WAITS_MS: u64 = 60_000;
/// Farther than any place's prompt (shopprompt::offer): those come first.
const BEHIND: f32 = 48.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Kept {
    has: u64,
    made: u64,
    /// Brian's big jobs are open to him for good.
    open: bool,
}

#[derive(Default)]
struct State {
    kept: Kept,
    /// What was last said of it, in percent, and whether the big jobs were open.
    told: u32,
    told_open: bool,
    due: VecDeque<String>,
    next: u64,
    /// On the screen now, from when it was first seen there, and till when it
    /// waits for a nearer thing's prompt to go.
    said: Option<Said>,
}

struct Said {
    text: String,
    seen: Option<u64>,
    waits: u64,
}

impl Said {
    /// Whether it has been read, or waited too long.
    fn over(&mut self, now: u64, shows: bool) -> bool {
        if shows && self.seen.is_none() {
            self.seen = Some(now);
        }
        self.seen.map_or(now >= self.waits, |t| now >= t + SEEN_MS)
    }
}

static STATE: Mutex<State> = Mutex::new(State { kept: Kept { has: 0, made: 0, open: false }, told: 0, told_open: false, due: VecDeque::new(), next: 0, said: None });
/// In percent, for those who can't wait.
#[cfg(not(test))]
static PERCENT: AtomicU32 = AtomicU32::new(0);
#[cfg(test)]
thread_local!(static PERCENT: AtomicU32 = const { AtomicU32::new(0) });

/// The tests run side by side: each has its own, so one's sale changes no
/// other's prices.
#[cfg(not(test))]
fn with_percent<T>(f: impl FnOnce(&AtomicU32) -> T) -> T {
    f(&PERCENT)
}

#[cfg(test)]
fn with_percent<T>(f: impl FnOnce(&AtomicU32) -> T) -> T {
    PERCENT.with(f)
}

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Quick at first, then slower.
fn share(has: u64) -> u32 {
    ((has.min(TOP) as f64 / TOP as f64).sqrt() * 100.0 + 1e-6) as u32
}

/// Whether he has it on (Settings). Off, it still counts, unseen.
fn on() -> bool {
    shopconfig::int(K::RESPECT_ON) != 0
}

/// 0 with the ranks off.
pub(crate) fn percent() -> u32 {
    if on() { with_percent(|p| p.load(Ordering::Relaxed)) } else { 0 }
}

fn rank(percent: u32) -> &'static str {
    RANKS[rank_of(percent)].1
}

/// What money in the bank under this name is worth in respect; None: it is not
/// of the business (shopbank.rs tells of all that comes in).
fn of(what: &str, amount: u64) -> Option<u64> {
    Some(match what {
        "Street deal" | "La Casita" | "Meth lab" | "Acid Lab" | "Cartel transfer" | "Drug flight" => amount,
        // (A big job brings millions; a run of his is not near that.)
        "Brian's run" | "Fence, Brian's job" => if amount >= 300_000 { A_BIG_JOB } else { A_RUN },
        "Assassination" => A_HIT,
        "Wire transfer" => A_BIG_JOB,
        _ => return None,
    })
}

impl Kept {
    /// Those of a Soldier are kept, whatever he loses later.
    fn opens(&mut self) {
        self.open |= rank_of(share(self.has)) >= SOLDIER;
    }

    /// Of a save from before: about what he must have by now.
    fn before(lines: &[String]) -> Kept {
        let deals = tagged(lines, "alley").find(|w| w.first() == Some(&"s")).and_then(|w| field::<u64>(&w, "deals")).unwrap_or(0).min(200);
        let pete = tagged(lines, "pete").next().unwrap_or_default();
        let runs = pete.get(5).and_then(|n| n.parse::<u64>().ok()).unwrap_or(0).min(50);
        let big = pete.iter().find_map(|w| w.strip_prefix("o=")?.parse::<u64>().ok()).unwrap_or(0).min(3);
        let has = deals * 3_000 + runs * A_RUN + big * A_BIG_JOB;
        Kept { has, made: has, open: big > 0 }
    }
}

impl State {
    fn sets(&mut self) {
        with_percent(|p| p.store(share(self.kept.has), Ordering::Relaxed));
    }

    fn gains(&mut self, n: u64) {
        self.kept.has = (self.kept.has + n).min(TOP);
        self.kept.opens();
        self.sets();
    }

    /// What there is to say since the last time.
    fn news(&mut self, open: bool, ranks: bool) {
        let p = share(self.kept.has);
        if !ranks {
            self.told = p;
        }
        if p != self.told {
            let (was, is) = (rank(self.told), rank(p));
            self.due.push_back(match (p > self.told, was == is) {
                (true, true) => format!("Respect +   {p}%"),
                (true, false) => format!("Respect +   {p}%. They call you {} now.", named(is)),
                (false, _) => format!("Respect -   {p}%. You're {} now.", named(is)),
            });
            self.told = p;
        }
        if open && !self.told_open {
            self.due.push_back("Word got around about you. Text Brian and ask for a big job.".into());
        }
        self.told_open = open;
    }
}

fn named(rank: &str) -> String {
    format!("{} {rank}", if rank.starts_with(|c: char| "AEIOU".contains(c)) { "an" } else { "a" })
}

/// Money came in under this name.
pub(crate) fn earned(what: &str, amount: i64) {
    let Some(n) = u64::try_from(amount).ok().and_then(|a| of(what, a)) else { return };
    let mut s = state();
    s.kept.made = s.kept.made.saturating_add(amount.unsigned_abs());
    s.gains(n);
    tracing::info!("respect: {what} {amount}: {:?}, {}%", s.kept, share(s.kept.has));
}

pub(super) fn gains(n: u64) {
    state().gains(n);
}

/// He went down with the bag.
pub(super) fn loses() {
    let mut s = state();
    s.kept.has -= s.kept.has / 10;
    s.sets();
    tracing::info!("respect: the bag is lost: {:?}", s.kept);
}

/// Whether Brian tells him of his big jobs.
pub(super) fn big_jobs() -> bool {
    opened(&state().kept)
}

fn opened(k: &Kept) -> bool {
    k.open || shopconfig::int(K::BIG_JOBS_AT_SOLDIER) == 0
}

/// "Soldier, respect 34%"; no name with the ranks off.
pub(super) fn standing() -> (&'static str, u32) {
    let p = percent();
    (if on() { rank(p) } else { "" }, p)
}

/// For the bar on the screen (phonemod-hle overlay/respectbar.rs).
pub(super) fn on_screen(now: u64) {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    if now < NEXT.load(Ordering::Relaxed) || !crate::modsave::ready() || !on() || shopconfig::int(K::RESPECT_ON_SCREEN) == 0 {
        return;
    }
    NEXT.store(now + 300, Ordering::Relaxed);
    let p = percent();
    larp_hle::overlay::respectbar::set(rank_of(p), p);
}

/// What a buyer pays for it, in hundredths: up to a fifth more.
pub(super) fn pays() -> u32 {
    100 + percent() / 5
}

/// The most anyone wants at once, in grams; the biggest come to those with a
/// name.
pub(super) fn most() -> u32 {
    sizes(on(), percent())
}

/// (As it was before there were ranks, with them off.)
fn sizes(ranks: bool, percent: u32) -> u32 {
    match percent {
        _ if !ranks => u32::MAX,
        0..10 => 57,
        10..25 => 84,
        _ => u32::MAX,
    }
}

/// Of 100 who write, the police and the robbers, where `risk` of each was.
pub(super) fn bad_ones(risk: u32) -> [u32; 2] {
    [risk + percent() / 12, risk * (200 - percent()) / 200]
}

pub(crate) fn save_lines() -> Vec<String> {
    let k = state().kept;
    vec![format!("respect has {} made {} open {}", k.has, k.made, u8::from(k.open))]
}

fn parse(lines: &[String]) -> Kept {
    let mut k = match tagged(lines, "respect").next() {
        Some(w) => Kept { has: field::<u64>(&w, "has").unwrap_or(0).min(TOP), made: field(&w, "made").unwrap_or(0), open: field::<u8>(&w, "open") == Some(1) },
        None => Kept::before(lines),
    };
    k.opens();
    k
}

pub(crate) fn restore(lines: &[String]) {
    let mut s = state();
    *s = State { kept: parse(lines), ..State::default() };
    (s.told, s.told_open) = (share(s.kept.has), opened(&s.kept));
    s.sets();
}

/// Says what changed, a while after the money's own line. On the script thread.
pub(crate) fn tick() {
    let now = crate::shop::now_ms();
    let Ok(mut s) = STATE.try_lock() else { return };
    if let Some(said) = &mut s.said {
        let over = said.over(now, shopprompt::shows(Source::Respect));
        let line = (!over).then(|| (BEHIND, said.text.clone()));
        if over {
            s.said = None;
            s.next = now + 1_500;
        }
        drop(s);
        shopprompt::offer(Source::Respect, line);
        return;
    }
    if now < s.next || !crate::modsave::ready() {
        return;
    }
    if let Some(text) = s.due.pop_front() {
        s.said = Some(Said { text: text.clone(), seen: None, waits: now + WAITS_MS });
        drop(s);
        larp_hle::settings::shop::status(text);
        return;
    }
    s.next = now + 500;
    let open = opened(&s.kept);
    s.news(open, on());
    if !s.due.is_empty() {
        s.next = now + SAYS_MS;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_grows_quickly_then_slowly() {
        assert_eq!([0, 60_000, 375_000, 1_500_000, TOP, 9 * TOP].map(share), [0, 10, 25, 50, 100, 100]);
        assert_eq!([0, 9, 10, 25, 64, 90, 100].map(rank), ["Prospect", "Prospect", "Runner", "Soldier", "Supplier", "Kingpin", "Kingpin"]);
        assert_eq!((of("Street deal", 900), of("Brian's run", 31_000), of("Brian's run", 1_000_000), of("House sold", 5)), (Some(900), Some(A_RUN), Some(A_BIG_JOB), None));
    }

    /// The page in Underworld says what the code does.
    #[test]
    fn the_ranks_bring_what_their_page_says() {
        assert_eq!(RANKS.len(), larp_gpu::phonescreen::RESPECT_RANKS);
        for (from, name, says) in RANKS {
            with_percent(|p| p.store(from, Ordering::Relaxed));
            let size = if rank_of(from) == SOLDIER { "Big jobs".to_owned() } else if most() == u32::MAX { "Any size".to_owned() } else { format!("{}g at most", most()) };
            assert!(says.contains(&size), "{name}");
            assert!(pays() == 100 || says.contains(&format!("+{}% pay", pays() - 100)), "{name}");
        }
        with_percent(|p| p.store(0, Ordering::Relaxed));
    }

    #[test]
    fn it_is_kept_and_an_old_save_gets_what_he_did() {
        let lines = |l: &[&str]| l.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert_eq!(parse(&lines(&["respect has 125000 made 90000 open 0"])), Kept { has: 125_000, made: 90_000, open: false });
        // A new game.
        assert_eq!(parse(&[]), Kept::default());
        assert!(!parse(&lines(&["respect has 374000 made 900000 open 0"])).open && parse(&lines(&["respect has 375000 made 375000 open 0"])).open);
        // Once open they stay so.
        let mut s = State::default();
        s.gains(375_000);
        s.kept.has -= 100_000;
        s.gains(0);
        assert!(s.kept.open && rank(share(s.kept.has)) == "Runner");
        with_percent(|p| p.store(0, Ordering::Relaxed));
        let old = parse(&lines(&["alley s on 1 next 2 last 49 deals 5 not 1", "pete 0 0 0 0 0 2 0 3 p=1 o=11 t=7"]));
        assert_eq!(old, Kept { has: 5 * 3_000 + 2 * A_RUN + 3 * A_BIG_JOB, made: 525_000, open: true });
    }

    #[test]
    fn a_line_waits_till_it_was_seen() {
        let said = || Said { text: String::new(), seen: None, waits: 60_000 };
        // Beside a seller his prompt shows first.
        let mut s = said();
        assert!(!s.over(0, false) && !s.over(20_000, false) && !s.over(21_000, true) && !s.over(25_900, false));
        assert!(s.over(26_000, true));
        assert!(!said().over(59_999, false) && said().over(60_000, false));
    }

    #[test]
    fn with_the_ranks_off_nobody_hears_of_them() {
        assert_eq!([sizes(false, 0), sizes(true, 0), sizes(true, 25)], [u32::MAX, 57, u32::MAX]);
        let mut s = State::default();
        s.kept.has = 1_500_000;
        s.news(true, false);
        assert_eq!((s.due.len(), s.told), (1, 50));
        // On again: only what comes from now on.
        s.news(true, true);
        assert_eq!(s.due.len(), 1);
    }

    #[test]
    fn he_is_told_once() {
        let mut s = State::default();
        s.news(false, true);
        assert!(s.due.is_empty());
        s.kept.has = 60_000;
        s.news(false, true);
        s.news(false, true);
        assert_eq!(s.due, ["Respect +   10%. They call you a Runner now."]);
        s.kept.has = 30_000;
        s.news(true, true);
        s.news(true, true);
        assert_eq!(s.due.len(), 3);
        assert_eq!(s.due[1], "Respect -   7%. You're a Prospect now.");
    }
}
