use super::*;

/// PandaMart's side in a test: the chips as shopchips.rs keeps them.
struct Till {
    m: Money,
    closed: bool,
    asked: Option<i64>,
}

impl House for Till {
    fn buy(&mut self, n: u32) -> bool {
        self.asked = Some(n.into());
        self.m.busy = true;
        true
    }
    fn cash_out(&mut self) -> bool {
        self.asked = Some(-self.m.chips);
        self.m.busy = true;
        true
    }
    fn change(&mut self, by: i64, world: u32) -> bool {
        if world != self.m.world || self.m.chips + by < 0 || !self.m.ready {
            return false;
        }
        self.m.chips += by;
        self.m.bet -= by.min(0);
        true
    }
    fn close(&mut self) {
        self.closed = true;
    }
    fn log(&mut self, _: &str) {}
}

impl Till {
    fn settle(&mut self) {
        if let Some(n) = self.asked.take() {
            self.m.cash -= n;
            self.m.chips += n;
            self.m.busy = false;
            self.m.ended += 1;
            self.m.result = 1;
        }
    }
}

fn start(chips: i64) -> (App, Till, Instant) {
    let mut app = App::new(Rng::from_seed(5));
    let mut till = Till { m: Money { ready: true, world: 1, cash: 50_000, chips, ..Money::default() }, closed: false, asked: None };
    let now = Instant::now();
    app.opened();
    app.money(till.m, &mut till, now);
    (app, till, now)
}

fn run(app: &mut App, till: &mut Till, now: &mut Instant, ms: u64) {
    for _ in 0..ms / 40 {
        *now += Duration::from_millis(40);
        app.money(till.m, till, *now);
        app.step(*now);
    }
}

#[test]
fn chips_are_bought_played_and_cashed_out() {
    let (mut app, mut till, mut now) = start(0);
    // Slots with no chips leads to the cashier, and back again.
    app.press(A, &mut till, now);
    app.press(A, &mut till, now);
    assert_eq!(app.page, Page::Cashier);
    app.press(DOWN, &mut till, now);
    app.press(A, &mut till, now);
    assert_eq!(till.asked, Some(1000));
    app.press(A, &mut till, now);
    till.settle();
    run(&mut app, &mut till, &mut now, 100);
    assert_eq!((till.m.cash, till.m.chips), (49_000, 1000));
    app.press(B, &mut till, now);
    assert_eq!(app.page, Page::Slots);
    app.press(A, &mut till, now);
    assert!(app.spin.is_some() && till.m.chips >= 900);
    run(&mut app, &mut till, &mut now, 2400);
    assert!(app.spin.is_none() && app.won.is_some() && app.hidden == 0);
    for _ in 0..3 {
        app.press(B, &mut till, now);
    }
    assert!(till.closed);
}

#[test]
fn many_rounds_never_make_or_lose_a_chip_but_by_the_rules() {
    let (mut app, mut till, mut now) = start(10_000_000);
    app.page = Page::Blackjack;
    let mut keys = Rng::from_seed(9);
    for _ in 0..4000 {
        let before = till.m.chips;
        app.press(A, &mut till, now);
        while !app.table.over {
            app.press(A, &mut till, now);
            if app.queue.is_empty() && !app.table.over {
                for _ in 0..keys.below(4) {
                    app.press(RIGHT, &mut till, now);
                }
            }
        }
        run(&mut app, &mut till, &mut now, 40);
        while !app.queue.is_empty() {
            app.press(A, &mut till, now);
        }
        let staked: i64 = app.table.hands.iter().map(|h| h.bet).sum();
        assert_eq!(till.m.chips - before, app.table.back - staked);
        assert_eq!((app.hidden, app.owed, app.money.chips), (0, 0, till.m.chips));
        // The page shows the very cards of the table.
        assert_eq!(app.hands.iter().map(|h| (h.cards.clone(), h.bet)).collect::<Vec<_>>(), app.table.hands.iter().map(|h| (h.cards.clone(), h.bet)).collect::<Vec<_>>());
        assert_eq!(app.dealer, app.table.dealer.iter().map(|&c| Some(c)).collect::<Vec<_>>());
    }
}

#[test]
fn a_hand_left_or_a_save_loaded_is_settled_once() {
    let mut seen = 0;
    for _ in 0..40 {
        let (mut app, mut till, now) = start(1000);
        app.rng = Rng::from_seed(seen * 7 + 1);
        app.page = Page::Blackjack;
        app.press(A, &mut till, now);
        if app.table.over {
            seen += 1;
            continue;
        }
        app.closed(&mut till);
        assert!(app.table.over);
        assert_eq!(till.m.chips, 900 + app.table.back);
        let chips = till.m.chips;
        app.closed(&mut till);
        app.opened();
        assert_eq!(till.m.chips, chips);
        seen += 1;
    }
    let (mut app, mut till, now) = start(1000);
    app.page = Page::Blackjack;
    app.press(A, &mut till, now);
    (till.m.world, till.m.chips) = (2, 300);
    app.money(till.m, &mut till, now);
    app.closed(&mut till);
    assert_eq!((till.m.chips, app.owed), (300, 0));
}

#[test]
fn races_pay_by_the_odds_and_leaving_one_loses_nothing() {
    let (mut app, mut till, mut now) = start(10_000_000);
    app.page = Page::Races;
    let (mut won, mut left) = (0, 0);
    for n in 0..400 {
        let before = till.m.chips;
        app.press(A, &mut till, now);
        let shown = app.money.chips + app.owed - app.hidden;
        // Nothing gives the end away while they run.
        assert_eq!(shown, before - 100);
        if n % 3 == 0 {
            app.closed(&mut till);
            app.opened();
            app.page = Page::Races;
            left += 1;
        } else {
            app.press(A, &mut till, now);
            app.press(DOWN, &mut till, now);
            app.press(A, &mut till, now);
        }
        let got = till.m.chips - before;
        assert!(got == -100 || (100..=2_500).contains(&got), "{got}");
        won += usize::from(got > 0);
        assert_eq!((app.hidden, app.owed, app.money.chips), (0, 0, till.m.chips));
    }
    assert!(won > 40 && left > 100, "{won}");
    // One watched to its end by itself, and heard.
    app.sounds.clear();
    app.press(A, &mut till, now);
    run(&mut app, &mut till, &mut now, track::WHOLE.as_millis() as u64);
    assert!(app.hidden == 0 && app.sounds.iter().filter(|s| **s == Sound::Hoof).count() > 50);
    assert!([Sound::Post, Sound::Off, Sound::Crowd].iter().all(|s| app.sounds.contains(s)));
}

#[test]
fn roulette_pays_by_the_number_and_takes_all_chips_once() {
    let (mut app, mut till, mut now) = start(10_000_000);
    app.page = Page::Roulette;
    let mut won = 0;
    for n in 0..600 {
        let before = till.m.chips;
        // Red, 1st 12 and seventeen, then the wheel.
        for s in [42, 37, 17] {
            app.layout.spots[s] = 100;
        }
        assert_eq!(till.m.chips, before);
        app.turn(&mut till, now);
        assert_eq!(app.money.chips + app.owed - app.hidden, before - 300);
        if n % 3 == 0 {
            app.closed(&mut till);
            app.opened();
            app.page = Page::Roulette;
        } else {
            app.press(A, &mut till, now);
            let (n, win) = app.layout.ended.unwrap();
            assert_eq!(till.m.chips - before, win - 300);
            assert_eq!(win, 100 * (roulette::back(42, n) + roulette::back(37, n) + roulette::back(17, n)));
            app.press(B, &mut till, now);
        }
        won += usize::from(till.m.chips > before);
        assert_eq!((app.hidden, app.owed, app.money.chips), (0, 0, till.m.chips));
    }
    assert!((100..400).contains(&won), "{won}");
    // One watched and heard to its end; no more than the room's most on a spot.
    app.sounds.clear();
    for _ in 0..200 {
        app.press(A, &mut till, now);
    }
    assert_eq!(app.layout.spots[42], 10_000);
    app.turn(&mut till, now);
    run(&mut app, &mut till, &mut now, 7_000);
    assert!(app.layout.ended.is_some() && app.hidden == 0);
    assert!(app.sounds.contains(&Sound::Stop) && app.sounds.iter().filter(|s| **s == Sound::Tick).count() > 20);
}

#[test]
fn a_sport_takes_one_bet_a_day_and_pays_by_the_odds() {
    let (mut app, mut till, mut now) = start(10_000_000);
    let (mut won, mut paid, mut staked) = (0, 0, 0);
    for day in 1..=400 {
        till.m.day = day;
        app.money(till.m, &mut till, now);
        app.page = Page::Sports;
        for sport in 0..4 {
            while app.book.cursor() != sport * 2 + (day as usize + sport) % 2 {
                app.press(DOWN, &mut till, now);
            }
            let (before, hidden) = (till.m.chips, app.hidden);
            app.press(A, &mut till, now);
            staked += 100;
            assert_eq!(app.money.chips + app.owed - app.hidden, before - hidden - 100, "nothing gives the end away");
            if day % 3 > 0 {
                app.press(A, &mut till, now);
                assert_eq!(app.hidden, 0);
            }
            paid += till.m.chips - before + 100;
            won += usize::from(till.m.chips > before);
        }
        if day % 3 == 0 {
            run(&mut app, &mut till, &mut now, 15_000);
        }
        assert_eq!((app.hidden, app.owed, app.money.chips), (0, 0, till.m.chips));
        // No second bet that day.
        let before = till.m.chips;
        app.press(A, &mut till, now);
        assert_eq!(till.m.chips, before);
        app.press(B, &mut till, now);
    }
    assert!((600..1000).contains(&won), "{won}");
    assert!((0.82..1.06).contains(&(paid as f64 / staked as f64)), "{paid} of {staked}");
    // Left in the middle of a game: shown, and nothing lost.
    till.m.day = 900;
    app.money(till.m, &mut till, now);
    app.page = Page::Sports;
    app.press(A, &mut till, now);
    app.closed(&mut till);
    app.opened();
    assert_eq!((app.hidden, app.money.chips), (0, till.m.chips));
}

#[test]
fn a_win_waits_for_the_house() {
    let (mut app, mut till, now) = start(0);
    till.m.ready = false;
    app.win(500, &mut till);
    assert_eq!((app.owed, till.m.chips), (500, 0));
    till.m.ready = true;
    app.money(till.m, &mut till, now);
    app.money(till.m, &mut till, now);
    assert_eq!((app.owed, till.m.chips), (0, 500));
}

#[test]
fn the_high_roller_room_opens_by_what_was_bet() {
    let (mut app, mut till, mut now) = start(5_000_000);
    app.at = 6;
    app.press(A, &mut till, now);
    assert_eq!((app.room, app.bet_now()), (0, 100));
    app.page = Page::Slots;
    app.bet = 6;
    for spins in 1..=25 {
        app.sounds.clear();
        app.press(A, &mut till, now);
        app.press(A, &mut till, now);
        app.money(till.m, &mut till, now);
        assert_eq!(app.sounds.contains(&Sound::Unlock), spins == 25);
    }
    (app.page, app.at) = (Page::Lobby, 6);
    app.press(A, &mut till, now);
    assert_eq!((app.room, app.bet_now()), (1, 10_000));
    app.press(A, &mut till, now);
    for _ in 0..9 {
        app.press(RIGHT, &mut till, now);
    }
    assert_eq!(app.bet_now(), 100_000);
    app.press(A, &mut till, now);
    assert_eq!(till.m.bet, 350_000);
    app.stop_reels();
    // A save from before it was earned: out of the room.
    (till.m.world, till.m.bet) = (9, 400);
    app.money(till.m, &mut till, now);
    assert_eq!((app.room, app.bet_now()), (0, 100));
    now += Duration::from_secs(1);
    app.step(now);
}

#[test]
fn large_pays_are_short_and_exact() {
    assert_eq!([100_000_000, 2_500_000, 300_000, 5_000, 1_000_000].map(short), ["$100M", "$2.5M", "$300K", "$5K", "$1M"]);
    for bet in BETS.concat().into_iter().filter(|b| *b >= 5_000) {
        for p in slots::PAYS.iter().flat_map(|p| p.1) {
            let n = p * bet;
            assert_eq!(n % if n >= 1_000_000 { 100_000 } else { 100 }, 0);
        }
    }
}

#[test]
fn a_spin_is_heard_and_can_be_silenced() {
    let (mut app, mut till, mut now) = start(1000);
    app.page = Page::Slots;
    app.press(A, &mut till, now);
    assert_eq!(app.sounds, [Sound::Chips]);
    run(&mut app, &mut till, &mut now, 2400);
    assert_eq!(app.sounds.iter().filter(|s| **s == Sound::Stop).count(), 5);
    assert!(app.sounds.iter().filter(|s| **s == Sound::Tick).count() > 8);
    app.sounds.clear();
    (app.page, app.at) = (Page::Lobby, 7);
    app.press(A, &mut till, now);
    app.press(UP, &mut till, now);
    assert!(!app.sound_on && app.sounds.is_empty());
}

/// `CASINO_PICTURES=<folder>`: each page as a file, to look at.
#[test]
fn every_page_draws() {
    let to = std::env::var_os("CASINO_PICTURES").map(std::path::PathBuf::from);
    let mut c = Canvas::new();
    let mut save = |app: &App, name: &str, now: Instant| {
        app.draw(&mut c, now);
        let p = c.picture();
        assert_eq!(p.len(), WIDTH * HEIGHT);
        if let Some(to) = &to {
            let mut out = format!("P6 {WIDTH} {HEIGHT} 255\n").into_bytes();
            out.extend(p.iter().flat_map(|p| [p[0], p[1], p[2]]));
            std::fs::write(to.join(format!("{name}.ppm")), out).unwrap();
        }
    };
    let (mut app, mut till, mut now) = start(12_500);
    save(&app, "1-lobby", now);
    app.page = Page::Cashier;
    app.say("Your chips are ready. Good luck!", now);
    save(&app, "2-cashier", now);
    app.said = None;
    app.page = Page::Slots;
    save(&app, "3-slots", now);
    app.press(A, &mut till, now);
    save(&app, "4-spinning", now + Duration::from_millis(1100));
    app.stop_reels();
    // Flamingo, seven, seven, seven: a line of four, and more.
    app.stops = [0, 18, 25, 18, 4];
    app.won = Some(slots::total(app.stops) * 100);
    app.shown_at = now;
    save(&app, "5-won", now + Duration::from_millis(170));
    app.pays_up = true;
    save(&app, "5b-pays", now);
    app.pays_up = false;
    app.page = Page::Roulette;
    app.layout.clear();
    for (s, on) in [(17, 100), (37, 100), (42, 500), (0, 5_000), (30, 10_000)] {
        app.layout.spots[s] = on;
    }
    save(&app, "5c-roulette", now);
    app.layout.clear();
    (app.layout.spots[17], app.layout.spots[43]) = (100, 500);
    (till.m.chips, app.money.chips) = (12_500, 12_500);
    app.turn(&mut till, now);
    for (name, ms) in [("5d-ball", 1500), ("5e-drop", 4600)] {
        save(&app, name, now + Duration::from_millis(ms));
    }
    app.end_turn();
    app.layout.ended = Some((17, 4_600));
    save(&app, "5f-landed", now);
    app.bet = 3;
    app.page = Page::Sports;
    app.money.day = 12;
    app.press(DOWN, &mut till, now);
    app.press(DOWN, &mut till, now);
    app.press(A, &mut till, now);
    app.press(DOWN, &mut till, now);
    app.press(DOWN, &mut till, now);
    app.press(A, &mut till, now);
    app.press(A, &mut till, now);
    app.press(DOWN, &mut till, now);
    app.press(DOWN, &mut till, now);
    save(&app, "5g-sports", now + Duration::from_millis(7000));
    app.end_games();
    app.bet = 2;
    app.page = Page::Blackjack;
    save(&app, "6-bet", now);
    app.clear_table();
    app.settled = false;
    app.table.over = false;
    app.table.hands = vec![];
    app.table.deal(100, &mut Rng::from_seed(2));
    let cards = |all: &[Card]| Shown { cards: all.to_vec(), bet: 100 };
    app.hands = vec![cards(&[7, 20])];
    app.dealer = vec![Some(35), None];
    app.table.hands[0].cards = vec![7, 20];
    app.table.over = false;
    app.choice = 1;
    save(&app, "7-playing", now);
    app.hands = vec![cards(&[7, 9]), cards(&[20, 2, 30]), cards(&[33, 11])];
    app.playing = 1;
    save(&app, "8-split", now);
    app.table = Table::new();
    app.clear_table();
    for _ in 0..12 {
        app.press(A, &mut till, now);
        while !app.table.over {
            app.press(A, &mut till, now);
        }
        while !app.queue.is_empty() {
            app.show_next();
        }
    }
    save(&app, "9-over", now);
    now += Duration::from_secs(1);
    app.step(now);
    app.said = None;
    app.money.bet = 142_500;
    (app.page, app.at) = (Page::Lobby, 6);
    save(&app, "a-lobby-locked", now);
    app.money.bet = 300_000;
    app.enter(1);
    app.at = 0;
    save(&app, "b-lobby-vip", now);
    app.page = Page::Slots;
    app.bet = 3;
    save(&app, "c-slots-vip", now);
    app.table = Table::new();
    app.clear_table();
    app.table.deal(50_000, &mut Rng::from_seed(2));
    app.queue.append(&mut app.table.events);
    while !app.queue.is_empty() {
        app.show_next();
    }
    app.page = Page::Blackjack;
    save(&app, "d-blackjack-vip", now);
    app.enter(0);
    (app.page, app.at) = (Page::Lobby, 3);
    save(&app, "e-lobby-races", now);
    app.page = Page::Races;
    app.press(DOWN, &mut till, now);
    save(&app, "f-field", now);
    app.press(A, &mut till, now);
    for (name, ms) in [("g-post", 200), ("h-off", 2100), ("i-race", 7000), ("j-stretch", 12_700), ("k-line", 13_700)] {
        save(&app, name, now + Duration::from_millis(ms));
    }
    app.press(A, &mut till, now);
    save(&app, "l-result", now);
}
