//! The cook at the Cottonmouth Meth Lab, as at La Casita (the owner,
//! 2026-12-29: "add the same mechanic for the meth lab", "reycle animations",
//! "same cooking mechanic should be easy"): a batch at a time by hand at the
//! stove, then the bagging. The meth stays in the lab, nothing lies on the
//! floor ("it should be internal"); he packs it in the mod's backpack at the
//! stove, each batch in the same one ("from meth lab remove take stash bag replace it with
//! pack bag", "should do the same as pack bag in silk alley", the owner,
//! 2027-01-01), or Silk Alley has them added to the stock.

use super::*;
use crate::shoprooms::casita;

const USING_SCENARIO: Addr = Addr(0x445_fc30);

/// Bags in one batch; a bag is of a supply, and so many grams on Silk Alley.
const BATCH: u32 = 4;
pub(crate) const BAG_GRAMS: u32 = 10;
/// The chances (of the smell, of the blast) are a full load's: this many bags.
const LOAD: u32 = 20;
/// He is at it so near to his place at the stove.
const LEFT: f32 = 1.6;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Work {
    /// The bagging, else the cook.
    bags: bool,
    since: u64,
    units: u32,
    /// Which of the animations, when asked for, and whether it began.
    kind: usize,
    asked: u64,
    held: bool,
    again: bool,
}

/// How many batches `supplies` are enough for.
pub(super) fn batches(supplies: u32) -> u32 {
    supplies.div_ceil(BATCH)
}

/// A batch's time: La Casita's; new equipment makes it shorter.
fn cook_ms(rate: f32) -> u64 {
    (casita::COOK_MS as f32 * OPS[LAB].rate() / rate.max(0.01)).clamp(5_000.0, 120_000.0) as u64
}

/// What goes in the next batch, by the supplies and the room on the floor.
fn next_batch(s: &OpState) -> u32 {
    s.can_cook(&OPS[LAB]).min(BATCH)
}

/// The chance out of 10,000 for a batch of `units`, `whole` percent for a load.
fn share(whole: u32, units: u32) -> u32 {
    if whole >= 100 { 10_000 } else { whole * 100 * units / LOAD }
}

/// A stop before it is done: the supplies come back, half of them if the
/// police were called; how many are lost.
fn stops(s: &mut OpState, called: bool) -> u32 {
    let lost = if called { s.cooking.div_ceil(2) } else { 0 };
    s.supplies += s.cooking - lost;
    (s.cooking, s.progress) = (0, 0);
    lost
}

/// The words of the line with meth there to pack.
pub(super) const PACKS: &str = "Hold Y   Pack the backpack";
pub(super) const FULL: &str = "Your backpack is full. Sell some of it first.";

/// What he can do at the stove now, with so much `room` (grams) in his
/// backpack. One at a time: the two at once were "hard to choose" (the owner,
/// 2026-12-29).
fn line(s: &OpState, room: u32) -> String {
    match next_batch(s) {
        _ if s.stock > 0 && room >= BAG_GRAMS => format!("{PACKS} ({}g of meth)", s.stock.min(room / BAG_GRAMS) * BAG_GRAMS),
        0 if s.stock > 0 => FULL.to_owned(),
        0 => "You're out of pseudoephedrine. Buy more in Silk Alley.".to_owned(),
        n => format!("Hold Y   Cook a batch of meth ({}g)", n * BAG_GRAMS),
    }
}

/// How it stands, for the page.
pub(super) fn now(s: &OpState) -> String {
    match (s.cooking, s.stock) {
        (1.., _) => "Cooking".into(),
        (0, 1..) => format!("{}g to pack", s.stock * BAG_GRAMS),
        _ if s.supplies > 0 => "Ready to cook".into(),
        _ => "Nothing cooking".into(),
    }
}

/// His place at the stove: where the owner stood facing it, on the floor.
fn place_at() -> ([f32; 3], f32) {
    let o = OPS[LAB].spot;
    ([o[0], o[1], LAB_FLOOR], o[3])
}

/// The batch under way: its next moment, and the line for it.
///
/// # Safety
/// As `call`.
pub(super) unsafe fn works(image: usize, me: [u64; 2], pos: [f32; 3], e: &mut Empire, now: u64) -> Option<String> {
    let mut w = e.work?;
    let (stand, heading) = place_at();
    let off = (pos[0] - stand[0]).hypot(pos[1] - stand[1]);
    // SAFETY: by contract, throughout.
    unsafe {
        let yes = |native: Addr, args: &[u64]| call(image + native, args)[0] & 0xff != 0;
        let well = !yes(DEAD_OR_DYING, &[me[0], me[1], 1]) && !yes(IN_ANY_VEHICLE, &[me[0], me[1], 0, 0, 0]);
        let using = yes(USING_SCENARIO, &[me[0], me[1], 0]);
        let kinds: &[u32] = if w.bags { &casita::COOKING[casita::COOKING.len() - 1..] } else { &casita::COOKING };
        if using && !w.held {
            tracing::info!("meth lab: he is at it after {} ms (bagging {}, kind {})", now - w.asked, w.bags, w.kind);
        }
        w.held |= using;
        let ends = |e: &mut Empire| {
            if well {
                casita::lets_go(image, me);
            }
            e.work = None;
            e.next_rows_ms = 0;
        };
        // (The stove blew, or the lab was taken: nothing cooks any more.)
        if !w.bags && e.ops[LAB].cooking == 0 {
            ends(e);
            return None;
        }
        // (It beeps: he is let go, to run. The batch goes with the stove.)
        if !w.bags && matches!(e.blast, Some(Blast::Beeps { .. } | Blast::Blew(_))) {
            ends(e);
            return None;
        }
        let b = crate::shopprompt::b_stops();
        let up = w.held && !using && now >= w.asked + 2_500;
        if well && off <= LEFT && !b && up && !w.again {
            tracing::info!("meth lab: the scenario let him go; put back to it");
            (w.again, w.held, w.asked) = (true, false, now);
            casita::plays(image, me, stand, heading, kinds[w.kind]);
        } else if b || !well || off > LEFT || up {
            // (The bags are his already: only the cook can be spoiled.)
            if !w.bags {
                let called = e.cops_at[0].take().is_some();
                e.call_at[0] = None;
                let lost = stops(&mut e.ops[LAB], called);
                tracing::info!("meth lab: the cook ends early (B {b}, well {well}, {off:.2} m off), {lost} supplies lost");
                e.tell(now, if lost > 0 { "Stove's off before the cops came. You lost half the batch." } else { "You stopped cooking. You keep the pseudoephedrine." });
            }
            ends(e);
            return None;
        } else if !w.held && now >= w.asked + 5_000 && w.kind + 1 < kinds.len() {
            tracing::warn!("meth lab: scenario {:#010x} did not begin, trying the next", kinds[w.kind]);
            (w.kind, w.asked) = (w.kind + 1, now);
            casita::plays(image, me, stand, heading, kinds[w.kind]);
        }
        if w.bags {
            if now >= w.since + casita::BAG_MS {
                ends(e);
                let s = &e.ops[LAB];
                let more = batches(s.supplies);
                let text = format!("{}g of meth ready to pack. Pseudoephedrine left for {more} more.", s.stock * BAG_GRAMS);
                e.tell(now, &text);
                return None;
            }
            e.work = Some(w);
            return Some("Bagging the meth.".to_owned());
        }
        let whole = cook_ms(e.ops[LAB].rate(&OPS[LAB]));
        let gone = now.saturating_sub(w.since);
        if gone >= whole {
            // (Counted now: he may walk off from the bagging, or save.)
            let s = &mut e.ops[LAB];
            s.stock += s.cooking;
            (s.cooking, s.progress) = (0, 0);
            (e.call_at[0], e.blast) = (None, None);
            tracing::info!("meth lab: {} bags done, {} there", w.units, e.ops[LAB].stock);
            (w.bags, w.since, w.kind, w.asked, w.held, w.again) = (true, now, 0, now, false, false);
            casita::plays(image, me, stand, heading, casita::COOKING[casita::COOKING.len() - 1]);
            e.work = Some(w);
            return Some("Bagging the meth.".to_owned());
        }
        e.ops[LAB].progress = (u64::from(w.units) * 1000 * gone / whole) as u32;
        e.work = Some(w);
        let left = (whole - gone).div_ceil(1000);
        Some(match e.cops_at[0] {
            Some(t) => format!("Cooking meth. {left} seconds left. Cops in {}. Press B to stop.", t.saturating_sub(now).div_ceil(1000)),
            None => format!("Cooking meth. {left} seconds left. Press B to stop."),
        })
    }
}

/// His line at the stove with nothing under way, and his press there.
///
/// # Safety
/// As `call`.
pub(super) unsafe fn stove(image: usize, me: [u64; 2], pressed: bool, e: &mut Empire, now: u64) {
    // (It beeps, nothing else is on the stove without him.)
    if e.ops[LAB].cooking > 0 {
        crate::shopprompt::offer(Source::Empire, None);
        return;
    }
    let (stand, heading) = place_at();
    let hired = crate::shoprooms::cooks::there(1);
    let text = if hired && e.ops[LAB].stock == 0 { "Your cook has the stove.".to_owned() } else { line(&e.ops[LAB], crate::shoprooms::alley::has_room(1)) };
    let (can, packs) = (text.starts_with("Hold Y"), text.starts_with(PACKS));
    crate::shopprompt::offer(Source::Empire, Some((0.0, text)));
    if !pressed || !can {
        return;
    }
    if packs {
        let mut h = crate::shoprooms::alley::Heap { n: e.ops[LAB].stock * BAG_GRAMS, cook: 0 };
        let text = crate::shoprooms::alley::packs_here(1, &mut h, BAG_GRAMS);
        e.ops[LAB].stock = h.n / BAG_GRAMS;
        e.tell(now, &text);
        e.next_rows_ms = 0;
        return;
    }
    let l = &LABS[0];
    let whole = e.ops[LAB].smell(l);
    let n = next_batch(&e.ops[LAB]);
    let s = &mut e.ops[LAB];
    (s.supplies, s.cooking, s.progress) = (s.supplies - n, n, 0);
    s.smoke = (s.smoke + SMOKE_COOK * n / LOAD).min(SMOKE_MOST);
    // (The seed is the same at every start: the moment makes it his.)
    e.sales_seed = (e.sales_seed ^ (now as u32).wrapping_mul(0x9e37_79b9)).max(1);
    let mut fine = || e.roll() * 100 + e.roll();
    let (smells, blows) = (fine() < share(whole, n), fine() < share(crate::shopconfig::int(crate::shopconfig::K::STOVE_BLAST).clamp(0, 100) as u32, n));
    let (a, b) = (e.roll(), e.roll());
    e.call_at[0] = (e.heat == 2 || (e.heat != 0 && smells)).then_some(n * 10 * (15 + a * 35 / 100));
    // (Its beeps, 7 s, are over before the batch is.)
    e.blast = blows.then_some(Blast::At(n * 10 * (15 + b * 25 / 100)));
    tracing::info!("meth lab: he cooks {n} bags; told on: {}, blows: {blows}", e.call_at[0].is_some());
    e.work = Some(Work { bags: false, since: now, units: n, kind: 0, asked: now, held: false, again: false });
    // SAFETY: by contract.
    unsafe { casita::plays(image, me, stand, heading, casita::COOKING[0]) };
    e.next_rows_ms = 0;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_load_is_five_batches_by_hand() {
        let mut s = OpState { owned: true, supplies: 20, ..OpState::default() };
        assert_eq!((batches(20), batches(1), batches(0), next_batch(&s)), (5, 1, 0, 4));
        assert_eq!(line(&s, 1_000), "Hold Y   Cook a batch of meth (40g)");
        assert_eq!((cook_ms(OPS[LAB].rate()), cook_ms(OPS[LAB].rate() * 2.0)), (20_000, 10_000));
        // With meth there: into the backpack, as much as it holds; with
        // that full he can cook on.
        (s.supplies, s.stock) = (16, 4);
        assert_eq!((line(&s, 1_000).as_str(), line(&s, 25).as_str()), ("Hold Y   Pack the backpack (40g of meth)", "Hold Y   Pack the backpack (20g of meth)"));
        assert!(line(&s, 9).starts_with("Hold Y   Cook") && line(&OpState { supplies: 0, ..s }, 9).contains("full"));
        assert!(line(&OpState::default(), 0).starts_with("You're out"));
    }

    #[test]
    fn a_stop_gives_the_supplies_back() {
        let s = OpState { owned: true, supplies: 6, cooking: 4, progress: 900, ..OpState::default() };
        let (mut a, mut b) = (s, s);
        assert_eq!((stops(&mut a, false), a.supplies, a.cooking, a.progress), (0, 10, 0, 0));
        assert_eq!((stops(&mut b, true), b.supplies, b.cooking), (2, 8, 0));
    }

    #[test]
    fn a_loads_risk_is_shared_by_its_batches() {
        assert_eq!((share(15, 4), share(2, 4), share(0, 4), share(100, 4)), (300, 40, 0, 10_000));
        // It beeps for 7 s and blows before the batch is done.
        assert!(cook_ms(OPS[LAB].rate()) * 40 / 100 + BLAST_WARNS < cook_ms(OPS[LAB].rate()));
    }
}
