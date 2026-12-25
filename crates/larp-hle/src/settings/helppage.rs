//! The Help app: how each app works, in a few short steps (the owner's word,
//! 2026-12-23: simple text). What it says is what the code does: change a
//! line here with the thing it is about.

use super::{App, AppIcon, BACK, CONFIRM, DOWN, LEFT, NEXT_PAGE, PREV_PAGE, Page, RIGHT, UP, moved, tr};
use larp_gpu::phonescreen::{Help, Lesson, Topic};

#[derive(Default)]
pub(super) struct Browser {
    pub(super) open: bool,
    at: usize,
    /// A topic is open, on this page of it.
    page: Option<usize>,
}

/// Name (empty: the topic's), the steps, good to know.
type Part = (&'static str, &'static [&'static str], &'static str);

const TOPICS: [(AppIcon, &str, &str, &[Part]); 11] = [
    (AppIcon::Help, "Start here", "The basics", &[("", &[
        "You pay for things here from your bank, the Bank of Hialeah.",
        "Open Bank and use Deposit to put money in it.",
        "Buy a business first. It pays you every day.",
        "Buy a home to sleep and save your game.",
    ], "Hold Y means Y on a controller. On a keyboard it's F, unless you changed your keys.")]),
    (AppIcon::Shillow, "Shillow", "Property to make money with", &[("", &[
        "Buy a home or some land.",
        "Homes pay you rent. Land doesn't.",
        "Prices go up and down all the time.",
        "Sell when it's worth more than you paid.",
    ], "You can't go inside these. Selling costs 5%.")]),
    (AppIcon::Market, "Market", "Cars, bikes, boats and planes", &[
        ("Buy a vehicle", &[
            "Get a garage first. They're in Homes & Storage.",
            "Pick a vehicle and buy it.",
            "It parks in one of your garages.",
            "Pick it up there, or call it from the Garage app.",
        ], "Boats don't need a garage. Planes and helicopters need Southpoint Airfield."),
        ("Auctions", &[
            "Military vehicles are in Surplus State Vehicle Auctions.",
            "Half of them are up each day.",
            "Press Bid and outbid the others, or press Buy now.",
            "It parks in your garage like any other vehicle.",
        ], "The APC and Ridgway are too big to park. Call them from Garage. Our driver charges more."),
        ("Sell a vehicle", &[
            "Open Market and pick Sell a vehicle.",
            "Choose one that's parked in your garage.",
            "Press Sell it. It's gone for good.",
        ], "You get half the price back if you bought it here. Empty the trunk first."),
    ]),
    (AppIcon::Garage, "Garage", "Everything you own, in one place", &[
        ("Cars, bikes and trucks", &[
            "Open Garage, pick a category, then a vehicle.",
            "Press Call it. Scooter Bros opens with it picked.",
            "Press Request there and a driver brings it to you.",
        ], "Buying a vehicle takes a free garage spot. The top of the page shows how many you have."),
        ("Boats", &[
            "Go near the water.",
            "Open Garage, then Boats, and pick yours.",
            "Press Call it here and follow the mark on your map.",
        ], "It costs a fee each time. You can also move it or send it to storage."),
        ("Planes and helicopters", &[
            "Go to Southpoint Airfield on foot.",
            "Open Garage, then Aircraft, and pick yours.",
            "Press Put it on the runway.",
        ], "Buy Southpoint Airfield first. It's sold with the garages in Homes & Storage."),
    ]),
    (AppIcon::Homes, "Homes & Storage", "Places to live, and garages", &[("", &[
        "Buy a home. It shows on your map.",
        "Hold Y at the door to go in.",
        "Hold Y at your bed to sleep and save.",
        "Make it your main home to keep a cash stash there.",
    ], "Most homes don't come with a garage. Garages and Southpoint Airfield are sold here too.")]),
    (AppIcon::Business, "Businesses", "Money every day", &[("", &[
        "Open ZitBuySell and buy a business.",
        "It pays into your bank every game day.",
        "Open My Business in there to see what you own.",
        "Buy upgrades there to earn more.",
    ], "A game day is almost 3 real hours. You don't have to go collect anything.")]),
    (AppIcon::Underworld, "Underworld", "Drugs, Silk Alley and the law firm", &[
        ("Drug businesses", &[
            "Own a normal business first.",
            "Buy a drug business.",
            "Press Fill supplies.",
            "It makes drugs until the supplies run out.",
        ], "Don't leave it full for a whole game day or you get raided. Security stops raids."),
        ("Meth lab", &[
            "Buy the lab and fill its supplies.",
            "Hold Y at the stove to cook.",
            "When it's done, hold Y to take a Stash Bag.",
            "Pick up the crystal in front of the stove.",
        ], "The smoke can bring cops. Turn off the stove in time and you keep half."),
        ("Acid lab", &[
            "Buy the lab or rent it from Brian. Fill its supplies.",
            "Go in the Moonstone Boutique in Key Lento.",
            "Hold Y at the lab door to enter the code.",
            "The bags drop on the floor as they're made. Pick them up.",
        ], "No Stash Bag? Hold Y at the flask to take one. A full load takes about 14 minutes."),
        ("Trouble at the acid lab", &[
            "Cal texts you when somebody is coming.",
            "Cops: get your acid out and leave before the time is up.",
            "Thieves: get there in time and take them out.",
            "Too late and it's all gone.",
        ], "3 stars if the cops find you there. A raid shuts it for a day. Security makes it rarer."),
        ("Selling", &[
            "Put on your Stash Bag with the goods in it.",
            "Drive to the garage in Key Lento. It's on your map.",
            "Hold Y at the door to sell everything in the bag.",
            "The money goes to your bank.",
        ], "It buys jewelry and marked bills too. Selling drugs can get you a star."),
        ("Silk Alley: stock up", &[
            "Open Messages and text Juan Gomez.",
            "Pick a drug, then pick a size.",
            "It goes straight to your stash.",
            "Open Silk Alley in Underworld and turn on what you want to sell.",
        ], "You pay from your bank. Bigger orders cost less per gram."),
        ("Silk Alley: make a deal", &[
            "Wait for a message, then open Orders.",
            "Pick On my way. The buyer is on your map.",
            "Get out of the car and hold Y next to them.",
            "The money goes to your bank.",
        ], "Some buyers are cops. Some will rob you. Read the message before you go."),
        ("The law firm", &[
            "Open Grifter & Grifts.",
            "Clear wanted level takes your stars away.",
            "Police look away means no stars for 5 minutes.",
        ], "More stars cost more. Get Police look away before you have stars. Not during missions."),
    ]),
    (AppIcon::Messages, "Messages", "Friends, and jobs for Brian", &[
        ("Friends", &[
            "Open Messages and pick a friend.",
            "Text them to come hang out or back you up.",
            "They come to you and fight with you.",
            "Text them to wait or go home.",
        ], "Friends are free. You can text Mandy, Cal, Dunk, Vicki and DWNPLY."),
        ("Brian", &[
            "Text Brian at night and take the job.",
            "Take a boat to the marks on your map.",
            "Get close to the bales to pick them up.",
            "Bring them to Skeeter and hold Y to sell.",
        ], "Cops or a gang may come after you. After 5 jobs he has bigger ones."),
    ]),
    (AppIcon::Weather, "Weather & Time", "Change the sky, skip some hours", &[("Weather", &[
        "Normal: the game picks the weather.",
        "Dynamic: it changes by itself. Hurricanes too.",
        "Buy HAARP to pick any weather you want.",
    ], "Normal and Dynamic are free. A hurricane floods low streets, so find high ground."),
    ("Wait", &[
        "Open Weather & Time and pick Wait.",
        "Pick the time you want.",
        "Press A and wait.",
    ], "It doesn't save your game. Sleep in your own bed for that.")]),
    (AppIcon::Bank, "Bank", "Your Bank of Hialeah account", &[("", &[
        "What you earn here goes in this bank.",
        "What you buy here comes out of it.",
        "Deposit moves money in from BuckMe.",
        "Move all or Move some sends it to BuckMe.",
    ], "The casino uses your cash, not this bank.")]),
    (AppIcon::Casino, "Casino", "Slots, roulette, blackjack, horses", &[("", &[
        "Go to the Cashier and buy chips with your cash.",
        "Pick a game and bet.",
        "Go back to the Cashier to cash out.",
    ], "The Casino is its own file, casino.dll. No icon means it's not turned on.")]),
];

pub(super) fn open(a: &mut App) {
    a.help = Browser { open: true, ..Browser::default() };
}

impl Browser {
    fn input(&mut self, act: u32) {
        if let Some(on) = self.page {
            let n = TOPICS[self.at].3.len();
            if act & BACK != 0 {
                self.page = None;
            } else if act & (RIGHT | DOWN | NEXT_PAGE | CONFIRM) != 0 {
                self.page = Some((on + 1).min(n - 1));
            } else if act & (LEFT | UP | PREV_PAGE) != 0 {
                self.page = Some(on.saturating_sub(1));
            }
        } else if act & BACK != 0 {
            self.open = false;
        } else if act & CONFIRM != 0 {
            self.page = Some(0);
        } else if act & (UP | DOWN | LEFT | RIGHT | PREV_PAGE | NEXT_PAGE) != 0 {
            self.at = moved(self.at, TOPICS.len(), act);
        }
    }
}

pub(super) fn act(a: &mut App, act: u32) -> bool {
    if !a.help.open {
        return false;
    }
    a.help.input(act);
    true
}

pub(super) fn page(a: &App) -> Page {
    draw(&a.help)
}

fn draw(b: &Browser) -> Page {
    let (icon, name, about, parts) = TOPICS[b.at];
    let open = b.page.map(|p| {
        let (title, steps, tip) = parts[p.min(parts.len() - 1)];
        Lesson {
            icon,
            name: tr(if title.is_empty() { name } else { title }),
            about: tr(if title.is_empty() { about } else { name }),
            steps: steps.iter().map(|s| tr(s)).collect(),
            tip: tr(tip),
            page: (p, parts.len()),
        }
    });
    let first = match &open {
        None => tr("A  Open"),
        Some(l) if l.page.1 > 1 => tr("LB RB  Next page"),
        Some(_) => String::new(),
    };
    Page {
        help: Some(Help { topics: TOPICS.iter().map(|t| Topic { icon: t.0, name: tr(t.1), about: tr(t.2) }).collect(), chosen: b.at, open, hints: [first, tr("B  Back")] }),
        ..Page::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_topic_opens_and_goes_back() {
        let mut b = Browser { open: true, ..Browser::default() };
        for i in 0..TOPICS.len() {
            assert_eq!(b.at, i);
            b.input(CONFIRM);
            for p in 0..TOPICS[i].3.len() {
                assert_eq!(b.page, Some(p));
                b.input(NEXT_PAGE);
            }
            b.input(BACK);
            assert!(b.open && b.page.is_none());
            b.input(DOWN);
        }
        b.input(BACK);
        assert!(!b.open);
        // Short: a few steps, each a line or two.
        for part in TOPICS.iter().flat_map(|t| t.3) {
            assert!((2..=4).contains(&part.1.len()) && part.1.iter().all(|s| s.len() <= 64) && part.2.len() <= 92, "{part:?}");
        }
    }

    /// `LARP_PHONE_PAGE_OUT=<folder>`: every page, as the app makes it.
    #[cfg(target_os = "linux")]
    #[test]
    fn help_pages() {
        let Some(out) = std::env::var_os("LARP_PHONE_PAGE_OUT").map(std::path::PathBuf::from) else { return };
        let show = |name: String, b: &Browser| {
            let px = larp_gpu::phonescreen::draw(&draw(b), 512, 1024);
            let raw: Vec<u8> = px.iter().flatten().copied().collect();
            std::fs::write(out.join(name), raw).unwrap();
        };
        show("help-list.raw".into(), &Browser { open: true, at: 0, page: None });
        show("help-list2.raw".into(), &Browser { open: true, at: TOPICS.len() - 1, page: None });
        for (i, t) in TOPICS.iter().enumerate() {
            for p in 0..t.3.len() {
                show(format!("help-{i:02}-{p}.raw"), &Browser { open: true, at: i, page: Some(p) });
            }
        }
    }
}
