//! Dock Tease: the boats he owns, then a page for the one chosen: call it to
//! the nearest water, or sell it.

use super::{App, BACK, CONFIRM, DOWN, LEFT, NEXT_PAGE, PREV_PAGE, Page, RIGHT, Row, RowKind, UP, money, moved, shop, tr, tr_args};
use shop::docklist::{self, Boat, Press, View};

#[derive(Default)]
pub(super) struct Browser {
    pub(super) open: bool,
    at: usize,
    /// The one looked at, and which of its buttons the cursor is on.
    pick: Option<u32>,
    on: usize,
}

/// What can be done with it: the press, its words, its price.
fn choices(boat: &Boat, fee: u32) -> Vec<(Press, &'static str, u32)> {
    let mut all = Vec::new();
    if boat.state == "In the water" {
        all.push((Press::Call(boat.key), "Move it to another spot", fee));
        all.push((Press::Store(boat.key), "Send it to storage", fee));
    } else {
        all.push((Press::Call(boat.key), "Call it here", fee));
    }
    if boat.sale > 0 {
        all.push((Press::Sell(boat.key, boat.sale), "Sell it", boat.sale));
    }
    all
}

pub(super) fn open(a: &mut App) {
    a.dock = Browser { open: true, ..Browser::default() };
    docklist::watch(true);
}

impl Browser {
    fn input(&mut self, view: &View, act: u32) -> Option<Press> {
        if let Some(key) = self.pick {
            let Some(boat) = view.boats.iter().find(|b| b.key == key) else {
                self.pick = None;
                return None;
            };
            if act & BACK != 0 {
                self.pick = None;
            } else if act & (UP | DOWN) != 0 {
                self.on = moved(self.on, choices(boat, view.fee).len(), act);
            } else if act & CONFIRM != 0 {
                self.pick = None;
                let all = choices(boat, view.fee);
                return Some(all[self.on.min(all.len() - 1)].0);
            }
            return None;
        }
        let n = view.boats.len();
        self.at = self.at.min(n.saturating_sub(1));
        if act & BACK != 0 {
            self.open = false;
        } else if act & (UP | DOWN | LEFT | RIGHT | PREV_PAGE | NEXT_PAGE) != 0 {
            self.at = moved(self.at, n, act);
        } else if act & CONFIRM != 0 && let Some(boat) = view.boats.get(self.at) {
            (self.pick, self.on) = (Some(boat.key), 0);
        }
        None
    }
}

pub(super) fn act(a: &mut App, act: u32) -> bool {
    if !a.dock.open {
        return false;
    }
    let view = docklist::view();
    if let Some(press) = a.dock.input(&view, act) {
        docklist::ask(press);
        a.notice_refused = false;
        a.notice = Some((tr(match press {
            Press::Call(_) => "Looking for the nearest water...",
            Press::Store(_) => "Arranging the pickup...",
            Press::Sell(..) => "Selling your boat...",
        }), std::time::Instant::now()));
        tracing::info!("phone shop: Dock Tease: {press:x?}");
    }
    if !a.dock.open {
        docklist::watch(false);
    }
    true
}

fn photo(boat: &Boat) -> Option<std::path::PathBuf> {
    shop::details().iter().find(|d| d.key == boat.key).and_then(|d| d.picture.clone()).filter(|p| p.exists())
}

pub(super) fn page(a: &mut App, cash: Option<String>, notice: Option<String>, notice_refused: bool) -> Page {
    let view = docklist::view();
    draw(&mut a.dock, &view, Page { back: true, money: cash, notice, notice_refused, ..Page::default() })
}

fn draw(b: &mut Browser, view: &View, base: Page) -> Page {
    let note = |t: String| Row { detail: Some(t), ..Row::of(RowKind::Note, None, "") };
    if let Some(boat) = b.pick.and_then(|key| view.boats.iter().find(|x| x.key == key)) {
        let mut rows = vec![
            note(tr("We put it in one good spot near you, mark it on your map, and leave it there. Don't like the spot? We move it for another handling fee, or pick it up and take it to storage.")),
            Row { value: Some(tr(&boat.state)), ..Row::of(RowKind::State, None, tr("Now")) },
        ];
        let first = rows.len();
        let all = choices(boat, view.fee);
        rows.extend(all.iter().map(|&(_, words, price)| Row { value: Some(money(price.into())), ..Row::of(RowKind::Button, None, tr(words)) }));
        return Page {
            title: boat.name.clone(),
            back_to: Some(tr("Dock Tease")),
            picture: photo(boat),
            chosen: Some(first + b.on.min(all.len() - 1)),
            rows,
            footer: Some(tr("A  Choose     B  Back")),
            ..base
        };
    }
    b.pick = None;
    let n = view.boats.len();
    b.at = b.at.min(n.saturating_sub(1));
    let mut rows: Vec<Row> = view.boats.iter().map(|x| Row { detail: Some(tr(&x.state)), thumb: photo(x), more: true, ..Row::item(None, x.name.clone()) }).collect();
    let kicker = if n > 0 {
        Some(tr_args("{0} of {1}", &[&(b.at + 1).to_string(), &n.to_string()]))
    } else {
        rows.push(note(tr(if view.ready { "You own no boats. Buy one under Boats in the Market." } else { "Looking at the dock..." })));
        None
    };
    Page { title: tr("Dock Tease"), back_to: Some("VC Network".into()), kicker, chosen: (n > 0).then_some(b.at), rows, footer: Some(tr("A  Look     B  Back")), ..base }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fleet() -> View {
        let boat = |key, sale| Boat { key, name: "Bombora".into(), state: "At the dock".into(), sale };
        View { ready: true, fee: 150, boats: vec![boat(7, 32_500), boat(8, 0)] }
    }

    #[test]
    fn two_presses_call_a_boat_and_a_sale_takes_a_move() {
        let v = fleet();
        let mut b = Browser { open: true, ..Browser::default() };
        assert_eq!(b.input(&v, CONFIRM), None);
        assert_eq!((b.input(&v, CONFIRM), b.pick), (Some(Press::Call(7)), None));
        b.input(&v, CONFIRM);
        b.input(&v, DOWN);
        assert_eq!(b.input(&v, CONFIRM), Some(Press::Sell(7, 32_500)));
        // One that is not sold here is only ever called.
        b.input(&v, DOWN);
        b.input(&v, CONFIRM);
        b.input(&v, DOWN);
        assert_eq!(b.input(&v, CONFIRM), Some(Press::Call(8)));
        b.input(&View::default(), CONFIRM);
        assert_eq!(b.pick, None);
        b.input(&View::default(), BACK);
        assert!(!b.open);
    }

    #[test]
    fn one_in_the_water_can_be_sent_to_storage() {
        let mut v = fleet();
        v.boats[0].state = "In the water".into();
        let mut b = Browser { open: true, pick: Some(7), ..Browser::default() };
        b.input(&v, DOWN);
        let p = draw(&mut b, &v, Page::default());
        assert_eq!(p.rows[p.chosen.unwrap()].value, Some(money(150)));
        assert_eq!(b.input(&v, CONFIRM), Some(Press::Store(7)));
        // At the dock there is nothing to fetch.
        let words = |v: &View| choices(&v.boats[0], v.fee).iter().map(|c| c.1).collect::<Vec<_>>();
        assert_eq!(words(&v), ["Move it to another spot", "Send it to storage", "Sell it"]);
        assert_eq!(words(&fleet()), ["Call it here", "Sell it"]);
    }

    #[test]
    fn the_fee_is_on_the_button() {
        let mut b = Browser { open: true, pick: Some(7), ..Browser::default() };
        let p = draw(&mut b, &fleet(), Page::default());
        assert_eq!(p.rows[p.chosen.unwrap()].value, Some(money(150)));
        b.pick = None;
        assert!(draw(&mut b, &View { ready: true, ..View::default() }, Page::default()).chosen.is_none());
    }
}
