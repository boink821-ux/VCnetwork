//! The Empire: one operation a screen, left and right to the next. Its
//! buttons are the shop's own (phoneapp::actions), so a press does what it
//! did on the list pages before.

use super::{Action, Page, Target, money, price_word, shop, tr, tr_args};
use larp_gpu::phonescreen::empire::{Act, Empire, Stand as Shown};
use shop::empire::{self, LESSON, Op, Stand, View};

/// The group's name among the shop's.
pub(super) const GROUP: &str = "Empire";

/// The operation his cursor starts on: his first, else the first.
pub(super) fn first() -> Option<u32> {
    let v = empire::view();
    v.ops.iter().find(|o| !matches!(o.stand, Stand::Theirs(_))).or(v.ops.first()).map(|o| o.key)
}

pub(super) fn is_op(key: u32) -> bool {
    empire::view().ops.iter().any(|o| o.key == key)
}

/// The next one, or the one before.
pub(super) fn next(key: u32, back: bool) -> u32 {
    beside(&empire::view().ops, key, back)
}

fn beside(ops: &[Op], key: u32, back: bool) -> u32 {
    let n = ops.len();
    ops.iter().position(|o| o.key == key).map_or(key, |i| ops[if back { (i + n - 1) % n } else { (i + 1) % n }].key)
}

/// What is owed to him is paid in from here too.
pub(super) fn owed() -> Option<Action> {
    empire::view().owed.map(|(key, amount)| Action { key, label: format!("Collect {}", dollars(amount)), value: None, enabled: true, target: Target::Item, detail: None })
}

fn dollars(v: i64) -> String {
    money(v.unsigned_abs())
}

fn stand(o: &Op, v: &View) -> (String, Shown, [String; 3]) {
    match o.stand {
        Stand::Theirs(false) => (String::new(), Shown::Locked(tr("Own a business first")), [tr_args("Makes {0}", &[&tr(o.product)]), String::new(), String::new()]),
        Stand::Theirs(true) => (
            tr("For sale"),
            Shown::ForSale(if shop::free() { tr("Free") } else { dollars(o.price) }),
            [tr_args("Makes {0}", &[&tr(o.product)]), tr_args("Up to {0}, worth {1} at a buyer", &[&o.cap.to_string(), &dollars(o.most)]), String::new()],
        ),
        Stand::Lesson(left) => (
            tr_args("{0} still run it", &[o.gang]),
            Shown::Lesson { left: left.min(LESSON), of: LESSON },
            [tr("more to go"), tr("Teach them a lesson and they work for you."), String::new()],
        ),
        Stand::Runs => (
            v.load.as_ref().map_or_else(String::new, |l| tr_args("Carrying {0}", &[l])),
            Shown::Runs { stock: o.stock, cap: o.cap, supplies: o.supplies, supply_cap: o.supply_cap, worth: dollars(o.worth) },
            [
                tr_args("of {0} {1}", &[&o.cap.to_string(), &tr(o.product)]),
                if o.supplies == 0 { tr("Out of supplies") } else { tr_args("{0} of {1} supplies", &[&o.supplies.to_string(), &o.supply_cap.to_string()]) },
                if let Some(now) = &o.now { tr(now) } else if o.stock >= o.cap { tr("Full. Sell some.") } else { tr_args("Makes {0} an hour", &[&((o.rate * 10.).round() / 10.).to_string()]) },
            ],
        ),
    }
}

/// The page of operation `key`; None if it is not one. `all` its actions,
/// `at` the cursor among those that can be done.
pub(super) fn page(key: u32, all: &[Action], at: usize, notice: Option<String>) -> Option<Page> {
    let v = empire::view();
    let i = v.ops.iter().position(|o| o.key == key)?;
    let o = &v.ops[i];
    let (mut line, shown, words) = stand(o, &v);
    // (To rent: a box of its own, as a notice's; rented: under the name.)
    let mut notice = notice;
    if let Some(note) = &o.note {
        if matches!(o.stand, Stand::Theirs(_)) { notice = notice.or_else(|| Some(tr(note))) } else { line = tr(note) }
    }
    let act = |x: &Action| Act { name: tr(&x.label), price: x.value.as_deref().filter(|p| *p != "-").map(price_word).unwrap_or_default(), off: !x.enabled };
    let mut acts: Vec<Act> = all.iter().filter(|x| x.enabled).map(act).collect();
    let can = acts.len();
    if !matches!(o.stand, Stand::Theirs(_)) {
        acts.extend(all.iter().filter(|x| !x.enabled && x.key != key).map(act));
    }
    Some(Page {
        empire: Some(Empire {
            name: tr(o.name),
            line,
            photo: shop::details().iter().find(|d| d.key == key).and_then(|d| d.picture.clone()).filter(|p| p.exists()),
            stand: shown,
            words,
            at: (i, v.ops.len()),
            acts,
            chosen: at.min(can.saturating_sub(1)),
            hints: [tr("LB RB  Next place"), tr("B  Back")],
            notice,
        }),
        ..Page::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn op(key: u32, stand: Stand) -> Op {
        Op { key, name: "Sunrise RV Park Trailer", product: "pills", gang: "The Kingfishers", stand, price: 150_000, stock: 11, cap: 40, supplies: 24, supply_cap: 40, worth: 2_750, most: 10_000, rate: 8., now: None, note: None }
    }

    /// `LARP_PHONE_PAGE_OUT=<folder>`: the acid lab to rent, and rented.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_place_to_rent_says_so() {
        let lab = |stand, note: &str| Op { name: "Acid Lab", product: "sheets of acid", price: 100_000, stock: 12, cap: 20, supplies: 8, supply_cap: 20, worth: 12_000, most: 20_000, rate: 10., note: Some(note.into()), ..op(77, stand) };
        let act = |label: &str, value: &str| Action { key: 77, label: label.into(), value: Some(value.into()), enabled: true, target: Target::Item, detail: None };
        for (n, o, acts) in [
            ("sale", lab(Stand::Theirs(true), "Or rent it from Brian, $5,000 a day"), vec![act("Buy", "$100,000"), act("Rent from Brian", "$5,000 a day")]),
            ("rented", lab(Stand::Runs, "Rented from Brian, $5,000 a day"), vec![act("Buy it", "$100,000"), act("Fill supplies", "$2,400"), act("Give it back to Brian", "No charge")]),
        ] {
            let for_sale = matches!(o.stand, Stand::Theirs(_));
            empire::publish(View { ops: vec![o], ..View::default() });
            let p = page(77, &acts, 0, None).unwrap();
            let e = p.empire.as_ref().unwrap();
            assert!(if for_sale { e.notice.as_ref().is_some_and(|n| n.contains("Brian")) } else { e.notice.is_none() && e.line.contains("Brian") });
            if let Some(out) = std::env::var_os("LARP_PHONE_PAGE_OUT").map(std::path::PathBuf::from) {
                let raw: Vec<u8> = larp_gpu::phonescreen::draw(&p, 512, 1024).iter().flatten().copied().collect();
                std::fs::write(out.join(format!("lab-{n}.raw")), raw).unwrap();
            }
        }
    }

    #[test]
    fn the_places_go_round() {
        let ops = [op(1, Stand::Runs), op(2, Stand::Theirs(true)), op(3, Stand::Theirs(true))];
        assert_eq!((beside(&ops, 1, false), beside(&ops, 3, false), beside(&ops, 1, true), beside(&ops, 9, true)), (2, 1, 3, 9));
    }

    #[test]
    fn each_state_says_what_matters() {
        let v = View { load: Some("5 pills".into()), ..View::default() };
        let (line, shown, words) = stand(&op(1, Stand::Runs), &v);
        assert_eq!((line.as_str(), words), ("Carrying 5 pills", ["of 40 pills", "24 of 40 supplies", "Makes 8 an hour"].map(String::from)));
        assert!(matches!(shown, Shown::Runs { worth, .. } if worth == "$2,750"));
        let full = Op { stock: 40, supplies: 0, ..op(1, Stand::Runs) };
        assert_eq!(stand(&full, &v).2[1..], ["Out of supplies", "Full. Sell some."]);
        let (line, shown, _) = stand(&op(1, Stand::Lesson(20)), &v);
        assert_eq!((line.as_str(), shown), ("The Kingfishers still run it", Shown::Lesson { left: 8, of: 8 }));
        let (_, shown, words) = stand(&op(1, Stand::Theirs(true)), &v);
        assert_eq!((shown, words[1].as_str()), (Shown::ForSale("$150,000".into()), "Up to 40, worth $10,000 at a buyer"));
        assert!(matches!(stand(&op(1, Stand::Theirs(false)), &v).1, Shown::Locked(_)));
    }
}
