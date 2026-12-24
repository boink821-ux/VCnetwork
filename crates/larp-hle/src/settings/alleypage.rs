//! Silk Alley: his stash and who wants some of it. (He stocks up by texts
//! with Juan Gomez: crewpage.rs.)

use super::{App, AppIcon, BACK, CONFIRM, DOWN, LEFT, NEXT_PAGE, PREV_PAGE, Page, RIGHT, UP, money, moved, shop, tr, tr_args};
use larp_gpu::phonescreen::{Alley, AlleyLine, AlleyOrder};
use shop::alleylist::{self, Ask, Order, Press, View};

#[derive(Default)]
pub(super) struct Browser {
    pub(super) open: bool,
    orders: bool,
    at: usize,
    /// The order looked at.
    order: Option<u32>,
}

pub(super) fn open(a: &mut App) {
    let orders = !alleylist::view().orders.is_empty();
    a.alley = Browser { open: true, orders, ..Browser::default() };
}

fn choices(o: &Order) -> Vec<(&'static str, Ask)> {
    if o.going { vec![("Call it off", Ask::Drop)] } else { vec![("On my way", Ask::Go), ("Not today", Ask::Drop)] }
}

impl Browser {
    fn input(&mut self, v: &View, act: u32) -> Option<Press> {
        if let Some(id) = self.order {
            let Some(o) = v.orders.iter().find(|o| o.id == id) else {
                (self.order, self.at) = (None, 0);
                return None;
            };
            let all = choices(o);
            self.at = self.at.min(all.len() - 1);
            if act & BACK != 0 {
                (self.order, self.at) = (None, 0);
            } else if act & (UP | DOWN) != 0 {
                self.at = moved(self.at, all.len(), act & (UP | DOWN));
            } else if act & CONFIRM != 0 {
                let ask = all[self.at].1;
                self.at = 0;
                if ask == Ask::Drop {
                    self.order = None;
                }
                return Some(Press::Order(id, ask));
            }
            return None;
        }
        let n = if self.orders { v.orders.len() } else { v.stash.len() };
        self.at = self.at.min(n.saturating_sub(1));
        if act & BACK != 0 {
            self.open = false;
        } else if act & (LEFT | RIGHT | PREV_PAGE | NEXT_PAGE) != 0 {
            (self.orders, self.at) = (!self.orders, 0);
        } else if act & (UP | DOWN) != 0 {
            self.at = moved(self.at, n, act & (UP | DOWN));
        } else if act & CONFIRM != 0 {
            if self.orders {
                if let Some(o) = v.orders.get(self.at) {
                    (self.order, self.at) = (Some(o.id), 0);
                }
            } else {
                return v.stash.get(self.at).map(|d| Press::Switch(d.at));
            }
        }
        None
    }
}

pub(super) fn act(a: &mut App, act: u32) -> bool {
    if !a.alley.open {
        return false;
    }
    if let Some(press) = a.alley.input(&alleylist::view(), act) {
        alleylist::ask(press);
        tracing::info!("phone shop: Silk Alley: {press:?}");
    }
    true
}

pub(super) fn page(a: &App, notice: Option<String>) -> Page {
    Page { alley: Some(draw(&a.alley, &alleylist::view(), notice)), ..Page::default() }
}

/// The names of those who write: he knows none of them.
const WHO: &str = "Unknown number";

fn draw(b: &Browser, v: &View, notice: Option<String>) -> Alley {
    let line = |name: String, under: String, right: String, on, dot| AlleyLine { name, under, right, on, dot };
    let base = Alley { icon: Some(AppIcon::Alley), title: tr("Silk Alley"), chosen: b.at, notice, ..Alley::default() };
    if let Some(o) = b.order.and_then(|id| v.orders.iter().find(|o| o.id == id)) {
        let mut said: Vec<(bool, String)> = o.said.iter().map(|t| (false, tr(t))).collect();
        if o.going {
            said.extend([(true, tr("On my way")), (false, tr(&o.coming))]);
        }
        return Alley {
            title: tr(WHO),
            order: Some(AlleyOrder { said, want: tr(&o.what), pay: money(o.pay.into()), place: tr_args("{0}, {1}", &[&tr(o.area), &o.away]) }),
            acts: choices(o).iter().map(|c| tr(c.0)).collect(),
            hints: [tr("A  Choose"), tr("B  Back")],
            ..base
        };
    }
    let tabs = [tr("My stash"), tr("Orders")];
    if b.orders {
        return Alley {
            tabs, tab: 1,
            note: match v.orders.len() {
                0 => tr("Nobody wants anything right now"),
                1 => tr("1 person wants something"),
                n => tr_args("{0} people want something", &[&n.to_string()]),
            },
            lines: v.orders.iter().map(|o| line(tr(WHO), if o.going { tr_args("{0}, on your map", &[&o.away]) } else { tr_args("{0}, {1}", &[&tr(&o.what), &o.away]) }, money(o.pay.into()), None, o.dot)).collect(),
            empty: [tr("No messages yet."), tr("List something from your stash and wait.")],
            hints: [tr("A  Open"), tr("B  Back")],
            ..base
        };
    }
    Alley {
        tabs, tab: 0,
        note: tr("Turn on what you want to sell"),
        lines: v.stash.iter().map(|d| {
            let each = money(d.each.into());
            let under = if d.piece { tr_args("{0}, {1} each", &[&d.have, &each]) } else { tr_args("{0}, {1} a gram", &[&d.have, &each]) };
            line(tr(d.name), under, String::new(), Some(d.on), d.dot)
        }).collect(),
        empty: [tr("Your stash is empty."), tr("Text Juan Gomez in Crew to stock up.")],
        hints: [tr("A  List it or stop"), tr("B  Back")],
        ..base
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shop::alleylist::Drug;

    fn view() -> View {
        let d = |at, name, dot, have: &str, each, on| Drug { at, name, dot, have: have.into(), each, piece: name == "Pills", on };
        let o = |id, what: &str, dot, pay, area, going| Order { id, what: what.into(), dot, pay, area, away: if going { "350 ft".into() } else { "1.4 mi".into() }, going, said: ["yo you the one selling on the alley?".into(), format!("need {what}. i got cash")], coming: "bet. hurry up its hot out here".into() };
        View {
            ready: true,
            stash: vec![d(6, "Crystal", 0x7fd4ff, "368g", 170, true), d(0, "Weed", 0x6fcf5f, "113g", 40, true), d(3, "Pills", 0xff9f5f, "100 pills", 50, false), d(7, "Cocaine", 0xf2f7f4, "28g", 210, false)],
            orders: vec![o(1, "57g of crystal", 0x7fd4ff, 9_690, "Little Cuba", false), o(2, "28g of weed", 0x6fcf5f, 1_120, "Vice Beach", true)],
        }
    }

    #[test]
    fn he_orders_lists_and_answers() {
        let v = view();
        let mut b = Browser { open: true, ..Browser::default() };
        b.input(&v, DOWN);
        assert_eq!(b.input(&v, CONFIRM), Some(Press::Switch(0)));
        b.input(&v, NEXT_PAGE);
        assert_eq!((b.input(&v, CONFIRM), b.order), (None, Some(1)));
        assert_eq!((b.input(&v, CONFIRM), b.order), (Some(Press::Order(1, Ask::Go)), Some(1)));
        b.input(&v, DOWN);
        assert_eq!((b.input(&v, CONFIRM), b.order), (Some(Press::Order(1, Ask::Drop)), None));
        // One that went away while he looked.
        b.order = Some(77);
        assert_eq!((b.input(&v, CONFIRM), b.order, b.open), (None, None, true));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn alley_pages() {
        let Some(out) = std::env::var_os("LARP_PHONE_PAGE_OUT").map(std::path::PathBuf::from) else { return };
        let show = |name: &str, b: Browser, v: &View| {
            let p = Page { alley: Some(draw(&b, v, None)), ..Page::default() };
            let raw: Vec<u8> = larp_gpu::phonescreen::draw(&p, 512, 1024).iter().flatten().copied().collect();
            std::fs::write(out.join(format!("alley-{name}.raw")), raw).unwrap();
        };
        let v = view();
        let open = || Browser { open: true, ..Browser::default() };
        show("2", open(), &v);
        show("3", Browser { orders: true, ..open() }, &v);
        show("4", Browser { order: Some(1), ..open() }, &v);
        show("5", Browser { order: Some(2), ..open() }, &v);
        show("6", open(), &View::default());
    }
}
