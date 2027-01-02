//! PandaMart's numbers that the player can change (owner, 2026-12-13: "a
//! config file that allows players to edit all the numbers, cost, drug sell
//! price etc"). One table, [`TABLE`], holds each number's key, default,
//! range and text. The parser and the default file are both made from it,
//! so the file and the code cannot differ.
//!
//! The file is `pandamart.ini` beside larp.exe (where the phone's photos are
//! looked for too), or the file `LARP_PANDAMART_INI` names (a test). It is
//! read once, at the first number asked for. No file: every number is the
//! built-in one and nothing is written. `larp pandamart-ini [path]` writes
//! the default file (never over an existing one).
//!
//! Each number is clamped to its range; a line that cannot be read (an
//! unknown key, a value that is not a number) is skipped with one log line
//! and the built-in number is used. Nothing here is saved: the mod's state
//! file keeps ownership and progress only, so a change applies from the next
//! start and never touches a save.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// The file's name, beside larp.exe.
pub(crate) const FILE_NAME: &str = "pandamart.ini";

/// Highest price of anything: one charge is a u32 of dollars plus the $1
/// the title gives back (shopmoney.rs), and a normal save's bank holds about
/// $505,000, so this is far above any purchase that can be paid.
const MONEY: i64 = 1_000_000_000;
/// Highest takings or wage a day: an upgrade multiplies takings in u32.
const DAILY: i64 = 10_000_000;

/// One number the player can change.
pub(crate) struct Tunable {
    pub(crate) id: K,
    /// The section it is listed under in the file (the key alone finds it).
    pub(crate) section: &'static str,
    pub(crate) key: &'static str,
    pub(crate) default: f64,
    pub(crate) min: f64,
    pub(crate) max: f64,
    /// Digits after the point; 0: whole numbers only.
    pub(crate) decimals: u8,
    /// The unit, in the words the file uses.
    pub(crate) unit: &'static str,
    pub(crate) doc: &'static str,
}

macro_rules! tunables {
    ($($id:ident: $sec:literal $key:literal $def:literal [$min:tt, $max:tt] $dec:literal $unit:literal $doc:literal;)*) => {
        /// The numbers, by name (`K::LOOK_PRICE as usize` is its row in TABLE).
        #[allow(non_camel_case_types, clippy::upper_case_acronyms)]
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub(crate) enum K { $($id),* }
        pub(crate) static TABLE: &[Tunable] = &[$(Tunable { id: K::$id, section: $sec, key: $key, default: $def as f64, min: $min as f64, max: $max as f64, decimals: $dec, unit: $unit, doc: $doc }),*];
    };
}

/// The sections in the file's order, with the lines above their keys.
pub(crate) const SECTIONS: &[(&str, &str)] = &[
    ("home_switches", "Which homes PandaMart has. 1 turns a home on, 0 turns it off. Start the game again after a change.\nA home that is off is not sold, has no door, map pin or furniture, and cannot be entered.\nOne you bought is kept in your save, with its upgrades, and comes back when you turn it on."),
    ("vehicles", "Set each model to a price in whole dollars from 0 to 1000000000. Use 0 for free.\nReplace default with a number of your own. default is a price close to real life (real_life_prices = 1), or the game's own (0).\nFor Yakuruna and Dibnah, default uses the price in [yachts]."),
    ("homes", "Homes. The price of each home PandaMart sells."),
    ("garages", "Prices for all garages, Southpoint Airfield and the Vice Dock parking lot."),
    ("yachts", "Yachts, their crew and their deck furniture, and the boat handling fee. Crew and deck prices are the same on both yachts."),
    (
        "fixtures",
        "Things for your homes and garages (Customize). A home's fixture price goes by the home's class:\n\
         budget = Leonida Keys Trailer, Port Gellhorn Motel Room, Motel Suite, Gellhorn Motor Lodge, Little Cuba Upstairs\n\
         mid = Key Lento House, Bayside Apartment, Watson Bay House, RASPUTIN's vacation home, East Grace House, Vice Seven Condo\n\
         upper = Key Lento Beach House, Star Point House\n\
         luxury = Pegassi Penthouse, Vice Seven Sky Loft.\n\
         0 makes it free.",
    ),
    ("respect", "Respect and the ranks, from Prospect to Kingpin."),
    ("screen", "What VC Network shows on the screen."),
    ("driving", "Driving. The steering is only for cars under a controller: nothing in it touches boats, planes, bikes or the keyboard."),
    ("staff", "House staff. The fee is taken once; there is no wage. 0 makes it free."),
    ("home_life", "Sleeping, eating, the shower and working out."),
    ("businesses", "Businesses: the price, the takings each in-game day before upgrades, and how long takings wait."),
    ("business_upgrades", "The three upgrades on each business's Upgrades page, and what they do."),
    ("operations", "The operations of the drug empire. One supply makes one unit of product."),
    ("operation_upgrades", "The three upgrades on each operation's Upgrades page, and what they do."),
    ("empire", "Sales, raids, the police and the equipment, staff and security of the operations."),
    ("bribes", "Grifter & Grifts Law Firm under Underworld (bribes): Clear wanted level and Police look away."),
    ("testing", "For trying things out. Leave it at 0 to play normally."),

];

tunables! {
    TEST_MONEY: "testing" "test_money" 0 [0, 1_000_000_000] 0 "dollars" "Put in your Bank of Hialeah once per save. Set it back to 0 and it is taken out again.";
    REAL_LIFE_PRICES: "vehicles" "real_life_prices" 1 [0, 1] 0 "1 on, 0 off" "Vehicles cost about what the real ones they are modelled on do. 0 goes back to the game's own prices.";
    SURPLUS_AUCTIONS: "vehicles" "surplus_auctions" 1 [0, 1] 0 "1 on, 0 off" "Military and state vehicles are sold at auction, half of them each in-game day. 0 sells all of them at fixed prices.";
    BIG_DELIVERY: "vehicles" "big_vehicle_delivery_fee" 750 [0, MONEY] 0 "dollars" "What VC Network's own driver takes each time for the APC and the Ridgway, which no garage holds. More than Scooter Bros asks.";
    UNSOLD_VEHICLE: "vehicles" "unsold_vehicle" 5_400 [0, MONEY] 0 "dollars" "A vehicle the game never sells (helicopters, planes, service vehicles). Built in: the Sultan's price. Only with real_life_prices = 0.";

    CALM_STEERING: "driving" "calm_steering" 30 [0, 100] 0 "0 to 100" "How calm car steering is: softer round the middle of the stick, slower to turn at speed, full lock when slow. 0 is the game's own steering.";

    RESPECT_ON: "respect" "ranks" 1 [0, 1] 0 "1 on, 0 off" "Respect and its ranks: buyers pay more and want more the higher you are. 0: no ranks, no bar, and everybody treats you the same.";
    RESPECT_ON_SCREEN: "screen" "respect_bar" 1 [0, 1] 0 "1 on, 0 off" "Your respect as a bar with your rank's mark under the game's own bars at the top left, whenever those show.";
    BANK_ON_SCREEN: "screen" "bank_money" 1 [0, 1] 0 "1 on, 0 off" "Your Bank of Hialeah money as a third line under the game's own BuckMe and wallet lines, whenever those show.";


    HOME_LEONIDA_KEYS_TRAILER: "homes" "leonida_keys_trailer" 45_000 [0, MONEY] 0 "dollars" "Leonida Keys Trailer.";
    HOME_PORT_GELLHORN_MOTEL_ROOM: "homes" "port_gellhorn_motel_room" 60_000 [0, MONEY] 0 "dollars" "Port Gellhorn Motel Room.";
    HOME_PORT_GELLHORN_MOTEL_SUITE: "homes" "port_gellhorn_motel_suite" 60_000 [0, MONEY] 0 "dollars" "Port Gellhorn Motel Suite.";
    HOME_BAYSIDE_APARTMENT: "homes" "bayside_apartment" 180_000 [0, MONEY] 0 "dollars" "Bayside Apartment.";
    HOME_JASONS_HOUSE: "homes" "jasons_house" 250_000 [0, MONEY] 0 "dollars" "Keys Beach House, Jason's old place in Key Lento. Only for sale in a new game of The World Is Yours.";
    HOME_KEY_LENTO_HOUSE: "homes" "key_lento_house" 350_000 [0, MONEY] 0 "dollars" "Key Lento House.";
    HOME_WATSON_BAY_HOUSE: "homes" "watson_bay_house" 400_000 [0, MONEY] 0 "dollars" "Watson Bay House.";
    HOME_BELVILLE_POOL_HOUSE: "homes" "belville_pool_house" 475_000 [0, MONEY] 0 "dollars" "RASPUTIN's vacation home.";
    HOME_EAST_GRACE: "homes" "east_grace" 395_000 [0, MONEY] 0 "dollars" "East Grace House.";
    HOME_MOTOR_LODGE: "homes" "motor_lodge" 35_000 [0, MONEY] 0 "dollars" "Gellhorn Motor Lodge.";
    HOME_STAR_POINT: "homes" "star_point_house" 1_650_000 [0, MONEY] 0 "dollars" "Star Point House.";
    HOME_CUBA_UPSTAIRS: "homes" "little_cuba_upstairs" 65_000 [0, MONEY] 0 "dollars" "Little Cuba Upstairs.";
    HOME_RAULS_HOUSEBOAT: "homes" "rauls_houseboat" 220_000 [0, MONEY] 0 "dollars" "Raul's Houseboat.";
    HOME_WANING_SANDS_HOUSE: "homes" "waning_sands_house" 350_000 [0, MONEY] 0 "dollars" "Waning Sands House.";
    HOME_SALTON_HOUSE: "homes" "salton_house" 165_000 [0, MONEY] 0 "dollars" "Salton House.";
    HOME_SOUTHSIDE_HOUSE: "homes" "southside_house" 185_000 [0, MONEY] 0 "dollars" "Southside House.";
    HOME_KELLY_COUNTY_HOUSE: "homes" "kelly_county_house" 150_000 [0, MONEY] 0 "dollars" "Kelly County House.";
    HOME_LUMMOX_COUNTY_HOUSE: "homes" "lummox_county_house" 240_000 [0, MONEY] 0 "dollars" "Lummox County House.";
    HOME_SOUTH_KEYS_TRAILER: "homes" "south_keys_trailer" 42_000 [0, MONEY] 0 "dollars" "South Keys Trailer.";
    HOME_LUMMOX_COUNTY_TRAILER: "homes" "lummox_county_trailer" 30_000 [0, MONEY] 0 "dollars" "Lummox County Trailer.";
    HOME_NORTHWEST_TRAILER: "homes" "northwest_trailer" 28_000 [0, MONEY] 0 "dollars" "Northwest Trailer.";
    PRIVATE_ISLAND: "homes" "private_island" 8_500_000 [0, MONEY] 0 "dollars" "Panda Key Private Island.";
    ISLAND_MANSION: "homes" "island_mansion" 3_500_000 [0, MONEY] 0 "dollars" "Panda Key mansion.";
    ISLAND_HELIPAD: "homes" "island_helipad" 350_000 [0, MONEY] 0 "dollars" "Panda Key helipad.";
    ISLAND_DOCK: "homes" "island_dock" 250_000 [0, MONEY] 0 "dollars" "Panda Key private dock.";
    ISLAND_SECURITY: "homes" "island_security" 450_000 [0, MONEY] 0 "dollars" "Panda Key private security.";
    ISLAND_GYM: "homes" "island_gym" 150_000 [0, MONEY] 0 "dollars" "Panda Key gym.";
    HOME_SKY_LOFT: "homes" "sky_loft" 1_800_000 [0, MONEY] 0 "dollars" "Vice Seven Sky Loft.";
    HOME_KEY_LENTO_BEACH_HOUSE: "homes" "key_lento_beach_house" 650_000 [0, MONEY] 0 "dollars" "Key Lento Beach House.";
    HOME_VICE_SEVEN_CONDO: "homes" "vice_seven_condo" 850_000 [0, MONEY] 0 "dollars" "Vice Seven Condo.";
    HOME_PEGASSI_PENTHOUSE: "homes" "pegassi_penthouse" 25_000_000 [0, MONEY] 0 "dollars" "Pegassi Penthouse.";
    PEGASSI_FREE_RENT: "homes" "pegassi_free_rent" 0 [0, 1] 0 "1 on, 0 off" "Rent the Pegassi Penthouse for nothing: no deposit, no rent. For testing. Buying it keeps its price.";
    RENT_Y_HOTEL: "homes" "y_hotel_rent" 3_000 [0, MONEY] 0 "dollars an in-game day" "Y Hotel suite, rent for one in-game day. No deposit. It is not for sale.";

    SWITCH_KEY_LENTO_HOUSE: "home_switches" "key_lento_house_on" 0 [0, 1] 0 "1 on, 0 off" "Key Lento House.";
    SWITCH_KEY_LENTO_BEACH_HOUSE: "home_switches" "key_lento_beach_house_on" 0 [0, 1] 0 "1 on, 0 off" "Key Lento Beach House.";
    SWITCH_MOTOR_LODGE: "home_switches" "motor_lodge_on" 0 [0, 1] 0 "1 on, 0 off" "Gellhorn Motor Lodge.";
    SWITCH_LEONIDA_KEYS_TRAILER: "home_switches" "leonida_keys_trailer_on" 1 [0, 1] 0 "1 on, 0 off" "Leonida Keys Trailer.";
    SWITCH_PORT_GELLHORN_MOTEL_ROOM: "home_switches" "port_gellhorn_motel_room_on" 0 [0, 1] 0 "1 on, 0 off" "Port Gellhorn Motel Room.";
    SWITCH_PORT_GELLHORN_MOTEL_SUITE: "home_switches" "port_gellhorn_motel_suite_on" 0 [0, 1] 0 "1 on, 0 off" "Port Gellhorn Motel Suite.";
    SWITCH_CUBA_UPSTAIRS: "home_switches" "little_cuba_upstairs_on" 0 [0, 1] 0 "1 on, 0 off" "Little Cuba Upstairs.";
    SWITCH_BAYSIDE_APARTMENT: "home_switches" "bayside_apartment_on" 1 [0, 1] 0 "1 on, 0 off" "Bayside Apartment.";
    SWITCH_EAST_GRACE: "home_switches" "east_grace_on" 0 [0, 1] 0 "1 on, 0 off" "East Grace House.";
    SWITCH_WATSON_BAY_HOUSE: "home_switches" "watson_bay_house_on" 0 [0, 1] 0 "1 on, 0 off" "Watson Bay House.";
    SWITCH_BELVILLE: "home_switches" "belville_pool_house_on" 0 [0, 1] 0 "1 on, 0 off" "RASPUTIN's vacation home.";
    SWITCH_VICE_SEVEN_CONDO: "home_switches" "vice_seven_condo_on" 0 [0, 1] 0 "1 on, 0 off" "Vice Seven Condo.";
    SWITCH_STAR_POINT: "home_switches" "star_point_house_on" 0 [0, 1] 0 "1 on, 0 off" "Star Point House.";
    SWITCH_SKY_LOFT: "home_switches" "sky_loft_on" 0 [0, 1] 0 "1 on, 0 off" "Vice Seven Sky Loft.";
    SWITCH_PEGASSI_PENTHOUSE: "home_switches" "pegassi_penthouse_on" 1 [0, 1] 0 "1 on, 0 off" "Pegassi Penthouse.";
    SWITCH_Y_HOTEL: "home_switches" "y_hotel_on" 1 [0, 1] 0 "1 on, 0 off" "Y Hotel suite, for rent from Chapter 5 on.";
    SWITCH_RAULS_HOUSEBOAT: "home_switches" "rauls_houseboat_on" 0 [0, 1] 0 "1 on, 0 off" "Raul's Houseboat.";
    SWITCH_WANING_SANDS_HOUSE: "home_switches" "waning_sands_house_on" 1 [0, 1] 0 "1 on, 0 off" "Waning Sands House.";
    SWITCH_SALTON_HOUSE: "home_switches" "salton_house_on" 0 [0, 1] 0 "1 on, 0 off" "Salton House.";
    SWITCH_SOUTHSIDE_HOUSE: "home_switches" "southside_house_on" 0 [0, 1] 0 "1 on, 0 off" "Southside House.";
    SWITCH_KELLY_COUNTY_HOUSE: "home_switches" "kelly_county_house_on" 0 [0, 1] 0 "1 on, 0 off" "Kelly County House.";
    SWITCH_LUMMOX_COUNTY_HOUSE: "home_switches" "lummox_county_house_on" 0 [0, 1] 0 "1 on, 0 off" "Lummox County House.";
    SWITCH_SOUTH_KEYS_TRAILER: "home_switches" "south_keys_trailer_on" 0 [0, 1] 0 "1 on, 0 off" "South Keys Trailer.";
    SWITCH_LUMMOX_COUNTY_TRAILER: "home_switches" "lummox_county_trailer_on" 0 [0, 1] 0 "1 on, 0 off" "Lummox County Trailer.";
    SWITCH_NORTHWEST_TRAILER: "home_switches" "northwest_trailer_on" 0 [0, 1] 0 "1 on, 0 off" "Northwest Trailer.";
    SWITCH_PRIVATE_ISLAND: "home_switches" "private_island_on" 0 [0, 1] 0 "1 on, 0 off" "Panda Key Private Island, with its mansion and other upgrades.";
    DOOR_PROMPTS: "home_switches" "door_prompts" 0 [0, 1] 0 "1 on, 0 off" "Hold Y to enter and leave homes that have a door of their own to walk through.";

    GARAGE_DEL_RIO_BOULEVARD: "garages" "del_rio_boulevard_garage" 25_000 [0, MONEY] 0 "dollars" "Del Rio Boulevard Garage.";
    GARAGE_11: "garages" "garage_11" 9_500 [0, MONEY] 0 "dollars" "Garage (11).";
    GARAGE_SCUTTLEBUTT_DRIVE: "garages" "scuttlebutt_drive_garage" 30_000 [0, MONEY] 0 "dollars" "Scuttlebutt Drive Garage.";
    GARAGE_SOUTHSIDE_STORAGE: "garages" "southside_storage" 8_000 [0, MONEY] 0 "dollars" "Southside Storage.";
    GARAGE_THOMPSON_COURT: "garages" "thompson_court_garage" 42_500 [0, MONEY] 0 "dollars" "Thompson Court Garage.";
    GARAGE_AIRFIELD: "garages" "northern_airfield" 1_500_000 [0, MONEY] 0 "dollars" "Southpoint Airfield, for planes and helicopters.";
    GARAGE_SHORE_COURT: "garages" "shore_court_garage" 45_000 [0, MONEY] 0 "dollars" "Shore Court Garage.";
    GARAGE_CALEDONIA_BOULEVARD: "garages" "caledonia_boulevard_garage" 25_000 [0, MONEY] 0 "dollars" "Caledonia Boulevard Garage.";
    GARAGE_NE_15TH_STREET: "garages" "ne_15th_street_garage" 15_000 [0, MONEY] 0 "dollars" "NE 15th Street Garage.";
    GARAGE_04: "garages" "garage_04" 30_000 [0, MONEY] 0 "dollars" "Garage (04).";
    GARAGE_BONITA_COURT: "garages" "bonita_court_garage" 42_500 [0, MONEY] 0 "dollars" "Bonita Court Garage.";
    GARAGE_ATLANTIC_COURT: "garages" "atlantic_court_garage" 50_000 [0, MONEY] 0 "dollars" "Atlantic Court Garage.";
    GARAGE_PARADISE: "garages" "paradise_garage" 5_300 [0, MONEY] 0 "dollars" "Paradise Garage.";
    GARAGE_MITCHEL_AUTO_CENTER: "garages" "mitchel_auto_center" 5_000 [0, MONEY] 0 "dollars" "Mitchel Auto Center.";
    GARAGE_VELA_ROTA_DRIVE: "garages" "vela_rota_drive_garage" 30_000 [0, MONEY] 0 "dollars" "Vela Rota Drive Garage.";
    GARAGE_STORE_N_BOLT: "garages" "store_n_bolt" 21_000 [0, MONEY] 0 "dollars" "Store n' Bolt.";
    GARAGE_MCCLANE: "garages" "mcclane_garage" 4_400 [0, MONEY] 0 "dollars" "McClane Garage.";
    GARAGE_PORT_GELLHORN_STATION: "garages" "port_gellhorn_station_garage" 5_000 [0, MONEY] 0 "dollars" "Port Gellhorn Station Garage.";
    GARAGE_WYATT_MOTORS: "garages" "wyatt_motors" 27_000 [0, MONEY] 0 "dollars" "Wyatt Motors.";
    GARAGE_24: "garages" "garage_24" 9_500 [0, MONEY] 0 "dollars" "Garage (24).";
    GARAGE_DOMESTIC_TIMBERS: "garages" "domestic_timbers_garage" 5_700 [0, MONEY] 0 "dollars" "Domestic Timbers Garage.";
    GARAGE_7TH_AVENUE: "garages" "7th_avenue_garage" 15_000 [0, MONEY] 0 "dollars" "7th Avenue Garage.";
    PARKING_LOT: "garages" "parking_lot" 1_500_000 [0, MONEY] 0 "dollars" "Vice Dock parking lot, 50 bays for street vehicles.";
    PARKING_LOT_EXPANSION: "garages" "parking_lot_expansion" 1_000_000 [0, MONEY] 0 "dollars" "Add 50 bays to the Vice Dock parking lot.";

    YACHT_YAKURUNA: "yachts" "yakuruna_yacht" 7_500_000 [0, MONEY] 0 "dollars" "The Yakuruna yacht.";
    YACHT_DIBNAH: "yachts" "dibnah_yacht" 6_000_000 [0, MONEY] 0 "dollars" "The Dibnah yacht.";
    HAARP: "yachts" "haarp" 5_000_000 [0, MONEY] 0 "dollars" "HAARP, which lets you choose the weather in the Weather app. Paid from the Bank of Hialeah.";
    PETE_PAY: "yachts" "pete_run_pays" 30_000 [0, 10_000_000] 0 "dollars" "About what a full run for Brian pays, from a quarter less to a third more each time: 4 bales fetched off the coast within a day and sold to Skeeter.";
    PETE_COPS: "yachts" "pete_cops_per_bale_percent" 10 [0, 100] 0 "percent" "On a run for Brian: how often each bale you pick up brings the police (3 stars), once per run. 0 is never.";
    PETE_BIG_COPS: "yachts" "pete_cocaine_cops_per_bale_percent" 15 [0, 100] 0 "percent" "The same on a cocaine run (4 stars).";
    PETE_GANG: "yachts" "pete_rivals_percent" 100 [0, 100] 0 "percent" "How often a Kingfisher airboat comes after you on a run for Brian, after one of the bales, any of them. How many come differs. 0 is never.";
    PETE_BIG_PAY: "yachts" "pete_cocaine_run_pays" 75_000 [0, 10_000_000] 0 "dollars" "About what a cocaine run for Brian pays, from a quarter less to a third more each time: 6 bales. He offers it after 5 runs.";
    RAID_TEST_COAST: "yachts" "brian_test_coast_guard_job" 0 [0, 1] 0 "1 on, 0 off" "For testing: ask Brian for a big job and he always has the Coast Guard job, with no two days between.";
    RAID_TEST_BASE: "yachts" "brian_test_air_base_job" 0 [0, 1] 0 "1 on, 0 off" "For testing: ask Brian for a big job and he always has the Mile Zero job, with no two days between.";
    RAID_TEST_STATION: "yachts" "brian_test_police_station_job" 0 [0, 1] 0 "1 on, 0 off" "For testing: ask Brian for a big job and he always has the Hamlet police station job, with no two days between.";
    BIG_JOBS_AT_SOLDIER: "yachts" "brian_big_jobs_at_soldier" 1 [0, 1] 0 "1 on, 0 off" "Brian tells of his big jobs once you are a Soldier. 0: from the start.";
    RAID_COAST_PAY: "yachts" "brian_coast_guard_job_pays" 1_000_000 [0, 10_000_000] 0 "dollars" "What Brian's Coast Guard station job pays: two bags of seized drugs, sold to Skeeter.";
    RAID_BASE_PAY: "yachts" "brian_air_base_job_pays" 2_000_000 [0, 10_000_000] 0 "dollars" "What Brian's Mile Zero air base job pays: two bags of marked bills, taken to Skeeter.";
    RAID_STATION_PAY: "yachts" "brian_police_station_job_pays" 700_000 [0, 10_000_000] 0 "dollars" "What Brian's Hamlet police station job pays: a bag of seized drugs, sold to Skeeter.";
    STRANGER_TEST: "yachts" "unknown_number_test" 0 [0, 1] 0 "1 on, 0 off" "For testing: the IAA Agent writes at once, with no need for Brian's three big jobs and no days between.";
    STRANGER_FIRST_PAY: "yachts" "unknown_number_first_run_pays" 5_000_000 [0, 100_000_000] 0 "dollars" "What the IAA Agent wires you the first time you get to 5 stars and get away. The bonus comes on top.";
    STRANGER_PAY: "yachts" "unknown_number_later_runs_pay" 500_000 [0, 100_000_000] 0 "dollars" "The runs after the first pay by the score, and this much at most.";
    STRANGER_COP: "yachts" "unknown_number_per_police" 25_000 [0, 1_000_000] 0 "dollars" "The bonus for each cop or soldier in the first run. All of the bonus is $2,500,000 at most.";
    STRANGER_SCORE_COP: "yachts" "unknown_number_score_per_police" 10_000 [0, 1_000_000] 0 "dollars" "What each cop or soldier scores in a later run, when they count. Quick ones score up to 5 times as much.";
    STRANGER_OTHER: "yachts" "unknown_number_per_bystander" 1_000 [0, 1_000_000] 0 "dollars" "The same for anyone else, in the first run and in the later ones where they count.";
    STRANGER_MINUTES: "yachts" "unknown_number_minutes" 10 [1, 60] 0 "real minutes" "How long you have to get to 5 stars. The score is final there, then you have to lose the cops.";
    STRANGER_DAYS: "yachts" "unknown_number_days_between" 3 [0, 60] 0 "in-game days" "From a paid run to the next offer.";
    PETE_BIG_GANG: "yachts" "pete_cocaine_rivals_percent" 100 [0, 100] 0 "percent" "The same on a cocaine run (more of them). 0 is never.";
    FLOOD: "yachts" "hurricane_flood_feet" 8 [0, 40] 0 "feet" "How high the sea rises in a hurricane, at least: it goes up to 20 feet to reach low streets round you. 0 is no flood.";
    DRUNK_FALLS: "yachts" "drunk_falls_percent" 100 [0, 300] 0 "percent" "How often Jason falls over when he is drunk. 100 is as made, 200 is twice as often, 0 is never, as in the plain game.";
    DRUNK_TALKS: "yachts" "drunk_talks_percent" 100 [0, 300] 0 "percent" "How often Jason says something when he is drunk. 100 is as made, 200 is twice as often, 0 is never.";
    DRUNK_URGES: "yachts" "drunk_piss_and_puke" 1 [0, 1] 0 "1 or 0" "1: when Jason is drunk he can take a piss (left trigger and Y together, any time), and throws up now and then when he is very drunk. 0: neither.";
    DRUNK_REAL: "yachts" "drunk_real_time" 1 [0, 1] 0 "1 or 0" "1: Jason sobers up as slowly as a real person, up to 13 in-game hours, unless he eats or sleeps. 0: it wears off as in the plain game.";
    DOCK_FEE: "yachts" "dock_tease_fee" 150 [0, MONEY] 0 "dollars" "The handling fee each time a boat of yours is put in the water.";
    YACHT_DECKHAND: "yachts" "yacht_deckhand" 40_000 [0, MONEY] 0 "dollars" "A deckhand for a yacht.";
    YACHT_BARTENDER: "yachts" "yacht_bartender" 60_000 [0, MONEY] 0 "dollars" "A bartender for a yacht.";
    YACHT_STEWARD: "yachts" "yacht_steward" 50_000 [0, MONEY] 0 "dollars" "A steward for a yacht.";
    YACHT_SUN_DECK: "yachts" "yacht_sun_deck" 30_000 [0, MONEY] 0 "dollars" "Sunbeds for a yacht's sun deck.";
    YACHT_DINING_TABLE: "yachts" "yacht_dining_table" 20_000 [0, MONEY] 0 "dollars" "A dining table for a yacht.";
    YACHT_LOUNGE_TABLE: "yachts" "yacht_lounge_table" 15_000 [0, MONEY] 0 "dollars" "A lounge table for a yacht.";


    FRIDGE_BUDGET: "fixtures" "fridge_budget" 1_200 [0, MONEY] 0 "dollars" "Fridge, budget home.";
    FRIDGE_MID: "fixtures" "fridge_mid" 1_800 [0, MONEY] 0 "dollars" "Fridge, mid home.";
    FRIDGE_UPPER: "fixtures" "fridge_upper" 2_500 [0, MONEY] 0 "dollars" "Fridge, upper home.";
    FRIDGE_LUXURY: "fixtures" "fridge_luxury" 2_500 [0, MONEY] 0 "dollars" "Fridge, luxury home.";
    SHOWER_BUDGET: "fixtures" "shower_budget" 1_200 [0, MONEY] 0 "dollars" "Shower, budget home.";
    SHOWER_MID: "fixtures" "shower_mid" 1_800 [0, MONEY] 0 "dollars" "Shower, mid home.";
    SHOWER_UPPER: "fixtures" "shower_upper" 2_500 [0, MONEY] 0 "dollars" "Shower, upper home.";
    SHOWER_LUXURY: "fixtures" "shower_luxury" 2_500 [0, MONEY] 0 "dollars" "Shower, luxury home.";
    KETTLEBELL_BUDGET: "fixtures" "kettlebell_budget" 900 [0, MONEY] 0 "dollars" "Kettlebell (35 lb), budget home.";
    KETTLEBELL_MID: "fixtures" "kettlebell_mid" 1_200 [0, MONEY] 0 "dollars" "Kettlebell (35 lb), mid home.";
    KETTLEBELL_UPPER: "fixtures" "kettlebell_upper" 1_500 [0, MONEY] 0 "dollars" "Kettlebell (35 lb), upper home.";
    KETTLEBELL_LUXURY: "fixtures" "kettlebell_luxury" 1_500 [0, MONEY] 0 "dollars" "Kettlebell (35 lb), luxury home.";
    KETTLEBELL2_BUDGET: "fixtures" "kettlebell_53lb_budget" 600 [0, MONEY] 0 "dollars" "53 lb kettlebell, budget home.";
    KETTLEBELL2_MID: "fixtures" "kettlebell_53lb_mid" 800 [0, MONEY] 0 "dollars" "53 lb kettlebell, mid home.";
    KETTLEBELL2_UPPER: "fixtures" "kettlebell_53lb_upper" 1_000 [0, MONEY] 0 "dollars" "53 lb kettlebell, upper home.";
    KETTLEBELL2_LUXURY: "fixtures" "kettlebell_53lb_luxury" 1_000 [0, MONEY] 0 "dollars" "53 lb kettlebell, luxury home.";
    TREADMILL_BUDGET: "fixtures" "treadmill_budget" 3_500 [0, MONEY] 0 "dollars" "Treadmill, budget home.";
    TREADMILL_MID: "fixtures" "treadmill_mid" 4_500 [0, MONEY] 0 "dollars" "Treadmill, mid home.";
    TREADMILL_UPPER: "fixtures" "treadmill_upper" 6_000 [0, MONEY] 0 "dollars" "Treadmill, upper home.";
    TREADMILL_LUXURY: "fixtures" "treadmill_luxury" 6_000 [0, MONEY] 0 "dollars" "Treadmill, luxury home.";
    BENCH_BUDGET: "fixtures" "bench_press_budget" 3_000 [0, MONEY] 0 "dollars" "Bench press, budget home.";
    BENCH_MID: "fixtures" "bench_press_mid" 3_000 [0, MONEY] 0 "dollars" "Bench press, mid home.";
    BENCH_UPPER: "fixtures" "bench_press_upper" 4_000 [0, MONEY] 0 "dollars" "Bench press, upper home.";
    BENCH_LUXURY: "fixtures" "bench_press_luxury" 4_000 [0, MONEY] 0 "dollars" "Bench press, luxury home.";
    SNACKS_BUDGET: "fixtures" "snack_machine_budget" 4_500 [0, MONEY] 0 "dollars" "Snack machine, budget home.";
    SNACKS_MID: "fixtures" "snack_machine_mid" 4_500 [0, MONEY] 0 "dollars" "Snack machine, mid home.";
    SNACKS_UPPER: "fixtures" "snack_machine_upper" 4_500 [0, MONEY] 0 "dollars" "Snack machine, upper home.";
    SNACKS_LUXURY: "fixtures" "snack_machine_luxury" 4_500 [0, MONEY] 0 "dollars" "Snack machine, luxury home.";
    TV_BUDGET: "fixtures" "tv_budget" 1_500 [0, MONEY] 0 "dollars" "TV, budget home.";
    TV_MID: "fixtures" "tv_mid" 2_200 [0, MONEY] 0 "dollars" "TV, mid home.";
    TV_UPPER: "fixtures" "tv_upper" 3_000 [0, MONEY] 0 "dollars" "TV, upper home.";
    TV_LUXURY: "fixtures" "tv_luxury" 3_000 [0, MONEY] 0 "dollars" "TV, luxury home.";
    WARDROBE_BUDGET: "fixtures" "wardrobe_budget" 1_000 [0, MONEY] 0 "dollars" "Wardrobe, budget home.";
    WARDROBE_MID: "fixtures" "wardrobe_mid" 1_500 [0, MONEY] 0 "dollars" "Wardrobe, mid home.";
    WARDROBE_UPPER: "fixtures" "wardrobe_upper" 2_000 [0, MONEY] 0 "dollars" "Wardrobe, upper home.";
    WARDROBE_LUXURY: "fixtures" "wardrobe_luxury" 3_000 [0, MONEY] 0 "dollars" "Wardrobe, luxury home.";
    GARAGE_SHELF: "fixtures" "garage_steel_shelf" 800 [0, MONEY] 0 "dollars" "Steel shelf, in a garage.";
    GARAGE_TOOLS: "fixtures" "garage_tool_cabinet" 1_200 [0, MONEY] 0 "dollars" "Tool cabinet, in a garage.";
    GARAGE_BENCH: "fixtures" "garage_bench_vice" 900 [0, MONEY] 0 "dollars" "Bench vice and grinder, in a garage.";

    HOUSEKEEPER_MID: "staff" "housekeeper_mid" 20_000 [0, MONEY] 0 "dollars" "Housekeeper in Key Lento House, Bayside Apartment, Watson Bay House, RASPUTIN's vacation home, East Grace House, Vice Seven Condo or Little Cuba Upstairs.";
    HOUSEKEEPER_UPPER: "staff" "housekeeper_upper" 30_000 [0, MONEY] 0 "dollars" "Housekeeper in Key Lento Beach House or Star Point House.";
    HOUSEKEEPER_LUXURY: "staff" "housekeeper_luxury" 40_000 [0, MONEY] 0 "dollars" "Housekeeper in Pegassi Penthouse or Vice Seven Sky Loft.";
    BUTLER: "staff" "butler" 50_000 [0, MONEY] 0 "dollars" "Butler in Pegassi Penthouse.";
    COOK: "staff" "cook" 30_000 [0, MONEY] 0 "dollars" "Cook in Vice Seven Condo.";
    ROOM_SERVICE: "staff" "room_service" 5_000 [0, MONEY] 0 "dollars" "Room service in Port Gellhorn Motel Room, Motel Suite or Gellhorn Motor Lodge.";



    SLEEP_HOURS: "home_life" "sleep_hours" 8 [1, 23] 0 "in-game hours" "How far ahead the wake time starts when you sleep in a bed (Left and Right change it there).";
    MEAL_MINUTES: "home_life" "meal_minutes" 15 [0, 240] 0 "in-game minutes" "Time that passes when you eat at a fridge, have a meal from staff or a drink at a bar.";
    SHOWER_MINUTES: "home_life" "shower_minutes" 20 [0, 240] 0 "in-game minutes" "Time that passes in the shower.";
    WORKOUT_MINUTES: "home_life" "workout_minutes" 45 [0, 240] 0 "in-game minutes" "Time that passes at a Work out spot.";
    STAMINA_GAIN: "home_life" "workout_stamina_gain" 2 [1, 20] 0 "points of 100" "Stamina the first Work out of each in-game day adds, for good.";

    BIZ_BUMP_PRICE: "businesses" "bump_and_grind_coffee_price" 25_000 [0, MONEY] 0 "dollars" "Bump & Grind Coffee.";
    BIZ_BUMP_DAY: "businesses" "bump_and_grind_coffee_per_day" 900 [0, DAILY] 0 "dollars a day" "Bump & Grind Coffee's takings.";
    BIZ_WASH_PRICE: "businesses" "ron_car_wash_price" 60_000 [0, MONEY] 0 "dollars" "RON Car Wash - Salton.";
    BIZ_WASH_DAY: "businesses" "ron_car_wash_per_day" 1_800 [0, DAILY] 0 "dollars a day" "RON Car Wash - Salton's takings.";
    BIZ_RIVERBANK_PRICE: "businesses" "riverbank_waterside_bar_price" 120_000 [0, MONEY] 0 "dollars" "Riverbank Waterside Bar.";
    BIZ_RIVERBANK_DAY: "businesses" "riverbank_waterside_bar_per_day" 3_600 [0, DAILY] 0 "dollars a day" "Riverbank Waterside Bar's takings.";
    BIZ_ANCHOR_PRICE: "businesses" "rusty_anchor_price" 250_000 [0, MONEY] 0 "dollars" "The Rusty Anchor.";
    BIZ_ANCHOR_DAY: "businesses" "rusty_anchor_per_day" 6_500 [0, DAILY] 0 "dollars a day" "The Rusty Anchor's takings.";
    BIZ_CUSTOMS_PRICE: "businesses" "vice_auto_customs_price" 450_000 [0, MONEY] 0 "dollars" "Vice Auto Customs.";
    BIZ_CUSTOMS_DAY: "businesses" "vice_auto_customs_per_day" 11_000 [0, DAILY] 0 "dollars a day" "Vice Auto Customs' takings.";
    BIZ_VAULT_PRICE: "businesses" "the_vault_price" 750_000 [0, MONEY] 0 "dollars" "The Vault.";
    BIZ_VAULT_DAY: "businesses" "the_vault_per_day" 16_500 [0, DAILY] 0 "dollars a day" "The Vault's takings.";
    BIZ_CABARET_PRICE: "businesses" "delights_cabaret_price" 900_000 [0, MONEY] 0 "dollars" "Delights Cabaret.";
    BIZ_CABARET_DAY: "businesses" "delights_cabaret_per_day" 19_800 [0, DAILY] 0 "dollars a day" "Delights Cabaret's takings.";
    BIZ_DYNAMIX_PRICE: "businesses" "dynamix_fitness_price" 300_000 [0, MONEY] 0 "dollars" "Dynamix Fitness partnership.";
    BIZ_DYNAMIX_DAY: "businesses" "dynamix_fitness_per_day" 7_800 [0, DAILY] 0 "dollars a day" "Dynamix Fitness partnership takings.";
    BIZ_BAYSIDE_PRICE: "businesses" "bayside_247_price" 80_000 [0, MONEY] 0 "dollars" "247 - Bayside partnership.";
    BIZ_BAYSIDE_DAY: "businesses" "bayside_247_per_day" 2_400 [0, DAILY] 0 "dollars a day" "247 - Bayside partnership takings.";
    BIZ_ELECTRIC_PRICE: "businesses" "electric_boulevard_price" 200_000 [0, MONEY] 0 "dollars" "Electric Boulevard partnership.";
    BIZ_ELECTRIC_DAY: "businesses" "electric_boulevard_per_day" 5_600 [0, DAILY] 0 "dollars a day" "Electric Boulevard partnership takings.";
    BIZ_EMPOWERED_PRICE: "businesses" "empowered_electronics_price" 180_000 [0, MONEY] 0 "dollars" "Empowered Electronics partnership.";
    BIZ_EMPOWERED_DAY: "businesses" "empowered_electronics_per_day" 5_200 [0, DAILY] 0 "dollars a day" "Empowered Electronics partnership takings.";
    BIZ_LIQUOR_PRICE: "businesses" "liquor_store_nw_1st_price" 100_000 [0, MONEY] 0 "dollars" "Liquor Store partnership.";
    BIZ_LIQUOR_DAY: "businesses" "liquor_store_nw_1st_per_day" 2_800 [0, DAILY] 0 "dollars a day" "Liquor Store partnership takings.";
    BIZ_PEEWEES_PRICE: "businesses" "peewees_belville_price" 150_000 [0, MONEY] 0 "dollars" "Peewees - Belville partnership.";
    BIZ_PEEWEES_DAY: "businesses" "peewees_belville_per_day" 4_200 [0, DAILY] 0 "dollars a day" "Peewees - Belville partnership takings.";
    BIZ_SALON_PRICE: "businesses" "salon_belle_price" 50_000 [0, MONEY] 0 "dollars" "Salon Belle partnership.";
    BIZ_SALON_DAY: "businesses" "salon_belle_per_day" 1_600 [0, DAILY] 0 "dollars a day" "Salon Belle partnership takings.";
    BIZ_THORPE_PRICE: "businesses" "thorpe_adventures_price" 160_000 [0, MONEY] 0 "dollars" "Thorpe Adventures.";
    BIZ_THORPE_DAY: "businesses" "thorpe_adventures_per_day" 4_600 [0, DAILY] 0 "dollars a day" "Thorpe Adventures' takings.";
    BIZ_PANDAMART_PRICE: "businesses" "pandamart_price" 500_000_000 [0, MONEY] 0 "dollars" "Buy PandaMart outright.";
    BIZ_PANDAMART_DAY: "businesses" "pandamart_per_day" 2_500_000 [0, DAILY] 0 "dollars a day" "VC Network's dividend, paid into your bank.";
    BUCKME_NO_LIMIT: "businesses" "buckme_no_limit" 1 [0, 1] 0 "1 on, 0 off" "No limit on your BuckMe account (it holds up to $1,000,000,000). If you turn this off or remove the mod, the game cuts BuckMe back to its own limit.";
    TAKINGS_WAIT_DAYS: "businesses" "takings_wait_days" 2 [1, 30] 0 "in-game days" "The most days of takings a business keeps for you to collect.";

    UP_BUMP_1: "business_upgrades" "bump_and_grind_coffee_upgrade_1" 3_400 [0, MONEY] 0 "dollars" "Bump & Grind Coffee: Longer opening hours.";
    UP_BUMP_2: "business_upgrades" "bump_and_grind_coffee_upgrade_2" 4_050 [0, MONEY] 0 "dollars" "Bump & Grind Coffee: Pastry counter.";
    UP_WASH_1: "business_upgrades" "ron_car_wash_upgrade_1" 6_750 [0, MONEY] 0 "dollars" "RON Car Wash: Second wash bay.";
    UP_WASH_2: "business_upgrades" "ron_car_wash_upgrade_2" 8_100 [0, MONEY] 0 "dollars" "RON Car Wash: Detailing service.";
    UP_RIVERBANK_1: "business_upgrades" "riverbank_waterside_bar_upgrade_1" 13_500 [0, MONEY] 0 "dollars" "Riverbank Waterside Bar: Terrace seating.";
    UP_RIVERBANK_2: "business_upgrades" "riverbank_waterside_bar_upgrade_2" 16_200 [0, MONEY] 0 "dollars" "Riverbank Waterside Bar: Happy hour.";
    UP_ANCHOR_1: "business_upgrades" "rusty_anchor_upgrade_1" 24_500 [0, MONEY] 0 "dollars" "The Rusty Anchor: Live music nights.";
    UP_ANCHOR_2: "business_upgrades" "rusty_anchor_upgrade_2" 29_000 [0, MONEY] 0 "dollars" "The Rusty Anchor: Seafood kitchen.";
    UP_CUSTOMS_1: "business_upgrades" "vice_auto_customs_upgrade_1" 41_000 [0, MONEY] 0 "dollars" "Vice Auto Customs: Second lift.";
    UP_CUSTOMS_2: "business_upgrades" "vice_auto_customs_upgrade_2" 49_500 [0, MONEY] 0 "dollars" "Vice Auto Customs: Paint booth.";
    UP_VAULT_1: "business_upgrades" "the_vault_upgrade_1" 62_000 [0, MONEY] 0 "dollars" "The Vault: Guest DJs.";
    UP_VAULT_2: "business_upgrades" "the_vault_upgrade_2" 74_000 [0, MONEY] 0 "dollars" "The Vault: VIP tables.";
    UP_CABARET_1: "business_upgrades" "delights_cabaret_upgrade_1" 74_000 [0, MONEY] 0 "dollars" "Delights Cabaret: Second stage.";
    UP_CABARET_2: "business_upgrades" "delights_cabaret_upgrade_2" 89_000 [0, MONEY] 0 "dollars" "Delights Cabaret: Champagne room.";
    UP_DYNAMIX_1: "business_upgrades" "dynamix_fitness_upgrade_1" 29_250 [0, MONEY] 0 "dollars" "Dynamix Fitness: Group classes.";
    UP_DYNAMIX_2: "business_upgrades" "dynamix_fitness_upgrade_2" 35_100 [0, MONEY] 0 "dollars" "Dynamix Fitness: Personal training.";
    UP_BAYSIDE_1: "business_upgrades" "bayside_247_upgrade_1" 9_000 [0, MONEY] 0 "dollars" "247 - Bayside: Coffee refills.";
    UP_BAYSIDE_2: "business_upgrades" "bayside_247_upgrade_2" 10_800 [0, MONEY] 0 "dollars" "247 - Bayside: Lunch specials.";
    UP_ELECTRIC_1: "business_upgrades" "electric_boulevard_upgrade_1" 21_000 [0, MONEY] 0 "dollars" "Electric Boulevard: Accessory bundles.";
    UP_ELECTRIC_2: "business_upgrades" "electric_boulevard_upgrade_2" 25_200 [0, MONEY] 0 "dollars" "Electric Boulevard: Repair contracts.";
    UP_EMPOWERED_1: "business_upgrades" "empowered_electronics_upgrade_1" 19_500 [0, MONEY] 0 "dollars" "Empowered Electronics: Trade-ins.";
    UP_EMPOWERED_2: "business_upgrades" "empowered_electronics_upgrade_2" 23_400 [0, MONEY] 0 "dollars" "Empowered Electronics: Home installation.";
    UP_LIQUOR_1: "business_upgrades" "liquor_store_nw_1st_upgrade_1" 10_500 [0, MONEY] 0 "dollars" "Liquor Store: Cold storage.";
    UP_LIQUOR_2: "business_upgrades" "liquor_store_nw_1st_upgrade_2" 12_600 [0, MONEY] 0 "dollars" "Liquor Store: Special orders.";
    UP_PEEWEES_1: "business_upgrades" "peewees_belville_upgrade_1" 15_750 [0, MONEY] 0 "dollars" "Peewees - Belville: Breakfast specials.";
    UP_PEEWEES_2: "business_upgrades" "peewees_belville_upgrade_2" 18_900 [0, MONEY] 0 "dollars" "Peewees - Belville: Catering orders.";
    UP_SALON_1: "business_upgrades" "salon_belle_upgrade_1" 6_000 [0, MONEY] 0 "dollars" "Salon Belle: Hair care products.";
    UP_SALON_2: "business_upgrades" "salon_belle_upgrade_2" 7_200 [0, MONEY] 0 "dollars" "Salon Belle: Bridal packages.";
    UP_THORPE_1: "business_upgrades" "thorpe_adventures_upgrade_1" 17_250 [0, MONEY] 0 "dollars" "Thorpe Adventures: Gator tours.";
    UP_THORPE_2: "business_upgrades" "thorpe_adventures_upgrade_2" 20_700 [0, MONEY] 0 "dollars" "Thorpe Adventures: Fresh bait.";
    TAKINGS_RISE_PERCENT: "business_upgrades" "takings_rise_percent" 25 [0, 400] 0 "percent" "Each of a business's two upgrades raises its takings by this share of the base takings.";

    OP_TRAILER_PRICE: "operations" "sunrise_trailer_price" 150_000 [0, MONEY] 0 "dollars" "Sunrise RV Park Trailer (pills).";
    OP_TRAILER_RATE: "operations" "sunrise_trailer_per_hour" 8.0 [0.1, 1000] 1 "units an in-game hour" "Pills it makes while it has supplies.";
    OP_TRAILER_CAP: "operations" "sunrise_trailer_stock_most" 40 [1, 1000] 0 "units" "Most pills it holds.";
    OP_TRAILER_SUPPLY_CAP: "operations" "sunrise_trailer_supplies_most" 40 [1, 1000] 0 "units" "Most supplies it holds.";
    OP_TRAILER_SUPPLY_COST: "operations" "sunrise_trailer_supply_price" 180 [0, 1_000_000] 0 "dollars a unit" "Price of one supply.";
    OP_TRAILER_UNIT: "operations" "sunrise_trailer_sell_price" 900 [0, 1_000_000] 0 "dollars a unit" "What a buyer pays for one pill, before the distance bonus.";
    OP_GROW_PRICE: "operations" "weed_grow_price" 350_000 [0, MONEY] 0 "dollars" "Northern Weed Grow (bags of weed).";
    OP_GROW_RATE: "operations" "weed_grow_per_hour" 10.0 [0.1, 1000] 1 "units an in-game hour" "Bags of weed it makes while it has supplies.";
    OP_GROW_CAP: "operations" "weed_grow_stock_most" 60 [1, 1000] 0 "units" "Most bags of weed it holds.";
    OP_GROW_SUPPLY_CAP: "operations" "weed_grow_supplies_most" 60 [1, 1000] 0 "units" "Most supplies it holds.";
    OP_GROW_SUPPLY_COST: "operations" "weed_grow_supply_price" 100 [0, 1_000_000] 0 "dollars a unit" "Price of one supply.";
    OP_GROW_UNIT: "operations" "weed_grow_sell_price" 400 [0, 1_000_000] 0 "dollars a unit" "What a buyer pays for one bag of weed, before the distance bonus.";
    OP_WAREHOUSE_PRICE: "operations" "june_warehouse_price" 750_000 [0, MONEY] 0 "dollars" "June Warehouse (half bricks of cocaine).";
    OP_WAREHOUSE_RATE: "operations" "june_warehouse_per_hour" 10.0 [0.1, 1000] 1 "units an in-game hour" "Half bricks it makes while it has supplies.";
    OP_WAREHOUSE_CAP: "operations" "june_warehouse_stock_most" 60 [1, 1000] 0 "units" "Most half bricks it holds.";
    OP_WAREHOUSE_SUPPLY_CAP: "operations" "june_warehouse_supplies_most" 60 [1, 1000] 0 "units" "Most supplies it holds.";
    OP_WAREHOUSE_SUPPLY_COST: "operations" "june_warehouse_supply_price" 210 [0, 1_000_000] 0 "dollars a unit" "Price of one supply.";
    OP_WAREHOUSE_UNIT: "operations" "june_warehouse_sell_price" 850 [0, 1_000_000] 0 "dollars a unit" "What a buyer pays for one half brick, before the distance bonus.";
    OP_LAB_PRICE: "operations" "farm_fix_lab_price" 1_200_000 [0, MONEY] 0 "dollars" "Farm Fix Lab (bags of ecstasy).";
    OP_LAB_RATE: "operations" "farm_fix_lab_per_hour" 12.0 [0.1, 1000] 1 "units an in-game hour" "Bags of ecstasy it makes while it has supplies.";
    OP_LAB_CAP: "operations" "farm_fix_lab_stock_most" 80 [1, 1000] 0 "units" "Most bags of ecstasy it holds.";
    OP_LAB_SUPPLY_CAP: "operations" "farm_fix_lab_supplies_most" 80 [1, 1000] 0 "units" "Most supplies it holds.";
    OP_LAB_SUPPLY_COST: "operations" "farm_fix_lab_supply_price" 250 [0, 1_000_000] 0 "dollars a unit" "Price of one supply.";
    OP_LAB_UNIT: "operations" "farm_fix_lab_sell_price" 1_000 [0, 1_000_000] 0 "dollars a unit" "What a buyer pays for one bag of ecstasy, before the distance bonus.";
    OP_DOCK_PRICE: "operations" "palmer_dock_price" 2_000_000 [0, MONEY] 0 "dollars" "Palmer Fishing Dock (kilos of cocaine).";
    OP_DOCK_RATE: "operations" "palmer_dock_per_hour" 12.5 [0.1, 1000] 1 "units an in-game hour" "Kilos it makes while it has supplies.";
    OP_DOCK_CAP: "operations" "palmer_dock_stock_most" 100 [1, 1000] 0 "units" "Most kilos it holds.";
    OP_DOCK_SUPPLY_CAP: "operations" "palmer_dock_supplies_most" 100 [1, 1000] 0 "units" "Most supplies it holds.";
    OP_DOCK_SUPPLY_COST: "operations" "palmer_dock_supply_price" 330 [0, 1_000_000] 0 "dollars a unit" "Price of one supply.";
    OP_DOCK_UNIT: "operations" "palmer_dock_sell_price" 1_330 [0, 1_000_000] 0 "dollars a unit" "What a buyer pays for one kilo, before the distance bonus.";
    OP_WESTLINE_PRICE: "operations" "westline_warehouse_price" 2_400_000 [0, MONEY] 0 "dollars" "Westline Warehouse (bottles of cannabis vape oil).";
    OP_WESTLINE_RATE: "operations" "westline_warehouse_per_hour" 10.0 [0.1, 1000] 1 "units an in-game hour" "Bottles it makes while it has supplies.";
    OP_WESTLINE_CAP: "operations" "westline_warehouse_stock_most" 80 [1, 1000] 0 "units" "Most bottles it holds.";
    OP_WESTLINE_SUPPLY_CAP: "operations" "westline_warehouse_supplies_most" 80 [1, 1000] 0 "units" "Most supplies it holds.";
    OP_WESTLINE_SUPPLY_COST: "operations" "westline_warehouse_supply_price" 500 [0, 1_000_000] 0 "dollars a unit" "Price of one supply.";
    OP_WESTLINE_UNIT: "operations" "westline_warehouse_sell_price" 2_000 [0, 1_000_000] 0 "dollars a unit" "What a buyer pays for one bottle, before the distance bonus.";
    OP_NORTHWOOD_PRICE: "operations" "northwood_sawmill_price" 3_000_000 [0, MONEY] 0 "dollars" "Northwood Sawmill (skimmed bricks of cocaine).";
    OP_NORTHWOOD_RATE: "operations" "northwood_sawmill_per_hour" 12.5 [0.1, 1000] 1 "units an in-game hour" "Skimmed bricks it makes while it has supplies.";
    OP_NORTHWOOD_CAP: "operations" "northwood_sawmill_stock_most" 80 [1, 1000] 0 "units" "Most skimmed bricks it holds.";
    OP_NORTHWOOD_SUPPLY_CAP: "operations" "northwood_sawmill_supplies_most" 80 [1, 1000] 0 "units" "Most supplies it holds.";
    OP_NORTHWOOD_SUPPLY_COST: "operations" "northwood_sawmill_supply_price" 625 [0, 1_000_000] 0 "dollars a unit" "Price of one supply.";
    OP_NORTHWOOD_UNIT: "operations" "northwood_sawmill_sell_price" 2_500 [0, 1_000_000] 0 "dollars a unit" "What a buyer pays for one skimmed brick, before the distance bonus.";
    OP_COTTON_PRICE: "operations" "cottonmouth_lab_price" 150_000 [0, MONEY] 0 "dollars" "Cottonmouth Meth Lab (bags of crystal).";
    OP_COTTON_RATE: "operations" "cottonmouth_lab_per_hour" 50.0 [0.1, 1000] 1 "units an in-game hour" "Bags of crystal done in an hour of cooking.";
    OP_COTTON_CAP: "operations" "cottonmouth_lab_stock_most" 20 [1, 1000] 0 "units" "Most bags of crystal one cook makes.";
    OP_COTTON_SUPPLY_CAP: "operations" "cottonmouth_lab_supplies_most" 20 [1, 1000] 0 "units" "Most supplies it holds.";
    OP_COTTON_SUPPLY_COST: "operations" "cottonmouth_lab_supply_price" 400 [0, 1_000_000] 0 "dollars a unit" "Price of one supply.";
    OP_COTTON_UNIT: "operations" "cottonmouth_lab_sell_price" 1_500 [0, 1_000_000] 0 "dollars a unit" "What one bag of meth (10 g) brings on Silk Alley, before the distance bonus.";
    OP_ACID_PRICE: "operations" "acid_lab_price" 100_000 [0, MONEY] 0 "dollars" "Acid Lab (sheets of acid).";
    OP_ACID_RENT: "operations" "acid_lab_rent_per_day" 5_000 [0, MONEY] 0 "dollars an in-game day" "What Brian takes for the acid lab when you rent it.";
    OP_ACID_RATE: "operations" "acid_lab_per_hour" 15.0 [0.1, 1000] 1 "units an in-game hour" "Sheets of acid it makes while supplies last.";
    OP_ACID_CAP: "operations" "acid_lab_stock_most" 20 [1, 1000] 0 "units" "Most sheets of acid it holds.";
    OP_ACID_SUPPLY_CAP: "operations" "acid_lab_supplies_most" 20 [1, 1000] 0 "units" "Most supplies it holds.";
    OP_ACID_SUPPLY_COST: "operations" "acid_lab_supply_price" 250 [0, 1_000_000] 0 "dollars a unit" "Price of one supply.";
    OP_ACID_UNIT: "operations" "acid_lab_sell_price" 1_100 [0, 1_000_000] 0 "dollars a unit" "What a buyer pays for one sheet of acid, before the distance bonus.";

    UP_TRAILER_BULK: "operation_upgrades" "sunrise_trailer_bulk_supplier" 7_000 [0, MONEY] 0 "dollars" "Sunrise RV Park Trailer: Bulk supplier.";
    UP_TRAILER_PREMIUM: "operation_upgrades" "sunrise_trailer_premium_product" 15_000 [0, MONEY] 0 "dollars" "Sunrise RV Park Trailer: Premium product.";
    UP_TRAILER_STOCKROOM: "operation_upgrades" "sunrise_trailer_bigger_stockroom" 28_500 [0, MONEY] 0 "dollars" "Sunrise RV Park Trailer: Bigger stockroom.";
    UP_GROW_BULK: "operation_upgrades" "weed_grow_bulk_supplier" 18_000 [0, MONEY] 0 "dollars" "Northern Weed Grow: Bulk supplier.";
    UP_GROW_PREMIUM: "operation_upgrades" "weed_grow_premium_product" 36_000 [0, MONEY] 0 "dollars" "Northern Weed Grow: Premium product.";
    UP_GROW_STOCKROOM: "operation_upgrades" "weed_grow_bigger_stockroom" 67_500 [0, MONEY] 0 "dollars" "Northern Weed Grow: Bigger stockroom.";
    UP_WAREHOUSE_BULK: "operation_upgrades" "june_warehouse_bulk_supplier" 38_000 [0, MONEY] 0 "dollars" "June Warehouse: Bulk supplier.";
    UP_WAREHOUSE_PREMIUM: "operation_upgrades" "june_warehouse_premium_product" 76_000 [0, MONEY] 0 "dollars" "June Warehouse: Premium product.";
    UP_WAREHOUSE_STOCKROOM: "operation_upgrades" "june_warehouse_bigger_stockroom" 144_000 [0, MONEY] 0 "dollars" "June Warehouse: Bigger stockroom.";
    UP_LAB_BULK: "operation_upgrades" "farm_fix_lab_bulk_supplier" 60_000 [0, MONEY] 0 "dollars" "Farm Fix Lab: Bulk supplier.";
    UP_LAB_PREMIUM: "operation_upgrades" "farm_fix_lab_premium_product" 120_000 [0, MONEY] 0 "dollars" "Farm Fix Lab: Premium product.";
    UP_LAB_STOCKROOM: "operation_upgrades" "farm_fix_lab_bigger_stockroom" 225_000 [0, MONEY] 0 "dollars" "Farm Fix Lab: Bigger stockroom.";
    UP_DOCK_BULK: "operation_upgrades" "palmer_dock_bulk_supplier" 99_000 [0, MONEY] 0 "dollars" "Palmer Fishing Dock: Bulk supplier.";
    UP_DOCK_PREMIUM: "operation_upgrades" "palmer_dock_premium_product" 200_000 [0, MONEY] 0 "dollars" "Palmer Fishing Dock: Premium product.";
    UP_DOCK_STOCKROOM: "operation_upgrades" "palmer_dock_bigger_stockroom" 375_000 [0, MONEY] 0 "dollars" "Palmer Fishing Dock: Bigger stockroom.";
    UP_WESTLINE_BULK: "operation_upgrades" "westline_warehouse_bulk_supplier" 120_000 [0, MONEY] 0 "dollars" "Westline Warehouse bulk supplier.";
    UP_WESTLINE_PREMIUM: "operation_upgrades" "westline_warehouse_premium_product" 240_000 [0, MONEY] 0 "dollars" "Westline Warehouse premium product.";
    UP_WESTLINE_STOCKROOM: "operation_upgrades" "westline_warehouse_bigger_stockroom" 450_000 [0, MONEY] 0 "dollars" "Westline Warehouse bigger stockroom.";
    UP_NORTHWOOD_BULK: "operation_upgrades" "northwood_sawmill_bulk_supplier" 150_000 [0, MONEY] 0 "dollars" "Northwood Sawmill bulk supplier.";
    UP_NORTHWOOD_PREMIUM: "operation_upgrades" "northwood_sawmill_premium_product" 300_000 [0, MONEY] 0 "dollars" "Northwood Sawmill premium product.";
    UP_NORTHWOOD_STOCKROOM: "operation_upgrades" "northwood_sawmill_bigger_stockroom" 562_500 [0, MONEY] 0 "dollars" "Northwood Sawmill bigger stockroom.";
    UP_COTTON_BULK: "operation_upgrades" "cottonmouth_lab_bulk_supplier" 18_000 [0, MONEY] 0 "dollars" "Cottonmouth Meth Lab: Bulk supplier.";
    UP_COTTON_PREMIUM: "operation_upgrades" "cottonmouth_lab_premium_product" 27_000 [0, MONEY] 0 "dollars" "Cottonmouth Meth Lab: Premium product.";
    UP_COTTON_STOCKROOM: "operation_upgrades" "cottonmouth_lab_bigger_stockroom" 45_000 [0, MONEY] 0 "dollars" "Cottonmouth Meth Lab: Bigger stockroom.";
    UP_ACID_BULK: "operation_upgrades" "acid_lab_bulk_supplier" 12_000 [0, MONEY] 0 "dollars" "Acid Lab: Bulk supplier.";
    UP_ACID_PREMIUM: "operation_upgrades" "acid_lab_premium_product" 18_000 [0, MONEY] 0 "dollars" "Acid Lab: Premium product.";
    UP_ACID_STOCKROOM: "operation_upgrades" "acid_lab_bigger_stockroom" 30_000 [0, MONEY] 0 "dollars" "Acid Lab: Bigger stockroom.";
    BULK_DISCOUNT_PERCENT: "operation_upgrades" "bulk_supplier_discount_percent" 20 [0, 100] 0 "percent" "What the bulk supplier takes off the price of supplies.";
    PREMIUM_PERCENT: "operation_upgrades" "premium_product_percent" 10 [0, 400] 0 "percent" "What premium product adds to a buyer's price.";
    STOCKROOM_PERCENT: "operation_upgrades" "bigger_stockroom_percent" 25 [0, 400] 0 "percent" "What the bigger stockroom adds to the most stock and supplies.";

    UNDERWORLD_GATE: "empire" "underworld_needs_business" 1 [0, 1] 0 "1 on, 0 off" "Underworld is for sale only to somebody who owns a normal business.";
    AT_SITE_PERCENT: "empire" "sale_at_operation_percent" 60 [0, 100] 0 "percent" "A sale at the operation pays this share of a buyer's price.";
    BONUS_PER_KM_PERCENT: "empire" "distance_bonus_percent_per_km" 5 [0, 100] 0 "percent" "A buyer pays this much more for each km from the operation (straight line).";
    BONUS_MOST_PERCENT: "empire" "distance_bonus_most_percent" 50 [0, 400] 0 "percent" "The most the distance bonus adds.";
    EQUIPMENT_PRICE_PERCENT: "empire" "equipment_price_percent" 30 [0, 400] 0 "percent" "An operation's equipment costs this share of the operation's price.";
    EQUIPMENT_RATE_PERCENT: "empire" "equipment_speed_percent" 150 [100, 500] 0 "percent" "With equipment an operation makes product at this share of its speed.";
    STAFF_PRICE_PERCENT: "empire" "staff_price_percent" 20 [0, 400] 0 "percent" "An operation's staff cost this share of the operation's price.";
    STAFF_ROOM_PERCENT: "empire" "staff_room_percent" 150 [100, 500] 0 "percent" "With staff an operation holds this share of its most stock and supplies.";
    SECURITY_PRICE_PERCENT: "empire" "security_price_percent" 15 [0, 400] 0 "percent" "An operation's security costs this share of the operation's price.";
    RAID_AFTER_HOURS: "empire" "raid_after_hours" 24 [1, 720] 0 "in-game hours" "A raid comes when an operation's stock has been full this long (never with security).";
    RAID_PERCENT: "empire" "raid_takes_percent" 25 [0, 100] 0 "percent" "The share of the stock a raid takes.";
    COOK_CUT: "empire" "cook_cut_percent" 25 [0, 90] 0 "percent" "What a cook you hired takes of every sale of what they made.";
    COOK_MINUTES: "empire" "cook_batch_minutes" 10 [1, 1000] 0 "real minutes" "How long a cook you hired needs for one batch.";
    LAB_RAIDS: "empire" "lab_trouble" 1 [0, 1] 0 "1 on, 0 off" "Now and then the police raid the acid lab, or thieves rob it.";
    LAB_RAID_EVERY: "empire" "lab_trouble_every_minutes" 40 [5, 1000] 0 "real minutes" "About how often, while enough acid lies in the lab.";
    LAB_RAID_SECURITY: "empire" "lab_trouble_with_security_percent" 50 [1, 100] 0 "percent" "With security they come this often, of what it is without. 100: security changes nothing.";
    LAB_RAID_LEAST: "empire" "lab_trouble_least_sheets" 5 [1, 100] 0 "sheets" "Nobody comes for less acid than this.";
    LAB_RAID_STARS: "empire" "lab_trouble_stars" 3 [1, 5] 0 "stars" "The wanted level when the police find you at the lab.";
    LAB_SHUT_HOURS: "empire" "lab_shut_after_raid_hours" 24 [0, 720] 0 "in-game hours" "After a police raid the acid lab stays shut this long.";
    STOVE_BLAST: "empire" "stove_explosion_percent" 2 [0, 100] 0 "percent" "Chance that the stove at the Cottonmouth Meth Lab blows up during a cook. It beeps first. 0: never.";
    HEAT_PERCENT: "empire" "heat_chance_percent" 20 [0, 100] 0 "percent" "Chance of a wanted level at a sale to a buyer. Security halves it. 0: never.";
    HEAT_STARS: "empire" "heat_stars" 1 [1, 5] 0 "stars" "The wanted level a sale can bring.";

    CLEAR_FIRST_STAR: "bribes" "clear_wanted_one_star" 5_000 [0, 100_000_000] 0 "dollars" "Clear wanted level with one star.";
    CLEAR_STEP_PERCENT: "bribes" "clear_wanted_each_star_percent" 200 [100, 1000] 0 "percent" "Each star more costs this share of the price for one star fewer. 200 doubles it; 100 keeps it the same.";
    CLEAR_GRACE_SECONDS: "bribes" "clear_wanted_grace_seconds" 30 [0, 300] 0 "seconds" "After a clear, the police leave you alone this long to get away.";
    LOOK_PRICE: "bribes" "look_away_price" 25_000 [0, MONEY] 0 "dollars" "Police look away.";
    LOOK_MINUTES: "bribes" "look_away_minutes" 5 [1, 60] 0 "real minutes" "How long the police look away.";



}

/// What Brian's runs paid before 2026-12-28 (the owner: "reduce payouts"), and
/// the two labs' numbers before that evening ("rework the economy for the meth
/// lab and acid lab").
const WAS: [(&str, u32); 12] = [
    ("pete_run_pays", 60_000), ("pete_cocaine_run_pays", 150_000), ("waning_sands_house", 140_000),
    ("cottonmouth_lab_price", 80_000), ("cottonmouth_lab_per_hour", 100), ("cottonmouth_lab_supply_price", 300),
    ("acid_lab_per_hour", 10), ("acid_lab_supply_price", 200), ("acid_lab_sell_price", 1_000),
    // (And his big jobs before the evening of 2027-01-01.)
    ("brian_coast_guard_job_pays", 250_000), ("brian_air_base_job_pays", 400_000), ("brian_police_station_job_pays", 300_000),
];

/// Every number's built-in value, in TABLE's order.
pub(crate) fn defaults() -> Vec<f64> {
    TABLE.iter().map(|t| t.default).collect()
}

/// A file read: each number, and one line per fault ("line 14: ...").
#[derive(Debug)]
pub(crate) struct Read {
    pub(crate) values: Vec<f64>,
    vehicle_prices: BTreeMap<u32, u32>,
    ship: [u32; 7],
    pub(crate) faults: Vec<String>,
    /// How many keys the file set (each key once).
    pub(crate) set: usize,
}

#[cfg(test)]
impl Read {
    pub(crate) fn ship_for_test(&self) -> [u32; 7] {
        self.ship
    }
}

/// A number as the file writes it: whole numbers without a point.
fn shown(t: &Tunable, v: f64) -> String {
    if t.decimals == 0 { format!("{}", v as i64) } else { format!("{:.*}", usize::from(t.decimals), v) }
}

/// A line quoted in a fault: control characters as '?', at most 60 chars.
fn quoted(line: &str) -> String {
    let clean: String = line.chars().map(|c| if c.is_control() { '?' } else { c }).collect();
    if clean.chars().count() > 60 { clean.chars().take(57).collect::<String>() + "..." } else { clean }
}

/// The value text of a key as a number: a leading `$` and the separators
/// `,` and `_` are allowed; digits, one point and a sign otherwise.
fn number(text: &str) -> Option<f64> {
    let t: String = text.trim().trim_start_matches('$').chars().filter(|c| *c != ',' && *c != '_').collect();
    let body = t.strip_prefix(['-', '+']).unwrap_or(&t);
    if body.is_empty() || body == "." || !body.chars().all(|c| c.is_ascii_digit() || c == '.') || body.matches('.').count() > 1 {
        return None;
    }
    t.parse::<f64>().ok().filter(|v| v.is_finite())
}

// Use the same specs as the ordering and payment code. Missing keys
// inherit the title's current price or the existing fallback.
fn models() -> &'static BTreeMap<&'static str, u32> {
    static MODELS: OnceLock<BTreeMap<&str, u32>> = OnceLock::new();
    MODELS.get_or_init(|| include_str!("vehicles.tsv").lines().filter_map(|line| {
        let (id, model) = line.split_once('\t')?;
        Some((model.trim(), u32::from_str_radix(id.trim_start_matches("0x"), 16).ok()?))
    }).collect())
}

/// The item of the vehicle `model`.
pub(crate) fn model_key(model: &str) -> Option<u32> {
    models().get(model).copied()
}

pub(crate) fn vehicle_price(key: u32) -> Option<u32> {
    let read = VALUES.get_or_init(load);
    read.vehicle_prices.get(&key).copied().or_else(|| (read.values[K::REAL_LIFE_PRICES as usize] != 0.).then(|| real_prices().get(&key).copied())?)
}

/// The cruise ship and her six packs, sold until 2026-12-28: only what they
/// cost, to pay them back (modsave.rs). A player's old file may still name
/// prices of his own.
const SHIP: [(&str, u32); 7] = [
    ("cruise_ship", 15_000_000), ("cruise_owners_terrace", 1_500_000), ("cruise_sun_deck_gym", 100_000), ("cruise_crew", 750_000),
    ("cruise_security", 2_000_000), ("cruise_party", 500_000), ("cruise_stash", 250_000),
];

pub(crate) fn ship_prices() -> [u32; 7] {
    VALUES.get_or_init(load).ship
}

/// About what the real vehicle each is modelled on costs in the United
/// States: new for those still made, a good used one for the rest. The two
/// yachts have prices of their own ([yachts]).
fn real_prices() -> &'static BTreeMap<u32, u32> {
    static PRICES: OnceLock<BTreeMap<u32, u32>> = OnceLock::new();
    PRICES.get_or_init(|| include_str!("realprices.tsv").lines().filter_map(|line| {
        let (model, price) = line.split_once('\t')?;
        Some((*models().get(model)?, price.trim().parse().ok()?))
    }).collect())
}

#[test]
fn every_vehicle_but_the_yachts_has_a_real_life_price() {
    let rows = include_str!("realprices.tsv").lines().count();
    assert_eq!(real_prices().len(), rows, "a name twice or unknown");
    let without: Vec<_> = models().iter().filter(|m| !real_prices().contains_key(m.1)).map(|m| *m.0).collect();
    assert_eq!(without, ["dibnah", "yakuruna"]);
    assert!(real_prices().values().all(|p| (100..=MONEY as u32).contains(p)));
    assert_eq!(vehicle_price(models()["sultan"]), Some(33_000));
}

/// The police's numbers, Leonida Law's now.
const LEFT: [&str; 14] = [
    "hide_time_percent", "busted_fine_percent", "busted_cash_percent", "busted_take_drugs", "chase_extra_power_percent", "traffic_star", "pull_over", "speeding_over_mph", "chase_star_seconds",
    "highway_patrol_minutes", "highway_patrol_speed_traps", "highway_patrol_backup", "highway_patrol_called_seconds", "speedometer",
];

/// Reads the file's text. Never fails: what it cannot use is a fault and the
/// built-in number stays.
pub(crate) fn parse(text: &str) -> Read {
    let mut values = defaults();
    let mut vehicle_prices = BTreeMap::new();
    let mut vehicle_lines = BTreeMap::new();
    let mut ship = SHIP.map(|s| s.1);
    let mut faults = Vec::new();
    let mut seen: Vec<Option<usize>> = vec![None; TABLE.len()];
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    for (n, raw) in text.split('\n').enumerate() {
        let n = n + 1;
        let line = raw.trim_end_matches('\r');
        let body = line.split('#').next().unwrap_or("").trim();
        if body.is_empty() || body.starts_with(';') {
            continue;
        }
        if body.starts_with('[') {
            if !body.ends_with(']') {
                faults.push(format!("line {n}: '{}' is not a section like [homes]; skipped", quoted(body)));
            }
            continue;
        }
        let Some((key, value)) = body.split_once('=') else {
            faults.push(format!("line {n}: '{}' is not a 'key = number' line; skipped", quoted(body)));
            continue;
        };
        let key = key.trim().to_ascii_lowercase();
        if let Some(spec) = models().get(key.as_str()).copied() {
            let (prices, lines) = (&mut vehicle_prices, &mut vehicle_lines);
            let raw = value.trim();
            if raw.eq_ignore_ascii_case("default") {
                prices.remove(&spec);
            } else if let Some(amount) = number(raw).filter(|n| n.fract() == 0.0) {
                let price = amount.clamp(0.0, MONEY as f64) as u32;
                if amount != f64::from(price) {
                    faults.push(format!("line {n}: '{key}' outside the price range, using {price}"));
                }
                prices.insert(spec, price);
            } else {
                faults.push(format!("line {n}: expected whole dollars or default for '{key}', skipped"));
                continue;
            }
            if let Some(m) = lines.insert(spec, n) {
                faults.push(format!("line {n}: '{key}' was set on line {m} too, using line {n}"));
            }
            continue;
        }
        let Some(i) = TABLE.iter().position(|t| t.key == key) else {
            // (An older file still has the furniture shop's prices: no line
            // in the log for each.)
            // (Or what Leonida Law has in its own file since dev414.)
            if key.starts_with("furniture_") || LEFT.contains(&key.as_str()) {
                continue;
            }
            if let Some(i) = SHIP.iter().position(|s| s.0 == key) {
                if let Some(v) = number(value.trim()) {
                    ship[i] = v.clamp(0.0, MONEY as f64) as u32;
                }
                continue;
            }
            faults.push(format!("line {n}: '{}' is not a key PandaMart knows; skipped", quoted(key.as_str())));
            continue;
        };
        let t = &TABLE[i];
        let value = value.trim();
        let Some(mut v) = number(value) else {
            faults.push(format!("line {n}: '{}' is not a number; using {}", quoted(body), shown(t, t.default)));
            continue;
        };
        if t.decimals == 0 && v.fract() != 0.0 {
            faults.push(format!("line {n}: '{}' is not a whole number; using {}", quoted(body), shown(t, t.default)));
            continue;
        }
        let scale = 10f64.powi(i32::from(t.decimals));
        v = (v * scale).round() / scale;
        if v < t.min {
            faults.push(format!("line {n}: '{}' is below {}, the lowest allowed; using {}", quoted(body), shown(t, t.min), shown(t, t.min)));
            v = t.min;
        } else if v > t.max {
            faults.push(format!("line {n}: '{}' is above {}, the highest allowed; using {}", quoted(body), shown(t, t.max), shown(t, t.max)));
            v = t.max;
        }
        // (Every settings file holds every number: one that was only the
        // mod's own then goes along with it now.)
        if WAS.iter().any(|w| w.0 == t.key && f64::from(w.1) == v) && !line.contains(CHOSEN) {
            v = t.default;
        }
        if let Some(m) = seen[i] {
            faults.push(format!("line {n}: '{key}' was set on line {m} too; using line {n}"));
        }
        seen[i] = Some(n);
        values[i] = v;
    }
    let set: usize = seen.iter().filter(|s| s.is_some()).count();
    Read { values, faults, set: set + vehicle_lines.len(), vehicle_prices, ship }
}

/// The default file: every number with its text, unit, default and range,
/// in the sections' order.
pub(crate) fn default_file() -> String {
    let mut s = String::new();
    s.push_str("# VC Network's numbers.\n");
    s.push_str("#\n");
    s.push_str("# To change a number, edit it after the = sign. Save the file, then start the game again.\n");
    s.push_str("# Money is in whole dollars. Write 850000, not $850,000 (both are read). 0 makes a price free.\n");
    s.push_str("# A number outside its range is set to the nearest end of the range.\n");
    s.push_str("# If a line cannot be read, the mod uses its own number for that key. The game's log names the line.\n");
    s.push_str("# To go back to the mod's own numbers, delete this file.\n");
    s.push_str("# The numbers apply to the next start. Things you own stay yours.\n");
    for (section, about) in SECTIONS {
        s.push_str(&format!("\n\n[{section}]\n"));
        for l in about.lines() {
            s.push_str(&format!("# {l}\n"));
        }
        for t in TABLE.iter().filter(|t| t.section == *section) {
            s.push_str(&format!("\n# {} Unit: {}. Default {}. From {} to {}.\n", t.doc, t.unit, shown(t, t.default), shown(t, t.min), shown(t, t.max)));
            s.push_str(&format!("{} = {}\n", t.key, shown(t, t.default)));
        }
        if *section == "vehicles" {
            s.push('\n');
            for model in models().keys() {
                s.push_str(&format!("{model} = default\n"));
            }
        }
    }
    s
}

/// Where the file is looked for.
pub(crate) fn path() -> Option<PathBuf> {
    if let Some(p) = larp_core::given::var_os("LARP_PANDAMART_INI") {
        return Some(PathBuf::from(p));
    }
    std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join(FILE_NAME)))
}

/// The most fault lines logged; the rest are counted.
const FAULTS_LOGGED: usize = 40;

/// The file read (or the built-in numbers), logged.
#[cfg(not(test))]
fn load() -> Read {
    let Some(path) = path() else {
        tracing::info!("config: no folder for {FILE_NAME}; PandaMart uses its own numbers");
        return parse("");
    };
    let bytes = match std::fs::read(&path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            tracing::info!("config: no {} ({}); PandaMart uses its own numbers", FILE_NAME, path.display());
            return parse("");
        }
        Err(e) => {
            tracing::warn!("config: {} cannot be read ({e}); PandaMart uses its own numbers", path.display());
            return parse("");
        }
    };
    if bytes.len() > 1 << 20 {
        tracing::warn!("config: {} is {} bytes, more than 1 MB; not read; PandaMart uses its own numbers", path.display(), bytes.len());
        return parse("");
    }
    let read = parse(&String::from_utf8_lossy(&bytes));
    for f in read.faults.iter().take(FAULTS_LOGGED) {
        tracing::warn!("config: {f}");
    }
    if read.faults.len() > FAULTS_LOGGED {
        tracing::warn!("config: {} more lines with faults not logged", read.faults.len() - FAULTS_LOGGED);
    }
    let mut changed: Vec<String> = TABLE.iter().zip(&read.values).filter(|(t, v)| **v != t.default).map(|(t, v)| format!("{} = {} (built in {})", t.key, shown(t, *v), shown(t, t.default))).collect();
    for (model, spec) in models() {
        if let Some(price) = read.vehicle_prices.get(spec) {
            changed.push(format!("{model} = {price}"));
        }
    }
    tracing::info!(
        "config: {} read: {} keys set, {} lines with faults, {} numbers differ from the built-in ones: {}",
        path.display(),
        read.set,
        read.faults.len(),
        changed.len(),
        changed.join("; ")
    );
    read
}

#[cfg(test)]
fn load() -> Read {
    parse("")
}

static VALUES: OnceLock<Read> = OnceLock::new();

/// Reads the file now if it is not read yet (the shop's start calls this,
/// so the log shows it in order).
pub(crate) fn init() {
    let _ = VALUES.get_or_init(load);
}

/// The numbers as they are now: the file's, and what the Settings app changed
/// since (shopsettings.rs), as the bits of an f64.
static LIVE: OnceLock<Vec<AtomicU64>> = OnceLock::new();

fn live() -> &'static [AtomicU64] {
    LIVE.get_or_init(|| VALUES.get_or_init(load).values.iter().map(|v| AtomicU64::new(v.to_bits())).collect())
}

/// The value of `k`.
pub(crate) fn get(k: K) -> f64 {
    debug_assert_eq!(TABLE[k as usize].id, k);
    live().get(k as usize).map_or(TABLE[k as usize].default, |v| f64::from_bits(v.load(Ordering::Relaxed)))
}

/// The Settings app's change of the number in row `i`: `now` for one that is
/// read each time it is needed, else only the file gets it.
pub(crate) fn change(i: usize, v: f64, now: bool) {
    let Some(t) = TABLE.get(i) else { return };
    let v = v.clamp(t.min, t.max);
    if now {
        live()[i].store(v.to_bits(), Ordering::Relaxed);
    }
    let mut p = PENDING.lock().unwrap_or_else(|e| e.into_inner());
    p.changes.insert(i, v);
    p.at = Some(Instant::now());
    if !std::mem::replace(&mut p.runs, true) && std::thread::Builder::new().name("phonemod settings".into()).spawn(save_later).is_err() {
        p.runs = false;
    }
}

struct Pending {
    changes: BTreeMap<usize, f64>,
    at: Option<Instant>,
    runs: bool,
}
static PENDING: Mutex<Pending> = Mutex::new(Pending { changes: BTreeMap::new(), at: None, runs: false });

/// Off the game's threads, once he has left them alone for a moment.
fn save_later() {
    loop {
        std::thread::sleep(Duration::from_millis(200));
        let changes = {
            let mut p = PENDING.lock().unwrap_or_else(|e| e.into_inner());
            if p.at.is_some_and(|at| at.elapsed() < Duration::from_millis(600)) {
                continue;
            }
            if p.changes.is_empty() {
                p.runs = false;
                return;
            }
            std::mem::take(&mut p.changes)
        };
        let told: Vec<String> = changes.iter().map(|(&i, &v)| format!("{} = {}", TABLE[i].key, shown(&TABLE[i], v))).collect();
        match save(&changes) {
            Ok(()) => tracing::info!("config: changed in the Settings app and saved: {}", told.join("; ")),
            Err(e) => {
                tracing::warn!("config: {} not saved: {e}", told.join("; "));
                larp_hle::settings::shop::status("The settings file couldn't be saved. Your changes last until you close the game.");
            }
        }
    }
}

fn save(changes: &BTreeMap<usize, f64>) -> std::io::Result<()> {
    let path = path().ok_or_else(|| std::io::Error::other("no folder for it"))?;
    let text = match std::fs::read(&path) {
        // (One that `load` didn't take isn't written over.)
        Ok(b) if b.len() > 1 << 20 => return Err(std::io::Error::other("it is too big")),
        Ok(b) => String::from_utf8(b).map_err(std::io::Error::other)?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => default_file(),
        Err(e) => return Err(e),
    };
    // Whole or not at all.
    let new = path.with_extension("ini.new");
    std::fs::write(&new, with_changes(&text, changes))?;
    std::fs::rename(&new, &path).inspect_err(|_| {
        let _ = std::fs::remove_file(&new);
    })
}

/// Said behind a number that `WAS` would take for an old one of the mod's own.
const CHOSEN: &str = "# picked in Settings";

/// The file's text with these numbers in it, all else as it was: comments,
/// line ends, keys nobody knows.
fn with_changes(text: &str, changes: &BTreeMap<usize, f64>) -> String {
    let line_of = |i: usize| {
        let (t, v) = (&TABLE[i], changes[&i]);
        let old = WAS.iter().any(|w| w.0 == t.key && f64::from(w.1) == v);
        format!("{} = {}{}", t.key, shown(t, v), if old { format!(" {CHOSEN}") } else { String::new() })
    };
    let mut left: Vec<usize> = changes.keys().copied().collect();
    let mut out = String::with_capacity(text.len() + 64);
    for raw in text.split_inclusive('\n') {
        let line = raw.trim_end_matches(['\r', '\n']);
        let body = line.trim_start_matches('\u{feff}').split('#').next().unwrap_or("");
        let key = body.split_once('=').map(|b| b.0.trim().to_ascii_lowercase());
        let Some(i) = key.and_then(|k| changes.keys().copied().find(|&i| TABLE[i].key == k)) else {
            out.push_str(raw);
            continue;
        };
        left.retain(|&l| l != i);
        out.push_str(&line_of(i));
        // (His own remark behind it stays.)
        if let Some((_, said)) = line.split_once('#').filter(|_| !line.contains(CHOSEN)) {
            out.push_str(&format!(" #{said}"));
        }
        out.push_str(&raw[line.len()..]);
    }
    if !left.is_empty() {
        let end = if text.contains("\r\n") { "\r\n" } else { "\n" };
        if !out.is_empty() && !out.ends_with('\n') {
            out.push_str(end);
        }
        for i in left {
            out.push_str(&format!("{end}[{}]{end}{}{end}", TABLE[i].section, line_of(i)));
        }
    }
    out
}

/// A whole number (money, counts, minutes).
pub(crate) fn int(k: K) -> i64 {
    get(k) as i64
}

/// Dollars: every money range fits a u32.
pub(crate) fn money(k: K) -> u32 {
    get(k).clamp(0.0, f64::from(u32::MAX - 1)) as u32
}

/// A percent as a share: 25 -> 0.25.
pub(crate) fn share(k: K) -> f64 {
    get(k) / 100.0
}

/// `n` and its noun: "1 minute", "15 minutes".
pub(crate) fn count(n: i64, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// A small number as a word, as the texts had it ("up to two days");
/// larger ones as numerals.
pub(crate) fn word(n: i64) -> String {
    const WORDS: [&str; 13] = ["no", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve"];
    usize::try_from(n).ok().and_then(|i| WORDS.get(i)).map_or_else(|| n.to_string(), |w| (*w).to_owned())
}

/// A text with the numbers of `home_life` filled in: `{meal}` and
/// `{shower}` become "15 minutes" and "20 minutes" (as configured).
pub(crate) fn fill(text: &str) -> String {
    text.replace("{meal}", &count(int(K::MEAL_MINUTES), "minute", "minutes")).replace("{shower}", &count(int(K::SHOWER_MINUTES), "minute", "minutes"))
}

/// A price in a list row's name, short: "$25k" for whole thousands, else
/// "$7,500" (the rows' names are cut at 31 characters).
pub(crate) fn short_money(v: u32) -> String {
    if v >= 1000 && v % 1000 == 0 { format!("${}k", v / 1000) } else { crate::shopmoney::money(i64::from(v)) }
}

/// [h, m, s] for the title's ADD_TO_CLOCK_TIME from in-game minutes.
pub(crate) fn clock(minutes: i64) -> [u64; 3] {
    let m = minutes.max(0) as u64;
    [m / 60, m % 60, 0]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_in_the_app_touches_only_its_line() {
        let at = |key: &str| TABLE.iter().position(|t| t.key == key).unwrap();
        let (hide, pay, stars) = (at("calm_steering"), at("pete_run_pays"), at("bank_money"));
        let text = "\u{feff}# mine\r\n[police]\r\nCalm_Steering = 20 # hard\r\nold_key = 4\r\nsultan = 12\r\n\r\npete_run_pays = 30000";
        let new = with_changes(text, &BTreeMap::from([(hide, 35.0), (pay, 60_000.0), (stars, 0.0)]));
        assert_eq!(new, "\u{feff}# mine\r\n[police]\r\ncalm_steering = 35 # hard\r\nold_key = 4\r\nsultan = 12\r\n\r\npete_run_pays = 60000 # picked in Settings\r\n\r\n[screen]\r\nbank_money = 0\r\n");
        let read = parse(&new);
        assert_eq!([hide, pay, stars].map(|i| read.values[i]), [35.0, 60_000.0, 0.0]);
        // Changed once more: no second remark, and the old file's 60,000 is still the new 30,000.
        let again = with_changes(&new, &BTreeMap::from([(pay, 45_000.0)]));
        assert!(again.contains("pete_run_pays = 45000\r\n") && !again.contains(CHOSEN));
        // The whole file goes round.
        let all: BTreeMap<usize, f64> = TABLE.iter().enumerate().map(|(i, t)| (i, t.min)).collect();
        let r = parse(&with_changes(&default_file(), &all));
        assert!(r.faults.is_empty() && r.values.iter().zip(TABLE).all(|(v, t)| *v == t.min), "{:?}", r.faults);
        assert_eq!(with_changes(&default_file(), &all).lines().count(), default_file().lines().count());
    }

    #[test]
    fn old_pay_of_brians_runs_goes_along_with_the_new() {
        let at = |key: &str| TABLE.iter().position(|t| t.key == key).unwrap();
        let read = |text: &str, key| parse(text).values[at(key)];
        assert_eq!(read("pete_run_pays = 60000", "pete_run_pays"), 30_000.0);
        assert_eq!(read("pete_cocaine_run_pays = 150000", "pete_cocaine_run_pays"), 75_000.0);
        assert_eq!(read("brian_air_base_job_pays = 400000", "brian_air_base_job_pays"), 2_000_000.0);
        assert_eq!(read("pete_run_pays = 45000", "pete_run_pays"), 45_000.0);
        assert_eq!((read("waning_sands_house = 140000", "waning_sands_house"), read("waning_sands_house = 200000", "waning_sands_house")), (350_000.0, 200_000.0));
    }

    #[test]
    fn the_table_is_whole() {
        for (i, t) in TABLE.iter().enumerate() {
            assert_eq!(t.id as usize, i, "{} is out of order", t.key);
            assert!(t.min <= t.default && t.default <= t.max, "{}: default {} outside {}..{}", t.key, t.default, t.min, t.max);
            assert!(SECTIONS.iter().any(|s| s.0 == t.section), "{}: section {} not listed", t.key, t.section);
            assert!(t.key.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'), "{}: key not plain", t.key);
            assert_eq!(TABLE.iter().filter(|o| o.key == t.key).count(), 1, "{}: key twice", t.key);
            assert!(t.max <= MONEY as f64);
            let scale = 10f64.powi(i32::from(t.decimals));
            assert_eq!((t.default * scale).round() / scale, t.default, "{}: default has more digits than allowed", t.key);
        }
    }

    #[test]
    fn the_default_file_reads_back_as_the_defaults() {
        let text = default_file();
        let r = parse(&text);
        assert!(r.faults.is_empty(), "{:?}", r.faults);
        assert_eq!(r.set, TABLE.len() + models().len());
        assert!(r.vehicle_prices.is_empty());
        assert_eq!(r.values, defaults());
        // CRLF, a BOM, and LF without a last newline read the same.
        let crlf = format!("\u{feff}{}", text.replace('\n', "\r\n"));
        let r = parse(&crlf);
        assert!(r.faults.is_empty(), "{:?}", r.faults);
        assert_eq!(r.values, defaults());
        let r = parse(text.trim_end());
        assert!(r.faults.is_empty());
        assert_eq!(r.values, defaults());
    }

    #[test]
    #[ignore]
    fn write_the_shipped_file() {
        std::fs::write(std::env::var("PANDAMART_INI_OUT").unwrap(), default_file()).unwrap();
    }

    #[test]
    fn the_shipped_file_is_the_default_file() {
        // apps\larp\pandamart.ini is what the play folder ships; written by
        // `larp pandamart-ini apps\larp\pandamart.ini` after a change here.
        let shipped = include_str!("../pandamart.ini");
        assert!(shipped.replace("\r\n", "\n") == default_file(), "apps/larp/pandamart.ini is not the default file: write it again");
    }

    #[test]
    fn island_security_and_gym_prices_are_independent_in_old_and_new_files() {
        let prices = [K::ISLAND_DOCK, K::ISLAND_SECURITY, K::ISLAND_GYM];
        let old = parse("[homes]\nisland_dock = 123\n");
        assert!(old.faults.is_empty());
        assert_eq!(prices.map(|k| old.values[k as usize]), [123., 450_000., 150_000.]);
        let custom = parse("[homes]\nisland_security = 0\nisland_gym = 12500\n");
        assert!(custom.faults.is_empty());
        assert_eq!(prices.map(|k| custom.values[k as usize]), [250_000., 0., 12_500.]);
    }

    #[test]
    fn pandamart_terms_are_independent_of_storefronts_and_support_old_files() {
        let terms = [K::BIZ_PANDAMART_PRICE, K::BIZ_PANDAMART_DAY, K::BIZ_SALON_PRICE];
        let old = parse("[businesses]\nsalon_belle_price = 19\n");
        assert_eq!(terms.map(|k| old.values[k as usize]), [500_000_000., 2_500_000., 19.]);
        let custom = parse("[businesses]\npandamart_price = 1234\npandamart_per_day = 0\n");
        assert!(custom.faults.is_empty());
        assert_eq!(terms.map(|k| custom.values[k as usize]), [1_234., 0., 50_000.]);
    }

    #[test]
    fn every_spec_has_an_independent_price_and_legacy_files_still_work() {
        let mut ini = String::from("[vehicles]\n");
        let mut expected = BTreeMap::new();
        for (index, row) in include_str!("vehicles.tsv").lines().enumerate() {
            let (key, name) = row.split_once('\t').unwrap();
            let key = u32::from_str_radix(key.trim_start_matches("0x"), 16).unwrap();
            let price = 10_000 + index as u32;
            assert!(expected.insert(key, price).is_none());
            assert!(!TABLE.iter().any(|t| t.key == name));
            ini.push_str(&format!("{name} = {price}\n"));
        }
        let read = parse(&ini);
        assert!(read.faults.is_empty());
        assert_eq!(read.vehicle_prices, expected);
        let legacy = parse("[vehicles]\nunsold_vehicle = 19\n");
        assert!(legacy.vehicle_prices.is_empty());
        assert_eq!(legacy.values[K::UNSOLD_VEHICLE as usize], 19.);
        let priced = parse("BMX=0\nmammatus=$7,654\ncoquette4=12.5\nyakuruna=1_000_000_001\nairbus=1\nairbus=default\n");
        assert_eq!(priced.faults.len(), 3);
        assert_eq!(priced.vehicle_prices, BTreeMap::from([(0x45b721d7,0), (0xcb7d618d,7654), (0xd7bea08e,MONEY as u32)]));
    }

    #[test]
    fn a_number_set_is_used_and_the_rest_stay() {
        let r = parse("[homes]\nvice_seven_condo = 900000\n[bribes]\nlook_away_minutes = 7   # longer\nlook_away_price = $30,000\n");
        assert!(r.faults.is_empty(), "{:?}", r.faults);
        assert_eq!(r.set, 3);
        assert_eq!(r.values[K::HOME_VICE_SEVEN_CONDO as usize], 900_000.0);
        assert_eq!(r.values[K::LOOK_MINUTES as usize], 7.0);
        assert_eq!(r.values[K::LOOK_PRICE as usize], 30_000.0);
        assert_eq!(r.values[K::HOME_PEGASSI_PENTHOUSE as usize], 25_000_000.0);
        // The key alone finds it, in any section or none; case does not matter.
        let r = parse("Vice_Seven_Condo=1\n");
        assert_eq!(r.values[K::HOME_VICE_SEVEN_CONDO as usize], 1.0);
        assert!(r.faults.is_empty());
        // Decimals where the key has them.
        let r = parse("sunrise_trailer_per_hour = 9.25\n");
        assert_eq!(r.values[K::OP_TRAILER_RATE as usize], 9.3);
    }

    #[test]
    fn values_are_clamped_to_their_range() {
        let r = parse("vice_seven_condo = -5\nsleep_hours = 99\nheat_stars = 0\nlook_away_price = 99999999999999999999999999\n");
        assert_eq!(r.faults.len(), 4, "{:?}", r.faults);
        assert_eq!(r.values[K::HOME_VICE_SEVEN_CONDO as usize], 0.0);
        assert_eq!(r.values[K::SLEEP_HOURS as usize], 23.0);
        assert_eq!(r.values[K::HEAT_STARS as usize], 1.0);
        assert_eq!(r.values[K::LOOK_PRICE as usize], MONEY as f64);
        assert!(r.faults[0].starts_with("line 1: 'vice_seven_condo = -5' is below 0"), "{}", r.faults[0]);
        assert!(r.faults[1].contains("above 23"), "{}", r.faults[1]);
    }

    #[test]
    fn bad_lines_keep_the_default_and_say_why() {
        let text = "[homes]\nvice_seven_condo = abc\nno_such_key = 5\njust words\n[broken\nsleep_hours = 7.5\nmeal_minutes =\nlook_away_price = inf\nlook_away_minutes = NaN\ncook = 1e3\nfridge_mid = 1.2.3\n";
        let r = parse(text);
        assert_eq!(r.values, defaults());
        assert_eq!(r.set, 0);
        assert_eq!(r.faults.len(), 10, "{:?}", r.faults);
        assert_eq!(r.faults[0], "line 2: 'vice_seven_condo = abc' is not a number; using 850000");
        assert!(r.faults[1].contains("'no_such_key' is not a key"));
        assert!(r.faults[2].contains("is not a 'key = number' line"));
        assert!(r.faults[3].contains("is not a section"));
        assert!(r.faults[4].contains("is not a whole number; using 8"));
    }

    #[test]
    fn duplicates_use_the_last_line() {
        let r = parse("look_away_price = 1000\nlook_away_price = 2000\n");
        assert_eq!(r.values[K::LOOK_PRICE as usize], 2000.0);
        assert_eq!(r.set, 1);
        assert_eq!(r.faults, vec!["line 2: 'look_away_price' was set on line 1 too; using line 2".to_owned()]);
    }

    #[test]
    fn any_content_is_read_without_a_fault_of_ours() {
        // Empty, only a BOM, only blank lines, garbage bytes, a huge line.
        for text in ["", "\u{feff}", "\n\n\r\n", "\u{0}\u{1}\u{7f}=\u{2}", "=", "= 5", "[", "]", "#", ";x = 1"] {
            let r = parse(text);
            assert_eq!(r.values, defaults(), "{text:?}");
        }
        let garbage: Vec<u8> = (0..20_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8).collect();
        let r = parse(&String::from_utf8_lossy(&garbage));
        assert_eq!(r.values.len(), TABLE.len());
        let big = format!("vice_seven_condo = {}", "9".repeat(300));
        let r = parse(&big);
        assert_eq!(r.values[K::HOME_VICE_SEVEN_CONDO as usize], MONEY as f64);
        assert!(r.faults[0].len() < 200);
        // Too long for a number at all (no finite value): the default.
        let long = format!("vice_seven_condo = {}", "9".repeat(5000));
        let r = parse(&long);
        assert_eq!(r.values[K::HOME_VICE_SEVEN_CONDO as usize], 850_000.0);
        assert!(r.faults[0].len() < 200);
    }

    #[test]
    fn texts() {
        assert_eq!(count(1, "minute", "minutes"), "1 minute");
        assert_eq!(count(15, "minute", "minutes"), "15 minutes");
        assert_eq!(word(2), "two");
        assert_eq!(word(30), "30");
        assert_eq!(fill("Eat: {meal} pass. Shower: {shower} pass."), "Eat: 15 minutes pass. Shower: 20 minutes pass.");
        assert_eq!(short_money(25_000), "$25k");
        assert_eq!(short_money(7_500), "$7,500");
        assert_eq!(short_money(500), "$500");
        assert_eq!(clock(45), [0, 45, 0]);
        assert_eq!(clock(150), [2, 30, 0]);
    }
}
