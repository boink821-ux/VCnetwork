//! Hangar pickup requests, and the sale of vehicles parked in his garages
//! (the phone's page: larp-hle settings\sellpage.rs).
use super::{menu, removal::{self, Candidate, Pending}};
use crate::shoprooms::hangar;
use menu::selllist::{self, Car, View};
use std::sync::Mutex;

pub(crate) const ROOT: u32 = selllist::ROOT;
/// The garages are read this often while the page is open.
const LOOK_MS: u64 = 3_000;

// Each vehicle already has a separate phone action. Route aircraft to
// the hangar here, before the road valet or the purchase dispatcher.
fn request_spec(key: u32) -> Option<u32> {
    crate::shopvalet::vehicle_key(key).filter(|&spec| crate::shopphone::aircraft_spec(spec))
}

pub(crate) fn is_ours(key: u32) -> bool {
    key == ROOT || request_spec(key).is_some()
}

pub(crate) fn rows() -> Vec<menu::Entry> {
    vec![menu::Entry { key: ROOT, name: "Sell a vehicle".into() }]
}

pub(crate) fn detail(key: u32) -> Option<menu::Detail> {
    (key == ROOT).then(|| menu::Detail {
        key, group: "My Vehicles".into(), icon: ' ', name: Some("Sell a vehicle".into()), parent: None,
        about: "Sell a vehicle parked in one of your garages. Open VC Network on the phone's screen to choose it.".into(),
        picture: None, picture2: None,
    })
}

pub(crate) fn live() -> (Vec<(u32, menu::Live)>, Vec<u32>) {
    (vec![(ROOT, menu::Live { disabled: true, price: Some("On the phone".into()), ..Default::default() })], Vec::new())
}

struct Sale {
    spec: u32,
    price: u32,
    pending: Pending,
}

struct State {
    /// What the page shows and may be sold.
    found: Vec<(u64, Candidate, u32)>,
    look_at: u64,
    sale: Option<Sale>,
}

static UI: Mutex<State> = Mutex::new(State { found: Vec::new(), look_at: 0, sale: None });

fn name(key: u32) -> String {
    menu::catalog().iter().find(|e| e.key == key).map_or_else(|| crate::shopvalet::other_name(key).unwrap_or("Vehicle").into(), menu::shown)
}

fn id_of(guid: [u32; 4]) -> u64 {
    u64::from(guid[2]) << 32 | u64::from(guid[3])
}

/// Half its price here for one PandaMart sold. For another, half the lower
/// of that and the game's own price: the game sells some for far less, and
/// buying there to sell here would make money from nothing.
fn offer(ours: bool, here: u32, game: Option<u32>) -> u32 {
    let price = if ours { here } else { here.min(game.unwrap_or(here)) };
    // (Half of a dollar is no price, and one without a price cannot be sold.)
    (price / 2).max(price.min(1))
}

/// # Safety
/// As `removal::scan`.
unsafe fn look(image: usize, original: usize, s: &mut State) {
    s.found.clear();
    let found = match unsafe { removal::scan(image, original, 0) } {
        Ok(found) => found,
        Err(why) => {
            tracing::info!("sale: the garages were not read: {why}");
            // (Before the save is read there is nothing to show; later, what is
            // kept elsewhere still is: not "Looking" for good.)
            let ready = why != removal::NOT_YET;
            selllist::publish(View { ready, ..View::default() });
            return;
        }
    };
    let mut cars = Vec::new();
    for f in found {
        // SAFETY: by contract; the database is loaded with the save.
        let price = unsafe { super::price_of(image, f.spec).map(|here| offer(f.ours, here, super::game_price(image, f.spec))) };
        let id = id_of(f.guid);
        let why = match (f.car, price) {
            (Ok(car), Some(price)) if price > 0 => {
                s.found.push((id, car, price));
                None
            }
            (Ok(_), _) => Some("VC Network has no price for it.".to_owned()),
            (Err(why), _) => Some(why.to_owned()),
        };
        cars.push(Car { id, spec: f.spec, group: crate::shopvalet::other_group(f.spec).unwrap_or("").into(), name: name(f.spec), garage: if f.property == 0 { "Not in a garage".into() } else if f.car == Err(removal::IMPOUNDED) { removal::impound(f.property).unwrap_or("Police impound").into() } else { name(f.property) }, bay: f.bay, price: price.unwrap_or(0), ours: f.ours, cargo: f.cargo, why });
    }
    // SAFETY: by contract; reads only.
    let spots = unsafe {
        let me = super::call(original, &[]);
        let inventory = super::call(image + super::INVENTORY_ID_FROM_PED, &[me[0], me[1]])[0] as u32;
        super::garage_spots(image, inventory)
    };
    selllist::publish(View { ready: true, cars, spots });
}

pub(super) unsafe fn act(_image: usize, _original: usize, key: u32, _now: u64) {
    let Some(spec) = request_spec(key) else { return };
    if !crate::modsave::ready() {
        menu::status("Wait for your save to load.");
    } else if !hangar::owned() || !hangar::contains(spec) || !hangar::supported(spec) {
        menu::status("This aircraft is not in your hangar.");
    } else {
        tracing::info!("hangar: phone request for {spec:#010x}");
        hangar::request(spec);
    }
}

/// True while a sale owns the shop's turn.
///
/// # Safety
/// As `removal::submit`: on the script thread, no purchase lock held.
pub(super) unsafe fn tick(image: usize, original: usize, now: u64) -> bool {
    let Ok(mut s) = UI.try_lock() else { return true };
    if let Some(sale) = &mut s.sale {
        // SAFETY: by contract.
        let Some(result) = (unsafe { removal::poll(image, original, &mut sale.pending) }) else { return true };
        let (spec, price) = (sale.spec, sale.price);
        s.sale = None;
        s.look_at = 0;
        s.found.clear();
        drop(s);
        match result {
            Ok(()) => {
                crate::shopbank::put(price.into(), &format!("Sold: {}", name(spec)));
                selllist::sold(price);
                tracing::info!("sale: {} ({spec:08x}) sold for {price}", name(spec));
                menu::status_args("{0} sold for {1}.", &[&name(spec), &larp_i18n::money(i64::from(price))]);
            }
            Err(why) => {
                tracing::warn!("sale: {} ({spec:08x}) not sold: {why}", name(spec));
                menu::status_args("{0} not sold. {1}", &[&name(spec), &why]);
            }
        }
        return true;
    }
    if !selllist::watched() || !crate::modsave::ready() {
        s.look_at = 0;
        s.found.clear();
        return false;
    }
    if let Some(spec) = selllist::take_call() {
        crate::shopvalet::ask(spec);
    }
    if let Some((id, price)) = selllist::take_request() {
        let Some(&(_, car, asked)) = s.found.iter().find(|f| f.0 == id) else {
            menu::status("Not sold. The garage changed. Choose it again.");
            return false;
        };
        if asked != price {
            menu::status("Not sold. The price changed. Look at it again.");
            return false;
        }
        // SAFETY: by contract. One request for this one item.
        match unsafe { removal::submit(image, original, car) } {
            Ok(pending) => {
                s.sale = Some(Sale { spec: car.spec, price, pending });
                return true;
            }
            Err(why) => {
                tracing::info!("sale: {} not sold: {why}", name(car.spec));
                menu::status_args("{0} not sold. {1}", &[&name(car.spec), &why]);
            }
        }
    }
    if now >= s.look_at {
        s.look_at = now + LOOK_MS;
        // SAFETY: by contract.
        unsafe { look(image, original, &mut s) };
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    const BMX: u32 = 0x45b7_21d7;

    #[test]
    fn the_impound_is_told_by_its_name() {
        assert_eq!((removal::impound(0x5c49_5342), removal::impound(BMX)), (Some("Key Lento Police Impound"), None));
        assert!(removal::IMPOUNDED.starts_with("The police have it"));
    }

    #[test]
    fn what_cost_a_dollar_can_be_sold_again() {
        assert_eq!([offer(true, 1, None), offer(true, 0, None), offer(true, 33_000, None), offer(false, 33_000, Some(5_400))], [1, 0, 16_500, 2_700]);
    }

    #[test]
    fn aircraft_requests_cannot_be_purchases_or_road_deliveries() {
        let plane = 0xcb7d_618d;
        let request = crate::shopvalet::action_key(plane).unwrap();
        assert_eq!(request_spec(request), Some(plane));
        assert!(is_ours(request));
        assert!(!is_ours(plane));
        assert!(!is_ours(hangar::AIRFIELD));
        assert!(!is_ours(crate::shopvalet::action_key(BMX).unwrap()));
        assert_eq!(request_spec(ROOT), None);
    }

    #[test]
    fn a_sale_never_pays_more_than_the_vehicle_cost() {
        assert_eq!(offer(true, 33_000, Some(5_400)), 16_500);
        assert_eq!(offer(false, 33_000, Some(5_400)), 2_700);
        assert_eq!(offer(false, 600, Some(5_400)), 300);
        assert_eq!(offer(false, 600, None), 300);
        assert_eq!(offer(true, 1, None), 1);
    }

    #[test]
    fn only_the_sale_row_is_listed() {
        assert_eq!(rows().len(), 1);
        assert!(detail(ROOT).unwrap().parent.is_none());
        assert!(super::super::garage_eligible(0x97f0_1789).is_err());
        assert!(super::super::garage_eligible(BMX).is_ok());
    }
}
