//! La Casita as a business (the owner's words, 2026-12-28): bought on the
//! Underworld page among the operations; its stock is the crack Silk Alley
//! lists too, one stock for both. He sells it himself at the door
//! (shopalley.rs), or Tyrone does, who works for him: he sells by the gram
//! while time passes, keeps a cut, and leaves the cash on the bench, where it
//! is picked up (shopcasita.rs). Tyrone has a thread in Messages from the day
//! the house is bought. Kept with the save as `trap ...`.

use super::{alley, call};
use crate::modsave::{self, field};
use crate::shopempire;
use crate::shopmap::{Marker, Status, Want};
use crate::shopmoney::{self, Ask as Money, money};
use larp_hle::settings::shop::{self as menu, chat::{Contact, Line, Sticker, Who}, empire};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard};

/// Its row among the operations' (whose places are far below 0xff).
pub(crate) const KEY: u32 = 0xe3e0_0ff0;
const SELLER: u32 = KEY | 1;
/// Supplies from Juan, ordered on the page (the owner, 2026-12-29: "in la
/// casita tab have an option to order from juan"): these and the next two are
/// his three packages (`alley::LOADS`).
const ORDER: u32 = KEY | 2;
const ORDERS: usize = alley::LOADS.len();

fn order_name(p: usize) -> String {
    let n = alley::LOADS[p].1;
    format!("{n} {} from Juan", if n == 1 { "batch" } else { "batches" })
}

/// The guards at the door come with this, as every operation has one (the
/// owner, 2027-01-01: "the guard in la casita are with the security upgrade").
/// It costs the same share of the price as theirs.
const SECURITY: u32 = KEY | 5;
const SECURITY_NAME: &str = "Security (3 guards)";

static GUARDED: AtomicBool = AtomicBool::new(false);

/// He owns it and its security: its guards stand there.
pub(super) fn guarded() -> bool {
    owned() && GUARDED.load(Ordering::Relaxed)
}

fn security_price() -> u32 {
    shopempire::security_of(PRICE.into()).clamp(0, i64::from(u32::MAX)) as u32
}

/// The order `key` is for.
fn order_of(key: u32) -> Option<usize> {
    key.checked_sub(ORDER).map(|p| p as usize).filter(|p| *p < ORDERS)
}
pub(crate) const HOUSE: &str = "La Casita";
/// (The owner's name for him, 2026-12-28.)
/// (Renamed by the owner, 2027-01-01, for the game has a Tyrone of its own, the
/// fence. In the code and its comments he keeps the old name, and his picture.)
pub(crate) const NAME: &str = "Raymond";
pub(crate) const ABOUT: &str = "Cook crack at the bench, or hire a cook in Silk Alley, and it goes into your stock. Pick who sells it: Raymond, who leaves the cash on the counter, or you, on Silk Alley: at the front door, or out of your backpack to buyers on the map. Or both. Security puts three guards at the house.";
/// Where the icon is: before the front door.
const DOOR: [f32; 3] = [-2872.6, -3336.8, 6.4];
/// What it costs (less than the other two labs: rocks are small money).
const PRICE: u32 = 60_000;
/// He sells one gram in so many in-game seconds; it brings so much, less his
/// cut (a fifth). A batch is gone in under three in-game hours.
const GRAM_EVERY: i64 = 360;
const GRAM: u32 = 150;
const CUT: u32 = 20;
/// No more cash than this lies there: then he waits for him to come by.
const CASH_MOST: u32 = 15_000;
/// Time that went by at once (a sleep) counts so far.
const AT_ONCE: i64 = 12 * 3_600;

/// He is `known` to own it: read by the doors, the alley and the house, some
/// of them with their own state locked.
static OWNED: AtomicBool = AtomicBool::new(false);

pub(crate) fn owned() -> bool {
    OWNED.load(Ordering::Relaxed)
}

/// What the bench cooks from (the owner, 23:31 UTC: "buying supplies from juan,
/// he says okay he will give it to tyrone"): one for each cook. Those there, and
/// those paid for that Juan has yet to bring. (Apart from the state: the alley
/// and the bench ask with their own locked.)
static SUPPLIES: AtomicU32 = AtomicU32::new(0);
static COMING: AtomicU32 = AtomicU32::new(0);
pub(crate) const SUPPLY_CAP: u32 = 20;
/// There when he buys the house (and in a save from before there were any).
const FIRST: u32 = 3;
/// So long after he is paid Juan is at the house.
const BRINGS_MS: u64 = 60_000;

/// Cooks there are supplies for.
pub(crate) fn supplies() -> u32 {
    SUPPLIES.load(Ordering::Relaxed)
}

/// More of them are paid for and on the way.
pub(super) fn coming() -> u32 {
    COMING.load(Ordering::Relaxed)
}

/// One cook is done.
pub(crate) fn uses_one() {
    let _ = SUPPLIES.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_sub(1));
}

/// Tyrone was hurt fighting beside him: he is in the hospital as long as a
/// friend is, and neither sells nor fights till he is out ("if he dies he wont
/// be able to until he gets out of the hospital", the owner, 2026-12-31).
static ILL: AtomicBool = AtomicBool::new(false);

pub(crate) fn in_hospital() -> bool {
    ILL.load(Ordering::Relaxed)
}

pub(super) fn hurt(clock: i64) {
    ILL.store(true, Ordering::Relaxed);
    DEALS.store(false, Ordering::Relaxed);
    let mut s = state();
    s.kept.ill = (clock + super::guards::WARD_S).max(1);
    s.due.clear();
    s.due.push((crate::shop::now_ms() + 40_000, "im in the hospital. they got me good. nobody sells till im out".into()));
    tracing::info!("trap: Raymond is in the hospital until {} (now {clock})", s.kept.ill);
}

/// Tyrone sells, for the alley (which never asks for the state here); and he is
/// to start or stop, pressed there.
static DEALS: AtomicBool = AtomicBool::new(false);
static FLIP: AtomicBool = AtomicBool::new(false);

pub(super) fn deals() -> bool {
    DEALS.load(Ordering::Relaxed)
}

pub(super) fn flip() {
    FLIP.store(true, Ordering::Relaxed);
}

/// What a gram brings by him, his cut off.
pub(super) fn a_gram() -> u32 {
    brings(1)
}

/// Juan was paid for `n`.
pub(super) fn ordered(n: u32) {
    COMING.fetch_add(n, Ordering::Relaxed);
}

/// The tests that count supplies, one at a time.
#[cfg(test)]
pub(super) static ALONE: Mutex<()> = Mutex::new(());

#[cfg(test)]
pub(super) fn unordered(n: u32) {
    COMING.fetch_sub(n, Ordering::Relaxed);
}

/// (The owner, 23:49 UTC: "the 1 cook and 5 cook thing is confusing".)
fn batches(n: u32) -> String {
    format!("{n} {} ({}g)", if n == 1 { "batch" } else { "batches" }, n * 28)
}

/// In its rooms: the doors stay open for him till he is out, whoever's it is.
pub(crate) fn in_the_rooms(p: [f32; 3]) -> bool {
    (-2870.0..-2861.0).contains(&p[0]) && (-3354.0..-3335.0).contains(&p[1]) && (5.5..10.5).contains(&p[2])
}

/// Who sells the stock: one choice on the page (the owner, 2026-12-28: "make
/// the mod less confusing"; it was two switches).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Seller {
    Nobody,
    Tyrone,
    You,
    Both,
}

impl Seller {
    fn now(deals: bool, listed: bool) -> Seller {
        match (deals, listed) {
            (false, false) => Seller::Nobody,
            (true, false) => Seller::Tyrone,
            (false, true) => Seller::You,
            (true, true) => Seller::Both,
        }
    }

    /// (Nobody comes only from Silk Alley's own switch.)
    fn next(self) -> Seller {
        match self {
            Seller::Nobody | Seller::Both => Seller::Tyrone,
            Seller::Tyrone => Seller::You,
            Seller::You => Seller::Both,
        }
    }

    /// On the button, beside the stock, and what it means.
    fn words(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Seller::Nobody => ("Nobody", "Not selling", "Nobody is selling it. Pick who sells."),
            Seller::Tyrone => ("Raymond", "Raymond is selling", "Raymond sells it. Cash goes on the counter."),
            Seller::You => ("You", "You are selling", "Buyers text you on Silk Alley."),
            Seller::Both => ("Both", "Both are selling", "Raymond sells, and buyers text you too."),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Kept {
    owned: bool,
    /// Tyrone sells.
    deals: bool,
    cash: u32,
    /// Grams he sold in all.
    sold: u32,
    /// Tyrone is in the hospital until then by the game's clock, else 0.
    ill: i64,
    /// The guards are paid for.
    security: bool,
}

impl Kept {
    fn lines(&self) -> Vec<String> {
        if !self.owned {
            return Vec::new();
        }
        vec![format!("trap s owned 1 deals {} cash {} sold {}{}{}", u8::from(self.deals), self.cash, self.sold, if self.ill != 0 { format!(" ill {}", self.ill) } else { String::new() }, if self.security { " security 1" } else { "" })]
    }

    fn parse(lines: &[String]) -> Kept {
        let Some(w) = modsave::tagged(lines, "trap").next() else { return Kept::default() };
        let n = |name: &str| field::<u32>(&w, name).unwrap_or(0);
        Kept { owned: n("owned") == 1, deals: n("deals") == 1, cash: n("cash").min(CASH_MOST), sold: n("sold"), ill: field::<i64>(&w, "ill").unwrap_or(0), security: n("security") == 1 }
    }
}

/// What Tyrone last wrote about: he says each once, till it is over.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Told {
    Nothing,
    Empty,
    Full,
}

struct State {
    kept: Kept,
    asked: Vec<u32>,
    /// The ticket, and whether it is for the security.
    paying: Option<(u64, bool)>,
    next: u64,
    /// The title's time he has sold up to, and what is over of it.
    epoch: i64,
    told: Told,
    log: Vec<(Who, String)>,
    due: Vec<(u64, String)>,
    unread: u32,
    said: usize,
    /// Which small talk is offered, and when he next writes by himself.
    turn: usize,
    chats: u64,
    photo: Option<Option<PathBuf>>,
    /// When Juan brings what is coming.
    brings: Option<u64>,
}

static STATE: Mutex<State> = Mutex::new(State::new());

impl State {
    const fn new() -> State {
        State { kept: Kept { owned: false, deals: false, cash: 0, sold: 0, ill: 0, security: false }, asked: Vec::new(), paying: None, next: 0, epoch: 0, told: Told::Nothing, log: Vec::new(), due: Vec::new(), unread: 0, said: 0, turn: 0, chats: 0, photo: None, brings: None }
    }
}

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

// What he says to his face.
const HELLO: &[&str] = &[
    "What's good, boss?", "Corner's quiet tonight. I like quiet.", "You smell like baking soda, bro.", "Don't touch the radio. That's my station.",
    "Somebody knocked at 4 AM. I ain't open the door.", "This lamp is the nicest thing in this house.", "My cousin wants a job. Say no. Please.",
    "I been standing here so long my shadow left.", "You ever clean this place? Me neither.", "Lady next door brought me a plate. She's good people.",
    "Rent free, smoke free... well, one of those.", "I told them no credit. They cried. I said no credit.", "One day we get a couch.", "If a guy named Marcus comes, I'm not here.",
];
const DRY: &[&str] = &["We're out, boss. Get on that stove.", "Got people outside and nothing to give 'em.", "Shelf's empty. Cook something.", "I'm just decoration right now. Cook."];
const HEAPS: &[&str] = &["We're loaded. Give me time to move it.", "That's a lot of product under one roof. Just saying.", "Slow down, chef. I only got two hands."];
const RICH: &[&str] = &["Your money's on the counter. Go get it before I get ideas.", "Cash is on the counter, boss. I counted it twice.", "Take your bread off the counter. It's making me nervous."];
const BENCHED: &[&str] = &["You said you're selling it yourself. So I'm chilling.", "I'm off the clock. Text me when you want me on the corner.", "You handle the door, I handle the vibes."];

// What he writes.
const WELCOME: [&str; 4] = ["yo its raymond. heard you got the casita", "i know everybody on this block. you cook, i sell. i keep 20 percent", "cash goes on the counter. come get it when you want", "i got supplies here for 3 batches. a batch is 28g. need more, text juan. he drops it off with me"];
const NO_SUPPLIES: &[&str] = &["we out of supplies too. text juan", "no product and no supplies. hit up juan", "cant cook air boss. order supplies from juan"];
const BROUGHT: &[&str] = &["juan came by. dude dont smile. we got", "supplies just landed. juan said dont call him at night. we got", "juan dropped it off and left without a word. we got", "got the supplies from juan. i signed for it with a fake name. we got"];
const EMPTY: &[&str] = &["we out. come cook", "shelf empty boss. people asking", "nothing left to sell. need you on that stove", "im turning people away out here. cook something"];
const FULL: &[&str] = &["bench is full of cash. come get it, im not selling more till you do", "too much money sitting here. come pick it up", "yo come get this bread. i stopped selling"];
const SMALL: &[&str] = &[
    "somebody tried to pay me with a toaster", "cops rolled by. kept rolling. we good", "the pizza guy asked for a discount. on the product", "found a raccoon in the kitchen. he works here now",
    "dude paid all in quarters. i counted every one", "neighbor playing the same song 6 hours. pray for me", "business is good. feet hurt", "guy said he knows you. i said nobody knows him",
    "lights flickered. i held the lamp like a bat", "you want anything from the store", "some guy offered to buy the couch. we dont have a couch", "i named the trash bags",
];

/// What he can text: his number, his words.
const HOW: u8 = 0;
const SELL: u8 = 1;
const STOP: u8 = 2;
const TALK: u8 = 10;
const TALKS: [(&str, &[&str]); 5] = [
    ("Anybody been around?", &["just the regulars", "one guy in a suit. didnt like him", "same faces. different excuses"]),
    ("You good over there?", &["im good. floor aint", "always", "hungry but good"]),
    ("Keep your eyes open", &["both of em", "thats the job", "i sleep with one open. looks weird"]),
    ("Don't smoke the product", &["just cigs. swear on my cousin", "i would never. today", "relax boss"]),
    ("Good work", &["put that on a check", "i know", "appreciate that fr"]),
];
const LOG: usize = 16;

/// He gets `cash` for `grams` sold, his cut off.
fn brings(grams: u32) -> u32 {
    grams * GRAM * (100 - CUT) / 100
}

/// How many grams he sells in `seconds` with `stock` grams there and `cash` on
/// the bench; the seconds used up.
fn sells(seconds: i64, stock: u32, cash: u32) -> (u32, i64) {
    let n = (seconds / GRAM_EVERY).clamp(0, i64::from(stock.min((CASH_MOST - cash.min(CASH_MOST)).div_ceil(brings(1)))));
    (n as u32, n * GRAM_EVERY)
}

impl State {
    fn way(&mut self, all: &[&str]) -> String {
        self.said = self.said.wrapping_add(1);
        all[self.said % all.len()].to_owned()
    }

    fn write(&mut self, who: Who, text: String) {
        if who == Who::Friend {
            self.unread += 1;
            crate::shoppopup::text(NAME, crate::shopcontacts::portrait("tyrone"), &text);
        }
        self.log.push((who, text));
        let over = self.log.len().saturating_sub(LOG);
        self.log.drain(..over);
    }

    /// How it goes, for him who asks.
    fn report(&self, grams: u32) -> String {
        let k = &self.kept;
        if k.ill != 0 {
            return "still in the hospital. food is bad. ill be back on the corner soon".into();
        }
        let cash = if k.cash > 0 { format!("{} on the counter", money(k.cash.into())) } else { "no cash on the counter yet".into() };
        let cash = format!("{}. {cash}", match (supplies(), coming()) {
            (0, 0) => "no supplies, text juan".into(),
            (0, _) => "juan is on his way with supplies".into(),
            (n, _) => format!("supplies for {}", batches(n)),
        });
        match (grams, k.deals) {
            (0, _) => format!("we out of product. {cash}"),
            (n, true) => format!("{n}g left. {cash}"),
            (n, false) => format!("{n}g here. im not selling, you said you got it. {cash}"),
        }
    }

    fn sent(&mut self, reply: u8, now: u64, grams: u32) {
        let Some((_, words)) = self.replies().into_iter().find(|r| r.0 == reply) else { return };
        self.write(Who::Me, words.into());
        let t = match reply {
            HOW => self.report(grams),
            SELL => {
                self.kept.deals = true;
                self.told = Told::Nothing;
                self.way(&["bet. im on it", "say less. im outside", "aight back on the corner"])
            }
            STOP => {
                self.kept.deals = false;
                // ("I got it": then buyers come to him.)
                alley::list_crack(true);
                self.way(&["aight its all you", "cool. im just gonna stand here then", "ok boss. dont short em"])
            }
            n => {
                let all = TALKS[usize::from(n - TALK) % TALKS.len()].1;
                self.turn += 1;
                self.way(all)
            }
        };
        self.due.push((now + 1_500, t));
    }

    fn replies(&self) -> Vec<(u8, &'static str)> {
        let t = self.turn % TALKS.len();
        vec![(HOW, "How's business?"), if self.kept.deals { (STOP, "Stop selling, I got it") } else { (SELL, "Start selling for me") }, (TALK + t as u8, TALKS[t].0)]
    }

    /// The time that went by: grams gone, cash there. What he has to say of it.
    fn works(&mut self, epoch: i64, stock: u32) -> u32 {
        if self.epoch == 0 || epoch < self.epoch || !self.kept.deals || self.kept.ill != 0 {
            self.epoch = epoch;
            return 0;
        }
        self.epoch = self.epoch.max(epoch - AT_ONCE);
        let (grams, used) = sells(epoch - self.epoch, stock, self.kept.cash);
        self.epoch += used;
        if stock == grams || self.kept.cash + brings(grams) >= CASH_MOST {
            // (He stands about: that time is not made up for.)
            self.epoch = epoch;
        }
        grams
    }

    /// What there is to write home about now.
    fn news(&mut self, stock: u32) -> Option<String> {
        if !self.kept.deals || self.kept.ill != 0 {
            return None;
        }
        let now = if self.kept.cash >= CASH_MOST { Told::Full } else if stock == 0 { Told::Empty } else { Told::Nothing };
        if now == self.told {
            return None;
        }
        self.told = now;
        match now {
            Told::Nothing => None,
            Told::Empty if supplies() + coming() == 0 => Some(self.way(NO_SUPPLIES)),
            Told::Empty => Some(self.way(EMPTY)),
            Told::Full => Some(self.way(FULL)),
        }
    }
}

pub(crate) fn save_lines() -> Vec<String> {
    // (Held till both are read: Juan may be bringing it just now.)
    let s = state();
    let mut l = s.kept.lines();
    if let Some(l) = l.first_mut() {
        l.push_str(&format!(" supplies {} coming {}", supplies(), coming()));
    }
    l
}

pub(crate) fn restore(lines: &[String]) {
    let kept = Kept::parse(lines);
    let (there, on_the_way) = supplies_in(lines);
    let mut s = state();
    SUPPLIES.store(there, Ordering::Relaxed);
    COMING.store(on_the_way, Ordering::Relaxed);
    OWNED.store(kept.owned, Ordering::Relaxed);
    GUARDED.store(kept.owned && kept.security, Ordering::Relaxed);
    ILL.store(kept.owned && kept.ill != 0, Ordering::Relaxed);
    DEALS.store(kept.owned && kept.deals && kept.ill == 0, Ordering::Relaxed);
    FLIP.store(false, Ordering::Relaxed);
    let photo = s.photo.take();
    // (What he said before the save he does not say again at every load.)
    *s = State { log: if kept.owned { WELCOME[..3].iter().map(|t| (Who::Friend, (*t).to_owned())).collect() } else { Vec::new() }, told: if kept.cash >= CASH_MOST { Told::Full } else { Told::Empty }, photo, kept, ..State::new() };
    tracing::info!("trap: {:?}", s.kept);
    drop(s);
    crate::shopmap::refresh();
}

/// The supplies a save has: there, and on the way.
fn supplies_in(lines: &[String]) -> (u32, u32) {
    let Some(w) = modsave::tagged(lines, "trap").next() else { return (0, 0) };
    let there = field::<u32>(&w, "supplies").unwrap_or(FIRST).min(SUPPLY_CAP);
    (there, field::<u32>(&w, "coming").unwrap_or(0).min(SUPPLY_CAP - there))
}

/// The business to begin with (the owner, 23:49 UTC: "what other business").
fn cheapest() -> String {
    format!("The cheapest is Bump & Grind Coffee, {}", money(crate::shopconfig::int(crate::shopconfig::K::BIZ_BUMP_PRICE)))
}

pub(crate) fn is_ours(key: u32) -> bool {
    key & !0xf == KEY
}

pub(crate) fn rows() -> Vec<menu::Entry> {
    let all = [(KEY, "Empire: La Casita (crack)".to_owned()), (SELLER, "  La Casita who sells".to_owned())];
    let orders = (0..ORDERS).map(|p| (ORDER + p as u32, format!("  La Casita {}", order_name(p))));
    all.into_iter().chain(orders).chain([(SECURITY, "  La Casita security (guards)".to_owned())]).map(|(key, name)| menu::Entry { key, name }).collect()
}

/// Its buttons that Silk Alley has rows of its own for.
pub(crate) fn on_alley() -> Vec<u32> {
    std::iter::once(SELLER).chain((0..ORDERS).map(|p| ORDER + p as u32)).collect()
}

pub(crate) fn price() -> u32 {
    PRICE
}

/// He pressed one of its buttons on the phone.
pub(crate) fn ask(key: u32) {
    state().asked.push(key);
}

/// Its page's buttons as they stand.
pub(crate) fn live() -> Vec<(u32, menu::Live)> {
    let s = state();
    if !s.kept.owned {
        let after = |what: &str| menu::Live { button: Some(what.to_owned()), tag: Some("After buying".into()), disabled: true, ..Default::default() };
        let mut buy = menu::Live::default();
        if !shopempire::for_sale() {
            (buy.button, buy.tag, buy.disabled) = (Some("For sale to business owners".into()), Some("Locked".into()), true);
        }
        return [(KEY, buy), (SELLER, after("Who sells"))].into_iter().chain((0..ORDERS).map(|p| (ORDER + p as u32, after(&order_name(p))))).chain([(SECURITY, after(SECURITY_NAME))]).collect();
    }
    let room = SUPPLY_CAP.saturating_sub(supplies() + coming());
    let orders = (0..ORDERS).map(|p| {
        let (_, n, price) = alley::LOADS[p];
        let fits = n <= room;
        (ORDER + p as u32, menu::Live { button: Some(order_name(p)), price: Some(if fits { money(price.into()) } else { "No room".into() }), disabled: !fits, ..Default::default() })
    });
    [
        (KEY, menu::Live { tag: Some("Owned".into()), button: Some("Owned".into()), price: Some("Owned".into()), disabled: true, ..Default::default() }),
        (SELLER, menu::Live { button: Some("Who sells".into()), price: Some(Seller::now(s.kept.deals, alley::crack_listed()).words().0.into()), ..Default::default() }),
    ]
    .into_iter()
    .chain(orders)
    .chain([(SECURITY, if s.kept.security {
        menu::Live { tag: Some("Owned".into()), button: Some(SECURITY_NAME.into()), price: Some("Owned".into()), disabled: true, ..Default::default() }
    } else {
        menu::Live { button: Some(SECURITY_NAME.into()), price: Some(money(security_price().into())), ..Default::default() }
    })])
    .collect()
}

/// Its page among the operations'.
pub(crate) fn page() -> empire::Op {
    let s = state();
    let k = &s.kept;
    let stock = alley::crack_grams();
    let seller = Seller::now(k.deals, alley::crack_listed());
    empire::Op {
        key: KEY,
        name: HOUSE,
        product: "grams of crack",
        gang: "",
        stand: if k.owned { empire::Stand::Runs } else { empire::Stand::Theirs(shopempire::for_sale()) },
        price: PRICE.into(),
        stock,
        cap: alley::CRACK_ROOM,
        supplies: supplies(),
        supply_cap: SUPPLY_CAP,
        worth: i64::from(stock * GRAM),
        // (No buyer takes it all at once: nothing to say there.)
        most: 0,
        rate: 0.0,
        now: Some(match (stock, supplies(), coming()) {
            (0, 0, 0) => "Out of stock. Order supplies.",
            (0, 0, _) => "Out of stock. Supplies are coming.",
            (0, ..) => "Out of stock. Cook.",
            _ if k.ill != 0 && k.deals => "Raymond is in the hospital",
            _ => seller.words().1,
        }.into()),
        note: k.owned.then(|| match (supplies(), coming()) {
            (0, 0) => "Out of supplies. Order from Juan below.".into(),
            (_, n) if n > 0 => format!("Juan is bringing supplies for {}.", batches(n)),
            _ => seller.words().2.into(),
        }).or_else(|| (!shopempire::for_sale()).then(cheapest)),
        sells: "Sells here, on Silk Alley and in Key Lento",
        fill: 0,
        left: Some(if k.cash > 0 { format!("{}, {} cash", batches(supplies()).split(" (").next().unwrap_or_default(), money(k.cash.into())) } else { format!("Supplies for {}", batches(supplies())) }),
    }
}

pub(crate) fn marker() -> Marker {
    let status = if owned() { Status::Owned } else if shopempire::for_sale() { Status::ForSale } else { Status::Locked };
    Marker::new(Want { key: KEY, at: DOOR, sprite: shopempire::DRUGS_SPRITE, label: shopempire::FRONT_LABEL }, HOUSE, status)
}

pub(crate) fn place_of() -> [f32; 3] {
    DOOR
}

/// Cash on the bench.
pub(super) fn cash() -> u32 {
    state().kept.cash
}

/// He picks it up; how much it was.
pub(super) fn picks_up() -> u32 {
    let mut s = state();
    let n = std::mem::take(&mut s.kept.cash);
    if s.told == Told::Full {
        s.told = Told::Nothing;
    }
    drop(s);
    if n > 0 {
        crate::shopbank::put(n.into(), HOUSE);
        tracing::info!("trap: he picks up {n}");
    }
    n
}

/// Tyrone, spoken to.
pub(super) fn talks() -> String {
    let grams = alley::crack_grams();
    let mut s = state();
    s.said = s.said.wrapping_add(1);
    // (Every other time of how things stand, if there is something to it.)
    let of = if s.said % 2 == 0 {
        HELLO
    } else if s.kept.cash > 0 {
        RICH
    } else if grams == 0 {
        DRY
    } else if !s.kept.deals {
        BENCHED
    } else if grams > alley::CRACK_ROOM / 2 {
        HEAPS
    } else {
        HELLO
    };
    s.turn = s.turn.wrapping_add(1);
    let line = of[(s.said / 2 + s.turn) % of.len()];
    format!("{NAME}: {line}")
}

/// He sent `reply`, from the messages page.
pub(crate) fn sent(reply: u8) {
    let grams = alley::crack_grams();
    state().sent(reply, crate::shop::now_ms(), grams);
}

/// The contact, with `shown`: his thread is on the screen. None before the
/// house is bought.
pub(crate) fn contact(shown: bool) -> Option<Contact> {
    if !owned() {
        return None;
    }
    let now = crate::shop::now_ms();
    let mut s = state();
    s.due.sort_by_key(|d| d.0);
    while s.due.first().is_some_and(|d| d.0 <= now) {
        let t = s.due.remove(0).1;
        s.write(Who::Friend, t);
    }
    if shown {
        s.unread = 0;
    }
    let photo = s.photo.get_or_insert_with(|| Some(crate::shopphone::pictures().join("guards").join("tyrone.png")).filter(|p| p.is_file())).clone();
    Some(Contact {
        name: NAME,
        photo,
        status: if s.kept.ill != 0 { "In the hospital" } else if s.kept.deals { "Selling at La Casita" } else { "At La Casita" },
        near: false,
        lines: s.log.iter().map(|(who, t)| Line { who: *who, text: alley::kept(t.clone()), sticker: Sticker::None }).collect(),
        replies: s.replies(),
        unread: s.unread,
        typing: s.due.first().is_some_and(|d| d.0 < now + 2_000),
    })
}

/// # Safety
/// On the hook's script thread, `original` the handler that gives his ped.
pub(crate) unsafe fn tick(image: usize, original: usize) {
    let now = crate::shop::now_ms();
    if !modsave::ready() {
        return;
    }
    {
        let Ok(mut s) = STATE.try_lock() else { return };
        if now < s.next {
            return;
        }
        s.next = now + 500;
    }
    // SAFETY: by contract, throughout.
    unsafe {
        let epoch = crate::shopclock::epoch(image);
        if epoch <= 0 || crate::shopclock::standing() {
            return;
        }
        let me = call(original, &[]);
        if [me[0], me[1]] == [0; 2] {
            return;
        }
        let inventory = call(image + crate::shop::INVENTORY_ID_FROM_PED, &[me[0], me[1]])[0] as u32;
        presses(image, inventory, now);
    }
    if !owned() {
        return;
    }
    // (Never with the alley's state asked for under ours and the other way
    // round: the alley asks nothing of this one but `owned`.)
    let mut s = state();
    if FLIP.swap(false, Ordering::Relaxed) {
        (s.kept.deals, s.told) = (!s.kept.deals, Told::Nothing);
        tracing::info!("trap: Raymond sells: {}", s.kept.deals);
    }
    let clock = epoch_now(image);
    if s.kept.ill != 0 && super::guards::discharged(s.kept.ill, clock) {
        s.kept.ill = 0;
        s.told = Told::Nothing;
        ILL.store(false, Ordering::Relaxed);
        tracing::info!("trap: Raymond is out of the hospital");
        let t = if s.kept.deals { "im out the hospital. back at the casita selling" } else { "im out the hospital. back at the casita" };
        s.write(Who::Friend, t.into());
    }
    DEALS.store(s.kept.deals && s.kept.ill == 0, Ordering::Relaxed);
    if super::doormen::tyrone_busy() {
        // (Nobody buys in a shootout; that time is not made up for.)
        s.epoch = clock;
    }
    let sold = s.works(epoch_now(image), alley::crack_free());
    if let Some(h) = (sold > 0).then(|| alley::sells_crack(sold)).flatten() {
        // (The cook's share goes straight to the cook.)
        s.kept.cash += brings(sold) - h.cut(brings(sold).into()).clamp(0, brings(sold).into()) as u32;
        s.kept.sold += sold;
        tracing::info!("trap: Raymond sold {sold}g, {} on the counter", s.kept.cash);
    }
    // Juan at the door, with what was paid for.
    if coming() > 0 && s.kept.ill == 0 && now >= *s.brings.get_or_insert(now + BRINGS_MS) {
        s.brings = None;
        let n = COMING.swap(0, Ordering::Relaxed);
        SUPPLIES.fetch_add(n, Ordering::Relaxed);
        let t = format!("{} enough for {} now", s.way(BROUGHT), batches(supplies()));
        tracing::info!("trap: Juan brings supplies for {n}, {} now", supplies());
        s.write(Who::Friend, t);
    }
    if let Some(t) = s.news(alley::crack_grams()) {
        s.write(Who::Friend, t);
    }
    // Now and then he writes about nothing at all.
    if s.chats == 0 {
        s.chats = now + 15 * 60_000;
    } else if now >= s.chats && s.kept.ill == 0 {
        s.chats = now + (22 + now % 16) * 60_000;
        if s.unread < 3 {
            let t = s.way(SMALL);
            s.write(Who::Friend, t);
        }
    }
}

fn epoch_now(image: usize) -> i64 {
    // SAFETY: only from `tick`, on the script thread.
    unsafe { crate::shopclock::epoch(image) }
}

/// What he pressed on the page: the house bought, who sells.
///
/// # Safety
/// As `tick`.
unsafe fn presses(image: usize, inventory: u32, now: u64) {
    let mut s = state();
    if let Some((ticket, security)) = s.paying {
        let Some(o) = shopmoney::take(ticket) else { return };
        s.paying = None;
        if o.charged() && security {
            secured(&mut s);
        } else if o.charged() {
            bought(&mut s, now);
        } else if security {
            tracing::info!("trap: security not bought: {}", o.why());
            menu::status(format!("Security wasn't bought. It costs {}.", money(security_price().into())));
        } else {
            tracing::info!("trap: not bought: {}", o.why());
            menu::status(format!("La Casita wasn't bought. It costs {}.", money(PRICE.into())));
        }
        return;
    }
    let Some(key) = s.asked.pop() else { return };
    s.asked.clear();
    match key {
        KEY if s.kept.owned => {}
        KEY if !shopempire::for_sale() => menu::status(format!("Own a business first. {}.", cheapest())),
        KEY if menu::free() => bought(&mut s, now),
        KEY if shopmoney::idle() => {
            // SAFETY: by contract.
            match unsafe { shopmoney::start(image, inventory, Money::Charge(PRICE), HOUSE) } {
                Ok(t) => s.paying = Some((t, false)),
                Err(why) => {
                    tracing::info!("trap: not bought: {why}");
                    menu::status(format!("La Casita wasn't bought. It costs {}.", money(PRICE.into())));
                }
            }
        }
        KEY => menu::status("Try again in a moment."),
        SELLER if s.kept.owned => {
            let next = Seller::now(s.kept.deals, alley::crack_listed()).next();
            s.kept.deals = matches!(next, Seller::Tyrone | Seller::Both);
            alley::list_crack(matches!(next, Seller::You | Seller::Both));
            s.told = Told::Nothing;
            tracing::info!("trap: who sells: {next:?}");
        }
        SECURITY if !s.kept.owned || s.kept.security => {}
        SECURITY if menu::free() => secured(&mut s),
        SECURITY if shopmoney::idle() => {
            // SAFETY: by contract.
            match unsafe { shopmoney::start(image, inventory, Money::Charge(security_price()), HOUSE) } {
                Ok(t) => s.paying = Some((t, true)),
                Err(why) => {
                    tracing::info!("trap: security not bought: {why}");
                    menu::status(format!("Security wasn't bought. It costs {}.", money(security_price().into())));
                }
            }
        }
        SECURITY => menu::status("Try again in a moment."),
        // (He answers by text, as when he is asked by text.)
        _ if s.kept.owned && let Some(p) = order_of(key) => {
            if !alley::orders_supplies(p) {
                menu::status("Try again in a moment.");
            }
        }
        _ => {}
    }
}

fn secured(s: &mut State) {
    s.kept.security = true;
    GUARDED.store(true, Ordering::Relaxed);
    tracing::info!("trap: La Casita has its security");
    menu::status("La Casita has security now. Three guards watch the house.");
}

fn bought(s: &mut State, now: u64) {
    GUARDED.store(false, Ordering::Relaxed);
    s.kept = Kept { owned: true, deals: true, cash: 0, sold: 0, ill: 0, security: false };
    s.epoch = 0;
    s.told = Told::Empty;
    OWNED.store(true, Ordering::Relaxed);
    SUPPLIES.store(FIRST, Ordering::Relaxed);
    COMING.store(0, Ordering::Relaxed);
    for (i, t) in WELCOME.iter().enumerate() {
        s.due.push((now + 4_000 + 5_000 * i as u64, (*t).to_owned()));
    }
    tracing::info!("trap: La Casita is his");
    menu::status("La Casita is yours. It's on your map, and the front door is open.");
    crate::shopmap::refresh();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn his() -> State {
        State { kept: Kept { owned: true, deals: true, cash: 0, sold: 0, ill: 0, security: false }, epoch: 1_000_000, ..State::new() }
    }

    #[test]
    fn he_sells_nothing_from_the_hospital() {
        let mut s = his();
        s.kept.ill = 2_000_000;
        assert_eq!(s.works(1_100_000, 100), 0);
        assert!(s.news(0).is_none() && s.report(5).contains("hospital"));
        assert_eq!(Kept::parse(&s.kept.lines()), s.kept);
        s.kept.ill = 0;
        // (The time away is not made up for.)
        assert_eq!((s.epoch, s.works(1_103_600, 100)), (1_100_000, 10));
        assert_eq!(Kept::parse(&s.kept.lines()), s.kept);
    }

    #[test]
    fn he_sells_by_the_gram_till_it_is_gone_or_the_bench_is_full() {
        assert_eq!((brings(1), brings(28)), (120, 3_360));
        assert_eq!((sells(359, 100, 0), sells(3_700, 100, 0), sells(3_700, 4, 0)), ((0, 0), (10, 3_600), (4, 1_440)));
        assert_eq!((sells(99_999_999, 500, CASH_MOST - 1).0, sells(99_999_999, 500, CASH_MOST).0), (1, 0));
        let mut s = his();
        assert_eq!((s.works(1_000_100, 50), s.works(1_000_360, 50), s.works(1_000_700, 50), s.works(1_000_720, 50)), (0, 1, 0, 1));
        // Nothing there: that time is lost, not saved up.
        assert_eq!((s.works(1_020_000, 0), s.works(1_020_010, 50)), (0, 0));
        // A long sleep counts for half a day.
        assert_eq!(s.works(1_020_000 + 900_000, 500), 120);
        s.kept.deals = false;
        assert_eq!(s.works(3_000_000, 500), 0);
        // An older save: the clock went back.
        s.kept.deals = true;
        assert_eq!((s.works(5_000, 500), s.works(5_360, 500)), (0, 1));
    }

    #[test]
    fn he_says_each_thing_once() {
        let mut s = his();
        assert!(s.news(10).is_none());
        assert!(s.news(0).is_some() && s.news(0).is_none() && s.news(5).is_none() && s.news(0).is_some());
        s.kept.cash = CASH_MOST;
        assert!(s.news(5).is_some() && s.news(5).is_none());
        s.kept.deals = false;
        assert!(s.news(0).is_none());
    }

    #[test]
    fn he_is_told_by_text_to_sell_or_stop() {
        let _alone = ALONE.lock().unwrap_or_else(|e| e.into_inner());
        let mut s = his();
        s.kept.cash = 1_240;
        s.sent(HOW, 0, 14);
        assert_eq!(s.due.last().unwrap().1, "14g left. no supplies, text juan. $1,240 on the counter");
        s.sent(SELL, 0, 14);
        assert!(s.kept.deals && s.due.len() == 1);
        s.sent(STOP, 0, 14);
        assert!(!s.kept.deals && s.replies()[1].0 == SELL);
        for _ in 0..12 {
            let talk = s.replies()[2].0;
            s.sent(talk, 0, 0);
        }
        assert!(s.log.len() <= LOG);
    }

    #[test]
    fn who_sells_goes_round() {
        let mut s = Seller::Nobody;
        let seen: Vec<_> = (0..4).map(|_| { s = s.next(); s.words().0 }).collect();
        assert_eq!(seen, ["Raymond", "You", "Both", "Raymond"]);
        assert_eq!((Seller::now(true, false), Seller::now(false, true)), (Seller::Tyrone, Seller::You));
    }

    #[test]
    fn it_is_kept_with_the_save() {
        assert!(Kept::default().lines().is_empty() && Kept::parse(&[]) == Kept::default());
        let k = Kept { owned: true, deals: false, cash: 720, sold: 31, ill: 0, security: false };
        assert_eq!(Kept::parse(&k.lines()), k);
        // A save from before the supplies has the first ones; never too many.
        let with = |t: &str| vec![format!("{}{t}", k.lines()[0])];
        assert_eq!((supplies_in(&[]), supplies_in(&k.lines()), supplies_in(&with(" supplies 0 coming 5")), supplies_in(&with(" supplies 18 coming 10"))), ((0, 0), (FIRST, 0), (0, 5), (18, 2)));
        assert_eq!(Kept::parse(&with(" supplies 0 coming 5")), k);
        assert_eq!((order_of(ORDER), order_of(ORDER + 2), order_of(ORDER + 3), order_of(SELLER), order_name(0), order_name(1)), (Some(0), Some(2), None, None, "1 batch from Juan".into(), "5 batches from Juan".into()));
        assert_eq!(rows().len(), 6);
        // (The guards are bought; an older save has none.)
        let g = Kept { security: true, ill: 7, ..k.clone() };
        assert!(Kept::parse(&g.lines()) == g && !Kept::parse(&k.lines()).security && order_of(SECURITY).is_none() && is_ours(SECURITY));
        assert_eq!(security_price(), 9_000);
        assert!(rows().iter().all(|r| is_ours(r.key)));
        assert!(is_ours(KEY) && is_ours(SELLER) && !is_ours(KEY - 1) && shopempire::is_ours(KEY));
        assert!(((KEY >> 4 & 0xfff) as usize) >= shopempire::OPS.len());
        // The house's own places are in its rooms, the buyers' are not.
        assert!(in_the_rooms([-2868.02, -3351.65, 7.67]) && in_the_rooms([-2867.2, -3339.35, 7.6]) && !in_the_rooms([-2872.6, -3336.9, 7.4]));
    }
}
