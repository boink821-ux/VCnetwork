//! Selling a parked vehicle: the list of what stands in his garages, then a
//! page for the one chosen with Keep before Sell.

use super::{App, BACK, CONFIRM, DOWN, LEFT, NEXT_PAGE, PREV_PAGE, Page, RIGHT, Row, RowKind, UP, money, moved, shop, tr, tr_args};
use shop::selllist::{self, Car, View};

#[derive(Default)]
pub(super) struct Browser {
    pub(super) open: bool,
    at: usize,
    /// The one looked at, and whether the cursor is on Sell.
    pick: Option<u64>,
    sell: bool,
    /// Opened for that one only (the Garage app): no list behind it.
    only: bool,
}

pub(super) fn open(a: &mut App) {
    a.sell = Browser { open: true, ..Browser::default() };
    selllist::watch(true);
}

/// The page of one, from the Garage app.
pub(super) fn open_one(a: &mut App, id: u64) {
    a.sell = Browser { open: true, pick: Some(id), only: true, ..Browser::default() };
}

impl Browser {
    fn input(&mut self, view: &View, act: u32) -> Option<(u64, u32)> {
        let sold = self.press(view, act);
        self.open &= !(self.only && self.pick.is_none());
        sold
    }

    /// What the press does; a car to sell and its price.
    fn press(&mut self, view: &View, act: u32) -> Option<(u64, u32)> {
        if let Some(id) = self.pick {
            let Some(car) = view.cars.iter().find(|c| c.id == id) else {
                self.pick = None;
                return None;
            };
            if act & BACK != 0 {
                self.pick = None;
            } else if act & (UP | DOWN) != 0 {
                self.sell = !self.sell && car.why.is_none();
            } else if act & CONFIRM != 0 {
                self.pick = None;
                if self.sell && car.why.is_none() {
                    return Some((car.id, car.price));
                }
            }
            return None;
        }
        let n = view.cars.len();
        self.at = self.at.min(n.saturating_sub(1));
        if act & BACK != 0 {
            self.open = false;
        } else if act & (UP | DOWN | LEFT | RIGHT | PREV_PAGE | NEXT_PAGE) != 0 {
            self.at = moved(self.at, n, act);
        } else if act & CONFIRM != 0 && let Some(car) = view.cars.get(self.at) {
            (self.pick, self.sell) = (Some(car.id), false);
        }
        None
    }
}

pub(super) fn act(a: &mut App, act: u32) -> bool {
    if !a.sell.open {
        return false;
    }
    let view = selllist::view();
    if let Some((id, price)) = a.sell.input(&view, act) {
        selllist::ask(id, price);
        a.notice_refused = false;
        a.notice = Some((tr("Checking the garage..."), std::time::Instant::now()));
        tracing::info!("phone shop: asked to sell {id:#x} for {price}");
    }
    if !a.sell.open {
        selllist::watch(a.garage.open);
    }
    true
}

fn photo(car: &Car) -> Option<std::path::PathBuf> {
    shop::details().iter().find(|d| d.key == car.spec).and_then(|d| d.picture.clone()).filter(|p| p.exists())
}

pub(super) fn page(a: &mut App, cash: Option<String>, notice: Option<String>, notice_refused: bool) -> Page {
    let view = selllist::view();
    let b = &mut a.sell;
    let base = Page { back: true, money: cash, notice, notice_refused, ..Page::default() };
    if let Some(car) = b.pick.and_then(|id| view.cars.iter().find(|c| c.id == id)) {
        let about = match &car.why {
            Some(why) => tr(why),
            None if car.bay == 0 => tr("This one is in no garage space right now. If the story gave it to you, keep it. A sale is for good."),
            None if car.ours => tr("VC Network buys it back for half its price. It leaves your garage for good, with everything fitted to it."),
            None => tr("You didn't buy this one from VC Network, so it pays less. If a mission gave it to you, keep it. A sale is for good."),
        };
        let line = |l: &str, v: String| Row { value: Some(v), ..Row::of(RowKind::State, None, tr(l)) };
        let mut rows = vec![Row { detail: Some(about), ..Row::of(RowKind::Note, None, "") }, line("Parked at", tr(&car.garage))];
        if car.bay > 0 {
            rows.push(line("Spot", car.bay.to_string()));
        }
        if car.cargo {
            rows.push(Row { detail: Some(tr("Its trunk is not empty. Everything in it, stash bags too, goes with it for nothing.")), ..Row::of(RowKind::Note, None, "") });
        }
        let first = rows.len();
        rows.push(Row::of(RowKind::Button, None, tr("Keep it")));
        if car.why.is_none() {
            rows.push(Row { value: Some(money(car.price.into())), ..Row::of(RowKind::Button, None, tr("Sell it")) });
        }
        return Page {
            title: car.name.clone(),
            back_to: Some(tr(if b.only { "Garage" } else { "Your vehicles" })),
            picture: photo(car),
            chosen: Some(first + usize::from(b.sell && car.why.is_none())),
            rows,
            footer: Some(tr("A  Choose     B  Back")),
            ..base
        };
    }
    b.pick = None;
    let n = view.cars.len();
    b.at = b.at.min(n.saturating_sub(1));
    let mut rows: Vec<Row> = view
        .cars
        .iter()
        .map(|c| Row {
            value: c.why.is_none().then(|| money(c.price.into())),
            detail: Some(c.why.as_ref().map_or_else(|| tr(&c.garage), |w| tr(w))),
            disabled: c.why.is_some(),
            thumb: photo(c),
            ..Row::item(None, c.name.clone())
        })
        .collect();
    let (count, total) = selllist::sold_so_far();
    let sold = (count > 0).then(|| tr_args("Sold: {0} for {1}", &[&count.to_string(), &money(total)]));
    let kicker = if !view.ready {
        rows.push(Row { detail: Some(tr("Looking in your garages...")), ..Row::of(RowKind::Note, None, "") });
        None
    } else if n == 0 {
        rows.push(Row { detail: Some(tr("Nothing is parked in your garages.")), ..Row::of(RowKind::Note, None, "") });
        sold
    } else {
        let place = tr_args("{0} of {1}", &[&(b.at + 1).to_string(), &n.to_string()]);
        Some(sold.map_or(place.clone(), |s| format!("{place}   {s}")))
    };
    Page { title: tr("Sell a vehicle"), back_to: Some(tr("Market")), kicker, chosen: (n > 0).then_some(b.at), rows, footer: Some(tr("A  Look     B  Back")), ..base }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn car(id: u64, why: Option<&str>) -> Car {
        Car { id, spec: 1, group: String::new(), name: "Sultan".into(), garage: "7th Avenue Garage".into(), bay: 1, price: 16_500, ours: true, cargo: false, why: why.map(Into::into) }
    }

    #[test]
    fn a_sale_takes_a_choice_a_move_and_a_press() {
        let view = View { ready: true, cars: vec![car(7, None), car(8, Some("The trunk is not empty."))], ..View::default() };
        let mut b = Browser { open: true, ..Browser::default() };
        // A twice keeps it.
        assert_eq!(b.input(&view, CONFIRM), None);
        assert_eq!((b.pick, b.input(&view, CONFIRM), b.pick), (Some(7), None, None));
        b.input(&view, CONFIRM);
        b.input(&view, DOWN);
        assert_eq!((b.input(&view, CONFIRM), b.pick), (Some((7, 16_500)), None));
        // One that cannot be sold never is.
        b.input(&view, DOWN);
        b.input(&view, CONFIRM);
        assert_eq!(b.pick, Some(8));
        b.input(&view, DOWN);
        assert_eq!(b.input(&view, CONFIRM), None);
        // Gone while its page was open: back to the list, nothing sold.
        b.at = 0;
        b.input(&view, CONFIRM);
        b.input(&view, DOWN);
        assert_eq!((b.input(&View { ready: true, ..View::default() }, CONFIRM), b.pick, b.open), (None, None, true));
        b.input(&View::default(), BACK);
        assert!(!b.open);
        // From the Garage app there is no list behind it.
        let mut b = Browser { open: true, pick: Some(7), only: true, ..Browser::default() };
        assert!(b.input(&view, DOWN).is_none() && b.open);
        assert_eq!((b.input(&view, CONFIRM), b.open), (Some((7, 16_500)), false));
    }
}
