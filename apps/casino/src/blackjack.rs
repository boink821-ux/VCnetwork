//! Blackjack by the rules of a good real table: six decks, shuffled when a
//! quarter is left, the dealer stands on every 17 and looks for blackjack
//! first, blackjack pays 3 to 2, double any first two cards (after a split
//! too), split up to four hands, split aces get one card each.

use crate::rng::Rng;

/// 0..52: the rank is `c % 13` (0 the ace, 12 the king), the suit `c / 13`.
pub type Card = u8;

const DECKS: usize = 6;
const CUT: usize = DECKS * 52 / 4;
const MOST_HANDS: usize = 4;

/// The best total of a hand, and whether an ace counts 11 in it.
pub fn total(cards: &[Card]) -> (u32, bool) {
    let sum: u32 = cards.iter().map(|&c| value(c)).sum();
    if sum <= 11 && cards.iter().any(|c| c % 13 == 0) { (sum + 10, true) } else { (sum, false) }
}

/// An ace 1, a picture 10.
pub fn value(card: Card) -> u32 {
    (u32::from(card % 13) + 1).min(10)
}

fn natural(cards: &[Card]) -> bool {
    cards.len() == 2 && total(cards).0 == 21
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Hit,
    Stand,
    Double,
    Split,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Blackjack,
    Win,
    Push,
    Lose,
    Bust,
}

/// What happened, in order, for the table to show one after another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Player(usize, Card),
    Dealer(Card),
    /// The dealer's second card, face down.
    Hole,
    /// It is turned over.
    Turn(Card),
    /// This hand's second card starts a new hand at the end.
    Split(usize),
    Doubled(usize),
    /// The hand being played now.
    Now(usize),
    Over,
}

#[derive(Clone, Debug)]
pub struct Hand {
    pub cards: Vec<Card>,
    pub bet: i64,
    pub end: Option<End>,
    done: bool,
    aces: bool,
}

pub struct Table {
    shoe: Vec<Card>,
    pub hands: Vec<Hand>,
    pub dealer: Vec<Card>,
    pub at: usize,
    pub over: bool,
    /// All that comes back at the end, the bets in it.
    pub back: i64,
    pub events: Vec<Event>,
}

impl Table {
    pub fn new() -> Table {
        Table { shoe: Vec::new(), hands: Vec::new(), dealer: Vec::new(), at: 0, over: true, back: 0, events: Vec::new() }
    }

    fn draw(&mut self) -> Card {
        self.shoe.pop().unwrap_or(0)
    }

    fn give(&mut self, hand: usize) {
        let c = self.draw();
        self.hands[hand].cards.push(c);
        self.events.push(Event::Player(hand, c));
    }

    pub fn deal(&mut self, bet: i64, rng: &mut Rng) {
        if self.shoe.len() < CUT {
            self.shoe = (0..DECKS * 52).map(|i| (i % 52) as Card).collect();
            rng.shuffle(&mut self.shoe);
        }
        self.hands = vec![Hand { cards: Vec::new(), bet, end: None, done: false, aces: false }];
        (self.at, self.over, self.back) = (0, false, 0);
        self.dealer.clear();
        self.events.clear();
        self.give(0);
        let up = self.draw();
        self.dealer.push(up);
        self.events.push(Event::Dealer(up));
        self.give(0);
        let hole = self.draw();
        self.dealer.push(hole);
        self.events.push(Event::Hole);
        self.events.push(Event::Now(0));
        if natural(&self.hands[0].cards) || natural(&self.dealer) {
            self.finish();
        }
    }

    /// What the player may do, `spare` chips not on the table.
    pub fn choices(&self, spare: i64) -> Vec<Act> {
        if self.over {
            return Vec::new();
        }
        let h = &self.hands[self.at];
        let mut all = vec![Act::Hit, Act::Stand];
        if h.cards.len() == 2 && spare >= h.bet {
            all.push(Act::Double);
            if value(h.cards[0]) == value(h.cards[1]) && self.hands.len() < MOST_HANDS && !h.aces {
                all.push(Act::Split);
            }
        }
        all
    }

    /// Does `act` if it is allowed. Double and split take the hand's bet
    /// once more: the caller has taken it from the chips.
    pub fn act(&mut self, act: Act, spare: i64) -> bool {
        if !self.choices(spare).contains(&act) {
            return false;
        }
        let i = self.at;
        match act {
            Act::Hit => {
                self.give(i);
                if total(&self.hands[i].cards).0 >= 21 {
                    self.hands[i].done = true;
                }
            }
            Act::Stand => self.hands[i].done = true,
            Act::Double => {
                self.hands[i].bet *= 2;
                self.events.push(Event::Doubled(i));
                self.give(i);
                self.hands[i].done = true;
            }
            Act::Split => {
                let second = self.hands[i].cards.pop().unwrap_or(0);
                let aces = second % 13 == 0;
                let bet = self.hands[i].bet;
                self.hands[i].aces = aces;
                self.hands.push(Hand { cards: vec![second], bet, end: None, done: false, aces });
                self.events.push(Event::Split(i));
                let new = self.hands.len() - 1;
                self.give(i);
                self.give(new);
                for h in [i, new] {
                    if aces || total(&self.hands[h].cards).0 == 21 {
                        self.hands[h].done = true;
                    }
                }
            }
        }
        match self.hands.iter().position(|h| !h.done) {
            Some(next) => {
                if next != self.at {
                    self.events.push(Event::Now(next));
                }
                self.at = next;
            }
            None => self.finish(),
        }
        true
    }

    fn finish(&mut self) {
        self.events.push(Event::Turn(self.dealer[1]));
        let first = self.hands.len() == 1;
        let player_natural = first && natural(&self.hands[0].cards);
        // The dealer draws only against a hand still in play.
        if !player_natural && !natural(&self.dealer) && self.hands.iter().any(|h| total(&h.cards).0 <= 21) {
            while total(&self.dealer).0 < 17 {
                let c = self.draw();
                self.dealer.push(c);
                self.events.push(Event::Dealer(c));
            }
        }
        let theirs = total(&self.dealer).0;
        let dealer_natural = natural(&self.dealer);
        for h in &mut self.hands {
            let ours = total(&h.cards).0;
            let end = if ours > 21 {
                End::Bust
            } else if player_natural {
                if dealer_natural { End::Push } else { End::Blackjack }
            } else if dealer_natural {
                End::Lose
            } else if theirs > 21 || ours > theirs {
                End::Win
            } else if ours == theirs {
                End::Push
            } else {
                End::Lose
            };
            h.done = true;
            h.end = Some(end);
            self.back += match end {
                End::Blackjack => h.bet + h.bet * 3 / 2,
                End::Win => h.bet * 2,
                End::Push => h.bet,
                End::Lose | End::Bust => 0,
            };
        }
        self.over = true;
        self.events.push(Event::Over);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A table with these cards next, in order.
    fn stacked(cards: &[Card]) -> Table {
        let mut t = Table::new();
        t.shoe = vec![9; 200];
        t.shoe.extend(cards.iter().rev());
        t
    }

    fn play(cards: &[Card], acts: &[Act]) -> Table {
        let mut t = stacked(cards);
        t.deal(100, &mut Rng::from_seed(1));
        for a in acts {
            assert!(t.act(*a, 1000), "{a:?} {:?}", t.hands);
        }
        t
    }

    // Ranks: 0 ace, 1 two ... 9 ten, 12 king. Dealt: player, dealer, player, hole.
    #[test]
    fn hands_are_counted_as_at_a_table() {
        assert_eq!(total(&[0, 12]), (21, true));
        assert_eq!(total(&[0, 13]), (12, true));
        assert_eq!(total(&[0, 5, 9]), (17, false));
        assert_eq!(total(&[9, 9, 1]), (22, false));
    }

    #[test]
    fn blackjack_pays_three_to_two_and_ends_at_once() {
        let t = play(&[0, 5, 12, 6], &[]);
        assert!(t.over && t.dealer.len() == 2);
        assert_eq!((t.hands[0].end, t.back), (Some(End::Blackjack), 250));
        assert_eq!(play(&[0, 0, 12, 12], &[]).back, 100);
        let t = play(&[9, 0, 9, 12], &[]);
        assert_eq!((t.hands[0].end, t.back), (Some(End::Lose), 0));
    }

    #[test]
    fn the_dealer_draws_to_sixteen_and_stands_on_all_seventeens() {
        // 20 against 10 + 6 + 5.
        let t = play(&[9, 9, 9, 5, 4], &[Act::Stand]);
        assert_eq!((t.dealer.len(), t.back), (3, 0));
        // 18 against a soft 17: no card more.
        let t = play(&[9, 0, 7, 5], &[Act::Stand]);
        assert_eq!((t.dealer.len(), t.back), (2, 200));
        // Bust: the dealer does not draw.
        let t = play(&[9, 9, 5, 5, 9], &[Act::Hit]);
        assert_eq!((t.dealer.len(), t.hands[0].end, t.back), (2, Some(End::Bust), 0));
        // Even money back.
        assert_eq!(play(&[9, 9, 9, 9], &[Act::Stand]).back, 100);
    }

    #[test]
    fn double_and_split_play_out_every_hand() {
        // 5 + 6, doubled with a ten: 21 against 17.
        let t = play(&[4, 9, 5, 6, 9], &[Act::Double]);
        assert_eq!((t.hands[0].bet, t.back), (200, 400));
        // Eights split: 8 + 10 and 8 + 3 doubled with a ten, dealer 10 + 7.
        let t = play(&[7, 9, 20, 6, 9, 2, 9], &[Act::Split, Act::Stand, Act::Double]);
        assert_eq!((t.hands.len(), t.back), (2, 200 + 400));
        // Split aces: one card each, and a ten makes 21, not a blackjack.
        let t = play(&[0, 9, 13, 6, 9, 9], &[Act::Split]);
        assert!(t.over);
        assert_eq!((t.hands[0].end, t.back), (Some(End::Win), 400));
        // Without the chips neither is offered.
        let mut t = stacked(&[7, 9, 20, 6]);
        t.deal(100, &mut Rng::from_seed(1));
        assert_eq!(t.choices(99), [Act::Hit, Act::Stand]);
        assert!(!t.act(Act::Split, 99));
    }

    /// Basic strategy for these rules.
    fn best(t: &Table) -> Act {
        let h = &t.hands[t.at].cards;
        let up = match value(t.dealer[0]) { 1 => 11, v => v };
        let may = t.choices(i64::MAX);
        let (n, soft) = total(h);
        if may.contains(&Act::Split) {
            let split = match value(h[0]) {
                1 | 8 => true,
                2 | 3 | 7 => up <= 7,
                4 => up == 5 || up == 6,
                6 => up <= 6,
                9 => up <= 9 && up != 7,
                _ => false,
            };
            if split {
                return Act::Split;
            }
        }
        let double = may.contains(&Act::Double)
            && if soft {
                match n { 13 | 14 => (5..=6).contains(&up), 15 | 16 => (4..=6).contains(&up), 17 | 18 => (3..=6).contains(&up), _ => false }
            } else {
                match n { 9 => (3..=6).contains(&up), 10 => up <= 9, 11 => up <= 10, _ => false }
            };
        if double {
            return Act::Double;
        }
        let stand = if soft { n >= 19 || (n == 18 && up <= 8) } else { n >= 17 || (n >= 13 && up <= 6) || (n == 12 && (4..=6).contains(&up)) };
        if stand { Act::Stand } else { Act::Hit }
    }

    #[test]
    fn the_house_keeps_about_half_a_percent() {
        let rounds: i64 = if cfg!(debug_assertions) { 400_000 } else { 40_000_000 };
        let mut rng = Rng::from_seed(11);
        let mut t = Table::new();
        let mut net = 0;
        for _ in 0..rounds {
            t.deal(100, &mut rng);
            while !t.over {
                let a = best(&t);
                assert!(t.act(a, i64::MAX));
            }
            net += t.back - t.hands.iter().map(|h| h.bet).sum::<i64>();
        }
        let edge = -(net as f64) / rounds as f64;
        println!("blackjack: the house keeps {edge:.3} % over {rounds} hands");
        assert!((-0.4..1.2).contains(&edge), "{edge}");
    }

    #[test]
    fn a_shoe_has_every_card_six_times() {
        let mut t = Table::new();
        t.deal(10, &mut Rng::from_seed(3));
        let mut n = [0; 52];
        for c in t.shoe.iter().chain(&t.hands[0].cards).chain(&t.dealer) {
            n[usize::from(*c)] += 1;
        }
        assert!(t.over || n.iter().all(|x| *x == 6), "{n:?}");
    }
}
