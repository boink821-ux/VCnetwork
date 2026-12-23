//! Shillow: homes and land bought to let or to sell again, in the app inside
//! VC Network (larp-hle settings\shillow.rs, shillowpage.rs). He cannot go
//! into them: they are places of the map and lines in the save.
//!
//! A price is made from the property and the title's hour alone, so a load
//! gives the same prices again. It is a new one each hour of the title's
//! clock (five real minutes), and rent comes in by the hour too. It moves by three waves (the area's, a slow
//! and a quick one of its own) and a little day by day. Land moves more, and
//! pays no rent. A home pays 2 % of its
//! price for each day it is let, a dear one less (`rent`); now and
//! then it stands empty between tenants. Selling costs 5 %.
//!
//! Money goes as in shopsale.rs: what he is owed (rent, a sale) is noted at
//! once and put in the bank (shopbank.rs), and all of it is kept with
//! each save (modsave.rs), whose cash picks the state that goes with it.

use crate::modaddr::Addr;
use crate::shopmoney::{self, Ask as Pay, money};
use larp_hle::settings::shop::{self as menu, shillow::{self, Ask, Owned, Property, Sketch}};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const INVENTORY_ID_FROM_PED: Addr = Addr(0x3e8_a2d0);
const PATIENCE: Duration = Duration::from_secs(20);
const HOUR: i64 = 3_600;
/// Rent of at most this many days is paid after the clock jumped.
const MOST_DAYS: i64 = 30;
/// 1 September 2019 of the title's calendar: prices grow slowly from there.
const FIRST_DAY: i64 = 18_140;

struct Place {
    id: u32,
    name: &'static str,
    area: &'static str,
    /// The place in Florida it is made after.
    real: &'static str,
    sketch: Sketch,
    base: f64,
    /// Of a lot, 0 for a home.
    acres: f32,
    at: Option<[f32; 2]>,
}

const fn home(id: u32, name: &'static str, area: &'static str, real: &'static str, sketch: Sketch, base: f64, at: Option<[f32; 2]>) -> Place {
    Place { id, name, area, real, sketch, base, acres: 0., at }
}
const fn land(id: u32, name: &'static str, area: &'static str, real: &'static str, base: f64, acres: f32, at: Option<[f32; 2]>) -> Place {
    Place { id, name, area, real, sketch: Sketch::Lot, base, acres, at }
}

// The ids are in the saves: never use one again for another place. A photo
// goes in the pictures' folder as shillow\<id>.png.
//
// Where they are and what they are made after: map data from Open GTA 6 Map
// (https://github.com/fbritoferreira/gta6, CC BY 4.0), its units made the
// title's, names shortened. Prices are estimates from what such homes sell
// for there in 2026: Miami houses $700,000 and condos $421,500 (medians),
// an older Homestead condo $180,000, Key Largo $1,089,000 and mobile homes $442,500, Miami
// Beach houses $5,750,000, a Panama City mobile home $39,900, lots in
// Everglades City $160,000 and Key Largo $299,000 to $385,000. Changed from there
// by how each place looks and how large each lot is.
static PLACES: [Place; 36] = [
    home(1, "Dunk's Trailer", "Port Gellhorn", "Panama City", Sketch::Trailer, 40_000., Some([-6432.3, 3699.0])),
    home(2, "Gellhorn Trailer", "Port Gellhorn", "Mexico Beach", Sketch::Trailer, 52_000., Some([-6780.8, 3958.4])),
    home(10, "Hamlet Condo", "Hamlet", "Homestead", Sketch::Flats, 185_000., Some([-2553.6, -3289.6])),
    home(3, "Venture Apts Unit", "Rockridge", "Little Havana", Sketch::Flats, 215_000., Some([-1324.8, 713.6])),
    home(4, "Parlor Apts Unit", "Vice City", "Miami", Sketch::Flats, 205_000., Some([-1339.7, 702.4])),
    home(12, "La Perle House", "La Perle", "Little Haiti", Sketch::House, 390_000., Some([-789.1, 1708.7])),
    home(5, "Gemini Condo", "Bayside", "Edgewater, Miami", Sketch::Tower, 420_000., Some([-291.2, 944.0])),
    home(7, "Arcadia Condo", "Downtown", "Downtown Miami", Sketch::Tower, 480_000., Some([-560.0, 121.6])),
    home(8, "Southside House", "Vice City", "Miami", Sketch::House, 520_000., Some([-1719.9, -2156.7])),
    home(9, "Redwood Condo", "Rialto Islands", "Venetian Islands", Sketch::Tower, 540_000., Some([22.4, 1209.6])),
    home(11, "Beach Rose Condo", "Vice Beach", "Miami Beach", Sketch::Flats, 590_000., Some([1327.4, 742.2])),
    home(13, "Aichi Condo", "Vice Beach", "Miami Beach", Sketch::Tower, 780_000., Some([1456.6, 2651.8])),
    home(14, "Starlet Motel", "Kelly County", "Lawtey", Sketch::Flats, 950_000., Some([-5353.6, 3462.4])),
    home(15, "Key Lento House", "Key Lento", "Key Largo", Sketch::House, 1_090_000., Some([-2300.8, -5475.2])),
    home(16, "Huxley Residence", "Downtown", "Brickell, Miami", Sketch::Tower, 1_150_000., Some([-560.0, -566.4])),
    home(17, "La Cascara Motel", "Port Gellhorn", "Panama City", Sketch::Flats, 820_000., Some([-6864.4, 3957.7])),
    home(18, "Pegassi Condo", "Tequesta", "Downtown Miami", Sketch::Tower, 2_400_000., Some([3.2, -956.8])),
    home(19, "Manatee Motel", "Mariana County", "Homestead", Sketch::Flats, 640_000., Some([-3016.7, -4114.4])),
    home(20, "Easy Inn Motel", "Port Gellhorn", "Panama City", Sketch::Flats, 3_200_000., Some([-6105.6, 4371.2])),
    home(21, "Pegassi Sky Condo", "Tequesta", "Sunny Isles Beach", Sketch::Tower, 5_800_000., Some([48.0, -1081.6])),
    home(22, "Seashell Hotel", "Ocean Beach", "South Beach", Sketch::Flats, 14_000_000., Some([1929.6, 448.0])),
    home(23, "Cortez Hotel", "Ocean Beach", "South Beach", Sketch::Flats, 21_000_000., Some([1929.6, 412.8])),
    home(24, "Starfish Estate", "Starfish Island", "Star Island", Sketch::House, 35_000_000., Some([905.6, 662.4])),
    land(101, "Ambrosia Cane Lot", "Ambrosia", "Clewiston", 90_000., 7.9, Some([-2268.0, 3095.2])),
    land(102, "Grassrivers Lot", "Grassrivers", "The Everglades", 30_000., 6.4, Some([-2915.8, -4411.0])),
    land(103, "Kelly County Acre", "Kelly County", "Hilliard", 38_000., 1.9, Some([-5149.6, 3513.5])),
    land(104, "Gellhorn Back Lot", "Port Gellhorn", "Panama City", 55_000., 1.9, Some([-6251.7, 3800.4])),
    land(105, "Watson Bay Lot", "Watson Bay", "Everglades City", 160_000., 3.2, Some([-4869.4, -2582.8])),
    land(106, "Hamlet Farm Acre", "Hamlet", "Homestead", 420_000., 2.1, Some([-2841.0, -3144.0])),
    land(107, "Southside Corner", "Vice City", "Miami", 600_000., 0.6, Some([-1827.5, -2193.0])),
    land(108, "Keys Roadside Lot", "Key Lento", "Key Largo", 650_000., 1.5, Some([-2415.5, -5751.4])),
    land(109, "Rockridge Lot", "Rockridge", "Little Havana", 950_000., 0.6, Some([-1421.0, 977.7])),
    land(110, "Keys Waterfront", "Key Lento", "Key Largo", 1_400_000., 1.2, Some([-2172.6, -5136.6])),
    land(111, "Vice Beach Lot", "Vice Beach", "Miami Beach", 6_500_000., 0.7, Some([1691.6, 1431.1])),
    land(112, "Bayside Tower Site", "Bayside", "Edgewater, Miami", 24_000_000., 1.2, Some([-689.4, 920.0])),
    land(113, "Starfish Lot", "Starfish Island", "Star Island", 30_000_000., 1.0, Some([813.2, 628.8])),
];

impl Place {
    fn is_land(&self) -> bool {
        self.sketch == Sketch::Lot
    }

    /// At an hour, counted as the title's days are, from 1970.
    fn price(&self, hour: i64) -> i64 {
        let t = hour as f64;
        let (slow, quick, daily) = if self.is_land() { (0.22, 0.11, 0.02) } else { (0.12, 0.06, 0.008) };
        let area = self.area.bytes().fold(7u64, |h, b| h.wrapping_mul(31).wrapping_add(u64::from(b)));
        let own = u64::from(self.id) << 8;
        let waves = 0.05 * wave(area, t / 17.) + slow * wave(own, t / 29.) + quick * wave(own | 1, t / 8.) + daily * wave(own | 2, t);
        let grown = 1. + (0.0006 * (t / 24. - FIRST_DAY as f64)).clamp(-0.1, 1.5);
        ((self.base * grown * (1. + waves)) / 100.).round() as i64 * 100
    }

    /// For a whole day.
    fn rent(&self, day: i64) -> i64 {
        let price = self.price(day * 24);
        // 2 %, 1.5 % from half a million, 1 % from two millions.
        let per = if self.is_land() { 0 } else if self.base < 500_000. { 20 } else if self.base < 2_000_000. { 15 } else { 10 };
        price * per / 10_000 * 10
    }

    /// The part of the day's rent that an hour brings: all 24 make it whole.
    fn rent_of(&self, hour: i64) -> i64 {
        let (all, h) = (self.rent(hour.div_euclid(24)), hour.rem_euclid(24));
        all * (h + 1) / 24 - all * h / 24
    }

    /// Whether a home bought on `bought` is let on `day`, and the days until
    /// that changes. The first tenant comes after a day.
    fn tenant(&self, bought: i64, day: i64) -> (bool, i64) {
        let seed = u64::from(self.id) << 32 ^ bought as u64;
        let (mut at, mut k) = (bought, 0u64);
        loop {
            let empty = if k == 0 { 1 } else { 1 + (mix(seed ^ k << 40) % 3) as i64 };
            if day < at + empty {
                return (false, at + empty - day);
            }
            let stays = 8 + (mix(seed ^ k << 40 ^ 1 << 60) % 13) as i64;
            if day < at + empty + stays {
                return (true, at + empty + stays - day);
            }
            at += empty + stays;
            k += 1;
        }
    }
}

fn mix(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ x >> 30).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ x >> 27).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ x >> 31
}

/// A smooth line between -1 and 1 through a value for each whole `t`.
fn wave(seed: u64, t: f64) -> f64 {
    let at = |i: f64| (mix(seed.wrapping_mul(0x1_0000_01b3) ^ i as i64 as u64) >> 12) as f64 / (1u64 << 51) as f64 - 1.;
    let (i, f) = (t.floor(), t - t.floor());
    at(i) + (at(i + 1.) - at(i)) * f * f * (3. - 2. * f)
}

fn place(id: u32) -> Option<&'static Place> {
    PLACES.iter().find(|p| p.id == id)
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Own {
    id: u32,
    paid: i64,
    bought: i64,
    collected: i64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Job { Buy(u32, i64) }

struct State {
    own: Vec<Own>,
    /// The last hour whose rent is noted.
    hour: i64,
    /// To be paid to him.
    due: i64,
    asked: Option<(Ask, Instant)>,
    job: Option<(u64, Job)>,
    look: Option<Instant>,
}

const NONE: State = State { own: Vec::new(), hour: 0, due: 0, asked: None, job: None, look: None };
static STATE: Mutex<State> = Mutex::new(NONE);

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

pub(crate) fn save_lines() -> Vec<String> {
    let s = state();
    let mut lines = Vec::new();
    if !s.own.is_empty() || s.due > 0 {
        lines.push(format!("shillow hour {} due {}", s.hour, s.due));
    }
    lines.extend(s.own.iter().map(|o| format!("shillow own {} paid {} bought {} got {}", o.id, o.paid, o.bought, o.collected)));
    lines
}

pub(crate) fn restore(lines: &[String]) {
    let mut s = NONE;
    for w in crate::modsave::tagged(lines, "shillow") {
        let field = |name| crate::modsave::field::<i64>(&w, name);
        if let Some(id) = field("own") {
            let id = id as u32;
            if let (Some(_), Some(paid), Some(bought)) = (place(id), field("paid"), field("bought"))
                && !s.own.iter().any(|o| o.id == id)
            {
                s.own.push(Own { id, paid: paid.max(0), bought, collected: field("got").unwrap_or(0).max(0) });
            }
        } else if let Some(hour) = field("hour").or_else(|| field("day").map(|d| d * 24 + 23)) {
            // (A save of when rent came by the day has all of its last day.)
            (s.hour, s.due) = (hour, field("due").unwrap_or(0).max(0));
        }
    }
    *state() = s;
}

impl State {
    /// What is due goes to the bank (shopbank.rs).
    fn pay_in(&mut self, what: &str) {
        crate::shopbank::put(std::mem::take(&mut self.due), what);
    }

    /// Notes the rent of the hours since the last look; how much.
    fn collect(&mut self, now: i64) -> i64 {
        // (The date goes back only with another save, whose own state comes.)
        if self.hour == 0 || self.own.is_empty() || now < self.hour {
            // (An old save's last day may not be over: its rent is in.)
            if self.own.is_empty() || self.hour == 0 || self.hour - now > 24 {
                self.hour = now;
            }
            return 0;
        }
        let mut sum = 0;
        for hour in (self.hour + 1).max(now - MOST_DAYS * 24 + 1)..=now {
            for o in &mut self.own {
                if let Some(p) = place(o.id).filter(|p| !p.is_land() && p.tenant(o.bought, hour.div_euclid(24)).0) {
                    let rent = p.rent_of(hour);
                    o.collected += rent;
                    sum += rent;
                }
            }
        }
        self.hour = now;
        self.due += sum;
        sum
    }

    fn sell(&mut self, id: u32, price: i64) -> Option<i64> {
        let i = self.own.iter().position(|o| o.id == id)?;
        let o = self.own.remove(i);
        let got = price - shillow::fee(price);
        self.due += got;
        Some(got + o.collected - o.paid)
    }

    /// A purchase ended with the cash changed by `delta`.
    fn bought(&mut self, id: u32, price: i64, delta: i64, now: i64) -> bool {
        if delta == -price {
            if self.own.is_empty() {
                self.hour = now;
            }
            self.own.push(Own { id, paid: price, bought: now.div_euclid(24), collected: 0 });
            true
        } else {
            // Taken in part: given back.
            self.due += (-delta).clamp(0, price);
            false
        }
    }
}

fn pictures() -> Option<PathBuf> {
    larp_core::given::var_os("LARP_SHOP_PICTURES").map(|d| PathBuf::from(d).join("shillow"))
}

fn photo(dir: Option<&Path>, id: u32) -> Option<PathBuf> {
    Some(dir?.join(format!("{id}.png"))).filter(|f| f.is_file())
}

fn view(s: &State, now: i64) -> Vec<Property> {
    let today = now.div_euclid(24);
    let dir = pictures();
    PLACES.iter().map(|p| {
        let own = s.own.iter().find(|o| o.id == p.id);
        // The graph: two days, or since he bought it, five at most.
        let from = own.map_or(now - 48, |o| (o.bought * 24).clamp(now - 120, now - 12));
        Property {
            id: p.id,
            name: p.name,
            area: p.area,
            real: p.real,
            acres: p.acres,
            land: p.is_land(),
            sketch: p.sketch,
            photo: photo(dir.as_deref(), p.id),
            on_map: p.at.is_some(),
            price: p.price(now),
            before: p.price(now - 24),
            week: p.price(now - 7 * 24),
            rent: p.rent(today),
            worth: (from..=now).map(|d| p.price(d) as f32).collect(),
            owned: own.map(|o| {
                let (rented, days) = p.tenant(o.bought, today);
                Owned { paid: o.paid, collected: o.collected, rented, days }
            }),
        }
    }).collect()
}

/// # Safety
/// On the script thread, `original` the handler that gives the player's ped.
pub(crate) unsafe fn tick(image: usize, original: usize) {
    if !crate::modsave::ready() {
        return;
    }
    // SAFETY: by contract.
    let clock = unsafe { crate::shopclock::epoch(image) };
    if clock <= 0 {
        return;
    }
    let hour = clock.div_euclid(HOUR);
    let mut s = state();
    if let Some((ticket, job)) = s.job {
        let Some(o) = shopmoney::take(ticket) else { return };
        s.job = None;
        s.look = None;
        match job {
            Job::Buy(id, price) => {
                let name = place(id).map_or("", |p| p.name);
                if s.bought(id, price, o.delta(), hour) {
                    tracing::info!("shillow: {name} bought for {}", money(price));
                    menu::status(format!("{name} is yours, for {}.", money(price)));
                } else {
                    s.pay_in("Refund");
                    tracing::info!("shillow: {name} not bought: {}", o.why());
                    menu::status(format!("{name} not bought. {}.", o.why()));
                }
            }
        }
        return;
    }
    // (Owed since a save of before the bank.)
    s.pay_in("Shillow");
    let rent = s.collect(hour);
    s.pay_in("Rent");
    if rent > 0 {
        s.look = None;
        tracing::info!("shillow: {} rent to hour {hour}", money(rent));
    }
    if let Some(ask) = shillow::take_ask() {
        s.asked = Some((ask, Instant::now()));
    }
    match s.asked.map(|a| a.0) {
        Some(Ask::Mark(id)) => {
            s.asked = None;
            if let Some(at) = place(id).and_then(|p| p.at) {
                // SAFETY: by contract.
                unsafe { crate::shop::waypoint::mark_at(image, [at[0], at[1], 4.]) };
            }
        }
        Some(Ask::Sell(id, price)) => {
            s.asked = None;
            let now = place(id).map(|p| (p.name, p.price(hour)));
            if now.is_none_or(|n| n.1 != price) {
                menu::status("Not sold. The price changed. Look at it again.");
            } else if let (Some((name, _)), Some(profit)) = (now, s.sell(id, price)) {
                s.pay_in(&format!("Sold: {name}"));
                s.look = None;
                tracing::info!("shillow: {name} sold for {}, {} in all", money(price), profit);
                menu::status(format!("{name} sold. {} {} in all.", if profit < 0 { "A loss of" } else { "A profit of" }, money(profit.abs())));
            }
        }
        _ => {}
    }
    if shillow::watched() && s.look.is_none_or(|t| t.elapsed() > Duration::from_secs(1)) {
        s.look = Some(Instant::now());
        shillow::publish(view(&s, hour));
    }
    if !shopmoney::idle() {
        if s.asked.is_some_and(|a| a.1.elapsed() > PATIENCE) {
            s.asked = None;
            menu::status("Not bought. Another payment is not done yet.");
        }
        return;
    }
    let (ask, job, what) = if let Some((Ask::Buy(id, price), _)) = s.asked.take() {
        let Some(p) = place(id).filter(|_| !s.own.iter().any(|o| o.id == id)) else { return };
        if photo(pictures().as_deref(), id).is_none() {
            menu::status("Coming soon. It is not for sale yet.");
            return;
        }
        if p.price(hour) != price {
            menu::status("Not bought. The price changed. Look at it again.");
            return;
        }
        if menu::money_now().is_some_and(|m| m < price) {
            menu::status(format!("Not bought. You need {} more.", money(price - menu::money_now().unwrap_or(0))));
            return;
        }
        (Pay::Charge(price as u32), Job::Buy(id, price), "a property")
    } else {
        return;
    };
    // SAFETY: by contract; a native with no argument, then one with the ped.
    let started = unsafe {
        let me = crate::shop::call(original, &[]);
        let inventory = crate::shop::call(image + INVENTORY_ID_FROM_PED, &[me[0], me[1]])[0] as u32;
        shopmoney::start(image, inventory, ask, what)
    };
    match started {
        Ok(ticket) => s.job = Some((ticket, job)),
        Err(why) => {
            tracing::info!("shillow: {job:?} not started: {why}");
            menu::status(format!("Not bought. {why}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const TODAY: i64 = 18_143;
    const NOW: i64 = TODAY * 24;

    #[test]
    fn prices_move_a_little_each_hour_and_stay_near_the_place() {
        for p in &PLACES {
            assert_eq!(PLACES.iter().filter(|q| q.id == p.id).count(), 1);
            let most = if p.is_land() { 0.12 } else { 0.06 };
            let (mut up, mut down) = (0, 0);
            for d in NOW..NOW + 400 {
                let (a, b) = (p.price(d) as f64, p.price(d + 1) as f64);
                assert!((b / a - 1.).abs() < most, "{} {a} {b}", p.name);
                assert!(a > p.base * 0.5 && a < p.base * 2.);
                if b > a { up += 1 } else if b < a { down += 1 }
            }
            assert!(up > 80 && down > 80, "{} {up} {down}", p.name);
        }
        let dear = |land| PLACES.iter().filter(|p| p.is_land() == land && p.price(NOW) < 80_000).count();
        // Something for a small purse, of both kinds.
        assert!(dear(false) >= 2 && dear(true) >= 3);
        assert!(PLACES.iter().filter_map(|p| p.at).flatten().all(|v| v.abs() < 16_384.));
    }

    #[test]
    fn homes_are_mostly_let_and_land_never_pays() {
        for p in PLACES.iter().filter(|p| !p.is_land()) {
            assert!(!p.tenant(TODAY, TODAY).0);
            let let_days = (TODAY..TODAY + 300).filter(|&d| p.tenant(TODAY, d).0).count();
            assert!((230..290).contains(&let_days), "{} {let_days}", p.name);
            let r = p.rent(TODAY) as f64 / p.price(NOW) as f64;
            assert!((0.0098..=0.02).contains(&r), "{r}");
        }
        assert!(PLACES.iter().filter(|p| p.is_land()).all(|p| p.rent(TODAY) == 0));
    }

    #[test]
    fn rent_comes_once_for_each_day_and_a_sale_pays_less_the_fee() {
        let mut s = NONE;
        let price = place(5).unwrap().price(NOW);
        assert!(!s.bought(5, price, -300, NOW) && s.due == 300 && s.own.is_empty());
        s.due = 0;
        assert!(s.bought(5, price, -price, NOW) && s.own.len() == 1);
        // Nothing on the first day; then by the hour, the whole in a day.
        assert_eq!(s.collect(NOW + 23), 0);
        let first = s.collect(NOW + 24);
        assert!(first > 0 && first < place(5).unwrap().rent(TODAY + 1) / 20);
        let one = first + s.collect(NOW + 47);
        assert_eq!(one, place(5).unwrap().rent(TODAY + 1));
        assert_eq!((s.collect(NOW + 47), s.due, s.own[0].collected), (0, one, one));
        // The clock jumped a year: a month's rent at most.
        assert!(s.collect(NOW + 366 * 24) <= MOST_DAYS * price / 25);
        let (due, got) = (s.due, s.own[0].collected);
        assert_eq!(s.sell(5, 100_000), Some(95_000 + got - price));
        assert_eq!((s.due, s.sell(5, 100_000)), (due + 95_000, None));
    }

    #[test]
    fn what_he_owns_is_kept_with_the_save() {
        let lines: Vec<String> = ["shillow hour 435432 due 950", "shillow own 5 paid 95000 bought 18131 got 22800", "shillow own 101 paid 18000 bought 18140 got 0"].map(String::from).into();
        restore(&lines);
        assert_eq!(save_lines(), lines);
        // One of when rent came by the day: that day's is in already.
        restore(&["shillow day 18143 due 0".into(), lines[1].clone()]);
        let mut s = std::mem::replace(&mut *state(), NONE);
        assert_eq!((s.hour, s.collect(18_143 * 24 + 20), s.hour), (18_143 * 24 + 23, 0, 18_143 * 24 + 23));
        assert!(s.collect(18_143 * 24 + 24) > 0);
        // A place there is not, one twice: left out.
        restore(&[lines[1].clone(), lines[1].clone(), "shillow own 99 paid 1 bought 1 got 0".into()]);
        assert_eq!(state().own.len(), 1);
        restore(&[]);
        assert!(save_lines().is_empty());
    }
}
