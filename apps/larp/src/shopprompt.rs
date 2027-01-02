//! The one line the mod shows where the player stands, and where a held Y
//! goes (merge of 2026-12-11). Three kinds of spot offer a line: a door of a
//! bought property (shopentry.rs), a business's takings (business.rs) and an
//! empire spot, an operation or a buyer (shopempire.rs). Each offers its
//! line on its own ticks with how far the spot is; the NEAREST fresh offer
//! is shown (larp's overlay, `settings::shop::set_door`), so two spots never
//! fight: one line, one owner. A Y held at a "Hold Y" line (the menu's rule:
//! the title gets no Y while such a line shows) belongs to the source whose
//! line was showing at that moment, whatever its line says by the time it
//! asks; an unclaimed press is forgotten after 1.5 s. No business or empire
//! line while the title's clock stands still (its pause menu, run 106).

use std::sync::Mutex;
use std::time::{Duration, Instant};

use larp_hle::settings::shop as menu;

/// Who offers a line.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Source {
    Door = 0,
    Business = 1,
    Empire = 2,
    /// Things to do at home: sleep, eat, shower, work out (shophome.rs).
    Home = 3,
    /// A yacht's bartender and the yacht's notices (shopyacht.rs).
    Yacht = 4,
    /// The bodyguards' lines: one killed, one gone unpaid, wages paid
    /// (shopguards.rs; offered at distance 0 for 6 s, anywhere).
    Guards = 5,
    /// The bribes' lines: the look-away begins and ends (shopbribes.rs).
    Bribes = 6,
    /// The parking lot's lines: park here, for sale, parked (shoplot.rs).
    Lot = 7,
    IslandSafe = 8,
    /// Skeeter's (shopgrouper.rs).
    Pete = 9,
    /// Silk Alley: the deal, and what is told of it (shopalley.rs).
    Alley = 10,
    /// The Assassination Market: what came of a job (shophits.rs).
    Hits = 11,
    /// La Casita: the cook at the bench (shopcasita.rs).
    Casita = 12,
    /// The lawn chair before it (shopchair.rs).
    Chair = 13,
    /// The drug flights (shopflight.rs).
    Flight = 14,
    /// Drunk, he has to go (shopurge.rs).
    Drunk = 15,
    /// The computer at the Waning Sands house (shopdesk.rs).
    Desk = 16,
    /// The couch before the TV there (shopcouch.rs).
    Couch = 17,
    /// The IAA Agent's time (shopstranger.rs).
    Stranger = 18,
    /// The man who sells the meth (shopdealer.rs).
    Dealer = 19,
    /// What changed of his respect (shoprespect.rs).
    Respect = 20,
}

const SOURCES: [Source; 21] = [Source::Door, Source::Business, Source::Empire, Source::Home, Source::Yacht, Source::Guards, Source::Bribes, Source::Lot, Source::IslandSafe, Source::Pete, Source::Alley, Source::Hits, Source::Casita, Source::Chair, Source::Flight, Source::Drunk, Source::Desk, Source::Couch, Source::Stranger, Source::Dealer, Source::Respect];

/// An offer older than this is no longer shown (each source offers every
/// 100-150 ms while it runs).
const FRESH: Duration = Duration::from_millis(600);
/// A press nobody claimed in this time is dropped.
const PRESS_KEPT: Duration = Duration::from_millis(1500);

/// Where a line's prompt hangs: at a spot, or on somebody so far over his middle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Hang {
    At([f32; 3]),
    On([u64; 2]),
}

struct Offer {
    hang: Option<Hang>,
    dist: f32,
    line: String,
    at: Instant,
}

struct State {
    offers: [Option<Offer>; SOURCES.len()],
    /// The source whose line shows.
    shown: Option<Source>,
    presses: [Option<Instant>; SOURCES.len()],
}

static STATE: Mutex<State> = Mutex::new(State { offers: [const { None }; SOURCES.len()], shown: None, presses: [None; SOURCES.len()] });

/// A press the menu saw is given to the source whose line showed.
fn take_press(s: &mut State) {
    if menu::door_pressed() {
        match s.shown {
            Some(src) => {
                s.presses[src as usize] = Some(Instant::now());
                tracing::info!("prompt: Y held at the {src:?} line");
            }
            None => tracing::info!("prompt: Y held with no line showing; dropped"),
        }
    }
}

// Producers run on different ticks. Withdrawing one offer can
// expose a cached deck action for one frame while the phone already
// owns Y. Drop those actions and their presses at selection time.
fn clear_phone_actions(s: &mut State) {
    for src in [Source::Yacht, Source::IslandSafe] {
        let i = src as usize;
        s.presses[i] = None;
        if s.offers[i].as_ref().is_some_and(|o| o.line.starts_with("Hold Y")) {
            s.offers[i] = None;
        }
    }
}

fn phone_active() -> bool {
    menu::phone() || menu::screen() != menu::Screen::Away
}

/// B, to stop what he is at. (In the phone it only goes back a page.)
pub(crate) fn b_stops() -> bool {
    menu::b_down() && !phone_active() && !menu::desk::is_open()
}

/// The nearest fresh offer becomes the line.
fn resolve(s: &mut State) {
    if phone_active() { clear_phone_actions(s); }
    let paused = crate::shopclock::standing();
    let winner = SOURCES
        .iter()
        .copied()
        // The pause rule is the businesses' and the empire's (run 106); a
        // door's line shows as before the merge (a way out of a home must
        // never hide).
        .filter(|&src| {
            !(paused && src != Source::Door) && s.offers[src as usize].as_ref().is_some_and(|o| o.at.elapsed() < FRESH)
        })
        .min_by(|a, b| {
            // A home's door line counts 1 m farther than it is when another
            // line competes (run 206: a Hold Y at the motel's bed, 1 m from
            // the door's inside point, left the home); standing at the door
            // still shows it.
            let far = |src: Source| s.offers[src as usize].as_ref().map_or(f32::MAX, |o| o.dist + if src == Source::Door { 1.0 } else { 0.0 });
            far(*a).total_cmp(&far(*b))
        })
        .filter(|_| !crate::shophome::has_him());
    if winner != s.shown {
        tracing::info!(
            "prompt: {} ({})",
            winner.map_or_else(|| "no line".to_owned(), |w| format!("the {w:?} line shows")),
            winner.and_then(|w| s.offers[w as usize].as_ref()).map_or("", |o| o.line.as_str())
        );
    }
    s.shown = winner;
    menu::set_door(winner.and_then(|w| s.offers[w as usize].as_ref()).map(|o| o.line.clone()));
    // The title's own prompt or objective line shows it (shophud.rs).
    crate::shophud::want(winner.and_then(|w| s.offers[w as usize].as_ref().map(|o| (w, o.line.clone()))));
}

/// What `src` offers where the player stands now: how far its spot is
/// (flat metres) and its line, or none. Called on each of its ticks.
pub(crate) fn offer(src: Source, what: Option<(f32, String)>) {
    offer_at(src, what, None);
}

/// The same with the place its prompt hangs at. (The owner, 2027-01-01: "prompt
/// flows all over the place": one without a place hangs before Jason and turns
/// with him.)
pub(crate) fn offer_at(src: Source, what: Option<(f32, String)>, hang: Option<Hang>) {
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    take_press(&mut s);
    s.offers[src as usize] = what.map(|(dist, line)| Offer { hang, dist, line, at: Instant::now() });
    resolve(&mut s);
}

/// Where the line `src` offers now hangs, if it told.
pub(crate) fn hangs(src: Source) -> Option<Hang> {
    STATE.lock().unwrap_or_else(|e| e.into_inner()).offers[src as usize].as_ref().and_then(|o| o.hang)
}

/// Whether the line `src` offers is the one that shows.
pub(crate) fn shows(src: Source) -> bool {
    STATE.lock().unwrap_or_else(|e| e.into_inner()).shown == Some(src)
}

/// Whether Y was held at `src`'s line since its last call.
pub(crate) fn pressed(src: Source) -> bool {
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    take_press(&mut s);
    let fresh = s.presses[src as usize].take().is_some_and(|t| t.elapsed() < PRESS_KEPT);
    fresh && !(matches!(src, Source::Yacht | Source::IslandSafe) && phone_active())
}

#[test]
fn opening_phone_drops_cached_ship_actions_without_hiding_the_exit_or_receipt() {
    let mut s = State {
        offers: [const { None }; SOURCES.len()],
        presses: [Some(Instant::now()); SOURCES.len()],
        shown: Some(Source::IslandSafe),
    };
    let line = |text: &str| Some(Offer { hang: None, line: text.into(), dist: 0., at: Instant::now() });
    let (safe, deck, door) = (Source::IslandSafe as usize, Source::Yacht as usize, Source::Door as usize);
    s.offers[safe] = line("Hold Y   Stash $10,000");
    s.offers[deck] = line("Hold Y   Go below");
    s.offers[door] = line("Hold Y   Leave");
    clear_phone_actions(&mut s);
    for i in [safe, deck] {
        assert!(s.offers[i].is_none() && s.presses[i].is_none());
    }
    assert!(s.offers[door].is_some() && s.presses[door].is_some());
    s.offers[safe] = line("$10,000 stashed.");
    s.offers[deck] = line("We have arrived.");
    clear_phone_actions(&mut s);
    assert!(s.offers[safe].is_some() && s.offers[deck].is_some());
}
