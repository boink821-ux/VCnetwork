//! Those who sell at the two labs, as Raymond does at La Casita: Jim Bob the
//! meth ("add a charACTER like raymond for meth lab where im standin and facing
//! idle animation he sells the meth for you", "hes going to be a crackhead
//! looking guy named Jim Bob", the owner, 2027-01-01) and Jeff the acid ("pick
//! some werd guy for the acid lab im standing in the spot same raymond function
//! raymond, Jim Bob, and Jeff", the same day). Each stands there once the lab is
//! his, sells from its stock bit by bit, and keeps the cash on him. They hand over
//! and take back the backpack as Raymond does. They take no part in fights and
//! aren't hurt.

use super::alley::{BLOCK_EVENTS, DEAD_OR_DYING, DELETE_PED, DOES_EXIST, GET_COORDS, KEEP_TASK, MISSION_ENTITY, SET_HEADING};
use super::hits::does;
use super::{GET_INTERIOR_FROM_ENTITY, IS_MODEL_IN_CDIMAGE, alley, call, casita, cooks, dist, guards, lottest, mm3, people_within, police, ray, spawn_allowed, staff, unplace};
use crate::modaddr::Addr;
use crate::modsave::{self, field};
use crate::shopempire::whole;
use crate::shopprompt::{self, Source};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

type Entity = [u64; 2];

struct Who {
    name: &'static str,
    /// The lab's place among `whole`'s, and its name for the bank.
    lab: usize,
    place: &'static str,
    /// Where the owner stood to show it: the ground, and the way he looked
    /// (degrees). In the lab: made once its floor is there.
    post: [f32; 4],
    indoors: bool,
    /// (Each is many people: what the first one of him had on he keeps, `Look`.)
    models: [&'static str; 3],
    /// One gram or sheet in so many in-game seconds.
    every: i64,
    hello: &'static [&'static str],
    dry: &'static [&'static str],
    benched: &'static [&'static str],
    /// What he writes: at first, out of stock, full of cash.
    writes: [&'static str; 3],
}

pub(crate) const N: usize = 2;
pub(crate) const METH: usize = 0;
pub(crate) const ACID: usize = 1;

/// (Their places by the owner's log, 2027-01-01 09:37:29 and 09:41:29 UTC.)
const WHO: [Who; N] = [
    Who {
        name: "Jim Bob",
        lab: 1,
        place: "Meth lab",
        post: [-3837.54, -4957.96, 1.72, 262.0],
        indoors: false,
        models: ["a_m_x_aa_tweaker_mixed_mixed_low_00", "a_m_x_aa_junkie_mixed_mixed_low_00", "a_m_x_aa_trailerpark_mixed_mixed_low_00"],
        // (As Raymond.)
        every: 360,
        hello: &[
            "Smells like money out here. Or ammonia. Hard to tell.",
            "Anybody asks, we sell fishing bait.",
            "I ain't slept since Tuesday. Business is good.",
            "Saw a gator this morning. Tried to sell him some.",
            "You cook it, I move it. That's the American dream.",
            "Don't light nothin' near that camper.",
        ],
        dry: &["We're out, man. Get on that stove.", "I got folks waitin' and nothin' to give 'em.", "Can't sell swamp water. Cook somethin'."],
        benched: &["You said you're sellin' it. So I'm just standin' here.", "I'm on break till you say so."],
        writes: ["its jim bob. i sell what you cook out here. i keep 20 percent. you can stop me in silk alley", "we're out. come cook some more", "pockets are full man. come get your cash before i buy a boat"],
    },
    Who {
        name: "Jeff",
        lab: 2,
        place: "Acid Lab",
        post: [-2953.39, -6369.97, 2.11, 225.0],
        indoors: true,
        models: ["a_m_x_aa_swampfolk_casual_mixed_low_00", "a_m_x_aa_genpopshabby_casual_mixed_low_00", "a_m_x_aa_trailerparkcity_mixed_mixed_low_00"],
        // (A sheet is dear: about the same money an hour.)
        every: 2_700,
        hello: &[
            "The walls say hi.",
            "I named all the sheets. Don't ask me which one is Kevin.",
            "Do you hear that color?",
            "I sold one to a mailbox. Good customer.",
            "My hands are normal size today. Good sign.",
            "Time is a circle. Rent is not.",
        ],
        dry: &["No more paper. I have been selling air.", "We're out. I told them to imagine it.", "The shelf is empty. So am I."],
        benched: &["You sell, I watch. I like watching.", "I'm a statue until you say so."],
        writes: ["hi its jeff. i live here now. i sell the acid and keep 20 percent. you can stop me in silk alley", "no more sheets. i looked twice", "too much money in my shoes. please come take it"],
    },
];
const IDLES: [u32; 2] = [does::ARMS_CROSSED, does::SMOKE];
const IN_ANY_VEHICLE: Addr = Addr(0x4bf_5e90);
const INVINCIBLE: Addr = Addr(0x3c1_4370);
/// Outdoors, indoors.
const MAKE_AT: [f32; 2] = [80.0, 45.0];
const LEAVE_AT: [f32; 2] = [130.0, 90.0];
/// Farther than this he is made even if it could be seen; nearer than the
/// second within MAKE_AT at the first look, Jason didn't drive up: made at once.
const UNSEEN: f32 = 45.0;
const DROVE_UP: f32 = 15.0;
const ARRIVES_MS: u64 = 12_000;
const OFF_POST: f32 = 1.0;
const LOOK_MS: u64 = 5_000;
const TALKS_AT: f32 = 2.2;
const TOLD_MS: u64 = 5_000;

/// What he gets for a gram or a sheet against a buyer on the street, in percent, and his
/// cut of it: less than any other way to sell it, for nothing to do.
const PRICE_SHARE: u32 = 60;
const CUT: u32 = 20;
const CASH_MOST: u32 = 15_000;
const AT_ONCE: i64 = 12 * 3_600;

/// For those with their own state locked.
static DEALS: [AtomicBool; N] = [const { AtomicBool::new(false) }; N];
static FLIP: [AtomicBool; N] = [const { AtomicBool::new(false) }; N];
static HERE: [AtomicBool; N] = [const { AtomicBool::new(false) }; N];
/// Silk Alley's stock is out: a bag of what lies in the lab, please.
static WANTS: AtomicBool = AtomicBool::new(false);

pub(crate) fn name(d: usize) -> &'static str {
    WHO[d].name
}

pub(crate) fn deals(d: usize) -> bool {
    DEALS[d].load(Ordering::Relaxed)
}

pub(crate) fn flip(d: usize) {
    FLIP[d].store(true, Ordering::Relaxed);
}

/// He stands there: the backpack is his to hand over.
pub(crate) fn here(d: usize) -> bool {
    HERE[d].load(Ordering::Relaxed)
}

pub(crate) fn wants() -> bool {
    WANTS.swap(false, Ordering::Relaxed)
}

/// Sheets Jeff has buyers for: they are in the lab's own stock, which only its
/// own tick can touch.
static SHEETS: AtomicU32 = AtomicU32::new(0);

/// What Jeff has sold goes out of the acid lab's stock `h`, and is paid.
pub(crate) fn takes_sheets(h: &mut alley::Heap) {
    if SHEETS.load(Ordering::Relaxed) == 0 {
        return;
    }
    let Ok(mut s) = STATE.try_lock() else { return };
    let n = SHEETS.swap(0, Ordering::Relaxed).min(h.n);
    if n > 0 {
        s[ACID].paid(ACID, n, h.take(n), alley::acid_by_dealer());
    }
}

/// What a gram (or a sheet) brings by him, his cut off, at `street` dollars to a buyer.
pub(crate) fn a_gram(street: u32) -> u32 {
    (street * PRICE_SHARE / 100 * (100 - CUT) / 100).max(1)
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Kept {
    /// He has said hello once.
    met: bool,
    deals: bool,
    cash: u32,
    sold: u32,
}

const NEW: Kept = Kept { met: false, deals: true, cash: 0, sold: 0 };

#[derive(Clone, Copy, Debug, PartialEq)]
enum Told {
    Nothing,
    Empty,
    Full,
}

struct State {
    kept: Kept,
    /// The game's time he has sold up to.
    epoch: i64,
    told: Told,
    turn: usize,
    said: Option<(String, u64)>,
    /// The lab isn't his since then.
    lost: Option<u64>,
    look: Look,
}

/// His face and clothes, the same each time he is made (saved).
#[derive(Clone, Debug, PartialEq)]
struct Look {
    pieces: Vec<[u32; 2]>,
    /// The body it was last seen to, how often, and when next.
    on: Entity,
    tries: u32,
    next: u64,
}

const DRESS_TRIES: u32 = 4;

impl State {
    const fn new() -> State {
        State { kept: NEW, epoch: 0, told: Told::Empty, turn: 0, said: None, lost: None, look: Look { pieces: Vec::new(), on: [0; 2], tries: 0, next: 0 } }
    }
}

static STATE: Mutex<[State; N]> = Mutex::new([const { State::new() }; N]);

/// How many grams he sells in `seconds`, `each` dollars to the owner; the
/// seconds used up.
fn sells(seconds: i64, every: i64, stock: u32, cash: u32, each: u32) -> (u32, i64) {
    let n = (seconds / every).clamp(0, i64::from(stock.min(CASH_MOST.saturating_sub(cash).div_ceil(each.max(1)))));
    (n as u32, n * every)
}

impl State {
    /// `n` sold at `each`: the cash, less the cook's share of what the cook made.
    fn paid(&mut self, d: usize, n: u32, h: alley::Heap, each: u32) {
        let pay = i64::from(n) * i64::from(each);
        self.kept.cash += (pay - h.cut(pay)).clamp(0, pay) as u32;
        self.kept.sold += n;
        tracing::info!("dealer: {} sold {n}, {} on him", WHO[d].name, self.kept.cash);
    }

    /// The time that went by: grams gone.
    fn works(&mut self, every: i64, epoch: i64, stock: u32, each: u32) -> u32 {
        if self.epoch == 0 || epoch < self.epoch || !self.kept.deals {
            self.epoch = epoch;
            return 0;
        }
        self.epoch = self.epoch.max(epoch - AT_ONCE);
        let (grams, used) = sells(epoch - self.epoch, every, stock, self.kept.cash, each);
        self.epoch += used;
        if stock == grams || self.kept.cash + grams * each >= CASH_MOST {
            // (He stands about: that time is not made up for.)
            self.epoch = epoch;
        }
        grams
    }

    /// What he writes now, each once. (With a cook there the stock runs out
    /// after every batch: nothing to write about.)
    fn news(&mut self, d: usize, stock: u32, cook: bool) -> Option<&'static str> {
        if !self.kept.deals {
            return None;
        }
        let now = if self.kept.cash >= CASH_MOST { Told::Full } else if stock == 0 { Told::Empty } else { Told::Nothing };
        if now == self.told {
            return None;
        }
        self.told = now;
        match now {
            Told::Full => Some(WHO[d].writes[2]),
            Told::Empty if !cook => Some(WHO[d].writes[1]),
            _ => None,
        }
    }

    fn talks(&mut self, d: usize, stock: u32) -> String {
        self.turn = self.turn.wrapping_add(1);
        let w = &WHO[d];
        let of = if self.turn % 2 == 0 { w.hello } else if !self.kept.deals { w.benched } else if stock == 0 { w.dry } else { w.hello };
        format!("{}: {}", w.name, of[(self.turn / 2) % of.len()])
    }
}

fn state() -> std::sync::MutexGuard<'static, [State; N]> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

pub(crate) fn save_lines() -> Vec<String> {
    let s = state();
    let mut v = Vec::new();
    for (d, s) in s.iter().enumerate() {
        let k = s.kept;
        if k != NEW {
            v.push(format!("dealer{d} s met {} deals {} cash {} sold {}", u8::from(k.met), u8::from(k.deals), k.cash, k.sold));
        }
        if !s.look.pieces.is_empty() {
            v.push(s.look.pieces.iter().fold(format!("dealerlook{d}"), |t, p| format!("{t} {:x}:{:x}", p[0], p[1])));
        }
    }
    v
}

fn parse_look(lines: &[String], d: usize) -> Vec<[u32; 2]> {
    let hex = |s: &str| u32::from_str_radix(s, 16).ok();
    let Some(w) = modsave::tagged(lines, &format!("dealerlook{d}")).next() else { return Vec::new() };
    let all: Option<Vec<[u32; 2]>> = w.iter().map(|p| p.split_once(':').and_then(|(a, b)| Some([hex(a)?, hex(b)?]))).collect();
    all.filter(|a| a.len() <= 64).unwrap_or_default()
}

/// The first of him is as the game made him; every other is dressed as he was.
///
/// # Safety
/// On the hook's script thread; `e` is there.
unsafe fn dresses(image: usize, e: Entity, s: &mut State, now: u64) {
    use crate::shophome::wardrobe;
    let l = &mut s.look;
    if l.on != e {
        // (The game is done with him a moment after he is there.)
        (l.on, l.tries, l.next) = (e, 0, now + 1_000);
    }
    if l.tries >= DRESS_TRIES || now < l.next {
        return;
    }
    (l.tries, l.next) = (l.tries + 1, now + 5_000);
    // SAFETY: by contract, throughout.
    unsafe {
        if l.pieces.is_empty() {
            l.pieces = wardrobe::clothes_of(image, e).unwrap_or_default();
            if !l.pieces.is_empty() {
                tracing::info!("dealer: this one keeps his look, {} pieces", l.pieces.len());
                l.tries = DRESS_TRIES;
            }
            return;
        }
        let on = wardrobe::wears(image, e, &l.pieces, l.pieces[0][0]);
        if on.is_some_and(|(n, _)| n == l.pieces.len()) {
            tracing::info!("dealer: dressed as always");
            l.tries = DRESS_TRIES;
        } else if l.tries < DRESS_TRIES {
            let asked = wardrobe::dress_as(image, e, &l.pieces, l.pieces[0][0]);
            tracing::info!("dealer: {on:?} of {} pieces on, dressed {asked}", l.pieces.len());
        } else {
            tracing::info!("dealer: left with {on:?} of {} pieces on", l.pieces.len());
        }
    }
}

fn parse(lines: &[String], d: usize) -> Kept {
    let Some(w) = modsave::tagged(lines, &format!("dealer{d}")).next() else { return NEW };
    let n = |name: &str| field::<u32>(&w, name).unwrap_or(0);
    Kept { met: n("met") == 1, deals: n("deals") == 1, cash: n("cash").min(CASH_MOST * 2), sold: n("sold") }
}

pub(crate) fn restore(lines: &[String]) {
    *state() = std::array::from_fn(|d| {
        let kept = parse(lines, d);
        let mut s = State { kept, told: if kept.cash >= CASH_MOST { Told::Full } else { Told::Empty }, ..State::new() };
        s.look.pieces = parse_look(lines, d);
        s
    });
    for a in DEALS.iter().chain(&FLIP).chain([&WANTS]) {
        a.store(false, Ordering::Relaxed);
    }
    SHEETS.store(0, Ordering::Relaxed);
}

/// The cash on him, in the bank.
fn picks_up(d: usize, s: &mut State) -> u32 {
    let n = std::mem::take(&mut s.kept.cash);
    if s.told == Told::Full {
        s.told = Told::Nothing;
    }
    if n > 0 {
        crate::shopbank::put(n.into(), WHO[d].place);
        tracing::info!("dealer: he picks up {n} from {}", WHO[d].name);
    }
    n
}

fn writes(d: usize, text: &str) {
    crate::shoppopup::text(WHO[d].name, crate::shopcontacts::portrait("buyer"), text);
}

/// The one his line is on now, and who he is.
static TALKS: Mutex<Option<(Entity, usize)>> = Mutex::new(None);
static BY: Mutex<Option<usize>> = Mutex::new(None);

/// Where the prompt is, for shophud.
pub(crate) fn sign() -> Option<[f32; 3]> {
    let p = WHO[(*BY.lock().unwrap_or_else(|e| e.into_inner()))?].post;
    Some([p[0], p[1], p[2] + 1.1])
}

pub(crate) fn talks_to() -> Option<(Entity, &'static str)> {
    TALKS.lock().unwrap_or_else(|e| e.into_inner()).map(|(e, d)| (e, WHO[d].name))
}

/// What his line is with the lab as it is: the backpack first, then the cash.
fn line(d: usize, hands: bool, cash: u32, gives: bool) -> String {
    if hands {
        casita::TAKES.to_owned()
    } else if cash > 0 {
        format!("Hold Y   Collect {}", crate::shopmoney::money(cash.into()))
    } else if gives {
        casita::GIVES.to_owned()
    } else {
        format!("Hold Y   Talk to {}", WHO[d].name)
    }
}

/// Their sales, their lines and what is pressed there.
///
/// # Safety
/// On the hook's script thread, `original` the handler that gives his ped.
pub(crate) unsafe fn tick(image: usize, original: usize) {
    static NEXT: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
    let now = crate::shop::now_ms();
    // (Near one his line wants an answer at once.)
    let any = (0..N).any(here);
    if !modsave::ready() || now < NEXT[0].load(Ordering::Relaxed) {
        return;
    }
    NEXT[0].store(now + if any { 150 } else { 500 }, Ordering::Relaxed);
    let Ok(mut all) = STATE.try_lock() else { return };
    if now >= NEXT[1].load(Ordering::Relaxed) {
        NEXT[1].store(now + 500, Ordering::Relaxed);
        // SAFETY: by contract.
        let epoch = unsafe { crate::shopclock::epoch(image) };
        let epoch = Some(epoch).filter(|&e| e > 0 && !crate::shopclock::standing());
        for (d, s) in all.iter_mut().enumerate() {
            deals_on(d, s, epoch, now);
        }
    }
    // SAFETY: by contract.
    unsafe { at_him(image, original, &mut all, any, now) };
}

/// The lab's he sells from: what is free of it, and what one brings by him.
fn stock(d: usize) -> (u32, u32) {
    if d == METH { (alley::meth_free(), alley::meth_by_dealer()) } else { (whole::told()[WHO[d].lab].stock.n, alley::acid_by_dealer()) }
}

fn deals_on(d: usize, s: &mut State, epoch: Option<i64>, now: u64) {
    let w = &WHO[d];
    let lab = whole::told()[w.lab];
    if !lab.owned {
        DEALS[d].store(false, Ordering::Relaxed);
        s.epoch = 0;
        // (Sold: what he still has is paid out. Not at once: after a load the
        // lab is known a moment later.)
        if s.kept != NEW && now >= *s.lost.get_or_insert(now) + 20_000 {
            picks_up(d, s);
            s.kept = NEW;
        }
        return;
    }
    s.lost = None;
    if FLIP[d].swap(false, Ordering::Relaxed) {
        (s.kept.deals, s.told) = (!s.kept.deals, Told::Nothing);
        tracing::info!("dealer: {} sells: {}", w.name, s.kept.deals);
    }
    DEALS[d].store(s.kept.deals, Ordering::Relaxed);
    if !s.kept.met {
        s.kept.met = true;
        writes(d, w.writes[0]);
    }
    let Some(epoch) = epoch else { return };
    let (n, each) = stock(d);
    let sells = s.kept.deals && !lab.shut;
    if d == METH {
        WANTS.store(sells && n == 0 && s.kept.cash < CASH_MOST, Ordering::Relaxed);
    }
    if !sells {
        s.epoch = epoch;
        return;
    }
    let sold = s.works(w.every, epoch, n, each);
    if sold > 0 && d == ACID {
        SHEETS.fetch_add(sold, Ordering::Relaxed);
    } else if let Some(h) = (sold > 0).then(|| alley::sells_meth(sold)).flatten() {
        s.paid(d, sold, h, each);
    }
    if let Some(t) = s.news(d, n, lab.hired) {
        writes(d, t);
    }
}

/// The one he stands at: his clothes, his line, the press.
///
/// # Safety
/// As `tick`.
unsafe fn at_him(image: usize, original: usize, all: &mut [State; N], any: bool, now: u64) {
    let pressed = shopprompt::pressed(Source::Dealer);
    let none = || {
        *TALKS.lock().unwrap_or_else(|e| e.into_inner()) = None;
        if BY.lock().unwrap_or_else(|e| e.into_inner()).take().is_some() {
            shopprompt::offer(Source::Dealer, None);
        }
    };
    if !any {
        none();
        return;
    }
    let peds = MEN.try_lock().ok().map_or([[0; 2]; N], |m| m.as_ref().map_or([[0; 2]; N], |m| std::array::from_fn(|d| m.men[d].ped)));
    // SAFETY: by contract, throughout.
    unsafe {
        let me = call(original, &[]);
        let me = [me[0], me[1]];
        if me == [0; 2] {
            return;
        }
        let at = |e: Entity| unplace(&call(image + GET_COORDS, &[e[0], e[1], 1]));
        let yes = |a: Addr, cells: &[u64]| call(image + a, cells)[0] & 0xff != 0;
        let pos = at(me);
        let mut by = None;
        for (d, &e) in peds.iter().enumerate().filter(|p| *p.1 != [0; 2]) {
            if !yes(DOES_EXIST, &e) {
                continue;
            }
            dresses(image, e, &mut all[d], now);
            let him = at(e);
            let off = (pos[0] - him[0]).hypot(pos[1] - him[1]);
            if off < TALKS_AT && (pos[2] - him[2]).abs() < 1.2 {
                by = Some((d, e, off));
            }
        }
        let free = !yes(DEAD_OR_DYING, &[me[0], me[1], 1]) && !yes(IN_ANY_VEHICLE, &[me[0], me[1], 0, 0, 0]);
        let Some((d, him, off)) = by.filter(|_| free) else {
            all.iter_mut().for_each(|s| s.said = None);
            none();
            return;
        };
        let (s, w) = (&mut all[d], &WHO[d]);
        let (hands, gives) = (alley::waits_at(w.lab).is_some(), alley::wears_bag());
        if pressed {
            let text = if hands {
                alley::takes_bag(w.lab)
            } else if s.kept.cash > 0 {
                format!("{} picked up. It's in your bank.", crate::shopmoney::money(picks_up(d, s).into()))
            } else if gives {
                alley::gives_back(w.name)
            } else {
                s.talks(d, stock(d).0)
            };
            s.said = Some((text, now + TOLD_MS));
        }
        s.said = s.said.take().filter(|x| now < x.1);
        let text = s.said.as_ref().map_or_else(|| line(d, hands, s.kept.cash, gives), |x| x.0.clone());
        *BY.lock().unwrap_or_else(|e| e.into_inner()) = Some(d);
        *TALKS.lock().unwrap_or_else(|e| e.into_inner()) = Some((him, d)).filter(|_| s.said.is_none());
        shopprompt::offer(Source::Dealer, Some((off, text)));
    }
}

#[derive(Default)]
struct Man {
    making: Option<(usize, [u64; 4], u64)>,
    ped: Entity,
    not_before: u64,
    near_since: Option<u64>,
    arrived: bool,
    way: usize,
    since: u64,
    made_at: u64,
    remade: bool,
}

struct Men {
    next: u64,
    generation: u64,
    men: [Man; N],
}

static MEN: Mutex<Option<Men>> = Mutex::new(None);

pub(super) fn is_mod_actor(ped: Entity) -> bool {
    staff::protected_by(&MEN, |m| m.as_ref().is_some_and(|m| m.men.iter().any(|m| m.ped == ped)))
}

/// # Safety
/// On the rooms' maker thread, `me` the player's own ped.
pub(super) unsafe fn maker_tick(image: usize, maker: super::Maker, me: Entity, now: u64) {
    let Ok(mut g) = MEN.try_lock() else { return };
    let m = g.get_or_insert_with(|| Men { next: 0, generation: 0, men: Default::default() });
    if now < m.next {
        return;
    }
    m.next = now + 500;
    let generation = modsave::generation();
    if m.generation != generation {
        // (After a load the old handles are nobody's.)
        *m = Men { next: now + 1_000, generation, men: Default::default() };
        HERE.iter().for_each(|h| h.store(false, Ordering::Relaxed));
        return;
    }
    let told = whole::told();
    for (d, m) in m.men.iter_mut().enumerate() {
        let owned = modsave::ready() && told[WHO[d].lab].owned;
        // SAFETY: by contract.
        unsafe { one(image, maker, me, d, m, owned, now) };
    }
}

/// # Safety
/// As `maker_tick`.
unsafe fn one(image: usize, maker: super::Maker, me: Entity, d: usize, m: &mut Man, owned: bool, now: u64) {
    let w = &WHO[d];
    if !owned && m.ped == [0; 2] && m.making.is_none() {
        return;
    }
    let p = w.post;
    let (make_at, leave_at) = (MAKE_AT[usize::from(w.indoors)], LEAVE_AT[usize::from(w.indoors)]);
    let spot = [p[0], p[1], p[2]];
    // SAFETY: by contract, throughout; only who was made here is changed.
    unsafe {
        let him = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
        let far = dist(him, spot);
        let yes = |a: Addr, cells: &[u64]| call(image + a, cells)[0] & 0xff != 0;
        if let Some((task, pin, since)) = &mut m.making {
            let Some((e, status)) = lottest::poll(image, *task, pin, *since, now) else { return };
            m.making = None;
            if e == [0; 2] {
                tracing::warn!("dealer: {} not made (status {status})", w.name);
                m.not_before = now + 20_000;
                return;
            }
            (m.ped, m.since, m.way, m.made_at) = (e, 0, 0, now);
            call(image + MISSION_ENTITY, &[e[0], e[1], 1, 1]);
            for (native, v) in [(BLOCK_EVENTS, 1u64), (KEEP_TASK, 1), (INVINCIBLE, 1)] {
                call(image + native, &[e[0], e[1], v]);
            }
            guards::make_ally(image, e);
            guards::stands_firm(image, e);
            HERE[d].store(true, Ordering::Relaxed);
            let at = unplace(&call(image + GET_COORDS, &[e[0], e[1], 1]));
            tracing::info!("dealer: {} is there at {at:.2?}, Jason {far:.0} m off", w.name);
        }
        let wanted = owned && !police::in_mission();
        if m.ped == [0; 2] {
            if far > leave_at {
                (m.near_since, m.remade) = (None, false);
            }
            if !wanted || far > make_at || now < m.not_before || !spawn_allowed(image) {
                return;
            }
            if m.near_since.is_none() {
                m.arrived = far < make_at - DROVE_UP;
            }
            let near_since = *m.near_since.get_or_insert(now);
            // (The ground shows a while after he comes near.)
            if now < near_since + 1_000 {
                return;
            }
            let Some(z) = ray(image, [p[0], p[1], p[2] + 1.0], [p[0], p[1], p[2] - 0.7], 1).map(|h| h.1[2]) else { return };
            let hidden = m.arrived && now < near_since + ARRIVES_MS || far > UNSEEN || guards::unseen(image, him, spot);
            if !hidden || (him[0] - p[0]).hypot(him[1] - p[1]) < 2.0 || !people_within(image, [p[0], p[1], z + 1.0], 0.9).is_empty() {
                return;
            }
            let Some(model) = w.models.iter().map(|n| mm3(n)).find(|&n| call(image + IS_MODEL_IN_CDIMAGE, &[n])[0] & 0xff != 0) else { return };
            if let Some((task, pin)) = staff::ask(image, maker, model, [p[0], p[1], z, p[3]]) {
                m.making = Some((task, pin, now));
            }
            return;
        }
        let e = m.ped;
        if !yes(DOES_EXIST, &e) {
            (m.ped, m.not_before) = ([0; 2], now + 5_000);
            HERE[d].store(false, Ordering::Relaxed);
            return;
        }
        let at = unplace(&call(image + GET_COORDS, &[e[0], e[1], 1]));
        let off = (at[0] - p[0]).hypot(at[1] - p[1]) > OFF_POST || yes(DEAD_OR_DYING, &[e[0], e[1], 1]);
        // Out of the way of the story, the lab sold, or pushed off his place.
        if far > leave_at || (!wanted || off) && (far > UNSEEN || guards::unseen(image, him, [at[0], at[1], at[2] - 1.0])) {
            let mut h = e;
            call(image + MISSION_ENTITY, &[e[0], e[1], 1, 1]);
            call(image + DELETE_PED, &[h.as_mut_ptr() as u64]);
            (m.ped, m.not_before) = ([0; 2], now + 1_000);
            HERE[d].store(false, Ordering::Relaxed);
            return;
        }
        // Made in the lab but not of it, he would not be drawn there.
        if w.indoors && !m.remade && now > m.made_at + 1_500 && far < 6.0 {
            let room = |e: &Entity| call(image + GET_INTERIOR_FROM_ENTITY, e)[0] as u32;
            let (his, hers) = (room(&me), room(&e));
            m.remade = true;
            tracing::info!("dealer: {} is in interior {hers:#x} (Jason {his:#x})", w.name);
            if his != 0 && hers != his {
                let mut h = e;
                call(image + MISSION_ENTITY, &[e[0], e[1], 1, 1]);
                call(image + DELETE_PED, &[h.as_mut_ptr() as u64]);
                // (At once again, before his eyes if need be.)
                (m.ped, m.arrived, m.near_since) = ([0; 2], true, Some(now));
                HERE[d].store(false, Ordering::Relaxed);
                return;
            }
        }
        // His idle; one that does not take is ended and the next begun.
        let stand = crate::shop::joaat(b"dps_stand");
        if m.since == 0 {
            m.since = now;
        } else if m.way < IDLES.len() && now >= m.since + LOOK_MS && !yes(staff::USING_SCENARIO, &[e[0], e[1], 0]) {
            tracing::info!("dealer: {}'s idle {} did not take", w.name, m.way);
            casita::lets_go(image, e);
            (m.way, m.since) = (m.way + 1, now);
        } else {
            return;
        }
        call(image + SET_HEADING, &[e[0], e[1], u64::from(p[3].to_radians().to_bits())]);
        call(image + staff::SCENARIO_IN_PLACE, &[e[0], e[1], u64::from(IDLES.get(m.way).copied().unwrap_or(stand)), 0, 1, 0, u64::from((-1.0f32).to_bits()), 0]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn he_sells_by_the_gram_till_it_is_gone_or_his_pockets_are_full() {
        assert_eq!(a_gram(150), 72);
        let mut s = State::new();
        assert_eq!(s.works(360, 1_000, 40, 72), 0);
        assert_eq!((s.works(360, 1_000 + 3_600, 40, 72), s.works(360, 1_000 + 3_700, 30, 72)), (10, 0));
        // Out: the time he stands about isn't made up for.
        assert_eq!((s.works(360, 100_000, 5, 72), s.works(360, 100_360, 5, 72)), (5, 1));
        s.kept.cash = CASH_MOST - 100;
        assert_eq!(s.works(360, 200_000, 500, 72), 2);
        s.kept.deals = false;
        assert_eq!(s.works(360, 300_000, 500, 72), 0);
    }

    #[test]
    fn he_writes_each_thing_once_and_not_after_every_batch_of_a_cook() {
        let mut s = State::new();
        assert!(s.news(METH, 0, false).is_none() && s.news(METH, 5, false).is_none());
        assert!(s.news(METH, 0, false).is_some() && s.news(METH, 0, false).is_none());
        assert!(s.news(METH, 5, true).is_none() && s.news(METH, 0, true).is_none());
        s.kept.cash = CASH_MOST;
        assert!(s.news(METH, 0, true).is_some() && s.news(METH, 0, true).is_none());
    }

    #[test]
    fn it_is_kept_with_the_save() {
        let k = Kept { met: true, deals: false, cash: 720, sold: 10 };
        let look = vec![[0xe607_5a5d, 0x44e2_1c90], [7, 0]];
        let mut s = State { kept: k, ..State::new() };
        s.look.pieces = look.clone();
        *state() = [State::new(), s];
        let lines = save_lines();
        assert_eq!((parse(&lines, ACID), parse_look(&lines, ACID)), (k, look));
        assert!(parse(&lines, METH) == NEW && parse_look(&lines, METH).is_empty());
        *state() = [const { State::new() }; N];
        assert!(save_lines().is_empty());
        assert!(parse_look(&["dealerlook0 1:2 x".to_owned()], 0).is_empty());
    }

    #[test]
    fn the_backpack_comes_before_the_cash() {
        assert_eq!(line(METH, true, 500, true), casita::TAKES);
        assert_eq!(line(METH, false, 500, true), "Hold Y   Collect $500");
        assert_eq!(line(METH, false, 0, true), casita::GIVES);
        assert!(line(ACID, false, 0, false).ends_with("Jeff"));
        // Clear of the stove's line.
        for (d, work) in [[-3840.40f32, -4955.20], [-2950.66, -6365.53]].into_iter().enumerate() {
            assert!((WHO[d].post[0] - work[0]).hypot(WHO[d].post[1] - work[1]) > TALKS_AT + 1.3);
        }
    }
}
