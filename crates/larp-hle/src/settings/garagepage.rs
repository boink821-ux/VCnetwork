//! Garage: everything he owns that drives, flies or floats, by kind, then a
//! page for the one chosen: call it, sell it (the owner's word, 2026-12-25;
//! the boats had an app of their own, Dock Tease, until then).
//!
//! Four ways to have one brought: the game's own Scooter Bros for what
//! stands in his garages, our driver for what they cannot hold, the airfield
//! for aircraft and the nearest water for boats (shopdock.rs).

use super::{App, BACK, CONFIRM, DOWN, LEFT, NEXT_PAGE, PREV_PAGE, Page, RIGHT, Row, RowKind, UP, money, moved, sellpage, shop, tr, tr_args};
use shop::docklist::{self, Boat, Press as Water};
use shop::selllist::{self, Car, View};

const SURPLUS: &str = "Surplus State Vehicle Auctions";

/// The kinds, as the first page lists them. A military jet is in two.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind { All, Cars, Bikes, Trucks, Military, Aircraft, Boats }

const KINDS: [(Kind, &str); 7] = [
    (Kind::All, "All vehicles"), (Kind::Cars, "Cars"), (Kind::Bikes, "Motorcycles & bicycles"), (Kind::Trucks, "Trucks, vans & service"),
    (Kind::Military, "Military"), (Kind::Aircraft, "Aircraft"), (Kind::Boats, "Boats"),
];

#[derive(Default)]
pub(super) struct Browser {
    pub(super) open: bool,
    /// The cursor on the kinds; the kind open and the cursor in it.
    kind_at: usize,
    kind: Option<Kind>,
    at: usize,
    pick: Option<Id>,
    on: usize,
}

/// One parked item, or a model kept elsewhere.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Id {
    Item(u64),
    Model(u32),
}

#[derive(Clone, PartialEq, Debug)]
enum Way {
    /// Scooter Bros, opened at this one.
    Scooter,
    /// Our driver, by this button of the shop's, for this much.
    Driver(u32, Option<String>),
    /// The runway, by this button of the shop's.
    Runway(u32),
    /// Not at all: the police have it.
    Impound,
    /// The nearest water, for this fee.
    Water(Boat, u32),
}

#[derive(Clone, PartialEq, Debug)]
struct Vehicle {
    id: Id,
    spec: u32,
    name: String,
    group: String,
    place: String,
    way: Way,
    car: Option<Car>,
}

impl Vehicle {
    fn is(&self, kind: Kind) -> bool {
        let flies = matches!(self.way, Way::Runway(_)) || matches!(self.group.as_str(), "Helicopters" | "Planes");
        let floats = matches!(self.way, Way::Water(..)) || self.group == "Boats";
        let known = matches!(self.group.as_str(), "Motorcycles & bicycles" | "Trucks, vans & service" | SURPLUS);
        match kind {
            Kind::All => true,
            Kind::Bikes => self.group == "Motorcycles & bicycles",
            Kind::Trucks => self.group == "Trucks, vans & service",
            Kind::Military => self.group == SURPLUS,
            Kind::Aircraft => flies,
            Kind::Boats => floats,
            // (Whatever is none of the others: nothing is left out.)
            Kind::Cars => !known && !flies && !floats,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Press {
    Call(u32),
    Ask(u32),
    Water(Water),
    Sell(u64),
}

/// A vehicle of the catalogue he owns, as the shop has it now.
struct Owned {
    spec: u32,
    name: String,
    group: String,
    /// Its call button's key and words.
    call: Option<(u32, String)>,
    /// What the call costs, if it does.
    fee: Option<String>,
}

fn owned() -> Vec<Owned> {
    let details = shop::details();
    shop::listed().into_iter().filter_map(|e| {
        let mine = |l: &shop::Live| [&l.tag, &l.price].into_iter().flatten().any(|t| t.starts_with("Owned"));
        let call = details.iter().find(|d| d.parent == Some(e.key) && shop::valet::is_action(d.key))?;
        if !mine(&shop::live(e.key)) { return None; }
        let d = details.iter().find(|d| d.key == e.key)?;
        let button = (!shop::is_hidden(call.key)).then(|| shop::live(call.key).button).flatten();
        let fee = shop::live(call.key).price.filter(|p| p.starts_with('$'));
        Some(Owned { fee, spec: e.key, name: d.name.clone().unwrap_or_else(|| shop::shown(e)), group: d.group.clone(), call: button.map(|b| (call.key, b)) })
    }).collect()
}

/// All of them, by name: each parked one for itself, the boats, then what is
/// kept elsewhere, and what the shop knows is his but the garages did not show.
fn all(view: &View, water: &docklist::View, owned: &[Owned], group: impl Fn(u32) -> String) -> Vec<Vehicle> {
    let mut v: Vec<Vehicle> = water.boats.iter()
        .map(|b| Vehicle { id: Id::Model(b.key), spec: b.key, name: b.name.clone(), group: "Boats".into(), place: b.state.clone(), way: Way::Water(b.clone(), water.fee), car: view.cars.iter().find(|c| c.spec == b.key).cloned() })
        .collect();
    let runs = |o: &Owned| o.call.as_ref().filter(|c| c.1 == "Request aircraft").map(|c| c.0);
    for c in &view.cars {
        // (A boat is there already; an aircraft of his is at the airfield.)
        if water.boats.iter().any(|b| b.key == c.spec) || owned.iter().any(|o| o.spec == c.spec && runs(o).is_some()) { continue; }
        let group = if c.group.is_empty() { group(c.spec) } else { c.group.clone() };
        v.push(Vehicle { id: Id::Item(c.id), spec: c.spec, name: c.name.clone(), group, place: c.garage.clone(), way: if held(c) { Way::Impound } else { Way::Scooter }, car: Some(c.clone()) });
    }
    for o in owned {
        if v.iter().any(|x| x.spec == o.spec) { continue; }
        let (way, place) = match &o.call {
            _ if runs(o).is_some() => (Way::Runway(runs(o).unwrap_or(0)), "Southpoint Airfield"),
            Some((key, words)) if words == "Bring it to me" => (Way::Driver(*key, o.fee.clone()), "Kept by VC Network"),
            _ => (Way::Scooter, "Not in a garage"),
        };
        v.push(Vehicle { id: Id::Model(o.spec), spec: o.spec, name: o.name.clone(), group: o.group.clone(), place: place.into(), way, car: None });
    }
    v.sort_by_key(|x| (x.name.to_lowercase(), x.place.clone()));
    v
}

/// Whether the police have it (shopremoval.rs `IMPOUNDED`).
fn held(c: &Car) -> bool {
    c.why.as_deref().is_some_and(|w| w.starts_with("The police have it"))
}

/// Everything he owns now, once both the garages and the dock are read.
fn list() -> Option<Vec<Vehicle>> {
    let (view, water) = (selllist::view(), docklist::view());
    let details = shop::details();
    (view.ready && water.ready).then(|| all(&view, &water, &owned(), |spec| details.iter().find(|d| d.key == spec).map_or_else(String::new, |d| d.group.clone())))
}

/// The kinds he has something of, and how many.
fn kinds(list: &[Vehicle]) -> Vec<(Kind, &'static str, usize)> {
    KINDS.iter().map(|&(k, name)| (k, name, list.iter().filter(|v| v.is(k)).count())).filter(|k| k.2 > 0).collect()
}

/// The buttons of its page: what each does, its words, its price if it has one.
fn choices(v: &Vehicle) -> Vec<(Press, &'static str, Option<String>)> {
    let mut all = match &v.way {
        Way::Impound => Vec::new(),
        Way::Scooter => vec![(Press::Call(v.spec), "Call it", None)],
        Way::Driver(key, fee) => vec![(Press::Ask(*key), "Call it", fee.clone())],
        Way::Runway(key) => vec![(Press::Ask(*key), "Put it on the runway", None)],
        Way::Water(b, fee) if b.state == "In the water" => vec![(Press::Water(Water::Call(b.key)), "Move it to another spot", Some(money((*fee).into()))), (Press::Water(Water::Store(b.key)), "Send it to storage", Some(money((*fee).into())))],
        Way::Water(b, fee) => vec![(Press::Water(Water::Call(b.key)), "Call it here", Some(money((*fee).into())))],
    };
    match &v.way {
        Way::Water(b, _) if b.sale > 0 => all.push((Press::Water(Water::Sell(b.key, b.sale)), "Sell it", Some(money(b.sale.into())))),
        _ => if let Some(car) = v.car.as_ref().filter(|c| c.why.is_none()) {
            all.push((Press::Sell(car.id), "Sell it", None));
        },
    }
    all
}

fn about(v: &Vehicle) -> &'static str {
    match v.way {
        Way::Impound => "The police took this one. Go to the impound and get it back.",
        Way::Scooter if v.car.as_ref().is_some_and(|c| c.why.as_deref().is_some_and(|w| w.starts_with("It is out"))) => "This one is already out. You can still ask Scooter Bros for it.",
        Way::Scooter => "Scooter Bros opens with this one picked. Press Request there and a driver brings it.",
        Way::Runway(_) => "Go to Southpoint Airfield on foot first. It waits for you on the runway.",
        Way::Driver(..) => "Too big for a garage, so we keep it. Wait near a road and our driver brings it.",
        Way::Water(..) => "Go near the water first. We put it in one good spot near you and mark it on your map.",
    }
}

pub(super) fn open(a: &mut App) {
    a.garage = Browser { open: true, ..Browser::default() };
    selllist::watch(true);
    docklist::watch(true);
}

impl Browser {
    fn input(&mut self, list: &[Vehicle], act: u32) -> Option<Press> {
        const MOVES: u32 = UP | DOWN | LEFT | RIGHT | PREV_PAGE | NEXT_PAGE;
        if let Some(id) = self.pick {
            let Some(v) = list.iter().find(|v| v.id == id) else {
                self.pick = None;
                return None;
            };
            let all = choices(v);
            if act & BACK != 0 {
                self.pick = None;
            } else if act & (UP | DOWN) != 0 {
                self.on = moved(self.on.min(all.len().saturating_sub(1)), all.len(), act);
            } else if act & CONFIRM != 0 {
                return all.get(self.on.min(all.len().saturating_sub(1))).map(|c| c.0);
            }
            return None;
        }
        let Some(kind) = self.kind else {
            let all = kinds(list);
            self.kind_at = self.kind_at.min(all.len().saturating_sub(1));
            if act & BACK != 0 {
                self.open = false;
            } else if act & MOVES != 0 {
                self.kind_at = moved(self.kind_at, all.len(), act);
            } else if act & CONFIRM != 0 && let Some(k) = all.get(self.kind_at) {
                (self.kind, self.at) = (Some(k.0), 0);
            }
            return None;
        };
        let shown: Vec<&Vehicle> = list.iter().filter(|v| v.is(kind)).collect();
        self.at = self.at.min(shown.len().saturating_sub(1));
        if act & BACK != 0 {
            self.kind = None;
        } else if act & MOVES != 0 {
            self.at = moved(self.at, shown.len(), act);
        } else if act & CONFIRM != 0 && let Some(v) = shown.get(self.at) {
            (self.pick, self.on) = (Some(v.id), 0);
        }
        None
    }
}

pub(super) fn act(a: &mut App, act: u32) -> bool {
    if !a.garage.open {
        return false;
    }
    if let Some(press) = a.garage.input(&list().unwrap_or_default(), act) {
        tracing::info!("phone shop: Garage: {press:x?}");
        let words = match press {
            Press::Call(spec) => { selllist::call(spec); Some("Opening Scooter Bros...") }
            Press::Ask(key) => { shop::ask(key); Some("Calling...") }
            Press::Water(p) => {
                docklist::ask(p);
                Some(match p {
                    Water::Call(_) => "Looking for the nearest water...",
                    Water::Store(_) => "Arranging the pickup...",
                    Water::Sell(..) => "Selling your boat...",
                })
            }
            Press::Sell(id) => { sellpage::open_one(a, id); None }
        };
        // (Back to the list: a second press here would cost a second fee.)
        if matches!(press, Press::Water(_)) { a.garage.pick = None; }
        a.notice_refused = false;
        a.notice = words.map(|w| (tr(w), std::time::Instant::now()));
    }
    if !a.garage.open {
        selllist::watch(false);
        docklist::watch(false);
    }
    true
}

fn photo(spec: u32) -> Option<std::path::PathBuf> {
    shop::details().iter().find(|d| d.key == spec).and_then(|d| d.picture.clone()).filter(|p| p.exists())
}

pub(super) fn page(a: &mut App, cash: Option<String>, notice: Option<String>, notice_refused: bool) -> Page {
    draw(&mut a.garage, selllist::view().spots, list().as_deref(), Page { back: true, money: cash, notice, notice_refused, ..Page::default() })
}

fn draw(b: &mut Browser, spots: (usize, usize), list: Option<&[Vehicle]>, base: Page) -> Page {
    let note = |t: &str| Row { detail: Some(tr(t)), ..Row::of(RowKind::Note, None, "") };
    let all = list.unwrap_or_default();
    let name = b.kind.and_then(|k| KINDS.iter().find(|x| x.0 == k)).map_or("Garage", |k| k.1);
    if let Some(v) = b.pick.and_then(|id| all.iter().find(|v| v.id == id)) {
        let line = |l: &str, v: String| Row { value: Some(v), ..Row::of(RowKind::State, None, tr(l)) };
        let mut rows = vec![note(about(v)), line(if matches!(v.way, Way::Water(..)) { "Now" } else { "Parked at" }, tr(&v.place))];
        if let Some(car) = v.car.as_ref().filter(|c| c.bay > 0) {
            rows.push(line("Spot", car.bay.to_string()));
        }
        let first = rows.len();
        let all = choices(v);
        rows.extend(all.iter().map(|(_, words, price)| Row { value: price.clone(), ..Row::of(RowKind::Button, None, tr(words)) }));
        return Page { title: v.name.clone(), back_to: Some(tr(name)), picture: photo(v.spec), chosen: (!all.is_empty()).then(|| first + b.on.min(all.len() - 1)), rows, footer: Some(tr(if all.is_empty() { "B  Back" } else { "A  Choose     B  Back" })), ..base };
    }
    // (While all is read again, the page of one waits for it.)
    if list.is_some() { b.pick = None; }
    let free = || if spots.1 == 0 { tr("No garage yet") } else { tr_args("{0} of {1} spots free", &[&spots.0.to_string(), &spots.1.to_string()]) };
    if list.is_none() || all.is_empty() {
        let row = note(if list.is_some() { "You don't own a vehicle yet. Buy one in the Market." } else { "Looking in your garages..." });
        return Page { title: tr("Garage"), back_to: Some("VC Network".into()), kicker: list.map(|_| free()), rows: vec![row], footer: Some(tr("B  Back")), ..base };
    }
    // (The last of its kind was sold: back to the kinds.)
    if b.kind.is_some_and(|k| !all.iter().any(|v| v.is(k))) { b.kind = None; }
    let Some(kind) = b.kind else {
        let kinds = kinds(all);
        b.kind_at = b.kind_at.min(kinds.len() - 1);
        let rows = kinds.iter().map(|&(k, name, n)| Row { value: Some(n.to_string()), more: true, thumb: all.iter().filter(|v| v.is(k)).find_map(|v| photo(v.spec)), ..Row::item(None, tr(name)) }).collect();
        return Page { title: tr("Garage"), back_to: Some("VC Network".into()), kicker: Some(free()), chosen: Some(b.kind_at), rows, footer: Some(tr("A  Open     B  Back")), ..base };
    };
    let shown: Vec<&Vehicle> = all.iter().filter(|v| v.is(kind)).collect();
    b.at = b.at.min(shown.len() - 1);
    let rows = shown.iter().map(|v| Row { detail: Some(tr(&v.place)), thumb: photo(v.spec), more: true, ..Row::item(None, v.name.clone()) }).collect();
    let kicker = Some(tr_args("{0} of {1}", &[&(b.at + 1).to_string(), &shown.len().to_string()]));
    Page { title: tr(name), back_to: Some(tr("Garage")), kicker, chosen: Some(b.at), rows, footer: Some(tr("A  Look     B  Back")), ..base }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn car(id: u64, spec: u32, name: &str, group: &str, bay: usize, why: Option<&str>) -> Car {
        Car { id, spec, group: group.into(), name: name.into(), garage: if bay == 0 { "Not in a garage" } else { "McClane Garage" }.into(), bay, price: 1, ours: true, cargo: false, why: why.map(Into::into) }
    }

    fn his(state: &str) -> Vec<Vehicle> {
        let view = View { ready: true, cars: vec![car(7, 1, "Police Riot", "", 1, None), car(8, 99, "Ganado", "Trucks, vans & service", 0, Some("VC Network does not deal in this model.")), car(9, 1, "Police Riot", "", 2, None), car(10, 6, "Seashark", "", 0, None)], spots: (1, 3) };
        let boat = |key, name: &str, sale| Boat { key, name: name.into(), state: state.into(), sale };
        let water = docklist::View { ready: true, fee: 150, boats: vec![boat(4, "Squalo", 32_500), boat(6, "Seashark", 0)] };
        let own = |spec, name: &str, group: &str, call: Option<(u32, &str)>| Owned { fee: (spec == 2).then(|| "$750".into()), spec, name: name.into(), group: group.into(), call: call.map(|(k, w)| (k, w.into())) };
        all(&view, &water, &[
            own(1, "Police Riot", SURPLUS, Some((101, "Call valet"))), own(2, "APC", SURPLUS, Some((102, "Bring it to me"))),
            own(3, "LAZER", SURPLUS, Some((103, "Request aircraft"))), own(4, "Squalo", "Boats", None), own(5, "Sultan", "Cars", Some((105, "Call valet"))),
        ], |spec| if spec == 1 { SURPLUS.into() } else { "Cars".into() })
    }

    fn does(list: &[Vehicle], i: usize) -> Vec<Press> {
        choices(&list[i]).into_iter().map(|c| c.0).collect()
    }

    #[test]
    fn every_vehicle_is_there_once_and_comes_its_own_way() {
        let list = his("At the dock");
        assert_eq!(list.iter().map(|v| (v.name.as_str(), v.place.as_str())).collect::<Vec<_>>(), [
            ("APC", "Kept by VC Network"), ("Ganado", "Not in a garage"), ("LAZER", "Southpoint Airfield"), ("Police Riot", "McClane Garage"),
            ("Police Riot", "McClane Garage"), ("Seashark", "At the dock"), ("Squalo", "At the dock"), ("Sultan", "Not in a garage"),
        ]);
        assert_eq!([does(&list, 0), does(&list, 1), does(&list, 2), does(&list, 7)], [vec![Press::Ask(102)], vec![Press::Call(99)], vec![Press::Ask(103)], vec![Press::Call(5)]]);
        assert_eq!(choices(&list[0])[0].2.as_deref(), Some("$750"));
        // Two of a kind are two rows, each sold for itself.
        assert_eq!([does(&list, 3), does(&list, 4)], [vec![Press::Call(1), Press::Sell(7)], vec![Press::Call(1), Press::Sell(9)]]);
        // A boat of ours is sold at the dock, one of the game's as a car is.
        assert_eq!([does(&list, 6), does(&list, 5)], [vec![Press::Water(Water::Call(4)), Press::Water(Water::Sell(4, 32_500))], vec![Press::Water(Water::Call(6)), Press::Sell(10)]]);
        assert_eq!(does(&his("In the water"), 6), [Press::Water(Water::Call(4)), Press::Water(Water::Store(4)), Press::Water(Water::Sell(4, 32_500))]);
    }

    #[test]
    fn one_the_police_have_is_listed_and_has_no_button() {
        let mut c = car(7, 1, "Rhino Tank", SURPLUS, 0, Some("The police have it. Get it back at the impound."));
        c.garage = "Key Lento impound".into();
        let view = View { ready: true, cars: vec![c], spots: (3, 3) };
        let list = all(&view, &docklist::View::default(), &[Owned { fee: None, spec: 1, name: "Rhino Tank".into(), group: SURPLUS.into(), call: Some((101, "Call valet".into())) }], |_| SURPLUS.into());
        assert_eq!((list.len(), list[0].place.as_str(), does(&list, 0).len()), (1, "Key Lento impound", 0));
        let mut b = Browser { open: true, kind: Some(Kind::Military), pick: Some(Id::Item(7)), ..Browser::default() };
        assert_eq!((b.input(&list, CONFIRM), b.input(&list, DOWN), b.pick), (None, None, Some(Id::Item(7))));
        assert_eq!(draw(&mut b, (3, 3), Some(&list), Page::default()).chosen, None);
    }

    #[test]
    fn each_is_in_a_kind_and_the_jet_in_two() {
        let list = his("At the dock");
        assert_eq!(kinds(&list).iter().map(|k| (k.1, k.2)).collect::<Vec<_>>(), [("All vehicles", 8), ("Cars", 1), ("Trucks, vans & service", 1), ("Military", 4), ("Aircraft", 1), ("Boats", 2)]);
        assert!(list.iter().all(|v| KINDS[1..].iter().any(|k| v.is(k.0))));
    }

    #[test]
    fn a_kind_then_a_vehicle_then_its_button() {
        let list = his("At the dock");
        let mut b = Browser { open: true, ..Browser::default() };
        // Military: APC, LAZER, two Riots.
        (0..3).for_each(|_| { b.input(&list, DOWN); });
        b.input(&list, CONFIRM);
        assert_eq!(b.kind, Some(Kind::Military));
        (0..2).for_each(|_| { b.input(&list, DOWN); });
        assert_eq!((b.input(&list, CONFIRM), b.input(&list, CONFIRM)), (None, Some(Press::Call(1))));
        b.input(&list, DOWN);
        assert_eq!(b.input(&list, CONFIRM), Some(Press::Sell(7)));
        // Sold: back on the list, nothing pressed. Then the kinds, then out.
        assert_eq!((b.input(&list[..3], CONFIRM), b.pick, b.open), (None, None, true));
        b.input(&list, BACK);
        assert!(b.kind.is_none() && b.open);
        b.input(&list, BACK);
        assert!(!b.open);
    }

    #[test]
    fn the_pages_tell_spots_fees_and_places() {
        let list = his("In the water");
        let mut b = Browser { open: true, ..Browser::default() };
        let p = draw(&mut b, (1, 3), Some(&list), Page::default());
        assert_eq!((p.title.as_str(), p.kicker.as_deref(), p.rows.len()), ("Garage", Some("1 of 3 spots free"), 6));
        assert_eq!(draw(&mut b, (0, 0), None, Page::default()).chosen, None);
        assert_eq!(draw(&mut b, (0, 0), Some(&[]), Page::default()).kicker.as_deref(), Some("No garage yet"));
        (b.kind, b.pick) = (Some(Kind::Boats), Some(Id::Model(4)));
        let p = draw(&mut b, (1, 3), Some(&list), Page::default());
        assert_eq!((p.title.as_str(), p.back_to.as_deref(), p.rows[p.chosen.unwrap()].value.clone()), ("Squalo", Some("Boats"), Some(money(150))));
        // The last boat gone: the kinds again.
        b.pick = None;
        let p = draw(&mut b, (1, 3), Some(&list[..3]), Page::default());
        assert_eq!((p.title.as_str(), b.kind), ("Garage", None));
    }
}
