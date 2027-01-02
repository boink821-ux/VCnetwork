//! Bribes (owner, 2026-12-12: "Bribes you can pay to remove your wanted
//! level and also pay to have the cops ignore you for 5 minutes so you don't
//! get wanted"). Two rows on PandaMart's Bribes tab:
//! - Clear wanted level: the wanted level gone at once, $5,000 for one star,
//!   doubling a star. CLEAR_PLAYER_WANTED_LEVEL resets the ped's wanted
//!   state, the search included (CptnTrainer's clear: the native after the
//!   level set; shopphotos.rs uses it).
//! - Police look away: for 5 real minutes the wanted ceiling is 0, the police
//!   ignore the player and any level is cleared each tick; the old ceiling is
//!   put back exactly at the end. $25,000. Not while wanted. Not saved: a
//!   load ends it (the game starts its own wanted state afresh then).
//!
//! Neither is offered while the title shows its own mission objective (the
//! bodyguards' check, shophud.rs), so a mission's police are left alone.
//! Charges through shopmoney, exact.
//!
//! Test switches: `LARP_BRIBES_ASK=clear@w<s>|look@w<s>|...` asks as the
//! phone would; `LARP_BRIBES_WANTED=<stars>@w<s>` raises the wanted level (a
//! test of the clear); `LARP_BRIBES_MINUTES=<m>` shortens the look-away.

use crate::modaddr::Addr;
use crate::shopconfig::{self as cfg, K};
use crate::shopmoney::{Ask, money};
use crate::shopprompt::Source;
use larp_hle::settings::shop as menu;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::{call, unplace};

/// GET_PLAYER_WANTED_LEVEL (ped 2) -> i32.
pub(super) const GET_WANTED: Addr = Addr(0x3e8_85a0);
/// CLEAR_PLAYER_WANTED_LEVEL (ped 2).
const CLEAR_WANTED: Addr = Addr(0x3e8_3400);
/// SET_PLAYER_WANTED_LEVEL (ped 2, level): the test switch's raise.
const SET_WANTED: Addr = Addr(0x3e9_1db0);
/// SET_MAX_WANTED_LEVEL (int) and GET_MAX_WANTED_LEVEL ().
const SET_MAX_WANTED: Addr = Addr(0x3e9_0b70);
const GET_MAX_WANTED: Addr = Addr(0x3e8_6760);
/// SET_POLICE_IGNORE_PLAYER (ped 2, bool) (vise: toggles CWanted+0x10 bit 11).
pub(super) const POLICE_IGNORE: Addr = Addr(0x3e9_0ff0);
/// GET_INVENTORY_ID_FROM_PED (ped 2): the money's inventory.
pub(super) const INVENTORY_ID_FROM_PED: Addr = Addr(0x3e8_a2d0);

/// The rows' keys ("BR").
pub(crate) const CLEAR: u32 = 0x4252_0001;
pub(crate) const LOOK: u32 = 0x4252_0002;
/// "add the option to bond out of jail on grifer and grifts" (the owner,
/// 2027-01-02): Leonida Law's cell (shoplaw.rs); only there with that mod.
pub(crate) const BOND: u32 = 0x4252_0003;
/// The time to get away after a paid clear (the lead, 2026-12-12 19:40).
/// (shopconfig's `clear_wanted_grace_seconds`.)
fn grace_secs() -> u64 {
    cfg::int(K::CLEAR_GRACE_SECONDS) as u64
}

/// GET_ENTITY_COORDS (entity 2, bool) -> a place.
const GET_COORDS: Addr = Addr(0x3c0_9d00);

/// LAW::GET_WANTED_SCORE (ped 2) -> i32: the wanted state's score (+0x5f28,
/// beside the level at +0x5f2c; the title's own read). Logged with the level:
/// runs 767 and 776 showed a red star and a red map after a clear while the
/// level read 0.
const GET_WANTED_SCORE: Addr = Addr(0x3e8_8620);
/// LAW::_GET_WANTED_INCIDENT_FOR_PED (ped 2, i32, bool) -> incident id, and
/// LAW::_DISCARD_CRIMES_OF_PED (ped 2) [vise: estimate low]: the red star and
/// red map that stay after a clear (runs 767, 776) may be an open incident;
/// LARP_BRIBES_DISCARD=1 discards his crimes after a paid clear (a test).
const INCIDENT_FOR_PED: Addr = Addr(0x3e8_8160);
const DISCARD_CRIMES: Addr = Addr(0x3e8_3c20);
/// vise's "wipe all heat and ID" order (design\VISE-UPDATE-2026-12-12.md 2, lead
/// 5), done at every paid clear: LAW::_CLEAR_CRIME_RECORD_FOR_PED (ped, true),
/// _ABSOLVE_PED_CRIMES (ped, 0, handle 0), _ABSOLVE_PED_FROM_WITNESSES (ped,
/// 0, true), _ABSOLVE_PED_RECOGNITION (ped, 0, handle 0), then
/// _END_LAW_RESPONSE_FOR_PED (ped): the owner's play, a level back 1.5 s after
/// a paid clear during a guard fight.
const CLEAR_RECORD: Addr = Addr(0x3e8_2fa0);
const ABSOLVE_CRIMES: Addr = Addr(0x3c0_40e0);
const ABSOLVE_WITNESSES: Addr = Addr(0x3c0_4150);
const ABSOLVE_RECOGNITION: Addr = Addr(0x3c0_41b0);
const END_LAW_RESPONSE: Addr = Addr(0x3e8_24f0);
/// LAW::_SET_WANTED_ACTION_IGNORED_FOR_PED (ped, b): his actions bring no
/// stars; on while a clear's time to get away, the look-away
/// holds (vise sets it each tick on the player).
const ACTION_IGNORED: Addr = Addr(0x3e9_1860);
/// No police, ambulance or fire engine comes in the hurricane (the owner,
/// 2026-12-30: "emergency services shoudlnt work while hurricane is in
/// effect"): SET_CREATE_RANDOM_COPS (on), and two unnamed ones (stop) that set
/// bit 6 and bit 5 of the flags at 0xa1e8940, which the title tests before it
/// makes a medical (0x2f48e92) or a fire incident (0x1c39233).
const RANDOM_COPS: Addr = Addr(0x4bd_5f60);
const NO_MEDICS: Addr = Addr(0x3e9_0930);
const NO_FIRE_CREWS: Addr = Addr(0x3e9_0630);
/// Set again this often (a mission or a load may take it back): each call
/// holds the game up a little in the storm.
const STORM_AGAIN_MS: u64 = 2_000;
/// Whether ACTION_IGNORED is on now (set off once when nothing holds).
static IGNORED_ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// He takes a vehicle our driver has just brought (shopdepot.rs): no crime.
/// Only if he was not wanted when it began; a level he had stays.
static CAR_HOLD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static CAR_ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub(super) fn car_hold(on: bool) {
    CAR_HOLD.store(on, std::sync::atomic::Ordering::Relaxed);
}

pub(super) const IN_ANY_VEHICLE: Addr = Addr(0x4bf_5e90);
/// The look-away's price and length (shopconfig's).
pub(crate) fn look_price() -> u32 {
    cfg::money(K::LOOK_PRICE)
}
fn look_minutes_set() -> u64 {
    cfg::int(K::LOOK_MINUTES) as u64
}

/// Clearing `stars`: $5,000 for one, doubling a star (shopconfig's first
/// star and step).
pub(crate) fn clear_price(stars: i32) -> u32 {
    let step = cfg::get(K::CLEAR_STEP_PERCENT) / 100.0;
    if stars <= 0 { 0 } else { (cfg::get(K::CLEAR_FIRST_STAR) * step.powi(stars.min(6) - 1)).round().min(1e9) as u32 }
}

/// "double", "the same", "three times as much", "50 % more": each star
/// more against the one before.
fn step_text() -> String {
    match cfg::int(K::CLEAR_STEP_PERCENT) {
        100 => "the same".into(),
        200 => "double".into(),
        s if s % 100 == 0 => format!("{} times as much", cfg::word(s / 100)),
        s => format!("{} % more", s - 100),
    }
}

pub(crate) fn is_ours(key: u32) -> bool {
    key == CLEAR || key == LOOK || key == BOND
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Job {
    Clear { stars: i32, price: u32 },
    Look,
}

#[path = "shopairport.rs"]
mod airport;

struct State {
    airport: airport::Pass,
    started: Instant,
    /// The wanted level and the title's objective, as last read.
    stars: i32,
    objective: bool,
    asked: Option<u32>,
    job: Option<(u64, Job)>,
    /// The look-away: when it ends, and the ceiling to put back.
    look: Option<(Instant, i32)>,
    lines: Vec<String>,
    line: Option<(String, Instant)>,
    asks: Vec<(String, u64, bool)>,
    raises: Vec<(i32, u64, bool)>,
    hook_at: u64,
    /// After a paid clear, GRACE_SECS to get away: until then the ceiling is
    /// 0, the police ignore him and a level coming back is cleared (run 767:
    /// a forced level came back 10 s on; the owner's play 19:23: during his
    /// guards' fight 2 stars came back 1.5 s after a paid clear, then 3).
    /// The ceiling to put back (-1: the look-away's to keep).
    grace: Option<(Instant, i32)>,
    /// The hurricane: the ceiling to put back, and when all is set again.
    storm: Option<(i32, u64)>,
    score: i32,
    incident: i32,
    /// What a bond could be paid with, while there is one.
    has: Option<i64>,
}

impl State {
    fn new() -> Self {
        let parse = |name: &str| -> Vec<(String, u64)> {
            super::switch(name).map_or_else(Vec::new, |v| {
                v.split('|').filter_map(|p| p.split_once('@').and_then(|(a, t)| Some((a.trim().to_owned(), (t.trim().trim_start_matches('w').parse::<f64>().ok()? * 1000.0) as u64)))).collect()
            })
        };
        State {
            airport: airport::Pass::default(),
            started: Instant::now(),
            stars: 0,
            objective: false,
            asked: None,
            job: None,
            look: None,
            lines: Vec::new(),
            line: None,
            asks: parse("LARP_BRIBES_ASK").into_iter().map(|(a, t)| (a, t, false)).collect(),
            raises: parse("LARP_BRIBES_WANTED").into_iter().filter_map(|(a, t)| Some((a.parse().ok()?, t, false))).collect(),
            hook_at: 0,
            grace: None,
            storm: None,
            score: 0,
            incident: 0,
            has: None,
        }
    }
    fn ms(&self) -> u64 {
        self.started.elapsed().as_millis() as u64
    }
    fn say(&mut self, line: String) {
        tracing::info!("bribes: line: {line}");
        menu::status(line.clone());
        self.lines.push(line);
    }
    fn look_minutes() -> u64 {
        super::switch("LARP_BRIBES_MINUTES").and_then(|v| v.trim().parse().ok()).unwrap_or_else(look_minutes_set)
    }
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

/// The rows for the catalogue.
pub(crate) fn rows() -> Vec<menu::Entry> {
    vec![
        menu::Entry { key: CLEAR, name: "  Clear wanted level".to_owned() },
        menu::Entry { key: LOOK, name: "  Police look away".to_owned() },
        menu::Entry { key: BOND, name: "  Bond out of jail".to_owned() },
    ]
}

/// The phone's name and text for row `key`.
pub(crate) fn detail(key: u32) -> Option<(String, String)> {
    match key {
        CLEAR => Some(("Clear wanted level".to_owned(), format!("Your wanted level is withdrawn, and the police leave you alone for {}. The fee is {} for one star, {} for each star more.", cfg::count(grace_secs() as i64, "second", "seconds"), money(i64::from(clear_price(1))), step_text()))),
        LOOK => Some(("Police look away".to_owned(), format!("For {} the police are otherwise engaged: they ignore you and you cannot become wanted. Not available while you are wanted.", cfg::count(look_minutes_set() as i64, "minute", "minutes")))),
        BOND => Some(("Bond out of jail".to_owned(), "Locked up at the Hamlet police station? We pay your bond and you walk out the front door. The bond goes up with every star you had.".to_owned())),
        _ => None,
    }
}

/// The bond's row, by what Leonida Law says he owes, and what he can pay with.
fn bond_row(due: i64, has: Option<i64>) -> menu::Live {
    let button = || Some("Bond out of jail".to_owned());
    match due {
        0 => menu::Live { button: button(), tag: Some("Not in jail".into()), disabled: true, lines: vec!["You are not in jail.".into()], ..Default::default() },
        d if d < 0 => menu::Live { button: button(), tag: Some("Paying".into()), disabled: true, lines: vec!["Your bond is being paid.".into()], ..Default::default() },
        d if has.is_some_and(|h| h < d) => menu::Live { button: button(), price: Some(money(d)), tag: Some("Not enough money".into()), disabled: true, lines: vec!["You can't pay this bond. Wait in the cell, or find another way out.".into()], ..Default::default() },
        d => menu::Live { button: Some(larp_i18n::tr_args("Pay {0}", &[&money(d)])), price: Some(money(d)), lines: vec!["You are in a cell at the Hamlet police station.".into()], ..Default::default() },
    }
}

#[test]
fn a_bond_only_in_the_cell_and_with_the_money() {
    let of = |due, has| {
        let l = bond_row(due, has);
        (l.disabled, l.tag.unwrap_or_default(), l.price.unwrap_or_default())
    };
    assert_eq!(of(0, Some(5)), (true, "Not in jail".into(), String::new()));
    assert_eq!(of(-1, Some(5)).1, "Paying");
    assert_eq!(of(10_000, Some(9_999)).1, "Not enough money");
    assert_eq!(of(10_000, Some(10_000)), (false, String::new(), "$10,000".into()));
    assert_eq!(of(10_000, None).0, false);
    assert!(is_ours(BOND) && detail(BOND).is_some() && rows().iter().any(|r| r.key == BOND));
}

/// Another part's line, shown on the screen and the phone in turn.
pub(crate) fn note(line: String) {
    STATE.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(State::new).say(line);
}

/// The rows' live state: the price for the stars now, the time left.
pub(crate) fn live() -> Vec<(u32, menu::Live)> {
    let Ok(g) = STATE.try_lock() else { return Vec::new() };
    let Some(s) = g.as_ref() else {
        return vec![(CLEAR, menu::Live { button: Some("Clear wanted level".into()), disabled: true, tag: Some("Loading".into()), ..Default::default() })];
    };
    // A row that cannot be bought now: its button disabled with a short tag
    // and the reason as a line (the phone shows a disabled button only with
    // a tag: run 767's "You are not wanted." did not show).
    let off = |button: &str, tag: &str, why: &str, price: Option<u32>| menu::Live {
        button: Some(button.into()),
        tag: Some(tag.into()),
        disabled: true,
        lines: vec![why.to_owned()],
        price: price.map(|p| money(i64::from(p))),
        ..Default::default()
    };
    let stars_line = |n: i32| {
        if n <= 0 {
            larp_i18n::tr("Wanted level: none.")
        } else {
            larp_i18n::tr_n("Wanted level: 1 star.", "Wanted level: {0} stars.", n as u64, &[])
        }
    };
    let clear = if s.stars <= 0 {
        off("Clear wanted level", "Not wanted", "You are not wanted.", Some(clear_price(1)))
    } else if s.objective {
        off("Clear wanted level", "Not now", "Not during a mission.", Some(clear_price(s.stars)))
    } else {
        let p = clear_price(s.stars);
        menu::Live { button: Some(larp_i18n::tr_args("Pay {0}", &[&money(i64::from(p))])), price: Some(money(i64::from(p))), lines: vec![stars_line(s.stars)], ..Default::default() }
    };
    let look = match s.look {
        Some((end, _)) => {
            let left = end.saturating_duration_since(Instant::now()).as_secs();
            menu::Live { button: Some("Police look away".into()), price: Some(money(i64::from(look_price()))), disabled: true, tag: Some("Active".into()), lines: vec![larp_i18n::tr_args("Time left: {0}:{1}.", &[&(left / 60).to_string(), &format!("{:02}", left % 60)])], ..Default::default() }
        }
        None if s.storm.is_some() => off("Police look away", "Not now", NO_POLICE, Some(look_price())),
        None if s.stars > 0 => off("Police look away", "Wanted", "Clear your wanted level first.", Some(look_price())),
        None if s.objective => off("Police look away", "Not now", "Not during a mission.", Some(look_price())),
        None => menu::Live { button: Some(larp_i18n::tr_args("Pay {0}", &[&money(i64::from(look_price()))])), price: Some(money(i64::from(look_price()))), ..Default::default() },
    };
    let bond = super::law::bond();
    menu::set_hidden_part("bond", if bond.is_none() { vec![BOND] } else { Vec::new() });
    vec![(CLEAR, clear), (LOOK, look), (BOND, bond_row(bond.unwrap_or(0), s.has))]
}

/// Whether the police leave him alone now, paid for or in the hurricane.
pub(crate) fn left_alone() -> bool {
    STATE.try_lock().is_ok_and(|g| g.as_ref().is_some_and(|s| s.look.is_some() || s.grace.is_some() || s.storm.is_some()))
}

/// A row's button pressed (the phone): handled on the next tick.
pub(crate) fn ask(key: u32) {
    let mut g = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let s = g.get_or_insert_with(State::new);
    if !crate::modsave::ready() {
        menu::status("Nothing done. Wait until the game has loaded.");
        return;
    }
    if key == BOND {
        // (Leonida Law takes the money itself, as it knows the cell.)
        match super::law::bond() {
            Some(d) if d > 0 => {
                tracing::info!("bribes: a bond of {d} asked for on the phone");
                super::law::pay_bond();
                menu::status("Your bond is being paid.");
            }
            _ => menu::status("Nothing done. You are not in jail."),
        }
        return;
    }
    if crate::shoprooms::stranger::on() {
        menu::status("Nothing done. Nobody can call this many police off.");
        return;
    }
    s.asked = Some(key);
}

/// On the shop's hook (the title's script thread, inside a native call):
/// the wanted level read, asks and charges settled, the look-away kept and
/// ended, its lines shown.
pub(crate) fn tick(image: usize, original: usize) {
    if image == 0 || original == 0 {
        return;
    }
    let Ok(mut g) = STATE.try_lock() else { return };
    let s = g.get_or_insert_with(State::new);
    let now = s.ms();
    if now < s.hook_at {
        return;
    }
    s.hook_at = now + if s.job.is_some() { 1 } else { 100 };
    if s.line.as_ref().is_some_and(|l| l.1.elapsed() >= Duration::from_secs(6)) {
        s.line = None;
    }
    if s.line.is_none() && !s.lines.is_empty() {
        s.line = Some((s.lines.remove(0), Instant::now()));
    }
    crate::shopprompt::offer(Source::Bribes, s.line.as_ref().map(|l| (0.0, l.0.clone())));
    if !crate::modsave::ready() || menu::world_ms().is_none() {
        return;
    }
    // SAFETY: on the hook's script thread inside a native call, throughout.
    unsafe {
        let me = call(original, &[]);
        if me[0] == 0 && me[1] == 0 {
            return;
        }
        let stars = call(image + GET_WANTED, &[me[0], me[1]])[0] as u32 as i32;
        let score = call(image + GET_WANTED_SCORE, &[me[0], me[1]])[0] as u32 as i32;
        let incident = call(image + INCIDENT_FOR_PED, &[me[0], me[1], 0, 0])[0] as u32 as i32;
        if stars != s.stars || score != s.score || incident != s.incident {
            tracing::info!("bribes: wanted level {} -> {stars}, score {} -> {score}, incident {} -> {incident}{}", s.stars, s.score, s.incident, if s.look.is_some() { " (the police look away)" } else { "" });
        }
        s.score = score;
        s.incident = incident;
        s.stars = stars;
        s.objective = crate::shophud::title_objective_shows(image);
        s.has = super::law::bond().filter(|&d| d > 0).map(|_| {
            let inventory = call(image + INVENTORY_ID_FROM_PED, &[me[0], me[1]])[0] as u32;
            super::law::could_pay(inventory)
        });
        // (The look-away and a paid clear keep the police off him: nothing then.)
        let left_alone = s.look.is_some() || s.grace.is_some() || s.storm.is_some();
        // ("in story missions the new police system doesnt apply", the owner: by the
        // title's own mark too, as its objective comes and goes.)
        let off = s.objective || left_alone || crate::shopweather::story_now(image);
        super::police::says(if left_alone { 0 } else { stars }, off);
        super::police::looks(image, [me[0], me[1]], if left_alone { 0 } else { stars });
        let pos = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
        s.airport.update(image, [me[0], me[1]], pos, stars, score, incident, s.objective);
        // Test switches.
        if let Some(n) = s.raises.iter().position(|r| !r.2 && crate::shopgoto::due(r.1, now)) {
            s.raises[n].2 = true;
            let stars = s.raises[n].0;
            call(image + SET_WANTED, &[me[0], me[1], stars as u32 as u64]);
            tracing::info!("bribes test: wanted level {} -> {} (asked {stars})", s.stars, call(image + GET_WANTED, &[me[0], me[1]])[0] as u32 as i32);
        }
        // ("clear+": asked once he is wanted, up to 90 s on; run 774: the
        // police's own star came 24 s after the shots, when they arrived.)
        let stars_now = s.stars;
        if let Some(n) = s.asks.iter().position(|a| !a.2 && crate::shopgoto::due(a.1, now) && !(a.0.ends_with('+') && stars_now <= 0 && now < a.1.saturating_add(90_000))) {
            s.asks[n].2 = true;
            let key = match s.asks[n].0.trim_end_matches('+') {
                "clear" => CLEAR,
                _ => LOOK,
            };
            tracing::info!("bribes test: {} asked as the phone would", s.asks[n].0);
            menu::ask(key);
        }
        // The clear's time to get away: kept every tick, ended on time.
        if let Some((end, ceiling)) = s.grace {
            let other = s.look.is_some();
            if Instant::now() >= end {
                s.grace = None;
                if ceiling >= 0 && !other {
                    call(image + SET_MAX_WANTED, &[ceiling as u32 as u64]);
                    call(image + POLICE_IGNORE, &[me[0], me[1], 0]);
                    tracing::info!("bribes: the clear's {} s to get away over; the wanted ceiling back to {ceiling} (reads {})", grace_secs(), call(image + GET_MAX_WANTED, &[])[0] as u32 as i32);
                }
            } else {
                if !other {
                    call(image + SET_MAX_WANTED, &[0]);
                    call(image + POLICE_IGNORE, &[me[0], me[1], 1]);
                }
                if s.stars > 0 {
                    clear(image, [me[0], me[1]]);
                    tracing::info!("bribes: a wanted level of {} back after the clear: cleared again", s.stars);
                    s.stars = 0;
                }
            }
        }
        // His actions bring no stars while the clear's time or the look-away
        // holds.
        let was = CAR_ON.load(std::sync::atomic::Ordering::Relaxed);
        let car = CAR_HOLD.load(std::sync::atomic::Ordering::Relaxed) && (was || s.stars == 0);
        CAR_ON.store(car, std::sync::atomic::Ordering::Relaxed);
        if car != was {
            tracing::info!("bribes: taking a vehicle brought to him counts as a crime: {}", !car);
        }
        if car && s.stars > 0 {
            clear(image, [me[0], me[1]]);
            tracing::info!("bribes: a wanted level of {} for his own vehicle cleared", s.stars);
            s.stars = 0;
        }
        let hold = s.grace.is_some() || s.look.is_some() || car;
        if hold {
            call(image + ACTION_IGNORED, &[me[0], me[1], 1]);
            IGNORED_ON.store(true, std::sync::atomic::Ordering::Relaxed);
        } else if IGNORED_ON.swap(false, std::sync::atomic::Ordering::Relaxed) {
            call(image + ACTION_IGNORED, &[me[0], me[1], 0]);
            tracing::info!("bribes: his actions count again");
        }
        // The look-away: kept every tick, ended on time.
        if let Some((end, ceiling)) = s.look {
            if Instant::now() >= end {
                call(image + POLICE_IGNORE, &[me[0], me[1], 0]);
                call(image + SET_MAX_WANTED, &[ceiling as u32 as u64]);
                s.look = None;
                tracing::info!("bribes: the look-away ended; the wanted ceiling back to {ceiling} (reads {})", call(image + GET_MAX_WANTED, &[])[0] as u32 as i32);
                s.say("The police are watching again.".to_owned());
            } else {
                call(image + SET_MAX_WANTED, &[0]);
                call(image + POLICE_IGNORE, &[me[0], me[1], 1]);
                if s.stars > 0 {
                    clear(image, [me[0], me[1]]);
                    tracing::info!("bribes: a wanted level of {} cleared during the look-away", s.stars);
                    s.stars = 0;
                }
            }
        }
        // The hurricane: nobody comes. (After the two above, which may have
        // put the ceiling back.)
        let wild = crate::shopweather::wild();
        let all = [RANDOM_COPS, NO_MEDICS, NO_FIRE_CREWS].iter().all(|&a| image + a != 0);
        match s.storm {
            None if wild && all => {
                let ceiling = ceiling(image, s);
                s.storm = Some((ceiling, 0));
                tracing::info!("bribes: the hurricane: no police, ambulance or fire engine comes; the wanted ceiling was {ceiling}");
            }
            Some((ceiling, _)) if !wild => {
                s.storm = None;
                call(image + RANDOM_COPS, &[1]);
                call(image + NO_MEDICS, &[0]);
                call(image + NO_FIRE_CREWS, &[0]);
                if s.look.is_none() && s.grace.is_none_or(|g| g.1 < 0) {
                    call(image + SET_MAX_WANTED, &[ceiling as u32 as u64]);
                    call(image + POLICE_IGNORE, &[me[0], me[1], 0]);
                }
                if !hold {
                    call(image + ACTION_IGNORED, &[me[0], me[1], 0]);
                }
                tracing::info!("bribes: the hurricane is over: police, ambulances and fire engines come again; the wanted ceiling back to {ceiling}");
            }
            _ => {}
        }
        if let Some((_, again)) = &mut s.storm {
            if s.stars > 0 || now >= *again {
                *again = now + STORM_AGAIN_MS;
                call(image + SET_MAX_WANTED, &[0]);
                call(image + POLICE_IGNORE, &[me[0], me[1], 1]);
                call(image + ACTION_IGNORED, &[me[0], me[1], 1]);
                call(image + RANDOM_COPS, &[0]);
                call(image + NO_MEDICS, &[1]);
                call(image + NO_FIRE_CREWS, &[1]);
            }
            if s.stars > 0 {
                clear(image, [me[0], me[1]]);
                tracing::info!("bribes: a wanted level of {} cleared in the hurricane", s.stars);
                s.stars = 0;
            }
        }
        // A charge settled.
        if let Some((ticket, job)) = s.job {
            let Some(o) = crate::shopmoney::take(ticket) else { return };
            s.job = None;
            if !o.charged() {
                tracing::warn!("bribes: {job:?} not paid: {o:?}");
                menu::status_args("Not paid: {0}. Nothing was taken.", &[&o.why()]);
                return;
            }
            match job {
                Job::Clear { stars, price } => {
                    clear(image, [me[0], me[1]]);
                    start_grace(image, [me[0], me[1]], s);
                    let after = call(image + GET_WANTED, &[me[0], me[1]])[0] as u32 as i32;
                    tracing::info!("bribes: paid {} to clear {stars} stars: cash {} -> {}; wanted level now {after}", money(i64::from(price)), money(o.before), money(o.after));
                    s.say(format!("Paid {}. Your wanted level is cleared.", money(i64::from(price))));
                }
                Job::Look => {
                    start_look(image, [me[0], me[1]], s);
                    tracing::info!("bribes: paid {} for the look-away: cash {} -> {}", money(i64::from(look_price())), money(o.before), money(o.after));
                }
            }
            return;
        }
        // An ask.
        let Some(key) = s.asked.take() else { return };
        let refuse = |why: &str| {
            tracing::info!("bribes: {key:#x} refused: {why}");
            menu::status(why.to_owned());
        };
        if s.objective {
            refuse("Not during a mission.");
            return;
        }
        let job = match key {
            CLEAR if s.stars <= 0 => {
                refuse("You are not wanted.");
                return;
            }
            CLEAR => Job::Clear { stars: s.stars, price: clear_price(s.stars) },
            LOOK if s.storm.is_some() => {
                refuse(NO_POLICE);
                return;
            }
            LOOK if s.look.is_some() => {
                refuse("The police are already looking away.");
                return;
            }
            LOOK if s.stars > 0 => {
                refuse("Clear your wanted level first.");
                return;
            }
            _ => Job::Look,
        };
        let price = match job {
            Job::Clear { price, .. } => price,
            Job::Look => look_price(),
        };
        if menu::free() {
            match job {
                Job::Clear { .. } => {
                    clear(image, [me[0], me[1]]);
                    start_grace(image, [me[0], me[1]], s);
                    s.say("Your wanted level is cleared.".to_owned());
                }
                Job::Look => start_look(image, [me[0], me[1]], s),
            }
            return;
        }
        let inventory = call(image + INVENTORY_ID_FROM_PED, &[me[0], me[1]])[0] as u32;
        match crate::shopmoney::start(image, inventory, Ask::Charge(price), "a bribe") {
            Ok(ticket) => s.job = Some((ticket, job)),
            Err(why) => menu::status_args("Not paid. {0}", &[&why]),
        }
    }
}

/// The wanted level gone: set to 0 (the pending level too; CptnTrainer's clear
/// sets the level before the clear), then CLEAR_PLAYER_WANTED_LEVEL.
///
/// # Safety
/// As `call`, on the hook's script thread.
pub(super) unsafe fn clear(image: usize, me: [u64; 2]) {
    // SAFETY: by contract.
    unsafe {
        call(image + SET_WANTED, &[me[0], me[1], 0]);
        call(image + CLEAR_WANTED, &[me[0], me[1]]);
        let before = (call(image + GET_WANTED_SCORE, &[me[0], me[1]])[0] as u32 as i32, call(image + INCIDENT_FOR_PED, &[me[0], me[1], 0, 0])[0] as u32 as i32);
        call(image + CLEAR_RECORD, &[me[0], me[1], 1]);
        call(image + ABSOLVE_CRIMES, &[me[0], me[1], 0, 0, 0]);
        call(image + ABSOLVE_WITNESSES, &[me[0], me[1], 0, 1]);
        call(image + ABSOLVE_RECOGNITION, &[me[0], me[1], 0, 0, 0]);
        call(image + END_LAW_RESPONSE, &[me[0], me[1]]);
        tracing::info!(
            "bribes: his record wiped (crimes, witnesses, recognition, the law's response): score {} -> {}, incident {} -> {}",
            before.0,
            call(image + GET_WANTED_SCORE, &[me[0], me[1]])[0] as u32 as i32,
            before.1,
            call(image + INCIDENT_FOR_PED, &[me[0], me[1], 0, 0])[0] as u32 as i32
        );
        if super::switch("LARP_BRIBES_DISCARD").as_deref() == Some("1") {
            call(image + DISCARD_CRIMES, &[me[0], me[1]]);
            tracing::info!("bribes test: his crimes discarded; incident now {}", call(image + INCIDENT_FOR_PED, &[me[0], me[1], 0, 0])[0] as u32 as i32);
        }
    }
}

const NO_POLICE: &str = "No police are out in the hurricane.";

/// The wanted ceiling as the title has it: what the look-away, the clear or
/// the hurricane keeps to put back, if one of them holds it at 0.
///
/// # Safety
/// As `call`, on the hook's script thread.
unsafe fn ceiling(image: usize, s: &State) -> i32 {
    let kept = s.storm.map(|k| k.0).or(s.look.map(|l| l.1)).or(s.grace.map(|g| g.1).filter(|&c| c >= 0));
    // SAFETY: by contract.
    kept.unwrap_or_else(|| unsafe { call(image + GET_MAX_WANTED, &[]) }[0] as u32 as i32)
}

/// The clear's time to get away begins: the ceiling kept (unless the
/// look-away keeps it), then 0, the police ignoring him.
///
/// # Safety
/// As `call`, on the hook's script thread.
unsafe fn start_grace(image: usize, me: [u64; 2], s: &mut State) {
    super::law::forget();
    // SAFETY: by contract.
    unsafe {
        let other = s.look.is_some();
        let ceiling = match s.grace {
            Some((_, c)) => c,
            None if other => -1,
            None => ceiling(image, s),
        };
        if !other {
            call(image + SET_MAX_WANTED, &[0]);
            call(image + POLICE_IGNORE, &[me[0], me[1], 1]);
        }
        s.grace = Some((Instant::now() + Duration::from_secs(grace_secs()), ceiling));
        tracing::info!("bribes: {} s to get away; the wanted ceiling was {ceiling}", grace_secs());
    }
}

/// The ceiling the clear's time to get away kept, handed to a look-away
/// bought in it (which puts it back at its end).
fn take_grace_ceiling(s: &mut State) -> Option<i32> {
    let (end, c) = s.grace?;
    s.grace = Some((end, -1));
    (c >= 0).then_some(c)
}

/// The look-away begins: the ceiling kept to put back, then 0.
///
/// # Safety
/// As `call`, on the hook's script thread.
unsafe fn start_look(image: usize, me: [u64; 2], s: &mut State) {
    // SAFETY: by contract.
    unsafe {
        // (A look-away already on keeps the first ceiling; one bought in the
        // clear's time to get away takes the ceiling the clear kept.)
        let ceiling = s.look.map_or_else(|| take_grace_ceiling(s).unwrap_or_else(|| ceiling(image, s)), |l| l.1);
        call(image + SET_MAX_WANTED, &[0]);
        call(image + POLICE_IGNORE, &[me[0], me[1], 1]);
        let minutes = State::look_minutes();
        s.look = Some((Instant::now() + Duration::from_secs(minutes * 60), ceiling));
        tracing::info!("bribes: the police look away for {minutes} min; the wanted ceiling was {ceiling}");
        s.say(format!("The police will look away for {minutes} {}.", if minutes == 1 { "minute" } else { "minutes" }));
    }
}

/// A load or a new session: the look-away ends without a trace (not saved).
pub(crate) fn reset() {
    if let Ok(mut g) = STATE.lock() {
        if let Some(s) = g.as_mut() {
            if s.look.is_some() {
                tracing::info!("bribes: a load ends the look-away");
            }
            // (Ended on the next tick: the ceiling put back, the line shown.)
            if let Some((_, ceiling)) = s.look {
                s.look = Some((Instant::now(), ceiling));
            }
            if let Some((_, ceiling)) = s.grace {
                s.grace = Some((Instant::now(), ceiling));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prices() {
        assert_eq!([0, 1, 2, 3, 4, 5].map(clear_price), [0, 5_000, 10_000, 20_000, 40_000, 80_000]);
        assert!(is_ours(CLEAR) && is_ours(LOOK) && !is_ours(0x4252_0004) && !is_ours(0x4247_0001));
        assert_eq!(rows().len(), 3);
        assert!(detail(CLEAR).is_some_and(|d| !d.1.contains('!')) && detail(LOOK).is_some());
    }
}
