//! What the phone's Settings app offers (the owner, 2026-12-31: "add settings
//! on vc network which can edit police and other things in the mod", "details
//! in information wise"): the numbers of pandamart.ini a player would want at
//! hand, with what each does in plain words. The hundreds of single prices
//! stay in the file. shopconfig.rs keeps the numbers and writes the file.

use crate::shopconfig::{self as cfg, K, TABLE};
use larp_gpu::phonescreen::AppIcon;
use larp_hle::settings::shop::tunelist::{self, Kind, Setting, Words};

struct Row {
    k: K,
    name: &'static str,
    about: &'static str,
    tip: &'static str,
    words: Words,
    zero: &'static str,
    step: i64,
    /// The app's own most: the file may go further.
    most: i64,
    later: bool,
}

const SW: Words = Words::Switch;
const PC: Words = Words::Percent;
const USD: Words = Words::Dollars;
const MORE: Words = Words::More;
const SECONDS: Words = Words::Count("{0} second", "{0} seconds");
const MINUTES: Words = Words::Count("{0} minute", "{0} minutes");
const GAME_MINUTES: Words = Words::Count("{0} minute", "{0} minutes");
const GAME_HOURS: Words = Words::Count("{0} hour", "{0} hours");
const GAME_DAYS: Words = Words::Count("{0} day", "{0} days");
const STARS: Words = Words::Count("{0} star", "{0} stars");

const fn on(k: K, name: &'static str, about: &'static str, tip: &'static str) -> Row {
    Row { k, name, about, tip, words: SW, zero: "", step: 1, most: 1, later: false }
}

#[allow(clippy::too_many_arguments)]
const fn num(k: K, name: &'static str, words: Words, zero: &'static str, step: i64, most: i64, about: &'static str, tip: &'static str) -> Row {
    Row { k, name, about, tip, words, zero, step, most, later: false }
}

/// Counts only once the game is started again.
const fn later(r: Row) -> Row {
    Row { later: true, ..r }
}

const HOME: &str = "Turns this home on or off. A home that is off isn't for sale and has no door, map icon or furniture.";
const HOME_TIP: &str = "What you own is remembered. Turn the home on again and it is still yours.";

const KINDS: &[(AppIcon, &str, &str, &[Row])] = &[
    (AppIcon::Garage, "Driving", "How cars steer", &[
        num(K::CALM_STEERING, "Calm steering", PC, "Off", 5, 100, "Makes car steering softer around the middle of the stick and slower to turn at speed. Higher is calmer.", "Only for cars with a controller. Bikes, boats and planes stay as they are."),
    ]),
    (AppIcon::Ranks, "Respect", "Your rank, on or off", &[
        on(K::RESPECT_ON, "Respect and ranks", "You earn respect and climb from Prospect to Kingpin. Buyers pay more and want more.", "Off: no ranks and no bar, and everybody treats you the same."),
        on(K::RESPECT_ON_SCREEN, "Respect bar on screen", "Shows your respect and your rank under the game's own bars at the top left, whenever those show.", ""),
    ]),
    (AppIcon::Bank, "Bank", "Your bank money on the screen", &[
        on(K::BANK_ON_SCREEN, "Bank money on screen", "Shows your Bank of Hialeah money under the game's own BuckMe and wallet money, whenever those two show.", ""),
    ]),
    (AppIcon::Homes, "Homes", "Rent, sleep and which homes are there", &[
        num(K::RENT_Y_HOTEL, "Y Hotel rent", USD, "Free", 250, 20_000, "What the Y Hotel suite costs for each in-game day.", ""),
        on(K::PEGASSI_FREE_RENT, "Free Pegassi rent", "Rent the Pegassi Penthouse for nothing: no deposit and no rent.", "Made for testing. Buying the penthouse still costs its full price."),
        num(K::SLEEP_HOURS, "Sleep time", GAME_HOURS, "", 1, 23, "How many in-game hours ahead the wake-up time starts when you go to bed.", "You can still change the time at the bed."),
        num(K::MEAL_MINUTES, "Meal time", GAME_MINUTES, "None", 5, 240, "How much in-game time passes when you eat from the fridge, have a meal from your staff or drink at a bar.", ""),
        num(K::SHOWER_MINUTES, "Shower time", GAME_MINUTES, "None", 5, 240, "How much in-game time passes when you take a shower.", ""),
        num(K::WORKOUT_MINUTES, "Workout time", GAME_MINUTES, "None", 5, 240, "How much in-game time passes when you work out.", ""),
        num(K::STAMINA_GAIN, "Workout stamina", Words::Count("+{0} point", "+{0} points"), "", 1, 20, "How much stamina the first workout of each in-game day adds, out of 100.", "The gain stays for good."),
        later(on(K::DOOR_PROMPTS, "Door prompts", "Hold Y to go in and out of homes, even where there is a real door to walk through.", "Off: you just open the door and walk in.")),
        later(on(K::SWITCH_WANING_SANDS_HOUSE, "Waning Sands House", HOME, HOME_TIP)),
        later(on(K::SWITCH_LEONIDA_KEYS_TRAILER, "Leonida Keys Trailer", HOME, HOME_TIP)),
        later(on(K::SWITCH_BAYSIDE_APARTMENT, "Bayside Apartment", HOME, HOME_TIP)),
        later(on(K::SWITCH_PEGASSI_PENTHOUSE, "Pegassi Penthouse", HOME, HOME_TIP)),
        later(on(K::SWITCH_Y_HOTEL, "Y Hotel suite", HOME, HOME_TIP)),
    ]),
    (AppIcon::Underworld, "Drug labs", "Sales, raids, heat and lab accidents", &[
        on(K::UNDERWORLD_GATE, "Business needed first", "You must own a normal business before you can buy into the Underworld.", "Off: buy an operation as soon as you have the money."),
        num(K::AT_SITE_PERCENT, "Pay for selling on site", PC, "Nothing", 5, 100, "What you get when you sell right at the operation, as a part of a buyer's full price.", "Driving to a buyer always pays the full price."),
        num(K::BONUS_PER_KM_PERCENT, "Distance bonus", Words::With("+{0}% per km"), "Off", 1, 50, "How much more a buyer pays for every kilometer between them and your operation.", ""),
        num(K::BONUS_MOST_PERCENT, "Most distance bonus", MORE, "Off", 10, 200, "The most the distance bonus can add to a sale.", ""),
        num(K::HEAT_PERCENT, "Police at a sale", PC, "Never", 5, 100, "The chance that selling to a buyer brings the police.", "Security at the operation cuts it in half."),
        num(K::HEAT_STARS, "Stars at a sale", STARS, "", 1, 5, "How many stars you get when a sale brings the police.", ""),
        num(K::RAID_AFTER_HOURS, "Raid when full", GAME_HOURS, "", 6, 240, "How many in-game hours an operation can sit with full stock before it gets raided.", "Security stops these raids. So does selling in time."),
        num(K::RAID_PERCENT, "Stock lost in a raid", PC, "None", 5, 100, "How much of the stock a raid takes.", ""),
        num(K::COOK_CUT, "Your cook's cut", PC, "Nothing", 5, 90, "What a cook you hired takes of every sale of what they made. What you cook yourself is all yours.", "You hire and fire them in Silk Alley, on a lab's page."),
        num(K::COOK_MINUTES, "Cook's time for a batch", MINUTES, "", 1, 60, "How long a cook you hired needs for one batch: 28g of crack, 40g of meth or 5 sheets of acid.", "They stop when the supplies are gone or the lab is full."),
        on(K::LAB_RAIDS, "Acid lab trouble", "Now and then the police raid the acid lab, or thieves try to rob it.", ""),
        num(K::LAB_RAID_EVERY, "Time between trouble", MINUTES, "", 5, 240, "About how often the acid lab gets trouble, in real minutes. It only counts while there is enough acid in the lab.", ""),
        num(K::LAB_RAID_LEAST, "Acid that draws trouble", Words::Count("{0} sheet", "{0} sheets"), "", 1, 100, "Nobody comes for the lab while it holds less acid than this.", "Sell often to stay under it."),
        num(K::LAB_RAID_SECURITY, "Trouble with security", PC, "", 5, 100, "How often trouble still comes when the lab has security. 50% is half as often, and 100% means security doesn't help.", ""),
        num(K::LAB_RAID_STARS, "Stars at a lab raid", STARS, "", 1, 5, "How many stars you get when the police find you at the lab.", ""),
        num(K::LAB_SHUT_HOURS, "Lab shut after a raid", GAME_HOURS, "Stays open", 6, 240, "How many in-game hours the acid lab stays closed after a police raid.", ""),
        num(K::STOVE_BLAST, "Meth stove explosion", PC, "Never", 1, 100, "The chance that the stove at the Cottonmouth lab blows up while you cook.", "It beeps first. Run when you hear it."),
    ]),
    (AppIcon::Messages, "Brian's jobs", "Pay, police and rivals at sea", &[
        num(K::PETE_PAY, "Pay for a normal run", USD, "Nothing", 2_500, 250_000, "About what a full run pays. Each run differs, from a quarter less to a third more.", "Set it before you take the job."),
        num(K::PETE_BIG_PAY, "Pay for a cocaine run", USD, "Nothing", 5_000, 500_000, "About what a cocaine run pays. Brian offers these after 5 normal runs.", "Set it before you take the job."),
        on(K::RAID_TEST_COAST, "Test Coast Guard job", "For testing. While this is on, ask Brian for a big job and he always has the Coast Guard job.", "Turn it off for the normal two days between jobs."),
        on(K::RAID_TEST_BASE, "Test Mile Zero job", "For testing. While this is on, ask Brian for a big job and he always has the Mile Zero job.", "Turn the Coast Guard test off first."),
        on(K::RAID_TEST_STATION, "Test police station job", "For testing. While this is on, ask Brian for a big job and he always has the Hamlet police station job.", "It goes before the other two tests."),
        on(K::BIG_JOBS_AT_SOLDIER, "Big jobs need Soldier", "Brian tells you about his big jobs once your rank is Soldier. They stay open after that.", "Off: he has them from the start."),
        num(K::RAID_COAST_PAY, "Pay, Coast Guard job", USD, "Nothing", 50_000, 10_000_000, "What the two bags of seized drugs from the Coast Guard station pay.", "Set it before you take the job."),
        num(K::RAID_BASE_PAY, "Pay, air base job", USD, "Nothing", 50_000, 10_000_000, "What the two bags of marked bills from Mile Zero pay.", "Set it before you take the job."),
        num(K::RAID_STATION_PAY, "Pay, police station job", USD, "Nothing", 50_000, 10_000_000, "What the bag of seized drugs from the Hamlet police station pays.", "He has this job only once."),
        num(K::PETE_COPS, "Police, normal run", PC, "Never", 5, 100, "The chance that each bale you pick up brings the police with 3 stars. It happens once per run at most.", ""),
        num(K::PETE_BIG_COPS, "Police, cocaine run", PC, "Never", 5, 100, "The same on a cocaine run, but with 4 stars.", ""),
        num(K::PETE_GANG, "Rivals, normal run", PC, "Never", 10, 100, "The chance that Kingfisher airboats come after you on a run.", ""),
        num(K::PETE_BIG_GANG, "Rivals, cocaine run", PC, "Never", 10, 100, "The same on a cocaine run. More of them come.", ""),
    ]),
    (AppIcon::Messages, "IAA Agent", "The job after Brian's big three", &[
        on(K::STRANGER_TEST, "Test IAA Agent", "For testing. While this is on, the IAA Agent texts you right away, without Brian's three big jobs or days between runs.", "Turn it off for the normal wait."),
        num(K::STRANGER_FIRST_PAY, "Pay, first run", USD, "Nothing", 500_000, 100_000_000, "What you get the first time you get away.", "The bonus comes on top."),
        num(K::STRANGER_PAY, "Most pay, later runs", USD, "Nothing", 100_000, 100_000_000, "Later runs pay by the score, up to this much.", "Set it low, or everything else in the game becomes cheap."),
        num(K::STRANGER_COP, "Bonus, cops and soldiers", USD, "Nothing", 5_000, 1_000_000, "For each one you take down during the first run.", "The whole bonus stops at $2,500,000."),
        num(K::STRANGER_SCORE_COP, "Score, cops and soldiers", USD, "Nothing", 1_000, 1_000_000, "For each one in a later run where the police count.", "One after another quickly, and each counts up to 5 times."),
        num(K::STRANGER_OTHER, "Bonus, civilians", USD, "Nothing", 500, 1_000_000, "For anyone else, in the first run and in the later ones where they count.", ""),
        num(K::STRANGER_MINUTES, "Time to get 5 stars", MINUTES, "", 1, 60, "Real minutes to get to 5 stars. Your score is final there, then lose the cops.", ""),
        num(K::STRANGER_DAYS, "Days between runs", Words::Count("{0} day", "{0} days"), "None", 1, 60, "How many in-game days go by after a paid run.", ""),
    ]),
    (AppIcon::Lawyer, "Law firm", "What a clean slate costs", &[
        num(K::CLEAR_FIRST_STAR, "Clear one star", USD, "Free", 500, 100_000, "What Grifter & Grifts asks to clear your wanted level when you have one star.", ""),
        num(K::CLEAR_STEP_PERCENT, "Price of each extra star", PC, "", 25, 500, "What every further star costs, against the star before it. 200% doubles the price each time and 100% keeps it the same.", ""),
        num(K::CLEAR_GRACE_SECONDS, "Time to get away", SECONDS, "None", 5, 300, "After a clear, the police leave you alone for this long.", ""),
        num(K::LOOK_PRICE, "Look away price", USD, "Free", 2_500, 500_000, "What it costs to make the police look away.", ""),
        num(K::LOOK_MINUTES, "Look away time", MINUTES, "", 1, 60, "How long the police look away when you pay for it, in real minutes.", ""),
    ]),
    (AppIcon::Weather, "Hurricanes", "Flood height and HAARP", &[
        num(K::FLOOD, "Flood height", Words::Count("{0} foot", "{0} feet"), "No flood", 1, 20, "How high the sea rises in a hurricane, at least. It can go up to 20 feet to reach low streets near you.", ""),
        num(K::HAARP, "HAARP price", USD, "Free", 50_000, 10_000_000, "What HAARP costs. It lets you choose the weather in the Weather app.", "Paid from the Bank of Hialeah. Once bought, it stays yours."),
    ]),
    (AppIcon::Drinks, "Drinking", "Getting drunk and sobering up", &[
        on(K::DRUNK_REAL, "Sober up in real time", "Jason sobers up as slowly as a real person, up to 13 in-game hours.", "Eating or sleeping helps. Off: it wears off like in the plain game."),
        num(K::DRUNK_FALLS, "Falling over", PC, "Never", 25, 300, "How often Jason falls when he is drunk. 100% is normal and 200% is twice as often.", ""),
        num(K::DRUNK_TALKS, "Drunk talk", PC, "Never", 25, 300, "How often Jason says something when he is drunk. 100% is normal and 200% is twice as often.", ""),
        on(K::DRUNK_URGES, "Piss and puke", "A drunk Jason can take a piss, and he throws up now and then when he is very drunk.", ""),
    ]),
    (AppIcon::Business, "Money", "Businesses, prices and BuckMe", &[
        num(K::TAKINGS_WAIT_DAYS, "Takings wait for you", GAME_DAYS, "", 1, 30, "How many in-game days of money a business keeps for you to collect. After that it stops adding up.", "Higher means easier money."),
        num(K::TAKINGS_RISE_PERCENT, "Business upgrades", MORE, "Nothing", 5, 100, "How much each of the two upgrades raises what a business makes.", ""),
        num(K::DOCK_FEE, "Boat handling fee", USD, "Free", 50, 5_000, "What it costs each time one of your boats is put in the water.", ""),
        later(on(K::BUCKME_NO_LIMIT, "No BuckMe limit", "Your BuckMe account can hold up to $1,000,000,000.", "Careful: turn it off and the game cuts BuckMe back to its own limit. The rest of the money is gone.")),
        later(on(K::REAL_LIFE_PRICES, "Real life car prices", "Vehicles cost about what the real ones they are based on cost.", "Off: the game's own prices.")),
        later(on(K::SURPLUS_AUCTIONS, "Military auctions", "Military and state vehicles are sold at auction, and what is on offer changes every in-game day.", "Off: all of them are for sale at fixed prices.")),
    ]),
];

fn kinds() -> Vec<Kind> {
    let setting = |r: &Row| {
        let t = &TABLE[r.k as usize];
        let value = cfg::int(r.k);
        // (More than the app's most may stand in the file: it stays in reach.)
        Setting { id: r.k as usize, name: r.name, about: r.about, tip: r.tip, words: r.words, zero: r.zero, step: r.step, least: t.min as i64, most: r.most.max(value), own: t.default as i64, value, later: r.later }
    };
    KINDS.iter().map(|&(icon, name, about, rows)| Kind { icon, name, about, settings: rows.iter().map(setting).collect() }).collect()
}

pub(crate) fn install() {
    tunelist::offer(kinds(), |id, v| {
        let later = KINDS.iter().flat_map(|k| k.3).any(|r| r.k as usize == id && r.later);
        cfg::change(id, v as f64, !later);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_setting_fits_its_number_and_its_page() {
        let mut seen = std::collections::BTreeSet::new();
        for (_, kind, about, rows) in KINDS {
            assert!(kind.len() <= 14 && about.len() <= 44, "{kind}");
            for r in *rows {
                let t = &TABLE[r.k as usize];
                assert!(seen.insert(r.k as usize), "{} is there twice", r.name);
                assert_eq!((t.id, t.decimals), (r.k, 0), "{}", r.name);
                assert!(r.name.len() <= 24 && r.about.len() <= 170 && r.tip.len() <= 110 && !r.about.is_empty(), "{}: {} {}", r.name, r.about.len(), r.tip.len());
                assert!(r.most <= t.max as i64 && r.most > t.min as i64 && t.default as i64 <= r.most && r.step > 0, "{}", r.name);
                assert_eq!(r.words == SW, (t.min, t.max) == (0.0, 1.0), "{}", r.name);
                // What it is out of the box can be come back to by its steps.
                assert!(t.default as i64 % r.step == 0, "{}", r.name);
                // 0 is told in words, but where it can't be.
                assert_eq!(r.zero.is_empty(), t.min > 0.0 || r.words == SW, "{}", r.name);
            }
        }
    }

    /// `TUNES_OUT=<folder>`: every page as he sees it.
    #[test]
    #[ignore = "makes pictures"]
    fn pictures_of_the_pages() {
        let Some(dir) = std::env::var_os("TUNES_OUT").map(std::path::PathBuf::from) else { return };
        tunelist::offer(kinds(), |_, _| {});
        for (k, kind) in KINDS.iter().enumerate() {
            for at in 0..=kind.3.len() {
                let px = larp_gpu::phonescreen::draw(&larp_hle::settings::phoneapp::look(k, at), 512, 1024);
                std::fs::write(dir.join(format!("p{k}-{at:02}.rgba")), &px[..].as_flattened()).unwrap();
            }
        }
    }
}
