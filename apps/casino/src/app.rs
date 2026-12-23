//! The casino's pages: what the buttons do and how each page looks. Money
//! goes through [`House`], so the whole app can be played in a test.

use std::time::{Duration, Instant};

use crate::blackjack::{Act, Card, End, Event, Table, total};
use crate::draw::*;
use crate::rng::Rng;
use crate::slots::{self, REELS, STOPS, Symbol};
use crate::sound::Sound;

#[path = "track.rs"]
mod track;
use track::Track;
#[path = "roulette.rs"]
mod roulette;
use roulette::Layout;
#[path = "sports.rs"]
mod sports;
use sports::Book;

pub const UP: u32 = 1;
pub const DOWN: u32 = 2;
pub const LEFT: u32 = 4;
pub const RIGHT: u32 = 8;
pub const A: u32 = 0x10;
pub const B: u32 = 0x20;

pub const NAME: &str = "Casino";
/// The bets on the main floor and in the high roller room.
const BETS: [&[i64]; 2] = [&[10, 50, 100, 500, 1_000, 5_000, 10_000], &[10_000, 25_000, 50_000, 100_000]];
const PACKS: [[u32; 4]; 2] = [[100, 1_000, 10_000, 100_000], [10_000, 100_000, 500_000, 1_000_000]];
/// All bets of a save together that open the high roller room.
pub const HIGH_ROLLER: i64 = 250_000;
/// The room's colours in place of the green.
const VELVET: u32 = 0x4a1020;
const NIGHT: u32 = 0x12070b;
const PLUM: u32 = 0x2b0f18;
const STOP_AT: [f32; REELS] = [0.8, 1.1, 1.4, 1.75, 2.15];
/// How long the winning lines move, in seconds; then they stand still.
const WIN_MOVES: f32 = 9.0;
const CARD_EVERY: Duration = Duration::from_millis(330);
const SAY_FOR: Duration = Duration::from_secs(5);

/// PandaMart's side: the money and the way out.
pub trait House {
    fn buy(&mut self, dollars: u32) -> bool;
    fn cash_out(&mut self) -> bool;
    fn change(&mut self, by: i64, world: u32) -> bool;
    fn close(&mut self);
    fn log(&mut self, line: &str);
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Money {
    pub ready: bool,
    pub world: u32,
    pub cash: i64,
    pub chips: i64,
    pub busy: bool,
    pub ended: u32,
    pub result: u32,
    /// All bets of this save so far.
    pub bet: i64,
    /// The day in the game.
    pub day: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Lobby,
    Slots,
    Blackjack,
    Roulette,
    Races,
    Sports,
    Cashier,
}

struct Spin {
    since: Instant,
    /// Each reel's stop before, and how many stops it turns.
    from: [usize; REELS],
    turns: [f32; REELS],
    win: i64,
}

#[derive(Clone, Default)]
struct Shown {
    cards: Vec<Card>,
    bet: i64,
}

struct Art {
    symbols: Vec<(Symbol, Sprite)>,
    suits: Vec<Sprite>,
    crests: Vec<Sprite>,
    icon: Sprite,
}

pub struct App {
    rng: Rng,
    art: Art,
    /// To be played, oldest first.
    pub sounds: Vec<Sound>,
    pub sound_on: bool,
    /// In the high roller room (1) or on the main floor (0).
    room: usize,
    /// Reels stopped and stops passed that were heard.
    heard: (usize, usize),
    ticked: Instant,
    page: Page,
    at: usize,
    back: Page,
    money: Money,
    bet: usize,
    said: Option<(String, Instant)>,
    /// Winnings in the chips that the page has not shown yet.
    hidden: i64,
    /// Winnings the house could not take yet.
    owed: i64,
    stops: [usize; REELS],
    /// Since when the reels stand, for the winning lines.
    shown_at: Instant,
    /// The pay table is up.
    pays_up: bool,
    spin: Option<Spin>,
    won: Option<i64>,
    table: Table,
    queue: Vec<Event>,
    next_card: Instant,
    hands: Vec<Shown>,
    dealer: Vec<Option<Card>>,
    playing: usize,
    settled: bool,
    choice: usize,
    track: Track,
    layout: Layout,
    book: Book,
    dirty: bool,
}

fn dollars(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    format!("{}${out}", if n < 0 { "-" } else { "" })
}

/// "$2.5M", "$300K": for the pay table's small boxes.
fn short(n: i64) -> String {
    let (unit, mark) = if n >= 1_000_000 { (100_000, "M") } else { (100, "K") };
    let tenths = n / unit;
    if tenths % 10 == 0 { format!("{}{mark}", dollars(tenths / 10)) } else { format!("{}.{}{mark}", dollars(tenths / 10), tenths % 10) }
}

fn step(at: usize, n: usize, act: u32) -> usize {
    if act & UP != 0 {
        (at + n - 1) % n
    } else if act & DOWN != 0 {
        (at + 1) % n
    } else {
        at
    }
}

impl App {
    pub fn new(mut rng: Rng) -> App {
        let track = Track::new(&mut rng);
        let art = Art {
            symbols: symbols(),
            suits: (0..4).map(suit).collect(),
            crests: crests(),
            icon: icon(128, true),
        };
        App {
            rng, art, sounds: Vec::new(), sound_on: true, room: 0, heard: (REELS, 0), ticked: Instant::now(), page: Page::Lobby, at: 0, back: Page::Lobby, money: Money::default(), bet: 2, said: None, hidden: 0, owed: 0,
            stops: [18, 0, 25, 0, 18], shown_at: Instant::now(), pays_up: false, spin: None, won: None, table: Table::new(), queue: Vec::new(), next_card: Instant::now(),
            hands: Vec::new(), dealer: Vec::new(), playing: 0, settled: true, choice: 0, track, layout: Layout::new(), book: Book::new(), dirty: true,
        }
    }

    pub fn opened(&mut self) {
        (self.page, self.at, self.said, self.dirty) = (Page::Lobby, 0, None, true);
        self.spin = None;
        self.track.leave();
        self.layout.clear();
        self.book.leave();
        self.pays_up = false;
        self.won = None;
        self.hidden = 0;
        self.sounds.clear();
        self.clear_table();
    }

    fn clear_table(&mut self) {
        self.queue.clear();
        self.hands.clear();
        self.dealer.clear();
        self.settled = true;
        self.choice = 0;
    }

    /// The app is closed: a hand still out is stood on and settled, as a
    /// dealer does for a player who walks away.
    pub fn closed(&mut self, house: &mut dyn House) {
        while !self.table.over {
            if !self.table.act(Act::Stand, 0) {
                break;
            }
            if self.table.over {
                self.pay_table(house);
            }
        }
        self.hidden = 0;
        self.spin = None;
        self.track.leave();
        self.layout.clear();
        self.book.leave();
        self.clear_table();
    }

    fn bet_now(&self) -> i64 {
        self.bets()[self.bet]
    }

    fn bets(&self) -> &'static [i64] {
        BETS[self.room]
    }

    fn play(&mut self, s: Sound) {
        if self.sound_on {
            self.sounds.push(s);
        }
    }

    fn high_roller(&self) -> bool {
        self.money.bet >= HIGH_ROLLER
    }

    /// Goes to a room, on its lowest bet but one.
    fn enter(&mut self, room: usize) {
        (self.room, self.bet) = (room, if room == 0 { 2 } else { 0 });
        self.won = None;
        self.layout.clear();
        if self.table.over {
            self.clear_table();
        }
    }

    fn say(&mut self, line: impl Into<String>, now: Instant) {
        self.said = Some((line.into(), now));
        self.dirty = true;
    }

    fn win(&mut self, chips: i64, house: &mut dyn House) {
        self.owed += chips;
        self.pay_owed(house);
    }

    fn pay_owed(&mut self, house: &mut dyn House) {
        if self.owed > 0 && house.change(self.owed, self.money.world) {
            self.money.chips += self.owed;
            self.owed = 0;
        }
    }

    fn pay_table(&mut self, house: &mut dyn House) {
        let back = self.table.back;
        let staked: i64 = self.table.hands.iter().map(|h| h.bet).sum();
        let ends: Vec<_> = self.table.hands.iter().map(|h| (total(&h.cards).0, h.end)).collect();
        house.log(&format!("blackjack: {} on the table, {} back; hands {ends:?}, dealer {}", dollars(staked), dollars(back), total(&self.table.dealer).0));
        self.hidden += back;
        self.win(back, house);
    }

    /// What PandaMart says of the money now.
    pub fn money(&mut self, m: Money, house: &mut dyn House, now: Instant) {
        if m == self.money {
            self.pay_owed(house);
            return;
        }
        let old = std::mem::replace(&mut self.money, m);
        self.dirty = true;
        if m.world == old.world && old.ready && old.bet < HIGH_ROLLER && self.high_roller() {
            self.say("The High Roller room is open to you now!", now);
            self.play(Sound::Unlock);
        }
        if !self.high_roller() && self.room == 1 {
            self.enter(0);
        }
        if m.world != old.world {
            // Another save: what was on the table was the other one's.
            self.owed = 0;
            self.hidden = 0;
            self.table = Table::new();
            self.spin = None;
            self.track.leave();
            self.layout.clear();
            self.book.leave();
            self.clear_table();
        } else if m.ended != old.ended {
            let line = match m.result {
                1 if m.chips > 0 => "Your chips are ready. Good luck!",
                1 => "Paid out. The cash is yours.",
                2 => "You don't have enough cash for that.",
                _ => "The game did not take that payment. Try again.",
            };
            self.say(line, now);
            self.play(if m.result == 1 { Sound::Chips } else { Sound::No });
        }
        self.pay_owed(house);
    }

    /// Takes a bet from the chips; false when there are not enough.
    fn stake(&mut self, bet: i64, house: &mut dyn House, now: Instant) -> bool {
        if !self.money.ready {
            self.say("One moment, the save is still loading.", now);
        } else if self.money.chips < bet {
            if self.money.busy {
                self.say("The cashier is still busy.", now);
            } else {
                self.back = self.page;
                (self.page, self.at) = (Page::Cashier, 0);
                self.say("You need more chips for that bet.", now);
            }
        } else if house.change(-bet, self.money.world) {
            self.money.chips -= bet;
            self.play(Sound::Chips);
            return true;
        } else {
            self.say("The cashier is still busy.", now);
        }
        self.play(Sound::No);
        false
    }

    pub fn press(&mut self, act: u32, house: &mut dyn House, now: Instant) {
        self.dirty = true;
        let quiet = self.sounds.len();
        let before = (self.page, self.at, self.bet, self.choice, self.layout.cursor(), self.book.cursor());
        self.act(act, house, now);
        // Nothing said for itself: the cursor's own sound.
        if self.sounds.len() == quiet && before != (self.page, self.at, self.bet, self.choice, self.layout.cursor(), self.book.cursor()) {
            self.play(if act & (A | B) != 0 { Sound::Pick } else { Sound::Move });
        }
    }

    fn act(&mut self, act: u32, house: &mut dyn House, now: Instant) {
        match self.page {
            Page::Lobby => {
                self.at = step(self.at, 8, act);
                if act & A != 0 && self.at == 6 {
                    if self.high_roller() {
                        self.enter(1 - self.room);
                        self.at = 0;
                        self.play(Sound::Unlock);
                    } else {
                        let left = HIGH_ROLLER - self.money.bet;
                        self.say(format!("Bet {} more to open this room.", dollars(left)), now);
                        self.play(Sound::No);
                    }
                } else if act & A != 0 && self.at == 7 {
                    self.sound_on = !self.sound_on;
                    self.play(Sound::Pick);
                } else if act & A != 0 {
                    self.said = None;
                    self.back = Page::Lobby;
                    self.page = [Page::Slots, Page::Blackjack, Page::Roulette, Page::Races, Page::Sports, Page::Cashier][self.at];
                    if self.page == Page::Cashier {
                        self.at = 0;
                    }
                } else if act & B != 0 {
                    house.close();
                }
            }
            Page::Cashier => {
                self.at = step(self.at, PACKS[0].len() + 1, act);
                if act & B != 0 {
                    self.page = self.back;
                    self.at = if self.page == Page::Lobby { 5 } else { 0 };
                } else if act & A != 0 {
                    self.cashier(house, now);
                }
            }
            Page::Races => self.track(act, house, now),
            Page::Roulette => self.roulette(act, house, now),
            Page::Sports => self.sports(act, house, now),
            Page::Slots => self.slots(act, house, now),
            Page::Blackjack => self.blackjack(act, house, now),
        }
    }

    fn cashier(&mut self, house: &mut dyn House, now: Instant) {
        let busy = self.money.busy;
        self.pay_desk(house, now);
        self.play(if self.money.busy && !busy { Sound::Pick } else { Sound::No });
    }

    fn pay_desk(&mut self, house: &mut dyn House, now: Instant) {
        if self.money.busy {
            return self.say("The cashier is still busy.", now);
        }
        if !self.money.ready {
            return self.say("One moment, the save is still loading.", now);
        }
        match PACKS[self.room].get(self.at) {
            Some(&n) if i64::from(n) > self.money.cash => self.say("You don't have enough cash for that.", now),
            Some(&n) => {
                if house.buy(n) {
                    self.say(format!("Buying {} in chips...", dollars(n.into())), now);
                    self.money.busy = true;
                }
            }
            None if self.money.chips <= 0 => self.say("You have no chips to cash out.", now),
            None if !self.table.over => self.say("Finish your hand first.", now),
            None => {
                if house.cash_out() {
                    self.say(format!("Cashing out {}...", dollars(self.money.chips)), now);
                    self.money.busy = true;
                }
            }
        }
    }

    fn change_bet(&mut self, act: u32) {
        if act & LEFT != 0 {
            self.bet = self.bet.saturating_sub(1);
        } else if act & RIGHT != 0 {
            self.bet = (self.bet + 1).min(self.bets().len() - 1);
        }
    }

    fn slots(&mut self, act: u32, house: &mut dyn House, now: Instant) {
        if self.spin.is_some() {
            // A again stops the reels at once.
            if act & A != 0 {
                self.stop_reels();
            }
            return;
        }
        self.change_bet(act);
        if act & (LEFT | RIGHT) != 0 {
            self.won = None;
        } else if act & UP != 0 {
            self.bet = self.bets().len() - 1;
            self.won = None;
        } else if act & DOWN != 0 {
            self.pays_up = !self.pays_up;
            self.play(Sound::Pick);
        } else if act & B != 0 && self.pays_up {
            self.pays_up = false;
        } else if act & B != 0 {
            (self.page, self.at) = (Page::Lobby, 0);
        } else if act & A != 0 && self.stake(self.bet_now(), house, now) {
            let bet = self.bet_now();
            let stops = slots::spin(&mut self.rng);
            let win = slots::total(stops) * bet;
            house.log(&format!("slots: bet {}, lines {:?}, won {}", dollars(bet), slots::wins(stops), dollars(win)));
            // The reels turn on to where they have already been drawn to stop.
            let turns = std::array::from_fn(|i| ((stops[i] + STOPS - self.stops[i]) % STOPS + STOPS * if i > 2 { 2 } else { 1 }) as f32);
            self.spin = Some(Spin { since: now, from: self.stops, turns, win });
            self.stops = stops;
            self.heard = (0, 0);
            self.won = None;
            self.pays_up = false;
            self.said = None;
            self.hidden += win;
            self.win(win, house);
        }
    }

    fn stop_reels(&mut self) {
        if let Some(s) = self.spin.take() {
            self.won = Some(s.win);
            self.shown_at = Instant::now();
            self.hidden -= s.win;
            self.play(Sound::Stop);
            let times = slots::total(self.stops);
            match times {
                0 => {}
                1 => self.play(Sound::Even),
                2..=9 => self.play(Sound::Win),
                10..=999 => self.play(Sound::Big),
                _ => self.play(Sound::Jackpot),
            }
            self.dirty = true;
        }
    }

    fn acts(&self) -> Vec<Act> {
        if self.queue.is_empty() { self.table.choices(self.money.chips) } else { Vec::new() }
    }

    fn blackjack(&mut self, act: u32, house: &mut dyn House, now: Instant) {
        if !self.queue.is_empty() {
            // A again shows the rest at once.
            if act & A != 0 {
                while !self.queue.is_empty() {
                    self.show_next();
                }
                // One card's sound for all of them, then how it ended.
                let end = self.sounds.last().copied().filter(|s| *s != Sound::Card);
                self.sounds.clear();
                self.play(Sound::Card);
                if let Some(end) = end {
                    self.play(end);
                }
            }
            return;
        }
        if self.table.over {
            self.change_bet(act);
            if act & B != 0 {
                (self.page, self.at) = (Page::Lobby, 1);
            } else if act & A != 0 && self.stake(self.bet_now(), house, now) {
                self.said = None;
                self.clear_table();
                self.settled = false;
                self.table.deal(self.bet_now(), &mut self.rng);
                self.after_act(house, now);
            }
            return;
        }
        let acts = self.acts();
        self.choice = self.choice.min(acts.len() - 1);
        if act & (LEFT | UP) != 0 {
            self.choice = self.choice.saturating_sub(1);
        } else if act & (RIGHT | DOWN) != 0 {
            self.choice = (self.choice + 1).min(acts.len() - 1);
        } else if act & B != 0 {
            self.say("Finish your hand first.", now);
        } else if act & A != 0 {
            let what = acts[self.choice];
            if matches!(what, Act::Double | Act::Split) {
                let more = self.table.hands[self.table.at].bet;
                let spare = self.money.chips;
                if !self.stake(more, house, now) {
                    return;
                }
                self.table.act(what, spare);
            } else {
                self.table.act(what, 0);
            }
            self.said = None;
            self.choice = 0;
            self.after_act(house, now);
        }
    }

    fn after_act(&mut self, house: &mut dyn House, now: Instant) {
        self.queue.append(&mut self.table.events);
        self.next_card = now;
        if self.table.over {
            self.pay_table(house);
        }
    }

    fn show_next(&mut self) {
        if self.queue.is_empty() {
            return;
        }
        self.dirty = true;
        let bet = self.bet_now();
        let hand = |hands: &mut Vec<Shown>, i: usize| {
            while hands.len() <= i {
                hands.push(Shown { cards: Vec::new(), bet });
            }
        };
        let next = self.queue.remove(0);
        if matches!(next, Event::Player(..) | Event::Dealer(_) | Event::Hole | Event::Turn(_) | Event::Split(_)) {
            self.play(Sound::Card);
        }
        match next {
            Event::Player(i, c) => {
                hand(&mut self.hands, i);
                self.hands[i].cards.push(c);
            }
            Event::Dealer(c) => self.dealer.push(Some(c)),
            Event::Hole => self.dealer.push(None),
            Event::Turn(c) => {
                if let Some(h) = self.dealer.get_mut(1) {
                    *h = Some(c);
                }
            }
            Event::Split(i) => {
                let card = self.hands[i].cards.pop();
                self.hands.push(Shown { cards: card.into_iter().collect(), bet: self.hands[i].bet });
            }
            Event::Doubled(i) => self.hands[i].bet *= 2,
            Event::Now(i) => self.playing = i,
            Event::Over => {
                self.settled = true;
                self.hidden = 0;
                let net = self.table.back - self.table.hands.iter().map(|h| h.bet).sum::<i64>();
                self.play(match net {
                    0 => Sound::Even,
                    n if n < 0 => Sound::Lose,
                    _ if self.table.hands.iter().any(|h| h.end == Some(End::Blackjack)) || net >= 2 * self.table.hands[0].bet => Sound::Big,
                    _ => Sound::Win,
                });
            }
        }
    }

    /// Time passes; true when the page looks different now.
    pub fn step(&mut self, now: Instant) -> bool {
        if self.said.as_ref().is_some_and(|s| now.saturating_duration_since(s.1) > SAY_FOR) {
            self.said = None;
            self.dirty = true;
        }
        if let Some(s) = &self.spin {
            self.dirty = true;
            let t = now.saturating_duration_since(s.since).as_secs_f32();
            let stopped = STOP_AT.iter().filter(|at| t >= **at).count();
            let passed = Self::place(s, REELS - 1, t) as usize;
            if stopped == REELS {
                self.stop_reels();
            } else if stopped > self.heard.0 {
                self.play(Sound::Stop);
            } else if passed != self.heard.1 && now.saturating_duration_since(self.ticked) >= Duration::from_millis(55) {
                self.ticked = now;
                self.play(Sound::Tick);
            }
            self.heard = (stopped, passed);
        }
        self.step_race(now);
        self.step_turn(now);
        self.step_sports(now);
        // The winning lines move for a while.
        if self.page == Page::Slots && self.won.is_some_and(|w| w > 0) && !self.pays_up && now.saturating_duration_since(self.shown_at).as_secs_f32() < WIN_MOVES {
            self.dirty = true;
        }
        if !self.queue.is_empty() && now >= self.next_card {
            let quiet = matches!(self.queue[0], Event::Now(_) | Event::Doubled(_) | Event::Over);
            self.show_next();
            self.next_card = if quiet { now } else { now + CARD_EVERY };
        }
        std::mem::take(&mut self.dirty)
    }

    /// Where a reel is, in stops, `t` seconds into a spin.
    fn place(s: &Spin, reel: usize, t: f32) -> f32 {
        let k = (t / STOP_AT[reel]).min(1.0);
        s.from[reel] as f32 + s.turns[reel] * (1.0 - (1.0 - k).powi(3))
    }

    // ------------------------------------------------------------ the look

    fn pays(&self, n: i64) -> String {
        if self.bet_now() >= 5_000 { short(n) } else { dollars(n) }
    }

    fn felt(&self) -> u32 {
        [FELT, VELVET][self.room]
    }

    fn panel(&self) -> u32 {
        [PANEL, PLUM][self.room]
    }

    pub fn draw(&self, c: &mut Canvas, now: Instant) {
        c.unclip();
        if self.page == Page::Races {
            return self.draw_track(c, now);
        }
        if matches!(self.page, Page::Slots | Page::Roulette | Page::Sports) {
            match self.page {
                Page::Slots => self.draw_slots(c, now),
                Page::Sports => self.draw_sports(c, now),
                _ => self.draw_roulette(c, now),
            }
            if let Some((line, _)) = &self.said {
                c.rect(12.0, 276.0, 296.0, 38.0, 9.0, 0x0a1122, 1.0);
                c.rect(14.0, 278.0, 292.0, 34.0, 7.5, 0xf5b82e, 1.0);
                c.label(160.0, 295.0, 15.0, 0x0a1122, line, 276.0, 1);
            }
            return;
        }
        c.rect(0.0, 0.0, 320.0, 640.0, 0.0, [DARK, NIGHT][self.room], 1.0);
        c.rect(0.0, 0.0, 320.0, 92.0, 0.0, self.felt(), 1.0);
        c.rect(0.0, 91.0, 320.0, 1.5, 0.0, GOLD, 1.0);
        let title = match self.page {
            Page::Lobby => NAME,
            Page::Races | Page::Slots | Page::Roulette | Page::Sports => "",
            Page::Blackjack => "Blackjack",
            Page::Cashier => "Cashier",
        };
        let left = if self.page == Page::Lobby {
            c.sprite(&self.art.icon, 36.0, 57.0, 38.0);
            62.0
        } else {
            18.0
        };
        c.text(left, 40.0, 24.0, 700, WHITE, title, 140.0, 0);
        if self.room == 1 {
            c.text(left, 24.0, 10.5, 700, GOLD, "HIGH ROLLER", 140.0, 0);
        }
        c.text(302.0, 34.0, 11.0, 600, SOFT, "CHIPS", 90.0, 2);
        c.text(302.0, 47.0, 21.0, 700, GOLD, &dollars((self.money.chips + self.owed - self.hidden).max(0)), 120.0, 2);
        match self.page {
            Page::Lobby => self.draw_lobby(c),
            Page::Races | Page::Slots | Page::Roulette | Page::Sports => {}
            Page::Cashier => self.draw_cashier(c),
            Page::Blackjack => self.draw_table(c),
        }
        if let Some((line, _)) = &self.said {
            c.rect(14.0, 528.0, 292.0, 40.0, 8.0, GOLD, 1.0);
            c.text(160.0, 538.0, 14.0, 600, INK, line, 276.0, 1);
        }
        let hint = match self.page {
            Page::Lobby => "A  Open      B  Leave",
            Page::Cashier => "A  Choose      B  Back",
            Page::Races | Page::Slots | Page::Roulette | Page::Sports => "",
            Page::Blackjack if !self.queue.is_empty() => "",
            Page::Blackjack if self.table.over => "A  Deal      \u{25c4} \u{25ba}  Bet      B  Back",
            Page::Blackjack => "\u{25c4} \u{25ba}  Choose      A  Play",
        };
        c.text(160.0, 596.0, 13.0, 400, SOFT, hint, 300.0, 1);
    }

    fn row(&self, c: &mut Canvas, y: f32, h: f32, on: bool) {
        if on {
            c.rect(14.0, y - 2.0, 292.0, h + 4.0, 12.0, GOLD, 1.0);
        }
        c.rect(16.0, y, 288.0, h, 10.0, if on { [0x1b4a36, 0x5c1a2b][self.room] } else { self.panel() }, 1.0);
    }

    fn draw_lobby(&self, c: &mut Canvas) {
        c.text(18.0, 100.0, 13.0, 400, SOFT, &format!("Cash on you  {}", dollars(self.money.cash)), 280.0, 0);
        for (i, (name, line)) in [("Flamingo Fever", "Five flamingos: 1,000 times your bet"), ("Blackjack", "Blackjack pays 3 to 2"), ("Roulette", "One zero, up to 36 times your chip"), ("Horse races", "New horses and odds each race"), ("Sportsbook", "One game a day in each sport"), ("Cashier", "Buy chips or cash out")].into_iter().enumerate() {
            let y = 126.0 + i as f32 * 47.5;
            self.row(c, y, 42.0, i == self.at);
            match i {
                0 => {
                    c.rect(41.0, y + 2.0, 38.0, 38.0, 8.0, 0xffffff, 1.0);
                    c.sprite(&self.art.symbols[0].1, 60.0, y + 21.0, 36.0);
                }
                1 => {
                    self.card(c, 37.0, y + 2.0, 0.52, Some(0));
                    self.card(c, 56.0, y + 6.0, 0.52, Some(25));
                }
                2 => c.wheel(60.0, y + 21.0, 19.0, 12.0),
                3 => self.track.badge(c, 60.0, y + 21.0),
                4 => c.sprite(&self.art.crests[0], 60.0, y + 21.0, 39.0),
                _ => c.sprite(&self.art.icon, 60.0, y + 21.0, 37.0),
            }
            c.text(104.0, y + 2.0, 17.0, 700, WHITE, name, 180.0, 0);
            c.text(104.0, y + 23.0, 12.5, 400, SOFT, line, 192.0, 0);
        }
        // The room, with how far he is while it is shut.
        self.row(c, 412.0, 66.0, self.at == 6);
        let open = self.high_roller();
        let (name, line) = match (open, self.room) {
            (true, 1) => ("Main floor", "Back to bets from $10".to_owned()),
            (true, _) => ("High Roller", "Bets from $10,000 to $100,000".to_owned()),
            _ => ("High Roller", format!("{} of {} bet", dollars(self.money.bet.max(0)), dollars(HIGH_ROLLER))),
        };
        c.text(32.0, 419.0, 18.0, 700, if open { GOLD } else { WHITE }, name, 130.0, 0);
        c.text(288.0, 422.0, 12.5, 600, if open { GOLD } else { SOFT }, if open { "OPEN" } else { "LOCKED" }, 90.0, 2);
        if open {
            c.text(32.0, 446.0, 13.0, 400, SOFT, &line, 256.0, 0);
        } else {
            c.text(32.0, 442.0, 12.5, 400, SOFT, &line, 256.0, 0);
            let part = (self.money.bet.max(0) as f32 / HIGH_ROLLER as f32).min(1.0);
            c.rect(32.0, 462.0, 256.0, 5.0, 2.5, 0x33483e, 1.0);
            if part > 0.0 {
                c.rect(32.0, 462.0, (256.0 * part).max(5.0), 5.0, 2.5, GOLD, 1.0);
            }
        }
        self.row(c, 486.0, 34.0, self.at == 7);
        c.text(32.0, 494.0, 14.0, 600, WHITE, "Sound", 120.0, 0);
        c.text(288.0, 494.0, 14.0, 600, if self.sound_on { GOLD } else { SOFT }, if self.sound_on { "On" } else { "Off" }, 60.0, 2);
        if self.money.chips <= 0 && self.said.is_none() {
            c.text(160.0, 538.0, 14.0, 400, SOFT, "Buy some chips at the cashier to play.", 290.0, 1);
        }
    }

    fn draw_cashier(&self, c: &mut Canvas) {
        c.text(18.0, 108.0, 13.0, 400, SOFT, &format!("Cash on you  {}", dollars(self.money.cash)), 280.0, 0);
        let packs = PACKS[self.room];
        for i in 0..=packs.len() {
            let y = 136.0 + i as f32 * 62.0 + if i == packs.len() { 14.0 } else { 0.0 };
            self.row(c, y, 52.0, i == self.at);
            let (name, value, fits) = match packs.get(i) {
                Some(&n) => ("Buy chips", dollars(n.into()), i64::from(n) <= self.money.cash),
                None => ("Cash out", dollars(self.money.chips), self.money.chips > 0),
            };
            let ink = if fits && !self.money.busy { WHITE } else { 0x6d7c73 };
            c.text(32.0, y + 14.0, 17.0, 600, ink, name, 130.0, 0);
            c.text(288.0, y + 13.0, 18.0, 700, if ink == WHITE { GOLD } else { ink }, &value, 150.0, 2);
        }
        c.text(160.0, 480.0, 12.5, 400, SOFT, "Chips turn back into cash by themselves", 290.0, 1);
        c.text(160.0, 496.0, 12.5, 400, SOFT, "when you leave the app.", 290.0, 1);
    }

    /// The three boxes of the picture games: chips, the bet, the win.
    fn boxes(&self, c: &mut Canvas, y: f32, bet: i64, win: i64, done: bool) {
        c.label(65.8, y, 19.5, 0xffffff, &dollars((self.money.chips + self.owed - self.hidden).max(0)), 100.0, 1);
        c.label(163.5, y, 19.5, 0xffffff, &dollars(bet), 66.0, 1);
        if done {
            c.label(257.7, y, 19.5, 0xf5b82e, &dollars(win), 94.0, 1);
        }
    }

    /// What the buttons do, along the foot.
    fn keys(&self, c: &mut Canvas, keys: &[(&str, &str)]) {
        let wide = |t: &str| t.chars().count() as f32 * 6.9;
        let all: f32 = keys.iter().map(|k| 22.0 + wide(k.1)).sum::<f32>() + 16.0 * (keys.len() as f32 - 1.0);
        let mut x = 160.0 - all / 2.0;
        for (key, does) in keys {
            c.rect(x, 617.0, 18.0, 15.0, 3.5, 0x2a3b66, 1.0);
            if key.is_ascii() {
                c.label(x + 9.0, 624.5, 10.5, 0xffffff, key, 16.0, 1);
            } else {
                for side in [-1.0f32, 1.0] {
                    for k in 0..6 {
                        let k = k as f32;
                        c.stroke([x + 9.0 + side * (1.8 + k * 0.9), 620.9 + k * 0.6], [x + 9.0 + side * (1.8 + k * 0.9), 628.1 - k * 0.6], 1.0, 0xffffff, 1.0);
                    }
                }
            }
            c.label(x + 22.0, 624.5, 11.5, 0xc3cde6, does, 150.0, 0);
            x += 22.0 + wide(does) + 16.0;
        }
    }

    fn draw_slots(&self, c: &mut Canvas, now: Instant) {
        // The reels' window, as the picture has it.
        const K: f32 = 320.0 / 360.0;
        const TOP: f32 = 381.0 * K;
        const CELL: f32 = 170.0 / 3.0 * K;
        const NAVY: u32 = 0x0a1122;
        const PINK: u32 = 0xf0447c;
        const YELLOW: u32 = 0xf5b82e;
        let middle = |reel: usize| (24.0 + reel as f32 * 63.4 + 29.5) * K;
        c.backdrop([DAY, NIGHT_BAY][self.room]);
        // The winning lines, one after another.
        let wins = if self.spin.is_none() && self.won.is_some_and(|w| w > 0) { slots::wins(self.stops) } else { Vec::new() };
        let since = now.saturating_duration_since(self.shown_at).as_secs_f32().min(WIN_MOVES - 0.1);
        let lit = wins.get((since / 1.1) as usize % wins.len().max(1));
        c.clip(TOP, TOP + CELL * 3.0);
        for i in 0..slots::REELS {
            let x = middle(i);
            let place = match &self.spin {
                Some(s) => Self::place(s, i, now.saturating_duration_since(s.since).as_secs_f32()),
                None => self.stops[i] as f32,
            };
            let (whole, part) = (place.floor() as usize, place.fract());
            for k in 0..4usize {
                // The next stops come in from the top.
                let s = slots::REEL[(whole + STOPS + k - 1) % STOPS];
                let y = TOP + CELL * (2.5 - k as f32 + part);
                let on = lit.is_some_and(|w| i < w.1 && slots::LINES[w.0][i] + k == 2);
                let size = if on { 53.0 + 4.0 * (since * 9.0).sin() } else { 48.0 };
                if on {
                    c.rect(x - 26.2, y - CELL / 2.0, 52.4, CELL, 5.0, 0xffe08a, 1.0);
                }
                if let Some(art) = self.art.symbols.iter().find(|a| a.0 == s) {
                    c.sprite(&art.1, x, y, size);
                }
            }
            // The reel is round: darker at its top and foot.
            for k in 0..14 {
                let dark = 0.42 * (1.0 - k as f32 / 14.0).powi(2);
                c.rect(x - 26.2, TOP + k as f32 * 2.0, 52.4, 2.0, 0.0, NAVY, dark);
                c.rect(x - 26.2, TOP + CELL * 3.0 - (k + 1) as f32 * 2.0, 52.4, 2.0, 0.0, NAVY, dark);
            }
        }
        if let Some(&(line, n, _)) = lit {
            let at = |r: usize| [middle(r), TOP + (slots::LINES[line][r] as f32 + 0.5) * CELL];
            for r in 1..n {
                c.stroke(at(r - 1), at(r), 3.6, 0xffffff, 0.9);
            }
            for r in 1..n {
                c.stroke(at(r - 1), at(r), 2.2, PINK, 1.0);
            }
        }
        c.unclip();
        self.boxes(c, 538.2, self.bet_now(), self.won.unwrap_or(0), self.spin.is_none());
        if self.spin.is_some() {
            for (x, w) in [(10.7, 44.4), (60.4, 44.4), (110.2, 135.1), (250.7, 58.7)] {
                c.rect(x, 561.8, w, 47.1, 10.6, 0x0f1a35, 0.5);
            }
        }
        if self.pays_up {
            return self.draw_pays(c);
        }
        if let Some(w) = self.won.filter(|w| *w > 0) {
            let line = match w / self.bet_now().max(1) {
                1_000.. => "JACKPOT!",
                10.. => "BIG WIN!",
                1 => "BET BACK",
                _ => "YOU WON",
            };
            c.rect(83.5, 256.5, 153.0, 59.0, 11.5, YELLOW, 1.0);
            c.rect(86.0, 259.0, 148.0, 54.0, 9.0, NAVY, 1.0);
            c.label(160.0, 271.5, 13.0, 0xffffff, line, 130.0, 1);
            c.label(160.0, 294.0, 28.0, YELLOW, &dollars(w), 136.0, 1);
        }
    }

    /// What each symbol pays at this bet, over the picture.
    fn draw_pays(&self, c: &mut Canvas) {
        const PAPER: u32 = 0x0a1122;
        c.rect(10.5, 30.5, 299.0, 291.0, 12.0, 0xf5b82e, 1.0);
        c.rect(13.0, 33.0, 294.0, 286.0, 10.0, PAPER, 1.0);
        for (i, head) in ["3", "4", "5"].into_iter().enumerate() {
            c.label(120.0 + i as f32 * 74.0, 45.0, 13.0, 0xc3cde6, head, 60.0, 1);
        }
        c.label(24.0, 45.0, 12.0, 0xc3cde6, "IN A ROW", 60.0, 0);
        for (i, (s, pays)) in slots::PAYS.iter().enumerate() {
            let y = 68.0 + i as f32 * 28.0;
            c.rect(20.0, y - 13.0, 280.0, 26.0, 5.0, if i % 2 == 0 { 0x182648 } else { 0x111c38 }, 1.0);
            c.rect(24.0, y - 12.0, 42.0, 24.0, 4.0, 0xffffff, 1.0);
            if let Some(art) = self.art.symbols.iter().find(|a| a.0 == *s) {
                c.sprite(&art.1, 45.0, y, 25.0);
            }
            for (k, p) in pays.iter().enumerate() {
                let ink = if k == 2 { 0xf5b82e } else { 0xffffff };
                c.label(120.0 + k as f32 * 74.0, y, 15.0, ink, &self.pays(p * self.bet_now()), 68.0, 1);
            }
        }
        c.label(160.0, 290.0, 11.5, 0xc3cde6, "The flamingo stands for any symbol.", 280.0, 1);
        c.label(160.0, 306.0, 11.5, 0xc3cde6, "5 lines, paid from the left. Two cherries: bet back.", 284.0, 1);
    }

    fn draw_bet(&self, c: &mut Canvas, y: f32) {
        c.rect(70.0, y, 180.0, 34.0, 17.0, self.panel(), 1.0);
        let ends = [(88.0, "\u{25c4}", self.bet > 0), (232.0, "\u{25ba}", self.bet + 1 < self.bets().len())];
        for (x, mark, on) in ends {
            c.text(x, y + 7.0, 14.0, 400, if on { GOLD } else { 0x3c4f45 }, mark, 30.0, 1);
        }
        c.text(160.0, y + 6.0, 16.0, 700, WHITE, &format!("Bet {}", dollars(self.bet_now())), 120.0, 1);
    }

    /// A card, 46 x 64 at full size; none is its back.
    fn card(&self, c: &mut Canvas, x: f32, y: f32, k: f32, card: Option<Card>) {
        let (w, h) = (46.0 * k, 64.0 * k);
        c.rect(x - 1.0, y - 1.0, w + 2.0, h + 2.0, 5.5 * k, 0x08110d, 0.55);
        let Some(card) = card else {
            c.rect(x, y, w, h, 5.0 * k, WHITE, 1.0);
            c.rect(x + 3.0 * k, y + 3.0 * k, w - 6.0 * k, h - 6.0 * k, 3.0 * k, 0x145c40, 1.0);
            c.sprite(&self.art.icon, x + w / 2.0, y + h / 2.0, 26.0 * k);
            return;
        };
        c.rect(x, y, w, h, 5.0 * k, 0xfbf9f2, 1.0);
        let suit = card / 13 % 4;
        let rank = ["A", "2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K"][usize::from(card % 13)];
        c.text(x + 11.0 * k, y + 1.0, 17.0 * k, 700, if suit % 2 == 1 { RED } else { INK }, rank, 21.0 * k, 1);
        c.sprite(&self.art.suits[usize::from(suit)], x + 11.0 * k, y + 28.0 * k, 11.0 * k);
        c.sprite(&self.art.suits[usize::from(suit)], x + 29.0 * k, y + 43.0 * k, 26.0 * k);
    }

    /// Cards side by side, closer together when there are many.
    fn cards(&self, c: &mut Canvas, middle: f32, y: f32, k: f32, room: f32, cards: &[Option<Card>]) {
        let n = cards.len();
        if n == 0 {
            return;
        }
        let w = 46.0 * k;
        let gap = if n > 1 { ((room - w) / (n as f32 - 1.0)).min(w + 5.0) } else { 0.0 };
        let x = middle - (gap * (n as f32 - 1.0) + w) / 2.0;
        for (i, card) in cards.iter().enumerate() {
            self.card(c, x + gap * i as f32, y, k, *card);
        }
    }

    fn draw_table(&self, c: &mut Canvas) {
        c.rect(8.0, 100.0, 304.0, 346.0, 16.0, self.felt(), 1.0);
        let up: Vec<Card> = self.dealer.iter().flatten().copied().collect();
        let theirs = if up.is_empty() { "Dealer".into() } else { format!("Dealer  {}", total(&up).0) };
        c.text(160.0, 110.0, 14.0, 600, SOFT, &theirs, 200.0, 1);
        self.cards(c, 160.0, 134.0, 1.1, 280.0, &self.dealer);
        c.text(160.0, 218.0, 11.5, 600, [0x5f9079, 0xb0707f][self.room], "BLACKJACK PAYS 3 TO 2", 280.0, 1);
        c.text(160.0, 233.0, 11.0, 400, [0x5f9079, 0xb0707f][self.room], "Dealer stands on all 17s", 280.0, 1);
        if self.hands.is_empty() {
            c.text(160.0, 316.0, 20.0, 700, WHITE, "Place your bet", 280.0, 1);
        }
        let n = self.hands.len();
        // One hand in the middle, two side by side, three or four in two rows.
        let k = match n { 0 | 1 => 1.25, 2 => 1.0, _ => 0.72 };
        for (i, h) in self.hands.iter().enumerate() {
            let (middle, room) = if n == 1 { (160.0, 280.0) } else { (86.0 + (i % 2) as f32 * 148.0, 132.0) };
            let y = if n > 2 { 256.0 + (i / 2) as f32 * 94.0 } else { 286.0 };
            let now = !self.settled && n > 1 && i == self.playing;
            if now {
                c.rect(middle - 71.0, y - 6.0, 142.0, 64.0 * k + 12.0, 8.0, GOLD, 0.35);
            }
            let cards: Vec<Option<Card>> = h.cards.iter().map(|&x| Some(x)).collect();
            self.cards(c, middle, y, k, room, &cards);
            let (sum, soft) = total(&h.cards);
            let end = self.table.hands.get(i).and_then(|h| h.end).filter(|_| self.settled);
            let (line, ink) = match end {
                Some(End::Blackjack) => ("Blackjack!".to_owned(), GOLD),
                Some(End::Win) => (format!("{sum}  Win"), GOLD),
                Some(End::Push) => (format!("{sum}  Push"), WHITE),
                Some(End::Lose) => (format!("{sum}  Lose"), 0xe58a80),
                Some(End::Bust) => (format!("{sum}  Bust"), 0xe58a80),
                None if soft && sum < 21 => (format!("{} or {sum}", sum - 10), WHITE),
                None => (sum.to_string(), WHITE),
            };
            let y = y + 64.0 * k + 5.0;
            if n == 1 {
                c.text(160.0, y + 2.0, 20.0, 700, ink, &line, 280.0, 1);
                c.text(160.0, y + 30.0, 13.0, 400, SOFT, &format!("Bet {}", dollars(h.bet)), 280.0, 1);
            } else {
                c.text(middle, y, 13.0, 700, ink, &format!("{line}   {}", dollars(h.bet)), 136.0, 1);
            }
        }
        if self.table.over && self.queue.is_empty() {
            if !self.hands.is_empty() {
                let net = self.table.back - self.table.hands.iter().map(|h| h.bet).sum::<i64>();
                let (line, ink) = match net {
                    0 => ("Your bet is returned".to_owned(), WHITE),
                    n if n > 0 => (format!("You won {}!", dollars(n)), GOLD),
                    n => (format!("You lost {}", dollars(-n)), SOFT),
                };
                c.text(160.0, 452.0, 19.0, 700, ink, &line, 290.0, 1);
            }
            self.draw_bet(c, 484.0);
            return;
        }
        let acts = self.acts();
        let w = if acts.is_empty() { 0.0 } else { 292.0 / acts.len() as f32 };
        for (i, act) in acts.iter().enumerate() {
            let on = i == self.choice.min(acts.len() - 1);
            let x = 14.0 + i as f32 * w;
            c.rect(x + 3.0, 462.0, w - 6.0, 44.0, 10.0, if on { GOLD } else { self.panel() }, 1.0);
            let name = match act { Act::Hit => "Hit", Act::Stand => "Stand", Act::Double => "Double", Act::Split => "Split" };
            c.text(x + w / 2.0, 473.0, 16.0, 700, if on { INK } else { WHITE }, name, w - 12.0, 1);
        }
    }
}

#[cfg(test)]
#[path = "app_tests.rs"]
mod tests;
