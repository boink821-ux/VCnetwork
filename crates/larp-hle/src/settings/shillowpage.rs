//! Shillow, an app inside VC Network: the player's portfolio, homes and land
//! for sale, and a page for each property (shop::shillow has the data).

use super::{App, BACK, CONFIRM, DOWN, LEFT, NEXT_PAGE, PREV_PAGE, Page, RIGHT, UP, money, moved, shop};
use larp_gpu::phonescreen::{Holding, Listing, Shillow, ShillowView, Tone};
use shop::shillow::{self, Ask, Property};

#[derive(Default)]
pub(super) struct Browser {
    pub(super) open: bool,
    tab: usize,
    at: usize,
    /// The property looked at, and the button the cursor is on.
    pick: Option<u32>,
    button: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Button { Keep, Buy, Sell, Mark }

pub(super) fn open(a: &mut App) {
    a.shillow = Browser { open: true, ..Browser::default() };
    shillow::watch(true);
}

fn listed<'a>(all: &'a [Property], tab: usize) -> Vec<&'a Property> {
    let mut v: Vec<&Property> = all.iter().filter(|p| match tab {
        0 => p.owned.is_some(),
        t => p.owned.is_none() && p.land == (t == 2),
    }).collect();
    v.sort_by_key(|p| (p.soon(), if tab == 0 { -p.price } else { p.price }));
    v
}

fn buttons(p: &Property) -> Vec<Button> {
    let mut v = if p.owned.is_some() { vec![Button::Keep, Button::Sell] } else if p.soon() { vec![Button::Keep] } else { vec![Button::Buy] };
    if p.on_map {
        v.push(Button::Mark);
    }
    v
}

impl Browser {
    fn input(&mut self, all: &[Property], act: u32) -> Option<Ask> {
        if let Some(id) = self.pick {
            let Some(p) = all.iter().find(|p| p.id == id) else {
                self.pick = None;
                return None;
            };
            let b = buttons(p);
            self.button = self.button.min(b.len() - 1);
            if act & BACK != 0 {
                self.pick = None;
            } else if act & (UP | DOWN) != 0 {
                self.button = moved(self.button, b.len(), act & (UP | DOWN));
            } else if act & (LEFT | RIGHT | PREV_PAGE | NEXT_PAGE) != 0 {
                let rows = listed(all, self.tab);
                if let Some(i) = rows.iter().position(|r| r.id == id) {
                    let n = rows.len();
                    self.at = if act & (LEFT | PREV_PAGE) != 0 { (i + n - 1) % n } else { (i + 1) % n };
                    (self.pick, self.button) = (Some(rows[self.at].id), 0);
                }
            } else if act & CONFIRM != 0 {
                return match b[self.button] {
                    Button::Keep => { self.pick = None; None }
                    Button::Buy => { self.pick = None; Some(Ask::Buy(id, p.price)) }
                    Button::Sell => { self.pick = None; Some(Ask::Sell(id, p.price)) }
                    Button::Mark => Some(Ask::Mark(id)),
                };
            }
            return None;
        }
        let rows = listed(all, self.tab);
        self.at = self.at.min(rows.len().saturating_sub(1));
        if act & BACK != 0 {
            self.open = false;
        } else if act & (LEFT | RIGHT | PREV_PAGE | NEXT_PAGE) != 0 {
            self.tab = if act & (LEFT | PREV_PAGE) != 0 { (self.tab + 2) % 3 } else { (self.tab + 1) % 3 };
            self.at = 0;
        } else if act & (UP | DOWN) != 0 {
            self.at = moved(self.at, rows.len(), act & (UP | DOWN));
        } else if act & CONFIRM != 0 && let Some(p) = rows.get(self.at) {
            (self.pick, self.button) = (Some(p.id), 0);
        }
        None
    }
}

pub(super) fn act(a: &mut App, act: u32) -> bool {
    if !a.shillow.open {
        return false;
    }
    let all = shillow::view();
    if let Some(ask) = a.shillow.input(&all, act) {
        shillow::ask(ask);
        let line = match ask { Ask::Buy(..) => "Buying it...", Ask::Sell(..) => "Selling it...", Ask::Mark(_) => "Setting the waypoint..." };
        a.notice_refused = false;
        a.notice = Some((line.into(), std::time::Instant::now()));
        tracing::info!("shillow: asked: {ask:?}");
    }
    if !a.shillow.open {
        shillow::watch(false);
    }
    true
}

fn dollars(v: i64) -> String {
    if v < 0 { format!("-{}", money(v.unsigned_abs())) } else { money(v as u64) }
}

fn plain(v: i64) -> String {
    if v >= 10_000_000 {
        return format!("{:.1}M", v as f64 / 1e6);
    }
    money(v.max(0) as u64).trim_start_matches('$').to_owned()
}

fn tone(v: i64) -> Tone {
    match v { 0 => Tone::Plain, 1.. => Tone::Good, _ => Tone::Bad }
}

fn percent(gain: i64, of: i64) -> String {
    let p = if of > 0 { gain as f64 * 100. / of as f64 } else { 0. };
    format!("{}{:.1}%", if gain > 0 { "+" } else { "" }, p)
}

fn days(n: i64) -> String {
    if n == 1 { "1 day".into() } else { format!("{n} days") }
}

fn change(p: &Property) -> (String, Tone) {
    let by = ((p.price - p.before) as f64 * 100. / p.before.max(1) as f64 * 10.).round() / 10.;
    if by == 0. { ("Steady".into(), Tone::Plain) } else if by > 0. { (format!("Up {by}%"), Tone::Good) } else { (format!("Down {}%", -by), Tone::Bad) }
}

/// What the whole of it is worth and how that changed, for the network's
/// card. None before the first look, or with nothing owned.
pub(super) fn summary() -> Option<(String, String, bool)> {
    let all = shillow::view();
    let (worth, paid) = all.iter().filter_map(|p| p.owned.as_ref().map(|o| (p.price, o.paid))).fold((0, 0), |s, v| (s.0 + v.0, s.1 + v.1));
    (worth > 0).then(|| (dollars(worth), percent(worth - paid, paid), worth >= paid))
}

fn statement(rows: &[&Property]) -> ShillowView {
    let own = |p: &Property| p.owned.clone().unwrap_or(shillow::Owned { paid: 0, collected: 0, rented: false, days: 0 });
    let worth: i64 = rows.iter().map(|p| p.price).sum();
    let paid: i64 = rows.iter().map(|p| own(p).paid).sum();
    let part = |f: &dyn Fn(&Property) -> bool| rows.iter().filter(|p| f(p)).map(|p| p.price).sum::<i64>() as f32 / worth.max(1) as f32;
    let shares = [part(&|p| !p.land && own(p).rented), part(&|p| !p.land && !own(p).rented), part(&|p| p.land)];
    let words = |i: usize, name: &str| (shares[i], if shares[i] > 0. { format!("{name} {:.0}%", shares[i] * 100.) } else { String::new() });
    let gain = worth - paid;
    ShillowView::Statement {
        worth: dollars(worth),
        paid: format!("Paid {}", dollars(paid)),
        gain: format!("{} {}, {}", if gain < 0 { "Loss" } else { "Gain" }, dollars(gain.abs()), percent(gain, paid)),
        tone: tone(gain),
        parts: [words(0, "Rented"), words(1, "Empty"), words(2, "Land")],
        rows: rows.iter().map(|p| {
            let o = own(p);
            let state = if p.land { "Land".into() } else if o.rented { format!("Rented, {} left", days(o.days)) } else { format!("Empty, {}", days(o.days)) };
            Holding { name: p.name.into(), state, paid: plain(o.paid), worth: plain(p.price), gain: percent(p.price - o.paid, o.paid), tone: tone(p.price - o.paid) }
        }).collect(),
        total: [plain(paid), plain(worth), percent(gain, paid)],
        rent: format!("{} a day", dollars(rows.iter().filter(|p| own(p).rented).map(|p| p.rent).sum())),
    }
}

fn property(p: &Property, cash: i64) -> ShillowView {
    let fact = |a: &str, b: String, t: Tone| (a.to_owned(), b, t);
    let words = |b: &Button| match b {
        Button::Keep => if p.soon() { "Back" } else { "Keep it" }.into(),
        Button::Buy => format!("Buy for {}", dollars(p.price)),
        Button::Sell => format!("Sell for {}", dollars(p.price - p.fee())),
        Button::Mark => "Mark on the map".into(),
    };
    if p.soon() {
        let facts = vec![fact("Area", p.area.into(), Tone::Plain), fact("Made after", p.real.into(), Tone::Plain), fact("For sale", "Not yet".into(), Tone::Plain)];
        return ShillowView::Property { photo: None, sketch: p.sketch, name: p.name.into(), value: "Coming soon".into(), worth: Vec::new(), tone: Tone::Plain, facts, buttons: buttons(p).iter().map(words).collect() };
    }
    let facts = if let Some(o) = &p.owned {
        let gain = p.price - o.paid;
        let mut v = vec![fact("You paid", dollars(o.paid), Tone::Plain), fact(if gain < 0 { "Loss in value" } else { "Gain in value" }, dollars(gain), tone(gain))];
        if !p.land {
            v.push(fact("Rent collected", dollars(o.collected), tone(o.collected)));
        }
        v.push(fact("Agent's fee if sold, 5%", dollars(-p.fee()), Tone::Bad));
        let all = gain + o.collected - p.fee();
        v.push(fact(if all < 0 { "Total loss if sold today" } else { "Total profit if sold today" }, dollars(all), tone(all)));
        v
    } else {
        let (line, t) = change(p);
        let mut v = vec![fact("Area", p.area.into(), Tone::Plain), fact("Made after", p.real.into(), Tone::Plain), fact("Last 24 hours", line, t), fact("Price a week ago", dollars(p.week), Tone::Plain)];
        if p.land {
            v.push(fact("Size", format!("{:.1} acres", p.acres), Tone::Plain));
            v.push(fact("Rent", "None, land only grows".into(), Tone::Plain));
        } else {
            v.push(fact("Rent", format!("{} a day", dollars(p.rent)), Tone::Plain));
            v.push(fact("Pays for itself in", format!("about {}", days(p.price / p.rent.max(1))), Tone::Plain));
        }
        if cash < p.price {
            v[0] = fact("You need", format!("{} more", dollars(p.price - cash)), Tone::Bad);
        }
        v
    };
    let up = p.owned.as_ref().map_or(p.price - p.week, |o| p.price - o.paid);
    ShillowView::Property { photo: p.photo.clone(), sketch: p.sketch, name: p.name.into(), value: dollars(p.price), worth: p.worth.clone(), tone: tone(up), facts, buttons: buttons(p).iter().map(words).collect() }
}

pub(super) fn page(a: &mut App, notice: Option<String>) -> Page {
    let all = shillow::view();
    let b = &mut a.shillow;
    let cash = shop::money_now().unwrap_or(0).max(0);
    let picked = b.pick.and_then(|id| all.iter().find(|p| p.id == id));
    let rows = listed(&all, b.tab);
    b.at = b.at.min(rows.len().saturating_sub(1));
    let (tab, chosen, view, hints) = match picked {
        Some(p) => (None, b.button, property(p, cash), ["A  Choose", "LB RB  Next one", "B  Back"]),
        None if b.tab == 0 => (Some(0), b.at, statement(&rows), ["A  Open", "LB RB  Homes, land", "B  Back"]),
        None => (Some(b.tab), b.at, ShillowView::Listings(rows.iter().map(|p| {
            if p.soon() {
                return Listing { name: p.name.into(), line: p.area.into(), price: "Coming soon".into(), change: String::new(), tone: Tone::Plain, photo: None, sketch: p.sketch };
            }
            let (line, t) = change(p);
            Listing { name: p.name.into(), line: if p.land { format!("{:.1} acres", p.acres) } else { format!("{} a day", dollars(p.rent)) }, price: dollars(p.price), change: line, tone: t, photo: p.photo.clone(), sketch: p.sketch }
        }).collect()), ["A  Look", "LB RB  Pages", "B  Back"]),
    };
    Page { shillow: Some(Shillow { cash: dollars(cash), tab, view, chosen, hints: hints.map(Into::into), notice }), ..Page::default() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(id: u32, land: bool, price: i64, owned: Option<i64>) -> Property {
        Property {
            id, name: "Parlor Apartments", area: "Vice City", real: "Miami", acres: if land { 1.5 } else { 0. }, land, sketch: Default::default(), photo: Some("a.png".into()), on_map: !land, price, before: price, week: price,
            rent: if land { 0 } else { price / 50 }, worth: vec![1., 2.], owned: owned.map(|paid| shillow::Owned { paid, collected: 22_800, rented: true, days: 9 }),
        }
    }

    #[test]
    fn what_has_no_picture_is_coming_soon_and_cannot_be_bought() {
        let soon = Property { photo: None, ..place(1, false, 10, None) };
        let mine = Property { photo: None, ..place(3, false, 10, Some(9)) };
        assert!(soon.soon() && !mine.soon());
        assert!(!buttons(&soon).contains(&Button::Buy) && buttons(&mine).contains(&Button::Sell));
        let all = [soon, place(2, false, 500, None)];
        assert_eq!(listed(&all, 1).iter().map(|p| p.id).collect::<Vec<_>>(), [2, 1]);
        assert!(matches!(property(&all[0], 900), ShillowView::Property { value, .. } if value == "Coming soon"));
    }

    #[test]
    fn buying_and_selling_take_a_look_first_and_name_the_price_shown() {
        let all = [place(1, false, 62_000, None), place(5, false, 108_300, Some(95_000)), place(21, true, 18_000, None)];
        let mut b = Browser { open: true, ..Browser::default() };
        // The portfolio: a press opens it, on Keep.
        assert_eq!((b.input(&all, CONFIRM), b.pick), (None, Some(5)));
        assert_eq!((b.input(&all, CONFIRM), b.pick), (None, None));
        b.input(&all, CONFIRM);
        b.input(&all, DOWN);
        assert_eq!(b.input(&all, CONFIRM), Some(Ask::Sell(5, 108_300)));
        b.input(&all, NEXT_PAGE);
        b.input(&all, CONFIRM);
        assert_eq!(b.pick, Some(1));
        assert_eq!(b.input(&all, CONFIRM), Some(Ask::Buy(1, 62_000)));
        b.input(&all, NEXT_PAGE);
        b.input(&all, CONFIRM);
        assert_eq!((b.pick, buttons(&all[2])), (Some(21), vec![Button::Buy]));
        b.input(&all, BACK);
        b.input(&all, BACK);
        assert!(!b.open);
        // Nothing there: no press does anything.
        let mut b = Browser { open: true, ..Browser::default() };
        for act in [CONFIRM, DOWN, UP, NEXT_PAGE, CONFIRM] {
            assert_eq!(b.input(&[], act), None);
        }
    }

    #[test]
    fn the_statement_adds_up() {
        let all = [place(5, false, 108_300, Some(95_000)), place(21, true, 46_400, Some(40_000))];
        let ShillowView::Statement { worth, gain, total, rent, parts, .. } = statement(&listed(&all, 0)) else { panic!() };
        assert_eq!((worth.as_str(), gain.as_str(), rent.as_str()), ("$154,700", "Gain $19,700, +14.6%", "$2,166 a day"));
        assert_eq!(total, ["135,000", "154,700", "+14.6%"]);
        assert!((parts.iter().map(|p| p.0).sum::<f32>() - 1.).abs() < 1e-5);
        let ShillowView::Property { facts, buttons, .. } = property(&all[0], 0) else { panic!() };
        assert_eq!(facts.last().unwrap().1, "$30,685");
        assert_eq!(buttons, ["Keep it", "Sell for $102,885", "Mark on the map"]);
    }
}
