//! The three labs' stock on its way out (the owner, 2027-01-01: "hold lt and y
//! on tyrone to collect backpack when picking distribute remove whole sale since
//! this will replace that"): what he packs in Silk Alley lies in a backpack at
//! the meth lab and at the acid lab, where he picks it up with a held Y; at La
//! Casita Tyrone hands it to him, and it lies on the floor only while he is in
//! the hospital. And by plane to the north (shopflight.rs). The stock of crack
//! and meth and everything packed is Silk Alley's (shopalley.rs); the acid's is
//! the lab's own here.

use super::*;
use crate::shoprooms::alley::Heap as Share;
use crate::shoprooms::{alley, casita, cooks, dealer, flight, trap};
use std::sync::atomic::AtomicU32;

/// The actions' numbers among an operation's (`key`).
pub(super) const HIRE: usize = 11;
pub(super) const PACK: usize = 12;
pub(super) const UNPACK: usize = 13;
/// The skimmed brick of cocaine: the game has no crack, so this stands for 5 g
/// of it (an operation made it once: the item and its price, $900, are known).
pub(super) const BRICK: usize = 6;
/// What the meth brings here against a gram to a buyer of his own: all at once
/// and no risk of a bad buyer, so less.
const METH_SHARE: i64 = 50;
const ACID_SHARE: i64 = 70;
pub(crate) const PLACES: usize = 3;
const BAG: &str = "prop_am_con_bag_player_rucksack_01a";
const SITE: u32 = 0x5748_4f00;
const SHOWN: f32 = 40.0;
const REACH: f32 = 1.3;

struct Place {
    name: &'static str,
    /// Whose item (`PRODUCT_ITEMS`), how many grams each is (0: sheets), of what.
    op: usize,
    grams: u32,
    what: &'static str,
    /// The bag on the floor, and how it is turned (degrees).
    at: [f32; 3],
    heading: f32,
    /// Where he works there, and the way he looks then (radians): the bag's
    /// line is not there while he does.
    works: [f32; 3],
}

const ALL: [Place; PLACES] = [
    // Behind him when he is at the bench.
    Place { name: trap::HOUSE, op: BRICK, grams: 5, what: "crack", at: [-2867.4, -3350.2, 6.64], heading: 80.0, works: [-2867.75, -3352.05, std::f32::consts::PI] },
    // On the camper's floor, behind the bags from the stove.
    Place { name: "the meth lab", op: LAB, grams: METH_BAG, what: "meth", at: [-3839.0, -4954.95, LAB_FLOOR], heading: 90.0, works: [-3840.40, -4955.20, 1.66] },
    // Between the bench and the sheets on the floor.
    Place { name: "the Acid Lab", op: ACID, grams: 0, what: "acid", at: [-2950.0, -6366.6, ACID_FLOOR], heading: 30.0, works: [-2950.66, -6365.53, 4.739] },
];

fn place_of(op: usize) -> Option<usize> {
    ALL.iter().position(|p| p.op == op)
}

/// "250g of crack", "12 sheets of acid".
pub(crate) fn amount(w: usize, n: u32) -> String {
    let p = &ALL[w];
    if p.grams > 0 { format!("{}g of {}", n * p.grams, p.what) } else { units(p.op, n) }
}

/// A unit's price here, against the operation's own.
pub(super) fn share(op: usize, price: i64) -> i64 {
    price * match op { LAB => METH_SHARE, ACID => ACID_SHARE, _ => 100 } / 100
}

/// A bag (10 g) of meth or a sheet of acid out of the backpack in Key Lento,
/// wherever it was made and whoever has the lab now.
pub(crate) fn plain(w: usize) -> i64 {
    share(ALL[w].op, crate::business::upgrades::unit(&OPS[ALL[w].op]))
}

pub(crate) fn worth(w: usize, n: u32) -> i64 {
    i64::from(n) * crate::shopfence::pays(crate::shopbag::PRODUCT_ITEMS[ALL[w].op])
}

/// How many units could go in a bag at `w` now: nothing a buyer of his waits for.
fn ready(w: usize, acid: u32) -> u32 {
    match ALL[w].op {
        BRICK if trap::owned() => alley::crack_free() / ALL[w].grams,
        LAB => alley::meth_free() / ALL[w].grams,
        ACID => acid,
        _ => 0,
    }
    .min(crate::shopbag::CARRY_MOST)
}

/// For Silk Alley, whose state can't wait for this one: each lab as it stands.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Told {
    pub(crate) owned: bool,
    pub(crate) supplies: u32,
    pub(crate) cap: u32,
    /// The acid lab's alone.
    pub(crate) stock: Share,
    /// What filling its supplies costs; 0: nothing to buy.
    pub(crate) fill: u32,
    pub(crate) hired: bool,
    pub(crate) doing: cooks::Doing,
    /// By the police.
    pub(crate) shut: bool,
}

static TOLD: Mutex<[Told; PLACES]> = Mutex::new([Told { owned: false, supplies: 0, cap: 0, stock: Share { n: 0, cook: 0 }, fill: 0, hired: false, doing: cooks::Doing::Nobody, shut: false }; PLACES]);
/// The grams of meth on the lab's floor and on him.
static LOOSE: AtomicU32 = AtomicU32::new(0);

pub(crate) fn told() -> [Told; PLACES] {
    *TOLD.lock().unwrap_or_else(|e| e.into_inner())
}

/// By plane to the north (shopflight.rs), of `free` grams (or sheets): what is on
/// the button, whether it can be pressed, about what one brings.
pub(crate) fn way_north(w: usize, free: u32) -> (String, bool, u32) {
    let lies = if w == 0 { casita::tray() } else { 0 };
    let each = ALL[w].grams.max(1);
    let n = ((free + lies) / each).min(crate::shopbag::CARRY_MOST);
    let (tag, can) = flight::word(w, (n > 0).then(|| if ALL[w].grams == 0 { format!("{n} sheets") } else { format!("{}g", n * each) }));
    (tag, can, (flight::pays(worth(w, 1)) / i64::from(each)).clamp(0, 100_000) as u32)
}

/// The action's number for `lists`.
pub(super) const LISTS: usize = 9;

/// The button that puts his meth in Silk Alley's stock ("okay now how we sell
/// that in silk alley", the owner, 2026-12-29: it was in his Stash Bag).
pub(crate) fn adds() -> (String, bool) {
    match LOOSE.load(Ordering::Relaxed) {
        0 => ("No meth".into(), false),
        n => (format!("Add {n}g"), true),
    }
}

pub(crate) fn add() {
    ask(key(LAB, LISTS));
}

/// The meth on the lab's floor and in his bag goes in Silk Alley's stock.
///
/// # Safety
/// As `call`.
pub(super) unsafe fn lists(image: usize, inventory: u32, e: &mut Empire) -> String {
    if e.bag.is_some() || e.job.is_some() || e.drop.is_some() {
        return "Try again in a moment.".to_owned();
    }
    let Some((floor, _)) = alley::takes_meth(e.ops[LAB].stock, METH_BAG, true) else { return "Try again in a moment.".to_owned() };
    e.ops[LAB].stock -= floor;
    let asked = e.goods[LAB].min(alley::meth_room() / METH_BAG);
    if asked > 0 {
        // SAFETY: by contract.
        match unsafe { crate::shopbag::sell(image, inventory, crate::shopbag::PRODUCT_ITEMS[LAB], asked) } {
            Ok(t) => {
                e.bag = Some((t, BagJob::List { asked, floor }));
                return "Adding your meth to Silk Alley.".to_owned();
            }
            Err(why) if floor == 0 => return format!("Not added: {why}"),
            Err(_) => {}
        }
    }
    listed(floor)
}

/// `moved` bags of the `asked` came out of his Stash Bag.
pub(super) fn lands(e: &mut Empire, moved: u32, floor: u32) -> String {
    let got = alley::takes_meth(moved, METH_BAG, true).map_or(0, |t| t.0);
    // (Silk Alley was busy: in the bag at the lab, not lost.)
    e.waits[1] += moved - got;
    if got < moved { format!("{} at the meth lab. Try again there.", amount(1, moved - got)) } else { listed(floor + got) }
}

fn listed(n: u32) -> String {
    if n == 0 { "Your meth stock is full. Sell some first.".to_owned() } else { format!("{} added to Silk Alley. Buyers will text you.", amount(1, n)) }
}

/// Pressed there: the supplies filled, a cook hired or let go, acid packed or
/// put back. (Done on the empire's own tick.)
pub(crate) fn buys(w: usize) {
    ask(key(ALL[w].op, 1));
}

pub(crate) fn hires(w: usize) {
    ask(key(ALL[w].op, HIRE));
}

static SHEETS: AtomicU32 = AtomicU32::new(0);

pub(crate) fn packs(n: u32) {
    SHEETS.store(n, Ordering::Relaxed);
    ask(key(ACID, PACK));
}

pub(crate) fn unpacks() {
    ask(key(ACID, UNPACK));
}

/// The action's number for a flight north.
pub(super) const NORTH: usize = 10;

pub(crate) fn asked_north(w: usize) {
    ask(key(ALL[w].op, NORTH));
}

impl Empire {
    /// The acid lab's stock, and how much of it the cook made: whatever became
    /// less of it since (picked up, robbed) took his part along.
    pub(super) fn acid(&mut self) -> Share {
        let now = self.ops[ACID].stock;
        if now < self.acid.n {
            self.acid.take(self.acid.n - now);
        }
        self.acid.n = now;
        self.acid
    }

    pub(super) fn set_acid(&mut self, h: Share) {
        (self.acid, self.ops[ACID].stock, self.ops[ACID].full_since) = (h, h.n, 0);
    }
}

/// Sheets of the acid lab in the backpack, or back: the words.
pub(super) fn sheets(e: &mut Empire, pack: bool) -> String {
    let mut h = e.acid();
    let text = if pack {
        alley::packs_sheets(&mut h, SHEETS.load(Ordering::Relaxed))
    } else {
        let Some(back) = alley::unpacks_sheets() else { return "Try again in a moment.".to_owned() };
        h.add(back);
        format!("{} back in your stock.", units(ACID, back.n))
    };
    e.set_acid(h);
    text
}

/// A cook for place `op`, or no more.
pub(super) fn hire(e: &mut Empire, op: usize) -> String {
    let Some(w) = place_of(op) else { return "Nobody cooks here.".to_owned() };
    if !owned(e, w) {
        return "Buy it first.".to_owned();
    }
    let c = &mut e.cooks[w];
    *c = cooks::Cook { hired: !c.hired, ..Default::default() };
    let hired = c.hired;
    tracing::info!("cooks: {} at {}", if hired { "hired" } else { "let go" }, ALL[w].name);
    e.next_waits_ms = 0;
    match (hired, w) {
        (true, _) => format!("You hired a cook for {}. They use the supplies there and take {}% of every sale of what they make.", ALL[w].name, cooks::cut()),
        (false, 2) => "You let the cook go. The Acid Lab only makes acid while you're there.".to_owned(),
        (false, _) => format!("You let the cook go. You cook at {} yourself.", ALL[w].name),
    }
}

fn owned(e: &Empire, w: usize) -> bool {
    if w == 0 { trap::owned() } else { e.ops[ALL[w].op].owned }
}

/// The cooks' work in `ms` of the real time (as much as the game's clock went
/// on, also in a sleep).
pub(super) fn cook(e: &mut Empire, ms: u64) {
    for w in 0..PLACES {
        if !owned(e, w) {
            e.cooks[w] = cooks::Cook::default();
            continue;
        }
        if !e.cooks[w].hired {
            e.cooks[w] = cooks::Cook::default();
            continue;
        }
        let op = ALL[w].op;
        let s = e.ops[op];
        let (supplies, room, shut, speed) = match w {
            0 => (trap::supplies(), alley::batch_room(0), false, 100),
            1 => (s.supplies, alley::batch_room(1), s.shut > 0 || e.blast.is_some(), speed(&s, op)),
            _ => (s.supplies, s.cap(&OPS[op]).saturating_sub(s.stock) / cooks::MAKES[2], s.shut > 0 || e.trouble.is_some(), speed(&s, op)),
        };
        let n = e.cooks[w].works(ms, supplies / cooks::USES[w], room, shut, speed);
        for _ in 0..if w == 0 { n } else { 0 } {
            trap::uses_one();
        }
        if n > 0 {
            let made = n * cooks::MAKES[w];
            match w {
                2 => {
                    let mut h = e.acid();
                    h.add(Share { n: made, cook: made });
                    e.set_acid(h);
                }
                _ => alley::cooked(w, made),
            }
            if w > 0 {
                e.ops[op].supplies -= n * cooks::USES[w];
            }
            tracing::info!("cooks: {n} batches at {}, {:?}", ALL[w].name, e.cooks[w].doing);
        }
        if let Some(text) = e.cooks[w].news(w) {
            crate::shoppopup::text("Your cook", crate::shopcontacts::portrait("buyer"), text);
        }
    }
    cooks::known(&e.cooks, std::array::from_fn(|w| owned(e, w)));
}

/// By its equipment.
fn speed(s: &OpState, op: usize) -> u32 {
    (s.rate(&OPS[op]) / OPS[op].rate().max(0.001) * 100.0).clamp(10.0, 1_000.0) as u32
}

/// `n` units back in the stock of place `w`, of which the cook made so many in a
/// thousand: how many went; None while it is busy.
fn put_back(e: &mut Empire, w: usize, n: u32, by_cook: u32) -> Option<u32> {
    // (Silk Alley counts crack in tenths of a gram.)
    let each = [ALL[0].grams * 10, ALL[1].grams, 1][w];
    let all = Share { n: n * each, cook: n * each * by_cook.min(1_000) / 1_000 };
    if w < 2 {
        return alley::given_back(w, all, each).map(|h| h.n / each);
    }
    let mut h = e.acid();
    h.add(all);
    e.set_acid(h);
    Some(n)
}

/// All that can go out of the stock of place `w`: how many units and how much of
/// it, in a thousand, the cook made, or why not.
fn take_out(e: &mut Empire, w: usize) -> Result<(u32, u32), String> {
    let p = &ALL[w];
    // What he cooked and left lying is his to sell too.
    if p.op == BRICK && !casita::clears_tray() {
        return Err("Try again in a moment.".to_owned());
    }
    let n = ready(w, e.ops[ACID].stock);
    let took = if n == 0 { None } else {
        match w {
            0 => alley::sells_crack(n * p.grams),
            1 => alley::sells_meth(n * p.grams),
            _ => {
                let mut h = e.acid();
                let got = h.take(n);
                e.set_acid(h);
                Some(got)
            }
        }
    };
    match took {
        Some(h) => Ok((n, (u64::from(h.cook) * 1_000 / u64::from(h.n.max(1))) as u32)),
        None => Err(format!("No stock at {}.", p.name)),
    }
}

/// "Fly it north": the stock to Southpoint (shopflight.rs), or back from there.
pub(super) fn north(e: &mut Empire, op: usize) -> String {
    let Some(w) = place_of(op) else { return "Nothing to fly here.".to_owned() };
    let n = flight::waits(w);
    if n > 0 {
        let Some(back) = put_back(e, w, n, flight::by_cook()) else { return "Try again in a moment.".to_owned() };
        flight::takes_back(back);
        return if back == 0 { "Your stock is full. Fly it instead.".to_owned() } else { format!("{} back in your stock.", amount(w, back)) };
    }
    if let Some(why) = flight::refuses() {
        return why.to_owned();
    }
    match take_out(e, w) {
        Ok((n, by_cook)) => {
            flight::puts(w, n, by_cook);
            format!("{} is at Southpoint Airfield. Put your plane on the runway and load it.", amount(w, n))
        }
        Err(why) => why,
    }
}

/// The backpack lies at `w` for him.
fn lies(w: usize) -> Option<String> {
    alley::waits_at(w).filter(|_| match w {
        0 => trap::in_hospital(),
        1 => !dealer::here(dealer::METH),
        _ => !dealer::here(dealer::ACID),
    })
}

/// The bags in the world, and what Silk Alley shows.
///
/// # Safety
/// As `call`.
pub(super) unsafe fn show(image: usize, e: &mut Empire) {
    // (Bags of a save from before, for the wholesale there was: in the stock.)
    for w in 0..PLACES {
        if e.waits[w] > 0 {
            e.waits[w] -= put_back(e, w, e.waits[w], 0).unwrap_or(0);
        }
    }
    // The man at the meth lab is out: a bag of what was cooked by hand.
    if e.ops[LAB].stock > 0 && dealer::wants() && let Some((1, _)) = alley::takes_meth(1, METH_BAG, false) {
        e.ops[LAB].stock -= 1;
    }
    let mut acid = e.acid();
    let was = acid.n;
    dealer::takes_sheets(&mut acid);
    if acid.n != was {
        e.set_acid(acid);
    }
    let told = std::array::from_fn(|w| {
        let (i, s) = (ALL[w].op, e.ops[ALL[w].op]);
        let mut t = Told { owned: owned(e, w), hired: e.cooks[w].hired, doing: e.cooks[w].doing, shut: w > 0 && s.shut > 0, ..Told::default() };
        if w > 0 {
            (t.supplies, t.cap) = (s.supplies, s.supply_cap(&OPS[i]));
            if s.shut == 0 {
                t.fill = (i64::from(t.cap.saturating_sub(t.supplies)) * crate::business::upgrades::supply_cost(&OPS[i])).clamp(0, 1_000_000_000) as u32;
            }
        }
        if w == 2 {
            t.stock = acid;
        }
        t
    });
    *TOLD.lock().unwrap_or_else(|e| e.into_inner()) = told;
    LOOSE.store((e.ops[LAB].stock + e.goods[LAB]) * METH_BAG, Ordering::Relaxed);
    for (w, p) in ALL.iter().enumerate() {
        let (k, there) = (SITE | w as u32, lies(w).is_some());
        crate::shoprooms::set_site(k, p.at, if there { SHOWN } else { 0.0 });
        // SAFETY: by contract.
        let prop = if there { unsafe { casita::true_size(image, BAG) }.ok().flatten().map(|s| casita::put(BAG, s, p.at, p.heading)) } else { None };
        crate::shoprooms::set_site_extras(k, prop.into_iter().collect());
    }
}

/// He is at his work there and looks at it (within 70 degrees): its line, not
/// the bag's. They were a step apart and jumped from one to the other ("the
/// prompts are hard to choose they are too close", the owner, 2026-12-29); now
/// he turns to the one he wants.
fn at_work(p: &Place, pos: [f32; 3], looks: f32) -> bool {
    let [x, y, way] = p.works;
    (pos[0] - x).hypot(pos[1] - y) < 1.3 && (looks - way).cos() > 0.34
}

/// The bag he stands at.
pub(super) fn at(pos: [f32; 3], looks: f32) -> Option<(usize, f32)> {
    (0..PLACES).filter(|&w| lies(w).is_some()).map(|w| (w, (pos[0] - ALL[w].at[0]).hypot(pos[1] - ALL[w].at[1]))).find(|&(w, d)| d < REACH && !at_work(&ALL[w], pos, looks) && (-0.5..2.2).contains(&(pos[2] - ALL[w].at[2])))
}

pub(super) fn lies_at(w: usize) -> [f32; 3] {
    ALL[w].at
}

pub(super) fn line(w: usize) -> String {
    format!("Hold Y   Take the backpack ({})", lies(w).unwrap_or_default())
}

/// (`wholesale`: until its stock has room for it.)
pub(super) fn save_lines(e: &Empire) -> Vec<String> {
    let [a, b, c] = e.waits;
    let mut v = Vec::new();
    if a + b + c > 0 {
        v.push(format!("e wholesale casita {a} meth {b} acid {c}"));
    }
    if e.cooks.iter().any(|c| c.hired) || e.acid.cook > 0 {
        let [a, b, c] = e.cooks.map(|c| if c.hired { c.at as i64 } else { -1 });
        v.push(format!("e cooks casita {a} meth {b} acid {c} made {}", e.acid.cook));
    }
    v
}

pub(super) fn restore_cooks(e: &mut Empire, w: &[&str]) {
    let n = |name: &str| crate::modsave::field::<i64>(w, name).unwrap_or(-1);
    // (`told`: what he wrote before he does not write at every load.)
    e.cooks = ["casita", "meth", "acid"].map(|p| if n(p) < 0 { cooks::Cook::default() } else { cooks::Cook { hired: true, at: n(p).min(100_000_000) as u64, told: true, ..Default::default() } });
    let stock = e.ops[ACID].stock;
    e.acid = Share { n: stock, cook: n("made").clamp(0, i64::from(stock)) as u32 };
}

pub(super) fn restore(w: &[&str]) -> [u32; PLACES] {
    ["casita", "meth", "acid"].map(|n| crate::modsave::field::<u32>(w, n).unwrap_or(0).min(crate::shopbag::CARRY_MOST))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cooks_acid_goes_out_with_his_share() {
        let mut e = Empire::new();
        e.ops[ACID] = OpState { owned: true, stock: 10, supplies: 12, ..OpState::default() };
        assert!(hire(&mut e, ACID).contains("hired") && hire(&mut e, LAB).starts_with("Buy"));
        cook(&mut e, 10 * 60_000);
        assert_eq!((e.ops[ACID].stock, e.ops[ACID].supplies, e.acid()), (15, 7, Share { n: 15, cook: 5 }));
        assert_eq!(save_lines(&e), ["e cooks casita -1 meth -1 acid 0 made 5"]);
        let mut f = Empire::new();
        f.ops = e.ops;
        restore_cooks(&mut f, &["cooks", "casita", "-1", "meth", "-1", "acid", "0", "made", "5"]);
        assert!(f.cooks[2].hired && !f.cooks[0].hired && f.acid() == e.acid());
        // Three picked up off the floor: one of them the cook's.
        e.ops[ACID].stock = 12;
        assert_eq!(e.acid(), Share { n: 12, cook: 4 });
        // North, and back.
        assert_eq!(take_out(&mut e, 2), Ok((12, 333)));
        assert_eq!((e.ops[ACID].stock, put_back(&mut e, 2, 12, 333), e.acid()), (0, Some(12), Share { n: 12, cook: 3 }));
        assert!(hire(&mut e, ACID).contains("let the cook go") && !e.cooks[2].hired);
    }

    #[test]
    fn the_words_and_the_prices() {
        assert_eq!((amount(0, 50), amount(1, 4), amount(2, 1)), ("250g of crack".into(), "40g of meth".into(), "1 sheet of acid".into()));
        // (The least of all ways, for all of it at once. Crack: $100 a gram,
        // under Tyrone's 120.)
        assert_eq!(worth(0, 1), 500);
        assert_eq!((share(LAB, 1_500), share(ACID, 1_100)), (750, 770));
        assert_eq!(restore(&["wholesale", "casita", "3", "meth", "4", "acid", "500"]), [3, 4, 99]);
    }

    #[test]
    fn he_looks_at_the_bag_or_at_his_work() {
        for p in &ALL {
            assert!(!at_work(p, [p.at[0] + 0.5, p.at[1], p.at[2] + 1.0], p.works[2] + 3.0));
        }
        let between = [-3839.4, -4955.0, 3.4];
        assert!(at_work(&ALL[1], between, 1.66) && !at_work(&ALL[1], between, 1.66 + 3.0));
        for (w, i) in [(1, LAB), (2, ACID)] {
            let s = OPS[i].spot;
            assert!(at_work(&ALL[w], [s[0], s[1], s[2]], s[3]));
        }
    }
}
