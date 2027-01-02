//! A new start with The World Is Yours: Jason owns no car (the owner,
//! 2027-01-01: "as well as the comet jason owns no cars"). The save that mod
//! brings was made by somebody who played the story and has his cars in it
//! (a Comet), so they go, once, as the start is first loaded. What he buys
//! here stays, and no save that was played before this is touched: only the
//! start as it came, or one of it where he has made nothing yet (the owner went
//! on from such an autosave and had them still).
//!
//! Kept with the save: `twiy cars due` while there is something to do, then
//! `twiy cars gone`.
//!
//! The drugs that save came with (five kilos of cocaine) go the same way:
//! "how do i get rid of my stash it shows 6000". `twiy goods due`, `twiy goods
//! gone`.

use super::removal::{self, Candidate, Pending};
use crate::modsave::tagged;
use std::sync::Mutex;

/// Between two tries, longer each time.
const FIRST_MS: u64 = 4_000;
const LAST_MS: u64 = 60_000;
/// Nothing found so often in a row: he has none. (The first look may come
/// before the game has read his garages.)
const NONE_TIMES: u32 = 3;

#[derive(Default)]
struct State {
    due: bool,
    done: bool,
    next: u64,
    wait: u64,
    none: u32,
    pending: Option<Pending>,
    goods: Goods,
}

/// The drugs he came with.
#[derive(Default)]
struct Goods {
    due: bool,
    done: bool,
    next: u64,
    none: u32,
    tries: u32,
    /// Bags they were taken out of.
    bags: Vec<[u32; 4]>,
}
/// Nothing is taken more often than this.
const TRIES: u32 = 12;

static STATE: Mutex<State> = Mutex::new(State { due: false, done: false, next: 0, wait: 0, none: 0, pending: None, goods: Goods { due: false, done: false, next: 0, none: 0, tries: 0, bags: Vec::new() } });

/// The start as it came, or one where they were not gone yet. (Every save
/// made while this mod ran has a line of his chips, and since dev391 one of
/// his respect: a played one from before that has none.)
fn due(lines: &[String], what: &str) -> bool {
    let nothing = || tagged(lines, "respect").any(|w| w.starts_with(&["has", "0", "made", "0"]));
    says(lines, "start", None) && !done(lines, what) && (says(lines, what, Some("due")) || tagged(lines, "chips").next().is_none() || nothing())
}

fn done(lines: &[String], what: &str) -> bool {
    says(lines, what, Some("gone"))
}

/// Whether what the save says he carries came with the start: it is not put
/// back in a bag (shopempire.rs).
pub(crate) fn came_with_it(lines: &[String]) -> bool {
    due(lines, "goods")
}

fn says(lines: &[String], a: &str, b: Option<&str>) -> bool {
    tagged(lines, "twiy").any(|w| w.first() == Some(&a) && b.is_none_or(|b| w.get(1) == Some(&b)))
}

pub(crate) fn restore(lines: &[String]) {
    // (A request still open belongs to the save that is gone.)
    let was = std::mem::replace(&mut *STATE.lock().unwrap_or_else(|e| e.into_inner()), State {
        due: due(lines, "cars"),
        done: done(lines, "cars"),
        goods: Goods { due: due(lines, "goods"), done: done(lines, "goods"), ..Goods::default() },
        ..State::default()
    });
    if was.pending.is_some() {
        crate::shoprooms::mine::sale_over(false);
    }
}

pub(crate) fn save_lines() -> Vec<String> {
    let s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    [("cars", s.due, s.done), ("goods", s.goods.due, s.goods.done)].into_iter().filter(|w| w.1 || w.2).map(|(what, due, _)| format!("twiy {what} {}", if due { "due" } else { "gone" })).collect()
}

/// Boats and planes stay: those are no cars.
fn goes(car: &Candidate) -> bool {
    !crate::shoprooms::yacht::water::boat_spec(car.spec) && !crate::shopphone::aircraft_spec(car.spec)
}

/// Takes them out of his bags and wherever else they lie, and the bags that are
/// empty then, a request at a time.
///
/// # Safety
/// As `tick`.
unsafe fn goods(image: usize, original: usize, g: &mut Goods, now: u64) {
    use crate::shopbag::{self, PRODUCT_ITEMS};
    if !g.due || now < g.next || !crate::modsave::ready() || shopbag::busy() {
        return;
    }
    g.next = now + FIRST_MS;
    // SAFETY: by contract.
    unsafe {
        let me = super::call(original, &[]);
        if [me[0], me[1]] == [0; 2] {
            return;
        }
        let inventory = super::call(image + super::INVENTORY_ID_FROM_PED, &[me[0], me[1]])[0] as u32;
        if !crate::shopmoney::inventory_ready(image, inventory) {
            return;
        }
        for bag in std::mem::take(&mut g.bags) {
            if let Some(b) = super::get_item(image, inventory, bag)
                && b.id == crate::shopmoney::STASH_BAG
                && super::children(image, inventory, bag).is_empty()
            {
                tracing::info!("new start: the emptied bag goes: {}", shopbag::remove_away(image, inventory, &b, b.count.max(1)));
                return;
            }
        }
        // (Every bag of his, on his back or not, to look at once it is empty.)
        let bags = || shopbag::stash_bags(image, inventory).into_iter().map(|b| b.0.guid).collect::<Vec<_>>();
        if g.tries < TRIES {
            if let Some((item, n)) = PRODUCT_ITEMS.iter().map(|&i| (i, shopbag::carried(image, inventory, i).clamp(0, 999) as u32)).find(|x| x.1 > 0) {
                (g.tries, g.none) = (g.tries + 1, 0);
                g.bags = bags();
                let asked = shopbag::sell(image, inventory, item, n);
                tracing::info!("new start: {n} of {item:08x} he came with: {asked:?}");
                return;
            }
            let away = shopbag::away(image, inventory, &PRODUCT_ITEMS);
            if !away.is_empty() {
                (g.tries, g.none) = (g.tries + 1, 0);
                for a in &away {
                    g.bags.push(a.bag);
                    tracing::info!("new start: {} of {:08x} he came with, not on him: {}", a.goods.count, a.goods.id, shopbag::remove_away(image, inventory, &a.goods, a.goods.count));
                }
                return;
            }
        }
        // (The game may not have read all of his things at the first look.)
        g.none += 1;
        if g.none >= NONE_TIMES || g.tries >= TRIES {
            (g.due, g.done) = (false, true);
            tracing::info!("new start: he has no drugs now ({} tries)", g.tries);
        }
    }
}

/// True while it owns the shop's turn.
///
/// # Safety
/// As `removal::submit`: on the script thread, no purchase lock held, no sale
/// of the phone's under way.
pub(super) unsafe fn tick(image: usize, original: usize, now: u64) -> bool {
    let Ok(mut s) = STATE.try_lock() else { return false };
    // SAFETY: by contract.
    unsafe { goods(image, original, &mut s.goods, now) };
    if !s.due {
        return false;
    }
    if let Some(p) = &mut s.pending {
        // SAFETY: by contract.
        let Some(result) = (unsafe { removal::poll(image, original, p) }) else { return true };
        s.pending = None;
        crate::shoprooms::mine::sale_over(result.is_ok());
        tracing::info!("new start: a car he came with: {}", result.as_ref().map_or_else(String::as_str, |()| "gone"));
        s.next = now + FIRST_MS;
        return true;
    }
    if now < s.next || !crate::modsave::ready() {
        return false;
    }
    s.wait = (s.wait * 2).clamp(FIRST_MS, LAST_MS);
    s.next = now + s.wait;
    // SAFETY: by contract; reads only.
    let found = match unsafe { removal::scan(image, original, 0) } {
        Ok(f) => f,
        Err(why) => {
            tracing::info!("new start: his garages were not read: {why}");
            return false;
        }
    };
    let his: Vec<_> = found.iter().filter(|f| !f.ours).collect();
    tracing::info!("new start: he has {} that he did not buy here: {}", his.len(), his.iter().map(|f| format!("{} {:08x} in {:08x}: {}", super::garage_ui::name(f.spec), f.spec, f.property, f.car.as_ref().map_or_else(|e| *e, |_| "goes"))).collect::<Vec<_>>().join("; "));
    let can: Vec<Candidate> = his.iter().filter_map(|f| f.car.ok()).filter(goes).collect();
    for car in &can {
        // SAFETY: by contract; one request for this one.
        match unsafe { removal::submit(image, original, *car) } {
            Ok(p) => {
                (s.pending, s.none, s.wait) = (Some(p), 0, 0);
                return true;
            }
            // (He stands beside it: the next, or later.)
            Err(why) => tracing::info!("new start: {:08x} not yet: {why}", car.spec),
        }
    }
    // (One that is out is parked again some time.)
    if can.is_empty() && !his.iter().any(|f| f.car == Err(removal::OUT_NOW)) {
        s.none += 1;
        if s.none >= NONE_TIMES {
            (s.due, s.done) = (false, true);
            tracing::info!("new start: he has no car now");
        }
    }
    false
}

#[test]
fn only_a_start_nobody_played_loses_its_cars() {
    let due_cars = |l: &[String]| due(l, "cars");
    let l = |s: &[&str]| s.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    assert!(due_cars(&l(&["h 3bbf01dd", "trailer seen", "twiy start", "slept 3bbf01dd -2679.320 then 0"])));
    assert!(due_cars(&l(&["twiy start", "twiy cars due", "chips 0 bet 0"])));
    // Went on from the start, nothing made yet; once they went, what he has is his.
    assert!(due_cars(&l(&["twiy start", "respect has 0 made 0 open 0", "chips 0 bet 0"])));
    assert!(!due_cars(&l(&["twiy start", "twiy cars gone", "respect has 0 made 0 open 0", "chips 0 bet 0"])) && !due_cars(&l(&["twiy start", "twiy cars gone"])));
    assert!(!due_cars(&l(&["twiy start", "respect has 900 made 900 open 0", "chips 0 bet 0"])));
    // Played before this was made; a save of his own; no save.
    assert!(!due_cars(&l(&["twiy start", "chips 0 bet 0"])) && !due_cars(&l(&["h 3bbf01dd"])) && !due_cars(&[]));
    // The drugs by a word of their own: his cars went in an earlier build.
    let gone = l(&["twiy start", "twiy cars gone", "respect has 0 made 0 open 0", "chips 0 bet 0"]);
    assert!(came_with_it(&gone) && !came_with_it(&l(&["twiy start", "twiy goods gone", "respect has 0 made 0 open 0"])));
    assert!(!came_with_it(&l(&["twiy start", "respect has 900 made 900 open 0", "chips 0 bet 0"])) && !came_with_it(&l(&["h 3bbf01dd"])));
}
